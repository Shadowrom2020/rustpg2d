//! The gimbal on a picked bone of the clip editor's 3D view, without a window: three arrows along its axes and three rings about them,
//! drawn as large on the screen whatever the zoom ([`Gimbal`]), which of them lies under a place of the picture ([`Gimbal::pick`]) and
//! what a drag along one comes to ([`Gimbal::along`], [`Pull`]). What it does to the bone is `clipedit.rs`
//! (`Workspace::clip_grip`, `clip_gimbal`); the window draws it (`studio/src/modelview.rs`).
//!
//! The view has no perspective, so three arrows as they are seen (x right, y down, z towards the viewer) say all of it.

use gfx::math::{Vec2, Vec3};

/// The axes' letters: a handle is told by its letter, not by its colour alone.
pub const LETTERS: [&str; 3] = ["X", "Y", "Z"];
/// The rings' radius (points of the picture).
pub const RING: f32 = 58.0;
/// Where the arrows begin and end, seen from the side.
const ARROW: (f32, f32) = (17.0, 84.0);
/// The arrow's letter lies so far beyond its tip.
const BEYOND: f32 = 12.0;
/// So near to a handle the pointer takes hold of it; so near to the middle there is none (the joint, a hand's square).
const NEAR: f32 = 7.0;
/// Half as large as a handle's letter is to take hold of.
pub const LETTER: f32 = 9.0;
const MIDDLE: f32 = 12.0;
/// An arrow seen shorter than this part of its length points at the viewer: no drag in the picture goes along it, so it is only faint.
const SHORT: f32 = 0.25;
/// A ring whose axis points towards the viewer less than this is as good as a line: it is dragged along that line.
const EDGE: f32 = 0.3;
/// What is behind the bone from here on: the ring's far half, faint and not taken hold of.
const BEHIND: f32 = -0.1;
/// The pieces a ring is drawn in.
const PIECES: usize = 72;
/// A drag with Shift goes so much slower.
const FINE: f32 = 0.1;
/// The steps of a drag with Ctrl: degrees, and parts of the model's height.
const STEPS: (f32, f32) = (15.0, 0.05);

/// Whose axes the gimbal's handles follow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axes {
    /// The bone's own, as it is turned now.
    #[default]
    Local,
    /// Those of the bone it hangs on.
    Parent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Turn,
    Move,
}

/// One of the six handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    pub act: Act,
    /// 0 = X, 1 = Y, 2 = Z.
    pub axis: usize,
}

impl Handle {
    /// All six, the arrows first.
    pub fn all() -> impl Iterator<Item = Handle> {
        [Act::Move, Act::Turn].into_iter().flat_map(|act| (0..3).map(move |axis| Handle { act, axis }))
    }

    /// `turn` or `move` with `x`, `y` or `z`, as a script says it.
    pub fn named(act: &str, axis: &str) -> Option<Handle> {
        let axis = LETTERS.iter().position(|l| l.eq_ignore_ascii_case(axis))?;
        match act {
            "turn" => Some(Handle { act: Act::Turn, axis }),
            "move" => Some(Handle { act: Act::Move, axis }),
            _ => None,
        }
    }

    /// The name its control has: `Turn about X`, `Move along Y`.
    pub fn name(self) -> String {
        format!("{} {}", if self.act == Act::Turn { "Turn about" } else { "Move along" }, LETTERS[self.axis])
    }

    /// `amount` as it is shown beside a drag: degrees, or parts of the model's height.
    pub fn said(self, amount: f32) -> String {
        // (No -0.)
        let round = |by: f32| (amount * by).round() / by + 0.0;
        match self.act {
            Act::Turn => format!("{} {:+.1} degrees", LETTERS[self.axis], round(10.0)),
            Act::Move => format!("{} {:+.3} of its height", LETTERS[self.axis], round(1000.0)),
        }
    }
}

