//! Pixel ↔ tile conventions shared by the game and the editor. A position is the *feet*: the
//! bottom centre of the hitbox. Whoever stands on tile `(tx, ty)` has its feet one pixel above
//! the tile's bottom edge ([`FEET_INSET`]), so `feet_tile(feet_spot(t)) == t`, and a position
//! exactly on a tile boundary belongs to the tile above it (where the picture's bottom row is).
//! The editor writes every placed entity at `feet_spot` (or [`snap_feet`] for wide props), so
//! these functions give exactly the tile the editor shows.
//!
//! And how the isometric view shows the world ([`project`], [`UPRIGHT`], [`HEIGHT`]): the renderer's
//! (`render::iso`, which has the cameras) and what is measured before it is drawn (decks, buildings).

use gfx::prelude::{vec2, Rect, Vec2};

pub use crate::path::TilePos;

/// How far above a tile's bottom edge feet stand on it, in pixels.
pub const FEET_INSET: f32 = 1.0;

/// The tile under feet at `p` (`ts` = tile size in pixels).
pub fn feet_tile(p: Vec2, ts: f32) -> TilePos {
    ((p.x / ts).floor() as i32, ((p.y - FEET_INSET) / ts).floor() as i32)
}

/// Where feet stand on tile `t`: its bottom centre, [`FEET_INSET`] up.
pub fn feet_spot(t: TilePos, ts: f32) -> Vec2 {
    vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 1.0) * ts - FEET_INSET)
}

/// Where a placed entity `tiles_wide` tiles wide stands when dropped at `world`: props an even
/// number of tiles wide stand on the nearest tile edge, odd ones on their tile's centre, so they
/// cover whole tiles; the feet go to the bottom of the tile under `world`.
pub fn snap_feet(world: Vec2, tiles_wide: u32, ts: f32) -> Vec2 {
    let ty = (world.y / ts).floor();
    let x = if tiles_wide.is_multiple_of(2) { (world.x / ts).round() * ts } else { ((world.x / ts).floor() + 0.5) * ts };
    vec2(x, (ty + 1.0) * ts - FEET_INSET)
}

/// The pixel rectangle of tile `t`.
pub fn tile_rect(t: TilePos, ts: f32) -> Rect {
    Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts)
}

/// The tiles a straight line from `a` to `b` passes through after the one it starts in, the
/// tile of `b` last (a grid walk: every tile the line touches, corners included, without
/// stepping pixel by pixel). Nothing when both are in one tile.
pub fn line_tiles(a: Vec2, b: Vec2, ts: f32) -> impl Iterator<Item = TilePos> {
    let tile = |p: Vec2| ((p.x / ts).floor() as i32, (p.y / ts).floor() as i32);
    let (start, end) = (tile(a), tile(b));
    let d = b - a;
    let step = (if d.x > 0.0 { 1 } else { -1 }, if d.y > 0.0 { 1 } else { -1 });
    // How far along the line (0..1) the next tile boundary on each axis is, and the distance
    // between boundaries.
    let boundary = |t: i32, dir: i32| if dir > 0 { (t + 1) as f32 * ts } else { t as f32 * ts };
    let mut tx = if d.x != 0.0 { (boundary(start.0, step.0) - a.x) / d.x } else { f32::INFINITY };
    let mut ty = if d.y != 0.0 { (boundary(start.1, step.1) - a.y) / d.y } else { f32::INFINITY };
    let (dx, dy) = (if d.x != 0.0 { ts / d.x.abs() } else { f32::INFINITY }, if d.y != 0.0 { ts / d.y.abs() } else { f32::INFINITY });
    let mut t = start;
    let mut left = 4096; // (never endless, whatever the floats do)
    std::iter::from_fn(move || {
        if t == end || left == 0 {
            return None;
        }
        left -= 1;
        if tx < ty {
            tx += dx;
            t.0 += step.0;
        } else if ty < tx {
            ty += dy;
            t.1 += step.1;
        } else {
            // Exactly through a corner: on to the diagonal tile.
            tx += dx;
            ty += dy;
            t.0 += step.0;
            t.1 += step.1;
        }
        Some(t)
    })
}

/// The tiles a rectangle covers. Its far edges are exclusive: a box ending exactly on a tile
/// line doesn't touch the next tile (how collision has always counted them).
pub fn tiles_of_rect(r: Rect, ts: f32) -> impl Iterator<Item = TilePos> {
    let x0 = (r.x / ts).floor() as i32;
    let y0 = (r.y / ts).floor() as i32;
    let x1 = ((r.x + r.w - 0.001) / ts).floor() as i32;
    let y1 = ((r.y + r.h - 0.001) / ts).floor() as i32;
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
}

