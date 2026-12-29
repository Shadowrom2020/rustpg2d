//! Per-user folders on each platform (no crate: a few environment variables).
//!
//! | | Linux (XDG) | Windows | macOS |
//! |---|---|---|---|
//! | [`config_base`] | `$XDG_CONFIG_HOME`, else `~/.config` | `%APPDATA%` | `~/Library/Application Support` |
//! | [`data_base`] | `$XDG_DATA_HOME`, else `~/.local/share` | `%LOCALAPPDATA%` | `~/Library/Application Support` |
//! | [`saves_base`] | like `data_base` | `%APPDATA%` (save games roam with the profile) | `~/Library/Application Support` |
//! | [`cache_base`] | `$XDG_CACHE_HOME`, else `~/.cache` | `%LOCALAPPDATA%` | `~/Library/Caches` |
//! | [`home`] | `$HOME` | `%USERPROFILE%` | `$HOME` |
//!
//! Also where a released game finds itself: its project beside the executable ([`bundled_root`]) and its saves
//! ([`user_saves_dir`], by its name's [`slug`]).
//!
//! Callers ask [`own_folder`] for the program's folder inside one of these (`rustpg/…`, then a game's slug).

use std::path::PathBuf;

fn var(name: &str) -> Option<PathBuf> {
    // (A test binary's folders all lie under its own home: see `under_test`.)
    if under_test().is_some() {
        return None;
    }
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// A folder of this run's own when the program is a test binary of cargo ([`is_test_binary`]):
/// tests of any crate then never read or write the settings, library or saves of whoever runs
/// them, also when a test forgets to name scratch folders. `None` in every other program.
pub fn under_test() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        is_test_binary(&exe).then(|| {
            sweep_test_homes(&std::env::temp_dir(), std::process::id());
            std::env::temp_dir().join(format!("{TEST_HOME}{}", std::process::id()))
        })
    })
    .clone()
}

/// Where the test called `tag` keeps its files: `rustpg-under-test-PID/scratch/TAG` in the temp folder, inside this
/// test binary's own home ([`under_test`]). Nothing lies there yet unless the test made it before: the folder (or
/// file) itself is the test's to make. It is removed when the thread that asked for it ends, which for a test is its
/// end, passed or panicked; what a stopped run leaves goes with the home when the next test binary starts
/// ([`sweep_test_homes`]). Tests keep their copies here and nowhere else in the temp folder: one of the example is some
/// 500 MB, and nothing knows a folder of another name for a leftover. (What several tests share lies in the home itself.)
pub fn test_scratch(tag: &str) -> PathBuf {
    thread_local!(static MADE: TestScratch = const { TestScratch(std::cell::RefCell::new(Vec::new())) });
    let mut parts = std::path::Path::new(tag).components();
    assert!(matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(_)), None)), "a test's scratch folder is named by one word, not {tag:?}");
    let all = under_test().expect("only a test has a scratch folder").join("scratch");
    std::fs::create_dir_all(&all).expect("the temp folder can be written");
    let path = all.join(tag);
    MADE.with(|made| made.0.borrow_mut().push(path.clone()));
    path
}

/// What the tests on this thread asked [`test_scratch`] for: removed with the thread.
struct TestScratch(std::cell::RefCell<Vec<PathBuf>>);

impl Drop for TestScratch {
    fn drop(&mut self) {
        for path in self.0.get_mut() {
            // (Mostly gone already: a test that passes removes its own. One of the two fits what it is.)
            let _ = std::fs::remove_dir_all(&*path).or_else(|_| std::fs::remove_file(&*path));
        }
    }
}

/// How a test binary's home is named in the temp folder, before its process id (`crates/checkout`'s
/// tests, which know nothing of the engine, name theirs the same).
const TEST_HOME: &str = "rustpg-under-test-";

