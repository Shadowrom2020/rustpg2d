//! Clips made in the editor: a [`Clip`] held in memory while it is edited ([`ClipEdit`], one a model), its bones posed and
//! keyed on a strip of time, written into the model's own file of made clips (`models/<its file>_made.glb`, one of the
//! definition's `clip_files`) as a step of the history, and mapped to the animations that play it.
//!
//! Only clips of that file are opened for editing; any other is copied first. What is posed at the playhead and not keyed yet
//! (the draft) shows with the clip and is no part of it. The bones' numbers are degrees round X, Y and Z of the bone's own
//! axes at rest; their moves from the rest place are parts of the model's height (x right, y up, z front, as the body stands at rest). The hips
//! move by themselves; any other bone does when it is asked to (the gimbal's arrows), and only then has the clip keys of its place.
//!
//! A pose is copied out of any clip ([`Pose`]) and pasted as keys, also mirrored: each bone's turn away from its rest is mirrored
//! across the plane between left and right and given to its partner by name ([`twins`]), so a rig whose left and right bones have
//! other axes of their own mirrors as well. What is done to an edited clip is undone in it step by step ([`ClipEdit::steps`]),
//! apart from the history: the project doesn't change before the clip is saved.
//!
//! The end of a limb (a hand, a foot, a paw) can also be brought to a place: the two bones above it follow (`limbs.rs`). That is a
//! draft of those bones like any other.
//!
//! What is posed can also be laid over the whole clip ([`Workspace::clip_key_all`]): the difference it makes at the playhead is given to
//! every key those bones have, their number as it was. A clip carried over has a key in every frame: one pose corrects them all.
//!
//! A clip made here is shown as it is, and an animation keeps it so (`ClipMap::as_made`); one out of the model's other files the
//! game turns as a whole to face the front ([`Workspace::clip_turned`]). What is taken from such a one (a copy, the idle pose of a
//! new clip, a pose) takes that turn into its own keys and looks as it did there.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gfx::math::{EulerRot, Mat4, Quat, Vec3};
use rustpg_engine::defs::{ClipMap, ModelDef};
use rustpg_engine::model::{Clip, Model, Path as Moves, Track};
use rustpg_engine::render::model::ClipOf;

use crate::filestamp::FileStamp;
use crate::gimbal::{Act, Axes, Handle};
use crate::history::{Extra, Written};
use crate::limbs::{self, Limb};
use crate::workspace::Workspace;

/// Two moments nearer than this (seconds) are one.
const SAME: f32 = 1e-3;
/// How long a clip can be (seconds).
const LONGEST: f32 = 60.0;
/// A new clip's length and frames a second (a mapped animation's usual ones).
const NEW: (f32, f32) = (1.0, 12.0);
/// How many steps back a clip keeps while it is edited.
const STEPS: usize = 200;

/// The clip of a model being edited.
#[derive(Clone, Debug)]
pub struct ClipEdit {
    pub clip: Clip,
    /// Frames a second: keys lie on its frames, and the animations it is mapped to are drawn with it.
    pub fps: f32,
    /// As its file has it (`None`: it was never saved).
    kept: Option<(Clip, f32)>,
    /// The animation it is made for: that plays it once it is saved, when it has no clip till then.
    pub for_anim: Option<String>,
    draft: Option<Draft>,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// The step a change still going on belongs to (a number dragged, the ring): the next of the same name joins it.
    going: Option<String>,
    /// The limb whose end is being dragged, as long as that is one step.
    reach: Option<Reach>,
}

/// A limb followed by its end: what the drag goes out from. Every place of the end is solved from there, so that going to and fro ends
/// where it began; only when the limb has swung far is it taken anew (the way round to a place right opposite is not one).
#[derive(Clone, Debug)]
struct Reach {
    end: usize,
    at: f32,
    /// The turns of the upper bone, the lower one and the knuckle in their parents' frames.
    from: [Quat; 3],
    /// The axis the limb bends about there, in the clip's space.
    hinge: Vec3,
}

/// The clip as it was before (or, undone, after) what `what` says.
#[derive(Clone, Debug)]
struct Step {
    what: String,
    clip: Clip,
    fps: f32,
    draft: Option<Draft>,
}

/// A model's pose copied out of a clip: every bone's place and turn in its parent's frame.
#[derive(Clone, Debug)]
pub struct Pose {
    /// The model it is of.
    pub model: String,
    /// The clip and the moment it was taken at (None: the model at rest).
    pub from: Option<(String, f32)>,
    /// How far that clip is turned as a whole where it is shown (radians about the vertical).
    turned: f32,
    bones: Vec<(String, Vec3, Quat)>,
}

/// Bones posed at a moment and not keyed yet: their nodes, the numbers they were turned by, their place and turn.
#[derive(Clone, Debug)]
struct Draft {
    at: f32,
    bones: Vec<Posed>,
}

#[derive(Clone, Copy, Debug)]
struct Posed {
    node: usize,
    turned: [f32; 3],
    r: Quat,
    t: Vec3,
}

/// A bone with keys: a row of the time strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub bone: String,
    pub times: Vec<f32>,
}

/// A bone at a moment of the edited clip.
#[derive(Clone, Debug, PartialEq)]
pub struct BoneNow {
    /// Degrees round X, Y and Z from its rest.
    pub turned: [f32; 3],
    /// From its rest place in parts of the model's height.
    pub moved: [f32; 3],
    /// Where it is, in parts of the model's height from the floor between its feet (x right, y up, z front), as it is shown (None: it
    /// ends no limb and can't be brought to a place).
    pub place: Option<[f32; 3]>,
    /// It has a key here.
    pub key: bool,
    /// Posed here and not keyed.
    pub draft: bool,
}

/// The numbers a bone is posed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbers {
    /// Degrees round its own X, Y and Z.
    Turn,
    /// Its place beside the bone it hangs on ([`Workspace::clip_move`]).
    Move,
    /// A limb's end's place ([`Workspace::clip_reach`]).
    Reach,
}

/// `q` as degrees round X, Y and Z: of the two ways to say it the one with the smaller numbers.
pub(crate) fn degrees(q: Quat) -> [f32; 3] {
    let wrap = |v: f32| (v + 180.0).rem_euclid(360.0) - 180.0;
    let (x, y, z) = q.normalize().to_euler(EulerRot::XYZ);
    let a = [x, y, z].map(f32::to_degrees);
    let b = [wrap(a[0] + 180.0), wrap(180.0 - a[1]), wrap(a[2] + 180.0)];
    let size = |v: [f32; 3]| v.iter().map(|n| n.abs()).sum::<f32>();
    let v = if size(b) + 0.01 < size(a) { b } else { a };
    // (No -0 and no thousandths of floats' rounding.)
    v.map(|n| (n * 100.0).round() / 100.0 + 0.0)
}

pub(crate) fn turn(v: [f32; 3]) -> Quat {
    Quat::from_euler(EulerRot::XYZ, v[0].to_radians(), v[1].to_radians(), v[2].to_radians())
}

/// A bone taken hold of by the gimbal: how it was, which every amount of the drag goes out from ([`Workspace::clip_gimbal`]).
#[derive(Clone, Debug)]
pub struct Grip {
    bone: String,
    node: usize,
    at: f32,
    r: Quat,
    t: Vec3,
    /// Where it is in the model's space.
    pub place: Vec3,
    /// The gimbal's three axes in the model's space, each one long.
    pub toward: [Vec3; 3],
    /// The same in its parent's frame.
    own: [Vec3; 3],
    /// Its parent's frame.
    above: Mat4,
    /// The model's height in its own units.
    pub height: f32,
}

/// Bones that move by themselves, with a key of their place in every pose: the hips, and the skeleton's first joint (a wolf's `root` over its hips).
fn can_move(m: &Model, node: usize) -> bool {
    m.root_joint() == Some(node) || m.joints_at_rest().iter().any(|j| j.0 == node && j.3.is_none())
}

/// The bones, each under its parent (the hips first).
fn in_order(m: &Model) -> Vec<usize> {
    fn below(of: Option<usize>, joints: &[(usize, String, Vec3, Option<usize>)], out: &mut Vec<usize>) {
        for j in joints.iter().filter(|j| j.3 == of) {
            if !out.contains(&j.0) {
                out.push(j.0);
                below(Some(j.0), joints, out);
            }
        }
    }
    let mut out = Vec::new();
    below(None, &m.joints_at_rest(), &mut out);
    out
}

/// The bones of `m` from the hips on, each before those that hang on it, with how deep it hangs.
pub(crate) fn bones_deep(m: &Model) -> Vec<(String, usize)> {
    let joints = m.joints_at_rest();
    let above = |n: usize| joints.iter().find(|j| j.0 == n).and_then(|j| j.3);
    in_order(m).into_iter().map(|n| (m.nodes[n].name.clone(), std::iter::successors(above(n), |p| above(*p)).count())).collect()
}

/// The limb that `node` ends.
fn limb_of(m: &Model, node: usize) -> Option<Limb> {
    limbs::limbs(m).into_iter().find(|l| l.end == node)
}

/// The rest place's frame of `node` (its parent's, in the model's space).
fn frame_of(m: &Model, node: usize) -> Mat4 {
    m.nodes[node].parent.map_or(Mat4::IDENTITY, |p| m.pose(None, 0.0)[p])
}

/// A clip's name, the moment read and every bone there, by name ([`Workspace::clip_numbers`]).
pub type ClipNumbers = (String, f32, Vec<(String, BoneNow)>);

/// How `m` stands in `clip` at `at`: at its very end as it ends, not as it begins again.
fn world_at(m: &Model, clip: &Clip, at: f32) -> Vec<Mat4> {
    m.pose(Some(clip), at.min(clip.duration.next_down()))
}

/// Bone `node` of `m` in `clip` at `at`, in numbers; `height`: the model's.
fn numbers(m: &Model, height: f32, clip: &Clip, node: usize, at: f32) -> BoneNow {
    let (t, r) = local(m, clip, node, at);
    let round = |v: Vec3, by: f32| (v / height).to_array().map(|v| (v * by).round() / by + 0.0);
    BoneNow {
        turned: degrees(m.nodes[node].r.inverse() * r),
        moved: round(frame_of(m, node).transform_vector3(t - m.nodes[node].t), 10_000.0),
        place: limb_of(m, node).map(|_| round(world_at(m, clip, at)[node].w_axis.truncate(), 1000.0)),
        key: clip.tracks.iter().any(|t| t.node == node && key_at(&t.times, at).is_some()),
        draft: false,
    }
}

/// A limb brought to a place: the new turns of its upper bone, its lower one and the knuckle in their parents' frames, the axis it was
/// bent about, how it swung, how far short of the place it stays.
struct Brought {
    turns: [Quat; 3],
    hinge: Vec3,
    bent: limbs::Bent,
    short: f32,
}

/// `limb` in `clip` at `at` turned so that its end comes to `to` (the model's space and units); `hinge`: what it is bent about, else as it
/// is bent there.
fn bring(m: &Model, clip: &Clip, limb: &Limb, at: f32, to: Vec3, hinge: Option<Vec3>) -> Brought {
    let bones = [limb.upper, limb.lower, limb.knuckle];
    let from = bones.map(|n| local(m, clip, n, at).1);
    let world = world_at(m, clip, at);
    let place = |n: usize| world[n].w_axis.truncate();
    let turned = |n: usize| world[n].to_scale_rotation_translation().1.normalize();
    let joints = bones.map(place);
    let hinge = hinge.or_else(|| limbs::hinge(joints)).unwrap_or_else(|| turned(limb.upper) * limbs::hinge_at_rest(m, limb));
    // (A paw is brought there by its hock.)
    let goal = to - (place(limb.end) - place(limb.knuckle));
    let bent = limbs::solve(joints, hinge, goal);
    // Each bone's new turn in the model's space, said in its parent's frame, which has turned too.
    let own = |k: usize, above: Quat, turn: Quat| {
        let over = turned(bones[k]) * from[k].inverse();
        ((above * over).inverse() * turn * over * from[k]).normalize()
    };
    let mut turns = [own(0, Quat::IDENTITY, bent.upper), own(1, bent.upper, bent.lower), from[2]];
    if limb.level {
        turns[2] = own(2, bent.lower, Quat::IDENTITY);
    }
    Brought { turns, hinge, short: (goal - bent.at).length(), bent }
}

fn key_at(times: &[f32], at: f32) -> Option<usize> {
    times.iter().position(|t| (t - at).abs() < SAME)
}

/// Sets the key of `node`'s `path` at `at`.
fn set_key(clip: &mut Clip, node: usize, path: Moves, at: f32, v: [f32; 4]) {
    let k = clip.tracks.iter().position(|t| t.node == node && t.path == path).unwrap_or_else(|| {
        clip.tracks.push(Track { node, path, step: false, times: Vec::new(), values: Vec::new() });
        clip.tracks.len() - 1
    });
    let t = &mut clip.tracks[k];
    match key_at(&t.times, at) {
        Some(i) => t.values[i] = v,
        None => {
            let i = t.times.partition_point(|x| *x < at);
            t.times.insert(i, at);
            t.values.insert(i, v);
        }
    }
}

/// Where `node` is and how it is turned in `clip` at `at`, in its parent's frame.
fn local(m: &Model, clip: &Clip, node: usize, at: f32) -> (Vec3, Quat) {
    let (mut t, mut r) = (m.nodes[node].t, m.nodes[node].r);
    for tr in clip.tracks.iter().filter(|t| t.node == node && !t.times.is_empty()) {
        let v = tr.at(at);
        match tr.path {
            Moves::Translation => t = Vec3::new(v[0], v[1], v[2]),
            Moves::Rotation => r = Quat::from_array(v),
            Moves::Scale => {}
        }
    }
    (t, r.normalize())
}

/// The bones no other carries: with them the whole figure turns.
fn tops(m: &Model) -> Vec<usize> {
    m.joints_at_rest().iter().filter(|j| j.3.is_none()).map(|j| j.0).collect()
}

/// Place `t` and turn `r` of the top bone `node` (in its parent's frame) with the figure turned by `by` about the vertical.
fn turned_whole(m: &Model, node: usize, by: Quat, t: Vec3, r: Quat) -> (Vec3, Quat) {
    let (frame, rest) = (frame_of(m, node), m.nodes[node].t);
    let above = frame.to_scale_rotation_translation().1.normalize();
    (rest + frame.inverse().transform_vector3(by * frame.transform_vector3(t - rest)), (above.inverse() * by * above * r).normalize())
}

/// `clip` turned as a whole by `by` radians about the vertical, in its own keys.
pub(crate) fn turn_clip(m: &Model, clip: &mut Clip, by: f32) {
    if by == 0.0 {
        return;
    }
    let by = Quat::from_rotation_y(by);
    for node in tops(m) {
        let (t0, r0) = (m.nodes[node].t, m.nodes[node].r);
        if !clip.tracks.iter().any(|t| t.node == node && t.path == Moves::Rotation && !t.times.is_empty()) {
            set_key(clip, node, Moves::Rotation, 0.0, r0.to_array());
        }
        for t in clip.tracks.iter_mut().filter(|t| t.node == node) {
            for v in &mut t.values {
                match t.path {
                    Moves::Rotation => *v = turned_whole(m, node, by, t0, Quat::from_array(*v)).1.to_array(),
                    Moves::Translation => {
                        let p = turned_whole(m, node, by, Vec3::new(v[0], v[1], v[2]), r0).0;
                        *v = [p.x, p.y, p.z, v[3]];
                    }
                    Moves::Scale => {}
                }
            }
        }
    }
}

/// `q` mirrored across the plane between left and right (x = 0).
fn mirrored(q: Quat) -> Quat {
    Quat::from_xyzw(q.x, -q.y, -q.z, q.w)
}

/// A bone and the one that gets its turns when a pose is mirrored: its partner on the other side, or itself.
struct Twin {
    from: usize,
    to: usize,
    /// How the parents of the two and they themselves are turned at rest, in the model's space.
    rest: [Quat; 4],
    /// The parents' frames at rest.
    frames: [Mat4; 2],
    places: [Vec3; 2],
}

impl Twin {
    /// Turn `r` of `from` (in its parent's frame) as `to`'s.
    fn turn(&self, r: Quat) -> Quat {
        let [from_above, to_above, from, to] = self.rest;
        let away = from_above * r * from.inverse();
        (to_above.inverse() * mirrored(away) * to).normalize()
    }

    /// Place `t` of `from` (in its parent's frame) as `to`'s.
    fn place(&self, t: Vec3) -> Vec3 {
        let away = self.frames[0].transform_vector3(t - self.places[0]);
        self.places[1] + self.frames[1].inverse().transform_vector3(Vec3::new(-away.x, away.y, away.z))
    }
}

