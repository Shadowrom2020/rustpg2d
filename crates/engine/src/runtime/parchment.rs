//! Maps drawn in ink on parchment: the map screen (M) and the minimap when the UI skin has a map
//! look (`crate::skin::MapLook`, installed by `runtime/skin.rs`). Without one `worldmap.rs`
//! draws the game's own picture of the map, as it always did.
//!
//! The picture is made from the map's data ([`crate::mapdraw`]), north up, seen from straight
//! above, into a render target at twice the pixels per tile it is shown at (lines drawn as
//! shapes come out smooth when it is shown at half size), a band of 32 tile rows at a time like
//! the game's own picture: the paper, then the ground's kinds through a shader (shores, the lines
//! following them and waves; roads between two lines; paving dotted; fields ruled; floors,
//! rugs, sand, rock; the edge of the void drawn as a wall with hatching outside), then the props
//! as symbols by their feet (buildings outlined with the roof hatched, walls, fences,
//! furniture, doors, and the skin's symbol pictures: trees, rocks, wells…). Names, marks, the
//! title's cartouche and the compass are drawn over it on the screen, in the map lettering
//! font (`Role::Map`); the fog of war is the paper again over what is unexplored, through a
//! shader with a soft, smoky inked edge.

use std::cell::RefCell;
use std::rc::Rc;

use gfx::prelude::*;

use super::skin::MapPics;
use super::text::{draw_plain, measure_plain, role, Role};
use super::Game;
use crate::defs::MapSymbol;
use crate::ground::MapKind;
use crate::mapdraw::{self, Side, Thing};

/// The picture is made at this many times the pixels per tile it is shown at.
pub(super) const SUPERSAMPLE: f32 = 2.0;
/// The largest picture side (as the game's own picture).
const MAX_SIDE: f32 = 4096.0;
/// Below this many shown pixels per tile the map is drawn simplified (a minimap, a big map seen
/// whole): thicker lines, no dotting and hatching, small things left out.
const MINI_BELOW: f32 = 6.0;
/// The side of the paper the game makes when the skin gives none, and of a generated symbol.
const PAPER_PX: u32 = 256;
const SYMBOL_PX: f32 = 64.0;

/// A map drawn on parchment, finished or being drawn.
pub(super) struct InkPicture {
    pub map: String,
    pub rt: RenderTarget,
    /// Picture pixels per tile, and the shown pixels per tile it was made for.
    pub ppt: f32,
    pub shown: f32,
    /// Drawn simplified (a minimap, a map seen very small): thicker lines, no dots and hatching,
    /// small things left out.
    pub mini: bool,
    /// Bands of 32 tile rows: those whose ground is drawn, those whose things are (a band is whole
    /// once its things are, which waits for the ground of it and of its neighbours); the picture
    /// was cleared.
    rows: u32,
    ground: Vec<bool>,
    whole: Vec<bool>,
    cleared: bool,
    things: Vec<Thing>,
    /// How far above its feet any thing may draw (world pixels; [`reach`]).
    reach: f32,
    kinds: Vec<MapKind>,
    /// Edges of wall pieces to draw (top, right, bottom, left), by index into `things`.
    wall_edges: Vec<[bool; 4]>,
    /// The bands' masks of the ground made beside the frame (`minipre.rs`), as fine as `k`; empty:
    /// made when a band is drawn.
    masks: Vec<Option<mapdraw::Masks>>,
    masks_k: u32,
    /// Steps taken (frames, for a minimap), and whether its being shown was said (`RUSTPG_PERF`).
    pub frames: u32,
    pub said_shown: bool,
}

impl InkPicture {
    pub fn done(&self) -> bool {
        self.whole.iter().all(|w| *w)
    }

    /// Whether the bands holding tile rows `top..bottom` (and a tile round them: the picture is
    /// filtered) are whole.
    pub fn shows(&self, top: f32, bottom: f32) -> bool {
        let band = |row: f32| ((row / crate::map::CHUNK_SIZE as f32).floor().max(0.0) as usize).min(self.whole.len().saturating_sub(1));
        (band(top - 1.0)..=band(bottom + 1.0)).all(|b| self.whole.get(b).copied().unwrap_or(true))
    }
}

/// Picture pixels per tile of a parchment picture of a map `mw` x `mh` tiles shown at `shown`
/// pixels per tile.
pub(super) fn picture_ppt(shown: f32, mw: f32, mh: f32) -> f32 {
    (shown * SUPERSAMPLE).min(MAX_SIDE / mw.max(mh)).max(1.0)
}

/// The spacing under which trees are thinned on a picture shown at `shown` pixels a tile (a
/// minimap: `mini`): a drawn wood is clearer than the real one.
pub(super) fn tree_spacing(shown: f32, mini: bool, ts: f32) -> f32 {
    if mini || shown < MINI_BELOW { 1.5 * ts } else { 0.85 * ts }
}

/// Band `k` of a map `world` world pixels large (32 tile rows; the last one stops at the map's
/// edge), and the tile rows its masks cover.
pub(super) fn band_of(k: u32, world: Vec2, ts: f32) -> (Rect, std::ops::Range<u32>) {
    let span = crate::map::CHUNK_SIZE as f32 * ts;
    let band = Rect::new(0.0, k as f32 * span, world.x, (span).min(world.y - k as f32 * span));
    let r0 = (band.y / ts).round() as u32;
    let r1 = ((band.bottom() / ts).round() as u32).max(r0 + 1);
    (band, r0..r1)
}

/// The bands of a map `mh` tiles tall.
pub(super) fn bands(mh: f32) -> u32 {
    (mh / crate::map::CHUNK_SIZE as f32).ceil().max(1.0) as u32
}

/// How far round its footprint thing `t` may draw, in world pixels (`u`: world pixels a shown
/// pixel): its symbol (at most about three times its size and two tiles), a door's swing, the
/// lines' widths; more than [`draw_thing`] ever does.
fn reach(t: &Thing, ts: f32, u: f32) -> f32 {
    2.0 * t.rect[2].max(t.rect[3]) + 2.0 * ts + 12.0 * u + 2.0
}

/// The colours of a map look.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub paper: Color,
    pub ink: Color,
    pub red: Color,
}

pub(super) fn inks(p: &MapPics) -> Inks {
    let c = |s: crate::skin::SkinColor| Color::from_rgba(s.0[0], s.0[1], s.0[2], s.0[3]);
    Inks { paper: c(p.look.paper_color()), ink: c(p.look.ink()), red: c(p.look.red_ink()) }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

thread_local! {
    static INK_SHADER: RefCell<Option<Option<Material>>> = const { RefCell::new(None) };
    static FOG_SHADER: RefCell<Option<Option<Material>>> = const { RefCell::new(None) };
    /// Paper and symbols the game made (by the colours they were made in).
    static MADE_PAPER: RefCell<Option<([u8; 4], Texture2D)>> = const { RefCell::new(None) };
    static MADE_SYMBOLS: RefCell<Option<([u8; 8], RenderTarget)>> = const { RefCell::new(None) };
}

/// Lets go of the parchment's shaders and the paper and symbols made ([`crate::render::release`]).
pub(crate) fn release() {
    INK_SHADER.with(|m| m.borrow_mut().take());
    FOG_SHADER.with(|m| m.borrow_mut().take());
    MADE_PAPER.with(|m| m.borrow_mut().take());
    MADE_SYMBOLS.with(|m| m.borrow_mut().take());
}

/// The paper's texture and its frame: the skin's, or one made from the paper colour.
pub(super) fn paper(p: &MapPics) -> (Texture2D, Rect) {
    if let Some((t, r)) = &p.paper {
        return (t.clone(), *r);
    }
    let key = p.look.paper_color().0;
    let t = MADE_PAPER.with(|m| {
        let mut m = m.borrow_mut();
        match &*m {
            Some((k, t)) if *k == key => t.clone(),
            _ => {
                let t = Texture2D::from_image(&made_paper(key));
                t.set_filter(FilterMode::Linear);
                *m = Some((key, t.clone()));
                t
            }
        }
    });
    let s = PAPER_PX as f32;
    (t, Rect::new(0.0, 0.0, s, s))
}

/// Plain paper of colour `c`: seamless, with soft blotches and a fine grain.
fn made_paper(c: [u8; 4]) -> Image {
    let n = PAPER_PX;
    let hash = |x: u32, y: u32, s: u32| -> f32 {
        let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ s.wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    // Value noise on a lattice of `cells` per side, wrapping (so the paper repeats seamlessly).
    let noise = |x: f32, y: f32, cells: u32, s: u32| {
        let (fx, fy) = (x * cells as f32 / n as f32, y * cells as f32 / n as f32);
        let (ix, iy) = (fx.floor() as u32, fy.floor() as u32);
        let (tx, ty) = (fx.fract(), fy.fract());
        let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let v = |i: u32, j: u32| hash(i % cells, j % cells, s);
        let a = v(ix, iy) + (v(ix + 1, iy) - v(ix, iy)) * tx;
        let b = v(ix, iy + 1) + (v(ix + 1, iy + 1) - v(ix, iy + 1)) * tx;
        a + (b - a) * ty
    };
    let mut bytes = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (xf, yf) = (x as f32, y as f32);
            let blotch = noise(xf, yf, 4, 1) * 0.6 + noise(xf, yf, 8, 2) * 0.4;
            let grain = noise(xf, yf, 64, 3) * 0.5 + hash(x, y, 4) * 0.5;
            let k = 1.0 - 0.07 * blotch - 0.035 * grain;
            bytes.extend([(c[0] as f32 * k) as u8, (c[1] as f32 * k) as u8, (c[2] as f32 * (k - 0.015)).max(0.0) as u8, 255]);
        }
    }
    Image { bytes, width: n as u16, height: n as u16 }
}

/// The symbols' texture and one frame per [`MapSymbol::PICTURES`]: the skin's, or simple shapes
/// drawn by the game in the inks.
fn symbols(p: &MapPics, inks: Inks) -> (Texture2D, Vec<Rect>) {
    if let Some((t, r)) = &p.symbols {
        return (t.clone(), r.clone());
    }
    let key = [p.look.paper_color().0, p.look.ink().0].concat();
    let key: [u8; 8] = key.try_into().unwrap_or([0; 8]);
    let rt = MADE_SYMBOLS.with(|m| {
        let mut m = m.borrow_mut();
        match &*m {
            Some((k, rt)) if *k == key => rt.clone(),
            _ => {
                let rt = made_symbols(inks);
                *m = Some((key, rt.clone()));
                rt
            }
        }
    });
    let rects = (0..MapSymbol::PICTURES.len()).map(|k| Rect::new(k as f32 * SYMBOL_PX, 0.0, SYMBOL_PX, SYMBOL_PX)).collect();
    (rt.texture.clone(), rects)
}

