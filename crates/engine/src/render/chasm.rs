//! Chasms (0.43, *Chasms and ravines*): ground materials with a depth
//! ([`crate::ground::MaterialDef::depth`]) are drawn as holes in the ground. The scene's ground
//! shader cuts the ground out where such cells are (`fs_terrain`, by the bilinear share of chasm
//! cells: info row 13 of the material table marks them), the chunk's ground is drawn again that
//! deep for the floor (dark, lava or water: [`crate::ground::ChasmFloor`]), and rock walls go
//! down along the painted edge: a mesh made here, by marching squares over the material's cells
//! (the same half line the cut follows), roughened by noise that is nothing at the rim, with
//! smooth normals, faded darker with depth by the shader (`chasm_wall` in `scene3d.rs`). Where a
//! chasm meets the map's edge a flat rock face closes it there (the skirt), only along that stretch.
//!
//! The walls are made per chunk of the ground ([`build_chunk`]) and kept by the edits of the
//! chunk and its eight neighbours (a chunk's walls read a cell or two of them): painting in the
//! editor makes only the chunks it touched again ([`Chasms::update`]).

use std::collections::HashMap;
use std::rc::Rc;

use gfx::prelude::*;
use gfx::scene::SceneMesh;

use crate::defs::Database;
use crate::ground::{Ground, GroundChunk, MaterialDef, CELL, CHUNK_CELLS};
use crate::map::Map;

/// A wall's rows: one about every this many world pixels down.
const ROW: f32 = 14.0;
/// How far the rock stands out of a wall's line or back from it at most (world pixels).
const ROUGH: f32 = 30.0;
/// How far a wall's rock stands back into the ground from its rim's line at most (world pixels):
/// a chasm's floor is drawn two cells past its own cells (`chasm_floor_here` in `scene3d.rs`), and
/// a point of the rim's line is half a cell from one of them, so the floor is always under it.
const RECESS: f32 = CELL as f32;
/// World pixels one repeat of a wall's picture covers (along the wall and down: `chasm_wall`).
pub const WALL_REPEAT: f32 = 256.0;
/// The side of the built-in rock picture (texels; it covers [`WALL_REPEAT`] world pixels).
const ROCK_SIDE: usize = 512;

/// The chasm materials of a map by cell value (index = cell value; 0 = no ground): how deep, the
/// floor's code ([`crate::ground::ChasmFloor::code`], 0 = no chasm) and the wall picture's file.
#[derive(Clone, Debug, PartialEq)]
pub struct Specs {
    pub depth: Vec<f32>,
    pub floor: Vec<u8>,
    pub wall: Vec<String>,
}

impl Specs {
    /// Those of a map's material list `materials` (its first 255) and the definitions `defs`.
    pub fn of(materials: &[String], defs: &[MaterialDef]) -> Specs {
        let mut s = Specs { depth: vec![0.0; 256], floor: vec![0; 256], wall: vec![String::new(); 256] };
        for (k, id) in materials.iter().take(255).enumerate() {
            if let Some(d) = defs.iter().find(|d| d.id == *id).filter(|d| d.is_chasm()) {
                s.depth[k + 1] = d.depth.min(4096.0);
                s.floor[k + 1] = d.floor.code();
                s.wall[k + 1] = d.wall_texture.clone();
            }
        }
        s
    }

    /// Whether the map has a chasm material at all.
    pub fn any(&self) -> bool {
        self.depth.iter().any(|d| *d > 0.0)
    }

    /// The deepest chasm's depth (0 without one).
    pub fn deepest(&self) -> f32 {
        self.depth.iter().copied().fold(0.0, f32::max)
    }
}

/// One chasm material's walls in a chunk: cell value, vertices, triangles.
pub struct Part {
    pub value: u8,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// A chasm floor to draw in a chunk: the cells of `value` there (and a cell round them), clipped
/// to the map (world pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorRect {
    pub value: u8,
    pub rect: Rect,
}

/// What a chunk's chasms are made of ([`build_chunk`]).
#[derive(Default)]
pub struct Built {
    pub parts: Vec<Part>,
    pub floors: Vec<FloorRect>,
}

fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn vnoise(p: Vec3) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - 2.0 * t);
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let mut s = 0.0;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = if dx == 1 { t.x } else { 1.0 - t.x } * if dy == 1 { t.y } else { 1.0 - t.y } * if dz == 1 { t.z } else { 1.0 - t.z };
                s += w * hash3(x + dx, y + dy, z + dz);
            }
        }
    }
    s
}

/// How far the rock stands out at world point `p` (0..1): by the place alone, so neighbouring
/// pieces of wall (and chunks) meet without cracks.
fn rough(p: Vec3) -> f32 {
    let n = vnoise(p / 70.0) * 0.45 + vnoise(p / 26.0 + Vec3::splat(5.1)) * 0.35 + vnoise(p / 9.0 + Vec3::splat(17.3)) * 0.2;
    (0.5 + (n - 0.5) * 2.2).clamp(0.0, 1.0)
}

/// A wall's vertex: its rim point (quarter pixels), its row and the depth its rim lies at
/// (quarter pixels): vertices are shared by the pieces of wall that meet there.
type VKey = (i32, i32, u32, i32);

