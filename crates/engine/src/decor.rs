//! Decorations: trees, rocks, flowers, fences, walls and buildings placed freely on a map (pixel
//! positions, not tiles). A decoration is a picture of an ordinary prop definition with that
//! prop's hitbox, solidity and light, but without uid, state changes or triggers, so a map can
//! hold tens of thousands of them cheaply; a prop that does something (a choppable tree, a door)
//! is placed as an entity instead.
//!
//! Scatter sets ([`ScatterDef`], `defs/scatter.ron`) place many at once (a forest, flowers in a
//! meadow); wall sets (`PropDef::pieces`) pick their pieces by the neighbours, like auto-tiling.

use serde::{Deserialize, Serialize};

use crate::defs::Database;

/// Where a decoration is drawn relative to characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DecorLayer {
    /// On the ground, under everyone (rugs, puddles, flowers lying flat).
    Flat,
    /// Sorted with characters by its feet (trees, rocks, walls, houses).
    #[default]
    Sorted,
    /// Over everyone (treetops, roofs, arches).
    Above,
}

impl DecorLayer {
    pub const ALL: [DecorLayer; 3] = [DecorLayer::Flat, DecorLayer::Sorted, DecorLayer::Above];
    pub fn label(self) -> &'static str {
        match self {
            DecorLayer::Flat => "Flat",
            DecorLayer::Sorted => "Sorted",
            DecorLayer::Above => "Above",
        }
    }
    pub fn parse(s: &str) -> Option<DecorLayer> {
        DecorLayer::ALL.into_iter().find(|l| l.label().eq_ignore_ascii_case(s))
    }
}

/// One decoration on a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Decor {
    /// Index into the map's `decor_defs` (prop ids).
    pub def: u16,
    /// Feet position in world pixels (the picture's bottom middle).
    pub x: i32,
    pub y: i32,
    /// Mirrored left to right.
    pub flip: bool,
    /// The prop state whose picture it shows (0 = the default state).
    pub state: u8,
    pub layer: DecorLayer,
    /// Degrees turned beyond its quarter turns, the way they go (0.42; −44 to 45): props that
    /// turn freely ([`crate::defs::PropDef::turns_freely`]). Not in the map file's binary part,
    /// whose layout is frozen: a map writes these in its RON part (`map::io`, `decor_angles`).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub angle: i16,
}

impl Decor {
    /// The two high bits of [`Decor::state`] hold a quarter turn (props that turn, see
    /// [`crate::defs::PropDef::turns`]); the map format stays as it was, and older versions read
    /// a turned decoration's state as out of range (the default state).
    pub const TURN_SHIFT: u8 = 6;

    /// The prop state it shows (0 = the default state).
    pub fn state_index(&self) -> usize {
        (self.state & ((1 << Self::TURN_SHIFT) - 1)) as usize
    }

    /// Quarter turns from facing south (0..3: south, west, north, east).
    pub fn turn(&self) -> u8 {
        self.state >> Self::TURN_SHIFT
    }

    /// Sets the quarter turns (0..3), keeping the state.
    pub fn set_turn(&mut self, turn: u8) {
        self.state = (self.state & ((1 << Self::TURN_SHIFT) - 1)) | ((turn & 3) << Self::TURN_SHIFT);
    }

    /// The way it faces (turned decorations of props that turn).
    pub fn facing(&self) -> crate::entity::Facing {
        turn_facing(self.turn())
    }

    /// Its [`Decor::angle`] as prop `p` takes it: for a prop that turns freely, else 0.
    pub fn angle_for(&self, p: &crate::defs::PropDef) -> f32 {
        if p.turns_freely() {
            self.angle as f32
        } else {
            0.0
        }
    }

    /// How far it is turned in all, in degrees (0 to 359): its quarter turns and its
    /// [`Decor::angle`].
    pub fn degrees(&self) -> i32 {
        total_degrees(self.turn(), self.angle)
    }

    /// Turns it to `degrees` in all: the nearest quarter turn and what is left beyond it
    /// ([`split_degrees`]).
    pub fn set_degrees(&mut self, degrees: i32) {
        let (turn, angle) = split_degrees(degrees);
        self.set_turn(turn);
        self.angle = angle;
    }
}

/// An angle in whole degrees, split into the nearest quarter turn (0..3, the way [`turn_facing`]
/// counts them) and the degrees beyond it (−44 to 45).
pub fn split_degrees(degrees: i32) -> (u8, i16) {
    let d = degrees.rem_euclid(360);
    // (45 goes with the quarter before it, −45 with the one after: −44..=45.)
    let turn = (d + 44).div_euclid(90).rem_euclid(4);
    let rest = d - turn * 90;
    let rest = if rest > 180 { rest - 360 } else { rest };
    (turn as u8, rest as i16)
}

/// The whole angle (0 to 359 degrees) of `turn` quarter turns and `angle` degrees beyond them.
pub fn total_degrees(turn: u8, angle: i16) -> i32 {
    (turn as i32 * 90 + angle as i32).rem_euclid(360)
}

/// The facing of `turn` quarter turns: south, west, north, east.
pub fn turn_facing(turn: u8) -> crate::entity::Facing {
    use crate::entity::Facing;
    [Facing::Down, Facing::Left, Facing::Up, Facing::Right][(turn & 3) as usize]
}

