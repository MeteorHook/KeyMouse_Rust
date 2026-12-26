use crate::autostart;
use crate::config::Config;
use crate::logic::{self, Rect};
use std::ffi::OsStr;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

const WM_APP_TRAY: u32 = 0x8000 + 1;
const WM_PAINT: u32 = 0x000F;
const WM_DESTROY: u32 = 0x0002;

const WS_POPUP: u32 = 0x80000000;
const WS_EX_LAYERED: u32 = 0x00080000;
const WS_EX_TRANSPARENT: u32 = 0x00000020;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_EX_TOPMOST: u32 = 0x00000008;
const LWA_ALPHA: u32 = 0x00000002;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const MONITOR_DEFAULTTONEAREST: u32 = 2;

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_INFO: u32 = 0x10;
const NIIF_INFO: u32 = 0x01;

const MF_STRING: u32 = 0x0000;
const MF_CHECKED: u32 = 0x0008;
const MF_SEPARATOR: u32 = 0x0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;

static OVERLAY_HWND: OnceLock<isize> = OnceLock::new();
static GRID_RECT: Mutex<Rect> = Mutex::new(Rect::new(0, 0, 0, 0));
static REGION_ACTIVE: AtomicBool = AtomicBool::new(false);
static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_STATE: AtomicU8 = AtomicU8::new(0);
static TRAY_ICONS: OnceLock<(isize, isize)> = OnceLock::new();
static APP_ICON: OnceLock<isize> = OnceLock::new();

pub static TOGGLE_MODE: OnceLock<fn()> = OnceLock::new();
pub static DISABLE_MODE: OnceLock<fn()> = OnceLock::new();
pub static OPEN_CONFIG: OnceLock<fn()> = OnceLock::new();
pub static EXIT_APP: OnceLock<fn()> = OnceLock::new();

