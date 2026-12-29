//! A 3D model looked over, for the model workshop: what the game needs of it (a small palette, a skeleton, a clip for each animation every figure plays), what is
//! missing, and the fixes: an animation given a clip of its files, the clips guessed from
//! their names, a rig template for a model without a skeleton.

use rustpg_engine::defs::{ClipMap, ModelDef};
use rustpg_engine::refactor::RefKind;

use crate::filestamp::FileStamp;
use crate::workspace::Workspace;

/// The animations every figure plays.
pub const BASE: [&str; 4] = ["walk", "idle", "attack", "hurt"];

/// Animations a figure can have besides: falling when defeated, work, rest, weapon stances, sneaking,
/// what it holds ([`rustpg_engine::model::HELD_ANIMS`]).
pub const EXTRAS: [&str; 26] = [
    "die", "sit", "sleep", "fish", "farm", "craft", "chop", "mine", "sweep", "knead", "read", "attack_1h", "attack_2h", "attack_thrust", "attack_bow", "attack_cast", "attack_unarmed", "idle_1h", "idle_2h", "block_shield",
    "block_weapon", "sneak", "carry", "walk_carry", "rest_spear", "walk_spear",
];

/// What is known of a model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// Why it isn't loaded (its file is missing or no model); everything else is empty then.
    pub error: Option<String>,
    /// What the check found: whether it is a problem, and the line.
    pub lines: Vec<(bool, String)>,
    /// The clips its files hold (a fitted rig template's for a model without a skeleton):
    /// name and seconds.
    pub clips: Vec<(String, f32)>,
    /// It has a skeleton of its own.
    pub rigged: bool,
    /// It is a piece worn by other models (it has no animations of its own).
    pub piece: bool,
    /// The animations of [`BASE`] that have no clip (of a figure's model: nobody asks a chest's for them).
    pub missing: Vec<String>,
}

impl Checked {
    pub fn problems(&self) -> usize {
        self.lines.iter().filter(|l| l.0).count() + self.error.is_some() as usize
    }
}

/// The clip of `clips` an animation most likely plays, by the clips' names.
pub fn guess_for(anim: &str, clips: &[(String, f32)]) -> Option<ClipMap> {
    let names: Vec<String> = clips.iter().map(|c| c.0.clone()).collect();
    rustpg_engine::model::guess_clips(&names).into_iter().find(|c| c.anim == anim)
}

/// The bone a click at `at` means: `joints` = each joint's parent and its place in the picture. A bone runs from its
/// joint to the joints under it (a last one is a point); the nearest one no further than `within`.
pub fn nearest_bone(joints: &[(Option<usize>, [f32; 2])], at: [f32; 2], within: f32) -> Option<usize> {
    let away = |a: [f32; 2], b: [f32; 2]| {
        let (d, to) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
        let long = d[0] * d[0] + d[1] * d[1];
        // (Not quite to its end: there the next bone begins, and a click on a joint means the bone it turns.)
        let t = if long > 0.0 { ((to[0] * d[0] + to[1] * d[1]) / long).clamp(0.0, 0.85) } else { 0.0 };
        (to[0] - d[0] * t).hypot(to[1] - d[1] * t)
    };
    let mut best: Option<(f32, usize)> = None;
    for (k, (parent, p)) in joints.iter().enumerate() {
        let bone = parent.and_then(|q| Some((away(joints.get(q)?.1, *p), q)));
        for (d, owner) in [Some((away(*p, *p), k)), bone].into_iter().flatten() {
            if d <= within && best.is_none_or(|b| d < b.0) {
                best = Some((d, owner));
            }
        }
    }
    best.map(|b| b.1)
}

/// The models looked over, by id: what each was looked over as, and what was found.
#[derive(Default)]
pub(crate) struct Kept(std::cell::RefCell<std::collections::HashMap<String, (LookedAt, Checked)>>);

/// What a check of a model goes by: its definition and those of the models it wears, fits or has its skeleton from (`None`: not
/// there), each as the project has it and as it is loaded; whether it is a figure; its files as they were; how often all art was read again.
#[derive(PartialEq)]
struct LookedAt {
    figure: bool,
    defs: Vec<(Option<ModelDef>, Option<ModelDef>)>,
    files: Vec<(std::path::PathBuf, FileStamp, u64)>,
    generation: u64,
}

impl LookedAt {
    fn still(&self) -> bool {
        self.files.iter().all(|(p, s, said)| s.still(p) && rustpg_engine::sys::changes_of(p).1 == *said)
    }
}