/// The quarter turns of facing `f` ([`turn_facing`]'s inverse).
pub fn facing_turn(f: crate::entity::Facing) -> u8 {
    use crate::entity::Facing;
    match f {
        Facing::Down => 0,
        Facing::Left => 1,
        Facing::Up => 2,
        Facing::Right => 3,
    }
}

/// A scatter set: props placed at random by the scatter brush (a forest, a flower meadow).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ScatterDef {
    pub id: String,
    pub name: String,
    /// Prop ids and how often each comes (weights).
    pub props: Vec<(String, u32)>,
    /// Decorations per tile at full strength (0.05 = a sparse wood, 0.5 = flowers).
    pub density: f32,
    /// The least distance between two of them, in pixels.
    pub spacing: f32,
    /// Mirror half of them at random.
    pub flip: bool,
    pub layer: DecorLayer,
}

impl Default for ScatterDef {
    fn default() -> Self {
        ScatterDef { id: String::new(), name: String::new(), props: Vec::new(), density: 0.15, spacing: 24.0, flip: true, layer: DecorLayer::Sorted }
    }
}

impl ScatterDef {
    pub fn fresh(id: &str) -> Self {
        ScatterDef { id: id.to_string(), name: "New scatter set".into(), ..Default::default() }
    }

    /// Points for a brush of `radius` px at `center`: about `density` per tile, at least
    /// `spacing` apart from each other and from `existing` (positions already on the map), each
    /// with its prop (weighted) and a flip. Deterministic for a `seed`.
    pub fn scatter(&self, center: (f32, f32), radius: f32, existing: &[(f32, f32)], seed: u64) -> Vec<(String, f32, f32, bool)> {
        let total: u32 = self.props.iter().map(|p| p.1).sum();
        if total == 0 || radius <= 0.0 {
            return Vec::new();
        }
        let ts = crate::project::TILE_SIZE as f32;
        let area = std::f32::consts::PI * radius * radius / (ts * ts);
        let want = (area * self.density.max(0.0)).round() as usize;
        let mut rng = Rng(seed | 1);
        let mut placed: Vec<(f32, f32)> = Vec::new();
        let mut out = Vec::new();
        let min2 = self.spacing.max(0.0).powi(2);
        // Darts: try a few times as many points as wanted, keep those far enough apart.
        for _ in 0..want * 8 {
            if out.len() >= want {
                break;
            }
            let (a, d) = (rng.f() * std::f32::consts::TAU, rng.f().sqrt() * radius);
            let p = (center.0 + a.cos() * d, center.1 + a.sin() * d);
            let far = |q: &(f32, f32)| (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) >= min2;
            if !placed.iter().all(far) || !existing.iter().all(far) {
                continue;
            }
            let mut pick = (rng.f() * total as f32) as u32;
            let prop = self.props.iter().find(|(_, w)| {
                if pick < *w {
                    true
                } else {
                    pick -= w;
                    false
                }
            });
            let Some((prop, _)) = prop else { continue };
            placed.push(p);
            out.push((prop.clone(), p.0.round(), p.1.round(), self.flip && rng.f() < 0.5));
        }
        out
    }
}

/// A small xorshift generator (scatter positions; no dependency).
struct Rng(u64);

impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The pieces of a wall set by neighbour mask: bit 1 = a piece of the set north, 2 = east, 4 =
/// south, 8 = west (`PropDef::pieces[mask]`; empty = the set's own prop).
pub const NORTH: usize = 1;
pub const EAST: usize = 2;
pub const SOUTH: usize = 4;
pub const WEST: usize = 8;

/// What a map's decorations do, by `decor_defs` slot: built when a map is entered (and by the
/// editor) from the prop definitions.
#[derive(Clone, Debug, Default)]
pub struct DecorLook {
    /// Hitbox size (w, h) in pixels, bottom-centred at the feet.
    pub hitbox: [f32; 2],
    pub solid: bool,
    pub low: bool,
    pub climb: bool,
    /// The Athletics DC to climb it (0 = a ladder: none).
    pub climb_dc: u32,
    /// Difficult terrain / lightly obscuring where it stands (fights).
    pub difficult: bool,
    pub obscures: bool,
    /// The prop turns in quarters ([`crate::defs::PropDef::turns`]): turned decorations swap the
    /// hitbox's sides.
    pub turns: bool,
    /// The prop turns by any angle too ([`crate::defs::PropDef::turns_freely`]): a decoration's
    /// [`Decor::angle`] turns its hitbox ([`DecorLook::turned_at`]).
    pub free: bool,
    /// A round building ([`crate::defs::BuildingShape::round`]): what stops is the ellipse inside
    /// the hitbox, not its corners.
    pub round: bool,
    /// A round room's shape ([`crate::defs::BuildingShape::room_wall`]): what stops is its ring
    /// of wall, open at its doorways ([`DecorLook::ring_at`]).
    pub room: Option<std::sync::Arc<crate::defs::BuildingShape>>,
    /// A building: placed mirrored, its model is drawn with width and depth swapped about its
    /// middle, and so is its hitbox ([`DecorLook::rect_at`]).
    pub building: bool,
}

impl DecorLook {
    pub fn of(db: &Database, id: &str, state: u8) -> DecorLook {
        match db.prop(id) {
            Some(d) => DecorLook { hitbox: d.hitbox, solid: d.state_look(state as usize).1, low: d.low, climb: d.climb, climb_dc: d.climb_dc, difficult: d.difficult, obscures: d.obscures, turns: d.turns(), free: d.turns_freely(), round: d.building.as_ref().is_some_and(|b| b.round), room: d.building.as_ref().filter(|b| b.is_room()).map(|b| std::sync::Arc::new(b.clone())), building: d.building.is_some() },
            None => DecorLook::default(),
        }
    }

