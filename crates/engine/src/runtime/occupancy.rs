//! Which tiles solid entities stand on, rebuilt once per frame: path planning (round props,
//! round people when blocked) and the broad phase of collision look here instead of scanning
//! every entity each time.

use gfx::prelude::Rect;

use crate::entity::EntityKind;
use crate::grid::{tiles_of_rect, TilePos};

/// A solid prop covers the tile (its inner square, see [`Occupancy::covered`]): routes go round it.
pub(super) const OCC_PROP: u8 = 1;
/// A solid character covers the tile: routes planned in `avoid` mode go round it.
pub(super) const OCC_CHAR: u8 = 2;
/// A solid entity's hitbox touches this tile or a neighbour: collision has to look at entities.
pub(super) const OCC_NEAR: u8 = 4;
/// A solid prop that isn't low covers the tile: it stops shots and sight.
pub(super) const OCC_HIGH: u8 = 8;
/// A solid decoration's hitbox touches this tile or a neighbour: collision has to look at the
/// decorations there.
pub(super) const OCC_DECOR: u8 = 16;
/// Foliage decorations (bushes, tall grass) on the tile: lightly obscured in fights.
pub(in crate::runtime) const OCC_FOLIAGE: u8 = 32;
/// Rough decorations (undergrowth, rubble) on the tile: difficult terrain in fights.
pub(in crate::runtime) const OCC_ROUGH: u8 = 64;
/// A *Drop* zone (a pit, a ledge's edge): characters keep off it, the hero falls or jumps, fliers
/// cross it in fights.
pub(in crate::runtime) const OCC_DROP: u8 = 128;

/// Where each thing of a list is, by uid: the map's placed entities (`Loaded::placed`), made
/// again wherever that list changes (a map entered, furniture placed or taken away). Answers as a
/// search from the start of the list does, also when the list changed since: a uid found is
/// checked against the list, and one not found is searched for when the list's length or its
/// last uid aren't what they were (things are only added at the end). With two things of one
/// uid it always searches.
#[derive(Default)]
pub(super) struct ByUid {
    at: std::collections::HashMap<u32, usize>,
    len: usize,
    last: Option<u32>,
}

impl ByUid {
    pub fn of(uids: impl Iterator<Item = u32>) -> Self {
        let mut at = std::collections::HashMap::new();
        let (mut len, mut last) = (0, None);
        for (i, uid) in uids.enumerate() {
            at.entry(uid).or_insert(i);
            (len, last) = (i + 1, Some(uid));
        }
        ByUid { at, len, last }
    }

    /// The first thing of `list` with uid `uid` (`uid_of` reads a thing's).
    pub fn find<'a, T>(&self, list: &'a [T], uid: u32, uid_of: impl Fn(&T) -> u32) -> Option<&'a T> {
        let unique = self.at.len() == self.len;
        match self.at.get(&uid).and_then(|&i| list.get(i)) {
            Some(t) if unique && uid_of(t) == uid => Some(t),
            None if unique && !self.at.contains_key(&uid) && list.len() == self.len && list.last().map(&uid_of) == self.last => None,
            _ => list.iter().find(|t| uid_of(t) == uid),
        }
    }
}

/// The side of a block of [`Occupancy::who`], in tiles.
const BLOCK: u32 = 4;

#[derive(Default)]
pub(super) struct Occupancy {
    w: u32,
    h: u32,
    cells: Vec<u8>,
    /// What stays every frame (solid decorations), copied in by [`Occupancy::clear`].
    base: Vec<u8>,
    /// Who stands near each block of [`BLOCK`] x [`BLOCK`] tiles (row by row, `bw` blocks a row):
    /// every entity of the list (index, uid) whose hitbox, a tile larger on every side, touches
    /// the block, as it stood when the occupancy was rebuilt or [`Occupancy::list`] was told.
    /// Collision's narrow phase looks at these instead of at every entity of the map.
    who: Vec<Vec<(u32, u32)>>,
    bw: u32,
    /// How many entities the list had when `who` was filled, and the uid of the last of them:
    /// entities pushed since are looked at one by one; a different uid there means the list was
    /// cut since (see [`Occupancy::listed`]).
    listed: usize,
    last_uid: u32,
    /// The edges thin walls cut (0.41: [`crate::decor::thin_wall_edges`], one entry a tile): they
    /// stay through [`Occupancy::clear`] (decorations don't move).
    edges: Vec<u8>,
}

