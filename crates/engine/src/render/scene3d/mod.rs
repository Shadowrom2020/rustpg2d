//! The world as a 3D scene (0.39.0, *In three dimensions*): the one way the game, the editor's map
//! view draw what stands on a map.
//!
//! While [`Game::draw`](crate::runtime::Game::draw) (or the editor's map view) walks what stands
//! on the map in its depth order (between [`begin`] and [`finish`], [`set_anchor`] for each thing),
//! what would be drawn as a picture is collected instead: 3D props and buildings as their meshes
//! ([`prop`]), blocks as boxes ([`block`]), figures and 3D items on the ground as their live poses
//! ([`figure`]), props drawn as pictures as upright cards ([`card`]), lit windows' panes ([`pane`]),
//! and whatever else is drawn flat then
//! (arrows, flying spells, the hit flash, a figure in a bed, crops: `gfx::scene::begin_capture`)
//! as triangles in the upright plane of what it belongs to. [`finish`] draws them through
//! `gfx::scene` (meshes kept on the card, one draw per model with its copies as instances, a depth
//! buffer, a shadow map from the sun) into a picture of its own and lays it over the screen. The
//! camera is the isometric view's own projection ([`view_matrix`]): a mesh lands on the pixel where
//! its rendered picture would.
//!
//! The ground is part of the scene (`3d-ground`): its chunks with their materials and blended
//! edges ([`ground`], the 2D ground's own shader functions), shaded where the sun's shadow falls.
//! What the frame draws flat on the ground meanwhile (flat decorations, ground shadows, the fish)
//! goes into a picture the screen's size ([`flats_begin`]), laid into the terrain under everything
//! standing. What is marked on the ground (a fight's tiles and path, zones, traps, the editor's grid
//! and tools) is drawn after the scene, over everything standing. The ground stays flat:
//! heights (hills) would need the flats as decals on a heightfield instead of a screen picture,
//! and the picking with them. What stands on a deck (a pier, a bridge: `crate::decks`) is raised
//! whole by [`raise`] after its [`set_anchor`]; its depth key stays the flat map's.
//!
//! What the depth order decided by hand, the depth buffer decides, with two exceptions that keep
//! the look of the pictures drawn before 0.39: what is faded over the hero (a roof, a wall) is drawn after everything, blended
//! once (its shadow stays: a house's shadow doesn't go when the hero walks behind it); and a flat thing (a card) drawn after another one in the depth
//! order, or standing inside a prop drawn before it (a peddler on his sack), is pushed toward the
//! camera just far enough to be in front of it ([`card_bias`]), as the order drew it.
//!
//! Options (the environment):
//! `RUSTPG_3D_AA` = `msaa` (4x), `ss` (drawn twice as large each way) or `none`;
//! `RUSTPG_3D_SHADOWS=0` / `1`; `RUSTPG_3D_SHADOW_SIZE` (texels a side, 2048); `RUSTPG_3D_REFLECTIONS=0` / `1`
//! (what stands at the water mirrored in it). Without them the player's choices in the
//! Options (*Shadows*, *Smoothing*, *Water reflections*: [`set_choices`]) count, else a graphics card draws with MSAA,
//! shadows and reflections, a software renderer without any (the user's decisions of
//! 2026-12-06 and 2026-12-09).
//!
//! Water (`render::water`): a material with a water look is drawn by the ground's `surface` as water;
//! with reflections on and water in view, what stands is drawn a second time mirrored through the water's
//! plane into a picture of half the screen's size the water reads ([`finish`]); the lamps' streaks on the
//! water go into the glow, added after the light map ([`draw_glow`]).
//!
//! What the pointer marks (the game) or what is selected (the editor's map view) is outlined
//! (0.42, [`outline`]): its meshes, figure or card are drawn a second time after the scene into a
//! mask (`gfx::scene::Kind::Outline`, whole, whatever stands in front of it; a card by its picture's
//! opaque shape), and [`draw_outline`] lays a line a few screen pixels wide round the mask's shapes
//! over the finished screen (an edge pass in WGSL over the part of the screen they cover), so the
//! line follows the shape drawn, turned or not, at any zoom. Up to three colours at once, one a
//! channel of the mask.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gfx::material::{BlendFactor, BlendState, BlendValue, Equation};
use gfx::prelude::*;
use gfx::scene::{Instance, Kind, Scene, SceneDraw, SceneFrame, SceneMesh, Smoothing};

use super::{cloth, ground, interior, iso, lighting, model, moving, sway, water, Assets};

mod capture;
mod cover;
mod finish;
mod pictures;
mod sky;
#[cfg(test)]
mod tests;

pub use capture::*;
pub use cover::*;
pub use finish::*;
pub use pictures::*;
pub use sky::*;

/// Reads option `name` from the environment.
fn option(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The scene's options (the module's docs).
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub smoothing: Smoothing,
    pub shadows: bool,
    pub shadow_size: u32,
    /// What stands at or over water is mirrored in it (`render::water`).
    pub reflections: bool,
}

