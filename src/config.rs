use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MOD_ALT: u8 = 1;
pub const MOD_CTRL: u8 = 2;
pub const MOD_SHIFT: u8 = 4;
pub const MOD_WIN: u8 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroAction {
    SendKeys { mods: u8, vk: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    pub vk: u32,
    pub mods: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    ScrollUp,
    ScrollDown,
    LeftClick,
    RightClick,
    MiddleClick,
    StickyLeft,
    ToggleModeInternal,
    ToggleModeHotkey,
    ExitProgram,
    CommandMode,
    RegionSelect,
}

impl Action {
    pub fn from_config_key(key: &str) -> Option<Self> {
        match key {
            "move_up" => Some(Self::MoveUp),
            "move_down" => Some(Self::MoveDown),
            "move_left" => Some(Self::MoveLeft),
            "move_right" => Some(Self::MoveRight),
            "scroll_up" => Some(Self::ScrollUp),
            "scroll_down" => Some(Self::ScrollDown),
            "left_click" => Some(Self::LeftClick),
            "right_click" => Some(Self::RightClick),
            "middle_click" => Some(Self::MiddleClick),
            "sticky_left_click" => Some(Self::StickyLeft),
            "toggle_mode_internal" => Some(Self::ToggleModeInternal),
            "toggle_mode_hotkey" => Some(Self::ToggleModeHotkey),
            "exit_program" => Some(Self::ExitProgram),
            "command_mode_toggle" => Some(Self::CommandMode),
            "enter_region_select_mode" => Some(Self::RegionSelect),
            _ => None,
        }
    }

    pub fn config_key(self) -> &'static str {
        match self {
            Self::MoveUp => "move_up",
            Self::MoveDown => "move_down",
            Self::MoveLeft => "move_left",
            Self::MoveRight => "move_right",
            Self::ScrollUp => "scroll_up",
            Self::ScrollDown => "scroll_down",
            Self::LeftClick => "left_click",
            Self::RightClick => "right_click",
            Self::MiddleClick => "middle_click",
            Self::StickyLeft => "sticky_left_click",
            Self::ToggleModeInternal => "toggle_mode_internal",
            Self::ToggleModeHotkey => "toggle_mode_hotkey",
            Self::ExitProgram => "exit_program",
            Self::CommandMode => "command_mode_toggle",
            Self::RegionSelect => "enter_region_select_mode",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub binds: HashMap<Combo, Action>,
    pub speed: f64,
    pub shift_mul: f64,
    pub caps_mul: f64,
    pub delay_ms: u64,
    pub scroll_initial: f64,
    pub scroll_max: f64,
    pub scroll_accel: f64,
    pub scroll_pixels_per_notch: f64,
    pub autostart: bool,
    pub run_as_admin: bool,
    pub startup_notification: bool,
    pub log_level: u8,
    pub log_file_path: String,
    pub error_log_file: String,
    pub log_max_size: u64,
    pub log_backup_count: u32,
    pub macros: HashMap<u32, MacroAction>,
    pub macro_notes: HashMap<u32, String>,
    pub path: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            binds: default_binds(),
            speed: 16.0,
            shift_mul: 0.5,
            caps_mul: 0.2,
            delay_ms: 10,
            scroll_initial: 150.0,
            scroll_max: 1500.0,
            scroll_accel: 700.0,
            scroll_pixels_per_notch: 120.0,
            autostart: false,
            run_as_admin: true,
            startup_notification: true,
            log_level: 1,
            log_file_path: "logs/main.log".to_string(),
            error_log_file: "logs/error.log".to_string(),
            log_max_size: 10 * 1024 * 1024,
            log_backup_count: 5,
            macros: default_macros(),
            macro_notes: default_macro_notes(),
            path: PathBuf::from("config.ini"),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        Self::load_from_path(find_config_path())
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Self {
        let mut cfg = Self::default();
        let path = path.as_ref().to_path_buf();
        cfg.path = path.clone();

        let Ok(text) = fs::read_to_string(&path) else {
            return cfg;
        };

        let mut section = String::new();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let new_section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                if new_section == "commandmodemacros" {
                    cfg.macros.clear();
                }
                if new_section == "commandmodemacrosnotes" {
                    cfg.macro_notes.clear();
                }
                section = new_section;
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();

            match section.as_str() {
                "keybindings" => {
                    if let Some(action) = Action::from_config_key(&key) {
                        // A config line replaces the action's default/previous binding;
                        // otherwise the old combo would remain and win HashMap lookups.
                        cfg.binds.retain(|_, existing| *existing != action);
                        // 空值 = 显式解绑该动作（不回落到默认绑定）
                        if let Some(combo) = parse_combo(value) {
                            cfg.binds.insert(combo, action);
                        }
                    }
                }
                "settings" => match key.as_str() {
                    "mouse_move_speed" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.speed = v;
                        }
                    }
                    "mouse_speed_shift_multiplier" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.shift_mul = v;
                        }
                    }
                    "mouse_speed_capslock_multiplier" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.caps_mul = v;
                        }
                    }
                    "delay_per_step" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.delay_ms = (v * 1000.0).round().max(1.0) as u64;
                        }
                    }
                    "autostart" => {
                        cfg.autostart = matches!(
                            value.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        );
                    }
                    "run_as_admin" => {
                        cfg.run_as_admin = matches!(
                            value.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        );
                    }
                    "startup_notification" | "startup_notify" => {
                        cfg.startup_notification = matches!(
                            value.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        );
                    }
                    _ => {}
                },
                "commandmodemacros" => {
                    if let (Some(macro_vk), Some(action)) = (parse_key(&key), parse_macro(value)) {
                        cfg.macros.insert(macro_vk, action);
                    }
                }
                "commandmodemacrosnotes" => {
                    if let Some(macro_vk) = parse_key(&key) {
                        cfg.macro_notes.insert(macro_vk, value.to_string());
                    }
                }
                "smoothscrolling" => match key.as_str() {
                    "initial_velocity" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.scroll_initial = v;
                        }
                    }
                    "max_velocity" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.scroll_max = v;
                        }
                    }
                    "acceleration" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.scroll_accel = v;
                        }
                    }
                    "pixels_per_scroll" | "pixels_per_notch" => {
                        if let Ok(v) = value.parse::<f64>() {
                            cfg.scroll_pixels_per_notch = v;
                        }
                    }
                    _ => {}
                },
                "logging" => match key.as_str() {
                    "log_level" => {
                        cfg.log_level = match value.to_ascii_uppercase().as_str() {
                            "DEBUG" => 0,
                            "WARN" | "WARNING" => 2,
                            "ERROR" => 3,
                            _ => 1,
                        };
                    }
                    "log_file_path" => cfg.log_file_path = value.to_string(),
                    "error_log_file" => cfg.error_log_file = value.to_string(),
                    "log_max_size" => {
                        if let Ok(v) = value.parse::<u64>() {
                            cfg.log_max_size = v;
                        }
                    }
                    "log_backup_count" => {
                        if let Ok(v) = value.parse::<u32>() {
                            cfg.log_backup_count = v;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        cfg
    }

    pub fn vk_for(&self, action: Action) -> Option<u32> {
        self.combo_for(action).map(|combo| combo.vk)
    }

    pub fn combo_for(&self, action: Action) -> Option<Combo> {
        self.binds
            .iter()
            .find(|(_, a)| **a == action)
            .map(|(combo, _)| *combo)
    }

    pub fn resolve_path(&self, path: &str) -> PathBuf {
        let p = Path::new(path);
        if p.is_absolute() {
            return p.to_path_buf();
        }
        match self.path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(p),
            _ => p.to_path_buf(),
        }
    }

    pub fn replace_ini_section(
        path: impl AsRef<Path>,
        section: &str,
        entries: &[(String, String)],
    ) -> std::io::Result<()> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let target = section.to_ascii_lowercase();
        let mut output_lines: Vec<String> = Vec::new();
        let mut skip = false;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                let name = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
                skip = name == target;
                if skip {
                    continue;
                }
            }
            if !skip {
                output_lines.push(line.to_string());
            }
        }

        while output_lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
            output_lines.pop();
        }
        output_lines.push(format!("[{}]", section));
        for (key, value) in entries {
            output_lines.push(format!("{} = {}", key, value));
        }

        let mut output = output_lines.join("\r\n");
        output.push_str("\r\n");
        fs::write(path, output)
    }

    pub fn update_ini_values(
        path: impl AsRef<Path>,
        updates: &[(String, String, String)],
    ) -> std::io::Result<()> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let mut pending = vec![true; updates.len()];
        let mut section = String::new();

        for line in lines.iter_mut() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            if let Some((key, _)) = trimmed.split_once('=') {
                let key = key.trim();
                for (idx, (sec, wanted_key, value)) in updates.iter().enumerate() {
                    if pending[idx]
                        && section == sec.to_ascii_lowercase()
                        && key.eq_ignore_ascii_case(wanted_key)
                    {
                        *line = format!("{} = {}", wanted_key, value);
                        pending[idx] = false;
                        break;
                    }
                }
            }
        }

        for (idx, (sec, key, value)) in updates.iter().enumerate() {
            if !pending[idx] {
                continue;
            }
            let header = lines.iter().position(|line| {
                let trimmed = line.trim();
                trimmed.starts_with('[')
                    && trimmed.ends_with(']')
                    && trimmed[1..trimmed.len() - 1]
                        .trim()
                        .eq_ignore_ascii_case(sec.as_str())
            });
            match header {
                Some(header_idx) => {
                    let mut insert_at = header_idx + 1;
                    while insert_at < lines.len()
                        && !lines[insert_at].trim().starts_with('[')
                    {
                        insert_at += 1;
                    }
                    lines.insert(insert_at, format!("{} = {}", key, value));
                }
                None => {
                    lines.push(format!("[{}]", sec));
                    lines.push(format!("{} = {}", key, value));
                }
            }
        }

        let mut output = lines.join("\r\n");
        output.push_str("\r\n");
        fs::write(path, output)
    }

    pub fn set_autostart_in_file(path: impl AsRef<Path>, enabled: bool) -> std::io::Result<()> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let mut section = String::new();
        let mut found = false;

        for line in lines.iter_mut() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            if section == "settings" && trimmed.to_ascii_lowercase().starts_with("autostart") {
                if let Some((key, _)) = trimmed.split_once('=') {
                    if key.trim().eq_ignore_ascii_case("autostart") {
                        *line = format!("autostart = {}", enabled);
                        found = true;
                    }
                }
            }
        }

        if !found {
            let insert_at = lines
                .iter()
                .position(|line| line.trim().eq_ignore_ascii_case("[Settings]"))
                .map(|idx| idx + 1);
            match insert_at {
                Some(idx) => lines.insert(idx, format!("autostart = {}", enabled)),
                None => {
                    lines.push("[Settings]".to_string());
                    lines.push(format!("autostart = {}", enabled));
                }
            }
        }

        let mut output = lines.join("\r\n");
        output.push_str("\r\n");
        fs::write(path, output)
    }
}