/// Draws the symbols in a row of 64 px frames (see-through around them).
fn made_symbols(inks: Inks) -> RenderTarget {
    let n = MapSymbol::PICTURES.len() as f32;
    let (w, h) = (SYMBOL_PX * n, SYMBOL_PX);
    let rt = render_target(w as u32, h as u32);
    rt.texture.set_filter(FilterMode::Linear);
    let cam = Camera2D { target: vec2(w, h) / 2.0, zoom: vec2(2.0 / w, 2.0 / h), render_target: Some(rt.clone()), ..Default::default() };
    set_camera(&cam);
    clear_background(Color::new(inks.paper.r, inks.paper.g, inks.paper.b, 0.0));
    let (ink, fill) = (inks.ink, inks.paper);
    let lw = 3.0;
    for (k, s) in MapSymbol::PICTURES.iter().enumerate() {
        let c = vec2(k as f32 * SYMBOL_PX + 32.0, 32.0);
        let ring = |r: f32, bumps: u32, wobble: f32| -> Vec<Vec2> {
            (0..=bumps * 3).map(|i| {
                let a = i as f32 / (bumps * 3) as f32 * std::f32::consts::TAU;
                let rr = r + wobble * ((a * bumps as f32).sin().abs() - 0.5);
                c + vec2(a.cos(), a.sin()) * rr
            }).collect()
        };
        let outline = |pts: &[Vec2], w: f32| {
            for p in pts.windows(2) {
                draw_line(p[0].x, p[0].y, p[1].x, p[1].y, w, ink);
            }
        };
        match s {
            MapSymbol::Tree => {
                draw_circle(c.x, c.y, 26.0, fill);
                outline(&ring(26.0, 7, 4.0), lw);
                draw_arc(c.x, c.y, 20, 17.0, 20.0, 2.0, 70.0, ink);
            }
            MapSymbol::Conifer => {
                let pts: Vec<Vec2> = (0..=16).map(|i| {
                    let a = i as f32 / 16.0 * std::f32::consts::TAU;
                    c + vec2(a.cos(), a.sin()) * if i % 2 == 0 { 26.0 } else { 15.0 }
                }).collect();
                for p in pts.windows(2) {
                    draw_triangle(c, p[0], p[1], fill);
                }
                outline(&pts, lw);
                draw_circle(c.x, c.y, 3.0, ink);
            }
            MapSymbol::Bush => {
                for o in [vec2(-9.0, 4.0), vec2(9.0, 4.0), vec2(0.0, -7.0)] {
                    draw_circle(c.x + o.x, c.y + o.y, 13.0, fill);
                    draw_circle_lines(c.x + o.x, c.y + o.y, 13.0, lw * 0.8, ink);
                }
                for o in [vec2(-9.0, 4.0), vec2(9.0, 4.0), vec2(0.0, -7.0)] {
                    draw_circle(c.x + o.x, c.y + o.y, 11.0, fill);
                }
            }
            MapSymbol::Rock => {
                let pts = [vec2(-22.0, 6.0), vec2(-14.0, -14.0), vec2(4.0, -20.0), vec2(20.0, -8.0), vec2(22.0, 10.0), vec2(6.0, 18.0), vec2(-14.0, 16.0), vec2(-22.0, 6.0)].map(|p| c + p);
                for p in pts.windows(2) {
                    draw_triangle(c, p[0], p[1], fill);
                }
                outline(&pts, lw);
                draw_line(c.x - 4.0, c.y - 12.0, c.x + 4.0, c.y + 4.0, 2.0, ink);
            }
            MapSymbol::Well => {
                draw_circle(c.x, c.y, 20.0, fill);
                draw_circle_lines(c.x, c.y, 20.0, lw, ink);
                draw_circle_lines(c.x, c.y, 11.0, lw * 0.8, ink);
                draw_circle(c.x, c.y, 4.0, ink);
            }
            MapSymbol::Sign => {
                draw_line(c.x, c.y - 20.0, c.x, c.y + 22.0, lw, ink);
                draw_rectangle(c.x - 16.0, c.y - 18.0, 32.0, 12.0, fill);
                draw_rectangle_lines(c.x - 16.0, c.y - 18.0, 32.0, 12.0, lw, ink);
            }
            MapSymbol::Landmark => {
                let pts: Vec<Vec2> = (0..=10).map(|i| {
                    let a = i as f32 / 10.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    c + vec2(a.cos(), a.sin()) * if i % 2 == 0 { 24.0 } else { 10.0 }
                }).collect();
                for p in pts.windows(2) {
                    draw_triangle(c, p[0], p[1], fill);
                }
                outline(&pts, lw);
            }
            MapSymbol::Grave => {
                draw_line(c.x, c.y - 20.0, c.x, c.y + 20.0, lw * 1.3, ink);
                draw_line(c.x - 11.0, c.y - 8.0, c.x + 11.0, c.y - 8.0, lw * 1.3, ink);
            }
            MapSymbol::Tower => {
                draw_circle(c.x, c.y, 24.0, fill);
                draw_circle_lines(c.x, c.y, 24.0, lw, ink);
                draw_circle_lines(c.x, c.y, 17.0, lw * 0.7, ink);
                for i in 0..8 {
                    let a = i as f32 / 8.0 * std::f32::consts::TAU;
                    let (p, q) = (c + vec2(a.cos(), a.sin()) * 17.0, c + vec2(a.cos(), a.sin()) * 24.0);
                    draw_line(p.x, p.y, q.x, q.y, 2.0, ink);
                }
            }
            MapSymbol::Windmill => {
                draw_rectangle(c.x - 9.0, c.y - 9.0, 18.0, 18.0, fill);
                draw_rectangle_lines(c.x - 9.0, c.y - 9.0, 18.0, 18.0, lw, ink);
                for d in [vec2(1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(-1.0, -1.0)] {
                    let e = c + d * 20.0;
                    draw_line(c.x, c.y, e.x, e.y, lw, ink);
                    let n = vec2(-d.y, d.x) * 5.0;
                    draw_line(e.x, e.y, e.x + n.x, e.y + n.y, lw * 0.8, ink);
                }
            }
            MapSymbol::Campfire => {
                for i in 0..7 {
                    let a = i as f32 / 7.0 * std::f32::consts::TAU;
                    let p = c + vec2(a.cos(), a.sin()) * 15.0;
                    draw_circle(p.x, p.y, 4.5, fill);
                    draw_circle_lines(p.x, p.y, 4.5, 2.0, ink);
                }
                draw_triangle(c + vec2(0.0, -9.0), c + vec2(-6.0, 6.0), c + vec2(6.0, 6.0), ink);
            }
            MapSymbol::Stall => {
                draw_rectangle(c.x - 26.0, c.y - 16.0, 52.0, 32.0, fill);
                for i in 0..6 {
                    if i % 2 == 0 {
                        draw_rectangle(c.x - 26.0 + i as f32 * 52.0 / 6.0, c.y - 16.0, 52.0 / 6.0, 32.0, with_alpha(ink, 0.55));
                    }
                }
                draw_rectangle_lines(c.x - 26.0, c.y - 16.0, 52.0, 32.0, lw, ink);
            }
            MapSymbol::Cave => {
                draw_circle(c.x, c.y + 6.0, 22.0, ink);
                draw_rectangle(c.x - 24.0, c.y + 8.0, 48.0, 24.0, Color::new(0.0, 0.0, 0.0, 0.0));
                draw_circle(c.x, c.y + 8.0, 12.0, fill);
            }
            _ => {}
        }
    }
    set_default_camera();
    rt
}

/// The ink shader: the ground's kinds from the masks ([`mapdraw::Masks`]: the main texture is
/// `a`, then `MaskB`, `MaskC`), drawn as ink over the paper.
const INK_SHADER_SRC: &str = r#"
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

const DEPTH_SCALE: f32 = 63.0;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(a, b, s.y);
}

// How far (pixels) `v` is from `level`, given its change per pixel `fw`.
fn dist(v: f32, level: f32, fw: f32) -> f32 {
    return abs(v - level) / max(fw, 0.0001);
}

// A line `w` pixels wide at distance `d` pixels.
fn line(d: f32, w: f32) -> f32 {
    return clamp(w * 0.5 + 0.5 - d, 0.0, 1.0);
}

// Inside a soft mask (its 0.5 level), smoothed over a pixel.
fn inside(m: f32, fw: f32) -> f32 {
    return clamp((m - 0.5) / max(fw, 0.0001) + 0.5, 0.0, 1.0);
}

// Lines across every `step` pixels along `v` (pixels), `w` wide.
fn ruled(v: f32, step: f32, w: f32) -> f32 {
    let d = abs(fract(v / step + 0.5) - 0.5) * step;
    return line(d, w);
}

// Short wavy strokes in rows (open water).
fn waves(q: vec2<f32>) -> f32 {
    let rowh = 7.0;
    let row = floor(q.y / rowh);
    let x = q.x + hash(vec2<f32>(row, 3.1)) * 60.0;
    let seg = floor(x / 26.0);
    let t = fract(x / 26.0) * 26.0;
    let on = step(hash(vec2<f32>(seg, row)), 0.6) * step(t, 11.0) * step(0.5, t);
    let yc = row * rowh + rowh * 0.5 + sin(t / 11.0 * 6.2832) * 1.2;
    return on * line(abs(q.y - yc), 0.9);
}

// Dots on a staggered grid `sp` apart, radius `r`.
fn dots(q: vec2<f32>, sp: f32, r: f32) -> f32 {
    let row = floor(q.y / sp);
    let g = vec2<f32>(q.x / sp + 0.5 * (row - 2.0 * floor(row * 0.5)), q.y / sp);
    let f = (fract(g) - 0.5) * sp;
    return clamp(r + 0.5 - length(f), 0.0, 1.0);
}

