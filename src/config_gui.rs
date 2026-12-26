use crate::autostart;
use crate::config::{self, Action, Combo, Config};
use crate::logger;
use std::collections::HashMap;
use std::ffi::{c_void, OsStr};
use std::fs;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::Mutex;

const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_SETFONT: u32 = 0x0030;
const WM_GETFONT: u32 = 0x0031;
const WM_COMMAND: u32 = 0x0111;
const WM_HSCROLL: u32 = 0x0114;
const WM_NOTIFY: u32 = 0x004E;
const WM_CTLCOLORBTN: u32 = 0x0135;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_CTLCOLOREDIT: u32 = 0x0133;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_MINIMIZEBOX: u32 = 0x00020000;
const WS_CHILD: u32 = 0x40000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CLIPCHILDREN: u32 = 0x02000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_BORDER: u32 = 0x00800000;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_MULTILINE: u32 = 0x0004;
const BS_GROUPBOX: u32 = 0x0007;
const SS_RIGHT: u32 = 0x0002;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const BN_CLICKED: u32 = 0;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETREADONLY: u32 = 0x00FF;
const EM_SETMARGINS: u32 = 0x00D3;
const EM_SETRECT: u32 = 0x00B3;

const TCM_INSERTITEMW: u32 = 0x133E;
const TCM_GETCURSEL: u32 = 0x130B;
const TCN_SELCHANGE: i32 = -551;

const MB_OK: u32 = 0x00000000;
const MB_ICONERROR: u32 = 0x00000010;
const MB_ICONQUESTION: u32 = 0x00000020;
const MB_YESNOCANCEL: u32 = 0x00000003;
const MB_YESNO: u32 = 0x00000004;
const IDYES: isize = 6;
const IDNO: isize = 7;
const EN_CHANGE: u32 = 0x0300;

const WM_CREATE: u32 = 0x0001;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_GETTEXT: u32 = 0x000D;
const WM_GETTEXTLENGTH: u32 = 0x000E;
const WM_PAINT: u32 = 0x000F;
const WM_SETTEXT: u32 = 0x000C;
const WM_DRAWITEM: u32 = 0x002B;
const WM_SETICON: u32 = 0x0080;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSCHAR: u32 = 0x0106;
const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
const WM_IME_COMPOSITION: u32 = 0x010F;
const WM_IME_CHAR: u32 = 0x0E0F;
/// VK_PROCESSKEY：输入法接管按键时 WM_KEYDOWN 报告的伪键码
const VK_PROCESSKEY: u32 = 0xE5;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_TIMER: u32 = 0x0113;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_NCDESTROY: u32 = 0x0082;
const WM_USER: u32 = 0x0400;
/// 捕获输入框焦点丢失的去抖取消定时器：到时焦点仍未回到输入框才真正取消
const KM_CAPTURE_TIMER_ID: usize = 1;
const KM_CAPTURE_CANCEL_DELAY_MS: u32 = 500;

const KM_SLIDER_SET_RANGE: u32 = WM_USER + 0x0101;
const KM_SLIDER_SETPOS: u32 = WM_USER + 0x0102;
const KM_SLIDER_GETPOS: u32 = WM_USER + 0x0103;

const BS_OWNERDRAW: u32 = 0x000B;
const TCS_OWNERDRAWFIXED: u32 = 0x2000;
const ODS_SELECTED: u32 = 0x0001;
const ODT_BUTTON: u32 = 4;

const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const TRANSPARENT_BK: i32 = 1;
const OPAQUE_BK: i32 = 2;
const CF_UNICODETEXT: u32 = 13;
const GWLP_USERDATA: i32 = -21;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;

const ID_TAB: i32 = 100;
const ID_BINDING_BASE: i32 = 1000;
const ID_BIND_SET_BASE: i32 = 4000;
const ID_BINDING_COUNT: i32 = 15;

const ID_AUTOSTART: i32 = 2011;
const ID_RUN_AS_ADMIN: i32 = 2012;
const ID_STARTUP_NOTIFICATION: i32 = 2013;

const ID_SAVE: i32 = 3001;
const ID_SAVE_DEFAULT: i32 = 3002;
const ID_RESTORE_DEFAULT: i32 = 3003;
const ID_CLOSE: i32 = 3004;
const ID_STATUS: i32 = 7001;

const MACRO_ROWS: i32 = 12;
const ID_MACRO_SRC_BASE: i32 = 5000;
const ID_MACRO_TGT_BASE: i32 = 5100;
const ID_MACRO_NOTE_BASE: i32 = 5200;
const ID_MACRO_SRC_BTN_BASE: i32 = 5300;
const ID_MACRO_TGT_BTN_BASE: i32 = 5400;
const ID_MACRO_DEL_BASE: i32 = 5500;

const ID_SLIDER_SPEED: i32 = 6001;
const ID_SLIDER_SHIFT: i32 = 6002;
const ID_SLIDER_CAPS: i32 = 6003;
const ID_SLIDER_SCROLL_INIT: i32 = 6004;
const ID_SLIDER_SCROLL_MAX: i32 = 6005;
const ID_SLIDER_SCROLL_ACCEL: i32 = 6006;
const ID_SLIDER_DELAY: i32 = 6007;
const ID_VAL_SPEED: i32 = 6101;
const ID_VAL_SHIFT: i32 = 6102;
const ID_VAL_CAPS: i32 = 6103;
const ID_VAL_SCROLL_INIT: i32 = 6104;
const ID_VAL_SCROLL_MAX: i32 = 6105;
const ID_VAL_SCROLL_ACCEL: i32 = 6106;
const ID_VAL_DELAY: i32 = 6107;

const ID_LOG_LEVEL: i32 = 6201;
const ID_LOG_MAX_SIZE: i32 = 6202;
const ID_LOG_BACKUP: i32 = 6203;
const ID_LOG_MAX_SIZE_SET: i32 = 6206;
const ID_LOG_FILE: i32 = 6204;
const ID_ERR_LOG_FILE: i32 = 6205;
const ID_PICK_MAIN_LOG: i32 = 6210;
const ID_PICK_ERROR_LOG: i32 = 6211;

const WM_ERASEBKGND: u32 = 0x0014;

const BINDINGS: &[(Action, &str)] = &[
    (Action::MoveUp, "向上移动"),
    (Action::MoveDown, "向下移动"),
    (Action::MoveLeft, "向左移动"),
    (Action::MoveRight, "向右移动"),
    (Action::ScrollUp, "向上滚动"),
    (Action::ScrollDown, "向下滚动"),
    (Action::LeftClick, "左键点击"),
    (Action::RightClick, "右键点击"),
    (Action::MiddleClick, "中键点击"),
    (Action::StickyLeft, "粘性左键"),
    (Action::ToggleModeInternal, "内部切换"),
    (Action::ToggleModeHotkey, "全局热键"),
    (Action::ExitProgram, "退出"),
    (Action::CommandMode, "命令模式"),
    (Action::RegionSelect, "区域选择"),
];

static GUI_OPEN: AtomicBool = AtomicBool::new(false);
static GUI_HWND: AtomicIsize = AtomicIsize::new(0);
/// 设置内容是否被修改且尚未保存（关闭时提示）
static GUI_DIRTY: AtomicBool = AtomicBool::new(false);
/// 程序化写入控件文本时置位：抑制 EN_CHANGE 误标脏（如加载配置、捕获占位符）
static GUI_LOADING: AtomicBool = AtomicBool::new(false);
/// 当前进程是否为 worker（托盘/钩子进程）：设置界面在 worker 内打开时，
/// 重启应用 = 以非 0 退出码结束 worker，supervisor 自动重启并加载新配置
pub static WORKER_PROCESS: AtomicBool = AtomicBool::new(false);
static GUI_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static PAGE_CONTROLS: Mutex<Vec<(isize, usize)>> = Mutex::new(Vec::new());
static CHECK_STATES: std::sync::LazyLock<Mutex<HashMap<i32, bool>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
static CAPTURE_TARGET: AtomicIsize = AtomicIsize::new(0);
static SWALLOW_CHAR: AtomicIsize = AtomicIsize::new(0);
/// 捕获期间被禁用的输入法上下文，结束后恢复
static CAPTURE_IMC: AtomicIsize = AtomicIsize::new(0);
static CAPTURE_ORIGINAL: std::sync::LazyLock<Mutex<String>> =
    std::sync::LazyLock::new(|| Mutex::new(String::new()));
static LOG_LEVEL_INDEX: AtomicUsize = AtomicUsize::new(1);
static LOG_BACKUP_INDEX: AtomicUsize = AtomicUsize::new(3);
static DPI_SCALE_PCT: AtomicUsize = AtomicUsize::new(100);
static GUI_FONT: AtomicIsize = AtomicIsize::new(0);
static GUI_BOLD_FONT: AtomicIsize = AtomicIsize::new(0);

/// Detect display scale percent (100 = 100%, 125 = 125%, etc.).
fn detect_scale_pct() -> usize {
    unsafe {
        // Per-monitor aware so Windows does not bitmap-stretch our window.
        SetProcessDpiAwarenessContext(-4);
        let point = Point { x: 0, y: 0 };
        let monitor = MonitorFromPoint(point, 1); // MONITOR_DEFAULTTOPRIMARY
        let mut scale = 100u32;
        let sf_ret = GetScaleFactorForMonitor(monitor, &mut scale);
        let mut pct = 100usize;
        if sf_ret == 0 && scale > 0 {
            pct = pct.max(scale.clamp(100, 300) as usize);
        }
        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        if GetDpiForMonitor(monitor, 0, &mut dpi_x, &mut dpi_y) == 0 && dpi_x > 0 {
            pct = pct.max(((dpi_x as usize * 100 + 48) / 96).clamp(100, 300));
        }
        let dpi = GetDpiForSystem();
        if dpi > 0 {
            pct = pct.max(((dpi as usize * 100 + 48) / 96).clamp(100, 300));
        }
        pct
    }
}

fn scale_pct() -> usize {
    DPI_SCALE_PCT.load(Ordering::SeqCst)
}

fn sc(v: i32) -> i32 {
    ((v as i64 * scale_pct() as i64 + 50) / 100) as i32
}

fn gui_font() -> isize {
    let font = GUI_FONT.load(Ordering::SeqCst);
    if font != 0 {
        return font;
    }
    let pct = scale_pct() as i32;
    let height = -(11 * pct + 50) / 100;
    let created = unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        )
    };
    let created = if created == 0 {
        unsafe { GetStockObject(17) }
    } else {
        created
    };
    GUI_FONT.store(created, Ordering::SeqCst);
    created
}

fn gui_bold_font() -> isize {
    let font = GUI_BOLD_FONT.load(Ordering::SeqCst);
    if font != 0 {
        return font;
    }
    let pct = scale_pct() as i32;
    let height = -(11 * pct + 50) / 100;
    let created = unsafe {
        CreateFontW(
            height,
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
        )
    };
    let created = if created == 0 {
        unsafe { GetStockObject(17) }
    } else {
        created
    };
    GUI_BOLD_FONT.store(created, Ordering::SeqCst);
    created
}

type WndProc = extern "system" fn(isize, u32, usize, isize) -> isize;
type SubclassProc =
    extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;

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
struct DrawItemStruct {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: isize,
    hdc: isize,
    rc_item: RectWin,
    item_data: usize,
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
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: isize,
    h_instance: isize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: isize,
    lp_template_name: *const u16,
}

struct SliderData {
    min: i32,
    max: i32,
    pos: i32,
    parent: isize,
}

