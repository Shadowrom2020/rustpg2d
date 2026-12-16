//! Maps drawn in ink on parchment (the UI skin's map look, [`crate::skin::MapLook`]): what the
//! drawing needs from a map, worked out without a graphics device (`runtime/parchment.rs` draws
//! it). The ground's cells become soft masks per kind ([`masks`]: one texel per cell or fewer,
//! blurred so shores and roads curve as painted, with the depth into water and into void for the
//! lines that follow a shore and the hatching along a wall); the props become symbols
//! ([`things`]: by `PropDef::map_symbol`, trees thinned where they stand dense); names go where
//! they don't cover each other ([`place_labels`]); a minimap shows a small map whole
//! ([`minimap_view`]).

use std::collections::HashMap;

use gfx::prelude::{vec2, Vec2};

use crate::defs::{Database, MapSymbol};
use crate::ground::{MapKind, CELLS};
use crate::map::Map;

/// Tiles of margin around a band's masks: the depths and the blur look this far.
pub const MARGIN: u32 = 4;
/// Depths are stored as tiles × this (4 tiles = 252).
pub const DEPTH_SCALE: f32 = 63.0;

/// Texels of the masks per tile for a picture of `ppt` pixels per tile: as fine as the ground's
/// cells for a large picture, coarser for a small one (a minimap, a big map seen whole).
pub fn texels_per_tile(ppt: f32) -> u32 {
    if ppt >= 12.0 {
        CELLS
    } else if ppt >= 5.0 {
        2
    } else {
        1
    }
}

/// The ground's kinds as masks for a band of tile rows, `k` texels per tile, with [`MARGIN`]
/// tiles more on every side (the map's edge rows and columns repeated there, so the edge of the
/// map is no shore). Three RGBA pictures, each channel 0..255 how much of a kind is there:
/// `a` = water (bridges included: the water runs on under them), way (roads, paving and
/// bridges: one outline round all), paving, field; `b` = floor, rug, sand, rock; `c` = void,
/// bridge, the depth into the water (bridges included) and the depth into the void (tiles ×
/// [`DEPTH_SCALE`]).
#[derive(Clone, Debug)]
pub struct Masks {
    /// Size in texels.
    pub w: u32,
    pub h: u32,
    pub k: u32,
    /// The tile (x, y) of the masks' top-left corner (negative: the margin).
    pub origin: (i32, i32),
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    pub c: Vec<u8>,
}

/// The kind of each of a map's material slots (index = cell value; 0 = no ground: plain).
pub fn slot_kinds(map: &Map, db: &Database) -> Vec<MapKind> {
    std::iter::once(MapKind::Plain).chain(map.materials.iter().map(|id| db.material(id).map_or(MapKind::Plain, |m| m.map_kind()))).collect()
}

/// Which mask channels a kind fills: (picture, channel) pairs.
fn channels(kind: MapKind) -> &'static [(usize, usize)] {
    match kind {
        MapKind::Water => &[(0, 0)],
        MapKind::Road => &[(0, 1)],
        MapKind::Paving => &[(0, 1), (0, 2)],
        MapKind::Field => &[(0, 3)],
        MapKind::Floor => &[(1, 0)],
        MapKind::Rug => &[(1, 1)],
        MapKind::Sand => &[(1, 2)],
        MapKind::Rock => &[(1, 3)],
        MapKind::Void => &[(2, 0)],
        MapKind::Bridge => &[(0, 0), (0, 1), (2, 1)],
        MapKind::Auto | MapKind::Plain => &[],
    }
}

/// The masks of tile rows `rows` (a band) of `map`: see [`Masks`].
pub fn masks(map: &Map, kinds: &[MapKind], rows: std::ops::Range<u32>, k: u32) -> Masks {
    let k = k.max(1);
    let (mw, mh) = (map.width.max(1) as i32, map.height.max(1) as i32);
    let m = MARGIN as i32;
    let origin = (-m, rows.start as i32 - m);
    let w = ((mw + 2 * m) * k as i32) as usize;
    let h = (((rows.end.max(rows.start + 1) - rows.start) as i32 + 2 * m) * k as i32) as usize;
    // The kind under each texel's middle (outside the map: the nearest cell inside).
    let cells = CELLS as f32;
    let mut kind = vec![MapKind::Plain; w * h];
    let col: Vec<i32> = (0..w).map(|i| (((i as f32 + 0.5) / k as f32 + origin.0 as f32) * cells).floor().clamp(0.0, (mw * CELLS as i32 - 1) as f32) as i32).collect();
    for j in 0..h {
        let cy = (((j as f32 + 0.5) / k as f32 + origin.1 as f32) * cells).floor().clamp(0.0, (mh * CELLS as i32 - 1) as f32) as i32;
        let row = &mut kind[j * w..(j + 1) * w];
        for (i, out) in row.iter_mut().enumerate() {
            let v = map.ground.get(col[i], cy) as usize;
            *out = kinds.get(v).copied().unwrap_or(MapKind::Plain);
        }
    }
    // One plane per channel, 0 or 255, then blurred.
    let mut planes = vec![vec![0u8; w * h]; 12];
    for (n, kd) in kind.iter().enumerate() {
        for &(p, c) in channels(*kd) {
            planes[p * 4 + c][n] = 255;
        }
    }
    let water = planes[0].clone();
    let void = planes[8].clone();
    // Softened about a third of a tile, so the cells' steps become curves (a texel a tile is
    // soft enough under the GPU's filtering).
    // Rooms keep their corners: floors, rugs and the void round them are softened only a little.
    for (n, p) in planes.iter_mut().take(10).enumerate() {
        let passes = if matches!(n, 4 | 5 | 8) { k.min(2) } else { k };
        for _ in 1..passes {
            blur(p, w, h);
        }
    }
    // The depths, in tiles.
    let per_tile = DEPTH_SCALE / k as f32;
    for (plane, inside) in [(10, &water), (11, &void)] {
        let d = depth(inside, w, h);
        planes[plane] = d.iter().map(|v| (v * per_tile).round().min(255.0) as u8).collect();
        blur(&mut planes[plane], w, h);
    }
    let pack = |first: usize| {
        let mut out = vec![0u8; w * h * 4];
        for n in 0..w * h {
            for c in 0..4 {
                out[n * 4 + c] = planes[first + c][n];
            }
        }
        out
    };
    Masks { w: w as u32, h: h as u32, k, origin, a: pack(0), b: pack(4), c: pack(8) }
}