/// The player's choices in the Options (`Settings::shadows`, `smoothing`, `reflections`; None: the
/// device's).
type Choices = (Option<bool>, Option<bool>, Option<bool>);

/// The player's choices of *Shadows*, *Smoothing* and *Water reflections* (Options › Graphics;
/// None: the device's default). The environment's options still go first.
pub fn set_choices(shadows: Option<bool>, smoothing: Option<bool>, reflections: Option<bool>) {
    CHOICES.set((shadows, smoothing, reflections));
}

/// Sets only the reflections' choice (None: the device's default), the others kept: the
/// autoplay's `reflections on|off|auto`.
pub fn set_reflections(reflections: Option<bool>) {
    CHOICES.with(|c| c.set((c.get().0, c.get().1, reflections)));
}

/// The environment's and the device's options: smoothing, shadows and reflections (None: not
/// said), whether the device takes them, the shadow map's size.
type BaseOptions = (Option<Smoothing>, Option<bool>, Option<bool>, bool, u32);

/// The options: the environment's, else the player's choices ([`set_choices`]), else a graphics
/// card's defaults (MSAA, shadows), or none of either on a software renderer. The device is asked once drawing is set up (the adapter
/// is known then).
pub fn options() -> Options {
    static BASE: std::sync::OnceLock<BaseOptions> = std::sync::OnceLock::new();
    let (aa, shadows, reflections, full, shadow_size) = *BASE.get_or_init(|| {
        // (Tests take the card's defaults on any adapter: their kept pictures are the same on a
        // card and on a software renderer, as CI's.)
        let full = crate::paths::under_test().is_some() || !(gfx::ready() && gfx::scene::software_adapter());
        let aa = match option("RUSTPG_3D_AA").as_deref() {
            Some("ss") => Some(Smoothing::Super2),
            Some("none") => Some(Smoothing::None),
            Some("msaa") => Some(Smoothing::Msaa4),
            _ => None,
        };
        let shadows = option("RUSTPG_3D_SHADOWS").map(|v| v != "0");
        let reflections = option("RUSTPG_3D_REFLECTIONS").map(|v| v != "0");
        let size = option("RUSTPG_3D_SHADOW_SIZE").and_then(|v| v.parse().ok()).unwrap_or(2048).clamp(256, 4096);
        (aa, shadows, reflections, full, size)
    });
    let (chosen_shadows, chosen_smoothing, chosen_reflections) = CHOICES.get();
    Options {
        smoothing: aa.unwrap_or(if chosen_smoothing.unwrap_or(full) { Smoothing::Msaa4 } else { Smoothing::None }),
        shadows: shadows.or(chosen_shadows).unwrap_or(full),
        shadow_size,
        reflections: reflections.or(chosen_reflections).unwrap_or(full),
    }
}

/// How many colours of outline a frame has at once (a channel of the mask each: red, green, blue).
pub const OUTLINE_COLOURS: usize = 3;

/// An outline's line: how wide, in screen pixels (in a window 720 pixels high; it grows with the
/// window, as the interface does).
const OUTLINE_PX: f32 = 2.0;

thread_local! {
    static CAPTURING: Cell<bool> = const { Cell::new(false) };
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static CHOICES: Cell<Choices> = const { Cell::new((None, None, None)) };
}

/// What the scene keeps for who draws it: a game's own (`runtime::look`), the thread's for the editor's map view and the
/// pictures of assets. The player's choices, the passes with the meshes of the one's assets, the frame being collected and
/// what the last one drew. (The pipelines are the context's: `gfx::scene::prepare`.)
#[derive(Default)]
pub struct Own {
    choices: Choices,
    capturing: bool,
    capture: Option<Capture>,
    state: Option<State>,
    layers: Layers,
    lamps: LampsNow,
    indoor: IndoorNow,
    indoors: bool,
    drawn: Vec<DrawnFigure>,
    shapes: Shapes,
}

/// Puts `o` in place on this thread and what was there into `o`.
pub fn exchange(o: &mut Own) {
    use std::mem::swap;
    o.choices = CHOICES.replace(o.choices);
    o.capturing = CAPTURING.replace(o.capturing);
    o.indoors = INDOORS.replace(o.indoors);
    CAPTURE.with_borrow_mut(|c| swap(c, &mut o.capture));
    STATE.with_borrow_mut(|s| swap(s, &mut o.state));
    LAYERS.with_borrow_mut(|l| swap(l, &mut o.layers));
    LAMPS_NOW.with_borrow_mut(|l| swap(l, &mut o.lamps));
    INDOOR_NOW.with_borrow_mut(|i| swap(i, &mut o.indoor));
    DRAWN.with_borrow_mut(|d| swap(d, &mut o.drawn));
    SHAPES.with_borrow_mut(|s| swap(s, &mut o.shapes));
}

