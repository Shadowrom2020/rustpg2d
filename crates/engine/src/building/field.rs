//! How space bends round an uneven building ([`Field`]): the straight building is cut finer and every corner goes through
//! one field that leans, bulges, sags and curves space itself. Walls, windows, doors, beams and roof move together, so
//! nothing gapes. All of it is worked out from a seed: the same place gives the same house.

use super::look::Look;
use super::*;

/// A number (-1..1) of three whole numbers and a seed.
pub(super) fn hash(x: i32, y: i32, z: i32, s: u32) -> f32 {
    let mut h = s ^ (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77) ^ (z as u32).wrapping_mul(0xC2B2AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A2D39);
    ((h ^ (h >> 15)) & 0xFFFFFF) as f32 / 8388608.0 - 1.0
}

/// Smooth noise (-1..1) of point `p`.
pub(super) fn noise(p: Vec3, s: u32) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - t * 2.0);
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y, z| l(hash(x, y, z, s), hash(x + 1, y, z, s), t.x);
    l(l(row(y, z), row(y + 1, z), t.y), l(row(y, z + 1), row(y + 1, z + 1), t.y), t.z)
}

pub(super) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How space bends round a building (units, the model's frame).
pub(super) struct Field {
    seed: u32,
    half: Vec2,
    h: f32,
    ridge: f32,
    along_x: bool,
    lean: Vec2,
    bulge: f32,
    waves: f32,
    sag: f32,
    bend: f32,
    /// The upper storey stands out: from this height, that far.
    storey: Option<(f32, f32)>,
    batter: f32,
    round: bool,
    /// The doors set into its walls: straight round them.
    pub(super) doors: Vec<super::doorway::Doorway>,
}

/// How much of the bending is left at a door (the rest comes with the way from it).
const AT_DOOR: f32 = 0.2;

impl Field {
    /// The field of a building of `shape` that looks as `look`.
    pub(super) fn of(look: &Look, shape: &BuildingShape, hitbox: [f32; 2]) -> Field {
        let (w, d) = (hitbox[0].max(8.0) / U, hitbox[1].max(8.0) / U);
        let h = shape.height.max(8.0) / U;
        let along_x = ridge_along_x(shape, hitbox[0], hitbox[1]);
        let across = if shape.round { w.min(d) } else if along_x { d } else { w } / 2.0;
        let r = |n: i32| hash(n, 7, 3, look.seed);
        // (Never upright: the least lean is half the most.)
        let one = |n: i32| look.uneven * look.style.lean.max(0.0) * 0.055 * (0.5 + 0.5 * r(n).abs()) * r(n).signum();
        // (What two buildings joined to each other share stays as straight as one can see.)
        let k = if shape.joins.is_empty() { 1.0 } else { 0.35 };
        let lean = if shape.joins.is_empty() { vec2(one(1), one(2)) } else { Vec2::ZERO };
        let u = look.uneven * k;
        // (A small house bulges and sags less than a hall.)
        let size = (w.min(d) / 4.0).clamp(0.5, 1.0);
        Field { seed: look.seed, half: vec2(w, d) / 2.0, h, ridge: h + shape.pitch.max(0.0) * across, along_x, lean, bulge: 0.115 * u * size, waves: 0.042 * u, sag: 0.27 * u * size, bend: look.style.bend.clamp(0.0, 1.5), storey: look.storey, batter: look.style.batter.clamp(0.0, 0.5), round: shape.round, doors: Vec::new() }
    }

    /// The field with `doors` in the walls.
    pub(super) fn round_doors(self, doors: Vec<super::doorway::Doorway>) -> Field {
        Field { doors, ..self }
    }

    /// Where point `p` of the straight building is on the crooked one.
    pub(super) fn at(&self, p: Vec3) -> Vec3 {
        let mut q = p;
        if let Some((from, out)) = self.storey {
            let t = ((p.y - from) / STEP).clamp(0.0, 1.0) * out;
            q.x *= 1.0 + t / self.half.x;
            q.z *= 1.0 + t / self.half.y;
        }
        let straight = q;
        if self.batter > 0.0 {
            // (Thick at the foot, drawn in towards the eaves: the foot stays on the footprint.)
            let t = 1.0 - self.batter * smooth(0.0, 1.0, p.y / self.h);
            q.x *= t;
            q.z *= t;
        }
        let rise = (self.ridge - self.h).max(1e-3);
        let t = ((p.y - self.h) / rise).clamp(0.0, 1.0);
        if self.round {
            // A roof drawn in below its tip, the tip bent over.
            let pull = 1.0 - self.bend * (4.0 * t * (1.0 - t)) * 0.55;
            q.x *= pull;
            q.z *= pull;
            q.x += self.bend * t * t * 1.3;
            q.z += self.bend * t * t * 0.4;
            // The whole tower winds a little.
            q.x += (p.y * 0.9).sin() * self.sag * 0.35 * hash(5, 0, 0, self.seed).signum();
        } else {
            let (a, la) = if self.along_x { (p.x, self.half.x) } else { (p.z, self.half.y) };
            let end = (a / la).abs().min(1.0);
            q.y -= self.sag * (1.0 - end * end) * smooth(0.0, 1.0, t) * (1.0 + 0.4 * noise(vec3(a * 0.5, 0.0, 0.0), self.seed ^ 91));
        }
        let foot = smooth(0.0, 0.7, p.y);
        let n = |k: u32, f: f32| noise(p * f + Vec3::splat(17.3 * k as f32), self.seed ^ (k * 7919));
        q.x += self.lean.x * p.y + (n(1, 0.55) * self.bulge + n(2, 1.7) * self.waves) * foot;
        q.z += self.lean.y * p.y + (n(3, 0.55) * self.bulge + n(4, 1.7) * self.waves) * foot;
        q.y += (n(5, 0.5) * self.bulge * 0.7 + n(6, 1.9) * self.waves * 0.9) * smooth(0.3, 1.4, p.y);
        let near = self.doors.iter().map(|d| d.near(p)).fold(0.0, f32::max);
        if near > 0.0 {
            q = straight + (q - straight) * (1.0 - (1.0 - AT_DOOR) * near);
        }
        q
    }

    /// The way out of the surface at `p` once bent, `n` on the straight building.
    fn normal(&self, p: Vec3, at: Vec3, n: Vec3) -> Vec3 {
        let t1 = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y.cross(n).normalize_or_zero() };
        let t2 = n.cross(t1);
        let e = 0.03;
        let c = (self.at(p + t1 * e) - at).cross(self.at(p + t2 * e) - at).normalize_or_zero();
        if c == Vec3::ZERO {
            n
        } else if c.dot(n) < 0.0 {
            -c
        } else {
            c
        }
    }
}

