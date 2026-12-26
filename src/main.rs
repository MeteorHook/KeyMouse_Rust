#![windows_subsystem = "windows"]

use keymouse_rust::config::{Action, Combo, Config, MacroAction};
use keymouse_rust::logic::{self, ModeState, MouseSink};
use keymouse_rust::{autostart, config_gui, logger, single_instance::SingleInstance, supervisor, ui};
use keymouse_rust::win32::*;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

static CONFIG: OnceLock<Config> = OnceLock::new();
static STATE: Mutex<ModeState> = Mutex::new(ModeState::new());
static SWALLOW: Mutex<[bool; 256]> = Mutex::new([false; 256]);

fn cfg() -> &'static Config {
    CONFIG.get().expect("config not initialized")
}

fn clear_swallow() {
    if let Ok(mut swallow) = SWALLOW.lock() {
        *swallow = [false; 256];
    }
}

fn bound_combo(action: Action) -> Option<Combo> {
    cfg()
        .binds
        .iter()
        .find_map(|(combo, bound)| if *bound == action { Some(*combo) } else { None })
}

struct Win32Sink;

impl MouseSink for Win32Sink {
    fn move_by(&self, dx: i32, dy: i32) {
        send_mouse(logic::flags::MOUSE_MOVE, dx, dy, 0);
    }

    fn button(&self, flags: u32) {
        send_mouse(flags, 0, 0, 0);
    }

    fn wheel(&self, delta: i32) {
        send_mouse(logic::flags::WHEEL, 0, 0, delta as u32);
    }
}

