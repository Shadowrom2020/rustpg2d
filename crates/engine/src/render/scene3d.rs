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

use super::{iso, model};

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
static CHOICES: std::sync::Mutex<(Option<bool>, Option<bool>, Option<bool>)> = std::sync::Mutex::new((None, None, None));

/// The player's choices of *Shadows*, *Smoothing* and *Water reflections* (Options › Graphics;
/// None: the device's default). The environment's options still go first.
pub fn set_choices(shadows: Option<bool>, smoothing: Option<bool>, reflections: Option<bool>) {
    *CHOICES.lock().unwrap_or_else(|e| e.into_inner()) = (shadows, smoothing, reflections);
}

/// Sets only the reflections' choice (None: the device's default), the others kept: the
/// autoplay's `reflections on|off|auto`.
pub fn set_reflections(reflections: Option<bool>) {
    CHOICES.lock().unwrap_or_else(|e| e.into_inner()).2 = reflections;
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
    let (chosen_shadows, chosen_smoothing, chosen_reflections) = *CHOICES.lock().unwrap_or_else(|e| e.into_inner());
    Options {
        smoothing: aa.unwrap_or(if chosen_smoothing.unwrap_or(full) { Smoothing::Msaa4 } else { Smoothing::None }),
        shadows: shadows.or(chosen_shadows).unwrap_or(full),
        shadow_size,
        reflections: reflections.or(chosen_reflections).unwrap_or(full),
    }
}

/// A 3D prop where it stands.
struct Solid {
    model: String,
    origin: Vec2,
    yaw: f32,
    flip: bool,
    tint: Color,
    seq: u32,
    /// Only this part of the model ([`model::StillMesh::parts`]: a round room's sector).
    part: Option<usize>,
    /// Lying flat on the ground under everything standing ([`lying`]).
    lie: bool,
    /// How far its top sways in the wind (world pixels; 0 still: [`prop_in_wind`]).
    wind: f32,
}

/// A block (a wall piece, a counter) as a box.
struct Block {
    texture: Option<Texture2D>,
    src: Rect,
    footprint: Rect,
    height: f32,
    tint: Color,
    seq: u32,
}

/// An upright picture: `uv` of `texture` (u0, v0, u1, v1; u swapped when mirrored) over the
/// screen rectangle `screen` (pixels), standing at the ground point `anchor`.
struct CardReq {
    texture: Texture2D,
    uv: [f32; 4],
    screen: Rect,
    anchor: Vec2,
    tint: Color,
    straight: bool,
    /// Where it came among what was drawn flat ([`Capture::slots`]).
    slot: u32,
}

/// A lit window's pane: its corners (bottom left, bottom right, top left; world, y up) and the
/// lit picture's `uv` of `texture`, at `strength`.
struct PaneReq {
    corners: [Vec3; 3],
    texture: Texture2D,
    uv: Rect,
    strength: f32,
}

struct Capture {
    view: iso::View,
    anchor: Vec2,
    /// What [`set_anchor`] said so far, in order: the depth order's (the anchor of number `n` is
    /// `anchors[n - 1]`; 0: before the first, the view's middle).
    anchors: Vec<Vec2>,
    /// How high each of them stands on what is walked on ([`raise`]; world pixels), by number as
    /// `anchors`: empty while nothing is raised.
    lifts: Vec<f32>,
    /// What was drawn flat, in the order it was drawn, by slot: a card takes one, and what is
    /// drawn flat between two cards one (the triangles `gfx::scene` keeps carry it as their tag);
    /// each slot's number in the depth order.
    slots: Vec<u32>,
    solids: Vec<Solid>,
    blocks: Vec<Block>,
    cards: Vec<CardReq>,
    panes: Vec<PaneReq>,
    figures: Vec<FigureReq>,
    /// The things in the depth order that cast no shadow ([`casts_no_shadow`]), by number.
    quiet: std::collections::HashSet<u32>,
    /// The things outlined ([`outline`]), by number: the channel of the mask (its colour in
    /// `colours`).
    outlined: HashMap<u32, usize>,
    /// The outlines' colours, a channel of the mask each ([`OUTLINE_COLOURS`] at most).
    colours: Vec<Color>,
}

/// How many colours of outline a frame has at once (a channel of the mask each: red, green, blue).
pub const OUTLINE_COLOURS: usize = 3;

/// An outline's line: how wide, in screen pixels (in a window 720 pixels high; it grows with the
/// window, as the interface does).
const OUTLINE_PX: f32 = 2.0;

/// How a live figure stands or lies ([`figure`]; places in the coordinates drawn in).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lay {
    Stand,
    /// Standing, nothing of it below the line at `y` (sitting without a clip of its own).
    Cut(f32),
    /// Lying on its back, its middle at `center`, its head where the picture's top points when
    /// turned by `angle` (radians, as `DrawTextureParams::rotation`).
    Lie { center: Vec2, angle: f32 },
}

/// A live figure ([`figure`]): its pose, its feet on the screen (pixels) and the anchor it was
/// drawn at, its size, how it stands or lies (on the screen), mirrored, tinted, as the hit flash.
struct FigureReq {
    live: Rc<model::Live>,
    feet: Vec2,
    anchor: Vec2,
    size: f32,
    flip: bool,
    tint: Color,
    flash: bool,
    lay: Lay,
    seq: u32,
    /// Who it is ([`super::sway::owner`]): its cloth swings on from frame to frame.
    owner: Option<u64>,
}

impl Capture {
    fn seq(&self) -> u32 {
        self.anchors.len() as u32
    }

    /// Number `seq`'s anchor.
    fn anchor_of(&self, seq: u32) -> Vec2 {
        seq.checked_sub(1).and_then(|k| self.anchors.get(k as usize)).copied().unwrap_or(self.view.target)
    }

    /// How high number `seq` is raised ([`raise`]).
    fn lift_of(&self, seq: u32) -> f32 {
        seq.checked_sub(1).and_then(|k| self.lifts.get(k as usize)).copied().unwrap_or(0.0)
    }

    /// What is drawn flat from now on goes into a slot of its own.
    fn open_slot(&mut self) {
        self.slots.push(self.seq());
        gfx::scene::capture_tag(self.slots.len() as u32 - 1);
    }
}

thread_local! {
    static CAPTURING: Cell<bool> = const { Cell::new(false) };
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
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

/// Whether what stands is being collected for the scene now (between [`begin`] and [`finish`]).
pub fn capturing() -> bool {
    CAPTURING.with(|c| c.get())
}

/// Starts collecting the scene of view `view`. What is drawn flat from now on is kept for it too:
/// plain drawing, and drawing with one of `materials` (how each was meant to look: the pose
/// pages' premultiplied material, the hit flash's silhouette).
pub fn begin(view: iso::View, materials: &[(&Material, gfx::scene::Look)]) {
    gfx::scene::begin_capture(materials);
    let mut c = Capture { view, anchor: view.target, anchors: Vec::new(), lifts: Vec::new(), slots: Vec::new(), solids: Vec::new(), blocks: Vec::new(), cards: Vec::new(), panes: Vec::new(), figures: Vec::new(), quiet: Default::default(), outlined: HashMap::new(), colours: Vec::new() };
    c.open_slot();
    // (What was laid on the ground from a model while the flats were drawn: under everything.)
    let lying = LAYERS.with(|l| std::mem::take(&mut l.borrow_mut().lying));
    c.solids.extend(lying.into_iter().map(|(model, origin, yaw, flip, tint)| Solid { model, origin, yaw, flip, tint, seq: 0, part: None, lie: true, wind: 0.0 }));
    CAPTURE.with(|k| *k.borrow_mut() = Some(c));
    CAPTURING.with(|c| c.set(true));
}

/// What is drawn next stands at ground point `feet` (the upright camera's anchor): the next
/// thing in the depth order.
pub fn set_anchor(feet: Vec2) {
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            c.anchor = feet;
            c.anchors.push(feet);
            c.open_slot();
        }
    });
}

/// What is drawn for the thing of the last [`set_anchor`] casts no shadow from the sun (a prop
/// whose [`crate::defs::PropDef::shadow`] is off: a door in its wall, a window's glow): its mesh,
/// box or card is left out of the shadow map.
pub fn casts_no_shadow() {
    with_capture(|c| {
        let seq = c.seq();
        c.quiet.insert(seq);
    });
}

/// What is drawn for the thing of the last [`set_anchor`] is outlined in `colour` (its meshes, its
/// figure, its card's opaque shape: [`draw_outline`] draws the line after the frame). A frame has
/// [`OUTLINE_COLOURS`] colours at most; a thing outlined in a further one takes the last.
pub fn outline(colour: Color) {
    with_capture(|c| {
        let seq = c.seq();
        let channel = match c.colours.iter().position(|k| *k == colour) {
            Some(k) => k,
            None if c.colours.len() < OUTLINE_COLOURS => {
                c.colours.push(colour);
                c.colours.len() - 1
            }
            None => OUTLINE_COLOURS - 1,
        };
        c.outlined.insert(seq, channel);
    });
}

/// What is drawn for the thing of the last [`set_anchor`] stands `h` world pixels above the ground,
/// on something walked on ([`crate::defs::PropDef::walk_on`]: a pier's deck, a bridge): its mesh,
/// box, figure, card and what is drawn flat for it go up that far, its shadow with it.
pub fn raise(h: f32) {
    if h == 0.0 {
        return;
    }
    with_capture(|c| {
        let n = c.anchors.len();
        if n > 0 {
            c.lifts.resize(n, 0.0);
            c.lifts[n - 1] = h;
        }
    });
}

fn with_capture(f: impl FnOnce(&mut Capture)) {
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            f(c);
        }
    });
}

/// 3D model `model` standing with its origin at ground point `origin` (world pixels), turned
/// `yaw` radians (its facing), mirrored as a decoration placed mirrored, tinted (its alpha: how
/// see-through it is drawn).
pub fn prop(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    prop_in_wind(model, origin, yaw, flip, tint, 0.0);
}

/// [`prop`] swaying in the wind ([`crate::defs::PropDef::wind`]): its top `wind` world pixels to
/// and fro, less the lower a point is, its foot still (`vs_main`'s `swayed`); still on a map lit
/// *Indoors* ([`set_indoors`]).
pub fn prop_in_wind(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color, wind: f32) {
    with_capture(|c| {
        let seq = c.seq();
        c.solids.push(Solid { model: model.to_string(), origin, yaw, flip, tint, seq, part: None, lie: false, wind });
    });
}

/// [`prop`], only part `part` of the model ([`model::StillMesh::parts`]: a round room's sector,
/// whole or as a kerb), standing in the depth order as a thing of its own.
pub fn prop_part(model: &str, part: usize, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    with_capture(|c| {
        let seq = c.seq();
        c.solids.push(Solid { model: model.to_string(), origin, yaw, flip, tint, seq, part: Some(part), lie: false, wind: 0.0 });
    });
}

/// A block on `footprint` (world pixels) `height` high, `src` of `texture` (pixels) on its faces.
pub fn block(texture: Option<&Texture2D>, src: Rect, footprint: Rect, height: f32, tint: Color) {
    with_capture(|c| {
        let seq = c.seq();
        c.blocks.push(Block { texture: texture.cloned(), src, footprint, height, tint, seq });
    });
}

/// A lit window's pane, lit at `strength` (0..1): its corners (bottom left, bottom right, top
/// left; world pixels, `y` up) and its lit picture, `uv` of `texture`. Drawn where nothing stands
/// in front of it into the screen's alpha, as [`lighting::LitPane::draw_marked`](super::lighting::LitPane::draw_marked)
/// marks it, for the light pass.
pub fn pane(corners: [Vec3; 3], texture: &Texture2D, uv: Rect, strength: f32) {
    with_capture(|c| c.panes.push(PaneReq { corners, texture: texture.clone(), uv, strength }));
}

/// The coordinates drawn in now -> the screen's pixels.
fn to_screen_now() -> impl Fn(Vec2) -> Vec2 {
    let m = gfx::scene::current_matrix();
    let (w, h) = (screen_width(), screen_height());
    move |p: Vec2| {
        let c = m * vec4(p.x, p.y, 0.0, 1.0);
        vec2((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h)
    }
}

/// A live figure ([`model::Live`]): its feet at `feet` (the coordinates drawn in now, as a pose's
/// picture would stand there), `size` times its size, standing or lying as `lay` says, mirrored
/// when `flip`, tinted `tint` (its alpha: how see-through); `flash`: the hit flash over it, in
/// `tint`'s colour.
pub fn figure(live: &Rc<model::Live>, feet: Vec2, size: f32, flip: bool, tint: Color, flash: bool, lay: Lay) {
    let to_screen = to_screen_now();
    let lay = match lay {
        Lay::Stand => Lay::Stand,
        Lay::Cut(y) => Lay::Cut(to_screen(vec2(feet.x, y)).y),
        Lay::Lie { center, angle } => Lay::Lie { center: to_screen(center), angle },
    };
    let feet = to_screen(feet);
    with_capture(|c| {
        let seq = c.seq();
        c.figures.push(FigureReq { live: live.clone(), feet, anchor: c.anchor, size, flip, tint, flash, lay, seq, owner: super::sway::current_owner() });
    });
}

/// An upright picture: `src` of `texture` (pixels) drawn into `dest` in the coordinates drawn in
/// now (the upright camera at the anchor), mirrored when `flip`, tinted `tint` (premultiplied);
/// `straight`: the texture's colours are not premultiplied by their alpha (sheets).
pub fn card(texture: &Texture2D, src: Rect, dest: Rect, flip: bool, tint: Color, straight: bool) {
    let to_screen = to_screen_now();
    let (a, b) = (to_screen(vec2(dest.x, dest.y)), to_screen(vec2(dest.x + dest.w, dest.y + dest.h)));
    let screen = Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
    let (tw, th) = (texture.width().max(1.0), texture.height().max(1.0));
    let (u0, u1) = (src.x / tw, (src.x + src.w) / tw);
    let uv = [if flip { u1 } else { u0 }, src.y / th, if flip { u0 } else { u1 }, (src.y + src.h) / th];
    with_capture(|c| {
        let (anchor, slot) = (c.anchor, c.slots.len() as u32 - 1);
        c.cards.push(CardReq { texture: texture.clone(), uv, screen, anchor, tint, straight, slot });
        c.open_slot();
    });
}

/// The ground of a frame and what lies on it (the flats: flat decorations, the figures' and props'
/// ground shadows, the fish), drawn into a layer of the screen.
#[derive(Default)]
struct Layers {
    /// What is drawn for the screen goes into the flats now ([`flats_begin`]).
    in_flats: bool,
    ground: Option<super::ground::SceneGround>,
    flats: Option<RenderTarget>,
    /// Drawn this frame.
    flats_drawn: bool,
    /// Models laid on the ground while the flats were drawn ([`lying`]), for the coming scene.
    lying: Vec<(String, Vec2, f32, bool, Color)>,
}

thread_local! {
    static LAYERS: RefCell<Layers> = RefCell::new(Layers::default());
}

/// A layer the screen's size (made again when that changed), cleared, and drawn into from now on.
fn into_layer(slot: &mut Option<RenderTarget>) {
    let (w, h) = ((screen_width() * dpi_scale()).round().max(1.0) as u32, (screen_height() * dpi_scale()).round().max(1.0) as u32);
    if slot.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h)) {
        let t = layer_target(w, h);
        t.texture.set_filter(FilterMode::Nearest);
        *slot = Some(t);
    }
    set_screen_target(slot.clone());
    push_camera_state();
    set_default_camera();
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    pop_camera_state();
}

/// The ground of the coming scene ([`super::ground::GroundRenderer::scene_ground`]): its chunks
/// are drawn in it with their materials instead of on the screen before ([`finish`]).
pub fn ground(g: Option<super::ground::SceneGround>) {
    LAYERS.with(|l| l.borrow_mut().ground = g);
}

/// From now on what is drawn for the screen lies on the ground of the coming scene (until
/// [`flats_end`]): flat decorations, the ground shadows, the fish. In the scene the ground's
/// chunks show it under everything standing, shaded by the sun's shadows.
pub fn flats_begin() {
    LAYERS.with(|l| {
        let mut l = l.borrow_mut();
        into_layer(&mut l.flats);
        l.in_flats = true;
        l.flats_drawn = true;
        l.lying.clear();
    });
}

/// Whether what is drawn now lies on the ground ([`flats_begin`] .. [`flats_end`]).
pub fn in_flats() -> bool {
    LAYERS.with(|l| l.borrow().in_flats)
}

/// How high (world pixels) a model laid on the ground ([`lying`]) is pressed: a hair over the
/// ground, so it is under the feet of whoever stands on it.
pub const LYING_HEIGHT: f32 = 0.6;

/// 3D model `model` lying flat on the ground of the coming scene, under everything standing, as a
/// picture drawn in the flats would (a prop in a map's *Flat* layer, a flat prop: a door marking an
/// exit, bones, lily pads): laid on its thinnest side (an upright board on its back; what is already
/// low as it stands), pressed to [`LYING_HEIGHT`] and lit as the ground faces the sky; its middle at
/// ground point `origin`, turned `yaw`, mirrored when `flip`, tinted. It casts no shadow. Called while
/// the flats are drawn ([`flats_begin`]); [`begin`] takes it into the scene.
pub fn lying(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    LAYERS.with(|l| l.borrow_mut().lying.push((model.to_string(), origin, yaw, flip, tint)));
}

/// How a model lies ([`lying`]) in its own coordinates, before [`solid_matrix`]: turned about its
/// box's middle so its thinnest measure is upright, its bottom `lift` over the ground, pressed to
/// `height` (both in the model's units) at most, its middle where the box's was.
fn lying_matrix(b: &Bounds, lift: f32, height: f32) -> Mat4 {
    let (size, c) = (b.hi - b.lo, (b.lo + b.hi) / 2.0);
    let turn = if size.y <= size.x && size.y <= size.z {
        Mat4::IDENTITY
    } else if size.z <= size.x {
        // (On its back: its front, +z, faces the sky.)
        Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else {
        Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
    };
    let centred = turn * Mat4::from_translation(-c);
    let corners = Bounds { lo: b.lo, hi: b.hi, scale: 1.0, yaw: 0.0 }.corners(centred);
    let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let press = (height / (hi - lo).max(1e-6)).min(1.0);
    Mat4::from_translation(vec3(c.x, lift, c.z)) * Mat4::from_scale(vec3(1.0, press, 1.0)) * Mat4::from_translation(vec3(0.0, -lo, 0.0)) * centred
}

/// Back to the screen after [`flats_begin`].
pub fn flats_end() {
    LAYERS.with(|l| {
        let mut l = l.borrow_mut();
        if l.in_flats {
            set_screen_target(None);
            l.in_flats = false;
        }
    });
}

/// How many lamps light the scene's surfaces from their side at most ([`lamps`]): those nearest
/// the view's middle; the others light as the light map's circles alone.
pub const LAMPS: usize = 8;

/// A lamp of the frame as the scene's shader takes it: the ground point under it, its height,
/// its circle's middle and radius, its colour and strength.
#[derive(Clone, Copy, Debug)]
struct Lamp {
    under: Vec2,
    height: f32,
    circle: Vec2,
    radius: f32,
    color: Vec3,
    strength: f32,
}

thread_local! {
    /// The coming frame's light map: its ambient colour and lamps ([`lamps`]).
    static LAMPS_NOW: RefCell<Option<(Color, Vec<Lamp>)>> = const { RefCell::new(None) };
}

/// The light map the coming scene is darkened by ([`super::lighting::LightPass`]): its ambient
/// colour and `lights` (tiles `ts` wide, flickering at time `t`), in the light pass's order. In
/// the scene a surface near a lamp is lit from the lamp's side: what faces it as the circle
/// lights it or brighter, what faces away less, toward the ambient (a ratio to the light map's
/// circles, which still light the ground and everything else). Not called: no lamps.
pub fn lamps(ambient: Color, lights: &[super::lighting::Light], ts: f32, t: f64) {
    let list = lights
        .iter()
        .map(|l| {
            let (radius, i) = l.now(ts, t);
            let [r, g, b] = l.spec.color;
            Lamp { under: l.under, height: l.height, circle: l.pos, radius, color: vec3(r as f32, g as f32, b as f32) / 255.0, strength: i }
        })
        .collect();
    LAMPS_NOW.with(|n| *n.borrow_mut() = Some((ambient, list)));
}

/// How many of the windows' patches of daylight the scene's shader knows at most ([`indoor`]):
/// those nearest the view's middle; the others light as the light map's alone.
pub const PATCHES: usize = 4;

thread_local! {
    /// The coming frame's light inside a building ([`indoor`]).
    static INDOOR_NOW: RefCell<Option<(Vec<super::interior::Patch>, Vec<super::interior::Caster>)>> = const { RefCell::new(None) };
}

/// The light inside a building the coming scene is darkened by (`render::interior`): the windows'
/// patches of daylight in the light map, as the shader is to know them, and the lights whose
/// shadows are drawn (`casters`: the nearest one or two lamps or windows; a lamp among those given
/// to [`lamps`]). With *Shadows* on, each caster draws the shadow map in a part of its own (the
/// sun casts nothing inside, so the map is free): a lamp looking down from where it shines (a
/// perspective over its reach), a window along the sun's rays over its patch; where something
/// stands in a caster's light, that light's share of the light map is taken away. Not called: none.
pub fn indoor(patches: Vec<super::interior::Patch>, casters: Vec<super::interior::Caster>) {
    INDOOR_NOW.with(|n| *n.borrow_mut() = Some((patches, casters)));
}

/// The sky of the frame: the clock and the map's light.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub hour: f32,
    /// The map follows the clock (outdoors); else a fixed light (indoors, dungeons).
    pub outdoor: bool,
    /// The map's sun stands still (`MapLighting::fixed_sun`): the fixed sun at every hour.
    pub fixed: bool,
    /// How soft the shadows' edges are (`ProjectConfig::shadow_softness`: 1 as the engine draws them).
    pub softness: f32,
    /// How hard it rains (0..1): rings on the water, a greyer sky in it.
    pub rain: f32,
    /// Inside a building (a map lit *Indoors*): no sun at all, so no sun shadows (the nearest
    /// lamps and windows cast instead: [`indoor`]).
    pub indoors: bool,
    /// The wind (0.42): still water drifts and ruffles with it, the trees sway with it.
    pub wind: crate::map::Wind,
}

impl Sky {
    /// The sky of a map lit `l` at `hour`, the project's shadows `softness` soft.
    pub fn of(l: crate::map::MapLighting, hour: f32, softness: f32) -> Sky {
        Sky { hour, outdoor: l.mode == crate::map::LightMode::Outdoor, fixed: l.fixed_sun, softness, rain: 0.0, indoors: l.mode == crate::map::LightMode::Indoors, wind: crate::map::Wind::default() }
    }

    /// Outdoors at `hour`, the sun moving, the shadows as soft as the engine draws them.
    pub fn outdoor(hour: f32) -> Sky {
        Sky { hour, outdoor: true, fixed: false, softness: 1.0, rain: 0.0, indoors: false, wind: crate::map::Wind::default() }
    }
}

/// When the sun rises and sets on a map that follows the clock (hours).
const SUN_RISE: f32 = 6.0;
const SUN_SET: f32 = 20.0;
/// How strong the moon's shadow is (the sun's at its height: 1).
const MOON: f32 = 0.35;
/// How high the sun stands at noon (degrees; due south): low enough that what stands casts a
/// shadow beside it, as the pictures before 0.39 did, where a higher sun put it short and behind things
/// (62° was tried, and 55°; `target/3d-light/noon-sheet.png` of the main checkout).
const NOON: f32 = 50.0;
/// How dark the sun's shadow makes the ground at its full strength (the models' ground shadow
/// before 0.39 was 0.8 dark: a lighter one read flat at noon).
const GROUND_SHADE: f32 = 0.78;

