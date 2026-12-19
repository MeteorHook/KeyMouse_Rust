use crate::config::Config;
use crate::logger::{self, LEVEL_ERROR, LEVEL_INFO, LEVEL_WARN};
use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x00002000;
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;

#[repr(C)]
struct JobObjectBasicLimitInformation {
    per_process_user_time_limit: i64,
    per_job_user_time_limit: i64,
    limit_flags: u32,
    minimum_working_set_size: usize,
    maximum_working_set_size: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[repr(C)]
struct IoCounters {
    read_operation_count: u64,
    write_operation_count: u64,
    other_operation_count: u64,
    read_transfer_count: u64,
    write_transfer_count: u64,
    other_transfer_count: u64,
}

#[repr(C)]
struct JobObjectExtendedLimitInformation {
    basic_limit_information: JobObjectBasicLimitInformation,
    io_info: IoCounters,
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> isize;
    fn SetInformationJobObject(
        job: isize,
        info_class: u32,
        info: *const c_void,
        length: u32,
    ) -> i32;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn CloseHandle(handle: isize) -> i32;
}

struct JobGuard {
    handle: isize,
}

impl JobGuard {
    fn new() -> Option<Self> {
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle == 0 {
                return None;
            }
            let info = JobObjectExtendedLimitInformation {
                basic_limit_information: JobObjectBasicLimitInformation {
                    per_process_user_time_limit: 0,
                    per_job_user_time_limit: 0,
                    limit_flags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                    minimum_working_set_size: 0,
                    maximum_working_set_size: 0,
                    active_process_limit: 0,
                    affinity: 0,
                    priority_class: 0,
                    scheduling_class: 0,
                },
                io_info: IoCounters {
                    read_operation_count: 0,
                    write_operation_count: 0,
                    other_operation_count: 0,
                    read_transfer_count: 0,
                    write_transfer_count: 0,
                    other_transfer_count: 0,
                },
                process_memory_limit: 0,
                job_memory_limit: 0,
                peak_process_memory_used: 0,
                peak_job_memory_used: 0,
            };
            let ok = SetInformationJobObject(
                handle,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                &info as *const JobObjectExtendedLimitInformation as *const c_void,
                std::mem::size_of::<JobObjectExtendedLimitInformation>() as u32,
            );
            if ok == 0 {
                CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
    }

    fn assign(&self, process_handle: isize) -> bool {
        unsafe { AssignProcessToJobObject(self.handle, process_handle) != 0 }
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

pub fn should_restart(exit_code: Option<i32>) -> bool {
    exit_code != Some(0)
}

pub fn restart_delay_secs(attempt: u32) -> u64 {
    (attempt as u64 + 1).min(5)
}

fn supervisor_log_path(config: &Config) -> PathBuf {
    config
        .resolve_path(&config.log_file_path)
        .parent()
        .map(|parent| parent.join("process_manager.log"))
        .unwrap_or_else(|| config.resolve_path("logs/process_manager.log"))
}

pub fn run_supervisor(exe: &Path, config: &Config) -> i32 {
    let log_path = supervisor_log_path(config);
    let max_size = config.log_max_size;
    let backups = config.log_backup_count;
    let working_dir = exe.parent().unwrap_or_else(|| Path::new("."));

    let pm_log = |level: u8, message: &str| {
        logger::log_to_path(&log_path, level, message, max_size, backups);
    };

    pm_log(LEVEL_INFO, "supervisor starting");
    let job = JobGuard::new();
    if job.is_none() {
        pm_log(LEVEL_WARN, "Job Object unavailable; worker lifetime is not bound");
    }

    let mut attempt: u32 = 0;
    loop {
        pm_log(
            LEVEL_INFO,
            &format!("starting worker process (attempt {})", attempt + 1),
        );
        let mut child = match Command::new(exe)
            .arg("--worker")
            .current_dir(working_dir)
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                pm_log(
                    LEVEL_ERROR,
                    &format!("failed to spawn worker: {}", e),
                );
                thread::sleep(Duration::from_secs(restart_delay_secs(attempt)));
                attempt = attempt.saturating_add(1);
                continue;
            }
        };

        let pid = child.id();
        if let Some(job) = &job {
            let assigned = job.assign(child.as_raw_handle() as isize);
            pm_log(
                LEVEL_INFO,
                &format!("worker pid={} job_assigned={}", pid, assigned),
            );
        } else {
            pm_log(LEVEL_INFO, &format!("worker pid={}", pid));
        }

        crate::win32::trim_working_set();
        let mut next_trim = Instant::now() + Duration::from_secs(30);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => {
                    if Instant::now() >= next_trim {
                        crate::win32::trim_working_set();
                        next_trim = Instant::now() + Duration::from_secs(30);
                    }
                    thread::sleep(Duration::from_millis(500));
                }
                Err(e) => break Err(e),
            }
        };
        match status {
            Ok(status) => {
                let code = status.code();
                pm_log(
                    LEVEL_INFO,
                    &format!("worker pid={} exited code={:?}", pid, code),
                );
                if !should_restart(code) {
                    pm_log(LEVEL_INFO, "worker exited cleanly; supervisor stopping");
                    return 0;
                }
                pm_log(
                    LEVEL_WARN,
                    &format!("worker crashed; restarting after {}s", restart_delay_secs(attempt)),
                );
            }
            Err(e) => {
                pm_log(
                    LEVEL_ERROR,
                    &format!("failed waiting for worker: {}", e),
                );
            }
        }

        thread::sleep(Duration::from_secs(restart_delay_secs(attempt)));
        attempt = attempt.saturating_add(1);
    }
}