impl Workspace {
    /// Model `id` looked over (it must be loaded: the editor has a graphics adapter). Reading and measuring its file takes
    /// milliseconds: done again only when its files or the definitions it goes by changed.
    pub fn model_checked(&self, id: &str) -> Checked {
        let db = &self.project.db;
        let Some(def) = db.model(id) else { return self.look_model_over(id) };
        let (part, rig) = (def.part.iter().flat_map(|p| p.fits.iter()), def.rig.iter().map(|r| &r.template));
        // (One of the others not loaded yet is loaded by the check: it is looked over again then.)
        let models = &self.assets.models;
        let loaded = |id: &str| models.is_loaded(id).then(|| models.def(id).cloned()).flatten();
        let defs: Vec<_> = std::iter::once(&def.id).chain(&def.parts).chain(part).chain(rig).map(|id| (db.model(id).cloned(), loaded(id))).collect();
        // (Loaded by now, or it isn't one for the check either.)
        let figure = self.is_figure(id).unwrap_or(true);
        let generation = self.assets.generation;
        if let Some((as_was, c)) = self.checked.0.borrow().get(id) {
            if as_was.generation == generation && as_was.figure == figure && as_was.defs == defs && as_was.still() {
                return c.clone();
            }
        }
        let files = def.files().map(|f| self.project.root.join(f)).map(|p| (p.clone(), FileStamp::of(&p), rustpg_engine::sys::changes_of(&p).1)).collect();
        let found = self.look_model_over(id);
        // (Why one didn't load isn't kept: it may be loaded the next time.)
        if found.error.is_none() {
            self.checked.0.borrow_mut().insert(id.to_string(), (LookedAt { figure, defs, files, generation }, found.clone()));
        }
        found
    }

    fn look_model_over(&self, id: &str) -> Checked {
        let db = &self.project.db;
        let Some(def) = db.model(id) else { return Checked { error: Some(format!("there is no model \"{id}\"")), ..Default::default() } };
        let models = &self.assets.models;
        let figure = self.is_figure(id).unwrap_or(true);
        let (Some(lines), Some(info)) = (models.check(db, id, figure), models.info(id)) else {
            let why = models.error_of(id).unwrap_or_else(|| format!("{} isn't loaded", def.file));
            return Checked { error: Some(why), ..Default::default() };
        };
        let piece = def.part.is_some();
        let mut lines: Vec<(bool, String)> = lines.into_iter().map(|l| match l.strip_prefix("! ") {
            Some(p) => (true, p.to_string()),
            None => (false, l),
        }).collect();
        // What an import mends (`model::mend`): found in the file, mended when it is imported again.
        if let Ok((_, found)) = std::fs::read(self.project.root.join(&def.file)).map_err(anyhow::Error::from).and_then(|b| rustpg_engine::model::mend(&b)) {
            lines.extend(found.into_iter().map(|f| (true, format!("{}: {f} when the file is imported again", def.file).replace("; that space holds", "; that space would hold").replace("; they take", "; they would take"))));
        }
        let missing = if !figure { Vec::new() } else { BASE.iter().filter(|a| def.clip_of(a).is_none_or(|c| !info.clips.iter().any(|k| k.0 == c.clip))).map(|a| a.to_string()).collect() };
        Checked { error: None, lines, clips: info.clips, rigged: info.rigged, piece, missing }
    }

    /// Every 3D model and item model of the project read from its files once, side by side, and
    /// let go of at once (`Models::check_all`; one loaded already is taken as it is): what doesn't
    /// load, a line each, or that all do. The editor loads a model when it is first shown, so a
    /// broken one is otherwise found where it shows.
    pub fn check_models(&mut self) -> String {
        let root = self.project.root.clone();
        let read = |rel: &str| rustpg_engine::sys::read(&root.join(rel));
        let stamp = |rel: &str| rustpg_engine::render::shared::stamp(&root.join(rel));
        let failed = rustpg_engine::render::model::Models::check_all(&self.project.db, &read, &stamp, rustpg_engine::threads::threads_now());
        // (What was read and let go of goes back to the system.)
        rustpg_engine::sys::give_back_memory();
        // (The Problems page names the props drawn by a model found broken here.)
        self.assets.models.note_errors(&failed);
        let n = self.project.db.models.len();
        let said = if failed.is_empty() { format!("All {} and the items' models load", crate::words::count_of(n, "3D model")) } else { format!("{} of {} and the items' models don't load:\n{}", failed.len(), crate::words::count_of(n, "3D model"), failed.join("\n")) };
        self.set_status(said.lines().next().unwrap_or_default().to_string());
        said
    }

    /// The models a model without a skeleton can take one from: the rig templates (`rig_…`),
    /// then the figures players can be. Id and name.
    pub fn rig_templates(&self) -> Vec<(String, String)> {
        let db = &self.project.db;
        // (Whether each has a skeleton is known from it loaded: those not loaded yet side by side.)
        let candidates: Vec<rustpg_engine::render::model::Need> = db.models.iter().filter(|m| m.part.is_none() && m.rig.is_none() && (m.id.starts_with("rig_") || m.playable)).map(|m| rustpg_engine::render::model::Need::Model(m.id.clone())).collect();
        if !self.assets.models.all_loaded(&candidates) {
            self.assets.models.need(&candidates);
        }
        let usable = |m: &&ModelDef| m.part.is_none() && m.rig.is_none() && self.assets.models.info(&m.id).is_none_or(|i| i.rigged);
        let named = |m: &ModelDef| (m.id.clone(), if m.name.is_empty() { m.id.clone() } else { m.name.clone() });
        let mut out: Vec<(String, String)> = db.models.iter().filter(|m| m.id.starts_with("rig_")).filter(usable).map(named).collect();
        out.extend(db.models.iter().filter(|m| m.playable && !m.id.starts_with("rig_")).filter(usable).map(named));
        out
    }