/// Whether rectangle `r` overlaps the ellipse inscribed in rectangle `e` (a round building's
/// footprint in its hitbox): the point of `r` nearest the ellipse's middle, measured in the
/// ellipse's own radii, lies inside it (scaling both axes keeps a rectangle one, so the nearest
/// point stays the clamped one).
pub fn ellipse_overlaps(e: Rect, r: Rect) -> bool {
    let (c, radii) = (e.center(), vec2(e.w, e.h) / 2.0);
    if radii.x <= 0.0 || radii.y <= 0.0 {
        return false;
    }
    let near = vec2(c.x.clamp(r.x, r.x + r.w), c.y.clamp(r.y, r.y + r.h));
    ((near - c) / radii).length_squared() <= 1.0
}

/// Whether the straight line from `a` to `b` passes through the ellipse inscribed in `e` (half a
/// pixel in, as [`segment_crosses`] grazes a rectangle).
pub fn segment_crosses_ellipse(a: Vec2, b: Vec2, e: Rect) -> bool {
    let (c, radii) = (e.center(), (vec2(e.w, e.h) / 2.0 - 0.5).max(Vec2::ZERO));
    if radii.x <= 0.0 || radii.y <= 0.0 {
        return false;
    }
    // In the ellipse's radii it is the unit circle: the segment's nearest point to its middle.
    let (p, q) = ((a - c) / radii, (b - c) / radii);
    let d = q - p;
    let t = if d.length_squared() > 0.0 { (-p.dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (p + d * t).length_squared() < 1.0
}

/// Who must fit in a round room's doorway, round a tile's middle, for route planning to go
/// through it (world pixels): the hero's hitbox.
pub const DOORWAY_FIT: Vec2 = vec2(20.0, 12.0);

/// A round room's wall on the ground (world pixels): the ring between the ellipse inscribed in
/// `outer` and the one `thick` in from it, open where a doorway goes through
/// ([`crate::defs::BuildingShape::room_wall`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ring {
    pub outer: Rect,
    pub thick: f32,
    /// Its doorways: the middle of each one's foot on the outer face, the way out through it (a
    /// unit step) and its width.
    pub doors: Vec<(Vec2, Vec2, f32)>,
}

impl Ring {
    /// The rectangle round the ellipse of the wall's inner face.
    pub fn inner(&self) -> Rect {
        let t = self.thick.clamp(0.0, self.outer.w.min(self.outer.h) / 2.0);
        Rect::new(self.outer.x + t, self.outer.y + t, self.outer.w - 2.0 * t, self.outer.h - 2.0 * t)
    }

    /// Whether point `p` is inside the ellipse inscribed in `e`.
    fn within(e: Rect, p: Vec2) -> bool {
        let radii = vec2(e.w, e.h) / 2.0;
        radii.x > 0.0 && radii.y > 0.0 && ((p - e.center()) / radii).length_squared() < 1.0
    }

    /// Whether point `p` is in one of its doorways: across the wall there, as wide as the door.
    pub fn in_doorway(&self, p: Vec2) -> bool {
        self.doors.iter().any(|&(at, out, w)| {
            let d = p - at;
            d.dot(out.perp()).abs() < w / 2.0 && d.dot(out) > -(self.thick + 8.0) && d.dot(out) < 8.0
        })
    }

    /// Whether point `p` is in the wall.
    pub fn holds(&self, p: Vec2) -> bool {
        Self::within(self.outer, p) && !Self::within(self.inner(), p) && !self.in_doorway(p)
    }

    /// Whether rectangle `r` overlaps the wall: points of it a few pixels apart (its corners and
    /// edges among them, closer than the wall is thick) are tested.
    pub fn overlaps(&self, r: Rect) -> bool {
        if !ellipse_overlaps(self.outer, r) {
            return false;
        }
        let inner = self.inner();
        if [vec2(r.x, r.y), vec2(r.right(), r.y), vec2(r.x, r.bottom()), vec2(r.right(), r.bottom())].into_iter().all(|p| Self::within(inner, p)) {
            return false;
        }
        let step = (self.thick / 2.0).clamp(1.0, 4.0);
        let (nx, ny) = ((r.w / step).ceil().max(1.0) as usize, (r.h / step).ceil().max(1.0) as usize);
        (0..=ny).any(|j| (0..=nx).any(|i| self.holds(vec2(r.x + r.w * i as f32 / nx as f32, r.y + r.h * j as f32 / ny as f32))))
    }

    /// Whether the straight line from `a` to `b` passes through the wall (tested every pixel).
    pub fn crossed(&self, a: Vec2, b: Vec2) -> bool {
        if !segment_crosses_ellipse(a, b, self.outer) {
            return false;
        }
        let n = (a.distance(b).ceil() as usize).max(1);
        (0..=n).any(|i| self.holds(a.lerp(b, i as f32 / n as f32)))
    }

    /// The tiles route planning counts the wall on: those whose inner square (2 px in) it
    /// overlaps, but not a doorway's where someone fits ([`DOORWAY_FIT`] round the tile's middle,
    /// in the doorway, clear of the wall), nor what lies inside. (A doorway square to the tiles
    /// lets a route through when it is a little wider than a walker; one at a slant only when
    /// the tiles beside the diagonal step through it are clear too, about two tiles wide.)
    pub fn covered_tiles(&self, ts: f32) -> Vec<(i32, i32)> {
        let r = self.outer;
        let (x0, y0) = ((r.x / ts).floor() as i32, (r.y / ts).floor() as i32);
        let (x1, y1) = (((r.x + r.w) / ts).floor() as i32, ((r.y + r.h) / ts).floor() as i32);
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let inner = Rect::new(x as f32 * ts + 2.0, y as f32 * ts + 2.0, ts - 4.0, ts - 4.0);
                let (c, fit) = (inner.center(), DOORWAY_FIT);
                self.overlaps(inner) && !(self.in_doorway(c) && !self.overlaps(Rect::new(c.x - fit.x / 2.0, c.y - fit.y / 2.0, fit.x, fit.y)))
            })
            .collect()
    }
}

