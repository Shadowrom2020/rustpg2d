//! 3D models posed for drawing. A pose (model, colours, gear, animation frame, facing) is put
//! together once: the skinned model, the pieces it wears, the held items' models at its hands and
//! a carried prop's model in front, turned to its facing for the isometric view (30° from above,
//! portraits 20°). The world in three dimensions draws it live ([`Cell::live`]: its meshes and
//! their bones go into the scene, `render/scene3d/`), as do the game's windows (portraits, the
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
use crate::model::{hold_rotation, Model, MANNEQUIN};

mod buildings;
mod clothed;
mod detail;
mod fitted;
mod gear;
mod info;
mod items;
mod loading;
mod orbit;
mod pictures;
mod posed;
mod stills;
mod textures;
#[cfg(test)]
mod tests;

use buildings::*;
use clothed::*;
use detail::*;
use fitted::fit_of;
pub use fitted::Seat;
pub(crate) use posed::*;
pub use gear::*;
pub use info::*;
pub use items::*;
pub use loading::*;
pub use orbit::*;
pub use pictures::*;
pub use posed::{bone_across, BoneAcross};
pub use stills::*;
pub use textures::*;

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

/// Size of a bust render (image pixels, square).
pub const BUST: u32 = 64;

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
    /// The clip's pose after the live one and how far on the way to it the figure is (0 to 1): it is
    /// drawn between them ([`super::moving`]). None at the end of a clip and for a portrait.
    pub next: Option<(std::rc::Rc<Live>, f32)>,
    /// The clip is played once ([`PoseReq::once`]).
    pub once: bool,
}

impl Cell {
    /// The live pose drawn part `t` of the way to `next`, the pose after it, with the places the cell names (hands, tips, chest).
    fn toward(&mut self, next: &Cell, t: f32) {
        let Some(live) = next.live.clone() else { return };
        self.next = Some((live, t));
        // (Each cell measures from its own corner: from the feet they agree.)
        let (a, b) = (self.feet, next.feet);
        let mix = |p: Vec2, q: Vec2| (p - a).lerp(q - b, t) + a;
        self.head = self.head.zip(next.head).map(|(p, q)| mix(p, q)).or(self.head);
        for ((id, p), (other, q)) in self.tips.iter_mut().zip(&next.tips).filter(|(p, q)| p.0 == q.0) {
            debug_assert_eq!(id, other);
            *p = mix(*p, *q);
        }
        for k in 0..2 {
            self.grips[k] = mix(self.grips[k], next.grips[k]);
            self.hands[k] = self.hands[k].lerp(next.hands[k], t);
        }
        self.chest = self.chest.lerp(next.chest, t);
    }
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
    /// Its sheet of cloth in the pose ([`super::cloth`]): `bones` has it as the body alone carries it (a live pose) or hanging at rest
    /// (a picture). None for most.
    pub cloth: Option<std::rc::Rc<super::cloth::PoseCloth>>,
    /// A number for its mesh: which piece's cloth is whose from frame to frame.
    pub key: u64,
}

