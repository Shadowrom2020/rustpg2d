//! Content definitions edited in the editor and stored as RON in `defs/`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::entity::EntityKind;
use crate::events::{Condition, Trigger};
use crate::inventory::ItemStack;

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

impl ItemDef {
    /// The equipment slot this item goes into, if it can be equipped.
    /// The +N bonus of a magic weapon, ammunition, armor or shield (0 = none).
    pub fn magic_bonus(&self) -> i32 {
        self.magic.as_ref().map_or(0, |m| m.bonus)
    }

    /// Whether it needs attunement to work.
    pub fn needs_attunement(&self) -> bool {
        self.magic.as_ref().is_some_and(|m| m.attunement)
    }

    /// Its charges, or a plain item's uses (0 = none).
    pub fn max_charges(&self) -> u32 {
        self.magic.as_ref().map_or(0, |m| m.charges).max(self.uses)
    }

    pub fn equip_slot(&self) -> Option<EquipSlot> {
        if !self.tool.is_empty() {
            Some(EquipSlot::Tool)
        } else if self.weapon.is_some() {
            Some(EquipSlot::Weapon)
        } else {
            self.armor.as_ref().map(|a| a.slot)
        }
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

/// The largest [`TextureDef::scale`]: pictures at 8 image pixels per world pixel (the look study).
pub const SHEET_SCALE_MAX: u32 = 8;

/// A texture: a picture file of the project that the engine draws. Cut into several equally
/// sized frames (an effect's animation, emotions, a skin's parts, variants) it is a sprite sheet;
/// a texture of one frame is drawn whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TextureDef {
    pub id: String,
    pub image: String,
    /// Frame size in image pixels.
    pub frame_w: u32,
    pub frame_h: u32,
    /// Image pixels per world pixel (1 to 8: 1 = a pixel per world pixel; 8 = the painted
    /// pictures of the new look, a tile's 32 world pixels painted 256 pixels wide). Positions,
    /// hitboxes and tiles stay in world pixels.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: u32,
    /// What the texture is for (emotion icons over heads, or anything else).
    #[serde(default, skip_serializing_if = "TextureKind::is_texture")]
    pub kind: TextureKind,
    /// Named frame ranges of a sprite sheet (animations, e.g. a walk's frames): offered by the *Effect* /
    /// *Fly* actions and the `tag` option of `effect()` / `fly()`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<FrameTag>,
}

/// A named animation of a sprite sheet: frames `first..=last` at `fps`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrameTag {
    pub name: String,
    pub first: u32,
    pub last: u32,
    pub fps: f32,
}

/// The serde defaults for the optional fields; `frame_w` / `frame_h` (required in files) are one
/// tile. The editor's "+ New" value is [`TextureDef::fresh`].
impl Default for TextureDef {
    fn default() -> Self {
        TextureDef { id: String::new(), image: String::new(), frame_w: crate::project::TILE_SIZE, frame_h: crate::project::TILE_SIZE, scale: 1, kind: TextureKind::Texture, tags: Vec::new() }
    }
}

impl TextureDef {
    pub fn new(id: &str, image: &str, frame_w: u32, frame_h: u32) -> Self {
        TextureDef { id: id.into(), image: image.into(), frame_w, frame_h, ..Default::default() }
    }

    /// A new texture as the editor creates it (one-tile frames).
    pub fn fresh(id: &str) -> Self {
        Self::new(id, "textures/new.png", crate::project::TILE_SIZE, crate::project::TILE_SIZE)
    }
    /// "goblin_scout" -> "Goblin scout": the id as a label, for pickers.
    pub fn label(&self) -> String {
        let s = self.id.replace('_', " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

/// A part of a model that can take another colour: the art's own `shades` of it (exact colours,
/// darkest to lightest or in any order) are replaced by the chosen colour, each as much darker or
/// lighter as it was than the feature's middle shade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ColorFeature {
    /// "skin", "hair", "clothing"...: characters and the creator name the feature.
    pub name: String,
    pub shades: Vec<[u8; 3]>,
    /// The colours offered (the character creator's swatches; empty = the editor offers any).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<[u8; 3]>,
    /// The colour the feature takes when a look chose none (the creator's *As drawn*, characters
    /// without colours); None = the art's own shades. For art whose own colours don't suit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<[u8; 3]>,
    /// A picture of the project laid out like the model's texture (`models/hero_skin.png`), for
    /// painted textures whose colours aren't a few exact shades: its red channel says how much of
    /// each texel belongs to the feature (white all of it, black none). The chosen colour then tints
    /// those texels instead of replacing shades: each is made as much lighter or darker than the
    /// chosen colour as it was than the masked part's average, so the painted light, shade and
    /// detail stay (skin tones on a painted body). *Shades* may be empty then. Empty: no mask.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mask: String,
}

impl ColorFeature {
    /// "hair_colour" -> "Hair colour": the creator's row label (translatable content).
    pub fn label(&self) -> String {
        let s = self.name.replace('_', " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

/// Role of a texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TextureKind {
    /// Anything else: props, effects, skins, pictures.
    #[default]
    Texture,
    /// Emotion icons shown over characters' heads: every tag (named frame range) is an emotion
    /// (`emote(target, "joy")`, the *Show emotion* action).
    Emotions,
}

impl TextureKind {
    pub const ALL: [TextureKind; 2] = [TextureKind::Texture, TextureKind::Emotions];
    pub fn label(self) -> &'static str {
        match self {
            TextureKind::Texture => "Texture",
            TextureKind::Emotions => "Emotions (icons over heads)",
        }
    }
    fn is_texture(&self) -> bool {
        *self == TextureKind::Texture
    }
}

/// Look of a character: its 3D model (`ModelDef`; "" = the built-in mannequin) and the colours chosen for the colour features (feature name -> colour; a feature not listed
/// keeps the art's colours).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Appearance {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, [u8; 3]>,
    /// The character's size in percent of its model (0 = 100), times its race's size: the drawn
    /// figure, what it holds and its hitbox. Set on the character definition (*Size*); placed
    /// characters and the player (the player character's definition) take it from there.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub size: u16,
    /// Pieces chosen for this look: slot -> a piece's style or model id ([`NO_PART`] = none).
    /// A slot not listed keeps the body's own piece.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, String>,
}

impl Appearance {
    /// The size as a factor (1 = as the model is).
    pub fn scale(&self) -> f32 {
        if self.size == 0 { 1.0 } else { (self.size as f32 / 100.0).clamp(0.25, 4.0) }
    }

    /// Whether it shows anything: a model.
    pub fn has_look(&self) -> bool {
        !self.model.is_empty()
    }
}

/// A held item's 3D model: a `.glb` under `models/`, where the hand holds it, which way its
/// handle runs and which side is its front (the model's own units and axes), how it is held and
/// how long it is in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ItemModel {
    pub file: String,
    /// The hold point.
    #[serde(default)]
    pub grip: [f32; 3],
    /// The direction from the hold point toward the business end (the blade, the head; a
    /// lantern's body, a shield's top): it lies on the hand's grip axis (see [`HoldStyle`]).
    #[serde(default = "item_axis")]
    pub axis: [f32; 3],
    /// Length of the whole model in world pixels (a sword about 22, a spear 50).
    #[serde(default = "item_size")]
    pub size: f32,
    /// Its front, across the handle: the edge of a blade, the head of an axe or pickaxe, a bow's
    /// back, a shield's face. It points where the hand's knuckles do (a shield: away from the
    /// body). Zero: the wider side across the handle ([`crate::model::auto_front`]).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub front: [f32; 3],
    /// How it is held.
    #[serde(default, skip_serializing_if = "HoldStyle::is_grip")]
    pub hold: HoldStyle,
}

/// How a held item model sits in the hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum HoldStyle {
    /// In the fist, its handle along the grip axis and its front where the knuckles point
    /// (swords, axes, tools, bows; two-handed: along the line through both fists).
    #[default]
    Grip,
    /// Held up at the hand, its handle pointing up whatever the arm does (torches, staffs).
    Upright,
    /// Hanging from the hand, its handle above it (lanterns, buckets).
    Hang,
    /// On the forearm, its face turned away from the body and its top up (shields).
    Strap,
    /// On the back, against the upper back, its top up and its front facing away from the body
    /// (backpacks): not in a hand.
    Back,
}

impl HoldStyle {
    pub const ALL: [HoldStyle; 5] = [HoldStyle::Grip, HoldStyle::Upright, HoldStyle::Hang, HoldStyle::Strap, HoldStyle::Back];
    fn is_grip(&self) -> bool {
        *self == HoldStyle::Grip
    }
    pub fn label(self) -> &'static str {
        match self {
            HoldStyle::Grip => "Grip",
            HoldStyle::Upright => "Upright",
            HoldStyle::Hang => "Hang",
            HoldStyle::Strap => "Strap",
            HoldStyle::Back => "On the back",
        }
    }
}

fn item_axis() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}
fn item_size() -> f32 {
    22.0
}

impl ItemModel {
    pub fn new(file: &str) -> ItemModel {
        ItemModel { file: file.into(), grip: [0.0; 3], axis: item_axis(), size: item_size(), front: [0.0; 3], hold: HoldStyle::Grip }
    }
}

/// A 3D character model (`defs/models.ron`): a rigged `.glb` under `models/`, more files with clips
/// of the same rig, the clip each animation plays, its standing height and its colour features
/// (shades of its texture).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ModelDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The model file (`models/hero.glb`).
    pub file: String,
    /// More `.glb` files whose clips the model plays (Meshy writes animations as separate files).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clip_files: Vec<String>,
    /// Clip files rigged on another model (same bone names): they are fitted to this model's
    /// bones when it loads (`Model::add_clips_retargeted`), so one file serves many models.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_clips: Vec<String>,
    /// A picture of the project (PNG or JPEG, `models/textures/…`) drawn on the model in place of
    /// the texture its file names: models painted alike (an outfit in each build of a body) share
    /// one picture instead of each file carrying a copy. Empty: the texture in the model's file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture: String,
    /// Standing height in world pixels (a person: 40, two tiles is 64).
    #[serde(default = "model_height")]
    pub height: f32,
    /// Animation name ("walk", "idle", "attack", "hurt", "sit", "fish"...) -> clip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<ClipMap>,
    /// Colour features of its texture (as a figure sheet's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<ColorFeature>,
    /// Offered by the character creator; to female players.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub playable: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub female: bool,
    /// An unrigged model (an animal, a monster) animated by a rig template: another model's
    /// skeleton fitted to it, and that model's clips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<RigFit>,
    /// The standing figure's height in the model's own units when its file holds only a piece
    /// of the figure (a body whose clothes are pieces); 0 = the mesh's own height.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub stand: f32,
    /// A piece of other models (hair, an outfit, a helmet), drawn on a body with the body's pose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<ModelPart>,
    /// A body's own pieces (model ids): what it wears unless a look or its equipment says otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
    /// A build of the body by its bones: each listed bone's flesh made wider or narrower across
    /// the bone, the joints where they were (so every clip fits as it is). A slim or a sturdy build
    /// is then a model of its own on the same file. The pieces worn on it (outfits, cloaks) follow.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bone_scales: Vec<BoneScale>,
    /// Where the hands hold things, in parts of the standing height: how far past the wrist along
    /// the forearm's line, then how far toward the palm (a closed fist's hole lies in front of the
    /// palm). None: 0.041 along the forearm, on its line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grip: Option<[f32; 2]>,
    /// How big what its hands hold is drawn, against the item's own length (items are sized for a
    /// grown human): less for small folk (a halfling's or a gnome's sword 0.7 of a human's), 1 for
    /// most. Weapons at the hip and a backpack follow it too.
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub held_scale: f32,
    /// Cloth that sways (a cloak, a long skirt; later hair, a tail, a banner): the model's bones
    /// named `Sway…` hang in chains from a bone of the body and are not posed by the clip but swing
    /// each frame as the figure moves, turns and stops, pulled by gravity and kept out of the body
    /// by its colliders. These are its numbers. None: such bones stay where they were built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sway: Option<Sway>,
}

/// How a model's sway chains swing ([`ModelDef::sway`]). The chains are found in the model file by
/// their bones' names: every bone whose name starts with `Sway` belongs to one; a chain hangs from
/// the first such bone whose parent is a bone of the body (the fastening, which moves with the
/// body) down through its children. Chains side by side are joined in the order of their names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Sway {
    /// How strongly the cloth keeps the shape it was built in, against the body's own turning
    /// (0: it hangs limp from its fastening; 1: stiff as a board). A cloak about 0.1, a skirt 0.2.
    #[serde(default = "sway_stiffness")]
    pub stiffness: f32,
    /// How much of its swing it loses each second (0: it swings on and on; 1: it stops at once).
    #[serde(default = "sway_damping")]
    pub damping: f32,
    /// How strongly gravity pulls it (1: as hard as a falling stone; less: lighter, floating
    /// cloth).
    #[serde(default = "one_f32")]
    pub gravity: f32,
    /// How far it keeps off the body's colliders and the ground: its thickness, in parts of the
    /// standing height (0.01 is about 2 cm on a person).
    #[serde(default = "sway_radius")]
    pub radius: f32,
    /// How firmly chains side by side keep their distance (0: each swings on its own and the cloth
    /// between them may stretch; 1: they stay as far apart as they were built).
    #[serde(default = "sway_across")]
    pub across: f32,
    /// The chains go all round (a skirt): the last one is joined to the first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// What it can't go through: round shapes along bones of the body (the thighs, the shins, the
    /// arms, the torso). The ground is always one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colliders: Vec<SwayCollider>,
}

impl Default for Sway {
    fn default() -> Self {
        Sway { stiffness: sway_stiffness(), damping: sway_damping(), gravity: 1.0, radius: sway_radius(), across: sway_across(), closed: false, colliders: Vec::new() }
    }
}

fn sway_stiffness() -> f32 {
    0.1
}
fn sway_damping() -> f32 {
    0.9
}
fn sway_radius() -> f32 {
    0.01
}
fn sway_across() -> f32 {
    0.5
}

/// A collider of the body that swaying cloth keeps out of ([`Sway::colliders`]): a rounded rod
/// along a bone, from its joint to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SwayCollider {
    /// The bone of the body it lies along (`LeftUpLeg`, `Spine01`; upper or lower case alike).
    pub bone: String,
    /// The bone where it ends (its joint); empty: the bone's first child (a thigh's ends at the
    /// knee).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// How thick it is round the bone's line, in parts of the standing height (a thigh about
    /// 0.05).
    #[serde(default = "collider_radius")]
    pub radius: f32,
}

fn collider_radius() -> f32 {
    0.05
}

/// How a build widens one bone ([`ModelDef::bone_scales`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BoneScale {
    /// The bone's name in the model's skeleton (`Spine01`, `LeftArm`; upper or lower case alike).
    pub bone: String,
    /// Times the width across the bone: sideways at rest (for a bone that runs sideways, an arm,
    /// up and down). 1 = as built.
    #[serde(default = "one_f32")]
    pub width: f32,
    /// Times the depth across the bone: front to back at rest. 1 = as built.
    #[serde(default = "one_f32")]
    pub depth: f32,
}

fn one_f32() -> f32 {
    1.0
}

fn is_one_f32(v: &f32) -> bool {
    *v == 1.0
}

/// What makes a model a piece ([`ModelDef::part`]): its bones are the body's (matched by name),
/// so it moves with every clip the body plays.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ModelPart {
    /// Where it goes ("outfit", "hair", "beard", "headwear", "cloak", "ears", "tail"…): a figure
    /// has one piece per slot.
    pub slot: String,
    /// What it is across bodies ("leather_armor", "ponytail"): an item's [`ItemDef::wear`] and a
    /// look's choice name the style, each body has its own piece of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// The bodies (model ids) it fits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fits: Vec<String>,
    /// Slots it hides while worn (a helmet hides the hair).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hides: Vec<String>,
    /// Offered by the character creator.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offer: bool,
}

impl ModelPart {
    /// What players read for a piece ("hair_ponytail" in slot "hair" -> "Ponytail"): the style
    /// without its slot, as a label (translatable content).
    pub fn label(&self) -> String {
        let s = self.style.strip_prefix(&format!("{}_", self.slot)).unwrap_or(&self.style).replace('_', " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

/// The slots whose pieces the character creator lets the player choose, in its order.
pub const CHOSEN_SLOTS: [&str; 2] = ["hair", "beard"];
/// A look's choice of no piece in a slot.
pub const NO_PART: &str = "-";

/// A rig template fitted to an unrigged model ([`crate::model::Model::fit_rig`]): the template's
/// skeleton is stretched over the model's bounds, then single joints are moved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RigFit {
    /// The rigged model (an id) whose skeleton and clips it takes.
    pub template: String,
    /// Turns the model about the up axis first (degrees), so it faces the front (+Z, toward the
    /// viewer) like the template.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub turn: f32,
    /// Joints moved after the fit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<JointNudge>,
}

/// A joint of a fitted rig template moved by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct JointNudge {
    /// The joint's name in the template.
    pub joint: String,
    /// How far, in parts of the model's height (x right, y up, z front).
    pub offset: [f32; 3],
}

fn model_height() -> f32 {
    40.0
}

/// The clip an animation of a model plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ClipMap {
    /// "walk", "idle", "attack", "hurt" or an extra ("sit", "sleep", "fish", "hammer", "farm"…).
    pub anim: String,
    /// The clip's name in the model's files.
    pub clip: String,
    /// Frames per second it is drawn with (stepped, like pixel animation).
    #[serde(default = "clip_fps")]
    pub fps: f32,
    /// Attacks: where in the clip (0..1) the blow lands, a shot is loosed or a block is up; None =
    /// [`DEFAULT_HIT`]. The attack plays up to it during the wind-up and on from it in the swing.
    /// Work (an activity's clip): where the stroke lands, when its sparks, chips or dust fly from
    /// the tool's head (None: at the clip's start).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit: Option<f32>,
}

/// Where a clip's blow lands when its [`ClipMap::hit`] isn't set (fraction of the clip).
pub const DEFAULT_HIT: f32 = 0.42;

impl ClipMap {
    /// [`ClipMap::hit`], else [`DEFAULT_HIT`], kept inside the clip.
    pub fn hit_point(&self) -> f32 {
        self.hit.unwrap_or(DEFAULT_HIT).clamp(0.05, 0.95)
    }
}

fn clip_fps() -> f32 {
    12.0
}

impl ModelDef {
    pub fn new(id: &str, file: &str) -> ModelDef {
        ModelDef { id: id.into(), name: String::new(), file: file.into(), clip_files: Vec::new(), shared_clips: Vec::new(), texture: String::new(), height: model_height(), clips: Vec::new(), features: Vec::new(), playable: false, female: false, rig: None, stand: 0.0, part: None, parts: Vec::new(), bone_scales: Vec::new(), grip: None, held_scale: 1.0, sway: None }
    }

    /// Every clip file it reads: its own and the shared ones.
    pub fn clip_paths(&self) -> impl Iterator<Item = &String> {
        self.clip_files.iter().chain(self.shared_clips.iter())
    }

    /// The pictures its colour features' masks name (`ColorFeature::mask`; the empty ones left out).
    pub fn mask_paths(&self) -> impl Iterator<Item = &String> {
        self.features.iter().map(|f| &f.mask).filter(|m| !m.is_empty())
    }

