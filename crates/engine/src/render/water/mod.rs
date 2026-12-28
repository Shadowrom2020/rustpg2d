//! Water (0.41, *Water: depth, reflection and a free flow*): ground materials with a water look
//! ([`crate::ground::WaterLook`]) are drawn by the scene's shader as water instead of their texture
//! (`render/scene3d/`, the ground's `surface`): deep and dark away from the bank and clear over its
//! bed near it, two layers of ripples that drift with the wind or run along a stream (faster in its
//! middle, along its own course), foam at the banks and round what stands in the water, rings where
//! rain falls, the sky of the hour with a glint toward the sun or the moon. What stands in the water
//! fades below its surface. With the player's *Water reflections* on, what stands at or over the
//! water is drawn a second time, mirrored through the water's plane, into a picture of half the
//! screen's size that the water reads at its pixel, broken by the ripples (`scene3d::finish`). The
//! lamps' and fires' streaks on the water are drawn into a picture of their own that is added after
//! the light map ([`super::scene3d::draw_glow`]), so the night doesn't dim them.
//!
//! What the shader knows of a map's water is its [`Field`]: a texel a ground cell, with the distance
//! to the bank, the distance to the bank or to what stands in the water, how fast a stream runs
//! there (of its material's `flow`), the direction along the water, the water's material and the
//! ground seen through it. Piers and bridges ([`crate::ground::MaterialDef::lies_over`]) count as
//! water going on under them. The field is made by blocks of [`BLOCK`] texels a side, and only those
//! holding water and the ring round them ([`build`], on a thread of its own: `GroundRenderer`'s water
//! jobs); its texture holds a page for each block whose texels aren't all dry ([`DRY`]: every other
//! block shares one page) and, in its corner, a table of the blocks' pages that the shader looks
//! up first (`field_page`). So the Wilds (4,096 cells a side, an eighth of them water) has the same
//! detail at its banks as a pond on a small map. A change of what stands in the water mends the
//! blocks round it ([`Made::restand`]). A field whose pages would take more than [`FIELD_BYTES`]
//! is made coarser (a texel two cells, four...); a map larger than [`COARSE`] cells a side gets a
//! coarse field first, while its detailed one is made.
//!
//! The field, the mirrored picture, the ripples and the foam are four more textures of the scene's
//! extras (`gfx::scene::EXTRAS`; eleven textures in the fragment stage of the sixteen the device
//! offers), every lookup is `textureSampleLevel` or `textureLoad`.

use gfx::prelude::*;

use crate::ground::{Ground, GroundChunk, CELL, CHUNK_CELLS};

mod making;
#[cfg(test)]
mod tests;

pub use making::*;

/// Texels a side of a block of the field: it is made, kept, sent to the card and looked up a block
/// at a time.
pub const BLOCK: usize = 16;
const BB: usize = BLOCK * BLOCK;
/// A block's page in the field's texture: its texels with one of each neighbour's round them (the
/// filtering never reaches past the page), the two halves of the field side by side.
const PAGE: usize = BLOCK + 2;
/// A texel of the field far from any water: the block of a dry page.
pub const DRY: [u8; 8] = [0, 0, 0, 255, 128, 128, 0, 0];
/// The most bytes a field's texture takes (48 MB): a field that would need more is made coarser.
pub const FIELD_BYTES: usize = 48 << 20;
/// A map more than this many cells a side gets a coarse field (this many texels a side at most)
/// first, ready in a moment, while its detailed one is made.
pub const COARSE: u32 = 512;
/// The bank distances are kept this many pixels below zero too (outside the water), so that the
/// shore is a smooth line between the texels, and the sea's surf runs up the bank a tile (a byte
/// keeps 0 to 223 pixels inside).
const BELOW: f32 = 32.0;
/// How far round a decoration standing in water the water parts (world pixels).
const STANDING: f32 = 5.0;
/// How wide water may be for it to run as a stream (world pixels from the bank to its middle):
/// fully a stream up to the first, still beyond the second.
const STREAM: (f32, f32) = (40.0, 110.0);
/// Texels a change of what stands in the water reaches: the distances it changes are kept up to
/// 240 pixels (a byte), 30 texels of 8 pixels ([`Made::restand`]).
const REACH: i64 = 32;
const NONE: u32 = u32::MAX;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Seconds a detailed field's banks take to show after a coarse one ([`Field::detail_from`]).
pub const DETAIL_FADE: f64 = 0.6;

