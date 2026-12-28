//! Cloth that sways ([`crate::defs::ModelDef::sway`]): chains of bones a piece's file hangs from
//! a bone of the body (named `Sway…`), not posed by the clip but simulated. Each chain is a row
//! of points from its fastening (which moves with the body) through each bone's joint to its tip;
//! every step the points keep their speed, fall, are pulled back toward the shape they were built
//! in, keep their lengths, keep their distance to the chains beside them and are pushed out of the
//! body's colliders (rounded rods along its bones) and the ground. The bones then turn from where
//! the body alone would carry them ([`PoseSway::kin_bones`]) to the simulated points.
//!
//! Where it runs: a pose ([`super::model::Models::pose`]) settles its chains at rest in the pose
//! ([`settle`]: a fixed number of steps of a figure standing still), so every picture of a pose
//! (thumbnails, contact sheets, portraits) shows the cloth hanging as it would. A figure drawn into
//! the game's scene by an owner ([`owner`]: the hero, an entity) keeps its own chains from frame
//! to frame ([`live_bones`], in the world's pixels): they lag behind the figure's moves through
//! the world, its turns and its clip, at a fixed step ([`STEP`]) whatever the frame rate. A
//! figure not drawn for a while ([`FORGET`]), one that jumped (a teleport, a map change, sitting
//! down on a seat) or turned over (mirrored) starts again from the settled pose. Nothing of it is
//! saved.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gfx::math::{Mat4, Quat, Vec3};

use crate::defs::Sway;
use crate::model::Model;

/// The simulation's step (seconds): fixed, so the same frames give the same swing.
pub const STEP: f32 = 1.0 / 120.0;
/// Steps a pose's chains settle for ([`settle`]): a second of a figure standing still.
pub const SETTLE_STEPS: usize = 60;
/// At most this many steps a frame (a long frame is cut short: the cloth slows, it doesn't jump).
const MOST_STEPS: u32 = 8;
/// A figure not drawn for this long (seconds) starts again from its settled pose.
pub const FORGET: f32 = 0.5;
/// A fastening that moves further than this share of the standing height between two frames
/// (a teleport, a map change, sitting down on a seat) starts again from the settled pose.
const JUMP: f32 = 0.5;
/// How far behind its body a chain may trail when the figure turns (radians): a turn of a
/// quarter or a half carries the rest along at once.
const MOST_LAG: f32 = 0.9;
/// How far chains side by side may part (times their distance as built: [`Sim::links`]).
const STRETCH: f32 = 1.3;
/// How soon the cloth feels its fastening's change of speed (seconds).
const FOLLOW: f32 = 0.2;
/// The most a change of its fastening's speed pulls on the cloth (times gravity).
const MOST_PULL: f32 = 1.5;
/// The share of that pull the cloth feels: game figures start, stop and turn at once.
const INERTIA: f32 = 0.3;
/// The share of the damping that is the still air's, slowing the cloth against the world (the
/// rest slows it against its fastening): a figure walking on trails its cloak a little.
const AIR: f32 = 0.25;
/// A figure stands while no collider of its closed skirt lies flatter than this (the upward share
/// of its direction: about 70 degrees from upright; a sitter's thighs lie flat, a stride's don't).
const UPRIGHT: f32 = 0.35;
/// A person's height in metres, for gravity in standing heights.
const PERSON_M: f32 = 1.75;

/// A chain of a model's file ([`Rig`]): its bones (their indices in the skin's joints, root first)
/// and the node it hangs from, with their places at rest.
#[derive(Clone, Debug)]
pub struct RigChain {
    pub joints: Vec<usize>,
    /// The node the chain hangs from (a bone of the body, by its name).
    pub anchor: usize,
    /// The anchor's world matrix at rest.
    pub anchor_rest: Mat4,
    /// The chain's points at rest: each bone's joint, then the tip (one bone's length past the last).
    pub rest: Vec<Vec3>,
    /// Each bone's world matrix at rest.
    pub bone_rest: Vec<Mat4>,
}

/// The sway chains of a model's file: its bones named `Sway…`.
#[derive(Clone, Debug, Default)]
pub struct Rig {
    pub chains: Vec<RigChain>,
}

/// Whether a bone's name makes it a sway bone.
pub fn is_sway_bone(name: &str) -> bool {
    name.len() >= 4 && name[..4].eq_ignore_ascii_case("sway")
}

