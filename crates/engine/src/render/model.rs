//! 3D models posed for drawing. A pose (model, colours, gear, animation frame, facing) is put
//! together once: the skinned model, the pieces it wears, the held items' models at its hands and
//! a carried prop's model in front, turned to its facing for the isometric view (30° from above,
//! portraits 20°). The world in three dimensions draws it live ([`Cell::live`]: its meshes and
//! their bones go into the scene, `render/scene3d.rs`), as do the game's windows (portraits, the
//! creator); the editor's pictures of figures (thumbnails, workshops), contact sheets and busts are
//! the same meshes drawn once through the scene's pass into a picture of their own ([`Cell`]'s
//! picture, its colours premultiplied by their alpha), kept until [`PICTURES_MB`] of them is
//! reached, the oldest going first.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use gfx::material::{BlendFactor, BlendState, BlendValue, Equation};
use gfx::prelude::*;
use gfx::texture::Wrap;

use crate::defs::{Appearance, ClipMap, Database, HoldStyle, ModelDef, DEFAULT_HIT};
use crate::entity::Facing;
use crate::hands::{Hand, InHand};
use crate::model::{hold_rotation, Model};

/// Image pixels per world pixel of a model's standard frame (its layout: [`Models::frame_size`],
/// pictures made from models, portraits, contact sheets, live poses). The editor's pictures may
/// ask for more ([`Models::picture`]).
pub const PX: f32 = 2.0;

/// The largest side of a picture a pose is rendered into (supersampled, it is twice its cell's):
/// what every graphics device takes. A bigger pose is rendered at a lower density.
const RENDER_MAX: u32 = 4096;
/// Camera elevation (degrees): the isometric view's 30° from above (a 2:1 ground, `render::iso`).
pub const ELEVATION: f32 = 30.0;
/// Portraits (busts) look at the face from a little above.
const BUST_ELEVATION: f32 = 20.0;
/// Figures turn this much against the world, so the world's axes run along the isometric
/// view's diamonds (south = down-left on the screen).
pub const ISO_TURN: f32 = -std::f32::consts::FRAC_PI_4;
/// Feet this many image pixels above a frame's bottom (room for the shadow).
const FEET_MARGIN: f32 = 4.0;
/// How much memory the pictures of poses ([`Models::picture`]) may take on the graphics card
/// (MB, RGBA); past it the ones drawn from longest ago go (they are drawn again when asked for).
pub const PICTURES_MB: usize = 96;
/// New pictures of poses drawn per frame at most (the rest wait a frame, shown as a nearby pose).
pub const RENDERS_PER_FRAME: u32 = 24;

/// An item lying on the ground is drawn this much larger than in the hand (seen and clicked
/// more easily among the things around it), and its longest side at least [`LYING_MIN`] world
/// pixels (a ring, a coin, a key are told apart).
pub const LYING_SCALE: f32 = 1.25;
pub const LYING_MIN: f32 = 10.0;
/// Model ids of items lying on the ground start with this: `@lying:<item id>`, a still model made
/// from the item's own 3D model when it is first drawn ([`lying_id`]).
const LYING: &str = "@lying:";

/// The model id an item with a 3D model is drawn as while it lies on the ground: give it to
/// [`Models::pose`] as a look's model.
pub fn lying_id(item: &str) -> String {
    format!("{LYING}{item}")
}

/// What a character holds: the weapon (or the tool it uses), its left-hand item, a carried prop.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Gear {
    pub weapon: Option<String>,
    pub offhand: Option<String>,
    pub carrying: String,
    /// A backpack (`EquipSlot::Back`): its model on the upper back.
    pub back: Option<String>,
    /// In combat (`runtime/battle.rs`): the weapon's stance and a one-handed weapon in the hand;
    /// out of it the plain idle and walk, and a one-handed weapon hangs at the hip, a two-handed one across the back.
    pub ready: bool,
    /// Worn items whose [`crate::defs::ItemDef::wear`] may show on the figure: clothing, body
    /// armour, cloak, headgear, in that order (a later one takes a slot from an earlier one).
    pub worn: Vec<String>,
    /// In bed ([`Gear::on_furniture`] with [`crate::defs::Pose::Lie`]): what goes over the clothes
    /// is taken off; [`parts_of`] then shows only clothing.
    pub lying: bool,
    /// A weapon that just left the hand (thrown) and still chooses the attack clip, whose swing plays
    /// out with the hand empty ([`Models::anim_for`]).
    pub swing: Option<String>,
    /// The attack being made is a melee one (a stat block's blade) while a ranged weapon is in hand: its clip is a
    /// one-handed swing (`attack_1h`, else the plain `attack`), not the bow's draw ([`Models::anim_for`]).
    pub melee: bool,
}

impl Gear {
    /// From equipment, a carried prop and the tool in use (it replaces the weapon).
    pub fn of(eq: &crate::state::Equipment, carrying: &str, tool: Option<&str>) -> Gear {
        use crate::defs::EquipSlot;
        Gear {
            weapon: tool.or(eq.item(EquipSlot::Weapon)).map(str::to_string),
            offhand: eq.item(EquipSlot::Offhand).map(str::to_string),
            carrying: carrying.to_string(),
            back: eq.item(EquipSlot::Back).map(str::to_string),
            ready: false,
            worn: [EquipSlot::Clothing, EquipSlot::Body, EquipSlot::Feet, EquipSlot::Hands, EquipSlot::Cloak, EquipSlot::Head].into_iter().filter_map(|s| eq.item(s)).map(str::to_string).collect(),
            lying: false,
            swing: None,
            melee: false,
        }
    }

    /// What a figure using furniture in `pose` shows of this gear: everything it wears (the same
    /// pieces as standing) and its backpack; sitting, also a weapon that hangs at the hip out of
    /// combat; nothing in its hands (no carried prop, no drawn, long or two-handed weapon, no
    /// shield). Lying in a bed: only its clothes, no armour, headgear or cloak (the worn items of the
    /// clothing slot; with none, the clothes of its look or its body: see [`parts_of`]).
    pub fn on_furniture(&self, db: &Database, pose: crate::defs::Pose) -> Gear {
        let worn = Gear { worn: self.worn.clone(), ..Gear::default() };
        if pose == crate::defs::Pose::Lie {
            let clothes = self.worn.iter().filter(|i| db.item(i).and_then(|d| d.equip_slot()) == Some(crate::defs::EquipSlot::Clothing)).cloned().collect();
            return Gear { worn: clothes, lying: true, ..Gear::default() };
        }
        let rest = Gear { ready: false, ..self.clone() };
        Gear { weapon: sheathed(db, &rest, "sit").map(str::to_string), offhand: sheathed_offhand(db, &rest, "sit").map(str::to_string), back: self.back.clone(), ..worn }
    }

    pub fn equipment(&self) -> crate::state::Equipment {
        use crate::inventory::ItemStack;
        let one = |i: &Option<String>| i.as_ref().map(|i| ItemStack::new(i, 1));
        crate::state::Equipment { weapon: one(&self.weapon), offhand: one(&self.offhand), back: one(&self.back), ..Default::default() }
    }
}

/// A pose to draw: which frame of which animation, facing where, holding what.
#[derive(Clone, Debug)]
pub struct PoseReq<'a> {
    pub look: &'a Appearance,
    pub gear: &'a Gear,
    /// "walk", "idle", "attack", "hurt" or an extra animation ("sit", "fish"…).
    pub anim: &'a str,
    /// Seconds into the animation (looping), or for one-shots the fraction 0..1 when `once`.
    pub time: f32,
    pub once: bool,
    pub facing: Facing,
    /// Turned a further 45° from `facing` (-1, 0, 1; positive turns as from down towards right):
    /// characters walking diagonally ([`diagonal_turn`]).
    pub turn: i8,
    /// A portrait: the head and shoulders close up ([`BUST`] pixels square, the rest pose).
    pub bust: bool,
}

/// The extra turn of a character that faces `facing` and moves along `heading` (screen
/// pixels): -1 or 1 when the heading is one of the four diagonals next to the facing, else 0.
pub fn diagonal_turn(facing: Facing, heading: Vec2) -> i8 {
    if heading.length_squared() < 1e-6 {
        return 0;
    }
    // Eighths of a turn, as `facing_yaw` counts them: 0 down, 2 right, 4 up, -2 left.
    let k = (heading.x.atan2(heading.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    let f = (facing_yaw(facing) / std::f32::consts::FRAC_PI_4).round() as i32;
    let d = (k - f).rem_euclid(8);
    match d {
        1 => 1,
        7 => -1,
        _ => 0,
    }
}

/// The compass direction a pose shows (for `status`): `s`, `se`, `e`, `ne`, `n`, `nw`, `w`, `sw`.
pub fn compass(facing: Facing, turn: i8) -> &'static str {
    let f = (facing_yaw(facing) / std::f32::consts::FRAC_PI_4).round() as i32;
    ["s", "se", "e", "ne", "n", "nw", "w", "sw"][(f + turn as i32).rem_euclid(8) as usize]
}

/// The model characters without one of their own are drawn as (a project may have its own).
pub const MANNEQUIN: &str = "mannequin";
const BUILTIN: &str = "<engine>/mannequin.glb";
const BUILTIN_CLIPS: &str = "<engine>/mannequin_clips.glb";
const MANNEQUIN_GLB: &[u8] = include_bytes!("../../models/mannequin.glb");
const MANNEQUIN_CLIPS: &[u8] = include_bytes!("../../models/mannequin_clips.glb");

/// Size of a bust render (image pixels, square).
pub const BUST: u32 = 64;

/// What a model plays for a figure animation: (animation, time, once). `now`: the clock in
/// seconds (idle and extra animations loop on it).
pub fn anim_req(anim: super::character::Anim, now: f32) -> (&'static str, f32, bool) {
    use super::character::{Anim, LAYOUT_FRAMES};
    match anim {
        Anim::Walk(c) => ("walk", (c as f32 + 0.5) / LAYOUT_FRAMES as f32, true),
        Anim::Walking(t) => ("walk", t as f32 / 100.0, false),
        Anim::Idle(_) => ("idle", now, false),
        // Wind-up, swing, follow-through, recover: points of the clip (strikes sit in its
        // middle; the player's swing shows the last three).
        Anim::Attack(k) => ("attack", [0.22, 0.42, 0.58, 0.8][k.min(3) as usize], true),
        Anim::Hurt => ("hurt", 0.4, true),
        Anim::Extra(n, _) => (n, now, false),
        // (Without a model's hit point; `Models::clip_req` places them by it.)
        Anim::Windup(p) => ("attack", DEFAULT_HIT * p as f32 / 1000.0, true),
        Anim::Swing(p) => ("attack", DEFAULT_HIT + (1.0 - DEFAULT_HIT) * p as f32 / 1000.0, true),
        Anim::Strike(p) => ("attack", strike_time(DEFAULT_HIT, p), true),
        Anim::Blow(p) => ("attack", p.min(1000) as f32 / 1000.0, true),
        Anim::Block(p) => ("block", DEFAULT_HIT * p as f32 / 1000.0, true),
        // (1000: the clip's last frame, where the body lies.)
        Anim::Die(p) => ("die", p.min(1000) as f32 / 1000.0, true),
        Anim::Once(n, p) => (n, p.min(1000) as f32 / 1000.0, true),
    }
}

/// Where a hand holds things when its model doesn't say ([`ModelDef::grip`]): past the wrist along
/// the forearm, toward the palm, in parts of the standing height.
const DEFAULT_GRIP: [f32; 2] = [0.07 / 1.7, 0.0];

/// A grip axis that doesn't run back into the forearm (`along` = wrist from the elbow): a
/// clip's fist turned over in a thrust would otherwise point a spear at the wearer's elbow.
fn out_of_fist(axis: Vec3, along: Vec3) -> Vec3 {
    if axis.dot(along) < -0.5 {
        -axis
    } else {
        axis
    }
}

/// The player's strike (`k` per mille of it) in a clip whose blow lands at `hit`: the damage is
/// dealt at once, so the wind-up (from 60 % of it) is hurried through the first quarter and the
/// blow lands there; the rest of the clip follows.
fn strike_time(hit: f32, k: u16) -> f32 {
    const LAND: f32 = 0.25;
    let p = k.min(1000) as f32 / 1000.0;
    if p < LAND {
        hit * (0.6 + 0.4 * p / LAND)
    } else {
        hit + (1.0 - hit) * (p - LAND) / (1.0 - LAND)
    }
}

/// The weapon that hangs at the hip instead of being in the hand: out of combat (`!gear.ready`),
/// not attacking or blocking (`anim`: the clip's animation name), a one-handed melee weapon with
/// a 3D model that isn't long (spears stay in the hands: [`crate::defs::Weapon::long`]).
pub fn sheathed<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.weapon.as_deref()?;
    hangs(db, id).then_some(id)
}

/// The second weapon, the left hand's, that hangs at the right hip out of combat (as
/// [`sheathed`] the right hand's at the left).
pub fn sheathed_offhand<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.offhand.as_deref()?;
    hangs(db, id).then_some(id)
}

/// The weapon slung across the back instead of being in the hands: out of combat, not attacking or blocking (as
/// [`sheathed`]), a two-handed melee weapon with a 3D model that isn't long and is held in the fist (a greatsword, a
/// maul: from an arm hanging down it stuck out level ahead of the body, through whatever stood there). Polearms are
/// carried upright in the hand.
pub fn slung<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.weapon.as_deref()?;
    let d = db.item(id)?;
    let two_handed = d.weapon.as_ref().is_some_and(|w| w.ranged.is_none() && w.has(crate::defs::WeaponProperty::TwoHanded) && !w.long);
    (two_handed && d.model.as_ref().is_some_and(|m| m.hold == HoldStyle::Grip)).then_some(id)
}

/// Whether item `id` hangs at the hip out of combat: a one-handed melee weapon with a 3D model
/// that isn't long.
fn hangs(db: &Database, id: &str) -> bool {
    let Some(d) = db.item(id) else { return false };
    d.weapon.as_ref().is_some_and(|w| w.ranged.is_none() && !w.has(crate::defs::WeaponProperty::TwoHanded) && !w.long && d.model.is_some())
}

/// The animation name an item names for a base animation (`attack`, `idle`, `walk`, `block`).
fn item_anim(db: &Database, item: Option<&String>, base: &str) -> Option<String> {
    let d = db.item(item?)?;
    let a = crate::defs::ItemAnims::of(d);
    let name = match base {
        "attack" => a.attack,
        "idle" => a.idle,
        "walk" => a.walk,
        "block" => a.block,
        _ => String::new(),
    };
    (!name.is_empty()).then_some(name)
}

/// A pose's cell: its picture (none for a live pose) and its size in the picture's pixels (`rect`,
/// at the origin), the feet point in it, the tips of held items (fishing lines start there).
#[derive(Clone, Debug)]
pub struct Cell {
    picture: Option<Texture2D>,
    rect: Rect,
    /// The standard frame inside the cell (cell pixels): the cell is bigger where held items
    /// or limbs stick out of it. Boxes in the UI show this part at their size.
    pub(crate) base: Rect,
    pub feet: Vec2,
    /// The head bone (the base of the head) in the cell, for portraits.
    pub head: Option<Vec2>,
    pub tips: Vec<(String, Vec2)>,
    /// Where its hands are (right, left: a little past the wrist, where a grip is), a figure without hands at its
    /// front at the chest's height (a rat's snout): world pixels from its feet at size 1 (x east, y up, z south).
    /// What it shoots or casts leaves from there.
    pub hands: [Vec3; 2],
    /// [`Cell::hands`] in the cell (cell pixels, as [`Cell::tips`]): where the work of a hand
    /// without a tool lands.
    pub grips: [Vec2; 2],
    /// Its chest (the spine's upper bone; without one the middle of its body at three fifths of its height), as
    /// [`Cell::hands`]: where a shot at it goes.
    pub chest: Vec3,
    /// The part of the cell the figure covers with what it wears and holds (cell pixels): a
    /// person stands in the middle of a roomy frame, a cow fills hers. Thumbnails show this part.
    pub drawn: Rect,
    /// Its density: cell pixels per world pixel ([`PX`], or what [`Models::picture`] asked for).
    pub px: f32,
    /// The pose as skinned meshes, drawn live into the scene or a picture of the moment
    /// ([`Models::set_live`]); None for a pose's picture ([`Models::picture`]).
    pub live: Option<std::rc::Rc<Live>>,
}

/// A mesh a live pose is made of ([`Models::figure_mesh`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FigureMesh {
    /// A model's skinned mesh, moved by its own joints (a body, a piece worn on it, an item lying).
    Model(String),
    /// A model's mesh at rest, moved as one (a carried prop).
    Rest(String),
    /// An item's model by its file, moved as one (what is held, hung at the hip, on the back).
    Item(String),
}

/// One mesh of a live pose: its texture (its colours as the look has them) and its bones in the
/// pose, in the pose's space (model units, turned to its facing): a model's one per joint, the
/// others one.
#[derive(Clone)]
pub struct LivePart {
    pub mesh: FigureMesh,
    pub texture: Option<Texture2D>,
    pub bones: Vec<Mat4>,
    /// Its sway chains in the pose ([`super::sway`]): `bones` holds them settled, a figure drawn
    /// with an owner simulates them from frame to frame. None for most.
    pub sway: Option<std::rc::Rc<super::sway::PoseSway>>,
}

/// A pose drawn live ([`Cell::live`]): its meshes, world pixels per model unit, the box round
/// what it draws (the pose's space), whether it stands on the ground (the ambient shade near
/// it), and how its picture would have been taken (the camera, the frame's size, the part of it
/// the cell keeps: [`Live::to_cell`]).
pub struct Live {
    pub parts: Vec<LivePart>,
    pub scale: f32,
    pub lo: Vec3,
    pub hi: Vec3,
    pub near: bool,
    pub bust: bool,
    view: Mat4,
    frame: Vec2,
    crop: Rect,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Live({} parts)", self.parts.len())
    }
}