struct CopyTextData {
    text: String,
    sel_start: usize,
    sel_end: usize,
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
struct InitCommonControlsEx {
    dw_size: u32,
    dw_icc: u32,
}

#[repr(C)]
struct TcItemW {
    mask: u32,
    dw_state: u32,
    dw_state_mask: u32,
    psz_text: *const u16,
    cch_text: u32,
    i_image: i32,
    l_param: isize,
}

#[repr(C)]
struct Nmhdr {
    hwnd_from: isize,
    id_from: usize,
    code: i32,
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
        lp_param: *const c_void,
    ) -> isize;
    fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn DestroyWindow(hwnd: isize) -> i32;
    fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn SetFocus(hwnd: isize) -> isize;
    fn GetDlgItem(hwnd: isize, id: i32) -> isize;
    fn GetDlgCtrlID(hwnd: isize) -> i32;
    fn GetFocus() -> isize;
    fn GetKeyState(vk: i32) -> i16;
    fn SetWindowTextW(hwnd: isize, text: *const u16) -> i32;
    fn GetWindowTextW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
    fn GetWindowTextLengthW(hwnd: isize) -> i32;
    fn SendMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
    fn GetSysColorBrush(index: i32) -> isize;
    fn InvalidateRect(hwnd: isize, rect: *const c_void, erase: i32) -> i32;
    fn UpdateWindow(hwnd: isize) -> i32;
    fn GetParent(hwnd: isize) -> isize;
    fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SetTimer(hwnd: isize, id: usize, ms: u32, proc_: isize) -> usize;
    fn KillTimer(hwnd: isize, id: usize) -> i32;
    fn PostQuitMessage(code: i32);
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn TerminateProcess(handle: isize, exit_code: u32) -> i32;
    fn ShellExecuteW(
        hwnd: isize,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn FillRect(hdc: isize, rect: *const RectWin, brush: isize) -> i32;
    fn BeginPaint(hwnd: isize, paint: *mut PaintStruct) -> isize;
    fn EndPaint(hwnd: isize, paint: *const PaintStruct) -> i32;
    fn DrawTextW(
        hdc: isize,
        text: *const u16,
        len: i32,
        rect: *mut RectWin,
        flags: u32,
    ) -> i32;
    fn GetClientRect(hwnd: isize, rect: *mut RectWin) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut RectWin) -> i32;
    fn SetProcessDpiAwarenessContext(context: isize) -> i32;
    fn GetDpiForSystem() -> u32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> isize;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
    fn OpenClipboard(hwnd: isize) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: isize) -> isize;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, item: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: isize,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: isize,
        rect: *const c_void,
    ) -> i32;
    fn DestroyMenu(menu: isize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(index: i32) -> isize;
    fn CreateSolidBrush(color: u32) -> isize;
    fn CreatePen(style: i32, width: i32, color: u32) -> isize;
    fn SelectObject(hdc: isize, object: isize) -> isize;
    fn DeleteObject(object: isize) -> i32;
    fn MoveToEx(hdc: isize, x: i32, y: i32, point: *mut c_void) -> i32;
    fn LineTo(hdc: isize, x: i32, y: i32) -> i32;
    fn RoundRect(hdc: isize, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> i32;
    fn Rectangle(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn SetBkMode(hdc: isize, mode: i32) -> i32;
    fn SetBkColor(hdc: isize, color: u32) -> u32;
    fn SetTextColor(hdc: isize, color: u32) -> u32;
    fn GetTextExtentPoint32W(hdc: isize, text: *const u16, len: i32, size: *mut Size) -> i32;
    fn TextOutW(hdc: isize, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face_name: *const u16,
    ) -> isize;
}

#[link(name = "shcore")]
extern "system" {
    fn GetScaleFactorForMonitor(monitor: isize, scale: *mut u32) -> i32;
    fn GetDpiForMonitor(
        monitor: isize,
        dpi_type: u32,
        dpi_x: *mut u32,
        dpi_y: *mut u32,
    ) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(picce: *const InitCommonControlsEx) -> i32;
    fn SetWindowSubclass(
        hwnd: isize,
        proc_: SubclassProc,
        id_subclass: usize,
        ref_data: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    fn CommDlgExtendedError() -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
    fn GlobalLock(handle: isize) -> *mut c_void;
    fn GlobalUnlock(handle: isize) -> i32;
    fn GlobalFree(handle: isize) -> isize;
}

#[link(name = "imm32")]
extern "system" {
    /// 返回该窗口原先的输入法上下文；传 0 表示禁用输入法
    fn ImmAssociateContext(hwnd: isize, himc: isize) -> isize;
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn message_box(hwnd: isize, text: &str, icon: u32) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide("KeyMouse Rust").as_ptr(),
            MB_OK | icon,
        );
    }
}

fn set_status(hwnd: isize, text: &str) {
    set_text(hwnd, ID_STATUS, text);
}

/// 带自定义按钮组合的消息框，返回用户点击的按钮 ID（IDYES/IDNO/IDCANCEL 等）
fn message_box_choice(hwnd: isize, text: &str, flags: u32) -> isize {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide("KeyMouse Rust").as_ptr(),
            flags,
        ) as isize
    }
}

/// 在 worker 进程内打开的设置界面：以非 0 退出码结束 worker，
/// supervisor 会自动重启 worker 并加载新配置（托盘短暂消失后恢复）
/// 在独立 --config 进程中打开的设置界面：结束正在运行的 worker（找不到则启动应用）
fn restart_app(hwnd: isize) {
    if WORKER_PROCESS.load(Ordering::SeqCst) {
        logger::info("restart requested from config GUI; exiting worker for supervisor restart");
        std::process::exit(3);
    }
    if let Some(pid) = find_worker_pid() {
        logger::info(&format!(
            "restart requested from standalone config GUI; terminating worker pid={}",
            pid
        ));
        unsafe {
            const PROCESS_TERMINATE: u32 = 0x0001;
            let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if handle != 0 {
                TerminateProcess(handle, 3);
                CloseHandle(handle);
            } else {
                // 权限不足（worker 提权而设置界面未提权）：通过提权 taskkill 结束，
                // 会弹出一次 UAC 确认
                let parameters = wide(&format!("/c taskkill /PID {} /F", pid));
                ShellExecuteW(
                    hwnd,
                    wide("runas").as_ptr(),
                    wide("cmd.exe").as_ptr(),
                    parameters.as_ptr(),
                    std::ptr::null(),
                    0, // SW_HIDE
                );
            }
        }
        unsafe {
            DestroyWindow(hwnd);
        }
        return;
    }
    // 没有正在运行的应用：直接启动
    if let Some(exe) = std::env::current_exe().ok() {
        if crate::win32::relaunch_as_admin(&exe) {
            unsafe {
                DestroyWindow(hwnd);
            }
        } else {
            message_box(hwnd, "重启应用失败，请手动启动程序。", MB_ICONERROR);
        }
    }
}

/// 查找正在运行的 worker 进程（keymouse_rust.exe 中父进程也是 keymouse_rust.exe 的那个：
/// supervisor 拉起 worker，worker 是唯一有 keymouse_rust 父进程的实例）
fn find_worker_pid() -> Option<u32> {
    const TH32CS_SNAPPROCESS: u32 = 0x2;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == 0 || snapshot == -1 {
            return None;
        }
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };
        let mut processes: Vec<(u32, u32)> = Vec::new();
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry
                    .sz_exe_file
                    .iter()
                    .position(|unit| *unit == 0)
                    .unwrap_or(entry.sz_exe_file.len());
                let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                if name.eq_ignore_ascii_case("keymouse_rust.exe") {
                    processes.push((entry.th32_process_id, entry.th32_parent_process_id));
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        let known: std::collections::HashSet<u32> =
            processes.iter().map(|(pid, _)| *pid).collect();
        let self_pid = std::process::id();
        processes
            .into_iter()
            .find(|(pid, parent)| *pid != self_pid && known.contains(parent))
            .map(|(pid, _)| pid)
    }
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: isize,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

/// 保存成功后询问是否立即重启应用使配置生效
fn prompt_restart_after_save(hwnd: isize) {
    let choice = message_box_choice(
        hwnd,
        "保存成功。是否立即重启应用使新配置生效？\n\n「是」= 立即重启应用\n「否」= 稍后手动重启",
        MB_YESNO | MB_ICONQUESTION,
    );
    if choice == IDYES {
        restart_app(hwnd);
    }
}

fn set_text(hwnd: isize, id: i32, text: &str) {
    let child = unsafe { GetDlgItem(hwnd, id) };
    if child != 0 {
        unsafe {
            SetWindowTextW(child, wide(text).as_ptr());
        }
    }
}

fn get_text(hwnd: isize, id: i32) -> String {
    let child = unsafe { GetDlgItem(hwnd, id) };
    if child == 0 {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(child).max(0) as usize;
        let mut buffer = vec![0u16; len + 1];
        let copied = GetWindowTextW(child, buffer.as_mut_ptr(), buffer.len() as i32);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buffer[..copied as usize])
    }
}

fn set_checked(hwnd: isize, id: i32, checked: bool) {
    if let Ok(mut states) = CHECK_STATES.lock() {
        states.insert(id, checked);
    }
    let child = unsafe { GetDlgItem(hwnd, id) };
    if child != 0 {
        unsafe {
            InvalidateRect(child, ptr::null(), 1);
        }
    }
}

fn is_checked(_hwnd: isize, id: i32) -> bool {
    CHECK_STATES
        .lock()
        .ok()
        .and_then(|states| states.get(&id).copied())
        .unwrap_or(false)
}

fn set_slider(hwnd: isize, id: i32, min: i32, max: i32, pos: i32) {
    let child = unsafe { GetDlgItem(hwnd, id) };
    if child == 0 {
        return;
    }
    unsafe {
        SendMessageW(child, KM_SLIDER_SET_RANGE, min as usize, max as isize);
        SendMessageW(child, KM_SLIDER_SETPOS, 0, pos as isize);
    }
}

fn slider_pos(hwnd: isize, id: i32) -> i32 {
    let child = unsafe { GetDlgItem(hwnd, id) };
    if child == 0 {
        return 0;
    }
    unsafe { SendMessageW(child, KM_SLIDER_GETPOS, 0, 0) as i32 }
}

fn update_slider_labels(hwnd: isize) {
    let speed = slider_pos(hwnd, ID_SLIDER_SPEED);
    let shift = slider_pos(hwnd, ID_SLIDER_SHIFT);
    let caps = slider_pos(hwnd, ID_SLIDER_CAPS);
    let init = slider_pos(hwnd, ID_SLIDER_SCROLL_INIT);
    let max = slider_pos(hwnd, ID_SLIDER_SCROLL_MAX);
    let accel = slider_pos(hwnd, ID_SLIDER_SCROLL_ACCEL);
    let delay = slider_pos(hwnd, ID_SLIDER_DELAY);

    set_text(hwnd, ID_VAL_SPEED, &format!("{:.1}", speed as f64));
    set_text(hwnd, ID_VAL_SHIFT, &format!("{}", shift as f64 / 100.0));
    set_text(hwnd, ID_VAL_CAPS, &format!("{}", caps as f64 / 100.0));
    set_text(hwnd, ID_VAL_SCROLL_INIT, &format!("{:.1}", init as f64));
    set_text(hwnd, ID_VAL_SCROLL_MAX, &format!("{:.1}", max as f64));
    set_text(hwnd, ID_VAL_SCROLL_ACCEL, &format!("{:.1}", accel as f64));
    set_text(hwnd, ID_VAL_DELAY, &format!("{:.3}", delay as f64 / 1000.0));
}

fn show_page(hwnd: isize, page: usize) {
    if let Ok(controls) = PAGE_CONTROLS.lock() {
        for (ctrl, ctrl_page) in controls.iter() {
            unsafe {
                ShowWindow(*ctrl, if *ctrl_page == page { SW_SHOW } else { SW_HIDE });
            }
        }
        // 鼠标点击会把 Tab 控件提到兄弟 Z 序顶端，其重绘会用灰色背景盖掉
        // 页面控件；这里把 Tab 压回底部并全量重绘——Tab 的显示区会覆盖
        // 分组框内部等“无窗口负责”的区域，清掉被隐藏页面留下的残影。
        // 随后按创建顺序（自底向上）强制重绘当前页所有控件，恢复它们的画面。
        let tab = unsafe { GetDlgItem(hwnd, ID_TAB) };
        if tab != 0 {
            unsafe {
                SetWindowPos(tab, 1, 0, 0, 0, 0, 0x0002 | 0x0001 | 0x0010);
                InvalidateRect(tab, ptr::null(), 1);
                UpdateWindow(tab);
            }
        }
        for (ctrl, ctrl_page) in controls.iter() {
            if *ctrl_page == page {
                unsafe {
                    InvalidateRect(*ctrl, ptr::null(), 1);
                    UpdateWindow(*ctrl);
                }
            }
        }
    }
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 1);
        UpdateWindow(hwnd);
    }
}

fn control(
    parent: isize,
    class_name: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) -> isize {
    let class = wide(class_name);
    let label = wide(text);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            label.as_ptr(),
            style,
            sc(x),
            sc(y),
            sc(w),
            sc(h),
            parent,
            id as isize,
            h_instance,
            ptr::null(),
        )
    };
    if hwnd != 0 && font != 0 {
        unsafe {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        }
    }
    if hwnd != 0 && class_name == "EDIT" {
        unsafe {
            SetWindowSubclass(hwnd, edit_subclass_proc, 1, 0);
        }
    }
    if hwnd != 0 && page < 3 {
        if let Ok(mut controls) = PAGE_CONTROLS.lock() {
            controls.push((hwnd, page));
        }
    }
    hwnd
}

fn group_box(
    hwnd: isize,
    title: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    let child = control(
        hwnd,
        "BUTTON",
        title,
        WS_CHILD | WS_VISIBLE | BS_GROUPBOX,
        x,
        y,
        w,
        h,
        0,
        h_instance,
        font,
        page,
    );
    if child != 0 {
        unsafe {
            SetWindowSubclass(child, group_box_proc, 2, 0);
        }
    }
}