    /// Every file of the project it reads: its model file, its clip files, its texture and its
    /// masks (what travels with it to and from the library, what a check looks for).
    pub fn files(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.file).chain(self.clip_paths()).chain(std::iter::once(&self.texture).filter(|t| !t.is_empty())).chain(self.mask_paths())
    }

    /// The file names of [`ModelDef::files`], to change (a file renamed on its way into a project).
    pub fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        std::iter::once(&mut self.file)
            .chain(self.clip_files.iter_mut())
            .chain(self.shared_clips.iter_mut())
            .chain(std::iter::once(&mut self.texture).filter(|t| !t.is_empty()))
            .chain(self.features.iter_mut().map(|f| &mut f.mask).filter(|m| !m.is_empty()))
    }

    /// The clip of animation `anim`.
    pub fn clip_of(&self, anim: &str) -> Option<&ClipMap> {
        self.clips.iter().find(|c| c.anim == anim)
    }

    /// The template's nudges as (joint, offset).
    pub fn nudges(&self) -> Vec<(String, [f32; 3])> {
        self.rig.as_ref().map_or_else(Vec::new, |r| r.joints.iter().map(|j| (j.joint.clone(), j.offset)).collect())
    }

    pub fn label(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }

    pub fn feature(&self, name: &str) -> Option<&ColorFeature> {
        self.features.iter().find(|f| f.name == name)
    }
}

/// A picture drawn from a texture: a block of `w × h` frames (cells) of it, starting at `frame`
/// (its top-left cell; a texture of one frame: frame 0, drawn whole). A block of several cells of
/// a sprite sheet makes a prop bigger than one frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TextureRef {
    /// The texture's id.
    pub texture: String,
    pub frame: u32,
    /// Width in cells (0 or 1 = single cell).
    #[serde(default = "one_cell", skip_serializing_if = "is_one")]
    pub w: u32,
    /// Height in cells.
    #[serde(default = "one_cell", skip_serializing_if = "is_one")]
    pub h: u32,
}

impl TextureRef {
    /// No texture chosen.
    pub fn is_empty(&self) -> bool {
        self.texture.is_empty()
    }
}

fn one_cell() -> u32 {
    1
}
fn is_one(v: &u32) -> bool {
    *v <= 1
}

impl TextureRef {
    pub fn new(texture: &str, frame: u32) -> Self {
        TextureRef { texture: texture.into(), frame, w: 1, h: 1 }
    }
    /// A `w × h` cell block.
    pub fn block(texture: &str, frame: u32, w: u32, h: u32) -> Self {
        TextureRef { texture: texture.into(), frame, w, h }
    }
    /// Size in cells, at least 1×1.
    pub fn cells(&self) -> (u32, u32) {
        (self.w.max(1), self.h.max(1))
    }
}

/// Makes an item a weapon.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Weapon {
    /// The SRD damage dice of a hit ("1d8"; the wielder's ability modifier is added; empty = 1d4,
    /// an improvised weapon's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// Shoots projectiles instead of swinging.
    #[serde(default)]
    pub ranged: Option<Ranged>,
    /// A long weapon (spears, staffs, polearms): characters carry it in both hands while the left
    /// one is free, never at the hip, and thrust with it. Only the look: the *Reach* property is
    /// what reaches 10 ft. (Files before 0.42 said `reach` in tiles: above 1.4 reads as long.)
    #[serde(default, alias = "reach", deserialize_with = "long_or_reach", skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub long: bool,
    /// A condition (and / or ongoing damage) for whoever the weapon hits (melee or projectile);
    /// until 0.27 a status effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<crate::srd::ConditionSpec>,
    /// What its hits do: slashing, piercing, fire… (`None` = untyped: no resistance applies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<crate::srd::DamageType>,
    /// The SRD's category: simple or martial (proficiency); `None` = none, as a character's own
    /// weapon (always proficient).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<WeaponCategory>,
    /// The SRD's weapon properties.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<WeaponProperty>,
    /// Versatile: the dice with both hands ("1d10").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub versatile: String,
    /// Thrown: the normal and long range in feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrown_ft: Option<(u32, u32)>,
    /// An animation (`defs/animations.ron`) played on whoever a hit of it lands on (turn-based
    /// fights; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hit_anim: String,
    /// Its mastery property (SRD 5.2.1): what a hit or a miss of it does besides damage, for a
    /// wielder whose Weapon Mastery covers this kind of weapon (`None` = none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastery: Option<Mastery>,
}

/// A weapon's mastery property (SRD 5.2.1, *Mastery Properties*): usable only by a character
/// whose Weapon Mastery feature covers the kind of weapon. New variants are appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Mastery {
    /// A melee hit: one more attack roll against a second creature within 5 ft of the first and
    /// within reach; its damage without the ability modifier (unless negative). Once a turn.
    Cleave,
    /// A miss still deals damage equal to the attack's ability modifier, of the weapon's type.
    Graze,
    /// The extra attack of the *Light* property is part of the Attack action instead of a bonus
    /// action, once a turn.
    Nick,
    /// A hit pushes a Large or smaller creature up to 10 ft straight away.
    Push,
    /// A hit gives the creature disadvantage on its next attack roll before the wielder's next turn.
    Sap,
    /// A hit that deals damage takes 10 ft off the creature's speed until the wielder's next turn
    /// (not more than 10 ft however often it is hit).
    Slow,
    /// A hit forces a Constitution saving throw (DC 8 + the attack's ability modifier + the
    /// proficiency bonus) or the creature is knocked prone.
    Topple,
    /// A hit that deals damage gives advantage on the wielder's next attack roll against that
    /// creature before the end of its next turn.
    Vex,
}

impl Mastery {
    pub const ALL: [Mastery; 8] = [Mastery::Cleave, Mastery::Graze, Mastery::Nick, Mastery::Push, Mastery::Sap, Mastery::Slow, Mastery::Topple, Mastery::Vex];

    /// Its name (English: translated where shown).
    pub fn label(self) -> &'static str {
        match self {
            Mastery::Cleave => "Cleave",
            Mastery::Graze => "Graze",
            Mastery::Nick => "Nick",
            Mastery::Push => "Push",
            Mastery::Sap => "Sap",
            Mastery::Slow => "Slow",
            Mastery::Topple => "Topple",
            Mastery::Vex => "Vex",
        }
    }

    /// Its id (`cleave`), as autoplay and status say it.
    pub fn id(self) -> String {
        self.label().to_ascii_lowercase()
    }

    pub fn parse(s: &str) -> Option<Mastery> {
        Mastery::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(s.trim()))
    }
}

/// A weapon's SRD category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WeaponCategory {
    Simple,
    Martial,
}

/// The SRD's weapon properties. New variants are appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WeaponProperty {
    /// Shoots its ammunition (`Ranged::ammo`).
    Ammunition,
    /// Attacks with STR or DEX, the better.
    Finesse,
    /// Disadvantage on its attack rolls without Strength 13 (a melee weapon) or Dexterity 13 (a
    /// ranged one).
    Heavy,
    /// Two light weapons make the off-hand attack.
    Light,
    /// One attack with it per action.
    Loading,
    /// 10 ft of reach (2 tiles).
    Reach,
    /// A ranged attack by throwing it (`Weapon::thrown_ft`), with the melee ability.
    Thrown,
    /// Needs both hands.
    TwoHanded,
    /// Its larger die with both hands (`Weapon::versatile`).
    Versatile,
}

impl WeaponProperty {
    pub const ALL: [WeaponProperty; 9] = [
        WeaponProperty::Ammunition,
        WeaponProperty::Finesse,
        WeaponProperty::Heavy,
        WeaponProperty::Light,
        WeaponProperty::Loading,
        WeaponProperty::Reach,
        WeaponProperty::Thrown,
        WeaponProperty::TwoHanded,
        WeaponProperty::Versatile,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WeaponProperty::Ammunition => "Ammunition",
            WeaponProperty::Finesse => "Finesse",
            WeaponProperty::Heavy => "Heavy",
            WeaponProperty::Light => "Light",
            WeaponProperty::Loading => "Loading",
            WeaponProperty::Reach => "Reach",
            WeaponProperty::Thrown => "Thrown",
            WeaponProperty::TwoHanded => "Two-handed",
            WeaponProperty::Versatile => "Versatile",
        }
    }

    /// By the SRD's index (`two-handed`).
    pub fn parse(s: &str) -> Option<WeaponProperty> {
        WeaponProperty::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(s) || p.label().to_ascii_lowercase().replace(' ', "-") == s.to_ascii_lowercase())
    }
}

/// `Weapon::long`: `true` / `false`, or the swing's reach in tiles files before 0.42 wrote as
/// `reach` (above 1.4 = long).
fn long_or_reach<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Long(bool),
        Reach(f64),
    }
    Ok(match Either::deserialize(d)? {
        Either::Long(on) => on,
        Either::Reach(tiles) => tiles > 1.4,
    })
}

impl Weapon {
    pub fn has(&self, p: WeaponProperty) -> bool {
        self.properties.contains(&p)
    }

    /// How far it reaches in fights, in tiles (0 for a ranged weapon): 2 (10 ft) with the *Reach*
    /// property, else 1.
    pub fn reach_tiles(&self) -> i32 {
        match () {
            _ if self.ranged.is_some() => 0,
            _ if self.has(WeaponProperty::Reach) => 2,
            _ => 1,
        }
    }

    /// The damage dice of a hit: `dice`, else an improvised weapon's 1d4.
    pub fn damage_dice(&self) -> String {
        match self.dice.trim() {
            "" => "1d4".into(),
            d => d.to_string(),
        }
    }

    /// How long a swing or a shot of it takes outside fights (the attack's animation, the pause
    /// before the next swing at a tree or a vein), in seconds: by its properties.
    pub fn swing_time(&self) -> f32 {
        match () {
            _ if self.has(WeaponProperty::Loading) => 0.9,
            _ if self.ranged.is_some() => 0.5,
            _ if self.has(WeaponProperty::Heavy) => 0.6,
            _ if self.has(WeaponProperty::Light) => 0.35,
            _ => 0.45,
        }
    }

    /// An unarmed strike (SRD 5.2.1): 1 + the Strength modifier, bludgeoning (a monk's Martial Arts die replaces
    /// the 1).
    pub fn unarmed() -> Self {
        Weapon { damage_type: Some(crate::srd::DamageType::Bludgeoning), ..Weapon::melee("1") }
    }

    /// A melee weapon of these damage dice.
    pub fn melee(dice: &str) -> Self {
        Weapon { dice: dice.into(), ..Default::default() }
    }
    /// A ranged weapon of these damage dice.
    pub fn ranged(dice: &str, ranged: Ranged) -> Self {
        Weapon { ranged: Some(ranged), ..Weapon::melee(dice) }
    }
}

/// Equipment slots of the character sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EquipSlot {
    Head,
    Body,
    Weapon,
    /// Left hand: a shield or a light (not while holding a two-handed weapon).
    Offhand,
    /// Clothing (its defense and speed; the figure's art shows what it wears).
    Clothing,
    /// A tool used for an activity (a fishing rod, later pickaxes, hoes, …): held in the
    /// right hand while it is being used, the weapon otherwise.
    Tool,
    /// On the back: a backpack (its `ItemDef::bag_slots` enlarge the player's inventory).
    Back,
    /// Worn magic items (not drawn on the model): an amulet or necklace.
    Neck,
    /// A cloak or cape.
    Cloak,
    /// A belt.
    Belt,
    /// Boots.
    Feet,
    /// Gloves, gauntlets or bracers.
    Hands,
    /// A ring (the first of two).
    Ring,
    /// The second ring.
    Ring2,
    /// A stack of ammunition (arrows, bolts…): what ranged weapons shoot first.
    Ammo,
}

impl EquipSlot {
    /// Slot by name as scripts write it: "clothing", "head", "body", "weapon", "offhand", "tool",
    /// "back".
    pub fn parse(s: &str) -> Option<EquipSlot> {
        Some(match s.to_ascii_lowercase().as_str() {
            "clothing" | "clothes" | "outfit" => EquipSlot::Clothing,
            "head" | "helmet" => EquipSlot::Head,
            "body" | "armor" => EquipSlot::Body,
            "weapon" | "hand" | "right" => EquipSlot::Weapon,
            "offhand" | "left" | "left hand" | "shield" => EquipSlot::Offhand,
            "tool" => EquipSlot::Tool,
            "back" | "backpack" | "bag" => EquipSlot::Back,
            "neck" | "amulet" | "necklace" => EquipSlot::Neck,
            "cloak" | "cape" => EquipSlot::Cloak,
            "belt" | "waist" => EquipSlot::Belt,
            "feet" | "boots" => EquipSlot::Feet,
            "hands" | "gloves" | "bracers" | "gauntlets" => EquipSlot::Hands,
            "ring" | "ring1" => EquipSlot::Ring,
            "ring2" => EquipSlot::Ring2,
            "ammo" | "ammunition" | "quiver" => EquipSlot::Ammo,
            _ => return None,
        })
    }
    pub const ALL: [EquipSlot; 15] = [
        EquipSlot::Clothing,
        EquipSlot::Head,
        EquipSlot::Body,
        EquipSlot::Weapon,
        EquipSlot::Offhand,
        EquipSlot::Tool,
        EquipSlot::Back,
        EquipSlot::Neck,
        EquipSlot::Cloak,
        EquipSlot::Belt,
        EquipSlot::Feet,
        EquipSlot::Hands,
        EquipSlot::Ring,
        EquipSlot::Ring2,
        EquipSlot::Ammo,
    ];
    /// The slots of worn magic items (rings, amulets, cloaks…): not drawn on the model.
    pub const WORN: [EquipSlot; 7] = [EquipSlot::Neck, EquipSlot::Cloak, EquipSlot::Belt, EquipSlot::Feet, EquipSlot::Hands, EquipSlot::Ring, EquipSlot::Ring2];
    /// A slot of worn magic items.
    pub fn worn(self) -> bool {
        Self::WORN.contains(&self)
    }
    pub fn label(self) -> &'static str {
        match self {
            EquipSlot::Clothing => "Clothing",
            EquipSlot::Head => "Head",
            EquipSlot::Body => "Body",
            EquipSlot::Weapon => "Weapon",
            EquipSlot::Offhand => "Left hand",
            EquipSlot::Tool => "Tool",
            EquipSlot::Back => "Backpack",
            EquipSlot::Neck => "Neck",
            EquipSlot::Cloak => "Cloak",
            EquipSlot::Belt => "Belt",
            EquipSlot::Feet => "Feet",
            EquipSlot::Hands => "Hands",
            EquipSlot::Ring => "Ring",
            EquipSlot::Ring2 => "Second ring",
            EquipSlot::Ammo => "Ammunition",
        }
    }
}

/// Clothing, helmets, body armor and left-hand items (shields, lanterns, torches).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Armor {
    /// `Clothing`, `Head`, `Body`, `Offhand` or `Back` (backpacks).
    pub slot: EquipSlot,
    /// Damage types its wearer resists (half damage): `fire`, `poison`…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<String>,
    /// The SRD's armor category: clothing (no AC), light, medium, heavy or a shield; `None` =
    /// none (no AC: a lantern, a torch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<ArmorCategory>,
    /// Body armor: its armor class (+ DEX up to `dex_max`); a shield: what it adds.
    #[serde(default)]
    pub base_ac: i32,
    /// The DEX modifier it allows at most (`None` = all: light armor; medium 2, heavy 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dex_max: Option<i32>,
    /// The STR it needs, else the wearer is 10 ft slower (heavy armor).
    #[serde(default)]
    pub str_min: i32,
    /// Disadvantage on Stealth checks while worn.
    #[serde(default)]
    pub stealth_disadvantage: bool,
}

/// An armor's SRD category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ArmorCategory {
    /// No armor class: clothes, helmets, backpacks, lights.
    Clothing,
    Light,
    Medium,
    Heavy,
    Shield,
}

impl ArmorCategory {
    pub const ALL: [ArmorCategory; 5] = [ArmorCategory::Clothing, ArmorCategory::Light, ArmorCategory::Medium, ArmorCategory::Heavy, ArmorCategory::Shield];

    pub fn label(self) -> &'static str {
        match self {
            ArmorCategory::Clothing => "Clothing",
            ArmorCategory::Light => "Light armor",
            ArmorCategory::Medium => "Medium armor",
            ArmorCategory::Heavy => "Heavy armor",
            ArmorCategory::Shield => "Shield",
        }
    }

    /// The proficiency it needs (`light-armor`, `shields`; clothing none).
    pub fn proficiency(self) -> Option<&'static str> {
        match self {
            ArmorCategory::Clothing => None,
            ArmorCategory::Light => Some("light-armor"),
            ArmorCategory::Medium => Some("medium-armor"),
            ArmorCategory::Heavy => Some("heavy-armor"),
            ArmorCategory::Shield => Some("shields"),
        }
    }
}