    pub(crate) fn change_model(&mut self, id: &str, label: &str, change: impl FnOnce(&mut ModelDef, &rustpg_engine::defs::Database)) -> Result<bool, String> {
        let old = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?.clone();
        let mut new = old.clone();
        change(&mut new, &self.project.db);
        if new == old {
            return Ok(false);
        }
        // (Joints of the same rig template moved are fitted again from what is kept: no files read.)
        let template = |d: &ModelDef| d.rig.as_ref().map(|r| r.template.clone());
        let files = (new.file != old.file, template(&new) != template(&old), new.clip_files != old.clip_files, new.shared_clips != old.shared_clips || new.texture != old.texture) != (false, false, false, false);
        let value = serde_json::to_value(&new).map_err(|e| e.to_string())?;
        self.set_def_value(RefKind::Model, id, value)?;
        let kept = self.assets.models.set_def(&new);
        let files = files || ((new.rig != old.rig || new.sway != old.sway) && !kept);
        self.begin(label);
        // (Another skeleton or other files: read again. Anything else the loaded model takes as it is.)
        if files && self.gpu != crate::Gpu::No {
            self.reload_assets();
        }
        self.stale = true;
        Ok(true)
    }

    /// Animation `anim` of model `id` plays `clip` (a clip of its files), or none any more
    /// (`None`: one of the four every figure plays is then missing, another is gone). One step.
    pub fn model_play(&mut self, id: &str, anim: &str, clip: Option<&str>) -> Result<(), String> {
        let anim = crate::clipedit::anim_name(anim);
        if anim.is_empty() {
            return Err("which animation?".into());
        }
        let name = self.project.db.model(id).map_or(id.to_string(), |m| if m.name.is_empty() { id.to_string() } else { m.name.clone() });
        let label = match clip {
            Some(c) => format!("{name}: {anim} plays {c}"),
            None => format!("{name}: {anim} plays nothing"),
        };
        // (Another clip: one made in the editor plays as it was made, a file's own is turned to the front. The same one: as it is.)
        let made = clip.is_some_and(|c| self.made_clips(id).iter().any(|m| m == c));
        self.change_model(id, &label, |d, _| match clip {
            None => d.clips.retain(|c| c.anim != anim),
            Some(clip) => match d.clips.iter_mut().find(|c| c.anim == anim) {
                Some(c) if c.clip == clip => {}
                Some(c) => (c.clip, c.as_made) = (clip.to_string(), made),
                None => d.clips.push(ClipMap { anim: anim.clone(), clip: clip.to_string(), fps: if anim.starts_with("idle") { 8.0 } else { 12.0 }, hit: None, as_made: made }),
            },
        })?;
        Ok(())
    }

    /// *Keep as made*: whether animation `anim` of model `id` plays its clip as it was made, not turned to face the front. One step.
    pub fn model_as_made(&mut self, id: &str, anim: &str, on: bool) -> Result<(), String> {
        if self.project.db.model(id).is_some_and(|d| !d.clips.iter().any(|c| c.anim == anim)) {
            return Err(format!("{id} has no clip for {anim}"));
        }
        let label = format!("{id}: {anim} {}", if on { "keeps its clip as made" } else { "is turned to the front" });
        self.change_model(id, &label, |d, _| {
            if let Some(c) = d.clips.iter_mut().find(|c| c.anim == anim) {
                c.as_made = on;
            }
        })?;
        Ok(())
    }

    /// How many frames a second animation `anim` of model `id` is drawn with.
    pub fn model_fps(&mut self, id: &str, anim: &str, fps: f32) -> Result<(), String> {
        let label = format!("Change how fast {id} plays {anim}");
        self.change_model(id, &label, |d, _| {
            if let Some(c) = d.clips.iter_mut().find(|c| c.anim == anim) {
                c.fps = fps.clamp(1.0, 60.0);
            }
        })?;
        Ok(())
    }

    /// Gives every animation of [`BASE`] and [`EXTRAS`] that has no clip the clip its name
    /// suggests (a clip called "Walking" for walk). One step; returns the animations mapped.
    pub fn model_guess(&mut self, id: &str) -> Result<Vec<String>, String> {
        let checked = self.model_checked(id);
        if let Some(e) = checked.error {
            return Err(e);
        }
        let mut mapped = Vec::new();
        let (clips, made) = (checked.clips, self.made_clips(id));
        let name = self.project.db.model(id).map_or(id.to_string(), |m| if m.name.is_empty() { id.to_string() } else { m.name.clone() });
        self.change_model(id, &format!("{name}: animations from its clips' names"), |d, _| {
            for anim in BASE.iter().chain(EXTRAS.iter()) {
                if d.clip_of(anim).is_some_and(|c| clips.iter().any(|k| k.0 == c.clip)) {
                    continue;
                }
                if let Some(mut g) = guess_for(anim, &clips) {
                    g.as_made = made.contains(&g.clip);
                    d.clips.retain(|c| c.anim != *anim);
                    mapped.push(format!("{anim}={}", g.clip));
                    d.clips.push(g);
                }
            }
        })?;
        Ok(mapped)
    }

