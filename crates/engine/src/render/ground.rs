//! Draws a map's painted ground ([`crate::ground`]) with a shader: each chunk's cells go to the
//! GPU as a small texture (the cell value in the red channel), the materials' textures as one
//! atlas (with mipmaps), and the shader shapes the edges per material every frame (wide soft
//! fades wandering with noise, or straight edges along the cells; priority and rims where
//! materials meet; flowing water and animation frames). Each material's texture is sampled
//! filtered at its own density ([`MaterialDef::texels`]), wrapping inside its slot of the atlas,
//! at the mipmap level the view's scale asks for, and its repetition is broken up by a second,
//! shifted copy blended in by large-scale noise and a slow variation of its brightness. No big
//! pictures are baked: editing a cell re-uploads one 132 x 132 texture. A material may add a second
//! texture in soft patches and a detail picture multiplied over it at a large scale (both in the
//! atlas), and a shore fade toward a colour near its border: the cell textures then hold each
//! cell's distance to its material's border in green ([`crate::ground::distances_inside`]).
//!
//! WGSL. No texture arrays (the materials' textures differ in size, from 64 px to 1,024 px with
//! animation frames side by side, and an array's layers are all one size; the atlas filters by hand
//! inside each slot, so no slot bleeds into the next, and shows no seam); the material table is a
//! texture.

use std::collections::HashMap;

use gfx::prelude::*;

use crate::defs::Database;
use crate::ground::{Edge, MaterialDef, CELL, CHUNK_CELLS, MAX_MATERIALS};
use crate::map::Map;

/// Side of a cell texture: a chunk's cells and a border of two of its neighbours' cells.
const SIDE: u32 = CHUNK_CELLS + 4;
/// The largest slot of a material in the atlas (its texture, animation frames side by side and in
/// rows as many as fit): a 1024 px painted texture.
const SLOT_MAX: u32 = 1024;
/// Slots start on multiples of this many pixels (the table stores their place in these units).
const SLOT_UNIT: u32 = 32;
/// The atlas's mipmap levels (frames are multiples of 8 px: three halvings stay whole).
const LEVELS: u32 = 4;
/// Width of the material table texture (cell values 0..=MAX_MATERIALS) and its rows.
const INFO_W: u32 = 128;
const INFO_ROWS: u32 = 16;
/// Cell textures kept (least recently drawn ones go first).
const MAX_CHUNKS: usize = 256;

