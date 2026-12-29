//! Cloth as a sheet of points (since 0.46: long skirts, cloaks). When a piece is loaded, the part of its mesh that is cloth is laid over
//! with a grid of points ([`Grid::build`]), each a joint of its own that the vertices round it follow: the model file needs no more than
//! to say what is cloth (its bones named `Sway…`, or [`Sway::hangs_from`]). The top row is fastened to the body; every other point falls,
//! keeps its speed, is held at its distance from the points round it (cloth pulls when it is stretched and folds when it is pressed
//! together), leans a little toward the shape it was built in and is pushed out of the body's limbs ([`Cone`]) and the ground.
//!
//! What moves a sheet in a pose is its [`Drive`]; the simulation is [`Sheet::step`], in the space of the pose (model units) round the
//! middle of the fastening, so a figure walking on carries its sheet along and only the change of its speed is felt. [`super::moving`]
//! steps the sheets of the game's figures from frame to frame, near ones finely and the rest more cheaply ([`Care`]); every picture of a
//! pose shows the sheet hanging at rest in it ([`PoseCloth::settled`]). Hair, beards and tails hang on chains ([`super::sway`]).

use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::Arc;

use gfx::math::{Mat3, Mat4, Quat, Vec3};

use super::sway::{is_sway_bone, Rig};
use crate::defs::{ModelDef, Sway, SwayForm};
use crate::model::{Model, SkinVertex};

/// The finest step of the simulation (seconds), which its numbers are made for.
const STEP: f32 = 1.0 / 120.0;
/// The most a fastening's change of speed pulls on the cloth (times gravity): game figures start and stop at once.
const MOST_PULL: f32 = 1.5;
/// How soon the cloth feels its fastening's change of speed (seconds), and the share of it that swings the cloth.
const FOLLOW: f32 = 0.15;
const INERTIA: f32 = 0.35;
/// A person's height in metres, for gravity in standing heights.
const PERSON_M: f32 = 1.75;

/// How finely a figure's sheets are simulated ([`super::moving::care_for`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Care {
    /// Near figures: short steps, the links gone over twice.
    Full,
    /// The others: one step where [`Care::Full`] makes two, about a third of its cost.
    Light,
    /// Out of sight: carried along as it hangs.
    Held,
}

impl Care {
    /// Seconds a step, times the links and limbs are gone over in it, steps a frame at most.
    pub fn steps(self) -> (f32, usize, u32) {
        match self {
            Care::Full => (STEP, 2, 8),
            Care::Light => (2.0 * STEP, 2, 4),
            Care::Held => (2.0 * STEP, 0, 0),
        }
    }
}

/// Two points of a sheet held together: their distance as built, the most of it (cloth that goes round gives a little, as pleats do),
/// how firmly it is pulled together when longer and pushed apart when shorter.
#[derive(Clone, Copy, Debug)]
struct Link {
    a: u16,
    b: u16,
    len: f32,
    most: f32,
    pull: f32,
    push: f32,
}

/// A part of a leg as a skirt's own mesh has it (a calf stands out behind its bone): the joint it moves with, what it is and a rounded
/// cone in the bind pose (its ends, its thickness there).
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub joint: usize,
    pub part: Part,
    pub side: Side,
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
}

/// A piece's sheet of points as built (model units).
#[derive(Clone, Debug)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    /// It goes all round (a skirt).
    pub closed: bool,
    /// The first point's joint among the model's (row by row from the top).
    pub first: usize,
    /// The node of the piece the sheet hangs from and its world matrix at rest.
    pub anchor: usize,
    pub anchor_rest: Mat4,
    pub rest: Vec<Vec3>,
    pub limbs: Vec<Limb>,
    links: Vec<Link>,
    /// How far below its fastening each point hangs along the sheet.
    reach: Vec<f32>,
    /// Each point's frame at rest, turned round (transposed).
    frames: Vec<Mat3>,
    /// Where the piece sits otherwise than its mesh has it ([`Grid::moved`]): from the mesh to the sheet's `rest`.
    fit: Mat4,
}

/// The angle of `p` round the upright axis through `c`: 0 behind, + to the figure's left.
fn round(p: Vec3, c: Vec3) -> f32 {
    (p.x - c.x).atan2(c.z - p.z)
}

/// Whether a definition's cloth moves as a sheet: as [`Sway::form`] says; without a word a skirt (its chains closed round), a cloak and
/// what hangs from a bone it names.
pub fn is_sheet(def: &ModelDef) -> bool {
    let Some(s) = &def.sway else { return false };
    match s.form {
        SwayForm::Sheet => true,
        SwayForm::Chains => false,
        SwayForm::Auto => s.closed || !s.hangs_from.is_empty() || def.part.as_ref().is_some_and(|p| p.slot == "cloak"),
    }
}

/// The sheet of `def`'s model, laid over its mesh (whose vertices then follow the sheet's points): the part weighted to the bones of
/// `rig`, else what lies below the bone [`Sway::hangs_from`]. None when it has neither or the settings say otherwise ([`is_sheet`]).
pub fn sheet_of(def: &ModelDef, model: &mut Model, rig: Option<&Rig>) -> Option<Grid> {
    let s = def.sway.as_ref().filter(|_| is_sheet(def))?;
    let on: Vec<bool>;
    let (anchor, anchor_rest, top, mid);
    if let Some(r) = rig.filter(|r| !r.chains.is_empty()) {
        let chain: Vec<bool> = model.joints.iter().map(|&n| is_sway_bone(&model.nodes[n].name)).collect();
        on = model.vertices.iter().map(|v| (0..4).filter(|&k| chain.get(v.joints[k] as usize) == Some(&true)).map(|k| v.weights[k]).sum::<f32>() > 0.02).collect();
        (anchor, anchor_rest) = (r.chains[0].anchor, r.chains[0].anchor_rest);
        mid = r.chains.iter().map(|c| c.rest[0]).fold(Vec3::ZERO, |a, b| a + b) / r.chains.len() as f32;
        top = mid.y;
    } else {
        let name = s.hangs_from.trim();
        anchor = model.nodes.iter().position(|n| !name.is_empty() && n.name.eq_ignore_ascii_case(name))?;
        anchor_rest = model.pose(None, 0.0)[anchor];
        mid = anchor_rest.w_axis.truncate();
        top = mid.y;
        on = model.vertices.iter().map(|v| v.pos.y < top).collect();
    }
    Grid::build(model, &on, (anchor, anchor_rest), top, if s.closed { mid } else { anchor_rest.w_axis.truncate() }, s)
}