/// What a chunk's walls are put together from: the vertices (with their normals summed), the
/// triangles of the chunk's own squares.
struct Mesher {
    index: HashMap<VKey, u32>,
    pos: Vec<Vec3>,
    normal: Vec<Vec3>,
    tris: Vec<[u32; 3]>,
}

impl Mesher {
    fn new() -> Mesher {
        Mesher { index: HashMap::new(), pos: Vec::new(), normal: Vec::new(), tris: Vec::new() }
    }

    fn vertex(&mut self, key: VKey, at: impl FnOnce() -> Vec3) -> u32 {
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        let i = self.pos.len() as u32;
        self.pos.push(at());
        self.normal.push(Vec3::ZERO);
        self.index.insert(key, i);
        i
    }

    /// A quad of the wall (`a b` along the top, `d c` below them) facing `n` (x, z): its faces'
    /// normals summed into its corners (weighed by their areas), its triangles kept when `own`.
    fn quad(&mut self, [a, b, c, d]: [u32; 4], n: Vec2, own: bool) {
        for tri in [[a, b, c], [a, c, d]] {
            let (p0, p1, p2) = (self.pos[tri[0] as usize], self.pos[tri[1] as usize], self.pos[tri[2] as usize]);
            let mut nn = (p1 - p0).cross(p2 - p0);
            if vec2(nn.x, nn.z).dot(n) < 0.0 {
                nn = -nn;
            }
            for k in tri {
                self.normal[k as usize] += nn;
            }
            if own {
                self.tris.push(tri);
            }
        }
    }

    /// The part of value `v` made of the triangles kept (only the vertices they use).
    fn part(self, v: u8) -> Option<Part> {
        if self.tris.is_empty() {
            return None;
        }
        let mut remap = vec![u32::MAX; self.pos.len()];
        let mut vertices = Vec::new();
        let mut indices = Vec::with_capacity(self.tris.len() * 3);
        for k in self.tris.into_iter().flatten() {
            if remap[k as usize] == u32::MAX {
                remap[k as usize] = vertices.len() as u32;
                let p = self.pos[k as usize];
                let n = self.normal[k as usize].normalize_or_zero();
                vertices.push(Vertex { position: p, uv: vec2(p.x + p.z, -p.y) / WALL_REPEAT, color: [255; 4], normal: vec4(n.x, n.y, n.z, 0.0) });
            }
            indices.push(remap[k as usize]);
        }
        Some(Part { value: v, vertices, indices })
    }
}

/// The marching squares' half line through the square of cells (i, j)..(i + 1, j + 1) for the
/// cells `inside` says (a, b, c, d = top left, top right, bottom right, bottom left): segments
/// between the middles of the square's sides (world pixels).
fn segments(i: i32, j: i32, inside: [bool; 4], out: &mut Vec<(Vec2, Vec2)>) {
    let c = CELL as f32;
    let k = inside[0] as u8 | (inside[1] as u8) << 1 | (inside[2] as u8) << 2 | (inside[3] as u8) << 3;
    if k == 0 || k == 15 {
        return;
    }
    let (x0, y0) = ((i as f32 + 0.5) * c, (j as f32 + 0.5) * c);
    let top = vec2(x0 + c * 0.5, y0);
    let right = vec2(x0 + c, y0 + c * 0.5);
    let bottom = vec2(x0 + c * 0.5, y0 + c);
    let left = vec2(x0, y0 + c * 0.5);
    match k {
        1 | 14 => out.push((left, top)),
        2 | 13 => out.push((top, right)),
        3 | 12 => out.push((left, right)),
        4 | 11 => out.push((right, bottom)),
        6 | 9 => out.push((top, bottom)),
        7 | 8 => out.push((left, bottom)),
        5 => out.extend([(left, top), (right, bottom)]),
        10 => out.extend([(top, right), (left, bottom)]),
        _ => {}
    }
}

/// Whether chunk (`cx`, `cy`) or one of its eight neighbours holds a chasm cell.
fn chasm_near(g: &Ground, specs: &Specs, cx: u32, cy: u32) -> bool {
    let (cw, ch) = g.chunks_size();
    for y in cy.saturating_sub(1)..(cy + 2).min(ch) {
        for x in cx.saturating_sub(1)..(cx + 2).min(cw) {
            let has = match g.chunk(x, y) {
                Some(GroundChunk::Fill(v)) => specs.depth[*v as usize] > 0.0,
                Some(GroundChunk::Cells(cells)) => cells.iter().any(|v| specs.depth[*v as usize] > 0.0),
                None => false,
            };
            if has {
                return true;
            }
        }
    }
    false
}