impl Live {
    /// The pose's space -> the cell's pixels (x right, y down; z: OpenGL's depth -1 near .. 1 far),
    /// as its picture would have been rendered.
    pub fn to_cell(&self) -> Mat4 {
        // Clip space of the frame -> its pixels, with the clear pixel round it and the crop.
        let (w, h) = (self.frame.x, self.frame.y);
        let px = Mat4::from_cols(vec4(w / 2.0, 0.0, 0.0, 0.0), vec4(0.0, -h / 2.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(w / 2.0 + 1.0 - self.crop.x, h / 2.0 + 1.0 - self.crop.y, 0.0, 1.0));
        px * self.view
    }

    /// Bytes its bones take (`RUSTPG_PERF`).
    pub fn bytes(&self) -> usize {
        self.parts.iter().map(|p| p.bones.len() * std::mem::size_of::<Mat4>()).sum::<usize>() + std::mem::size_of::<Live>()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PoseKey {
    model: String,
    colors: u64,
    gear: u64,
    /// The pieces shown ([`parts_of`]).
    parts: u64,
    anim: String,
    frame: u32,
    facing: u8,
    turn: i8,
    /// The density, in sixteenths ([`Cell::px`]).
    px: u16,
    /// Posed in a close view ([`Models::set_close`]) or at which texture detail
    /// ([`super::detail::Plan`]): textures of another detail, another pose.
    detail: u64,
}

thread_local! {
    /// A close view is being drawn ([`Models::set_close`]).
    static CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The frame a close view was last drawn in.
    static CLOSE_FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The textures made at full detail for close views (model, key): let go of once none showed
    /// for [`CLOSE_KEEP_FRAMES`].
    static CLOSE_MADE: RefCell<Vec<(String, u64)>> = const { RefCell::new(Vec::new()) };
    /// Full-detail textures a close view asked for of models that let go of their pictures (model,
    /// key, how to make it): their pictures are read again beside the frame ([`Models::close_textures`]),
    /// the texture the map view has drawn meanwhile.
    static CLOSE_WANTED: RefCell<Vec<(String, u64, Recipe)>> = const { RefCell::new(Vec::new()) };
    /// The textures made of them (model, key, the frame a close view last showed the model): each
    /// goes [`CLOSE_KEEP_FRAMES`] after that, whatever other close views show (the HUD's portrait
    /// of the hero is one in every frame).
    static CLOSE_REREAD: RefCell<Vec<(String, u64, u64)>> = const { RefCell::new(Vec::new()) };
    /// The texture detail the models' textures and poses are made with now ([`Models::follow_plan`]:
    /// the plan the view asks for, once every texture on the card was made again for it). Kept by
    /// thread: textures are made on the main thread (a test's models on its own).
    static APPLIED: std::cell::Cell<super::detail::Plan> = const { std::cell::Cell::new(super::detail::Plan::FULL) };
    /// A texture was kept with other levels than the detail now wants (made while textures were
    /// being made again, or by a job asked for before): [`Models::follow_plan`] makes it again.
    static STALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The texture detail the models are made with now ([`APPLIED`]).
fn applied() -> super::detail::Plan {
    APPLIED.with(|a| a.get())
}

/// How many frames the full-detail textures of a close view are kept after it was last drawn.
const CLOSE_KEEP_FRAMES: u64 = 120;

fn close_now() -> bool {
    CLOSE.with(|c| c.get())
}

/// A hand bone and the local axes of its thumb side (the grip axis) and of its palm (the side
/// that faces the body at rest: where a closed fist's hole is, [`ModelDef::grip`]).
#[derive(Clone, Copy, Debug)]
struct HandBone {
    node: usize,
    parent: Option<usize>,
    thumb: Vec3,
    palm: Vec3,
}

/// A loaded model: what was read from its files and worked out once ([`Core`], shared with the
/// other owners of the same model in this process, see [`super::shared`]) and this owner's
/// textures and binds made from it.
struct Loaded {
    core: std::sync::Arc<Core>,
    textures: RefCell<HashMap<u64, Texture2D>>,
    /// A piece's joints as nodes of the bodies it was worn on (by body id; [`Model::bind_to`]).
    binds: RefCell<HashMap<String, std::rc::Rc<Vec<Option<usize>>>>>,
    /// Its texture made ready for the card where the model was made (a building's, where it was
    /// built: [`Levels::of`]), taken by the first frame that draws it, which only uploads it; None:
    /// made when first drawn.
    levels: RefCell<Option<Levels>>,
    /// Its picture when it is held here rather than in the core ([`Loaded::with_picture`]): the
    /// game's models that draw it unchanged, whose picture goes once its texture is on the card.
    picture: RefCell<Option<std::sync::Arc<Image>>>,
    /// Its picture goes once its texture is made ([`Loaded::keep_texture`]): a model without colour
    /// features has one texture for every look ([`texture_key`]), and nothing else reads the
    /// picture in the game.
    lets_go: bool,
    /// The largest it is drawn, times its own size (a character's look's size and its race's:
    /// [`Models::drawn_most`]): its texture keeps the detail that shows.
    drawn_most: f32,
    /// How each texture in [`Loaded::textures`] was made (by its key): what makes it again for
    /// another texture detail ([`Models::follow_plan`]).
    recipes: RefCell<HashMap<u64, Recipe>>,
}

/// How a model's texture was made ([`Loaded::recipes`]): the look it shows without its detail
/// ([`base_key`]), the top levels it leaves out, the largest it is drawn, its colours.
#[derive(Clone, Debug, Default)]
struct Recipe {
    base: u64,
    skip: u32,
    drawn: f32,
    /// The colour features recoloured (each feature's shades and its colour).
    features: Vec<(Vec<[u8; 3]>, [u8; 3])>,
    /// The masked colour features tinted (by the mask's name).
    tints: Vec<(String, [u8; 3])>,
    /// Made for a close view at full detail (let go of by their own rule, [`CLOSE_KEEP_FRAMES`]).
    close: bool,
}

impl std::ops::Deref for Loaded {
    type Target = Core;
    fn deref(&self) -> &Core {
        &self.core
    }
}

/// (Changed by the editor only, its model workshop: a shared core is copied first.)
impl std::ops::DerefMut for Loaded {
    fn deref_mut(&mut self) -> &mut Core {
        std::sync::Arc::make_mut(&mut self.core)
    }
}

/// What a model is once its files are read: the same for every owner.
#[derive(Clone)]
struct Core {
    def: ModelDef,
    model: Model,
    /// Its picture: one copy in this process for every model that names the same texture file
    /// ([`ModelDef::texture`], [`shared_texture`]), its own when the picture is in its model file.
    /// (The game takes it out to its [`Loaded`] where it can let go of it: read it through
    /// [`Loaded::image`].)
    texture: Option<std::sync::Arc<Image>>,
    /// What of it glows ([`Model::emissive`]), in the texture's coordinates.
    emissive: Option<Image>,
    /// Turn per clip that makes it face the front (radians).
    align: HashMap<String, f32>,
    hands: [Option<HandBone>; 2],
    /// Where a backpack sits ([`BackBone`]); None without a spine.
    back: Option<BackBone>,
    /// Where a sheathed weapon hangs ([`HipBone`]): the left hip (the right hand's weapon) and the
    /// right hip (a second weapon, the left hand's); None without hips.
    hip: [Option<HipBone>; 2],
    /// Frame size in image pixels, pixels per model unit, the camera target's height, the
    /// model's standing height (model units).
    frame: (u32, u32),
    height: f32,
    ppu: f32,
    target_y: f32,
    /// Rig templates: the unfitted model, the template and the template's clip map (refitting
    /// when the fit is edited).
    fitted: Option<Box<Fitted>>,
    /// Longer from nose to tail than it is wide ([`long_body`]): a still picture shows its side.
    long: bool,
    /// A still model standing on the ground: where it stands (model units, x east / z south
    /// from its origin, at rest), for its contact shadow; None for figures and things in the air.
    ground: Option<Rect>,
    /// How far the model reaches from its origin at rest (model units): pictures of it are taken
    /// from further back than that ([`pose_camera`]).
    reach: f32,
    /// A still model's lowest point at rest (model units above its origin, the ground it stands
    /// on); 0 for figures.
    lowest: f32,
    /// The masks of its colour features that have one ([`crate::defs::ColorFeature::mask`]), read
    /// where the model loads; and what was wrong with the masks it couldn't use (the model check).
    masks: Vec<FeatureMask>,
    mask_notes: Vec<String>,
    /// Its build by bone scaling ([`ModelDef::bone_scales`]): per scaled node, the matrix its
    /// world transform is multiplied by for skinning ([`Core::skin_world`]).
    shape: Vec<(usize, Mat4)>,
    /// Its sway chains ([`ModelDef::sway`], the bones named `Sway…`); None without any.
    rig: Option<super::sway::Rig>,
    /// Its texture's texels per world pixel where the mesh shows it largest ([`texel_density`],
    /// at its own size), 0 without a texture or a measure: the levels the view never shows are
    /// left out of its texture by this ([`super::detail`]).
    texels: f32,
    /// Its picture's shorter side (pixels), 0 without one.
    picture_side: u32,
}

/// A colour feature's mask at the texture's size (a byte per texel) and the masked part's mean
/// colour (what a chosen colour is measured against).
#[derive(Clone)]
struct FeatureMask {
    name: String,
    /// (Shared with the texture jobs made on the loading thread: [`TextureJob`].)
    mask: std::sync::Arc<[u8]>,
    mean: [f32; 3],
}

impl Core {
    /// The node transforms a pose's mesh is skinned with: `world` ([`Model::pose`]) with the build's
    /// bone scales ([`ModelDef::bone_scales`]) put in; the joints themselves stay where they are.
    /// Pieces worn on the body are skinned with the same, so they widen with it.
    fn skin_world<'a>(&self, world: &'a [Mat4]) -> std::borrow::Cow<'a, [Mat4]> {
        if self.shape.is_empty() {
            return std::borrow::Cow::Borrowed(world);
        }
        let mut w = world.to_vec();
        for (n, m) in &self.shape {
            if let Some(x) = w.get_mut(*n) {
                *x *= *m;
            }
        }
        std::borrow::Cow::Owned(w)
    }
}

/// The skinning matrices of `def`'s bone scales on `model`: for each scaled bone (by name, upper
/// or lower case alike) the scale about its joint in the bind pose, across the bone (`width`:
/// sideways, or up and down for a bone that runs sideways; `depth`: front to back), as a matrix in
/// the bone's own space: `world * it * inverse_bind` = `world * inverse_bind * scale`.
fn shape_of(def: &ModelDef, model: &Model) -> Vec<(usize, Mat4)> {
    let mut out = Vec::new();
    for b in &def.bone_scales {
        let Some(n) = model.nodes.iter().position(|x| x.name.eq_ignore_ascii_case(&b.bone)) else { continue };
        let Some(k) = model.joints.iter().position(|&j| j == n) else { continue };
        let ib = model.inverse_bind[k];
        let bind = ib.inverse();
        let p = bind.w_axis.truncate();
        // Along the bone: to its first child joint, else its own Y axis.
        let child = model.joints.iter().enumerate().find(|(_, &j)| model.nodes[j].parent == Some(n)).map(|(kc, _)| model.inverse_bind[kc].inverse().w_axis.truncate() - p);
        let d = child.filter(|c| c.length() > 1e-6).unwrap_or_else(|| bind.y_axis.truncate()).normalize_or(Vec3::Y);
        let across = |a: Vec3| a - d * a.dot(d);
        let side = if across(Vec3::X).length() > 0.3 { across(Vec3::X) } else { across(Vec3::Y) }.normalize_or_zero();
        let front = d.cross(side).normalize_or_zero();
        let outer = |v: Vec3| Mat3::from_cols(v * v.x, v * v.y, v * v.z);
        let s3 = Mat3::IDENTITY + outer(side) * (b.width.clamp(0.1, 10.0) - 1.0) + outer(front) * (b.depth.clamp(0.1, 10.0) - 1.0);
        let scale = Mat4::from_translation(p) * Mat4::from_mat3(s3) * Mat4::from_translation(-p);
        out.push((n, ib * scale * bind));
    }
    out
}

/// The masks of `def`'s colour features read for texture `image`, and a line for each that
/// couldn't be used (the model check says it).
fn feature_masks(def: &ModelDef, image: Option<&Image>, read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) -> (Vec<FeatureMask>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    let masked: Vec<_> = def.features.iter().filter(|f| !f.mask.is_empty()).collect();
    if masked.is_empty() {
        return (out, notes);
    }
    let Some(img) = image else {
        notes.push("! its colour features have masks, but it has no texture to tint".to_string());
        return (out, notes);
    };
    let (w, h) = (img.width as u32, img.height as u32);
    for f in masked {
        let m = match read(&f.mask).map_err(|e| e.to_string()).and_then(|b| crate::imageio::Rgba::decode(&b).map_err(|e| e.to_string())) {
            Ok(m) => m,
            Err(e) => {
                notes.push(format!("! colour feature {}: its mask {} can't be read ({e})", f.name, f.mask));
                continue;
            }
        };
        if (m.w as u64 * h as u64).abs_diff(m.h as u64 * w as u64) > (m.w.max(m.h) as u64) {
            notes.push(format!("! colour feature {}: its mask {} is {}x{}, the texture {w}x{h}: not the same shape, the mask won't lie on it", f.name, f.mask, m.w, m.h));
        }
        let m = if (m.w, m.h) == (w, h) { m } else { m.resized(w, h) };
        let mask: std::sync::Arc<[u8]> = (0..(w * h) as usize).map(|i| m.px[i * 4]).collect();
        let (mut sum, mut wsum) = ([0f64; 3], 0f64);
        for (i, px) in img.bytes.as_chunks::<4>().0.iter().enumerate() {
            let k = mask[i] as f64 / 255.0;
            if k > 0.5 {
                for c in 0..3 {
                    sum[c] += px[c] as f64 * k;
                }
                wsum += k;
            }
        }
        if wsum <= 0.0 {
            notes.push(format!("! colour feature {}: its mask {} covers nothing", f.name, f.mask));
            continue;
        }
        let mean = sum.map(|v| (v / wsum).max(1.0) as f32);
        out.push(FeatureMask { name: f.name.clone(), mask, mean });
    }
    (out, notes)
}

/// Tints the masked texels of `rgba` by each masked feature's chosen colour (`chosen`: feature
/// name -> colour): each channel scaled by the chosen colour over the masked part's mean, as much as
/// the mask says, so the painted light and shade stay.
fn tint_masked(rgba: &mut [u8], masks: &[FeatureMask], chosen: &[(&str, [u8; 3])]) {
    for m in masks {
        let Some((_, c)) = chosen.iter().find(|(n, _)| *n == m.name) else { continue };
        let ratio = [c[0] as f32 / m.mean[0], c[1] as f32 / m.mean[1], c[2] as f32 / m.mean[2]];
        for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let k = m.mask.get(i).copied().unwrap_or(0) as f32 / 255.0;
            if k <= 0.0 {
                continue;
            }
            for ch in 0..3 {
                let v = px[ch] as f32;
                px[ch] = (v + (v * ratio[ch] - v) * k).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// The pieces the figure of `look` shows on body model `body`, as model ids in slot order: the
/// body's own ([`ModelDef::parts`]), replaced per slot by the look's choices
/// ([`Appearance::parts`]) and then by what it wears ([`Gear::worn`] items with a
/// [`crate::defs::ItemDef::wear`] style); pieces hidden by another ([`crate::defs::ModelPart::hides`]) are left out.
/// A piece is named by its model id or by its style (the body's own piece of that style).
/// In bed ([`Gear::lying`]) the look leaves out the pieces that items worn over the clothes
/// show (a style some item of another slot than clothing wears: armour, a helmet, a hood, a
/// cloak), so the body's own piece of that slot shows, or none.
pub fn parts_of(db: &Database, body: &str, look: &Appearance, gear: &Gear) -> Vec<String> {
    let Some(def) = db.model(body) else { return Vec::new() };
    if def.parts.is_empty() && look.parts.is_empty() && gear.worn.is_empty() {
        return Vec::new();
    }
    let fits = |m: &ModelDef| m.part.as_ref().is_some_and(|p| p.fits.is_empty() || p.fits.iter().any(|f| f == body));
    let styled = |style: &str| db.models.iter().find(|m| m.part.as_ref().is_some_and(|p| !p.style.is_empty() && p.style == style) && fits(m));
    let piece = |name: &str| -> Option<&ModelDef> {
        match db.model(name).filter(|m| m.part.is_some()) {
            Some(m) if fits(m) => Some(m),
            // Another body's piece: this body's piece of the same style.
            Some(m) => m.part.as_ref().filter(|p| !p.style.is_empty()).and_then(|p| styled(&p.style)),
            None => styled(name),
        }
    };
    let mut slots: std::collections::BTreeMap<&str, &ModelDef> = std::collections::BTreeMap::new();
    for name in &def.parts {
        if let Some(m) = piece(name) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    // A piece of the look taken off in bed: its style is what an item worn over the clothes shows.
    let over_clothes = |m: &ModelDef| {
        let style = m.part.as_ref().map_or("", |p| p.style.as_str());
        !style.is_empty() && db.items.iter().any(|i| i.wear == style && i.equip_slot().is_some_and(|s| s != crate::defs::EquipSlot::Clothing))
    };
    for (slot, name) in &look.parts {
        if gear.lying && piece(name).is_some_and(over_clothes) {
            continue;
        }
        if name.is_empty() || name == crate::defs::NO_PART {
            slots.remove(slot.as_str());
        } else if let Some(m) = piece(name) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    for item in &gear.worn {
        if let Some(m) = db.item(item).filter(|i| !i.wear.is_empty()).and_then(|i| piece(&i.wear)) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    let hidden: Vec<&str> = slots.values().flat_map(|m| m.part.iter().flat_map(|p| p.hides.iter().map(String::as_str))).collect();
    slots.iter().filter(|(slot, _)| !hidden.contains(slot)).map(|(_, m)| m.id.clone()).collect()
}

/// The upper back of a model: the spine bone nearest the shoulders and, in its own space, the
/// point on the back's skin behind it, up along the spine and out of the back.
#[derive(Clone, Copy, Debug)]
struct BackBone {
    node: usize,
    at: Vec3,
    up: Vec3,
    out: Vec3,
}

/// [`BackBone`] of a model at rest (it faces +Z, so its back is the skin furthest toward -Z
/// around the bone's height and the body's middle).
fn back_bone(model: &Model, rest: &[Mat4]) -> Option<BackBone> {
    let node = ["spine02", "spine2", "upperchest", "chest", "spine01", "spine1", "spine"].iter().find_map(|n| model.node(n))?;
    let m = rest[node];
    let at = m.w_axis.truncate();
    let (lo, hi) = model.bounds();
    let h = (hi.y - lo.y).max(1e-3);
    let mut skin = Vec::new();
    model.skin(rest, &mut skin);
    let near = skin.iter().map(|p| p.0).filter(|p| (p.y - at.y).abs() < h * 0.08 && (p.x - at.x).abs() < h * 0.08);
    let z = near.map(|p| p.z).fold(f32::MAX, f32::min);
    let z = if z == f32::MAX { at.z - h * 0.08 } else { z };
    let inv = m.inverse();
    Some(BackBone { node, at: inv.transform_point3(vec3(at.x, at.y, z)), up: inv.transform_vector3(Vec3::Y).normalize_or_zero(), out: inv.transform_vector3(-Vec3::Z).normalize_or_zero() })
}

/// The left hip of a model: its hip bone and, in its own space, the point at the side of the
/// body (the belt) where a sheathed weapon's handle sits, down, forward and outward.
#[derive(Clone, Copy, Debug)]
struct HipBone {
    node: usize,
    at: Vec3,
    down: Vec3,
    fwd: Vec3,
    out: Vec3,
}

/// [`HipBone`] of a model at rest (facing +Z: its left is +X): the outside of the left thigh
/// (`right`: of the right one, mirrored) around the hip bone's height (not the widest skin
/// there: the hands hang beside the hips).
fn hip_bone(model: &Model, rest: &[Mat4], right: bool) -> Option<HipBone> {
    let node = ["hips", "pelvis", "hip"].iter().find_map(|n| model.node(n))?;
    let m = rest[node];
    let at = m.w_axis.truncate();
    let (lo, hi) = model.bounds();
    let h = (hi.y - lo.y).max(1e-3);
    // (Worked out on the left, +X; the right side is the same with x turned round.)
    let s = if right { -1.0 } else { 1.0 };
    let names: [&str; 5] = if right { ["rightupleg", "rightthigh", "thigh_r", "upperleg_r", "rightleg"] } else { ["leftupleg", "leftthigh", "thigh_l", "upperleg_l", "leftleg"] };
    // The thigh's top, else a guess beside the hip bone.
    let thigh = names
        .iter()
        .find_map(|n| model.node(n))
        .map(|n| s * rest[n].w_axis.x)
        .filter(|x| *x > s * at.x)
        .unwrap_or(s * at.x + h * 0.05);
    let mut skin = Vec::new();
    model.skin(rest, &mut skin);
    let side = skin
        .iter()
        .map(|p| p.0)
        .filter(|p| (p.y - at.y).abs() < h * 0.05 && (p.z - at.z).abs() < h * 0.08 && (s * p.x - thigh).abs() < h * 0.07)
        .map(|p| s * p.x)
        .fold(f32::MIN, f32::max);
    let side = if side == f32::MIN { thigh + h * 0.04 } else { side };
    // On the belt at the side, a little in front and above the hip bone.
    let point = vec3(s * side, at.y + h * 0.03, at.z + h * 0.03);
    let inv = m.inverse();
    let dir = |v: Vec3| inv.transform_vector3(v).normalize_or_zero();
    Some(HipBone { node, at: inv.transform_point3(point), down: dir(-Vec3::Y), fwd: dir(Vec3::Z), out: dir(s * Vec3::X) })
}

#[derive(Clone)]
struct Fitted {
    base: Model,
    template: Model,
    clips: Vec<crate::defs::ClipMap>,
}

/// A model's definition as it plays: without clips of its own, a fitted model plays the
/// template's.
fn effective(def: &ModelDef, fitted: Option<&Fitted>) -> ModelDef {
    match fitted {
        Some(f) if def.clips.is_empty() => ModelDef { clips: f.clips.clone(), ..def.clone() },
        _ => def.clone(),
    }
}

#[derive(Default)]
struct Cache {
    /// Pictures of poses ([`Models::picture`]) by their key, with the frame they were last asked for.
    poses: HashMap<PoseKey, (Cell, u64)>,
    /// What they take (bytes, RGBA).
    bytes: usize,
    /// Pictures let go of to stay under [`PICTURES_MB`].
    dropped: u64,
    frame: u64,
    renders: u32,
    renders_total: u64,
    /// The material pictures are drawn with: premultiplied alpha.
    premul: Option<Material>,
    /// Live poses ([`Cell::live`]) by their key, with the frame they were last asked for.
    live: HashMap<PoseKey, (Cell, u64)>,
    /// Live poses made in all.
    live_made: u64,
    /// Live poses made this frame ([`LIVE_PER_FRAME`]).
    live_now: u32,
    /// Milliseconds new live poses took this frame (a covered frame keeps to [`COVERED_MS`]).
    live_ms: f64,
}

/// Live poses kept at most: past it those not asked for in the last [`LIVE_FRAMES`] frames go
/// (all of them when that isn't enough: they are cheap to make again).
const LIVE_KEEP: usize = 2048;
const LIVE_FRAMES: u64 = 300;

/// New live poses made a frame at most (each skins its mesh once on the CPU, about half a
/// millisecond); past it a figure shows the nearest moment of the same pose made before, so a crowd
/// coming into view spreads its cost over a few frames.
const LIVE_PER_FRAME: u32 = 6;
/// Milliseconds of new live poses a covered frame makes at most ([`Models::set_covered`]): past them a
/// figure never seen before waits for a later frame (a debug build makes a figure's pose in about
/// 2 ms, a release build in half of one).
const COVERED_MS: f64 = 4.0;

impl Cache {
    /// Keeps a new picture `cell` under `key`, letting go of the pictures asked for longest ago
    /// while they take more than [`PICTURES_MB`] (never one asked for this frame).
    fn keep(&mut self, key: PoseKey, cell: Cell) {
        let size = |c: &Cell| c.rect.w as usize * c.rect.h as usize * 4;
        self.bytes += size(&cell);
        if let Some((old, _)) = self.poses.insert(key, (cell, self.frame)) {
            self.bytes -= size(&old);
        }
        while self.bytes > PICTURES_MB * 1024 * 1024 {
            let Some(oldest) = self.poses.iter().filter(|(_, (_, stamp))| *stamp < self.frame).min_by_key(|(_, (_, stamp))| *stamp).map(|(k, _)| k.clone()) else { break };
            if let Some((c, _)) = self.poses.remove(&oldest) {
                self.bytes -= size(&c);
                self.dropped += 1;
            }
        }
    }

    /// Forgets the pictures `drop` says.
    fn forget(&mut self, drop: impl Fn(&PoseKey) -> bool) {
        let size = |c: &Cell| c.rect.w as usize * c.rect.h as usize * 4;
        let gone: usize = self.poses.iter().filter(|(k, _)| drop(k)).map(|(_, (c, _))| size(c)).sum();
        self.poses.retain(|k, _| !drop(k));
        self.bytes -= gone;
    }
}

/// A held item's 3D model as read from its file: its mesh as it stands there, its texture's
/// picture and its length (shared by the owners of the same file in this process).
struct ItemCore {
    points: Vec<(Vec3, Vec3)>,
    uvs: Vec<Vec2>,
    /// Its vertex colours (white without any in the file).
    colors: Vec<[u8; 4]>,
    indices: Vec<u16>,
    image: Option<Image>,
    /// What of it glows ([`Model::emissive`]).
    glow: Option<Image>,
    /// How its texture wraps ([`Model::wrap`]).
    wrap: (Wrap, Wrap),
    /// The longest side of its bounds (model units).
    len: f32,
    /// The spread of its points (for its automatic front).
    cov: Mat3,
}

/// A held item's 3D model ([`ItemCore`]) and its texture, made on the main thread when first drawn.
struct ItemMesh {
    core: std::sync::Arc<ItemCore>,
    texture: RefCell<Option<Texture2D>>,
}

impl std::ops::Deref for ItemMesh {
    type Target = ItemCore;
    fn deref(&self) -> &ItemCore {
        &self.core
    }
}

/// A model's (or an item model's) place among the project's: filled when it is first asked for,
/// or when loading beside the frame hands it over; `None` when its files didn't load (said once).
type Slot<T> = std::cell::OnceCell<Option<T>>;

/// A slot filled already.
fn ready<T>(v: T) -> Slot<T> {
    let s = Slot::new();
    let _ = s.set(Some(v));
    s
}

/// Something of the project's 3D models to load: a model by its id, an item's model by its file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Model(String),
    Item(String),
}

/// What loading a [`Need`] made (CPU data only: textures are made from it on the main thread),
/// and how long it took (ms).
enum Made {
    Model(std::sync::Arc<Core>),
    Item(std::sync::Arc<ItemCore>),
    /// A building prop's model ([`BuildingKit`]) with its texture's levels made ready ([`Loaded::levels`]).
    Building(std::sync::Arc<Core>, Option<Levels>),
}

/// The definitions of the models loading on demand, shared with the loading threads: a load takes
/// the list as it is when it begins, an edit puts a new one in.
type Defs = std::sync::Arc<std::sync::Mutex<std::sync::Arc<Vec<ModelDef>>>>;

/// Reads a project file (a path relative to the project) on any thread.
pub type Reader = std::sync::Arc<dyn Fn(&str) -> std::io::Result<Vec<u8>> + Send + Sync>;
/// A project file's [`super::shared::Stamp`] (None: never shared).
pub type Stamper = std::sync::Arc<dyn Fn(&str) -> Option<super::shared::Stamp> + Send + Sync>;

/// The project's models and their rendered poses.
///
/// Loaded all at once ([`Models::load`], the editor: in parallel), or on demand ([`Models::lazy`],
/// the game): what the map needs before its first frame ([`Models::need`], side by side), the rest
/// beside the frame (threads), and anything asked
/// for before it arrived when it is asked for. Either way every question about a model gets the
/// same answer: one not loaded yet is loaded then.
#[derive(Default)]
pub struct Models {
    loaded: HashMap<String, Slot<Loaded>>,
    /// Held items' models by file.
    items: HashMap<String, Slot<ItemMesh>>,
    /// Loading on demand and beside the frame ([`Models::lazy`]); None: everything was loaded at once.
    loader: Option<super::loading::Loader<Need, (Made, f64)>>,
    /// Items lying on the ground as still models ([`lying_id`]), made when first drawn.
    lying: RefCell<HashMap<String, Loaded>>,
    cache: RefCell<Cache>,
    /// What didn't load (models loaded at once: all of them; on demand: those loaded at the start).
    pub errors: Vec<String>,
    /// Errors of models loaded later on demand (said when they were loaded).
    later: RefCell<Vec<String>>,
    /// The models loading on demand can read or build again (the project's and its buildings':
    /// not the mannequin): those [`Models::let_go`] may let go of.
    on_demand: std::collections::HashSet<String>,
    /// What builds the building props' models when they are needed ([`Models::lazy`]); None: they
    /// were built at once ([`Models::load_shared`]).
    buildings: Option<std::sync::Arc<BuildingKit>>,
    /// The buildings asked for beside the frame and not in their places yet: the pictures read for
    /// them are kept until they all are ([`Models::building_arrived`]).
    building_waits: RefCell<std::collections::HashSet<String>>,
    /// What the map before the current one needed ([`Models::let_go`] keeps it).
    previous: Vec<Need>,
    /// What a map about to be entered asked for last ([`Models::need_beside`]).
    beside: RefCell<Vec<Need>>,
    /// Loading the rest beside the frame was stopped (the models held more than the budget:
    /// [`Models::take_arrived`], [`Models::let_go`]).
    rest_stopped: std::cell::Cell<bool>,
    /// The rest of the project's models are loaded beside the frame ([`Models::lazy`], the game);
    /// false: only what is asked for ([`Models::on_demand`], the editor).
    loads_the_rest: bool,
    /// The definitions models loading on demand are read with, which an edited definition of one
    /// not loaded yet changes ([`Models::set_def`]); by id, its place among them.
    defs: Option<(Defs, HashMap<String, usize>)>,
    /// [`LET_GO_ABOVE_MB`] unless set ([`Models::set_let_go_above`]).
    let_go_above: Option<f64>,
    /// The models' pictures that nothing reads again once their texture is made are let go of
    /// then ([`Loaded::with_picture`]): the game's own binary, not an editor's play-test (whose
    /// models are shared with the editor, which reads their pictures).
    lets_go_of_pictures: bool,
    /// Poses are live everywhere, not only in the scene ([`Models::set_live`]).
    live: std::cell::Cell<bool>,
    /// By model, the largest a character definition draws it, times its own size: its look's size
    /// and its race's ([`Loaded::drawn_most`]; 1 for the rest).
    drawn_most: HashMap<String, f32>,
    /// The frame is (nearly) covered: a figure never seen before past the frame's budget is left
    /// out of it ([`Models::set_covered`]).
    covered: std::cell::Cell<bool>,
    /// The textures being made again on a thread for another texture detail, and that detail
    /// ([`Models::follow_plan`]).
    remake: RefCell<Option<Remaking>>,
    /// Textures made again for the detail of [`Models::remake`]'s, sent to the card a few a frame
    /// ([`ADOPT_PER_FRAME`]) before the models take it.
    adopting: RefCell<Option<(super::detail::Plan, Vec<TextureMade>)>>,
    /// What reads a model again ([`Models::lazy`]'s loader's work): the picture of one that let go
    /// of it, for a texture of another detail.
    rework: Option<super::loading::Work<Need, (Made, f64)>>,
    /// Raised each time the models take another texture detail: the scene's still meshes take
    /// their textures again ([`Models::detail_stamp`]).
    detail_stamp: std::cell::Cell<u64>,
    /// The frame after which the live poses of the detail before go ([`Models::take_plan`]).
    old_poses_until: std::cell::Cell<Option<u64>>,
    /// The full-detail textures of close views being made on a thread for models that let go of
    /// their pictures ([`Models::close_textures`]).
    close_remake: RefCell<Option<std::thread::JoinHandle<Vec<TextureMade>>>>,
}

/// Frames the live poses of the detail before are kept after another was taken: figures past a
/// frame's budget of new poses show them meanwhile ([`LIVE_PER_FRAME`]).
const OLD_POSES_FRAMES: u64 = 30;

/// A texture to make again for another texture detail ([`Models::follow_plan`]): the job, without
/// its picture, which is taken on the thread: the one the model holds, or read again (the model
/// let go of it: by its id).
struct Remake {
    job: TextureJob,
    picture: Option<std::sync::Arc<Image>>,
    reread: Option<String>,
}

/// Textures made again for another detail sent to the card a frame at most ([`Models::follow_plan`]):
/// a remake's fifty at once held a frame up for 40 ms, six 11 ms (debug build).
const ADOPT_PER_FRAME: usize = 3;

/// Makes `jobs` on this thread and up to [`super::loading::THREADS_BESIDE`] more: the pictures let
/// go of read again through `rework` (each model's once), then the textures made ready.
/// `stop`: no longer wanted (another detail asked for): what is left is not made.
fn remade(jobs: Vec<Remake>, rework: Option<super::loading::Work<Need, (Made, f64)>>, stop: &std::sync::atomic::AtomicBool) -> Vec<TextureMade> {
    let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
    let watch = crate::perf::Watch::start();
    let mut ids: Vec<String> = jobs.iter().filter_map(|j| j.reread.clone()).collect();
    ids.sort();
    ids.dedup();
    let read = super::loading::run_side_by_side(&ids, super::loading::THREADS_BESIDE, &|id| match rework.as_ref().filter(|_| !stopped()).map(|w| w(&Need::Model(id.clone()))) {
        Some(Ok((Made::Model(core), _))) => core.texture.clone(),
        _ => None,
    });
    let pictures: HashMap<&String, std::sync::Arc<Image>> = ids.iter().zip(read).filter_map(|(id, p)| Some((id, p?))).collect();
    let jobs: Vec<std::sync::Mutex<Option<TextureJob>>> = jobs
        .into_iter()
        .filter_map(|Remake { mut job, picture, reread }| {
            let picture = picture.or_else(|| pictures.get(reread.as_ref()?).cloned())?;
            job.image = Some((*picture).clone());
            Some(std::sync::Mutex::new(Some(job)))
        })
        .collect();
    let made: Vec<TextureMade> = super::loading::run_side_by_side(&jobs, super::loading::THREADS_BESIDE, &|j| j.lock().ok().and_then(|mut j| j.take()).filter(|_| !stopped()).map(TextureJob::make)).into_iter().flatten().collect();
    if stopped() {
        return Vec::new();
    }
    crate::perf::step("detail", "textures", watch.total(), &format!("made={} read_again={}", made.len(), ids.len()));
    made
}

/// What the loaded models hold on the CPU ([`Models::held`]'s estimate, MB) above which entering a
/// map lets go of the models neither it nor the map before needs ([`Models::let_go`]), and loading
/// the rest beside the frame stops ([`Models::take_arrived`]). Two of
/// the example's maps need 22 to 67 MB, the stress project's 200 x 200 map 98; every model and
/// item model of the example holds 267 MB, of the stress project 296. `RUSTPG_MODELS_MB` sets it
/// for a run (measuring, tests).
pub const LET_GO_ABOVE_MB: f64 = 192.0;

/// What [`Models::let_go`] let go of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LetGo {
    pub models: usize,
    pub items: usize,
    /// About how much memory they held (MB).
    pub mb: f64,
    /// What the loaded models still hold (MB).
    pub kept_mb: f64,
}

impl Models {
    /// Loads the models of `db` (files through `read`, relative to the project).
    pub fn load(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync)) -> Models {
        Models::load_shared(db, read, &|_| None)
    }

    /// [`Models::load`], taking a model already loaded in this process when its definition and
    /// files are the same (`stamp`: a file's [`super::shared::stamp`]; None for one never shares).
    /// Every model and item model is read, side by side on the cores ([`super::loading`]).
    pub fn load_shared(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync), stamp: &(dyn Fn(&str) -> Option<super::shared::Stamp> + Sync)) -> Models {
        let mut m = Models::default();
        let mut watch = crate::perf::Watch::start();
        m.add_mannequin(db);
        let needs: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
        let made = super::loading::run_side_by_side(&needs, super::loading::threads_now(), &|n| make(n, &db.models, read, stamp));
        let mut times = Vec::new();
        for (n, r) in needs.iter().zip(made) {
            if let Ok((_, ms)) = &r {
                times.push((*ms, n.clone()));
            }
            m.install_at_once(db, n, r);
        }
        if crate::perf::on() {
            watch.step("load", "models", &format!("n={} loaded={}", db.models.len(), m.loaded_count()));
            say_slowest(&mut times);
        }
        m.add_buildings(db, &crate::building::picture_reader(db, read));
        watch.step("load", "buildings", &format!("n={}", m.loaded.keys().filter(|id| crate::building::prop_of(id).is_some()).count()));
        let files = item_files(db);
        let made = super::loading::run_side_by_side(&files, super::loading::threads_now(), &|n| make(n, &db.models, read, stamp));
        for (n, r) in files.iter().zip(made) {
            m.install_at_once(db, n, r);
        }
        watch.step("load", "item_models", &format!("n={} items={}", m.items.values().filter(|s| s.get().is_some_and(Option::is_some)).count(), db.items.len()));
        m
    }

    /// The models of `db` loaded on demand (the game): the mannequin at once, then what `first`
    /// names (the first map's needs) side by side, the rest beside the frame; whatever is asked
    /// for before it arrived is loaded when it is asked for. Files are read through `read` (any
    /// thread). The building props' models are built only when asked for (a map that shows them,
    /// [`Models::need`] / [`Models::need_beside`]), never beside the frame for nothing ([`BuildingKit`]).
    /// (`RUSTPG_LOAD=asked`: nothing beside the frame but what a map about to be entered needs.)
    pub fn lazy(db: &Database, read: Reader, stamp: Stamper, first: &[Need]) -> Models {
        Models::lazy_with(db, read, stamp, first, !super::shared::enabled(), !super::loading::only_asked())
    }

    /// The models of `db` loaded when they are asked for (the editor): the mannequin at once, any
    /// other model or item model when a question about it is asked ([`Models::get`], on the
    /// asking thread), what a map or a picture names side by side ([`Models::need`]) or beside the
    /// frame ([`Models::need_beside`]); nothing is loaded for nothing. Their pictures are kept (the
    /// editor reads them).
    pub fn on_demand(db: &Database, read: Reader, stamp: Stamper) -> Models {
        Models::lazy_with(db, read, stamp, &[], false, false)
    }

    /// [`Models::lazy`], letting go of the pictures nothing reads again when `lets_go_of_pictures`,
    /// the rest loaded beside the frame when `the_rest`.
    fn lazy_with(db: &Database, read: Reader, stamp: Stamper, first: &[Need], lets_go_of_pictures: bool, the_rest: bool) -> Models {
        let mut m = Models { lets_go_of_pictures, loads_the_rest: the_rest, ..Models::default() };
        for c in &db.characters {
            let a = &c.appearance;
            let k = db.body_size(&a.model) * a.scale();
            let most = m.drawn_most.entry(a.model.clone()).or_insert(1.0);
            *most = most.max(k);
        }
        let mut watch = crate::perf::Watch::start();
        m.add_mannequin(db);
        for d in &db.models {
            m.loaded.entry(d.id.clone()).or_default();
        }
        m.on_demand = db.models.iter().map(|d| d.id.clone()).collect();
        let buildings = BuildingKit::of(db, read.clone());
        for id in buildings.ids() {
            m.loaded.entry(id.clone()).or_default();
            m.on_demand.insert(id);
        }
        let buildings = std::sync::Arc::new(buildings);
        m.buildings = Some(buildings.clone());
        m.let_go_above = std::env::var("RUSTPG_MODELS_MB").ok().and_then(|v| v.parse().ok());
        let files = item_files(db);
        for n in &files {
            if let Need::Item(f) = n {
                m.items.entry(f.clone()).or_default();
            }
        }
        let defs: Defs = std::sync::Arc::new(std::sync::Mutex::new(std::sync::Arc::new(db.models.clone())));
        m.defs = Some((defs.clone(), db.models.iter().enumerate().map(|(k, d)| (d.id.clone(), k)).collect()));
        let (r, s) = (read.clone(), stamp.clone());
        let work: super::loading::Work<Need, (Made, f64)> = std::sync::Arc::new(move |n: &Need| match n {
            Need::Model(id) if buildings.builds(id) => buildings.build(id),
            n => {
                // (The definitions as they are now: one edited before it loads loads as edited. Not
                // locked while it loads: an edit doesn't wait for it.)
                let now = lock(&defs).clone();
                make(n, &now, &*r, &*s)
            }
        });
        m.rework = Some(work.clone());
        APPLIED.with(|a| a.set(super::detail::plan()));
        let loader = super::loading::Loader::new(work);
        if the_rest {
            // (The rest in the definitions' order, after what is needed first.)
            loader.queue(db.models.iter().map(|d| Need::Model(d.id.clone())).filter(|n| !first.contains(n)).chain(files.into_iter().filter(|n| !first.contains(n))));
        }
        m.loader = Some(loader);
        // (Loading on demand without a first map: nothing to wait for.)
        let mut times = if first.is_empty() && !the_rest { Vec::new() } else { m.need_timed(first) };
        if crate::perf::on() {
            watch.step("load", "models", &format!("n={} loaded={} first={} later={}", db.models.len(), m.loaded_count(), first.len(), m.loading()));
            say_slowest(&mut times);
        }
        // (The first map's buildings were built with its models, side by side: the others when
        // a map that shows them is about to be entered.)
        let ids = m.buildings.as_ref().map_or_else(Vec::new, |b| b.ids());
        watch.step("load", "buildings", &format!("n={} built={}", ids.len(), ids.iter().filter(|id| m.is_loaded(id)).count()));
        m
    }

    /// Loads what `needs` names that isn't loaded yet, side by side (a map's needs before its
    /// first frame), then goes on loading the rest beside the frame. Nothing for models loaded at
    /// once.
    pub fn need(&self, needs: &[Need]) {
        let _ = self.need_timed(needs);
    }

    fn need_timed(&self, needs: &[Need]) -> Vec<(f64, Need)> {
        let Some(loader) = &self.loader else { return Vec::new() };
        let missing: Vec<Need> = needs.iter().filter(|n| self.slot_empty(n)).cloned().collect();
        let t0 = crate::perf::on().then(crate::sys::now_secs);
        let mut times = Vec::new();
        for (n, r) in loader.take_many(&missing, super::loading::threads_now()) {
            if let Ok((_, ms)) = &r {
                times.push((*ms, n.clone()));
            }
            self.install(&n, r);
        }
        if let Some(t0) = t0 {
            crate::perf::say(&format!("models needed={} loaded_now={} ms={:.1} waiting={}", needs.len(), missing.len(), (crate::sys::now_secs() - t0) * 1000.0, loader.pending()));
        }
        loader.background(super::loading::THREADS_BESIDE);
        times
    }

    /// Asks for what `needs` names that isn't loaded yet first of everything loading beside the
    /// frame, on up to `threads` workers, without waiting (a map about to be entered, during its
    /// fade-out); [`Models::all_loaded`] tells when it has arrived.
    pub fn need_beside(&self, needs: &[Need], threads: usize) {
        let Some(loader) = &self.loader else { return };
        *self.beside.borrow_mut() = needs.to_vec();
        let missing: Vec<Need> = needs.iter().filter(|n| self.slot_empty(n)).cloned().collect();
        if missing.is_empty() {
            return;
        }
        let mut waits = self.building_waits.borrow_mut();
        waits.extend(missing.iter().filter_map(|n| if let Need::Model(id) = n { self.buildings.as_ref().filter(|b| b.builds(id)).map(|_| id.clone()) } else { None }));
        drop(waits);
        loader.queue_first(&missing);
        loader.background(threads);
    }

    /// Whether everything `needs` names has arrived (or failed; arrivals are taken in each frame's
    /// [`Models::begin_frame`]).
    pub fn all_loaded(&self, needs: &[Need]) -> bool {
        !needs.iter().any(|n| self.slot_empty(n))
    }

    /// Whether `n` is one of the project's and not loaded (nor failed) yet.
    fn slot_empty(&self, n: &Need) -> bool {
        match n {
            Need::Model(id) => self.loaded.get(id).is_some_and(|s| s.get().is_none()),
            Need::Item(f) => self.items.get(f).is_some_and(|s| s.get().is_none()),
        }
    }

    /// What the CPU holds of model `l` (an estimate: its mesh, clips and texture's picture).
    fn bytes_of(l: &Loaded) -> usize {
        l.model.bytes() + Self::picture_bytes(l) + l.emissive.as_ref().map_or(0, |t| t.bytes.len())
    }

    /// What model `l`'s picture holds in memory (none once it was let go of: [`Loaded::lets_go`]),
    /// with its mipmaps made ready where it was loaded (a building's, [`Loaded::levels`]).
    fn picture_bytes(l: &Loaded) -> usize {
        // (A picture shared by several models is counted by its share; `image` holds one more.)
        l.image().map_or(0, |t| t.bytes.len() / (std::sync::Arc::strong_count(&t) - 1).max(1)) + l.levels.borrow().as_ref().map_or(0, Levels::bytes)
    }

    /// What the CPU holds of every loaded model and item model (a shared picture once).
    fn held_bytes(&self) -> usize {
        self.loaded.values().filter_map(|s| s.get()).flatten().map(Self::bytes_of).sum::<usize>() + self.items.values().filter_map(|s| s.get()).flatten().map(Self::item_bytes).sum::<usize>()
    }

    fn item_bytes(m: &ItemMesh) -> usize {
        m.points.len() * std::mem::size_of::<(Vec3, Vec3)>() + m.uvs.len() * std::mem::size_of::<Vec2>() + m.indices.len() * 2 + [&m.image, &m.glow].iter().map(|i| i.as_ref().map_or(0, |i| i.bytes.len())).sum::<usize>()
    }

    /// The memory (MB) above which [`Models::let_go`] lets go ([`LET_GO_ABOVE_MB`] unless set).
    pub fn set_let_go_above(&mut self, mb: f64) {
        self.let_go_above = Some(mb);
    }

    /// Whether model `id` is loaded now (not loaded yet, let go of, or failed: false). Asking
    /// [`Models::has`] would load it.
    pub fn is_loaded(&self, id: &str) -> bool {
        self.loaded.get(id).is_some_and(|s| s.get().is_some_and(Option::is_some))
    }

    /// Whether item model `file` is loaded now.
    pub fn item_is_loaded(&self, file: &str) -> bool {
        self.items.get(file).is_some_and(|s| s.get().is_some_and(Option::is_some))
    }

    /// A map was entered that needs `now` (the game: loaded on demand). When the loaded models
    /// hold more than [`LET_GO_ABOVE_MB`], lets go of every model and item model neither `now`
    /// nor the map before needs, with the textures made from them (on the main thread, where
    /// textures are made and dropped), and stops loading the rest beside the frame: from then
    /// on a model is read when a map or a look asks for it. Entering the map before again finds
    /// its models kept; one let go of is read again when asked for (side by side with the rest
    /// of a map's needs). None when nothing was let go (below the budget, or nothing to let go).
    pub fn let_go(&mut self, db: &Database, now: &[Need]) -> Option<LetGo> {
        let previous = std::mem::replace(&mut self.previous, now.to_vec());
        let loader = self.loader.as_ref()?;
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        // What the workers have finished is taken first: left waiting, it was put in its place
        // by the next frame, after everything here had been let go (at the start half the
        // example's models, a quarter of a gigabyte nothing needed).
        self.take_arrived();
        let held = self.held_bytes();
        if mb(held) <= self.let_go_above.unwrap_or(LET_GO_ABOVE_MB) {
            return None;
        }
        loader.forget_waiting();
        self.rest_stopped.set(true);
        // (A building still being built arrives all the same; the pictures read for those let go.)
        self.building_waits.get_mut().clear();
        if let Some(b) = &self.buildings {
            b.forget();
        }
        let keep: std::collections::HashSet<&Need> = now.iter().chain(&previous).collect();
        let mut gone = LetGo::default();
        for (id, slot) in &mut self.loaded {
            // (A model that failed stays failed: said once.)
            if !self.on_demand.contains(id) || !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Model(id.clone())) {
                continue;
            }
            if let Some(Some(_)) = slot.take() {
                gone.models += 1;
            }
        }
        for (file, slot) in &mut self.items {
            if !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Item(file.clone())) {
                continue;
            }
            if let Some(Some(_)) = slot.take() {
                gone.items += 1;
            }
        }
        // Items lying on the ground made from item models let go of.
        let items = &self.items;
        self.lying.borrow_mut().retain(|id, _| {
            let item = id.strip_prefix(LYING).and_then(|i| db.item(i)).and_then(|d| d.model.as_ref());
            item.is_some_and(|m| items.get(&m.file).is_some_and(|s| s.get().is_some_and(Option::is_some)))
        });
        // What is still held is counted again, not subtracted model by model: a picture several
        // models share is counted by its share ([`Models::bytes_of`]), which grows for those still
        // held as the others go, so the shares of the ones let go add up to more than was held.
        let kept = self.held_bytes();
        (gone.mb, gone.kept_mb) = (mb(held.saturating_sub(kept)), mb(kept));
        (gone.models + gone.items > 0).then_some(gone)
    }

    /// What the loaded models hold, for `RUSTPG_PERF`'s memory lines: `models=N items=N
    /// cpu_mb=N pictures_mb=N gpu_mb=N` (their meshes, clips and textures' pictures, of which the
    /// models' pictures with the mipmaps made ready of them; the textures made from them for
    /// drawing, as the card holds them; estimates).
    pub fn held(&self) -> String {
        let (mut models, mut items, mut cpu, mut pictures, mut gpu) = (0, 0, 0usize, 0usize, 0usize);
        // (On the card as gfx counts it, [`gfx::texture::textures_held`]: every mipmap level and
        // the glow; a texture two owners hold once.)
        let mut seen = std::collections::HashSet::new();
        let mut on_card = |t: &Texture2D| if seen.insert(t.key()) { t.bytes() + t.emissive().map_or(0, Texture2D::bytes) } else { 0 };
        for l in self.loaded.values().filter_map(|s| s.get()).flatten() {
            models += 1;
            cpu += Self::bytes_of(l);
            pictures += Self::picture_bytes(l);
            gpu += l.textures.borrow().values().map(&mut on_card).sum::<usize>();
        }
        for m in self.items.values().filter_map(|s| s.get()).flatten() {
            items += 1;
            cpu += Self::item_bytes(m);
            gpu += m.texture.borrow().as_ref().map_or(0, &mut on_card);
        }
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        format!("models={models} items={items} cpu_mb={:.0} pictures_mb={:.0} gpu_mb={:.0}", mb(cpu), mb(pictures), mb(gpu))
    }

    /// The loaded models with a texture on the card by the top levels the texture detail leaves out
    /// of theirs now ([`Loaded::detail_skip`]): `N0/N1/N2/N3`, and how many of their textures were
    /// made for another detail than the one now (`:other=N`; `status`'s `texture_detail=`).
    pub fn detail_said(&self) -> String {
        let (mut n, mut other) = ([0usize; 4], 0);
        for l in self.loaded.values().filter_map(|s| s.get().and_then(Option::as_ref)).filter(|l| !l.textures.borrow().is_empty()) {
            n[l.detail_skip(1.0).min(3) as usize] += 1;
            other += l.recipes.borrow().values().filter(|r| !r.close && r.skip != l.skip_at(applied(), r.drawn)).count();
        }
        format!("{}/{}/{}/{}:other={other}", n[0], n[1], n[2], n[3])
    }

    /// Models (and item models) still waiting to be loaded beside the frame.
    pub fn loading(&self) -> usize {
        self.loader.as_ref().map_or(0, |l| l.pending())
    }

    /// Models loaded so far (failed ones not counted).
    fn loaded_count(&self) -> usize {
        self.loaded.values().filter(|s| s.get().is_some_and(Option::is_some)).count()
    }

    /// Errors and warnings of the models loaded on demand after the start (said when they were
    /// loaded).
    pub fn later_errors(&self) -> Vec<String> {
        self.later.borrow().clone()
    }

    /// Why model `id` didn't load (as said when it was loaded, at once or later on demand); None
    /// when it loaded or wasn't asked for yet.
    pub fn error_of(&self, id: &str) -> Option<String> {
        let head = format!("model {id}:");
        self.errors.iter().find(|e| e.starts_with(&head)).cloned().or_else(|| self.later.borrow().iter().find(|e| e.starts_with(&head)).cloned())
    }

    /// Notes why models didn't load as found elsewhere ([`Models::check_all`]'s lines, `model ID: …`),
    /// so [`Models::error_of`] knows them before anything asks for those models.
    pub fn note_errors(&self, lines: &[String]) {
        let mut later = self.later.borrow_mut();
        for l in lines {
            if l.starts_with("model ") && !self.errors.contains(l) && !later.contains(l) {
                later.push(l.clone());
            }
        }
    }

    /// What is loaded now of the project's models and item models (not the mannequin, not the
    /// buildings, which are built from the definitions): what a set loaded again for the same
    /// project asks for first ([`Models::need`]), to keep what was shown.
    pub fn loaded_needs(&self) -> Vec<Need> {
        let mut out: Vec<Need> = self.loaded.iter().filter(|(id, s)| id.as_str() != MANNEQUIN && crate::building::prop_of(id).is_none() && s.get().is_some_and(Option::is_some)).map(|(id, _)| Need::Model(id.clone())).collect();
        out.extend(self.items.iter().filter(|(_, s)| s.get().is_some_and(Option::is_some)).map(|(f, _)| Need::Item(f.clone())));
        out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        out
    }

    /// Every model and item model of `db` read from its files once, `threads` side by side, and let
    /// go of at once (at most `threads` held at a time; one this process holds already is taken
    /// as it is: [`super::shared`]): what didn't load, said as loading says it (`model ID: …`,
    /// `item model ID (FILE): …`). The editor's check of every model, which it doesn't load to
    /// show.
    pub fn check_all(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync), stamp: &(dyn Fn(&str) -> Option<super::shared::Stamp> + Sync), threads: usize) -> Vec<String> {
        let mut needs: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
        needs.extend(item_files(db));
        // (What was made is dropped in the thread that made it: only the error comes back.)
        let failed = super::loading::run_side_by_side(&needs, threads.max(1), &|n| make(n, &db.models, read, stamp).err());
        let mut out = Vec::new();
        for (n, e) in needs.iter().zip(failed) {
            let Some(e) = e else { continue };
            match n {
                Need::Model(id) => out.push(format!("model {id}: {e}")),
                Need::Item(file) => out.extend(db.items.iter().filter(|it| it.model.as_ref().is_some_and(|m| &m.file == file)).map(|it| format!("item model {} ({file}): {e}", it.id))),
            }
        }
        out
    }

    /// The built-in mannequin (characters without a model are drawn as it), unless the project
    /// has its own.
    fn add_mannequin(&mut self, db: &Database) {
        if db.model(MANNEQUIN).is_some() {
            return;
        }
        let def = ModelDef { clips: crate::model::guess_clips(&crate::model::clip_names(MANNEQUIN_CLIPS).unwrap_or_default()), clip_files: vec![BUILTIN_CLIPS.into()], ..ModelDef::new(MANNEQUIN, BUILTIN) };
        let builtin = |p: &str| -> std::io::Result<Vec<u8>> {
            Ok(match p {
                BUILTIN => MANNEQUIN_GLB.to_vec(),
                _ => MANNEQUIN_CLIPS.to_vec(),
            })
        };
        match load_one(&def, &db.models, &builtin, &|_| Some((0, 0, 0, 0))) {
            Ok(core) => {
                self.loaded.insert(MANNEQUIN.into(), ready(Loaded::of(core)));
            }
            Err(e) => eprintln!("[models] the built-in mannequin: {e:#}"),
        }
    }

    /// Puts what loading `n` made into its place, loaded all at once: errors into [`Self::errors`]
    /// (said as they always were).
    fn install_at_once(&mut self, db: &Database, n: &Need, r: Result<(Made, f64), String>) {
        match (n, r) {
            (Need::Model(id), Ok((Made::Model(core), _))) => {
                self.loaded.insert(id.clone(), ready(Loaded::of(core)));
            }
            (Need::Model(id), Ok((Made::Building(core, levels), _))) => {
                let l = Loaded::of(core);
                *l.levels.borrow_mut() = levels;
                self.loaded.insert(id.clone(), ready(l));
            }
            (Need::Item(file), Ok((Made::Item(core), _))) => {
                self.items.insert(file.clone(), ready(ItemMesh { core, texture: RefCell::new(None) }));
            }
            (Need::Model(id), r) => {
                let e = r.err().unwrap_or_default();
                eprintln!("[models] {id}: {e}");
                self.errors.push(format!("model {id}: {e}"));
                let slot = Slot::new();
                let _ = slot.set(None);
                self.loaded.insert(id.clone(), slot);
            }
            (Need::Item(file), r) => {
                let e = r.err().unwrap_or_default();
                for it in db.items.iter().filter(|it| it.model.as_ref().is_some_and(|m| &m.file == file)) {
                    eprintln!("[models] item {}: {e}", it.id);
                    self.errors.push(format!("item model {} ({file}): {e}", it.id));
                }
                let slot = Slot::new();
                let _ = slot.set(None);
                self.items.insert(file.clone(), slot);
            }
        }
    }

    /// Puts what loading `n` made into its place (if it is still empty): a failure is said here,
    /// once.
    fn install(&self, n: &Need, r: Result<(Made, f64), String>) {
        match n {
            Need::Model(id) => {
                if let Some(slot) = self.loaded.get(id).filter(|s| s.get().is_none()) {
                    let _ = slot.set(self.made_model(id, r));
                }
                self.building_arrived(id);
            }
            Need::Item(file) => {
                if let Some(slot) = self.items.get(file).filter(|s| s.get().is_none()) {
                    let _ = slot.set(self.made_item(file, r));
                }
            }
        }
    }

    fn made_model(&self, id: &str, r: Result<(Made, f64), String>) -> Option<Loaded> {
        let mut l = self.made_model_as_is(id, r)?;
        l.drawn_most = self.drawn_most.get(id).copied().unwrap_or(1.0);
        Some(l)
    }

    fn made_model_as_is(&self, id: &str, r: Result<(Made, f64), String>) -> Option<Loaded> {
        match r {
            Ok((Made::Model(core), _)) => {
                let mut l = Loaded::with_picture(core, self.lets_go_of_pictures);
                // A definition edited while it was being read ([`Models::set_def`]): taken as an
                // edit of a loaded one is, or read again when its files changed.
                if let Some(now) = self.def_now(id).filter(|d| l.def != effective(d, l.fitted.as_deref())) {
                    match redefine(&mut l, &now) {
                        Ok(pieces) => self.cache.borrow_mut().forget(|k| pieces.unwrap_or(false) || k.model == id),
                        Err(()) => {
                            // (Read again with the definition as it is now: taken as it comes.)
                            return match self.loader.as_ref()?.take(&Need::Model(id.to_string())) {
                                Ok((Made::Model(core), _)) => Some(Loaded::with_picture(core, self.lets_go_of_pictures)),
                                r => self.made_model(id, r),
                            };
                        }
                    }
                }
                Some(l)
            }
            Ok((Made::Building(core, levels), _)) => {
                let l = Loaded::with_picture(core, self.lets_go_of_pictures);
                *l.levels.borrow_mut() = levels;
                Some(l)
            }
            r => {
                let e = r.err().unwrap_or_else(|| "not a model".into());
                eprintln!("[models] {id}: {e}");
                self.later.borrow_mut().push(format!("model {id}: {e}"));
                None
            }
        }
    }

    fn made_item(&self, file: &str, r: Result<(Made, f64), String>) -> Option<ItemMesh> {
        match r {
            Ok((Made::Item(core), _)) => Some(ItemMesh { core, texture: RefCell::new(None) }),
            r => {
                let e = r.err().unwrap_or_else(|| "not an item model".into());
                eprintln!("[models] item model {file}: {e}");
                self.later.borrow_mut().push(format!("item model {file}: {e}"));
                None
            }
        }
    }

    /// Model `id`'s definition as models loading on demand read it now (None: loaded at once, or
    /// not one of the project's).
    fn def_now(&self, id: &str) -> Option<ModelDef> {
        let (defs, at) = self.defs.as_ref()?;
        lock(defs).get(*at.get(id)?).cloned()
    }

    /// Loaded model `id` (loaded now when it is the project's and hasn't arrived yet).
    fn get(&self, id: &str) -> Option<&Loaded> {
        let slot = self.loaded.get(id)?;
        slot.get_or_init(|| {
            let loader = self.loader.as_ref()?;
            // (`RUSTPG_PERF`: what a frame waited for here, a model asked for that hadn't arrived.)
            let _t = crate::perf::span("model_on_the_spot");
            let watch = crate::perf::Watch::start();
            let made = self.made_model(id, loader.take(&Need::Model(id.to_string())));
            self.building_arrived(id);
            crate::perf::step("map", "model_on_the_spot", watch.total(), &format!("id={id}"));
            made
        })
        .as_ref()
    }

    /// Building `id` (or any other model: nothing) is in its place: once every building asked
    /// for is, the pictures read for them are let go of ([`BuildingKit::forget`]).
    fn building_arrived(&self, id: &str) {
        let Some(b) = self.buildings.as_ref().filter(|b| b.builds(id)) else { return };
        let mut waits = self.building_waits.borrow_mut();
        waits.remove(id);
        if waits.is_empty() {
            b.forget();
        }
    }

    /// Item model `file` (loaded now when it hasn't arrived yet).
    fn item(&self, file: &str) -> Option<&ItemMesh> {
        let slot = self.items.get(file)?;
        slot.get_or_init(|| {
            let loader = self.loader.as_ref()?;
            self.made_item(file, loader.take(&Need::Item(file.to_string())))
        })
        .as_ref()
    }

    /// Takes what loading beside the frame finished.
    fn take_arrived(&self) {
        let Some(loader) = &self.loader else { return };
        let arrived = loader.drain();
        if arrived.is_empty() {
            return;
        }
        for (n, r) in arrived {
            self.install(&n, r);
        }
        // Loading the rest beside the frame stops once the models hold more than the budget (what
        // a map about to be entered asked for still comes): until the next map is entered nothing
        // would stop it, and from a small map it read every model of the project (the example's
        // 1.1 GB, once the buildings no longer filled the budget at the start).
        if self.loads_the_rest && !self.rest_stopped.get() && self.held_bytes() as f64 / (1024.0 * 1024.0) > self.let_go_above.unwrap_or(LET_GO_ABOVE_MB) {
            self.rest_stopped.set(true);
            loader.forget_waiting();
            let asked: Vec<Need> = self.beside.borrow().iter().filter(|n| self.slot_empty(n)).cloned().collect();
            if !asked.is_empty() {
                loader.queue_first(&asked);
                loader.background(super::loading::THREADS_BESIDE);
            }
            if crate::perf::on() {
                crate::perf::say(&format!("models rest_stopped held_mb={:.0} asked={}", self.held_bytes() as f64 / (1024.0 * 1024.0), asked.len()));
            }
        }
    }
    /// Builds the models of the building props of `db` ([`crate::building`]), their pictures read
    /// through `read`.
    fn add_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        let others = neighbours(db, None);
        // Their meshes and pictures here (the pictures are read through `picture`), then each
        // made a model with its texture ready for the card side by side ([`Levels`]: a
        // building's texture is large, and the first frame showing it only uploads it).
        let built: Vec<std::sync::Mutex<Option<(ModelDef, Model)>>> = db
            .props
            .iter()
            .filter(|p| p.model.is_empty())
            .filter_map(|p| {
                let shape = p.building.as_ref()?;
                let built = crate::building::build_joined(shape, p.hitbox, picture, &others);
                let id = crate::building::model_id(&p.id);
                Some(std::sync::Mutex::new(Some((building_def(&id, &p.name, built.height), built.model))))
            })
            .collect();
        let cores = super::loading::run_side_by_side(&built, super::loading::threads_now(), &|b| {
            let (def, model) = b.lock().ok()?.take()?;
            Some(building_core(&def, model))
        });
        for (core, levels) in cores.into_iter().flatten() {
            let l = Loaded::with_picture(std::sync::Arc::new(core), self.lets_go_of_pictures);
            *l.levels.borrow_mut() = levels;
            self.loaded.insert(l.def.id.clone(), ready(l));
        }
    }