/// 0..1 eased (smoothstep over 0..1).
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The sun of `sky` as the `status` line says it: `day`, `moon`, `fixed` (the map's sun stands
/// still) or `inside` (a map that doesn't follow the clock), the compass direction toward it and
/// its height in degrees (`day@135/41`).
pub fn sun_said(sky: Sky) -> String {
    let (d, ..) = sun(sky);
    let kind = if !sky.outdoor {
        "inside"
    } else if sky.fixed {
        "fixed"
    } else if (SUN_RISE..SUN_SET).contains(&sky.hour.rem_euclid(24.0)) {
        "day"
    } else {
        "moon"
    };
    let az = d.x.atan2(-d.z).to_degrees().rem_euclid(360.0);
    format!("{kind}@{az:.0}/{:.0}", d.y.clamp(-1.0, 1.0).asin().to_degrees())
}

/// Whether the sun casts the shadows (*Shadows* on): the ground patches under figures, props and
/// items (`iso::blob_shadow`, `contact_shadow`) are kept faint then ([`contact_share`]); without
/// the sun's shadows the patches ground what stands at their full strength.
pub fn casts() -> bool {
    options().shadows
}

thread_local! {
    /// The frame is inside a building ([`set_indoors`]).
    static INDOORS: Cell<bool> = const { Cell::new(false) };
}

/// Says whether the coming frame is inside a building (a map lit *Indoors*): no sun casts there,
/// so the ground patches under what stands keep their full strength ([`contact_share`]).
pub fn set_indoors(on: bool) {
    INDOORS.with(|i| i.set(on));
}

/// How strong the ground patches under what stands are drawn (of their strength without the sun's
/// shadows): with the sun's shadows a faint contact shadow is kept, which grounds a thing where the
/// high noon sun puts its shadow behind it.
pub const CONTACT_WITH_SUN: f32 = 0.45;

/// The share of the ground patches' strength drawn this frame: [`CONTACT_WITH_SUN`] when the sun
/// casts ([`casts`]; never inside a building), else all of it.
pub fn contact_share() -> f32 {
    if casts() && !INDOORS.with(|i| i.get()) {
        CONTACT_WITH_SUN
    } else {
        1.0
    }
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

/// The direction toward the sun that stands still (inside, and on a map whose sun is fixed): high
/// in the west-south-west, 57° up (compass 257°), as the pictures before 0.39 laid their shadows
/// (x east, y up, z south; length 1).
const FIXED_SUN: Vec3 = Vec3::new(-0.533_114, 0.837_708, 0.118_470);

/// The sun of `sky`: the direction toward it (x east, y up, z south), how strong its shadows are
/// (0..1), the key light's direction and colour. From the clock it rises in the east, stands high
/// in the south at noon and sets in the west; inside and on a map whose sun is fixed it is
/// [`FIXED_SUN`]. By night the moon casts a faint shadow and the key light is the fixed one (the
/// light map makes the night: the moon lighting walls of its own made it brighter and bluer);
/// toward the evening the key light goes over to it and the shadows fade to the moon's, and back
/// in the morning.
pub fn sun(sky: Sky) -> (Vec3, f32, Vec3, Vec3) {
    let today_key = Mat3::from_rotation_y(-model::ISO_TURN) * vec3(-0.45, 0.75, 0.55).normalize();
    let today_color = vec3(0.78, 0.72, 0.60);
    // (Inside a building no sun casts: its strength 0, no shadow pass for it.)
    if sky.indoors {
        return (FIXED_SUN, 0.0, today_key, today_color);
    }
    if !sky.outdoor || sky.fixed {
        return (FIXED_SUN, 1.0, today_key, today_color);
    }
    let h = sky.hour.rem_euclid(24.0);
    if (SUN_RISE..SUN_SET).contains(&h) {
        // East (x+) at sunrise, south (z+) at midday, west at sunset; highest at noon.
        let t = (h - SUN_RISE) / (SUN_SET - SUN_RISE) * std::f32::consts::PI;
        let elevation = (NOON.to_radians() * t.sin()).max(5f32.to_radians());
        let flat = vec3(t.cos(), 0.0, t.sin());
        let dir = (flat * elevation.cos() + Vec3::Y * elevation.sin()).normalize();
        // Warmer and weaker near the horizon.
        let low = 1.0 - (elevation / NOON.to_radians()).clamp(0.0, 1.0);
        let color = today_color.lerp(vec3(0.95, 0.62, 0.38), low * 0.8) * (0.75 + 0.25 * (1.0 - low));
        // The key light no lower than 20° (walls facing away would go black at dusk).
        let key = (flat * 20f32.to_radians().cos().min(elevation.cos()) + Vec3::Y * elevation.sin().max(20f32.to_radians().sin())).normalize();
        // Two hours from rising or setting the light goes over to the night's, the shadows to the moon's.
        let ends = (h - SUN_RISE).min(SUN_SET - h);
        let night = 1.0 - smooth(ends / 2.0);
        let strength = MOON + (1.0 - MOON) * smooth(ends / 1.5);
        (dir, strength, key.lerp(today_key, night).normalize(), color.lerp(today_color, night))
    } else {
        // The moon: from the south-west, a faint shadow.
        let dir = vec3(-0.5, 1.1, 0.6).normalize();
        (dir, MOON, today_key, today_color)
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

/// A model's still mesh's box (its own coordinates) and how it stands ([`model::StillMesh`]).
#[derive(Clone, Copy, Debug)]
struct Bounds {
    lo: Vec3,
    hi: Vec3,
    scale: f32,
    yaw: f32,
}

impl Bounds {
    fn of(m: &model::StillMesh) -> Option<Bounds> {
        Self::of_vertices(&m.vertices, m.scale, m.yaw)
    }

    fn of_vertices(vertices: &[Vertex], scale: f32, yaw: f32) -> Option<Bounds> {
        let mut it = vertices.iter().map(|v| v.position);
        let first = it.next()?;
        let (lo, hi) = it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
        Some(Bounds { lo, hi, scale, yaw })
    }

    /// Its eight corners where model matrix `m` puts them.
    fn corners(&self, m: Mat4) -> [Vec3; 8] {
        let (a, b) = (self.lo, self.hi);
        [vec3(a.x, a.y, a.z), vec3(b.x, a.y, a.z), vec3(a.x, b.y, a.z), vec3(b.x, b.y, a.z), vec3(a.x, a.y, b.z), vec3(b.x, a.y, b.z), vec3(a.x, b.y, b.z), vec3(b.x, b.y, b.z)].map(|p| m.transform_point3(p))
    }
}

/// Where a model stands: at ground point `origin`, turned `yaw` (and its own turn), mirrored as a
/// decoration placed mirrored (its picture is the model with x and y swapped), at its scale.
fn solid_matrix(origin: Vec2, yaw: f32, flip: bool, b: &Bounds) -> Mat4 {
    let mirror = if flip { Mat4::from_cols(Vec4::Z, Vec4::Y, Vec4::X, Vec4::W) } else { Mat4::IDENTITY };
    Mat4::from_translation(vec3(origin.x, 0.0, origin.y)) * mirror * Mat4::from_rotation_y(yaw + b.yaw) * Mat4::from_scale(Vec3::splat(b.scale))
}

/// A model's still mesh as the see-through cover asks about it: its box, its corners' positions
/// (its own coordinates) and its triangles.
struct Shape {
    bounds: Bounds,
    positions: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

/// Models' shapes by id (None: no mesh) for an assets' generation.
type Shapes = (u64, HashMap<String, Option<Rc<Shape>>>);

thread_local! {
    /// Models' shapes for the assets' generation ([`drawn_rect`], [`model_cover`]).
    static SHAPES: RefCell<Shapes> = RefCell::new((0, HashMap::new()));
}

/// Model `id`'s shape ([`SHAPES`]).
fn shape_of(models: &model::Models, generation: u64, id: &str) -> Option<Rc<Shape>> {
    SHAPES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != generation {
            *c = (generation, HashMap::new());
        }
        c.1.entry(id.to_string())
            .or_insert_with(|| {
                let _t = crate::perf::span("model_shape");
                Shape::of(&models.still_job(id)?.make()).map(Rc::new)
            })
            .clone()
    })
}

impl Shape {
    fn of(g: &model::StillGeometry) -> Option<Shape> {
        let bounds = Bounds::of_vertices(&g.vertices, g.scale, g.yaw)?;
        let triangles = g.indices.as_chunks::<3>().0.iter().copied().filter(|t| t.iter().all(|&i| (i as usize) < g.vertices.len())).collect();
        Some(Shape { bounds, positions: g.vertices.iter().map(|v| v.position).collect(), triangles })
    }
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
    let made: Vec<ModelMade> = super::loading::run_side_by_side(&jobs, super::loading::threads_now(), &|(id, job)| {
        let (g, t) = job.make_all();
        (id.clone(), g, t)
    });
    for m in made {
        adopt_model(models, generation, m);
    }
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
        eprintln!("[3d] the scene's shader: {e}");
    }
}

/// What 3D model `id` standing at `origin` (turned `yaw`, mirrored when `flip`) covers as the
/// scene draws it, in the coordinates of the upright camera at `feet` (as
/// [`Assets::prop_drawn_rect`](super::Assets::prop_drawn_rect) measures a rendered picture): the
/// screen rectangle round its box. None when the model has no mesh.
pub fn drawn_rect(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<Rect> {
    let b = shape_of(models, generation, id)?.bounds;
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in b.corners(solid_matrix(origin, yaw, flip, &b)) {
        let q = feet + vec2((p - f).dot(right), -(p - f).dot(up));
        (lo, hi) = (lo.min(q), hi.max(q));
    }
    Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
}

/// The top of what of model `id` is drawn (standing at `origin`, turned `yaw`, mirrored when
/// `flip`): its mesh's highest point, taken over its middle (`origin`), on the screen in the
/// coordinates of the upright camera at `feet` (as [`drawn_rect`]). Over the middle and not at the
/// highest corner on the screen: a tree's crown is cards whose outer top corners, further back and
/// so higher on the screen, are clear; its painted top is on its axis. None when the model has no mesh.
pub fn drawn_top(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<f32> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (_, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let high = shape.positions.iter().map(|p| m.transform_point3(*p).y).reduce(f32::max)?;
    Some(feet.y - (vec3(origin.x, high, origin.y) - f).dot(up))
}

/// The box the pointer finds model `id` by (standing at `origin`, turned `yaw`, mirrored when
/// `flip`), as its eight corners in the coordinates of the upright camera at `feet` (as
/// [`drawn_rect`]): what of the screen the model covers is within the convex hull of its corners,
/// tighter than the rectangle round them. None when the model has no mesh.
pub fn pick_box(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2) -> Option<[Vec2; 8]> {
    let b = shape_of(models, generation, id)?.bounds;
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    Some(b.corners(solid_matrix(origin, yaw, flip, &b)).map(|p| feet + vec2((p - f).dot(right), -(p - f).dot(up))))
}

/// Whether `hit` says yes to one of model `id`'s triangles as drawn (standing at `origin`, turned
/// `yaw`, mirrored when `flip`), each given by its corners in the coordinates of the upright camera
/// at `feet` (as [`drawn_rect`]): the pointer on what of the model is really drawn (an open door's
/// leaf and frame, not the floor seen through its doorway). None when the model has no mesh.
#[allow(clippy::too_many_arguments)]
pub fn mesh_hit(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, feet: Vec2, hit: impl Fn([Vec2; 3]) -> bool) -> Option<bool> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (right, up, _) = camera_axes();
    let f = vec3(feet.x, 0.0, feet.y);
    let at: Vec<Vec2> = shape.positions.iter().map(|p| m.transform_point3(*p)).map(|p| feet + vec2((p - f).dot(right), -(p - f).dot(up))).collect();
    Some(shape.triangles.iter().any(|t| hit(t.map(|i| at[i as usize]))))
}

/// A figure the see-through cover keeps in sight: standing at ground point `feet`, `width` wide
/// and `height` high (world pixels).
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub feet: Vec2,
    pub width: f32,
    pub height: f32,
    /// A body falling or lying (a `die` clip, a corpse, someone in a bed): the box of its pose as
    /// it was drawn (world pixels, y up: [`drawn_figure`]), asked instead of the standing body.
    pub pose: Option<(Vec3, Vec3)>,
    /// How high it stands on something walked on ([`raise`]; world pixels).
    pub lift: f32,
}

/// How far a figure's front is nearer the camera than the middle of its feet (world pixels): what
/// covers it must be nearer than that.
const BODY_FRONT: f32 = 6.0;

impl Body {
    /// A standing body of `width` and `height` with its feet at `feet`.
    pub fn standing(feet: Vec2, width: f32, height: f32) -> Body {
        Body { feet, width, height, pose: None, lift: 0.0 }
    }

    /// Points over its front on a grid of 8 x 8, in the view's axes: across, up the screen, and
    /// nearness to the camera (world pixels). A pose's box: 8 x 8 over each of its faces the
    /// camera sees (its top and the two sides toward the camera), on them.
    fn points(&self) -> Vec<Vec3> {
        const N: usize = 8;
        let (right, up, back) = camera_axes();
        if let Some((lo, hi)) = self.pose {
            let at = |u: f32, v: f32, w: f32| lo + (hi - lo) * vec3(u, v, w);
            let step = |k: usize| (k as f32 + 0.5) / N as f32;
            // (The camera looks from above, from the side `back` points to.)
            let (x, z) = (if back.x > 0.0 { 1.0 } else { 0.0 }, if back.z > 0.0 { 1.0 } else { 0.0 });
            return (0..N * N)
                .flat_map(|k| {
                    let (i, j) = (step(k % N), step(k / N));
                    [at(i, 1.0, j), at(x, i, j), at(i, j, z)]
                })
                .map(|p| vec3(p.dot(right), p.dot(up), p.dot(back)))
                .collect();
        }
        let f = vec3(self.feet.x, self.lift, self.feet.y);
        (0..N * N)
            .map(|k| {
                let (i, j) = ((k % N) as f32 + 0.5, (k / N) as f32 + 0.5);
                let p = f + right * (self.width * (i / N as f32 - 0.5)) + Vec3::Y * (self.height * j / N as f32);
                vec3(p.dot(right), p.dot(up), p.dot(back) + BODY_FRONT)
            })
            .collect()
    }
}

/// How much of `body` (0 to 1) 3D model `id` standing at `origin` (turned `yaw`, mirrored when
/// `flip`) covers as the scene draws it: the share of the body's points in front of which, seen
/// from the camera, one of its triangles lies. (Its box alone also counts the air round a fence's
/// rails or beside a heap of sacks.) None when the model has no mesh.
#[allow(clippy::too_many_arguments)]
pub fn model_cover(models: &model::Models, generation: u64, id: &str, origin: Vec2, yaw: f32, flip: bool, body: &Body) -> Option<f32> {
    let shape = shape_of(models, generation, id)?;
    let m = solid_matrix(origin, yaw, flip, &shape.bounds);
    let (right, up, back) = camera_axes();
    let to_view = |p: Vec3| {
        let w = m.transform_point3(p);
        vec3(w.dot(right), w.dot(up), w.dot(back))
    };
    let points = body.points();
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &points {
        (lo, hi) = (lo.min(*p), hi.max(*p));
    }
    // (Its box first: beside the body, or all of it behind.)
    let (mut blo, mut bhi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for c in shape.bounds.corners(Mat4::IDENTITY) {
        let q = to_view(c);
        (blo, bhi) = (blo.min(q), bhi.max(q));
    }
    if bhi.x < lo.x || blo.x > hi.x || bhi.y < lo.y || blo.y > hi.y || bhi.z <= lo.z {
        return Some(0.0);
    }
    let seen: Vec<Vec3> = shape.positions.iter().map(|p| to_view(*p)).collect();
    let mut hit = vec![false; points.len()];
    for t in &shape.triangles {
        let (a, b, c) = (seen[t[0] as usize], seen[t[1] as usize], seen[t[2] as usize]);
        let (tlo, thi) = (a.min(b).min(c), a.max(b).max(c));
        if thi.x < lo.x || tlo.x > hi.x || thi.y < lo.y || tlo.y > hi.y || thi.z <= lo.z {
            continue;
        }
        let (ab, ac) = ((b - a).truncate(), (c - a).truncate());
        let den = ab.perp_dot(ac);
        if den.abs() < 1e-6 {
            continue;
        }
        for (k, p) in points.iter().enumerate() {
            if hit[k] || p.x < tlo.x || p.x > thi.x || p.y < tlo.y || p.y > thi.y || p.z >= thi.z {
                continue;
            }
            let ap = p.truncate() - a.truncate();
            let (s, r) = (ap.perp_dot(ac) / den, ab.perp_dot(ap) / den);
            if s >= 0.0 && r >= 0.0 && s + r <= 1.0 && a.z + s * (b.z - a.z) + r * (c.z - a.z) > p.z {
                hit[k] = true;
            }
        }
    }
    Some(hit.iter().filter(|h| **h).count() as f32 / points.len() as f32)
}

/// How much of `body` (0 to 1) an upright picture covers as the scene draws it ([`card`]): `src`
/// of `image` (pixels) drawn into `dest` in the coordinates of the upright camera at its anchor
/// `anchor`, mirrored when `flip`. The share of the body's points before which the picture is
/// nearer the camera (it stands [`CARD_DEPTH`] nearer than its anchor) and not clear there.
pub fn card_cover(image: &impl Opaque, src: Rect, dest: Rect, anchor: Vec2, flip: bool, body: &Body) -> f32 {
    let (right, up, back) = camera_axes();
    let a = vec3(anchor.x, 0.0, anchor.y);
    let (au, av, ad) = (a.dot(right), a.dot(up), a.dot(back));
    let points = body.points();
    let (w, h) = image.size();
    if w == 0 || h == 0 {
        return 0.0;
    }
    let (w, h) = (w as f32, h as f32);
    let hits = points
        .iter()
        .filter(|p| {
            // (The picture stands upright through its anchor: the height on it, its depth there.)
            let high = (p.y - av) / up.y;
            if ad + high * back.y + CARD_DEPTH <= p.z {
                return false;
            }
            let (fx, fy) = ((anchor.x + p.x - au - dest.x) / dest.w, (anchor.y - (p.y - av) - dest.y) / dest.h);
            if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) {
                return false;
            }
            let fx = if flip { 1.0 - fx } else { fx };
            let (x, y) = ((src.x + fx * src.w).clamp(0.0, w - 1.0), (src.y + fy * src.h).clamp(0.0, h - 1.0));
            image.opaque(x as u32, y as u32)
        })
        .count();
    hits as f32 / points.len() as f32
}

/// What [`card_cover`] asks of a picture: its size and which of its pixels are drawn (alpha over a half).
pub trait Opaque {
    /// Width and height in pixels (0 x 0 when there is nothing to ask).
    fn size(&self) -> (u32, u32);
    /// Whether pixel (x, y), inside [`Opaque::size`], is drawn.
    fn opaque(&self, x: u32, y: u32) -> bool;
}

impl Opaque for Image {
    fn size(&self) -> (u32, u32) {
        // (A picture whose bytes don't fit its size has nothing to ask.)
        if self.bytes.is_empty() || self.bytes.len() != self.width as usize * self.height as usize * 4 {
            return (0, 0);
        }
        (self.width as u32, self.height as u32)
    }
    fn opaque(&self, x: u32, y: u32) -> bool {
        self.get_pixel(x, y).a > 0.5
    }
}

/// Which pixels of a picture are drawn, a bit each: all [`card_cover`] asks of it. The game keeps
/// this in place of the picture of a sheet a prop can show once its texture is on the card (a
/// 32nd of the picture's bytes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlphaMask {
    width: u32,
    height: u32,
    bits: Vec<u64>,
}

impl AlphaMask {
    /// The mask of `image` (empty when its bytes don't fit its size).
    pub fn of(image: &Image) -> AlphaMask {
        let (width, height) = Opaque::size(image);
        let n = width as usize * height as usize;
        let mut bits = vec![0u64; n.div_ceil(64)];
        for (k, px) in image.bytes.as_chunks::<4>().0.iter().take(n).enumerate() {
            // (As `Image::get_pixel(..).a > 0.5` says it.)
            if px[3] as f32 / 255.0 > 0.5 {
                bits[k / 64] |= 1 << (k % 64);
            }
        }
        AlphaMask { width, height, bits }
    }

    /// What it holds in memory.
    pub fn bytes(&self) -> usize {
        self.bits.len() * 8
    }
}

impl Opaque for AlphaMask {
    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn opaque(&self, x: u32, y: u32) -> bool {
        let k = y as usize * self.width as usize + x as usize;
        self.bits.get(k / 64).is_some_and(|b| b & (1 << (k % 64)) != 0)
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
                eprintln!("[3d] the scene's shader: {e}");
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

/// How far a flat thing stands nearer the camera than its anchor for the depth test (world
/// pixels) at least: a figure has a body, and a mesh at its feet (a counter's foot) shouldn't
/// swallow it. Along the view's own direction, so it lands on the same pixels.
pub const CARD_DEPTH: f32 = 10.0;

/// How far at most ([`card_bias`]): a figure in a doorway is in front of the door, not of the
/// house's front wall.
pub const CARD_REACH: f32 = 48.0;

/// What stands as a box in the scene (a prop's model, a block), as the flat things' depth asks
/// it ([`card_bias`]): the screen rectangle it covers, the depth of its nearest and furthest
/// corner (along the view: larger is nearer), the ground it stands over and its number in the
/// depth order.
#[derive(Clone, Copy, Debug)]
struct Seen {
    rect: Rect,
    front: f32,
    back: f32,
    ground: Rect,
    seq: u32,
    /// A live figure: what is drawn flat inside it after it (its shadow, what it drops) isn't pushed
    /// in front of it.
    figure: bool,
}

/// A flat thing as [`card_bias`] asks it: its screen rectangle, its anchor (on the ground and on
/// the screen), its number in the depth order.
#[derive(Clone, Copy, Debug)]
struct FlatAt {
    rect: Rect,
    anchor: Vec2,
    at: Vec2,
    seq: u32,
}

/// Whether two screen rectangles share more than a hair.
fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5
}

/// How far flat thing `f` is pushed toward the camera (world pixels, [`CARD_DEPTH`] ..
/// [`CARD_REACH`]) so that it shows as the depth order drew it: in front of every flat thing drawn
/// before it that it covers on the screen (`before`: their screen rectangles and planes' keys), in
/// front of what stands as a box drawn before it where it stands inside that box (a peddler on his
/// sack), and behind what stands as a box drawn after it. Where those disagree, the later box
/// wins. Its key: the plane's depth along the view on any screen row is `key - back.y * row / k`,
/// so of two flat things the one with the larger key is in front everywhere.
fn card_bias(f: &FlatAt, before: &[(Rect, f32)], seen: &[Seen], back: Vec3, k: f32) -> (f32, f32) {
    let a3 = vec3(f.anchor.x, 0.0, f.anchor.y);
    let d = a3.dot(back);
    let key0 = d + back.y * f.at.y / k;
    let mut lower = CARD_DEPTH;
    for (r, key) in before {
        if overlap(*r, f.rect) {
            lower = lower.max(key + 0.5 - key0);
        }
    }
    let mut upper = f32::MAX;
    for s in seen {
        if !overlap(s.rect, f.rect) {
            continue;
        }
        let inside = s.ground.x - 2.0 <= f.anchor.x && f.anchor.x <= s.ground.right() + 2.0 && s.ground.y - 2.0 <= f.anchor.y && f.anchor.y <= s.ground.bottom() + 2.0;
        if s.seq <= f.seq && inside && !s.figure {
            // (Its lowest row in front of the box's nearest corner.)
            lower = lower.max(s.front + 0.5 - d - back.y * (f.at.y - f.rect.bottom()) / k);
        } else if s.seq > f.seq && !inside {
            upper = upper.min(s.back - 0.5 - d);
        }
    }
    let mut bias = lower.min(CARD_REACH);
    if bias > upper {
        bias = upper.max(0.0);
    }
    (bias, key0 + bias)
}

/// Ends collecting: draws the scene and lays it over the screen (premultiplied), the lit panes'
/// marks into the screen's alpha. The caller sets its camera again afterwards. Nothing when
/// [`begin`] wasn't called or the pass can't be made.
pub fn finish(assets: &super::Assets, sky: Sky) -> Option<Stats> {
    CAPTURING.with(|c| c.set(false));
    let loose = gfx::scene::end_capture();
    let cap = CAPTURE.with(|c| c.borrow_mut().take())?;
    let _t = crate::perf::span("scene3d");
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = Some(State::new()?);
        }
        let st = s.as_mut()?;
        if st.generation != assets.generation {
            st.meshes.clear();
            st.boxes.clear();
            st.figure_meshes.clear();
            st.generation = assets.generation;
        }
        // The models took another texture detail: each mesh its texture at it (made already).
        if st.detail != assets.models.detail_stamp() {
            st.detail = assets.models.detail_stamp();
            for (id, entry) in st.meshes.iter_mut() {
                let Some(e) = entry else { continue };
                if let Some(t) = assets.models.still_texture_now(id).filter(|t| e.texture.as_ref() != Some(t)) {
                    *e = Rc::new(Entry { texture: Some(t), ..(**e).clone() });
                }
            }
        }
        let opts = options();
        // (Nothing sways in the wind inside a building.)
        let indoors = sky.indoors || INDOORS.with(|i| i.get());
        let v = cap.view;
        let vp = view_matrix(&v);
        let (right, cam_up, back) = camera_axes();
        let us = v.upright_scale();
        let k = us * model::ELEVATION.to_radians().cos();
        let to_px = |p: Vec3| {
            let c = vp * p.extend(1.0);
            vec2((c.x + 1.0) * 0.5 * v.screen.x, (1.0 - c.y) * 0.5 * v.screen.y)
        };
        let seen_of = |corners: &[Vec3], seq: u32| {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (mut glo, mut ghi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (mut front, mut far) = (f32::MIN, f32::MAX);
            for &p in corners {
                let s = to_px(p);
                (lo, hi) = (lo.min(s), hi.max(s));
                (glo, ghi) = (glo.min(vec2(p.x, p.z)), ghi.max(vec2(p.x, p.z)));
                (front, far) = (front.max(p.dot(back)), far.min(p.dot(back)));
            }
            Seen { rect: Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y), front, back: far, ground: Rect::new(glo.x, glo.y, ghi.x - glo.x, ghi.y - glo.y), seq, figure: false }
        };
        let mut stats = Stats::default();
        let mut instances: Vec<Instance> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut faded: Vec<Group> = Vec::new();
        let mut seen: Vec<Seen> = Vec::new();
        // What is outlined ([`outline`]): drawn again into the mask after everything, its screen
        // rectangles (the cards'; the rest's come from `seen`).
        let mut outlines: Vec<OutlineDraw> = Vec::new();
        let mut outline_rects: Vec<Rect> = Vec::new();
        // The props: one draw per model with its copies (the see-through ones apart, and those
        // that cast no shadow). (In the list of what is see-through, `casts` is whether its depth
        // casts its shadow.)
        let quiet = |seq: u32| cap.quiet.contains(&seq);
        // (The model, its part, see-through, casting no shadow; its copies. What lies flat casts
        // none.)
        #[allow(clippy::type_complexity)]
        let mut by_model: Vec<(String, Option<usize>, bool, bool, Vec<&Solid>)> = Vec::new();
        let mut at: HashMap<(&str, Option<usize>, bool, bool), usize> = HashMap::new();
        for s in &cap.solids {
            let key = (s.model.as_str(), s.part, see_through(s.tint), s.lie || quiet(s.seq));
            match at.get(&key) {
                Some(&k) => by_model[k].4.push(s),
                None => {
                    at.insert(key, by_model.len());
                    by_model.push((s.model.clone(), s.part, key.2, key.3, vec![s]));
                }
            }
        }
        for (id, part, thin, still, list) in &by_model {
            let Some(e) = st.entry(&assets.models, id) else { continue };
            // (A part: its own indices, standing in its own box; one the model hasn't: nothing.)
            let (range, bounds, triangles) = match part {
                Some(k) => match e.parts.get(*k) {
                    Some((r, b)) => (Some(r.clone()), *b, (r.end - r.start) as u64 / 3),
                    None => continue,
                },
                None => (None, e.bounds, e.triangles),
            };
            let start = instances.len() as u32;
            for s in list {
                // (Lying flat: under everything, so nothing standing is pushed in front of it; lit
                // as the ground, `vs_main`'s extra.z.)
                if s.lie {
                    let scale = e.bounds.scale.max(1e-6);
                    let m = solid_matrix(s.origin, s.yaw, s.flip, &e.bounds) * lying_matrix(&e.bounds, 0.05 / scale, LYING_HEIGHT / scale);
                    instances.push(Instance { model: cols(m), tint: rgba(s.tint), extra: [0.0, 0.0, -1.0, 0.0], ..Default::default() });
                    continue;
                }
                let m = Mat4::from_translation(Vec3::Y * cap.lift_of(s.seq)) * solid_matrix(s.origin, s.yaw, s.flip, &e.bounds);
                seen.push(seen_of(&bounds.corners(m), s.seq));
                // (In the wind: how far the top sways, where the foot is and how high the top
                // stands, world pixels; `vs_main`'s `swayed`.)
                let wind = if s.wind > 0.0 && !indoors { [s.wind, m.w_axis.y + e.bounds.lo.y * e.bounds.scale, ((e.bounds.hi.y - e.bounds.lo.y) * e.bounds.scale).max(1.0), 0.0] } else { [0.0; 4] };
                let inst = Instance { model: cols(m), tint: rgba(s.tint), extra: [e.grounded as u8 as f32, 0.0, 0.0, 0.0], skin: wind };
                if let Some(&ch) = cap.outlined.get(&s.seq) {
                    outlines.push(OutlineDraw { mesh: e.mesh.clone(), texture: e.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: range.clone(), kind: Kind::Outline });
                }
                instances.push(inst);
            }
            stats.solids += list.len();
            stats.models += 1;
            stats.triangles += triangles * list.len() as u64;
            stats.faded += if *thin { list.len() } else { 0 };
            let g = Group { mesh: e.mesh.clone(), texture: e.texture.clone(), instances: start..instances.len() as u32, kind: Kind::Solid, casts: !still, part: range };
            if *thin { faded.push(g) } else { groups.push(g) }
        }
        // Blocks: a unit box per picture, sized by its instance.
        let mut boxes: Vec<BoxGroup> = Vec::new();
        let mut box_at: HashMap<(usize, bool, bool), usize> = HashMap::new();
        for b in &cap.blocks {
            let mesh = st.unit_box(b.texture.as_ref(), b.src);
            let key = (Rc::as_ptr(&mesh) as usize, see_through(b.tint), quiet(b.seq));
            let c = b.footprint.center();
            let m = Mat4::from_translation(vec3(c.x, cap.lift_of(b.seq), c.y)) * Mat4::from_scale(vec3(b.footprint.w, b.height, b.footprint.h));
            let unit = Bounds { lo: vec3(-0.5, 0.0, -0.5), hi: vec3(0.5, 1.0, 0.5), scale: 1.0, yaw: 0.0 };
            seen.push(seen_of(&unit.corners(m), b.seq));
            let inst = Instance { model: cols(m), tint: rgba(b.tint), extra: [0.0, 1.0, 0.0, 0.0], ..Default::default() };
            if let Some(&ch) = cap.outlined.get(&b.seq) {
                outlines.push(OutlineDraw { mesh: mesh.clone(), texture: b.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::Outline });
            }
            match box_at.get(&key) {
                Some(&i) => boxes[i].4.push(inst),
                None => {
                    box_at.insert(key, boxes.len());
                    boxes.push((mesh, b.texture.clone(), key.1, key.2, vec![inst]));
                }
            }
        }
        stats.blocks = cap.blocks.len();
        for (mesh, texture, thin, still, list) in boxes {
            let start = instances.len() as u32;
            stats.faded += if thin { list.len() } else { 0 };
            instances.extend(list);
            let g = Group { mesh, texture, instances: start..instances.len() as u32, kind: Kind::Solid, casts: !still, part: None };
            if thin { faded.push(g) } else { groups.push(g) }
        }
        // Live figures: their meshes skinned by their bones, one draw per mesh and look with its
        // copies (see-through ones and hit flashes apart).
        let Figures { bones, flashes, boxes, outlines: figure_outlines } = figures(st, assets, &cap, v, (right, cam_up), k, &mut instances, &mut groups, &mut faded, &mut stats);
        outlines.extend(figure_outlines);
        seen.extend(boxes.iter().map(|(c, seq)| Seen { figure: true, ..seen_of(c, *seq) }));
        // The ground: its chunks with their materials and what lies on them (the flats' layer), a
        // plane a hair lower under the rest of what is seen (the flats alone), both receiving the
        // shadows. Without the chunks (the ground drawn on the screen before) a plane that only
        // shades.
        // (Six tiles round what is seen, in steps of eight tiles: the shadow map's region stays
        // while the view moves a little, and the map needn't be drawn again.)
        let seen_ground = v.visible();
        let step = 8.0 * 32.0;
        let (lo, hi) = (((vec2(seen_ground.x, seen_ground.y) - 6.0 * 32.0) / step).floor() * step, ((vec2(seen_ground.right(), seen_ground.bottom()) + 6.0 * 32.0) / step).ceil() * step);
        let region = Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y);
        let (ground, flats) = LAYERS.with(|l| {
            let mut l = l.borrow_mut();
            let flats = l.flats_drawn.then(|| l.flats.clone()).flatten();
            l.flats_drawn = false;
            (l.ground.take(), flats)
        });
        let plane = |y: f32| Mat4::from_translation(vec3(region.x, y, region.y)) * Mat4::from_scale(vec3(region.w, 1.0, region.h));
        let mut extras: Vec<Texture2D> = Vec::new();
        // The map's water field (`render::water`) and the chunks' instances (the glow is drawn on them).
        let mut water: Option<std::rc::Rc<super::water::Field>> = None;
        let mut chunk_draws: Vec<(Texture2D, u32)> = Vec::new();
        // (The flats on the screen when no chunk takes them.)
        let mut flats_on_screen = flats.clone();
        if let Some(g) = &ground {
            // (On a map with chasms the chunks cut them out: `tint.w` 2, `fs_terrain`.)
            let cut = if g.chasm.is_some() { 2.0 } else { 1.0 };
            for (texture, origin, size) in &g.chunks {
                instances.push(Instance { model: cols(Mat4::from_translation(vec3(origin.x, 0.0, origin.y)) * Mat4::from_scale(vec3(size.x, 1.0, size.y))), tint: [1.0, 1.0, 1.0, cut], extra: [origin.x, origin.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
                let n = instances.len() as u32;
                groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
                chunk_draws.push((texture.clone(), n - 1));
            }
            water = g.water.clone();
            // The chasms (`render::chasm`): each floor its chunk's ground drawn that deep (`tint`:
            // the cell value, the depth, the floor's code, -1), lava glowing after the light map;
            // the walls solid, faded with depth by the floor's kind (`extra.w`: minus its code,
            // `tint.a` the depth).
            if let Some(ch) = &g.chasm {
                for f in &ch.floors {
                    let Some((texture, origin, _)) = g.chunks.iter().find(|(_, o, _)| *o == f.chunk) else { continue };
                    let m = Mat4::from_translation(vec3(f.rect.x, -f.depth, f.rect.y)) * Mat4::from_scale(vec3(f.rect.w, 1.0, f.rect.h));
                    instances.push(Instance { model: cols(m), tint: [f.value as f32, f.depth, f.floor as f32, -1.0], extra: [origin.x, origin.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
                    let n = instances.len() as u32;
                    groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
                    if f.floor == crate::ground::ChasmFloor::Lava.code() {
                        groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: n - 1..n, kind: Kind::Glow, casts: false, part: None });
                    }
                }
                for w in &ch.walls {
                    instances.push(Instance { model: cols(Mat4::IDENTITY), tint: [1.0, 1.0, 1.0, w.depth], extra: [0.0, 0.0, 0.0, -(w.floor as f32)], ..Default::default() });
                    let n = instances.len() as u32;
                    groups.push(Group { mesh: w.mesh.clone(), texture: Some(w.texture.clone()), instances: n - 1..n, kind: Kind::Solid, casts: true, part: None });
                    if w.floor == crate::ground::ChasmFloor::Lava.code() {
                        groups.push(Group { mesh: w.mesh.clone(), texture: Some(w.texture.clone()), instances: n - 1..n, kind: Kind::Glow, casts: false, part: None });
                    }
                }
                stats.chasm_vertices = ch.vertices;
            }
            // (Below the chasms' floors on a map that has them: it would close them.)
            let under = g.chasm.as_ref().map_or(-0.5, |c| -c.deepest - 1.0);
            instances.push(Instance { model: cols(plane(under)), tint: [1.0; 4], extra: [region.x, region.y, g.atlas_px.x, g.atlas_px.y], ..Default::default() });
            let n = instances.len() as u32;
            groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(st.nothing.clone()), instances: n - 1..n, kind: Kind::Terrain, casts: false, part: None });
            let (ripples, foam) = super::water::textures();
            let field = water.as_ref().map_or_else(|| st.nothing.clone(), |w| w.texture.clone());
            extras = vec![g.atlas.clone(), g.info.clone(), g.noise.clone(), flats.as_ref().map_or_else(|| st.nothing.clone(), |f| f.texture.clone()), field, st.nothing.clone(), ripples, foam];
            stats.chunks = g.chunks.len();
            flats_on_screen = None;
        } else {
            let start = instances.len() as u32;
            instances.push(Instance { model: cols(plane(0.0)), tint: [1.0; 4], extra: [0.0; 4], ..Default::default() });
            groups.push(Group { mesh: st.ground_quad.clone(), texture: None, instances: start..start + 1, kind: Kind::Ground, casts: false, part: None });
        }
        // What is flat (the cards, what was drawn flat), in the order it was drawn: in the
        // upright plane through its anchor that faces the view, so it lands where it was drawn,
        // pushed toward the camera as `card_bias` says.
        let mut flats: Vec<(u32, u8, usize)> = cap.cards.iter().enumerate().map(|(i, c)| (c.slot, 1, i)).chain(loose.iter().enumerate().map(|(i, l)| (l.tag, 0, i))).collect();
        flats.sort_unstable();
        let place = |anchor: Vec2, s: Vec2| {
            let sa = v.to_screen(anchor);
            vec3(anchor.x, 0.0, anchor.y) + right * ((s.x - sa.x) / us) + Vec3::Y * ((sa.y - s.y) / k)
        };
        let mut before: Vec<(Rect, f32)> = Vec::with_capacity(flats.len());
        let mut biases: Vec<f32> = Vec::with_capacity(flats.len());
        let (mut vertices, mut indices): (Vec<Vertex>, Vec<u32>) = (Vec::new(), Vec::new());
        let mut parts: Vec<std::ops::Range<u32>> = Vec::new();
        for &(slot, what, i) in &flats {
            let seq = cap.slots.get(slot as usize).copied().unwrap_or(0);
            let lift = cap.lift_of(seq);
            let (anchor, rect) = if what == 1 {
                let c = &cap.cards[i];
                (c.anchor, c.screen)
            } else {
                let l = &loose[i];
                let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for p in &l.vertices {
                    (lo, hi) = (lo.min(p.position.truncate()), hi.max(p.position.truncate()));
                }
                (cap.anchor_of(seq), Rect::new(lo.x, lo.y, (hi.x - lo.x).max(0.0), (hi.y - lo.y).max(0.0)))
            };
            // (Raised, it shows that much higher; its plane's depth on a screen row is still its
            // anchor's on the ground: `card_bias`'s key.)
            let rect = Rect::new(rect.x, rect.y - lift * k, rect.w, rect.h);
            let f = FlatAt { rect, anchor, at: v.to_screen(anchor), seq };
            let (bias, key) = card_bias(&f, &before, &seen, back, k);
            before.push((rect, key));
            biases.push(bias);
            if what == 0 {
                let l = &loose[i];
                let base = vertices.len() as u32;
                vertices.extend(l.vertices.iter().map(|p| Vertex { position: place(anchor, p.position.truncate()) + Vec3::Y * lift, ..*p }));
                let start = indices.len() as u32;
                indices.extend(l.indices.iter().map(|&j| j + base));
                parts.push(start..indices.len() as u32);
            }
        }
        if !vertices.is_empty() {
            match Rc::get_mut(&mut st.loose) {
                Some(m) => m.set(&vertices, &indices),
                None => st.loose = Rc::new(SceneMesh::new(&vertices, &indices)),
            }
        }
        let mut parts = parts.into_iter();
        let mut last_card: Option<usize> = None;
        for (&(slot, what, i), &bias) in flats.iter().zip(&biases) {
            if what == 1 {
                let c = &cap.cards[i];
                let seq = cap.slots.get(slot as usize).copied().unwrap_or(0);
                let casts = !quiet(seq);
                let up_by = Vec3::Y * cap.lift_of(seq);
                let a3 = vec3(c.anchor.x, 0.0, c.anchor.y) + up_by;
                let p00 = place(c.anchor, vec2(c.screen.x, c.screen.bottom())) + up_by;
                let u = place(c.anchor, vec2(c.screen.right(), c.screen.bottom())) - p00;
                let up = place(c.anchor, vec2(c.screen.x, c.screen.y)) - p00;
                let inst = Instance { model: [[u.x, u.y, u.z, bias], [up.x, up.y, up.z, 0.0], [a3.x, a3.y, a3.z, c.straight as u8 as f32], [p00.x, p00.y, p00.z, 1.0]], tint: rgba(c.tint), extra: c.uv, ..Default::default() };
                if let Some(&ch) = cap.outlined.get(&seq) {
                    outlines.push(OutlineDraw { mesh: st.card_quad.clone(), texture: Some(c.texture.clone()), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::OutlineCard });
                    outline_rects.push(Rect::new(c.screen.x, c.screen.y - cap.lift_of(seq) * k, c.screen.w, c.screen.h));
                }
                instances.push(inst);
                let n = instances.len() as u32;
                match last_card {
                    Some(g) if groups.len() == g + 1 && groups[g].texture.as_ref().map(Texture2D::key) == Some(c.texture.key()) && groups[g].casts == casts => groups[g].instances.end = n,
                    _ => {
                        groups.push(Group { mesh: st.card_quad.clone(), texture: Some(c.texture.clone()), instances: n - 1..n, kind: Kind::Card, casts, part: None });
                        last_card = Some(groups.len() - 1);
                    }
                }
            } else {
                let l = &loose[i];
                let look = match l.look {
                    gfx::scene::Look::Straight => 0.0,
                    gfx::scene::Look::Premultiplied => 1.0,
                    gfx::scene::Look::Silhouette => 2.0,
                };
                instances.push(Instance { model: [[0.0, 0.0, 0.0, bias], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]], tint: [1.0; 4], extra: [look, 0.0, 0.0, 0.0], ..Default::default() });
                let n = instances.len() as u32;
                groups.push(Group { mesh: st.loose.clone(), texture: l.texture.clone(), instances: n - 1..n, kind: Kind::Loose, casts: false, part: parts.next() });
            }
        }
        stats.cards = cap.cards.len();
        stats.loose = loose.len();
        // What is see-through, last: its depth (casting its shadow still), then itself over what it
        // hides (blended once).
        for g in &faded {
            groups.push(Group { mesh: g.mesh.clone(), texture: g.texture.clone(), instances: g.instances.clone(), kind: Kind::FadedDepth, casts: g.casts, part: g.part.clone() });
        }
        for g in faded {
            groups.push(Group { kind: Kind::Faded, casts: false, ..g });
        }
        // The hit flashes over the figures they belong to (their depth is there).
        for g in flashes {
            groups.push(g);
        }
        // The lit panes: into the marks.
        let mut pane_at: HashMap<usize, usize> = HashMap::new();
        let mut panes: Vec<(Texture2D, Vec<Instance>)> = Vec::new();
        for p in &cap.panes {
            let [bl, br, tl] = p.corners;
            let (u, up) = (br - bl, tl - bl);
            // (A hair inside the picture: nearest sampling on its edge could take the next one.)
            let r = p.uv;
            let uv = [r.x + r.w * 0.002, r.y + r.h * 0.002, r.x + r.w * 0.998, r.y + r.h * 0.998];
            let inst = Instance { model: [[u.x, u.y, u.z, 0.0], [up.x, up.y, up.z, 0.0], [0.0; 4], [bl.x, bl.y, bl.z, 1.0]], tint: [1.0, 1.0, 1.0, p.strength.clamp(0.0, 1.0)], extra: uv, ..Default::default() };
            match pane_at.get(&p.texture.key()) {
                Some(&i) => panes[i].1.push(inst),
                None => {
                    pane_at.insert(p.texture.key(), panes.len());
                    panes.push((p.texture.clone(), vec![inst]));
                }
            }
        }
        stats.panes = cap.panes.len();
        for (texture, list) in panes {
            let start = instances.len() as u32;
            instances.extend(list);
            groups.push(Group { mesh: st.card_quad.clone(), texture: Some(texture), instances: start..instances.len() as u32, kind: Kind::Pane, casts: false, part: None });
        }
        // What is outlined: into the mask, after everything; the part of the screen it covers.
        outline_rects.extend(seen.iter().filter(|s| cap.outlined.contains_key(&s.seq)).map(|s| s.rect));
        for o in outlines {
            instances.push(o.inst);
            let n = instances.len() as u32;
            groups.push(Group { mesh: o.mesh, texture: o.texture, instances: n - 1..n, kind: o.kind, casts: false, part: o.part });
        }
        let outline_rect = outline_rects.into_iter().reduce(|a, b| a.combine_with(b));
        // The light (the sun in steps of two minutes of the clock: the shadow map needn't be drawn
        // again every frame while the clock runs).
        let (sky_col, earth_col) = (vec3(0.52, 0.56, 0.66), vec3(0.34, 0.31, 0.28));
        // The lamps nearest the view's middle whose circles reach what is seen, in the light
        // pass's order.
        let (lamp_ambient, near) = match LAMPS_NOW.with(|n| n.borrow_mut().take()) {
            Some((ambient, list)) => {
                let mut near: Vec<(usize, Lamp)> = list.into_iter().enumerate().filter(|(_, l)| overlap(Rect::new(l.circle.x - l.radius, l.circle.y - l.radius, 2.0 * l.radius, 2.0 * l.radius), seen_ground)).collect();
                near.sort_by(|a, b| a.1.circle.distance_squared(v.target).total_cmp(&b.1.circle.distance_squared(v.target)));
                near.truncate(LAMPS);
                near.sort_by_key(|(k, _)| *k);
                (ambient, near.into_iter().map(|(_, l)| l).collect::<Vec<_>>())
            }
            None => (WHITE, Vec::new()),
        };
        stats.lamps = near.len();
        let (sun_dir, strength, key, key_color) = sun(Sky { hour: (sky.hour * 30.0).round() / 30.0, ..sky });
        // (Down to the deepest chasm's floor: shadows fall into it.)
        let bottom = ground.as_ref().and_then(|g| g.chasm.as_ref()).map_or(0.0, |c| -c.deepest);
        let (light, depth_px) = light_matrix(sun_dir, region, bottom, 12.0 * 32.0);
        let shadows = opts.shadows && strength > 0.0;
        // Inside a building: the windows' patches nearest the view (as the shader knows them) and
        // the lights that cast, each drawing its part of the shadow map ([`indoor`]).
        let (in_patches, in_casters) = INDOOR_NOW.with(|n| n.borrow_mut().take()).unwrap_or_default();
        let mut shown: Vec<usize> = (0..in_patches.len()).filter(|&k| overlap(in_patches[k].bounds(), seen_ground)).collect();
        shown.sort_by(|&a, &b| in_patches[a].center().distance_squared(v.target).total_cmp(&in_patches[b].center().distance_squared(v.target)));
        shown.truncate(PATCHES);
        let mut casters: Vec<CasterView> = if opts.shadows && !shadows {
            in_casters.iter().filter_map(|c| caster_view(c, &near, &shown, opts.shadow_size, sky.softness)).take(super::interior::CASTERS).collect()
        } else {
            Vec::new()
        };
        // (Side by side in the map's top half, a square each.)
        for (k, c) in casters.iter_mut().enumerate() {
            c.3[0] = k as f32 * 0.5;
        }
        let lit_inside = !casters.is_empty();
        stats.casters = casters.len();
        // The shadow map is drawn again when what casts or the sun changed; when only figures'
        // bones did (standing and breathing), every few frames.
        let redraw = (shadows || lit_inside) && {
            let mut still = Fnv::new();
            still.floats(&light.to_cols_array());
            for c in &casters {
                still.floats(&c.0.to_cols_array());
            }
            still.words(&[opts.shadow_size as u64, assets.generation]);
            for g in groups.iter().filter(|g| g.casts) {
                let part = g.part.clone().unwrap_or(0..u32::MAX);
                still.words(&[Rc::as_ptr(&g.mesh) as usize as u64, g.texture.as_ref().map_or(0, |t| t.key() as u64), g.kind as u64, part.start as u64, part.end as u64]);
                for i in &instances[g.instances.start as usize..g.instances.end as usize] {
                    for c in &i.model {
                        still.floats(c);
                    }
                    still.floats(&i.tint);
                    still.floats(&i.extra);
                    still.floats(&i.skin);
                }
            }
            let mut moving = Fnv::new();
            for b in &bones {
                moving.floats(b);
            }
            let (still, moving) = (still.0, moving.0);
            let again = match st.shadow_keys {
                Some((s, m)) => s != still || (m != moving && st.frames >= st.shadow_frame + BONES_EVERY),
                None => true,
            };
            if again {
                st.shadow_keys = Some((still, moving));
                st.shadow_frame = st.frames;
            }
            again
        };
        if !(shadows || lit_inside) {
            st.shadow_keys = None;
        }
        // The water: seen this frame, mirrored with the player's reflections; the lamps' streaks
        // on it glow after the light map.
        let water_seen = water.as_ref().is_some_and(|w| w.shown([vec2(0.0, 0.0), vec2(v.screen.x, 0.0), v.screen, vec2(0.0, v.screen.y)].map(|s| v.to_world(s))));
        stats.water = water_seen;
        let mirrored = water_seen && opts.reflections;
        if water_seen && !near.is_empty() {
            for (texture, k) in &chunk_draws {
                groups.push(Group { mesh: st.ground_quad.clone(), texture: Some(texture.clone()), instances: *k..*k + 1, kind: Kind::Glow, casts: false, part: None });
            }
        }
        // (The map's size on a map with chasms: what lies below the ground is not seen past its edge.)
        let chasm_map = ground.as_ref().and_then(|g| g.chasm.as_ref()).map_or(Vec2::ZERO, |c| c.size);
        let water_rows = |pass| super::water::globals(pass, sky.hour, sky.outdoor, sky.rain, if sky.indoors { crate::map::Wind::CALM } else { sky.wind }, water.as_deref());
        let mut globals = Globals {
            view_proj: vp.to_cols_array(),
            light: light.to_cols_array(),
            // (w: how strong the shadows are, on the models' key light.)
            key: [key.x, key.y, key.z, strength],
            sun: [sun_dir.x, sun_dir.y, sun_dir.z, shadows as u8 as f32],
            // Ground shadow's darkness, a card's in shadow, the depth bias, a shadow-map texel.
            shade: [GROUND_SHADE * strength, 0.45 * strength, 1.5 * depth_px, sky.softness.clamp(0.0, 4.0) / opts.shadow_size as f32],
            sky: [sky_col.x, sky_col.y, sky_col.z, 0.0],
            earth: [earth_col.x, earth_col.y, earth_col.z, chasm_map.x],
            key_color: [key_color.x, key_color.y, key_color.z, chasm_map.y],
            camera: [back.x, back.y, back.z, 0.0],
            time: {
                let (tw, th) = ((screen_width().round().max(1.0) as u32 * opts.smoothing.factor()) as f32, (screen_height().round().max(1.0) as u32 * opts.smoothing.factor()) as f32);
                [shader_time(), 1.0 / tw, 1.0 / th, 0.0]
            },
            ambient: [lamp_ambient.r, lamp_ambient.g, lamp_ambient.b, near.len() as f32],
            to_ground: {
                // (A pixel of the picture is 1 / factor of the screen's.)
                let f = opts.smoothing.factor() as f32;
                let o = v.to_world(Vec2::ZERO);
                let (ax, ay) = (v.to_world(vec2(1.0 / f, 0.0)) - o, v.to_world(vec2(0.0, 1.0 / f)) - o);
                [[o.x, o.y, ax.x, ax.y], [ay.x, ay.y, 0.0, 0.0]]
            },
            lamps: {
                let mut rows = [[0.0; 4]; 3 * LAMPS];
                for (k, l) in near.iter().enumerate() {
                    rows[3 * k] = [l.under.x, l.under.y, l.radius, l.height];
                    rows[3 * k + 1] = [l.color.x, l.color.y, l.color.z, l.strength];
                    rows[3 * k + 2] = [l.circle.x, l.circle.y, 0.0, 0.0];
                }
                rows
            },
            water: water_rows(super::water::Pass::Plain),
            indoor: [shown.len() as f32, casters.len() as f32, 0.0, 0.0],
            patches: {
                let mut rows = [[0.0; 4]; 3 * PATCHES];
                for (j, &k) in shown.iter().enumerate() {
                    let p = &in_patches[k];
                    rows[3 * j] = [p.origin.x, p.origin.y, p.u.x, p.u.y];
                    rows[3 * j + 1] = [p.v.x, p.v.y, p.soft, 0.0];
                    rows[3 * j + 2] = [p.color.x, p.color.y, p.color.z, p.strength.clamp(0.0, 1.0)];
                }
                rows
            },
            casters: {
                let mut rows = [[0.0; 4]; 6 * super::interior::CASTERS];
                for (k, (m, _, which, info)) in casters.iter().enumerate() {
                    let c = m.to_cols_array_2d();
                    rows[6 * k..6 * k + 4].copy_from_slice(&c);
                    rows[6 * k + 4] = *info;
                    rows[6 * k + 5] = [which[0], which[1], 0.0, 0.0];
                }
                rows
            },
        };
        let draws: Vec<SceneDraw> = groups.iter().map(|g| SceneDraw { mesh: &g.mesh, texture: g.texture.as_ref(), instances: g.instances.clone(), kind: g.kind, casts: g.casts && (shadows || lit_inside), part: g.part.clone() }).collect();
        stats.draws = draws.len();
        stats.mesh_mb = (st.meshes.values().flatten().map(|e| e.mesh.bytes()).sum::<u64>() + st.figure_meshes.values().flatten().map(|(m, _)| m.bytes()).sum::<u64>()) as f64 / (1024.0 * 1024.0);
        let (w, h) = (screen_width().round().max(1.0) as u32, screen_height().round().max(1.0) as u32);
        // What stands drawn mirrored through the water's plane, half the screen's size, without
        // lamps and shadows (what is under the water left out: `mirror_cut`), for the water to read.
        if mirrored {
            let _t = crate::perf::span("water_mirror");
            if st.mirror.is_none() {
                st.mirror = Scene::new(SHADER).map_err(|e| eprintln!("[3d] the water's reflections: {e}")).ok();
            }
            let (mw, mh) = ((w / 2).max(1), (h / 2).max(1));
            let mut mg = globals.clone();
            mg.view_proj = (vp * Mat4::from_scale(vec3(1.0, -1.0, 1.0))).to_cols_array();
            mg.camera = [back.x, -back.y, back.z, 0.0];
            mg.time = [mg.time[0], 1.0 / mw as f32, 1.0 / mh as f32, 0.0];
            mg.ambient[3] = 0.0;
            mg.sun[3] = 0.0;
            mg.indoor = [0.0; 4];
            mg.water = water_rows(super::water::Pass::Mirror);
            let mdraws: Vec<SceneDraw> = draws.iter().filter(|d| matches!(d.kind, Kind::Solid | Kind::Card | Kind::FadedDepth | Kind::Faded)).map(|d| SceneDraw { mesh: d.mesh, texture: d.texture, instances: d.instances.clone(), kind: d.kind, casts: false, part: d.part.clone() }).collect();
            let spot = (gfx::scene::made_on_the_spot(), crate::sys::now_secs());
            let picture = st.mirror.as_mut().map(|m| {
                let refs: Vec<&Texture2D> = extras.iter().collect();
                let frame = SceneFrame { width: mw, height: mh, smoothing: Smoothing::None, shadow_size: 0, shadow_redraw: false, shadow_views: &[], globals: &mg.bytes(), instances: &instances, bones: &bones, draws: &mdraws, extras: &refs };
                m.draw(&frame).picture
            });
            on_the_spot("mirror", spot);
            if let Some(p) = picture {
                extras[5] = p;
                globals.water = water_rows(super::water::Pass::Mirrored);
                stats.mirrored = true;
            }
        }
        let extra_refs: Vec<&Texture2D> = extras.iter().collect();
        // Inside, each caster's part of the shadow map, drawn with its own camera.
        let view_bytes: Vec<Vec<u8>> = casters
            .iter()
            .map(|(m, sun_row, ..)| {
                let mut vg = globals.clone();
                vg.light = m.to_cols_array();
                vg.sun = *sun_row;
                vg.bytes()
            })
            .collect();
        let half = opts.shadow_size as f32 / 2.0;
        let views: Vec<gfx::scene::ShadowView> = view_bytes.iter().enumerate().map(|(k, b)| gfx::scene::ShadowView { globals: b, viewport: [k as f32 * half, 0.0, half, half] }).collect();
        let frame = SceneFrame { width: w, height: h, smoothing: opts.smoothing, shadow_size: if shadows || lit_inside { opts.shadow_size } else { 0 }, shadow_redraw: redraw, shadow_views: &views, globals: &globals.bytes(), instances: &instances, bones: &bones, draws: &draws, extras: &extra_refs };
        let spot = (gfx::scene::made_on_the_spot(), crate::sys::now_secs());
        let pictures = st.scene.draw(&frame);
        on_the_spot("main", spot);
        stats.shadow_drawn = pictures.shadow_drawn;
        st.shadow_draws += pictures.shadow_drawn as u64;
        drop(draws);
        drop(groups);
        stats.target_mb = st.scene.bytes() as f64 / (1024.0 * 1024.0);
        set_default_camera();
        let whole = DrawTextureParams { dest_size: Some(vec2(screen_width(), screen_height())), ..Default::default() };
        gl_use_material(&st.composite);
        if let Some(f) = &flats_on_screen {
            draw_texture_ex(&f.texture, 0.0, 0.0, WHITE, whole.clone());
        }
        draw_texture_ex(&pictures.picture, 0.0, 0.0, WHITE, whole.clone());
        // The panes' marks: the screen's alpha `1 - strength` where a lit pane shows.
        if let (Some(marks), Some(mark)) = (&pictures.marks, super::lighting::pane_mark()) {
            gl_use_material(&mark);
            draw_texture_ex(marks, 0.0, 0.0, WHITE, whole);
        }
        gl_use_default_material();
        st.picture = Some(pictures.picture);
        st.marks = pictures.marks;
        st.glow = pictures.glow;
        st.outline = match (pictures.outline, outline_rect) {
            (Some(mask), Some(rect)) => Some((mask, rect, cap.colours.clone())),
            _ => None,
        };
        st.outlined = None;
        st.last = stats;
        st.frames += 1;
        if st.frames % 600 == 1 {
            let o = opts;
            // (shadow_draws: the frames that drew the shadow map since the last line, of how many.)
            crate::perf::say(&format!(
                "scene3d solids={} models={} blocks={} cards={} loose={} faded={} panes={} lamps={} figures={} bones={} chunks={} chasm_vertices={} draws={} triangles={} mesh_mb={:.1} target_mb={:.1} smoothing={:?} shadows={} shadow_size={} shadow_draws={}/{} poses={}",
                stats.solids, stats.models, stats.blocks, stats.cards, stats.loose, stats.faded, stats.panes, stats.lamps, stats.figures, stats.bones, stats.chunks, stats.chasm_vertices, stats.draws, stats.triangles, stats.mesh_mb, stats.target_mb, o.smoothing, shadows, o.shadow_size, st.shadow_draws, st.frames - st.shadow_since, assets.models.poses_report()
            ));
            st.shadow_draws = 0;
            st.shadow_since = st.frames;
        }
        Some(stats)
    })
}