/// The chasms' walls and floors of chunk (`cx`, `cy`) of ground `g`: each chasm material's walls
/// along the squares of cells the chunk owns (those whose bottom right cell is its own; the first
/// row and column of the map's squares reach past its edge), from the ground (or a shallower
/// chasm beside it) down to its depth, facing into the hole, their normals smoothed with the
/// squares round the chunk too (so neighbouring chunks meet without a seam); the skirt where its
/// cells at the map's edge are a chasm; the floors' rectangles over its own cells. Outside the map
/// the cells at its edge go on (a chasm reaching the edge stays open there: the skirt closes it).
pub fn build_chunk(g: &Ground, specs: &Specs, cx: u32, cy: u32) -> Built {
    let (w, h) = g.size();
    let mut out = Built::default();
    if w == 0 || h == 0 {
        return out;
    }
    let (wi, hi) = (w as i32, h as i32);
    let c = CELL as f32;
    let (mw, mh) = (w as f32 * c, h as f32 * c);
    let cc = CHUNK_CELLS as i32;
    let at = |x: i32, y: i32| g.get(x.clamp(0, wi - 1), y.clamp(0, hi - 1));
    // The squares the chunk owns, and those round them (normals only).
    let own_x = (cx as i32 * cc - 1, ((cx as i32 + 1) * cc - 1).min(wi));
    let own_y = (cy as i32 * cc - 1, ((cy as i32 + 1) * cc - 1).min(hi));
    if own_x.0 >= own_x.1 || own_y.0 >= own_y.1 {
        return out;
    }
    let ring_x = ((own_x.0 - 1).max(-1), (own_x.1 + 1).min(wi));
    let ring_y = ((own_y.0 - 1).max(-1), (own_y.1 + 1).min(hi));
    let clamp_map = |p: Vec2| vec2(p.x.clamp(0.0, mw), p.y.clamp(0.0, mh));
    let mut values: Vec<u8> = Vec::new();
    for y in ring_y.0..=ring_y.1 {
        for x in ring_x.0..=ring_x.1 {
            let v = at(x, y);
            if specs.depth[v as usize] > 0.0 && !values.contains(&v) {
                values.push(v);
            }
        }
    }
    values.sort_unstable();
    let mut segs: Vec<(Vec2, Vec2)> = Vec::new();
    for &v in &values {
        let dv = specs.depth[v as usize];
        let mut mesh = Mesher::new();
        // The share of `v`'s cells round ground point `p` (as the shader's cut: bilinear).
        let share = |p: Vec2| {
            let q = p / c - Vec2::splat(0.5);
            let f = q.floor();
            let t = q - f;
            let s = |dx: i32, dy: i32| (at(f.x as i32 + dx, f.y as i32 + dy) == v) as u8 as f32;
            (s(0, 0) * (1.0 - t.x) + s(1, 0) * t.x) * (1.0 - t.y) + (s(0, 1) * (1.0 - t.x) + s(1, 1) * t.x) * t.y
        };
        // A wall point: rim point `e` (on the map), row `r` of `rows` from depth `top` down to
        // `dv`; the rock stands out by the place, nothing at the rim nor at the map's edge (where
        // the skirt meets the wall).
        let point = |e: Vec2, top: f32, r: u32, rows: u32| {
            let f = r as f32 / rows as f32;
            let y = -(top + (dv - top) * f);
            let border = e.x.min(e.y).min(mw - e.x).min(mh - e.y);
            // (No further out than half as far as it has gone down, so it never hangs over the
            // hole as a lump (a shallow chasm's top rows); less than its distance to the map's edge:
            // the wall never reaches past it, and where it meets the edge it is the skirt's own line.)
            let ends = ((dv - top) * f / ROUGH).min(1.0) * ((border - c * 0.5) / (ROUGH * 0.5)).clamp(0.0, 1.0);
            let q = vec3(e.x, y, e.y);
            let mut off = vec2(rough(q) - 0.5, rough(q + vec3(41.7, 13.1, 77.3)) - 0.5) * ROUGH * ends;
            // (Never further back into the ground than the floor reaches under it: the ground
            // beneath the floor would show through there.)
            let n = vec2(share(e + Vec2::X) - share(e - Vec2::X), share(e + Vec2::Y) - share(e - Vec2::Y)).normalize_or_zero();
            let back = off.dot(n);
            if back < -RECESS {
                off -= n * (back + RECESS);
            }
            let p = clamp_map(e + off);
            vec3(p.x, y, p.y)
        };
        let key = |e: Vec2, r: u32, top: f32| -> VKey { ((e.x * 4.0).round() as i32, (e.y * 4.0).round() as i32, r, (top * 4.0).round() as i32) };
        for j in ring_y.0..ring_y.1 {
            for i in ring_x.0..ring_x.1 {
                let cells = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                segs.clear();
                segments(i, j, cells.map(|x| x == v), &mut segs);
                if segs.is_empty() {
                    continue;
                }
                // (Its top: the ground, or the shallowest other chasm beside it; one as deep or
                // deeper has walls of its own there.)
                let top = cells.iter().filter(|x| **x != v).map(|x| specs.depth[*x as usize]).fold(f32::MAX, f32::min);
                if top >= dv {
                    continue;
                }
                let rows = ((dv - top) / ROW).ceil().max(1.0) as u32;
                let own = (own_x.0..own_x.1).contains(&i) && (own_y.0..own_y.1).contains(&j);
                for &(p, q) in &segs {
                    let (p, q) = (clamp_map(p), clamp_map(q));
                    if p.distance(q) < 0.01 {
                        continue;
                    }
                    let along = (q - p).normalize();
                    let mut n = vec2(-along.y, along.x);
                    let mid = (p + q) * 0.5;
                    if share(mid + n * 2.0) < share(mid - n * 2.0) {
                        n = -n;
                    }
                    for r in 0..rows {
                        let a = mesh.vertex(key(p, r, top), || point(p, top, r, rows));
                        let b = mesh.vertex(key(q, r, top), || point(q, top, r, rows));
                        let cq = mesh.vertex(key(q, r + 1, top), || point(q, top, r + 1, rows));
                        let d = mesh.vertex(key(p, r + 1, top), || point(p, top, r + 1, rows));
                        mesh.quad([a, b, cq, d], n, own);
                    }
                }
            }
        }
        // The skirt: a flat face of rock along the map's edge where its own edge cells are this
        // chasm, facing the camera (south and east: out of the map; north and west: into it).
        let rows = (dv / ROW).ceil().max(1.0) as u32;
        let flat = |e: Vec2, r: u32| vec3(e.x, -dv * r as f32 / rows as f32, e.y);
        let xs = (cx * CHUNK_CELLS) as i32..(((cx + 1) * CHUNK_CELLS) as i32).min(wi);
        let ys = (cy * CHUNK_CELLS) as i32..(((cy + 1) * CHUNK_CELLS) as i32).min(hi);
        let mut edges: Vec<(Vec2, Vec2, Vec2)> = Vec::new();
        if cy == 0 {
            edges.extend(xs.clone().filter(|&x| at(x, 0) == v).map(|x| (vec2(x as f32 * c, 0.0), vec2((x + 1) as f32 * c, 0.0), Vec2::Y)));
        }
        if ys.end == hi {
            edges.extend(xs.clone().filter(|&x| at(x, hi - 1) == v).map(|x| (vec2(x as f32 * c, mh), vec2((x + 1) as f32 * c, mh), Vec2::Y)));
        }
        if cx == 0 {
            edges.extend(ys.clone().filter(|&y| at(0, y) == v).map(|y| (vec2(0.0, y as f32 * c), vec2(0.0, (y + 1) as f32 * c), Vec2::X)));
        }
        if xs.end == wi {
            edges.extend(ys.clone().filter(|&y| at(wi - 1, y) == v).map(|y| (vec2(mw, y as f32 * c), vec2(mw, (y + 1) as f32 * c), Vec2::X)));
        }
        for (p, q, n) in edges {
            for r in 0..rows {
                let a = mesh.vertex(key(p, r, 0.0), || flat(p, r));
                let b = mesh.vertex(key(q, r, 0.0), || flat(q, r));
                let cq = mesh.vertex(key(q, r + 1, 0.0), || flat(q, r + 1));
                let d = mesh.vertex(key(p, r + 1, 0.0), || flat(p, r + 1));
                mesh.quad([a, b, cq, d], n, true);
            }
        }
        out.parts.extend(mesh.part(v));
        // The floor: the box of its own cells here and two cells round them (it reaches under the
        // walls: [`RECESS`], `chasm_floor_here` in `scene3d.rs`).
        let (mut lo, mut hi2) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for y in ys.clone() {
            for x in xs.clone() {
                if g.get(x, y) == v {
                    lo = (lo.0.min(x), lo.1.min(y));
                    hi2 = (hi2.0.max(x), hi2.1.max(y));
                }
            }
        }
        if lo.0 <= hi2.0 {
            let (x0, y0) = (((lo.0 - 2) as f32 * c).max(0.0), ((lo.1 - 2) as f32 * c).max(0.0));
            let (x1, y1) = (((hi2.0 + 3) as f32 * c).min(mw), ((hi2.1 + 3) as f32 * c).min(mh));
            out.floors.push(FloorRect { value: v, rect: Rect::new(x0, y0, x1 - x0, y1 - y0) });
        }
    }
    out
}