/// A 3 x 3 binomial blur (1 2 1 both ways; the edges repeated): a way one tile wide stays.
fn blur(p: &mut [u8], w: usize, h: usize) {
    if w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0u16; w * h];
    for y in 0..h {
        let row = &p[y * w..(y + 1) * w];
        for x in 0..w {
            tmp[y * w + x] = row[x.saturating_sub(1)] as u16 + 2 * row[x] as u16 + row[(x + 1).min(w - 1)] as u16;
        }
    }
    for y in 0..h {
        let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
        for x in 0..w {
            p[y * w + x] = ((tmp[up * w + x] + 2 * tmp[y * w + x] + tmp[down * w + x] + 8) / 16) as u8;
        }
    }
}

/// How far each texel inside (`inside` > 0) lies from the nearest texel outside, in texels
/// (a chamfer distance: 1 across, 1.33 diagonally); 0 outside. Where nothing is outside, it
/// stays large (the margin's repeated edge is no shore).
fn depth(inside: &[u8], w: usize, h: usize) -> Vec<f32> {
    const FAR: f32 = 1.0e6;
    let mut d: Vec<f32> = inside.iter().map(|v| if *v > 0 { FAR } else { 0.0 }).collect();
    let (a, b) = (1.0, 4.0 / 3.0);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if d[i] == 0.0 {
                continue;
            }
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + a);
            }
            if y > 0 {
                v = v.min(d[i - w] + a);
                if x > 0 {
                    v = v.min(d[i - w - 1] + b);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + b);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            if d[i] == 0.0 {
                continue;
            }
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + a);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + a);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + b);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] + b);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// A prop as the map shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub sym: MapSymbol,
    /// Its footprint in world pixels (turned props: their sides swapped): x, y, w, h.
    pub rect: [f32; 4],
    /// Quarter turns (0 = facing south); for a building, whether its ridge runs east to west.
    pub turn: u8,
    pub ridge_ew: bool,
    /// A round building: drawn as the ellipse inside its footprint.
    pub round: bool,
}

impl Thing {
    pub fn center(&self) -> Vec2 {
        vec2(self.rect[0] + self.rect[2] / 2.0, self.rect[1] + self.rect[3] / 2.0)
    }
    pub fn feet_y(&self) -> f32 {
        self.rect[1] + self.rect[3]
    }
}

/// What the map shows of a prop definition ([`things`]): its symbol, footprint, whether it turns,
/// its building's ridge and roundness. Plain data, for any thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropLook {
    pub sym: MapSymbol,
    pub hitbox: [f32; 2],
    pub turns: bool,
    /// A building's ridge (None: not a building).
    pub ridge: Option<crate::defs::Ridge>,
    pub round: bool,
}

impl PropLook {
    pub fn of(d: &crate::defs::PropDef) -> PropLook {
        PropLook { sym: d.map_symbol(), hitbox: d.hitbox, turns: d.turns(), ridge: d.building.as_ref().map(|b| b.ridge), round: d.building.as_ref().is_some_and(|b| b.round) }
    }
}

/// A prop as the map shows it, of look `d`, its feet at `feet`, turned `turn` quarters, placed
/// mirrored (`flip`); None when the map shows nothing of it.
fn thing_of(d: &PropLook, feet: Vec2, turn: u8, flip: bool) -> Option<Thing> {
    if d.sym == MapSymbol::None {
        return None;
    }
    let building = d.ridge.is_some();
    let [w, h] = if d.turns && turn % 2 == 1 { [d.hitbox[1], d.hitbox[0]] } else { d.hitbox };
    let ridge_ew = match d.ridge {
        Some(crate::defs::Ridge::EastWest) => turn.is_multiple_of(2),
        Some(crate::defs::Ridge::NorthSouth) => turn % 2 == 1,
        _ => w >= h,
    };
    // (A building placed mirrored: its sides swapped about its middle, as it is drawn.)
    let rect = if flip && building { [feet.x - h / 2.0, feet.y - h / 2.0 - w / 2.0, h, w] } else { [feet.x - w / 2.0, feet.y - h, w, h] };
    Some(Thing { sym: d.sym, rect, turn: turn & 3, ridge_ew: ridge_ew != (flip && building), round: d.round })
}

/// The order of [`things`]: by the feet from north to south, then from west to east.
fn by_feet(a: &Thing, b: &Thing) -> std::cmp::Ordering {
    a.feet_y().total_cmp(&b.feet_y()).then(a.rect[0].total_cmp(&b.rect[0]))
}