// Scattered dots (sand).
fn grains(q: vec2<f32>) -> f32 {
    let cell = floor(q / 3.2);
    let h = hash(cell);
    let c = (cell + 0.5 + (vec2<f32>(hash(cell + 7.1), hash(cell + 3.7)) - 0.5) * 0.6) * 3.2;
    return step(h, 0.4) * clamp(1.0 - length(q - c), 0.0, 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = u.Origin + in.uv * u.Span;
    // Picture pixels, and the shown pixels the line widths are measured in.
    let q = world * u.Scale;
    let s = u.Shown;
    let full = u.Detail;
    // A hand's wobble.
    let wob = (vec2<f32>(vnoise(world / 45.0), vnoise(world / 45.0 + 17.3)) - 0.5) * (5.0 / u.Span);
    let uv = in.uv + wob;
    let a = textureSample(Texture, TextureSampler, uv);
    let b = textureSample(MaskB, MaskBSampler, uv);
    let c = textureSample(MaskC, MaskCSampler, uv);
    let fa = fwidth(a);
    let fb = fwidth(b);
    let fc = fwidth(c);
    let dw = c.b * 255.0 / DEPTH_SCALE;
    let dv = c.a * 255.0 / DEPTH_SCALE;
    let fdw = fwidth(dw);
    let fdv = fwidth(dv);
    let wq = waves(q / s);
    var ink = 0.0;

    // Water: its shore, three lines following it (one on a small map), waves in the open; none
    // of it on a bridge.
    let bridge = inside(c.g, fc.g);
    let wet = (1.0 - bridge) * inside(a.r, fa.r);
    ink = max(ink, line(dist(a.r, 0.5, fa.r), s * mix(1.5, 1.4, full)) * (1.0 - bridge));
    ink = max(ink, line(dist(dw, 0.28, fdw), s * mix(1.2, 0.9, full)) * 0.85 * wet);
    ink = max(ink, line(dist(dw, 0.7, fdw), s * 0.9) * 0.6 * wet * full);
    ink = max(ink, line(dist(dw, 1.3, fdw), s * 0.8) * 0.4 * wet * full);
    ink = max(ink, wq * smoothstep(1.6, 2.4, dw) * wet * full * 0.8);

    // Bridges: their outline and planks along the water's flow (the depth's levels).
    ink = max(ink, line(dist(c.g, 0.5, fc.g), s * 1.4));
    let planks = min(7.0, u.PerTile / 3.0);
    ink = max(ink, line(abs(fract(dw * planks + 0.5) - 0.5) / max(fdw * planks, 0.0001), s * 0.8) * bridge * 0.7 * full);

    // Ways: roads, paving and bridges between two lines.
    ink = max(ink, line(dist(a.g, 0.5, fa.g), s * mix(1.4, 1.2, full)) * 0.95);
    // Paving: dotted (on a small map a light tone).
    let paved = inside(a.b, fa.b);
    ink = max(ink, paved * mix(0.1, dots(q / s, 4.6, 0.65) * 0.55, full));
    // Fields: ruled lines and a light edge.
    let field = inside(a.a, fa.a);
    ink = max(ink, field * ruled(q.y / s, mix(2.8, 3.4, full), 0.8) * 0.55);
    ink = max(ink, line(dist(a.a, 0.5, fa.a), s * 1.0) * 0.6);
    // Floors: faint boards a quarter tile apart.
    ink = max(ink, inside(b.r, fb.r) * ruled(world.y, 8.0, s * 0.7 / u.Scale) * 0.22 * full);
    // Rugs: hatched, outlined.
    let rug = inside(b.g, fb.g);
    ink = max(ink, rug * ruled((q.x + q.y) / s * 0.7071, 3.0, 0.8) * mix(0.15, 0.5, full));
    ink = max(ink, line(dist(b.g, 0.5, fb.g), s * 1.0) * 0.8);
    // Sand: grains.
    ink = max(ink, inside(b.b, fb.b) * grains(q / s) * 0.6 * full);
    ink = max(ink, line(dist(b.b, 0.5, fb.b), s * 0.8) * 0.35);
    // Rock underfoot: broken hatching.
    let rock = inside(b.a, fb.a);
    ink = max(ink, rock * mix(0.12, ruled((q.x - q.y) / s * 0.7071, 4.0, 0.8) * step(0.45, vnoise(q / s / 5.0)) * 0.55, full));
    // The void: blank, its edge a wall with hatching outside.
    let void_in = inside(c.r, fc.r);
    ink = max(ink, line(dist(c.r, 0.5, fc.r), s * mix(2.4, 2.2, full)));
    let band = void_in * (1.0 - smoothstep(0.32, 0.45, dv));
    ink = max(ink, band * mix(0.35, ruled((q.x + q.y) / s * 0.7071, 3.0, 0.9) * 0.7, full));

    return vec4<f32>(u.Ink.rgb, u.Ink.a * clamp(ink, 0.0, 1.0));
}
"#;

fn ink_shader() -> Option<Material> {
    INK_SHADER.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| {
                load_material(
                    ShaderSource::Wgsl { source: INK_SHADER_SRC },
                    MaterialParams {
                        uniforms: vec![
                            UniformDesc::new("Ink", UniformType::Float4),
                            UniformDesc::new("Origin", UniformType::Float2),
                            UniformDesc::new("Span", UniformType::Float2),
                            UniformDesc::new("Scale", UniformType::Float1),
                            UniformDesc::new("Shown", UniformType::Float1),
                            UniformDesc::new("Detail", UniformType::Float1),
                            UniformDesc::new("PerTile", UniformType::Float1),
                        ],
                        textures: vec!["MaskB".into(), "MaskC".into()],
                        pipeline_params: PipelineParams {
                            color_blend: Some(gfx::material::BlendState::new(
                                gfx::material::Equation::Add,
                                gfx::material::BlendFactor::Value(gfx::material::BlendValue::SourceAlpha),
                                gfx::material::BlendFactor::OneMinusValue(gfx::material::BlendValue::SourceAlpha),
                            )),
                            alpha_blend: Some(gfx::material::BlendState::new(gfx::material::Equation::Add, gfx::material::BlendFactor::Zero, gfx::material::BlendFactor::One)),
                            ..Default::default()
                        },
                    },
                )
                .map_err(|e| eprintln!("[map] ink shader: {e}"))
                .ok()
            })
            .clone()
    })
}

/// The fog shader: the paper again where the map is unexplored (the fog texture's alpha, one
/// texel a tile), with a soft, smoky inked edge.
const FOG_SHADER_SRC: &str = r#"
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

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(a, b, s.y);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let fog = textureSample(Texture, TextureSampler, in.uv).a;
    let tile = in.uv * u.MapTiles;
    let n = (vnoise(tile * 1.3) - 0.5) * 0.3 + (vnoise(tile * 4.1) - 0.5) * 0.12;
    let v = fog + n;
    let cover = smoothstep(0.45, 0.68, v);
    let smoke = clamp(1.0 - abs(v - 0.45) / 0.16, 0.0, 1.0);
    let puv = u.PaperUv.xy + fract(tile / u.PaperTiles) * u.PaperUv.zw;
    let paper = textureSample(Paper, PaperSampler, puv);
    let col = mix(paper.rgb, u.Ink.rgb, smoke * 0.28);
    return vec4<f32>(col, max(cover, smoke * 0.55));
}
"#;

fn fog_shader() -> Option<Material> {
    FOG_SHADER.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| {
                load_material(
                    ShaderSource::Wgsl { source: FOG_SHADER_SRC },
                    MaterialParams {
                        uniforms: vec![
                            UniformDesc::new("Ink", UniformType::Float4),
                            UniformDesc::new("MapTiles", UniformType::Float2),
                            UniformDesc::new("PaperTiles", UniformType::Float2),
                            UniformDesc::new("PaperUv", UniformType::Float4),
                        ],
                        textures: vec!["Paper".into()],
                        pipeline_params: PipelineParams {
                            color_blend: Some(gfx::material::BlendState::new(
                                gfx::material::Equation::Add,
                                gfx::material::BlendFactor::Value(gfx::material::BlendValue::SourceAlpha),
                                gfx::material::BlendFactor::OneMinusValue(gfx::material::BlendValue::SourceAlpha),
                            )),
                            ..Default::default()
                        },
                    },
                )
                .map_err(|e| eprintln!("[map] fog shader: {e}"))
                .ok()
            })
            .clone()
    })
}

/// Draws the paper over `dest` (screen or world pixels), repeated every `size` pixels counted
/// from `anchor`.
pub(super) fn draw_paper(p: &MapPics, dest: Rect, anchor: Vec2, size: f32) {
    let (tex, src) = paper(p);
    if size <= 0.0 || dest.w <= 0.0 || dest.h <= 0.0 {
        return;
    }
    let (i0, j0) = (((dest.x - anchor.x) / size).floor() as i32, ((dest.y - anchor.y) / size).floor() as i32);
    let (i1, j1) = (((dest.right() - anchor.x) / size).ceil() as i32, ((dest.bottom() - anchor.y) / size).ceil() as i32);
    for j in j0..j1 {
        for i in i0..i1 {
            let cell = Rect::new(anchor.x + i as f32 * size, anchor.y + j as f32 * size, size, size);
            let Some(part) = cell.intersect(dest) else { continue };
            let k = src.w / size;
            let s = Rect::new(src.x + (part.x - cell.x) * k, src.y + (part.y - cell.y) * src.h / size, part.w * k, part.h * src.h / size);
            draw_texture_ex(&tex, part.x, part.y, WHITE, DrawTextureParams { dest_size: Some(part.size()), source: Some(s), ..Default::default() });
        }
    }
}

/// The paper's repeat on the screen (shown pixels).
pub(super) fn paper_repeat(p: &MapPics) -> f32 {
    paper(p).1.w.max(16.0)
}

impl Game {
    /// Starts a parchment picture of the current map, shown at `shown` pixels per tile.
    pub(super) fn begin_ink_picture(&mut self, shown: f32, mini: bool) -> Option<InkPicture> {
        self.begin_ink_picture_with(shown, mini, None)
    }