impl Grid {
    /// Lays the sheet over the vertices `cloth` of `model`, fastened at height `top` to node `anchor`, round the upright axis through
    /// `c`, and hangs them on its points (new joints of the model).
    fn build(model: &mut Model, cloth: &[bool], (anchor, anchor_rest): (usize, Mat4), top: f32, c: Vec3, s: &Sway) -> Option<Grid> {
        let closed = s.closed;
        let hem = model.vertices.iter().zip(cloth).filter(|(_, c)| **c).map(|(v, _)| v.pos.y).fold(f32::MAX, f32::min);
        if hem >= top - 1e-4 || model.vertices.len() != cloth.len() {
            return None;
        }
        let (cols, rows) = if closed { (16, 8) } else { (11, 9) };
        let step = (top - hem) / (rows - 1) as f32;
        let tau = std::f32::consts::TAU;
        let tris: Vec<[Vec3; 3]> = model.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|&i| cloth[i as usize])).map(|t| t.map(|i| model.vertices[i as usize].pos)).collect();
        // Each row's reach round the body: a cloak's side edges.
        let mut span: Vec<(f32, f32)> = Vec::with_capacity(rows);
        for r in 0..rows {
            if closed {
                span.push((0.0, tau));
                continue;
            }
            let y = top - step * r as f32;
            let near = model.vertices.iter().zip(cloth).filter(|(v, on)| **on && (v.pos.y - y).abs() < step * 0.7).map(|(v, _)| round(v.pos, c));
            let (lo, hi) = near.fold((f32::MAX, f32::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)));
            // (Nothing at this height: as the row above.)
            span.push(if lo < hi { (lo, hi) } else { span.last().copied().unwrap_or((-1.0, 1.0)) });
        }
        let mut rest = Vec::with_capacity(cols * rows);
        for (r, &(lo, hi)) in span.iter().enumerate() {
            let y = top - step * r as f32 + if r + 1 == rows { step * 0.04 } else { 0.0 };
            for k in 0..cols {
                let a = if closed { tau * k as f32 / cols as f32 } else { lo + (hi - lo) * (0.015 + 0.97 * k as f32 / (cols - 1) as f32) };
                let o = Vec3::new(c.x, y, c.z);
                let d = Vec3::new(a.sin(), 0.0, -a.cos());
                let hit = tris.iter().filter_map(|t| ray(o, d, t)).fold(0.0f32, f32::max);
                rest.push(if hit > 0.0 {
                    o + d * hit
                } else {
                    // (No cloth that way at this height, a ragged hem: the nearest of it.)
                    let q = o + d * step;
                    model.vertices.iter().zip(cloth).filter(|(_, on)| **on).map(|(v, _)| v.pos).min_by(|a, b| a.distance_squared(q).total_cmp(&b.distance_squared(q))).unwrap_or(o)
                });
            }
        }
        let limbs = if closed { limbs_of(model, cloth) } else { Vec::new() };
        if closed {
            hide_stumps(model, cloth, top, hem);
            // (The kit's robes have a few vertices whose normals point inward among neighbours that point out: dark slivers. Turned round.)
            for (v, on) in model.vertices.iter_mut().zip(cloth) {
                if *on && v.normal.dot(Vec3::new(v.pos.x - c.x, 0.0, v.pos.z - c.z)) < 0.0 {
                    v.normal = -v.normal;
                }
            }
        }
        let first = model.joints.len();
        for (i, p) in rest.iter().enumerate() {
            model.add_joint(&format!("Cloth{:02}_{:02}", i / cols, i % cols), anchor, anchor_rest, *p);
        }
        let on_chain: Vec<bool> = model.joints.iter().map(|&n| is_sway_bone(&model.nodes[n].name)).collect();
        for (v, _) in model.vertices.iter_mut().zip(cloth).filter(|(_, on)| **on) {
            let s = ((top - v.pos.y) / step).clamp(0.0, (rows - 1) as f32);
            let r = (s.floor() as usize).min(rows - 2);
            let f = s - r as f32;
            let (lo, hi) = (span[r].0 + (span[r + 1].0 - span[r].0) * f, span[r].1 + (span[r + 1].1 - span[r].1) * f);
            let q = if closed { round(v.pos, c).rem_euclid(tau) / tau * cols as f32 } else { (((round(v.pos, c) - lo) / (hi - lo).max(1e-6) - 0.015) / 0.97).clamp(0.0, 1.0) * (cols - 1) as f32 };
            let g = q - q.floor();
            let k0 = q.floor() as usize % cols;
            let k1 = if closed { (k0 + 1) % cols } else { (k0 + 1).min(cols - 1) };
            if s <= 0.0 {
                // (Above the fastening: its share of the chains is the top row's.)
                for j in v.joints.iter_mut().filter(|j| on_chain.get(**j as usize) == Some(&true)) {
                    *j = (first + k0) as u16;
                }
                continue;
            }
            v.joints = [first + r * cols + k0, first + r * cols + k1, first + (r + 1) * cols + k0, first + (r + 1) * cols + k1].map(|j| j as u16);
            v.weights = [(1.0 - f) * (1.0 - g), (1.0 - f) * g, f * (1.0 - g), f * g];
        }
        let mut reach = vec![0.0; rest.len()];
        for i in cols..rest.len() {
            reach[i] = reach[i - cols] + (rest[i] - rest[i - cols]).length();
        }
        let links = links_of(&rest, cols, rows, closed, s.across.clamp(0.0, 1.0));
        let mut grid = Grid { cols, rows, closed, first, anchor, anchor_rest, rest, limbs, links, reach, frames: Vec::new(), fit: Mat4::IDENTITY };
        grid.frames = (0..grid.rest.len()).map(|i| grid.frame(&grid.rest, i).transpose()).collect();
        Some(grid)
    }

    /// The sheet of the piece moved, turned and made `scale` times as large by `fit` as a whole ([`crate::defs::PartFit`]): that is the shape
    /// it was built in then, and hangs in at rest.
    pub fn moved(&self, fit: Mat4, scale: f32) -> Grid {
        let mut g = self.clone();
        g.fit = fit * self.fit;
        g.rest.iter_mut().for_each(|p| *p = fit.transform_point3(*p));
        g.links.iter_mut().for_each(|l| (l.len, l.most) = (l.len * scale, l.most * scale));
        g.reach.iter_mut().for_each(|r| *r *= scale);
        g.limbs.iter_mut().for_each(|l| (l.a, l.b, l.ra, l.rb) = (fit.transform_point3(l.a), fit.transform_point3(l.b), l.ra * scale, l.rb * scale));
        g.frames = (0..g.rest.len()).map(|i| g.frame(&g.rest, i).transpose()).collect();
        g
    }

    /// The middle of row `r` of `pts`.
    fn middle(&self, pts: &[Vec3], r: usize) -> Vec3 {
        pts[r * self.cols..(r + 1) * self.cols].iter().fold(Vec3::ZERO, |a, b| a + *b) / self.cols as f32
    }

    /// The points beside, above and below point `i` (itself at an edge): (before, after, above, below).
    fn beside(&self, i: usize) -> (usize, usize, usize, usize) {
        let (r, k) = (i / self.cols, i % self.cols);
        let (a, b) = if self.closed { ((k + self.cols - 1) % self.cols, (k + 1) % self.cols) } else { (k.saturating_sub(1), (k + 1).min(self.cols - 1)) };
        (r * self.cols + a, r * self.cols + b, r.saturating_sub(1) * self.cols + k, (r + 1).min(self.rows - 1) * self.cols + k)
    }

    /// Which way the sheet `pts` faces at point `i`, not normalized.
    fn out(&self, pts: &[Vec3], i: usize) -> Vec3 {
        let (a, b, u, d) = self.beside(i);
        (pts[b] - pts[a]).cross(pts[d] - pts[u])
    }

    /// The frame (across, down, out) of the sheet `pts` at point `i`.
    fn frame(&self, pts: &[Vec3], i: usize) -> Mat3 {
        let (a, b, u, d) = self.beside(i);
        let down = (pts[d] - pts[u]).normalize_or(-Vec3::Y);
        let across = pts[b] - pts[a];
        let across = (across - down * across.dot(down)).normalize_or(Vec3::X);
        Mat3::from_cols(across, down, across.cross(down))
    }

    /// The sheet's joints (matrices from the bind pose) with its points at `pts` round `root`, the top row as `carry` carries it, into
    /// `bones` (the piece's).
    pub fn bones(&self, pts: &[Vec3], root: Vec3, carry: Mat4, bones: &mut [Mat4]) {
        let Some(own) = bones.get_mut(self.first..self.first + self.rest.len()).filter(|_| pts.len() == self.rest.len()) else { return };
        // (An arm swung back moves the top of a cloak out of its way ([`Sheet::step`]): the cloth turns as it is lifted, or its lining would
        // come out on top.)
        let row = (self.rest[self.cols] - self.rest[0]).length().max(1e-6);
        for (i, b) in own.iter_mut().enumerate().take(self.cols) {
            let off = root + pts[i] - carry.transform_point3(self.rest[i]);
            let lifted = (off.length() / (row * 0.2)).min(1.0);
            *b = Mat4::from_translation(off) * carry;
            if lifted > 0.01 {
                let turn = self.frame(pts, i) * self.frames[i];
                let held = Mat3::from_mat4(carry);
                let plain = Quat::from_mat3(&Mat3::from_cols(held.x_axis.normalize_or(Vec3::X), held.y_axis.normalize_or(Vec3::Y), held.z_axis.normalize_or(Vec3::Z)));
                let turn = Mat3::from_quat(plain.slerp(Quat::from_mat3(&turn), lifted) * plain.inverse()) * held;
                *b = Mat4::from_translation(root + pts[i] - turn * self.rest[i]) * Mat4::from_mat3(turn);
            }
        }
        for (i, b) in own.iter_mut().enumerate().skip(self.cols) {
            let turn = self.frame(pts, i) * self.frames[i];
            let at = root + pts[i] - turn * self.rest[i];
            *b = Mat4::from_cols(turn.x_axis.extend(0.0), turn.y_axis.extend(0.0), turn.z_axis.extend(0.0), at.extend(1.0));
        }
        if self.fit != Mat4::IDENTITY {
            own.iter_mut().for_each(|b| *b *= self.fit);
        }
    }

    /// Whether `b` still makes the sheet it was built with as `a`: what of the settings is built in ([`Sway::form`] and the like).
    pub fn same_build(a: &ModelDef, b: &ModelDef) -> bool {
        let built = |d: &ModelDef| d.sway.as_ref().filter(|_| is_sheet(d)).map(|s| (s.closed, s.across.to_bits(), s.hangs_from.clone()));
        built(a) == built(b)
    }
}