    /// The hitbox at feet (x, y), as (x, y, w, h).
    pub fn rect(&self, x: f32, y: f32) -> (f32, f32, f32, f32) {
        (x - self.hitbox[0] / 2.0, y - self.hitbox[1], self.hitbox[0], self.hitbox[1])
    }

    /// The hitbox of decoration `d` (turned a quarter: its sides swapped; a building placed
    /// mirrored: its sides swapped about its middle, as its model is drawn), as (x, y, w, h). Turned
    /// by an angle ([`DecorLook::turned_at`]): the upright rectangle round it.
    pub fn rect_at(&self, d: &Decor) -> (f32, f32, f32, f32) {
        if let Some(t) = self.turned_at(d) {
            let b = t.bounds();
            return (b.x, b.y, b.w, b.h);
        }
        self.upright_at(d)
    }

    /// [`DecorLook::rect_at`] before any angle: the quarter-turned hitbox.
    fn upright_at(&self, d: &Decor) -> (f32, f32, f32, f32) {
        let [w, h] = if self.turns && d.turn() % 2 == 1 { [self.hitbox[1], self.hitbox[0]] } else { self.hitbox };
        if self.building && d.flip {
            return (d.x as f32 - h / 2.0, d.y as f32 - h / 2.0 - w / 2.0, h, w);
        }
        (d.x as f32 - w / 2.0, d.y as f32 - h, w, h)
    }

    /// The hitbox of decoration `d` turned by its [`Decor::angle`] about its middle, for a prop
    /// that turns freely and a decoration turned so; None for anything upright.
    pub fn turned_at(&self, d: &Decor) -> Option<crate::grid::Turned> {
        if !self.free || d.angle == 0 {
            return None;
        }
        let (x, y, w, h) = self.upright_at(d);
        Some(crate::grid::Turned::of(gfx::prelude::Rect::new(x, y, w, h), d.angle as f32))
    }

    /// A round room's ring of wall where decoration `d` stands ([`crate::building::Placed::ring`]).
    pub fn ring_at(&self, d: &Decor) -> Option<crate::grid::Ring> {
        let shape = self.room.as_deref()?;
        let facing = if self.turns { d.facing() } else { crate::entity::Facing::Down };
        crate::building::Placed { shape, hitbox: self.hitbox, feet: gfx::prelude::vec2(d.x as f32, d.y as f32), facing }.ring(d.flip)
    }

    /// Whether rectangle `r` overlaps what of decoration `d` stops: its hitbox, for a round
    /// building the ellipse inside it, for a round room its ring of wall.
    pub fn overlaps_at(&self, d: &Decor, r: gfx::prelude::Rect) -> bool {
        let (x, y, w, h) = self.rect_at(d);
        let hit = gfx::prelude::Rect::new(x, y, w, h);
        if let Some(t) = self.turned_at(d) {
            t.overlaps(r)
        } else if let Some(ring) = self.ring_at(d) {
            ring.overlaps(r)
        } else if self.round {
            crate::grid::ellipse_overlaps(hit, r)
        } else {
            hit.overlaps(&r)
        }
    }

    /// Whether the straight line from `a` to `b` passes through what of decoration `d` stops
    /// ([`crate::grid::segment_crosses`], the ellipse for a round building, the ring for a round
    /// room).
    pub fn crossed_at(&self, d: &Decor, a: gfx::prelude::Vec2, b: gfx::prelude::Vec2) -> bool {
        let (x, y, w, h) = self.rect_at(d);
        let hit = gfx::prelude::Rect::new(x, y, w, h);
        if let Some(t) = self.turned_at(d) {
            t.crosses(a, b)
        } else if let Some(ring) = self.ring_at(d) {
            ring.crossed(a, b)
        } else if self.round {
            crate::grid::segment_crosses_ellipse(a, b, hit)
        } else {
            crate::grid::segment_crosses(a, b, hit)
        }
    }
}

/// The tiles a solid hitbox `r` (world pixels) covers as route planning counts them: those whose
/// inner square (2 px in) it overlaps, or for a round one (`round`) the ellipse inside it.
pub fn covered_tiles(r: gfx::prelude::Rect, round: bool, ts: f32) -> impl Iterator<Item = (i32, i32)> {
    let (x0, y0) = ((r.x / ts).floor() as i32, (r.y / ts).floor() as i32);
    let (x1, y1) = (((r.x + r.w) / ts).floor() as i32, ((r.y + r.h) / ts).floor() as i32);
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y))).filter(move |&(x, y)| {
        let inner = gfx::prelude::Rect::new(x as f32 * ts + 2.0, y as f32 * ts + 2.0, ts - 4.0, ts - 4.0);
        if round {
            crate::grid::ellipse_overlaps(r, inner)
        } else {
            r.overlaps(&inner)
        }
    })
}