/// Removes from `temp` the homes of test binaries that run no longer (`rustpg-under-test-PID`):
/// nothing removes a home when its process ends, and one with a library in it is some 240 MB, so
/// a day of test runs filled a temp folder kept in memory. A home whose process still runs, and
/// the one of `own`, stay. Where a process can't be asked for by its id (no `/proc`), a home goes
/// when nothing in it was written for a day.
fn sweep_test_homes(temp: &std::path::Path, own: u32) {
    let Ok(entries) = std::fs::read_dir(temp) else { return };
    let proc = std::path::Path::new("/proc/self").exists();
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.strip_prefix(TEST_HOME)).and_then(|p| p.parse::<u32>().ok()) else { continue };
        let gone = if proc {
            !std::path::Path::new("/proc").join(pid.to_string()).exists()
        } else {
            let day = std::time::Duration::from_secs(24 * 60 * 60);
            e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > day)
        };
        if pid != own && gone {
            // (Two test binaries starting together may both try: whoever comes second finds nothing.)
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether `exe` lies where cargo puts a test binary: in a `deps` folder (`target/debug/deps/NAME-HASH`,
/// cargo up to 1.99), or in a unit's own folder (`target/debug/build/PACKAGE/HASH/out/NAME-HASH`, cargo
/// from 1.100 on). The game, the editor and the examples lie in neither.
fn is_test_binary(exe: &std::path::Path) -> bool {
    let above = |n: usize| exe.ancestors().nth(n).and_then(|d| d.file_name());
    above(1).is_some_and(|n| n == "deps") || (above(1).is_some_and(|n| n == "out") && above(4).is_some_and(|n| n == "build"))
}

/// The folder of this program inside `base` ([`config_base`], [`data_base`], [`cache_base`]): `base/rustpg`.
/// The first time it is asked for, and the folder is not there while the one of the name before the
/// rename (`base/rustpg2d`) is, that folder's contents are copied into the new one ([`adopt`]); the old
/// folder stays as it is. (The folders of the name before that, `rust2d`, are never looked at.)
pub fn own_folder(base: &std::path::Path) -> PathBuf {
    static DONE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let new = base.join(OWN_FOLDER);
    if let Ok(mut done) = DONE.lock() {
        if !done.iter().any(|d| d == base) {
            done.push(base.to_path_buf());
            adopt(base, OWN_FOLDER, OLD_FOLDER);
        }
    }
    new
}

/// The folder's name now, and the one of 0.39 and before.
const OWN_FOLDER: &str = "rustpg";
const OLD_FOLDER: &str = "rustpg2d";

/// Copies `base/old` into `base/new` when `new` does not exist and `old` does (a copy: the old folder
/// is left alone, whoever still runs the old program finds everything as it was). Says so once
/// (`[paths] …`); a copy that fails is said, leaves an empty `new` and the program goes on with it.
/// The copy is made beside it and renamed at the end, so no run sees a half-made folder.
fn adopt(base: &std::path::Path, new: &str, old: &str) {
    let (new_dir, old_dir) = (base.join(new), base.join(old));
    if new_dir.exists() || !old_dir.is_dir() {
        return;
    }
    let part = base.join(format!("{new}.taking-over"));
    let _ = std::fs::remove_dir_all(&part);
    match copy_tree(&old_dir, &part).and_then(|_| std::fs::rename(&part, &new_dir)) {
        Ok(()) => crate::say!(Paths, "took over {} as a copy in {} (the old folder is left as it is)", old_dir.display(), new_dir.display()),
        Err(e) => {
            crate::say!(Paths, "could not copy {} to {}: {e}; going on with an empty folder", old_dir.display(), new_dir.display());
            let _ = std::fs::remove_dir_all(&part);
            let _ = std::fs::create_dir_all(&new_dir);
        }
    }
}

/// Copies the folder `from` with everything in it to `to` (made); links are followed.
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if std::fs::metadata(e.path())?.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

/// The user's home folder.
pub fn home() -> Option<PathBuf> {
    if let Some(t) = under_test() {
        return Some(t.join("home"));
    }
    if cfg!(windows) {
        var("USERPROFILE").or_else(|| var("HOME"))
    } else {
        var("HOME")
    }
}

/// Settings and small per-user files (the editor's recent list, games' settings).
pub fn config_base() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library").join("Application Support"))
    } else if cfg!(windows) {
        var("APPDATA").or_else(|| home().map(|h| h.join("AppData").join("Roaming")))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config")))
    }
}

/// Larger per-user data (the asset library).
pub fn data_base() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        config_base()
    } else if cfg!(windows) {
        var("LOCALAPPDATA").or_else(|| home().map(|h| h.join("AppData").join("Local")))
    } else {
        var("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local").join("share")))
    }
}

/// Where released games keep their save games.
pub fn saves_base() -> Option<PathBuf> {
    if cfg!(windows) {
        config_base()
    } else {
        data_base()
    }
}

/// The user's pictures folder: Linux's `XDG_PICTURES_DIR` (`user-dirs.dirs`, translated names such
/// as `~/Bilder` included), else `~/Pictures`; Windows `%USERPROFILE%\Pictures`; macOS
/// `~/Pictures`. None when there is no home.
pub fn pictures() -> Option<PathBuf> {
    let home = home()?;
    if cfg!(all(unix, not(target_os = "macos"))) {
        if let Some(dir) = var("XDG_PICTURES_DIR") {
            return Some(dir);
        }
        // (Inside a Flatpak the config folder is the app's own: the home's file is read too.)
        let read = |dir: Option<PathBuf>| dir.and_then(|c| std::fs::read_to_string(c.join("user-dirs.dirs")).ok());
        let dirs = read(config_base()).or_else(|| read(Some(home.join(".config")))).unwrap_or_default();
        if let Some(dir) = user_dir(&dirs, "XDG_PICTURES_DIR", &home) {
            return Some(dir);
        }
    }
    Some(home.join("Pictures"))
}