/// What [`caster_view`] gives a caster: its matrix, its sun for the shadow pass, which light it is to the shader, where and how to look.
type CasterView = (Mat4, [f32; 4], [f32; 2], [f32; 4]);

/// The camera of light caster `c` inside a building ([`indoor`]) for its part of a shadow map
/// `size` texels a side (a square of half its side), with the frame's lamps `near` and the
/// patches the shader has (`shown`: their numbers among those given): its matrix (wgpu's clip
/// space), what the shadow pass reads as its sun (a lamp: where it shines from, w 2; a window: the
/// sun's direction, w 1), which light it is to the shader (1 a lamp, 2 a patch; its number) and
/// its row of where and how to look (left filled in by the caller; width, a texel, the depth's
/// bias). None when its light isn't among them.
fn caster_view(c: &super::interior::Caster, near: &[Lamp], shown: &[usize], size: u32, softness: f32) -> Option<CasterView> {
    let texel = softness.clamp(0.0, 4.0).max(0.5) / size.max(1) as f32;
    match *c {
        super::interior::Caster::Lamp { under, height, radius } => {
            let k = near.iter().position(|l| l.under.distance(under) < 0.5 && (l.height - height).abs() < 0.5)?;
            // Looking straight down from the lamp over its reach on the floor: the floor is square
            // to the camera, so its texels are even.
            let eye = vec3(under.x, height, under.y);
            let (near_z, far_z) = (1.0, height * 1.25 + 16.0);
            let fov = (2.0 * (radius / height.max(1.0)).atan()).clamp(0.2, 3.05);
            let m = glam::camera::rh::proj::directx::perspective(fov, 1.0, near_z, far_z) * glam::camera::rh::view::look_at_mat4(eye, eye - Vec3::Y, -Vec3::Z);
            // (The depth a pixel and a half deep at the floor.)
            let bias = 1.5 * far_z * near_z / ((far_z - near_z) * height * height).max(1e-3);
            Some((m, [under.x, height, under.y, 2.0], [1.0, k as f32], [0.0, 0.5, texel, bias]))
        }
        super::interior::Caster::Window { patch, sun, region, top } => {
            let j = shown.iter().position(|&k| k == patch)?;
            let (m, depth_px) = light_matrix(sun, region, 0.0, top);
            Some((m, [sun.x, sun.y, sun.z, 1.0], [2.0, j as f32], [0.0, 0.5, texel, 1.5 * depth_px]))
        }
    }
}