/// The sway chains of `model` (None without any): each starts at a `Sway…` joint whose parent is
/// no such bone and runs down through its first `Sway…` child; chains in the order of their
/// first bones' names.
pub fn rig_of(model: &Model) -> Option<Rig> {
    let sway = |n: usize| model.nodes.get(n).is_some_and(|x| is_sway_bone(&x.name)) && model.joints.contains(&n);
    if !(0..model.nodes.len()).any(sway) {
        return None;
    }
    let rest = model.pose(None, 0.0);
    let mut roots: Vec<usize> = (0..model.nodes.len()).filter(|&n| sway(n) && model.nodes[n].parent.is_some_and(|p| !sway(p))).collect();
    roots.sort_by(|a, b| model.nodes[*a].name.cmp(&model.nodes[*b].name));
    let mut chains = Vec::new();
    for root in roots {
        let mut nodes = vec![root];
        while let Some(next) = (0..model.nodes.len()).find(|&c| model.nodes[c].parent == Some(*nodes.last().unwrap()) && sway(c)) {
            nodes.push(next);
        }
        let anchor = model.nodes[root].parent.unwrap();
        let mut points: Vec<Vec3> = nodes.iter().map(|&n| rest[n].w_axis.truncate()).collect();
        // (The tip: one bone's length on past the last joint; a single bone hangs a tenth of the model's height.)
        let tip = match points.len() {
            1 => {
                let (lo, hi) = model.bounds();
                points[0] - Vec3::Y * (hi.y - lo.y) * 0.1
            }
            n => points[n - 1] + (points[n - 1] - points[n - 2]),
        };
        points.push(tip);
        let joints = nodes.iter().filter_map(|n| model.joints.iter().position(|j| j == n)).collect();
        chains.push(RigChain { joints, anchor, anchor_rest: rest[anchor], rest: points, bone_rest: nodes.iter().map(|&n| rest[n]).collect() });
    }
    Some(Rig { chains })
}

/// A collider: a rounded rod from `a` to `b`, `r` thick round that line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
}

impl Capsule {
    fn closest(&self, p: Vec3) -> Vec3 {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        self.a + ab * t
    }

    fn mapped(&self, m: &Mat4, scale: f32) -> Capsule {
        Capsule { a: m.transform_point3(self.a), b: m.transform_point3(self.b), r: self.r * scale }
    }
}

/// Per chain, its points: the fastening, each bone's joint below it, the tip.
pub type Points = Vec<Vec<Vec3>>;

/// A simulation's numbers in the units of its space (lengths, gravity in units a second squared).
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub gravity: Vec3,
    /// Speed kept each step.
    pub keep: f32,
    /// How far toward its built shape a point is pulled each step.
    pub stiff: f32,
    pub across: f32,
    pub closed: bool,
    pub radius: f32,
    /// The ground's height.
    pub ground: f32,
}

impl Params {
    /// `s`'s numbers for a figure `height` units tall standing on `ground`.
    pub fn of(s: &Sway, height: f32, ground: f32) -> Params {
        let g = 9.81 / PERSON_M * height * s.gravity.max(0.0);
        Params {
            gravity: Vec3::new(0.0, -g, 0.0),
            keep: (1.0 - s.damping.clamp(0.0, 0.999)).powf(STEP),
            stiff: 1.0 - (1.0 - s.stiffness.clamp(0.0, 1.0)).powf(STEP * 60.0),
            across: s.across.clamp(0.0, 1.0),
            closed: s.closed,
            radius: s.radius.max(0.0) * height,
            ground,
        }
    }
}

/// Chains being simulated: their points now and a step ago, and the speed each chain's fastening
/// is felt to move at (units a second: [`Sim::step`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Sim {
    pub x: Points,
    pub prev: Points,
    pub felt: Vec<Vec3>,
}

impl Sim {
    /// At rest at `points`.
    pub fn at(points: &Points) -> Sim {
        Sim { x: points.clone(), prev: points.clone(), felt: vec![Vec3::ZERO; points.len()] }
    }

