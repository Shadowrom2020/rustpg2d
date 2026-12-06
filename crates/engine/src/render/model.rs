//! Drawing 3D character models as 2D images. A pose (model, colours, gear, animation frame,
//! facing) is rendered once off screen: the skinned model lit by a key light from the north-west
//! over a sky and ground ambient, shaded darker where it meets the ground, the held items' models
//! at its hands and a carried prop's model in front, from an orthographic camera looking down 30°
//! (portraits 20°), at the density the view draws it at ([`Models::set_detail`]: image pixels per
//! world pixel in steps, [`pose_px`]) and at twice that in each direction, then copied down
//! filtered (supersampled) into an atlas page, its colours premultiplied by their alpha (no dark
//! fringe where it is filtered against the clear page). The world draws that image like a sprite,
//! filtered linearly, so depth sorting, lights, tints and the UI work as for any picture. Pages
//! fill lazily; when all are full, the page drawn from longest ago is cleared and reused.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use gfx::material::{BlendFactor, BlendState, BlendValue, Equation};
use gfx::prelude::*;

use crate::defs::{Appearance, ClipMap, Database, HoldStyle, ModelDef, DEFAULT_HIT};
use crate::entity::Facing;
use crate::hands::{Hand, InHand};
use crate::model::{hold_rotation, Model};

/// Image pixels per world pixel of a model's standard frame (its layout: [`Models::frame_size`],
/// pictures made from models, portraits, contact sheets). Poses in the world are rendered at the
/// view's density instead ([`pose_px`]), a multiple of this.
pub const PX: f32 = 2.0;
/// The densities poses are rendered at (image pixels per world pixel): steps of √2, so a pose is
/// never drawn more than √2 times larger or smaller than it was rendered.
pub const PX_STEPS: [f32; 6] = [2.0, 2.828_427, 4.0, 5.656_854, 8.0, 11.313_708];

/// The density poses are rendered at for a view that draws a world pixel of something upright as
/// `scale` screen pixels ([`super::iso::View::upright_scale`]): the step at or above nine tenths of
/// it (drawn at most a ninth larger than rendered, which doesn't show; at most
/// the last).
pub fn pose_px(scale: f32) -> f32 {
    PX_STEPS.iter().copied().find(|p| *p >= scale * 0.9).unwrap_or(PX_STEPS[PX_STEPS.len() - 1])
}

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
const PAGE: u32 = 2048;
/// Megabytes of one atlas page (RGBA).
const PAGE_MB: u32 = PAGE * PAGE * 4 / (1024 * 1024);
/// The pose atlas's size unless the project sets one (`ProjectConfig::model_atlas_mb`): poses at
/// the view's density take about four times the room of 0.36's at 1080p (see the architecture's
/// measured baselines).
pub const DEFAULT_ATLAS_MB: u32 = 128;
/// The sizes a project may choose (MB).
pub const ATLAS_MB: std::ops::RangeInclusive<u32> = 32..=512;

/// Pages of an atlas of `mb` megabytes (clamped to [`ATLAS_MB`]).
pub fn atlas_pages(mb: u32) -> usize {
    (mb.clamp(*ATLAS_MB.start(), *ATLAS_MB.end()) / PAGE_MB) as usize
}
/// The largest model the checks accept for one draw (up to about 32k vertices and 30k triangles;
/// generated models are kept near 5k triangles): a bigger one is reported ([`oversize`]). (The
/// draw-call capacity macroquad's windows were asked for until 0.35; `gfx` takes a mesh of up to
/// 65535 vertices in one draw.)
pub const DRAW_VERTICES: usize = 32_768;
pub const DRAW_INDICES: usize = 98_304;
/// New poses rendered per frame at most (the rest wait a frame, drawn from a nearby pose).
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
    /// out of it the plain idle and walk, and a one-handed weapon hangs at the hip.
    pub ready: bool,
    /// Worn items whose [`crate::defs::ItemDef::wear`] may show on the figure: clothing, body
    /// armour, cloak, headgear, in that order (a later one takes a slot from an earlier one).
    pub worn: Vec<String>,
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
        }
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
        Anim::Block(p) => ("block", DEFAULT_HIT * p as f32 / 1000.0, true),
        // (1000: the clip's last frame, where the body lies.)
        Anim::Die(p) => ("die", p.min(1000) as f32 / 1000.0, true),
    }
}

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

/// Whether item `id` hangs at the hip out of combat: a one-handed melee weapon with a 3D model
/// that isn't long.
fn hangs(db: &Database, id: &str) -> bool {
    let Some(d) = db.item(id) else { return false };
    d.weapon.as_ref().is_some_and(|w| w.ranged.is_none() && !w.has(crate::defs::WeaponProperty::TwoHanded) && !w.long() && d.model.is_some())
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

/// Where a rendered pose is: its atlas page and rectangle (image pixels), the feet point in it,
/// the tips of held items (fishing lines start there).
#[derive(Clone, Debug)]
pub struct Cell {
    page: usize,
    rect: Rect,
    /// The standard frame inside the cell (cell pixels): the cell is bigger where held items
    /// or limbs stick out of it. Boxes in the UI show this part at their size.
    pub(crate) base: Rect,
    pub feet: Vec2,
    /// The head bone (the base of the head) in the cell, for portraits.
    pub head: Option<Vec2>,
    pub tips: Vec<(String, Vec2)>,
    /// The part of the cell the figure covers with what it wears and holds (cell pixels): a
    /// person stands in the middle of a roomy frame, a cow fills hers. Thumbnails show this part.
    pub drawn: Rect,
    /// Its density: cell pixels per world pixel ([`pose_px`]).
    pub px: f32,
    /// In three dimensions (`RUSTPG2D_3D`, [`Models::set_live`]): the pose as skinned meshes,
    /// drawn live into the scene or a picture instead of rendered into the atlas (`page` is then
    /// [`LIVE`], `rect` the cell at the origin).
    pub live: Option<std::rc::Rc<Live>>,
}

/// The page of a live pose's cell ([`Cell::live`]): none.
pub const LIVE: usize = usize::MAX;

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

    /// Bytes its bones take (`RUSTPG2D_PERF`).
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
}

/// A hand bone and the local axis of its thumb side (the grip axis).
#[derive(Clone, Copy, Debug)]
struct HandBone {
    node: usize,
    parent: Option<usize>,
    thumb: Vec3,
}

/// A loaded model: what was read from its files and worked out once ([`Core`], shared with the
/// other owners of the same model in this process, see [`super::shared`]) and this owner's
/// textures and binds made from it.
struct Loaded {
    core: std::sync::Arc<Core>,
    textures: RefCell<HashMap<u64, Texture2D>>,
    /// A piece's joints as nodes of the bodies it was worn on (by body id; [`Model::bind_to`]).
    binds: RefCell<HashMap<String, std::rc::Rc<Vec<Option<usize>>>>>,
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
    texture: Option<Image>,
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
    /// A still model's lowest point at rest (model units above its origin, the ground it stands
    /// on); 0 for figures.
    lowest: f32,
}

/// The pieces the figure of `look` shows on body model `body`, as model ids in slot order: the
/// body's own ([`ModelDef::parts`]), replaced per slot by the look's choices
/// ([`Appearance::parts`]) and then by what it wears ([`Gear::worn`] items with a
/// [`crate::defs::ItemDef::wear`] style); pieces hidden by another ([`crate::defs::ModelPart::hides`]) are left out.
/// A piece is named by its model id or by its style (the body's own piece of that style).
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
    for (slot, name) in &look.parts {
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

struct Page {
    rt: RenderTarget,
    /// Shelf packing: next x, shelf top, shelf height.
    x: u32,
    y: u32,
    row: u32,
    /// The frame a pose on it was last drawn (or added).
    stamp: u64,
    /// A texture of one big pose alone (a building), its own size: not shelf packed, not counted
    /// in the atlas's pages.
    solo: bool,
}

/// Poses wider or taller than this many pixels (buildings, big props) get a texture of their own
/// instead of a shelf on a page, at most [`SOLO_MAX`] of them (the oldest is reused).
const SOLO_FROM: u32 = PAGE / 2;
const SOLO_MAX: usize = 48;

#[derive(Default)]
struct Cache {
    pages: Vec<Page>,
    current: usize,
    poses: HashMap<PoseKey, Cell>,
    scratch: HashMap<(u32, u32), RenderTarget>,
    /// Targets the ground shadows of still models are drawn into (by size).
    shadow_scratch: HashMap<(u32, u32), RenderTarget>,
    material: Option<Material>,
    depth_material: Option<Material>,
    shadow_material: Option<Material>,
    still_materials: Option<[Material; 3]>,
    frame: u64,
    renders: u32,
    renders_total: u64,
    /// Pages the atlas may have (0: the default size).
    max_pages: usize,
    /// Full pages cleared for new poses.
    evictions: u64,
    /// The density new poses are rendered at ([`Models::set_detail`]; 0 = [`PX`]).
    px: f32,
    /// The material pages are drawn with: premultiplied alpha.
    premul: Option<Material>,
    /// The material ground shadows are copied with: their alpha blurred.
    soft: Option<Material>,
    /// Live poses ([`Cell::live`]) by their key, with the frame they were last asked for.
    live: HashMap<PoseKey, (Cell, u64)>,
    /// Live poses made in all.
    live_made: u64,
    /// Live poses made this frame ([`LIVE_PER_FRAME`]).
    live_now: u32,
}

/// Live poses kept at most: past it those not asked for in the last [`LIVE_FRAMES`] frames go
/// (all of them when that isn't enough: they are cheap to make again).
const LIVE_KEEP: usize = 2048;
const LIVE_FRAMES: u64 = 300;

/// New live poses made a frame at most (each skins its mesh once on the CPU, about half a
/// millisecond); past it a figure shows the nearest moment of the same pose made before, so a crowd
/// coming into view spreads its cost over a few frames.
const LIVE_PER_FRAME: u32 = 6;

impl Cache {
    /// A pose is drawn this frame: its page is in use.
    fn touch(&mut self, cell: &Cell) {
        if let Some(p) = self.pages.get_mut(cell.page) {
            p.stamp = self.frame;
        }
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
}

/// Reads a project file (a path relative to the project) on any thread.
pub type Reader = std::sync::Arc<dyn Fn(&str) -> std::io::Result<Vec<u8>> + Send + Sync>;
/// A project file's [`super::shared::Stamp`] (None: never shared).
pub type Stamper = std::sync::Arc<dyn Fn(&str) -> Option<super::shared::Stamp> + Send + Sync>;

/// The project's models and their rendered poses.
///
/// Loaded all at once ([`Models::load`], the editor: in parallel), or on demand ([`Models::lazy`],
/// the game): what the map needs before its first frame ([`Models::need`], side by side), the rest
/// beside the frame (threads natively, a few milliseconds a frame on the web), and anything asked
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
    /// Models that loaded but won't draw whole (more vertices than one draw takes).
    pub warnings: Vec<String>,
    /// Errors and warnings of models loaded later on demand (said when they were loaded).
    later: RefCell<Vec<String>>,
    /// The models loading on demand can read again (the project's: not the mannequin, nor the
    /// buildings made at the start): those [`Models::let_go`] may let go of.
    on_demand: std::collections::HashSet<String>,
    /// What the map before the current one needed ([`Models::let_go`] keeps it).
    previous: Vec<Need>,
    /// [`LET_GO_ABOVE_MB`] unless set ([`Models::set_let_go_above`]).
    let_go_above: Option<f64>,
    /// Poses are live everywhere, not only in the scene ([`Models::set_live`]).
    live: std::cell::Cell<bool>,
}

/// What the loaded models hold on the CPU ([`Models::held`]'s estimate, MB) above which entering a
/// map lets go of the models neither it nor the map before needs ([`Models::let_go`]). Two of
/// the example's maps need 22 to 67 MB, the stress project's 200 x 200 map 98; every model and
/// item model of the example holds 267 MB, of the stress project 296. `RUSTPG2D_MODELS_MB` sets it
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

/// The vertex half of the model shaders (WGSL): the normal travels to the fragment shader.
const VERTEX: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) n: vec3<f32>,
    // Height above the ground (model units: the models stand on y = 0).
    @location(3) h: f32,
};

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = u.Projection * u.Model * vec4<f32>(v.position, 1.0);
    out.uv = v.texcoord;
    out.color = v.color0;
    out.n = v.normal.xyz;
    out.h = v.position.y;
    return out;
}
"#;