    /// A rig template for model `id` ("" = none), and how far it is turned first to face the
    /// front (`None`: as it is). One step; the model is read again.
    pub fn model_rig(&mut self, id: &str, template: &str, turn: Option<f32>) -> Result<(), String> {
        let template = if template == "-" { "" } else { template };
        if !template.is_empty() {
            if template == id {
                return Err("a model can't be its own rig template".into());
            }
            self.project.db.model(template).ok_or_else(|| format!("there is no model \"{template}\" to take a skeleton from"))?;
            if self.assets.models.info(template).is_some_and(|i| !i.rigged) {
                return Err(format!("{template} has no skeleton of its own"));
            }
            if self.assets.models.info(id).is_some_and(|i| i.rigged) {
                return Err(format!("{id} has its own skeleton: rig templates are for models without one"));
            }
        }
        let name = self.project.db.model(id).map_or(id.to_string(), |m| if m.name.is_empty() { id.to_string() } else { m.name.clone() });
        let label = if template.is_empty() { format!("{name}: no rig template") } else { format!("{name}: the skeleton of {template}") };
        self.change_model(id, &label, |d, db| {
            let same = d.rig.as_ref().map_or("", |r| r.template.as_str()) == template;
            if !same {
                crate::models::choose_template(d, db, template);
            }
            if let (Some(rig), Some(turn)) = (&mut d.rig, turn) {
                rig.turn = turn.rem_euclid(360.0);
            }
        })?;
        Ok(())
    }

    /// The joints of model `id`'s rig template, by name, in the skeleton's order (empty without
    /// a template, or while the template isn't loaded).
    pub fn rig_joints(&self, id: &str) -> Vec<String> {
        let Some(rig) = self.project.db.model(id).and_then(|m| m.rig.as_ref()) else { return Vec::new() };
        self.assets.models.info(&rig.template).map(|i| i.bones).unwrap_or_default()
    }

    /// Model `id` is shown `height` world pixels tall (its `height`: a figure's standing height,
    /// a prop's model as high as that; every prop and character showing it changes with it),
    /// 4 to 1024. The loaded model takes it at once, no files read. One step (`Ok(false)`: it
    /// was that tall already).
    pub fn model_height(&mut self, id: &str, height: f32) -> Result<bool, String> {
        if !height.is_finite() || !(4.0..=1024.0).contains(&height) {
            return Err(format!("a model is 4 to 1024 pixels tall, not {height}"));
        }
        let name = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?.label().to_string();
        self.change_model(id, &format!("{name}: its size"), |d, _| d.height = height)
    }

    /// The loaded models follow their definitions after an undo or a redo (a height, joints,
    /// clips changed and taken back): what changed is taken without reading files.
    pub(crate) fn sync_models(&mut self) {
        let mut again = false;
        for d in &self.project.db.models {
            // (One not loaded yet only learns its definition: it loads with it when it is shown.
            // Asking it here would load every model of the project.)
            if !self.assets.models.is_loaded(&d.id) {
                self.assets.models.set_def(d);
                continue;
            }
            let Some(was) = self.assets.models.def(&d.id).cloned() else { continue };
            let cloth = self.other_cloth(d);
            again |= !self.assets.models.set_def(d) && cloth;
            if self.assets.models.def(&d.id) != Some(&was) {
                self.stale = true;
            }
        }
        if again && self.gpu != crate::Gpu::No {
            self.reload_assets();
        }
    }

    /// Whether `new` differs from the loaded model's definition in its cloth: a sheet is laid over the mesh when the model is read, so
    /// one laid otherwise is read again at once (no path is being typed).
    pub(crate) fn other_cloth(&self, new: &ModelDef) -> bool {
        self.assets.models.is_loaded(&new.id) && self.assets.models.def(&new.id).is_some_and(|d| d.sway != new.sway && d.file == new.file)
    }