/// The links of a sheet of points `rest`, `cols` by `rows`.
fn links_of(rest: &[Vec3], cols: usize, rows: usize, closed: bool, across: f32) -> Vec<Link> {
    let id = |r: usize, k: usize| r * cols + k;
    let next = |k: usize, n: usize| if closed { Some((k + n) % cols) } else { (k + n < cols).then_some(k + n) };
    // (Round and across it gives a little, more toward the hem, as a skirt with pleats does: a stride would draw the hem up to the knees otherwise.)
    let give = |r: usize| {
        let low = r as f32 / (rows - 1) as f32;
        if closed { 1.3 + 0.35 * low * low } else { 1.08 }
    };
    let mut links = Vec::new();
    // (Cloth hardly pushes when it is pressed together: it folds.)
    let mut link = |a: usize, b: usize, firm: f32, most: f32, push: f32| {
        let len = (rest[a] - rest[b]).length();
        if a >= cols || b >= cols {
            links.push(Link { a: a as u16, b: b as u16, len, most: len * most, pull: firm, push: firm * push });
        }
    };
    let (down, side) = if closed { (0.35, 0.2) } else { (0.25, 0.25) };
    for r in 0..rows {
        for k in 0..cols {
            if r + 1 < rows {
                link(id(r, k), id(r + 1, k), 1.0, 1.0, down);
                if let Some(n) = next(k, 1) {
                    link(id(r, k), id(r + 1, n), 0.3 * across, give(r + 1), side);
                    link(id(r, n), id(r + 1, k), 0.3 * across, give(r + 1), side);
                }
            }
            if r > 0 {
                if let Some(n) = next(k, 1) {
                    link(id(r, k), id(r, n), across, give(r), side);
                }
                if let Some(n) = next(k, 2) {
                    link(id(r, k), id(r, n), 0.15 * across, give(r), side);
                }
            }
            if r + 2 < rows {
                link(id(r, k), id(r + 2, k), 0.15, give(r + 2), side);
            }
        }
    }
    links
}

/// Leaves out of `model` what its skirt always hides: the hips under it and the ends of legs cut off above the knee, which only ever
/// came through the cloth. A piece whose thighs are made whole keeps them (a hem riding up shows them).
fn hide_stumps(model: &mut Model, cloth: &[bool], top: f32, hem: f32) {
    let rest = model.pose(None, 0.0);
    let Some(knee) = model.node("leftleg").map(|n| rest[n].w_axis.y).filter(|y| *y < top) else { return };
    let limb: Vec<bool> = model.joints.iter().map(|&n| { let x = model.nodes[n].name.to_lowercase(); x.contains("arm") || x.contains("hand") }).collect();
    let on_arm = |v: &SkinVertex| (0..4).any(|k| v.weights[k] > 0.05 && limb.get(v.joints[k] as usize) == Some(&true));
    // (Whole thighs: skin at every height from the knee up to the belt.)
    const SLICES: usize = 24;
    let mut skin = [false; SLICES];
    for t in model.indices.as_chunks::<3>().0.iter().filter(|t| !t.iter().any(|&i| cloth[i as usize] || on_arm(&model.vertices[i as usize]))) {
        let ys = t.map(|i| (model.vertices[i as usize].pos.y - knee) / (top - knee) * SLICES as f32);
        let (lo, hi) = (ys[0].min(ys[1]).min(ys[2]), ys[0].max(ys[1]).max(ys[2]));
        skin.iter_mut().enumerate().filter(|(i, _)| (lo..hi).contains(&(*i as f32 + 0.5))).for_each(|(_, s)| *s = true);
    }
    if skin.iter().all(|s| *s) {
        return;
    }
    let edge = 0.02 * (top - hem);
    let hidden = |t: &[u16; 3]| {
        let mid = t.iter().map(|&i| model.vertices[i as usize].pos.y).sum::<f32>() / 3.0;
        mid < top - edge && mid > knee - edge && !t.iter().any(|&i| cloth[i as usize] || on_arm(&model.vertices[i as usize]))
    };
    let keep: Vec<u16> = model.indices.as_chunks::<3>().0.iter().filter(|t| !hidden(t)).flatten().copied().collect();
    model.indices = keep;
}

/// The legs of `model` (but for its `cloth`) as rounded cones round their own middles, two for each thigh and each lower leg; a thigh only
/// where it is whole.
fn limbs_of(model: &Model, cloth: &[bool]) -> Vec<Limb> {
    let world = model.pose(None, 0.0);
    let mut out = Vec::new();
    for (name, side) in [("left", Side::Left), ("right", Side::Right)] {
        for (from, to, part, at) in [("upleg", "leg", Part::Thigh, [0.12, 0.5, 0.95]), ("leg", "foot", Part::Shin, [-0.04, 0.38, 0.85])] {
            let (Some(a), Some(b)) = (model.node(&format!("{name}{from}")), model.node(&format!("{name}{to}"))) else { continue };
            let Some(joint) = model.joints.iter().position(|&j| j == a) else { continue };
            let next = model.joints.iter().position(|&j| j == b);
            let (pa, pb) = (world[a].w_axis.truncate(), world[b].w_axis.truncate());
            let ab = pb - pa;
            if ab.length_squared() < 1e-9 {
                continue;
            }
            let along = |p: Vec3| (p - pa).dot(ab) / ab.length_squared();
            let own = |v: &SkinVertex| (0..4).any(|k| v.weights[k] > 0.2 && (v.joints[k] as usize == joint || Some(v.joints[k] as usize) == next));
            let slice = |t: f32| -> Option<(Vec3, f32)> {
                let near: Vec<Vec3> = model.vertices.iter().zip(cloth).filter(|(v, c)| !**c && own(v)).map(|(v, _)| v.pos).filter(|p| (along(*p) - t).abs() < 0.16).map(|p| p + ab * (t - along(p))).collect();
                if near.len() < 4 {
                    return None;
                }
                let (lo, hi) = near.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                let c = (lo + hi) / 2.0;
                Some((c, near.iter().map(|p| p.distance(c)).fold(0.0, f32::max)))
            };
            if let [Some(u), Some(v), Some(w)] = at.map(slice) {
                out.push(Limb { joint, part, side, a: u.0, b: v.0, ra: u.1, rb: v.1 });
                out.push(Limb { joint, part, side, a: v.0, b: w.0, ra: v.1, rb: w.1 });
            }
        }
    }
    out
}

/// Where the ray from `o` along `d` meets triangle `t` (either side).
fn ray(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let w = e2.dot(q) / det;
    (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && w > 1e-5).then_some(w)
}

/// What a [`Cone`] is a part of: cloth leaves each its own way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Thigh,
    Shin,
    Arm,
    Forearm,
    Trunk,
}

impl Part {
    /// By a bone's name.
    pub fn of(bone: &str) -> Part {
        let b = bone.to_lowercase();
        let has = |l: &[&str]| l.iter().any(|x| b.contains(x));
        if has(&["upleg", "upperleg", "thigh"]) {
            Part::Thigh
        } else if has(&["leg", "shin", "calf", "foot", "toe"]) {
            Part::Shin
        } else if has(&["forearm", "lowerarm", "hand", "elbow"]) {
            Part::Forearm
        } else if has(&["arm"]) {
            Part::Arm
        } else {
            Part::Trunk
        }
    }
}

/// Which side of the body a [`Cone`] is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
    Middle,
}

impl Side {
    /// By a bone's name.
    pub fn of(bone: &str) -> Side {
        let b = bone.to_lowercase();
        if b.contains("left") {
            Side::Left
        } else if b.contains("right") {
            Side::Right
        } else {
            Side::Middle
        }
    }
}

/// A rounded cone from `a` (`ra` thick) to `b` (`rb`): a limb the cloth stays out of.
#[derive(Clone, Copy, Debug)]
pub struct Cone {
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
    pub part: Part,
    pub side: Side,
}

impl Cone {
    /// The point of its middle line nearest `p` and its thickness there.
    pub fn at(&self, p: Vec3) -> (Vec3, f32) {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        (self.a + ab * t, self.ra + (self.rb - self.ra) * t)
    }
}

/// How a figure holds itself: what is under its cloth, and whether it hangs at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stance {
    Up,
    Sits,
    Lies,
}

