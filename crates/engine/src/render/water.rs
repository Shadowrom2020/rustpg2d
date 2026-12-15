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
/// shore is a smooth line between the texels.
const BELOW: f32 = 16.0;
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
/// renderer added): whether it is water, whether it lies over the water (a deck), and the cell value
/// of the bed its water look names (0: the nearest ground at the bank).
#[derive(Clone)]
pub struct Kinds {
    pub water: [bool; 256],
    pub deck: [bool; 256],
    pub bed: [u8; 256],
}

/// What a map's field is made of, for any thread: its ground, where its decorations stand (world
/// pixels), the kinds of its cell values, the largest texture side the device takes.
#[derive(Clone)]
pub struct Inputs {
    pub ground: std::sync::Arc<Ground>,
    pub decor: Vec<(i32, i32)>,
    pub kinds: Kinds,
    pub side: u32,
}

impl Inputs {
    /// Those of `map` (`side`: the device's largest texture side).
    pub fn of(map: &crate::map::Map, kinds: &Kinds, side: u32) -> Inputs {
        Inputs { ground: std::sync::Arc::new(map.ground.clone()), decor: decor_of(map), kinds: kinds.clone(), side }
    }
}

/// Where the decorations of `map` stand (world pixels).
pub fn decor_of(map: &crate::map::Map) -> Vec<(i32, i32)> {
    map.decor.iter().map(|d| (d.x, d.y)).collect()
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
}