impl Occupancy {
    pub fn new(w: u32, h: u32) -> Self {
        let (bw, bh) = (w.div_ceil(BLOCK).max(1), h.div_ceil(BLOCK).max(1));
        Occupancy { w, h, cells: vec![0; (w as usize) * (h as usize)], base: Vec::new(), who: vec![Vec::new(); (bw * bh) as usize], bw, listed: 0, last_uid: 0, edges: vec![0; (w as usize) * (h as usize)] }
    }

    /// About what it holds (bytes; `RUSTPG_PERF`'s memory lines): its grids and the blocks' lists.
    pub fn bytes(&self) -> usize {
        self.cells.len() + self.base.len() + self.edges.len() + self.who.iter().map(|b| std::mem::size_of::<Vec<(u32, u32)>>() + b.len() * 8).sum::<usize>()
    }

    /// Marks the edges thin solid hitbox `r` lies along as cut ([`crate::decor::mark_thin_edges`];
    /// `closed`: what is across shut anyway, where the tile isn't marked as one a thin wall
    /// stands in); not in the tiles `skip` names (painted walkable).
    pub fn cut_edges(&mut self, r: Rect, closed: impl Fn(i32, i32) -> bool, skip: impl Fn(i32, i32) -> bool) {
        if self.edges.len() == (self.w * self.h) as usize {
            crate::decor::mark_thin_edges(r, self.w, self.h, &mut self.edges, closed, skip);
        }
    }

    /// Whether a step from tile `a` to neighbouring tile `b` (eight ways) crosses an edge a thin
    /// wall cuts ([`crate::decor::step_cut`]).
    pub fn step_cut(&self, a: TilePos, b: TilePos) -> bool {
        crate::decor::step_cut(&self.edges, self.w, a, b)
    }

    /// Along which sides of tile `t` a thin wall stands in the tile itself: north, south, west,
    /// east (a piece in the neighbour's strip leaves this tile's floor whole).
    pub fn own_sides(&self, t: TilePos) -> [bool; 4] {
        let e = if t.0 < 0 || t.1 < 0 || t.0 as u32 >= self.w || t.1 as u32 >= self.h { 0 } else { self.edges[(t.1 as u32 * self.w + t.0 as u32) as usize] };
        crate::decor::EDGE_IN.map(|bit| e & bit != 0)
    }

    /// Whether a thin wall stands in tile (x, y) along one of its sides, with a room across (fights
    /// count the tile closed: their moves go tile by tile, without edges).
    pub fn thin(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h && self.edges[(y as u32 * self.w + x as u32) as usize] & crate::decor::EDGE_THIN != 0
    }

    /// Back to the static marks (none, or what [`Occupancy::keep_as_base`] kept), and nobody
    /// listed.
    pub fn clear(&mut self) {
        if self.base.len() == self.cells.len() {
            self.cells.copy_from_slice(&self.base);
        } else {
            self.cells.fill(0);
        }
        for b in &mut self.who {
            b.clear();
        }
        self.listed = 0;
        self.last_uid = 0;
    }

    /// The blocks a rectangle touches, clamped to the map (something beyond its edge counts in
    /// the edge's blocks, for the entity and the question alike).
    fn blocks(&self, r: Rect, ts: f32) -> impl Iterator<Item = usize> {
        let bw = self.bw.max(1);
        let bh = self.who.len() as u32 / bw;
        let side = ts * BLOCK as f32;
        let clamp = |v: f32, n: u32| ((v / side).floor() as i64).clamp(0, n.saturating_sub(1) as i64) as u32;
        let (x0, x1) = (clamp(r.x, bw), clamp(r.x + r.w, bw));
        let (y0, y1) = (clamp(r.y, bh), clamp(r.y + r.h, bh));
        // (Nothing to list in an empty grid.)
        let rows = (y0..=y1).take(if self.who.is_empty() { 0 } else { usize::MAX });
        rows.flat_map(move |y| (x0..=x1).map(move |x| (y * bw + x) as usize))
    }