    /// [`Game::begin_ink_picture`] with what was made of it beside the frame (`pre`, the minimap
    /// of a map entered: its decorations' things and its bands' masks; its picture on the card
    /// made in the fade-out, `worldmap.target_ahead`).
    pub(super) fn begin_ink_picture_with(&mut self, shown: f32, mini: bool, pre: Option<super::minipre::MiniPre>) -> Option<InkPicture> {
        let ts = self.ts();
        let m = &self.loaded.map;
        let (mw, mh) = (m.width.max(1) as f32, m.height.max(1) as f32);
        let ppt = picture_ppt(shown, mw, mh);
        let (w, h) = ((mw * ppt).ceil() as u32, (mh * ppt).ceil() as u32);
        let t = crate::perf::span("minimap_target");
        let rt = match self.worldmap.target_ahead.take() {
            Some((name, tw, th, rt)) if name == m.name && (tw, th) == (w, h) => rt,
            _ => render_target(w, h),
        };
        rt.texture.set_filter(FilterMode::Linear);
        drop(t);
        let t = crate::perf::span("minimap_things");
        let spacing = tree_spacing(shown, mini, ts);
        let mini = mini || shown < MINI_BELOW;
        let placed: Vec<(String, Vec2, u8)> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.active && e.kind == crate::entity::EntityKind::Prop)
            .map(|e| (e.def.clone(), e.body.pos, crate::decor::facing_turn(e.body.facing)))
            .collect();
        let placed = placed.iter().map(|(d, p, t)| (d.as_str(), *p, *t));
        let merge = crate::perf::span("minimap_merge");
        let mut edges = None;
        let (things, kinds, masks, masks_k) = match pre.filter(|p| p.map == m.name && p.spacing == spacing) {
            Some(pre) => {
                let masks = pre.masks.into_iter().map(Some).collect();
                if pre.placed.len() == placed.len() && pre.placed.iter().zip(placed.clone()).all(|((d, p, t), (d2, p2, t2))| d == d2 && *p == p2 && *t == t2) {
                    // (The props placed are those the map places, as the thread was given them.)
                    edges = Some(pre.edges);
                    (pre.merged, pre.kinds, masks, pre.k)
                } else {
                    // (Thinning leaves only trees out: without placed trees the decorations'
                    // thinned list merges into the same things.)
                    let placed = mapdraw::placed_things(&self.project.db, placed);
                    let things = if mapdraw::has_trees(&placed) {
                        let mut all = mapdraw::merge_things(&pre.decor, &placed);
                        mapdraw::thin_things(&mut all, spacing);
                        all
                    } else {
                        mapdraw::merge_things(&pre.thinned, &placed)
                    };
                    (things, pre.kinds, masks, pre.k)
                }
            }
            None => (mapdraw::things(m, &self.project.db, placed, spacing), mapdraw::slot_kinds(m, &self.project.db), Vec::new(), 0),
        };
        drop(merge);
        let t_edges = crate::perf::span("minimap_walls");
        let wall_edges = edges.unwrap_or_else(|| mapdraw::open_edges(&mapdraw::wall_boxes(&things)));
        drop(t_edges);
        let rows = bands(mh);
        let u = ts / shown;
        let reach = things.iter().map(|t| t.rect[3] + reach(t, ts, u)).fold(0.0, f32::max);
        drop(t);
        let n = rows as usize;
        Some(InkPicture { map: m.name.clone(), rt, ppt, shown, mini, rows, ground: vec![false; n], whole: vec![false; n], cleared: false, things, reach, kinds, wall_edges, masks, masks_k, frames: 0, said_shown: false })
    }

    /// Makes up to `steps` more bands of `pic` whole (see the module's description), those nearest
    /// tile row `near` first (None: from the top); true when done. A band is whole once its ground
    /// and its neighbours' are drawn and then the things that reach into it, clipped to it, in
    /// their order: each pixel gets the paper, the ground and the things over it as when the bands
    /// were drawn from the top, whatever the order (`tests/play/minimap.rs`).
    pub(super) fn ink_picture_step(&mut self, pic: &mut InkPicture, look: &MapPics, steps: u32, near: Option<f32>) -> bool {
        if pic.map != self.loaded.map.name {
            return true;
        }
        pic.frames += 1;
        let ts = self.ts();
        let m = &self.loaded.map;
        let (mw, mh) = (m.width.max(1) as f32, m.height.max(1) as f32);
        let world = vec2(mw * ts, mh * ts);
        let inks = inks(look);
        let span = crate::map::CHUNK_SIZE as f32 * ts;
        let mini = pic.mini;
        // World pixels per shown pixel: line widths are measured in shown pixels.
        let u = ts / pic.shown;
        let paper_world = paper_repeat(look) * u;
        // (Before the camera: making the symbols the first time draws into a picture of their own.)
        let t = crate::perf::span("minimap_symbols");
        let (sym_tex, sym_rects) = symbols(look, inks);
        drop(t);
        // (Masks as fine as the picture is: a big map's picture is smaller than shown.)
        let k_tex = mapdraw::texels_per_tile(pic.ppt / SUPERSAMPLE);
        let cam = Camera2D { target: world / 2.0, zoom: vec2(2.0 / world.x, 2.0 / world.y), render_target: Some(pic.rt.clone()), ..Default::default() };
        set_camera(&cam);
        if !pic.cleared {
            clear_background(inks.paper);
            pic.cleared = true;
        }
        let rows = pic.rows as usize;
        let (tw, th) = (pic.rt.texture.width(), pic.rt.texture.height());
        let px_per_world = th / world.y;
        for _ in 0..steps {
            // The next band: the one nearest `near` not whole yet.
            let Some(k) = (0..rows).filter(|b| !pic.whole[*b]).min_by_key(|b| near.map_or(*b, |n| ((*b as f32 + 0.5) * crate::map::CHUNK_SIZE as f32 - n).abs() as usize * rows + *b)) else { break };
            for g in k.saturating_sub(1)..(k + 2).min(rows) {
                if !pic.ground[g] {
                    let (band, tiles) = band_of(g as u32, world, ts);
                    draw_paper(look, band, Vec2::ZERO, paper_world);
                    self.draw_ink_ground(pic, band, tiles, g, inks, k_tex);
                    pic.ground[g] = true;
                }
            }
            // The things that may reach into the band, those whose feet are in it or below it (as
            // drawn from the top, a thing's band is drawn after the ground of the next one), clipped
            // to the band's rows of the picture (the first and last to the picture's edges).
            let (band, _) = band_of(k as u32, world, ts);
            let from = if k <= 1 { 0 } else { pic.things.partition_point(|t| t.feet_y() < (k - 1) as f32 * span) };
            let to = pic.things.partition_point(|t| t.feet_y() <= band.bottom() + pic.reach);
            let row_of = |y: f32| ((y * px_per_world - 0.5).ceil().max(0.0) as i32).min(th as i32);
            let top = if k == 0 { 0 } else { row_of(band.y) };
            let bottom = if k + 1 == rows { th as i32 } else { row_of(band.bottom()) };
            // (A render target is drawn upside down, as OpenGL's were: its clip counts rows from
            // the picture's bottom.)
            set_clip(Some((0, th as i32 - bottom, tw as i32, bottom - top)));
            for n in from..to.max(from) {
                let t = &pic.things[n];
                let e = reach(t, ts, u) + ts;
                if t.rect[1] - e <= band.bottom() && t.rect[1] + t.rect[3] + e >= band.y {
                    draw_thing(t, pic.wall_edges.get(n).copied().unwrap_or([true; 4]), inks, &sym_tex, &sym_rects, u, ts, mini);
                }
            }
            set_clip(None);
            pic.whole[k] = true;
        }
        set_default_camera();
        pic.done()
    }

    /// The ground's ink for one band (`band` in world pixels).
    fn draw_ink_ground(&self, pic: &InkPicture, band: Rect, tiles: std::ops::Range<u32>, index: usize, inks: Inks, k: u32) {
        let Some(mat) = ink_shader() else { return };
        let ts = self.ts();
        let m = &self.loaded.map;
        if m.ground.is_empty() || pic.kinds.iter().all(|k| matches!(k, MapKind::Plain | MapKind::Auto)) {
            return;
        }
        // (Made beside the frame for a minimap, else now.)
        let t = crate::perf::span("minimap_masks");
        let made;
        let masks = match pic.masks.get(index).and_then(|m| m.as_ref()).filter(|_| pic.masks_k == k) {
            Some(m) => m,
            None => {
                made = mapdraw::masks(m, &pic.kinds, tiles, k);
                &made
            }
        };
        drop(t);
        let tex = |b: &[u8]| {
            let t = Texture2D::from_rgba8(masks.w as u16, masks.h as u16, b);
            t.set_filter(FilterMode::Linear);
            t
        };
        let t = crate::perf::span("minimap_masks_upload");
        let (ta, tb, tc) = (tex(&masks.a), tex(&masks.b), tex(&masks.c));
        drop(t);
        let texel = ts / masks.k as f32;
        let origin = vec2(masks.origin.0 as f32, masks.origin.1 as f32) * ts;
        mat.set_texture("MaskB", tb);
        mat.set_texture("MaskC", tc);
        mat.set_uniform("Ink", vec4(inks.ink.r, inks.ink.g, inks.ink.b, inks.ink.a));
        mat.set_uniform("Origin", origin);
        mat.set_uniform("Span", vec2(masks.w as f32, masks.h as f32) * texel);
        mat.set_uniform("Scale", pic.ppt / ts);
        mat.set_uniform("Shown", pic.ppt / pic.shown);
        mat.set_uniform("Detail", if pic.mini { 0.0f32 } else { 1.0 });
        mat.set_uniform("PerTile", pic.shown);
        gl_use_material(&mat);
        let source = Rect::new((band.x - origin.x) / texel, (band.y - origin.y) / texel, band.w / texel, band.h / texel);
        draw_texture_ex(&ta, band.x, band.y, WHITE, DrawTextureParams { dest_size: Some(band.size()), source: Some(source), ..Default::default() });
        gl_use_default_material();
    }

    /// Draws the fog of war over `dest` (screen) showing the map's tiles `tiles` (x, y, w, h), as
    /// the paper with a smoky edge; the paper repeats as in the picture shown at `shown` pixels a
    /// tile.
    pub(super) fn draw_ink_fog(&self, look: &MapPics, dest: Rect, tiles: Rect, shown: f32) {
        let Some(fog) = &self.worldmap.fog else { return };
        let Some(mat) = fog_shader() else { return };
        let (ptex, psrc) = paper(look);
        let inks = inks(look);
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let ps = ptex.size();
        mat.set_texture("Paper", ptex.clone());
        mat.set_uniform("Ink", vec4(inks.ink.r, inks.ink.g, inks.ink.b, 1.0));
        mat.set_uniform("MapTiles", vec2(mw, mh));
        let rep = paper_repeat(look) / shown;
        mat.set_uniform("PaperTiles", vec2(rep, rep));
        mat.set_uniform("PaperUv", vec4(psrc.x / ps.x, psrc.y / ps.y, psrc.w / ps.x, psrc.h / ps.y));
        gl_use_material(&mat);
        draw_texture_ex(fog, dest.x, dest.y, WHITE, DrawTextureParams { dest_size: Some(dest.size()), source: Some(tiles), ..Default::default() });
        gl_use_default_material();
    }
}