    /// Builds the building props' models again (one changed in the editor), their pictures
    /// through `picture`: the old ones and their rendered poses go.
    pub fn rebuild_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        self.loaded.retain(|id, _| crate::building::prop_of(id).is_none());
        self.cache.borrow_mut().forget(|k| crate::building::prop_of(&k.model).is_some());
        self.add_buildings(db, picture);
    }

    /// Builds building prop `p`'s model again (its shape is being edited: `db` may still hold the
    /// old one), and those of the buildings joined to it, their pictures through `picture`; a
    /// prop that is no building loses it.
    pub fn rebuild_building(&mut self, p: &crate::defs::PropDef, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        let others = neighbours(db, Some(p));
        let partners: Vec<&crate::defs::PropDef> = db.props.iter().filter(|o| o.id != p.id && o.building.as_ref().is_some_and(|b| b.joins.iter().any(|j| j.prop == p.id))).collect();
        for q in std::iter::once(p).chain(partners) {
            let id = crate::building::model_id(&q.id);
            self.loaded.remove(&id);
            self.cache.borrow_mut().forget(|k| k.model == id);
            if let (Some(shape), true) = (&q.building, q.model.is_empty()) {
                let built = crate::building::build_joined(shape, q.hitbox, picture, &others);
                let def = building_def(&id, &q.name, built.height);
                self.loaded.insert(id, ready(loaded(&def, &Database::default(), built.model, None)));
            }
        }
    }

    /// Whether model `id` is the very same loaded model here and in `other`: read once and shared
    /// ([`super::shared`]).
    pub fn shares(&self, other: &Models, id: &str) -> bool {
        matches!((self.get(id), other.get(id)), (Some(a), Some(b)) if std::sync::Arc::ptr_eq(&a.core, &b.core))
    }

    /// Forgets every rendered pose (an item model's marks changed), and the items lying on the
    /// ground made from them.
    pub fn clear_poses(&self) {
        let mut c = self.cache.borrow_mut();
        c.forget(|_| true);
        c.live.clear();
        drop(c);
        self.lying.borrow_mut().clear();
    }

    /// Makes the still model of an item lying on the ground (`id` = [`lying_id`]) when it isn't
    /// made yet: the item's own model turned as [`crate::model::lying_rotation`] says, as large as
    /// in the hand times [`LYING_SCALE`] (at least [`LYING_MIN`] long), standing on the ground with
    /// its middle at the origin.
    /// Nothing for other ids, items without a 3D model or one that didn't load.
    fn ensure_lying(&self, db: &Database, id: &str) {
        let Some(item) = id.strip_prefix(LYING) else { return };
        if self.lying.borrow().contains_key(id) {
            return;
        }
        let Some((spec, mesh)) = db.item(item).and_then(|d| d.model.as_ref()).and_then(|m| self.item(&m.file).map(|mesh| (m, mesh))) else { return };
        let pts: Vec<Vec3> = mesh.points.iter().map(|p| p.0).collect();
        // Along the screen, a little down to the right; standing, its front to the viewer
        // (directions before the view's turn, which `render` adds).
        let tilt = 20f32.to_radians();
        let unturn = Quat::from_rotation_y(-ISO_TURN);
        let along = unturn * vec3(tilt.cos(), 0.0, tilt.sin());
        let toward = unturn * Vec3::Z;
        let rot = crate::model::lying_rotation(Vec3::from(spec.axis), item_front(spec, mesh), spec.hold, &pts, along, toward);
        // Model units = world pixels.
        let k = (spec.size * LYING_SCALE).max(LYING_MIN) / mesh.len;
        let placed: Vec<(Vec3, Vec3)> = mesh.points.iter().map(|(p, n)| (rot * (*p * k), rot * *n)).collect();
        let (lo, hi) = placed.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        let shift = vec3(-(lo.x + hi.x) / 2.0, -lo.y, -(lo.z + hi.z) / 2.0);
        let vertices = placed.iter().zip(&mesh.uvs).zip(&mesh.colors).map(|(((p, n), uv), color)| crate::model::SkinVertex { pos: *p + shift, normal: *n, uv: *uv, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: *color }).collect();
        // (At least 4 pixels high: a frame's smallest; the drawing grows the frame to fit.)
        let height = (hi.y - lo.y).max(4.0);
        let def = ModelDef { name: item.to_string(), height, stand: height, ..ModelDef::new(id, "") };
        let mut still = Model::still(vertices, mesh.indices.clone(), mesh.image.clone());
        still.emissive = mesh.glow.clone();
        let l = loaded(&def, &Database::default(), still, None);
        self.lying.borrow_mut().insert(id.to_string(), l);
    }

    /// Whether item `item` is drawn from its 3D model while it lies on the ground (it has one,
    /// and it loaded).
    pub fn lies_in_3d(&self, db: &Database, item: &str) -> bool {
        db.item(item).and_then(|d| d.model.as_ref()).is_some_and(|m| self.item(&m.file).is_some())
    }

    /// Where item `item` lying on the ground turned to `facing` covers it (world pixels from the
    /// point it lies on: x east, y south) and how high it is; None when it isn't drawn in 3D.
    pub fn lying_size(&self, db: &Database, item: &str, facing: Facing) -> Option<(Rect, f32)> {
        let id = lying_id(item);
        self.ensure_lying(db, &id);
        let height = self.lying.borrow().get(&id)?.height;
        Some((self.ground_rect(&id, facing)?, height))
    }

    /// An inventory icon of an item's model (`size` pixels square): the model alone, turned as
    /// [`icon_rotation`] says (a weapon's handle pointing up-right like the drawn icons, a coin's
    /// face, a potion standing), lit as the game's windows light figures and outlined. Needs a
    /// graphics device.
    pub fn render_item_icon(&self, spec: &crate::defs::ItemModel, size: u32) -> Option<Image> {
        let mesh = self.item(&spec.file)?;
        let rot = icon_rotation(spec, mesh);
        let pts: Vec<(Vec3, Vec3)> = mesh.points.iter().map(|(p, n)| (rot * (*p - Vec3::from(spec.grip)), rot * *n)).collect();
        let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        let center = (lo + hi) / 2.0;
        let span = (hi.x - lo.x).max(hi.y - lo.y) * 1.12;
        let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref(), mesh.glow.as_ref(), mesh.wrap, 0)).clone();
        // (Through the scene's pass, lit as the game's windows light figures; seen from the front,
        // the file's +z toward the viewer, as an orthographic camera `span` units across.)
        let bone = Mat4::from_translation(-center) * Mat4::from_quat(rot) * Mat4::from_translation(-Vec3::from(spec.grip));
        let part = LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: Some(texture), bones: vec![bone], sway: None };
        let view = glam::camera::rh::proj::directx::orthographic(-span / 2.0, span / 2.0, -span / 2.0, span / 2.0, 0.1, 50.0) * glam::camera::rh::view::look_at_mat4(vec3(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y);
        let picture = super::scene3d::parts_picture(self, &[part], view, size, size)?;
        // Outlined: four dark copies a pixel aside under it.
        let out = render_target_ex(size, size, RenderTargetParams { sample_count: 1 });
        let m = premul_material(&mut self.cache.borrow_mut());
        push_camera_state();
        set_camera(&page_camera(&out));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        gl_use_material(&m);
        let sz = Some(vec2(size as f32, size as f32));
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            draw_texture_ex(&picture, dx, dy, premul(Color::new(0.15, 0.10, 0.09, 0.5)), DrawTextureParams { dest_size: sz, ..Default::default() });
        }
        draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: sz, ..Default::default() });
        gl_use_default_material();
        pop_camera_state();
        // (Premultiplied on the card; a picture file's colours aren't.)
        let mut image = out.texture.get_texture_data();
        for px in image.bytes.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                *px = [(px[0] as u32 * 255 / a).min(255) as u8, (px[1] as u32 * 255 / a).min(255) as u8, (px[2] as u32 * 255 / a).min(255) as u8, px[3]];
            }
        }
        Some(image)
    }

    /// Whether an item model file is loaded.
    pub fn has_item_model(&self, file: &str) -> bool {
        self.item(file).is_some()
    }

    /// An item model's triangles (indices into its points).
    pub fn item_indices(&self, file: &str) -> Vec<u16> {
        self.item(file).map(|m| m.indices.clone()).unwrap_or_default()
    }

    /// An item model's points (as in the file) and longest side, for the editor's estimates.
    pub fn item_points(&self, file: &str) -> Option<(Vec<Vec3>, f32)> {
        self.item(file).map(|m| (m.points.iter().map(|p| p.0).collect(), m.len))
    }

    pub fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// The model a look is drawn as (its own, else the mannequin), without loading it: a model of
    /// the project not loaded yet counts as its own (it is drawn once it has arrived; one that
    /// failed to load is the mannequin). Sizes by race need no more ([`Self::look_of`] loads it).
    pub fn look_model<'a>(&self, a: &'a Appearance) -> &'a str {
        match self.loaded.get(&a.model).map(|s| s.get()) {
            Some(None) | Some(Some(Some(_))) => &a.model,
            None | Some(Some(None)) => MANNEQUIN,
        }
    }

    /// What a look is drawn as: its model, else the mannequin.
    pub fn look_of(&self, a: &Appearance) -> Appearance {
        let model = if self.has(&a.model) { a.model.clone() } else { MANNEQUIN.to_string() };
        Appearance { model, ..a.clone() }
    }

    /// The facing a still picture of a look shows best (thumbnails, cards): the side of a model
    /// that is long from nose to tail (a wolf, a horse, a shark), else the front.
    pub fn portrait_facing(&self, a: &Appearance) -> Facing {
        if self.get(&a.model).is_some_and(|l| l.long) {
            Facing::Left
        } else {
            Facing::Down
        }
    }

    /// A model's frame size in world pixels (as a figure's frame).
    /// Where still model `id` stands on the ground, turned to `facing`: world pixels from its
    /// origin (x east, y south); None for figures and models in the air (a torch on a wall).
    pub fn ground_rect(&self, id: &str, facing: Facing) -> Option<Rect> {
        let lying = self.lying.borrow();
        let l = self.get(id).or_else(|| lying.get(id))?;
        let g = l.ground?;
        let k = l.def.height / l.height.max(1e-3);
        let yaw = facing_yaw(facing);
        let (s, c) = yaw.sin_cos();
        let corners = [vec2(g.x, g.y), vec2(g.x + g.w, g.y), vec2(g.x, g.y + g.h), vec2(g.x + g.w, g.y + g.h)].map(|p| vec2(p.x * c + p.y * s, -p.x * s + p.y * c) * k);
        let (lo, hi) = corners.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
    }

    /// Whether still model `id` is in the air: its lowest point off the ground (a torch on a wall,
    /// wares on a counter's top), so it casts no ground shadow. False for figures and for models
    /// not loaded.
    pub fn in_the_air(&self, id: &str) -> bool {
        self.get(id).is_some_and(|l| l.ground.is_none() && l.model.clips.is_empty() && l.model.joints.len() <= 1)
    }

    /// How high the lowest point of still model `id` is above the ground it stands on (world
    /// pixels): a window's sill on a wall's face, wares on a counter's top. None for figures and
    /// for models not loaded.
    pub fn lowest(&self, id: &str) -> Option<f32> {
        let l = self.get(id).filter(|l| l.model.clips.is_empty() && l.model.joints.len() <= 1)?;
        Some(l.lowest * l.def.height / l.height.max(1e-3))
    }

    /// How high the lowest and the highest point of still model `id` are above the ground it
    /// stands on (world pixels): a window's sill and top. None for figures and for models not
    /// loaded.
    pub fn span(&self, id: &str) -> Option<(f32, f32)> {
        let l = self.get(id).filter(|l| l.model.clips.is_empty() && l.model.joints.len() <= 1)?;
        Some((l.lowest * l.def.height / l.height.max(1e-3), l.def.height))
    }

    pub fn frame_size(&self, id: &str) -> Option<(f32, f32)> {
        self.get(id).map(|l| (l.frame.0 as f32 / PX, l.frame.1 as f32 / PX))
    }

    /// Numbers for `status`: live poses kept, pictures of poses kept, pictures drawn this frame,
    /// pictures drawn in all, pictures let go of ([`PICTURES_MB`]).
    pub fn status(&self) -> String {
        let c = self.cache.borrow();
        format!("{}/{}/{}r/{}/{}d", c.live.len(), c.poses.len(), c.renders, c.renders_total, c.dropped)
    }

    /// Poses made this frame so far (live ones and pictures), and in all (`RUSTPG_PERF`: when
    /// they stop climbing, everything in view is drawn).
    pub fn made(&self) -> (u32, u64) {
        let c = self.cache.borrow();
        (c.renders + c.live_now, c.renders_total + c.live_made)
    }

    /// The poses for `RUSTPG_PERF`: `live=N live_made=N live_kb=N pictures=N pictures_mb=N
    /// dropped=N` (live poses kept, made in all, what their bones take; pictures of poses kept,
    /// what they take, let go of).
    pub fn poses_report(&self) -> String {
        let c = self.cache.borrow();
        let kb = c.live.values().filter_map(|(cell, _)| cell.live.as_ref()).map(|l| l.bytes()).sum::<usize>() as f64 / 1024.0;
        format!("live={} live_made={} live_kb={kb:.0} pictures={} pictures_mb={:.1} dropped={}", c.live.len(), c.live_made, c.poses.len(), c.bytes as f64 / (1024.0 * 1024.0), c.dropped)
    }

    /// Call once per frame (resets the per-frame render budget).
    pub fn begin_frame(&self) {
        self.take_arrived();
        self.follow_plan(super::detail::plan());
        self.close_textures();
        self.let_go_of_close_rereads();
        let mut c = self.cache.borrow_mut();
        c.frame += 1;
        // The full-detail textures of close views no longer shown go, with their poses.
        if c.frame > CLOSE_FRAME.with(|f| f.get()) + CLOSE_KEEP_FRAMES && CLOSE_MADE.with(|m| !m.borrow().is_empty()) {
            c.forget(|k| k.detail == 1);
            c.live.retain(|k, _| k.detail != 1);
            for (id, key) in CLOSE_MADE.with(|m| std::mem::take(&mut *m.borrow_mut())) {
                let Some(l) = self.loaded_now(&id) else { continue };
                // (Not one the map view draws at full detail too.)
                let gone = l.recipes.borrow().get(&key).is_some_and(|r| keyed(r.base, l.skip_at(applied(), r.drawn)) != key);
                if gone {
                    l.textures.borrow_mut().remove(&key);
                    l.recipes.borrow_mut().remove(&key);
                }
            }
        }
        // The live poses of the detail before go once the new ones are made (with their textures).
        if self.old_poses_until.get().is_some_and(|f| c.frame > f) {
            self.old_poses_until.set(None);
            let now = hash(&applied());
            c.live.retain(|k, _| k.detail == 1 || k.detail == now);
        }
        c.renders = 0;
        c.live_now = 0;
        c.live_ms = 0.0;
    }

    /// Follows texture detail `target` ([`super::detail::plan`], each frame): when it changed, every
    /// texture on the card that would leave out other levels at `target` is made again beside the
    /// frame (on a thread; a model that let go of its picture reads it again from its file), the
    /// textures before drawn meanwhile; once all are there, the models take `target` (their poses
    /// and still meshes their new textures) and the textures made for the detail before go. On a
    /// fixed clock ([`super::detail::fixed_clock`]) all of it in this frame.
    pub fn follow_plan(&self, target: super::detail::Plan) {
        // Made: sent to the card a few a frame, then taken.
        let adopting = self.adopting.borrow_mut().take();
        if let Some((plan, mut made)) = adopting {
            if plan == target {
                let _t = crate::perf::span("detail_adopt");
                let rest = made.split_off(made.len().min(ADOPT_PER_FRAME));
                self.keep_remade(made);
                if rest.is_empty() {
                    self.take_plan(target);
                } else {
                    *self.adopting.borrow_mut() = Some((plan, rest));
                }
                return;
            }
        }
        let mut remake = self.remake.borrow_mut();
        if let Some((plan, handle, stop)) = remake.as_ref() {
            if *plan == target {
                if !handle.is_finished() {
                    return;
                }
                let Some((_, handle, _)) = remake.take() else { return };
                drop(remake);
                *self.adopting.borrow_mut() = Some((target, handle.join().unwrap_or_default()));
                return;
            }
            // (Made for a detail no longer wanted: told to stop, and dropped.)
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            *remake = None;
        }
        drop(remake);
        if applied() == target && !STALE.with(|s| s.replace(false)) {
            return;
        }
        let jobs = self.remake_jobs(target);
        if jobs.is_empty() {
            if applied() != target {
                self.take_plan(target);
            }
            return;
        }
        let rework = self.rework.clone();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        if super::detail::fixed_clock() {
            let made = remade(jobs, rework, &stop);
            self.keep_remade(made);
            self.take_plan(target);
            return;
        }
        let told = stop.clone();
        match std::thread::Builder::new().name("rustpg-detail".into()).spawn(move || remade(jobs, rework, &told)) {
            Ok(h) => *self.remake.borrow_mut() = Some((target, h, stop)),
            Err(_) => self.take_plan(target),
        }
    }

    /// The textures on the card that `target` wants with other levels left out, as jobs (each
    /// look's once; a picture let go of read again, but not a building's: its texture is whole).
    fn remake_jobs(&self, target: super::detail::Plan) -> Vec<Remake> {
        let mut out: Vec<Remake> = Vec::new();
        for (id, slot) in &self.loaded {
            let Some(Some(l)) = slot.get() else { continue };
            let textures = l.textures.borrow();
            let recipes = l.recipes.borrow();
            let mut keys = std::collections::HashSet::new();
            for r in recipes.values().filter(|r| !r.close) {
                let skip = l.skip_at(target, r.drawn);
                let key = keyed(r.base, skip);
                if skip == r.skip || textures.contains_key(&key) || !keys.insert(key) {
                    continue;
                }
                let picture = l.image();
                if picture.is_none() && (!self.on_demand.contains(id) || crate::building::prop_of(id).is_some()) {
                    continue;
                }
                let tints = r.tints.iter().filter_map(|(n, c)| l.masks.iter().find(|m| m.name == *n).map(|m| (m.clone(), *c))).collect();
                let recipe = Recipe { skip, close: false, ..r.clone() };
                let job = TextureJob { target: TextureTarget::Model(id.clone(), key), image: None, glow: l.emissive.clone(), features: r.features.clone(), tints, skip, recipe: Some(recipe) };
                out.push(Remake { reread: picture.is_none().then(|| id.clone()), job, picture });
            }
        }
        out
    }

    /// The full-detail textures close views asked for of models that let go of their pictures
    /// ([`CLOSE_WANTED`]): the pictures read again and the textures made beside the frame (on a
    /// thread; on a fixed clock in this frame, [`super::detail::fixed_clock`]), as a change of plan
    /// makes them ([`remade`]); once on the card the close views' poses are made again with them,
    /// and each goes once no close view showed its model for [`CLOSE_KEEP_FRAMES`]
    /// ([`Models::let_go_of_close_rereads`]). (A dialog's bust of a whole model without colour
    /// features, e.g. the example's guard: about 5 MB on the card while it shows.)
    fn close_textures(&self) {
        let running = self.close_remake.borrow().as_ref().map(|h| h.is_finished());
        let made = match running {
            Some(false) => return,
            Some(true) => self.close_remake.borrow_mut().take().and_then(|h| h.join().ok()).unwrap_or_default(),
            None => {
                let wanted = CLOSE_WANTED.with(|w| std::mem::take(&mut *w.borrow_mut()));
                let mut jobs: Vec<Remake> = Vec::new();
                for (id, key, recipe) in wanted {
                    let Some(l) = self.loaded_now(&id).filter(|l| self.on_demand.contains(&id) && l.image().is_none() && !l.textures.borrow().contains_key(&key)) else { continue };
                    if jobs.iter().any(|j| j.job.target == TextureTarget::Model(id.clone(), key)) {
                        continue;
                    }
                    let job = TextureJob { target: TextureTarget::Model(id.clone(), key), image: None, glow: l.emissive.clone(), features: Vec::new(), tints: Vec::new(), skip: 0, recipe: Some(recipe) };
                    jobs.push(Remake { job, picture: None, reread: Some(id) });
                }
                if jobs.is_empty() || self.rework.is_none() {
                    return;
                }
                let rework = self.rework.clone();
                let stop = std::sync::atomic::AtomicBool::new(false);
                if !super::detail::fixed_clock() {
                    if let Ok(h) = std::thread::Builder::new().name("rustpg-close".into()).spawn(move || remade(jobs, rework, &stop)) {
                        *self.close_remake.borrow_mut() = Some(h);
                    }
                    return;
                }
                remade(jobs, rework, &stop)
            }
        };
        if made.is_empty() {
            return;
        }
        let frame = self.cache.borrow().frame;
        for t in &made {
            if let TextureTarget::Model(id, key) = &t.target {
                CLOSE_REREAD.with(|m| m.borrow_mut().push((id.clone(), *key, frame)));
            }
        }
        self.keep_remade(made);
        self.forget_close_poses();
    }

    /// The textures [`Models::close_textures`] made that no close view showed for
    /// [`CLOSE_KEEP_FRAMES`] go (not one the map view draws at this detail too).
    fn let_go_of_close_rereads(&self) {
        let frame = self.cache.borrow().frame;
        let gone: Vec<(String, u64)> = CLOSE_REREAD.with(|m| {
            let mut m = m.borrow_mut();
            let gone = m.iter().filter(|(_, _, seen)| frame > seen + CLOSE_KEEP_FRAMES).map(|(id, key, _)| (id.clone(), *key)).collect();
            m.retain(|(_, _, seen)| frame <= seen + CLOSE_KEEP_FRAMES);
            gone
        });
        if gone.is_empty() {
            return;
        }
        for (id, key) in gone {
            let Some(l) = self.loaded_now(&id) else { continue };
            if l.recipes.borrow().get(&key).is_some_and(|r| r.close && keyed(r.base, l.skip_at(applied(), r.drawn)) != key) {
                l.textures.borrow_mut().remove(&key);
                l.recipes.borrow_mut().remove(&key);
            }
        }
        self.forget_close_poses();
    }

    /// The close views' poses go (they hold the textures they were made with): made again when next
    /// asked for.
    fn forget_close_poses(&self) {
        let mut c = self.cache.borrow_mut();
        c.forget(|k| k.detail == 1);
        c.live.retain(|k, _| k.detail != 1);
    }

    /// Sends textures made again for another detail to the card (models let go of meanwhile left out).
    fn keep_remade(&self, made: Vec<TextureMade>) {
        for t in made {
            if let TextureTarget::Model(id, key) = &t.target {
                if let Some(l) = self.loaded_now(id).filter(|l| !l.textures.borrow().contains_key(key)) {
                    l.keep_texture(*key, t.upload(l.model.wrap), t.recipe.clone().unwrap_or_default());
                }
            }
        }
    }

    /// The models take texture detail `target`: their poses are made again with it (the textures
    /// are there), and each texture another of the same look replaces at `target` goes (the close
    /// views' by their own rule).
    fn take_plan(&self, target: super::detail::Plan) {
        APPLIED.with(|a| a.set(target));
        self.detail_stamp.set(self.detail_stamp.get() + 1);
        let now = hash(&target);
        let mut c = self.cache.borrow_mut();
        // (Live poses of the detail before stay a little: a figure past the frame's budget of new
        // poses shows one of them meanwhile, its texture with it.)
        c.forget(|k| k.detail != 1 && k.detail != now);
        self.old_poses_until.set(Some(c.frame + OLD_POSES_FRAMES));
        drop(c);
        for l in self.loaded.values().filter_map(|s| s.get().and_then(Option::as_ref)) {
            let gone: Vec<u64> = {
                let textures = l.textures.borrow();
                let recipes = l.recipes.borrow();
                recipes.iter().filter(|(_, r)| !r.close).filter(|(_, r)| { let w = l.skip_at(target, r.drawn); w != r.skip && textures.contains_key(&keyed(r.base, w)) }).map(|(k, _)| *k).collect()
            };
            for k in gone {
                l.textures.borrow_mut().remove(&k);
                l.recipes.borrow_mut().remove(&k);
            }
        }
    }

    /// How many times the models took another texture detail ([`Models::follow_plan`]): the scene's
    /// still meshes take their textures again when it changed.
    pub fn detail_stamp(&self) -> u64 {
        self.detail_stamp.get()
    }

    /// Whether textures are being made again for another texture detail (tests, `status`).
    pub fn remaking(&self) -> bool {
        self.remake.borrow().is_some() || self.adopting.borrow().is_some()
    }

    /// The texture of model `id`'s still mesh at the detail now when it is on the card (nothing
    /// made, nothing loaded).
    pub fn still_texture_now(&self, id: &str) -> Option<Texture2D> {
        let l = self.loaded_now(id)?;
        l.textures.borrow().get(&texture_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None, l.detail_skip(1.0))).cloned()
    }

    /// Model `id` when it is loaded now (never loads it).
    fn loaded_now(&self, id: &str) -> Option<&Loaded> {
        self.loaded.get(id)?.get()?.as_ref()
    }

    /// Poses asked for from now on are of a close view (`on`: the creator's figure, the character
    /// window's, a dialog's bust): their textures at full detail ([`super::detail`]), made when first
    /// asked for and let go of a while after no close view showed them; `false` after drawing it.
    pub fn set_close(&self, on: bool) {
        CLOSE.with(|c| c.set(on));
        if on {
            CLOSE_FRAME.with(|f| f.set(self.cache.borrow().frame));
        }
    }

    /// The pose: live while the scene is collected and everywhere after [`Models::set_live`] (the
    /// game), else its picture at [`PX`] ([`Models::picture`]).
    pub fn pose(&self, db: &Database, req: &PoseReq) -> Option<Cell> {
        self.pose_with(db, req, true, PX, self.live_now())
    }

    /// The textures the figures of `looks` (with what they wear and hold) and item models `items`
    /// would make when first drawn and haven't yet, as jobs for another thread (their CPU work: a
    /// look's colours, the picture bled, its mipmaps); [`Self::adopt_texture`] sends what a job
    /// made to the card. A map change makes those of the map ahead in its black
    /// (`runtime/arrival.rs`): a figure's first pose otherwise makes its texture in the frame that
    /// draws it (10 to 15 ms of a debug build's frame).
    pub fn texture_jobs(&self, db: &Database, looks: &[(Appearance, Gear)], items: &[String]) -> Vec<TextureJob> {
        let mut out: Vec<TextureJob> = Vec::new();
        let mut add = |job: TextureJob| {
            if !out.iter().any(|j| j.target == job.target) {
                out.push(job);
            }
        };
        for (look, gear) in looks {
            let a = self.look_of(look);
            let Some(l) = self.get(&a.model) else { continue };
            let drawn = l.drawn_most.max(a.scale());
            if let Some(job) = texture_job(l, &a, None, drawn) {
                add(job);
            }
            for id in parts_of(db, &a.model, &a, gear) {
                if let Some(job) = self.get(&id).and_then(|p| texture_job(p, &a, Some(&l.def), drawn)) {
                    add(job);
                }
            }
            for f in gear.weapon.iter().chain(&gear.offhand).chain(&gear.back).filter_map(|i| db.item(i)?.model.as_ref().map(|m| m.file.clone())) {
                if let Some(job) = self.item_texture_job(&f) {
                    add(job);
                }
            }
        }
        for f in items {
            if let Some(job) = self.item_texture_job(f) {
                add(job);
            }
        }
        out
    }

    fn item_texture_job(&self, file: &str) -> Option<TextureJob> {
        let mesh = self.item(file)?;
        if mesh.texture.borrow().is_some() {
            return None;
        }
        Some(TextureJob { target: TextureTarget::Item(file.to_string()), image: mesh.image.clone(), glow: mesh.glow.clone(), features: Vec::new(), tints: Vec::new(), skip: 0, recipe: None })
    }

    /// Sends a texture [`TextureJob::make`] made to the card, where the first drawing of its figure
    /// or item finds it (one made meanwhile stays).
    pub fn adopt_texture(&self, made: TextureMade) {
        match &made.target {
            TextureTarget::Model(id, key) => {
                let Some(l) = self.get(id) else { return };
                if l.textures.borrow().contains_key(key) {
                    return;
                }
                l.keep_texture(*key, made.upload(l.model.wrap), made.recipe.clone().unwrap_or_default());
            }
            TextureTarget::Item(file) => {
                let Some(mesh) = self.item(file) else { return };
                if mesh.texture.borrow().is_none() {
                    let t = made.upload(mesh.wrap);
                    *mesh.texture.borrow_mut() = Some(t);
                }
            }
        }
    }

    /// The pose's picture at density `px` (picture pixels per world pixel; a portrait always at
    /// [`PX`]): drawn now when needed and the frame's budget ([`RENDERS_PER_FRAME`]) allows, else
    /// a nearby pose's meanwhile. The editor's thumbnails and workshops.
    pub fn picture(&self, db: &Database, req: &PoseReq, px: f32) -> Option<Cell> {
        self.pose_with(db, req, true, px, false)
    }

    /// Poses are live everywhere ([`Cell::live`]: the game's figures in the scene and in its
    /// windows), not only while the scene is collected (the editor's map view; its thumbnails and
    /// workshops keep pictures).
    pub fn set_live(&self, on: bool) {
        self.live.set(on);
    }

    /// The frame drawn now is (nearly) covered, by the fade of a map change: past [`COVERED_MS`]
    /// of new live poses a figure never seen before is left out of it (unseen under the black), so
    /// a map full of figures entered spreads their first poses over the first frames of its
    /// fade-in instead of making them all in one.
    pub fn set_covered(&self, on: bool) {
        self.covered.set(on);
    }

    /// The pose's picture, or live (the scene's tests).
    #[cfg(test)]
    pub(crate) fn pose_as(&self, db: &Database, req: &PoseReq, live: bool) -> Option<Cell> {
        self.pose_with(db, req, false, PX, live)
    }

    /// A live pose within the frame's budget, how many live poses are kept and how many this
    /// frame made, and the budget (the scene's tests).
    #[cfg(test)]
    pub(crate) fn pose_live_budgeted(&self, db: &Database, req: &PoseReq) -> (Option<Cell>, usize, u32, u32) {
        let cell = self.pose_with(db, req, true, PX, true);
        let c = self.cache.borrow();
        (cell, c.live.len(), c.live_now, LIVE_PER_FRAME)
    }

    /// Whether a pose asked for now is live: while the scene is collected or everywhere
    /// ([`Models::set_live`]).
    fn live_now(&self) -> bool {
        self.live.get() || super::scene3d::capturing()
    }

    /// A mesh of live poses ([`FigureMesh`]) for the scene: its vertices with their bones (a
    /// model's own joints; one bone for what moves as one) and indices. None when it isn't loaded.
    pub fn figure_mesh(&self, key: &FigureMesh) -> Option<(Vec<gfx::scene::SkinnedVertex>, Vec<u32>)> {
        use gfx::scene::SkinnedVertex;
        let one = |position: Vec3, normal: Vec3, uv: Vec2, color: [u8; 4]| SkinnedVertex { position, uv, color, normal: vec4(normal.x, normal.y, normal.z, 0.0), joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0] };
        match key {
            FigureMesh::Model(id) => {
                let lying = self.lying.borrow();
                let l = self.get(id).or_else(|| lying.get(id))?;
                let m = &l.model;
                let vertices = m.vertices.iter().map(|v| SkinnedVertex { position: v.pos, uv: v.uv, color: v.color, normal: vec4(v.normal.x, v.normal.y, v.normal.z, 0.0), joints: v.joints, weights: v.weights }).collect();
                Some((vertices, m.indices.iter().map(|&i| i as u32).collect()))
            }
            FigureMesh::Rest(id) => {
                let l = self.get(id)?;
                let mut points = Vec::new();
                l.model.skin(&l.model.pose(None, 0.0), &mut points);
                let vertices = points.iter().zip(&l.model.vertices).map(|((p, n), v)| one(*p, *n, v.uv, v.color)).collect();
                Some((vertices, l.model.indices.iter().map(|&i| i as u32).collect()))
            }
            FigureMesh::Item(file) => {
                let m = self.item(file)?;
                let vertices = m.points.iter().zip(&m.uvs).zip(&m.colors).map(|(((p, n), uv), color)| one(*p, *n, *uv, *color)).collect();
                Some((vertices, m.indices.iter().map(|&i| i as u32).collect()))
            }
        }
    }

    /// The head and shoulders of a look as an image ([`BUST`] pixels square, rendered now
    /// whatever the frame's budget; read back from the GPU, so call it once, e.g. when exporting).
    pub fn bust_image(&self, db: &Database, look: &Appearance) -> Option<Image> {
        let look = self.look_of(look);
        let req = PoseReq { look: &look, gear: &Gear::default(), anim: "idle", time: 0.0, once: true, facing: Facing::Down, turn: 0, bust: true };
        let cell = self.pose_with(db, &req, false, PX, false)?;
        // (Drawn with a plain 2D camera: rows come back top first.)
        Some(cell.picture?.get_texture_data())
    }

    /// A pose rendered whole at a size of its own, outside the atlas, as the pictures a sketch is
    /// made from ([`Still`]): `req`'s pose turned a further `yaw(size)` degrees (`size`: what
    /// the pose covers across, up and from front to back, in its own units; positive turns its
    /// front from the viewer toward the right), seen `elevation` degrees from above, scaled to fit
    /// `fit` image pixels (`pad` pixels of clear room on every side included) by what it draws,
    /// what it holds and wears counted, at most `max_scale` image pixels per world pixel (the
    /// game draws it at one, times its look's size); when that keeps it smaller than fitted, it is
    /// drawn at `least + (1 - least) * allowed / fitted` of the fitted size instead, so every pose
    /// fills at least `least` of the room and a smaller one still looks smaller. Rendered now and read back from the GPU: make it
    /// once and keep what is made from it.
    #[allow(clippy::too_many_arguments)]
    pub fn still(&self, db: &Database, req: &PoseReq, yaw: &dyn Fn(Vec3) -> f32, elevation: f32, fit: Vec2, max_scale: f32, least: f32, pad: u32) -> Option<Still> {
        let look = self.look_of(req.look);
        let req = &PoseReq { look: &look, ..*req };
        let l = self.get(&req.look.model)?;
        let (clip_name, _, time) = clip_frame(l, req);
        let part_ids = parts_of(db, &req.look.model, req.look, req.gear);
        let parts: Vec<&Loaded> = part_ids.iter().filter_map(|id| self.get(id)).collect();
        let carried = crate::hands::carried_model(db, &req.gear.carrying).and_then(|id| self.get(&id));
        let mut p = posed(l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time);
        let own = p.turn.inverse();
        let (lo0, hi0) = p.points().map(|q| own.transform_point3(q)).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
        p.turn_by(yaw((hi0 - lo0).max(Vec3::ZERO)).to_radians());
        let (right, down, back) = view_axes(elevation.to_radians());
        // Its drawn bounds on the screen and its depth, in model units.
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for q in p.points() {
            let s = vec3(q.dot(right), q.dot(down), q.dot(back));
            (lo, hi) = (lo.min(s), hi.max(s));
        }
        if lo.x > hi.x {
            return None;
        }
        let size = (hi - lo).truncate().max(Vec2::splat(1e-4));
        let room = fit - Vec2::splat(2.0 * pad as f32 + 1.0);
        // Image pixels per model unit: fitted, and no more than `max_scale` per world pixel, unless
        // that is less than `least` of fitted (then between the two: a rat fills more of the
        // frame, a bat a little less).
        let fitted = (room.x / size.x).min(room.y / size.y);
        let most = max_scale * l.ppu / PX;
        let least = least.clamp(0.0, 1.0);
        let k = if most < fitted { fitted * (least + (1.0 - least) * most / fitted) } else { fitted }.max(1e-3);
        let (w, h) = ((size.x * k).ceil() as u32 + 2 * pad, (size.y * k).ceil() as u32 + 2 * pad);
        // The camera looks at the middle of the bounds, from just in front of the nearest point.
        let mid = (lo + hi) / 2.0;
        let target = right * mid.x + down * mid.y + back * hi.z;
        let depth = (hi.z - lo.z).max(1e-3);
        let camera = Camera3D {
            position: target + back * 1.0,
            target,
            up: Vec3::Y,
            fovy: h as f32 / k,
            aspect: Some(w as f32 / h as f32),
            projection: Projection::Orthographics,
            z_near: 0.5,
            z_far: 1.5 + depth,
        };
        let feet = vec2((0.0 - mid.x) * k + w as f32 / 2.0, (0.0 - mid.y) * k + h as f32 / 2.0);
        // (Through the scene's pass, as the game draws the pose.)
        let [albedo, normal, depth_px] = super::scene3d::live_stills(self, &p.parts, l.def.height.max(4.0) / l.height, camera.matrix(), w, h)?;
        Some(Still { albedo, normal, depth: depth_px, feet, scale: k * PX / l.ppu, z_px: k * (1.0 + depth) })
    }

    /// A contact sheet of `look` as the game draws it: a row per animation, `moments` moments of
    /// it per facing, on `ground` (image pixels, [`PX`] per world pixel; cells of `cell` pixels
    /// with the feet at the same place in each: the middle, three quarters down). Rendered now, whatever the frame's budget.
    /// A figure's cells are twice its frame; a still model's (a prop, a building: [`sheet_cell`])
    /// are at least as large as it draws, so a wide, flat one keeps its sides.
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(&self, db: &Database, look: &Appearance, gear: &Gear, anims: &[String], facings: &[Facing], moments: usize, ground: Color) -> Option<(Image, (u32, u32))> {
        let times: Vec<f32> = (0..moments.max(1)).map(|m| (m as f32 + 0.5) / moments.max(1) as f32).collect();
        self.sheet_at(db, look, gear, anims, facings, &times, ground, PX)
    }

    /// [`Models::sheet`] at chosen moments of each clip (`times`, 0..1) and `px` image pixels per world
    /// pixel (close views: the kit's contact sheets, `examples/figure_sheet.rs`).
    #[allow(clippy::too_many_arguments)]
    pub fn sheet_at(&self, db: &Database, look: &Appearance, gear: &Gear, anims: &[String], facings: &[Facing], times: &[f32], ground: Color, px: f32) -> Option<(Image, (u32, u32))> {
        let moments = times.len().max(1);
        let look = self.look_of(look);
        let l = self.get(&look.model)?;
        let k = px / PX;
        let (fw, fh) = (((l.frame.0 as f32 * k).round() as u32 + 1) & !1, ((l.frame.1 as f32 * k).round() as u32 + 1) & !1);
        let still = l.model.clips.is_empty() && l.model.joints.len() <= 1;
        // Room for swings and for what the figure holds.
        // (Room below the feet too: a building's front corner reaches past them.)
        let (cols, rows) = ((facings.len() * moments).max(1) as u32, anims.len().max(1) as u32);
        let fits = |(cw, ch): (u32, u32)| cols * cw <= 8192 && rows * ch <= 8192;
        if !fits((fw * 2, fh * 2)) {
            return None;
        }
        let mut drawn = Vec::new();
        for (r, anim) in anims.iter().enumerate() {
            for (fi, facing) in facings.iter().enumerate() {
                for m in 0..moments {
                    let time = times.get(m).copied().unwrap_or(0.5);
                    let req = PoseReq { look: &look, gear, anim, time, once: true, facing: *facing, turn: 0, bust: false };
                    let Some(cell) = self.pose_with(db, &req, false, px, false) else { continue };
                    let Some(all) = cell.picture.as_ref().map(|t| t.get_texture_data()) else { continue };
                    drawn.push(((fi * moments + m) as u32, r as u32, cell, all));
                }
            }
        }
        let (cw, ch) = if still { drawn.iter().fold((fw * 2, fh * 2), |size, (_, _, cell, _)| sheet_cell(size, cell)) } else { (fw * 2, fh * 2) };
        if !fits((cw, ch)) {
            return None;
        }
        let mut out = Image::gen_image_color((cols * cw) as u16, (rows * ch) as u16, ground);
        for (col, r, cell, all) in &drawn {
            let feet = ivec2((col * cw + cw / 2) as i32, (r * ch + ch * 3 / 4) as i32);
            let top_left = feet - ivec2(cell.feet.x as i32, cell.feet.y as i32);
            for y in 0..cell.rect.h as i32 {
                for x in 0..cell.rect.w as i32 {
                    let (ox, oy) = (top_left.x + x, top_left.y + y);
                    let px = all.get_pixel(x as u32, y as u32);
                    if px.a > 0.5 && ox >= 0 && oy >= 0 && (ox as u32) < cols * cw && (oy as u32) < rows * ch {
                        out.set_pixel(ox as u32, oy as u32, px);
                    }
                }
            }
        }
        Some((out, (cw, ch)))
    }

    /// What to know before using model `id`: its size, its colours and
    /// colour features, its bones and animations, and for a piece the bones the figures it fits
    /// lack. Lines starting with `!` are problems. None = the model isn't loaded.
    pub fn check(&self, db: &Database, id: &str) -> Option<Vec<String>> {
        let l = self.get(id)?;
        let m = &l.model;
        let mut out = Vec::new();
        let (v, t) = (m.vertices.len(), m.indices.len() / 3);
        // (The scene's pass draws a mesh whole, however large.)
        out.push(format!("{v} vertices, {t} triangles"));
        let colors: std::collections::HashSet<[u8; 3]> = l.image().map_or_else(Default::default, |t| t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect());
        out.push(match colors.len() {
            0 => "! no texture and no coloured materials".to_string(),
            n if n > 64 && l.def.features.iter().any(|f| f.mask.is_empty() && !f.shades.is_empty()) => format!("! {n} colours in its texture: colour features match exact colours, reduce it to a small palette (32 or fewer)"),
            n => format!("{n} colours"),
        });
        out.extend(l.mask_notes.iter().cloned());
        for m in &l.masks {
            let share = m.mask.iter().map(|&v| v as f64).sum::<f64>() / (255.0 * m.mask.len().max(1) as f64);
            out.push(format!("colour feature {}: its mask covers {:.0} % of the texture, average #{:02x}{:02x}{:02x}", m.name, share * 100.0, m.mean[0] as u8, m.mean[1] as u8, m.mean[2] as u8));
        }
        for b in &l.def.bone_scales {
            if !l.shape.iter().any(|(n, _)| m.nodes.get(*n).is_some_and(|x| x.name.eq_ignore_ascii_case(&b.bone))) {
                out.push(format!("! bone scale {}: the model has no such bone", b.bone));
            }
        }
        for f in l.def.features.iter().filter(|f| f.mask.is_empty()) {
            for s in f.shades.iter().filter(|s| !colors.contains(*s)) {
                out.push(format!("! colour feature {}: its shade #{:02x}{:02x}{:02x} is no colour of the model", f.name, s[0], s[1], s[2]));
            }
        }
        // The size of one pixel of the drawn figure in the model's units, and the model's finest
        // detail against it (the shortest edge of a triangle).
        let figure = match &l.def.part {
            Some(p) => p.fits.iter().find_map(|b| self.get(b)),
            None => Some(l),
        };
        let edge = m.indices.as_chunks::<3>().0.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (m.vertices[a as usize].pos - m.vertices[b as usize].pos).length()).filter(|d| *d > 1e-6).fold(f32::MAX, f32::min);
        if let Some(f) = figure.filter(|_| edge < f32::MAX) {
            let px = edge * f.ppu;
            out.push(format!("its finest detail is {px:.2} pixels of the drawn figure{}", if px < 0.75 { " (finer than a pixel: it won't show)" } else { "" }));
        }
        match &l.def.part {
            Some(p) => {
                out.push(format!("a piece: slot \"{}\"{}, {}", p.slot, if p.style.is_empty() { String::new() } else { format!(", style \"{}\"", p.style) }, if p.fits.is_empty() { "fits every figure".to_string() } else { format!("fits {}", p.fits.join(", ")) }));
                if p.slot.is_empty() {
                    out.push("! it has no slot: it never shows".to_string());
                }
                for b in &p.fits {
                    match self.get(b) {
                        None => out.push(format!("! it fits {b}, which isn't a loaded model")),
                        Some(body) => {
                            let bind = m.bind_to(&body.model);
                            let used: std::collections::HashSet<usize> = m.vertices.iter().flat_map(|v| (0..4).filter(|k| v.weights[*k] > 0.0).map(|k| v.joints[k] as usize)).collect();
                            let missing: Vec<&str> = bind.iter().enumerate().filter(|(k, b)| b.is_none() && used.contains(k)).filter_map(|(k, _)| m.joints.get(k).and_then(|j| m.nodes.get(*j)).map(|n| n.name.as_str())).collect();
                            if !missing.is_empty() {
                                out.push(format!("! on {b} the bones {} are missing: what hangs on them stays in place", missing.join(", ")));
                            }
                        }
                    }
                }
            }
            None => {
                out.push(format!("a figure {} px tall ({:.3} of its own units), {} bones, hands: {}", l.def.height, l.height, m.joints.len(), match (l.hands[0].is_some(), l.hands[1].is_some()) {
                    (true, true) => "both",
                    (true, false) => "right only",
                    (false, true) => "left only",
                    _ => "none (it can't hold items)",
                }));
                // (Work animations, sitting and weapon stances are extras; these four every figure plays.)
                for anim in ["walk", "idle", "attack", "hurt"] {
                    match l.def.clip_of(anim) {
                        None => out.push(format!("! no clip for the animation {anim}")),
                        Some(c) if m.clip(&c.clip).is_none() => out.push(format!("! the animation {anim} plays the clip {}, which its files don't have", c.clip)),
                        _ => {}
                    }
                }
                for p in &l.def.parts {
                    match db.model(p).and_then(|d| d.part.as_ref()) {
                        None => out.push(format!("! it wears {p}, which is no piece")),
                        Some(part) if !(part.fits.is_empty() || part.fits.iter().any(|f| f == id)) => out.push(format!("! it wears {p}, which doesn't list it under the figures it fits")),
                        _ => {}
                    }
                }
            }
        }
        Some(out)
    }

    /// [`Self::pose`] at density `px` (a portrait: always [`PX`]), within the frame's budget or
    /// (`budget` false) drawing its picture now; `live`: as meshes to draw live ([`Cell::live`]),
    /// no picture at all.
    fn pose_with(&self, db: &Database, req: &PoseReq, budget: bool, px: f32, live: bool) -> Option<Cell> {
        let px = if req.bust { PX } else { px };
        // (An item lying on the ground: its still model, made when first asked for.)
        self.ensure_lying(db, &req.look.model);
        let lying = self.lying.borrow();
        let l = self.get(&req.look.model).or_else(|| lying.get(&req.look.model))?;
        // Busts use the rest pose: the head straight, facing the front.
        let (clip_name, frame, time) = if req.bust { (None, 0, 0.0) } else { clip_frame(l, req) };
        let anim = if req.bust { "@bust" } else { req.anim };
        let part_ids = parts_of(db, &req.look.model, req.look, req.gear);
        let parts: Vec<&Loaded> = part_ids.iter().filter_map(|id| self.get(id)).collect();
        let carried = crate::hands::carried_model(db, &req.gear.carrying).and_then(|id| self.get(&id));
        let key = PoseKey { model: req.look.model.clone(), colors: hash(&req.look.colors), gear: hash(req.gear), parts: hash(&part_ids), anim: anim.to_string(), frame, facing: req.facing as u8, turn: if req.bust { 0 } else { req.turn }, px: (px * 16.0).round() as u16, detail: if close_now() { 1 } else { hash(&applied()) } };
        if close_now() {
            // (A close view shows these models now: their textures read again for it stay.)
            let now = self.cache.borrow().frame;
            CLOSE_REREAD.with(|m| m.borrow_mut().iter_mut().filter(|(id, _, _)| *id == req.look.model || part_ids.contains(id)).for_each(|(_, _, seen)| *seen = now));
        }
        if live {
            let mut c = self.cache.borrow_mut();
            let now = c.frame;
            if let Some((cell, stamp)) = c.live.get_mut(&key) {
                *stamp = now;
                return Some(cell.clone());
            }
            // (A covered frame past its time: as over budget, and a figure never seen before waits.)
            let covered = budget && self.covered.get() && c.live_ms >= COVERED_MS;
            if covered || budget && c.live_now >= LIVE_PER_FRAME {
                // Over budget: the nearest moment of the same animation, else the same look facing
                // the same way in another one; a figure never seen before is made all the same (it
                // would be missing for a frame).
                let look = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.facing == key.facing && k.turn == key.turn && k.px == key.px;
                let near = |k: &PoseKey| if k.anim == key.anim { k.frame.abs_diff(key.frame) } else { u32::MAX };
                if let Some(cell) = c.live.iter().filter(|(k, _)| look(k)).min_by_key(|(k, _)| near(k)).map(|(_, (cell, _))| cell.clone()) {
                    return Some(cell);
                }
                if covered {
                    return None;
                }
            }
            c.live_now += 1;
            drop(c);
            let _t = crate::perf::span("pose_live");
            let t0 = crate::sys::now_secs();
            let p = posed(l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time);
            let s = shot(l, req, px, &p);
            let mut cell = cell_of(l, &p, &s);
            let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
            let near = !req.bust && l.lowest < l.height * 0.1;
            cell.live = Some(std::rc::Rc::new(Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop: s.crop }));
            let mut c = self.cache.borrow_mut();
            c.live_made += 1;
            c.live_ms += (crate::sys::now_secs() - t0) * 1000.0;
            if c.live.len() >= LIVE_KEEP {
                c.live.retain(|_, (_, stamp)| *stamp + LIVE_FRAMES >= now);
                if c.live.len() >= LIVE_KEEP {
                    c.live.clear();
                }
            }
            c.live.insert(key, (cell.clone(), now));
            return Some(cell);
        }
        let mut c = self.cache.borrow_mut();
        let now = c.frame;
        if let Some((cell, stamp)) = c.poses.get_mut(&key) {
            *stamp = now;
            return Some(cell.clone());
        }
        if budget && c.renders >= RENDERS_PER_FRAME {
            // Over budget: the same pose at another density, else any frame of the same model,
            // colours and facing, to show meanwhile.
            let same = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.anim == key.anim && k.frame == key.frame && k.facing == key.facing && k.turn == key.turn;
            let near = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.facing == key.facing;
            let other = c.poses.keys().find(|k| same(k)).or_else(|| c.poses.keys().find(|k| near(k))).cloned()?;
            let (cell, stamp) = c.poses.get_mut(&other)?;
            *stamp = now;
            return Some(cell.clone());
        }
        c.renders += 1;
        c.renders_total += 1;
        let _t = crate::perf::span("pose_picture");
        drop(c);
        let cell = self.picture_of(l, &parts, carried, db, req, clip_name.as_deref(), time, px);
        self.cache.borrow_mut().keep(key, cell.clone());
        Some(cell)
    }

    /// A pose's picture of its own as the scene draws a live pose (the editor's thumbnails and
    /// workshops, [`Self::sheet`], [`Self::bust_image`]), laid out as [`shot`] lays it out.
    #[allow(clippy::too_many_arguments)]
    fn picture_of(&self, l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32, px: f32) -> Cell {
        let p = posed(l, parts, carried, &|f: &str| self.item(f), db, req, clip, time);
        let s = shot(l, req, px, &p);
        let crop = s.crop;
        let whole = Rect::new(0.0, 0.0, crop.w, crop.h);
        let mut cell = cell_of(l, &p, &s);
        let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
        let near = !req.bust && l.lowest < l.height * 0.1;
        let live = Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop };
        let (w, h) = (crop.w as u32, crop.h as u32);
        let picture = super::scene3d::live_picture(self, &live, whole, w, h);
        // (Copied into a target of its own: the scene's picture is drawn into again.)
        let rt = render_target_ex(w.max(1), h.max(1), RenderTargetParams { sample_count: 1 });
        let m = premul_material(&mut self.cache.borrow_mut());
        push_camera_state();
        set_camera(&page_camera(&rt));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        if let Some(picture) = picture {
            gl_use_material(&m);
            draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(crop.w, crop.h)), ..Default::default() });
            gl_use_default_material();
        }
        pop_camera_state();
        cell.picture = Some(rt.texture.clone());
        cell
    }

    /// While the scene is collected ([`super::scene3d::capturing`]), a pose's picture is an upright
    /// card there instead of a picture drawn now (`src` of it into `dest`, in the coordinates drawn
    /// in now). Not while another material is in use (the hit flash).
    fn as_card(&self, cell: &Cell, dest: Rect, src: Rect, flip: bool, tint: Color) -> bool {
        if !super::scene3d::capturing() || gl_current_material().is_some() {
            return false;
        }
        let Some(texture) = &cell.picture else { return false };
        super::scene3d::card(texture, src, dest, flip, premul(tint), false);
        true
    }

    /// The material poses are drawn with (premultiplied alpha): the 3D scene keeps what is drawn
    /// with it (a figure lying in a bed: `render::scene3d::begin`).
    pub fn premultiplied_material(&self) -> Material {
        premul_material(&mut self.cache.borrow_mut())
    }

    /// Draws a pose's picture through `f` (its texture), with premultiplied alpha (it holds
    /// premultiplied colours: `tint` is made so), unless another material is in use (the hit
    /// flash's white silhouette, which reads only the alpha: `tint` goes as it is).
    fn drawing(&self, cell: &Cell, tint: Color, f: impl FnOnce(&Texture2D, Color)) {
        let Some(texture) = &cell.picture else { return };
        if gl_current_material().is_some() {
            return f(texture, tint);
        }
        let m = premul_material(&mut self.cache.borrow_mut());
        gl_use_material(&m);
        f(texture, premul(tint));
        gl_use_default_material();
    }

    /// Model `id` at rest as the scene draws it live instead
    /// of its picture (its `idle` clip's first frame, as [`Assets::draw_prop`](super::Assets::draw_prop)
    /// poses it).
    pub fn still_mesh(&self, id: &str) -> Option<StillMesh> {
        let l = self.get(id)?;
        let g = still_geometry(l);
        Some(StillMesh { vertices: g.vertices, indices: g.indices, texture: self.still_texture(id), scale: g.scale, yaw: g.yaw, grounded: g.grounded, parts: g.parts })
    }

    /// The texture of model `id`'s still mesh ([`Models::still_mesh`]): made on the card when
    /// first asked for.
    pub fn still_texture(&self, id: &str) -> Option<Texture2D> {
        let l = self.get(id)?;
        texture_for(l, &Appearance { model: id.to_string(), ..Default::default() }, None, 1.0)
    }

    /// What makes model `id`'s still mesh on any thread ([`StillJob::make`], [`StillJob::make_all`]:
    /// with its texture's levels when the texture isn't on the card yet; the model loaded now when
    /// it hasn't arrived yet). None when it has no mesh.
    pub fn still_job(&self, id: &str) -> Option<StillJob> {
        let l = self.get(id)?;
        let look = Appearance { model: id.to_string(), ..Default::default() };
        let skip = l.detail_skip(1.0);
        let picture = (!l.textures.borrow().contains_key(&texture_key(&l.def, &look, None, skip)) && l.levels.borrow().is_none() && feature_colors(&l.def, &look, None).is_empty()).then(|| l.image()).flatten();
        Some(StillJob { core: l.core.clone(), picture, skip })
    }

    /// Model `id`'s still texture from what [`StillJob::make_all`] made on another thread (only
    /// the upload is left), else as [`Models::still_texture`] makes it.
    pub fn adopt_still_texture(&self, id: &str, made: Option<StillTexture>) -> Option<Texture2D> {
        let l = self.get(id)?;
        let skip = made.as_ref().map_or_else(|| l.detail_skip(1.0), |m| m.skip);
        let key = texture_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None, skip);
        if let Some(t) = l.textures.borrow().get(&key) {
            return Some(t.clone());
        }
        match made {
            Some(StillTexture { image, levels, .. }) => {
                let t = levels.upload(&image, l.emissive.as_ref(), l.model.wrap);
                l.keep_texture(key, t.clone(), Recipe { base: base_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None), skip, drawn: 1.0, ..Default::default() });
                Some(t)
            }
            None => self.still_texture(id),
        }
    }

    /// A live pose ([`Cell::live`]) drawn: into the scene while it is collected (`feet` in the
    /// coordinates drawn in now, `size` times its size, `lay` how it stands or lies; with another
    /// material in use, as the hit flash in `tint`), else as a picture over `dest` (`part` of the
    /// cell, in its pixels; no flash there).
    #[allow(clippy::too_many_arguments)]
    fn draw_live(&self, live: &std::rc::Rc<Live>, feet: Vec2, size: f32, flip: bool, tint: Color, lay: super::scene3d::Lay, dest: Rect, part: Rect) {
        if super::scene3d::capturing() {
            super::scene3d::figure(live, feet, size, flip, tint, gl_current_material().is_some(), lay);
        } else if gl_current_material().is_none() {
            super::scene3d::figure_picture(self, live, dest, part, tint);
        }
    }

    /// Draws a rendered pose with its feet at `feet` (world pixels), `size` times its size.
    pub fn draw(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color) {
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = feet - cell.feet / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(live, feet, size, false, tint, super::scene3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.as_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, false, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), ..Default::default() }));
    }

    /// [`Models::draw`], mirrored left to right when `flip` (decorations placed mirrored).
    pub fn draw_flipped(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color, flip: bool) {
        if !flip {
            return self.draw(cell, feet, size, tint);
        }
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = vec2(feet.x - (cell.rect.w - cell.feet.x) / cell.px * size, feet.y - cell.feet.y / cell.px * size);
        if let Some(live) = &cell.live {
            return self.draw_live(live, feet, size, true, tint, super::scene3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.as_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, true, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), flip_x: true, ..Default::default() }));
    }

    /// Where [`Models::draw_flipped`] puts what the pose covers ([`Cell::drawn`]: not the cell's
    /// empty margin), in the coordinates it draws in.
    pub fn drawn_rect(&self, cell: &Cell, feet: Vec2, size: f32, flip: bool) -> Rect {
        let k = size / cell.px;
        let d = cell.drawn;
        let (left, x) = if flip { (feet.x - (cell.rect.w - cell.feet.x) * k, cell.rect.w - d.x - d.w) } else { (feet.x - cell.feet.x * k, d.x) };
        Rect::new(left + x * k, feet.y - cell.feet.y * k + d.y * k, d.w * k, d.h * k)
    }

    /// Draws a rendered pose into `dest` (screen pixels; UI portraits, windows).
    pub fn draw_in(&self, cell: &Cell, dest: Rect, tint: Color) {
        let (kx, ky) = (dest.w / cell.base.w, dest.h / cell.base.h);
        let at = vec2(dest.x - cell.base.x * kx, dest.y - cell.base.y * ky);
        if let Some(live) = &cell.live {
            if gl_current_material().is_none() {
                super::scene3d::figure_picture(self, live, Rect::new(at.x, at.y, cell.rect.w * kx, cell.rect.h * ky), cell.rect, tint);
            }
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, at.x, at.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(vec2(cell.rect.w * kx, cell.rect.h * ky)), ..Default::default() }));
    }

    /// Draws part `part` (fractions of the frame: x, y, w, h) of a rendered pose into `dest`.
    pub fn draw_part(&self, cell: &Cell, part: Rect, dest: Rect, tint: Color) {
        let r = Rect::new(cell.rect.x + cell.base.x, cell.rect.y + cell.base.y, cell.base.w, cell.base.h);
        let src = Rect::new(r.x + part.x * r.w, r.y + part.y * r.h, part.w * r.w, part.h * r.h);
        // (Only what lies in the cell: around it the frame is clear.)
        let Some(inside) = src.intersect(cell.rect) else { return };
        let (kx, ky) = (dest.w / src.w.max(1e-6), dest.h / src.h.max(1e-6));
        let to = Rect::new(dest.x + (inside.x - src.x) * kx, dest.y + (inside.y - src.y) * ky, inside.w * kx, inside.h * ky);
        if let Some(live) = &cell.live {
            // (In the scene: the whole figure where the part puts it, cut off below the part.)
            let feet = vec2(dest.x + (cell.feet.x - src.x) * kx, dest.y + (cell.feet.y - src.y) * ky);
            return self.draw_live(live, feet, kx * cell.px, false, tint, super::scene3d::Lay::Cut(to.bottom()), to, inside);
        }
        if self.as_card(cell, to, inside, false, tint) {
            return;
        }
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, to.x, to.y, tint, DrawTextureParams { source: Some(inside), dest_size: Some(to.size()), ..Default::default() }));
    }

    /// Draws a rendered pose turned by `angle` (radians) about `center` (world pixels), as big
    /// as it is drawn standing (a character lying in a bed).
    pub fn draw_rotated(&self, cell: &Cell, center: Vec2, angle: f32, size: f32, tint: Color) {
        // The standard frame's middle at `center`, turned about it.
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let mid = vec2(cell.base.x + cell.base.w / 2.0, cell.base.y + cell.base.h / 2.0) / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(live, center, size, false, tint, super::scene3d::Lay::Lie { center, angle }, Rect::new(center.x - mid.x, center.y - mid.y, dest.x, dest.y), cell.rect);
        }
        let params = DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), rotation: angle, pivot: Some(center), ..Default::default() };
        self.drawing(cell, tint, |t, tint| draw_texture_ex(t, center.x - mid.x, center.y - mid.y, tint, params));
    }

    /// What model `id` is made of.
    pub fn info(&self, id: &str) -> Option<ModelInfo> {
        let l = self.get(id)?;
        let m = &l.model;
        Some(ModelInfo {
            vertices: m.vertices.len(),
            triangles: m.indices.len() / 3,
            bones: m.joints.iter().map(|&j| m.nodes[j].name.clone()).collect(),
            clips: m.clips.iter().map(|c| (c.name.clone(), c.duration)).collect(),
            hands: l.hands.iter().all(Option::is_some),
            texture: l.image().map(|t| (t.width, t.height)),
            emissive: l.emissive.as_ref().map(|t| (t.width, t.height)),
            rigged: l.fitted.is_none() && m.joints.len() >= 2,
        })
    }

    /// Where each colour of model `id`'s texture is on the model at rest: colour -> (average
    /// height, 0 = the feet .. 1 = the top; the number of triangles showing it). Telling the
    /// shades of hair from the same browns of boots, for colour features.
    pub fn texture_heights(&self, id: &str) -> HashMap<[u8; 3], (f32, u32)> {
        let mut out: HashMap<[u8; 3], (f32, u32)> = HashMap::new();
        let Some(l) = self.get(id) else { return out };
        let (Some(t), m) = (l.image(), &l.model) else { return out };
        let mut pts = Vec::new();
        m.skin(&m.pose(None, 0.0), &mut pts);
        let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (p, _)| (lo.min(p.y), hi.max(p.y)));
        let h = (hi - lo).max(1e-5);
        let (w, th) = (t.width as f32, t.height as f32);
        for tri in m.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = tri.map(|i| m.vertices.get(i as usize)) else { continue };
            let uv = (a.uv + b.uv + c.uv) / 3.0;
            let (x, y) = (((uv.x.rem_euclid(1.0)) * w) as u32, ((uv.y.rem_euclid(1.0)) * th) as u32);
            let k = ((y.min(t.height as u32 - 1) * t.width as u32 + x.min(t.width as u32 - 1)) * 4) as usize;
            let Some(px) = t.bytes.get(k..k + 4) else { continue };
            if px[3] == 0 {
                continue;
            }
            let at = tri.iter().filter_map(|&i| pts.get(i as usize)).map(|(p, _)| (p.y - lo) / h).sum::<f32>() / 3.0;
            let e = out.entry([px[0], px[1], px[2]]).or_default();
            e.0 += at;
            e.1 += 1;
        }
        for e in out.values_mut() {
            e.0 /= e.1.max(1) as f32;
        }
        out
    }

    /// Model `id` at rest with its joints (a fitted rig template's: the editor drags them).
    pub fn rig_view(&self, id: &str) -> Option<RigView> {
        let m = &self.get(id)?.model;
        let mut pts = Vec::new();
        m.skin(&m.pose(None, 0.0), &mut pts);
        let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        // Corners and the middles of the triangles (a silhouette also for models of few, big faces).
        let mut all: Vec<Vec3> = pts.iter().map(|(p, _)| *p).collect();
        all.extend(m.indices.as_chunks::<3>().0.iter().filter_map(|t| Some((pts.get(t[0] as usize)?.0 + pts.get(t[1] as usize)?.0 + pts.get(t[2] as usize)?.0) / 3.0)));
        let step = (all.len() / 3000).max(1);
        let points = all.into_iter().step_by(step).collect();
        let rest = m.joints_at_rest();
        let joints = rest.iter().map(|(_, name, p, parent)| (name.clone(), *p, parent.and_then(|pn| rest.iter().position(|r| r.0 == pn)))).collect();
        Some(RigView { points, joints, lo, hi })
    }

    /// Model `id`'s texture as loaded (downsized), for picking colour features.
    pub fn texture_image(&self, id: &str) -> Option<std::sync::Arc<Image>> {
        self.get(id)?.image()
    }

    /// Takes an edited definition (height, clips, colour features…) without reading the files
    /// again; its poses render anew. A model loading on demand that isn't loaded yet is read with
    /// it when it is asked for ([`Models::on_demand`]). False when it can't be taken so: the files
    /// changed, the model failed or is new, or models loaded at once haven't it (reload).
    pub fn set_def(&mut self, def: &ModelDef) -> bool {
        // (The definitions loading reads from follow every edit: one let go of or still being
        // read takes it too.)
        let known = match &self.defs {
            Some((defs, at)) => match at.get(&def.id) {
                Some(&k) => {
                    let mut d = lock(defs);
                    if d.get(k) != Some(def) {
                        std::sync::Arc::make_mut(&mut *d)[k] = def.clone();
                    }
                    true
                }
                None => false,
            },
            None => false,
        };
        let Some(slot) = self.loaded.get_mut(&def.id) else { return false };
        let Some(l) = slot.get_mut() else { return known };
        let Some(l) = l.as_mut() else { return false };
        match redefine(l, def) {
            Ok(None) => true,
            Ok(Some(pieces)) => {
                self.cache.borrow_mut().forget(|k| pieces || k.model == def.id);
                true
            }
            Err(()) => false,
        }
    }

    /// The picture of a pose ([`Models::picture`]: None for a live one), the pose's place in it
    /// (texture coordinates 0..1: all of it) and the standard frame's place in the pose (fractions
    /// of it): the editor shows it in egui without copying.
    pub fn cell_texture(&self, cell: &Cell) -> Option<(Texture2D, Rect, Rect)> {
        let r = cell.rect;
        let b = cell.base;
        Some((cell.picture.clone()?, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(b.x / r.w, b.y / r.h, b.w / r.w, b.h / r.h)))
    }

    /// Whether model `id` has a clip for animation `anim`.
    /// How long one loop of a model's animation lasts as it plays (seconds; its clip at the
    /// mapped fps). None without the model or a clip for it.
    pub fn cycle_seconds(&self, id: &str, anim: &str) -> Option<f32> {
        let l = self.get(id)?;
        let map = l.def.clip_of(anim)?;
        let clip = l.model.clip(&map.clip)?;
        let fps = map.fps.max(1.0);
        Some(((clip.duration * fps).round()).max(1.0) / fps)
    }

    /// The clip mapping of model `id`'s animation `anim`, if the model has that clip.
    pub fn clip_map(&self, id: &str, anim: &str) -> Option<&ClipMap> {
        self.get(id).and_then(|l| l.def.clip_of(anim).filter(|c| l.model.clip(&c.clip).is_some()))
    }

    /// The animation a character with `gear` plays for `base` ("attack", "idle", "walk", "block"):
    /// the weapon's (or bare hands' `attack_unarmed`), for idle and block the left-hand item's
    /// next, as far as model `id` has the clip; else the plain one (`block` without a clip:
    /// `idle`).
    pub fn anim_for(&self, db: &Database, id: &str, gear: &Gear, base: &str) -> String {
        // Out of combat: standing and walking relaxed, whatever is in hand.
        if !gear.ready && matches!(base, "idle" | "walk") {
            return base.into();
        }
        let has = |n: &str| self.clip_map(id, n).is_some();
        let mut wanted: Vec<String> = Vec::new();
        match base {
            "attack" => {
                let weapon = gear.weapon.as_ref().or(gear.swing.as_ref());
                // (A blade's blow with a bow in hand: a swing of the free hand, not the bow drawn point blank.)
                if gear.melee && weapon.and_then(|w| db.item(w)).is_some_and(|d| d.weapon.as_ref().is_some_and(|w| w.ranged.is_some())) {
                    wanted.push("attack_1h".into());
                    return wanted.into_iter().find(|n| has(n)).unwrap_or_else(|| base.into());
                }
                wanted.extend(item_anim(db, weapon, base));
                if weapon.is_none() {
                    wanted.push("attack_unarmed".into());
                }
            }
            "idle" | "block" => {
                // A shield blocks before the weapon parries; standing, the weapon shows first.
                let (first, second) = if base == "block" { (&gear.offhand, &gear.weapon) } else { (&gear.weapon, &gear.offhand) };
                wanted.extend(item_anim(db, first.as_ref(), base));
                wanted.extend(item_anim(db, second.as_ref(), base));
            }
            "walk" => wanted.extend(item_anim(db, gear.weapon.as_ref(), base)),
            _ => {}
        }
        wanted.into_iter().find(|n| has(n)).unwrap_or_else(|| if base == "block" { "idle".into() } else { base.into() })
    }

    /// What model `look.model` plays for `anim` holding `gear`: (animation name, time, once). Like
    /// [`anim_req`], with the animation chosen by the gear ([`Models::anim_for`]) and attacks and
    /// blocks placed by the clip's hit point.
    pub fn clip_req(&self, db: &Database, look: &Appearance, gear: &Gear, anim: super::character::Anim, now: f32) -> (String, f32, bool) {
        use super::character::Anim;
        let (base, time, once) = anim_req(anim, now);
        let id = look.model.as_str();
        let name = match base {
            "attack" | "idle" | "walk" | "block" => self.anim_for(db, id, gear, base),
            other => return (other.to_string(), time, once),
        };
        let hit = self.clip_map(id, &name).map_or(DEFAULT_HIT, |c| c.hit_point());
        let p = |k: u16| k.min(1000) as f32 / 1000.0;
        let time = match anim {
            Anim::Windup(k) | Anim::Block(k) => hit * p(k),
            Anim::Swing(k) => hit + (1.0 - hit) * p(k),
            Anim::Strike(k) => strike_time(hit, k),
            // Blocking without a block clip: standing (idle loops on the clock).
            _ if base == "block" => now,
            _ => time,
        };
        let once = once && !(base == "block" && name == "idle");
        (name, time, once)
    }

    /// Where the blow of the attack clip `look` plays holding `gear` lands: the share of the clip
    /// ([`ClipMap::hit`], else [`DEFAULT_HIT`]).
    pub fn hit_share(&self, db: &Database, look: &Appearance, gear: &Gear) -> f32 {
        let id = look.model.as_str();
        let name = self.anim_for(db, id, gear, "attack");
        self.clip_map(id, &name).map_or(DEFAULT_HIT, |c| c.hit_point())
    }

    pub fn has_anim(&self, id: &str, anim: &str) -> bool {
        self.get(id).is_some_and(|l| l.def.clip_of(anim).is_some_and(|c| l.model.clip(&c.clip).is_some()))
    }

    /// The model's colour features (for the creator and the editor).
    pub fn def(&self, id: &str) -> Option<&ModelDef> {
        self.get(id).map(|l| &l.def)
    }
}