/// The gimbal as it is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gimbal {
    /// The joint's place in the picture.
    pub middle: Vec2,
    /// The three axes as they are seen, each one long: x right, y down, z towards the viewer.
    pub axes: [Vec3; 3],
    /// How many points of the picture one unit of the model is.
    pub scale: f32,
}

impl Gimbal {
    /// The one at `at` with the axes `toward` (the model's space, at right angles, each one long), seen through `to_picture` (`ClipPose::to_picture`)
    /// from `viewer` (`Orbit::to_viewer`).
    pub fn seen(to_picture: impl Fn(Vec3) -> Vec2, viewer: Vec3, at: Vec3, toward: [Vec3; 3]) -> Gimbal {
        let middle = to_picture(at);
        let flat = toward.map(|a| to_picture(at + a) - middle);
        // (Whatever way three arrows at right angles are turned, the squares of their lengths in the picture sum up to two.)
        let scale = (flat.iter().map(|d| d.length_squared()).sum::<f32>() / 2.0).sqrt().max(1e-6);
        let axis = |k: usize| (flat[k] / scale).extend(toward[k].dot(viewer));
        Gimbal { middle, axes: [axis(0), axis(1), axis(2)], scale }
    }

    /// Whether the handle can be dragged as it is seen now: an arrow that points at the viewer can't.
    pub fn usable(&self, h: Handle) -> bool {
        h.act == Act::Turn || self.axes[h.axis].truncate().length() >= SHORT
    }

    /// Where the arrow along axis `k` begins and ends.
    pub fn arrow(&self, k: usize) -> [Vec2; 2] {
        let d = self.axes[k].truncate();
        // (A short one begins nearer to the joint, or nothing were left of it.)
        [self.middle + d * ARROW.0, self.middle + d * ARROW.1]
    }

    /// The ring about axis `k` `turned` radians round from the next axis: its place in the picture, how far towards the viewer.
    fn on_ring(&self, k: usize, turned: f32) -> (Vec2, f32) {
        let p = self.axes[(k + 1) % 3] * turned.cos() + self.axes[(k + 2) % 3] * turned.sin();
        (self.middle + p.truncate() * RING, p.z)
    }

    /// The ring about axis `k` as a closed line; `true`: this place lies before the bone, not behind it.
    pub fn ring(&self, k: usize) -> Vec<(Vec2, bool)> {
        (0..=PIECES).map(|i| self.on_ring(k, i as f32 / PIECES as f32 * std::f32::consts::TAU)).map(|(p, z)| (p, z >= BEHIND)).collect()
    }

    /// Where each handle that can be dragged has its letter: an arrow's beyond its tip, a ring's on its near side where it is farthest from
    /// the others.
    pub fn letters(&self) -> Vec<(Handle, Vec2)> {
        let mut out: Vec<(Handle, Vec2)> = Vec::new();
        for h in Handle::all().filter(|h| self.usable(*h)) {
            let at = match h.act {
                Act::Move => {
                    let [_, tip] = self.arrow(h.axis);
                    tip + (tip - self.middle).normalize_or_zero() * BEYOND
                }
                Act::Turn => {
                    // (The first of equals, so that it doesn't jump about while nothing changes; the arrows' lines are kept clear of too.)
                    let free = |p: Vec2| {
                        let letters = out.iter().map(|(_, q)| p.distance(*q));
                        let lines = (0..3).map(|k| to_line(p, self.arrow(k)) * 1.5);
                        letters.chain(lines).chain([p.distance(self.middle)]).fold(f32::MAX, f32::min)
                    };
                    let near = self.ring(h.axis).into_iter().filter(|p| p.1).map(|p| p.0);
                    near.fold((self.middle, f32::MIN), |best, p| if free(p) > best.1 + 0.5 { (p, free(p)) } else { best }).0
                }
            };
            out.push((h, at));
        }
        out
    }