/// The built-in rock of the walls: a seamless picture of broken grey-brown rock, `ROCK_SIDE`
/// texels a side: facets of two sizes (cells round scattered points, each a little lighter or
/// darker and shaded across as if turned to the light, darker in the joints between them) over
/// fine grain, with no bands, so a long wall shows no even repeat.
pub fn rock_picture() -> Image {
    let n = ROCK_SIDE;
    let side = n as f32;
    // Value noise on a lattice that wraps after `period` cells (seamless at the picture's edge).
    let lattice = |x: f32, y: f32, period: i32, seed: i32| {
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = (x - fx, y - fy);
        let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let at = |i: i32, j: i32| hash3(i.rem_euclid(period), j.rem_euclid(period), seed);
        let (i, j) = (fx as i32, fy as i32);
        let a = at(i, j) + (at(i + 1, j) - at(i, j)) * tx;
        let b = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * tx;
        a + (b - a) * ty
    };
    // Facets: the nearest and second nearest of points scattered one a cell over a grid that wraps
    // after `period` cells; the nearest one's cell, and where the point lies from it.
    let facets = |x: f32, y: f32, period: i32, seed: i32| {
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let (mut d1, mut d2, mut id, mut off) = (f32::MAX, f32::MAX, (0, 0), Vec2::ZERO);
        for j in -1..=1 {
            for i in -1..=1 {
                let (gx, gy) = ((cx + i).rem_euclid(period), (cy + j).rem_euclid(period));
                let p = vec2((cx + i) as f32 + 0.1 + 0.8 * hash3(gx, gy, seed), (cy + j) as f32 + 0.1 + 0.8 * hash3(gx, gy, seed + 1));
                let d = vec2(x, y) - p;
                let l = d.length();
                if l < d1 {
                    (d2, d1, id, off) = (d1, l, (gx, gy), d);
                } else if l < d2 {
                    d2 = l;
                }
            }
        }
        (d2 - d1, id, off)
    };
    let mut img = Image::gen_image_color(n as u16, n as u16, Color::new(0.0, 0.0, 0.0, 1.0));
    for y in 0..n {
        for x in 0..n {
            let (u, v) = (x as f32 / side, y as f32 / side);
            // (Grain: every scale nearly as strong as the last, so it stays rough up close.)
            let mut grain = 0.0;
            let mut amp = 0.35;
            for (k, period) in [8, 16, 32, 64, 128].into_iter().enumerate() {
                grain += amp * (lattice(u * period as f32, v * period as f32, period, 11 + k as i32) - 0.5);
                amp *= 0.72;
            }
            // (The facets' edges wander: their places are moved a little by noise.)
            let wob = vec2(lattice(u * 12.0, v * 12.0, 12, 21) - 0.5, lattice(u * 12.0, v * 12.0, 12, 23) - 0.5) * 0.9;
            let mut shade = 0.62 + grain;
            for (period, seed, weight) in [(5, 31, 1.0), (13, 41, 0.6)] {
                let q = vec2(u, v) * period as f32 + wob * (period as f32 / 8.0).min(1.0);
                let (gap, id, off) = facets(q.x, q.y, period, seed);
                let tone = hash3(id.0, id.1, seed + 2) - 0.5;
                let turn = vec2(hash3(id.0, id.1, seed + 3) - 0.5, hash3(id.0, id.1, seed + 4) - 0.35);
                shade += weight * (tone * 0.16 + off.dot(turn) * 0.28);
                // (The joint between two facets: a dark line with a light lip above it.)
                shade -= weight * 0.30 * (1.0 - (gap / 0.07).min(1.0)).powi(2);
            }
            let shade = shade.clamp(0.08, 1.0);
            // Its colour wanders between a cool grey and a warm brown-grey.
            let warm = lattice(u * 3.0, v * 3.0, 3, 71);
            let base = Vec3::new(0.46, 0.45, 0.43).lerp(Vec3::new(0.52, 0.45, 0.37), warm);
            let col = base * shade * 1.3;
            let i = (y * n + x) * 4;
            img.bytes[i] = (col.x.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 1] = (col.y.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 2] = (col.z.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 3] = 255;
        }
    }
    img
}