// BS_GROUPBOX 只画边框、不擦除内部背景，导致其内部不被任何兄弟窗口覆盖的
// 区域（如已隐藏的兄弟控件留下的残影）无人重绘；这里让分组框在擦除阶段
// 填充对话框背景色。其绘制 DC 会被位于其上的兄弟控件裁剪，不会盖住输入框。
extern "system" fn group_box_proc(
    hwnd: isize,
    msg: u32,
    w_param: usize,
    l_param: isize,
    _id: usize,
    _ref: usize,
) -> isize {
    match msg {
        WM_ERASEBKGND => unsafe {
            let mut rc = RectWin::default();
            GetClientRect(hwnd, &mut rc);
            FillRect(w_param as isize, &rc, GetSysColorBrush(15));
            1
        },
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn label(
    hwnd: isize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    control(
        hwnd,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        20,
        id,
        h_instance,
        font,
        page,
    );
}

/// 右对齐标签：文字贴住控件右缘，宽度富余留在标签左侧
/// （行标签宽度按 DPI 缩放估算，右对齐可保证文字紧贴后续输入框）
fn label_right(
    hwnd: isize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    control(
        hwnd,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE | SS_RIGHT,
        x,
        y,
        w,
        20,
        id,
        h_instance,
        font,
        page,
    );
}

fn edit(
    hwnd: isize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    let child = control(
        hwnd,
        "EDIT",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL | ES_MULTILINE,
        x,
        y,
        w,
        23,
        id,
        h_instance,
        font,
        page,
    );
    if child != 0 {
        let pad = sc(6);
        let margins = pad as isize | ((pad as isize) << 16);
        unsafe {
            SendMessageW(child, EM_SETMARGINS, 0x0001 | 0x0002, margins);
            let mut rc = RectWin::default();
            GetClientRect(child, &mut rc);
            let line_h = edit_line_height(child);
            let top = (((rc.bottom - rc.top) - line_h) / 2).max(0);
            let mut fmt = RectWin {
                left: pad,
                top,
                right: rc.right - pad,
                bottom: rc.bottom,
            };
            SendMessageW(child, EM_SETRECT, 1, &mut fmt as *mut RectWin as isize);
        }
    }
}

fn edit_line_height(hwnd: isize) -> i32 {
    unsafe {
        let hdc = GetDC(hwnd);
        let f = SendMessageW(hwnd, WM_GETFONT, 0, 0);
        let old = SelectObject(hdc, if f != 0 { f } else { gui_font() });
        let s = wide("Ag");
        let mut size = Size::default();
        GetTextExtentPoint32W(hdc, s.as_ptr(), 2, &mut size);
        SelectObject(hdc, old);
        ReleaseDC(hwnd, hdc);
        size.cy.max(1)
    }
}

fn button(
    hwnd: isize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    let child = control(
        hwnd,
        "BUTTON",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
        x,
        y,
        w,
        h,
        id,
        h_instance,
        font,
        page,
    );
    if child != 0 {
        // 点击按钮不抢焦点：避免捕获中的输入框被 WM_KILLFOCUS 取消捕获，
        // 随后 BN_CLICKED 又把捕获重新启动（表现为「设置」无法结束捕获）
        unsafe {
            SetWindowSubclass(child, button_no_focus_proc, 3, 0);
        }
    }
}

/// 按钮子类化：鼠标按下时不激活窗口，且若有捕获进行中，
/// 把焦点还给捕获中的输入框（标准 BUTTON 会在 WM_LBUTTONDOWN 里 SetFocus 自己）
extern "system" fn button_no_focus_proc(
    hwnd: isize,
    msg: u32,
    w_param: usize,
    l_param: isize,
    _id: usize,
    _ref: usize,
) -> isize {
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const MA_NOACTIVATE: isize = 3;
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE,
        WM_LBUTTONDOWN => {
            // 不在这里归还焦点：按钮按下期间被抢走焦点会取消点击状态，
            // WM_LBUTTONUP 时不再发送 BN_CLICKED（表现为第二次点击「设置」无效果）
            let result = unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) };
            return result;
        }
        WM_LBUTTONUP => {
            // 先让默认处理发出 BN_CLICKED（触发启动/提交捕获），再归还焦点，
            // 键盘输入才能被捕获输入框接收
            let result = unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) };
            let capturing = CAPTURE_TARGET.load(Ordering::SeqCst);
            if capturing != 0 {
                unsafe {
                    SetFocus(capturing);
                }
            }
            return result;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
}

fn checkbox(
    hwnd: isize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    control(
        hwnd,
        "BUTTON",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
        x,
        y,
        w,
        24,
        id,
        h_instance,
        font,
        page,
    );
}

fn trackbar(
    hwnd: isize,
    x: i32,
    y: i32,
    w: i32,
    id: i32,
    h_instance: isize,
    font: isize,
    page: usize,
) {
    control(
        hwnd,
        "KeyMouseRustSlider",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        x,
        y,
        w,
        28,
        id,
        h_instance,
        font,
        page,
    );
}

fn binding_rows(
    hwnd: isize,
    h_instance: isize,
    font: isize,
    page: usize,
    indices: &[usize],
    x_label: i32,
    x_edit: i32,
    x_btn: i32,
    edit_w: i32,
    y_start: i32,
) {
    for (row, index) in indices.iter().enumerate() {
        let y = y_start + row as i32 * 36;
        label(
            hwnd,
            BINDINGS[*index].1,
            x_label,
            y + 3,
            75,
            0,
            h_instance,
            font,
            page,
        );
        edit(
            hwnd,
            "",
            x_edit,
            y,
            edit_w,
            ID_BINDING_BASE + *index as i32,
            h_instance,
            font,
            page,
        );
        set_edit_readonly(hwnd, ID_BINDING_BASE + *index as i32);
        button(
            hwnd,
            "设置",
            x_btn,
            y - 1,
            90,
            26,
            ID_BIND_SET_BASE + *index as i32,
            h_instance,
            font,
            page,
        );
    }
}

fn build_controls(hwnd: isize, h_instance: isize) {
    let font = gui_font();

    // Tab control is always visible; page controls are shown/hidden manually.
    control(
        hwnd,
        "SysTabControl32",
        "",
        WS_CHILD | WS_VISIBLE | TCS_OWNERDRAWFIXED,
        10,
        10,
        760,
        545,
        ID_TAB,
        h_instance,
        font,
        99,
    );
    let tab = unsafe { GetDlgItem(hwnd, ID_TAB) };
    build_tabs(tab);

    // ---------- Page 0: 键位设置 ----------
    group_box(hwnd, "鼠标移动控制", 25, 48, 360, 260, h_instance, font, 0);
    binding_rows(
        hwnd,
        h_instance,
        font,
        0,
        &[0, 1, 2, 3, 4, 5],
        40,
        120,
        280,
        140,
        78,
    );
    group_box(hwnd, "鼠标点击控制", 25, 333, 360, 188, h_instance, font, 0);
    binding_rows(
        hwnd,
        h_instance,
        font,
        0,
        &[6, 7, 8, 9],
        40,
        120,
        280,
        140,
        363,
    );
    group_box(hwnd, "模式与系统", 410, 48, 345, 224, h_instance, font, 0);
    binding_rows(
        hwnd,
        h_instance,
        font,
        0,
        &[10, 11, 12, 13, 14],
        425,
        505,
        650,
        130,
        78,
    );
    control(
        hwnd,
        "KeyMouseRustHelpText",
        concat!(
            "命令模式：默认H键启动，该模式下只能执行【按键映射】中设置的宏（即此时绑定的鼠标移动按键失效），且执行后自动退回至控制模式。再次按下绑定按键（默认为H）或绑定退出键（默认为ESC）即可退出至控制模式。\r\n\r\n",
            "区域选择模式：默认F键启动，该模式下只能通过数字按键1～9选定区域（即此时绑定的鼠标移动按键失效），且执行后自动退回至控制模式。再次按下绑定按键（默认为F）或绑定退出键（默认为ESC）即可退出至控制模式。\r\n\r\n",
            "内部切换：默认Q键，启动控制模式时，按下默认切换键（默认为Q）则进行命令模式，区域选择模式，控制模式的循环切换。"
        ),
        WS_CHILD | WS_VISIBLE,
        410,
        284,
        345,
        258,
        0,
        h_instance,
        font,
        0,
    );
    // ---------- Page 1: 按键映射 ----------
    // 行布局：标签宽度按 DPI 缩放；组间距 sc(8)；
    // 标签→输入框 6px（右对齐标签，保证肉眼可见的间隙）；
    // 输入框→设置按钮 4px；「删除」与「保存设置」右缘对齐（x=755）
    let src_label_x = 18;
    let src_edit_x = src_label_x + sc(52) + 6;
    let src_btn_x = src_edit_x + 73 + 4;
    let tgt_label_x = src_btn_x + 55 + sc(8);
    let tgt_edit_x = tgt_label_x + sc(52) + 6;
    let tgt_btn_x = tgt_edit_x + 96 + 4;
    let note_label_x = tgt_btn_x + 55 + sc(8);
    let note_edit_x = note_label_x + sc(30) + 6;
    for row in 0..MACRO_ROWS {
        let y = 54 + row * 38;
        label_right(hwnd, "命令按键:", src_label_x, y + 3, sc(52), 0, h_instance, font, 1);
        edit(
            hwnd,
            "",
            src_edit_x,
            y,
            74,
            ID_MACRO_SRC_BASE + row,
            h_instance,
            font,
            1,
        );
        set_edit_readonly(hwnd, ID_MACRO_SRC_BASE + row);
        button(
            hwnd,
            "设置",
            src_btn_x,
            y - 1,
            55,
            26,
            ID_MACRO_SRC_BTN_BASE + row,
            h_instance,
            font,
            1,
        );
        label_right(hwnd, "命令行为:", tgt_label_x, y + 3, sc(52), 0, h_instance, font, 1);
        edit(
            hwnd,
            "",
            tgt_edit_x,
            y,
            96,
            ID_MACRO_TGT_BASE + row,
            h_instance,
            font,
            1,
        );
        set_edit_readonly(hwnd, ID_MACRO_TGT_BASE + row);
        button(
            hwnd,
            "设置",
            tgt_btn_x,
            y - 1,
            55,
            26,
            ID_MACRO_TGT_BTN_BASE + row,
            h_instance,
            font,
            1,
        );
        label_right(hwnd, "备注:", note_label_x, y + 3, sc(30), 0, h_instance, font, 1);
        edit(
            hwnd,
            "",
            note_edit_x,
            y,
            698 - note_edit_x,
            ID_MACRO_NOTE_BASE + row,
            h_instance,
            font,
            1,
        );
        button(
            hwnd,
            "删除",
            700,
            y - 1,
            55,
            26,
            ID_MACRO_DEL_BASE + row,
            h_instance,
            font,
            1,
        );
    }
    // 页面说明（保持完整显示在分页背景边框内）
    label(
        hwnd,
        "最多支持 12 个映射；命令按键只能是单个按键，不支持 Ctrl/Shift 等组合键。",
        25,
        525,
        680,
        0,
        h_instance,
        font,
        1,
    );

    // ---------- Page 2: 通用设置 ----------
    group_box(hwnd, "系统集成", 25, 48, 440, 102, h_instance, font, 2);
    checkbox(
        hwnd,
        "开机时自动启动",
        40,
        74,
        150,
        ID_AUTOSTART,
        h_instance,
        font,
        2,
    );
    checkbox(
        hwnd,
        "以管理员身份启动（解决权限问题）",
        195,
        74,
        265,
        ID_RUN_AS_ADMIN,
        h_instance,
        font,
        2,
    );
    checkbox(
        hwnd,
        "启动通知",
        40,
        104,
        150,
        ID_STARTUP_NOTIFICATION,
        h_instance,
        font,
        2,
    );

    group_box(hwnd, "鼠标速度设置", 25, 158, 420, 145, h_instance, font, 2);
    let speed_rows = [
        ("基础移动速度", ID_SLIDER_SPEED, ID_VAL_SPEED, 188),
        ("Shift速度乘数", ID_SLIDER_SHIFT, ID_VAL_SHIFT, 223),
        ("CapsLock速度乘数", ID_SLIDER_CAPS, ID_VAL_CAPS, 258),
    ];
    for (title, slider_id, val_id, y) in speed_rows {
        label(hwnd, title, 40, y + 3, 130, 0, h_instance, font, 2);
        trackbar(hwnd, 180, y, 180, slider_id, h_instance, font, 2);
        label(hwnd, "", 372, y + 3, 60, val_id, h_instance, font, 2);
    }

    group_box(hwnd, "平滑滚动设置", 25, 312, 420, 145, h_instance, font, 2);
    let scroll_rows = [
        ("初始速度 (px/s)", ID_SLIDER_SCROLL_INIT, ID_VAL_SCROLL_INIT, 342),
        ("最大速度 (px/s)", ID_SLIDER_SCROLL_MAX, ID_VAL_SCROLL_MAX, 377),
        ("加速度 (px/s²)", ID_SLIDER_SCROLL_ACCEL, ID_VAL_SCROLL_ACCEL, 412),
    ];
    for (title, slider_id, val_id, y) in scroll_rows {
        label(hwnd, title, 40, y + 3, 130, 0, h_instance, font, 2);
        trackbar(hwnd, 180, y, 180, slider_id, h_instance, font, 2);
        label(hwnd, "", 372, y + 3, 60, val_id, h_instance, font, 2);
    }

    group_box(hwnd, "性能设置", 25, 466, 420, 72, h_instance, font, 2);
    label(hwnd, "移动延迟(秒)", 40, 495, 130, 0, h_instance, font, 2);
    trackbar(hwnd, 180, 490, 180, ID_SLIDER_DELAY, h_instance, font, 2);
    label(hwnd, "", 372, 495, 60, ID_VAL_DELAY, h_instance, font, 2);

    group_box(hwnd, "日志设置", 470, 48, 290, 279, h_instance, font, 2);
    label(hwnd, "日志级别", 483, 81, 100, 0, h_instance, font, 2);
    button(
        hwnd,
        "INFO",
        590,
        78,
        160,
        26,
        ID_LOG_LEVEL,
        h_instance,
        font,
        2,
    );

    label(hwnd, "最大日志大小", 483, 115, 100, 0, h_instance, font, 2);
    edit(hwnd, "", 590, 112, 82, ID_LOG_MAX_SIZE, h_instance, font, 2);
    label(hwnd, "字节", 676, 115, 26, 0, h_instance, font, 2);
    button(
        hwnd,
        "设置",
        706,
        111,
        44,
        26,
        ID_LOG_MAX_SIZE_SET,
        h_instance,
        font,
        2,
    );
    label(hwnd, "备份数量", 483, 149, 100, 0, h_instance, font, 2);
    button(
        hwnd,
        "5",
        590,
        146,
        160,
        26,
        ID_LOG_BACKUP,
        h_instance,
        font,
        2,
    );

    label(hwnd, "主日志文件", 483, 183, 100, 0, h_instance, font, 2);
    control(
        hwnd,
        "KeyMouseRustCopyText",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        590,
        183,
        160,
        26,
        ID_LOG_FILE,
        h_instance,
        font,
        2,
    );
    button(
        hwnd,
        "选择文件...",
        640,
        219,
        110,
        26,
        ID_PICK_MAIN_LOG,
        h_instance,
        font,
        2,
    );

    label(hwnd, "错误日志文件", 483, 255, 100, 0, h_instance, font, 2);
    control(
        hwnd,
        "KeyMouseRustCopyText",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        590,
        255,
        160,
        26,
        ID_ERR_LOG_FILE,
        h_instance,
        font,
        2,
    );
    button(
        hwnd,
        "选择文件...",
        640,
        291,
        110,
        26,
        ID_PICK_ERROR_LOG,
        h_instance,
        font,
        2,
    );

    // ---------- Common buttons / status ----------
    button(
        hwnd,
        "恢复默认",
        450,
        570,
        95,
        30,
        ID_RESTORE_DEFAULT,
        h_instance,
        font,
        99,
    );
    button(
        hwnd,
        "保存为默认",
        555,
        570,
        95,
        30,
        ID_SAVE_DEFAULT,
        h_instance,
        font,
        99,
    );
    button(
        hwnd,
        "保存设置",
        660,
        570,
        95,
        30,
        ID_SAVE,
        h_instance,
        font,
        99,
    );
    label(hwnd, "就绪", 20, 577, 410, ID_STATUS, h_instance, font, 99);
}

