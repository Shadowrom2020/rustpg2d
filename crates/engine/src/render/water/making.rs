//! The making of a map's water field on the CPU ([`build`], [`Made`]): the blocks it is made over ([`Grid`]), how it samples the ground
//! ([`Sampling`]), its distances and streams, and its mending ([`Made::regrid`], [`Made::restand`]).

use super::*;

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
pub(super) struct Grid {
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
    pub(super) fn new(w: usize, h: usize, bw: usize, bh: usize, wanted: &[bool]) -> Grid {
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

    pub(super) fn len(&self) -> usize {
        self.at.len() * BB
    }

    /// Texel (`x`, `y`)'s place among the grid's texels; None outside the map or the grid.
    #[inline]
    pub(super) fn idx(&self, x: i64, y: i64) -> Option<usize> {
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
    pub(super) wet_of: Vec<u32>,
    pub(super) wet: Vec<[u16; BLOCK]>,
    /// The decorations standing in the water (world pixels), in order.
    pub(super) standing: Vec<(i32, i32)>,
    /// By block: whether it holds water or a deck (the field's blocks are these and the ring round
    /// them).
    pub(super) core: Vec<bool>,
    /// What it was made of, kept to mend it as its ground changes ([`Made::regrid`]; [`build_to_mend`]).
    pub(super) inputs: Option<Box<Inputs>>,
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
    pub(super) fn capacity(&self) -> usize {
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
    pub(super) fn border(&mut self, bx: usize, by: usize) -> bool {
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
pub(super) fn flow_ways(grid: &Grid, order: &[usize], comp: &[u32], widest: &[(f32, usize)], half: &[f32], t: &mut [Vec2], px: f32, ways: &[crate::map::WaterWay]) -> Vec<f32> {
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
pub(super) fn build_with(inp: &Inputs, f: u32, spare: bool) -> Result<Option<Made>, TooLarge> {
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