/// The decorations of `map` that the map shows, in the order of [`things`] (none thinned);
/// `look` tells what a prop definition shows (any thread: [`PropLook`]s made beforehand).
pub fn decor_things(map: &Map, look: &dyn Fn(&str) -> Option<PropLook>) -> Vec<Thing> {
    let mut out: Vec<Thing> = map
        .decor
        .iter()
        .filter_map(|dc| {
            let id = map.decor_defs.get(dc.def as usize)?;
            thing_of(&look(id)?, vec2(dc.x as f32, dc.y as f32), dc.turn(), dc.flip)
        })
        .collect();
    // (Stable: equal places keep the decorations' order.)
    out.sort_by(by_feet);
    out
}

/// The placed props given as (definition, feet, quarter turns) that the map shows, in the order
/// of [`things`].
pub fn placed_things<'a>(db: &Database, placed: impl Iterator<Item = (&'a str, Vec2, u8)>) -> Vec<Thing> {
    placed_things_with(placed, &|id| db.prop(id).map(PropLook::of))
}

/// [`placed_things`] with what each prop shows given by `look`.
pub fn placed_things_with<'a>(placed: impl Iterator<Item = (&'a str, Vec2, u8)>, look: &dyn Fn(&str) -> Option<PropLook>) -> Vec<Thing> {
    let mut out: Vec<Thing> = placed.filter_map(|(id, feet, turn)| thing_of(&look(id)?, feet, turn, false)).collect();
    out.sort_by(by_feet);
    out
}

/// The decorations' and the placed props' things as one list in the order of [`things`] (where
/// both stand alike, the decoration first, as [`things`] sorts them).
pub fn merge_things(decor: &[Thing], placed: &[Thing]) -> Vec<Thing> {
    let mut out = Vec::with_capacity(decor.len() + placed.len());
    let (mut i, mut j) = (0, 0);
    while i < decor.len() || j < placed.len() {
        let take_placed = j < placed.len() && (i == decor.len() || by_feet(&placed[j], &decor[i]) == std::cmp::Ordering::Less);
        if take_placed {
            out.push(placed[j].clone());
            j += 1;
        } else {
            out.push(decor[i].clone());
            i += 1;
        }
    }
    out
}

/// Whether thinning `things` leaves out anything but trees and conifers: it never does, so a
/// list without them merged after thinning is the same as thinned after merging.
pub fn has_trees(things: &[Thing]) -> bool {
    things.iter().any(|t| matches!(t.sym, MapSymbol::Tree | MapSymbol::Conifer))
}

/// The props of a map that the map shows, by their feet from north to south: its decorations
/// and the placed props given as (definition, feet, quarter turns). Trees and conifers closer
/// than `spacing` world pixels to one kept already are left out (a drawn wood has fewer trees
/// than the real one); `spacing` 0 keeps all.
pub fn things<'a>(map: &Map, db: &Database, placed: impl Iterator<Item = (&'a str, Vec2, u8)>, spacing: f32) -> Vec<Thing> {
    let decor = decor_things(map, &|id| db.prop(id).map(PropLook::of));
    let mut out = merge_things(&decor, &placed_things(db, placed));
    thin_things(&mut out, spacing);
    out
}

/// [`things`]' thinning: trees and conifers closer than `spacing` world pixels to one kept
/// already left out (`spacing` 0: none).
pub fn thin_things(things: &mut Vec<Thing>, spacing: f32) {
    if spacing > 0.0 {
        thin(things, spacing);
    }
}

/// Leaves out trees and conifers closer than `spacing` to one kept (in the order given).
fn thin(things: &mut Vec<Thing>, spacing: f32) {
    let mut grid: HashMap<(i32, i32), Vec<Vec2>> = HashMap::new();
    things.retain(|t| {
        if !matches!(t.sym, MapSymbol::Tree | MapSymbol::Conifer) {
            return true;
        }
        let c = t.center();
        let (gx, gy) = ((c.x / spacing).floor() as i32, (c.y / spacing).floor() as i32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if grid.get(&(gx + dx, gy + dy)).is_some_and(|v| v.iter().any(|p| p.distance_squared(c) < spacing * spacing)) {
                    return false;
                }
            }
        }
        grid.entry((gx, gy)).or_default().push(c);
        true
    });
}

/// The boxes of the walls among `things` for [`open_edges`] (none for the others).
pub fn wall_boxes(things: &[Thing]) -> Vec<[f32; 4]> {
    things.iter().map(|t| if matches!(t.sym, MapSymbol::Wall) { t.rect } else { [0.0; 4] }).collect()
}

