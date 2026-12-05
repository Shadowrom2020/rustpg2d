//! The 3D study (0.39.0's first item, `feature/3d-study`): the world drawn a second way, behind
//! the switch `RUSTPG2D_3D=1` (the web game: `index.html?3d=1`). Without the switch nothing here
//! runs: every hook asks [`capturing`], which is false.
//!
//! While [`Game::draw`](crate::runtime::Game::draw) walks what stands on the map (between [`begin`]
//! and [`finish`]), what would be drawn as a picture is collected instead: 3D props and buildings
//! as their meshes ([`prop`]), blocks as boxes ([`block`]), figures' rendered poses and props drawn
//! as pictures as upright cards ([`card`]). [`finish`] draws them through `gfx::scene` (meshes kept
//! on the card, one draw per model with its copies as instances, a depth buffer, a shadow map from
//! the sun) into a picture of its own and lays it over the screen, where the painted ground is
//! already drawn as before. The camera is the isometric view's own projection
//! ([`view_matrix`]): a mesh lands on the pixel where its rendered picture would.
//!
//! Options (natively the environment; the web game `index.html?3d=1&3d_aa=ss…`):
//! `RUSTPG2D_3D_AA` = `msaa` (4x, the default), `ss` (drawn twice as large each way) or `none`;
//! `RUSTPG2D_3D_SHADOWS=0` (no shadow map); `RUSTPG2D_3D_SUN` = `hour` (the default: direction and
//! height from the clock, the key light with it) or `today` (the direction today's pictures bake
//! in, `model::SHADOW_SHEAR`, and today's key light: for comparing the look);
//! `RUSTPG2D_3D_SHADOW_SIZE` (texels a side, 2048).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gfx::material::{BlendFactor, BlendState, BlendValue, Equation};
use gfx::prelude::*;
use gfx::scene::{Instance, Kind, Scene, SceneDraw, SceneFrame, SceneMesh, Smoothing};

use super::{iso, model};

/// Reads option `name` (the web game: `web=VALUE` in the page's address).
fn option(name: &str, web: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = web;
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        crate::sys::web::query().split('&').find_map(|w| w.strip_prefix(&format!("{web}=")).map(str::to_string))
    }
}

/// Whether the world is drawn the study's way (`RUSTPG2D_3D=1`, the web game's `?3d=1`).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| option("RUSTPG2D_3D", "3d").is_some_and(|v| v != "0"))
}

/// How the sun is placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SunMode {
    /// From the clock: east in the morning, high at noon, west in the evening; the moon at night.
    Hour,
    /// Today's baked direction and key light (comparing the look).
    Today,
}

/// The study's options ([`on`]'s module docs).
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub smoothing: Smoothing,
    pub shadows: bool,
    pub shadow_size: u32,
    pub sun: SunMode,
}

pub fn options() -> Options {
    static OPTIONS: std::sync::OnceLock<Options> = std::sync::OnceLock::new();
    *OPTIONS.get_or_init(|| Options {
        smoothing: match option("RUSTPG2D_3D_AA", "3d_aa").as_deref() {
            Some("ss") => Smoothing::Super2,
            Some("none") => Smoothing::None,
            _ => Smoothing::Msaa4,
        },
        shadows: option("RUSTPG2D_3D_SHADOWS", "3d_shadows").is_none_or(|v| v != "0"),
        shadow_size: option("RUSTPG2D_3D_SHADOW_SIZE", "3d_shadow_size").and_then(|v| v.parse().ok()).unwrap_or(2048).clamp(256, 4096),
        sun: if option("RUSTPG2D_3D_SUN", "3d_sun").as_deref() == Some("today") { SunMode::Today } else { SunMode::Hour },
    })
}

/// A 3D prop where it stands.
struct Solid {
    model: String,
    origin: Vec2,
    yaw: f32,
    flip: bool,
    tint: Color,
}

/// A block (a wall piece, a counter) as a box.
struct Block {
    texture: Option<Texture2D>,
    src: Rect,
    footprint: Rect,
    height: f32,
    tint: Color,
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
}

struct Capture {
    view: iso::View,
    anchor: Vec2,
    solids: Vec<Solid>,
    blocks: Vec<Block>,
    cards: Vec<CardReq>,
}

