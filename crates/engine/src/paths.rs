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
//! Callers append their own folder (`rustpg2d/…`, a game's slug).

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

/// How a test binary's home is named in the temp folder, before its process id.
const TEST_HOME: &str = "rustpg2d-under-test-";

/// Removes from `temp` the homes of test binaries that run no longer (`rustpg2d-under-test-PID`):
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

#[cfg(test)]
mod tests {
    use super::*;

    /// This test is a test binary itself: when cargo moves its test binaries again (1.100 did, and
    /// for a day the tests wrote the real settings and library), this fails instead.
    #[test]
    fn the_homes_of_test_runs_that_ended_are_swept() {
        use std::path::Path;
        let temp = std::env::temp_dir().join(format!("rustpg2d-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let own = std::process::id();
        // (No process has an id this high: Linux stops at 4,194,304.)
        let ended = temp.join(format!("{TEST_HOME}4999999"));
        let mine = temp.join(format!("{TEST_HOME}{own}"));
        let other = temp.join("rustpg2d-something-else-4999999");
        for d in [&ended, &mine, &other] {
            std::fs::create_dir_all(d.join("home")).unwrap();
        }
        sweep_test_homes(&temp, own);
        if Path::new("/proc/self").exists() {
            assert!(!ended.exists(), "the home of a process that ended is removed");
        }
        assert!(mine.exists(), "this run's own home stays");
        assert!(other.exists(), "only test homes are swept");
        let _ = std::fs::remove_dir_all(&temp);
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
        assert!(is_test_binary(Path::new("/w/target/debug/deps/rustpg2d_engine-0a9e")));
        assert!(is_test_binary(Path::new("/w/target/debug/build/rustpg2d-engine/445d/out/play-445d")));
        assert!(is_test_binary(Path::new("/w/target/x86_64-pc-windows-msvc/release/deps/compat-11aa.exe")));
        for other in ["/w/target/debug/rustpg2d-game", "/w/target/debug/examples/mcp_smoke", "/usr/bin/rustpg2d-editor", "/games/out/my-game", "/home/me/build/a/b/c/game"] {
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
}