impl Armor {
    /// Armor of a slot with nothing else (clothing).
    pub fn clothing(slot: EquipSlot) -> Armor {
        Armor { slot, resistances: Vec::new(), category: Some(ArmorCategory::Clothing), base_ac: 0, dex_max: None, str_min: 0, stealth_disadvantage: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Ranged {
    /// The shot's picture in flight: a picture file of the project, drawn pointing right and
    /// turned to where it flies (an arrow, a bolt; the example's are in `icons/shots/`). Empty: a
    /// thin line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub projectile: String,
    /// Maximum distance in tiles (turn-based combat: the normal range; farther than it, up to
    /// `long_range`, attacks have disadvantage).
    #[serde(default = "default_range")]
    pub range: f32,
    /// The long range in tiles (0 = twice `range`).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub long_range: f32,
    /// Item consumed per shot ("" = unlimited).
    #[serde(default)]
    pub ammo: String,
}

fn default_range() -> f32 {
    8.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is
    /// `icons/items/<id>.png`). Empty: a plain stand-in is shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Removed from the inventory when used (only if an `on_use` trigger ran).
    #[serde(default)]
    pub consumable: bool,
    /// Triggers (event `UseItem`) run when the item is used without a target.
    #[serde(default)]
    pub on_use: Vec<Trigger>,
    /// Using a weapon item from the inventory equips it.
    #[serde(default)]
    pub weapon: Option<Weapon>,
    /// Helmet / body armor (equipped like weapons).
    #[serde(default)]
    pub armor: Option<Armor>,
    /// How many fit in one inventory slot.
    #[serde(default = "default_max_stack")]
    pub max_stack: u32,
    /// Base trade value (merchants without their own price use it; 0 = worthless).
    #[serde(default)]
    pub value: u32,
    /// Gives light while equipped (e.g. a lantern in the left hand) or lying on the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// Its 3D model, shown in a character's hand (an item without one is held but not shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ItemModel>,
    /// The piece style a 3D model character shows while it wears the item (an armour, a helmet,
    /// a cloak: [`ModelPart::style`]); "" = nothing changes on the figure.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wear: String,
    /// Using the item teaches this spell (scrolls, spell books); "" = none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub teaches: String,
    /// What kind of tool it is ("fishing rod", "pickaxe", …; "" = no tool): tools go into the
    /// Tool slot and are what activities ask for (a fishing spot needs a fishing rod).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tool: String,
    /// Whom a healing item (its *on use* heals) is used on: the player, a companion, or a choice
    /// between them while companions are around.
    #[serde(default, skip_serializing_if = "UseTarget::is_player")]
    pub use_on: UseTarget,
    /// A seed: what grows from it on a farm plot (`PropDef::plot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    /// Food: its *on use* healing gets the player's *Food* skill bonus.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub food: bool,
    /// A backpack (armor in the `Back` slot): this many more inventory slots while the player
    /// wears it.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub bag_slots: u32,
    /// The animations a character plays with it in hand (weapons, shields): names that models map
    /// to clips. Empty ones are estimated from the weapon ([`ItemAnims::estimate`]).
    #[serde(default, skip_serializing_if = "ItemAnims::is_empty")]
    pub anims: ItemAnims,
    /// Furniture: using the item in a home of the player's (`WorldState::homes`) places this prop
    /// on the free tile in front; picking the prop up gives the item back. "" = not furniture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub furniture: String,
    /// An animation (`defs/animations.ron`) played on whoever uses it ("" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub use_anim: String,
    /// The SRD equipment it is (`longsword`, `thieves-tools`, `chain-mail`): proficiency by name,
    /// the tools rules; "" = none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub srd: String,
    /// Its cost in copper pieces (the SRD's; 0 = its `value` in the shop's currency).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub cost_cp: u32,
    /// Its weight in pounds (what the hero carries counts against their carrying capacity).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub weight: f32,
    /// Money: what one is worth in copper pieces (cp 1, sp 10, ep 50, gp 100, pp 1000); 0 = not money.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub coin_cp: u32,
    /// A magic item: rarity, attunement, its +N bonus, effects, charges, spells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic: Option<crate::srd::magic_items::MagicItem>,
    /// Uses of a plain item (a healer's kit's 10), counted like a magic item's charges
    /// (`ItemStack::spent`); 0 = none.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub uses: u32,
    /// A silvered weapon or ammunition: gets through resistances "from nonmagical attacks that
    /// aren't silvered" (a werewolf's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silvered: bool,
    /// A poison (the SRD's): injury and contact ones coat the weapon in hand when used,
    /// ingested and inhaled ones are given by *Expose to poison*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poison: Option<crate::srd::poisons::PoisonDef>,
    /// A quest item: left behind on the ground (in a corpse that went) it stays until taken,
    /// where other loot goes a day later (the project's *Loot on the ground lasts*).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quest: bool,
}

/// Animation names of an item (`ItemDef::anims`); "" = by its kind ([`ItemAnims::estimate`]),
/// and a model without the named clip plays its plain one (`attack`, `idle`, `walk`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ItemAnims {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub attack: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub idle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub walk: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub block: String,
}

/// The standard animation names the editor offers (models map them to clips): attacks, idles,
/// blocks.
pub const STANDARD_ANIMS: [&str; 14] = [
    "attack_1h",
    "attack_2h",
    "attack_thrust",
    "attack_bow",
    "attack_crossbow",
    "attack_cast",
    "attack_unarmed",
    "idle_1h",
    "idle_2h",
    "idle_bow",
    "idle_spear",
    "block_shield",
    "block_weapon",
    "block_2h",
];

impl ItemAnims {
    pub fn is_empty(&self) -> bool {
        self.attack.is_empty() && self.idle.is_empty() && self.walk.is_empty() && self.block.is_empty()
    }

    /// The animations an item has by its kind: a ranged weapon shoots (`attack_crossbow` when its
    /// id or name says crossbow, else `attack_bow`, idling `idle_bow`), a long one thrusts
    /// (`attack_thrust`, `idle_spear`), another two-handed one swings overhead (`attack_2h`,
    /// `idle_2h`, parrying `block_2h`), other weapons slash (`attack_1h`, `idle_1h`,
    /// `block_weapon`); a shield blocks (`block_shield`).
    pub fn estimate(item: &ItemDef) -> ItemAnims {
        let named = |w: &str| item.id.to_lowercase().contains(w) || item.name.to_lowercase().contains(w);
        let (attack, idle, block) = match &item.weapon {
            Some(w) if w.ranged.is_some() => (if named("crossbow") { "attack_crossbow" } else { "attack_bow" }, "idle_bow", ""),
            // (A long weapon thrusts, also a one-handed spear: the SRD's spear is versatile.)
            Some(w) if w.long => ("attack_thrust", "idle_spear", "block_2h"),
            Some(w) if w.has(WeaponProperty::TwoHanded) => ("attack_2h", "idle_2h", "block_2h"),
            Some(_) => ("attack_1h", "idle_1h", "block_weapon"),
            None if item.is_shield() => ("", "", "block_shield"),
            None => ("", "", ""),
        };
        ItemAnims { attack: attack.into(), idle: idle.into(), walk: String::new(), block: block.into() }
    }

    /// The item's own names, the estimated ones filling the empty ones.
    pub fn of(item: &ItemDef) -> ItemAnims {
        let e = Self::estimate(item);
        let a = &item.anims;
        let pick = |own: &String, est: String| if own.is_empty() { est } else { own.clone() };
        ItemAnims { attack: pick(&a.attack, e.attack), idle: pick(&a.idle, e.idle), walk: pick(&a.walk, e.walk), block: pick(&a.block, e.block) }
    }
}

/// The serde defaults (what an entry with only `id`, `name` and `icon` loads as). The editor's
/// "+ New" value is [`ItemDef::fresh`].
impl Default for ItemDef {
    fn default() -> Self {
        ItemDef {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            icon: String::new(),
            consumable: false,
            on_use: vec![],
            weapon: None,
            armor: None,
            max_stack: default_max_stack(),
            value: 0,
            light: None,
            model: None,
            wear: String::new(),
            teaches: String::new(),
            tool: String::new(),
            use_on: UseTarget::default(),
            crop: None,
            food: false,
            bag_slots: 0,
            anims: ItemAnims::default(),
            furniture: String::new(),
            use_anim: String::new(),
            srd: String::new(),
            cost_cp: 0,
            weight: 0.0,
            coin_cp: 0,
            magic: None,
            uses: 0,
            silvered: false,
            poison: None,
            quest: false,
        }
    }
}

impl ItemDef {
    /// How its 3D model is held, how long it is (world pixels) and, when its shape can't tell,
    /// how far along its length it is held, by its kind, for a model of this size (`ext`: its
    /// length, width and thickness, [`crate::model::extents`]): shields on the forearm, lights upright (long ones, torches) or hanging
    /// (lanterns), bows upright at their middle, weapons and tools in the fist; two-handed
    /// weapons about a character's height (40), bows 30, one-handed weapons and tools 24.
    pub fn hold_by_kind(&self, ext: [f32; 3]) -> (HoldStyle, f32, Option<f32>) {
        let mut e = ext;
        e.sort_by(|a, b| b.total_cmp(a));
        let long = e[0] > e[1].max(1e-6) * 2.2;
        let offhand = self.armor.as_ref().is_some_and(|a| a.slot == EquipSlot::Offhand);
        if self.armor.as_ref().is_some_and(|a| a.slot == EquipSlot::Back) {
            return (HoldStyle::Back, 16.0, None);
        }
        match &self.weapon {
            _ if offhand && self.light.is_some() => if long { (HoldStyle::Upright, 16.0, None) } else { (HoldStyle::Hang, 12.0, None) },
            _ if offhand => (HoldStyle::Strap, 18.0, None),
            Some(w) if w.ranged.is_some() && e[0] > e[1].max(1e-6) * 1.6 => (HoldStyle::Upright, 30.0, Some(0.5)),
            Some(w) if w.ranged.is_some() => (HoldStyle::Grip, 24.0, None),
            Some(w) if w.has(WeaponProperty::TwoHanded) => (HoldStyle::Grip, 44.0, None),
            _ => (HoldStyle::Grip, 24.0, None),
        }
    }

    /// A new item as the editor creates it.
    pub fn fresh(id: &str) -> Self {
        ItemDef { id: id.into(), name: "New item".into(), ..Default::default() }
    }

    /// Whether it is a shield (armor of the shield category).
    pub fn is_shield(&self) -> bool {
        self.armor.as_ref().is_some_and(|a| a.category == Some(ArmorCategory::Shield))
    }
}

/// What grows from a seed (`ItemDef::crop`): its stages one after another, the last one is the
/// ripe crop, harvested with E for `harvest` (the plot is then empty again).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Crop {
    #[serde(default)]
    pub stages: Vec<CropStage>,
    #[serde(default)]
    pub harvest: Vec<LootEntry>,
}

/// One look of a growing crop and how many in-game hours it lasts (the last, ripe stage's
/// hours don't count).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CropStage {
    pub texture: TextureRef,
    #[serde(default)]
    pub hours: f32,
}

impl Crop {
    /// In-game hours from planting to ripe.
    pub fn grow_hours(&self) -> f32 {
        let n = self.stages.len().saturating_sub(1);
        self.stages[..n].iter().map(|s| s.hours.max(0.0)).sum()
    }

    /// The stage shown `hours` after planting (the last one = ripe); None without stages.
    pub fn stage_at(&self, hours: f64) -> Option<usize> {
        if self.stages.is_empty() {
            return None;
        }
        let mut t = 0.0f64;
        for (k, s) in self.stages.iter().enumerate().take(self.stages.len() - 1) {
            t += s.hours.max(0.0) as f64;
            if hours < t {
                return Some(k);
            }
        }
        Some(self.stages.len() - 1)
    }

    pub fn is_ripe(&self, hours: f64) -> bool {
        self.stage_at(hours) == Some(self.stages.len().saturating_sub(1)) && !self.stages.is_empty()
    }
}

/// Whom a healing item is used on (`ItemDef::use_on`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum UseTarget {
    /// Always the player (as before).
    #[default]
    Player,
    /// Only companions (a salve for the dog).
    Ally,
    /// The player or a companion: with companions on the map the player chooses.
    Choose,
}

impl UseTarget {
    pub const ALL: [UseTarget; 3] = [UseTarget::Player, UseTarget::Ally, UseTarget::Choose];

    fn is_player(&self) -> bool {
        *self == UseTarget::Player
    }

    pub fn label(self) -> &'static str {
        match self {
            UseTarget::Player => "Player",
            UseTarget::Ally => "Companions",
            UseTarget::Choose => "Player or companion",
        }
    }
}

fn default_max_stack() -> u32 {
    crate::inventory::DEFAULT_STACK
}

/// What happens to a prop when its lock is opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OnUnlock {
    /// Stays as it is (containers then simply open).
    Nothing,
    /// The prop disappears (gates, rubble, ...).
    Disappear,
    /// Switches the prop to one of its states (look + whether it blocks movement).
    ToState { state: String },
}

/// A lock that needs a key item, or can be picked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LockSpec {
    /// Item id of the key.
    pub key: String,
    /// The key is used up when unlocking.
    #[serde(default = "yes")]
    pub consume_key: bool,
    #[serde(default = "on_unlock_default")]
    pub on_unlock: OnUnlock,
    /// Shown without the key ("" = "It's locked. You need <key name>.").
    #[serde(default)]
    pub locked_text: String,
    /// Shown when unlocking ("" = "Unlocked with <key name>.").
    #[serde(default)]
    pub unlock_text: String,
    /// Once open, the player can lock it again if they have the key (without a key item:
    /// close it again). Not possible for props that disappear when unlocked.
    #[serde(default)]
    pub relock: bool,
    /// Shown when locking it again ("" = "Locked with <key name>." / "Closed.").
    #[serde(default)]
    pub lock_text: String,
    /// Picking it without the key: a DEX (Thieves' Tools) check against this DC (0 = it can't
    /// be picked).
    #[serde(default)]
    pub pick_dc: u32,
}

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
impl LockSpec {
    /// Whether an opened lock can be locked (closed) again.
    pub fn can_relock(&self) -> bool {
        self.relock && self.on_unlock != OnUnlock::Disappear
    }
}

fn on_unlock_default() -> OnUnlock {
    OnUnlock::Nothing
}

impl Default for LockSpec {
    fn default() -> Self {
        LockSpec {
            key: String::new(),
            consume_key: true,
            on_unlock: OnUnlock::Nothing,
            locked_text: String::new(),
            unlock_text: String::new(),
            pick_dc: 0,
            relock: false,
            lock_text: String::new(),
        }
    }
}

/// A lootable container (chest, barrel, ...): its size, starting contents and lock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ContainerSpec {
    /// How many slots it has. Its starting items take a slot each (more of the same item share
    /// one, up to its stack size); what finds no slot is left out. 0 = one slot.
    pub size: u32,
    /// Starting contents, placed into the slots in order.
    #[serde(default)]
    pub items: Vec<ItemStack>,
    /// All must hold for the container to open.
    #[serde(default)]
    pub conditions: Vec<Condition>,
    /// Message shown when the conditions don't hold.
    #[serde(default)]
    pub locked_text: String,
    /// State the prop switches to the first time it is opened ("" = no change).
    #[serde(default)]
    pub open_state: String,
}

impl Default for ContainerSpec {
    fn default() -> Self {
        ContainerSpec { size: 8, items: vec![], conditions: vec![], locked_text: String::new(), open_state: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PropDef {
    pub id: String,
    pub name: String,
    /// The picture drawn on the map for the default state (named `default_state`): a frame of a
    /// texture. Only for a prop without a 3D model (a painted tree, a rug, a block's faces);
    /// a prop drawn as a model ([`PropDef::model`], a building) names none.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub texture: TextureRef,
    /// A picture of the prop (a PNG of the project, at most 256 x 256 pixels; usually
    /// `icons/props/<id>.png`): what the editor's cards, pickers and the library show of it, and
    /// where a prop is shown as a picture and not on the map. Empty: the editor shows its own
    /// picture of the model (or of its texture).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Whether the default state blocks movement.
    #[serde(default)]
    pub solid: bool,
    /// Name of the default state (the one placed props start in).
    #[serde(default = "default_state_name")]
    pub default_state: String,
    /// Further states (e.g. "open", "destroyed"), each with its own model or texture.
    #[serde(default)]
    pub states: Vec<PropState>,
    /// Collision / interaction box (w, h) in pixels, anchored bottom-center.
    #[serde(default = "default_box")]
    pub hitbox: [f32; 2],
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// Default container for every placed instance (instances can override it).
    #[serde(default)]
    pub container: Option<ContainerSpec>,
    /// Default lock for every placed instance (instances can override it).
    #[serde(default)]
    pub lock: Option<LockSpec>,
    /// Light of the default state (e.g. a lit lamp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// Furniture: where and how a character uses it (sits, lies, stands at it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_spot: Option<UseSpot>,
    /// Work: where a character working at it stands (an activity's *At*: the smith at the anvil,
    /// the baker at the dough table), from its feet, and the way it faces; turned with the copy.
    /// None: the worker stays at its stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_spot: Option<WorkSpot>,
    /// Gathering: hitting it with a tool gives items (ore veins, trees, bushes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gather: Option<Gather>,
    /// A state that changes back after some in-game time (a depleted vein refills).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regrow: Option<Regrow>,
    /// A farm plot: seeds (items with a crop) are planted on it and grow over in-game time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plot: bool,
    /// A low prop (a barrel, a chair, a fence): when solid it stops walking but not shots or
    /// sight. Solid props that aren't low stop both (trees, statues, stalls).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub low: bool,
    /// Difficult terrain where it stands (undergrowth, rubble): moving there costs double in
    /// fights (as scenery or a placed prop's tile).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub difficult: bool,
    /// Lightly obscures where it stands (bushes, tall grass, reeds): fighters there are seen
    /// dimly and can hide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub obscures: bool,
    /// Lies flat on the ground (a rug, a mat, a puddle): drawn under everyone like scenery on
    /// the ground instead of sorted by its feet, and placed as furniture by its picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat: bool,
    /// A door: E opens it (its "open" state) and closes it again (its first state); a lock keeps
    /// it shut until its key or a lockpick opens it, and with the key closing it locks it again.
    /// Characters walking their routes open unlocked doors (and locked ones they carry the key
    /// of) and close them behind them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub door: bool,
    /// A ladder: the player climbs it (characters keep off), placed as scenery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub climb: bool,
    /// A climbable wall or rope rather than a ladder: the Athletics DC to get onto it (0 = no
    /// check). A failed check finds no hold; a hero with a climb speed needs none.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub climb_dc: u32,
    /// The SRD's object statistics: armor class, hit points, a damage threshold, forcing it open,
    /// what breaking does (`None` = it can't be broken or forced).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<crate::srd::objects::ObjectStats>,
    /// A trap on it (a needle in a chest's lock): it springs when the prop is used unless found
    /// and disarmed first (`srd::traps`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<crate::srd::traps::TrapSpec>,
    /// Placed on a grid of this many pixels (16 or 32: wall pieces); 0 = anywhere.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub snap: u16,
    /// A 3D model (a [`ModelDef`] id) shown instead of the picture: rendered from the isometric
    /// angle like the figures and turned with the placed prop. Its origin is the middle of the
    /// footprint (the hitbox) on the ground. States can name their own ([`PropState::model`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Drawn as a block this many world pixels high (walls, counters): its hitbox raised as a box
    /// with its picture on the faces, so a row of them is one wall; blocks in front of the hero
    /// are cut down to a stub ([`crate::render::iso::draw_block`]). 0 = drawn as its picture.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub block: f32,
    /// A building built from its measurements: walls around the hitbox, a roof, doors, windows
    /// and chimneys, turned by the engine into a 3D model ([`crate::building`]) drawn like
    /// [`PropDef::model`] (that one, when set, wins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building: Option<BuildingShape>,
    /// Whether it casts a shadow from the sun and has a soft contact shadow where it stands; off
    /// for a door in its wall, a window's glow and props that are only light.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shadow: bool,
    /// Where its picture stands: pixels to the right and down from the prop's place (the
    /// middle of its hitbox's front edge). 0, 0 puts the middle of the picture's lower edge
    /// there; a picture whose foot is elsewhere (a leaning tree, room painted under a base,
    /// a sign hanging beside its post) is moved until it stands right. Pictures only: a 3D
    /// model stands on the middle of the hitbox.
    #[serde(default, skip_serializing_if = "is_origin")]
    pub picture_offset: [f32; 2],
    /// A counter (a market stall): using it talks to whoever keeps it (stands in, behind or in
    /// front of it), from its front; its own triggers run only when nobody does ("No one is
    /// here."). Props that do nothing themselves act like this anyway.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub counter: bool,
    /// A thing to use (a sign to read, a lever, a notice board): placed on a map it is an
    /// object there straight away, with a name to give and events of its own, instead of
    /// scenery that only stands there. Props with events, states, things in them, a lock or a
    /// spot to sit on are objects anyway.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interactive: bool,
    /// What it is on a map drawn in ink (the map screen and the minimap, when the UI skin has a
    /// map look): a tree, a rock, a well… or nothing. *Auto* decides from the prop: a building,
    /// a door, a wall or fence piece, something cut with an axe (a tree) or mined (a rock), a
    /// bush, furniture; anything else is left off the map.
    #[serde(default, skip_serializing_if = "MapSymbol::is_auto")]
    pub map_symbol: MapSymbol,
    /// Walked on: its top is a floor above the ground (a pier's deck, a bridge, a ramp, a stage).
    /// Whoever stands on its footprint (the hitbox) is drawn standing on that top, and so is
    /// what lies or stands there (dropped things, a barrel, a lantern). Only the drawing goes up:
    /// walking stays on the map's tiles, so the tiles under it must be walkable (over water,
    /// paint them *Walkable* in the collision layer, as the pier and bridge structures do).
    /// Nothing = an ordinary prop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk_on: Option<WalkOn>,
    /// A window: how much daylight it lets into a room on a map lit *Indoors* (0 = none, it is no
    /// window; 1 = a plain window, more for a large or clear one, less for small or coloured panes).
    /// By day the sun through it lies on the floor as the window's shape, moving with the hour and
    /// long and orange at dusk, and the room around it is lit; at night it lets in nothing. Which
    /// side is inside comes from the room it looks into (else from the way it faces). Its own
    /// light (of its states) is not used indoors.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub window: f32,
    /// Sways in the wind (a 3D model outdoors): how far its top moves to and fro, in world pixels
    /// (0 = it stands still; 2 to 4 for a tree, about 2 for reeds). The sway grows with the height
    /// above the ground, so the foot never moves; neighbours sway out of step. A state with a model
    /// of its own (a felled tree's stump) stands still, and nothing sways on a map lit *Indoors*.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub wind: f32,
}

/// A prop's top that is walked on ([`PropDef::walk_on`]): how high it is and its shape along the
/// prop's length (the way it faces).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WalkOn {
    /// How high its top is where it is highest (world pixels above the ground; 12 is about half a
    /// metre, a tile is 32). Make it the height of the model's planks.
    #[serde(default = "deck_height")]
    pub height: f32,
    /// Its shape along its length (the way the prop faces): *Flat* everywhere; a *Ramp* from the
    /// ground at its back up to its height at its front; an *Arch* from the ground at both ends up
    /// to its height in the middle; a *Sag* at its height at both ends, hanging lower in the middle.
    #[serde(default)]
    pub shape: WalkShape,
    /// How far a *Sag* hangs in its middle (world pixels below its height). Other shapes ignore it.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub dip: f32,
    /// The footstep sound on it (a sound id); empty: the ground's under it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub step: String,
}

fn deck_height() -> f32 {
    12.0
}

impl Default for WalkOn {
    fn default() -> Self {
        WalkOn { height: deck_height(), shape: WalkShape::Flat, dip: 0.0, step: String::new() }
    }
}

/// The shape of a walked-on top along its length ([`WalkOn::shape`]). New shapes go at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WalkShape {
    /// The same height everywhere (a deck, a stage).
    #[default]
    Flat,
    /// From the ground at its back up to its height at its front (onto a pier from the quay).
    Ramp,
    /// From the ground at both ends up to its height in the middle (an arched bridge).
    Arch,
    /// Its height at both ends, `dip` lower in the middle (a rope bridge between two landings).
    Sag,
}

/// What a prop is on a map drawn in ink ([`PropDef::map_symbol`]). The symbols drawn from the
/// skin's symbol picture come in its frame order ([`MapSymbol::PICTURES`]). New symbols go at
/// the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MapSymbol {
    /// Decided from the prop (see [`PropDef::map_symbol`]).
    #[default]
    Auto,
    /// Left off the map (small things: pots, candles, lamps).
    None,
    /// A broad-leaved tree: a round crown.
    Tree,
    /// A pine or fir.
    Conifer,
    /// A bush or a shrub.
    Bush,
    /// A rock, a boulder, an ore vein, a stalagmite.
    Rock,
    /// A building: its footprint outlined, the roof hatched along its ridge.
    Building,
    /// A piece of wall: a thick line along it.
    Wall,
    /// A piece of fence or hedge: a thin line with posts.
    Fence,
    /// Furniture, a chest, a counter: its outline from above.
    Furniture,
    /// A well.
    Well,
    /// A signpost or notice board.
    Sign,
    /// Something to find the way by: a statue, a shrine, a fountain.
    Landmark,
    /// A grave or tombstone.
    Grave,
    /// A tower (a watchtower, a bell tower).
    Tower,
    /// A windmill: its sails.
    Windmill,
    /// A campfire: a ring of stones.
    Campfire,
    /// A market stall.
    Stall,
    /// A cave's mouth.
    Cave,
    /// A door: a gap in the wall with its swing.
    Door,
    /// A bridge or jetty: planks across.
    Bridge,
    /// A ship's hull: its footprint drawn as a hull from above, pointed at the bow (the model's east
    /// end when it faces south, turned with it), planks along it. Set it on a ship's hull walked on;
    /// its raised decks and stairs that lie on the hull are *None*.
    Ship,
}