    /// The handle under `p`: the nearest within reach, an arrow before a ring it crosses.
    pub fn pick(&self, p: Vec2) -> Option<Handle> {
        if p.distance(self.middle) < MIDDLE {
            return None;
        }
        // (A letter is taken hold of as its handle is: nearest of all, or lines that pass it by would win.)
        let letters = self.letters().into_iter().map(|(h, at)| (h, p.distance(at))).filter(|(_, d)| *d <= LETTER);
        if let Some((h, _)) = letters.min_by(|a, b| a.1.total_cmp(&b.1)) {
            return Some(h);
        }
        let far = |h: Handle| match h.act {
            Act::Move => to_line(p, self.arrow(h.axis)) - 2.0,
            Act::Turn => self.ring(h.axis).windows(2).filter(|w| w[0].1 && w[1].1).map(|w| to_line(p, [w[0].0, w[1].0])).fold(f32::MAX, f32::min),
        };
        Handle::all().filter(|h| self.usable(*h)).map(|h| (h, far(h))).filter(|(_, d)| *d <= NEAR).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(h, _)| h)
    }

    /// What the pointer going from `from` to `to` comes to with `h` in hand: degrees about its axis (the place of the ring under the pointer stays under
    /// it), or how far along it in the model's units.
    pub fn along(&self, h: Handle, from: Vec2, to: Vec2) -> f32 {
        let own = self.axes[h.axis];
        if h.act == Act::Move {
            let d = own.truncate();
            return if self.usable(h) { (to - from).dot(d) / d.length_squared() / self.scale } else { 0.0 };
        }
        let (u, v) = (self.axes[(h.axis + 1) % 3], self.axes[(h.axis + 2) % 3]);
        if own.z.abs() < EDGE {
            // (Along the line it is seen as, at its nearest place.)
            let near = v.z.atan2(u.z);
            let way = (v * near.cos() - u * near.sin()).truncate();
            return ((to - from).dot(way) / way.length_squared().max(1e-3) / RING).to_degrees();
        }
        // Where the pointer's line of sight goes through the ring's plane.
        let across = u.x * v.y - u.y * v.x;
        let angle = |p: Vec2| {
            let d = p - self.middle;
            (d.length() > MIDDLE / 2.0).then(|| ((u.x * d.y - u.y * d.x) / across).atan2((d.x * v.y - d.y * v.x) / across))
        };
        match (angle(from), angle(to)) {
            (Some(a), Some(b)) => ((b - a).to_degrees() + 180.0).rem_euclid(360.0) - 180.0,
            // (Right over the joint there is no way round.)
            _ => 0.0,
        }
    }

    /// Where the ring about axis `k` is under `p`: the end of the line that shows how far it was turned.
    pub fn at_ring(&self, k: usize, from: Vec2, degrees: f32) -> [Vec2; 2] {
        let start = (0..PIECES).map(|i| i as f32 / PIECES as f32 * std::f32::consts::TAU).min_by(|a, b| {
            let far = |t: f32| {
                let (p, z) = self.on_ring(k, t);
                p.distance(from) + if z >= BEHIND { 0.0 } else { RING }
            };
            far(*a).total_cmp(&far(*b))
        });
        let start = start.unwrap_or(0.0);
        [self.on_ring(k, start).0, self.on_ring(k, start + degrees.to_radians()).0]
    }
}

/// How far `p` is from the line between two places.
pub(crate) fn to_line(p: Vec2, [a, b]: [Vec2; 2]) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// A drag going on: how far it went, in degrees or parts of the model's height. It goes with the way the pointer made since the last look, so pressing Shift in the
/// middle doesn't jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub handle: Handle,
    /// Where the pointer took hold, where it was last.
    pub from: Vec2,
    last: Vec2,
    raw: f32,
    /// What it comes to now.
    pub amount: f32,
}

impl Pull {
    pub fn new(handle: Handle, from: Vec2) -> Pull {
        Pull { handle, from, last: from, raw: 0.0, amount: 0.0 }
    }