extern "system" fn hook_proc(code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if code >= 0 && l_param != 0 {
        if config_gui::is_open() {
            return unsafe { CallNextHookEx(0, code, w_param, l_param) };
        }

        let kb = unsafe { &*(l_param as *const KBDLLHOOKSTRUCT) };

        // Ignore injected keystrokes (e.g. SendInput from send_keys macros).
        // Otherwise our own SWALLOW table / state machine would eat the macro's
        // injected keys and corrupt pressed state for the source key.
        if kb.flags & 0x10 != 0 {
            return unsafe { CallNextHookEx(0, code, w_param, l_param) };
        }

        let down = w_param == WM_KEYDOWN || w_param == WM_SYSKEYDOWN;
        let up = w_param == WM_KEYUP || w_param == WM_SYSKEYUP;

        if down || up {
            if let Ok(mut swallow) = SWALLOW.lock() {
                if let Some(flag) = swallow.get_mut(kb.vk_code as usize) {
                    if *flag {
                        if up {
                            *flag = false;
                        }
                        drop(swallow);
                        return 1;
                    }
                }
            }

            let alt = key_down(VK_MENU);
            let ctrl = key_down(VK_CONTROL);
            let shift = key_down(VK_SHIFT);
            let sink = Win32Sink;

            let mut state = match STATE.lock() {
                Ok(s) => s,
                Err(_) => return unsafe { CallNextHookEx(0, code, w_param, l_param) },
            };
            let active = state.active();
            let was_pressed = state.is_pressed(kb.vk_code);
            let mut handled = false;

            // Global toggle hotkey (default Alt+A) has priority in every mode,
            // including command mode and region-select mode, so it can always
            // be used to escape back to NORMAL.
            let toggle_combo = bound_combo(Action::ToggleModeHotkey);
            if let Some(combo) = toggle_combo {
                if logic::combo_matches(combo, kb.vk_code, alt, ctrl, shift) {
                    let transition = state.set_pressed(kb.vk_code, down);
                    if down && transition {
                        state.toggle(&sink);
                        if !state.active() {
                            ui::hide_region_overlay();
                        }
                        clear_swallow();
                        ui::update_tray_mode(state.active());
                        keymouse_rust::outln!(
                            "[KeyMouse] control mode {} (global hotkey)",
                            if state.active() { "ON" } else { "OFF" }
                        );
                        logger::info(if state.active() {
                            "control mode ON (global hotkey)"
                        } else {
                            "control mode OFF (global hotkey)"
                        });
                    }
                    drop(state);
                    return 1;
                }
            }

            // Internal cycle key (default Q): works across control / command /
            // region-select modes while control mode is active.
            let internal_combo = bound_combo(Action::ToggleModeInternal);
            if let Some(combo) = internal_combo {
                if active
                    && logic::combo_matches(combo, kb.vk_code, alt, ctrl, shift)
                {
                    let transition = state.set_pressed(kb.vk_code, down);
                    logic::dispatch_action(
                        &mut state,
                        cfg(),
                        &sink,
                        Action::ToggleModeInternal,
                        down,
                        transition,
                    );
                    drop(state);
                    return 1;
                }
            }

            if state.region_select() {
                let transition = state.set_pressed(kb.vk_code, down);
                let region_combo = bound_combo(Action::RegionSelect);
                let same_toggle = region_combo
                    .map(|c| logic::combo_matches(c, kb.vk_code, alt, ctrl, shift))
                    .unwrap_or(false);
                if down && transition {
                    if (0x31..=0x39).contains(&kb.vk_code) {
                        ui::select_cell(kb.vk_code - 0x30);
                        ui::hide_region_overlay();
                        state.exit_region_select();
                        state.clear_pressed();
                        ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                        if let Ok(mut swallow) = SWALLOW.lock() {
                            if let Some(flag) = swallow.get_mut(kb.vk_code as usize) {
                                *flag = true;
                            }
                        }
                    } else if kb.vk_code == 0x1B || same_toggle {
                        ui::hide_region_overlay();
                        state.exit_region_select();
                        state.clear_pressed();
                        ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                        keymouse_rust::outln!("[KeyMouse] region select cancelled");
                        logger::info("region select cancelled");
                        if let Ok(mut swallow) = SWALLOW.lock() {
                            if let Some(flag) = swallow.get_mut(kb.vk_code as usize) {
                                *flag = true;
                            }
                        }
                    }
                }
                drop(state);
                return 1;
            }

            if state.command_mode() {
                let transition = state.set_pressed(kb.vk_code, down);
                let command_combo = bound_combo(Action::CommandMode);
                let same_toggle = command_combo
                    .map(|c| logic::combo_matches(c, kb.vk_code, alt, ctrl, shift))
                    .unwrap_or(false);
                if down {
                    if transition {
                        if kb.vk_code == 0x1B || same_toggle {
                            state.exit_command_mode();
                            state.clear_pressed();
                            ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                            keymouse_rust::outln!("[KeyMouse] command mode cancelled");
                            logger::info("command mode cancelled");
                        } else if let Some(action) = cfg().macros.get(&kb.vk_code).cloned() {
                            let MacroAction::SendKeys { mods, vk } = action;
                            // 命令模式专用 toast：显示所执行命令的备注
                            if let Some(note) = cfg().macro_notes.get(&kb.vk_code).cloned() {
                                ui::show_command_note(&note);
                            }
                            send_keys(mods, vk);
                            state.exit_command_mode();
                            state.clear_pressed();
                            ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                            keymouse_rust::outln!("[KeyMouse] macro executed, returning to control mode");
                            logger::info(&format!(
                                "macro executed: key=0x{:02x} -> mods={} vk=0x{:02x}; returned to control mode",
                                kb.vk_code, mods, vk
                            ));
                        } else {
                            keymouse_rust::outln!("[KeyMouse] command mode: macro key not bound");
                            logger::warn(&format!(
                                "command mode: unbound macro key 0x{:02x}",
                                kb.vk_code
                            ));
                        }
                    }
                }
                drop(state);
                return 1;
            }

            let mut chosen: Option<(u32, Action)> = None;
            for (combo, action) in &cfg().binds {
                if !logic::combo_matches(*combo, kb.vk_code, alt, ctrl, shift) {
                    continue;
                }
                if !logic::should_handle_action(*action, active, was_pressed) {
                    continue;
                }
                let weight = combo.mods.count_ones();
                if chosen.as_ref().map_or(true, |(best, _)| weight > *best) {
                    chosen = Some((weight, *action));
                }
            }
            if let Some((_, action)) = chosen {
                let transition = state.set_pressed(kb.vk_code, down);
                logic::dispatch_action(&mut state, cfg(), &sink, action, down, transition);
                handled = true;
            }

            drop(state);
            if handled {
                return 1;
            }
        }
    }

    unsafe { CallNextHookEx(0, code, w_param, l_param) }
}

