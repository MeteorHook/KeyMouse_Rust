pub mod autostart;
pub mod config;
pub mod config_gui;
pub mod logger;
pub mod logic;
pub mod single_instance;
pub mod supervisor;
pub mod ui;
pub mod win32;

#[macro_export]
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

#[macro_export]
macro_rules! errln {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}
