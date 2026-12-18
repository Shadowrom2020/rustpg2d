//! Ink sketches of 3D poses: the bestiary's pictures on parchment. A pose is rendered whole and
//! larger than the game draws it ([`super::model::Models::still`]: its colours without light,
//! its normals, its depth), then drawn over in ink by [`ink`] on the CPU: an outline, pressed
//! harder on the side away from the light; lines where one part stands in front of another (a
//! leg before the body, a wing over the back) and between its colour areas (not the steps of a
//! striped or mottled texture's own pattern); hatching in its shadows, the lines thicker the
//! deeper the shadow; small dark marks (eyes, brows, a mouth, nostrils) drawn. No
//! colour: the ink alone, its strength in the picture's alpha, tinted with the skin's ink when
//! drawn. [`fit`] places a pose in a frame by what it draws.

use gfx::prelude::*;

use super::model::{Gear, Models, PoseReq};
use crate::defs::{Appearance, Database};
use crate::entity::Facing;

/// Where the light comes from (as the game's models are lit: high in the north-west).
pub const LIGHT: Vec3 = Vec3::new(-0.45, 0.75, 0.55);

/// How a sketch is drawn: in picture pixels of the supersampled rendering.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
    /// The picture is rendered this many times larger than shown (the lines come out smooth when
    /// it is shrunk).
    pub ss: u32,
    /// The outline's width on the lit side and on the side away from the light.
    pub outline: (f32, f32),
    /// The inner lines' width.
    pub inner: f32,
    /// The hatching's spacing and its lines' widest width.
    pub hatch: (f32, f32),
    /// A step in depth larger than this many pixels draws a line.
    pub depth_step: f32,
    /// A colour step (0..1 per channel, Euclidean) larger than this draws a line…
    pub colour_step: f32,
    /// …when it is also this many times larger than the colours' spread round it (a striped or
    /// mottled texture's own steps are about as large as its spread; an edge between two areas
    /// is about twice as large), and not where such steps crowd ([`PATTERN_LINES`]). 0: every
    /// step.
    pub pattern: f32,
    /// A small dark mark (an eye, a brow, a mouth) is inked when it is this many times deeper
    /// than the texture's grain round it (the mean step of lightness from a pixel to its
    /// neighbours, each counted at most [`GRAIN_STEP`]): an eye on smooth skin is, a speck of a
    /// mottled hide isn't; nor are marks where they crowd ([`PATTERN_MARKS`]). 0: every mark.
    pub mark: f32,
}

impl Pen {
    /// The bestiary's pen at `ss` times the shown size.
    pub fn page(ss: u32) -> Pen {
        let s = ss as f32;
        Pen { ss, outline: (1.3 * s, 2.3 * s), inner: 0.95 * s, hatch: (3.6 * s, 0.9 * s), depth_step: 5.0 * s, colour_step: 0.3, pattern: 1.5, mark: 14.0 }
    }
}

/// The ink of a sketch: `w` x `h` (the shown size), the ink's strength per pixel (0..255).
#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    pub w: u32,
    pub h: u32,
    pub alpha: Vec<u8>,
}

impl Ink {
    /// A picture of it: white with the ink's strength as alpha (tinted when drawn).
    pub fn image(&self) -> Image {
        let mut bytes = Vec::with_capacity(self.alpha.len() * 4);
        for a in &self.alpha {
            bytes.extend_from_slice(&[255, 255, 255, *a]);
        }
        Image { width: self.w as u16, height: self.h as u16, bytes }
    }

    /// The rectangle of pixels with ink (x, y, w, h), or None when it is blank.
    pub fn inked(&self) -> Option<[u32; 4]> {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.alpha[(y * self.w + x) as usize] > 8 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        (x0 <= x1).then(|| [x0, y0, x1 - x0 + 1, y1 - y0 + 1])
    }
}

