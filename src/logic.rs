use crate::config::{Action, Combo, Config, MOD_ALT, MOD_CTRL, MOD_SHIFT};
use crate::logger;

pub mod flags {
    pub const MOUSE_MOVE: u32 = 0x0001;
    pub const LEFT_DOWN: u32 = 0x0002;
    pub const LEFT_UP: u32 = 0x0004;
    pub const RIGHT_DOWN: u32 = 0x0008;
    pub const RIGHT_UP: u32 = 0x0010;
    pub const MIDDLE_DOWN: u32 = 0x0020;
    pub const MIDDLE_UP: u32 = 0x0040;
    pub const WHEEL: u32 = 0x0800;
    pub const WHEEL_DELTA: i32 = 120;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

pub fn grid_cell_center(rect: Rect, digit: u32) -> (i32, i32) {
    let index = digit.clamp(1, 9) - 1;
    let col = (index % 3) as i32;
    let row = (index / 3) as i32;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let x = rect.left + col * width / 3 + width / 6;
    let y = rect.top + row * height / 3 + height / 6;
    (x, y)
}

pub struct ScrollState {
    velocity: f64,
    direction: i32,
    accumulator: f64,
}

impl ScrollState {
    pub const fn new() -> Self {
        Self {
            velocity: 0.0,
            direction: 0,
            accumulator: 0.0,
        }
    }

    pub fn direction(&self) -> i32 {
        self.direction
    }

    pub fn velocity(&self) -> f64 {
        self.velocity
    }

    pub fn start(&mut self, direction: i32, initial_velocity: f64) {
        let dir = direction.signum();
        if self.direction != dir {
            self.accumulator = 0.0;
        }
        self.direction = dir;
        self.velocity = initial_velocity.max(0.0);
    }

    pub fn stop(&mut self) {
        self.direction = 0;
        self.velocity = 0.0;
        self.accumulator = 0.0;
    }

