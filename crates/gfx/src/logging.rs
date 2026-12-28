//! Messages for the terminal, and for whoever listens (the engine keeps them: its `say.rs`).

use std::sync::OnceLock;

static LISTENER: OnceLock<fn(&str)> = OnceLock::new();

/// Hands every warning and error to `f` too, after it was printed (once per process; later calls change nothing).
pub fn listen(f: fn(&str)) {
    let _ = LISTENER.set(f);
}

pub fn write(level: &str, text: &str) {
    if level == "error" || level == "warn" {
        eprintln!("{text}"); // (Printed: this is what prints them.)
        if let Some(f) = LISTENER.get() {
            f(text);
        }
    } else {
        println!("{text}");
    }
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gfx_log_info {
    ($($t:tt)*) => { $crate::logging::write("info", &format!($($t)*)) };
}
#[doc(hidden)]
#[macro_export]
macro_rules! __gfx_log_warn {
    ($($t:tt)*) => { $crate::logging::write("warn", &format!($($t)*)) };
}
#[doc(hidden)]
#[macro_export]
macro_rules! __gfx_log_error {
    ($($t:tt)*) => { $crate::logging::write("error", &format!($($t)*)) };
}

pub use crate::__gfx_log_error as error;
pub use crate::__gfx_log_info as info;
pub use crate::__gfx_log_warn as warn;