    /// The pointer is at `to` now; `height`: the model's in its own units, `fine`: Shift is held, `steps`: Ctrl is. Whether the amount changed.
    pub fn to(&mut self, g: &Gimbal, to: Vec2, height: f32, fine: bool, steps: bool) -> bool {
        // (Ctrl let go of just before the button: the step stays.)
        if to == self.last {
            return false;
        }
        let (per, step) = if self.handle.act == Act::Turn { (1.0, STEPS.0) } else { (1.0 / height.max(1e-6), STEPS.1) };
        self.raw += g.along(self.handle, self.last, to) * per * if fine { FINE } else { 1.0 };
        self.last = to;
        let was = std::mem::replace(&mut self.amount, if steps { (self.raw / step).round() * step } else { self.raw });
        self.amount != was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gfx::math::Quat;

    /// The bone's axes turned by `q` before a viewer in front: x right, y up, z towards him; 100 points a unit.
    fn seen(q: Quat) -> Gimbal {
        Gimbal::seen(|p| Vec2::new(200.0 + p.x * 100.0, 150.0 - p.y * 100.0), Vec3::Z, Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z].map(|a| q * a))
    }

    fn handle(act: Act, axis: usize) -> Handle {
        Handle { act, axis }
    }

    fn views() -> Vec<Quat> {
        [(0.0, 0.0, 0.0), (0.5, 0.4, 0.0), (-0.6, 2.4, 1.0), (1.3, 0.2, -0.7), (0.3, -0.8, 2.9)].map(|(x, y, z)| Quat::from_rotation_x(x) * Quat::from_rotation_y(y) * Quat::from_rotation_z(z)).to_vec()
    }

