//! `RUSTPG_PERF=1`: what loading took, step by step, and where a frame's time goes, system by
//! system, as `[perf]` lines on stderr. One fact a line in `key=value` words, so scripts grep
//! them (`scripts/perf/measure.sh`, `Documentation/manual/17-testing.md`):
//!
//! - `[perf] load step=NAME ms=N …`: a step of starting the game (project read, sheets,
//!   materials, models, item models, buildings, fonts, sounds, scripts, the map, entering it),
//!   `[perf] load model id=ID ms=N` the ten slowest models, `[perf] load first_frame ms=N` and
//!   `[perf] load poses_settled ms=N` (since the program started);
//! - `[perf] mem at=WHEN rss_mb=N peak_mb=N swap_mb=N heap_mb=N` (Linux; `n/a` elsewhere), `[perf] held at=WHEN
//!   …` (what the loaded pictures and models hold, in memory and on the card), `[perf] held_more
//!   at=WHEN …` (the rest that can be sized: the map, the ground and water, the map screen's
//!   pictures, fonts, sounds, every texture on the card; each kind sized in its own system's file)
//!   and `[perf] atlas …`; WHEN is `game_made`, `map:NAME` and, once the models loaded beside the
//!   frame are all in, `loaded`;
//! - `[perf] systems frames=N name=MS/CALLS …`: once a second beside the frame line, the
//!   milliseconds a frame each timed system took (nested ones count in their parents too) and
//!   how often it ran in that second;
//! - `[perf] editor step=…` and `[perf] play step=…` in the editor.
//!
//! Off without the variable: a timer is then one read of a flag, nothing is printed.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};

const UNREAD: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(UNREAD);

/// Whether the report is wanted (`RUSTPG_PERF` set and not `0`).
pub fn on() -> bool {
    match STATE.load(Ordering::Relaxed) {
        UNREAD => {
            let v = asked();
            STATE.store(v as u8, Ordering::Relaxed);
            v
        }
        v => v == 1,
    }
}