    /// Joint `joint` of model `id`'s rig template moved by `offset` (x right, y up, z front; in
    /// parts of the model's height) from where the fit puts it; `None` or no move = where the
    /// fit puts it again. One step; the model is fitted again at once.
    pub fn model_joint(&mut self, id: &str, joint: &str, offset: Option<[f32; 3]>) -> Result<(), String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        let Some(rig) = &def.rig else { return Err(format!("{id} has no rig template: its joints are its own")) };
        let joints = self.rig_joints(id);
        // (One moved before that the template doesn't have any more can still be put back.)
        let moved = rig.joints.iter().any(|j| j.joint == joint);
        // (While the template isn't loaded its joints aren't known: the name is taken as it is.)
        if !moved && !joints.is_empty() && !joints.iter().any(|j| j == joint) {
            return Err(format!("the rig template {} has no joint \"{joint}\"", rig.template));
        }
        let offset = offset.filter(|o| o.iter().any(|v| *v != 0.0));
        let name = def.label().to_string();
        let label = match offset {
            Some(_) => format!("{name}: the joint {joint} moved"),
            None => format!("{name}: the joint {joint} where the fit puts it"),
        };
        self.change_model(id, &label, |d, _| {
            let Some(rig) = &mut d.rig else { return };
            match (rig.joints.iter_mut().find(|j| j.joint == joint), offset) {
                (Some(j), Some(o)) => j.offset = o,
                (None, Some(o)) => rig.joints.push(rustpg_engine::defs::JointNudge { joint: joint.to_string(), offset: o }),
                (_, None) => rig.joints.retain(|j| j.joint != joint),
            }
        })?;
        Ok(())
    }

    /// *Mirror*: every left joint's move (a name with `_L`, `.L`, `Left`, `_l`…) given to the right
    /// joint of the same name, across turned the other way; a right joint whose left one isn't
    /// moved is put back. One step; how many joints it changed.
    pub fn model_joints_mirror(&mut self, id: &str) -> Result<usize, String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        let Some(rig) = def.rig.clone() else { return Err(format!("{id} has no rig template: its joints are its own")) };
        let mut names = self.rig_joints(id);
        for j in &rig.joints {
            if !names.contains(&j.joint) {
                names.push(j.joint.clone());
            }
        }
        let pairs: Vec<(String, String)> = names.iter().filter_map(|l| right_of(l).filter(|r| names.contains(r)).map(|r| (l.clone(), r))).collect();
        if pairs.is_empty() {
            return Err(format!("the rig template {} has no joints named left and right", rig.template));
        }
        let name = def.label().to_string();
        let mut joints = rig.joints.clone();
        let mut n = 0;
        for (l, r) in &pairs {
            let want = joints.iter().find(|j| j.joint == *l).map(|j| [-j.offset[0], j.offset[1], j.offset[2]]);
            let have = joints.iter().find(|j| j.joint == *r).map(|j| j.offset);
            if want == have {
                continue;
            }
            n += 1;
            joints.retain(|j| j.joint != *r);
            if let Some(o) = want {
                joints.push(rustpg_engine::defs::JointNudge { joint: r.clone(), offset: o });
            }
        }
        self.change_model(id, &format!("{name}: the left joints mirrored to the right"), |d, _| {
            if let Some(rig) = &mut d.rig {
                rig.joints = joints;
            }
        })?;
        Ok(n)
    }

    /// Where in the clip of animation `anim` of model `id` the blow lands (0..1; `None` = the
    /// usual [`rustpg_engine::defs::DEFAULT_HIT`]). One step.
    pub fn model_hit(&mut self, id: &str, anim: &str, hit: Option<f32>) -> Result<(), String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        if def.clip_of(anim).is_none() {
            return Err(format!("{id} plays no clip for {anim}"));
        }
        let hit = hit.map(|h| (h * 100.0).round().clamp(5.0, 95.0) / 100.0);
        let label = format!("{}: where the blow of {anim} lands", def.label());
        self.change_model(id, &label, |d, _| {
            if let Some(c) = d.clips.iter_mut().find(|c| c.anim == anim) {
                c.hit = hit;
            }
        })?;
        Ok(())
    }

    /// The texture colour `color` of model `id` made part of colour feature `feature` (a new one
    /// when it has none of that name), taken out of any other; `None` = out of every feature (a
    /// feature left without colours goes). One step.
    pub fn model_feature_color(&mut self, id: &str, color: [u8; 3], feature: Option<&str>) -> Result<String, String> {
        let def = self.project.db.model(id).ok_or_else(|| format!("there is no model \"{id}\""))?;
        let feature = feature.map(|f| f.trim().to_lowercase().replace(' ', "_")).filter(|f| !f.is_empty());
        let hex = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
        let label = match &feature {
            Some(f) => format!("{}: {hex} is part of {f}", def.label()),
            None => format!("{}: {hex} is no colour feature's", def.label()),
        };
        let said = label.clone();
        self.change_model(id, &label, |d, _| {
            for f in &mut d.features {
                f.shades.retain(|s| *s != color);
            }
            if let Some(name) = &feature {
                match d.features.iter_mut().find(|f| f.name == *name) {
                    Some(f) => f.shades.push(color),
                    None => d.features.push(rustpg_engine::defs::ColorFeature { name: name.clone(), shades: vec![color], colors: Vec::new(), default: None, mask: String::new() }),
                }
            }
            // (A masked feature needs no shades.)
            d.features.retain(|f| !f.shades.is_empty() || !f.mask.is_empty());
        })?;
        Ok(said)
    }

    /// Every joint of model `id`'s rig template where the fit puts it. One step.
    pub fn model_joints_reset(&mut self, id: &str) -> Result<(), String> {
        let name = self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        self.change_model(id, &format!("{name}: every joint where the fit puts it"), |d, _| {
            if let Some(rig) = &mut d.rig {
                rig.joints.clear();
            }
        })?;
        Ok(())
    }
}