thread_local! {
    /// The built-in rock on the card (made once).
    static ROCK: std::cell::RefCell<Option<Texture2D>> = const { std::cell::RefCell::new(None) };
}

fn picture_texture(img: &Image) -> Texture2D {
    let tex = Texture2D::from_image_mipmapped(img, 6);
    tex.set_wrap(gfx::texture::Wrap::Repeat, gfx::texture::Wrap::Repeat);
    tex
}

fn rock() -> Texture2D {
    ROCK.with(|r| {
        r.borrow_mut()
            .get_or_insert_with(|| {
                let watch = crate::perf::Watch::start();
                let t = picture_texture(&rock_picture());
                crate::perf::step("map", "chasm_rock", watch.total(), "");
                t
            })
            .clone()
    })
}

/// A chasm's walls to draw: its floor's code and depth, the mesh, the wall's picture.
pub struct Wall {
    pub floor: u8,
    pub depth: f32,
    pub mesh: Rc<SceneMesh>,
    pub texture: Texture2D,
}

/// A chasm's floor to draw: the corner of the chunk whose cell texture it is drawn with, where
/// (world pixels), the cell value, its depth and its floor's code.
pub struct Floor {
    pub chunk: Vec2,
    pub rect: Rect,
    pub value: u8,
    pub depth: f32,
    pub floor: u8,
}

/// A map's chasms as the scene draws them ([`Chasms::update`]).
pub struct Drawn {
    pub walls: Vec<Wall>,
    pub floors: Vec<Floor>,
    /// The deepest chasm's depth: the shadow map reaches down to it.
    pub deepest: f32,
    /// The map's size (world pixels): nothing below the ground is drawn where it would only be
    /// seen past the map's edge (`chasm_past_edge` in `scene3d.rs`).
    pub size: Vec2,
    pub vertices: usize,
}

/// What a map's chasms were made of: the map, which ground it is and its size, the chasm materials,
/// the assets (their pictures).
#[derive(Clone, Debug, PartialEq)]
struct Key {
    map: String,
    line: u64,
    size: (u32, u32),
    specs: Specs,
    generation: u64,
}

/// A chunk's walls on the card and its floors, with the edits of its neighbourhood they were made
/// from.
struct Chunk {
    edits: u64,
    walls: Vec<(u8, Rc<SceneMesh>, usize)>,
    floors: Vec<FloorRect>,
}

/// The chasms of the map a ground renderer draws, kept between frames ([`Chasms::update`]).
#[derive(Default)]
pub struct Chasms {
    key: Option<Key>,
    edition: (u64, u64),
    chunks: HashMap<(u32, u32), Chunk>,
    drawn: Option<Rc<Drawn>>,
    /// The wall pictures by file (None: it didn't load; the built-in rock is drawn).
    pictures: HashMap<String, Option<Texture2D>>,
}