impl MapSymbol {
    pub const ALL: [MapSymbol; 22] = [
        MapSymbol::Auto,
        MapSymbol::None,
        MapSymbol::Tree,
        MapSymbol::Conifer,
        MapSymbol::Bush,
        MapSymbol::Rock,
        MapSymbol::Building,
        MapSymbol::Wall,
        MapSymbol::Fence,
        MapSymbol::Furniture,
        MapSymbol::Well,
        MapSymbol::Sign,
        MapSymbol::Landmark,
        MapSymbol::Grave,
        MapSymbol::Tower,
        MapSymbol::Windmill,
        MapSymbol::Campfire,
        MapSymbol::Stall,
        MapSymbol::Cave,
        MapSymbol::Door,
        MapSymbol::Bridge,
        MapSymbol::Ship,
    ];

    /// The symbols drawn as pictures, in the order of the symbol picture's frames.
    pub const PICTURES: [MapSymbol; 13] = [
        MapSymbol::Tree,
        MapSymbol::Conifer,
        MapSymbol::Bush,
        MapSymbol::Rock,
        MapSymbol::Well,
        MapSymbol::Sign,
        MapSymbol::Landmark,
        MapSymbol::Grave,
        MapSymbol::Tower,
        MapSymbol::Windmill,
        MapSymbol::Campfire,
        MapSymbol::Stall,
        MapSymbol::Cave,
    ];

    pub fn is_auto(&self) -> bool {
        *self == MapSymbol::Auto
    }

    /// Its frame in the symbol picture (counted from the first symbol's), `None` for the
    /// symbols drawn from the prop's shape (buildings, walls, fences, furniture, doors, bridges, ships).
    pub fn frame(self) -> Option<u32> {
        MapSymbol::PICTURES.iter().position(|s| *s == self).map(|k| k as u32)
    }

    /// Lower-case name (`status`, tests).
    pub fn name(self) -> &'static str {
        match self {
            MapSymbol::Auto => "auto",
            MapSymbol::None => "none",
            MapSymbol::Tree => "tree",
            MapSymbol::Conifer => "conifer",
            MapSymbol::Bush => "bush",
            MapSymbol::Rock => "rock",
            MapSymbol::Building => "building",
            MapSymbol::Wall => "wall",
            MapSymbol::Fence => "fence",
            MapSymbol::Furniture => "furniture",
            MapSymbol::Well => "well",
            MapSymbol::Sign => "sign",
            MapSymbol::Landmark => "landmark",
            MapSymbol::Grave => "grave",
            MapSymbol::Tower => "tower",
            MapSymbol::Windmill => "windmill",
            MapSymbol::Campfire => "campfire",
            MapSymbol::Stall => "stall",
            MapSymbol::Cave => "cave",
            MapSymbol::Door => "door",
            MapSymbol::Bridge => "bridge",
            MapSymbol::Ship => "ship",
        }
    }
}

/// A building's shape ([`PropDef::building`]): its footprint is the prop's hitbox (width east to
/// west, depth north to south), measures in world pixels, pictures tiled over walls and roof.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BuildingShape {
    /// The walls' height up to the eaves.
    #[serde(default = "wall_height")]
    pub height: f32,
    #[serde(default)]
    pub roof: RoofKind,
    /// Which way the ridge runs (gable, hip and shed roofs).
    #[serde(default)]
    pub ridge: Ridge,
    /// How steep the roof is: its rise per pixel across (1 = 45 degrees).
    #[serde(default = "roof_pitch")]
    pub pitch: f32,
    /// How far the roof reaches past the walls.
    #[serde(default = "roof_overhang")]
    pub overhang: f32,
    /// The walls' picture (tiled).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub wall: TextureRef,
    /// The roof's picture (tiled; its top towards the ridge).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub roof_picture: TextureRef,
    /// The gables' picture (the walls' when empty).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub gable: TextureRef,
    /// A base along the bottom of the walls (stone under timber), `base_height` high.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub base: TextureRef,
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub base_height: f32,
    /// The boards along the roof's edges (the roof's picture, darkened, when empty).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub trim: TextureRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chimneys: Vec<Chimney>,
    /// Whether it has walls; without them it is a roof alone, `height` above the ground (over a
    /// room of wall props).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub walls: bool,
    /// Buildings it is joined to (an L-shaped house of two): where they meet, its roof runs on
    /// into theirs and each hides what the other covers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Join>,
    /// Whether its windows light up from inside when it gets dark: the panes glow warm and a
    /// little light falls on the ground under each, worked out from the windows themselves (on
    /// maps whose light isn't *Bright*). Once the hero has been inside (the map its door leads to)
    /// and left every lamp, candle and hearth there out, they stay dark until a light is lit
    /// again. Off for a house nobody lives in.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub lit_windows: bool,
    /// Whether it is round: its walls stand on the circle (an ellipse when the hitbox isn't
    /// square) inside its hitbox, a tower. It is walked around by that round shape; its doors and
    /// windows are placed by their *angle* around it, and its roof is a cone or a dome (a gable,
    /// hip or shed roof is built as a cone).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    /// A round room instead of a tower: how thick its wall is (0 = a building). It has no roof:
    /// a ring of wall, its *height* high, stands on the circle inside the hitbox, with a floor
    /// painted under it on the map. Its doors are gaps in the wall to walk through (the wall goes
    /// on above them), its windows show on the inside. Where the wall stands in front of the
    /// hero it goes down to a low kerb, as wall blocks do. 16 with a height of 48 sits beside
    /// the wall blocks of a house's rooms.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub room_wall: f32,
}

/// Another building prop a building is joined to ([`BuildingShape::joins`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Join {
    pub prop: String,
    /// Where its footprint's north-west corner is, from this one's (world pixels, both unturned).
    pub at: [f32; 2],
}

/// The serde defaults: 64 px walls, a gable roof 3/4 steep reaching 6 px past them.
impl Default for BuildingShape {
    fn default() -> Self {
        BuildingShape { height: wall_height(), roof: RoofKind::Gable, ridge: Ridge::Auto, pitch: roof_pitch(), overhang: roof_overhang(), wall: TextureRef::default(), roof_picture: TextureRef::default(), gable: TextureRef::default(), base: TextureRef::default(), base_height: 0.0, trim: TextureRef::default(), openings: vec![], chimneys: vec![], walls: true, joins: vec![], lit_windows: true, round: false, room_wall: 0.0 }
    }
}

impl BuildingShape {
    /// Whether it is a round room ([`BuildingShape::room_wall`]): a ring of wall without a roof.
    pub fn is_room(&self) -> bool {
        self.round && self.walls && self.room_wall > 0.0
    }

    /// Every picture it uses (empty ones too): renames and library exports go through them.
    pub fn pictures(&self) -> Vec<&TextureRef> {
        let mut out = vec![&self.wall, &self.roof_picture, &self.gable, &self.base, &self.trim];
        out.extend(self.openings.iter().map(|o| &o.picture));
        out.extend(self.chimneys.iter().map(|c| &c.picture));
        out
    }

    /// [`BuildingShape::pictures`] to change.
    pub fn pictures_mut(&mut self) -> Vec<&mut TextureRef> {
        let mut out = vec![&mut self.wall, &mut self.roof_picture, &mut self.gable, &mut self.base, &mut self.trim];
        out.extend(self.openings.iter_mut().map(|o| &mut o.picture));
        out.extend(self.chimneys.iter_mut().map(|c| &mut c.picture));
        out
    }
}

fn wall_height() -> f32 {
    64.0
}
fn roof_pitch() -> f32 {
    0.75
}
fn roof_overhang() -> f32 {
    6.0
}

/// The kind of a building's roof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RoofKind {
    /// Two slopes meeting at the ridge, the walls rising to it at both ends.
    #[default]
    Gable,
    /// Four slopes: the ends slope too.
    Hip,
    /// One slope, high at the back.
    Shed,
    /// Flat, with a low edge around it.
    Flat,
    /// A cone rising to a point (round buildings; a box one gets a hip roof).
    Cone,
    /// A dome, round over the walls (round buildings; a box one gets a hip roof).
    Dome,
}

/// Which way a roof's ridge runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Ridge {
    /// Along the building's longer side.
    #[default]
    Auto,
    EastWest,
    NorthSouth,
}

/// A side of a building.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WallSide {
    #[default]
    South,
    East,
    North,
    West,
}

/// A door or window in a building's wall ([`BuildingShape::openings`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Opening {
    /// The wall it is in (south when not given; a round building's go by *angle* instead).
    #[serde(default)]
    pub side: WallSide,
    /// Where its middle is along the wall: world pixels from the wall's west end (south and north
    /// walls) or north end (east and west walls).
    pub at: f32,
    pub picture: TextureRef,
    /// Width and height in world pixels.
    #[serde(default = "opening_size")]
    pub size: [f32; 2],
    /// How high its bottom is above the ground (0 = a door).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub sill: f32,
    /// On a round building, where its middle is around the wall instead of *side* and *at*:
    /// degrees from the south, turning toward the east (90 = east, 180 = north, 270 = west).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub angle: f32,
    /// On a round building, how deep a door (an opening without a sill) is set into the wall:
    /// the wall is opened that far over the door's width and height, its sides and its top lined
    /// with the wall, and the door's picture stands flat and straight at the back (0 = the
    /// picture on the wall's face, bent along the curve).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub depth: f32,
}

/// The serde defaults: a door 24 x 32 px in the south wall's west end.
impl Default for Opening {
    fn default() -> Self {
        Opening { side: WallSide::South, at: 0.0, picture: TextureRef::default(), size: opening_size(), sill: 0.0, angle: 0.0, depth: 0.0 }
    }
}

fn opening_size() -> [f32; 2] {
    [24.0, 32.0]
}

/// A chimney on a building's roof ([`BuildingShape::chimneys`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Chimney {
    /// Its middle: world pixels from the footprint's west and north edges.
    pub at: [f32; 2],
    #[serde(default)]
    pub picture: TextureRef,
    /// Width and depth in world pixels.
    #[serde(default = "chimney_size")]
    pub size: [f32; 2],
    /// How far it rises above the roof.
    #[serde(default = "chimney_rise")]
    pub rise: f32,
}

fn chimney_size() -> [f32; 2] {
    [12.0, 12.0]
}
fn chimney_rise() -> f32 {
    14.0
}

/// The serde defaults (what an entry with only `id`, `name` and `texture` loads as: not solid,
/// a 24 x 16 px hitbox). The editor's "+ New" value is [`PropDef::fresh`].
impl Default for PropDef {
    fn default() -> Self {
        PropDef {
            id: String::new(),
            name: String::new(),
            texture: TextureRef::default(),
            picture: String::new(),
            solid: false,
            default_state: default_state_name(),
            states: vec![],
            hitbox: default_box(),
            triggers: vec![],
            container: None,
            lock: None,
            light: None,
            use_spot: None,
            work_spot: None,
            gather: None,
            regrow: None,
            plot: false,
            low: false,
            difficult: false,
            obscures: false,
            flat: false,
            door: false,
            climb: false,
            climb_dc: 0,
            object: None,
            trap: None,
            snap: 0,
            model: String::new(),
            block: 0.0,
            building: None,
            shadow: true,
            counter: false,
            interactive: false,
            picture_offset: [0.0, 0.0],
            map_symbol: MapSymbol::Auto,
            walk_on: None,
            window: 0.0,
            wind: 0.0,
        }
    }
}

impl PropDef {
    /// A new prop as the editor creates it: solid, a 28 x 16 px hitbox.
    pub fn fresh(id: &str) -> Self {
        PropDef { id: id.into(), name: "New prop".into(), solid: true, hitbox: [28.0, 16.0], ..Default::default() }
    }
}

/// A prop the player gathers from (`PropDef::gather`): `hits` hits with a tool of kind `tool`
/// (equipped or carried; "" = bare hands) roll `loot`, then the prop switches to `then_state`
/// (it can't be gathered in that state).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Gather {
    #[serde(default)]
    pub tool: String,
    #[serde(default = "three")]
    pub hits: u32,
    #[serde(default)]
    pub loot: Vec<LootEntry>,
    #[serde(default)]
    pub then_state: String,
}

fn three() -> u32 {
    3
}

/// A prop state that turns into another one after `hours` in-game hours (`PropDef::regrow`),
/// also while the player is on another map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Regrow {
    pub from: String,
    #[serde(default)]
    pub to: String,
    pub hours: f32,
}

/// How a character uses a piece of furniture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Pose {
    /// Chairs, benches: a short rest.
    #[default]
    Sit,
    /// Beds: sleeping skips time.
    Lie,
    /// Counters, anvils, desks: only facing it.
    Stand,
}

impl Pose {
    pub const ALL: [Pose; 3] = [Pose::Sit, Pose::Lie, Pose::Stand];
    pub fn label(self) -> &'static str {
        match self {
            Pose::Sit => "Sit",
            Pose::Lie => "Lie (bed)",
            Pose::Stand => "Stand",
        }
    }
}

/// The spot of a piece of furniture: where the user's feet go (relative to the prop's feet,
/// pixels) and how they are posed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UseSpot {
    #[serde(default)]
    pub pose: Pose,
    #[serde(default)]
    pub offset: [f32; 2],
    /// The way the user looks (chairs: any of the four). In a bed: the side the head is on
    /// (Up = at the top, an upright bed; Left / Right = a sideways bed; Down = at the bottom).
    #[serde(default)]
    pub facing: crate::entity::Facing,
    /// Beds: the sleeper takes a long rest: 8 hours pass from lying down, and they wake with
    /// all a long rest gives (hit points, hit dice, spell slots, a level of exhaustion less).
    /// Off: they sleep until *Sleep until*.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub long_rest: bool,
    /// Beds without *Long rest*: the hour sleeping lasts until.
    #[serde(default = "default_wake")]
    pub sleep_until: f32,
    /// Drawn over the user while it is used (a bed's blanket); empty sheet = nothing.
    #[serde(default)]
    pub cover: TextureRef,
    /// The furniture can only be used when these hold (a paid inn room)...
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<crate::events::Condition>,
    /// ...else this is shown ("" = "You can't use that now.").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub refuse_text: String,
}

/// Where a character working at a prop stands (`PropDef::work_spot`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorkSpot {
    /// The worker's feet from the prop's feet (world pixels, x right, y down), for the prop
    /// facing down.
    #[serde(default)]
    pub offset: [f32; 2],
    /// The way the worker faces (toward the prop).
    #[serde(default)]
    pub facing: crate::entity::Facing,
}

fn default_wake() -> f32 {
    7.0
}

impl Default for UseSpot {
    fn default() -> Self {
        UseSpot { pose: Pose::Sit, offset: [0.0, 0.0], facing: Default::default(), long_rest: true, sleep_until: default_wake(), cover: TextureRef::default(), conditions: Vec::new(), refuse_text: String::new() }
    }
}

/// A named look of a prop: its model or texture and whether it blocks movement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PropState {
    pub name: String,
    /// The picture drawn on the map in this state, for a state without a 3D model (none for a
    /// state drawn as a model: [`PropState::model`], or the prop's).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub texture: TextureRef,
    #[serde(default)]
    pub solid: bool,
    /// Light in this state (e.g. "lit"; none for "off").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// The state's own 3D model ([`PropDef::model`]; "" = the prop's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Shown by the clock: from the first hour to the second (in-game hours, 0 to 24; 20 to 6
    /// runs over midnight). Every placed copy and every piece of scenery of the prop shows this
    /// state while the clock is in these hours, and its first state when no state's hours hold
    /// the clock (a window's glass by day, at dusk, at night; a shop's shutters closed at
    /// night). A state set by an event or a script (*Set prop state*, `set_state`) wins over
    /// the hours until the prop is set back to its first state; so does a state chosen for
    /// scenery in the map's Inspector. Empty: the state is only set by events and scripts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<[f32; 2]>,
}

/// Whether in-game hour `h` (0 to 24) lies in `[from, to)`, which may run over midnight
/// (20 to 6). A range whose ends are equal holds no hour.
pub fn in_hours(h: f32, [from, to]: [f32; 2]) -> bool {
    let (h, from, to) = (h.rem_euclid(24.0), from.rem_euclid(24.0), to.rem_euclid(24.0));
    if from <= to {
        from <= h && h < to
    } else {
        h >= from || h < to
    }
}

pub fn default_state_name() -> String {
    "default".into()
}

impl PropDef {
    /// Light of state `i` (0 = default state).
    pub fn state_light(&self, i: usize) -> Option<&LightSpec> {
        if i == 0 {
            self.light.as_ref()
        } else {
            self.states.get(i - 1).and_then(|s| s.light.as_ref())
        }
    }