impl Made {
    /// About what it holds in memory (bytes; `RUSTPG_PERF`'s memory lines).
    pub fn bytes(&self) -> usize {
        self.bytes.len() + self.page.len() * 4 + self.wet_of.len() * 4 + self.wet.len() * std::mem::size_of::<[u16; BLOCK]>() + self.standing.len() * 8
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

/// The water field of `inp`'s ground ([`Made`]) at `f` cells a texel, None without water; Err when
/// its texture would be larger than [`FIELD_BYTES`] or the device's largest side. Decorations
/// standing in the water part it (foam round them, the flow goes past). Made by blocks: only the
/// blocks with water or a deck and the ring round them, every number as one made over the whole map
/// (a texel's distances reach no further than the ring, or are the same beyond it as a byte keeps
/// them; the walks through the water go in the map's order).
pub fn build(inp: &Inputs, f: u32) -> Result<Option<Made>, TooLarge> {
    let (g, kinds) = (&*inp.ground, &inp.kinds);
    let (gw, gh) = g.size();
    if gw == 0 || gh == 0 {
        return Ok(None);
    }
    let f = f.max(1);
    let (w, h) = (gw.div_ceil(f) as usize, gh.div_ceil(f) as usize);
    let px = (CELL * f) as f32;
    let (bw, bh) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
    let counts = |v: u8| kinds.water[v as usize] || kinds.deck[v as usize];
    // The blocks with water or a deck: the ground's chunks of one value that is neither are passed by.
    let sx: Vec<u32> = (0..w).map(|t| sample(t, f, gw)).collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let (cw, _) = g.chunks_size();
    for c in 0..cw as usize {
        let (lo, hi) = (c as u32 * CHUNK_CELLS, (c as u32 + 1) * CHUNK_CELLS);
        let a = sx.partition_point(|&x| x < lo);
        let b = sx.partition_point(|&x| x < hi);
        spans.push((a, b));
    }
    // (Four bands of block rows side by side.)
    let band = bh.div_ceil(4).max(1);
    let mut wanted = vec![false; bw * bh];
    std::thread::scope(|s| {
        for (k, part) in wanted.chunks_mut(band * bw).enumerate() {
            let (sx, spans) = (&sx, &spans);
            s.spawn(move || {
                for ty in k * band * BLOCK..((k + 1) * band * BLOCK).min(h) {
                    let cy = sample(ty, f, gh);
                    for (c, &(a, b)) in spans.iter().enumerate() {
                        if a >= b {
                            continue;
                        }
                        match g.chunk(c as u32, cy / CHUNK_CELLS) {
                            Some(GroundChunk::Fill(v)) if !counts(*v) => continue,
                            None => continue,
                            _ => {}
                        }
                        for (tx, &x) in sx.iter().enumerate().take(b).skip(a) {
                            if counts(g.get(x as i32, cy as i32)) {
                                part[(ty / BLOCK - k * band) * bw + tx / BLOCK] = true;
                            }
                        }
                    }
                }
            });
        }
    });
    // And the ring round them.
    let core = wanted.clone();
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
    let grid = Grid::new(w, h, bw, bh, &wanted);
    let n = grid.len();
    let mut val = vec![0u8; n];
    for &(y, x0, x1) in &grid.rows {
        let cy = sample(y, f, gh) as i32;
        for x in x0..x1 {
            val[grid.on(true, y, x)] = g.get(sx[x] as i32, cy);
        }
    }
    let water: Vec<bool> = val.iter().map(|&v| kinds.water[v as usize]).collect();
    if !water.iter().any(|w| *w) {
        return Ok(None);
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
    for &(dx, dy) in &inp.decor {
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
    let (bank, dob) = std::thread::scope(|s| {
        let dob = s.spawn(|| signed(&grid, &open, px));
        (signed(&grid, &wet, px), dob.join().expect("the distances"))
    });
    drop(open);
    // The water's half width round each texel: the largest bank distance within four tiles.
    let rr = (128.0 / px).ceil() as usize;
    // (Made beside the direction.)
    let (half, mut t, bed) = std::thread::scope(|s| {
        let half = s.spawn(|| max_along(&grid, &max_along(&grid, &bank, rr, true), rr, false));
        let bed = s.spawn(|| beds(&grid, &wet, &val));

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
    // One way along each water: neighbours agree (a walk through it), then the whole water turned
    // toward its widest place (a brook runs into its pond or the sea).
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
    for &i in &order {
        if comp[i] == u32::MAX {
            continue;
        }
        let (cx, cy) = grid.xy(widest[comp[i] as usize].1);
        let (x, y) = grid.xy(i);
        let to = vec2(cx as f32, cy as f32) - vec2(x as f32, y as f32);
        if to.length() > 0.5 {
            sums[comp[i] as usize] += t[i].dot(to.normalize()) * (1.0 - smoothstep(STREAM.0, STREAM.1, half[i]));
        }
    }
    for i in 0..n {
        if comp[i] != u32::MAX && sums[comp[i] as usize] < 0.0 {
            t[i] = -t[i];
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
            continue;
        }
        let stream = 1.0 - smoothstep(STREAM.0, STREAM.1, half[i]);
        tx[2] = (stream * (bank[i] / half[i].max(1.0)).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        tx[4] = (t[i].x * 127.0 + 128.0).round() as u8;
        tx[5] = (t[i].y * 127.0 + 128.0).round() as u8;
        tx[6] = mat[i];
        let own = kinds.bed[mat[i] as usize];
        tx[7] = if own != 0 { own } else { bed[i] };
    }
    drop((bank, dob, half, t, bed, mat, val));
    // The water's texels by block.
    let mut wet_of = vec![NONE; bw * bh];
    let mut wet_bits: Vec<[u16; BLOCK]> = Vec::new();
    for (s, &(bx, by)) in grid.at.iter().enumerate() {
        let mut bits = [0u16; BLOCK];
        for (ly, row) in bits.iter_mut().enumerate() {
            for lx in 0..BLOCK {
                if wet[s * BB + ly * BLOCK + lx] {
                    *row |= 1 << lx;
                }
            }
        }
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
        let (x0, y0) = ((bx * BLOCK) as i64 - 1, (by * BLOCK) as i64 - 1);
        if (0..PAGE as i64).any(|y| (0..PAGE as i64).any(|x| look(x0 + x, y0 + y) != DRY)) {
            page[by * bw + bx] = count;
            count += 1;
        }
    }
    // The texture: the table, then the pages in rows, as square as the device lets it be.
    let limit = (inp.side as usize).max(2 * PAGE);
    let area = count as usize * 2 * PAGE * PAGE + bw * bh;
    let mut cols = ((area as f64).sqrt() / (2 * PAGE) as f64).ceil().max(1.0) as usize;
    cols = cols.min(limit / (2 * PAGE));
    let mut tex_h = bh + (count as usize).div_ceil(cols) * PAGE;
    if tex_h > limit {
        cols = limit / (2 * PAGE);
        tex_h = bh + (count as usize).div_ceil(cols) * PAGE;
    }
    let tex_w = (cols * 2 * PAGE).max(bw);
    if tex_w > limit || tex_h > limit || tex_w * tex_h * 4 > FIELD_BYTES {
        return Err(TooLarge);
    }
    let mut bytes = vec![0u8; tex_w * tex_h * 4];
    let mut made = Made { f, px, w, h, bw, bh, tex_w, tex_h, cols, bytes: Vec::new(), page, wet_of, wet: wet_bits, standing };
    for (b, &p) in made.page.iter().enumerate() {
        let (bx, by) = (b % bw, b / bw);
        let i = (by * tex_w + bx) * 4;
        bytes[i..i + 4].copy_from_slice(&[(p & 255) as u8, (p >> 8) as u8, 0, 255]);
    }
    let (ox, oy) = made.page_at(0);
    for y in 0..PAGE {
        for x in 0..2 * PAGE {
            let l = ((oy + y) * tex_w + ox + x) * 4;
            let half = if x < PAGE { &DRY[..4] } else { &DRY[4..] };
            bytes[l..l + 4].copy_from_slice(half);
        }
    }
    let mut fill = |p: u32, x0: i64, y0: i64| {
        let (ox, oy) = made.page_at(p);
        for y in 0..PAGE {
            for x in 0..PAGE {
                let t = look(x0 + x as i64, y0 + y as i64);
                let l = ((oy + y) * tex_w + ox + x) * 4;
                bytes[l..l + 4].copy_from_slice(&t[..4]);
                bytes[l + PAGE * 4..l + PAGE * 4 + 4].copy_from_slice(&t[4..]);
            }
        }
    };
    for &(bx, by) in &grid.at {
        let p = made.page[by * bw + bx];
        if p != 0 {
            fill(p, (bx * BLOCK) as i64 - 1, (by * BLOCK) as i64 - 1);
        }
    }
    made.bytes = bytes;
    Ok(Some(made))
}

/// The field of `inp` at the finest detail that fits ([`FIELD_BYTES`]), starting at `f` cells a
/// texel; None without water.
pub fn build_fitting(inp: &Inputs, f: u32) -> Option<Made> {
    let mut f = f.max(1);
    loop {
        match build(inp, f) {
            Ok(m) => return m,
            Err(TooLarge) if f < 64 => f *= 2,
            Err(TooLarge) => return None,
        }
    }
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
/// texel, a field is there), (the field's texels across and down, the wind x, z), (the sky overhead,
/// the glint's strength), (the sky at the horizon, the night 0..1), (outdoors, how much the water is
/// lifted at night and at dusk, the field's pages a row, the row its pages start at).
pub fn globals(pass: Pass, hour: f32, outdoor: bool, rain: f32, field: Option<&Field>) -> [[f32; 4]; 5] {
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
    let wind = vec2(0.82, 0.57).normalize();
    [
        [pass as u8 as f32, rain, px, there],
        [size.x, size.y, wind.x, wind.y],
        [zen[0], zen[1], zen[2], glint],
        [hor[0], hor[1], hor[2], 1.0 - day],
        [outdoor as u8 as f32, lift, layout.x, layout.y],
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

// At ground point `p`: the distance to the bank (world pixels, below zero outside the water), to
// the bank or what stands in the water, a stream's share of its material's flow.
fn field_at(p: vec2<f32>) -> vec3<f32> {
    if (!field_there()) {
        return vec3<f32>(-16.0, -16.0, 0.0);
    }
    let f = textureSampleLevel(Field, FieldSampler, field_uv(field_page(field_texels(p)), false), 0.0);
    return vec3<f32>(f.r * 255.0 - 16.0, f.g * 255.0 - 16.0, f.b);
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
    // (How much of the field's banks show: none on a coarse field drawn while the detailed one is
    // made, whose banks are up to a texel of 64 px off, then fading in: `Field::detail_from`.)
    let detail = clamp(g.water[0].w - 1.0, 0.0, 1.0);
    let d = select(40.0, mix(40.0, max(f.x, 0.0), detail), field_there());
    let dob = select(40.0, mix(40.0, f.y, detail), field_there());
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
    foam = clamp(foam, 0.0, 1.0) * look[0].x * detail;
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
    use crate::map::Map;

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

    fn decor(m: &mut Map, x: i32, y: i32) {
        m.decor.push(crate::decor::Decor { def: 0, x, y, flip: false, state: 0, layer: Default::default() });
    }

    /// The field of `m` at `f` cells a texel.
    fn made(m: &Map, k: &Kinds, f: u32) -> Option<Made> {
        build(&Inputs::of(m, k, 8192), f).expect("it fits")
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
                assert_eq!(field.restand(&decor_of(&m)), Some(Vec::new()), "{}", m.name);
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
                let pages = field.restand(&decor_of(&m)).expect("mended");
                let fresh = made(&m, &k, 1).expect("water");
                assert!(field.bytes == fresh.bytes, "{}: mended as made anew", m.name);
                assert_eq!(field.standing, fresh.standing);
                assert!(pages.iter().all(|p| *p != 0));
            }
        }
    }

    /// A field whose texture would be larger than the device takes is made coarser.
    #[test]
    fn a_field_too_large_is_made_coarser() {
        let (m, k) = shapes().swap_remove(1);
        let mut inp = Inputs::of(&m, &k, 8192);
        let fine = build(&inp, 1).expect("fits").expect("water");
        inp.side = (fine.tex_w.max(fine.tex_h) - 1) as u32;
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
            let inp = Inputs::of(&m, &k, 8192);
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