/// Whether the straight line from `a` to `b` passes through the inside of `r` (a line that only
/// grazes its edge doesn't): a thin wall between two places that a walk over tiles can't see.
pub fn segment_crosses(a: Vec2, b: Vec2, r: Rect) -> bool {
    let (x0, y0, x1, y1) = (r.x + 0.5, r.y + 0.5, r.x + r.w - 0.5, r.y + r.h - 0.5);
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    let d = b - a;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for (p, q) in [(-d.x, a.x - x0), (d.x, x1 - a.x), (-d.y, a.y - y0), (d.y, y1 - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                lo = lo.max(t);
            } else {
                hi = hi.min(t);
            }
            if lo > hi {
                return false;
            }
        }
    }
    true
}

/// A rectangle turned about its middle (world pixels): the footprint of a prop turned freely
/// ([`crate::defs::PropDef::turns_freely`], 0.42), by `degrees` beyond its quarter turns. The
/// angle goes the way the quarter turns go (from facing south towards west): a point `(x, y)` of
/// the unturned rectangle, from its middle, lies at `middle + x * across + y * along`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub middle: Vec2,
    /// Half its width and half its depth.
    pub half: Vec2,
    pub degrees: f32,
}

/// The upright rectangle round rectangle `r` turned `degrees` about point `about` (the way
/// [`Turned`] turns).
pub fn turned_bounds(r: Rect, about: Vec2, degrees: f32) -> Rect {
    if degrees == 0.0 {
        return r;
    }
    let t = Turned::of(r, degrees);
    let (u, v) = t.axes();
    // (Its middle goes round `about` as well.)
    let d = r.center() - about;
    let middle = about + u * d.x + v * d.y;
    Turned { middle, ..t }.bounds()
}

/// The share of a tile's side kept clear round its inner square: a footprint takes a tile from
/// route planning when it overlaps the tile's inside, [`TILE_INSET`] pixels in from every edge (as
/// [`crate::decor::covered_tiles`] counts an unturned one).
pub const TILE_INSET: f32 = 2.0;

impl Turned {
    /// Rectangle `r` turned `degrees` about its middle.
    pub fn of(r: Rect, degrees: f32) -> Turned {
        Turned { middle: r.center(), half: vec2(r.w, r.h) / 2.0, degrees }
    }

    /// Its own axes in the world: across (its width) and along (its depth).
    pub fn axes(&self) -> (Vec2, Vec2) {
        let (s, c) = self.degrees.to_radians().sin_cos();
        (vec2(c, s), vec2(-s, c))
    }

    /// Its four corners.
    pub fn corners(&self) -> [Vec2; 4] {
        let (u, v) = self.axes();
        let (a, b) = (u * self.half.x, v * self.half.y);
        [self.middle - a - b, self.middle + a - b, self.middle + a + b, self.middle - a + b]
    }