    /// One step of [`STEP`] toward the chains' shape `kin` (the points where the body alone would
    /// carry them: their fastenings are held there), out of `caps` and the ground.
    pub fn step(&mut self, kin: &Points, caps: &[Capsule], p: &Params) {
        let h2 = STEP * STEP;
        for (c, k) in kin.iter().enumerate() {
            let (x, prev) = (&mut self.x[c], &mut self.prev[c]);
            let n = x.len().min(k.len());
            if n == 0 {
                continue;
            }
            // The chain is carried along with its fastening as a whole (its speed untouched) and
            // feels the fastening's speeding up and slowing down only as it follows, no faster than
            // [`FOLLOW`] and [`MOST_PULL`] let it: game figures start and stop at once, which would
            // fling a real cloak over their heads. What it feels swings it (inertia), and a share
            // of the damping ([`AIR`]) slows it against the still air: walking on trails it.
            let moved = k[0] - x[0];
            let pull_most = p.gravity.length() * MOST_PULL * STEP;
            let change = ((moved / STEP - self.felt[c]) * (STEP / FOLLOW).min(1.0)).clamp_length_max(pull_most);
            self.felt[c] += change;
            let air = self.felt[c] * (STEP * (1.0 - p.keep) * AIR);
            for i in 0..n {
                x[i] += moved;
                prev[i] += moved;
            }
            for (q, before) in x.iter_mut().zip(prev.iter_mut()).take(n).skip(1) {
                let v = (*q - *before) * p.keep - air - change * (STEP * INERTIA);
                *before = *q;
                *q += v + p.gravity * h2;
            }
            // Toward the built shape, each point from the one above it, without giving it speed
            // (a spring would make the chain shiver: it creeps back instead).
            for i in 1..n {
                let target = x[i - 1] + (k[i] - k[i - 1]);
                let pull = (target - x[i]) * p.stiff;
                x[i] += pull;
                prev[i] += pull;
            }
            keep_lengths(x, k);
        }
        if p.across > 0.0 && kin.len() > 1 {
            self.links(kin, p);
            for (c, k) in kin.iter().enumerate() {
                keep_lengths(&mut self.x[c], k);
            }
        }
        // (Pushed out without speed: a leg swinging through the cloth moves it, doesn't fling it.)
        // (A closed skirt on a figure on its feet: the legs are inside it, and each point of a
        // chain has its way out, from the middle of the skirt where the body alone carries it, at
        // that joint's height, to the point's own place round it. A sitter's or a sleeper's
        // skirt, a collider lying flat, keeps the rule of `sides`: the lap lies on the thighs,
        // the shins below the knees stay out of the cloth.)
        let upright = caps.iter().all(|c| (c.b - c.a).normalize_or_zero().y.abs() >= UPRIGHT);
        let rows = kin.iter().map(|c| c.len()).min().unwrap_or(0);
        let middles: Vec<Vec3> = if p.closed && upright && !kin.is_empty() { (0..rows).map(|i| kin.iter().map(|c| c[i]).fold(Vec3::ZERO, |a, b| a + b) / kin.len() as f32).collect() } else { Vec::new() };
        for (c, k) in kin.iter().enumerate() {
            let root = self.x[c][0];
            for (i, ((q, kq), before)) in self.x[c].iter_mut().zip(k).zip(self.prev[c].iter_mut()).enumerate().skip(1) {
                let way = middles.get(i).map(|m| Vec3::new(kq.x - m.x, 0.0, kq.z - m.z).normalize_or_zero()).filter(|w| *w != Vec3::ZERO);
                let out = collide(*q, root, &[*kq, *before], way, caps, p.radius, p.ground);
                *before += out - *q;
                *q = out;
            }
        }
    }

    /// Chains side by side keep about their distance at each joint: no further apart than
    /// [`STRETCH`] times as built (pushed out by the legs, cloth widens), no nearer than half of it.
    fn links(&mut self, kin: &Points, p: &Params) {
        let m = kin.len();
        let pairs = if p.closed { m } else { m - 1 };
        for c in 0..pairs {
            let d = (c + 1) % m;
            let n = self.x[c].len().min(self.x[d].len()).min(kin[c].len()).min(kin[d].len());
            for i in 1..n {
                let rest = (kin[c][i] - kin[d][i]).length();
                let v = self.x[d][i] - self.x[c][i];
                let len = v.length();
                if len < 1e-9 {
                    continue;
                }
                let want = len.clamp(rest * 0.5, rest * STRETCH);
                if want == len {
                    continue;
                }
                let fix = v * ((len - want) / len) * 0.5 * p.across;
                self.x[c][i] += fix;
                self.x[d][i] -= fix;
            }
        }
    }
}

/// Every bone of a chain as long as in `k`, from the fastening down.
fn keep_lengths(x: &mut [Vec3], k: &[Vec3]) {
    for i in 1..x.len().min(k.len()) {
        let len = (k[i] - k[i - 1]).length();
        let d = x[i] - x[i - 1];
        let dir = if d.length_squared() > 1e-18 { d.normalize() } else { (k[i] - k[i - 1]).normalize_or(-Vec3::Y) };
        x[i] = x[i - 1] + dir * len;
    }
}