/// Whether hitbox `r` is a thin piece lying along one side of tile (`tx`, `ty`) (within the tile's
/// outer quarter on that side and no further in) whose tile across that side `closed` says is shut
/// anyway (off the map, solid ground). Such a piece doesn't take the tile from route planning: it is
/// the edge it stands on (a room's south wall along the map's last row of tiles leaves the strip of
/// floor before it walkable; walking stops at the piece's own hitbox). Inner walls, with a room
/// across, still take the tile.
pub fn on_closed_edge(r: gfx::prelude::Rect, tx: i32, ty: i32, ts: f32, closed: impl Fn(i32, i32) -> bool) -> bool {
    thin_sides(r, tx, ty, ts).into_iter().any(|s| {
        let (ax, ay) = s.across(tx, ty);
        closed(ax, ay)
    })
}

/// A side of a tile ([`thin_sides`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    South,
    North,
    East,
    West,
}

impl Side {
    /// The tile across this side of tile (`tx`, `ty`).
    pub fn across(self, tx: i32, ty: i32) -> (i32, i32) {
        match self {
            Side::South => (tx, ty + 1),
            Side::North => (tx, ty - 1),
            Side::East => (tx + 1, ty),
            Side::West => (tx - 1, ty),
        }
    }
}

/// The sides of tile (`tx`, `ty`) that hitbox `r` is a thin piece along: it lies within the tile's
/// outer quarter on that side and no further in, and spans the tile along it (or lies inside it).
/// Such a piece is the edge between the tile and the one across, not the tile (0.41: route
/// planning cuts that edge, [`thin_wall_edges`]; with the tile across shut anyway it is nothing to
/// plan round, [`on_closed_edge`]).
pub fn thin_sides(r: gfx::prelude::Rect, tx: i32, ty: i32, ts: f32) -> Vec<Side> {
    const EPS: f32 = 0.5;
    let (x0, y0) = (tx as f32 * ts, ty as f32 * ts);
    let (x1, y1) = (x0 + ts, y0 + ts);
    let q = ts / 4.0 + EPS;
    let across_x = r.x > x0 - EPS && r.x + r.w < x1 + EPS;
    let across_y = r.y > y0 - EPS && r.y + r.h < y1 + EPS;
    let along_x = r.x + r.w > x0 && r.x < x1 && (across_x || r.w >= ts - EPS);
    let along_y = r.y + r.h > y0 && r.y < y1 && (across_y || r.h >= ts - EPS);
    let mut out = Vec::new();
    if r.y >= y1 - q && r.y + r.h <= y1 + EPS && along_x {
        out.push(Side::South);
    }
    if r.y + r.h <= y0 + q && r.y >= y0 - EPS && along_x {
        out.push(Side::North);
    }
    if r.x >= x1 - q && r.x + r.w <= x1 + EPS && along_y {
        out.push(Side::East);
    }
    if r.x + r.w <= x0 + q && r.x >= x0 - EPS && along_y {
        out.push(Side::West);
    }
    out
}

/// A cut edge to the south of a tile ([`thin_wall_edges`]): between (x, y) and (x, y + 1).
pub const EDGE_S: u8 = 1;
/// A cut edge to the east of a tile: between (x, y) and (x + 1, y).
pub const EDGE_E: u8 = 2;
/// A thin wall stands in the tile (along one of its sides): fights still count the tile closed.
pub const EDGE_THIN: u8 = 4;
/// A thin wall stands in the tile along its north, south, west or east side (its own piece, not
/// the neighbour's): what stands there keeps off that strip.
pub const EDGE_IN: [u8; 4] = [8, 16, 32, 64];

/// The edges thin solid decorations of `map` cut (0.41, *Interiors*): one entry a tile, row by row,
/// [`EDGE_S`] and [`EDGE_E`] for its south and east edges (a north or west edge is its neighbour's
/// south or east), [`EDGE_THIN`] on the tiles such a piece stands in. A thin wall between two rooms
/// leaves the floor on both its sides to walk; only the edge it stands on is shut. `solid` is what
/// is shut before the decorations (the collision layer, the painted ground), as the game asks.
pub fn thin_wall_edges(map: &crate::map::Map, db: &Database, solid: &[bool]) -> Vec<u8> {
    let looks: Vec<DecorLook> = map.decor_defs.iter().map(|id| DecorLook::of(db, id, 0)).collect();
    let mut edges = vec![0u8; (map.width * map.height) as usize];
    let closed = |cx: i32, cy: i32| !map.in_bounds(cx, cy) || solid.get((cy as u32 * map.width + cx as u32) as usize).copied().unwrap_or(true);
    for d in &map.decor {
        let Some(l) = looks.get(d.def as usize).filter(|l| l.solid && !l.round && l.ring_at(d).is_none() && l.turned_at(d).is_none()) else { continue };
        let (x, y, w, h) = l.rect_at(d);
        mark_thin_edges(gfx::prelude::Rect::new(x, y, w, h), map.width, map.height, &mut edges, closed, |tx, ty| painted_walkable(map, tx, ty));
    }
    edges
}