impl Chasms {
    /// The chasms of `map` to draw (None without a chasm material): made again where the ground
    /// changed (the chunks it changed and their neighbours), whole when the map, its materials or
    /// the assets did. `RUSTPG_PERF`'s `map step=chasm_walls` says what it cost.
    pub fn update(&mut self, map: &Map, db: &Database, assets: &super::Assets) -> Option<Rc<Drawn>> {
        let specs = Specs::of(&map.materials, &db.materials);
        if !specs.any() || map.ground.is_empty() {
            self.key = None;
            self.chunks.clear();
            self.drawn = None;
            return None;
        }
        let edition = map.ground.edition();
        let key = Key { map: map.name.clone(), line: edition.0, size: map.ground.size(), specs, generation: assets.generation };
        if self.key.as_ref() != Some(&key) {
            if self.key.as_ref().is_none_or(|k| k.generation != key.generation) {
                self.pictures.clear();
            }
            self.key = Some(key);
            self.chunks.clear();
            self.drawn = None;
        } else if self.edition == edition && self.drawn.is_some() {
            return self.drawn.clone();
        }
        self.edition = edition;
        let specs = &self.key.as_ref()?.specs;
        let watch = crate::perf::Watch::start();
        let g = &map.ground;
        let (cw, ch) = g.chunks_size();
        let mut made = 0;
        let mut changed = self.drawn.is_none();
        for cy in 0..ch {
            for cx in 0..cw {
                // (FNV-1a over the edits of the chunk and its eight neighbours.)
                let mut edits = 0xcbf2_9ce4_8422_2325u64;
                for y in cy as i64 - 1..=cy as i64 + 1 {
                    for x in cx as i64 - 1..=cx as i64 + 1 {
                        let e = if x < 0 || y < 0 { 0 } else { g.chunk_edit(x as u32, y as u32) };
                        edits = (edits ^ e).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
                if self.chunks.get(&(cx, cy)).is_some_and(|c| c.edits == edits) {
                    continue;
                }
                changed = true;
                if !chasm_near(g, specs, cx, cy) {
                    self.chunks.insert((cx, cy), Chunk { edits, walls: Vec::new(), floors: Vec::new() });
                    continue;
                }
                made += 1;
                let built = build_chunk(g, specs, cx, cy);
                let walls = built.parts.iter().map(|p| (p.value, Rc::new(SceneMesh::new(&p.vertices, &p.indices)), p.vertices.len())).collect();
                self.chunks.insert((cx, cy), Chunk { edits, walls, floors: built.floors });
            }
        }
        if !changed {
            return self.drawn.clone();
        }
        let mut walls = Vec::new();
        let mut floors = Vec::new();
        let mut vertices = 0;
        let mut keys: Vec<&(u32, u32)> = self.chunks.keys().collect();
        keys.sort_unstable_by_key(|(x, y)| (*y, *x));
        for k in keys {
            let c = &self.chunks[k];
            let corner = vec2((k.0 * CHUNK_CELLS * CELL) as f32, (k.1 * CHUNK_CELLS * CELL) as f32);
            for (v, mesh, n) in &c.walls {
                vertices += n;
                let texture = picture(&mut self.pictures, &specs.wall[*v as usize], assets);
                walls.push(Wall { floor: specs.floor[*v as usize], depth: specs.depth[*v as usize], mesh: mesh.clone(), texture });
            }
            floors.extend(c.floors.iter().map(|f| Floor { chunk: corner, rect: f.rect, value: f.value, depth: specs.depth[f.value as usize], floor: specs.floor[f.value as usize] }));
        }
        let ms = watch.total();
        crate::perf::step("map", "chasm_walls", ms, &format!("map={} chunks_made={made} walls={} vertices={vertices}", map.name, walls.len()));
        let (w, h) = g.size();
        let size = vec2((w * CELL) as f32, (h * CELL) as f32);
        self.drawn = Some(Rc::new(Drawn { walls, floors, deepest: specs.deepest(), size, vertices }));
        self.drawn.clone()
    }
}

/// The wall picture `file` on the card (the built-in rock for none, or one that didn't load: said
/// once): the editor's held pictures, else the file read again (the game lets go of them).
fn picture(cache: &mut HashMap<String, Option<Texture2D>>, file: &str, assets: &super::Assets) -> Texture2D {
    if file.is_empty() {
        return rock();
    }
    let t = cache.entry(file.to_string()).or_insert_with(|| {
        if let Some(img) = assets.ground_pictures.get(file) {
            return Some(picture_texture(img));
        }
        let path = assets.ground_files.extras.get(file)?;
        match super::decode_file(path) {
            Ok(img) => Some(picture_texture(&img)),
            Err(e) => {
                eprintln!("[assets] {e}");
                None
            }
        }
    });
    t.clone().unwrap_or_else(rock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::{ChasmFloor, CELLS};

    /// A map of `w` x `h` tiles of grass (value 1) with materials grass, `chasm` (2, 96 px deep)
    /// and `shallow` (3, 32 px).
    fn map(w: u32, h: u32) -> (Map, Vec<MaterialDef>) {
        let mut m = Map::new("m", w, h);
        m.ground = Ground::new(w, h);
        m.ground.fill(1);
        m.materials = vec!["grass".into(), "chasm".into(), "shallow".into()];
        let defs = vec![
            MaterialDef::fresh("grass"),
            MaterialDef { depth: 96.0, floor: ChasmFloor::Lava, ..MaterialDef::fresh("chasm") },
            MaterialDef { depth: 32.0, ..MaterialDef::fresh("shallow") },
        ];
        (m, defs)
    }

    fn paint(m: &mut Map, v: u8, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
        for y in y0..y1 {
            for x in x0..x1 {
                m.ground.set(x, y, v);
            }
        }
    }

    #[test]
    fn specs_name_the_chasm_materials_by_cell_value() {
        let (m, defs) = map(4, 4);
        let s = Specs::of(&m.materials, &defs);
        assert!(s.any());
        assert_eq!((s.depth[1], s.depth[2], s.depth[3]), (0.0, 96.0, 32.0));
        assert_eq!((s.floor[1], s.floor[2], s.floor[3]), (0, 2, 1));
        assert_eq!(s.deepest(), 96.0);
        assert!(!Specs::of(&m.materials, &defs[..1]).any(), "a material without a definition is no chasm");
    }

    /// Nothing is built on a map without a chasm material, nor in a chunk far from one.
    #[test]
    fn nothing_is_built_without_a_chasm() {
        let (m, defs) = map(40, 40);
        let specs = Specs::of(&m.materials, &defs);
        let b = build_chunk(&m.ground, &specs, 0, 0);
        assert!(b.parts.is_empty() && b.floors.is_empty());
        assert!(!chasm_near(&m.ground, &specs, 0, 0));
        let flat = Specs::of(&m.materials, &[MaterialDef::fresh("chasm")]);
        assert!(!flat.any());
    }

    /// A pit in the middle of a map: walls with vertices, their top row on the rim (the half line
    /// between the pit's cells and the grass, nothing stood out there), their bottom at the depth,
    /// facing into the pit; its floor over its cells; no skirt (it doesn't reach the edge).
    #[test]
    fn a_pit_has_walls_from_its_rim_to_its_depth() {
        let (mut m, defs) = map(8, 8);
        // Cells 8..16 (tiles 2..4) on both axes: a square pit 64 px a side at world 64..128.
        paint(&mut m, 2, (8, 8), (16, 16));
        let specs = Specs::of(&m.materials, &defs);
        let b = build_chunk(&m.ground, &specs, 0, 0);
        assert_eq!(b.parts.len(), 1);
        let p = &b.parts[0];
        assert_eq!(p.value, 2);
        assert!(!p.vertices.is_empty() && p.indices.len().is_multiple_of(3) && p.indices.len() >= 3 * 2 * 4);
        assert!(p.indices.iter().all(|&i| (i as usize) < p.vertices.len()));
        let c = CELL as f32;
        let (lo, hi) = (8.0 * c, 16.0 * c);
        let rim: Vec<&Vertex> = p.vertices.iter().filter(|v| v.position.y == 0.0).collect();
        assert!(!rim.is_empty());
        for v in &rim {
            let (x, z) = (v.position.x, v.position.z);
            // On the square's outline (the marching squares cut its corners by half a cell).
            let on_side = |a: f32| (a - lo).abs() < 0.01 || (a - hi).abs() < 0.01;
            let inside = |a: f32| (lo - c * 0.5 - 0.01..=hi + c * 0.5 + 0.01).contains(&a);
            assert!((on_side(x) && inside(z)) || (on_side(z) && inside(x)), "a rim vertex off the rim: {x}, {z}");
        }
        let deepest = p.vertices.iter().map(|v| v.position.y).fold(0.0, f32::min);
        assert_eq!(deepest, -96.0);
        assert!(p.vertices.iter().all(|v| v.position.y <= 0.0 && v.position.y >= -96.0));
        // The north wall (rim at z = 64) faces south, into the pit.
        let north: Vec<&Vertex> = p.vertices.iter().filter(|v| (v.position.z - lo).abs() < 0.01 && v.position.x > lo + c && v.position.x < hi - c).collect();
        assert!(!north.is_empty() && north.iter().all(|v| v.normal.z > 0.3), "the north wall faces into the pit");
        assert!(p.vertices.iter().all(|v| (v.normal.truncate().length() - 1.0).abs() < 1e-3), "normals of unit length");
        assert_eq!(b.floors, vec![FloorRect { value: 2, rect: Rect::new(6.0 * c, 6.0 * c, 12.0 * c, 12.0 * c) }]);
        // No skirt: nothing on the map's edge.
        let (mw, mh) = (8.0 * 32.0, 8.0 * 32.0);
        assert!(p.vertices.iter().all(|v| v.position.x > 0.0 && v.position.z > 0.0 && v.position.x < mw && v.position.z < mh));
    }

    /// A ravine running off the map's south edge: open there to the walls (they end at the edge)
    /// and closed by a flat skirt along that stretch only, down to the depth; the rest of the edge
    /// has none.
    #[test]
    fn a_skirt_only_where_the_chasm_meets_the_edge() {
        let (mut m, defs) = map(8, 8);
        let h = (8 * CELLS) as i32;
        paint(&mut m, 2, (10, 20), (14, h));
        let specs = Specs::of(&m.materials, &defs);
        let b = build_chunk(&m.ground, &specs, 0, 0);
        let p = &b.parts[0];
        let c = CELL as f32;
        let mh = h as f32 * c;
        let on_edge: Vec<&Vertex> = p.vertices.iter().filter(|v| (v.position.z - mh).abs() < 0.01).collect();
        assert!(!on_edge.is_empty());
        assert!(on_edge.iter().all(|v| v.position.x >= 10.0 * c - 0.01 && v.position.x <= 14.0 * c + 0.01), "the skirt only across the ravine's mouth");
        assert!(on_edge.iter().any(|v| v.position.y == -96.0));
        assert!(p.vertices.iter().all(|v| v.position.z <= mh + 0.01), "nothing past the edge");
    }

    /// Where a deep chasm meets a shallow one, the deep one's wall starts at the shallow one's
    /// floor; the shallow one has no wall there.
    #[test]
    fn a_wall_between_two_chasms_starts_at_the_shallower_floor() {
        let (mut m, defs) = map(8, 8);
        paint(&mut m, 2, (8, 8), (16, 16));
        paint(&mut m, 3, (16, 8), (24, 16));
        let specs = Specs::of(&m.materials, &defs);
        let b = build_chunk(&m.ground, &specs, 0, 0);
        let deep = b.parts.iter().find(|p| p.value == 2).unwrap();
        let shallow = b.parts.iter().find(|p| p.value == 3).unwrap();
        let x = 16.0 * CELL as f32;
        let between = |p: &Part| p.vertices.iter().filter(|v| (v.position.x - x).abs() < 0.01 && v.position.z > 9.0 * 8.0 && v.position.z < 15.0 * 8.0).map(|v| v.position.y).collect::<Vec<_>>();
        let d = between(deep);
        assert!(!d.is_empty() && d.iter().all(|y| *y <= -32.0), "{d:?}");
        assert!(between(shallow).is_empty(), "the shallow chasm has no wall toward the deep one");
    }

    /// Two chunks' walls along a ravine across their border meet: the vertices at the border have
    /// the same places and normals from either side.
    #[test]
    fn chunks_meet_without_a_seam() {
        let n = crate::map::CHUNK_SIZE * 2;
        let (mut m, defs) = map(n, 8);
        paint(&mut m, 2, (0, 10), ((n * CELLS) as i32, 16));
        let specs = Specs::of(&m.materials, &defs);
        let (a, b) = (build_chunk(&m.ground, &specs, 0, 0), build_chunk(&m.ground, &specs, 1, 0));
        let border = (CHUNK_CELLS * CELL) as f32 - CELL as f32 * 0.5;
        let at = |p: &Part| {
            let mut v: Vec<(i32, i32, i32, i32)> = p.vertices.iter().filter(|v| (v.position.x - border).abs() < 0.01).map(|v| (v.position.y as i32, v.position.z as i32, (v.normal.y * 1000.0).round() as i32, (v.normal.z * 1000.0).round() as i32)).collect();
            v.sort_unstable();
            v
        };
        let (va, vb) = (at(&a.parts[0]), at(&b.parts[0]));
        assert!(!va.is_empty());
        assert_eq!(va, vb);
    }

    /// A ravine with a bay (the outline turning in and out, as the forest's ravine where it widens):
    /// its walls never hang over the hole (a wall point stands out from its rim at most about as far
    /// as it lies below it: no lump of rock over a shallow chasm's floor), and never stand back
    /// past where the floor is drawn (two cells round its own cells: the ground beneath it would
    /// show through the gap), for a shallow chasm and a deep one.
    #[test]
    fn walls_neither_hang_over_nor_stand_back_past_the_floor() {
        for v in [2u8, 3] {
            let (mut m, defs) = map(14, 14);
            paint(&mut m, v, (6, 10), (50, 22));
            paint(&mut m, v, (30, 22), (40, 34));
            let specs = Specs::of(&m.materials, &defs);
            let b = build_chunk(&m.ground, &specs, 0, 0);
            let p = b.parts.iter().find(|p| p.value == v).unwrap();
            let rim: Vec<Vec2> = p.vertices.iter().filter(|x| x.position.y == 0.0).map(|x| vec2(x.position.x, x.position.z)).collect();
            assert!(!rim.is_empty());
            let c = CELL as f32;
            for x in &p.vertices {
                let at = vec2(x.position.x, x.position.z);
                let below = -x.position.y;
                let out = rim.iter().map(|r| r.distance(at)).fold(f32::MAX, f32::min);
                assert!(out <= below * 0.71 + 0.01, "value {v}: a wall point {out} px from the rim only {below} px down at {at}");
                let cell = (at / c).floor();
                let floor = (-2..=2).any(|dy| (-2..=2).any(|dx| m.ground.get(cell.x as i32 + dx, cell.y as i32 + dy) == v));
                assert!(floor, "value {v}: a wall point at {at}, {below} px down, past the floor");
            }
        }
    }

    #[test]
    fn the_rock_picture_is_seamless() {
        let img = rock_picture();
        let n = ROCK_SIDE;
        let px = |x: usize, y: usize| {
            let i = (y * n + x) * 4;
            img.bytes[i] as i32 + img.bytes[i + 1] as i32 + img.bytes[i + 2] as i32
        };
        // (Neighbours across the wrap differ no more than neighbours inside do, on average.)
        let across: i32 = (0..n).map(|y| (px(n - 1, y) - px(0, y)).abs()).sum::<i32>() + (0..n).map(|x| (px(x, n - 1) - px(x, 0)).abs()).sum::<i32>();
        let inside: i32 = (0..n).map(|y| (px(n / 2, y) - px(n / 2 + 1, y)).abs()).sum::<i32>() + (0..n).map(|x| (px(x, n / 2) - px(x, n / 2 + 1)).abs()).sum::<i32>();
        assert!(across <= inside * 2 + 64, "{across} {inside}");
        assert!(img.bytes.chunks(4).all(|p| p[3] == 255));
    }
}