thread_local! {
    static CAPTURING: Cell<bool> = const { Cell::new(false) };
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Whether what stands is being collected for the scene now (between [`begin`] and [`finish`]).
pub fn capturing() -> bool {
    CAPTURING.with(|c| c.get())
}

/// Starts collecting the scene of view `view`.
pub fn begin(view: iso::View) {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Capture { view, anchor: view.target, solids: Vec::new(), blocks: Vec::new(), cards: Vec::new() }));
    CAPTURING.with(|c| c.set(true));
}

/// What is drawn next stands at ground point `feet` (the upright camera's anchor).
pub fn set_anchor(feet: Vec2) {
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            c.anchor = feet;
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
    with_capture(|c| c.solids.push(Solid { model: model.to_string(), origin, yaw, flip, tint }));
}

/// A block on `footprint` (world pixels) `height` high, `src` of `texture` (pixels) on its faces.
pub fn block(texture: Option<&Texture2D>, src: Rect, footprint: Rect, height: f32, tint: Color) {
    with_capture(|c| c.blocks.push(Block { texture: texture.cloned(), src, footprint, height, tint }));
}

/// An upright picture: `src` of `texture` (pixels) drawn into `dest` in the coordinates drawn in
/// now (the upright camera at the anchor), mirrored when `flip`, tinted `tint` (premultiplied);
/// `straight`: the texture's colours are not premultiplied by their alpha (sheets).
pub fn card(texture: &Texture2D, src: Rect, dest: Rect, flip: bool, tint: Color, straight: bool) {
    let m = gfx::scene::current_matrix();
    let (w, h) = (screen_width(), screen_height());
    let to_screen = |p: Vec2| {
        let c = m * vec4(p.x, p.y, 0.0, 1.0);
        vec2((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h)
    };
    let (a, b) = (to_screen(vec2(dest.x, dest.y)), to_screen(vec2(dest.x + dest.w, dest.y + dest.h)));
    let screen = Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
    let (tw, th) = (texture.width().max(1.0), texture.height().max(1.0));
    let (u0, u1) = (src.x / tw, (src.x + src.w) / tw);
    let uv = [if flip { u1 } else { u0 }, src.y / th, if flip { u0 } else { u1 }, (src.y + src.h) / th];
    with_capture(|c| {
        let anchor = c.anchor;
        c.cards.push(CardReq { texture: texture.clone(), uv, screen, anchor, tint, straight });
    });
}

/// The sky of the frame: the clock and the map's light.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub hour: f32,
    /// The map follows the clock (outdoors); else a fixed light (indoors, dungeons).
    pub outdoor: bool,
}

