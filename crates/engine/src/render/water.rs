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

/// What [`build`] needs to know of each cell value (1.. = the map's materials, then the beds the
/// renderer added): whether it is water, whether it lies over the water (a deck), the cell value
/// of the bed its water look names (0: the nearest ground at the bank), and whether it is a sea
/// whose waves break as surf (the ground beside it is told so: [`texels`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Kinds {
    pub water: [bool; 256],
    pub deck: [bool; 256],
    pub bed: [u8; 256],
    pub surf: [bool; 256],
}

/// What a map's field is made of, for any thread: its ground, where its decorations stand (world
/// pixels), the kinds of its cell values, the largest texture side the device takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    pub ground: std::sync::Arc<Ground>,
    pub decor: Vec<(i32, i32)>,
    pub kinds: Kinds,
    pub side: u32,
    /// The ways set on the map's bodies of water ([`crate::map::Map::water_ways`]).
    pub ways: Vec<crate::map::WaterWay>,
}

impl Inputs {
    /// Those of `map` (`side`: the device's largest texture side; `db`: what its props are).
    pub fn of(map: &crate::map::Map, db: &crate::defs::Database, kinds: &Kinds, side: u32) -> Inputs {
        Inputs { ground: std::sync::Arc::new(map.ground.clone()), decor: decor_of(map, db), kinds: kinds.clone(), side, ways: map.water_ways.clone() }
    }
}

/// Where the decorations of `map` stand in its water (world pixels): not what is walked on ([`crate::decks`]:
/// a ship's hull, a pier's deck, whose feet are the middle of its footprint's front edge, not where it meets
/// the water), nor what stands on its top (a barrel, a lantern or a rail on the deck): each would part the
/// water round its feet as a pale blotch beside the hull.
pub fn decor_of(map: &crate::map::Map, db: &crate::defs::Database) -> Vec<(i32, i32)> {
    let decks = crate::decks::Decks::of_placed(map, db);
    let on_deck = |d: &crate::decor::Decor| {
        let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) else { return false };
        p.walk_on.is_some() || decks.height_at(crate::decks::prop_middle(p, vec2(d.x as f32, d.y as f32), d.facing(), d.flip)) > 0.0
    };
    map.decor.iter().filter(|d| decks.is_empty() || !on_deck(d)).map(|d| (d.x, d.y)).collect()
}

/// The blocks a field is made over: those holding water or a deck and the ring of blocks round
/// them (every texel near enough to the water for its numbers to matter: [`build`]), each block's
/// texels row by row.
struct Grid {
    w: usize,
    h: usize,
    bw: usize,
    /// By block: its place among the grid's blocks ([`NONE`] outside).
    slot: Vec<u32>,
    /// By place: the block.
    at: Vec<(usize, usize)>,
    /// The grid's texels in rows and in columns: runs of neighbouring blocks, each (the line, its
    /// first texel along it, past its last); the rows top to bottom and each left to right.
    rows: Vec<(usize, usize, usize)>,
    cols: Vec<(usize, usize, usize)>,
}

impl Grid {
    fn new(w: usize, h: usize, bw: usize, bh: usize, wanted: &[bool]) -> Grid {
        let mut slot = vec![NONE; bw * bh];
        let mut at = Vec::new();
        for by in 0..bh {
            for bx in 0..bw {
                if wanted[by * bw + bx] {
                    slot[by * bw + bx] = at.len() as u32;
                    at.push((bx, by));
                }
            }
        }
        let runs = |horizontal: bool| {
            let (along, across, len, width) = if horizontal { (bw, bh, w, h) } else { (bh, bw, h, w) };
            let has = |a: usize, k: usize| if horizontal { slot[a * bw + k] != NONE } else { slot[k * bw + a] != NONE };
            let mut out = Vec::new();
            for a in 0..across {
                let mut spans = Vec::new();
                let mut k = 0;
                while k < along {
                    if !has(a, k) {
                        k += 1;
                        continue;
                    }
                    let start = k;
                    while k < along && has(a, k) {
                        k += 1;
                    }
                    spans.push((start * BLOCK, (k * BLOCK).min(len)));
                }
                for line in a * BLOCK..((a + 1) * BLOCK).min(width) {
                    out.extend(spans.iter().map(|&(s, e)| (line, s, e)));
                }
            }
            out
        };
        let (rows, cols) = (runs(true), runs(false));
        Grid { w, h, bw, slot, at, rows, cols }
    }

    fn len(&self) -> usize {
        self.at.len() * BB
    }

    /// Texel (`x`, `y`)'s place among the grid's texels; None outside the map or the grid.
    #[inline]
    fn idx(&self, x: i64, y: i64) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        let s = self.slot[(y / BLOCK) * self.bw + x / BLOCK];
        (s != NONE).then(|| s as usize * BB + (y % BLOCK) * BLOCK + x % BLOCK)
    }

    /// The texel at place `i`.
    #[inline]
    fn xy(&self, i: usize) -> (usize, usize) {
        let (bx, by) = self.at[i / BB];
        (bx * BLOCK + i % BLOCK, by * BLOCK + (i % BB) / BLOCK)
    }

    /// The place of the texel `k` along line `line` of the rows (`horizontal`) or the columns (a
    /// texel of a run: in the grid).
    #[inline]
    fn on(&self, horizontal: bool, line: usize, k: usize) -> usize {
        let (x, y) = if horizontal { (k, line) } else { (line, k) };
        let s = self.slot[(y / BLOCK) * self.bw + x / BLOCK];
        debug_assert!(s != NONE);
        s as usize * BB + (y % BLOCK) * BLOCK + x % BLOCK
    }

    /// The grid's texels in the order of the map's rows (top to bottom, each left to right).
    fn in_order(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().flat_map(move |&(y, x0, x1)| (x0..x1).map(move |x| self.on(true, y, x)))
    }

    /// The neighbours of texel place `i` in the grid: left, right, above, below.
    fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> {
        let (lx, ly) = (i % BLOCK, (i % BB) / BLOCK);
        let (x, y) = self.xy(i);
        let (xi, yi) = (x as i64, y as i64);
        // (Inside its block mostly: the next place.)
        let left = if lx > 0 { Some(i - 1) } else { self.idx(xi - 1, yi) };
        let right = if lx + 1 < BLOCK && x + 1 < self.w { Some(i + 1) } else { self.idx(xi + 1, yi) };
        let up = if ly > 0 { Some(i - BLOCK) } else { self.idx(xi, yi - 1) };
        let down = if ly + 1 < BLOCK && y + 1 < self.h { Some(i + BLOCK) } else { self.idx(xi, yi + 1) };
        [left, right, up, down].into_iter().flatten()
    }
}

/// The distances (texels) from each texel of the grid `inside` to the nearest one that isn't, as
/// [`crate::ground::distances_to_outside`] gives them over the whole map: `outside_is_out` says
/// whether the texels outside the grid count as outside (they hold no water: they do for the
/// distances from the water to its bank, and are left out of those from the bank to the water,
/// which only matter close to it).
fn distances(grid: &Grid, inside: &[bool], outside_is_out: bool, far: f32) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let mut f: Vec<f32> = inside.iter().map(|&i| if i { FAR } else { 0.0 }).collect();
    let n = grid.w.max(grid.h) + 2;
    let (mut line, mut out, mut hull, mut cuts) = (vec![0f32; n], vec![0f32; n], vec![0usize; n], vec![0f32; n + 1]);
    for horizontal in [true, false] {
        let len = if horizontal { grid.w } else { grid.h };
        for &(l, a, b) in if horizontal { &grid.rows } else { &grid.cols } {
            // (A texel outside the grid beside the run: outside, at distance 0.)
            let before = outside_is_out && a > 0;
            let after = outside_is_out && b < len;
            let mut m = 0;
            if before {
                line[m] = 0.0;
                m += 1;
            }
            for k in a..b {
                line[m] = f[grid.on(horizontal, l, k)];
                m += 1;
            }
            if after {
                line[m] = 0.0;
                m += 1;
            }
            crate::ground::envelope(&line[..m], &mut out[..m], &mut hull, &mut cuts);
            let o = usize::from(before);
            for k in a..b {
                f[grid.on(horizontal, l, k)] = out[o + k - a];
            }
        }
    }
    f.iter().map(|&d| if d >= FAR * 0.5 { far } else { d.sqrt().min(far) }).collect()
}

/// Signed distances to the edge of `inside` (world pixels a texel `px`; below zero outside), half a
/// texel in from the texels' middles: the edge lies between a texel inside and one outside.
fn signed(grid: &Grid, inside: &[bool], px: f32) -> Vec<f32> {
    let far = 4096.0;
    let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
    // (The two side by side.)
    let (din, dout) = std::thread::scope(|s| {
        let din = s.spawn(|| distances(grid, inside, true, far));
        let dout = distances(grid, &outside, false, far);
        (din.join().expect("the distances"), dout)
    });
    (0..inside.len()).map(|i| if inside[i] { (din[i] - 0.5) * px } else { -(dout[i] - 0.5) * px }).collect()
}

/// The largest of `src` (at least 0) within `r` texels along each run of the rows or the columns
/// (texels outside the grid: 0).
fn max_along(grid: &Grid, src: &[f32], r: usize, horizontal: bool) -> Vec<f32> {
    let mut out = vec![0.0f32; src.len()];
    let mut window: std::collections::VecDeque<(usize, f32)> = std::collections::VecDeque::new();
    for &(l, a, b) in if horizontal { &grid.rows } else { &grid.cols } {
        // (A sliding maximum: the values that may still be the largest, falling.)
        window.clear();
        let mut next = a;
        for k in a..b {
            while next < b && next <= k + r {
                let v = src[grid.on(horizontal, l, next)];
                while window.back().is_some_and(|&(_, w)| w <= v) {
                    window.pop_back();
                }
                window.push_back((next, v));
                next += 1;
            }
            while window.front().is_some_and(|&(j, _)| j + r < k) {
                window.pop_front();
            }
            out[grid.on(horizontal, l, k)] = window.front().map_or(0.0, |&(_, v)| v).max(0.0);
        }
    }
    out
}

/// What a field is made of on the CPU ([`build`]): its texture's bytes (the table of the blocks'
/// pages in its corner, then the pages) and what is kept to mend it ([`Made::restand`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// Cells a texel, world pixels a texel.
    pub f: u32,
    pub px: f32,
    /// Texels across and down, blocks across and down.
    pub w: usize,
    pub h: usize,
    pub bw: usize,
    pub bh: usize,
    /// The texture: its size, its pages a row (the table's rows above them), its bytes.
    pub tex_w: usize,
    pub tex_h: usize,
    pub cols: usize,
    pub bytes: Vec<u8>,
    /// By block: its page (0: the dry one).
    pub page: Vec<u32>,
    /// By block: its place among `wet` ([`NONE`]: no water in it); the water's texels of each such
    /// block (a row's bits a number).
    wet_of: Vec<u32>,
    wet: Vec<[u16; BLOCK]>,
    /// The decorations standing in the water (world pixels), in order.
    standing: Vec<(i32, i32)>,
    /// By block: whether it holds water or a deck (the field's blocks are these and the ring round
    /// them).
    core: Vec<bool>,
    /// What it was made of, kept to mend it as its ground changes ([`Made::regrid`]; [`build_to_mend`]).
    inputs: Option<Box<Inputs>>,
    /// The map has a sea whose waves break as surf (the ground's shader looks for its shore then).
    pub surf: bool,
}

/// What [`Made::regrid`] changed: the pages to send to the card again, whether the table of the
/// blocks' pages changed (to send again too), how many blocks were made again; `dry`: no water is
/// left (no field is drawn).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mended {
    pub pages: Vec<u32>,
    pub table: bool,
    pub blocks: usize,
    pub dry: bool,
}

impl Made {
    /// About what it holds in memory (bytes; `RUSTPG_PERF`'s memory lines): its texture's bytes, its
    /// tables, what it was made of when that is kept.
    pub fn bytes(&self) -> usize {
        let kept = self.inputs.as_ref().map_or(0, |i| i.ground.bytes() + i.decor.len() * 8);
        self.bytes.len() + self.page.len() * 4 + self.wet_of.len() * 4 + self.wet.len() * std::mem::size_of::<[u16; BLOCK]>() + self.standing.len() * 8 + self.core.len() + kept
    }

    /// The ground it was made of, when that is kept to mend it ([`build_to_mend`]).
    pub fn ground(&self) -> Option<&Ground> {
        self.inputs.as_ref().map(|i| &*i.ground)
    }

    /// What it was made of, taken out of it (to make it anew).
    pub fn take_inputs(&mut self) -> Option<Inputs> {
        self.inputs.take().map(|b| *b)
    }

    /// Every texel of the field, row by row (both halves: [`Made::texel`]).
    pub fn texels(&self) -> Vec<[u8; 8]> {
        (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).map(|(x, y)| self.texel(x, y)).collect()
    }

    /// How many pages its texture has room for (the dry one too).
    fn capacity(&self) -> usize {
        self.cols * ((self.tex_h - self.bh) / PAGE)
    }

    /// Block `b`'s place in the table: page `p`.
    fn set_table(&mut self, b: usize, p: u32) {
        let (bx, by) = (b % self.bw, b / self.bw);
        let i = (by * self.tex_w + bx) * 4;
        self.bytes[i..i + 4].copy_from_slice(&[(p & 255) as u8, (p >> 8) as u8, 0, 255]);
    }