impl LivePart {
    /// A mesh with its bones, no cloth on it.
    pub fn new(mesh: FigureMesh, texture: Option<Texture2D>, bones: Vec<Mat4>) -> LivePart {
        let key = hash(&mesh);
        LivePart { mesh, texture, bones, sway: None, cloth: None, key }
    }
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
    /// The way the figure faces (radians about the vertical, a clip's own turn left out), what it plays and how far through it it is (0 to 1).
    pub yaw: f32,
    pub clip: String,
    pub moment: f32,
    /// Its standing height (model units).
    pub stand: f32,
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

/// A loaded model: what was read from its files and worked out once ([`Core`], shared with the
/// other owners of the same model in this process, see [`super::shared`]) and this owner's
/// textures and binds made from it.
struct Loaded {
    core: std::sync::Arc<Core>,
    textures: RefCell<HashMap<u64, Texture2D>>,
    /// A piece's joints as nodes of the bodies it was worn on (by body id; [`Model::bind_to`]).
    binds: RefCell<HashMap<String, std::rc::Rc<Vec<Option<usize>>>>>,
    /// A piece's sheet: how near its points may come to the limbs of the bodies it was worn on ([`super::cloth::room_of`]; by body).
    rooms: RefCell<HashMap<String, std::rc::Rc<Vec<f32>>>>,
    /// A piece's sheet as it was moved for a body by hand, with the fit it was made for ([`Loaded::grid_on`]; by body).
    sheets: RefCell<HashMap<String, (Mat4, std::sync::Arc<super::cloth::Grid>)>>,
    /// Its texture made ready for the card where the model was made (a building's, where it was
    /// built: [`Levels::of`]), taken by the first frame that draws it, which only uploads it; None:
    /// made when first drawn.
    levels: RefCell<Option<Levels>>,
    /// The texture it shares with other buildings ([`SharedPage`]); None: it has one of its own.
    page: Option<std::sync::Arc<SharedPage>>,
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
    /// Turn per clip that makes it face the front (radians); which of them are drawn with it: [`turn_of`].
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
    /// Its highest point, and how far it reaches to each side of its middle (as `lowest`).
    highest: f32,
    half: f32,
    /// The masks of its colour features that have one ([`crate::defs::ColorFeature::mask`]), read
    /// where the model loads; and what was wrong with the masks it couldn't use (the model check).
    masks: Vec<FeatureMask>,
    mask_notes: Vec<String>,
    /// A building's windows as its mesh has them ([`crate::building::Pane`]).
    panes: Vec<crate::building::Pane>,
    /// Its build by bone scaling ([`ModelDef::bone_scales`]): per scaled node, the matrix its
    /// world transform is multiplied by for skinning ([`Core::skin_world`]).
    shape: Vec<(usize, Mat4)>,
    /// Its sway chains ([`ModelDef::sway`], the bones named `Sway…`); None without any.
    rig: Option<super::sway::Rig>,
    /// Its cloth as a sheet of points ([`super::cloth::sheet_of`]: a skirt, a cloak), its mesh hung on it; None without any.
    grid: Option<std::sync::Arc<super::cloth::Grid>>,
    /// Its texture's texels per world pixel where the mesh shows it largest ([`texel_density`],
    /// at its own size), 0 without a texture or a measure: the levels the view never shows are
    /// left out of its texture by this ([`super::detail`]).
    texels: f32,
    /// Its picture's shorter side (pixels), 0 without one.
    picture_side: u32,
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

/// The project's models and their rendered poses.
///
/// Loaded all at once ([`Models::load`], the editor: in parallel), or on demand ([`Models::lazy`],
/// the game): what the map needs before its first frame ([`Models::need`], side by side), the rest
/// beside the frame (threads), and anything asked
/// for before it arrived when it is asked for. Either way every question about a model gets the
/// same answer: one not loaded yet is loaded then.
#[derive(Default)]
pub struct Models {
    /// The models by id and the held items' models by file ([`Models::get`] and [`Models::item`] ask it).
    store: Store,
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

impl Models {
    /// Forgets every rendered pose (an item model's marks changed), and the items lying on the
    /// ground made from them.
    pub fn clear_poses(&self) {
        let mut c = self.cache.borrow_mut();
        c.forget(|_| true);
        c.live.clear();
        drop(c);
        self.lying.borrow_mut().clear();
    }

    pub fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// The model a look is drawn as (its own, else the mannequin), without loading it: a model of
    /// the project not loaded yet counts as its own (it is drawn once it has arrived; one that
    /// failed to load is the mannequin). Sizes by race need no more ([`Self::look_of`] loads it).
    pub fn look_model<'a>(&self, a: &'a Appearance) -> &'a str {
        if self.loaded_or_awaited(&a.model) {
            &a.model
        } else {
            MANNEQUIN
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
}

fn hash<T: Hash>(v: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

impl Loaded {
    fn of(core: std::sync::Arc<Core>) -> Loaded {
        Loaded { core, textures: RefCell::new(HashMap::new()), binds: RefCell::new(HashMap::new()), rooms: RefCell::new(HashMap::new()), sheets: RefCell::new(HashMap::new()), levels: RefCell::new(None), page: None, picture: RefCell::new(None), lets_go: false, drawn_most: 1.0, recipes: RefCell::new(HashMap::new()) }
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
