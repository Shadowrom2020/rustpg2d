//! Water (0.41, *Water: depth, reflection and a free flow*): ground materials with a water look
//! ([`crate::ground::WaterLook`]) are drawn by the scene's shader as water instead of their texture
//! (`render/scene3d.rs`, the ground's `surface`): deep and dark away from the bank and clear over its
//! bed near it, two layers of ripples that drift with the wind or run along a stream (faster in its
//! middle, along its own course), foam at the banks and round what stands in the water, rings where
//! rain falls, the sky of the hour with a glint toward the sun or the moon. What stands in the water
//! fades below its surface. With the player's *Water reflections* on, what stands at or over the
//! water is drawn a second time, mirrored through the water's plane, into a picture of half the
//! screen's size that the water reads at its pixel, broken by the ripples (`scene3d::finish`). The
//! lamps' and fires' streaks on the water are drawn into a picture of their own that is added after
//! the light map ([`super::scene3d::draw_glow`]), so the night doesn't dim them.
//!
//! What the shader knows of a map's water is its [`Field`], made on the CPU when the map is entered
//! and again when its ground or decorations change (the editor's map view too): a texture over the
//! whole map, a texel a ground cell (two or more on maps wider than 1,024 cells), with the distance
//! to the bank, the distance to the bank or to what stands in the water, how fast a stream runs
//! there (of its material's `flow`), the direction along the water, the water's material and the
//! ground seen through it. Piers and bridges ([`crate::ground::MaterialDef::lies_over`]) count as
//! water going on under them.
//!
//! The field, the mirrored picture, the ripples and the foam are four more textures of the scene's
//! extras (`gfx::scene::EXTRAS`; eleven textures in the fragment stage of the sixteen the device
//! offers), every lookup is `textureSampleLevel` or `textureLoad`.

use gfx::prelude::*;

use crate::ground::CELL;
use crate::map::Map;

/// The most texels a side of the field has. No longer a limit of the device (the field is two halves
/// side by side, 2,048 texels wide; any desktop card takes 8,192): the field is made on the main
/// thread whenever the map's water or decorations change, and a texel a cell on the Wilds (4,096
/// cells a side) took 23 times as long as now (8 s in the dev profile instead of 0.35 s; 2,048 a side:
/// 1.4 s, its foam still in steps of 16 px), with a field of 128 MB. A finer field on large maps needs
/// it made beside the game and only where there is water (measured 2026-12-10, `architecture.md` §8).
const FIELD_MAX: u32 = 1024;
/// The bank distances are kept this many pixels below zero too (outside the water), so that the
/// shore is a smooth line between the texels.
const BELOW: f32 = 16.0;
/// How far round a decoration standing in water the water parts (world pixels).
const STANDING: f32 = 5.0;
/// How wide water may be for it to run as a stream (world pixels from the bank to its middle):
/// fully a stream up to the first, still beyond the second.
const STREAM: (f32, f32) = (40.0, 110.0);

/// A map's water field on the card ([`Field::of`]) and what the frame asks of it.
pub struct Field {
    pub texture: Texture2D,
    /// World pixels a texel.
    pub px: f32,
    /// Texels across and down (of one half).
    pub size: Vec2,
    /// Blocks of 8 x 8 texels holding water ([`Field::seen`]), their columns.
    blocks: Vec<bool>,
    block_w: usize,
    /// Which texels hold water (row by row, `size.x` a row).
    wet: Vec<bool>,
}

/// A field's numbers before they go to the card ([`build`]).
#[derive(Clone, Debug, PartialEq)]
pub struct FieldData {
    /// The two halves side by side: (bank distance + [`BELOW`], distance to the bank or what stands
    /// in the water + [`BELOW`], a stream's speed of its material's flow 0..255, 255) and (the
    /// direction along the water x, z as 128 ± 127, the water's material, the ground seen through
    /// it: cell values).
    pub bytes: Vec<u8>,
    pub w: usize,
    pub h: usize,
    pub px: f32,
}

impl FieldData {
    /// Texel (`x`, `y`) of the left half: bank distance and distance to what stands in the water
    /// (world pixels, below zero outside the water), the stream's share of its flow (0..1).
    pub fn at(&self, x: usize, y: usize) -> (f32, f32, f32) {
        let i = (y * 2 * self.w + x) * 4;
        (self.bytes[i] as f32 - BELOW, self.bytes[i + 1] as f32 - BELOW, self.bytes[i + 2] as f32 / 255.0)
    }

    /// Texel (`x`, `y`) of the right half: the direction along the water, the water's material and
    /// the bed's (cell values).
    pub fn dir(&self, x: usize, y: usize) -> (Vec2, u8, u8) {
        let i = (y * 2 * self.w + self.w + x) * 4;
        let d = |b: u8| (b as f32 - 128.0) / 127.0;
        (vec2(d(self.bytes[i]), d(self.bytes[i + 1])), self.bytes[i + 2], self.bytes[i + 3])
    }
}

impl Field {
    /// The field of `data` on the card.
    pub fn upload(data: &FieldData) -> Field {
        let texture = Texture2D::from_rgba8(2 * data.w as u16, data.h as u16, &data.bytes);
        texture.set_filter(FilterMode::Linear);
        let (bw, bh) = (data.w.div_ceil(8), data.h.div_ceil(8));
        let mut blocks = vec![false; bw * bh];
        let mut wet = vec![false; data.w * data.h];
        for y in 0..data.h {
            for x in 0..data.w {
                if data.bytes[(y * 2 * data.w + x) * 4] as f32 > BELOW {
                    blocks[(y / 8) * bw + x / 8] = true;
                    wet[y * data.w + x] = true;
                }
            }
        }
        Field { texture, px: data.px, size: vec2(data.w as f32, data.h as f32), blocks, block_w: bw, wet }
    }