/// A place named on the map screen: its label, where the label belongs and the side it tries
/// first (screen), where its flag or arrow stands, the box over which the pointer shows it,
/// whether it is a quest's (red), an arrow out of the map.
struct Name {
    text: String,
    at: Vec2,
    mark: Vec2,
    first: Side,
    hover: Rect,
    red: bool,
    arrow: Option<Vec2>,
}

impl Game {
    /// The map screen's picture on parchment: made again, all at once, when the screen opens,
    /// the zoom changes or the map is another.
    pub(super) fn prepare_ink_screen(&mut self, look: &MapPics) {
        let zoom = self.worldmap.zoom;
        let stale = self.worldmap.redraw || self.worldmap.ink_screen.as_ref().is_none_or(|p| p.map != self.loaded.map.name || p.shown != zoom);
        if !stale {
            return;
        }
        let t = crate::perf::span("map_ink_screen");
        self.worldmap.ink_screen = None;
        if let Some(mut pic) = self.begin_ink_picture(zoom, false) {
            while !self.ink_picture_step(&mut pic, look, u32::MAX, None) {}
            dump(&pic, "screen");
            self.worldmap.ink_screen = Some(pic);
        }
        drop(t);
        self.refresh_fog();
        self.worldmap.redraw = false;
    }

    /// The minimap's picture on parchment for the minimap the HUD shows: made a few bands a frame
    /// (it shows once whole).
    pub(super) fn prepare_ink_minimap(&mut self, look: &MapPics) {
        let Some((side, tiles)) = self.minimap_element() else { return };
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let (zoom, _) = mapdraw::minimap_view(side, tiles, self.player.pos / self.ts(), mw, mh, true);
        let name = self.loaded.map.name.clone();
        if self.worldmap.ink_mini.as_ref().is_some_and(|p| p.map == name && p.shown == zoom) {
            return;
        }
        let mut pic = match self.worldmap.ink_drawing.take() {
            Some(p) if p.map == name && p.shown == zoom => p,
            _ => {
                // (What was made of it beside the frame, being made still: none begun yet.)
                let pre = match self.minimap_pre(&name, zoom) {
                    super::minipre::Got::Waiting => return,
                    super::minipre::Got::Made(pre) => Some(pre),
                    super::minipre::Got::None => None,
                };
                let _t = crate::perf::span("minimap_begin");
                match self.begin_ink_picture_with(zoom, true, pre) {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        // The bands round the hero first: the minimap shows as soon as those it shows are whole.
        let t = crate::perf::span("minimap_bands");
        let whole = self.ink_picture_step(&mut pic, look, super::worldmap::PICTURE_BANDS_A_FRAME, Some(self.player.pos.y / self.ts()));
        drop(t);
        if !pic.said_shown && (whole || self.minimap_covered(&pic)) {
            pic.said_shown = true;
            crate::perf::step("map", "minimap_shown", 0.0, &format!("map={} frames={}", pic.map, pic.frames));
        }
        if whole {
            crate::perf::step("map", "minimap_whole", 0.0, &format!("map={} frames={} bands={}", pic.map, pic.frames, pic.rows));
            dump(&pic, "minimap");
            self.worldmap.ink_mini = Some(pic);
            self.worldmap.ink_drawing = None;
            self.worldmap.fog_at = 0.0;
        } else {
            self.worldmap.ink_drawing = Some(pic);
        }
    }

    /// For tests (`tests/play/minimap.rs`): the HUD minimap's picture of the current map made
    /// whole, `steps` bands at a time, those nearest tile row `near` first (None: from the top),
    /// with what is made of it beside the frame (`beside`, waited for) or without; read back.
    /// `near` = `Some(f32::NAN)`: drawn as before 0.42 (the reference), from the top, a band's
    /// paper and ground and then the things of the band above, nothing clipped. Call it inside a
    /// frame.
    #[doc(hidden)]
    pub fn minimap_picture_made(&mut self, near: Option<f32>, steps: u32, beside: bool) -> Option<Image> {
        let (side, tiles) = self.minimap_element()?;
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let (zoom, _) = mapdraw::minimap_view(side, tiles, self.player.pos / self.ts(), mw, mh, true);
        let pre = if beside {
            let map = std::mem::replace(&mut self.loaded.map, crate::map::Map::new("", 1, 1));
            self.start_minimap_pre(&map);
            self.loaded.map = map;
            let name = self.loaded.map.name.clone();
            loop {
                match self.minimap_pre(&name, zoom) {
                    super::minipre::Got::Waiting => std::thread::yield_now(),
                    super::minipre::Got::Made(pre) => break Some(pre),
                    super::minipre::Got::None => return None,
                }
            }
        } else {
            None
        };
        let mut pic = self.begin_ink_picture_with(zoom, true, pre)?;
        let look = look();
        if near.is_some_and(f32::is_nan) {
            self.ink_picture_plainly(&mut pic, &look);
        } else {
            while !self.ink_picture_step(&mut pic, &look, steps, near) {}
        }
        Some(pic.rt.texture.get_texture_data())
    }

    /// The picture drawn as before 0.42 (for the test above).
    fn ink_picture_plainly(&mut self, pic: &mut InkPicture, look: &MapPics) {
        let ts = self.ts();
        let m = &self.loaded.map;
        let world = vec2(m.width.max(1) as f32 * ts, m.height.max(1) as f32 * ts);
        let inks = inks(look);
        let span = crate::map::CHUNK_SIZE as f32 * ts;
        let u = ts / pic.shown;
        let (sym_tex, sym_rects) = symbols(look, inks);
        let k_tex = mapdraw::texels_per_tile(pic.ppt / SUPERSAMPLE);
        set_camera(&Camera2D { target: world / 2.0, zoom: vec2(2.0 / world.x, 2.0 / world.y), render_target: Some(pic.rt.clone()), ..Default::default() });
        clear_background(inks.paper);
        let rows = pic.rows;
        for k in 0..=rows {
            if k < rows {
                let (band, tiles) = band_of(k, world, ts);
                draw_paper(look, band, Vec2::ZERO, paper_repeat(look) * u);
                self.draw_ink_ground(pic, band, tiles, k as usize, inks, k_tex);
            }
            if k >= 1 {
                let from = if k == 1 { 0 } else { pic.things.partition_point(|t| t.feet_y() < (k - 1) as f32 * span) };
                let to = if k == rows { pic.things.len() } else { pic.things.partition_point(|t| t.feet_y() < k as f32 * span) };
                for n in from..to.max(from) {
                    draw_thing(&pic.things[n], pic.wall_edges.get(n).copied().unwrap_or([true; 4]), inks, &sym_tex, &sym_rects, u, ts, pic.mini);
                }
            }
        }
        set_default_camera();
    }

    /// For `status`: `shown`, `hidden` (by its flag: the minimap plugin's key, N) or `none` (the
    /// HUD has no minimap).
    pub(super) fn minimap_status(&self) -> &'static str {
        let any = self.plugin_hud.values().chain(self.world.hud.values()).any(|e| matches!(e.kind, crate::script_ui::HudKind::Minimap { .. }));
        match (any, self.minimap_element()) {
            (false, _) => "none",
            (true, None) => "hidden",
            (true, Some(_)) => "shown",
        }
    }

    /// Whether the bands of `pic` the minimap shows now (round the hero) are whole.
    fn minimap_covered(&self, pic: &InkPicture) -> bool {
        let Some((side, tiles)) = self.minimap_element() else { return pic.done() };
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let (zoom, o) = mapdraw::minimap_view(side, tiles, self.player.pos / self.ts(), mw, mh, true);
        pic.shows(o.y, o.y + side / zoom)
    }

    /// The first minimap the HUD shows: its side in pixels and the tiles it shows across.
    pub(super) fn minimap_element(&self) -> Option<(f32, f32)> {
        self.plugin_hud.values().chain(self.world.hud.values()).filter(|e| !self.hud_hidden(e)).find_map(|e| match e.kind {
            crate::script_ui::HudKind::Minimap { tiles } => Some((if e.size > 0.0 { e.size } else { super::script_hud::MINIMAP_SIZE }, tiles)),
            _ => None,
        })
    }

    /// A minimap on parchment: `r` on the screen showing `tiles` across (a small map whole), in
    /// a frame of paper with a double rule, the quests' flags and the player's pin.
    pub(super) fn draw_ink_minimap(&self, look: &MapPics, r: Rect, tiles: f32) {
        // (The picture being made once the bands it shows here are whole.)
        let name = &self.loaded.map.name;
        let pic = self.worldmap.ink_mini.as_ref().filter(|p| p.map == *name).or_else(|| self.worldmap.ink_drawing.as_ref().filter(|p| p.map == *name && self.minimap_covered(p)));
        let Some(pic) = pic else { return };
        let inks = inks(look);
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let ts = self.ts();
        let (zoom, o) = mapdraw::minimap_view(r.w, tiles, self.player.pos / ts, mw, mh, true);
        let to_screen = |t: Vec2| mapdraw::tile_to_view(t, r.point(), o, zoom);
        let pad = 7.0;
        let outer = Rect::new(r.x - pad, r.y - pad, r.w + 2.0 * pad, r.h + 2.0 * pad);
        draw_rectangle(outer.x + 2.0, outer.y + 3.0, outer.w, outer.h, Color::new(0.0, 0.0, 0.0, 0.35));
        let origin = to_screen(Vec2::ZERO);
        draw_paper(look, outer, origin, paper_repeat(look));
        let full = Rect::new(origin.x, origin.y, mw * zoom, mh * zoom);
        if let Some(vis) = full.intersect(r) {
            let k = pic.ppt / zoom;
            let src = Rect::new((vis.x - origin.x) * k, (vis.y - origin.y) * k, vis.w * k, vis.h * k);
            draw_texture_ex(&pic.rt.texture, vis.x, vis.y, WHITE, DrawTextureParams { dest_size: Some(vis.size()), source: Some(src), ..Default::default() });
            let tiles = Rect::new((vis.x - origin.x) / zoom, (vis.y - origin.y) / zoom, vis.w / zoom, vis.h / zoom);
            self.draw_ink_fog(look, vis, tiles, zoom);
        }
        if self.settings.quest_markers {
            for mk in self.quest_markers() {
                let p = to_screen(mk.pos / ts);
                if r.contains(p) {
                    flag(p, 11.0, inks.red, inks.ink);
                }
            }
        }
        let pp = to_screen(self.player.pos / ts);
        if r.contains(pp) {
            pin(pp, 5.5, inks.red, inks.paper);
        }
        draw_rectangle_lines(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 1.4, inks.ink);
        draw_rectangle_lines(outer.x + 2.5, outer.y + 2.5, outer.w - 5.0, outer.h - 5.0, 0.8, inks.ink);
        worn_edge(outer, inks, 5.0);
    }

    /// The map screen's view on parchment: the sheet, the map with its rule, the fog, the names
    /// of places (placed apart; a hovered one always shows), the quests' flags, the player's pin,
    /// the title's cartouche and the compass.
    pub(super) fn draw_ink_view(&self, look: &MapPics, v: Rect, mouse: Vec2) {
        let inks = inks(look);
        let ts = self.ts();
        let (mw, mh) = (self.loaded.map.width as f32, self.loaded.map.height as f32);
        let zoom = self.worldmap.zoom;
        let origin = self.map_to_screen(Vec2::ZERO);
        draw_paper(look, v, origin, paper_repeat(look));
        let full = Rect::new(origin.x, origin.y, mw * zoom, mh * zoom);
        if let (Some(pic), Some(vis)) = (self.worldmap.ink_screen.as_ref().filter(|p| p.map == self.loaded.map.name), full.intersect(v)) {
            let k = pic.ppt / zoom;
            let src = Rect::new((vis.x - origin.x) * k, (vis.y - origin.y) * k, vis.w * k, vis.h * k);
            draw_texture_ex(&pic.rt.texture, vis.x, vis.y, WHITE, DrawTextureParams { dest_size: Some(vis.size()), source: Some(src), ..Default::default() });
            let tiles = Rect::new((vis.x - origin.x) / zoom, (vis.y - origin.y) / zoom, vis.w / zoom, vis.h / zoom);
            self.draw_ink_fog(look, vis, tiles, zoom);
        }
        // The rule round the map, where all of it shows.
        let ruled = Rect::new(full.x - 8.0, full.y - 8.0, full.w + 16.0, full.h + 16.0);
        if v.contains(ruled.point()) && v.contains(ruled.point() + ruled.size()) {
            neatline(full, inks);
        }

        // The cartouche and the compass first: names keep off them, off the buildings' roofs
        // and off the player's pin.
        let title = self.map_title(&self.loaded.map.name);
        let cart = cartouche(vec2(v.x + 14.0, v.y + 14.0), &title, 30.0, (v.w * 0.45).max(160.0), inks);
        let cr = 46.0;
        let cc = vec2(v.right() - cr - 22.0, v.bottom() - cr - 20.0);
        compass(cc, cr, inks);
        let mut blocked = vec![[cart.x, cart.y, cart.w, cart.h], [cc.x - cr, cc.y - cr - 22.0, 2.0 * cr, 2.0 * cr + 22.0]];
        // The key of what the map shows, under the cartouche where it fits.
        let key = self.draw_map_key(look, inks, vec2(cart.x, cart.bottom() + 12.0), v);
        *self.worldmap.key_drawn.borrow_mut() = key.as_ref().map_or(Vec::new(), |(_, rows)| rows.iter().map(|r| r.id()).collect());
        if let Some((k, _)) = key {
            blocked.push([k.x, k.y, k.w, k.h]);
        }
        let pp = self.map_to_screen(self.player.pos / ts);
        blocked.push([pp.x - 7.0, pp.y - 20.0, 14.0, 22.0]);
        let things = self.worldmap.ink_screen.as_ref().map(|p| p.things.as_slice()).unwrap_or(&[]);
        let footprint = |t: &Thing| {
            let [x, y, w, h] = t.rect;
            let a = self.map_to_screen(vec2(x, y) / ts);
            Rect::new(a.x, a.y, w / ts * zoom, h / ts * zoom)
        };
        blocked.extend(things.iter().filter(|t| t.sym == MapSymbol::Building).map(|t| {
            let r = footprint(t);
            [r.x, r.y, r.w, r.h]
        }));

        // The names: quests first (red), then the buildings and ways one goes to.
        let mut names: Vec<Name> = Vec::new();
        if self.settings.quest_markers {
            for mk in self.quest_markers() {
                let p = self.map_to_screen(mk.pos / ts);
                if !v.contains(p) {
                    continue;
                }
                let text: String = crate::lang::tr_ui(&mk.title).chars().take(32).collect();
                names.push(Name { text, at: p + vec2(8.0, -13.0), mark: p, first: Side::Right, hover: Rect::new(p.x - 8.0, p.y - 22.0, 22.0, 24.0), red: true, arrow: None });
            }
        }
        for (r, target, c) in self.map_exits().into_iter().filter_map(|(r, t)| Some((r, t, self.explored_center(r)?))) {
            let wc = c * ts;
            // A door into a building: the building's name under it; another way out: "to …".
            let house = things.iter().filter(|t| t.sym == MapSymbol::Building).find(|t| {
                let [x, y, w, h] = t.rect;
                wc.x >= x - 0.3 * ts && wc.x <= x + w + 0.3 * ts && wc.y >= y - 0.3 * ts && wc.y <= y + h + 0.7 * ts
            });
            let title = self.map_title(&target);
            let p = self.map_to_screen(c);
            // Ways over the map's edge get an arrow pointing out, their name outside the map's rule.
            let edge = if r.x <= 0.01 {
                Some((vec2(-1.0, 0.0), Side::Left, vec2(full.x - 22.0, p.y)))
            } else if r.x + r.w >= mw - 0.01 {
                Some((vec2(1.0, 0.0), Side::Right, vec2(full.right() + 22.0, p.y)))
            } else if r.y <= 0.01 {
                Some((vec2(0.0, -1.0), Side::Above, vec2(p.x, full.y - 22.0)))
            } else if r.y + r.h >= mh - 0.01 {
                Some((vec2(0.0, 1.0), Side::Below, vec2(p.x, full.bottom() + 22.0)))
            } else {
                None
            };
            let to = || crate::lang::tr_ui(&format!("to {title}")).to_string();
            let name = match (house, edge) {
                (Some(t), _) => {
                    let f = footprint(t);
                    Name { text: title.clone(), at: vec2(f.x + f.w / 2.0, f.bottom()), mark: p, first: Side::Below, hover: f, red: false, arrow: None }
                }
                (None, Some((d, first, at))) => Name { text: to(), at, mark: p, first, hover: Rect::new(p.x - 12.0, p.y - 12.0, 24.0, 24.0), red: false, arrow: Some(d) },
                (None, None) => Name { text: to(), at: p, mark: p, first: Side::Below, hover: Rect::new(p.x - 10.0, p.y - 10.0, 20.0, 20.0), red: false, arrow: None },
            };
            // (Two doors of one house into the same map: one name.)
            if !v.contains(name.mark) || names.iter().any(|n| n.text == name.text && n.at.distance(name.at) < 3.0 * zoom) {
                continue;
            }
            names.push(name);
        }
        let s_name = mapdraw::label_size(zoom);
        let size = |red: bool| if red { s_name - 1.0 } else { s_name };
        let labels: Vec<mapdraw::Label> = names.iter().map(|n| mapdraw::Label { at: n.at, size: vec2(letter_width(&n.text, size(n.red)) + 4.0, size(n.red) + 2.0), first: n.first }).collect();
        let placed = mapdraw::place_labels(&labels, [v.x + 2.0, v.y + 2.0, v.w - 4.0, v.h - 4.0], &blocked);
        // Flags and arrows under the names.
        for n in &names {
            if n.red {
                flag(n.mark, 18.0, inks.red, inks.ink);
            }
            if let Some(d) = n.arrow {
                let tip = n.mark + d * 16.0;
                let tail = n.mark - d * 2.0;
                let side = vec2(-d.y, d.x) * 5.0;
                draw_line(tail.x, tail.y, tip.x - d.x * 6.0, tip.y - d.y * 6.0, 1.6, inks.ink);
                draw_triangle(tip, tip - d * 8.0 + side, tip - d * 8.0 - side, inks.ink);
            }
        }
        let hovered = names.iter().position(|n| n.hover.contains(mouse) && v.contains(mouse));
        for (k, (n, p)) in names.iter().zip(&placed).enumerate() {
            let s = size(n.red);
            let col = if n.red { inks.red } else { inks.ink };
            let rect = match p {
                Some(p) => p.rect,
                // Dropped for want of room: shown only under the pointer.
                None if hovered == Some(k) => [n.at.x - labels[k].size.x / 2.0, n.at.y + 4.0, labels[k].size.x, labels[k].size.y],
                None => continue,
            };
            if p.is_some_and(|p| p.leader) {
                let c = vec2(rect[0] + rect[2] / 2.0, if rect[1] > n.at.y { rect[1] } else { rect[1] + rect[3] });
                draw_line(n.at.x, n.at.y, c.x, c.y, 0.8, with_alpha(col, 0.7));
            }
            if hovered == Some(k) {
                draw_rectangle(rect[0] - 2.0, rect[1] - 1.0, rect[2] + 4.0, rect[3] + 2.0, with_alpha(inks.paper, 0.9));
            }
            letter(&n.text, rect[0] + 2.0, rect[1] + s * 0.85, s, col, inks.paper);
        }
        // The player: a red pin on the spot, or an arrow at the view's edge pointing there.
        if v.contains(pp) {
            pin(pp, 7.0, inks.red, inks.paper);
        } else {
            let c = v.center();
            let dir = (pp - c).normalize_or_zero();
            let t = ((v.w / 2.0 - 14.0) / dir.x.abs().max(1e-3)).min((v.h / 2.0 - 14.0) / dir.y.abs().max(1e-3));
            let tip = c + dir * t;
            let n = vec2(-dir.y, dir.x);
            draw_triangle(tip, tip - dir * 14.0 + n * 8.0, tip - dir * 14.0 - n * 8.0, inks.red);
        }
        worn_edge(v, inks, 22.0);
    }
}

/// A row of the map screen's key: a symbol drawn on the map, the player's pin, a quest's flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum KeyRow {
    Symbol(MapSymbol),
    You,
    Quest,
}

impl KeyRow {
    /// Its words in the key (English: the language files translate them).
    fn words(self) -> &'static str {
        match self {
            KeyRow::You => "You",
            KeyRow::Quest => "Quest",
            KeyRow::Symbol(s) => match s {
                MapSymbol::Tree => "Tree",
                MapSymbol::Conifer => "Conifer",
                MapSymbol::Bush => "Bush",
                MapSymbol::Rock => "Rock",
                MapSymbol::Well => "Well",
                MapSymbol::Sign => "Signpost",
                MapSymbol::Landmark => "Landmark",
                MapSymbol::Grave => "Grave",
                MapSymbol::Tower => "Tower",
                MapSymbol::Windmill => "Windmill",
                MapSymbol::Campfire => "Campfire",
                MapSymbol::Stall => "Market stall",
                MapSymbol::Cave => "Cave",
                _ => "",
            },
        }
    }

