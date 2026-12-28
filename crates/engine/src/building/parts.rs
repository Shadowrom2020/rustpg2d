//! What a style builds onto a building ([`dress`], [`dress_round`]): timber frames, stones, buttresses, bare places, sills
//! and shutters, ivy, dormers, a turret, a bay window, a roof over the door, crooked chimneys. Added to the straight mesh
//! as flat boxes and quads, before the field bends it all ([`field`]).

use super::field::{hash, noise};
use super::look::{Look, TURRET_FROM};
use super::*;
use crate::defs::TimberFrame;

/// The parts' cells, counted from the first ([`Look::pictures`]).
const BEAM: usize = 0;
const STONE: usize = 1;
const BOARDS: usize = 2;
const IVY: usize = 3;
const PATCH: usize = 4;
const TRIM: usize = 5;
const WINDOW: usize = 6;
pub(super) const UPPER: usize = 7;
/// (Not a picture of its own: the stone's, coloured, a chimney's clay pot.)
const POT: usize = usize::MAX;

/// A run of numbers (0..1) that is the same for the same seed.
struct Rng(std::cell::Cell<u32>);
impl Rng {
    fn f(&self) -> f32 {
        let next = self.0.get().wrapping_mul(1664525).wrapping_add(1013904223);
        self.0.set(next);
        ((next >> 8) & 0xFFFF) as f32 / 65535.0
    }
    fn to(&self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn chance(&self, p: f32) -> bool {
        self.f() < p
    }
}

/// A wall as its parts are put on it: point (along from its left end, up, out).
#[derive(Clone, Copy)]
pub(super) struct Wall {
    pub(super) start: Vec3,
    pub(super) dir: Vec3,
    pub(super) n: Vec3,
    pub(super) len: f32,
    pub(super) side: WallSide,
}
impl Wall {
    fn p(&self, u: f32, y: f32, out: f32) -> Vec3 {
        self.start + self.dir * u + Vec3::Y * y + self.n * out
    }

    /// The view shows it (unturned).
    pub(super) fn seen(&self) -> bool {
        matches!(self.side, WallSide::South | WallSide::East)
    }
}

/// The four walls of footprint `hitbox`: south, east, north, west.
pub(super) fn walls(hitbox: [f32; 2]) -> [Wall; 4] {
    let (w, d) = (hitbox[0].max(8.0) / U, hitbox[1].max(8.0) / U);
    let (hw, hd) = (w / 2.0, d / 2.0);
    [
        Wall { start: vec3(-hw, 0.0, hd), dir: Vec3::X, n: Vec3::Z, len: w, side: WallSide::South },
        Wall { start: vec3(hw, 0.0, hd), dir: -Vec3::Z, n: Vec3::X, len: d, side: WallSide::East },
        Wall { start: vec3(hw, 0.0, -hd), dir: -Vec3::X, n: -Vec3::Z, len: w, side: WallSide::North },
        Wall { start: vec3(-hw, 0.0, -hd), dir: Vec3::Z, n: -Vec3::X, len: d, side: WallSide::West },
    ]
}

/// A door or window on a wall (units along it and up).
#[derive(Clone, Copy)]
pub(super) struct Hole {
    pub(super) u0: f32,
    pub(super) u1: f32,
    pub(super) y0: f32,
    pub(super) y1: f32,
    pub(super) door: bool,
    /// Its place among the openings.
    pub(super) i: usize,
}

/// The openings on wall `w`, without those a turret hides.
pub(super) fn holes(shape: &BuildingShape, w: &Wall, look: &Look) -> Vec<Hole> {
    let hitbox = if matches!(w.side, WallSide::South | WallSide::North) { [w.len * U, 0.0] } else { [0.0, w.len * U] };
    shape
        .openings
        .iter()
        .enumerate()
        .filter(|(_, o)| o.side == w.side && !shape.round && !look.hides(shape, hitbox, o))
        .map(|(i, o)| {
            let m = if matches!(w.side, WallSide::South | WallSide::West) { o.at / U } else { w.len - o.at / U };
            let half = o.size[0] / U / 2.0;
            Hole { u0: m - half, u1: m + half, y0: o.sill.max(0.0) / U, y1: (o.sill.max(0.0) + o.size[1]) / U, door: o.sill <= 0.0, i }
        })
        .collect()
}

fn tint(c: f32) -> [u8; 4] {
    let c = (c.clamp(0.0, 1.0) * 255.0) as u8;
    [c, c, c, 255]
}

struct Dress<'a, 'b> {
    b: &'a mut Builder<'b>,
    /// The first of the parts' cells.
    cell: usize,
    r: Rng,
}

impl Dress<'_, '_> {
    /// A quad whose corners go round it, with the part of picture `cell` from `lo` to `hi` (0..1).
    fn quad(&mut self, p: [Vec3; 4], cell: usize, lo: Vec2, hi: Vec2, n: Vec3, c: [u8; 4]) {
        let uv = [vec2(lo.x, lo.y), vec2(hi.x, lo.y), vec2(hi.x, hi.y), vec2(lo.x, hi.y)].map(|f| self.b.atlas.uv(cell, f));
        let from = self.b.mesh.vertices.len();
        self.b.mesh.push(&[(p[0], uv[0]), (p[1], uv[1]), (p[2], uv[2]), (p[3], uv[3])], n);
        for v in &mut self.b.mesh.vertices[from..] {
            v.color = c;
        }
    }

    /// The window in dormers, turrets and bays, from `a` (its bottom left) `w` along and `h` up, lit at night.
    fn window(&mut self, a: Vec3, w: Vec3, h: Vec3, n: Vec3, picture: &TextureRef) {
        self.b.rigid.push(Rigid { p: [a, a + w, a + w + h, a + h], n, cell: self.cell + WINDOW, set_in: false, lit: Some(picture.clone()).filter(|p| !p.is_empty()) });
    }

    /// A length of wood from `a` to `b`, `side` and `up` its half widths, its grain along it.
    fn beam(&mut self, a: Vec3, b: Vec3, side: Vec3, up: Vec3, cell: usize, c: f32) {
        let len = (b - a).length();
        let (u0, v0) = (self.r.to(0.0, (1.0 - len / 4.0).max(0.0)), self.r.to(0.0, 0.7));
        let hi = |w: f32| vec2((u0 + len / 4.0).min(1.0), v0 + w.min(0.3));
        let (ns, nu) = (side.normalize_or_zero(), up.normalize_or_zero());
        let (w, h) = (side.length() * 2.0, up.length() * 2.0);
        let lo = vec2(u0, v0);
        let c = c * self.r.to(0.86, 1.0);
        self.quad([a - side + up, b - side + up, b + side + up, a + side + up], cell, lo, hi(w), nu, tint(c));
        self.quad([a - side - up, b - side - up, b + side - up, a + side - up], cell, lo, hi(w), -nu, tint(c * 0.7));
        self.quad([a + side - up, b + side - up, b + side + up, a + side + up], cell, lo, hi(h), ns, tint(c * 0.92));
        self.quad([a - side - up, b - side - up, b - side + up, a - side + up], cell, lo, hi(h), -ns, tint(c * 0.92));
        let d = (b - a).normalize_or_zero();
        for (p, n) in [(a, -d), (b, d)] {
            self.quad([p - side - up, p + side - up, p + side + up, p - side + up], cell, lo, lo + vec2(0.08, 0.2), n, tint(c * 0.8));
        }
    }