/// Point `p` of a chain fastened at `root` out of `caps` (`r` further) and above `ground`. A point
/// inside a collider leaves it (across the collider's line) on the side of the first of `sides`
/// that is outside it: where the body alone would carry it (a cloak stays behind the legs and
/// arms, a skirt round them), else where it was a step ago (a leg swinging through the cloth
/// doesn't drag it to its other side); with neither, out of a collider lying about level (a
/// sitter's thighs, a skirt's front built through them) on the side its fastening is on: the lap
/// lies on the thighs; out of one standing (a leg in its stride) the nearest way. A point of a
/// closed skirt on a figure on its feet (`way`: outward from the skirt's middle, level) is always
/// outside a standing collider: it leaves one that way, so a leg striding out past the hem takes
/// the cloth along instead of coming through it.
fn collide(mut p: Vec3, root: Vec3, sides: &[Vec3], way: Option<Vec3>, caps: &[Capsule], r: f32, ground: f32) -> Vec3 {
    for cap in caps {
        let c = cap.closest(p);
        let d = p - c;
        // (A collider the chain hangs from inside, an arm under a cloak's front edge at the
        // shoulder, is narrowed to the fastening's distance from its line for this chain: whole it
        // would only push the chain's first points about, left out the arm swung through the cloth.)
        let rr = (cap.r + r).min(root.distance(cap.closest(root)) * 0.98);
        if rr <= 1e-6 || d.length_squared() >= rr * rr {
            continue;
        }
        let axis = (cap.b - cap.a).normalize_or_zero();
        let across = |v: Vec3| v - axis * v.dot(axis);
        let level = axis.y.abs() < 0.6;
        if let Some(out) = way.filter(|_| !level).map(|w| across(w).normalize_or_zero()).filter(|s| *s != Vec3::ZERO) {
            // (Straight outward, keeping how far it is beside the leg: a chain at the leg's side
            // moves a little, one in its way is carried along; none slips round it. The way is
            // the chain's own, not the leg's: near the middle the leg's would turn sideways and
            // throw the chains in front of the legs from one side to the other.)
            let beside = d - out * d.dot(out);
            p = c + beside + out * (rr * rr - beside.length_squared()).max(0.0).sqrt();
            continue;
        }
        let toward = sides.iter().copied().find(|s| s.distance_squared(cap.closest(*s)) > rr * rr).unwrap_or(if level { root } else { p });
        let side = across(toward - c).normalize_or_zero();
        let dir = if side == Vec3::ZERO || d.dot(side) > 0.0 { d.normalize_or(if side == Vec3::ZERO { Vec3::Y } else { side }) } else { side };
        p = c + dir * rr;
    }
    if p.y < ground + r {
        p.y = ground + r;
    }
    p
}

/// A chain in a pose ([`PoseSway`]): its bones (indices in the piece's bones), its points where the
/// body alone carries them and settled, and its bones where the body alone carries them.
#[derive(Clone, Debug)]
pub struct PoseChain {
    pub bones: Vec<usize>,
    pub kin: Vec<Vec3>,
    pub settled: Vec<Vec3>,
    pub kin_bones: Vec<Mat4>,
}

/// A piece's chains in a pose (its space: model units, turned to the facing), for the figure's own
/// simulation ([`live_bones`]).
#[derive(Clone, Debug)]
pub struct PoseSway {
    pub chains: Vec<PoseChain>,
    pub caps: Vec<Capsule>,
    pub sway: Sway,
    /// The figure's standing height (units).
    pub height: f32,
    /// The pose's turn about the vertical (radians).
    pub yaw: f32,
}

impl PoseSway {
    pub fn kin(&self) -> Points {
        self.chains.iter().map(|c| c.kin.clone()).collect()
    }

    pub fn settled(&self) -> Points {
        self.chains.iter().map(|c| c.settled.clone()).collect()
    }

