//! Building on a map (the Build tool): walls painted along tile edges, rooms, houses and roofs
//! dragged as rectangles, doors and windows clicked into walls. Walls are props drawn as blocks
//! or thin models (a fence); north-to-south runs are the same prop turned a quarter. Rooms paint
//! their floor and put walls on their back sides (or all four); houses and roofs are new
//! building props in the look of an existing one, sized to the rectangle; a house dragged
//! against another one is joined to it (an L-shaped house under one roof).
//!
//! Each thing built is one step of the history: the map's change and, for houses and roofs, the
//! new props with it.

use std::collections::BTreeSet;

use gfx::prelude::{vec2, Rect, Vec2};
use rustpg_engine::decor::{Decor, DecorLayer, DecorLook};
use rustpg_engine::defs::{BuildingShape, Chimney, Database, Join, Opening, PropDef, Ridge, RoofKind, TextureRef, WallSide};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::render::iso;
use rustpg_engine::entity::Facing;

use crate::workspace::Workspace;

/// The rectangles (tiles: x, y, w, h) a set of tiles is cut into for roofs: the largest one first,
/// then the largest of the rest, until none is left.
pub fn cut_into_rects(cells: &std::collections::BTreeSet<(i32, i32)>) -> Vec<(i32, i32, i32, i32)> {
    let mut left = cells.clone();
    let mut out = Vec::new();
    while !left.is_empty() {
        let mut best = (0, 0, 0, 0);
        for &(x, y) in &left {
            let mut w = 0;
            while left.contains(&(x + w, y)) {
                w += 1;
            }
            // Each width from the widest down, as tall as all its rows reach.
            let mut width = w;
            while width > 0 {
                let mut h = 1;
                while (0..width).all(|k| left.contains(&(x + k, y + h))) {
                    h += 1;
                }
                let better = width * h > best.2 * best.3 || width * h == best.2 * best.3 && (width - h).abs() < (best.2 - best.3).abs();
                if better {
                    best = (x, y, width, h);
                }
                width -= 1;
            }
        }
        let (x, y, w, h) = best;
        for ty in y..y + h {
            for tx in x..x + w {
                left.remove(&(tx, ty));
            }
        }
        out.push(best);
    }
    out
}

/// Props that make walls: blocks (stone, timber, plaster…) and thin models (fences) that line up
/// on the tile grid; doors aren't.
pub fn is_wall(p: &PropDef) -> bool {
    !p.door && p.snap >= 32 && (p.block > 0.0 || (!p.model.is_empty() && p.hitbox[0] >= 30.0 && p.hitbox[1] <= 8.0))
}

/// Wall props with a window in them.
pub fn is_window(p: &PropDef) -> bool {
    is_wall(p) && (p.id.contains("window") || p.name.to_lowercase().contains("window"))
}

/// Props that hang on a wall's face (the windows put on walls): scenery with a 3D model that
/// turns, blocks nothing and stands on nothing of its own, on the wall pieces' grid (*Snap to*
/// 32), at least a wall piece wide and 9 to 12 px deep, the model's back on the hitbox's front
/// edge. Facing south it lies on the south face of an east-to-west wall piece; turned to face
/// east, on the east face of a north-to-south one.
pub fn hangs_on_wall(p: &PropDef) -> bool {
    !p.solid && !p.flat && !p.door && p.block <= 0.0 && p.building.is_none() && !p.model.is_empty() && p.snap >= 32 && p.hitbox[0] >= 30.0 && p.hitbox[1] > 8.0 && p.hitbox[1] <= 12.0
}

/// Wall pieces something can hang on: blocks a wall high (not a counter, not a door).
pub fn holds_windows(p: &PropDef) -> bool {
    !p.door && !hangs_on_wall(p) && p.block >= 32.0
}

/// Where a prop that hangs on walls (`hangs_on_wall`) goes on the wall piece whose footprint is
/// `wall`: its feet and its quarter turns. On a north-to-south piece (`north_south`) it is turned
/// to face east, its back on the piece's east face and its middle at the piece's middle;
/// otherwise it faces south, its back on the piece's south face (its feet on the piece's foot),
/// in the middle.
pub fn mount_on(p: &PropDef, wall: Rect, north_south: bool) -> (Vec2, u8) {
    let [w, d] = p.hitbox;
    if north_south {
        (vec2(wall.x + wall.w - d / 2.0, wall.y + wall.h / 2.0 + w / 2.0), 3)
    } else {
        (vec2(wall.x + wall.w / 2.0, wall.y + wall.h), 0)
    }
}

/// The footprint of scenery `d` of prop `p` (its hitbox turned with it; a building's mirrored
/// with it: [`DecorLook::rect_at`]).
pub fn decor_rect(p: &PropDef, d: &Decor) -> Rect {
    let [w, h] = if p.turns() && d.turn() % 2 == 1 { [p.hitbox[1], p.hitbox[0]] } else { p.hitbox };
    if p.building.is_some() && d.flip {
        return Rect::new(d.x as f32 - h / 2.0, d.y as f32 - h / 2.0 - w / 2.0, h, w);
    }
    Rect::new(d.x as f32 - w / 2.0, d.y as f32 - h, w, h)
}

/// Scenery `d` of building prop `p` as the engine places it ([`rustpg_engine::building::Placed`]).
fn placed<'a>(p: &'a PropDef, shape: &'a BuildingShape, d: &Decor) -> rustpg_engine::building::Placed<'a> {
    rustpg_engine::building::Placed { shape, hitbox: p.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: if p.turns() { d.facing() } else { Facing::Down } }
}

/// Which ways a wall piece with footprint `r` runs: east to west (it has a south face), north to
/// south (an east face); a whole tile both.
fn runs(r: Rect) -> (bool, bool) {
    (r.w >= r.h, r.h >= r.w)
}

pub fn is_house(p: &PropDef) -> bool {
    p.building.as_ref().is_some_and(|b| b.walls)
}

/// Whether wall prop `p` stands on a tile's edge (thin) rather than filling the tile.
pub fn thin(p: &PropDef) -> bool {
    p.hitbox[1] <= 12.0
}

/// The tile edge nearest to `v` (world pixels).
pub fn edge(v: f32, ts: f32) -> f32 {
    (v / ts).round() * ts
}

/// Where painting wall `p` is at `world`: the nearest tile corner (thin walls) or the tile under
/// it (thick ones).
pub fn wall_point(p: &PropDef, world: Vec2, ts: f32) -> (i32, i32) {
    if thin(p) {
        ((world.x / ts).round() as i32, (world.y / ts).round() as i32)
    } else {
        ((world.x / ts).floor() as i32, (world.y / ts).floor() as i32)
    }
}

/// A wall point in world pixels: the corner, or the tile's middle.
pub fn point_px(p: &PropDef, (x, y): (i32, i32), ts: f32) -> Vec2 {
    if thin(p) {
        vec2(x as f32 * ts, y as f32 * ts)
    } else {
        vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts)
    }
}

/// The straight runs from wall point `a` to `b`: one, or two around a corner (the longer way
/// first).
pub fn path_runs(a: (i32, i32), b: (i32, i32)) -> Vec<((i32, i32), (i32, i32))> {
    if a == b {
        return vec![];
    }
    if a.0 == b.0 || a.1 == b.1 {
        return vec![(a, b)];
    }
    let corner = if (b.0 - a.0).abs() >= (b.1 - a.1).abs() { (b.0, a.1) } else { (a.0, b.1) };
    vec![(a, corner), (corner, b)]
}

/// Places a wall of `prop` from `a` to `b` (world pixels, along the longer axis). Thin walls run
/// along the tile edge nearest to the drag, north-to-south runs turned a quarter; `outside`: the
/// wall stands south / east of that edge instead of north / west. Thick walls fill the tiles the
/// drag passes. Skips spots a piece of it stands on already; returns the decorations added.
pub fn wall_run(map: &mut Map, p: &PropDef, a: Vec2, b: Vec2, outside: bool, ts: f32) -> Vec<Decor> {
    let slot = map.decor_slot(&p.id);
    let horizontal = (b.x - a.x).abs() >= (b.y - a.y).abs();
    let mut spots: Vec<(i32, i32, u8)> = Vec::new();
    if thin(p) {
        let depth = p.hitbox[1];
        if horizontal {
            let y = edge(a.y, ts) + if outside { depth } else { 0.0 };
            let (t0, t1) = ((a.x.min(b.x) / ts).round() as i32, (a.x.max(b.x) / ts).round() as i32);
            for t in t0..t1.max(t0 + 1) {
                spots.push(((t as f32 * ts + ts / 2.0) as i32, y as i32, 0));
            }
        } else {
            let x = edge(a.x, ts) + if outside { depth / 2.0 } else { -depth / 2.0 };
            let (t0, t1) = ((a.y.min(b.y) / ts).round() as i32, (a.y.max(b.y) / ts).round() as i32);
            for t in t0..t1.max(t0 + 1) {
                spots.push((x as i32, ((t + 1) as f32 * ts) as i32, 1));
            }
        }
    } else {
        let (ta, tb) = ((a / ts).floor(), (b / ts).floor());
        let (x0, x1, y0, y1) = if horizontal { (ta.x.min(tb.x), ta.x.max(tb.x), ta.y, ta.y) } else { (ta.x, ta.x, ta.y.min(tb.y), ta.y.max(tb.y)) };
        for ty in y0 as i32..=y1 as i32 {
            for tx in x0 as i32..=x1 as i32 {
                spots.push(((tx as f32 * ts + ts / 2.0) as i32, ((ty + 1) as f32 * ts) as i32, 0));
            }
        }
    }
    let mut added = Vec::new();
    for (x, y, turn) in spots {
        if map.decor.iter().any(|d| d.def == slot && d.x == x && d.y == y) {
            continue;
        }
        let mut d = Decor { def: slot, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        d.set_turn(turn);
        map.decor.push(d);
        added.push(d);
    }
    added
}

/// Screen lift (at zoom 1) of a point one world pixel above the ground: in the game's view a
/// point `z` world pixels up is seen where ground point `p - (z, z) * LIFT` is.
pub const LIFT: f32 = iso::HEIGHT * iso::UPRIGHT;

/// Where the line of sight through ground point `g` (what the cursor shows on the ground) first
/// meets box `r` raised `h` world pixels: the height of that point and its face (0 = the top,
/// 1 = the south face, 2 = the east face), as the game's isometric view shows it.
pub fn sight_hit(g: Vec2, r: Rect, h: f32) -> Option<(f32, u8)> {
    // Points at height z on the line: g + (z, z) * LIFT.
    let (zx0, zx1) = ((r.x - g.x) / LIFT, (r.x + r.w - g.x) / LIFT);
    let (zy0, zy1) = ((r.y - g.y) / LIFT, (r.y + r.h - g.y) / LIFT);
    let lo = zx0.max(zy0).max(0.0);
    let hi = zx1.min(zy1).min(h);
    if lo > hi {
        return None;
    }
    let face = if hi >= h - 1e-3 {
        0
    } else if (hi - zx1).abs() < 1e-3 {
        2
    } else {
        1
    };
    Some((hi, face))
}

/// [`sight_hit`] for a round building standing in footprint `r`, its walls `h` high: where the
/// line of sight through ground point `g` first meets the upright ellipse inside `r` (a round
/// room's ring, `thick` thick: over the inside it goes on to the far wall's inner face). The face
/// is 0 for the top, 1 for the wall.
pub fn round_hit(g: Vec2, r: Rect, h: f32, thick: Option<f32>) -> Option<(f32, u8)> {
    let c = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
    // (The heights between which the line is inside the ellipse of half axes `rx`, `ry`.)
    let span = |rx: f32, ry: f32| -> Option<(f32, f32)> {
        let (ix, iy) = (1.0 / (rx.max(1e-3) * rx.max(1e-3)), 1.0 / (ry.max(1e-3) * ry.max(1e-3)));
        let (dx, dy) = (g.x - c.x, g.y - c.y);
        let a = LIFT * LIFT * (ix + iy);
        let b = 2.0 * LIFT * (dx * ix + dy * iy);
        let k = dx * dx * ix + dy * dy * iy - 1.0;
        let disc = b * b - 4.0 * a * k;
        (disc >= 0.0).then(|| ((-b - disc.sqrt()) / (2.0 * a), (-b + disc.sqrt()) / (2.0 * a)))
    };
    let (o0, o1) = span(r.w / 2.0, r.h / 2.0)?;
    let (lo, mut hi) = (o0.max(0.0), o1.min(h));
    if lo > hi {
        return None;
    }
    if let Some((i0, i1)) = thick.and_then(|t| span(r.w / 2.0 - t, r.h / 2.0 - t)) {
        if hi > i0 && hi < i1 {
            if i0 < lo {
                // Down into the room: its floor, no wall.
                return None;
            }
            hi = i0;
        }
    }
    Some((hi, if hi >= h - 1e-3 { 0 } else { 1 }))
}

/// How high the Build tool takes a piece of scenery to be when the pointer looks for it: a
/// building's walls, else the prop's block (at least 8 px).
pub fn pick_height(prop: &PropDef) -> f32 {
    match &prop.building {
        Some(b) => b.height,
        None => prop.block.max(8.0),
    }
}

/// How much higher every further storey makes a house (world pixels).
const STOREY: f32 = 48.0;

/// A door's width and height (world pixels) when the building has none to be like: a little taller
/// than a person (about 40), as the example's houses have.
pub const DOOR_SIZE: [f32; 2] = [28.0, 44.0];
/// A window's width and height when the building has none to be like.
pub const WINDOW_SIZE: [f32; 2] = [24.0, 24.0];
/// How high a window's bottom is when the building has none to be like: its top level with the
/// door's, its sill at a standing person's middle. (Higher, a 64 px wall's eaves hide its top.)
pub const WINDOW_SILL: f32 = DOOR_SIZE[1] - WINDOW_SIZE[1];

/// A building shape for a house `w` x `d` world pixels in the look of `style` with `storeys`
/// storeys: its walls, roof and pictures, a door in the middle of the front (the south wall, else
/// the first side not in `closed`: sides joined to another building) and windows along the walls,
/// on every storey.
pub fn house_shape(style: &BuildingShape, w: f32, d: f32, storeys: u8, closed: &[WallSide]) -> BuildingShape {
    let door = style.openings.iter().find(|o| o.sill <= 0.0).cloned();
    let window = style.openings.iter().find(|o| o.sill > 0.0).cloned();
    let storeys = storeys.clamp(1, 3);
    let mut openings = Vec::new();
    let open = |s: WallSide| !closed.contains(&s);
    let len = |s: WallSide| if matches!(s, WallSide::South | WallSide::North) { w } else { d };
    let front = [WallSide::South, WallSide::East, WallSide::West, WallSide::North].into_iter().find(|s| open(*s)).unwrap_or(WallSide::South);
    if let Some(mut o) = door {
        o.side = front;
        o.at = len(front) / 2.0;
        openings.push(o);
    }
    if let Some(win) = window {
        let step = 64.0;
        let n = ((w - 48.0) / step).floor().max(0.0) as i32;
        for floor in 0..storeys {
            let sill = win.sill + floor as f32 * STOREY;
            // (Each wall's middle stays free for the door on the ground floor.)
            let free = |side: WallSide, at: f32| floor > 0 || side != front || (at - len(side) / 2.0).abs() > 28.0;
            for side in [WallSide::South, WallSide::North] {
                if !open(side) || side == WallSide::North && floor == 0 {
                    continue;
                }
                for k in 0..=n {
                    let at = 32.0 + k as f32 * step;
                    if free(side, at) && at < w - 16.0 {
                        openings.push(Opening { side, at, sill, ..win.clone() });
                    }
                }
            }
            if d >= 96.0 {
                for side in [WallSide::East, WallSide::West] {
                    if open(side) && free(side, d / 2.0) {
                        openings.push(Opening { side, at: d / 2.0, sill, ..win.clone() });
                    }
                }
            }
        }
    }
    let chimneys = style.chimneys.first().map(|c| vec![rustpg_engine::defs::Chimney { at: [w * 0.75, d / 2.0], ..c.clone() }]).unwrap_or_default();
    BuildingShape { openings, chimneys, height: style.height + STOREY * (storeys - 1) as f32, joins: Vec::new(), walls: true, ..style.clone() }
}

/// A round room's doorway (sill 0: a gap in its ring) in a wall `h` high: 48 px wide, or 64 when
/// its middle is on a tile's edge (`on_edge`: so a walker standing in the middle of the tile on
/// either side goes through it straight, with room to spare: 20 px wide walkers drift a little),
/// 40 px high and at least 8 px under the wall's top.
fn room_doorway(h: f32, on_edge: bool) -> Opening {
    Opening { side: WallSide::South, at: 0.0, angle: 0.0, sill: 0.0, size: [if on_edge { 64.0 } else { 48.0 }, 40.0f32.min(h - 8.0).max(16.0)], picture: TextureRef::default(), depth: 0.0 }
}

/// The shape of a round room in rectangle `r` (world pixels) with walls in the look of wall prop
/// `wall`: its picture, as high as its block (else [`rustpg_engine::building::ROOM_HEIGHT`]),
/// [`rustpg_engine::building::ROOM_WALL`] thick, a doorway to the south.
pub fn round_room_shape(wall: &PropDef, r: Rect, ts: f32) -> BuildingShape {
    use rustpg_engine::building::{ROOM_HEIGHT, ROOM_WALL};
    let h = if wall.block > 0.0 { wall.block } else { ROOM_HEIGHT };
    let middle = r.x + r.w / 2.0;
    let on_edge = (middle / ts - (middle / ts).round()).abs() < 0.01;
    BuildingShape { height: h, roof: RoofKind::Flat, wall: wall.texture.clone(), openings: vec![room_doorway(h, on_edge)], round: true, room_wall: ROOM_WALL, walls: true, ..BuildingShape::default() }
}

/// The roofs a round house is built with (a gable, hip or shed roof would be built as a cone).
pub const ROUND_ROOFS: [RoofKind; 3] = [RoofKind::Cone, RoofKind::Dome, RoofKind::Flat];

/// The angle (degrees) an opening `width` pixels wide takes up round a round building with
/// footprint `hitbox`.
fn arc_of(hitbox: [f32; 2], width: f32) -> f32 {
    (width / ((hitbox[0] + hitbox[1]) / 4.0).max(1.0)).to_degrees()
}

/// How far apart two angles (degrees) are, the short way round.
fn angle_apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// A round house `w` x `d` world pixels (the ellipse in that rectangle) in the look of `style`
/// with `storeys` storeys and a roof of kind `roof` (a cone, a dome or flat): its door to the
/// south (angle 0), windows round the wall on every storey (on the ground floor not beside the
/// door), no chimney.
pub fn round_house_shape(style: &BuildingShape, w: f32, d: f32, storeys: u8, roof: RoofKind) -> BuildingShape {
    let door = style.openings.iter().find(|o| o.sill <= 0.0).cloned();
    let window = style.openings.iter().find(|o| o.sill > 0.0).cloned();
    let storeys = storeys.clamp(1, 3);
    let mut openings = Vec::new();
    let mut door_arc = 0.0;
    if let Some(o) = door {
        door_arc = arc_of([w, d], o.size[0]);
        openings.push(Opening { side: WallSide::South, at: 0.0, angle: 0.0, ..o });
    }
    if let Some(win) = window {
        // (About one every 80 px round the wall, three at least.)
        let round = std::f32::consts::PI * (w + d) / 2.0;
        let n = ((round / 80.0).floor() as usize).clamp(3, 8);
        for floor in 0..storeys {
            let sill = win.sill + floor as f32 * STOREY;
            for k in 0..n {
                let angle = ((k as f32 + 0.5) * 360.0 / n as f32).round();
                if floor == 0 && angle_apart(angle, 0.0) < (door_arc + arc_of([w, d], win.size[0])) / 2.0 + 10.0 {
                    continue;
                }
                openings.push(Opening { side: WallSide::South, at: 0.0, sill, angle, ..win.clone() });
            }
        }
    }
    BuildingShape { openings, chimneys: Vec::new(), height: style.height + STOREY * (storeys - 1) as f32, joins: Vec::new(), walls: true, round: true, room_wall: 0.0, roof, ridge: Ridge::Auto, ..style.clone() }
}

/// The side of footprint `a` that touches footprint `b` along at least `min` pixels, if any.
pub fn touching(a: Rect, b: Rect, min: f32) -> Option<WallSide> {
    let near = |p: f32, q: f32| (p - q).abs() < 1.0;
    let over_x = a.right().min(b.right()) - a.x.max(b.x);
    let over_y = a.bottom().min(b.bottom()) - a.y.max(b.y);
    if over_x >= min && near(a.bottom(), b.y) {
        Some(WallSide::South)
    } else if over_x >= min && near(a.y, b.bottom()) {
        Some(WallSide::North)
    } else if over_y >= min && near(a.right(), b.x) {
        Some(WallSide::East)
    } else if over_y >= min && near(a.x, b.right()) {
        Some(WallSide::West)
    } else {
        None
    }
}

/// Rectangle `r` cut back to the edge of `other` where it reaches into it (a house dragged from
/// inside another one: the rest of it, against that one's wall); the largest of the cuts.
pub fn cut_against(r: Rect, other: Rect) -> Rect {
    let Some(i) = r.intersect(other) else { return r };
    if i.w <= 0.0 || i.h <= 0.0 || (i.w >= r.w && i.h >= r.h) {
        return r;
    }
    let cuts = [
        (r.bottom() > other.bottom()).then(|| Rect::new(r.x, other.bottom(), r.w, r.bottom() - other.bottom())),
        (r.y < other.y).then(|| Rect::new(r.x, r.y, r.w, other.y - r.y)),
        (r.right() > other.right()).then(|| Rect::new(other.right(), r.y, r.right() - other.right(), r.h)),
        (r.x < other.x).then(|| Rect::new(r.x, r.y, other.x - r.x, r.h)),
    ];
    cuts.into_iter().flatten().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))).unwrap_or(r)
}