/// The poses' light: a warm key light (the sun, `LightDir`: from the north-west and above) over
/// an ambient that is the sky's above and the ground's below, and an ambient shade where a model
/// meets the ground (`Shade`: how high it reaches in model units, how dark it is at the bottom).
const FRAGMENT: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, in.uv) * in.color;
    if (c.a < 0.5) {
        discard;
    }
    let n = normalize(in.n);
    let key = max(dot(n, u.LightDir), 0.0);
    let up = n.y * 0.5 + 0.5;
    let ambient = mix(vec3<f32>(0.34, 0.31, 0.28), vec3<f32>(0.52, 0.56, 0.66), up);
    var near = 1.0;
    if (u.Shade.x > 0.0) {
        near = 1.0 - u.Shade.y * (1.0 - smoothstep(0.0, u.Shade.x, in.h));
    }
    let light = ambient * near + vec3<f32>(0.78, 0.72, 0.60) * key * mix(1.0, near, 0.5);
    return vec4<f32>(c.rgb * light, 1.0);
}
"#;

/// Copies a ground shadow (`Texture`: black where it falls) blurred: its alpha averaged over a
/// disc `Blur` texels wide, times the vertex colour's alpha, premultiplied (black).
const FRAGMENT_SOFT: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = u.Projection * u.Model * vec4<f32>(v.position, 1.0);
    out.uv = v.texcoord;
    out.color = v.color0;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let step = u.Blur / vec2<f32>(textureDimensions(Texture));
    var a = 0.0;
    var w = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let d = vec2<f32>(f32(x), f32(y));
            let k = exp(-dot(d, d) * 0.35);
            a += textureSampleLevel(Texture, TextureSampler, in.uv + d * step * 0.5, 0.0).a * k;
            w += k;
        }
    }
    return vec4<f32>(0.0, 0.0, 0.0, a / w * in.color.a);
}
"#;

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

    /// The models of `db` loaded on demand (the game): the mannequin and the buildings at once,
    /// then what `first` names (the first map's needs) side by side, the rest beside the frame;
    /// whatever is asked for before it arrived is loaded when it is asked for. Files are read
    /// through `read` (any thread).
    pub fn lazy(db: &Database, read: Reader, stamp: Stamper, first: &[Need]) -> Models {
        let mut m = Models::default();
        let mut watch = crate::perf::Watch::start();
        m.add_mannequin(db);
        for d in &db.models {
            m.loaded.entry(d.id.clone()).or_default();
        }
        m.on_demand = db.models.iter().map(|d| d.id.clone()).collect();
        m.let_go_above = std::env::var("RUSTPG2D_MODELS_MB").ok().and_then(|v| v.parse().ok());
        let files = item_files(db);
        for n in &files {
            if let Need::Item(f) = n {
                m.items.entry(f.clone()).or_default();
            }
        }
        let defs = std::sync::Arc::new(db.models.clone());
        let (r, s) = (read.clone(), stamp.clone());
        let work: super::loading::Work<Need, (Made, f64)> = std::sync::Arc::new(move |n: &Need| make(n, &defs, &*r, &*s));
        let loader = super::loading::Loader::new(work);
        // (The rest in the definitions' order, after what is needed first.)
        loader.queue(db.models.iter().map(|d| Need::Model(d.id.clone())).filter(|n| !first.contains(n)).chain(files.into_iter().filter(|n| !first.contains(n))));
        m.loader = Some(loader);
        let mut times = m.need_timed(first);
        if crate::perf::on() {
            watch.step("load", "models", &format!("n={} loaded={} first={} later={}", db.models.len(), m.loaded_count(), first.len(), m.loading()));
            say_slowest(&mut times);
        }
        m.add_buildings(db, &crate::building::picture_reader(db, &*read));
        watch.step("load", "buildings", &format!("n={}", m.loaded.keys().filter(|id| crate::building::prop_of(id).is_some()).count()));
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

    /// Whether `n` is one of the project's and not loaded (nor failed) yet.
    fn slot_empty(&self, n: &Need) -> bool {
        match n {
            Need::Model(id) => self.loaded.get(id).is_some_and(|s| s.get().is_none()),
            Need::Item(f) => self.items.get(f).is_some_and(|s| s.get().is_none()),
        }
    }

    /// What the CPU holds of model `l` (an estimate: its mesh, clips and texture's picture).
    fn bytes_of(l: &Loaded) -> usize {
        l.model.bytes() + l.texture.as_ref().map_or(0, |t| t.bytes.len())
    }

    fn item_bytes(m: &ItemMesh) -> usize {
        m.points.len() * std::mem::size_of::<(Vec3, Vec3)>() + m.uvs.len() * std::mem::size_of::<Vec2>() + m.indices.len() * 2 + m.image.as_ref().map_or(0, |i| i.bytes.len())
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
        let held: usize = self.loaded.values().filter_map(|s| s.get()).flatten().map(Self::bytes_of).sum::<usize>() + self.items.values().filter_map(|s| s.get()).flatten().map(Self::item_bytes).sum::<usize>();
        if mb(held) <= self.let_go_above.unwrap_or(LET_GO_ABOVE_MB) {
            return None;
        }
        loader.forget_waiting();
        let keep: std::collections::HashSet<&Need> = now.iter().chain(&previous).collect();
        let mut gone = LetGo::default();
        let mut freed = 0;
        for (id, slot) in &mut self.loaded {
            // (A model that failed stays failed: said once.)
            if !self.on_demand.contains(id) || !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Model(id.clone())) {
                continue;
            }
            if let Some(Some(l)) = slot.take() {
                freed += Self::bytes_of(&l);
                gone.models += 1;
            }
        }
        for (file, slot) in &mut self.items {
            if !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Item(file.clone())) {
                continue;
            }
            if let Some(Some(m)) = slot.take() {
                freed += Self::item_bytes(&m);
                gone.items += 1;
            }
        }
        // Items lying on the ground made from item models let go of.
        let items = &self.items;
        self.lying.borrow_mut().retain(|id, _| {
            let item = id.strip_prefix(LYING).and_then(|i| db.item(i)).and_then(|d| d.model.as_ref());
            item.is_some_and(|m| items.get(&m.file).is_some_and(|s| s.get().is_some_and(Option::is_some)))
        });
        (gone.mb, gone.kept_mb) = (mb(freed), mb(held - freed));
        (gone.models + gone.items > 0).then_some(gone)
    }

    /// What the loaded models hold, for `RUSTPG2D_PERF`'s memory lines: `models=N items=N
    /// cpu_mb=N gpu_mb=N` (their meshes, clips and textures' pictures; the textures made from
    /// them for drawing; estimates).
    pub fn held(&self) -> String {
        let (mut models, mut items, mut cpu, mut gpu) = (0, 0, 0usize, 0usize);
        for l in self.loaded.values().filter_map(|s| s.get()).flatten() {
            models += 1;
            cpu += Self::bytes_of(l);
            gpu += l.textures.borrow().values().map(|t| (t.width() * t.height() * 4.0) as usize).sum::<usize>();
        }
        for m in self.items.values().filter_map(|s| s.get()).flatten() {
            items += 1;
            cpu += Self::item_bytes(m);
            gpu += m.texture.borrow().as_ref().map_or(0, |t| (t.width() * t.height() * 4.0) as usize);
        }
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        format!("models={models} items={items} cpu_mb={:.0} gpu_mb={:.0}", mb(cpu), mb(gpu))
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

    /// Puts what loading `n` made into its place, loaded all at once: errors and warnings into
    /// [`Self::errors`] / [`Self::warnings`] (said as they always were).
    fn install_at_once(&mut self, db: &Database, n: &Need, r: Result<(Made, f64), String>) {
        match (n, r) {
            (Need::Model(id), Ok((Made::Model(core), _))) => {
                if let Some(w) = oversize(id, &core.model) {
                    eprintln!("[models] {w}");
                    self.warnings.push(w);
                }
                self.loaded.insert(id.clone(), ready(Loaded::of(core)));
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
            }
            Need::Item(file) => {
                if let Some(slot) = self.items.get(file).filter(|s| s.get().is_none()) {
                    let _ = slot.set(self.made_item(file, r));
                }
            }
        }
    }

    fn made_model(&self, id: &str, r: Result<(Made, f64), String>) -> Option<Loaded> {
        match r {
            Ok((Made::Model(core), _)) => {
                if let Some(w) = oversize(id, &core.model) {
                    eprintln!("[models] {w}");
                    self.later.borrow_mut().push(w);
                }
                Some(Loaded::of(core))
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

    /// Loaded model `id` (loaded now when it is the project's and hasn't arrived yet).
    fn get(&self, id: &str) -> Option<&Loaded> {
        let slot = self.loaded.get(id)?;
        slot.get_or_init(|| {
            let loader = self.loader.as_ref()?;
            self.made_model(id, loader.take(&Need::Model(id.to_string())))
        })
        .as_ref()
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

    /// Takes what loading beside the frame finished (the web game: works the queue off for a few
    /// milliseconds first).
    fn take_arrived(&self) {
        let Some(loader) = &self.loader else { return };
        #[cfg(target_arch = "wasm32")]
        loader.work_for(WEB_LOADING_SECS);
        for (n, r) in loader.drain() {
            self.install(&n, r);
        }
    }
    /// Builds the models of the building props of `db` ([`crate::building`]), their pictures read
    /// through `read`.
    fn add_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::SpriteRef) -> Option<crate::building::Picture>) {
        let others = neighbours(db, None);
        for p in db.props.iter().filter(|p| p.model.is_empty()) {
            let Some(shape) = &p.building else { continue };
            let built = crate::building::build_joined(shape, p.hitbox, picture, &others);
            let id = crate::building::model_id(&p.id);
            let def = building_def(&id, &p.name, built.height);
            if let Some(w) = oversize(&p.id, &built.model) {
                eprintln!("[models] {w}");
                self.warnings.push(w);
            }
            self.loaded.insert(id, ready(loaded(&def, db, built.model, None)));
        }
    }

    /// Builds the building props' models again (one changed in the editor), their pictures
    /// through `picture`: the old ones and their rendered poses go.
    pub fn rebuild_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::SpriteRef) -> Option<crate::building::Picture>) {
        self.loaded.retain(|id, _| crate::building::prop_of(id).is_none());
        self.cache.borrow_mut().poses.retain(|k, _| crate::building::prop_of(&k.model).is_none());
        self.add_buildings(db, picture);
    }

    /// Builds building prop `p`'s model again (its shape is being edited: `db` may still hold the
    /// old one), and those of the buildings joined to it, their pictures through `picture`; a
    /// prop that is no building loses it.
    pub fn rebuild_building(&mut self, p: &crate::defs::PropDef, db: &Database, picture: &dyn Fn(&crate::defs::SpriteRef) -> Option<crate::building::Picture>) {
        let others = neighbours(db, Some(p));
        let partners: Vec<&crate::defs::PropDef> = db.props.iter().filter(|o| o.id != p.id && o.building.as_ref().is_some_and(|b| b.joins.iter().any(|j| j.prop == p.id))).collect();
        for q in std::iter::once(p).chain(partners) {
            let id = crate::building::model_id(&q.id);
            self.loaded.remove(&id);
            self.cache.borrow_mut().poses.retain(|k, _| k.model != id);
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

    /// Sets the pose atlas's size in MB (`ProjectConfig::model_atlas_mb`); when it has more pages
    /// already, every pose renders again.
    pub fn set_atlas_mb(&self, mb: u32) {
        let mut c = self.cache.borrow_mut();
        c.max_pages = atlas_pages(mb);
        if c.pages.iter().filter(|p| !p.solo).count() > c.max_pages {
            // (Poses point at pages by index, big ones' own textures among them: start afresh.)
            c.pages.clear();
            c.poses.clear();
            c.current = 0;
        }
    }

    /// Forgets every rendered pose (an item model's marks changed), and the items lying on the
    /// ground made from them.
    pub fn clear_poses(&self) {
        let mut c = self.cache.borrow_mut();
        c.poses.clear();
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
        let l = loaded(&def, &Database::default(), Model::still(vertices, mesh.indices.clone(), mesh.image.clone()), None);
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
    /// face, a potion standing), cel shaded and outlined. Needs a window (GPU).
    pub fn render_item_icon(&self, spec: &crate::defs::ItemModel, size: u32) -> Option<Image> {
        let mesh = self.item(&spec.file)?;
        let rot = icon_rotation(spec, mesh);
        let pts: Vec<(Vec3, Vec3)> = mesh.points.iter().map(|(p, n)| (rot * (*p - Vec3::from(spec.grip)), rot * *n)).collect();
        let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        let center = (lo + hi) / 2.0;
        let span = (hi.x - lo.x).max(hi.y - lo.y) * 1.12;
        let vertices: Vec<Vertex> = pts.iter().zip(&mesh.uvs).zip(&mesh.colors).map(|(((p, n), uv), color)| Vertex { position: *p - center, uv: *uv, color: *color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
        let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref())).clone();
        let mut c = self.cache.borrow_mut();
        let mat = material(&mut c);
        let scratch = render_target_ex(size, size, RenderTargetParams { sample_count: 1, depth: true });
        scratch.texture.set_filter(FilterMode::Nearest);
        let out = render_target_ex(size, size, RenderTargetParams { sample_count: 1, depth: false });
        let cam = Camera3D {
            position: vec3(0.0, 0.0, 10.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fovy: span,
            aspect: Some(1.0),
            projection: Projection::Orthographics,
            render_target: Some(scratch.clone()),
            viewport: None,
            z_near: 0.1,
            z_far: 50.0,
        };
        push_camera_state();
        set_camera(&cam);
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        gl_use_material(&mat);
        mat.set_uniform("LightDir", vec3(-0.45, 0.75, 0.55).normalize());
        draw_mesh(&Mesh { vertices, indices: mesh.indices.clone(), texture: Some(texture) });
        gl_use_default_material();
        let mut cam2 = Camera2D::from_display_rect(Rect::new(0.0, 0.0, size as f32, size as f32));
        cam2.zoom.y = -cam2.zoom.y;
        cam2.render_target = Some(out.clone());
        set_camera(&cam2);
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        let dark = Color::new(0.15, 0.10, 0.09, 0.5);
        let sz = Some(vec2(size as f32, size as f32));
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            draw_texture_ex(&scratch.texture, dx, dy, dark, DrawTextureParams { dest_size: sz, flip_y: true, ..Default::default() });
        }
        draw_texture_ex(&scratch.texture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: sz, flip_y: true, ..Default::default() });
        pop_camera_state();
        Some(out.texture.get_texture_data())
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

    pub fn frame_size(&self, id: &str) -> Option<(f32, f32)> {
        self.get(id).map(|l| (l.frame.0 as f32 / PX, l.frame.1 as f32 / PX))
    }

    /// Cache numbers for `status`: poses, pages (of the most allowed), renders this frame,
    /// renders in all, pages cleared for new poses.
    pub fn status(&self) -> String {
        let c = self.cache.borrow();
        format!("{}/{}/{}p/{}r/{}/{}e", c.poses.len(), c.pages.len(), page_cap(&c), c.renders, c.renders_total, c.evictions)
    }

    /// Poses rendered this frame so far, and in all (`RUSTPG2D_PERF`: when they stop climbing).
    pub fn renders(&self) -> (u32, u64) {
        let c = self.cache.borrow();
        (c.renders, c.renders_total)
    }

    /// The pose atlas for `RUSTPG2D_PERF`: `pages=N of=MAX solo=N page_px=N poses=N`.
    pub fn atlas_report(&self) -> String {
        let c = self.cache.borrow();
        let solo = c.pages.iter().filter(|p| p.solo).count();
        let live = if c.live.is_empty() && c.live_made == 0 {
            String::new()
        } else {
            let kb = c.live.values().filter_map(|(cell, _)| cell.live.as_ref()).map(|l| l.bytes()).sum::<usize>() as f64 / 1024.0;
            format!(" live={} live_made={} live_kb={kb:.0}", c.live.len(), c.live_made)
        };
        format!("pages={} of={} solo={solo} page_px={PAGE} poses={} evictions={}{live}", c.pages.len() - solo, page_cap(&c), c.poses.len(), c.evictions)
    }

    /// Call once per frame (resets the per-frame render budget).
    pub fn begin_frame(&self) {
        self.take_arrived();
        let mut c = self.cache.borrow_mut();
        c.frame += 1;
        c.renders = 0;
        c.live_now = 0;
    }

    /// The rendered pose (rendering it now when needed and the frame's budget allows), at the
    /// density of [`Models::set_detail`].
    pub fn pose(&self, db: &Database, req: &PoseReq) -> Option<Cell> {
        let px = self.detail();
        self.pose_with(db, req, true, px, self.live_now())
    }

    /// In three dimensions (`RUSTPG2D_3D`): poses are live everywhere ([`Cell::live`]: the
    /// game's figures in the scene and in its windows), not only while the scene is collected
    /// (the editor's map view; its thumbnails and workshops keep the atlas).
    pub fn set_live(&self, on: bool) {
        self.live.set(on);
    }

    /// The pose rendered into the atlas, or live, whatever the switch says (the scene's tests).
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

    /// Whether a pose asked for now is live: in three dimensions, while the scene is collected or
    /// everywhere ([`Models::set_live`]).
    fn live_now(&self) -> bool {
        super::study3d::on() && (self.live.get() || super::study3d::capturing())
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

    /// Poses from here on are rendered for a view that draws a world pixel of something upright
    /// as `scale` screen pixels ([`super::iso::View::upright_scale`]): at [`pose_px`] of it. The
    /// game sets it every frame, the editor's map view before it draws; poses rendered at another
    /// density stay in the atlas until their page is needed.
    pub fn set_detail(&self, scale: f32) {
        self.cache.borrow_mut().px = pose_px(scale);
    }

    /// The density poses are rendered at now ([`Models::set_detail`]).
    pub fn detail(&self) -> f32 {
        let px = self.cache.borrow().px;
        if px > 0.0 { px } else { PX }
    }

    /// The head and shoulders of a look as an image ([`BUST`] pixels square, rendered now
    /// whatever the frame's budget; read back from the GPU, so call it once, e.g. when exporting).
    pub fn bust_image(&self, db: &Database, look: &Appearance) -> Option<Image> {
        let look = self.look_of(look);
        let req = PoseReq { look: &look, gear: &Gear::default(), anim: "idle", time: 0.0, once: true, facing: Facing::Down, turn: 0, bust: true };
        let cell = self.pose_with(db, &req, false, PX, false)?;
        let c = self.cache.borrow();
        let page = c.pages.get(cell.page)?;
        let all = page.rt.texture.get_texture_data();
        let r = cell.rect;
        let mut out = Image::gen_image_color(r.w as u16, r.h as u16, Color::new(0.0, 0.0, 0.0, 0.0));
        // (Atlas pages are drawn with a plain 2D camera: rows come back top first.)
        for y in 0..r.h as u32 {
            for x in 0..r.w as u32 {
                out.set_pixel(x, y, all.get_pixel(r.x as u32 + x, r.y as u32 + y));
            }
        }
        Some(out)
    }

    /// A pose rendered whole at a size of its own, outside the atlas, as the pictures a sketch is
    /// made from ([`Still`]): `req`'s pose turned a further `yaw(size)` degrees (`size`: what
    /// the pose covers across, up and from front to back, in its own units; positive turns its
    /// front from the viewer toward the right), seen `elevation` degrees from above, scaled to fit
    /// `fit` image pixels (`pad` pixels of clear room on every side included) by what it draws,
    /// what it holds and wears counted, at most `max_scale` image pixels per world pixel (the
    /// game draws it at one, times its look's size). Rendered now and read back from the GPU:
    /// make it once and keep what is made from it.
    #[allow(clippy::too_many_arguments)]
    pub fn still(&self, db: &Database, req: &PoseReq, yaw: &dyn Fn(Vec3) -> f32, elevation: f32, fit: Vec2, max_scale: f32, pad: u32) -> Option<Still> {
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
        // Image pixels per model unit: fitted, and no more than `max_scale` per world pixel.
        let k = (room.x / size.x).min(room.y / size.y).min(max_scale * l.ppu / PX).max(1e-3);
        let (w, h) = ((size.x * k).ceil() as u32 + 2 * pad, (size.y * k).ceil() as u32 + 2 * pad);
        // The camera looks at the middle of the bounds, from just in front of the nearest point.
        let mid = (lo + hi) / 2.0;
        let target = right * mid.x + down * mid.y + back * hi.z;
        let depth = (hi.z - lo.z).max(1e-3);
        let camera = |rt: Option<&RenderTarget>| Camera3D {
            position: target + back * 1.0,
            target,
            up: Vec3::Y,
            fovy: h as f32 / k,
            aspect: Some(w as f32 / h as f32),
            projection: Projection::Orthographics,
            render_target: rt.cloned(),
            viewport: None,
            z_near: 0.5,
            z_far: 1.5 + depth,
        };
        let feet = vec2((0.0 - mid.x) * k + w as f32 / 2.0, (0.0 - mid.y) * k + h as f32 / 2.0);
        if super::study3d::on() {
            // (Through the scene's pass, as the game draws the pose.)
            let [albedo, normal, depth_px] = super::study3d::live_stills(self, &p.parts, l.def.height.max(4.0) / l.height, camera(None).matrix(), w, h)?;
            return Some(Still { albedo, normal, depth: depth_px, feet, scale: k * PX / l.ppu, z_px: k * (1.0 + depth) });
        }
        let cam = |rt: &RenderTarget| camera(Some(rt));
        let mut c = self.cache.borrow_mut();
        let mats = still_materials(&mut c);
        let body = Mesh { vertices: p.vertices.clone(), indices: l.model.indices.clone(), texture: texture_for(l, req.look, None) };
        let meshes: Vec<&Mesh> = std::iter::once(&body).chain(&p.pieces).chain(p.held.iter().map(|(m, ..)| m)).collect();
        push_camera_state();
        let mut pictures = Vec::new();
        for mat in &mats {
            let rt = render_target_ex(w, h, RenderTargetParams { sample_count: 1, depth: true });
            set_camera(&cam(&rt));
            clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
            gl_use_material(mat);
            for m in &meshes {
                draw_mesh(m);
            }
            gl_use_default_material();
            pictures.push(rt);
        }
        pop_camera_state();
        drop(c);
        // (Render targets drawn with a 3D camera come back bottom row first.)
        let read = |rt: &RenderTarget| {
            let img = rt.texture.get_texture_data();
            let row = img.width as usize * 4;
            let bytes = img.bytes.chunks(row).rev().flatten().copied().collect();
            Image { bytes, ..img }
        };
        Some(Still { albedo: read(&pictures[0]), normal: read(&pictures[1]), depth: read(&pictures[2]), feet, scale: k * PX / l.ppu, z_px: k * (1.0 + depth) })
    }

    /// A contact sheet of `look` as the game draws it: a row per animation, `moments` moments of
    /// it per facing, on `ground` (image pixels, [`PX`] per world pixel; cells of `cell` pixels
    /// with the feet at the same place in each: the middle, three quarters down). Rendered now, whatever the frame's budget.
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(&self, db: &Database, look: &Appearance, gear: &Gear, anims: &[String], facings: &[Facing], moments: usize, ground: Color) -> Option<(Image, (u32, u32))> {
        let look = self.look_of(look);
        let (fw, fh) = self.get(&look.model)?.frame;
        // Room for swings and for what the figure holds.
        // (Room below the feet too: a building's front corner reaches past them.)
        let (cw, ch) = (fw * 2, fh * 2);
        let (cols, rows) = ((facings.len() * moments).max(1) as u32, anims.len().max(1) as u32);
        if cols * cw > 8192 || rows * ch > 8192 {
            return None;
        }
        let mut out = Image::gen_image_color((cols * cw) as u16, (rows * ch) as u16, ground);
        for (r, anim) in anims.iter().enumerate() {
            for (fi, facing) in facings.iter().enumerate() {
                for m in 0..moments {
                    let req = PoseReq { look: &look, gear, anim, time: (m as f32 + 0.5) / moments as f32, once: true, facing: *facing, turn: 0, bust: false };
                    let Some(cell) = self.pose_with(db, &req, false, PX, false) else { continue };
                    // (Read at once: a later pose may reuse the page.)
                    let c = self.cache.borrow();
                    let Some(page) = c.pages.get(cell.page) else { continue };
                    let all = page.rt.texture.get_texture_data();
                    let feet = ivec2(((fi * moments + m) as u32 * cw + cw / 2) as i32, (r as u32 * ch + ch * 3 / 4) as i32);
                    let top_left = feet - ivec2(cell.feet.x as i32, cell.feet.y as i32);
                    for y in 0..cell.rect.h as i32 {
                        for x in 0..cell.rect.w as i32 {
                            let (ox, oy) = (top_left.x + x, top_left.y + y);
                            let px = all.get_pixel(cell.rect.x as u32 + x as u32, cell.rect.y as u32 + y as u32);
                            if px.a > 0.5 && ox >= 0 && oy >= 0 && (ox as u32) < cols * cw && (oy as u32) < rows * ch {
                                out.set_pixel(ox as u32, oy as u32, px);
                            }
                        }
                    }
                }
            }
        }
        Some((out, (cw, ch)))
    }

    /// What to know before using model `id`: its size against what one draw takes, its colours and
    /// colour features, its bones and animations, and for a piece the bones the figures it fits
    /// lack. Lines starting with `!` are problems. None = the model isn't loaded.
    pub fn check(&self, db: &Database, id: &str) -> Option<Vec<String>> {
        let l = self.get(id)?;
        let m = &l.model;
        let mut out = Vec::new();
        let (v, t) = (m.vertices.len(), m.indices.len() / 3);
        // (The scene's pass draws a mesh whole; the old drawing's draws have a size.)
        if super::study3d::on() {
            out.push(format!("{v} vertices, {t} triangles"));
        } else {
            out.push(format!("{}{v} vertices, {t} triangles (one draw takes {DRAW_VERTICES} vertices and {} triangles{})", if oversize(id, m).is_some() { "! " } else { "" }, DRAW_INDICES / 3, if oversize(id, m).is_some() { ": parts of it will be missing" } else { "" }));
        }
        let colors: std::collections::HashSet<[u8; 3]> = l.texture.as_ref().map_or_else(Default::default, |t| t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect());
        out.push(match colors.len() {
            0 => "! no texture and no coloured materials".to_string(),
            n if n > 64 && !l.def.features.is_empty() => format!("! {n} colours in its texture: colour features match exact colours, reduce it to a small palette (32 or fewer)"),
            n => format!("{n} colours"),
        });
        for f in &l.def.features {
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

    /// [`Self::pose`] at density `px` (a portrait: always [`PX`]), within the frame's render
    /// budget or (`budget` false) rendering now; `live`: as meshes to draw live ([`Cell::live`]),
    /// not rendered at all.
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
        let key = PoseKey { model: req.look.model.clone(), colors: hash(&req.look.colors), gear: hash(req.gear), parts: hash(&part_ids), anim: anim.to_string(), frame, facing: req.facing as u8, turn: if req.bust { 0 } else { req.turn }, px: (px * 16.0).round() as u16 };
        if live {
            let mut c = self.cache.borrow_mut();
            let now = c.frame;
            if let Some((cell, stamp)) = c.live.get_mut(&key) {
                *stamp = now;
                return Some(cell.clone());
            }
            if budget && c.live_now >= LIVE_PER_FRAME {
                // Over budget: the nearest moment of the same animation, else the same look facing
                // the same way in another one; a figure never seen before is made all the same (it
                // would be missing for a frame).
                let look = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.facing == key.facing && k.turn == key.turn && k.px == key.px;
                let near = |k: &PoseKey| if k.anim == key.anim { k.frame.abs_diff(key.frame) } else { u32::MAX };
                if let Some(cell) = c.live.iter().filter(|(k, _)| look(k)).min_by_key(|(k, _)| near(k)).map(|(_, (cell, _))| cell.clone()) {
                    return Some(cell);
                }
            }
            c.live_now += 1;
            drop(c);
            let _t = crate::perf::span("pose_live");
            let p = posed(l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time);
            let s = shot(l, req, px, &p);
            let mut cell = cell_of(l, &p, &s, LIVE, Rect::new(0.0, 0.0, s.crop.w, s.crop.h));
            let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
            let near = !req.bust && l.lowest < l.height * 0.1;
            cell.live = Some(std::rc::Rc::new(Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop: s.crop }));
            let mut c = self.cache.borrow_mut();
            c.live_made += 1;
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
        if let Some(cell) = c.poses.get(&key).cloned() {
            c.touch(&cell);
            return Some(cell);
        }
        if budget && c.renders >= RENDERS_PER_FRAME {
            // Over budget: the same pose at another density, else any frame of the same model,
            // colours and facing, to draw meanwhile.
            let same = |k: &PoseKey| k.model == key.model && k.colors == key.colors && k.gear == key.gear && k.parts == key.parts && k.anim == key.anim && k.frame == key.frame && k.facing == key.facing && k.turn == key.turn;
            let other = c.poses.iter().find(|(k, _)| same(k)).or_else(|| c.poses.iter().find(|(k, _)| k.model == key.model && k.colors == key.colors && k.facing == key.facing)).map(|(_, v)| v.clone());
            if let Some(cell) = &other {
                c.touch(cell);
            }
            return other;
        }
        c.renders += 1;
        c.renders_total += 1;
        let _t = crate::perf::span("pose_render");
        let cell = if super::study3d::on() {
            drop(c);
            let cell = self.render_live(l, &parts, carried, db, req, clip_name.as_deref(), time, px);
            c = self.cache.borrow_mut();
            cell
        } else {
            render(&mut c, l, &parts, carried, &|f: &str| self.item(f), db, req, clip_name.as_deref(), time, px)
        };
        c.poses.insert(key, cell.clone());
        Some(cell)
    }

    /// A pose's picture in the atlas as the scene draws a live pose (three dimensions: the
    /// editor's thumbnails and workshops, [`Self::sheet`], [`Self::bust_image`]), laid out as
    /// [`render`] lays it out; without the old pictures' ground shadow (the scene's sun casts it).
    #[allow(clippy::too_many_arguments)]
    fn render_live(&self, l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32, px: f32) -> Cell {
        let p = posed(l, parts, carried, &|f: &str| self.item(f), db, req, clip, time);
        let s = shot(l, req, px, &p);
        let crop = s.crop;
        let whole = Rect::new(0.0, 0.0, crop.w, crop.h);
        let mut cell = cell_of(l, &p, &s, 0, whole);
        let (lo, hi) = p.points().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
        let near = !req.bust && l.lowest < l.height * 0.1;
        let live = Live { parts: p.parts, scale: l.def.height.max(4.0) / l.height, lo, hi, near, bust: req.bust, view: s.cam(l).matrix(), frame: vec2(s.w as f32, s.h as f32), crop };
        let (w, h) = (crop.w as u32, crop.h as u32);
        let picture = super::study3d::live_picture(self, &live, whole, w, h);
        let mut c = self.cache.borrow_mut();
        let (page, rect) = alloc(&mut c, w, h);
        if let Some(picture) = picture {
            let m = premul_material(&mut c);
            push_camera_state();
            set_camera(&page_camera(&c.pages[page].rt));
            gl_use_material(&m);
            draw_texture_ex(&picture, rect.x, rect.y, WHITE, DrawTextureParams { dest_size: Some(vec2(crop.w, crop.h)), ..Default::default() });
            gl_use_default_material();
            pop_camera_state();
        }
        (cell.page, cell.rect) = (page, rect);
        cell
    }

    /// The 3D study: while it collects the scene ([`super::study3d::capturing`]), a pose is an
    /// upright card there instead of a picture drawn now (`src` of its page into `dest`, in the
    /// coordinates drawn in now). Not while another material is in use (the hit flash).
    fn study_card(&self, cell: &Cell, dest: Rect, src: Rect, flip: bool, tint: Color) -> bool {
        if !super::study3d::capturing() || gl_current_material().is_some() {
            return false;
        }
        let Some(texture) = self.cache.borrow().pages.get(cell.page).map(|p| p.rt.texture.clone()) else { return false };
        super::study3d::card(&texture, src, dest, flip, premul(tint), false);
        true
    }

    /// The material poses are drawn with (premultiplied alpha): the 3D scene keeps what is drawn
    /// with it (a figure lying in a bed: `render::study3d::begin`).
    pub fn premultiplied_material(&self) -> Material {
        premul_material(&mut self.cache.borrow_mut())
    }

    /// Draws page `page` of the atlas through `f` (its texture), with premultiplied alpha (the pages
    /// hold premultiplied colours: `tint` is made so), unless another material is in use (the hit
    /// flash's white silhouette, which reads only the alpha: `tint` goes as it is).
    fn drawing(&self, page: usize, tint: Color, f: impl FnOnce(&Texture2D, Color)) {
        let mut c = self.cache.borrow_mut();
        let Some(texture) = c.pages.get(page).map(|p| p.rt.texture.clone()) else { return };
        if gl_current_material().is_some() {
            drop(c);
            return f(&texture, tint);
        }
        let m = premul_material(&mut c);
        drop(c);
        gl_use_material(&m);
        f(&texture, premul(tint));
        gl_use_default_material();
    }

    /// The 3D study (`render/study3d.rs`): model `id` at rest as the scene draws it live instead
    /// of its picture (its `idle` clip's first frame, as [`Assets::draw_prop`](super::Assets::draw_prop)
    /// poses it).
    pub fn still_mesh(&self, id: &str) -> Option<StillMesh> {
        let l = self.get(id)?;
        let look = Appearance { model: id.to_string(), ..Default::default() };
        let gear = Gear::default();
        let req = PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
        let (clip, _, time) = clip_frame(l, &req);
        let world = l.model.pose(clip.as_deref().and_then(|n| l.model.clip(n)), time);
        let mut skinned = Vec::new();
        l.model.skin(&world, &mut skinned);
        let vertices = skinned.iter().zip(&l.model.vertices).map(|((p, n), v)| Vertex { position: *p, uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
        Some(StillMesh {
            vertices,
            indices: l.model.indices.iter().map(|&i| i as u32).collect(),
            texture: texture_for(l, &look, None),
            scale: l.def.height.max(4.0) / l.height,
            yaw: clip.and_then(|n| l.align.get(&n).copied()).unwrap_or(0.0),
            grounded: l.lowest < l.height * 0.1,
        })
    }

    /// A live pose ([`Cell::live`]) drawn: into the scene while it is collected (`feet` in the
    /// coordinates drawn in now, `size` times its size, `lay` how it stands or lies; with another
    /// material in use, as the hit flash in `tint`), else as a picture over `dest` (`part` of the
    /// cell, in its pixels; no flash there).
    #[allow(clippy::too_many_arguments)]
    fn draw_live(&self, live: &std::rc::Rc<Live>, feet: Vec2, size: f32, flip: bool, tint: Color, lay: super::study3d::Lay, dest: Rect, part: Rect) {
        if super::study3d::capturing() {
            super::study3d::figure(live, feet, size, flip, tint, gl_current_material().is_some(), lay);
        } else if gl_current_material().is_none() {
            super::study3d::figure_picture(self, live, dest, part, tint);
        }
    }

    /// Draws a rendered pose with its feet at `feet` (world pixels), `size` times its size.
    pub fn draw(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color) {
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = feet - cell.feet / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(live, feet, size, false, tint, super::study3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.study_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, false, tint) {
            return;
        }
        self.drawing(cell.page, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), ..Default::default() }));
    }

    /// [`Models::draw`], mirrored left to right when `flip` (decorations placed mirrored).
    pub fn draw_flipped(&self, cell: &Cell, feet: Vec2, size: f32, tint: Color, flip: bool) {
        if !flip {
            return self.draw(cell, feet, size, tint);
        }
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let top_left = vec2(feet.x - (cell.rect.w - cell.feet.x) / cell.px * size, feet.y - cell.feet.y / cell.px * size);
        if let Some(live) = &cell.live {
            return self.draw_live(live, feet, size, true, tint, super::study3d::Lay::Stand, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect);
        }
        if self.study_card(cell, Rect::new(top_left.x, top_left.y, dest.x, dest.y), cell.rect, true, tint) {
            return;
        }
        self.drawing(cell.page, tint, |t, tint| draw_texture_ex(t, top_left.x, top_left.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), flip_x: true, ..Default::default() }));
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
                super::study3d::figure_picture(self, live, Rect::new(at.x, at.y, cell.rect.w * kx, cell.rect.h * ky), cell.rect, tint);
            }
            return;
        }
        self.drawing(cell.page, tint, |t, tint| draw_texture_ex(t, at.x, at.y, tint, DrawTextureParams { source: Some(cell.rect), dest_size: Some(vec2(cell.rect.w * kx, cell.rect.h * ky)), ..Default::default() }));
    }

    /// Draws part `part` (fractions of the frame: x, y, w, h) of a rendered pose into `dest`.
    pub fn draw_part(&self, cell: &Cell, part: Rect, dest: Rect, tint: Color) {
        let r = Rect::new(cell.rect.x + cell.base.x, cell.rect.y + cell.base.y, cell.base.w, cell.base.h);
        let src = Rect::new(r.x + part.x * r.w, r.y + part.y * r.h, part.w * r.w, part.h * r.h);
        // (Only what lies in the cell: around it the frame is clear, and the page holds other poses.)
        let Some(inside) = src.intersect(cell.rect) else { return };
        let (kx, ky) = (dest.w / src.w.max(1e-6), dest.h / src.h.max(1e-6));
        let to = Rect::new(dest.x + (inside.x - src.x) * kx, dest.y + (inside.y - src.y) * ky, inside.w * kx, inside.h * ky);
        if let Some(live) = &cell.live {
            // (In the scene: the whole figure where the part puts it, cut off below the part.)
            let feet = vec2(dest.x + (cell.feet.x - src.x) * kx, dest.y + (cell.feet.y - src.y) * ky);
            return self.draw_live(live, feet, kx * cell.px, false, tint, super::study3d::Lay::Cut(to.bottom()), to, inside);
        }
        if self.study_card(cell, to, inside, false, tint) {
            return;
        }
        self.drawing(cell.page, tint, |t, tint| draw_texture_ex(t, to.x, to.y, tint, DrawTextureParams { source: Some(inside), dest_size: Some(to.size()), ..Default::default() }));
    }

    /// Draws a rendered pose turned by `angle` (radians) about `center` (world pixels), as big
    /// as it is drawn standing (a character lying in a bed).
    pub fn draw_rotated(&self, cell: &Cell, center: Vec2, angle: f32, size: f32, tint: Color) {
        // The standard frame's middle at `center`, turned about it.
        let dest = vec2(cell.rect.w, cell.rect.h) / cell.px * size;
        let mid = vec2(cell.base.x + cell.base.w / 2.0, cell.base.y + cell.base.h / 2.0) / cell.px * size;
        if let Some(live) = &cell.live {
            return self.draw_live(live, center, size, false, tint, super::study3d::Lay::Lie { center, angle }, Rect::new(center.x - mid.x, center.y - mid.y, dest.x, dest.y), cell.rect);
        }
        let params = DrawTextureParams { source: Some(cell.rect), dest_size: Some(dest), rotation: angle, pivot: Some(center), ..Default::default() };
        self.drawing(cell.page, tint, |t, tint| draw_texture_ex(t, center.x - mid.x, center.y - mid.y, tint, params));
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
            texture: l.texture.as_ref().map(|t| (t.width, t.height)),
            rigged: l.fitted.is_none() && m.joints.len() >= 2,
        })
    }

    /// Where each colour of model `id`'s texture is on the model at rest: colour -> (average
    /// height, 0 = the feet .. 1 = the top; the number of triangles showing it). Telling the
    /// shades of hair from the same browns of boots, for colour features.
    pub fn texture_heights(&self, id: &str) -> HashMap<[u8; 3], (f32, u32)> {
        let mut out: HashMap<[u8; 3], (f32, u32)> = HashMap::new();
        let Some(l) = self.get(id) else { return out };
        let (Some(t), m) = (&l.texture, &l.model) else { return out };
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
    pub fn texture_image(&self, id: &str) -> Option<&Image> {
        self.get(id)?.texture.as_ref()
    }

    /// Takes an edited definition (height, clips, colour features…) without reading the files
    /// again; its poses render anew. False when the model isn't loaded (a new file: reload).
    pub fn set_def(&mut self, def: &ModelDef) -> bool {
        let Some(l) = self.loaded.get_mut(&def.id).and_then(|s| s.get_mut()).and_then(Option::as_mut) else { return false };
        if l.def == effective(def, l.fitted.as_deref()) {
            return true;
        }
        if l.def.file != def.file || l.def.clip_files != def.clip_files || l.def.shared_clips != def.shared_clips {
            return false;
        }
        if l.def.rig != def.rig {
            // A new fit of the same template is computed from the kept parts; anything else reads
            // the files again.
            let (Some(f), Some(rig)) = (&l.fitted, &def.rig) else { return false };
            if l.def.rig.as_ref().map(|r| &r.template) != Some(&rig.template) {
                return false;
            }
            match f.base.fit_rig(&f.template, rig.turn, &def.nudges()) {
                Ok(m) => l.model = m,
                Err(_) => return false,
            }
            l.long = long_body(&l.model);
        }
        l.height = standing(def, &l.model);
        (l.frame, l.ppu, l.target_y) = layout(def, l.height);
        // A piece shows on other models' poses, and a body's own pieces are part of its poses.
        let pieces = def.part.is_some() || l.def.part != def.part || l.def.parts != def.parts;
        l.def = effective(def, l.fitted.as_deref());
        l.textures.borrow_mut().clear();
        self.cache.borrow_mut().poses.retain(|k, _| !pieces && k.model != def.id);
        true
    }

    /// The atlas texture of a rendered pose, the pose's place in it (texture coordinates 0..1)
    /// and the standard frame's place in the pose (fractions of it): the editor shows it in egui
    /// without copying.
    pub fn cell_texture(&self, cell: &Cell) -> Option<(Texture2D, Rect, Rect)> {
        let c = self.cache.borrow();
        let page = c.pages.get(cell.page)?;
        let r = cell.rect;
        let (pw, ph) = (page.rt.texture.width(), page.rt.texture.height());
        let b = cell.base;
        Some((page.rt.texture.clone(), Rect::new(r.x / pw, r.y / ph, r.w / pw, r.h / ph), Rect::new(b.x / r.w, b.y / r.h, b.w / r.w, b.h / r.h)))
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
                wanted.extend(item_anim(db, gear.weapon.as_ref(), base));
                if gear.weapon.is_none() {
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

    pub fn has_anim(&self, id: &str, anim: &str) -> bool {
        self.get(id).is_some_and(|l| l.def.clip_of(anim).is_some_and(|c| l.model.clip(&c.clip).is_some()))
    }

    /// `RUSTPG2D_MODEL_DEBUG=1`: the first atlas page in the screen's corner (screen camera).
    pub fn debug_draw(&self) {
        if std::env::var_os("RUSTPG2D_MODEL_DEBUG").is_none() {
            return;
        }
        let c = self.cache.borrow();
        if let Some(p) = c.pages.first() {
            draw_rectangle(0.0, 0.0, 512.0, 512.0, Color::new(0.2, 0.3, 0.2, 1.0));
            draw_texture_ex(&p.rt.texture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(512.0, 512.0)), ..Default::default() });
            for cell in c.poses.values().filter(|v| v.page == 0) {
                let k = 512.0 / PAGE as f32;
                draw_rectangle_lines(cell.rect.x * k, cell.rect.y * k, cell.rect.w * k, cell.rect.h * k, 1.0, YELLOW);
                draw_circle((cell.rect.x + cell.feet.x) * k, (cell.rect.y + cell.feet.y) * k, 2.0, RED);
            }
        }
    }

    /// The model's colour features (for the creator and the editor).
    pub fn def(&self, id: &str) -> Option<&ModelDef> {
        self.get(id).map(|l| &l.def)
    }
}