/// A map's water field on the card ([`Field::upload`]) and what the frame asks of it.
pub struct Field {
    pub texture: Texture2D,
    /// World pixels a texel.
    pub px: f32,
    /// Texels across and down.
    pub size: Vec2,
    /// The texture's pages a row, and the row its pages start at (the table's rows above them).
    pub layout: Vec2,
    /// When its banks start to show (seconds, `get_time`; fully [`DETAIL_FADE`] later): the depth
    /// near them, the shallows and the foam. A coarse field drawn while the detailed one is made shows
    /// none (its banks are up to a texel of 64 px off: stepped shallows, foam in the water), its water
    /// as deep everywhere; the detailed one after it fades them in; any other shows them at once.
    pub detail_from: f64,
    /// By block: its place among `wet` ([`NONE`]: no water in it); the water's texels of each such
    /// block (a row's bits a number); blocks across.
    wet_of: Vec<u32>,
    wet: Vec<[u16; BLOCK]>,
    bw: usize,
    /// The map has a sea with surf ([`Made::surf`]).
    pub surf: bool,
}

impl Field {
    /// About what it holds in memory beside its texture (bytes): its blocks' water.
    pub fn cpu_bytes(&self) -> usize {
        self.wet_of.len() * 4 + self.wet.len() * std::mem::size_of::<[u16; BLOCK]>()
    }

    /// The field `made` on the card.
    pub fn upload(made: &Made) -> Field {
        let texture = Texture2D::from_rgba8(made.tex_w as u16, made.tex_h as u16, &made.bytes);
        texture.set_filter(FilterMode::Linear);
        Field {
            texture,
            px: made.px,
            size: vec2(made.w as f32, made.h as f32),
            layout: vec2(made.cols as f32, made.bh as f32),
            wet_of: made.wet_of.clone(),
            wet: made.wet.clone(),
            bw: made.bw,
            detail_from: f64::NEG_INFINITY,
            surf: made.surf,
        }
    }

    /// Sends pages `pages` of `made` (mended: [`Made::restand`]) to the card again.
    pub fn patch(&self, made: &Made, pages: &[u32]) {
        for &p in pages {
            let (x, y, bytes) = made.page_bytes(p);
            let img = Image { bytes, width: (2 * PAGE) as u16, height: PAGE as u16 };
            self.texture.update_part(&img, x as i32, y as i32, (2 * PAGE) as i32, PAGE as i32);
        }
    }

    /// The field `made` mended of `base`'s ([`Made::regrid`], which said what changed: `m`) on
    /// `base`'s texture: the pages and the table that changed sent to the card again, what the
    /// frame asks of the field taken anew. Its banks show as `base`'s did.
    pub fn mended(base: &Field, made: &Made, m: &Mended) -> Field {
        base.patch(made, &m.pages);
        if m.table {
            let mut bytes = Vec::with_capacity(made.bw * made.bh * 4);
            for y in 0..made.bh {
                let s = y * made.tex_w * 4;
                bytes.extend_from_slice(&made.bytes[s..s + made.bw * 4]);
            }
            let img = Image { bytes, width: made.bw as u16, height: made.bh as u16 };
            base.texture.update_part(&img, 0, 0, made.bw as i32, made.bh as i32);
        }
        Field {
            texture: base.texture.clone(),
            px: made.px,
            size: vec2(made.w as f32, made.h as f32),
            layout: vec2(made.cols as f32, made.bh as f32),
            wet_of: made.wet_of.clone(),
            wet: made.wet.clone(),
            bw: made.bw,
            detail_from: base.detail_from,
            surf: made.surf,
        }
    }

