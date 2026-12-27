use crate::autostart;
use crate::config::Config;
use crate::logic::{self, Rect};
use std::ffi::OsStr;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const WM_APP_TRAY: u32 = 0x8000 + 1;
const WM_APP_TOAST: u32 = 0x8000 + 2;
const WM_APP_CMD_TOAST: u32 = 0x8000 + 3;
const WM_PAINT: u32 = 0x000F;
const WM_DESTROY: u32 = 0x0002;
const WM_TIMER: u32 = 0x0113;
const WM_ERASEBKGND: u32 = 0x0014;

const WS_POPUP: u32 = 0x80000000;
const WS_EX_LAYERED: u32 = 0x00080000;
const WS_EX_TRANSPARENT: u32 = 0x00000020;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_NOACTIVATE: u32 = 0x08000000;
const LWA_ALPHA: u32 = 0x00000002;
const ULW_ALPHA: u32 = 0x00000002;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const MONITOR_DEFAULTTOPRIMARY: u32 = 1;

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
static TRAY_ICONS: OnceLock<(isize, isize, isize, isize)> = OnceLock::new();
static APP_ICON: OnceLock<isize> = OnceLock::new();
static TOAST_HWND: AtomicIsize = AtomicIsize::new(0);
/// hook 线程产生 (序号, 文本, 颜色) 快照，UI 线程按序号消费，避免两线程交错导致内容丢失
static TOAST_PENDING: Mutex<Option<(u64, String, u32)>> = Mutex::new(None);
static TOAST_SEQ: AtomicU64 = AtomicU64::new(0);
static TOAST_DRAWN_SEQ: AtomicU64 = AtomicU64::new(0);
static TOAST_SIZE: Mutex<(i32, i32)> = Mutex::new((0, 0));
static TOAST_POS: Mutex<(i32, i32)> = Mutex::new((0, 0));
/// 命令模式备注 toast（显示在模式 toast 下方）
static CMD_TOAST_HWND: AtomicIsize = AtomicIsize::new(0);
static CMD_TOAST_TEXT: Mutex<String> = Mutex::new(String::new());
static CMD_TOAST_SIZE: Mutex<(i32, i32)> = Mutex::new((0, 0));
static CMD_TOAST_POS: Mutex<(i32, i32)> = Mutex::new((0, 0));
/// 命令备注文字：与模式 toast 的命令绿同色
const CMD_TOAST_COLOR: u32 = rgb(90, 230, 110);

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
struct Size {
    cx: i32,
    cy: i32,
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
#[derive(Clone, Copy)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

impl Default for BitmapInfoHeader {
    fn default() -> Self {
        Self {
            bi_size: 0,
            bi_width: 0,
            bi_height: 0,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0, // BI_RGB
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        }
    }
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct BlendFunction {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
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
    fn SetTimer(hwnd: isize, id: usize, ms: u32, proc_: isize) -> usize;
    fn KillTimer(hwnd: isize, id: usize) -> i32;
    fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn GetDpiForWindow(hwnd: isize) -> u32;
    fn UpdateLayeredWindow(
        hwnd: isize,
        hdc_dst: isize,
        ppt_dst: *const Point,
        psize: *const Size,
        hdc_src: isize,
        ppt_src: *const Point,
        cr_key: u32,
        pblend: *const BlendFunction,
        dw_flags: u32,
    ) -> i32;
    fn ValidateRect(hwnd: isize, rect: *const std::ffi::c_void) -> i32;
}

extern "system" {
    fn GetLastError() -> u32;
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
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face_name: *const u16,
    ) -> isize;
    fn GetTextExtentPoint32W(hdc: isize, text: *const u16, len: i32, size: *mut Size) -> i32;
    fn TextOutW(hdc: isize, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn SetTextColor(hdc: isize, color: u32) -> u32;
    fn SetBkMode(hdc: isize, mode: i32) -> i32;
    fn GetStockObject(index: i32) -> isize;
    fn CreateDIBSection(
        hdc: isize,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut u8,
        h_section: isize,
        offset: u32,
    ) -> isize;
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

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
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

fn make_tray_icon(mode: u8) -> isize {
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

        if mode == 0 {
            // 普通模式：灰色圆点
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
        } else {
            // 激活模式：方块，颜色随模式变化
            // 1=控制模式黄 / 2=命令模式绿 / 3=区域选择模式蓝
            let (pen_c, fill_c, inner_c) = match mode {
                1 => (rgb(110, 85, 0), rgb(245, 200, 40), rgb(255, 235, 110)),
                2 => (rgb(0, 90, 12), rgb(0, 235, 35), rgb(90, 255, 110)),
                _ => (rgb(0, 50, 90), rgb(40, 160, 235), rgb(120, 205, 255)),
            };
            let pen = CreatePen(0, 1, pen_c);
            let brush = CreateSolidBrush(fill_c);
            let prev_pen = SelectObject(color_dc, pen);
            let prev_brush = SelectObject(color_dc, brush);
            Rectangle(color_dc, 8, 8, 24, 24);
            let inner_brush = CreateSolidBrush(inner_c);
            SelectObject(color_dc, inner_brush);
            Rectangle(color_dc, 11, 11, 21, 21);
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

fn tray_icons() -> (isize, isize, isize, isize) {
    *TRAY_ICONS.get_or_init(|| {
        let fallback = app_icon();
        // 0=普通(灰) 1=控制(黄) 2=命令(绿) 3=区域选择(蓝)
        let normal = make_tray_icon(0);
        let control = make_tray_icon(1);
        let command = make_tray_icon(2);
        let region = make_tray_icon(3);
        let pick = |icon: isize| if icon != 0 { icon } else { fallback };
        (pick(normal), pick(control), pick(command), pick(region))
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
    data.h_icon = if region_select {
        icons.3
    } else if command_mode {
        icons.2
    } else if active {
        icons.1
    } else {
        icons.0
    };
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
    // 模式实际变化时，屏幕左上角高亮显示当前模式 1 秒
    let toast = TOAST_HWND.load(Ordering::SeqCst);
    if toast != 0 {
        let seq = TOAST_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        *TOAST_PENDING.lock().unwrap() = Some((
            seq,
            toast_label(active, command_mode, region_select).to_string(),
            toast_color(active, command_mode, region_select),
        ));
        unsafe {
            PostMessageW(toast, WM_APP_TOAST, seq as usize, 0);
        }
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
    let (normal_icon, _, _, _) = tray_icons();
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

/// 网格线条与数字徽标的常量 alpha（预乘进每个像素）
const GRID_LINE_ALPHA: u32 = 150;
const GRID_BADGE_ALPHA: u32 = 230;
const NULL_BRUSH: i32 = 5; // GetStockObject 空画刷：圆环只描边不填充

fn draw_grid(hwnd: isize) {
    let rect = *GRID_RECT.lock().unwrap();
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return;
    }

    unsafe {
        let screen = GetDC(0);
        if screen == 0 {
            return;
        }
        let mem_dc = CreateCompatibleDC(screen);
        let mut bits: *mut u8 = ptr::null_mut();
        let bi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: width,
                bi_height: -height, // 自上而下
                ..Default::default()
            },
            bmi_colors: [0; 1],
        };
        let dib = CreateDIBSection(mem_dc, &bi, 1, &mut bits, 0, 0); // 1 = DIB_RGB_COLORS
        if dib == 0 || bits.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(0, screen);
            return;
        }
        let old_bmp = SelectObject(mem_dc, dib);
        // DIB 初始为全 0（全透明），GDI 只写内容像素

        let accent = rgb(90, 200, 255);
        let digit_r = ((width.min(height) / 3 / 4) as f64).round() as i32;
        let digit_r = digit_r.clamp(24, 72);

        // 九宫格分区线
        let pen = CreatePen(0, 4, accent);
        let old_pen = SelectObject(mem_dc, pen);
        for i in 1..3 {
            let x = i * width / 3;
            MoveToEx(mem_dc, x, 0, ptr::null_mut());
            LineTo(mem_dc, x, height);
            let y = i * height / 3;
            MoveToEx(mem_dc, 0, y, ptr::null_mut());
            LineTo(mem_dc, width, y);
        }
        SelectObject(mem_dc, old_pen);
        DeleteObject(pen);

        // 空心圆形数字徽标：主题蓝描边圆环（不填充）+ 同色数字（按文本尺寸精确居中）
        let badge_pen = CreatePen(0, 2, accent);
        let null_brush = GetStockObject(NULL_BRUSH);
        let old_bpen = SelectObject(mem_dc, badge_pen);
        let old_bbrush = SelectObject(mem_dc, null_brush);
        let font = CreateFontW(
            -(digit_r * 9 / 8),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            4, // ANTIALIASED_QUALITY（透明底上用灰度抗锯齿，避免 ClearType 彩边）
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let old_font = SelectObject(mem_dc, font);
        SetBkMode(mem_dc, 1); // TRANSPARENT
        SetTextColor(mem_dc, accent);
        let mut centers: Vec<(i32, i32)> = Vec::new();
        for digit in 1..=9u32 {
            let (sx, sy) = crate::logic::grid_cell_center(rect, digit);
            let (cx, cy) = (sx - rect.left, sy - rect.top);
            centers.push((cx, cy));
            Ellipse(
                mem_dc,
                cx - digit_r,
                cy - digit_r,
                cx + digit_r,
                cy + digit_r,
            );
            let label = wide(&digit.to_string());
            let mut size = Size::default();
            GetTextExtentPoint32W(mem_dc, label.as_ptr(), 1, &mut size);
            TextOutW(
                mem_dc,
                cx - size.cx / 2,
                cy - size.cy / 2,
                label.as_ptr(),
                1,
            );
        }
        SelectObject(mem_dc, old_bpen);
        SelectObject(mem_dc, old_bbrush);
        SelectObject(mem_dc, old_font);
        DeleteObject(badge_pen);
        DeleteObject(font);

        // 逐像素 alpha：圆环描边 > 圆内数字笔画（按像素是否被 GDI 写过）> 分区线 > 全透明。
        // 整个 surface 每次都完整重写，杜绝分层窗口残留上一帧的残影。
        let stride = (width as usize) * 4;
        let half = 3; // 线条半宽容差（pen 宽 4）
        let line_sq = half * half;
        let outer_sq = (digit_r + 2) * (digit_r + 2);
        let inner_sq = (digit_r - 2) * (digit_r - 2);
        for y in 0..height {
            for x in 0..width {
                let p = bits.add(y as usize * stride + x as usize * 4);
                let mut alpha = 0u32;
                let mut in_disk = false;
                for &(cx, cy) in &centers {
                    let dx = x - cx;
                    let dy = y - cy;
                    let dist_sq = dx * dx + dy * dy;
                    if dist_sq <= outer_sq {
                        in_disk = true;
                        // 圆环（描边笔迹覆盖的范围）不透明，圆内部留给数字笔画
                        if dist_sq >= inner_sq {
                            alpha = GRID_BADGE_ALPHA;
                        }
                        break;
                    }
                }
                if in_disk {
                    if alpha == 0 {
                        // 圆内部：GDI 写过的像素即数字笔画（含抗锯齿边缘）
                        let written =
                            *p != 0 || *p.add(1) != 0 || *p.add(2) != 0;
                        alpha = if written { 255 } else { 0 };
                    }
                } else {
                    for i in 1..3 {
                        let dx = x - i * width / 3;
                        let dy = y - i * height / 3;
                        if dx * dx <= line_sq || dy * dy <= line_sq {
                            alpha = GRID_LINE_ALPHA;
                            break;
                        }
                    }
                }
                if alpha > 0 {
                    *p = ((*p as u32) * alpha / 255) as u8;
                    *p.add(1) = ((*p.add(1) as u32) * alpha / 255) as u8;
                    *p.add(2) = ((*p.add(2) as u32) * alpha / 255) as u8;
                    *p.add(3) = alpha as u8;
                } else {
                    ptr::write_bytes(p, 0, 4);
                }
            }
        }

        let blend = BlendFunction {
            blend_op: 0,             // AC_SRC_OVER
            blend_flags: 0,
            source_constant_alpha: 255,
            alpha_format: 1,         // AC_SRC_ALPHA（逐像素 alpha，预乘）
        };
        let pt_src = Point { x: 0, y: 0 };
        let pt_dst = Point {
            x: rect.left,
            y: rect.top,
        };
        let win_size = Size {
            cx: width,
            cy: height,
        };
        let ok = UpdateLayeredWindow(
            hwnd,
            screen,
            &pt_dst,
            &win_size,
            mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
        if ok == 0 {
            crate::logger::info(&format!(
                "region overlay UpdateLayeredWindow failed, err={}",
                GetLastError()
            ));
        }

        SelectObject(mem_dc, old_bmp);
        DeleteObject(dib);
        DeleteDC(mem_dc);
        ReleaseDC(0, screen);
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
            // 分层窗口内容由 UpdateLayeredWindow 管理，重绘请求只需验证；
            // 兜底：激活状态下同步重绘一次覆盖层
            unsafe {
                ValidateRect(hwnd, ptr::null());
            }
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

// ---------- 模式切换提示（屏幕左上角高亮文字，显示 1 秒） ----------

extern "system" fn toast_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_APP_TOAST => {
            show_toast(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            // 内容完全由 UpdateLayeredWindow 管理，系统重绘请求只需验证即可
            unsafe {
                ValidateRect(hwnd, ptr::null());
            }
            0
        }
        WM_TIMER => {
            if w_param == 1 {
                unsafe {
                    KillTimer(hwnd, 1);
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn toast_dpi(hwnd: isize) -> i32 {
    unsafe { GetDpiForWindow(hwnd) as i32 }.max(96)
}

fn show_toast(hwnd: isize) {
    // 取出本次切换的完整快照（文本+颜色绑定序号），按序号去重，避免快速切换时内容串档
    let (seq, text, accent) = match TOAST_PENDING.lock().unwrap().take() {
        Some(pending) => pending,
        None => return,
    };
    if seq <= TOAST_DRAWN_SEQ.load(Ordering::SeqCst) {
        return;
    }
    TOAST_DRAWN_SEQ.store(seq, Ordering::SeqCst);
    if text.is_empty() {
        return;
    }
    unsafe {
        let dpi = toast_dpi(hwnd);
        let font = CreateFontW(
            -(34 * dpi / 96),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let hdc = GetDC(hwnd);
        let old = SelectObject(hdc, font);
        // 固定画布：按所有标签的最大宽度取尺寸，窗口大小恒定不变，
        // 避免宽/窄 toast 交替时的任何尺寸变化相关残影
        let labels = ["区域选择模式", "命令模式", "控制模式", "普通模式"];
        let mut max_cx = 0;
        let mut max_cy = 0;
        for label in labels {
            let wt = wide(label);
            let mut size = Size::default();
            GetTextExtentPoint32W(hdc, wt.as_ptr(), label.chars().count() as i32, &mut size);
            if size.cx > max_cx {
                max_cx = size.cx;
            }
            if size.cy > max_cy {
                max_cy = size.cy;
            }
        }
        SelectObject(hdc, old);
        ReleaseDC(hwnd, hdc);
        DeleteObject(font);

        let pad_x = 26 * dpi / 96;
        let pad_y = 14 * dpi / 96;
        let w = max_cx + pad_x * 2;
        let h = max_cy + pad_y * 2;
        *TOAST_SIZE.lock().unwrap() = (w, h);

        // 主显示器左上角
        let monitor = MonitorFromPoint(
            Point {
                x: 0,
                y: 0,
            },
            MONITOR_DEFAULTTOPRIMARY,
        );
        let mut info = MonitorInfoExW::default();
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let r = info.rc_monitor;
        let pos_x = r.left + 24 * dpi / 96;
        let pos_y = r.top + 24 * dpi / 96;
        *TOAST_POS.lock().unwrap() = (pos_x, pos_y);
        ShowWindow(hwnd, SW_SHOW);
        draw_toast(hwnd, &text, accent);
        KillTimer(hwnd, 1);
        SetTimer(hwnd, 1, 1000, 0);
    }
}

/// Toast 常量 alpha（预乘进每个像素）
const TOAST_ALPHA: u32 = 235;

fn draw_toast(hwnd: isize, text: &str, accent: u32) {
    let size = *TOAST_SIZE.lock().unwrap();
    let pos = *TOAST_POS.lock().unwrap();
    draw_layered_toast(hwnd, text, accent, true, size, pos, 34);
}

/// 通用分层提示绘制：border=false 时无边框（描边颜色与底色一致），
/// 尺寸/位置/字号由调用方给定（模式 toast 与命令 toast 各自传入）
fn draw_layered_toast(
    hwnd: isize,
    text: &str,
    accent: u32,
    border: bool,
    (w, h): (i32, i32),
    (pos_x, pos_y): (i32, i32),
    font_px: i32,
) {
    if w <= 0 || h <= 0 || text.is_empty() {
        return;
    }
    unsafe {
        let dpi = toast_dpi(hwnd);
        let screen = GetDC(0);
        if screen == 0 {
            return;
        }
        let mem_dc = CreateCompatibleDC(screen);
        let mut bits: *mut u8 = ptr::null_mut();
        let bi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w,
                bi_height: -h, // 自上而下
                ..Default::default()
            },
            bmi_colors: [0; 1],
        };
        let dib = CreateDIBSection(mem_dc, &bi, 1, &mut bits, 0, 0); // 1 = DIB_RGB_COLORS
        if dib == 0 || bits.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(0, screen);
            return;
        }
        let old_bmp = SelectObject(mem_dc, dib);

        // 圆角底 + 可选描边（整面绘制，边界即窗口边界）
        let corner = 7 * dpi / 96;
        let bg = CreateSolidBrush(rgb(24, 28, 36));
        let pen = CreatePen(0, 2, if border { accent } else { rgb(24, 28, 36) });
        let old_brush = SelectObject(mem_dc, bg);
        let old_pen = SelectObject(mem_dc, pen);
        RoundRect(mem_dc, 0, 0, w, h, corner * 2, corner * 2);
        SelectObject(mem_dc, old_brush);
        SelectObject(mem_dc, old_pen);
        DeleteObject(bg);
        DeleteObject(pen);

        SetBkMode(mem_dc, 1); // TRANSPARENT
        SetTextColor(mem_dc, accent);
        let font = CreateFontW(
            -(font_px * dpi / 96),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let old_font = SelectObject(mem_dc, font);
        let wide_text = wide(text);
        let len = text.chars().count() as i32;
        let mut size = Size::default();
        GetTextExtentPoint32W(mem_dc, wide_text.as_ptr(), len, &mut size);
        TextOutW(
            mem_dc,
            (w - size.cx) / 2,
            (h - size.cy) / 2,
            wide_text.as_ptr(),
            len,
        );
        SelectObject(mem_dc, old_font);
        DeleteObject(font);

        // 逐像素 alpha：圆角内 = 常量 alpha 预乘，圆角外 = 全透明。
        // 整个 surface 每次都完整重写，杜绝分层窗口残留上一帧的残影。
        let stride = (w as usize) * 4;
        let radius_sq = corner * corner;
        for y in 0..h {
            for x in 0..w {
                let p = bits.add(y as usize * stride + x as usize * 4);
                let cx = if x < corner {
                    corner
                } else if x >= w - corner {
                    w - corner - 1
                } else {
                    x
                };
                let cy = if y < corner {
                    corner
                } else if y >= h - corner {
                    h - corner - 1
                } else {
                    y
                };
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= radius_sq {
                    *p = ((*p as u32) * TOAST_ALPHA / 255) as u8;
                    *p.add(1) = ((*p.add(1) as u32) * TOAST_ALPHA / 255) as u8;
                    *p.add(2) = ((*p.add(2) as u32) * TOAST_ALPHA / 255) as u8;
                    *p.add(3) = TOAST_ALPHA as u8;
                } else {
                    ptr::write_bytes(p, 0, 4);
                }
            }
        }

        let blend = BlendFunction {
            blend_op: 0,              // AC_SRC_OVER
            blend_flags: 0,
            source_constant_alpha: 255,
            alpha_format: 1,          // AC_SRC_ALPHA（逐像素 alpha，预乘）
        };
        let pt_src = Point {
            x: 0,
            y: 0,
        };
        let pt_dst = Point {
            x: pos_x,
            y: pos_y,
        };
        let win_size = Size {
            cx: w,
            cy: h,
        };
        if UpdateLayeredWindow(
            hwnd,
            screen,
            &pt_dst,
            &win_size,
            mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            crate::logger::info(&format!(
                "toast UpdateLayeredWindow failed, err={}",
                GetLastError()
            ));
        }

        SelectObject(mem_dc, old_bmp);
        DeleteObject(dib);
        DeleteDC(mem_dc);
        ReleaseDC(0, screen);
    }
}

// ---------- 命令模式备注提示（模式 toast 下方，绿色无边框，显示 1 秒） ----------

extern "system" fn cmd_toast_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_APP_CMD_TOAST => {
            show_cmd_toast(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe {
                ValidateRect(hwnd, ptr::null());
            }
            0
        }
        WM_TIMER => {
            if w_param == 1 {
                unsafe {
                    KillTimer(hwnd, 1);
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn show_cmd_toast(hwnd: isize) {
    let text = CMD_TOAST_TEXT.lock().unwrap().clone();
    if text.trim().is_empty() {
        return;
    }
    // 命令 toast 字号比模式 toast（34px）小一档
    const CMD_FONT_PX: i32 = 24;
    unsafe {
        let dpi = toast_dpi(hwnd);
        let font = CreateFontW(
            -(CMD_FONT_PX * dpi / 96),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let hdc = GetDC(hwnd);
        let old = SelectObject(hdc, font);
        let wide_text = wide(&text);
        let mut size = Size::default();
        GetTextExtentPoint32W(hdc, wide_text.as_ptr(), text.chars().count() as i32, &mut size);
        SelectObject(hdc, old);
        ReleaseDC(hwnd, hdc);
        DeleteObject(font);

        let pad_x = 20 * dpi / 96;
        let pad_y = 12 * dpi / 96;
        let w = size.cx + pad_x * 2;
        let h = size.cy + pad_y * 2;
        *CMD_TOAST_SIZE.lock().unwrap() = (w, h);

        // 定位在模式 toast 正下方（模式 toast 尺寸固定画布，位置已知）
        let (mode_x, mode_y) = *TOAST_POS.lock().unwrap();
        let (_, mode_h) = *TOAST_SIZE.lock().unwrap();
        let fallback_h = 72 * dpi / 96;
        let pos_y = mode_y + if mode_h > 0 { mode_h } else { fallback_h } + 8 * dpi / 96;
        *CMD_TOAST_POS.lock().unwrap() = (mode_x, pos_y);

        ShowWindow(hwnd, SW_SHOW);
        draw_layered_toast(
            hwnd,
            &text,
            CMD_TOAST_COLOR,
            false,
            (w, h),
            (mode_x, pos_y),
            CMD_FONT_PX,
        );
        KillTimer(hwnd, 1);
        SetTimer(hwnd, 1, 1000, 0);
    }
}

/// 命令模式宏执行时调用：在模式 toast 下方显示该命令的备注（备注为空则不显示）
pub fn show_command_note(note: &str) {
    let note = note.trim();
    if note.is_empty() {
        return;
    }
    *CMD_TOAST_TEXT.lock().unwrap() = note.to_string();
    let cmd = CMD_TOAST_HWND.load(Ordering::SeqCst);
    if cmd != 0 {
        unsafe {
            PostMessageW(cmd, WM_APP_CMD_TOAST, 0, 0);
        }
    }
}

fn toast_label(active: bool, command_mode: bool, region_select: bool) -> &'static str {
    if region_select {
        "区域选择模式"
    } else if command_mode {
        "命令模式"
    } else if active {
        "控制模式"
    } else {
        "普通模式"
    }
}

/// 模式提示框与托盘图标同步的强调色：控制=黄 命令=绿 区域选择=蓝 普通=银灰
fn toast_color(active: bool, command_mode: bool, region_select: bool) -> u32 {
    if region_select {
        rgb(90, 200, 255)
    } else if command_mode {
        rgb(90, 230, 110)
    } else if active {
        rgb(255, 210, 60)
    } else {
        rgb(190, 196, 204)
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
        add_tray_icon(hwnd);

        // 模式切换提示窗口（隐藏，切换模式时显示 1 秒）
        let toast_class = wide("KeyMouseRustModeToast");
        let toast_wc = WndClassExW {
            cb_size: mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(toast_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: toast_class.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&toast_wc);
        let toast = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            toast_class.as_ptr(),
            wide("KeyMouseRustModeToast").as_ptr(),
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
        if toast != 0 {
            // 注意：toast 用 UpdateLayeredWindow 逐像素 alpha（alpha 235 预乘进位图），
            // 不能再调用 SetLayeredWindowAttributes，二者互斥。
            TOAST_HWND.store(toast, Ordering::SeqCst);
        }

        // 命令模式备注 toast 窗口（同样 ULW 渲染，定位在模式 toast 下方）
        let cmd_class = wide("KeyMouseRustCmdToast");
        let cmd_wc = WndClassExW {
            cb_size: mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(cmd_toast_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: cmd_class.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&cmd_wc);
        let cmd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            cmd_class.as_ptr(),
            wide("KeyMouseRustCmdToast").as_ptr(),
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
        if cmd != 0 {
            CMD_TOAST_HWND.store(cmd, Ordering::SeqCst);
        }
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
        // 分层窗口在未设置内容前 DWM 不派发 WM_PAINT，必须主动绘制
        draw_grid(hwnd);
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
