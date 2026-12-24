//! R(ust)PG engine: tile maps, entities, events, scripting, rendering and the game runtime.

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
pub mod lang;
// Asset library and game export: editor features (zip).
pub mod library;
pub mod macsign;
pub mod map;
pub mod mapdraw;
pub mod model;
pub mod path;
pub mod perf;
pub mod pack;
// Packs (zip): what the editor installs, shares and offers from sources.
pub mod packs;
pub mod paths;
pub mod progression;
pub mod project;
pub mod quest;
pub mod races;
pub mod rooms;
pub mod refactor;
pub mod release;
pub mod render;
pub mod runtime;
#[cfg(feature = "schema")]
pub mod schema;
pub mod script;
pub mod script_api;
pub mod script_refs;
pub mod unused;
pub mod visual;
pub mod worldmaps;
pub mod vehicles;
pub mod settings;
pub mod skills;
pub mod srd;
pub mod starter_pack;
pub mod starter_update;
pub mod state;
pub mod sys;
pub mod structure;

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
/// alive): game exports read it from the file ([`release::runner_build`]), which works for the
/// runners of other platforms too (they can't be run here to ask them).
pub static ENGINE_BUILD_TAG: &str = concat!("rustpg-engine-build:", env!("RUSTPG_ENGINE_BUILD"), ";");