fn hash<T: Hash>(v: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// What is wrong with a model too large for one draw (None = it fits): the rest of its
/// triangles would silently be left out.
pub fn oversize(id: &str, model: &Model) -> Option<String> {
    (model.vertices.len() > DRAW_VERTICES || model.indices.len() > DRAW_INDICES).then(|| {
        format!("model {id}: {} vertices and {} triangles, more than the {DRAW_VERTICES} vertices / {} triangles drawn in one piece: parts of it will be missing", model.vertices.len(), model.indices.len() / 3, DRAW_INDICES / 3)
    })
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
    let files = |d: &'_ ModelDef| std::iter::once(d.file.clone()).chain(d.clip_files.iter().cloned()).chain(d.shared_clips.iter().cloned()).collect::<Vec<_>>();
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
    let load = |def: &ModelDef| -> anyhow::Result<Model> {
        let bytes = read(&def.file).with_context(|| format!("reading {}", def.file))?;
        let mut model = Model::load(&bytes)?;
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
    Ok(core_of(def, model, fitted))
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
    let core = std::sync::Arc::new(ItemCore { points, uvs, colors, indices: model.indices, image: model.texture, len, cov });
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

/// How long the web game works off the loading queue each frame (seconds): it has no threads.
#[cfg(target_arch = "wasm32")]
const WEB_LOADING_SECS: f64 = 0.004;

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
        let thumb = across.max_by(|a, b| (rot * *a).normalize_or_zero().z.total_cmp(&(rot * *b).normalize_or_zero().z))?;
        Some(HandBone { node, parent, thumb })
    };
    let hands = [hand("right"), hand("left")];
    let back = back_bone(&model, &rest);
    let hip = [hip_bone(&model, &rest, false), hip_bone(&model, &rest, true)];
    let height = standing(def, &model);
    let (frame, ppu, target_y) = layout(def, height);
    let long = long_body(&model);
    // (The picture is the core's: the mesh keeps none, or every model's texture was held twice.)
    let texture = model.texture.take();
    let still = (model.clips.is_empty() && model.joints.len() <= 1).then(|| model.bounds());
    let ground = still.filter(|(lo, _)| lo.y < height * 0.1).map(|(lo, hi)| Rect::new(lo.x, lo.z, hi.x - lo.x, hi.z - lo.z));
    let lowest = still.map_or(0.0, |(lo, _)| lo.y);
    Core { def: effective(def, fitted.as_deref()), model, texture, align, hands, back, hip, frame, height, ppu, target_y, fitted, long, ground, lowest }
}

impl Loaded {
    fn of(core: std::sync::Arc<Core>) -> Loaded {
        Loaded { core, textures: RefCell::new(HashMap::new()), binds: RefCell::new(HashMap::new()) }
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
fn clip_frame(l: &Loaded, req: &PoseReq) -> (Option<String>, u32, f32) {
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

/// Building props' shapes and footprints by id, `changed` instead of its copy in `db`.
fn neighbours<'a>(db: &'a Database, changed: Option<&'a crate::defs::PropDef>) -> impl Fn(&str) -> Option<(crate::defs::BuildingShape, [f32; 2])> + 'a {
    move |id: &str| {
        let p = changed.filter(|p| p.id == id).or_else(|| db.prop(id))?;
        Some((p.building.clone()?, p.hitbox))
    }
}

/// Draws into the depth buffer only: a still model's hidden geometry ([`Model::occluder`]).
fn depth_material(c: &mut Cache) -> Material {
    if c.depth_material.is_none() {
        let pipeline = PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, color_write: (false, false, false, false), ..Default::default() };
        let m = load_material(ShaderSource::Wgsl { source: &format!("{VERTEX}{FRAGMENT_DEPTH}") }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).expect("depth shader");
        c.depth_material = Some(m);
    }
    c.depth_material.clone().unwrap()
}

/// How far hidden geometry is pushed away from the camera (model units: a tile).
const OCCLUDER_BIAS: f32 = 0.06;

/// Draws a still model's hidden geometry into the depth buffer (nothing when it has none).
fn draw_occluder(c: &mut Cache, model: &Model, turn: Mat4) {
    if model.occluder.is_empty() {
        return;
    }
    gl_use_material(&depth_material(c));
    // A little farther from the camera than it is: where two joined buildings meet, both draw a
    // hair past the line they meet on, so no crack shows between their pictures.
    let e = ELEVATION.to_radians();
    let away = -vec3(0.0, e.sin(), e.cos()) * OCCLUDER_BIAS;
    let v: Vec<Vertex> = model.occluder.iter().map(|p| Vertex { position: turn.transform_point3(*p) + away, uv: Vec2::ZERO, color: [255; 4], normal: Vec4::ZERO }).collect();
    for chunk in v.chunks(30_000) {
        draw_mesh(&Mesh { vertices: chunk.to_vec(), indices: (0..chunk.len() as u16).collect(), texture: None });
    }
    gl_use_default_material();
}

/// The ground shadow where hidden geometry doesn't cover it: its colour, depth tested.
fn shadow_material(c: &mut Cache) -> Material {
    if c.shadow_material.is_none() {
        let pipeline = PipelineParams { depth_write: false, depth_test: Comparison::LessOrEqual, ..Default::default() };
        let m = load_material(ShaderSource::Wgsl { source: &format!("{VERTEX}{FRAGMENT_SHADOW}") }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).expect("shadow shader");
        c.shadow_material = Some(m);
    }
    c.shadow_material.clone().unwrap()
}

const FRAGMENT_SHADOW: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

const FRAGMENT_DEPTH: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
"#;

/// A still model's mesh at rest for the 3D study ([`Models::still_mesh`]): vertices in model units
/// (x east, y up, z south from its origin), indices, texture, world pixels per model unit, the turn
/// of its clip (radians) and whether it stands on the ground (the ambient shade near it).
pub struct StillMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub texture: Option<Texture2D>,
    pub scale: f32,
    pub yaw: f32,
    pub grounded: bool,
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

const FRAGMENT_ALBEDO: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, in.uv) * in.color;
    if (c.a < 0.5) {
        discard;
    }
    return vec4<f32>(c.rgb, 1.0);
}
"#;

const FRAGMENT_NORMAL: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, in.uv) * in.color;
    if (c.a < 0.5) {
        discard;
    }
    return vec4<f32>(normalize(in.n) * 0.5 + vec3<f32>(0.5), 1.0);
}
"#;

