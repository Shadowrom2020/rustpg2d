//! Content definitions edited in the editor and stored as RON in `defs/`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::entity::EntityKind;
use crate::events::{Condition, Trigger};
use crate::inventory::ItemStack;

mod building_styles;
mod buildings;
mod characters;
mod database;
mod items;
mod models;
mod props;
mod shops;
mod textures;

pub use building_styles::*;
pub use buildings::*;
pub use characters::*;
pub use database::*;
pub use items::*;
pub use models::*;
pub use props::*;
pub use shops::*;
pub use textures::*;

/// A light source: a soft circle of light around a tile, prop, character or carried item.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LightSpec {
    /// Radius in tiles.
    #[serde(default = "default_light_radius")]
    pub radius: f32,
    #[serde(default = "default_light_color")]
    pub color: [u8; 3],
    /// 0..1: how strongly it lights its circle.
    #[serde(default = "default_intensity")]
    pub intensity: f32,
    /// Flickers like a flame (torches, campfires).
    #[serde(default)]
    pub flicker: bool,
    /// Where the light sits on the ground, from the place of what carries it: pixels to the
    /// east and to the south (a lantern on a post's arm, a hearth at the back of a kitchen
    /// range). Not set: where the engine puts it (a prop's light north of where it stands by
    /// two thirds of its picture's height, a character's a little north of its feet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f32; 2]>,
}

fn default_light_radius() -> f32 {
    4.0
}
fn default_light_color() -> [u8; 3] {
    [255, 214, 160]
}
fn default_intensity() -> f32 {
    1.0
}

impl Default for LightSpec {
    fn default() -> Self {
        LightSpec { radius: default_light_radius(), color: default_light_color(), intensity: default_intensity(), flicker: false, offset: None }
    }
}

impl LightSpec {
    pub fn new(radius: f32, color: [u8; 3], flicker: bool) -> Self {
        LightSpec { radius, color, intensity: 1.0, flicker, offset: None }
    }
    /// The offset from the place of what carries it: its own, else `lift` pixels to the north
    /// (the engine's rule for that kind of thing).
    pub fn offset_or(&self, lift: f32) -> [f32; 2] {
        self.offset.unwrap_or([0.0, -lift])
    }
    /// A flickering warm torch light.
    pub fn torch(radius: f32) -> Self {
        LightSpec::new(radius, [255, 190, 120], true)
    }
}

/// A sound effect or music track (WAV or OGG).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SoundDef {
    pub id: String,
    /// Path relative to the project root.
    pub file: String,
    #[serde(default = "full_volume")]
    pub volume: f32,
    /// What it sounds like, for players who can't hear it ("Door creaks", "Dog barks"): shown
    /// when it plays with *Captions* on (Options › Accessibility); for music the track's name.
    /// Translated like dialogs. Empty = no caption (footsteps, UI blips).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub caption: String,
    /// Where its loop starts, seconds into the file, when it loops (music, ambience): what comes
    /// before plays once, as an intro. 0 = the start.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub loop_from: f32,
    /// Where its loop ends and goes back to *Loop from*, seconds into the file. 0 = the end.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub loop_to: f32,
}

impl SoundDef {
    /// The part a loop of it repeats, as the mixer takes it: from, and to (None = the end).
    pub fn loop_region(&self) -> (f64, Option<f64>) {
        let from = self.loop_from.max(0.0) as f64;
        (from, (self.loop_to > self.loop_from && self.loop_to > 0.0).then_some(self.loop_to as f64))
    }
}

fn full_volume() -> f32 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Default` is what a file entry with only the required fields loads as (so tests and the
    /// editor can write `..Default::default()`), and `fresh` is the editor's "+ New" value.
    #[test]
    fn defaults_match_the_file_format() {
        let s: TextureDef = ron::from_str(r#"(id: "s", image: "textures/s.png", frame_w: 32, frame_h: 32)"#).unwrap();
        assert_eq!(s, TextureDef::new("s", "textures/s.png", 32, 32));
        assert_eq!(s, TextureDef { id: "s".into(), image: "textures/s.png".into(), ..Default::default() });
        let i: ItemDef = ron::from_str(r#"(id: "i", name: "I", icon: "icons/items/s_1.png")"#).unwrap();
        assert_eq!(i, ItemDef { id: "i".into(), name: "I".into(), icon: "icons/items/s_1.png".into(), ..Default::default() });
        assert_eq!(i.max_stack, crate::inventory::DEFAULT_STACK);
        let p: PropDef = ron::from_str(r#"(id: "p", name: "P", texture: (texture: "s", frame: 2))"#).unwrap();
        assert_eq!(p, PropDef { id: "p".into(), name: "P".into(), texture: TextureRef::new("s", 2), ..Default::default() });
        assert!(!p.solid && p.hitbox == [24.0, 16.0] && p.default_state == "default");
        // A picture stands on the prop's place unless it is moved (mirrored with the picture),
        // and only a moved one is written.
        assert_eq!(p.picture_feet([100.0, 50.0], true), [100.0, 50.0]);
        assert!(!ron::to_string(&p).unwrap().contains("picture_offset"));
        // Scenery unless it says it is a thing to use; only a thing to use says so.
        assert!(!p.interactive && !ron::to_string(&p).unwrap().contains("interactive"));
        let sign: PropDef = ron::from_str(r#"(id: "sign", name: "Sign", texture: (texture: "s", frame: 0), interactive: true)"#).unwrap();
        assert!(sign.interactive);
        let moved = PropDef { picture_offset: [3.0, -2.0], ..p.clone() };
        assert_eq!((moved.picture_feet([100.0, 50.0], false), moved.picture_feet([100.0, 50.0], true)), ([103.0, 48.0], [97.0, 48.0]));
        assert_eq!(ron::from_str::<PropDef>(&ron::to_string(&moved).unwrap()).unwrap(), moved);
        let c: CharacterDef = ron::from_str(r#"(id: "c", name: "C")"#).unwrap();
        assert_eq!(c, CharacterDef { id: "c".into(), name: "C".into(), ..Default::default() });
        assert!(c.speed == 120.0 && c.behavior == Behavior::Static && c.hitbox == [24.0, 16.0]);
        // The editor's new definitions.
        let p = PropDef::fresh("x");
        assert!(p.solid && p.hitbox == [28.0, 16.0] && p.name == "New prop" && p.id == "x");
        assert_eq!((ItemDef::fresh("x").name.as_str(), CharacterDef::fresh("x").name.as_str()), ("New item", "New character"));
        assert_eq!(TextureDef::fresh("x").image.as_str(), "textures/new.png");
    }
}