/// A bone into the frame's bones: its matrix's first three rows.
fn push_bone(out: &mut Vec<[f32; 4]>, m: &Mat4) {
    let c = m.to_cols_array_2d();
    for r in 0..3 {
        out.push([c[0][r], c[1][r], c[2][r], c[3][r]]);
    }
}

/// The direction on the ground the screen shows going along `s` (pixels, y down), for a camera
/// with `right` and `up` (a step `g` on the ground goes `g · right` across and `-g · up` down).
fn ground_dir(right: Vec3, up: Vec3, s: Vec2) -> Vec3 {
    let (a, b, c, d) = (right.x, right.z, -up.x, -up.z);
    let det = a * d - b * c;
    if det.abs() < 1e-6 {
        return Vec3::X;
    }
    vec3((s.x * d - b * s.y) / det, 0.0, (a * s.y - c * s.x) / det).normalize_or(Vec3::X)
}

/// How far a standing figure is lifted (world pixels) so that nothing of it is under the ground:
/// its pose's lowest point `lo_y` (the pose's units, `scale` world pixels each). A clip that ends
/// below its origin (the flyers' fall) hid its corpse under the ground, where its picture had
/// been drawn over it. A walking foot's dip under the ground (less than [`DIP`]) is left: a figure
/// would bob with its steps.
fn out_of_ground(lo_y: f32, scale: f32) -> f32 {
    (-lo_y * scale - DIP).max(0.0)
}

/// How deep (world pixels) a standing figure may reach under the ground ([`out_of_ground`]).
const DIP: f32 = 2.0;

/// A figure drawn last frame (the anchor it was drawn at, its box's corners, lying: drawn on its
/// back): [`drawn_figure`].
type DrawnFigure = (Vec2, [Vec3; 8], bool);

thread_local! {
    static DRAWN: RefCell<Vec<DrawnFigure>> = const { RefCell::new(Vec::new()) };
}

/// The figure drawn at ground point `anchor` in the last frame: the box round its pose (world
/// pixels, y up; with all drawn there, a mount's rider too) and whether it was laid on its back
/// (in a bed, a body without a `die` clip). None when nothing was drawn there.
pub fn drawn_figure(anchor: Vec2) -> Option<((Vec3, Vec3), bool)> {
    DRAWN.with(|d| {
        d.borrow().iter().filter(|(a, ..)| a.distance_squared(anchor) < 0.25).fold(None, |acc: Option<((Vec3, Vec3), bool)>, (_, c, lying)| {
            let (lo, hi) = c.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            Some(match acc {
                Some(((l, h), y)) => ((l.min(lo), h.max(hi)), y || *lying),
                None => ((lo, hi), *lying),
            })
        })
    })
}

/// What [`figures`] gives the frame: the bones' rows, the hit flashes' groups (drawn last) and
/// each figure's box (its corners, its number in the depth order) for the flat things' depth.
struct Figures {
    bones: Vec<[f32; 4]>,
    flashes: Vec<Group>,
    boxes: Vec<([Vec3; 8], u32)>,
    /// The outlined figures' meshes ([`outline`]).
    outlines: Vec<OutlineDraw>,
}

/// A thing outlined ([`outline`]): its mesh and texture drawn again into the outline's mask, the
/// instance tinted with its channel ([`channel`]).
struct OutlineDraw {
    mesh: Rc<SceneMesh>,
    texture: Option<Texture2D>,
    inst: Instance,
    part: Option<std::ops::Range<u32>>,
    kind: Kind,
}

/// The tint that marks channel `k` of the outline's mask.
fn channel(k: usize) -> [f32; 4] {
    let mut c = [0.0, 0.0, 0.0, 1.0];
    c[k.min(2)] = 1.0;
    c
}

/// Figures' instances of one mesh and texture drawn one way (0 solid, 1 see-through, 2 the hit
/// flash).
type FigureList = (Rc<SceneMesh>, Option<Texture2D>, u8, Vec<Instance>);

/// The figures of `cap` into the frame: a group per mesh, look and how it is drawn (solid ones
/// into `groups`, see-through ones into `faded`, with their instances), and what else the frame
/// needs of them ([`Figures`]).
#[allow(clippy::too_many_arguments)]
fn figures(st: &mut State, assets: &super::Assets, cap: &Capture, v: iso::View, (right, up): (Vec3, Vec3), k: f32, instances: &mut Vec<Instance>, groups: &mut Vec<Group>, faded: &mut Vec<Group>, stats: &mut Stats) -> Figures {
    let us = v.upright_scale();
    // (As the cards: a screen point in the upright plane through the anchor.)
    let place = |anchor: Vec2, s: Vec2| {
        let sa = v.to_screen(anchor);
        vec3(anchor.x, 0.0, anchor.y) + right * ((s.x - sa.x) / us) + Vec3::Y * ((sa.y - s.y) / k)
    };
    // The pose's space is turned against the world as the pictures were seen ([`model::ISO_TURN`]).
    let unturn = Mat4::from_rotation_y(-model::ISO_TURN);
    let mut bones = Vec::new();
    let mut boxes = Vec::new();
    let mut drawn = Vec::new();
    let mut outlines = Vec::new();
    // By mesh, texture and how it is drawn (0 solid, 1 see-through, 2 the hit flash).
    let mut lists: Vec<FigureList> = Vec::new();
    let mut at: HashMap<(model::FigureMesh, usize, u8), usize> = HashMap::new();
    // (Cloth that sways: each owner's chains stepped on to this frame; those not drawn for a while forgotten.)
    let now = gfx::time::shader_time();
    super::sway::forget_old(now);
    for f in &cap.figures {
        let l = &f.live;
        let mirror = if f.flip { Mat4::from_cols(Vec4::Z, Vec4::Y, Vec4::X, Vec4::W) } else { Mat4::IDENTITY };
        let body = mirror * Mat4::from_scale(Vec3::splat(l.scale * f.size)) * unturn;
        let corners = |m: Mat4| Bounds { lo: l.lo, hi: l.hi, scale: 1.0, yaw: 0.0 }.corners(m);
        // (On something walked on: the ground it stands on is that high.)
        let lift = cap.lift_of(f.seq);
        let (m, cut) = match f.lay {
            Lay::Stand => (Mat4::from_translation(place(f.anchor, f.feet) + Vec3::Y * (lift + out_of_ground(l.lo.y, l.scale * f.size))) * body, 0.0),
            Lay::Cut(y) => (Mat4::from_translation(place(f.anchor, f.feet) + Vec3::Y * lift) * body, (place(f.anchor, vec2(f.feet.x, y)).y + lift).max(lift)),
            Lay::Lie { center, angle } => {
                // On its back, its front to the sky, its head along the ground where the
                // picture's top would point.
                let d = ground_dir(right, up, vec2(angle.sin(), -angle.cos()));
                let lie = Mat4::from_cols(d.cross(Vec3::Y).extend(0.0), d.extend(0.0), Vec4::Y, Vec4::W) * body;
                let (lo, hi) = corners(lie).iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                // Its middle where the picture's would be, no part of it under the ground.
                let c = place(f.anchor, center) + Vec3::Y * lift;
                let mid = (lo + hi) / 2.0;
                let y = c.y.max(lift + (hi.y - lo.y) / 2.0);
                (Mat4::from_translation(vec3(c.x - mid.x, y - mid.y, c.z - mid.z)) * lie, 0.0)
            }
        };
        let class = if f.flash {
            2
        } else if see_through(f.tint) {
            1
        } else {
            0
        };
        if class != 2 {
            boxes.push((corners(m), f.seq));
            drawn.push((f.anchor, corners(m), matches!(f.lay, Lay::Lie { .. })));
            stats.figures += 1;
        }
        for p in &l.parts {
            let Some((mesh, triangles)) = st.figure_mesh(&assets.models, &p.mesh) else { continue };
            let base = (bones.len() / 3) as f32;
            let swung = match (&p.sway, f.owner) {
                (Some(sway), Some(owner)) => {
                    let _t = crate::perf::span("sway");
                    super::sway::live_bones(owner, mesh_key(&p.mesh), sway, m, lift, now)
                }
                _ => Vec::new(),
            };
            if swung.is_empty() {
                for b in &p.bones {
                    push_bone(&mut bones, b);
                }
            } else {
                let mut own = p.bones.clone();
                for (k, b) in swung {
                    if let Some(x) = own.get_mut(k) {
                        *x = b;
                    }
                }
                for b in &own {
                    push_bone(&mut bones, b);
                }
            }
            stats.triangles += triangles;
            let inst = Instance { model: cols(m), tint: rgba(f.tint), extra: [l.near as u8 as f32, 0.0, 0.0, 0.0], skin: [base, cut, (class == 2) as u8 as f32, 0.0] };
            if let Some(&ch) = cap.outlined.get(&f.seq).filter(|_| class != 2) {
                outlines.push(OutlineDraw { mesh: mesh.clone(), texture: p.texture.clone(), inst: Instance { tint: channel(ch), ..inst }, part: None, kind: Kind::Outline });
            }
            let key = (p.mesh.clone(), p.texture.as_ref().map_or(0, Texture2D::key), class);
            match at.get(&key) {
                Some(&i) => lists[i].3.push(inst),
                None => {
                    at.insert(key, lists.len());
                    lists.push((mesh, p.texture.clone(), class, vec![inst]));
                }
            }
        }
    }
    stats.bones = bones.len() / 3;
    DRAWN.with(|d| *d.borrow_mut() = drawn);
    let mut flashes = Vec::new();
    for (mesh, texture, class, list) in lists {
        let start = instances.len() as u32;
        instances.extend(list);
        // (A faded figure's depth casts its shadow: `casts` in the list of what is see-through.)
        let g = Group { mesh, texture, instances: start..instances.len() as u32, kind: if class == 2 { Kind::Faded } else { Kind::Solid }, casts: class != 2, part: None };
        match class {
            0 => groups.push(g),
            1 => faded.push(g),
            _ => flashes.push(g),
        }
    }
    Figures { bones, flashes, boxes, outlines }
}

/// A number for a figure's mesh (which piece's chains are whose: [`super::sway::live_bones`]).
fn mesh_key(m: &model::FigureMesh) -> u64 {
    let mut h = Fnv::new();
    let (k, id) = match m {
        model::FigureMesh::Model(id) => (1, id),
        model::FigureMesh::Rest(id) => (2, id),
        model::FigureMesh::Item(id) => (3, id),
    };
    h.words(&[k]);
    for b in id.bytes() {
        h.words(&[b as u64]);
    }
    h.0
}

/// Draws live figure `live` through the scene's pass into a picture laid over `dest` (the
/// coordinates drawn in now), showing `part` of its cell (the cell's pixels) as its rendered
/// picture would have, tinted `tint`: the figures of the game's windows (portraits, the
/// creator, the character's window). The key light from the north-west, no shadows.
pub fn figure_picture(models: &model::Models, live: &model::Live, dest: Rect, part: Rect, tint: Color) {
    if part.w <= 0.0 || part.h <= 0.0 {
        return;
    }
    let to_screen = to_screen_now();
    let (a, b) = (to_screen(vec2(dest.x, dest.y)), to_screen(vec2(dest.right(), dest.bottom())));
    let (w, h) = ((b.x - a.x).abs().ceil().max(1.0) as u32, (b.y - a.y).abs().ceil().max(1.0) as u32);
    if w > 4096 || h > 4096 {
        return;
    }
    let vp = to_part(part) * live.to_cell() * Mat4::from_scale(Vec3::splat(1.0 / live.scale));
    let Some(picture) = live_draw(models, &live.parts, live.scale, live.near, vp, (w, h), options().smoothing, Still::Lit) else { return };
    STATE.with(|s| {
        let s = s.borrow();
        let Some(st) = s.as_ref() else { return };
        gl_use_material(&st.composite);
        draw_texture_ex(&picture, dest.x, dest.y, model::premul(tint), DrawTextureParams { dest_size: Some(dest.size()), ..Default::default() });
        gl_use_default_material();
    });
}