/// Marks the edges a solid hitbox `r` is thin along in `edges` (a map `w` x `h` tiles, as
/// [`thin_wall_edges`]), and [`EDGE_THIN`] on the tiles where what is across is open (`closed`
/// says it isn't). Not in the tiles `skip` names (painted walkable: the piece stops nobody there).
pub fn mark_thin_edges(r: gfx::prelude::Rect, w: u32, h: u32, edges: &mut [u8], closed: impl Fn(i32, i32) -> bool, skip: impl Fn(i32, i32) -> bool) {
    let ts = crate::project::TILE_SIZE as f32;
    let inside = |x: i32, y: i32| x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h;
    for (tx, ty) in covered_tiles(r, false, ts).filter(|&(tx, ty)| !skip(tx, ty)) {
        let sides = thin_sides(r, tx, ty, ts);
        if inside(tx, ty) && sides.iter().any(|s| {
            let (ax, ay) = s.across(tx, ty);
            !closed(ax, ay)
        }) {
            edges[(ty as u32 * w + tx as u32) as usize] |= EDGE_THIN;
        }
        for s in sides {
            if inside(tx, ty) {
                let k = match s {
                    Side::North => 0,
                    Side::South => 1,
                    Side::West => 2,
                    Side::East => 3,
                };
                edges[(ty as u32 * w + tx as u32) as usize] |= EDGE_IN[k];
            }
            let (ex, ey, bit) = match s {
                Side::South => (tx, ty, EDGE_S),
                Side::North => (tx, ty - 1, EDGE_S),
                Side::East => (tx, ty, EDGE_E),
                Side::West => (tx - 1, ty, EDGE_E),
            };
            if inside(ex, ey) {
                edges[(ey as u32 * w + ex as u32) as usize] |= bit;
            }
        }
    }
}

/// Whether tile (x, y) of `map` is painted walkable in its collision layer.
fn painted_walkable(map: &crate::map::Map, x: i32, y: i32) -> bool {
    map.in_bounds(x, y) && map.collision_at(x as u32, y as u32) == crate::map::CollisionOverride::Walkable
}

/// Whether a step from tile `a` to neighbouring tile `b` (eight ways) crosses an edge `edges` (a
/// map `w` tiles wide, as [`thin_wall_edges`]) cuts: a straight step its edge, a diagonal one any
/// of the four edges meeting at the corner it passes (no squeezing past a wall's end).
pub fn step_cut(edges: &[u8], w: u32, a: (i32, i32), b: (i32, i32)) -> bool {
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x as u32 >= w { 0 } else { edges.get((y as u32 * w + x as u32) as usize).copied().unwrap_or(0) };
    // (The edge between two tiles side by side.)
    let cut = |p: (i32, i32), q: (i32, i32)| {
        if p.1 == q.1 {
            at(p.0.min(q.0), p.1) & EDGE_E != 0
        } else {
            at(p.0, p.1.min(q.1)) & EDGE_S != 0
        }
    };
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if edges.is_empty() || dx.abs() > 1 || dy.abs() > 1 || (dx == 0 && dy == 0) {
        return false;
    }
    if dx == 0 || dy == 0 {
        return cut(a, b);
    }
    let (h, v) = ((b.0, a.1), (a.0, b.1));
    cut(a, h) || cut(h, b) || cut(a, v) || cut(v, b)
}

/// Marks the tiles solid decorations of `map` take in `solid` (one entry per tile) as the game's
/// route planning counts them when nothing moves: those whose inner square (2 px in) a hitbox
/// overlaps ([`covered_tiles`]), a round room's ring of wall, but not a tile a thin piece lies along
/// the side of ([`thin_sides`]): that piece cuts the edge it stands on, not the tile (0.41; the
/// edges are [`thin_wall_edges`], asked with `solid` as it was before this call).
pub fn mark_solid_tiles(map: &crate::map::Map, db: &Database, solid: &mut [bool]) {
    let ts = crate::project::TILE_SIZE as f32;
    let looks: Vec<DecorLook> = map.decor_defs.iter().map(|id| DecorLook::of(db, id, 0)).collect();
    for d in &map.decor {
        let Some(l) = looks.get(d.def as usize).filter(|l| l.solid) else { continue };
        let tiles: Vec<(i32, i32)> = match (l.ring_at(d), l.turned_at(d)) {
            (Some(ring), _) => ring.covered_tiles(ts),
            (None, Some(t)) => t.covered_tiles(ts),
            (None, None) => {
                let (x, y, w, h) = l.rect_at(d);
                let r = gfx::prelude::Rect::new(x, y, w, h);
                // (As the game marks them when a map is entered: `Game::enter_map_now`.)
                covered_tiles(r, l.round, ts).filter(|&(tx, ty)| l.round || thin_sides(r, tx, ty, ts).is_empty()).collect()
            }
        };
        for (tx, ty) in tiles.into_iter().filter(|&(tx, ty)| map.in_bounds(tx, ty)) {
            solid[(ty as u32 * map.width + tx as u32) as usize] = true;
        }
    }
}

/// The tiles and edges of `map` for walking as the game plans routes when nothing moves (0.41):
/// `solid` (what is shut before the decorations: the collision layer, the painted ground) gets the
/// tiles solid decorations take ([`mark_solid_tiles`]), and the edges thin pieces cut come back
/// ([`thin_wall_edges`], one entry a tile; ask a step with [`step_cut`]).
pub fn walk_grids(map: &crate::map::Map, db: &Database, solid: &mut [bool]) -> Vec<u8> {
    let edges = thin_wall_edges(map, db, solid);
    mark_solid_tiles(map, db, solid);
    edges
}

/// The cut edges of tile (`x`, `y`) as its sides (north, south, west, east), from `edges` (a map `w`
/// x `h` tiles, as [`thin_wall_edges`]): a step from the tile across that side is cut.
pub fn cut_sides(edges: &[u8], w: u32, h: u32, x: i32, y: i32) -> [bool; 4] {
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x as u32 >= w || y as u32 >= h { 0 } else { edges.get((y as u32 * w + x as u32) as usize).copied().unwrap_or(0) };
    [at(x, y - 1) & EDGE_S != 0, at(x, y) & EDGE_S != 0, at(x - 1, y) & EDGE_E != 0, at(x, y) & EDGE_E != 0]
}

