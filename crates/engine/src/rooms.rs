//! Rooms of an interior (0.41, *Interiors*): which room each tile belongs to, found once per map by
//! a flood fill over the tiles that wall pieces bound ([`Rooms::of`]), again when its walls change
//! ([`Rooms::key`]).
//!
//! A wall piece is a prop drawn as a block at least [`WALL`] high (a door counts too, a block or a
//! model): its footprint stops the fill where it lies between two tiles' middles, and a tile whose
//! middle lies inside one is wall, in no room. What the fill reaches from the map's edge is outside;
//! every other part it finds is a room, numbered from 1. A room is closed: one gap in its walls
//! (a doorway to the map's edge without a door) and it is outside.
//!
//! A round room (a building with [`crate::defs::BuildingShape::room_wall`]) is a room too: its ring
//! of wall bounds the fill as wall pieces do, its doorways counted as closed (the room inside the
//! ring is one, whatever leads out of it).
//!
//! What the rooms are for: on a map lit *Indoors* every wall piece with a room behind it (north of
//! it or west of it, where the view looks from the south-east) is a near wall, drawn low
//! ([`Rooms::near`]); a window knows which side of its wall is inside ([`Rooms::inward`]); the
//! daylight that falls in through a room's windows fills that room.

use gfx::prelude::*;

use crate::defs::{Database, PropDef};
use crate::entity::{EntityKind, Facing};
use crate::map::Map;

/// How high a block stands at least to be a wall piece (world pixels): walls are 48, a door 46, a
/// counter 20 and a hedge 24.
pub const WALL: f32 = 40.0;

/// Whether prop `p` bounds rooms: a block at least [`WALL`] high, or a door (drawn as a block, or
/// a model that turns to fit its wall).
pub fn is_wall(p: &PropDef) -> bool {
    p.block >= WALL || (p.door && p.turns())
}

/// Where prop `p` placed at `feet` turned to `facing` stands on the ground (its hitbox, turned
/// with it when it turns): the footprint blocks are drawn on.
pub fn footprint(p: &PropDef, facing: Facing, feet: Vec2) -> Rect {
    let [w, h] = p.hitbox_facing(facing);
    Rect::new(feet.x - w / 2.0, feet.y - h, w, h)
}

/// Whether prop `p` on footprint `r` is a way out of `map`: a door that a portal left by its door
/// ([`crate::map::ZoneKind::Portal`] `by_door`) touches. It stands whole in a low near wall.
pub fn way_out(map: &Map, p: &PropDef, r: Rect) -> bool {
    let ts = crate::project::TILE_SIZE as f32;
    let r = Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
    p.door && map.zones.iter().any(|z| matches!(z.kind, crate::map::ZoneKind::Portal { by_door: true, .. }) && z.pixel_rect(ts).overlaps(&r))
}

/// The rooms of a map: a room number per tile (0: outside, or wall).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rooms {
    width: u32,
    height: u32,
    ts: f32,
    ids: Vec<u16>,
    /// How many rooms there are (numbered 1 to `count`).
    pub count: u16,
    /// What they were found from ([`Rooms::key`]).
    pub key: u64,
}

/// A round room's ring of wall with its doorways closed: what bounds the fill.
fn closed_ring(mut ring: crate::grid::Ring) -> crate::grid::Ring {
    ring.doors.clear();
    ring
}