/// The cell's pixels of `part` -> a picture's clip space (wgpu's depth 0..1).
fn to_part(part: Rect) -> Mat4 {
    Mat4::from_cols(vec4(2.0 / part.w, 0.0, 0.0, 0.0), vec4(0.0, -2.0 / part.h, 0.0, 0.0), vec4(0.0, 0.0, 0.5, 0.0), vec4(-1.0 - 2.0 * part.x / part.w, 1.0 + 2.0 * part.y / part.h, 0.5, 1.0))
}

/// The picture of live figure `live` showing `part` of its cell (the cell's pixels), `w` x `h`
/// pixels, drawn through the scene's pass as [`figure_picture`] draws it, smoothed by drawing it
/// twice as large: the pictures of poses (`Models::picture`: the editor's thumbnails and
/// workshops, `Models::sheet`, `bust_image`). Premultiplied; valid
/// until the next picture of the same size is drawn.
pub fn live_picture(models: &model::Models, live: &model::Live, part: Rect, w: u32, h: u32) -> Option<Texture2D> {
    if part.w <= 0.0 || part.h <= 0.0 || w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let smoothing = if w.max(h) * 2 <= 4096 { Smoothing::Super2 } else { Smoothing::None };
    let vp = to_part(part) * live.to_cell() * Mat4::from_scale(Vec3::splat(1.0 / live.scale));
    live_draw(models, &live.parts, live.scale, live.near, vp, (w, h), smoothing, Still::Lit)
}

/// Meshes `parts` (their bones in world pixels) seen through `view` (wgpu's clip space), `w` x `h`
/// pixels, lit as [`figure_picture`] lights them, without smoothing (an item's icon:
/// `Models::render_item_icon`). Premultiplied; valid until the next picture of the same size is
/// drawn.
pub fn parts_picture(models: &model::Models, parts: &[model::LivePart], view: Mat4, w: u32, h: u32) -> Option<Texture2D> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    live_draw(models, parts, 1.0, false, view, (w, h), Smoothing::None, Still::Lit)
}

/// What a picture of a live pose holds ([`live_draw`]; the scene shader's `g.time.w`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Still {
    /// Lit as the game's windows light figures.
    Lit = 0,
    /// Its colours without light.
    Colour = 1,
    /// Its normals (0..1 per axis).
    Normal = 2,
    /// Its depth (0..1: red, and the fraction of its 255ths in green).
    Depth = 3,
}

/// The pictures a sketch is made from ([`super::sketch`], `Models::still`): the colours, the
/// normals and the depth of the meshes `parts` (`scale` world pixels per unit) seen through
/// `view` (GL's depth -1..1), `w` x `h` pixels, read back from the card (rows top first).
pub fn live_stills(models: &model::Models, parts: &[model::LivePart], scale: f32, view: Mat4, w: u32, h: u32) -> Option<[Image; 3]> {
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }
    let depth = Mat4::from_cols(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 0.5, 0.0), vec4(0.0, 0.0, 0.5, 1.0));
    let vp = depth * view * Mat4::from_scale(Vec3::splat(1.0 / scale));
    let read = |what: Still| live_draw(models, parts, scale, false, vp, (w, h), Smoothing::None, what).map(|t| t.get_texture_data());
    Some([read(Still::Colour)?, read(Still::Normal)?, read(Still::Depth)?])
}

/// Draws the meshes `parts` of a live pose (`scale` world pixels per unit; `near`: the shade near
/// the ground) through the figures' scene pass with `vp` (the pose's world pixels -> clip space)
/// into a picture `size` pixels large: lit with the key light from the north-west and no shadows,
/// or as `what` says.
#[allow(clippy::too_many_arguments)]
fn live_draw(models: &model::Models, parts: &[model::LivePart], scale: f32, near: bool, vp: Mat4, size: (u32, u32), smoothing: Smoothing, what: Still) -> Option<Texture2D> {
    let (w, h) = size;
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = State::new();
        }
        let st = s.as_mut()?;
        if st.pictures.is_none() {
            st.pictures = Scene::new(SHADER).map_err(|e| eprintln!("[3d] the figures' pass: {e}")).ok();
        }
        // The pose's space in world pixels (the shade near the ground is measured in them).
        let world = Mat4::from_scale(Vec3::splat(scale));
        let (mut bones, mut instances, mut list) = (Vec::new(), Vec::new(), Vec::new());
        for p in parts {
            let Some((mesh, _)) = st.figure_mesh(models, &p.mesh) else { continue };
            let base = (bones.len() / 3) as f32;
            for b in &p.bones {
                push_bone(&mut bones, b);
            }
            instances.push(Instance { model: cols(world), tint: [1.0; 4], extra: [near as u8 as f32, 0.0, 0.0, 0.0], skin: [base, 0.0, 0.0, 0.0] });
            list.push((mesh, p.texture.clone()));
        }
        if list.is_empty() {
            return None;
        }
        // The poses' key light (as the pose shader before 0.39 lit them).
        let key = vec3(-0.45, 0.75, 0.55).normalize();
        let globals = Globals {
            view_proj: vp.to_cols_array(),
            light: Mat4::IDENTITY.to_cols_array(),
            key: [key.x, key.y, key.z, 1.0],
            sun: [0.0, 1.0, 0.0, 0.0],
            shade: [0.0; 4],
            sky: [0.52, 0.56, 0.66, 0.0],
            earth: [0.34, 0.31, 0.28, 0.0],
            key_color: [0.78, 0.72, 0.60, 0.0],
            camera: [0.0, 0.5, 0.866, 0.0],
            time: [0.0, 0.0, 0.0, what as u8 as f32],
            ambient: [1.0, 1.0, 1.0, 0.0],
            to_ground: [[0.0; 4]; 2],
            lamps: [[0.0; 4]; 3 * LAMPS],
            water: [[0.0; 4]; 6],
            ..Globals::zero()
        };
        let draws: Vec<SceneDraw> = list.iter().enumerate().map(|(i, (m, t))| SceneDraw { mesh: m, texture: t.as_ref(), instances: i as u32..i as u32 + 1, kind: Kind::Solid, casts: false, part: None }).collect();
        let frame = SceneFrame { width: w, height: h, smoothing, shadow_size: 0, shadow_redraw: false, shadow_views: &[], globals: &globals.bytes(), instances: &instances, bones: &bones, draws: &draws, extras: &[] };
        let scene = st.pictures.as_mut()?;
        Some(scene.draw(&frame).picture)
    })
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
    /// colour, its strength), (its circle's middle x, y, -, -).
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
const SHADER: &str = concat!(
    r#"
struct Globals {
    view_proj: mat4x4<f32>,
    light: mat4x4<f32>,
    key: vec4<f32>,
    sun: vec4<f32>,
    shade: vec4<f32>,
    sky: vec4<f32>,
    earth: vec4<f32>,
    key_color: vec4<f32>,
    camera: vec4<f32>,
    time: vec4<f32>,
    ambient: vec4<f32>,
    to_ground: array<vec4<f32>, 2>,
    // A lamp: (under it x, z, its circle's radius, its height), (its colour, its strength),
    // (its circle's middle x, y, -, -).
    lamps: array<vec4<f32>, 24>,
    // The water's (`render::water::globals`).
    water: array<vec4<f32>, 6>,
    // Inside a building: how many patches and casters follow (`indoor`).
    indoor: vec4<f32>,
    // A window's patch of daylight: (corner x, y, first edge x, y), (second edge x, y, soft, -),
    // (colour, strength).
    patches: array<vec4<f32>, 12>,
    // A light casting shadows inside: its camera (four columns), (its part of the shadow map: left,
    // width; a texel, the depth bias), (1 a lamp, 2 a patch; its number).
    casters: array<vec4<f32>, 12>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> Bones: array<vec4<f32>>;
@group(1) @binding(0) var Texture: texture_2d<f32>;
@group(1) @binding(1) var TextureSampler: sampler;
// What of the texture glows (a model's emissive texture; black without one): added after the light.
@group(1) @binding(2) var Emissive: texture_2d<f32>;
@group(1) @binding(3) var EmissiveSampler: sampler;
@group(2) @binding(0) var ShadowMap: texture_depth_2d;
@group(2) @binding(1) var ShadowSampler: sampler_comparison;
// The ground's: the materials' atlas and table, the noise, what lies on the ground (the water's
// four textures follow, `render/water.rs`).
@group(3) @binding(0) var Atlas: texture_2d<f32>;
@group(3) @binding(1) var AtlasSampler: sampler;
@group(3) @binding(2) var Info: texture_2d<f32>;
@group(3) @binding(3) var InfoSampler: sampler;
@group(3) @binding(4) var Noise: texture_2d<f32>;
@group(3) @binding(5) var NoiseSampler: sampler;
@group(3) @binding(6) var Flats: texture_2d<f32>;
@group(3) @binding(7) var FlatsSampler: sampler;

// What the ground's functions read as the 2D material's uniforms (`render/ground.rs`), set by
// `fs_terrain` from its chunk.
struct GroundUniforms {
    Origin: vec2<f32>,
    AtlasPx: vec2<f32>,
    _Time: vec4<f32>,
};
var<private> u: GroundUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(9) extra: vec4<f32>,
    // (A still prop: its sway in the wind, `swayed`; nothing else uses it.)
    @location(10) skin: vec4<f32>,
};

// World point `p` of a prop swaying in the wind (`skin`: how far its top sways, the height of its
// foot and of its top above that, world pixels): moved sideways by the sway times its height's
// share squared, so the foot stays and the crown moves most; two slow waves whose phase follows
// where the prop stands, so neighbours sway out of step. The map's wind (`g.water[1].zw` its way,
// `g.water[5].x` its strength) leads: the sway runs along the way it blows (a little across), as
// much as a prop's own sway in a breeze, hardly any in a calm, three times as much and faster in a
// storm, the crown leaning with it the stronger it blows. The time is the frame's clock (a fixed
// step's in tests and kept pictures).
fn swayed(p: vec3<f32>, skin: vec4<f32>, at: vec3<f32>) -> vec3<f32> {
    if (skin.x <= 0.0) {
        return p;
    }
    let h = clamp((p.y - skin.y) / skin.z, 0.0, 1.0);
    let phase = at.x * 0.013 + at.z * 0.021;
    let ws = g.water[5].x;
    let way = g.water[1].zw;
    let t = g.time.x * (1.0 + 0.6 * ws);
    let a = sin(t * 1.3 + phase) * 0.8 + sin(t * 2.3 + phase * 1.7) * 0.2;
    let b = sin(t * 1.1 + phase * 0.6 + 1.0) * 0.35;
    let much = select(1.0 + 2.67 * (ws - 0.25), 0.1 + 3.6 * ws, ws < 0.25);
    let lean = ws * ws * 1.6;
    let side = way * (a * much + lean) + vec2<f32>(-way.y, way.x) * (b * much);
    return p + vec3<f32>(side.x, 0.0, side.y) * (skin.x * h * h);
}

// (Invariant: a see-through mesh's depth pass and its colour pass reach the same depths.)
struct VertexOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) n: vec3<f32>,
    @location(3) world: vec3<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) extra: vec4<f32>,
};

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let p = vec4<f32>(swayed((m * vec4<f32>(v.position, 1.0)).xyz, v.skin, v.m3.xyz), 1.0);
    var o: VertexOut;
    o.clip = g.view_proj * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = (m * vec4<f32>(v.normal.xyz, 0.0)).xyz;
    // (A model lying pressed flat, `lying`: its faces turned to the sky, as the ground's.)
    if (v.extra.z < -0.5) {
        o.n = vec3<f32>(0.0, 1.0, 0.0);
    }
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = v.extra;
    return o;
}

// A skinned mesh's vertex (a figure): the batch's, the instance's and four bones with weights.
struct SkinIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(9) extra: vec4<f32>,
    @location(10) skin: vec4<f32>,
    @location(11) joints: vec4<u32>,
    @location(12) weights: vec4<f32>,
};

// Bone `i` of the frame: three rows of a 3 x 4 matrix.
fn bone(i: u32) -> mat4x4<f32> {
    let a = Bones[i * 3u];
    let b = Bones[i * 3u + 1u];
    let c = Bones[i * 3u + 2u];
    return mat4x4<f32>(vec4<f32>(a.x, b.x, c.x, 0.0), vec4<f32>(a.y, b.y, c.y, 0.0), vec4<f32>(a.z, b.z, c.z, 0.0), vec4<f32>(a.w, b.w, c.w, 1.0));
}

// The vertex's bones blended by their weights (`Model::skin`), from the instance's first bone.
fn skinning(v: SkinIn) -> mat4x4<f32> {
    let base = u32(v.skin.x + 0.5);
    var m = mat4x4<f32>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    if (v.weights.x > 0.0) {
        m = m + bone(base + v.joints.x) * v.weights.x;
    }
    if (v.weights.y > 0.0) {
        m = m + bone(base + v.joints.y) * v.weights.y;
    }
    if (v.weights.z > 0.0) {
        m = m + bone(base + v.joints.z) * v.weights.z;
    }
    if (v.weights.w > 0.0) {
        m = m + bone(base + v.joints.w) * v.weights.w;
    }
    return m;
}

// Normal `n` turned by skin matrix `s` (`model::skin_normal`): by the inverse transpose of its
// 3 x 3 part as the cofactors, the determinant's sign kept (a bone scaled unevenly, a squashed
// ooze, tilts it the right way); not unit length.
fn skin_normal(s: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = s[0].xyz;
    let c1 = s[1].xyz;
    let c2 = s[2].xyz;
    let cof = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    return select(cof, -cof, dot(c0, cross(c1, c2)) < 0.0);
}

// A figure: skinned, then placed by its instance. `extra` goes on as the meshes' (x: the shade
// near the ground), with the skin's cut (z: nothing drawn below that height; 0 none) and flash
// (w: drawn as the tint's colour, the hit flash).
@vertex
fn vs_skin(v: SkinIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let s = skinning(v);
    let p = m * (s * vec4<f32>(v.position, 1.0));
    let sn = skin_normal(s, v.normal.xyz);
    let len = length(sn);
    var o: VertexOut;
    o.clip = g.view_proj * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = (m * vec4<f32>(select(vec3<f32>(0.0), sn / len, len > 0.000001), 0.0)).xyz;
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = vec4<f32>(v.extra.x, v.extra.y, v.skin.y, v.skin.z);
    return o;
}

@vertex
fn vs_shadow_skin(v: SkinIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let p = m * (skinning(v) * vec4<f32>(v.position, 1.0));
    var o: VertexOut;
    o.clip = g.light * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0, 0.0, v.skin.y, 0.0);
    return o;
}

// Whether the face at world point `world` is seen edge-on from the camera (within EDGE_ON of it):
// a thin card (a half-card of a tree's crown) turned along the view shows only as a line of its
// texels squeezed together, so its fragments are dropped. A closed mesh loses nothing by it: no
// face is culled, the faces behind a grazing one fill its few pixels. Its geometric normal from the
// world point's derivatives (called where control flow is uniform); no camera direction (the shadow
// views'): never.
const EDGE_ON: f32 = 0.06;
fn edge_on(world: vec3<f32>) -> bool {
    let n = cross(dpdx(world), dpdy(world));
    let l = length(n);
    return l > 0.0 && dot(g.camera.xyz, g.camera.xyz) > 0.25 && abs(dot(n / l, normalize(g.camera.xyz))) < EDGE_ON;
}

// Below a figure's cut (sitting without a clip of its own: the legs go).
fn cut_off(i: VertexOut) -> bool {
    return i.extra.z > 0.0 && i.world.y < i.extra.z;
}

// A card: the quad's corner (x along, y up) placed by its instance (m0 along, m1 up, m3 the
// bottom-left corner; m2 its anchor and whether its texture is straight), `extra` its picture.
fn card_point(v: VertexIn) -> vec3<f32> {
    return v.m3.xyz + v.m0.xyz * v.position.x + v.m1.xyz * v.position.y;
}

fn card_uv(v: VertexIn) -> vec2<f32> {
    return vec2<f32>(mix(v.extra.x, v.extra.z, v.position.x), mix(v.extra.w, v.extra.y, v.position.y));
}

// A card is tested nearer the camera than it stands by m0.w (world pixels, along the view's own
// direction: on the same pixels), as the depth order drew it (`card_bias`).
@vertex
fn vs_card(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(p + g.camera.xyz * v.m0.w, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = g.camera.xyz;
    o.world = p;
    o.tint = v.tint;
    o.extra = vec4<f32>(v.m2.w, 0.0, 0.0, 1.0);
    return o;
}

// What was drawn flat: its corners already in the scene, pushed toward the camera by m0.w as a
// card; extra.x how it was drawn (0 plain, 1 premultiplied, 2 a silhouette).
@vertex
fn vs_loose(v: VertexIn) -> VertexOut {
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(v.position + g.camera.xyz * v.m0.w, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.n = g.camera.xyz;
    o.world = v.position;
    o.tint = v.tint;
    o.extra = v.extra;
    return o;
}

// A lit pane: the quad placed as a card (no push), its picture in `extra`, its strength in the
// tint's alpha.
@vertex
fn vs_pane(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(p, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = g.camera.xyz;
    o.world = p;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// How lit point `p` is by the sun (1 = lit, 0 = in shadow): nine filtered comparisons.
fn lit_at(p: vec3<f32>) -> f32 {
    if (g.sun.w < 0.5) {
        return 1.0;
    }
    let q = g.light * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || q.z >= 1.0) {
        return 1.0;
    }
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(ShadowMap, ShadowSampler, uv + vec2<f32>(f32(x), f32(y)) * g.shade.w, q.z - g.shade.z);
        }
    }
    return s / 9.0;
}

// The light map's glow at `d` (0 its middle, 1 its edge): `lighting::LightPass`'s picture.
fn glow(d: f32) -> f32 {
    let a = clamp((1.0 - d) * 1.8, 0.0, 1.0);
    return a * a * (3.0 - 2.0 * a);
}

// How much of window patch `j`'s light lies on ground point `q` (0..1): inside its parallelogram,
// its edges soft (as `interior::patch_picture`).
fn patch_cover(j: u32, q: vec2<f32>) -> f32 {
    let a = g.patches[3u * j];
    let b = g.patches[3u * j + 1u];
    let d = q - a.xy;
    let det = a.z * b.y - a.w * b.x;
    if (abs(det) < 0.0001) {
        return 0.0;
    }
    let s = (d.x * b.y - d.y * b.x) / det;
    let t = (a.z * d.y - a.w * d.x) / det;
    let soft = max(b.z, 0.001);
    return smoothstep(0.0, soft, s) * smoothstep(0.0, soft, 1.0 - s) * smoothstep(0.0, soft, t) * smoothstep(0.0, soft, 1.0 - t);
}

// How lit point `p` (its surface turned `n`) is by caster `k` (1 lit, 0 in its shadow): its part
// of the shadow map, nine filtered comparisons; a lamp's camera in perspective.
fn caster_seen(k: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let base = 6u * k;
    let m = mat4x4<f32>(g.casters[base], g.casters[base + 1u], g.casters[base + 2u], g.casters[base + 3u]);
    let at = g.casters[base + 4u];
    let q = m * vec4<f32>(p + n * 2.0, 1.0);
    if (q.w <= 0.0001) {
        return 1.0;
    }
    let c = q.xyz / q.w;
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || c.z >= 1.0 || c.z <= 0.0) {
        return 1.0;
    }
    let a = vec2<f32>(at.x + uv.x * at.y, uv.y * at.y);
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(ShadowMap, ShadowSampler, a + vec2<f32>(f32(x), f32(y)) * at.z, c.z - at.w);
        }
    }
    return s / 9.0;
}

// How lit `p` is by light `index` of kind `kind` (1 a lamp, 2 a patch): its caster's, else 1.
fn shade_of(kind: f32, index: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let count = u32(g.indoor.y);
    for (var k = 0u; k < count; k++) {
        let w = g.casters[6u * k + 5u];
        if (abs(w.x - kind) < 0.5 && u32(w.y + 0.5) == index) {
            return caster_seen(k, p, n);
        }
    }
    return 1.0;
}

// The lamps on a surface turned `n` at world point `p`, seen at the picture's pixel `f`: what it
// is multiplied with so that the light map (the ambient and the lamps' circles, laid over the
// screen later) lights it from the lamps' sides: a little brighter than the circles where it
// faces a lamp, toward the ambient where it faces away; the circles' reach stays. Inside a
// building the windows' patches come before the lamps, as the light map lays them, and the
// lights that cast shadows take their light away where `p` is in their shadow. `ground`: the
// floor, which isn't lit from the sides (only the shadows change it).
fn lamps(p: vec3<f32>, n: vec3<f32>, f: vec2<f32>, ground: bool) -> vec3<f32> {
    let count = u32(g.ambient.w);
    let patches = u32(g.indoor.x);
    if ((count == 0u && patches == 0u) || (ground && g.indoor.y < 0.5)) {
        return vec3<f32>(1.0);
    }
    let q = g.to_ground[0].xy + g.to_ground[0].zw * f.x + g.to_ground[1].xy * f.y;
    var flat = g.ambient.rgb;
    var lit = g.ambient.rgb;
    for (var j = 0u; j < patches; j++) {
        let c = g.patches[3u * j + 2u];
        let here = c.a * patch_cover(j, q);
        if (here > 0.0) {
            flat = mix(flat, c.rgb, here);
            lit = mix(lit, c.rgb, here * shade_of(2.0, j, p, n));
        }
    }
    for (var k = 0u; k < count; k++) {
        let a = g.lamps[3u * k];
        let c = g.lamps[3u * k + 1u];
        let m = g.lamps[3u * k + 2u];
        // (The light pass blends each circle over what is there, at its strength.)
        let s = c.a;
        let col = c.rgb;
        let here = s * glow(length(q - m.xy) / a.z);
        flat = mix(flat, col, here);
        // (Its circle's reach, turned: a quarter more where the surface faces the lamp, a little
        // over half where it faces away, so that a figure with a torch behind it still reads; the
        // lamp itself, the torch or the lantern it hangs in, as its circle lights it.)
        let to = vec3<f32>(a.x, a.w, a.y) - p;
        let l = normalize(to + vec3<f32>(0.0, 0.001, 0.0));
        var facing = mix(mix(0.55, 1.25, dot(n, l) * 0.5 + 0.5), 1.0, 1.0 - smoothstep(10.0, 28.0, length(to)));
        if (ground) {
            facing = 1.0;
        }
        var seen = 1.0;
        if (here > 0.0) {
            seen = shade_of(1.0, k, p, n);
        }
        lit = mix(lit, col, min(here * facing * seen, 1.0));
    }
    return clamp(lit / max(flat, vec3<f32>(0.02)), vec3<f32>(0.0), vec3<f32>(1.6));
}

// A mesh's colour `c` lit: a block's picture painted lit already with its shade per face, a
// model's by the key light over the ambient; both with the sun's shadow and the lamps' sides.
fn solid_light(i: VertexOut, c: vec3<f32>) -> vec3<f32> {
    return solid_lit(i, c) * lamps(i.world, normalize(i.n), i.clip.xy, false);
}

fn solid_lit(i: VertexOut, c: vec3<f32>) -> vec3<f32> {
    let n = normalize(i.n);
    if (i.extra.y > 0.5) {
        // (`iso::draw_block`: the top 0.62, the east face 0.68, the south 0.92.)
        var face = 0.92;
        if (n.y > 0.5) {
            face = 0.62;
        } else if (abs(n.x) > 0.5) {
            face = 0.68;
        }
        let dark = 1.0 - g.shade.y * (1.0 - lit_at(i.world + n * 1.5));
        return c * i.tint.rgb * face * dark;
    }
    let key = max(dot(n, g.key.xyz), 0.0);
    let up = n.y * 0.5 + 0.5;
    let ambient = mix(g.earth.rgb, g.sky.rgb, up);
    var near = 1.0;
    if (i.extra.x > 0.5) {
        near = 1.0 - 0.45 * (1.0 - smoothstep(0.0, 10.0, i.world.y));
    }
    // (Looked up off the surface, further where the sun grazes it: no shadow acne.)
    // (As strong as the sun's shadows are: the moon's faint one takes only part of the key light.)
    let lit = 1.0 - g.key.w * (1.0 - lit_at(i.world + n * (1.5 + 4.0 * (1.0 - max(dot(n, g.sun.xyz), 0.0)))));
    let light = ambient * near + g.key_color.rgb * key * lit * mix(1.0, near, 0.5);
    return c * light * i.tint.rgb;
}

// What glows at the fragment (its emissive texture, the instance's tint on it): glTF's emissive,
// added after the light, so the sun's shade, the night and the lamps' sides don't dim it.
fn emitted(i: VertexOut) -> vec3<f32> {
    return textureSample(Emissive, EmissiveSampler, i.uv).rgb * i.tint.rgb;
}

