//! A clip carried from one skeleton to another whose bones have other names, other axes or another pose at rest, through pairs of
//! bones ([`Pair`]). (Rigs with the same names and axes are fitted by [`Model::add_clips_retargeted`] as they load.)

use super::{needed_keys, quantize, sample, topo_order, unquantize, Clip, Model, Path, Track, KEY_MOVE, KEY_TURN};
use gfx::math::{Mat4, Quat, Vec3};

/// Two bones a clip is carried between ([`Model::clip_carried`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// The node of the model that gets the clip.
    pub bone: usize,
    /// The node of the clip's own model.
    pub from: usize,
    /// The bone's place follows as well, scaled to how high it is above the ground: the hips.
    pub moves: bool,
    /// The bone first points where the other one does at rest: an arm, stretched out on one skeleton at rest and hanging on the other.
    /// (Without it the bone's own rest pose is what the other's rest pose becomes: a leg stays under its body.)
    pub along: bool,
}

/// Every node's place and turn in the model's space, nothing of it taken out ([`Model::pose`] loops and stays in place).
struct Held {
    at: Vec<Mat4>,
    turned: Vec<Quat>,
}

impl Held {
    fn of(m: &Model, order: &[usize], clip: Option<(&Clip, f32)>) -> Held {
        let mut local: Vec<(Vec3, Quat, Vec3)> = m.nodes.iter().map(|n| (n.t, n.r, n.s)).collect();
        for tr in clip.iter().flat_map(|c| &c.0.tracks).filter(|t| !t.times.is_empty()) {
            let v = sample(tr, clip.map_or(0.0, |c| c.1));
            let l = &mut local[tr.node];
            match tr.path {
                Path::Translation => l.0 = Vec3::new(v[0], v[1], v[2]),
                Path::Rotation => l.1 = Quat::from_array(v),
                Path::Scale => l.2 = Vec3::new(v[0], v[1], v[2]),
            }
        }
        let mut held = Held { at: vec![Mat4::IDENTITY; local.len()], turned: vec![Quat::IDENTITY; local.len()] };
        for &i in order {
            held.set(m, i, local[i]);
        }
        held
    }

    /// Node `i` put at `local` in its parent's frame.
    fn set(&mut self, m: &Model, i: usize, (t, r, s): (Vec3, Quat, Vec3)) {
        let (at, turned) = m.nodes[i].parent.map_or((Mat4::IDENTITY, Quat::IDENTITY), |p| (self.at[p], self.turned[p]));
        self.at[i] = at * Mat4::from_scale_rotation_translation(s, r.normalize(), t);
        self.turned[i] = (turned * r).normalize();
    }

    fn place(&self, i: usize) -> Vec3 {
        self.at[i].w_axis.truncate()
    }
}

/// How high node `i` is above the lowest joint of `m` at rest (a model's origin may lie in the middle of its body).
fn height(m: &Model, rest: &Held, i: usize) -> f32 {
    rest.place(i).y - m.joints.iter().map(|&j| rest.place(j).y).fold(f32::MAX, f32::min)
}

