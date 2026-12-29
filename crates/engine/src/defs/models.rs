//! 3D models: a character's or prop's ([`ModelDef`], its clips, pieces and cloth), a held item's ([`ItemModel`]) and the look
//! chosen for a character ([`Appearance`]).

use super::*;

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
    /// Cloth that swings, on a piece worn by figures: a long skirt or a cloak (a sheet of cloth), hair, a beard, a tail (chains of
    /// bones). The clip doesn't pose it: it moves each frame as the figure walks, turns and stops, pulled by gravity and
    /// kept out of the body by its colliders. What of the piece is cloth, its model says by bones named `Sway…`, or this says by the
    /// bone it hangs from. None: everything stays as it was built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sway: Option<Sway>,
}

/// How a piece's cloth swings ([`ModelDef::sway`]). Its cloth is what the bones named `Sway…` move: a chain of them hangs from the first
/// whose parent is a bone of the body (the fastening, which moves with the body), down through its children; chains side by side are
/// joined in the order of their names. For a file without such bones it is what lies below the bone [`Sway::hangs_from`]. Skirts and
/// cloaks move as sheets of points (`render/cloth.rs`), the rest on the chains (`render/sway.rs`).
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
    /// How it moves: as one sheet of cloth, or its chains each on its own. Left to itself a skirt, a cloak and what hangs from a bone
    /// named here are sheets, everything else (hair, a beard, a tail) hangs on its chains.
    #[serde(default, skip_serializing_if = "SwayForm::is_auto")]
    pub form: SwayForm,
    /// For a piece whose file has no `Sway…` bones: the bone of the body its cloth hangs from (`Hips` for a skirt, `Spine02` for a cloak).
    /// All of the piece that lies below that bone's joint is then one sheet of cloth.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hangs_from: String,
    /// What it can't go through: round shapes along bones of the body (the thighs, the shins, the
    /// arms, the torso). The ground is always one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colliders: Vec<SwayCollider>,
}

impl Default for Sway {
    fn default() -> Self {
        Sway { stiffness: sway_stiffness(), damping: sway_damping(), gravity: 1.0, radius: sway_radius(), across: sway_across(), closed: false, form: SwayForm::Auto, hangs_from: String::new(), colliders: Vec::new() }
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

/// How the cloth of a piece moves ([`Sway::form`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SwayForm {
    /// A skirt (its chains close round), a cloak (the slot `cloak`) and what hangs from a named bone move as a sheet, the rest as chains.
    #[default]
    Auto,
    /// As one sheet: a grid of points laid over the cloth, which folds, swings on and is held out of the legs and the body.
    Sheet,
    /// Each chain of bones on its own: hair, a tail, tassels.
    Chains,
}

impl SwayForm {
    fn is_auto(&self) -> bool {
        *self == SwayForm::Auto
    }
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
    /// Where it sits otherwise than its file has it: moved, turned and sized on a bone, for every body or for one alone. A body with an
    /// entry of its own goes by that one, any other by the entry for every body. Empty: it sits as it was built.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fitted: Vec<PartFit>,
}

/// How a piece is moved, turned and sized on a body ([`ModelPart::fitted`]). All of the piece goes along, and it still follows every clip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PartFit {
    /// The body (a model id) it is for; empty: every body without an entry of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// The bone it is set by (`Head`; upper or lower case alike): the piece is turned and sized about its joint, along its axes. Empty:
    /// the bone that moves most of the piece.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bone: String,
    /// How far it is moved along the bone's X, Y and Z, in parts of the body's standing height (0.01 is about 2 cm on a person): the same
    /// on a tall body and a short one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub offset: [f32; 3],
    /// How far it is turned about the bone's X, Y and Z.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub turn: [f32; 3],
    /// How large it is against its size as built, the same every way.
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub scale: f32,
}

impl Default for PartFit {
    fn default() -> Self {
        PartFit { body: String::new(), bone: String::new(), offset: [0.0; 3], turn: [0.0; 3], scale: 1.0 }
    }
}