/// The partner of each bone, by the names of left and right; a bone in the middle is its own. One on a side without a partner (or
/// whose partner hangs elsewhere) has none and is left out.
fn twins(m: &Model) -> Vec<Twin> {
    let joints = m.joints_at_rest();
    let mut other: BTreeMap<usize, usize> = BTreeMap::new();
    for (l, name, ..) in &joints {
        if let Some(r) = crate::modelcheck::right_of(name).and_then(|r| joints.iter().find(|j| j.1 == r)) {
            other.insert(*l, r.0);
            other.insert(r.0, *l);
        }
    }
    let world = m.pose(None, 0.0);
    let turned = |n: Option<usize>| n.map_or(Quat::IDENTITY, |n| world[n].to_scale_rotation_translation().1.normalize());
    let above = |n: usize| joints.iter().find(|j| j.0 == n).and_then(|j| j.3);
    let mut to_of: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for from in in_order(m) {
        let to = other.get(&from).copied().unwrap_or(from);
        // (Their parents are partners too, or what hangs on one would swing with the wrong side.)
        if above(from).map(|p| to_of.get(&p).copied().unwrap_or(usize::MAX)) != above(to) {
            continue;
        }
        to_of.insert(from, to);
        let parent = |n: usize| m.nodes[n].parent;
        out.push(Twin {
            from,
            to,
            rest: [turned(parent(from)), turned(parent(to)), turned(Some(from)), turned(Some(to))],
            frames: [frame_of(m, from), frame_of(m, to)],
            places: [m.nodes[from].t, m.nodes[to].t],
        });
    }
    out
}

/// The partner of bone `node` on the other side in a pose pasted mirrored; None for one in the middle or without one.
pub(crate) fn other_side(m: &Model, node: usize) -> Option<usize> {
    twins(m).into_iter().find(|t| t.from == node).map(|t| t.to).filter(|t| *t != node)
}

/// Whether the clips are the same but for what storing rounds.
pub(crate) fn alike(a: &Clip, b: &Clip) -> bool {
    a.duration == b.duration
        && a.tracks.len() == b.tracks.len()
        && a.tracks.iter().zip(&b.tracks).all(|(s, t)| (s.node, s.path, s.step, &s.times) == (t.node, t.path, t.step, &t.times) && s.values.iter().zip(&t.values).all(|(x, y)| x.iter().zip(y).all(|(p, q)| (p - q).abs() < 1e-4)))
}

/// The frames a second whose frames `clip`'s keys lie on.
pub(crate) fn fps_of_keys(clip: &Clip) -> f32 {
    let on = |fps: f32| clip.tracks.iter().flat_map(|t| &t.times).all(|t| (t * fps - (t * fps).round()).abs() < SAME * fps);
    [12.0, 8.0, 10.0, 15.0, 24.0, 25.0, 30.0, 60.0].into_iter().find(|f| on(*f)).unwrap_or(30.0)
}

impl ClipEdit {
    fn of(clip: Clip, fps: f32, kept: bool) -> ClipEdit {
        ClipEdit { kept: kept.then(|| (clip.clone(), fps)), clip, fps, for_anim: None, draft: None, done: Vec::new(), undone: Vec::new(), going: None, reach: None }
    }

    /// How many steps can be undone and redone in the clip.
    pub fn steps(&self) -> (usize, usize) {
        (self.done.len(), self.undone.len())
    }

    /// The clip as it is now, for the step `what` that is about to change it.
    fn now(&self, what: impl Into<String>) -> Step {
        Step { what: what.into(), clip: self.clip.clone(), fps: self.fps, draft: self.draft.clone() }
    }

    /// The clip was changed: `was` is how it was before. `going`: a change that may go on (a drag) and is one step with what follows it.
    fn stepped(&mut self, was: Step, going: bool) {
        if going && self.going.as_ref() == Some(&was.what) {
            return;
        }
        self.going = going.then(|| was.what.clone());
        self.undone.clear();
        self.done.push(was);
        if self.done.len() > STEPS {
            self.done.remove(0);
        }
    }

    /// One step back, or forward again: what it was.
    fn step(&mut self, forward: bool) -> Option<String> {
        self.going = None;
        let to = if forward { self.undone.pop() } else { self.done.pop() }?;
        let what = to.what.clone();
        let now = self.now(what.as_str());
        if forward { &mut self.done } else { &mut self.undone }.push(now);
        (self.clip, self.fps, self.draft) = (to.clip, to.fps, to.draft);
        Some(what)
    }

    /// Whether its file has it as it is here (a pose not keyed isn't asked about).
    pub fn saved(&self) -> bool {
        self.kept.as_ref().is_some_and(|(c, f)| *c == self.clip && *f == self.fps)
    }

    /// Whether its file has it at all, perhaps otherwise.
    pub fn in_file(&self) -> bool {
        self.kept.is_some()
    }

    /// The moment `at` means: that of a key close by, else the nearest frame, inside the clip.
    pub fn moment(&self, at: f32) -> f32 {
        let at = if at.is_finite() { at.clamp(0.0, self.clip.duration) } else { 0.0 };
        match self.clip.tracks.iter().flat_map(|t| &t.times).find(|t| (**t - at).abs() < SAME) {
            Some(t) => *t,
            None => ((at * self.fps).round() / self.fps).min(self.clip.duration),
        }
    }

    /// The clip as shown at `at`: with what is posed there and not keyed.
    pub fn shown(&self, m: &Model, at: f32) -> Clip {
        let mut clip = self.clip.clone();
        for p in self.draft_at(at) {
            put_pose(m, &mut clip, p, at);
        }
        clip
    }

    fn draft_at(&self, at: f32) -> &[Posed] {
        self.draft.as_ref().filter(|d| (d.at - at).abs() < SAME).map_or(&[], |d| &d.bones)
    }

    /// The bones posed and not keyed, and when.
    pub fn not_keyed(&self, m: &Model) -> Option<(f32, Vec<String>)> {
        self.draft.as_ref().map(|d| (d.at, d.bones.iter().map(|p| m.nodes[p.node].name.clone()).collect()))
    }

    /// Whether any bone is posed at `at` and not keyed.
    pub fn not_keyed_at(&self, at: f32) -> bool {
        !self.draft_at(at).is_empty()
    }

    /// The bones with keys, from the hips on; then anything else the clip moves.
    pub fn rows(&self, m: &Model) -> Vec<Row> {
        let mut nodes = in_order(m);
        for t in &self.clip.tracks {
            if !nodes.contains(&t.node) {
                nodes.push(t.node);
            }
        }
        let row = |n: usize| {
            let mut times: Vec<f32> = self.clip.tracks.iter().filter(|t| t.node == n).flat_map(|t| t.times.iter().copied()).collect();
            times.sort_by(f32::total_cmp);
            times.dedup_by(|b, a| *b - *a < SAME);
            Row { bone: m.nodes[n].name.clone(), times }
        };
        nodes.into_iter().map(row).filter(|r| !r.times.is_empty()).collect()
    }

    fn last_key(&self) -> f32 {
        self.clip.tracks.iter().filter_map(|t| t.times.last()).copied().fold(0.0, f32::max)
    }

    fn pose_bone(&mut self, m: &Model, node: usize, at: f32, change: impl FnOnce(&mut Posed)) {
        let at = self.moment(at);
        let shown = self.shown(m, at);
        if self.draft.as_ref().is_none_or(|d| (d.at - at).abs() >= SAME) {
            self.draft = Some(Draft { at, bones: Vec::new() });
        }
        let Some(d) = &mut self.draft else { return };
        let k = d.bones.iter().position(|p| p.node == node).unwrap_or_else(|| {
            let (t, r) = local(m, &shown, node, at);
            d.bones.push(Posed { node, turned: degrees(m.nodes[node].r.inverse() * r), r, t });
            d.bones.len() - 1
        });
        change(&mut d.bones[k]);
    }
}

/// Whether `node` lies elsewhere than at rest when its place is `t`.
fn off_rest(m: &Model, node: usize, t: Vec3) -> bool {
    let rest = m.nodes[node].t;
    (t - rest).length() > 1e-4 * rest.length().max(1e-3)
}

/// `node`'s first keys of its place: at every moment it has a key of its turn it stays where it was, at rest. (Without them the one place
/// keyed would hold through the whole clip.)
fn keep_place(m: &Model, clip: &mut Clip, node: usize) {
    let has = |path: Moves| clip.tracks.iter().find(|t| t.node == node && t.path == path && !t.times.is_empty());
    if let (None, Some(turns)) = (has(Moves::Translation), has(Moves::Rotation)) {
        let rest = m.nodes[node].t;
        for at in turns.times.clone() {
            set_key(clip, node, Moves::Translation, at, [rest.x, rest.y, rest.z, 0.0]);
        }
    }
}

/// Keys for a posed bone: its turn, and its place when it is one that moves or was moved.
fn put_pose(m: &Model, clip: &mut Clip, p: &Posed, at: f32) {
    let moves = can_move(m, p.node) || off_rest(m, p.node, p.t) || clip.tracks.iter().any(|t| t.node == p.node && t.path == Moves::Translation);
    if moves && !can_move(m, p.node) {
        keep_place(m, clip, p.node);
    }
    set_key(clip, p.node, Moves::Rotation, at, p.r.to_array());
    if moves {
        set_key(clip, p.node, Moves::Translation, at, [p.t.x, p.t.y, p.t.z, 0.0]);
    }
}

impl Pose {
    /// Where it was taken: `of Running at 0.30 s`.
    pub fn said(&self) -> String {
        self.from.as_ref().map_or_else(|| "at rest".to_string(), |(c, at)| format!("of {c} at {at:.2} s"))
    }
}

/// What the workspace keeps of the clips being made.
#[derive(Default)]
pub struct Made {
    /// The clip being edited, by its model's id.
    pub edits: BTreeMap<String, ClipEdit>,
    /// The pose copied last.
    pub pose: Option<Pose>,
    /// The proportions a model had before they were first changed by hand (`proportions.rs`), by its id.
    pub builds: BTreeMap<String, Vec<rustpg_engine::defs::BoneScale>>,
    /// What the figure kit built of the models a build was taken of since the editor started (`kitmade.rs`), by their ids.
    pub kit: BTreeMap<String, crate::kitmade::Built>,
    /// The clips' names in the files of made clips, read again when a file changed.
    names: std::cell::RefCell<BTreeMap<PathBuf, (FileStamp, Vec<String>)>>,
}

/// An animation's name as the definitions have it: `Attack 2H` is `attack_2h`.
pub fn anim_name(anim: &str) -> String {
    anim.trim().to_lowercase().replace([' ', '-'], "_")
}

/// The file the clips made for a model go into: beside its own.
pub fn made_file(def: &ModelDef) -> String {
    let stem = def.file.rsplit_once('.').map_or(def.file.as_str(), |(s, _)| s);
    format!("{stem}_made.glb")
}

/// What is said of the other models `ids` that have a file of made clips in their lists (None: there are none).
pub(crate) fn listed_too(ids: &[String]) -> Option<String> {
    let more = if ids.len() > 3 { format!(" and {} more", ids.len() - 3) } else { String::new() };
    (!ids.is_empty()).then(|| format!("In the list of {}{more} too: the same model file", ids.iter().take(3).cloned().collect::<Vec<_>>().join(", ")))
}

