//! What the game keeps between its starts about the ground materials' pictures ([`KeptGround`]): the average colour of each
//! (the overviews' and the minimap's), with the file it was worked out from.
//!
//! The game needs the pictures themselves for one thing, the atlas of the map it is on, whose thread reads those that map
//! has ([`super::ground::build_atlas`]). Without the colours every start had to decode all of them, of every map, before
//! anything else was loaded, and let them go again. With them only a picture that is new, or whose file changed, is decoded
//! ahead (its colour is then kept too); one that can't be read is never kept, so it is said at every start.
//!
//! A small text file a project (by its folder), in the player's cache folder: when it is missing or can't be written, the
//! pictures are decoded as at the first start.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Raise it when the colours are worked out another way: what an older game kept is not taken then.
const FORMAT: u32 = 1;

/// A picture file as it was: its size and modification time (nanoseconds since 1970).
type Stamp = (u64, u64);

/// What is known of one picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Kept {
    file: Stamp,
    /// The first frame's size and average colour for each number of frames a material has it with (none for a second
    /// texture, a detail or a wall picture: only that it can be read).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    colors: BTreeMap<u32, [f32; 4]>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Held {
    #[serde(default)]
    format: u32,
    /// By the picture's name in the project.
    #[serde(default)]
    pictures: BTreeMap<String, Kept>,
}

/// The kept colours of one project, read when its pictures are loaded and written again when something was added.
pub struct KeptGround {
    path: Option<PathBuf>,
    root: PathBuf,
    held: Held,
    changed: bool,
}

/// Where the colours of the project in `root` are kept: the scratch settings folder when one is set, else the player's
/// cache folder.
fn place(root: &Path) -> Option<PathBuf> {
    let base = match std::env::var_os("RUSTPG_SETTINGS_DIR") {
        Some(d) => PathBuf::from(d),
        None => crate::paths::own_folder(&crate::paths::cache_base()?),
    };
    let full = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let name = crate::hash::hex(&crate::hash::sha256(full.to_string_lossy().as_bytes())[..8]);
    Some(base.join("ground").join(format!("{name}.ron")))
}

impl KeptGround {
    pub fn open(root: &Path) -> KeptGround {
        KeptGround::at(root, place(root))
    }

    fn at(root: &Path, path: Option<PathBuf>) -> KeptGround {
        let held = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| ron::from_str::<Held>(&t).ok()).filter(|h| h.format == FORMAT).unwrap_or_default();
        KeptGround { path, root: root.to_path_buf(), held, changed: false }
    }

    /// The file `rel` as it is now, None when it isn't there or was only just written (written again at once it would look
    /// the same).
    pub fn stamp(&self, rel: &str) -> Option<Stamp> {
        let (len, modified) = crate::sys::file_look(&self.root.join(rel))?;
        let settled = crate::sys::settles_in(modified).is_none();
        settled.then(|| (len, modified.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)))
    }

    /// The average colour of `rel`'s first of `frames` frames, when the file is as it was.
    pub fn color(&self, rel: &str, frames: u32) -> Option<[f32; 4]> {
        self.known(rel)?.colors.get(&frames).copied()
    }

    /// Whether `rel` was read before and is as it was.
    pub fn read_before(&self, rel: &str) -> bool {
        self.known(rel).is_some()
    }

    fn known(&self, rel: &str) -> Option<&Kept> {
        self.held.pictures.get(rel).filter(|k| self.stamp(rel) == Some(k.file))
    }

    /// `rel` was read, a file as `stamp` says (taken before it was read); `color`: a material's, with its frames.
    pub fn keep(&mut self, rel: &str, stamp: Option<Stamp>, color: Option<(u32, [f32; 4])>) {
        let Some(file) = stamp else { return };
        let k = self.held.pictures.entry(rel.to_string()).or_insert_with(|| Kept { file, colors: BTreeMap::new() });
        if k.file != file {
            *k = Kept { file, colors: BTreeMap::new() };
        }
        k.colors.extend(color);
        self.changed = true;
    }

    /// Writes what was added, without the pictures the project no longer has (`used`: those it has).
    pub fn write(&mut self, used: &dyn Fn(&str) -> bool) {
        let Some(path) = self.path.as_ref().filter(|_| self.changed) else { return };
        self.held.format = FORMAT;
        self.held.pictures.retain(|rel, _| used(rel));
        if let Ok(text) = ron::ser::to_string_pretty(&self.held, Default::default()) {
            // (Not written, a full disk: the pictures are decoded the next time too.)
            let _ = crate::sys::write(path, text.as_bytes());
        }
        self.changed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_kept_until_its_file_changes() {
        let dir = std::env::temp_dir().join(format!("rustpg_keptground_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let place = Some(dir.join("cache/ground.ron"));
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let put = |rel: &str, bytes: &[u8], time| {
            std::fs::write(dir.join(rel), bytes).unwrap();
            std::fs::File::options().write(true).open(dir.join(rel)).unwrap().set_modified(time).unwrap();
        };
        put("a.png", b"one", old);
        put("b.png", b"two", old);
        let mut k = KeptGround::at(&dir, place.clone());
        assert!(k.color("a.png", 1).is_none() && !k.read_before("a.png"), "the first start knows none");
        let (a, b) = (k.stamp("a.png"), k.stamp("b.png"));
        k.keep("a.png", a, Some((1, [0.5, 0.25, 0.125, 1.0])));
        k.keep("a.png", a, Some((4, [0.1, 0.2, 0.3, 1.0])));
        k.keep("b.png", b, None);
        k.keep("gone.png", k.stamp("gone.png"), None);
        k.write(&|_| true);
        // The next start.
        let mut k = KeptGround::at(&dir, place.clone());
        assert_eq!((k.color("a.png", 1), k.color("a.png", 4), k.color("a.png", 2)), (Some([0.5, 0.25, 0.125, 1.0]), Some([0.1, 0.2, 0.3, 1.0]), None));
        assert!(k.read_before("b.png") && k.color("b.png", 1).is_none() && !k.read_before("gone.png"));
        // A changed file: neither its colour nor that it could be read; nothing is written when nothing was added.
        put("a.png", b"six", old + std::time::Duration::from_secs(1));
        assert!(k.color("a.png", 1).is_none() && !k.read_before("a.png"));
        std::fs::remove_file(dir.join("cache/ground.ron")).unwrap();
        k.write(&|_| true);
        assert!(!dir.join("cache/ground.ron").exists());
        // One written this moment isn't kept, and one the project no longer has goes.
        put("a.png", b"now", std::time::SystemTime::now());
        assert_eq!(k.stamp("a.png"), None);
        k.keep("b.png", b, Some((1, [1.0; 4])));
        k.write(&|rel| rel == "b.png");
        let k = KeptGround::at(&dir, place.clone());
        assert_eq!(k.held.pictures.keys().collect::<Vec<_>>(), ["b.png"]);
        // What isn't a file of this kind is none at all.
        std::fs::write(dir.join("cache/ground.ron"), "half a fi").unwrap();
        assert!(KeptGround::at(&dir, place).held.pictures.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