type WndProc = extern "system" fn(isize, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RectWin {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<WndProc>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: isize,
    h_icon: isize,
    h_cursor: isize,
    hbr_background: isize,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: isize,
}

#[repr(C)]
#[derive(Default)]
struct PaintStruct {
    hdc: isize,
    f_erase: i32,
    rc_paint: RectWin,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: isize,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: isize,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: Guid,
    h_balloon_icon: isize,
}

impl Default for NotifyIconDataW {
    fn default() -> Self {
        Self {
            cb_size: mem::size_of::<Self>() as u32,
            hwnd: 0,
            u_id: 0,
            u_flags: 0,
            u_callback_message: 0,
            h_icon: 0,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: Guid::default(),
            h_balloon_icon: 0,
        }
    }
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: i32,
    y_hotspot: i32,
    hbm_mask: isize,
    hbm_color: isize,
}

#[repr(C)]
struct MonitorInfoExW {
    cb_size: u32,
    rc_monitor: RectWin,
    rc_work: RectWin,
    dw_flags: u32,
    sz_device: [u16; 32],
}

impl Default for MonitorInfoExW {
    fn default() -> Self {
        Self {
            cb_size: mem::size_of::<Self>() as u32,
            rc_monitor: RectWin::default(),
            rc_work: RectWin::default(),
            dw_flags: 0,
            sz_device: [0; 32],
        }
    }
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lp_wnd_class: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        hwnd_parent: isize,
        h_menu: isize,
        h_instance: isize,
        lp_param: *const std::ffi::c_void,
    ) -> isize;
    fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn DestroyWindow(hwnd: isize) -> i32;
    fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
    fn UpdateWindow(hwnd: isize) -> i32;
    fn MoveWindow(hwnd: isize, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    fn SetLayeredWindowAttributes(hwnd: isize, cr_key: u32, alpha: u8, flags: u32) -> i32;
    fn BeginPaint(hwnd: isize, lp_paint: *mut PaintStruct) -> isize;
    fn EndPaint(hwnd: isize, lp_paint: *const PaintStruct) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> isize;
    fn GetMonitorInfoW(h_monitor: isize, lp_monitor_info: *mut MonitorInfoExW) -> i32;
    fn CreatePopupMenu() -> isize;
    fn DestroyMenu(menu: isize) -> i32;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: isize,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: isize,
        rect: *const std::ffi::c_void,
    ) -> i32;
    fn CreateIconFromResourceEx(
        resource: *const u8,
        size: u32,
        is_icon: i32,
        version: u32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> isize;
    fn CreateIconIndirect(icon_info: *const IconInfo) -> isize;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn LoadIconW(instance: isize, name: *const u16) -> isize;
    fn PostQuitMessage(exit_code: i32);
}

#[link(name = "gdi32")]
extern "system" {
    fn CreatePen(style: i32, width: i32, color: u32) -> isize;
    fn CreateSolidBrush(color: u32) -> isize;
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn DeleteDC(hdc: isize) -> i32;
    fn CreateCompatibleBitmap(hdc: isize, width: i32, height: i32) -> isize;
    fn CreateBitmap(
        width: i32,
        height: i32,
        planes: u32,
        bits_per_pixel: u32,
        bits: *const std::ffi::c_void,
    ) -> isize;
    fn SetPixel(hdc: isize, x: i32, y: i32, color: u32) -> u32;
    fn Ellipse(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn Rectangle(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn RoundRect(
        hdc: isize,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn SelectObject(hdc: isize, hgdiobj: isize) -> isize;
    fn DeleteObject(hgdiobj: isize) -> i32;
    fn MoveToEx(hdc: isize, x: i32, y: i32, lp_point: *mut std::ffi::c_void) -> i32;
    fn LineTo(hdc: isize, x: i32, y: i32) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
    fn ShellExecuteW(
        hwnd: isize,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> isize;
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((b as u32) << 16) | ((g as u32) << 8) | r as u32
}

fn embedded_icon() -> isize {
    const ICO: &[u8] = include_bytes!("../assets/keymouse.ico");
    let count = u16::from_le_bytes([ICO[4], ICO[5]]);
    let mut chosen: Option<(usize, u32, i32, i32)> = None;

    for index in 0..count as usize {
        let entry = 6 + index * 16;
        let width = ICO[entry] as i32;
        let height = ICO[entry + 1] as i32;
        let size = u32::from_le_bytes([
            ICO[entry + 8],
            ICO[entry + 9],
            ICO[entry + 10],
            ICO[entry + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            ICO[entry + 12],
            ICO[entry + 13],
            ICO[entry + 14],
            ICO[entry + 15],
        ]) as usize;
        if offset + size > ICO.len() {
            continue;
        }
        if (32..=48).contains(&width) {
            chosen = Some((offset, size as u32, width, height));
            break;
        }
        if chosen.is_none() {
            chosen = Some((offset, size as u32, if width == 0 { 256 } else { width }, if height == 0 { 256 } else { height }));
        }
    }

    if let Some((offset, size, cx, cy)) = chosen {
        let icon = unsafe { CreateIconFromResourceEx(ICO[offset..].as_ptr(), size, 1, 0x00030000, cx, cy, 0) };
        if icon != 0 {
            return icon;
        }
    }
    unsafe { LoadIconW(0, 325usize as *const u16) }
}

pub fn app_icon() -> isize {
    *APP_ICON.get_or_init(embedded_icon)
}

fn fill_wide<const N: usize>(slot: &mut [u16; N], text: &str) {
    slot.fill(0);
    for (dst, src) in slot.iter_mut().zip(wide(text)) {
        *dst = src;
    }
}

fn inside_rounded(x: i32, y: i32) -> bool {
    let left = 2;
    let top = 2;
    let right = 30;
    let bottom = 30;
    let radius = 6;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    let cx = if x < left + radius {
        left + radius
    } else if x >= right - radius {
        right - radius - 1
    } else {
        x
    };
    let cy = if y < top + radius {
        top + radius
    } else if y >= bottom - radius {
        bottom - radius - 1
    } else {
        y
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}

fn make_tray_icon(active: bool) -> isize {
    unsafe {
        let screen = GetDC(0);
        if screen == 0 {
            return 0;
        }
        let color_dc = CreateCompatibleDC(screen);
        let color_bmp = CreateCompatibleBitmap(screen, 32, 32);
        let old_bmp = SelectObject(color_dc, color_bmp);

        let bg_brush = CreateSolidBrush(rgb(6, 8, 10));
        let bg_pen = CreatePen(0, 1, rgb(6, 8, 10));
        let old_brush = SelectObject(color_dc, bg_brush);
        let old_pen = SelectObject(color_dc, bg_pen);
        RoundRect(color_dc, 2, 2, 30, 30, 8, 8);
        SelectObject(color_dc, old_brush);
        SelectObject(color_dc, old_pen);
        DeleteObject(bg_brush);
        DeleteObject(bg_pen);

        if active {
            let pen = CreatePen(0, 1, rgb(0, 90, 12));
            let brush = CreateSolidBrush(rgb(0, 235, 35));
            let prev_pen = SelectObject(color_dc, pen);
            let prev_brush = SelectObject(color_dc, brush);
            Rectangle(color_dc, 8, 8, 24, 24);
            let inner_brush = CreateSolidBrush(rgb(90, 255, 110));
            SelectObject(color_dc, inner_brush);
            Rectangle(color_dc, 11, 11, 21, 21);
            SelectObject(color_dc, prev_brush);
            SelectObject(color_dc, prev_pen);
            DeleteObject(inner_brush);
            DeleteObject(brush);
            DeleteObject(pen);
        } else {
            let pen = CreatePen(0, 1, rgb(82, 88, 94));
            let brush = CreateSolidBrush(rgb(132, 138, 144));
            let prev_pen = SelectObject(color_dc, pen);
            let prev_brush = SelectObject(color_dc, brush);
            Ellipse(color_dc, 9, 9, 23, 23);
            let inner_brush = CreateSolidBrush(rgb(174, 179, 184));
            SelectObject(color_dc, inner_brush);
            Ellipse(color_dc, 12, 12, 20, 20);
            SelectObject(color_dc, prev_brush);
            SelectObject(color_dc, prev_pen);
            DeleteObject(inner_brush);
            DeleteObject(brush);
            DeleteObject(pen);
        }

        SelectObject(color_dc, old_bmp);
        DeleteDC(color_dc);
        ReleaseDC(0, screen);

        let mask_dc = CreateCompatibleDC(0);
        let mask_bmp = CreateBitmap(32, 32, 1, 1, ptr::null());
        let old_mask = SelectObject(mask_dc, mask_bmp);
        for y in 0..32 {
            for x in 0..32 {
                let color = if inside_rounded(x, y) { 0 } else { 0x00FFFFFF };
                SetPixel(mask_dc, x, y, color);
            }
        }
        SelectObject(mask_dc, old_mask);
        DeleteDC(mask_dc);

        let info = IconInfo {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask: mask_bmp,
            hbm_color: color_bmp,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color_bmp);
        DeleteObject(mask_bmp);
        icon
    }
}

fn tray_icons() -> (isize, isize) {
    *TRAY_ICONS.get_or_init(|| {
        let fallback = app_icon();
        let normal = make_tray_icon(false);
        let active = make_tray_icon(true);
        (
            if normal != 0 { normal } else { fallback },
            if active != 0 { active } else { fallback },
        )
    })
}

const TRAY_ACTIVE_BIT: u8 = 0x01;
const TRAY_COMMAND_BIT: u8 = 0x02;
const TRAY_REGION_BIT: u8 = 0x04;

pub fn update_tray_mode(active: bool) {
    update_tray_state(active, false, false);
}

pub fn update_tray_state(active: bool, command_mode: bool, region_select: bool) {
    let hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if hwnd == 0 {
        return;
    }
    let mut state = 0u8;
    if active {
        state |= TRAY_ACTIVE_BIT;
    }
    if command_mode {
        state |= TRAY_COMMAND_BIT;
    }
    if region_select {
        state |= TRAY_REGION_BIT;
    }
    if TRAY_STATE.swap(state, Ordering::SeqCst) == state {
        return;
    }
    let icons = tray_icons();
    let mut data = NotifyIconDataW::default();
    data.hwnd = hwnd;
    data.u_id = 1;
    data.u_flags = NIF_ICON | NIF_TIP;
    data.h_icon = if active { icons.1 } else { icons.0 };
    let tip = if region_select {
        "KeyMouse - 区域选择模式"
    } else if command_mode {
        "KeyMouse - 命令模式 (Esc 退出)"
    } else if active {
        "KeyMouse - MOUSE_CONTROL 模式"
    } else {
        "KeyMouse - NORMAL 模式"
    };
    fill_wide(&mut data.sz_tip, tip);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &mut data);
    }
}

pub fn show_startup_notification() {
    let hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if hwnd == 0 {
        return;
    }
    let mut data = NotifyIconDataW::default();
    data.hwnd = hwnd;
    data.u_id = 1;
    data.u_flags = NIF_INFO;
    data.dw_info_flags = NIIF_INFO;
    fill_wide(&mut data.sz_info_title, "KeyMouse");
    fill_wide(
        &mut data.sz_info,
        "KeyMouse 已启动，按 Alt+A 切换控制模式",
    );
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &mut data);
    }
}

fn add_tray_icon(hwnd: isize) {
    let (normal_icon, _) = tray_icons();
    let mut data = NotifyIconDataW::default();
    data.hwnd = hwnd;
    data.u_id = 1;
    data.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.u_callback_message = WM_APP_TRAY;
    data.h_icon = normal_icon;
    fill_wide(&mut data.sz_tip, "KeyMouse - NORMAL 模式");
    TRAY_HWND.store(hwnd, Ordering::SeqCst);
    TRAY_STATE.store(0, Ordering::SeqCst);
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &mut data);
    }
}

fn remove_tray_icon(hwnd: isize) {
    let mut data = NotifyIconDataW::default();
    data.hwnd = hwnd;
    data.u_id = 1;
    TRAY_HWND.store(0, Ordering::SeqCst);
    TRAY_STATE.store(0, Ordering::SeqCst);
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &mut data);
    }
}

