//! The figure kit's models (`scripts/art/kit`: the starter library's people, monsters and what they wear) changed by hand. The kit's scripts are
//! their source; the editor lays over what they build the clips made here (`ModelDef::clip_files`, `clips`), pieces moved on their bone
//! (`ModelPart::fitted`) and proportions (`bone_scales`). A definition says only what is so now, so the kit keeps a table of what it built last
//! (`scripts/art/kit/built.json`, written by its `byhand.py`; the editor carries it): a model is the kit's when the table has its id with its file,
//! and what differs from the table was changed by hand. [`merged`] keeps that when a build is taken (`kit_build`; the same rules as `byhand.py`
//! has, both tested with `byhand_cases.json`), [`Workspace::kit_changes`] says it in the model workshop, [`Workspace::kit_put_back`] undoes it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use rustpg_engine::defs::{BoneScale, ClipMap, ModelDef, PartFit};

use crate::words::count_of;
use crate::workspace::Workspace;

/// What the kit built of a model: the fields the workshop changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    pub file: String,
    pub clip_files: Vec<String>,
    pub clips: Vec<ClipMap>,
    pub bone_scales: Vec<BoneScale>,
}

impl Built {
    pub fn of(d: &ModelDef) -> Built {
        Built { file: d.file.clone(), clip_files: d.clip_files.clone(), clips: d.clips.clone(), bone_scales: d.bone_scales.clone() }
    }
}

/// The kit's models by their ids, as it built them last.
#[derive(Clone, Debug, Default)]
pub struct Table(BTreeMap<String, Built>);

impl Table {
    /// `built.json`.
    pub fn read(text: &str) -> Result<Table, String> {
        /// A model's line: what isn't written is nothing, a file `models/<id>.glb`; `clips` is one of the table's lists.
        #[derive(serde::Deserialize)]
        struct Row {
            file: Option<String>,
            #[serde(default)]
            clip_files: Vec<String>,
            clips: Option<usize>,
            #[serde(default)]
            bone_scales: Vec<BoneScale>,
        }
        #[derive(serde::Deserialize)]
        struct Doc {
            clips: Vec<Vec<ClipMap>>,
            models: BTreeMap<String, Row>,
        }
        let doc: Doc = serde_json::from_str(text).map_err(|e| format!("the kit's built.json: {e}"))?;
        let built = |id: &str, r: Row| {
            let clips = r.clips.map_or(Ok(Vec::new()), |k| doc.clips.get(k).cloned().ok_or(format!("the kit's built.json: {id} names no list of clips")))?;
            Ok(Built { file: r.file.unwrap_or_else(|| format!("models/{id}.glb")), clip_files: r.clip_files, clips, bone_scales: r.bone_scales })
        };
        doc.models.into_iter().map(|(id, r)| built(&id, r).map(|b| (id, b))).collect::<Result<_, String>>().map(Table)
    }

    /// The one this editor carries.
    pub fn own() -> &'static Table {
        static OWN: OnceLock<Table> = OnceLock::new();
        OWN.get_or_init(|| Table::read(include_str!("../../../scripts/art/kit/built.json")).unwrap_or_default())
    }

    pub fn get(&self, id: &str) -> Option<&Built> {
        self.0.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Built)> {
        self.0.iter()
    }
}

fn of_anim<'a>(clips: &'a [ClipMap], anim: &str) -> Option<&'a ClipMap> {
    clips.iter().find(|c| c.anim == anim)
}

/// The animations of `now` and `built` that don't play the same the same way.
fn anims_changed(now: &[ClipMap], built: &[ClipMap]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in built.iter().chain(now) {
        if !out.contains(&c.anim) && of_anim(now, &c.anim) != of_anim(built, &c.anim) {
            out.push(c.anim.clone());
        }
    }
    out
}

/// What the kit built last of the model the project holds as `was`: `taken` of a build this editor took, else the table's. (The table's too while the model is
/// just as that says: the build was undone.)
pub fn base_of<'a>(was: &ModelDef, taken: Option<&'a Built>, table: Option<&'a Built>) -> Option<&'a Built> {
    table.filter(|t| **t == Built::of(was)).or(taken).or(table)
}

