//! The game's access to files and the clock, the same on every platform:
//!
//! - **Native**: `std::fs` and the system clock.
//! - **Web** (`wasm32`): there is no file system. The exported game's files are fetched before
//!   the game starts ([`web::mount`], the files of `data.pack`) and kept in memory; what the game
//!   writes (save games, settings, achievements, thumbnails) is kept in memory too and stored in
//!   the browser's `localStorage` (`gfx::web`), from where [`web::mount`] restores it
//!   next time. Paths are the same relative paths as natively (`data/maps/village.map`).
//!
//! - **Packed games**: an exported game's `data.pack` ([`crate::pack`]) is mounted natively with
//!   [`mount_pack`]: files below the game's data folder are read from the pack (the folder needn't
//!   exist); everything else (save games, settings) is the file system as usual.
//!
//! The editor keeps using `std::fs` directly; this is for code the game runs.

use std::io;
use std::path::{Path, PathBuf};

/// Serves a game pack's files under `root` (the game's data folder, e.g. `<game>/data`, which
/// needn't exist): reads, `exists` and `files_in` below it come from the pack. Once per run.
#[cfg(not(target_arch = "wasm32"))]
pub fn mount_pack(root: PathBuf, pack: crate::pack::Pack) {
    let _ = imp::PACK.set((root, pack));
}

/// Reads a whole file.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    imp::read(path)
}

/// Reads a whole file as UTF-8 text.
pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes a file, creating its folder (natively) if needed.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    imp::write(path, data)
}

/// Hands a file to the player outside the game's own folders (a photo): natively written to
/// `path` (its folder made); on the web offered as a browser download named like the file.
/// Returns where it went (the path, or "downloads/<name>").
pub fn give_player(path: &Path, data: &[u8]) -> io::Result<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        web::download(&name, data);
        Ok(format!("downloads/{name}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, data)?;
        Ok(path.display().to_string())
    }
}

/// Whether a file (or, natively, a folder) exists.
pub fn exists(path: &Path) -> bool {
    imp::exists(path)
}

/// The files directly in a folder (not its subfolders), in no particular order.
pub fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    imp::files_in(dir)
}

/// Deletes a file.
pub fn remove_file(path: &Path) -> io::Result<()> {
    imp::remove_file(path)
}

/// When a file was last changed (seconds since 1970); 0 if unknown (always on the web).
pub fn modified_secs(path: &Path) -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        0
    }
}

/// Seconds since 1970 (save dates, achievement times); 0 if the clock is unavailable.
pub fn unix_now() -> u64 {
    imp::unix_now()
}

/// Seconds on a steady clock since the process first asked (natively; `std::time::Instant`), or
/// since the page was opened (the web, where `Instant` doesn't exist): for measuring, not dates.
pub fn now_secs() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }
    #[cfg(target_arch = "wasm32")]
    {
        gfx::web::now()
    }
}

/// Hands memory the allocator keeps after things were let go back to the system: glibc keeps
/// what was freed in its arenas (the loading threads' too), and the game's memory wouldn't fall
/// though it holds less. Nothing elsewhere (other systems' allocators give back by themselves, or
/// can't be asked).
pub fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's malloc_trim takes no pointers and only returns free pages.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// The process's resident memory in MB, its peak and what of it the system swapped out (Linux:
/// `/proc/self/status`; a machine short of memory swaps, compressed, what wasn't used lately, and
/// the resident size falls though nothing was let go); None elsewhere.
pub fn resident_mb() -> Option<(f64, f64, f64)> {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        let kb = |key: &str| s.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<f64>().ok());
        Some((kb("VmRSS:")? / 1024.0, kb("VmHWM:").unwrap_or(0.0) / 1024.0, kb("VmSwap:").unwrap_or(0.0) / 1024.0))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::io;
    use std::path::{Path, PathBuf};

    /// A mounted game pack and the folder its files stand for (`super::mount_pack`).
    pub(super) static PACK: std::sync::OnceLock<(PathBuf, crate::pack::Pack)> = std::sync::OnceLock::new();

    /// The mounted pack and `path`'s name in it, if `path` lies below the pack's folder.
    fn in_pack(path: &Path) -> Option<(&'static crate::pack::Pack, String)> {
        let (root, pack) = PACK.get()?;
        let rel = path.strip_prefix(root).ok()?;
        let key = rel.components().filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }).collect::<Vec<_>>().join("/");
        Some((pack, key))
    }

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        if let Some(r) = in_pack(path).and_then(|(p, k)| p.read(&k)) {
            return r;
        }
        std::fs::read(path)
    }

    pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        // Whole file or nothing: written beside the file, then renamed over it, so a crash (or a
        // full disk) leaves at most a `<name>.tmp`, never a truncated save, map or defs file.
        let tmp = tmp_path(path);
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    /// `<file>.tmp` next to the file: the real extension stays inside the name, so listings of
    /// `*.ron` / `*.map` (the editor's file watcher, exports) never pick it up.
    fn tmp_path(path: &Path) -> PathBuf {
        let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        name.push(".tmp");
        path.with_file_name(name)
    }

    pub fn exists(path: &Path) -> bool {
        in_pack(path).is_some_and(|(p, k)| p.exists(&k)) || path.exists()
    }

    pub fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
        if let Some((pack, key)) = in_pack(dir) {
            let root = &PACK.get().expect("mounted").0;
            let mut out: Vec<PathBuf> = pack.files_in(&key).into_iter().map(|k| root.join(k)).collect();
            // (Files written there since, if the folder exists.)
            if let Ok(rd) = std::fs::read_dir(dir) {
                let extra: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && !out.contains(p)).collect();
                out.extend(extra);
            }
            return Ok(out);
        }
        Ok(std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
    }

    pub fn remove_file(path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    pub fn unix_now() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::io;
    use std::path::{Path, PathBuf};

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        super::web::FILES.with(|f| f.borrow().get(&super::web::key(path)).cloned()).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.display().to_string()))
    }

    pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
        let k = super::web::key(path);
        super::web::store(&k, Some(data));
        super::web::FILES.with(|f| f.borrow_mut().insert(k, data.to_vec()));
        Ok(())
    }

    pub fn exists(path: &Path) -> bool {
        let k = super::web::key(path);
        let dir = format!("{k}/");
        super::web::FILES.with(|f| f.borrow().keys().any(|p| *p == k || p.starts_with(&dir)))
    }

    pub fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
        let prefix = format!("{}/", super::web::key(dir));
        Ok(super::web::FILES.with(|f| {
            f.borrow().keys().filter(|p| p.starts_with(&prefix) && !p[prefix.len()..].contains('/')).map(PathBuf::from).collect()
        }))
    }

    pub fn remove_file(path: &Path) -> io::Result<()> {
        let k = super::web::key(path);
        super::web::store(&k, None);
        super::web::FILES.with(|f| f.borrow_mut().remove(&k)).map(|_| ()).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path.display().to_string()))
    }

    pub fn unix_now() -> u64 {
        gfx::web::unix_now() as u64
    }
}