fn movement_worker() {
    let up = logic::bound_vk(cfg(), Action::MoveUp);
    let down = logic::bound_vk(cfg(), Action::MoveDown);
    let left = logic::bound_vk(cfg(), Action::MoveLeft);
    let right = logic::bound_vk(cfg(), Action::MoveRight);
    let scroll_up = logic::bound_vk(cfg(), Action::ScrollUp);
    let scroll_down = logic::bound_vk(cfg(), Action::ScrollDown);
    let mut scroll = logic::ScrollState::new();
    let mut last_trim = Instant::now();

    loop {
        thread::sleep(Duration::from_millis(cfg().delay_ms));

        let (active, modal, u, d, l, r, su, sd) = {
            let state = match STATE.lock() {
                Ok(s) => s,
                Err(_) => continue,
            };
            (
                state.active(),
                state.command_mode() || state.region_select(),
                state.is_pressed(up),
                state.is_pressed(down),
                state.is_pressed(left),
                state.is_pressed(right),
                state.is_pressed(scroll_up),
                state.is_pressed(scroll_down),
            )
        };
        if !active || modal {
            scroll.stop();
            if !config_gui::is_open() && last_trim.elapsed() >= Duration::from_secs(30) {
                keymouse_rust::win32::trim_working_set();
                last_trim = Instant::now();
            }
            continue;
        }

        if u || d || l || r {
            let multiplier = logic::speed_multiplier(
                caps_lock_on(),
                key_down(VK_SHIFT),
                cfg().caps_mul,
                cfg().shift_mul,
            );
            let (dx, dy) = logic::movement_step(cfg().speed, multiplier, u, d, l, r);
            if dx != 0 || dy != 0 {
                send_mouse(logic::flags::MOUSE_MOVE, dx, dy, 0);
            }
        }

        let direction = match (su, sd) {
            (true, false) => 1,
            (false, true) => -1,
            _ => 0,
        };
        if direction == 0 {
            scroll.stop();
        } else {
            if scroll.direction() != direction {
                scroll.start(direction, cfg().scroll_initial);
                logger::debug(if direction > 0 {
                    "smooth scroll started: up"
                } else {
                    "smooth scroll started: down"
                });
            }
            let wheel = scroll.step(
                cfg().delay_ms as f64 / 1000.0,
                cfg().scroll_initial,
                cfg().scroll_max,
                cfg().scroll_accel,
                cfg().scroll_pixels_per_notch,
            );
            if wheel != 0 {
                send_mouse(logic::flags::WHEEL, 0, 0, wheel as u32);
            }
        }
    }
}