/// The definition `fresh` a build of the kit just made, with what was changed by hand in the one the project holds (`was`) laid over it. `base`: what
/// the kit built the last time (None: it isn't known, then only what is surely the editor's stays); `kit`: whether a model is one the kit makes
/// (other bodies a piece fits are the project's own).
pub fn merged(was: &ModelDef, base: Option<&Built>, fresh: ModelDef, kit: impl Fn(&str) -> bool) -> ModelDef {
    let mut out = fresh;
    let made = |f: &String| f.ends_with("_made.glb");
    let more: Vec<String> = was.clip_files.iter().filter(|f| !out.clip_files.contains(f) && base.map_or(made(f), |b| !b.clip_files.contains(f))).cloned().collect();
    out.clip_files.extend(more);
    // (Without a base: a clip kept as made is the editor's, the kit never says it.)
    let old: Vec<ClipMap> = base.map_or_else(|| was.clips.iter().filter(|c| !c.as_made).cloned().collect(), |b| b.clips.clone());
    if out.clips == old {
        // (The order too.)
        out.clips = was.clips.clone();
    } else {
        let by_hand = anims_changed(&was.clips, &old);
        let new = std::mem::take(&mut out.clips);
        let added = was.clips.iter().filter(|c| by_hand.contains(&c.anim) && of_anim(&new, &c.anim).is_none());
        out.clips = new.iter().filter_map(|c| if by_hand.contains(&c.anim) { of_anim(&was.clips, &c.anim) } else { Some(c) }).chain(added).cloned().collect();
    }
    if base.is_some_and(|b| b.bone_scales != was.bone_scales) {
        out.bone_scales = was.bone_scales.clone();
    }
    if let (Some(part), Some(had)) = (&mut out.part, &was.part) {
        part.fitted = had.fitted.clone();
        // (A piece that fits every figure lists none.)
        if !part.fits.is_empty() {
            let own: Vec<String> = had.fits.iter().filter(|f| !kit(f) && !part.fits.contains(f)).cloned().collect();
            part.fits.extend(own);
        }
    }
    out
}

/// A kind of what the workshop changes on a model of the kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitPart {
    /// The clips its animations play.
    Clips,
    /// Pieces moved, turned and sized on their bone.
    Fits,
    /// Its proportions.
    Build,
}

impl KitPart {
    pub const ALL: [KitPart; 3] = [KitPart::Clips, KitPart::Fits, KitPart::Build];

    /// The script's word.
    pub fn word(self) -> &'static str {
        match self {
            KitPart::Clips => "clips",
            KitPart::Fits => "fits",
            KitPart::Build => "build",
        }
    }
}

/// What of a model of the figure kit was changed by hand ([`Workspace::kit_changes`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KitChanges {
    /// It is a piece figures wear.
    pub piece: bool,
    /// The clips made here for it.
    pub made: Vec<String>,
    /// The animations that play another clip than the kit gave them, or another way, or none.
    pub anims: Vec<String>,
    /// The kit's pieces that sit on it otherwise than built, by id and name, and whether that is for every figure; of a piece its own fits: the
    /// figure each is for (every one: empty), in the place of the id.
    pub fits: Vec<(String, String, bool)>,
    /// The bones whose width or depth isn't what the kit gave them, as they are now.
    pub bones: Vec<BoneScale>,
}

impl KitChanges {
    /// Whether there is something of this kind to put back.
    pub fn any(&self, part: KitPart) -> bool {
        match part {
            KitPart::Clips => !self.anims.is_empty(),
            KitPart::Fits => !self.fits.is_empty(),
            KitPart::Build => !self.bones.is_empty(),
        }
    }

    pub fn none(&self) -> bool {
        self.made.is_empty() && !KitPart::ALL.into_iter().any(|p| self.any(p))
    }

    /// What of this kind was changed, in a line; empty: nothing.
    pub fn said(&self, part: KitPart) -> String {
        match part {
            KitPart::Clips if self.made.is_empty() && self.anims.is_empty() => String::new(),
            KitPart::Clips => {
                let made = if self.made.is_empty() { "No clip made in the editor".to_string() } else { format!("{} made in the editor", count_of(self.made.len(), "clip")) };
                if self.anims.is_empty() { format!("{made}, played by none of its animations") } else { format!("{made}; changed animations: {}", self.anims.join(", ")) }
            }
            KitPart::Fits if self.fits.is_empty() => String::new(),
            KitPart::Fits if self.piece => {
                let on: Vec<String> = self.fits.iter().map(|(body, name, every)| if *every { "every figure".to_string() } else { format!("{name} ({body})") }).collect();
                format!("Moved on its bone, on {}", on.join(", "))
            }
            KitPart::Fits => format!("{} moved on {} bone: {}", count_of(self.fits.len(), "piece"), if self.fits.len() == 1 { "its" } else { "their" }, self.fits.iter().map(|(_, name, every)| if *every { format!("{name} (on every figure)") } else { name.clone() }).collect::<Vec<_>>().join(", ")),
            KitPart::Build if self.bones.is_empty() => String::new(),
            KitPart::Build => format!("Proportions changed at {}: {}", count_of(self.bones.len(), "bone"), self.bones.iter().map(|b| b.bone.as_str()).collect::<Vec<_>>().join(", ")),
        }
    }
}