    /// Lists entity `i` (uid `uid`, hitbox `r`) in the blocks its hitbox touches, a tile larger
    /// on every side: it moves less than a tile a frame, so that holds until the next rebuild
    /// (one moved further is listed again by `Game::occupy`). Every entity is listed, solid or
    /// not, active or not: collision asks for their flags as they are when it looks.
    pub fn list(&mut self, i: usize, uid: u32, r: Rect, ts: f32) {
        let grown = Rect::new(r.x - ts, r.y - ts, r.w + 2.0 * ts, r.h + 2.0 * ts);
        for b in self.blocks(grown, ts) {
            self.who[b].push((i as u32, uid));
        }
    }

    /// The whole list was listed: `n` entities, the last of them with uid `last_uid`.
    pub fn listed_all(&mut self, n: usize, last_uid: u32) {
        self.listed = n;
        self.last_uid = last_uid;
    }

    /// How many entities were listed by the last rebuild, if the list still starts with them:
    /// `uid_at(listed - 1)` must still be the last one listed (an entity taken out before it
    /// moves it down). None = the list was cut since: look at every entity.
    pub fn listed(&self, uid_at: impl Fn(usize) -> Option<u32>) -> Option<usize> {
        match self.listed {
            0 => Some(0),
            n => (uid_at(n - 1) == Some(self.last_uid)).then_some(n),
        }
    }