    /// A timber of a frame on wall `w` from (u, y) to (u, y), `wide` across.
    fn timber(&mut self, w: &Wall, a: (f32, f32), b: (f32, f32), wide: f32) {
        let (p, q) = (w.p(a.0, a.1, 0.02), w.p(b.0, b.1, 0.02));
        let side = (q - p).cross(w.n).normalize_or_zero() * wide / 2.0;
        self.beam(p, q, side, w.n * 0.05, self.cell + BEAM, 1.0);
    }

    /// A rough stone standing out of wall `w`: its middle, its size, how far out.
    fn stone(&mut self, w: &Wall, u: f32, y: f32, size: Vec2, out: f32) {
        let (hx, hy) = (size.x / 2.0, size.y / 2.0);
        let corner = |sx: f32, sy: f32, k: f32, o: f32| {
            let (jx, jy) = (self.r.to(-0.16, 0.16), self.r.to(-0.16, 0.16));
            w.p(u + (sx + jx) * hx * k, (y + (sy + jy) * hy * k).max(-0.02), o)
        };
        let o = [corner(-1.0, -1.0, 1.0, -0.03), corner(1.0, -1.0, 1.0, -0.03), corner(1.0, 1.0, 1.0, -0.03), corner(-1.0, 1.0, 1.0, -0.03)];
        let i = [corner(-1.0, -1.0, 0.66, out), corner(1.0, -1.0, 0.66, out), corner(1.0, 1.0, 0.66, out), corner(-1.0, 1.0, 0.66, out)];
        let lo = vec2(self.r.to(0.0, 0.7), self.r.to(0.0, 0.7));
        let hi = lo + vec2(size.x.min(1.0) * 0.3, size.y.min(1.0) * 0.3);
        let c = self.r.to(0.74, 1.0);
        let col = |k: f32, warm: f32| [(255.0 * (c * k * (1.0 + warm)).min(1.0)) as u8, (255.0 * (c * k).min(1.0)) as u8, (255.0 * (c * k * (1.0 - warm)).min(1.0)) as u8, 255];
        let warm = self.r.to(-0.04, 0.08);
        let cell = self.cell + STONE;
        self.quad(i, cell, lo, hi, w.n, col(1.0, warm));
        for k in 0..4 {
            let l = (k + 1) % 4;
            let dir = [-Vec3::Y, w.dir, Vec3::Y, -w.dir][k];
            self.quad([o[k], o[l], i[l], i[k]], cell, lo, hi, (dir + w.n * 0.8).normalize_or_zero(), col([0.55, 0.85, 1.0, 0.8][k], warm));
        }
    }

    /// An upright block with its middle at `m`, `half` its half sizes, of part picture `part`.
    fn block(&mut self, m: Vec3, half: Vec3, part: usize) {
        let cell = self.cell + if part == POT { STONE } else { part };
        let c = self.r.to(0.76, 1.0);
        for (n, t, u) in [(Vec3::Z, Vec3::X, Vec3::Y), (Vec3::X, -Vec3::Z, Vec3::Y), (-Vec3::Z, -Vec3::X, Vec3::Y), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, -Vec3::Z)] {
            let (o, a, b) = (m + n * (n * half).length(), t * (t * half).length(), u * (u * half).length());
            let j = || self.r.to(0.94, 1.04);
            let p = [o - a * j() - b, o + a * j() - b, o + a * j() + b, o - a * j() + b];
            let lo = vec2(self.r.to(0.0, 0.7), self.r.to(0.0, 0.7));
            let colour = if part == POT {
                let k = if n.y > 0.5 { 0.3 } else { 1.0 };
                [(200.0 * k) as u8, (112.0 * k) as u8, (78.0 * k) as u8, 255]
            } else {
                tint(if n.y > 0.5 { c * 0.45 } else { c })
            };
            self.quad(p, cell, lo, lo + vec2(0.28, 0.16), n, colour);
        }
    }

    /// A tuft of ivy round `c` on a wall whose way along is `dir` and out is `n`.
    fn tuft(&mut self, c: Vec3, dir: Vec3, n: Vec3, s: f32) {
        let a = self.r.to(0.0, std::f32::consts::TAU);
        let (e1, e2) = (dir * a.cos() + Vec3::Y * a.sin(), Vec3::Y * a.cos() - dir * a.sin());
        let lean = n * self.r.to(-0.05, 0.05);
        let shade = self.r.to(0.7, 1.0);
        self.quad([c - e1 * s - e2 * s, c + e1 * s - e2 * s + lean, c + e1 * s + e2 * s + lean, c - e1 * s + e2 * s], self.cell + IVY, Vec2::ZERO, Vec2::ONE, (n + Vec3::Y * 0.35).normalize(), tint(shade));
    }
}

/// The stretches of a wall `len` long at height `y` that no opening breaks.
fn spans(len: f32, holes: &[Hole], y: f32) -> Vec<(f32, f32)> {
    let mut cuts: Vec<(f32, f32)> = holes.iter().filter(|q| q.y0 < y && y < q.y1).map(|q| (q.u0, q.u1)).collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut u = 0.0;
    for (a, b) in cuts {
        if a > u + 0.05 {
            out.push((u, a));
        }
        u = u.max(b);
    }
    if u < len - 0.05 {
        out.push((u, len));
    }
    out
}

/// A box building being dressed: its measures (units) and where its roof is.
struct House<'a> {
    look: &'a Look,
    shape: &'a BuildingShape,
    roof: Roof,
    /// Half the footprint along the ridge and across it.
    la: f32,
    lb: f32,
}

impl House<'_> {
    /// The point `a` along the ridge, `b` across it (positive on the side the view shows), `y` up.
    fn at(&self, a: f32, y: f32, b: f32) -> Vec3 {
        if self.roof.along_x {
            vec3(a, y, b)
        } else {
            vec3(b, y, -a)
        }
    }

    /// The highest something on wall `w` can reach `out` from it without coming through the eaves.
    fn under_eaves(&self, w: &Wall, out: f32) -> f32 {
        let eaves = self.roof.along_x == matches!(w.side, WallSide::South | WallSide::North) || self.roof.kind != RoofKind::Gable;
        self.roof.h - if eaves { self.roof.k * out + 0.06 } else { 0.0 }
    }
}

