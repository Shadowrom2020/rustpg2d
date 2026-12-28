//! Limbs of a skeleton that follow their end: which joints end one ([`limbs`]) and how its two bones turn so that the end comes
//! to a place ([`solve`]). The clip editor's hands and feet that are dragged (`clipedit.rs`, `Workspace::clip_reach`).

use gfx::math::{Quat, Vec3};
use rustpg_engine::model::Model;

/// A limb whose end can be dragged: nodes of its model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
    /// The two bones that turn: the upper arm and the forearm, the thigh and the shin.
    pub upper: usize,
    pub lower: usize,
    /// Where the lower bone ends: the wrist, the ankle; an animal's hock.
    pub knuckle: usize,
    /// What is dragged: the knuckle itself, or the paw below it.
    pub end: usize,
    /// The knuckle keeps how it is turned in the model's space, whatever the bones above it do: a foot stays level. (A hand doesn't: it
    /// goes with the forearm, or it would fold back over it when the arm is raised.)
    pub level: bool,
}

/// How far off the middle a joint lies that belongs to a side, in parts of the skeleton's size.
const ASIDE: f32 = 0.02;
/// A limb is at least so long beside the longest one (an ear isn't).
const LONG: f32 = 0.35;
/// The same limb of the other side begins and ends so near to this one's mirror place, in parts of the skeleton's size.
const PARTNER: f32 = 0.15;
/// The bone between a hock and its paw is at least so long beside the two above it (a finger's isn't).
const PASTERN: f32 = 0.22;
/// A limb that reaches down so far (parts of the skeleton's height) stands on the ground.
const GROUND: f32 = 0.2;
/// Bent less than this (radians) a limb is straight: which way it bends is asked of the rest pose.
const STRAIGHT: f32 = 0.09;
/// The most a limb is bent (radians): the forearm folds against the upper arm, not through it.
const FOLDED: f32 = 2.8;

/// The limbs of `m` whose end can be dragged, found from the skeleton at rest: what hangs on the bones of the middle (hips, back, neck)
/// and lies to one side is a limb, with its like on the other side, and its two longest bones in a row are the ones that turn. Below them an animal has one bone
/// more before its paw: the paw is an end as well.
pub fn limbs(m: &Model) -> Vec<Limb> {
    let joints = m.joints_at_rest();
    let find = |n: usize| joints.iter().find(|j| j.0 == n);
    let Some(hips) = m.root_joint().and_then(find) else { return Vec::new() };
    let (lo, hi) = joints.iter().fold((hips.2, hips.2), |(lo, hi), j| (lo.min(j.2), hi.max(j.2)));
    let size = (hi - lo).max_element();
    let aside = |n: usize| find(n).is_some_and(|j| (j.2.x - hips.2.x).abs() > ASIDE * size);
    let parent = |n: usize| find(n).and_then(|j| j.3);
    let at = |n: usize| find(n).map_or(Vec3::ZERO, |j| j.2);
    let children = |n: usize| joints.iter().filter(move |j| j.3 == Some(n)).map(|j| j.0);
    // The joint nearest to the middle of the limb `n` is of.
    let shoulder = |mut n: usize| {
        while let Some(p) = parent(n).filter(|p| aside(*p)) {
            n = p;
        }
        n
    };
    // Of each limb the two bones in a row that are the longest together.
    let mut best: Vec<(usize, f32, [usize; 3])> = Vec::new();
    for j in joints.iter().filter(|j| aside(j.0)) {
        let Some((lower, upper)) = j.3.and_then(|l| Some((l, parent(l)?))).filter(|(l, u)| aside(*l) && aside(*u)) else { continue };
        let (a, b) = ((at(lower) - at(upper)).length(), (j.2 - at(lower)).length());
        if a.min(b) < 0.1 * (a + b) || a + b <= 0.0 {
            continue;
        }
        let of = shoulder(upper);
        match best.iter_mut().find(|l| l.0 == of) {
            Some(l) if l.1 >= a + b => {}
            Some(l) => (l.1, l.2) = (a + b, [upper, lower, j.0]),
            None => best.push((of, a + b, [upper, lower, j.0])),
        }
    }
    let longest = best.iter().map(|l| l.1).fold(0.0, f32::max);
    let (middle, ends) = (hips.2.x, best.iter().map(|l| [at(l.2[0]), at(l.2[2])]).collect::<Vec<_>>());
    let across = |a: Vec3, b: Vec3| (a.x - middle) * (b.x - middle) < 0.0 && (Vec3::new(2.0 * middle - a.x, a.y, a.z) - b).length() < PARTNER * size;
    let mut out = Vec::new();
    for (of, long, [upper, lower, knuckle]) in best {
        // (A tail that lies to one side has no partner on the other.)
        if long < LONG * longest || !ends.iter().any(|e| across(e[0], at(upper)) && across(e[1], at(knuckle))) {
            continue;
        }
        let low = joints.iter().filter(|j| aside(j.0) && shoulder(j.0) == of).map(|j| j.2.y).fold(f32::MAX, f32::min);
        let level = low < lo.y + GROUND * (hi.y - lo.y);
        out.push(Limb { upper, lower, knuckle, end: knuckle, level });
        // The paw below a hock: the leg goes on downwards there and has toes after it (a person's foot goes to the front).
        let mut below = children(knuckle);
        if let (true, Some(paw), None) = (level, below.next(), below.next()) {
            let on = at(paw) - at(knuckle);
            if children(paw).next().is_some() && on.length() >= PASTERN * long && -on.y > 0.7 * on.length() {
                out.push(Limb { upper, lower, knuckle, end: paw, level });
            }
        }
    }
    out
}

