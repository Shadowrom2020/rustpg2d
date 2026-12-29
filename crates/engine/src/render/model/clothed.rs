//! What a pose does with the cloth of the pieces worn in it: a sheet's drive (its fastening, the limbs it is held out of, how the figure
//! holds itself: [`sheet_pose`]) for skirts and cloaks ([`super::super::cloth`]), the chains ([`sway_pose`]) for hair, beards and tails
//! ([`super::super::sway`]).

use super::super::cloth::{Cone, Drive, Feel, Grid, Part, PoseCloth, Side, Stance};
use super::super::sway::{Capsule, Params, PoseChain, PoseSway, Rig};
use super::*;
use crate::defs::{Sway, SwayCollider};

/// A body in a pose, as the cloth worn on it asks it: its model, its joints (`world`), its skinning transforms (`sw`) and the pose's turn.
#[derive(Clone, Copy)]
pub(super) struct Wearer<'a> {
    pub(super) l: &'a Loaded,
    pub(super) sw: &'a [Mat4],
    pub(super) world: &'a [Mat4],
    pub(super) yaw: f32,
}

impl Wearer<'_> {
    fn turn(&self) -> Mat4 {
        Mat4::from_rotation_y(self.yaw)
    }

    fn node(&self, name: &str) -> Option<usize> {
        self.l.model.nodes.iter().position(|n| n.name.eq_ignore_ascii_case(name)).filter(|&n| n < self.world.len())
    }

    /// Where a bone ends: `to`, or its first child when that is empty.
    fn end(&self, from: usize, to: &str) -> Option<usize> {
        if to.is_empty() { (0..self.world.len()).find(|&n| self.l.model.nodes[n].parent == Some(from) && self.l.model.joints.contains(&n)) } else { self.node(to) }
    }
}

impl Loaded {
    /// What the model check says of a piece's cloth.
    pub(super) fn cloth_note(&self) -> Vec<String> {
        let Some(s) = &self.def.sway else { return Vec::new() };
        let mut out = Vec::new();
        match (&self.grid, &self.rig) {
            (Some(g), _) => {
                let from = self.model.nodes.get(g.anchor).map_or("", |n| n.name.as_str());
                out.push(format!("its cloth is a sheet of {} by {} points{}, hanging from {from}", g.cols, g.rows, if g.closed { " all round" } else { "" }));
            }
            (None, Some(r)) if !r.chains.is_empty() => out.push(format!("what swings on it hangs on {} chains", r.chains.len())),
            _ if s.hangs_from.trim().is_empty() => out.push("! it has cloth that swings, but its file has no bones named Sway… and it doesn't say what bone the cloth hangs from".to_string()),
            _ => out.push(format!("! its cloth hangs from {}, which its file doesn't have or below which it has nothing", s.hangs_from.trim())),
        }
        out
    }
}

/// Piece `p`'s sheet in the pose of its wearer; its joints in `bones` are set to it, hanging at rest (`still`: a picture) or as the body
/// alone carries it (a live pose: [`super::super::moving`] moves it on). `fit`: how it sits on this body ([`fit_of`]). None when the body lacks
/// the bone it is fastened to.
pub(super) fn sheet_pose(p: &Loaded, w: Wearer, fit: Option<(Mat4, f32)>, still: bool, bones: &mut [Mat4]) -> Option<PoseCloth> {
    let (grid, s) = (p.grid_on(&w.l.def.id, fit)?, p.def.sway.as_ref()?);
    let anchor = w.node(&p.model.nodes[grid.anchor].name)?;
    let of_body = format!("{} {:?}", w.l.def.id, w.l.def.bone_scales);
    let known = p.rooms.borrow().get(&of_body).cloned();
    let room = known.unwrap_or_else(|| {
        let world = w.l.model.pose(None, 0.0);
        let sw = w.l.skin_world(&world);
        let rest = drive_of(&grid, s, p, Wearer { l: w.l, sw: &sw, world: &world, yaw: 0.0 }, anchor);
        let room = std::rc::Rc::new(super::super::cloth::room_of(&grid, rest.carry, rest.root, &rest.cones));
        p.rooms.borrow_mut().insert(of_body, room.clone());
        room
    });
    let pose = PoseCloth::new(grid.clone(), drive_of(&grid, s, p, w, anchor), room, Feel::of(s, w.l.height));
    grid.bones(if still { pose.settled() } else { &pose.drive.target }, pose.drive.root, pose.drive.carry, bones);
    Some(pose)
}