/// The web game's files: fetched from the server, written ones kept in `localStorage`.
#[cfg(target_arch = "wasm32")]
pub mod web {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::Path;

    thread_local! {
        pub(super) static FILES: RefCell<BTreeMap<String, Vec<u8>>> = const { RefCell::new(BTreeMap::new()) };
    }

    /// Offers `data` as a browser download named `name` (photos).
    pub fn download(name: &str, data: &[u8]) {
        gfx::web::download(name, data);
    }

    /// The first connected gamepad (the browser's Gamepad API): its buttons in the standard
    /// layout as bits 0-15 (the order of `runtime::input::Pad::ALL`) and its left stick (x, y;
    /// y grows downwards).
    pub fn pad_state() -> (u32, f32, f32) {
        gfx::web::pad_state()
    }

    /// The first connected gamepad's name ("" = none).
    pub fn pad_id() -> String {
        gfx::web::pad_id()
    }

    /// A path as the key of the file table: components joined with `/`, without `.`.
    pub fn key(path: &Path) -> String {
        path.components().filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        }).collect::<Vec<_>>().join("/")
    }

    /// Stores (or with `None` removes) a written file in `localStorage` (base64).
    pub(super) fn store(key: &str, data: Option<&[u8]>) {
        match data {
            Some(d) => gfx::web::storage_set(key, &super::base64(d)),
            None => gfx::web::storage_remove(key),
        }
    }

    /// Adds fetched files to the table, then the ones written in earlier visits.
    pub fn mount(files: Vec<(String, Vec<u8>)>) {
        FILES.with(|f| {
            let mut f = f.borrow_mut();
            for (k, v) in files {
                f.insert(k, v);
            }
            for (k, v) in gfx::web::storage_dump() {
                if let Some(bytes) = super::unbase64(&v) {
                    f.insert(k, bytes);
                }
            }
        });
    }

    /// The browser's language (`navigator.language`, e.g. "de-DE").
    pub fn browser_language() -> String {
        gfx::web::language()
    }

    /// The page's query string without `?`, URL-decoded (`?autoplay=…` drives automated runs).
    pub fn query() -> String {
        gfx::web::query()
    }
}

/// Standard base64 (the web game keeps binary files as text in `localStorage`); [`crate::hash`]'s.
pub fn base64(data: &[u8]) -> String {
    crate::hash::base64(data)
}

pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    crate::hash::base64_decode(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_files() {
        let dir = std::env::temp_dir().join(format!("rustpg2d_sys_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("saves/quick.ron");
        write(&f, b"()").unwrap();
        assert!(exists(&f) && exists(&dir.join("saves")));
        assert_eq!(read_to_string(&f).unwrap(), "()");
        // Written whole or not at all: the temporary file is gone, overwriting keeps one file.
        write(&f, b"(x: 1)").unwrap();
        assert_eq!(read_to_string(&f).unwrap(), "(x: 1)");
        assert_eq!(files_in(&dir.join("saves")).unwrap(), vec![f.clone()]);
        assert!(files_in(&dir).unwrap().is_empty(), "files only, not folders");
        remove_file(&f).unwrap();
        assert!(!exists(&f));
        assert!(unix_now() > 1_700_000_000);
        for data in [&b""[..], b"a", b"ab", b"abc", b"\x00\xff\x10PNG\r\n"] {
            assert_eq!(unbase64(&base64(data)).as_deref(), Some(data));
        }
        assert_eq!(base64(b"Man"), "TWFu");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