/// What moves a sheet in a pose (the pose's space, model units): everything but `root` and `carry` is measured from `root`.
#[derive(Clone, Debug)]
pub struct Drive {
    /// The middle of the fastening.
    pub root: Vec3,
    /// The bone it is fastened to: from the bind pose to this one.
    pub carry: Mat4,
    /// The shape the sheet leans toward: its points where the body alone would carry them (the first row is the fastening).
    pub target: Vec<Vec3>,
    pub cones: Vec<Cone>,
    /// Which way the hips face, level.
    pub front: Vec3,
    /// The trunk, from the hips up to the neck, and which way the chest faces.
    pub spine: Vec3,
    pub hips: Vec3,
    pub chest: Vec3,
    pub stance: Stance,
}

impl Drive {
    /// Part `t` of the way from this drive to `o`.
    pub fn mix(&self, o: &Drive, t: f32) -> Drive {
        Drive {
            root: self.root.lerp(o.root, t),
            carry: mix_mat(&self.carry, &o.carry, t),
            target: self.target.iter().zip(&o.target).map(|(a, b)| a.lerp(*b, t)).collect(),
            cones: self.cones.iter().zip(&o.cones).map(|(a, b)| Cone { a: a.a.lerp(b.a, t), b: a.b.lerp(b.b, t), ..*b }).collect(),
            front: self.front.lerp(o.front, t).normalize_or(o.front),
            spine: self.spine.lerp(o.spine, t),
            hips: self.hips.lerp(o.hips, t),
            chest: self.chest.lerp(o.chest, t).normalize_or(o.chest),
            stance: if t < 0.5 { self.stance } else { o.stance },
        }
    }

    /// Turned about the vertical through the pose's origin by `m`, a turn.
    pub fn turned(&self, m: &Mat4) -> Drive {
        let r = |v: Vec3| m.transform_vector3(v);
        Drive {
            root: r(self.root),
            carry: *m * self.carry,
            target: self.target.iter().map(|p| r(*p)).collect(),
            cones: self.cones.iter().map(|c| Cone { a: r(c.a), b: r(c.b), ..*c }).collect(),
            front: r(self.front),
            spine: r(self.spine),
            hips: r(self.hips),
            chest: r(self.chest),
            stance: self.stance,
        }
    }
}

/// Between two bone matrices, plainly: every point goes straight from one place to the other, so joints stay together (a limb turning
/// far shrinks a little on the way).
pub fn mix_mat(a: &Mat4, b: &Mat4, t: f32) -> Mat4 {
    *a + (*b - *a) * t
}

/// A sheet's numbers, from its settings.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    gravity: f32,
    keep: f32,
    shape: f32,
    air: f32,
    margin: f32,
    height: f32,
}

impl Feel {
    /// The figure's standing height (units).
    pub fn height(&self) -> f32 {
        self.height
    }

    /// `s` on a figure `height` units tall.
    pub fn of(s: &Sway, height: f32) -> Feel {
        Feel {
            gravity: 9.81 / PERSON_M * height * s.gravity.max(0.0),
            keep: (1.0 - s.damping.clamp(0.0, 0.999)).powf(STEP),
            shape: 0.15 * s.stiffness.clamp(0.0, 1.0),
            air: if s.closed { 0.6 } else { 1.0 },
            margin: s.radius.max(0.004) * height,
            height,
        }
    }
}

/// What is round a figure in its pose's space: up (the pose may lie on its back), how high the fastening's middle is above the ground,
/// and the wind (units a second).
#[derive(Clone, Copy, Debug)]
pub struct Around {
    pub up: Vec3,
    pub above: f32,
    pub wind: Vec3,
}

/// A [`Cone`] made ready for a step.
struct Rod {
    a: Vec3,
    ab: Vec3,
    inv: f32,
    ra: f32,
    dr: f32,
    axis: Vec3,
    level: bool,
    part: Part,
    lo: Vec3,
    hi: Vec3,
    /// How far back its arm points (0: it hangs or reaches forward, 1: well back).
    back: f32,
    /// Its place among the drive's cones.
    k: usize,
}

impl Rod {
    /// How far a cloak's point keeps from it, `t` of the way along it: `full`, or as near as it was built (`room`), but for an arm swung back
    /// only beside the shoulder: its elbow pushes all of the cloak.
    fn keep(&self, full: f32, room: f32, t: f32) -> f32 {
        let near = full.min(room);
        near + (full - near) * self.back * if self.part == Part::Arm { ((t - 0.3) / 0.4).clamp(0.0, 1.0) } else { 1.0 }
    }
}

/// How finely a [`Web`] is cut.
const CUTS: usize = 12;

/// What a skirt spans from leg to leg, before them and behind: level cuts through both legs, evenly from the hips down to the lowest
/// they reach. Without it the cloth followed each leg into the gap between them, like wide trousers.
struct Web {
    top: f32,
    step: f32,
    /// The legs' middles and thickness in each cut (left, right).
    cuts: [[(Vec3, f32); 2]; CUTS],
}

impl Web {
    /// Between the legs among `cones`; None without two.
    fn of(cones: &[Cone]) -> Option<Web> {
        let leg = |side: Side| cones.iter().filter(move |c| c.side == side && matches!(c.part, Part::Thigh | Part::Shin));
        let (top, low) = [Side::Left, Side::Right].map(|s| leg(s).fold((f32::MIN, f32::MAX), |(t, l), c| (t.max(c.a.y), l.min(c.a.y).min(c.b.y)))).into_iter().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))?;
        if top == f32::MIN || top - low < 1e-6 {
            return None;
        }
        let step = (top - low) / (CUTS - 1) as f32;
        // (Where the leg first comes down to that height; under a lifted foot what is lowest of it, from which the cloth hangs.)
        let at = |side: Side, y: f32| {
            let mut lowest = (Vec3::ZERO, 0.0, f32::MAX);
            for c in leg(side) {
                if y <= c.a.y && y >= c.b.y {
                    let t = (c.a.y - y) / (c.a.y - c.b.y).max(1e-9);
                    return (c.a.lerp(c.b, t), c.ra + (c.rb - c.ra) * t);
                }
                for (p, r) in [(c.a, c.ra), (c.b, c.rb)] {
                    if p.y < lowest.2 {
                        lowest = (p, r, p.y);
                    }
                }
            }
            (lowest.0, lowest.1)
        };
        Some(Web { top, step, cuts: std::array::from_fn(|k| [Side::Left, Side::Right].map(|s| at(s, top - step * k as f32))) })
    }

    /// Where `p`, a point of the sheet that belongs on the side `level`, is to the plane between the legs: its distance before it (less than
    /// none behind it), the way out, the legs' thickness there and how surely it lies between them (0 to 1).
    fn before(&self, p: Vec3, level: Vec3) -> Option<(f32, Vec3, f32, f32)> {
        let s = (self.top - p.y) / self.step;
        if !(0.0..=(CUTS - 1) as f32).contains(&s) {
            return None;
        }
        let k = (s as usize).min(CUTS - 2);
        let [(l, rl), (r, rr)] = [0, 1].map(|i| {
            let (a, b) = (self.cuts[k][i], self.cuts[k + 1][i]);
            (a.0.lerp(b.0, s - k as f32), a.1 + (b.1 - a.1) * (s - k as f32))
        });
        let across = Vec3::new(r.x - l.x, 0.0, r.z - l.z);
        let v = Vec3::new(p.x - l.x, 0.0, p.z - l.z);
        let l2 = across.length_squared();
        let t = v.dot(across) / l2.max(1e-12);
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        let normal = Vec3::new(-across.z, 0.0, across.x) / l2.sqrt();
        let side = normal.dot(level);
        let out = if side < 0.0 { -normal } else { normal };
        Some((v.dot(out), out, rl + (rr - rl) * t, (side.abs() * 4.0).min(1.0)))
    }
}

/// What the points of a step are held out of.
struct Body {
    rods: Vec<Rod>,
    /// Of a skirt on one who stands or walks.
    web: Option<Web>,
    middles: Vec<Vec3>,
    /// The seat's height and how far forward the knees are, of a sitter in a skirt.
    seat: Option<(f32, f32)>,
    /// The lowest the body reaches (along up), lying.
    low: Option<f32>,
    /// Both thighs about upright: slack under the belt folds in.
    straight: bool,
    stance: Stance,
}

/// A sheet being simulated: its points round the middle of its fastening, now and a step ago, and the speed it feels its fastening move at.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub x: Vec<Vec3>,
    pub prev: Vec<Vec3>,
    felt: Vec3,
}

impl Sheet {
    /// At rest at `x`.
    pub fn at(x: &[Vec3]) -> Sheet {
        Sheet { x: x.to_vec(), prev: x.to_vec(), felt: Vec3::ZERO }
    }