fn opposite(s: WallSide) -> WallSide {
    match s {
        WallSide::South => WallSide::North,
        WallSide::North => WallSide::South,
        WallSide::East => WallSide::West,
        WallSide::West => WallSide::East,
    }
}

/// Removes the openings of `shape` (footprint `r`) on its side `side` where footprint `other`
/// covers it.
fn close_side(shape: &mut BuildingShape, r: Rect, side: WallSide, other: Rect) {
    let (lo, hi) = match side {
        WallSide::South | WallSide::North => (other.x - r.x, other.right() - r.x),
        WallSide::East | WallSide::West => (other.y - r.y, other.bottom() - r.y),
    };
    shape.openings.retain(|o| o.side != side || o.at + o.size[0] / 2.0 < lo || o.at - o.size[0] / 2.0 > hi);
}

/// A new prop id from `base` (its `_built_N` / `_roof_N` ending dropped) and `what`, unused in
/// `db` and not in `taken`.
fn new_id(db: &Database, base: &str, what: &str, taken: &[&str]) -> String {
    let stem = match base.rfind(&format!("_{what}_")) {
        Some(i) if base[i + what.len() + 2..].chars().all(|c| c.is_ascii_digit()) => &base[..i],
        _ => base,
    };
    (1..).map(|k| format!("{stem}_{what}_{k}")).find(|c| db.prop(c).is_none() && !taken.contains(&c.as_str())).unwrap()
}

/// What a click in the Doors mode puts into a wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Put {
    #[default]
    Door,
    Window,
    /// A wall piece taken out (houses: none).
    Gap,
}

/// What the pointer shows of the things built: the scenery's place in the map's list, its prop
/// and footprint, how high up the line of sight meets it and on which face (0 = the top, 1 =
/// the south face, 2 = the east face).
pub struct Hit {
    pub index: usize,
    pub prop: PropDef,
    pub rect: Rect,
    pub z: f32,
    pub face: u8,
}

/// The rectangle (world pixels, on tile edges) a drag from `a` to `b` covers: at least a tile.
pub fn drag_rect(a: Vec2, b: Vec2, ts: f32) -> Rect {
    let (x0, y0) = ((a.x.min(b.x) / ts).floor() * ts, (a.y.min(b.y) / ts).floor() * ts);
    let (x1, y1) = ((a.x.max(b.x) / ts).ceil() * ts, (a.y.max(b.y) / ts).ceil() * ts);
    Rect::new(x0, y0, (x1 - x0).max(ts), (y1 - y0).max(ts))
}

/// The door word of [`Workspace::build_room_with`] for a room closed on all four sides (an upper
/// floor's, a cellar's: reached by a stair).
pub const NO_DOOR: &str = "none";

/// The wall piece (scenery, a wall: [`is_wall`]) whose footprint holds point `at`.
pub fn wall_piece_at(map: &Map, db: &Database, at: Vec2) -> Option<usize> {
    map.decor.iter().position(|d| map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| is_wall(p) && decor_rect(p, d).contains(at)))
}

/// Wall piece `i` of `map`'s scenery becomes door `door` (a placed prop, so it opens in play),
/// turned as the piece was. Returns its uid.
pub fn door_into_piece(map: &mut Map, i: usize, door: &PropDef) -> u32 {
    let old = map.decor.remove(i);
    let uid = map.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Prop, &door.id, old.x as f32, old.y as f32);
    e.facing = rustpg_engine::decor::turn_facing(old.turn());
    map.entities.push(e);
    uid
}

/// The tiles of rectangle `r` (world pixels).
pub fn tiles_in(r: Rect, ts: f32) -> BTreeSet<(i32, i32)> {
    let (x0, y0) = ((r.x / ts).round() as i32, (r.y / ts).round() as i32);
    let (w, h) = (((r.w / ts).round() as i32).max(1), ((r.h / ts).round() as i32).max(1));
    (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| (x, y))).collect()
}

fn building_key(p: &PropDef, db: &Database) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let style = p.building.as_ref().and_then(|b| rustpg_engine::building::style_of(db, b));
    format!("{:?}{:?}{}{}{:?}", p.hitbox, p.building, p.model, p.name, style).hash(&mut h);
    h.finish()
}

impl Workspace {
    /// The building props' models follow their definitions: built again where a shape, its style, a
    /// footprint or a name changed since the last look (a form, an undo), dropped where the
    /// prop is gone or no building any more.
    pub fn sync_buildings(&mut self) {
        if self.gpu == crate::Gpu::No {
            return;
        }
        let now: std::collections::HashMap<String, u64> = self.project.db.props.iter().filter(|p| p.building.is_some()).map(|p| (p.id.clone(), building_key(p, &self.project.db))).collect();
        let Some(was) = self.buildings.replace(now.clone()) else { return };
        let changed: Vec<&String> = now.iter().filter(|(id, key)| was.get(*id) != Some(*key)).map(|(id, _)| id).chain(was.keys().filter(|id| !now.contains_key(*id))).collect();
        if changed.is_empty() {
            return;
        }
        // (All at once: buildings of one style, edited, share the page their pictures are on again.)
        let props: Vec<PropDef> = changed.into_iter().map(|id| self.project.db.prop(id).cloned().unwrap_or_else(|| PropDef::fresh(id))).collect();
        self.assets.rebuild_some(&props, &self.project.db);
        self.stale = true;
    }

    /// New or changed building props: their models are built (the editor's picture of one is its
    /// model's).
    fn built_props(&mut self, ids: &[String]) {
        self.project.db.reindex();
        self.defs_dirty = true;
        self.stale = true;
        if self.gpu == crate::Gpu::No {
            return;
        }
        for id in ids {
            if let Some(p) = self.project.db.prop(id).cloned() {
                self.assets.rebuild_building(&p, &self.project.db);
            }
        }
        self.buildings = Some(self.project.db.props.iter().filter(|p| p.building.is_some()).map(|p| (p.id.clone(), building_key(p, &self.project.db))).collect());
    }

    /// The prop and footprint (world pixels) of a piece of scenery.
    pub fn build_footprint(&self, d: &Decor) -> Option<(PropDef, Rect)> {
        let doc = self.doc.as_ref()?;
        let id = doc.map.decor_defs.get(d.def as usize)?;
        let p = self.project.db.prop(id)?.clone();
        let (x, y, w, h) = DecorLook::of(&self.project.db, id, 0).rect_at(d);
        Some((p, Rect::new(x, y, w, h)))
    }