fn default_path(config_path: &Path) -> PathBuf {
    let mut name = config_path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| std::ffi::OsString::from("config.ini"));
    name.push(".default");
    config_path.with_file_name(name)
}

fn load_values(hwnd: isize, cfg: &Config) {
    // 加载配置属于程序化写入：抑制 EN_CHANGE 标脏
    GUI_LOADING.store(true, Ordering::SeqCst);
    load_values_inner(hwnd, cfg);
    GUI_LOADING.store(false, Ordering::SeqCst);
}

fn load_values_inner(hwnd: isize, cfg: &Config) {
    for (index, (action, _)) in BINDINGS.iter().enumerate() {
        let text = cfg
            .combo_for(*action)
            .map(config::combo_to_text)
            .unwrap_or_default();
        set_text(hwnd, ID_BINDING_BASE + index as i32, &text);
    }

    for row in 0..MACRO_ROWS {
        set_text(hwnd, ID_MACRO_SRC_BASE + row, "");
        set_text(hwnd, ID_MACRO_TGT_BASE + row, "");
        set_text(hwnd, ID_MACRO_NOTE_BASE + row, "");
    }
    let mut macros: Vec<(u32, String)> = cfg
        .macros
        .keys()
        .copied()
        .map(|vk| {
            (
                vk,
                config::combo_to_text(Combo { vk, mods: 0 }),
            )
        })
        .collect();
    macros.sort_by(|a, b| a.1.cmp(&b.1));
    for (row, (vk, source)) in macros.into_iter().enumerate() {
        let row = row as i32;
        if row >= MACRO_ROWS {
            break;
        }
        set_text(hwnd, ID_MACRO_SRC_BASE + row, &source);
        if let Some(action) = cfg.macros.get(&vk) {
            set_text(hwnd, ID_MACRO_TGT_BASE + row, &config::macro_to_text(action));
        }
        if let Some(note) = cfg.macro_notes.get(&vk) {
            set_text(hwnd, ID_MACRO_NOTE_BASE + row, note);
        }
    }

    set_slider(
        hwnd,
        ID_SLIDER_SPEED,
        1,
        60,
        cfg.speed.round().clamp(1.0, 60.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_SHIFT,
        1,
        100,
        (cfg.shift_mul * 100.0).round().clamp(1.0, 100.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_CAPS,
        1,
        100,
        (cfg.caps_mul * 100.0).round().clamp(1.0, 100.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_SCROLL_INIT,
        10,
        500,
        cfg.scroll_initial.round().clamp(10.0, 500.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_SCROLL_MAX,
        100,
        3000,
        cfg.scroll_max.round().clamp(100.0, 3000.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_SCROLL_ACCEL,
        10,
        3000,
        cfg.scroll_accel.round().clamp(10.0, 3000.0) as i32,
    );
    set_slider(
        hwnd,
        ID_SLIDER_DELAY,
        1,
        200,
        cfg.delay_ms.clamp(1, 200) as i32,
    );
    update_slider_labels(hwnd);

    set_checked(hwnd, ID_AUTOSTART, cfg.autostart);
    set_checked(hwnd, ID_RUN_AS_ADMIN, cfg.run_as_admin);
    set_checked(
        hwnd,
        ID_STARTUP_NOTIFICATION,
        cfg.startup_notification,
    );

    let levels = ["DEBUG", "INFO", "WARN", "ERROR"];
    let level_index = match cfg.log_level {
        0 => 0usize,
        2 => 2,
        3 => 3,
        _ => 1,
    };
    LOG_LEVEL_INDEX.store(level_index, Ordering::SeqCst);
    set_text(hwnd, ID_LOG_LEVEL, levels[level_index]);
    set_text(hwnd, ID_LOG_MAX_SIZE, &cfg.log_max_size.to_string());
    let backup_values = [1u32, 2, 3, 5, 10];
    let backup_index = backup_values
        .iter()
        .position(|value| *value == cfg.log_backup_count)
        .unwrap_or(3);
    LOG_BACKUP_INDEX.store(backup_index, Ordering::SeqCst);
    set_text(
        hwnd,
        ID_LOG_BACKUP,
        &backup_values[backup_index].to_string(),
    );
    set_text(hwnd, ID_LOG_FILE, &cfg.log_file_path);
    set_text(hwnd, ID_ERR_LOG_FILE, &cfg.error_log_file);
}

struct Payload {
    updates: Vec<(String, String, String)>,
    macros: Vec<(String, String)>,
    notes: Vec<(String, String)>,
    autostart: bool,
}

fn update(section: &str, key: &str, value: String) -> (String, String, String) {
    (section.to_string(), key.to_string(), value)
}

fn collect_payload(hwnd: isize) -> Result<Payload, String> {
    let mut updates = Vec::new();

    for (index, (action, label)) in BINDINGS.iter().enumerate() {
        let text = get_text(hwnd, ID_BINDING_BASE + index as i32);
        if text.trim().is_empty() {
            // 空绑定 = 显式解绑该动作（加载端回落默认绑定前先移除）
            updates.push(update(
                "Keybindings",
                action.config_key(),
                String::new(),
            ));
            continue;
        }
        let Some(combo) = config::parse_combo_text(&text) else {
            return Err(format!("按键绑定「{}」无效：{}", label, text));
        };
        updates.push(update(
            "Keybindings",
            action.config_key(),
            config::combo_to_text(combo),
        ));
    }

    let speed = slider_pos(hwnd, ID_SLIDER_SPEED).max(1) as f64;
    let shift_mul = (slider_pos(hwnd, ID_SLIDER_SHIFT).max(1) as f64) / 100.0;
    let caps_mul = (slider_pos(hwnd, ID_SLIDER_CAPS).max(1) as f64) / 100.0;
    let delay_ms = slider_pos(hwnd, ID_SLIDER_DELAY).max(1) as f64;
    let autostart_on = is_checked(hwnd, ID_AUTOSTART);
    let admin_on = is_checked(hwnd, ID_RUN_AS_ADMIN);
    let startup_notification_on = is_checked(hwnd, ID_STARTUP_NOTIFICATION);

    updates.push(update("Settings", "mouse_move_speed", format!("{}", speed)));
    updates.push(update(
        "Settings",
        "mouse_speed_shift_multiplier",
        format!("{}", shift_mul),
    ));
    updates.push(update(
        "Settings",
        "mouse_speed_capslock_multiplier",
        format!("{}", caps_mul),
    ));
    updates.push(update(
        "Settings",
        "delay_per_step",
        format!("{:.4}", delay_ms / 1000.0),
    ));
    updates.push(update(
        "Settings",
        "autostart",
        autostart_on.to_string(),
    ));
    updates.push(update(
        "Settings",
        "run_as_admin",
        admin_on.to_string(),
    ));
    updates.push(update(
        "Settings",
        "startup_notification",
        startup_notification_on.to_string(),
    ));

    let scroll_init = slider_pos(hwnd, ID_SLIDER_SCROLL_INIT).max(1) as f64;
    let scroll_max = slider_pos(hwnd, ID_SLIDER_SCROLL_MAX).max(1) as f64;
    let scroll_accel = slider_pos(hwnd, ID_SLIDER_SCROLL_ACCEL).max(1) as f64;
    updates.push(update(
        "SmoothScrolling",
        "initial_velocity",
        format!("{:.1}", scroll_init),
    ));
    updates.push(update(
        "SmoothScrolling",
        "max_velocity",
        format!("{:.1}", scroll_max),
    ));
    updates.push(update(
        "SmoothScrolling",
        "acceleration",
        format!("{:.1}", scroll_accel),
    ));

    let level_index = LOG_LEVEL_INDEX.load(Ordering::SeqCst);
    let log_level = match level_index {
        0 => "DEBUG",
        2 => "WARN",
        3 => "ERROR",
        _ => "INFO",
    }
    .to_string();
    let max_text = get_text(hwnd, ID_LOG_MAX_SIZE);
    let log_max_size = max_text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .parse::<u64>()
        .map_err(|_| "最大日志大小必须是正整数".to_string())?;
    if log_max_size == 0 {
        return Err("最大日志大小必须大于 0".to_string());
    }
    let backup_index = LOG_BACKUP_INDEX.load(Ordering::SeqCst);
    let log_backup = match backup_index {
        0 => 1u32,
        1 => 2,
        2 => 3,
        4 => 10,
        _ => 5,
    };
    let log_file = get_text(hwnd, ID_LOG_FILE).trim().to_string();
    let error_log_file = get_text(hwnd, ID_ERR_LOG_FILE).trim().to_string();
    if log_file.is_empty() || error_log_file.is_empty() {
        return Err("日志文件路径不能为空".to_string());
    }
    updates.push(update("Logging", "log_level", log_level));
    updates.push(update(
        "Logging",
        "log_max_size",
        log_max_size.to_string(),
    ));
    updates.push(update(
        "Logging",
        "log_backup_count",
        log_backup.to_string(),
    ));
    updates.push(update("Logging", "log_file_path", log_file));
    updates.push(update("Logging", "error_log_file", error_log_file));

    let mut macros = Vec::new();
    let mut notes = Vec::new();
    let mut source_keys = Vec::new();
    for row in 0..MACRO_ROWS {
        let source = get_text(hwnd, ID_MACRO_SRC_BASE + row).trim().to_string();
        let target = get_text(hwnd, ID_MACRO_TGT_BASE + row).trim().to_string();
        let note = get_text(hwnd, ID_MACRO_NOTE_BASE + row).trim().to_string();
        if source.is_empty() && target.is_empty() {
            continue;
        }
        if source.is_empty() || target.is_empty() {
            return Err(format!("第 {} 行按键映射的源或目标为空", row + 1));
        }
        let Some(vk) = config::parse_key_text(&source) else {
            return Err(format!("第 {} 行源按键无效：{}", row + 1, source));
        };
        if source_keys.contains(&vk) {
            return Err(format!("第 {} 行源按键重复：{}", row + 1, source));
        }
        let Some(action) = config::parse_macro_target(&target) else {
            return Err(format!("第 {} 行目标宏无效：{}", row + 1, target));
        };
        source_keys.push(vk);
        macros.push((
            source.clone(),
            format!("SEND_KEYS:{}", config::macro_to_text(&action)),
        ));
        notes.push((source, note));
    }

    Ok(Payload {
        updates,
        macros,
        notes,
        autostart: autostart_on,
    })
}

fn persist(path: &Path, payload: &Payload, update_registry: bool) -> std::io::Result<()> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, "")?;
    }
    Config::update_ini_values(path, &payload.updates)?;
    Config::replace_ini_section(path, "CommandModeMacros", &payload.macros)?;
    Config::replace_ini_section(path, "CommandModeMacrosNotes", &payload.notes)?;
    if update_registry {
        if let Ok(exe) = std::env::current_exe() {
            let _ = autostart::sync(autostart::VALUE_NAME, payload.autostart, &exe);
        }
    }
    Ok(())
}

fn focus_edit(hwnd: isize, edit_id: i32) {
    let child = unsafe { GetDlgItem(hwnd, edit_id) };
    if child != 0 {
        unsafe {
            SendMessageW(child, EM_SETSEL, 0, -1);
            SetFocus(child);
        }
    }
}

/// 捕获状态下输入框的占位提示
const CAPTURE_PLACEHOLDER: &str = "请按下按键...";

fn key_state_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// 按键捕获专用输入框设为只读：未进入捕获状态时禁止键盘输入/粘贴，
/// 文本只能由捕获逻辑或加载配置写入
fn set_edit_readonly(parent: isize, id: i32) {
    let child = unsafe { GetDlgItem(parent, id) };
    if child != 0 {
        unsafe {
            SendMessageW(child, EM_SETREADONLY, 1, 0);
        }
    }
}

/// 点击「设置」切换捕获：未捕获则开始，正在捕获则以最后按下的键提交绑定
fn toggle_key_capture(hwnd: isize, edit_id: i32) {
    let child = unsafe { GetDlgItem(hwnd, edit_id) };
    if child == 0 {
        return;
    }
    if CAPTURE_TARGET.load(Ordering::SeqCst) == child {
        commit_key_capture(child);
    } else {
        start_key_capture(hwnd, edit_id);
    }
}

fn start_key_capture(hwnd: isize, edit_id: i32) {
    let child = unsafe { GetDlgItem(hwnd, edit_id) };
    if child == 0 {
        return;
    }
    let previous = CAPTURE_TARGET.load(Ordering::SeqCst);
    if previous != 0 && previous != child {
        cancel_key_capture(previous);
    }
    let original = window_text(child);
    if let Ok(mut guard) = CAPTURE_ORIGINAL.lock() {
        *guard = original;
    }
    CAPTURE_TARGET.store(child, Ordering::SeqCst);
    SWALLOW_CHAR.store(0, Ordering::SeqCst);
    unsafe {
        // 禁用该输入框的输入法：避免 WM_KEYDOWN 报告 VK_PROCESSKEY（显示 0xE5）
        // 以及 IME 组合串消息插入编辑框（光标跑到文本前方）
        let prev = ImmAssociateContext(child, 0);
        CAPTURE_IMC.store(prev, Ordering::SeqCst);
        // 占位提示不算修改：不标记脏
        GUI_LOADING.store(true, Ordering::SeqCst);
        SetWindowTextW(child, wide(CAPTURE_PLACEHOLDER).as_ptr());
        GUI_LOADING.store(false, Ordering::SeqCst);
        SetFocus(child);
    }
    set_status(hwnd, "按下按键（后按覆盖先按），再点「设置」完成绑定或回退");
}

/// 结束捕获：以最后显示的按键作为绑定（已即时刷新为规范名）。
/// 未按过任何键（仍为占位文本）则回退为捕获前的绑定；异常内容同样回退。
/// 提交的按键若已被其他动作占用，弹窗让用户选择交换/仍要绑定/取消。
fn commit_key_capture(hwnd: isize) {
    if CAPTURE_TARGET.swap(0, Ordering::SeqCst) == 0 {
        return;
    }
    SWALLOW_CHAR.store(0, Ordering::SeqCst);
    let original = CAPTURE_ORIGINAL
        .lock()
        .ok()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    let ctrl_id = unsafe { GetDlgCtrlID(hwnd) };
    let text = window_text(hwnd).trim().to_string();
    let normalized = if (ID_MACRO_SRC_BASE..ID_MACRO_SRC_BASE + MACRO_ROWS).contains(&ctrl_id) {
        config::parse_key_text(&text)
            .map(|vk| config::combo_to_text(Combo { vk, mods: 0 }))
    } else if (ID_MACRO_TGT_BASE..ID_MACRO_TGT_BASE + MACRO_ROWS).contains(&ctrl_id) {
        config::parse_macro_target(&text).map(|action| config::macro_to_text(&action))
    } else {
        config::parse_combo_text(&text).map(|combo| config::combo_to_text(combo))
    };
    let parent = unsafe { GetParent(hwnd) };
    unsafe {
        let prev = CAPTURE_IMC.swap(0, Ordering::SeqCst);
        if prev != 0 {
            ImmAssociateContext(hwnd, prev);
        }
        match normalized {
            Some(norm) => {
                // 占用校验：同一按键只能绑定一个动作
                let conflict = find_binding_conflict(parent, ctrl_id, &norm);
                if let Some((other_id, other_label)) = conflict {
                    let can_swap = config::parse_combo_text(&original).is_some();
                    let conflict_text =
                        format!("按键「{}」已被「{}」占用。", norm, other_label);
                    let choice = if can_swap {
                        message_box_choice(
                            parent,
                            &format!(
                                "{}\n\n「是」= 交换绑定：「{}」将改绑 {}\n「否」= 仍要绑定：「{}」将被清空\n「取消」= 取消本次绑定",
                                conflict_text, other_label, original, other_label
                            ),
                            MB_YESNOCANCEL | MB_ICONQUESTION,
                        )
                    } else {
                        message_box_choice(
                            parent,
                            &format!(
                                "{}\n\n「是」= 仍要绑定：「{}」将被清空\n「否」= 取消本次绑定",
                                conflict_text, other_label
                            ),
                            MB_YESNO | MB_ICONQUESTION,
                        )
                    };
                    let self_label = binding_label(ctrl_id);
                    let other_edit = unsafe { GetDlgItem(parent, other_id) };
                    let mut bound = false;
                    if choice == IDYES && can_swap {
                        // 交换：对方改绑本次捕获前这个动作的按键
                        GUI_LOADING.store(true, Ordering::SeqCst);
                        SetWindowTextW(other_edit, wide(&original).as_ptr());
                        SetWindowTextW(hwnd, wide(&norm).as_ptr());
                        GUI_LOADING.store(false, Ordering::SeqCst);
                        GUI_DIRTY.store(true, Ordering::SeqCst);
                        if parent != 0 {
                            set_status(
                                parent,
                                &format!(
                                    "已交换绑定：「{}」={}，「{}」={}",
                                    self_label, norm, other_label, original
                                ),
                            );
                        }
                        bound = true;
                    } else if choice == IDYES || choice == IDNO {
                        // 仍要绑定：清空对方的绑定
                        GUI_LOADING.store(true, Ordering::SeqCst);
                        SetWindowTextW(other_edit, wide("").as_ptr());
                        SetWindowTextW(hwnd, wide(&norm).as_ptr());
                        GUI_LOADING.store(false, Ordering::SeqCst);
                        GUI_DIRTY.store(true, Ordering::SeqCst);
                        if parent != 0 {
                            set_status(
                                parent,
                                &format!(
                                    "已绑定按键：{}（「{}」已清空，需要重新绑定）",
                                    norm, other_label
                                ),
                            );
                        }
                        bound = true;
                    }
                    if !bound {
                        // 取消本次绑定：恢复捕获前的内容
                        GUI_LOADING.store(true, Ordering::SeqCst);
                        SetWindowTextW(hwnd, wide(&original).as_ptr());
                        GUI_LOADING.store(false, Ordering::SeqCst);
                        let len = original.chars().count();
                        SendMessageW(hwnd, EM_SETSEL, len, len as isize);
                        if parent != 0 {
                            set_status(parent, "已取消按键捕获");
                        }
                    }
                } else {
                    // 无冲突：正常提交
                    GUI_LOADING.store(true, Ordering::SeqCst);
                    SetWindowTextW(hwnd, wide(&norm).as_ptr());
                    GUI_LOADING.store(false, Ordering::SeqCst);
                    if norm != original {
                        GUI_DIRTY.store(true, Ordering::SeqCst);
                    }
                    let len = norm.chars().count();
                    SendMessageW(hwnd, EM_SETSEL, len, len as isize);
                    if parent != 0 {
                        set_status(parent, &format!("已绑定按键：{}", norm));
                    }
                }
            }
            None => {
                // 回退原绑定：内容恢复为捕获前，不算修改
                GUI_LOADING.store(true, Ordering::SeqCst);
                SetWindowTextW(hwnd, wide(&original).as_ptr());
                GUI_LOADING.store(false, Ordering::SeqCst);
                let len = original.chars().count();
                SendMessageW(hwnd, EM_SETSEL, len, len as isize);
                if parent != 0 {
                    if text.is_empty() || text == CAPTURE_PLACEHOLDER {
                        set_status(parent, "未输入按键，已恢复原绑定");
                    } else {
                        set_status(parent, &format!("输入“{}”不是有效按键，已恢复原绑定", text));
                    }
                }
            }
        }
    }
}

/// 查找与提交按键相同的其他动作绑定，返回（对方编辑框 id, 对方动作名）
fn find_binding_conflict(
    parent: isize,
    self_id: i32,
    norm: &str,
) -> Option<(i32, &'static str)> {
    for (index, (_, label)) in BINDINGS.iter().enumerate() {
        let id = ID_BINDING_BASE + index as i32;
        if id == self_id {
            continue;
        }
        let text = get_text(parent, id);
        if text.trim().is_empty() {
            continue;
        }
        if let Some(combo) = config::parse_combo_text(&text) {
            if config::combo_to_text(combo) == norm {
                return Some((id, label));
            }
        }
    }
    None
}

/// 绑定动作名（用于冲突提示），非键位绑定编辑框返回空串
fn binding_label(ctrl_id: i32) -> &'static str {
    let index = (ctrl_id - ID_BINDING_BASE) as usize;
    if index < BINDINGS.len() {
        BINDINGS[index].1
    } else {
        ""
    }
}

fn cancel_key_capture(hwnd: isize) {
    if CAPTURE_TARGET.swap(0, Ordering::SeqCst) == 0 {
        return;
    }
    SWALLOW_CHAR.store(hwnd, Ordering::SeqCst);
    let original = CAPTURE_ORIGINAL
        .lock()
        .ok()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    unsafe {
        let prev = CAPTURE_IMC.swap(0, Ordering::SeqCst);
        if prev != 0 {
            ImmAssociateContext(hwnd, prev);
        }
        SendMessageW(hwnd, EM_SETREADONLY, 1, 0);
        // 恢复原绑定：内容回到捕获前，不算修改
        GUI_LOADING.store(true, Ordering::SeqCst);
        SetWindowTextW(hwnd, wide(&original).as_ptr());
        GUI_LOADING.store(false, Ordering::SeqCst);
        let len = original.chars().count();
        SendMessageW(hwnd, EM_SETSEL, len, len as isize);
    }
    let parent = unsafe { GetParent(hwnd) };
    if parent != 0 {
        set_status(parent, "已取消按键捕获");
    }
}

/// 是否为按键捕获专用的输入框（键位绑定 + 宏映射源/目标）：不允许直接键入文本
fn is_capture_only_edit(ctrl_id: i32) -> bool {
    (ID_BINDING_BASE..ID_BINDING_BASE + ID_BINDING_COUNT).contains(&ctrl_id)
        || (ID_MACRO_SRC_BASE..ID_MACRO_SRC_BASE + MACRO_ROWS).contains(&ctrl_id)
        || (ID_MACRO_TGT_BASE..ID_MACRO_TGT_BASE + MACRO_ROWS).contains(&ctrl_id)
}

extern "system" fn edit_subclass_proc(
    hwnd: isize,
    msg: u32,
    w_param: usize,
    l_param: isize,
    _id: usize,
    _ref: usize,
) -> isize {
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // 即时绑定式捕获：每按一个键立即刷新显示（后按的覆盖先按的），
            // 修饰键（Ctrl/Alt/Shift/Win）单独按下时只显示自身、等待下一个按键组合；
            // 再次点击「设置」以最后显示的按键提交（空输入则回退原绑定）。
            // Esc 与普通键一样可捕获绑定；取消/回退走「设置」空提交或焦点离开
            if CAPTURE_TARGET.load(Ordering::SeqCst) == hwnd {
                let vk = w_param as u32;
                // 输入法接管的按键（正常情况下 IME 已禁用，此处兜底）
                if vk == VK_PROCESSKEY {
                    return 0;
                }
                let ctrl_id = unsafe { GetDlgCtrlID(hwnd) };
                let source_only = (ID_MACRO_SRC_BASE..ID_MACRO_SRC_BASE + MACRO_ROWS)
                    .contains(&ctrl_id);
                let mut mods = 0u8;
                if !source_only {
                    if key_state_down(0x11) {
                        mods |= config::MOD_CTRL;
                    }
                    if key_state_down(0x12) {
                        mods |= config::MOD_ALT;
                    }
                    if key_state_down(0x10) {
                        mods |= config::MOD_SHIFT;
                    }
                    if key_state_down(0x5B) || key_state_down(0x5C) {
                        mods |= config::MOD_WIN;
                    }
                }
                let text = if is_modifier_vk(vk) {
                    // 只按了修饰键：显示等待中的修饰键组合，不产生绑定
                    if source_only {
                        String::new()
                    } else {
                        config::mods_to_text(mods)
                    }
                } else {
                    config::combo_to_text(Combo { vk, mods })
                };
                if !text.is_empty() {
                    unsafe {
                        // 捕获过程的即时显示不算修改：脏标记由提交时统一处理
                        GUI_LOADING.store(true, Ordering::SeqCst);
                        SetWindowTextW(hwnd, wide(&text).as_ptr());
                        GUI_LOADING.store(false, Ordering::SeqCst);
                        let len = text.chars().count();
                        SendMessageW(hwnd, EM_SETSEL, len, len as isize);
                    }
                }
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION | WM_IME_CHAR => {
            // 捕获专用输入框一律吞掉 IME 组合串，防止任何字符插入
            if is_capture_only_edit(unsafe { GetDlgCtrlID(hwnd) }) {
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        WM_CHAR | WM_SYSCHAR => {
            if SWALLOW_CHAR.load(Ordering::SeqCst) == hwnd {
                SWALLOW_CHAR.store(0, Ordering::SeqCst);
                return 0;
            }
            // 捕获专用输入框一律吞掉字符输入：显示只能由按键即时绑定刷新
            if is_capture_only_edit(unsafe { GetDlgCtrlID(hwnd) }) {
                return 0;
            }
            if msg == WM_CHAR && (w_param == 0x0D || w_param == 0x0A) {
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        WM_TIMER => {
            if w_param == KM_CAPTURE_TIMER_ID {
                unsafe {
                    KillTimer(hwnd, KM_CAPTURE_TIMER_ID);
                }
                if CAPTURE_TARGET.load(Ordering::SeqCst) == hwnd
                    && unsafe { GetFocus() } != hwnd
                {
                    cancel_key_capture(hwnd);
                }
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        WM_SETFOCUS => {
            // 焦点回到输入框（点击「设置」后归还，或重新开始捕获），
            // 撤销尚未触发的延迟取消
            if CAPTURE_TARGET.load(Ordering::SeqCst) == hwnd {
                unsafe {
                    KillTimer(hwnd, KM_CAPTURE_TIMER_ID);
                }
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        WM_KILLFOCUS => {
            // 不同步取消：点击「设置」按钮时会瞬时丢焦点又被还回。
            // 启动去抖定时器，到时焦点仍未回到输入框才取消捕获。
            // （投递消息方案不可行：消息会在按钮按下/抬起间隙被派发，
            //   焦点尚在按钮上，导致 BN_CLICKED 到达前捕获被误取消）
            if CAPTURE_TARGET.load(Ordering::SeqCst) == hwnd {
                unsafe {
                    SetTimer(hwnd, KM_CAPTURE_TIMER_ID, KM_CAPTURE_CANCEL_DELAY_MS, 0);
                }
            }
            unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) }
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn popup_select(hwnd: isize, button_id: i32, items: &[&str]) -> Option<usize> {
    let button = unsafe { GetDlgItem(hwnd, button_id) };
    if button == 0 {
        return None;
    }
    let menu = unsafe { CreatePopupMenu() };
    if menu == 0 {
        return None;
    }
    for (index, item) in items.iter().enumerate() {
        unsafe {
            AppendMenuW(menu, 0x0000, index + 1, wide(item).as_ptr());
        }
    }
    let mut rect = RectWin::default();
    unsafe {
        GetWindowRect(button, &mut rect);
    }
    let command = unsafe {
        TrackPopupMenu(
            menu,
            0x0100, // TPM_RETURNCMD
            rect.left,
            rect.bottom,
            0,
            hwnd,
            ptr::null(),
        )
    };
    unsafe {
        DestroyMenu(menu);
    }
    if command > 0 {
        Some((command - 1) as usize)
    } else {
        None
    }
}

fn pick_log_file(hwnd: isize, current: &str, target_id: i32) {
    let mut file_buffer = vec![0u16; 260];
    let _ = current;
    let filter = wide("日志文件 (*.log)\0*.log\0所有文件 (*.*)\0*.*\0\0");
    let title = wide("选择日志文件");
    let log_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|parent| parent.join("logs")))
        .unwrap_or_else(|| PathBuf::from("logs"));
    let _ = fs::create_dir_all(&log_dir);
    let initial_dir = wide(&log_dir.to_string_lossy());
    let mut ofn = OpenFileNameW {
        l_struct_size: mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: hwnd,
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buffer.as_mut_ptr(),
        n_max_file: file_buffer.len() as u32,
        lpstr_file_title: ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: initial_dir.as_ptr(),
        lpstr_title: title.as_ptr(),
        flags: 0x00000004 | 0x00000800 | 0x00080000, // HIDEREADONLY | PATHMUSTEXIST | EXPLORER
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: ptr::null(),
    };
    logger::info("opening log file picker");
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        logger::error(&format!(
            "GetOpenFileNameW failed: {}",
            unsafe { CommDlgExtendedError() }
        ));
        return;
    }
    let len = file_buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(file_buffer.len());
    let path = String::from_utf16_lossy(&file_buffer[..len]);
    set_text(hwnd, target_id, &path);
    set_status(hwnd, "日志文件已选择，点击「保存设置」生效");
}

fn save_settings(hwnd: isize) {
    let path = match GUI_PATH.lock().ok().and_then(|p| p.clone()) {
        Some(path) => path,
        None => return,
    };
    let payload = match collect_payload(hwnd) {
        Ok(payload) => payload,
        Err(e) => {
            message_box(hwnd, &e, MB_ICONERROR);
            return;
        }
    };
    if let Err(e) = persist(&path, &payload, true) {
        message_box(hwnd, &format!("保存失败：{}", e), MB_ICONERROR);
        return;
    }
    GUI_DIRTY.store(false, Ordering::SeqCst);
    set_status(hwnd, "保存成功，重启程序后生效");
    prompt_restart_after_save(hwnd);
}

fn save_defaults(hwnd: isize) {
    let path = match GUI_PATH.lock().ok().and_then(|p| p.clone()) {
        Some(path) => path,
        None => return,
    };
    let payload = match collect_payload(hwnd) {
        Ok(payload) => payload,
        Err(e) => {
            message_box(hwnd, &e, MB_ICONERROR);
            return;
        }
    };
    let def = default_path(&path);
    if path.exists() {
        let _ = fs::copy(&path, &def);
    } else {
        let _ = fs::write(&def, "");
    }
    if let Err(e) = persist(&def, &payload, true) {
        message_box(hwnd, &format!("保存默认配置失败：{}", e), MB_ICONERROR);
        return;
    }
    GUI_DIRTY.store(false, Ordering::SeqCst);
    set_status(hwnd, "已保存为默认配置");
    prompt_restart_after_save(hwnd);
}

/// 将当前界面内容写入主配置文件（供关闭时的「保存并重启」使用），成功返回 true
fn persist_current(hwnd: isize) -> bool {
    let path = match GUI_PATH.lock().ok().and_then(|p| p.clone()) {
        Some(path) => path,
        None => return false,
    };
    let payload = match collect_payload(hwnd) {
        Ok(payload) => payload,
        Err(e) => {
            message_box(hwnd, &e, MB_ICONERROR);
            return false;
        }
    };
    match persist(&path, &payload, true) {
        Ok(()) => {
            GUI_DIRTY.store(false, Ordering::SeqCst);
            true
        }
        Err(e) => {
            message_box(hwnd, &format!("保存失败：{}", e), MB_ICONERROR);
            false
        }
    }
}

fn restore_defaults(hwnd: isize) {
    let path = match GUI_PATH.lock().ok().and_then(|p| p.clone()) {
        Some(path) => path,
        None => return,
    };
    let def = default_path(&path);
    let cfg = if def.exists() {
        Config::load_from_path(&def)
    } else {
        Config::default()
    };
    load_values(hwnd, &cfg);
    // 恢复默认会改变界面值（相对已保存配置属于未保存修改）
    GUI_DIRTY.store(true, Ordering::SeqCst);
    set_status(hwnd, "已恢复默认");
}

extern "system" fn wnd_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_COMMAND => {
            let id = (w_param & 0xFFFF) as i32;
            let code = ((w_param >> 16) & 0xFFFF) as u32;
            // 编辑框内容变化（用户输入或保存语义的程序化写入）→ 标记未保存修改
            if code == EN_CHANGE && !GUI_LOADING.load(Ordering::SeqCst) {
                GUI_DIRTY.store(true, Ordering::SeqCst);
            }
            if code == BN_CLICKED {
                if (ID_BIND_SET_BASE..ID_BIND_SET_BASE + ID_BINDING_COUNT).contains(&id) {
                    toggle_key_capture(hwnd, ID_BINDING_BASE + (id - ID_BIND_SET_BASE));
                } else if (ID_MACRO_SRC_BTN_BASE..ID_MACRO_SRC_BTN_BASE + MACRO_ROWS).contains(&id) {
                    toggle_key_capture(hwnd, ID_MACRO_SRC_BASE + (id - ID_MACRO_SRC_BTN_BASE));
                } else if (ID_MACRO_TGT_BTN_BASE..ID_MACRO_TGT_BTN_BASE + MACRO_ROWS).contains(&id) {
                    toggle_key_capture(hwnd, ID_MACRO_TGT_BASE + (id - ID_MACRO_TGT_BTN_BASE));
                } else if (ID_MACRO_DEL_BASE..ID_MACRO_DEL_BASE + MACRO_ROWS).contains(&id) {
                    let row = id - ID_MACRO_DEL_BASE;
                    set_text(hwnd, ID_MACRO_SRC_BASE + row, "");
                    set_text(hwnd, ID_MACRO_TGT_BASE + row, "");
                    set_text(hwnd, ID_MACRO_NOTE_BASE + row, "");
                    set_status(hwnd, &format!("已清空第 {} 行映射", row + 1));
                } else {
                    match id {
                        ID_LOG_LEVEL => {
                            let levels = ["DEBUG", "INFO", "WARN", "ERROR"];
                            if let Some(index) = popup_select(hwnd, ID_LOG_LEVEL, &levels) {
                                LOG_LEVEL_INDEX.store(index, Ordering::SeqCst);
                                set_text(hwnd, ID_LOG_LEVEL, levels[index]);
                                GUI_DIRTY.store(true, Ordering::SeqCst);
                                set_status(hwnd, "日志级别已更改，点击「保存设置」生效");
                            }
                        }
                        ID_LOG_BACKUP => {
                            let items = ["1", "2", "3", "5", "10"];
                            if let Some(index) = popup_select(hwnd, ID_LOG_BACKUP, &items) {
                                LOG_BACKUP_INDEX.store(index, Ordering::SeqCst);
                                set_text(hwnd, ID_LOG_BACKUP, items[index]);
                                GUI_DIRTY.store(true, Ordering::SeqCst);
                                set_status(hwnd, "备份数量已更改，点击「保存设置」生效");
                            }
                        }
                        ID_LOG_MAX_SIZE_SET => {
                            let labels = ["1 MB", "5 MB", "10 MB", "50 MB", "100 MB", "200 MB"];
                            let values = [
                                "1048576",
                                "5242880",
                                "10485760",
                                "52428800",
                                "104857600",
                                "209715200",
                            ];
                            if let Some(index) = popup_select(hwnd, ID_LOG_MAX_SIZE_SET, &labels) {
                                set_text(hwnd, ID_LOG_MAX_SIZE, values[index]);
                                set_status(hwnd, "最大日志大小已更改，点击「保存设置」生效");
                            }
                        }
                        ID_AUTOSTART | ID_RUN_AS_ADMIN | ID_STARTUP_NOTIFICATION => {
                            let next = !is_checked(hwnd, id);
                            set_checked(hwnd, id, next);
                            GUI_DIRTY.store(true, Ordering::SeqCst);
                            set_status(hwnd, "设置已更改，点击「保存设置」生效");
                        }
                        ID_PICK_MAIN_LOG => {
                            let current = get_text(hwnd, ID_LOG_FILE);
                            pick_log_file(hwnd, &current, ID_LOG_FILE);
                        }
                        ID_PICK_ERROR_LOG => {
                            let current = get_text(hwnd, ID_ERR_LOG_FILE);
                            pick_log_file(hwnd, &current, ID_ERR_LOG_FILE);
                        }
                        ID_SAVE => save_settings(hwnd),
                        ID_SAVE_DEFAULT => save_defaults(hwnd),
                        ID_RESTORE_DEFAULT => restore_defaults(hwnd),
                        ID_CLOSE => {
                            // 走 WM_CLOSE：未保存修改时先弹确认
                            unsafe {
                                SendMessageW(hwnd, WM_CLOSE, 0, 0);
                            }
                        }
                        _ => {}
                    }
                }
            }
            0
        }
        WM_NOTIFY => {
            let nm = unsafe { &*(l_param as *const Nmhdr) };
            let tab = unsafe { GetDlgItem(hwnd, ID_TAB) };
            if nm.hwnd_from == tab && nm.code == TCN_SELCHANGE {
                let selected = unsafe { SendMessageW(tab, TCM_GETCURSEL, 0, 0) }.max(0) as usize;
                show_page(hwnd, selected.min(2));
            }
            0
        }
        WM_HSCROLL => {
            // 滑块拖动属于设置修改
            if !GUI_LOADING.load(Ordering::SeqCst) {
                GUI_DIRTY.store(true, Ordering::SeqCst);
            }
            update_slider_labels(hwnd);
            0
        }
        WM_DRAWITEM => {
            let di = unsafe { &*(l_param as *const DrawItemStruct) };
            let tab = unsafe { GetDlgItem(hwnd, ID_TAB) };
            if di.hwnd_item == tab {
                draw_tab_item(di);
            } else if di.ctl_type == ODT_BUTTON {
                let auto = unsafe { GetDlgItem(hwnd, ID_AUTOSTART) };
                let admin = unsafe { GetDlgItem(hwnd, ID_RUN_AS_ADMIN) };
                let notify = unsafe { GetDlgItem(hwnd, ID_STARTUP_NOTIFICATION) };
                let label = window_text(di.hwnd_item);
                if di.hwnd_item == auto
                    || di.hwnd_item == admin
                    || di.hwnd_item == notify
                    || label.starts_with("开机时自动启动")
                    || label.starts_with("以管理员身份启动")
                    || label.starts_with("启动通知")
                {
                    draw_checkbox(di);
                } else {
                    draw_button(di);
                }
            }
            0
        }
        WM_CTLCOLOREDIT => unsafe {
            SetBkMode(w_param as isize, TRANSPARENT_BK);
            GetStockObject(0) as isize // WHITE_BRUSH
        },
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => unsafe {
            SetBkMode(w_param as isize, TRANSPARENT_BK);
            GetSysColorBrush(15) as isize
        },
        WM_CLOSE => {
            if GUI_DIRTY.load(Ordering::SeqCst) {
                let choice = message_box_choice(
                    hwnd,
                    "设置已修改但尚未保存。\n\n「是」= 保存并重启应用\n「否」= 直接关闭（丢弃修改）\n「取消」= 返回设置界面",
                    MB_YESNOCANCEL | MB_ICONQUESTION,
                );
                if choice == IDYES {
                    if persist_current(hwnd) {
                        set_status(hwnd, "保存成功，重启程序后生效");
                        restart_app(hwnd);
                    }
                    // 保存失败或未触发重启：留在设置界面
                } else if choice == IDNO {
                    unsafe {
                        DestroyWindow(hwnd);
                    }
                }
                // 取消：留在设置界面
                return 0;
            }
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            GUI_OPEN.store(false, Ordering::SeqCst);
            GUI_HWND.store(0, Ordering::SeqCst);
            if let Ok(mut controls) = PAGE_CONTROLS.lock() {
                controls.clear();
            }
            if let Ok(mut states) = CHECK_STATES.lock() {
                states.clear();
            }
            GUI_DIRTY.store(false, Ordering::SeqCst);
            crate::win32::trim_working_set();
            // 独立 --config 进程：窗口销毁后退出消息循环结束进程；
            // worker 内的设置窗口不能投递 WM_QUIT（会误退整个应用）
            if !WORKER_PROCESS.load(Ordering::SeqCst) {
                unsafe {
                    PostQuitMessage(0);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

pub fn open(path: PathBuf) {
    if GUI_OPEN.load(Ordering::SeqCst) {
        let hwnd = GUI_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
        return;
    }

    let scale_pct = detect_scale_pct();
    DPI_SCALE_PCT.store(scale_pct, Ordering::SeqCst);
    gui_font();

    let cfg = Config::load_from_path(&path);
    if let Ok(mut guard) = GUI_PATH.lock() {
        *guard = Some(path);
    }
    if let Ok(mut controls) = PAGE_CONTROLS.lock() {
        controls.clear();
    }

    let h_instance = unsafe { GetModuleHandleW(ptr::null()) };
    let icc = InitCommonControlsEx {
        dw_size: mem::size_of::<InitCommonControlsEx>() as u32,
        dw_icc: 0x00000004 | 0x00000008 | 0x00004000,
    };
    unsafe {
        InitCommonControlsEx(&icc);
    }
    register_control_class(h_instance, "KeyMouseRustSlider", slider_proc);
    register_control_class(h_instance, "KeyMouseRustCopyText", copy_text_proc);
    register_control_class(h_instance, "KeyMouseRustHelpText", help_text_proc);

    let class_name = wide("KeyMouseRustConfig");
    let wc = WndClassExW {
        cb_size: mem::size_of::<WndClassExW>() as u32,
        style: 0,
        lpfn_wnd_proc: Some(wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 16, // COLOR_BTNFACE + 1 system brush
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
        h_icon_sm: 0,
    };

    unsafe {
        let atom = RegisterClassExW(&wc);
        if atom == 0 {
            let err = GetLastError();
            if err != 1410 {
                crate::errln!("[KeyMouse Rust] RegisterClassExW(config) failed: {}", err);
            }
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wide("KeyMouse 设置").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            sc(180),
            sc(110),
            sc(790),
            sc(660),
            0,
            0,
            h_instance,
            ptr::null(),
        );
        if hwnd == 0 {
            crate::errln!(
                "[KeyMouse Rust] CreateWindowExW(config) failed: {}",
                GetLastError()
            );
            return;
        }
        let icon = crate::ui::app_icon();
        if icon != 0 {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon);
        }
        build_controls(hwnd, h_instance);
        GUI_HWND.store(hwnd, Ordering::SeqCst);
        GUI_OPEN.store(true, Ordering::SeqCst);
        load_values(hwnd, &cfg);
        show_page(hwnd, 0);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((b as u32) << 16) | ((g as u32) << 8) | r as u32
}

fn register_control_class(h_instance: isize, name: &str, proc: WndProc) -> bool {
    let class_name = wide(name);
    let wc = WndClassExW {
        cb_size: mem::size_of::<WndClassExW>() as u32,
        style: 0,
        lpfn_wnd_proc: Some(proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 16,
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_name.as_ptr(),
        h_icon_sm: 0,
    };
    unsafe {
        RegisterClassExW(&wc) != 0 || GetLastError() == 1410
    }
}

fn slider_set_value_from_x(hwnd: isize, x: i32) {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SliderData };
    if data.is_null() {
        return;
    }
    let data = unsafe { &mut *data };
    let mut rect = RectWin::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let usable = (rect.right - rect.left - sc(20)).max(1);
    let ratio = ((x - sc(10)).clamp(0, usable) as f64) / usable as f64;
    let value = data.min as f64 + ratio * (data.max - data.min) as f64;
    data.pos = value.round() as i32;
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 1);
        PostMessageW(data.parent, WM_HSCROLL, 0, hwnd as isize);
    }
}

fn paint_slider(hwnd: isize) {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SliderData };
    if data.is_null() {
        return;
    }
    let data = unsafe { &*data };
    let mut rect = RectWin::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let mut paint = PaintStruct::default();
    let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
    if hdc == 0 {
        return;
    }
    let mid_y = (rect.top + rect.bottom) / 2;
    let left = rect.left + sc(10);
    let right = rect.right - sc(10);
    let usable = (right - left).max(1);
    let x = left + ((data.pos - data.min) as f64 * usable as f64 / (data.max - data.min).max(1) as f64).round() as i32;

    unsafe {
        let pen = CreatePen(0, sc(3), rgb(205, 205, 205));
        let old_pen = SelectObject(hdc, pen);
        MoveToEx(hdc, left, mid_y, ptr::null_mut());
        LineTo(hdc, right, mid_y);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);

        let brush = CreateSolidBrush(rgb(37, 99, 235));
        let border = CreatePen(0, 1, rgb(29, 78, 216));
        let old_brush = SelectObject(hdc, brush);
        let old_border = SelectObject(hdc, border);
        RoundRect(hdc, x - sc(7), mid_y - sc(9), x + sc(7), mid_y + sc(9), sc(5), sc(5));
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_border);
        DeleteObject(brush);
        DeleteObject(border);
        EndPaint(hwnd, &paint);
    }
}

extern "system" fn slider_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_CREATE => {
            let data = Box::new(SliderData {
                min: 0,
                max: 100,
                pos: 0,
                parent: unsafe { GetParent(hwnd) },
            });
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(data) as isize);
            }
            0
        }
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            if ptr != 0 {
                drop(unsafe { Box::from_raw(ptr as *mut SliderData) });
            }
            0
        }
        KM_SLIDER_SET_RANGE => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SliderData };
            if !data.is_null() {
                let data = unsafe { &mut *data };
                data.min = w_param as i32;
                data.max = l_param as i32;
                if data.max <= data.min {
                    data.max = data.min + 1;
                }
                data.pos = data.pos.clamp(data.min, data.max);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 1);
                }
            }
            0
        }
        KM_SLIDER_SETPOS => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SliderData };
            if !data.is_null() {
                let data = unsafe { &mut *data };
                data.pos = (l_param as i32).clamp(data.min, data.max);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 1);
                }
            }
            0
        }
        KM_SLIDER_GETPOS => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SliderData };
            if data.is_null() {
                0
            } else {
                unsafe { (*data).pos as isize }
            }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_slider(hwnd);
            0
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE => {
            if msg == WM_LBUTTONDOWN || (w_param & 1) != 0 {
                let x = (l_param as i32) & 0xFFFF;
                slider_set_value_from_x(hwnd, x);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn char_index_at_point(hwnd: isize, data: &CopyTextData, x: i32, y: i32) -> usize {
    let hdc = unsafe { GetDC(hwnd) };
    if hdc == 0 {
        return data.text.chars().count();
    }
    unsafe {
        SelectObject(hdc, gui_font());
    }
    let line_height = sc(18);
    let line_index = (y.max(0) / line_height) as usize;
    let mut offset = 0usize;
    let mut result = data.text.chars().count();
    for (index, line) in data.text.split('\n').enumerate() {
        let chars: Vec<char> = line.chars().collect();
        if index == line_index {
            let mut best = 0usize;
            for count in 0..=chars.len() {
                let prefix: String = chars[..count].iter().collect();
                let wide_prefix = wide(&prefix);
                let mut size = Size::default();
                unsafe {
                    GetTextExtentPoint32W(hdc, wide_prefix.as_ptr(), count as i32, &mut size);
                }
                if size.cx <= x - sc(10) {
                    best = count;
                } else {
                    break;
                }
            }
            result = offset + best;
            break;
        }
        offset += chars.len() + 1;
    }
    unsafe {
        ReleaseDC(hwnd, hdc);
    }
    result
}

fn paint_copy_text(hwnd: isize) {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
    if data.is_null() {
        return;
    }
    let data = unsafe { &*data };
    let mut rect = RectWin::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let mut paint = PaintStruct::default();
    let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
    if hdc == 0 {
        return;
    }
    unsafe {
        let brush = CreateSolidBrush(rgb(255, 255, 255));
        let pen = CreatePen(0, 1, rgb(190, 195, 205));
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, rect.left, rect.top, rect.right - 1, rect.bottom - 1, sc(10), sc(10));
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);

        SelectObject(hdc, gui_font());
        SetBkMode(hdc, TRANSPARENT_BK);
        SetTextColor(hdc, rgb(35, 40, 50));
    }

    let line_height = sc(18);
    let lines: Vec<&str> = data.text.split('\n').collect();
    let single_line = lines.len() == 1;
    let sel_a = data.sel_start.min(data.sel_end);
    let sel_b = data.sel_start.max(data.sel_end);
    let mut offset = 0usize;
    for (index, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let text_wide = wide(line);
        let mut line_size = Size::default();
        unsafe {
            GetTextExtentPoint32W(
                hdc,
                text_wide.as_ptr(),
                chars.len() as i32,
                &mut line_size,
            );
        }
        let x_pos = if single_line {
            rect.left + (rect.right - rect.left - line_size.cx) / 2
        } else {
            rect.left + sc(10)
        };
        let y_pos = if single_line {
            rect.top + (rect.bottom - rect.top - line_size.cy) / 2
        } else {
            rect.top + sc(8) + index as i32 * line_height
        };
        unsafe {
            TextOutW(hdc, x_pos, y_pos, text_wide.as_ptr(), chars.len() as i32);
        }
        let line_start = offset;
        let line_end = offset + chars.len();
        if sel_b > line_start && sel_a < line_end {
            let a = sel_a.max(line_start) - line_start;
            let b = sel_b.min(line_end) - line_start;
            if b > a {
                let prefix: String = chars[..a].iter().collect();
                let prefix_wide = wide(&prefix);
                let mut size = Size::default();
                unsafe {
                    GetTextExtentPoint32W(hdc, prefix_wide.as_ptr(), a as i32, &mut size);
                }
                let selected: String = chars[a..b].iter().collect();
                let selected_wide = wide(&selected);
                unsafe {
                    SetBkMode(hdc, OPAQUE_BK);
                    SetBkColor(hdc, rgb(37, 99, 235));
                    SetTextColor(hdc, rgb(255, 255, 255));
                    TextOutW(
                        hdc,
                        x_pos + size.cx,
                        y_pos,
                        selected_wide.as_ptr(),
                        (b - a) as i32,
                    );
                    SetBkMode(hdc, TRANSPARENT_BK);
                    SetTextColor(hdc, rgb(35, 40, 50));
                }
            }
        }
        offset = line_end + 1;
    }
    unsafe {
        EndPaint(hwnd, &paint);
    }
}