    /// The entities listed near `r` (index, uid; one may come more than once).
    pub fn near(&self, r: Rect, ts: f32) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.blocks(r, ts).flat_map(move |b| self.who[b].iter().map(|&(i, uid)| (i as usize, uid)))
    }

    /// The marks made so far stay through every [`Occupancy::clear`] (static decorations).
    pub fn keep_as_base(&mut self) {
        self.base = self.cells.clone();
    }

    /// Marks a solid decoration's hitbox `r`: what a prop covers (`OCC_PROP`, `OCC_HIGH`
    /// unless `low`; of a `round` building the ellipse inside it), and `OCC_DECOR` round it for
    /// the collision's broad phase.
    #[cfg(test)]
    pub fn add_decor(&mut self, r: Rect, round: bool, low: bool, ts: f32) {
        self.add_decor_tiles(r, crate::decor::covered_tiles(r, round, ts), low, ts);
    }

    /// [`Self::add_decor`] marking only `tiles` of those it covers as taken (OCC_PROP: the others
    /// it lies on the edge of, [`crate::decor::thin_sides`]), and `sight` as stopping shots too
    /// unless `low` (a thin wall between two rooms: its tile is walked, not seen through).
    pub fn add_decor_on(&mut self, r: Rect, tiles: impl Iterator<Item = (i32, i32)>, sight: impl Iterator<Item = (i32, i32)>, low: bool, ts: f32) {
        self.add_decor_tiles(r, tiles, low, ts);
        if !low {
            for (x, y) in sight {
                self.or(x, y, OCC_HIGH);
            }
        }
    }

    /// [`Self::add_decor`] for a round room: the tiles its ring of wall covers
    /// ([`crate::grid::Ring::covered_tiles`]), its doorways and inside left free.
    pub fn add_ring(&mut self, ring: &crate::grid::Ring, low: bool, ts: f32) {
        self.add_decor_tiles(ring.outer, ring.covered_tiles(ts).into_iter(), low, ts);
    }

    /// Marks `tiles` as a solid decoration's within hitbox `r` ([`Self::add_decor`]).
    fn add_decor_tiles(&mut self, r: Rect, tiles: impl Iterator<Item = (i32, i32)>, low: bool, ts: f32) {
        for (x, y) in tiles {
            self.or(x, y, if low { OCC_PROP } else { OCC_PROP | OCC_HIGH });
        }
        let (x0, y0) = ((r.x / ts).floor() as i32 - 1, (r.y / ts).floor() as i32 - 1);
        let (x1, y1) = (((r.x + r.w) / ts).floor() as i32 + 1, ((r.y + r.h) / ts).floor() as i32 + 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.or(x, y, OCC_DECOR);
            }
        }
    }

    /// Marks what a solid entity of `kind` with hitbox `r` covers ([`Self::covered`]), and
    /// `OCC_NEAR` on every tile the hitbox touches and their neighbours (an entity moves less
    /// than a tile a frame, so the mark holds until the next rebuild).
    pub fn add(&mut self, kind: EntityKind, r: Rect, ts: f32) {
        let flag = match kind {
            EntityKind::Prop => OCC_PROP,
            EntityKind::Character => OCC_CHAR,
            EntityKind::Item => 0,
        };
        if flag != 0 {
            for (x, y) in Self::covered(r, ts) {
                self.or(x, y, flag);
            }
        }
        let (x0, y0) = ((r.x / ts).floor() as i32 - 1, (r.y / ts).floor() as i32 - 1);
        let (x1, y1) = (((r.x + r.w) / ts).floor() as i32 + 1, ((r.y + r.h) / ts).floor() as i32 + 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.or(x, y, OCC_NEAR);
            }
        }
    }

    /// Marks the tiles a solid, not low prop with hitbox `r` covers as stopping shots.
    pub fn add_high(&mut self, r: Rect, ts: f32) {
        for (x, y) in Self::covered(r, ts) {
            self.or(x, y, OCC_HIGH);
        }
    }

    /// [`Self::add`] and, unless `low`, [`Self::add_high`] for a solid prop whose hitbox is
    /// turned by an angle (0.42, [`crate::grid::Turned`]): the tiles its turned hitbox covers
    /// ([`crate::grid::Turned::covered_tiles`]), `OCC_NEAR` round the rectangle round it.
    pub fn add_turned(&mut self, t: &crate::grid::Turned, low: bool, ts: f32) {
        for (x, y) in t.covered_tiles(ts) {
            self.or(x, y, if low { OCC_PROP } else { OCC_PROP | OCC_HIGH });
        }
        self.add(EntityKind::Item, t.bounds(), ts);
    }

    /// The tiles a hitbox covers for planning: those whose inner square (2 px in) it really
    /// overlaps, so a small hitbox at the bottom of its tile blocks only that tile.
    pub fn covered(r: Rect, ts: f32) -> impl Iterator<Item = TilePos> {
        let (x0, y0) = ((r.x / ts).floor() as i32, (r.y / ts).floor() as i32);
        let (x1, y1) = (((r.x + r.w) / ts).floor() as i32, ((r.y + r.h) / ts).floor() as i32);
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y))).filter(move |&(x, y)| r.overlaps(&Rect::new(x as f32 * ts + 2.0, y as f32 * ts + 2.0, ts - 4.0, ts - 4.0)))
    }

    /// Clears `flags` on a tile.
    pub fn unmark(&mut self, x: i32, y: i32, flags: u8) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            self.cells[(y as u32 * self.w + x as u32) as usize] &= !flags;
        }
    }

    fn or(&mut self, x: i32, y: i32, flag: u8) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            self.cells[(y as u32 * self.w + x as u32) as usize] |= flag;
        }
    }

    /// The flags of a tile (0 outside the map).
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            0
        } else {
            self.cells[(y as u32 * self.w + x as u32) as usize]
        }
    }

    /// Marks tile (x, y) with `flag` (kept as a static mark by [`Occupancy::keep_as_base`]).
    pub fn mark(&mut self, x: i32, y: i32, flag: u8) {
        self.or(x, y, flag);
    }

    pub fn has(&self, x: i32, y: i32, flag: u8) -> bool {
        self.get(x, y) & flag != 0
    }

    /// Whether the static marks ([`Occupancy::keep_as_base`]: the solid decorations) give tile
    /// (x, y) `flag`, whoever stands there now.
    pub fn base_has(&self, x: i32, y: i32, flag: u8) -> bool {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return false;
        }
        self.base.get((y as u32 * self.w + x as u32) as usize).is_some_and(|c| c & flag != 0)
    }

    /// Does a tile under `r` carry `flag`? (Far edges exclusive, like collision.)
    pub fn any_in(&self, r: Rect, ts: f32, flag: u8) -> bool {
        tiles_of_rect(r, ts).any(|(x, y)| self.has(x, y, flag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_lookups() {
        let ts = 32.0;
        let mut o = Occupancy::new(8, 8);
        // A 24 x 16 hitbox with its feet at the bottom of tile (3, 3): covers only that tile.
        o.add(EntityKind::Prop, Rect::new(3.0 * ts + 4.0, 3.0 * ts + 15.0, 24.0, 16.0), ts);
        assert!(o.has(3, 3, OCC_PROP) && !o.has(3, 2, OCC_PROP) && !o.has(3, 4, OCC_PROP));
        assert!(!o.has(3, 3, OCC_CHAR));
        // The broad-phase mark reaches the neighbours; two tiles away it doesn't.
        assert!(o.has(2, 2, OCC_NEAR) && o.has(4, 4, OCC_NEAR) && !o.has(5, 5, OCC_NEAR) && !o.has(3, 1, OCC_NEAR));
        assert!(o.any_in(Rect::new(4.0 * ts, 4.0 * ts, 8.0, 8.0), ts, OCC_NEAR));
        assert!(!o.any_in(Rect::new(6.0 * ts, 6.0 * ts, 8.0, 8.0), ts, OCC_NEAR));
        // A character straddling two tiles covers both; items cover nothing but are "near".
        o.add(EntityKind::Character, Rect::new(5.0 * ts - 8.0, 5.0 * ts + 10.0, 16.0, 20.0), ts);
        assert!(o.has(4, 5, OCC_CHAR) && o.has(5, 5, OCC_CHAR));
        o.add(EntityKind::Item, Rect::new(0.0, 0.0, 8.0, 8.0), ts);
        assert_eq!(o.get(0, 0), OCC_NEAR);
        assert_eq!(o.get(-1, 0), 0);
        o.clear();
        assert_eq!(o.get(3, 3), 0);
    }

    #[test]
    fn a_round_building_leaves_the_corners_of_its_hitbox_free() {
        let ts = 32.0;
        // A round tower 7 tiles across from tile (1, 1): its circle misses the hitbox's corner
        // tiles, its box covers them.
        let r = Rect::new(ts, ts, 7.0 * ts, 7.0 * ts);
        let mut round = Occupancy::new(10, 10);
        round.add_decor(r, true, false, ts);
        let mut boxed = Occupancy::new(10, 10);
        boxed.add_decor(r, false, false, ts);
        for corner in [(1, 1), (7, 1), (1, 7), (7, 7)] {
            assert!(boxed.has(corner.0, corner.1, OCC_PROP) && !round.has(corner.0, corner.1, OCC_PROP | OCC_HIGH), "{corner:?}");
        }
        // Its edges' middles and its middle are covered, high; the broad phase's mark is the box's.
        for t in [(4, 1), (1, 4), (7, 4), (4, 7), (4, 4), (2, 2)] {
            assert!(round.has(t.0, t.1, OCC_PROP) && round.has(t.0, t.1, OCC_HIGH), "{t:?}");
        }
        assert!(round.has(0, 0, OCC_DECOR) && round.has(8, 8, OCC_DECOR));
    }

    #[test]
    fn clear_puts_back_the_base_and_nothing_else() {
        let ts = 32.0;
        let mut o = Occupancy::new(8, 8);
        // A solid decoration and a drop, kept as the base.
        o.add_decor(Rect::new(2.0 * ts + 2.0, 2.0 * ts + 2.0, 28.0, 28.0), false, false, ts);
        o.mark(6, 6, OCC_DROP);
        o.keep_as_base();
        let base: Vec<u8> = (0..64).map(|i| o.get(i % 8, i / 8)).collect();
        // A frame's marks: a character on the decoration's tile and elsewhere, a flag taken off.
        for _ in 0..3 {
            o.add(EntityKind::Character, Rect::new(2.0 * ts + 4.0, 2.0 * ts + 4.0, 16.0, 20.0), ts);
            o.add(EntityKind::Prop, Rect::new(5.0 * ts + 4.0, 1.0 * ts + 4.0, 24.0, 24.0), ts);
            o.mark(6, 6, OCC_ROUGH);
            o.unmark(2, 2, OCC_HIGH);
            assert!(o.has(2, 2, OCC_CHAR) && !o.has(2, 2, OCC_HIGH) && o.has(5, 1, OCC_PROP) && o.has(6, 6, OCC_ROUGH));
            o.clear();
            assert_eq!((0..64).map(|i| o.get(i % 8, i / 8)).collect::<Vec<u8>>(), base, "exactly the base again");
        }
    }

    /// A small stand-in for the runtime's entities: a uid and a hitbox.
    #[derive(Clone)]
    struct Thing {
        uid: u32,
        r: Rect,
    }

    /// What the narrow phase finds overlapping `r`, through the blocks (as `Game::any_near`
    /// does: the listed ones, the ones added since, every one when the list was cut).
    fn found(o: &Occupancy, list: &[Thing], r: Rect, ts: f32) -> Vec<u32> {
        let hit = |t: &Thing| t.r.overlaps(&r);
        let mut out: Vec<u32> = match o.listed(|i| list.get(i).map(|t| t.uid)) {
            None => list.iter().filter(|t| hit(t)).map(|t| t.uid).collect(),
            Some(n) => o.near(r, ts).filter_map(|(i, _)| list.get(i)).chain(list.get(n..).unwrap_or(&[])).filter(|t| hit(t)).map(|t| t.uid).collect(),
        };
        out.sort();
        out.dedup();
        out
    }

    fn searched(list: &[Thing], r: Rect) -> Vec<u32> {
        let mut out: Vec<u32> = list.iter().filter(|t| t.r.overlaps(&r)).map(|t| t.uid).collect();
        out.sort();
        out
    }

    fn rebuild(o: &mut Occupancy, list: &[Thing], ts: f32) {
        o.clear();
        for (i, t) in list.iter().enumerate() {
            o.list(i, t.uid, t.r, ts);
        }
        o.listed_all(list.len(), list.last().map_or(0, |t| t.uid));
    }

    /// Every hitbox of the list moved by (dx, dy), and the questions asked: each thing's hitbox
    /// and a grid of rectangles over the whole map and beyond its edges.
    fn agrees(o: &Occupancy, list: &[Thing], ts: f32) {
        let mut asks: Vec<Rect> = list.iter().map(|t| t.r).collect();
        for y in -2..24 {
            for x in -2..24 {
                asks.push(Rect::new(x as f32 * ts * 0.75, y as f32 * ts * 0.75, 20.0, 24.0));
            }
        }
        for r in asks {
            assert_eq!(found(o, list, r, ts), searched(list, r), "at {:?}", r);
        }
    }

    #[test]
    fn who_stands_near_is_who_a_search_finds() {
        let ts = 32.0;
        let mut o = Occupancy::new(16, 16);
        let mut list: Vec<Thing> = (0..60u32).map(|k| Thing { uid: 100 + k, r: Rect::new(((k * 37) % 520) as f32 - 8.0, ((k * 53) % 520) as f32 - 8.0, 16.0 + (k % 3) as f32 * 20.0, 20.0) }).collect();
        rebuild(&mut o, &list, ts);
        agrees(&o, &list, ts);
        // Everyone walks less than a tile (as a frame's steps do): still found.
        for (k, t) in list.iter_mut().enumerate() {
            t.r.x += [-31.0, 31.0, 0.0, 12.0][k % 4];
            t.r.y += [0.0, -31.0, 31.0, -12.0][k % 4];
        }
        agrees(&o, &list, ts);
        // Added since (a spawn, a stand-in, a dropped item): found without being listed.
        list.push(Thing { uid: 900, r: Rect::new(200.0, 200.0, 16.0, 20.0) });
        list.push(Thing { uid: 901, r: Rect::new(-40.0, 600.0, 16.0, 20.0) });
        agrees(&o, &list, ts);
        // Moved by more than a tile and listed again there (`Game::occupy`).
        list[3].r = Rect::new(400.0, 40.0, 16.0, 20.0);
        o.list(3, list[3].uid, list[3].r, ts);
        list[60].r = Rect::new(20.0, 420.0, 16.0, 20.0);
        o.list(60, list[60].uid, list[60].r, ts);
        agrees(&o, &list, ts);
        // Rebuilt the next frame: the same.
        rebuild(&mut o, &list, ts);
        agrees(&o, &list, ts);
    }

    #[test]
    fn a_list_cut_since_is_searched_whole() {
        let ts = 32.0;
        let mut o = Occupancy::new(16, 16);
        let mut list: Vec<Thing> = (0..20u32).map(|k| Thing { uid: k + 1, r: Rect::new(k as f32 * 24.0, k as f32 * 20.0, 16.0, 20.0) }).collect();
        rebuild(&mut o, &list, ts);
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), Some(20));
        // One gone (`gone`, a spawner's characters vanishing): the ones after it moved down.
        list.remove(4);
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), None);
        agrees(&o, &list, ts);
        // Taken out and as many added: still seen as cut.
        list.push(Thing { uid: 77, r: Rect::new(100.0, 100.0, 16.0, 20.0) });
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), None);
        agrees(&o, &list, ts);
        // The last one taken out: cut as well.
        rebuild(&mut o, &list, ts);
        list.pop();
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), None);
        agrees(&o, &list, ts);
        // Only added to: the listed ones stand, the new ones are looked at one by one.
        rebuild(&mut o, &list, ts);
        list.push(Thing { uid: 78, r: Rect::new(300.0, 10.0, 16.0, 20.0) });
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), Some(19));
        agrees(&o, &list, ts);
        // A new map (an empty list, then a full one): nothing listed, everything new.
        o = Occupancy::new(8, 8);
        rebuild(&mut o, &[], ts);
        assert_eq!(o.listed(|i| list.get(i).map(|t| t.uid)), Some(0));
        agrees(&o, &list, ts);
        // The occupancy a game starts with (no map yet).
        let o = Occupancy::default();
        agrees(&o, &list, ts);
    }

    #[test]
    fn by_uid_finds_what_a_search_finds() {
        let mut list: Vec<(u32, &str)> = vec![(5, "a"), (9, "b"), (2, "c"), (7, "d")];
        let search = |l: &[(u32, &'static str)], uid: u32| l.iter().find(|t| t.0 == uid).map(|t| t.1);
        let mut index = ByUid::of(list.iter().map(|t| t.0));
        let check = |index: &ByUid, l: &[(u32, &'static str)]| {
            for uid in 0..12 {
                assert_eq!(index.find(l, uid, |t| t.0).map(|t| t.1), search(l, uid), "uid {uid}");
            }
        };
        check(&index, &list);
        // Changed without the index made again: added, taken out, both (as long as before).
        list.push((11, "e"));
        check(&index, &list);
        list.remove(0);
        check(&index, &list);
        list.retain(|t| t.0 != 2);
        list.push((3, "f"));
        check(&index, &list);
        list.pop();
        check(&index, &list);
        index = ByUid::of(list.iter().map(|t| t.0));
        check(&index, &list);
        // Made again: right, and two with one uid give the first, as a search does.
        list.push((9, "twin"));
        index = ByUid::of(list.iter().map(|t| t.0));
        check(&index, &list);
        assert_eq!(index.find(&list, 9, |t| t.0).map(|t| t.1), Some("b"));
        check(&ByUid::default(), &list);
        check(&ByUid::default(), &[]);
    }
}