    /// Whether any of its water is in the picture: inside `quad`, the ground the screen shows (its
    /// four corners in turn, world pixels; the isometric screen shows a turned quad, whose bounding
    /// box holds as much again that isn't shown). Exact to a texel.
    pub fn shown(&self, quad: [Vec2; 4]) -> bool {
        let (lo, hi) = quad.iter().fold((quad[0], quad[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        if !self.seen(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)) {
            return false;
        }
        // (Inside when on the same side of every edge, a texel's half diagonal round it.)
        let turn = (quad[1] - quad[0]).perp_dot(quad[2] - quad[1]).signum();
        let margin = self.px * std::f32::consts::FRAC_1_SQRT_2;
        let edges: Vec<(Vec2, Vec2)> = (0..4).map(|i| (quad[i], (quad[(i + 1) % 4] - quad[i]).normalize_or_zero())).collect();
        let inside = |p: Vec2| edges.iter().all(|(a, d)| d.perp_dot(p - *a) * turn >= -margin);
        let w = self.size.x as usize;
        let h = self.wet.len() / w.max(1);
        let x0 = ((lo.x / self.px).floor().max(0.0) as usize).min(w);
        let y0 = ((lo.y / self.px).floor().max(0.0) as usize).min(h);
        let x1 = ((hi.x / self.px).ceil().max(0.0) as usize + 1).min(w);
        let y1 = ((hi.y / self.px).ceil().max(0.0) as usize + 1).min(h);
        for by in (y0 / 8)..y1.div_ceil(8) {
            for bx in (x0 / 8)..x1.div_ceil(8) {
                if !self.blocks[by * self.block_w + bx] {
                    continue;
                }
                for y in (by * 8).max(y0)..(by * 8 + 8).min(y1) {
                    for x in (bx * 8).max(x0)..(bx * 8 + 8).min(x1) {
                        if self.wet[y * w + x] && inside(vec2(x as f32 + 0.5, y as f32 + 0.5) * self.px) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Whether any of its water lies inside `view` (world pixels), a block's width round it.
    pub fn seen(&self, view: Rect) -> bool {
        let b = self.px * 8.0;
        let bh = self.blocks.len() / self.block_w.max(1);
        let x0 = ((view.x / b).floor() - 1.0).max(0.0) as usize;
        let y0 = ((view.y / b).floor() - 1.0).max(0.0) as usize;
        let x1 = (((view.right() / b).ceil() + 1.0).max(0.0) as usize).min(self.block_w);
        let y1 = (((view.bottom() / b).ceil() + 1.0).max(0.0) as usize).min(bh);
        (y0..y1).any(|y| (x0..x1).any(|x| self.blocks[y * self.block_w + x]))
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What [`build`] needs to know of each cell value (1.. = the map's materials, then the beds the
/// renderer added): whether it is water, whether it lies over the water (a deck), and the cell value
/// of the bed its water look names (0: the nearest ground at the bank).
pub struct Kinds {
    pub water: [bool; 256],
    pub deck: [bool; 256],
    pub bed: [u8; 256],
}

/// The water field of `map` ([`FieldData`]), None without water. Decorations standing in the water
/// part it (foam round them, the flow goes past).
pub fn build(map: &Map, kinds: &Kinds) -> Option<FieldData> {
    let g = &map.ground;
    let (gw, gh) = g.size();
    if gw == 0 || gh == 0 {
        return None;
    }
    let f = gw.max(gh).div_ceil(FIELD_MAX).max(1);
    let (w, h) = (gw.div_ceil(f) as usize, gh.div_ceil(f) as usize);
    let px = (CELL * f) as f32;
    let n = w * h;
    let val: Vec<u8> = (0..n).map(|i| g.get(((i % w) as u32 * f + f / 2).min(gw - 1) as i32, ((i / w) as u32 * f + f / 2).min(gh - 1) as i32)).collect();
    let water: Vec<bool> = val.iter().map(|&v| kinds.water[v as usize]).collect();
    if !water.iter().any(|w| *w) {
        return None;
    }
    let neighbours = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
    };
    // The water and the decks joined to it; each texel's water material (a deck's: the nearest
    // water's).
    let mut mat: Vec<u8> = (0..n).map(|i| if water[i] { val[i] } else { 0 }).collect();
    let mut wet = water.clone();
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&i| water[i]).collect();
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i) {
            if !wet[j] && kinds.deck[val[j] as usize] {
                wet[j] = true;
                mat[j] = mat[i];
                queue.push_back(j);
            }
        }
    }
    // What stands in the water is a bank of its own.
    let mut open = wet.clone();
    for d in &map.decor {
        let (cx, cy) = (d.x as f32 / px, d.y as f32 / px);
        let (ix, iy) = (cx.floor() as i64, cy.floor() as i64);
        if ix < 0 || iy < 0 || ix >= w as i64 || iy >= h as i64 || !wet[iy as usize * w + ix as usize] {
            continue;
        }
        let r = (STANDING / px).max(0.5);
        let reach = r.ceil() as i64;
        for y in iy - reach..=iy + reach {
            for x in ix - reach..=ix + reach {
                if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() <= r + 0.5 {
                    open[y as usize * w + x as usize] = false;
                }
            }
        }
    }
    // Signed distances (world pixels; below zero outside), half a texel in from the texels' middles:
    // the shore lies between a wet texel and a dry one.
    let far = 4096.0;
    let signed = |inside: &[bool]| -> Vec<f32> {
        let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
        let din = crate::ground::distances_to_outside(inside, w, h, far);
        let dout = crate::ground::distances_to_outside(&outside, w, h, far);
        (0..n).map(|i| if inside[i] { (din[i] - 0.5) * px } else { -(dout[i] - 0.5) * px }).collect()
    };
    let bank = signed(&wet);
    let dob = signed(&open);
    // The water's half width round each texel: the largest bank distance within four tiles.
    let r = (128.0 / px).ceil() as usize;
    let max_along = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0.0f32; n];
        for y in 0..h {
            for x in 0..w {
                let (k, len) = if horizontal { (x, w) } else { (y, h) };
                let (a, b) = (k.saturating_sub(r), (k + r).min(len - 1));
                out[y * w + x] = (a..=b).map(|j| if horizontal { src[y * w + j] } else { src[j * w + x] }).fold(0.0, f32::max);
            }
        }
        out
    };
    let half = max_along(&max_along(&bank, true), false);
    // The direction along the water: square to the bank distance's slope, its orientation averaged
    // round each texel (a structure tensor: the slopes from both banks agree there, so the middle
    // of a brook has no seam), then one way along each water.
    let at = |x: i64, y: i64, own: f32| if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 { own } else { bank[y as usize * w + x as usize] };
    let mut tensor = vec![[0.0f32; 3]; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !wet[i] {
                continue;
            }
            let (xi, yi) = (x as i64, y as i64);
            let gx = at(xi + 1, yi, bank[i]) - at(xi - 1, yi, bank[i]);
            let gy = at(xi, yi + 1, bank[i]) - at(xi, yi - 1, bank[i]);
            tensor[i] = [gx * gx, gx * gy, gy * gy];
        }
    }
    let rb = ((24.0 / px).ceil() as usize).max(1);
    for _ in 0..2 {
        for horizontal in [true, false] {
            let old = tensor.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    if !wet[i] {
                        continue;
                    }
                    let (k, len) = if horizontal { (x, w) } else { (y, h) };
                    let mut s = [0.0f32; 3];
                    for j in k.saturating_sub(rb)..=(k + rb).min(len - 1) {
                        let o = if horizontal { y * w + j } else { j * w + x };
                        if wet[o] {
                            for c in 0..3 {
                                s[c] += old[o][c];
                            }
                        }
                    }
                    tensor[i] = s;
                }
            }
        }
    }
    let mut t = vec![Vec2::ZERO; n];
    for i in 0..n {
        let [a, b, c] = tensor[i];
        if wet[i] && a + c > 1e-6 {
            let th = 0.5 * (2.0 * b).atan2(a - c);
            t[i] = vec2(-th.sin(), th.cos());
        }
    }
    // One way along each water: neighbours agree (a walk through it), then the whole water turned
    // toward its widest place (a brook runs into its pond or the sea).
    let mut comp = vec![u32::MAX; n];
    let mut widest: Vec<(f32, usize)> = Vec::new();
    for start in 0..n {
        if !wet[start] || comp[start] != u32::MAX {
            continue;
        }
        let id = widest.len() as u32;
        let mut best = (bank[start], start);
        comp[start] = id;
        queue.push_back(start);
        while let Some(i) = queue.pop_front() {
            if bank[i] > best.0 {
                best = (bank[i], i);
            }
            for j in neighbours(i) {
                if !wet[j] || comp[j] != u32::MAX {
                    continue;
                }
                if t[i] != Vec2::ZERO && t[j].dot(t[i]) < 0.0 {
                    t[j] = -t[j];
                } else if t[j] == Vec2::ZERO {
                    t[j] = t[i];
                }
                comp[j] = id;
                queue.push_back(j);
            }
        }
        widest.push(best);
    }
    let mut sums = vec![0.0f32; widest.len()];
    for i in 0..n {
        if comp[i] == u32::MAX {
            continue;
        }
        let c = widest[comp[i] as usize].1;
        let to = vec2((c % w) as f32, (c / w) as f32) - vec2((i % w) as f32, (i / w) as f32);
        if to.length() > 0.5 {
            sums[comp[i] as usize] += t[i].dot(to.normalize()) * (1.0 - smoothstep(STREAM.0, STREAM.1, half[i]));
        }
    }
    for i in 0..n {
        if comp[i] != u32::MAX && sums[comp[i] as usize] < 0.0 {
            t[i] = -t[i];
        }
    }
    // The ground seen through the water: its material's bed, or the nearest ground at the bank.
    let mut bed = vec![0u8; n];
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|&i| !wet[i] && val[i] != 0).collect();
    for &i in &queue {
        bed[i] = val[i];
    }
    let mut reached = vec![false; n];
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i) {
            if wet[j] && !reached[j] {
                reached[j] = true;
                bed[j] = bed[i];
                queue.push_back(j);
            }
        }
    }
    let mut bytes = vec![0u8; 2 * n * 4];
    let byte = |v: f32| (v + BELOW).round().clamp(0.0, 255.0) as u8;
    for i in 0..n {
        let (x, y) = (i % w, i / w);
        let (l, r) = ((y * 2 * w + x) * 4, (y * 2 * w + w + x) * 4);
        bytes[l] = byte(bank[i]);
        bytes[l + 1] = byte(dob[i]);
        bytes[l + 3] = 255;
        bytes[r] = 128;
        bytes[r + 1] = 128;
        if !wet[i] {
            continue;
        }
        let stream = 1.0 - smoothstep(STREAM.0, STREAM.1, half[i]);
        bytes[l + 2] = (stream * (bank[i] / half[i].max(1.0)).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        bytes[r] = (t[i].x * 127.0 + 128.0).round() as u8;
        bytes[r + 1] = (t[i].y * 127.0 + 128.0).round() as u8;
        bytes[r + 2] = mat[i];
        let own = kinds.bed[mat[i] as usize];
        bytes[r + 3] = if own != 0 { own } else { bed[i] };
    }
    Some(FieldData { bytes, w, h, px })
}