fn copy_text_selection(hwnd: isize) {
    let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
    if data.is_null() {
        return;
    }
    let data = unsafe { &*data };
    let a = data.sel_start.min(data.sel_end);
    let b = data.sel_start.max(data.sel_end);
    if a >= b {
        return;
    }
    let selected: String = data.text.chars().skip(a).take(b - a).collect();
    let wide_text = wide(&selected);
    let bytes = wide_text.len() * 2;
    unsafe {
        let handle = GlobalAlloc(0x0042, bytes);
        if handle == 0 {
            return;
        }
        let ptr = GlobalLock(handle) as *mut u16;
        if ptr.is_null() {
            GlobalFree(handle);
            return;
        }
        ptr::copy_nonoverlapping(wide_text.as_ptr(), ptr, wide_text.len());
        GlobalUnlock(handle);
        if OpenClipboard(hwnd) != 0 {
            EmptyClipboard();
            let result = SetClipboardData(CF_UNICODETEXT, handle);
            CloseClipboard();
            if result == 0 {
                GlobalFree(handle);
            }
        } else {
            GlobalFree(handle);
        }
    }
}

extern "system" fn copy_text_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_CREATE => {
            let data = Box::new(CopyTextData {
                text: String::new(),
                sel_start: 0,
                sel_end: 0,
            });
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(data) as isize);
            }
            0
        }
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            if ptr != 0 {
                drop(unsafe { Box::from_raw(ptr as *mut CopyTextData) });
            }
            0
        }
        WM_GETTEXTLENGTH => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
            if data.is_null() {
                0
            } else {
                unsafe { (*data).text.chars().count() as isize }
            }
        }
        WM_GETTEXT => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
            if data.is_null() || l_param == 0 {
                return 0;
            }
            let data = unsafe { &*data };
            let max = w_param.max(1);
            let chars: Vec<u16> = data
                .text
                .encode_utf16()
                .take(max.saturating_sub(1))
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                ptr::copy_nonoverlapping(chars.as_ptr(), l_param as *mut u16, chars.len());
            }
            (chars.len() - 1) as isize
        }
        WM_SETTEXT => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
            if !data.is_null() {
                let data = unsafe { &mut *data };
                let ptr = l_param as *const u16;
                let mut text = String::new();
                if !ptr.is_null() {
                    unsafe {
                        let mut len = 0usize;
                        while *ptr.add(len) != 0 {
                            len += 1;
                        }
                        text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                    }
                }
                data.text = text;
                data.sel_start = 0;
                data.sel_end = 0;
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 1);
                }
            }
            1
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_copy_text(hwnd);
            0
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE => {
            let data = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CopyTextData };
            if !data.is_null() {
                let x = (l_param as i32) & 0xFFFF;
                let y = ((l_param as i32) >> 16) & 0xFFFF;
                let index = char_index_at_point(hwnd, unsafe { &*data }, x, y);
                let data = unsafe { &mut *data };
                let mut changed = false;
                if msg == WM_LBUTTONDOWN {
                    data.sel_start = index;
                    data.sel_end = index;
                    changed = true;
                    unsafe {
                        SetFocus(hwnd);
                    }
                } else if (w_param & 1) != 0 && data.sel_end != index {
                    data.sel_end = index;
                    changed = true;
                }
                if changed {
                    unsafe {
                        InvalidateRect(hwnd, ptr::null(), 1);
                    }
                }
            }
            0
        }
        WM_KEYDOWN => {
            if w_param == 0x43 {
                copy_text_selection(hwnd);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn window_text(hwnd: isize) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len])
    }
}