/// Loaded model `l` takes edited definition `def` without its files read again ([`Models::set_def`]):
/// Ok(None) when nothing changed, Ok(Some(pieces)) when it did (`pieces`: other models' poses
/// show it, or its own pieces changed: every pose renders anew, else only its own), Err when the
/// files must be read again (another file, clip files, texture, masks or rig template).
fn redefine(l: &mut Loaded, def: &ModelDef) -> Result<Option<bool>, ()> {
    if l.def == effective(def, l.fitted.as_deref()) {
        return Ok(None);
    }
    let masks = |d: &ModelDef| d.features.iter().map(|f| (f.name.clone(), f.mask.clone())).filter(|(_, m)| !m.is_empty()).collect::<Vec<_>>();
    if l.def.file != def.file || l.def.clip_files != def.clip_files || l.def.shared_clips != def.shared_clips || l.def.texture != def.texture || masks(&l.def) != masks(def) {
        return Err(());
    }
    if l.def.rig != def.rig {
        // A new fit of the same template is computed from the kept parts; anything else reads
        // the files again.
        let (Some(f), Some(rig)) = (&l.fitted, &def.rig) else { return Err(()) };
        if l.def.rig.as_ref().map(|r| &r.template) != Some(&rig.template) {
            return Err(());
        }
        match f.base.fit_rig(&f.template, rig.turn, &def.nudges()) {
            Ok(m) => l.model = m,
            Err(_) => return Err(()),
        }
        l.long = long_body(&l.model);
    }
    l.height = standing(def, &l.model);
    (l.frame, l.ppu, l.target_y) = layout(def, l.height);
    l.shape = shape_of(def, &l.model);
    // A piece shows on other models' poses, and a body's own pieces are part of its poses.
    let pieces = def.part.is_some() || l.def.part != def.part || l.def.parts != def.parts;
    l.def = effective(def, l.fitted.as_deref());
    l.textures.borrow_mut().clear();
    Ok(Some(pieces))
}

