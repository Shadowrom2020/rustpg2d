//! The game's access to files and the clock:
//!
//! - `std::fs` and the system clock.
//! - **Packed games**: an exported game's `data.pack` ([`crate::pack`]) is mounted natively with
//!   [`mount_pack`]: files below the game's data folder are read from the pack (the folder needn't
//!   exist); everything else (save games, settings) is the file system as usual.
//!
//! The editor keeps using `std::fs` directly; this is for code the game runs.

use std::io;
use std::path::{Path, PathBuf};

/// Serves a game pack's files under `root` (the game's data folder, e.g. `<game>/data`, which
/// needn't exist): reads, `exists` and `files_in` below it come from the pack. Once per run.
pub fn mount_pack(root: PathBuf, pack: crate::pack::Pack) {
    let _ = PACK.set((root, pack));
}

/// A mounted game pack and the folder its files stand for ([`mount_pack`]).
static PACK: std::sync::OnceLock<(PathBuf, crate::pack::Pack)> = std::sync::OnceLock::new();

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

/// Reads a whole file.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    if let Some(r) = in_pack(path).and_then(|(p, k)| p.read(&k)) {
        return r;
    }
    std::fs::read(path)
}

/// Reads a whole file as UTF-8 text.
pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes a file, creating its folder if needed. Whole file or nothing: written beside the file, then renamed over it, so a
/// crash (or a full disk) never leaves a truncated save, map or defs file. The file beside it is a hidden one
/// (`.<name>.writing`): it is taken away when the writing fails, and one a crash left is in no listing and no pack of the
/// project, and is written over by the next write.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    write_beside(path, data, false)
}

/// [`write`] for files somebody made by hand (the editor's: project files, scripts, pictures, models): what was written is
/// on the disk before it takes the old file's place, so a power cut leaves the old file or the new one too. Slower than
/// [`write`].
pub fn write_synced(path: &Path, data: &[u8]) -> io::Result<()> {
    write_beside(path, data, true)
}

fn write_beside(path: &Path, data: &[u8], sync: bool) -> io::Result<()> {
    use std::io::Write;
    let name = path.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!(".{}.writing", name.to_string_lossy()));
    let written = std::fs::File::create(&tmp).and_then(|mut f| f.write_all(data).and_then(|_| if sync { f.sync_all() } else { Ok(()) }));
    written.and_then(|_| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// How often this process said each file changed ([`file_changed`]), by the hash of its path.
static CHANGED: std::sync::Mutex<Option<std::collections::HashMap<u64, u64>>> = std::sync::Mutex::new(None);

/// The file at `path` was written (or deleted) by this process: what was loaded from it before
/// is not taken again, whatever its modified time and length say (a file rewritten with the same
/// length within the file system's time step looks unchanged). Whoever keeps things loaded from
/// files listens by [`changes_of`] (the pictures and models the editor shares with its games,
/// `render::shared`): the next load reads the file.
pub fn file_changed(path: &Path) {
    let mut map = CHANGED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *map.get_or_insert_with(Default::default).entry(path_hash(path)).or_insert(0) += 1;
}

/// The hash of `path` and how often [`file_changed`] was said of it.
pub fn changes_of(path: &Path) -> (u64, u64) {
    let hash = path_hash(path);
    let map = CHANGED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    (hash, map.as_ref().and_then(|m| m.get(&hash).copied()).unwrap_or(0))
}

fn path_hash(path: &Path) -> u64 {
    // (A path hashes by its parts: `a//b` and `a/./b` are `a/b`.)
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(path, &mut h);
    std::hash::Hasher::finish(&h)
}

/// Hands a file to the player outside the game's own folders (a photo): written to `path` (its
/// folder made). Returns where it went.
pub fn give_player(path: &Path, data: &[u8]) -> io::Result<String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, data)?;
    Ok(path.display().to_string())
}

/// Whether a file or a folder exists.
pub fn exists(path: &Path) -> bool {
    in_pack(path).is_some_and(|(p, k)| p.exists(&k)) || path.exists()
}

/// The files directly in a folder (not its subfolders), in no particular order.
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

/// Deletes a file.
pub fn remove_file(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}

/// Longer than the steps a file system's clock takes (the kernel's tick, up to 10 ms on Linux and 16 ms on Windows): a
/// file written this long after another gets a later modification time.
pub const TIME_STEP: std::time::Duration = std::time::Duration::from_millis(20);

/// How long until a file written at `modified` can't be written again under the same time (None: it can't now). A time in
/// the future is a file's from elsewhere: written again, it gets another.
pub fn settles_in(modified: std::time::SystemTime) -> Option<std::time::Duration> {
    let age = std::time::SystemTime::now().duration_since(modified).ok()?;
    TIME_STEP.checked_sub(age).filter(|d| !d.is_zero())
}

