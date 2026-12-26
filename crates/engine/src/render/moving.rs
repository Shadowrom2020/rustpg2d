//! Figures from frame to frame (since 0.46). A clip is posed a few times a second (`ClipMap::fps`, 12 for most); a figure is drawn
//! between its last pose and the next, its turns and its changes of clip eased, and its cloth is moved on ([`super::cloth`]: skirts and
//! cloaks as sheets; [`super::sway`]: hair, beards and tails as chains).
//!
//! [`figure`] is a figure with an owner ([`super::sway::owner`]: the hero, an entity), remembered from frame to frame; one not drawn for a
//! while ([`FORGET`]), one that jumped (a map change, a teleport, a seat) starts again as its pose has it, its cloth hanging. [`at_rest`] is
//! any other (the game's windows, the editor's map view): between its poses too, its cloth hanging. Nothing of it is saved, and nothing of
//! the rules reads it. Its clock is the frame's (`gfx::time::shader_time`): with a fixed step the same frames give the same pictures.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gfx::math::{Mat4, Vec3};

use super::cloth::{mix_mat, Around, Care, Drive, PoseCloth, Sheet};
use super::model::Live;
use super::sway::{PoseSway, FORGET};

/// Seconds a change of clip takes to be drawn; a turn on the spot is nearly done in it.
const EASE: f32 = 0.14;
/// A figure that moves further than this share of its height between two frames has jumped.
const JUMP: f32 = 0.5;
/// Of a turn the share a sheet takes along at once: the rest is its lag.
const ALONG: f32 = 0.75;
/// A clip played once that falls back by more than this share of itself has begun again.
const BEGUN_AGAIN: f32 = 0.3;
/// Figures in long clothes simulated finely ([`Care::Full`]) at most: the hero and those nearest the middle of the view.
pub const FULL: usize = 10;
/// A figure shorter than this on the screen (pixels) is simulated lightly wherever it stands.
pub const SMALL: f32 = 60.0;

/// A figure's part as it is drawn, turned to its yaw: its mesh's number, its bones, what moves its sheet and its chains.
#[derive(Clone)]
struct Part {
    key: u64,
    bones: Vec<Mat4>,
    drive: Option<Drive>,
    chains: Option<PoseSway>,
}

type Parts = Vec<Part>;

/// The parts of `live` (`next`: the pose after it and how far on the way there), between the two.
fn between(live: &Live, next: Option<(&Live, f32)>) -> Parts {
    // (The next pose of a figure that changed what it wears meanwhile has other parts.)
    let next = next.filter(|(n, t)| *t > 0.0 && n.parts.len() == live.parts.len());
    live.parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let other = next.map(|(n, t)| (&n.parts[i], t)).filter(|(q, _)| q.key == p.key && q.bones.len() == p.bones.len());
            Part {
                key: p.key,
                bones: match other {
                    Some((q, t)) => p.bones.iter().zip(&q.bones).map(|(a, b)| mix_mat(a, b, t)).collect(),
                    None => p.bones.clone(),
                },
                drive: p.cloth.as_ref().map(|c| match other.and_then(|(q, t)| Some((q.cloth.as_ref()?, t))) {
                    Some((d, t)) => c.drive.mix(&d.drive, t),
                    None => c.drive.clone(),
                }),
                chains: p.sway.as_ref().map(|s| match other.and_then(|(q, t)| Some((q.sway.as_ref()?, t))) {
                    Some((o, t)) => s.mix(o, t),
                    None => (**s).clone(),
                }),
            }
        })
        .collect()
}

impl Part {
    fn mix(&self, o: &Part, t: f32) -> Part {
        Part {
            key: o.key,
            bones: self.bones.iter().zip(&o.bones).map(|(a, b)| mix_mat(a, b, t)).collect(),
            drive: match (&self.drive, &o.drive) {
                (Some(a), Some(b)) => Some(a.mix(b, t)),
                _ => o.drive.clone(),
            },
            chains: match (&self.chains, &o.chains) {
                (Some(a), Some(b)) => Some(a.mix(b, t)),
                _ => o.chains.clone(),
            },
        }
    }

    fn turned(&self, m: &Mat4, yaw: f32) -> Part {
        Part { key: self.key, bones: self.bones.iter().map(|b| *m * *b).collect(), drive: self.drive.as_ref().map(|d| d.turned(m)), chains: self.chains.as_ref().map(|c| c.turned(m, yaw)) }
    }
}