fn hash<T: Hash>(v: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// What a shared model was made from: its definition, its rig template's, its files' stamps.
type CoreKey = (ModelDef, Option<ModelDef>, Vec<super::shared::Stamp>);

/// Models loaded in this process (the editor's and its play-test's), see [`super::shared`].
static SHARED: super::shared::Cache<CoreKey, Core> = super::shared::Cache::new();

/// Model `def` loaded, or taken from another owner in this process when it is loaded from the
/// same definition and files (`stamp`). `defs`: the project's models (rig templates). Pure work on
/// the files' bytes: any thread.
fn load_one(def: &ModelDef, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::shared::Stamp>) -> anyhow::Result<std::sync::Arc<Core>> {
    let template = def.rig.as_ref().and_then(|r| defs.iter().find(|d| d.id == r.template)).filter(|t| t.id != def.id);
    let files = |d: &'_ ModelDef| d.files().cloned().collect::<Vec<_>>();
    let stamps: Option<Vec<_>> = files(def).iter().chain(template.map(files).unwrap_or_default().iter()).map(|f| stamp(f)).collect();
    let Some(stamps) = stamps else { return read_one(def, defs, read).map(std::sync::Arc::new) };
    let key = (def.clone(), template.cloned(), stamps);
    if let Some(core) = SHARED.get(&def.id, &key) {
        return Ok(core);
    }
    let core = std::sync::Arc::new(read_one(def, defs, read)?);
    SHARED.put(&def.id, key, &core);
    Ok(core)
}

/// Model `def` read from its files.
fn read_one(def: &ModelDef, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) -> anyhow::Result<Core> {
    use anyhow::Context;
    // (A texture file of its own is not the model's but the core's: one copy for all that name it.)
    let load = |def: &ModelDef| -> anyhow::Result<Model> {
        let bytes = read(&def.file).with_context(|| format!("reading {}", def.file))?;
        let mut model = Model::load(&bytes)?;
        if !def.texture.is_empty() {
            model.texture = None;
        }
        for f in &def.clip_files {
            model.add_clips(&read(f).with_context(|| format!("reading {f}"))?)?;
        }
        for f in &def.shared_clips {
            model.add_clips_retargeted(&read(f).with_context(|| format!("reading {f}"))?)?;
        }
        Ok(model)
    };
    let mut model = load(def)?;
    let mut fitted = None;
    if let Some(rig) = &def.rig {
        let tdef = defs.iter().find(|d| d.id == rig.template).filter(|t| t.id != def.id).ok_or_else(|| anyhow::anyhow!("no rig template \"{}\"", rig.template))?;
        let template = load(tdef).with_context(|| format!("rig template {}", tdef.id))?;
        let fit = model.fit_rig(&template, rig.turn, &def.nudges())?;
        fitted = Some(Box::new(Fitted { base: std::mem::replace(&mut model, fit), template, clips: tdef.clips.clone() }));
    }
    let mut core = core_of(def, model, fitted);
    if !def.texture.is_empty() {
        let pic = read(&def.texture).with_context(|| format!("reading {}", def.texture))?;
        let t = shared_texture(&pic).with_context(|| def.texture.clone())?;
        // (Measured against the texture it shows: [`core_of`] had none.)
        core.texels = texel_density(&core.model, t.width as f32, t.height as f32) * core.height / def.height.max(4.0);
        core.picture_side = t.width.min(t.height) as u32;
        core.texture = Some(t);
    }
    (core.masks, core.mask_notes) = feature_masks(def, core.texture.as_deref(), read);
    Ok(core)
}

/// Texture files decoded in this process ([`ModelDef::texture`]), by what they hold (a hash of
/// their bytes and their length): weak, so a picture no model uses any more is gone. In the game
/// as in the editor (unlike [`super::shared`], which goes by files' stamps: a key made of the
/// bytes needs none).
static SHARED_TEXTURES: std::sync::Mutex<Option<TexturesHeld>> = std::sync::Mutex::new(None);

/// [`SHARED_TEXTURES`]: each file's picture by its bytes' hash and length.
/// A remake of the textures for a plan beside the frame: its plan, its thread and the flag that stops it.
type Remaking = (super::detail::Plan, std::thread::JoinHandle<Vec<TextureMade>>, std::sync::Arc<std::sync::atomic::AtomicBool>);

type TexturesHeld = HashMap<(u64, u64), std::sync::Weak<Image>>;

/// The picture in texture file `bytes`, decoded once for every model that names a file with these
/// bytes (the kit's pieces share a few pictures between hundreds of models: each holding its own
/// copy was most of what the models held). Found by the bytes themselves, so another project's
/// file, or the same file written again, is another picture. Any thread (two that meet at a new
/// picture both decode it; the later one's is kept).
fn shared_texture(bytes: &[u8]) -> anyhow::Result<std::sync::Arc<Image>> {
    let key = (hash(&bytes), bytes.len() as u64);
    let held = |key: &(u64, u64)| {
        let map = SHARED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        map.as_ref()?.get(key)?.upgrade()
    };
    if let Some(image) = held(&key) {
        return Ok(image);
    }
    let image = std::sync::Arc::new(crate::model::texture_file(bytes)?);
    let mut map = SHARED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = map.get_or_insert_with(HashMap::new);
    // (Pictures that are gone are let go now and then.)
    if map.len() >= 64 && map.len().is_power_of_two() {
        map.retain(|_, w| w.strong_count() > 0);
    }
    map.insert(key, std::sync::Arc::downgrade(&image));
    Ok(image)
}

/// What loading `n` makes, and how long it took (ms): any thread.
fn make(n: &Need, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::shared::Stamp>) -> Result<(Made, f64), String> {
    let t0 = crate::sys::now_secs();
    let made = match n {
        Need::Model(id) => match defs.iter().find(|d| &d.id == id) {
            Some(def) => load_one(def, defs, read, stamp).map(Made::Model).map_err(|e| format!("{e:#}")),
            None => Err("no such model".into()),
        },
        Need::Item(file) => load_item(file, read, stamp).map(Made::Item).map_err(|e| format!("{e:#}")),
    };
    made.map(|m| (m, (crate::sys::now_secs() - t0) * 1000.0))
}

/// Item models read in this process (the editor's and its play-test's), by file.
static SHARED_ITEMS: super::shared::Cache<super::shared::Stamp, ItemCore> = super::shared::Cache::new();

/// An item's 3D model read from `file` (or taken from another owner in this process: [`super::shared`]).
fn load_item(file: &str, read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::shared::Stamp>) -> anyhow::Result<std::sync::Arc<ItemCore>> {
    let st = stamp(file);
    if let Some(core) = st.and_then(|st| SHARED_ITEMS.get(file, &st)) {
        return Ok(core);
    }
    let model = Model::load(&read(file)?)?;
    let mut points = Vec::new();
    model.skin(&model.pose(None, 0.0), &mut points);
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
    let len = (hi - lo).max_element().max(1e-4);
    let uvs = model.vertices.iter().map(|v| v.uv).collect();
    let colors = model.vertices.iter().map(|v| v.color).collect();
    let cov = crate::model::spread(&points.iter().map(|p| p.0).collect::<Vec<_>>()).1;
    let core = std::sync::Arc::new(ItemCore { points, uvs, colors, indices: model.indices, image: model.texture, glow: model.emissive, wrap: model.wrap, len, cov });
    if let Some(st) = st {
        SHARED_ITEMS.put(file, st, &core);
    }
    Ok(core)
}

/// Every item's model file of `db`, once each, in the items' order.
fn item_files(db: &Database) -> Vec<Need> {
    let mut seen = std::collections::HashSet::new();
    db.items.iter().filter_map(|it| it.model.as_ref()).filter(|m| seen.insert(m.file.clone())).map(|m| Need::Item(m.file.clone())).collect()
}

/// `[perf] load model id=ID ms=N`: the ten slowest of `times`.
fn say_slowest(times: &mut [(f64, Need)]) {
    if !crate::perf::on() {
        return;
    }
    times.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (ms, n) in times.iter().filter(|(_, n)| matches!(n, Need::Model(_))).take(10) {
        if let Need::Model(id) = n {
            crate::perf::say(&format!("load model id={id} ms={ms:.1}"));
        }
    }
}

/// A loaded model of `def` from its mesh (`fitted`: the rig template it was fitted to).
fn loaded(def: &ModelDef, _db: &Database, model: Model, fitted: Option<Box<Fitted>>) -> Loaded {
    Loaded::of(std::sync::Arc::new(core_of(def, model, fitted)))
}

/// What a model of `def` is from its mesh (`fitted`: the rig template it was fitted to).
fn core_of(def: &ModelDef, mut model: Model, fitted: Option<Box<Fitted>>) -> Core {
    let mut align = HashMap::new();
    for c in &model.clips {
        if let Some(yaw) = model.facing_of(Some(c)) {
            align.insert(c.name.clone(), -yaw);
        }
    }
    let rest = model.pose(None, 0.0);
    let hand = |side: &str| -> Option<HandBone> {
        let node = model.node(&format!("{side}hand"))?;
        let parent = model.nodes[node].parent;
        let rot = Mat3::from_mat4(rest[node]);
        // The local axis that points most to the front (+Z) at rest: the thumb side. Not one
        // along the forearm (the fingers' way): a rest pose with the arms reaching forward
        // would hold things along the fingers.
        let wrist = rest[node].w_axis.truncate();
        let fore = parent.map_or(Vec3::ZERO, |p| (wrist - rest[p].w_axis.truncate()).normalize_or_zero());
        let axes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
        let across = axes.into_iter().filter(|a| (rot * *a).normalize_or_zero().dot(fore).abs() < 0.7);
        let thumb = across.clone().max_by(|a, b| (rot * *a).normalize_or_zero().z.total_cmp(&(rot * *b).normalize_or_zero().z))?;
        // The palm: square to the thumb and the forearm, toward the body's middle.
        let inward = if wrist.x < 0.0 { Vec3::X } else { -Vec3::X };
        let palm = across.filter(|a| a.dot(thumb).abs() < 0.5).max_by(|a, b| (rot * *a).normalize_or_zero().dot(inward).total_cmp(&(rot * *b).normalize_or_zero().dot(inward))).unwrap_or(Vec3::ZERO);
        Some(HandBone { node, parent, thumb, palm })
    };
    let hands = [hand("right"), hand("left")];
    let back = back_bone(&model, &rest);
    let hip = [hip_bone(&model, &rest, false), hip_bone(&model, &rest, true)];
    let height = standing(def, &model);
    let (frame, ppu, target_y) = layout(def, height);
    let long = long_body(&model);
    // (Texels per model unit, then per world pixel: drawn `def.height` world pixels tall.)
    let (texels, picture_side) = model.texture.as_ref().map_or((0.0, 0), |t| (texel_density(&model, t.width as f32, t.height as f32) * height / def.height.max(4.0), t.width.min(t.height) as u32));
    // (The picture is the core's: the mesh keeps none, or every model's texture was held twice.)
    let texture = model.texture.take().map(std::sync::Arc::new);
    let emissive = model.emissive.take();
    let still = (model.clips.is_empty() && model.joints.len() <= 1).then(|| model.bounds());
    let ground = still.filter(|(lo, _)| lo.y < height * 0.1).map(|(lo, hi)| Rect::new(lo.x, lo.z, hi.x - lo.x, hi.z - lo.z));
    let lowest = still.map_or(0.0, |(lo, _)| lo.y);
    let reach = { let (lo, hi) = still.unwrap_or_else(|| model.bounds()); lo.abs().max(hi.abs()).length() };
    let shape = shape_of(def, &model);
    let rig = super::sway::rig_of(&model);
    Core { def: effective(def, fitted.as_deref()), model, texture, emissive, align, hands, back, hip, frame, height, ppu, target_y, fitted, long, ground, reach, lowest, masks: Vec::new(), mask_notes: Vec::new(), shape, rig, texels, picture_side }
}

/// How many texels of a `w` x `h` texture a unit of `model`'s surface shows where it shows the
/// fewest, the lower tenth of its surface by area (a few stretched triangles don't decide; the
/// mean would hide the parts a texture covers thinly): per triangle the square root of its area
/// in texels over its area in model units. Triangles whose texture coordinates meet at a point
/// (a colour picked from a palette strip) show no detail and are left out; 0 when no triangle is
/// left.
fn texel_density(model: &Model, w: f32, h: f32) -> f32 {
    let mut tris: Vec<(f32, f32)> = model
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| model.vertices.get(i as usize));
            let (a, b, c) = (a?, b?, c?);
            let area = (b.pos - a.pos).cross(c.pos - a.pos).length() * 0.5;
            let (u, v) = ((b.uv - a.uv) * vec2(w, h), (c.uv - a.uv) * vec2(w, h));
            let texels = (u.x * v.y - u.y * v.x).abs() * 0.5;
            (area > 1e-12 && texels >= 0.5).then(|| ((texels / area).sqrt(), area))
        })
        .collect();
    let total: f32 = tris.iter().map(|t| t.1).sum();
    if tris.is_empty() || total <= 0.0 {
        return 0.0;
    }
    tris.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut seen = 0.0;
    for (density, area) in &tris {
        seen += area;
        if seen >= total * 0.1 {
            return *density;
        }
    }
    tris[tris.len() - 1].0
}

/// A model's texture's mipmap levels after the first ([`model_texture`]'s CPU work, the colour's
/// and the emissive's), made on any thread: the first level is the texture itself, its colour
/// bled into its clear texels already ([`Image::bleed`]).
struct Levels {
    /// The first level sent to the card in place of the picture itself when the texture detail
    /// leaves top levels out ([`super::detail`]): the colour's and the glow's.
    first: Option<(Image, Option<Image>)>,
    colour: Vec<Image>,
    glow: Vec<Image>,
}

impl Levels {
    /// The levels of `image` (bled) and `glow` after their first, without the `skip` top levels
    /// (at most all but the last): the texture's first level is then the picture halved `skip`
    /// times, its levels those of the whole texture below it.
    fn of(image: &Image, glow: Option<&Image>, skip: u32) -> Levels {
        let rest = |i: &Image| {
            let n = i.mip_chain_len(MIP_LEVELS) as usize;
            std::iter::successors(Some(i.half()), |l| Some(l.half())).take(n - 1).collect::<Vec<_>>()
        };
        let (mut colour, mut glow_levels) = (rest(image), glow.map_or_else(Vec::new, rest));
        let k = (skip as usize).min(colour.len());
        let first = (k > 0).then(|| {
            let c = colour.drain(..k).next_back().expect("k levels");
            let g = glow.map(|g| glow_levels.drain(..k.min(glow_levels.len())).next_back().unwrap_or_else(|| g.clone()));
            (c, g)
        });
        Levels { first, colour, glow: glow_levels }
    }

    /// What they hold in memory.
    fn bytes(&self) -> usize {
        self.colour.iter().chain(&self.glow).chain(self.first.iter().flat_map(|(c, g)| std::iter::once(c).chain(g))).map(|i| i.bytes.len()).sum()
    }

    /// The texture on the card (the main thread): `image` (bled) and `glow` with these levels,
    /// wrapping as `wrap` says ([`Model::wrap`]); their first levels in place of the pictures
    /// when top levels are left out.
    fn upload(&self, image: &Image, glow: Option<&Image>, wrap: (Wrap, Wrap)) -> Texture2D {
        let (image, glow) = match &self.first {
            Some((c, g)) => (c, g.as_ref()),
            None => (image, glow),
        };
        let t = Texture2D::from_mips(image, &self.colour);
        t.set_wrap(wrap.0, wrap.1);
        if let Some(g) = glow {
            t.set_emissive(Texture2D::from_mips(g, &self.glow));
        }
        t
    }
}

/// How many mipmap levels a model's texture has ([`model_texture`]).
const MIP_LEVELS: u32 = 6;

impl Loaded {
    fn of(core: std::sync::Arc<Core>) -> Loaded {
        Loaded { core, textures: RefCell::new(HashMap::new()), binds: RefCell::new(HashMap::new()), levels: RefCell::new(None), picture: RefCell::new(None), lets_go: false, drawn_most: 1.0, recipes: RefCell::new(HashMap::new()) }
    }

    /// [`Loaded::of`], its picture let go of once its texture is on the card when `lets_go` (the
    /// game, [`Models::lets_go_of_pictures`]) and it has no colour features: the picture is taken
    /// out of the core then, which only this owner holds (a core shared with an editor, or still
    /// held by a loading thread, keeps its picture).
    fn with_picture(mut core: std::sync::Arc<Core>, lets_go: bool) -> Loaded {
        let taken = (lets_go && core.def.features.is_empty()).then(|| std::sync::Arc::get_mut(&mut core).and_then(|c| c.texture.take())).flatten();
        let lets_go = taken.is_some();
        Loaded { picture: RefCell::new(taken), lets_go, ..Loaded::of(core) }
    }

    /// Its picture (None without one, or once it was let go of: [`Loaded::lets_go`]).
    fn image(&self) -> Option<std::sync::Arc<Image>> {
        self.picture.borrow().clone().or_else(|| self.core.texture.clone())
    }

    /// The top levels its texture leaves out at the texture detail now ([`super::detail::plan`],
    /// [`super::detail::Plan::standing`] by its measured [`Core::texels`] at the largest it is
    /// drawn: `drawn` times its size, a piece its body's, or [`Loaded::drawn_most`]); none in a
    /// close view ([`Models::set_close`]), without a measure, or with a picture under 256 px; the
    /// first level kept at least 128 px. (A model with colour features is reduced after its
    /// colours are changed: they match exact shades.)
    fn detail_skip(&self, drawn: f32) -> u32 {
        if close_now() {
            return 0;
        }
        self.skip_at(applied(), drawn)
    }

    /// [`Loaded::detail_skip`] at texture detail `plan`, outside a close view. (A building's texture
    /// keeps its detail: its pictures are cut at a density of their own, `building.rs`.)
    fn skip_at(&self, plan: super::detail::Plan, drawn: f32) -> u32 {
        if self.texels <= 0.0 || self.picture_side < 256 || crate::building::prop_of(&self.def.id).is_some() {
            return 0;
        }
        let k = plan.standing(self.texels / drawn.max(self.drawn_most).max(1.0));
        (0..=k).rev().find(|&j| (self.picture_side >> j) >= 128).unwrap_or(0)
    }

    /// Keeps texture `t` made of its picture for `key` ([`texture_key`]); a model that lets go of
    /// its picture lets go of it now (its one texture is made: [`Loaded::lets_go`]).
    fn keep_texture(&self, key: u64, t: Texture2D, recipe: Recipe) {
        if !recipe.close && recipe.skip != self.skip_at(applied(), recipe.drawn) {
            STALE.with(|s| s.set(true));
        }
        self.textures.borrow_mut().insert(key, t);
        self.recipes.borrow_mut().insert(key, recipe);
        if self.lets_go {
            self.picture.borrow_mut().take();
        }
    }
}

/// The standing figure's height in model units: [`ModelDef::stand`] when the file is only a
/// piece of it, else the mesh's own.
fn standing(def: &ModelDef, model: &Model) -> f32 {
    if def.stand > 0.0 {
        return def.stand;
    }
    let (lo, hi) = model.bounds();
    (hi.y - lo.y).max(1e-3)
}

/// Whether a model at rest is much longer from front to back than it is wide: an animal on four
/// legs, a fish. (People, with their arms, are wider than deep; a spider is as wide as long.)
fn long_body(model: &Model) -> bool {
    let (lo, hi) = model.bounds();
    let size = hi - lo;
    size.z > size.x * 1.5 && size.z > size.y * 0.6
}

/// A model's frame (image pixels), pixels per model unit and camera target height: the standing
/// figure 2 x `def.height` image pixels tall in a frame with room for raised arms and swings.
fn layout(def: &ModelDef, height: f32) -> ((u32, u32), f32, f32) {
    let fig = def.height.max(4.0) * PX;
    let ppu = fig / height;
    let frame = (((fig * 1.1) as u32 + 1) & !1, ((fig * 1.3) as u32 + 1) & !1);
    let target_y = (frame.1 as f32 / 2.0 - FEET_MARGIN) / (ppu * ELEVATION.to_radians().cos());
    (frame, ppu, target_y)
}

/// A contact sheet's cell (`size`, even pixels) grown to hold what `cell` draws with its feet where
/// [`Models::sheet`] puts them: the middle, three quarters down. The frame of [`layout`] is a
/// figure's, 1.1 times its height wide: a prop much wider or deeper than it is tall (a campfire, a
/// heap of treasure, an oven) reaches past twice that.
fn sheet_cell(size: (u32, u32), cell: &Cell) -> (u32, u32) {
    let (d, f) = (cell.drawn, cell.feet);
    let half = (f.x - d.x).max(d.x + d.w - f.x).max(0.0);
    let (up, down) = ((f.y - d.y).max(0.0), (d.y + d.h - f.y).max(0.0));
    let even = |v: f32| (v.ceil() as u32 + 3) & !1;
    (size.0.max(even(2.0 * half)), size.1.max(even((up * 4.0 / 3.0).max(down * 4.0))))
}

/// What a loaded model is made of (the editor's Models tab).
#[derive(Clone, Debug, Default)]
pub struct ModelInfo {
    pub vertices: usize,
    pub triangles: usize,
    pub bones: Vec<String>,
    /// Name and seconds of every clip (its own file's and the clip files').
    pub clips: Vec<(String, f32)>,
    /// Hand bones found (gear can be held).
    pub hands: bool,
    pub texture: Option<(u16, u16)>,
    /// Its emissive texture's size ([`Model::emissive`]): what glows.
    pub emissive: Option<(u16, u16)>,
    /// Its own skeleton: false for an unrigged model (with or without a rig template fitted).
    pub rigged: bool,
}

/// A model at rest for editing a fitted rig template: a sample of its mesh's points and the
/// joints (name, position, parent joint index), in model space; its height.
pub struct RigView {
    pub points: Vec<Vec3>,
    pub joints: Vec<(String, Vec3, Option<usize>)>,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// The clip of a request, its frame number and the time in it.
fn clip_frame(l: &Core, req: &PoseReq) -> (Option<String>, u32, f32) {
    let map = l.def.clip_of(req.anim).or_else(|| l.def.clip_of("idle"));
    let clip = map.and_then(|m| l.model.clip(&m.clip)).or_else(|| l.model.clips.first());
    let Some(clip) = clip else { return (None, 0, 0.0) };
    let fps = map.map_or(12.0, |m| m.fps).max(1.0);
    let n = ((clip.duration * fps).round() as u32).max(1);
    let frame = if req.once { ((req.time.clamp(0.0, 0.999) * n as f32) as u32).min(n - 1) } else { (req.time.max(0.0) * fps) as u32 % n };
    (Some(clip.name.clone()), frame, frame as f32 / fps)
}

/// The turn of a model facing `f` (radians about the vertical).
pub(crate) fn facing_yaw(f: Facing) -> f32 {
    match f {
        Facing::Down => 0.0,
        Facing::Left => -std::f32::consts::FRAC_PI_2,
        Facing::Right => std::f32::consts::FRAC_PI_2,
        Facing::Up => std::f32::consts::PI,
    }
}

/// The model definition of a building's model `id`: drawn `height` world pixels tall from the
/// ground (a roof alone floats: its own mesh is shorter than that).
fn building_def(id: &str, name: &str, height: f32) -> ModelDef {
    ModelDef { name: name.to_string(), height, stand: height / crate::project::TILE_SIZE as f32, ..ModelDef::new(id, "") }
}

/// A built building's model (`model`, [`crate::building::build_joined`]) made a model of `def`, with its
/// texture made ready for the card ([`Levels`]: a building's texture is large, and the first frame
/// showing it only uploads it).
fn building_core(def: &ModelDef, mut model: Model) -> (Core, Option<Levels>) {
    // (Its texture bled here, as the card's first level: every other use of it reads only its
    // drawn texels.)
    if let Some(t) = model.texture.as_mut() {
        t.bleed(4);
    }
    let core = core_of(def, model, None);
    // (Buildings keep their detail: their pictures are cut at a density of their own, `building.rs`.)
    let levels = core.texture.as_ref().map(|t| Levels::of(t, core.emissive.as_ref(), 0));
    (core, levels)
}

/// A texture reference's picture, as [`BuildingKit`] keeps it: the texture, frame and size in frames.
type CutKey = (String, u32, u32, u32);
/// A value made once by whoever asks first, the others waiting for it (on any thread).
type Once<T> = std::sync::Arc<std::sync::OnceLock<T>>;

/// Builds the building props' models one by one on any thread (the game: when a map that shows
/// them is needed, [`Models::lazy`]), each exactly the model [`Models::add_buildings`] makes: how a
/// building looks depends only on the definitions (its shape, those of the buildings it joins:
/// [`neighbours`]) and the sheets' pictures. The sheets decoded and the pictures cut from them
/// are kept while buildings are being built (those of a map share their walls and roofs) and let
/// go of once those asked for are all in ([`BuildingKit::forget`]).
struct BuildingKit {
    /// The building props and the sheets their pictures are on.
    db: Database,
    read: Reader,
    sheets: std::sync::Mutex<HashMap<String, Once<Option<std::sync::Arc<Image>>>>>,
    cuts: std::sync::Mutex<HashMap<CutKey, Once<Option<crate::building::Picture>>>>,
}

impl BuildingKit {
    fn of(db: &Database, read: Reader) -> BuildingKit {
        let props: Vec<crate::defs::PropDef> = db.props.iter().filter(|p| p.building.is_some()).cloned().collect();
        let mut files = Vec::new();
        for shape in props.iter().filter_map(|p| p.building.as_ref()) {
            crate::building::sheet_files(db, shape, &mut files);
        }
        let sheets = db.textures.iter().filter(|s| files.contains(&s.image)).cloned().collect();
        BuildingKit { db: Database { props, textures: sheets, ..Database::default() }, read, sheets: Default::default(), cuts: Default::default() }
    }

    /// The model ids of the buildings it builds (the props' without a model of their own, as
    /// [`Models::add_buildings`]), in the props' order.
    fn ids(&self) -> Vec<String> {
        self.db.props.iter().filter(|p| p.model.is_empty()).map(|p| crate::building::model_id(&p.id)).collect()
    }

    /// Whether model `id` is one of the buildings it builds.
    fn builds(&self, id: &str) -> bool {
        crate::building::prop_of(id).and_then(|p| self.db.prop(p)).is_some_and(|p| p.model.is_empty())
    }

    /// Building model `id` built (as [`make`] makes a model), how long it took (ms).
    fn build(&self, id: &str) -> Result<(Made, f64), String> {
        let t0 = crate::sys::now_secs();
        let p = crate::building::prop_of(id).and_then(|p| self.db.prop(p)).filter(|p| p.model.is_empty()).ok_or("no such building")?;
        let shape = p.building.as_ref().ok_or("no such building")?;
        let built = crate::building::build_joined(shape, p.hitbox, &|sp| self.picture(sp), &neighbours(&self.db, None));
        let (core, levels) = building_core(&building_def(id, &p.name, built.height), built.model);
        Ok((Made::Building(std::sync::Arc::new(core), levels), (crate::sys::now_secs() - t0) * 1000.0))
    }

    /// Texture reference `sp`'s picture, as [`crate::building::picture_reader`] reads it: cut once.
    fn picture(&self, sp: &crate::defs::TextureRef) -> Option<crate::building::Picture> {
        let cell = lock(&self.cuts).entry((sp.texture.clone(), sp.frame, sp.w, sp.h)).or_default().clone();
        cell.get_or_init(|| {
            let def = self.db.textures.iter().find(|s| s.id == sp.texture)?;
            crate::building::cut_picture(def, &*self.sheet(&def.image)?, sp)
        })
        .clone()
    }

    /// The picture of sheet file `file` decoded (once).
    fn sheet(&self, file: &str) -> Option<std::sync::Arc<Image>> {
        let cell = lock(&self.sheets).entry(file.to_string()).or_default().clone();
        cell.get_or_init(|| crate::building::decode_sheet(&*self.read, file).map(std::sync::Arc::new)).clone()
    }

    /// Lets go of the sheets and pictures read so far (a building still being built holds those it
    /// reads until it is done).
    fn forget(&self) {
        lock(&self.sheets).clear();
        lock(&self.cuts).clear();
    }
}

/// `m` locked, also when a thread panicked holding it (what it guards is whole either way).
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Building props' shapes and footprints by id, `changed` instead of its copy in `db`.
fn neighbours<'a>(db: &'a Database, changed: Option<&'a crate::defs::PropDef>) -> impl Fn(&str) -> Option<(crate::defs::BuildingShape, [f32; 2])> + 'a {
    move |id: &str| {
        let p = changed.filter(|p| p.id == id).or_else(|| db.prop(id))?;
        Some((p.building.clone()?, p.hitbox))
    }
}

/// A still model's mesh at rest for the 3D scene ([`Models::still_mesh`]): vertices in model units
/// (x east, y up, z south from its origin), indices, texture, world pixels per model unit, the turn
/// of its clip (radians) and whether it stands on the ground (the ambient shade near it).
pub struct StillMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub texture: Option<Texture2D>,
    pub scale: f32,
    pub yaw: f32,
    pub grounded: bool,
    /// Ranges of `indices` drawn apart ([`Model::parts`]).
    pub parts: Vec<std::ops::Range<u32>>,
}

/// A still model's mesh at rest without its texture ([`StillMesh`]): what any thread can make
/// ([`Models::still_job`]).
pub struct StillGeometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub scale: f32,
    pub yaw: f32,
    pub grounded: bool,
    pub parts: Vec<std::ops::Range<u32>>,
}

/// A model to make the still geometry of on another thread ([`Models::still_job`]), and whether
/// its texture's levels are made there too.
pub struct StillJob {
    core: std::sync::Arc<Core>,
    /// Its picture when its texture is made there too.
    picture: Option<std::sync::Arc<Image>>,
    /// The top levels its texture leaves out ([`Loaded::detail_skip`]).
    skip: u32,
}

/// A still model's texture made ready on another thread: its picture bled and its levels
/// ([`Models::adopt_still_texture`] uploads them).
pub struct StillTexture {
    image: Image,
    levels: Levels,
    /// The top levels left out ([`StillJob::skip`]).
    skip: u32,
}

impl StillJob {
    /// The still geometry.
    pub fn make(&self) -> StillGeometry {
        still_geometry(&self.core)
    }

    /// The still geometry, and its texture made ready when it isn't on the card yet (the CPU work
    /// [`Models::still_texture`] would do: the picture bled, its mipmaps).
    pub fn make_all(&self) -> (StillGeometry, Option<StillTexture>) {
        let texture = self.picture.as_deref().cloned().map(|mut image| {
            image.bleed(4);
            let levels = Levels::of(&image, self.core.emissive.as_ref(), self.skip);
            StillTexture { image, levels, skip: self.skip }
        });
        (self.make(), texture)
    }
}

/// What a [`TextureJob`] makes the texture of.
#[derive(Clone, PartialEq)]
enum TextureTarget {
    /// A model in a look's colours: its id and the key in [`Loaded::textures`].
    Model(String, u64),
    /// An item model by file.
    Item(String),
}

/// A texture to make ready on another thread ([`Models::texture_jobs`]).
pub struct TextureJob {
    target: TextureTarget,
    image: Option<Image>,
    glow: Option<Image>,
    /// The colour features to recolour (each feature's shades and its colour).
    features: Vec<(Vec<[u8; 3]>, [u8; 3])>,
    /// The masked colour features to tint, with their masks ([`tint_masked`]).
    tints: Vec<(FeatureMask, [u8; 3])>,
    /// The top levels left out ([`Loaded::detail_skip`], asked where the job is made).
    skip: u32,
    /// How a model's texture is made ([`Loaded::recipes`]; None: an item's).
    recipe: Option<Recipe>,
}

/// A texture made ready ([`TextureJob::make`]) for [`Models::adopt_texture`].
pub struct TextureMade {
    target: TextureTarget,
    image: Option<Image>,
    levels: Option<Levels>,
    glow: Option<Image>,
    recipe: Option<Recipe>,
}

impl TextureJob {
    /// The CPU work of [`texture_for`] (and of an item's first texture): the colours, the picture
    /// bled, its mipmaps.
    pub fn make(self) -> TextureMade {
        let TextureJob { target, image, glow, features, tints, skip, recipe } = self;
        let image = image.map(|mut img| {
            if !features.is_empty() {
                let f: Vec<(&[[u8; 3]], [u8; 3])> = features.iter().map(|(s, c)| (s.as_slice(), *c)).collect();
                super::recolor::recolor(&mut img.bytes, &f);
            }
            if !tints.is_empty() {
                let masks: Vec<FeatureMask> = tints.iter().map(|(m, _)| m.clone()).collect();
                let chosen: Vec<(&str, [u8; 3])> = tints.iter().map(|(m, c)| (m.name.as_str(), *c)).collect();
                tint_masked(&mut img.bytes, &masks, &chosen);
            }
            img.bleed(4);
            img
        });
        let levels = image.as_ref().map(|img| Levels::of(img, glow.as_ref(), skip));
        TextureMade { target, image, levels, glow, recipe }
    }
}

impl TextureMade {
    fn upload(&self, wrap: (Wrap, Wrap)) -> Texture2D {
        match (&self.image, &self.levels) {
            (Some(img), Some(levels)) => levels.upload(img, self.glow.as_ref(), wrap),
            _ => model_texture(None, self.glow.as_ref(), wrap, 0),
        }
    }
}