impl Workspace {
    /// Model `id` for making clips, or why it can't have any of its own.
    pub(crate) fn clip_model(&self, id: &str) -> Result<(&ModelDef, &Model), String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        if def.part.is_some() {
            return Err(format!("{id} is a piece other models wear: make the clip on the figure that wears it"));
        }
        if let Some(r) = &def.rig {
            return Err(format!("{id} has the skeleton of {}: make the clip on that model", r.template));
        }
        let m = self.assets.models.model(id).ok_or_else(|| format!("{id} isn't loaded"))?;
        if m.joints.len() < 2 {
            return Err(format!("{id} has no skeleton: nothing of it can be animated"));
        }
        Ok((def, m))
    }

    /// Whether clips can be made for model `id`: why not.
    pub fn clip_refusal(&self, id: &str) -> Option<String> {
        self.clip_model(id).err()
    }

    /// The names in the file of made clips at `path` (none without a file).
    pub(crate) fn names_in(&self, path: &Path) -> Vec<String> {
        let mut names = self.made.names.borrow_mut();
        if let Some((_, n)) = names.get(path).filter(|(s, _)| s.still(path)) {
            return n.clone();
        }
        let stamp = FileStamp::of(path);
        let read = if stamp.there() { rustpg_engine::model::clip_names_in_file(path).unwrap_or_default() } else { Vec::new() };
        names.insert(path.to_path_buf(), (stamp, read.clone()));
        read
    }

    /// The clips made for model `id` (those of its own file of them): what can be edited and deleted.
    pub fn made_clips(&self, id: &str) -> Vec<String> {
        let Some(def) = self.project.db.model(id) else { return Vec::new() };
        let rel = made_file(def);
        if !def.clip_files.contains(&rel) {
            return Vec::new();
        }
        self.names_in(&self.project.root.join(rel))
    }

    /// Clip `name` of model `id` as the editor shows it: one made here as it was made, any other as the game turns it.
    pub fn clip_of<'a>(&self, id: &str, name: &'a str) -> ClipOf<'a> {
        if self.made_clips(id).iter().any(|n| n == name) { ClipOf::Made(name) } else { ClipOf::Named(name) }
    }

    /// How far clip `name` of model `id` is turned as a whole where it is shown (radians about the vertical): one made here never.
    pub fn clip_turned(&self, id: &str, name: &str) -> f32 {
        match self.clip_of(id, name) {
            ClipOf::Named(n) => self.assets.models.clip_turn(id, n),
            _ => 0.0,
        }
    }

    /// The animations that play model `id`'s edited clip without keeping it as made, and by how many degrees the game turns it there
    /// so that it faces the front (None: it plays it as it is).
    pub fn clip_turned_in_game(&self, id: &str) -> Option<(Vec<String>, f32)> {
        let (e, m) = self.clip_edit(id).ok()?;
        let anims: Vec<String> = self.project.db.model(id)?.clips.iter().filter(|c| c.clip == e.clip.name && !c.as_made).map(|c| c.anim.clone()).collect();
        if anims.is_empty() {
            return None;
        }
        let by = -m.facing_of(Some(&e.clip))?.to_degrees();
        (by.abs() >= 1.0).then_some((anims, by))
    }

    /// The edited clip of model `id` with its model.
    fn clip_edit(&self, id: &str) -> Result<(&ClipEdit, &Model), String> {
        let (_, m) = self.clip_model(id)?;
        Ok((self.made.edits.get(id).ok_or("no clip is being edited: start a new one, copy one or edit one made before")?, m))
    }

    fn clip_edit_mut(&mut self, id: &str) -> Result<(&mut ClipEdit, &Model), String> {
        self.clip_edit(id)?;
        let m = self.assets.models.model(id).ok_or("not loaded")?;
        Ok((self.made.edits.get_mut(id).ok_or("no clip")?, m))
    }

    fn bone_of(m: &Model, bone: &str) -> Result<usize, String> {
        m.joints.iter().copied().find(|&j| !bone.is_empty() && m.nodes[j].name == bone).ok_or_else(|| if bone.is_empty() { "no bone is picked".into() } else { format!("no bone {bone}") })
    }

    /// Frames a second of clip `name`: as an animation plays it, else as its keys lie.
    fn clip_fps_of(def: &ModelDef, clip: &Clip) -> f32 {
        def.clips.iter().find(|c| c.clip == clip.name).map_or_else(|| fps_of_keys(clip), |c| c.fps.clamp(1.0, 60.0))
    }

    /// A clip of `m`'s as it is edited: without the still track that keeps its length in the file.
    fn clip_from(m: &Model, name: &str) -> Option<Clip> {
        let mut c = m.clip(name)?.clone();
        c.tracks.retain(|t| !m.keeps_length(t));
        Some(c)
    }

    /// Whether another clip can be begun on model `id`, and named `name`.
    fn clip_begins(&self, id: &str, name: &str) -> Result<(), String> {
        let (def, m) = self.clip_model(id)?;
        self.clip_free(id)?;
        if name.is_empty() {
            return Err("name the clip first".into());
        }
        // (In the file, too, when the definition doesn't list it: writing would replace it.)
        if m.clip(name).is_some() || self.names_in(&self.project.root.join(made_file(def))).iter().any(|n| n == name) {
            return Err(format!("{id} has a clip {name} already: choose another name"));
        }
        if let Some(other) = self.clip_held_by(id, name) {
            return Err(format!("{other} is drawn from the same model file and has a clip {name} already: choose another name"));
        }
        Ok(())
    }

    /// The other models drawn from model `id`'s file on that file's own skeleton: what is made for one fits them all (a build,
    /// `bone_scales`, widens the flesh and leaves the joints where they are).
    fn of_the_same_file<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a ModelDef> {
        let file = self.project.db.model(id).map(|d| &d.file);
        self.project.db.models.iter().filter(move |d| d.id != id && Some(&d.file) == file && d.part.is_none() && d.rig.is_none())
    }

    /// Which of the clips `names` model `d` has in one of its files besides that of made clips.
    fn held_beside(&self, d: &ModelDef, names: &[String]) -> Option<String> {
        let rel = made_file(d);
        std::iter::once(&d.file).chain(d.clip_paths()).filter(|f| **f != rel).find_map(|f| self.names_in(&self.project.root.join(f)).into_iter().find(|n| names.contains(n)))
    }

    /// The model of the same file as model `id` that has a clip `name` in another file: one made by that name would take its place there.
    fn clip_held_by(&self, id: &str, name: &str) -> Option<String> {
        let name = [name.to_string()];
        self.of_the_same_file(id).find(|d| self.held_beside(d, &name).is_some()).map(|d| d.id.clone())
    }

    /// The other models that list the file of clips made for model `id` once it is `now`: every one drawn from the same model file,
    /// so that a clip made on one is there for all. Then those left out, each with why: a clip of the file would take the place
    /// of one the model has by that name.
    pub(crate) fn made_for_too(&self, id: &str, now: &[u8]) -> (Vec<String>, Vec<String>) {
        let names = rustpg_engine::model::clip_names(now).unwrap_or_default();
        let (mut with, mut without) = (Vec::new(), Vec::new());
        for d in self.of_the_same_file(id) {
            match self.held_beside(d, &names).filter(|_| !d.clip_files.contains(&made_file(d))) {
                Some(n) => without.push(format!("Not in the list of {}: it has another clip {n}", d.id)),
                None => with.push(d.id.clone()),
            }
        }
        (with, without)
    }

    fn clip_free(&self, id: &str) -> Result<(), String> {
        match self.made.edits.get(id).filter(|e| !e.saved()) {
            Some(e) => Err(format!("{} isn't saved: save or discard it first", e.clip.name)),
            None => Ok(()),
        }
    }

    /// *New*: an empty clip `name` for model `id`, every bone keyed at its start as the model stands idle (at rest without an
    /// idle clip). It is only in the editor until it is saved.
    pub fn clip_new(&mut self, id: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        self.clip_begins(id, name)?;
        let (def, m) = self.clip_model(id)?;
        let idle = def.clip_of("idle").and_then(|c| m.clip(&c.clip));
        let mut clip = Clip { name: name.to_string(), duration: NEW.0, tracks: Vec::new() };
        let none = Clip { name: String::new(), duration: 0.0, tracks: Vec::new() };
        for node in in_order(m) {
            let (t, r) = local(m, idle.unwrap_or(&none), node, 0.0);
            put_pose(m, &mut clip, &Posed { node, turned: [0.0; 3], r, t }, 0.0);
        }
        // What else the idle clip has otherwise than at rest.
        for t in idle.iter().flat_map(|c| &c.tracks) {
            let (n, v) = (&m.nodes[t.node], t.at(0.0));
            let rest = match t.path {
                Moves::Translation => n.t,
                Moves::Scale => n.s,
                Moves::Rotation => continue,
            };
            let there = clip.tracks.iter().any(|o| (o.node, o.path) == (t.node, t.path));
            if !there && (Vec3::new(v[0], v[1], v[2]) - rest).length() > 1e-4 * rest.length().max(1e-3) {
                set_key(&mut clip, t.node, t.path, 0.0, v);
            }
        }
        turn_clip(m, &mut clip, idle.map_or(0.0, |c| self.clip_turned(id, &c.name)));
        let edit = ClipEdit::of(clip, NEW.1, false);
        self.made.edits.insert(id.to_string(), edit);
        Ok(format!("{name}: a new clip of {id}, not saved yet"))
    }

    /// *Make it*: a new clip for animation `anim` of model `id`, named after it (`die`, `die_2` when it has such a clip), which plays it
    /// as soon as it is saved. Its name, and what was done.
    pub fn clip_make(&mut self, id: &str, anim: &str) -> Result<(String, String), String> {
        let anim = anim_name(anim);
        if anim.is_empty() {
            return Err("which animation?".into());
        }
        let (def, m) = self.clip_model(id)?;
        let names = self.names_in(&self.project.root.join(made_file(def)));
        let free = |n: &String| m.clip(n).is_none() && !names.contains(n) && self.clip_held_by(id, n).is_none();
        let name = std::iter::once(anim.clone()).chain((2..).map(|k| format!("{anim}_{k}"))).find(free).unwrap_or_default();
        self.clip_new(id, &name)?;
        if let Some(e) = self.made.edits.get_mut(id) {
            e.for_anim = Some(anim.clone());
        }
        Ok((name.clone(), format!("{name}: a new clip of {id}, which {anim} plays once it is saved")))
    }

    /// *Copy of…*: clip `from` of model `id` (any it has) as a new clip `name`, only in the editor until it is saved.
    pub fn clip_copy(&mut self, id: &str, from: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        self.clip_begins(id, name)?;
        let (def, m) = self.clip_model(id)?;
        let mut clip = Workspace::clip_from(m, from).ok_or_else(|| format!("{id} has no clip {from}"))?;
        let fps = Workspace::clip_fps_of(def, &clip);
        clip.name = name.to_string();
        turn_clip(m, &mut clip, self.clip_turned(id, from));
        let edit = ClipEdit::of(clip, fps, false);
        self.made.edits.insert(id.to_string(), edit);
        Ok(format!("{name}: a copy of {from}, not saved yet"))
    }

    /// *Edit*: a clip made for model `id` before. Any other clip stays as it is: a copy is edited.
    pub fn clip_open(&mut self, id: &str, name: &str) -> Result<String, String> {
        if self.made.edits.get(id).is_some_and(|e| e.clip.name == name) {
            return Ok(format!("{name} is being edited"));
        }
        self.clip_free(id)?;
        let (def, m) = self.clip_model(id)?;
        let clip = Workspace::clip_from(m, name).ok_or_else(|| format!("{id} has no clip {name}"))?;
        if !self.made_clips(id).iter().any(|n| n == name) {
            return Err(format!("{name} wasn't made here and stays as it is: edit a copy of it"));
        }
        let fps = Workspace::clip_fps_of(def, &clip);
        let edit = ClipEdit::of(clip, fps, true);
        self.made.edits.insert(id.to_string(), edit);
        Ok(format!("{name} is being edited"))
    }

    /// The edited clip of model `id` as shown at `at`.
    pub fn clip_shown(&self, id: &str, at: f32) -> Option<Clip> {
        let (e, m) = self.clip_edit(id).ok()?;
        Some(e.shown(m, at))
    }

    /// Bone `bone` in model `id`'s edited clip at `at`.
    pub fn clip_bone(&self, id: &str, bone: &str, at: f32) -> Result<BoneNow, String> {
        let (e, m) = self.clip_edit(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let draft = e.draft_at(at).iter().find(|p| p.node == node);
        let now = numbers(m, self.clip_height(id, m), &e.shown(m, at), node, at);
        Ok(BoneNow {
            turned: draft.map_or(now.turned, |p| p.turned),
            key: e.clip.tracks.iter().any(|t| t.node == node && key_at(&t.times, at).is_some()),
            draft: draft.is_some(),
            ..now
        })
    }

    /// Every bone of model `id` in numbers at `at` of clip `clip` (None: the edited one), each with its name; the clip's name and the moment
    /// that is. A clip that isn't edited is read as a copy of it would be (the turn it is shown with in its keys), so that the numbers
    /// are those to pose a bone by.
    pub fn clip_numbers(&self, id: &str, clip: Option<&str>, at: f32) -> Result<ClipNumbers, String> {
        let (_, m) = self.clip_model(id)?;
        let edited = self.made.edits.get(id).filter(|e| clip.is_none_or(|c| c == e.clip.name));
        let (shown, at) = match (edited, clip) {
            (Some(e), _) => {
                let at = e.moment(at);
                (e.shown(m, at), at)
            }
            (None, Some(name)) => {
                let mut c = Workspace::clip_from(m, name).ok_or_else(|| format!("{id} has no clip {name}"))?;
                turn_clip(m, &mut c, self.clip_turned(id, name));
                let at = if at.is_finite() { at.clamp(0.0, c.duration) } else { 0.0 };
                (c, at)
            }
            (None, None) => return Err("name the clip: none is being made".into()),
        };
        let height = self.clip_height(id, m);
        let bones = in_order(m).into_iter().map(|n| {
            let now = numbers(m, height, &shown, n, at);
            let draft = edited.is_some_and(|e| e.draft_at(at).iter().any(|p| p.node == n));
            (m.nodes[n].name.clone(), BoneNow { draft, key: now.key && !draft, ..now })
        });
        Ok((shown.name.clone(), at, bones.collect()))
    }

    /// Bone `bone` posed from how it is at `at`: `by` more degrees round its own axes as they lie there, or its place moved on by `by`.
    pub fn clip_by(&mut self, id: &str, bone: &str, what: Numbers, by: [f32; 3], at: f32) -> Result<String, String> {
        if by.iter().any(|n| !n.is_finite()) {
            return Err("three plain numbers".into());
        }
        let now = self.clip_bone(id, bone, at)?;
        let on = |v: [f32; 3]| [v[0] + by[0], v[1] + by[1], v[2] + by[2]];
        match what {
            Numbers::Turn => {
                let (e, m) = self.clip_edit_mut(id)?;
                let node = Workspace::bone_of(m, bone)?;
                let at = e.moment(at);
                let r = (local(m, &e.shown(m, at), node, at).1 * turn(by)).normalize();
                let v = degrees(m.nodes[node].r.inverse() * r);
                let was = e.now(format!("{bone} turned"));
                e.pose_bone(m, node, at, |p| (p.turned, p.r) = (v, r));
                e.stepped(was, true);
                Ok(format!("{bone} turned to {} {} {}, not keyed yet", v[0], v[1], v[2]))
            }
            Numbers::Move => self.clip_move(id, bone, on(now.moved), at),
            Numbers::Reach => self.clip_reach(id, bone, on(now.place.ok_or_else(|| format!("{bone} is no end of a limb: hands, feet and paws can be put in a place"))?), at),
        }
    }

    /// The model's standing height in its own units.
    pub(crate) fn clip_height(&self, id: &str, m: &Model) -> f32 {
        let (lo, hi) = m.bounds();
        self.project.db.model(id).map(|d| d.stand).filter(|s| *s > 0.0).unwrap_or(hi.y - lo.y).max(1e-3)
    }

    /// Bone `bone` turned by `v` degrees round X, Y and Z from its rest, at `at`: shown, a part of the clip once it is keyed.
    pub fn clip_turn(&mut self, id: &str, bone: &str, v: [f32; 3], at: f32) -> Result<String, String> {
        if v.iter().any(|n| !n.is_finite()) {
            return Err("three numbers of degrees".into());
        }
        let (e, m) = self.clip_edit_mut(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let r = m.nodes[node].r * turn(v);
        let was = e.now(format!("{bone} turned"));
        e.pose_bone(m, node, at, |p| (p.turned, p.r) = (v, r.normalize()));
        e.stepped(was, true);
        Ok(format!("{bone} turned to {} {} {}, not keyed yet", v[0], v[1], v[2]))
    }

    /// Bone `bone` as it is at `at`, for the gimbal: its `axes` and what a drag goes out from.
    pub fn clip_grip(&self, id: &str, bone: &str, axes: Axes, at: f32) -> Result<Grip, String> {
        let (e, m) = self.clip_edit(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let at = e.moment(at);
        let shown = e.shown(m, at);
        let world = world_at(m, &shown, at);
        let (t, r) = local(m, &shown, node, at);
        let above = m.nodes[node].parent.map_or(Mat4::IDENTITY, |p| world[p]);
        let turned = above.to_scale_rotation_translation().1.normalize();
        let own = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| if axes == Axes::Local { r * a } else { a });
        Ok(Grip { bone: bone.to_string(), node, at, r, t, place: world[node].w_axis.truncate(), toward: own.map(|a| (turned * a).normalize()), own, above, height: self.clip_height(id, m) })
    }

    /// The bone of `grip` turned by `amount` degrees about the axis of `handle`, or moved so far along it (parts of the model's height), from how it was
    /// when it was taken hold of: shown, not keyed yet. A hand, a foot or a paw is moved as [`Workspace::clip_drag`] does it: its limb follows.
    pub fn clip_gimbal(&mut self, id: &str, grip: &Grip, handle: Handle, amount: f32) -> Result<String, String> {
        let axis = handle.axis;
        if !amount.is_finite() || axis > 2 {
            return Err("a plain number".into());
        }
        let bone = grip.bone.as_str();
        let done = format!("{bone}: {}, not keyed yet", handle.said(amount));
        let (e, m) = self.clip_edit_mut(id)?;
        if handle.act == Act::Turn {
            let r = (Quat::from_axis_angle(grip.own[axis].normalize(), amount.to_radians()) * grip.r).normalize();
            let v = degrees(m.nodes[grip.node].r.inverse() * r);
            let was = e.now(format!("{bone} turned"));
            e.pose_bone(m, grip.node, grip.at, |p| (p.turned, p.r) = (v, r));
            e.stepped(was, true);
            return Ok(done);
        }
        let by = grip.toward[axis] * amount * grip.height;
        if limb_of(m, grip.node).is_some() {
            let short = self.clip_drag(id, bone, grip.place + by, grip.at)? / grip.height;
            return Ok(if short > 0.002 { format!("{done}. Its limb ends {short:.3} short of there") } else { done });
        }
        let t = grip.t + grip.above.inverse().transform_vector3(by);
        let (stays, aside) = (can_move(m, grip.node), Vec3::new(by.x, 0.0, by.z).length() > 1e-3 * grip.height);
        let was = e.now(format!("{bone} moved"));
        e.pose_bone(m, grip.node, grip.at, |p| p.t = t);
        e.stepped(was, true);
        Ok(if stays && aside { format!("{done}. The game keeps a figure over its feet: only the way up or down shows") } else { done })
    }

    /// Bone `bone` moved to `v` from its rest place, in parts of the model's height (x right, y up, z front, as the body stands at rest), at `at`.
    /// The game keeps a figure over its feet: of the hips' moves (and those of the skeleton's first joint) only those up and down show.
    pub fn clip_move(&mut self, id: &str, bone: &str, v: [f32; 3], at: f32) -> Result<String, String> {
        if v.iter().any(|n| !n.is_finite()) {
            return Err("three numbers, in parts of the model's height".into());
        }
        let (_, m) = self.clip_edit(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let t = m.nodes[node].t + frame_of(m, node).inverse().transform_vector3(Vec3::from(v) * self.clip_height(id, m));
        let (e, m) = self.clip_edit_mut(id)?;
        let was = e.now(format!("{bone} moved"));
        e.pose_bone(m, node, at, |p| p.t = t);
        e.stepped(was, true);
        Ok(format!("{bone} moved to {} {} {}, not keyed yet", v[0], v[1], v[2]))
    }

    /// Whether bone `bone` of model `id` moves by itself: the hips, the skeleton's first joint.
    pub(crate) fn clip_moves(&self, id: &str, bone: &str) -> bool {
        self.clip_model(id).is_ok_and(|(_, m)| Workspace::bone_of(m, bone).is_ok_and(|n| can_move(m, n)))
    }

    /// Whether bone `bone` of model `id` ends a limb: [`Workspace::clip_drag`] brings it to a place.
    pub fn clip_ends_limb(&self, id: &str, bone: &str) -> bool {
        self.clip_model(id).is_ok_and(|(_, m)| Workspace::bone_of(m, bone).is_ok_and(|n| limb_of(m, n).is_some()))
    }

    /// The hand, foot or paw `bone` brought to `to` (in the model's space and units, as it is shown), or as near as its limb reaches: the
    /// two bones above it turn, bent the way they are, and what stands on the ground stays as level as it was. Shown at `at` and not
    /// keyed yet. How far short of the place it stays, in the model's units.
    pub fn clip_drag(&mut self, id: &str, bone: &str, to: Vec3, at: f32) -> Result<f32, String> {
        let (e, m) = self.clip_edit_mut(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let limb = limb_of(m, node).ok_or_else(|| format!("{bone} is no end of a limb: hands, feet and paws can be put in a place"))?;
        if !to.is_finite() {
            return Err("a place is three numbers".into());
        }
        let at = e.moment(at);
        let was = e.now(format!("{bone} put in its place"));
        let shown = e.shown(m, at);
        let bones = [limb.upper, limb.lower, limb.knuckle];
        // (One put on from where the drag began.)
        let held = e.reach.take().filter(|r| r.end == node && r.at == at && e.going.as_ref() == Some(&was.what));
        let from = held.as_ref().map_or_else(|| bones.map(|n| local(m, &shown, n, at).1), |r| r.from);
        let mut start = shown.clone();
        for (n, r) in bones.into_iter().zip(from) {
            set_key(&mut start, n, Moves::Rotation, at, r.to_array());
        }
        let Brought { turns: to, hinge, bent, short } = bring(m, &start, &limb, at, to, held.map(|r| r.hinge));
        for (n, r) in bones.into_iter().zip(to).take(if limb.level { 3 } else { 2 }) {
            e.pose_bone(m, n, at, |p| (p.turned, p.r) = (degrees(m.nodes[n].r.inverse() * r), r));
        }
        let far = bent.swung > std::f32::consts::FRAC_PI_2;
        e.stepped(was, true);
        e.reach = Some(if far { Reach { end: node, at, from: to, hinge: bent.upper * hinge } } else { Reach { end: node, at, from, hinge } });
        Ok(short)
    }

    /// As [`Workspace::clip_drag`], the place in numbers: parts of the model's height from the floor between its feet (x right, y up, z
    /// front).
    pub fn clip_reach(&mut self, id: &str, bone: &str, v: [f32; 3], at: f32) -> Result<String, String> {
        if v.iter().any(|n| !n.is_finite()) {
            return Err("three numbers, in parts of the model's height".into());
        }
        let (_, m) = self.clip_edit(id)?;
        let height = self.clip_height(id, m);
        let short = self.clip_drag(id, bone, Vec3::from(v) * height, at)? / height;
        let [x, y, z] = self.clip_bone(id, bone, at)?.place.unwrap_or(v);
        Ok(if short > 0.002 { format!("{bone} can't reach {} {} {}: it is at {x} {y} {z}, not keyed yet", v[0], v[1], v[2]) } else { format!("{bone} is at {x} {y} {z}, not keyed yet") })
    }

    /// *Key*: bone `bone` keeps how it is at `at` there (its turn, the hips' place too), and with it every bone posed there and
    /// not keyed yet.
    pub fn clip_key(&mut self, id: &str, bone: &str, at: f32) -> Result<String, String> {
        let (e, m) = self.clip_edit_mut(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let at = e.moment(at);
        let was = e.now(format!("the key of {bone} at {at:.2} s"));
        e.pose_bone(m, node, at, |_| {});
        let bones = e.draft.take().map(|d| d.bones).unwrap_or_default();
        for p in &bones {
            put_pose(m, &mut e.clip, p, at);
        }
        e.stepped(was, false);
        let more: Vec<&str> = bones.iter().filter(|p| p.node != node).map(|p| m.nodes[p.node].name.as_str()).collect();
        Ok(format!("a key of {bone} at {at:.2} s{}", if more.is_empty() { String::new() } else { format!(", and of {}", more.join(", ")) }))
    }

    /// *Apply to all keys*: the difference that what is posed at `at` and not keyed makes there, given to every key of the bones posed, as
    /// one step: a turn round the bone's own axes, the hips' move, and for a hand, foot or paw `bone` brought to a place that offset
    /// for the limb, solved anew at each of its keys. No key is added or lost.
    pub fn clip_key_all(&mut self, id: &str, bone: &str, at: f32) -> Result<String, String> {
        let (e, m) = self.clip_edit(id)?;
        let height = self.clip_height(id, m);
        let node = Workspace::bone_of(m, bone)?;
        let at = e.moment(at);
        let posed = e.draft_at(at).to_vec();
        if posed.is_empty() {
            return Err(format!("nothing is posed at {at:.2} s: turn {bone} the way it is to be in the whole clip first"));
        }
        let name = |n: usize| m.nodes[n].name.clone();
        let has = |n: usize, path: Moves| e.clip.tracks.iter().any(|t| t.node == n && t.path == path && !t.times.is_empty());
        let limb = limb_of(m, node).filter(|l| [l.upper, l.lower].iter().all(|n| posed.iter().any(|p| p.node == *n)));
        let of_limb = |n: usize| limb.is_some_and(|l| n == l.upper || n == l.lower || (l.level && n == l.knuckle));
        // What is turned and moved by itself; `base`: the clip with only that posed at this moment, where the limb goes out from.
        let (mut clip, mut base, mut done) = (e.clip.clone(), e.clip.clone(), Vec::new());
        for p in posed.iter().filter(|p| !of_limb(p.node)) {
            let (t, r) = local(m, &e.clip, p.node, at);
            let (by, on) = ((r.inverse() * p.r).normalize(), p.t - t);
            let shift = frame_of(m, p.node).transform_vector3(on).length();
            let (turned, moved) = (by.angle_between(Quat::IDENTITY) > 1e-4, shift > 1e-5 * height);
            // (One moved for the first time: its place is keyed where its turn is.)
            let keyed = has(p.node, Moves::Translation) || (!can_move(m, p.node) && has(p.node, Moves::Rotation));
            if (turned && !has(p.node, Moves::Rotation)) || (moved && !keyed) {
                return Err(format!("{} has no key in {} to change: key it", name(p.node), e.clip.name));
            }
            if moved && !can_move(m, p.node) {
                keep_place(m, &mut clip, p.node);
            }
            for t in clip.tracks.iter_mut().filter(|t| t.node == p.node) {
                for v in &mut t.values {
                    match t.path {
                        Moves::Rotation if turned => *v = (Quat::from_array(*v) * by).normalize().to_array(),
                        Moves::Translation if moved => *v = [v[0] + on.x, v[1] + on.y, v[2] + on.z, v[3]],
                        _ => {}
                    }
                }
            }
            put_pose(m, &mut base, p, at);
            if turned || moved {
                done.push(name(p.node));
            }
        }
        let mut off = 0.0f32;
        if let Some(l) = &limb {
            let end = |c: &Clip, t: f32| world_at(m, c, t)[l.end].w_axis.truncate();
            let by = end(&e.shown(m, at), at) - end(&base, at);
            let bones = [l.upper, l.lower, l.knuckle];
            let bones = &bones[..if l.level { 3 } else { 2 }];
            if let Some(n) = bones[..2].iter().find(|n| !has(**n, Moves::Rotation)) {
                return Err(format!("{} has no key in {} to change: key it", name(*n), e.clip.name));
            }
            let mut times: Vec<f32> = clip.tracks.iter().filter(|t| bones.contains(&t.node) && t.path == Moves::Rotation).flat_map(|t| t.times.iter().copied()).collect();
            times.sort_by(f32::total_cmp);
            times.dedup_by(|b, a| *b - *a < SAME);
            // (Solved from the clip as it was at every moment, or one key would move the next.)
            let was = clip.clone();
            for t in &times {
                let to = bring(m, &was, l, *t, end(&was, *t) + by, None);
                for (n, r) in bones.iter().zip(to.turns) {
                    for track in clip.tracks.iter_mut().filter(|k| k.node == *n && k.path == Moves::Rotation) {
                        if let Some(k) = key_at(&track.times, *t) {
                            track.values[k] = r.to_array();
                        }
                    }
                }
            }
            // (A bone without a key where the other has one can't follow it there; nor does a limb reach everywhere.)
            off = times.iter().map(|t| (end(&clip, *t) - end(&was, *t) - by).length()).fold(0.0, f32::max) / height;
            if by.length() > 1e-5 * height {
                done.push(name(l.end));
            }
        }
        if done.is_empty() {
            return Err(format!("what is posed at {at:.2} s is as the clip has it: nothing to change"));
        }
        let keys: usize = clip.tracks.iter().filter(|t| posed.iter().any(|p| p.node == t.node)).map(|t| t.times.len()).max().unwrap_or(0);
        let (e, _) = self.clip_edit_mut(id)?;
        let done = done.join(", ");
        let was = e.now(format!("{done} through the whole clip"));
        (e.clip, e.draft) = (clip, None);
        e.stepped(was, false);
        let short = if off > 0.005 { format!("; at some of them it stays up to {off:.3} of the model's height short of its place") } else { String::new() };
        Ok(format!("{done} changed through the whole clip, at {} of each bone{short}", if keys == 1 { "the one key".to_string() } else { format!("up to {keys} keys") }))
    }

    /// *Remove key*: that of bone `bone` at `at`, and what is posed there and not keyed.
    pub fn clip_unkey(&mut self, id: &str, bone: &str, at: f32) -> Result<String, String> {
        let (e, m) = self.clip_edit_mut(id)?;
        let node = Workspace::bone_of(m, bone)?;
        let was = e.now(format!("the key of {bone} at {at:.2} s removed"));
        let mut gone = false;
        if let Some(d) = e.draft.as_mut().filter(|d| (d.at - at).abs() < SAME) {
            let n = d.bones.len();
            d.bones.retain(|p| p.node != node);
            gone = d.bones.len() < n;
        }
        e.draft = e.draft.take().filter(|d| !d.bones.is_empty());
        for t in e.clip.tracks.iter_mut().filter(|t| t.node == node) {
            if let Some(k) = key_at(&t.times, at) {
                t.times.remove(k);
                t.values.remove(k);
                gone = true;
            }
        }
        e.clip.tracks.retain(|t| !t.times.is_empty());
        if !gone {
            return Err(format!("{bone} has no key at {at:.2} s"));
        }
        e.stepped(was, false);
        Ok(format!("no key of {bone} at {at:.2} s any more"))
    }

    /// The key of `bone` at `from` moved to `to` (the nearest frame), refused where the bone has another.
    pub fn clip_move_key(&mut self, id: &str, bone: &str, from: f32, to: f32) -> Result<String, String> {
        let (e, m) = self.clip_edit_mut(id)?;
        // (A row of the strip may also be a node that is no joint.)
        let node = Workspace::bone_of(m, bone).or_else(|w| m.nodes.iter().position(|n| n.name == bone).ok_or(w))?;
        let to = ((to.clamp(0.0, e.clip.duration) * e.fps).round() / e.fps).min(e.clip.duration);
        let mine = |t: &&Track| t.node == node;
        if !e.clip.tracks.iter().filter(mine).any(|t| key_at(&t.times, from).is_some()) {
            return Err(format!("{bone} has no key at {from:.2} s"));
        }
        if (to - from).abs() < SAME {
            return Ok(format!("the key of {bone} stays at {from:.2} s"));
        }
        if e.clip.tracks.iter().filter(mine).any(|t| key_at(&t.times, to).is_some()) {
            return Err(format!("{bone} has a key at {to:.2} s already"));
        }
        let was = e.now(format!("the key of {bone} moved to {to:.2} s"));
        e.stepped(was, false);
        for t in e.clip.tracks.iter_mut().filter(|t| t.node == node) {
            let Some(k) = key_at(&t.times, from) else { continue };
            t.times.remove(k);
            let v = t.values.remove(k);
            let i = t.times.partition_point(|x| *x < to);
            t.times.insert(i, to);
            t.values.insert(i, v);
        }
        Ok(format!("the key of {bone} moved from {from:.2} to {to:.2} s"))
    }

    /// The edited clip lasts `seconds` (whole frames), never less than to its last key.
    pub fn clip_length(&mut self, id: &str, seconds: f32) -> Result<String, String> {
        let (e, _) = self.clip_edit_mut(id)?;
        if !seconds.is_finite() || seconds <= 0.0 || seconds > LONGEST {
            return Err(format!("a clip lasts up to {LONGEST} seconds"));
        }
        let (last, whole) = (e.last_key(), (seconds * e.fps).round().max(1.0) / e.fps);
        if whole < last - SAME {
            return Err(format!("its last key is at {last:.2} s: move or remove the keys after {whole:.2} s first"));
        }
        let was = e.now("the length");
        e.stepped(was, true);
        e.clip.duration = whole.max(last);
        e.draft = e.draft.take().filter(|d| d.at <= e.clip.duration);
        Ok(format!("{} lasts {:.2} s", e.clip.name, e.clip.duration))
    }

    /// The edited clip is drawn with `fps` frames a second (as its animations are, once it is saved): new and moved keys lie
    /// on them. Keys set before stay where they are.
    pub fn clip_fps(&mut self, id: &str, fps: f32) -> Result<String, String> {
        let (e, _) = self.clip_edit_mut(id)?;
        if !(1.0..=60.0).contains(&fps) {
            return Err("1 to 60 frames a second".into());
        }
        let was = e.now("the speed");
        e.stepped(was, true);
        e.fps = fps;
        Ok(format!("{}: {fps} frames a second", e.clip.name))
    }

    /// *Copy pose*: how every bone of model `id` is turned (and where the hips are) at `at` of `clip`: the edited one as it is shown, any
    /// other its files hold, or None = at rest.
    pub fn clip_copy_pose(&mut self, id: &str, clip: Option<&str>, at: f32) -> Result<String, String> {
        let (_, m) = self.clip_model(id)?;
        let none = Clip { name: String::new(), duration: 0.0, tracks: Vec::new() };
        let edited = self.made.edits.get(id).filter(|e| Some(e.clip.name.as_str()) == clip);
        let (shown, at, turned) = match (edited, clip) {
            (Some(e), _) => {
                let at = e.moment(at);
                (e.shown(m, at), at, 0.0)
            }
            (None, Some(name)) => {
                let c = m.clip(name).ok_or_else(|| format!("{id} has no clip {name}"))?;
                (c.clone(), if at.is_finite() { at.clamp(0.0, c.duration) } else { 0.0 }, self.clip_turned(id, name))
            }
            (None, None) => (none, 0.0, 0.0),
        };
        let bones = in_order(m).into_iter().map(|n| {
            let (t, r) = local(m, &shown, n, at);
            (m.nodes[n].name.clone(), t, r)
        });
        let pose = Pose { model: id.to_string(), from: clip.map(|c| (c.to_string(), at)), turned, bones: bones.collect() };
        let said = format!("Copied the pose {}", pose.said());
        self.made.pose = Some(pose);
        Ok(said)
    }

    /// *Paste*, *Paste mirrored*: the copied pose as keys of every bone at `at` of model `id`'s edited clip; `mirror`: left and right
    /// changed over. A pose out of another clip faces the way it did there.
    pub fn clip_paste(&mut self, id: &str, mirror: bool, at: f32) -> Result<String, String> {
        self.clip_edit(id)?;
        let pose = self.made.pose.clone().ok_or("no pose is copied yet")?;
        if pose.model != id {
            return Err(format!("the copied pose is one of {}: copy one of this model", pose.model));
        }
        let (e, m) = self.clip_edit_mut(id)?;
        let at = e.moment(at);
        let tops = tops(m);
        let mut bones: BTreeMap<usize, (Vec3, Quat)> = BTreeMap::new();
        for (name, t, r) in &pose.bones {
            let Ok(node) = Workspace::bone_of(m, name) else { continue };
            let turns = pose.turned != 0.0 && tops.contains(&node);
            bones.insert(node, if turns { turned_whole(m, node, Quat::from_rotation_y(pose.turned), *t, *r) } else { (*t, *r) });
        }
        if mirror {
            bones = twins(m).iter().filter_map(|w| bones.get(&w.from).map(|(t, r)| (w.to, (w.place(*t), w.turn(*r))))).collect();
        }
        let how = if mirror { "pasted mirrored" } else { "pasted" };
        let was = e.now(format!("the pose {how} at {at:.2} s"));
        for (node, (t, r)) in &bones {
            put_pose(m, &mut e.clip, &Posed { node: *node, turned: [0.0; 3], r: *r, t: *t }, at);
        }
        e.draft = e.draft.take().filter(|d| (d.at - at).abs() >= SAME);
        e.stepped(was, false);
        Ok(format!("The pose {} {how} at {at:.2} s: keys of {} bones", pose.said(), bones.len()))
    }

    /// *Mirror the clip*: left and right changed over in the whole edited clip, its keys where they were.
    pub fn clip_mirror(&mut self, id: &str) -> Result<String, String> {
        let (e, m) = self.clip_edit_mut(id)?;
        let twins = twins(m);
        let was = e.now("the clip mirrored");
        // (A pose not keyed is no part of the clip: it is let go of.)
        e.draft = None;
        for t in &mut e.clip.tracks {
            let Some(w) = twins.iter().find(|w| w.from == t.node) else { continue };
            t.node = w.to;
            for v in &mut t.values {
                match t.path {
                    Moves::Rotation => *v = w.turn(Quat::from_array(*v)).to_array(),
                    Moves::Translation => {
                        let p = w.place(Vec3::new(v[0], v[1], v[2]));
                        *v = [p.x, p.y, p.z, v[3]];
                    }
                    Moves::Scale => {}
                }
            }
        }
        e.stepped(was, false);
        Ok(format!("{} mirrored: left and right changed over", e.clip.name))
    }

    /// The last change of model `id`'s edited clip taken back (`redo`: done again). The project's history has nothing of it.
    pub fn clip_step(&mut self, id: &str, redo: bool) -> Result<String, String> {
        let (e, _) = self.clip_edit_mut(id)?;
        let name = e.clip.name.clone();
        match e.step(redo) {
            Some(what) => Ok(format!("{} in {name}: {what}", if redo { "Redone" } else { "Undone" })),
            None => Err(format!("nothing to {} in {name}", if redo { "redo" } else { "undo" })),
        }
    }

    /// Nothing is being dragged in model `id`'s edited clip any more: what changes next is a step of its own.
    pub fn clip_rest(&mut self, id: &str) {
        if let Some(e) = self.made.edits.get_mut(id) {
            e.going = None;
        }
    }

    /// Several changes of model `id`'s edited clip as one step `what`; when one is refused, none is made.
    pub fn clip_at_once<T>(&mut self, id: &str, what: &str, change: impl FnOnce(&mut Workspace) -> Result<T, String>) -> Result<T, String> {
        self.clip_edit(id)?;
        let was = self.made.edits.get(id).cloned().ok_or("no clip")?;
        let r = change(self);
        match (&r, self.made.edits.get_mut(id)) {
            (Err(_), Some(e)) => *e = was,
            (Ok(_), Some(e)) => {
                let step = was.now(what);
                (e.done, e.going) = (was.done, None);
                e.stepped(step, false);
            }
            _ => {}
        }
        r
    }

    /// Whether a clip is being edited that its file hasn't as it is.
    pub fn clips_unsaved(&self) -> bool {
        self.made.edits.iter().any(|(id, e)| !e.saved() && self.project.db.model(id).is_some())
    }

    /// Saves every edited clip that isn't: how many, and what couldn't be.
    pub fn save_clips(&mut self) -> (usize, Vec<String>) {
        let ids: Vec<String> = self.made.edits.iter().filter(|(id, e)| !e.saved() && self.project.db.model(id).is_some()).map(|(id, _)| id.clone()).collect();
        let (mut saved, mut failed) = (0, Vec::new());
        for id in ids {
            match self.clip_save(&id) {
                Ok(_) => saved += 1,
                Err(e) => failed.push(e),
            }
            // (Each a step of its own.)
            self.history_frame(None);
        }
        (saved, failed)
    }

    /// *Save clip*: the edited clip of model `id` written into its file of made clips, which its definition lists from then on and
    /// that of every other model drawn from the same file: the clip is offered on them too, and none of their animations plays it yet.
    /// One step of the history: undo writes the file back as it was.
    pub fn clip_save(&mut self, id: &str) -> Result<String, String> {
        let (e, m) = self.clip_edit(id)?;
        if e.saved() {
            return Ok(format!("{} is saved", e.clip.name));
        }
        let (clip, fps) = (e.clip.clone(), e.fps);
        let rel = made_file(self.clip_model(id)?.0);
        let was = self.read_made(&rel)?;
        let bytes = rustpg_engine::model::put_clip(was.as_deref(), m, &clip).map_err(|e| format!("{} can't be saved: {e:#}", clip.name))?;
        let name = clip.name.clone();
        // (Made for an animation: that plays it from its first save on, unless it has got another clip meanwhile.)
        let has = |a: &str| self.project.db.model(id).and_then(|d| d.clip_of(a)).is_some_and(|c| m.clip(&c.clip).is_some());
        let plays = e.for_anim.clone().filter(|a| !e.in_file() && !has(a));
        let map = plays.as_ref().map(|a| ClipMap { anim: a.clone(), clip: name.clone(), fps, hit: None, as_made: true });
        let (too, without) = self.made_for_too(id, &bytes);
        let new: Vec<String> = too.iter().filter(|o| self.project.db.model(o).is_some_and(|d| !d.clip_files.contains(&rel))).cloned().collect();
        self.write_made(&rel, was, Some(bytes), &format!("Save the clip {name}"), |d| {
            if (d.id == id || new.contains(&d.id)) && !d.clip_files.contains(&rel) {
                d.clip_files.push(rel.clone());
            }
            if d.id != id {
                return;
            }
            if let Some(map) = map.clone() {
                d.clips.retain(|c| c.anim != map.anim);
                d.clips.push(map);
            }
            d.clips.iter_mut().filter(|c| c.clip == name).for_each(|c| c.fps = fps);
        })?;
        if let Some(e) = self.made.edits.get_mut(id) {
            e.kept = Some((clip, fps));
        }
        let mut said = format!("Saved the clip {name} in {rel}{}", plays.map_or(String::new(), |a| format!(": {a} plays it")));
        for more in listed_too(&new).into_iter().chain(without) {
            said += &format!(". {more}");
        }
        self.set_status(said.clone());
        Ok(said)
    }

    /// *Discard*: the edited clip of model `id` is let go of, what isn't saved of it dropped.
    pub fn clip_discard(&mut self, id: &str) -> Result<String, String> {
        let e = self.made.edits.remove(id).ok_or("no clip is being edited")?;
        Ok(match (e.saved(), e.in_file()) {
            (true, _) => format!("{} is no longer edited", e.clip.name),
            (false, true) => format!("{} is as it was saved", e.clip.name),
            (false, false) => format!("{} is dropped", e.clip.name),
        })
    }

    /// *Delete*: clip `name`, made for model `id`, leaves its file (the last one takes the file with it). Refused while an
    /// animation plays it, on any model that has it from that file. One step of the history.
    pub fn clip_delete(&mut self, id: &str, name: &str) -> Result<String, String> {
        let (def, _) = self.clip_model(id)?;
        if !self.made_clips(id).iter().any(|n| n == name) {
            return Err(format!("{name} is no clip made for {id}"));
        }
        let rel = made_file(def);
        // (Also one that shares the file as clips of another model, and one on the skeleton of such a model: it plays that one's clips.)
        let lists = |d: &ModelDef| d.clip_paths().any(|f| *f == rel);
        let users: Vec<&ModelDef> = self.project.db.models.iter().filter(|d| lists(d) || d.rig.as_ref().and_then(|r| self.project.db.model(&r.template)).is_some_and(lists)).collect();
        let played: Vec<String> = users.iter().flat_map(|d| d.clips.iter().filter(|c| c.clip == name).map(|c| if d.id == id { c.anim.clone() } else { format!("{} of {}", c.anim, d.id) })).collect();
        if !played.is_empty() {
            return Err(format!("{name} is played by {}: give it another clip first", played.join(", ")));
        }
        let was = self.read_made(&rel)?.ok_or_else(|| format!("{rel} is gone"))?;
        let left = rustpg_engine::model::remove_clip(&was, name).map_err(|e| format!("{name} can't be deleted: {e:#}"))?;
        // (The file goes with its last clip, out of the list of every model that has it: nobody plays it.)
        let last = self.made_clips(id).len() == 1;
        if self.made.edits.get(id).is_some_and(|e| e.clip.name == name) {
            self.made.edits.remove(id);
        }
        self.write_made(&rel, Some(was), (!last).then_some(left), &format!("Delete the clip {name}"), |d| {
            if last {
                d.clip_files.retain(|f| *f != rel);
                d.shared_clips.retain(|f| *f != rel);
            }
        })?;
        let said = format!("Deleted the clip {name} (Undo brings it back)");
        self.set_status(said.clone());
        Ok(said)
    }

    /// The animations of model `id` that play clip `name`.
    pub fn clip_played_by(&self, id: &str, name: &str) -> Vec<String> {
        self.project.db.model(id).map(|d| d.clips.iter().filter(|c| c.clip == name).map(|c| c.anim.clone()).collect()).unwrap_or_default()
    }

    /// *Plays*: animation `anim` of model `id` plays the edited clip, at its frames a second (a change of the definition like
    /// any other).
    pub fn clip_plays(&mut self, id: &str, anim: &str) -> Result<String, String> {
        let (e, _) = self.clip_edit(id)?;
        let (name, fps) = (e.clip.name.clone(), e.fps);
        if !e.in_file() {
            return Err(format!("save {name} first: the game plays it from its file"));
        }
        let anim = anim_name(anim);
        self.history_frame(None);
        let was = self.project.db.model(id).cloned();
        self.model_play(id, &anim, Some(&name))?;
        self.model_fps(id, &anim, fps)?;
        if self.project.db.model(id) != was.as_ref() {
            self.begin(&format!("{}: {anim} plays {name}", was.as_ref().map_or(id, ModelDef::label)));
        }
        Ok(format!("{anim} plays {name}"))
    }

    /// The file of made clips `rel` as it is (None: there is none yet).
    pub(crate) fn read_made(&self, rel: &str) -> Result<Option<Vec<u8>>, String> {
        if self.exporting {
            return Err("Not saved yet: the game is being exported from the project's files. Save once it is done.".into());
        }
        let path = self.project.root.join(rel);
        if !path.exists() {
            return Ok(None);
        }
        std::fs::read(&path).map(Some).map_err(|e| format!("{rel} can't be read: {e}"))
    }

    /// Writes the file of made clips `rel` (`now`: None takes it away; as it was: it isn't touched), changes the models' definitions with
    /// it (`change` is asked for each) and reads the models that play it again: one step of the history, none when nothing changed.
    /// The definitions are saved with it when one changed: the file and what lists it belong together.
    pub(crate) fn write_made(&mut self, rel: &str, was: Option<Vec<u8>>, now: Option<Vec<u8>>, label: &str, mut change: impl FnMut(&mut ModelDef)) -> Result<(), String> {
        // (What was changed just before, another clip saved too, is a step of its own.)
        self.history_frame(None);
        let path = self.project.root.join(rel);
        let written = was != now;
        if written {
            match &now {
                Some(b) => crate::files::write_file(&path, b),
                None => std::fs::remove_file(&path),
            }
            .map_err(|e| format!("{rel} can't be written: {e}"))?;
            rustpg_engine::sys::file_changed(&path);
        }
        let mut changed = false;
        for d in &mut self.project.db.models {
            let before = d.clone();
            change(d);
            changed |= *d != before;
        }
        if !written && !changed {
            return Ok(());
        }
        self.begin(label);
        if written {
            self.db_hist.record(Extra::Written(Box::new(Written { files: vec![(path.clone(), was)], docs: Vec::new() })));
            self.watch_note(&path);
        }
        self.read_models_again(&[path]);
        self.search_stale = true;
        self.stale = true;
        self.problems.stale = true;
        if changed {
            self.defs_dirty = true;
            self.save_defs()?;
        }
        Ok(())
    }

    /// Files were written or taken away: the models that are made from one (or were, or take their skeleton from such a one) are
    /// read again, and the clips edited of them follow what is in the files now.
    pub(crate) fn read_models_again(&mut self, paths: &[PathBuf]) {
        let rels: Vec<String> = paths.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb"))).filter_map(|p| p.strip_prefix(&self.project.root).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).collect();
        if rels.is_empty() {
            return;
        }
        let models = &self.assets.models;
        let of = |d: &ModelDef| d.files().any(|f| rels.contains(f));
        let touched = |d: &ModelDef| of(d) || (models.is_loaded(&d.id) && models.def(&d.id).is_some_and(of));
        let own: Vec<&str> = self.project.db.models.iter().filter(|d| touched(d)).map(|d| d.id.as_str()).collect();
        let ids: Vec<String> = self.project.db.models.iter().filter(|d| own.contains(&d.id.as_str()) || d.rig.as_ref().is_some_and(|r| own.contains(&r.template.as_str()))).map(|d| d.id.clone()).collect();
        let root = self.project.root.clone();
        self.assets.models.read_again(&self.project.db, &ids, &|rel| rustpg_engine::sys::read(&root.join(rel)));
        for id in ids {
            let Some(e) = self.made.edits.get(&id) else { continue };
            let Ok((def, m)) = self.clip_model(&id) else { continue };
            let now = Some(e.clip.name.as_str()).filter(|n| self.made_clips(&id).iter().any(|c| c == n)).and_then(|n| Workspace::clip_from(m, n)).map(|c| {
                let fps = Workspace::clip_fps_of(def, &c);
                (c, fps)
            });
            let (saved, same) = (e.saved(), now.as_ref().is_some_and(|(c, f)| alike(c, &e.clip) && *f == e.fps));
            match (now, self.made.edits.get_mut(&id)) {
                // (What the file has now is what is edited: the exact one stays.)
                (Some(_), Some(e)) if same => e.kept = Some((e.clip.clone(), e.fps)),
                (Some((c, fps)), Some(_)) if saved => {
                    let edit = ClipEdit::of(c, fps, true);
                    self.made.edits.insert(id, edit);
                }
                (None, Some(_)) if saved => {
                    self.made.edits.remove(&id);
                }
                // (Changed and not saved: it stays, to be saved into the file as it is now.)
                (now, Some(e)) => e.kept = now,
                (_, None) => {}
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rustpg_engine::render::model::Models;

    /// An empty project with model `id` from `files` (its own, then its clips'), `idle` its idle clip; read without a graphics
    /// device.
    pub(crate) fn scratch(tag: &str, id: &str, files: &[&str], idle: &str) -> (Workspace, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-clipedit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        std::fs::create_dir_all(dir.join("models")).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rels: Vec<String> = files.iter().map(|f| format!("models/{}", f.rsplit_once('/').unwrap().1)).collect();
        for (from, to) in files.iter().zip(&rels) {
            std::fs::copy(root.join(from), dir.join(to)).unwrap();
        }
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let idle = ClipMap { anim: "idle".into(), clip: idle.into(), fps: 8.0, hit: None, as_made: false };
        ws.project.db.models.push(ModelDef { clip_files: rels[1..].to_vec(), clips: vec![idle], ..ModelDef::new(id, &rels[0]) });
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        (ws, dir)
    }

    fn bones(tag: &str) -> (Workspace, PathBuf) {
        scratch(tag, "bones", &["crates/engine/tests/fixtures/model_two_bones.glb"], "bend")
    }

    pub(crate) fn hero(tag: &str) -> (Workspace, PathBuf) {
        scratch(tag, "hero", &["assets/starter_library/models/human_m.glb", "assets/starter_library/models/human_m_clips.glb"], "Idle_3")
    }

    fn times(ws: &Workspace, id: &str, bone: &str) -> Vec<f32> {
        let m = ws.assets.models.model(id).unwrap();
        ws.made.edits[id].rows(m).into_iter().find(|r| r.bone == bone).map(|r| r.times).unwrap_or_default()
    }

    /// Joint `bone` of `id` in `clip` as drawn at `at`.
    fn place(ws: &Workspace, id: &str, clip: ClipOf, bone: &str, at: f32) -> Mat4 {
        let look = rustpg_engine::defs::Appearance { model: id.into(), ..Default::default() };
        ws.assets.models.clip_pose(&ws.project.db, &look, clip, at).unwrap().joints.into_iter().find(|j| j.name == bone).unwrap().place
    }

    #[test]
    fn turns_are_said_as_degrees_and_back() {
        for v in [[0.0, 0.0, 0.0], [90.0, 0.0, 0.0], [0.0, 120.0, 0.0], [-30.0, 45.0, 170.0], [10.0, -80.0, 5.0]] {
            let d = degrees(turn(v));
            assert!(d.iter().zip(v).all(|(a, b)| (a - b).abs() < 0.05), "{v:?} came back as {d:?}");
        }
    }

    /// A clip from nothing to an animation: keys set, moved and removed, its length and speed, saved into the model's own
    /// file, mapped, undone and redone, opened again and deleted.
    #[test]
    fn a_clip_is_made_saved_mapped_undone_and_deleted() {
        let (mut ws, dir) = bones("made");
        let file = dir.join("models/model_two_bones_made.glb");
        assert!(ws.clip_key("bones", "Upper", 0.0).unwrap_err().contains("no clip is being edited"));
        assert!(ws.clip_new("bones", " ").unwrap_err().contains("name the clip"));
        assert!(ws.clip_new("bones", "bend").unwrap_err().contains("already"));
        ws.clip_new("bones", "wave").unwrap();
        assert!(ws.clips_unsaved() && !ws.is_dirty() && !file.exists());
        assert_eq!((times(&ws, "bones", "Root"), times(&ws, "bones", "Upper")), (vec![0.0], vec![0.0]));
        // Turned: shown there, a part of the clip once it is keyed. The moment is the nearest frame (12 a second).
        ws.clip_turn("bones", "Upper", [0.0, 0.0, 60.0], 0.51).unwrap();
        let now = ws.clip_bone("bones", "Upper", 0.5).unwrap();
        assert_eq!((now.turned, now.moved, now.key, now.draft), ([0.0, 0.0, 60.0], [0.0; 3], false, true));
        assert_eq!(times(&ws, "bones", "Upper"), [0.0]);
        assert_eq!(ws.clip_bone("bones", "Upper", 0.25).unwrap().turned, [0.0; 3], "only at its moment");
        ws.clip_key("bones", "Upper", 0.51).unwrap();
        assert_eq!(times(&ws, "bones", "Upper"), [0.0, 0.5]);
        // (On the way between the keys as the game goes.)
        let half = ws.clip_bone("bones", "Upper", 0.25).unwrap();
        assert!((half.turned[2] - 30.0).abs() < 0.05 && !half.key && !half.draft, "{half:?}");
        // The root moves too, up by a quarter of the height. One posed there is keyed with it.
        ws.clip_move("bones", "Root", [0.0, 0.25, 0.0], 0.5).unwrap();
        ws.clip_turn("bones", "Upper", [0.0, 0.0, 90.0], 0.5).unwrap();
        assert_eq!(ws.clip_key("bones", "Root", 0.5).unwrap(), "a key of Root at 0.50 s, and of Upper");
        assert_eq!(ws.clip_bone("bones", "Root", 0.5).unwrap().moved, [0.0, 0.25, 0.0]);
        assert_eq!(ws.clip_bone("bones", "Upper", 0.5).unwrap().turned, [0.0, 0.0, 90.0]);
        let shown = ws.clip_shown("bones", 0.5).unwrap();
        let up = |c: ClipOf, t: f32| place(&ws, "bones", c, "Root", t).w_axis.y;
        assert!((up(ClipOf::Given(&shown), 0.5) - up(ClipOf::Rest, 0.0) - 0.5).abs() < 1e-3, "the model is 2 units tall");
        // Moved along its row, to a frame; not onto another key.
        ws.clip_move_key("bones", "Upper", 0.5, 0.76).unwrap();
        assert_eq!(times(&ws, "bones", "Upper"), [0.0, 0.75]);
        assert!(ws.clip_move_key("bones", "Upper", 0.75, 0.0).unwrap_err().contains("already"));
        assert!(ws.clip_move_key("bones", "Upper", 0.5, 0.6).unwrap_err().contains("no key"));
        assert!(ws.clip_unkey("bones", "Upper", 0.5).is_err());
        ws.clip_unkey("bones", "Root", 0.5).unwrap();
        assert_eq!(times(&ws, "bones", "Root"), [0.0]);
        // Never shorter than to the last key; the speed.
        assert!(ws.clip_length("bones", 0.5).unwrap_err().contains("last key is at 0.75"));
        ws.clip_length("bones", 1.5).unwrap();
        ws.clip_fps("bones", 24.0).unwrap();
        assert!(ws.clip_fps("bones", 0.0).is_err() && ws.clip_length("bones", f32::NAN).is_err());
        // Unsaved: no other is begun, no animation plays it.
        assert!(ws.clip_copy("bones", "bend", "other").unwrap_err().contains("save or discard"));
        assert!(ws.clip_plays("bones", "idle").unwrap_err().contains("save wave first"));
        // Saved: the file beside the model, listed; read back as it was, its length too.
        let made = ws.made.edits["bones"].clip.clone();
        ws.clip_save("bones").unwrap();
        assert!(!ws.clips_unsaved() && !ws.is_dirty() && file.is_file());
        assert_eq!(ws.made_clips("bones"), ["wave"]);
        let disk = rustpg_engine::project::Project::load(&dir).unwrap();
        assert_eq!(disk.db.model("bones").unwrap().clip_files, ["models/model_two_bones_made.glb"]);
        let back = Workspace::clip_from(ws.assets.models.model("bones").unwrap(), "wave").unwrap();
        assert!(alike(&back, &made), "{back:?}\nis not\n{made:?}");
        for at in [0.0, 0.3, 0.75, 1.4] {
            let (a, b) = (place(&ws, "bones", ClipOf::Given(&made), "Upper", at), place(&ws, "bones", ClipOf::Named("wave"), "Upper", at));
            assert!(a.abs_diff_eq(b, 1e-3), "drawn from its file as in the editor at {at}");
        }
        // Mapped with its speed: a step that is not saved by itself, its own also right after the save.
        ws.clip_plays("bones", "Idle").unwrap();
        ws.history_frame(None);
        let steps = ws.timeline.done.len() - 1;
        assert_eq!(ws.clip_played_by("bones", "wave"), ["idle"]);
        assert_eq!((ws.project.db.model("bones").unwrap().clip_of("idle").unwrap().fps, ws.is_dirty()), (24.0, true));
        assert!(ws.clip_delete("bones", "wave").unwrap_err().contains("played by idle"));
        // Undone: the mapping, then the save with its file; redone.
        ws.undo().unwrap();
        assert_eq!(ws.project.db.model("bones").unwrap().clip_of("idle").unwrap().clip, "bend");
        assert!(ws.timeline.done.len() == steps && file.is_file());
        ws.undo().unwrap();
        assert!(!file.exists() && ws.made_clips("bones").is_empty() && ws.project.db.model("bones").unwrap().clip_files.is_empty());
        assert!(ws.assets.models.model("bones").unwrap().clip("wave").is_none() && ws.made.edits.is_empty());
        ws.redo().unwrap();
        assert!(file.is_file() && ws.assets.models.model("bones").unwrap().clip("wave").is_some());
        // Opened again: its speed is read from its keys, the length kept; saved again it is replaced, undo has the one before.
        ws.clip_open("bones", "wave").unwrap();
        assert_eq!((times(&ws, "bones", "Upper"), ws.made.edits["bones"].clip.duration, ws.made.edits["bones"].fps), (vec![0.0, 0.75], 1.5, 12.0));
        assert!(!ws.clips_unsaved());
        ws.clip_turn("bones", "Upper", [45.0, 0.0, 0.0], 1.0).unwrap();
        ws.clip_key("bones", "Upper", 1.0).unwrap();
        assert!(ws.clips_unsaved());
        assert_eq!(ws.save_clips().0, 1);
        assert_eq!(ws.assets.models.model("bones").unwrap().clip("wave").unwrap().tracks.iter().map(|t| t.times.len()).max(), Some(3));
        ws.undo().unwrap();
        assert_eq!(times(&ws, "bones", "Upper"), [0.0, 0.75], "the edited clip follows its file");
        // Any other clip is only copied; the copy changes nothing of it. A second clip goes into the same file.
        assert!(ws.clip_open("bones", "bend").unwrap_err().contains("edit a copy"));
        ws.clip_copy("bones", "bend", "bow").unwrap();
        ws.clip_unkey("bones", "Upper", 0.0).unwrap();
        ws.clip_save("bones").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.made_clips("bones"), ["wave", "bow"]);
        assert_eq!(ws.assets.models.model("bones").unwrap().clip("bend").unwrap().tracks.len(), 2);
        // Deleted: the last one takes the file with it, undo brings it back.
        ws.clip_delete("bones", "wave").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.made_clips("bones"), ["bow"]);
        ws.clip_delete("bones", "bow").unwrap();
        ws.history_frame(None);
        assert!(!file.exists() && ws.project.db.model("bones").unwrap().clip_files.is_empty() && ws.made.edits.is_empty());
        ws.undo().unwrap();
        assert_eq!(ws.made_clips("bones"), ["bow"]);
        // Discarded: a new one is gone, nothing written.
        ws.clip_new("bones", "nothing").unwrap();
        assert!(ws.clip_discard("bones").unwrap().contains("dropped"));
        assert!(!ws.clips_unsaved() && ws.made_clips("bones") == ["bow"]);
        // Another model's id: the clip being made goes with it.
        ws.clip_new("bones", "later").unwrap();
        ws.try_rename_id(rustpg_engine::refactor::RefKind::Model, "bones", "skeleton").unwrap();
        assert!(ws.made.edits.contains_key("skeleton") && ws.clips_unsaved());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The hero: a new clip starts as he stands; an arm turned about the view goes round in the picture; what the editor shows is
    /// what the file gives and what the animation plays once it is mapped, the hips turned too: nothing turns it back.
    #[test]
    fn the_heros_clip_is_shown_as_the_game_will_draw_it() {
        let (mut ws, dir) = hero("hero");
        ws.clip_new("hero", "salute").unwrap();
        let new = ws.clip_shown("hero", 0.0).unwrap();
        let idle = ws.assets.models.model("hero").unwrap().clip("Idle_3").unwrap().clone();
        let m = ws.assets.models.model("hero").unwrap();
        // (As it is shown: the idle clip's own turn to the front is in the new clip's keys.)
        let turned = ws.clip_turned("hero", "Idle_3");
        let (a, b) = (m.pose(Some(&new), 0.0), m.pose(Some(&idle), 0.0));
        for &j in &m.joints {
            assert!(a[j].abs_diff_eq(Mat4::from_rotation_y(turned) * b[j], 1e-3), "{}", m.nodes[j].name);
        }
        // The upper arm by 40 degrees about its own X: the elbow goes round the shoulder so, seen from anywhere.
        let from = |ws: &Workspace| {
            let c = ws.clip_shown("hero", 0.5).unwrap();
            place(ws, "hero", ClipOf::Given(&c), "LeftForeArm", 0.5).w_axis.truncate() - place(ws, "hero", ClipOf::Given(&c), "LeftArm", 0.5).w_axis.truncate()
        };
        let was = from(&ws);
        let grip = ws.clip_grip("hero", "LeftArm", Axes::Local, 0.5).unwrap();
        ws.clip_gimbal("hero", &grip, Handle { act: Act::Turn, axis: 0 }, 40.0).unwrap();
        let want = Quat::from_axis_angle(grip.toward[0], 40f32.to_radians()) * was;
        assert!((from(&ws) - want).length() < 0.01 * want.length(), "{:?} is not {want:?}", from(&ws));
        ws.clip_key("hero", "LeftArm", 0.5).unwrap();
        ws.clip_turn("hero", "Hips", [0.0, 30.0, 0.0], 0.75).unwrap();
        ws.clip_key("hero", "Hips", 0.75).unwrap();
        let made = ws.clip_shown("hero", 0.0).unwrap();
        ws.clip_save("hero").unwrap();
        for at in [0.0, 0.4, 0.75, 1.0] {
            for bone in ["Hips", "LeftHand", "RightFoot", "Head"] {
                let (a, b) = (place(&ws, "hero", ClipOf::Given(&made), bone, at), place(&ws, "hero", ws.clip_of("hero", "salute"), bone, at));
                assert!(a.abs_diff_eq(b, 1e-3), "{bone} at {at}: {a:?} is not {b:?}");
            }
        }
        // Mapped it is played as it was made; unticked the game turns the whole clip to face the front, as it does with bought ones.
        let hips = |at: f32| place(&ws, "hero", ClipOf::Named("salute"), "Hips", at).to_scale_rotation_translation().1;
        let turned = hips(0.0).angle_between(hips(0.75)).to_degrees();
        assert!((turned - 30.0).abs() < 1.0, "{turned}");
        ws.clip_plays("hero", "wave").unwrap();
        assert!(ws.project.db.model("hero").unwrap().clip_of("wave").unwrap().as_made && ws.clip_turned_in_game("hero").is_none());
        ws.history_frame(None);
        ws.model_as_made("hero", "wave", false).unwrap();
        let (anims, by) = ws.clip_turned_in_game("hero").unwrap();
        println!("[clipedit] a clip whose hips turn by 30 degrees would be turned back by {by:.1}");
        assert!(anims == ["wave"] && (1.0..40.0).contains(&by.abs()), "{anims:?} {by}");
        // Chosen once more the switch stays as the creator left it; undo ticks it again.
        ws.model_play("hero", "wave", Some("salute")).unwrap();
        assert!(!ws.project.db.model("hero").unwrap().clip_of("wave").unwrap().as_made);
        ws.history_frame(None);
        ws.undo().unwrap();
        assert!(ws.project.db.model("hero").unwrap().clip_of("wave").unwrap().as_made && ws.model_as_made("hero", "sit", true).is_err());
        // One of the bought clips in its place: turned to the front, as ever.
        ws.model_play("hero", "wave", Some("Idle_3")).unwrap();
        assert!(!ws.project.db.model("hero").unwrap().clip_of("wave").unwrap().as_made);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Lying on his side the hero has no front of his own to tell: a few degrees of the hips would turn the whole clip far. Kept as made
    /// he lies the same at 80 and at 95 degrees, in the editor, by its name and as the animation.
    #[test]
    fn a_figure_on_its_side_stays_as_it_was_laid() {
        let (mut ws, dir) = hero("side");
        let heads: Vec<(Vec3, f32)> = [("lie80", 80.0), ("lie95", 95.0)]
            .into_iter()
            .map(|(name, z)| {
                ws.clip_new("hero", name).unwrap();
                ws.clip_turn("hero", "Hips", [0.0, 0.0, z], 0.0).unwrap();
                ws.clip_key("hero", "Hips", 0.0).unwrap();
                ws.clip_save("hero").unwrap();
                ws.clip_plays("hero", "sleep").unwrap();
                ws.history_frame(None);
                let along = |ws: &Workspace, clip: ClipOf| (place(ws, "hero", clip, "Head", 0.0).w_axis - place(ws, "hero", clip, "Hips", 0.0).w_axis).truncate().normalize();
                let (seen, played) = (along(&ws, ClipOf::Given(&ws.clip_shown("hero", 0.0).unwrap())), along(&ws, ClipOf::Named(name)));
                assert!((seen - played).length() < 1e-3, "{name}: {seen} in the editor, {played} in the game");
                ws.model_as_made("hero", "sleep", false).unwrap();
                let by = ws.clip_turned_in_game("hero").unwrap().1;
                assert!((along(&ws, ClipOf::Named(name)) - seen).length() > 0.1, "{name}: turned by {by} once it isn't kept");
                ws.model_as_made("hero", "sleep", true).unwrap();
                (seen, by)
            })
            .collect();
        let apart = |a: f32, b: f32| ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
        println!("[clipedit] on its side: {heads:?}");
        assert!(apart(heads[0].1, heads[1].1) > 40.0, "the turns the game would give");
        assert!((heads[0].0 - heads[1].0).length() < 0.3 && heads[0].0.z.abs() < 0.2 && heads[1].0.z.abs() < 0.2, "the head to the side both times");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy of a clip the game turns looks as its original did, though nothing turns it any more: the turn is in its own keys.
    #[test]
    fn a_copy_looks_as_its_original() {
        let (mut ws, dir) = hero("copy");
        let names: Vec<String> = m_of(&ws, "hero").clips.iter().map(|c| c.name.clone()).collect();
        let most = names.into_iter().max_by(|a, b| ws.clip_turned("hero", a).abs().total_cmp(&ws.clip_turned("hero", b).abs())).unwrap();
        assert!(ws.clip_turned("hero", &most).to_degrees().abs() > 5.0);
        ws.clip_copy("hero", &most, "mine").unwrap();
        // (Turned about its hips, which keep their place; the game turns the original about the middle between its feet, a few centimetres off.)
        let from_hips = |clip: ClipOf, bone: &str, at: f32| Mat4::from_translation(-place(&ws, "hero", clip, "Hips", at).w_axis.truncate()) * place(&ws, "hero", clip, bone, at);
        for at in [0.0, 0.31, 0.6] {
            let c = ws.clip_shown("hero", at).unwrap();
            for bone in ["Hips", "LeftHand", "RightFoot", "Head"] {
                let (a, b) = (from_hips(ClipOf::Given(&c), bone, at), from_hips(ClipOf::Named(&most), bone, at));
                assert!(a.abs_diff_eq(b, 5e-3), "{bone} at {at}: {a:?} is not {b:?}");
            }
            let off = place(&ws, "hero", ClipOf::Given(&c), "Hips", at).w_axis - place(&ws, "hero", ClipOf::Named(&most), "Hips", at).w_axis;
            assert!(off.length() < 0.04 && off.y.abs() < 1e-3, "{off}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    pub(crate) fn wolf(tag: &str) -> (Workspace, PathBuf) {
        scratch(tag, "wolf", &["assets/starter_library/models/wolf.glb", "assets/starter_library/models/wolf_clips.glb"], "wolf_stand")
    }

    /// The joints of `id`'s edited clip at `at` as the view shows them, by name; `mirror`: seen in a mirror, left and right renamed.
    fn joints(ws: &Workspace, id: &str, at: f32, mirror: bool) -> BTreeMap<String, Vec3> {
        let c = ws.clip_shown(id, at).unwrap();
        let look = rustpg_engine::defs::Appearance { model: id.into(), ..Default::default() };
        let all: Vec<(String, Vec3)> = ws.assets.models.clip_pose(&ws.project.db, &look, ClipOf::Given(&c), at).unwrap().joints.iter().map(|j| (j.name.clone(), j.at())).collect();
        let partner = |n: &str| all.iter().find_map(|(o, _)| if crate::modelcheck::right_of(n).as_deref() == Some(o) || crate::modelcheck::right_of(o).as_deref() == Some(n) { Some(o.clone()) } else { None });
        all.iter().map(|(n, p)| if mirror { (partner(n).unwrap_or(n.clone()), Vec3::new(-p.x, p.y, p.z)) } else { (n.clone(), *p) }).collect()
    }

    fn farthest(a: &BTreeMap<String, Vec3>, b: &BTreeMap<String, Vec3>) -> (String, f32) {
        assert_eq!(a.len(), b.len());
        // (The mark on the hero's crown stands askew at rest, 2 cm to one side; nothing of the mesh hangs on it.)
        a.iter().filter(|(n, _)| *n != "head_end").map(|(n, p)| (n.clone(), (*p - b[n]).length())).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }

    /// A limb of one side raised, the pose pasted mirrored later: every joint is where its partner was, in a mirror; mirrored again
    /// it is the first pose. On the kit's figure and on the wolf's own skeleton, whose bones' axes are no mirror images.
    #[test]
    fn a_pose_pasted_mirrored_changes_the_sides() {
        for (which, bone, turned, within) in [("hero", "RightArm", [0.0, 0.0, -110.0], 0.02), ("wolf", "frontUpr.R", [-50.0, 10.0, 0.0], 0.02)] {
            let (mut ws, dir) = if which == "hero" { hero("mirror") } else { wolf("mirror-wolf") };
            ws.clip_new(which, "lift").unwrap();
            let rest = joints(&ws, which, 0.25, false);
            ws.clip_turn(which, bone, turned, 0.25).unwrap();
            ws.clip_key(which, bone, 0.25).unwrap();
            ws.clip_copy_pose(which, Some("lift"), 0.25).unwrap();
            // (Pasted where it is: every bone has a key there, and stays so whatever comes after.)
            ws.clip_paste(which, false, 0.25).unwrap();
            let said = ws.clip_paste(which, true, 0.75).unwrap();
            assert!(said.starts_with("The pose of lift at 0.25 s pasted mirrored at 0.75 s"), "{said}");
            let height = ws.clip_height(which, ws.assets.models.model(which).unwrap());
            assert!(farthest(&rest, &joints(&ws, which, 0.25, false)).1 > 0.1 * height, "{which}: the limb is raised");
            let (joint, off) = farthest(&joints(&ws, which, 0.25, true), &joints(&ws, which, 0.75, false));
            println!("[clipedit] {which}: mirrored, {joint} is off by {:.4} of the height", off / height);
            assert!(off < within * height, "{which}: {joint} is {} of the height away from its mirror place", off / height);
            // Mirrored again: the first pose; pasted as it is: the same one.
            ws.clip_copy_pose(which, Some("lift"), 0.75).unwrap();
            ws.clip_paste(which, true, 1.0).unwrap();
            ws.clip_paste(which, false, 0.5).unwrap();
            // (The end of a clip shows its start: asked for just before it.)
            let m = ws.assets.models.model(which).unwrap();
            let clip = ws.made.edits[which].clip.clone();
            for n in in_order(m) {
                for (a, b) in [(0.25, 1.0), (0.75, 0.5)] {
                    let ((ta, ra), (tb, rb)) = (local(m, &clip, n, a), local(m, &clip, n, b));
                    assert!(ra.dot(rb).abs() > 0.99999 && (!can_move(m, n) || (ta - tb).length() < 1e-4 * height), "{which}: {} at {b}", m.nodes[n].name);
                }
            }
            // The whole clip mirrored shows every moment in a mirror, and twice it is as it was.
            let was: Vec<_> = [0.0, 0.25, 0.4].iter().map(|t| joints(&ws, which, *t, true)).collect();
            ws.clip_mirror(which).unwrap();
            for (t, was) in [0.0, 0.25, 0.4].into_iter().zip(&was) {
                let (joint, off) = farthest(was, &joints(&ws, which, t, false));
                assert!(off < within * height, "{which} at {t}: {joint} is {off} away");
            }
            ws.clip_mirror(which).unwrap();
            let again = &ws.made.edits[which].clip;
            for n in in_order(m_of(&ws, which)) {
                for t in [0.0, 0.25, 0.6] {
                    assert!(local(m_of(&ws, which), &clip, n, t).1.dot(local(m_of(&ws, which), again, n, t).1).abs() > 0.99999);
                }
            }
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn m_of<'a>(ws: &'a Workspace, id: &str) -> &'a Model {
        ws.assets.models.model(id).unwrap()
    }

    /// A pose out of a clip that came with the model is shown in the new one as it was in its own, the turn the game gives that one in it;
    /// the hips' place comes with it. Of another model there is none to paste.
    #[test]
    fn a_pose_is_taken_out_of_a_bought_clip() {
        let (mut ws, dir) = hero("take");
        assert!(ws.clip_copy_pose("hero", Some("nothing"), 0.0).is_err());
        ws.clip_new("hero", "stance").unwrap();
        assert!(ws.clip_paste("hero", false, 0.0).unwrap_err().contains("no pose is copied"));
        let m = m_of(&ws, "hero");
        let turned: Vec<(String, f32)> = m.clips.iter().map(|c| (c.name.clone(), m.facing_of(Some(c)).unwrap_or(0.0).to_degrees())).collect();
        let most = turned.iter().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().clone();
        println!("[clipedit] the hero's clips face {turned:?}");
        ws.clip_copy_pose("hero", Some(&most.0), 0.2).unwrap();
        ws.clip_paste("hero", false, 0.0).unwrap();
        let e = &ws.made.edits["hero"];
        let (m, clip) = (m_of(&ws, "hero"), &e.clip);
        let src = m.clip(&most.0).unwrap();
        let back = |f: f32| Quat::from_rotation_y(-f);
        for bone in ["Hips", "LeftHand", "RightFoot", "Head"] {
            let n = m.nodes.iter().position(|x| x.name == bone).unwrap();
            let q = |c: &Clip, at: f32| m.pose(Some(c), at)[n].to_scale_rotation_translation().1;
            let (a, b) = (back(m.facing_of(Some(src)).unwrap()) * q(src, 0.2), q(clip, 0.0));
            assert!(a.angle_between(b).to_degrees() < 0.5, "{bone} of {}: {}", most.0, a.angle_between(b).to_degrees());
        }
        let hips = in_order(m)[0];
        let up = |c: &Clip, at: f32| frame_of(m, hips).transform_vector3(local(m, c, hips, at).0).y;
        assert!((up(src, 0.2) - up(clip, 0.0)).abs() < 1e-3);
        // At rest, too.
        assert!(ws.clip_copy_pose("hero", None, 0.0).unwrap().ends_with("at rest"));
        ws.clip_paste("hero", false, 0.5).unwrap();
        assert!(ws.clip_bone("hero", "LeftArm", 0.5).unwrap().turned.iter().all(|v| v.abs() < 0.1));
        ws.made.pose.as_mut().unwrap().model = "other".into();
        assert!(ws.clip_paste("hero", false, 0.5).unwrap_err().contains("one of other"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Single changes are taken back and done again inside the clip, a drag as one; the project's history has none of them.
    #[test]
    fn changes_of_a_clip_are_undone_one_by_one() {
        let (mut ws, dir) = bones("steps");
        ws.clip_new("bones", "wave").unwrap();
        let steps = |ws: &Workspace| ws.made.edits["bones"].steps();
        assert!(ws.clip_step("bones", false).unwrap_err().contains("nothing to undo"));
        // Dragged on and on: one step; let go of and dragged again: another.
        for v in [10.0, 20.0, 30.0] {
            ws.clip_turn("bones", "Upper", [0.0, 0.0, v], 0.5).unwrap();
        }
        ws.clip_rest("bones");
        ws.clip_turn("bones", "Upper", [0.0, 0.0, 60.0], 0.5).unwrap();
        ws.clip_key("bones", "Upper", 0.5).unwrap();
        assert_eq!(steps(&ws), (3, 0));
        assert_eq!(ws.clip_step("bones", false).unwrap(), "Undone in wave: the key of Upper at 0.50 s");
        let now = ws.clip_bone("bones", "Upper", 0.5).unwrap();
        assert!(!now.key && now.draft && now.turned == [0.0, 0.0, 60.0], "posed as before the key: {now:?}");
        ws.clip_step("bones", false).unwrap();
        assert_eq!(ws.clip_bone("bones", "Upper", 0.5).unwrap().turned, [0.0, 0.0, 30.0]);
        ws.clip_step("bones", false).unwrap();
        assert!(!ws.clip_bone("bones", "Upper", 0.5).unwrap().draft);
        for _ in 0..3 {
            ws.clip_step("bones", true).unwrap();
        }
        assert!(ws.clip_step("bones", true).is_err() && steps(&ws) == (3, 0) && times(&ws, "bones", "Upper") == [0.0, 0.5]);
        // Refused: no step. Moved, removed, longer, faster: a step each.
        assert!(ws.clip_unkey("bones", "Upper", 0.25).is_err() && ws.clip_length("bones", 0.1).is_err());
        assert_eq!(steps(&ws), (3, 0));
        ws.clip_move_key("bones", "Upper", 0.5, 0.75).unwrap();
        ws.clip_unkey("bones", "Upper", 0.75).unwrap();
        ws.clip_length("bones", 2.0).unwrap();
        ws.clip_fps("bones", 24.0).unwrap();
        assert_eq!(steps(&ws), (7, 0));
        for _ in 0..3 {
            ws.clip_step("bones", false).unwrap();
        }
        let e = &ws.made.edits["bones"];
        assert_eq!((times(&ws, "bones", "Upper"), e.clip.duration, e.fps, e.steps()), (vec![0.0, 0.75], 1.0, 12.0, (4, 3)));
        // Something new: what was undone can't be done again.
        ws.clip_unkey("bones", "Root", 0.0).unwrap();
        assert_eq!(steps(&ws), (5, 0));
        // Several as one; refused, none.
        ws.clip_at_once("bones", "two keys", |ws| {
            ws.clip_key("bones", "Root", 0.25)?;
            ws.clip_key("bones", "Upper", 0.25)
        })
        .unwrap();
        assert_eq!(steps(&ws), (6, 0));
        let refused = ws.clip_at_once("bones", "no", |ws| {
            ws.clip_key("bones", "Root", 0.5)?;
            ws.clip_key("bones", "Nobody", 0.5)
        });
        assert!(refused.is_err() && steps(&ws) == (6, 0) && times(&ws, "bones", "Root") == [0.25]);
        // Saved: the steps stay, the clip is unsaved again one step back. The project's history has only the save.
        assert!(ws.timeline.done.is_empty());
        ws.clip_save("bones").unwrap();
        ws.clip_step("bones", false).unwrap();
        assert!(ws.clips_unsaved());
        ws.clip_step("bones", true).unwrap();
        assert!(!ws.clips_unsaved());
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Hands, feet and paws brought to a place: what is shown is there, also when the hips are turned far; the elbow and the knee
    /// keep their side over a long drag, which is one step; a foot and a paw stay level; one key keeps the limb.
    #[test]
    fn a_limb_follows_its_end() {
        for (which, ends) in [("hero", ["LeftHand", "RightHand", "LeftFoot", "RightFoot"]), ("wolf", ["frontFoot.L", "frontHorselink.R", "rearFoot.L", "rearFoot.R"])] {
            let (mut ws, dir) = if which == "hero" { hero("reach") } else { wolf("reach-wolf") };
            ws.clip_new(which, "reach").unwrap();
            if which == "hero" {
                ws.clip_turn("hero", "Hips", [0.0, 50.0, 0.0], 0.25).unwrap();
                ws.clip_key("hero", "Hips", 0.25).unwrap();
            }
            let height = ws.clip_height(which, m_of(&ws, which));
            let shown = |ws: &Workspace, bone: &str| place(ws, which, ClipOf::Given(&ws.clip_shown(which, 0.5).unwrap()), bone, 0.5);
            for end in ends {
                assert!(ws.clip_ends_limb(which, end));
                let limb = limb_of(m_of(&ws, which), Workspace::bone_of(m_of(&ws, which), end).unwrap()).unwrap();
                let [upper, lower, knuckle] = [limb.upper, limb.lower, limb.knuckle].map(|n| m_of(&ws, which).nodes[n].name.clone());
                let (was, steps) = (shown(&ws, end), ws.made.edits[which].steps().0);
                let from = was.w_axis.truncate();
                // To the front and up in a hundred places, as a drag goes.
                let mut axis: Option<Vec3> = None;
                let by = Vec3::new(0.0, 0.14, 0.12) * height;
                for k in 1..=100 {
                    let to = from + by * (k as f32 / 100.0);
                    let short = ws.clip_drag(which, end, to, 0.5).unwrap();
                    let at = shown(&ws, end).w_axis.truncate();
                    assert!(short > 1e-3 * height || (at - to).length() < 2e-3 * height, "{end} at {k}: {at} is not {to}");
                    assert!(((at - to).length() - short).abs() < 3e-3 * height, "{end} says how far short it is");
                    let [a, b, c] = [&upper, &lower, &knuckle].map(|n| shown(&ws, n).w_axis.truncate());
                    if let Some(now) = limbs::hinge([a, b, c]) {
                        assert!(axis.is_none_or(|x| x.dot(now) > 0.9), "{end} at {k}: the bend changed its side");
                        axis = Some(now);
                    }
                }
                assert!((shown(&ws, end).w_axis.truncate() - from - by).length() < 3e-3 * height, "{end} got there");
                let tilt = was.to_scale_rotation_translation().1.angle_between(shown(&ws, end).to_scale_rotation_translation().1).to_degrees();
                assert!(if limb.level { tilt < 0.5 } else { tilt > 5.0 }, "{end} is tilted by {tilt}");
                // To and fro it is as it was.
                for k in (0..100).rev() {
                    ws.clip_drag(which, end, from + by * (k as f32 / 100.0), 0.5).unwrap();
                }
                assert!(shown(&ws, &lower).abs_diff_eq(place(&ws, which, ClipOf::Given(&ws.made.edits[which].clip), &lower, 0.5), 3e-3), "{end} back where it began");
                assert_eq!(ws.made.edits[which].steps().0, steps + 1, "a drag is one step");
                // Far away: stretched towards it.
                ws.clip_rest(which);
                let said = ws.clip_reach(which, end, [0.3, 0.9, 3.0], 0.5).unwrap();
                assert!(said.starts_with(&format!("{end} can't reach 0.3 0.9 3: it is at ")), "{said}");
                let [a, b, c] = [&upper, &lower, &knuckle].map(|n| shown(&ws, n).w_axis.truncate());
                assert!((b - a).angle_between(c - b).to_degrees() < 1.0 && (c - a).normalize().z > 0.85, "{end}: {a} {b} {c}");
                // In numbers; one key for the limb.
                let v = ((from + by) / height).to_array();
                ws.clip_reach(which, end, v, 0.5).unwrap();
                let now = ws.clip_bone(which, end, 0.5).unwrap().place.unwrap();
                assert!(now.iter().zip(v).all(|(a, b)| (a - b).abs() < 3e-3), "{end}: {now:?} is not {v:?}");
                ws.clip_key(which, end, 0.5).unwrap();
                assert!(times(&ws, which, &upper).contains(&0.5) && times(&ws, which, &lower).contains(&0.5) && ws.made.edits[which].not_keyed(m_of(&ws, which)).is_none());
                assert!((shown(&ws, end).w_axis.truncate() - from - by).length() < 3e-3 * height);
            }
            for bone in if which == "hero" { ["Head", "LeftForeArm", "LeftToeBase"] } else { ["head", "frontToe.L", "ear.L"] } {
                assert!(!ws.clip_ends_limb(which, bone) && ws.clip_bone(which, bone, 0.5).unwrap().place.is_none());
                assert!(ws.clip_reach(which, bone, [0.0; 3], 0.5).unwrap_err().contains("no end of a limb"));
            }
            assert!(ws.clip_reach(which, ends[0], [f32::NAN, 0.0, 0.0], 0.5).is_err());
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// What is posed at one moment changes every key alike: the pose between the keys too, no key more, one step. A hand brought elsewhere
    /// is as far from where it was at every key. A pose goes on from the one before with `clip_by`, and the numbers read are those set.
    #[test]
    fn a_pose_is_given_to_every_key() {
        let (mut ws, dir) = hero("whole");
        ws.clip_copy("hero", "Walking", "stroll").unwrap();
        let keys = |ws: &Workspace| ws.made.edits["hero"].clip.tracks.iter().map(|t| (t.node, t.times.len())).collect::<Vec<_>>();
        let (had, secs) = (keys(&ws), ws.made.edits["hero"].clip.duration);
        let moments: Vec<f32> = (0..8).map(|k| k as f32 * secs / 8.0).collect();
        let read = |ws: &Workspace, bone: &str, at: f32| {
            let m = m_of(ws, "hero");
            let node = Workspace::bone_of(m, bone).unwrap();
            local(m, &ws.made.edits["hero"].clip, node, at)
        };
        assert!(ws.clip_key_all("hero", "Head", 0.0).unwrap_err().contains("nothing is posed"));
        // Turned on by 20 degrees at one moment.
        let was: Vec<Quat> = moments.iter().map(|t| read(&ws, "Head", *t).1).collect();
        ws.clip_by("hero", "Head", Numbers::Turn, [0.0, 20.0, 0.0], 0.3).unwrap();
        let said = ws.clip_key_all("hero", "Head", 0.3).unwrap();
        assert!(said.starts_with("Head changed through the whole clip, at up to "), "{said}");
        for (t, was) in moments.iter().zip(&was) {
            let by = was.inverse() * read(&ws, "Head", *t).1;
            assert!(by.angle_between(turn([0.0, 20.0, 0.0])) < 0.01, "at {t}: {by}");
        }
        assert!(keys(&ws) == had && ws.made.edits["hero"].draft_at(0.3).is_empty());
        assert_eq!(ws.made.edits["hero"].steps().0, 2, "the pose, and what it was given to");
        ws.clip_step("hero", false).unwrap();
        ws.clip_step("hero", false).unwrap();
        assert!(moments.iter().zip(&was).all(|(t, was)| was.angle_between(read(&ws, "Head", *t).1) < 1e-3));
        // The hips lowered, a hand lifted.
        let up = |ws: &Workspace, bone: &str, t: f32| ws.clip_bone("hero", bone, t).unwrap();
        let hips: Vec<f32> = moments.iter().map(|t| up(&ws, "Hips", *t).moved[1]).collect();
        ws.clip_by("hero", "Hips", Numbers::Move, [0.0, -0.05, 0.0], 0.3).unwrap();
        ws.clip_key_all("hero", "Hips", 0.3).unwrap();
        assert!(moments.iter().zip(&hips).all(|(t, y)| (up(&ws, "Hips", *t).moved[1] - y + 0.05).abs() < 1e-3));
        let frames: Vec<f32> = (0..6).map(|k| ws.made.edits["hero"].moment(k as f32 * secs / 6.0)).collect();
        let hand: Vec<[f32; 3]> = frames.iter().map(|t| up(&ws, "RightHand", *t).place.unwrap()).collect();
        ws.clip_by("hero", "RightHand", Numbers::Reach, [0.0, 0.05, 0.04], 0.3).unwrap();
        let said = ws.clip_key_all("hero", "RightHand", 0.3).unwrap();
        assert!(said.starts_with("RightHand changed through the whole clip") && keys(&ws) == had, "{said}");
        for (t, h) in frames.iter().zip(&hand) {
            let now = up(&ws, "RightHand", *t).place.unwrap();
            let off = Vec3::from(now) - Vec3::from(*h) - Vec3::new(0.0, 0.05, 0.04);
            assert!(off.length() < 0.012, "at {t}: {h:?} became {now:?}");
        }
        // Every bone in numbers: those of the bone picked, a clip that isn't edited too.
        let (name, at, all) = ws.clip_numbers("hero", None, 0.3).unwrap();
        assert_eq!((name.as_str(), all.len()), ("stroll", m_of(&ws, "hero").joints.len()));
        let find = |all: &[(String, BoneNow)], bone: &str| all.iter().find(|b| b.0 == bone).unwrap().1.clone();
        assert_eq!((find(&all, "RightHand").place, find(&all, "Head").turned), (up(&ws, "RightHand", at).place, up(&ws, "Head", at).turned));
        let (_, _, walk) = ws.clip_numbers("hero", Some("Walking"), 0.0).unwrap();
        assert!((Vec3::from(find(&walk, "RightHand").place.unwrap()) - Vec3::from(hand[0])).length() < 0.06 && ws.clip_numbers("hero", Some("Flying"), 0.0).is_err());
        assert!(ws.clip_by("hero", "Head", Numbers::Reach, [0.0; 3], 0.3).unwrap_err().contains("no end of a limb"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The gimbal: a turn about one of the bone's own axes leaves that axis as it points and is one number of the three from rest; the parent's axes
    /// stay where they are; a move goes along the turned axis, a hand's with its arm after it. One drag is one step, told from where it began.
    #[test]
    fn the_gimbal_turns_and_moves_along_one_axis() {
        let (mut ws, dir) = hero("gimbal");
        ws.clip_new("hero", "wave").unwrap();
        let bone = "RightForeArm";
        let grip = |ws: &Workspace, bone: &str, axes: Axes| ws.clip_grip("hero", bone, axes, 0.5).unwrap();
        let handle = |act: Act, axis: usize| Handle { act, axis };
        ws.clip_turn("hero", bone, [0.0; 3], 0.5).unwrap();
        ws.clip_key("hero", bone, 0.5).unwrap();
        for axis in 0..3 {
            let (was, steps) = (grip(&ws, bone, Axes::Local), ws.made.edits["hero"].steps().0);
            for by in [5.0, 60.0, 30.0] {
                ws.clip_gimbal("hero", &was, handle(Act::Turn, axis), by).unwrap();
            }
            let (now, mut want) = (grip(&ws, bone, Axes::Local), [0.0; 3]);
            want[axis] = 30.0;
            let turned = ws.clip_bone("hero", bone, 0.5).unwrap().turned;
            assert!(turned.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.05), "{turned:?} is not {want:?}");
            for k in 0..3 {
                let by = was.toward[k].angle_between(now.toward[k]).to_degrees();
                assert!((by - if k == axis { 0.0 } else { 30.0 }).abs() < 0.1, "axis {k} went {by} degrees round {axis}");
            }
            // (Against the clock for one who looks along the axis from its tip.)
            let (u, v) = (was.toward[(axis + 1) % 3], was.toward[(axis + 2) % 3]);
            assert!(now.toward[(axis + 1) % 3].dot(v) > 0.49 && now.toward[(axis + 1) % 3].dot(u) > 0.85);
            assert_eq!(ws.made.edits["hero"].steps().0, steps + 1, "a drag is one step");
            // On from there about the parent's axis: that one stays, as do the parent's others.
            ws.clip_rest("hero");
            let parent = grip(&ws, bone, Axes::Parent);
            ws.clip_gimbal("hero", &parent, handle(Act::Turn, 1), 25.0).unwrap();
            let after = grip(&ws, bone, Axes::Parent);
            assert!((0..3).all(|k| after.toward[k].abs_diff_eq(parent.toward[k], 1e-3)));
            let round = Quat::from_axis_angle(parent.toward[1], 25f32.to_radians());
            assert!((0..3).all(|k| grip(&ws, bone, Axes::Local).toward[k].abs_diff_eq(round * now.toward[k], 1e-3)));
            ws.clip_step("hero", false).unwrap();
            ws.clip_step("hero", false).unwrap();
            assert!(!ws.clip_bone("hero", bone, 0.5).unwrap().draft);
        }
        // Along its own Y after it was turned: the way the turned axis points.
        ws.clip_turn("hero", bone, [40.0, 0.0, 65.0], 0.5).unwrap();
        ws.clip_rest("hero");
        let was = grip(&ws, bone, Axes::Local);
        ws.clip_gimbal("hero", &was, handle(Act::Move, 1), 0.05).unwrap();
        let now = grip(&ws, bone, Axes::Local);
        assert!((now.place - was.place).abs_diff_eq(was.toward[1] * 0.05 * was.height, 1e-3 * was.height), "{} went elsewhere than along {}", now.place - was.place, was.toward[1]);
        assert!((0..3).all(|k| now.toward[k].abs_diff_eq(was.toward[k], 1e-3)), "it isn't turned by it");
        // Keyed it is there at this moment; at its other key it lies where it always did.
        ws.clip_key("hero", bone, 0.5).unwrap();
        assert!(Vec3::from(ws.clip_bone("hero", bone, 0.5).unwrap().moved).length() > 0.049 && ws.clip_bone("hero", bone, 0.0).unwrap().moved == [0.0; 3]);
        let made = ws.clip_shown("hero", 0.0).unwrap();
        ws.clip_save("hero").unwrap();
        for at in [0.0, 0.25, 0.5] {
            let (a, b) = (place(&ws, "hero", ClipOf::Given(&made), "RightHand", at), place(&ws, "hero", ws.clip_of("hero", "wave"), "RightHand", at));
            assert!(a.abs_diff_eq(b, 1e-3), "its file has the move too");
        }
        // Pasted mirrored the other elbow is moved the mirrored way; a move given to every key; each of these is one step.
        ws.clip_copy_pose("hero", Some("wave"), 0.5).unwrap();
        ws.clip_paste("hero", true, 0.75).unwrap();
        let (r, l) = (Vec3::from(ws.clip_bone("hero", bone, 0.5).unwrap().moved), Vec3::from(ws.clip_bone("hero", "LeftForeArm", 0.75).unwrap().moved));
        assert!((r * Vec3::new(-1.0, 1.0, 1.0) - l).length() < 2e-3, "{l} is not {r} mirrored");
        ws.clip_move("hero", "Head", [0.0, 0.1, 0.0], 0.5).unwrap();
        let keys = times(&ws, "hero", "Head");
        ws.clip_key_all("hero", "Head", 0.5).unwrap();
        assert!(times(&ws, "hero", "Head") == keys && [0.0, 0.3, 0.75].iter().all(|t| (ws.clip_bone("hero", "Head", *t).unwrap().moved[1] - 0.1).abs() < 1e-3));
        // A hand goes along its axis with the arm after it, to and fro; the hips say what of it the game shows.
        ws.clip_rest("hero");
        let (was, steps) = (grip(&ws, "RightHand", Axes::Local), ws.made.edits["hero"].steps().0);
        for by in [-0.02, -0.12, -0.06] {
            ws.clip_gimbal("hero", &was, handle(Act::Move, 1), by).unwrap();
        }
        let now = grip(&ws, "RightHand", Axes::Local);
        assert!((now.place - was.place).abs_diff_eq(was.toward[1] * -0.06 * was.height, 3e-3 * was.height) && ws.made.edits["hero"].steps().0 == steps + 1);
        assert_eq!(ws.clip_bone("hero", "RightHand", 0.5).unwrap().moved, [0.0; 3], "it stays on its forearm");
        let hips = grip(&ws, "Hips", Axes::Local);
        let said: Vec<bool> = (0..3).map(|k| ws.clip_gimbal("hero", &hips, handle(Act::Move, k), 0.1).unwrap().contains("over its feet")).collect();
        assert!(said.iter().filter(|s| **s).count() >= 2, "{said:?}");
        assert!(ws.clip_gimbal("hero", &hips, handle(Act::Turn, 0), f32::NAN).is_err() && ws.clip_grip("hero", "Tail", Axes::Local, 0.5).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Models drawn from one file (a ginger cat, a stout one): a clip saved on one is offered on the others too, in the same step, and
    /// is not deleted while one of them plays it. A model with a clip of that name from elsewhere keeps its own.
    #[test]
    fn a_saved_clip_is_there_for_every_model_of_the_file() {
        use rustpg_engine::defs::{BoneScale, ModelPart, RigFit};
        const CLIPS: &str = "models/cat_clips.glb";
        const MADE: &str = "models/cat_made.glb";
        let (mut ws, dir) = scratch("shared", "cat", &["assets/starter_library/models/cat.glb", "assets/starter_library/models/cat_clips.glb"], "cat_idle");
        let cat = ws.project.db.model("cat").unwrap().clone();
        let more = |id: &str| ModelDef { id: id.into(), clip_files: Vec::new(), ..cat.clone() };
        ws.project.db.models.extend([
            ModelDef { clip_files: vec![CLIPS.into()], ..more("ginger") },
            ModelDef { bone_scales: vec![BoneScale { bone: "hips".into(), width: 1.3, depth: 1.0 }], ..more("stout") },
            ModelDef { part: Some(ModelPart { slot: "hat".into(), ..Default::default() }), clips: Vec::new(), ..more("piece") },
            ModelDef { rig: Some(RigFit { template: "cat".into(), ..Default::default() }), ..more("fitted") },
            ModelDef { file: "models/other.glb".into(), ..more("other") },
        ]);
        std::fs::copy(dir.join("models/cat.glb"), dir.join("models/other.glb")).unwrap();
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        let lists = |ws: &Workspace| ws.project.db.models.iter().filter(|m| m.clip_files.iter().any(|f| f == MADE)).map(|m| m.id.clone()).collect::<Vec<_>>();
        let steps = ws.timeline.done.len();
        // (The stout one hasn't the clip file: its name for a clip out of it would take the cat's place all the same.)
        assert!(ws.clip_new("stout", "cat_attack").unwrap_err().starts_with("cat is drawn from the same model file and has a clip cat_attack already"));
        ws.clip_new("cat", "stretch").unwrap();
        assert_eq!(ws.clip_save("cat").unwrap(), format!("Saved the clip stretch in {MADE}. In the list of ginger, stout too: the same model file"));
        ws.history_frame(None);
        assert_eq!((lists(&ws), ws.timeline.done.len()), (vec!["cat".to_string(), "ginger".into(), "stout".into()], steps + 1), "not the piece, the one on a template and the other file");
        for id in ["ginger", "stout"] {
            assert!(ws.made_clips(id) == ["stretch"] && ws.assets.models.model(id).unwrap().clip("stretch").is_some(), "{id}: read again");
            assert!(ws.clip_played_by(id, "stretch").is_empty() && ws.project.db.model(id).unwrap().clips == cat.clips, "{id}: nothing plays it by itself");
        }
        let disk = rustpg_engine::project::Project::load(&dir).unwrap();
        assert_eq!(disk.db.model("ginger").unwrap().clip_files, [CLIPS, MADE]);
        // One step back the file and all three lists are as they were, one forward they have it again.
        ws.undo().unwrap();
        assert!(lists(&ws).is_empty() && !dir.join(MADE).exists() && ws.assets.models.model("ginger").unwrap().clip("stretch").is_none());
        ws.redo().unwrap();
        assert!(lists(&ws).len() == 3 && ws.assets.models.model("ginger").unwrap().clip("stretch").is_some());
        // Played by another model, also by one that takes its clips from the cat's skeleton: it stays, and that model is named.
        ws.model_play("ginger", "wave", Some("stretch")).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.clip_delete("cat", "stretch").unwrap_err(), "stretch is played by wave of ginger: give it another clip first");
        ws.model_play("ginger", "wave", None).unwrap();
        ws.model_play("fitted", "wave", Some("stretch")).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.clip_delete("cat", "stretch").unwrap_err(), "stretch is played by wave of fitted: give it another clip first");
        ws.model_play("fitted", "wave", None).unwrap();
        ws.history_frame(None);
        // Edited on another of them it is the same clip; nobody new is said to have it.
        ws.clip_open("stout", "stretch").unwrap();
        ws.clip_length("stout", 2.0).unwrap();
        assert_eq!(ws.clip_save("stout").unwrap(), format!("Saved the clip stretch in {MADE}"));
        ws.history_frame(None);
        assert_eq!(ws.assets.models.model("cat").unwrap().clip("stretch").unwrap().duration, 2.0);
        ws.clip_delete("cat", "stretch").unwrap();
        ws.history_frame(None);
        assert!(lists(&ws).is_empty() && !dir.join(MADE).exists());
        // One that got a clip of that name in a file of its own since: it keeps that and is left out.
        ws.undo().unwrap();
        std::fs::copy(dir.join(MADE), dir.join("models/bought.glb")).unwrap();
        for d in ws.project.db.models.iter_mut().filter(|d| d.id == "ginger") {
            d.clip_files = vec![CLIPS.into(), "models/bought.glb".into()];
        }
        ws.project.db.reindex();
        ws.history_frame(None);
        ws.clip_new("cat", "yawn").unwrap();
        assert_eq!(ws.clip_save("cat").unwrap(), format!("Saved the clip yawn in {MADE}. Not in the list of ginger: it has another clip stretch"));
        assert_eq!(lists(&ws), ["cat", "stout"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Why a model can't have clips of its own is said: a piece, one with another's skeleton, one without any.
    #[test]
    fn a_model_that_cannot_have_clips_says_why() {
        let (mut ws, dir) = bones("refused");
        assert_eq!(ws.clip_refusal("bones"), None);
        assert!(ws.clip_refusal("nobody").unwrap().contains("no model"));
        ws.project.db.models[0].rig = Some(rustpg_engine::defs::RigFit { template: "rig".into(), ..ron::from_str("(template: \"rig\")").unwrap() });
        assert!(ws.clip_new("bones", "x").unwrap_err().contains("skeleton of rig"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