/// A folder of `user-dirs.dirs` (`XDG_PICTURES_DIR="$HOME/Bilder"`), `$HOME` expanded.
fn user_dir(file: &str, key: &str, home: &std::path::Path) -> Option<PathBuf> {
    let line = file.lines().map(str::trim).find(|l| l.starts_with(key) && l[key.len()..].trim_start().starts_with('='))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    // (A folder set to the home itself means "none".)
    (path != home && path.is_absolute()).then_some(path)
}

/// Downloads that can be fetched again (the AppImage runtime).
pub fn cache_base() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library").join("Caches"))
    } else if cfg!(windows) {
        data_base()
    } else {
        var("XDG_CACHE_HOME").or_else(|| home().map(|h| h.join(".cache")))
    }
}

/// Folder next to the executable that holds the project in a bundle.
pub const DATA_DIR: &str = "data";

/// A file-name friendly version of a game name ("My Game!" → "my-game").
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() { "game".into() } else { s }
}

/// The project bundled with the running executable, if any: `data/` next to it, or in a macOS
/// application bundle `Contents/Resources/data` (the executable is in `Contents/MacOS`); else
/// `data.pack` in one of those places, mounted in `sys` as that `data` folder.
pub fn bundled_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let places = [dir.to_path_buf(), dir.join("..").join("Resources")];
    if let Some(d) = places.iter().map(|p| p.join(DATA_DIR)).find(|d| d.join("project.ron").exists()) {
        return Some(d);
    }
    // A packed game: its files are served from data.pack as if they were in the data folder.
    let place = places.iter().find(|p| p.join(crate::pack::PACK_FILE).is_file())?;
    match crate::pack::Pack::open(&place.join(crate::pack::PACK_FILE)) {
        Ok(pack) => {
            let root = place.join(DATA_DIR);
            crate::sys::mount_pack(root.clone(), pack);
            Some(root)
        }
        Err(e) => {
            crate::say!(Game, "{e:#}");
            None
        }
    }
}