const FRAGMENT_Z: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, in.uv) * in.color;
    if (c.a < 0.5) {
        discard;
    }
    let z = clamp(in.position.z, 0.0, 1.0);
    return vec4<f32>(z, fract(z * 255.0), 0.0, 1.0);
}
"#;

/// The shaders of [`Models::still`]: colours, normals, depth.
fn still_materials(c: &mut Cache) -> [Material; 3] {
    if c.still_materials.is_none() {
        let pipeline = PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, ..Default::default() };
        let make = |f: &str| load_material(ShaderSource::Wgsl { source: &format!("{VERTEX}{f}") }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).expect("still shader");
        c.still_materials = Some([make(FRAGMENT_ALBEDO), make(FRAGMENT_NORMAL), make(FRAGMENT_Z)]);
    }
    c.still_materials.clone().unwrap()
}

fn material(c: &mut Cache) -> Material {
    if c.material.is_none() {
        let pipeline = PipelineParams {
            depth_write: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        };
        let m = load_material(
            ShaderSource::Wgsl { source: &format!("{VERTEX}{FRAGMENT}") },
            MaterialParams { pipeline_params: pipeline, uniforms: vec![UniformDesc::new("LightDir", UniformType::Float3), UniformDesc::new("Shade", UniformType::Float2)], textures: vec![] },
        )
        .expect("model shader");
        c.material = Some(m);
    }
    c.material.clone().unwrap()
}