    /// The figure turned by `m`: `along` is the part of that turn the sheet takes with it at once (the rest is its lag).
    pub fn turn(&mut self, m: &Mat4, along: &Mat4) {
        for (x, prev) in self.x.iter_mut().zip(&mut self.prev) {
            let v = m.transform_vector3(*x - *prev);
            *x = along.transform_vector3(*x);
            *prev = *x - v;
        }
        self.felt = m.transform_vector3(self.felt);
    }

    /// One step of `h` seconds, the links and the body gone over `passes` times: the fastening at the first row of `d`'s target, moved by
    /// `moved` since the last step; `room`: how near each point may come to each cone (as built: [`room_of`]).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &Grid, d: &Drive, room: &[f32], feel: &Feel, around: &Around, moved: Vec3, h: f32, passes: usize) {
        let (n, cols) = (g.rest.len(), g.cols);
        let k = h / STEP;
        let stance = if around.up.y < 0.5 { Stance::Lies } else { d.stance };
        let lies = stance == Stance::Lies;
        // It feels a share of its fastening's speeding up and slowing down (game figures start and stop at once) and the air it moves through.
        let change = ((moved / h - self.felt) * (h / FOLLOW).min(1.0)).clamp_length_max(feel.gravity * MOST_PULL * h);
        self.felt += change;
        let blow = (around.wind - self.felt) * feel.air;
        let blow_way = blow.normalize_or_zero();
        let fall = -around.up * (feel.gravity * if lies { 0.25 } else { 1.0 });
        let keep = (if stance == Stance::Sits { feel.keep.min(0.9) } else { feel.keep }).powf(k);
        let most = 0.03 * feel.height * k;
        // (A lap: cloth pressed between limbs from many sides. It comes to rest by going only a part of the way each step.)
        let was = if stance == Stance::Sits && g.closed { self.x.clone() } else { Vec::new() };
        for i in cols..n {
            let row = (i / cols) as f32 / (g.rows - 1) as f32;
            // (More of the wind where the sheet stands across it, and on a skirt toward the hem.)
            let out = g.out(&self.x, i);
            let across = out.dot(blow_way).abs() / out.length().max(1e-12);
            let push = blow * (if g.closed { row } else { 1.0 } * (0.35 + 0.65 * across));
            let v = ((self.x[i] - self.prev[i]) * keep - change * (h * INERTIA)).clamp_length_max(most);
            self.prev[i] = self.x[i];
            self.x[i] += v + (fall + push) * (h * h);
        }
        for i in 0..cols {
            self.x[i] = d.target[i];
            self.prev[i] = d.target[i];
        }
        // Toward the shape it was built in, each point from the one above it, without speed; less the lower it hangs.
        for r in 1..g.rows {
            let shape = if lies { 0.5 } else { feel.shape * (1.6 - 1.2 * r as f32 / (g.rows - 1) as f32) };
            let shape = 1.0 - (1.0 - shape.clamp(0.0, 1.0)).powf(k);
            for i in r * cols..(r + 1) * cols {
                let to = self.x[i - cols] + (d.target[i] - d.target[i - cols]);
                let pull = (to - self.x[i]) * shape;
                self.x[i] += pull;
                self.prev[i] += pull;
            }
        }
        // (A build taller or shorter than the piece's own body: its cloth as much longer.)
        let unit = (d.target[cols] - d.target[0]).length() / (g.rest[cols] - g.rest[0]).length().max(1e-6);
        let body = self.body(g, d, feel, around.up, stance);
        if !g.closed && stance == Stance::Up {
            self.shrug(g, d, room, feel, &body);
        }
        for _ in 0..passes {
            for l in &g.links {
                let (a, b) = (l.a as usize, l.b as usize);
                let v = self.x[b] - self.x[a];
                let d2 = v.length_squared();
                let (len, most) = (l.len * unit, l.most * unit);
                let (to, firm) = if d2 > most * most { (most, l.pull) } else if d2 < len * len { (len, l.push) } else { continue };
                let dist = d2.sqrt().max(1e-9);
                let fix = v * ((dist - to) / dist * firm);
                if a < cols {
                    self.x[b] -= fix;
                } else if b < cols {
                    self.x[a] += fix;
                } else {
                    self.x[a] += fix * 0.5;
                    self.x[b] -= fix * 0.5;
                }
            }
            for i in cols..n {
                let v = self.x[i] - self.x[i % cols];
                let (l2, most) = (v.length_squared(), g.reach[i] * unit * 1.01);
                if l2 > most * most {
                    self.x[i] = self.x[i % cols] + v * (most / l2.sqrt());
                }
            }
            self.collide(g, d, room, feel, around, &body);
        }
        for (i, was) in was.iter().enumerate().skip(cols) {
            let back = (*was - self.x[i]) * 0.75f32.powf(k);
            self.x[i] += back;
            self.prev[i] += back;
        }
    }

    fn body(&self, g: &Grid, d: &Drive, feel: &Feel, up: Vec3, stance: Stance) -> Body {
        let back = |c: &Cone| {
            let arm = d.cones.iter().find(|a| a.part == Part::Arm && a.side == c.side).filter(|_| matches!(c.part, Part::Arm | Part::Forearm));
            arm.map_or(0.0, |a| (((a.a - a.b).normalize_or_zero().dot(d.chest) - 0.1) / 0.3).clamp(0.0, 1.0))
        };
        let rods = d
            .cones
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let ab = c.b - c.a;
                let axis = ab.normalize_or_zero();
                let r = Vec3::splat(c.ra.max(c.rb) + feel.margin);
                Rod { a: c.a, ab, inv: 1.0 / ab.length_squared().max(1e-12), ra: c.ra, dr: c.rb - c.ra, axis, level: axis.y.abs() < 0.6, part: c.part, back: back(c), lo: c.a.min(c.b) - r, hi: c.a.max(c.b) + r, k }
            })
            .collect();
        let thighs = || d.cones.iter().filter(|c| c.part == Part::Thigh);
        let seat = (stance == Stance::Sits && g.closed).then(|| (thighs().map(|c| c.a.y.min(c.b.y) - c.ra).fold(f32::MAX, f32::min), thighs().map(|c| c.b.dot(d.front)).fold(f32::MIN, f32::max))).filter(|s| s.0 < f32::MAX);
        let low = (stance == Stance::Lies).then(|| d.cones.iter().map(|c| (c.a.dot(up) - c.ra).min(c.b.dot(up) - c.rb)).fold(f32::MAX, f32::min)).filter(|l| *l < f32::MAX);
        let straight = thighs().all(|c| (c.b - c.a).normalize_or(-Vec3::Y).y < -0.75);
        let web = Web::of(&d.cones).filter(|_| g.closed && stance == Stance::Up);
        Body { rods, web, middles: (0..g.rows).map(|r| g.middle(&d.target, r)).collect(), seat, low, straight, stance }
    }

    /// The top of a cloak out of an arm that swings back as high as it (a runner's elbow), which would come through between the fastening and
    /// the row below it.
    fn shrug(&mut self, g: &Grid, d: &Drive, room: &[f32], feel: &Feel, body: &Body) {
        let nc = d.cones.len() + 1;
        let up = d.spine.normalize_or(Vec3::Y);
        for c in body.rods.iter().filter(|c| c.back > 0.0) {
            // (Behind an arm that hangs, over one that points back.)
            let way = up * 1.1 - d.chest;
            let out = (way - c.axis * way.dot(c.axis)).normalize_or(-d.chest);
            for i in 0..g.cols {
                let v = self.x[i] - c.a;
                let t = (v.dot(c.ab) * c.inv).clamp(0.0, 1.0);
                let v = v - c.ab * t;
                let keep = c.keep(c.ra + c.dr * t + feel.margin, room[i * nc + c.k], t);
                let on = v.dot(out);
                let far = (keep * keep - v.length_squared() + on * on).max(0.0).sqrt() - on;
                if v.length_squared() < keep * keep {
                    // (The cloth beside it goes along, less the farther off: one point alone would stand out as a spike.)
                    for k in 0..g.cols {
                        let to = d.target[k] + out * (far * (1.0 - 0.3 * i.abs_diff(k) as f32));
                        let more = (to - self.x[k]).dot(out).max(0.0);
                        self.x[k] += out * more;
                    }
                }
            }
        }
        self.prev[..g.cols].copy_from_slice(&self.x[..g.cols]);
    }

    /// Every point out of the body and the ground, without speed (a leg swinging through the cloth moves it, doesn't fling it).
    fn collide(&mut self, g: &Grid, d: &Drive, room: &[f32], feel: &Feel, around: &Around, body: &Body) {
        let nc = d.cones.len() + 1;
        let h = feel.height;
        let spine = d.spine.length_squared().max(1e-12);
        for i in g.cols..g.rest.len() {
            let r = i / g.cols;
            let mut p = self.x[i];
            let before = p;
            let round = d.target[i] - body.middles[r];
            let level = Vec3::new(round.x, 0.0, round.z).normalize_or(d.front);
            if g.closed && body.stance == Stance::Up && r <= 4 && (body.straight || level.dot(d.front) < 0.1) {
                // (Slack from a hem that rides up a calf folds inward under the belt instead of standing out in a bulge, as far as the body lets it.)
                let over = (p - d.target[i]).dot(level) - 0.010 * r as f32 * h;
                p -= level * over.max(0.0) * if r == 4 { 0.3 } else { 0.6 };
            }
            if let Some((far, out, rad, sure)) = body.web.as_ref().and_then(|w| w.before(p, level)) {
                // (In the order they were built in: nothing else keeps the columns of slack cloth from sliding past each other along the plane.)
                let (a, b, ..) = g.beside(i);
                let along = out.cross(Vec3::Y);
                let along = if along.dot(d.target[b] - d.target[a]) < 0.0 { -along } else { along };
                let least = |q: usize| (d.target[i] - d.target[q]).length() * 0.3;
                let before = (least(a) - (p - self.x[a]).dot(along)).max(0.0);
                let after = (least(b) - (self.x[b] - p).dot(along)).max(0.0);
                p += along * ((before - after) * 0.5 * sure);
                p += out * ((rad + feel.margin).min(room[i * nc + nc - 1]) - far).max(0.0) * sure;
            }
            for c in &body.rods {
                if p.y < c.lo.y || p.y > c.hi.y || p.x < c.lo.x || p.x > c.hi.x || p.z < c.lo.z || p.z > c.hi.z {
                    continue;
                }
                let t = ((p - c.a).dot(c.ab) * c.inv).clamp(0.0, 1.0);
                let (q, rad) = (c.a + c.ab * t, c.ra + c.dr * t);
                let mut keep = if g.closed { (rad + feel.margin).min(room[i * nc + c.k]) } else { c.keep(rad + feel.margin, room[i * nc + c.k], t) };
                if g.closed && (c.part == Part::Shin || c.part == Part::Thigh && r > 1 && body.stance == Stance::Up) {
                    // (What shows under the hem: never nearer than the limb is thick, however tight the cloth was built. A thigh lifted in a
                    // stride comes to where the cloth lay nearer to what is thinner of it; a sitter's lap would slide off it.)
                    keep = keep.max(rad + feel.margin * if c.part == Part::Shin { 1.0 } else { 0.5 });
                }
                let v = p - q;
                if keep <= 0.0 || v.length_squared() >= keep * keep {
                    continue;
                }
                let ahead = level.dot(d.front);
                let way = match (body.stance, c.part, c.level) {
                    // (On its back or side: out from the cloth's own middle.)
                    (Stance::Lies, ..) => round,
                    // (The lap lies on the thighs, the back stays behind them.)
                    (_, Part::Thigh, true) if g.closed => level * 0.35 + Vec3::Y * (ahead + 0.55).max(0.0) * 2.0,
                    (Stance::Sits, Part::Shin, _) if g.closed => d.front * (ahead + 0.6).max(0.0) + level * 0.4,
                    // (A cloak is behind everything it could meet.)
                    (_, Part::Thigh | Part::Shin, _) if !g.closed => level * 0.4 - d.front,
                    (_, Part::Arm | Part::Forearm, _) => level * 0.5 - d.front * 0.5 + v.normalize_or_zero() * 0.4,
                    _ => level,
                };
                let out = (way - c.axis * way.dot(c.axis)).normalize_or(v.normalize_or(level));
                // (Hardly in it and not on the wrong side, which a sitter's bent legs have none of: the shortest way, or it would jump to and fro beside the limb.)
                let far = v.length();
                let away = v / far.max(1e-9);
                let along = v.dot(c.axis);
                // (Over its end, a knee, the way is out of the round end.)
                let side = if body.stance == Stance::Sits { 1.0 } else { ((away.dot(out) + 0.3) / 0.3).clamp(0.0, 1.0) };
                let graze = (4.0 * far / keep - 3.0).max(1.5 * along.abs() / far.max(1e-9)).clamp(0.0, 1.0) * side;
                let beside = v - out * v.dot(out) - c.axis * along;
                let to = c.axis * along + beside + out * (keep * keep - beside.length_squared() - along * along).max(0.0).sqrt();
                p = q + to.lerp(away * keep, graze);
            }
            if !g.closed && body.stance != Stance::Lies {
                // (A cloak flies, but never over the shoulders: beside the upper trunk it stays behind the chest, as far forward as its fastening.)
                let t = (p - d.hips).dot(d.spine) / spine;
                if t > 0.55 {
                    let fore = |q: Vec3| (q - d.hips).dot(d.chest);
                    let over = fore(p) - fore(d.target[i % g.cols]).max(0.0);
                    p -= d.chest * over.max(0.0) * ((t - 0.55) * 5.0).min(1.0);
                }
            }
            if let Some((y, knees)) = body.seat {
                // (On what it sits on, more and more so from the knees back.)
                let on = ((knees - 0.01 * h - p.dot(d.front)) / (0.08 * h)).clamp(0.0, 1.0);
                p.y += (y - p.y).max(0.0) * on;
            }
            if let Some(y) = body.low {
                p += around.up * (y - p.dot(around.up)).max(0.0);
            }
            p += around.up * (feel.margin * 0.7 - around.above - p.dot(around.up)).max(0.0);
            let push = p - before;
            if push != Vec3::ZERO {
                // (What meets a limb stops against it and drags a little along it.)
                let v = before - self.prev[i];
                let against = push * (v.dot(push).min(0.0) / push.length_squared().max(1e-18));
                self.prev[i] = p - (v - against) * 0.92;
            }
            self.x[i] = p;
        }
    }
}