impl Workspace {
    /// What the figure kit built of model `id`: None for a model that isn't the kit's. (A build taken since the editor started counts before the
    /// table the editor carries.)
    pub fn kit_built(&self, id: &str) -> Option<&Built> {
        let def = self.project.db.model(id)?;
        base_of(def, self.made.kit.get(id), Table::own().get(id)).filter(|b| b.file == def.file)
    }

    /// What was changed by hand on model `id` of the figure kit; None: it isn't the kit's.
    pub fn kit_changes(&self, id: &str) -> Option<KitChanges> {
        let (built, def) = (self.kit_built(id)?, self.project.db.model(id)?);
        let name = |id: &str| self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        let fits = match &def.part {
            Some(p) => p.fitted.iter().filter(|f| !f.as_built()).map(|f| (f.body.clone(), name(&f.body), f.body.is_empty())).collect(),
            None => self.kit_pieces_fitted(id).into_iter().map(|(p, every)| (p.clone(), name(&p), every)).collect(),
        };
        let mut bones = Vec::new();
        for b in def.bone_scales.iter().chain(&built.bone_scales) {
            let now = crate::proportions::of_bone(&def.bone_scales, &b.bone);
            let was = crate::proportions::of_bone(&built.bone_scales, &b.bone);
            if (now.width, now.depth) != (was.width, was.depth) && !bones.iter().any(|o: &BoneScale| o.bone.eq_ignore_ascii_case(&b.bone)) {
                bones.push(now);
            }
        }
        Some(KitChanges { piece: def.part.is_some(), made: self.made_clips(id), anims: anims_changed(&def.clips, &built.clips), fits, bones })
    }

    /// The kit's pieces that sit on figure `id` otherwise than they were built, and whether by the entry for every figure.
    fn kit_pieces_fitted(&self, id: &str) -> Vec<(String, bool)> {
        let on = |m: &ModelDef| {
            let p = m.part.as_ref().filter(|p| p.fits.is_empty() || p.fits.iter().any(|f| f == id))?;
            p.fit_on(id).filter(|f| !f.as_built()).map(|f| f.body.is_empty())
        };
        self.project.db.models.iter().filter_map(|m| Some((m.id.clone(), on(m)?))).filter(|(p, _)| self.kit_built(p).is_some()).collect()
    }

    /// *Put back as built*: that part of model `id` as the figure kit built it. Clips made here stay in their file, no animation plays them any more; a
    /// piece fitted on every figure sits as built on this one alone, on the piece's own tab on all. One step.
    pub fn kit_put_back(&mut self, id: &str, part: KitPart) -> Result<String, String> {
        let built = self.kit_built(id).ok_or_else(|| format!("{id} is no model of the figure kit"))?.clone();
        let changes = self.kit_changes(id).unwrap_or_default();
        if !changes.any(part) {
            return Err(match part {
                KitPart::Clips => "its animations play what the kit gave them",
                KitPart::Fits => "no piece of the kit is moved on its bone here",
                KitPart::Build => "its proportions are the kit's",
            }
            .into());
        }
        let label = self.project.db.model(id).map_or(id.to_string(), |m| m.label().to_string());
        let done = match part {
            KitPart::Clips => {
                self.change_model(id, "", |d, _| {
                    let gone: Vec<String> = built.clip_files.iter().filter(|f| !d.clip_files.contains(f)).cloned().collect();
                    d.clip_files.splice(0..0, gone);
                    d.clips = built.clips.clone();
                })?;
                let left = if changes.made.is_empty() { String::new() } else { format!("; {} made in the editor stay in {}", count_of(changes.made.len(), "clip"), crate::clipedit::made_file(self.project.db.model(id).ok_or("it is gone")?)) };
                format!("{label}: its animations play what the figure kit gave them ({}){left}", changes.anims.join(", "))
            }
            KitPart::Fits if changes.piece => {
                self.change_model(id, "", |d, _| d.part.iter_mut().for_each(|p| p.fitted.clear()))?;
                format!("{label}: it sits as the figure kit built it, on every figure")
            }
            KitPart::Fits => {
                for (piece, _, _) in &changes.fits {
                    self.change_model(piece, "", |d, _| {
                        let Some(p) = &mut d.part else { return };
                        p.fitted.retain(|f| f.body != id);
                        // (One for every figure stays for the others.)
                        if p.fit_on(id).is_some_and(|f| !f.as_built()) {
                            p.fitted.push(PartFit { body: id.to_string(), ..Default::default() });
                        }
                    })?;
                }
                format!("{label}: {} sit{} as the figure kit built {}", count_of(changes.fits.len(), "piece"), if changes.fits.len() == 1 { "s" } else { "" }, if changes.fits.len() == 1 { "it" } else { "them" })
            }
            KitPart::Build => {
                self.change_model(id, "", |d, _| d.bone_scales = built.bone_scales.clone())?;
                format!("{label}: its proportions as the figure kit built them")
            }
        };
        self.begin(done.split(';').next().unwrap_or(&done));
        self.set_status(done.clone());
        Ok(done)
    }