fn draw_grid(hwnd: isize) {
    let rect = *GRID_RECT.lock().unwrap();
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return;
    }

    unsafe {
        let mut paint = PaintStruct::default();
        let hdc = BeginPaint(hwnd, &mut paint);
        let pen = CreatePen(0, 4, rgb(90, 200, 255));
        let old = SelectObject(hdc, pen);
        for i in 1..3 {
            // The overlay window is positioned at the monitor origin, so paint in
            // client coordinates (0..width, 0..height), not screen coordinates.
            let x = i * width / 3;
            MoveToEx(hdc, x, 0, ptr::null_mut());
            LineTo(hdc, x, height);
            let y = i * height / 3;
            MoveToEx(hdc, 0, y, ptr::null_mut());
            LineTo(hdc, width, y);
        }
        SelectObject(hdc, old);
        DeleteObject(pen);
        EndPaint(hwnd, &paint);
    }
}

fn toggle_autostart() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let enabled = autostart::is_enabled_for(autostart::VALUE_NAME, &exe);
    let target = !enabled;
    let result = if target {
        autostart::enable(autostart::VALUE_NAME, &exe)
    } else {
        autostart::disable(autostart::VALUE_NAME)
    };
    if result.is_ok() {
        if let Some(path) = CONFIG_PATH.get() {
            let _ = Config::set_autostart_in_file(path, target);
        }
        crate::outln!("[KeyMouse] autostart set to {}", target);
    }
}

