use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

pub const VALUE_NAME: &str = "KeyMouseRust";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const HKEY_CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
const KEY_READ: u32 = 0x20019;
const KEY_WRITE: u32 = 0x20006;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    fn RegQueryValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    fn RegDeleteValueW(h_key: isize, lp_value_name: *const u16) -> i32;
    fn RegCloseKey(h_key: isize) -> i32;
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn io_result(code: i32) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

pub fn query(value_name: &str) -> Option<String> {
    let sub_key = wide(RUN_KEY);
    let value = wide(value_name);
    let mut key = 0isize;

    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            KEY_READ,
            &mut key,
        ) != ERROR_SUCCESS
        {
            return None;
        }

        let mut value_type = 0u32;
        let mut size = 0u32;
        let code = RegQueryValueExW(
            key,
            value.as_ptr(),
            ptr::null_mut(),
            &mut value_type,
            ptr::null_mut(),
            &mut size,
        );
        if code != ERROR_SUCCESS || size == 0 {
            RegCloseKey(key);
            return None;
        }

        let mut buffer = vec![0u16; (size as usize / 2) + 1];
        let code = RegQueryValueExW(
            key,
            value.as_ptr(),
            ptr::null_mut(),
            &mut value_type,
            buffer.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(key);
        if code != ERROR_SUCCESS {
            return None;
        }

        let units = (size as usize / 2).min(buffer.len());
        let mut text = buffer[..units].to_vec();
        while text.last() == Some(&0) {
            text.pop();
        }
        Some(String::from_utf16_lossy(&text))
    }
}

pub fn enable(value_name: &str, exe: &Path) -> io::Result<()> {
    let sub_key = wide(RUN_KEY);
    let value = wide(value_name);
    let raw = exe.to_string_lossy();
    let data = if raw.contains(' ') {
        format!("\"{}\"", raw)
    } else {
        raw.into_owned()
    };
    let mut bytes = wide(&data);
    let byte_len = bytes.len() * 2;
    let mut key = 0isize;

    unsafe {
        let code = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            KEY_WRITE,
            &mut key,
        );
        io_result(code)?;

        let code = RegSetValueExW(
            key,
            value.as_ptr(),
            0,
            REG_SZ,
            bytes.as_mut_ptr() as *const u8,
            byte_len as u32,
        );
        RegCloseKey(key);
        io_result(code)
    }
}

pub fn disable(value_name: &str) -> io::Result<()> {
    let sub_key = wide(RUN_KEY);
    let value = wide(value_name);
    let mut key = 0isize;

    unsafe {
        let code = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            KEY_WRITE,
            &mut key,
        );
        io_result(code)?;

        let code = RegDeleteValueW(key, value.as_ptr());
        RegCloseKey(key);
        if code == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            io_result(code)
        }
    }
}

fn normalize_path(text: &str) -> String {
    text.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .to_ascii_lowercase()
}

pub fn is_enabled_for(value_name: &str, exe: &Path) -> bool {
    let Some(stored) = query(value_name) else {
        return false;
    };
    normalize_path(&stored) == normalize_path(&exe.to_string_lossy())
}

pub fn sync(value_name: &str, enabled: bool, exe: &Path) -> io::Result<()> {
    if enabled {
        enable(value_name, exe)
    } else {
        disable(value_name)
    }
}