/// `parts` turned a further `by` radians about the vertical.
fn turned(parts: Parts, by: f32) -> Parts {
    if by.abs() < 1e-5 {
        return parts;
    }
    let m = Mat4::from_rotation_y(by);
    parts.iter().map(|p| p.turned(&m, by)).collect()
}

/// A figure's sheet on one of its pieces.
struct Worn {
    sheet: Sheet,
    from: Drive,
    /// The fastening in the world at the last step.
    root: Vec3,
    left: f32,
    /// Its points in the last frame that moved them.
    was: Vec<Vec3>,
}

struct Figure {
    /// What was drawn last, at `yaw` (the turn drawn, which follows the figure's own).
    shown: Parts,
    yaw: f32,
    clip: String,
    moment: f32,
    /// What a change of clip is eased from (its parts and their yaw), since when.
    fade: Option<(Parts, f32, f32)>,
    time: f32,
    /// Its feet in the world.
    at: Vec3,
    sheets: HashMap<u64, Worn>,
    /// How fast the fastest point of its sheets moved against the body in the last step (standing heights a second).
    swing: f32,
}

/// The figures of a game's scene remembered from frame to frame, by owner and body (a rider and the mount have one owner).
#[derive(Default)]
pub struct Figures {
    all: HashMap<(u64, u64), Figure>,
    /// Sheets moved in the last frame: finely, lightly, held.
    moved: [usize; 3],
    counting: [usize; 3],
}

thread_local! {
    static FIGURES: RefCell<Figures> = RefCell::new(Figures::default());
}

/// Puts `f` in place on this thread and the figures that were there into `f`: each game has its own (`runtime::look`).
pub fn exchange(f: &mut Figures) {
    FIGURES.with_borrow_mut(|l| std::mem::swap(l, f));
}

/// Forgets the figures not drawn since `now - FORGET` (seconds of the frame clock): the begin of a frame's figures.
pub fn begin(now: f32) {
    FIGURES.with_borrow_mut(|f| {
        f.all.retain(|_, s| now - s.time <= FORGET && s.time <= now);
        f.moved = std::mem::take(&mut f.counting);
    });
}

/// The sheets moved in the frame before the last ([`Care::Full`], [`Care::Light`], held) and how fast `owner`'s cloth swings against
/// their body (standing heights a second; None without any) (`status`).
pub fn report(owner: u64) -> ([usize; 3], Option<f32>) {
    FIGURES.with_borrow(|f| (f.moved, f.all.iter().filter(|((o, _), s)| *o == owner && !s.sheets.is_empty()).map(|(_, s)| s.swing).reduce(f32::max)))
}