/// Adds the parts of `look` to box building `shape`, its mesh still straight.
pub(super) fn dress(b: &mut Builder, look: &Look, shape: &BuildingShape, hitbox: [f32; 2], first_part: usize) {
    let (w, d) = (hitbox[0].max(8.0) / U, hitbox[1].max(8.0) / U);
    let (h, o, k) = (shape.height.max(8.0) / U, shape.overhang.max(0.0) / U, shape.pitch.max(0.0));
    let along_x = ridge_along_x(shape, hitbox[0], hitbox[1]);
    let (la, lb) = if along_x { (w / 2.0, d / 2.0) } else { (d / 2.0, w / 2.0) };
    let house = House { look, shape, roof: Roof { kind: roof_of(shape), along_x, w, d, h, k, o }, la, lb };
    let mut x = Dress { b, cell: first_part, r: Rng(std::cell::Cell::new(look.seed ^ 0x5bd1e995)) };
    for wl in &walls(hitbox) {
        let holes = holes(shape, wl, look);
        x.frame(&house, wl, &holes);
        x.stones(&house, wl, &holes);
        if !look.patch.is_empty() && wl.seen() {
            x.patches(&house, wl, &holes);
        }
        if look.frames {
            x.sills(&house, wl, &holes);
        }
        if look.ivy && wl.seen() {
            x.ivy(&house, wl, &holes);
        }
        if look.buttresses && wl.seen() {
            x.buttresses(&house, wl, &holes);
        }
        if look.porch && wl.seen() {
            x.porch(&house, wl, &holes);
        }
        if let Some(q) = look.bay.and_then(|i| holes.iter().find(|q| q.i == i)) {
            x.bay(&house, wl, q);
        }
    }
    if matches!(house.roof.kind, RoofKind::Gable | RoofKind::Hip) && shape.joins.is_empty() {
        x.ridge(&house);
        if look.style.rafters && o > 0.1 {
            x.rafters(&house);
        }
        x.dormers(&house);
    }
    if look.chimneys > 0.0 {
        x.chimneys(&house);
    }
    if let Some(rad) = look.turret {
        x.turret(&house, rad);
    }
}

impl Dress<'_, '_> {
    /// The timber frame on wall `wl`: posts, rails, braces; the beams under a storey that stands out; the gable's.
    fn frame(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let (h, k) = (s.roof.h, s.roof.k);
        let look = s.look;
        let askew = 0.10 * look.style.lean.max(0.3) * look.uneven.max(0.2);
        let gable = s.roof.kind == RoofKind::Gable && (s.roof.along_x == matches!(wl.side, WallSide::East | WallSide::West));
        // (The beams' ends under an overhanging storey, and its girder: with a frame or without.)
        if let Some((y, out)) = look.storey {
            let n = (wl.len / 0.55).round().max(2.0) as usize;
            for i in 0..=n {
                let u = (wl.len * i as f32 / n as f32).clamp(0.09, wl.len - 0.09);
                self.beam(wl.p(u, y - 0.1, -0.05), wl.p(u, y - 0.08, out + 0.07), wl.dir * 0.065, Vec3::Y * 0.075, self.cell + BEAM, 0.85);
            }
        }
        if look.frame == TimberFrame::None {
            return;
        }
        let free = |u0: f32, u1: f32, y0: f32, y1: f32| holes.iter().all(|q| u1 < q.u0 || u0 > q.u1 || y1 < q.y0 || y0 > q.y1);
        let bw = 0.17;
        let j = |x: &Dress, v: f32| v + x.r.to(-askew, askew);
        let base = s.shape.base_height / U;
        let floor = look.upper_from.map(|v| v + 0.07).filter(|v| *v > base);
        let bands: Vec<(f32, f32)> = match (look.frame, floor) {
            (TimberFrame::Upper, Some(f)) => vec![(f, h)],
            (TimberFrame::Upper, None) => vec![],
            (_, Some(f)) => vec![(base, f - 0.08), (f, h)],
            (_, None) => vec![(base, h)],
        };
        // (What ends under the roof stays below it, outside the wall too.)
        let top = s.under_eaves(wl, 0.1);
        for (lo, hi) in bands.into_iter().map(|(a, b)| (a, b.min(top))).filter(|b| b.1 - b.0 > 0.3) {
            let across: Vec<Hole> = holes.iter().filter(|q| q.y1 > lo && q.y0 < hi).copied().collect();
            // Its posts: the corners, beside each opening, and between where there is room.
            let mut us = vec![bw * 0.45, wl.len - bw * 0.45];
            for q in &across {
                us.extend([q.u0 - bw * 0.35, q.u1 + bw * 0.35]);
            }
            us.sort_by(f32::total_cmp);
            us.dedup_by(|a, b| (*a - *b).abs() < 0.3);
            let mut all = Vec::new();
            for p in us.windows(2) {
                all.push(p[0]);
                let gap = p[1] - p[0];
                let n = (gap / 1.25).round().max(1.0) as usize;
                if !across.iter().any(|q| p[0] < (q.u0 + q.u1) / 2.0 && (q.u0 + q.u1) / 2.0 < p[1]) {
                    all.extend((1..n).map(|i| p[0] + gap * i as f32 / n as f32));
                }
            }
            all.extend(us.last());
            for &u in &all {
                let (a, b) = (j(self, u), j(self, u));
                let edge = u < 0.2 || u > wl.len - 0.2;
                // (One beside a window stays beside it.)
                let still = edge || !free(a.min(b) - 0.06, a.max(b) + 0.06, lo, hi);
                let wide = if edge { bw * 1.25 } else { bw * self.r.to(0.75, 1.1) };
                // (A corner post under a gable stands a little past the corner, where the roof is lower than the wall's top.)
                let hi = if edge && gable { hi.min(h - 0.1 * k - 0.04) } else { hi };
                self.timber(wl, (if still { u } else { a }, lo), (if still { u } else { b }, hi), wide);
            }
            // Its sill and head, broken by the openings.
            for (y, wide) in [(lo + 0.05, bw), (hi - 0.06, bw)] {
                let (a, b) = (y, y + self.r.to(-askew, askew) * 0.4);
                for (p, q) in spans(wl.len, &across, y) {
                    self.timber(wl, (p, a), (q, b.min(hi - 0.04)), wide);
                }
            }
            let mid = lo + (hi - lo) * 0.52;
            for p in all.windows(2) {
                let (u0, u1) = (p[0] + 0.05, p[1] - 0.05);
                if !free(u0 + 0.05, u1 - 0.05, lo, hi) {
                    continue;
                }
                // (A slanting brace in some fields, a rail in others, a crossed pair in a few.)
                let pick = self.r.f();
                let slant = |x: &mut Dress, flip: bool, w: f32| {
                    let (a, b) = if flip { (u1, u0) } else { (u0, u1) };
                    x.timber(wl, (a, lo + 0.08), (b, hi - 0.1), w);
                };
                if pick < 0.55 {
                    slant(self, pick >= 0.3, bw * 0.8);
                } else if pick < 0.85 {
                    let (y, y2) = (j(self, mid), j(self, mid));
                    self.timber(wl, (u0, y), (u1, y2), bw * 0.8);
                } else {
                    slant(self, false, bw * 0.7);
                    slant(self, true, bw * 0.7);
                }
            }
        }
        // The gable's: a collar, a king post, a pair of struts, a timber along each slope.
        if gable {
            let (m, top) = (wl.len / 2.0, k * s.lb);
            let at = |u: f32| h + (top - (u - m).abs() * k);
            let (below, over) = (0.1 + 0.13 * k, 0.12);
            self.timber(wl, (m + self.r.f() * 0.04, h), (m, h + top - 0.3), bw);
            if top > 0.9 {
                let c = h + top * 0.42;
                let r = (top * 0.58) / k.max(0.1) - over;
                let end = (c + self.r.to(-0.04, 0.04)).min(at(m + r) - 0.12);
                self.timber(wl, (m - r, c), (m + r, end), bw * 0.9);
                self.timber(wl, (m - 0.08, c), (m - r * 0.8, h + 0.05), bw * 0.75);
                self.timber(wl, (m + 0.08, c), (m + r * 0.8, h + 0.05), bw * 0.75);
            }
            for e in [-1.0f32, 1.0] {
                let mut prev = m + e * m;
                for i in 1..=4 {
                    let u = m + e * m * (1.0 - i as f32 / 4.0);
                    self.timber(wl, (prev, at(prev) - below), (u, at(u) - below), bw);
                    prev = u;
                }
            }
        }
    }