/// The job of `l`'s texture in the colours of `look` (on `body`, a piece), as [`texture_for`] would
/// make it; None when it is on the card already or only its upload is left (made where the model
/// was: [`Loaded::levels`]).
/// `drawn`: the largest the figure is drawn ([`Loaded::detail_skip`]).
fn texture_job(l: &Loaded, look: &Appearance, body: Option<&ModelDef>, drawn: f32) -> Option<TextureJob> {
    let skip = l.detail_skip(drawn);
    let key = texture_key(&l.def, look, body, skip);
    // (A picture let go of: its texture stays as it was made.)
    if l.textures.borrow().contains_key(&key) || l.image().is_none() {
        return None;
    }
    let features: Vec<(Vec<[u8; 3]>, [u8; 3])> = feature_colors(&l.def, look, body).into_iter().map(|(s, c)| (s.to_vec(), c)).collect();
    // (The masked features too, as `texture_for` tints them: a job without them made a figure's
    // texture in the art's own colours, which the first one drawn later then kept, so the same
    // look showed two ways: a visitor built after the map's jobs wore its body's colours.)
    let tints: Vec<(FeatureMask, [u8; 3])> = if l.masks.is_empty() { Vec::new() } else { masked_colors(&l.def, look, body).into_iter().filter_map(|(n, c)| l.masks.iter().find(|m| m.name == n).map(|m| (m.clone(), c))).collect() };
    if features.is_empty() && tints.is_empty() && l.levels.borrow().is_some() {
        return None;
    }
    let recipe = Recipe { base: base_key(&l.def, look, body), skip, drawn, features: features.clone(), tints: tints.iter().map(|(m, c)| (m.name.clone(), *c)).collect(), close: false };
    Some(TextureJob { target: TextureTarget::Model(l.def.id.clone(), key), image: l.image().as_deref().cloned(), glow: l.emissive.clone(), features, tints, skip, recipe: Some(recipe) })
}

/// The key of the texture of a model of `def` in `look` (on `body`, a piece) in [`Loaded::textures`]:
/// one for every look of a model without colour features, which they all draw unchanged (one
/// texture on the card, not one per look and body; and its picture can go once that one is made,
/// [`Loaded::lets_go`]).
/// `skip`: the top levels its texture leaves out ([`Loaded::detail_skip`]): another texture.
fn texture_key(def: &ModelDef, look: &Appearance, body: Option<&ModelDef>, skip: u32) -> u64 {
    keyed(base_key(def, look, body), skip)
}

/// [`texture_key`] without the detail: the same for a look's textures of every detail.
fn base_key(def: &ModelDef, look: &Appearance, body: Option<&ModelDef>) -> u64 {
    if def.features.is_empty() {
        return hash(&(&Appearance::default().colors, None::<&String>));
    }
    hash(&(&look.colors, body.map(|b| &b.id)))
}

/// The key of the texture of [`base_key`] `base` with `skip` top levels left out.
fn keyed(base: u64, skip: u32) -> u64 {
    hash(&(base, skip))
}

/// Model `c` at rest: the first frame of its idle clip, skinned ([`Models::still_mesh`]).
fn still_geometry(c: &Core) -> StillGeometry {
    let look = Appearance { model: c.def.id.clone(), ..Default::default() };
    let gear = Gear::default();
    let req = PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
    let (clip, _, time) = clip_frame(c, &req);
    let world = c.model.pose(clip.as_deref().and_then(|n| c.model.clip(n)), time);
    let mut skinned = Vec::new();
    c.model.skin(&c.skin_world(&world), &mut skinned);
    let vertices = skinned.iter().zip(&c.model.vertices).map(|((p, n), v)| Vertex { position: *p, uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
    StillGeometry {
        vertices,
        indices: c.model.indices.iter().map(|&i| i as u32).collect(),
        scale: c.def.height.max(4.0) / c.height,
        yaw: clip.and_then(|n| c.align.get(&n).copied()).unwrap_or(0.0),
        grounded: c.lowest < c.height * 0.1,
        parts: c.model.parts.clone(),
    }
}

/// A pose rendered for a still picture ([`Models::still`]): its colours without light (alpha:
/// what it covers), its normals (`rgb` = normal * 0.5 + 0.5, turned as seen) and its depth (`r`
/// coarse, `g` fine: 0 nearest), all of the same size, top row first.
pub struct Still {
    pub albedo: Image,
    pub normal: Image,
    pub depth: Image,
    /// Where its feet are in the pictures (pixels from the top left).
    pub feet: Vec2,
    /// Picture pixels per world pixel.
    pub scale: f32,
    /// Picture pixels of distance per unit of the depth picture's value.
    pub z_px: f32,
}

/// Premultiplied alpha: colours already multiplied by their alpha are laid over what is there
/// (the pictures of poses and how they are drawn; a tint drawn with it is premultiplied too, [`premul`]).
const PREMULTIPLIED: BlendState = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));

/// The plain drawing shader with premultiplied blending.
fn premul_material(c: &mut Cache) -> Material {
    if c.premul.is_none() {
        let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
        let m = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).expect("premultiplied shader");
        c.premul = Some(m);
    }
    c.premul.clone().unwrap()
}

/// A tint as pictures of poses are drawn with it: its colour multiplied by its alpha.
pub fn premul(tint: Color) -> Color {
    Color::new(tint.r * tint.a, tint.g * tint.a, tint.b * tint.a, tint.a)
}

/// The colour features of `def` that `look` recolours, with their colours: the look's own
/// colour, else the feature's default.
/// A piece worn on `body` takes the body's default for a feature of the same name before its
/// own (an orc's green skin on the hands of its clothes).
fn feature_colors<'a>(def: &'a ModelDef, look: &Appearance, body: Option<&ModelDef>) -> Vec<(&'a [[u8; 3]], [u8; 3])> {
    let of_body = |name: &str| body.and_then(|b| b.features.iter().find(|f| f.name == name)).and_then(|f| f.default);
    def.features.iter().filter(|f| f.mask.is_empty()).filter_map(|f| look.colors.get(&f.name).copied().or_else(|| of_body(&f.name)).or(f.default).map(|c| (f.shades.as_slice(), c))).collect()
}

/// The colours of `def`'s masked colour features ([`crate::defs::ColorFeature::mask`]) the look
/// gives them, as [`feature_colors`] finds them: (feature, colour).
fn masked_colors<'a>(def: &'a ModelDef, look: &Appearance, body: Option<&ModelDef>) -> Vec<(&'a str, [u8; 3])> {
    let of_body = |name: &str| body.and_then(|b| b.features.iter().find(|f| f.name == name)).and_then(|f| f.default);
    def.features.iter().filter(|f| !f.mask.is_empty()).filter_map(|f| look.colors.get(&f.name).copied().or_else(|| of_body(&f.name)).or(f.default).map(|c| (f.name.as_str(), c))).collect()
}

/// The texture of `l` in the colours of `look` (its colour features recoloured).
/// `body`: the model a piece is worn on.
/// `skip`: the top levels it leaves out ([`Loaded::detail_skip`]); a model whose picture was let go
/// of keeps the texture it has.
fn texture_for(l: &Loaded, look: &Appearance, body: Option<&ModelDef>, drawn: f32) -> Option<Texture2D> {
    let skip = l.detail_skip(drawn);
    let base = base_key(&l.def, look, body);
    let key = keyed(base, skip);
    if let Some(t) = l.textures.borrow().get(&key) {
        return Some(t.clone());
    }
    // (A picture let go of: the texture it has, until one for this detail arrives, read again
    // beside the frame: [`Models::follow_plan`].)
    if l.image().is_none() && l.levels.borrow().is_none() {
        let textures = l.textures.borrow();
        let recipes = l.recipes.borrow();
        let same_look = textures.iter().filter(|(k, _)| recipes.get(*k).is_some_and(|r| r.base == base)).min_by_key(|(k, _)| recipes.get(*k).map_or(u32::MAX, |r| r.skip));
        if let Some((_, t)) = same_look.or_else(|| textures.iter().next()) {
            // (A close view wants it whole: asked for beside the frame, [`Models::close_textures`].)
            if close_now() && skip == 0 && l.lets_go && same_look.is_some_and(|(k, _)| recipes.get(k).is_some_and(|r| r.skip > 0)) {
                let recipe = Recipe { base, skip: 0, drawn, close: true, ..Default::default() };
                CLOSE_WANTED.with(|w| w.borrow_mut().push((l.def.id.clone(), key, recipe)));
            }
            return Some(t.clone());
        }
    }
    let close = close_now() && skip == 0 && !l.lets_go;
    if close {
        CLOSE_MADE.with(|m| m.borrow_mut().push((l.def.id.clone(), key)));
    }
    let features = feature_colors(&l.def, look, body);
    let tints = if l.masks.is_empty() { Vec::new() } else { masked_colors(&l.def, look, body) };
    let recipe = |skip: u32| Recipe { base, skip, drawn, features: features.iter().map(|(s, c)| (s.to_vec(), *c)).collect(), tints: tints.iter().map(|(n, c)| (n.to_string(), *c)).collect(), close };
    // (Made ready where the model was: only the upload is left; whole, a building's.)
    if let Some((levels, image)) = (features.is_empty() && tints.is_empty()).then(|| l.levels.borrow_mut().take()).flatten().zip(l.image()) {
        let t = levels.upload(&image, l.emissive.as_ref(), l.model.wrap);
        l.keep_texture(key, t.clone(), recipe(0));
        return Some(t);
    }
    let mut img = l.image().as_deref().cloned()?;
    if !features.is_empty() {
        super::recolor::recolor(&mut img.bytes, &features);
    }
    if !tints.is_empty() {
        tint_masked(&mut img.bytes, &l.masks, &tints);
    }
    let t = model_texture(Some(&img), l.emissive.as_ref(), l.model.wrap, skip);
    l.keep_texture(key, t.clone(), recipe(skip));
    Some(t)
}

/// A model's texture on the graphics card: filtered linearly, with mipmaps (a big texture on a
/// small pose doesn't shimmer), clear texels given the colour beside them (no dark seams where
/// the filter reaches past a part's edge); a plain grey without a picture. `glow`: what of it
/// glows ([`Model::emissive`]), given to it as its emissive texture (filtered the same way);
/// `wrap`: how it shows past its edges ([`Model::wrap`]).
/// `skip`: the top levels left out ([`Levels::of`]).
fn model_texture(image: Option<&Image>, glow: Option<&Image>, wrap: (Wrap, Wrap), skip: u32) -> Texture2D {
    match image {
        Some(img) => {
            let mut img = img.clone();
            img.bleed(4);
            Levels::of(&img, glow, skip).upload(&img, glow, wrap)
        }
        None => {
            let t = Texture2D::from_rgba8(1, 1, &[200, 200, 200, 255]);
            if let Some(g) = glow {
                t.set_emissive(Texture2D::from_image_mipmapped(g, MIP_LEVELS));
            }
            t
        }
    }
}

/// A pose put together for drawing: the body's vertices turned to its facing, the pieces it
/// wears, what it holds or carries (mesh, item id, its far tip), the turn, the bones' places, where a camera looks (model units) and the same as meshes
/// with their bones (a live pose: [`LivePart`]).
struct Posed {
    vertices: Vec<Vertex>,
    pieces: Vec<Mesh>,
    held: Vec<(Mesh, String, Vec3)>,
    /// The hands (right, left) and the chest in the pose's space ([`Cell::hands`], [`Cell::chest`]).
    hands: [Vec3; 2],
    chest: Vec3,
    turn: Mat4,
    world: Vec<Mat4>,
    target: Vec3,
    parts: Vec<LivePart>,
}

impl Posed {
    /// Turns everything drawn a further `yaw` radians about the vertical.
    fn turn_by(&mut self, yaw: f32) {
        let m = Mat4::from_rotation_y(yaw);
        let turn = |vs: &mut Vec<Vertex>| {
            for v in vs {
                v.position = m.transform_point3(v.position);
                let n = m.transform_vector3(v.normal.truncate());
                v.normal = vec4(n.x, n.y, n.z, 0.0);
            }
        };
        turn(&mut self.vertices);
        for mesh in self.pieces.iter_mut().chain(self.held.iter_mut().map(|(m, ..)| m)) {
            turn(&mut mesh.vertices);
        }
        for (_, _, tip) in &mut self.held {
            *tip = m.transform_point3(*tip);
        }
        for b in self.parts.iter_mut().flat_map(|p| p.bones.iter_mut()) {
            *b = m * *b;
        }
        // (A still turned on: its chains stay as settled.)
        for p in &mut self.parts {
            p.sway = None;
        }
        self.turn = m * self.turn;
    }

    /// Every point drawn.
    fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.vertices.iter().map(|v| v.position).chain(self.pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(self.held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)))
    }
}

/// Puts a pose together ([`Posed`]) for a live pose, a picture and [`Models::still`].
#[allow(clippy::too_many_arguments)]
fn posed<'a>(l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, items: &dyn Fn(&str) -> Option<&'a ItemMesh>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32) -> Posed {
    let clip_ref = clip.and_then(|n| l.model.clip(n));
    let world = l.model.pose(clip_ref, time);
    // (Skinned with the build's bone scales; the joints, for the hands and what is held, as posed.)
    let sw = l.skin_world(&world);
    let mut skinned = Vec::new();
    l.model.skin(&sw, &mut skinned);
    let extra = if req.bust { 0.0 } else { req.turn as f32 * std::f32::consts::FRAC_PI_4 + ISO_TURN };
    let yaw = facing_yaw(req.facing) + extra + clip.and_then(|n| l.align.get(n)).copied().unwrap_or(0.0);
    let turn = Mat4::from_rotation_y(yaw);
    let vertices: Vec<Vertex> = skinned
        .iter()
        .zip(&l.model.vertices)
        .map(|((p, n), v)| {
            let n = turn.transform_vector3(*n);
            Vertex { position: turn.transform_point3(*p), uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    // The same as meshes with their bones (a live pose): the body's joints in the pose.
    let body_bones = l.model.joints.iter().zip(&l.model.inverse_bind).map(|(&j, ib)| turn * sw[j] * *ib).collect();
    let drawn = l.drawn_most.max(req.look.scale());
    let mut live = vec![LivePart { mesh: FigureMesh::Model(l.def.id.clone()), texture: texture_for(l, req.look, None, drawn), bones: body_bones, sway: None }];
    // The pieces it wears, in the body's pose.
    let pieces: Vec<Mesh> = parts
        .iter()
        .map(|p| {
            let bind = p.binds.borrow_mut().entry(l.def.id.clone()).or_insert_with(|| std::rc::Rc::new(p.model.bind_to(&l.model))).clone();
            // (As `Model::skin_on`: a joint the body lacks stays where it was bound.)
            let mut bones: Vec<Mat4> = bind.iter().zip(&p.model.inverse_bind).map(|(b, ib)| turn * b.and_then(|n| sw.get(n)).map_or(Mat4::IDENTITY, |w| *w * *ib)).collect();
            // Its sway chains hang from the body, settled at rest in the pose.
            let sway = p.rig.as_ref().zip(p.def.sway.as_ref()).and_then(|(rig, s)| sway_pose(rig, s, p, l, &sw, &world, turn, yaw, &mut bones)).map(std::rc::Rc::new);
            p.model.skin_mats(&bones, &mut skinned);
            let vertices = skinned.iter().zip(&p.model.vertices).map(|((q, n), v)| Vertex { position: *q, uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
            let texture = texture_for(p, req.look, Some(&l.def), drawn);
            live.push(LivePart { mesh: FigureMesh::Model(p.def.id.clone()), texture: texture.clone(), bones, sway });
            Mesh { vertices, indices: p.model.indices.clone(), texture }
        })
        .collect();
    // A bust looks at the head (its bone is at the head's base); a pose at the whole figure.
    let head_bone = l.model.node("head").map(|n| turn.transform_point3(world[n].w_axis.truncate()));
    let target = match (req.bust, head_bone) {
        (true, Some(hb)) => hb + vec3(0.0, l.height * 0.02, 0.0),
        (true, None) => vec3(0.0, l.height * 0.85, 0.0),
        _ => vec3(0.0, l.target_y, 0.0),
    };
    // The hands: grip point (a little past the wrist), grip axis and the forearm's direction
    // (where the knuckles point), in model space after the turn.
    let hand = |hb: &Option<HandBone>| -> Option<(Vec3, Vec3, Vec3)> {
        let (grip, axis, along) = hand_grip(l, &(*hb)?, &world);
        Some((turn.transform_point3(grip), turn.transform_vector3(axis), turn.transform_vector3(along)))
    };
    let hands3 = [hand(&l.hands[0]), hand(&l.hands[1])];
    let eq = req.gear.equipment();
    // (A carried prop is no item: it is put in front of the body below.)
    let layers: Vec<InHand> = if req.bust { Vec::new() } else { crate::hands::in_hands(db, &eq, &req.gear.carrying, None).into_iter().filter(|h| !h.carried).collect() };
    // Held items, placed (not drawn yet): their models shaded on the hand; with their far tips.
    let mut held: Vec<(Mesh, String, Vec3)> = Vec::new();
    // Out of combat a one-handed weapon hangs at the left hip, not in the hand; a second one, the
    // left hand's, at the right hip.
    let hips = [(l.hip[0], sheathed(db, req.gear, req.anim)), (l.hip[1], sheathed_offhand(db, req.gear, req.anim))]
        .map(|(hb, id)| hb.zip(id).and_then(|(hb, id)| db.item(id)?.model.as_ref().and_then(|m| items(&m.file).map(|mesh| (hb, id, m, mesh)))));
    // A two-handed one is slung across the back (a body without a back bone keeps it in the hands).
    let slung = l.back.zip(slung(db, req.gear, req.anim)).and_then(|(bb, id)| db.item(id)?.model.as_ref().and_then(|m| items(&m.file).map(|mesh| (bb, id, m, mesh))));
    for layer in &layers {
        if slung.is_some_and(|w| layer.hand == Hand::Both && w.1 == layer.id) {
            continue;
        }
        // (By the hand: two of the same weapon are told apart.)
        if hips[usize::from(layer.hand == Hand::Left)].is_some_and(|h| h.1 == layer.id) {
            continue;
        }
        let anchor = match layer.hand {
            Hand::Right => hands3[0].map(|h| h.0),
            Hand::Left => hands3[1].map(|h| h.0),
            // Between the fists when both are on it; hanging apart at the sides: the right one.
            Hand::Both => match (hands3[0], hands3[1]) {
                (Some(a), Some(b)) if (a.0 - b.0).length() < l.height * 0.3 => Some((a.0 + b.0) / 2.0),
                (a, b) => a.or(b).map(|h| h.0),
            },
        };
        let Some(anchor) = anchor else { continue };
        // The item's own 3D model: its mesh on the hand, the handle along the grip axis (an item
        // without a model isn't shown).
        let im = db.item(&layer.id).and_then(|d| d.model.as_ref()).and_then(|m| items(&m.file).map(|mesh| (m, mesh)));
        if let Some((spec, mesh)) = im {
            let one = match layer.hand {
                Hand::Right => hands3[0],
                Hand::Left => hands3[1],
                Hand::Both => hands3[0].or(hands3[1]),
            };
            let Some((_, thumb, along)) = one else { continue };
            let forward = turn.transform_vector3(Vec3::Z);
            let (to_axis, to_front) = match spec.hold {
                HoldStyle::Grip => match (layer.hand, hands3[0], hands3[1]) {
                    // Two-handed, both fists on it: along the line through them, the right
                    // hand's way (fists far apart, hanging at the sides: in the right hand).
                    (Hand::Both, Some(r), Some(lh)) if (l.height * 0.08..l.height * 0.3).contains(&(r.0 - lh.0).length()) => {
                        let d = (r.0 - lh.0).normalize_or_zero();
                        (out_of_fist(if d.dot(r.1) >= 0.0 { d } else { -d }, r.2), r.2)
                    }
                    _ => (out_of_fist(thumb, along), along),
                },
                // Up, leaning a little with the fist.
                HoldStyle::Upright => ((Vec3::Y * 2.0 + thumb).normalize_or(Vec3::Y), forward),
                HoldStyle::Hang => (-Vec3::Y, forward),
                // A backpack in the hand: carried by its top, upright.
                HoldStyle::Back => (Vec3::Y, forward),
                HoldStyle::Strap => {
                    // Turned to the front and out to the side of its hand.
                    let out = vec3(anchor.x, 0.0, anchor.z).normalize_or_zero();
                    (Vec3::Y, (forward + out * 0.7).normalize_or(forward))
                }
            };
            let (m, far, bone) = placed_item_at(spec, mesh, anchor, to_axis, to_front, spec.size * l.def.held_scale * PX / l.ppu);
            live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone], sway: None });
            held.push((m, layer.id.clone(), far));
        }
    }
    for (hb, id, spec, mesh) in hips.into_iter().flatten() {
        // The handle at the belt, the blade down and a little back, its edge forward.
        let m = world[hb.node];
        let anchor = turn.transform_point3(m.transform_point3(hb.at));
        let v = |d: Vec3| turn.transform_vector3(m.transform_vector3(d)).normalize_or_zero();
        let (down, fwd, out) = (v(hb.down), v(hb.fwd), v(hb.out));
        // (Along the thigh: no outward tilt, the leg is narrower below.)
        let axis = (down - fwd * 0.45 - out * 0.05).normalize_or(down);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, axis, fwd, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone], sway: None });
        held.push((m, id.to_string(), far));
    }
    if let Some((bb, id, spec, mesh)) = slung {
        // Its handle over the right shoulder, the blade down across the back to the left hip, flat against it (over a
        // backpack).
        let m = world[bb.node];
        let v = |d: Vec3| turn.transform_vector3(m.transform_vector3(d)).normalize_or_zero();
        let (up, out) = (v(bb.up), v(bb.out));
        let right = up.cross(out).normalize_or_zero();
        let off = if req.gear.back.is_some() { 0.16 } else { 0.1 };
        let anchor = turn.transform_point3(m.transform_point3(bb.at)) + (up * 0.27 + right * 0.17 + out * off) * l.height;
        let axis = (-up - right * 0.6).normalize_or(-Vec3::Y);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, axis, right - up * 0.6, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone], sway: None });
        held.push((m, id.to_string(), far));
    }
    // A backpack on the upper back: against the back's skin, its top along the spine, its front
    // facing away from the body.
    let worn = req.gear.back.as_ref().filter(|_| !req.bust).and_then(|id| db.item(id)).and_then(|d| d.model.as_ref()).and_then(|m| items(&m.file).map(|mesh| (m, mesh)));
    if let (Some((spec, mesh)), Some(bb)) = (worn, l.back) {
        let m = world[bb.node];
        let anchor = turn.transform_point3(m.transform_point3(bb.at));
        let up = turn.transform_vector3(m.transform_vector3(bb.up)).normalize_or(Vec3::Y);
        let out = turn.transform_vector3(m.transform_vector3(bb.out)).normalize_or(-Vec3::Z);
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, up, out, spec.size * l.def.held_scale * PX / l.ppu);
        live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone], sway: None });
        held.push((m, req.gear.back.clone().unwrap_or_default(), far));
    }
    // A carried prop: its own model, at the figure's scale as it stands on the map, upright in
    // front of the chest between the hands, turned with the figure (the clip's own turn left
    // out: that one only puts the figure's front where `facing` says).
    if let Some(p) = carried.filter(|_| !req.bust) {
        let face = Mat4::from_rotation_y(facing_yaw(req.facing) + extra);
        let (mesh, middle, bone) = carried_prop(p, l, &vertices, &hands3, face);
        live.push(LivePart { mesh: FigureMesh::Rest(p.def.id.clone()), texture: mesh.texture.clone(), bones: vec![bone], sway: None });
        held.push((mesh, req.gear.carrying.clone(), middle));
    }
    let (hands, chest) = body_points(l, &world, turn, &vertices, &hands3);
    Posed { vertices, pieces, held, hands, chest, turn, world, target, parts: live }
}

/// Piece `p`'s sway chains in a pose of body `l` (`sw` its skinning transforms, `world` its joints,
/// `turn` and `yaw` the pose's turn): hung from the body's bones as built, then settled at rest in
/// the pose ([`super::sway::settle`]); their bones in `bones` are set so. None when no chain hangs
/// from a bone the body has.
#[allow(clippy::too_many_arguments)]
fn sway_pose(rig: &super::sway::Rig, s: &crate::defs::Sway, p: &Loaded, l: &Loaded, sw: &[Mat4], world: &[Mat4], turn: Mat4, yaw: f32, bones: &mut [Mat4]) -> Option<super::sway::PoseSway> {
    use super::sway::{Capsule, Params, PoseChain, PoseSway};
    let body_node = |name: &str| l.model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name));
    let mut chains = Vec::new();
    for c in &rig.chains {
        let Some(anchor) = body_node(&p.model.nodes[c.anchor].name).filter(|&a| a < sw.len()) else { continue };
        // (Carried as the body carries the bone it hangs from.)
        let carry = turn * sw[anchor] * c.anchor_rest.inverse();
        let kin: Vec<Vec3> = c.rest.iter().map(|q| carry.transform_point3(*q)).collect();
        let kin_bones: Vec<Mat4> = c.joints.iter().zip(&c.bone_rest).map(|(&k, r)| carry * *r * p.model.inverse_bind.get(k).copied().unwrap_or(Mat4::IDENTITY)).collect();
        chains.push(PoseChain { bones: c.joints.clone(), kin, settled: Vec::new(), kin_bones });
    }
    if chains.is_empty() {
        return None;
    }
    let h = l.height;
    let child = |a: usize| (0..l.model.nodes.len()).find(|&n| l.model.nodes[n].parent == Some(a) && l.model.joints.contains(&n));
    let caps: Vec<Capsule> = s
        .colliders
        .iter()
        .filter_map(|c| {
            let a = body_node(&c.bone)?;
            let b = if c.to.is_empty() { child(a)? } else { body_node(&c.to)? };
            let at = |n: usize| -> Option<Vec3> { Some(turn.transform_point3(world.get(n)?.w_axis.truncate())) };
            Some(Capsule { a: at(a)?, b: at(b)?, r: c.radius.max(0.0) * h })
        })
        .collect();
    let kin: super::sway::Points = chains.iter().map(|c| c.kin.clone()).collect();
    let settled = super::sway::settle(&kin, &caps, &Params::of(s, h, 0.0));
    for (c, x) in chains.iter_mut().zip(settled) {
        c.settled = x;
    }
    let pose = PoseSway { chains, caps, sway: s.clone(), height: h, yaw };
    for (k, m) in pose.bones_at(&pose.settled()) {
        if let Some(b) = bones.get_mut(k) {
            *b = m;
        }
    }
    Some(pose)
}

/// A hand's grip in a pose (`world`, model space): the point it holds things at ([`ModelDef::grip`]:
/// past the wrist along the forearm, toward the palm), the grip axis (its thumb's side) and the
/// forearm's direction (where the knuckles point).
fn hand_grip(l: &Core, hb: &HandBone, world: &[Mat4]) -> (Vec3, Vec3, Vec3) {
    let m = world[hb.node];
    let wrist = m.w_axis.truncate();
    let elbow = hb.parent.map_or(wrist - Vec3::Y, |p| world[p].w_axis.truncate());
    let along = (wrist - elbow).normalize_or_zero();
    let [reach, palm] = l.def.grip.unwrap_or(DEFAULT_GRIP);
    let grip = wrist + along * (reach * l.height) + Mat3::from_mat4(m).mul_vec3(hb.palm).normalize_or_zero() * (palm * l.height);
    (grip, Mat3::from_mat4(m).mul_vec3(hb.thumb).normalize_or_zero(), along)
}

/// The hands and the chest of a pose ([`Cell::hands`], [`Cell::chest`]) in its space: `vertices` its body turned,
/// `hands` the grips found.
fn body_points(l: &Loaded, world: &[Mat4], turn: Mat4, vertices: &[Vertex], hands: &[Option<(Vec3, Vec3, Vec3)>; 2]) -> ([Vec3; 2], Vec3) {
    let (lo, hi) = vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(v.position), hi.max(v.position)));
    let (lo, hi) = if lo.x <= hi.x { (lo, hi) } else { (Vec3::ZERO, Vec3::Y * l.height) };
    let chest = match l.back.and_then(|b| world.get(b.node)) {
        Some(m) => turn.transform_point3(m.w_axis.truncate()),
        None => vec3((lo.x + hi.x) / 2.0, lo.y + (hi.y - lo.y) * 0.6, (lo.z + hi.z) / 2.0),
    };
    // (No hands: in front of the chest, as far as the body reaches that way.)
    let front = turn.transform_vector3(Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let reach = vertices.iter().map(|v| (v.position - chest).dot(front)).fold(0.0f32, f32::max);
    let ahead = chest + front * reach;
    (hands.map(|h| h.map_or(ahead, |h| h.0)), chest)
}

/// The screen's right, its down and the direction back toward the camera, for a view `e`
/// radians from above (model units).
fn view_axes(e: f32) -> (Vec3, Vec3, Vec3) {
    (Vec3::X, -vec3(0.0, e.cos(), -e.sin()), vec3(0.0, e.sin(), e.cos()))
}

/// The camera a pose is seen with ([`shot`]): `req`'s view (a portrait's from a
/// little above at the head) of a frame of `fw` x `fh` pixels at `ppu` pixels per model unit
/// looking at `target` (model units), the frame's middle `shift` pixels off the standard
/// frame's: model point -> frame pixel (y down).
#[allow(clippy::too_many_arguments)]
fn pose_camera(l: &Loaded, bust: bool, target: Vec3, fw: u32, fh: u32, ppu: f32, shift: Vec2) -> Camera3D {
    let e = if bust { BUST_ELEVATION } else { ELEVATION }.to_radians();
    let (screen_right, screen_down, back) = view_axes(e);
    let target = target + screen_right * (shift.x / ppu) + screen_down * (shift.y / ppu);
    let span = if bust { l.height * 0.42 } else { fh as f32 / ppu };
    // (Back far enough, and deep enough, for the whole model: models made in world pixels, the
    // town walls' and the ship's kits, reach hundreds of units; the rest stays 50 units back.)
    let away = (l.reach * 3.0).max(50.0);
    Camera3D {
        position: target + back * away,
        target,
        up: Vec3::Y,
        fovy: span,
        aspect: Some(fw as f32 / fh as f32),
        projection: Projection::Orthographics,
        z_near: 0.1,
        z_far: away * 2.0,
    }
}

/// Model point -> pixel of a frame of `fw` x `fh` pixels seen through `cam` (y down).
fn projector(cam: &Camera3D, fw: u32, fh: u32) -> impl Fn(Vec3) -> Vec2 {
    let view = cam.matrix();
    move |p: Vec3| {
        let q = view.project_point3(p);
        vec2((q.x + 1.0) / 2.0 * fw as f32, (1.0 - q.y) / 2.0 * fh as f32)
    }
}

/// How a pose's picture is laid out ([`shot`]): its camera, the frame (`w` x `h` pixels, the
/// standard frame `w0` x `h0` in it, `left` and `top` of room beside it), the part of the cell
/// that is kept (`crop`), the density's factor and what the figure covers in the standard frame.
#[derive(Clone)]
struct Shot {
    target: Vec3,
    bust: bool,
    ppu: f32,
    shift: Vec2,
    w: u32,
    h: u32,
    w0: u32,
    h0: u32,
    left: u32,
    top: u32,
    crop: Rect,
    k: f32,
    flo: Vec2,
    fhi: Vec2,
}

/// Lays out pose `p` of `l` at density `px` ([`Shot`]).
fn shot(l: &Loaded, req: &PoseReq, px: f32, p: &Posed) -> Shot {
    let Posed { vertices, pieces, held, target, .. } = p;
    let target = *target;
    let camera = |fw: u32, fh: u32, ppu: f32, shift: Vec2| pose_camera(l, req.bust, target, fw, fh, ppu, shift);
    // The frame at `k` times the standard frame's density: its size, pixels per model unit, what the
    // figure itself covers in it and how much it grows each way (left, right,
    // top, bottom) by whatever sticks out of it (a spear, a swung arm), in steps of 8 pixels and at
    // most one and a half figures each way.
    let even = |v: f32| ((v.round() as u32) + 1) & !1;
    let layout_at = |k: f32| {
        let (w, h, ppu) = if req.bust { (BUST, BUST, l.ppu) } else { (even(l.frame.0 as f32 * k).max(2), even(l.frame.1 as f32 * k).max(2), l.ppu * k) };
        let to_px0 = projector(&camera(w, h, ppu, Vec2::ZERO), w, h);
        let (mut flo, mut fhi) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
        for p in vertices.iter().map(|v| v.position).chain(pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position))) {
            let s = to_px0(p);
            (flo, fhi) = (flo.min(s), fhi.max(s));
        }
        let grow = if req.bust {
            [0, 0, 0, 0]
        } else {
            let (mut lo, mut hi) = (vec2(0.0, 0.0), vec2(w as f32, h as f32));
            let points = vertices.iter().map(|v| v.position).chain(pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)));
            for p in points {
                let s = to_px0(p);
                (lo, hi) = (lo.min(s), hi.max(s));
            }
            // (Wide objects, a cart or a market stall, reach further than a figure's arms. A model
            // that never moves is all there is to frame: nothing of it is left out.)
            let (lo3, hi3) = l.model.bounds();
            let across = (hi3.x - lo3.x).max(hi3.z - lo3.z) * ppu;
            let still = l.model.clips.is_empty() && l.model.joints.len() <= 1;
            let cap = if still { f32::INFINITY } else { (l.def.height.max(4.0) * PX * k * 1.5).max(across * 1.2) };
            let grow = |d: f32| if d <= 0.0 { 0 } else { (((d + 2.0).min(cap) / 8.0).ceil() * 8.0) as u32 };
            [grow(-lo.x), grow(hi.x - w as f32), grow(-lo.y), grow(hi.y - h as f32)]
        };
        (w, h, ppu, flo, fhi, grow)
    };
    // The density asked for, lowered for a pose too big for one picture.
    let mut k = if req.bust { 1.0 } else { px / PX };
    let mut lay = layout_at(k);
    let side = |lay: &(u32, u32, f32, Vec2, Vec2, [u32; 4])| (lay.0 + lay.5[0] + lay.5[1]).max(lay.1 + lay.5[2] + lay.5[3]) + 2;
    if side(&lay) > RENDER_MAX {
        k *= (RENDER_MAX - 32) as f32 / side(&lay) as f32;
        lay = layout_at(k);
    }
    let (w0, h0, ppu, flo, fhi, [left, right, top, bottom]) = lay;
    let (w, h) = (w0 + left + right, h0 + top + bottom);
    let shift = vec2((right as f32 - left as f32) / 2.0, (bottom as f32 - top as f32) / 2.0);
    // What of the cell (the picture with a clear pixel around it: (w + 2) x (h + 2)) is drawn: the
    // figure with what it wears and holds, a pixel more each way. Only that part is kept (the rest
    // is clear): a person standing in the middle of a roomy frame takes half the room.
    let whole = vec2((w + 2) as f32, (h + 2) as f32);
    let at = vec2(left as f32, top as f32);
    // (Not a portrait: it keeps its whole frame.)
    let crop = if req.bust || flo.x > fhi.x {
        Rect::new(0.0, 0.0, whole.x, whole.y)
    } else {
        let (lo, hi) = (flo + at, fhi + at + vec2(2.0, 2.0));
        let (lo, hi) = ((lo - vec2(1.0, 1.0)).floor().max(Vec2::ZERO), (hi + vec2(1.0, 1.0)).ceil().min(whole));
        if hi.x > lo.x && hi.y > lo.y { Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y) } else { Rect::new(0.0, 0.0, whole.x, whole.y) }
    };
    Shot { target, bust: req.bust, ppu, shift, w, h, w0, h0, left, top, crop, k, flo, fhi }
}

impl Shot {
    /// The camera the whole frame is rendered with.
    fn cam(&self, l: &Loaded) -> Camera3D {
        pose_camera(l, self.bust, self.target, self.w, self.h, self.ppu, self.shift)
    }
}

/// The cell of pose `p` laid out as `s` says, without a picture: its size, feet, head, standard
/// frame, what it covers and the tips of what it holds, in the cell's pixels.
fn cell_of(l: &Loaded, p: &Posed, s: &Shot) -> Cell {
    let to_px = projector(&s.cam(l), s.w, s.h);
    let crop = s.crop;
    // (Places in the cell, then in the crop.)
    let off = vec2(crop.x, crop.y);
    let feet = to_px(Vec3::ZERO) + vec2(1.0, 1.0) - off;
    let head = l.model.node("head").map(|n| to_px(p.turn.transform_point3(p.world[n].w_axis.truncate())) + vec2(1.0, 1.0) - off);
    let base = Rect::new(s.left as f32 - crop.x, s.top as f32 - crop.y, (s.w0 + 2) as f32, (s.h0 + 2) as f32);
    // (With the clear pixel around it, inside the cell.)
    let whole = vec2((s.w + 2) as f32, (s.h + 2) as f32);
    let at = vec2(s.left as f32, s.top as f32);
    let (dlo, dhi) = ((s.flo + at).floor().max(Vec2::ZERO), (s.fhi + at + vec2(2.0, 2.0)).ceil().min(whole));
    let drawn = if dhi.x > dlo.x && dhi.y > dlo.y { Rect::new(dlo.x - crop.x, dlo.y - crop.y, dhi.x - dlo.x, dhi.y - dlo.y) } else { Rect::new(0.0, 0.0, crop.w, crop.h) };
    let tips = p.held.iter().map(|(_, id, tip)| (id.clone(), to_px(*tip) + vec2(1.0, 1.0) - off)).collect();
    // (The pose's space turned back to the world's, as the scene draws it, in world pixels.)
    let world = Mat4::from_scale(Vec3::splat(l.def.height.max(4.0) / l.height)) * Mat4::from_rotation_y(-ISO_TURN);
    let grips = p.hands.map(|h| to_px(h) + vec2(1.0, 1.0) - off);
    let hands = p.hands.map(|h| world.transform_point3(h));
    let chest = world.transform_point3(p.chest);
    Cell { picture: None, rect: Rect::new(0.0, 0.0, crop.w, crop.h), base, feet, head, tips, hands, grips, chest, drawn, px: PX * s.k, live: None }
}