/// What a sheet stays out of when its settings name nothing: the legs, the arms and the trunk by the bones' usual names (Mixamo's and Meshy's),
/// as thick as the figure kit's are at most.
fn usual_colliders() -> &'static [SwayCollider] {
    static USUAL: std::sync::LazyLock<Vec<SwayCollider>> = std::sync::LazyLock::new(|| {
        let limb = |bone: &str, to: &str, radius: f32| ["Left", "Right"].map(|side| SwayCollider { bone: format!("{side}{bone}"), to: format!("{side}{to}"), radius });
        let mut all = vec![SwayCollider { bone: "Hips".into(), to: "neck".into(), radius: 0.09 }];
        all.extend([limb("UpLeg", "Leg", 0.045), limb("Leg", "Foot", 0.05), limb("Arm", "ForeArm", 0.05), limb("ForeArm", "Hand", 0.035)].concat());
        all
    });
    &USUAL
}

/// What moves sheet `g` of piece `p` in the pose of its wearer, fastened to the body's node `anchor`.
fn drive_of(g: &Grid, s: &Sway, p: &Loaded, w: Wearer, anchor: usize) -> Drive {
    let (turn, h, m) = (w.turn(), w.l.height, &w.l.model);
    let at = |n: usize| turn.transform_point3(w.world[n].w_axis.truncate());
    let find = |name: &str| m.node(name).filter(|&n| n < w.world.len());
    let carry = turn * w.sw[anchor] * g.anchor_rest.inverse();
    let mut cones: Vec<Cone> = if s.colliders.is_empty() { usual_colliders() } else { &s.colliders }
        .iter()
        .filter_map(|c| {
            let a = w.node(&c.bone)?;
            let b = w.end(a, &c.to)?;
            let part = Part::of(&c.bone);
            // (A calf is thickest under the knee, a thigh at the hip: the measured rods are as thick all along.)
            let (ka, kb) = match part {
                Part::Thigh if g.closed => (0.8, 0.95),
                Part::Thigh => (1.0, 0.95),
                Part::Shin => (1.05, 0.9),
                Part::Arm | Part::Forearm if g.closed => (0.9, 0.7),
                // (A sleeve is wide at the elbow, which swings back into a cloak.)
                Part::Arm | Part::Forearm => (1.0, 1.25),
                Part::Trunk => (1.0, 1.0),
            };
            let r = c.radius.max(0.0) * h;
            Some(Cone { a: at(a), b: at(b), ra: r * ka, rb: r * kb, part, side: Side::of(&c.bone) })
        })
        .collect();
    // (The seat, which stands out behind the trunk's rod under a tunic or plate: one who bends pushes it into the cloak.)
    if let Some(c) = cones.iter().find(|c| !g.closed && c.part == Part::Trunk).copied() {
        let up = (c.b - c.a).normalize_or(Vec3::Y) * h;
        cones.push(Cone { a: c.a + up * 0.03, b: c.a - up * 0.06, ra: c.ra * 1.2, rb: c.ra * 1.2, ..c });
    }
    if !g.limbs.is_empty() {
        cones.retain(|c| !g.limbs.iter().any(|l| l.part == c.part));
        for l in &g.limbs {
            let Some(n) = w.node(&p.model.nodes[p.model.joints[l.joint]].name) else { continue };
            let m = turn * w.sw[n] * p.model.inverse_bind[l.joint];
            cones.push(Cone { a: m.transform_point3(l.a), b: m.transform_point3(l.b), ra: l.ra, rb: l.rb, part: l.part, side: l.side });
        }
    }
    // (The feet, which the colliders leave out: a boot behind a stride pushes the hem too.)
    if cones.iter().any(|c| c.part == Part::Shin) {
        for (side, on) in [("left", Side::Left), ("right", Side::Right)] {
            if let (Some(a), Some(b)) = (find(&format!("{side}foot")), find(&format!("{side}toe"))) {
                let (a, b) = (at(a), at(b));
                // (From the heel to the tip, both beyond their joints.)
                cones.push(Cone { a: a + (a - b) * 0.25, b: b + (b - a) * 0.4, ra: 0.036 * h, rb: 0.03 * h, part: Part::Shin, side: on });
            }
        }
    }
    let (hips, neck) = (find("hips").or_else(|| find("pelvis")), find("neck").or_else(|| find("head")));
    let spine = hips.zip(neck).map_or(Vec3::Y * h * 0.35, |(a, b)| at(b) - at(a));
    let flat = |side: &str| find(&format!("{side}upleg")).zip(find(&format!("{side}leg"))).is_some_and(|(a, b)| (at(b) - at(a)).normalize_or(-Vec3::Y).y > -0.45);
    let stance = if spine.normalize_or(Vec3::Y).y < 0.5 {
        Stance::Lies
    } else if flat("left") && flat("right") {
        Stance::Sits
    } else {
        Stance::Up
    };
    // (From the right side of the body to the left, seen level: a quarter turn from the front.)
    let side = |l: &str, r: &str| find(l).zip(find(r)).map(|(a, b)| at(a) - at(b));
    let fallback = turn.transform_vector3(Vec3::X);
    let across = side("leftupleg", "rightupleg").unwrap_or(fallback);
    let front = Vec3::new(-across.z, 0.0, across.x).normalize_or(turn.transform_vector3(Vec3::Z));
    let chest = side("leftarm", "rightarm").unwrap_or(across).cross(spine).normalize_or(front);
    // (On its feet or seated a cloak hangs upright from its fastening however far the back leans: only its top goes with it.)
    let level = Mat4::from_rotation_y(front.x.atan2(front.z));
    let mut target: Vec<Vec3> = g
        .rest
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let pin = g.rest[i % g.cols];
            if g.closed || stance != Stance::Up { carry.transform_point3(*q) } else { carry.transform_point3(pin) + level.transform_vector3(*q - pin) }
        })
        .collect();
    let root = target[..g.cols].iter().fold(Vec3::ZERO, |a, b| a + *b) / g.cols as f32;
    target.iter_mut().for_each(|t| *t -= root);
    cones.iter_mut().for_each(|c| (c.a, c.b) = (c.a - root, c.b - root));
    Drive { root, carry, target, cones, front, spine, hips: hips.map_or(-spine, at) - root, chest, stance }
}