/// The squared distance from every pixel to the nearest pixel where `seed` is true (exact, by
/// Felzenszwalb and Huttenlocher's two passes); more than the picture's diagonal where there is
/// none.
pub fn distance_sq(seed: &[bool], w: usize, h: usize) -> Vec<f32> {
    let far = (2 * (w + h) * (w + h)) as f64;
    let mut d: Vec<f64> = seed.iter().map(|&s| if s { 0.0 } else { far }).collect();
    let n = w.max(h);
    let (mut f, mut out, mut v, mut z) = (vec![0.0f64; n], vec![0.0f64; n], vec![0usize; n], vec![0.0f64; n + 1]);
    for x in 0..w {
        for y in 0..h {
            f[y] = d[y * w + x];
        }
        envelope(&f[..h], &mut out, &mut v, &mut z);
        for y in 0..h {
            d[y * w + x] = out[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..(y + 1) * w]);
        envelope(&f[..w], &mut out, &mut v, &mut z);
        d[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
    }
    d.into_iter().map(|x| x as f32).collect()
}

/// One dimension of [`distance_sq`]: `out[q]` = the least `(q - p)² + f[p]` (the lower envelope
/// of the parabolas rooted at the samples).
fn envelope(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let meet = |q: usize, p: usize| ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s = meet(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = meet(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        *o = (q as f64 - p as f64).powi(2) + f[p];
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `v` (`w` x `h`) blurred: a box of `r` pixels each way, twice (close to a Gaussian).
fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = v.to_vec();
    let mut b = vec![0.0f32; v.len()];
    let k = (2 * r + 1) as f32;
    for _ in 0..2 {
        for y in 0..h {
            let row = &a[y * w..(y + 1) * w];
            for x in 0..w {
                let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
                b[y * w + x] = row[x0..=x1].iter().sum::<f32>() / k;
            }
        }
        for x in 0..w {
            for y in 0..h {
                let (y0, y1) = (y.saturating_sub(r), (y + r).min(h - 1));
                a[y * w + x] = (y0..=y1).map(|t| b[t * w + x]).sum::<f32>() / k;
            }
        }
    }
    a
}

/// A line `width` wide along the pixels a distance field (squared) is measured from: its
/// coverage at a pixel `d2` away.
fn stroke(d2: f32, width: f32) -> f32 {
    (width / 2.0 + 0.5 - d2.sqrt()).clamp(0.0, 1.0)
}

/// Draws a pose in ink. `albedo`, `normal` and `depth` are [`super::model::Still`]'s pictures
/// (RGBA, `w` x `h`, the same rows), `z_px` its pixels per unit of depth; the result is `pen.ss`
/// times smaller (each side rounded down).
#[allow(clippy::too_many_arguments)]
pub fn ink(albedo: &[u8], normal: &[u8], depth: &[u8], w: usize, h: usize, z_px: f32, pen: Pen) -> Ink {
    let n = w * h;
    let ss = pen.ss.max(1) as usize;
    let covered: Vec<bool> = (0..n).map(|i| albedo.get(i * 4 + 3).is_some_and(|a| *a > 127)).collect();
    // The outline follows the silhouette smoothed a little: a model's small steps (voxels, the
    // pixels of the rendering) don't make it wobble.
    let soft = blur(&covered.iter().map(|&c| if c { 1.0 } else { 0.0 }).collect::<Vec<f32>>(), w, h, ss);
    let inside: Vec<bool> = soft.iter().map(|&v| v >= 0.5).collect();
    let light = LIGHT.normalize();
    let px = |img: &[u8], i: usize, c: usize| img.get(i * 4 + c).copied().unwrap_or(0) as f32 / 255.0;
    let z = |i: usize| px(depth, i, 0) + px(depth, i, 1) / 255.0;
    let lit: Vec<f32> = (0..n)
        .map(|i| {
            let nv = vec3(px(normal, i, 0), px(normal, i, 1), px(normal, i, 2)) * 2.0 - Vec3::ONE;
            if covered[i] { nv.normalize_or_zero().dot(light) } else { 0.5 }
        })
        .collect();
    let lum: Vec<f32> = (0..n).map(|i| if covered[i] { 0.3 * px(albedo, i, 0) + 0.59 * px(albedo, i, 1) + 0.11 * px(albedo, i, 2) } else { 1.0 }).collect();
    // Means round each pixel over what the pose covers (the paper round it doesn't count).
    let cover: Vec<f32> = covered.iter().map(|&c| if c { 1.0 } else { 0.0 }).collect();
    let mean_in = |v: &[f32], r: usize| {
        let (sum, share) = (blur(&v.iter().zip(&cover).map(|(v, c)| v * c).collect::<Vec<f32>>(), w, h, r), blur(&cover, w, h, r));
        sum.iter().zip(share).map(|(s, c)| if c > 1e-3 { s / c } else { 0.0 }).collect::<Vec<f32>>()
    };
    // How rough the colours are round each pixel (their spread): a striped or mottled texture's
    // changes of colour are its pattern, not lines of the form.
    let rough_r = 2 * ss;
    let spread = |v: &[f32]| {
        let (m, m2) = (mean_in(v, rough_r), mean_in(&v.iter().map(|x| x * x).collect::<Vec<f32>>(), rough_r));
        m.iter().zip(m2).map(|(m, m2)| (m2 - m * m).max(0.0)).collect::<Vec<f32>>()
    };
    let raw = |c: usize| (0..n).map(|i| px(albedo, i, c)).collect::<Vec<f32>>();
    let (sr, sg, sb) = (spread(&raw(0)), spread(&raw(1)), spread(&raw(2)));
    let rough: Vec<f32> = (0..n).map(|i| (sr[i] + sg[i] + sb[i]).sqrt()).collect();
    // The colours smoothed for their lines: a texture's speckles draw none.
    let channel = |c: usize| blur(&raw(c), w, h, ss);
    let colours = [channel(0), channel(1), channel(2)];
    // How far each pixel inside is from the outside.
    let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
    let to_out = distance_sq(&outside, w, h);
    // Inner lines: where a nearer part stands in front of a farther one (the line on the nearer
    // part's edge), and where the colours change a lot and more than the texture's own pattern
    // does (on the darker side), not right at the outline.
    let step = pen.depth_step / z_px.max(1e-3);
    let reach = (2 * ss) as i32;
    let (mut edge, mut colour_edge) = (vec![false; n], vec![false; n]);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !covered[i] {
                continue;
            }
            let zi = z(i);
            let near_outline = to_out[i].sqrt() < pen.outline.1 + 2.0 * ss as f32;
            for (dx, dy) in [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)] {
                let (qx, qy) = (x as i32 + dx, y as i32 + dy);
                if qx < 0 || qy < 0 || qx >= w as i32 || qy >= h as i32 {
                    continue;
                }
                let q = qy as usize * w + qx as usize;
                if covered[q] && z(q) - zi > step {
                    edge[i] = true;
                }
                if near_outline {
                    continue;
                }
                let (cx, cy) = (x as i32 + dx * reach, y as i32 + dy * reach);
                if cx < 0 || cy < 0 || cx >= w as i32 || cy >= h as i32 {
                    continue;
                }
                let c = cy as usize * w + cx as usize;
                if !covered[c] {
                    continue;
                }
                let dc = colours.iter().map(|ch| (ch[i] - ch[c]).powi(2)).sum::<f32>().sqrt();
                if dc > pen.colour_step && dc > pen.pattern * rough[i].max(rough[c]) && lum[i] < lum[c] && (z(c) - zi).abs() <= step {
                    colour_edge[i] = true;
                }
            }
        }
    }
    // (A pattern's steps come close together: lines of colour where they are many round a
    // pixel are the texture's stripes or spots, not the edges of its areas.)
    let sparse = |seed: &[bool], most: f32| {
        let share = mean_in(&seed.iter().map(|&e| if e { 1.0 } else { 0.0 }).collect::<Vec<f32>>(), 4 * ss);
        seed.iter().zip(share).map(|(&e, s)| e && s <= most).collect::<Vec<bool>>()
    };
    for (e, c) in edge.iter_mut().zip(sparse(&colour_edge, if pen.pattern > 0.0 { PATTERN_LINES } else { 1.0 })) {
        *e |= c;
    }
    let to_edge = distance_sq(&edge, w, h);
    // Small marks darker than both sides of them (eyes, brows, a mouth, nostrils: a valley of
    // the colours' lightness no wider than a few pixels) are inked, also near the outline (a
    // face is small); the dark specks of a mottled texture are not (round them the lightness
    // wavers from pixel to pixel everywhere: `grain`, the mean of those small steps, each counted
    // at most `GRAIN_STEP`, so a few marks on smooth skin count little), nor are a dark creature
    // or the edge of a dark area (no valley there).
    let near = mean_in(&lum, 1);
    let grain = mean_in(&(0..n).map(|i| if covered[i] { (lum[i] - near[i]).abs().min(GRAIN_STEP) } else { 0.0 }).collect::<Vec<f32>>(), 4 * ss);
    let wide = (2 * ss) as i32;
    let mark: Vec<bool> = (0..n)
        .map(|i| {
            if !covered[i] {
                return false;
            }
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let at = |dx: i32, dy: i32| {
                let (qx, qy) = (x + dx, y + dy);
                let q = (qy.max(0) as usize) * w + qx.max(0) as usize;
                (qx >= 0 && qy >= 0 && qx < w as i32 && qy < h as i32 && covered[q]).then(|| lum[q])
            };
            let mut deep = 0.0f32;
            for (dx, dy) in [(1i32, 0i32), (0, 1), (1, 1), (1, -1)] {
                for d in 1..=wide {
                    if let (Some(p), Some(m)) = (at(dx * d, dy * d), at(-dx * d, -dy * d)) {
                        deep = deep.max(p.min(m) - lum[i]);
                    }
                }
            }
            deep > 0.1 && deep > pen.mark * grain[i]
        })
        .collect();
    // (A lone pixel is a speck of the texture, not a mark.)
    let mark: Vec<bool> = (0..n)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            mark[i] && (y.saturating_sub(1)..(y + 2).min(h)).any(|qy| (x.saturating_sub(1)..(x + 2).min(w)).any(|qx| (qx, qy) != (x, y) && mark[qy * w + qx]))
        })
        .collect();
    let to_mark = distance_sq(&sparse(&mark, if pen.mark > 0.0 { PATTERN_MARKS } else { 1.0 }), w, h);
    // The colours' darkness shades a little too, by the colours of whole areas (a dark cloak),
    // not of a texture's spots.
    let broad = mean_in(&lum, 4 * ss);
    let (hs, hw) = pen.hatch;
    let mut big = vec![0.0f32; n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !inside[i] {
                continue;
            }
            // The outline, wider on the side away from the light (the pen pressed harder).
            let away = smoothstep(0.5, -0.3, lit[i]);
            let ow = pen.outline.0 + (pen.outline.1 - pen.outline.0) * away;
            // (The outline lies inside the pose: its edge is half a pixel past the last pixel in.)
            let d_out = to_out[i].sqrt() - 0.5;
            let mut a = (ow + 0.5 - d_out).clamp(0.0, 1.0);
            a = a.max(stroke(to_edge[i], pen.inner) * 0.95);
            // Hatching in the shadow: diagonal lines, wider the deeper the shadow; crossed where
            // it is darkest. Dark colours shade a little too. Not up to the outline.
            let shade = (smoothstep(0.42, -0.3, lit[i]) + smoothstep(0.35, 0.05, broad[i]) * 0.45).min(1.0);
            if shade > 0.02 && d_out > ow + 1.0 {
                let line = |t: f32| {
                    let m = t.rem_euclid(hs);
                    let d = (m - hs / 2.0).abs();
                    (hw * shade + 0.5 - (hs / 2.0 - d)).clamp(0.0, 1.0)
                };
                let (fx, fy) = (x as f32, y as f32);
                let mut hatch = line(fx + fy);
                if shade > 0.65 {
                    hatch = hatch.max(line(fx - fy) * smoothstep(0.65, 0.9, shade));
                }
                a = a.max(hatch * 0.95);
            }
            a = a.max(stroke(to_mark[i], pen.inner) * 0.95);
            big[i] = a;
        }
    }
    // Shrunk: each shown pixel the mean of its block.
    let s = pen.ss.max(1) as usize;
    let (sw, sh) = (w / s, h / s);
    let mut alpha = vec![0u8; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = 0.0;
            for dy in 0..s {
                for dx in 0..s {
                    sum += big[(y * s + dy) * w + x * s + dx];
                }
            }
            alpha[y * sw + x] = (sum / (s * s) as f32 * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Ink { w: sw as u32, h: sh as u32, alpha }
}

/// The largest step of lightness between neighbours that counts whole for a texture's grain
/// ([`Pen::mark`]).
const GRAIN_STEP: f32 = 0.03;
/// Lines between colours are a pattern where more than this share of the pixels round them are
/// such lines too; dark marks where more than this share are marks.
const PATTERN_LINES: f32 = 0.1;
const PATTERN_MARKS: f32 = 0.2;

/// How the bestiary draws a pose: rendered at this many times the shown size, seen this many
/// degrees from above (lower than the game's view: more of the side shows).
pub const SUPERSAMPLE: u32 = 2;
pub const ELEVATION: f32 = 18.0;
/// At most this many times as large as the game draws it (a rat doesn't grow to a dragon's size)…
pub const MAX_SCALE: f32 = 5.0;
/// …but every creature fills at least this share of the frame (a bat or an imp is no speck; a
/// smaller one is still drawn a little smaller: [`Models::still`]).
pub const LEAST: f32 = 0.6;
/// Clear room round the drawing (shown pixels).
pub const PAD: u32 = 3;
/// The room inside the bestiary page's picture frame (shown pixels).
pub const ROOM: Vec2 = Vec2::new(286.0, 190.0);

/// A creature's sketch: its ink (shown pixels) and where its feet are in it.
#[derive(Clone, Debug)]
pub struct Sketch {
    pub ink: Ink,
    pub feet: Vec2,
}

/// The turn a sketch shows a pose in (degrees from the game's own view of a character facing
/// down), by what it covers in its own units (`size`: across, up, front to back): a body that
/// reaches far from nose to tail for its height and its width from its side, the head to the
/// left and a little toward the viewer (a wolf, a horse, a dragon with its wings and tail); an
/// upright figure or a flat one (a bat) three quarters from the front.
pub fn sketch_yaw(size: Vec3) -> f32 {
    // (The game's view turns every pose by `ISO_TURN` already.)
    let iso = super::model::ISO_TURN.to_degrees();
    if size.z > size.y * 0.6 && size.z > size.x * 0.6 {
        -62.0 - iso
    } else {
        -24.0 - iso
    }
}

/// Makes the sketch of `look` holding and wearing `gear` (drawn `look_size` times its model's
/// size in the game), as large as fits `room` (shown pixels, the clear room included).
/// Renders and reads back from the GPU: make it once and keep it.
pub fn make(models: &Models, db: &Database, look: &Appearance, gear: &Gear, look_size: f32, room: Vec2) -> Option<Sketch> {
    let ss = SUPERSAMPLE;
    let req = PoseReq { look, gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
    let still = models.still(db, &req, &sketch_yaw, ELEVATION, room * ss as f32, MAX_SCALE * look_size * ss as f32, LEAST, PAD * ss)?;
    let (w, h) = (still.albedo.width as usize, still.albedo.height as usize);
    let ink = ink(&still.albedo.bytes, &still.normal.bytes, &still.depth.bytes, w, h, still.z_px, Pen::page(ss));
    Some(Sketch { ink, feet: still.feet / ss as f32 })
}

/// Where a picture `size` (its drawn bounds) goes in `frame`: centred across, its bottom on the
/// frame's bottom less `ground` (its feet on the ground line), and the factor it is shrunk by to
/// fit inside (1 when it fits; never larger).
pub fn fit(size: Vec2, frame: Rect, ground: f32) -> (Rect, f32) {
    let room = vec2(frame.w, frame.h - ground).max(Vec2::splat(1.0));
    let k = (room.x / size.x.max(1e-3)).min(room.y / size.y.max(1e-3)).min(1.0);
    let (w, h) = (size.x * k, size.y * k);
    (Rect::new((frame.x + (frame.w - w) / 2.0).round(), (frame.bottom() - ground - h).round().max(frame.y), w, h), k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_exact() {
        let (w, h) = (9, 7);
        let mut seed = vec![false; w * h];
        seed[3 * w + 4] = true;
        let d = distance_sq(&seed, w, h);
        for y in 0..h {
            for x in 0..w {
                let want = (x as f32 - 4.0).powi(2) + (y as f32 - 3.0).powi(2);
                assert_eq!(d[y * w + x], want, "({x}, {y})");
            }
        }
        seed[0] = true;
        let d = distance_sq(&seed, w, h);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[w + 1], 2.0);
        assert_eq!(d[3 * w + 5], 1.0);
    }

    /// A synthetic pose: a disc lit from the top left (normals of a sphere), a smaller disc in
    /// front of it at the bottom right in another colour, a dark eye.
    fn synthetic(w: usize, h: usize) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (mut a, mut nm, mut z) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        let put = |img: &mut Vec<u8>, i: usize, c: [u8; 4]| img[i * 4..i * 4 + 4].copy_from_slice(&c);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (cx, cy, r) = (w as f32 * 0.45, h as f32 * 0.45, w as f32 * 0.35);
                let (dx, dy) = ((x as f32 - cx) / r, (y as f32 - cy) / r);
                let (fx, fy, fr) = (w as f32 * 0.72, h as f32 * 0.72, w as f32 * 0.16);
                let (ex, ey) = ((x as f32 - fx) / fr, (y as f32 - fy) / fr);
                let sphere = |dx: f32, dy: f32| {
                    let nz = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
                    // (Screen y down is the normal's -y: up is +y in the model.)
                    let n = vec3(dx, -dy, nz) * 0.5 + Vec3::splat(0.5);
                    [(n.x * 255.0) as u8, (n.y * 255.0) as u8, (n.z * 255.0) as u8, 255]
                };
                if ex * ex + ey * ey <= 1.0 {
                    put(&mut a, i, [200, 60, 50, 255]);
                    put(&mut nm, i, sphere(ex, ey));
                    put(&mut z, i, [20, 0, 0, 255]);
                } else if dx * dx + dy * dy <= 1.0 {
                    let eye = (x as f32 - cx + r * 0.4).powi(2) + (y as f32 - cy + r * 0.3).powi(2) < (r * 0.08).powi(2);
                    put(&mut a, i, if eye { [10, 10, 10, 255] } else { [180, 170, 150, 255] });
                    put(&mut nm, i, sphere(dx, dy));
                    put(&mut z, i, [140, 0, 0, 255]);
                }
            }
        }
        (a, nm, z)
    }

    #[test]
    fn a_small_synthetic_pose_is_drawn_in_ink() {
        let (w, h) = (96, 80);
        let (a, nm, z) = synthetic(w, h);
        let ink = ink(&a, &nm, &z, w, h, 400.0, Pen::page(2));
        assert_eq!((ink.w, ink.h), (48, 40));
        let at = |x: u32, y: u32| ink.alpha[(y * ink.w + x) as usize];
        // Nothing outside the pose, and it all lies inside the picture.
        assert_eq!(at(0, 0), 0);
        assert_eq!(at(47, 0), 0);
        let [x, y, iw, ih] = ink.inked().expect("ink");
        assert!(x > 0 && y > 0 && x + iw < 48 && y + ih < 40, "{:?}", ink.inked());
        // The outline: dark on the big disc's left edge (lit) and right edge (shaded, wider).
        let row = 18;
        let left = (0..24).find(|&x| at(x, row) > 0).unwrap();
        assert!(at(left, row) > 120 || at(left + 1, row) > 120, "the left outline: {:?}", (0..12).map(|x| at(x, row)).collect::<Vec<_>>());
        // The lit middle stays paper; the shaded lower right is hatched.
        assert!(at(17, 13) < 40, "the lit side: {}", at(17, 13));
        let shaded: u32 = (27..33).flat_map(|y| (12..22).map(move |x| (x, y))).map(|(x, y)| at(x, y) as u32).sum();
        let lit: u32 = (6..12).flat_map(|y| (18..28).map(move |x| (x, y))).map(|(x, y)| at(x, y) as u32).sum();
        assert!(shaded > 1000 && lit < 200, "the shadow is hatched: {shaded}, the light side not: {lit}");
        // The small disc in front draws a line where it overlaps the big one (its top left edge).
        let front_edge = (19..24).flat_map(|y| (28..38).map(move |x| (x, y))).map(|(x, y)| at(x, y)).max().unwrap();
        assert!(front_edge > 150, "the nearer part's edge: {front_edge}");
        // The eye is filled.
        let (ex, ey) = ((96.0 * 0.45 - 96.0 * 0.35 * 0.4) / 2.0, (80.0 * 0.45 - 96.0 * 0.35 * 0.3) / 2.0);
        assert!(at(ex as u32, ey as u32) > 150, "the eye: {}", at(ex as u32, ey as u32));
    }

    /// A lit, flat square whose colour is `paint(x, y)`.
    fn flat(w: usize, h: usize, paint: &dyn Fn(usize, usize) -> [u8; 4]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (mut a, mut nm, mut z) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        let n = LIGHT.normalize() * 0.5 + Vec3::splat(0.5);
        for y in 8..h - 8 {
            for x in 8..w - 8 {
                let i = (y * w + x) * 4;
                a[i..i + 4].copy_from_slice(&paint(x, y));
                nm[i..i + 4].copy_from_slice(&[(n.x * 255.0) as u8, (n.y * 255.0) as u8, (n.z * 255.0) as u8, 255]);
                z[i..i + 4].copy_from_slice(&[100, 0, 0, 255]);
            }
        }
        (a, nm, z)
    }

    #[test]
    fn a_striped_texture_draws_no_stripes_but_a_face_has_its_marks() {
        let (w, h) = (96, 80);
        // Stripes and mottles of a light and a dark brown, a few pixels each (a hide's pattern):
        // a pen that drew every colour step draws them; the bestiary's doesn't.
        let (a, nm, z) = flat(w, h, &|x, y| if (x / 6 + (y / 7) % 2) % 2 == 0 { [210, 170, 120, 255] } else { [70, 50, 30, 255] });
        let inner = |pen: Pen| {
            let striped = ink(&a, &nm, &z, w, h, 400.0, pen);
            (10..30).flat_map(|y| (10..38).map(move |x| (x, y))).map(|(x, y)| striped.alpha[(y * striped.w + x) as usize] as u32).sum::<u32>()
        };
        let (every, page) = (inner(Pen { pattern: 0.0, mark: 0.0, ..Pen::page(2) }), inner(Pen::page(2)));
        assert!(every > 20 * 28 * 40 && page < every / 4, "the stripes: {page} (every step: {every})");
        // Smooth skin with two small dark eyes and a mouth: each is inked.
        let eye = |x: usize, y: usize| (30..34).contains(&y) && ((30..35).contains(&x) || (56..61).contains(&x)) || (50..52).contains(&y) && (38..56).contains(&x);
        let (a, nm, z) = flat(w, h, &|x, y| if eye(x, y) { [60, 40, 35, 255] } else { [225, 180, 150, 255] });
        let face = ink(&a, &nm, &z, w, h, 400.0, Pen::page(2));
        let at = |x: u32, y: u32| face.alpha[(y * face.w + x) as usize];
        assert!(at(16, 15) > 100 && at(29, 15) > 100 && at(23, 25) > 100, "the eyes and the mouth: {} {} {}", at(16, 15), at(29, 15), at(23, 25));
        assert!(at(23, 20) < 20, "the skin between them: {}", at(23, 20));
    }

    #[test]
    fn a_blank_picture_has_no_ink() {
        let (w, h) = (20, 10);
        let blank = vec![0u8; w * h * 4];
        let ink = ink(&blank, &blank, &blank, w, h, 100.0, Pen::page(2));
        assert_eq!(ink.inked(), None);
        assert_eq!(ink.image().bytes.len(), 10 * 5 * 4);
    }

    #[test]
    fn a_pose_is_fitted_into_its_frame() {
        let frame = Rect::new(100.0, 50.0, 280.0, 190.0);
        // Fits: kept as it is, centred, standing on the ground line.
        let (r, k) = fit(vec2(120.0, 90.0), frame, 10.0);
        assert_eq!(k, 1.0);
        assert_eq!((r.x, r.bottom()), (180.0, 230.0));
        // Too wide (a dragon's wings) or too tall: shrunk until it fits, never cut.
        for size in [vec2(900.0, 200.0), vec2(150.0, 600.0), vec2(280.0, 180.0), vec2(1.0, 1.0)] {
            let (r, k) = fit(size, frame, 10.0);
            assert!(k <= 1.0 && r.x >= frame.x - 0.5 && r.y >= frame.y - 0.5 && r.right() <= frame.right() + 0.5 && r.bottom() <= frame.bottom() + 0.5, "{size:?} -> {r:?}");
        }
    }
}