    /// Stones along the foot of wall `wl`, a second course here and there, and larger ones at its corners.
    fn stones(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let (look, h) = (s.look, s.roof.h);
        let free = |u0: f32, u1: f32, y0: f32, y1: f32| holes.iter().all(|q| u1 < q.u0 || u0 > q.u1 || y1 < q.y0 || y0 > q.y1);
        let much = look.stones;
        if much > 0.0 {
            let door = |u0: f32, u1: f32| holes.iter().any(|q| q.door && u1 > q.u0 - 0.02 && u0 < q.u1 + 0.02);
            let mut tops: Vec<(f32, f32, f32)> = Vec::new();
            let mut u = 0.0;
            while u < wl.len - 0.05 {
                let sw = self.r.to(0.26, 0.62).min(wl.len - u);
                let sh = self.r.to(0.26, 0.42);
                let (u0, u1) = (u, u + sw);
                if !door(u0, u1) {
                    let out = self.r.to(0.05, 0.12);
                    self.stone(wl, (u0 + u1) / 2.0, sh / 2.0 - 0.03, vec2(sw * 1.02, sh), out);
                    tops.push((u0, u1, sh));
                }
                u = u1;
            }
            for course in 0..3 {
                let share = [0.85, 0.5, 0.25][course] * much;
                let mut next = Vec::new();
                for (u0, u1, y) in std::mem::take(&mut tops) {
                    let near = noise(vec3((u0 + wl.start.x) * 0.6, course as f32, wl.start.z * 3.0 + u0 * 0.6), look.seed) * 0.5 + 0.5;
                    let edge = if u0 < 0.3 || u1 > wl.len - 0.3 { 0.35 } else { 0.0 };
                    let sh = self.r.to(0.2, 0.32);
                    if near + edge > 1.0 - share && free(u0 - 0.03, u1 + 0.03, y, y + sh) {
                        let (du, sw, out) = (self.r.to(-0.05, 0.05), (u1 - u0) * self.r.to(0.8, 1.05), self.r.to(0.02, 0.07));
                        self.stone(wl, (u0 + u1) / 2.0 + du, y + sh / 2.0 - 0.02, vec2(sw, sh), out);
                        next.push((u0, u1, y + sh - 0.03));
                    }
                }
                tops = next;
            }
            // Single stones standing out of the plaster.
            let to = if look.frame == TimberFrame::Whole { 0.0 } else { look.upper_from.unwrap_or(h) - 0.35 };
            for _ in 0..(wl.len * much * 0.9) as usize {
                let (u, y) = (self.r.to(0.3, wl.len - 0.3), self.r.to(0.6, to.max(0.61)));
                let size = vec2(self.r.to(0.2, 0.36), self.r.to(0.14, 0.22));
                if to > 0.7 && free(u - 0.35, u + 0.35, y - 0.25, y + 0.25) {
                    self.stone(wl, u, y, size, 0.035);
                }
            }
        }
        // Corner stones, long and short in turn.
        if look.corner_stones {
            let to = look.upper_from.map_or(h - 0.1, |y| y - 0.05);
            for (end, e) in [(0.0, 1.0f32), (wl.len, -1.0)] {
                let mut y = 0.0;
                let mut i = usize::from(matches!(wl.side, WallSide::South | WallSide::North) != (end == 0.0));
                while y < to - 0.12 {
                    let sh = self.r.to(0.24, 0.34).min(to - y);
                    let sw = if i % 2 == 0 { self.r.to(0.5, 0.66) } else { self.r.to(0.26, 0.36) };
                    if free(end.min(end + e * sw), end.max(end + e * sw), y, y + sh) {
                        self.stone(wl, end + e * (sw / 2.0 - 0.05), y + sh / 2.0, vec2(sw, sh), 0.07);
                    }
                    y += sh;
                    i += 1;
                }
            }
        }
    }

    /// Bare places where the plaster fell.
    fn patches(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let free = |u0: f32, u1: f32, y0: f32, y1: f32| holes.iter().all(|q| u1 < q.u0 || u0 > q.u1 || y1 < q.y0 || y0 > q.y1);
        // (Below a frame's timbers; the size of the building decides how many.)
        let top = if s.look.frame == TimberFrame::None { s.under_eaves(wl, 0.05) } else { s.look.upper_from.unwrap_or(s.roof.h) - 0.05 };
        for _ in 0..(1 + (wl.len / 3.5) as usize) {
            for _ in 0..12 {
                let (sx, sy) = (self.r.to(0.7, 1.5), self.r.to(0.45, 0.9));
                let (u, y) = (self.r.to(0.1, (wl.len - sx - 0.1).max(0.11)), self.r.to(0.15, (top - sy - 0.05).max(0.16)));
                if free(u - 0.02, u + sx + 0.02, y, y + sy) && u + sx < wl.len && y + sy < top {
                    let (l, r) = if self.r.chance(0.5) { (1.0, 0.0) } else { (0.0, 1.0) };
                    let o = 0.025;
                    self.quad([wl.p(u, y, o), wl.p(u + sx, y, o), wl.p(u + sx, y + sy, o), wl.p(u, y + sy, o)], self.cell + PATCH, vec2(l, 0.0), vec2(r, 1.0), wl.n, [255; 4]);
                    break;
                }
            }
        }
    }