/// The height the step to an upper storey standing out takes (units).
const STEP: f32 = 0.05;
/// The longest edge after a mesh is cut finer (units).
const EDGE: f32 = 0.55;

/// Cuts the triangles of `m` along the height `y`.
fn cut_at(m: &mut Mesh, y: f32) {
    let mut out = Vec::with_capacity(m.indices.len());
    for t in m.indices.as_chunks::<3>().0 {
        let ys = t.map(|i| m.vertices[i as usize].pos.y - y);
        if ys.iter().all(|v| *v >= -1e-4) || ys.iter().all(|v| *v <= 1e-4) || m.vertices.len() > MOST {
            out.extend(t);
            continue;
        }
        // The corner alone on its side, and the two across.
        let lone = (0..3).find(|&i| (ys[i] > 0.0) != (ys[(i + 1) % 3] > 0.0) && (ys[i] > 0.0) != (ys[(i + 2) % 3] > 0.0)).unwrap_or(0);
        let (a, b, c) = (t[lone], t[(lone + 1) % 3], t[(lone + 2) % 3]);
        let mut mid = |i: u16, j: u16| {
            let (p, q) = (m.vertices[i as usize], m.vertices[j as usize]);
            let s = ((y - p.pos.y) / (q.pos.y - p.pos.y)).clamp(0.0, 1.0);
            m.vertices.push(SkinVertex { pos: p.pos.lerp(q.pos, s), uv: p.uv.lerp(q.uv, s), ..p });
            m.vertices.len() as u16 - 1
        };
        let (ab, ac) = (mid(a, b), mid(a, c));
        out.extend([a, ab, ac, ab, b, c, ab, c, ac]);
    }
    m.indices = out;
}

/// Vertices a mesh is cut up to (its indices are 16 bits): what is left beyond stays coarser.
const MOST: usize = 60000;

