//! What the editor and the toolkit's tasks do with a project's content and the game does not: the
//! asset library and its bundles, packs and their updates, unused assets, exported games. Between
//! `rustpg-engine` (the definitions, the project and the game itself, which knows nothing of this
//! crate) and `rustpg-editor-core`; `xtask` packages the toolkit with it, without the editor.
//!
//! What stays in the engine although only the editor calls all of it: `refactor.rs` (its walk over
//! every reference is also how a definition says what it refers to, `Def::refs`, and how the game
//! finds the textures nothing but the map draws, `refactor::textures_named`) and `structure.rs`
//! (methods of the engine's own `StructureDef`).

pub mod library;
pub mod macsign;
pub mod packs;
pub mod plugins;
pub mod release;
pub mod starter_pack;
pub mod starter_update;
pub mod unused;