/// Premultiplied alpha: colours already multiplied by their alpha are laid over what is there
/// (the pages and how they are drawn; a tint drawn with it is premultiplied too, [`premul`]).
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

/// [`FRAGMENT_SOFT`] with premultiplied blending.
fn soft_material(c: &mut Cache) -> Material {
    if c.soft.is_none() {
        let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
        let m = load_material(ShaderSource::Wgsl { source: FRAGMENT_SOFT }, MaterialParams { pipeline_params: pipeline, uniforms: vec![UniformDesc::new("Blur", UniformType::Float1)], textures: vec![] }).expect("soft shadow shader");
        c.soft = Some(m);
    }
    c.soft.clone().unwrap()
}

/// A tint as pages are drawn with it: its colour multiplied by its alpha.
pub fn premul(tint: Color) -> Color {
    Color::new(tint.r * tint.a, tint.g * tint.a, tint.b * tint.a, tint.a)
}

/// The pages an atlas may have.
fn page_cap(c: &Cache) -> usize {
    if c.max_pages == 0 {
        atlas_pages(DEFAULT_ATLAS_MB)
    } else {
        c.max_pages
    }
}

/// The page to clear when all are full: the one drawn from longest ago (the first of equals).
fn pick_page(stamps: &[u64]) -> usize {
    stamps.iter().enumerate().min_by_key(|(_, s)| **s).map_or(0, |(i, _)| i)
}