// A chasm's wall (`render/chasm.rs`; `extra.w`: minus its floor's kind, `tint.a` its depth): its
// rock (the picture laid on the wall from the side it faces, x or z, and a second, larger copy
// mixed in by slow noise, so a long wall doesn't show its repeat), lit, and faded with depth toward
// its floor: into black over a dark floor, toward a glow over lava, a dark green over water.
// `gx` / `gy`: the world point's screen derivatives (taken where the flow is uniform).
fn chasm_wall(i: VertexOut, gx: vec3<f32>, gy: vec3<f32>) -> vec3<f32> {
    let p = i.world;
    let n = abs(normalize(i.n));
    let wz = n.z / max(n.x + n.z, 1e-3);
    let k = 1.0 / 256.0;
    let a = vec2<f32>(p.x, -p.y) * k;
    let b = vec2<f32>(p.z, -p.y) * k;
    let ga = vec2<f32>(gx.x, -gx.y) * k;
    let ha = vec2<f32>(gy.x, -gy.y) * k;
    let gb = vec2<f32>(gx.z, -gx.y) * k;
    let hb = vec2<f32>(gy.z, -gy.y) * k;
    let s1 = mix(textureSampleGrad(Texture, TextureSampler, b, gb, hb), textureSampleGrad(Texture, TextureSampler, a, ga, ha), wz).rgb;
    let r = 0.41;
    let s2 = mix(textureSampleGrad(Texture, TextureSampler, b.yx * r + vec2<f32>(0.37, 0.71), gb.yx * r, hb.yx * r), textureSampleGrad(Texture, TextureSampler, a.yx * r + vec2<f32>(0.13, 0.52), ga.yx * r, ha.yx * r), wz).rgb;
    let m = smoothstep(-0.18, 0.18, noise(p.xz / 230.0 + vec2<f32>(p.y / 310.0, 0.0)).x);
    let rock = mix(s1, s2, m) * (1.0 + noise(p.xz / 120.0 - vec2<f32>(0.0, p.y / 95.0)).y * 0.35);
    let lit = solid_light(i, rock);
    let kind = -i.extra.w;
    let depth = max(abs(i.tint.a), 1.0);
    // (How far down: by the share of the depth, and by the pixels from the rim, so a deep chasm,
    // whose floor is never seen, still fades into its dark.)
    let f = clamp(-p.y / depth, 0.0, 1.0);
    let y = max(-p.y, 0.0);
    let deep = clamp(depth / 320.0, 0.0, 1.0);
    if (kind < 1.5) {
        let d = max(1.0 - exp(-y / mix(260.0, 110.0, deep)), smoothstep(0.3, 1.0, f));
        return mix(lit, vec3<f32>(0.012, 0.012, 0.018), d * 0.97);
    }
    if (kind < 2.5) {
        let warm = vec3<f32>(1.0, 0.42, 0.12) * pow(f, 2.2) * 0.9;
        return mix(lit, lit * 0.3, smoothstep(0.0, 0.8, f)) + warm;
    }
    let d = max(1.0 - exp(-y / mix(320.0, 160.0, deep)), smoothstep(0.1, 1.0, f));
    return mix(lit, vec3<f32>(0.02, 0.06, 0.07), d * 0.85);
}

@fragment
fn fs_solid(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let e = emitted(i);
    let gx = dpdx(i.world);
    let gy = dpdy(i.world);
    let wall = i.extra.w < -0.5;
    // (A chasm's wall is never left out edge on: its rough faces would open holes.)
    let edge = edge_on(i.world) && !wall;
    if (c.a < 0.5 || edge || cut_off(i) || mirror_cut(i.world)) {
        discard;
    }
    if (wall && g.time.w < 0.5) {
        if (chasm_past_edge(i.world)) {
            discard;
        }
        return vec4<f32>(chasm_wall(i, gx, gy), 1.0);
    }
    // (The pictures a sketch is made from, `Still`: its colours, normals or depth.)
    if (g.time.w > 0.5) {
        if (g.time.w < 1.5) {
            return vec4<f32>(c.rgb, 1.0);
        }
        if (g.time.w < 2.5) {
            return vec4<f32>(normalize(i.n) * 0.5 + vec3<f32>(0.5), 1.0);
        }
        let z = clamp(i.clip.z, 0.0, 1.0);
        return vec4<f32>(z, fract(z * 255.0), 0.0, 1.0);
    }
    return vec4<f32>(submerge(i.world, normalize(i.n), solid_light(i, c.rgb) + e), 1.0);
}

// A see-through mesh's depth (no colour is written).
@fragment
fn fs_cut(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let edge = edge_on(i.world);
    if (c.a < 0.5 || edge || cut_off(i)) {
        discard;
    }
    return vec4<f32>(0.0);
}

// A see-through mesh: its nearest surface (its depth is there already) at the tint's alpha; a
// figure's hit flash (extra.w) in the tint's colour over its own surface.
@fragment
fn fs_faded(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    let e = emitted(i);
    let edge = edge_on(i.world);
    if (c.a < 0.5 || edge || cut_off(i) || mirror_cut(i.world)) {
        discard;
    }
    let a = clamp(i.tint.a, 0.0, 1.0);
    if (i.extra.w > 0.5) {
        return vec4<f32>(i.tint.rgb * a, a);
    }
    return vec4<f32>(submerge(i.world, normalize(i.n), solid_light(i, c.rgb) + e) * a, a);
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    let a = g.shade.x * (1.0 - lit_at(i.world));
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@fragment
fn fs_card(i: VertexOut) -> @location(0) vec4<f32> {
    var c = textureSample(Texture, TextureSampler, i.uv);
    if (i.extra.x > 0.5) {
        c = vec4<f32>(c.rgb * c.a, c.a);
    }
    c = c * i.tint;
    if (c.a < 0.02 || mirror_cut(i.world)) {
        discard;
    }
    // (Looked up a little toward the sun: the card doesn't shade itself.)
    let lit = lit_at(i.world + g.sun.xyz * 14.0);
    let dark = 1.0 - g.shade.y * (1.0 - lit);
    return vec4<f32>(c.rgb * dark, c.a);
}

// What was drawn flat, as it was drawn (premultiplied out).
@fragment
fn fs_loose(i: VertexOut) -> @location(0) vec4<f32> {
    let t = textureSample(Texture, TextureSampler, i.uv);
    var c: vec4<f32>;
    if (i.extra.x > 1.5) {
        let a = t.a * i.color.a;
        c = vec4<f32>(i.color.rgb * a, a);
    } else if (i.extra.x > 0.5) {
        c = t * i.color;
    } else {
        let s = t * i.color;
        c = vec4<f32>(s.rgb * s.a, s.a);
    }
    if (c.a < 0.004) {
        discard;
    }
    return c;
}

// The ground: a chunk's materials (`extra`: its corner, the atlas's size; its texture the
// chunk's cells) with what lies on them (the flats' layer, premultiplied, at the same pixel) over
// them, shaded where the sun's shadow falls. Not blended: what it gives is the picture there.
@fragment
fn fs_terrain(i: VertexOut) -> @location(0) vec4<f32> {
    u.Origin = i.extra.xy;
    u.AtlasPx = i.extra.zw;
    u._Time = vec4<f32>(g.time.x, 0.0, 0.0, 0.0);
    let dark = 1.0 - g.shade.x * (1.0 - lit_at(i.world));
    frag = i.clip.xy;
    ground_dark = dark;
    // (World pixels a screen pixel, taken before anything branches: a chasm's floor.)
    let fw = sqrt(length(dpdx(i.world.xz)) * length(dpdy(i.world.xz)));
    let local = i.world.xz - i.extra.xy;
    let ground = ground_at(local);
    let flats = textureSampleLevel(Flats, FlatsSampler, i.clip.xy * g.time.yz, 0.0);
    let c = flats + vec4<f32>(ground.rgb * ground.a, ground.a) * (1.0 - flats.a);
    if (i.tint.w < -0.5) {
        return chasm_floor(i, fw, dark);
    }
    // (On a map with chasms: the ground has holes where they are, `render/chasm.rs`.)
    if (i.tint.w > 1.5 && chasm_mask(local) > 0.5) {
        discard;
    }
    // (Inside, the shadows of the nearest lamps and windows on the floor.)
    return vec4<f32>(c.rgb * dark * lamps(i.world, vec3<f32>(0.0, 1.0, 0.0), i.clip.xy, true), c.a);
}

// Whether point `p` below the ground is seen only past the map's edge (the view's ray to it comes
// through the ground's level outside the map: under the map, where nothing hides it), and is not
// the skirt that closes a chasm at the south or east edge (`render/chasm.rs`): nothing below the
// ground shows there. Only on a map with chasms (`g.earth.w`, `g.key_color.w`: its size).
fn chasm_past_edge(p: vec3<f32>) -> bool {
    let size = vec2<f32>(g.earth.w, g.key_color.w);
    if (size.x <= 0.0 || p.y > -0.25) {
        return false;
    }
    let b = normalize(g.camera.xyz);
    let at = p.xz + b.xz * (-p.y / max(b.y, 1e-3));
    if (all(at >= vec2<f32>(-0.5)) && all(at <= size + vec2<f32>(0.5))) {
        return false;
    }
    return abs(p.x - size.x) > 0.75 && abs(p.z - size.y) > 0.75;
}

// Chasms (`render/chasm.rs`): whether the cell at chunk cell `c` is a chasm's (info row 13).
fn chasm_flag(c: vec2<f32>) -> f32 {
    return select(0.0, 1.0, info(cellAt(c), 13.0).r > 0.5);
}

// The share of chasm cells round chunk point `local` (bilinear between the cells' middles: the
// walls follow its half line).
fn chasm_mask(local: vec2<f32>) -> f32 {
    let q = local / CELL - 0.5;
    let f = floor(q);
    let t = q - f;
    let a = mix(chasm_flag(f), chasm_flag(f + vec2<f32>(1.0, 0.0)), t.x);
    let b = mix(chasm_flag(f + vec2<f32>(0.0, 1.0)), chasm_flag(f + vec2<f32>(1.0, 1.0)), t.x);
    return mix(a, b, t.y);
}

// Whether a chasm's floor of material `v` is drawn at chunk point `local`: within two cells of one
// of its cells, so it reaches under its walls where their rock stands back from the rim (at most a
// cell: `RECESS` in `render/chasm.rs`; the chunk's cells reach two cells past it).
fn chasm_floor_here(local: vec2<f32>, v: f32) -> bool {
    let c = floor(local / CELL);
    if (cellAt(c) == v) {
        return true;
    }
    for (var dy = -2.0; dy < 2.5; dy += 1.0) {
        for (var dx = -2.0; dx < 2.5; dx += 1.0) {
            if (cellAt(c + vec2<f32>(dx, dy)) == v) {
                return true;
            }
        }
    }
    return false;
}

// A chasm's floor (`tint`: its cell value, its depth, its floor's kind; drawn with its chunk's
// cells): only under its own cells and their walls (`chasm_floor_here`); darkness, its own picture
// glowing (lava: the glow is added after the light map, `fs_glow`), or the water's look without
// what the ground's surface mirrors.
fn chasm_floor(i: VertexOut, fw: f32, dark: f32) -> vec4<f32> {
    let v = i.tint.x;
    if (!chasm_floor_here(i.world.xz - i.extra.xy, v) || chasm_past_edge(i.world)) {
        discard;
    }
    let kind = i.tint.z;
    let lamp = lamps(i.world, vec3<f32>(0.0, 1.0, 0.0), i.clip.xy, true);
    if (kind > 2.5) {
        sunk = true;
        let w = surface(v, i.world.xz, fw, 0.0);
        return vec4<f32>(w.rgb * dark * lamp, 1.0);
    }
    let own = texel(v, i.world.xz, fw).rgb;
    if (kind > 1.5) {
        return vec4<f32>(own * mix(dark, 1.0, 0.7), 1.0);
    }
    let deep = clamp(i.tint.y / 320.0, 0.0, 1.0);
    return vec4<f32>(mix(own * 0.35, vec3<f32>(0.02, 0.02, 0.025), deep) * dark * lamp, 1.0);
}

// A lit pane's mark: its strength where its picture is.
@fragment
fn fs_pane(i: VertexOut) -> @location(0) vec4<f32> {
    let a = textureSample(Texture, TextureSampler, i.uv).a * i.tint.a;
    if (a < 0.004) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@vertex
fn vs_shadow(v: VertexIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var o: VertexOut;
    o.clip = g.light * vec4<f32>(swayed((m * vec4<f32>(v.position, 1.0)).xyz, v.skin, v.m3.xyz), 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = vec3<f32>(0.0);
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// A card casts its picture turned square to the sun about its anchor's vertical.
@vertex
fn vs_shadow_card(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    let a = v.m2.xyz;
    let d = p - a;
    let along = dot(d, normalize(v.m0.xyz));
    // (From a lamp, `sun` holds where it shines from (w 2): square to the way to it.)
    var flat = vec3<f32>(-g.sun.z, 0.0, g.sun.x);
    if (g.sun.w > 1.5) {
        flat = vec3<f32>(-(a.z - g.sun.z), 0.0, a.x - g.sun.x);
    }
    var side = normalize(v.m0.xyz);
    if (length(flat) > 0.001) {
        side = normalize(flat);
    }
    let q = a + side * along + vec3<f32>(0.0, d.y, 0.0);
    var o: VertexOut;
    o.clip = g.light * vec4<f32>(q, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = vec3<f32>(0.0, 1.0, 0.0);
    o.world = q;
    o.tint = v.tint;
    o.extra = vec4<f32>(0.0);
    return o;
}

// A thing outlined, into the outline's mask: where its picture is, the channels its tint marks
// (the whole of it: a figure below its cut too, what is faded drawn as solid).
@fragment
fn fs_outline(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5) {
        discard;
    }
    return vec4<f32>(i.tint.rgb, 1.0);
}

// An upright picture outlined: its opaque shape.
@fragment
fn fs_outline_card(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv);
    if (c.a < 0.35) {
        discard;
    }
    return vec4<f32>(i.tint.rgb, 1.0);
}

// The ordered dither's threshold (4 x 4 Bayer, 0..1) at shadow-map texel `p`.
fn bayer(p: vec2<f32>) -> f32 {
    let x = u32(p.x);
    let y = u32(p.y);
    let lo = ((x ^ y) & 1u) * 2u + (y & 1u);
    let hi = (((x >> 1u) ^ (y >> 1u)) & 1u) * 2u + ((y >> 1u) & 1u);
    return (f32(lo * 4u + hi) + 0.5) / 16.0;
}

// What casts: where its picture is; something see-through (faded over the hero) in that share
// of the map's texels, so the filtered lookups find its shadow as strong as it is drawn.
@fragment
fn fs_shadow(i: VertexOut) {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5 || cut_off(i) || (i.tint.a < 0.999 && i.tint.a <= bayer(i.clip.xy))) {
        discard;
    }
}
"#,
    super::ground::ground_wgsl!(),
    super::water::water_wgsl!()
);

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
const EDGE_SHADER: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = u.Projection * u.Model * vec4<f32>(v.position, 1.0);
    out.color = v.color0;
    out.uv = v.texcoord;
    return out;
}

fn mask_at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(Texture, TextureSampler, uv, 0.0).rgb;
}

