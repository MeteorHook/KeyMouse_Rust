use crate::config::Config;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const LEVEL_DEBUG: u8 = 0;
pub const LEVEL_INFO: u8 = 1;
pub const LEVEL_WARN: u8 = 2;
pub const LEVEL_ERROR: u8 = 3;

#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut SystemTime);
}

struct Logger {
    level: u8,
    main_path: PathBuf,
    error_path: PathBuf,
    max_size: u64,
    backups: u32,
    lock: Mutex<()>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

pub fn init(config: &Config) {
    let main_path = config.resolve_path(&config.log_file_path);
    let error_path = config.resolve_path(&config.error_log_file);
    if let Some(parent) = main_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Some(parent) = error_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let logger = Logger {
        level: config.log_level,
        main_path,
        error_path,
        max_size: config.log_max_size,
        backups: config.log_backup_count,
        lock: Mutex::new(()),
    };
    let _ = LOGGER.set(logger);
}

fn level_name(level: u8) -> &'static str {
    match level {
        LEVEL_DEBUG => "DEBUG",
        LEVEL_INFO => "INFO",
        LEVEL_WARN => "WARN",
        _ => "ERROR",
    }
}

fn timestamp() -> String {
    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.year, st.month, st.day, st.hour, st.minute, st.second, st.milliseconds
    )
}

fn format_line(level: u8, message: &str) -> String {
    format!("{} [{}] {}\r\n", timestamp(), level_name(level), message)
}

fn numbered_path(path: &Path, index: u32) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(format!(".{}", index));
    PathBuf::from(os)
}

fn rotate_if_needed(path: &Path, max_size: u64, backups: u32, incoming: usize) {
    if max_size == 0 || backups == 0 {
        return;
    }
    let current = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if current + incoming as u64 <= max_size {
        return;
    }
    for i in (1..=backups).rev() {
        let src = if i == 1 {
            path.to_path_buf()
        } else {
            numbered_path(path, i - 1)
        };
        let dst = numbered_path(path, i);
        if src.exists() {
            let _ = fs::remove_file(&dst);
            let _ = fs::rename(&src, &dst);
        }
    }
}

pub fn append_to_file(
    path: &Path,
    level: u8,
    message: &str,
    max_size: u64,
    backups: u32,
) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let line = format_line(level, message);
    rotate_if_needed(path, max_size, backups, line.len());
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn write_target(logger: &Logger, path: &Path, level: u8, message: &str) {
    let _guard = logger.lock.lock().unwrap_or_else(|e| e.into_inner());
    append_to_file(path, level, message, logger.max_size, logger.backups);
}

pub fn log(level: u8, message: &str) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    if level < logger.level {
        return;
    }
    write_target(logger, &logger.main_path, level, message);
    if level >= LEVEL_WARN {
        write_target(logger, &logger.error_path, level, message);
    }
}

pub fn debug(message: &str) {
    log(LEVEL_DEBUG, message);
}

pub fn info(message: &str) {
    log(LEVEL_INFO, message);
}

pub fn warn(message: &str) {
    log(LEVEL_WARN, message);
}

pub fn error(message: &str) {
    log(LEVEL_ERROR, message);
}

pub fn log_to_path(path: &Path, level: u8, message: &str, max_size: u64, backups: u32) {
    append_to_file(path, level, message, max_size, backups);
}