/// Piece `p`'s sway chains in the pose of its wearer: hung from the body's bones as built, then settled at rest in
/// the pose ([`super::super::sway::settle`]); their bones in `bones` are set so. `fit`: how the piece sits on
/// this body ([`fit_of`]). None when no chain hangs from a bone the body has.
pub(super) fn sway_pose(rig: &Rig, s: &Sway, p: &Loaded, w: Wearer, fit: Option<(Mat4, f32)>, bones: &mut [Mat4]) -> Option<PoseSway> {
    let (l, turn) = (w.l, w.turn());
    let mut chains = Vec::new();
    for c in &rig.chains {
        let Some(anchor) = w.node(&p.model.nodes[c.anchor].name) else { continue };
        // (Carried as the body carries the bone it hangs from, from where it sits at rest.)
        let carry = turn * w.sw[anchor] * c.anchor_rest.inverse() * fit.map_or(Mat4::IDENTITY, |f| f.0);
        let kin: Vec<Vec3> = c.rest.iter().map(|q| carry.transform_point3(*q)).collect();
        let kin_bones: Vec<Mat4> = c.joints.iter().zip(&c.bone_rest).map(|(&k, r)| carry * *r * p.model.inverse_bind.get(k).copied().unwrap_or(Mat4::IDENTITY)).collect();
        chains.push(PoseChain { bones: c.joints.clone(), kin, settled: Vec::new(), kin_bones });
    }
    if chains.is_empty() {
        return None;
    }
    let h = l.height;
    let caps: Vec<Capsule> = s
        .colliders
        .iter()
        .filter_map(|c| {
            let a = w.node(&c.bone)?;
            let b = w.end(a, &c.to)?;
            let at = |n: usize| -> Option<Vec3> { Some(turn.transform_point3(w.world.get(n)?.w_axis.truncate())) };
            Some(Capsule { a: at(a)?, b: at(b)?, r: c.radius.max(0.0) * h })
        })
        .collect();
    let kin: super::super::sway::Points = chains.iter().map(|c| c.kin.clone()).collect();
    let settled = super::super::sway::settle(&kin, &caps, &Params::of(s, h, 0.0));
    for (c, x) in chains.iter_mut().zip(settled) {
        c.settled = x;
    }
    let pose = PoseSway { chains, caps, sway: s.clone(), height: h, yaw: w.yaw };
    for (k, m) in pose.bones_at(&pose.settled()) {
        if let Some(b) = bones.get_mut(k) {
            *b = m;
        }
    }
    Some(pose)
}