/// A camera drawing into a picture in its texture's own pixels (y down as sampled).
fn page_camera(rt: &RenderTarget) -> Camera2D {
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, rt.texture.width(), rt.texture.height()));
    cam.zoom.y = -cam.zoom.y;
    cam.render_target = Some(rt.clone());
    cam
}

/// The longest side of a carried prop, in parts of the figure's height.
const ARMFUL: f32 = 0.36;

/// A carried prop's model `p` placed in figure `l`'s pose (posed vertices `body`, grip points of
/// the hands `hands`, the figure's front turn `face`): as large as it stands on the map beside the
/// figure (at most an [`ARMFUL`]), its middle a little above the hands (its bottom no lower than the knees),
/// its back against the front of the chest, its front the figure's front. With its middle.
fn carried_prop(p: &Loaded, l: &Loaded, body: &[Vertex], hands: &[Option<(Vec3, Vec3, Vec3)>; 2], face: Mat4) -> (Mesh, Vec3, Mat4) {
    let world = p.model.pose(None, 0.0);
    let mut points = Vec::new();
    p.model.skin(&world, &mut points);
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (q, _)| (lo.min(*q), hi.max(*q)));
    // Prop units into the figure's: both as large as their definitions draw them on the map, but
    // no side longer than an armful (a crate as large as the figure would hide it).
    let longest = (hi - lo).max_element().max(1e-3);
    let k = (p.ppu / l.ppu).min(ARMFUL * l.height / longest);
    let (size, mid) = ((hi - lo) * k, (lo + hi) / 2.0);
    let front = face.transform_vector3(Vec3::Z);
    // The hands' height (hanging at the sides while walking, a little lower or higher).
    let hand_y = match (hands[0], hands[1]) {
        (Some(a), Some(b)) => (a.0.y + b.0.y) / 2.0,
        (a, b) => a.or(b).map_or(l.height * 0.45, |h| h.0.y),
    };
    let y = (hand_y + l.height * 0.06).max(size.y / 2.0 + l.height * 0.15);
    // The front of the chest: the body's points between the hands and the shoulders (the arms
    // hang below that band, so a swing doesn't push the prop about).
    let band = (hand_y + l.height * 0.08)..(l.height * 0.8);
    let chest = body.iter().filter(|v| band.contains(&v.position.y)).map(|v| v.position.dot(front)).fold(f32::MIN, f32::max);
    let chest = if chest > f32::MIN { chest } else { l.height * 0.12 };
    let centre = front * (chest + size.z / 2.0) + Vec3::Y * y;
    let place = |q: Vec3| centre + face.transform_vector3((q - mid) * k);
    let vertices = points
        .iter()
        .zip(&p.model.vertices)
        .map(|((q, n), v)| {
            let n = face.transform_vector3(*n);
            Vertex { position: place(*q), uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    let bone = Mat4::from_translation(centre) * face * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-mid);
    (Mesh { vertices, indices: p.model.indices.clone(), texture: texture_for(p, &Appearance::default(), None, 1.0) }, centre, bone)
}

/// An item's model as a mesh in the pose: its hold point at `anchor`, its handle along `to_axis`
/// and its front toward `to_front`, `length` model units long; with its far end.
/// With the matrix that places the item's own model so (its bone in a live pose).
fn placed_item_at(spec: &crate::defs::ItemModel, mesh: &ItemMesh, anchor: Vec3, to_axis: Vec3, to_front: Vec3, length: f32) -> (Mesh, Vec3, Mat4) {
    let k = length / mesh.len;
    let rot = hold_rotation(Vec3::from(spec.axis), item_front(spec, mesh), to_axis, to_front);
    let grip = Vec3::from(spec.grip);
    let bone = Mat4::from_translation(anchor) * Mat4::from_quat(rot) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-grip);
    let place = |p: Vec3| anchor + rot * ((p - grip) * k);
    let vertices: Vec<Vertex> = mesh
        .points
        .iter()
        .zip(&mesh.uvs)
        .zip(&mesh.colors)
        .map(|(((p, n), uv), color)| {
            let n = rot * *n;
            Vertex { position: place(*p), uv: *uv, color: *color, normal: vec4(n.x, n.y, n.z, 0.0) }
        })
        .collect();
    let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref(), mesh.glow.as_ref(), mesh.wrap, 0)).clone();
    let far = mesh.points.iter().map(|p| p.0).max_by(|a, b| (*a - grip).length_squared().total_cmp(&(*b - grip).length_squared())).unwrap_or(grip);
    (Mesh { vertices, indices: mesh.indices.clone(), texture: Some(texture) }, place(far), bone)
}

/// How an item's model is turned in its inventory icon (the camera looks along -Z, y up), by how
/// it lies on the ground ([`crate::model::how_it_lies`]): a long thing (a sword, a staff) points
/// up-right like the drawn icons, its wide side to the viewer (a long thing hung from the hand
/// hangs, one strapped on or worn on the back shows its front); a flat thing (a coin, a ring, a
/// book, a folded tunic) shows its face, tipped back a little; anything else (a potion, boots, a
/// bag) stands, turned a little and seen from a little above, like the props on the map.
fn icon_rotation(spec: &crate::defs::ItemModel, mesh: &ItemMesh) -> Quat {
    use crate::model::Lies;
    let pts: Vec<Vec3> = mesh.points.iter().map(|p| p.0).collect();
    let (lies, a, f) = crate::model::how_it_lies(Vec3::from(spec.axis), item_front(spec, mesh), spec.hold, &pts);
    let from_above = |q: Quat, turn: f32, tip: f32| Quat::from_rotation_x(tip.to_radians()) * Quat::from_rotation_y(turn.to_radians()) * q;
    match lies {
        Lies::Long(_) => {
            let diag = vec3(1.0, 1.0, 0.0).normalize();
            let (to_axis, to_front) = match spec.hold {
                HoldStyle::Grip | HoldStyle::Upright => (diag, vec3(-1.0, 1.0, 0.0).normalize()),
                HoldStyle::Hang => (-Vec3::Y, Vec3::Z),
                HoldStyle::Strap | HoldStyle::Back => (Vec3::Y, Vec3::Z),
            };
            hold_rotation(a, f, to_axis, to_front)
        }
        Lies::Flat(up) if up == a => from_above(hold_rotation(a, f, Vec3::Z, -Vec3::Y), 20.0, -35.0),
        // (A long flat thing, a fish or a knife, lies diagonally like a long one.)
        Lies::Flat(up) => {
            let handle = if spec.hold == HoldStyle::Hang { -a } else { a };
            let side = up.cross(a);
            let range = |d: Vec3| pts.iter().map(|p| p.dot(d)).fold(f32::MIN, f32::max) - pts.iter().map(|p| p.dot(d)).fold(f32::MAX, f32::min);
            let to = if range(a) > 1.4 * range(side) { vec3(1.0, 1.0, 0.0).normalize() } else { Vec3::Y };
            from_above(hold_rotation(up, handle, Vec3::Z, to), 20.0, -35.0)
        }
        Lies::Stands => from_above(hold_rotation(a, f, if spec.hold == HoldStyle::Hang { -Vec3::Y } else { Vec3::Y }, Vec3::Z), 30.0, 15.0),
    }
}