    /// The upright rectangle round it.
    pub fn bounds(&self) -> Rect {
        let (u, v) = self.axes();
        let e = vec2(u.x.abs() * self.half.x + v.x.abs() * self.half.y, u.y.abs() * self.half.x + v.y.abs() * self.half.y);
        Rect::new(self.middle.x - e.x, self.middle.y - e.y, 2.0 * e.x, 2.0 * e.y)
    }

    /// World point `p` in its own frame (from its middle, along its axes).
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (u, v) = self.axes();
        let d = p - self.middle;
        vec2(d.dot(u), d.dot(v))
    }

    /// Whether it holds point `p`.
    pub fn contains(&self, p: Vec2) -> bool {
        let q = self.local(p);
        q.x.abs() <= self.half.x && q.y.abs() <= self.half.y
    }

    /// Whether it overlaps upright rectangle `r` (touching counts, as [`Rect::overlaps`]): the
    /// two are apart along none of their four axes.
    pub fn overlaps(&self, r: Rect) -> bool {
        const EPS: f32 = 1e-3;
        let (u, v) = self.axes();
        let mine = self.corners();
        let theirs = [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)];
        let apart = |axis: Vec2| {
            let span = |ps: &[Vec2; 4]| ps.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(axis)), hi.max(p.dot(axis))));
            let ((a0, a1), (b0, b1)) = (span(&mine), span(&theirs));
            a1 < b0 - EPS || b1 < a0 - EPS
        };
        ![vec2(1.0, 0.0), vec2(0.0, 1.0), u, v].into_iter().any(apart)
    }

    /// Whether the straight line from `a` to `b` passes through its inside ([`segment_crosses`]
    /// in its own frame).
    pub fn crosses(&self, a: Vec2, b: Vec2) -> bool {
        segment_crosses(self.local(a), self.local(b), Rect::new(-self.half.x, -self.half.y, 2.0 * self.half.x, 2.0 * self.half.y))
    }

    /// The tiles it takes from route planning: those whose inside ([`TILE_INSET`] in from the
    /// edges) it overlaps. A shelf turned a little against a wall takes the tiles it stands on and
    /// no more; one whose corner only grazes the next tile leaves it free.
    pub fn covered_tiles(&self, ts: f32) -> Vec<TilePos> {
        let b = self.bounds();
        let (x0, y0) = ((b.x / ts).floor() as i32, (b.y / ts).floor() as i32);
        let (x1, y1) = (((b.x + b.w) / ts).floor() as i32, ((b.y + b.h) / ts).floor() as i32);
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.overlaps(Rect::new(x as f32 * ts + TILE_INSET, y as f32 * ts + TILE_INSET, ts - 2.0 * TILE_INSET, ts - 2.0 * TILE_INSET)))
            .collect()
    }
}

// ------------------------------------------------------------------ the view

/// Screen pixels (at zoom 1) of one world pixel of something upright: a tile's edge is √2 long on
/// screen, and figures, props and pictures keep their size against it.
pub const UPRIGHT: f32 = std::f32::consts::SQRT_2;

/// How much higher on the screen (at zoom 1, in upright pixels) a point `h` world pixels above the
/// ground is: the figure renderer's camera looks from 30° above, so heights shrink by its cosine.
pub const HEIGHT: f32 = 0.866_025_4;

/// The height a block in front of the hero is cut down to (world pixels): a stub that shows
/// where the wall runs.
pub const STUB: f32 = 6.0;

/// Screen offset (zoom 1) of world point `p`: (x − y, (x + y) / 2).
pub fn project(p: Vec2) -> Vec2 {
    vec2(p.x - p.y, (p.x + p.y) * 0.5)
}