    /// Its name in `status` (`tree`, `stall`, `you`, `quest`).
    fn id(self) -> String {
        match self {
            KeyRow::You => "you".into(),
            KeyRow::Quest => "quest".into(),
            KeyRow::Symbol(s) => format!("{s:?}").to_lowercase(),
        }
    }
}

impl Game {
    /// The map screen's key: the symbols drawn as pictures on this map where it is explored (in
    /// the symbol picture's order), the player's pin, and a quest's flag when one shows here.
    pub(super) fn map_key(&self) -> Vec<KeyRow> {
        let things = self.worldmap.ink_screen.as_ref().filter(|p| p.map == self.loaded.map.name).map(|p| p.things.as_slice()).unwrap_or(&[]);
        let ts = self.ts();
        let explored = self.world.explored.get(&self.loaded.map.name);
        let seen = |t: &Thing| {
            let [x, y, w, h] = t.rect;
            let (tx, ty) = (((x + w / 2.0) / ts).floor() as i32, ((y + h / 2.0) / ts).floor() as i32);
            !self.loaded.map.fog || explored.is_some_and(|e| e.get(tx, ty))
        };
        let mut rows: Vec<KeyRow> = MapSymbol::PICTURES.iter().filter(|s| things.iter().any(|t| t.sym == **s && seen(t))).map(|s| KeyRow::Symbol(*s)).collect();
        rows.push(KeyRow::You);
        if self.settings.quest_markers && !self.quest_markers().is_empty() {
            rows.push(KeyRow::Quest);
        }
        rows
    }