/// Lets go of the scene, its layers, the models' shapes and what was drawn ([`super::release`]):
/// the next frame that draws a scene makes them again.
pub(crate) fn release() {
    CAPTURE.with(|c| c.borrow_mut().take());
    STATE.with(|s| s.borrow_mut().take());
    LAYERS.with(|l| *l.borrow_mut() = Layers::default());
    SHAPES.with(|s| *s.borrow_mut() = (0, HashMap::new()));
    DRAWN.with(|d| d.borrow_mut().clear());
}

/// The shadows as the `status` line says them: `on`, `off` (the Options, a software renderer: the
/// ground patches under what stands instead).
pub fn shadows_said() -> &'static str {
    if options().shadows {
        "on"
    } else {
        "off"
    }
}

/// The smoothing as the `status` line says it: `msaa` (4x), `ss` (drawn twice as large), `none`.
pub fn smoothing_said() -> &'static str {
    match options().smoothing {
        Smoothing::Msaa4 => "msaa",
        Smoothing::Super2 => "ss",
        Smoothing::None => "none",
    }
}

/// Right, up and back toward the camera (world: x east, y up, z south) of the isometric view.
fn camera_axes() -> (Vec3, Vec3, Vec3) {
    let e = model::ELEVATION.to_radians();
    let turn = Mat3::from_rotation_y(-model::ISO_TURN);
    (turn * Vec3::X, turn * vec3(0.0, e.cos(), -e.sin()), turn * vec3(0.0, e.sin(), e.cos()))
}

/// How far from the view's middle (world pixels along the view) the depth buffer reaches.
const DEPTH_REACH: f32 = 16384.0;

/// The isometric view as a 3D camera (wgpu's clip space): world point (x, h, y) — `h` pixels
/// above ground point (x, y) — lands where [`iso::View::to_screen`] puts (x, y), `h * HEIGHT`
/// upright pixels higher, as a pose rendered 30° from above shows it.
pub fn view_matrix(v: &iso::View) -> Mat4 {
    let (right, up, back) = camera_axes();
    let us = v.upright_scale();
    let target = vec3(v.target.x, 0.0, v.target.y);
    let (sx, sy) = (2.0 * us / v.screen.x, 2.0 * us / v.screen.y);
    let row = |a: Vec3, k: f32, add: f32| vec4(a.x * k, a.y * k, a.z * k, -a.dot(target) * k + add);
    Mat4::from_cols(row(right, sx, 0.0), row(up, sy, 0.0), row(back, -0.5 / DEPTH_REACH, 0.5), vec4(0.0, 0.0, 0.0, 1.0)).transpose()
}

/// The sun's camera (wgpu's clip space) over ground `region` (world pixels) and everything from
/// `bottom` (0, or below the ground: a chasm's floor) up to `top` pixels above it, looking along
/// `-sun`; and how many depth units a world pixel is.
fn light_matrix(sun: Vec3, region: Rect, bottom: f32, top: f32) -> (Mat4, f32) {
    let d = sun.normalize();
    let across = vec3(-d.z, 0.0, d.x);
    let right = if across.length() < 1e-3 { Vec3::X } else { across.normalize() };
    let up = d.cross(right);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (x, z) in [(region.x, region.y), (region.right(), region.y), (region.x, region.bottom()), (region.right(), region.bottom())] {
        for y in [bottom, top] {
            let p = vec3(x, y, z);
            let q = vec3(p.dot(right), p.dot(up), p.dot(d));
            (lo, hi) = (lo.min(q), hi.max(q));
        }
    }
    let size = (hi - lo).max(Vec3::splat(1.0));
    let row = |a: Vec3, k: f32, add: f32| vec4(a.x * k, a.y * k, a.z * k, add);
    let m = Mat4::from_cols(
        row(right, 2.0 / size.x, -(lo.x + hi.x) / size.x),
        row(up, 2.0 / size.y, -(lo.y + hi.y) / size.y),
        row(d, -1.0 / size.z, hi.z / size.z),
        vec4(0.0, 0.0, 0.0, 1.0),
    )
    .transpose();
    (m, 1.0 / size.z)
}

/// Models whose still meshes aren't made for the scene yet (shapes for the see-through cover,
/// meshes on the card), of `ids`: what [`prepare_models`] makes.
pub fn models_unprepared(generation: u64, ids: &[String]) -> Vec<String> {
    let drawing = gfx::ready();
    SHAPES.with(|c| {
        let c = c.borrow();
        STATE.with(|st| {
            let st = st.borrow();
            let meshed = |id: &String| st.as_ref().is_some_and(|st| st.generation == generation && st.meshes.contains_key(id));
            ids.iter().filter(|id| !(c.0 == generation && c.1.contains_key(*id)) || (drawing && !meshed(id))).cloned().collect()
        })
    })
}

/// What [`prepare_models`] makes of one model on a thread: its id, still geometry and texture
/// made ready (see [`model::StillJob::make_all`]).
pub type ModelMade = (String, model::StillGeometry, Option<model::StillTexture>);

