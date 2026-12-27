//! The doorways of an uneven box building ([`Doorway`]): the wall is open where a door of its own is, the door's picture stands
//! upright and straight a little way in ([`DEEP`]), and the reveal, the wall's thickness round it, runs from it out to the wall
//! however that bends. (A straight building's doors, [`super::look::Look::plain`], are pictures on its wall; a round one's are
//! set in by `Builder::recess`.)

use super::field::Field;
use super::*;

/// How far behind the straight wall's face a door stands (units: 3 world pixels). A prop that is such a door
/// (`scripts/art/props/house_doors.py`) stands as deep.
pub(super) const DEEP: f32 = 3.0 / U;
/// How much smaller than its picture the opening is on each side (units): the picture's edge lies behind the wall.
const LAP: f32 = 0.5 / U;
/// The pieces of a round top's half.
const ARC: usize = 7;

/// A door in a wall that starts (seen from outside, on its left) at `start` and runs along `dir`.
#[derive(Clone)]
pub(super) struct Doorway {
    start: Vec3,
    dir: Vec3,
    n: Vec3,
    /// Along the wall from `start` and up (units).
    u0: f32,
    u1: f32,
    top: f32,
    arched: bool,
}

impl Doorway {
    /// The doorway of door `op` whose left edge is `u0` along the wall.
    pub(super) fn of(op: &crate::defs::Opening, start: Vec3, dir: Vec3, u0: f32) -> Doorway {
        let (w, h) = (op.size[0].max(1.0) / U, op.size[1].max(1.0) / U);
        Doorway { start, dir, n: dir.cross(Vec3::Y), u0: u0 + LAP, u1: u0 + w - LAP, top: h - LAP, arched: op.arched }
    }

    /// Its outline from the ground up: heights, and how far in from either side it is there.
    fn rows(&self) -> Vec<(f32, f32)> {
        if !self.arched {
            return vec![(0.0, 0.0), (self.top, 0.0)];
        }
        let r = ((self.u1 - self.u0) / 2.0).min(self.top);
        let mut rows = vec![(0.0, 0.0)];
        rows.extend((0..=ARC).map(|i| {
            let (s, c) = (std::f32::consts::FRAC_PI_2 * i as f32 / ARC as f32).sin_cos();
            (self.top - r + r * s, r * (1.0 - c))
        }));
        rows.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4);
        rows
    }

    /// The wall's point `u` along and `y` up.
    fn on(&self, u: f32, y: f32) -> Vec3 {
        self.start + self.dir * u + Vec3::Y * y
    }

    /// How near point `p` of the straight building is to it (1: at it, 0: well away): masons build straight round a door.
    pub(super) fn near(&self, p: Vec3) -> f32 {
        let q = p - self.start;
        let u = q.dot(self.dir);
        let away = (self.u0 - u).max(u - self.u1).max(0.0).hypot((p.y - self.top).max(0.0)).hypot(q.dot(self.n));
        1.0 - field::smooth(0.05, 0.9, away)
    }
}

impl Builder<'_> {
    /// The wall from `start` along `dir`, `len` long, between heights `y0` and `y1`, as [`Builder::face`] makes it, open where the
    /// `doors` in it are (from the left).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wall_round(&mut self, start: Vec3, dir: Vec3, len: f32, (y0, y1): (f32, f32), cell: usize, hidden: bool, doors: &[Doorway]) {
        let origin = start + Vec3::Y * y0;
        let piece = |b: &mut Self, (a0, a1): (f32, f32), (b0, b1): (f32, f32), lo: f32, hi: f32| {
            // (Between `a0` and `a1` along it at height `lo`, `b0` and `b1` at `hi`.)
            if hi - lo > 1e-4 && (a1 - a0 > 1e-4 || b1 - b0 > 1e-4) {
                let at = |u: f32, y: f32| start + dir * u + Vec3::Y * y;
                let mut p = vec![at(a0, lo)];
                p.extend((a1 - a0 > 1e-4).then(|| at(a1, lo)));
                p.extend((b1 - b0 > 1e-4).then(|| at(b1, hi)));
                p.push(at(b0, hi));
                b.face(&p, origin, cell, hidden);
            }
        };
        let mut from = 0.0f32;
        for d in doors {
            piece(self, (from, d.u0), (from, d.u0), y0, y1);
            for w in d.rows().windows(2) {
                let ((ya, ia), (yb, ib)) = (w[0], w[1]);
                let (lo, hi) = (ya.max(y0), yb.min(y1));
                if hi <= lo {
                    continue;
                }
                let inset = |y: f32| ia + (ib - ia) * (y - ya) / (yb - ya);
                piece(self, (d.u0, d.u0 + inset(lo)), (d.u0, d.u0 + inset(hi)), lo, hi);
                piece(self, (d.u1 - inset(lo), d.u1), (d.u1 - inset(hi), d.u1), lo, hi);
            }
            piece(self, (d.u0, d.u1), (d.u0, d.u1), d.top.max(y0), y1);
            from = d.u1;
        }
        piece(self, (from, len), (from, len), y0, y1);
    }

    /// The reveal of door `d`: from the wall as `field` bends it back to where the door stands, the wall's picture `cells` (below the
    /// base's height, above it) on it.
    pub(super) fn reveal(&mut self, d: &Doorway, field: &Field, cells: (usize, usize), base: f32) {
        let rows = d.rows();
        let mid = (d.u0 + d.u1) / 2.0;
        // The outline as points (along, up), up its left side, over its top and down its right one.
        let left: Vec<(f32, f32)> = rows.iter().map(|r| (d.u0 + r.1, r.0)).collect();
        let line: Vec<(f32, f32)> = left.iter().copied().chain(left.iter().rev().map(|p| (2.0 * mid - p.0, p.1))).collect();
        for w in line.windows(2) {
            let (a, b) = (vec2(w[0].0, w[0].1), vec2(w[1].0, w[1].1));
            let length = (b - a).length();
            if length < 1e-4 {
                continue;
            }
            // (Into the opening: to the right of the way round it.)
            let t = (b - a) / length;
            let n = d.dir * t.y - Vec3::Y * t.x;
            let steps = (length / 0.2).ceil().max(1.0) as usize;
            for k in 0..steps {
                let (p, q) = (a.lerp(b, k as f32 / steps as f32), a.lerp(b, (k + 1) as f32 / steps as f32));
                let cell = if (p.y + q.y) / 2.0 < base { cells.0 } else { cells.1 };
                let size = self.atlas.cells[cell].1.max(Vec2::splat(1e-3));
                let along = p.distance(q) / size.y;
                let v0 = (length * k as f32 / steps as f32 / size.y).fract().min((1.0 - along).max(0.0));
                let u = |deep: f32| 0.35 + (deep / size.x).min(0.6);
                let corner = |c: Vec2, v: f32| {
                    let straight = d.on(c.x, c.y);
                    let (out, back) = (field.at(straight), straight - d.n * (DEEP + 0.01));
                    let deep = (out - back).dot(d.n).max(0.0);
                    ((out, self.atlas.uv(cell, vec2(u(deep), v))), (back, self.atlas.uv(cell, vec2(u(0.0), v))))
                };
                let ((o0, b0), (o1, b1)) = (corner(p, v0), corner(q, v0 + along));
                let from = self.mesh.vertices.len();
                self.mesh.push(&[o0, b0, b1, o1], n);
                // (In the wall's own shade: darker than its face, darkest at the door.)
                for (v, c) in self.mesh.vertices[from..].iter_mut().zip([215u8, 150, 150, 215]) {
                    v.color = [c, c, c, 255];
                }
            }
        }
    }
}