impl Model {
    /// `clip` of `src` as a clip of this model's: every bone of `pairs` turns away from its own rest as its partner turns away from its
    /// rest, both seen in the model's space (so the axes the two bones have of their own don't matter), the hips move as far as this
    /// model's height asks for, and the bones without a partner keep their rest pose. `turned`: how far the clip is turned about the
    /// vertical where it is shown (radians, `Models::clip_turn`); it is in the carried clip's keys. Its keys lie where the clip's do when
    /// all its tracks have the same ones, else on every frame of `fps`; those the others give again are left out.
    /// None: no pair, or a clip without a length.
    pub fn clip_carried(&self, src: &Model, clip: &Clip, pairs: &[Pair], turned: f32, fps: f32) -> Option<Clip> {
        let pairs: Vec<&Pair> = pairs.iter().filter(|p| p.bone < self.nodes.len() && p.from < src.nodes.len()).collect();
        if pairs.is_empty() || !clip.duration.is_finite() || clip.duration <= 0.0 {
            return None;
        }
        let (order, src_order) = (topo_order(&self.nodes), topo_order(&src.nodes));
        let (rest, src_rest) = (Held::of(self, &order, None), Held::of(src, &src_order, None));
        let turned = Quat::from_rotation_y(turned);
        let of = |bone: usize| pairs.iter().find(|p| p.bone == bone).copied();
        // What each pair's bone does first to point as its partner: the way to the next pair down the limb; the last one goes with the
        // one before it.
        let mut leans: Vec<Quat> = vec![Quat::IDENTITY; self.nodes.len()];
        for &i in &order {
            let Some(p) = of(i).filter(|p| p.along) else { continue };
            let under = |m: &Model, mut n: usize, top: usize| loop {
                match m.nodes[n].parent {
                    Some(q) if q == top => return true,
                    Some(q) => n = q,
                    None => return false,
                }
            };
            let next = order.iter().filter_map(|&n| of(n)).find(|q| q.along && under(self, q.bone, p.bone) && under(src, q.from, p.from));
            leans[i] = match next {
                Some(q) => {
                    let (own, theirs) = ((rest.place(q.bone) - rest.place(p.bone)).normalize_or_zero(), (src_rest.place(q.from) - src_rest.place(p.from)).normalize_or_zero());
                    if own == Vec3::ZERO || theirs == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(own, theirs) }
                }
                None => {
                    let mut above = self.nodes[i].parent;
                    while let Some(a) = above.filter(|&a| !of(a).is_some_and(|q| q.along)) {
                        above = self.nodes[a].parent;
                    }
                    above.map_or(Quat::IDENTITY, |a| leans[a])
                }
            };
        }
        let times = moments(clip, fps);
        let mut turns: Vec<Vec<[f32; 4]>> = vec![Vec::with_capacity(times.len()); self.nodes.len()];
        let mut moves: Vec<Vec<[f32; 4]>> = vec![Vec::new(); self.nodes.len()];
        for &t in &times {
            let now = Held::of(src, &src_order, Some((clip, t)));
            let mut out = Held { at: vec![Mat4::IDENTITY; self.nodes.len()], turned: vec![Quat::IDENTITY; self.nodes.len()] };
            for &i in &order {
                let n = &self.nodes[i];
                let (mut at, mut r) = (n.t, n.r);
                if let Some(p) = of(i) {
                    let above = n.parent.map_or(Quat::IDENTITY, |q| out.turned[q]);
                    let away = now.turned[p.from] * src_rest.turned[p.from].inverse();
                    r = (above.inverse() * turned * away * leans[i] * rest.turned[i]).normalize();
                    // (The same turn said the way nearest to the key before.)
                    if turns[i].last().is_some_and(|b| Quat::from_array(*b).dot(r) < 0.0) {
                        r = -r;
                    }
                    turns[i].push(r.to_array());
                    if p.moves {
                        let (own, theirs) = (height(self, &rest, i), height(src, &src_rest, p.from));
                        let k = if own > 1e-4 && theirs > 1e-4 { own / theirs } else { 1.0 };
                        let to = rest.place(i) + turned * (now.place(p.from) - src_rest.place(p.from)) * k;
                        at = n.parent.map_or(Mat4::IDENTITY, |q| out.at[q]).inverse().transform_point3(to);
                        moves[i].push([at.x, at.y, at.z, 0.0]);
                    }
                }
                out.set(self, i, (at, r, n.s));
            }
        }
        let mut tracks = Vec::new();
        for &i in &order {
            for (path, values) in [(Path::Rotation, &turns[i]), (Path::Translation, &moves[i])] {
                if values.is_empty() {
                    continue;
                }
                let rot = path == Path::Rotation;
                let stored: Vec<[f32; 4]> = if rot { values.iter().map(|v| unquantize(quantize(*v))).collect() } else { values.clone() };
                let kept = needed_keys(&times, values, &stored, rot, false, if rot { KEY_TURN } else { KEY_MOVE });
                tracks.push(Track { node: i, path, step: false, times: kept.iter().map(|&k| times[k]).collect(), values: kept.iter().map(|&k| values[k]).collect() });
            }
        }
        Some(Clip { name: clip.name.clone(), duration: clip.duration, tracks })
    }
}