/// The sun of `sky` ([`SunMode`]): the direction toward it (x east, y up, z south), how strong
/// its shadows are (0..1), the key light's direction and colour.
pub fn sun(sky: Sky, mode: SunMode) -> (Vec3, f32, Vec3, Vec3) {
    let today_key = Mat3::from_rotation_y(-model::ISO_TURN) * vec3(-0.45, 0.75, 0.55).normalize();
    let today_color = vec3(0.78, 0.72, 0.60);
    // Today's pictures lay a point h upright pixels high `SHADOW_SHEAR * h` aside on the screen
    // (upright pixels): on the ground that is (x - y, (x + y) / 2) = that run; a world height
    // shows `HEIGHT` as high. The sun is opposite the run, one up.
    let k = std::f32::consts::SQRT_2 * iso::HEIGHT;
    let (a, b) = (model::SHADOW_SHEAR.x * k, 2.0 * model::SHADOW_SHEAR.y * k);
    let today_sun = vec3(-(a + b) / 2.0, 1.0, -(b - a) / 2.0).normalize();
    if mode == SunMode::Today || !sky.outdoor {
        return (today_sun, 1.0, today_key, today_color);
    }
    let h = sky.hour.rem_euclid(24.0);
    let (rise, set) = (6.0, 20.0);
    if (rise..set).contains(&h) {
        // East (x+) at sunrise, south (z+) at midday, west at sunset; highest at noon.
        let t = (h - rise) / (set - rise) * std::f32::consts::PI;
        let elevation = (62f32.to_radians() * t.sin()).max(5f32.to_radians());
        let flat = vec3(t.cos(), 0.0, t.sin());
        let dir = (flat * elevation.cos() + Vec3::Y * elevation.sin()).normalize();
        // Warmer and weaker near the horizon.
        let low = 1.0 - (elevation / 62f32.to_radians()).clamp(0.0, 1.0);
        let color = today_color.lerp(vec3(0.95, 0.62, 0.38), low * 0.8) * (0.75 + 0.25 * (1.0 - low));
        // The key light no lower than 20° (walls facing away would go black at dusk).
        let key = (flat * 20f32.to_radians().cos().min(elevation.cos()) + Vec3::Y * elevation.sin().max(20f32.to_radians().sin())).normalize();
        (dir, 1.0, key, color)
    } else {
        // The moon: from the south-west, a faint shadow.
        let dir = vec3(-0.5, 1.1, 0.6).normalize();
        (dir, 0.35, dir, vec3(0.45, 0.5, 0.65))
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

/// The sun's camera (wgpu's clip space) over ground `region` (world pixels) and everything up to
/// `top` pixels above it, looking along `-sun`; and how many depth units a world pixel is.
fn light_matrix(sun: Vec3, region: Rect, top: f32) -> (Mat4, f32) {
    let d = sun.normalize();
    let across = vec3(-d.z, 0.0, d.x);
    let right = if across.length() < 1e-3 { Vec3::X } else { across.normalize() };
    let up = d.cross(right);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (x, z) in [(region.x, region.y), (region.right(), region.y), (region.x, region.bottom()), (region.right(), region.bottom())] {
        for y in [0.0, top] {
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

/// A mesh of the scene: a model's, with its texture and how it stands.
struct Entry {
    mesh: Rc<SceneMesh>,
    triangles: u64,
    texture: Option<Texture2D>,
    scale: f32,
    yaw: f32,
    grounded: bool,
}

/// What lives from frame to frame: the pass, the meshes made so far.
struct State {
    scene: Scene,
    /// Models' meshes by id (None: no mesh), for the assets' generation.
    meshes: HashMap<String, Option<Rc<Entry>>>,
    generation: u64,
    /// A unit box per block picture (texture, its source rectangle).
    boxes: HashMap<(usize, [i32; 4]), Rc<SceneMesh>>,
    card_quad: Rc<SceneMesh>,
    ground_quad: Rc<SceneMesh>,
    composite: Material,
    /// The last frame's picture (tests read it).
    picture: Option<Texture2D>,
    last: Stats,
    frames: u64,
}

/// One draw of the frame: a mesh, its texture, its instances, its kind and whether it casts a shadow.
type Group = (Rc<SceneMesh>, Option<Texture2D>, std::ops::Range<u32>, Kind, bool);

/// What the last frame drew (`[perf] study3d …`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub solids: usize,
    pub models: usize,
    pub blocks: usize,
    pub cards: usize,
    pub draws: usize,
    pub triangles: u64,
    pub mesh_mb: f64,
    pub target_mb: f64,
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
        let ground_quad = SceneMesh::new(&[v(vec3(0.0, 0.0, 0.0), Vec2::ZERO, Vec3::Y), v(vec3(1.0, 0.0, 0.0), Vec2::ZERO, Vec3::Y), v(vec3(1.0, 0.0, 1.0), Vec2::ZERO, Vec3::Y), v(vec3(0.0, 0.0, 1.0), Vec2::ZERO, Vec3::Y)], &[0, 1, 2, 0, 2, 3]);
        let pipeline = PipelineParams { color_blend: Some(PREMULTIPLIED), alpha_blend: Some(PREMULTIPLIED), ..Default::default() };
        let composite = load_material(ShaderSource::Wgsl { source: gfx::material::DEFAULT_SHADER }, MaterialParams { pipeline_params: pipeline, uniforms: vec![], textures: vec![] }).ok()?;
        Some(State { scene, meshes: HashMap::new(), generation: 0, boxes: HashMap::new(), card_quad: Rc::new(card_quad), ground_quad: Rc::new(ground_quad), composite, picture: None, last: Stats::default(), frames: 0 })
    }

    fn entry(&mut self, models: &model::Models, id: &str) -> Option<Rc<Entry>> {
        self.meshes
            .entry(id.to_string())
            .or_insert_with(|| {
                let m = models.still_mesh(id)?;
                Some(Rc::new(Entry { mesh: Rc::new(SceneMesh::new(&m.vertices, &m.indices)), triangles: m.indices.len() as u64 / 3, texture: m.texture, scale: m.scale, yaw: m.yaw, grounded: m.grounded }))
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

/// Ends collecting: draws the scene and lays it over the screen (premultiplied). The caller sets
/// its camera again afterwards. Nothing when [`begin`] wasn't called or the pass can't be made.
pub fn finish(assets: &super::Assets, sky: Sky) -> Option<Stats> {
    CAPTURING.with(|c| c.set(false));
    let cap = CAPTURE.with(|c| c.borrow_mut().take())?;
    let _t = crate::perf::span("study3d");
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = Some(State::new()?);
        }
        let st = s.as_mut()?;
        if st.generation != assets.generation {
            st.meshes.clear();
            st.boxes.clear();
            st.generation = assets.generation;
        }
        let opts = options();
        let v = cap.view;
        let mut stats = Stats::default();
        let mut instances: Vec<Instance> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        // The props: one draw per model with its copies.
        let mut by_model: Vec<(String, Vec<&Solid>)> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for s in &cap.solids {
            match at.get(s.model.as_str()) {
                Some(&k) => by_model[k].1.push(s),
                None => {
                    at.insert(&s.model, by_model.len());
                    by_model.push((s.model.clone(), vec![s]));
                }
            }
        }
        for (id, list) in &by_model {
            let Some(e) = st.entry(&assets.models, id) else { continue };
            let start = instances.len() as u32;
            for s in list {
                // The picture of a mirrored decoration is the model with x and y swapped.
                let mirror = if s.flip { Mat4::from_cols(Vec4::Z, Vec4::Y, Vec4::X, Vec4::W) } else { Mat4::IDENTITY };
                let m = Mat4::from_translation(vec3(s.origin.x, 0.0, s.origin.y)) * mirror * Mat4::from_rotation_y(s.yaw + e.yaw) * Mat4::from_scale(Vec3::splat(e.scale));
                instances.push(Instance { model: cols(m), tint: rgba(s.tint), extra: [e.grounded as u8 as f32, 0.0, 0.0, 0.0] });
            }
            stats.solids += list.len();
            stats.models += 1;
            stats.triangles += e.triangles * list.len() as u64;
            groups.push((e.mesh.clone(), e.texture.clone(), start..instances.len() as u32, Kind::Solid, true));
        }
        // Blocks: a unit box per picture, sized by its instance.
        let mut boxes: Vec<(Rc<SceneMesh>, Option<Texture2D>, Vec<Instance>)> = Vec::new();
        let mut box_at: HashMap<usize, usize> = HashMap::new();
        for b in &cap.blocks {
            let mesh = st.unit_box(b.texture.as_ref(), b.src);
            let k = Rc::as_ptr(&mesh) as usize;
            let c = b.footprint.center();
            let m = Mat4::from_translation(vec3(c.x, 0.0, c.y)) * Mat4::from_scale(vec3(b.footprint.w, b.height, b.footprint.h));
            let inst = Instance { model: cols(m), tint: rgba(b.tint), extra: [0.0, 1.0, 0.0, 0.0] };
            match box_at.get(&k) {
                Some(&i) => boxes[i].2.push(inst),
                None => {
                    box_at.insert(k, boxes.len());
                    boxes.push((mesh, b.texture.clone(), vec![inst]));
                }
            }
        }
        stats.blocks = cap.blocks.len();
        for (mesh, texture, list) in boxes {
            let start = instances.len() as u32;
            instances.extend(list);
            groups.push((mesh, texture, start..instances.len() as u32, Kind::Solid, true));
        }
        // The ground: a plane over what is seen, receiving the shadows.
        let seen = v.visible();
        let region = Rect::new(seen.x - 6.0 * 32.0, seen.y - 6.0 * 32.0, seen.w + 12.0 * 32.0, seen.h + 12.0 * 32.0);
        let start = instances.len() as u32;
        instances.push(Instance { model: cols(Mat4::from_translation(vec3(region.x, 0.0, region.y)) * Mat4::from_scale(vec3(region.w, 1.0, region.h))), tint: [1.0; 4], extra: [0.0; 4] });
        groups.push((st.ground_quad.clone(), None, start..start + 1, Kind::Ground, false));
        // The cards, from back to front: in the vertical plane through their anchor that faces the
        // view, so their screen rectangle is where the picture would have been drawn.
        let (right, _, back) = camera_axes();
        let us = v.upright_scale();
        let cos_e = model::ELEVATION.to_radians().cos();
        let mut order: Vec<usize> = (0..cap.cards.len()).collect();
        order.sort_by(|&a, &b| iso::depth(cap.cards[a].anchor).total_cmp(&iso::depth(cap.cards[b].anchor)));
        let mut last: Option<(usize, usize)> = None;
        for k in order {
            let c = &cap.cards[k];
            let a3 = vec3(c.anchor.x, 0.0, c.anchor.y);
            let sa = v.to_screen(c.anchor);
            let place = |s: Vec2| a3 + right * ((s.x - sa.x) / us) + Vec3::Y * ((sa.y - s.y) / (us * cos_e));
            let p00 = place(vec2(c.screen.x, c.screen.bottom()));
            let u = place(vec2(c.screen.right(), c.screen.bottom())) - p00;
            let up = place(vec2(c.screen.x, c.screen.y)) - p00;
            let inst = Instance { model: [[u.x, u.y, u.z, 0.0], [up.x, up.y, up.z, 0.0], [a3.x, a3.y, a3.z, c.straight as u8 as f32], [p00.x, p00.y, p00.z, 1.0]], tint: rgba(c.tint), extra: c.uv };
            let key = c.texture.key();
            instances.push(inst);
            let n = instances.len() as u32;
            match last {
                Some((tk, g)) if tk == key => groups[g].2.end = n,
                _ => {
                    groups.push((st.card_quad.clone(), Some(c.texture.clone()), n - 1..n, Kind::Card, true));
                    last = Some((key, groups.len() - 1));
                }
            }
        }
        stats.cards = cap.cards.len();
        // The light.
        let (sun_dir, strength, key, key_color) = sun(sky, opts.sun);
        let (light, depth_px) = light_matrix(sun_dir, region, 12.0 * 32.0);
        let shadows = opts.shadows && strength > 0.0;
        let (sky_col, earth_col) = (vec3(0.52, 0.56, 0.66), vec3(0.34, 0.31, 0.28));
        let globals = Globals {
            view_proj: view_matrix(&v).to_cols_array(),
            light: light.to_cols_array(),
            key: [key.x, key.y, key.z, 1.0],
            sun: [sun_dir.x, sun_dir.y, sun_dir.z, shadows as u8 as f32],
            // Ground shadow's darkness, a card's in shadow, the depth bias, a shadow-map texel.
            shade: [0.62 * strength, 0.45 * strength, 1.5 * depth_px, 1.0 / opts.shadow_size as f32],
            sky: [sky_col.x, sky_col.y, sky_col.z, 0.0],
            earth: [earth_col.x, earth_col.y, earth_col.z, 0.0],
            key_color: [key_color.x, key_color.y, key_color.z, 0.0],
            camera: [back.x, back.y, back.z, 0.0],
        };
        let draws: Vec<SceneDraw> = groups.iter().map(|(mesh, texture, range, kind, casts)| SceneDraw { mesh, texture: texture.as_ref(), instances: range.clone(), kind: *kind, casts: *casts && shadows }).collect();
        stats.draws = draws.len();
        stats.mesh_mb = st.meshes.values().flatten().map(|e| e.mesh.bytes()).sum::<u64>() as f64 / (1024.0 * 1024.0);
        let (w, h) = (screen_width().round().max(1.0) as u32, screen_height().round().max(1.0) as u32);
        let frame = SceneFrame { width: w, height: h, smoothing: opts.smoothing, shadow_size: if shadows { opts.shadow_size } else { 0 }, globals: &globals.bytes(), instances: &instances, draws: &draws };
        let picture = st.scene.draw(&frame);
        stats.target_mb = st.scene.bytes() as f64 / (1024.0 * 1024.0);
        set_default_camera();
        gl_use_material(&st.composite);
        draw_texture_ex(&picture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(screen_width(), screen_height())), ..Default::default() });
        gl_use_default_material();
        st.picture = Some(picture);
        st.last = stats;
        st.frames += 1;
        if st.frames % 600 == 1 {
            let o = opts;
            crate::perf::say(&format!(
                "study3d solids={} models={} blocks={} cards={} draws={} triangles={} mesh_mb={:.1} target_mb={:.1} smoothing={:?} shadows={} shadow_size={} sun={:?} atlas={}",
                stats.solids, stats.models, stats.blocks, stats.cards, stats.draws, stats.triangles, stats.mesh_mb, stats.target_mb, o.smoothing, shadows, o.shadow_size, o.sun, assets.models.atlas_report()
            ));
        }
        Some(stats)
    })
}

/// The scene shader's globals ([`SHADER`]'s `Globals`).
struct Globals {
    view_proj: [f32; 16],
    light: [f32; 16],
    key: [f32; 4],
    sun: [f32; 4],
    shade: [f32; 4],
    sky: [f32; 4],
    earth: [f32; 4],
    key_color: [f32; 4],
    camera: [f32; 4],
}

impl Globals {
    /// As the shader reads them (the engine has no bytemuck: the numbers one by one).
    fn bytes(&self) -> Vec<u8> {
        let parts: [&[f32]; 9] = [&self.view_proj, &self.light, &self.key, &self.sun, &self.shade, &self.sky, &self.earth, &self.key_color, &self.camera];
        parts.iter().flat_map(|p| p.iter()).flat_map(|f| f.to_ne_bytes()).collect()
    }
}

/// The scene's shader: today's model light (`model.rs`' `FRAGMENT`: a warm key light over a sky
/// and ground ambient, darker near the ground) on the live meshes, with the sun's shadow map;
/// cards as their pictures, shaded where a shadow falls on them; the ground plane as a shade.
const SHADER: &str = r#"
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
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var Texture: texture_2d<f32>;
@group(1) @binding(1) var TextureSampler: sampler;
@group(2) @binding(0) var ShadowMap: texture_depth_2d;
@group(2) @binding(1) var ShadowSampler: sampler_comparison;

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
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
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
    let p = m * vec4<f32>(v.position, 1.0);
    var o: VertexOut;
    o.clip = g.view_proj * p;
    o.uv = v.uv;
    o.color = v.color;
    o.n = (m * vec4<f32>(v.normal.xyz, 0.0)).xyz;
    o.world = p.xyz;
    o.tint = v.tint;
    o.extra = v.extra;
    return o;
}

// A card: the quad's corner (x along, y up) placed by its instance (m0 along, m1 up, m3 the
// bottom-left corner; m2 its anchor and whether its texture is straight), `extra` its picture.
fn card_point(v: VertexIn) -> vec3<f32> {
    return v.m3.xyz + v.m0.xyz * v.position.x + v.m1.xyz * v.position.y;
}

fn card_uv(v: VertexIn) -> vec2<f32> {
    return vec2<f32>(mix(v.extra.x, v.extra.z, v.position.x), mix(v.extra.w, v.extra.y, v.position.y));
}

// How far a card stands nearer the camera than its anchor for the depth test (world pixels): a
// figure has a body, and a mesh at its feet (a sack, a counter's foot) shouldn't swallow it.
// Along the view's own direction, so it lands on the same pixels.
const CARD_DEPTH: f32 = 10.0;

@vertex
fn vs_card(v: VertexIn) -> VertexOut {
    let p = card_point(v);
    var o: VertexOut;
    o.clip = g.view_proj * vec4<f32>(p + g.camera.xyz * CARD_DEPTH, 1.0);
    o.uv = card_uv(v);
    o.color = vec4<f32>(1.0);
    o.n = g.camera.xyz;
    o.world = p;
    o.tint = v.tint;
    o.extra = vec4<f32>(v.m2.w, 0.0, 0.0, 1.0);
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

// A 4 x 4 ordered dither (see-through by leaving pixels out, in any order).
fn dither(at: vec2<f32>) -> f32 {
    let x = u32(at.x) % 4u;
    let y = u32(at.y) % 4u;
    let m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return (m[y * 4u + x] + 0.5) / 16.0;
}

@fragment
fn fs_solid(i: VertexOut) -> @location(0) vec4<f32> {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5 || (i.tint.a < 0.999 && dither(i.clip.xy) >= i.tint.a)) {
        discard;
    }
    let n = normalize(i.n);
    if (i.extra.y > 0.5) {
        // A block: its picture is painted lit already; today's shade per face (`iso::draw_block`:
        // the top 0.62, the east face 0.68, the south 0.92) and the sun's shadow over it.
        var face = 0.92;
        if (n.y > 0.5) {
            face = 0.62;
        } else if (abs(n.x) > 0.5) {
            face = 0.68;
        }
        let dark = 1.0 - g.shade.y * (1.0 - lit_at(i.world + n * 1.5));
        return vec4<f32>(c.rgb * i.tint.rgb * face * dark, 1.0);
    }
    let key = max(dot(n, g.key.xyz), 0.0);
    let up = n.y * 0.5 + 0.5;
    let ambient = mix(g.earth.rgb, g.sky.rgb, up);
    var near = 1.0;
    if (i.extra.x > 0.5) {
        near = 1.0 - 0.45 * (1.0 - smoothstep(0.0, 10.0, i.world.y));
    }
    // (Looked up off the surface, further where the sun grazes it: no shadow acne.)
    let lit = lit_at(i.world + n * (1.5 + 4.0 * (1.0 - max(dot(n, g.sun.xyz), 0.0))));
    let light = ambient * near + g.key_color.rgb * key * lit * mix(1.0, near, 0.5);
    return vec4<f32>(c.rgb * light * i.tint.rgb, 1.0);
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
    if (c.a < 0.02) {
        discard;
    }
    // (Looked up a little toward the sun: the card doesn't shade itself.)
    let lit = lit_at(i.world + g.sun.xyz * 14.0);
    let dark = 1.0 - g.shade.y * (1.0 - lit);
    return vec4<f32>(c.rgb * dark, c.a);
}

@vertex
fn vs_shadow(v: VertexIn) -> VertexOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var o: VertexOut;
    o.clip = g.light * (m * vec4<f32>(v.position, 1.0));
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
    let flat = vec3<f32>(-g.sun.z, 0.0, g.sun.x);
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

@fragment
fn fs_shadow(i: VertexOut) {
    let c = textureSample(Texture, TextureSampler, i.uv) * i.color;
    if (c.a < 0.5) {
        discard;
    }
}
"#;

/// The last frame's picture of the scene (premultiplied; tests).
pub fn last_picture() -> Option<Texture2D> {
    STATE.with(|s| s.borrow().as_ref().and_then(|s| s.picture.clone()))
}

/// What the last frame drew.
pub fn last_stats() -> Stats {
    STATE.with(|s| s.borrow().as_ref().map(|s| s.last).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a wall (a block) with an upright card standing behind it and one beside it, through
    /// the study's whole pass: the picture isn't empty, the card beside shows, the one behind is
    /// hidden by the wall (the depth buffer), and each lands where its picture would. Skipped
    /// without a graphics adapter, unless `RUSTPG2D_GPU_TESTS=1`.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_wall_hides_a_card_behind_it() {
        let (w, h) = (320u32, 240u32);
        let done = std::thread::spawn(move || {
            if let Err(e) = gfx::init_headless(w, h) {
                assert!(!std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG2D_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            gfx::begin_frame();
            let v = iso::View { target: vec2(176.0, 176.0), scale: 1.0, screen: vec2(w as f32, h as f32) };
            let green = Texture2D::from_rgba8(4, 4, &[[40u8, 220, 60, 255]; 16].concat());
            begin(v);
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
            let stats = finish(&super::super::Assets::empty(32.0), Sky { hour: 12.0, outdoor: true }).expect("the scene's pass");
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

    /// The study's camera is the isometric view: a point on the ground lands where the ground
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

    /// The sun's camera holds the region it was fitted to, and the sun rises in the east, stands
    /// south and high at noon, sets in the west; at night the moon casts a faint shadow.
    #[test]
    fn the_sun_follows_the_clock() {
        let sky = |hour| Sky { hour, outdoor: true };
        let (morning, ..) = sun(sky(7.0), SunMode::Hour);
        let (noon, s, ..) = sun(sky(13.0), SunMode::Hour);
        let (evening, ..) = sun(sky(19.0), SunMode::Hour);
        let (_, night, ..) = sun(sky(1.0), SunMode::Hour);
        assert!(morning.x > 0.5 && evening.x < -0.5 && noon.z > 0.0, "{morning} {noon} {evening}");
        assert!(noon.y > morning.y && noon.y > evening.y && s == 1.0 && night < 0.5);
        // Today's direction: a point h high lies (0.636, -0.141) h aside on the ground (east, a
        // little north), as `draw_prop_shadow` shears the pictures.
        let (today, ..) = sun(sky(12.0), SunMode::Today);
        assert!(today.distance(vec3(-0.636, 1.0, 0.141).normalize()) < 0.01, "{today}");
        let region = Rect::new(100.0, 200.0, 800.0, 600.0);
        let (l, _) = light_matrix(noon, region, 300.0);
        for p in [vec3(100.0, 0.0, 200.0), vec3(900.0, 300.0, 800.0), vec3(500.0, 150.0, 500.0)] {
            let q = l * p.extend(1.0);
            assert!(q.x.abs() <= 1.0001 && q.y.abs() <= 1.0001 && (-0.0001..=1.0001).contains(&q.z), "{p} -> {q}");
        }
    }
}
