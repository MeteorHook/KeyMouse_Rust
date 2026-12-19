use std::ffi::OsStr;
use std::io;
use std::os::raw::c_void;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

const ERROR_ALREADY_EXISTS: u32 = 183;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(
        lp_mutex_attributes: *const c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> isize;
    fn GetLastError() -> u32;
    fn ReleaseMutex(h_mutex: isize) -> i32;
    fn CloseHandle(h_object: isize) -> i32;
}

pub struct SingleInstance {
    handle: isize,
}

impl SingleInstance {
    pub fn acquire(name: &str) -> io::Result<Option<Self>> {
        let wide: Vec<u16> = OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let handle = CreateMutexW(ptr::null(), 1, wide.as_ptr());
            if handle == 0 {
                return Err(io::Error::last_os_error());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return Ok(None);
            }
            Ok(Some(Self { handle }))
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.handle);
            CloseHandle(self.handle);
        }
    }
}