/// Which edges of each box (x, y, w, h; an empty box is no wall) stand free — top, right,
/// bottom, left — rather than against another box: a row of wall pieces is outlined as one wall.
pub fn open_edges(boxes: &[[f32; 4]]) -> Vec<[bool; 4]> {
    const NEAR: f32 = 1.5;
    let cell = 64.0;
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, b) in boxes.iter().enumerate().filter(|(_, b)| b[2] > 0.0 && b[3] > 0.0) {
        for gy in ((b[1] - NEAR) / cell).floor() as i32..=((b[1] + b[3] + NEAR) / cell).floor() as i32 {
            for gx in ((b[0] - NEAR) / cell).floor() as i32..=((b[0] + b[2] + NEAR) / cell).floor() as i32 {
                grid.entry((gx, gy)).or_default().push(i);
            }
        }
    }
    // How much of a span (a0..a1) another span (b0..b1) covers.
    let cover = |a0: f32, a1: f32, b0: f32, b1: f32| (a1.min(b1) - a0.max(b0)).max(0.0) / (a1 - a0).max(0.001);
    boxes
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if a[2] <= 0.0 || a[3] <= 0.0 {
                return [true; 4];
            }
            let (x0, y0, x1, y1) = (a[0], a[1], a[0] + a[2], a[1] + a[3]);
            let mut free = [true; 4];
            let mut seen = Vec::new();
            for gy in ((y0 - NEAR) / cell).floor() as i32..=((y1 + NEAR) / cell).floor() as i32 {
                for gx in ((x0 - NEAR) / cell).floor() as i32..=((x1 + NEAR) / cell).floor() as i32 {
                    for &j in grid.get(&(gx, gy)).into_iter().flatten() {
                        if j == i || seen.contains(&j) {
                            continue;
                        }
                        seen.push(j);
                        let b = &boxes[j];
                        let (bx0, by0, bx1, by1) = (b[0], b[1], b[0] + b[2], b[1] + b[3]);
                        let along_x = cover(x0, x1, bx0, bx1) >= 0.5;
                        let along_y = cover(y0, y1, by0, by1) >= 0.5;
                        free[0] &= !(along_x && (by1 - y0).abs() <= NEAR);
                        free[2] &= !(along_x && (by0 - y1).abs() <= NEAR);
                        free[3] &= !(along_y && (bx1 - x0).abs() <= NEAR);
                        free[1] &= !(along_y && (bx0 - x1).abs() <= NEAR);
                    }
                }
            }
            free
        })
        .collect()
}

/// Which side of its place a name tries first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Below,
    Above,
    Right,
    Left,
}

/// A name to put on the map: where it belongs (screen pixels), its size and the side it tries
/// first (the rest follow: below, above, right, left).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub at: Vec2,
    pub size: Vec2,
    pub first: Side,
}

/// Where a placed label went: its box (x, y, w, h) and whether a line leads from it back to its
/// place (it was pushed away).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: [f32; 4],
    pub leader: bool,
}

/// The room kept between two names (screen pixels).
pub const LABEL_GAP: f32 = 4.0;

/// Puts the labels (most important first) where they cover neither a name placed before (with
/// [`LABEL_GAP`] between them) nor a `blocked` box (buildings' footprints, the cartouche, the
/// compass, the player's pin), inside `bounds` (x, y, w, h): on their first side, then the
/// others, then a little further off with a leader line. A label that finds no room is dropped
/// (`None`): the map screen shows it under the pointer.
pub fn place_labels(labels: &[Label], bounds: [f32; 4], blocked: &[[f32; 4]]) -> Vec<Option<Placed>> {
    let overlaps = |a: &[f32; 4], b: &[f32; 4], m: f32| a[0] < b[0] + b[2] + m && b[0] < a[0] + a[2] + m && a[1] < b[1] + b[3] + m && b[1] < a[1] + a[3] + m;
    let inside = |r: &[f32; 4]| r[0] >= bounds[0] && r[1] >= bounds[1] && r[0] + r[2] <= bounds[0] + bounds[2] && r[1] + r[3] <= bounds[1] + bounds[3];
    let mut names: Vec<[f32; 4]> = Vec::new();
    labels
        .iter()
        .map(|l| {
            let (w, h) = (l.size.x, l.size.y);
            let (cx, cy) = (l.at.x, l.at.y);
            let gap = 3.0;
            let side = |s: Side| match s {
                Side::Below => (cx - w / 2.0, cy + gap),
                Side::Above => (cx - w / 2.0, cy - gap - h),
                Side::Right => (cx + gap * 2.0, cy - h / 2.0),
                Side::Left => (cx - gap * 2.0 - w, cy - h / 2.0),
            };
            let order = std::iter::once(l.first).chain([Side::Below, Side::Above, Side::Right, Side::Left].into_iter().filter(|s| *s != l.first));
            let far = [(cx - w / 2.0, cy + gap + h * 1.2), (cx - w / 2.0, cy - gap - h * 2.2), (cx + gap * 2.0 + w * 0.25, cy + h * 0.6), (cx - gap * 2.0 - w * 1.25, cy + h * 0.6)];
            let pick = order
                .map(|s| (side(s), false))
                .chain(far.into_iter().map(|p| (p, true)))
                .map(|((x, y), leader)| ([x, y, w, h], leader))
                .find(|(r, _)| inside(r) && !blocked.iter().any(|b| overlaps(r, b, 0.0)) && !names.iter().any(|n| overlaps(r, n, LABEL_GAP)));
            pick.map(|(rect, leader)| {
                names.push(rect);
                Placed { rect, leader }
            })
        })
        .collect()
}

/// The lettering's size on the map screen at `zoom` shown pixels a tile: small names as a map
/// maker writes them, larger when zoomed in, between 12 and 20 pixels.
pub fn label_size(zoom: f32) -> f32 {
    (zoom * 1.25).clamp(12.0, 20.0).round()
}