    pub fn step(
        &mut self,
        dt: f64,
        initial_velocity: f64,
        max_velocity: f64,
        acceleration: f64,
        pixels_per_notch: f64,
    ) -> i32 {
        if self.direction == 0 || dt <= 0.0 {
            return 0;
        }
        let ceiling = max_velocity.max(initial_velocity).max(0.0);
        self.velocity = (self.velocity + acceleration.max(0.0) * dt).min(ceiling);
        self.accumulator += self.velocity * dt * self.direction as f64;

        let unit = pixels_per_notch.max(1.0);
        if self.accumulator.abs() < unit {
            return 0;
        }
        let notches = (self.accumulator / unit).trunc() as i32;
        self.accumulator -= notches as f64 * unit;
        notches * flags::WHEEL_DELTA
    }
}

pub trait MouseSink {
    fn move_by(&self, dx: i32, dy: i32);
    fn button(&self, flags: u32);
    fn wheel(&self, delta: i32);
}

pub struct ModeState {
    active: bool,
    sticky_left: bool,
    region_select: bool,
    command_mode: bool,
    pressed: [bool; 256],
}

impl ModeState {
    pub const fn new() -> Self {
        Self {
            active: false,
            sticky_left: false,
            region_select: false,
            command_mode: false,
            pressed: [false; 256],
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn sticky_left(&self) -> bool {
        self.sticky_left
    }

    pub fn region_select(&self) -> bool {
        self.region_select
    }

    pub fn enter_region_select(&mut self) {
        self.command_mode = false;
        self.region_select = true;
        self.clear_pressed();
    }

    pub fn exit_region_select(&mut self) {
        self.region_select = false;
    }

    pub fn command_mode(&self) -> bool {
        self.command_mode
    }

    pub fn enter_command_mode(&mut self) {
        self.region_select = false;
        self.command_mode = true;
        self.clear_pressed();
    }

    pub fn exit_command_mode(&mut self) {
        self.command_mode = false;
    }

    pub fn is_pressed(&self, vk: u32) -> bool {
        self.pressed.get(vk as usize).copied().unwrap_or(false)
    }

    pub fn set_pressed(&mut self, vk: u32, down: bool) -> bool {
        let Some(slot) = self.pressed.get_mut(vk as usize) else {
            return false;
        };
        let was = *slot;
        *slot = down;
        was != down
    }

    pub fn clear_pressed(&mut self) {
        for value in self.pressed.iter_mut() {
            *value = false;
        }
    }

    pub fn enable(&mut self) {
        self.clear_pressed();
        self.region_select = false;
        self.command_mode = false;
        self.active = true;
    }

    pub fn disable<S: MouseSink>(&mut self, sink: &S) {
        self.active = false;
        self.region_select = false;
        self.command_mode = false;
        if self.sticky_left {
            sink.button(flags::LEFT_UP);
            self.sticky_left = false;
        }
        self.clear_pressed();
    }

    pub fn toggle<S: MouseSink>(&mut self, sink: &S) {
        if self.active {
            self.disable(sink);
        } else {
            self.enable();
        }
    }
}

pub fn combo_matches(combo: Combo, vk: u32, alt: bool, ctrl: bool, shift: bool) -> bool {
    if combo.vk != vk {
        return false;
    }
    if combo.mods == 0 {
        return !alt && !ctrl;
    }
    if combo.mods & MOD_ALT != 0 && !alt {
        return false;
    }
    if combo.mods & MOD_CTRL != 0 && !ctrl {
        return false;
    }
    if combo.mods & MOD_SHIFT != 0 && !shift {
        return false;
    }
    true
}

pub fn should_handle_action(action: Action, active: bool, was_pressed: bool) -> bool {
    match action {
        Action::ToggleModeHotkey => true,
        Action::ToggleModeInternal => active,
        Action::ExitProgram => active || was_pressed,
        Action::CommandMode | Action::RegionSelect => active || was_pressed,
        _ => active || was_pressed,
    }
}

pub fn speed_multiplier(caps: bool, shift: bool, caps_mul: f64, shift_mul: f64) -> f64 {
    if caps {
        caps_mul
    } else if shift {
        shift_mul
    } else {
        1.0
    }
}

pub fn movement_step(
    speed: f64,
    multiplier: f64,
    up: bool,
    down: bool,
    left: bool,
    right: bool,
) -> (i32, i32) {
    let step = (speed * multiplier).round() as i32;
    let dx = (right as i32 - left as i32) * step;
    let dy = (down as i32 - up as i32) * step;
    (dx, dy)
}

pub fn default_vk(action: Action) -> u32 {
    match action {
        Action::MoveUp => 0x49,      // I
        Action::MoveDown => 0x4B,    // K
        Action::MoveLeft => 0x4A,    // J
        Action::MoveRight => 0x4C,   // L
        Action::ScrollUp => 0xDE,    // apostrophe
        Action::ScrollDown => 0xBF,  // slash
        Action::LeftClick => 0x55,   // U
        Action::RightClick => 0x4F,  // O
        Action::MiddleClick => 0x20, // space
        _ => 0,
    }
}

pub fn bound_vk(config: &Config, action: Action) -> u32 {
    config
        .vk_for(action)
        .unwrap_or_else(|| default_vk(action))
}

pub fn dispatch_action<S: MouseSink>(
    state: &mut ModeState,
    _config: &Config,
    sink: &S,
    action: Action,
    down: bool,
    transition: bool,
) {
    match action {
        Action::MoveUp
        | Action::MoveDown
        | Action::MoveLeft
        | Action::MoveRight
        | Action::ScrollUp
        | Action::ScrollDown => {}
        Action::LeftClick => {
            if transition {
                sink.button(if down {
                    flags::LEFT_DOWN
                } else {
                    flags::LEFT_UP
                });
            }
        }
        Action::RightClick => {
            if transition {
                sink.button(if down {
                    flags::RIGHT_DOWN
                } else {
                    flags::RIGHT_UP
                });
            }
        }
        Action::MiddleClick => {
            if transition {
                sink.button(if down {
                    flags::MIDDLE_DOWN
                } else {
                    flags::MIDDLE_UP
                });
            }
        }
        Action::StickyLeft => {
            if down && transition {
                if state.sticky_left {
                    sink.button(flags::LEFT_UP);
                    state.sticky_left = false;
                } else {
                    sink.button(flags::LEFT_DOWN);
                    state.sticky_left = true;
                }
            }
        }
        Action::ToggleModeHotkey => {
            if down && transition {
                state.toggle(sink);
                if !state.active() {
                    crate::ui::hide_region_overlay();
                }
                crate::outln!(
                    "[KeyMouse] control mode {}",
                    if state.active() { "ON" } else { "OFF" }
                );
                logger::info(if state.active() {
                    "control mode ON"
                } else {
                    "control mode OFF"
                });
                crate::ui::update_tray_mode(state.active());
            }
        }
        Action::ToggleModeInternal => {
            if down && transition {
                if state.region_select() {
                    state.exit_region_select();
                    crate::ui::hide_region_overlay();
                    state.clear_pressed();
                    crate::ui::update_tray_state(
                        state.active(),
                        state.command_mode(),
                        state.region_select(),
                    );
                    crate::outln!("[KeyMouse] internal cycle: control mode");
                    logger::info("internal cycle: control mode");
                } else if state.command_mode() {
                    state.exit_command_mode();
                    state.enter_region_select();
                    crate::ui::show_region_overlay();
                    crate::ui::update_tray_state(
                        state.active(),
                        state.command_mode(),
                        state.region_select(),
                    );
                    crate::outln!("[KeyMouse] internal cycle: region select mode");
                    logger::info("internal cycle: region select mode");
                } else {
                    state.enter_command_mode();
                    crate::ui::hide_region_overlay();
                    crate::ui::update_tray_state(
                        state.active(),
                        state.command_mode(),
                        state.region_select(),
                    );
                    crate::outln!("[KeyMouse] internal cycle: command mode");
                    logger::info("internal cycle: command mode");
                }
            }
        }
        Action::ExitProgram => {
            if down && transition {
                state.disable(sink);
                crate::outln!("[KeyMouse] control mode OFF");
                crate::ui::update_tray_mode(false);
            }
        }
        Action::CommandMode => {
            if down && transition {
                state.enter_command_mode();
                crate::ui::hide_region_overlay();
                crate::ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                crate::outln!("[KeyMouse] command mode: press a macro key, Esc to cancel");
                logger::info("entered command mode");
            }
        }
        Action::RegionSelect => {
            if down && transition {
                state.enter_region_select();
                crate::ui::show_region_overlay();
                crate::ui::update_tray_state(state.active(), state.command_mode(), state.region_select());
                crate::outln!("[KeyMouse] region select: press 1-9, Esc to cancel");
                logger::info("entered region select mode");
            }
        }
    }
}
