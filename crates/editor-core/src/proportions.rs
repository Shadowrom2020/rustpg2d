//! The build of a body set by hand in the model workshop: how wide and how deep the flesh of each bone is (`ModelDef::bone_scales`), the joints where
//! they are, so every clip goes on fitting. A bone's other side goes with it ([`Workspace::build_twin`], the rule of the mirrored paste). The two bars
//! on the picked bone in the 3D view are here without a window ([`Bars`], [`Stretch`]); `studio/src/proportions.rs` draws them. A build can become a
//! model of its own on the same file ([`Workspace::build_save`]).
//!
//! Which way a bone's width and depth go is the engine's (`render::model::bone_across`): the bars show what the skin does.

use gfx::math::{Mat4, Vec2, Vec3};
use rustpg_engine::defs::{BoneScale, ModelDef};
use rustpg_engine::model::Model;
use rustpg_engine::refactor::RefKind;
use rustpg_engine::render::model::bone_across;

use crate::gimbal::{to_line, Act, Gimbal, Handle, LETTER};
use crate::workspace::Workspace;

/// The least and the most a bone's flesh is made wide or deep here, in times (the form's range; the figure kit's builds use 0.82 to 1).
pub const RANGE: (f32, f32) = (0.5, 2.0);
/// How far a bar reaches from its middle at 1, seen from the side (points of the picture); at 1.5 half as far again.
const REACH: f32 = 46.0;
/// The two bars lie so far beside the middle of the bone, one towards each end: seen level they would cover each other.
const APART: f32 = 10.0;
/// The letter lies so far beyond the bar's end.
const BEYOND: f32 = 14.0;
/// So near to a bar's end, or to its line, the pointer takes hold of it.
const NEAR: (f32, f32) = (9.0, 5.0);
/// A drag with Shift goes so much slower; one with Ctrl keeps to steps.
const FINE: f32 = 0.1;
const STEP: f32 = 0.05;

/// One of the two ways across a bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    Width,
    Depth,
}

impl Across {
    pub const ALL: [Across; 2] = [Across::Width, Across::Depth];

    pub fn label(self) -> &'static str {
        match self {
            Across::Width => "Width",
            Across::Depth => "Depth",
        }
    }

    /// A bar is told by its letter, not by its colour alone.
    pub fn letter(self) -> &'static str {
        match self {
            Across::Width => "W",
            Across::Depth => "D",
        }
    }

    /// The name of its bar as a control.
    pub fn name(self) -> String {
        format!("{} of the bone", self.label())
    }

    /// `v` as it is shown beside a drag.
    pub fn said(self, v: f32) -> String {
        format!("{} x {v:.2}", self.label())
    }

    fn of(self, b: &BoneScale) -> f32 {
        match self {
            Across::Width => b.width,
            Across::Depth => b.depth,
        }
    }
}

/// Bone `b` of a list of changed ones: "LeftArm: width x 1.2, depth x 1".
pub fn said(b: &BoneScale) -> String {
    format!("{}: width x {}, depth x {}", b.bone, short(b.width), short(b.depth))
}

/// A number as it is written: at most three decimals.
fn short(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

fn as_built(b: &BoneScale) -> bool {
    b.width == 1.0 && b.depth == 1.0
}

/// What `scales` say of `bone` together (one listed twice is widened twice, as the engine does).
pub(crate) fn of_bone(scales: &[BoneScale], bone: &str) -> BoneScale {
    let start = BoneScale { bone: bone.to_string(), width: 1.0, depth: 1.0 };
    scales.iter().filter(|b| b.bone.eq_ignore_ascii_case(bone)).fold(start, |a, b| BoneScale { width: a.width * b.width, depth: a.depth * b.depth, ..a })
}

/// `to` in the place of what `scales` say of its bone; as built it is no entry.
fn put(scales: &mut Vec<BoneScale>, to: BoneScale) {
    let at = scales.iter().position(|b| b.bone.eq_ignore_ascii_case(&to.bone));
    scales.retain(|b| !b.bone.eq_ignore_ascii_case(&to.bone));
    if !as_built(&to) {
        scales.insert(at.unwrap_or(scales.len()).min(scales.len()), to);
    }
}

/// Where the bars on a bone are in the pose shown ([`Workspace::build_grip`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildGrip {
    /// The middle of the bone, in the model's space.
    pub place: Vec3,
    /// The ways of its width, of its depth and along it, each one long.
    pub toward: [Vec3; 3],
}