impl Rooms {
    /// The footprints of `map`'s wall pieces ([`is_wall`]): its scenery and its placed props.
    pub fn walls(map: &Map, db: &Database) -> Vec<Rect> {
        let mut out = Vec::new();
        for d in &map.decor {
            let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| is_wall(p)) else { continue };
            let facing = if p.turns() { d.facing() } else { Facing::Down };
            out.push(footprint(p, facing, vec2(d.x as f32, d.y as f32)));
        }
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if let Some(p) = db.prop(&e.def).filter(|p| is_wall(p)) {
                out.push(footprint(p, e.facing, vec2(e.x, e.y)));
            }
        }
        out
    }

    /// The round rooms' rings of wall of `map` (its scenery's and its placed props'), their
    /// doorways as they are ([`crate::building::Placed::ring`]).
    pub fn rings(map: &Map, db: &Database) -> Vec<crate::grid::Ring> {
        let mut out = Vec::new();
        let mut look = |p: &PropDef, facing: Facing, feet: Vec2, flip: bool| {
            if let Some(shape) = p.building.as_ref().filter(|b| b.is_room()) {
                let facing = if p.turns() { facing } else { Facing::Down };
                out.extend(crate::building::Placed { shape, hitbox: p.hitbox, feet, facing }.ring(flip));
            }
        };
        for d in &map.decor {
            if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
                look(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip);
            }
        }
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if let Some(p) = db.prop(&e.def) {
                look(p, e.facing, vec2(e.x, e.y), false);
            }
        }
        out
    }

    /// What `map`'s rooms are found from (its size, its walls and its round rooms): when it
    /// changes, they are found again.
    pub fn key(map: &Map, db: &Database) -> u64 {
        Self::key_of(map.width, map.height, &Self::walls(map, db), &Self::rings(map, db))
    }

    fn key_of(width: u32, height: u32, walls: &[Rect], rings: &[crate::grid::Ring]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ ((width as u64) << 32 | height as u64);
        let values = walls.iter().flat_map(|r| [r.x, r.y, r.w, r.h]).chain(rings.iter().flat_map(|g| [g.outer.x, g.outer.y, g.outer.w, g.outer.h, g.thick]));
        for v in values {
            h = (h ^ v.to_bits() as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    /// The rooms of `map` ([`Rooms::from_parts`] with its walls and its round rooms).
    pub fn of(map: &Map, db: &Database) -> Rooms {
        Self::from_parts(map.width, map.height, crate::project::TILE_SIZE as f32, &Self::walls(map, db), &Self::rings(map, db))
    }

    /// The rooms of a map `width` x `height` tiles of `ts` pixels bounded by `walls` (footprints,
    /// world pixels): the flood fill of the module's notes.
    pub fn from_walls(width: u32, height: u32, ts: f32, walls: &[Rect]) -> Rooms {
        Self::from_parts(width, height, ts, walls, &[])
    }

    /// [`Rooms::from_walls`] with round rooms' rings of wall (`rings`) bounding the fill too, their
    /// doorways closed.
    pub fn from_parts(width: u32, height: u32, ts: f32, walls: &[Rect], rings: &[crate::grid::Ring]) -> Rooms {
        let (w, h) = (width as usize, height as usize);
        let n = w * h;
        let key = Self::key_of(width, height, walls, rings);
        if n == 0 {
            return Rooms { width, height, ts, ids: Vec::new(), count: 0, key };
        }
        // Wall tiles (their middle inside a piece), and the crossings a piece stops: east of a tile
        // (to its neighbour), south of it, and out of the map from a tile on its edge.
        let mut solid = vec![false; n];
        let mut east = vec![false; n];
        let mut south = vec![false; n];
        // (Out of the map: west, north, east, south.)
        let mut out = vec![[false; 4]; n];
        let mid = |k: usize| (k as f32 + 0.5) * ts;
        let range = |lo: f32, hi: f32, len: usize| -> std::ops::Range<usize> {
            let a = ((lo / ts) - 1.0).floor().max(0.0) as usize;
            let b = (((hi / ts) + 1.0).ceil().max(0.0) as usize).min(len);
            a.min(b)..b
        };
        // (Strictly inside: a piece only touching a segment doesn't stop it.)
        let across = |a: f32, b: f32, lo: f32, hi: f32| a.min(b) < hi - 0.01 && lo + 0.01 < a.max(b);
        let within = |v: f32, lo: f32, hi: f32| lo + 0.01 < v && v < hi - 0.01;
        for r in walls {
            let (xs, ys) = (range(r.x, r.right(), w), range(r.y, r.bottom(), h));
            for y in ys.clone() {
                for x in xs.clone() {
                    let k = y * w + x;
                    let (cx, cy) = (mid(x), mid(y));
                    if within(cx, r.x, r.right()) && within(cy, r.y, r.bottom()) {
                        solid[k] = true;
                    }
                    // A row's segment from this tile's middle to the east neighbour's, a column's
                    // to the south one's.
                    if x + 1 < w && within(cy, r.y, r.bottom()) && across(cx, mid(x + 1), r.x, r.right()) {
                        east[k] = true;
                    }
                    if y + 1 < h && within(cx, r.x, r.right()) && across(cy, mid(y + 1), r.y, r.bottom()) {
                        south[k] = true;
                    }
                    if x == 0 && within(cy, r.y, r.bottom()) && across(cx, -ts, r.x, r.right()) {
                        out[k][0] = true;
                    }
                    if y == 0 && within(cx, r.x, r.right()) && across(cy, -ts, r.y, r.bottom()) {
                        out[k][1] = true;
                    }
                    if x + 1 == w && within(cy, r.y, r.bottom()) && across(cx, w as f32 * ts + ts, r.x, r.right()) {
                        out[k][2] = true;
                    }
                    if y + 1 == h && within(cx, r.x, r.right()) && across(cy, h as f32 * ts + ts, r.y, r.bottom()) {
                        out[k][3] = true;
                    }
                }
            }
        }
        // A ring: a tile whose middle is in its wall is wall, a step between two tiles' middles
        // through it is stopped.
        for ring in rings.iter().cloned().map(closed_ring) {
            let r = ring.outer;
            let (xs, ys) = (range(r.x, r.right(), w), range(r.y, r.bottom(), h));
            for y in ys.clone() {
                for x in xs.clone() {
                    let k = y * w + x;
                    let c = vec2(mid(x), mid(y));
                    if ring.holds(c) {
                        solid[k] = true;
                    }
                    if x + 1 < w && ring.crossed(c, vec2(mid(x + 1), c.y)) {
                        east[k] = true;
                    }
                    if y + 1 < h && ring.crossed(c, vec2(c.x, mid(y + 1))) {
                        south[k] = true;
                    }
                }
            }
        }
        // The fill: every part of the tiles that aren't wall, and whether it reaches the map's edge.
        let mut part = vec![u32::MAX; n];
        let mut parts: Vec<bool> = Vec::new();
        let mut stack = Vec::new();
        for start in 0..n {
            if solid[start] || part[start] != u32::MAX {
                continue;
            }
            let id = parts.len() as u32;
            let mut leaks = false;
            part[start] = id;
            stack.push(start);
            while let Some(k) = stack.pop() {
                let (x, y) = (k % w, k / w);
                leaks |= (x == 0 && !out[k][0]) || (y == 0 && !out[k][1]) || (x + 1 == w && !out[k][2]) || (y + 1 == h && !out[k][3]);
                let mut go = |j: usize, open: bool| {
                    if open && !solid[j] && part[j] == u32::MAX {
                        part[j] = id;
                        stack.push(j);
                    }
                };
                if x + 1 < w {
                    go(k + 1, !east[k]);
                }
                if x > 0 {
                    go(k - 1, !east[k - 1]);
                }
                if y + 1 < h {
                    go(k + w, !south[k]);
                }
                if y > 0 {
                    go(k - w, !south[k - w]);
                }
            }
            parts.push(leaks);
        }
        // The parts that don't reach the edge are the rooms, numbered in the order found.
        let mut number = vec![0u16; parts.len()];
        let mut count = 0u16;
        for (k, leaks) in parts.iter().enumerate() {
            if !leaks && count < u16::MAX {
                count += 1;
                number[k] = count;
            }
        }
        let ids = part.iter().map(|&p| if p == u32::MAX { 0 } else { number[p as usize] }).collect();
        Rooms { width, height, ts, ids, count, key }
    }

    /// The room of tile (`tx`, `ty`), None outside (or on a wall, or off the map).
    pub fn tile(&self, tx: i32, ty: i32) -> Option<u16> {
        if tx < 0 || ty < 0 || tx as u32 >= self.width || ty as u32 >= self.height {
            return None;
        }
        self.ids.get(ty as usize * self.width as usize + tx as usize).copied().filter(|&r| r > 0)
    }

    /// The room at world point `p` (pixels).
    pub fn at(&self, p: Vec2) -> Option<u16> {
        if self.ts <= 0.0 {
            return None;
        }
        self.tile((p.x / self.ts).floor() as i32, (p.y / self.ts).floor() as i32)
    }

    /// Whether the wall piece on footprint `r` is a near wall: a room lies behind it as the view
    /// sees it (north of a piece running east-west, west of one running north-south; north,
    /// west or north-west of a square one). Those are the walls drawn low indoors.
    pub fn near(&self, r: Rect) -> bool {
        const BEYOND: f32 = 4.0;
        let c = r.center();
        let north = || self.at(vec2(c.x, r.y - BEYOND)).is_some();
        let west = || self.at(vec2(r.x - BEYOND, c.y)).is_some();
        if (r.w - r.h).abs() < 0.5 {
            north() || west() || self.at(vec2(r.x - BEYOND, r.y - BEYOND)).is_some()
        } else if r.w > r.h {
            north()
        } else {
            west()
        }
    }

    /// The rooms either side of the wall piece on footprint `r` as the view sees it: the one behind
    /// it (north of a piece running east-west, west of one running north-south; for a square one
    /// north, west or north-west, as [`Rooms::near`] looks) and the one in front of it (south,
    /// east; south-east). An inner wall has a room on both sides.
    pub fn sides(&self, r: Rect) -> (Option<u16>, Option<u16>) {
        const BEYOND: f32 = 4.0;
        let c = r.center();
        let (north, south) = (self.at(vec2(c.x, r.y - BEYOND)), self.at(vec2(c.x, r.bottom() + BEYOND)));
        let (west, east) = (self.at(vec2(r.x - BEYOND, c.y)), self.at(vec2(r.right() + BEYOND, c.y)));
        if (r.w - r.h).abs() < 0.5 {
            (north.or(west).or(self.at(vec2(r.x - BEYOND, r.y - BEYOND))), south.or(east).or(self.at(vec2(r.right() + BEYOND, r.bottom() + BEYOND))))
        } else if r.w > r.h {
            (north, south)
        } else {
            (west, east)
        }
    }

    /// Whether the near wall on footprint `r` may stand whole while the hero is in room `here`: an
    /// inner wall (a room on both sides, [`Rooms::sides`]) whose room behind isn't `here`, so it
    /// isn't one of the near walls of the hero's room. (Whether it would hide the hero, the room
    /// or someone is the caller's to ask.)
    pub fn whole_beside(&self, r: Rect, here: u16) -> bool {
        matches!(self.sides(r), (Some(behind), Some(_)) if behind != here)
    }

    /// Which way is inside for something standing on a wall with footprint `r` (a window: its
    /// hitbox, turned onto its wall), and the room there: the side of its long axis a room lies
    /// on. None when both sides or neither are in a room.
    pub fn inward(&self, r: Rect) -> Option<(Vec2, u16)> {
        let c = r.center();
        let reach = r.w.min(r.h) / 2.0 + 8.0;
        let (a, b) = if r.w >= r.h { (vec2(0.0, -1.0), vec2(0.0, 1.0)) } else { (vec2(-1.0, 0.0), vec2(1.0, 0.0)) };
        match (self.at(c + a * reach), self.at(c + b * reach)) {
            (Some(room), None) => Some((a, room)),
            (None, Some(room)) => Some((b, room)),
            _ => None,
        }
    }

    /// The tiles of room `room` (rows of runs: tile row, first column, how many).
    pub fn runs(&self, room: u16) -> Vec<(u32, u32, u32)> {
        let mut out = Vec::new();
        for y in 0..self.height {
            let row = &self.ids[(y * self.width) as usize..((y + 1) * self.width) as usize];
            let mut x = 0;
            while x < self.width {
                if row[x as usize] == room {
                    let start = x;
                    while x < self.width && row[x as usize] == room {
                        x += 1;
                    }
                    out.push((y, start, x - start));
                } else {
                    x += 1;
                }
            }
        }
        out
    }

    /// How many tiles room `room` has.
    pub fn size(&self, room: u16) -> usize {
        self.ids.iter().filter(|&&r| r == room && room > 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: f32 = 32.0;

    /// Thin wall pieces as the example builds them: east-west ones 32 x 8 standing in the top
    /// quarter of the tile row south of the room, north-south ones 8 x 32 in the east quarter of
    /// the column west of it.
    fn row(x0: u32, x1: u32, y: f32) -> Vec<Rect> {
        (x0..x1).map(|x| Rect::new(x as f32 * T, y * T - 8.0, T, 8.0)).collect()
    }

    fn column(x: f32, y0: u32, y1: u32) -> Vec<Rect> {
        (y0..y1).map(|y| Rect::new(x * T - 8.0, y as f32 * T, 8.0, T)).collect()
    }

    /// A room of tiles 1..=6 x 2..=5 on a 9 x 8 map: its north wall at the foot of row 1, west wall
    /// at the east side of column 0, east wall west of column 7 (the east side of column 6), south
    /// wall at the top of row 6.
    fn closed() -> Vec<Rect> {
        let mut w = row(1, 7, 2.0);
        w.extend(column(1.0, 2, 6));
        w.extend(column(7.0, 2, 6).into_iter().map(|r| Rect::new(r.x + 8.0 - 8.0, r.y, r.w, r.h)));
        w.extend(row(1, 7, 6.0).into_iter().map(|r| Rect::new(r.x, r.y + 8.0, r.w, r.h)));
        w
    }

    #[test]
    fn a_closed_room_is_found_and_its_near_walls_are_the_south_and_east_ones() {
        let walls = closed();
        let rooms = Rooms::from_walls(9, 8, T, &walls);
        assert_eq!(rooms.count, 1, "{rooms:?}");
        for (x, y) in [(1, 2), (6, 2), (1, 5), (6, 5), (3, 4)] {
            assert_eq!(rooms.tile(x, y), Some(1), "({x},{y})");
        }
        for (x, y) in [(0, 0), (0, 3), (3, 1), (7, 3), (3, 6), (8, 7)] {
            assert_eq!(rooms.tile(x, y), None, "({x},{y}) is outside");
        }
        assert_eq!(rooms.size(1), 24);
        // North and west: far walls, whole; south and east: near walls, low.
        let north = row(1, 7, 2.0);
        assert!(north.iter().all(|r| !rooms.near(*r)));
        assert!(column(1.0, 2, 6).iter().all(|r| !rooms.near(*r)));
        assert!(column(7.0, 2, 6).iter().all(|r| rooms.near(*r)));
        assert!(row(1, 7, 6.0).into_iter().map(|r| Rect::new(r.x, r.y + 8.0, r.w, r.h)).all(|r| rooms.near(r)));
        // A window on the north wall looks into the room to the south, one on the east wall to the
        // west.
        let window = Rect::new(3.0 * T - 4.0, 2.0 * T - 12.0, 40.0, 12.0);
        assert_eq!(rooms.inward(window), Some((vec2(0.0, 1.0), 1)));
        let side = Rect::new(7.0 * T - 10.0, 3.0 * T, 12.0, 40.0);
        assert_eq!(rooms.inward(side), Some((vec2(-1.0, 0.0), 1)));
        // The key follows the walls.
        assert_eq!(rooms.key, Rooms::from_walls(9, 8, T, &walls).key);
        assert_ne!(rooms.key, Rooms::from_walls(9, 8, T, &walls[1..]).key);
    }

    #[test]
    fn a_gap_in_the_walls_lets_the_room_out_and_an_inner_wall_makes_two() {
        // One piece of the south wall left out: no room, nothing near.
        let mut walls = closed();
        let gap = walls.iter().position(|r| (r.y - 6.0 * T).abs() < 0.5 && (r.x - 3.0 * T).abs() < 0.5).unwrap();
        walls.remove(gap);
        let open = Rooms::from_walls(9, 8, T, &walls);
        assert_eq!(open.count, 0);
        assert!(!open.near(Rect::new(4.0 * T, 6.0 * T, T, 8.0)));
        // An inner wall across the room, between rows 3 and 4: two rooms; the inner wall is near
        // for the northern one.
        let mut walls = closed();
        let inner = row(1, 7, 4.0);
        walls.extend(inner.iter().copied());
        let two = Rooms::from_walls(9, 8, T, &walls);
        assert_eq!(two.count, 2);
        assert_ne!(two.tile(3, 3), two.tile(3, 4));
        assert!(inner.iter().all(|r| two.near(*r)));
        // Its sides: the northern room behind it, the southern one in front; it may stand whole
        // while the hero is in the southern room, not in the northern one. The outer south wall
        // has no room in front: never.
        let (north, south) = (two.tile(3, 3).unwrap(), two.tile(3, 4).unwrap());
        assert!(inner.iter().all(|r| two.sides(*r) == (Some(north), Some(south))));
        assert!(inner.iter().all(|r| two.whole_beside(*r, south) && !two.whole_beside(*r, north)));
        let outer = Rect::new(3.0 * T, 6.0 * T, T, 8.0);
        assert_eq!(two.sides(outer), (Some(south), None));
        assert!(!two.whole_beside(outer, north) && !two.whole_beside(outer, south));
        // A doorway in it (one piece left out): one room again.
        let mut walls = closed();
        walls.extend(inner.iter().enumerate().filter(|(k, _)| *k != 2).map(|(_, r)| *r));
        let one = Rooms::from_walls(9, 8, T, &walls);
        assert_eq!(one.count, 1);
        assert_eq!(one.tile(3, 3), one.tile(3, 4));
    }

    #[test]
    fn walls_on_the_maps_edge_close_a_room_and_square_pieces_are_wall() {
        // A 4 x 4 map walled by whole tiles round its edge: the 2 x 2 inside is a room.
        let mut walls = Vec::new();
        for k in 0..4 {
            for (x, y) in [(k, 0), (k, 3), (0, k), (3, k)] {
                walls.push(Rect::new(x as f32 * T, y as f32 * T, T, T));
            }
        }
        let rooms = Rooms::from_walls(4, 4, T, &walls);
        assert_eq!(rooms.count, 1);
        assert_eq!((rooms.tile(1, 1), rooms.tile(2, 2), rooms.tile(0, 0)), (Some(1), Some(1), None));
        // The south and east squares are near (the room north, west or north-west of them); the
        // north and west ones, and the corners away from the room, are far.
        assert!(rooms.near(Rect::new(T, 3.0 * T, T, T)) && rooms.near(Rect::new(3.0 * T, T, T, T)) && rooms.near(Rect::new(3.0 * T, 3.0 * T, T, T)));
        assert!(!rooms.near(Rect::new(T, 0.0, T, T)) && !rooms.near(Rect::new(0.0, T, T, T)) && !rooms.near(Rect::new(0.0, 3.0 * T, T, T)));
        // Thin pieces right on the map's edge close it too.
        let mut edge = row(0, 3, 0.25);
        edge.extend(column(0.25, 0, 3));
        edge.extend(column(3.0, 0, 3));
        edge.extend(row(0, 3, 3.0));
        assert_eq!(Rooms::from_walls(3, 3, T, &edge).count, 1);
    }

    #[test]
    fn a_round_room_is_a_room_whatever_its_doorway() {
        // A ring 12 tiles across, 16 px thick, on a 14 x 14 map, its doorway to the south as the
        // wizard's tower's: the inside is one room, the corners outside it none.
        let ring = crate::grid::Ring { outer: Rect::new(T, T, 12.0 * T, 12.0 * T), thick: 16.0, doors: vec![(vec2(7.0 * T, 13.0 * T), vec2(0.0, 1.0), 64.0)] };
        let rooms = Rooms::from_parts(14, 14, T, &[], std::slice::from_ref(&ring));
        assert_eq!(rooms.count, 1, "{rooms:?}");
        for (x, y) in [(7, 7), (3, 7), (10, 7), (7, 2), (7, 11)] {
            assert_eq!(rooms.tile(x, y), Some(1), "({x},{y}) is inside");
        }
        for (x, y) in [(0, 0), (1, 1), (12, 12), (13, 7), (7, 13)] {
            assert_eq!(rooms.tile(x, y), None, "({x},{y}) is outside");
        }
        // The key follows the ring.
        assert_ne!(rooms.key, Rooms::from_walls(14, 14, T, &[]).key);
    }
}
