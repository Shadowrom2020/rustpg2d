//! What the tests of this binary share: each test in a process of its own, at most a few at once;
//! a graphics device; scratch folders that go away; a copy of the example project; the game's
//! frames and its status fields.
//!
//! Each test runs in a process of its own ([`start`] starts this binary again for the one test),
//! as when every test was a binary of its own: the environment (`RUSTPG_MUTE`, the settings
//! folder), gfx's context with its graphics device (it lives as long as its thread, and its
//! memory with it), the injected input, the dice and the engine's other per-thread state are the
//! test's own. The binary is linked once and its tests run side by side.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use rustpg_engine::gfx;
use rustpg_engine::runtime::Game;

/// The variable that tells the binary started for one test which test it is.
const OWN_PROCESS: &str = "RUSTPG_PLAY_TEST";

/// The games running at once at most (each holds the example's models and pictures, and on a
/// software renderer each draws on every core): `RUSTPG_PLAY_TESTS=N` changes it.
fn turns() -> usize {
    std::env::var("RUSTPG_PLAY_TESTS").ok().and_then(|v| v.parse().ok()).unwrap_or(4).max(1)
}

static RUNNING: Mutex<usize> = Mutex::new(0);
static FREED: Condvar = Condvar::new();

/// A test's turn: while it is held, the test is one of the [`turns`] running.
struct Turn(());

impl Turn {
    fn take() -> Turn {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        while *running >= turns() {
            running = FREED.wait(running).unwrap_or_else(|e| e.into_inner());
        }
        *running += 1;
        Turn(())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        FREED.notify_one();
    }
}

/// The start of every test here; `name` is the test's path in this binary
/// (`doors::a_door_drawn_under_the_pointer_is_the_door`). Whether the test goes on in this
/// process:
/// - run by the test harness, the test waits for its turn, runs this binary again for itself
///   alone (muted, its settings in a scratch folder), passes its output on and fails when that
///   process failed: `false`, the test returns;
/// - in that process: a graphics device of `width` x `height`, the clock in fixed steps of `step`
///   seconds, `true`. Without a graphics adapter `false`: the test is skipped, unless
///   `RUSTPG_GPU_TESTS=1` asks for it (CI does, with Vulkan's software renderer:
///   `RUSTPG_ALLOW_SOFTWARE=1`), which fails it.
///
/// The test's game loads only what it asks for (`RUSTPG_LOAD=asked`, `render::loading::only_asked`):
/// a test about loading itself, or about what is ready before it is drawn, calls [`start_whole`].
pub fn start(name: &str, width: u32, height: u32, step: f32) -> bool {
    start_with(name, (width, height), step, "asked")
}

/// [`start`], the game loading as it does for a player: every texture at the start, the models of
/// the other maps beside the frame; every frame is drawn whole ([`see_every_frame`]).
pub fn start_whole(name: &str, width: u32, height: u32, step: f32) -> bool {
    start_with(name, (width, height), step, "whole")
}

