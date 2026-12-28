//! What a file looked like when it was read ([`FileStamp`]), to read it again only when it changed.
//!
//! A modification time and a size alone miss one change: a file written again with as many bytes within the same step of
//! the file system's clock ([`rustpg_engine::sys::TIME_STEP`]) keeps both. So a stamp of a file only just written also holds what is in it (a
//! hash); a file that has lain longer than a step is told by its time and size, without a look inside. Take the stamp
//! *before* the file is read: what is written in between is then found the next time.
//!
//! Everything in the editor that keeps something read from a file goes by it: the names on the maps (`refs.rs`), the
//! problems' maps, clips and unknown fields, the project check, the watcher; in the window its pictures: icons and portraits, a
//! world map's, the home screen's, the game's icon. (`project_file.rs` keeps one number for a
//! whole folder in a file, so it waits a step out instead: [`settles_in`].)

use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::{Duration, SystemTime};

thread_local! {
    static COARSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// From here on, on this thread, the file system's clock is taken to stand still for an hour (`false`: as it is). For tests: what
/// one writes is then all written within one step of it, however fast this machine's clock ticks and however slow the test runs.
pub fn coarse_clock_here(on: bool) {
    COARSE.set(on);
}

/// How long until a file written at `modified` can't be written again under the same time (None: it can't now).
/// ([`rustpg_engine::sys::settles_in`]; for a test that asked for it, [`coarse_clock_here`], a step is an hour.)
pub fn settles_in(modified: SystemTime) -> Option<Duration> {
    if COARSE.get() {
        return Duration::from_secs(3600).checked_sub(SystemTime::now().duration_since(modified).ok()?).filter(|d| !d.is_zero());
    }
    rustpg_engine::sys::settles_in(modified)
}

/// A file (or folder) as it was at a moment. Two are equal when nothing was written in between; a file read while it was
/// only just written may differ from itself later (it is read once more, never too seldom). Ask [`FileStamp::still`] for
/// the exact answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileStamp {
    /// Its modification time and size; None: it wasn't there.
    at: Option<(SystemTime, u64)>,
    /// Only just written: the hash of what is in it (a folder: of the names in it).
    held: Option<u64>,
}

impl FileStamp {
    /// `path` as it is now.
    pub fn of(path: &Path) -> FileStamp {
        let Some(at) = looks(path) else { return FileStamp::default() };
        FileStamp { at: Some(at), held: settles_in(at.0).map(|_| held(path)) }
    }

    /// Whether there was a file.
    pub fn there(&self) -> bool {
        self.at.is_some()
    }

    /// Whether `path` is still as it was.
    pub fn still(&self, path: &Path) -> bool {
        looks(path) == self.at && self.held.is_none_or(|h| held(path) == h)
    }

    /// [`Self::still`], for a stamp that is kept: once the file has lain for a step it isn't looked into again.
    pub fn still_kept(&mut self, path: &Path) -> bool {
        // (Asked before the look inside: what is written after it gets a later time.)
        let settled = self.at.is_none_or(|(t, _)| settles_in(t).is_none());
        let still = self.still(path);
        if still && settled {
            self.held = None;
        }
        still
    }
}

fn looks(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
}

/// The hash of a file's bytes, of the names in a folder; 0 when it can't be read.
fn held(path: &Path) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Ok(bytes) = std::fs::read(path) {
        bytes.hash(&mut h);
    } else if let Ok(dir) = std::fs::read_dir(path) {
        let mut names: Vec<_> = dir.flatten().map(|e| e.file_name()).collect();
        names.sort();
        names.hash(&mut h);
    } else {
        return 0;
    }
    h.finish()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// [`coarse_clock_here`] for the rest of this test.
    pub fn coarse_clock() {
        coarse_clock_here(true);
    }

    /// `path` written with `bytes` in place of as many others, within the same step of the file system's clock.
    pub fn rewrite_at_once(path: &Path, bytes: &[u8]) {
        let m = std::fs::metadata(path).unwrap();
        assert_eq!(m.len(), bytes.len() as u64, "as many bytes as before: {}", path.display());
        std::fs::write(path, bytes).unwrap();
        std::fs::File::options().write(true).open(path).unwrap().set_modified(m.modified().unwrap()).unwrap();
    }

    /// The file of map `name` of `ws` written again at once, its first zone under another name that leaves the file as long
    /// as it was. Returns the new name.
    pub fn rename_zone_at_once(ws: &crate::Workspace, name: &str) -> String {
        let path = ws.project.map_path(name);
        let len = std::fs::metadata(&path).unwrap().len();
        let mut map = ws.project.load_map(name).unwrap();
        let old = map.zones[0].name.clone();
        // The file is packed: a name it already holds somewhere takes fewer bytes than a new one of as many letters, so
        // shorter and longer ones are tried until the file comes out as long as it was.
        for (n, first) in (1..=old.len() + 3).flat_map(|n| (0..26u8).map(move |first| (n, first))) {
            let new: String = (0..n as u8).map(|i| (b'a' + (first + i * 7) % 26) as char).collect();
            map.zones[0].name = new.clone();
            let bytes = rustpg_engine::map::io::encode(&map).unwrap();
            if bytes.len() as u64 == len && new != old {
                rewrite_at_once(&path, &bytes);
                return new;
            }
        }
        panic!("no other name than {old:?} packs to as many bytes");
    }

    #[test]
    fn a_file_written_again_at_once_with_as_many_bytes_is_another() {
        let dir = std::env::temp_dir().join(format!("rustpg_filestamp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.ron");
        coarse_clock();
        assert!(!FileStamp::of(&file).there() && FileStamp::of(&file).still(&file), "no file, still none");
        for n in 0..20 {
            std::fs::write(&file, format!("one {n:02}")).unwrap();
            let kept = FileStamp::of(&file);
            assert!(kept.there() && kept.still(&file));
            rewrite_at_once(&file, format!("two {n:02}").as_bytes());
            assert!(!kept.still(&file), "round {n}");
            assert_ne!(FileStamp::of(&file), kept, "round {n}");
        }
        // Lain for a step it is known by its time and size alone; a write gives it a later time.
        coarse_clock_here(false);
        std::fs::write(&file, "two 19").unwrap();
        let mut kept = FileStamp::of(&file);
        std::thread::sleep(rustpg_engine::sys::TIME_STEP);
        assert!(kept.still_kept(&file) && kept.held.is_none());
        assert_eq!(kept, FileStamp::of(&file));
        std::fs::write(&file, "six 19").unwrap();
        assert!(!kept.still(&file));
        // A folder: what is in it by name.
        coarse_clock();
        let folder = FileStamp::of(&dir);
        assert!(folder.still(&dir));
        std::fs::write(dir.join("b.ron"), "b").unwrap();
        assert!(!folder.still(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