fn asked() -> bool {
    std::env::var("RUSTPG_PERF").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Starts the clock the report's "since the start" counts from: the first thing a program does
/// (later calls change nothing).
pub fn start() {
    crate::sys::now_secs();
}

/// Milliseconds since [`start`].
pub fn since_start_ms() -> f64 {
    crate::sys::now_secs() * 1000.0
}

/// Prints `[perf] LINE` when the report is on.
pub fn say(line: &str) {
    if !on() {
        return;
    }
    eprintln!("[perf] {line}"); // (Printed: an answer of RUSTPG_PERF, no message.)
}

/// `[perf] SCOPE step=NAME ms=MS[ EXTRA]`.
pub fn step(scope: &str, name: &str, ms: f64, extra: &str) {
    if on() {
        say(&format!("{scope} step={name} ms={ms:.1}{}{extra}", if extra.is_empty() { "" } else { " " }));
    }
}

/// A stopwatch for steps one after the other: `lap` gives the milliseconds since the last lap.
pub struct Watch {
    began: f64,
    last: f64,
}

impl Watch {
    pub fn start() -> Watch {
        let t = crate::sys::now_secs();
        Watch { began: t, last: t }
    }

    /// Milliseconds since the last lap (or the start), and the next lap starts now.
    pub fn lap(&mut self) -> f64 {
        let t = crate::sys::now_secs();
        let ms = (t - self.last) * 1000.0;
        self.last = t;
        ms
    }

    /// [`Watch::lap`] said as a step: `[perf] SCOPE step=NAME ms=…`.
    pub fn step(&mut self, scope: &str, name: &str, extra: &str) {
        let ms = self.lap();
        step(scope, name, ms, extra);
    }

    /// Milliseconds since the start.
    pub fn total(&self) -> f64 {
        (crate::sys::now_secs() - self.began) * 1000.0
    }
}

thread_local! {
    static SAID: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// The timed systems since the last report: name, seconds, calls.
    static SYSTEMS: RefCell<Vec<(&'static str, f64, u32)>> = const { RefCell::new(Vec::new()) };
}

/// True the first time it is asked for `key` (in this thread), when the report is on: for
/// lines said once (the first frame, the first map tab).
pub fn first(key: &'static str) -> bool {
    on() && SAID.with(|s| {
        let mut s = s.borrow_mut();
        if s.contains(&key) {
            false
        } else {
            s.push(key);
            true
        }
    })
}

/// Bytes as megabytes (MiB), for the memory lines.
pub fn mb(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// `[perf] mem at=AT rss_mb=N peak_mb=N swap_mb=N heap_mb=N` (`n/a` where the system doesn't tell;
/// `swap_mb`: what of the game's memory the system swapped out, held all the same; `heap_mb`: what the
/// allocator has handed out, [`crate::sys::heap_mb`]).
pub fn memory(at: &str) {
    if !on() {
        return;
    }
    let heap = crate::sys::heap_mb().map_or("n/a".into(), |mb| format!("{mb:.0}"));
    match crate::sys::resident_mb() {
        Some((rss, peak, swap)) => say(&format!("mem at={at} rss_mb={rss:.0} peak_mb={peak:.0} swap_mb={swap:.0} heap_mb={heap}")),
        None => say(&format!("mem at={at} rss_mb=n/a peak_mb=n/a swap_mb=n/a heap_mb={heap}")),
    }
}

/// A system's time while it lives ([`span`]).
pub struct Span(Option<(&'static str, f64)>);

/// Times what runs until the returned value is dropped as system `name` (nothing when the report
/// is off).
pub fn span(name: &'static str) -> Span {
    Span(on().then(|| (name, crate::sys::now_secs())))
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some((name, t0)) = self.0 {
            add(name, crate::sys::now_secs() - t0);
        }
    }
}

/// Adds `secs` and one call to system `name`.
pub fn add(name: &'static str, secs: f64) {
    SYSTEMS.with(|s| {
        let mut s = s.borrow_mut();
        match s.iter_mut().find(|e| std::ptr::eq(e.0, name) || e.0 == name) {
            Some(e) => {
                e.1 += secs;
                e.2 += 1;
            }
            None => s.push((name, secs, 1)),
        }
    });
}

/// The systems timed since the last report: name and seconds (for one frame's share: the
/// difference of two of these, [`systems_since`]).
pub fn systems_now() -> Vec<(&'static str, f64)> {
    SYSTEMS.with(|s| s.borrow().iter().map(|e| (e.0, e.1)).collect())
}

/// `name=MS …` of the systems that took at least `least_ms` since `before` ([`systems_now`]),
/// the largest first: where a slow frame's time went.
pub fn systems_since(before: &[(&'static str, f64)], least_ms: f64) -> String {
    let mut v: Vec<(&'static str, f64)> = systems_now().into_iter().map(|(n, t)| (n, (t - before.iter().find(|b| b.0 == n).map_or(0.0, |b| b.1)) * 1000.0)).filter(|e| e.1 >= least_ms).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.iter().map(|(n, ms)| format!("{n}={ms:.1}")).collect::<Vec<_>>().join(" ")
}

/// The systems timed since the last call over `frames` frames: `frames=N name=MS/CALLS …`, the
/// milliseconds a frame, the largest first; then starts afresh. Empty when nothing was timed.
pub fn systems_report(frames: u32) -> String {
    let mut v = SYSTEMS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    if v.is_empty() {
        return String::new();
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let n = frames.max(1) as f64;
    let mut out = format!("frames={frames}");
    for (name, secs, calls) in v {
        out.push_str(&format!(" {name}={:.3}/{calls}", secs * 1000.0 / n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_add_up_and_start_afresh() {
        add("a", 0.002);
        add("a", 0.002);
        add("b", 0.010);
        assert_eq!(systems_report(2), "frames=2 b=5.000/1 a=2.000/2");
        assert_eq!(systems_report(2), "");
    }

    #[test]
    fn a_watch_laps() {
        let mut w = Watch::start();
        let a = w.lap();
        assert!(a >= 0.0 && w.total() >= a);
    }
}