/// Where a released game keeps its save games: `$XDG_DATA_HOME/<slug>/saves` (default
/// `~/.local/share/<slug>/saves`), on Windows `%APPDATA%\<slug>\saves`.
pub fn user_saves_dir(game_name: &str) -> Option<PathBuf> {
    Some(saves_base()?.join(slug(game_name)).join("saves"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This test is a test binary itself: when cargo moves its test binaries again (1.100 did, and
    /// for a day the tests wrote the real settings and library), this fails instead.
    #[test]
    fn the_homes_of_test_runs_that_ended_are_swept() {
        use std::path::Path;
        let temp = test_scratch("sweep");
        let _ = std::fs::remove_dir_all(&temp);
        let own = std::process::id();
        // (No process has an id this high: Linux stops at 4,194,304.)
        let ended = temp.join(format!("{TEST_HOME}4999999"));
        let mine = temp.join(format!("{TEST_HOME}{own}"));
        // (The first process of the system: another's that runs.)
        let running = temp.join(format!("{TEST_HOME}1"));
        let other = temp.join("rustpg-something-else-4999999");
        for d in [&ended, &mine, &running, &other] {
            std::fs::create_dir_all(d.join("home")).unwrap();
            std::fs::create_dir_all(d.join("scratch/copy/maps")).unwrap();
            std::fs::write(d.join("scratch/copy/project.ron"), "()").unwrap();
        }
        sweep_test_homes(&temp, own);
        if Path::new("/proc/self").exists() {
            assert!(!ended.exists(), "the home of a process that ended is removed, its tests' copies with it");
        }
        assert!(mine.join("scratch/copy/project.ron").exists(), "this run's own home stays");
        assert!(running.join("scratch/copy/project.ron").exists(), "that of another run going on stays");
        assert!(other.exists(), "only test homes are swept");
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn a_tests_scratch_folder_goes_with_the_test_however_it_ends() {
        let make = |tag: &'static str, fails: bool| {
            let (said, path) = std::sync::mpsc::channel();
            let test = std::thread::spawn(move || {
                let dir = test_scratch(tag);
                assert!(!dir.exists(), "the test makes it");
                std::fs::create_dir_all(dir.join("maps")).unwrap();
                std::fs::write(dir.join("maps/a.map"), "x").unwrap();
                said.send(dir).unwrap();
                // (Without the panic's message, which would look like a failure in the tests' output.)
                if fails {
                    std::panic::resume_unwind(Box::new("the test fails"));
                }
            });
            assert_eq!(test.join().is_err(), fails);
            path.recv().unwrap()
        };
        let kept = test_scratch("scratch-kept");
        std::fs::write(&kept, "a file does too").unwrap();
        for (tag, fails) in [("scratch-passes", false), ("scratch-fails", true)] {
            let dir = make(tag, fails);
            assert!(dir.starts_with(under_test().unwrap()), "in the home the sweep knows: {}", dir.display());
            assert!(!dir.exists(), "{tag}");
        }
        assert!(kept.exists(), "another test's stays");
        for outside in ["", "..", "a/b", "/tmp"] {
            assert!(std::panic::catch_unwind(|| test_scratch(outside)).is_err(), "{outside:?}");
        }
    }

    fn tree(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                if e.path().is_dir() {
                    walk(root, &e.path(), out);
                } else {
                    out.push((e.path().strip_prefix(root).unwrap().display().to_string(), std::fs::read(e.path()).unwrap()));
                }
            }
        }
        walk(dir, dir, &mut out);
        out
    }

    #[test]
    fn what_lies_under_the_old_name_is_taken_over_as_a_copy() {
        let base = test_scratch("takeover");
        let _ = std::fs::remove_dir_all(&base);
        // Neither folder: nothing happens, nothing is made.
        std::fs::create_dir_all(&base).unwrap();
        adopt(&base, "rustpg", "rustpg2d");
        assert!(!base.join("rustpg").exists());
        // Only the old one: copied, the old one unchanged.
        let old = base.join("rustpg2d");
        std::fs::create_dir_all(old.join("library/models")).unwrap();
        std::fs::write(old.join("editor.ron"), "(recent: 1)").unwrap();
        std::fs::write(old.join("library/models/a.glb"), [1u8, 2, 3]).unwrap();
        let before = tree(&old);
        adopt(&base, "rustpg", "rustpg2d");
        assert_eq!(tree(&base.join("rustpg")), before, "the new folder holds a copy of everything");
        assert_eq!(tree(&old), before, "the old folder is left as it was");
        assert!(!base.join("rustpg.taking-over").exists());
        // The new one exists: nothing is copied again (what the new program changed stays).
        std::fs::write(base.join("rustpg/editor.ron"), "(recent: 2)").unwrap();
        std::fs::write(old.join("later.ron"), "x").unwrap();
        adopt(&base, "rustpg", "rustpg2d");
        assert_eq!(std::fs::read_to_string(base.join("rustpg/editor.ron")).unwrap(), "(recent: 2)");
        assert!(!base.join("rustpg/later.ron").exists());
        // The leftover of an earlier, interrupted try is cleared first.
        let base2 = base.join("two");
        std::fs::create_dir_all(base2.join("rustpg2d")).unwrap();
        std::fs::write(base2.join("rustpg2d/f"), "x").unwrap();
        std::fs::create_dir_all(base2.join("rustpg.taking-over")).unwrap();
        std::fs::write(base2.join("rustpg.taking-over/f"), "in the way").unwrap();
        adopt(&base2, "rustpg", "rustpg2d");
        assert_eq!(std::fs::read_to_string(base2.join("rustpg/f")).unwrap(), "x");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_test_binary_has_a_home_of_its_own() {
        let exe = std::env::current_exe().unwrap();
        assert!(is_test_binary(&exe), "cargo's test binaries are no longer where `is_test_binary` looks: {}", exe.display());
        let own = under_test().expect("a test binary is under test");
        assert_eq!(home(), Some(own.join("home")));
        assert!(config_base().is_some_and(|c| c.starts_with(&own)) && data_base().is_some_and(|d| d.starts_with(&own)));
    }

    #[test]
    fn test_binaries_are_told_by_their_folder() {
        use std::path::Path;
        assert!(is_test_binary(Path::new("/w/target/debug/deps/rustpg_engine-0a9e")));
        assert!(is_test_binary(Path::new("/w/target/debug/build/rustpg-engine/445d/out/play-445d")));
        assert!(is_test_binary(Path::new("/w/target/x86_64-pc-windows-msvc/release/deps/compat-11aa.exe")));
        for other in ["/w/target/debug/rustpg-game", "/w/target/debug/examples/mcp_smoke", "/usr/bin/rustpg-editor", "/games/out/my-game", "/home/me/build/a/b/c/game"] {
            assert!(!is_test_binary(Path::new(other)), "{other}");
        }
    }

    #[test]
    fn folders_follow_the_platform_conventions() {
        // (Only reads the environment; the variables are this process's own.)
        if cfg!(windows) || cfg!(target_os = "macos") {
            assert!(config_base().is_some() && data_base().is_some());
        } else if std::env::var_os("XDG_CONFIG_HOME").is_none() {
            if let Some(h) = home() {
                assert_eq!(config_base(), Some(h.join(".config")));
            }
        }
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("My Game!"), "my-game");
        assert_eq!(slug("  Ünïcode -- Quest 2 "), "n-code-quest-2");
        assert_eq!(slug("!!!"), "game");
    }
}