/// The two bars across the picked bone as they are seen: as long as the flesh is wide and deep against how it was built, as large at every zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    seen: Gimbal,
    /// The width and the depth now.
    pub now: [f32; 2],
}

impl Bars {
    /// Through `to_picture` from `viewer`, as [`Gimbal::seen`].
    pub fn seen(to_picture: impl Fn(Vec3) -> Vec2, viewer: Vec3, grip: &BuildGrip, now: &BoneScale) -> Bars {
        Bars { seen: Gimbal::seen(to_picture, viewer, grip.place, grip.toward), now: [now.width, now.depth] }
    }

    fn way(&self, a: Across) -> Vec2 {
        self.seen.axes[a as usize].truncate()
    }

    /// Where the bar's middle is.
    pub fn middle(&self, a: Across) -> Vec2 {
        self.seen.middle + self.seen.axes[2].truncate() * if a == Across::Width { -APART } else { APART }
    }

    /// Whether the bar can be dragged as it is seen now: one that points at the viewer can't.
    pub fn usable(&self, a: Across) -> bool {
        self.seen.usable(Handle { act: Act::Move, axis: a as usize })
    }

    /// The bar's two ends, that with the letter first.
    pub fn ends(&self, a: Across) -> [Vec2; 2] {
        // (The depth's letter on the other side than the width's.)
        let side = if a == Across::Depth && self.way(a).dot(self.way(Across::Width)) > 0.0 { -1.0 } else { 1.0 };
        let to = self.way(a) * REACH * self.now[a as usize] * side;
        [self.middle(a) + to, self.middle(a) - to]
    }

    /// Where the bars that can be dragged have their letters.
    pub fn letters(&self) -> Vec<(Across, Vec2)> {
        Across::ALL.into_iter().filter(|a| self.usable(*a)).map(|a| (a, self.ends(a)[0] + (self.ends(a)[0] - self.middle(a)).normalize_or_zero() * BEYOND)).collect()
    }

    /// The bar under `p`: its letter, else an end, else its line, the nearest.
    pub fn pick(&self, p: Vec2) -> Option<Across> {
        let nearest = |far: &dyn Fn(Across) -> f32, reach: f32| Across::ALL.into_iter().filter(|a| self.usable(*a)).map(|a| (a, far(a))).filter(|x| x.1 <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let letters = self.letters();
        nearest(&|a| letters.iter().find(|l| l.0 == a).map_or(f32::MAX, |l| l.1.distance(p)), LETTER)
            .or_else(|| nearest(&|a| self.ends(a).into_iter().map(|e| e.distance(p)).fold(f32::MAX, f32::min), NEAR.0))
            .or_else(|| nearest(&|a| to_line(p, self.ends(a)), NEAR.1))
    }

    /// How many times wider (or deeper) the pointer's way `by` makes the bone, held on the side of its middle where `from` is: the end goes with the pointer.
    fn along(&self, a: Across, from: Vec2, by: Vec2) -> f32 {
        let way = self.way(a);
        if !self.usable(a) {
            return 0.0;
        }
        by.dot(way) / way.length_squared() / REACH * if (from - self.middle(a)).dot(way) < 0.0 { -1.0 } else { 1.0 }
    }
}

/// A bar being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub across: Across,
    /// The bars as they were taken hold of, and where.
    bars: Bars,
    from: Vec2,
    last: Vec2,
    raw: f32,
    /// What it comes to now.
    pub value: f32,
}