/// Makes ahead what the first frame that draws models `ids` would make (a map being entered,
/// behind its fade): their shapes for the see-through cover ([`model_cover`]) and, with drawing
/// set up, their meshes and textures on the graphics card. The CPU work (the models posed and
/// skinned, their textures' mipmaps) is done side by side on threads; only the uploads here.
/// Those made already are left.
pub fn prepare_models(models: &model::Models, generation: u64, ids: &[String]) {
    let _t = crate::perf::span("prepare_models");
    let jobs: Vec<(String, model::StillJob)> = models_unprepared(generation, ids).into_iter().filter_map(|id| Some((id.clone(), models.still_job(&id)?))).collect();
    let made: Vec<ModelMade> = crate::threads::run_side_by_side(&jobs, crate::threads::threads_now(), &|(id, job)| {
        let (g, t) = job.make_all();
        (id.clone(), g, t)
    });
    for m in made {
        adopt_model(models, generation, m);
    }
}

/// Lets go of what the scene made of models `ids` (their meshes on the card, their shapes): they were built again
/// ([`super::Assets::rebuild_building`]) and are made anew when they are drawn next.
pub fn forget_models(ids: &[String]) {
    SHAPES.with(|c| c.borrow_mut().1.retain(|id, _| !ids.contains(id)));
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.meshes.retain(|id, _| !ids.contains(id));
        }
    });
}

/// Takes in one model made ahead ([`ModelMade`]: on a thread beside the frame): its shape, and
/// with drawing set up its mesh and texture sent to the card.
pub fn adopt_model(models: &model::Models, generation: u64, (id, g, texture): ModelMade) {
    SHAPES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != generation {
            *c = (generation, HashMap::new());
        }
        c.1.entry(id.clone()).or_insert_with(|| Shape::of(&g).map(Rc::new));
    });
    if !gfx::ready() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = State::new();
        }
        let Some(st) = s.as_mut() else { return };
        if st.generation != generation {
            st.meshes.clear();
            st.boxes.clear();
            st.figure_meshes.clear();
            st.generation = generation;
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = st.meshes.entry(id) {
            let m = model::StillMesh { texture: models.adopt_still_texture(slot.key(), texture), vertices: g.vertices, indices: g.indices, scale: g.scale, yaw: g.yaw, grounded: g.grounded, parts: g.parts };
            slot.insert(Entry::of(m).map(Rc::new));
        }
    });
}

/// `RUSTPG_PERF`: says `draw step=pipeline_on_the_spot ms=N pass=PASS n=N` when the pass drawn since
/// `before` (the count of pipelines made on the spot then, and the time) had to make or wait for
/// pipelines of its own.
fn on_the_spot(pass: &str, before: (usize, f64)) {
    let n = gfx::scene::made_on_the_spot() - before.0;
    if n > 0 && crate::perf::on() {
        crate::perf::step("draw", "pipeline_on_the_spot", (crate::sys::now_secs() - before.1) * 1000.0, &format!("pass={pass} n={n}"));
    }
}

/// Makes the scene's pipelines ahead (`gfx::scene::prepare`: on threads beside the loading): those of the smoothing chosen now
/// and the one-sample ones (the shadow map, the water's reflections, figures drawn as pictures).
/// Nothing without drawing set up.
pub fn prepare_pipelines() {
    if !gfx::ready() {
        return;
    }
    let n = options().smoothing.samples();
    let samples: Vec<u32> = if n == 1 { vec![1] } else { vec![n, 1] };
    if let Err(e) = gfx::scene::prepare(SHADER, &samples) {
        crate::say!(Scene, "the scene's shader: {e}");
    }
}

/// A mesh of the scene: a model's, with its texture and how it stands.
#[derive(Clone)]
struct Entry {
    mesh: Rc<SceneMesh>,
    triangles: u64,
    texture: Option<Texture2D>,
    bounds: Bounds,
    grounded: bool,
    /// Its parts drawn apart: their indices and their own boxes.
    parts: Vec<(std::ops::Range<u32>, Bounds)>,
}

impl Entry {
    /// A still mesh sent to the graphics card.
    fn of(m: model::StillMesh) -> Option<Entry> {
        let bounds = Bounds::of(&m)?;
        let parts = m
            .parts
            .iter()
            .map(|r| {
                let mut it = m.indices.get(r.start as usize..r.end as usize).unwrap_or(&[]).iter().map(|&i| m.vertices[i as usize].position);
                let first = it.next().unwrap_or(Vec3::ZERO);
                let (lo, hi) = it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
                (r.clone(), Bounds { lo, hi, ..bounds })
            })
            .collect();
        Some(Entry { mesh: Rc::new(SceneMesh::new(&m.vertices, &m.indices)), triangles: m.indices.len() as u64 / 3, texture: m.texture, bounds, grounded: m.grounded, parts })
    }
}