    /// All state names, the default state first.
    pub fn state_names(&self) -> Vec<String> {
        std::iter::once(self.default_state.clone()).chain(self.states.iter().map(|s| s.name.clone())).collect()
    }
    /// Index of a state (0 = default; "" also means the default state).
    pub fn state_index(&self, name: &str) -> Option<usize> {
        if name.is_empty() || name == self.default_state {
            return Some(0);
        }
        self.states.iter().position(|s| s.name == name).map(|i| i + 1)
    }
    pub fn state_name(&self, index: usize) -> &str {
        if index == 0 { &self.default_state } else { self.states.get(index - 1).map_or("", |s| s.name.as_str()) }
    }

    /// Whether some of its states are shown by the clock ([`PropState::hours`]).
    pub fn has_hours(&self) -> bool {
        self.states.iter().any(|s| s.hours.is_some())
    }

    /// The state (an index, 0 = the first) the clock shows at `hour`: the first whose hours
    /// hold it, else the first state.
    pub fn state_at_hour(&self, hour: f32) -> usize {
        self.states.iter().position(|s| s.hours.is_some_and(|r| in_hours(hour, r))).map_or(0, |i| i + 1)
    }

    /// The state a copy shows whose own state is `chosen` (set by an event, a script or the
    /// map's Inspector), at `hour` (`None`: no clock, the editor without its hour): a state
    /// other than the first wins, else the clock decides ([`PropState::hours`]).
    pub fn shown_state(&self, chosen: usize, hour: Option<f32>) -> usize {
        match hour {
            Some(h) if chosen == 0 && self.has_hours() => self.state_at_hour(h),
            _ => chosen,
        }
    }
    /// The 3D model of state `index` ("" = none: the picture is drawn).
    pub fn model_at(&self, index: usize) -> std::borrow::Cow<'_, str> {
        match index.checked_sub(1).and_then(|i| self.states.get(i)).filter(|s| !s.model.is_empty()) {
            Some(s) => std::borrow::Cow::Borrowed(&s.model),
            None if self.model.is_empty() && self.building.is_some() => std::borrow::Cow::Owned(crate::building::model_id(&self.id)),
            None => std::borrow::Cow::Borrowed(&self.model),
        }
    }

    /// What it is on a map drawn in ink: [`PropDef::map_symbol`], or for *Auto* what the prop
    /// says of itself: a building (a round one a tower; a round room nothing: its floor is the
    /// map's ground); a door; a block that isn't low (a wall piece); a thin, low,
    /// solid piece placed on the grid (a fence piece); something gathered with an axe (a tree) or
    /// a pickaxe (a rock); something that hides who stands in it (a bush); furniture, a counter,
    /// a container, a farm plot or a low block (a counter); else nothing.
    pub fn map_symbol(&self) -> MapSymbol {
        if self.map_symbol != MapSymbol::Auto {
            return self.map_symbol;
        }
        let tool = self.gather.as_ref().map(|g| g.tool.to_ascii_lowercase());
        let [w, h] = self.hitbox;
        let thin = w.min(h) <= 8.0 && w.max(h) >= 2.0 * w.min(h);
        if let Some(b) = &self.building {
            match (b.round, b.is_room()) {
                (_, true) => MapSymbol::None,
                (true, false) => MapSymbol::Tower,
                _ => MapSymbol::Building,
            }
        } else if self.door {
            MapSymbol::Door
        } else if self.block > 0.0 && !self.low {
            MapSymbol::Wall
        } else if self.snap > 0 && self.low && self.solid && thin {
            MapSymbol::Fence
        } else if tool.as_deref() == Some("axe") {
            MapSymbol::Tree
        } else if tool.as_deref() == Some("pickaxe") {
            MapSymbol::Rock
        } else if self.obscures {
            MapSymbol::Bush
        } else if self.use_spot.is_some() || self.counter || self.container.is_some() || self.plot || self.block > 0.0 {
            MapSymbol::Furniture
        } else {
            MapSymbol::None
        }
    }

    /// Whether placed copies turn in quarters (a model, a building, a block): their facing then
    /// turns the model and the hitbox. Others only mirror.
    pub fn turns(&self) -> bool {
        !self.model.is_empty() || self.building.is_some() || self.block > 0.0 || self.states.iter().any(|s| !s.model.is_empty())
    }

    /// Whether placed copies also turn by any angle between the quarters (0.42: a shelf set a
    /// little askew, a table turned to the room): a prop that turns ([`PropDef::turns`]) and
    /// belongs to no grid. What keeps the quarters: buildings and blocks (walls, counters), doors
    /// and windows, pieces on a grid of their own (wall pieces, wall-hung things), whatever has a
    /// spot a character walks to, sits or lies on or works at (chairs, beds, workstations), what
    /// is walked on (piers, bridges), counters, ladders and farm plots.
    pub fn turns_freely(&self) -> bool {
        self.turns() && !self.keeps_grid()
    }

    /// Whether placed copies keep to the tiles and the quarter turns ([`PropDef::turns_freely`]
    /// says what does): the editor puts them on the tile grid unless told otherwise, and an angle
    /// between the quarters doesn't turn them.
    pub fn keeps_grid(&self) -> bool {
        self.building.is_some()
            || self.block > 0.0
            || self.door
            || self.window > 0.0
            || self.snap > 0
            || self.use_spot.is_some()
            || self.work_spot.is_some()
            || self.walk_on.is_some()
            || self.counter
            || self.climb
            || self.plot
    }

    /// How high above the ground the prop's underside is (world pixels): a roof alone (a
    /// building without walls) rests on walls of its *height*; everything else stands on
    /// the ground (0). What is raised is drawn after what stands under it.
    pub fn raised_by(&self) -> f32 {
        self.building.as_ref().filter(|b| !b.walls).map_or(0.0, |b| b.height.max(0.0))
    }

    /// The hitbox of a copy facing `f`: width and depth swapped when it is turned a quarter.
    pub fn hitbox_facing(&self, f: crate::entity::Facing) -> [f32; 2] {
        use crate::entity::Facing;
        match f {
            Facing::Left | Facing::Right if self.turns() => [self.hitbox[1], self.hitbox[0]],
            _ => self.hitbox,
        }
    }

    /// Where a copy facing `f` is used: its use spot's offset from the copy's feet and the way its
    /// user looks, turned with the copy when it turns ([`PropDef::turns`]: a bed turned a quarter
    /// is lain on along it, a turned chair sat on facing its new way). The spot turns about the
    /// hitbox's middle, as the model does. None without a use spot.
    pub fn use_spot_facing(&self, f: crate::entity::Facing) -> Option<([f32; 2], crate::entity::Facing)> {
        let spot = self.use_spot.as_ref()?;
        Some(self.spot_facing((spot.offset, spot.facing), f))
    }

    /// Where a character working at a copy facing `f` stands from its feet and the way it faces
    /// ([`PropDef::work_spot`], turned as [`PropDef::use_spot_facing`]). None without a work spot.
    pub fn work_spot_facing(&self, f: crate::entity::Facing) -> Option<([f32; 2], crate::entity::Facing)> {
        let spot = self.work_spot.as_ref()?;
        Some(self.spot_facing((spot.offset, spot.facing), f))
    }

    /// A spot (offset from the feet, facing) of the prop facing down, turned for a copy facing `f`.
    fn spot_facing(&self, (offset, facing): ([f32; 2], crate::entity::Facing), f: crate::entity::Facing) -> ([f32; 2], crate::entity::Facing) {
        use crate::entity::Facing;
        if !self.turns() || f == Facing::Down {
            return (offset, facing);
        }
        // (The models' yaw of a facing, `render::model::facing_yaw`, in exact quarters: sin, cos.)
        let (s, c) = match f {
            Facing::Right => (1.0, 0.0),
            Facing::Up => (0.0, -1.0),
            Facing::Left => (-1.0, 0.0),
            Facing::Down => (0.0, 1.0),
        };
        let turn = |x: f32, y: f32| (x * c + y * s, -x * s + y * c);
        let (x, y) = turn(offset[0], offset[1] + self.hitbox[1] / 2.0);
        let (dx, dy) = facing.dir();
        let (dx, dy) = turn(dx, dy);
        ([x, y - self.hitbox_facing(f)[1] / 2.0], Facing::from_vec(dx, dy).unwrap_or(facing))
    }

    /// Where the picture stands for a prop at `feet` ([`PropDef::picture_offset`]; mirrored
    /// with the picture when `flip`).
    pub fn picture_feet(&self, feet: [f32; 2], flip: bool) -> [f32; 2] {
        let [x, y] = self.picture_offset;
        [feet[0] + if flip { -x } else { x }, feet[1] + y]
    }

    pub fn state_look(&self, index: usize) -> (&TextureRef, bool) {
        match index.checked_sub(1).and_then(|i| self.states.get(i)) {
            Some(s) => (&s.texture, s.solid),
            None => (&self.texture, self.solid),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Behavior {
    Static,
    /// Walks randomly within `radius` tiles of its start position.
    Wander { radius: f32 },
    /// Runs at the player when it sees them within `sight` tiles, otherwise wanders near home.
    Chase {
        sight: f32,
        /// Gives up and walks back home when this many tiles from home (0 = never).
        #[serde(default)]
        leash: f32,
        /// Runs away from the player below this fraction of its max HP (0 = never).
        #[serde(default)]
        flee_below: f32,
        /// Shooters back off to stay this many tiles from the player (0 = they just stop
        /// coming closer once the player is well within range).
        #[serde(default)]
        keep_distance: f32,
        /// Fights as a group with others that chase: at most two close in on one target at a
        /// time (the rest circle and wait for a gap), they spread out instead of stacking, and the
        /// badly hurt run to their allies and come back.
        #[serde(default = "yes")]
        group: bool,
        /// On noticing the player, alerts others of the same kind within this many tiles (0 = never).
        #[serde(default = "default_alert")]
        alert: f32,
    },
}

fn default_alert() -> f32 {
    6.0
}

impl Behavior {
    /// Chasing with only a sight range (no leash, never flees, no kept distance; fights as a
    /// group and alerts its kind within 6 tiles).
    pub fn chase(sight: f32) -> Self {
        Behavior::Chase { sight, leash: 0.0, flee_below: 0.0, keep_distance: 0.0, group: true, alert: default_alert() }
    }
}

/// A character: a figure (`appearance`), what it carries (`equipment`, counted in play; held items
/// show in figures with hand marks, `hands.rs`),
/// behavior, and its SRD stat block for fights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CharacterDef {
    pub id: String,
    pub name: String,
    /// Its race (`races::RaceDef`; "" = none): for conditions, scripts and factions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub race: String,
    /// Its sex (0.44), for the texts that address it when it speaks for the party (`{speaker:sir|madam}`) and the
    /// *Player sex* condition read for it. Empty = by its look: female when its model is a female body (a race's
    /// female bodies, a model marked female), else male.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<crate::state::Sex>,
    /// Its faction (`ProjectConfig::factions`; "" = its race's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub faction: String,
    /// How fast it walks about outside fights, in world pixels per second (a tile is 32; fights
    /// move it by its stat block's speed in feet).
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_box")]
    pub hitbox: [f32; 2],
    #[serde(default = "default_behavior")]
    pub behavior: Behavior,
    /// It takes part in fights: it has hit points (its stat block's), can be hurt and attacks.
    /// Off: a bystander nothing harms (villagers, animals). The player's character: off = the
    /// game has no fights (no hit points, no attacks). (Files before 0.42 said `max_hp`: a number
    /// above 0 reads as on.)
    #[serde(default, alias = "max_hp", deserialize_with = "combatant_or_hp")]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub combatant: bool,
    /// Hostile to the player (with factions: also by its faction's attitude): it attacks the hero
    /// on sight.
    #[serde(default)]
    pub hostile: bool,
    /// What the bestiary says about it (shown once the player has defeated one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// Makes the character a merchant (placed instances can override it).
    #[serde(default)]
    pub shop: Option<ShopSpec>,
    /// What the character can drop when defeated (placed instances and spawners can
    /// override it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loot: Vec<LootEntry>,
    /// A light the character carries (placed instances can override it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// The model: body, skin, hair (dressed by `equipment`).
    #[serde(default)]
    pub appearance: Appearance,
    /// What the character wears and holds (players: what a new game starts with).
    #[serde(default, skip_serializing_if = "crate::state::Equipment::is_empty")]
    pub equipment: crate::state::Equipment,
    /// What the character carries (dropped when it is defeated; players: start inventory).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inventory: Vec<crate::inventory::ItemStack>,
    /// As a companion it can't be given gear (a wolf, a slime); it still carries items.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gear_locked: bool,
    /// A drawn portrait for dialogs and the HUD: a picture file of the project (64 x 64 pixels
    /// at most; the default place is `icons/portraits/<id>.png`). Empty = the head and shoulders
    /// of its model.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub portrait: String,
    /// Portraits for moods ("worried", "angry", ...), shown while a dialog sets that mood: picture
    /// files (`icons/portraits/<id>_<mood>.png`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub moods: std::collections::BTreeMap<String, String>,
    /// Its SRD stat block (abilities, armor class, hit points, attacks, challenge, experience;
    /// `None` = none): fights use it; scripts read it. A combatant needs one (without it, it
    /// fights as the SRD's commoner, and the project check says so). The player's character with
    /// the character creator off:
    /// at a new game its ability scores (final), hit points (the starting maximum), speed,
    /// darkvision and senses, proficiencies, languages and defenses are the hero's; its armor
    /// class, attacks, challenge, actions and spellcasting are not used (gear and class decide).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<crate::srd::StatBlock>,
    /// A party member's class (with its subclass and choices): as a companion it levels with the
    /// hero and fights with its class features (`None` = none, its stat block alone). The choices
    /// `cantrips` and `spells` name the spells it starts with: a party member gets them when it
    /// joins (cantrips and a wizard's spellbook known, the spells of a class that prepares them
    /// prepared; one its class can't have at its level is left out). The player's character with
    /// the character creator off: the hero's class at a new game (`cantrips` and `spells` are
    /// spells it knows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The level it joins at (with a class; 0 = 1); the player's character's with the character
    /// creator off: the hero's level at a new game.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    /// What its body weighs in pounds when someone carries it (a party member who died); 0 = by its stat block's
    /// size: Tiny 8, Small 60, Medium 150, Large 500, Huge 4,000, Gargantuan 20,000.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub weight: f32,
}

/// `CharacterDef::combatant`: `true` / `false`, or the hit points files before 0.42 wrote as
/// `max_hp` (above 0 = a combatant).
fn combatant_or_hp<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        On(bool),
        Hp(i64),
    }
    Ok(match Either::deserialize(d)? {
        Either::On(on) => on,
        Either::Hp(hp) => hp > 0,
    })
}

fn is_origin(v: &[f32; 2]) -> bool {
    *v == [0.0, 0.0]
}

/// The serde defaults (what an entry with only `id` and `name` loads as). The editor's "+ New"
/// value is [`CharacterDef::fresh`]; the character builder fills in a body and clothes.
impl Default for CharacterDef {
    fn default() -> Self {
        CharacterDef {
            id: String::new(),
            name: String::new(),
            race: String::new(),
            sex: None,
            faction: String::new(),
            speed: default_speed(),
            hitbox: default_box(),
            behavior: default_behavior(),
            combatant: false,
            hostile: false,
            description: String::new(),
            triggers: vec![],
            shop: None,
            loot: vec![],
            light: None,
            appearance: Appearance::default(),
            equipment: crate::state::Equipment::default(),
            inventory: vec![],
            gear_locked: false,
            portrait: String::new(),
            moods: Default::default(),
            stats: None,
            class: None,
            level: 0,
            weight: 0.0,
        }
    }
}

impl CharacterDef {
    /// A new character as the editor creates it (before the builder picks its look): with the
    /// SRD's commoner as its stat block, to change.
    pub fn fresh(id: &str) -> Self {
        CharacterDef { id: id.into(), name: "New character".into(), stats: Some(crate::srd::commoner()), ..Default::default() }
    }
}

/// One line of a loot table: `item` drops with `chance` percent, `min..=max` of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LootEntry {
    pub item: String,
    /// Drop chance in percent (0-100).
    pub chance: f32,
    #[serde(default = "one")]
    pub min: u32,
    #[serde(default = "one")]
    pub max: u32,
}

impl LootEntry {
    pub fn new(item: &str, chance: f32, min: u32, max: u32) -> Self {
        LootEntry { item: item.to_string(), chance, min, max }
    }
}

/// Rolls a loot table: every entry independently drops with its chance. `rand01()` returns
/// numbers in 0..1, `range(min, max)` an integer in min..=max.
pub fn roll_loot(table: &[LootEntry], mut rand01: impl FnMut() -> f32, mut range: impl FnMut(u32, u32) -> u32) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for e in table.iter().filter(|e| !e.item.is_empty()) {
        if rand01() * 100.0 < e.chance {
            let (lo, hi) = (e.min.min(e.max), e.min.max(e.max));
            let n = range(lo, hi);
            if n == 0 {
                continue;
            }
            match out.iter_mut().find(|(i, _)| *i == e.item) {
                Some(x) => x.1 += n,
                None => out.push((e.item.clone(), n)),
            }
        }
    }
    out
}

/// One line of a merchant's stock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ShopEntry {
    /// The item sold (empty when it sells a vehicle).
    #[serde(default)]
    pub item: String,
    /// A vehicle sold instead of an item: bought, it is the party's and lies at the place of the
    /// world map where the party is. Its price is the line's, else the vehicle's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vehicle: String,
    /// How many the merchant has (ignored when `unlimited`).
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default)]
    pub unlimited: bool,
    /// Price in currency; 0 = the item's value.
    #[serde(default)]
    pub price: u32,
}

impl ShopEntry {
    pub fn new(item: &str, count: u32, price: u32) -> Self {
        ShopEntry { item: item.to_string(), vehicle: String::new(), count, unlimited: false, price }
    }
    /// Whether the merchant still has one to sell.
    pub fn available(&self) -> bool {
        self.unlimited || self.count > 0
    }
}

fn one() -> u32 {
    1
}

/// A merchant: what they sell, for what, and what they pay for the player's items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ShopSpec {
    /// Trade window title ("" = the character's name).
    #[serde(default)]
    pub title: String,
    /// Item used as money.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Stock (and prices) when the game starts.
    #[serde(default)]
    pub items: Vec<ShopEntry>,
    /// Percent of the price paid when the player sells an item; 0 = doesn't buy.
    #[serde(default = "default_sell_rate")]
    pub sell_rate: u32,
    /// Talking to the character opens the shop (after its Interact triggers). Otherwise
    /// only the "Open shop" action / open_shop() does.
    #[serde(default = "yes")]
    pub open_on_talk: bool,
}

fn default_currency() -> String {
    "coin".into()
}
fn default_sell_rate() -> u32 {
    50
}

impl Default for ShopSpec {
    fn default() -> Self {
        ShopSpec { title: String::new(), currency: default_currency(), items: Vec::new(), sell_rate: default_sell_rate(), open_on_talk: true }
    }
}

impl ShopSpec {
    /// What the merchant asks for one `item` (stock entries are looked up in `stock`).
    pub fn buy_price(stock: &[ShopEntry], item: &str, db: &Database) -> u32 {
        match stock.iter().find(|e| e.item == item) {
            Some(e) if e.price > 0 => e.price,
            _ => db.item(item).map_or(0, |d| d.value),
        }
    }
    /// What the merchant asks for one `item` in this shop: with a coin as the currency in copper
    /// pieces (the line's price in that coin, else the item's SRD cost, else its value in that
    /// coin), else in the currency item as [`ShopSpec::buy_price`].
    pub fn price(&self, stock: &[ShopEntry], item: &str, db: &Database) -> u32 {
        let worth = db.item(&self.currency).map_or(0, |d| d.coin_cp);
        if worth == 0 {
            return Self::buy_price(stock, item, db);
        }
        match stock.iter().find(|e| e.item == item) {
            Some(e) if e.price > 0 => e.price.saturating_mul(worth),
            _ => db.item(item).map_or(0, |d| if d.cost_cp > 0 { d.cost_cp } else { d.value.saturating_mul(worth) }),
        }
    }