/// A page cell of `w x h` pixels (a new page, or the page drawn from longest ago cleared when
/// all are full).
fn alloc(c: &mut Cache, w: u32, h: u32) -> (usize, Rect) {
    if w > SOLO_FROM || h > SOLO_FROM {
        return alloc_solo(c, w, h);
    }
    loop {
        // (Never a big pose's own texture: those aren't shelves.)
        if let Some(p) = c.pages.get_mut(c.current).filter(|p| !p.solo) {
            if p.x + w > PAGE {
                p.x = 0;
                p.y += p.row;
                p.row = 0;
            }
            if p.y + h <= PAGE {
                let r = Rect::new(p.x as f32, p.y as f32, w as f32, h as f32);
                p.x += w;
                p.row = p.row.max(h);
                p.stamp = c.frame;
                return (c.current, r);
            }
        }
        if c.pages.iter().filter(|p| !p.solo).count() < page_cap(c) {
            let rt = render_target_ex(PAGE, PAGE, RenderTargetParams { sample_count: 1, depth: false });
            push_camera_state();
            set_camera(&Camera2D { render_target: Some(rt.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, PAGE as f32, PAGE as f32)) });
            clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
            pop_camera_state();
            c.pages.push(Page { rt, x: 0, y: 0, row: 0, stamp: c.frame, solo: false });
            c.current = c.pages.len() - 1;
        } else {
            // Reuse the page drawn from longest ago: its poses render again when needed.
            let shared: Vec<usize> = (0..c.pages.len()).filter(|&i| !c.pages[i].solo).collect();
            let oldest = shared[pick_page(&shared.iter().map(|&i| c.pages[i].stamp).collect::<Vec<_>>())];
            c.evictions += 1;
            c.poses.retain(|_, cell| cell.page != oldest);
            let p = &mut c.pages[oldest];
            (p.x, p.y, p.row) = (0, 0, 0);
            push_camera_state();
            set_camera(&Camera2D { render_target: Some(p.rt.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, PAGE as f32, PAGE as f32)) });
            clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
            pop_camera_state();
            c.current = oldest;
        }
    }
}

