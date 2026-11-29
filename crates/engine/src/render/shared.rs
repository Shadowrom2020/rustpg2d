//! What the editor and the game it plays in its own window load alike, read once.
//!
//! Off by default (the game's own binary reads everything itself, as it always did). The editor
//! turns it on ([`enable`]): then [`super::Assets::load`] takes a model or a sprite sheet that is
//! already loaded somewhere in this process (the editor's own assets) instead of reading and
//! decoding its files again, as long as its definition is the same and none of its files changed
//! on disk (their modified time and length, [`stamp`]). The cache holds only weak references: what
//! no one uses any more is gone, so it never keeps memory of its own; a shared model or sheet is
//! copied when one of its users changes it (the editor's model workshop).

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

static ON: AtomicBool = AtomicBool::new(false);

/// Turns sharing on for this process (the editor, once it has a graphics device).
pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

/// Whether loaded assets are shared in this process.
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// A file as it is now: its modified time (nanoseconds), length and where it is (a hash of its
/// path: another project's file of the same name is another file). None when sharing is off or
/// the file can't be looked at (missing: it is read and its error said as before).
pub type Stamp = (u128, u64, u64);

pub fn stamp(path: &Path) -> Option<Stamp> {
    if !enabled() {
        return None;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let m = std::fs::metadata(path).ok()?;
        let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(path, &mut h);
        Some((t, m.len(), std::hash::Hasher::finish(&h)))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

/// Loaded things of one kind by id, each with what it was made from (`K`: its definition and its
/// files' stamps): a weak reference, alive while anyone holds the thing.
pub struct Cache<K, V> {
    map: Mutex<Option<Entries<K, V>>>,
}

/// Each id's key and thing.
type Entries<K, V> = HashMap<String, (K, Weak<V>)>;

impl<K: PartialEq, V> Cache<K, V> {
    pub const fn new() -> Self {
        Cache { map: Mutex::new(None) }
    }

    /// The thing loaded as `id` from `key`, if someone still holds it.
    pub fn get(&self, id: &str, key: &K) -> Option<Arc<V>> {
        if !enabled() {
            return None;
        }
        let map = self.map.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        map.as_ref()?.get(id).filter(|(k, _)| k == key)?.1.upgrade()
    }

    /// Remembers `v`, loaded as `id` from `key` (gone ones are forgotten on the way).
    pub fn put(&self, id: &str, key: K, v: &Arc<V>) {
        if !enabled() {
            return;
        }
        let mut map = self.map.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let map = map.get_or_insert_with(HashMap::new);
        // (Ids that are gone, a renamed model's old one, are let go now and then.)
        if map.len() >= 64 && map.len().is_power_of_two() && !map.contains_key(id) {
            map.retain(|_, (_, w)| w.strong_count() > 0);
        }
        map.insert(id.to_string(), (key, Arc::downgrade(v)));
    }

    /// How many things are remembered and alive (tests).
    pub fn alive(&self) -> usize {
        let map = self.map.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        map.as_ref().map_or(0, |m| m.values().filter(|(_, w)| w.strong_count() > 0).count())
    }
}

impl<K: PartialEq, V> Default for Cache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