    /// Part `t` of the way from this pose of the chains to `o`.
    pub fn mix(&self, o: &PoseSway, t: f32) -> PoseSway {
        let points = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| a.lerp(*b, t)).collect();
        PoseSway {
            chains: self
                .chains
                .iter()
                .zip(&o.chains)
                .map(|(a, b)| PoseChain { bones: b.bones.clone(), kin: points(&a.kin, &b.kin), settled: points(&a.settled, &b.settled), kin_bones: a.kin_bones.iter().zip(&b.kin_bones).map(|(a, b)| super::cloth::mix_mat(a, b, t)).collect() })
                .collect(),
            caps: self.caps.iter().zip(&o.caps).map(|(a, b)| Capsule { a: a.a.lerp(b.a, t), b: a.b.lerp(b.b, t), r: b.r }).collect(),
            sway: o.sway.clone(),
            height: o.height,
            yaw: o.yaw,
        }
    }

    /// Turned about the vertical by `m`, `by` radians.
    pub fn turned(&self, m: &Mat4, by: f32) -> PoseSway {
        let points = |v: &[Vec3]| v.iter().map(|p| m.transform_point3(*p)).collect();
        PoseSway {
            chains: self.chains.iter().map(|c| PoseChain { bones: c.bones.clone(), kin: points(&c.kin), settled: points(&c.settled), kin_bones: c.kin_bones.iter().map(|b| *m * *b).collect() }).collect(),
            caps: self.caps.iter().map(|c| c.mapped(m, 1.0)).collect(),
            yaw: self.yaw + by,
            sway: self.sway.clone(),
            height: self.height,
        }
    }

    /// The bones of the chains with their points at `points` (this pose's space): (bone, matrix).
    pub fn bones_at(&self, points: &Points) -> Vec<(usize, Mat4)> {
        let mut out = Vec::new();
        for (c, y) in self.chains.iter().zip(points) {
            for (j, (&bone, kb)) in c.bones.iter().zip(&c.kin_bones).enumerate() {
                if j + 1 >= c.kin.len() || j + 1 >= y.len() {
                    break;
                }
                out.push((bone, moved(*kb, c.kin[j], c.kin[j + 1], y[j], y[j + 1])));
            }
        }
        out
    }
}

/// Bone matrix `kin_bone` turned about its joint from its way (`k0` to `k1`) to `y0` to `y1`, and
/// moved with its joint.
pub fn moved(kin_bone: Mat4, k0: Vec3, k1: Vec3, y0: Vec3, y1: Vec3) -> Mat4 {
    let (a, b) = ((k1 - k0).normalize_or_zero(), (y1 - y0).normalize_or_zero());
    let q = if a == Vec3::ZERO || b == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(a, b) };
    Mat4::from_translation(y0) * Mat4::from_quat(q) * Mat4::from_translation(-k0) * kin_bone
}

/// The settled points of chains `kin` in a figure standing still ([`SETTLE_STEPS`] steps, with
/// more damping than in play so it comes to rest), `p` in the pose's space.
pub fn settle(kin: &Points, caps: &[Capsule], p: &Params) -> Points {
    let mut sim = Sim::at(kin);
    let calm = Params { keep: p.keep * 0.9, ..*p };
    for _ in 0..SETTLE_STEPS {
        sim.step(kin, caps, &calm);
    }
    sim.x
}

/// A figure's chains from frame to frame (the world's pixels).
struct Live {
    sim: Sim,
    kin: Points,
    caps: Vec<Capsule>,
    yaw: f32,
    mirrored: bool,
    time: f32,
    left: f32,
}

/// The swinging cloth of a game's figures, by owner and piece.
#[derive(Default)]
pub struct Cloth(HashMap<(u64, u64), Live>);

/// Puts `c` in place on this thread and the cloth that was there into `c`: each game has its own
/// (`runtime::look`), the hero of one is not the hero of another.
pub fn exchange(c: &mut Cloth) {
    LIVE.with_borrow_mut(|l| std::mem::swap(l, c));
}

thread_local! {
    static OWNER: Cell<Option<u64>> = const { Cell::new(None) };
    static LIVE: RefCell<Cloth> = RefCell::new(Cloth::default());
    static STEPS: Cell<u64> = const { Cell::new(0) };
}

/// Who the figures drawn until the guard is dropped are (the hero, an entity): their cloth keeps
/// its swing from frame to frame. Figures drawn without one show it settled.
pub fn owner(id: u64) -> OwnerGuard {
    OwnerGuard(OWNER.with(|o| o.replace(Some(id))))
}

/// Ends [`owner`]'s figure.
pub struct OwnerGuard(Option<u64>);

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        OWNER.with(|o| o.set(self.0));
    }
}

/// The owner of the figures drawn now ([`owner`]).
pub fn current_owner() -> Option<u64> {
    OWNER.with(|o| o.get())
}