/// The world point that [`project`] puts at screen offset `s`.
pub fn unproject(s: Vec2) -> Vec2 {
    vec2(s.x * 0.5 + s.y, -s.x * 0.5 + s.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_footprint_blocks_the_tiles_it_stands_on() {
        let ts = 32.0;
        let tiles = |r: Rect, deg: f32| {
            let mut t = Turned::of(r, deg).covered_tiles(ts);
            t.sort();
            t
        };
        // A shelf 60 x 14 across three tiles of row 2 (x 70 to 130, its middle at 100, 73).
        let shelf = Rect::new(70.0, 66.0, 60.0, 14.0);
        assert_eq!(tiles(shelf, 0.0), vec![(2, 2), (3, 2), (4, 2)], "unturned: the tiles under it");
        assert_eq!(tiles(shelf, 30.0), vec![(2, 1), (2, 2), (3, 2)], "30 degrees: its west end rises into row 1, its east end leaves tile 4");
        assert_eq!(tiles(shelf, 45.0), vec![(2, 1), (2, 2), (3, 1), (3, 2), (3, 3)], "45 degrees");
        assert_eq!(tiles(shelf, 90.0), vec![(2, 1), (2, 2), (2, 3), (3, 1), (3, 2), (3, 3)], "a quarter: upright on the line between columns 2 and 3");
        // A corner grazing the next tile's edge (less than the inset) leaves it free.
        let small = Rect::new(36.0, 36.0, 24.0, 24.0);
        assert_eq!(tiles(small, 0.0), vec![(1, 1)]);
        assert_eq!(tiles(small, 10.0), vec![(1, 1)], "turned a little it still keeps to its tile");
        // Against a wall: a shelf 8 px deep flush with the face of a wall at the top of row 2
        // (y = 72), turned 5 degrees, keeps out of the wall's row.
        let flush = Rect::new(68.0, 72.0, 56.0, 8.0);
        assert_eq!(tiles(flush, 5.0), vec![(2, 2), (3, 2)]);
    }

    #[test]
    fn a_turned_box_overlaps_and_crosses_by_its_true_shape() {
        let t = Turned::of(Rect::new(0.0, 0.0, 40.0, 8.0), 45.0);
        // Its bounds hold the whole turned box.
        let b = t.bounds();
        assert!(t.corners().iter().all(|c| c.x >= b.x - 1e-3 && c.x <= b.x + b.w + 1e-3 && c.y >= b.y - 1e-3 && c.y <= b.y + b.h + 1e-3));
        // A small box at the bounds' corner off its long axis lies outside the turned shape.
        assert!(!t.overlaps(Rect::new(b.x + b.w - 4.0, b.y, 4.0, 4.0)));
        assert!(t.overlaps(Rect::new(18.0, 2.0, 4.0, 4.0)), "its middle");
        assert!(t.contains(vec2(20.0, 4.0)));
        assert!(t.crosses(vec2(0.0, 30.0), vec2(40.0, -20.0)), "a line through its middle");
        assert!(!t.crosses(vec2(b.x + b.w - 5.0, b.y), vec2(b.x + b.w, b.y)), "a line at its bounds' corner");
        // Unturned, it is the rectangle itself.
        let r = Rect::new(5.0, 6.0, 20.0, 10.0);
        let u = Turned::of(r, 0.0).bounds();
        assert!((u.x - r.x).abs() < 1e-4 && (u.w - r.w).abs() < 1e-4 && (u.h - r.h).abs() < 1e-4);
        assert_eq!(turned_bounds(r, vec2(0.0, 0.0), 0.0).x, r.x);
        // A quarter about its middle swaps width and depth.
        let q = turned_bounds(r, r.center(), 90.0);
        assert!((q.w - 10.0).abs() < 1e-3 && (q.h - 20.0).abs() < 1e-3);
    }

    #[test]
    fn a_line_crosses_a_thin_wall_but_not_beside_it() {
        // A wall 8 px thick along the edge between two tiles.
        let wall = Rect::new(60.0, 32.0, 8.0, 32.0);
        assert!(segment_crosses(vec2(48.0, 50.0), vec2(80.0, 50.0), wall));
        assert!(!segment_crosses(vec2(48.0, 10.0), vec2(80.0, 10.0), wall), "above it");
        assert!(!segment_crosses(vec2(48.0, 50.0), vec2(59.0, 50.0), wall), "stops before it");
        assert!(!segment_crosses(vec2(60.0, 20.0), vec2(60.0, 80.0), wall), "along its edge");
        assert!(segment_crosses(vec2(64.0, 40.0), vec2(64.0, 40.0), wall), "a point inside");
    }

    #[test]
    fn a_round_footprint_leaves_its_hitbox_corners_free() {
        // A tower 96 px round in a hitbox from (100, 100).
        let e = Rect::new(100.0, 100.0, 96.0, 96.0);
        assert!(ellipse_overlaps(e, Rect::new(140.0, 90.0, 16.0, 12.0)), "its north edge");
        assert!(!ellipse_overlaps(e, Rect::new(96.0, 96.0, 12.0, 12.0)), "the hitbox's corner");
        assert!(ellipse_overlaps(e, Rect::new(108.0, 108.0, 12.0, 12.0)), "inside, near the corner");
        assert!(ellipse_overlaps(e, Rect::new(0.0, 0.0, 400.0, 400.0)), "all around it");
        // An ellipse twice as wide as deep.
        let wide = Rect::new(0.0, 0.0, 128.0, 64.0);
        assert!(ellipse_overlaps(wide, Rect::new(120.0, 28.0, 20.0, 8.0)) && !ellipse_overlaps(wide, Rect::new(110.0, 0.0, 8.0, 6.0)));
        // A line through it, one past it beside the corner, one ending before it.
        assert!(segment_crosses_ellipse(vec2(80.0, 148.0), vec2(220.0, 148.0), e));
        assert!(!segment_crosses_ellipse(vec2(90.0, 120.0), vec2(120.0, 90.0), e), "across the corner");
        assert!(!segment_crosses_ellipse(vec2(60.0, 148.0), vec2(99.0, 148.0), e));
    }

    #[test]
    fn feet_round_trip() {
        let ts = 32.0;
        for t in [(0, 0), (3, 7), (-2, 5), (1023, 1023)] {
            assert_eq!(feet_tile(feet_spot(t, ts), ts), t);
        }
        // A position exactly on a tile line belongs to the tile above it; one pixel below it
        // belongs to the tile below.
        assert_eq!(feet_tile(vec2(48.0, 64.0), ts), (1, 1));
        assert_eq!(feet_tile(vec2(48.0, 65.0), ts), (1, 2));
        assert_eq!(feet_tile(vec2(48.0, 63.0), ts), (1, 1));
        assert_eq!(feet_spot((2, 3), ts), vec2(80.0, 127.0));
    }

    #[test]
    fn snapping() {
        let ts = 32.0;
        // Odd widths stand on the tile's centre, even ones on the nearest tile edge.
        assert_eq!(snap_feet(vec2(70.0, 100.0), 1, ts), vec2(80.0, 127.0));
        assert_eq!(snap_feet(vec2(70.0, 100.0), 3, ts), vec2(80.0, 127.0));
        assert_eq!(snap_feet(vec2(70.0, 100.0), 2, ts), vec2(64.0, 127.0));
        assert_eq!(snap_feet(vec2(90.0, 100.0), 2, ts), vec2(96.0, 127.0));
        // The centre of tile x snaps a 2-wide prop onto tiles x and x + 1.
        let p = snap_feet(feet_spot((4, 2), ts) - vec2(0.0, ts / 2.0), 2, ts);
        assert_eq!(p, vec2(160.0, 95.0));
    }

    #[test]
    fn line_walk() {
        let ts = 32.0;
        // Straight right through three tiles; the start tile isn't listed, the end tile is last.
        let t: Vec<TilePos> = line_tiles(vec2(10.0, 10.0), vec2(100.0, 10.0), ts).collect();
        assert_eq!(t, [(1, 0), (2, 0), (3, 0)]);
        // A steep line that crosses x = 32 (at y = 22) before y = 32 passes through (1, 0).
        let t: Vec<TilePos> = line_tiles(vec2(28.0, 4.0), vec2(36.0, 40.0), ts).collect();
        assert_eq!(t, [(1, 0), (1, 1)]);
        // Exactly through a corner: the diagonal tile.
        let t: Vec<TilePos> = line_tiles(vec2(16.0, 16.0), vec2(48.0, 48.0), ts).collect();
        assert_eq!(t, [(1, 1)]);
        // Same tile: nothing. Backwards works too.
        assert_eq!(line_tiles(vec2(1.0, 1.0), vec2(20.0, 20.0), ts).count(), 0);
        let t: Vec<TilePos> = line_tiles(vec2(100.0, 10.0), vec2(10.0, 10.0), ts).collect();
        assert_eq!(t, [(2, 0), (1, 0), (0, 0)]);
    }

    #[test]
    fn rect_tiles() {
        let ts = 32.0;
        let tiles: Vec<TilePos> = tiles_of_rect(Rect::new(30.0, 60.0, 4.0, 4.0), ts).collect();
        assert_eq!(tiles, [(0, 1), (1, 1)]);
        // Ending exactly on a tile line doesn't reach the next tile.
        let tiles: Vec<TilePos> = tiles_of_rect(Rect::new(32.0, 32.0, 32.0, 32.0), ts).collect();
        assert_eq!(tiles, [(1, 1)]);
        assert_eq!(tile_rect((2, 1), ts), Rect::new(64.0, 32.0, 32.0, 32.0));
    }
}