impl PartFit {
    /// Whether the piece sits as it was built.
    pub fn as_built(&self) -> bool {
        self.offset == [0.0; 3] && self.turn == [0.0; 3] && self.scale == 1.0
    }
}

impl ModelPart {
    /// The fit it has on body `body`: the body's own, else the one for every body.
    pub fn fit_on(&self, body: &str) -> Option<&PartFit> {
        self.fitted.iter().find(|f| !f.body.is_empty() && f.body == body).or_else(|| self.fitted.iter().find(|f| f.body.is_empty()))
    }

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
    /// The clip is drawn the way it was made. Off: the game turns the whole clip so that hips and shoulders face the front on
    /// average, which puts bought clips right that stand turned to one side. On: it is not turned at all, for a clip whose figure is
    /// meant to face elsewhere or lies on its side. Clips made in the editor have it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub as_made: bool,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_hit_points_are_optional() {
        let old: ClipMap = ron::from_str(r#"(anim: "attack", clip: "Slash", fps: 12.0)"#).unwrap();
        assert_eq!((old.hit, old.hit_point()), (None, DEFAULT_HIT));
        assert!(!ron::to_string(&old).unwrap().contains("hit"));
        let late = ClipMap { hit: Some(0.84), ..old.clone() };
        assert_eq!(ron::from_str::<ClipMap>(&ron::to_string(&late).unwrap()).unwrap().hit, Some(0.84));
        // Turned to the front unless it is said, and nothing of it written then.
        assert!(!old.as_made && !ron::to_string(&old).unwrap().contains("as_made"));
        let made = ClipMap { as_made: true, ..old.clone() };
        assert_eq!(ron::from_str::<ClipMap>(&ron::to_string(&made).unwrap()).unwrap(), made);
        // Kept inside the clip.
        assert_eq!(ClipMap { hit: Some(1.5), ..old }.hit_point(), 0.95);
        // Shared clip files load from older files as none, and count as the model's files.
        let m: ModelDef = ron::from_str(r#"(id: "m", file: "models/m.glb", clip_files: ["models/a.glb"])"#).unwrap();
        assert!(m.shared_clips.is_empty());
        let m = ModelDef { shared_clips: vec!["models/b.glb".into()], ..m };
        assert_eq!(m.clip_paths().collect::<Vec<_>>(), vec!["models/a.glb", "models/b.glb"]);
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

#[cfg(test)]
mod part_fit_tests {
    use super::*;

    #[test]
    fn a_piece_says_nothing_of_a_fit_it_has_not() {
        let old: ModelDef = ron::from_str(r#"(id: "helm", file: "models/helm.glb", part: Some((slot: "headwear", fits: ["hero", "dwarf"])))"#).unwrap();
        let part = old.part.clone().unwrap();
        assert!(part.fitted.is_empty() && part.fit_on("hero").is_none());
        assert!(!ron::to_string(&old).unwrap().contains("fitted"));
        // Only what was changed is written; one for a body goes before the one for all.
        let every = PartFit { bone: "Head".into(), offset: [0.0, 0.02, 0.0], ..Default::default() };
        let own = PartFit { body: "dwarf".into(), scale: 1.1, ..Default::default() };
        let part = ModelPart { fitted: vec![every.clone(), own.clone()], ..part };
        let written = ron::to_string(&part).unwrap();
        assert!(!written.contains("turn") && written.matches("scale").count() == 1 && written.matches("body").count() == 1, "{written}");
        assert_eq!(ron::from_str::<ModelPart>(&written).unwrap(), part);
        assert_eq!((part.fit_on("hero"), part.fit_on("dwarf")), (Some(&every), Some(&own)));
        assert_eq!(ron::from_str::<PartFit>("()").unwrap(), PartFit::default());
        assert!(PartFit::default().as_built() && !own.as_built());
    }
}