/// The decorations of a map by chunk (`map::CHUNK_SIZE` tiles), for drawing what is on screen
/// and testing collision near a point without looking at all of them.
#[derive(Clone, Debug, Default)]
pub struct DecorIndex {
    chunks_w: u32,
    chunks_h: u32,
    /// Decoration indices per chunk (by their feet).
    cells: Vec<Vec<u32>>,
}

/// How far a picture may reach out of its feet's chunk (pixels): drawing looks this far around.
pub const REACH: f32 = 256.0;

impl DecorIndex {
    /// About what it holds (bytes; `RUSTPG_PERF`'s memory lines).
    pub fn bytes(&self) -> usize {
        self.cells.iter().map(|c| std::mem::size_of::<Vec<u32>>() + c.len() * 4).sum()
    }

    pub fn build(decor: &[Decor], width: u32, height: u32) -> Self {
        let span = (crate::map::CHUNK_SIZE * crate::project::TILE_SIZE) as i32;
        let (cw, ch) = (width.div_ceil(crate::map::CHUNK_SIZE).max(1), height.div_ceil(crate::map::CHUNK_SIZE).max(1));
        let mut cells = vec![Vec::new(); (cw * ch) as usize];
        for (i, d) in decor.iter().enumerate() {
            let cx = (d.x.div_euclid(span)).clamp(0, cw as i32 - 1) as u32;
            let cy = (d.y.div_euclid(span)).clamp(0, ch as i32 - 1) as u32;
            cells[(cy * cw + cx) as usize].push(i as u32);
        }
        DecorIndex { chunks_w: cw, chunks_h: ch, cells }
    }

    /// Indices of the decorations whose feet lie in the chunks overlapping the rectangle
    /// (world pixels) grown by `margin`.
    pub fn near(&self, x: f32, y: f32, w: f32, h: f32, margin: f32) -> impl Iterator<Item = u32> + '_ {
        let span = (crate::map::CHUNK_SIZE * crate::project::TILE_SIZE) as f32;
        let cx0 = ((x - margin) / span).floor().max(0.0) as u32;
        let cy0 = ((y - margin) / span).floor().max(0.0) as u32;
        let cx1 = (((x + w + margin) / span).floor().max(0.0) as u32).min(self.chunks_w.saturating_sub(1));
        let cy1 = (((y + h + margin) / span).floor().max(0.0) as u32).min(self.chunks_h.saturating_sub(1));
        (cy0..=cy1).flat_map(move |cy| (cx0..=cx1).map(move |cx| (cy * self.chunks_w + cx) as usize)).filter_map(|i| self.cells.get(i)).flatten().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_decoration_keeps_its_state_and_turns_its_hitbox() {
        let mut d = Decor { def: 0, x: 100, y: 200, flip: false, state: 2, layer: DecorLayer::Sorted, angle: 0 };
        d.set_turn(1);
        assert_eq!((d.state_index(), d.turn(), d.facing()), (2, 1, crate::entity::Facing::Left));
        d.set_turn(6);
        assert_eq!((d.state_index(), d.turn()), (2, 2));
        let look = DecorLook { hitbox: [64.0, 32.0], turns: true, ..Default::default() };
        assert_eq!(look.rect_at(&d), (68.0, 168.0, 64.0, 32.0));
        d.set_turn(3);
        assert_eq!(look.rect_at(&d), (84.0, 136.0, 32.0, 64.0));
        // Props that don't turn keep their hitbox whatever the bits say.
        assert_eq!(DecorLook { turns: false, ..look }.rect_at(&d), (68.0, 168.0, 64.0, 32.0));
        for t in 0..4 {
            assert_eq!(facing_turn(turn_facing(t)), t);
        }
    }