const HELP_TITLE_RUNS: [&str; 3] = ["命令模式：", "区域选择模式：", "内部切换："];

fn paint_help_text(hwnd: isize, text: &str) {
    let mut rect = RectWin::default();
    unsafe {
        GetClientRect(hwnd, &mut rect);
    }
    let mut paint = PaintStruct::default();
    let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
    if hdc == 0 {
        return;
    }
    unsafe {
        let brush = CreateSolidBrush(rgb(255, 255, 255));
        let pen = CreatePen(0, 1, rgb(190, 195, 205));
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, rect.left, rect.top, rect.right - 1, rect.bottom - 1, sc(10), sc(10));
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);

        SetBkMode(hdc, TRANSPARENT_BK);
        SetTextColor(hdc, rgb(35, 40, 50));
    }

    let pad_x = sc(12);
    let pad_y = sc(9);
    let max_width = (rect.right - rect.left - pad_x * 2).max(1);
    let line_height = sc(19);
    let paragraph_gap = sc(9);
    let bold_font = gui_bold_font();
    let normal_font = gui_font();

    // 按指定字体测量文本宽度
    fn measure(hdc: isize, bold: bool, text: &str, bold_font: isize, normal_font: isize) -> i32 {
        unsafe {
            let old = SelectObject(hdc, if bold { bold_font } else { normal_font });
            let wide_text = wide(text);
            let mut size = Size::default();
            GetTextExtentPoint32W(
                hdc,
                wide_text.as_ptr(),
                text.chars().count() as i32,
                &mut size,
            );
            SelectObject(hdc, old);
            size.cx
        }
    }

    // 绘制一行（由若干常规/加粗分段组成）
    fn draw_line(
        hdc: isize,
        x: i32,
        y: i32,
        line: &[(bool, String)],
        bold_font: isize,
        normal_font: isize,
    ) -> i32 {
        let mut cursor = x;
        for (bold, seg) in line {
            let seg_w = measure(hdc, *bold, seg, bold_font, normal_font);
            let seg_wide = wide(seg);
            unsafe {
                SelectObject(hdc, if *bold { bold_font } else { normal_font });
                TextOutW(hdc, cursor, y, seg_wide.as_ptr(), seg.chars().count() as i32);
            }
            cursor += seg_w;
        }
        cursor - x
    }

    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut y = rect.top + pad_y;
    for paragraph in normalized.split('\n') {
        if paragraph.is_empty() {
            y += paragraph_gap;
            continue;
        }
        // 标题前缀（含冒号）用粗体，其余为常规体
        let mut runs: Vec<(bool, String)> = Vec::new();
        let mut body = paragraph;
        for title in HELP_TITLE_RUNS {
            if body.starts_with(title) {
                runs.push((true, title.to_string()));
                body = &body[title.len()..];
                break;
            }
        }
        if !body.is_empty() {
            runs.push((false, body.to_string()));
        }

        // 逐字符换行，行由分段组成，按各段实际宽度累计
        let mut line: Vec<(bool, String)> = Vec::new();
        let mut line_width = 0i32;
        for (bold, run) in &runs {
            for ch in run.chars() {
                let (merged, prev_last_w, cand_w, candidate) = match line.last() {
                    Some((b, s)) if *b == *bold => {
                        let mut candidate = s.clone();
                        candidate.push(ch);
                        let prev_w = measure(hdc, *bold, s, bold_font, normal_font);
                        let cand_w = measure(hdc, *bold, &candidate, bold_font, normal_font);
                        (true, prev_w, cand_w, candidate)
                    }
                    _ => {
                        let cand_w = measure(hdc, *bold, &ch.to_string(), bold_font, normal_font);
                        (false, 0, cand_w, ch.to_string())
                    }
                };
                let new_line_width = if merged {
                    line_width - prev_last_w + cand_w
                } else {
                    line_width + cand_w
                };
                if !line.is_empty() && new_line_width > max_width {
                    draw_line(hdc, rect.left + pad_x, y, &line, bold_font, normal_font);
                    y += line_height;
                    line.clear();
                    // 断行后新行只从当前字符开始（该字符总是新起一个分段）
                    let w = measure(hdc, *bold, &ch.to_string(), bold_font, normal_font);
                    line_width = w;
                    line.push((*bold, ch.to_string()));
                } else {
                    if merged {
                        if let Some((_, s)) = line.last_mut() {
                            s.push(ch);
                        }
                    } else {
                        line.push((*bold, candidate));
                    }
                    line_width = new_line_width;
                }
            }
        }
        if !line.is_empty() {
            draw_line(hdc, rect.left + pad_x, y, &line, bold_font, normal_font);
            y += line_height;
        }
        y += sc(4);
    }
    unsafe {
        EndPaint(hwnd, &paint);
    }
}