    /// What the merchant pays for one `item` (None = won't buy it; money isn't bought).
    pub fn sell_price(&self, stock: &[ShopEntry], item: &str, db: &Database) -> Option<u32> {
        let coin = db.item(item).is_some_and(|d| d.coin_cp > 0) && db.item(&self.currency).is_some_and(|d| d.coin_cp > 0);
        if self.sell_rate == 0 || item == self.currency || coin {
            return None;
        }
        let base = self.price(stock, item, db);
        // (In u64: a price above some 429,000 gp times the rate is past u32.)
        (base > 0).then(|| (base as u64 * self.sell_rate as u64 / 100).clamp(1, u32::MAX as u64) as u32)
    }
}

fn default_box() -> [f32; 2] {
    [24.0, 16.0]
}
fn default_speed() -> f32 {
    120.0
}
fn default_behavior() -> Behavior {
    Behavior::Static
}

/// All definitions of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Database {
    pub textures: Vec<TextureDef>,
    pub items: Vec<ItemDef>,
    pub props: Vec<PropDef>,
    pub characters: Vec<CharacterDef>,
    pub sounds: Vec<SoundDef>,
    pub quests: Vec<crate::quest::QuestDef>,
    /// Multi-tile assets for the editor (houses, walls, rooms…); the game doesn't use them.
    pub structures: Vec<StructureDef>,
    /// Spells (`ProjectConfig::skills.magic` switches magic on).
    pub spells: Vec<crate::skills::SpellDef>,
    /// Crafting recipes.
    pub recipes: Vec<crate::crafting::RecipeDef>,
    /// Achievements (the game's; unlocks are the player's, see `achievements::Progress`).
    pub achievements: Vec<crate::achievements::AchievementDef>,
    /// Races (humans, goblins, elves…; the player picks one in the creator).
    pub races: Vec<crate::races::RaceDef>,
    /// 3D character models.
    pub models: Vec<ModelDef>,
    /// Ground materials (the painted ground of maps).
    pub materials: Vec<crate::ground::MaterialDef>,
    /// Scatter sets (the editor's scatter brush: forests, flowers).
    pub scatter: Vec<crate::decor::ScatterDef>,
    /// Fonts (`ProjectConfig::fonts` picks which the game uses).
    pub fonts: Vec<crate::fonts::FontDef>,
    /// UI skins (`ProjectConfig::skin` picks the one the game uses).
    pub skins: Vec<crate::skin::SkinDef>,
    /// Common events: named action lists (*Call common event*, parallel / autorun ones).
    pub common_events: Vec<crate::common_events::CommonEventDef>,
    /// Backgrounds the character creator offers (the SRD's Acolyte, a project's own).
    pub backgrounds: Vec<crate::backgrounds::BackgroundDef>,
    /// Classes (the SRD's twelve, a project's own): the hero's and party members'.
    pub classes: Vec<crate::classes::ClassDef>,
    /// Diseases (the SRD's Cackle Fever, Sewer Plague, Sight Rot; a monster's own).
    pub diseases: Vec<crate::diseases::DiseaseDef>,
    /// Cut-scenes as timelines (*Play cutscene* plays one by its id).
    pub cutscenes: Vec<crate::cutscenes::CutsceneDef>,
    /// Animations (spells, attacks, class actions, items, *Play effect*).
    pub animations: Vec<crate::animations::AnimationDef>,
    /// Visual scripts: script functions made of nodes (the editor's *Nodes* tab).
    pub visual_scripts: Vec<crate::visual::VisualScript>,
    /// World maps: places and the routes between them (the travel screen).
    pub world_maps: Vec<crate::worldmaps::WorldMapDef>,
    /// Mounts and vehicles for journeys on world maps.
    pub vehicles: Vec<crate::vehicles::VehicleDef>,
    /// Feats (the SRD 5.2.1's origin, general, fighting style feats and epic boons).
    pub feats: Vec<crate::feats::FeatDef>,
    /// Gods the heroes may worship (0.42; the engine's own: the SRD 5.2.1 has none).
    pub gods: Vec<crate::gods::GodDef>,
    /// Id → position caches of the hot lists ([`Database::reindex`]); never wrong, see [`DefIndex`].
    #[doc(hidden)]
    pub index: DefIndex,
}

/// A multi-tile asset ("structure"): painted ground, decorations, collision overrides and
/// entities that the editor places on a map in one click (a house, a wall segment, a room…).
/// Placing it writes ordinary ground, decorations and entities, so the game never needs it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StructureDef {
    pub id: String,
    pub name: String,
    /// Group in the editor's palette ("Buildings", "Walls", "Rooms", "Nature", …).
    #[serde(default)]
    pub category: String,
    /// Size in tiles.
    pub w: u32,
    pub h: u32,
    /// Collision override per tile (`CollisionOverride` as a byte; 0 = keep the map's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collision: Vec<u8>,
    /// Entities placed with it (doors, chests, signs…); positions are relative to the
    /// structure's top-left corner (uids are assigned when placing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<crate::entity::EntityInstance>,
    /// Material ids of the painted ground; a `ground` cell holds its slot here plus one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<String>,
    /// Ground cells (`ground::CELLS` per tile each way, row by row): 0 = keep the map's,
    /// `StructureDef::CLEAR_GROUND` = no ground, else a `materials` slot plus one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ground: Vec<u8>,
    /// Prop ids of the decorations; `Decor::def` indexes into this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor_defs: Vec<String>,
    /// Decorations, feet positions relative to the structure's top-left corner (pixels).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor: Vec<crate::decor::Decor>,
    /// Per tile: 1 = placing removes the map's decorations standing there (row by row).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<u8>,
}

/// Id → position caches of the lists the game looks up per entity per frame (items, props,
/// characters, sheets). A hit is verified (`list[i].id == id`) and a miss or a stale
/// entry falls back to the linear search, so a list edited in place (the editor's forms, the
/// agent server) only makes lookups slower until [`Database::reindex`] runs, never wrong.
#[derive(Clone, Default)]
pub struct DefIndex {
    textures: std::collections::HashMap<String, usize>,
    items: std::collections::HashMap<String, usize>,
    props: std::collections::HashMap<String, usize>,
    characters: std::collections::HashMap<String, usize>,
}

/// A cache is not content: two databases with the same definitions are equal.
impl PartialEq for DefIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for DefIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DefIndex({} ids)", self.textures.len() + self.items.len() + self.props.len() + self.characters.len())
    }
}

impl Database {
    /// Rebuilds the id caches after the lists changed (loading, translating, the editor's forms,
    /// the agent server). Lookups stay correct without it; this keeps them fast.
    pub fn reindex(&mut self) {
        fn build<T: Def>(list: &[T]) -> std::collections::HashMap<String, usize> {
            let mut m = std::collections::HashMap::with_capacity(list.len());
            for (i, d) in list.iter().enumerate() {
                m.entry(d.id().to_string()).or_insert(i); // the first of a duplicated id, like `find`
            }
            m
        }
        self.index = DefIndex { textures: build(&self.textures), items: build(&self.items), props: build(&self.props), characters: build(&self.characters) };
    }

    fn lookup<'a, T: Def>(list: &'a [T], index: &std::collections::HashMap<String, usize>, id: &str) -> Option<&'a T> {
        if let Some(d) = index.get(id).and_then(|&i| list.get(i)) {
            if d.id() == id {
                return Some(d);
            }
        }
        list.iter().find(|d| d.id() == id)
    }

    pub fn texture(&self, id: &str) -> Option<&TextureDef> {
        Self::lookup(&self.textures, &self.index.textures, id)
    }
    /// Item id -> tool kind of every tool item (`ItemDef::tool`).
    pub fn tool_kinds(&self) -> crate::crafting::ToolKinds {
        self.items.iter().filter(|d| !d.tool.is_empty()).map(|d| (d.id.clone(), d.tool.clone())).collect()
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        Self::lookup(&self.items, &self.index.items, id)
    }

    /// The kind of ammunition an item is: its SRD index (`arrow`: plain and +1 arrows alike), else
    /// its id. A ranged weapon shoots every ammunition of its `Ranged::ammo`'s kind.
    pub fn ammo_kind<'a>(&'a self, id: &'a str) -> &'a str {
        self.item(id).map(|d| d.srd.as_str()).filter(|s| !s.is_empty()).unwrap_or(id)
    }

    /// Whether `item` is ammunition `weapon_ammo` (a weapon's `Ranged::ammo`) stands for.
    pub fn ammo_fits(&self, item: &str, weapon_ammo: &str) -> bool {
        !weapon_ammo.is_empty() && (item == weapon_ammo || self.ammo_kind(item) == self.ammo_kind(weapon_ammo))
    }

    /// Whether an item is ammunition: one of the SRD's, or of a kind a ranged weapon shoots.
    pub fn is_ammunition(&self, id: &str) -> bool {
        let Some(d) = self.item(id) else { return false };
        if d.weapon.is_some() || d.armor.is_some() {
            return false;
        }
        crate::srd::equipment::AMMUNITION.contains(&d.srd.as_str())
            || self.items.iter().filter_map(|w| w.weapon.as_ref()?.ranged.as_ref()).any(|r| self.ammo_fits(id, &r.ammo))
    }

    /// The equipment slot an item goes into: [`ItemDef::equip_slot`], or the ammunition slot.
    pub fn slot_of(&self, id: &str) -> Option<EquipSlot> {
        let d = self.item(id)?;
        d.equip_slot().or_else(|| self.is_ammunition(id).then_some(EquipSlot::Ammo))
    }
    pub fn prop(&self, id: &str) -> Option<&PropDef> {
        Self::lookup(&self.props, &self.index.props, id)
    }
    pub fn character(&self, id: &str) -> Option<&CharacterDef> {
        Self::lookup(&self.characters, &self.index.characters, id)
    }
    pub fn quest(&self, id: &str) -> Option<&crate::quest::QuestDef> {
        self.quests.iter().find(|d| d.id == id)
    }
    pub fn sound(&self, id: &str) -> Option<&SoundDef> {
        self.sounds.iter().find(|d| d.id == id)
    }
    pub fn structure(&self, id: &str) -> Option<&StructureDef> {
        self.structures.iter().find(|d| d.id == id)
    }
    pub fn spell(&self, id: &str) -> Option<&crate::skills::SpellDef> {
        self.spells.iter().find(|d| d.id == id)
    }
    pub fn scatter_set(&self, id: &str) -> Option<&crate::decor::ScatterDef> {
        self.scatter.iter().find(|d| d.id == id)
    }
    pub fn font(&self, id: &str) -> Option<&crate::fonts::FontDef> {
        self.fonts.iter().find(|d| d.id == id)
    }
    pub fn skin(&self, id: &str) -> Option<&crate::skin::SkinDef> {
        self.skins.iter().find(|d| d.id == id)
    }
    pub fn common_event(&self, id: &str) -> Option<&crate::common_events::CommonEventDef> {
        self.common_events.iter().find(|d| d.id == id)
    }
    pub fn cutscene(&self, id: &str) -> Option<&crate::cutscenes::CutsceneDef> {
        self.cutscenes.iter().find(|d| d.id == id)
    }
    pub fn animation(&self, id: &str) -> Option<&crate::animations::AnimationDef> {
        if id.is_empty() {
            return None;
        }
        self.animations.iter().find(|d| d.id == id)
    }

    pub fn material(&self, id: &str) -> Option<&crate::ground::MaterialDef> {
        self.materials.iter().find(|d| d.id == id)
    }

    pub fn achievement(&self, id: &str) -> Option<&crate::achievements::AchievementDef> {
        self.achievements.iter().find(|d| d.id == id)
    }
    pub fn recipe(&self, id: &str) -> Option<&crate::crafting::RecipeDef> {
        self.recipes.iter().find(|d| d.id == id)
    }

    pub fn race(&self, id: &str) -> Option<&crate::races::RaceDef> {
        self.races.iter().find(|d| d.id == id)
    }

    /// A race with its parent race folded in (a subrace's whole SRD data, [`RaceDef::merged`]).
    pub fn race_full(&self, id: &str) -> Option<crate::races::RaceDef> {
        let r = self.race(id)?;
        Some(r.merged(self.race(&r.parent)))
    }

    pub fn background(&self, id: &str) -> Option<&crate::backgrounds::BackgroundDef> {
        self.backgrounds.iter().find(|d| d.id == id)
    }

    pub fn class(&self, id: &str) -> Option<&crate::classes::ClassDef> {
        self.classes.iter().find(|d| d.id == id)
    }

    pub fn disease(&self, id: &str) -> Option<&crate::diseases::DiseaseDef> {
        self.diseases.iter().find(|d| d.id == id)
    }

    pub fn world_map(&self, id: &str) -> Option<&crate::worldmaps::WorldMapDef> {
        self.world_maps.iter().find(|d| d.id == id)
    }

    pub fn vehicle(&self, id: &str) -> Option<&crate::vehicles::VehicleDef> {
        self.vehicles.iter().find(|d| d.id == id)
    }

    pub fn feat(&self, id: &str) -> Option<&crate::feats::FeatDef> {
        self.feats.iter().find(|d| d.id == id)
    }

    pub fn god(&self, id: &str) -> Option<&crate::gods::GodDef> {
        self.gods.iter().find(|d| d.id == id)
    }

    pub fn model(&self, id: &str) -> Option<&ModelDef> {
        self.models.iter().find(|d| d.id == id)
    }

    /// A character definition's faction: its own, else its race's ("" = none).
    pub fn faction_of(&self, character: &str) -> String {
        let Some(c) = self.character(character) else { return String::new() };
        if !c.faction.is_empty() {
            return c.faction.clone();
        }
        self.race(&c.race).map(|r| r.faction.clone()).unwrap_or_default()
    }

    /// A character's sex: its own, else by its look (a race's female body or a model marked female: female).
    pub fn character_sex(&self, c: &CharacterDef) -> crate::state::Sex {
        if let Some(s) = c.sex {
            return s;
        }
        let body = c.appearance.model.as_str();
        let female = !body.is_empty() && (self.races.iter().any(|r| r.bodies_female.iter().any(|b| b == body)) || self.models.iter().any(|m| m.id == body && m.female));
        if female { crate::state::Sex::Female } else { crate::state::Sex::Male }
    }

    /// The race whose bodies include `body` (the first one).
    pub fn race_of_body(&self, body: &str) -> Option<&crate::races::RaceDef> {
        (!body.is_empty()).then(|| self.races.iter().find(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| b == body))).flatten()
    }

    /// Size of characters with this body (its race's; 1 without one).
    pub fn body_size(&self, body: &str) -> f32 {
        self.race_of_body(body).map_or(1.0, |r| r.size.clamp(0.25, 4.0))
    }
    /// Recipes of a crafting station, in definition order.
    pub fn recipes_at<'a>(&'a self, station: &'a str) -> impl Iterator<Item = &'a crate::crafting::RecipeDef> + 'a {
        self.recipes.iter().filter(move |r| r.station == station)
    }

    /// Ids of all definitions of a kind (for editor dropdowns).
    pub fn ids(&self, kind: EntityKind) -> Vec<String> {
        match kind {
            EntityKind::Prop => self.props.iter().map(|d| d.id.clone()).collect(),
            EntityKind::Character => self.characters.iter().map(|d| d.id.clone()).collect(),
            EntityKind::Item => self.items.iter().map(|d| d.id.clone()).collect(),
        }
    }

    /// Triggers defined on the definition behind an entity.
    /// Max stack sizes of all items (installed into inventories).
    pub fn stack_limits(&self) -> std::sync::Arc<std::collections::HashMap<String, u32>> {
        std::sync::Arc::new(self.items.iter().map(|d| (d.id.clone(), d.max_stack.max(1))).collect())
    }

    /// The container of a placed entity: its own override, else the prop definition's.
    pub fn container_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a ContainerSpec> {
        if e.kind != EntityKind::Prop {
            return None;
        }
        e.container.as_ref().or_else(|| self.prop(&e.def).and_then(|d| d.container.as_ref()))
    }

    /// The merchant spec of a placed character (instance override or its definition's).
    pub fn shop_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a ShopSpec> {
        if e.kind != EntityKind::Character {
            return None;
        }
        e.shop.as_ref().or_else(|| self.character(&e.def).and_then(|d| d.shop.as_ref()))
    }

    /// The lock of a placed entity: its own override, else the prop definition's.
    pub fn lock_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a LockSpec> {
        if e.kind != EntityKind::Prop {
            return None;
        }
        e.lock.as_ref().or_else(|| self.prop(&e.def).and_then(|d| d.lock.as_ref()))
    }

    pub fn def_triggers(&self, kind: EntityKind, id: &str) -> &[Trigger] {
        match kind {
            EntityKind::Prop => self.prop(id).map(|d| &d.triggers[..]),
            EntityKind::Character => self.character(id).map(|d| &d.triggers[..]),
            EntityKind::Item => None,
        }
        .unwrap_or(&[])
    }
}

/// What every definition list shares: an id and its list in the [`Database`]. [`with_def_kind!`]
/// picks the type of a [`RefKind`](crate::refactor::RefKind) at run time, so one generic function
/// serves all twelve lists (the library, the agent server, renames).
pub trait Def: Clone + PartialEq + std::fmt::Debug + Serialize + serde::de::DeserializeOwned + 'static {
    const KIND: crate::refactor::RefKind;
    fn id(&self) -> &str;
    fn id_mut(&mut self) -> &mut String;
    fn list(db: &Database) -> &Vec<Self>;
    fn list_mut(db: &mut Database) -> &mut Vec<Self>;
    /// Other definitions this one refers to (library dependencies); none by default.
    fn refs(&self) -> Vec<(crate::refactor::RefKind, String)> {
        Vec::new()
    }
}

macro_rules! impl_def {
    ($t:ty, $kind:expr, $field:ident $(, refs = $refs:expr)?) => {
        impl Def for $t {
            const KIND: crate::refactor::RefKind = $kind;
            fn id(&self) -> &str {
                &self.id
            }
            fn id_mut(&mut self) -> &mut String {
                &mut self.id
            }
            fn list(db: &Database) -> &Vec<Self> {
                &db.$field
            }
            fn list_mut(db: &mut Database) -> &mut Vec<Self> {
                &mut db.$field
            }
            $(fn refs(&self) -> Vec<(crate::refactor::RefKind, String)> {
                $refs(self)
            })?
        }
    };
}