fn open_config() {
    let Some(path) = CONFIG_PATH.get() else {
        return;
    };
    if let Some(handler) = DISABLE_MODE.get() {
        handler();
    }
    let quoted = format!("\"{}\"", path.display());
    unsafe {
        ShellExecuteW(
            0,
            wide("open").as_ptr(),
            wide("notepad.exe").as_ptr(),
            wide(&quoted).as_ptr(),
            ptr::null(),
            1,
        );
    }
}

fn show_tray_menu(hwnd: isize) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            DestroyMenu(menu);
            return;
        };
        let checked = if autostart::is_enabled_for(autostart::VALUE_NAME, &exe) {
            MF_CHECKED
        } else {
            0
        };

        AppendMenuW(menu, MF_STRING, 1, wide("切换控制模式").as_ptr());
        AppendMenuW(menu, MF_STRING | checked, 2, wide("开机自启").as_ptr());
        AppendMenuW(menu, MF_STRING, 3, wide("配置...").as_ptr());
        AppendMenuW(menu, MF_STRING, 4, wide("直接编辑 config.ini").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, 5, wide("退出").as_ptr());

        let mut cursor = Point::default();
        GetCursorPos(&mut cursor);
        SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(menu);

        match command {
            1 => {
                if let Some(handler) = TOGGLE_MODE.get() {
                    handler();
                }
            }
            2 => toggle_autostart(),
            3 => {
                if let Some(handler) = OPEN_CONFIG.get() {
                    handler();
                }
            }
            4 => open_config(),
            5 => {
                if let Some(handler) = EXIT_APP.get() {
                    handler();
                }
            }
            _ => {}
        }
    }
}