fn find_config_path() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    if let Some(dir) = &exe_dir {
        let p = dir.join("config.ini");
        if p.exists() {
            return p;
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let p = cwd.join("config.ini");
    if p.exists() {
        return p;
    }
    exe_dir
        .map(|d| d.join("config.ini"))
        .unwrap_or_else(|| PathBuf::from("config.ini"))
}

fn parse_combo(text: &str) -> Option<Combo> {
    let mut mods = 0u8;
    let mut vk = None;
    for part in text.split('+') {
        let part = part.trim().to_ascii_lowercase();
        match part.as_str() {
            "<alt>" | "alt" => mods |= MOD_ALT,
            "<ctrl>" | "ctrl" | "control" => mods |= MOD_CTRL,
            "<shift>" | "shift" => mods |= MOD_SHIFT,
            "<win>" | "win" => mods |= MOD_WIN,
            "" => {}
            key => {
                let key = key
                    .strip_prefix('<')
                    .and_then(|rest| rest.strip_suffix('>'))
                    .unwrap_or(key);
                vk = parse_key(key);
            }
        }
    }
    // 只有修饰符（如 "Shift"）：绑定该功能键本身，取左键 vk
    if vk.is_none() && mods != 0 {
        let vk = if mods & MOD_WIN != 0 {
            0x5B
        } else if mods & MOD_CTRL != 0 {
            0xA2
        } else if mods & MOD_ALT != 0 {
            0xA4
        } else {
            0xA0
        };
        return Some(Combo { vk, mods: 0 });
    }
    Some(Combo { vk: vk?, mods })
}

pub fn parse_combo_text(text: &str) -> Option<Combo> {
    parse_combo(text)
}

pub fn parse_macro(text: &str) -> Option<MacroAction> {
    let text = text.trim();
    let upper = text.to_ascii_uppercase();
    let payload = if upper.starts_with("SEND_KEYS:") {
        text[10..].trim()
    } else {
        return None;
    };
    let combo = parse_combo(payload)?;
    Some(MacroAction::SendKeys {
        mods: combo.mods,
        vk: combo.vk,
    })
}

pub fn macro_to_text(action: &MacroAction) -> String {
    match action {
        MacroAction::SendKeys { mods, vk } => combo_to_text(Combo {
            vk: *vk,
            mods: *mods,
        }),
    }
}

pub fn parse_macro_target(text: &str) -> Option<MacroAction> {
    let text = text.trim();
    if let Some(action) = parse_macro(text) {
        return Some(action);
    }
    let combo = parse_combo(text)?;
    Some(MacroAction::SendKeys {
        mods: combo.mods,
        vk: combo.vk,
    })
}

pub fn parse_key_text(text: &str) -> Option<u32> {
    parse_key(text)
}

pub fn combo_to_text(combo: Combo) -> String {
    let prefix = mods_to_text(combo.mods);
    let key = key_display_name(combo.vk);
    if prefix.is_empty() {
        key
    } else {
        format!("{}+{}", prefix, key)
    }
}

/// 修饰键组合的显示名（如 "Ctrl+Alt"），顺序与历史格式一致
pub fn mods_to_text(mods: u8) -> String {
    let mut parts = Vec::new();
    if mods & MOD_CTRL != 0 {
        parts.push("Ctrl");
    }
    if mods & MOD_ALT != 0 {
        parts.push("Alt");
    }
    if mods & MOD_SHIFT != 0 {
        parts.push("Shift");
    }
    if mods & MOD_WIN != 0 {
        parts.push("Win");
    }
    parts.join("+")
}

/// 按键的友好显示名：空格/Enter/Shift 等，字母数字原样，其余回退 0x.. 形式
fn key_display_name(vk: u32) -> String {
    match vk {
        0x1B => "Esc".to_string(),
        0x20 => "Space".to_string(),
        0x0D => "Enter".to_string(),
        0x09 => "Tab".to_string(),
        0x08 => "Backspace".to_string(),
        0x14 => "CapsLock".to_string(),
        0xA0 => "左Shift".to_string(),
        0xA1 => "右Shift".to_string(),
        0xA2 => "左Ctrl".to_string(),
        0xA3 => "右Ctrl".to_string(),
        0xA4 => "左Alt".to_string(),
        0xA5 => "右Alt".to_string(),
        0x5B => "左Win".to_string(),
        0x5C => "右Win".to_string(),
        0x25 => "←".to_string(),
        0x26 => "↑".to_string(),
        0x27 => "→".to_string(),
        0x28 => "↓".to_string(),
        0xBA => ";".to_string(),
        0xBB => "=".to_string(),
        0xBC => ",".to_string(),
        0xBD => "-".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0xDB => "[".to_string(),
        0xDC => "\\".to_string(),
        0xDD => "]".to_string(),
        0xDE => "'".to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        _ => format!("0x{:x}", vk),
    }
}

fn default_binds() -> HashMap<Combo, Action> {
    let mut binds = HashMap::new();
    let mut add = |text: &str, action: Action| {
        if let Some(combo) = parse_combo(text) {
            binds.insert(combo, action);
        }
    };
    add("i", Action::MoveUp);
    add("k", Action::MoveDown);
    add("j", Action::MoveLeft);
    add("l", Action::MoveRight);
    add("apostrophe", Action::ScrollUp);
    add("slash", Action::ScrollDown);
    add("u", Action::LeftClick);
    add("o", Action::RightClick);
    add("space", Action::MiddleClick);
    add("n", Action::StickyLeft);
    add("q", Action::ToggleModeInternal);
    add("f", Action::RegionSelect);
    add("<alt>+a", Action::ToggleModeHotkey);
    add("esc", Action::ExitProgram);
    add("h", Action::CommandMode);
    binds
}

fn default_macros() -> HashMap<u32, MacroAction> {
    let mut macros = HashMap::new();
    for (key, value) in [
        ("c", "SEND_KEYS:<ctrl>+c"),
        ("v", "SEND_KEYS:<ctrl>+v"),
        ("x", "SEND_KEYS:<ctrl>+x"),
        ("s", "SEND_KEYS:<ctrl>+s"),
        ("a", "SEND_KEYS:<ctrl>+a"),
        ("z", "SEND_KEYS:<ctrl>+z"),
        ("t", "SEND_KEYS:<f11>"),
        ("w", "SEND_KEYS:<alt>+<f4>"),
    ] {
        if let (Some(vk), Some(action)) = (parse_key(key), parse_macro(value)) {
            macros.insert(vk, action);
        }
    }
    macros
}

fn default_macro_notes() -> HashMap<u32, String> {
    let mut notes = HashMap::new();
    for (key, note) in [
        ("c", "复制 (Ctrl+C)"),
        ("v", "粘贴 (Ctrl+V)"),
        ("x", "剪切 (Ctrl+X)"),
        ("s", "保存 (Ctrl+S)"),
        ("a", "全选 (Ctrl+A)"),
        ("z", "撤销 (Ctrl+Z)"),
        ("t", "切换全屏"),
        ("w", "关闭窗口 (Alt+F4)"),
    ] {
        if let Some(vk) = parse_key(key) {
            notes.insert(vk, note.to_string());
        }
    }
    notes
}

fn parse_key(key: &str) -> Option<u32> {
    let k = key.trim().to_ascii_lowercase();
    let vk = match k.as_str() {
        "," | "，" => 0xBC,
        "." | "。" => 0xBE,
        "/" | "／" => 0xBF,
        ";" | "；" => 0xBA,
        "'" | "\"" | "‘" | "’" | "“" | "”" => 0xDE,
        "\\" | "、" | "＼" => 0xDC,
        "-" | "－" => 0xBD,
        "=" | "＝" => 0xBB,
        "`" | "｀" => 0xC0,
        "[" | "［" | "【" => 0xDB,
        "]" | "］" | "】" => 0xDD,
        "esc" | "escape" => 0x1B,
        "space" | "spacebar" | "空格" | "空格键" => 0x20,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "backspace" => 0x08,
        "capslock" | "caps_lock" => 0x14,
        "←" => 0x25,
        "↑" => 0x26,
        "→" => 0x27,
        "↓" => 0x28,
        "shift" | "left_shift" | "左shift" | "左shift键" => 0xA0,
        "right_shift" | "右shift" | "右shift键" => 0xA1,
        "ctrl" | "control" | "left_ctrl" | "左ctrl" => 0xA2,
        "right_ctrl" | "右ctrl" => 0xA3,
        "alt" | "left_alt" | "左alt" => 0xA4,
        "right_alt" | "右alt" => 0xA5,
        "left_win" | "左win" => 0x5B,
        "right_win" | "右win" => 0x5C,
        "semicolon" => 0xBA,
        "equal" => 0xBB,
        "comma" => 0xBC,
        "minus" => 0xBD,
        "period" => 0xBE,
        "slash" => 0xBF,
        "grave" | "backtick" => 0xC0,
        "bracketleft" | "left_bracket" => 0xDB,
        "backslash" => 0xDC,
        "bracketright" | "right_bracket" => 0xDD,
        "apostrophe" | "quote" => 0xDE,
        _ => {
            let bytes = k.as_bytes();
            if bytes.len() == 1 && bytes[0].is_ascii_lowercase() {
                (bytes[0] - b'a' + b'A') as u32
            } else if bytes.len() == 1 && bytes[0].is_ascii_digit() {
                bytes[0] as u32
            } else if let Some(hex) = k.strip_prefix("0x") {
                u32::from_str_radix(hex, 16).ok()?
            } else if let Some(num) = k.strip_prefix('f') {
                num.parse::<u32>().ok()?.checked_sub(1)?.checked_add(0x70)?
            } else {
                return None;
            }
        }
    };
    Some(vk)
}
