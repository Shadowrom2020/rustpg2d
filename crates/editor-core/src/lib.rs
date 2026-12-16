//! The editor without its UI (`Documentation/architecture.md`, §5): the workspace (a
//! project, its open maps, what changed), undo, the project file. The window (`crates/studio`),
//! the editor script and the agent server work through it.

pub mod doc;
pub mod art;
pub mod assetfiles;
pub mod cleanup;
pub mod commands;
pub mod cutscene;
pub mod defs;
pub mod files;
pub mod graph;
pub mod frame_ops;
pub mod gamesettings;
pub mod fromfile;
pub mod history;
pub mod icons;
pub mod langs;
pub mod library;
pub mod libfilter;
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
pub mod models;
pub mod names;
pub mod package;
pub mod packjob;
pub mod packs;
pub mod interiorcheck;
pub mod pixels;
pub mod plugins;
pub mod problems;
pub mod projectcheck;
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
// (The old SRD 5.1 import, from before the SRD 5.2.1 of 0.42, is a tool run by hand, the `srd_import` example: here for its tests.)
#[cfg(test)]
mod srd_import;
pub mod starter;
pub mod structdoc;
pub mod testsetup;
pub mod timeline;
pub mod tours;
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