fn over(under: vec4<f32>, c: vec4<f32>, a: f32) -> vec4<f32> {
    let k = clamp(c.a * a, 0.0, 1.0);
    return vec4<f32>(c.rgb * k, k) + under * (1.0 - k);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let here = mask_at(in.uv);
    let w = u.Texel.z;
    var near = vec3<f32>(0.0);
    var far = vec3<f32>(0.0);
    for (var k = 0; k < 16; k = k + 1) {
        let a = f32(k) * 0.392699;
        let d = vec2<f32>(cos(a), sin(a)) * u.Texel.xy;
        near = max(near, mask_at(in.uv + d * w));
        near = max(near, mask_at(in.uv + d * (w * 0.5)));
        far = max(far, mask_at(in.uv + d * (w + 1.5 * u.Texel.w)));
    }
    let line = clamp(near - here, vec3<f32>(0.0), vec3<f32>(1.0));
    let inside = max(max(max(near.r, near.g), near.b), max(max(here.r, here.g), here.b));
    let rim = clamp(max(max(far.r, far.g), far.b) - inside, 0.0, 1.0);
    var c = vec4<f32>(0.0, 0.0, 0.0, rim * 0.55);
    c = over(c, u.ColorC, line.b);
    c = over(c, u.ColorB, line.g);
    c = over(c, u.ColorA, line.r);
    return c;
}
"#;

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
            load_material(ShaderSource::Wgsl { source: EDGE_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms, textures: vec![] }).map_err(|e| eprintln!("[3d] the outline's shader: {e}")).ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A model laid on the ground lies on its thinnest side, pressed to the height asked, its
    /// bottom at the lift, its middle where the box's was: an upright board on its back, a low heap
    /// as it stands.
    #[test]
    fn a_model_lies_on_its_thinnest_side_pressed_flat() {
        let measure = |b: Bounds| {
            let m = lying_matrix(&b, 0.1, 0.6);
            let c = b.corners(m);
            let (lo, hi) = c.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            (lo, hi)
        };
        // A door: 30 wide, 40 high, 3 deep, standing on the ground in the middle of its footprint.
        let (lo, hi) = measure(Bounds { lo: vec3(-15.0, 0.0, -1.5), hi: vec3(15.0, 40.0, 1.5), scale: 1.0, yaw: 0.0 });
        assert!((lo.y - 0.1).abs() < 1e-4 && (hi.y - 0.7).abs() < 1e-4, "{lo} {hi}");
        assert!((hi.x - lo.x - 30.0).abs() < 1e-3 && (hi.z - lo.z - 40.0).abs() < 1e-3, "on its back: as wide, as long as it was high ({lo} {hi})");
        assert!(((lo.x + hi.x) / 2.0).abs() < 1e-4 && ((lo.z + hi.z) / 2.0).abs() < 1e-4);
        // A low heap of bones keeps its footprint; one lower than asked isn't raised.
        let (lo, hi) = measure(Bounds { lo: vec3(-10.0, 0.0, -4.0), hi: vec3(10.0, 0.3, 4.0), scale: 1.0, yaw: 0.0 });
        assert!((hi.x - lo.x - 20.0).abs() < 1e-3 && (hi.z - lo.z - 8.0).abs() < 1e-3 && (hi.y - lo.y - 0.3).abs() < 1e-4, "{lo} {hi}");
        // Thinnest across: on its side.
        let (lo, hi) = measure(Bounds { lo: vec3(-1.0, 0.0, -10.0), hi: vec3(1.0, 30.0, 10.0), scale: 1.0, yaw: 0.0 });
        assert!((hi.x - lo.x - 30.0).abs() < 1e-3 && (hi.z - lo.z - 20.0).abs() < 1e-3 && (hi.y - 0.7).abs() < 1e-4, "{lo} {hi}");
    }

    /// The see-through cover asks a picture what it covers: a figure behind it where it is drawn,
    /// not one in front of it, nor one beside it where the picture is clear.
    #[test]
    fn a_picture_covers_who_stands_behind_its_drawn_pixels() {
        // A 32 x 32 picture standing at (100, 100): its left half drawn, its right half clear.
        let mut image = Image::gen_image_color(32, 32, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..32 {
            for x in 0..16 {
                image.set_pixel(x, y, WHITE);
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(0.0, 0.0, 32.0, 32.0), Rect::new(84.0, 68.0, 32.0, 32.0));
        let cover = |feet: Vec2, flip: bool| card_cover(&image, src, dest, anchor, flip, &Body::standing(feet, 19.2, 48.0));
        // (The camera looks from the south-east: north-west is behind, along the view's right is beside.)
        let (right, _, _) = camera_axes();
        let beside = vec2(right.x, right.z) * 16.0;
        let behind = cover(anchor - vec2(10.0, 10.0), false);
        assert!(behind > 0.15 && behind < 1.0, "{behind}");
        assert_eq!(cover(anchor + vec2(10.0, 10.0), false), 0.0, "in front");
        assert_eq!(cover(anchor + beside, false), 0.0, "beside, where it is clear");
        assert!(cover(anchor - beside, false) > 0.15, "beside, where it is drawn: on the same row it stands in front");
        assert!(cover(anchor + beside, true) > 0.15, "mirrored");
    }

    /// A body lying on the ground is asked with its pose's own box: a street lamp's thin pole
    /// standing in its middle doesn't cover it as it would cover someone standing there (the
    /// lamp's head over their face).
    #[test]
    fn a_lying_body_is_covered_by_what_is_over_it_not_by_a_pole() {
        // A lamp 32 x 64 standing at (100, 100): its head (16 wide, 16 high) on a pole 4 wide.
        let mut image = Image::gen_image_color(32, 64, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..64 {
            for x in 0..32 {
                if (y < 16 && (8..24).contains(&x)) || (14..18).contains(&x) {
                    image.set_pixel(x, y, WHITE);
                }
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(0.0, 0.0, 32.0, 64.0), Rect::new(84.0, 36.0, 32.0, 64.0));
        let feet = anchor - vec2(4.0, 4.0);
        let standing = card_cover(&image, src, dest, anchor, false, &Body::standing(feet, 19.2, 64.0));
        let lying = Body { pose: Some((vec3(feet.x - 20.0, 0.0, feet.y - 20.0), vec3(feet.x + 20.0, 5.0, feet.y + 20.0))), ..Body::standing(feet, 19.2, 64.0) };
        let lying = card_cover(&image, src, dest, anchor, false, &lying);
        assert!(standing > 0.15, "standing behind the lamp: {standing}");
        assert!(lying > 0.0 && lying < 0.15, "lying round its pole: {lying}");
        // A wall's picture over all of it covers the lying body as well.
        let wall = Image::gen_image_color(32, 64, WHITE);
        let under = Body { pose: Some((vec3(feet.x - 10.0, 0.0, feet.y - 10.0), vec3(feet.x + 2.0, 5.0, feet.y + 2.0))), ..Body::standing(feet, 19.2, 64.0) };
        assert!(card_cover(&wall, src, Rect::new(68.0, 36.0, 64.0, 64.0), anchor, false, &under) > 0.5);
    }

    /// The game keeps a sheet's mask of drawn pixels instead of its picture: the cover it gives is
    /// the picture's, everywhere, mirrored or not, the alpha's half included.
    #[test]
    fn a_mask_covers_as_its_picture_does() {
        // 37 x 53 (no multiple of 64 pixels a row): a pattern of alphas round the half.
        let mut image = Image::gen_image_color(37, 53, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..53u32 {
            for x in 0..37u32 {
                let a = [0u8, 127, 128, 255][((x * 7 + y * 3) % 4) as usize];
                image.bytes[(y as usize * 37 + x as usize) * 4..][..4].copy_from_slice(&[200, 100, 50, a]);
            }
        }
        let mask = AlphaMask::of(&image);
        assert_eq!(mask.bytes(), (37 * 53usize).div_ceil(64) * 8);
        for y in 0..53 {
            for x in 0..37 {
                assert_eq!(mask.opaque(x, y), image.opaque(x, y), "({x}, {y})");
            }
        }
        let (anchor, src, dest) = (vec2(100.0, 100.0), Rect::new(3.0, 5.0, 30.0, 44.0), Rect::new(85.0, 56.0, 30.0, 44.0));
        for dx in -20..20 {
            for dy in -20..20 {
                let body = Body::standing(anchor + vec2(dx as f32, dy as f32), 19.2, 48.0);
                for flip in [false, true] {
                    assert_eq!(card_cover(&mask, src, dest, anchor, flip, &body), card_cover(&image, src, dest, anchor, flip, &body));
                }
            }
        }
        // A picture whose bytes don't fit has nothing to ask, as before.
        let broken = Image { width: 4, height: 4, bytes: vec![255; 8] };
        assert_eq!((AlphaMask::of(&broken).size(), broken.size()), ((0, 0), (0, 0)));
    }

    /// Draws a wall (a block) with an upright card standing behind it and one beside it, through
    /// the scene's whole pass: the picture isn't empty, the card beside shows, the one behind is
    /// hidden by the wall (the depth buffer), and each lands where its picture would. Skipped
    /// without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_wall_hides_a_card_behind_it() {
        let (w, h) = (320u32, 240u32);
        let done = std::thread::spawn(move || {
            if let Err(e) = gfx::init_headless(w, h) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            gfx::begin_frame();
            let v = iso::View { target: vec2(176.0, 176.0), scale: 1.0, screen: vec2(w as f32, h as f32) };
            let green = Texture2D::from_rgba8(4, 4, &[[40u8, 220, 60, 255]; 16].concat());
            begin(v, &[]);
            // The wall: two tiles long west to east, 48 high, south of the first card.
            let wall = Rect::new(112.0, 176.0, 64.0, 12.0);
            set_anchor(vec2(144.0, 188.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), wall, 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
            // Two figures 40 high: behind the wall, and two tiles east of it in the open.
            let stand = |feet: Vec2| {
                set_camera(&v.upright(feet));
                set_anchor(feet);
                card(&green, Rect::new(0.0, 0.0, 4.0, 4.0), Rect::new(feet.x - 8.0, feet.y - 40.0, 16.0, 40.0), false, WHITE, false);
            };
            let (behind, open) = (vec2(144.0, 164.0), vec2(240.0, 150.0));
            stand(behind);
            stand(open);
            let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            assert_eq!((stats.blocks, stats.cards), (1, 2));
            let img = last_picture().expect("a picture").get_texture_data();
            let (pw, ph) = (img.width as f32 / w as f32, img.height as f32 / h as f32);
            let px = |s: Vec2| {
                let (x, y) = ((s.x * pw) as usize, (s.y * ph) as usize);
                let k = (y * img.width as usize + x) * 4;
                [img.bytes[k], img.bytes[k + 1], img.bytes[k + 2], img.bytes[k + 3]].map(i32::from)
            };
            let drawn = img.bytes.chunks(4).filter(|p| p[3] > 0).count();
            assert!(drawn > 500, "the picture is (nearly) empty: {drawn} pixels");
            // A figure's middle: 20 above its feet, upright pixels.
            let middle = |feet: Vec2| v.to_screen(feet) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale());
            let (a, b) = (px(middle(open)), px(middle(behind)));
            assert!(a[3] > 200 && a[1] > a[0] + 60, "the figure in the open isn't seen where its picture would be: {a:?}");
            assert!(b[3] > 200 && b[0] > b[1] + 30, "the figure behind the wall shows through it: {b:?}");
            // Beside the figure in the open: nothing.
            let side = px(v.to_screen(open) + vec2(40.0, -20.0));
            assert!(side[3] < 10, "the card reaches beyond its picture: {side:?}");
            gfx::end_frame();
        });
        done.join().unwrap();
    }

    /// Runs `f` on a thread with a graphics device of its own and a 320 x 240 screen, its view
    /// round (176, 176); skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    fn on_gpu(f: impl FnOnce(iso::View) + Send + 'static) {
        let (w, h) = (320u32, 240u32);
        std::thread::spawn(move || {
            if let Err(e) = gfx::init_headless(w, h) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            gfx::begin_frame();
            f(iso::View { target: vec2(176.0, 176.0), scale: 1.0, screen: vec2(w as f32, h as f32) });
            gfx::end_frame();
        })
        .join()
        .unwrap();
    }

    /// A picture's pixel at screen point `s` (RGBA).
    fn pixel(t: &Texture2D, v: &iso::View, s: Vec2) -> [i32; 4] {
        let img = t.get_texture_data();
        let (x, y) = ((s.x * img.width as f32 / v.screen.x) as usize, (s.y * img.height as f32 / v.screen.y) as usize);
        let k = (y * img.width as usize + x) * 4;
        [img.bytes[k], img.bytes[k + 1], img.bytes[k + 2], img.bytes[k + 3]].map(i32::from)
    }

    /// A card `h` high of one colour standing at `feet`, as a figure's pose is drawn.
    fn figure(v: &iso::View, feet: Vec2, h: f32, colour: &Texture2D) {
        set_camera(&v.upright(feet));
        set_anchor(feet);
        card(colour, Rect::new(0.0, 0.0, 4.0, 4.0), Rect::new(feet.x - 8.0, feet.y - h, 16.0, h), false, WHITE, false);
    }

    fn colour(rgba: [u8; 4]) -> Texture2D {
        Texture2D::from_rgba8(4, 4, &[rgba; 16].concat())
    }

    /// The depth order's word keeps: a figure standing inside a box drawn before it (a peddler on
    /// his sack) shows in front of the whole box, and of two cards at the same feet the later shows
    /// (as the depth order drew them over each other).
    #[test]
    fn a_figure_inside_what_was_drawn_before_stays_in_front() {
        on_gpu(|v| {
            let (green, blue) = (colour([40, 220, 60, 255]), colour([30, 40, 230, 255]));
            begin(v, &[]);
            // A sack: a box 24 wide, 20 deep, 18 high round the feet; the figure stands in it.
            let feet = vec2(176.0, 176.0);
            set_anchor(feet);
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(feet.x - 12.0, feet.y - 16.0, 24.0, 20.0), 18.0, Color::new(0.9, 0.15, 0.1, 1.0));
            figure(&v, feet, 40.0, &green);
            // Two cards at the same feet elsewhere: the blue one drawn last.
            let other = vec2(240.0, 140.0);
            figure(&v, other, 30.0, &green);
            figure(&v, other, 30.0, &blue);
            finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            let pic = last_picture().expect("a picture");
            let up = |f: Vec2, h: f32| v.to_screen(f) - vec2(0.0, h * iso::HEIGHT * v.upright_scale());
            // Low on the figure, where the sack's front face is: the figure.
            let low = pixel(&pic, &v, up(feet, 6.0));
            assert!(low[3] > 200 && low[1] > low[0] + 60, "the sack covers the figure standing in it: {low:?}");
            let top = pixel(&pic, &v, up(other, 15.0));
            assert!(top[3] > 200 && top[2] > top[1] + 60, "the card drawn first shows over the later one: {top:?}");
        });
    }

    /// What is faded over the hero (a see-through wall) is blended over what stands behind it,
    /// once, instead of hiding it.
    #[test]
    fn a_faded_wall_shows_what_stands_behind_it() {
        on_gpu(|v| {
            let green = colour([40, 220, 60, 255]);
            begin(v, &[]);
            let behind = vec2(144.0, 164.0);
            figure(&v, behind, 40.0, &green);
            set_anchor(vec2(144.0, 188.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 0.4));
            let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            assert_eq!(stats.faded, 1);
            let pic = last_picture().expect("a picture");
            let p = pixel(&pic, &v, v.to_screen(behind) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale()));
            // (The wall's 0.4 of its red over the figure's green, which is in the wall's shadow: a faded wall still casts.)
            assert!(p[3] > 200 && p[1] > 60 && p[0] > 40, "the figure behind the faded wall isn't blended with it: {p:?}");
        });
    }

    /// What is drawn flat while the scene collects (an arrow, a spell flying) lands where it was
    /// drawn, in the scene: hidden by a wall in front of what it belongs to, seen in the open.
    #[test]
    fn flat_drawing_lands_in_the_scene() {
        on_gpu(|v| {
            // A material as the hit flash's: kept as a silhouette (its colour where drawn).
            let flash = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams::default()).expect("a material");
            begin(v, &[(&flash, gfx::scene::Look::Silhouette)]);
            set_anchor(vec2(144.0, 188.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
            let (behind, open, flashed) = (vec2(144.0, 164.0), vec2(240.0, 150.0), vec2(120.0, 120.0));
            for feet in [behind, open] {
                set_camera(&v.upright(feet));
                set_anchor(feet);
                draw_rectangle(feet.x - 6.0, feet.y - 30.0, 12.0, 12.0, Color::new(0.1, 0.3, 1.0, 1.0));
            }
            set_camera(&v.upright(flashed));
            set_anchor(flashed);
            gl_use_material(&flash);
            draw_rectangle(flashed.x - 6.0, flashed.y - 30.0, 12.0, 12.0, Color::new(1.0, 1.0, 0.2, 1.0));
            gl_use_default_material();
            let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            assert!(stats.loose >= 3, "{stats:?}");
            let pic = last_picture().expect("a picture");
            let at = |f: Vec2| v.to_screen(f) - vec2(0.0, 24.0 * iso::HEIGHT * v.upright_scale());
            let (a, b, c) = (pixel(&pic, &v, at(open)), pixel(&pic, &v, at(behind)), pixel(&pic, &v, at(flashed)));
            assert!(a[3] > 200 && a[2] > a[0] + 100, "the square in the open isn't where it was drawn: {a:?}");
            assert!(b[3] > 200 && b[0] > b[2] + 30, "the square behind the wall shows through it: {b:?}");
            assert!(c[3] > 200 && c[0] > 200 && c[1] > 200 && c[2] < 100, "the flash's silhouette isn't drawn in its colour: {c:?}");
        });
    }

    /// The pixels a picture covers (alpha over a half, not a shadow's black), its width and its colours.
    struct Cover {
        on: Vec<bool>,
        w: usize,
        rgba: Vec<u8>,
    }

    impl Cover {
        fn of(t: &Texture2D) -> Cover {
            let img = t.get_texture_data();
            Cover { on: img.bytes.chunks(4).map(|p| p[3] > 128 && p[..3].iter().map(|&c| c as u32).sum::<u32>() > 30).collect(), w: img.width as usize, rgba: img.bytes }
        }
        fn pixels(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
            (0..self.on.len()).filter(|&i| self.on[i]).map(|i| (i % self.w, i / self.w))
        }
        /// The first and last row and column covered.
        fn rows(&self) -> (usize, usize) {
            self.pixels().fold((usize::MAX, 0), |(lo, hi), (_, y)| (lo.min(y), hi.max(y)))
        }
        fn cols(&self) -> (usize, usize) {
            self.pixels().fold((usize::MAX, 0), |(lo, hi), (x, _)| (lo.min(x), hi.max(x)))
        }
        fn at(&self, x: usize, y: usize) -> [i32; 4] {
            let k = (y * self.w + x) * 4;
            [self.rgba[k], self.rgba[k + 1], self.rgba[k + 2], self.rgba[k + 3]].map(i32::from)
        }
    }

    /// A pose that sinks under its origin (the flyers' Die ends below it) is lifted until its
    /// lowest point is no deeper than a walking foot's dip; one on or above the ground (standing,
    /// hovering) or dipping a foot (the hero's walk: 0.03 units of 23.5 pixels) is not.
    #[test]
    fn nothing_of_a_figure_is_under_the_ground() {
        assert!((out_of_ground(-14.7, 0.71) - (14.7 * 0.71 - DIP)).abs() < 1e-4);
        assert_eq!(out_of_ground(-0.03, 23.5), 0.0);
        assert_eq!(out_of_ground(0.0, 23.5), 0.0);
        assert_eq!(out_of_ground(3.0, 0.5), 0.0);
    }

    /// A figure squashed flat by its bones (each scaled unevenly, as the blob template's Die
    /// squashes an ooze into a puddle) has its normals turned up, toward the flat side, by the
    /// figures' shader, not down toward the ground (then it went dark); the CPU's skinning agrees.
    #[test]
    fn a_squashed_figure_faces_up() {
        let m = Mat4::from_scale(vec3(1.0, 0.2, 1.0));
        let n = crate::model::skin_normal(&m, vec3(0.6, 0.8, 0.0));
        assert!(n.y > 0.95, "{n:?}");
        assert!((crate::model::skin_normal(&(Mat4::from_rotation_y(0.7) * Mat4::from_scale(Vec3::splat(3.0))), Vec3::X) - Mat4::from_rotation_y(0.7).transform_vector3(Vec3::X)).length() < 1e-5);
        assert!(crate::model::skin_normal(&Mat4::from_scale(vec3(-1.0, 1.0, 1.0)), Vec3::X).x < -0.99, "a mirror turns it with the mesh");
        on_gpu(move |_| {
            use crate::defs::{Appearance, Database};
            use crate::entity::Facing;
            let db = Database::default();
            let models = model::Models::load(&db, &|_| Err(std::io::Error::other("none")));
            let look = Appearance { model: model::MANNEQUIN.into(), ..Default::default() };
            let gear = Default::default();
            let req = model::PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
            let live = models.pose_as(&db, &req, true).and_then(|c| c.live.clone()).expect("the live pose");
            // Seen from the front and above, round the box of what it draws.
            let (c, r) = ((live.lo + live.hi) / 2.0, (live.hi - live.lo).length() * 0.6);
            let view = glam::camera::rh::proj::opengl::orthographic(-r, r, -r, r, -10.0 * r, 10.0 * r) * glam::camera::rh::view::look_at_mat4(c + vec3(0.0, 1.0, 1.0).normalize() * 3.0 * r, c, Vec3::Y);
            // The mean of the normals' height over what is drawn.
            let up = |parts: &[model::LivePart]| {
                let [_, normal, _] = live_stills(&models, parts, live.scale, view, 96, 96).expect("the stills");
                let drawn: Vec<f32> = normal.get_image_data().iter().filter(|p| p[3] > 128).map(|p| p[1] as f32 / 255.0 * 2.0 - 1.0).collect();
                assert!(drawn.len() > 50, "the figure is drawn: {} pixels", drawn.len());
                drawn.iter().sum::<f32>() / drawn.len() as f32
            };
            let upright = up(&live.parts);
            let squashed: Vec<model::LivePart> = live.parts.iter().map(|p| model::LivePart { mesh: p.mesh.clone(), texture: p.texture.clone(), bones: p.bones.iter().map(|b| m * *b).collect(), sway: None }).collect();
            let flat = up(&squashed);
            assert!(flat > 0.5 && flat > upright + 0.2, "the squashed figure's normals: {flat:.2} up on average (standing: {upright:.2})");
        });
    }

    /// A skinned figure lands where its rendered pose's picture stood (the same pixels, nearly),
    /// its hit flash is drawn in the flash's colour over it, sitting cuts it off below the part
    /// drawn and lying lays it down along the ground; its bones went to the card.
    #[test]
    fn a_skinned_figure_stands_where_its_picture_stood() {
        on_gpu(|v| {
            use crate::defs::{Appearance, Database};
            use crate::entity::Facing;
            let db = Database::default();
            let assets = super::super::Assets { models: model::Models::load(&db, &|_| Err(std::io::Error::other("none"))), ..super::super::Assets::empty(32.0) };
            let models = &assets.models;
            let look = Appearance { model: model::MANNEQUIN.into(), ..Default::default() };
            let gear = Default::default();
            let req = model::PoseReq { look: &look, gear: &gear, anim: "walk", time: 0.3, once: false, facing: Facing::Right, turn: 0, bust: false };
            let picture = models.pose_as(&db, &req, false).expect("the pose's picture");
            let live = models.pose_as(&db, &req, true).expect("the live pose");
            assert!(picture.live.is_none() && live.live.as_ref().is_some_and(|l| !l.parts.is_empty() && !l.parts[0].bones.is_empty()));
            let feet = vec2(176.0, 176.0);
            // One frame of the scene with what `draw` draws at the figure's feet.
            let frame = |draw: &dyn Fn()| {
                begin(v, &[]);
                set_camera(&v.upright(feet));
                set_anchor(feet);
                draw();
                let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
                (stats, last_picture().expect("a picture"))
            };
            let (_, card) = frame(&|| models.draw(&picture, feet, 1.0, WHITE));
            let (stats, skinned) = frame(&|| models.draw(&live, feet, 1.0, WHITE));
            assert_eq!((stats.figures, stats.cards), (1, 0), "{stats:?}");
            assert!(stats.bones > 0, "{stats:?}");
            let (a, b) = (Cover::of(&card), Cover::of(&skinned));
            let both = a.on.iter().zip(&b.on).filter(|(x, y)| **x && **y).count();
            let either = a.on.iter().zip(&b.on).filter(|(x, y)| **x || **y).count();
            assert!(either > 200, "the figure is (nearly) not drawn: {either} pixels");
            assert!(both as f32 / either as f32 > 0.7, "the skinned figure doesn't cover its picture's pixels: {both} of {either} (picture rows {:?} cols {:?}, skinned rows {:?} cols {:?})", a.rows(), a.cols(), b.rows(), b.cols());
            // The hit flash: the same figure again with a material in use, in the flash's colour.
            let white = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams::default()).expect("a material");
            let (stats, flashed) = frame(&|| {
                models.draw(&live, feet, 1.0, WHITE);
                gl_use_material(&white);
                models.draw(&live, feet, 1.0, Color::new(1.0, 0.1, 0.9, 1.0));
                gl_use_default_material();
            });
            assert_eq!(stats.figures, 1, "the flash is no figure of its own: {stats:?}");
            // (Every covered pixel of the figure is the flash's colour: the middle of each row.)
            let f = Cover::of(&flashed);
            let (top, bottom) = b.rows();
            let mut seen = 0;
            for y in (top + 2..bottom.saturating_sub(2)).step_by(3) {
                let row: Vec<usize> = b.pixels().filter(|p| p.1 == y).map(|p| p.0).collect();
                let Some(&x) = row.get(row.len() / 2) else { continue };
                let p = f.at(x, y);
                // (The picture is premultiplied: an edge pixel of the smoothing is the colour at less alpha.)
                let a = p[3].max(1);
                assert!(p[3] > 128 && p[0] * 255 / a > 220 && p[1] * 255 / a < 60 && p[2] * 255 / a > 200, "the hit flash isn't in its colour over the figure: {p:?} at ({x}, {y})");
                seen += 1;
            }
            assert!(seen > 3, "too few rows: {seen}");
            // Sitting: only the top half of the frame drawn, nothing below it.
            let (_, sitting) = frame(&|| {
                let r = picture_frame(&live, feet);
                models.draw_part(&live, Rect::new(0.0, 0.0, 1.0, 0.5), Rect::new(r.x, r.y, r.w, r.h * 0.5), WHITE);
            });
            let s = Cover::of(&sitting);
            let (stop, sbottom) = s.rows();
            assert!(s.on.iter().any(|x| *x) && stop <= top + 2 && sbottom + 4 < bottom, "the sitting figure isn't cut off below: rows {stop}..{sbottom} of {top}..{bottom}");
            // Lying: wider than high.
            let (_, lying) = frame(&|| models.draw_rotated(&live, feet, std::f32::consts::FRAC_PI_2, 1.0, WHITE));
            let l = Cover::of(&lying);
            let ((left, right), (ltop, lbottom)) = (l.cols(), l.rows());
            assert!(l.on.iter().any(|x| *x) && right - left > lbottom - ltop, "the lying figure stands: columns {left}..{right}, rows {ltop}..{lbottom}");
        });
    }

    /// New live poses are spread over frames: past the frame's few, a figure stands in its nearest
    /// moment already made, and the new moment comes in the next frame.
    #[test]
    fn new_live_poses_wait_for_the_next_frame() {
        on_gpu(|_| {
            use crate::defs::{Appearance, Database};
            use crate::entity::Facing;
            let db = Database::default();
            let models = model::Models::load(&db, &|_| Err(std::io::Error::other("none")));
            let look = Appearance { model: model::MANNEQUIN.into(), ..Default::default() };
            let gear = Default::default();
            let at = |time: f32| model::PoseReq { look: &look, gear: &gear, anim: "walk", time, once: false, facing: Facing::Right, turn: 0, bust: false };
            let times: Vec<f32> = (0..60).map(|i| i as f32 * 0.05).collect();
            // A frame: every moment of the walk asked for; how many poses are kept after it.
            let frame = || {
                models.begin_frame();
                let mut kept = 0;
                for &t in &times {
                    let (cell, n, made, budget) = models.pose_live_budgeted(&db, &at(t));
                    assert!(cell.is_some_and(|c| c.live.is_some()), "no live pose at {t}");
                    assert!(made <= budget, "{made} poses made in one frame, the budget is {budget}");
                    kept = n;
                }
                kept
            };
            let (first, second) = (frame(), frame());
            let (_, _, _, budget) = models.pose_live_budgeted(&db, &at(0.0));
            assert_eq!(first, budget as usize, "the first frame made more or fewer than its budget");
            assert!(second > first, "the waiting moments aren't made in the next frame: {second} kept, {first} before");
        });
    }

    /// Where `Models::draw` puts a pose's standard frame at `feet` (scale 1).
    fn picture_frame(cell: &model::Cell, feet: Vec2) -> Rect {
        let at = feet - cell.feet / cell.px;
        Rect::new(at.x + cell.base.x / cell.px, at.y + cell.base.y / cell.px, cell.base.w / cell.px, cell.base.h / cell.px)
    }

    /// A lit pane is marked where it shows, not where a wall stands in front of it.
    #[test]
    fn a_pane_is_marked_only_where_it_shows() {
        on_gpu(|v| {
            let lit = colour([255, 200, 120, 255]);
            begin(v, &[]);
            // A pane in the open, and one with a wall in front of its left half.
            let pane_at = |x: f32, y: f32| [vec3(x - 8.0, 10.0, y), vec3(x + 8.0, 10.0, y), vec3(x - 8.0, 30.0, y)];
            set_anchor(vec2(144.0, 160.0));
            pane(pane_at(144.0, 161.5), &lit, Rect::new(0.0, 0.0, 1.0, 1.0), 1.0);
            // (The screen's x follows x - y: the wall covers 12..30 of it, the pane 12..36.)
            set_anchor(vec2(223.0, 206.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(218.0, 198.0, 10.0, 8.0), 48.0, Color::new(0.5, 0.5, 0.5, 1.0));
            pane(pane_at(220.0, 190.0), &lit, Rect::new(0.0, 0.0, 1.0, 1.0), 1.0);
            let stats = finish(&super::super::Assets::empty(32.0), Sky::outdoor(22.0)).expect("the scene's pass");
            assert_eq!(stats.panes, 2);
            let marks = last_marks().expect("the panes' marks");
            let mid = |x: f32, y: f32, dx: f32| v.to_screen(vec2(x + dx, y)) - vec2(0.0, 20.0 * iso::HEIGHT * v.upright_scale());
            let seen = pixel(&marks, &v, mid(144.0, 161.5, 0.0));
            assert!(seen[3] > 200, "the pane in the open isn't marked: {seen:?}");
            let (hidden, shown) = (pixel(&marks, &v, mid(220.0, 190.0, -5.0)), pixel(&marks, &v, mid(220.0, 190.0, 6.0)));
            assert!(hidden[3] < 20 && shown[3] > 200, "the wall in front doesn't hide the pane's left half: {hidden:?} {shown:?}");
        });
    }

    /// The scene's camera is the isometric view: a point on the ground lands where the ground
    /// camera shows it, a point `h` above it `h * HEIGHT` upright pixels higher (as the poses,
    /// rendered 30° from above, show heights), and nearer the viewer is nearer in depth.
    #[test]
    fn the_camera_puts_a_mesh_where_its_picture_was() {
        let v = iso::View { target: vec2(640.0, 480.0), scale: 1.5, screen: vec2(1280.0, 720.0) };
        let m = view_matrix(&v);
        let to_screen = |p: Vec3| {
            let c = m * p.extend(1.0);
            (vec2((c.x + 1.0) * 0.5 * v.screen.x, (1.0 - c.y) * 0.5 * v.screen.y), c.z)
        };
        for (x, y, h) in [(640.0, 480.0, 0.0), (700.0, 400.0, 0.0), (100.0, 900.0, 0.0), (700.0, 400.0, 64.0), (333.0, 777.0, 13.5)] {
            let (s, z) = to_screen(vec3(x, h, y));
            let want = v.to_screen(vec2(x, y)) - vec2(0.0, h * iso::HEIGHT * v.upright_scale());
            assert!(s.distance(want) < 1e-2, "({x}, {y}, {h}): {s} != {want}");
            assert!((0.0..=1.0).contains(&z), "depth {z}");
        }
        // South-east of a point is nearer the camera; higher is nearer too (seen from above).
        let (_, z0) = to_screen(vec3(640.0, 0.0, 480.0));
        let (_, z1) = to_screen(vec3(672.0, 0.0, 512.0));
        let (_, z2) = to_screen(vec3(640.0, 32.0, 480.0));
        assert!(z1 < z0 && z2 < z0, "{z0} {z1} {z2}");
    }

    /// A map's ground of two materials, red west of x = 160 and blue east of it, 8 x 8 tiles.
    fn two_grounds() -> (crate::map::Map, super::super::Assets) {
        let mut map = crate::map::Map::new("two", 8, 8);
        map.materials = vec!["red".into(), "blue".into()];
        map.ground.fill(1);
        map.ground.paint_rect((160.0, 0.0), (255.0, 255.0), 2);
        let mut assets = super::super::Assets::empty(32.0);
        assets.materials.insert("red".into(), std::sync::Arc::new(Image::gen_image_color(64, 64, Color::from_rgba(200, 100, 50, 255))));
        assets.materials.insert("blue".into(), std::sync::Arc::new(Image::gen_image_color(64, 64, Color::from_rgba(50, 100, 200, 255))));
        (map, assets)
    }

    /// The ground lies in the scene with its materials where the flat drawing has them, and the
    /// sun's shadow of what stands on it darkens it.
    #[test]
    fn the_ground_lies_in_the_scene_and_takes_the_shadows() {
        on_gpu(|v| {
            let (map, assets) = two_grounds();
            let mut renderer = super::super::ground::GroundRenderer::new();
            let ground = renderer.scene_ground(&map, &crate::defs::Database::default(), &assets, v.visible()).expect("the map's ground");
            assert!(!ground.chunks.is_empty());
            begin(v, &[]);
            set_anchor(vec2(100.0, 160.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(88.0, 148.0, 24.0, 24.0), 96.0, Color::new(0.1, 0.9, 0.1, 1.0));
            super::ground(Some(ground));
            let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
            assert!(stats.chunks > 0);
            let pic = last_picture().expect("a picture");
            // Each material where it was painted (in the open).
            let (west, east) = (pixel(&pic, &v, v.to_screen(vec2(130.0, 200.0))), pixel(&pic, &v, v.to_screen(vec2(208.0, 176.0))));
            assert!(west[3] > 250 && (west[0] - 200).abs() < 12 && (west[2] - 50).abs() < 12, "not the red ground west: {west:?}");
            assert!(east[3] > 250 && (east[2] - 200).abs() < 12 && (east[0] - 50).abs() < 12, "not the blue ground east: {east:?}");
            // The red ground: lit at its colour, and somewhere in the block's shadow.
            let img = pic.get_texture_data();
            let reds: Vec<i32> = img.bytes.chunks(4).filter(|p| p[3] > 250 && p[0] as i32 > 2 * p[2] as i32 && p[0] > p[1]).map(|p| p[0] as i32).collect();
            let (lit, dark) = (reds.iter().copied().max().unwrap_or(0), reds.iter().copied().min().unwrap_or(0));
            assert!(lit > 190 && dark < 150, "no shadow on the ground (red {dark}..{lit})");
        });
    }

    /// What lies on the ground (drawn between [`flats_begin`] and [`flats_end`]) is under what
    /// stands, hidden behind a wall; what is marked on it after the scene (a fight's tiles, the
    /// editor's grid) is over everything standing, as the pictures before 0.39 had it.
    #[test]
    fn marks_go_over_what_stands_and_flats_under_it() {
        on_gpu(|v| {
            let (behind, open) = (vec2(144.0, 160.0), vec2(240.0, 150.0));
            let square = |at: Vec2, c: Color| {
                set_camera(&v.ground());
                draw_rectangle(at.x - 10.0, at.y - 10.0, 20.0, 20.0, c);
            };
            let (flat, mark) = (Color::new(0.1, 0.9, 0.1, 1.0), Color::new(0.1, 0.3, 1.0, 1.0));
            flats_begin();
            square(behind, flat);
            square(open, flat);
            flats_end();
            begin(v, &[]);
            set_anchor(vec2(144.0, 188.0));
            block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(112.0, 176.0, 64.0, 12.0), 48.0, Color::new(0.9, 0.15, 0.1, 1.0));
            finish(&super::super::Assets::empty(32.0), Sky::outdoor(12.0)).expect("the scene's pass");
            let screen = |s: Vec2| pixel(&gfx::screen_copy(), &v, s);
            let (b, o) = (screen(v.to_screen(behind)), screen(v.to_screen(open)));
            assert!(b[0] > b[1] + 40, "what lies behind the wall shows through it: {b:?}");
            assert!(o[1] > o[0] + 60 && o[1] > o[2] + 60, "what lies in the open isn't seen: {o:?}");
            square(behind, mark);
            let b = screen(v.to_screen(behind));
            assert!(b[2] > b[0] + 120, "the mark behind the wall is hidden by it: {b:?}");
        });
    }

    /// The shadow map is drawn when what casts changed, not again for the same frame; something
    /// faded casts at its fade's strength. Skipped where the device draws no shadows.
    #[test]
    fn the_shadow_map_is_drawn_when_needed_and_faded_things_cast_faintly() {
        on_gpu(|v| {
            if !options().shadows {
                eprintln!("skipped: no shadows on this device");
                return;
            }
            let assets = super::super::Assets::empty(32.0);
            // A tall pillar at noon (its shadow on the ground plane: black at the shade's alpha).
            let frame = |x: f32, tint: Color| {
                begin(v, &[]);
                set_anchor(vec2(x + 12.0, 200.0));
                block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(x, 176.0, 24.0, 24.0), 96.0, tint);
                let stats = finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
                let img = last_picture().expect("a picture").get_texture_data();
                let shade = img.bytes.chunks(4).filter(|p| p[0] < 6 && p[1] < 6 && p[2] < 6).map(|p| p[3] as i32).max().unwrap_or(0);
                (stats.shadow_drawn, shade)
            };
            let solid = Color::new(0.9, 0.9, 0.9, 1.0);
            let (first, dark) = frame(150.0, solid);
            let (again, same) = frame(150.0, solid);
            let (moved, _) = frame(170.0, solid);
            assert!(first && !again && moved, "drawn: first {first}, the same again {again}, moved {moved}");
            assert_eq!(dark, same, "the kept map shades as the drawn one");
            assert!(dark > 130, "no shadow of the pillar: {dark}");
            let (faded, faint) = frame(170.0, Color { a: 0.4, ..solid });
            assert!(faded && faint > dark / 5 && faint < dark * 3 / 4, "a pillar faded to 0.4 casts {faint} against {dark}");
        });
    }

    /// A thing that casts no shadow ([`casts_no_shadow`]: a prop whose `shadow` is off, a door in
    /// its wall) leaves the ground lit, as a block, a card or a mesh; the next thing casts again.
    #[test]
    fn what_casts_no_shadow_leaves_the_ground_lit() {
        on_gpu(|v| {
            if !options().shadows {
                eprintln!("skipped: no shadows on this device");
                return;
            }
            let assets = super::super::Assets::empty(32.0);
            let white = Texture2D::from_rgba8(1, 1, &[255, 255, 255, 255]);
            // A tall pillar at noon, as a block or as an upright card; with a second pillar after it.
            let frame = |quiet: bool, card_: bool, second: bool| {
                begin(v, &[]);
                set_anchor(vec2(162.0, 200.0));
                if quiet {
                    casts_no_shadow();
                }
                if card_ {
                    set_camera(&v.upright(vec2(162.0, 200.0)));
                    card(&white, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(150.0, 104.0, 24.0, 96.0), false, Color::new(0.9, 0.9, 0.9, 1.0), true);
                    set_default_camera();
                } else {
                    block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(150.0, 176.0, 24.0, 24.0), 96.0, Color::new(0.9, 0.9, 0.9, 1.0));
                }
                if second {
                    set_anchor(vec2(100.0, 210.0));
                    block(None, Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(88.0, 186.0, 24.0, 24.0), 96.0, Color::new(0.9, 0.9, 0.9, 1.0));
                }
                finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
                let img = last_picture().expect("a picture").get_texture_data();
                img.bytes.chunks(4).filter(|p| p[0] < 6 && p[1] < 6 && p[2] < 6).map(|p| p[3] as i32).max().unwrap_or(0)
            };
            for card_ in [false, true] {
                let (cast, none) = (frame(false, card_, false), frame(true, card_, false));
                assert!(cast > 130 && none == 0, "card {card_}: a shadow {cast}, without {none}");
            }
            assert!(frame(true, false, true) > 130, "the thing after one that casts none casts its own");
        });
    }

    /// What glows (a texture's emissive texture: glTF's emissive) is added after the light: a
    /// block in a pillar's shadow goes dark, the same block glowing keeps its colour there.
    #[test]
    fn what_glows_keeps_its_colour_in_the_shade() {
        on_gpu(|v| {
            if !options().shadows {
                eprintln!("skipped: no shadows on this device");
                return;
            }
            let assets = super::super::Assets::empty(32.0);
            let sky = Sky::outdoor(15.0);
            let (dir, ..) = sun(sky);
            let pillar = Rect::new(120.0, 150.0, 24.0, 24.0);
            // A low block where the shadow of the pillar's point 40 high falls (beside it as seen).
            let shade = pillar.center() - vec2(dir.x, dir.z) / dir.y * 40.0;
            let small = Rect::new(shade.x - 8.0, shade.y - 8.0, 16.0, 16.0);
            let plain = colour([200, 60, 40, 255]);
            let glowing = colour([200, 60, 40, 255]);
            glowing.set_emissive(colour([200, 60, 40, 255]));
            let top = v.to_screen(small.center()) - vec2(0.0, 6.0 * iso::HEIGHT * v.upright_scale());
            let frame = |pillar_: bool, t: &Texture2D| {
                begin(v, &[]);
                if pillar_ {
                    set_anchor(vec2(pillar.center().x, pillar.bottom()));
                    block(None, Rect::new(0.0, 0.0, 1.0, 1.0), pillar, 120.0, Color::new(0.6, 0.6, 0.6, 1.0));
                }
                set_anchor(vec2(small.center().x, small.bottom()));
                block(Some(t), Rect::new(0.0, 0.0, 4.0, 4.0), small, 6.0, WHITE);
                finish(&assets, sky).expect("the scene's pass");
                pixel(&last_picture().expect("a picture"), &v, top)
            };
            let (lit, shaded, glow, glow_lit) = (frame(false, &plain), frame(true, &plain), frame(true, &glowing), frame(false, &glowing));
            assert!(lit[3] > 250 && lit[0] > lit[1] + 60, "the block isn't where it is looked for: {lit:?}");
            assert!(shaded[0] < lit[0] - 40, "the block isn't in the pillar's shadow: {lit:?} -> {shaded:?}");
            assert!(glow[0] >= lit[0] && glow[0] > glow[1] + 60 && glow[0] > glow[2] + 60, "the glowing block went dark in the shadow: {glow:?} (lit {lit:?}, shaded {shaded:?})");
            assert!(glow_lit[0] >= lit[0], "what glows is added to the light: {glow_lit:?} against {lit:?}");
        });
    }

    /// A `.glb` of a plain-coloured box of `size` (model units: across, up, front to back),
    /// standing on the ground round its middle: a still model.
    fn box_glb(size: Vec3) -> Vec<u8> {
        let half = vec3(size.x / 2.0, size.y / 2.0, size.z / 2.0);
        let (mut bin, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let n = Vec3::AXES[axis] * sign;
                let (u, w) = (Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]);
                let c = vec3(0.0, half.y, 0.0) + n * half[axis];
                let base = (bin.len() / 12) as u16;
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let p = c + u * (a * half[(axis + 1) % 3]) + w * (b * half[(axis + 2) % 3]);
                    bin.extend(p.to_array().iter().flat_map(|f| f.to_le_bytes()));
                    normals.extend(n.to_array().iter().flat_map(|f| f.to_le_bytes()));
                }
                // (Counter-clockwise seen from outside.)
                let quad: [u16; 6] = if u.cross(w).dot(n) > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                indices.extend(quad.iter().flat_map(|i| (base + i).to_le_bytes()));
            }
        }
        let (np, nn, ni) = (bin.len(), normals.len(), indices.len());
        bin.extend(normals);
        bin.extend(indices);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"material":0}}]}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0.8,0.4,0.2,1.0]}}}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{np}}},{{"buffer":0,"byteOffset":{np},"byteLength":{nn}}},{{"buffer":0,"byteOffset":{},"byteLength":{ni}}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":24,"type":"VEC3","min":[{},0,{}],"max":[{},{},{}]}},{{"bufferView":1,"componentType":5126,"count":24,"type":"VEC3"}},{{"bufferView":2,"componentType":5123,"count":36,"type":"SCALAR"}}]}}"#,
            bin.len(),
            np + nn,
            -half.x,
            -half.z,
            half.x,
            size.y,
            half.z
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

    /// A contact sheet's cells hold a still model as wide and deep as it is (a heap of treasure, a
    /// campfire: much wider than tall, where a figure's frame is 1.1 times its height): none of it
    /// is cut off at a cell's sides or bottom. A figure's cells stay twice its frame.
    #[test]
    fn a_wide_flat_model_keeps_its_sides_in_its_picture() {
        on_gpu(|_| {
            use crate::defs::{Appearance, Database, ModelDef};
            use crate::entity::Facing;
            let mut db = Database::default();
            db.models.push(ModelDef { height: 8.0, ..ModelDef::new("heap", "models/heap.glb") });
            db.reindex();
            let glb = box_glb(vec3(64.0, 8.0, 48.0));
            let models = model::Models::load(&db, &|_| Ok(glb.clone()));
            let sheet = |id: &str| {
                let look = Appearance { model: id.into(), ..Default::default() };
                let frame = models.frame_size(id).map(|(w, h)| ((w * model::PX) as u32, (h * model::PX) as u32)).expect("loaded");
                let (img, cell) = models.sheet(&db, &look, &Default::default(), &["idle".to_string()], &[Facing::Down], 1, Color::new(0.0, 0.0, 0.0, 0.0)).expect("the sheet");
                let (mut lo, mut hi) = ((u32::MAX, u32::MAX), (0, 0));
                for y in 0..img.height as u32 {
                    for x in 0..img.width as u32 {
                        if img.get_pixel(x, y).a > 0.5 {
                            (lo, hi) = ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y)));
                        }
                    }
                }
                (frame, cell, lo, hi)
            };
            let (frame, (cw, ch), lo, hi) = sheet("heap");
            // (Seen from above at an angle, the box is wider than its 64 units, at 2 pixels a unit.)
            assert!(hi.0 - lo.0 > 120, "the heap is drawn {} pixels wide: {lo:?} to {hi:?}", hi.0 - lo.0);
            assert!(lo.0 > 0 && hi.0 + 1 < cw && hi.1 + 1 < ch, "the heap is cut off by its {cw} x {ch} cell: {lo:?} to {hi:?} (frame {frame:?})");
            assert!(cw > frame.0 * 2, "the heap's cell grew past twice its frame {frame:?}: {cw} x {ch}");
            let (frame, cell, ..) = sheet(model::MANNEQUIN);
            assert_eq!(cell, (frame.0 * 2, frame.1 * 2), "a figure's cells are twice its frame");
        });
    }

    /// A thin board (a tree's half-card) seen edge-on is not drawn as a line of its squeezed texels:
    /// turned along the view it leaves (nearly) nothing, turned across it is drawn whole; a box
    /// seen corner-on keeps every face.
    #[test]
    fn a_card_seen_edge_on_leaves_no_line() {
        on_gpu(|v| {
            use crate::defs::{Database, ModelDef};
            let mut db = Database::default();
            db.models.push(ModelDef { height: 40.0, ..ModelDef::new("board", "models/board.glb") });
            db.models.push(ModelDef { height: 40.0, ..ModelDef::new("box", "models/box.glb") });
            db.reindex();
            let mut assets = super::super::Assets::empty(32.0);
            // (A board 48 wide and next to nothing deep; a box.)
            assets.models = model::Models::load(&db, &|path| Ok(box_glb(if path.contains("board") { vec3(48.0, 40.0, 0.02) } else { vec3(24.0, 40.0, 24.0) })));
            prepare_models(&assets.models, assets.generation, &["board".to_string(), "box".to_string()]);
            let feet = vec2(176.0, 190.0);
            // How many pixels the model shows, turned `yaw` (an eighth of a turn either way and a little
            // more, as a placed copy's turn is never exact: one way the board runs nearly along the
            // view's own direction on the ground, the other across it).
            let drawn = |id: &str, yaw: f32| {
                begin(v, &[]);
                set_anchor(feet);
                prop(id, feet, yaw, false, WHITE);
                finish(&assets, Sky::outdoor(12.0)).expect("the scene's pass");
                let img = last_picture().expect("a picture").get_texture_data();
                // (Its orange, not its shadow.)
                img.bytes.chunks(4).filter(|p| p[3] > 128 && i32::from(p[0]) > i32::from(p[2]) + 40).count()
            };
            let quarter = std::f32::consts::FRAC_PI_4 + 0.03;
            let (a, b, whole) = (drawn("board", quarter), drawn("board", -quarter), drawn("box", quarter));
            eprintln!("[edge_on] the board turned one way {a}, the other {b}; the box {whole}");
            let (along, across) = (a.min(b), a.max(b));
            assert!(across > 1000 && whole > 1000, "the board turned across and the box are drawn: {across}, {whole}");
            assert!(along * 50 < across, "the board along the view leaves a line: {along} pixels (across {across})");
        });
    }

    /// A prop in the wind ([`prop_in_wind`]) sways with the frame's clock: its top moves to and fro,
    /// its foot stays; a still prop, and one inside a building, don't move.
    #[test]
    fn a_prop_in_the_wind_sways_from_its_foot() {
        on_gpu(|v| {
            use crate::defs::{Database, ModelDef};
            let mut db = Database::default();
            db.models.push(ModelDef { height: 120.0, ..ModelDef::new("pole", "models/pole.glb") });
            db.reindex();
            let mut assets = super::super::Assets::empty(32.0);
            assets.models = model::Models::load(&db, &|_| Ok(box_glb(vec3(16.0, 120.0, 16.0))));
            prepare_models(&assets.models, assets.generation, &["pole".to_string()]);
            let feet = vec2(176.0, 200.0);
            // The middles (x, screen pixels) of the pole's top rows and of its foot's, `wind`
            // swaying, at clock time `t` (seconds), lit as `sky`.
            let drawn = |wind: f32, t: f32, sky: Sky| {
                gfx::time::set_fixed_step(Some(t - gfx::time::shader_time()));
                gfx::end_frame();
                gfx::begin_frame();
                begin(v, &[]);
                set_anchor(feet);
                prop_in_wind("pole", feet, 0.3, false, WHITE, wind);
                finish(&assets, sky).expect("the scene's pass");
                let img = last_picture().expect("a picture").get_texture_data();
                let w = img.width as usize;
                let rows: Vec<f32> = img
                    .bytes
                    .chunks(4 * w)
                    .filter_map(|row| {
                        let xs: Vec<usize> = row.chunks(4).enumerate().filter(|(_, p)| p[3] > 128 && i32::from(p[0]) > i32::from(p[2]) + 40).map(|(x, _)| x).collect();
                        (!xs.is_empty()).then(|| xs.iter().sum::<usize>() as f32 / xs.len() as f32)
                    })
                    .collect();
                assert!(rows.len() > 40, "the pole is drawn: {} rows", rows.len());
                let mid = |r: &[f32]| r.iter().sum::<f32>() / r.len() as f32;
                (mid(&rows[..6]), mid(&rows[rows.len() - 6..]))
            };
            let spread = |wind: f32, sky: Sky| {
                let at: Vec<(f32, f32)> = [1.0, 1.6, 2.2, 2.8, 3.4].into_iter().map(|t| drawn(wind, t, sky)).collect();
                let range = |f: fn(&(f32, f32)) -> f32| at.iter().map(f).fold(f32::MIN, f32::max) - at.iter().map(f).fold(f32::MAX, f32::min);
                (range(|p| p.0), range(|p| p.1))
            };
            let (top, foot) = spread(8.0, Sky::outdoor(12.0));
            let (still_top, still_foot) = spread(0.0, Sky::outdoor(12.0));
            let (inside_top, _) = spread(8.0, Sky { indoors: true, ..Sky::outdoor(12.0) });
            gfx::time::set_fixed_step(None);
            eprintln!("[wind] the top moves {top:.2} px, the foot {foot:.2}; still {still_top:.2} / {still_foot:.2}; indoors {inside_top:.2}");
            assert!(top > 3.0, "the top sways: {top}");
            assert!(foot < 0.75, "the foot stays: {foot}");
            assert!(still_top < 0.01 && still_foot < 0.01 && inside_top < 0.01, "nothing else moves: {still_top} {still_foot} {inside_top}");
        });
    }

    /// A lamp lights the face of a wall turned to it more than the light map's circle alone
    /// would, and the one turned aside less; without lamps the scene is as before.
    #[test]
    fn a_lamp_lights_the_face_turned_to_it() {
        on_gpu(|v| {
            let assets = super::super::Assets::empty(32.0);
            let pillar = Rect::new(160.0, 176.0, 32.0, 32.0);
            // The east face's middle and the south face's (a pillar 64 high).
            let up = |p: Vec2| v.to_screen(p) - vec2(0.0, 32.0 * iso::HEIGHT * v.upright_scale());
            let (east, south) = (up(vec2(pillar.right(), pillar.center().y)), up(vec2(pillar.center().x, pillar.bottom())));
            let frame = |lamp: bool| {
                if lamp {
                    // (Half as strong: a full one's circle is its colour already, nothing brighter.)
                    let spec = crate::defs::LightSpec { flicker: false, intensity: 0.5, ..crate::defs::LightSpec::torch(8.0) };
                    let l = super::super::lighting::Light { under: vec2(260.0, pillar.center().y), height: 32.0, ..super::super::lighting::Light::new(pillar.center(), &spec) };
                    lamps(Color::new(0.2, 0.2, 0.3, 1.0), &[l], 32.0, 0.0);
                }
                begin(v, &[]);
                set_anchor(vec2(pillar.center().x, pillar.bottom()));
                block(None, Rect::new(0.0, 0.0, 1.0, 1.0), pillar, 64.0, Color::new(0.6, 0.6, 0.6, 1.0));
                let stats = finish(&assets, Sky::outdoor(23.0)).expect("the scene's pass");
                let pic = last_picture().expect("a picture");
                (stats.lamps, pixel(&pic, &v, east)[1], pixel(&pic, &v, south)[1])
            };
            let (none, e0, s0) = frame(false);
            let (one, e1, s1) = frame(true);
            assert_eq!((none, one), (0, 1));
            assert!(e1 > e0 + 10 && s1 < s0 - 10, "east (turned to the lamp) {e0} -> {e1}, south (aside) {s0} -> {s1}");
        });
    }

    /// The shader's lamps take as many rows as [`LAMPS`] gives them.
    #[test]
    fn the_shader_has_room_for_the_lamps() {
        assert!(SHADER.contains(&format!("lamps: array<vec4<f32>, {}>", 3 * LAMPS)));
        assert!(SHADER.contains(&format!("patches: array<vec4<f32>, {}>", 3 * PATCHES)));
        assert!(SHADER.contains(&format!("casters: array<vec4<f32>, {}>", 6 * super::super::interior::CASTERS)));
        let g = Globals::zero();
        assert!(g.bytes().len() <= 2048, "gfx::scene binds 2048 bytes of globals: {}", g.bytes().len());
    }

    /// The sun's camera holds the region it was fitted to, and the sun rises in the east, stands
    /// south and high at noon, sets in the west; at night the moon casts a faint shadow.
    #[test]
    fn the_sun_follows_the_clock() {
        let sky = Sky::outdoor;
        let (morning, ..) = sun(sky(7.0));
        let (noon, s, noon_key, _) = sun(sky(13.0));
        let (evening, ..) = sun(sky(19.0));
        let (_, night, night_key, night_color) = sun(sky(1.0));
        assert!(morning.x > 0.5 && evening.x < -0.5 && noon.z > 0.0, "{morning} {noon} {evening}");
        assert!(noon.y > morning.y && noon.y > evening.y && s == 1.0 && night < 0.5);
        // The sun that stands still: a point h high lies (0.636, -0.141) h aside on the ground
        // (east, a little north), as the pictures before 0.39 laid their shadows; 257° and 57°.
        let (fixed, _, fixed_key, fixed_color) = sun(Sky { fixed: true, ..sky(18.0) });
        assert!((fixed.length() - 1.0).abs() < 1e-5 && fixed.distance(vec3(-0.636_396, 1.0, 0.141_421).normalize()) < 1e-5, "{fixed}");
        assert_eq!(sun_said(Sky { outdoor: false, ..sky(9.0) }), "inside@257/57");
        // By night the key light is the fixed one (the light map makes the night); the shadows
        // fade to the moon's and the light goes over to the night's without a jump. (At noon the
        // sun stands about where the fixed light comes from; in the morning it doesn't.)
        let (_, _, morning_key, _) = sun(sky(9.0));
        assert!(night_key == fixed_key && night_color == fixed_color && morning_key.distance(fixed_key) > 0.1 && noon_key.distance(morning_key) > 0.1);
        for (a, b) in [(19.99, 20.01), (5.99, 6.01)] {
            let ((_, sa, ka, ca), (_, sb, kb, cb)) = (sun(sky(a)), sun(sky(b)));
            assert!((sa - sb).abs() < 0.01 && ka.distance(kb) < 0.01 && ca.distance(cb) < 0.01, "{a}: {sa} {ka} {ca} / {sb} {kb} {cb}");
        }
        // A map whose sun stands still has the fixed one at every hour.
        assert_eq!(sun(Sky { fixed: true, ..sky(7.0) }).0, fixed);
        let region = Rect::new(100.0, 200.0, 800.0, 600.0);
        let (l, _) = light_matrix(noon, region, 0.0, 300.0);
        for p in [vec3(100.0, 0.0, 200.0), vec3(900.0, 300.0, 800.0), vec3(500.0, 150.0, 500.0)] {
            let q = l * p.extend(1.0);
            assert!(q.x.abs() <= 1.0001 && q.y.abs() <= 1.0001 && (-0.0001..=1.0001).contains(&q.z), "{p} -> {q}");
        }
    }
}