extern "system" fn wnd_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_PAINT => {
            if REGION_ACTIVE.load(Ordering::SeqCst) {
                draw_grid(hwnd);
            }
            0
        }
        WM_APP_TRAY => {
            let mouse_msg = (l_param as u32) & 0xFFFF;
            if mouse_msg == 0x0205 || mouse_msg == 0x0204 {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

pub fn set_config_path(path: PathBuf) {
    let _ = CONFIG_PATH.set(path);
}

pub fn init(h_instance: isize) -> Result<isize, String> {
    let class_name = wide("KeyMouseRustOverlay");
    let wc = WndClassExW {
        cb_size: mem::size_of::<WndClassExW>() as u32,
        style: 0,
        lpfn_wnd_proc: Some(wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 0,
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
        h_icon_sm: 0,
    };
    unsafe {
        // Per-monitor DPI aware v2, so cursor/monitor coordinates are physical pixels.
        SetProcessDpiAwarenessContext(-4isize);
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_name.as_ptr(),
            wide("KeyMouseRustOverlay").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            0,
            0,
            h_instance,
            ptr::null(),
        );
        if hwnd == 0 {
            return Err("CreateWindowExW failed".to_string());
        }
        let _ = OVERLAY_HWND.set(hwnd);
        SetLayeredWindowAttributes(hwnd, 0, 110, LWA_ALPHA);
        add_tray_icon(hwnd);
        Ok(hwnd)
    }
}

pub fn show_region_overlay() {
    let Some(hwnd) = OVERLAY_HWND.get().copied() else {
        return;
    };
    unsafe {
        let mut cursor = Point::default();
        if GetCursorPos(&mut cursor) == 0 {
            return;
        }
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MonitorInfoExW::default();
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let r = info.rc_monitor;
        *GRID_RECT.lock().unwrap() = Rect::new(r.left, r.top, r.right, r.bottom);
        REGION_ACTIVE.store(true, Ordering::SeqCst);
        MoveWindow(hwnd, r.left, r.top, r.right - r.left, r.bottom - r.top, 1);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
    }
}

pub fn hide_region_overlay() {
    REGION_ACTIVE.store(false, Ordering::SeqCst);
    if let Some(hwnd) = OVERLAY_HWND.get().copied() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn grid_rect() -> Rect {
    *GRID_RECT.lock().unwrap()
}

pub fn region_active() -> bool {
    REGION_ACTIVE.load(Ordering::SeqCst)
}

pub fn select_cell(digit: u32) -> Option<(i32, i32)> {
    if !(1..=9).contains(&digit) {
        return None;
    }
    let (x, y) = logic::grid_cell_center(grid_rect(), digit);
    unsafe {
        SetCursorPos(x, y);
    }
    Some((x, y))
}

pub fn request_exit() {
    if let Some(hwnd) = OVERLAY_HWND.get().copied() {
        unsafe {
            DestroyWindow(hwnd);
        }
    } else {
        unsafe {
            PostQuitMessage(0);
        }
    }
}