/// An item model's front: its own, else the wider side across its handle.
fn item_front(spec: &crate::defs::ItemModel, mesh: &ItemMesh) -> Vec3 {
    if spec.front != [0.0; 3] {
        Vec3::from(spec.front)
    } else {
        Vec3::from(crate::model::auto_front(spec.axis, mesh.cov))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::ClipMap;

    fn loaded() -> Loaded {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let def = ModelDef { clips: vec![ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None }], ..ModelDef::new("m", "models/m.glb") };
        Loaded::of(std::sync::Arc::new(read_one(&def, &[], &|_| Ok(glb.clone())).unwrap()))
    }

    /// Loaded on demand: what the map needs at once, the rest beside the frame; a model asked for
    /// twice is read once, a broken one is said once and stays missing (drawn as nothing, never
    /// an error); every answer is the one a model loaded at once gives.
    #[test]
    fn models_on_demand_are_read_once_and_a_broken_one_is_said_once() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        for id in ["a", "broken", "c", "d"] {
            db.models.push(ModelDef { clips: vec![ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None }], ..ModelDef::new(id, &format!("models/{id}.glb")) });
        }
        db.reindex();
        let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let (r, bytes) = (reads.clone(), glb.clone());
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            r.lock().unwrap().push(p.to_string());
            if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(bytes.clone()) }
        });
        let at_once = Models::load(&db, &|p: &str| if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(glb.clone()) });
        let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[Need::Model("a".into())]);
        assert_eq!(reads.lock().unwrap().first().map(String::as_str), Some("models/a.glb"), "the map's needs are read first");
        for _ in 0..2 {
            assert!(m.has("a") && m.has("c") && m.has("d"));
            assert!(!m.has("broken"));
            assert_eq!(m.frame_size("c"), at_once.frame_size("c"));
            assert_eq!(m.cycle_seconds("d", "walk"), at_once.cycle_seconds("d", "walk"));
        }
        let start = std::time::Instant::now();
        while m.loading() > 0 && start.elapsed().as_secs() < 30 {
            std::thread::yield_now();
        }
        m.begin_frame();
        let reads = reads.lock().unwrap().clone();
        for id in ["a", "broken", "c", "d"] {
            assert_eq!(reads.iter().filter(|p| **p == format!("models/{id}.glb")).count(), 1, "{id} read once: {reads:?}");
        }
        let said = m.later_errors();
        assert_eq!(said.iter().filter(|e| e.starts_with("model broken:")).count(), 1, "{said:?}");
        assert_eq!(at_once.errors.iter().filter(|e| e.starts_with("model broken:")).count(), 1);
    }

    /// The editor's models: only what is asked for is read (nothing beside the frame for
    /// nothing), a failure is told by the model's id, an edited definition of a model not loaded
    /// yet is what it loads with, and every model can be checked without keeping it.
    #[test]
    fn models_loaded_when_asked_read_only_that_and_follow_edits() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        for id in ["a", "broken", "c", "d"] {
            db.models.push(ModelDef { height: 40.0, ..ModelDef::new(id, &format!("models/{id}.glb")) });
        }
        db.reindex();
        let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let (r, bytes) = (reads.clone(), glb.clone());
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            r.lock().unwrap().push(p.to_string());
            if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(bytes.clone()) }
        });
        let mut m = Models::on_demand(&db, read, std::sync::Arc::new(|_| None));
        let read_now = || reads.lock().unwrap().clone();
        assert!(read_now().is_empty() && m.loading() == 0, "nothing read for nothing: {:?}", read_now());
        assert_eq!(m.loaded_count(), 1, "the mannequin only");
        // Asked for: that one, nothing beside the frame afterwards.
        m.need(&[Need::Model("a".into())]);
        assert!(m.is_loaded("a") && m.loading() == 0);
        assert_eq!(read_now(), ["models/a.glb"]);
        // A failure: said by its id; none for one that loaded or wasn't asked for.
        assert!(!m.has("broken"));
        assert!(m.error_of("broken").is_some_and(|e| e.starts_with("model broken:")), "{:?}", m.later_errors());
        assert_eq!((m.error_of("a"), m.error_of("c")), (None, None));
        // An edit of one not loaded yet: taken, and it loads as edited.
        let taller = ModelDef { height: 80.0, ..db.model("c").unwrap().clone() };
        assert!(m.set_def(&taller), "taken without reading anything");
        assert!(!read_now().contains(&"models/c.glb".to_string()));
        assert_eq!(m.def("c").map(|d| d.height), Some(80.0));
        // One loaded takes an edit in place, another file is read again (false: reload).
        assert!(m.set_def(&ModelDef { height: 60.0, ..taller.clone() }));
        assert_eq!(m.def("c").map(|d| d.height), Some(60.0));
        assert!(!m.set_def(&ModelDef { file: "models/d.glb".into(), ..taller }));
        assert_eq!(m.loaded_needs(), [Need::Model("a".into()), Need::Model("c".into())]);
        // Every model checked: read once more each, the broken one told, none of them kept.
        let held = m.loaded_count();
        let reader = |p: &str| if p.contains("broken") { Ok(b"not a model".to_vec()) } else { Ok(glb.clone()) };
        let failed = Models::check_all(&db, &reader, &|_| None, 2);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].starts_with("model broken:"), "{failed:?}");
        assert_eq!(m.loaded_count(), held);
    }

    /// A definition edited while its model is being read beside the frame: the model arrives
    /// as edited.
    #[test]
    fn a_model_edited_while_it_was_read_arrives_as_edited() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        db.models.push(ModelDef { height: 40.0, ..ModelDef::new("slow", "models/slow.glb") });
        db.reindex();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let (began_tx, began_rx) = std::sync::mpsc::channel::<()>();
        let (go, began) = (std::sync::Mutex::new(go_rx), std::sync::Mutex::new(began_tx));
        let read: Reader = std::sync::Arc::new(move |_: &str| {
            // (Read with the definition as it was, held until the test has edited it.)
            let _ = began.lock().unwrap().send(());
            let _ = go.lock().unwrap().recv_timeout(std::time::Duration::from_secs(20));
            Ok(glb.clone())
        });
        let mut m = Models::on_demand(&db, read, std::sync::Arc::new(|_| None));
        m.need_beside(&[Need::Model("slow".into())], 1);
        began_rx.recv_timeout(std::time::Duration::from_secs(20)).expect("a worker reads it");
        let start = std::time::Instant::now();
        assert!(m.set_def(&ModelDef { height: 90.0, ..db.model("slow").unwrap().clone() }));
        go_tx.send(()).unwrap();
        while m.loading() > 0 && start.elapsed().as_secs() < 20 {
            std::thread::yield_now();
        }
        m.begin_frame();
        assert!(m.is_loaded("slow"));
        assert_eq!(m.def("slow").map(|d| d.height), Some(90.0), "the edit made while it was read");
    }

    /// Above the budget, entering a map lets go of the models neither it nor the map before
    /// needs; the map before keeps its own, one let go of is read again when a map asks for it,
    /// and nothing more is loaded beside the frame. Below it nothing goes.
    #[test]
    fn models_only_a_left_map_needed_are_let_go_and_come_back() {
        use crate::defs::{ItemDef, ItemModel};
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        for id in ["inn", "forest", "cave", "rest"] {
            db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
        }
        db.items.push(ItemDef { model: Some(ItemModel::new("models/sword.glb")), ..ItemDef::fresh("sword") });
        db.reindex();
        let reads = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let r = reads.clone();
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            r.lock().unwrap().push(p.to_string());
            Ok(glb.clone())
        });
        let model = |s: &str| Need::Model(s.into());
        let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("inn"), Need::Item("models/sword.glb".into())]);
        m.need(&[model("forest"), model("cave"), model("rest")]);
        let all = ["inn", "forest", "cave", "rest"];
        assert!(all.iter().all(|id| m.is_loaded(id)) && m.item_is_loaded("models/sword.glb"));
        // Below the budget: everything stays.
        assert_eq!(m.let_go(&db, &[model("inn")]), None);
        assert!(all.iter().all(|id| m.is_loaded(id)));
        // Above it (none at all here): the forest entered after the inn keeps both maps' models.
        m.set_let_go_above(0.0);
        let gone = m.let_go(&db, &[model("forest")]).expect("something was let go");
        assert_eq!((gone.models, gone.items), (2, 1), "the cave, the rest and the sword: {gone:?}");
        assert!(gone.mb > 0.0 && gone.kept_mb > 0.0, "{gone:?}");
        assert!(m.is_loaded("inn") && m.is_loaded("forest") && !m.is_loaded("cave") && !m.is_loaded("rest") && !m.item_is_loaded("models/sword.glb"));
        assert_eq!(m.loading(), 0, "nothing waits to be loaded beside the frame");
        // The cave entered: read again; the inn (two maps ago) goes, the forest stays.
        let before = reads.lock().unwrap().len();
        m.need(&[model("cave")]);
        assert_eq!(reads.lock().unwrap().len(), before + 1, "the cave read again");
        m.let_go(&db, &[model("cave")]);
        assert!(m.is_loaded("cave") && m.is_loaded("forest") && !m.is_loaded("inn"));
        // Asked for by anything else: read then.
        assert!(m.has("rest") && m.is_loaded("rest"));
    }

    /// Models sharing one texture file that are let go together: what went and what stays add
    /// up to what was held (a shared picture is counted by its share, which grows for those still
    /// held as the others go: subtracting model by model once went below nothing and panicked).
    #[test]
    fn models_sharing_a_texture_are_let_go_with_a_right_count() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, 1024, 1024);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&vec![77u8; 1024 * 1024 * 4]).unwrap();
        }
        let ids = ["a", "b", "c", "d", "e", "f"];
        let mut db = Database::default();
        for id in ids {
            db.models.push(ModelDef { texture: "models/textures/let_go_count.png".into(), ..ModelDef::new(id, &format!("models/{id}.glb")) });
        }
        db.reindex();
        let read: Reader = std::sync::Arc::new(move |p: &str| Ok(if p.ends_with(".png") { png.clone() } else { glb.clone() }));
        let model = |s: &str| Need::Model(s.into());
        let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
        m.need(&ids[1..].iter().map(|id| model(id)).collect::<Vec<_>>());
        assert!(ids.iter().all(|id| m.is_loaded(id)));
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        // (Far bigger than the six meshes together, so the shares decide the count.)
        let picture = 1024 * 1024 * 4;
        let held = m.held_bytes();
        assert!(held > picture && held < 2 * picture, "the picture is held once for the six: {held}");
        assert_eq!(m.let_go(&db, &[model("a")]), None, "below the budget");
        m.set_let_go_above(0.0);
        let gone = m.let_go(&db, &[model("a")]).expect("five were let go");
        assert_eq!((gone.models, gone.items), (5, 0), "{gone:?}");
        let kept = m.held_bytes();
        assert!(kept > picture, "the one still held holds the whole picture now: {kept}");
        assert!((gone.kept_mb - mb(kept)).abs() < 1e-9 && (gone.mb - mb(held - kept)).abs() < 1e-9 && gone.mb > 0.0, "{gone:?} of {held}, {kept} kept");
    }

    /// The game lets go of a model's picture once its texture is on the card when nothing will read
    /// it again: a model without colour features (one texture for every look and body); one with
    /// colour features keeps it (a look may recolour it any time), and so does every model where
    /// the pictures are shared with an editor. A picture several models share goes with the last
    /// of them; a model let go of and needed again has its picture and its texture again; what is
    /// held is counted as it is. Skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn the_game_lets_go_of_a_picture_nothing_reads_again() {
        let done = std::thread::spawn(|| {
            if let Err(e) = gfx::init_headless(64, 64) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
            let png = |side: u32, grey: u8| {
                let mut png = Vec::new();
                {
                    let mut e = png::Encoder::new(&mut png, side, side);
                    e.set_color(png::ColorType::Rgba);
                    e.set_depth(png::BitDepth::Eight);
                    e.write_header().unwrap().write_image_data(&[grey, grey, grey, 255].repeat((side * side) as usize)).unwrap();
                }
                png
            };
            // (Pictures of their own in this test: another test's of the same bytes would be shared.)
            let (alone, haired, shared) = (png(256, 31), png(256, 33), png(128, 47));
            let hair = crate::defs::ColorFeature { name: "hair".into(), shades: vec![[33, 33, 33]], colors: vec![], default: None, mask: String::new() };
            let mut db = Database::default();
            db.models.push(ModelDef { texture: "t/alone.png".into(), ..ModelDef::new("plain", "models/plain.glb") });
            db.models.push(ModelDef { texture: "t/haired.png".into(), features: vec![hair], ..ModelDef::new("haired", "models/haired.glb") });
            db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("one", "models/one.glb") });
            db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("two", "models/two.glb") });
            db.models.push(ModelDef { texture: "t/shared.png".into(), ..ModelDef::new("body", "models/body.glb") });
            db.reindex();
            let read: Reader = std::sync::Arc::new(move |p: &str| {
                Ok(match p {
                    "t/alone.png" => alone.clone(),
                    "t/haired.png" => haired.clone(),
                    "t/shared.png" => shared.clone(),
                    _ => glb.clone(),
                })
            });
            let all: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
            // (Held here while they load side by side: two threads meeting at a new picture would
            // each decode their own.)
            let once = shared_texture(&read("t/shared.png").unwrap()).unwrap();
            let mut m = Models::lazy(&db, read.clone(), std::sync::Arc::new(|_| None), &all);
            assert!(["one", "two", "body"].iter().all(|id| std::sync::Arc::ptr_eq(&m.texture_image(id).unwrap(), &once)));
            drop(once);
            assert!(m.lets_go_of_pictures, "the game's models, not shared with an editor");
            let picture = |m: &Models, id: &str| m.texture_image(id).map(|i| (i.width, i.height));

            // Without colour features: the picture goes with its texture made, which every look and
            // body then gets.
            assert_eq!(picture(&m, "plain"), Some((256, 256)));
            let before = m.held_bytes();
            let t = m.still_texture("plain").expect("its texture");
            assert_eq!(picture(&m, "plain"), None, "nothing reads it again");
            assert!(before - m.held_bytes() >= 256 * 256 * 4, "counted no more: {before} {}", m.held_bytes());
            let look = Appearance { model: "plain".into(), colors: [("hair".to_string(), [200, 10, 10])].into_iter().collect(), ..Default::default() };
            let l = m.get("plain").unwrap();
            assert!(texture_for(l, &look, None, 1.0) == Some(t.clone()) && texture_for(l, &look, Some(&m.get("body").unwrap().def), 1.0) == Some(t.clone()));
            assert!(texture_job(l, &look, None, 1.0).is_none() && m.still_job("plain").is_some_and(|j| j.picture.is_none()));
            assert_eq!(l.textures.borrow().len(), 1);
            // On the card as gfx counts it: every mipmap level.
            let gpu = |m: &Models| m.held().split(' ').find_map(|f| f.strip_prefix("gpu_mb=")).unwrap().parse::<f64>().unwrap();
            assert!(t.bytes() > 256 * 256 * 4 && gpu(&m) >= t.bytes() as f64 / (1024.0 * 1024.0) - 0.5);

            // With colour features: kept, whatever was made of it.
            m.still_texture("haired").expect("its texture");
            let red = Appearance { model: "haired".into(), ..look.clone() };
            let recoloured = texture_for(m.get("haired").unwrap(), &red, None, 1.0).expect("in a look's colours");
            assert!(recoloured != m.still_texture("haired").unwrap());
            assert_eq!(picture(&m, "haired"), Some((256, 256)), "a look may recolour it later");

            // A picture three models share goes with the last of them.
            let held = std::sync::Arc::downgrade(&m.texture_image("body").unwrap());
            for id in ["one", "two"] {
                m.still_texture(id).expect("its texture");
                assert!(held.upgrade().is_some(), "the body still holds it after {id}");
            }
            // (Worn as a piece: on another body, its one texture.)
            texture_for(m.get("body").unwrap(), &Appearance { model: "body".into(), ..Default::default() }, Some(&m.get("plain").unwrap().def), 1.0).expect("worn");
            assert!(held.upgrade().is_none(), "no one holds the shared picture any more");

            // Let go of and needed again: read again, its picture with it, and drawn again.
            m.set_let_go_above(0.0);
            assert!(m.let_go(&db, &[Need::Model("haired".into())]).is_some_and(|g| g.models >= 4));
            assert!(!m.is_loaded("plain"));
            m.need(&[Need::Model("plain".into())]);
            assert_eq!(picture(&m, "plain"), Some((256, 256)), "read again with its picture");
            assert!(m.still_texture("plain").is_some() && picture(&m, "plain").is_none());

            // Shared with an editor (its play-test): nothing goes.
            let kept = Models::lazy_with(&db, read, std::sync::Arc::new(|_| None), &all, false, true);
            for id in ["plain", "one", "two", "body"] {
                kept.still_texture(id).expect("its texture");
                assert!(picture(&kept, id).is_some(), "{id} kept");
            }
        });
        done.join().unwrap();
    }

    /// The game's buildings are built when a map that shows them is needed, not at the start; each
    /// is exactly the model building them all at once makes (the editor's), also two houses that
    /// join whichever is asked for first; let go of and needed again, it is built again; the sheets
    /// read for them are let go of once those asked for are all in.
    #[test]
    fn buildings_are_built_when_a_map_needs_them_as_they_are_built_at_once() {
        use crate::defs::{BuildingShape, Join, PropDef, Ridge, TextureDef, TextureRef};
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, 64, 64);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            let bytes: Vec<u8> = (0..64 * 64).flat_map(|i: u32| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, (i * 7 % 251) as u8, 255]).collect();
            e.write_header().unwrap().write_image_data(&bytes).unwrap();
        }
        let mut db = Database::default();
        db.textures.push(TextureDef { id: "walls".into(), image: "textures/walls.png".into(), ..Default::default() });
        let shape = |joins: Vec<Join>, ridge: Ridge| BuildingShape { wall: TextureRef::new("walls", 0), roof_picture: TextureRef::new("walls", 1), gable: TextureRef::new("walls", 2), joins, ridge, ..Default::default() };
        let prop = |id: &str, shape: BuildingShape, hitbox: [f32; 2]| PropDef { building: Some(shape), hitbox, ..PropDef::fresh(id) };
        // A hall and a wing south of its east end (their roofs run into each other), a cottage alone.
        db.props.push(prop("hall", shape(vec![Join { prop: "wing".into(), at: [96.0, 160.0] }], Ridge::Auto), [224.0, 160.0]));
        db.props.push(prop("wing", shape(vec![Join { prop: "hall".into(), at: [-96.0, -160.0] }], Ridge::NorthSouth), [128.0, 160.0]));
        db.props.push(prop("cottage", shape(Vec::new(), Ridge::Auto), [96.0, 96.0]));
        db.reindex();
        let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let r = reads.clone();
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if p == "textures/walls.png" {
                Ok(png.clone())
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::NotFound, p))
            }
        });
        let at_once = Models::load(&db, &|p| read(p));
        let [hall, wing, cottage] = ["hall", "wing", "cottage"].map(crate::building::model_id);
        let same = |m: &Models, id: &str| {
            let (a, b) = (m.get(id).expect("built"), at_once.get(id).expect("built at once"));
            assert!(a.model.vertices == b.model.vertices && a.model.indices == b.model.indices && a.model.parts == b.model.parts, "{id}: its mesh");
            assert!(a.def.height == b.def.height && a.def.stand == b.def.stand && a.def.name == b.def.name, "{id}: its size");
            let (pa, pb) = (a.image().expect("its picture"), b.image().expect("its picture"));
            assert!((pa.width, pa.height) == (pb.width, pb.height) && pa.bytes == pb.bytes, "{id}: its picture");
            let (la, lb) = (a.levels.borrow(), b.levels.borrow());
            let levels = |l: &Levels| l.colour.iter().chain(&l.glow).map(|i| (i.width, i.height, i.bytes.clone())).collect::<Vec<_>>();
            assert!(la.as_ref().map(levels) == lb.as_ref().map(levels) && la.is_some(), "{id}: its texture's levels");
        };
        let need = |id: &str| Need::Model(id.to_string());
        reads.store(0, std::sync::atomic::Ordering::SeqCst);
        let mut m = Models::lazy(&db, read.clone(), std::sync::Arc::new(|_| None), &[]);
        assert!(m.lets_go_of_pictures);
        assert!([&hall, &wing, &cottage].iter().all(|id| !m.is_loaded(id)), "nothing built before a map shows it");
        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 0, "no sheet read for them");
        // The wing first, then the hall beside the frame: each as built at once, joined.
        m.need(&[need(&wing)]);
        assert!(m.is_loaded(&wing) && !m.is_loaded(&hall) && !m.is_loaded(&cottage));
        same(&m, &wing);
        m.need_beside(&[need(&hall)], 2);
        for _ in 0..3000 {
            m.begin_frame();
            if m.all_loaded(&[need(&hall)]) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(m.is_loaded(&hall) && !m.is_loaded(&cottage));
        same(&m, &hall);
        let kit = m.buildings.clone().unwrap();
        assert!(lock(&kit.sheets).is_empty() && lock(&kit.cuts).is_empty() && m.building_waits.borrow().is_empty(), "the sheets read for them let go of");
        // Counted as any model is.
        assert!(m.held().starts_with("models=3 ") && m.held_bytes() > 0, "{}", m.held());
        // Let go of with a map left, built again when needed again; asked for by anything else, built then.
        m.set_let_go_above(0.0);
        let gone = m.let_go(&db, &[]).expect("let go of");
        assert!(gone.models >= 2 && !m.is_loaded(&hall) && !m.is_loaded(&wing), "{gone:?}");
        m.need(&[need(&hall)]);
        same(&m, &hall);
        assert!(m.has(&cottage));
        same(&m, &cottage);
        // The hall first this time, the first map's: built at the start, the wing the same after it.
        let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[need(&hall)]);
        assert!(m.is_loaded(&hall) && !m.is_loaded(&wing));
        same(&m, &hall);
        m.need(&[need(&wing)]);
        same(&m, &wing);
    }

    /// Models the workers had finished before a map's leftovers are let go (at the start: while
    /// the sheets and sounds were read) are let go with them, not put in their places by the
    /// next frame.
    #[test]
    fn models_a_worker_had_finished_are_let_go_too() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let ids = ["a", "b", "c", "d"];
        let mut db = Database::default();
        for id in ids {
            db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
        }
        db.reindex();
        let read: Reader = std::sync::Arc::new(move |_: &str| Ok(glb.clone()));
        let model = |s: &str| Need::Model(s.into());
        let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
        // The three others are made beside the frame and wait to be taken.
        let loader = m.loader.as_ref().unwrap();
        loader.work_for(30.0);
        for _ in 0..3000 {
            if loader.pending() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(loader.pending(), 0);
        assert!(m.is_loaded("a") && !m.is_loaded("b"), "waiting, not in their places yet");
        m.set_let_go_above(0.0);
        let gone = m.let_go(&db, &[model("a"), model("b")]).expect("two were let go");
        assert_eq!((gone.models, gone.items), (2, 0), "{gone:?}");
        m.begin_frame();
        assert_eq!(ids.map(|id| m.is_loaded(id)), [true, true, false, false], "what is shown stays, nothing arrives afterwards");
    }

    /// Loading the rest beside the frame stops once the models hold more than the budget, before
    /// any map is entered again; what a map about to be entered asked for still comes.
    #[test]
    fn loading_beside_the_frame_stops_past_the_budget() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let ids = ["a", "b", "c", "d", "e"];
        let mut db = Database::default();
        for id in ids {
            db.models.push(ModelDef::new(id, &format!("models/{id}.glb")));
        }
        db.reindex();
        // (The rest slow to read: still waiting when the first of them arrives.)
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            if ["models/b.glb", "models/c.glb", "models/d.glb"].contains(&p) {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            Ok(glb.clone())
        });
        let model = |s: &str| Need::Model(s.into());
        let mut m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[model("a")]);
        m.set_let_go_above(0.0);
        m.need_beside(&[model("e")], 1);
        for _ in 0..3000 {
            m.begin_frame();
            if m.is_loaded("e") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(m.rest_stopped.get());
        for _ in 0..3000 {
            m.begin_frame();
            if m.loading() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        m.begin_frame();
        assert!(m.is_loaded("a") && m.is_loaded("e"), "the first map's and what the next one asked for");
        assert!(!m.is_loaded("d"), "the rest no longer loaded beside the frame");
    }

    /// Items lying on the ground, made from the example's kit models (no graphics device needed
    /// to make them): a sword long and low, a potion standing, a coin pile at least
    /// `LYING_MIN` across; an item without a loaded model isn't drawn in 3D.
    #[test]
    fn items_on_the_ground_are_still_models_lying_as_their_shape_says() {
        use crate::defs::{ItemDef, ItemModel};
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example_project/");
        let item = |id: &str, file: &str, size: f32, grip: [f32; 3], axis: [f32; 3], front: [f32; 3]| ItemDef {
            model: Some(ItemModel { file: file.into(), grip, axis, size, front, hold: HoldStyle::Grip }),
            ..ItemDef::fresh(id)
        };
        let mut db = Database::default();
        db.items.push(item("sword", "models/sword.glb", 24.0, [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
        db.items.push(item("potion", "models/item_potion_healing.glb", 6.5, [0.0, 6.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
        db.items.push(item("coin", "models/item_coins_gold.glb", 5.0, [3.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
        db.items.push(item("lost", "models/nowhere.glb", 5.0, [0.0; 3], [0.0, 1.0, 0.0], [0.0; 3]));
        db.reindex();
        let m = Models::load(&db, &|p| std::fs::read(format!("{root}{p}")));
        let [sword, potion, coin] = ["sword", "potion", "coin"].map(|id| m.lying_size(&db, id, Facing::Down).expect(id));
        // Long and low (a quarter longer than in the hand: about 30 px).
        assert!(sword.0.w.max(sword.0.h) > 24.0 && sword.1 <= 4.0, "{sword:?}");
        // Standing: taller than it is wide.
        assert!(potion.1 > potion.0.w.max(potion.0.h) * 0.8 && potion.1 >= 8.0, "{potion:?}");
        // Small things are at least LYING_MIN across, and low.
        assert!(coin.0.w.max(coin.0.h) >= LYING_MIN * 0.7 && coin.1 <= 4.0, "{coin:?}");
        assert!(!m.lies_in_3d(&db, "lost") && m.lying_size(&db, "lost", Facing::Down).is_none());
    }

    #[test]
    fn a_long_body_is_pictured_from_the_side() {
        // The fixture is a thin upright bar: pictured from the front, like a person.
        let mut l = loaded();
        assert!(!l.long);
        // Laid along z it is a body long from nose to tail.
        for v in l.model.vertices.iter_mut() {
            v.pos = vec3(v.pos.x, v.pos.z, v.pos.y);
        }
        assert!(long_body(&l.model));
    }

    #[test]
    fn a_looks_size_is_a_percentage_and_optional_in_files() {
        let old: Appearance = ron::from_str(r#"(model: "hero", body: "")"#).unwrap();
        assert_eq!((old.size, old.scale()), (0, 1.0));
        assert!(!ron::to_string(&old).unwrap().contains("size"));
        let big = Appearance { size: 115, ..old.clone() };
        assert!((big.scale() - 1.15).abs() < 1e-6);
        assert_eq!(ron::from_str::<Appearance>(&ron::to_string(&big).unwrap()).unwrap().size, 115);
        // Out of range sizes are kept sane.
        assert_eq!(Appearance { size: 5, ..old }.scale(), 0.25);
    }

    #[test]
    fn a_feature_without_a_chosen_colour_takes_its_default() {
        use crate::defs::ColorFeature;
        let skin = ColorFeature { name: "skin".into(), shades: vec![[195, 152, 90]], colors: vec![], default: Some([194, 152, 120]), mask: String::new() };
        let hair = ColorFeature { name: "hair".into(), shades: vec![[249, 187, 47]], colors: vec![], default: None, mask: String::new() };
        let def = ModelDef { features: vec![skin, hair], ..ModelDef::new("m", "models/m.glb") };
        // No colours chosen: the skin takes its default, the hair stays as drawn.
        let none = Appearance::default();
        assert_eq!(feature_colors(&def, &none, None), vec![(&[[195u8, 152, 90]][..], [194, 152, 120])]);
        // A chosen colour wins over the default.
        let mut look = Appearance::default();
        look.colors.insert("skin".into(), [90, 58, 36]);
        look.colors.insert("hair".into(), [30, 22, 18]);
        assert_eq!(feature_colors(&def, &look, None), vec![(&[[195u8, 152, 90]][..], [90, 58, 36]), (&[[249u8, 187, 47]][..], [30, 22, 18])]);
        // Files without the field load (None), and None isn't written.
        let f: ColorFeature = ron::from_str(r#"(name: "skin", shades: [(1, 2, 3)])"#).unwrap();
        assert_eq!(f.default, None);
        assert!(!ron::to_string(&f).unwrap().contains("default"));
    }

    fn piece(id: &str, slot: &str, style: &str, fits: &[&str], hides: &[&str]) -> ModelDef {
        let part = crate::defs::ModelPart { slot: slot.into(), style: style.into(), fits: fits.iter().map(|s| s.to_string()).collect(), hides: hides.iter().map(|s| s.to_string()).collect(), offer: false };
        ModelDef { part: Some(part), ..ModelDef::new(id, &format!("models/{id}.glb")) }
    }

    #[test]
    fn a_figure_wears_its_bodys_pieces_then_its_choices_then_its_equipment() {
        let mut db = Database::default();
        db.models.push(ModelDef { parts: vec!["clothes_m".into(), "hair_short".into()], ..ModelDef::new("hero", "models/hero.glb") });
        db.models.push(ModelDef { parts: vec!["clothes_d".into()], ..ModelDef::new("dwarf", "models/dwarf.glb") });
        db.models.push(piece("clothes_m", "outfit", "clothes", &["hero"], &[]));
        db.models.push(piece("clothes_d", "outfit", "clothes", &["dwarf"], &[]));
        db.models.push(piece("plate_m", "outfit", "plate_armor", &["hero"], &[]));
        db.models.push(piece("plate_d", "outfit", "plate_armor", &["dwarf"], &[]));
        db.models.push(piece("hair_short", "hair", "hair_short", &["hero", "dwarf"], &[]));
        db.models.push(piece("hair_long", "hair", "hair_long", &["hero", "dwarf"], &[]));
        db.models.push(piece("helmet", "headwear", "helmet", &["hero", "dwarf"], &["hair"]));
        db.items.push(crate::defs::ItemDef { wear: "plate_armor".into(), ..crate::defs::ItemDef::fresh("plate") });
        db.items.push(crate::defs::ItemDef { wear: "helmet".into(), ..crate::defs::ItemDef::fresh("helm") });
        db.reindex();
        let (plain, none) = (Appearance { model: "hero".into(), ..Default::default() }, Gear::default());
        assert_eq!(parts_of(&db, "hero", &plain, &none), ["hair_short", "clothes_m"]);
        // A look's choice by style or by id replaces the body's piece; "-" takes it off.
        let mut look = plain.clone();
        look.parts.insert("hair".into(), "hair_long".into());
        assert_eq!(parts_of(&db, "hero", &look, &none), ["hair_long", "clothes_m"]);
        look.parts.insert("hair".into(), crate::defs::NO_PART.into());
        assert_eq!(parts_of(&db, "hero", &look, &none), ["clothes_m"]);
        // Worn armour shows as the body's own piece of the item's style; a helmet hides the hair.
        let armoured = Gear { worn: vec!["plate".into()], ..Default::default() };
        assert_eq!(parts_of(&db, "hero", &plain, &armoured), ["hair_short", "plate_m"]);
        assert_eq!(parts_of(&db, "dwarf", &Appearance { model: "dwarf".into(), ..Default::default() }, &armoured), ["plate_d"]);
        let helmed = Gear { worn: vec!["plate".into(), "helm".into()], ..Default::default() };
        assert_eq!(parts_of(&db, "hero", &plain, &helmed), ["helmet", "plate_m"]);
        // Another body's piece named by id: this body's piece of that style.
        let mut borrowed = Appearance { model: "dwarf".into(), ..Default::default() };
        borrowed.parts.insert("outfit".into(), "plate_m".into());
        assert_eq!(parts_of(&db, "dwarf", &borrowed, &none), ["plate_d"]);
        // A model without pieces and nothing worn: nothing to look up.
        assert!(parts_of(&db, "helmet", &plain, &none).is_empty());
    }

    #[test]
    fn a_figure_on_furniture_wears_what_it_wears_standing_and_in_bed_its_clothes() {
        use crate::defs::{Armor, EquipSlot, ItemDef, ItemModel, Pose, Weapon};
        let mut db = Database::default();
        db.models.push(ModelDef { parts: vec!["clothes_m".into(), "hair_short".into()], ..ModelDef::new("hero", "models/hero.glb") });
        db.models.push(piece("clothes_m", "outfit", "clothes", &["hero"], &[]));
        db.models.push(piece("robe_m", "outfit", "robe", &["hero"], &[]));
        db.models.push(piece("plate_m", "outfit", "plate_armor", &["hero"], &[]));
        db.models.push(piece("hair_short", "hair", "hair_short", &["hero"], &[]));
        db.models.push(piece("hair_long", "hair", "hair_long", &["hero"], &[]));
        db.models.push(piece("cloak_m", "cloak", "cloak", &["hero"], &[]));
        db.models.push(piece("helmet_m", "headwear", "helmet", &["hero"], &["hair"]));
        let worn = |id: &str, wear: &str, slot: EquipSlot| ItemDef { wear: wear.into(), armor: Some(Armor::clothing(slot)), ..ItemDef::fresh(id) };
        db.items.push(worn("plate", "plate_armor", EquipSlot::Body));
        db.items.push(worn("cloak", "cloak", EquipSlot::Cloak));
        db.items.push(worn("helm", "helmet", EquipSlot::Head));
        db.items.push(worn("robe", "robe", EquipSlot::Clothing));
        let armed = |id: &str, long: bool| ItemDef { weapon: Some(Weapon { long, ..Weapon::melee("1d4") }), model: Some(ItemModel::new("models/w.glb")), ..ItemDef::fresh(id) };
        db.items.push(armed("sword", false));
        db.items.push(armed("spear", true));
        db.reindex();
        let mut look = Appearance { model: "hero".into(), ..Default::default() };
        look.parts.insert("hair".into(), "hair_long".into());
        let standing = Gear { weapon: Some("sword".into()), offhand: Some("spear".into()), back: Some("pack".into()), carrying: "crate".into(), ready: true, worn: vec!["plate".into(), "cloak".into()], lying: false, swing: None, melee: false };
        let shown = parts_of(&db, "hero", &look, &standing);
        assert_eq!(shown, ["cloak_m", "hair_long", "plate_m"]);
        // Sitting: the same pieces as standing (not the body's plain clothes).
        for pose in [Pose::Sit, Pose::Stand] {
            assert_eq!(parts_of(&db, "hero", &look, &standing.on_furniture(&db, pose)), shown, "{pose:?}");
        }
        // Seated: the sword at the hip and the backpack; nothing in the hands.
        let sit = standing.on_furniture(&db, Pose::Sit);
        assert_eq!((sit.weapon.as_deref(), sit.offhand.as_deref(), sit.back.as_deref(), sit.carrying.as_str(), sit.ready), (Some("sword"), None, Some("pack"), "", false));
        // In bed: no armour, cloak, helmet or weapon; the body's own clothes, the look's hair.
        let bed = standing.on_furniture(&db, Pose::Lie);
        assert_eq!(bed, Gear { lying: true, ..Gear::default() });
        assert_eq!(parts_of(&db, "hero", &look, &bed), ["hair_long", "clothes_m"]);
        // Clothes worn as an item stay on; armour chosen by the look comes off as worn armour does.
        let robed = Gear { worn: vec!["robe".into(), "plate".into(), "helm".into()], ..Gear::default() };
        assert_eq!(parts_of(&db, "hero", &look, &robed), ["helmet_m", "plate_m"]);
        assert_eq!(parts_of(&db, "hero", &look, &robed.on_furniture(&db, Pose::Lie)), ["hair_long", "robe_m"]);
        let mut guard = look.clone();
        guard.parts.insert("outfit".into(), "plate_armor".into());
        guard.parts.insert("headwear".into(), "helmet".into());
        assert_eq!(parts_of(&db, "hero", &guard, &Gear::default()), ["helmet_m", "plate_m"]);
        assert_eq!(parts_of(&db, "hero", &guard, &Gear::default().on_furniture(&db, Pose::Lie)), ["hair_long", "clothes_m"]);
    }

    /// A masked colour feature tints only the masked texels, each channel by the chosen colour over
    /// the masked part's mean, so a texel twice as bright as the mean stays twice as bright; a piece
    /// takes the body's default through its mask.
    #[test]
    fn a_masked_feature_tints_its_texels_and_keeps_their_shading() {
        // Two skin texels (mean 100 grey), one painted cloth texel left out by the mask.
        let mut px = vec![50, 50, 50, 255, 150, 150, 150, 255, 10, 200, 30, 255];
        let masks = [FeatureMask { name: "skin".into(), mask: vec![255, 255, 0].into(), mean: [100.0, 100.0, 100.0] }];
        tint_masked(&mut px, &masks, &[("skin", [200, 100, 50])]);
        assert_eq!(px, vec![100, 50, 25, 255, 255, 150, 75, 255, 10, 200, 30, 255]);
        // Half masked: halfway between the painted and the tinted colour.
        let mut half = vec![100, 100, 100, 255];
        tint_masked(&mut half, &[FeatureMask { name: "skin".into(), mask: vec![128].into(), mean: [100.0, 100.0, 100.0] }], &[("skin", [200, 100, 0])]);
        assert_eq!(half, vec![150, 100, 50, 255]);
        // Through the mask, not as shades; a piece takes the body's default first.
        let skin = |default| crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default, mask: "models/m_skin.png".into() };
        let body = ModelDef { features: vec![skin(Some([90, 58, 36]))], ..ModelDef::new("body", "models/body.glb") };
        let piece = ModelDef { features: vec![skin(None)], ..ModelDef::new("arms", "models/arms.glb") };
        let look = Appearance::default();
        assert!(feature_colors(&piece, &look, Some(&body)).is_empty());
        assert_eq!(masked_colors(&piece, &look, Some(&body)), vec![("skin", [90, 58, 36])]);
        assert!(masked_colors(&piece, &look, None).is_empty());
    }

    /// A texture made ready on the loading thread is the one a first drawing makes: the masked
    /// colour features tinted too (else a look showed the art's colours where its texture was made
    /// ahead and its own where it was made when drawn: a visitor wore other clothes than at home).
    #[test]
    fn a_texture_job_tints_the_masked_features_as_a_drawing_does() {
        let mut core = (*loaded().core).clone();
        let skin = crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default: Some([200, 100, 50]), mask: "models/m_skin.png".into() };
        core.def.features = vec![skin];
        core.texture = Some(std::sync::Arc::new(Image { bytes: vec![100, 100, 100, 255, 10, 200, 30, 255], width: 2, height: 1 }));
        core.masks = vec![FeatureMask { name: "skin".into(), mask: vec![255, 0].into(), mean: [100.0, 100.0, 100.0] }];
        let l = Loaded::of(std::sync::Arc::new(core));
        let job = texture_job(&l, &Appearance::default(), None, 1.0).expect("a job for the masked feature's colour");
        let made = job.make();
        assert_eq!(made.image.unwrap().bytes, vec![200, 100, 50, 255, 10, 200, 30, 255]);
    }

    /// The masks are read with the model: its mean over the masked texels; a mask that can't be
    /// read is said by the model check, not an error.
    #[test]
    fn a_features_mask_is_read_with_the_model() {
        let img = Image { bytes: vec![200, 100, 50, 255, 0, 0, 0, 255], width: 2, height: 1 };
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, 2, 1);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&[255, 255, 255, 255, 0, 0, 0, 255]).unwrap();
        }
        let f = |mask: &str| crate::defs::ColorFeature { name: "skin".into(), shades: vec![], colors: vec![], default: None, mask: mask.into() };
        let def = ModelDef { features: vec![f("models/mask.png"), f("models/gone.png")], ..ModelDef::new("m", "models/m.glb") };
        let (masks, notes) = feature_masks(&def, Some(&img), &|p: &str| if p == "models/mask.png" { Ok(png.clone()) } else { Err(std::io::Error::other("no such file")) });
        assert_eq!(masks.len(), 1);
        assert_eq!((masks[0].mask.to_vec(), masks[0].mean), (vec![255, 0], [200.0, 100.0, 50.0]));
        assert!(notes.len() == 1 && notes[0].contains("models/gone.png"), "{notes:?}");
        let (_, notes) = feature_masks(&def, None, &|_| Ok(png.clone()));
        assert!(notes[0].contains("no texture"));
    }

    /// A texture file is decoded once for every model that names it, and again once no one
    /// holds it any more; other bytes are another picture.
    #[test]
    fn a_shared_texture_file_is_one_picture_for_all_its_models() {
        let file = |rgba: [u8; 8]| {
            let mut png = Vec::new();
            {
                let mut e = png::Encoder::new(&mut png, 2, 1);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&rgba).unwrap();
            }
            png
        };
        let (one, other) = (file([9, 8, 7, 255, 6, 5, 4, 255]), file([1, 2, 3, 255, 4, 5, 6, 255]));
        let a = shared_texture(&one).unwrap();
        let b = shared_texture(&one).unwrap();
        assert!(std::sync::Arc::ptr_eq(&a, &b), "the same bytes are one picture");
        assert_eq!((a.width, a.height, a.bytes.clone()), (2, 1, vec![9, 8, 7, 255, 6, 5, 4, 255]));
        let c = shared_texture(&other).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&a, &c) && c.bytes[0] == 1, "other bytes are another picture");
        let held = std::sync::Arc::downgrade(&a);
        drop((a, b));
        assert!(held.upgrade().is_none(), "nothing keeps a picture no model holds");
        assert_eq!(shared_texture(&one).unwrap().bytes[0], 9);
        assert!(shared_texture(b"no picture").is_err());
    }

    /// A build's bone scale widens the flesh round its bone about the joint, in every pose, and
    /// leaves the joints and the other bones' flesh where they were; a piece worn on the body is
    /// skinned with the same and widens with it.
    #[test]
    fn a_bone_scale_widens_its_bones_flesh_and_the_pieces_on_it() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let plain = ModelDef::new("m", "models/m.glb");
        let built = ModelDef { bone_scales: vec![crate::defs::BoneScale { bone: "root".into(), width: 2.0, depth: 1.0 }], ..plain.clone() };
        let a = read_one(&plain, &[], &|_| Ok(glb.clone())).unwrap();
        let b = read_one(&built, &[], &|_| Ok(glb.clone())).unwrap();
        for clip in [None, a.model.clip("bend")] {
            let world = a.model.pose(clip, 0.3);
            assert_eq!(world, b.model.pose(clip, 0.3), "the joints stay");
            let (mut pa, mut pb) = (Vec::new(), Vec::new());
            a.model.skin(&a.skin_world(&world), &mut pa);
            b.model.skin(&b.skin_world(&world), &mut pb);
            // (Vertices 0 and 1 hang on the root, 2 on the upper bone.)
            let wide = |p: &[(Vec3, Vec3)]| (p[0].0 - p[1].0).length();
            assert!((wide(&pb) - 2.0 * wide(&pa)).abs() < 1e-4, "{} {}", wide(&pa), wide(&pb));
            assert!((pa[2].0 - pb[2].0).length() < 1e-5);
            // The same mesh worn as a piece on the built body.
            let mut on = Vec::new();
            a.model.skin_on(&b.skin_world(&world), &a.model.bind_to(&b.model), &mut on);
            assert!((wide(&on) - wide(&pb)).abs() < 1e-5);
        }
    }

    /// The grip lies past the wrist along the forearm, by default on its line; a model's own
    /// [`ModelDef::grip`] moves it toward the palm, the side of the hand that faces the body.
    #[test]
    fn a_hand_grips_where_the_model_says_toward_the_palm() {
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut model = Model::load(&glb).unwrap();
        // (The two bones as a right forearm and hand, moved off the middle to x = 0.5.)
        for n in &mut model.nodes {
            n.name = match n.name.as_str() {
                "Root" => "RightForeArm".into(),
                "Upper" => "RightHand".into(),
                o => o.to_string(),
            };
        }
        let at = model.nodes.iter().position(|n| n.name == "RightForeArm").unwrap();
        model.nodes[at].t.x = 0.5;
        let def = ModelDef { stand: 2.0, ..ModelDef::new("m", "models/m.glb") };
        let core = core_of(&def, model.clone(), None);
        let hb = core.hands[0].expect("a right hand");
        let world = core.model.pose(None, 0.0);
        let (grip, axis, along) = hand_grip(&core, &hb, &world);
        let wrist = world[hb.node].w_axis.truncate();
        assert!((along - Vec3::Y).length() < 1e-5 && (axis - Vec3::Z).length() < 1e-5, "{along} {axis}");
        assert!((grip - (wrist + Vec3::Y * DEFAULT_GRIP[0] * 2.0)).length() < 1e-5);
        let core = core_of(&ModelDef { grip: Some([0.1, 0.05]), ..def }, model, None);
        let (grip, ..) = hand_grip(&core, &hb, &world);
        // (The palm faces the body's middle: toward -x for a hand right of it.)
        assert!((grip - (wrist + Vec3::Y * 0.2 - Vec3::X * 0.1)).length() < 1e-5, "{grip}");
    }

    #[test]
    fn a_piece_takes_the_bodys_default_colour_before_its_own() {
        let skin = |default| crate::defs::ColorFeature { name: "skin".into(), shades: vec![[224, 172, 132]], colors: vec![], default, mask: String::new() };
        let orc = ModelDef { features: vec![skin(Some([125, 154, 98]))], ..ModelDef::new("orc", "models/orc.glb") };
        let clothes = ModelDef { features: vec![skin(None)], ..ModelDef::new("clothes", "models/clothes.glb") };
        let mut look = Appearance::default();
        assert!(feature_colors(&clothes, &look, None).is_empty());
        assert_eq!(feature_colors(&clothes, &look, Some(&orc)), vec![(&[[224u8, 172, 132]][..], [125, 154, 98])]);
        look.colors.insert("skin".into(), [90, 58, 36]);
        assert_eq!(feature_colors(&clothes, &look, Some(&orc)), vec![(&[[224u8, 172, 132]][..], [90, 58, 36])]);
    }

    #[test]
    fn diagonal_walkers_turn_by_an_eighth() {
        // Facing right (the side wins at 45°) or down, walking down-right: halfway between.
        assert_eq!(diagonal_turn(Facing::Right, vec2(1.0, 1.0)), -1);
        assert_eq!(diagonal_turn(Facing::Down, vec2(1.0, 1.0)), 1);
        assert_eq!(compass(Facing::Right, -1), "se");
        assert_eq!(compass(Facing::Down, 1), "se");
        // Up-left, from both sides; straight lines and standing still don't turn.
        assert_eq!(compass(Facing::Up, diagonal_turn(Facing::Up, vec2(-1.0, -1.0))), "nw");
        assert_eq!(compass(Facing::Left, diagonal_turn(Facing::Left, vec2(-1.0, -1.0))), "nw");
        assert_eq!(diagonal_turn(Facing::Left, vec2(-1.0, 0.0)), 0);
        assert_eq!(diagonal_turn(Facing::Down, Vec2::ZERO), 0);
        // Walking backwards (facing up, moving down-left) keeps the facing.
        assert_eq!(diagonal_turn(Facing::Up, vec2(-1.0, 1.0)), 0);
        // Nearly straight: the nearest eighth is the facing itself.
        assert_eq!(diagonal_turn(Facing::Right, vec2(1.0, 0.2)), 0);
    }

    /// The pictures of poses stay under their memory: those asked for longest ago go, never
    /// one asked for this frame.
    #[test]
    fn pictures_go_oldest_first_past_their_memory() {
        let key = |n: u32| PoseKey { model: "m".into(), colors: 0, gear: 0, parts: 0, anim: "idle".into(), frame: n, facing: 0, turn: 0, px: 32, detail: 0 };
        // A picture of 1024 x 1024 takes 4 MB.
        let cell = Cell { picture: None, rect: Rect::new(0.0, 0.0, 1024.0, 1024.0), base: Rect::default(), feet: Vec2::ZERO, head: None, tips: Vec::new(), hands: [Vec3::ZERO; 2], grips: [Vec2::ZERO; 2], chest: Vec3::ZERO, drawn: Rect::default(), px: PX, live: None };
        let mut c = Cache::default();
        let most = PICTURES_MB / 4;
        for n in 0..most as u32 {
            c.frame = n as u64;
            c.keep(key(n), cell.clone());
        }
        assert_eq!((c.poses.len(), c.dropped), (most, 0));
        c.frame = 1000;
        c.keep(key(1000), cell.clone());
        assert_eq!((c.poses.len(), c.dropped, c.bytes), (most, 1, most * 4 * 1024 * 1024));
        assert!(!c.poses.contains_key(&key(0)) && c.poses.contains_key(&key(1)) && c.poses.contains_key(&key(1000)));
        // Asked for this frame, all of them stay (for the moment).
        c.keep(key(1001), cell.clone());
        c.keep(key(1002), cell);
        assert!(c.poses.contains_key(&key(1000)) && c.poses.contains_key(&key(1002)));
        c.forget(|k| k.frame >= 1000);
        assert_eq!(c.bytes, c.poses.len() * 4 * 1024 * 1024);
    }

    #[test]
    fn poses_step_through_their_clip() {
        let l = loaded();
        // 2 units tall, drawn 40 world px = 80 image px: 40 px per unit; the frame has room.
        assert_eq!(l.ppu, 40.0);
        assert!(l.frame.0 >= 88 && l.frame.1 >= 104 && l.frame.0.is_multiple_of(2));
        let look = Appearance { model: "m".into(), ..Default::default() };
        let gear = Gear::default();
        let req = |anim, time, once| PoseReq { look: &look, gear: &gear, anim, time, once, facing: Facing::Down, turn: 0, bust: false };
        // 1 s at 10 fps: 10 frames; looping time, one-shot fraction; unknown animations play
        // idle, else the first clip.
        assert_eq!(clip_frame(&l, &req("walk", 0.35, false)), (Some("bend".into()), 3, 0.3));
        assert_eq!(clip_frame(&l, &req("walk", 1.25, false)).1, 2);
        assert_eq!(clip_frame(&l, &req("walk", 0.999, true)).1, 9);
        assert_eq!(clip_frame(&l, &req("sit", 0.0, false)).0.as_deref(), Some("bend"));
        // No hands in this model: nothing to hold things with.
        assert!(l.hands.iter().all(Option::is_none));
    }

    /// A fall plays the `die` clip once from its first frame and then holds its last; a model
    /// without a `die` clip has none to play (the runtime keeps the burst and the turned idle).
    #[test]
    fn a_fall_plays_the_die_clip_once_and_holds_its_last_frame() {
        use super::super::character::Anim;
        let glb = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap();
        let mut db = Database::default();
        let walk = ClipMap { anim: "walk".into(), clip: "bend".into(), fps: 10.0, hit: None };
        db.models.push(ModelDef { clips: vec![walk.clone(), ClipMap { anim: "die".into(), ..walk.clone() }], ..ModelDef::new("dies", "models/m.glb") });
        db.models.push(ModelDef { clips: vec![walk], ..ModelDef::new("stands", "models/m.glb") });
        db.reindex();
        let models = Models::load(&db, &|_| Ok(glb.clone()));
        // The clip is 1 s at 10 frames a second.
        assert!(models.has_anim("dies", "die") && !models.has_anim("stands", "die"));
        assert_eq!(models.cycle_seconds("dies", "die"), Some(1.0));
        assert_eq!(models.cycle_seconds("stands", "die"), None);
        let l = models.get("dies").unwrap();
        let look = Appearance { model: "dies".into(), ..Default::default() };
        let gear = Gear::default();
        let frame = |anim: Anim| {
            let (name, time, once) = models.clip_req(&db, &look, &gear, anim, 123.0);
            assert_eq!((name.as_str(), once), ("die", true));
            clip_frame(l, &PoseReq { look: &look, gear: &gear, anim: &name, time, once, facing: Facing::Left, turn: 0, bust: false }).1
        };
        // Its first frame as it falls, then through it, its last frame from the end on (lying).
        assert_eq!([frame(Anim::Die(0)), frame(Anim::Die(500)), frame(Anim::Die(999)), frame(Anim::Die(1000))], [0, 5, 9, 9]);
    }

    #[test]
    fn gear_takes_the_tool_in_use_instead_of_the_weapon() {
        use crate::inventory::ItemStack;
        let eq = crate::state::Equipment { weapon: Some(ItemStack::new("sword", 1)), offhand: Some(ItemStack::new("shield", 1)), ..Default::default() };
        let g = Gear::of(&eq, "", Some("rod"));
        assert_eq!((g.weapon.as_deref(), g.offhand.as_deref()), (Some("rod"), Some("shield")));
        assert_eq!(Gear::of(&eq, "crate", None).carrying, "crate");
        assert_eq!(g.equipment().item(crate::defs::EquipSlot::Weapon), Some("rod"));
    }

    #[test]
    fn a_short_weapon_hangs_at_the_hip_a_long_one_stays_in_the_hands() {
        use crate::defs::{ItemDef, ItemModel, Weapon};
        let mut db = Database::default();
        let with = |id: &str, w: Weapon| ItemDef { weapon: Some(w), model: Some(ItemModel::new("models/x.glb")), ..ItemDef::fresh(id) };
        db.items.push(with("sword", Weapon::melee("1d6")));
        // The SRD's spear: versatile, not two-handed, but long.
        db.items.push(with("spear", Weapon { long: true, ..Weapon::melee("1d6") }));
        let gear = |id: &str| Gear { weapon: Some(id.into()), ..Default::default() };
        assert_eq!(sheathed(&db, &gear("sword"), "idle"), Some("sword"));
        assert_eq!(sheathed(&db, &gear("sword"), "attack_1h"), None, "attacking: in the hand");
        assert_eq!(sheathed(&db, &gear("spear"), "idle"), None);
        // A greatsword: neither at the hip nor in the hand, across the back; drawn in a fight. A glaive stays in the hands.
        let two = |long| Weapon { long, properties: vec![crate::defs::WeaponProperty::TwoHanded], ..Weapon::melee("2d6") };
        db.items.push(with("greatsword", two(false)));
        db.items.push(with("glaive", two(true)));
        assert_eq!((sheathed(&db, &gear("greatsword"), "idle"), slung(&db, &gear("greatsword"), "walk")), (None, Some("greatsword")));
        assert_eq!(slung(&db, &gear("greatsword"), "attack_2h"), None, "attacking: in the hands");
        assert_eq!(slung(&db, &Gear { ready: true, ..gear("greatsword") }, "idle"), None, "in a fight: in the hands");
        assert_eq!((slung(&db, &gear("glaive"), "idle"), slung(&db, &gear("sword"), "idle")), (None, None));
    }

    /// A `.glb` of a square one unit across standing up, mapped over its whole texture (a still
    /// model whose texels per unit are its picture's side).
    fn quad_glb() -> Vec<u8> {
        let (mut bin, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
        for (x, y) in [(-0.5f32, 0.0f32), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)] {
            bin.extend([x, y, 0.0].iter().flat_map(|f| f.to_le_bytes()));
            normals.extend([0.0f32, 0.0, 1.0].iter().flat_map(|f| f.to_le_bytes()));
            uvs.extend([x + 0.5, 1.0 - y].iter().flat_map(|f| f.to_le_bytes()));
        }
        let indices: Vec<u8> = [0u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()).collect();
        let (np, nn, nu, ni) = (bin.len(), normals.len(), uvs.len(), indices.len());
        bin.extend(normals);
        bin.extend(uvs);
        bin.extend(indices);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],"textures":[{{"source":0}}],"images":[{{"uri":"none.png"}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{np}}},{{"buffer":0,"byteOffset":{np},"byteLength":{nn}}},{{"buffer":0,"byteOffset":{},"byteLength":{nu}}},{{"buffer":0,"byteOffset":{},"byteLength":{ni}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-0.5,0,0],"max":[0.5,1,0]}},{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},{{"bufferView":3,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#,
            bin.len(),
            np + nn,
            np + nn + nu
        )
        .into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(bin);
        glb
    }

    /// A finer texture detail reaches a texture whose picture was let go of: the model reads it
    /// again from its file beside the frame (its loader's work), the coarse texture drawn meanwhile;
    /// then the texture is the whole picture's first level (read back from the card), the coarse one
    /// is gone, and a coarser detail again makes the whole picture's level once more. Skipped
    /// without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_finer_detail_reads_a_picture_let_go_of_again() {
        use super::super::detail::Plan;
        use crate::settings::TextureDetail;
        let done = std::thread::spawn(|| {
            if let Err(e) = gfx::init_headless(64, 64) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            let (m, whole, reads) = let_go_fixture();
            let side = whole.width as u32;
            let levels = Levels::of(&whole, None, 0);
            let settle = |m: &Models, plan: Plan| {
                for _ in 0..2000 {
                    m.follow_plan(plan);
                    if applied() == plan && !m.remaking() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                panic!("never took {plan:?}");
            };
            // Coarse: the texture leaves out the top levels, its picture goes.
            let coarse = Plan::of(TextureDetail::Quarter, 1.0);
            settle(&m, coarse);
            let l = m.get("plain").unwrap();
            let skip = l.skip_at(coarse, 1.0);
            assert!(l.texels > 0.0 && skip >= 1, "the fixture leaves something out: texels {} skip {skip}", l.texels);
            let t = m.still_texture("plain").expect("its texture");
            assert_eq!((t.width() as u32, t.get_texture_data().bytes), (side >> skip, levels.colour[skip as usize - 1].bytes.clone()));
            assert!(m.texture_image("plain").is_none(), "its picture was let go of");
            let read_before = reads.load(std::sync::atomic::Ordering::Relaxed);
            // Finer: read again beside the frame, the coarse texture drawn until then.
            m.follow_plan(Plan::FULL);
            if m.remaking() {
                assert_eq!(texture_for(l, &Appearance { model: "plain".into(), ..Default::default() }, None, 1.0), Some(t.clone()), "meanwhile the coarse one");
            }
            settle(&m, Plan::FULL);
            assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), read_before + 1, "read again once");
            let fine = m.still_texture_now("plain").expect("the finer texture");
            assert_eq!((fine.width() as u32, fine.levels()), (side, levels.colour.len() as u32 + 1));
            assert!(fine.get_texture_data().bytes == whole.bytes, "the whole picture's first level");
            assert_eq!(l.textures.borrow().len(), 1, "the coarse texture went");
            assert!(m.texture_image("plain").is_none(), "and its picture again");
            // Coarse again: the whole picture's level once more, the fine one gone.
            settle(&m, coarse);
            let again = m.still_texture_now("plain").expect("the coarse texture");
            assert_eq!(again.get_texture_data().bytes, levels.colour[skip as usize - 1].bytes);
            assert_eq!(l.textures.borrow().len(), 1);
        });
        done.join().unwrap();
    }

    /// A game's models of one model `plain` whose picture (512 px, with detail in every level) is let
    /// go of once its texture is made, the picture as its texture's first level is (bled), and how
    /// often the picture was read.
    fn let_go_fixture() -> (Models, Image, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let glb = quad_glb();
        let side = 512u32;
        let mut px = Vec::with_capacity((side * side * 4) as usize);
        for k in 0..side * side {
            let h = k.wrapping_mul(2654435761);
            px.extend_from_slice(&[(h >> 24) as u8, (h >> 16) as u8, 59, 255]);
        }
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, side, side);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&px).unwrap();
        }
        let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = reads.clone();
        let mut db = Database::default();
        db.models.push(ModelDef { texture: "t/detail.png".into(), ..ModelDef::new("plain", "models/plain.glb") });
        db.reindex();
        let read: Reader = std::sync::Arc::new(move |p: &str| {
            if p == "t/detail.png" {
                counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return Ok(png.clone());
            }
            Ok(glb.clone())
        });
        let m = Models::lazy(&db, read, std::sync::Arc::new(|_| None), &[Need::Model("plain".into())]);
        let mut whole = Image { bytes: px, width: side as u16, height: side as u16 };
        whole.bleed(4);
        (m, whole, reads)
    }

    /// A close view (the dialog's bust) of a model that let go of its picture draws the map's coarse
    /// texture and asks for the whole one: the picture is read again beside the frame, the whole
    /// texture kept beside the coarse one while a close view shows the model, and let go of
    /// [`CLOSE_KEEP_FRAMES`] after the last (the coarse one stays). Skipped without a graphics
    /// adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_close_view_reads_a_picture_let_go_of_again() {
        use super::super::detail::Plan;
        use crate::settings::TextureDetail;
        let done = std::thread::spawn(|| {
            if let Err(e) = gfx::init_headless(64, 64) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            let (m, whole, reads) = let_go_fixture();
            let coarse = Plan::of(TextureDetail::Quarter, 1.0);
            for _ in 0..2000 {
                m.follow_plan(coarse);
                if applied() == coarse && !m.remaking() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let l = m.get("plain").unwrap();
            let look = Appearance { model: "plain".into(), ..Default::default() };
            let t = texture_for(l, &look, None, 1.0).expect("the map's texture");
            assert!(t.width() < whole.width as f32 && m.texture_image("plain").is_none(), "coarse, its picture let go of");
            let read_before = reads.load(std::sync::atomic::Ordering::Relaxed);
            // The close view: the coarse texture now, the whole one asked for.
            m.set_close(true);
            assert_eq!(texture_for(l, &look, None, 1.0), Some(t.clone()), "meanwhile the coarse one");
            m.set_close(false);
            let next_frame = || {
                m.cache.borrow_mut().frame += 1;
                m.close_textures();
                m.let_go_of_close_rereads();
            };
            let whole_key = keyed(base_key(&l.def, &look, None), 0);
            for _ in 0..2000 {
                next_frame();
                if l.textures.borrow().contains_key(&whole_key) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), read_before + 1, "read again once");
            let fine = l.textures.borrow().get(&whole_key).cloned().expect("the whole texture");
            assert!(fine.width() as u16 == whole.width && fine.get_texture_data().bytes == whole.bytes, "the whole picture's first level");
            assert_eq!(l.textures.borrow().len(), 2, "beside the map's");
            m.set_close(true);
            assert_eq!(texture_for(l, &look, None, 1.0), Some(fine.clone()), "the close view's now");
            m.set_close(false);
            assert_eq!(texture_for(l, &look, None, 1.0), Some(t.clone()), "the map's as before");
            // No close view shows it: it goes, the map's stays.
            for _ in 0..=CLOSE_KEEP_FRAMES + 1 {
                next_frame();
            }
            assert!(!l.textures.borrow().contains_key(&whole_key) && l.textures.borrow().len() == 1, "the whole one went");
            assert_eq!(texture_for(l, &look, None, 1.0), Some(t), "the map's stays");
            assert!(m.texture_image("plain").is_none(), "nothing held of the picture");
        });
        done.join().unwrap();
    }

    /// A texture made with top levels left out is the whole one's levels below them: its first
    /// level the picture halved as often (the same box filter as the whole texture's levels), the
    /// glow alike, as many levels after it as the whole one has there.
    #[test]
    fn a_texture_with_less_detail_is_the_whole_ones_levels() {
        let mut img = Image::gen_image_color(256, 128, Color::new(0.0, 0.0, 0.0, 1.0));
        for (k, px) in img.bytes.chunks_mut(4).enumerate() {
            let k = (k as u32).wrapping_mul(2654435761);
            px.copy_from_slice(&[(k >> 24) as u8, (k >> 16) as u8, (k >> 8) as u8, 255]);
        }
        let glow = img.half();
        let whole = Levels::of(&img, Some(&glow), 0);
        assert!(whole.first.is_none() && whole.colour.len() == 5);
        for skip in 1..=3usize {
            let less = Levels::of(&img, Some(&glow), skip as u32);
            let (first, g) = less.first.as_ref().expect("its own first level");
            assert_eq!(first.bytes, whole.colour[skip - 1].bytes, "{skip}: its first level");
            assert_eq!(g.as_ref().unwrap().bytes, whole.glow[skip - 1].bytes, "{skip}: the glow's");
            assert!(less.colour.iter().zip(&whole.colour[skip..]).all(|(a, b)| a.bytes == b.bytes) && less.colour.len() == 5 - skip);
            assert!(less.bytes() < whole.bytes() + img.bytes.len());
        }
        // Never all of them: the last level stays.
        assert_eq!(Levels::of(&img, None, 9).colour.len(), 0);
    }

    /// A texture in a look's colours with top levels left out is recoloured first and reduced after:
    /// its levels are those of the whole recoloured picture (not the art's colours reduced and then
    /// recoloured, which would miss the shades the box filter blends).
    #[test]
    fn a_recoloured_texture_with_less_detail_is_the_recoloured_ones_levels() {
        let hair = [[120u8, 60, 20], [90, 40, 10]];
        let mut img = Image::gen_image_color(256, 256, Color::new(0.0, 0.0, 0.0, 1.0));
        for (k, px) in img.bytes.chunks_mut(4).enumerate() {
            let c = if (k / 7) % 3 == 0 { hair[k % 2] } else { [(k % 251) as u8, (k / 256 % 253) as u8, 77] };
            px.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
        let red = [200u8, 10, 10];
        let mut recoloured = img.clone();
        crate::render::recolor::recolor(&mut recoloured.bytes, &[(&hair[..], red)]);
        assert!(recoloured.bytes != img.bytes);
        recoloured.bleed(4);
        let whole = Levels::of(&recoloured, None, 0);
        for skip in 1..=2u32 {
            let job = TextureJob { target: TextureTarget::Model("m".into(), 0), image: Some(img.clone()), glow: None, features: vec![(hair.to_vec(), red)], tints: Vec::new(), skip, recipe: None };
            let made = job.make();
            let levels = made.levels.expect("its levels");
            let (first, _) = levels.first.as_ref().expect("its own first level");
            assert_eq!(first.bytes, whole.colour[skip as usize - 1].bytes, "{skip}: the recoloured picture halved");
            assert!(levels.colour.iter().zip(&whole.colour[skip as usize..]).all(|(a, b)| a.bytes == b.bytes));
        }
    }

    /// A model's texels per model unit, from its mesh: a square of 2 x 2 units mapped over a whole
    /// 64 px texture shows 32 texels a unit; triangles mapped to a point (a palette's colour) are
    /// left out; a quarter of the surface magnified (the lower tenth by area) decides.
    #[test]
    fn a_models_texel_density_is_measured_from_its_mesh() {
        let v = |x: f32, y: f32, u: f32, w: f32| crate::model::SkinVertex { pos: Vec3::new(x, y, 0.0), normal: Vec3::Z, uv: vec2(u, w), joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: [255; 4] };
        let square = vec![v(0.0, 0.0, 0.0, 0.0), v(2.0, 0.0, 1.0, 0.0), v(2.0, 2.0, 1.0, 1.0), v(0.0, 2.0, 0.0, 1.0)];
        let m = Model::still(square.clone(), vec![0, 1, 2, 0, 2, 3], None);
        assert!((texel_density(&m, 64.0, 64.0) - 32.0).abs() < 1e-3);
        // A palette strip's point: nothing to measure.
        let point = vec![v(0.0, 0.0, 0.5, 0.5), v(2.0, 0.0, 0.5, 0.5), v(2.0, 2.0, 0.5, 0.5)];
        assert_eq!(texel_density(&Model::still(point, vec![0, 1, 2], None), 64.0, 64.0), 0.0);
        // Beside it a square as large showing only a quarter of the texture across (8 texels a unit).
        let mut both = square;
        both.extend([v(4.0, 0.0, 0.0, 0.0), v(6.0, 0.0, 0.25, 0.0), v(6.0, 2.0, 0.25, 0.25), v(4.0, 2.0, 0.0, 0.25)]);
        let m = Model::still(both, vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7], None);
        assert!((texel_density(&m, 64.0, 64.0) - 8.0).abs() < 1e-3);
    }
}