/// The right joint's name of a left joint (`Arm_L` -> `Arm_R`, `LeftLeg` -> `RightLeg`,
/// `hand.l` -> `hand.r`); `None` for one that isn't on the left.
pub fn right_of(joint: &str) -> Option<String> {
    for (l, r) in [("_L", "_R"), (".L", ".R"), ("_l", "_r"), (".l", ".r")] {
        if let Some(stem) = joint.strip_suffix(l) {
            return Some(format!("{stem}{r}"));
        }
    }
    for (l, r) in [("Left", "Right"), ("left", "right"), ("L_", "R_")] {
        if let Some(rest) = joint.strip_prefix(l) {
            return Some(format!("{r}{rest}"));
        }
        if joint.contains(l) {
            return Some(joint.replacen(l, r, 1));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }

    /// The example with a few of its models loaded (models are read without a graphics adapter;
    /// only drawing them needs one).
    fn scratch(tag: &str, ids: &[&str]) -> (Workspace, std::path::PathBuf) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-modelcheck-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        load(&mut ws, ids);
        (ws, dir)
    }

    fn load(ws: &mut Workspace, ids: &[&str]) {
        let mut few = rustpg_engine::defs::Database { models: ws.project.db.models.iter().filter(|m| ids.contains(&m.id.as_str())).cloned().collect(), ..Default::default() };
        few.reindex();
        let project = &ws.project;
        ws.assets.models = rustpg_engine::render::model::Models::load(&few, &|rel| std::fs::read(project.path(rel)));
    }

    /// Models loaded when first shown (the editor's): the project check, an undo and the sizes of
    /// the other models load none of them; a model that doesn't load says why when it is looked
    /// at, and the check of every model finds it without keeping any.
    #[test]
    fn a_click_means_the_nearest_bone() {
        use super::nearest_bone;
        // A shoulder, an elbow to its right, a hand below the elbow; a head apart from them.
        let arm = [(None, [0.0, 0.0]), (Some(0), [100.0, 0.0]), (Some(1), [100.0, 100.0]), (None, [0.0, -80.0])];
        let at = |x, y| nearest_bone(&arm, [x, y], 30.0);
        assert_eq!(at(50.0, 8.0), Some(0), "along the upper arm");
        assert_eq!(at(100.0, 0.0), Some(1), "on the elbow: the bone it turns");
        assert_eq!(at(108.0, 50.0), Some(1), "along the forearm");
        assert_eq!(at(100.0, 104.0), Some(2), "the hand, a last joint");
        assert_eq!(at(5.0, -70.0), Some(3));
        assert_eq!(at(0.0, 200.0), None, "nothing near");
        assert_eq!(nearest_bone(&[], [0.0, 0.0], 30.0), None);
    }

    #[test]
    fn models_loaded_when_shown_are_checked_without_loading_them() {
        let (mut ws, dir) = scratch("ondemand", &[]);
        let troll = ws.project.db.model("troll").unwrap().file.clone();
        std::fs::write(dir.join(&troll), b"not a model").unwrap();
        let root = dir.clone();
        let read: rustpg_engine::render::model::Reader = std::sync::Arc::new(move |rel: &str| std::fs::read(root.join(rel)));
        ws.assets.models = rustpg_engine::render::model::Models::on_demand(&ws.project.db, read, std::sync::Arc::new(|_| None));
        // A clip mapped that the hero's files don't have: warned about from the files themselves.
        let hero = ws.project.db.models.iter().position(|m| m.id == "hero").unwrap();
        ws.project.db.models[hero].clips[0].clip = "No_such_clip".into();
        ws.refresh_problems();
        let anim = ws.project.db.models[hero].clips[0].anim.clone();
        assert!(ws.problems.list.iter().any(|p| p.text == format!("its animation {anim} plays the clip No_such_clip, which none of its files has")), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert_eq!(ws.problems.list.iter().filter(|p| p.text.contains("which none of its files has")).count(), 1, "the example's other models have their clips");
        ws.sync_models();
        assert!(ws.assets.models.loaded_needs().is_empty(), "nothing loaded for the check or the undo");
        // Shown: the same warning from the loaded model's own clips.
        assert!(ws.assets.models.has("hero"));
        ws.refresh_problems();
        assert_eq!(ws.problems.list.iter().filter(|p| p.text.contains("which none of its files has")).count(), 1);
        // One that doesn't load: why, when it is looked at; the check of all of them finds it.
        let c = ws.model_checked("troll");
        assert!(c.error.as_deref().is_some_and(|e| e.starts_with("model troll:")), "{c:?}");
        let said = ws.check_models();
        // (The ogre is drawn from the troll's file.)
        assert!(said.lines().any(|l| l.starts_with("model troll:")) && !said.contains("model hero:") && said.contains("don't load"), "{said}");
        assert_eq!(ws.assets.models.loaded_needs(), [rustpg_engine::render::model::Need::Model("hero".into())], "the check keeps none of them");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_figure_is_checked_and_an_animation_without_a_clip_gets_one() {
        let (mut ws, dir) = scratch("clips", &["hero"]);
        // The hero is whole: a skeleton, clips, the four animations every figure plays.
        let c = ws.model_checked("hero");
        assert!(c.error.is_none() && c.rigged && !c.piece && c.missing.is_empty(), "{c:?}");
        assert!(c.problems() == 0 && c.clips.len() >= 4, "{c:?}");
        assert!(c.lines.iter().any(|l| l.1.contains("triangles")) && c.lines.iter().any(|l| l.1.contains("a figure")));
        let walk = ws.project.db.model("hero").unwrap().clip_of("walk").unwrap().clone();
        // Walking plays nothing any more: that is a problem, said as one, and one step.
        ws.model_play("hero", "walk", None).unwrap();
        ws.history_frame(None);
        let c = ws.model_checked("hero");
        assert_eq!(c.missing, ["walk"]);
        assert!(c.lines.iter().any(|l| l.0 && l.1.contains("no clip for the animation walk")), "{c:?}");
        assert_eq!(ws.timeline.done.len(), 1);
        // Guessed from the clips' names, it walks again with the clip it had.
        let mapped = ws.model_guess("hero").unwrap();
        ws.history_frame(None);
        assert!(mapped.iter().any(|m| *m == format!("walk={}", walk.clip)), "{mapped:?}");
        assert!(ws.model_checked("hero").missing.is_empty());
        // Picked by hand: any clip of its files, an animation of its own too; taken away again.
        let other = c.clips.iter().find(|k| k.0 != walk.clip).unwrap().0.clone();
        ws.model_play("hero", "walk", Some(&other)).unwrap();
        ws.model_play("hero", "Wave hello", Some(&other)).unwrap();
        ws.history_frame(None);
        let d = ws.project.db.model("hero").unwrap();
        assert_eq!((d.clip_of("walk").unwrap().clip.as_str(), d.clip_of("wave_hello").map(|c| c.clip.as_str())), (other.as_str(), Some(other.as_str())));
        ws.model_play("hero", "wave_hello", None).unwrap();
        ws.model_fps("hero", "walk", 20.0).unwrap();
        ws.history_frame(None);
        let d = ws.project.db.model("hero").unwrap();
        assert!(d.clip_of("wave_hello").is_none() && d.clip_of("walk").unwrap().fps == 20.0);
        // Nothing of that is asked of what is no figure: a chest has nothing to see to.
        let look = ws.project.db.props.iter().find(|p| p.id == "chest").unwrap().model.clone();
        let mut few = rustpg_engine::defs::Database { models: ws.project.db.models.iter().filter(|m| m.id == look).cloned().collect(), ..Default::default() };
        few.reindex();
        ws.assets.models = rustpg_engine::render::model::Models::load(&few, &|rel| std::fs::read(ws.project.path(rel)));
        let c = ws.model_checked(&look);
        assert!(c.error.is_none() && c.missing.is_empty() && c.problems() == 0, "{c:?}");
        assert!(c.lines.iter().any(|l| l.1.starts_with("no figure, ")), "{c:?}");
        // A model that isn't there, and one that isn't loaded, say so.
        assert!(ws.model_checked("nobody").error.is_some());
        assert!(ws.model_checked("heroine").error.is_some_and(|e| e.contains("isn't loaded")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_model_without_a_skeleton_takes_a_rig_templates() {
        // A wolf of the example stands on the skeleton of the four-legged template.
        let (mut ws, dir) = scratch("rig", &[]);
        let fitted = ws.project.db.models.iter().find(|m| m.rig.as_ref().is_some_and(|r| r.template == "rig_quadruped")).expect("the example has a four-legged creature").clone();
        load(&mut ws, &[&fitted.id, "rig_quadruped", "rig_bird"]);
        let c = ws.model_checked(&fitted.id);
        assert!(c.error.is_none() && !c.rigged && c.missing.is_empty() && !c.clips.is_empty(), "{c:?}");
        assert!(ws.rig_templates().iter().any(|t| t.0 == "rig_quadruped") && !ws.rig_templates().iter().any(|t| t.0 == fitted.id));
        // Without the template it has no skeleton and no animations: all four are missing.
        ws.model_rig(&fitted.id, "", None).unwrap();
        ws.history_frame(None);
        load(&mut ws, &[&fitted.id, "rig_quadruped", "rig_bird"]);
        assert!(ws.project.db.model(&fitted.id).unwrap().rig.is_none());
        let c = ws.model_checked(&fitted.id);
        assert!(!c.rigged && c.missing.len() == 4, "{c:?}");
        // Given the template again, turned a quarter: its clips are the template's, as before.
        ws.model_rig(&fitted.id, "rig_quadruped", Some(90.0)).unwrap();
        ws.history_frame(None);
        load(&mut ws, &[&fitted.id, "rig_quadruped", "rig_bird"]);
        let d = ws.project.db.model(&fitted.id).unwrap();
        assert_eq!(d.rig.as_ref().map(|r| (r.template.as_str(), r.turn)), Some(("rig_quadruped", 90.0)));
        assert!(ws.model_checked(&fitted.id).missing.is_empty());
        // What can't be: itself, a model that is none, a template for a model with a skeleton.
        assert!(ws.model_rig(&fitted.id, &fitted.id, None).is_err() && ws.model_rig(&fitted.id, "nobody", None).is_err());
        assert!(ws.model_rig("rig_bird", "rig_quadruped", None).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_joint_of_a_rig_template_is_moved_by_hand_and_put_back() {
        // The dog stands on the four-legged template's skeleton, its joints moved to fit it.
        let (mut ws, dir) = scratch("joints", &["dog", "rig_quadruped"]);
        let rig = |ws: &Workspace| ws.project.db.model("dog").unwrap().rig.clone().unwrap();
        let first = rig(&ws);
        assert_eq!(first.template, "rig_quadruped");
        let joints = ws.rig_joints("dog");
        assert!(joints.len() > 4 && joints.iter().any(|j| j == "Head"), "{joints:?}");
        let offset = |ws: &Workspace, joint: &str| rig(ws).joints.iter().find(|j| j.joint == joint).map(|j| j.offset);
        let was = offset(&ws, "Head").unwrap_or_default();
        let at = |ws: &Workspace| {
            let view = ws.assets.models.rig_view("dog").unwrap();
            (view.joints.iter().find(|j| j.0 == "Head").unwrap().1, view.hi.y - view.lo.y)
        };
        let (before, height) = at(&ws);
        // The head a tenth of the height higher: one step, and the model fitted again at once.
        let up = [was[0], was[1] + 0.1, was[2]];
        ws.model_joint("dog", "Head", Some(up)).unwrap();
        ws.history_frame(None);
        assert_eq!(offset(&ws, "Head"), Some(up));
        assert_eq!(rig(&ws).joints.len(), first.joints.len());
        assert_eq!(ws.timeline.done.len(), 1);
        assert!(ws.timeline.done[0].label.contains("the joint Head moved"), "{}", ws.timeline.done[0].label);
        let (after, _) = at(&ws);
        assert!((after.y - before.y - 0.1 * height).abs() < 0.02 * height, "{before} {after} {height}");
        // Set, not added to: the offset is the one given. Undone, it is the one before.
        ws.model_joint("dog", "Head", Some([0.0, 0.05, 0.0])).unwrap();
        ws.history_frame(None);
        assert_eq!(offset(&ws, "Head"), Some([0.0, 0.05, 0.0]));
        ws.undo();
        assert_eq!(offset(&ws, "Head"), Some(up));
        // No move (or none given) is where the fit puts it: the joint leaves the list.
        ws.model_joint("dog", "Head", Some([0.0; 3])).unwrap();
        ws.history_frame(None);
        assert_eq!((offset(&ws, "Head"), rig(&ws).joints.len()), (None, first.joints.len() - 1));
        ws.model_joint("dog", "Tail", None).unwrap();
        ws.history_frame(None);
        assert_eq!((offset(&ws, "Tail"), rig(&ws).joints.len()), (None, first.joints.len() - 2));
        // A joint the template doesn't have, and a model without a template, are refused in words.
        assert_eq!(ws.model_joint("dog", "Antenna", Some([0.0, 0.1, 0.0])).unwrap_err(), "the rig template rig_quadruped has no joint \"Antenna\"");
        assert_eq!(ws.model_joint("rig_quadruped", "Head", Some([0.0, 0.1, 0.0])).unwrap_err(), "rig_quadruped has no rig template: its joints are its own");
        // All put back in one step.
        let steps = ws.timeline.done.len();
        ws.model_joints_reset("dog").unwrap();
        ws.history_frame(None);
        assert!(rig(&ws).joints.is_empty());
        assert_eq!(ws.timeline.done.len(), steps + 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn left_joints_are_mirrored_the_blow_placed_and_a_colour_made_a_feature() {
        assert_eq!((right_of("FrontPaw_L").as_deref(), right_of("LeftArm").as_deref(), right_of("hand.l").as_deref(), right_of("Head")), (Some("FrontPaw_R"), Some("RightArm"), Some("hand.r"), None));
        let (mut ws, dir) = scratch("mirror", &["dog", "rig_quadruped", "hero"]);
        ws.history_frame(None);
        let offset = |ws: &Workspace, joint: &str| ws.project.db.model("dog").unwrap().rig.as_ref().unwrap().joints.iter().find(|j| j.joint == joint).map(|j| j.offset);
        let left = ws.rig_joints("dog").into_iter().find(|j| j.ends_with("_L")).expect("a left joint");
        let right = right_of(&left).unwrap();
        ws.model_joint("dog", &left, Some([0.1, 0.05, -0.02])).unwrap();
        ws.history_frame(None);
        let n = ws.model_joints_mirror("dog").unwrap();
        ws.history_frame(None);
        assert!(n >= 1);
        assert_eq!(offset(&ws, &right), Some([-0.1, 0.05, -0.02]));
        assert_eq!(ws.timeline.done.last().unwrap().label, "Dog: the left joints mirrored to the right");
        ws.undo();
        assert_ne!(offset(&ws, &right), Some([-0.1, 0.05, -0.02]));
        // The hero's blow lands later; put back to the usual.
        ws.model_hit("hero", "attack", Some(0.613)).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.project.db.model("hero").unwrap().clip_of("attack").unwrap().hit, Some(0.61));
        ws.model_hit("hero", "attack", None).unwrap();
        assert_eq!(ws.project.db.model("hero").unwrap().clip_of("attack").unwrap().hit, None);
        assert!(ws.model_hit("hero", "juggle", Some(0.5)).is_err());
        // A colour of the hero made a feature of its own, then taken out of it again: the feature goes.
        let c = [12, 34, 56];
        assert_eq!(ws.model_feature_color("hero", c, Some("Belt buckle")).unwrap(), "Slim: #0c2238 is part of belt_buckle");
        let f = |ws: &Workspace| ws.project.db.model("hero").unwrap().features.iter().find(|f| f.name == "belt_buckle").map(|f| f.shades.clone());
        assert_eq!(f(&ws), Some(vec![c]));
        ws.model_feature_color("hero", c, None).unwrap();
        assert_eq!(f(&ws), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