    /// Every texel of the field as the card holds it (read back: slow; for tests), row by row, both
    /// halves ([`Made::texel`]): what the shader finds through the table and the pages.
    pub fn texels_on_card(&self) -> Vec<[u8; 8]> {
        let img = self.texture.get_texture_data();
        let tex_w = img.width as usize;
        let b = &img.bytes;
        let (w, h) = (self.size.x as usize, self.size.y as usize);
        let (cols, bh) = (self.layout.x as usize, self.layout.y as usize);
        let at = |x: usize, y: usize| {
            let l = (y * tex_w + x) * 4;
            [b[l], b[l + 1], b[l + 2], b[l + 3]]
        };
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let t = at(x / BLOCK, y / BLOCK);
                let p = t[0] as usize | (t[1] as usize) << 8;
                let (ox, oy) = ((p % cols) * 2 * PAGE, bh + (p / cols) * PAGE);
                let (l, r) = (at(ox + 1 + x % BLOCK, oy + 1 + y % BLOCK), at(ox + PAGE + 1 + x % BLOCK, oy + 1 + y % BLOCK));
                out.push([l[0], l[1], l[2], l[3], r[0], r[1], r[2], r[3]]);
            }
        }
        out
    }

    fn wet_at(&self, x: usize, y: usize) -> bool {
        let k = self.wet_of[(y / BLOCK) * self.bw + x / BLOCK];
        k != NONE && self.wet[k as usize][y % BLOCK] >> (x % BLOCK) & 1 == 1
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
        let (w, h) = (self.size.x as usize, self.size.y as usize);
        let x0 = ((lo.x / self.px).floor().max(0.0) as usize).min(w);
        let y0 = ((lo.y / self.px).floor().max(0.0) as usize).min(h);
        let x1 = ((hi.x / self.px).ceil().max(0.0) as usize + 1).min(w);
        let y1 = ((hi.y / self.px).ceil().max(0.0) as usize + 1).min(h);
        for by in (y0 / BLOCK)..y1.div_ceil(BLOCK) {
            for bx in (x0 / BLOCK)..x1.div_ceil(BLOCK) {
                if self.wet_of[by * self.bw + bx] == NONE {
                    continue;
                }
                for y in (by * BLOCK).max(y0)..(by * BLOCK + BLOCK).min(y1) {
                    for x in (bx * BLOCK).max(x0)..(bx * BLOCK + BLOCK).min(x1) {
                        if self.wet_at(x, y) && inside(vec2(x as f32 + 0.5, y as f32 + 0.5) * self.px) {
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
        let b = self.px * BLOCK as f32;
        let bh = self.wet_of.len() / self.bw.max(1);
        let x0 = ((view.x / b).floor() - 1.0).max(0.0) as usize;
        let y0 = ((view.y / b).floor() - 1.0).max(0.0) as usize;
        let x1 = (((view.right() / b).ceil() + 1.0).max(0.0) as usize).min(self.bw);
        let y1 = (((view.bottom() / b).ceil() + 1.0).max(0.0) as usize).min(bh);
        (y0..y1).any(|y| (x0..x1).any(|x| self.wet_of[y * self.bw + x] != NONE))
    }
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
                let (a, n) = heights(include_bytes!("../../../water/ripples_a.png"));
                let (b, nb) = heights(include_bytes!("../../../water/ripples_b.png"));
                let (foam, nf) = heights(include_bytes!("../../../water/foam.png"));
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
/// texel, a field is there), (the field's texels across and down, the wind's way x, z), (the sky
/// overhead, the glint's strength), (the sky at the horizon, the night 0..1), (outdoors, how much the
/// water is lifted at night and at dusk, the field's pages a row, the row its pages start at), (the
/// wind's strength 0..1, -, -, the map has a sea with surf). The wind (`wind`: as it blows, calm
/// indoors) also sways the trees (`scene3d`'s `swayed`).
pub fn globals(pass: Pass, hour: f32, outdoor: bool, rain: f32, wind: crate::map::Wind, field: Option<&Field>) -> [[f32; 4]; 6] {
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
    // (`there`: 0 without a field, else 1 and how much of its banks show: 1 to 2.)
    let detail = |f: &Field| ((get_time() - f.detail_from) / DETAIL_FADE).clamp(0.0, 1.0) as f32;
    let (px, size, layout, there) = field.map_or((8.0, Vec2::ONE, Vec2::ONE, 0.0), |f| (f.px, f.size, f.layout, 1.0 + detail(f)));
    let way = wind.dir();
    let surf = field.is_some_and(|f| f.surf);
    [
        [pass as u8 as f32, rain, px, there],
        [size.x, size.y, way.x, way.y],
        [zen[0], zen[1], zen[2], glint],
        [hor[0], hor[1], hor[2], 1.0 - day],
        [outdoor as u8 as f32, lift, layout.x, layout.y],
        [wind.strength.clamp(0.0, 1.0), 0.0, 0.0, surf as u8 as f32],
    ]
}