/// The axis the limb with its joints at `at` (upper, lower, knuckle) bends about: about it the lower bone turns on when it is bent more.
/// None when it is as good as straight.
pub fn hinge(at: [Vec3; 3]) -> Option<Vec3> {
    let (u, v) = ((at[1] - at[0]).normalize_or_zero(), (at[2] - at[1]).normalize_or_zero());
    (u != Vec3::ZERO && v != Vec3::ZERO && u.angle_between(v) > STRAIGHT).then(|| u.cross(v).normalize_or_zero()).filter(|h| *h != Vec3::ZERO)
}

/// How `limb` bends at rest ([`hinge`]) in the upper bone's own axes, for a limb that is straight now. One straight at rest too bends
/// as a person's: the knee to the front, the elbow to the back.
pub fn hinge_at_rest(m: &Model, limb: &Limb) -> Vec3 {
    let w = m.pose(None, 0.0);
    let at = [limb.upper, limb.lower, limb.knuckle].map(|n| w[n].w_axis.truncate());
    let axis = hinge(at).unwrap_or_else(|| {
        let front = if limb.level { Vec3::Z } else { Vec3::NEG_Z };
        front.cross(at[2] - at[0]).normalize_or(Vec3::X)
    });
    w[limb.upper].to_scale_rotation_translation().1.normalize().inverse() * axis
}

/// How the two bones of a limb turn, in the space its joints were given in.
#[derive(Clone, Copy, Debug)]
pub struct Bent {
    /// The upper bone's turn, and the lower one's (all of it, the upper one's in it).
    pub upper: Quat,
    pub lower: Quat,
    /// Where the knuckle comes to.
    pub at: Vec3,
    /// How far the limb swung as a whole (radians).
    pub swung: f32,
}