    /// Sills, lintels, steps and shutters round the openings that have no frame in their picture.
    fn sills(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let (look, trim) = (s.look, self.cell + TRIM);
        let bare = |i: usize| look.style.framed.contains(&s.shape.openings[i].picture);
        let shuttered = |q: &Hole| !look.shutters.is_empty() && !q.door && bare(q.i) && look.bay != Some(q.i) && hash(q.i as i32, 3, 1, look.seed) > -0.55;
        for q in holes {
            if look.bay == Some(q.i) {
                continue;
            }
            if q.door {
                // (A door's step.)
                self.beam(wl.p(q.u0 - 0.1, 0.03, 0.13), wl.p(q.u1 + 0.1, 0.03, 0.13), Vec3::Y * 0.05, wl.n * 0.13, self.cell + STONE, 0.95);
                self.beam(wl.p(q.u0 + 0.02, 0.03, -0.06), wl.p(q.u1 - 0.02, 0.03, -0.06), Vec3::Y * 0.045, wl.n * 0.08, self.cell + STONE, 0.8);
            }
            if !bare(q.i) {
                continue;
            }
            let y = q.y1 + 0.05;
            if y + 0.11 < s.under_eaves(wl, 0.1) {
                let slant = self.r.to(-0.03, 0.03);
                self.beam(wl.p(q.u0 - 0.12, y, 0.03), wl.p(q.u1 + 0.12, y + slant, 0.03), Vec3::Y * 0.075, wl.n * 0.07, trim, 0.9);
            }
            if q.door {
                continue;
            }
            self.beam(wl.p(q.u0 - 0.08, q.y0 - 0.02, 0.05), wl.p(q.u1 + 0.08, q.y0 - 0.02, 0.05), Vec3::Y * 0.045, wl.n * 0.09, trim, 0.95);
            if !shuttered(q) || q.y1 > s.under_eaves(wl, 0.1) {
                continue;
            }
            // The room each side has: to the wall's end, a door or window beside it, half of it when that has shutters too.
            let room = |right: bool| {
                let mut room = if right { wl.len - q.u1 } else { q.u0 } - 0.06;
                for n in holes.iter().filter(|n| n.i != q.i && n.y0 < q.y1 && n.y1 > q.y0) {
                    let gap = if right { n.u0 - q.u1 } else { q.u0 - n.u1 };
                    if gap > -0.01 {
                        room = room.min(if shuttered(n) { gap / 2.0 } else { gap } - 0.05);
                    }
                }
                room - 0.05
            };
            let sw = ((q.u1 - q.u0) * 0.46).min(0.4);
            for right in [false, true] {
                let sw = sw.min(room(right));
                if sw < 0.16 {
                    continue;
                }
                let (a, b) = if right { (q.u1 + 0.05, q.u1 + 0.05 + sw) } else { (q.u0 - 0.05 - sw, q.u0 - 0.05) };
                // (Hung a little askew.)
                let (tilt, open) = (self.r.to(-0.05, 0.05), self.r.to(0.05, 0.12));
                let (y0, y1) = (q.y0 + 0.02, q.y1 - 0.02);
                let cell = self.cell + BOARDS;
                let u0 = self.r.to(0.0, 0.8);
                self.quad([wl.p(a, y0 + tilt, open), wl.p(b, y0 - tilt, open), wl.p(b, y1 - tilt, open), wl.p(a, y1 + tilt, open)], cell, vec2(u0, 0.0), vec2(u0 + 0.14, 0.3), wl.n, [255; 4]);
                for y in [y0 + 0.13, y1 - 0.13] {
                    self.beam(wl.p(a, y + tilt, open + 0.01), wl.p(b, y - tilt, open + 0.01), Vec3::Y * 0.035, wl.n * 0.02, cell, 0.75);
                }
            }
        }
    }

    /// Ivy climbing wall `wl` from its foot.
    fn ivy(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let h = s.roof.h;
        let foot = if wl.side == WallSide::South { self.r.to(0.0, 0.25) } else { self.r.to(0.25, 0.9) } * wl.len;
        for _ in 0..34 {
            let y = self.r.f().powf(0.8) * h * 0.9;
            let spread = 1.75 * (0.45 + 0.55 * (1.0 - y / h).max(0.0) + 0.3 * noise(vec3(y * 1.4, 0.0, 0.0), s.look.seed ^ 5));
            let u = foot + self.r.to(-1.0, 1.0) * self.r.f().sqrt() * spread;
            let size = self.r.to(0.28, 0.5);
            let k = size * 0.45;
            let out = self.r.to(0.07, 0.16);
            // (Whole under the eaves: a sprig came through the roof.)
            if u < 0.05 || u > wl.len - 0.05 || y + size * 1.3 > s.under_eaves(wl, out + 0.05) || holes.iter().any(|q| u + k > q.u0 && u - k < q.u1 && y + k > q.y0 && y - k < q.y1) {
                continue;
            }
            self.tuft(wl.p(u, y.max(0.1), out), wl.dir, wl.n, size);
        }
    }

    /// Buttresses of rough stone along wall `wl`.
    fn buttresses(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let h = s.look.upper_from.unwrap_or(s.roof.h);
        let n = (wl.len / 2.6).round().max(1.0) as usize;
        for i in 0..=n {
            let u = (wl.len * i as f32 / n as f32).clamp(0.2, wl.len - 0.2);
            if holes.iter().any(|q| u + 0.26 > q.u0 && u - 0.26 < q.u1 && q.y0 < h * 0.8) {
                continue;
            }
            let mut y = 0.0;
            while y < h * 0.72 {
                let sh = self.r.to(0.24, 0.34);
                let out = 0.36 * (1.0 - y / (h * 0.8)) + 0.06;
                let (du, sw) = (self.r.to(-0.02, 0.02), self.r.to(0.42, 0.52));
                self.stone(wl, u + du, y + sh / 2.0, vec2(sw, sh * 1.12), out);
                y += sh;
            }
        }
    }