/// The moments a clip is carried at: its keys' when every track has the same, else each frame of `fps` and its end.
fn moments(clip: &Clip, fps: f32) -> Vec<f32> {
    if let Some(first) = clip.tracks.first().filter(|f| f.times.len() > 2 && clip.tracks.iter().all(|t| t.times == f.times && !t.step)) {
        return first.times.clone();
    }
    let fps = if fps.is_finite() { fps.clamp(1.0, 120.0) } else { 30.0 };
    let mut out: Vec<f32> = (0..).map(|k| k as f32 / fps).take_while(|t| *t < clip.duration - 0.25 / fps).collect();
    out.push(clip.duration);
    out
}

#[cfg(test)]
mod tests {
    use super::super::Node;
    use super::*;

    /// A skeleton of `bones` (name, parent, place in the model's space at rest, the turn its own axes have there), no mesh.
    fn rig(bones: &[(&str, Option<usize>, Vec3, Quat)]) -> Model {
        let mut m = Model::still(Vec::new(), Vec::new(), None);
        let world: Vec<Mat4> = bones.iter().map(|b| Mat4::from_rotation_translation(b.3, b.2)).collect();
        m.nodes = bones
            .iter()
            .enumerate()
            .map(|(k, b)| {
                let (s, r, t) = (b.1.map_or(Mat4::IDENTITY, |p| world[p]).inverse() * world[k]).to_scale_rotation_translation();
                Node { name: b.0.to_string(), parent: b.1, t, r, s }
            })
            .collect();
        m.order = topo_order(&m.nodes);
        m.joints = (0..bones.len()).collect();
        m.inverse_bind = world.iter().map(|w| w.inverse()).collect();
        m
    }

    const ROLL: [f32; 5] = [0.7, -1.9, 2.6, 0.4, -0.8];

