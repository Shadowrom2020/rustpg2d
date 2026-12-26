//! R(ust)PG engine: tile maps, entities, events, scripting, rendering and the game runtime.

// (Fills example_project before the tests, which read it, are built.)
#[cfg(test)]
use rustpg_checkout_filled as _;

pub mod achievements;
pub mod alignment;
pub mod backgrounds;
pub mod building;
pub mod character;
pub mod classes;
pub mod diseases;
pub mod feats;
pub mod gods;
pub mod audio;
pub mod crafting;
pub mod decks;
pub mod decor;
pub mod defs;
pub mod dialog_codes;
pub mod desktop;
pub mod entity;
pub mod events;
pub mod factions;
pub mod hands;
pub mod fog;
pub mod formation;
pub mod fonts;
pub mod skin;
pub mod menus;
pub mod script_ui;
pub mod pictures;
pub mod plugins;
pub mod screen_fx;
pub mod timers;
pub mod routes;
pub mod common_events;
pub mod animations;
pub mod cutscenes;
pub mod camera;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub mod glibc_compat;
pub mod grid;
pub mod ground;
pub mod hash;
pub mod hooks;
pub mod icon;
pub mod icons;
pub mod imageio;
pub mod inventory;
pub mod item_category;
pub mod keys;
pub mod lang;
pub mod light;
pub mod map;
pub mod mapdraw;
pub mod model;
pub mod path;
pub mod perf;
pub mod pack;
pub mod paths;
pub mod progression;
pub mod project;
pub mod quest;
pub mod races;
pub mod rooms;
pub mod refactor;
pub mod render;
pub mod runtime;
#[cfg(feature = "schema")]
pub mod schema;
pub mod say;
pub mod script;
pub mod script_api;
pub mod script_refs;
pub mod visual;
pub mod worldmaps;
pub mod vehicles;
pub mod settings;
pub mod skills;
pub mod srd;
pub mod state;
pub mod strict;
pub mod sys;
pub mod structure;
pub mod threads;

pub use gfx;

/// Whether a value is its type's default (zero for numbers): `skip_serializing_if = "crate::is_zero"` leaves
/// such a field out of the files.
pub(crate) fn is_zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Fingerprint of the engine sources this binary was built from. The editor compares it
/// with `rustpg-game --engine-build` before a play-test to catch a stale game binary.
pub const ENGINE_BUILD: &str = env!("RUSTPG_ENGINE_BUILD");

/// [`ENGINE_BUILD`] between markers, kept in every game runner binary (`rustpg-game` keeps it
/// alive): game exports read it from the file (`release::runner_build` of `rustpg-content`), which works for the
/// runners of other platforms too (they can't be run here to ask them).
pub static ENGINE_BUILD_TAG: &str = concat!("rustpg-engine-build:", env!("RUSTPG_ENGINE_BUILD"), ";");

/// The build script itself, read by the test below (what it counts for [`ENGINE_BUILD`]).
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build.rs"]
mod build_script;

#[cfg(test)]
mod build_tests {
    /// The fingerprint counts what a game reads and writes its files with: the engine, its built-in `.ron` files and shaders,
    /// `gfx`, and the crates of the formats.
    #[test]
    fn the_fingerprint_counts_what_reads_and_writes() {
        let files: Vec<String> = super::build_script::counted().iter().map(|f| f.to_string_lossy().replace('\\', "/")).collect();
        for f in ["src/lib.rs", "src/map/io.rs", "src/srd/rules.ron", "src/srd/npcs.ron", "lang/de.ron", "../gfx/src/lib.rs", "../gfx/src/texture.rs"] {
            assert!(files.iter().any(|x| x == f), "{f} is counted");
        }
        assert!(files.iter().any(|f| f.starts_with("src/") && f.ends_with(".wgsl")) && files.iter().any(|f| f.starts_with("../gfx/") && f.ends_with(".wgsl")));
        assert!(files.iter().all(|f| !f.contains("tests/")), "a test's files change nothing");
        let crates = super::build_script::format_crate_versions();
        for name in ["ron", "postcard", "lz4_flex", "serde", "glam", "rhai"] {
            assert!(crates.lines().any(|l| l.starts_with(&format!("{name} "))), "{name}: {crates}");
        }
    }
}