    /// A small roof on two brackets over the door of wall `wl`.
    fn porch(&mut self, s: &House, wl: &Wall, holes: &[Hole]) {
        let Some(q) = holes.iter().filter(|q| q.door && q.u1 - q.u0 < 1.6).max_by(|a, b| a.y1.total_cmp(&b.y1)) else { return };
        let top = (q.y1 + 0.46).min(s.look.upper_from.map_or(s.under_eaves(wl, 0.3), |y| y - 0.18));
        let (l, r, out) = (q.u0 - 0.24, q.u1 + 0.24, 0.6);
        let front = top - 0.3;
        // (No window where it meets the wall.)
        if front < q.y1 + 0.02 || l < 0.02 || r > wl.len - 0.02 || holes.iter().any(|w| w.i != q.i && w.u1 > l && w.u0 < r && w.y0 < top + 0.05 && w.y1 > front - 0.2) {
            return;
        }
        let (roof, trim) = (CELLS.1, self.cell + TRIM);
        let sag = self.r.to(-0.05, 0.05);
        let n = (wl.n * 0.3 + Vec3::Y).normalize();
        self.quad([wl.p(l, front + sag, out), wl.p(r, front - sag, out), wl.p(r, top, 0.0), wl.p(l, top, 0.0)], roof, vec2(0.1, 0.02), vec2(0.1 + (r - l) * 0.25, 0.27), n, tint(0.95));
        self.quad([wl.p(l, front + sag - 0.05, out), wl.p(r, front - sag - 0.05, out), wl.p(r, top - 0.05, 0.0), wl.p(l, top - 0.05, 0.0)], trim, Vec2::ZERO, vec2(0.4, 0.3), -n, tint(0.55));
        self.beam(wl.p(l - 0.03, front + sag - 0.03, out), wl.p(r + 0.03, front - sag - 0.03, out), Vec3::Y * 0.05, wl.n * 0.04, trim, 0.95);
        for u in [l + 0.08, r - 0.08] {
            self.beam(wl.p(u, top - 0.06, 0.0), wl.p(u, front - 0.05, out - 0.02), wl.dir * 0.04, Vec3::Y * 0.045, trim, 0.85);
            self.beam(wl.p(u, front - 0.5, 0.02), wl.p(u, front - 0.08, out * 0.75), wl.dir * 0.045, Vec3::Y * 0.045, trim, 0.85);
        }
    }

    /// Window `q` of wall `wl` standing out as a bay on corbels, with a little roof.
    fn bay(&mut self, s: &House, wl: &Wall, q: &Hole) {
        let (l, r, out) = (q.u0 - 0.14, q.u1 + 0.14, 0.34);
        let (y0, y1) = (q.y0 - 0.2, (q.y1 + 0.1).min(s.under_eaves(wl, out) - 0.24));
        let back = (y1 + 0.3).min(s.under_eaves(wl, 0.02));
        let (wall, beam) = (self.cell + UPPER, self.cell + BEAM);
        self.quad([wl.p(l, y0, out), wl.p(r, y0, out), wl.p(r, y1, out), wl.p(l, y1, out)], wall, vec2(0.1, 0.1), vec2(0.35, 0.4), wl.n, [255; 4]);
        for (u, n) in [(l, -wl.dir), (r, wl.dir)] {
            self.quad([wl.p(u, y0, 0.0), wl.p(u, y0, out), wl.p(u, y1, out), wl.p(u, y1, 0.0)], wall, vec2(0.4, 0.1), vec2(0.5, 0.4), n, tint(0.92));
            self.beam(wl.p(u, y0, out), wl.p(u, y1, out), wl.dir * 0.05, wl.n * 0.045, beam, 0.95);
            self.beam(wl.p(u.clamp(l + 0.06, r - 0.06), y0 - 0.34, 0.0), wl.p(u.clamp(l + 0.06, r - 0.06), y0 - 0.03, out - 0.05), wl.dir * 0.05, Vec3::Y * 0.05, beam, 0.85);
        }
        self.quad([wl.p(l, y0, 0.0), wl.p(r, y0, 0.0), wl.p(r, y0, out), wl.p(l, y0, out)], beam, Vec2::ZERO, vec2(0.3, 0.2), -Vec3::Y, tint(0.6));
        for y in [y0 + 0.03, y1 - 0.02] {
            self.beam(wl.p(l - 0.05, y, out), wl.p(r + 0.05, y, out), Vec3::Y * 0.055, wl.n * 0.05, beam, 0.95);
        }
        // Its roof: a front slope and two hips.
        let (e, f) = (0.1, out + 0.12);
        let a = [wl.p(l - e, y1, f), wl.p(r + e, y1, f), wl.p(r - 0.08, back, 0.0), wl.p(l + 0.08, back, 0.0)];
        self.quad(a, CELLS.1, vec2(0.1, 0.02), vec2(0.32, 0.18), (wl.n * 0.6 + Vec3::Y * 0.8).normalize(), tint(0.95));
        for (u, v, n) in [(l - e, l + 0.08, -wl.dir), (r + e, r - 0.08, wl.dir)] {
            self.quad([wl.p(u, y1, 0.0), wl.p(u, y1, f), wl.p(v, back, 0.0), wl.p(v, back, 0.0)], CELLS.1, vec2(0.4, 0.02), vec2(0.52, 0.18), (n * 0.6 + Vec3::Y * 0.8).normalize(), tint(0.88));
        }
        let picture = &s.shape.openings[q.i].picture;
        let lit = (!picture.is_empty()).then(|| picture.clone());
        let y = (y0 + 0.12, y1 - 0.09);
        self.b.rigid.push(Rigid { p: [wl.p(q.u0, y.0, out), wl.p(q.u1, y.0, out), wl.p(q.u1, y.1, out), wl.p(q.u0, y.1, out)], n: wl.n, set_in: false, cell: self.b.openings + q.i, lit });
    }

    /// The ridge's cap, crooked piece by piece.
    fn ridge(&mut self, s: &House) {
        let (la, lb, k) = (s.la, s.lb, s.roof.k);
        let ridge = s.roof.h + k * lb;
        let l = if s.roof.kind == RoofKind::Hip { (la - lb).max(0.0) } else { la + s.roof.o };
        let n = (l * 2.0 / 0.34).ceil().max(1.0) as usize;
        for i in 0..n {
            let (a0, a1) = (-l + 2.0 * l * i as f32 / n as f32, -l + 2.0 * l * (i + 1) as f32 / n as f32 + 0.05);
            let y = ridge + self.r.to(0.0, 0.05);
            let (p, q) = (s.at(a0, y, self.r.to(-0.02, 0.02)), s.at(a1, y + 0.02, 0.0));
            let (side, c) = (s.at(0.0, 0.0, 1.0), self.r.to(0.62, 0.95));
            for sg in [-1.0f32, 1.0] {
                let (e, up) = (side * sg * 0.16, Vec3::Y * -0.16 * k.max(0.5));
                let u0 = self.r.to(0.0, 0.7);
                self.quad([p + e + up, q + e + up, q + Vec3::Y * 0.05, p + Vec3::Y * 0.05], CELLS.1, vec2(u0, 0.3), vec2(u0 + 0.09, 0.36), (side * sg + Vec3::Y).normalize(), tint(c));
            }
        }
    }