    /// An angle beyond quarter turns (0.42) turns the hitbox about its middle, for a prop that
    /// turns freely only; whole degrees split into the nearest quarter and what is left.
    #[test]
    fn a_freely_turned_decoration_stops_by_its_turned_hitbox() {
        assert_eq!(split_degrees(0), (0, 0));
        assert_eq!(split_degrees(30), (0, 30));
        assert_eq!(split_degrees(45), (0, 45));
        assert_eq!(split_degrees(46), (1, -44));
        assert_eq!(split_degrees(-30), (0, -30));
        assert_eq!(split_degrees(270), (3, 0));
        assert_eq!(split_degrees(359), (0, -1));
        for deg in [0, 1, 15, 44, 45, 46, 90, 135, 180, 225, 300, 359] {
            let (t, a) = split_degrees(deg);
            assert_eq!(total_degrees(t, a), deg);
        }
        let mut d = Decor { def: 0, x: 100, y: 80, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        let look = DecorLook { hitbox: [60.0, 14.0], turns: true, solid: true, free: true, ..Default::default() };
        assert_eq!(look.rect_at(&d), (70.0, 66.0, 60.0, 14.0));
        d.set_degrees(30);
        let (x, y, w, h) = look.rect_at(&d);
        assert!((x + w / 2.0 - 100.0).abs() < 1e-3 && (y + h / 2.0 - 73.0).abs() < 1e-3, "turned about its middle");
        assert!(w < 60.0 && h > 14.0);
        // The bounds' corner off its long axis is free, its middle is not.
        assert!(!look.overlaps_at(&d, gfx::prelude::Rect::new(x + w - 3.0, y, 3.0, 3.0)));
        assert!(look.overlaps_at(&d, gfx::prelude::Rect::new(99.0, 72.0, 2.0, 2.0)));
        assert!(look.crossed_at(&d, gfx::prelude::vec2(100.0, 40.0), gfx::prelude::vec2(100.0, 110.0)));
        // A prop that keeps the grid ignores an angle (one written by hand).
        let grid = DecorLook { free: false, ..look };
        assert_eq!(grid.rect_at(&d), (70.0, 66.0, 60.0, 14.0));
    }

    /// A building placed mirrored is drawn with its width and depth swapped about its middle
    /// (the scene's mirror swaps x and z): its hitbox is too, as `Placed::footprint` says; other
    /// props mirrored keep theirs.
    #[test]
    fn a_mirrored_building_has_its_hitbox_swapped_about_its_middle() {
        let mut d = Decor { def: 0, x: 480, y: 256, flip: true, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        let house = DecorLook { hitbox: [224.0, 160.0], turns: true, building: true, ..Default::default() };
        assert_eq!(house.rect_at(&d), (400.0, 64.0, 160.0, 224.0));
        let shape = crate::defs::BuildingShape::default();
        let placed = crate::building::Placed { shape: &shape, hitbox: [224.0, 160.0], feet: gfx::prelude::vec2(480.0, 256.0), facing: crate::entity::Facing::Down };
        let r = placed.footprint(true);
        assert_eq!(house.rect_at(&d), (r.x, r.y, r.w, r.h));
        assert_eq!(DecorLook { building: false, ..house.clone() }.rect_at(&d), (368.0, 96.0, 224.0, 160.0));
        d.flip = false;
        assert_eq!(house.rect_at(&d), (368.0, 96.0, 224.0, 160.0));
    }

    #[test]
    fn scattering_keeps_its_spacing_and_density() {
        let s = ScatterDef { props: vec![("oak".into(), 3), ("pine".into(), 1)], density: 0.5, spacing: 20.0, ..ScatterDef::fresh("wood") };
        let pts = s.scatter((500.0, 500.0), 96.0, &[(500.0, 500.0)], 7);
        // pi * 3^2 tiles * 0.5 = about 14.
        assert!((8..=15).contains(&pts.len()), "{}", pts.len());
        for (i, a) in pts.iter().enumerate() {
            assert!((a.1 - 500.0).hypot(a.2 - 500.0) <= 97.0);
            assert!((a.1 - 500.0).hypot(a.2 - 500.0) >= 19.0, "keeps off what is there");
            for b in &pts[i + 1..] {
                assert!((a.1 - b.1).hypot(a.2 - b.2) >= 19.0);
            }
        }
        assert!(pts.iter().any(|p| p.0 == "oak") && pts.iter().all(|p| p.0 == "oak" || p.0 == "pine"));
        assert_eq!(pts, s.scatter((500.0, 500.0), 96.0, &[(500.0, 500.0)], 7), "the same seed, the same forest");
        assert!(ScatterDef::fresh("none").scatter((0.0, 0.0), 50.0, &[], 1).is_empty());
    }

    #[test]
    fn the_index_finds_what_is_near() {
        let d = |x, y| Decor { def: 0, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        let decor = vec![d(10, 10), d(2000, 10), d(5000, 5000)];
        let ix = DecorIndex::build(&decor, 200, 200);
        let near: Vec<u32> = ix.near(0.0, 0.0, 50.0, 50.0, 0.0).collect();
        assert_eq!(near, [0]);
        let mut wide: Vec<u32> = ix.near(0.0, 0.0, 2100.0, 50.0, 0.0).collect();
        wide.sort();
        assert_eq!(wide, [0, 1]);
        assert_eq!(ix.near(4990.0, 4990.0, 20.0, 20.0, 0.0).collect::<Vec<_>>(), [2]);
    }

    /// A thin wall between two rooms cuts the edge it stands on (0.41), not its tile: the step across
    /// it is cut, the steps along it and through the doorway beside it aren't, nor a diagonal past
    /// its end; its tile is marked as one a thin wall stands in only with a room across; the side it
    /// stands along is marked on its own tile, not on the one across.
    #[test]
    fn a_thin_wall_cuts_its_edge() {
        let ts = 32.0;
        // At the foot of row 5, tile 2 (y 184 to 192), and along tile 4's east side on row 3.
        let south = gfx::prelude::Rect::new(64.0, 184.0, 32.0, 8.0);
        let east = gfx::prelude::Rect::new(152.0, 96.0, 8.0, 32.0);
        assert_eq!(thin_sides(south, 2, 5, ts), vec![Side::South]);
        assert_eq!(thin_sides(east, 4, 3, ts), vec![Side::East]);
        assert!(thin_sides(gfx::prelude::Rect::new(64.0, 172.0, 32.0, 8.0), 2, 5, ts).is_empty(), "in the middle of the tile");
        let (w, h) = (8u32, 8u32);
        let mut edges = vec![0u8; (w * h) as usize];
        let open = |_: i32, _: i32| false;
        mark_thin_edges(south, w, h, &mut edges, open, open);
        mark_thin_edges(east, w, h, &mut edges, open, open);
        assert!(step_cut(&edges, w, (2, 5), (2, 6)) && step_cut(&edges, w, (2, 6), (2, 5)), "across the wall, either way");
        assert!(!step_cut(&edges, w, (2, 5), (3, 5)) && !step_cut(&edges, w, (3, 5), (3, 6)), "along it, and beside its end");
        assert!(step_cut(&edges, w, (3, 5), (2, 6)) && step_cut(&edges, w, (1, 6), (2, 5)), "not diagonally past its end");
        assert!(step_cut(&edges, w, (4, 3), (5, 3)) && step_cut(&edges, w, (5, 3), (4, 3)) && !step_cut(&edges, w, (4, 3), (4, 4)));
        assert!(edges[(5 * w + 2) as usize] & EDGE_THIN != 0 && edges[(3 * w + 4) as usize] & EDGE_THIN != 0);
        assert!(edges[(5 * w + 2) as usize] & EDGE_IN[1] != 0 && edges[(3 * w + 4) as usize] & EDGE_IN[3] != 0, "its own side");
        assert!(edges[(6 * w + 2) as usize] & EDGE_IN[0] == 0 && edges[(3 * w + 5) as usize] & EDGE_IN[2] == 0, "not the tile across");
        // With the tile across shut (a room's outer wall), the edge is cut but no tile is a thin wall's.
        let mut outer = vec![0u8; (w * h) as usize];
        mark_thin_edges(south, w, h, &mut outer, |_, y| y == 6, open);
        assert!(outer[(5 * w + 2) as usize] & EDGE_THIN == 0 && step_cut(&outer, w, (2, 5), (2, 6)));
        // Painted walkable: nothing cut there.
        let mut walk = vec![0u8; (w * h) as usize];
        mark_thin_edges(south, w, h, &mut walk, open, |x, y| (x, y) == (2, 5));
        assert!(!step_cut(&walk, w, (2, 5), (2, 6)));
    }

    #[test]
    fn a_wall_along_a_closed_edge_leaves_its_tile_to_walk() {
        let ts = 32.0;
        let off = |_: i32, y: i32| y >= 10;
        // The south wall at the foot of row 9, the map's last.
        let south = gfx::prelude::Rect::new(64.0, 312.0, 32.0, 8.0);
        assert!(on_closed_edge(south, 2, 9, ts, off));
        // An inner wall at the foot of row 5, a room across.
        assert!(!on_closed_edge(gfx::prelude::Rect::new(64.0, 184.0, 32.0, 8.0), 2, 5, ts, off));
        // The same along the north, east and west sides, each with what is across closed.
        assert!(on_closed_edge(gfx::prelude::Rect::new(64.0, 64.0, 32.0, 8.0), 2, 2, ts, |_, y| y == 1));
        assert!(on_closed_edge(gfx::prelude::Rect::new(88.0, 64.0, 8.0, 32.0), 2, 2, ts, |x, _| x == 3));
        assert!(on_closed_edge(gfx::prelude::Rect::new(64.0, 64.0, 8.0, 32.0), 2, 2, ts, |x, _| x == 1));
        // Deeper in or in the middle: the tile is taken.
        assert!(!on_closed_edge(gfx::prelude::Rect::new(64.0, 300.0, 32.0, 12.0), 2, 9, ts, off));
        assert!(!on_closed_edge(gfx::prelude::Rect::new(64.0, 300.0, 32.0, 8.0), 2, 9, ts, off));
        // On a map: the strip before the south wall is free, and the inner wall's row too (0.41: its
        // edge is cut instead, `walk_grids`).
        let mut map = crate::map::Map::new("room", 4, 10);
        map.decor_defs.push("wall".into());
        let mut db = Database { props: vec![crate::defs::PropDef { id: "wall".into(), solid: true, hitbox: [32.0, 8.0], block: 48.0, ..Default::default() }], ..Default::default() };
        db.reindex();
        for (x, y) in [(48, 320), (48, 192)] {
            map.decor.push(Decor { def: 0, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        }
        let mut solid = vec![false; 40];
        let edges = walk_grids(&map, &db, &mut solid);
        assert!(!solid[9 * 4 + 1], "the strip before the south wall");
        assert!(!solid[5 * 4 + 1], "the row of the inner wall");
        assert!(step_cut(&edges, 4, (1, 5), (1, 6)) && !step_cut(&edges, 4, (1, 5), (2, 5)), "the inner wall's edge is cut, along it isn't");
        assert_eq!(cut_sides(&edges, 4, 10, 1, 5), [false, true, false, false], "the south side of the wall's tile");
        assert_eq!(cut_sides(&edges, 4, 10, 1, 6), [true, false, false, false], "the north side of the tile below");
        assert!(edges[5 * 4 + 1] & EDGE_THIN != 0 && edges[9 * 4 + 1] & EDGE_THIN == 0, "a room across the inner wall, none across the outer");
        // A thick piece still takes its tile.
        map.decor.push(Decor { def: 1, x: 80, y: 120, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        map.decor_defs.push("block".into());
        db.props.push(crate::defs::PropDef { id: "block".into(), solid: true, hitbox: [28.0, 28.0], ..Default::default() });
        db.reindex();
        let mut solid = vec![false; 40];
        walk_grids(&map, &db, &mut solid);
        assert!(solid[3 * 4 + 2] && !solid[5 * 4 + 1]);
    }
}