/// How near each point of `g` may come to each of `cones` on a body at rest (`carry`, `root`: [`Drive`]): no nearer than it was built (a
/// waist's cloth lies on the hip), and after the cones to the plane between the legs ([`Web`]). An arm hanging beside a cloak at rest
/// swings behind it: only the cloak's top is held so near it, and only near the shoulder.
pub fn room_of(g: &Grid, carry: Mat4, root: Vec3, cones: &[Cone]) -> Vec<f32> {
    let target: Vec<Vec3> = g.rest.iter().map(|p| carry.transform_point3(*p) - root).collect();
    let web = Web::of(cones).filter(|_| g.closed);
    let mut out = Vec::with_capacity(target.len() * (cones.len() + 1));
    for (i, q) in target.iter().enumerate() {
        out.extend(cones.iter().map(|c| if matches!(c.part, Part::Arm | Part::Forearm) && i >= 3 * g.cols { f32::MAX } else { q.distance(c.at(*q).0) * 0.98 }));
        let round = *q - g.middle(&target, i / g.cols);
        out.push(web.as_ref().and_then(|w| w.before(*q, Vec3::new(round.x, 0.0, round.z).normalize_or_zero())).map_or(f32::MAX, |w| w.0 * 0.98));
    }
    out
}

/// A piece's sheet in a pose.
pub struct PoseCloth {
    pub grid: Arc<Grid>,
    pub drive: Drive,
    pub room: Rc<Vec<f32>>,
    pub feel: Feel,
    settled: OnceCell<Vec<Vec3>>,
}

/// Steps ([`Care::Light`]'s) a pose's sheet settles for: a second and a half of a figure standing still, its swing dying soon.
const SETTLE_STEPS: usize = 90;

impl PoseCloth {
    pub fn new(grid: Arc<Grid>, drive: Drive, room: Rc<Vec<f32>>, feel: Feel) -> PoseCloth {
        PoseCloth { grid, drive, room, feel, settled: OnceCell::new() }
    }