/// The ground's own functions (WGSL), shared by the 2D shader and the 3D scene's (`scene3d.rs`):
/// `ground_at(local)`, the ground's colour (not premultiplied; clear where there is none) at
/// point `local` of a chunk (world pixels from its corner). They read `u.Origin` (the chunk's
/// corner, world pixels), `u.AtlasPx` (the atlas's size), `u._Time.x` (seconds), the chunk's
/// cell texture as `Texture` / `TextureSampler` and `Atlas`, `Info`, `Noise` with their samplers.
macro_rules! ground_wgsl {
    () => {
        r#"
const CELL: f32 = 8.0;
const CELLS: f32 = 128.0;
const SIDE: f32 = 132.0;
const LEVELS: f32 = 4.0;

// GLSL's mod: the result has the sign of y.
fn fmod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn fmod2(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> {
    return x - y * floor(x / y);
}

// The cell at chunk cell `c0` (-2..=CELLS + 1: the texture has two cells of the neighbours round
// the chunk's own): its value in red, its distance to its material's border in green (quarter
// cells, a byte; materials with a shore only).
fn cellTex(c0: vec2<f32>) -> vec4<f32> {
    let c = clamp(c0, vec2<f32>(-2.0), vec2<f32>(CELLS + 1.0));
    return textureSampleLevel(Texture, TextureSampler, (c + 2.5) / SIDE, 0.0);
}

fn cellAt(c0: vec2<f32>) -> f32 {
    return floor(cellTex(c0).r * 255.0 + 0.5);
}

fn info(v: f32, row: f32) -> vec4<f32> {
    return textureSampleLevel(Info, InfoSampler, vec2<f32>((v + 0.5) / 128.0, (row + 0.5) / 16.0), 0.0);
}

fn byte8(x: f32) -> f32 {
    return floor(x * 255.0 + 0.5);
}

fn noiseAt(f: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(Noise, NoiseSampler, (fmod2(f, vec2<f32>(64.0)) + 0.5) / 64.0, 0.0).rg;
}

// Smooth value noise (two channels, -0.5..0.5), one noise texel per unit of `p`.
fn noise(p: vec2<f32>) -> vec2<f32> {
    let f = floor(p);
    var t = p - f;
    t = t * t * (3.0 - 2.0 * t);
    let a = noiseAt(f);
    let b = noiseAt(f + vec2<f32>(1.0, 0.0));
    let c = noiseAt(f + vec2<f32>(0.0, 1.0));
    let d = noiseAt(f + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y) - 0.5;
}

fn isCell(c: vec2<f32>, v: f32) -> f32 {
    return select(0.0, 1.0, cellAt(c) == v);
}

// Texel `q` (whole, of mipmap level `lvl`) of the frame at `base` (level-0 pixels of the atlas)
// `size` pixels large, wrapped inside the frame.
fn fetch(base: vec2<f32>, q: vec2<f32>, size: vec2<f32>, lvl: f32) -> vec4<f32> {
    let k = exp2(lvl);
    let at = base / k + fmod2(q, size / k);
    return textureSampleLevel(Atlas, AtlasSampler, (at + 0.5) / (u.AtlasPx / k), lvl);
}

// The frame at point `p` (level-0 texels), filtered by hand at level `lvl` (the atlas's own
// filtering would reach into the next slot instead of wrapping).
fn filtered(base: vec2<f32>, p: vec2<f32>, size: vec2<f32>, lvl: f32) -> vec4<f32> {
    let q = p / exp2(lvl) - 0.5;
    let f = floor(q);
    let t = q - f;
    let a = fetch(base, f, size, lvl);
    let b = fetch(base, f + vec2<f32>(1.0, 0.0), size, lvl);
    let c = fetch(base, f + vec2<f32>(0.0, 1.0), size, lvl);
    let d = fetch(base, f + vec2<f32>(1.0, 1.0), size, lvl);
    return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}

// Material `v`'s texture at world point `world`; `fw`: world pixels per screen pixel.
fn texel(v: f32, world: vec2<f32>, fw: f32) -> vec4<f32> {
    let i0 = info(v, 0.0);
    let i3 = info(v, 3.0);
    let i4 = info(v, 4.0);
    let size = vec2<f32>(byte8(i0.z), byte8(i0.w)) * 8.0;
    let base = vec2<f32>(byte8(i0.x), byte8(i0.y)) * 32.0;
    let slot = byte8(i4.y) * 8.0;
    let density = max(byte8(i4.x) / 16.0, 0.0625);
    let flow = vec2<f32>(byte8(i3.x), byte8(i3.y)) - 128.0;
    // Animation: the frame of the clock, laid out in rows of as many as fit in the slot.
    let frames = byte8(i3.z);
    var k = 0.0;
    if (frames > 1.0) {
        k = fmod(floor(u._Time.x * byte8(i3.w) / 10.0), frames);
    }
    let cols = max(floor(slot / size.x), 1.0);
    let frame = base + vec2<f32>(fmod(k, cols), floor(k / cols)) * size;
    // The mipmap level of as many texels as a screen pixel covers.
    let lvl = clamp(floor(log2(max(fw * density, 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
    let p = world * density - fmod2(flow * u._Time.x * density, size);
    var col = filtered(frame, p, size, lvl);
    // Its repetition broken up: a second copy, shifted (and mirrored where nothing flows),
    // blended in by noise a few repeats wide, and its brightness varying slowly.
    if (byte8(i4.z) > 0.5) {
        var p2 = p + size * vec2<f32>(0.5, 0.31);
        if (flow.x == 0.0 && flow.y == 0.0) {
            p2 = vec2<f32>(-p.x, p.y) + size * vec2<f32>(0.37, 0.5);
        }
        let m = smoothstep(-0.16, 0.16, noise(world / 90.0).x);
        if (m > 0.002) {
            col = mix(col, filtered(frame, p2, size, lvl), m);
        }
        col = vec4<f32>(col.rgb * (1.0 + noise(world / 230.0).y * 0.16), col.a);
    }
    // A second picture in soft patches (row 5: its place; row 7: the patches' size in quarter
    // tiles and the share it takes), covering what a repeat of the first covers.
    let i5 = info(v, 5.0);
    if (i5.z > 0.0) {
        let i7 = info(v, 7.0);
        let share = i7.y;
        let spot = max(byte8(i7.x), 1.0) * 8.0;
        let pn = noise(world / spot + vec2<f32>(23.17, 41.53)).x + noise(world / (spot * 0.37) + vec2<f32>(7.31, 3.97)).y * 0.4;
        let t = (0.5 - share) * 0.8;
        var m = smoothstep(t - 0.2, t + 0.2, pn);
        if (share > 0.996) {
            m = 1.0;
        }
        if (m > 0.002) {
            let size2 = vec2<f32>(byte8(i5.z), byte8(i5.w)) * 8.0;
            let base2 = vec2<f32>(byte8(i5.x), byte8(i5.y)) * 32.0;
            let r = size2 / size;
            let lvl2 = clamp(floor(log2(max(fw * density * max(r.x, r.y), 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
            col = mix(col, filtered(base2, p * r + size2 * vec2<f32>(0.37, 0.61), size2, lvl2), m);
        }
    }
    // A detail picture multiplied over it, mid grey changing nothing (row 6: its place; row 7:
    // the tiles it covers).
    let i6 = info(v, 6.0);
    if (i6.z > 0.0) {
        let size3 = vec2<f32>(byte8(i6.z), byte8(i6.w)) * 8.0;
        let base3 = vec2<f32>(byte8(i6.x), byte8(i6.y)) * 32.0;
        let dd = size3.x / (max(byte8(info(v, 7.0).z), 1.0) * 32.0);
        let lvl3 = clamp(floor(log2(max(fw * dd, 1e-4)) + 0.5), 0.0, LEVELS - 1.0);
        let grey = filtered(base3, world * dd, size3, lvl3).rgb;
        col = vec4<f32>(col.rgb * grey * 2.0, col.a);
    }
    return col;
}

// Material `v`'s colour `col` turned toward its shore's colour (row 8: the colour and how far it
// reaches in sixteenths of a tile; row 9: its strength) by how close its border is (`d`, world
// pixels): fully at the border, nothing at the shore's width and beyond.
fn shore(v: f32, col: vec4<f32>, d: f32) -> vec4<f32> {
    let s = info(v, 8.0);
    if (s.a <= 0.0) {
        return col;
    }
    let reach = byte8(s.a) / 16.0 * 32.0;
    // (Falling off fast near the border and slowly at the width's end: a narrow brook keeps
    // its own colour in the middle, and the fade has no edge where it ends.)
    let x = 1.0 - clamp(d / reach, 0.0, 1.0);
    let k = x * x * info(v, 9.0).x;
    return vec4<f32>(mix(col.rgb, s.rgb, k), col.a);
}

// Cubic B-spline weights of the four cells around a point `t` (0..1) of the way from one cell's
// middle to the next one's.
fn bspline(t: f32) -> vec4<f32> {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4<f32>(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}

// Weights of a bell (a Gaussian 0.9 cells wide) at the five cells -2..2 from the nearest one,
// `t` (-0.5..0.5) of a cell from its middle; they add up to one.
fn bell(t: f32) -> array<f32, 5> {
    var w: array<f32, 5>;
    var sum = 0.0;
    for (var i = 0; i < 5; i++) {
        let d = f32(i - 2) - t;
        w[i] = exp(-d * d / 1.62);
        sum += w[i];
    }
    for (var i = 0; i < 5; i++) {
        w[i] = w[i] / sum;
    }
    return w;
}

// How much of the area round grid point `g` (cells, from the middle of the chunk's first one)
// material `v` holds, weighed by a bell over the 5 x 5 cells round the nearest one (inside the
// chunk texture's border of two cells).
fn roundShare(g: vec2<f32>, v: f32) -> f32 {
    let n = floor(g + 0.5);
    let wx = bell(g.x - n.x);
    let wy = bell(g.y - n.y);
    var s = 0.0;
    for (var j = 0; j < 5; j++) {
        for (var i = 0; i < 5; i++) {
            s += wx[i] * wy[j] * isCell(n + vec2<f32>(f32(i - 2), f32(j - 2)), v);
        }
    }
    return s;
}

fn ground_at(local: vec2<f32>) -> vec4<f32> {
    let world = u.Origin + local;
    // World pixels per screen pixel (the textures' mipmap level).
    let fw = sqrt(length(dpdx(world)) * length(dpdy(world)));
    let g = local / CELL - 0.5;
    let c = floor(g);
    let wx = bspline(g.x - c.x);
    let wy = bspline(g.y - c.y);
    // The 4 x 4 cells around: one material everywhere draws it plainly. The distances to the
    // border of materials with a shore, smoothed by the same weights (world pixels).
    var vals: array<f32, 16>;
    var same = true;
    var depth = 0.0;
    for (var j = 0; j < 4; j++) {
        for (var i = 0; i < 4; i++) {
            let ct = cellTex(c + vec2<f32>(f32(i - 1), f32(j - 1)));
            let v = floor(ct.r * 255.0 + 0.5);
            depth += wx[i] * wy[j] * ct.g * 510.0;
            vals[j * 4 + i] = v;
            if (v != vals[0]) {
                same = false;
            }
        }
    }
    if (same) {
        if (vals[0] == 0.0) {
            return vec4<f32>(0.0);
        }
        return surface(vals[0], world, fw, depth);
    }
    // The materials there with how much of the area round the point each covers (smoothly: the
    // cells' B-spline weights, so the fade between two runs half a tile wide), up to six.
    var mv: array<f32, 6>;
    var mw: array<f32, 6>;
    var n = 0;
    for (var k = 0; k < 16; k++) {
        let v = vals[k];
        let w = wx[k % 4] * wy[k / 4];
        var found = false;
        for (var m = 0; m < 6; m++) {
            if (m < n && mv[m] == v) {
                mw[m] += w;
                found = true;
            }
        }
        if (!found && n < 6) {
            mv[n] = v;
            mw[n] = w;
            n++;
        }
    }
    // Drawn from the lowest priority up (no ground lowest of all).
    var pr: array<f32, 6>;
    for (var m = 0; m < 6; m++) {
        if (m < n) {
            if (mv[m] == 0.0) {
                pr[m] = -1.0;
            } else {
                pr[m] = byte8(info(mv[m], 1.0).z) + mv[m] / 256.0;
            }
        }
    }
    var col = vec4<f32>(0.0);
    var last = -1.5;
    var first = true;
    for (var layer = 0; layer < 6; layer++) {
        var best = 1000.0;
        var bi = -1;
        for (var m = 0; m < 6; m++) {
            if (m < n && pr[m] > last && pr[m] < best) {
                best = pr[m];
                bi = m;
            }
        }
        if (bi < 0) {
            break;
        }
        last = best;
        let bv = mv[bi];
        var tex = vec4<f32>(0.0);
        if (bv != 0.0) {
            tex = surface(bv, world, fw, depth);
        }
        // (Mixed premultiplied: a clear texture's colour doesn't show at its edge.)
        tex = vec4<f32>(tex.rgb * tex.a, tex.a);
        if (first) {
            col = tex;
            first = false;
            continue;
        }
        let e = info(bv, 1.0);
        let soft = e.x;
        var a = 0.0;
        if (byte8(soft) == 64.0) {
            // Round: a hard edge where the material's share of the area round the point is a
            // half, the share taken wider than the B-spline's (a bell of the 5 x 5 cells round
            // the nearest one), so the cells' steps smooth into curves (diagonals are lines,
            // corners a little rounded). Soft over about a screen pixel: across a straight edge
            // the share changes by about 0.44 a cell (8 world pixels), so a screen pixel is about
            // fw * 0.055 of it. The rim is a band of its width in world pixels just outside.
            let w = roundShare(g, bv);
            let k = max(fw * 0.028, 0.002);
            a = smoothstep(0.5 - k, 0.5 + k, w);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0) {
                let out = 0.5 - byte8(rim.a) * 0.055;
                let band = smoothstep(out - k, out + k, w) * (1.0 - a);
                col = mix(col, vec4<f32>(rim.rgb, 1.0), band);
            }
        } else if (soft > 0.25 && soft < 0.75) {
            // Straight: the cell under the pixel decides; the rim is a band of the neighbouring
            // cells along the material's cells.
            let cl = floor(local / CELL);
            a = isCell(cl, bv);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0 && a < 0.5) {
                let f = local - cl * CELL;
                let r = min(byte8(rim.a), 4.0);
                var close = 0.0;
                if (f.x < r && cellAt(cl + vec2<f32>(-1.0, 0.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && cellAt(cl + vec2<f32>(1.0, 0.0)) == bv) { close = 1.0; }
                if (f.y < r && cellAt(cl + vec2<f32>(0.0, -1.0)) == bv) { close = 1.0; }
                if (CELL - f.y <= r && cellAt(cl + vec2<f32>(0.0, 1.0)) == bv) { close = 1.0; }
                if (f.x < r && f.y < r && cellAt(cl + vec2<f32>(-1.0, -1.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && f.y < r && cellAt(cl + vec2<f32>(1.0, -1.0)) == bv) { close = 1.0; }
                if (f.x < r && CELL - f.y <= r && cellAt(cl + vec2<f32>(-1.0, 1.0)) == bv) { close = 1.0; }
                if (CELL - f.x <= r && CELL - f.y <= r && cellAt(cl + vec2<f32>(1.0, 1.0)) == bv) { close = 1.0; }
                col = mix(col, vec4<f32>(rim.rgb, 1.0), close);
            }
        } else {
            // Soft: the share of the area, moved by noise where it is between none and all (fine
            // ragged noise by the material's edge noise, and a slow wander), so the edge wanders.
            let w = mw[bi];
            let amp = byte8(e.y) / 32.0;
            let wobble = noise(world / CELL).x * (0.15 + amp * 0.12) + noise(world / 40.0).y * 0.9;
            let ww = clamp(w + wobble * w * (1.0 - w) * 2.0, 0.0, 1.0);
            a = smoothstep(0.15, 0.85, ww);
            let rim = info(bv, 2.0);
            if (rim.a > 0.0) {
                // A material with a rim (water against its shore): a firmer edge, the rim a band
                // of its colour just outside it, its own picture lighter for a little inside.
                let rw = byte8(rim.a) / 16.0;
                a = smoothstep(0.44, 0.58, ww);
                let band = smoothstep(0.5 - rw, 0.5 - rw * 0.25, ww) * (1.0 - a);
                col = mix(col, vec4<f32>(rim.rgb, 1.0), band * 0.8);
                // (Water drawn as water has shallows of its own: `render/water.rs`.)
                if (info(bv, 10.0).r <= 0.0) {
                    let shallow = (1.0 - smoothstep(0.52, 0.95, ww)) * 0.5;
                    tex = vec4<f32>(mix(tex.rgb, tex.rgb * 0.8 + vec3<f32>(0.10, 0.13, 0.11) * tex.a, shallow), tex.a);
                }
            }
        }
        col = mix(col, tex, a);
    }
    if (col.a < 0.01) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(col.rgb / col.a, col.a);
}
"#
    };
}
pub(crate) use ground_wgsl;

/// The ground shader (WGSL; the declarations of uniforms and textures are written in front by
/// `load_material`): [`ground_wgsl`]'s `ground_at` on a chunk's quad, each material's `surface` its
/// texture with its shore fade (water too: only the scene's shader draws it as water,
/// `render/water.rs`).
const SHADER: &str = concat!(
    r#"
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
"#,
    ground_wgsl!(),
    r#"
fn surface(v: f32, world: vec2<f32>, fw: f32, d: f32) -> vec4<f32> {
    return shore(v, texel(v, world, fw), d);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = ground_at(in.uv * CELLS * CELL);
    if (c.a <= 0.0) {
        discard;
    }
    return c * in.color;
}"#
);

/// The ground in view for the 3D scene ([`GroundRenderer::scene_ground`]): the materials' atlas
/// and table, the noise, the atlas's size, and each chunk with its cell texture, its corner and
/// its size (world pixels).
pub struct SceneGround {
    pub atlas: Texture2D,
    pub info: Texture2D,
    pub noise: Texture2D,
    pub atlas_px: Vec2,
    pub chunks: Vec<(Texture2D, Vec2, Vec2)>,
    /// The map's water field (`render::water`; whether its water is in the picture:
    /// [`super::water::Field::shown`]). None without water, or while it is being made.
    pub water: Option<std::rc::Rc<super::water::Field>>,
    /// The map's chasms ([`super::chasm`]): their walls and floors. None without a chasm material.
    pub chasm: Option<std::rc::Rc<super::chasm::Drawn>>,
}

/// The ground shader, the material atlas and table of the map being drawn, and the chunks'
/// cell textures.
#[derive(Default)]
pub struct GroundRenderer {
    material: Option<Material>,
    failed: bool,
    noise: Option<Texture2D>,
    /// What the atlas was built from: the map's material list, their definitions, the assets.
    built: Option<AtlasKey>,
    /// The atlas being made on a thread for another texture detail ([`super::detail`]: the window,
    /// the view or the option changed), the one before drawn until it is ready.
    remaking: Option<(AtlasKey, std::thread::JoinHandle<AtlasMade>)>,
    /// The atlas made for another texture detail, being sent to the card a part a frame
    /// ([`Upload`]), the one before drawn until it is all there.
    uploading: Option<Upload>,
    /// What the drawn atlas's pictures were reduced by ([`Measure`]): another plan that leaves out
    /// the same levels takes it as it is.
    measures: Vec<Measure>,
    atlas: Option<(Texture2D, Texture2D, Vec2)>,
    /// Atlases on the card besides the one drawn with: made ahead for a map about to be entered
    /// ([`GroundRenderer::adopt`]), or the one of the map left (the way back).
    ready: Vec<Ready>,
    /// Map identity of the cell textures (name, size).
    map_key: (String, u32, u32),
    chunks: HashMap<(u32, u32), Chunk>,
    frame: u64,
    /// How many cells from its border each cell value's shore reaches (0 = none), as the cell
    /// textures were made with.
    shores: Vec<u8>,
    /// Which cell values lie over their neighbours ([`MaterialDef::lies_over`]), as the cell
    /// textures were made with.
    overs: Vec<bool>,
    /// What the water field is made from ([`super::water::Kinds`]: by cell value, the water, the
    /// decks, the beds), for the map's materials as last prepared.
    kinds: Option<std::rc::Rc<super::water::Kinds>>,
    /// The map's water field as drawn ([`Water`]).
    water: Option<Water>,
    /// Water fields kept beside it (the newest last, at most [`KEEP_WATER`]): one made ahead for a
    /// map about to be entered ([`GroundRenderer::prepare_water`]), the last map's (the way back).
    water_kept: Vec<Water>,
    /// Water fields being made on threads (at most one a map).
    water_jobs: Vec<WaterJob>,
    /// A field asked for is waited for instead of drawing without it meanwhile (pictures of a map).
    water_wait: bool,
    /// Fields are kept with what they are made of, so that a change of the ground mends them
    /// ([`GroundRenderer::mend_water`]: the editor's map view).
    water_mend: bool,
    /// The map's chasms, made again where its ground changes ([`super::chasm::Chasms`]).
    chasms: super::chasm::Chasms,
}

/// What a [`GroundRenderer`] holds (bytes).
#[derive(Clone, Copy, Debug, Default)]
pub struct GroundHeld {
    pub ground_gpu: usize,
    pub water_cpu: usize,
    pub water_gpu: usize,
}

/// Water fields kept beside the map's own.
const KEEP_WATER: usize = 2;

/// What a water field is made of: the map, the kinds of its cell values, its ground (which one and
/// its last edit: [`crate::ground::Ground::edition`]), the places of its decorations.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WaterKey {
    map: String,
    kinds: u64,
    ground: (u64, u64),
    decor: u64,
}

/// The key of a field being mended: no map's decorations are those.
const MENDING: u64 = 0;

/// A map's water field made ([`GroundRenderer::water_field`]): what it was made of, the field on the
/// card (None: the map has no water), and what mends it when the map's decorations move (kept once
/// they did: [`super::water::Made::restand`]) or its ground changes (kept with what it was made of
/// when the renderer mends: [`super::water::Made::regrid`]).
struct Water {
    key: WaterKey,
    field: Option<std::rc::Rc<super::water::Field>>,
    made: Option<Box<super::water::Made>>,
}

/// A water field being made on a thread: what it is made of, its coarse field once that arrived,
/// the field it mends (none: made anew), whether what mends it is to be kept, how it is made (the
/// `water_ready` line's `kind=`), when it started.
struct WaterJob {
    key: WaterKey,
    rx: std::sync::mpsc::Receiver<WaterOut>,
    coarse: Option<std::rc::Rc<super::water::Field>>,
    base: Option<std::rc::Rc<super::water::Field>>,
    keep: bool,
    kind: &'static str,
    started: f64,
}

/// What a water job sends: the coarse field first (a large map), then the field (None: no water),
/// or the field mended and its pages that changed (round decorations that moved), or the field
/// mended for its ground and what changed; `Again`: it couldn't be mended.
enum WaterOut {
    Coarse(super::water::Made),
    Done(Option<super::water::Made>),
    Mended(Box<super::water::Made>, Vec<u32>),
    Regridded(Box<super::water::Made>, super::water::Mended),
    Again,
}

/// What the water field of `map` is made of (the map, the kinds of its cell values, its ground's
/// edition; the places of its decorations), as a key: the ground's part a comparison, the
/// decorations' a fast hash of their places (a map's decorations have no edition of their own).
fn water_key(map: &Map, kinds: &super::water::Kinds) -> WaterKey {
    // (FNV-1a over words.)
    let mix = |h: u64, v: u64| (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
    let mut k = 0xcbf2_9ce4_8422_2325u64;
    for i in 0..256 {
        k = mix(k, kinds.water[i] as u64 | (kinds.deck[i] as u64) << 1 | (kinds.bed[i] as u64) << 2 | (kinds.surf[i] as u64) << 10);
    }
    // (The ways set on its water belong to what the field is made of: a new way makes it anew.)
    for w in &map.water_ways {
        let way = match w.way {
            crate::map::WaterFlow::Still => u32::MAX as u64,
            crate::map::WaterFlow::Toward(d) => d.to_bits() as u64,
        };
        k = mix(mix(k, (w.at.0.to_bits() as u64) << 32 | w.at.1.to_bits() as u64), way);
    }
    let mut d = mix(0xcbf2_9ce4_8422_2325u64, map.decor.len() as u64);
    for p in &map.decor {
        d = mix(d, (p.x as u32 as u64) << 32 | p.y as u32 as u64);
    }
    // (Never the key of a field being mended.)
    let decor = d.max(MENDING + 1);
    WaterKey { map: map.name.clone(), kinds: k, ground: map.ground.edition(), decor }
}

/// The largest texture side a water field may take: the device's, at most 8,192.
fn texture_side() -> u32 {
    if gfx::ready() {
        gfx::device().0.limits().max_texture_dimension_2d.clamp(2048, 8192)
    } else {
        8192
    }
}

struct Chunk {
    texture: Texture2D,
    /// Edit counters of the chunk and its neighbours when it was uploaded.
    revs: u64,
    used: u64,
}

/// One material's place in the atlas: its frames' size, how many there are, its slot's side and
/// where the slot is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    w: u32,
    h: u32,
    frames: u32,
    side: u32,
    at: (u32, u32),
}

/// The slot of a material whose texture's frames are `w` x `h` pixels, `frames` of them: the
/// smallest square of a power of two (at least [`SLOT_UNIT`]) that holds the frames in rows, at
/// most [`SLOT_MAX`] (frames that don't fit are left out).
fn slot_for(w: u32, h: u32, frames: u32) -> Slot {
    let (w, h) = ((w.min(SLOT_MAX) / 8 * 8).max(8), (h.min(SLOT_MAX) / 8 * 8).max(8));
    let mut side = w.max(h).next_power_of_two().max(SLOT_UNIT);
    while side < SLOT_MAX && (side / w) * (side / h) < frames.max(1) {
        side *= 2;
    }
    let frames = frames.max(1).min((side / w) * (side / h)).max(1);
    Slot { w, h, frames, side, at: (0, 0) }
}

/// Places `slots` in an atlas (shelves, the largest first) at most `limit` pixels on a side;
/// its size (multiples of [`SLOT_UNIT`]). `None` when they don't fit.
fn pack(slots: &mut [Slot], limit: u32) -> Option<(u32, u32)> {
    let total: u64 = slots.iter().map(|s| s.side as u64 * s.side as u64).sum();
    let biggest = slots.iter().map(|s| s.side).max().unwrap_or(SLOT_UNIT);
    let width = ((total as f64).sqrt().ceil() as u32).next_power_of_two().max(biggest).min(limit);
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(slots[i].side));
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    for i in order {
        let s = slots[i].side;
        if x + s > width {
            (x, y, row) = (0, y + row, 0);
        }
        slots[i].at = (x, y);
        x += s;
        row = row.max(s);
    }
    let height = (y + row).max(SLOT_UNIT).div_ceil(SLOT_UNIT) * SLOT_UNIT;
    (width <= limit && height <= limit).then_some((width, height))
}

impl GroundRenderer {
    /// What it holds (bytes; `RUSTPG_PERF`'s memory lines): on the card the ground's (the
    /// materials' atlases and tables, the one drawn with and those kept ready, the chunks' cell
    /// textures, the noise), and the water fields' in memory and on the card (the map's, those kept
    /// beside it, those being made that have sent their coarse field; a field two owners share once).
    pub fn held(&self) -> GroundHeld {
        let mut h = GroundHeld::default();
        let tex = |t: &Texture2D| t.bytes();
        h.ground_gpu += self.noise.as_ref().map_or(0, tex) + self.atlas.as_ref().map_or(0, |(a, i, _)| tex(a) + tex(i));
        h.ground_gpu += self.ready.iter().map(|r| tex(&r.atlas) + tex(&r.info)).sum::<usize>() + self.chunks.values().map(|c| tex(&c.texture)).sum::<usize>();
        let mut seen = std::collections::HashSet::new();
        let fields = self.water.iter().chain(&self.water_kept).flat_map(|w| w.field.iter()).chain(self.water_jobs.iter().flat_map(|j| j.coarse.iter().chain(j.base.iter())));
        for f in fields.filter(|f| seen.insert(std::rc::Rc::as_ptr(f))) {
            h.water_cpu += f.cpu_bytes();
            h.water_gpu += tex(&f.texture);
        }
        h.water_cpu += self.water.iter().chain(&self.water_kept).flat_map(|w| w.made.iter()).map(|m| m.bytes()).sum::<usize>();
        h
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the cell textures (another map, or the ground was replaced wholesale).
    pub fn reset(&mut self) {
        self.chunks.clear();
        self.built = None;
        self.ready.clear();
        self.water = None;
        self.water_kept.clear();
        self.water_jobs.clear();
    }

    fn shader(&mut self) -> Option<Material> {
        if self.material.is_none() && !self.failed {
            match load_material(
                ShaderSource::Wgsl { source: SHADER },
                MaterialParams {
                    uniforms: vec![UniformDesc::new("Origin", UniformType::Float2), UniformDesc::new("AtlasPx", UniformType::Float2)],
                    textures: vec!["Atlas".into(), "Info".into(), "Noise".into()],
                    // See-through textures (an abyss over a parallax layer) blend like textures.
                    pipeline_params: gfx::material::PipelineParams {
                        color_blend: Some(gfx::material::BlendState::new(
                            gfx::material::Equation::Add,
                            gfx::material::BlendFactor::Value(gfx::material::BlendValue::SourceAlpha),
                            gfx::material::BlendFactor::OneMinusValue(gfx::material::BlendValue::SourceAlpha),
                        )),
                        alpha_blend: Some(gfx::material::BlendState::new(gfx::material::Equation::Add, gfx::material::BlendFactor::Zero, gfx::material::BlendFactor::One)),
                        ..Default::default()
                    },
                },
            ) {
                Ok(m) => self.material = Some(m),
                Err(e) => {
                    eprintln!("[render] ground shader: {e}");
                    self.failed = true;
                }
            }
        }
        self.material.clone()
    }

    fn noise(&mut self) -> Texture2D {
        self.noise
            .get_or_insert_with(|| {
                // A fixed pattern (the same ragged edges every run).
                let mut seed: u32 = 0x9E37_79B9;
                let mut next = || {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed >> 24) as u8
                };
                let mut bytes = Vec::with_capacity(64 * 64 * 4);
                for _ in 0..64 * 64 {
                    bytes.extend_from_slice(&[next(), next(), 0, 255]);
                }
                let t = Texture2D::from_rgba8(64, 64, &bytes);
                t.set_filter(FilterMode::Nearest);
                t
            })
            .clone()
    }

    /// Builds the atlas and the material table for the map's materials when they changed: one
    /// made ahead ([`GroundRenderer::adopt`]) is taken, else it is made here.
    fn prepare(&mut self, map: &Map, db: &Database, assets: &super::Assets) {
        let key = atlas_key(&map.materials, db, assets.generation);
        if self.built.as_ref().is_some_and(|b| *b == key) && self.atlas.is_some() {
            return;
        }
        if !self.ready.iter().any(|r| r.key == key) {
            // Only the detail changed: made beside the frame, the atlas before drawn meanwhile (its
            // table holds its own densities, so the ground is only a little softer or finer for a
            // few frames; a build here took 200 ms of a debug build's frame at each step of photo
            // mode's zoom).
            let only_detail = self.atlas.is_some() && self.built.as_ref().is_some_and(|b| (&b.0, &b.1, b.2) == (&key.0, &key.1, key.2));
            // (A plan that leaves out the same levels of every picture: the same atlas.)
            if only_detail && self.built.as_ref().is_some_and(|b| skips(&self.measures, b.3) == skips(&self.measures, key.3)) {
                if let Some(b) = self.built.as_mut() {
                    b.3 = key.3;
                }
                return;
            }
            // (Sent to the card a part a frame: whole, the village's took 16 ms of a debug build's frame.)
            if only_detail && !super::detail::fixed_clock() {
                if self.uploading.as_ref().is_some_and(|u| u.made.key != key) {
                    self.uploading = None;
                }
                if self.uploading.is_none() {
                    match self.remade(map, db, assets, &key) {
                        Some(made) => self.uploading = Some(Upload::begin(made)),
                        None => return,
                    }
                }
                let _t = crate::perf::span("ground_upload");
                if !self.uploading.as_mut().is_some_and(Upload::step) {
                    return;
                }
                let Some(u) = self.uploading.take() else { return };
                crate::perf::step("map", "ground_upload", u.ms, &format!("frames={} size={}x{}", u.frames, u.made.atlas.width, u.made.atlas.height));
                self.adopt_on_card(u.made, u.texture);
            } else {
                let made = if only_detail { self.remade(map, db, assets, &key) } else { None };
                match made {
                    Some(made) => self.adopt(made),
                    None if only_detail => return,
                    None => {
                        let _t = crate::perf::span("ground_atlas");
                        let made = build_atlas(&map.materials, &AtlasInputs::of(assets, db));
                        self.adopt(made);
                    }
                }
            }
        }
        let Some(i) = self.ready.iter().position(|r| r.key == key) else { return };
        let r = self.ready.remove(i);
        // (The atlas left kept for a while: the way back is often the next change.)
        if let (Some((atlas, info, px)), Some(built), Some(kinds)) = (self.atlas.take(), self.built.take(), self.kinds.take()) {
            self.ready.insert(0, Ready { key: built, atlas, info, px, kinds, shores: self.shores.clone(), overs: self.overs.clone(), measures: std::mem::take(&mut self.measures) });
        }
        self.ready.truncate(KEEP_ATLASES);
        self.kinds = Some(r.kinds);
        // The cells keep their distances to the border of the materials with a shore: when those
        // change, every cell texture is made again.
        if r.shores != self.shores || r.overs != self.overs {
            self.chunks.clear();
        }
        self.shores = r.shores;
        self.overs = r.overs;
        self.atlas = Some((r.atlas, r.info, r.px));
        self.measures = r.measures;
        self.built = Some(key);
    }

    /// The atlas of `key` made on a thread when it is ready; starts making it (and lets go of one
    /// being made for another key) when it isn't being made. None meanwhile.
    /// (A scripted run on a fixed clock, `RUSTPG_FIXED_STEP`, makes it here: its frames don't
    /// follow the real clock, so a thread's would arrive in another frame each run.)
    fn remade(&mut self, map: &Map, db: &Database, assets: &super::Assets, key: &AtlasKey) -> Option<AtlasMade> {
        if super::detail::fixed_clock() {
            let _t = crate::perf::span("ground_atlas");
            return Some(build_atlas(&map.materials, &AtlasInputs::of(assets, db)));
        }
        if self.remaking.as_ref().is_none_or(|(k, _)| k != key) {
            let (materials, inputs) = (map.materials.clone(), AtlasInputs::of(assets, db));
            // (One being made for a plan no longer wanted runs out on its own and is dropped.)
            self.remaking = std::thread::Builder::new().name("rustpg-ground-atlas".into()).spawn(move || {
                let watch = crate::perf::Watch::start();
                let made = build_atlas(&materials, &inputs);
                crate::perf::step("detail", "ground_atlas", watch.total(), &format!("plan={}", inputs.plan.said()));
                made
            }).ok().map(|h| (key.clone(), h));
            if self.remaking.is_none() {
                let _t = crate::perf::span("ground_atlas");
                return Some(build_atlas(&map.materials, &AtlasInputs::of(assets, db)));
            }
            return None;
        }
        if !self.remaking.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            return None;
        }
        let (_, h) = self.remaking.take()?;
        let _t = crate::perf::span("ground_atlas_adopt");
        match h.join() {
            Ok(made) => Some(made),
            Err(_) => Some(build_atlas(&map.materials, &AtlasInputs::of(assets, db))),
        }
    }

    /// Sends an atlas made ahead ([`build_atlas`], on any thread) to the graphics card, for the
    /// map whose materials it was made of ([`GroundRenderer::wants`] tells whether one is needed).
    pub fn adopt(&mut self, made: AtlasMade) {
        if self.ready.iter().any(|r| r.key == made.key) || self.built.as_ref() == Some(&made.key) {
            return;
        }
        let watch = crate::perf::Watch::start();
        let atlas = Texture2D::from_mips(&made.atlas, &made.mips);
        atlas.set_filter(FilterMode::Nearest);
        crate::perf::step("map", "ground_adopt", watch.total(), &format!("size={}x{}", made.atlas.width, made.atlas.height));
        self.adopt_on_card(made, atlas);
    }

    /// Takes atlas `made` whose texture is on the card (`atlas`), with its table, as ready.
    fn adopt_on_card(&mut self, made: AtlasMade, atlas: Texture2D) {
        if self.ready.iter().any(|r| r.key == made.key) || self.built.as_ref() == Some(&made.key) {
            return;
        }
        let info = Texture2D::from_rgba8(INFO_W as u16, INFO_ROWS as u16, &made.info);
        info.set_filter(FilterMode::Nearest);
        self.ready.push(Ready { key: made.key, atlas, info, px: made.px, kinds: std::rc::Rc::new(made.kinds), shores: made.shores, overs: made.overs, measures: made.measures });
        // (The newest kept: what a change made ahead is about to draw.)
        while self.ready.len() > KEEP_ATLASES {
            self.ready.remove(0);
        }
    }

    /// Whether drawing `map` needs an atlas made (none for its materials is on the card).
    pub fn wants(&self, map: &Map, db: &Database, generation: u64) -> bool {
        let key = atlas_key(&map.materials, db, generation);
        self.built.as_ref() != Some(&key) && !self.ready.iter().any(|r| r.key == key)
    }

    /// The keys of the atlases on the card (a map whose atlas is among them needs none made).
    pub fn atlas_keys(&self) -> Vec<AtlasKey> {
        self.built.iter().cloned().chain(self.ready.iter().map(|r| r.key.clone())).collect()
    }

    /// Whether every chunk of `map` in `view` has its cell texture made, as it is now (tests).
    pub fn chunks_ready(&self, map: &Map, view: Rect) -> bool {
        let span = (CHUNK_CELLS * CELL) as f32;
        let (cw, ch) = map.ground.chunks_size();
        let (cx0, cy0) = ((view.x / span).floor().max(0.0) as u32, (view.y / span).floor().max(0.0) as u32);
        let (cx1, cy1) = (((view.right() / span).ceil().max(0.0) as u32).min(cw), ((view.bottom() / span).ceil().max(0.0) as u32).min(ch));
        (cy0..cy1).all(|cy| (cx0..cx1).all(|cx| self.blank(map, cx, cy) || self.chunks.get(&(cx, cy)).is_some_and(|c| c.revs == chunk_revs(&map.ground, cx, cy))))
    }

    /// Draws the ground of `map` inside `view` (world pixels) with the current camera; `tint`
    /// multiplies it (the editor dims inactive layers).
    pub fn draw(&mut self, map: &Map, db: &Database, assets: &super::Assets, view: Rect, tint: Color) {
        if map.ground.is_empty() {
            return;
        }
        let Some(mat) = self.shader() else { return };
        let key = (map.name.clone(), map.width, map.height);
        if self.map_key != key {
            self.chunks.clear();
            self.map_key = key;
        }
        self.prepare(map, db, assets);
        let noise = self.noise();
        let Some((atlas, info, atlas_px)) = self.atlas.clone() else { return };
        let chunks = self.chunks_in(map, view);
        let span = (CHUNK_CELLS * CELL) as f32;
        mat.set_texture("Atlas", atlas);
        mat.set_texture("Info", info);
        mat.set_texture("Noise", noise);
        mat.set_uniform("AtlasPx", atlas_px);
        gl_use_material(&mat);
        for (tex, origin, size) in chunks {
            mat.set_uniform("Origin", origin);
            // The last chunks stop at the map's edge (the cells beyond only shape the edge):
            // a smaller quad over the same fraction of the texture keeps the coordinates.
            let source = Rect::new(0.0, 0.0, tex.width() * size.x / span, tex.height() * size.y / span);
            draw_texture_ex(&tex, origin.x, origin.y, tint, DrawTextureParams { dest_size: Some(size), source: Some(source), ..Default::default() });
        }
        gl_use_default_material();
    }

    /// The ground of `map` inside `view` (world pixels) for the 3D scene ([`super::scene3d::ground`]):
    /// what [`GroundRenderer::draw`] would draw. None without ground or its shader.
    pub fn scene_ground(&mut self, map: &Map, db: &Database, assets: &super::Assets, view: Rect) -> Option<SceneGround> {
        if map.ground.is_empty() || self.shader().is_none() {
            return None;
        }
        let key = (map.name.clone(), map.width, map.height);
        if self.map_key != key {
            self.chunks.clear();
            self.map_key = key;
        }
        self.prepare(map, db, assets);
        let noise = self.noise();
        let (atlas, info, atlas_px) = self.atlas.clone()?;
        let t = crate::perf::span("chasm_walls");
        let chasm = self.chasms.update(map, db, assets);
        drop(t);
        // (A chasm's floor and walls show further toward the camera than where they are, down to
        // 1.73 times its depth: the chunks of those beyond the view's far sides, north and west,
        // are drawn too.)
        let view = match &chasm {
            Some(c) => {
                let far = c.deepest * 1.25;
                Rect::new(view.x - far, view.y - far, view.w + far, view.h + far)
            }
            None => view,
        };
        let t = crate::perf::span("ground_chunks");
        let chunks = self.chunks_in(map, view);
        drop(t);
        let water = self.water_field(map, db);
        Some(SceneGround { atlas, info, noise, atlas_px, chunks, water, chasm })
    }

    /// The water field of `map` ([`super::water::build`]): made on a thread when its ground, its
    /// decorations or its materials changed (mended round the decorations that moved, once the map's
    /// decorations moved: [`super::water::Made::restand`]). Meanwhile its last field is drawn, or its
    /// coarse one, else none (pictures of a map wait for it: [`GroundRenderer::wait_for_water`]).
    /// None without water.
    fn water_field(&mut self, map: &Map, db: &Database) -> Option<std::rc::Rc<super::water::Field>> {
        let kinds = self.kinds.clone()?;
        if !kinds.water.iter().any(|w| *w) {
            self.keep_water();
            return None;
        }
        // (A map without a name is the one being left while a save loads, its name cleared so it is
        // entered again: its field is the one it had, not made again under no name.)
        if map.name.is_empty() {
            return self.water.as_ref().and_then(|w| w.field.clone());
        }
        let t = crate::perf::span("water_key");
        let key = water_key(map, &kinds);
        drop(t);
        loop {
            self.poll_water(self.water_wait.then_some(key.map.as_str()));
            if self.water.as_ref().is_some_and(|w| w.key == key) {
                return self.water.as_ref().and_then(|w| w.field.clone());
            }
            // (One made ahead, or the last map's.)
            if let Some(i) = self.water_kept.iter().position(|w| w.key == key) {
                let kept = self.water_kept.remove(i);
                self.keep_water();
                let field = kept.field.clone();
                self.water = Some(kept);
                return field;
            }
            // (One job a map: a newer change waits for the one being made.)
            if !self.water_jobs.iter().any(|j| j.key.map == key.map) {
                self.start_water(map, db, &kinds, key.clone());
            }
            // (A thread that couldn't be started isn't waited for.)
            if !self.water_wait || !self.water_jobs.iter().any(|j| j.key.map == key.map) {
                break;
            }
        }
        if let Some(w) = self.water.as_ref().filter(|w| w.key.map == key.map) {
            return w.field.clone();
        }
        self.water_jobs.iter().find(|j| j.key.map == key.map).and_then(|j| j.coarse.clone())
    }

    /// Pictures of a map ([`GroundRenderer::scene_ground`]) wait for its water field instead of
    /// drawing without it.
    pub fn wait_for_water(&mut self) {
        self.water_wait = true;
    }

    /// Water fields are made to be mended as the ground is painted (the editor's map view): kept
    /// with what they are made of (the ground's copy), so that a change of the ground makes only the
    /// blocks it reaches again, beside the frame ([`super::water::Made::regrid`]), and the card takes
    /// only the pages that changed.
    pub fn mend_water(&mut self) {
        self.water_mend = true;
    }

    /// Starts making the water field of `map` (its key `key`) on a thread: mended when only its
    /// decorations moved and the field drawn keeps what mends it, mended for its ground when that
    /// changed and the field keeps what it was made of ([`GroundRenderer::mend_water`]), else made
    /// anew (keeping what mends it when the decorations moved, or when the renderer mends).
    fn start_water(&mut self, map: &Map, db: &Database, kinds: &super::water::Kinds, key: WaterKey) {
        let (tx, rx) = std::sync::mpsc::channel();
        let this = |w: &Water| w.key.map == key.map && w.key.kinds == key.kinds;
        let same_ground = self.water.as_ref().is_some_and(|w| this(w) && w.key.ground == key.ground);
        let same_line = self.water.as_ref().is_some_and(|w| this(w) && w.key.ground.0 == key.ground.0);
        let mut base = None;
        let keep = same_ground || self.water.as_ref().is_some_and(|w| w.key.map == key.map && w.made.is_some());
        let mendable = |w: &Water| w.field.is_some() && w.made.as_ref().is_some_and(|m| m.ground().is_some());
        let mut kind = "made";
        // (What changed of the ground since the field drawn was made: a comparison a chunk.)
        let t = crate::perf::span("water_changes");
        let changes = self.water.as_ref().filter(|w| !same_ground && same_line && mendable(w)).and_then(|w| map.ground.changes_since(w.made.as_ref()?.ground()?));
        drop(t);
        let spawned = match self.water.as_mut() {
            Some(w) if same_ground && w.made.is_some() && w.field.is_some() => {
                // (Its key no longer says what it shows: it is being mended.)
                w.key.decor = MENDING;
                base = w.field.clone();
                kind = "decor";
                let mut made = w.made.take().expect("what mends it");
                let decor = super::water::decor_of(map, db);
                std::thread::Builder::new().name("rustpg-water".into()).spawn(move || {
                    let out = match made.restand(&decor) {
                        Some(pages) => WaterOut::Mended(made, pages),
                        None => WaterOut::Again,
                    };
                    let _ = tx.send(out);
                })
            }
            Some(w) if changes.is_some() => {
                let mut made = w.made.take().expect("what mends it");
                let (changes, edit) = changes.expect("the ground's changes");
                let decor = super::water::decor_of(map, db);
                w.key.decor = MENDING;
                base = w.field.clone();
                kind = "ground";
                std::thread::Builder::new().name("rustpg-water".into()).spawn(move || {
                    let out = match made.regrid(changes, edit, &decor) {
                        Some(m) if m.dry => WaterOut::Done(None),
                        Some(m) => WaterOut::Regridded(made, m),
                        // (No room for the pages it needs: made anew of the ground as it is now.)
                        None => WaterOut::Done(made.take_inputs().and_then(super::water::build_to_mend)),
                    };
                    let _ = tx.send(out);
                })
            }
            _ => {
                let t = crate::perf::span("water_inputs");
                let inputs = super::water::Inputs::of(map, db, kinds, texture_side());
                drop(t);
                let (gw, gh) = map.ground.size();
                let mend = self.water_mend;
                std::thread::Builder::new().name("rustpg-water".into()).spawn(move || {
                    if let Some(f) = super::water::coarse(gw, gh) {
                        if let Some(m) = super::water::build_fitting(&inputs, f) {
                            if tx.send(WaterOut::Coarse(m)).is_err() {
                                return;
                            }
                        }
                    }
                    let made = if mend { super::water::build_to_mend(inputs) } else { super::water::build_fitting(&inputs, 1) };
                    let _ = tx.send(WaterOut::Done(made));
                })
            }
        };
        if spawned.is_ok() {
            self.water_jobs.push(WaterJob { key, rx, coarse: None, base, keep: keep || self.water_mend, kind, started: get_time() });
        }
    }

    /// Takes what the water jobs made: a coarse field to draw meanwhile, a field made (the map's
    /// own when it is the map drawn, else kept beside it), a field mended. The jobs of map `wait`
    /// are waited for.
    fn poll_water(&mut self, wait: Option<&str>) {
        let mut i = 0;
        while i < self.water_jobs.len() {
            let blocking = wait.is_some_and(|m| m == self.water_jobs[i].key.map);
            let job = &mut self.water_jobs[i];
            let out = if blocking { job.rx.recv().map_err(|_| std::sync::mpsc::TryRecvError::Disconnected) } else { job.rx.try_recv() };
            let mut mended = String::new();
            let made = match out {
                Ok(WaterOut::Coarse(m)) => {
                    let _t = crate::perf::span("water_upload");
                    let mut coarse = super::water::Field::upload(&m);
                    coarse.detail_from = f64::INFINITY;
                    job.coarse = Some(std::rc::Rc::new(coarse));
                    continue;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Ok(WaterOut::Done(m)) => {
                    let _t = crate::perf::span("water_upload");
                    if job.kind == "ground" {
                        mended = " anew".into();
                    }
                    // (After a coarse one that may have been drawn its banks fade in; waited for, as a
                    // picture or the game's start waits, they show at once.)
                    let after_coarse = job.coarse.is_some() && !blocking;
                    let field = m.as_ref().map(|m| {
                        let mut f = super::water::Field::upload(m);
                        if after_coarse {
                            f.detail_from = get_time();
                        }
                        std::rc::Rc::new(f)
                    });
                    Some(Water { key: job.key.clone(), field, made: m.filter(|_| job.keep).map(Box::new) })
                }
                Ok(WaterOut::Mended(m, pages)) => {
                    let _t = crate::perf::span("water_upload");
                    if let Some(f) = &job.base {
                        f.patch(&m, &pages);
                    }
                    mended = format!(" blocks=0 pages={}", pages.len());
                    Some(Water { key: job.key.clone(), field: job.base.clone(), made: Some(m) })
                }
                Ok(WaterOut::Regridded(m, what)) => {
                    let _t = crate::perf::span("water_upload");
                    let field = job.base.as_ref().map(|f| std::rc::Rc::new(super::water::Field::mended(f, &m, &what)));
                    mended = format!(" blocks={} pages={}{}", what.blocks, what.pages.len(), if what.table { " table" } else { "" });
                    Some(Water { key: job.key.clone(), field, made: Some(m) })
                }
                // (Made anew next.)
                Ok(WaterOut::Again) | Err(_) => None,
            };
            let job = self.water_jobs.remove(i);
            if crate::perf::on() {
                let what = made.as_ref().and_then(|w| w.field.as_ref()).map_or(String::from("none"), |f| format!("{}x{} px={}", f.size.x, f.size.y, f.px));
                crate::perf::step("map", "water_ready", (get_time() - job.started) * 1000.0, &format!("map={} mended={} kind={}{mended} field={what}", job.key.map, job.base.is_some(), job.kind));
            }
            let Some(made) = made else {
                // (Its decorations' key no longer matches: made anew when it is drawn next.)
                if let Some(w) = self.water.as_mut().filter(|w| w.key.map == job.key.map && w.key.decor == MENDING) {
                    w.made = None;
                }
                continue;
            };
            // The newest of the map drawn is drawn; another map's is kept.
            if self.water.as_ref().is_none_or(|w| w.key.map == made.key.map) {
                if let Some(old) = self.water.take().filter(|w| w.key.decor != MENDING) {
                    self.water_kept.push(old);
                    self.trim_water();
                }
                self.water = Some(made);
            } else {
                self.water_kept.push(made);
                self.trim_water();
            }
        }
    }

    /// The water field of map `name` as the `status` line says it (`water_field=`): `-` (none
    /// made or being made), `making` (being made, nothing of it drawn yet), `coarse:PX` (its coarse
    /// field drawn while its detailed one is made), `PX` (world pixels a texel), `+mending` when a
    /// newer one is being made or mended meanwhile.
    pub fn water_said(&self, name: &str) -> String {
        let job = self.water_jobs.iter().find(|j| j.key.map == name);
        let px = |f: &super::water::Field| format!("{}", f.px);
        let drawn = self.water.as_ref().filter(|w| w.key.map == name).and_then(|w| w.field.as_ref());
        match (drawn, job) {
            (Some(f), None) => px(f),
            (Some(f), Some(_)) => format!("{}+mending", px(f)),
            (None, Some(j)) => j.coarse.as_ref().map_or("making".into(), |c| format!("coarse:{}", px(c))),
            (None, None) => "-".into(),
        }
    }

    /// Whether something of the water field of map `name` can be drawn: no field is being made for
    /// it, or the one being made sent its coarse field (a large map: the arrival shows it, and the
    /// detailed field replaces it when it is done).
    pub fn water_drawable(&mut self, name: &str) -> bool {
        self.poll_water(None);
        self.water_jobs.iter().filter(|j| j.key.map == name).all(|j| j.coarse.is_some())
    }

    /// Waits for the water field of map `name` being made (the start of a game).
    pub fn water_finish(&mut self, name: &str) {
        self.poll_water(Some(name));
    }

    /// The map's water field put beside the others (another one is about to be the map's).
    fn keep_water(&mut self) {
        if let Some(w) = self.water.take().filter(|w| w.key.decor != MENDING) {
            self.water_kept.push(w);
        }
        self.trim_water();
    }

    /// At most [`KEEP_WATER`] fields kept beside the map's own (the oldest let go of); what mends
    /// them only for the one drawn.
    fn trim_water(&mut self) {
        while self.water_kept.len() > KEEP_WATER {
            self.water_kept.remove(0);
        }
        for w in &mut self.water_kept {
            w.made = None;
        }
    }

    /// Starts making the water field of `map` ahead, on a thread (the map about to be entered: the
    /// frame it is entered then only takes it, [`GroundRenderer::water_drawable`] tells when it
    /// can be drawn); its materials' atlas need not be on the card (its kinds come from the
    /// definitions, [`atlas_kinds`]). True when one was started.
    pub fn prepare_water(&mut self, map: &Map, db: &Database, generation: u64) -> bool {
        let key = atlas_key(&map.materials, db, generation);
        let kinds = match (&self.built, &self.kinds) {
            (Some(b), Some(k)) if *b == key => k.clone(),
            _ => match self.ready.iter().find(|r| r.key == key) {
                Some(r) => r.kinds.clone(),
                None => std::rc::Rc::new(atlas_kinds(&map.materials, &db.materials)),
            },
        };
        if map.ground.is_empty() || !kinds.water.iter().any(|w| *w) {
            return false;
        }
        let wkey = water_key(map, &kinds);
        self.poll_water(None);
        if self.water.as_ref().is_some_and(|w| w.key == wkey) || self.water_kept.iter().any(|w| w.key == wkey) || self.water_jobs.iter().any(|j| j.key.map == wkey.map) {
            return false;
        }
        self.start_water(map, db, &kinds, wkey);
        true
    }

    /// The chunks of `map` with ground in or round them inside `view`: each one's cell texture
    /// (uploaded again when it changed), its corner and its size (world pixels; the last ones stop
    /// at the map's edge). Cell textures not asked for in a while are let go.
    fn chunks_in(&mut self, map: &Map, view: Rect) -> Vec<(Texture2D, Vec2, Vec2)> {
        self.frame += 1;
        let span = (CHUNK_CELLS * CELL) as f32;
        let map_px = vec2(map.width as f32, map.height as f32) * crate::project::TILE_SIZE as f32;
        let (cw, ch) = map.ground.chunks_size();
        let cx0 = (view.x / span).floor().max(0.0) as u32;
        let cy0 = (view.y / span).floor().max(0.0) as u32;
        let cx1 = ((view.right() / span).ceil().max(0.0) as u32).min(cw);
        let cy1 = ((view.bottom() / span).ceil().max(0.0) as u32).min(ch);
        let mut out = Vec::new();
        for cy in cy0..cy1 {
            for cx in cx0..cx1 {
                if self.blank(map, cx, cy) {
                    continue;
                }
                let tex = self.cells(map, cx, cy);
                let size = vec2((map_px.x - cx as f32 * span).min(span), (map_px.y - cy as f32 * span).min(span));
                out.push((tex, vec2(cx as f32 * span, cy as f32 * span), size));
            }
        }
        if self.chunks.len() > MAX_CHUNKS {
            let mut ages: Vec<u64> = self.chunks.values().map(|c| c.used).collect();
            ages.sort_unstable();
            let cut = ages[self.chunks.len() - MAX_CHUNKS];
            self.chunks.retain(|_, c| c.used >= cut);
        }
        out
    }

    /// No ground in the chunk nor at its border.
    fn blank(&self, map: &Map, cx: u32, cy: u32) -> bool {
        let g = &map.ground;
        let empty = |x: i64, y: i64| x < 0 || y < 0 || g.chunk(x as u32, y as u32).is_none_or(|c| *c == crate::ground::GroundChunk::Fill(0));
        (-1..=1).all(|dy| (-1..=1).all(|dx| empty(cx as i64 + dx, cy as i64 + dy)))
    }

    /// The cell texture of chunk (`cx`, `cy`), uploaded again when it or a neighbour changed.
    fn cells(&mut self, map: &Map, cx: u32, cy: u32) -> Texture2D {
        let g = &map.ground;
        let revs = chunk_revs(g, cx, cy);
        let frame = self.frame;
        if let Some(c) = self.chunks.get_mut(&(cx, cy)) {
            if c.revs == revs {
                c.used = frame;
                return c.texture.clone();
            }
        }
        let bytes = cell_bytes(g, cx, cy, &self.shores, &self.overs);
        let texture = Texture2D::from_rgba8(SIDE as u16, SIDE as u16, &bytes);
        texture.set_filter(FilterMode::Nearest);
        self.chunks.insert((cx, cy), Chunk { texture: texture.clone(), revs, used: frame });
        texture
    }
}


/// What an atlas was made of: a map's material list, their definitions, the assets' generation.
/// What an atlas was made of: the map's materials, their definitions, the assets' generation and
/// the texture detail it was made with ([`super::detail::plan`]: another plan makes it again).
pub type AtlasKey = (Vec<String>, Vec<Option<MaterialDef>>, u64, super::detail::Plan);

fn atlas_key(materials: &[String], db: &Database, generation: u64) -> AtlasKey {
    (materials.to_vec(), materials.iter().map(|id| db.material(id).cloned()).collect(), generation, super::detail::plan())
}

/// How many atlases are kept on the card besides the one drawn with.
const KEEP_ATLASES: usize = 1;

/// An atlas on the card, not drawn with now ([`GroundRenderer::adopt`]).
struct Ready {
    key: AtlasKey,
    measures: Vec<Measure>,
    atlas: Texture2D,
    info: Texture2D,
    px: Vec2,
    kinds: std::rc::Rc<super::water::Kinds>,
    shores: Vec<u8>,
    overs: Vec<bool>,
}

/// What an atlas is made from, for any thread: the materials' pictures and their second
/// textures and detail pictures (shared, not copied) or the files to read those the game let go
/// of from, every material's definition, the largest texture side the device takes, the assets'
/// generation, the texture detail ([`super::detail::Plan::ground`]: the top levels the view never
/// shows are left out).
#[derive(Clone)]
pub struct AtlasInputs {
    pub images: HashMap<String, std::sync::Arc<Image>>,
    pub extras: HashMap<String, std::sync::Arc<Image>>,
    pub files: std::sync::Arc<GroundFiles>,
    pub defs: Vec<MaterialDef>,
    pub limit: u32,
    pub generation: u64,
    pub plan: super::detail::Plan,
}

/// The files of the ground's pictures the game let go of once the first map's atlas was begun
/// ([`super::Assets::let_go_of_ground_pictures`]): an atlas made later reads those its map needs
/// again, on its thread, and holds them only while it is made. Pictures that didn't load stay
/// held (their stand-in), so they are said once.
#[derive(Debug, Default)]
pub struct GroundFiles {
    /// Each material's texture by the material's id.
    pub materials: HashMap<String, std::path::PathBuf>,
    /// The second textures and detail pictures by their names in the definitions.
    pub extras: HashMap<String, std::path::PathBuf>,
}

impl AtlasInputs {
    /// Those of `assets` and `db` (the main thread: the device is asked its largest texture).
    pub fn of(assets: &super::Assets, db: &Database) -> AtlasInputs {
        let limit = if gfx::ready() { gfx::device().0.limits().max_texture_dimension_2d.clamp(2048, 8192) } else { 8192 };
        AtlasInputs { images: assets.materials.clone(), extras: assets.ground_pictures.clone(), files: assets.ground_files.clone(), defs: db.materials.clone(), limit, generation: assets.generation, plan: super::detail::plan() }
    }
}

/// The pictures of `want` (ids or file names) that `held` lacks and `files` names, read again
/// beside each other (a picture that doesn't read is said and drawn as the stand-in). (On every
/// core but one: an atlas is made while the screen fades, a frame then is cheap.)
fn read_again(want: &[&String], held: &HashMap<String, std::sync::Arc<Image>>, files: &HashMap<String, std::path::PathBuf>) -> HashMap<String, std::sync::Arc<Image>> {
    let mut todo: Vec<(&String, &std::path::PathBuf)> = want.iter().filter(|k| !held.contains_key(**k)).filter_map(|k| Some((*k, files.get(*k)?))).collect();
    todo.sort();
    todo.dedup();
    let read = super::loading::run_side_by_side(&todo, super::loading::threads_now(), &|(_, path)| {
        super::decode_file(path).unwrap_or_else(|e| {
            eprintln!("[assets] {e}");
            super::placeholder(64, 64)
        })
    });
    todo.into_iter().zip(read).map(|((k, _), img)| (k.clone(), std::sync::Arc::new(img))).collect()
}

/// An atlas made ahead ([`build_atlas`]): its picture and mipmaps, the material table, its size,
/// what the water field is made from, the shores and decks the cell textures are made with.
pub struct AtlasMade {
    key: AtlasKey,
    /// Each picture's measure, as it was reduced by the plan.
    measures: Vec<Measure>,
    atlas: Image,
    mips: Vec<Image>,
    info: Vec<u8>,
    px: Vec2,
    kinds: super::water::Kinds,
    shores: Vec<u8>,
    overs: Vec<bool>,
}

/// An atlas made for another texture detail sent to the card a part a frame (at most
/// [`UPLOAD_PER_FRAME`] bytes), from its first level to its last.
struct Upload {
    made: AtlasMade,
    texture: Texture2D,
    /// The level and the row sent next.
    level: usize,
    row: u32,
    /// The frames and the milliseconds it took so far (`RUSTPG_PERF`'s `map step=ground_upload`).
    frames: u32,
    ms: f64,
}

/// The most bytes of an atlas sent to the card in a frame ([`Upload`]).
const UPLOAD_PER_FRAME: usize = 24 << 20;

impl Upload {
    fn begin(made: AtlasMade) -> Upload {
        let texture = Texture2D::with_levels(made.atlas.width as u32, made.atlas.height as u32, 1 + made.mips.len() as u32, FilterMode::Nearest);
        Upload { made, texture, level: 0, row: 0, frames: 0, ms: 0.0 }
    }

    /// Sends this frame's part; whether all of it is on the card now.
    fn step(&mut self) -> bool {
        let watch = crate::perf::Watch::start();
        self.frames += 1;
        let mut budget = UPLOAD_PER_FRAME;
        let done = loop {
            let Some(image) = (if self.level == 0 { Some(&self.made.atlas) } else { self.made.mips.get(self.level - 1) }) else { break true };
            let row_bytes = image.width as usize * 4;
            let rows = (budget / row_bytes.max(1)).max(1).min((image.height as u32 - self.row) as usize) as u32;
            let at = self.row as usize * row_bytes;
            self.texture.write_rows(self.level as u32, self.row, rows, &image.bytes[at..at + rows as usize * row_bytes]);
            self.row += rows;
            budget = budget.saturating_sub(rows as usize * row_bytes);
            if self.row >= image.height as u32 {
                self.level += 1;
                self.row = 0;
            }
            if budget == 0 {
                break self.level > self.made.mips.len();
            }
        };
        self.ms += watch.total();
        done
    }
}

/// Makes the atlas and the material table of the materials `map_materials` (a map's list) on any
/// thread: the CPU work (packing, the pictures copied in, the mipmaps), uploaded by
/// [`GroundRenderer::adopt`]. (On the village's 25 materials, an 8192 x 3072 atlas, the mipmaps
/// alone took 170 ms of a debug build's first frame.)
pub fn build_atlas(map_materials: &[String], inputs: &AtlasInputs) -> AtlasMade {
    let fallback = super::placeholder(64, 64);
    let Table { n, defs, materials, ids } = table(map_materials, &inputs.defs);
    // The pictures the game let go of, read again for this atlas alone.
    let t0 = crate::sys::now_secs();
    let want: Vec<&String> = materials.iter().enumerate().flat_map(|(k, def)| [&ids[k], &def.id]).collect();
    let images = read_again(&want, &inputs.images, &inputs.files.materials);
    let want: Vec<&String> = materials.iter().flat_map(|def| [&def.second_texture, &def.detail]).filter(|f| !f.is_empty()).collect();
    let extras = read_again(&want, &inputs.extras, &inputs.files.extras);
    if !images.is_empty() || !extras.is_empty() {
        crate::perf::step("map", "ground_read", (crate::sys::now_secs() - t0) * 1000.0, &format!("n={}", images.len() + extras.len()));
    }
    // (`RUSTPG_PERF`: the build's laps, `ground_pack`, `ground_copy`, `ground_mips`.)
    let mut watch = crate::perf::Watch::start();
    let image = |id: &String| inputs.images.get(id).or_else(|| images.get(id));
    // The pictures: each material's texture (its frames side by side), then the second
    // textures and detail pictures that are loaded (`owner`: whose, and which of the two).
    let mut pictures: Vec<(std::borrow::Cow<Image>, u32)> = materials
        .iter()
        .enumerate()
        .map(|(k, def)| {
            let img = image(&ids[k]).or_else(|| image(&def.id)).map_or(std::borrow::Cow::Borrowed(&fallback), |i| std::borrow::Cow::Borrowed(&**i));
            (img, def.frames.max(1) as u32)
        })
        .collect();
    let mut owner: Vec<(usize, u32)> = Vec::new();
    let frame_of = |img: &Image, frames: u32| (img.width as u32 / frames.max(1), img.height as u32);
    // (The main pictures' frames as they are: a second texture's density is measured against its owner's.)
    let main_frames: Vec<(u32, u32)> = pictures.iter().map(|(img, frames)| frame_of(img, *frames)).collect();
    for (k, def) in materials.iter().enumerate() {
        for (row, file) in [(5, &def.second_texture), (6, &def.detail)] {
            if let Some(img) = inputs.extras.get(file).or_else(|| extras.get(file)).filter(|i| !file.is_empty() && i.width >= 8 && i.height >= 8) {
                pictures.push((std::borrow::Cow::Borrowed(&**img), 1));
                owner.push((k, row));
            }
        }
    }
    // The texture detail: each picture without the top levels the ground's shader never picks at
    // the view's scale now ([`super::detail::Plan::ground`], by its texels per world pixel, as the
    // shader measures them: a second texture's by its patches' size, a detail picture's by the
    // tiles it covers); level j of the atlas is then level j + k of the whole one.
    let mut halved = vec![0u32; pictures.len()];
    let mut measures = Vec::with_capacity(pictures.len());
    for (i, (img, frames)) in pictures.iter_mut().enumerate() {
        let (fw, fh) = frame_of(img, *frames);
        let density = match i.checked_sub(materials.len()).map(|j| owner[j]) {
            None => materials[i].texels,
            Some((k, 5)) => {
                let (ow, oh) = main_frames[k];
                materials[k].texels * (fw as f32 / ow.max(1) as f32).max(fh as f32 / oh.max(1) as f32)
            }
            Some((k, _)) => fw as f32 / (materials[k].detail_size.clamp(1.0, 255.0).round() * 32.0),
        };
        let measure = Measure { density, w: fw, h: fh };
        let k = measure.skip(inputs.plan);
        measures.push(measure);
        for _ in 0..k {
            *img = std::borrow::Cow::Owned(img.half());
        }
        halved[i] = k;
    }
    // The slots, packed; textures halved (and their density with them) until they fit the
    // device's largest texture.
    let limit = inputs.limit;
    let (mut slots, (aw, ah)) = loop {
        let mut slots: Vec<Slot> = pictures.iter().map(|(img, frames)| {
            let (fw, fh) = frame_of(img, *frames);
            slot_for(fw, fh, *frames)
        }).collect();
        if let Some(size) = pack(&mut slots, limit) {
            break (slots, size);
        }
        // The largest picture of all at half its size.
        let Some(k) = (0..pictures.len()).filter(|&k| pictures[k].0.width > 16).max_by_key(|&k| pictures[k].0.width as u32 * pictures[k].0.height as u32) else {
            let mut slots: Vec<Slot> = (0..pictures.len()).map(|_| slot_for(8, 8, 1)).collect();
            let size = pack(&mut slots, limit).unwrap_or((SLOT_UNIT, SLOT_UNIT));
            break (slots, size);
        };
        pictures[k].0 = std::borrow::Cow::Owned(pictures[k].0.half());
        halved[k] += 1;
    };
    watch.step("map", "ground_pack", &format!("pictures={} halved={}", pictures.len(), halved.iter().sum::<u32>()));
    let mut atlas = Image::gen_image_color(aw as u16, ah as u16, Color::new(0.0, 0.0, 0.0, 0.0));
    let mut info = vec![0u8; (INFO_W * INFO_ROWS * 4) as usize];
    let mut put = |v: usize, row: u32, px: [u8; 4]| {
        let i = ((row * INFO_W + v as u32) * 4) as usize;
        info[i..i + 4].copy_from_slice(&px);
    };
    for ((img, frames), slot) in pictures.iter().zip(slots.iter_mut()) {
        let (fw, _) = frame_of(img, *frames);
        let cols = slot.side / slot.w;
        for f in 0..slot.frames {
            let (ox, oy) = (slot.at.0 + f % cols * slot.w, slot.at.1 + f / cols * slot.h);
            for y in 0..slot.h.min(img.height as u32) {
                let src = ((y * img.width as u32 + f * fw) * 4) as usize;
                let len = (slot.w.min(fw).min((img.width as u32).saturating_sub(f * fw)) * 4) as usize;
                let dst = (((oy + y) * aw + ox) * 4) as usize;
                atlas.bytes[dst..dst + len].copy_from_slice(&img.bytes[src..src + len]);
            }
        }
    }
    watch.step("map", "ground_copy", &format!("size={aw}x{ah}"));
    let place = |slot: &Slot| [(slot.at.0 / SLOT_UNIT) as u8, (slot.at.1 / SLOT_UNIT) as u8, (slot.w / 8) as u8, (slot.h / 8) as u8];
    for (k, def) in materials.iter().enumerate() {
        let (slot, v) = (&slots[k], k + 1);
        put(v, 0, place(slot));
        let soft = match def.edge {
            Edge::Straight => 128,
            Edge::Soft => 255,
            Edge::Round => 64,
        };
        put(v, 1, [soft, (def.edge_noise.clamp(0.0, 4.0) * 32.0) as u8, def.priority, 0]);
        if let Some(r) = def.rim {
            put(v, 2, [r.color[0], r.color[1], r.color[2], r.width.clamp(1, 8)]);
        }
        let flow = |f: f32| (f.clamp(-127.0, 127.0) + 128.0).round() as u8;
        // (Water drawn as water: the first frame still, as its bed would be.)
        if def.water.is_some() {
            put(v, 3, [128, 128, slot.frames as u8, 0]);
        } else {
            put(v, 3, [flow(def.scroll[0]), flow(def.scroll[1]), slot.frames as u8, (def.fps.clamp(0.0, 25.5) * 10.0).round() as u8]);
        }
        // Texels per world pixel (sixteenths; a halved picture has half), the slot's side
        // (eighths), whether its repetition is broken up (not on floors laid along the cells).
        let texels = def.texels.clamp(0.0625, 15.9) / (1u32 << halved[k]) as f32;
        put(v, 4, [(texels * 16.0).round().clamp(1.0, 255.0) as u8, (slot.side / 8).min(255) as u8, u8::from(def.edge == Edge::Soft), 0]);
        // The second texture's patches (quarter tiles) and share, the detail picture's size
        // (tiles); rows 5 and 6 hold the two pictures' places when they are loaded.
        put(v, 7, [(def.patch_size.clamp(0.25, 63.0) * 4.0).round() as u8, (def.second_share.clamp(0.0, 1.0) * 255.0).round() as u8, def.detail_size.clamp(1.0, 255.0).round() as u8, 0]);
        if let Some(s) = def.shore.filter(|_| def.shore_cells() > 0 && def.water.is_none()) {
            put(v, 8, [s.color[0], s.color[1], s.color[2], (s.width.clamp(0.0625, crate::ground::SHORE_MAX_TILES) * 16.0).round() as u8]);
            put(v, 9, [(s.strength.clamp(0.0, 1.0) * 255.0).round() as u8, 0, 0, 0]);
        }
        // The water look (`render/water.rs`): (water, the sea: 0 not, 128 without surf, 255
        // with it, foam, reflect), (the shallows' colour, how far the bed shows in pixels), (the
        // deep colour, the flow in quarter pixels a second).
        if let Some(w) = &def.water {
            let unit = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
            let sea = match (w.sea, w.surf) {
                (false, _) => 0,
                (true, false) => 128,
                (true, true) => 255,
            };
            put(v, 10, [255, sea, unit(w.foam), unit(w.reflect)]);
            put(v, 11, [w.shallow[0], w.shallow[1], w.shallow[2], w.clearness.clamp(0.0, 255.0).round() as u8]);
            put(v, 12, [w.deep[0], w.deep[1], w.deep[2], (w.flow.clamp(0.0, 63.75) * 4.0).round() as u8]);
        }
        // A chasm (`render::chasm`): its cells cut out of the ground, its floor's kind.
        if def.is_chasm() {
            put(v, 13, [255, def.floor.code(), 0, 0]);
        }
    }
    let kinds = kinds_of(&materials, &ids, n);

    for (i, &(k, row)) in owner.iter().enumerate() {
        put(k + 1, row, place(&slots[materials.len() + i]));
    }
    // The cells keep their distances to the border of the materials with a shore (when those
    // change, every cell texture is made again).
    let (mut shores, mut overs) = (vec![0u8; 256], vec![false; 256]);
    for (k, def) in materials.iter().enumerate().take(n) {
        shores[k + 1] = if def.water.is_some() { 0 } else { def.shore_cells() };
        overs[k + 1] = def.lies_over;
    }
    watch.lap();
    // (Not the chain: its first level would be a copy of the atlas.)
    let mips = atlas.mips(LEVELS);
    watch.step("map", "ground_mips", &format!("levels={}", mips.len()));
    let key = (map_materials.to_vec(), defs, inputs.generation, inputs.plan);
    AtlasMade { key, measures, atlas, mips, info, px: vec2(aw as f32, ah as f32), kinds, shores, overs }
}

/// The materials of an atlas's table: the map's own (`n` of them, its first [`MAX_MATERIALS`]; a
/// fresh stand-in for one without a definition), then the beds their water looks name that the map
/// doesn't use; `defs` the map's own definitions as they were found (the atlas's key), `ids` the
/// table's ids.
struct Table {
    n: usize,
    defs: Vec<Option<MaterialDef>>,
    materials: Vec<MaterialDef>,
    ids: Vec<String>,
}

fn table(map_materials: &[String], all: &[MaterialDef]) -> Table {
    let n = map_materials.len().min(MAX_MATERIALS);
    let defs: Vec<Option<MaterialDef>> = map_materials.iter().map(|id| all.iter().find(|d| d.id == *id).cloned()).collect();
    let mut materials: Vec<MaterialDef> = (0..n).map(|k| defs[k].clone().unwrap_or_else(|| MaterialDef::fresh(&map_materials[k]))).collect();
    // (A chasm is drawn as water only on its floor, and only with a water floor.)
    for m in &mut materials {
        m.water = m.water_look();
    }
    // The beds the water looks name that the map doesn't use: in the table after its own.
    let mut ids: Vec<String> = map_materials.iter().take(n).cloned().collect();
    for k in 0..n {
        let bed = materials[k].water.as_ref().map(|w| w.bed.clone()).unwrap_or_default();
        if !bed.is_empty() && !ids.contains(&bed) && ids.len() < 2 * MAX_MATERIALS {
            if let Some(d) = all.iter().find(|d| d.id == bed) {
                ids.push(bed);
                materials.push(d.clone());
            }
        }
    }
    Table { n, defs, materials, ids }
}

/// What the water field reads of the cell values of a table's materials ([`table`]): which are water,
/// which lie over it, the bed each water names.
fn kinds_of(materials: &[MaterialDef], ids: &[String], n: usize) -> super::water::Kinds {
    let mut kinds = super::water::Kinds { water: [false; 256], deck: [false; 256], bed: [0; 256], surf: [false; 256] };
    for (k, def) in materials.iter().enumerate().take(n) {
        kinds.water[k + 1] = def.water.is_some();
        kinds.surf[k + 1] = def.water.as_ref().is_some_and(|w| w.sea && w.surf);
        kinds.deck[k + 1] = def.lies_over;
        let bed = def.water.as_ref().map_or("", |w| w.bed.as_str());
        kinds.bed[k + 1] = ids.iter().position(|i| i == bed).filter(|_| !bed.is_empty()).map_or(0, |p| (p + 1) as u8);
    }
    kinds
}

/// The water field's kinds of the cell values of map materials `map_materials` (as the atlas of
/// them has them, [`build_atlas`]), from the definitions alone: the field of a map about to be
/// entered is begun before its atlas is made.
pub fn atlas_kinds(map_materials: &[String], all: &[MaterialDef]) -> super::water::Kinds {
    let t = table(map_materials, all);
    kinds_of(&t.materials, &t.ids, t.n)
}

/// The top levels a picture whose frames are `w` x `h` pixels leaves out of the `k` the texture
/// detail allows: only large pictures (at least 512 px on their shorter side), and only while their
/// frames stay multiples of 8 px (the atlas's mipmaps halve them three times more) and at least
/// 128 px.
/// A picture of the atlas as the texture detail sees it: its texels per world pixel and its frame's size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measure {
    density: f32,
    w: u32,
    h: u32,
}

impl Measure {
    /// The top levels `plan` leaves out of it.
    fn skip(&self, plan: super::detail::Plan) -> u32 {
        fit_skip(plan.ground(self.density), self.w, self.h)
    }
}

/// The top levels `plan` leaves out of each picture measured.
fn skips(measures: &[Measure], plan: super::detail::Plan) -> Vec<u32> {
    measures.iter().map(|m| m.skip(plan)).collect()
}

fn fit_skip(k: u32, w: u32, h: u32) -> u32 {
    if w.min(h) < 512 {
        return 0;
    }
    (0..=k).rev().find(|&j| w.is_multiple_of(8 << j) && h.is_multiple_of(8 << j) && (w.min(h) >> j) >= 128).unwrap_or(0)
}

/// The edit counters of chunk (`cx`, `cy`) and its neighbours, as its cell texture was made with.
fn chunk_revs(g: &crate::ground::Ground, cx: u32, cy: u32) -> u64 {
    let mut revs: u64 = 0;
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let (x, y) = (cx as i64 + dx, cy as i64 + dy);
            if x >= 0 && y >= 0 {
                revs = revs.wrapping_mul(31).wrapping_add(g.rev(x as u32, y as u32) as u64 + 1);
            }
        }
    }
    revs
}

/// The cell texture of chunk (`cx`, `cy`): its cells and a border of two cells from its
/// neighbours, a cell's value in red (alpha 255); past the map's edge the edge cells go on (no
/// ragged border against the background). The chunk's own cells are copied a row at a time (a
/// chunk of one value at once): the whole 1,024 x 1,024 Wilds is 1,024 chunks, which the map's
/// picture for a minimap builds in the frame the map is entered. A cell of a material with a
/// shore (`shores`: how many cells it reaches, by cell value; 0 = none) holds in green how far it
/// lies from the material's border, in quarter cells ([`crate::ground::distances_inside`]); a cell
/// of a material that lies over its neighbours (`over`, by cell value: a deck) counts as inside
/// and holds the largest such distance.
fn cell_bytes(g: &crate::ground::Ground, cx: u32, cy: u32, shores: &[u8], over: &[bool]) -> Vec<u8> {
    use crate::ground::GroundChunk;
    let (ox, oy) = ((cx * CHUNK_CELLS) as i32 - 2, (cy * CHUNK_CELLS) as i32 - 2);
    let (gw, gh) = g.size();
    let mut bytes = vec![0u8; (SIDE * SIDE * 4) as usize];
    let at = |x: i32, y: i32| g.get((ox + x).clamp(0, gw as i32 - 1), (oy + y).clamp(0, gh as i32 - 1));
    let mut put = |x: u32, y: u32, v: u8| {
        let i = ((y * SIDE + x) * 4) as usize;
        bytes[i] = v;
        bytes[i + 3] = 255;
    };
    // The border (and past the map's edge, where cells are clamped).
    for b in [0, 1, SIDE - 2, SIDE - 1] {
        for x in 0..SIDE {
            put(x, b, at(x as i32, b as i32));
        }
        for y in 2..SIDE - 2 {
            put(b, y, at(b as i32, y as i32));
        }
    }
    // The chunk's own cells; a chunk at the map's right or bottom edge reaches past it (the
    // grid is whole chunks) and takes the clamped cells one by one.
    let inside = (cx + 1) * CHUNK_CELLS <= gw && (cy + 1) * CHUNK_CELLS <= gh;
    match g.chunk(cx, cy).filter(|_| inside) {
        Some(GroundChunk::Fill(v)) => {
            for y in 2..SIDE - 2 {
                for x in 2..SIDE - 2 {
                    put(x, y, *v);
                }
            }
        }
        Some(GroundChunk::Cells(cells)) => {
            let side = CHUNK_CELLS as usize;
            for y in 0..side {
                for (x, v) in cells[y * side..(y + 1) * side].iter().enumerate() {
                    put(x as u32 + 2, y as u32 + 2, *v);
                }
            }
        }
        None => {
            for y in 2..SIDE - 2 {
                for x in 2..SIDE - 2 {
                    put(x, y, at(x as i32, y as i32));
                }
            }
        }
    }
    // The distances inside materials with a shore, each found once over the texture's cells.
    let mut seen = [false; 256];
    for i in (0..bytes.len()).step_by(4) {
        seen[bytes[i] as usize] = true;
    }
    for (v, _) in seen.iter().enumerate().skip(1).filter(|(_, s)| **s) {
        let reach = shores.get(v).copied().unwrap_or(0);
        if reach == 0 {
            continue;
        }
        // (Open water all round: the whole reach everywhere, nothing to look for.)
        let (cw, ch) = g.chunks_size();
        let open = (-1i64..=1).all(|dy| {
            (-1i64..=1).all(|dx| {
                let (x, y) = ((cx as i64 + dx).clamp(0, cw as i64 - 1), (cy as i64 + dy).clamp(0, ch as i64 - 1));
                g.chunk(x as u32, y as u32) == Some(&GroundChunk::Fill(v as u8))
            })
        });
        let d = if open {
            vec![reach as f32; (SIDE * SIDE) as usize]
        } else {
            crate::ground::distances_inside(g, v as u8, (ox, oy), (SIDE, SIDE), reach as u32, &|c| over.get(c as usize).copied().unwrap_or(false))
        };
        for (i, d) in d.into_iter().enumerate() {
            let c = bytes[i * 4] as usize;
            if c == v || over.get(c).copied().unwrap_or(false) {
                bytes[i * 4 + 1] = bytes[i * 4 + 1].max((d * 4.0).round().min(255.0) as u8);
            }
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::Ground;

    /// The cell texture of chunk (`cx`, `cy`), cell by cell: what [`cell_bytes`] makes faster.
    fn cell_bytes_slowly(g: &Ground, cx: u32, cy: u32) -> Vec<u8> {
        let (ox, oy) = ((cx * CHUNK_CELLS) as i32 - 2, (cy * CHUNK_CELLS) as i32 - 2);
        let (gw, gh) = g.size();
        let mut bytes = vec![0u8; (SIDE * SIDE * 4) as usize];
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let i = ((y as u32 * SIDE + x as u32) * 4) as usize;
                bytes[i] = g.get((ox + x).clamp(0, gw as i32 - 1), (oy + y).clamp(0, gh as i32 - 1));
                bytes[i + 3] = 255;
            }
        }
        bytes
    }

    /// The game lets go of the ground's pictures and an atlas made later reads them again: the
    /// atlas is the one made from the held pictures, byte for byte (the materials of the map, a
    /// second texture and a detail picture, one with no file: its stand-in).
    #[test]
    fn an_atlas_of_pictures_read_again_is_the_held_ones() {
        let dir = std::env::temp_dir().join(format!("rustpg-atlas-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let picture = |name: &str, w: u32, h: u32, seed: u32| {
            // (Clear pixels too: the reading bleeds colour into them, as the loading does.)
            let px = (0..w * h).flat_map(|k| [(k * 7 + seed) as u8, (k * 3 + seed * 5) as u8, (k / 5 + seed) as u8, if (k + seed).is_multiple_of(9) { 0 } else { 255 }]).collect();
            let path = dir.join(name);
            std::fs::write(&path, crate::imageio::Rgba { w, h, px }.encode().unwrap()).unwrap();
            path
        };
        let defs = vec![
            MaterialDef { texture: "grass.png".into(), second_texture: "moss.png".into(), detail: "flowers.png".into(), ..MaterialDef::fresh("grass") },
            MaterialDef { texture: "sand.png".into(), frames: 2, ..MaterialDef::fresh("sand") },
            MaterialDef { texture: "gone.png".into(), ..MaterialDef::fresh("gone") },
            MaterialDef { texture: "rock.png".into(), ..MaterialDef::fresh("rock") },
        ];
        let files = GroundFiles {
            materials: [("grass", picture("grass.png", 64, 64, 1)), ("sand", picture("sand.png", 128, 64, 2)), ("rock", picture("rock.png", 32, 32, 3))].into_iter().map(|(k, p)| (k.to_string(), p)).collect(),
            extras: [("moss.png", picture("moss.png", 32, 32, 4)), ("flowers.png", picture("flowers.png", 16, 16, 5))].into_iter().map(|(k, p)| (k.to_string(), p)).collect(),
        };
        let held = |m: &HashMap<String, std::path::PathBuf>| m.iter().map(|(k, p)| (k.clone(), std::sync::Arc::new(super::super::decode_file(p).unwrap()))).collect::<HashMap<_, _>>();
        // (The one that didn't load is held as its stand-in either way.)
        let stand_in: HashMap<String, std::sync::Arc<Image>> = [("gone".to_string(), std::sync::Arc::new(super::super::placeholder(64, 64)))].into();
        let mut images = held(&files.materials);
        images.extend(stand_in.clone());
        let eager = AtlasInputs { images, extras: held(&files.extras), files: Default::default(), defs: defs.clone(), limit: 8192, generation: 1, plan: super::super::detail::Plan::FULL };
        let read = AtlasInputs { images: stand_in, extras: HashMap::new(), files: std::sync::Arc::new(files), defs, limit: 8192, generation: 1, plan: super::super::detail::Plan::FULL };
        let map = ["sand", "grass", "gone"].map(String::from);
        let (a, b) = (build_atlas(&map, &eager), build_atlas(&map, &read));
        assert!(a.atlas.bytes == b.atlas.bytes && (a.atlas.width, a.atlas.height) == (b.atlas.width, b.atlas.height));
        assert!(a.mips.len() == b.mips.len() && a.mips.iter().zip(&b.mips).all(|(x, y)| x.bytes == y.bytes));
        assert!(a.info == b.info && a.px == b.px && a.key == b.key && a.shores == b.shores && a.overs == b.overs);
        // (Something was copied in: not two empty atlases alike.)
        assert!(a.atlas.bytes.iter().any(|&b| b != 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The water's kinds made from the definitions alone (a map change starts its water field before
    /// its atlas) are the atlas's: water with a bed the map uses and one it doesn't, a deck, a
    /// material without a definition, the bed of one the map lists twice.
    #[test]
    fn the_water_kinds_without_the_atlas_are_the_atlas_s() {
        let water = |bed: &str| Some(crate::ground::WaterLook { bed: bed.into(), ..Default::default() });
        let defs = vec![
            MaterialDef { water: water("sand"), ..MaterialDef::fresh("pond") },
            MaterialDef { water: water("mud"), ..MaterialDef::fresh("river") },
            MaterialDef { lies_over: true, ..MaterialDef::fresh("planks") },
            MaterialDef::fresh("sand"),
            MaterialDef::fresh("mud"),
            MaterialDef { water: water(""), ..MaterialDef::fresh("sea") },
        ];
        let inputs = AtlasInputs { images: HashMap::new(), extras: HashMap::new(), files: Default::default(), defs: defs.clone(), limit: 8192, generation: 1, plan: super::super::detail::Plan::FULL };
        for map in [vec!["grass", "pond", "planks", "sand"], vec!["river", "sea", "unknown", "river"], vec![]] {
            let map: Vec<String> = map.into_iter().map(String::from).collect();
            let (a, b) = (build_atlas(&map, &inputs).kinds, atlas_kinds(&map, &defs));
            assert!(a.water == b.water && a.deck == b.deck && a.bed == b.bed, "{map:?}");
        }
    }

    /// The atlas made at a texture detail that leaves top levels out is the whole atlas's lower
    /// levels, slot by slot (each material's frames, the second texture's and the detail picture's,
    /// byte for byte: the same box filter halves both), with its density in the material table
    /// halved as often; small pictures are kept whole.
    #[test]
    fn an_atlas_with_less_detail_is_the_whole_ones_levels() {
        use super::super::detail::Plan;
        use crate::settings::TextureDetail;
        let picture = |w: u16, h: u16, seed: u32| {
            let mut img = Image::gen_image_color(w, h, Color::new(0.0, 0.0, 0.0, 1.0));
            for (k, px) in img.bytes.chunks_mut(4).enumerate() {
                let k = (k as u32).wrapping_mul(2654435761).wrapping_add(seed.wrapping_mul(97));
                px.copy_from_slice(&[(k >> 24) as u8, (k >> 16) as u8, (k >> 8) as u8, 255]);
            }
            std::sync::Arc::new(img)
        };
        let defs = vec![
            MaterialDef { texture: "grass.png".into(), second_texture: "moss.png".into(), detail: "flowers.png".into(), texels: 4.0, detail_size: 4.0, ..MaterialDef::fresh("grass") },
            MaterialDef { texture: "water.png".into(), frames: 4, texels: 4.0, ..MaterialDef::fresh("water") },
            MaterialDef { texture: "small.png".into(), texels: 4.0, ..MaterialDef::fresh("small") },
        ];
        let images: HashMap<String, std::sync::Arc<Image>> = [("grass", picture(1024, 1024, 1)), ("water", picture(2048, 512, 2)), ("small", picture(320, 296, 3))].into_iter().map(|(k, p)| (k.to_string(), p)).collect();
        let extras: HashMap<String, std::sync::Arc<Image>> = [("moss.png", picture(1024, 1024, 4)), ("flowers.png", picture(512, 512, 5))].into_iter().map(|(k, p)| (k.to_string(), p)).collect();
        let inputs = |plan| AtlasInputs { images: images.clone(), extras: extras.clone(), files: Default::default(), defs: defs.clone(), limit: 8192, generation: 1, plan };
        let map = ["grass", "water", "small"].map(String::from);
        let full = build_atlas(&map, &inputs(Plan::FULL));
        // (A 1280 x 720 window: the ground's shader never picks level 0 of 4 texels per world pixel.)
        let plan = Plan::of(TextureDetail::Automatic, 1.5);
        assert_eq!(plan.ground(4.0), 1);
        let less = build_atlas(&map, &inputs(plan));
        assert!(less.atlas.bytes.len() < full.atlas.bytes.len() / 2, "{:?} of {:?}", (less.atlas.width, less.atlas.height), (full.atlas.width, full.atlas.height));
        assert_ne!(full.key, less.key);
        let info = |a: &AtlasMade, v: usize, row: usize| {
            let i = (row * INFO_W as usize + v) * 4;
            [a.info[i], a.info[i + 1], a.info[i + 2], a.info[i + 3]]
        };
        // The level of `a` (0 = the atlas) and a slot's rectangle in it: x, y, w, h.
        let level = |a: &AtlasMade, j: usize| if j == 0 { a.atlas.clone() } else { a.mips[j - 1].clone() };
        let region = |img: &Image, (x, y, w, h): (u32, u32, u32, u32)| -> Vec<u8> {
            (y..y + h).flat_map(|r| img.bytes[((r * img.width as u32 + x) * 4) as usize..((r * img.width as u32 + x + w) * 4) as usize].to_vec()).collect()
        };
        // Where material v's picture of `row` is at level j of `a`: its own picture (row 0: the
        // square slot of its frames), its second texture (row 5), its detail picture (row 6).
        let place = |a: &AtlasMade, v: usize, row: usize, j: u32| {
            let p = info(a, v, row);
            let (w, h) = if row == 0 { let side = info(a, v, 4)[1] as u32 * 8; (side, side) } else { (p[2] as u32 * 8, p[3] as u32 * 8) };
            ((p[0] as u32 * 32) >> j, (p[1] as u32 * 32) >> j, w >> j, h >> j)
        };
        for (v, row, skipped) in [(1, 0, 1), (1, 5, 1), (1, 6, 1), (2, 0, 1), (3, 0, 0)] {
            for j in 0..3 - skipped {
                let (f, l) = (place(&full, v, row, j + skipped), place(&less, v, row, j));
                assert_eq!((f.2, f.3), (l.2, l.3), "material {v} row {row}: its size at level {j}");
                assert!(region(&level(&full, (j + skipped) as usize), f) == region(&level(&less, j as usize), l), "material {v} row {row}: level {j} of the smaller atlas is level {} of the whole one", j + skipped);
            }
            if row == 0 {
                assert_eq!(info(&full, v, 4)[0] as u32, (info(&less, v, 4)[0] as u32) << skipped, "{v}: its texels per world pixel");
            }
        }
    }

    /// Every chunk's texture is the one made cell by cell: chunks of one value, painted ones,
    /// their borders, the map's edges (a map not a whole number of chunks wide).
    #[test]
    fn chunk_textures_are_the_cells() {
        let (w, h) = (crate::map::CHUNK_SIZE * 2 + 7, crate::map::CHUNK_SIZE + 5);
        let mut g = Ground::new(w, h);
        g.fill(1);
        let span = (crate::map::CHUNK_SIZE * crate::project::TILE_SIZE) as f32;
        g.paint_rect((span, 0.0), (span * 2.0 - 1.0, span - 1.0), 2);
        let mut seed = 3u32;
        for _ in 0..40 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let (x, y) = ((seed >> 8) % (w * 32), (seed >> 4) % (h * 32));
            g.paint_circle((x as f32, y as f32), 8.0 + (seed % 50) as f32, 1 + (seed % 4) as u8);
        }
        let (cw, ch) = g.chunks_size();
        for cy in 0..ch {
            for cx in 0..cw {
                assert!(cell_bytes(&g, cx, cy, &[], &[]) == cell_bytes_slowly(&g, cx, cy), "chunk {cx},{cy}");
            }
        }
    }
}
