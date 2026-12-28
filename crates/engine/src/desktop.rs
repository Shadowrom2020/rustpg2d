//! Start-up of the desktop programs (game runner and editor) on Windows: they are GUI programs
//! (`windows_subsystem = "windows"`: no console window of their own), so
//! - started from a terminal, their output (logs, `--help`, automated runs' `status`) goes there;
//!   output that is already redirected (the editor reading `--engine-build`) stays where it is;
//! - a panic, or an error the program can't start with ([`fatal`]), shows a message box instead of
//!   vanishing silently: a graphics text when no graphics driver to draw with was found
//!   ([`graphics_failure`]: Windows without a graphics driver, e.g. a virtual machine without 3D
//!   acceleration, or one whose driver has no Vulkan, has no device to draw with: the game and
//!   the editor draw with Vulkan there, and a software renderer isn't used for players), else the
//!   error.
//!
//! Elsewhere [`startup`] only tells the allocator to give back what is let go
//! ([`crate::sys::keep_memory_together`]: Linux).

use std::sync::atomic::{AtomicBool, Ordering};

/// Set while [`catch_panic`] runs: the Windows panic hook then only logs (no message box, no exit).
static CATCHING: AtomicBool = AtomicBool::new(false);

/// Runs `f` and turns a panic into its message (the editor's agent server answers a tool's
/// panic with an error and keeps running). The default hook still prints the panic.
pub fn catch_panic<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    CATCHING.store(true, Ordering::Relaxed);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    CATCHING.store(false, Ordering::Relaxed);
    r.map_err(|p| p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into()))
}

/// Call first thing in `window_conf`; `app` names the program in the message box.
pub fn startup(app: &'static str) {
    crate::sys::keep_memory_together();
    #[cfg(windows)]
    windows::startup(app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Reports an error the program can't start with (a project that doesn't load, no graphics
/// driver) and exits: on the terminal, and on Windows in a message box too (the GUI program has no
/// console a player sees).
pub fn fatal(app: &str, msg: &str) -> ! {
    if app.to_lowercase().ends_with("editor") {
        crate::say!(Editor, "error: {msg}");
    } else {
        crate::say!(Game, "error: {msg}");
    }
    #[cfg(windows)]
    windows::message_box(&if graphics_failure(msg) { windows::graphics_text(app, msg) } else { format!("{app} can't start:\n\n{msg}") });
    std::process::exit(1)
}

/// Whether an error says there is nothing to draw with: `gfx`'s adapter errors ("no graphics
/// driver to draw with was found", "only a software renderer was found …; a graphics driver is
/// needed"), and wgpu's / eframe's when the editor asks for its device ("No suitable graphics
/// adapter found", "Adapter selection failed", and "Failed to create surface for any enabled
/// backend": the editor's window on a machine without a Vulkan driver, whose instance has no backend).
pub fn graphics_failure(msg: &str) -> bool {
    ["graphics driver", "software renderer", "No suitable graphics adapter", "Adapter selection failed", "Failed to create surface"].iter().any(|s| msg.contains(s))
}


#[cfg(windows)]
mod windows {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(window: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const MB_ICONERROR: u32 = 0x10;

    pub fn startup(app: &'static str) {
        // SAFETY: plain Win32 calls without pointers.
        unsafe {
            let out = GetStdHandle(STD_OUTPUT_HANDLE);
            if out == 0 || out == -1 {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            if super::CATCHING.load(super::Ordering::Relaxed) {
                return; // caught by catch_panic: the program goes on
            }
            let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            let text = if super::graphics_failure(&msg) { graphics_text(app, &msg) } else { format!("{app} stopped because of an error:\n\n{msg}") };
            message_box(&text);
            std::process::exit(1);
        }));
    }

    /// The message box's text for [`super::graphics_failure`].
    pub fn graphics_text(app: &str, msg: &str) -> String {
        format!("{app} needs a graphics driver with Vulkan, and this PC (or virtual machine) has none it can use (a software renderer is too slow to play on). Installing the graphics card's current driver from its maker (NVIDIA, AMD or Intel; they all bring Vulkan), or turning on 3D acceleration in the virtual machine, helps.\n\n({msg})")
    }

    /// An error box titled R(ust)PG.
    pub fn message_box(text: &str) {
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        // SAFETY: null-terminated UTF-16 strings that outlive the call.
        unsafe {
            MessageBoxW(0, wide(text).as_ptr(), wide("R(ust)PG").as_ptr(), MB_ICONERROR);
        }
    }
}

#[cfg(test)]
mod tests {
    /// What `gfx` and eframe say when there is nothing to draw with is told apart from other errors.
    #[test]
    fn graphics_failures_are_recognised() {
        assert!(super::graphics_failure(&gfx::Error::Gpu("no graphics driver to draw with was found (a graphics driver with Vulkan is needed). Details: x".into()).to_string()));
        assert!(super::graphics_failure(&gfx::Error::Gpu("only a software renderer was found (llvmpipe); a graphics driver is needed".into()).to_string()));
        assert!(super::graphics_failure("wgpu error: No suitable graphics adapter found; vulkan: found no adapters"));
        assert!(super::graphics_failure("WGPU error: Failed to create surface for any enabled backend: {}"));
        assert!(!super::graphics_failure(crate::project::MADE_BEFORE_045));
    }
}