    /// For scripts: `kit=clips:N,played:N,fits:N,build:N` (clips made here, animations changed, pieces fitted, bones changed); empty for what isn't the kit's.
    pub fn kit_status(&self, id: &str) -> String {
        self.kit_changes(id).map_or(String::new(), |c| format!("kit=clips:{},played:{},fits:{},build:{}", c.made.len(), c.anims.len(), c.fits.len(), c.bones.len()))
    }

    /// For agents (`model_info`): that the kit made it and what was changed by hand; None: it isn't the kit's.
    pub(crate) fn kit_line(&self, id: &str) -> Option<String> {
        let c = self.kit_changes(id)?;
        let said: Vec<String> = KitPart::ALL.into_iter().map(|p| c.said(p)).filter(|s| !s.is_empty()).collect();
        Some(format!("made by the figure kit (its scripts are the source; a rebuild keeps clips, fits and proportions changed by hand): {}", if said.is_empty() { "as built".to_string() } else { said.join("; ") }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipedit::tests::hero;
    use rustpg_engine::defs::ModelPart;

    /// The cases `byhand.py` is tested with: both lay what was made by hand over a build the same way.
    #[test]
    fn a_build_is_laid_under_what_was_changed_by_hand() {
        #[derive(serde::Deserialize)]
        struct Base {
            clip_files: Vec<String>,
            clips: Vec<ClipMap>,
            bone_scales: Vec<BoneScale>,
        }
        #[derive(serde::Deserialize)]
        struct Case {
            name: String,
            was: ModelDef,
            base: Option<Base>,
            fresh: ModelDef,
            kit: Vec<String>,
            want: ModelDef,
        }
        #[derive(serde::Deserialize)]
        struct Doc {
            cases: Vec<Case>,
        }
        let doc: Doc = serde_json::from_str(include_str!("../../../scripts/art/kit/byhand_cases.json")).unwrap();
        assert!(doc.cases.len() > 6);
        for c in doc.cases {
            let base = c.base.map(|b| Built { file: c.was.file.clone(), clip_files: b.clip_files, clips: b.clips, bone_scales: b.bone_scales });
            assert_eq!(merged(&c.was, base.as_ref(), c.fresh, |f| c.kit.iter().any(|k| k == f)), c.want, "{}", c.name);
        }
    }

    /// The hero of the kit with a made clip, a hat of the kit moved on it, a hat of the project's own and wider hips: each said, put back alone, one
    /// step each; a model that isn't the kit's has nothing to say.
    #[test]
    fn what_was_changed_by_hand_is_said_and_put_back() {
        let (mut ws, dir) = hero("kit-putback");
        let kit = Table::own();
        let (hat, _) = kit.iter().find(|(id, _)| *id == "human_m_straw_hat").expect("the kit's straw hat");
        let slim = kit.get("elder").unwrap();
        assert!(slim.bone_scales.len() == 13 && kit.get("goliath").is_none() && kit.get("wolf").is_none(), "the slim build, a body by hand and Meshy's wolf");
        let db = &mut ws.project.db;
        for id in [hat.as_str(), "own_hat"] {
            db.models.push(ModelDef { part: Some(ModelPart { slot: "headwear".into(), fits: vec!["hero".into()], ..Default::default() }), ..ModelDef::new(id, if id == hat { "models/human_m_straw_hat.glb" } else { "models/human_m.glb" }) });
        }
        db.models.push(ModelDef::new("other", "models/human_m.glb"));
        db.models.push(ModelDef::new("heroine", "models/another.glb"));
        let body = db.models.iter_mut().find(|m| m.id == "hero").unwrap();
        (body.clips, body.clip_files) = (kit.get("hero").unwrap().clips.clone(), kit.get("hero").unwrap().clip_files.clone());
        db.reindex();
        ws.save_defs().unwrap();
        ws.assets.models = rustpg_engine::render::model::Models::load(&ws.project.db, &|rel| std::fs::read(dir.join(rel)));
        ws.history_frame(None);
        assert!(["other", "own_hat", "heroine"].iter().all(|id| ws.kit_changes(id).is_none() && ws.kit_status(id).is_empty() && ws.kit_line(id).is_none()), "the kit's heroine has another file");
        assert!(ws.kit_changes("hero").unwrap().none() && ws.kit_line("hero").unwrap().ends_with(": as built"));
        assert!(ws.kit_put_back("hero", KitPart::Clips).is_err() && ws.kit_put_back("other", KitPart::Build).unwrap_err().contains("no model of the figure kit"));
        ws.clip_new("hero", "salute").unwrap();
        ws.clip_key("hero", "LeftArm", 0.0).unwrap();
        ws.clip_save("hero").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.kit_changes("hero").unwrap().said(KitPart::Clips), "1 clip made in the editor, played by none of its animations");
        ws.model_play("hero", "wave", Some("salute")).unwrap();
        ws.history_frame(None);
        ws.model_play("hero", "sit", None).unwrap();
        ws.history_frame(None);
        let fit = PartFit { offset: [0.0, 0.02, 0.0], ..Default::default() };
        for id in [hat.as_str(), "own_hat"] {
            ws.change_model(id, "fit", |d, _| d.part.as_mut().unwrap().fitted = vec![fit.clone()]).unwrap();
        }
        ws.history_frame(None);
        ws.build_set("hero", "Hips", crate::proportions::Across::Width, 1.3, false).unwrap();
        ws.history_frame(None);
        let changed = ws.project.db.clone();
        assert_eq!(ws.kit_status("hero"), "kit=clips:1,played:2,fits:1,build:1");
        assert_eq!(ws.kit_status(hat), "kit=clips:0,played:0,fits:1,build:0");
        let line = ws.kit_line("hero").unwrap();
        assert!(line.ends_with(": 1 clip made in the editor; changed animations: sit, wave; 1 piece moved on its bone: human_m_straw_hat (on every figure); Proportions changed at 1 bone: Hips"), "{line}");
        // The clips: back to the kit's, the made one kept in its file.
        let said = ws.kit_put_back("hero", KitPart::Clips).unwrap();
        ws.history_frame(None);
        assert!(said.ends_with("(sit, wave); 1 clip made in the editor stay in models/human_m_made.glb"), "{said}");
        assert!(ws.project.db.model("hero").unwrap().clips == kit.get("hero").unwrap().clips && ws.made_clips("hero") == ["salute"] && dir.join("models/human_m_made.glb").is_file());
        // The hat: on this figure alone; its own tab everywhere.
        ws.kit_put_back("hero", KitPart::Fits).unwrap();
        ws.history_frame(None);
        let fitted = |ws: &Workspace, id: &str| ws.project.db.model(id).unwrap().part.as_ref().unwrap().fitted.clone();
        assert_eq!(fitted(&ws, hat), [fit.clone(), PartFit { body: "hero".into(), ..Default::default() }]);
        assert_eq!(fitted(&ws, "own_hat"), [fit]);
        ws.kit_put_back("hero", KitPart::Build).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.kit_status("hero"), "kit=clips:1,played:0,fits:0,build:0");
        ws.kit_put_back(hat, KitPart::Fits).unwrap();
        ws.history_frame(None);
        assert!(fitted(&ws, hat).is_empty());
        for _ in 0..4 {
            ws.run_line("edit.undo").unwrap();
            ws.history_frame(None);
        }
        assert_eq!(ws.project.db.models, changed.models, "each was one step");
        // A slim figure put to the body's own width differs from what the kit gave it.
        ws.change_model("hero", "", |d, _| d.bone_scales.clear()).unwrap();
        ws.made.kit.insert("hero".into(), Built { bone_scales: slim.bone_scales.clone(), ..kit.get("hero").unwrap().clone() });
        assert_eq!(ws.kit_changes("hero").unwrap().bones.len(), 13);
        ws.kit_put_back("hero", KitPart::Build).unwrap();
        assert_eq!(ws.project.db.model("hero").unwrap().bone_scales, slim.bone_scales);
        let _ = std::fs::remove_dir_all(dir);
    }
}