/// A file's size and modification time (one in a mounted pack: the pack's time), None when it isn't there.
pub fn file_look(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    if let Some(look) = in_pack(path).and_then(|(p, k)| p.look(&k)) {
        return Some(look);
    }
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// When a file was last changed (seconds since 1970); 0 if unknown.
pub fn modified_secs(path: &Path) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Seconds since 1970 (save dates, achievement times); 0 if the clock is unavailable.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Seconds on a steady clock since the process first asked (`std::time::Instant`): for
/// measuring, not dates.
pub fn now_secs() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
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

/// The smallest block of memory that is given back to the system the moment it is let go ([`keep_memory_together`]).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const APART: usize = 256 << 10;

/// Tells the allocator to give back what a map leaves behind. Left to itself, glibc
/// - takes a large block (a model's picture, its mipmaps, a map's ground) from the system by itself only at first: each one
///   let go raises its limit (to 32 MB), and from then on they lie in its arenas among small things that outlive them and
///   keep their pages. The limit is held at 256 KB (`APART`; free room in an arena is still used first);
/// - gives each thread working at the same time an arena of its own (30 with the models' loading), and what one keeps free
///   the others can't use. Four are enough.
///
/// Without this every map change left some megabytes behind, for as long as the game ran, more than [`give_back_memory`]
/// could find (0.45). Called once, as the program starts ([`crate::desktop::startup`]). Nothing elsewhere.
pub fn keep_memory_together() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn mallopt(param: i32, value: i32) -> i32;
        }
        const M_TRIM_THRESHOLD: i32 = -1;
        const M_MMAP_THRESHOLD: i32 = -3;
        const M_ARENA_MAX: i32 = -8;
        // SAFETY: glibc's mallopt takes numbers only and may be called at any time.
        unsafe {
            mallopt(M_MMAP_THRESHOLD, APART as i32);
            // (A fixed limit fixes this one too, at 128 KB: the heap's end would go back and forth with each frame.)
            mallopt(M_TRIM_THRESHOLD, 32 << 20);
            mallopt(M_ARENA_MAX, 4);
        }
    }
}

/// What the allocator has handed out and not got back, in MB: the game's own and what the graphics driver asked it for
/// (Linux with glibc; None elsewhere). Beside [`resident_mb`] it tells memory that is held from memory that was let go
/// and is still resident.
pub fn heap_mb() -> Option<f64> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        /// glibc's `struct mallinfo2`: `hblkhd` the bytes in blocks of their own, `uordblks` those handed out of the arenas.
        #[repr(C)]
        struct Mallinfo2 {
            arena: usize,
            ordblks: usize,
            smblks: usize,
            hblks: usize,
            hblkhd: usize,
            usmblks: usize,
            fsmblks: usize,
            uordblks: usize,
            fordblks: usize,
            keepcost: usize,
        }
        extern "C" {
            fn mallinfo2() -> Mallinfo2;
        }
        // SAFETY: glibc's mallinfo2 takes nothing and returns its numbers by value.
        let m = unsafe { mallinfo2() };
        Some((m.hblkhd + m.uordblks) as f64 / (1024.0 * 1024.0))
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        None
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A large block is given back to the system when it is let go, however many were let go before it: glibc raises its
    /// limit with each one, unless told not to, and the next block of that size then lies in an arena (the memory of a
    /// long run grew with every map change). In a process of its own: a block goes into an arena all the same where one
    /// has room for it, and the other tests leave some.
    #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
    #[test]
    fn large_blocks_stay_apart() {
        const ALONE: &str = "RUSTPG_TEST_BLOCKS_ALONE";
        if std::env::var_os(ALONE).is_none() {
            let me = std::env::current_exe().unwrap();
            let out = std::process::Command::new(me).args(["--exact", "sys::tests::large_blocks_stay_apart", "--test-threads", "1"]).env(ALONE, "1").output().unwrap();
            let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        // (glibc's mark of a block of its own, in the word before what it hands out.)
        // SAFETY: that word is the allocator's, readable while the block is held.
        let apart = |v: &Vec<u8>| unsafe { v.as_ptr().cast::<usize>().sub(1).read() } & 2 != 0;
        keep_memory_together();
        for _ in 0..3 {
            let v = std::hint::black_box(vec![1u8; 96 * APART]);
            assert!(apart(&v), "24 MB");
            drop(v);
            let v = std::hint::black_box(vec![1u8; 4 * APART]);
            assert!(apart(&v), "1 MB after 24 MB were let go");
        }
        assert!(!apart(&std::hint::black_box(vec![1u8; APART / 2])), "a smaller one comes from an arena");
        assert!(heap_mb().is_some_and(|mb| mb > 0.0));
    }

    #[test]
    fn native_files() {
        let dir = std::env::temp_dir().join(format!("rustpg_sys_test_{}", std::process::id()));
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
        // What a crash left beside it is written over; a writing that fails leaves nothing.
        std::fs::write(dir.join("saves/.quick.ron.writing"), b"(x: 1, half of a longer sa").unwrap();
        write(&f, b"(x: 2)").unwrap();
        assert_eq!(read_to_string(&f).unwrap(), "(x: 2)");
        assert_eq!(files_in(&dir.join("saves")).unwrap(), vec![f.clone()]);
        let folder = dir.join("saves/a_folder.ron");
        std::fs::create_dir_all(folder.join("full")).unwrap();
        for w in [write, write_synced] {
            assert!(w(&folder, b"()").is_err(), "a folder stands in the file's place");
            assert_eq!(files_in(&dir.join("saves")).unwrap(), vec![f.clone()], "nothing is left beside it");
        }
        // The editor's way: its folder made, nothing left beside it, a failure leaves what was there.
        let g = dir.join("textures/a.png");
        write_synced(&g, b"one").unwrap();
        write_synced(&g, b"two").unwrap();
        assert_eq!(read(&g).unwrap(), b"two");
        assert_eq!(files_in(&dir.join("textures")).unwrap(), vec![g.clone()]);
        std::fs::create_dir_all(dir.join("textures/.a.png.writing")).unwrap();
        assert!(write_synced(&g, b"three").is_err(), "the file beside it can't be made");
        assert_eq!(read(&g).unwrap(), b"two");
        remove_file(&f).unwrap();
        assert!(!exists(&f));
        assert!(unix_now() > 1_700_000_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