    /// Draws the map screen's key with its top left at `at` in view `v`: a framed list of the
    /// symbols on this map, the player's pin and a quest's flag, in columns when it is long. Left
    /// out where it would crowd the map: a view too low or too narrow for it, or a map without
    /// symbols. Returns where it is and its rows.
    fn draw_map_key(&self, look: &MapPics, inks: Inks, at: Vec2, v: Rect) -> Option<(Rect, Vec<KeyRow>)> {
        let rows = self.map_key();
        if !rows.iter().any(|r| matches!(r, KeyRow::Symbol(_))) {
            return None;
        }
        let (size, row_h, icon) = (15.0, 25.0, 24.0);
        let title = crate::lang::tr_ui("Legend").into_owned();
        let words: Vec<String> = rows.iter().map(|r| crate::lang::tr_ui(r.words()).into_owned()).collect();
        let col_w = words.iter().map(|w| letter_width(w, size)).fold(0.0, f32::max) + icon + 18.0;
        let per_col = ((v.bottom() - at.y - 24.0 - 34.0) / row_h).floor().max(0.0) as usize;
        if per_col < 3 {
            return None;
        }
        let cols = rows.len().div_ceil(per_col);
        let per_col = rows.len().div_ceil(cols);
        let w = (cols as f32 * col_w + 12.0).max(letter_width(&title, size + 2.0) + 24.0);
        let r = Rect::new(at.x, at.y, w, 34.0 + per_col as f32 * row_h + 6.0);
        // (Beside the map, not over the middle of the view.)
        if cols > 3 || r.right() > v.x + v.w * 0.4 {
            return None;
        }
        let (ink, paper) = (inks.ink, inks.paper);
        draw_rectangle(r.x, r.y, r.w, r.h, with_alpha(paper, 0.92));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.4, ink);
        draw_rectangle_lines(r.x + 3.5, r.y + 3.5, r.w - 7.0, r.h - 7.0, 0.8, ink);
        letter(&title, r.x + (r.w - letter_width(&title, size + 2.0)) / 2.0, r.y + 24.0, size + 2.0, ink, paper);
        let (tex, frames) = symbols(look, inks);
        for (k, (row, word)) in rows.iter().zip(&words).enumerate() {
            let x = r.x + 10.0 + (k / per_col) as f32 * col_w;
            let y = r.y + 32.0 + (k % per_col) as f32 * row_h;
            let mid = vec2(x + icon / 2.0, y + row_h / 2.0);
            match row {
                KeyRow::Symbol(s) => {
                    if let Some(src) = s.frame().and_then(|f| frames.get(f as usize)) {
                        draw_texture_ex(&tex, mid.x - icon / 2.0, mid.y - icon / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(icon, icon)), source: Some(*src), ..Default::default() });
                    }
                }
                KeyRow::You => pin(mid + vec2(0.0, icon * 0.45), 3.6, inks.red, paper),
                KeyRow::Quest => flag(mid + vec2(-icon * 0.15, icon * 0.45), 15.0, inks.red, ink),
            }
            letter(word, x + icon + 6.0, y + row_h / 2.0 + size * 0.35, size, ink, paper);
        }
        Some((r, rows))
    }
}

/// Draws a prop's symbol into the picture (world pixels; `u` world pixels per shown pixel).
#[allow(clippy::too_many_arguments)]
fn draw_thing(t: &Thing, edges: [bool; 4], inks: Inks, sym_tex: &Texture2D, sym_rects: &[Rect], u: f32, ts: f32, mini: bool) {
    let [x, y, w, h] = t.rect;
    let (ink, paper) = (inks.ink, inks.paper);
    let lw = |px: f32| (px * u).max(0.5);
    let small = w.max(h) < 0.8 * ts;
    // A round building: its ellipse, the roof's point in the middle (a tower's symbol where the
    // map's symbol picture has one).
    let round_one = || {
        let c = vec2(x + w / 2.0, y + h / 2.0);
        draw_ellipse(c.x, c.y, w / 2.0, h / 2.0, 0.0, paper);
        draw_ellipse_lines(c.x, c.y, w / 2.0, h / 2.0, 0.0, lw(if mini { 1.4 } else { 1.6 }), ink);
        if !mini {
            draw_circle(c.x, c.y, lw(1.4), ink);
        }
    };
    let pictured = |s: MapSymbol| s.frame().and_then(|f| sym_rects.get(f as usize)).is_some_and(|r| r.w > 0.0);
    match t.sym {
        MapSymbol::Building | MapSymbol::Tower if t.round && !(t.sym == MapSymbol::Tower && pictured(MapSymbol::Tower)) => round_one(),
        MapSymbol::Building => {
            draw_rectangle(x, y, w, h, paper);
            if !mini {
                // The roof: the ridge along its length, the south (or east) slope hatched.
                let step = 2.8 * u;
                if t.ridge_ew {
                    let cy = y + h / 2.0;
                    draw_line(x, cy, x + w, cy, lw(0.9), ink);
                    let mut lx = x + step;
                    while lx < x + w - step * 0.5 {
                        draw_line(lx, cy, lx, y + h, lw(0.7), with_alpha(ink, 0.8));
                        lx += step;
                    }
                } else {
                    let cx = x + w / 2.0;
                    draw_line(cx, y, cx, y + h, lw(0.9), ink);
                    let mut ly = y + step;
                    while ly < y + h - step * 0.5 {
                        draw_line(cx, ly, x + w, ly, lw(0.7), with_alpha(ink, 0.8));
                        ly += step;
                    }
                }
            }
            draw_rectangle_lines(x, y, w, h, lw(if mini { 1.4 } else { 1.6 }), ink);
        }
        MapSymbol::Wall => {
            let thin = w.min(h) < 14.0;
            if thin || mini {
                draw_rectangle(x, y, w, h, with_alpha(ink, if thin { 0.9 } else { 0.55 }));
            } else {
                draw_rectangle(x, y, w, h, paper);
                // Hatched, clipped to the piece.
                let step = 3.0 * u;
                let mut d = -h;
                while d < w {
                    let (a0, a1) = (d.max(0.0), (d + h).min(w));
                    if a1 > a0 {
                        draw_line(x + a0, y + h - (a0 - d), x + a1, y + h - (a1 - d), lw(0.7), with_alpha(ink, 0.75));
                    }
                    d += step;
                }
                let t2 = lw(1.3);
                let [top, right, bottom, left] = edges;
                if top {
                    draw_line(x, y, x + w, y, t2, ink);
                }
                if bottom {
                    draw_line(x, y + h, x + w, y + h, t2, ink);
                }
                if left {
                    draw_line(x, y, x, y + h, t2, ink);
                }
                if right {
                    draw_line(x + w, y, x + w, y + h, t2, ink);
                }
            }
        }
        MapSymbol::Fence => {
            let c = vec2(x + w / 2.0, y + h / 2.0);
            let (a, b) = if w >= h { (vec2(x, c.y), vec2(x + w, c.y)) } else { (vec2(c.x, y), vec2(c.x, y + h)) };
            draw_line(a.x, a.y, b.x, b.y, lw(if mini { 1.2 } else { 1.0 }), ink);
            if !mini {
                let p = lw(1.6);
                for e in [a, b] {
                    draw_rectangle(e.x - p, e.y - p, 2.0 * p, 2.0 * p, ink);
                }
            }
        }
        MapSymbol::Furniture => {
            if mini && small {
                return;
            }
            draw_rectangle(x, y, w, h, paper);
            draw_rectangle_lines(x, y, w, h, lw(0.8), ink);
        }
        MapSymbol::Door => {
            // A gap in the wall, the leaf and its swing.
            draw_rectangle(x - 1.0, y - 1.0, w + 2.0, h + 2.0, paper);
            if !mini {
                let r = w.max(h);
                let (hinge, leaf_end, start) = if w >= h { (vec2(x, y + h), vec2(x, y + h + r), 0.0) } else { (vec2(x + w, y), vec2(x + w + r, y), 270.0) };
                draw_line(hinge.x, hinge.y, leaf_end.x, leaf_end.y, lw(0.8), ink);
                draw_arc(hinge.x, hinge.y, 24, r, start, lw(0.6), 90.0, with_alpha(ink, 0.7));
            }
        }
        MapSymbol::Bridge => {
            draw_rectangle(x, y, w, h, paper);
            let step = 3.0 * u;
            if w >= h {
                let mut lx = x + step;
                while lx < x + w {
                    draw_line(lx, y, lx, y + h, lw(0.6), with_alpha(ink, 0.7));
                    lx += step;
                }
            } else {
                let mut ly = y + step;
                while ly < y + h {
                    draw_line(x, ly, x + w, ly, lw(0.6), with_alpha(ink, 0.7));
                    ly += step;
                }
            }
            draw_rectangle_lines(x, y, w, h, lw(1.2), ink);
        }
        MapSymbol::Ship => {
            // A hull from above: a square stern, straight sides, a pointed bow (east when facing
            // south, turned with the prop: [`crate::decor::turn_facing`]), planks along it.
            let c = vec2(x + w / 2.0, y + h / 2.0);
            let along = [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)][(t.turn & 3) as usize];
            let across = vec2(-along.y, along.x);
            let (half_l, half_b) = if along.x != 0.0 { (w / 2.0, h / 2.0) } else { (h / 2.0, w / 2.0) };
            // (u from the stern, -1, to the bow, 1; the side's half breadth there, 0 to 1.)
            let side = |u: f32| if u < -0.85 { 0.8 + 0.2 * (u + 1.0) / 0.15 } else if u <= 0.25 { 1.0 } else { (1.0 - ((u - 0.25) / 0.75).powf(1.6)).max(0.0) };
            let at = |u: f32, s: f32| c + along * (u * half_l) + across * (s * half_b);
            let us: Vec<f32> = [-1.0, -0.85, 0.25].into_iter().chain((1..=8).map(|k| 0.25 + 0.75 * k as f32 / 8.0)).collect();
            let mut hull: Vec<Vec2> = us.iter().map(|&u| at(u, side(u))).collect();
            hull.extend(us.iter().rev().skip(1).map(|&u| at(u, -side(u))));
            for k in 0..hull.len() {
                draw_triangle(c, hull[k], hull[(k + 1) % hull.len()], paper);
            }
            if !mini {
                for s in [-0.4, 0.0, 0.4] {
                    let (a, b) = (at(-0.92, s), at(0.6, s));
                    draw_line(a.x, a.y, b.x, b.y, lw(0.6), with_alpha(ink, 0.7));
                }
            }
            for k in 0..hull.len() {
                let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
                draw_line(a.x, a.y, b.x, b.y, lw(if mini { 1.4 } else { 1.2 }), ink);
            }
        }
        s => {
            let Some(f) = s.frame() else { return };
            let Some(src) = sym_rects.get(f as usize).filter(|r| r.w > 0.0) else { return };
            // Size in tiles: trees as their crowns, small things a little larger than true.
            let wt = w / ts;
            let size = match s {
                MapSymbol::Tree => (wt * 2.8).max(1.45),
                MapSymbol::Conifer => (wt * 2.2).max(1.2),
                MapSymbol::Bush => (wt * 1.2).clamp(0.6, 1.2),
                MapSymbol::Rock => (wt * 1.1).clamp(0.5, 2.5),
                MapSymbol::Well => 1.0,
                MapSymbol::Sign => 0.7,
                MapSymbol::Landmark => (wt * 1.1).clamp(1.0, 2.0),
                MapSymbol::Grave => 0.45,
                MapSymbol::Tower => (wt * 1.1).max(1.0),
                MapSymbol::Windmill => (wt * 1.3).max(1.6),
                MapSymbol::Campfire => 0.65,
                MapSymbol::Stall => (wt * 1.05).max(0.9),
                MapSymbol::Cave => (wt * 1.0).max(1.2),
                _ => 1.0,
            };
            if mini && (matches!(s, MapSymbol::Sign | MapSymbol::Grave | MapSymbol::Campfire) || (s == MapSymbol::Rock && size < 0.8)) {
                return;
            }
            // (Never smaller than a few shown pixels.)
            // (Small things a little larger on a small map; never smaller than a few shown pixels.)
            let least = if s == MapSymbol::Grave { 6.0 } else if mini { 7.0 } else { 9.0 };
            let side = (size * ts * if mini { 1.35 } else { 1.0 }).max(least * u);
            let c = vec2(x + w / 2.0, y + h / 2.0);
            draw_texture_ex(sym_tex, c.x - side / 2.0, c.y - side / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(side, side)), source: Some(*src), ..Default::default() });
        }
    }
}