/// What lives from frame to frame: the pass, the meshes made so far.
struct State {
    scene: Scene,
    /// Models' meshes by id (None: no mesh), for the assets' generation.
    meshes: HashMap<String, Option<Rc<Entry>>>,
    generation: u64,
    /// The models' texture detail the meshes' textures were taken at ([`model::Models::detail_stamp`]).
    detail: u64,
    /// A unit box per block picture (texture, its source rectangle).
    boxes: HashMap<(usize, [i32; 4]), Rc<SceneMesh>>,
    card_quad: Rc<SceneMesh>,
    ground_quad: Rc<SceneMesh>,
    /// What was drawn flat, placed in the scene: made again each frame.
    loose: Rc<SceneMesh>,
    /// One clear texel: the cells of no ground, a layer with nothing on it.
    nothing: Texture2D,
    /// Live figures' meshes ([`model::FigureMesh`]; None: not loaded) with their triangles.
    figure_meshes: HashMap<model::FigureMesh, Option<(Rc<SceneMesh>, u64)>>,
    /// The pass figures are drawn into pictures with (the interface: [`figure_picture`]), with
    /// pictures of its own.
    pictures: Option<Scene>,
    /// The pass the scene is drawn mirrored with, into the water's reflections (`render::water`).
    mirror: Option<Scene>,
    /// The last frame's glow (the lamps' streaks on water), until [`draw_glow`] adds it.
    glow: Option<Texture2D>,
    /// The last frame's outline's mask, the part of the screen it covers and its colours, until
    /// [`draw_outline`] draws the line.
    outline: Option<(Texture2D, Rect, Vec<Color>)>,
    /// The colours and the part of the screen of the outline the last frame drew (for tests).
    outlined: Option<(Vec<Color>, Rect)>,
    /// The outline's edge pass ([`EDGE_SHADER`]), made the first time it is drawn.
    edge: Option<Option<Material>>,
    /// Adds the glow over the screen.
    add: Material,
    composite: Material,
    /// The last frame's pictures (tests read them).
    picture: Option<Texture2D>,
    marks: Option<Texture2D>,
    last: Stats,
    frames: u64,
    /// What the shadow map was last drawn of (what casts and the sun; the bones) and in which frame.
    shadow_keys: Option<(u64, u64)>,
    shadow_frame: u64,
    /// Frames that drew the shadow map since frame `shadow_since` (`[perf]`).
    shadow_draws: u64,
    shadow_since: u64,
}

/// How many frames apart at most the shadow map is drawn again when only figures' bones moved.
const BONES_EVERY: u64 = 3;

/// FNV-1a over words, turned a little each step (the shadow map's keys: fast, nothing allocated).
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn words(&mut self, w: &[u64]) {
        for &x in w {
            self.0 = (self.0 ^ x).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29);
        }
    }

    fn floats(&mut self, f: &[f32]) {
        for x in f {
            self.words(&[x.to_bits() as u64]);
        }
    }
}

/// One draw of the frame: a mesh (`part`: only those of its indices), its texture, its
/// instances, its kind and whether it casts a shadow.
struct Group {
    mesh: Rc<SceneMesh>,
    texture: Option<Texture2D>,
    instances: std::ops::Range<u32>,
    kind: Kind,
    casts: bool,
    part: Option<std::ops::Range<u32>>,
}

/// Blocks of one picture: its unit box, its texture, whether they are see-through, whether they
/// cast no shadow, their instances.
type BoxGroup = (Rc<SceneMesh>, Option<Texture2D>, bool, bool, Vec<Instance>);

/// What the last frame drew (`[perf] scene3d …`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub solids: usize,
    pub models: usize,
    pub blocks: usize,
    pub cards: usize,
    /// Pieces drawn flat and placed in the scene (arrows, spells, the hit flash, a bed's sleeper).
    pub loose: usize,
    /// Props and blocks drawn see-through (faded over the hero).
    pub faded: usize,
    pub panes: usize,
    /// Live figures (skinned meshes) and their bones.
    pub figures: usize,
    pub bones: usize,
    pub draws: usize,
    pub triangles: u64,
    pub mesh_mb: f64,
    pub target_mb: f64,
    /// The ground's chunks drawn with their materials (0: the ground was drawn before, on the
    /// screen, and only shaded here).
    pub chunks: usize,
    /// The shadow map was drawn (not the last one's kept).
    pub shadow_drawn: bool,
    /// Lamps lighting the surfaces from their side ([`lamps`]).
    pub lamps: usize,
    /// The map has water (`render::water`) and it was in view.
    pub water: bool,
    /// Lights casting shadows inside a building ([`indoor`]).
    pub casters: usize,
    /// What stands at the water was drawn mirrored into its reflections.
    pub mirrored: bool,
    /// The vertices of the chasms' walls drawn (`render::chasm`).
    pub chasm_vertices: usize,
}

/// Premultiplied alpha (the scene's picture over the screen).
const PREMULTIPLIED: BlendState = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));