/// Cuts every triangle of `m` until no edge is longer than `edge`; a shared edge is cut at the same point on both sides.
fn finer(m: &mut Mesh, edge: f32) {
    for _ in 0..7 {
        let mut out = Vec::with_capacity(m.indices.len());
        let mut mids: HashMap<(u16, u16), u16> = HashMap::new();
        let mut more = false;
        for t in std::mem::take(&mut m.indices).as_chunks::<3>().0 {
            let mut mid = [None; 3];
            for k in 0..3 {
                let (i, j) = (t[k], t[(k + 1) % 3]);
                let (p, q) = (m.vertices[i as usize], m.vertices[j as usize]);
                if (p.pos - q.pos).length() > edge && m.vertices.len() < MOST {
                    mid[k] = Some(*mids.entry((i.min(j), i.max(j))).or_insert_with(|| {
                        m.vertices.push(SkinVertex { pos: (p.pos + q.pos) / 2.0, uv: (p.uv + q.uv) / 2.0, normal: (p.normal + q.normal).normalize_or_zero(), ..p });
                        m.vertices.len() as u16 - 1
                    }));
                    more = true;
                }
            }
            let [a, b, c] = *t;
            match mid {
                [None, None, None] => out.extend([a, b, c]),
                [Some(x), None, None] => out.extend([a, x, c, x, b, c]),
                [None, Some(y), None] => out.extend([a, b, y, a, y, c]),
                [None, None, Some(z)] => out.extend([a, b, z, z, b, c]),
                [Some(x), Some(y), None] => out.extend([x, b, y, a, x, y, a, y, c]),
                [None, Some(y), Some(z)] => out.extend([y, c, z, a, b, y, a, y, z]),
                [Some(x), None, Some(z)] => out.extend([a, x, z, x, b, c, x, c, z]),
                [Some(x), Some(y), Some(z)] => out.extend([a, x, z, x, b, y, z, y, c, x, y, z]),
            }
        }
        m.indices = out;
        if !more {
            break;
        }
    }
}

/// The straight mesh `m` made natural: cut finer, weathered by where it is, every corner through field `f`.
pub(super) fn natural(m: &mut Mesh, f: &Field, look: &Look, shape: &BuildingShape, hitbox: [f32; 2]) {
    if let Some((y, _)) = f.storey {
        cut_at(m, y);
        cut_at(m, y + STEP);
    }
    finer(m, EDGE);
    let stain = look.style.stains.clamp(0.0, 1.0);
    let (hw, hd) = (f.half.x, f.half.y);
    let walls: Vec<_> = parts::walls(hitbox).into_iter().filter(|w| w.seen()).map(|w| (w, parts::holes(shape, &w, look))).collect();
    for v in &mut m.vertices {
        let (p, n) = (v.pos, v.normal);
        if stain > 0.0 {
            let big = noise(p * 0.8, f.seed ^ 11);
            let small = noise(p * 2.6, f.seed ^ 12);
            let mut c = 1.0 + 0.10 * stain * big + 0.05 * stain * small;
            let green;
            if n.y.abs() < 0.35 {
                // Damp and green from the foot, dark under the eaves, runs under the windows.
                let up = p.y - 0.25 * big;
                c *= 1.0 - 0.38 * stain * (1.0 - smooth(0.0, 0.75, up));
                green = 0.17 * stain * (1.0 - smooth(0.05, 0.6, up + 0.2 * small));
                c *= 1.0 - 0.24 * stain * smooth(-0.5, 0.0, p.y - f.h) * (1.0 - smooth(0.0, 0.3, p.y - f.h));
                for (w, holes) in walls.iter().filter(|(w, _)| w.n.dot(n) > 0.8 && !f.round) {
                    let u = (p - w.start).dot(w.dir);
                    for q in holes.iter().filter(|q| !q.door && p.y <= q.y0 + 0.02 && q.y0 - p.y < 0.95) {
                        let (mid, half) = ((q.u0 + q.u1) / 2.0, (q.u1 - q.u0) / 2.0);
                        let across = 1.0 - smooth(half * 0.5, half * 1.35, (u - mid).abs());
                        let down = 1.0 - smooth(0.0, 0.95, q.y0 - p.y);
                        c *= 1.0 - 0.30 * stain * across * down * (0.65 + 0.35 * noise(vec3(u * 5.0, 0.0, 0.0), f.seed));
                    }
                }
            } else {
                // A roof: moss low down and on the north, soot by the chimneys.
                let low = 1.0 - smooth(f.h - 0.2, f.h + 1.2, p.y);
                green = stain * 0.2 * smooth(0.05, 0.6, big + 0.5 * low - 0.35 * n.z.max(0.0));
                for ch in &shape.chimneys {
                    let d = vec2(p.x - ch.at[0] / U + hw, p.z - ch.at[1] / U + hd).length();
                    c *= 1.0 - 0.35 * stain * (1.0 - smooth(0.3, 1.5, d + 0.2 * small));
                }
            }
            for (k, c) in [c * (1.0 - 0.75 * green), c * (1.0 - 0.18 * green), c * (1.0 - green)].into_iter().enumerate() {
                v.color[k] = (v.color[k] as f32 * c.clamp(0.0, 1.0)) as u8;
            }
        }
        v.pos = f.at(p);
        v.normal = f.normal(p, v.pos, n);
    }
}