/// Text in the map's lettering, at whole pixels, with a halo of paper round it so it reads over
/// the lines under it; returns its width.
pub(super) fn letter(text: &str, x: f32, y: f32, size: f32, color: Color, halo: Color) -> f32 {
    let _font = role(Role::Map);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] {
        draw_plain(text, x + dx, y + dy, size, halo);
    }
    draw_plain(text, x, y, size, color).width
}

/// The width of `text` in the map's lettering.
pub(super) fn letter_width(text: &str, size: f32) -> f32 {
    let _font = role(Role::Map);
    measure_plain(text, size).width
}

/// The player's mark: a red pin whose point is at `p`, `r` its head's radius.
pub(super) fn pin(p: Vec2, r: f32, red: Color, paper: Color) {
    let head = p - vec2(0.0, r * 2.3);
    draw_triangle(p, head + vec2(-r * 0.8, r * 0.55), head + vec2(r * 0.8, r * 0.55), red);
    draw_circle(head.x, head.y, r, red);
    draw_circle(head.x, head.y, r * 0.45, paper);
    draw_circle(head.x, head.y, r * 0.2, red);
}

/// A quest's mark: a red flag on a staff whose foot is at `p`, `h` high.
pub(super) fn flag(p: Vec2, h: f32, red: Color, ink: Color) {
    draw_line(p.x, p.y, p.x, p.y - h, (h / 10.0).max(1.2), ink);
    draw_triangle(vec2(p.x, p.y - h), vec2(p.x + h * 0.6, p.y - h * 0.8), vec2(p.x, p.y - h * 0.58), red);
    draw_circle(p.x, p.y, (h / 9.0).max(1.5), ink);
}

/// A compass rose at `c`, `r` its radius, with the north letter in the map's lettering.
pub(super) fn compass(c: Vec2, r: f32, inks: Inks) {
    let (ink, paper) = (inks.ink, inks.paper);
    draw_circle(c.x, c.y, r * 0.62, with_alpha(paper, 0.85));
    draw_circle_lines(c.x, c.y, r * 0.62, 1.2, ink);
    draw_circle_lines(c.x, c.y, r * 0.55, 0.8, ink);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
        let long = k % 2 == 0;
        let len = if long { r } else { r * 0.55 };
        let tip = c + vec2(a.cos(), a.sin()) * len;
        let side = vec2(-a.sin(), a.cos()) * if long { r * 0.13 } else { r * 0.09 };
        // Half dark, half light: the drawn look of a rose.
        draw_triangle(c, tip, c + side, ink);
        draw_triangle(c, tip, c - side, paper);
        draw_line(c.x - side.x, c.y - side.y, tip.x, tip.y, 1.0, ink);
        draw_line(c.x + side.x, c.y + side.y, tip.x, tip.y, 1.0, ink);
    }
    draw_circle(c.x, c.y, r * 0.06, ink);
    let n = crate::lang::tr_ui("N").to_string();
    let size = (r * 0.42).round().max(12.0);
    let w = letter_width(&n, size);
    letter(&n, c.x - w / 2.0, c.y - r - size * 0.25, size, ink, paper);
}

/// The title's cartouche: `title` in a double-ruled box with its top-left at `at`; returns its
/// rectangle.
pub(super) fn cartouche(at: Vec2, title: &str, size: f32, max_w: f32, inks: Inks) -> Rect {
    let size = {
        let _font = role(Role::Map);
        super::text::fit_size(title, size, max_w - 32.0, 14.0)
    };
    let tw = letter_width(title, size);
    let r = Rect::new(at.x, at.y, tw + 36.0, size * 1.25 + 18.0);
    draw_rectangle(r.x, r.y, r.w, r.h, with_alpha(inks.paper, 0.92));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.6, inks.ink);
    draw_rectangle_lines(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 8.0, 0.9, inks.ink);
    letter(title, r.x + 18.0, r.y + 9.0 + size * 0.95, size, inks.ink, inks.paper);
    r
}

/// The double rule round a drawn map, and the sheet's darker edge.
pub(super) fn neatline(r: Rect, inks: Inks) {
    // (Whole pixels: a rectangle's lines lie inside it, half their thickness wide, and a line
    // between two rows of pixels would not show at a zoom of quarter pixels.)
    let (x, y, x1, y1) = (r.x.floor(), r.y.floor(), r.right().ceil(), r.bottom().ceil());
    draw_rectangle_lines(x - 4.0, y - 4.0, x1 - x + 8.0, y1 - y + 8.0, 4.0, inks.ink);
    draw_rectangle_lines(x - 8.0, y - 8.0, x1 - x + 16.0, y1 - y + 16.0, 2.0, inks.ink);
}

/// The worn edge of the sheet inside `r`: the ink's colour fading in from every side.
pub(super) fn worn_edge(r: Rect, inks: Inks, depth: f32) {
    let steps = 8;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let a = 0.16 * (1.0 - t) * (1.0 - t);
        let d = depth * t;
        let c = with_alpha(inks.ink, a);
        let band = depth / steps as f32;
        draw_rectangle(r.x + d, r.y + d, r.w - 2.0 * d, band, c);
        draw_rectangle(r.x + d, r.bottom() - d - band, r.w - 2.0 * d, band, c);
        draw_rectangle(r.x + d, r.y + d + band, band, r.h - 2.0 * d - 2.0 * band, c);
        draw_rectangle(r.right() - d - band, r.y + d + band, band, r.h - 2.0 * d - 2.0 * band, c);
    }
}

/// With `RUSTPG_MAP_PICTURES=DIR`: writes a finished picture as `DIR/<map>_<what>.png` (to look
/// at the whole picture, not only what the screen shows).
fn dump(pic: &InkPicture, what: &str) {
    if let Ok(dir) = std::env::var("RUSTPG_MAP_PICTURES") {
        let path = format!("{dir}/{}_{what}.png", pic.map);
        // (Render targets come back upside down.)
        pic.rt.texture.get_texture_data().export_png(&path);
        eprintln!("[map] picture of {} ({what}, {:.1} px a tile) written to {path}", pic.map, pic.ppt);
    }
}

/// The map look installed now (a shorthand).
pub(super) fn look() -> Rc<MapPics> {
    super::skin::map_look()
}