impl State {
    fn new() -> Option<State> {
        let scene = match Scene::new(SHADER) {
            Ok(s) => s,
            Err(e) => {
                crate::say!(Scene, "the scene's shader: {e}");
                return None;
            }
        };
        let v = |p: Vec3, uv: Vec2, n: Vec3| Vertex { position: p, uv, color: [255; 4], normal: vec4(n.x, n.y, n.z, 0.0) };
        let card_quad = SceneMesh::new(&[v(vec3(0.0, 0.0, 0.0), vec2(0.0, 0.0), Vec3::Z), v(vec3(1.0, 0.0, 0.0), vec2(1.0, 0.0), Vec3::Z), v(vec3(1.0, 1.0, 0.0), vec2(1.0, 1.0), Vec3::Z), v(vec3(0.0, 1.0, 0.0), vec2(0.0, 1.0), Vec3::Z)], &[0, 1, 2, 0, 2, 3]);
        let ground_quad = SceneMesh::new(&[v(vec3(0.0, 0.0, 0.0), Vec2::ZERO, Vec3::Y), v(vec3(1.0, 0.0, 0.0), vec2(1.0, 0.0), Vec3::Y), v(vec3(1.0, 0.0, 1.0), Vec2::ONE, Vec3::Y), v(vec3(0.0, 0.0, 1.0), vec2(0.0, 1.0), Vec3::Y)], &[0, 1, 2, 0, 2, 3]);
        let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
        let composite = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).ok()?;
        let added = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One);
        let add = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams { pipeline_params: PipelineParams { color_blend: Some(added), alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)), ..Default::default() }, uniforms: vec![], textures: vec![] }).ok()?;
        Some(State {
            scene,
            meshes: HashMap::new(),
            generation: 0,
            boxes: HashMap::new(),
            card_quad: Rc::new(card_quad),
            ground_quad: Rc::new(ground_quad),
            loose: Rc::new(SceneMesh::new(&[], &[])),
            nothing: Texture2D::from_rgba8(1, 1, &[0, 0, 0, 0]),
            figure_meshes: HashMap::new(),
            pictures: None,
            mirror: None,
            glow: None,
            outline: None,
            outlined: None,
            edge: None,
            add,
            composite,
            picture: None,
            marks: None,
            last: Stats::default(),
            frames: 0,
            shadow_keys: None,
            shadow_frame: 0,
            shadow_draws: 0,
            shadow_since: 0,
            detail: 0,
        })
    }

    fn entry(&mut self, models: &model::Models, id: &str) -> Option<Rc<Entry>> {
        self.meshes
            .entry(id.to_string())
            .or_insert_with(|| {
                let _t = crate::perf::span("scene_mesh");
                Entry::of(models.still_mesh(id)?).map(Rc::new)
            })
            .clone()
    }

    /// A live figure's mesh, uploaded when first drawn.
    fn figure_mesh(&mut self, models: &model::Models, key: &model::FigureMesh) -> Option<(Rc<SceneMesh>, u64)> {
        self.figure_meshes
            .entry(key.clone())
            .or_insert_with(|| {
                let (vertices, indices) = models.figure_mesh(key)?;
                Some((Rc::new(SceneMesh::new_skinned(&vertices, &indices)), indices.len() as u64 / 3))
            })
            .clone()
    }

    fn unit_box(&mut self, texture: Option<&Texture2D>, src: Rect) -> Rc<SceneMesh> {
        let key = (texture.map_or(0, |t| t.key()), [src.x, src.y, src.w, src.h].map(|v| (v * 16.0) as i32));
        self.boxes
            .entry(key)
            .or_insert_with(|| {
                let (tw, th) = texture.map_or((1.0, 1.0), |t| (t.width().max(1.0), t.height().max(1.0)));
                let (u0, v0, u1, v1) = (src.x / tw, src.y / th, (src.x + src.w) / tw, (src.y + src.h) / th);
                // The top: the picture's top band (a wall's beam or coping), as `iso::draw_block`.
                let vt = (src.y + (src.h / 8.0).max(1.0)) / th;
                let mut vertices = Vec::new();
                let mut indices = Vec::new();
                let mut face = |corners: [Vec3; 4], uv: [Vec2; 4], n: Vec3| {
                    let base = vertices.len() as u32;
                    for (p, t) in corners.into_iter().zip(uv) {
                        vertices.push(Vertex { position: p, uv: t, color: [255; 4], normal: vec4(n.x, n.y, n.z, 0.0) });
                    }
                    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                };
                let picture = [vec2(u0, v0), vec2(u1, v0), vec2(u1, v1), vec2(u0, v1)];
                let (a, b) = (-0.5, 0.5);
                // South (seen from the left foot to the right), east, north, west: top edge first.
                face([vec3(a, 1.0, b), vec3(b, 1.0, b), vec3(b, 0.0, b), vec3(a, 0.0, b)], picture, Vec3::Z);
                face([vec3(b, 1.0, b), vec3(b, 1.0, a), vec3(b, 0.0, a), vec3(b, 0.0, b)], picture, Vec3::X);
                face([vec3(b, 1.0, a), vec3(a, 1.0, a), vec3(a, 0.0, a), vec3(b, 0.0, a)], picture, -Vec3::Z);
                face([vec3(a, 1.0, a), vec3(a, 1.0, b), vec3(a, 0.0, b), vec3(a, 0.0, a)], picture, -Vec3::X);
                face([vec3(a, 1.0, a), vec3(b, 1.0, a), vec3(b, 1.0, b), vec3(a, 1.0, b)], [vec2(u0, v0), vec2(u1, v0), vec2(u1, vt), vec2(u0, vt)], Vec3::Y);
                Rc::new(SceneMesh::new(&vertices, &indices))
            })
            .clone()
    }
}