/// Which care each of a frame's figures in long clothes gets. `seen`: per figure whether it is on the screen, its height there (pixels), its
/// distance from the view's middle (pixels), whether it is the hero. The hero and the [`FULL`] nearest are moved finely.
pub fn care_for(seen: &[(bool, f32, f32, bool)]) -> Vec<Care> {
    let mut near: Vec<usize> = (0..seen.len()).filter(|&i| seen[i].0 && seen[i].1 >= SMALL).collect();
    near.sort_by(|&a, &b| seen[b].3.cmp(&seen[a].3).then(seen[a].2.total_cmp(&seen[b].2)));
    let mut out: Vec<Care> = seen.iter().map(|s| if s.0 { Care::Light } else { Care::Held }).collect();
    near.iter().take(FULL).for_each(|&i| out[i] = Care::Full);
    out
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The wind at a figure (standing heights a second, in the world's directions): `wind`, coming and going, for each its own way (`owner`).
pub fn gust(wind: crate::map::Wind, now: f32, owner: u64) -> Vec3 {
    if wind.strength <= 0.0 {
        return Vec3::ZERO;
    }
    let t = now + (owner % 97) as f32 * 0.37;
    let d = wind.dir();
    let comes = 0.6 + 0.4 * (t * 0.9).sin() * (t * 0.37 + 1.0).sin() + 0.15 * (t * 2.3).sin();
    Vec3::new(d.x, 0.0, d.y) * (5.0 * wind.strength * wind.strength * comes)
}

/// Where a figure is drawn and what is round it there.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The pose's space to the world's pixels.
    pub m: Mat4,
    /// The height of what it stands on (world pixels).
    pub ground: f32,
    /// The wind ([`gust`]: standing heights a second).
    pub wind: Vec3,
}

/// The bones of each of `live`'s parts for a figure without an owner: between its poses, its cloth hanging at rest.
pub fn at_rest(live: &Live, next: Option<(&Live, f32)>) -> Vec<Vec<Mat4>> {
    let next = next.filter(|(n, t)| *t > 0.0 && n.parts.len() == live.parts.len());
    let parts = between(live, next);
    parts
        .into_iter()
        .enumerate()
        .map(|(i, mut p)| {
            if let (Some(c), Some(d)) = (&live.parts[i].cloth, &p.drive) {
                match next.and_then(|(n, t)| Some((n.parts[i].cloth.as_ref().filter(|_| n.parts[i].key == p.key)?, t))) {
                    Some((o, t)) => {
                        let pts: Vec<Vec3> = c.settled().iter().zip(o.settled()).map(|(a, b)| a.lerp(*b, t)).collect();
                        c.grid.bones(&pts, d.root, d.carry, &mut p.bones);
                    }
                    None => c.grid.bones(c.settled(), d.root, d.carry, &mut p.bones),
                }
            }
            p.bones
        })
        .collect()
}

/// The bones of each of `live`'s parts this frame (`now`, the frame clock) for figure `owner`: `next` is its clip's next pose with how
/// far on the way there it is, `once` whether the clip is played once, `place` where it is drawn, `care` how finely its sheets are moved.
#[allow(clippy::too_many_arguments)]
pub fn figure(owner: u64, live: &Live, next: Option<(&Live, f32)>, once: bool, place: &Place, care: Care, now: f32) -> Vec<Vec<Mat4>> {
    let Some(body) = live.parts.first().map(|p| p.key) else { return Vec::new() };
    let m = place.m;
    let scale = m.x_axis.truncate().length().max(1e-6);
    let at = m.w_axis.truncate();
    let mut want = between(live, next);
    FIGURES.with_borrow_mut(|all| {
        let height = live.stand * scale;
        let known = all.all.get(&(owner, body)).is_some_and(|f| f.at.distance(at) < JUMP * height && f.time <= now);
        if !known {
            let f = Figure { shown: Vec::new(), yaw: live.yaw, clip: live.clip.clone(), moment: live.moment, fade: None, time: now, at, sheets: HashMap::new(), swing: 0.0 };
            all.all.insert((owner, body), f);
        }
        let Some(f) = all.all.get_mut(&(owner, body)) else { return Vec::new() };
        let dt = now - f.time;
        // A change of clip (or one played once begun again) eased from what was drawn last.
        if f.clip != live.clip || once && f.moment - live.moment > BEGUN_AGAIN {
            f.fade = Some((std::mem::take(&mut f.shown), f.yaw, f.time));
        }
        (f.clip, f.moment) = (live.clip.clone(), live.moment);
        if let Some((old, yaw, since)) = &f.fade {
            let t = ((now - since) / EASE).clamp(0.0, 1.0);
            if t >= 1.0 {
                f.fade = None;
            } else {
                let turn = Mat4::from_rotation_y(live.yaw - yaw);
                let t = t * t * (3.0 - 2.0 * t);
                for p in &mut want {
                    if let Some(o) = old.iter().find(|o| o.key == p.key && o.bones.len() == p.bones.len()) {
                        *p = o.turned(&turn, live.yaw - yaw).mix(p, t);
                    }
                }
            }
        }
        // The turn follows the figure's own.
        let before = f.yaw;
        f.yaw += wrap(live.yaw - f.yaw) * (1.0 - (-dt / (EASE * 0.4)).exp());
        if wrap(live.yaw - f.yaw).abs() < 0.01 {
            f.yaw = live.yaw;
        }
        f.shown = turned(want, wrap(f.yaw - live.yaw));
        let mut out: Vec<Vec<Mat4>> = f.shown.iter().map(|p| p.bones.clone()).collect();
        let turn = wrap(f.yaw - before);
        let mut swing = 0.0f32;
        for (i, part) in f.shown.iter().enumerate() {
            if let Some(chains) = &part.chains {
                let _t = crate::perf::span("sway");
                for (k, b) in super::sway::live_bones(owner, part.key, chains, m, place.ground, now) {
                    if let Some(x) = out[i].get_mut(k) {
                        *x = b;
                    }
                }
            }
            let (Some(c), Some(drive)) = (&live.parts[i].cloth, &part.drive) else { continue };
            let _t = crate::perf::span("cloth");
            all.counting[care as usize] += usize::from(dt > 0.0);
            let root = m.transform_point3(drive.root);
            let worn = f.sheets.entry(part.key).or_insert_with(|| Worn { sheet: Sheet::at(&turned_points(c.settled(), f.yaw - live.yaw)), from: drive.clone(), root, left: 0.0, was: Vec::new() });
            swing = swing.max(worn.on(c, drive, (root, turn, dt), place, care, scale));
            // (Between two steps it goes on as it moves: no frame shows it standing still.)
            let (h, ..) = care.steps();
            let ahead = if care == Care::Held { 0.0 } else { (worn.left / h).clamp(0.0, 1.0) };
            if ahead > 0.01 {
                let pts: Vec<Vec3> = worn.sheet.x.iter().zip(&worn.sheet.prev).map(|(x, p)| *x + (*x - *p) * ahead).collect();
                c.grid.bones(&pts, drive.root, drive.carry, &mut out[i]);
            } else {
                c.grid.bones(&worn.sheet.x, drive.root, drive.carry, &mut out[i]);
            }
        }
        if dt > 0.0 {
            f.swing = swing;
        }
        (f.time, f.at) = (now, at);
        out
    })
}

fn turned_points(pts: &[Vec3], by: f32) -> Vec<Vec3> {
    let m = Mat4::from_rotation_y(by);
    pts.iter().map(|p| m.transform_vector3(*p)).collect()
}

impl Worn {
    /// The sheet moved on by `dt` seconds to `to`, its fastening at `root` in the world, the figure turned by `turn` meanwhile: how fast its
    /// fastest point moves against the body (standing heights a second).
    fn on(&mut self, c: &Rc<PoseCloth>, to: &Drive, (root, turn, dt): (Vec3, f32, f32), place: &Place, care: Care, scale: f32) -> f32 {
        if turn.abs() > 1e-5 {
            let all = Mat4::from_rotation_y(turn);
            self.sheet.turn(&all, &Mat4::from_rotation_y(turn * ALONG));
            self.from = self.from.turned(&all);
        }
        let (h, passes, most) = care.steps();
        self.left += dt;
        let n = ((self.left / h + 1e-3).floor() as u32).min(most);
        self.left = if care == Care::Held { 0.0 } else { (self.left - n as f32 * h).clamp(0.0, h) };
        if care == Care::Held {
            (self.from, self.root) = (to.clone(), root);
            return 0.0;
        }
        if n == 0 {
            return 0.0;
        }
        // (The world's directions in the pose's space: the figure may lie on its back or be mirrored.)
        let back = place.m.inverse();
        let up = back.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let wind = back.transform_vector3(place.wind).normalize_or_zero() * (place.wind.length() * c.feel.height());
        let moved = back.transform_vector3(root - self.root) / n as f32;
        let above = (root.y - place.ground) / scale;
        for k in 0..n {
            let d = self.from.mix(to, (k + 1) as f32 / n as f32);
            self.sheet.step(&c.grid, &d, &c.room, &c.feel, &Around { up, above, wind }, moved, h, passes);
        }
        (self.from, self.root) = (to.clone(), root);
        let fastest = self.sheet.x.iter().zip(&self.was).map(|(a, b)| a.distance_squared(*b)).fold(0.0, f32::max);
        self.was.clone_from(&self.sheet.x);
        fastest.sqrt() / (n as f32 * h) / c.feel.height().max(1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hero_and_the_nearest_are_moved_finely_the_far_lightly_the_unseen_not() {
        let mut seen: Vec<(bool, f32, f32, bool)> = (0..20).map(|i| (true, 100.0, 10.0 * i as f32, false)).collect();
        seen[19].3 = true;
        seen[3].0 = false;
        seen[4].1 = SMALL - 1.0;
        let care = care_for(&seen);
        assert_eq!(care.iter().filter(|c| **c == Care::Full).count(), FULL);
        assert_eq!((care[19], care[0], care[3], care[4]), (Care::Full, Care::Full, Care::Held, Care::Light), "the hero however far, the nearest; one unseen; one small");
        assert_eq!((care[10], care[18]), (Care::Full, Care::Light), "{care:?}");
        assert_eq!(care_for(&[]), []);
    }

    #[test]
    fn the_wind_comes_and_goes_but_never_turns_and_is_still_indoors() {
        let wind = crate::map::Wind { strength: 0.8, ..Default::default() };
        let d = wind.dir();
        let all: Vec<Vec3> = (0..200).map(|k| gust(wind, k as f32 * 0.1, 5)).collect();
        assert!(all.iter().all(|g| g.x * d.x + g.z * d.y >= 0.0 && g.y == 0.0 && g.length() < 6.0));
        assert!(all.iter().any(|g| g.distance(all[0]) > 0.3));
        assert_eq!(gust(crate::map::Wind { strength: 0.0, ..wind }, 3.0, 5), Vec3::ZERO);
    }
}
