//! Clips of one model carried over to another with another skeleton (*Carry over…*): through the bone map of the two (`bonemap.rs`,
//! guessed, and once a pair was set by hand kept in the editor's own file `editor/meta.ron` with the model that gets them: the game
//! doesn't need it), by the engine (`Model::clip_carried`), into the model's own file of made clips. What is carried is a made clip like any other
//! from then on: edited, played, deleted.
//!
//! The source is a model of the project (by its id) or one opened from the asset library or a file (by its key: `carryfrom.rs`).
//!
//! Setting a pair is no step of the history (like where a map's card lies); carrying is one, with the file and the definition.

use rustpg_engine::defs::ClipMap;
use rustpg_engine::model::{Clip, Model};
use rustpg_engine::refactor::RefKind;

use crate::bonemap::{joint, BoneMap, How, Partner};
use crate::clipedit::{alike, anim_name, fps_of_keys, listed_too, made_file};
use crate::meta::Meta;
use crate::workspace::Workspace;

/// A model's bones from the hips on, each with how deep it hangs.
pub type Bones = Vec<(String, usize)>;

/// A clip to carry over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried {
    /// The source's clip.
    pub clip: String,
    /// What it is called here (None: as there).
    pub name: Option<String>,
    /// The animation that plays it from then on.
    pub plays: Option<String>,
}

/// The frames a second a clip is looked at while it is carried: its own, doubled until nothing quick is missed.
fn frames(clip: &Clip) -> f32 {
    let mut fps = fps_of_keys(clip);
    while fps < 24.0 {
        fps *= 2.0;
    }
    fps
}

impl Workspace {
    /// The models whose clips can be carried over to model `id`: id and name (with the id when several have it), those that play
    /// `anim` first.
    pub fn carry_sources(&self, id: &str, anim: Option<&str>) -> Vec<(String, String)> {
        let mut out: Vec<&rustpg_engine::defs::ModelDef> = self.project.db.models.iter().filter(|m| m.id != id && m.part.is_none() && !m.clips.is_empty()).collect();
        out.sort_by_key(|m| !anim.is_none_or(|a| m.clip_of(a).is_some()));
        let alone = |name: &str| self.project.db.models.iter().filter(|m| m.label() == name).count() < 2;
        out.iter().map(|m| (m.id.clone(), if alone(m.label()) { m.label().to_string() } else { format!("{} ({})", m.label(), m.id) })).collect()
    }