/// A texture of its own for a big pose of `w x h` pixels ([`SOLO_FROM`]): a new one, or the one
/// drawn from longest ago when there are [`SOLO_MAX`].
fn alloc_solo(c: &mut Cache, w: u32, h: u32) -> (usize, Rect) {
    let rt = render_target_ex(w, h, RenderTargetParams { sample_count: 1, depth: false });
    push_camera_state();
    set_camera(&Camera2D { render_target: Some(rt.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w as f32, h as f32)) });
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    pop_camera_state();
    let solos: Vec<usize> = (0..c.pages.len()).filter(|&i| c.pages[i].solo).collect();
    let page = Page { rt, x: w, y: 0, row: h, stamp: c.frame, solo: true };
    let at = if solos.len() < SOLO_MAX {
        c.pages.push(page);
        c.pages.len() - 1
    } else {
        let oldest = solos[pick_page(&solos.iter().map(|&i| c.pages[i].stamp).collect::<Vec<_>>())];
        c.evictions += 1;
        c.poses.retain(|_, cell| cell.page != oldest);
        c.pages[oldest] = page;
        oldest
    };
    (at, Rect::new(0.0, 0.0, w as f32, h as f32))
}

/// The colour features of `def` that `look` recolours, with their colours: the look's own
/// colour, else the feature's default.
/// A piece worn on `body` takes the body's default for a feature of the same name before its
/// own (an orc's green skin on the hands of its clothes).
fn feature_colors<'a>(def: &'a ModelDef, look: &Appearance, body: Option<&ModelDef>) -> Vec<(&'a [[u8; 3]], [u8; 3])> {
    let of_body = |name: &str| body.and_then(|b| b.features.iter().find(|f| f.name == name)).and_then(|f| f.default);
    def.features.iter().filter_map(|f| look.colors.get(&f.name).copied().or_else(|| of_body(&f.name)).or(f.default).map(|c| (f.shades.as_slice(), c))).collect()
}

/// The texture of `l` in the colours of `look` (its colour features recoloured).
/// `body`: the model a piece is worn on.
fn texture_for(l: &Loaded, look: &Appearance, body: Option<&ModelDef>) -> Option<Texture2D> {
    let key = hash(&(&look.colors, body.map(|b| &b.id)));
    if let Some(t) = l.textures.borrow().get(&key) {
        return Some(t.clone());
    }
    let mut img = l.texture.clone()?;
    let features = feature_colors(&l.def, look, body);
    if !features.is_empty() {
        super::recolor::recolor(&mut img.bytes, &features);
    }
    let t = model_texture(Some(&img));
    l.textures.borrow_mut().insert(key, t.clone());
    Some(t)
}

/// A model's texture on the graphics card: filtered linearly, with mipmaps (a big texture on a
/// small pose doesn't shimmer), clear texels given the colour beside them (no dark seams where
/// the filter reaches past a part's edge); a plain grey without a picture.
fn model_texture(image: Option<&Image>) -> Texture2D {
    match image {
        Some(img) => {
            let mut img = img.clone();
            img.bleed(4);
            Texture2D::from_image_mipmapped(&img, 6)
        }
        None => Texture2D::from_rgba8(1, 1, &[200, 200, 200, 255]),
    }
}

/// A pose put together for drawing: the body's vertices turned to its facing, the pieces it
/// wears, what it holds or carries (mesh, item id, its far tip), the ground shadow of a still
/// model, the turn, the bones' places, where a camera looks (model units) and the same as meshes
/// with their bones (a live pose: [`LivePart`]).
struct Posed {
    vertices: Vec<Vertex>,
    shadow: Vec<Vertex>,
    pieces: Vec<Mesh>,
    held: Vec<(Mesh, String, Vec3)>,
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
        turn(&mut self.shadow);
        for mesh in self.pieces.iter_mut().chain(self.held.iter_mut().map(|(m, ..)| m)) {
            turn(&mut mesh.vertices);
        }
        for (_, _, tip) in &mut self.held {
            *tip = m.transform_point3(*tip);
        }
        for b in self.parts.iter_mut().flat_map(|p| p.bones.iter_mut()) {
            *b = m * *b;
        }
        self.turn = m * self.turn;
    }

    /// Every point drawn (without the shadow).
    fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.vertices.iter().map(|v| v.position).chain(self.pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(self.held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)))
    }
}

/// Puts a pose together ([`Posed`]) for [`render`] and [`Models::still`].
#[allow(clippy::too_many_arguments)]
fn posed<'a>(l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, items: &dyn Fn(&str) -> Option<&'a ItemMesh>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32) -> Posed {
    let clip_ref = clip.and_then(|n| l.model.clip(n));
    let world = l.model.pose(clip_ref, time);
    let mut skinned = Vec::new();
    l.model.skin(&world, &mut skinned);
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
    // A still model (a building, a cart: no clips, no bones) standing on the ground casts a shadow
    // on it, down and to the right on the screen like the pre-rendered props': its points slid
    // along the sun. One hanging in the air (a torch on a wall) casts none.
    let grounded = || vertices.iter().map(|v| v.position.y).fold(f32::MAX, f32::min) < l.height * 0.1;
    let shadow: Vec<Vertex> = if !req.bust && l.model.clips.is_empty() && l.model.joints.len() <= 1 && grounded() {
        vertices.iter().map(|v| Vertex { position: vec3(v.position.x + v.position.y * SHADOW_RUN.x, 0.0, v.position.z + v.position.y * SHADOW_RUN.y), uv: v.uv, color: [0, 0, 0, 255], normal: v.normal }).collect()
    } else {
        Vec::new()
    };
    // The same as meshes with their bones (a live pose): the body's joints in the pose.
    let body_bones = l.model.joints.iter().zip(&l.model.inverse_bind).map(|(&j, ib)| turn * world[j] * *ib).collect();
    let mut live = vec![LivePart { mesh: FigureMesh::Model(l.def.id.clone()), texture: texture_for(l, req.look, None), bones: body_bones }];
    // The pieces it wears, in the body's pose.
    let pieces: Vec<Mesh> = parts
        .iter()
        .map(|p| {
            let bind = p.binds.borrow_mut().entry(l.def.id.clone()).or_insert_with(|| std::rc::Rc::new(p.model.bind_to(&l.model))).clone();
            p.model.skin_on(&world, &bind, &mut skinned);
            let vertices = skinned
                .iter()
                .zip(&p.model.vertices)
                .map(|((q, n), v)| {
                    let n = turn.transform_vector3(*n);
                    Vertex { position: turn.transform_point3(*q), uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }
                })
                .collect();
            let texture = texture_for(p, req.look, Some(&l.def));
            // (As `Model::skin_on`: a joint the body lacks stays where it was bound.)
            let bones = bind.iter().zip(&p.model.inverse_bind).map(|(b, ib)| turn * b.and_then(|n| world.get(n)).map_or(Mat4::IDENTITY, |w| *w * *ib)).collect();
            live.push(LivePart { mesh: FigureMesh::Model(p.def.id.clone()), texture: texture.clone(), bones });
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
        let hb = (*hb)?;
        let m = world[hb.node];
        let wrist = m.w_axis.truncate();
        let elbow = hb.parent.map_or(wrist - Vec3::Y, |p| world[p].w_axis.truncate());
        let along = (wrist - elbow).normalize_or_zero();
        let grip = wrist + along * (0.07 * l.height / 1.7);
        let axis = Mat3::from_mat4(m).mul_vec3(hb.thumb).normalize_or_zero();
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
    for layer in &layers {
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
            let (m, far, bone) = placed_item_at(spec, mesh, anchor, to_axis, to_front, spec.size * PX / l.ppu);
            live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone] });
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
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, axis, fwd, spec.size * PX / l.ppu);
        live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone] });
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
        let (m, far, bone) = placed_item_at(spec, mesh, anchor, up, out, spec.size * PX / l.ppu);
        live.push(LivePart { mesh: FigureMesh::Item(spec.file.clone()), texture: m.texture.clone(), bones: vec![bone] });
        held.push((m, req.gear.back.clone().unwrap_or_default(), far));
    }
    // A carried prop: its own model, at the figure's scale as it stands on the map, upright in
    // front of the chest between the hands, turned with the figure (the clip's own turn left
    // out: that one only puts the figure's front where `facing` says).
    if let Some(p) = carried.filter(|_| !req.bust) {
        let face = Mat4::from_rotation_y(facing_yaw(req.facing) + extra);
        let (mesh, middle, bone) = carried_prop(p, l, &vertices, &hands3, face);
        live.push(LivePart { mesh: FigureMesh::Rest(p.def.id.clone()), texture: mesh.texture.clone(), bones: vec![bone] });
        held.push((mesh, req.gear.carrying.clone(), middle));
    }
    Posed { vertices, shadow, pieces, held, turn, world, target, parts: live }
}

/// The screen's right, its down and the direction back toward the camera, for a view `e`
/// radians from above (model units).
fn view_axes(e: f32) -> (Vec3, Vec3, Vec3) {
    (Vec3::X, -vec3(0.0, e.cos(), -e.sin()), vec3(0.0, e.sin(), e.cos()))
}

/// Renders one pose into the atlas at density `px` ([`pose_px`]; a portrait at [`PX`]). `carried`:
/// the model of the prop the figure carries ([`crate::hands::carried_model`]).
#[allow(clippy::too_many_arguments)]
fn render<'a>(c: &mut Cache, l: &Loaded, parts: &[&Loaded], carried: Option<&Loaded>, items: &dyn Fn(&str) -> Option<&'a ItemMesh>, db: &Database, req: &PoseReq, clip: Option<&str>, time: f32, px: f32) -> Cell {
    let posed = posed(l, parts, carried, items, db, req, clip, time);
    let s = shot(l, req, px, &posed);
    let Posed { vertices, shadow, pieces, held, turn, .. } = &posed;
    let Shot { w, h, ss, crop, blur, .. } = s;
    let scratch = c
        .scratch
        .entry((w * ss, h * ss))
        .or_insert_with(|| render_target_ex(w * ss, h * ss, RenderTargetParams { sample_count: 1, depth: true }))
        .clone();
    let cam = Camera3D { render_target: Some(scratch.clone()), ..s.cam(l) };
    let mat = material(c);
    push_camera_state();
    set_camera(&cam);
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    draw_occluder(c, &l.model, *turn);
    gl_use_material(&mat);
    let light = vec3(-0.45, 0.75, 0.55).normalize();
    mat.set_uniform("LightDir", light);
    // The ambient shade near the ground (model units), not on portraits nor on what hangs in the air.
    let units = l.height / l.def.height.max(1.0);
    let grounded = !req.bust && l.lowest < l.height * 0.1;
    mat.set_uniform("Shade", if grounded { vec2(GROUND_SHADE_PX * units, GROUND_SHADE) } else { Vec2::ZERO });
    draw_mesh(&Mesh { vertices: vertices.clone(), indices: l.model.indices.clone(), texture: texture_for(l, req.look, None) });
    for m in pieces {
        draw_mesh(m);
    }
    for (mesh, ..) in held {
        draw_mesh(mesh);
    }
    gl_use_default_material();
    // The shadow, flat black in a target of its own (overlapping triangles stay one shade); a
    // joined building's neighbour hides what falls under it.
    let shadow_rt = (!shadow.is_empty()).then(|| {
        let rt = c
            .shadow_scratch
            .entry((w * ss, h * ss))
            .or_insert_with(|| render_target_ex(w * ss, h * ss, RenderTargetParams { sample_count: 1, depth: true }))
            .clone();
        set_camera(&Camera3D { render_target: Some(rt.clone()), ..s.cam(l) });
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        let cast = l.model.indices[..l.model.indices.len() - l.model.shadowless.min(l.model.indices.len())].to_vec();
        if l.model.occluder.is_empty() {
            draw_mesh(&Mesh { vertices: shadow.clone(), indices: cast, texture: None });
        } else {
            draw_occluder(c, &l.model, *turn);
            gl_use_material(&shadow_material(c));
            draw_mesh(&Mesh { vertices: shadow.clone(), indices: cast, texture: None });
            gl_use_default_material();
        }
        rt
    });
    // Into the atlas, premultiplied: the shadow blurred, then the picture over it, each copied down
    // from the supersampled picture (filtered: four of its pixels make one).
    let (page, rect) = alloc(c, crop.w as u32, crop.h as u32);
    set_camera(&page_camera(&c.pages[page].rt));
    // The part of the picture (w x h, drawn turned upside down: render targets' rows) that lands
    // in the crop when its top left corner goes to the cell's `(dx, dy)`, and where it goes.
    let part = |dx: f32, dy: f32| -> Option<(Rect, Vec2)> {
        let (x0, y0) = ((crop.x - dx).max(0.0), (crop.y - dy).max(0.0));
        let (x1, y1) = ((crop.x + crop.w - dx).min(w as f32), (crop.y + crop.h - dy).min(h as f32));
        (x1 > x0 && y1 > y0).then(|| (Rect::new(x0, h as f32 - y1, x1 - x0, y1 - y0), vec2(rect.x + x0 + dx - crop.x, rect.y + y0 + dy - crop.y)))
    };
    let k_ss = ss as f32;
    let copy = |texture: &Texture2D, tint: Color| {
        if let Some((source, to)) = part(1.0, 1.0) {
            let src = Rect::new(source.x * k_ss, source.y * k_ss, source.w * k_ss, source.h * k_ss);
            draw_texture_ex(texture, to.x, to.y, tint, DrawTextureParams { source: Some(src), dest_size: Some(source.size()), flip_y: true, ..Default::default() });
        }
    };
    if let Some(rt) = &shadow_rt {
        let soft = soft_material(c);
        soft.set_uniform("Blur", blur * k_ss);
        gl_use_material(&soft);
        copy(&rt.texture, Color::new(0.0, 0.0, 0.0, SHADOW_ALPHA));
    }
    gl_use_material(&premul_material(c));
    copy(&scratch.texture, WHITE);
    gl_use_default_material();
    pop_camera_state();
    cell_of(l, &posed, &s, page, rect)
}