/// A grey picture's heights 0..1 (its red channel), stretched to the whole range.
fn heights(png: &[u8]) -> (Vec<f32>, usize) {
    let img = Image::from_file_with_format(png, None).unwrap_or_else(|_| Image::gen_image_color(4, 4, Color::new(0.5, 0.5, 0.5, 1.0)));
    let n = img.width as usize;
    let out: Vec<f32> = (0..n * n).map(|i| img.bytes[i.min(img.bytes.len() / 4 - 1) * 4] as f32 / 255.0).collect();
    let (lo, hi) = out.iter().fold((1.0f32, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    (out.iter().map(|v| (v - lo) / (hi - lo).max(1e-3)).collect(), n)
}

/// `n` x `n` texels tiled two by two (the shader reads the middle: the filtering and the mipmaps
/// never meet an edge).
fn tiled(n: usize, texel: impl Fn(usize, usize) -> [u8; 4]) -> Texture2D {
    let side = 2 * n;
    let mut img = Image::gen_image_color(side as u16, side as u16, Color::new(0.0, 0.0, 0.0, 1.0));
    for y in 0..side {
        for x in 0..side {
            let i = (y * side + x) * 4;
            img.bytes[i..i + 4].copy_from_slice(&texel(x % n, y % n));
        }
    }
    let t = Texture2D::from_image_mipmapped(&img, 4);
    t.set_filter(FilterMode::Linear);
    t
}

thread_local! {
    static TEXTURES: std::cell::RefCell<Option<(Texture2D, Texture2D)>> = const { std::cell::RefCell::new(None) };
}

/// Lets go of the ripples and the foam ([`super::release`]).
pub(crate) fn release() {
    TEXTURES.with(|t| t.borrow_mut().take());
}

/// The ripples (red, green: one layer's slopes; blue, alpha: the other's) and the foam (red), made
/// once from the engine's own height maps (`crates/engine/water/`: the starter library's ripple
/// maps of the water, the swamp and the waterfall's pool at half their size).
pub fn textures() -> (Texture2D, Texture2D) {
    TEXTURES.with(|t| {
        t.borrow_mut()
            .get_or_insert_with(|| {
                let (a, n) = heights(include_bytes!("../../water/ripples_a.png"));
                let (b, nb) = heights(include_bytes!("../../water/ripples_b.png"));
                let (foam, nf) = heights(include_bytes!("../../water/foam.png"));
                let slope = |h: &[f32], n: usize, x: usize, y: usize| {
                    let at = |x: usize, y: usize| h[(y % n) * n + x % n];
                    let sx = (at(x + 1, y) - at(x + n - 1, y)) * 0.5;
                    let sy = (at(x, y + 1) - at(x, y + n - 1)) * 0.5;
                    let e = |s: f32| ((s * 6.0).clamp(-1.0, 1.0) * 127.0 + 128.0).round() as u8;
                    (e(sx), e(sy))
                };
                let ripples = tiled(n, |x, y| {
                    let (ax, ay) = slope(&a, n, x, y);
                    let (bx, by) = slope(&b, nb, x * nb / n, y * nb / n);
                    [ax, ay, bx, by]
                });
                let foam = tiled(n, |x, y| {
                    let v = (foam[(y * nf / n) * nf + x * nf / n] * 255.0) as u8;
                    [v, v, v, 255]
                });
                (ripples, foam)
            })
            .clone()
    })
}

/// How the water of a frame is drawn ([`globals`]): the reflections' picture is read (the mirrored
/// pass drawn this frame), or this is the mirrored pass itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Plain = 0,
    Mirrored = 1,
    Mirror = 2,
}

/// The scene shader's water rows (`Globals::water`): (the pass, the rain 0..1, world pixels a field
/// texel, a field is there), (the field's texels across and down, the wind x, z), (the sky overhead,
/// the glint's strength), (the sky at the horizon, the night 0..1), (outdoors, how much the water is
/// lifted at night and at dusk, -, -).
pub fn globals(pass: Pass, hour: f32, outdoor: bool, rain: f32, field: Option<(f32, Vec2)>) -> [[f32; 4]; 5] {
    let rain = rain.clamp(0.0, 1.0);
    let h = hour.rem_euclid(24.0);
    let day = smoothstep(5.0, 7.0, h) * (1.0 - smoothstep(19.5, 21.0, h));
    let dusk = ((-((h - 19.6) / 1.0).powi(2)).exp() + (-((h - 6.4) / 0.8).powi(2)).exp()).min(1.0);
    let mix3 = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    let (mut zen, mut hor) = (mix3([0.13, 0.17, 0.28], [0.30, 0.46, 0.66], day), mix3([0.17, 0.21, 0.30], [0.56, 0.66, 0.74], day));
    zen = mix3(zen, [0.44, 0.44, 0.62], dusk * 0.7);
    hor = mix3(hor, [1.0, 0.68, 0.44], dusk * 0.85);
    let grey = [0.50, 0.53, 0.57];
    zen = mix3(zen, grey, rain * 0.8);
    hor = mix3(hor, grey, rain * 0.8);
    let mut glint = (0.45 + 0.55 * day) * (1.0 - 0.85 * rain);
    let mut lift = 0.3 * (1.0 - day) + 0.1 * dusk;
    if !outdoor {
        zen = [0.16, 0.17, 0.20];
        hor = [0.22, 0.23, 0.26];
        glint = 0.0;
        lift = 0.0;
    }
    let (px, size, there) = field.map_or((8.0, Vec2::ONE, 0.0), |(p, s)| (p, s, 1.0));
    let wind = vec2(0.82, 0.57).normalize();
    [
        [pass as u8 as f32, rain, px, there],
        [size.x, size.y, wind.x, wind.y],
        [zen[0], zen[1], zen[2], glint],
        [hor[0], hor[1], hor[2], 1.0 - day],
        [outdoor as u8 as f32, lift, 0.0, 0.0],
    ]
}

/// The water's functions of the scene's shader (WGSL; after the ground's, `ground_wgsl`): the
/// ground's `surface` (a material's colour where it is drawn: the water's own for a material with a
/// water look), `submerge` (what stands in the water fading below its surface), `mirror_cut` (the
/// mirrored pass leaves out what is under the water) and the lamps' streaks (`fs_glow`).
macro_rules! water_wgsl {
    () => {
        r#"
// ---- Water (`render/water.rs`) ----
@group(3) @binding(8) var Field: texture_2d<f32>;
@group(3) @binding(9) var FieldSampler: sampler;
@group(3) @binding(10) var Mirror: texture_2d<f32>;
@group(3) @binding(11) var MirrorSampler: sampler;
@group(3) @binding(12) var Ripples: texture_2d<f32>;
@group(3) @binding(13) var RipplesSampler: sampler;
@group(3) @binding(14) var Foam: texture_2d<f32>;
@group(3) @binding(15) var FoamSampler: sampler;

// The picture's pixel the ground is drawn at, and how lit by the sun it is there (`fs_terrain`):
// the water divides what it mirrors by the ground's shade, which the terrain multiplies its colour
// with afterwards (the sun's shadow darkens what is seen in the water, not what it mirrors).
var<private> frag: vec2<f32>;
var<private> ground_dark: f32 = 1.0;

fn field_there() -> bool {
    return g.water[0].w > 0.5;
}

// The field's place of ground point `p` (0..1 over the map; x kept half a texel inside its half:
// the two halves never meet in the filtering).
fn field_uv(p: vec2<f32>) -> vec2<f32> {
    let uv = p / (g.water[0].z * g.water[1].xy);
    let e = 0.5 / g.water[1].x;
    return vec2<f32>(clamp(uv.x, e, 1.0 - e), clamp(uv.y, 0.0, 1.0));
}

// At ground point `p`: the distance to the bank (world pixels, below zero outside the water), to
// the bank or what stands in the water, a stream's share of its material's flow.
fn field_at(p: vec2<f32>) -> vec3<f32> {
    if (!field_there()) {
        return vec3<f32>(-16.0, -16.0, 0.0);
    }
    let f = textureSampleLevel(Field, FieldSampler, vec2<f32>(field_uv(p).x * 0.5, field_uv(p).y), 0.0);
    return vec3<f32>(f.r * 255.0 - 16.0, f.g * 255.0 - 16.0, f.b);
}

// The direction along the water at ground point `p` (x, z; zero where none was found).
fn field_dir(p: vec2<f32>) -> vec2<f32> {
    let uv = field_uv(p);
    return textureSampleLevel(Field, FieldSampler, vec2<f32>(0.5 + uv.x * 0.5, uv.y), 0.0).rg * 2.0 - 1.0;
}

// The water's material and the bed's at ground point `p` (cell values, the texel's own).
fn field_kind(p: vec2<f32>) -> vec2<f32> {
    let size = vec2<i32>(g.water[1].xy);
    let t = clamp(vec2<i32>(floor(p / g.water[0].z)), vec2<i32>(0), size - vec2<i32>(1));
    let k = textureLoad(Field, vec2<i32>(t.x + size.x, t.y), 0);
    return vec2<f32>(byte8(k.b), byte8(k.a));
}

// The two ripple layers' slopes at `q` (a repeat a unit), mipmap level `lvl`.
fn ripples_at(q: vec2<f32>, lvl: f32) -> vec4<f32> {
    let uv = vec2<f32>(0.25) + fract(q) * 0.5;
    return textureSampleLevel(Ripples, RipplesSampler, uv, lvl) * 2.0 - 1.0;
}

fn foam_at(q: vec2<f32>, lvl: f32) -> f32 {
    let uv = vec2<f32>(0.25) + fract(q) * 0.5;
    return textureSampleLevel(Foam, FoamSampler, uv, lvl).r;
}

fn rot2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

// Rings where rain drops fall: their slopes at `p` (world pixels), in `amount` of the cells.
fn rain_rings(p: vec2<f32>, t: f32, amount: f32) -> vec2<f32> {
    var s = vec2<f32>(0.0);
    let cell = 13.0;
    let c = floor(p / cell);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let id = c + vec2<f32>(f32(i), f32(j));
            let h = hash2(id);
            if (h.x > amount) {
                continue;
            }
            let centre = (id + vec2<f32>(0.2) + 0.6 * hash2(id + vec2<f32>(7.0, 3.0))) * cell;
            let ph = fract(t * 1.1 + h.y);
            let dv = p - centre;
            let dist = length(dv);
            let x = dist - ph * 10.0;
            let ring = exp(-x * x * 0.8) * (1.0 - ph) * (1.0 - ph);
            s += dv / max(dist, 0.001) * ring * 0.9;
        }
    }
    return s;
}

// The surface's slopes at world point `world` (`fw`: world pixels a screen pixel) for a stream of
// `flow` pixels a second at most: two layers of ripples carried by the flow (a stream along its
// course, still water with the wind), each in two phases half a period apart that take over from
// each other before they jump back, bent by slow noise; the rain's rings. Also gives the foam's
// pattern carried the same way (z) and how much it runs as a stream (w).
fn water_slope(world: vec2<f32>, fw: f32, flow_max: f32, d: f32, share: f32) -> vec4<f32> {
    let t = u._Time.x;
    // (Faster in the middle, but not much: ripples carried at very different speeds side by side
    // shear into chevrons within a period.)
    let speed = flow_max * (0.72 + 0.28 * share);
    var dir = field_dir(world);
    if (length(dir) > 0.2) {
        dir = normalize(dir);
    }
    let stream = smoothstep(1.0, 6.0, speed);
    let flow = mix(g.water[1].zw * 4.0, dir * speed, stream);
    let bend = noise(world / 160.0 + vec2<f32>(t * 0.019, -t * 0.015)) * 6.0;
    let p = world + bend;
    // (The period's start varies slowly over the water: no pulse seen all at once.)
    let off = noise(world / 310.0 + vec2<f32>(5.3, 1.7)).x * 1.2;
    let ph0 = fract(t * 0.8 + off);
    let ph1 = fract(t * 0.8 + off + 0.5);
    let w0 = 1.0 - abs(2.0 * ph0 - 1.0);
    let sA = 1.0 / 300.0;
    let sB = 1.0 / 430.0;
    let lvlA = clamp(log2(max(fw * 256.0 * sA, 1e-4)) + 0.3, 0.0, 3.0);
    let lvlB = clamp(log2(max(fw * 256.0 * sB, 1e-4)) + 0.3, 0.0, 3.0);
    let s0 = flow * (ph0 / 0.8);
    let s1 = flow * (ph1 / 0.8);
    let a0 = ripples_at((p - s0) * sA, lvlA).xy;
    let a1 = ripples_at((p - s1) * sA + vec2<f32>(0.37, 0.61), lvlA).xy;
    let b0 = ripples_at(rot2(p - s0 * 1.3, 0.9) * sB, lvlB).zw;
    let b1 = ripples_at(rot2(p - s1 * 1.3, 0.9) * sB + vec2<f32>(0.53, 0.19), lvlB).zw;
    // (Two layers blended lose some of their contrast: given back.)
    let keep = 1.0 / sqrt(w0 * w0 + (1.0 - w0) * (1.0 - w0));
    var slope = (mix(a1, a0, w0) + mix(b1, b0, w0) * 0.7) * keep * (0.8 + 0.2 * stream);
    if (g.water[0].y > 0.0) {
        slope += rain_rings(world, t, g.water[0].y * 0.6);
    }
    let ff = clamp(log2(max(fw * 256.0 / 170.0, 1e-4)), 0.0, 3.0);
    let fa = mix(foam_at((p - s1) / 170.0 + vec2<f32>(0.21, 0.77), ff), foam_at((p - s0) / 170.0, ff), w0);
    return vec4<f32>(slope, fa, stream * smoothstep(12.0, 24.0, speed));
}

// Material `v`'s water look (`render/ground.rs`, rows 10 to 12 of the table): (foam, reflect),
// the shallows' colour and how far the bed shows (pixels), the deep colour and the flow (pixels a
// second).
fn water_look(v: f32) -> array<vec4<f32>, 3> {
    let a = info(v, 10.0);
    let b = info(v, 11.0);
    let c = info(v, 12.0);
    return array<vec4<f32>, 3>(vec4<f32>(a.b, a.a, 0.0, 0.0), vec4<f32>(b.rgb, byte8(b.a)), vec4<f32>(c.rgb, byte8(c.a) / 4.0));
}

// The water of material `v` at world point `world` (`fw`: world pixels a screen pixel).
fn water_surface(v: f32, world: vec2<f32>, fw: f32) -> vec4<f32> {
    let t = u._Time.x;
    let look = water_look(v);
    let f = field_at(world);
    let d = select(40.0, max(f.x, 0.0), field_there());
    let dob = select(40.0, f.y, field_there());
    let s = water_slope(world, fw, look[2].w, d, f.z);
    let n = normalize(vec3<f32>(-s.x * 0.2, 1.0, -s.y * 0.2));
    // Depth: clear and showing its bed at the bank, darker further out.
    let deep = pow(smoothstep(4.0, 110.0, d), 0.6);
    let clear = exp(-max(d - 2.0, 0.0) / max(look[1].w, 1.0));
    let refr = n.xz * (3.0 + 9.0 * (1.0 - clear));
    let kind = field_kind(world);
    var bed: vec3<f32>;
    if (field_there() && kind.y > 0.5) {
        bed = texel(kind.y, world + refr, fw).rgb;
    } else {
        bed = vec3<f32>(0.52, 0.47, 0.36) * (0.85 + noise((world + refr) / 7.0).x * 0.4);
    }
    // Caustics on the bed by day: the foam's pattern, drifting.
    let fl = clamp(log2(max(fw * 256.0 / 150.0, 1e-4)), 0.0, 3.0);
    let caust = foam_at((world + refr * 2.0 + vec2<f32>(t * 2.5, t * 1.7)) / 150.0, fl);
    bed = bed * (0.85 + 0.5 * (caust - 0.4) * g.water[2].w);
    let shallow = look[1].rgb;
    let body0 = mix(shallow, look[2].rgb, deep);
    // (The bed seen through the shallows takes the water's colour.)
    var body = mix(body0, mix(bed, shallow, 0.3) * 0.9, clear);
    // The ripples lit by the key light a little (they show without a reflection too).
    let key = normalize(g.key.xyz);
    body = body * (1.0 + clamp((dot(n, key) - key.y) * 1.6, -0.18, 0.18));
    // What the surface mirrors: the sky of the hour and the weather...
    let v3 = normalize(g.camera.xyz);
    let r = reflect(-v3, n);
    let sky = mix(g.water[3].rgb, g.water[2].rgb, smoothstep(0.1, 0.9, r.y));
    let fres = 0.02 + 0.98 * pow(1.0 - max(dot(n, v3), 0.0), 5.0);
    let rk = clamp(look[0].y * ((0.35 + 0.65 * deep) * (1.0 - 0.6 * clear) + 2.6 * fres), 0.0, 0.9);
    // (The sky is shaded with the water: where the sun's shadow lies, what casts it hides the sky
    // too. What is mirrored is not: the ground's shade is taken out of it beforehand.)
    let dark = max(ground_dark, 0.05);
    var refl = sky;
    if (g.water[0].x > 0.5 && g.water[0].x < 1.5) {
        // ...what stands at or over it, drawn mirrored this frame...
        let uv = frag * g.time.yz + n.xz * vec2<f32>(0.012, 0.02);
        let m = textureSampleLevel(Mirror, MirrorSampler, uv, 0.0);
        refl = m.rgb * 1.15 * mix(1.0, dark, 0.4) / dark + sky * (1.0 - m.a);
    }
    // ...and a glint toward the sun or the moon, sparkles on the ripples.
    let l = normalize(g.sun.xyz);
    let sl = max(dot(r, l), 0.0);
    let hv = normalize(l + v3);
    let glint = (pow(sl, 500.0) * 5.0 + pow(sl, 40.0) * 0.18 + pow(max(dot(n, hv), 0.0), 700.0) * 2.5) * g.water[2].w;
    // Foam at the bank and round what stands in the water, carried by the flow as the ripples.
    let edge = 1.0 - smoothstep(0.0, 7.0, dob + (s.z - 0.5) * 6.0);
    var foam = edge * smoothstep(0.35, 0.8, s.z + edge * 0.35) * mix(1.0, 0.6, step(0.5, d - dob));
    foam += s.w * smoothstep(0.8, 0.97, s.z) * 0.25;
    foam = clamp(foam, 0.0, 1.0) * look[0].x;
    // (By night and at dusk the water is lifted a little: a pond still reads as water under the
    // light map.)
    let lift = 1.0 + g.water[4].y;
    var col = mix(body * lift, refl * lift, rk) + g.key_color.rgb * glint * 1.5;
    col = mix(col, vec3<f32>(0.80, 0.86, 0.85) * mix(1.0 / dark, 1.0, 0.85) * lift, foam * 0.85);
    return vec4<f32>(col, 1.0);
}

// Material `v`'s surface at `world` (its texture with its shore, or the water's): what the ground
// draws of it (`ground_at`).
fn surface(v: f32, world: vec2<f32>, fw: f32, d: f32) -> vec4<f32> {
    if (info(v, 10.0).r > 0.0) {
        return water_surface(v, world, fw);
    }
    return shore(v, texel(v, world, fw), d);
}

// How high the water's surface reaches on what stands at ground point `p` (world pixels: a few
// pixels, higher where it is deeper; below zero where there is no water) and the water's colour
// there.
fn waterline(p: vec2<f32>) -> vec4<f32> {
    let f = field_at(p);
    if (f.x <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let d = f.x;
    let look = water_look(field_kind(p).x);
    let wc = mix(look[1].rgb, look[2].rgb, smoothstep(4.0, 120.0, d));
    return vec4<f32>(wc, mix(2.0, 6.0, smoothstep(0.0, 64.0, d)) * smoothstep(0.0, 4.0, d));
}

// What stands in the water fades below its surface toward the water's colour, with a light line
// where it meets it.
fn submerge(p: vec3<f32>, nn: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    // (Not what faces the sky: a boat's floor is inside its hull.)
    if (p.y > 12.0 || !field_there() || nn.y > 0.6) {
        return c;
    }
    let wl = waterline(p.xz);
    if (wl.w <= 0.0 || p.y > wl.w + 1.0) {
        return c;
    }
    let k = clamp((wl.w - p.y) / max(wl.w, 0.5), 0.0, 1.0);
    var o = c;
    if (p.y < wl.w) {
        o = mix(c * 0.85, wl.rgb, clamp(0.4 + 0.55 * k, 0.0, 0.95));
    }
    let line = (1.0 - smoothstep(0.0, 1.0, abs(p.y - wl.w))) * 0.4 * smoothstep(0.0, 4.0, wl.w);
    return mix(o, vec3<f32>(0.85, 0.9, 0.9), line);
}

// The mirrored pass leaves out what is under the water's surface, and what lies on the ground
// (flat things, the bottoms of boxes: mirrored in place they would only draw their edges' lines).
fn mirror_cut(p: vec3<f32>) -> bool {
    if (g.water[0].x < 1.5 || p.y > 12.0) {
        return false;
    }
    if (p.y < 1.5) {
        return true;
    }
    if (!field_there()) {
        return false;
    }
    return p.y < waterline(p.xz).w;
}

// The lamps' streaks on the water (drawn after the scene into a picture of their own, added after
// the light map: the night doesn't dim them).
@fragment
fn fs_glow(i: VertexOut) -> @location(0) vec4<f32> {
    let world = i.world.xz;
    let f = field_at(world);
    if (f.x <= 0.0) {
        discard;
    }
    u._Time = vec4<f32>(g.time.x, 0.0, 0.0, 0.0);
    let t = g.time.x;
    let q = ripples_at((world + g.water[1].zw * t * 4.0) / 300.0, 1.0).xy + ripples_at(rot2(world - g.water[1].zw * t * 5.0, 0.9) / 430.0, 1.0).zw * 0.7;
    let n = normalize(vec3<f32>(-q.x * 0.2, 1.0, -q.y * 0.2));
    let uv = i.clip.xy * g.time.yz;
    var c = vec3<f32>(0.0);
    let count = u32(g.ambient.w);
    for (var k = 0u; k < count; k++) {
        let a = g.lamps[3u * k];
        let col = g.lamps[3u * k + 1u];
        let im = g.view_proj * vec4<f32>(a.x, -a.w, a.y, 1.0);
        let ui = vec2<f32>(im.x * 0.5 + 0.5, 0.5 - im.y * 0.5);
        let dp = (uv - ui) / g.time.yz + n.xz * vec2<f32>(18.0, 8.0);
        let streak = exp(-dp.x * dp.x / 40.0 - dp.y * dp.y / 1800.0) + exp(-dp.x * dp.x / 400.0 - dp.y * dp.y / 6000.0) * 0.15;
        c += col.rgb * col.a * streak;
    }
    let a = smoothstep(0.0, 3.0, f.x) * 0.9;
    return vec4<f32>(c * a, 0.0);
}
"#
    };
}
pub(crate) use water_wgsl;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::Ground;

    fn kinds(water: &[u8], deck: &[u8]) -> Kinds {
        let mut k = Kinds { water: [false; 256], deck: [false; 256], bed: [0; 256] };
        for &v in water {
            k.water[v as usize] = true;
        }
        for &v in deck {
            k.deck[v as usize] = true;
        }
        k
    }

    fn map_of(w: u32, h: u32) -> Map {
        let mut m = Map::new("m", w, h);
        m.ground = Ground::new(w, h);
        m.ground.fill(1);
        m
    }

    /// No water: no field. A stream across a meadow: its distance to the bank grows to its middle,
    /// its direction runs along it (one way all along), it runs fastest in its middle, and its bed
    /// is the meadow beside it.
    #[test]
    fn a_stream_runs_along_its_course() {
        let mut m = map_of(20, 12);
        assert!(build(&m, &kinds(&[2], &[])).is_none());
        // Water from x 0 to 640, y 160 .. 224 (two tiles wide).
        m.ground.paint_rect((0.0, 160.0), (639.0, 223.0), 2);
        let f = build(&m, &kinds(&[2], &[])).expect("a field");
        assert_eq!((f.w, f.h, f.px), (80, 48, 8.0));
        let (mid, _, share_mid) = f.at(40, 24);
        let (near, _, share_near) = f.at(40, 20);
        let (dry, ..) = f.at(40, 10);
        assert!(mid > near && near > 0.0 && dry < 0.0, "{mid} {near} {dry}");
        assert!(share_mid > share_near && share_mid > 0.8, "{share_mid} {share_near}");
        let mut dirs = Vec::new();
        for x in 5..75 {
            for y in [21, 24, 26] {
                let (d, mat, bed) = f.dir(x, y);
                assert_eq!((mat, bed), (2, 1));
                assert!(d.x.abs() > 0.95, "along the stream at {x},{y}: {d}");
                dirs.push(d.x.signum());
            }
        }
        assert!(dirs.iter().all(|s| *s == dirs[0]), "one way all along");
    }

    /// A pier's deck over the water counts as water going on under it; a deck alone on dry land
    /// doesn't. A decoration standing in the water parts it (the distance to it is short there).
    #[test]
    fn decks_over_water_and_what_stands_in_it() {
        let mut m = map_of(20, 20);
        m.ground.paint_rect((0.0, 320.0), (639.0, 639.0), 2);
        m.ground.paint_rect((300.0, 240.0), (339.0, 400.0), 3);
        m.ground.paint_rect((40.0, 40.0), (79.0, 79.0), 3);
        m.decor.push(crate::decor::Decor { def: 0, x: 500, y: 500, flip: false, state: 0, layer: Default::default() });
        let f = build(&m, &kinds(&[2], &[3])).expect("a field");
        let (under, ..) = f.at(40, 42);
        assert!(under > 0.0, "the deck's cells over the water: {under}");
        let (lone, ..) = f.at(7, 7);
        assert!(lone < 0.0, "a deck on dry land: {lone}");
        let (bank, standing, _) = f.at(62, 62);
        assert!(bank > 50.0 && standing < 8.0, "{bank} {standing}");
    }
}