    /// The two models clips are carried between, or why none can be.
    fn carry_models<'a>(&'a self, id: &str, source: &'a str) -> Result<(&'a Model, &'a Model), String> {
        let (_, to) = self.clip_model(id)?;
        if id == source {
            return Err("a model can't carry clips over from itself: copy them in the 3D view".into());
        }
        let ((there, sid), said) = (self.carry_where(source), self.carry_said(source));
        let def = there.project.db.model(sid).ok_or_else(|| format!("there is no model \"{source}\""))?;
        if def.part.is_some() {
            return Err(format!("{said} is a piece other models wear: it has no clips of its own"));
        }
        let from = there.assets.models.model(sid).ok_or_else(|| format!("{said} isn't loaded"))?;
        if from.joints.len() < 2 {
            return Err(format!("{said} has no skeleton"));
        }
        if from.clips.is_empty() {
            return Err(format!("{said} has no clips"));
        }
        Ok((to, from))
    }

    /// Which of `source`'s bones each bone of model `id` goes by: as it was left, else guessed.
    pub fn bone_map(&self, id: &str, source: &str) -> Result<BoneMap, String> {
        let (to, from) = self.carry_models(id, source)?;
        let kept = self.meta.of(RefKind::Model, id).and_then(|m| m.bone_maps.get(source));
        Ok(kept.map_or_else(|| BoneMap::guess(to, from), |m| m.clone().kept(to, from)))
    }

    /// Every bone of model `id` from the hips on with how deep it hangs, and `source`'s bones.
    pub fn carry_bones(&self, id: &str, source: &str) -> Result<(Bones, Bones), String> {
        let (to, from) = self.carry_models(id, source)?;
        Ok((crate::clipedit::bones_deep(to), crate::clipedit::bones_deep(from)))
    }

    /// Whether model `id` has (nearly) every bone of `source`'s, another model of the project, by its name: then its clips can be shared as they are (`share_clips`).
    pub fn same_bones(&self, id: &str, source: &str) -> bool {
        let Ok((to, from)) = self.carry_models(id, source) else { return false };
        let hit = from.joints.iter().filter(|&&j| joint(to, &from.nodes[j].name).is_some()).count();
        hit * 10 >= from.joints.len() * 9 && self.project.db.model(source).is_some_and(|d| d.rig.is_none())
    }

    fn set_bone_map(&mut self, id: &str, source: &str, map: Option<BoneMap>) {
        let key = Meta::key(RefKind::Model, id);
        let entry = self.meta.assets.entry(key.clone()).or_default();
        if entry.bone_maps.get(source) == map.as_ref() {
            return;
        }
        match map {
            Some(m) => entry.bone_maps.insert(source.to_string(), m),
            None => entry.bone_maps.remove(source),
        };
        if entry.is_empty() {
            self.meta.assets.remove(&key);
        }
        self.save_meta();
    }

    /// Keeps `map` for the two models when it says anything else than the guess.
    fn keep_bone_map(&mut self, id: &str, source: &str, map: BoneMap) -> Result<(), String> {
        let (to, from) = self.carry_models(id, source)?;
        let guessed = BoneMap::guess(to, from).pairs_as(&map);
        self.set_bone_map(id, source, (!guessed).then_some(map));
        Ok(())
    }

    /// Bone `bone` of model `id` goes by `source`'s bone `from` (None: by none, it keeps its rest pose). Kept at once, unless that
    /// is the guess.
    pub fn bone_map_set(&mut self, id: &str, source: &str, bone: &str, from: Option<&str>) -> Result<String, String> {
        let mut map = self.bone_map(id, source)?;
        let (to, src) = self.carry_models(id, source)?;
        if joint(to, bone).is_none() {
            return Err(format!("{id} has no bone {bone}"));
        }
        if let Some(f) = from.filter(|f| joint(src, f).is_none()) {
            return Err(format!("{} has no bone {f}", self.carry_said(source)));
        }
        map.0.insert(bone.to_string(), Partner { from: from.map(str::to_string), how: How::Hand });
        self.keep_bone_map(id, source, map)?;
        Ok(match from {
            Some(f) => format!("{bone} goes by {f}"),
            None => format!("{bone} goes by none: it keeps its rest pose"),
        })
    }

    /// *Guess again*: what was set by hand between the two models is let go of.
    pub fn bone_map_guess(&mut self, id: &str, source: &str) -> Result<BoneMap, String> {
        self.carry_models(id, source)?;
        self.set_bone_map(id, source, None);
        self.bone_map(id, source)
    }

    /// The map as text: a line a bone of model `id`, `BONE = PARTNER (how)`.
    pub fn bone_map_lines(&self, id: &str, source: &str) -> Result<Vec<String>, String> {
        let (map, (own, theirs)) = (self.bone_map(id, source)?, self.carry_bones(id, source)?);
        let said = self.carry_said(source);
        let mut out = vec![format!("bones of {id} on those of {said}: {} of {} have a partner", map.paired(), own.len())];
        let (with, without): (Vec<_>, Vec<_>) = own.iter().partition(|b| map.of(&b.0).is_some());
        out.extend(with.iter().map(|(b, _)| format!("  {b} = {} ({})", map.of(b).unwrap_or(""), map.0[b].how.said())));
        let names = |of: Vec<&str>| of.join(", ");
        if !without.is_empty() {
            out.push(format!("  no partner, kept at rest: {}", names(without.iter().map(|b| b.0.as_str()).collect())));
        }
        let unused: Vec<&str> = theirs.iter().map(|b| b.0.as_str()).filter(|b| !map.0.values().any(|p| p.from.as_deref() == Some(b))).collect();
        if !unused.is_empty() {
            out.push(format!("  {said}'s bones nothing goes by: {}", names(unused)));
        }
        Ok(out)
    }

    /// The clips `source` has, each with its seconds and the first animation that plays it.
    pub fn carry_clips_of(&self, source: &str) -> Vec<(String, f32, Option<String>)> {
        let (there, sid) = self.carry_where(source);
        let (Some(def), Some(m)) = (there.project.db.model(sid), there.assets.models.model(sid)) else { return Vec::new() };
        m.clips.iter().map(|c| (c.name.clone(), c.duration, def.clips.iter().find(|k| k.clip == c.name).map(|k| k.anim.clone()))).collect()
    }

    /// `source`'s clip `clip` as model `id` would play it, through the map as it is: nothing is written.
    pub fn clip_carried(&self, id: &str, source: &str, clip: &str) -> Result<Clip, String> {
        self.carried_through(id, source, clip, &self.bone_map(id, source)?)
    }

    fn carried_through(&self, id: &str, source: &str, clip: &str, map: &BoneMap) -> Result<Clip, String> {
        let (to, from) = self.carry_models(id, source)?;
        let ((there, sid), said) = (self.carry_where(source), self.carry_said(source));
        let c = from.clips.iter().find(|c| c.name == clip).ok_or_else(|| format!("{said} has no clip \"{clip}\""))?;
        let pairs = map.pairs(to, from);
        if pairs.is_empty() {
            return Err(format!("no bone of {id} has a partner in {said}: set some by hand"));
        }
        // (As it is shown: one of the source's bought clips is turned to the front there, and a made one never is.)
        to.clip_carried(from, c, &pairs, there.clip_turned(sid, clip), frames(c)).ok_or_else(|| format!("{clip} has no length"))
    }

    /// The clips in the file of made clips `file` on the bones of `m`, also when no definition lists it.
    fn clips_in(m: &Model, file: Option<&[u8]>) -> Vec<Clip> {
        let Some(file) = file else { return Vec::new() };
        let mut bare = m.clone();
        bare.clips.clear();
        if bare.add_clips(file).is_err() {
            return Vec::new();
        }
        for c in &mut bare.clips {
            c.tracks.retain(|t| !m.keeps_length(t));
        }
        bare.clips
    }

    /// *Carry over*: clips of `source` written into model `id`'s file of made clips, through the map of the two, with the animations that
    /// play them from then on (at the source's speed, the blow landing where it does there). One the file holds already as it would be
    /// carried now is used as it is: models made from one file share their file of made clips. Any other of a name that is taken gets a
    /// number, unless it is a clip made here and `replace` says to put the new one in its place. Every model of that file has the clips
    /// in its list then. One step of the history.
    pub fn carry_clips(&mut self, id: &str, source: &str, clips: &[Carried], replace: bool) -> Result<String, String> {
        if clips.is_empty() {
            return Err("no clip is chosen".into());
        }
        let map = self.bone_map(id, source)?;
        let (def, m) = self.clip_model(id)?;
        let (rel, made) = (made_file(def), self.made_clips(id));
        let was = self.read_made(&rel)?;
        // (Those in the file, too, when the definition doesn't list it: writing would replace them.)
        let there = self.names_in(&self.project.root.join(&rel));
        let held = Workspace::clips_in(m, was.as_deref());
        let theirs = self.carry_def(source).ok_or("no source")?;
        let mut names: Vec<String> = Vec::new();
        let (mut now, mut maps, mut written, mut reused) = (was.clone(), Vec::<ClipMap>::new(), Vec::new(), Vec::new());
        for c in clips {
            let wanted = c.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&c.clip).to_string();
            let mut clip = self.carried_through(id, source, &c.clip, &map)?;
            // (By the name asked for, or that with a number.)
            let called = |n: &str| n.strip_prefix(&wanted).is_some_and(|r| r.is_empty() || r.strip_prefix('_').is_some_and(|k| k.parse::<u32>().is_ok()));
            let same = held.iter().find(|h| called(&h.name) && !names.contains(&h.name) && alike(h, &clip)).map(|h| h.name.clone());
            let put = replace && made.contains(&wanted) && !names.contains(&wanted);
            if put && same.is_none() && self.made.edits.get(id).is_some_and(|e| e.clip.name == wanted && !e.saved()) {
                return Err(format!("{wanted} is being edited and isn't saved: save or discard it first"));
            }
            let taken = |n: &String| m.clip(n).is_some() || there.contains(n) || names.contains(n) || self.made.edits.get(id).is_some_and(|e| e.clip.name == *n);
            let name = match &same {
                Some(n) => n.clone(),
                None if put || !taken(&wanted) => wanted.clone(),
                None => (2..).map(|k| format!("{wanted}_{k}")).find(|n| !taken(n)).unwrap_or_default(),
            };
            let mut line = if name == c.clip { name.clone() } else { format!("{} as {name}", c.clip) };
            if same.is_none() {
                clip.name = name.clone();
                now = Some(rustpg_engine::model::put_clip(now.as_deref(), m, &clip).map_err(|e| format!("{name} can't be written: {e:#}"))?);
                if name != wanted {
                    line += &format!(" ({id} has another clip {wanted} already)");
                } else if put {
                    line += " (in the place of the one that was there)";
                }
            }
            if let Some(anim) = c.plays.as_deref().map(anim_name).filter(|a| !a.is_empty()) {
                let as_there = theirs.clips.iter().find(|k| k.clip == c.clip && k.anim == anim).or_else(|| theirs.clips.iter().find(|k| k.clip == c.clip));
                line += &format!(", played by {anim}");
                maps.retain(|k| k.anim != anim);
                maps.push(ClipMap { fps: as_there.map_or_else(|| fps_of_keys(&clip), |k| k.fps), hit: as_there.and_then(|k| k.hit), anim, clip: name.clone(), as_made: true });
            }
            names.push(name);
            if same.is_some() { &mut reused } else { &mut written }.push(line);
        }
        let (others, without) = self.made_for_too(id, now.as_deref().unwrap_or_default());
        let label = if names.len() == 1 { format!("Carry over the clip {}", names[0]) } else { format!("Carry over {} clips", names.len()) };
        self.write_made(&rel, was, now, &label, |d| {
            if (d.id == id || others.contains(&d.id)) && !d.clip_files.contains(&rel) {
                d.clip_files.push(rel.clone());
            }
            if d.id == id {
                // (In its place: carried again it changes nothing.)
                for k in &maps {
                    match d.clips.iter_mut().find(|c| c.anim == k.anim) {
                        Some(c) => *c = k.clone(),
                        None => d.clips.push(k.clone()),
                    }
                }
            }
        })?;
        // (One kept as it was guessed, by an earlier version: let go of.)
        self.keep_bone_map(id, source, map)?;
        let (from, mut said) = (self.carry_said(source), Vec::new());
        if !written.is_empty() {
            said.push(format!("Carried over from {from}: {}. In {rel}", written.join("; ")));
        }
        if !reused.is_empty() {
            said.push(format!("Nothing written for what {rel} holds already, carried from {from} the same way: {}", reused.join("; ")));
        }
        said.extend(listed_too(&others).into_iter().chain(without));
        let said = said.join(". ");
        self.set_status(said.clone());
        Ok(said)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::clipedit::tests::scratch;
    use gfx::math::Vec3;
    use rustpg_engine::defs::ModelDef;
    use rustpg_engine::render::model::{ClipOf, Models};

    const MODELS: &str = "assets/starter_library/models";

    /// A project with model `id` (from `files`) and a second one, `other`, from `more`.
    pub(crate) fn two(tag: &str, (id, files): (&str, &[&str]), (other, more): (&str, &[&str]), attack: &str) -> (Workspace, std::path::PathBuf) {
        let path = |f: &&str| format!("{MODELS}/{f}");
        let files: Vec<String> = files.iter().map(path).collect();
        let (mut ws, dir) = scratch(tag, id, &files.iter().map(String::as_str).collect::<Vec<_>>(), "none");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for f in more {
            std::fs::copy(root.join(path(f)), dir.join("models").join(f)).unwrap();
        }
        let rels: Vec<String> = more.iter().map(|f| format!("models/{f}")).collect();
        let plays = ClipMap { anim: "attack".into(), clip: attack.into(), fps: 24.0, hit: Some(0.48), as_made: false };
        ws.project.db.models.push(ModelDef { clip_files: rels[1..].to_vec(), clips: vec![plays], ..ModelDef::new(other, &rels[0]) });
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        (ws, dir)
    }

    /// Joint `bone` of `id` in `clip` as it is drawn at `at`, from its rest place, in parts of the hips' height there; and the hips' height.
    fn moved(ws: &Workspace, id: &str, clip: &str, bone: &str, hips: &str, at: f32) -> Vec3 {
        let look = rustpg_engine::defs::Appearance { model: id.into(), ..Default::default() };
        let place = |c: ClipOf, b: &str| ws.assets.models.clip_pose(&ws.project.db, &look, c, at).unwrap().joints.iter().find(|j| j.name == b).unwrap().at();
        let m = ws.assets.models.model(id).unwrap();
        let low = m.joints_at_rest().iter().map(|j| j.2.y).fold(f32::MAX, f32::min);
        (place(ws.clip_of(id, clip), bone) - place(ClipOf::Rest, bone)) / (place(ClipOf::Rest, hips).y - low)
    }

    /// The wolf's bite on the cat: the head and the paws go the way they go on the wolf, in proportion; written as a made clip with its
    /// animation, one step of the history that undo takes back with the file; the map is kept and no step.
    #[test]
    fn a_wolfs_attack_is_carried_to_a_cat() {
        let (mut ws, dir) = two("carry-cat", ("cat", &["cat.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        assert!(ws.carry_clips("cat", "cat", &[Carried::default()], false).unwrap_err().contains("itself"));
        assert!(ws.carry_clips("cat", "wolf", &[Carried { clip: "bite".into(), ..Default::default() }], false).unwrap_err().contains("no clip \"bite\""));
        assert!(ws.bone_map_set("cat", "wolf", "head", Some("nose")).unwrap_err().contains("wolf has no bone nose"));
        let one = Carried { clip: "wolf_attack".into(), name: None, plays: Some("Attack".into()) };
        let said = ws.carry_clips("cat", "wolf", std::slice::from_ref(&one), false).unwrap();
        assert_eq!(said, "Carried over from wolf: wolf_attack, played by attack. In models/cat_made.glb");
        ws.history_frame(None);
        let plays = ws.project.db.model("cat").unwrap().clip_of("attack").cloned().unwrap();
        assert!(plays.as_made && plays.hit == Some(0.48) && plays.fps == 24.0 && ws.made_clips("cat") == ["wolf_attack"]);
        let seconds = ws.assets.models.model("cat").unwrap().clip("wolf_attack").unwrap().duration;
        assert_eq!(ws.assets.models.model("wolf").unwrap().clip("wolf_attack").unwrap().duration, seconds);
        for k in 0..6 {
            let at = seconds * k as f32 / 6.0;
            for (bone, near) in [("head", 0.35), ("frontFoot.L", 0.3), ("frontFoot.R", 0.3), ("rearFoot.L", 0.25), ("rearFoot.R", 0.25)] {
                let (a, b) = (moved(&ws, "cat", "wolf_attack", bone, "hips", at), moved(&ws, "wolf", "wolf_attack", bone, "hips", at));
                assert!((a - b).length() < near, "{bone} at {at:.2}: {a} on the cat, {b} on the wolf");
            }
        }
        // Nothing was set by hand: the map isn't kept.
        assert!(!dir.join("editor/meta.ron").exists() || !std::fs::read_to_string(dir.join("editor/meta.ron")).unwrap().contains("bone_maps"));
        // Once more the same way: nothing is written, no step.
        let steps = ws.timeline.done.len();
        for replace in [false, true] {
            assert!(ws.carry_clips("cat", "wolf", std::slice::from_ref(&one), replace).unwrap().starts_with("Nothing written for what models/cat_made.glb holds already"));
        }
        ws.history_frame(None);
        assert_eq!((ws.made_clips("cat"), ws.timeline.done.len()), (vec!["wolf_attack".to_string()], steps));
        // Through another map: a number, or in its place. What is carried is edited like any made clip.
        ws.bone_map_set("cat", "wolf", "head", None).unwrap();
        assert!(ws.carry_clips("cat", "wolf", std::slice::from_ref(&one), false).unwrap().contains("wolf_attack as wolf_attack_2 (cat has another clip wolf_attack already)"));
        assert!(ws.meta.of(RefKind::Model, "cat").unwrap().bone_maps.contains_key("wolf"), "a pair set by hand is kept");
        // (Set back to its guess there is nothing to keep.)
        ws.bone_map_set("cat", "wolf", "head", Some("head")).unwrap();
        assert!(ws.meta.of(RefKind::Model, "cat").is_none_or(|m| m.bone_maps.is_empty()));
        ws.bone_map_set("cat", "wolf", "jaw", None).unwrap_err();
        ws.bone_map_set("cat", "wolf", "hips", None).unwrap();
        assert!(ws.carry_clips("cat", "wolf", std::slice::from_ref(&one), true).unwrap().contains("(in the place of the one that was there)"));
        assert_eq!(ws.made_clips("cat"), ["wolf_attack", "wolf_attack_2"]);
        ws.clip_open("cat", "wolf_attack").unwrap();
        ws.history_frame(None);
        for _ in 0..3 {
            ws.undo().unwrap();
        }
        assert!(ws.made_clips("cat").is_empty() && !dir.join("models/cat_made.glb").exists() && ws.project.db.model("cat").unwrap().clip_of("attack").is_none());
        // The map: set by hand, kept in the project, followed when the source gets another id.
        ws.bone_map_set("cat", "wolf", "head", None).unwrap();
        assert!(ws.bone_map("cat", "wolf").unwrap().of("head").is_none());
        let c = ws.clip_carried("cat", "wolf", "wolf_attack").unwrap();
        let head = joint(ws.assets.models.model("cat").unwrap(), "head").unwrap();
        assert!(c.tracks.iter().all(|t| t.node != head));
        assert!(Meta::load(&dir).of(RefKind::Model, "cat").unwrap().bone_maps["wolf"].0["head"].from.is_none());
        ws.meta_renamed(RefKind::Model, "wolf", "grey");
        assert!(ws.meta.of(RefKind::Model, "cat").unwrap().bone_maps.contains_key("grey"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Two models made from one file share their file of made clips: what is carried to one is in the other's list; carried to that one too it
    /// is mapped and not written again; the last clip deleted, both let go of the file.
    #[test]
    fn a_clip_carried_to_a_shared_file_is_there_once() {
        let (mut ws, dir) = two("carry-shared", ("cat", &["cat.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        let mut ginger = ws.project.db.model("cat").unwrap().clone();
        (ginger.id, ginger.clips) = ("ginger".into(), Vec::new());
        ws.project.db.models.push(ginger);
        ws.project.db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        let one = [Carried { clip: "wolf_attack".into(), name: None, plays: Some("attack".into()) }];
        let said = ws.carry_clips("cat", "wolf", &one, false).unwrap();
        assert_eq!(said, "Carried over from wolf: wolf_attack, played by attack. In models/cat_made.glb. In the list of ginger too: the same model file");
        ws.history_frame(None);
        assert_eq!((ws.made_clips("ginger"), ws.project.db.model("ginger").unwrap().clip_of("attack")), (vec!["wolf_attack".to_string()], None));
        assert!(ws.assets.models.model("ginger").unwrap().clip("wolf_attack").is_some(), "read again");
        let bytes = std::fs::read(dir.join("models/cat_made.glb")).unwrap();
        let said = ws.carry_clips("ginger", "wolf", &one, false).unwrap();
        assert!(said.starts_with("Nothing written for what models/cat_made.glb holds already, carried from wolf the same way: wolf_attack, played by attack."), "{said}");
        ws.history_frame(None);
        assert!(ws.project.db.model("ginger").unwrap().clip_of("attack").is_some_and(|c| c.clip == "wolf_attack" && c.as_made && c.hit == Some(0.48)));
        assert_eq!((ws.made_clips("cat"), std::fs::read(dir.join("models/cat_made.glb")).unwrap()), (vec!["wolf_attack".to_string()], bytes));
        // One step back only the mapping is gone, two the file and both lists.
        ws.undo().unwrap();
        assert!(ws.project.db.model("ginger").unwrap().clip_of("attack").is_none() && dir.join("models/cat_made.glb").exists());
        ws.undo().unwrap();
        assert!(!dir.join("models/cat_made.glb").exists() && ["cat", "ginger"].iter().all(|m| ws.project.db.model(m).unwrap().clip_files.is_empty()));
        ws.redo().unwrap();
        ws.model_play("cat", "attack", None).unwrap();
        ws.history_frame(None);
        ws.clip_delete("ginger", "wolf_attack").unwrap();
        assert!(!dir.join("models/cat_made.glb").exists() && ["cat", "ginger"].iter().all(|m| ws.project.db.model(m).unwrap().clip_files.is_empty()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A person's clip on a figure whose bones another program named, by shape alone: the same body, so every joint is where it was.
    #[test]
    fn a_persons_clip_is_carried_to_a_figure_with_other_names() {
        let (mut ws, dir) = two("carry-names", ("other", &["human_f.glb"]), ("hero", &["human_m.glb", "human_m_clips.glb"]), "Attack");
        // (The names in the file's own text, each made another of the same length: nothing else of it moves.)
        let file = dir.join("models/human_f.glb");
        let mut bytes = std::fs::read(&file).unwrap();
        let end = 20 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let mut names: Vec<String> = ws.assets.models.info("other").unwrap().bones;
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let mut other = std::collections::BTreeMap::new();
        for (k, n) in names.iter().enumerate() {
            let new = format!("{}{}", (b'A'..=b'Z').chain(b'a'..=b'z').nth(k).unwrap() as char, "x".repeat(n.len() - 1));
            let (from, to) = (format!("\"{n}\""), format!("\"{new}\""));
            for at in 20..end - from.len() {
                if bytes[at..].starts_with(from.as_bytes()) {
                    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
                }
            }
            other.insert(n.clone(), new);
        }
        std::fs::write(&file, &bytes).unwrap();
        ws.assets.models = Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        let map = ws.bone_map("other", "hero").unwrap();
        assert!(map.paired() >= 20 && map.0.values().all(|p| p.how == How::Shape), "{map:?}");
        let clip = ws.carry_clips_of("hero").into_iter().find(|c| c.0.contains("Walk")).unwrap();
        ws.carry_clips("other", "hero", &[Carried { clip: clip.0.clone(), name: Some("walk".into()), plays: Some("walk".into()) }], false).unwrap();
        for k in 0..5 {
            let at = clip.1 * k as f32 / 5.0;
            for bone in ["Head", "LeftHand", "RightHand", "LeftFoot", "RightFoot"] {
                let (a, b) = (moved(&ws, "other", "walk", &other[bone], &other["Hips"], at), moved(&ws, "hero", &clip.0, bone, "Hips", at));
                assert!((a - b).length() < 0.12, "{bone} at {at:.2}: {a} here, {b} there");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