impl Stretch {
    pub fn new(across: Across, bars: Bars, from: Vec2) -> Stretch {
        let v = bars.now[across as usize];
        Stretch { across, bars, from, last: from, raw: v, value: v }
    }

    /// The pointer is at `to` now; `fine`: Shift is held, `steps`: Ctrl is. Whether the value changed.
    pub fn to(&mut self, to: Vec2, fine: bool, steps: bool) -> bool {
        if to == self.last {
            return false;
        }
        self.raw += self.bars.along(self.across, self.from, to - self.last) * if fine { FINE } else { 1.0 };
        self.last = to;
        let step = if steps { STEP } else { 0.01 };
        // (Rounded through whole hundredths: 1.15 is written as 1.15.)
        let v = ((self.raw / step).round() * step * 100.0).round() / 100.0;
        let was = std::mem::replace(&mut self.value, v.clamp(RANGE.0, RANGE.1));
        self.value != was
    }
}

impl Workspace {
    /// Model `id` and its skeleton, when its bones can be made wider: a figure, not a piece one wears (its flesh follows the figure's).
    fn build_model(&self, id: &str) -> Result<(&ModelDef, &Model), String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        if def.part.is_some() {
            return Err(format!("{id} is a piece: it follows the build of the figure that wears it"));
        }
        let m = self.assets.models.model(id).ok_or_else(|| format!("{id} isn't loaded"))?;
        if m.joints.is_empty() {
            return Err(format!("{id} has no skeleton"));
        }
        Ok((def, m))
    }

    /// Whether the bones of model `id` can be made wider or narrower here.
    pub fn build_can(&self, id: &str) -> bool {
        self.build_model(id).is_ok()
    }

    /// How wide and how deep the flesh of `bone` is now, in times (its name as the skeleton has it).
    pub fn build_now(&self, id: &str, bone: &str) -> Result<BoneScale, String> {
        let (def, m) = self.build_model(id)?;
        let a = bone_across(m, bone).ok_or_else(|| format!("{id} has no bone {bone}"))?;
        Ok(of_bone(&def.bone_scales, &m.nodes[a.node].name))
    }

    /// The bone on the other side of the body (`RightArm` of `LeftArm`): its partner in a pose pasted mirrored. None for one in the middle or without one.
    pub fn build_twin(&self, id: &str, bone: &str) -> Option<String> {
        let (_, m) = self.build_model(id).ok()?;
        crate::clipedit::other_side(m, bone_across(m, bone)?.node).map(|n| m.nodes[n].name.clone())
    }

    /// The bones of model `id` that aren't as built, in the order the definition lists them.
    pub fn build_changed(&self, id: &str) -> Vec<BoneScale> {
        let scales = self.project.db.model(id).map_or(&[][..], |d| &d.bone_scales);
        let mut out: Vec<BoneScale> = Vec::new();
        for b in scales {
            if !out.iter().any(|o| o.bone.eq_ignore_ascii_case(&b.bone)) {
                out.push(of_bone(scales, &b.bone));
            }
        }
        out.retain(|b| !as_built(b));
        out
    }

    /// The proportions model `id` had before they were first changed here since the project was opened; None: they weren't.
    pub fn build_was(&self, id: &str) -> Option<&[BoneScale]> {
        self.made.builds.get(id).map(Vec::as_slice)
    }

    /// The proportions of model `id` changed: one step.
    fn build_change(&mut self, id: &str, label: &str, change: impl FnOnce(&mut Vec<BoneScale>)) -> Result<bool, String> {
        let was = self.build_model(id)?.0.bone_scales.clone();
        let changed = self.change_model(id, label, |d, _| change(&mut d.bone_scales))?;
        if changed {
            self.made.builds.entry(id.to_string()).or_insert(was);
        }
        Ok(changed)
    }

    /// The flesh of `bone` made `value` times as wide (or deep) as it was built; with `mirror` the other side's bone is made alike. One step.
    pub fn build_set(&mut self, id: &str, bone: &str, across: Across, value: f32, mirror: bool) -> Result<String, String> {
        if !(RANGE.0..=RANGE.1).contains(&value) {
            return Err(format!("a number from {} to {} (1: as it was built)", RANGE.0, RANGE.1));
        }
        let (now, value) = (self.build_now(id, bone)?, (value * 100.0).round() / 100.0);
        let to = match across {
            Across::Width => BoneScale { width: value, ..now },
            Across::Depth => BoneScale { depth: value, ..now },
        };
        let twin = if mirror { self.build_twin(id, &to.bone) } else { None };
        let bones = twin.as_ref().map_or(to.bone.clone(), |t| format!("{} and {t}", to.bone));
        let done = format!("{bones}: {}", across.said(across.of(&to)).to_lowercase());
        let label = format!("{}: {done}", self.build_model(id)?.0.label());
        self.build_change(id, &label, |scales| {
            put(scales, to.clone());
            if let Some(bone) = twin {
                put(scales, BoneScale { bone, ..to });
            }
        })?;
        Ok(done)
    }

    /// `bone` as it was built (with `mirror` the other side's too), or every bone (None). One step.
    pub fn build_reset(&mut self, id: &str, bone: Option<&str>, mirror: bool) -> Result<String, String> {
        let name = self.build_model(id)?.0.label().to_string();
        let mut bones = Vec::new();
        if let Some(b) = bone {
            bones.push(self.build_now(id, b)?.bone);
            bones.extend(if mirror { self.build_twin(id, b) } else { None });
        }
        let done = if bones.is_empty() { "every bone as it was built".to_string() } else { format!("{} as built", bones.join(" and ")) };
        let changed = self.build_change(id, &format!("{name}: {done}"), |scales| scales.retain(|s| !bones.is_empty() && !bones.iter().any(|b| b.eq_ignore_ascii_case(&s.bone))))?;
        Ok(if changed { done } else { "It is as it was built".into() })
    }

    /// The bars on `bone` of model `id`, whose joint is at `joint` in the pose shown (`PosedJoint::place`).
    pub fn build_grip(&self, id: &str, bone: &str, joint: Mat4) -> Result<BuildGrip, String> {
        let (_, m) = self.build_model(id)?;
        let a = bone_across(m, bone).ok_or_else(|| format!("{id} has no bone {bone}"))?;
        let frame = joint * m.inverse_bind[a.joint];
        let along = if a.to_next == Vec3::ZERO { a.width.cross(a.depth) } else { a.to_next.normalize() };
        // (Hips and a chest with the shoulders on it: at the joint, not half way to one of them.)
        let one = m.joints.iter().filter(|&&j| m.nodes[j].parent == Some(a.node)).count() == 1;
        Ok(BuildGrip { place: frame.transform_point3(if one { a.at + a.to_next / 2.0 } else { a.at }), toward: [a.width, a.depth, along].map(|v| frame.transform_vector3(v).normalize_or_zero()) })
    }

    /// The name a build `new_id` of model `id` gets when none is typed: `hero_stout` of `hero` is *Stout*.
    fn build_named(&self, id: &str, new_id: &str) -> String {
        let end = new_id.strip_prefix(id).and_then(|r| r.strip_prefix(['_', '-'])).filter(|r| !r.is_empty()).unwrap_or(new_id).replace(['_', '-'], " ");
        end.chars().take(1).flat_map(char::to_uppercase).chain(end.chars().skip(1)).collect()
    }

    /// Whether the character creator offers model `id`: a race lists it, or it is playable.
    pub fn build_offered(&self, id: &str) -> bool {
        let db = &self.project.db;
        db.model(id).is_some_and(|m| m.playable) || db.races.iter().any(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| b == id))
    }

    /// *Save as a new build*: model `new_id`, called `name`, on the same file with the proportions `id` has now, everything else as *Duplicate* copies it.
    /// What names bodies names it beside `id`: the pieces that fit `id` fit it (sitting on it as on `id`), the races that list `id` list it, so the
    /// character creator offers it where it offers `id`; without `offer` they don't, and it isn't playable: only characters have it. With `leave` model
    /// `id` gets back the proportions it had before they were changed here ([`Workspace::build_was`]). One step.
    pub fn build_save(&mut self, id: &str, new_id: &str, name: &str, offer: bool, leave: bool) -> Result<String, String> {
        let def = self.build_model(id)?.0.clone();
        if def.bone_scales.is_empty() {
            return Err("no bone is changed yet: it would be the same figure again".into());
        }
        let (new_id, name) = (new_id.trim(), name.trim());
        let name = if name.is_empty() { self.build_named(id, new_id) } else { name.to_string() };
        self.duplicate_def(RefKind::Model, id, new_id)?;
        self.change_model(new_id, "", |d, _| {
            d.name = name.clone();
            d.playable &= offer;
        })?;
        let worn: Vec<String> = self.project.db.models.iter().filter(|m| m.part.as_ref().is_some_and(|p| p.fits.iter().any(|f| f == id) || p.fitted.iter().any(|f| f.body == id))).map(|m| m.id.clone()).collect();
        for piece in &worn {
            self.change_model(piece, "", |d, _| {
                let Some(p) = &mut d.part else { return };
                if p.fits.iter().any(|f| f == id) {
                    p.fits.push(new_id.to_string());
                }
                if let Some(own) = p.fitted.iter().find(|f| f.body == id).cloned() {
                    p.fitted.push(rustpg_engine::defs::PartFit { body: new_id.to_string(), ..own });
                }
            })?;
        }
        let offered = self.build_offered(id);
        let mut races = Vec::new();
        for r in self.project.db.races.iter_mut().filter(|_| offer) {
            for bodies in [&mut r.bodies_male, &mut r.bodies_female] {
                if bodies.iter().any(|b| b == id) {
                    bodies.push(new_id.to_string());
                    races.push(if r.name.is_empty() { r.id.clone() } else { r.name.clone() });
                }
            }
        }
        let was = self.made.builds.get(id).filter(|w| leave && **w != def.bone_scales).cloned();
        let back = was.is_some();
        match was {
            Some(was) => drop(self.change_model(id, "", |d, _| d.bone_scales = was)?),
            // (What it is now is how it is meant to be.)
            None => drop(self.made.builds.insert(id.to_string(), def.bone_scales.clone())),
        }
        let label = def.label().to_string();
        self.begin(&format!("New build of {label}: {name}"));
        let mut said = vec![format!("{name} ({new_id}) is a model of its own")];
        if !worn.is_empty() {
            said.push(format!("it can wear all that {label} can ({})", crate::words::count_of(worn.len(), "piece")));
        }
        if !offer && offered {
            said.push("the character creator doesn't offer it".into());
        } else if !races.is_empty() {
            said.push(format!("the character creator offers it with {label} ({})", races.join(", ")));
        } else if def.playable {
            said.push("the character creator offers it".into());
        }
        if back {
            said.push(format!("{label} ({id}) is as it was"));
        }
        Ok(said.join("; "))
    }

    /// The proportions of model `id` for scripts: `build=N [width=N depth=N]` (the bones changed, then the picked one's numbers); empty for what has none.
    pub fn build_status(&self, id: &str, bone: Option<&str>) -> String {
        if !self.build_can(id) {
            return String::new();
        }
        let now = bone.and_then(|b| self.build_now(id, b).ok()).map_or(String::new(), |b| format!(" width={} depth={}", short(b.width), short(b.depth)));
        format!("build={}{now}", self.build_changed(id).len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipedit::tests::hero;
    use rustpg_engine::defs::{Appearance, ModelPart, PartFit};
    use rustpg_engine::render::model::{ClipOf, Models, Orbit};

    fn scales(ws: &Workspace, id: &str) -> Vec<(String, f32, f32)> {
        ws.project.db.model(id).unwrap().bone_scales.iter().map(|b| (b.bone.clone(), b.width, b.depth)).collect()
    }

    fn undo(ws: &mut Workspace) {
        ws.run_line("edit.undo").unwrap();
        ws.history_frame(None);
    }

    /// Set, mirrored, put back: one step each, and the loaded model has it at once.
    #[test]
    fn a_bone_is_made_wider_with_its_other_side_step_by_step() {
        let (mut ws, dir) = hero("build-set");
        assert_eq!((ws.build_twin("hero", "LeftArm").as_deref(), ws.build_twin("hero", "rightforearm").as_deref(), ws.build_twin("hero", "Spine01")), (Some("RightArm"), Some("LeftForeArm"), None));
        assert_eq!(ws.build_status("hero", Some("LeftArm")), "build=0 width=1 depth=1");
        assert_eq!(ws.build_set("hero", "LeftArm", Across::Width, 1.3, true).unwrap(), "LeftArm and RightArm: width x 1.30");
        ws.history_frame(None);
        ws.build_set("hero", "leftarm", Across::Depth, 1.2, false).unwrap();
        ws.history_frame(None);
        assert_eq!(scales(&ws, "hero"), [("LeftArm".into(), 1.3, 1.2), ("RightArm".into(), 1.3, 1.0)]);
        assert_eq!(ws.assets.models.def("hero").unwrap().bone_scales, ws.project.db.model("hero").unwrap().bone_scales, "the loaded model has it");
        ws.build_set("hero", "Spine01", Across::Width, 0.9, true).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.build_status("hero", Some("LeftArm")), "build=3 width=1.3 depth=1.2");
        // Mirrored again: the other side is made alike.
        ws.build_set("hero", "LeftArm", Across::Width, 1.4, true).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.build_now("hero", "RightArm").unwrap(), BoneScale { bone: "RightArm".into(), width: 1.4, depth: 1.2 });
        // Each was one step.
        undo(&mut ws);
        assert_eq!(scales(&ws, "hero")[..2], [("LeftArm".into(), 1.3, 1.2), ("RightArm".into(), 1.3, 1.0)]);
        ws.build_reset("hero", Some("RightArm"), true).unwrap();
        ws.history_frame(None);
        assert_eq!(scales(&ws, "hero"), [("Spine01".into(), 0.9, 1.0)]);
        undo(&mut ws);
        assert_eq!(scales(&ws, "hero").len(), 3);
        ws.build_reset("hero", None, true).unwrap();
        ws.history_frame(None);
        assert!(scales(&ws, "hero").is_empty() && ws.build_reset("hero", None, true).unwrap() == "It is as it was built");
        for _ in 0..4 {
            undo(&mut ws);
        }
        assert!(scales(&ws, "hero").is_empty(), "back at the beginning");
        // One set to 1 again is no entry; what can't be is said.
        ws.build_set("hero", "Hips", Across::Depth, 1.1, true).unwrap();
        ws.build_set("hero", "Hips", Across::Depth, 1.0, true).unwrap();
        assert!(scales(&ws, "hero").is_empty());
        assert!(ws.build_set("hero", "Hips", Across::Depth, 0.2, true).unwrap_err().contains("0.5 to 2") && ws.build_set("hero", "Hips", Across::Width, f32::NAN, true).is_err());
        assert!(ws.build_set("hero", "Tail", Across::Width, 1.2, true).unwrap_err().contains("no bone Tail"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A build of its own: the numbers go there, the pieces, their own fits and the races follow, the first is as it was; all of it one step.
    #[test]
    fn a_build_is_saved_as_a_model_of_its_own_and_the_first_is_as_it_was() {
        let (mut ws, dir) = hero("build-save");
        let own = PartFit { body: "hero".into(), scale: 1.1, ..Default::default() };
        let hat = ModelPart { slot: "headwear".into(), fits: vec!["hero".into()], fitted: vec![own.clone()], ..Default::default() };
        let db = &mut ws.project.db;
        db.models.push(ModelDef { part: Some(hat), ..ModelDef::new("hat", "models/human_m.glb") });
        db.races.push(rustpg_engine::races::RaceDef { bodies_male: vec!["hero".into()], ..rustpg_engine::races::RaceDef::fresh("human") });
        let body = db.models.iter_mut().find(|m| m.id == "hero").unwrap();
        (body.playable, body.name, body.parts) = (true, "Slim".into(), vec!["hat".into()]);
        body.bone_scales = vec![BoneScale { bone: "neck".into(), width: 0.9, depth: 0.9 }];
        db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.meta_edit(RefKind::Model, "hero", |m| m.tags = vec!["people".into()]);
        ws.history_frame(None);
        let before = ws.project.db.clone();
        ws.build_set("hero", "LeftArm", Across::Width, 1.3, true).unwrap();
        ws.history_frame(None);
        ws.build_set("hero", "Spine02", Across::Depth, 1.2, true).unwrap();
        ws.history_frame(None);
        let changed = ws.project.db.clone();
        assert!(ws.build_save("hero", "hat", "", true, true).unwrap_err().contains("exists") && ws.build_save("hero", "two words", "", true, true).is_err() && ws.build_save("hat", "x", "", true, true).unwrap_err().contains("piece"));
        assert_eq!(ws.project.db, changed, "a refused one changes nothing");
        let said = ws.build_save("hero", "hero_stout", "", true, true).unwrap();
        ws.history_frame(None);
        assert_eq!(said, "Stout (hero_stout) is a model of its own; it can wear all that Slim can (1 piece); the character creator offers it with Slim (New race); Slim (hero) is as it was");
        let db = &ws.project.db;
        assert_eq!(*db.model("hero_stout").unwrap(), ModelDef { id: "hero_stout".into(), name: "Stout".into(), ..changed.model("hero").unwrap().clone() });
        assert_eq!(db.model("hero"), before.model("hero"));
        let hat = db.model("hat").unwrap().part.as_ref().unwrap();
        assert_eq!((hat.fits.as_slice(), hat.fitted.as_slice()), (&["hero".to_string(), "hero_stout".into()][..], &[own.clone(), PartFit { body: "hero_stout".into(), ..own }][..]));
        assert_eq!(db.races[0].bodies_male, ["hero", "hero_stout"]);
        // One step back, one step forth.
        undo(&mut ws);
        assert_eq!(ws.project.db, changed);
        ws.run_line("edit.redo").unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.model("hero_stout").is_some() && ws.project.db.model("hero") == before.model("hero"));
        // Changed again and saved with the first keeping it.
        ws.build_set("hero", "Hips", Across::Width, 1.2, true).unwrap();
        ws.history_frame(None);
        ws.build_save("hero", "hero_wide", "Wide in the hips", true, false).unwrap();
        assert!(ws.project.db.model("hero").unwrap().bone_scales == ws.project.db.model("hero_wide").unwrap().bone_scales && ws.project.db.model("hero_wide").unwrap().name == "Wide in the hips");
        assert_eq!(ws.build_was("hero").unwrap().len(), 2, "from here on that is how it was");
        // Not offered: no race lists it, it isn't playable, and it wears all the first can.
        let said = ws.build_save("hero", "hero_smith", "", false, false).unwrap();
        ws.history_frame(None);
        let db = &ws.project.db;
        assert!(said == "Smith (hero_smith) is a model of its own; it can wear all that Slim can (1 piece); the character creator doesn't offer it", "{said}");
        assert!(!db.model("hero_smith").unwrap().playable && !ws.build_offered("hero_smith") && ws.build_offered("hero_wide") && !db.races[0].bodies_male.iter().any(|b| b == "hero_smith"));
        assert!(db.model("hat").unwrap().part.as_ref().unwrap().fits.iter().any(|f| f == "hero_smith") && db.model("hero").unwrap().playable);
        ws.build_reset("hero", None, true).unwrap();
        assert!(ws.build_save("hero", "x", "", true, true).unwrap_err().contains("no bone is changed"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn bars(ws: &Workspace, view: Orbit, clip: ClipOf, bone: &str) -> Bars {
        let look = Appearance { model: "hero".into(), ..Default::default() };
        let pose = ws.assets.models.clip_pose(&ws.project.db, &look, clip, 0.3).unwrap();
        let grip = ws.build_grip("hero", bone, pose.joints.iter().find(|j| j.name == bone).unwrap().place).unwrap();
        assert!(grip.toward[0].dot(grip.toward[1]).abs() < 1e-3 && grip.toward[0].dot(grip.toward[2]).abs() < 1e-3 && grip.toward.iter().all(|t| (t.length() - 1.0).abs() < 1e-3), "{bone}: {grip:?}");
        Bars::seen(pose.to_picture(&view, Vec2::new(440.0, 380.0)), view.to_viewer(), &grip, &ws.build_now("hero", bone).unwrap())
    }

    /// The bars lie across the bone from every side and in every pose, each taken hold of at its letter and both ends; the end dragged stays under the
    /// pointer; one that points at the viewer is left alone.
    #[test]
    fn the_bars_are_across_the_bone_and_follow_the_pointer() {
        let (mut ws, dir) = hero("build-bars");
        for bone in ["LeftArm", "Spine01", "RightUpLeg", "Hips", "Head", "LeftHand"] {
            for (yaw, elevation) in [(0.0, 0.0), (45.0, 0.0), (-40.0, 0.0), (30.0, 30.0), (135.0, 60.0), (90.0, 5.0)] {
                for clip in [ClipOf::Rest, ClipOf::Named("Walking")] {
                    let view = Orbit { yaw, elevation, ..Default::default() };
                    let b = bars(&ws, view, clip, bone);
                    assert!(Across::ALL.iter().any(|a| b.usable(*a)), "{bone} {yaw} {elevation}");
                    for (a, at) in b.letters() {
                        assert_eq!(b.pick(at), Some(a), "{bone} {yaw} {elevation}: {b:?}");
                        let end = b.ends(a)[1];
                        assert!(b.pick(end).is_some());
                        for from in b.ends(a) {
                            // Out by a quarter of the way from the middle: a quarter wider.
                            let mut s = Stretch::new(a, b, from);
                            assert!(s.to(from + (from - b.middle(a)) * 0.25, false, false) && s.value == 1.25, "{bone} {yaw} {elevation} {a:?}: {}", s.value);
                        }
                    }
                }
            }
        }
        let side = bars(&ws, Orbit { yaw: 90.0, elevation: 0.0, ..Default::default() }, ClipOf::Rest, "Spine01");
        assert!(!side.usable(Across::Width) && side.usable(Across::Depth) && side.letters().len() == 1 && !Stretch::new(Across::Width, side, Vec2::ZERO).to(Vec2::splat(50.0), false, false));
        // Finely, in steps, and no further than the range; a wider bone has a longer bar.
        let front = bars(&ws, Orbit { yaw: 0.0, elevation: 0.0, ..Default::default() }, ClipOf::Rest, "Spine01");
        let (from, out) = (front.ends(Across::Width)[0], (front.ends(Across::Width)[0] - front.middle(Across::Width)) * 0.4);
        let drag = |fine, steps| {
            let mut s = Stretch::new(Across::Width, front, from);
            s.to(from + out, fine, steps);
            s.value
        };
        assert_eq!((drag(false, false), drag(true, false), drag(false, true)), (1.4, 1.04, 1.4));
        let mut s = Stretch::new(Across::Width, front, from);
        s.to(from + out * 0.55, false, true);
        assert_eq!(s.value, 1.2);
        s.to(from + out * 20.0, false, false);
        assert_eq!(s.value, 2.0);
        ws.build_set("hero", "Spine01", Across::Width, 1.5, true).unwrap();
        let wide = bars(&ws, Orbit { yaw: 0.0, elevation: 0.0, ..Default::default() }, ClipOf::Rest, "Spine01");
        let long = |b: &Bars| b.ends(Across::Width)[0].distance(b.ends(Across::Width)[1]);
        assert!((long(&wide) / long(&front) - 1.5).abs() < 1e-3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