fn start_with(name: &str, (width, height): (u32, u32), step: f32, load: &str) -> bool {
    if std::env::var(OWN_PROCESS).ok().as_deref() != Some(name) {
        // (The harness runs a test on a thread named as the test: a name copied from another test
        // would run that one instead.)
        if let Some(thread) = std::thread::current().name().filter(|t| t.contains("::")) {
            assert_eq!(thread, name, "start() is given another test's name");
        }
        let _turn = Turn::take();
        // (In this binary's own home, `paths::under_test`, swept once it ends: under cargo's
        // `target/tmp` an empty `play-settings` was left behind by every run.)
        let settings = rustpg_engine::paths::under_test().expect("a test binary has a home of its own").join("play-settings").join(name);
        let _ = std::fs::remove_dir_all(&settings);
        let began = std::time::Instant::now();
        let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            // (An ignored test asked for with `-- --ignored` is ignored in its own process otherwise.)
            .args([name, "--exact", "--include-ignored", "--nocapture", "--test-threads", "1"])
            .env(OWN_PROCESS, name)
            .env("RUSTPG_MUTE", "1")
            // (A save written here with a field nothing reads is a mistake of the test's: refused.)
            .env("RUSTPG_STRICT_SAVES", "1")
            .env("RUSTPG_LOAD", load)
            .env("RUSTPG_SETTINGS_DIR", &settings)
            .output()
            .expect("the test's own process starts");
        let _ = std::fs::remove_dir_all(&settings);
        let said = String::from_utf8_lossy(&out.stdout);
        // (Kept by the harness with the test's output: shown when it fails, or with --nocapture.)
        eprint!("{said}{}", String::from_utf8_lossy(&out.stderr));
        eprintln!("[play] {name}: {:.1} s in its own process", began.elapsed().as_secs_f32());
        assert!(out.status.success(), "{name} failed in its own process ({}): its output is above", out.status);
        assert!(said.contains("test result: ok. 1 passed"), "{name} is not the name of a test of this binary: it ran none");
        return false;
    }
    let required = std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(width, height) {
        assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return false;
    }
    gfx::time::set_fixed_step(Some(step));
    // (`RUSTPG_PLAY_SEEN=1`: every frame of every test, as before 2026-12-24; a test asked to keep its pictures
    // (`RUSTPG_…_SHOT=DIR`) needs them drawn.)
    if load == "whole" || std::env::var("RUSTPG_PLAY_SEEN").is_ok_and(|v| v == "1") || std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("RUSTPG_") && k.to_string_lossy().ends_with("_SHOT")) {
        see_every_frame();
    }
    true
}

/// A folder of a test's own under cargo's scratch folder for tests (`target/tmp`, on disk: the
/// example's copies are big), emptied when it is made and removed when it is dropped; a failed
/// test's is kept to look at (the next run empties it).
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("play-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    pub fn join(&self, path: impl AsRef<Path>) -> PathBuf {
        self.0.join(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// The example project in the repository.
pub fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project")
}

/// Copies the folder `from` to `to`, without save games.
pub fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            if e.file_name() != "saves" {
                copy(&src, &dst);
            }
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// A scratch copy of the example project (without save games) at `to`.
pub fn example_copy(to: &Path) {
    copy(&example(), to);
}

/// One field of the game's status line (`marked`, `map`, `tile`…).
pub fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

/// Of the frames that only let time pass, each how many is drawn whole: what the card is given is still looked at.
const SEEN_EVERY: usize = 30;

static ALL_SEEN: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicUsize = AtomicUsize::new(0);

/// From now on every frame is drawn whole: for a test that reads the screen's picture ([`picture`]). (What stands in
/// `status`, the outline, who the pointer finds and the cover come from the game's drawing, which runs in every frame.)
pub fn see_every_frame() {
    ALL_SEEN.store(true, Ordering::Relaxed);
}

/// The screen's picture (bottom row first), of a test that asked for every frame ([`see_every_frame`]).
pub fn picture() -> gfx::texture::Image {
    assert!(!gfx::unseen(), "the last frame's picture was not drawn: a test that reads the screen calls see_every_frame() first");
    gfx::texture::get_screen_data()
}

/// `n` frames of the game. The game updates and draws in each, but of most the card gets no work for the screen's picture
/// (`gfx::set_unseen`: work a software renderer does on the processor): each [`SEEN_EVERY`]th is drawn whole,
/// and all of them after [`see_every_frame`].
pub fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        let seen = ALL_SEEN.load(Ordering::Relaxed) || FRAMES.fetch_add(1, Ordering::Relaxed).is_multiple_of(SEEN_EVERY);
        gfx::set_unseen(!seen);
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

/// Frames until `done` says so, at most `n`: whether it did (what was waited for happened within
/// the frames a fixed wait would have given it).
pub fn until(game: &mut Game, n: usize, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..n {
        if done(game) {
            return true;
        }
        frames(game, 1);
    }
    done(game)
}
