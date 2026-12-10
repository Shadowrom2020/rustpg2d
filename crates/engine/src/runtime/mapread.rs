//! A map read beside the frame: when the screen starts fading out for a map change, the next
//! map's file is read and decoded on a thread of its own and its tile grids for walking and shots
//! made (pure data: the file's bytes into a [`Map`], its collision layer and painted ground into
//! [`TileGrids`]); at the black point the change takes them, waiting only for what is left. On the
//! 1,024 x 1,024 Wilds that was 25 to 30 ms of reading and 50 ms of grids (9 since `TileGrids`
//! counts by chunk) in the frame the map changed. Nothing of the game is touched on the thread, so
//! the change does the same as before. The web has no threads: there it all happens at the black
//! point.

use anyhow::Result;

use crate::ground::{MaterialDef, TileGrids};
use crate::map::Map;

/// A map being read: its name and the thread reading it.
pub(super) struct MapRead {
    name: String,
    #[cfg(not(target_arch = "wasm32"))]
    thread: std::thread::JoinHandle<Result<(Map, TileGrids)>>,
}

impl MapRead {
    /// Starts reading map `name` from `path`, its grids made with the material definitions
    /// `defs` (`None` on the web, or when no thread could be made).
    pub(super) fn start(name: &str, path: std::path::PathBuf, defs: Vec<MaterialDef>) -> Option<MapRead> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let read = move || {
                crate::map::io::load(&path).map(|m| {
                    let grids = TileGrids::of(&m, &defs);
                    (m, grids)
                })
            };
            let thread = std::thread::Builder::new().name("rustpg-map-read".into()).spawn(read).ok()?;
            Some(MapRead { name: name.to_string(), thread })
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (name, path, defs);
            None
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether the thread is done, so [`take`](Self::take) won't wait.
    pub(super) fn done(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.thread.is_finished();
        #[cfg(target_arch = "wasm32")]
        true
    }

    /// The map read and its grids (waiting for the thread when it isn't done), the map named as
    /// `Project::load_map` names it.
    pub(super) fn take(self) -> Result<(Map, TileGrids)> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (mut m, grids) = self.thread.join().map_err(|_| anyhow::anyhow!("reading the map '{}' stopped", self.name))??;
            m.name = self.name;
            Ok((m, grids))
        }
        #[cfg(target_arch = "wasm32")]
        unreachable!("no map is read beside the frame on the web")
    }
}