/// A matrix as the instance's columns.
fn cols(m: Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Whether a tint draws see-through (faded over the hero).
fn see_through(tint: Color) -> bool {
    tint.a < 0.999
}

/// The scene shader's globals ([`SHADER`]'s `Globals`).
#[derive(Clone)]
struct Globals {
    view_proj: [f32; 16],
    light: [f32; 16],
    key: [f32; 4],
    sun: [f32; 4],
    shade: [f32; 4],
    sky: [f32; 4],
    /// The ground's light from below; w: the map's width in world pixels on a map with chasms
    /// (else 0: `chasm_past_edge`).
    earth: [f32; 4],
    /// The key light's colour; w: the map's height in world pixels on a map with chasms.
    key_color: [f32; 4],
    camera: [f32; 4],
    /// The materials' clock (`_Time.x`), one over the picture's width and height (pixels).
    time: [f32; 4],
    /// The light map's ambient colour and how many lamps follow.
    ambient: [f32; 4],
    /// The picture's pixel -> the ground point the light map shows there: origin and x step, y step.
    to_ground: [[f32; 4]; 2],
    /// Three rows a lamp ([`LAMPS`]): (under it x, y, its circle's radius, its height), (its
    /// colour, its strength), (its circle's middle x, y, how much it lights from its side, -).
    lamps: [[f32; 4]; 3 * LAMPS],
    /// The water's rows (`render::water::globals`).
    water: [[f32; 4]; 6],
    /// Inside a building ([`indoor`]): how many patches and casters follow.
    indoor: [f32; 4],
    /// Three rows a window's patch of daylight ([`PATCHES`]): (its corner x, y, its first edge x,
    /// y), (its second edge x, y, how soft its edges are, -), (its colour, its strength).
    patches: [[f32; 4]; 3 * PATCHES],
    /// Six rows a light casting shadows inside ([`super::interior::CASTERS`]): its camera's matrix
    /// (four columns), (its part of the shadow map: left, width; a texel there, the depth bias),
    /// (1 a lamp, 2 a patch; which one of those the shader has).
    casters: [[f32; 4]; 6 * super::interior::CASTERS],
}

impl Globals {
    /// All zero (the frames that draw without a sun, lamps or water fill in what they use).
    fn zero() -> Globals {
        Globals {
            view_proj: [0.0; 16],
            light: [0.0; 16],
            key: [0.0; 4],
            sun: [0.0; 4],
            shade: [0.0; 4],
            sky: [0.0; 4],
            earth: [0.0; 4],
            key_color: [0.0; 4],
            camera: [0.0; 4],
            time: [0.0; 4],
            ambient: [0.0; 4],
            to_ground: [[0.0; 4]; 2],
            lamps: [[0.0; 4]; 3 * LAMPS],
            water: [[0.0; 4]; 6],
            indoor: [0.0; 4],
            patches: [[0.0; 4]; 3 * PATCHES],
            casters: [[0.0; 4]; 6 * super::interior::CASTERS],
        }
    }

    /// As the shader reads them (the engine has no bytemuck: the numbers one by one).
    fn bytes(&self) -> Vec<u8> {
        let parts: [&[f32]; 11] = [&self.view_proj, &self.light, &self.key, &self.sun, &self.shade, &self.sky, &self.earth, &self.key_color, &self.camera, &self.time, &self.ambient];
        let rows = self.to_ground.iter().chain(&self.lamps).chain(&self.water).chain(std::iter::once(&self.indoor)).chain(&self.patches).chain(&self.casters).flat_map(|r| r.iter());
        parts.iter().flat_map(|p| p.iter()).chain(rows).flat_map(|f| f.to_ne_bytes()).collect()
    }
}

/// The scene's shader: the models' light (a warm key light over a sky and ground ambient, darker
/// near the ground, as the pose shader before 0.39 lit them) on the live meshes, with the sun's shadow map;
/// cards as their pictures, shaded where a shadow falls on them; the ground plane as a shade;
/// what was drawn flat as it was drawn; see-through meshes blended; lit panes as marks.
pub(super) const SHADER: &str = concat!(include_str!("../shaders/scene.wgsl"), include_str!("../shaders/ground.wgsl"), include_str!("../shaders/water.wgsl"));

/// Adds the last frame's glow (the lamps' streaks on the water) over the screen: called after the
/// light map is multiplied in, so the night doesn't dim them. Once a frame; nothing when the frame
/// had none.
pub fn draw_glow() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(st) = s.as_mut() else { return };
        let Some(glow) = st.glow.take() else { return };
        push_camera_state();
        set_default_camera();
        gl_use_material(&st.add);
        draw_texture_ex(&glow, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(screen_width(), screen_height())), ..Default::default() });
        gl_use_default_material();
        pop_camera_state();
    });
}