/// The camera a pose's picture is rendered with ([`render`]): `req`'s view (a portrait's from a
/// little above at the head) of a frame of `fw` x `fh` pixels at `ppu` pixels per model unit
/// looking at `target` (model units), the frame's middle `shift` pixels off the standard
/// frame's: model point -> frame pixel (y down).
#[allow(clippy::too_many_arguments)]
fn pose_camera(l: &Loaded, bust: bool, target: Vec3, fw: u32, fh: u32, ppu: f32, shift: Vec2) -> Camera3D {
    let e = if bust { BUST_ELEVATION } else { ELEVATION }.to_radians();
    let (screen_right, screen_down, back) = view_axes(e);
    let target = target + screen_right * (shift.x / ppu) + screen_down * (shift.y / ppu);
    let span = if bust { l.height * 0.42 } else { fh as f32 / ppu };
    Camera3D {
        position: target + back * 50.0,
        target,
        up: Vec3::Y,
        fovy: span,
        aspect: Some(fw as f32 / fh as f32),
        projection: Projection::Orthographics,
        render_target: None,
        viewport: None,
        z_near: 0.1,
        z_far: 100.0,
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
/// standard frame `w0` x `h0` in it, `left` and `top` of room beside it), how many times larger
/// it is rendered (`ss`), the part of the cell that is kept (`crop`), the shadow's blur, the
/// density's factor and what the figure covers in the standard frame.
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
    ss: u32,
    crop: Rect,
    blur: f32,
    k: f32,
    flo: Vec2,
    fhi: Vec2,
}

/// Lays out pose `p` of `l` at density `px` ([`Shot`]).
fn shot(l: &Loaded, req: &PoseReq, px: f32, p: &Posed) -> Shot {
    let Posed { vertices, shadow, pieces, held, target, .. } = p;
    let target = *target;
    let camera = |fw: u32, fh: u32, ppu: f32, shift: Vec2| pose_camera(l, req.bust, target, fw, fh, ppu, shift);
    // The frame at `k` times the standard frame's density: its size, pixels per model unit, what the
    // figure itself covers in it (without its shadow) and how much it grows each way (left, right,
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
            let points = vertices.iter().chain(shadow.iter()).map(|v| v.position).chain(pieces.iter().flat_map(|m| m.vertices.iter().map(|v| v.position))).chain(held.iter().flat_map(|(m, ..)| m.vertices.iter().map(|v| v.position)));
            for p in points {
                let s = to_px0(p);
                (lo, hi) = (lo.min(s), hi.max(s));
            }
            // (Wide objects, a cart or a market stall, reach further than a figure's arms.)
            let (lo3, hi3) = l.model.bounds();
            let across = (hi3.x - lo3.x).max(hi3.z - lo3.z) * ppu;
            let cap = (l.def.height.max(4.0) * PX * k * 1.5).max(across * 1.2);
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
    // Rendered at twice the cell's pixels each way when that fits (supersampled), then copied down.
    let ss: u32 = if (w.max(h) + 2) * 2 <= RENDER_MAX { 2 } else { 1 };
    let to_px0 = projector(&camera(w0, h0, ppu, Vec2::ZERO), w0, h0);
    // What of the cell (the picture with a clear pixel around it: (w + 2) x (h + 2)) is drawn: the
    // figure with what it wears and holds, the shadow; a pixel more each way. Only that part goes
    // into the atlas (the rest is clear): a person standing in the middle of a roomy frame takes
    // half the room.
    let whole = vec2((w + 2) as f32, (h + 2) as f32);
    let at = vec2(left as f32, top as f32);
    // (The shadow is blurred: a few pixels more around it.)
    let blur = (k * 2.0).max(1.0);
    // (Not a portrait, and not a big pose with a texture of its own: its place there stays as it was.)
    let crop = if req.bust || flo.x > fhi.x || w + 2 > SOLO_FROM || h + 2 > SOLO_FROM {
        Rect::new(0.0, 0.0, whole.x, whole.y)
    } else {
        let (mut lo, mut hi) = (flo + at, fhi + at + vec2(2.0, 2.0));
        for v in shadow.iter() {
            let s = to_px0(v.position) + at + vec2(1.0, 1.0);
            (lo, hi) = (lo.min(s - Vec2::splat(blur)), hi.max(s + Vec2::splat(blur)));
        }
        let (lo, hi) = ((lo - vec2(1.0, 1.0)).floor().max(Vec2::ZERO), (hi + vec2(1.0, 1.0)).ceil().min(whole));
        if hi.x > lo.x && hi.y > lo.y { Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y) } else { Rect::new(0.0, 0.0, whole.x, whole.y) }
    };
    Shot { target, bust: req.bust, ppu, shift, w, h, w0, h0, left, top, ss, crop, blur, k, flo, fhi }
}

impl Shot {
    /// The camera the whole frame is rendered with.
    fn cam(&self, l: &Loaded) -> Camera3D {
        pose_camera(l, self.bust, self.target, self.w, self.h, self.ppu, self.shift)
    }
}

/// The cell of pose `p` laid out as `s` says, at `rect` of atlas page `page`: its feet, head,
/// standard frame, what it covers and the tips of what it holds, in the cell's pixels.
fn cell_of(l: &Loaded, p: &Posed, s: &Shot, page: usize, rect: Rect) -> Cell {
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
    Cell { page, rect, base, feet, head, tips, drawn, px: PX * s.k, live: None }
}

/// How far a still model's shadow reaches per unit of height (across the screen, toward the
/// viewer): the sun stands high in the north-west.
const SHADOW_RUN: Vec2 = Vec2::new(0.55, 0.35);
/// The same shadow for an upright picture, per pixel of its height on the screen: a point that
/// high (`h / cos 30°` above the ground) lands `SHADOW_RUN * that` along the ground, seen 30°
/// from above (toward the viewer: down by its sine).
pub const SHADOW_SHEAR: Vec2 = Vec2::new(0.55 / 0.866_025_4, 0.35 * 0.5 / 0.866_025_4);
/// How dark the ground shadow of still models is (the look study's variant C: strong, and soft
/// at its edges).
const SHADOW_ALPHA: f32 = 0.8;
/// The ambient shade where a model meets the ground: how high it reaches (world pixels) and how
/// much darker the ambient light is at the very bottom.
const GROUND_SHADE_PX: f32 = 10.0;
const GROUND_SHADE: f32 = 0.45;

/// A camera drawing into an atlas page in its texture's own pixels (y down as sampled).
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
    (Mesh { vertices, indices: p.model.indices.clone(), texture: texture_for(p, &Appearance::default(), None) }, centre, bone)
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
    let texture = mesh.texture.borrow_mut().get_or_insert_with(|| model_texture(mesh.image.as_ref())).clone();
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
        let skin = ColorFeature { name: "skin".into(), shades: vec![[195, 152, 90]], colors: vec![], default: Some([194, 152, 120]) };
        let hair = ColorFeature { name: "hair".into(), shades: vec![[249, 187, 47]], colors: vec![], default: None };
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
    fn a_piece_takes_the_bodys_default_colour_before_its_own() {
        let skin = |default| crate::defs::ColorFeature { name: "skin".into(), shades: vec![[224, 172, 132]], colors: vec![], default };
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

    #[test]
    fn the_atlas_clears_the_page_drawn_from_longest_ago() {
        // Page 0 was filled first but its poses are drawn every frame: page 1 goes.
        assert_eq!(pick_page(&[90, 12, 40]), 1);
        assert_eq!(pick_page(&[7, 7, 9]), 0);
        assert_eq!(pick_page(&[]), 0);
        // Sizes: 16 MB pages, clamped to 32..=512 MB.
        assert_eq!(atlas_pages(DEFAULT_ATLAS_MB), 8);
        assert_eq!(atlas_pages(1), 2);
        assert_eq!(atlas_pages(10_000), 32);
        assert_eq!(page_cap(&Cache::default()), 8);
    }

    /// Poses are rendered at the step of density at or a little under what the view draws them
    /// at: 720p (2.1 screen pixels a world pixel: 2), 1080p (3.2: 4) and from 1440p on (4.2: 4).
    #[test]
    fn poses_follow_the_views_density() {
        let upright = |h: f32| crate::render::iso::normal_scale(h * 16.0 / 9.0, h) * crate::render::iso::UPRIGHT;
        assert_eq!(pose_px(upright(720.0)), PX);
        assert_eq!(pose_px(upright(1080.0)), 4.0);
        assert_eq!(pose_px(upright(1440.0)), 4.0);
        assert_eq!(pose_px(upright(2160.0)), 4.0);
        assert_eq!(pose_px(0.5), PX, "never under the standard frame's");
        assert_eq!(pose_px(100.0), PX_STEPS[PX_STEPS.len() - 1], "nor over the last step");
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
        db.items.push(with("sword", Weapon::melee(2, 0.4)));
        // The SRD's spear: versatile, not two-handed, but long.
        db.items.push(with("spear", Weapon { reach: 1.9, ..Weapon::melee(2, 0.5) }));
        let gear = |id: &str| Gear { weapon: Some(id.into()), ..Default::default() };
        assert_eq!(sheathed(&db, &gear("sword"), "idle"), Some("sword"));
        assert_eq!(sheathed(&db, &gear("sword"), "attack_1h"), None, "attacking: in the hand");
        assert_eq!(sheathed(&db, &gear("spear"), "idle"), None);
    }
}