/// Forgets the chains of figures not drawn since `now - FORGET` (seconds of the frame clock).
pub fn forget_old(now: f32) {
    LIVE.with(|l| l.borrow_mut().0.retain(|_, s| now - s.time <= FORGET && s.time <= now));
}

/// Figures whose chains are kept, and steps simulated in all (`status`).
pub fn counts() -> (usize, u64) {
    (LIVE.with(|l| l.borrow().0.len()), STEPS.with(|s| s.get()))
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The bones of `pose`'s chains for figure `owner`'s piece `piece` drawn by `m` (the pose's space to
/// the world's pixels) on ground `ground` at `now` (the frame clock): its own chains stepped on to
/// now. (bone, matrix in the pose's space).
pub fn live_bones(owner: u64, piece: u64, pose: &PoseSway, m: Mat4, ground: f32, now: f32) -> Vec<(usize, Mat4)> {
    let scale = m.x_axis.truncate().length().max(1e-6);
    let map = |pts: &Points| -> Points { pts.iter().map(|c| c.iter().map(|p| m.transform_point3(*p)).collect()).collect() };
    let kin = map(&pose.kin());
    let caps: Vec<Capsule> = pose.caps.iter().map(|c| c.mapped(&m, scale)).collect();
    let mirrored = m.determinant() < 0.0;
    let height = pose.height * scale;
    let points = LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let fresh = |sim: Sim| Live { sim, kin: kin.clone(), caps: caps.clone(), yaw: pose.yaw, mirrored, time: now, left: 0.0 };
        let s = l.0.entry((owner, piece)).or_insert_with(|| fresh(Sim::at(&map(&pose.settled()))));
        let same_shape = s.kin.len() == kin.len() && s.kin.iter().zip(&kin).all(|(a, b)| a.len() == b.len());
        let jumped = !same_shape || s.kin.iter().zip(&kin).any(|(a, b)| a[0].distance(b[0]) > JUMP * height);
        if jumped || now - s.time > FORGET || now < s.time || s.mirrored != mirrored {
            *s = fresh(Sim::at(&map(&pose.settled())));
        }
        // A turn: the cloth comes along but for a little lag, about the fastenings' middle.
        let turned = wrap(pose.yaw - s.yaw);
        if turned.abs() > 1e-4 {
            let world = if mirrored { -turned } else { turned };
            let carry = world - world.clamp(-MOST_LAG, MOST_LAG);
            let mid = kin.iter().map(|c| c[0]).fold(Vec3::ZERO, |a, b| a + b) / kin.len().max(1) as f32;
            let r = Quat::from_rotation_y(carry);
            for p in s.sim.x.iter_mut().chain(s.sim.prev.iter_mut()).flatten() {
                *p = mid + r * (*p - mid);
            }
            for v in &mut s.sim.felt {
                *v = r * *v;
            }
            // (No in-between shapes across a turn: they would cut through the body.)
            s.kin = kin.clone();
            s.caps = caps.clone();
            s.yaw = pose.yaw;
        }
        let dt = now - s.time;
        if dt > 0.0 {
            s.left += dt;
            let n = ((s.left / STEP + 1e-3).floor() as u32).min(MOST_STEPS);
            s.left = (s.left - n as f32 * STEP).clamp(0.0, STEP);
            let p = Params::of(&pose.sway, height, ground);
            for k in 0..n {
                let t = (k + 1) as f32 / n as f32;
                let between: Points = s.kin.iter().zip(&kin).map(|(a, b)| a.iter().zip(b).map(|(a, b)| a.lerp(*b, t)).collect()).collect();
                let caps_now: Vec<Capsule> = if s.caps.len() == caps.len() { s.caps.iter().zip(&caps).map(|(a, b)| Capsule { a: a.a.lerp(b.a, t), b: a.b.lerp(b.b, t), r: b.r }).collect() } else { caps.clone() };
                s.sim.step(&between, &caps_now, &p);
            }
            STEPS.with(|c| c.set(c.get() + n as u64));
            s.kin = kin.clone();
            s.caps = caps.clone();
            s.time = now;
        }
        s.sim.x.clone()
    });
    let back = m.inverse();
    let pose_points: Points = points.iter().map(|c| c.iter().map(|p| back.transform_point3(*p)).collect()).collect();
    pose.bones_at(&pose_points)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(at: Vec3, n: usize, len: f32) -> Vec<Vec3> {
        (0..=n).map(|i| at - Vec3::Y * len * i as f32).collect()
    }

    fn params() -> Params {
        Params::of(&Sway { stiffness: 0.0, across: 0.0, ..Sway::default() }, 1.0, -10.0)
    }

    #[test]
    fn a_chain_at_rest_hangs_along_gravity() {
        // Built sticking out sideways, without stiffness: it falls and hangs straight down.
        let kin: Points = vec![(0..=4).map(|i| Vec3::new(0.1 * i as f32, 1.0, 0.0)).collect()];
        let mut sim = Sim::at(&kin);
        for _ in 0..1200 {
            sim.step(&kin, &[], &params());
        }
        let x = &sim.x[0];
        for i in 1..x.len() {
            let d = (x[i] - x[i - 1]).normalize();
            assert!(d.dot(-Vec3::Y) > 0.99, "bone {i} points {d}");
            assert!(((x[i] - x[i - 1]).length() - 0.1).abs() < 1e-4, "its length is kept");
        }
        assert_eq!(x[0], kin[0][0], "the fastening holds");
    }

    #[test]
    fn it_lags_when_its_fastening_moves_and_settles_when_it_stops() {
        let p = Params::of(&Sway::default(), 1.0, -10.0);
        let mut kin: Points = vec![chain(Vec3::ZERO, 4, 0.1)];
        let mut sim = Sim::at(&kin);
        // Moving east at a standing height a second: the tip trails west of the fastening.
        for _ in 0..60 {
            for p0 in &mut kin[0] {
                p0.x += STEP;
            }
            sim.step(&kin, &[], &p);
        }
        let x = &sim.x[0];
        assert!(x[4].x < x[0].x - 0.02, "the tip trails behind: {} vs {}", x[4].x, x[0].x);
        // Stopped: it comes to rest under the fastening.
        for _ in 0..600 {
            sim.step(&kin, &[], &p);
        }
        let x = &sim.x[0];
        assert!((x[4].x - x[0].x).abs() < 0.005, "settled: {} vs {}", x[4].x, x[0].x);
        let v = (sim.x[0][4] - sim.prev[0][4]).length();
        assert!(v < 1e-5, "still: {v}");
    }

    #[test]
    fn a_collider_keeps_the_points_outside() {
        // A thigh lying forward under a chain hanging from above and behind it: the chain lies on it.
        let cap = Capsule { a: Vec3::new(0.0, 0.5, 0.0), b: Vec3::new(0.0, 0.5, 0.4), r: 0.06 };
        let kin: Points = vec![(0..=4).map(|i| Vec3::new(0.0, 0.62, 0.1 * i as f32)).collect()];
        let mut sim = Sim::at(&kin);
        let p = params();
        for _ in 0..600 {
            sim.step(&kin, &[cap], &p);
            for q in &sim.x[0] {
                let c = cap.closest(*q);
                assert!(q.distance(c) >= cap.r + p.radius - 1e-4, "inside: {q}");
            }
        }
        // On top of it, not fallen through: the points over the thigh stay above its line.
        assert!(sim.x[0][2].y > 0.5, "{}", sim.x[0][2]);
        // A point started inside, below the line, leaves it on the fastening's side (above).
        let q = collide(Vec3::new(0.0, 0.47, 0.2), Vec3::new(0.0, 0.62, 0.0), &[Vec3::new(0.0, 0.5, 0.2)], None, &[cap], 0.01, -10.0);
        assert!(q.y > 0.5 + 0.06, "{q}");
    }

    #[test]
    fn a_collider_round_the_fastening_still_keeps_the_chain_out() {
        // An arm hanging under a cloak's front edge: the chain's fastening lies within the arm's
        // radius; points further down, in front of the arm's line, are pushed out to the
        // fastening's distance from it, not left inside the arm.
        let cap = Capsule { a: Vec3::new(0.0, 1.4, 0.0), b: Vec3::new(0.0, 0.8, 0.0), r: 0.08 };
        let root = Vec3::new(0.0, 1.35, -0.06);
        let q = collide(Vec3::new(0.0, 1.0, -0.01), root, &[Vec3::new(0.0, 1.0, -0.01)], None, &[cap], 0.01, -10.0);
        let keep = root.distance(cap.closest(root)) * 0.98;
        assert!(q.distance(cap.closest(q)) >= keep - 1e-4, "{q}");
        assert!(q.z < -0.05, "behind the arm, the fastening's side: {q}");
    }

    #[test]
    fn the_same_frames_give_the_same_swing() {
        let run = || {
            let mut kin: Points = vec![chain(Vec3::ZERO, 4, 0.1), chain(Vec3::X * 0.1, 4, 0.1)];
            let cap = Capsule { a: Vec3::new(0.05, -0.5, -0.05), b: Vec3::new(0.05, -0.1, -0.05), r: 0.05 };
            let mut sim = Sim::at(&kin);
            let p = Params::of(&Sway::default(), 1.0, -0.45);
            for k in 0..240 {
                for c in &mut kin {
                    for q in c.iter_mut() {
                        q.z += (k as f32 * 0.1).sin() * 0.004;
                    }
                }
                sim.step(&kin, &[cap], &p);
            }
            sim
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn a_teleport_starts_again_settled_without_a_whip() {
        let sway = Sway::default();
        let kin = vec![chain(Vec3::new(0.0, 1.0, 0.0), 4, 0.1)];
        let p = Params::of(&sway, 1.0, 0.0);
        let settled = settle(&kin, &[], &p);
        let pose = PoseSway {
            chains: vec![PoseChain { bones: vec![0, 1, 2, 3], kin: kin[0].clone(), settled: settled[0].clone(), kin_bones: vec![Mat4::IDENTITY; 4] }],
            caps: Vec::new(),
            sway,
            height: 1.0,
            yaw: 0.0,
        };
        let at = |x: f32| Mat4::from_translation(Vec3::new(x, 0.0, 0.0)) * Mat4::from_scale(Vec3::splat(40.0));
        // Drawn standing still for a while, then a hundred pixels away (a door to another place).
        for k in 0..30 {
            live_bones(7, 1, &pose, at(0.0), 0.0, k as f32 / 60.0);
        }
        let bones = live_bones(7, 1, &pose, at(100.0), 0.0, 0.5);
        // Every bone as it is settled there: moved with its figure, not left behind and swinging.
        for (k, (_, b)) in bones.iter().enumerate() {
            let tip = b.transform_point3(kin[0][k + 1]);
            assert!(tip.distance(settled[0][k + 1]) < 1e-3, "bone {k}: {tip} vs {}", settled[0][k + 1]);
        }
        // A frame later it hangs as before (no swing started by the jump).
        let again = live_bones(7, 1, &pose, at(100.0), 0.0, 0.5 + 1.0 / 60.0);
        for ((_, a), (_, b)) in bones.iter().zip(&again) {
            assert!(a.abs_diff_eq(*b, 1e-3));
        }
    }

    #[test]
    fn a_leg_striding_out_takes_a_closed_skirt_along() {
        // A skirt of eight chains round a figure 1 tall (hem at 0.07, as wide as 0.12), its back
        // leg's shin slanting out behind it past the hem: the back chains go round it, behind,
        // and don't stay in front with the leg through the cloth.
        let ring = |y: f32, r: f32, k: usize| {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            Vec3::new(r * a.cos(), y, r * a.sin())
        };
        let kin: Points = (0..8).map(|c| [(0.53, 0.09), (0.4, 0.1), (0.29, 0.11), (0.18, 0.115), (0.07, 0.12)].iter().map(|&(y, r)| ring(y, r, c)).collect()).collect();
        let thigh = Capsule { a: Vec3::new(0.0, 0.5, 0.0), b: Vec3::new(0.0, 0.27, -0.08), r: 0.044 };
        let shin = Capsule { a: thigh.b, b: Vec3::new(0.0, 0.08, -0.2), r: 0.054 };
        let sway = Sway { stiffness: 0.4, damping: 0.9, gravity: 1.0, radius: 0.01, across: 0.8, closed: true, ..Sway::default() };
        let x = settle(&kin, &[thigh, shin], &Params::of(&sway, 1.0, 0.0));
        // (The back chain is the seventh, at three quarters round: -z.)
        let tip = x[6][4];
        assert!(tip.z < shin.b.z, "the back of the hem behind the foot: {tip}");
        for c in &x {
            for q in &c[1..] {
                assert!(q.distance(shin.closest(*q)) >= shin.r + 0.01 - 1e-4, "inside the shin: {q}");
            }
        }
    }

    #[test]
    fn sway_bones_are_found_by_name() {
        assert!(is_sway_bone("Sway_Cloak_0_1") && is_sway_bone("sway.skirt") && !is_sway_bone("Spine") && !is_sway_bone("Sw"));
    }
}