    /// The rafters' ends under the eaves.
    fn rafters(&mut self, s: &House) {
        let (la, lb, k, o, h) = (s.la, s.lb, s.roof.k, s.roof.o, s.roof.h);
        let n = (la * 2.0 / 0.62).round().max(2.0) as usize;
        // (Well under the roof: what bends it is not quite the same for a long slope and a short beam.)
        let y = |b: f32| h + k * (lb - b) - 0.09 - 0.06 * k;
        for i in 0..=n {
            let a = -la + 2.0 * la * i as f32 / n as f32;
            for e in [1.0f32, -1.0] {
                let (b0, b1) = (lb - 0.1, lb + o - 0.09);
                self.beam(s.at(a, y(b0), e * b0), s.at(a, y(b1), e * b1), s.at(0.05, 0.0, 0.0), Vec3::Y * 0.05, self.cell + TRIM, 0.8);
            }
        }
    }

    /// Dormers on the slope the view shows.
    fn dormers(&mut self, s: &House) {
        let (la, lb, h, k) = (s.la, s.lb, s.roof.h, s.roof.k);
        let n = s.look.dormers;
        if n == 0 || lb < 1.2 {
            return;
        }
        let window = s.look.style.window.clone();
        let span = if s.roof.kind == RoofKind::Hip { (la - lb).max(0.3) } else { la * 0.76 };
        // (A chimney on this slope keeps its place; so does the turret at the corner.)
        let taken: Vec<(f32, f32)> = s
            .shape
            .chimneys
            .iter()
            .filter_map(|c| {
                let (x, z) = (c.at[0] / U - s.roof.w / 2.0, c.at[1] / U - s.roof.d / 2.0);
                let (a, b) = if s.roof.along_x { (x, z) } else { (-z, x) };
                (b > -0.3).then_some((a, 0.95))
            })
            .chain(s.look.turret.map(|r| (if s.roof.along_x { la - 0.3 } else { 0.3 - la }, r + 0.75)))
            .collect();
        let mut kept: Vec<(f32, f32)> = taken;
        for i in 0..n {
            let a = if n == 1 { self.r.to(-0.35, 0.35) * span } else { -span + 2.0 * span * (i as f32 + 0.5) / n as f32 + self.r.to(-0.2, 0.2) };
            // (Moved along the roof until it is clear, else left out.)
            let Some(a) = [0.0f32, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6].into_iter().map(|d| a + d).find(|a| a.abs() <= span && kept.iter().all(|(t, r)| (a - t).abs() > *r)) else { continue };
            kept.push((a, 1.35));
            let (dw, wh) = (self.r.to(0.85, 1.05), self.r.to(0.55, 0.68));
            let bf = lb * self.r.to(0.62, 0.72);
            let ys = |b: f32| h + k * (lb - b);
            let (y0, yt) = (ys(bf) - 0.12, ys(bf) + wh);
            let yr = yt + dw * self.r.to(0.55, 0.75);
            let back = |y: f32| (lb - (y - h) / k).max(0.02);
            let (l, r) = (a - dw / 2.0, a + dw / 2.0);
            let (out, side) = (s.at(0.0, 0.0, 1.0), s.at(1.0, 0.0, 0.0));
            // Its front, cheeks, window and little roof.
            let g = CELLS.2;
            self.quad([s.at(l, y0, bf), s.at(r, y0, bf), s.at(r, yt, bf), s.at(l, yt, bf)], g, vec2(0.1, 0.1), vec2(0.35, 0.4), out, [255; 4]);
            self.quad([s.at(l, yt, bf), s.at(r, yt, bf), s.at(a, yr, bf), s.at(a, yr, bf)], g, vec2(0.1, 0.4), vec2(0.35, 0.6), out, [235, 235, 235, 255]);
            for (u, e) in [(l, -1.0f32), (r, 1.0)] {
                self.quad([s.at(u, y0, bf), s.at(u, yt, back(yt)), s.at(u, yt, bf), s.at(u, yt, bf)], g, vec2(0.1, 0.1), vec2(0.3, 0.3), side * e, [225, 225, 225, 255]);
                let (eu, ey) = (u + e * 0.14, yt - 0.14 * (yr - yt) / (dw / 2.0));
                let front = bf + 0.14;
                self.quad([s.at(eu, ey, front), s.at(eu, ey, back(ey)), s.at(a, yr, back(yr)), s.at(a, yr, front)], CELLS.1, vec2(0.1, 0.1), vec2(0.4, 0.32), (side * e * 0.7 + Vec3::Y * 0.7).normalize(), [245, 245, 245, 255]);
                self.beam(s.at(eu, ey, front), s.at(a, yr, front), Vec3::Y * 0.05, out * 0.03, self.cell + TRIM, 0.9);
                self.beam(s.at(u - e * 0.05, y0, bf), s.at(u - e * 0.05, yt, bf), side * 0.05, out * 0.04, self.cell + BEAM, 0.95);
            }
            let ww = dw * 0.27;
            self.window(s.at(a - ww, y0 + 0.17, bf), side * (2.0 * ww), Vec3::Y * (yt - y0 - 0.15), out, &window);
        }
    }

    /// Crooked chimneys of rough stone.
    fn chimneys(&mut self, s: &House) {
        let h = s.roof.h;
        let crooked = 0.36 * s.look.uneven.max(0.2);
        for c in &s.shape.chimneys {
            let (cx, cz) = (c.at[0] / U - s.roof.w / 2.0, c.at[1] / U - s.roof.d / 2.0);
            let on = roof_y(&s.roof, cx, cz);
            let top = on + c.rise.max(0.0) / U * s.look.chimneys;
            let mut y = on - 0.9;
            let (mut dx, mut dz) = (0.0, 0.0);
            let s0 = c.size[0].max(c.size[1]) / U / 2.0 * 1.25;
            while y < top {
                let sh = self.r.to(0.24, 0.36);
                let last = y + sh >= top;
                let half = if last { s0 * 1.12 } else { s0 * (1.0 - 0.12 * ((y - h) / (top - h)).clamp(0.0, 1.0)) * self.r.to(0.95, 1.04) };
                self.block(vec3(cx + dx, y + sh / 2.0, cz + dz), vec3(half, sh / 2.0 + 0.01, half), STONE);
                dx += self.r.to(-0.012, 0.05) * crooked;
                dz += self.r.to(-0.03, 0.03) * crooked;
                y += sh;
            }
            for q in [-0.45f32, 0.45] {
                self.block(vec3(cx + dx + q * s0, y + 0.12, cz + dz), vec3(s0 * 0.3, 0.15, s0 * 0.3), POT);
            }
        }
    }

