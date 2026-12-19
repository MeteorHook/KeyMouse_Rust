#![allow(non_snake_case)]

use std::ffi::OsStr;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use crate::config::{MOD_ALT, MOD_CTRL, MOD_SHIFT, MOD_WIN};

pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type HookProc = extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT;

pub const WH_KEYBOARD_LL: i32 = 13;
pub const WM_KEYDOWN: WPARAM = 0x0100;
pub const WM_KEYUP: WPARAM = 0x0101;
pub const WM_SYSKEYDOWN: WPARAM = 0x0104;
pub const WM_SYSKEYUP: WPARAM = 0x0105;

pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_CAPITAL: u32 = 0x14;

pub const MOUSEEVENTF_MOVE: u32 = 0x0001;
pub const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
pub const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
pub const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
pub const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
pub const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
pub const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
pub const MOUSEEVENTF_WHEEL: u32 = 0x0800;
pub const WHEEL_DELTA: u32 = 120;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Default)]
pub struct MSG {
    pub hwnd: isize,
    pub message: u32,
    pub w_param: WPARAM,
    pub l_param: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KBDLLHOOKSTRUCT {
    pub vk_code: u32,
    pub scan_code: u32,
    pub flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOUSEINPUT {
    pub dx: i32,
    pub dy: i32,
    pub mouse_data: u32,
    pub dw_flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KEYBDINPUT {
    pub w_vk: u16,
    pub w_scan: u16,
    pub dw_flags: u32,
    pub time: u32,
    pub dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union INPUT_UNION {
    pub mi: MOUSEINPUT,
    pub ki: KEYBDINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INPUT {
    pub r#type: u32,
    pub u: INPUT_UNION,
}

pub fn mouse_input(flags: u32, dx: i32, dy: i32, mouse_data: u32) -> INPUT {
    INPUT {
        r#type: 0, // INPUT_MOUSE
        u: INPUT_UNION {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouse_data,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

pub fn send_mouse(flags: u32, dx: i32, dy: i32, mouse_data: u32) {
    let input = mouse_input(flags, dx, dy, mouse_data);
    unsafe {
        SendInput(1, &input, mem::size_of::<INPUT>() as i32);
    }
}

fn keyboard_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: 1, // INPUT_KEYBOARD
        u: INPUT_UNION {
            ki: KEYBDINPUT {
                w_vk: vk,
                w_scan: 0,
                dw_flags: if key_up { 0x0002 } else { 0 }, // KEYEVENTF_KEYUP
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

pub fn send_keys(mods: u8, vk: u32) {
    const VK_SHIFT_KEY: u16 = 0x10;
    const VK_CONTROL_KEY: u16 = 0x11;
    const VK_MENU_KEY: u16 = 0x12;
    const VK_LWIN_KEY: u16 = 0x5B;

    let mut modifiers = Vec::new();
    if mods & MOD_CTRL != 0 {
        modifiers.push(VK_CONTROL_KEY);
    }
    if mods & MOD_ALT != 0 {
        modifiers.push(VK_MENU_KEY);
    }
    if mods & MOD_SHIFT != 0 {
        modifiers.push(VK_SHIFT_KEY);
    }
    if mods & MOD_WIN != 0 {
        modifiers.push(VK_LWIN_KEY);
    }

    let mut inputs = Vec::with_capacity(modifiers.len() * 2 + 2);
    for m in &modifiers {
        inputs.push(keyboard_input(*m, false));
    }
    inputs.push(keyboard_input(vk as u16, false));
    inputs.push(keyboard_input(vk as u16, true));
    for m in modifiers.iter().rev() {
        inputs.push(keyboard_input(*m, true));
    }

    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            mem::size_of::<INPUT>() as i32,
        );
    }
}

#[link(name = "user32")]
extern "system" {
    pub fn SetWindowsHookExW(
        id_hook: i32,
        lpfn: Option<HookProc>,
        h_mod: isize,
        dw_thread_id: u32,
    ) -> isize;
    pub fn CallNextHookEx(hhk: isize, n_code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    pub fn UnhookWindowsHookEx(hhk: isize) -> i32;
    pub fn GetMessageW(
        lp_msg: *mut MSG,
        hwnd: isize,
        w_msg_filter_min: u32,
        w_msg_filter_max: u32,
    ) -> i32;
    pub fn GetAsyncKeyState(v_key: i32) -> i16;
    pub fn SendInput(n_inputs: u32, p_inputs: *const INPUT, cb_size: i32) -> u32;
    pub fn TranslateMessage(lp_msg: *mut MSG) -> i32;
    pub fn DispatchMessageW(lp_msg: *const MSG) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
    pub fn GetCurrentProcess() -> isize;
    pub fn SetProcessWorkingSetSize(
        h_process: isize,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(
        hwnd: isize,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn trim_working_set() {
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn relaunch_as_admin(exe: &Path) -> bool {
    let operation = to_wide("runas");
    let file = to_wide(&exe.to_string_lossy());
    let parameters = to_wide("--restarted-as-admin");
    let directory = exe
        .parent()
        .map(|p| to_wide(&p.to_string_lossy()))
        .unwrap_or_default();

    let result = unsafe {
        ShellExecuteW(
            0,
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            directory.as_ptr(),
            1, // SW_SHOWNORMAL
        )
    };
    result as isize > 32
}

pub fn key_down(vk: u32) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

pub fn caps_lock_on() -> bool {
    unsafe { (GetAsyncKeyState(VK_CAPITAL as i32) as u16 & 0x0001) != 0 }
}