    /// As large at every zoom; the arrows point where the axes do.
    #[test]
    fn it_is_as_large_whatever_the_zoom() {
        for q in views() {
            let at = |zoom: f32| Gimbal::seen(|p| Vec2::new(p.x * zoom, -p.y * zoom), Vec3::Z, Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z].map(|a| q * a));
            let (near, far) = (at(900.0), at(30.0));
            assert!((near.scale - 900.0).abs() < 0.1 && (far.scale - 30.0).abs() < 0.01);
            for k in 0..3 {
                assert!(near.arrow(k)[1].distance(far.arrow(k)[1]) < 0.01);
                let a = q * [Vec3::X, Vec3::Y, Vec3::Z][k];
                assert!(near.axes[k].abs_diff_eq(Vec3::new(a.x, -a.y, a.z), 1e-3), "{} is not {a}", near.axes[k]);
            }
            assert!(near.ring(0).iter().all(|(p, _)| p.length() <= RING + 0.01));
        }
    }

    /// Every letter lies on its own handle and takes hold of it or is out of the others' way; an arrow that points at the viewer has none and is left alone.
    #[test]
    fn a_handle_is_picked_under_the_pointer() {
        for q in views() {
            let g = seen(q);
            let letters = g.letters();
            for (i, (h, p)) in letters.iter().enumerate() {
                assert!(letters[..i].iter().all(|(_, o)| o.distance(*p) > 14.0), "{} lies on another in {q}", h.name());
                assert_eq!(g.pick(*p), Some(*h), "{q}");
            }
            for k in (0..3).filter(|k| g.usable(handle(Act::Move, *k))) {
                assert_eq!(g.pick(g.arrow(k)[1]), Some(handle(Act::Move, k)), "{q}");
            }
            assert_eq!(g.pick(g.middle), None, "the joint and a hand's square stay free");
            assert_eq!(g.pick(g.middle + Vec2::new(0.0, 130.0)), None);
        }
        let front = seen(Quat::IDENTITY);
        assert!(!front.usable(handle(Act::Move, 2)) && front.letters().len() == 5);
        assert_eq!(front.along(handle(Act::Move, 2), Vec2::ZERO, Vec2::splat(50.0)), 0.0);
        assert_eq!(front.pick(front.middle + Vec2::new(RING, RING) * std::f32::consts::FRAC_1_SQRT_2), Some(handle(Act::Turn, 2)));
    }

    /// The place of the ring taken hold of stays under the pointer: turned by what the drag says it lies where the pointer went. The arrow's tip too.
    #[test]
    fn a_drag_follows_the_pointer() {
        for q in views() {
            let g = seen(q);
            for k in 0..3 {
                for by in [-70.0f32, -10.0, 35.0, 80.0] {
                    let (from, to) = (g.on_ring(k, 0.7).0, g.on_ring(k, 0.7 + by.to_radians()).0);
                    if g.axes[k].z.abs() >= EDGE {
                        let got = g.along(handle(Act::Turn, k), from, to);
                        assert!((got - by).abs() < 0.1, "{got} is not {by} about {k} in {q}");
                    }
                }
                let h = handle(Act::Move, k);
                if g.usable(h) {
                    let to = g.middle + g.axes[k].truncate() * 0.4 * g.scale;
                    assert!((g.along(h, g.middle, to) - 0.4).abs() < 1e-3);
                }
            }
        }
        // Seen from the side a ring is a line: a short way along it turns it as far as the near side of the ring goes, and the right way.
        let g = seen(Quat::IDENTITY);
        for k in [0, 1] {
            let h = handle(Act::Turn, k);
            let near = (0..PIECES).map(|i| i as f32 / PIECES as f32 * std::f32::consts::TAU).max_by(|a, b| g.on_ring(k, *a).1.total_cmp(&g.on_ring(k, *b).1)).unwrap();
            let got = g.along(h, g.on_ring(k, near).0, g.on_ring(k, near + 0.1).0);
            assert!((got - 0.1f32.to_degrees()).abs() < 0.1, "{got}");
        }
    }

    /// Shift slows it to a tenth, also from the middle of a drag on; Ctrl keeps to steps and loses nothing of the way.
    #[test]
    fn a_drag_goes_finely_and_in_steps() {
        let g = seen(Quat::IDENTITY);
        let at = |deg: f32| g.middle + RING * Vec2::new(deg.to_radians().cos(), -deg.to_radians().sin());
        let mut p = Pull::new(handle(Act::Turn, 2), at(0.0));
        assert!(p.to(&g, at(40.0), 2.0, false, false) && (p.amount - 40.0).abs() < 0.01);
        p.to(&g, at(60.0), 2.0, true, false);
        assert!((p.amount - 42.0).abs() < 0.01, "{}", p.amount);
        p.to(&g, at(61.0), 2.0, false, true);
        assert_eq!(p.amount, 45.0);
        assert!(!p.to(&g, at(61.0), 2.0, false, false), "Ctrl let go of before the button");
        assert!(!p.to(&g, at(63.0), 2.0, false, true), "still the same step");
        // (More than once round.)
        for k in 0..40 {
            p.to(&g, at(63.0 + k as f32 * 10.0), 2.0, false, false);
        }
        assert!((p.amount - 435.0).abs() < 0.05, "{}", p.amount);
        // Along an arrow: parts of the model's height, 2 units here.
        let mut p = Pull::new(handle(Act::Move, 0), g.middle);
        p.to(&g, g.middle + Vec2::new(23.0, 70.0), 2.0, false, false);
        assert!((p.amount - 0.115).abs() < 1e-4, "{}", p.amount);
        p.to(&g, g.middle + Vec2::new(23.0, 0.0), 2.0, false, true);
        assert!((p.amount - 0.1).abs() < 1e-6);
        assert_eq!((p.handle.said(0.1), handle(Act::Turn, 1).said(-30.04)), ("X +0.100 of its height".to_string(), "Y -30.0 degrees".to_string()));
        assert_eq!(Handle::all().map(|h| h.name()).collect::<Vec<_>>().join(", "), "Move along X, Move along Y, Move along Z, Turn about X, Turn about Y, Turn about Z");
        assert!(Handle::named("turn", "y") == Some(handle(Act::Turn, 1)) && Handle::named("turn", "w").is_none() && Handle::named("tilt", "x").is_none());
    }
}