    /// Writes page `p` whole: the texels `look` gives from (`x0`, `y0`) on, both halves.
    fn write_page(&mut self, p: u32, x0: i64, y0: i64, look: &dyn Fn(i64, i64) -> [u8; 8]) {
        let (ox, oy) = self.page_at(p);
        let tex_w = self.tex_w;
        for y in 0..PAGE {
            for x in 0..PAGE {
                let t = look(x0 + x as i64, y0 + y as i64);
                let l = ((oy + y) * tex_w + ox + x) * 4;
                self.bytes[l..l + 4].copy_from_slice(&t[..4]);
                self.bytes[l + PAGE * 4..l + PAGE * 4 + 4].copy_from_slice(&t[4..]);
            }
        }
    }

    /// Block `b`'s texels as the field holds them now (those past the map's edge dry).
    fn block_texels(&self, b: usize) -> Vec<[u8; 8]> {
        let (x0, y0) = ((b % self.bw) * BLOCK, (b / self.bw) * BLOCK);
        (0..BB).map(|i| self.texel(x0 + i % BLOCK, y0 + i / BLOCK)).collect()
    }

    /// Block `b`'s water texels: none, or `bits` (a row's bits a number).
    fn set_wet(&mut self, b: usize, bits: [u16; BLOCK]) {
        let k = self.wet_of[b];
        match (k, bits.iter().any(|r| *r != 0)) {
            (NONE, false) => {}
            (_, false) => self.wet_of[b] = NONE,
            (NONE, true) => {
                self.wet_of[b] = self.wet.len() as u32;
                self.wet.push(bits);
            }
            (k, true) => self.wet[k as usize] = bits,
        }
    }

    /// The water's texels of its blocks without those let go of (a block that lost its water leaves
    /// its bits behind until then).
    fn compact_wet(&mut self) {
        let live = self.wet_of.iter().filter(|k| **k != NONE).count();
        if self.wet.len() <= 2 * live + 64 {
            return;
        }
        let mut wet = Vec::with_capacity(live);
        for k in self.wet_of.iter_mut().filter(|k| **k != NONE) {
            wet.push(self.wet[*k as usize]);
            *k = wet.len() as u32 - 1;
        }
        self.wet = wet;
    }

    /// Mends the field kept with what it was made of ([`build_to_mend`]) for its ground's chunks
    /// that changed (`changes`, `edit`: [`Ground::changes_since`]) and its decorations now at `decor`
    /// (world pixels): what it holds is then what [`build`] makes of the ground and decorations as
    /// they are now, a texel for a texel. The blocks a change reaches are made again with the whole
    /// islands of blocks they belong to (blocks joined by their sides: the numbers of a water body,
    /// its flow's way and the ground seen through it, come from the whole of it, and no texel's
    /// numbers depend on another island's), the rest stays; blocks that come to need a page take a
    /// free one, those that no longer need theirs give it back. A change that reaches no block of the
    /// field nor its ring makes nothing again. None when it can't be mended (nothing kept, or its
    /// texture has no room for the pages wanted): make it anew of what it holds then
    /// ([`Made::take_inputs`]: the changes are in it).
    pub fn regrid(&mut self, changes: Vec<crate::ground::ChunkChange>, edit: u64, decor: &[(i32, i32)]) -> Option<Mended> {
        let mut inputs = self.inputs.take()?;
        let out = self.regrid_with(&mut inputs, changes, edit, decor);
        inputs.decor = decor.to_vec();
        self.inputs = Some(inputs);
        out
    }

    fn regrid_with(&mut self, inp: &mut Inputs, changes: Vec<crate::ground::ChunkChange>, edit: u64, decor: &[(i32, i32)]) -> Option<Mended> {
        let Inputs { ground, kinds, ways, .. } = inp;
        let g = std::sync::Arc::make_mut(ground);
        let s = Sampling::of(g, self.f)?;
        let (bw, bh) = (self.bw, self.bh);
        if (s.w, s.h, s.bw, s.bh) != (self.w, self.h, bw, bh) {
            return None;
        }
        // The blocks the changed chunks reach and their values before the changes.
        let mut reached = std::collections::BTreeSet::new();
        for c in &changes {
            let xs = texel_range(&s.sx, c.cx * CHUNK_CELLS, (c.cx + 1) * CHUNK_CELLS);
            let ys = texel_range(&s.sy, c.cy * CHUNK_CELLS, (c.cy + 1) * CHUNK_CELLS);
            if xs.is_empty() || ys.is_empty() {
                continue;
            }
            for by in ys.start / BLOCK..=(ys.end - 1) / BLOCK {
                for bx in xs.start / BLOCK..=(xs.end - 1) / BLOCK {
                    reached.insert(by * bw + bx);
                }
            }
        }
        let before: Vec<(usize, Vec<u8>)> = reached.iter().map(|&b| (b, s.block_vals(g, b))).collect();
        g.take_changes(changes, edit);
        let g = &*g;
        // Those whose values changed; which blocks hold water or a deck now.
        let counts = |v: u8| kinds.water[v as usize] || kinds.deck[v as usize];
        let was = ring(&self.core, bw, bh);
        let mut dirty = vec![false; bw * bh];
        for (b, old) in before {
            let now = s.block_vals(g, b);
            if now != old {
                dirty[b] = true;
                self.core[b] = now.iter().any(|&v| counts(v));
            }
        }
        let wanted = ring(&self.core, bw, bh);
        let sides = |b: usize| {
            let (x, y) = (b % bw, b / bw);
            [(x > 0).then(|| b - 1), (x + 1 < bw).then(|| b + 1), (y > 0).then(|| b - bw), (y + 1 < bh).then(|| b + bw)]
        };
        // The islands to make again: those holding a changed block, or beside a block that joined or
        // left the field (it joined or split islands).
        let mut remake = vec![false; bw * bh];
        let mut stack = Vec::new();
        for b in 0..bw * bh {
            if !wanted[b] || remake[b] || !(dirty[b] || was[b] != wanted[b] || sides(b).into_iter().flatten().any(|o| was[o] != wanted[o])) {
                continue;
            }
            remake[b] = true;
            stack.push(b);
            while let Some(c) = stack.pop() {
                for o in sides(c).into_iter().flatten() {
                    if wanted[o] && !remake[o] {
                        remake[o] = true;
                        stack.push(o);
                    }
                }
            }
        }
        let left: Vec<usize> = (0..bw * bh).filter(|&b| was[b] && !wanted[b]).collect();
        let blocks = remake.iter().filter(|r| **r).count();
        let mut out = Mended { blocks, ..Default::default() };
        let mut pages = std::collections::BTreeSet::new();
        if blocks > 0 || !left.is_empty() {
            let grid = Grid::new(self.w, self.h, bw, bh, &remake);
            let (tex, wet, _) = texels(g, kinds, decor, ways, &s, &grid, false)?;
            // The texels of every block round what changed, as they are to be.
            let mut near = vec![false; bw * bh];
            for b in (0..bw * bh).filter(|&b| remake[b]).chain(left.iter().copied()) {
                let (x, y) = (b % bw, b / bw);
                for ny in y.saturating_sub(1)..(y + 2).min(bh) {
                    for nx in x.saturating_sub(1)..(x + 2).min(bw) {
                        near[ny * bw + nx] = true;
                    }
                }
            }
            let mut own: std::collections::HashMap<usize, Vec<[u8; 8]>> = std::collections::HashMap::new();
            for (k, &(bx, by)) in grid.at.iter().enumerate() {
                own.insert(by * bw + bx, tex[k * BB..(k + 1) * BB].to_vec());
                self.set_wet(by * bw + bx, bits_of(&wet[k * BB..(k + 1) * BB]));
            }
            for &b in &left {
                self.set_wet(b, [0; BLOCK]);
            }
            let near: Vec<usize> = (0..bw * bh).filter(|&b| near[b]).collect();
            for &b in &near {
                own.entry(b).or_insert_with(|| if wanted[b] { self.block_texels(b) } else { vec![DRY; BB] });
            }
            let (w, h) = (self.w, self.h);
            let look = |x: i64, y: i64| {
                let (x, y) = (x.clamp(0, w as i64 - 1) as usize, y.clamp(0, h as i64 - 1) as usize);
                match own.get(&((y / BLOCK) * bw + x / BLOCK)) {
                    Some(t) => t[(y % BLOCK) * BLOCK + x % BLOCK],
                    None => self.texel(x, y),
                }
            };
            // Which of them need a page of their own now; the texels of the pages to write whole
            // (of the blocks made again, and of those given a page now).
            let need: Vec<(usize, bool)> = near.iter().map(|&b| (b, wanted[b] && needs_page(b % bw, b / bw, &look))).collect();
            let whole: Vec<(usize, Vec<[u8; 8]>)> = need
                .iter()
                .filter(|&&(b, need)| need && (remake[b] || self.page[b] == 0))
                .map(|&(b, _)| {
                    let (x0, y0) = ((b % bw * BLOCK) as i64 - 1, (b / bw * BLOCK) as i64 - 1);
                    (b, (0..PAGE * PAGE).map(|k| look(x0 + (k % PAGE) as i64, y0 + (k / PAGE) as i64)).collect())
                })
                .collect();
            let mut fresh = Vec::new();
            for &(b, need) in &need {
                match (self.page[b], need) {
                    (0, true) => fresh.push(b),
                    (p, false) if p != 0 => {
                        self.page[b] = 0;
                        self.set_table(b, 0);
                        out.table = true;
                    }
                    _ => {}
                }
            }
            if !fresh.is_empty() {
                let room = self.capacity();
                let mut used = vec![false; room];
                used[0] = true;
                for &p in &self.page {
                    if let Some(u) = used.get_mut(p as usize) {
                        *u = true;
                    }
                }
                let mut free = (1..room).filter(|&p| !used[p]);
                for &b in &fresh {
                    let p = free.next()? as u32;
                    self.page[b] = p;
                    self.set_table(b, p);
                    out.table = true;
                }
            }
            for (b, texels) in whole {
                let p = self.page[b];
                let (x0, y0) = ((b % bw * BLOCK) as i64 - 1, (b / bw * BLOCK) as i64 - 1);
                self.write_page(p, x0, y0, &|x, y| texels[(y - y0) as usize * PAGE + (x - x0) as usize]);
                pages.insert(p);
            }
            for &b in &near {
                if self.page[b] != 0 && self.border(b % bw, b / bw) {
                    pages.insert(self.page[b]);
                }
            }
            self.compact_wet();
        }
        // What stands in the water: mended round what came, went or moved.
        pages.extend(self.restand(decor)?);
        pages.remove(&0);
        out.pages = pages.into_iter().collect();
        out.dry = self.wet_of.iter().all(|k| *k == NONE);
        Some(out)
    }

    /// Where page `p` lies in the texture (its corner, texels).
    pub fn page_at(&self, p: u32) -> (usize, usize) {
        let p = p as usize;
        ((p % self.cols) * 2 * PAGE, self.bh + (p / self.cols) * PAGE)
    }

    /// Texel (`x`, `y`) of the field, both halves ([`DRY`] outside the map).
    pub fn texel(&self, x: usize, y: usize) -> [u8; 8] {
        if x >= self.w || y >= self.h {
            return DRY;
        }
        let (ox, oy) = self.page_at(self.page[(y / BLOCK) * self.bw + x / BLOCK]);
        let (px, py) = (ox + 1 + x % BLOCK, oy + 1 + y % BLOCK);
        let l = (py * self.tex_w + px) * 4;
        let r = l + PAGE * 4;
        let b = &self.bytes;
        [b[l], b[l + 1], b[l + 2], b[l + 3], b[r], b[r + 1], b[r + 2], b[r + 3]]
    }

    /// Texel (`x`, `y`): bank distance and distance to what stands in the water (world pixels,
    /// below zero outside the water), the stream's share of its flow (0..1).
    pub fn at(&self, x: usize, y: usize) -> (f32, f32, f32) {
        let t = self.texel(x, y);
        (t[0] as f32 - BELOW, t[1] as f32 - BELOW, t[2] as f32 / 255.0)
    }

    /// Texel (`x`, `y`): how much the water runs there (0 still .. 1; [`flow_ways`]).
    pub fn runs(&self, x: usize, y: usize) -> f32 {
        self.texel(x, y)[3] as f32 / 255.0
    }

    /// Texel (`x`, `y`): the direction along the water, the water's material and the bed's (cell
    /// values).
    pub fn dir(&self, x: usize, y: usize) -> (Vec2, u8, u8) {
        let t = self.texel(x, y);
        let d = |b: u8| (b as f32 - 128.0) / 127.0;
        (vec2(d(t[4]), d(t[5])), t[6], t[7])
    }