/// The map screen's opening zoom for a map `mw` x `mh` tiles in a view `vw` x `vh` pixels: the
/// whole map as large as fits inside `margin` pixels a side, between `least` and `most` pixels a
/// tile (a map too large for `least` scrolls).
pub fn opening_zoom(mw: f32, mh: f32, vw: f32, vh: f32, margin: f32, least: f32, most: f32) -> f32 {
    let fit = ((vw - 2.0 * margin) / mw.max(1.0)).min((vh - 2.0 * margin) / mh.max(1.0));
    // (Quarter pixels: the same map always opens at the same zoom.)
    ((fit * 4.0).floor() / 4.0).clamp(least, most)
}
/// A minimap's view of a map `mw` x `mh` tiles in a square `side` pixels across, showing
/// `tiles` tiles across around `player` (tiles; kept inside the map). A map that fits in fewer
/// tiles than that both ways is shown whole as large as it fits (`fit`), centred; without `fit`
/// it sits small in the middle (the game's own picture of the map, as before). Returns the
/// pixels per tile and the tile at the square's top-left corner.
pub fn minimap_view(side: f32, tiles: f32, player: Vec2, mw: f32, mh: f32, fit: bool) -> (f32, Vec2) {
    let across = if tiles > 0.0 { tiles } else { 24.0 };
    let across = if fit && mw <= across && mh <= across { mw.max(mh).max(1.0) } else { across };
    let zoom = side / across;
    let view = side / zoom;
    let axis = |p: f32, size: f32| if size <= view { (size - view) / 2.0 } else { (p - view / 2.0).clamp(0.0, size - view) };
    (zoom, vec2(axis(player.x, mw), axis(player.y, mh)))
}