    /// The scenery the pointer (ground point `g`, in the game's view) shows nearest the viewer
    /// among those `keep` accepts.
    pub fn build_pick(&self, g: Vec2, keep: impl Fn(&PropDef) -> bool) -> Option<Hit> {
        let doc = self.doc.as_ref()?;
        let db = &self.project.db;
        let mut best: Option<(usize, &PropDef, Rect, f32, u8)> = None;
        for (index, d) in doc.map.decor.iter().enumerate() {
            let Some(prop) = doc.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) else { continue };
            if !keep(prop) {
                continue;
            }
            let rect = decor_rect(prop, d);
            // (A round building by its round wall, a round room's by its ring.)
            let hit = match prop.building.as_ref().filter(|b| b.round) {
                Some(b) => round_hit(g, rect, pick_height(prop), b.is_room().then(|| b.room_wall.min(rect.w.min(rect.h) / 2.0 - 1.0).max(1.0))),
                None => sight_hit(g, rect, pick_height(prop)),
            };
            let Some((z, face)) = hit else { continue };
            if best.as_ref().is_none_or(|b| z > b.3) {
                best = Some((index, prop, rect, z, face));
            }
        }
        best.map(|(index, prop, rect, z, face)| Hit { index, prop: prop.clone(), rect, z, face })
    }

    /// The wall piece a prop that hangs on walls (`hangs_on_wall`) goes onto when it is put down
    /// at `world`, and where on it (feet, quarter turns): an east-to-west piece when the click
    /// is on its tile or on the floor tile south of it, a north-to-south piece when it is on its
    /// tile or on the floor tile east of it. A piece on the clicked tile goes before one beside
    /// it; where both ways are (a room's corner) `turn` decides: facing east (3) the
    /// north-to-south one, else the other; then the nearest. Without a wall piece there, a
    /// house's south or east wall ([`Self::house_mount`]; the index is then the house's). `None`:
    /// no wall there.
    pub fn wall_mount(&self, prop: &PropDef, world: Vec2, turn: u8) -> Option<(Vec2, u8, usize)> {
        let doc = self.doc.as_ref()?;
        let db = &self.project.db;
        let ts = self.ts();
        let (cx, cy) = ((world.x / ts).floor(), (world.y / ts).floor());
        let want_ns = turn == 3;
        // (Its rank: not on the clicked tile, not the way `turn` asks, how far; then where it goes.)
        type Rank = (bool, bool, f32);
        let mut best: Option<(Rank, Vec2, u8, usize)> = None;
        for (i, d) in doc.map.decor.iter().enumerate() {
            let Some(p) = doc.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| holds_windows(p)) else { continue };
            let r = decor_rect(p, d);
            let (col, row) = (((r.x + r.w / 2.0) / ts).floor(), ((r.y + r.h / 2.0) / ts).floor());
            let (ew, ns) = runs(r);
            for north_south in [false, true] {
                if !(if north_south { ns } else { ew }) {
                    continue;
                }
                // On its own tile, or on the floor tile in front of the face (south or east).
                let caught = if north_south {
                    world.y >= r.y && world.y < r.y + r.h && (cx == col || cx == col + 1.0)
                } else {
                    world.x >= r.x && world.x < r.x + r.w && (cy == row || cy == row + 1.0)
                };
                if !caught {
                    continue;
                }
                let own = if north_south { cx == col } else { cy == row };
                let rank = (!own, north_south != want_ns, world.distance(vec2(r.x + r.w / 2.0, r.y + r.h / 2.0)));
                if best.as_ref().is_none_or(|b| rank.partial_cmp(&b.0) == Some(std::cmp::Ordering::Less)) {
                    let (feet, t) = mount_on(prop, r, north_south);
                    best = Some((rank, feet, t, i));
                }
            }
        }
        best.map(|(_, feet, t, i)| (feet, t, i)).or_else(|| self.house_mount(prop, world, turn))
    }

    /// [`Self::wall_mount`] on a house (a building with straight walls: `is_house`, not round)
    /// when no wall piece is there: the house's south face when `world` is on the row of tiles
    /// inside its south wall or on the row in front of it, its east face likewise (the two faces
    /// the view shows). Along the wall it goes to the clicked place on the prop's grid (*Snap to*,
    /// else a tile), its hitbox kept within the wall's length; a face where another house is
    /// joined on (in front of it) holds nothing. A clicked place inside the house goes before one
    /// in front; at a corner `turn` decides (facing east, 3: the east face); then the nearest.
    /// The index is the house's in the map's scenery.
    pub fn house_mount(&self, prop: &PropDef, world: Vec2, turn: u8) -> Option<(Vec2, u8, usize)> {
        let doc = self.doc.as_ref()?;
        let db = &self.project.db;
        let ts = self.ts();
        let [w, d] = prop.hitbox;
        let grid = if prop.snap > 0 { prop.snap as f32 } else { ts };
        let houses: Vec<(usize, Rect)> = doc
            .map
            .decor
            .iter()
            .enumerate()
            .filter_map(|(i, dd)| {
                let p = doc.map.decor_defs.get(dd.def as usize).and_then(|id| db.prop(id))?;
                p.building.as_ref().is_some_and(|b| b.walls && !b.round).then(|| (i, decor_rect(p, dd)))
            })
            .collect();
        // (Its rank: not inside the house, not the way `turn` asks, how far from the face.)
        type Rank = (bool, bool, f32);
        let mut best: Option<(Rank, Vec2, u8, usize)> = None;
        for &(i, r) in &houses {
            for north_south in [false, true] {
                // The face's line, and the clicked place across it and along it.
                let (face, across, along, lo, len) = if north_south { (r.x + r.w, world.x, world.y, r.y, r.h) } else { (r.y + r.h, world.y, world.x, r.x, r.w) };
                if len < w || across < face - ts || across >= face + ts || along < lo || along >= lo + len {
                    continue;
                }
                let mid = ((along / grid).floor() * grid + grid / 2.0).clamp(lo + w / 2.0, lo + len - w / 2.0);
                // (Just in front of the face: a house joined on there hides it.)
                let front = if north_south { vec2(face + 1.0, mid) } else { vec2(mid, face + 1.0) };
                if houses.iter().any(|&(k, o)| k != i && o.contains(front)) {
                    continue;
                }
                let rank = (across >= face, north_south != (turn == 3), (across - face).abs());
                if best.as_ref().is_none_or(|b| rank.partial_cmp(&b.0) == Some(std::cmp::Ordering::Less)) {
                    let (feet, t) = if north_south { (vec2(face - d / 2.0, mid + w / 2.0), 3) } else { (vec2(mid, face), 0) };
                    best = Some((rank, feet, t, i));
                }
            }
        }
        best.map(|(_, feet, t, i)| (feet, t, i))
    }

    fn wall_prop(&self, wall: &str) -> Result<PropDef, String> {
        self.project.db.prop(wall).filter(|p| is_wall(p)).cloned().ok_or_else(|| if wall.is_empty() { "pick a wall first".to_string() } else { format!("\"{wall}\" is no wall") })
    }

    /// The asset library's houses the project hasn't, `(id, name)`: the looks the Build tool
    /// offers while the project has no building of its own to build or roof like (a new game).
    pub fn library_house_looks(&mut self) -> Vec<(String, String)> {
        self.lib.ensure_loaded();
        let Some(lib) = self.lib.lib.as_ref() else { return Vec::new() };
        lib.db.props.iter().filter(|p| is_house(p) && !p.id.contains("_built_") && self.project.db.prop(&p.id).is_none()).map(|p| (p.id.clone(), if p.name.is_empty() { p.id.clone() } else { p.name.clone() })).collect()
    }

    /// The look a new house or roof takes: the chosen building, else the first one.
    fn build_style(&self, style: &str) -> Option<PropDef> {
        let db = &self.project.db;
        db.prop(style).filter(|p| is_house(p)).or_else(|| db.props.iter().find(|p| is_house(p))).cloned()
    }

    // ------------------------------------------------------------ walls

    /// A painted wall goes on from wall point `a` to `b` (corners for thin walls, tiles for
    /// thick ones; round a corner when they aren't in line). No step by itself: take
    /// [`Self::snap_map`] before the first stretch and [`Self::commit_map`] after the last.
    /// Returns the pieces added.
    pub fn wall_to(&mut self, wall: &str, a: (i32, i32), b: (i32, i32)) -> usize {
        let ts = self.ts();
        let Ok(p) = self.wall_prop(wall) else { return 0 };
        let Some(doc) = &mut self.doc else { return 0 };
        let runs = if a == b { vec![(a, b)] } else { path_runs(a, b) };
        let mut n = 0;
        for (s, e) in runs {
            if s == e && thin(&p) {
                continue;
            }
            n += wall_run(&mut doc.map, &p, point_px(&p, s, ts), point_px(&p, e, ts), false, ts).len();
        }
        doc.overview.decor_stale |= n > 0;
        n
    }

    /// A straight wall from world point `a` towards `b` (along the longer way). No step by
    /// itself, as [`Self::wall_to`].
    pub fn wall_line(&mut self, wall: &str, a: Vec2, b: Vec2) -> usize {
        let ts = self.ts();
        let Ok(p) = self.wall_prop(wall) else { return 0 };
        let Some(doc) = &mut self.doc else { return 0 };
        let n = wall_run(&mut doc.map, &p, a, b, false, ts).len();
        doc.overview.decor_stale |= n > 0;
        n
    }

    /// A wall of prop `wall` through wall points `points`, as one step. Returns the pieces built.
    pub fn build_walls(&mut self, wall: &str, points: &[(i32, i32)]) -> Result<usize, String> {
        self.build_walls_with_door(wall, points, "")
    }

    /// [`Self::build_walls`] with door prop `door` ("" = none) put into the middle piece of the
    /// new wall: a wall between two rooms with its door, as one step.
    pub fn build_walls_with_door(&mut self, wall: &str, points: &[(i32, i32)], door: &str) -> Result<usize, String> {
        let p = self.wall_prop(wall)?;
        if !door.is_empty() && self.project.db.prop(door).is_none_or(|d| !d.door) {
            return Err(format!("\"{door}\" is no door"));
        }
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let mut n = 0;
        if let [one] = points {
            n += self.wall_to(wall, *one, *one);
        }
        for w in points.windows(2) {
            n += self.wall_to(wall, w[0], w[1]);
        }
        let with = if door.is_empty() { None } else { self.door_in_new_wall(snap.decor(), door) };
        let what = format!("{} of {}", crate::words::count_of(n, "piece"), self.def_label(EntityKind::Prop, &p.id));
        self.commit_map(*snap, &if with.is_some() { format!("Build {what} with a door") } else { format!("Build {what}") });
        Ok(n)
    }

    /// The wall pieces added since the scenery was `before` (a wall just built): the middle one
    /// (along the wall) becomes door prop `door`. No step by itself; returns the door's uid.
    pub fn door_in_new_wall(&mut self, before: &[Decor], door: &str) -> Option<u32> {
        let d = self.project.db.prop(door).filter(|d| d.door)?.clone();
        let doc = self.doc.as_mut()?;
        let mut was: std::collections::HashMap<Decor, i32> = std::collections::HashMap::new();
        for x in before {
            *was.entry(*x).or_default() += 1;
        }
        let mut added: Vec<usize> = Vec::new();
        for (i, x) in doc.map.decor.iter().enumerate() {
            match was.get_mut(x) {
                Some(n) if *n > 0 => *n -= 1,
                _ => {
                    if doc.map.decor_defs.get(x.def as usize).and_then(|id| self.project.db.prop(id)).is_some_and(is_wall) {
                        added.push(i);
                    }
                }
            }
        }
        if added.is_empty() {
            return None;
        }
        added.sort_by_key(|&i| (doc.map.decor[i].x, doc.map.decor[i].y));
        let i = added[added.len() / 2];
        Some(door_into_piece(&mut doc.map, i, &d))
    }

    /// Takes the wall piece the pointer shows away.
    pub fn take_wall(&mut self, g: Vec2) -> Result<String, String> {
        let Some(hit) = self.build_pick(g, is_wall) else { return Err("there is no wall piece here".into()) };
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        if let Some(doc) = &mut self.doc {
            doc.map.decor.remove(hit.index);
        }
        let name = self.def_label(EntityKind::Prop, &hit.prop.id);
        self.commit_map(*snap, &format!("Take a piece of {name} away"));
        Ok(format!("Took a piece of {name} away"))
    }

    // ------------------------------------------------------------ rooms

    /// A room on rectangle `r` (world pixels, on tile edges): its floor of material `floor`
    /// ("" = the ground stays), walls of prop `wall` ("" = none) on its back sides (north and
    /// west) or, `all_sides`, on all four with a doorway in the south wall, and with `roof` (a
    /// building whose look it takes, and its kind) a roof over it.
    pub fn build_room(&mut self, r: Rect, wall: &str, floor: &str, all_sides: bool, roof: Option<(&str, RoofKind)>) -> Result<String, String> {
        self.build_room_with(r, wall, floor, all_sides, roof, "", "")
    }

    /// [`Self::build_room`] with, on all four sides of thin walls, door prop `door` in the
    /// middle of the south wall instead of the doorway ("" = the doorway; [`NO_DOOR`] = the wall
    /// closed), and window `window` (a prop that hangs on walls; "" = none) on the north and west
    /// walls where they face outside (no room beyond them): one in every three pieces.
    #[allow(clippy::too_many_arguments)]
    pub fn build_room_with(&mut self, r: Rect, wall: &str, floor: &str, all_sides: bool, roof: Option<(&str, RoofKind)>, door: &str, window: &str) -> Result<String, String> {
        let ts = self.ts();
        let wall_def = if wall.is_empty() { None } else { Some(self.wall_prop(wall)?) };
        let door_def = match door {
            "" | NO_DOOR => None,
            d => Some(self.project.db.prop(d).filter(|p| p.door).cloned().ok_or_else(|| format!("\"{d}\" is no door"))?),
        };
        let window_def = match window {
            "" => None,
            w => Some(self.project.db.prop(w).filter(|p| hangs_on_wall(p)).cloned().ok_or_else(|| format!("\"{w}\" is no window that hangs on walls"))?),
        };
        if roof.is_some_and(|(style, _)| self.build_style(style).is_none()) {
            return Err("this project has no building whose roof to copy: pick one under the Build tool's Roofed like (the asset library's houses are offered there), or make a prop with a Building shape".into());
        }
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (mut cells, mut value) = (Vec::new(), 0);
        if !floor.is_empty() {
            let Some(v) = doc.map.material_value(floor) else { return Err("this map has no room for another material".into()) };
            cells = doc.map.ground.paint_rect((r.x, r.y), (r.x + r.w, r.y + r.h), v);
            value = v;
        }
        let mut n = 0;
        // The floor's tiles, and the tiles a roof covers: with thick walls theirs too.
        let (x0, y0) = ((r.x / ts).round() as i32, (r.y / ts).round() as i32);
        let (x1, y1) = (x0 + ((r.w / ts).round() as i32).max(1) - 1, y0 + ((r.h / ts).round() as i32).max(1) - 1);
        let mut roofed = r;
        match &wall_def {
            Some(p) if thin(p) => {
                // Thin walls stand on the floor's edges.
                let (l, t, rt, bt) = (r.x, r.y, r.x + r.w, r.y + r.h);
                n += wall_run(&mut doc.map, p, vec2(l, t), vec2(rt, t), false, ts).len();
                n += wall_run(&mut doc.map, p, vec2(l, t), vec2(l, bt), false, ts).len();
                if all_sides {
                    // The south wall with a doorway in its middle (or a door in it, or closed).
                    let gap = ((r.w / ts / 2.0).floor() * ts) + l;
                    if door_def.is_some() || door == NO_DOOR {
                        n += wall_run(&mut doc.map, p, vec2(l, bt), vec2(rt, bt), true, ts).len();
                    } else {
                        if gap > l {
                            n += wall_run(&mut doc.map, p, vec2(l, bt), vec2(gap, bt), true, ts).len();
                        }
                        if gap + ts < rt {
                            n += wall_run(&mut doc.map, p, vec2(gap + ts, bt), vec2(rt, bt), true, ts).len();
                        }
                    }
                    n += wall_run(&mut doc.map, p, vec2(rt, t), vec2(rt, bt), true, ts).len();
                    if let Some(d) = &door_def {
                        if let Some(i) = wall_piece_at(&doc.map, &self.project.db, vec2(gap + ts / 2.0, bt + 4.0)) {
                            door_into_piece(&mut doc.map, i, d);
                        }
                    }
                    // Windows on the far walls where nothing but the outside lies beyond them.
                    if let Some(w) = &window_def {
                        let rooms = rustpg_engine::rooms::Rooms::of(&doc.map, &self.project.db);
                        let along = |len: f32| -> Vec<i32> {
                            let k = (len / ts).round() as i32;
                            if k <= 2 { vec![k / 2] } else { (0..k).filter(|i| i % 3 == 1).collect() }
                        };
                        let mut hung = Vec::new();
                        for i in along(r.w) {
                            let x = l + (i as f32 + 0.5) * ts;
                            if rooms.at(vec2(x, t - 24.0)).is_none() {
                                hung.extend(wall_piece_at(&doc.map, &self.project.db, vec2(x, t - 4.0)).map(|k| (k, false)));
                            }
                        }
                        for i in along(r.h) {
                            let y = t + (i as f32 + 0.5) * ts;
                            if rooms.at(vec2(l - 24.0, y)).is_none() {
                                hung.extend(wall_piece_at(&doc.map, &self.project.db, vec2(l - 4.0, y)).map(|k| (k, true)));
                            }
                        }
                        let slot = doc.map.decor_slot(&w.id);
                        for (k, north_south) in hung {
                            let piece = doc.map.decor[k];
                            let Some(pd) = doc.map.decor_defs.get(piece.def as usize).and_then(|id| self.project.db.prop(id)) else { continue };
                            let (feet, turn) = mount_on(w, decor_rect(pd, &piece), north_south);
                            let mut d = Decor { def: slot, x: feet.x.round() as i32, y: feet.y.round() as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
                            d.set_turn(turn);
                            if !doc.map.decor.contains(&d) {
                                doc.map.decor.push(d);
                            }
                        }
                    }
                }
            }
            Some(p) => {
                // Thick walls fill the tiles around the floor, which stays as big as dragged.
                let mid = |x: i32, y: i32| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
                let (east, south) = if all_sides { (x1 + 1, y1 + 1) } else { (x1, y1) };
                n += wall_run(&mut doc.map, p, mid(x0 - 1, y0 - 1), mid(east, y0 - 1), false, ts).len();
                n += wall_run(&mut doc.map, p, mid(x0 - 1, y0 - 1), mid(x0 - 1, south), false, ts).len();
                if all_sides {
                    let door = x0 + (x1 - x0 + 1) / 2;
                    n += wall_run(&mut doc.map, p, mid(x0 - 1, south), mid(door - 1, south), false, ts).len();
                    n += wall_run(&mut doc.map, p, mid(door + 1, south), mid(east, south), false, ts).len();
                    n += wall_run(&mut doc.map, p, mid(east, y0 - 1), mid(east, south), false, ts).len();
                }
                roofed = Rect::new((x0 - 1) as f32 * ts, (y0 - 1) as f32 * ts, (east - x0 + 2) as f32 * ts, (south - y0 + 2) as f32 * ts);
            }
            None => {}
        }
        let tiles = format!("{} x {}", (r.w / ts) as i32, (r.h / ts) as i32);
        let label = format!("Build a room of {tiles} tiles");
        if let Some((style, kind)) = roof {
            self.roof_over(&tiles_in(roofed, ts), style, kind, wall)?;
        }
        if !self.commit_built(*snap, cells, value, &label) {
            return Err("nothing to build here: the room is there already".into());
        }
        Ok(format!("Built a room of {tiles} tiles ({n} wall pieces)"))
    }

    /// A round room in rectangle `r` (world pixels, on tile edges): its floor of material `floor`
    /// ("" = the ground stays) painted in the ellipse inside it, and with a wall prop `wall` ("" =
    /// none) a ring of wall in that wall's look standing on the ellipse: a round room prop
    /// ([`BuildingShape::room_wall`], [`round_room_shape`]) placed as scenery, a doorway to the
    /// south. One step.
    pub fn build_round_room(&mut self, r: Rect, wall: &str, floor: &str) -> Result<String, String> {
        let ts = self.ts();
        let wall_def = if wall.is_empty() { None } else { Some(self.wall_prop(wall)?) };
        if wall_def.is_some() && (r.w < 3.0 * ts || r.h < 3.0 * ts) {
            return Err("a round room with walls is 3 x 3 tiles at least".into());
        }
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (mut cells, mut value) = (Vec::new(), 0);
        if !floor.is_empty() {
            let Some(v) = doc.map.material_value(floor) else { return Err("this map has no room for another material".into()) };
            cells = doc.map.ground.paint_ellipse((r.x + r.w / 2.0, r.y + r.h / 2.0), r.w / 2.0, r.h / 2.0, None, v);
            value = v;
        }
        let tiles = format!("{}x{}", (r.w / ts) as i32, (r.h / ts) as i32);
        let mut made = String::new();
        if let Some(w) = &wall_def {
            let shape = round_room_shape(w, r, ts);
            // The tiles at the doorway are floored whole, and the one in front of it outside: the
            // ellipse stops short of them (on a map whose ground is darkness, which is solid, the
            // hero could not walk out of the doorway).
            if !floor.is_empty() {
                let (door_x, door_w) = (r.x + r.w / 2.0, shape.openings.first().map_or(40.0, |o| o.size[0]));
                let (x0, x1) = (((door_x - door_w / 2.0) / ts).floor() * ts, ((door_x + door_w / 2.0) / ts).ceil() * ts);
                let (y0, y1) = (r.y + r.h - ts, r.y + r.h + ts);
                if let Some(doc) = &mut self.doc {
                    if let Some(v) = doc.map.material_value(floor) {
                        cells.extend(doc.map.ground.paint_rect((x0, y0), (x1, y1), v));
                    }
                }
            }
            // (One prop for every room of that size and look.)
            let same = self.project.db.props.iter().find(|p| p.id.starts_with("round_room") && p.hitbox == [r.w, r.h] && p.building.as_ref() == Some(&shape)).map(|p| p.id.clone());
            let id = match same {
                Some(id) => id,
                None => {
                    let id = new_id(&self.project.db, "round", "room", &[]);
                    let name = format!("Round room of {} ({tiles})", self.def_label(EntityKind::Prop, &w.id));
                    self.project.db.props.push(PropDef { name, hitbox: [r.w, r.h], building: Some(shape), solid: true, ..PropDef::fresh(&id) });
                    self.built_props(std::slice::from_ref(&id));
                    id
                }
            };
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            let slot = doc.map.decor_slot(&id);
            doc.map.decor.push(Decor { def: slot, x: (r.x + r.w / 2.0) as i32, y: (r.y + r.h) as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            made = id;
        }
        let label = format!("Build a round room of {tiles} tiles");
        if !self.commit_built(*snap, cells, value, &label) {
            return Err("nothing to build here: the room is there already".into());
        }
        Ok(if made.is_empty() { format!("Painted a round floor of {tiles} tiles") } else { format!("Built a round room of {tiles} tiles ('{made}': its definition changes its doorways, windows and wall)") })
    }

    // ------------------------------------------------------------ houses

    /// A house on rectangle `r` (world pixels, on tile edges) in the look of building prop
    /// `style` with `storeys` storeys: a new prop of that size, its door in the middle of the
    /// front, windows along the walls. Dragged from inside another house it starts at that
    /// one's wall; touching one, it becomes its wing (as high, in its look, one roof over
    /// both). Returns what to tell.
    pub fn build_house(&mut self, r: Rect, style: &str, storeys: u8) -> Result<String, String> {
        self.build_house_shaped(r, style, storeys, None)
    }

    /// A round house on rectangle `r` (world pixels, on tile edges): the round building in that
    /// rectangle in the look of building prop `style`, `storeys` storeys high, its roof of kind
    /// `roof` (a cone, a dome or flat; another kind is built as a cone), its door to the south and
    /// windows round it. It is never joined to another house. Returns what to tell.
    pub fn build_round_house(&mut self, r: Rect, style: &str, storeys: u8, roof: RoofKind) -> Result<String, String> {
        self.build_house_shaped(r, style, storeys, Some(roof))
    }

    /// [`Self::build_house`], round with a roof of that kind when `round` says one.
    fn build_house_shaped(&mut self, r: Rect, style: &str, storeys: u8, round: Option<RoofKind>) -> Result<String, String> {
        let ts = self.ts();
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let mut r = r;
        // Dragged from inside another house: the part outside it.
        let houses: Vec<Rect> = self.doc.as_ref().map_or(Vec::new(), |doc| doc.map.decor.iter().filter_map(|d| self.build_footprint(d).filter(|(p, _)| is_house(p)).map(|(_, fr)| fr)).collect());
        for fr in houses {
            r = cut_against(r, fr);
        }
        let Some(style) = self.build_style(style) else { return Err("this project has no building to build like: pick one under the Build tool's Built like (the asset library's houses are offered there), or make a prop with a Building shape".into()) };
        // A house it touches: the new one is its wing, in its look. (Round ones join nothing.)
        let neighbour = self.doc.as_ref().filter(|_| round.is_none()).and_then(|doc| {
            doc.map.decor.iter().enumerate().find_map(|(i, d)| {
                let (p, fr) = self.build_footprint(d)?;
                let shape = p.building.as_ref().filter(|s| s.walls && !s.round && d.turn() == 0 && !d.flip)?.clone();
                let side = touching(r, fr, ts)?;
                Some((i, p, shape, fr, side))
            })
        });
        let (look, shape0) = match &neighbour {
            Some((_, p, s, ..)) => (p.clone(), s.clone()),
            None => (style.clone(), style.building.clone().unwrap_or_default()),
        };
        let closed: Vec<WallSide> = neighbour.iter().map(|n| n.4).collect();
        let storeys = if neighbour.is_some() { 1 } else { storeys.clamp(1, 3) };
        let mut shape = match round {
            Some(roof) => round_house_shape(&shape0, r.w, r.h, storeys, roof),
            None => house_shape(&shape0, r.w, r.h, storeys, &closed),
        };
        let id = new_id(&self.project.db, &look.id, "built", &[]);
        let mut made = vec![id.clone()];
        let mut joined = String::new();
        if let Some((i, mp, mut ms, fr, side)) = neighbour {
            // The wing: as high, its ridge along its longer side (whichever ridge points into the
            // other building runs on into its roof); each knows the other.
            shape.height = shape0.height;
            shape.ridge = Ridge::Auto;
            close_side(&mut ms, fr, opposite(side), r);
            ms.joins.push(Join { prop: id.clone(), at: [r.x - fr.x, r.y - fr.y] });
            // That house changes: a copy of its prop when others use it.
            let uses = self.doc.as_ref().map_or(0, |doc| doc.map.decor.iter().filter(|d| doc.map.decor_defs.get(d.def as usize) == Some(&mp.id)).count());
            joined = if mp.id.contains("_built_") && uses == 1 { mp.id.clone() } else { new_id(&self.project.db, &mp.id, "built", &[&id]) };
            shape.joins = vec![Join { prop: joined.clone(), at: [fr.x - r.x, fr.y - r.y] }];
            if joined == mp.id {
                if let Some(q) = self.project.db.props.iter_mut().find(|q| q.id == joined) {
                    q.building = Some(ms);
                }
            } else {
                self.project.db.props.push(PropDef { id: joined.clone(), name: format!("{} (joined)", mp.name), building: Some(ms), model: String::new(), ..mp.clone() });
                self.project.db.reindex();
                if let Some(doc) = &mut self.doc {
                    let slot = doc.map.decor_slot(&joined);
                    doc.map.decor[i].def = slot;
                }
            }
            made.push(joined.clone());
        }
        let tiles = format!("{}x{}", (r.w / ts) as i32, (r.h / ts) as i32);
        let kind = if round.is_some() { "round, " } else { "" };
        let name = if storeys > 1 { format!("{} ({kind}{tiles}, {storeys} storeys)", look.name) } else { format!("{} ({kind}{tiles})", look.name) };
        self.project.db.props.push(PropDef { id: id.clone(), name: name.clone(), hitbox: [r.w, r.h], building: Some(shape), model: String::new(), ..look });
        self.built_props(&made);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let slot = doc.map.decor_slot(&id);
        doc.map.decor.push(Decor { def: slot, x: (r.x + r.w / 2.0) as i32, y: (r.y + r.h) as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        self.commit_map(*snap, &format!("Build {name}"));
        Ok(if joined.is_empty() { format!("Built the {}house '{id}' ({tiles} tiles): its definition changes its doors, windows and roof", if round.is_some() { "round " } else { "" }) } else { format!("Built '{id}' ({tiles} tiles) as a wing of '{joined}': one roof over both") })
    }

    // ------------------------------------------------------------ roofs

    /// The height (world pixels) a roof over tiles `cells` sits at: the tallest wall piece
    /// standing on or beside them, else prop `wall`'s, else a storey.
    fn roof_height(&self, cells: &BTreeSet<(i32, i32)>, wall: &str) -> f32 {
        let ts = self.ts();
        let chosen = self.project.db.prop(wall).filter(|w| w.block > 0.0).map_or(48.0, |w| w.block);
        let Some(doc) = self.doc.as_ref() else { return chosen };
        let near = |r: Rect| cells.iter().any(|&(x, y)| Rect::new((x - 1) as f32 * ts, (y - 1) as f32 * ts, 3.0 * ts, 3.0 * ts).overlaps(&r));
        doc.map.decor.iter().filter_map(|d| self.build_footprint(d)).filter(|(p, r)| is_wall(p) && p.block > 0.0 && near(*r)).map(|(p, _)| p.block).fold(None, |m: Option<f32>, h| Some(m.map_or(h, |m| m.max(h)))).unwrap_or(chosen)
    }

    /// The roofs over `cells` put on the map (no step: the caller's).
    fn roof_over(&mut self, cells: &BTreeSet<(i32, i32)>, style: &str, kind: RoofKind, wall: &str) -> Result<(usize, f32), String> {
        if cells.is_empty() {
            return Err("mark the roof's tiles first".into());
        }
        let ts = self.ts();
        let Some(style) = self.build_style(style) else { return Err("this project has no building whose roof to copy: pick one under the Build tool's Roofed like (the asset library's houses are offered there), or make a prop with a Building shape".into()) };
        let height = self.roof_height(cells, wall);
        let rects: Vec<Rect> = cut_into_rects(cells).into_iter().map(|(x, y, w, h)| Rect::new(x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts)).collect();
        let mut ids: Vec<String> = Vec::new();
        for _ in &rects {
            let taken: Vec<&str> = ids.iter().map(String::as_str).collect();
            let id = new_id(&self.project.db, &style.id, "roof", &taken);
            ids.push(id);
        }
        let base = style.building.clone().unwrap_or_default();
        for (k, r) in rects.iter().enumerate() {
            let joins = rects.iter().enumerate().filter(|(j, o)| *j != k && touching(*r, **o, ts).is_some()).map(|(j, o)| Join { prop: ids[j].clone(), at: [o.x - r.x, o.y - r.y] }).collect();
            // The biggest part's ridge runs along its longer side; every other part's points into
            // the bigger part it meets (the cut comes biggest first), so their roofs meet.
            let ridge = rects[..k].iter().find_map(|o| touching(*r, *o, ts)).map_or(Ridge::Auto, |side| if matches!(side, WallSide::North | WallSide::South) { Ridge::NorthSouth } else { Ridge::EastWest });
            let shape = BuildingShape { walls: false, height, roof: kind, openings: Vec::new(), chimneys: Vec::new(), joins, base_height: 0.0, ridge, ..base.clone() };
            let tiles = format!("{}x{}", (r.w / ts) as i32, (r.h / ts) as i32);
            self.project.db.props.push(PropDef { id: ids[k].clone(), name: format!("Roof ({tiles})"), hitbox: [r.w, r.h], building: Some(shape), model: String::new(), solid: false, states: Vec::new(), triggers: Vec::new(), ..style.clone() });
        }
        self.built_props(&ids);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        for (r, id) in rects.iter().zip(&ids) {
            let d = Decor { def: doc.map.decor_slot(id), x: (r.x + r.w / 2.0) as i32, y: (r.y + r.h) as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
            doc.map.decor.push(d);
        }
        Ok((rects.len(), height))
    }

    /// A roof alone over the tiles `cells` (any shape) in the look of building prop `style`,
    /// of kind `kind`, as high as the walls under it (else as prop `wall`): cut into
    /// rectangles, each a roof prop of its own, joined where they touch so their roofs run
    /// into each other.
    pub fn build_roof(&mut self, cells: &BTreeSet<(i32, i32)>, style: &str, kind: RoofKind, wall: &str) -> Result<String, String> {
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let (parts, height) = self.roof_over(cells, style, kind, wall)?;
        self.commit_map(*snap, &format!("Build a roof over {}", crate::words::count_of(cells.len(), "tile")));
        Ok(format!("Built a roof over {} tiles ({parts} {}) at {height} px", cells.len(), if parts == 1 { "part" } else { "parts" }))
    }

    /// The tiles the walls around ground point `at` enclose, and those the walls stand on: what
    /// a roof over that room covers. An error when the walls don't close it in.
    pub fn roof_fill(&self, at: Vec2) -> Result<BTreeSet<(i32, i32)>, String> {
        let ts = self.ts();
        let Some(doc) = self.doc.as_ref() else { return Err("no map is open".into()) };
        // Thin walls block crossing their tile edge; thick ones fill their tile.
        let mut edges: std::collections::HashSet<((i32, i32), (i32, i32))> = Default::default();
        let mut solid: BTreeSet<(i32, i32)> = Default::default();
        for d in &doc.map.decor {
            let Some((p, r)) = self.build_footprint(d) else { continue };
            if !is_wall(&p) {
                continue;
            }
            if thin(&p) {
                let c = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
                if r.w >= r.h {
                    // Along a horizontal edge: between the tiles north and south of it.
                    let (x, e) = ((c.x / ts).floor() as i32, (c.y / ts).round() as i32);
                    edges.insert(((x, e - 1), (x, e)));
                } else {
                    let (e, y) = ((c.x / ts).round() as i32, (c.y / ts).floor() as i32);
                    edges.insert(((e - 1, y), (e, y)));
                }
            } else {
                solid.insert((((r.x + r.w / 2.0) / ts).floor() as i32, ((r.y + r.h / 2.0) / ts).floor() as i32));
            }
        }
        // A door put into a wall closes its edge like the piece it took the place of.
        for e in doc.map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            use rustpg_engine::entity::Facing;
            if !self.project.db.prop(&e.def).is_some_and(|p| p.door) {
                continue;
            }
            if matches!(e.facing, Facing::Left | Facing::Right) {
                // (In a north-to-south wall: it stands where that piece did, its feet at the south end.)
                let (edge, y) = ((e.x / ts).round() as i32, ((e.y - ts / 2.0) / ts).floor() as i32);
                edges.insert(((edge - 1, y), (edge, y)));
            } else {
                let (x, edge) = ((e.x / ts).floor() as i32, (e.y / ts).round() as i32);
                edges.insert(((x, edge - 1), (x, edge)));
            }
        }
        let start = ((at.x / ts).floor() as i32, (at.y / ts).floor() as i32);
        if solid.contains(&start) {
            return Err("click inside the walls, not on them".into());
        }
        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
        let mut seen: BTreeSet<(i32, i32)> = [start].into();
        let mut todo = vec![start];
        let mut walls_on: BTreeSet<(i32, i32)> = Default::default();
        while let Some((x, y)) = todo.pop() {
            if seen.len() > 1200 || x <= 0 || y <= 0 || x >= mw - 1 || y >= mh - 1 {
                return Err("those walls don't close in a room: paint the roof instead, or close the walls".into());
            }
            for n in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let key = if n < (x, y) { (n, (x, y)) } else { ((x, y), n) };
                if edges.contains(&key) || seen.contains(&n) {
                    continue;
                }
                if solid.contains(&n) {
                    walls_on.insert(n);
                    continue;
                }
                seen.insert(n);
                todo.push(n);
            }
        }
        seen.extend(walls_on);
        Ok(seen)
    }

    // ------------------------------------------------------------ doors and windows

    /// The building prop scenery `i` shows, ready to be changed: its own prop, or a copy when
    /// other scenery of the map shows it too or it wasn't built here (the scenery then shows
    /// the copy).
    fn own_building(&mut self, i: usize) -> Option<String> {
        let doc = self.doc.as_ref()?;
        let id = doc.map.decor_defs.get(doc.map.decor.get(i)?.def as usize)?.clone();
        let uses = doc.map.decor.iter().filter(|d| doc.map.decor_defs.get(d.def as usize) == Some(&id)).count();
        if id.contains("_built_") && uses == 1 {
            return Some(id);
        }
        let p = self.project.db.prop(&id)?.clone();
        let nid = new_id(&self.project.db, &id, "built", &[]);
        self.project.db.props.push(PropDef { id: nid.clone(), name: format!("{} (own)", p.name), ..p });
        self.project.db.reindex();
        let doc = self.doc.as_mut()?;
        let slot = doc.map.decor_slot(&nid);
        doc.map.decor[i].def = slot;
        Some(nid)
    }

    fn set_house_shape(&mut self, id: &str, shape: BuildingShape) {
        if let Some(q) = self.project.db.props.iter_mut().find(|q| q.id == id) {
            q.building = Some(shape);
        }
        self.built_props(&[id.to_string()]);
    }

    /// Puts a door, a window or a gap into the house or wall piece the pointer (ground point
    /// `g`) shows. A house gets an opening of its own where the pointer meets its south or
    /// east wall; a wall piece becomes door prop `piece` (an object: it opens in play), or
    /// nothing; a window `piece` that hangs on walls (`hangs_on_wall`) is put on the piece's face
    /// (see [`Self::hang_window`]), an older window wall piece takes the piece's place.
    pub fn put_opening(&mut self, g: Vec2, what: Put, piece: &str) -> Result<String, String> {
        if what == Put::Window {
            if let Some(w) = self.project.db.prop(piece).filter(|w| hangs_on_wall(w)).cloned() {
                return self.hang_window(g, &w);
            }
        }
        let Some(hit) = self.build_pick(g, |p| is_wall(p) || is_house(p)) else { return Err("click a wall or a house".into()) };
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        if hit.prop.building.is_some() {
            return self.house_opening(hit, g, what == Put::Door, what == Put::Gap, *snap);
        }
        let wall_name = self.def_label(EntityKind::Prop, &hit.prop.id);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let old = doc.map.decor[hit.index];
        let (label, msg) = match what {
            Put::Gap => {
                doc.map.decor.remove(hit.index);
                (format!("Take a piece of {wall_name} out"), format!("Took a piece of {wall_name} out"))
            }
            Put::Window => {
                let Some(w) = self.project.db.prop(piece).filter(|w| is_window(w)) else { return Err("pick a window piece first".into()) };
                doc.map.decor.remove(hit.index);
                let new = Decor { def: doc.map.decor_slot(&w.id), ..old };
                doc.map.decor.push(new);
                (format!("Put {} into the wall", w.name), format!("Put {} into the wall", w.name))
            }
            Put::Door => {
                let Some(dp) = self.project.db.prop(piece).filter(|d| d.door) else { return Err("pick a door first".into()) };
                doc.map.decor.remove(hit.index);
                let uid = doc.map.alloc_uid();
                let mut e = EntityInstance::new(uid, EntityKind::Prop, &dp.id, old.x as f32, old.y as f32);
                e.facing = rustpg_engine::decor::turn_facing(old.turn());
                doc.map.entities.push(e);
                (format!("Put {} into the wall", dp.name), format!("Put {} into the wall (it opens in play)", dp.name))
            }
        };
        self.commit_map(*snap, &label);
        Ok(msg)
    }

    /// Puts window `w` (a prop that hangs on walls) on the wall piece the pointer (ground point
    /// `g`) shows, in the middle of the face it meets: the south face of a piece running east to
    /// west, the east face of one running north to south (the window turned to face east); a
    /// whole-tile piece by the face the pointer is on. A house gets a window of its own instead.
    /// One step of the history.
    pub fn hang_window(&mut self, g: Vec2, w: &PropDef) -> Result<String, String> {
        let Some(hit) = self.build_pick(g, |p| holds_windows(p) || is_house(p)) else { return Err("click a wall or a house".into()) };
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        if hit.prop.building.is_some() {
            return self.house_opening(hit, g, false, false, *snap);
        }
        let (ew, ns) = runs(hit.rect);
        let north_south = if ew && ns { hit.face == 2 } else { ns };
        let (feet, turn) = mount_on(w, hit.rect, north_south);
        let wall_name = self.def_label(EntityKind::Prop, &hit.prop.id);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let slot = doc.map.decor_slot(&w.id);
        let mut d = Decor { def: slot, x: feet.x.round() as i32, y: feet.y.round() as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        d.set_turn(turn);
        if doc.map.decor.contains(&d) {
            return Err(format!("{} is on that wall already", w.name));
        }
        doc.map.decor.push(d);
        let label = format!("Put {} on {wall_name}", w.name);
        self.commit_map(*snap, &label);
        Ok(format!("Put {} on {wall_name}{}", w.name, if north_south { " (its east face)" } else { "" }))
    }

    /// The window hanging on the wall piece the pointer (ground point `g`) shows: its place in
    /// the map's scenery (the one whose middle is in the piece, nearest the pointer).
    fn window_on_wall(&self, g: Vec2) -> Option<usize> {
        let hit = self.build_pick(g, holds_windows)?;
        let doc = self.doc.as_ref()?;
        let db = &self.project.db;
        let at = g + vec2(hit.z, hit.z) * LIFT;
        doc.map
            .decor
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let p = db.prop(doc.map.decor_defs.get(d.def as usize)?).filter(|p| hangs_on_wall(p))?;
                let r = decor_rect(p, d);
                let mid = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
                hit.rect.contains(mid).then(|| (i, mid.distance(at)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Where on a round building or room the pointer (ground point `g`) meets it, as an
    /// [`Opening::angle`] of its own (turned and mirrored back), with the building's shape.
    fn round_angle(&self, hit: &Hit, g: Vec2) -> Option<(f32, BuildingShape)> {
        let shape = hit.prop.building.clone().filter(|b| b.round)?;
        let d = *self.doc.as_ref()?.map.decor.get(hit.index)?;
        let at = g + vec2(hit.z, hit.z) * LIFT;
        Some((placed(&hit.prop, &shape, &d).angle_of(at, d.flip), shape))
    }

    /// A door, a window or (a round room) a doorway where the pointer meets a round building's
    /// wall, by its angle round it.
    fn round_opening(&mut self, hit: Hit, g: Vec2, put: Put, snap: crate::mapedit::MapSnap) -> Result<String, String> {
        let Some((angle, shape)) = self.round_angle(&hit, g) else { return Err("that house can't be changed".into()) };
        let room = shape.is_room();
        if put == Put::Gap && !room {
            return Err("houses get doors and windows; right-click one to take it away".into());
        }
        if hit.face == 0 && !room {
            return Err("that is the roof: click a wall".into());
        }
        // (A round room's door is a doorway: a gap in its ring.)
        let door = put != Put::Window;
        let style = self.build_style("");
        let Some(id) = self.own_building(hit.index) else { return Err("that house can't be changed".into()) };
        let Some(mut shape) = self.project.db.prop(&id).and_then(|p| p.building.clone()) else { return Err("that house can't be changed".into()) };
        let hitbox = hit.prop.hitbox;
        let like = shape.openings.iter().find(|o| (o.sill <= 0.0) == door).cloned();
        let template = if room && door { like.or_else(|| Some(room_doorway(shape.height, false))) } else { like.or_else(|| style.and_then(|s| s.building?.openings.into_iter().find(|o| (o.sill <= 0.0) == door))) };
        let mut o = template.unwrap_or(Opening { side: WallSide::South, at: 0.0, picture: TextureRef::default(), size: if door { DOOR_SIZE } else { WINDOW_SIZE }, sill: if door { 0.0 } else { WINDOW_SILL }, ..Default::default() });
        (o.side, o.at, o.angle) = (WallSide::South, 0.0, angle.round().rem_euclid(360.0));
        if !door && hit.z > o.sill + o.size[1] + 8.0 {
            // An upper window: as high as clicked.
            o.sill = (((hit.z - o.size[1] / 2.0) / 4.0).round() * 4.0).clamp(o.sill, (shape.height - o.size[1] - 4.0).max(o.sill));
        }
        if !door {
            o.sill = o.sill.min((shape.height - o.size[1] - 4.0).max(1.0));
        }
        shape.openings.retain(|q| !(angle_apart(q.angle, o.angle) < (arc_of(hitbox, q.size[0]) + arc_of(hitbox, o.size[0])) / 2.0 && (q.sill - o.sill).abs() < (q.size[1] + o.size[1]) / 2.0));
        shape.openings.push(o.clone());
        self.set_house_shape(&id, shape);
        let what = if room && door { "doorway" } else if door { "door" } else { "window" };
        let label = format!("Put a {what} into {}", self.def_label(EntityKind::Prop, &id));
        self.commit_map(snap, &label);
        self.begin_unnamed(&label);
        Ok(format!("Put a {what} into '{id}' at {} degrees", o.angle))
    }

    /// A door or window where the pointer meets a house's south or east wall.
    fn house_opening(&mut self, hit: Hit, g: Vec2, door: bool, gap: bool, snap: crate::mapedit::MapSnap) -> Result<String, String> {
        if hit.prop.building.as_ref().is_some_and(|b| b.round) {
            let put = if gap { Put::Gap } else if door { Put::Door } else { Put::Window };
            return self.round_opening(hit, g, put, snap);
        }
        if gap {
            return Err("houses get doors and windows; right-click one to take it away".into());
        }
        if hit.face == 0 {
            return Err("that is the roof: click a wall".into());
        }
        let (r, z) = (hit.rect, hit.z);
        let at = g + vec2(z, z) * LIFT;
        let (side, along, len) = if hit.face == 2 { (WallSide::East, at.y - r.y, r.h) } else { (WallSide::South, at.x - r.x, r.w) };
        let style = self.build_style("");
        let Some(id) = self.own_building(hit.index) else { return Err("that house can't be changed".into()) };
        let Some(mut shape) = self.project.db.prop(&id).and_then(|p| p.building.clone()) else { return Err("that house can't be changed".into()) };
        let template = shape.openings.iter().find(|o| (o.sill <= 0.0) == door).cloned().or_else(|| style.and_then(|s| s.building?.openings.into_iter().find(|o| (o.sill <= 0.0) == door)));
        let mut o = template.unwrap_or(Opening { side, at: 0.0, picture: TextureRef::default(), size: if door { DOOR_SIZE } else { WINDOW_SIZE }, sill: if door { 0.0 } else { WINDOW_SILL }, ..Default::default() });
        o.side = side;
        o.at = ((along / 8.0).round() * 8.0).clamp(o.size[0] / 2.0 + 2.0, (len - o.size[0] / 2.0 - 2.0).max(o.size[0] / 2.0 + 2.0));
        if !door && z > o.sill + o.size[1] + 8.0 {
            // An upper window: as high as clicked.
            o.sill = (((z - o.size[1] / 2.0) / 4.0).round() * 4.0).clamp(o.sill, (shape.height - o.size[1] - 4.0).max(o.sill));
        }
        shape.openings.retain(|q| !(q.side == side && (q.at - o.at).abs() < (q.size[0] + o.size[0]) / 2.0 && (q.sill - o.sill).abs() < (q.size[1] + o.size[1]) / 2.0));
        shape.openings.push(o);
        self.set_house_shape(&id, shape);
        let what = if door { "door" } else { "window" };
        self.commit_map(snap, &format!("Put a {what} into {}", self.def_label(EntityKind::Prop, &id)));
        self.begin_unnamed(&format!("Put a {what} into {}", self.def_label(EntityKind::Prop, &id)));
        Ok(format!("Put a {what} into '{id}'"))
    }

    /// Takes away the house's door or window the pointer shows, a door put into a wall (wall
    /// prop `wall` comes back in its place; "" = a gap stays), or a window hanging on the wall
    /// piece it shows.
    pub fn take_opening(&mut self, g: Vec2, wall: &str) -> Result<String, String> {
        let ts = self.ts();
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let door = self.doc.as_ref().and_then(|doc| {
            doc.map
                .entities
                .iter()
                .filter(|e| e.kind == EntityKind::Prop)
                .filter_map(|e| Some((e, self.project.db.prop(&e.def).filter(|d| d.door)?)))
                .find(|(e, d)| sight_hit(g, Rect::new(e.x - ts / 2.0, e.y - ts, ts, ts), d.block.max(ts)).is_some())
                .map(|(e, _)| (e.uid, e.x, e.y, e.facing))
        });
        if let Some((uid, x, y, facing)) = door {
            let wall = self.project.db.prop(wall).filter(|w| is_wall(w)).cloned();
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            doc.map.entities.retain(|e| e.uid != uid);
            if let Some(w) = wall {
                let mut d = Decor { def: doc.map.decor_slot(&w.id), x: x as i32, y: y as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
                d.set_turn(rustpg_engine::decor::facing_turn(facing));
                doc.map.decor.push(d);
            }
            self.commit_map(*snap, "Take a door out of the wall");
            return Ok("Took the door away".into());
        }
        if let Some(i) = self.window_on_wall(g) {
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            let d = doc.map.decor.remove(i);
            let id = doc.map.decor_defs.get(d.def as usize).cloned().unwrap_or_default();
            let label = format!("Take {} off the wall", self.def_label(EntityKind::Prop, &id));
            self.commit_map(*snap, &label);
            return Ok(format!("Took {} off the wall", self.def_label(EntityKind::Prop, &id)));
        }
        let room = |p: &PropDef| p.building.as_ref().is_some_and(|b| b.is_room());
        let Some(hit) = self.build_pick(g, is_house).filter(|h| h.face != 0 || room(&h.prop)) else { return Err("right-click a door or window in a wall".into()) };
        let Some(shape) = &hit.prop.building else { return Err("right-click a door or window in a wall".into()) };
        let found = match self.round_angle(&hit, g) {
            // (Round: by the angle; a doorway, where the pointer looks through it, at any height in it.)
            Some((angle, _)) => shape.openings.iter().position(|o| angle_apart(o.angle, angle) <= (arc_of(hit.prop.hitbox, o.size[0] + 8.0)) / 2.0 && (o.sill - 4.0..=o.sill + o.size[1] + 4.0).contains(&hit.z)),
            None => {
                let at = g + vec2(hit.z, hit.z) * LIFT;
                let (side, along) = if hit.face == 2 { (WallSide::East, at.y - hit.rect.y) } else { (WallSide::South, at.x - hit.rect.x) };
                shape.openings.iter().position(|o| o.side == side && (o.at - along).abs() <= o.size[0] / 2.0 + 4.0 && (o.sill - 4.0..=o.sill + o.size[1] + 4.0).contains(&hit.z))
            }
        };
        let Some(n) = found else { return Err("there is no door or window here".into()) };
        let Some(id) = self.own_building(hit.index) else { return Err("that house can't be changed".into()) };
        let Some(mut shape) = self.project.db.prop(&id).and_then(|p| p.building.clone()) else { return Err("that house can't be changed".into()) };
        shape.openings.remove(n);
        self.set_house_shape(&id, shape);
        let label = format!("Take a door or window out of {}", self.def_label(EntityKind::Prop, &id));
        self.commit_map(*snap, &label);
        self.begin_unnamed(&label);
        Ok(format!("Took a door or window out of '{id}'"))
    }
}

impl Workspace {
    /// A level added to the building of the open map (an interior): a new map `name` ("" =
    /// `<map>_upper` going `up`, else `<map>_cellar`) as big, lit, coloured and with the same music,
    /// with one room on the outline of this map's rooms (their walls' look, the floor under the
    /// stair, closed on all four sides; `window`, a prop that hangs on walls, on its outer walls
    /// going up, "" = none), joined to this map by a stair at tile `at` (a room's floor): going up,
    /// *Stairs up* rising north of the tile with its foot on it here and *Stairs down* above it
    /// there; going down, *Stairs down* in the floor here and *Stairs up* there. On each map a
    /// portal on the stair's tile leads to a spawn beside the other one's (`to_<map>`,
    /// `from_<map>`). The new map's file is written at once (as a new map), this map's change is one
    /// step; the map stays open. Says what was made.
    pub fn add_level(&mut self, at: (i32, i32), up: bool, name: &str, window: &str) -> Result<String, String> {
        self.add_level_with(at, up, name, window, "", "")
    }

    /// [`Self::add_level`] with the new level's walls of prop `wall` and its floor of material
    /// `floor` ("" = this map's: the thin wall it uses most, the floor under the stair): a cellar
    /// of stone under a house of timber.
    pub fn add_level_with(&mut self, at: (i32, i32), up: bool, name: &str, window: &str, wall: &str, floor: &str) -> Result<String, String> {
        if !wall.is_empty() {
            self.wall_prop(wall)?;
        }
        if !floor.is_empty() && self.project.db.material(floor).is_none() {
            return Err(format!("\"{floor}\" is not a ground material"));
        }
        let (wall_wish, floor_wish) = (wall.to_string(), floor.to_string());
        use rustpg_engine::map::{Zone, ZoneKind};
        use rustpg_engine::refactor::RefKind;
        let ts = self.ts();
        let Some(doc) = self.doc.as_ref() else { return Err("no map is open".into()) };
        let here = doc.map.name.clone();
        if crate::structdoc::is_scratch(&here) {
            return Err("a structure has no levels: build them on a map".into());
        }
        let db = &self.project.db;
        let rooms = rustpg_engine::rooms::Rooms::of(&doc.map, db);
        let Some(room) = rooms.tile(at.0, at.1) else { return Err("click the floor of a room: the stair goes there (a room is closed by walls on all sides)".into()) };
        let (x, y) = at;
        if up && (rooms.tile(x, y - 1) != Some(room) || rooms.tile(x, y - 2) != Some(room)) {
            return Err("the stair up rises to the north: the two tiles north of the one clicked must be the same room's floor".into());
        }
        // Where one arrives from the other level: a free tile of the room beside the stair (south
        // first; going up not the two the stair rises over).
        let walk = crate::schedulecheck::walkable(&doc.map, db);
        let free = |tx: i32, ty: i32| rooms.tile(tx, ty) == Some(room) && walk.get((ty * doc.map.width as i32 + tx) as usize).copied().unwrap_or(false);
        let Some(arrive) = [(x, y + 1), (x + 1, y), (x - 1, y), (x, y - 1)].into_iter().filter(|&(_, ty)| !(up && ty < y)).find(|&(tx, ty)| free(tx, ty)) else {
            return Err("a free tile of the room's floor must lie beside the stair (where one arrives from the other level)".into());
        };
        // The building's outline: the box round all its rooms.
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for r in 1..=rooms.count {
            for (ry, rx, n) in rooms.runs(r) {
                x0 = x0.min(rx as i32);
                x1 = x1.max((rx + n) as i32 - 1);
                y0 = y0.min(ry as i32);
                y1 = y1.max(ry as i32);
            }
        }
        // Its walls' look (the thin wall it uses most), its floor under the stair, the void round it.
        let mut uses: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for d in &doc.map.decor {
            if let Some(p) = doc.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| is_wall(p) && thin(p) && !p.id.ends_with("_side")) {
                *uses.entry(p.id.as_str()).or_default() += 1;
            }
        }
        let wall = if !wall_wish.is_empty() { wall_wish } else { uses.iter().max_by_key(|(_, n)| **n).map(|(id, _)| id.to_string()).or_else(|| db.props.iter().find(|p| is_wall(p) && thin(p)).map(|p| p.id.clone())).unwrap_or_default() };
        let cell = |tx: i32, ty: i32| doc.map.material_of(doc.map.ground.get(tx * 4 + 2, ty * 4 + 2)).map(String::from);
        let floor = if !floor_wish.is_empty() { floor_wish } else { cell(x, y).unwrap_or_default() };
        let void = cell(0, 0);
        let (w, h, lighting, background, music) = (doc.map.width, doc.map.height, doc.map.lighting, doc.map.background, doc.map.music.clone());
        let new_name = if name.trim().is_empty() {
            let base = format!("{here}_{}", if up { "upper" } else { "cellar" });
            rustpg_engine::refactor::unique_id(&base, |c| self.maps.iter().any(|m| m == c))
        } else {
            name.trim().to_string()
        };
        if !crate::rename::valid_name(&new_name) {
            return Err("map names use letters, digits, '_' and '-'".into());
        }
        if self.maps.contains(&new_name) {
            return Err(format!("a map named \"{new_name}\" exists"));
        }
        // (Going down, the stair up there rises north of the tile, or south where the outline
        // leaves no room to the north: turned round, its foot still on the tile.)
        let rises_south = !up && y - 2 < y0;
        if rises_south && y + 2 > y1 {
            return Err("the stair up from the level below needs two rows of the building north or south of the tile: pick another".into());
        }
        // The stairs: the project's, else the asset library's.
        for id in ["stairs_up", "stairs_down"] {
            if self.project.db.prop(id).is_none() {
                self.bring_from_library(RefKind::Prop, id, &format!("Took {id} from the asset library"))?;
                if self.project.db.prop(id).is_none() {
                    return Err(format!("this project has no {id} and the asset library has none to take"));
                }
            }
        }
        // Here: the stair, its portal and the spawn beside it.
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let (here_stair, there_stair) = if up { ("stairs_up", "stairs_down") } else { ("stairs_down", "stairs_up") };
        let stair_at = |stair: &str, x: i32, y: i32| if stair == "stairs_up" { vec2((x as f32 + 0.5) * ts, y as f32 * ts) } else { vec2((x as f32 + 0.5) * ts, (y + 1) as f32 * ts) };
        let Some(doc) = self.doc.as_mut() else { return Err("no map is open".into()) };
        let to_there = crate::mapops::unique_zone_name(&doc.map, &format!("to_{new_name}"));
        let from_there = rustpg_engine::refactor::unique_id(&format!("from_{new_name}"), |c| doc.map.zones.iter().any(|z| z.name == c) || c == to_there);
        let feet = stair_at(here_stair, x, y);
        let uid = doc.map.alloc_uid();
        doc.map.entities.push(EntityInstance::new(uid, EntityKind::Prop, here_stair, feet.x, feet.y));
        let (to_here, from_here) = (format!("to_{here}"), format!("from_{here}"));
        let uid = doc.map.alloc_uid();
        doc.map.zones.push(Zone { uid, name: to_there.clone(), x: x as u32, y: y as u32, w: 1, h: 1, kind: ZoneKind::Portal { target_map: new_name.clone(), target_spawn: from_here.clone(), by_door: false }, triggers: Vec::new(), loot: None, shape: Default::default() });
        let uid = doc.map.alloc_uid();
        doc.map.zones.push(Zone { uid, name: from_there.clone(), x: arrive.0 as u32, y: arrive.1 as u32, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: Vec::new(), loot: None, shape: Default::default() });
        self.commit_map(*snap, &format!("Add the level {new_name} with a stair"));
        self.history_frame(None);
        // There: the new map with its room.
        self.create_map(&new_name, w, h, void.as_deref())?;
        if let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == new_name) {
            doc.map.lighting = lighting;
            doc.map.background = background;
            doc.map.music = music;
        }
        let outline = Rect::new(x0 as f32 * ts, y0 as f32 * ts, (x1 - x0 + 1) as f32 * ts, (y1 - y0 + 1) as f32 * ts);
        let built = self.build_room_with(outline, &wall, &floor, true, None, NO_DOOR, if up { window } else { "" });
        if let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == new_name) {
            let (sx, sy) = if up { (x, y - 1) } else { (x, y) };
            let feet = if rises_south { vec2((x as f32 + 0.5) * ts, (y + 3) as f32 * ts) } else { stair_at(there_stair, sx, sy) };
            let uid = doc.map.alloc_uid();
            let mut stair = EntityInstance::new(uid, EntityKind::Prop, there_stair, feet.x, feet.y);
            if rises_south {
                stair.facing = Facing::Up;
            }
            doc.map.entities.push(stair);
            let uid = doc.map.alloc_uid();
            doc.map.zones.push(Zone { uid, name: to_here.clone(), x: sx as u32, y: sy as u32, w: 1, h: 1, kind: ZoneKind::Portal { target_map: here.clone(), target_spawn: from_there.clone(), by_door: false }, triggers: Vec::new(), loot: None, shape: Default::default() });
            let uid = doc.map.alloc_uid();
            // (One arrives south of the stair, or beside it on the outline's last row or where the
            // stair rises south.)
            let (ax, ay) = if sy < y1 && !rises_south { (sx, sy + 1) } else if sx < x1 { (sx + 1, sy) } else { (sx - 1, sy) };
            doc.map.zones.push(Zone { uid, name: from_here.clone(), x: ax as u32, y: ay as u32, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: Vec::new(), loot: None, shape: Default::default() });
        }
        self.save_map()?;
        self.open_map(&here);
        self.stale = true;
        let room = built.map(|s| format!(" ({})", s.to_lowercase())).unwrap_or_default();
        Ok(format!("Made the level {new_name}{room}: a stair {} at tile {x}, {y}, joined by the portals {to_there} and {to_here}", if up { "up" } else { "down" }))
    }
}

/// A building prop as the script reads it: `Roof:WxD:doors/windows/chimneys` (0.35's
/// `buildings=` entry without the id); `None` for a prop that is no building.
pub fn building_line(p: &PropDef) -> Option<String> {
    let b = p.building.as_ref()?;
    let doors = b.openings.iter().filter(|o| o.sill <= 0.0).count();
    Some(format!("{:?}:{}x{}:{}/{}/{}", b.roof, p.hitbox[0], p.hitbox[1], doors, b.openings.len() - doors, b.chimneys.len()))
}

/// Where on `side` (a wall `length` pixels long) an opening `width` wide has the most room: the
/// middle of the widest stretch the others leave free, and how wide that stretch is.
fn free_place(openings: &[Opening], side: WallSide, length: f32, width: f32) -> (f32, f32) {
    widest_free(openings.iter().filter(|o| o.side == side).map(|o| (o.at - o.size[0] / 2.0, o.at + o.size[0] / 2.0)).collect(), length, width)
}

/// The middle of the longest stretch of `0..length` that `taken` leaves free, for something
/// `width` long (the middle of it all when nothing fits).
fn free_spot(taken: Vec<(f32, f32)>, length: f32, width: f32) -> f32 {
    widest_free(taken, length, width).0
}

/// [`free_spot`] with the room of that stretch (0 when nothing fits).
fn widest_free(mut taken: Vec<(f32, f32)>, length: f32, width: f32) -> (f32, f32) {
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = (0.0f32, length / 2.0);
    let mut from = 0.0f32;
    for (a, b) in taken.iter().copied().chain([(length, length)]) {
        let room = a - from;
        if room > best.0 {
            best = (room, (from + a) / 2.0);
        }
        from = from.max(b);
    }
    // (No room anywhere: the middle; the creator moves it.)
    if best.0 < width { (length / 2.0, 0.0) } else { (best.1.round(), best.0) }
}

/// The wall of those the game shows (the front, south, and the east one) where an opening
/// `width` wide has the most room, and where on it: a window goes into the widest free
/// stretch of either (the front's on a tie), a door onto the front while it fits there.
fn opening_place(openings: &[Opening], hitbox: [f32; 2], width: f32, door: bool) -> (WallSide, f32) {
    let front = free_place(openings, WallSide::South, hitbox[0], width);
    let side = free_place(openings, WallSide::East, hitbox[1], width);
    if side.1 > front.1 && !(door && front.1 >= width) {
        (WallSide::East, side.0)
    } else {
        (WallSide::South, front.0)
    }
}

/// Where round a round building with footprint `hitbox` an opening `width` wide has the most
/// room (an angle in degrees): a door to the south (0) while it fits there; else the middle of
/// the widest free stretch of the half the view shows of it: the outside's south-east half (from
/// 315 round by the south to 135 degrees), a round room's inside's north-west half (its windows
/// show on the far wall's inner face). With no room there, of the whole wall.
fn round_place(openings: &[Opening], hitbox: [f32; 2], width: f32, door: bool, room: bool) -> f32 {
    let arc = arc_of(hitbox, width);
    let taken: Vec<(f32, f32)> = openings.iter().map(|o| (o.angle, arc_of(hitbox, o.size[0]))).collect();
    if door && taken.iter().all(|&(a, w)| angle_apart(a, 0.0) >= (w + arc) / 2.0 + 4.0) {
        return 0.0;
    }
    let from = if room { 135.0 } else { 315.0 };
    let stretch = |from: f32, length: f32| {
        // (Each opening as a stretch along it, also where it reaches over its start; what lies past its end left out.)
        let along = |a: f32| (a - from).rem_euclid(360.0);
        let spans = taken.iter().flat_map(|&(a, w)| [along(a) - 360.0, along(a)].map(|m| (m - w / 2.0, m + w / 2.0)));
        widest_free(spans.filter(|&(lo, hi)| hi > 0.0 && lo < length).map(|(lo, hi)| (lo, hi.min(length))).collect(), length, arc)
    };
    let (at, room_there) = stretch(from, 180.0);
    let at = if room_there >= arc { from + at } else { from + stretch(from, 360.0).0 };
    at.rem_euclid(360.0).round()
}

impl Workspace {
    /// A door (`door`) or a window added to the building prop `id`: like the last of its kind
    /// (its picture, size and how high it sits), else a door of 26 x 40 on the ground or a
    /// window of 24 x 24 24 pixels up; a window where the walls the game shows have the most
    /// room (the front, else the east wall), a door on the front while it fits there. One
    /// step; the building is built again with it.
    pub fn building_opening(&mut self, id: &str, door: bool) -> Result<String, String> {
        self.building_opening_at(id, door, None)
    }

    /// [`Workspace::building_opening`] at a place of its own: `place` = the wall and how far
    /// along it (from its west end, or its north end for the east and west walls) its middle
    /// is, kept inside the wall (a click on the workshop's picture); `None` = where the most
    /// room is.
    pub fn building_opening_at(&mut self, id: &str, door: bool, place: Option<(WallSide, f32)>) -> Result<String, String> {
        let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
        let name = if p.name.is_empty() { id } else { p.name.as_str() };
        let Some(shape) = &p.building else { return Err(format!("{name} is no building")) };
        if !shape.walls {
            return Err(format!("{name} is a roof without walls"));
        }
        if shape.round {
            return self.building_opening_angle(id, door, None);
        }
        let like = shape.openings.iter().rev().find(|o| (o.sill <= 0.0) == door).cloned();
        let (picture, size, sill) = like.map_or_else(|| (TextureRef::default(), if door { DOOR_SIZE } else { WINDOW_SIZE }, if door { 0.0 } else { WINDOW_SILL }), |o| (o.picture, o.size, o.sill));
        let (side, at) = match place {
            Some((side, at)) => {
                let length = if matches!(side, WallSide::South | WallSide::North) { p.hitbox[0] } else { p.hitbox[1] };
                let half = (size[0] / 2.0).min(length / 2.0);
                (side, at.clamp(half, length - half).round())
            }
            None => opening_place(&shape.openings, p.hitbox, size[0], door),
        };
        let what = if door { "door" } else { "window" };
        let label = format!("Add a {what} to {name}");
        let mut new = p.clone();
        if let Some(b) = &mut new.building {
            b.openings.push(Opening { side, at, picture, size, sill, ..Default::default() });
        }
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(rustpg_engine::refactor::RefKind::Prop, id, value)?;
        self.begin(&label);
        Ok(match side {
            WallSide::East => format!("A {what} on the east wall, {at} pixels from its north end"),
            WallSide::West => format!("A {what} on the west wall, {at} pixels from its north end"),
            WallSide::North => format!("A {what} on the back (north) wall, {at} pixels from its west end"),
            WallSide::South => format!("A {what} on the front (south) wall, {at} pixels from its west end"),
        })
    }

    /// [`Workspace::building_opening`] for a round building or room: at `angle` (degrees from
    /// the south toward the east, as [`Opening::angle`] counts; a click on the workshop's
    /// picture), or where the most room is (`None`). A round room's door is a doorway. One step.
    pub fn building_opening_angle(&mut self, id: &str, door: bool, angle: Option<f32>) -> Result<String, String> {
        let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
        let name = if p.name.is_empty() { id } else { p.name.as_str() };
        let Some(shape) = p.building.as_ref().filter(|b| b.round) else { return Err(format!("{name} is no round building")) };
        if !shape.walls {
            return Err(format!("{name} is a roof without walls"));
        }
        let room = shape.is_room();
        let like = shape.openings.iter().rev().find(|o| (o.sill <= 0.0) == door).cloned();
        let new_one = || if room && door { room_doorway(shape.height, false) } else { Opening { picture: TextureRef::default(), size: if door { DOOR_SIZE } else { WINDOW_SIZE }, sill: if door { 0.0 } else { WINDOW_SILL.min((shape.height - WINDOW_SIZE[1] - 4.0).max(1.0)) }, ..Default::default() } };
        let mut o = like.unwrap_or_else(new_one);
        let angle = angle.map_or_else(|| round_place(&shape.openings, p.hitbox, o.size[0], door, room), |a| a.rem_euclid(360.0).round());
        (o.side, o.at, o.angle) = (WallSide::South, 0.0, angle);
        let what = if room && door { "doorway" } else if door { "door" } else { "window" };
        let label = format!("Add a {what} to {name}");
        let mut new = p.clone();
        if let Some(b) = &mut new.building {
            b.openings.push(o);
        }
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(rustpg_engine::refactor::RefKind::Prop, id, value)?;
        self.begin(&label);
        Ok(format!("A {what} at {angle} degrees round the wall (0 = south, 90 = east)"))
    }

    /// The houses standing on the open map (building props with walls, a wing joined to another
    /// as part of that one), the one built last first: id and name.
    pub fn houses_here(&self) -> Vec<(String, String)> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut out: Vec<(String, String)> = Vec::new();
        let mut wings: BTreeSet<String> = BTreeSet::new();
        for d in doc.map.decor.iter().rev() {
            let Some(p) = doc.map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)) else { continue };
            if !is_house(p) || out.iter().any(|(id, _)| *id == p.id) || wings.contains(&p.id) {
                continue;
            }
            wings.extend(self.house_wings(&p.id));
            wings.remove(&p.id);
            out.push((p.id.clone(), if p.name.is_empty() { p.id.clone() } else { p.name.clone() }));
        }
        out
    }

    /// A building and the buildings joined to it, and to them (an L of two, a T of three).
    fn house_wings(&self, id: &str) -> Vec<String> {
        let mut all = vec![id.to_string()];
        let mut k = 0;
        while k < all.len() {
            if let Some(b) = self.project.db.prop(&all[k]).and_then(|p| p.building.as_ref()) {
                for j in &b.joins {
                    if !all.contains(&j.prop) {
                        all.push(j.prop.clone());
                    }
                }
            }
            k += 1;
        }
        all
    }

    /// The house `prop` of the open map (the first standing there, with the wings joined to it)
    /// saved as a structure called `name`: the tiles under it all with its walls, roof, doors
    /// and windows (they are the building prop's), and what else stands on those tiles; with the
    /// ground when `ground`. One step; returns the structure's id.
    pub fn save_house_as_structure(&mut self, prop: &str, name: &str, ground: bool) -> Result<String, String> {
        let ts = self.ts();
        let wings = self.house_wings(prop);
        let Some(doc) = self.doc.as_ref() else { return Err("no map is open".into()) };
        let mut area: Option<Rect> = None;
        for id in &wings {
            let Some(d) = doc.map.decor.iter().find(|d| doc.map.decor_defs.get(d.def as usize) == Some(id)) else { continue };
            let Some((_, r)) = self.build_footprint(d) else { continue };
            area = Some(area.map_or(r, |a| a.combine_with(r)));
        }
        let Some(r) = area else { return Err(format!("there is no house \"{prop}\" on this map")) };
        // (The tiles the footprint covers; a footprint ends on a tile's edge.)
        let (x0, y0) = ((r.x / ts + 0.01).floor().max(0.0), (r.y / ts + 0.01).floor().max(0.0));
        let (x1, y1) = (((r.x + r.w) / ts - 0.01).ceil(), ((r.y + r.h) / ts - 0.01).ceil());
        self.save_as_structure((x0 as u32, y0 as u32, (x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32), name, ground)
    }

    /// The prop `id` starts again from measurements (pixels): a building (`building`: walls
    /// `h` high under a roof, in the look of the project's first building with walls and a
    /// door like its last one in the front's middle; plain walls and roof without one) or a
    /// box (drawn as a block `h` high with its picture on the faces, in the way). Its footprint is
    /// `w` x `d`; a 3D model it showed is let go (the file stays). One step.
    pub fn prop_from_measures(&mut self, id: &str, building: bool, [w, d, h]: [f32; 3]) -> Result<String, String> {
        let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
        let name = if p.name.is_empty() { id.to_string() } else { p.name.clone() };
        if !(8.0..=1024.0).contains(&w) || !(8.0..=1024.0).contains(&d) || !(4.0..=512.0).contains(&h) {
            return Err("its width and depth are 8 to 1024 pixels, its height 4 to 512".into());
        }
        let mut new = p.clone();
        new.hitbox = [w.round(), d.round()];
        new.model.clear();
        for s in &mut new.states {
            s.model.clear();
        }
        if building {
            let style = self.project.db.props.iter().find(|q| q.id != id && q.building.as_ref().is_some_and(|b| b.walls && !b.wall.is_empty())).and_then(|q| q.building.clone());
            let door = style.as_ref().and_then(|b| b.openings.iter().rev().find(|o| o.sill <= 0.0).cloned());
            let mut shape = BuildingShape { height: h.round(), ridge: Ridge::Auto, openings: Vec::new(), chimneys: Vec::new(), joins: Vec::new(), walls: true, ..style.unwrap_or_default() };
            if let Some(o) = door.filter(|o| o.size[0] + 8.0 <= w) {
                shape.openings.push(Opening { side: WallSide::South, at: (w / 2.0).round(), ..o });
            }
            new.building = Some(shape);
            new.block = 0.0;
        } else {
            new.building = None;
            new.block = h.round();
            new.solid = true;
        }
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(rustpg_engine::refactor::RefKind::Prop, id, value)?;
        self.begin(&format!("{name} from measurements"));
        Ok(format!("{name} is a {} of {} x {} pixels, {} high", if building { "building" } else { "box" }, new.hitbox[0], new.hitbox[1], h.round()))
    }

    /// The building prop `id` takes the look of the building `from`: its walls' height, its
    /// roof (kind, pitch, overhang), every picture (walls, roof, gables, base, boards) and the
    /// pictures of its doors, windows and chimneys (each like the other's last of its kind);
    /// its footprint, its ridge's way and where its openings are stay its own. One step.
    pub fn building_look(&mut self, id: &str, from: &str) -> Result<String, String> {
        let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
        let name = if p.name.is_empty() { id.to_string() } else { p.name.clone() };
        let Some(shape) = p.building.clone() else { return Err(format!("{name} is no building")) };
        if id == from {
            return Err(format!("{name} already looks like itself"));
        }
        let q = self.project.db.prop(from).ok_or_else(|| format!("there is no prop \"{from}\""))?;
        let other = if q.name.is_empty() { from.to_string() } else { q.name.clone() };
        let Some(look) = q.building.clone() else { return Err(format!("{other} is no building")) };
        let door = look.openings.iter().rev().find(|o| o.sill <= 0.0).cloned();
        let window = look.openings.iter().rev().find(|o| o.sill > 0.0).cloned();
        let mut b = BuildingShape { style: look.style.clone(), uneven: look.uneven, without: look.without.clone(), height: look.height, roof: look.roof, pitch: look.pitch, overhang: look.overhang, wall: look.wall.clone(), roof_picture: look.roof_picture.clone(), gable: look.gable.clone(), base: look.base.clone(), base_height: look.base_height, trim: look.trim.clone(), walls: look.walls, ..shape };
        for o in &mut b.openings {
            if let Some(like) = if o.sill <= 0.0 { &door } else { &window } {
                o.picture = like.picture.clone();
            }
        }
        if let Some(c) = look.chimneys.last() {
            for own in &mut b.chimneys {
                own.picture = c.picture.clone();
            }
        }
        let mut new = p.clone();
        new.building = Some(b);
        if &new == p {
            return Err(format!("{name} already looks like {other}"));
        }
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(rustpg_engine::refactor::RefKind::Prop, id, value)?;
        self.begin(&format!("Give {name} the look of {other}"));
        Ok(format!("{name} looks like {other} now (its footprint, ridge and openings' places are its own)"))
    }

    /// A chimney added to the building prop `id`: like the last one (its picture, size and how
    /// far it rises, and as far off the ridge), else one of 14 x 14 rising 14 pixels (what the
    /// 0.35 editor gave a new one) of the walls' picture, a little north (or west) of the ridge; along the ridge where
    /// the most room is. One step; the building is built again with it.
    pub fn building_chimney(&mut self, id: &str) -> Result<String, String> {
        let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
        let name = if p.name.is_empty() { id } else { p.name.as_str() };
        let Some(shape) = &p.building else { return Err(format!("{name} is no building")) };
        let [w, d] = p.hitbox;
        // The ridge's way: along x (east to west) or along y.
        let along_x = match shape.ridge {
            Ridge::EastWest => true,
            Ridge::NorthSouth => false,
            Ridge::Auto => w >= d,
        };
        let axis = |c: &Chimney| if along_x { (c.at[0], c.at[1], c.size[0]) } else { (c.at[1], c.at[0], c.size[1]) };
        let (length, across) = if along_x { (w, d) } else { (d, w) };
        let like = shape.chimneys.last().cloned();
        // (The first one is built of the walls' picture: without one it would be plain grey.)
        let (picture, size, rise, off) = like.as_ref().map_or_else(|| (shape.wall.clone(), [14.0, 14.0], 14.0, (across / 2.0 - 4.0).round()), |c| (c.picture.clone(), c.size, c.rise, axis(c).1));
        let width = if along_x { size[0] } else { size[1] };
        let taken = shape.chimneys.iter().map(|c| {
            let (at, _, len) = axis(c);
            (at - len / 2.0, at + len / 2.0)
        });
        let at = free_spot(taken.collect(), length, width);
        let point = if along_x { [at, off] } else { [off, at] };
        let label = format!("Add a chimney to {name}");
        let mut new = p.clone();
        if let Some(b) = &mut new.building {
            b.chimneys.push(Chimney { at: point, picture, size, rise });
        }
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(rustpg_engine::refactor::RefKind::Prop, id, value)?;
        self.begin(&label);
        Ok(format!("A chimney on the roof, {} pixels from the west and {} from the north", point[0], point[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_go_onto_the_wall_piece_clicked_and_turn_from_wall_to_wall() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-windows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let wall = PropDef { block: 48.0, hitbox: [32.0, 8.0], snap: 32, ..PropDef::fresh("wall") };
        let side = PropDef { block: 48.0, hitbox: [8.0, 32.0], snap: 8, ..PropDef::fresh("wall_side") };
        let window = PropDef { solid: false, hitbox: [40.0, 12.0], snap: 32, model: "window_3d".into(), ..PropDef::fresh("window") };
        assert!(hangs_on_wall(&window) && holds_windows(&wall) && holds_windows(&side) && !holds_windows(&window));
        ws.project.db.props.extend([wall, side, window]);
        ws.project.db.reindex();
        ws.history_frame(None);
        let map = ws.project.config.start_map.clone();
        ws.open_map(&map);
        // A room's north-west corner: the north wall's pieces on the bottom edge of row 1 (tiles
        // 2 and 3), the west wall's (north to south) on the east edge of column 1 (rows 2 and 3).
        {
            let doc = ws.doc.as_mut().unwrap();
            let (n, w) = (doc.map.decor_slot("wall"), doc.map.decor_slot("wall_side"));
            for x in [80, 112] {
                doc.map.decor.push(Decor { def: n, x, y: 64, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            }
            for y in [96, 128] {
                doc.map.decor.push(Decor { def: w, x: 60, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            }
        }
        let p = ws.project.db.prop("window").unwrap().clone();
        let at = |x: f32, y: f32| vec2(x * 32.0, y * 32.0);
        let spot = |ws: &Workspace, x: f32, y: f32, turn: u8| ws.wall_mount(&p, at(x, y), turn).map(|(f, t, _)| (f.x, f.y, t));
        // On a north piece's own tile, or the floor tile south of it: on its south face, in the
        // middle (feet on its foot), facing south.
        assert_eq!(spot(&ws, 3.5, 1.5, 0), Some((112.0, 64.0, 0)));
        assert_eq!(spot(&ws, 3.2, 2.8, 3), Some((112.0, 64.0, 0)));
        // On a west piece's tile, or the floor tile east of it: turned to face east, its back on
        // the piece's east face (feet 6 px west of it), its middle at the piece's middle.
        assert_eq!(spot(&ws, 1.5, 3.5, 0), Some((58.0, 132.0, 3)));
        assert_eq!(spot(&ws, 2.9, 3.1, 0), Some((58.0, 132.0, 3)));
        // The corner's floor tile has both: the turn picks.
        assert_eq!(spot(&ws, 2.5, 2.5, 0), Some((80.0, 64.0, 0)));
        assert_eq!(spot(&ws, 2.5, 2.5, 3), Some((58.0, 100.0, 3)));
        // Nowhere near a wall: none (placed on its own grid instead).
        assert_eq!(spot(&ws, 6.5, 6.5, 0), None);
        // Placed there and turned: from the north wall to the west wall of its corner and back,
        // one step each.
        let d = ws.place_scenery("window", at(2.5, 1.5), None, false, 0).unwrap();
        assert_eq!((d.x, d.y, d.turn()), (80, 64, 0));
        let d = ws.turn_scenery(d).unwrap();
        assert_eq!((d.x, d.y, d.turn()), (58, 100, 3));
        let d = ws.turn_scenery(d).unwrap();
        assert_eq!((d.x, d.y, d.turn()), (80, 64, 0));
        // In the middle of the north wall there is no west wall to go to: it turns where it is.
        let e = ws.place_scenery("window", at(3.5, 2.5), None, false, 0).unwrap();
        let e = ws.turn_scenery(e).unwrap();
        assert_eq!((e.x, e.y, e.turn()), (112, 64, 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A prop that hangs on walls (a sign, a torch) goes onto a house's south or east wall where
    /// it is clicked along it, turned to the face; a wall piece there goes first; a round house,
    /// a roof alone and a wall hidden by a house joined on hold nothing. Scenery, placed things
    /// (the Place tool, `map.place`) and the agents' `place_entity` all go there.
    #[test]
    fn wall_hung_props_go_onto_a_houses_south_and_east_walls() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-house-mount-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let house = PropDef { hitbox: [160.0, 128.0], building: Some(BuildingShape::default()), ..PropDef::fresh("cottage") };
        let tower = PropDef { hitbox: [96.0, 96.0], building: Some(BuildingShape { round: true, ..Default::default() }), ..PropDef::fresh("tower") };
        let roof = PropDef { hitbox: [96.0, 96.0], building: Some(BuildingShape { walls: false, ..Default::default() }), ..PropDef::fresh("roof") };
        let wall = PropDef { block: 48.0, hitbox: [32.0, 8.0], snap: 32, ..PropDef::fresh("wall") };
        let sign = PropDef { solid: false, hitbox: [32.0, 12.0], snap: 32, model: "sign_3d".into(), ..PropDef::fresh("sign") };
        let banner = PropDef { solid: false, hitbox: [48.0, 12.0], snap: 32, model: "banner_3d".into(), ..PropDef::fresh("banner") };
        // (A torch acts: it is a placed thing, not scenery.)
        let torch = PropDef { solid: false, interactive: true, hitbox: [32.0, 12.0], snap: 32, model: "torch_3d".into(), ..PropDef::fresh("torch") };
        assert!(is_house(&house) && hangs_on_wall(&sign) && hangs_on_wall(&banner) && hangs_on_wall(&torch));
        ws.project.db.props.extend([house, tower, roof, wall, sign, banner, torch]);
        ws.project.db.reindex();
        ws.history_frame(None);
        let map = ws.project.config.start_map.clone();
        ws.open_map(&map);
        // The cottage on tiles 2 to 6 across and 2 to 5 down: its south wall on y 192, its east
        // wall on x 224. The tower and the roof alone further south.
        let put = |ws: &mut Workspace, id: &str, x: i32, y: i32| {
            let doc = ws.doc.as_mut().unwrap();
            let def = doc.map.decor_slot(id);
            doc.map.decor.push(Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            doc.map.decor.len() - 1
        };
        let cottage = put(&mut ws, "cottage", 144, 192);
        put(&mut ws, "tower", 112, 416);
        put(&mut ws, "roof", 272, 416);
        let at = |x: f32, y: f32| vec2(x * 32.0, y * 32.0);
        let spot = |ws: &Workspace, id: &str, x: f32, y: f32, turn: u8| {
            let p = ws.project.db.prop(id).unwrap().clone();
            ws.wall_mount(&p, at(x, y), turn).map(|(f, t, i)| (f.x, f.y, t, i))
        };
        // The south wall: from the tile in front of it or the row inside it, where clicked along
        // it (the tile's middle), its back on the wall (feet on the wall's line), facing south.
        assert_eq!(spot(&ws, "sign", 4.5, 6.5, 0), Some((144.0, 192.0, 0, cottage)));
        assert_eq!(spot(&ws, "sign", 3.2, 5.5, 3), Some((112.0, 192.0, 0, cottage)));
        // The whole of a wider one stays on the wall: at its west end it moves in.
        assert_eq!(spot(&ws, "banner", 2.1, 6.5, 0), Some((88.0, 192.0, 0, cottage)));
        // The east wall: turned to face east, its back on the wall (feet 6 px west of it), where
        // clicked along it.
        assert_eq!(spot(&ws, "sign", 7.5, 3.5, 0), Some((218.0, 128.0, 3, cottage)));
        assert_eq!(spot(&ws, "sign", 6.5, 4.2, 0), Some((218.0, 160.0, 3, cottage)));
        // The corner's tile has both: the turn picks.
        assert_eq!(spot(&ws, "sign", 6.5, 5.5, 0), Some((208.0, 192.0, 0, cottage)));
        assert_eq!(spot(&ws, "sign", 6.5, 5.5, 3), Some((218.0, 192.0, 3, cottage)));
        // Not the north or west wall, not beyond the corner, not away from the house.
        for (x, y) in [(4.5, 1.5), (1.5, 4.5), (7.5, 6.5), (4.5, 8.5), (4.5, 3.5)] {
            assert_eq!(spot(&ws, "sign", x, y, 0), None, "{x}, {y}");
        }
        // Not on a round tower nor on a roof alone.
        for (x, y) in [(3.5, 13.5), (3.5, 12.5), (5.5, 11.5), (8.5, 13.5), (9.5, 12.5), (10.5, 11.5)] {
            assert_eq!(spot(&ws, "sign", x, y, 0), None, "{x}, {y}");
        }
        // Scenery put down there; one step, taken away by undo.
        let d = ws.place_scenery("sign", at(4.5, 6.5), None, false, 0).unwrap();
        assert_eq!((d.x, d.y, d.turn()), (144, 192, 0));
        ws.history_frame(None);
        let d = ws.place_scenery("sign", at(7.5, 3.5), None, false, 0).unwrap();
        assert_eq!((d.x, d.y, d.turn()), (218, 128, 3));
        ws.history_frame(None);
        let n = ws.doc.as_ref().unwrap().map.decor.len();
        ws.undo();
        assert_eq!(ws.doc.as_ref().unwrap().map.decor.len(), n - 1);
        // Turned at the corner: from the south wall to the east wall and back.
        let c = ws.place_scenery("sign", at(6.5, 6.5), None, false, 0).unwrap();
        assert_eq!((c.x, c.y, c.turn()), (208, 192, 0));
        let c = ws.turn_scenery(c).unwrap();
        assert_eq!((c.x, c.y, c.turn()), (218, 192, 3));
        let c = ws.turn_scenery(c).unwrap();
        assert_eq!((c.x, c.y, c.turn()), (208, 192, 0));
        // A torch (a placed thing) on the east wall, facing east: by the Place tool and by `map.place`.
        let uid = ws.place_entity_at(EntityKind::Prop, "torch", at(7.5, 4.5), false, 0).unwrap();
        let e = ws.doc.as_ref().unwrap().map.entity(uid).unwrap().clone();
        assert_eq!((e.x, e.y, e.facing), (218.0, 160.0, Facing::Right));
        ws.run_line("map.place prop torch 4 6").unwrap();
        let e = ws.doc.as_ref().unwrap().map.entities.last().unwrap().clone();
        assert_eq!((e.x, e.y, e.facing), (144.0, 192.0, Facing::Down));
        // Free (Shift): where the pointer is, as before.
        let uid = ws.place_entity_at(EntityKind::Prop, "torch", at(7.5, 4.5), true, 0).unwrap();
        assert_eq!(ws.doc.as_ref().unwrap().map.entity(uid).map(|e| (e.x, e.y)), Some((240.0, 144.0)));
        // A wall piece in front of the south wall goes first.
        put(&mut ws, "wall", 144, 224);
        assert_eq!(spot(&ws, "sign", 4.5, 6.5, 0).map(|s| (s.0, s.1, s.2)), Some((144.0, 224.0, 0)));
        // A house joined on at the east wall hides it: nothing goes there.
        put(&mut ws, "cottage", 304, 192);
        assert_eq!(spot(&ws, "sign", 6.5, 3.5, 0), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `map.house … round` builds a round house (a tower) in the ellipse of the rectangle, its
    /// door to the south and windows round it, never a wing of the house it touches; `map.room …
    /// round` paints the floor in the ellipse and stands a round room on it (the wall's look and
    /// height, a doorway to the south). Clicks put doors, windows and doorways in by angle and
    /// take them out; each is one step.
    #[test]
    fn round_houses_and_rooms_are_built_by_commands_and_opened_by_angle() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-round-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let openings = vec![
            Opening { side: WallSide::South, at: 80.0, size: [28.0, 44.0], sill: 0.0, picture: TextureRef { texture: "door".into(), ..Default::default() }, angle: 0.0, depth: 0.0 },
            Opening { side: WallSide::South, at: 32.0, size: [24.0, 24.0], sill: 20.0, picture: TextureRef { texture: "window".into(), ..Default::default() }, angle: 0.0, depth: 0.0 },
        ];
        let look = PropDef { hitbox: [160.0, 128.0], building: Some(BuildingShape { height: 64.0, openings, ..Default::default() }), ..PropDef::fresh("cottage") };
        let wall = PropDef { block: 48.0, hitbox: [32.0, 32.0], snap: 32, texture: TextureRef { texture: "block_stone".into(), ..Default::default() }, ..PropDef::fresh("stone_wall") };
        ws.project.db.props.extend([look, wall]);
        ws.project.db.reindex();
        ws.history_frame(None);
        let map = ws.project.config.start_map.clone();
        ws.open_map(&map);
        let ts = 32.0;
        let decor_of = |ws: &Workspace, id: &str| ws.doc.as_ref().unwrap().map.decor.iter().copied().find(|d| ws.doc.as_ref().unwrap().map.decor_defs[d.def as usize] == id);

        // A box house, and a round one touching its east wall: not its wing.
        ws.run_line("map.house 2 2 5 4 cottage").unwrap();
        let said = ws.run_line("map.house 7 2 4 4 cottage round").unwrap();
        assert!(said.contains("round house 'cottage_built_2'"), "{said}");
        let tower = ws.project.db.prop("cottage_built_2").unwrap().clone();
        let b = tower.building.clone().unwrap();
        assert!(b.round && b.walls && b.room_wall == 0.0 && b.roof == RoofKind::Cone && b.joins.is_empty() && b.chimneys.is_empty());
        assert_eq!(tower.hitbox, [128.0, 128.0]);
        assert!(ws.project.db.prop("cottage_built_1").unwrap().building.as_ref().unwrap().joins.is_empty(), "the box house is no wing of it");
        let doors: Vec<&Opening> = b.openings.iter().filter(|o| o.sill <= 0.0).collect();
        assert!(doors.len() == 1 && doors[0].angle == 0.0 && doors[0].picture.texture == "door");
        let windows: Vec<f32> = b.openings.iter().filter(|o| o.sill > 0.0).map(|o| o.angle).collect();
        assert!(windows.len() >= 2 && windows.iter().all(|&a| angle_apart(a, 0.0) > 20.0), "{windows:?}");
        assert_eq!(decor_of(&ws, "cottage_built_2").map(|d| (d.x, d.y)), Some((288, 192)));
        // Its roof's kind by word; two storeys higher.
        ws.run_line("map.house 2 10 3 3 cottage 2 round dome").unwrap();
        let domed = ws.project.db.prop("cottage_built_3").unwrap().building.clone().unwrap();
        assert!(domed.roof == RoofKind::Dome && domed.height == 64.0 + STOREY);
        assert!(ws.run_line("map.house 8 10 3 3 cottage dome").unwrap_err().contains("round"));
        assert!(ws.run_line("map.house 8 10 3 3 cottage storeys").is_err());

        // A window on the tower's east wall, 20 px up: by the angle there (90 degrees).
        let (mid, r) = (vec2(288.0, 128.0), 64.0);
        let on_wall = |p: Vec2, z: f32| p - vec2(z, z) * LIFT;
        let g = on_wall(mid + vec2(r - 0.5, 0.0), 30.0);
        let said = ws.put_opening(g, Put::Window, "").unwrap();
        let b = ws.project.db.prop("cottage_built_2").unwrap().building.clone().unwrap();
        let east = b.openings.iter().find(|o| o.sill > 0.0 && angle_apart(o.angle, 90.0) < 3.0);
        assert!(east.is_some(), "{said}: {:?}", b.openings);
        assert!(ws.put_opening(g, Put::Gap, "").unwrap_err().contains("doors and windows"));
        let n = b.openings.len();
        ws.history_frame(None);
        ws.take_opening(g, "").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.project.db.prop("cottage_built_2").unwrap().building.as_ref().unwrap().openings.len(), n - 1);
        ws.undo();
        ws.history_frame(None);
        assert!(ws.project.db.prop("cottage_built_2").unwrap().building.as_ref().unwrap().openings.iter().any(|o| o.sill > 0.0 && angle_apart(o.angle, 90.0) < 3.0), "undone: the window is back");
        assert_eq!(ws.project.db.prop("cottage_built_2").unwrap().building.as_ref().unwrap().openings.len(), n);

        // A round room of 5 x 5 tiles: the floor in the ellipse (its corner tiles keep the ground),
        // the ring in the wall's look and height, a doorway to the south a tile's middle wide.
        let said = ws.run_line("map.room 12 6 5 5 stone_wall stone_floor round").unwrap();
        assert!(said.contains("round room of 5x5 tiles ('round_room_1'"), "{said}");
        let room = ws.project.db.prop("round_room_1").unwrap().clone();
        let rb = room.building.clone().unwrap();
        assert!(rb.is_room() && rb.room_wall == rustpg_engine::building::ROOM_WALL && rb.height == 48.0 && rb.wall.texture == "block_stone");
        assert_eq!(room.hitbox, [160.0, 160.0]);
        assert_eq!(rb.openings.iter().map(|o| (o.angle, o.sill, o.size)).collect::<Vec<_>>(), vec![(0.0, 0.0, [48.0, 40.0])]);
        let cell = |ws: &Workspace, tx: f32, ty: f32| ws.doc.as_ref().unwrap().map.ground.get((tx * 4.0) as i32, (ty * 4.0) as i32);
        let floor = ws.doc.as_ref().unwrap().map.materials.iter().position(|m| m == "stone_floor").unwrap() as u8 + 1;
        assert_eq!(cell(&ws, 14.5, 8.5), floor);
        assert_eq!(cell(&ws, 12.1, 6.1), 0, "the corner keeps its ground");
        // The doorway's tile and the one in front of it outside are floored whole (the ellipse stops
        // short of them: on a map of solid darkness the hero could not walk out), no further.
        assert_eq!((cell(&ws, 14.1, 10.9), cell(&ws, 14.9, 11.1), cell(&ws, 14.5, 11.9)), (floor, floor, floor));
        assert_eq!(cell(&ws, 14.5, 12.5), 0, "two tiles out is the ground it was");
        assert_eq!(decor_of(&ws, "round_room_1").map(|d| (d.x, d.y)), Some((464, 352)));
        // A second room as big in that look shows the same prop; one of 4 x 4 tiles has its
        // doorway's middle on a tile's edge: wider.
        ws.run_line("map.room 20 6 5 5 stone_wall - round").unwrap();
        assert!(ws.project.db.prop("round_room_2").is_none());
        ws.run_line("map.room 26 6 4 4 stone_wall - round").unwrap();
        assert_eq!(ws.project.db.prop("round_room_2").unwrap().building.as_ref().unwrap().openings[0].size, [64.0, 40.0]);
        assert!(ws.run_line("map.room 2 20 5 5 stone_wall - round roof cottage").unwrap_err().contains("no roof"));
        assert!(ws.run_line("map.room 2 20 2 2 stone_wall - round").unwrap_err().contains("3 x 3"));

        // A doorway into the room's west wall, clicked on its inner face (seen over the near
        // wall from the view's side), and a window on its north wall.
        let (mid, r) = (vec2(14.5 * ts, 8.5 * ts), 80.0 - 16.0);
        let west = on_wall(mid - vec2(r - 0.5, 0.0), 20.0);
        assert!(ws.put_opening(west, Put::Gap, "").unwrap().contains("doorway"));
        let north = on_wall(mid - vec2(0.0, r - 0.5), 30.0);
        ws.put_opening(north, Put::Window, "").unwrap();
        // (The rooms shared the prop: the clicked one got its own copy.)
        let own = {
            let doc = ws.doc.as_ref().unwrap();
            doc.map.decor.iter().find(|d| (d.x, d.y) == (464, 352)).map(|d| doc.map.decor_defs[d.def as usize].clone()).unwrap()
        };
        assert_eq!(own, "round_room_1_built_1");
        assert_eq!(ws.project.db.prop("round_room_1").unwrap().building.as_ref().unwrap().openings.len(), 1);
        let rb = ws.project.db.prop(&own).unwrap().building.clone().unwrap();
        let mut got: Vec<(f32, bool)> = rb.openings.iter().map(|o| (o.angle, o.sill > 0.0)).collect();
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(angle_apart(got[1].0, 180.0) < 3.0 && got[1].1 && angle_apart(got[2].0, 270.0) < 3.0 && !got[2].1, "{got:?}");

        // The workshop's way: by angle, or where the most room is (a door to the south when
        // free; else on the side the view shows).
        ws.building_opening_angle("round_room_1", false, Some(400.0)).unwrap();
        assert!(ws.project.db.prop("round_room_1").unwrap().building.as_ref().unwrap().openings.iter().any(|o| o.angle == 40.0));
        let said = ws.building_opening("cottage_built_2", true).unwrap();
        assert!(said.contains("degrees"), "{said}");
        let b = ws.project.db.prop("cottage_built_2").unwrap().building.clone().unwrap();
        let second = b.openings.iter().filter(|o| o.sill <= 0.0).nth(1).unwrap();
        assert!(angle_apart(second.angle, 0.0) > 20.0 && (angle_apart(second.angle, 45.0) <= 90.0), "{} {:?}", second.angle, b.openings.iter().map(|o| (o.angle, o.size[0])).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn walls_run_along_tile_edges_and_turn_north_to_south() {
        let wall = PropDef { block: 48.0, hitbox: [32.0, 8.0], ..PropDef::fresh("wall") };
        let mut map = Map::new("m", 10, 10);
        // East to west along the edge at y = 64 (dragged a little off it): three pieces on it.
        let a = wall_run(&mut map, &wall, vec2(30.0, 70.0), vec2(130.0, 60.0), false, 32.0);
        assert_eq!(a.len(), 3);
        assert!(a.iter().all(|d| d.y == 64 && d.turn() == 0));
        // North to south along x = 32: turned, west of the edge.
        let b = wall_run(&mut map, &wall, vec2(30.0, 64.0), vec2(34.0, 160.0), false, 32.0);
        assert_eq!(b.len(), 3);
        assert!(b.iter().all(|d| d.x == 28 && d.turn() == 1));
        // Again: nothing new.
        assert!(wall_run(&mut map, &wall, vec2(30.0, 70.0), vec2(130.0, 60.0), false, 32.0).is_empty());
    }

    #[test]
    fn a_painted_wall_goes_round_corners() {
        assert_eq!(path_runs((1, 1), (4, 3)), vec![((1, 1), (4, 1)), ((4, 1), (4, 3))]);
        assert_eq!(path_runs((1, 1), (2, 5)), vec![((1, 1), (1, 5)), ((1, 5), (2, 5))]);
        assert_eq!(path_runs((1, 1), (1, 3)), vec![((1, 1), (1, 3))]);
        assert!(path_runs((2, 2), (2, 2)).is_empty());
        let wall = PropDef { block: 48.0, hitbox: [32.0, 8.0], snap: 32, ..PropDef::fresh("wall") };
        assert!(is_wall(&wall) && !is_wall(&PropDef { door: true, ..wall.clone() }));
        // A thin wall paints from corner to corner; a thick one from tile to tile.
        assert_eq!(wall_point(&wall, vec2(70.0, 50.0), 32.0), (2, 2));
        let block = PropDef { hitbox: [32.0, 32.0], ..wall.clone() };
        assert_eq!(wall_point(&block, vec2(70.0, 50.0), 32.0), (2, 1));
        // An L painted in one drag: three along the north edge, two down the east one.
        let mut map = Map::new("m", 10, 10);
        let mut n = 0;
        for (s, e) in path_runs((1, 1), (4, 3)) {
            n += wall_run(&mut map, &wall, point_px(&wall, s, 32.0), point_px(&wall, e, 32.0), false, 32.0).len();
        }
        assert_eq!(n, 5);
        assert_eq!(map.decor.iter().filter(|d| d.turn() == 1).count(), 2);
    }

    #[test]
    fn a_chimney_is_added_like_the_last_where_the_ridge_has_room() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-chimney-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.props.push(PropDef { name: "Cottage".into(), hitbox: [160.0, 128.0], building: Some(BuildingShape::default()), ..PropDef::fresh("cottage") });
        ws.project.db.reindex();
        ws.history_frame(None);
        let chimneys = |ws: &Workspace| ws.project.db.prop("cottage").unwrap().building.clone().unwrap().chimneys;
        // None yet: 14 x 14, rising 14, in the middle of the ridge (east to west: the longer side).
        ws.building_chimney("cottage").unwrap();
        ws.history_frame(None);
        let c = chimneys(&ws)[0].clone();
        assert_eq!((c.at, c.picture.is_empty(), c.size, c.rise), ([80.0, 60.0], true, [14.0, 14.0], 14.0));
        // One with a picture of its own: the next is like it, where the ridge has the most room.
        let mut value = ws.def_value(rustpg_engine::refactor::RefKind::Prop, "cottage").unwrap();
        value["building"]["chimneys"][0] = serde_json::json!({"at": [140.0, 70.0], "picture": {"texture": "walls", "frame": 25}, "size": [12.0, 16.0], "rise": 20.0});
        ws.set_def_value(rustpg_engine::refactor::RefKind::Prop, "cottage", value).unwrap();
        ws.history_frame(None);
        ws.building_chimney("cottage").unwrap();
        ws.history_frame(None);
        let c = chimneys(&ws)[1].clone();
        assert_eq!((c.at, c.picture.texture.as_str(), c.picture.frame, c.size, c.rise), ([67.0, 70.0], "walls", 25, [12.0, 16.0], 20.0));
        assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Add a chimney to Cottage"));
        // A ridge north to south: along y.
        let mut value = ws.def_value(rustpg_engine::refactor::RefKind::Prop, "cottage").unwrap();
        value["building"]["ridge"] = serde_json::json!("NorthSouth");
        value["building"]["chimneys"] = serde_json::json!([]);
        ws.set_def_value(rustpg_engine::refactor::RefKind::Prop, "cottage", value).unwrap();
        ws.history_frame(None);
        ws.building_chimney("cottage").unwrap();
        assert_eq!(chimneys(&ws)[0].at, [76.0, 64.0]);
        ws.history_frame(None);
        ws.undo();
        assert!(chimneys(&ws).is_empty(), "one step");
        // The first chimney of a building with a wall picture is built of it (never plain grey).
        let mut value = ws.def_value(rustpg_engine::refactor::RefKind::Prop, "cottage").unwrap();
        value["building"]["wall"] = serde_json::json!({"texture": "walls", "frame": 3});
        ws.set_def_value(rustpg_engine::refactor::RefKind::Prop, "cottage", value).unwrap();
        ws.history_frame(None);
        ws.building_chimney("cottage").unwrap();
        let c = chimneys(&ws)[0].clone();
        assert_eq!((c.picture.texture.as_str(), c.picture.frame, c.size), ("walls", 3, [14.0, 14.0]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_buildings_door_and_window_are_added_and_its_ridge_turned_one_step_each() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-openings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let door = Opening { side: WallSide::South, at: 80.0, picture: TextureRef { texture: "openings".into(), frame: 2, w: 1, h: 1 }, size: [28.0, 44.0], sill: 0.0, ..Default::default() };
        let shape = BuildingShape { openings: vec![door.clone()], ..Default::default() };
        ws.project.db.props.push(PropDef { name: "Cottage".into(), hitbox: [160.0, 128.0], building: Some(shape), ..PropDef::fresh("cottage") });
        ws.project.db.props.push(PropDef { name: "Barrel".into(), ..PropDef::fresh("barrel") });
        ws.project.db.reindex();
        ws.history_frame(None);
        let shape = |ws: &Workspace| ws.project.db.prop("cottage").unwrap().building.clone().unwrap();
        assert_eq!(building_line(ws.project.db.prop("cottage").unwrap()).as_deref(), Some("Gable:160x128:1/0/0"));
        // A window: none to be like, so 24 x 24, 20 up (its top level with a door's), where the walls the game shows have the
        // most room: the empty east wall (128 pixels free; the front has 66 beside its door).
        ws.building_opening("cottage", false).unwrap();
        ws.history_frame(None);
        let w = shape(&ws).openings[1].clone();
        assert_eq!((w.side, w.at, w.size, w.sill, w.picture.texture.as_str()), (WallSide::East, 64.0, [24.0, 24.0], 20.0, ""));
        // A door like the one it has: its picture and size, on the front while it fits there.
        ws.building_opening("cottage", true).unwrap();
        ws.history_frame(None);
        let d = shape(&ws).openings[2].clone();
        assert_eq!((d.side, d.at, d.size, d.sill, d.picture.clone()), (WallSide::South, 33.0, door.size, 0.0, door.picture.clone()));
        // A front already full of windows and a door (the red cottage's): the next window goes
        // where most room is, the east wall beside its one window, not between two on the front.
        let at = |side, at: f32, w: f32| Opening { side, at, picture: TextureRef::default(), size: [w, 24.0], sill: 36.0, ..Default::default() };
        let red = [at(WallSide::South, 112.0, 28.0), at(WallSide::South, 48.0, 24.0), at(WallSide::South, 176.0, 24.0), at(WallSide::East, 80.0, 24.0)];
        assert_eq!(opening_place(&red, [224.0, 160.0], 24.0, false), (WallSide::East, 34.0));
        // A tie: the front.
        assert_eq!(opening_place(&[], [128.0, 128.0], 24.0, false), (WallSide::South, 64.0));
        assert_eq!(building_line(ws.project.db.prop("cottage").unwrap()).as_deref(), Some("Gable:160x128:2/1/0"));
        // The ridge turned by number, as the form does: a step of its own.
        let mut value = ws.def_value(rustpg_engine::refactor::RefKind::Prop, "cottage").unwrap();
        value["building"]["ridge"] = serde_json::json!("NorthSouth");
        ws.set_def_value(rustpg_engine::refactor::RefKind::Prop, "cottage", value).unwrap();
        ws.history_frame(None);
        assert_eq!(shape(&ws).ridge, Ridge::NorthSouth);
        let labels: Vec<&str> = ws.timeline.done.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels[..2], ["Add a window to Cottage", "Add a door to Cottage"]);
        assert_eq!(labels.len(), 3);
        // Undone one by one.
        ws.undo();
        assert_eq!(shape(&ws).ridge, Ridge::Auto);
        ws.undo();
        assert_eq!(shape(&ws).openings.len(), 2);
        ws.undo();
        assert_eq!(shape(&ws).openings, vec![door]);
        // What is no building, and what isn't there, say so.
        assert_eq!(ws.building_opening("barrel", true).unwrap_err(), "Barrel is no building");
        assert_eq!(ws.building_chimney("barrel").unwrap_err(), "Barrel is no building");
        assert!(ws.building_opening("nothing", true).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_opening_is_put_where_clicked_and_a_buildings_look_is_copied() {
        let dir = std::env::temp_dir().join(format!("rustpg-build-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // (As the files have them: one cell.)
        let pic = |sheet: &str, frame: u32| TextureRef { texture: sheet.into(), frame, w: 1, h: 1 };
        let door = Opening { side: WallSide::South, at: 40.0, picture: pic("doors", 1), size: [26.0, 40.0], sill: 0.0, ..Default::default() };
        let window = Opening { side: WallSide::South, at: 100.0, picture: pic("windows", 2), size: [20.0, 20.0], sill: 30.0, ..Default::default() };
        let stone = BuildingShape { height: 80.0, roof: RoofKind::Hip, pitch: 1.0, overhang: 10.0, wall: pic("walls", 7), roof_picture: pic("roofs", 3), openings: vec![door.clone(), window], chimneys: vec![Chimney { at: [10.0, 10.0], picture: pic("walls", 9), size: [12.0, 12.0], rise: 14.0 }], ..BuildingShape::default() };
        let plain = BuildingShape { ridge: Ridge::NorthSouth, openings: vec![Opening { picture: TextureRef::default(), sill: 24.0, ..door.clone() }], ..BuildingShape::default() };
        ws.project.db.props.push(PropDef { name: "Hut".into(), hitbox: [96.0, 128.0], building: Some(plain), ..PropDef::fresh("hut") });
        ws.project.db.props.push(PropDef { name: "Stone house".into(), hitbox: [160.0, 128.0], building: Some(stone), ..PropDef::fresh("stone") });
        ws.project.db.props.push(PropDef { name: "Barrel".into(), ..PropDef::fresh("barrel") });
        ws.project.db.reindex();
        ws.history_frame(None);
        let shape = |ws: &Workspace| ws.project.db.prop("hut").unwrap().building.clone().unwrap();
        // A door clicked into the east wall near its north end (none to be like: the default
        // size): kept inside the wall.
        assert_eq!(ws.building_opening_at("hut", true, Some((WallSide::East, 4.0))).unwrap(), "A door on the east wall, 14 pixels from its north end");
        ws.history_frame(None);
        let d = shape(&ws).openings[1].clone();
        assert_eq!((d.side, d.at, d.size, d.sill), (WallSide::East, 14.0, DOOR_SIZE, 0.0));
        // The look of the stone house: its height, roof and pictures; the hut's ridge, footprint
        // and the places of its openings stay; its window takes the other's window picture.
        assert_eq!(ws.building_look("hut", "stone").unwrap(), "Hut looks like Stone house now (its footprint, ridge and openings' places are its own)");
        ws.history_frame(None);
        let b = shape(&ws);
        assert_eq!((b.height, b.roof, b.pitch, b.overhang, b.ridge, b.wall.frame, b.roof_picture.texture.as_str()), (80.0, RoofKind::Hip, 1.0, 10.0, Ridge::NorthSouth, 7, "roofs"));
        assert_eq!((b.openings[0].picture.texture.as_str(), b.openings[0].at, b.openings[1].picture.texture.as_str(), b.openings[1].side), ("windows", 40.0, "doors", WallSide::East));
        assert_eq!(ws.project.db.prop("hut").unwrap().hitbox, [96.0, 128.0]);
        assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Give Hut the look of Stone house"));
        assert_eq!(ws.building_look("hut", "stone").unwrap_err(), "Hut already looks like Stone house");
        assert_eq!(ws.building_look("hut", "barrel").unwrap_err(), "Barrel is no building");
        ws.undo();
        assert_eq!(shape(&ws).roof, RoofKind::Gable);
        ws.undo();
        assert_eq!(shape(&ws).openings.len(), 1);
        // A barrel started again from measurements: a building in the look of the first one with
        // pictured walls (the stone house), its door in the middle of the front; then a box.
        assert_eq!(ws.prop_from_measures("barrel", true, [128.0, 96.0, 70.0]).unwrap(), "Barrel is a building of 128 x 96 pixels, 70 high");
        ws.history_frame(None);
        let p = ws.project.db.prop("barrel").unwrap().clone();
        let b = p.building.clone().unwrap();
        assert_eq!((p.hitbox, b.height, b.roof, b.wall.frame, b.openings.len(), b.openings[0].at, b.openings[0].side, b.chimneys.len()), ([128.0, 96.0], 70.0, RoofKind::Hip, 7, 1, 64.0, WallSide::South, 0));
        assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Barrel from measurements"));
        ws.prop_from_measures("barrel", false, [32.0, 32.0, 40.0]).unwrap();
        ws.history_frame(None);
        let p = ws.project.db.prop("barrel").unwrap();
        assert!(p.building.is_none() && p.block == 40.0 && p.solid && p.hitbox == [32.0, 32.0]);
        assert!(ws.prop_from_measures("barrel", false, [2.0, 32.0, 40.0]).is_err());
        ws.undo();
        ws.undo();
        assert!(ws.project.db.prop("barrel").unwrap().building.is_none() && ws.project.db.prop("barrel").unwrap().block == 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_house_gets_a_door_in_its_front_and_windows() {
        let door = Opening { side: WallSide::West, at: 5.0, picture: Default::default(), size: [26.0, 40.0], sill: 0.0, ..Default::default() };
        let win = Opening { sill: 30.0, size: [20.0, 20.0], ..door.clone() };
        let style = BuildingShape { openings: vec![door, win], ..Default::default() };
        let s = house_shape(&style, 256.0, 128.0, 1, &[]);
        let d: Vec<&Opening> = s.openings.iter().filter(|o| o.sill <= 0.0).collect();
        assert_eq!((d.len(), d[0].side, d[0].at), (1, WallSide::South, 128.0));
        assert!(s.openings.iter().filter(|o| o.sill > 0.0 && o.side == WallSide::South).all(|o| (o.at - 128.0).abs() > 28.0));
        assert!(s.openings.iter().any(|o| o.side == WallSide::East));
        // Two storeys: taller, windows upstairs too; joined on the south: the door goes east.
        let two = house_shape(&style, 256.0, 128.0, 2, &[WallSide::South]);
        assert_eq!(two.height, style.height + STOREY);
        assert!(two.openings.iter().any(|o| o.sill > STOREY));
        assert!(two.openings.iter().all(|o| o.side != WallSide::South));
        assert!(two.openings.iter().any(|o| o.sill <= 0.0 && o.side == WallSide::East));
    }

    #[test]
    fn houses_side_by_side_touch() {
        let a = Rect::new(0.0, 0.0, 128.0, 96.0);
        assert_eq!(touching(a, Rect::new(64.0, 96.0, 64.0, 96.0), 32.0), Some(WallSide::South));
        assert_eq!(touching(a, Rect::new(128.0, 32.0, 64.0, 64.0), 32.0), Some(WallSide::East));
        assert_eq!(touching(a, Rect::new(160.0, 0.0, 64.0, 64.0), 32.0), None);
        // Corners alone don't count.
        assert_eq!(touching(a, Rect::new(128.0, 96.0, 64.0, 64.0), 32.0), None);
    }

    #[test]
    fn hand_drawn_roofs_are_cut_into_rectangles() {
        let cells = |v: &[(i32, i32, i32, i32)]| -> std::collections::BTreeSet<(i32, i32)> { v.iter().flat_map(|&(x, y, w, h)| (y..y + h).flat_map(move |ty| (x..x + w).map(move |tx| (tx, ty)))).collect() };
        // An L: a 6 x 3 hall and a 3 x 3 wing below its east end.
        let l = cells(&[(0, 0, 6, 3), (3, 3, 3, 3)]);
        let rects = cut_into_rects(&l);
        assert_eq!(rects.len(), 2, "{rects:?}");
        assert_eq!(rects.iter().map(|r| r.2 * r.3).sum::<i32>(), 27);
        assert_eq!(rects[0], (0, 0, 6, 3));
        // A plain rectangle stays one; a cross is three.
        assert_eq!(cut_into_rects(&cells(&[(2, 2, 4, 3)])), vec![(2, 2, 4, 3)]);
        assert_eq!(cut_into_rects(&cells(&[(0, 2, 7, 3), (2, 0, 3, 2), (2, 5, 3, 2)])).len(), 3);
    }

    #[test]
    fn a_house_dragged_out_of_another_one_starts_at_its_wall() {
        let m = Rect::new(0.0, 0.0, 224.0, 160.0);
        assert_eq!(cut_against(Rect::new(96.0, 128.0, 128.0, 192.0), m), Rect::new(96.0, 160.0, 128.0, 160.0));
        assert_eq!(cut_against(Rect::new(192.0, 32.0, 128.0, 96.0), m), Rect::new(224.0, 32.0, 96.0, 96.0));
        // Apart, or all inside: unchanged.
        assert_eq!(cut_against(Rect::new(300.0, 0.0, 64.0, 64.0), m), Rect::new(300.0, 0.0, 64.0, 64.0));
        assert_eq!(cut_against(Rect::new(32.0, 32.0, 64.0, 64.0), m), Rect::new(32.0, 32.0, 64.0, 64.0));
    }

    #[test]
    fn the_line_of_sight_meets_the_nearest_face() {
        let r = Rect::new(0.0, 0.0, 64.0, 32.0);
        // Straight onto the top.
        assert_eq!(sight_hit(vec2(32.0 - 40.0 * LIFT, 16.0 - 40.0 * LIFT), r, 40.0).map(|h| h.1), Some(0));
        // Low on the south face: the ground point lies a little north-west of the wall's foot.
        let (z, face) = sight_hit(vec2(30.0 - 10.0 * LIFT, 32.0 - 10.0 * LIFT), r, 40.0).unwrap();
        assert!(face == 1 && (z - 10.0).abs() < 1e-3, "{z} {face}");
        // The east face.
        let (_, face) = sight_hit(vec2(64.0 - 5.0 * LIFT, 10.0 - 5.0 * LIFT), r, 40.0).unwrap();
        assert_eq!(face, 2);
        assert!(sight_hit(vec2(200.0, 200.0), r, 40.0).is_none());
    }

    #[test]
    fn built_ids_dont_pile_up_endings() {
        let db = Database { props: vec![PropDef::fresh("house_built_1")], ..Default::default() };
        assert_eq!(new_id(&db, "house", "built", &[]), "house_built_2");
        assert_eq!(new_id(&db, "house_built_1", "built", &[]), "house_built_2");
        assert_eq!(new_id(&db, "house", "built", &["house_built_2"]), "house_built_3");
        assert_eq!(new_id(&db, "house", "roof", &[]), "house_roof_1");
    }
}