    /// A turret of radius `rad` at the south-east corner, on corbels over the heads of who walks by.
    fn turret(&mut self, s: &House, rad: f32) {
        let h = s.roof.h;
        let c = vec3(s.roof.w / 2.0 - 0.3, 0.0, s.roof.d / 2.0 - 0.3);
        let k = rad / 0.82;
        let (y0, y1) = (h * TURRET_FROM, h + 1.05 * k);
        let (stone, beam) = (self.cell + STONE, self.cell + BEAM);
        let p = |i: usize, r: f32, y: f32| {
            let a = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
            c + vec3(a.cos() * r, y, a.sin() * r)
        };
        let window = s.look.style.window.clone();
        for i in 0..8 {
            let a = (i as f32 + 1.0) * std::f32::consts::FRAC_PI_4;
            let n = vec3(a.cos(), 0.0, a.sin());
            let u = i as f32 * 0.12;
            self.quad([p(i + 1, rad, y0), p(i, rad, y0), p(i, rad, y1), p(i + 1, rad, y1)], CELLS.2, vec2(u, 0.05), vec2(u + 0.13, 0.6), n, [255; 4]);
            self.quad([p(i + 1, 0.12, y0 - 0.9 * k), p(i, 0.12, y0 - 0.9 * k), p(i, rad + 0.04, y0), p(i + 1, rad + 0.04, y0)], stone, vec2(u, 0.1), vec2(u + 0.13, 0.5), (n - Vec3::Y * 0.6).normalize(), tint(0.8));
            // (Its roof in three rings, so the field can bend it.)
            let ring = [(rad + 0.24, y1 - 0.12), (rad * 0.62, y1 + 0.62 * k), (rad * 0.26, y1 + 1.4 * k), (0.01, y1 + 2.3 * k)];
            for r in ring.windows(2) {
                self.quad([p(i + 1, r[0].0, r[0].1), p(i, r[0].0, r[0].1), p(i, r[1].0, r[1].1), p(i + 1, r[1].0, r[1].1)], CELLS.1, vec2(u, 0.1), vec2(u + 0.14, 0.3), (n + Vec3::Y * 0.6).normalize(), tint(1.0));
            }
            self.beam(p(i, rad + 0.02, y0), p(i, rad + 0.02, y1), n.cross(Vec3::Y) * 0.05, n * 0.04, beam, 0.9);
            self.beam(p(i, rad + 0.03, y0 + 0.02), p(i + 1, rad + 0.03, y0 + 0.02), Vec3::Y * 0.06, n * 0.04, beam, 0.9);
            if matches!(i, 0 | 7 | 1) {
                // (Its middle on the face, its left as seen from outside first.)
                let m = (p(i, rad, 0.0) + p(i + 1, rad, 0.0)) / 2.0;
                let t = Vec3::Y.cross(n);
                self.window(m - t * 0.22 * k + Vec3::Y * (y0 + 0.4 * k), t * 0.44 * k, Vec3::Y * 0.75 * k, n, &window);
            }
        }
    }
}

/// The parts of a round tower: stones at its foot, rings of stone, struts under the roof, ivy.
pub(super) fn dress_round(b: &mut Builder, look: &Look, shape: &BuildingShape, hitbox: [f32; 2], first_part: usize) {
    let (rx, rz, h) = (hitbox[0].max(8.0) / U / 2.0, hitbox[1].max(8.0) / U / 2.0, shape.height.max(8.0) / U);
    let mut x = Dress { b, cell: first_part, r: Rng(std::cell::Cell::new(look.seed ^ 0x5bd1e995)) };
    let tau = std::f32::consts::TAU;
    let open = |a: f32, y: f32, grow: f32| {
        shape.openings.iter().any(|o| {
            let half = (o.size[0] / U / 2.0 + grow) / rx;
            let d = (a - o.angle.to_radians() + tau / 2.0).rem_euclid(tau) - tau / 2.0;
            d.abs() < half && y > o.sill / U - 0.1 && y < (o.sill + o.size[1]) / U + 0.1
        })
    };
    let wall = |a: f32| {
        let (p, n) = on_ring(rx, rz, a);
        Wall { start: p, dir: Vec3::Y.cross(n), n, len: 1.0, side: WallSide::South }
    };
    let much = look.stones;
    let mut courses = Vec::new();
    if much > 0.0 {
        courses.extend([(0.14, 0.34, 0.14, 1.0), (0.4, 0.26, 0.06, 0.5 * much)]);
    }
    if look.corner_stones {
        courses.extend([(h * 0.52, 0.2, 0.09, 1.0), (h - 0.12, 0.22, 0.12, 1.0)]);
    }
    for (y, sh, out, share) in courses {
        let n = (tau * rx.max(rz) / 0.46) as usize;
        for i in 0..n {
            let a = tau * i as f32 / n as f32;
            if x.r.chance(share) && !open(a, y, 0.2) {
                let size = vec2(0.5 * x.r.to(0.85, 1.05), sh * x.r.to(0.85, 1.15));
                let out = out * x.r.to(0.8, 1.2);
                x.stone(&wall(a), 0.0, y, size, out);
            }
        }
    }
    for _ in 0..(26.0 * much) as usize {
        let (a, y) = (x.r.to(0.0, tau), x.r.to(0.7, (h - 0.4).max(0.71)));
        if !open(a, y, 0.25) {
            let size = vec2(x.r.to(0.26, 0.44), x.r.to(0.18, 0.28));
            x.stone(&wall(a), 0.0, y, size, 0.06);
        }
    }
    if look.style.rafters {
        let o = shape.overhang.max(0.0) / U;
        for i in 0..16 {
            let w = wall(tau * i as f32 / 16.0);
            x.beam(w.p(0.0, h - 0.65, 0.0), w.p(0.0, h - 0.18 - shape.pitch * o * 0.8, o * 0.8), w.dir * 0.05, Vec3::Y * 0.06, x.cell + TRIM, 0.85);
        }
    }
    if look.ivy {
        for _ in 0..77 {
            let y = x.r.f() * h * 0.8;
            let a = 0.75 + x.r.to(-1.0, 1.0) * (0.75 - 0.45 * y / h) + 0.25 * (y * 1.3).sin();
            let size = x.r.to(0.28, 0.5);
            if !open(a, y, 0.2) {
                let w = wall(a);
                let out = x.r.to(0.1, 0.2);
                x.tuft(w.p(0.0, y.max(0.1), out), w.dir, w.n, size);
            }
        }
    }
}