#[repr(C)]
struct CreateStructW {
    lp_create_params: isize,
    h_instance: isize,
    h_menu: isize,
    hwnd_parent: isize,
    cy: i32,
    cx: i32,
    y: i32,
    x: i32,
    style: u32,
    lpsz_name: *const u16,
    lpsz_class: *const u16,
    dw_ex_style: u32,
}

extern "system" fn help_text_proc(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_CREATE => {
            let mut text = String::new();
            let cs = unsafe { &*(l_param as *const CreateStructW) };
            if !cs.lpsz_name.is_null() {
                unsafe {
                    let raw = cs.lpsz_name;
                    let mut len = 0usize;
                    while *raw.add(len) != 0 {
                        len += 1;
                    }
                    text = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
                }
            }
            let data = Box::new(text);
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(data) as isize);
            }
            0
        }
        WM_NCDESTROY => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            if ptr != 0 {
                drop(unsafe { Box::from_raw(ptr as *mut String) });
            }
            0
        }
        WM_SETTEXT => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut String };
            if !ptr.is_null() {
                let raw = l_param as *const u16;
                let mut text = String::new();
                if !raw.is_null() {
                    unsafe {
                        let mut len = 0usize;
                        while *raw.add(len) != 0 {
                            len += 1;
                        }
                        text = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
                    }
                }
                unsafe {
                    *ptr = text;
                    InvalidateRect(hwnd, ptr::null(), 1);
                }
            }
            1
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut String };
            if !ptr.is_null() {
                let text = unsafe { (*ptr).clone() };
                paint_help_text(hwnd, &text);
            } else {
                unsafe {
                    let mut paint = PaintStruct::default();
                    BeginPaint(hwnd, &mut paint);
                    EndPaint(hwnd, &paint);
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn draw_button(di: &DrawItemStruct) {
    let text = wide(&window_text(di.hwnd_item));
    let mut rect = di.rc_item;
    unsafe {
        let shadow_brush = CreateSolidBrush(rgb(214, 220, 230));
        let shadow_pen = CreatePen(0, 1, rgb(178, 186, 198));
        let old_brush = SelectObject(di.hdc, shadow_brush);
        let old_pen = SelectObject(di.hdc, shadow_pen);
        RoundRect(
            di.hdc,
            rect.left + sc(1),
            rect.top + sc(3),
            rect.right - sc(1),
            rect.bottom + sc(1),
            sc(10),
            sc(10),
        );
        SelectObject(di.hdc, old_brush);
        SelectObject(di.hdc, old_pen);
        DeleteObject(shadow_brush);
        DeleteObject(shadow_pen);

        let brush = CreateSolidBrush(rgb(255, 255, 255));
        let pen = CreatePen(0, 1, rgb(150, 160, 175));
        let old_brush = SelectObject(di.hdc, brush);
        let old_pen = SelectObject(di.hdc, pen);
        RoundRect(
            di.hdc,
            rect.left + sc(1),
            rect.top + sc(1),
            rect.right - sc(1),
            rect.bottom - sc(2),
            sc(9),
            sc(9),
        );
        let highlight_pen = CreatePen(0, 1, rgb(255, 255, 255));
        let prev_pen = SelectObject(di.hdc, highlight_pen);
        MoveToEx(di.hdc, rect.left + sc(8), rect.top + sc(2), ptr::null_mut());
        LineTo(di.hdc, rect.right - sc(8), rect.top + sc(2));
        SelectObject(di.hdc, prev_pen);
        DeleteObject(highlight_pen);

        let full_rect = rect;
        let is_dropdown = matches!(di.ctl_id as i32, ID_LOG_LEVEL | ID_LOG_BACKUP);
        rect.left += sc(2);
        rect.right -= sc(2);
        rect.top -= sc(1);
        if is_dropdown {
            rect.right -= sc(22);
        }
        SetBkMode(di.hdc, TRANSPARENT_BK);
        SetTextColor(di.hdc, rgb(35, 40, 50));
        DrawTextW(
            di.hdc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if is_dropdown {
            let arrow = wide("▼");
            let mut arrow_rect = full_rect;
            arrow_rect.left = arrow_rect.right - sc(24);
            arrow_rect.right -= sc(8);
            arrow_rect.top -= sc(1);
            SetTextColor(di.hdc, rgb(70, 80, 95));
            DrawTextW(
                di.hdc,
                arrow.as_ptr(),
                -1,
                &mut arrow_rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        SelectObject(di.hdc, old_brush);
        SelectObject(di.hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

fn draw_checkbox(di: &DrawItemStruct) {
    let checked = is_checked(0, di.ctl_id as i32);
    let text = wide(&window_text(di.hwnd_item));
    let box_size = sc(16);
    let box_left = di.rc_item.left + sc(3);
    let box_top = di.rc_item.top + (di.rc_item.bottom - di.rc_item.top - box_size) / 2;
    unsafe {
        let brush = CreateSolidBrush(if checked {
            rgb(37, 99, 235)
        } else {
            rgb(255, 255, 255)
        });
        let pen = CreatePen(0, 1, rgb(37, 99, 235));
        let old_brush = SelectObject(di.hdc, brush);
        let old_pen = SelectObject(di.hdc, pen);
        Rectangle(di.hdc, box_left, box_top, box_left + box_size, box_top + box_size);
        if checked {
            let white_pen = CreatePen(0, sc(2), rgb(255, 255, 255));
            let prev_pen = SelectObject(di.hdc, white_pen);
            MoveToEx(di.hdc, box_left + sc(4), box_top + sc(8), ptr::null_mut());
            LineTo(di.hdc, box_left + sc(7), box_top + sc(12));
            LineTo(di.hdc, box_left + sc(13), box_top + sc(4));
            SelectObject(di.hdc, prev_pen);
            DeleteObject(white_pen);
        }
        SelectObject(di.hdc, old_brush);
        SelectObject(di.hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);

        let mut text_rect = di.rc_item;
        text_rect.left += sc(24);
        SetBkMode(di.hdc, TRANSPARENT_BK);
        SetTextColor(di.hdc, rgb(35, 40, 50));
        DrawTextW(
            di.hdc,
            text.as_ptr(),
            -1,
            &mut text_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

fn draw_tab_item(di: &DrawItemStruct) {
    let titles = ["键位设置", "按键映射", "通用设置"];
    let index = di.item_data;
    let title = titles.get(index).copied().unwrap_or("");
    let text = wide(title);
    let selected = (di.item_state & ODS_SELECTED) != 0;
    let mut rect = di.rc_item;
    unsafe {
        let brush = CreateSolidBrush(if selected {
            rgb(37, 99, 235)
        } else {
            rgb(240, 240, 240)
        });
        let pen = CreatePen(0, 1, rgb(190, 195, 205));
        let old_brush = SelectObject(di.hdc, brush);
        let old_pen = SelectObject(di.hdc, pen);
        Rectangle(di.hdc, rect.left, rect.top, rect.right, rect.bottom);
        SetBkMode(di.hdc, TRANSPARENT_BK);
        SetTextColor(di.hdc, if selected { rgb(255, 255, 255) } else { rgb(50, 55, 65) });
        rect.top += sc(2);
        DrawTextW(
            di.hdc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(di.hdc, old_brush);
        SelectObject(di.hdc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

pub fn is_open() -> bool {
    GUI_OPEN.load(Ordering::SeqCst)
}

fn build_tabs(tab: isize) {
    for (idx, title) in ["键位设置", "按键映射", "通用设置"].iter().enumerate() {
        let text = wide(title);
        let item = TcItemW {
            mask: 0x0001 | 0x0008, // TCIF_TEXT | TCIF_PARAM
            dw_state: 0,
            dw_state_mask: 0,
            psz_text: text.as_ptr(),
            cch_text: title.len() as u32,
            i_image: 0,
            l_param: idx as isize,
        };
        unsafe {
            SendMessageW(tab, TCM_INSERTITEMW, idx, &item as *const TcItemW as isize);
        }
    }
}