/// The limb with its joints at `at` (upper, lower, knuckle) turned so that the knuckle comes to `to`, or as near as its bones reach:
/// the lower bone bends about `hinge` (the way it bends, never the other), then the limb swings the shortest way. No bone is
/// twisted about itself.
pub fn solve(at: [Vec3; 3], hinge: Vec3, to: Vec3) -> Bent {
    let [a, b, c] = at;
    let (one, two) = ((b - a).length(), (c - b).length());
    if one < 1e-6 || two < 1e-6 || !to.is_finite() {
        return Bent { upper: Quat::IDENTITY, lower: Quat::IDENTITY, at: c, swung: 0.0 };
    }
    let (u, v) = ((b - a) / one, (c - b) / two);
    let axis = (hinge - u * hinge.dot(u)).normalize_or(u.any_orthonormal_vector());
    let bent = axis.dot(u.cross(v)).atan2(u.dot(v));
    let far = (to - a).length();
    // (0 = straight.)
    let want = std::f32::consts::PI - ((one * one + two * two - far * far) / (2.0 * one * two)).clamp(-1.0, 1.0).acos();
    let want = want.min(FOLDED.max(bent));
    let bend = Quat::from_axis_angle(axis, want - bent);
    // (A limb given as straight may lean a little out of the plane it bends in: into it.)
    let along = Quat::from_axis_angle(axis, want) * u;
    let bend = Quat::from_rotation_arc((bend * v).normalize(), along.normalize()) * bend;
    let (now, goal) = ((b + along * two - a).normalize_or(u), (to - a).normalize_or_zero());
    let goal = if goal == Vec3::ZERO { now } else { goal };
    // (Right the other way every way round is as short: in the plane it bends in.)
    let swing = if now.dot(goal) < -0.9999 { Quat::from_axis_angle(axis, std::f32::consts::PI) } else { Quat::from_rotation_arc(now, goal) };
    Bent { upper: swing, lower: (swing * bend).normalize(), at: a + swing * (b + along * two - a), swung: now.angle_between(goal) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn model(name: &str) -> Model {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/models").join(name);
        Model::load(&std::fs::read(file).unwrap()).unwrap()
    }

    /// The limbs by name: `upper lower knuckle`, `>end` when that is another, `=` when it stays level.
    fn said(m: &Model) -> Vec<String> {
        let n = |k: usize| m.nodes[k].name.as_str();
        limbs(m).iter().map(|l| format!("{} {} {}{}{}", n(l.upper), n(l.lower), n(l.knuckle), if l.end == l.knuckle { String::new() } else { format!(">{}", n(l.end)) }, if l.level { "=" } else { "" })).collect()
    }

    /// Hands, feet and paws of every skeleton the starter library has, from the skeleton alone: no ear, finger, tail or shoulder.
    #[test]
    fn limbs_are_found_in_every_skeleton() {
        let person = ["LeftArm LeftForeArm LeftHand", "RightArm RightForeArm RightHand", "LeftUpLeg LeftLeg LeftFoot=", "RightUpLeg RightLeg RightFoot="];
        for (file, want) in [
            ("human_m.glb", &person[..]),
            ("goblin.glb", &person),
            ("orc.glb", &person),
            ("rig_floating.glb", &[]),
            ("rig_quadruped.glb", &["BackLeg_L BackShin_L BackPaw_L=", "BackLeg_R BackShin_R BackPaw_R=", "FrontLeg_L FrontShin_L FrontPaw_L=", "FrontLeg_R FrontShin_R FrontPaw_R="]),
            ("wolf.glb", &["frontUpr.L frontLwr.L frontHorselink.L=", "frontUpr.L frontLwr.L frontHorselink.L>frontFoot.L=", "frontUpr.R frontLwr.R frontHorselink.R=", "frontUpr.R frontLwr.R frontHorselink.R>frontFoot.R=", "rearUpr.L rearLwr.L rearHorselink.L=", "rearUpr.L rearLwr.L rearHorselink.L>rearFoot.L=", "rearUpr.R rearLwr.R rearHorselink.R=", "rearUpr.R rearLwr.R rearHorselink.R>rearFoot.R="]),
        ] {
            let (m, mut want) = (model(file), want.to_vec());
            let mut got = said(&m);
            println!("[limbs] {file}: {got:?}");
            got.sort();
            want.sort();
            assert_eq!(got, want, "{file}");
        }
        // (Each side as many; the cow's tail, which hangs a little to one side, is none.)
        for (file, n) in [("cat.glb", 6), ("cow.glb", 8), ("bat.glb", 2), ("rig_dragon.glb", 4), ("rig_bird.glb", 2), ("rig_flyer.glb", 0), ("brute.glb", 4), ("giant.glb", 4), ("fiend.glb", 4)] {
            let got = said(&model(file));
            assert!(got.len() == n && !got.iter().any(|l| l.contains("tail")), "{file}: {got:?}");
        }
    }

    /// The knuckle comes to every place in reach, bones as long as they were; the bend stays on its side of the limb from place to place.
    #[test]
    fn a_limb_reaches_and_never_flips() {
        let at = [Vec3::new(0.2, 1.4, 0.0), Vec3::new(0.25, 1.1, -0.05), Vec3::new(0.25, 0.85, 0.05)];
        let (one, two) = ((at[1] - at[0]).length(), (at[2] - at[1]).length());
        let axis = hinge(at).unwrap();
        let after = |b: &Bent| [at[0], at[0] + b.upper * (at[1] - at[0]), at[0] + b.upper * (at[1] - at[0]) + b.lower * (at[2] - at[1])];
        for far in [0.2, 0.35, 0.5, one + two - 1e-3] {
            let mut last: Option<Vec3> = None;
            // (Round in the plane the arm hangs in and in one across: from where it hangs up to over the shoulder.)
            for k in 0..=170 {
                let turn = (k as f32).to_radians();
                for (side, dir) in [Vec3::Z, Vec3::X].into_iter().map(|s| Vec3::NEG_Y * turn.cos() + s * turn.sin()).enumerate() {
                    let to = at[0] + dir * far;
                    let b = solve(at, axis, to);
                    let new = after(&b);
                    assert!((new[2] - to).length() < 2e-3 && (b.at - to).length() < 1e-3, "{far} {k}: {new:?} is not {to}");
                    // The axis it bends about goes round with the upper bone alone: never the other way.
                    let now = (new[1] - new[0]).cross(new[2] - new[1]).normalize_or_zero();
                    assert!(far > 0.54 || now.dot(b.upper * axis) > 0.99, "{far} {k}");
                    if side == 0 {
                        assert!(last.is_none_or(|l| (l - new[1]).length() < 0.03), "{far} {k}: the elbow jumped");
                        last = Some(new[1]);
                    }
                }
            }
        }
        // Out of reach: stretched, pointing there. Right on the shoulder: folded, not through itself. No place: as it was.
        let to = Vec3::new(2.0, 2.0, 1.0);
        let new = after(&solve(at, axis, to));
        assert!((new[2] - new[0]).normalize().dot((to - at[0]).normalize()) > 0.9999 && ((new[2] - new[0]).length() - one - two).abs() < 1e-3);
        let new = after(&solve(at, axis, at[0]));
        assert!(new.iter().all(|p| p.is_finite()) && (new[2] - new[0]).length() > 0.05);
        assert_eq!(solve(at, axis, Vec3::NAN).upper, Quat::IDENTITY);
        // Straight: which way it bends is asked for; right opposite it goes round in the plane it bends in.
        let straight = [Vec3::ZERO, Vec3::NEG_Y * 0.4, Vec3::NEG_Y * 0.8];
        assert_eq!(hinge(straight), None);
        let b = solve(straight, Vec3::X, Vec3::NEG_Y * 0.6);
        assert!((b.upper * straight[1]).z > 0.1 && (b.at - Vec3::NEG_Y * 0.6).length() < 1e-3, "{b:?}");
        assert!((solve(straight, Vec3::X, Vec3::Y * 0.8).at - Vec3::Y * 0.8).length() < 1e-3);
    }

    /// Straight at rest or nearly: a person's knee goes to the front, the elbow to the back; a wolf's bend as they lie.
    #[test]
    fn limbs_bend_the_natural_way() {
        for (file, front) in [("human_m.glb", [("LeftForeArm", -1.0), ("RightForeArm", -1.0), ("LeftLeg", 1.0), ("RightLeg", 1.0)]), ("wolf.glb", [("frontLwr.L", -1.0), ("frontLwr.R", -1.0), ("rearLwr.L", 1.0), ("rearLwr.R", 1.0)])] {
            let m = model(file);
            let w = m.pose(None, 0.0);
            for l in limbs(&m) {
                let at = [l.upper, l.lower, l.knuckle].map(|n| w[n].w_axis.truncate());
                let axis = w[l.upper].to_scale_rotation_translation().1 * hinge_at_rest(&m, &l);
                let near = at[0] + (at[2] - at[0]) * 0.7;
                let b = solve(at, axis, near);
                let middle = at[0] + b.upper * (at[1] - at[0]) - (at[0] + near) / 2.0;
                let name = m.nodes[l.lower].name.as_str();
                println!("[limbs] {file} {name}: {} at rest, bent it goes to {middle:?}", hinge(at).map_or("straight".into(), |_| format!("{:.0} degrees", (at[1] - at[0]).angle_between(at[2] - at[1]).to_degrees())));
                let want = front.iter().find(|f| f.0 == name).unwrap().1;
                assert!(middle.z * want > 0.05, "{file} {name}: {middle:?}");
            }
        }
    }
}