    /// The sheet of a figure standing still in the pose for good, worked out when first asked for: the same every time.
    pub fn settled(&self) -> &[Vec3] {
        self.settled.get_or_init(|| {
            let feel = Feel { keep: 0.93, ..self.feel };
            let around = Around { up: Vec3::Y, above: self.drive.root.y, wind: Vec3::ZERO };
            let (h, passes, _) = Care::Light.steps();
            let mut s = Sheet::at(&self.drive.target);
            for _ in 0..SETTLE_STEPS {
                s.step(&self.grid, &self.drive, &self.room, &feel, &around, Vec3::ZERO, h, passes);
            }
            s.x
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::ModelPart;

    /// A tube of cloth (a skirt: `r` wide at the top, wider at the hem) from 1.0 down to 0.3 round a body of bones, legs inside it.
    fn skirted(legs_to: f32) -> Model {
        let mut m = Model::still(Vec::new(), Vec::new(), None);
        (m.nodes[0].name, m.nodes[0].t, m.inverse_bind[0]) = ("Hips".into(), Vec3::Y, Mat4::from_translation(-Vec3::Y));
        for (side, x) in [("Left", 0.1), ("Right", -0.1)] {
            for (k, (bone, y)) in [("UpLeg", 1.0), ("Leg", 0.5), ("Foot", 0.05)].into_iter().enumerate() {
                let parent = if k == 0 { 0 } else { m.nodes.len() - 1 };
                let rest = m.pose(None, 0.0)[parent];
                m.add_joint(&format!("{side}{bone}"), parent, rest, Vec3::new(x, y, 0.0));
            }
        }
        let mut tube = |c: Vec3, (y0, r0): (f32, f32), (y1, r1): (f32, f32), joint: u16| {
            let first = m.vertices.len() as u16;
            for r in 0..=8u16 {
                let t = r as f32 / 8.0;
                for k in 0..16u16 {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    let d = Vec3::new(a.sin(), 0.0, a.cos());
                    let pos = Vec3::new(c.x, y0 + (y1 - y0) * t, c.z) + d * (r0 + (r1 - r0) * t);
                    m.vertices.push(SkinVertex { pos, normal: d, uv: gfx::math::Vec2::ZERO, joints: [joint, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0], color: crate::model::WHITE });
                    if r < 8 {
                        let (a, b) = (first + r * 16 + k, first + r * 16 + (k + 1) % 16);
                        m.indices.extend([a, b, a + 16, b, b + 16, a + 16]);
                    }
                }
            }
        };
        tube(Vec3::ZERO, (0.999, 0.2), (0.3, 0.3), 0);
        for (x, j) in [(0.1, 2), (-0.1, 5)] {
            tube(Vec3::new(x, 0.0, 0.0), (legs_to, 0.06), (0.05, 0.05), j);
        }
        m
    }

    fn skirt() -> ModelDef {
        ModelDef { part: Some(ModelPart { slot: "outfit".into(), ..Default::default() }), sway: Some(Sway { closed: true, hangs_from: "hips".into(), ..Default::default() }), ..ModelDef::new("skirt", "m.glb") }
    }

    fn laid(m: &mut Model) -> Grid {
        // (Only the cloth's own tube, the first 144 vertices, as the bones of a real skirt say it.)
        let cloth: Vec<bool> = (0..m.vertices.len()).map(|i| i < 144).collect();
        let rest = m.pose(None, 0.0)[0];
        Grid::build(m, &cloth, (0, rest), 0.999, Vec3::ZERO, skirt().sway.as_ref().unwrap()).unwrap()
    }

    /// The drive of a body standing upright with its shins at `x` forward.
    fn drive(g: &Grid, stride: f32) -> Drive {
        let root = g.middle(&g.rest, 0);
        let leg = |x: f32, z: f32, part, y: (f32, f32)| Cone { a: Vec3::new(x, y.0, z * (1.0 - y.0)) - root, b: Vec3::new(x, y.1, z * (1.0 - y.1)) - root, ra: 0.06, rb: 0.05, part, side: if x > 0.0 { Side::Left } else { Side::Right } };
        let mut cones = Vec::new();
        for (x, z) in [(0.1, stride), (-0.1, -stride)] {
            cones.extend([leg(x, z, Part::Thigh, (1.0, 0.5)), leg(x, z, Part::Shin, (0.5, 0.05))]);
        }
        Drive { root, carry: Mat4::IDENTITY, target: g.rest.iter().map(|p| *p - root).collect(), cones, front: Vec3::Z, spine: Vec3::Y * 0.5, hips: Vec3::ZERO, chest: Vec3::Z, stance: Stance::Up }
    }

    fn run(g: &Grid, s: &mut Sheet, d: &Drive, moved: Vec3, steps: usize, care: Care) {
        let (h, passes, _) = care.steps();
        let room = room_of(g, Mat4::IDENTITY, d.root, &drive(g, 0.0).cones);
        let around = Around { up: Vec3::Y, above: d.root.y, wind: Vec3::ZERO };
        for _ in 0..steps {
            s.step(g, d, &room, &Feel::of(skirt().sway.as_ref().unwrap(), 1.7), &around, moved * h, h, passes);
        }
    }

    /// How fast the sheet's fastest point moves in the next tenth of a second of a figure standing still.
    fn speed(g: &Grid, s: &mut Sheet, d: &Drive, care: Care) -> f32 {
        let was = s.x.clone();
        run(g, s, d, Vec3::ZERO, (0.1 / care.steps().0) as usize, care);
        s.x.iter().zip(&was).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) / 0.1
    }

    #[test]
    fn a_sheet_hangs_still_on_a_standing_figure_and_swings_on_after_it_stops() {
        for care in [Care::Full, Care::Light] {
            let g = laid(&mut skirted(0.55));
            let d = drive(&g, 0.0);
            let mut s = Sheet::at(&d.target);
            let (h, ..) = care.steps();
            // (A tube this even folds itself slowly for some seconds before it is quite still.)
            run(&g, &mut s, &d, Vec3::ZERO, (10.0 / h) as usize, care);
            let still = speed(&g, &mut s, &d, care);
            assert!(still < 0.01, "{care:?}: at rest it moves {still} a second");
            let hung = s.x.clone();
            let hem = |s: &Sheet| g.middle(&s.x, g.rows - 1);
            assert!((hem(&s).y - g.middle(&d.target, g.rows - 1).y).abs() < 0.03, "it hangs as long as it is: {}", hem(&s));
            // Walking on, the hem trails; stopped, it swings past and comes to rest where it hung.
            run(&g, &mut s, &d, Vec3::Z * 2.0, (1.0 / h) as usize, care);
            assert!(hem(&s).z < -0.01, "{care:?}: it trails: {}", hem(&s));
            run(&g, &mut s, &d, Vec3::ZERO, (0.1 / h) as usize, care);
            let on = speed(&g, &mut s, &d, care);
            assert!(on > 0.05, "{care:?}: it swings on after the stop: {on}");
            run(&g, &mut s, &d, Vec3::ZERO, (10.0 / h) as usize, care);
            let (now, then) = (hem(&s), hem(&Sheet::at(&hung)));
            assert!(now.distance(then) < 0.02 && speed(&g, &mut s, &d, care) < 0.02, "{care:?}: it hangs again where it hung: {now}, {then}");
        }
    }

    #[test]
    fn a_sheet_stays_outside_the_legs_and_above_the_ground() {
        let g = laid(&mut skirted(0.55));
        for care in [Care::Full, Care::Light] {
            let mut s = Sheet::at(&drive(&g, 0.0).target);
            let (h, ..) = care.steps();
            for k in 0..(3.0 / h) as usize {
                let d = drive(&g, 0.5 * (k as f32 * h * 6.0).sin());
                run(&g, &mut s, &d, Vec3::Z * 1.5, 1, care);
                for (i, p) in s.x.iter().enumerate().skip(g.cols) {
                    for c in d.cones.iter().filter(|c| c.part == Part::Shin) {
                        let (q, r) = c.at(*p);
                        assert!(p.distance(q) > r - 0.02, "{care:?}, step {k}: point {i} is {} in a shin {r} thick", p.distance(q));
                    }
                    assert!(p.y + d.root.y > 0.0, "through the ground");
                    assert!(p.is_finite());
                }
            }
        }
    }

    #[test]
    fn a_skirt_spans_from_leg_to_leg_in_a_stride() {
        let g = laid(&mut skirted(0.55));
        for (care, stride, speed) in [(Care::Full, 0.4, 1.5), (Care::Full, 0.6, 3.0), (Care::Light, 0.4, 1.5), (Care::Light, 0.6, 3.0)] {
            let mut s = Sheet::at(&drive(&g, 0.0).target);
            let (h, ..) = care.steps();
            for k in 0..(3.0 / h) as usize {
                let d = drive(&g, stride * (k as f32 * h * 6.0).sin());
                run(&g, &mut s, &d, Vec3::Z * speed, 1, care);
                let web = Web::of(&d.cones).unwrap();
                for i in 2 * g.cols..g.rest.len() {
                    let round = d.target[i] - g.middle(&d.target, i / g.cols);
                    let Some((far, _, thick, sure)) = web.before(s.x[i], Vec3::new(round.x, 0.0, round.z).normalize()) else { continue };
                    // (Beside a leg there is no before and behind.)
                    assert!(sure < 0.9 || far > thick, "{care:?}, stride {stride}, step {k}: point {i} is {far} before the plane between legs {thick} thick");
                }
            }
        }
    }

    /// A cloak: the back half of a tube round a body, from 1.4 down to 0.3.
    fn cloak() -> Grid {
        let mut m = Model::still(Vec::new(), Vec::new(), None);
        (m.nodes[0].name, m.nodes[0].t, m.inverse_bind[0]) = ("Spine2".into(), Vec3::Y * 1.4, Mat4::from_translation(Vec3::Y * -1.4));
        for r in 0..=8u16 {
            for k in 0..=16u16 {
                let (t, a) = (r as f32 / 8.0, (k as f32 / 16.0 - 0.5) * 3.4);
                let d = Vec3::new(a.sin(), 0.0, -a.cos());
                let pos = Vec3::Y * (1.399 - 1.1 * t) + d * Vec3::new(0.24 + 0.05 * t, 0.0, 0.14 + 0.07 * t);
                m.vertices.push(SkinVertex { pos, normal: d, uv: gfx::math::Vec2::ZERO, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: crate::model::WHITE });
                if r < 8 && k < 16 {
                    let a = r * 17 + k;
                    m.indices.extend([a, a + 1, a + 17, a + 1, a + 18, a + 17]);
                }
            }
        }
        let rest = m.pose(None, 0.0)[0];
        let all = vec![true; m.vertices.len()];
        Grid::build(&mut m, &all, (0, rest), 1.399, Vec3::ZERO, &Sway::default()).unwrap()
    }

    /// The drive of one who wears it, the left arm hanging, the right one's elbow and hand at `elbow` and `hand` (from the floor).
    fn wearer(g: &Grid, elbow: Vec3, hand: Vec3) -> Drive {
        let root = Vec3::Y * 1.0;
        let rod = |a: Vec3, b: Vec3, (ra, rb): (f32, f32), part, side| Cone { a: a - root, b: b - root, ra, rb, part, side };
        let arm = |x: f32, e: Vec3, h: Vec3, side| [rod(Vec3::new(x, 1.35, 0.0), e, (0.055, 0.06), Part::Arm, side), rod(e, h, (0.06, 0.05), Part::Forearm, side)];
        let mut cones = vec![rod(Vec3::Y, Vec3::Y * 1.4, (0.1, 0.1), Part::Trunk, Side::Middle)];
        cones.extend(arm(0.17, Vec3::new(0.2, 1.07, 0.0), Vec3::new(0.2, 0.8, 0.03), Side::Left));
        cones.extend(arm(-0.17, elbow, hand, Side::Right));
        Drive { root, carry: Mat4::IDENTITY, target: g.rest.iter().map(|p| *p - root).collect(), cones, front: Vec3::Z, spine: Vec3::Y * 0.4, hips: Vec3::ZERO, chest: Vec3::Z, stance: Stance::Up }
    }

    #[test]
    fn an_arm_swung_back_stays_inside_a_cloak_and_a_hanging_one_leaves_it_as_it_hangs() {
        let g = cloak();
        let down = wearer(&g, Vec3::new(-0.2, 1.07, 0.0), Vec3::new(-0.2, 0.8, 0.03));
        let room = room_of(&g, Mat4::IDENTITY, down.root, &down.cones);
        let around = Around { up: Vec3::Y, above: 1.0, wind: Vec3::ZERO };
        let feel = Feel::of(&Sway::default(), 1.7);
        // The elbow drawn back as a bow is, low as in a run, and at the height of the shoulders.
        let bow = (Vec3::new(-0.3, 1.33, -0.24), Vec3::new(-0.12, 1.38, -0.05));
        let run = (Vec3::new(-0.25, 1.2, -0.24), Vec3::new(-0.27, 1.0, -0.1));
        let high = (Vec3::new(-0.22, 1.38, -0.27), Vec3::new(-0.25, 1.15, -0.25));
        for care in [Care::Full, Care::Light] {
            let (h, passes, _) = care.steps();
            let steps = (1.5 / h) as usize;
            let mut s = Sheet::at(&down.target);
            for _ in 0..steps {
                s.step(&g, &down, &room, &feel, &around, Vec3::ZERO, h, passes);
            }
            assert_eq!(&s.x[..g.cols], &down.target[..g.cols], "{care:?}: the top row lies where it is fastened");
            let off = s.x.iter().zip(&down.target).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(off < 0.08, "{care:?}: it hangs as built beside resting arms: {off}");
            for (name, (elbow, hand)) in [("bow", bow), ("run", run), ("high", high)] {
                let d = wearer(&g, elbow, hand);
                for k in 0..steps {
                    // (The arm goes there within a third of a second.)
                    let to = down.mix(&d, (k as f32 * h * 3.0).min(1.0));
                    s.step(&g, &to, &room, &feel, &around, Vec3::ZERO, h, passes);
                }
                for (i, p) in s.x.iter().enumerate() {
                    for c in d.cones.iter().filter(|c| c.side == Side::Right) {
                        let (q, r) = c.at(*p);
                        // (Beside the shoulder the cloth lies on the arm as it was built.)
                        let near = c.part == Part::Arm && q.distance(c.a) < 0.7 * c.a.distance(c.b);
                        assert!(near || p.distance(q) > r - 0.01, "{care:?}, {name}: point {i} is {} in an arm {r} thick", p.distance(q));
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_steps_give_the_same_sheet() {
        let go = || {
            let g = laid(&mut skirted(0.55));
            let mut s = Sheet::at(&drive(&g, 0.0).target);
            for k in 0..200 {
                run(&g, &mut s, &drive(&g, 0.4 * (k as f32 * 0.05).sin()), Vec3::new(0.3, 0.0, 1.0), 1, Care::Full);
            }
            s
        };
        assert_eq!(go(), go());
        let g = std::sync::Arc::new(laid(&mut skirted(0.55)));
        let pose = || PoseCloth::new(g.clone(), drive(&g, 0.2), Rc::new(room_of(&g, Mat4::IDENTITY, drive(&g, 0.0).root, &drive(&g, 0.0).cones)), Feel::of(skirt().sway.as_ref().unwrap(), 1.7));
        assert_eq!(pose().settled(), pose().settled());
    }

    #[test]
    fn cut_off_legs_are_hidden_under_a_skirt_and_whole_ones_kept() {
        let above = |m: &Model| m.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|&i| i >= 144 && m.vertices[i as usize].pos.y > 0.55)).count();
        for (legs_to, kept) in [(0.75, false), (0.999, true)] {
            let mut m = skirted(legs_to);
            assert!(above(&m) > 0);
            laid(&mut m);
            assert_eq!(above(&m) > 0, kept, "legs up to {legs_to}");
        }
    }

    #[test]
    fn what_is_a_sheet_is_the_rule_the_manual_tells() {
        let def = |slot: &str, sway: Option<Sway>| ModelDef { part: Some(ModelPart { slot: slot.into(), ..Default::default() }), sway, ..ModelDef::new("p", "p.glb") };
        let s = Sway::default;
        assert!(!is_sheet(&def("cloak", None)), "it says nothing: rigid, as built");
        assert!(is_sheet(&def("cloak", Some(s()))));
        assert!(is_sheet(&def("outfit", Some(Sway { closed: true, ..s() }))));
        assert!(is_sheet(&def("outfit", Some(Sway { hangs_from: "Hips".into(), ..s() }))));
        assert!(!is_sheet(&def("hair", Some(s()))), "hair hangs on its chains");
        assert!(!is_sheet(&def("cloak", Some(Sway { form: SwayForm::Chains, ..s() }))));
        assert!(is_sheet(&def("hair", Some(Sway { form: SwayForm::Sheet, ..s() }))));
        // Without Sway… bones: all of the piece below the bone it names.
        let mut m = skirted(0.55);
        let joints = m.joints.len();
        let g = sheet_of(&skirt(), &mut m, None).unwrap();
        assert_eq!((g.first, g.rest.len(), m.joints.len()), (joints, 128, joints + 128));
        assert!(m.vertices[60].joints.iter().all(|&j| j as usize >= joints), "the vertices follow the sheet's points");
        let other = ModelDef { sway: Some(Sway { hangs_from: "Tail".into(), closed: true, ..s() }), ..skirt() };
        assert!(sheet_of(&other, &mut skirted(0.55), None).is_none(), "no such bone: as built");
    }
}