/// Where a map position (tiles) is drawn in a view whose top-left corner `at` (screen pixels)
/// shows tile `origin`, `zoom` pixels per tile.
pub fn tile_to_view(tile: Vec2, at: Vec2, origin: Vec2, zoom: f32) -> Vec2 {
    at + (tile - origin) * zoom
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::MaterialDef;

    fn map_with(w: u32, h: u32, materials: &[&str]) -> Map {
        let mut m = Map::new("t", w, h);
        m.materials = materials.iter().map(|s| s.to_string()).collect();
        m.ground = crate::ground::Ground::new(w, h);
        m
    }

    fn db_with(mats: Vec<MaterialDef>) -> Database {
        let mut db = Database { materials: mats, ..Default::default() };
        db.reindex();
        db
    }

    #[test]
    fn auto_kinds_come_from_what_a_material_does() {
        use crate::ground::{Edge, Walk};
        let m = |f: &dyn Fn(&mut MaterialDef)| {
            let mut d = MaterialDef::fresh("x");
            f(&mut d);
            d.map_kind()
        };
        assert_eq!(m(&|_| {}), MapKind::Plain);
        assert_eq!(m(&|d| (d.walk, d.frames) = (Walk::Low, 4)), MapKind::Water);
        assert_eq!(m(&|d| (d.walk, d.scroll) = (Walk::Low, [3.0, 0.0])), MapKind::Water);
        assert_eq!(m(&|d| d.walk = Walk::Low), MapKind::Void, "a chasm");
        assert_eq!(m(&|d| d.walk = Walk::Solid), MapKind::Void);
        assert_eq!(m(&|d| d.edge = Edge::Straight), MapKind::Floor);
        assert_eq!(m(&|d| (d.edge, d.map_kind) = (Edge::Straight, MapKind::Rug)), MapKind::Rug, "set by the creator");
        // Old files have no field: Auto.
        let d: MaterialDef = ron::from_str("(id: \"w\", walk: Low, frames: 4)").unwrap();
        assert_eq!((d.map_kind, d.map_kind()), (MapKind::Auto, MapKind::Water));
        assert!(!ron::to_string(&d).unwrap().contains("map_kind"), "Auto isn't written");
    }

    #[test]
    fn auto_symbols_come_from_what_a_prop_says() {
        use crate::defs::{BuildingShape, Gather, PropDef};
        let p = |f: &dyn Fn(&mut PropDef)| {
            let mut d = PropDef::fresh("x");
            f(&mut d);
            d.map_symbol()
        };
        assert_eq!(p(&|_| {}), MapSymbol::None, "a plain solid prop is left off");
        assert_eq!(p(&|d| d.building = Some(BuildingShape::default())), MapSymbol::Building);
        assert_eq!(p(&|d| d.door = true), MapSymbol::Door);
        assert_eq!(p(&|d| d.block = 48.0), MapSymbol::Wall);
        assert_eq!(p(&|d| (d.block, d.low) = (24.0, true)), MapSymbol::Furniture, "a counter");
        assert_eq!(p(&|d| (d.snap, d.low, d.hitbox) = (32, true, [32.0, 4.0])), MapSymbol::Fence, "a fence piece on the grid");
        assert_eq!(p(&|d| (d.snap, d.low, d.hitbox) = (32, true, [20.0, 12.0])), MapSymbol::None, "a low thing on the grid isn't a fence");
        assert_eq!(p(&|d| d.gather = Some(Gather { tool: "axe".into(), hits: 3, loot: vec![], then_state: String::new() })), MapSymbol::Tree);
        assert_eq!(p(&|d| d.gather = Some(Gather { tool: "Pickaxe".into(), hits: 3, loot: vec![], then_state: String::new() })), MapSymbol::Rock);
        assert_eq!(p(&|d| d.obscures = true), MapSymbol::Bush);
        assert_eq!(p(&|d| d.counter = true), MapSymbol::Furniture);
        assert_eq!(p(&|d| d.plot = true), MapSymbol::Furniture);
        assert_eq!(p(&|d| (d.door, d.map_symbol) = (true, MapSymbol::Well)), MapSymbol::Well, "set by the creator");
        let d: PropDef = ron::from_str("(id: \"t\", name: \"T\", texture: (texture: \"s\", frame: 0))").unwrap();
        assert_eq!(d.map_symbol, MapSymbol::Auto);
        assert!(!ron::to_string(&d).unwrap().contains("map_symbol"));
        // Every symbol drawn as a picture has its frame, in order.
        for (k, s) in MapSymbol::PICTURES.iter().enumerate() {
            assert_eq!(s.frame(), Some(k as u32));
        }
        assert_eq!(MapSymbol::Building.frame(), None);
    }

    #[test]
    fn masks_hold_the_kinds_softly_with_depths() {
        let mut water = MaterialDef::fresh("water");
        water.map_kind = MapKind::Water;
        let mut road = MaterialDef::fresh("road");
        road.map_kind = MapKind::Road;
        let db = db_with(vec![water, road]);
        let mut map = map_with(12, 8, &["water", "road"]);
        // Water in tile columns 0..6, a road in tile column 9.
        for y in 0..(8 * CELLS) as i32 {
            for x in 0..(12 * CELLS) as i32 {
                let v = if x < (6 * CELLS) as i32 { 1 } else if (9 * CELLS..10 * CELLS).contains(&(x as u32)) { 2 } else { 0 };
                map.ground.set(x, y, v);
            }
        }
        let kinds = slot_kinds(&map, &db);
        assert_eq!(kinds, vec![MapKind::Plain, MapKind::Water, MapKind::Road]);
        let k = 2;
        let m = masks(&map, &kinds, 0..8, k);
        assert_eq!((m.w, m.h, m.origin), ((12 + 8) * k, (8 + 8) * k, (-4, -4)));
        let at = |plane: &Vec<u8>, tx: f32, ty: f32, c: usize| {
            let (i, j) = (((tx - m.origin.0 as f32) * k as f32) as usize, ((ty - m.origin.1 as f32) * k as f32) as usize);
            plane[(j * m.w as usize + i) * 4 + c]
        };
        assert_eq!(at(&m.a, 2.0, 3.0, 0), 255, "water");
        assert_eq!(at(&m.a, 8.0, 3.0, 0), 0, "dry land");
        assert!(at(&m.a, 9.5, 3.0, 1) >= 180, "the road");
        let shore = at(&m.a, 6.0, 3.0, 0);
        assert!(shore > 40 && shore < 215, "soft at the shore: {shore}");
        // Deeper towards the middle of the water; the map's edge (repeated in the margin) is no shore.
        let (d1, d3) = (at(&m.c, 5.25, 3.0, 2), at(&m.c, 3.25, 3.0, 2));
        assert!(d1 > 0 && d3 > d1, "{d1} {d3}");
        assert!(at(&m.c, 0.25, 3.0, 2) as f32 >= 4.0 * DEPTH_SCALE * 0.9, "far from any shore");
        assert_eq!(at(&m.c, 8.0, 3.0, 2), 0);
    }

    #[test]
    fn dense_trees_are_thinned_and_things_sorted_by_their_feet() {
        use crate::defs::{Gather, PropDef};
        let mut tree = PropDef::fresh("oak");
        tree.hitbox = [12.0, 10.0];
        tree.gather = Some(Gather { tool: "axe".into(), hits: 3, loot: vec![], then_state: String::new() });
        let well = PropDef { map_symbol: MapSymbol::Well, ..PropDef::fresh("well") };
        let mut db = Database { props: vec![tree, well], ..Default::default() };
        db.reindex();
        let map = map_with(10, 10, &[]);
        let placed = [("oak", vec2(100.0, 100.0), 0), ("oak", vec2(110.0, 100.0), 0), ("oak", vec2(160.0, 100.0), 0), ("well", vec2(50.0, 40.0), 0), ("nothing", vec2(0.0, 0.0), 0)];
        let all = things(&map, &db, placed.iter().map(|(a, b, c)| (*a, *b, *c)), 0.0);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].sym, MapSymbol::Well, "north first");
        assert_eq!(all[0].rect, [36.0, 24.0, 28.0, 16.0]);
        let thinned = things(&map, &db, placed.iter().map(|(a, b, c)| (*a, *b, *c)), 32.0);
        assert_eq!(thinned.iter().filter(|t| t.sym == MapSymbol::Tree).count(), 2, "the tree 10 px from another goes");
    }

    /// `things` as it was made in one go (0.41): every decoration and placed prop, then one stable
    /// sort by the feet, then the thinning.
    fn things_in_one_go<'a>(map: &Map, db: &Database, placed: impl Iterator<Item = (&'a str, Vec2, u8)>, spacing: f32) -> Vec<Thing> {
        let mut out = Vec::new();
        let mut add = |id: &str, feet: Vec2, turn: u8, flip: bool| {
            if let Some(t) = db.prop(id).and_then(|d| thing_of(&PropLook::of(d), feet, turn, flip)) {
                out.push(t);
            }
        };
        for dc in &map.decor {
            if let Some(id) = map.decor_defs.get(dc.def as usize) {
                add(id, vec2(dc.x as f32, dc.y as f32), dc.turn(), dc.flip);
            }
        }
        for (id, feet, turn) in placed {
            add(id, feet, turn, false);
        }
        out.sort_by(|a, b| a.feet_y().total_cmp(&b.feet_y()).then(a.rect[0].total_cmp(&b.rect[0])));
        if spacing > 0.0 {
            thin(&mut out, spacing);
        }
        out
    }

    /// The decorations' things made apart (on a thread, by [`PropLook`]s), merged with the placed
    /// props' and thinned, are the things made in one go; thinned before the merge too when no
    /// placed prop is a tree. Many decorations on the same feet as placed props and each other.
    #[test]
    fn things_made_apart_are_the_things_made_in_one_go() {
        use crate::decor::{Decor, DecorLayer};
        use crate::defs::{BuildingShape, PropDef};
        let oak = PropDef { hitbox: [12.0, 10.0], map_symbol: MapSymbol::Tree, ..PropDef::fresh("oak") };
        let pine = PropDef { hitbox: [10.0, 10.0], map_symbol: MapSymbol::Conifer, ..PropDef::fresh("pine") };
        let rock = PropDef { hitbox: [20.0, 14.0], map_symbol: MapSymbol::Rock, ..PropDef::fresh("rock") };
        let house = PropDef { hitbox: [96.0, 64.0], building: Some(BuildingShape::default()), ..PropDef::fresh("house") };
        let mut db = Database { props: vec![oak, pine, rock, house], ..Default::default() };
        db.reindex();
        let mut map = map_with(40, 40, &[]);
        let mut seed = 99u32;
        let mut next = move |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for _ in 0..600 {
            let id = ["oak", "pine", "rock", "house", "none"][next(5) as usize];
            let def = map.decor_slot(id);
            // (Feet on a coarse grid: many alike.)
            map.decor.push(Decor { def, x: (next(40) * 32) as i32, y: (next(40) * 32) as i32, flip: next(2) == 0, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        }
        let placed_of = |trees: bool, next: &mut dyn FnMut(u32) -> u32| -> Vec<(&'static str, Vec2, u8)> {
            (0..40).map(|_| (if trees { ["oak", "rock", "house"][next(3) as usize] } else { ["rock", "house"][next(2) as usize] }, vec2((next(40) * 32) as f32, (next(40) * 32) as f32), next(4) as u8)).collect()
        };
        let look = |id: &str| db.prop(id).map(PropLook::of);
        for trees in [true, false] {
            let placed = placed_of(trees, &mut next);
            for spacing in [0.0, 24.0, 48.0] {
                let want = things_in_one_go(&map, &db, placed.iter().map(|(a, b, c)| (*a, *b, *c)), spacing);
                assert_eq!(things(&map, &db, placed.iter().map(|(a, b, c)| (*a, *b, *c)), spacing), want, "trees placed {trees}, spacing {spacing}");
                let decor = decor_things(&map, &look);
                let placed = placed_things(&db, placed.iter().map(|(a, b, c)| (*a, *b, *c)));
                let mut merged = merge_things(&decor, &placed);
                thin_things(&mut merged, spacing);
                assert_eq!(merged, want);
                if !has_trees(&placed) {
                    let mut thinned = decor.clone();
                    thin_things(&mut thinned, spacing);
                    assert_eq!(merge_things(&thinned, &placed), want, "thinned before the merge, spacing {spacing}");
                }
            }
        }
    }

    /// On the ink map a round building is a tower drawn round, a round room isn't drawn (its
    /// floor is the ground), a box house a building; a building placed mirrored lies as it is
    /// drawn, its sides swapped about its middle.
    #[test]
    fn round_buildings_are_towers_and_rooms_stay_off_the_map() {
        use crate::decor::{Decor, DecorLayer};
        use crate::defs::{BuildingShape, PropDef};
        let house = PropDef { hitbox: [224.0, 160.0], building: Some(BuildingShape::default()), ..PropDef::fresh("house") };
        let tower = PropDef { hitbox: [96.0, 96.0], building: Some(BuildingShape { round: true, ..Default::default() }), ..PropDef::fresh("tower") };
        let room = PropDef { hitbox: [160.0, 160.0], building: Some(BuildingShape { round: true, room_wall: 16.0, ..Default::default() }), ..PropDef::fresh("room") };
        assert_eq!((house.map_symbol(), tower.map_symbol(), room.map_symbol()), (MapSymbol::Building, MapSymbol::Tower, MapSymbol::None));
        let mut db = Database { props: vec![house, tower, room], ..Default::default() };
        db.reindex();
        let mut map = map_with(30, 20, &[]);
        for (id, x, flip) in [("house", 480, true), ("tower", 100, false), ("room", 700, false)] {
            let def = map.decor_slot(id);
            map.decor.push(Decor { def, x, y: 256, flip, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        }
        let all = things(&map, &db, std::iter::empty(), 0.0);
        assert_eq!(all.len(), 2, "the room isn't on the map");
        let t = all.iter().find(|t| t.sym == MapSymbol::Tower).unwrap();
        assert!(t.round && t.rect == [52.0, 160.0, 96.0, 96.0]);
        let h = all.iter().find(|t| t.sym == MapSymbol::Building).unwrap();
        assert!(!h.round && h.rect == [400.0, 64.0, 160.0, 224.0] && !h.ridge_ew, "{h:?}");
    }

    #[test]
    fn a_row_of_wall_pieces_is_outlined_as_one() {
        let boxes = [[0.0, 0.0, 32.0, 32.0], [32.0, 0.0, 32.0, 32.0], [64.0, 0.0, 32.0, 32.0], [0.0, 0.0, 0.0, 0.0], [200.0, 0.0, 32.0, 8.0]];
        let e = open_edges(&boxes);
        assert_eq!(e[0], [true, false, true, true]);
        assert_eq!(e[1], [true, false, true, false]);
        assert_eq!(e[2], [true, true, true, false]);
        assert_eq!(e[4], [true; 4], "alone");
    }

    #[test]
    fn labels_keep_apart_off_roofs_or_are_dropped() {
        let size = vec2(60.0, 14.0);
        let l = |x: f32, first: Side| Label { at: vec2(x, 100.0), size, first };
        let labels = [l(100.0, Side::Below), l(104.0, Side::Below), l(300.0, Side::Right)];
        let placed = place_labels(&labels, [0.0, 0.0, 400.0, 300.0], &[]);
        let r: Vec<[f32; 4]> = placed.iter().map(|p| p.unwrap().rect).collect();
        assert_eq!(r[0], [70.0, 103.0, 60.0, 14.0], "below its place");
        assert_eq!(r[1], [74.0, 83.0, 60.0, 14.0], "the second one above it");
        assert!(!placed[1].unwrap().leader);
        assert_eq!(r[2], [306.0, 93.0, 60.0, 14.0], "a flag's name right of it");
        // Names keep a gap: one that would touch another goes elsewhere.
        let touching = place_labels(&[l(100.0, Side::Below), l(162.0, Side::Below)], [0.0, 0.0, 400.0, 300.0], &[]);
        let (a, b) = (touching[0].unwrap().rect, touching[1].unwrap().rect);
        assert!(b[0] >= a[0] + a[2] + LABEL_GAP || b[1] + b[3] + LABEL_GAP <= a[1] || b[1] >= a[1] + a[3] + LABEL_GAP, "{a:?} {b:?}");
        // A building's footprint is no place for a name: under it is, not over the roof below.
        let roof_below = [70.0, 103.0, 60.0, 30.0];
        let p = place_labels(&labels[..1], [0.0, 0.0, 400.0, 300.0], &[roof_below])[0].unwrap();
        assert_eq!(p.rect, [70.0, 83.0, 60.0, 14.0], "above, the roof below being taken");
        // No room anywhere: dropped (shown under the pointer).
        let crowded = place_labels(&labels[..1], [0.0, 0.0, 400.0, 300.0], &[[0.0, 0.0, 400.0, 300.0]]);
        assert_eq!(crowded, vec![None]);
    }

    #[test]
    fn the_map_opens_as_large_as_it_fits() {
        // The village (80 x 60) in a view of 1194 x 572 with 12 px of margin: its height decides.
        assert_eq!(opening_zoom(80.0, 60.0, 1194.0, 572.0, 12.0, 4.0, 48.0), 9.0);
        // A room is large, at most the largest zoom; a huge map opens at the least and scrolls.
        assert_eq!(opening_zoom(12.0, 10.0, 1194.0, 572.0, 12.0, 4.0, 48.0), 48.0);
        assert_eq!(opening_zoom(1024.0, 1024.0, 1194.0, 572.0, 12.0, 4.0, 48.0), 4.0);
        assert_eq!(opening_zoom(64.0, 48.0, 1194.0, 572.0, 12.0, 4.0, 48.0), 11.25);
        // The lettering grows with the zoom between limits.
        assert_eq!((label_size(8.0), label_size(12.0), label_size(40.0)), (12.0, 15.0, 20.0));
    }

    #[test]
    fn a_minimap_fits_a_small_map_and_follows_on_a_large_one() {
        // A house of 12 x 10 tiles fills the 150 px minimap (12.5 px a tile), centred.
        let (z, o) = minimap_view(150.0, 24.0, vec2(3.0, 3.0), 12.0, 10.0, true);
        assert_eq!(z, 12.5);
        assert_eq!(o, vec2(0.0, -1.0));
        // Without fitting (the old picture): 24 tiles across, the map in the middle.
        let (z, o) = minimap_view(150.0, 24.0, vec2(3.0, 3.0), 12.0, 10.0, false);
        assert_eq!((z, o), (6.25, vec2(-6.0, -7.0)));
        // A large map: 24 tiles around the player, kept inside the map.
        let (z, o) = minimap_view(150.0, 24.0, vec2(50.0, 2.0), 100.0, 80.0, true);
        assert_eq!((z, o), (6.25, vec2(38.0, 0.0)));
        let (_, o) = minimap_view(150.0, 24.0, vec2(99.0, 79.0), 100.0, 80.0, true);
        assert_eq!(o, vec2(76.0, 56.0));
    }

    #[test]
    fn the_mark_lands_on_its_tile_at_every_corner() {
        let (mw, mh) = (70.0, 50.0);
        let at = vec2(30.0, 40.0);
        let zoom = 12.0;
        for corner in [vec2(0.0, 0.0), vec2(mw, 0.0), vec2(0.0, mh), vec2(mw, mh)] {
            let p = tile_to_view(corner, at, Vec2::ZERO, zoom);
            assert_eq!(p, at + corner * zoom);
        }
        // On a minimap fitted to a small map the map's corners are the drawn map's corners.
        let (z, o) = minimap_view(150.0, 24.0, vec2(5.0, 5.0), 12.0, 10.0, true);
        let r = vec2(1000.0, 500.0);
        assert_eq!(tile_to_view(vec2(0.0, 0.0), r, o, z), vec2(1000.0, 512.5));
        assert_eq!(tile_to_view(vec2(12.0, 10.0), r, o, z), vec2(1150.0, 637.5));
    }
}