impl_def!(TextureDef, crate::refactor::RefKind::Texture, textures);
impl_def!(ItemDef, crate::refactor::RefKind::Item, items, refs = crate::refactor::refs_of_item);
impl_def!(PropDef, crate::refactor::RefKind::Prop, props, refs = crate::refactor::refs_of_prop);
impl_def!(CharacterDef, crate::refactor::RefKind::Character, characters, refs = crate::refactor::refs_of_character);
impl_def!(SoundDef, crate::refactor::RefKind::Sound, sounds);
impl_def!(crate::quest::QuestDef, crate::refactor::RefKind::Quest, quests, refs = crate::refactor::refs_of_quest);
impl_def!(StructureDef, crate::refactor::RefKind::Structure, structures, refs = crate::refactor::refs_of_structure);
impl_def!(crate::skills::SpellDef, crate::refactor::RefKind::Spell, spells, refs = crate::refactor::refs_of_spell);
impl_def!(crate::crafting::RecipeDef, crate::refactor::RefKind::Recipe, recipes, refs = crate::refactor::refs_of_recipe);
impl_def!(crate::achievements::AchievementDef, crate::refactor::RefKind::Achievement, achievements);
impl_def!(crate::races::RaceDef, crate::refactor::RefKind::Race, races, refs = crate::refactor::refs_of_race);
impl_def!(ModelDef, crate::refactor::RefKind::Model, models, refs = crate::refactor::refs_of_model);
impl_def!(crate::ground::MaterialDef, crate::refactor::RefKind::Material, materials, refs = crate::refactor::refs_of_material);
impl_def!(crate::decor::ScatterDef, crate::refactor::RefKind::Scatter, scatter, refs = crate::refactor::refs_of_scatter);
impl_def!(crate::fonts::FontDef, crate::refactor::RefKind::Font, fonts);
impl_def!(crate::skin::SkinDef, crate::refactor::RefKind::Skin, skins, refs = crate::refactor::refs_of_skin);
impl_def!(crate::common_events::CommonEventDef, crate::refactor::RefKind::CommonEvent, common_events, refs = crate::refactor::refs_of_common_event);
impl_def!(crate::backgrounds::BackgroundDef, crate::refactor::RefKind::Background, backgrounds, refs = crate::refactor::refs_of_background);
impl_def!(crate::classes::ClassDef, crate::refactor::RefKind::Class, classes, refs = crate::refactor::refs_of_class);
impl_def!(crate::diseases::DiseaseDef, crate::refactor::RefKind::Disease, diseases);
impl_def!(crate::cutscenes::CutsceneDef, crate::refactor::RefKind::Cutscene, cutscenes, refs = crate::refactor::refs_of_cutscene);
impl_def!(crate::animations::AnimationDef, crate::refactor::RefKind::Animation, animations, refs = crate::refactor::refs_of_animation);
impl_def!(crate::visual::VisualScript, crate::refactor::RefKind::VisualScript, visual_scripts, refs = crate::refactor::refs_of_visual_script);
impl_def!(crate::worldmaps::WorldMapDef, crate::refactor::RefKind::WorldMap, world_maps, refs = crate::refactor::refs_of_world_map);
impl_def!(crate::vehicles::VehicleDef, crate::refactor::RefKind::Vehicle, vehicles, refs = crate::refactor::refs_of_vehicle);
impl_def!(crate::feats::FeatDef, crate::refactor::RefKind::Feat, feats, refs = crate::refactor::refs_of_feat);
impl_def!(crate::gods::GodDef, crate::refactor::RefKind::God, gods);

/// Runs `$body` with `$T` bound to the definition type of `$kind` (a
/// [`RefKind`](crate::refactor::RefKind)); `$else` for `Map` and `Skill` (a proficiency id), which
/// are no definitions.
///
/// ```ignore
/// let n = with_def_kind!(kind, |T| T::list(&db).len(), else => 0);
/// ```
#[macro_export]
macro_rules! with_def_kind {
    ($kind:expr, |$T:ident| $body:expr, else => $else:expr) => {
        match $kind {
            $crate::refactor::RefKind::Texture => {
                type $T = $crate::defs::TextureDef;
                $body
            }
            $crate::refactor::RefKind::Item => {
                type $T = $crate::defs::ItemDef;
                $body
            }
            $crate::refactor::RefKind::Prop => {
                type $T = $crate::defs::PropDef;
                $body
            }
            $crate::refactor::RefKind::Character => {
                type $T = $crate::defs::CharacterDef;
                $body
            }
            $crate::refactor::RefKind::Sound => {
                type $T = $crate::defs::SoundDef;
                $body
            }
            $crate::refactor::RefKind::Quest => {
                type $T = $crate::quest::QuestDef;
                $body
            }
            $crate::refactor::RefKind::Structure => {
                type $T = $crate::defs::StructureDef;
                $body
            }
            $crate::refactor::RefKind::Spell => {
                type $T = $crate::skills::SpellDef;
                $body
            }
            $crate::refactor::RefKind::Recipe => {
                type $T = $crate::crafting::RecipeDef;
                $body
            }
            $crate::refactor::RefKind::Achievement => {
                type $T = $crate::achievements::AchievementDef;
                $body
            }
            $crate::refactor::RefKind::Race => {
                type $T = $crate::races::RaceDef;
                $body
            }
            $crate::refactor::RefKind::Model => {
                type $T = $crate::defs::ModelDef;
                $body
            }
            $crate::refactor::RefKind::Material => {
                type $T = $crate::ground::MaterialDef;
                $body
            }
            $crate::refactor::RefKind::Scatter => {
                type $T = $crate::decor::ScatterDef;
                $body
            }
            $crate::refactor::RefKind::Font => {
                type $T = $crate::fonts::FontDef;
                $body
            }
            $crate::refactor::RefKind::Skin => {
                type $T = $crate::skin::SkinDef;
                $body
            }
            $crate::refactor::RefKind::CommonEvent => {
                type $T = $crate::common_events::CommonEventDef;
                $body
            }
            $crate::refactor::RefKind::Background => {
                type $T = $crate::backgrounds::BackgroundDef;
                $body
            }
            $crate::refactor::RefKind::Class => {
                type $T = $crate::classes::ClassDef;
                $body
            }
            $crate::refactor::RefKind::Disease => {
                type $T = $crate::diseases::DiseaseDef;
                $body
            }
            $crate::refactor::RefKind::Cutscene => {
                type $T = $crate::cutscenes::CutsceneDef;
                $body
            }
            $crate::refactor::RefKind::Animation => {
                type $T = $crate::animations::AnimationDef;
                $body
            }
            $crate::refactor::RefKind::VisualScript => {
                type $T = $crate::visual::VisualScript;
                $body
            }
            $crate::refactor::RefKind::WorldMap => {
                type $T = $crate::worldmaps::WorldMapDef;
                $body
            }
            $crate::refactor::RefKind::Vehicle => {
                type $T = $crate::vehicles::VehicleDef;
                $body
            }
            $crate::refactor::RefKind::Feat => {
                type $T = $crate::feats::FeatDef;
                $body
            }
            $crate::refactor::RefKind::God => {
                type $T = $crate::gods::GodDef;
                $body
            }
            $crate::refactor::RefKind::Skill | $crate::refactor::RefKind::Map => $else,
        }
    };
}

/// The lists by kind: generic over a [`Def`] type, or by a [`RefKind`](crate::refactor::RefKind)
/// known at run time.
impl Database {
    pub fn get<T: Def>(&self, id: &str) -> Option<&T> {
        T::list(self).iter().find(|d| d.id() == id)
    }

    pub fn get_mut<T: Def>(&mut self, id: &str) -> Option<&mut T> {
        T::list_mut(self).iter_mut().find(|d| d.id() == id)
    }

    pub fn position<T: Def>(&self, id: &str) -> Option<usize> {
        T::list(self).iter().position(|d| d.id() == id)
    }

    /// Puts `def` in: over the one with its id, or at the end. True when it replaced one.
    pub fn upsert<T: Def>(&mut self, def: T) -> bool {
        let list = T::list_mut(self);
        let replaced = match list.iter().position(|d| d.id() == def.id()) {
            Some(i) => {
                list[i] = def;
                true
            }
            None => {
                list.push(def);
                false
            }
        };
        self.reindex();
        replaced
    }

    /// Removes the definition `id`; true when there was one.
    pub fn remove<T: Def>(&mut self, id: &str) -> bool {
        let list = T::list_mut(self);
        let n = list.len();
        list.retain(|d| d.id() != id);
        let removed = list.len() != n;
        self.reindex();
        removed
    }