    /// Hips, a back, an arm of two bones and its hand; the arm goes along `arm`, sizes times `k`; `roll`: each bone has axes of its own.
    fn body(names: [&str; 5], arm: Vec3, k: f32, roll: bool) -> Model {
        let axes = |i: usize| if roll { Quat::from_euler(gfx::math::EulerRot::XYZ, ROLL[i], ROLL[(i + 2) % 5], ROLL[(i + 3) % 5]) } else { Quat::IDENTITY };
        let shoulder = Vec3::new(0.2, 1.5, 0.0);
        let at = [Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.3, 0.0), shoulder, shoulder + arm * 0.3, shoulder + arm * 0.6];
        let feet = Vec3::ZERO;
        let mut bones: Vec<(&str, Option<usize>, Vec3, Quat)> = at.iter().enumerate().map(|(i, p)| (names[i], i.checked_sub(1), *p * k, axes(i))).collect();
        bones.push(("foot", Some(0), feet, Quat::IDENTITY));
        rig(&bones)
    }

    fn pairs(along: bool) -> Vec<Pair> {
        (0..5).map(|i| Pair { bone: i, from: i, moves: i == 0, along: along && i >= 2 }).collect()
    }

    /// Hips that rise, go forward and turn, a back that bends, an arm that swings; each track with keys of its own.
    fn swing(m: &Model) -> Clip {
        let turn = |node: usize, keys: &[(f32, Vec3, f32)]| {
            // (Said in the model's space, put into the bone's own frame.)
            let rest = Held::of(m, &m.order, None);
            let above = m.nodes[node].parent.map_or(Quat::IDENTITY, |p| rest.turned[p]);
            let values = keys.iter().map(|(_, axis, by)| (above.inverse() * Quat::from_axis_angle(axis.normalize(), *by) * rest.turned[node]).to_array()).collect();
            Track { node, path: Path::Rotation, step: false, times: keys.iter().map(|k| k.0).collect(), values }
        };
        let hips = m.nodes[0].t;
        let to = |v: Vec3| [hips.x + v.x, hips.y + v.y, hips.z + v.z, 0.0];
        let tracks = vec![
            Track { node: 0, path: Path::Translation, step: false, times: vec![0.0, 0.5, 1.0], values: vec![to(Vec3::ZERO), to(Vec3::new(0.0, 0.2, 0.3)), to(Vec3::new(0.0, -0.4, 0.5))] },
            turn(0, &[(0.0, Vec3::Y, 0.0), (1.0, Vec3::Y, 0.8)]),
            turn(1, &[(0.0, Vec3::X, 0.0), (0.4, Vec3::X, 0.5), (1.0, Vec3::X, -0.2)]),
            turn(2, &[(0.0, Vec3::Z, 0.0), (0.3, Vec3::new(1.0, 0.2, 0.6), 1.2), (1.0, Vec3::Z, 0.4)]),
            turn(3, &[(0.0, Vec3::Y, 0.0), (0.7, Vec3::Y, -1.1), (1.0, Vec3::Y, -0.3)]),
        ];
        Clip { name: "swing".into(), duration: 1.0, tracks }
    }

    fn places(m: &Model, clip: &Clip, t: f32) -> Vec<Vec3> {
        let h = Held::of(m, &m.order, Some((clip, t)));
        (0..m.nodes.len()).map(|i| h.place(i)).collect()
    }

    fn farthest(a: &Model, ca: &Clip, k: f32, b: &Model, cb: &Clip) -> f32 {
        // (Between the keys, too.)
        (0..=40).flat_map(|n| places(a, ca, n as f32 / 40.0).into_iter().zip(places(b, cb, n as f32 / 40.0)).take(5).map(|(p, q)| (p * k - q).length()).collect::<Vec<_>>()).fold(0.0, f32::max)
    }

    /// The same clip on a skeleton with other names, twice the size, whose bones have other axes: every joint goes where it goes on the
    /// first one, scaled; carried back it is the clip it was.
    #[test]
    fn a_carried_clip_puts_the_joints_where_they_were() {
        let arm = Vec3::new(1.0, -1.0, 0.0).normalize();
        let a = body(["Hips", "Spine", "LeftArm", "LeftForeArm", "LeftHand"], arm, 1.0, false);
        let b = body(["pelvis", "b1", "b2", "b3", "b4"], arm, 2.0, true);
        let clip = swing(&a);
        let c = b.clip_carried(&a, &clip, &pairs(false), 0.0, 30.0).unwrap();
        assert_eq!((c.name.as_str(), c.duration), ("swing", 1.0));
        assert!(farthest(&a, &clip, 2.0, &b, &c) < 2e-3, "{}", farthest(&a, &clip, 2.0, &b, &c));
        // (Moved: the hips alone, by twice as much.)
        assert_eq!(c.tracks.iter().filter(|t| t.path == Path::Translation).map(|t| t.node).collect::<Vec<_>>(), [0]);
        let up = places(&b, &c, 1.0)[0] - places(&b, &c, 0.0)[0];
        assert!((up - Vec3::new(0.0, -0.8, 1.0)).length() < 1e-3, "{up}");
        let back = a.clip_carried(&b, &c, &pairs(false), 0.0, 30.0).unwrap();
        assert!(farthest(&a, &clip, 1.0, &a, &back) < 2e-3);
        // Keys that the others give again are left out; the first and the last stay.
        let still = c.tracks.iter().find(|t| t.node == 4).unwrap();
        assert!(still.times == [0.0, 1.0] && c.tracks.iter().all(|t| t.times.len() <= 31 && t.times.windows(2).all(|w| w[0] < w[1])), "{:?}", still.times);
        assert!(super::super::put_clip(None, &b, &c).is_ok());
    }

    /// Arms stretched out at rest on one skeleton, hanging on the other: pointed the same way first they go the same way; without that
    /// the other's rest pose becomes this one's.
    #[test]
    fn arms_that_rest_another_way_are_pointed_first() {
        let a = body(["Hips", "Spine", "LeftArm", "LeftForeArm", "LeftHand"], Vec3::X, 1.0, false);
        let b = body(["p", "s", "u", "l", "h"], Vec3::new(0.4, -1.0, 0.1).normalize(), 0.5, true);
        let clip = swing(&a);
        let c = b.clip_carried(&a, &clip, &pairs(true), 0.0, 30.0).unwrap();
        assert!(farthest(&a, &clip, 0.5, &b, &c) < 1e-3, "{}", farthest(&a, &clip, 0.5, &b, &c));
        let c = b.clip_carried(&a, &clip, &pairs(false), 0.0, 30.0).unwrap();
        let at_rest = Held::of(&b, &b.order, None);
        assert!(places(&b, &c, 0.0).iter().enumerate().all(|(i, p)| (*p - at_rest.place(i)).length() < 1e-4));
        assert!(farthest(&a, &clip, 0.5, &b, &c) > 0.1);
    }

    /// A bone without a partner stays as it rests on the bone above it, wherever that goes; what isn't there or lasts no time isn't
    /// carried; a clip shown turned has the turn in its keys.
    #[test]
    fn bones_without_a_partner_keep_their_rest() {
        let arm = Vec3::new(1.0, -0.6, 0.2).normalize();
        let (a, b) = (body(["Hips", "Spine", "LeftArm", "LeftForeArm", "LeftHand"], arm, 1.0, false), body(["p", "s", "u", "l", "h"], arm, 1.0, true));
        let clip = swing(&a);
        let some: Vec<Pair> = pairs(false).into_iter().filter(|p| p.bone != 3).collect();
        let c = b.clip_carried(&a, &clip, &some, 0.0, 30.0).unwrap();
        assert!(c.tracks.iter().all(|t| t.node != 3 && t.node != 5));
        let (rest, now) = (Held::of(&b, &b.order, None), Held::of(&b, &b.order, Some((&c, 0.6))));
        let on = |h: &Held| h.at[2].inverse() * h.at[3];
        assert!(on(&rest).abs_diff_eq(on(&now), 1e-4) && !rest.at[3].abs_diff_eq(now.at[3], 1e-2));
        assert!(b.clip_carried(&a, &clip, &[], 0.0, 30.0).is_none());
        assert!(b.clip_carried(&a, &Clip { duration: 0.0, ..clip.clone() }, &some, 0.0, 30.0).is_none());
        let turned = b.clip_carried(&a, &clip, &pairs(false), 0.5, 30.0).unwrap();
        let (by, hips) = (Quat::from_rotation_y(0.5), places(&a, &clip, 0.0)[0]);
        for t in [0.0, 0.35, 1.0] {
            for (p, q) in places(&a, &clip, t).iter().zip(places(&b, &turned, t)).take(5) {
                assert!((hips + by * (*p - hips) - q).length() < 1e-3, "at {t}");
            }
        }
    }

    /// A skeleton whose origin lies in the middle of its body: the hips' moves are scaled by how high they are above its feet.
    #[test]
    fn the_hips_height_is_measured_from_the_ground() {
        let arm = Vec3::NEG_Y;
        let a = body(["Hips", "Spine", "LeftArm", "LeftForeArm", "LeftHand"], arm, 1.0, false);
        let mut b = body(["p", "s", "u", "l", "h"], arm, 1.0, false);
        b.nodes[0].t.y -= 1.0;
        let clip = swing(&a);
        let c = b.clip_carried(&a, &clip, &pairs(false), 0.0, 30.0).unwrap();
        assert!((places(&b, &c, 1.0)[0] - Vec3::new(0.0, -0.4, 0.5)).length() < 1e-3);
        // Keys at the same moments on every track: those.
        let mut same = clip.clone();
        for t in &mut same.tracks {
            t.times = vec![0.0, 0.21, 1.0];
            t.values = vec![t.values[0], t.values[1], t.values[t.values.len() - 1]];
        }
        let c = b.clip_carried(&a, &same, &pairs(false), 0.0, 30.0).unwrap();
        assert!(c.tracks.iter().flat_map(|t| &t.times).all(|t| [0.0, 0.21, 1.0].contains(t)));
    }
}
