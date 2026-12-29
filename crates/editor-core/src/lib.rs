//! The editor without its UI (`Documentation/architecture.md`, §5): the workspace (a
//! project, its open maps, what changed), undo, the project file. The window (`crates/studio`),
//! the editor script and the agent server work through it.

// (Fills example_project before the tests, which read it, are built.)
#[cfg(test)]
use rustpg_checkout_filled as _;

pub mod doc;
pub mod encounter;
pub mod along;
pub mod art;
pub mod assetfiles;
pub mod balance;
pub mod bonemap;
pub mod carry;
pub mod carryfrom;
pub mod cleanup;
pub mod clipedit;
pub mod commands;
pub mod cutscene;
pub mod defs;
pub mod files;
pub mod filestamp;
pub mod graph;
pub mod frame_ops;
pub mod gamesettings;
pub mod gimbal;
pub mod fromfile;
pub mod history;
pub mod icons;
pub mod kitmade;
pub mod langs;
pub mod library;
pub mod libfilter;
pub mod limbs;
pub mod looks;
pub mod build;
pub mod chardoc;
pub mod bulk;
pub mod events;
pub mod export;
pub mod exportjob;
pub mod manual;
pub mod mapcmds;
pub mod mapedit;
pub mod mapops;
pub mod mcp;
pub mod meta;
pub mod modelcheck;
pub mod modellacks;
pub mod models;
pub mod names;
pub mod package;
pub mod packjob;
pub mod packs;
pub mod partfit;
pub mod interiorcheck;
pub mod pixels;
pub mod playsaves;
pub mod plugins;
pub mod problems;
pub mod projectcheck;
pub mod proportions;
pub mod propmarks;
pub mod quests;
pub mod project_file;
pub mod refs;
pub mod rename;
pub mod repo_mode;
pub mod schema;
pub mod schedulecheck;
pub mod scripts;
pub mod scriptfind;
pub mod search;
pub mod settingsfind;
pub mod starter;
pub mod structdoc;
pub mod testsetup;
pub mod timeline;
pub mod tours;
pub mod unknownfields;
pub mod visualedit;
pub mod workspace;
pub mod words;
pub mod world;
pub mod worldedit;

pub use workspace::{Gpu, Workspace};

/// The agent server's port unless another is chosen.
pub const DEFAULT_PORT: u16 = 7743;

/// Seconds since the program started (for "a moment ago": merged typing, status messages).
pub fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}