/// The outline's edge pass: over the part of the screen the outlined things cover, the mask's
/// shapes (a channel each) grown by the line's width less themselves, in the channel's colour (red
/// over green over blue), with a thin dark rim outside it that keeps it readable on light ground.
/// `Texel`: one over the mask's width and height, the line's width in the mask's pixels, the mask's
/// pixels a screen pixel.
const EDGE_SHADER: &str = include_str!("../shaders/outline.wgsl");

/// Draws the line round what the last frame outlined ([`outline`]) over the screen: called after
/// the frame's light, weather and grade (the night doesn't dim it, nor does it show in a save's
/// picture when called after that is taken). Once a frame; nothing when the frame outlined nothing.
pub fn draw_outline() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(st) = s.as_mut() else { return };
        let Some((mask, rect, colours)) = st.outline.take() else { return };
        st.outlined = Some((colours.clone(), rect));
        let edge = st.edge.get_or_insert_with(|| {
            let uniforms = ["Texel", "ColorA", "ColorB", "ColorC"].map(|n| UniformDesc::new(n, UniformType::Float4)).to_vec();
            let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
            load_material(ShaderSource::Wgsl { source: EDGE_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms, textures: vec![] }).map_err(|e| crate::say!(Scene, "the outline's shader: {e}")).ok()
        });
        let Some(edge) = edge.clone() else { return };
        let (sw, sh) = (screen_width().max(1.0), screen_height().max(1.0));
        let f = mask.width() / sw;
        let width = OUTLINE_PX * (sh / 720.0).clamp(1.0, 3.0);
        // (The part of the screen the shapes cover, grown by the line and its rim.)
        let pad = width + 3.0;
        let (x0, y0) = ((rect.x - pad).max(0.0).floor(), (rect.y - pad).max(0.0).floor());
        let (x1, y1) = ((rect.right() + pad).min(sw).ceil(), (rect.bottom() + pad).min(sh).ceil());
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let colour = |k: usize| colours.get(k).map_or([0.0; 4], |c| [c.r, c.g, c.b, c.a]);
        edge.set_uniform("Texel", [1.0 / mask.width().max(1.0), 1.0 / mask.height().max(1.0), width * f, f]);
        edge.set_uniform("ColorA", colour(0));
        edge.set_uniform("ColorB", colour(1));
        edge.set_uniform("ColorC", colour(2));
        push_camera_state();
        set_default_camera();
        let before = gl_current_material();
        gl_use_material(&edge);
        draw_texture_ex(&mask, x0, y0, WHITE, DrawTextureParams { dest_size: Some(vec2(x1 - x0, y1 - y0)), source: Some(Rect::new(x0 * f, y0 * f, (x1 - x0) * f, (y1 - y0) * f)), ..Default::default() });
        match before {
            Some(m) => gl_use_material(&m),
            None => gl_use_default_material(),
        }
        pop_camera_state();
    });
}

/// The colours the last frame outlined in and the part of the screen it covers (`None`: nothing
/// outlined): for tests.
pub fn outlined_last() -> Option<(Vec<Color>, Rect)> {
    STATE.with(|s| s.borrow().as_ref().and_then(|st| st.outline.as_ref().map(|(_, r, c)| (c.clone(), *r)).or_else(|| st.outlined.clone())))
}

/// The water as the `status` line says it (`water=`): `reflections` (what stands at the water was
/// mirrored in it last frame), `plain` (water in view, without them: the Options or the device),
/// `-` (no water in view).
pub fn water_said() -> &'static str {
    let s = last_stats();
    if s.mirrored {
        "reflections"
    } else if s.water {
        "plain"
    } else {
        "-"
    }
}

/// The last frame's picture of the scene (premultiplied; tests).
pub fn last_picture() -> Option<Texture2D> {
    STATE.with(|s| s.borrow().as_ref().and_then(|s| s.picture.clone()))
}

/// What the last frame drew.
pub fn last_stats() -> Stats {
    STATE.with(|s| s.borrow().as_ref().map(|s| s.last).unwrap_or_default())
}

/// The last frame's lit panes' marks, when it had any (tests).
pub fn last_marks() -> Option<Texture2D> {
    STATE.with(|s| s.borrow().as_ref().and_then(|s| s.marks.clone()))
}