fn main() {
    let config = Config::load();
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--check") {
        keymouse_rust::outln!("[KeyMouse Rust] config check");
        keymouse_rust::outln!("[KeyMouse Rust] config: {}", config.path.display());
        keymouse_rust::outln!("[KeyMouse Rust] bindings loaded: {}", config.binds.len());
        keymouse_rust::outln!("[KeyMouse Rust] autostart setting: {}", config.autostart);
        keymouse_rust::outln!("[KeyMouse Rust] config check OK; no hook installed");
        return;
    }

    if args.iter().any(|arg| arg == "--config") {
        logger::init(&config);
        logger::info("config GUI process starting");
        config_gui::open(config.path.clone());
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&mut msg);
                DispatchMessageW(&msg);
            }
        }
        return;
    }

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            keymouse_rust::errln!("[KeyMouse Rust] cannot resolve current exe: {}", e);
            return;
        }
    };

    if args.iter().any(|arg| arg == "--autostart-status") {
        let enabled = autostart::is_enabled_for(autostart::VALUE_NAME, &exe);
        keymouse_rust::outln!(
            "[KeyMouse Rust] autostart config={}, HKCU Run={}",
            config.autostart, enabled
        );
        if let Some(value) = autostart::query(autostart::VALUE_NAME) {
            keymouse_rust::outln!("[KeyMouse Rust] HKCU Run value: {}", value);
        }
        return;
    }

    if args.iter().any(|arg| arg == "--enable-autostart") {
        if let Err(e) = Config::set_autostart_in_file(&config.path, true) {
            keymouse_rust::errln!("[KeyMouse Rust] update config failed: {}", e);
            return;
        }
        if let Err(e) = autostart::enable(autostart::VALUE_NAME, &exe) {
            keymouse_rust::errln!("[KeyMouse Rust] enable HKCU Run failed: {}", e);
            return;
        }
        keymouse_rust::outln!("[KeyMouse Rust] autostart enabled via HKCU Run");
        return;
    }

    if args.iter().any(|arg| arg == "--disable-autostart") {
        if let Err(e) = Config::set_autostart_in_file(&config.path, false) {
            keymouse_rust::errln!("[KeyMouse Rust] update config failed: {}", e);
            return;
        }
        if let Err(e) = autostart::disable(autostart::VALUE_NAME) {
            keymouse_rust::errln!("[KeyMouse Rust] disable HKCU Run failed: {}", e);
            return;
        }
        keymouse_rust::outln!("[KeyMouse Rust] autostart disabled");
        return;
    }

    CONFIG.set(config).expect("config already initialized");
    logger::init(cfg());
    let is_worker = args.iter().any(|arg| arg == "--worker");

    if cfg().run_as_admin
        && !is_worker
        && !args.iter().any(|arg| arg == "--restarted-as-admin")
        && !is_admin()
    {
        if relaunch_as_admin(&exe) {
            keymouse_rust::outln!("[KeyMouse Rust] restarting with administrator privileges");
        } else {
            keymouse_rust::errln!("[KeyMouse Rust] failed to request administrator privileges");
        }
        return;
    }

    let _instance = if is_worker {
        None
    } else {
        match SingleInstance::acquire(r"Local\KeyMouseRust_SingleInstance_v0_2_0") {
            Ok(Some(instance)) => Some(instance),
            Ok(None) => {
                keymouse_rust::errln!("[KeyMouse Rust] another instance is already running");
                return;
            }
            Err(e) => {
                keymouse_rust::errln!("[KeyMouse Rust] single-instance lock failed: {}", e);
                return;
            }
        }
    };

    if !is_worker {
        if let Err(e) = autostart::sync(autostart::VALUE_NAME, cfg().autostart, &exe) {
            keymouse_rust::errln!("[KeyMouse Rust] autostart sync failed: {}", e);
        }
        let code = supervisor::run_supervisor(&exe, cfg());
        std::process::exit(code);
    }

    logger::info("worker starting");
    // worker 进程内打开的设置界面：关闭/重启语义与独立 --config 进程不同
    config_gui::WORKER_PROCESS.store(true, std::sync::atomic::Ordering::SeqCst);
    keymouse_rust::outln!("[KeyMouse Rust] worker + tray + region select + config GUI + macros + smooth scroll");
    keymouse_rust::outln!("[KeyMouse Rust] config: {}", cfg().path.display());
    keymouse_rust::outln!("[KeyMouse Rust] bindings loaded: {}", cfg().binds.len());
    keymouse_rust::outln!(
        "[KeyMouse Rust] autostart: {}",
        if cfg().autostart {
            "HKCU Run"
        } else {
            "off"
        }
    );
    keymouse_rust::outln!("[KeyMouse Rust] Alt+A toggle, F region select, tray menu enabled");
    logger::info(&format!(
        "config loaded: {} ({} bindings, {} macros, autostart={})",
        cfg().path.display(),
        cfg().binds.len(),
        cfg().macros.len(),
        cfg().autostart
    ));

    let _ = ui::TOGGLE_MODE.set(|| {
        let sink = Win32Sink;
        if let Ok(mut state) = STATE.lock() {
            state.toggle(&sink);
            if !state.active() {
                ui::hide_region_overlay();
            }
            keymouse_rust::outln!(
                "[KeyMouse] control mode {}",
                if state.active() { "ON" } else { "OFF" }
            );
            logger::info(if state.active() {
                "control mode ON (tray)"
            } else {
                "control mode OFF (tray)"
            });
            ui::update_tray_mode(state.active());
        }
    });
    let _ = ui::DISABLE_MODE.set(|| {
        let sink = Win32Sink;
        if let Ok(mut state) = STATE.lock() {
            state.disable(&sink);
        }
        ui::hide_region_overlay();
        ui::update_tray_mode(false);
    });
    let _ = ui::EXIT_APP.set(|| {
        if let Some(handler) = ui::DISABLE_MODE.get() {
            handler();
        }
        ui::request_exit();
    });
    let _ = ui::OPEN_CONFIG.set(|| {
        if let Some(handler) = ui::DISABLE_MODE.get() {
            handler();
        }
        logger::info("opening config GUI");
        config_gui::open(cfg().path.clone());
    });
    ui::set_config_path(cfg().path.clone());

    unsafe {
        let h_mod = GetModuleHandleW(ptr::null());
        if h_mod == 0 {
            logger::error("GetModuleHandleW failed");
            keymouse_rust::errln!("[KeyMouse Rust] GetModuleHandleW failed");
            std::process::exit(1);
        }

        if let Err(e) = ui::init(h_mod) {
            logger::error(&format!("UI init failed: {}", e));
            keymouse_rust::errln!("[KeyMouse Rust] UI init failed: {}", e);
            std::process::exit(1);
        }

        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), h_mod, 0);
        if hook == 0 {
            logger::error("SetWindowsHookExW failed; administrator privileges required");
            keymouse_rust::errln!("[KeyMouse Rust] SetWindowsHookExW failed; run as administrator");
            std::process::exit(1);
        }

        thread::spawn(movement_worker);
        keymouse_rust::outln!("[KeyMouse Rust] low-level keyboard hook installed");
        logger::info("tray icon initialized and low-level keyboard hook installed");
        if cfg().startup_notification {
            ui::show_startup_notification();
            logger::info("startup notification shown");
        }
        keymouse_rust::win32::trim_working_set();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&mut msg);
            DispatchMessageW(&msg);
        }

        UnhookWindowsHookEx(hook);
        logger::info("application exiting");
    }
}