    /// [`Self::remove`] by kind; true when there was one.
    pub fn remove_def(&mut self, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.remove::<T>(id), else => false)
    }

    pub fn has(&self, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.get::<T>(id).is_some(), else => false)
    }

    pub fn ids_of(&self, kind: crate::refactor::RefKind) -> Vec<String> {
        crate::with_def_kind!(kind, |T| T::list(self).iter().map(|d| d.id().to_string()).collect(), else => Vec::new())
    }

    pub fn index_of(&self, kind: crate::refactor::RefKind, id: &str) -> Option<usize> {
        crate::with_def_kind!(kind, |T| self.position::<T>(id), else => None)
    }

    /// Renames the definition `old` (only it: [`crate::refactor::rename_in_db`] rewrites the
    /// references). True when there was one.
    pub fn rename(&mut self, kind: crate::refactor::RefKind, old: &str, new: &str) -> bool {
        let renamed = crate::with_def_kind!(
            kind,
            |T| match self.get_mut::<T>(old) {
                Some(d) => {
                    *d.id_mut() = new.to_string();
                    true
                }
                None => false,
            },
            else => false
        );
        self.reindex();
        renamed
    }

    /// Do `self` and `other` define `id` the same way (both missing counts as the same)?
    pub fn same(&self, other: &Database, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.get::<T>(id) == other.get::<T>(id), else => true)
    }

    /// Copies `from`'s definition of `id` in (over the one with the same id, or at the end).
    /// True when `from` has it.
    pub fn copy_from(&mut self, from: &Database, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(
            kind,
            |T| match from.get::<T>(id) {
                Some(d) => {
                    self.upsert(d.clone());
                    true
                }
                None => false,
            },
            else => false
        )
    }

    /// The definitions `id` refers to directly (none for kinds without references, or an unknown id).
    pub fn refs_of(&self, kind: crate::refactor::RefKind, id: &str) -> Vec<(crate::refactor::RefKind, String)> {
        let mut refs = crate::with_def_kind!(kind, |T| self.get::<T>(id).map(|d| d.refs()).unwrap_or_default(), else => Vec::new());
        // An item that shows on the figure needs the pieces of its style (every body's).
        if let Some(it) = self.item(id).filter(|i| kind == crate::refactor::RefKind::Item && !i.wear.is_empty()) {
            refs.extend(self.models.iter().filter(|m| m.part.as_ref().is_some_and(|p| p.style == it.wear)).map(|m| (crate::refactor::RefKind::Model, m.id.clone())));
        }
        self.texture_or_animation(refs)
    }

    /// A field that names a texture or an animation (*Play effect*, a spell's impact) reports
    /// both: the animation is kept when there is one of that id, else the sheet.
    fn texture_or_animation(&self, refs: Vec<(crate::refactor::RefKind, String)>) -> Vec<(crate::refactor::RefKind, String)> {
        use crate::refactor::RefKind::{Animation, Texture};
        let both = |id: &str| refs.iter().any(|(k, r)| *k == Texture && r == id) && refs.iter().any(|(k, r)| *k == Animation && r == id);
        let keep = |k: crate::refactor::RefKind, id: &str| match k {
            Texture if both(id) => self.animation(id).is_none(),
            Animation if both(id) => self.animation(id).is_some(),
            _ => true,
        };
        refs.iter().filter(|(k, id)| keep(*k, id)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unarmed_strike_deals_1_plus_strength_by_the_srd() {
        let w = Weapon::unarmed();
        assert_eq!((w.damage_dice().as_str(), w.damage_type), ("1", Some(crate::srd::DamageType::Bludgeoning)));
        // (With STR +3 the hit is "1+3": always 4, and a critical hit doubles no dice.)
        let dice = format!("{}{:+}", w.damage_dice(), 3);
        assert_eq!(crate::srd::Expr::parse(&dice).map(|e| e.roll(&crate::srd::dice::NoMods).total).ok(), Some(4));
        assert_eq!(crate::srd::combat::crit_dice(&dice), dice);
    }

    #[test]
    fn fights_reach_ten_feet_only_with_the_reach_property() {
        let mut w = Weapon { long: true, category: Some(WeaponCategory::Simple), ..Weapon::melee("1d6") };
        assert!(w.long && w.reach_tiles() == 1, "the SRD's spear (or a staff): carried long, reaches 5 ft");
        w.properties.push(WeaponProperty::Reach);
        assert_eq!(w.reach_tiles(), 2, "a glaive");
    }

    #[test]
    fn items_name_their_animations_or_go_by_their_kind() {
        let item = |w: &str| ron::from_str::<ItemDef>(&format!("(id: \"x\", name: \"X\", icon: \"icons/items/s_0.png\", {w})")).unwrap();
        // (The fields of files before 0.42 that are gone, damage and cooldown, are read past.)
        let weapon = |extra: &str| item(&format!("weapon: Some((damage: 2, cooldown: 0.5, arc: 60.0, knockback: 1.0{extra}))"));
        // Older files have no `anims`: estimated by the kind of weapon.
        let sword = weapon(", reach: 1.0");
        assert!(sword.anims.is_empty());
        assert_eq!(ItemAnims::of(&sword), ItemAnims { attack: "attack_1h".into(), idle: "idle_1h".into(), walk: String::new(), block: "block_weapon".into() });
        let spear = weapon(", reach: 1.9, properties: [TwoHanded]");
        assert!(spear.weapon.as_ref().unwrap().long, "an old swing reach above 1.4 tiles reads as long");
        assert_eq!((ItemAnims::of(&spear).attack.as_str(), ItemAnims::of(&spear).idle.as_str()), ("attack_thrust", "idle_spear"));
        assert_eq!(ItemAnims::of(&weapon(", long: false, properties: [TwoHanded]")).attack, "attack_2h");
        let bow = weapon(", reach: 1.0, ranged: Some((projectile: \"icons/shots/arrow.png\", speed: 400.0, range: 8.0, ammo: \"arrows\"))");
        assert_eq!((ItemAnims::of(&bow).attack.as_str(), ItemAnims::of(&bow).idle.as_str()), ("attack_bow", "idle_bow"));
        let crossbow = ItemDef { name: "Heavy Crossbow".into(), ..bow.clone() };
        assert_eq!(ItemAnims::of(&crossbow).attack, "attack_crossbow");
        // A shield blocks; a lantern in the left hand doesn't.
        assert_eq!(ItemAnims::of(&item("armor: Some((slot: Offhand, category: Some(Shield), base_ac: 2))")).block, "block_shield");
        assert!(ItemAnims::of(&item("armor: Some((slot: Offhand))")).is_empty());
        // Own names win, the empty ones are estimated; only the given ones are written.
        let own = ItemDef { anims: ItemAnims { attack: "attack_2h".into(), ..Default::default() }, ..sword };
        assert_eq!((ItemAnims::of(&own).attack.as_str(), ItemAnims::of(&own).idle.as_str()), ("attack_2h", "idle_1h"));
        let text = ron::to_string(&own).unwrap();
        assert!(text.contains("anims:(attack:\"attack_2h\")"), "{text}");
        assert_eq!(ron::from_str::<ItemDef>(&text).unwrap().anims, own.anims);
        assert!(!ron::to_string(&bow).unwrap().contains("anims"));
    }

    #[test]
    fn clip_hit_points_are_optional() {
        let old: ClipMap = ron::from_str(r#"(anim: "attack", clip: "Slash", fps: 12.0)"#).unwrap();
        assert_eq!((old.hit, old.hit_point()), (None, DEFAULT_HIT));
        assert!(!ron::to_string(&old).unwrap().contains("hit"));
        let late = ClipMap { hit: Some(0.84), ..old.clone() };
        assert_eq!(ron::from_str::<ClipMap>(&ron::to_string(&late).unwrap()).unwrap().hit, Some(0.84));
        // Kept inside the clip.
        assert_eq!(ClipMap { hit: Some(1.5), ..old }.hit_point(), 0.95);
        // Shared clip files load from older files as none, and count as the model's files.
        let m: ModelDef = ron::from_str(r#"(id: "m", file: "models/m.glb", clip_files: ["models/a.glb"])"#).unwrap();
        assert!(m.shared_clips.is_empty());
        let m = ModelDef { shared_clips: vec!["models/b.glb".into()], ..m };
        assert_eq!(m.clip_paths().collect::<Vec<_>>(), vec!["models/a.glb", "models/b.glb"]);
    }

    #[test]
    fn old_chase_behavior_loads() {
        let b: Behavior = ron::from_str("Chase(sight: 4.0)").unwrap();
        assert_eq!(b, Behavior::chase(4.0));
    }

    #[test]
    fn loot_rolls() {
        let table = vec![
            LootEntry::new("coin", 100.0, 1, 3),
            LootEntry::new("gem", 0.0, 1, 1),
            LootEntry::new("coin", 50.0, 2, 2),
            LootEntry::new("", 100.0, 1, 1),
        ];
        // rand01 = 0.4: 100% and 50% entries drop, 0% never; amounts come from `range`.
        let drops = roll_loot(&table, || 0.4, |lo, hi| hi.max(lo));
        assert_eq!(drops, vec![("coin".to_string(), 5)]);
        // rand01 = 0.6: only the 100% entry.
        assert_eq!(roll_loot(&table, || 0.6, |lo, _| lo), vec![("coin".to_string(), 1)]);
        // Old data without min / max: one item.
        let e: LootEntry = ron::from_str("(item: \"apple\", chance: 25.0)").unwrap();
        assert_eq!((e.min, e.max), (1, 1));
    }

    /// The id caches speed lookups up and can never return the wrong definition: lists edited
    /// in place without `reindex` still resolve correctly (through the linear fallback).
    #[test]
    fn index_is_never_wrong() {
        let mut db = Database::default();
        for id in ["a", "b", "c"] {
            db.items.push(ItemDef::fresh(id));
        }
        db.reindex();
        assert_eq!(db.item("b").map(|d| d.id.as_str()), Some("b"));
        // Edited in place: swapped, renamed, one removed, one added.
        db.items.swap(0, 2);
        db.items[1].id = "bee".into();
        db.items.remove(0);
        db.items.push(ItemDef::fresh("d"));
        assert_eq!(db.items.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["bee", "a", "d"]);
        assert!(db.item("c").is_none() && db.item("b").is_none());
        assert_eq!(db.item("bee").map(|d| d.id.as_str()), Some("bee"));
        assert_eq!(db.item("d").map(|d| d.id.as_str()), Some("d"));
        db.reindex();
        assert_eq!(db.item("a").map(|d| d.id.as_str()), Some("a"));
        // Equality ignores the cache.
        let mut other = db.clone();
        other.index = DefIndex::default();
        assert_eq!(db, other);
    }

    /// One generic path to every definition list, by type or by kind.
    #[test]
    fn database_by_kind() {
        use crate::refactor::RefKind;
        let mut db = Database::default();
        db.items.push(ItemDef::fresh("sword"));
        db.props.push(PropDef::fresh("chest"));
        assert!(db.has(RefKind::Item, "sword") && !db.has(RefKind::Item, "chest") && !db.has(RefKind::Map, "village"));
        assert_eq!(db.ids_of(RefKind::Prop), ["chest"]);
        assert_eq!(db.index_of(RefKind::Item, "sword"), Some(0));
        assert_eq!(db.get::<ItemDef>("sword").map(|d| d.name.as_str()), Some("New item"));
        assert!(db.rename(RefKind::Item, "sword", "blade") && !db.rename(RefKind::Item, "sword", "x"));
        assert_eq!(db.ids_of(RefKind::Item), ["blade"]);
        let mut other = Database::default();
        assert!(!other.same(&db, RefKind::Item, "blade") && other.same(&db, RefKind::Item, "nothing"));
        assert!(other.copy_from(&db, RefKind::Prop, "chest") && !other.copy_from(&db, RefKind::Prop, "nothing"));
        assert!(other.same(&db, RefKind::Prop, "chest"));
        assert!(other.upsert(PropDef { name: "Box".into(), ..PropDef::fresh("chest") }));
        assert_eq!(other.props.len(), 1);
        assert!(other.remove::<PropDef>("chest") && other.props.is_empty());
        assert_eq!(<ItemDef as Def>::KIND, RefKind::Item);
        assert!(RefKind::DEFS.iter().all(|k| db.ids_of(*k).len() <= 1));
    }

    /// Sheets of older files are 1x; 1x isn't written out, 2x round-trips.
    #[test]
    fn sheet_scale() {
        let s: TextureDef = ron::from_str(r#"(id: "s", image: "textures/s.png", frame_w: 32, frame_h: 48)"#).unwrap();
        assert_eq!(s.scale, 1);
        assert!(!ron::to_string(&s).unwrap().contains("scale"));
        let hd = TextureDef { scale: 2, ..TextureDef::new("hd", "textures/hd.png", 64, 96) };
        let back: TextureDef = ron::from_str(&ron::to_string(&hd).unwrap()).unwrap();
        assert_eq!(back, hd);
    }

    /// Weapons of files before 0.42 read without their real-time numbers (damage, cooldown, crit,
    /// knockback): what is left is the SRD's; an improvised weapon without dice does 1d4.
    #[test]
    fn weapons_of_older_files_read_without_the_real_time_numbers() {
        let w: Weapon = ron::from_str("(damage: 2, dice: \"1d6\", cooldown: 0.4, crit: 0.1, knockback: 1.0, arc: 60.0, two_handed: false)").unwrap();
        assert_eq!(w, Weapon::melee("1d6"));
        assert_eq!(ron::from_str::<Weapon>("(damage: 3)").unwrap().damage_dice(), "1d4");
        assert!(!ron::to_string(&Weapon::melee("1d8")).unwrap().contains("long"), "only a long weapon says so");
    }

    /// Characters of files before 0.42: `max_hp` above 0 reads as a combatant, the real-time
    /// fields (damage, defense, weapon, touch effect, wind-up, XP) are read past.
    #[test]
    fn characters_of_older_files_read_their_hit_points_as_combatant() {
        let old = |hp: i32| ron::from_str::<CharacterDef>(&format!("(id: \"c\", name: \"C\", max_hp: {hp}, damage: 2, defense: 1, weapon: None, xp: 25, windup: 0.5)")).unwrap();
        assert!(old(12).combatant && !old(0).combatant);
        let new: CharacterDef = ron::from_str("(id: \"c\", name: \"C\", combatant: true)").unwrap();
        assert!(new.combatant);
        assert!(ron::to_string(&new).unwrap().contains("combatant:true"));
    }

    /// Chasers of older files fight as a group and alert their kind within 6 tiles, like
    /// `Behavior::chase`; both can be switched off.
    #[test]
    fn chase_group_defaults() {
        let b: Behavior = ron::from_str("Chase(sight: 4.0)").unwrap();
        assert_eq!(b, Behavior::chase(4.0));
        let Behavior::Chase { group, alert, .. } = b else { panic!() };
        assert!(group && alert == 6.0);
        let b: Behavior = ron::from_str("Chase(sight: 4.0, group: false, alert: 0.0)").unwrap();
        assert!(matches!(b, Behavior::Chase { group: false, alert: 0.0, .. }));
    }

    /// `Default` is what a file entry with only the required fields loads as (so tests and the
    /// editor can write `..Default::default()`), and `fresh` is the editor's "+ New" value.
    #[test]
    fn props_with_a_model_turn() {
        use crate::entity::Facing;
        let mut p = PropDef { hitbox: [64.0, 30.0], ..PropDef::fresh("cart") };
        assert!(!p.turns());
        assert_eq!(p.hitbox_facing(Facing::Left), [64.0, 30.0]);
        p.model = "cart_3d".into();
        assert!(p.turns() && p.model_at(0) == "cart_3d");
        assert_eq!((p.hitbox_facing(Facing::Left), p.hitbox_facing(Facing::Up)), ([30.0, 64.0], [64.0, 30.0]));
        p.states.push(PropState { name: "broken".into(), texture: TextureRef::new("s", 1), solid: false, light: None, model: "cart_broken".into(), hours: None });
        assert_eq!((p.model_at(1).as_ref(), p.model_at(5).as_ref()), ("cart_broken", "cart_3d"));
    }

    /// A bed turned a quarter is lain on turned with it: the spot turns about the hitbox's
    /// middle as the model does, the head's side turns too. One that only mirrors keeps its spot.
    #[test]
    fn a_turned_bed_turns_its_use_spot() {
        use crate::entity::Facing;
        // A bed 32 wide and 64 deep; the sleeper's feet 8 px above the foot end, head Up.
        let spot = UseSpot { pose: Pose::Lie, offset: [0.0, -8.0], facing: Facing::Up, ..Default::default() };
        let mut bed = PropDef { hitbox: [32.0, 64.0], use_spot: Some(spot), ..PropDef::fresh("bed") };
        assert_eq!(bed.use_spot_facing(Facing::Right), Some(([0.0, -8.0], Facing::Up)), "a picture only mirrors");
        bed.model = "bed_3d".into();
        assert_eq!(bed.use_spot_facing(Facing::Down), Some(([0.0, -8.0], Facing::Up)));
        // (Its middle 32 px above the feet unturned, 16 turned a quarter: 24 px from the middle,
        // towards the foot end.)
        assert_eq!(bed.use_spot_facing(Facing::Right), Some(([24.0, -16.0], Facing::Left)));
        assert_eq!(bed.use_spot_facing(Facing::Left), Some(([-24.0, -16.0], Facing::Right)));
        assert_eq!(bed.use_spot_facing(Facing::Up), Some(([0.0, -56.0], Facing::Down)));
        // A chair facing Down, turned to face Left.
        let chair = PropDef { hitbox: [24.0, 24.0], model: "chair_3d".into(), use_spot: Some(UseSpot { offset: [0.0, -4.0], ..Default::default() }), ..PropDef::fresh("chair") };
        assert_eq!(chair.use_spot_facing(Facing::Left).map(|s| s.1), Some(Facing::Left));
        assert_eq!(PropDef::fresh("rock").use_spot_facing(Facing::Left), None);
    }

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

    #[test]
    fn states_by_the_hour() {
        let state = |name: &str, hours: Option<[f32; 2]>| PropState { name: name.into(), texture: TextureRef::new("s", 1), solid: false, light: None, model: String::new(), hours };
        // A window: its first state by day, dusk from 18 to 21, night from 21 over midnight to 6.
        let window = PropDef { states: vec![state("dusk", Some([18.0, 21.0])), state("night", Some([21.0, 6.0]))], ..PropDef::fresh("w") };
        assert!(window.has_hours());
        let at = |h: f32| window.state_name(window.state_at_hour(h)).to_string();
        assert_eq!([at(12.0), at(18.0), at(20.99), at(21.0), at(23.5), at(0.0), at(2.0), at(5.99), at(6.0)], ["default", "dusk", "dusk", "night", "night", "night", "night", "night", "default"]);
        assert_eq!(at(26.0), "night", "hours past 24 are the next day's");
        // What an event or a script chose wins; the first state lets the clock decide; no clock
        // (the editor without its hour) shows what was chosen.
        assert_eq!((window.shown_state(0, Some(2.0)), window.shown_state(1, Some(2.0)), window.shown_state(0, Some(12.0)), window.shown_state(0, None)), (2, 1, 0, 0));
        // Without hours: as before, whatever the clock.
        let lamp = PropDef { states: vec![state("lit", None)], ..PropDef::fresh("l") };
        assert!(!lamp.has_hours());
        assert_eq!((lamp.shown_state(0, Some(2.0)), lamp.shown_state(1, Some(2.0))), (0, 1));
        // Equal ends hold no hour; a range may run up to 24.
        assert!(!in_hours(5.0, [5.0, 5.0]) && in_hours(23.0, [20.0, 24.0]) && !in_hours(0.0, [20.0, 24.0]));
        // Older files load, and a state without hours writes none.
        let old: PropState = ron::from_str(r#"(name: "lit", texture: (texture: "s", frame: 1))"#).unwrap();
        assert_eq!(old.hours, None);
        assert!(!ron::to_string(&old).unwrap().contains("hours"));
        let new: PropState = ron::from_str(r#"(name: "night", texture: (texture: "s", frame: 1), hours: Some((21.0, 6.0)))"#).unwrap();
        assert_eq!(new.hours, Some([21.0, 6.0]));
    }

    #[test]
    fn shop_prices() {
        let mut db = Database::default();
        for (id, value) in [("apple", 3), ("rock", 0), ("coin", 1)] {
            db.items.push(ItemDef { id: id.into(), name: id.into(), value, ..Default::default() });
        }
        let spec = ShopSpec { items: vec![ShopEntry::new("apple", 2, 10)], ..Default::default() };
        // Own price wins over the item's value; unlisted items use their value.
        assert_eq!(ShopSpec::buy_price(&spec.items, "apple", &db), 10);
        assert_eq!(ShopSpec::buy_price(&[], "apple", &db), 3);
        // Sells at 50 %, at least 1; worthless items and the currency can't be sold.
        assert_eq!(spec.sell_price(&spec.items, "apple", &db), Some(5));
        assert_eq!(spec.sell_price(&[], "apple", &db), Some(1));
        assert_eq!(spec.sell_price(&[], "rock", &db), None);
        assert_eq!(spec.sell_price(&[], "coin", &db), None);
        let closed = ShopSpec { sell_rate: 0, ..spec.clone() };
        assert_eq!(closed.sell_price(&spec.items, "apple", &db), None);
        // Older files without the new fields still load.
        let old: ShopSpec = ron::from_str("(items: [(item: \"apple\")])").unwrap();
        assert_eq!((old.currency.as_str(), old.sell_rate, old.open_on_talk, old.items[0].count), ("coin", 50, true, 1));
    }

    #[test]
    fn shop_prices_of_dear_things_do_not_overflow() {
        let mut db = Database::default();
        db.items.push(ItemDef { id: "gp".into(), name: "gp".into(), coin_cp: 100, ..Default::default() });
        for (id, value) in [("crown", 1_000_000), ("star", u32::MAX / 10)] {
            db.items.push(ItemDef { id: id.into(), name: id.into(), value, ..Default::default() });
        }
        let spec = ShopSpec { currency: "gp".into(), items: vec![ShopEntry::new("star", 1, u32::MAX / 10)], ..Default::default() };
        // A million gold pieces: 100,000,000 cp asked, half of it paid (times 50 is past u32).
        assert_eq!(spec.price(&[], "crown", &db), 100_000_000);
        assert_eq!(spec.sell_price(&[], "crown", &db), Some(50_000_000));
        // Past what u32 holds: as much as it holds.
        assert_eq!(spec.price(&[], "star", &db), u32::MAX);
        assert_eq!(spec.price(&spec.items, "star", &db), u32::MAX);
        assert_eq!(spec.sell_price(&spec.items, "star", &db), Some(u32::MAX / 2));
        let full = ShopSpec { sell_rate: 200, ..spec.clone() };
        assert_eq!(full.sell_price(&spec.items, "star", &db), Some(u32::MAX));
    }

    #[test]
    fn multi_cell_textures() {
        // Older definitions have no size: single cell.
        let old: TextureRef = ron::from_str(r#"(texture: "props", frame: 3)"#).unwrap();
        assert_eq!(old.cells(), (1, 1));
        let big = TextureRef::block("props", 24, 3, 4);
        let s = ron::to_string(&big).unwrap();
        assert_eq!(ron::from_str::<TextureRef>(&s).unwrap(), big);
        // Single-cell pictures don't write the size fields.
        assert!(!ron::to_string(&TextureRef::new("items", 1)).unwrap().contains("w:"));
        assert_eq!(TextureRef::default().cells(), (1, 1));
    }

    #[test]
    fn weapons_and_armor() {
        let mut item: ItemDef = ron::from_str(r#"(id: "cap", name: "Cap", icon: "icons/items/items_0.png")"#).unwrap();
        assert_eq!(item.equip_slot(), None);
        assert_eq!(item.max_stack, crate::inventory::DEFAULT_STACK);
        item.armor = Some(Armor::clothing(EquipSlot::Head));
        assert_eq!(item.equip_slot(), Some(EquipSlot::Head));
        item.weapon = Some(Weapon::melee("1d4"));
        assert_eq!(item.equip_slot(), Some(EquipSlot::Weapon));
    }

    #[test]
    fn ammunition_of_a_kind_fits_its_weapons() {
        let item = |id: &str, srd: &str| ItemDef { srd: srd.into(), ..ItemDef::fresh(id) };
        let mut bow = item("bow", "shortbow");
        bow.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: "arrows".into(), long_range: 0.0 }));
        let mut db = Database { items: vec![bow, item("arrows", "arrow"), item("arrow-plus-1", "arrow"), item("bolts", "crossbow-bolt"), item("pebble", ""), item("relic", "")], ..Default::default() };
        db.reindex();
        assert!(db.ammo_fits("arrow-plus-1", "arrows"), "+1 arrows are arrows");
        assert!(db.ammo_fits("arrows", "arrows"));
        assert!(!db.ammo_fits("bolts", "arrows"));
        assert!(!db.ammo_fits("arrows", ""), "a weapon without ammunition takes none");
        assert_eq!(db.slot_of("arrow-plus-1"), Some(EquipSlot::Ammo));
        assert_eq!(db.slot_of("bolts"), Some(EquipSlot::Ammo), "the SRD's ammunition without a weapon here");
        assert_eq!(db.slot_of("pebble"), None);
        assert_eq!(db.slot_of("bow"), Some(EquipSlot::Weapon));
        // A project's own ammunition: what one of its weapons shoots.
        db.items[0].weapon.as_mut().unwrap().ranged.as_mut().unwrap().ammo = "relic".into();
        assert_eq!(db.slot_of("relic"), Some(EquipSlot::Ammo));
        assert_eq!(EquipSlot::parse("quiver"), Some(EquipSlot::Ammo));
    }

    #[test]
    fn relockable_locks() {
        // A lock that doesn't say it relocks can't be relocked.
        let old: LockSpec = ron::from_str(r#"(key: "key", on_unlock: ToState(state: "open"))"#).unwrap();
        assert!(old.consume_key && !old.relock && !old.can_relock());
        let gate = LockSpec { relock: true, ..old.clone() };
        assert!(gate.can_relock());
        // Props that disappear when unlocked can't come back.
        assert!(!LockSpec { on_unlock: OnUnlock::Disappear, ..gate }.can_relock());
    }

    #[test]
    fn prop_states() {
        // A gate with a closed and an open state, its lock switching it to the open one.
        let gate: PropDef = ron::from_str(
            r#"(id: "gate", name: "Gate", texture: (texture: "props", frame: 3), solid: true, default_state: "closed",
                states: [(name: "open", texture: (texture: "props", frame: 15), solid: false)],
                lock: Some((key: "key", on_unlock: ToState(state: "open"))))"#,
        )
        .unwrap();
        assert_eq!(gate.state_names(), vec!["closed", "open"]);
        assert_eq!(gate.lock.as_ref().unwrap().on_unlock, OnUnlock::ToState { state: "open".into() });
        let (look, solid) = gate.state_look(1);
        assert_eq!((look.frame, solid), (15, false));
        assert!(gate.state_look(0).1);
        assert_eq!(gate.state_index(""), Some(0));
    }
}

#[cfg(test)]
mod furniture_tests {
    use super::*;

    #[test]
    fn use_spots_in_ron() {
        // Props from before furniture have none; a minimal spot gets the defaults.
        let p: PropDef = ron::from_str("(id: \"bed\", name: \"Bed\", texture: (texture: \"props\", frame: 0))").unwrap();
        assert!(p.use_spot.is_none());
        let s: UseSpot = ron::from_str("(pose: Lie)").unwrap();
        assert_eq!((s.pose, s.sleep_until, s.cover.texture.as_str()), (Pose::Lie, 7.0, ""));
        assert!(!ron::to_string(&p).unwrap().contains("use_spot"));
        // A bed of before 0.40 (only its hour) is a long rest; the switch is written only when off.
        let old: UseSpot = ron::from_str("(pose: Lie, sleep_until: 7.0)").unwrap();
        assert!(old.long_rest && UseSpot::default().long_rest);
        assert!(!ron::to_string(&old).unwrap().contains("long_rest"));
        let until = UseSpot { long_rest: false, ..old };
        let back: UseSpot = ron::from_str(&ron::to_string(&until).unwrap()).unwrap();
        assert!(!back.long_rest && ron::to_string(&until).unwrap().contains("long_rest:false"));
    }
}

#[cfg(test)]
mod use_on_tests {
    use super::*;

    #[test]
    fn items_default_to_the_player() {
        let old: ItemDef = ron::from_str(r#"(id: "potion", name: "Red Potion", icon: "icons/items/items_1.png")"#).unwrap();
        assert_eq!(old.use_on, UseTarget::Player);
        assert!(!ron::to_string(&old).unwrap().contains("use_on"), "the default isn't written");
        let d = ItemDef { use_on: UseTarget::Choose, ..old };
        let back: ItemDef = ron::from_str(&ron::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.use_on, UseTarget::Choose);
    }
}

#[cfg(test)]
mod gather_tests {
    use super::*;

    #[test]
    fn gathering_props_in_ron() {
        let old: PropDef = ron::from_str(r#"(id: "rock", name: "Rock", texture: (texture: "props", frame: 0))"#).unwrap();
        assert!(old.gather.is_none() && old.regrow.is_none());
        let p: PropDef = ron::from_str(r#"(id: "vein", name: "Vein", texture: (texture: "props", frame: 0), gather: Some((tool: "pickaxe", loot: [(item: "ore", chance: 100.0)], then_state: "mined out")), regrow: Some((from: "mined out", hours: 72.0)))"#).unwrap();
        let g = p.gather.unwrap();
        assert_eq!((g.hits, g.tool.as_str(), g.then_state.as_str()), (3, "pickaxe", "mined out"));
        assert_eq!(p.regrow.unwrap().to, "", "\"\" = back to the default state");
    }
}

#[cfg(test)]
mod crop_tests {
    use super::*;

    #[test]
    fn crop_stages_over_time() {
        let st = |h: f32| CropStage { texture: TextureRef::new("props", 0), hours: h };
        let c = Crop { stages: vec![st(8.0), st(16.0), st(99.0)], harvest: vec![] };
        assert_eq!(c.grow_hours(), 24.0, "the ripe stage's hours don't count");
        assert_eq!((c.stage_at(0.0), c.stage_at(7.9), c.stage_at(8.0), c.stage_at(23.9)), (Some(0), Some(0), Some(1), Some(1)));
        assert!(!c.is_ripe(23.9) && c.is_ripe(24.0) && c.is_ripe(500.0));
        assert_eq!(Crop::default().stage_at(5.0), None);
        // Old items and props have no crop / plot; a saved plot keeps its planting.
        let it: ItemDef = ron::from_str(r#"(id: "seed", name: "Seed", icon: "icons/items/items_0.png")"#).unwrap();
        assert!(it.crop.is_none());
        let p: PropDef = ron::from_str(r#"(id: "soil", name: "Soil", texture: (texture: "props", frame: 0))"#).unwrap();
        assert!(!p.plot);
        let st: crate::state::EntityState = ron::from_str(r#"(active: true, x: 1.0, y: 2.0, facing: Down, planted: Some((seed: "wheat_seeds", at: 30.5)))"#).unwrap();
        assert_eq!(st.planted.unwrap().bonus, 0.0);
    }
}

#[cfg(test)]
mod held_scale_tests {
    use super::*;

    #[test]
    fn held_scale_is_one_unless_said() {
        // A model without the field holds things at their own size, and says nothing of it when written.
        let m: ModelDef = ron::from_str(r#"(id: "hero", file: "models/hero.glb")"#).unwrap();
        assert_eq!(m.held_scale, 1.0);
        assert!(!ron::to_string(&m).unwrap().contains("held_scale"));
        assert_eq!(ModelDef::new("hero", "models/hero.glb").held_scale, 1.0);
        // A small body's hands hold smaller things.
        let h: ModelDef = ron::from_str(r#"(id: "halfling", file: "models/halfling_m.glb", held_scale: 0.72)"#).unwrap();
        assert_eq!(h.held_scale, 0.72);
        assert!(ron::to_string(&h).unwrap().contains("held_scale:0.72"));
    }
}