    /// Whether texel (`x`, `y`) holds water (or a deck over it).
    pub fn wet(&self, x: i64, y: i64) -> bool {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return false;
        }
        let (x, y) = (x as usize, y as usize);
        let k = self.wet_of[(y / BLOCK) * self.bw + x / BLOCK];
        k != NONE && self.wet[k as usize][y % BLOCK] >> (x % BLOCK) & 1 == 1
    }

    /// The bytes the texture takes.
    pub fn size(&self) -> usize {
        self.bytes.len()
    }

    /// How many pages it has (the dry one too).
    pub fn pages(&self) -> usize {
        self.page.iter().max().map_or(1, |p| *p as usize + 1)
    }

    /// The decorations standing in its water of those at `decor` (world pixels), in order.
    fn standing_of(&self, decor: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = decor.iter().copied().filter(|&(x, y)| self.wet((x as f32 / self.px).floor() as i64, (y as f32 / self.px).floor() as i64)).collect();
        out.sort_unstable();
        out
    }

    /// Mends the field for its decorations now standing at `decor` (world pixels): the distances to
    /// what stands in the water change round each one that came or went, the rest stays. The pages
    /// it changed (to send to the card again); None when it can't be mended (make it anew).
    pub fn restand(&mut self, decor: &[(i32, i32)]) -> Option<Vec<u32>> {
        let now = self.standing_of(decor);
        // What came and went (both lists in order).
        let mut changed = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < self.standing.len() || j < now.len() {
            match (self.standing.get(i), now.get(j)) {
                (Some(a), Some(b)) if a == b => {
                    i += 1;
                    j += 1;
                }
                (Some(a), Some(b)) if a < b => {
                    changed.push(*a);
                    i += 1;
                }
                (Some(a), None) => {
                    changed.push(*a);
                    i += 1;
                }
                (_, Some(b)) => {
                    changed.push(*b);
                    j += 1;
                }
                (None, None) => break,
            }
        }
        self.standing = now;
        if changed.is_empty() {
            return Some(Vec::new());
        }
        let px = self.px;
        let r = (STANDING / px).max(0.5);
        let reach = r.ceil() as i64;
        let texel_of = |(x, y): (i32, i32)| ((x as f32 / px).floor() as i64, (y as f32 / px).floor() as i64);
        // The texels that may change (`a`: a reach round the decorations that came or went) and
        // those the distances are measured over (`c`: a reach round those).
        let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
        for &d in &changed {
            let (x, y) = texel_of(d);
            lo = (lo.0.min(x - reach), lo.1.min(y - reach));
            hi = (hi.0.max(x + reach), hi.1.max(y + reach));
        }
        let clip = |lo: (i64, i64), hi: (i64, i64)| ((lo.0.max(0), lo.1.max(0)), (hi.0.min(self.w as i64 - 1), hi.1.min(self.h as i64 - 1)));
        let (alo, ahi) = clip((lo.0 - REACH, lo.1 - REACH), (hi.0 + REACH, hi.1 + REACH));
        let (clo, chi) = clip((alo.0 - REACH, alo.1 - REACH), (ahi.0 + REACH, ahi.1 + REACH));
        if alo.0 > ahi.0 || alo.1 > ahi.1 {
            return Some(Vec::new());
        }
        let (cw, ch) = ((chi.0 - clo.0 + 1) as usize, (chi.1 - clo.1 + 1) as usize);
        let mut open: Vec<bool> = (0..cw * ch).map(|k| self.wet(clo.0 + (k % cw) as i64, clo.1 + (k / cw) as i64)).collect();
        for &(dx, dy) in &self.standing {
            let (cx, cy) = (dx as f32 / px, dy as f32 / px);
            let (ix, iy) = (cx.floor() as i64, cy.floor() as i64);
            if ix + reach < clo.0 || iy + reach < clo.1 || ix - reach > chi.0 || iy - reach > chi.1 {
                continue;
            }
            for y in iy - reach..=iy + reach {
                for x in ix - reach..=ix + reach {
                    if x >= clo.0 && y >= clo.1 && x <= chi.0 && y <= chi.1 && ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() <= r + 0.5 {
                        open[(y - clo.1) as usize * cw + (x - clo.0) as usize] = false;
                    }
                }
            }
        }
        let closed: Vec<bool> = open.iter().map(|b| !b).collect();
        let din = crate::ground::distances_to_outside(&open, cw, ch, 4096.0);
        let dout = crate::ground::distances_to_outside(&closed, cw, ch, 4096.0);
        let mut dirty = std::collections::BTreeSet::new();
        for y in alo.1..=ahi.1 {
            for x in alo.0..=ahi.0 {
                let k = (y - clo.1) as usize * cw + (x - clo.0) as usize;
                let dob = if open[k] { (din[k] - 0.5) * px } else { -(dout[k] - 0.5) * px };
                let v = byte(dob);
                let (x, y) = (x as usize, y as usize);
                let block = (y / BLOCK) * self.bw + x / BLOCK;
                let p = self.page[block];
                let (ox, oy) = self.page_at(p);
                let at = ((oy + 1 + y % BLOCK) * self.tex_w + ox + 1 + x % BLOCK) * 4 + 1;
                if self.bytes[at] != v {
                    if p == 0 {
                        // (A dry block's texel: can't be, as the dry page is shared.)
                        return None;
                    }
                    self.bytes[at] = v;
                    dirty.insert(block);
                }
            }
        }
        // The pages round them take the texels they show of their neighbours anew.
        let mut pages = std::collections::BTreeSet::new();
        for &b in &dirty {
            let (bx, by) = ((b % self.bw) as i64, (b / self.bw) as i64);
            for ny in by - 1..=by + 1 {
                for nx in bx - 1..=bx + 1 {
                    if nx >= 0 && ny >= 0 && (nx as usize) < self.bw && (ny as usize) < self.bh {
                        let p = self.page[ny as usize * self.bw + nx as usize];
                        if p != 0 && self.border(nx as usize, ny as usize) || dirty.contains(&(ny as usize * self.bw + nx as usize)) {
                            pages.insert(p);
                        }
                    }
                }
            }
        }
        pages.remove(&0);
        Some(pages.into_iter().collect())
    }

    /// Fills block (`bx`, `by`)'s page round its own texels (its border, and its texels past the
    /// map's edge) with the texels they show: its neighbours', the map's edge's. Whether any changed.
    fn border(&mut self, bx: usize, by: usize) -> bool {
        let (ox, oy) = self.page_at(self.page[by * self.bw + bx]);
        let mut changed = false;
        for py in 0..PAGE {
            for qx in 0..PAGE {
                let (gx, gy) = ((bx * BLOCK + qx) as i64 - 1, (by * BLOCK + py) as i64 - 1);
                let (cx, cy) = (gx.clamp(0, self.w as i64 - 1) as usize, gy.clamp(0, self.h as i64 - 1) as usize);
                let own = (cx as i64, cy as i64) == (gx, gy) && cx / BLOCK == bx && cy / BLOCK == by;
                if own {
                    continue;
                }
                let t = self.texel(cx, cy);
                let l = ((oy + py) * self.tex_w + ox + qx) * 4;
                let r = l + PAGE * 4;
                if self.bytes[l..l + 4] != t[..4] || self.bytes[r..r + 4] != t[4..] {
                    self.bytes[l..l + 4].copy_from_slice(&t[..4]);
                    self.bytes[r..r + 4].copy_from_slice(&t[4..]);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Page `p`'s bytes (both halves), a row after the other.
    pub fn page_bytes(&self, p: u32) -> (usize, usize, Vec<u8>) {
        let (ox, oy) = self.page_at(p);
        let mut out = Vec::with_capacity(2 * PAGE * PAGE * 4);
        for y in oy..oy + PAGE {
            let s = (y * self.tex_w + ox) * 4;
            out.extend_from_slice(&self.bytes[s..s + 2 * PAGE * 4]);
        }
        (ox, oy, out)
    }
}

/// The ground seen through each texel of the water: the nearest ground at the bank (a walk through
/// the water from it, in the map's order).
fn beds(grid: &Grid, wet: &[bool], val: &[u8]) -> Vec<u8> {
    let mut bed = vec![0u8; val.len()];
    let mut queue: std::collections::VecDeque<usize> = grid.in_order().filter(|&i| !wet[i] && val[i] != 0).collect();
    for &i in &queue {
        bed[i] = val[i];
    }
    let mut reached = vec![false; val.len()];
    while let Some(i) = queue.pop_front() {
        for j in grid.neighbours(i) {
            if wet[j] && !reached[j] {
                reached[j] = true;
                bed[j] = bed[i];
                queue.push_back(j);
            }
        }
    }
    bed
}

/// A distance (world pixels) as the field's byte keeps it.
fn byte(v: f32) -> u8 {
    (v + BELOW).round().clamp(0.0, 255.0) as u8
}

/// The cells a texel of a field with `f` cells a texel takes its value of, along a side of `len` cells.
fn sample(t: usize, f: u32, len: u32) -> u32 {
    (t as u32 * f + f / 2).min(len - 1)
}

/// A field larger than its texture may be ([`build`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

/// How a field samples its ground: `f` cells a texel, its texels and blocks across and down, world
/// pixels a texel, and by texel column and by texel row the cell it takes its value of.
struct Sampling {
    f: u32,
    w: usize,
    h: usize,
    bw: usize,
    bh: usize,
    px: f32,
    sx: Vec<u32>,
    sy: Vec<u32>,
}

impl Sampling {
    /// Of ground `g` at `f` cells a texel; None without cells.
    fn of(g: &Ground, f: u32) -> Option<Sampling> {
        let (gw, gh) = g.size();
        if gw == 0 || gh == 0 {
            return None;
        }
        let f = f.max(1);
        let (w, h) = (gw.div_ceil(f) as usize, gh.div_ceil(f) as usize);
        let sx = (0..w).map(|t| sample(t, f, gw)).collect();
        let sy = (0..h).map(|t| sample(t, f, gh)).collect();
        Some(Sampling { f, w, h, bw: w.div_ceil(BLOCK), bh: h.div_ceil(BLOCK), px: (CELL * f) as f32, sx, sy })
    }

    /// The value texel (`x`, `y`) takes of `g`.
    #[inline]
    fn val(&self, g: &Ground, x: usize, y: usize) -> u8 {
        g.get(self.sx[x] as i32, self.sy[y] as i32)
    }

    /// The values block `b`'s texels inside the map take of `g`, row by row.
    fn block_vals(&self, g: &Ground, b: usize) -> Vec<u8> {
        let (bx, by) = (b % self.bw, b / self.bw);
        let (x0, y0) = (bx * BLOCK, by * BLOCK);
        let (x1, y1) = ((x0 + BLOCK).min(self.w), (y0 + BLOCK).min(self.h));
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| self.val(g, x, y)).collect()
    }
}

/// The texels (along a side whose texels take their values of `cells`) taking their values of cells
/// `lo..hi`.
fn texel_range(cells: &[u32], lo: u32, hi: u32) -> std::ops::Range<usize> {
    cells.partition_point(|&c| c < lo)..cells.partition_point(|&c| c < hi)
}

/// By block of the field `s` samples: whether it holds water or a deck (the ground's chunks of one
/// value that is neither are passed by).
fn core_blocks(g: &Ground, kinds: &Kinds, s: &Sampling) -> Vec<bool> {
    let counts = |v: u8| kinds.water[v as usize] || kinds.deck[v as usize];
    let (w, h, bw, bh) = (s.w, s.h, s.bw, s.bh);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let (cw, _) = g.chunks_size();
    for c in 0..cw {
        spans.push({
            let r = texel_range(&s.sx, c * CHUNK_CELLS, (c + 1) * CHUNK_CELLS);
            (r.start, r.end)
        });
    }
    // (Four bands of block rows side by side.)
    let band = bh.div_ceil(4).max(1);
    let mut core = vec![false; bw * bh];
    std::thread::scope(|sc| {
        for (k, part) in core.chunks_mut(band * bw).enumerate() {
            let spans = &spans;
            sc.spawn(move || {
                for ty in k * band * BLOCK..((k + 1) * band * BLOCK).min(h) {
                    let cy = s.sy[ty];
                    for (c, &(a, b)) in spans.iter().enumerate() {
                        if a >= b {
                            continue;
                        }
                        match g.chunk(c as u32, cy / CHUNK_CELLS) {
                            Some(GroundChunk::Fill(v)) if !counts(*v) => continue,
                            None => continue,
                            _ => {}
                        }
                        for (tx, &x) in s.sx.iter().enumerate().take(b).skip(a) {
                            if counts(g.get(x as i32, cy as i32)) {
                                part[(ty / BLOCK - k * band) * bw + tx / BLOCK] = true;
                            }
                        }
                    }
                }
            });
        }
    });
    let _ = w;
    core
}

/// The blocks a field is made over: the `core` ones (`bw` x `bh`) and the ring of blocks round them.
fn ring(core: &[bool], bw: usize, bh: usize) -> Vec<bool> {
    let mut wanted = core.to_vec();
    for by in 0..bh {
        for bx in 0..bw {
            if core[by * bw + bx] {
                for y in by.saturating_sub(1)..(by + 2).min(bh) {
                    for x in bx.saturating_sub(1)..(bx + 2).min(bw) {
                        wanted[y * bw + x] = true;
                    }
                }
            }
        }
    }
    wanted
}

/// What [`texels`] makes: each texel's numbers, which texels hold water, the decorations that stand in it.
type Texels = (Vec<[u8; 8]>, Vec<bool>, Vec<(i32, i32)>);

/// The texels of the field `s` samples of `g` over `grid` (eight bytes each, as the pages hold them),
/// whether each holds water (or a deck over it), and the decorations of `decor` standing in its water
/// (in order). The numbers of a texel depend on the blocks of its grid joined to its own block by
/// sides alone (the runs, the neighbours, the walks), so a grid of some of a field's islands of
/// blocks makes those as the whole field does ([`Made::regrid`]). None when `need_water` and no
/// texel holds water.
fn texels(g: &Ground, kinds: &Kinds, decor: &[(i32, i32)], ways: &[crate::map::WaterWay], s: &Sampling, grid: &Grid, need_water: bool) -> Option<Texels> {
    let px = s.px;
    let n = grid.len();
    let mut val = vec![0u8; n];
    for &(y, x0, x1) in &grid.rows {
        for x in x0..x1 {
            val[grid.on(true, y, x)] = s.val(g, x, y);
        }
    }
    let water: Vec<bool> = val.iter().map(|&v| kinds.water[v as usize]).collect();
    if need_water && !water.iter().any(|w| *w) {
        return None;
    }
    // The water and the decks joined to it; each texel's water material (a deck's: the nearest
    // water's).
    let mut mat: Vec<u8> = (0..n).map(|i| if water[i] { val[i] } else { 0 }).collect();
    let mut wet = water.clone();
    drop(water);
    let mut queue: std::collections::VecDeque<usize> = grid.in_order().filter(|&i| wet[i]).collect();
    while let Some(i) = queue.pop_front() {
        for j in grid.neighbours(i) {
            if !wet[j] && kinds.deck[val[j] as usize] {
                wet[j] = true;
                mat[j] = mat[i];
                queue.push_back(j);
            }
        }
    }
    // What stands in the water is a bank of its own.
    let mut open = wet.clone();
    let mut standing = Vec::new();
    let r = (STANDING / px).max(0.5);
    let reach = r.ceil() as i64;
    for &(dx, dy) in decor {
        let (cx, cy) = (dx as f32 / px, dy as f32 / px);
        let (ix, iy) = (cx.floor() as i64, cy.floor() as i64);
        if !grid.idx(ix, iy).is_some_and(|i| wet[i]) {
            continue;
        }
        standing.push((dx, dy));
        for y in iy - reach..=iy + reach {
            for x in ix - reach..=ix + reach {
                if let Some(i) = grid.idx(x, y) {
                    if ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() <= r + 0.5 {
                        open[i] = false;
                    }
                }
            }
        }
    }
    standing.sort_unstable();
    let (bank, dob) = std::thread::scope(|sc| {
        let dob = sc.spawn(|| signed(grid, &open, px));
        (signed(grid, &wet, px), dob.join().expect("the distances"))
    });
    drop(open);
    // The water's half width round each texel: the largest bank distance within four tiles.
    let rr = (128.0 / px).ceil() as usize;
    // (Made beside the direction.)
    let (half, mut t, bed) = std::thread::scope(|sc| {
        let half = sc.spawn(|| max_along(grid, &max_along(grid, &bank, rr, true), rr, false));
        let bed = sc.spawn(|| beds(grid, &wet, &val));

        // The direction along the water: square to the bank distance's slope, its orientation averaged
        // round each texel (a structure tensor: the slopes from both banks agree there, so the middle
        // of a brook has no seam), then one way along each water.
        let at = |x: i64, y: i64, own: f32| grid.idx(x, y).map_or(own, |j| bank[j]);
        let mut tensor = vec![[0.0f32; 3]; n];
        for i in 0..n {
            if !wet[i] {
                continue;
            }
            let (x, y) = grid.xy(i);
            let (xi, yi) = (x as i64, y as i64);
            let gx = at(xi + 1, yi, bank[i]) - at(xi - 1, yi, bank[i]);
            let gy = at(xi, yi + 1, bank[i]) - at(xi, yi - 1, bank[i]);
            tensor[i] = [gx * gx, gx * gy, gy * gy];
        }
        let rb = ((24.0 / px).ceil() as usize).max(1);
        let mut old: Vec<([f32; 3], bool)> = Vec::new();
        for _ in 0..2 {
            for horizontal in [true, false] {
                for &(l, a, b) in if horizontal { &grid.rows } else { &grid.cols } {
                    old.clear();
                    old.extend((a..b).map(|k| {
                        let i = grid.on(horizontal, l, k);
                        (tensor[i], wet[i])
                    }));
                    for k in a..b {
                        let i = grid.on(horizontal, l, k);
                        if !wet[i] {
                            continue;
                        }
                        let mut s = [0.0f32; 3];
                        for (o, ow) in &old[k.saturating_sub(rb).max(a) - a..=(k + rb).min(b - 1) - a] {
                            if *ow {
                                for c in 0..3 {
                                    s[c] += o[c];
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
        drop(tensor);
        (half.join().expect("the half widths"), t, bed.join().expect("the beds"))
    });
    // The bodies of water (texels joined by their sides) and each one's widest place.
    let mut comp = vec![u32::MAX; n];
    let mut widest: Vec<(f32, usize)> = Vec::new();
    let order: Vec<usize> = grid.in_order().collect();
    for &start in &order {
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
            for j in grid.neighbours(i) {
                if wet[j] && comp[j] == u32::MAX {
                    comp[j] = id;
                    queue.push_back(j);
                }
            }
        }
        widest.push(best);
    }
    // How much each texel runs and its way downstream.
    let runs = flow_ways(grid, &order, &comp, &widest, &half, &mut t, px, ways);
    // The ground beside a sea with surf knows it (the surf runs up it): the nearest water's material
    // on the texels the bank distance reaches outside the water.
    let mut shore_of = vec![0u8; n];
    if kinds.surf.iter().any(|s| *s) {
        let reach = (BELOW / px).ceil() as usize + 1;
        let mut steps = vec![u32::MAX; n];
        let mut q: std::collections::VecDeque<usize> = order.iter().copied().filter(|&i| wet[i] && kinds.surf[mat[i] as usize]).collect();
        for &i in &q {
            steps[i] = 0;
            shore_of[i] = mat[i];
        }
        while let Some(i) = q.pop_front() {
            if steps[i] as usize >= reach {
                continue;
            }
            for j in grid.neighbours(i) {
                if !wet[j] && steps[j] == u32::MAX {
                    steps[j] = steps[i] + 1;
                    shore_of[j] = shore_of[i];
                    q.push_back(j);
                }
            }
        }
    }
    drop(comp);
    drop(order);
    let mut texels = vec![DRY; n];
    for i in 0..n {
        let tx = &mut texels[i];
        tx[0] = byte(bank[i]);
        tx[1] = byte(dob[i]);
        if !wet[i] {
            if tx[0] > 0 {
                tx[6] = shore_of[i];
            }
            continue;
        }
        tx[3] = (runs[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        let stream = 1.0 - smoothstep(STREAM.0, STREAM.1, half[i]);
        tx[2] = (stream * (bank[i] / half[i].max(1.0)).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        tx[4] = (t[i].x * 127.0 + 128.0).round() as u8;
        tx[5] = (t[i].y * 127.0 + 128.0).round() as u8;
        tx[6] = mat[i];
        let own = kinds.bed[mat[i] as usize];
        tx[7] = if own != 0 { own } else { bed[i] };
    }
    drop((bank, dob, half, t, bed, mat, val, runs, shore_of));
    Some((texels, wet, standing))
}

/// Distances through the water of body `c` (`comp`) from the texels `sources` (fifths of a texel:
/// 5 a step to a side, 7 across a corner; whole numbers, so the same however the grid is laid out).
/// Writes only the body's texels of `d` (left at `u32::MAX` elsewhere).
fn through(grid: &Grid, comp: &[u32], c: u32, sources: &[usize], d: &mut [u32]) {
    use std::cmp::Reverse;
    let mut heap = std::collections::BinaryHeap::new();
    for &s in sources {
        d[s] = 0;
        heap.push(Reverse((0u32, s)));
    }
    while let Some(Reverse((di, i))) = heap.pop() {
        if di > d[i] {
            continue;
        }
        let (x, y) = grid.xy(i);
        for (dx, dy, cost) in [(-1i64, 0i64, 5u32), (1, 0, 5), (0, -1, 5), (0, 1, 5), (-1, -1, 7), (1, -1, 7), (-1, 1, 7), (1, 1, 7)] {
            let Some(j) = grid.idx(x as i64 + dx, y as i64 + dy) else { continue };
            if comp[j] != c {
                continue;
            }
            let nd = di + cost;
            if nd < d[j] {
                d[j] = nd;
                heap.push(Reverse((nd, j)));
            }
        }
    }
}

/// The way downhill of the distances `d` at texel `i` of body `c` (toward smaller ones; zero where
/// they are flat).
fn downhill(grid: &Grid, comp: &[u32], c: u32, d: &[u32], i: usize) -> Vec2 {
    let (x, y) = grid.xy(i);
    let (xi, yi) = (x as i64, y as i64);
    let own = d[i] as f32;
    let at = |x: i64, y: i64| grid.idx(x, y).filter(|&j| comp[j] == c && d[j] != u32::MAX).map_or(own, |j| d[j] as f32);
    let gx = at(xi + 1, yi) - at(xi - 1, yi) + 0.5 * (at(xi + 1, yi + 1) - at(xi - 1, yi + 1) + at(xi + 1, yi - 1) - at(xi - 1, yi - 1));
    let gy = at(xi, yi + 1) - at(xi, yi - 1) + 0.5 * (at(xi + 1, yi + 1) - at(xi + 1, yi - 1) + at(xi - 1, yi + 1) - at(xi - 1, yi - 1));
    (-vec2(gx, gy)).normalize_or_zero()
}

/// How many separate stretches of the map's edge the texels `e` make (a river crossing the map:
/// two or more).
fn edge_stretches(grid: &Grid, e: &[usize]) -> usize {
    let set: std::collections::BTreeSet<(usize, usize)> = e.iter().map(|&i| grid.xy(i)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut count = 0;
    for &start in &set {
        if !seen.insert(start) {
            continue;
        }
        count += 1;
        let mut stack = vec![start];
        while let Some((x, y)) = stack.pop() {
            for dy in -2i64..=2 {
                for dx in -2i64..=2 {
                    let (qx, qy) = (x as i64 + dx, y as i64 + dy);
                    if qx < 0 || qy < 0 {
                        continue;
                    }
                    let q = (qx as usize, qy as usize);
                    if set.contains(&q) && seen.insert(q) {
                        stack.push(q);
                    }
                }
            }
        }
    }
    count
}

/// The texel of the water that a way set at `at` (tiles) names: the one there, else the nearest
/// water within a tile of it.
fn way_texel(grid: &Grid, comp: &[u32], at: (f32, f32), px: f32) -> Option<usize> {
    let (cx, cy) = (at.0 * crate::project::TILE_SIZE as f32 / px, at.1 * crate::project::TILE_SIZE as f32 / px);
    let (ix, iy) = (cx.floor() as i64, cy.floor() as i64);
    let r = (crate::project::TILE_SIZE as f32 / px).ceil() as i64;
    let mut best: Option<(i64, usize)> = None;
    for y in iy - r..=iy + r {
        for x in ix - r..=ix + r {
            let Some(i) = grid.idx(x, y).filter(|&i| comp[i] != u32::MAX) else { continue };
            let d2 = (x - ix).pow(2) + (y - iy).pow(2);
            if d2 <= r * r && best.is_none_or(|(b, _)| d2 < b) {
                best = Some((d2, i));
            }
        }
    }
    best.map(|(_, i)| i)
}

/// How much each texel of the water runs (0 still .. 1) and its way downstream (`t`: the way along
/// the banks, turned to point downstream), body by body (`comp`, each one's widest place `widest`):
/// - a body the creator marked still ([`crate::map::WaterFlow::Still`]) is still;
/// - a body that reaches no edge of the map and has no way set (a pond, a lake, a closed canal) is
///   still: closed water doesn't circulate, only the wind moves it;
/// - any other runs where it is narrow (wider water stays still: [`STREAM`]), each texel along its
///   banks toward the body's outlet, by the distance through the water to it (no walk round the
///   banks, so nothing can run in circles): downstream of the way set
///   ([`crate::map::WaterFlow::Toward`]: the water farthest ahead of it), else its widest place when
///   it ends in one (a brook into its pond or the sea), else, for water crossing the map, its edge
///   furthest south and east.
///
/// Every number comes from the body's own texels, in the map's order (`order`): the same on a grid
/// of some of the field's islands of blocks as on the whole field.
#[allow(clippy::too_many_arguments)]
fn flow_ways(grid: &Grid, order: &[usize], comp: &[u32], widest: &[(f32, usize)], half: &[f32], t: &mut [Vec2], px: f32, ways: &[crate::map::WaterWay]) -> Vec<f32> {
    use crate::map::WaterFlow;
    let n = comp.len();
    let bodies = widest.len();
    let mut runs = vec![0.0f32; n];
    if bodies == 0 {
        return runs;
    }
    // Each body's texels (in the map's order) and those at the map's edge.
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); bodies];
    let mut edge: Vec<Vec<usize>> = vec![Vec::new(); bodies];
    for &i in order {
        let c = comp[i];
        if c == u32::MAX {
            continue;
        }
        members[c as usize].push(i);
        let (x, y) = grid.xy(i);
        if x == 0 || y == 0 || x + 1 == grid.w || y + 1 == grid.h {
            edge[c as usize].push(i);
        }
    }
    // The way set on each body (the last one naming it).
    let mut set: Vec<Option<(usize, WaterFlow)>> = vec![None; bodies];
    for w in ways {
        if let Some(i) = way_texel(grid, comp, w.at, px) {
            set[comp[i] as usize] = Some((i, w.way));
        }
    }
    let narrow = |i: usize| 1.0 - smoothstep(STREAM.0, STREAM.1, half[i]);
    let mut d = vec![u32::MAX; n];
    for c in 0..bodies {
        let m = &members[c];
        let outlet: Vec<usize> = match set[c] {
            Some((_, WaterFlow::Still)) => continue,
            None if edge[c].is_empty() => continue,
            Some((p, WaterFlow::Toward(deg))) => {
                // (The water farthest ahead of the way: first the distances from its point.)
                let way = crate::map::compass(deg);
                through(grid, comp, c as u32, &[p], &mut d);
                let (px0, py0) = grid.xy(p);
                let mut best = (0.0f32, p);
                for &i in m {
                    let (x, y) = grid.xy(i);
                    let off = vec2(x as f32 - px0 as f32, y as f32 - py0 as f32);
                    let score = d[i] as f32 * off.normalize_or_zero().dot(way).max(0.0);
                    if score > best.0 {
                        best = (score, i);
                    }
                }
                for &i in m {
                    d[i] = u32::MAX;
                }
                vec![best.1]
            }
            None if widest[c].0 > STREAM.0 && edge_stretches(grid, &edge[c]) < 2 => vec![widest[c].1],
            None => {
                // (Crossing the map: the stretch of its edge furthest south and east.)
                let e = edge[c].iter().copied().fold(edge[c][0], |b, i| {
                    let ((x, y), (bx, by)) = (grid.xy(i), grid.xy(b));
                    if x + y > bx + by { i } else { b }
                });
                let (ex, ey) = grid.xy(e);
                let near = (16.0 * crate::project::TILE_SIZE as f32 / px) as usize;
                edge[c].iter().copied().filter(|&i| {
                    let (x, y) = grid.xy(i);
                    x.abs_diff(ex) + y.abs_diff(ey) < near
                }).collect()
            }
        };
        through(grid, comp, c as u32, &outlet, &mut d);
        for &i in m {
            let down = downhill(grid, comp, c as u32, &d, i);
            let mut along = t[i];
            if along == Vec2::ZERO {
                along = down;
            } else if along.dot(down) < 0.0 {
                along = -along;
            }
            t[i] = along;
            runs[i] = narrow(i);
        }
    }
    runs
}

/// The water field of `inp`'s ground ([`Made`]) at `f` cells a texel, None without water; Err when
/// its texture would be larger than [`FIELD_BYTES`] or the device's largest side. Decorations
/// standing in the water part it (foam round them, the flow goes past). Made by blocks: only the
/// blocks with water or a deck and the ring round them, every number as one made over the whole map
/// (a texel's distances reach no further than the ring, or are the same beyond it as a byte keeps
/// them; the walks through the water go in the map's order).
pub fn build(inp: &Inputs, f: u32) -> Result<Option<Made>, TooLarge> {
    build_with(inp, f, false)
}

/// [`build`], with `spare`: room for about an eighth more pages in its texture when they fit (a field
/// kept to be mended: [`Made::regrid`] puts the pages of blocks that come to need one there).
fn build_with(inp: &Inputs, f: u32, spare: bool) -> Result<Option<Made>, TooLarge> {
    let (g, kinds) = (&*inp.ground, &inp.kinds);
    let Some(s) = Sampling::of(g, f) else { return Ok(None) };
    let core = core_blocks(g, kinds, &s);
    let wanted = ring(&core, s.bw, s.bh);
    let grid = Grid::new(s.w, s.h, s.bw, s.bh, &wanted);
    let Some((texels, wet, standing)) = texels(g, kinds, &inp.decor, &inp.ways, &s, &grid, true) else { return Ok(None) };
    let (w, h, bw, bh) = (s.w, s.h, s.bw, s.bh);
    // The water's texels by block.
    let mut wet_of = vec![NONE; bw * bh];
    let mut wet_bits: Vec<[u16; BLOCK]> = Vec::new();
    for (k, &(bx, by)) in grid.at.iter().enumerate() {
        let bits = bits_of(&wet[k * BB..(k + 1) * BB]);
        if bits.iter().any(|b| *b != 0) {
            wet_of[by * bw + bx] = wet_bits.len() as u32;
            wet_bits.push(bits);
        }
    }
    drop(wet);
    // The pages: a block's texels with its neighbours' round them (the map's edge's past it); a
    // block whose page is all dry shares the first.
    let look = |x: i64, y: i64| {
        let (x, y) = (x.clamp(0, w as i64 - 1), y.clamp(0, h as i64 - 1));
        grid.idx(x, y).map_or(DRY, |i| texels[i])
    };
    let mut page = vec![0u32; bw * bh];
    let mut count = 1u32;
    for &(bx, by) in &grid.at {
        if needs_page(bx, by, &look) {
            page[by * bw + bx] = count;
            count += 1;
        }
    }
    // The texture: the table, then the pages in rows, as square as the device lets it be.
    let more = if spare { (count as usize / 8).max(64) } else { 0 };
    let (cols, tex_w, tex_h) = match layout(count as usize + more, bw, bh, inp.side) {
        Some(l) => l,
        None if spare => layout(count as usize, bw, bh, inp.side).ok_or(TooLarge)?,
        None => return Err(TooLarge),
    };
    let mut made = Made { f: s.f, px: s.px, w, h, bw, bh, tex_w, tex_h, cols, bytes: vec![0u8; tex_w * tex_h * 4], page, wet_of, wet: wet_bits, standing, core, inputs: None, surf: kinds.surf.iter().any(|s| *s) };
    for b in 0..bw * bh {
        made.set_table(b, made.page[b]);
    }
    made.write_page(0, 0, 0, &|_, _| DRY);
    for &(bx, by) in &grid.at {
        let p = made.page[by * bw + bx];
        if p != 0 {
            made.write_page(p, (bx * BLOCK) as i64 - 1, (by * BLOCK) as i64 - 1, &look);
        }
    }
    Ok(Some(made))
}

/// A block's water texels (`wet`: its texels in order) as a row's bits a number.
fn bits_of(wet: &[bool]) -> [u16; BLOCK] {
    let mut bits = [0u16; BLOCK];
    for (ly, row) in bits.iter_mut().enumerate() {
        for lx in 0..BLOCK {
            if wet[ly * BLOCK + lx] {
                *row |= 1 << lx;
            }
        }
    }
    bits
}

/// Whether block (`bx`, `by`) needs a page of its own: a texel of its page (its own and its
/// neighbours' round them, as `look` gives them) isn't dry.
fn needs_page(bx: usize, by: usize, look: &dyn Fn(i64, i64) -> [u8; 8]) -> bool {
    let (x0, y0) = ((bx * BLOCK) as i64 - 1, (by * BLOCK) as i64 - 1);
    (0..PAGE as i64).any(|y| (0..PAGE as i64).any(|x| look(x0 + x, y0 + y) != DRY))
}

/// The texture of a field with `pages` pages and `bw` x `bh` blocks (the table's texels): its pages a
/// row, its width and height; None when it would be larger than [`FIELD_BYTES`] or than the device's
/// largest side `side`.
fn layout(pages: usize, bw: usize, bh: usize, side: u32) -> Option<(usize, usize, usize)> {
    let limit = (side as usize).max(2 * PAGE);
    let area = pages * 2 * PAGE * PAGE + bw * bh;
    let mut cols = ((area as f64).sqrt() / (2 * PAGE) as f64).ceil().max(1.0) as usize;
    cols = cols.min(limit / (2 * PAGE));
    let mut tex_h = bh + pages.div_ceil(cols) * PAGE;
    if tex_h > limit {
        cols = limit / (2 * PAGE);
        tex_h = bh + pages.div_ceil(cols) * PAGE;
    }
    let tex_w = (cols * 2 * PAGE).max(bw);
    (tex_w <= limit && tex_h <= limit && tex_w * tex_h * 4 <= FIELD_BYTES).then_some((cols, tex_w, tex_h))
}

/// The field of `inp` at the finest detail that fits ([`FIELD_BYTES`]), starting at `f` cells a
/// texel; None without water.
pub fn build_fitting(inp: &Inputs, f: u32) -> Option<Made> {
    fitting(inp, f, false)
}

/// [`build_fitting`], with `spare`: room for more pages when they fit ([`build_with`]).
fn fitting(inp: &Inputs, f: u32, spare: bool) -> Option<Made> {
    let mut f = f.max(1);
    loop {
        match build_with(inp, f, spare) {
            Ok(m) => return m,
            Err(TooLarge) if f < 64 => f *= 2,
            Err(TooLarge) => return None,
        }
    }
}

/// The field of `inp` made to be mended as its ground changes ([`Made::regrid`]): at the finest
/// detail that fits from a texel a cell, with room for more pages, keeping `inp`.
pub fn build_to_mend(inp: Inputs) -> Option<Made> {
    let mut m = fitting(&inp, 1, true)?;
    m.inputs = Some(Box::new(inp));
    Some(m)
}

/// Cells a texel of the coarse field of a ground `gw` x `gh` cells, made first while the detailed
/// one is made; None when the map is small enough for the detailed one to be ready at once.
pub fn coarse(gw: u32, gh: u32) -> Option<u32> {
    let side = gw.max(gh);
    (side > COARSE).then(|| side.div_ceil(COARSE))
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
// Water drawn on a chasm's floor, below the ground (`render/chasm.rs`): what the ground's surface
// mirrors is not what it would mirror; only the sky is.
var<private> sunk: bool = false;

fn field_there() -> bool {
    return g.water[0].w > 0.5;
}

// The field is kept by blocks of 16 texels a side (`render::water::BLOCK`), each on a page of the
// texture with a texel of its neighbours round it, its two halves side by side (`PAGE` texels a
// side each); the table of the blocks' pages is in the texture's corner (a texel a block: the page's
// number in red and green), the pages in rows below it (`g.water[4].z` a row, from row
// `g.water[4].w` on).
const FIELD_BLOCK: f32 = 16.0;
const FIELD_PAGE: f32 = 18.0;

// Ground point `p` in the field's texels (kept between the middles of the edge texels: the texture
// clamped at the map's edge).
fn field_texels(p: vec2<f32>) -> vec2<f32> {
    return clamp(p / g.water[0].z, vec2<f32>(0.5), g.water[1].xy - vec2<f32>(0.5));
}

// The corner (texels) of the page of the block that texel place `t` is in, and `t` inside that page.
fn field_page(t: vec2<f32>) -> vec4<f32> {
    let blocks = ceil(g.water[1].xy / FIELD_BLOCK);
    let b = min(floor(t / FIELD_BLOCK), blocks - vec2<f32>(1.0));
    let e = textureLoad(Field, vec2<i32>(b), 0);
    let k = byte8(e.r) + byte8(e.g) * 256.0;
    let row = floor(k / g.water[4].z);
    let corner = vec2<f32>((k - row * g.water[4].z) * 2.0 * FIELD_PAGE, g.water[4].w + row * FIELD_PAGE);
    return vec4<f32>(corner, t - b * FIELD_BLOCK + vec2<f32>(1.0));
}

// Texel place `t` in page `pg` (`field_page`), the left half or the right, as the texture's 0..1.
fn field_uv(pg: vec4<f32>, right: bool) -> vec2<f32> {
    let x = select(0.0, FIELD_PAGE, right);
    return (pg.xy + pg.zw + vec2<f32>(x, 0.0)) / vec2<f32>(textureDimensions(Field));
}

// How far below zero the bank distances are kept (`render::water::BELOW`).
const FIELD_BELOW: f32 = 32.0;

// At ground point `p`: the distance to the bank (world pixels, below zero outside the water), to
// the bank or what stands in the water, a stream's share of its material's flow, how much the
// water runs there (0 still .. 1: `flow_ways`).
fn field_at4(p: vec2<f32>) -> vec4<f32> {
    if (!field_there()) {
        return vec4<f32>(-FIELD_BELOW, -FIELD_BELOW, 0.0, 0.0);
    }
    let f = textureSampleLevel(Field, FieldSampler, field_uv(field_page(field_texels(p)), false), 0.0);
    return vec4<f32>(f.r * 255.0 - FIELD_BELOW, f.g * 255.0 - FIELD_BELOW, f.b, f.a);
}

fn field_at(p: vec2<f32>) -> vec3<f32> {
    return field_at4(p).xyz;
}

// The map's wind: its strength (0 calm .. 1 a storm; none indoors) and way (x, z).
fn wind_strength() -> f32 {
    return g.water[5].x;
}

// The direction along the water at ground point `p` (x, z; zero where none was found).
fn field_dir(p: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(Field, FieldSampler, field_uv(field_page(field_texels(p)), true), 0.0).rg * 2.0 - 1.0;
}

// The water's material and the bed's at ground point `p` (cell values, the texel's own).
fn field_kind(p: vec2<f32>) -> vec2<f32> {
    let t = floor(field_texels(p)) + vec2<f32>(0.5);
    let pg = field_page(t);
    let k = textureLoad(Field, vec2<i32>(floor(pg.xy + pg.zw + vec2<f32>(FIELD_PAGE, 0.0))), 0);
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
// `flow` pixels a second at most where it runs fully (`runs`: 0 still .. 1): two layers of ripples
// carried by the flow (a stream along its course, still water drifting with the map's wind, its
// crests across the wind, calmer or rougher with its strength, a fine chop in a strong wind), each
// in two phases half a period apart that take over from each other before they jump back, bent by
// slow noise; the rain's rings. Also gives the foam's pattern carried the same way (z) and how much
// it runs as a stream (w; below zero: the white caps a strong wind raises on still water, as -1..0).
fn water_slope(world: vec2<f32>, fw: f32, flow_max: f32, d: f32, share: f32, runs: f32) -> vec4<f32> {
    let t = u._Time.x;
    // (Faster in the middle, but not much: ripples carried at very different speeds side by side
    // shear into chevrons within a period.)
    let speed = flow_max * (0.72 + 0.28 * share) * runs;
    var dir = field_dir(world);
    if (length(dir) > 0.2) {
        dir = normalize(dir);
    }
    let stream = smoothstep(1.0, 6.0, speed);
    let ws = wind_strength();
    let wdir = g.water[1].zw;
    let across_dir = vec2<f32>(-wdir.y, wdir.x);
    // (Still water drifts with the wind: 1.5 pixels a second in a calm, 4 in a breeze, 12.5 in a storm.)
    let flow = mix(wdir * (1.5 + 11.0 * ws), dir * speed, stream);
    let bend = noise(world / 160.0 + vec2<f32>(t * 0.019, -t * 0.015)) * 6.0;
    var p = world + bend;
    // (Crests across the wind: the ripples squeezed along it, on still water.)
    let squeezed = wdir * dot(p, wdir) * mix(1.0, 1.5, ws) + across_dir * dot(p, across_dir);
    p = mix(squeezed, p, stream);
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
    // Still water by the wind: nearly a mirror in a calm, as before 0.42 in a breeze, choppy in a
    // storm with a fine chop running with the wind on top.
    let amp = select(1.0 + 1.2 * (ws - 0.25), 0.12 + 3.52 * ws, ws < 0.25);
    var chop = vec2<f32>(0.0);
    var caps = 0.0;
    if (ws > 0.5 && stream < 0.99) {
        let sC = 1.0 / 110.0;
        let lvlC = clamp(log2(max(fw * 256.0 * sC, 1e-4)) + 0.3, 0.0, 3.0);
        chop = ripples_at(rot2(world - wdir * t * 22.0, 2.1) * sC, lvlC).xy * (ws - 0.5) * 1.6;
        // (White caps: patches of foam drifting with the wind, coming and going slowly where the
        // noise says, not all at once.)
        let lvlF = clamp(log2(max(fw * 256.0 / 95.0, 1e-4)), 0.0, 3.0);
        let fc = foam_at((world - wdir * t * 14.0) / 95.0 + vec2<f32>(0.31, 0.17), lvlF);
        let gust = smoothstep(0.05, 0.35, noise(world / 140.0 + wdir * t * 0.03 + vec2<f32>(t * 0.02, 0.0)).x);
        caps = smoothstep(0.55, 1.0, ws) * smoothstep(0.62, 0.85, fc) * gust * (1.0 - stream);
    }
    slope = slope * mix(amp, 1.0, stream) + chop * (1.0 - stream);
    if (g.water[0].y > 0.0) {
        slope += rain_rings(world, t, g.water[0].y * 0.6);
    }
    let ff = clamp(log2(max(fw * 256.0 / 170.0, 1e-4)), 0.0, 3.0);
    let fa = mix(foam_at((p - s1) / 170.0 + vec2<f32>(0.21, 0.77), ff), foam_at((p - s0) / 170.0, ff), w0);
    return vec4<f32>(slope, fa, select(stream * smoothstep(12.0, 24.0, speed), -caps, caps > 0.0));
}

// The sea's swell: its slopes at `world` and its height (z), three long waves travelling with the
// wind (the longer the faster, as in deep water), higher the stronger the wind.
fn sea_swell(world: vec2<f32>, t: f32, rough: f32) -> vec3<f32> {
    let wd = g.water[1].zw;
    var s = vec2<f32>(0.0);
    var h = 0.0;
    var lens = array<f32, 3>(230.0, 150.0, 97.0);
    var turns = array<f32, 3>(0.0, 0.35, -0.3);
    var amps = array<f32, 3>(1.0, 0.6, 0.35);
    for (var k = 0; k < 3; k++) {
        let dk = rot2(wd, turns[k]);
        let kk = 6.2831853 / lens[k];
        let c = 2.4 * sqrt(lens[k]);
        let ph = kk * (dot(world, dk) - c * t) + f32(k) * 1.7;
        let a = amps[k] * (0.6 + 0.8 * rough);
        h += a * sin(ph);
        s += dk * a * cos(ph) * kk * 9.0;
    }
    return vec3<f32>(s, h);
}

// Where a wave coming in to the shore is at a distance `d` from the bank at `world`: 0..1 through
// its period (0 its crest arriving), a wave every 4.5 seconds, 2.4 tiles apart, the lines wandering
// a little along the shore.
fn sea_wave(world: vec2<f32>, d: f32, t: f32) -> f32 {
    let wob = noise(world / 90.0 + vec2<f32>(t * 0.05, 0.0)).x * 14.0;
    return fract((d + wob) / 78.0 + t / 4.5);
}

// Material `v`'s water look (`render/ground.rs`, rows 10 to 12 of the table): (foam, reflect, the
// sea: 0 not, 0.5 without surf, 1 with it),
// the shallows' colour and how far the bed shows (pixels), the deep colour and the flow (pixels a
// second).
fn water_look(v: f32) -> array<vec4<f32>, 3> {
    let a = info(v, 10.0);
    let b = info(v, 11.0);
    let c = info(v, 12.0);
    return array<vec4<f32>, 3>(vec4<f32>(a.b, a.a, a.g, 0.0), vec4<f32>(b.rgb, byte8(b.a)), vec4<f32>(c.rgb, byte8(c.a) / 4.0));
}

// The water of material `v` at world point `world` (`fw`: world pixels a screen pixel).
fn water_surface(v: f32, world: vec2<f32>, fw: f32) -> vec4<f32> {
    let t = u._Time.x;
    let look = water_look(v);
    let f4 = field_at4(world);
    let f = f4.xyz;
    // (How much of the field's banks show: none on a coarse field drawn while the detailed one is
    // made, whose banks are up to a texel of 64 px off, then fading in: `Field::detail_from`.)
    let detail = clamp(g.water[0].w - 1.0, 0.0, 1.0);
    let d = select(40.0, mix(40.0, max(f.x, 0.0), detail), field_there());
    let dob = select(40.0, mix(40.0, f.y, detail), field_there());
    var s = water_slope(world, fw, look[2].w, d, f.z, f4.w);
    // The sea: a swell travelling with the wind that fades in the shallows, where the waves coming
    // in to the shore rise from it (lighter crests, a little foam near the bank) and break as surf.
    let sea = look[0].z > 0.25;
    let rough = wind_strength();
    var crest = 0.0;
    var surf = 0.0;
    var swell_h = 0.0;
    if (sea) {
        let sw = sea_swell(world, t, rough);
        let out = smoothstep(20.0, 120.0, d);
        s = vec4<f32>(s.xy * 0.8 + sw.xy * mix(0.25, 1.0, out), s.zw);
        swell_h = sw.z * out;
        if (field_there()) {
            // (Toward the land: down the bank distance's slope.)
            let e = 4.0;
            let gx = field_at(world + vec2<f32>(e, 0.0)).x - field_at(world - vec2<f32>(e, 0.0)).x;
            let gz = field_at(world + vec2<f32>(0.0, e)).x - field_at(world - vec2<f32>(0.0, e)).x;
            let toland = -normalize(vec2<f32>(gx, gz) + vec2<f32>(1e-4));
            let x = sea_wave(world, d, t);
            // (Steep in front, long behind: the crest's face toward the land; in sets of higher and
            // lower waves along the shore.)
            let shape = smoothstep(0.0, 0.16, x) * (1.0 - smoothstep(0.16, 0.8, x));
            let sets = clamp(0.55 + 1.1 * noise(world / 140.0 + vec2<f32>(t * 0.04, -t * 0.03)).y, 0.15, 1.0);
            let near = smoothstep(180.0, 100.0, d) * smoothstep(2.0, 18.0, d) * sets;
            let amp = (0.6 + 0.8 * rough) * near;
            let dshape = (smoothstep(0.0, 0.16, x + 0.02) * (1.0 - smoothstep(0.16, 0.8, x + 0.02)) - shape) / 0.02;
            s = vec4<f32>(s.xy - toland * dshape * amp * 0.09, s.zw);
            crest = shape * near;
            if (look[0].z > 0.75) {
                // The surf: the crest breaks in the last tiles into a band of white water, the foam
                // it leaves behind fading over seconds.
                let breaking = smoothstep(90.0, 28.0, d) * (0.8 + 0.6 * rough);
                let behind = exp(-max(x - 0.08, 0.0) * 4.5) * step(0.06, x);
                let lace = foam_at((world + vec2<f32>(t * 3.0, t * 1.0)) / 60.0, 0.0);
                surf = clamp((smoothstep(0.0, 0.06, x) * (1.0 - smoothstep(0.06, 0.3, x)) * 1.4 + behind * 0.6) * breaking * max(sets, 0.5) * smoothstep(0.25, 0.6, lace + 0.2), 0.0, 1.0) * detail;
            }
        }
    }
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
    var body0 = mix(shallow, look[2].rgb, deep);
    if (sea) {
        // (Deeper and bluer far out, the bed long gone; lighter on the swell's and the waves' crests.)
        body0 = mix(body0, look[2].rgb * vec3<f32>(0.55, 0.7, 0.95), smoothstep(110.0, 220.0, d));
        body0 = body0 * (1.0 + swell_h * 0.06) + vec3<f32>(0.06, 0.15, 0.13) * crest;
    }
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
    if (g.water[0].x > 0.5 && g.water[0].x < 1.5 && !sunk) {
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
    foam += max(s.w, 0.0) * smoothstep(0.8, 0.97, s.z) * 0.25;
    foam = clamp(foam, 0.0, 1.0) * look[0].x * detail;
    // (A strong wind's white caps on still water.)
    foam = max(foam, -min(s.w, 0.0) * 0.9);
    if (sea) {
        foam = max(foam, crest * smoothstep(70.0, 30.0, d) * smoothstep(0.5, 0.85, s.z + 0.15) * 0.6 * detail);
    }
    // (By night and at dusk the water is lifted a little: a pond still reads as water under the
    // light map.)
    let lift = 1.0 + g.water[4].y;
    var col = mix(body * lift, refl * lift, rk) + g.key_color.rgb * glint * 1.5;
    col = mix(col, vec3<f32>(0.80, 0.86, 0.85) * mix(1.0 / dark, 1.0, 0.85) * lift, foam * 0.85);
    // (The surf's white water isn't lifted at night: it is no brighter than the sand beside it.)
    col = mix(col, vec3<f32>(0.82, 0.88, 0.87) * mix(1.0 / dark, 1.0, 0.85), surf * 0.85);
    if (sea && field_there()) {
        // A haze where the sea meets the map's edge (the horizon's colour).
        let size = g.water[1].xy * g.water[0].z;
        let e = min(min(world.x, world.y), min(size.x - world.x, size.y - world.y));
        col = mix(col, g.water[3].rgb * lift, (1.0 - smoothstep(0.0, 200.0, e)) * 0.55);
    }
    return vec4<f32>(col, 1.0);
}

// The ground beside a sea with surf: wet and darker near the water, a film of water running up
// fast as each wave arrives and drawing back slowly (further in a stronger wind), foam at its front.
fn sea_shore(col: vec4<f32>, world: vec2<f32>) -> vec4<f32> {
    let f = field_at(world);
    if (f.x < 0.5 - FIELD_BELOW || f.x > 0.5) {
        return col;
    }
    let k = field_kind(world).x;
    if (k < 0.5 || info(k, 10.0).g < 0.75) {
        return col;
    }
    let t = u._Time.x;
    let land = -f.x;
    let x = sea_wave(world, 0.0, t);
    let up = select(smoothstep(0.0, 0.25, x), 1.0 - smoothstep(0.25, 1.0, x), x > 0.25);
    let reach = (6.0 + 9.0 * max(wind_strength(), 0.3)) * up;
    var c = col.rgb;
    let wet = 1.0 - smoothstep(0.0, 15.0, land);
    c = c * mix(1.0, 0.62, wet);
    let film = 1.0 - smoothstep(reach - 1.5, reach, land);
    let front = (1.0 - smoothstep(0.0, 1.5, abs(land - reach + 0.8))) * step(1.0, reach);
    let lace = foam_at((world + vec2<f32>(t * 2.0, 0.0)) / 60.0, 0.0);
    c = mix(c, c * 0.8 + g.water[3].rgb * 0.25, film * 0.7);
    c = mix(c, vec3<f32>(0.85, 0.9, 0.9), front * smoothstep(0.3, 0.6, lace) * 0.85);
    return vec4<f32>(c, col.a);
}

// Material `v`'s surface at `world` (its texture with its shore, or the water's): what the ground
// draws of it (`ground_at`).
fn surface(v: f32, world: vec2<f32>, fw: f32, d: f32) -> vec4<f32> {
    if (info(v, 10.0).r > 0.0) {
        return water_surface(v, world, fw);
    }
    let c = shore(v, texel(v, world, fw), d);
    // (Beside a sea with surf: the shore it runs up; only on maps that have one.)
    if (g.water[5].w > 0.5 && field_there()) {
        return sea_shore(c, world);
    }
    return c;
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
    // Lava down a chasm (`render/chasm.rs`) glows after the light map, more at night: its walls
    // toward their foot (`extra.w`: minus the floor's kind, `tint.a` the depth), its floor.
    let night = 1.0 - clamp(max(max(g.ambient.r, g.ambient.g), g.ambient.b), 0.0, 1.0);
    if ((i.extra.w < -0.5 || i.tint.w < -0.5) && chasm_past_edge(i.world)) {
        discard;
    }
    if (i.extra.w < -0.5) {
        let f = clamp(-i.world.y / max(abs(i.tint.a), 1.0), 0.0, 1.0);
        return vec4<f32>(vec3<f32>(1.0, 0.38, 0.1) * pow(f, 2.5) * (0.15 + 0.85 * night), 0.0);
    }
    if (i.tint.w < -0.5) {
        if (chasm_share(i.world.xz - i.extra.xy, i.tint.x) < 0.02) {
            discard;
        }
        let nz = noise(i.world.xz / 30.0 + vec2<f32>(g.time.x * 0.1, 0.0)).x;
        return vec4<f32>(vec3<f32>(1.0, 0.45, 0.12) * (0.55 + nz) * (0.1 + 0.6 * night), 0.0);
    }
    // (No streaks over a chasm's hole: the water there is down on its floor.)
    if (i.tint.w > 1.5 && chasm_mask(i.world.xz - i.extra.xy) > 0.5) {
        discard;
    }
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
    use crate::map::Map;

    fn kinds(water: &[u8], deck: &[u8]) -> Kinds {
        let mut k = Kinds { water: [false; 256], deck: [false; 256], bed: [0; 256], surf: [false; 256] };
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

    fn decor(m: &mut Map, x: i32, y: i32) {
        m.decor.push(crate::decor::Decor { def: 0, x, y, flip: false, state: 0, layer: Default::default(), angle: 0 });
    }

    #[test]
    fn what_stands_on_a_deck_is_not_in_the_water() {
        use crate::defs::{PropDef, WalkOn};
        let mut db = crate::defs::Database::default();
        db.props.push(PropDef { hitbox: [256.0, 96.0], walk_on: Some(WalkOn { height: 24.0, ..Default::default() }), ..PropDef::fresh("hull") });
        db.props.push(PropDef { hitbox: [16.0, 16.0], ..PropDef::fresh("barrel") });
        db.reindex();
        let mut m = map_of(64, 64);
        m.decor_defs = vec!["hull".into(), "barrel".into()];
        // The hull (its footprint 72..328 x 160..256), a barrel on its deck, one in the water beside it.
        decor(&mut m, 200, 256);
        for (x, y) in [(150, 220), (400, 220)] {
            m.decor.push(crate::decor::Decor { def: 1, x, y, flip: false, state: 0, layer: Default::default(), angle: 0 });
        }
        assert_eq!(decor_of(&m, &db), vec![(400, 220)], "the barrel in the water, not the hull nor the one on its deck");
        // (Without anything walked on, every decoration stands where it is.)
        assert_eq!(decor_of(&m, &crate::defs::Database::default()).len(), 3);
    }

    /// The field of `m` at `f` cells a texel.
    fn made(m: &Map, k: &Kinds, f: u32) -> Option<Made> {
        build(&Inputs::of(m, &crate::defs::Database::default(), k, 8192), f).expect("it fits")
    }

    /// The field made over the whole map as one texture, a texel by a texel (as before: the
    /// field made by blocks must hold the same numbers).
    fn dense(map: &Map, kinds: &Kinds, f: u32) -> Option<Vec<[u8; 8]>> {
        let g = &map.ground;
        let (gw, gh) = g.size();
        if gw == 0 || gh == 0 {
            return None;
        }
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
        // The bodies of water and their widest places, then the ways they run (`flow_ways`, on a
        // grid of every block: what it makes there is what the blocks' grid must make too).
        assert!(!kinds.surf.iter().any(|s| *s), "(the shore of a sea with surf isn't made here)");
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
                    if wet[j] && comp[j] == u32::MAX {
                        comp[j] = id;
                        queue.push_back(j);
                    }
                }
            }
            widest.push(best);
        }
        let (bw, bh) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
        let grid = Grid::new(w, h, bw, bh, &vec![true; bw * bh]);
        let at_grid = |i: usize| grid.idx((i % w) as i64, (i / w) as i64).expect("in the grid");
        let gn = grid.len();
        let (mut gcomp, mut ghalf, mut gt) = (vec![u32::MAX; gn], vec![0.0f32; gn], vec![Vec2::ZERO; gn]);
        for i in 0..n {
            let g = at_grid(i);
            (gcomp[g], ghalf[g], gt[g]) = (comp[i], half[i], t[i]);
        }
        let gwidest: Vec<(f32, usize)> = widest.iter().map(|&(b, i)| (b, at_grid(i))).collect();
        let order: Vec<usize> = (0..n).map(at_grid).collect();
        let gruns = flow_ways(&grid, &order, &gcomp, &gwidest, &ghalf, &mut gt, px, &map.water_ways);
        let mut runs = vec![0.0f32; n];
        for i in 0..n {
            let g = at_grid(i);
            (t[i], runs[i]) = (gt[g], gruns[g]);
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
            bytes[l + 3] = (runs[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            bytes[r] = (t[i].x * 127.0 + 128.0).round() as u8;
            bytes[r + 1] = (t[i].y * 127.0 + 128.0).round() as u8;
            bytes[r + 2] = mat[i];
            let own = kinds.bed[mat[i] as usize];
            bytes[r + 3] = if own != 0 { own } else { bed[i] };
        }
        Some((0..n).map(|i| {
            let (x, y) = (i % w, i / w);
            let (l, r) = ((y * 2 * w + x) * 4, (y * 2 * w + w + x) * 4);
            [bytes[l], bytes[l + 1], bytes[l + 2], bytes[l + 3], bytes[r], bytes[r + 1], bytes[r + 2], bytes[r + 3]]
        }).collect())
    }

    /// No water: no field. A stream across a meadow: its distance to the bank grows to its middle,
    /// its direction runs along it (one way all along), it runs fastest in its middle, and its bed
    /// is the meadow beside it.
    #[test]
    fn a_stream_runs_along_its_course() {
        let mut m = map_of(20, 12);
        assert!(made(&m, &kinds(&[2], &[]), 1).is_none());
        // Water from x 0 to 640, y 160 .. 224 (two tiles wide).
        m.ground.paint_rect((0.0, 160.0), (639.0, 223.0), 2);
        let f = made(&m, &kinds(&[2], &[]), 1).expect("a field");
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

    /// The ways the water runs (0.42, the maintainer's decisions of 2026-12-18): closed water is
    /// still (a round pond of a flowing material doesn't circulate), a brook crossing the map runs
    /// one way all along toward its south or east edge, the way set on it turns it (or stills it), a
    /// brook into a pond runs into the pond and the pond stays still.
    #[test]
    fn closed_water_is_still_and_a_way_set_is_honoured() {
        use crate::map::{WaterFlow, WaterWay};
        let k = kinds(&[2], &[]);
        // A round pond in the middle of the map: still everywhere.
        let mut m = map_of(30, 30);
        m.ground.paint_circle((480.0, 480.0), 200.0, 2);
        let f = made(&m, &k, 1).expect("a field");
        let wet: Vec<(usize, usize)> = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).filter(|&(x, y)| f.wet(x as i64, y as i64)).collect();
        assert!(wet.len() > 1000);
        assert!(wet.iter().all(|&(x, y)| f.runs(x, y) == 0.0), "a closed pond is still");
        // A narrow pond (a canal closed at both ends) is still too, however narrow.
        let mut m = map_of(40, 20);
        m.ground.paint_rect((100.0, 300.0), (1100.0, 340.0), 2);
        let f = made(&m, &k, 1).expect("a field");
        assert!((15..135).all(|x| f.runs(x, 40) == 0.0), "a closed canal is still");
        // A brook from the north edge to the south edge (two tiles wide): it runs, one way all along,
        // south by default.
        let mut m = map_of(20, 40);
        m.ground.paint_rect((300.0, 0.0), (363.0, 1279.0), 2);
        let downs = |f: &Made| -> Vec<f32> {
            (10..150).step_by(7).map(|y| {
                assert!(f.runs(42, y) > 0.5, "the brook runs at {y}: {}", f.runs(42, y));
                let (d, ..) = f.dir(42, y);
                assert!(d.y.abs() > 0.9, "along the brook at {y}: {d}");
                d.y.signum()
            }).collect()
        };
        let f = made(&m, &k, 1).expect("a field");
        assert!(downs(&f).iter().all(|s| *s > 0.0), "south by default");
        // The way set on it: north (a point in the brook, 0 degrees), then south again, then still.
        m.water_ways = vec![WaterWay { at: (10.5, 20.0), way: WaterFlow::Toward(0.0) }];
        let f = made(&m, &k, 1).expect("a field");
        assert!(downs(&f).iter().all(|s| *s < 0.0), "north as set");
        m.water_ways = vec![WaterWay { at: (10.0, 3.0), way: WaterFlow::Toward(170.0) }];
        let f = made(&m, &k, 1).expect("a field");
        assert!(downs(&f).iter().all(|s| *s > 0.0), "south as set");
        m.water_ways = vec![WaterWay { at: (10.0, 30.0), way: WaterFlow::Still }];
        let f = made(&m, &k, 1).expect("a field");
        assert!((0..160).all(|y| f.runs(42, y) == 0.0), "still as set");
        // A point a little off the water (within a tile) still names it; one far off names nothing.
        m.water_ways = vec![WaterWay { at: (8.5, 20.0), way: WaterFlow::Toward(0.0) }];
        assert!(downs(&made(&m, &k, 1).expect("a field")).iter().all(|s| *s < 0.0), "a point beside the brook");
        m.water_ways = vec![WaterWay { at: (2.0, 20.0), way: WaterFlow::Toward(0.0) }];
        assert!(downs(&made(&m, &k, 1).expect("a field")).iter().all(|s| *s > 0.0), "a point far off: as without");
        // A brook from the north edge into a pond: it runs south into the pond, the pond is still.
        let mut m = map_of(30, 40);
        m.ground.paint_rect((460.0, 0.0), (500.0, 700.0), 2);
        m.ground.paint_circle((480.0, 900.0), 260.0, 2);
        let f = made(&m, &k, 1).expect("a field");
        for y in (5..60).step_by(5) {
            let (d, ..) = f.dir(60, y);
            assert!(f.runs(60, y) > 0.5 && d.y > 0.9, "into the pond at {y}: {} {d}", f.runs(60, y));
        }
        assert_eq!(f.runs(60, 112), 0.0, "the pond's middle is still");
    }

    /// The ground beside a sea with surf knows the sea's material (its shader runs the surf up it);
    /// beside other water it doesn't.
    #[test]
    fn the_shore_of_a_sea_with_surf_knows_it() {
        let mut m = map_of(20, 20);
        m.ground.paint_rect((0.0, 320.0), (639.0, 639.0), 2);
        m.ground.paint_rect((0.0, 0.0), (100.0, 100.0), 3);
        let mut k = kinds(&[2, 3], &[]);
        k.surf[2] = true;
        let f = made(&m, &k, 1).expect("a field");
        // Two texels up the bank from the sea: its material; a pond's bank: none.
        assert_eq!(f.dir(40, 38).1, 2);
        assert!(f.at(40, 38).0 < 0.0);
        assert_eq!(f.dir(14, 15).1, 0);
        assert!(f.surf);
    }

    /// A pier's deck over the water counts as water going on under it; a deck alone on dry land
    /// doesn't. A decoration standing in the water parts it (the distance to it is short there).
    #[test]
    fn decks_over_water_and_what_stands_in_it() {
        let mut m = map_of(20, 20);
        m.ground.paint_rect((0.0, 320.0), (639.0, 639.0), 2);
        m.ground.paint_rect((300.0, 240.0), (339.0, 400.0), 3);
        m.ground.paint_rect((40.0, 40.0), (79.0, 79.0), 3);
        decor(&mut m, 500, 500);
        let f = made(&m, &kinds(&[2], &[3]), 1).expect("a field");
        let (under, ..) = f.at(40, 42);
        assert!(under > 0.0, "the deck's cells over the water: {under}");
        let (lone, ..) = f.at(7, 7);
        assert!(lone < 0.0, "a deck on dry land: {lone}");
        let (bank, standing, _) = f.at(62, 62);
        assert!(bank > 50.0 && standing < 8.0, "{bank} {standing}");
    }

    /// Maps with water of every shape: ponds, a stream through the edge, a pier, a lake larger than
    /// the distances a byte keeps, water at every edge, islands, a deck reaching onto the land,
    /// decorations in and beside it; their sizes no multiple of a block.
    fn shapes() -> Vec<(Map, Kinds)> {
        let k = kinds(&[2, 4], &[3]);
        let mut out = Vec::new();
        let mut m = map_of(37, 29);
        m.ground.paint_rect((40.0, 40.0), (300.0, 200.0), 2);
        m.ground.paint_rect((0.0, 500.0), (1183.0, 560.0), 4);
        m.ground.paint_rect((600.0, 0.0), (640.0, 927.0), 2);
        m.ground.paint_rect((620.0, 480.0), (700.0, 600.0), 3);
        m.ground.paint_rect((700.0, 560.0), (900.0, 590.0), 3);
        m.ground.paint_rect((100.0, 100.0), (130.0, 120.0), 1);
        for (x, y) in [(150, 150), (620, 300), (1000, 530), (603, 700), (5, 5)] {
            decor(&mut m, x, y);
        }
        out.push((m, k.clone()));
        // A lake wider than 480 pixels with an island, a brook into it, water at the corner.
        let mut m = map_of(70, 45);
        m.ground.paint_rect((200.0, 200.0), (1500.0, 1300.0), 2);
        m.ground.paint_rect((700.0, 600.0), (800.0, 700.0), 1);
        m.ground.paint_rect((1500.0, 700.0), (2239.0, 740.0), 2);
        m.ground.paint_rect((2100.0, 1300.0), (2239.0, 1439.0), 4);
        for i in 0..40 {
            decor(&mut m, 210 + i * 33, 220 + (i * 71) % 1000);
        }
        out.push((m, k.clone()));
        // Water everywhere but a few cells.
        let mut m = map_of(20, 17);
        m.ground.fill(2);
        m.ground.paint_rect((300.0, 300.0), (330.0, 310.0), 1);
        out.push((m, k));
        out
    }

    /// The field made by blocks holds the numbers of one made over the whole map, at a texel a cell
    /// and coarser, and its pages show each block's neighbours round it (the filtering at a block's
    /// edge reads what the whole map's texture would): on made-up maps and the example's own.
    #[test]
    fn the_field_by_blocks_is_the_whole_maps() {
        let mut cases = shapes();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).expect("the example loads");
        for name in ["harbour", "village", "forest", "gull_isle", "wayside", "mine_depths", "ship_deck"] {
            let m = crate::map::io::load(&root.join(format!("maps/{name}.map"))).expect("the map loads");
            let mut k = kinds(&[], &[]);
            for (i, id) in m.materials.iter().enumerate() {
                if let Some(d) = project.db.material(id) {
                    k.water[i + 1] = d.water.is_some();
                    k.deck[i + 1] = d.lies_over;
                }
            }
            cases.push((m, k));
        }
        for (m, k) in &cases {
            for f in [1, 2, 3] {
                let want = dense(m, k, f).expect("water");
                let mut got = made(m, k, f).expect("water");
                assert_eq!(got.w * got.h, want.len());
                for y in 0..got.h {
                    for x in 0..got.w {
                        assert_eq!(got.texel(x, y), want[y * got.w + x], "{} at {f} cells a texel: texel {x},{y}", m.name);
                    }
                }
                for by in 0..got.bh {
                    for bx in 0..got.bw {
                        if got.page[by * got.bw + bx] != 0 {
                            assert!(!got.border(bx, by), "{}: block {bx},{by}'s page shows its neighbours", m.name);
                        }
                    }
                }
                // (The shared page is all dry.)
                let p0 = got.page_bytes(0).2;
                assert!(p0.chunks(4).enumerate().all(|(i, t)| t == if i % (2 * PAGE) < PAGE { &DRY[..4] } else { &DRY[4..] }));
            }
        }
    }

    /// Decorations come, go and move in the water and beside it: the field mended round them is
    /// the field made anew, byte for byte (its pages too); what didn't move in the water changes
    /// nothing.
    #[test]
    fn mending_is_making_anew() {
        for (mut m, k) in shapes() {
            let mut field = made(&m, &k, 1).expect("water");
            // Beside the water: nothing.
            decor(&mut m, 1, 1);
            if !field.wet(0, 0) {
                assert_eq!(field.restand(&decor_of(&m, &crate::defs::Database::default())), Some(Vec::new()), "{}", m.name);
            }
            let steps: [&dyn Fn(&mut Map); 4] = [
                &|m| {
                    decor(m, 160, 170);
                    decor(m, 1210, 1000);
                    decor(m, 700, 10);
                    decor(m, 2200, 1350);
                },
                &|m| {
                    m.decor.remove(0);
                },
                &|m| {
                    if let Some(d) = m.decor.last_mut() {
                        d.x += 40;
                    }
                },
                &|m| m.decor.clear(),
            ];
            for step in steps {
                step(&mut m);
                let pages = field.restand(&decor_of(&m, &crate::defs::Database::default())).expect("mended");
                let fresh = made(&m, &k, 1).expect("water");
                assert!(field.bytes == fresh.bytes, "{}: mended as made anew", m.name);
                assert_eq!(field.standing, fresh.standing);
                assert!(pages.iter().all(|p| *p != 0));
            }
        }
    }

    /// A field made to be mended at `f` cells a texel (`spare`: with room for more pages).
    fn to_mend(m: &Map, k: &Kinds, f: u32, spare: bool) -> Made {
        let inp = Inputs::of(m, &crate::defs::Database::default(), k, 8192);
        let mut made = build_with(&inp, f, spare).expect("it fits").expect("water");
        made.inputs = Some(Box::new(inp));
        made
    }

    /// `got` holds what a field made anew of `m` holds: every texel, the water, what stands in it,
    /// which blocks share the dry page; its pages show their neighbours round them, the dry page is
    /// dry.
    fn as_made_anew(got: &Made, m: &Map, k: &Kinds, what: &str) {
        let want = build(&Inputs::of(m, &crate::defs::Database::default(), k, 8192), got.f).expect("it fits").expect("water");
        assert_eq!((got.w, got.h, got.bw, got.bh), (want.w, want.h, want.bw, want.bh), "{what}");
        for y in 0..got.h {
            for x in 0..got.w {
                assert_eq!(got.texel(x, y), want.texel(x, y), "{what}: texel {x},{y}");
                assert_eq!(got.wet(x as i64, y as i64), want.wet(x as i64, y as i64), "{what}: water at {x},{y}");
            }
        }
        assert_eq!(got.standing, want.standing, "{what}: what stands in the water");
        assert_eq!(got.core, want.core, "{what}: the blocks with water");
        let mut pages = got.clone();
        for by in 0..got.bh {
            for bx in 0..got.bw {
                let b = by * got.bw + bx;
                assert_eq!(got.page[b] == 0, want.page[b] == 0, "{what}: block {bx},{by}'s page");
                if got.page[b] != 0 {
                    assert!(!pages.border(bx, by), "{what}: block {bx},{by}'s page shows its neighbours");
                }
            }
        }
        let p0 = got.page_bytes(0).2;
        assert!(p0.chunks(4).enumerate().all(|(i, t)| t == if i % (2 * PAGE) < PAGE { &DRY[..4] } else { &DRY[4..] }), "{what}: the dry page");
    }

    /// Mends `field` for what changed of `m`'s ground and decorations; checks that the pages and the
    /// table it says changed are all that changed of its texture. False when it couldn't be mended
    /// (it is made anew then, with room for more pages).
    fn regrid_checked(field: &mut Made, m: &Map, what: &str) -> Option<Mended> {
        let before = field.bytes.clone();
        let (changes, edit) = m.ground.changes_since(field.ground().expect("its ground")).expect("a copy");
        let Some(out) = field.regrid(changes, edit, &decor_of(m, &crate::defs::Database::default())) else {
            let inp = field.take_inputs().expect("what it was made of");
            assert_eq!(*inp.ground, m.ground, "{what}: the changes are in what it was made of");
            *field = build_to_mend(inp).expect("water");
            return None;
        };
        let (tw, bh) = (field.tex_w, field.bh);
        let table = |b: &[u8]| (0..bh).flat_map(|y| b[y * tw * 4..y * tw * 4 + field.bw * 4].to_vec()).collect::<Vec<u8>>();
        assert_eq!(table(&before) != table(&field.bytes), out.table, "{what}: the table changed as it says");
        for p in 1..field.capacity() as u32 {
            let (ox, oy) = field.page_at(p);
            let differs = (oy..oy + PAGE).any(|y| before[(y * tw + ox) * 4..(y * tw + ox + 2 * PAGE) * 4] != field.bytes[(y * tw + ox) * 4..(y * tw + ox + 2 * PAGE) * 4]);
            assert!(!differs || out.pages.contains(&p), "{what}: page {p} changed and wasn't said");
        }
        Some(out)
    }

    /// The ground painted a stroke at a time (water at a bank, ground into the water, a new pond, a
    /// deck, a stroke across chunks, a lake let go of, a stroke far from any water, strokes undone,
    /// decorations moved with a stroke): the field mended block by block holds what a field made
    /// anew holds, a texel for a texel, at a texel a cell and coarser, with room for more pages and
    /// without (then it is made anew when its texture is full); the card is sent every page that
    /// changed. A stroke that reaches no water nor its ring makes nothing again.
    /// A named stroke: it paints a map and gives what undoes it.
    type Stroke = (&'static str, Box<dyn Fn(&mut Map) -> Vec<(i32, i32, u8)>>);

    #[test]
    fn regrid_is_making_anew() {
        let strokes: Vec<Stroke> = vec![
            ("water at a bank", Box::new(|m: &mut Map| m.ground.paint_circle((300.0, 120.0), 24.0, 2))),
            ("ground into the water", Box::new(|m: &mut Map| m.ground.paint_circle((150.0, 100.0), 30.0, 1))),
            ("a new pond", Box::new(|m: &mut Map| m.ground.paint_rect((800.0, 100.0), (900.0, 160.0), 2))),
            ("a deck", Box::new(|m: &mut Map| m.ground.paint_rect((640.0, 300.0), (700.0, 330.0), 3))),
            ("across chunks", Box::new(|m: &mut Map| m.ground.paint_line((900.0, 530.0), (1150.0, 540.0), 30.0, 1))),
            ("a lake let go of", Box::new(|m: &mut Map| m.ground.paint_rect((200.0, 200.0), (1500.0, 1300.0), 1))),
            ("water joining two", Box::new(|m: &mut Map| m.ground.paint_line((300.0, 120.0), (620.0, 120.0), 20.0, 4))),
        ];
        let mut remade = 0;
        for (n, (base, k)) in shapes().into_iter().enumerate() {
            for (f, spare) in [(1, true), (1, false), (2, true)] {
                let mut m = base.clone();
                let mut field = to_mend(&m, &k, f, spare);
                let mut undo = Vec::new();
                for (name, stroke) in &strokes {
                    let what = format!("{} at {f}, spare {spare}: {name}", m.name);
                    let old = stroke(&mut m);
                    undo.push(old);
                    if regrid_checked(&mut field, &m, &what).is_none() {
                        remade += 1;
                    }
                    as_made_anew(&field, &m, &k, &what);
                }
                // A decoration in the water moves with a stroke beside it.
                decor(&mut m, 620, 300);
                m.decor[0].x += 24;
                m.ground.paint_circle((600.0, 260.0), 12.0, 1);
                regrid_checked(&mut field, &m, "decorations and a stroke");
                as_made_anew(&field, &m, &k, &format!("{} at {f}: decorations and a stroke", m.name));
                // Undone, stroke by stroke (the cells set back as the editor's undo sets them).
                while let Some(old) = undo.pop() {
                    for (x, y, v) in old {
                        m.ground.set(x, y, v);
                    }
                    let what = format!("{} at {f}, spare {spare}: undone to {}", m.name, undo.len());
                    regrid_checked(&mut field, &m, &what);
                    as_made_anew(&field, &m, &k, &what);
                }
                if n == 0 && f == 1 {
                    // Far from the water and its ring: nothing made again, nothing sent.
                    let far = m.ground.paint_circle((1000.0, 120.0), 16.0, 5);
                    assert!(!far.is_empty());
                    let out = regrid_checked(&mut field, &m, "far").expect("mended");
                    assert_eq!((out.blocks, out.pages.len(), out.table), (0, 0, false), "a stroke far from the water");
                    as_made_anew(&field, &m, &k, "far");
                }
            }
        }
        assert!(remade > 0, "a full texture was made anew at least once");
        // Strokes anywhere, of any value (water, ground, deck, none), some with a decoration placed.
        let mut seed = 7u64;
        let mut next = move |n: u32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) % n as u64) as u32
        };
        for (base, k) in shapes() {
            for (f, spare) in [(1, true), (3, false)] {
                let mut m = base.clone();
                let mut field = to_mend(&m, &k, f, spare);
                let (w, h) = (m.width * 32, m.height * 32);
                for step in 0..30 {
                    let (x, y) = (next(w) as f32, next(h) as f32);
                    let v = [0, 1, 2, 3, 4, 5][next(6) as usize];
                    match next(3) {
                        0 => m.ground.paint_circle((x, y), 8.0 + next(120) as f32, v),
                        1 => m.ground.paint_rect((x, y), (x + next(400) as f32, y + next(60) as f32), v),
                        _ => m.ground.paint_line((x, y), (next(w) as f32, next(h) as f32), 8.0 + next(40) as f32, v),
                    };
                    if next(4) == 0 {
                        decor(&mut m, next(w) as i32, next(h) as i32);
                    }
                    let what = format!("{} at {f}: random stroke {step}", m.name);
                    if build(&Inputs::of(&m, &crate::defs::Database::default(), &k, 8192), f).expect("it fits").is_none() {
                        // (No water left: the renderer draws none and makes the next field anew.)
                        let (changes, edit) = m.ground.changes_since(field.ground().expect("its ground")).expect("a copy");
                        assert!(field.regrid(changes, edit, &decor_of(&m, &crate::defs::Database::default())).is_none_or(|o| o.dry), "{what}: no water left");
                        m.ground.paint_rect((40.0, 40.0), (100.0, 100.0), 2);
                        field = to_mend(&m, &k, f, spare);
                        continue;
                    }
                    regrid_checked(&mut field, &m, &what);
                    as_made_anew(&field, &m, &k, &what);
                }
            }
        }
    }

    /// A field whose texture would be larger than the device takes is made coarser.
    #[test]
    fn a_field_too_large_is_made_coarser() {
        let (m, k) = shapes().swap_remove(1);
        let mut inp = Inputs::of(&m, &crate::defs::Database::default(), &k, 8192);
        let fine = build(&inp, 1).expect("fits").expect("water");
        // (A side whose square holds less than the fine field's texture: no layout of its pages fits.)
        inp.side = ((fine.tex_w * fine.tex_h) as f64).sqrt() as u32 - 1;
        assert!(build(&inp, 1).is_err());
        let coarser = build_fitting(&inp, 1).expect("water");
        assert!(coarser.f >= 2 && coarser.tex_w <= inp.side as usize && coarser.tex_h <= inp.side as usize, "{} {}x{}", coarser.f, coarser.tex_w, coarser.tex_h);
    }

    /// The sizes of the example's fields (`cargo test -p rustpg-engine --lib field_sizes -- --ignored
    /// --nocapture`): texels, pages, the texture's bytes, the time to make each.
    #[test]
    #[ignore]
    fn field_sizes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).expect("the example loads");
        let mut names: Vec<_> = std::fs::read_dir(root.join("maps")).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort();
        for p in names {
            let m = crate::map::io::load(&p).unwrap();
            let mut k = kinds(&[], &[]);
            for (i, id) in m.materials.iter().enumerate() {
                if let Some(d) = project.db.material(id) {
                    k.water[i + 1] = d.water.is_some();
                    k.deck[i + 1] = d.lies_over;
                }
            }
            if !k.water.iter().any(|w| *w) {
                continue;
            }
            let inp = Inputs::of(&m, &crate::defs::Database::default(), &k, 8192);
            let t = std::time::Instant::now();
            let f = build_fitting(&inp, 1);
            let took = t.elapsed();
            let (gw, gh) = m.ground.size();
            let old = gw.max(gh).div_ceil(1024).max(1);
            let old_bytes = (gw.div_ceil(old) * gh.div_ceil(old) * 8) as usize;
            match f {
                Some(f) => println!("{}: cells {gw}x{gh} f={} pages={} texture {}x{} = {:.2} MB (before: {:.2} MB at f={old}) made in {:.0} ms", m.name, f.f, f.pages(), f.tex_w, f.tex_h, f.size() as f64 / 1048576.0, old_bytes as f64 / 1048576.0, took.as_secs_f64() * 1000.0),
                None => println!("{}: none", m.name),
            }
            if let Some(c) = coarse(gw, gh) {
                let t = std::time::Instant::now();
                let f = build_fitting(&inp, c).unwrap();
                println!("  coarse f={} {:.2} MB in {:.0} ms", f.f, f.size() as f64 / 1048576.0, t.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
}

