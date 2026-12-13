//! 3D models: importing `.glb` files as models (their clips matched to the animations by name),
//! extra clip files, replacing a model's file, rig templates, item models and their icons.

use rustpg_engine::defs::{ClipMap, Database, JointNudge, ModelDef, RigFit};
use gfx::math::Vec3;
use rustpg_engine::model::{guess_clips, Model};

use crate::workspace::Workspace;

/// Gives model `d` the rig template `template` ("" = none), keeping its turn (joints moved for
/// another template start over). Without clips of its own (or with the old template's) it plays
/// the template's.
pub fn choose_template(d: &mut ModelDef, db: &Database, template: &str) {
    let old = d.rig.as_ref().map(|r| r.template.clone()).unwrap_or_default();
    if template.is_empty() {
        d.rig = None;
        return;
    }
    let old_clips = db.model(&old).map(|t| t.clips.clone());
    let (turn, joints) = d.rig.as_ref().map_or((0.0, Vec::new()), |r| (r.turn, if r.template == template { r.joints.clone() } else { Vec::new() }));
    d.rig = Some(RigFit { template: template.to_string(), turn, joints });
    if d.clips.is_empty() || old_clips.as_ref() == Some(&d.clips) {
        d.clips = db.model(template).map(|t| t.clips.clone()).unwrap_or_default();
    }
}

/// Animations the clips kind adds to a model (Meshy library actions): the weapon animations items
/// name and sneaking. (name, action, the clip's name in Meshy's file without `_` and in lower
/// case, frames a second, hit point).
pub const CLIP_CHOICES: [(&str, u32, &str, f32, Option<f32>); 11] = [
    ("attack_1h", 219, "righthandswordslash", 12.0, None),
    ("attack_2h", 128, "heavyhammerswing", 12.0, Some(0.84)),
    ("attack_thrust", 240, "thrustslash", 12.0, Some(0.29)),
    ("attack_bow", 224, "archeryshot", 12.0, Some(0.6)),
    ("attack_cast", 129, "magesoellcast", 12.0, Some(0.55)),
    ("attack_unarmed", 192, "rightjabfromguard", 12.0, Some(0.33)),
    ("idle_1h", 89, "combatstance", 8.0, None),
    ("idle_2h", 85, "axestance", 8.0, None),
    ("block_shield", 138, "block1", 12.0, Some(0.15)),
    ("block_weapon", 147, "swordparry", 12.0, Some(0.3)),
    ("sneak", 559, "sneakywalk", 12.0, None),
];

impl Workspace {
    /// Compacts model file `rel` of the project in place (`model::compact`; kept when that fails
    /// or isn't smaller) and returns its bytes. A file with its mesh is mended first where that is
    /// safe (`model::mend`: normals without a length, black or transparent space between the
    /// texture's islands), said on the log.
    pub fn compact_file(&self, rel: &str, keep_mesh: bool) -> anyhow::Result<Vec<u8>> {
        let path = self.project.root.join(rel);
        let mut bytes = std::fs::read(&path)?;
        if keep_mesh {
            match rustpg_engine::model::mend(&bytes) {
                Ok((mended, said)) if !said.is_empty() => {
                    eprintln!("[models] {rel} mended: {}", said.join("; "));
                    std::fs::write(&path, &mended)?;
                    rustpg_engine::render::shared::forget(&path);
                    bytes = mended;
                }
                Ok(_) => {}
                Err(e) => eprintln!("[models] {rel} not looked over for mending: {e:#}"),
            }
        }
        match rustpg_engine::model::compact(&bytes, keep_mesh) {
            Ok(small) if small.len() < bytes.len() => {
                std::fs::write(&path, &small)?;
                rustpg_engine::render::shared::forget(&path);
                Ok(small)
            }
            Ok(_) => Ok(bytes),
            Err(e) => {
                eprintln!("[models] {rel} not compacted: {e:#}");
                Ok(bytes)
            }
        }
    }

    /// Stores the project's model files more tightly without changing how anything looks (the
    /// command `assets.compact_models`, the agent tool `compact_models`): every model's file, its
    /// clip files and shared clips and every item's model through `model::tighten` (clips' keys
    /// the keys round them give again left out, rotations as 16-bit numbers, unused data gone);
    /// then a texture that several model files carry alike goes into one picture,
    /// `models/textures/<digest>.jpg|png`, which their models name as their `texture`, and leaves
    /// the files. Saves; returns what it saved.
    pub fn compact_models(&mut self) -> Result<String, String> {
        let db = &self.project.db;
        let mut files: Vec<String> = db.models.iter().flat_map(|m| std::iter::once(m.file.clone()).chain(m.clip_paths().cloned())).collect();
        files.extend(db.items.iter().filter_map(|i| i.model.as_ref()).map(|m| m.file.clone()));
        files.retain(|f| !f.is_empty() && !f.starts_with('@'));
        files.sort();
        files.dedup();
        let root = self.project.root.clone();
        let size = |f: &str| std::fs::metadata(root.join(f)).map_or(0, |m| m.len());
        let before: u64 = files.iter().map(|f| size(f)).sum::<u64>() + self.project.db.models.iter().filter(|m| !m.texture.is_empty()).map(|m| m.texture.clone()).collect::<std::collections::BTreeSet<_>>().iter().map(|f| size(f)).sum::<u64>();
        let write = |rel: &str, bytes: &[u8]| -> Result<(), String> {
            let path = root.join(rel);
            std::fs::write(&path, bytes).map_err(|e| format!("{rel}: {e}"))?;
            rustpg_engine::render::shared::forget(&path);
            Ok(())
        };
        let mut tightened = 0;
        for f in &files {
            let Ok(bytes) = std::fs::read(root.join(f)) else { continue };
            match rustpg_engine::model::tighten(&bytes) {
                Ok(small) if small.len() < bytes.len() => {
                    write(f, &small)?;
                    tightened += 1;
                }
                Ok(_) => {}
                Err(e) => eprintln!("[models] {f} not tightened: {e:#}"),
            }
        }
        // A file that names its picture beside it (shared before) while its models don't name it (a
        // definition written again from the figure kit's, which knows nothing of it) is pointed at it again.
        let mut named = 0;
        for i in 0..self.project.db.models.len() {
            let m = &self.project.db.models[i];
            if !m.texture.is_empty() || m.file.is_empty() || m.file.starts_with('@') {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(&m.file)) else { continue };
            let Ok(Some(uri)) = rustpg_engine::model::outer_texture(&bytes) else { continue };
            let Some(dir) = std::path::Path::new(&m.file).parent() else { continue };
            let rel = dir.join(&uri).to_string_lossy().replace('\\', "/");
            if !uri.contains("..") && root.join(&rel).is_file() {
                self.project.db.models[i].texture = rel;
                named += 1;
            }
        }
        // Textures several model files carry alike: (digest) -> (picture, JPEG, the files).
        let mut alike: std::collections::BTreeMap<String, (Vec<u8>, bool, Vec<String>)> = std::collections::BTreeMap::new();
        let mut model_files: Vec<&String> = self.project.db.models.iter().map(|m| &m.file).collect();
        model_files.sort();
        model_files.dedup();
        for f in model_files {
            // (A file one of whose models names a texture already keeps what it has.)
            if f.is_empty() || f.starts_with('@') || self.project.db.models.iter().any(|m| &m.file == f && !m.texture.is_empty()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(f)) else { continue };
            if let Ok(Some((pic, jpeg))) = rustpg_engine::model::inner_texture(&bytes) {
                let digest = rustpg_engine::hash::hex(&rustpg_engine::hash::sha256(&pic)[..8]);
                alike.entry(digest).or_insert_with(|| (pic, jpeg, Vec::new())).2.push(f.clone());
            }
        }
        let mut shared = 0;
        for (digest, (pic, jpeg, owners)) in alike.iter().filter(|(_, (_, _, o))| o.len() > 1) {
            let rel = format!("models/textures/{digest}.{}", if *jpeg { "jpg" } else { "png" });
            let path = root.join(&rel);
            match std::fs::read(&path) {
                Ok(have) if &have != pic => return Err(format!("{rel} is there already with another picture")),
                Ok(_) => {}
                Err(_) => {
                    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| format!("{rel}: {e}"))?;
                    write(&rel, pic)?;
                }
            }
            for f in owners {
                let bytes = std::fs::read(root.join(f)).map_err(|e| format!("{f}: {e}"))?;
                let out = rustpg_engine::model::texture_outside(&bytes, &rel["models/".len()..]).map_err(|e| format!("{f}: {e:#}"))?;
                write(f, &out)?;
                for m in self.project.db.models.iter_mut().filter(|m| &m.file == f) {
                    m.texture = rel.clone();
                    named += 1;
                }
            }
            shared += 1;
        }
        if named > 0 {
            self.defs_dirty = true;
            self.save_defs();
        }
        let pictures: std::collections::BTreeSet<String> = self.project.db.models.iter().filter(|m| !m.texture.is_empty()).map(|m| m.texture.clone()).collect();
        let after: u64 = files.iter().map(|f| size(f)).sum::<u64>() + pictures.iter().map(|f| size(f)).sum::<u64>();
        self.reload_assets();
        Ok(format!(
            "{} model files ({} tightened), {} shared by {}: {} KB -> {} KB",
            files.len(),
            tightened,
            crate::words::count_of(shared, "texture"),
            crate::words::count_of(named, "model"),
            before / 1024,
            after / 1024
        ))
    }

    /// Shares animations of model `source` with model `target` (the model workshop's *Take clips
    /// from another model…*): the clip files they come from become `target`'s shared clips (fitted to its bones
    /// when it loads, `Model::add_clips_retargeted`) and the animations are mapped like the
    /// source's, hit points included. `anims` empty = every animation whose clip is in one of the
    /// source's clip files (clips in its model file can't be shared); animations `target` maps
    /// already are kept unless `replace`. Saves; returns what it did.
    pub fn share_clips(&mut self, target: &str, source: &str, anims: &[String], replace: bool) -> Result<String, String> {
        let db = &self.project.db;
        if target == source {
            return Err("a model can't copy clips from itself".into());
        }
        let src = db.model(source).ok_or_else(|| format!("no model \"{source}\""))?.clone();
        let mut d = db.model(target).ok_or_else(|| format!("no model \"{target}\""))?.clone();
        if d.rig.is_some() || !self.assets.models.info(target).is_some_and(|i| i.rigged) {
            return Err(format!("{target} has no skeleton of its own: it plays its rig template's clips"));
        }
        let read = |rel: &str| std::fs::read(self.project.root.join(rel)).map_err(|e| format!("{rel}: {e}"));
        let model = Model::load(&read(&d.file)?).map_err(|e| format!("{}: {e:#}", d.file))?;
        // The source's clip files: their clips, and whether the target has their bones.
        let mut files: Vec<(String, Vec<String>, bool)> = Vec::new();
        for f in src.clip_paths() {
            let bytes = read(f)?;
            let names = rustpg_engine::model::clip_names(&bytes).map_err(|e| format!("{f}: {e:#}"))?;
            let (hit, of) = model.bones_matched(&bytes).map_err(|e| format!("{f}: {e:#}"))?;
            files.push((f.clone(), names, of > 0 && hit * 10 >= of * 9));
        }
        let (mut added, mut kept, mut missing) = (Vec::new(), Vec::new(), Vec::new());
        for c in &src.clips {
            if !anims.is_empty() && !anims.contains(&c.anim) {
                continue;
            }
            let Some((file, _, fits)) = files.iter().find(|(_, names, _)| names.contains(&c.clip)) else {
                if !anims.is_empty() {
                    missing.push(format!("{} (in {source}'s own model file)", c.anim));
                }
                continue;
            };
            if !fits {
                missing.push(format!("{} ({target} lacks the bones of {file})", c.anim));
                continue;
            }
            if d.clip_of(&c.anim).is_some() && !replace {
                kept.push(c.anim.clone());
                continue;
            }
            if !d.clip_paths().any(|p| p == file) {
                d.shared_clips.push(file.clone());
            }
            d.clips.retain(|o| o.anim != c.anim);
            d.clips.push(c.clone());
            added.push(c.anim.clone());
        }
        for a in anims.iter().filter(|a| !src.clips.iter().any(|c| c.anim == **a)) {
            missing.push(format!("{a} ({source} has none)"));
        }
        if let Some(m) = self.project.db.models.iter_mut().find(|m| m.id == target) {
            *m = d;
        }
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        let mut msg = if added.is_empty() { format!("{target} took no animations from {source}") } else { format!("{target} plays {source}'s {}", added.join(", ")) };
        if !kept.is_empty() {
            msg += &format!("; kept its own {}", kept.join(", "));
        }
        if !missing.is_empty() {
            msg += &format!("; not copied: {}", missing.join(", "));
        }
        Ok(msg)
    }

    /// Adds clip file `rel` (clips `names`, rigged again by Meshy for model `id`) to the model's
    /// shared clips (fitted to its own bones) and maps the animations `anims` asked for to its
    /// clips (*Generate art › 3D model clips*). Saves; returns what it did.
    pub fn add_shared_clips(&mut self, id: &str, rel: &str, names: &[String], anims: &[String]) -> String {
        let squash = |n: &str| n.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        let Some(d) = self.project.db.models.iter_mut().find(|m| m.id == id) else { return format!("No model {id}") };
        if !d.shared_clips.iter().any(|f| f == rel) {
            d.shared_clips.push(rel.to_string());
        }
        let mut mapped = Vec::new();
        for a in anims {
            let clip = match CLIP_CHOICES.iter().find(|c| c.0 == a) {
                // The shortest name holding it: Block1, not Block10.
                Some(c) => names.iter().filter(|n| squash(n).contains(c.2)).min_by_key(|n| n.len()).map(|n| ClipMap { anim: a.clone(), clip: n.clone(), fps: c.3, hit: c.4 }),
                None => guess_clips(names).into_iter().find(|c| c.anim == *a),
            };
            if let Some(c) = clip {
                d.clips.retain(|o| o.anim != c.anim);
                d.clips.push(c);
                mapped.push(a.clone());
            }
        }
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        format!("{id} plays the {} clip(s) of {rel} (fitted to its bones){}", names.len(), if mapped.is_empty() { String::new() } else { format!(": {}", mapped.join(", ")) })
    }

    /// Fits rig template `template` (None: keep, "" or "-": none) to model `id`, with `turn`
    /// (None: keep) and the moved joints `joints` (None: keep; offsets in parts of the height).
    /// Saves; returns the fitted joints (positions in parts of the height, from the feet).
    pub fn fit_rig(&mut self, id: &str, template: Option<&str>, turn: Option<f32>, joints: Option<Vec<JointNudge>>) -> Result<String, String> {
        let db = &self.project.db;
        let d = db.model(id).ok_or_else(|| format!("no model \"{id}\""))?;
        if let Some(t) = template.filter(|t| !t.is_empty() && *t != "-") {
            if t == id {
                return Err("a model can't be its own rig template".into());
            }
            db.model(t).ok_or_else(|| format!("no model \"{t}\" to use as rig template"))?;
            if !self.assets.models.info(t).is_some_and(|i| i.rigged) {
                return Err(format!("{t} has no skeleton of its own: a rig template must be rigged"));
            }
        }
        if self.assets.models.info(id).is_some_and(|i| i.rigged) {
            return Err(format!("{id} has its own skeleton: rig templates are for unrigged models"));
        }
        let mut d = d.clone();
        if let Some(t) = template {
            choose_template(&mut d, db, if t == "-" { "" } else { t });
        }
        if let Some(rig) = &mut d.rig {
            if let Some(turn) = turn {
                rig.turn = turn;
            }
            if let Some(j) = joints {
                rig.joints = j;
            }
        } else if turn.is_some() || joints.is_some() {
            return Err(format!("{id} has no rig template yet: give one"));
        }
        let rig = d.rig.clone();
        if let Some(m) = self.project.db.models.iter_mut().find(|m| m.id == id) {
            *m = d;
        }
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        let Some(rig) = rig else { return Ok(format!("{id} has no rig template now")) };
        let view = self.assets.models.rig_view(id).ok_or_else(|| self.assets.models.errors.iter().find(|e| e.contains(&format!("model {id}:"))).cloned().unwrap_or_else(|| format!("{id} didn't load")))?;
        let h = (view.hi.y - view.lo.y).max(1e-5);
        let list: Vec<String> = view.joints.iter().map(|(n, p, _)| {
            let q = (*p - view.lo) / h;
            format!("{n} ({:.2}, {:.2}, {:.2})", q.x - (view.hi.x - view.lo.x) / h / 2.0, q.y, q.z - (view.hi.z - view.lo.z) / h / 2.0)
        }).collect();
        Ok(format!(
            "{id} uses rig template {} (turned {} deg, {} joint(s) moved). Joints (x right, y up from the feet, z front; parts of the height, from the middle): {}",
            rig.template,
            rig.turn,
            rig.joints.len(),
            list.join(", ")
        ))
    }

    /// Uses `rel` (a `.glb` under the project) as a new model (`id` empty), as model `id`'s file,
    /// or (`clips`) as a file with more clips for it. Returns the status message.
    pub fn use_model_file(&mut self, id: &str, clips: bool, rel: &str) -> String {
        // Smaller first: textures as the game uses them; a clip file without its mesh.
        let bytes = match self.compact_file(rel, !clips) {
            Ok(b) => b,
            Err(e) => return format!("{rel} can't be used as a model: {e:#}"),
        };
        let names = match rustpg_engine::model::clip_names(&bytes) {
            Ok(n) => n,
            Err(e) => return format!("{rel} can't be used as a model: {e:#}"),
        };
        let model = if clips {
            None
        } else {
            match Model::load(&bytes) {
                Ok(m) => Some(m),
                Err(e) => return format!("{rel} can't be used as a model: {e:#}"),
            }
        };
        let db = &mut self.project.db;
        let msg = if id.is_empty() {
            let stem = std::path::Path::new(rel).file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace([' ', '-'], "_");
            let base: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let new_id = rustpg_engine::refactor::unique_id(if base.is_empty() { "model" } else { &base }, |c| db.model(c).is_some());
            let mut name = new_id.replace('_', " ");
            if let Some(f) = name.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            let clips = guess_clips(&names);
            let mapped = clips.iter().map(|c| format!("{}={}", c.anim, c.clip)).collect::<Vec<_>>().join(", ");
            db.models.push(ModelDef { name, clips, ..ModelDef::new(&new_id, rel) });
            format!(
                "Imported model {new_id}: {} triangles, {} clips{}{}",
                model.as_ref().map_or(0, |m| m.indices.len() / 3),
                names.len(),
                if mapped.is_empty() { String::new() } else { format!(" ({mapped})") },
                if model.as_ref().is_some_and(|m| m.joints.len() < 2) { " - no skeleton: give it a rig template" } else { "" }
            )
        } else {
            let Some(d) = db.models.iter_mut().find(|d| d.id == id) else { return format!("No model {id}") };
            if clips {
                if !d.clip_files.iter().any(|f| f == rel) {
                    d.clip_files.push(rel.to_string());
                }
                // Animations still without a clip take one of the new file's.
                let added: Vec<_> = guess_clips(&names).into_iter().filter(|c| d.clip_of(&c.anim).is_none()).collect();
                let n = added.len();
                d.clips.extend(added);
                format!("{id} plays the {} clip(s) of {rel}{}", names.len(), if n > 0 { format!("; {n} animation(s) mapped") } else { String::new() })
            } else {
                d.file = rel.to_string();
                format!("{id} now uses {rel}")
            }
        };
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        msg
    }

    /// Gives prop `prop` the still 3D model `rel` (a `.glb` under the project standing on the
    /// ground in its middle, `size` its width, height and depth in its units): a model definition
    /// `<prop>_3d` as tall as fits the prop's hitbox, the prop showing it, its pictures rendered
    /// from it. Saves the definitions. Returns the status message.
    pub fn use_prop_model(&mut self, prop: &str, rel: &str, size: gfx::math::Vec3) -> anyhow::Result<String> {
        let msg = self.show_prop_model(prop, rel, size)?;
        self.save_defs();
        Ok(msg)
    }

    /// [`Self::use_prop_model`] without saving the definitions: a change like any other (the
    /// model's file and the pictures drawn from it are in the project's folder already).
    pub fn show_prop_model(&mut self, prop: &str, rel: &str, size: gfx::math::Vec3) -> anyhow::Result<String> {
        let hitbox = self.project.db.prop(prop).map(|p| p.hitbox).ok_or_else(|| anyhow::anyhow!("the prop \"{prop}\" is gone"))?;
        self.compact_file(rel, true)?;
        // Drawn `height` px tall, its footprint is size.x / size.y * height wide: as wide as the
        // hitbox, which grows deeper when the model is (old props' hitboxes are often only their
        // feet), so collision and drawing order fit what is drawn.
        let fit = hitbox[0] / size.x.max(1e-3);
        let height = (size.y * fit).max(4.0).round();
        let depth = ((size.z * fit) / 2.0).round() * 2.0;
        let db = &mut self.project.db;
        let id = rustpg_engine::refactor::unique_id(&format!("{prop}_3d"), |c| db.model(c).is_some());
        let name = db.prop(prop).map_or(prop.to_string(), |p| p.name.clone());
        db.models.push(ModelDef { name: format!("{name} (3D)"), height, ..ModelDef::new(&id, rel) });
        if let Some(p) = db.props.iter_mut().find(|p| p.id == prop) {
            p.model = id.clone();
            p.hitbox[1] = p.hitbox[1].max(depth);
        }
        db.reindex();
        self.defs_dirty = true;
        self.reload_assets();
        let pictures = if self.prop_pictures(Some(prop)).is_empty() {
            "its pictures could not be drawn from it".to_string()
        } else {
            // (The sheet of its pictures is read.)
            self.reload_assets();
            "its pictures were drawn from it".to_string()
        };
        Ok(format!("Prop {prop} shows the 3D model {id} ({height} px tall, on a {} x {} px footprint); {pictures}", hitbox[0], hitbox[1].max(depth)))
    }

    /// Gives item `id` the 3D model `rel` (a `.glb` under the project): its hold point and handle
    /// direction estimated from its shape. Returns the status message.
    pub fn use_item_model(&mut self, id: &str, rel: &str) -> String {
        let model = match self.compact_file(rel, true).and_then(|b| Model::load(&b)) {
            Ok(m) => m,
            Err(e) => return format!("{rel} can't be used as a model: {e:#}"),
        };
        let mut pts = Vec::new();
        model.skin(&model.pose(None, 0.0), &mut pts);
        let points: Vec<_> = pts.into_iter().map(|p| p.0).collect();
        let Some(item) = self.project.db.items.iter_mut().find(|d| d.id == id) else { return format!("No item {id}") };
        // A new model is held by the item's kind; a replaced one keeps its style and length.
        let (kind_hold, kind_size, at) = item.hold_by_kind(rustpg_engine::model::extents(&points));
        let (hold, size) = item.model.as_ref().map_or((kind_hold, kind_size), |m| (m.hold, m.size));
        let mut m = rustpg_engine::defs::ItemModel { hold, size, ..rustpg_engine::defs::ItemModel::new(rel) };
        hold_op(&mut m, &HoldOp::Estimate, &points, &model.indices, at);
        item.model = Some(m);
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        format!("{id} has the 3D model {rel} ({} triangles); check where it is held in its form", model.indices.len() / 3)
    }

    /// Renders item `id`'s inventory icon from its 3D model into the next free 32 x 32 cell of
    /// `sprites/icons_3d.png` (sheet `icons_3d`, made when missing) and makes it the item's icon.
    pub fn render_item_icon(&mut self, id: &str) -> String {
        use rustpg_engine::defs::{SheetDef, SpriteRef};
        use rustpg_engine::imageio::Rgba;
        const CELL: u32 = 32;
        const COLS: u32 = 8;
        let Some(spec) = self.project.db.item(id).and_then(|d| d.model.clone()) else { return format!("{id} has no 3D model") };
        let Some(icon) = self.assets.models.render_item_icon(&spec, CELL) else { return format!("{id}'s model isn't loaded") };
        let rel = "sprites/icons_3d.png";
        let path = self.project.root.join(rel);
        let mut img = std::fs::read(&path).ok().and_then(|b| Rgba::decode(&b).ok()).unwrap_or_else(|| Rgba::new(CELL * COLS, CELL));
        let cells = (img.w / CELL) * (img.h / CELL);
        // Rendered again: into the frame it was rendered into before, when the item's icon is
        // a frame of this sheet that nothing else shows; else the first empty cell, else a new row.
        let empty = |img: &Rgba, k: u32| (0..CELL).all(|y| (0..CELL).all(|x| img.get(((k % COLS) * CELL + x) as i32, ((k / COLS) * CELL + y) as i32)[3] == 0));
        let k = match self.own_rendered_icon(id, cells).or_else(|| (0..cells).find(|k| empty(&img, *k))) {
            Some(k) => k,
            None => {
                let mut bigger = Rgba::new(img.w, img.h + CELL);
                for y in 0..img.h as i32 {
                    for x in 0..img.w as i32 {
                        bigger.set(x, y, img.get(x, y));
                    }
                }
                img = bigger;
                cells
            }
        };
        for y in 0..CELL {
            for x in 0..CELL {
                let i = ((y * CELL + x) * 4) as usize;
                let px = [icon.bytes[i], icon.bytes[i + 1], icon.bytes[i + 2], icon.bytes[i + 3]];
                img.set(((k % COLS) * CELL + x) as i32, ((k / COLS) * CELL + y) as i32, px);
            }
        }
        let png = match img.encode() {
            Ok(p) => p,
            Err(e) => return format!("Writing the icon failed: {e:#}"),
        };
        if let Err(e) = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, png)) {
            return format!("Writing {rel} failed: {e}");
        }
        rustpg_engine::render::shared::forget(&path);
        let db = &mut self.project.db;
        if db.sheet("icons_3d").is_none() {
            db.sheets.push(SheetDef::new("icons_3d", rel, CELL, CELL));
        }
        if let Some(d) = db.items.iter_mut().find(|d| d.id == id) {
            d.icon = SpriteRef::new("icons_3d", k);
        }
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        format!("{id}'s icon is rendered from its model (icons_3d frame {k})")
    }

    /// Renders the inventory icons of items `ids` from their 3D models into sheet `sheet`
    /// (`sprites/<sheet>.png`, 32 x 32 frames, 16 a row, made anew; at most 1024 icons so it stays
    /// under 2048 pixels a side) and makes them the items' icons. Items whose models are turned
    /// alike (the same file, handle and front: a +1 dagger and a dagger) share a frame. Items
    /// without a loaded model are left as they are and named.
    pub fn render_item_icons(&mut self, sheet: &str, ids: &[String]) -> Result<String, String> {
        use rustpg_engine::defs::{SheetDef, SpriteRef};
        use rustpg_engine::imageio::Rgba;
        const CELL: u32 = 32;
        const COLS: u32 = 16;
        const MAX: usize = (2048 / CELL * COLS) as usize;
        if sheet.is_empty() || !sheet.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("\"{sheet}\" can't name a sheet: letters, digits, - and _"));
        }
        if self.gpu == crate::Gpu::No {
            return Err("rendering needs a graphics device (the editor's window has one)".into());
        }
        if let Some(d) = self.project.db.sheet(sheet).filter(|d| d.image != format!("sprites/{sheet}.png") || (d.frame_w, d.frame_h) != (CELL, CELL)) {
            return Err(format!("the sheet {sheet} is another picture ({}): pick another name", d.image));
        }
        // The icons, one per way of turning a model, in the order the items come.
        let mut frames = Vec::new();
        let mut keys: Vec<String> = Vec::new();
        let (mut given, mut left) = (Vec::new(), Vec::new());
        for id in ids {
            let Some(spec) = self.project.db.item(id).and_then(|d| d.model.clone()) else {
                left.push(id.clone());
                continue;
            };
            let key = format!("{}|{:?}|{:?}|{:?}", spec.file, spec.axis, spec.front, spec.hold);
            let k = match keys.iter().position(|k| *k == key) {
                Some(k) => k,
                None => {
                    let Some(icon) = self.assets.models.render_item_icon(&spec, CELL) else {
                        left.push(id.clone());
                        continue;
                    };
                    frames.push(icon);
                    keys.push(key);
                    frames.len() - 1
                }
            };
            given.push((id.clone(), k as u32));
        }
        if frames.len() > MAX {
            return Err(format!("{} icons don't fit on one sheet (at most {MAX}): render them onto two", frames.len()));
        }
        if frames.is_empty() {
            return Err(format!("None of them has a loaded 3D model: {}", left.join(", ")));
        }
        let rows = (frames.len() as u32).div_ceil(COLS);
        let mut img = Rgba::new(CELL * COLS, CELL * rows);
        for (k, icon) in frames.iter().enumerate() {
            let k = k as u32;
            for y in 0..CELL {
                for x in 0..CELL {
                    let i = ((y * CELL + x) * 4) as usize;
                    img.set(((k % COLS) * CELL + x) as i32, ((k / COLS) * CELL + y) as i32, [icon.bytes[i], icon.bytes[i + 1], icon.bytes[i + 2], icon.bytes[i + 3]]);
                }
            }
        }
        let rel = format!("sprites/{sheet}.png");
        let path = self.project.root.join(&rel);
        let png = img.encode().map_err(|e| format!("Writing the icons failed: {e:#}"))?;
        std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, png)).map_err(|e| format!("Writing {rel} failed: {e}"))?;
        rustpg_engine::render::shared::forget(&path);
        let db = &mut self.project.db;
        if db.sheet(sheet).is_none() {
            db.sheets.push(SheetDef::new(sheet, &rel, CELL, CELL));
        }
        for (id, k) in &given {
            if let Some(d) = db.items.iter_mut().find(|d| d.id == *id) {
                d.icon = SpriteRef::new(sheet, *k);
            }
        }
        db.reindex();
        self.defs_dirty = true;
        self.save_defs();
        self.reload_assets();
        let skipped = if left.is_empty() { String::new() } else { format!("; without a loaded 3D model, left as they were: {}", left.join(", ")) };
        Ok(format!("Rendered {} from their models into {rel} ({} pictures){skipped}", crate::words::count_of(given.len(), "item icon"), frames.len()))
    }

    /// The frame of the rendered icons (`sprites/icons_3d.png`, `cells` frames of 32 x 32) that
    /// item `id` already has as its icon and nothing else shows: *Render its icon* draws into it
    /// again instead of taking a new one each time.
    pub(crate) fn own_rendered_icon(&self, id: &str, cells: u32) -> Option<u32> {
        let icon = &self.project.db.item(id)?.icon;
        let sheet = self.project.db.sheet("icons_3d")?;
        let ours = icon.sheet == "icons_3d" && icon.frame < cells && icon.w <= 1 && icon.h <= 1 && sheet.image == "sprites/icons_3d.png" && (sheet.frame_w, sheet.frame_h) == (32, 32);
        (ours && !self.frame_shown_elsewhere("icons_3d", icon.frame, (rustpg_engine::refactor::RefKind::Item, id))).then_some(icon.frame)
    }

    /// Whether a definition other than `except`, or the game's settings, shows frame `frame` of
    /// sheet `sheet` (any picture field naming them: icons, pictures, portraits).
    fn frame_shown_elsewhere(&self, sheet: &str, frame: u32, except: (rustpg_engine::refactor::RefKind, &str)) -> bool {
        use rustpg_engine::defs::Def;
        fn shows(v: &serde_json::Value, sheet: &str, frame: u32) -> bool {
            match v {
                serde_json::Value::Object(m) => (m.get("sheet").and_then(|s| s.as_str()) == Some(sheet) && m.get("frame").and_then(|f| f.as_u64()) == Some(frame as u64)) || m.values().any(|x| shows(x, sheet, frame)),
                serde_json::Value::Array(a) => a.iter().any(|x| shows(x, sheet, frame)),
                _ => false,
            }
        }
        let db = &self.project.db;
        let in_defs = rustpg_engine::refactor::RefKind::DEFS.iter().any(|kind| {
            rustpg_engine::with_def_kind!(*kind, |T| T::list(db).iter().filter(|d| !(*kind == except.0 && d.id() == except.1)).any(|d| serde_json::to_value(d).is_ok_and(|v| shows(&v, sheet, frame))), else => false)
        });
        in_defs || serde_json::to_value(&self.project.config).is_ok_and(|v| shows(&v, sheet, frame))
    }
}

impl Workspace {
    /// Renders the pictures of props shown as 3D models (`only`: one prop, else every one):
    /// each state's model as the game draws it, facing south, into `sprites/prop_pictures/<id>.png`
    /// (a frame per state, twice the world's pixel density, the feet at the bottom middle), which
    /// become the prop's and its states' pictures: its icon in the editor's lists, pickers and
    /// workshop. Done when a prop is given a model ([`Self::show_prop_model`]) and when a
    /// building changes; this is the command `assets.render_prop` for a model changed otherwise
    /// (its field, its file). A step of the history when run as the command (not saved).
    pub fn render_prop_pictures(&mut self, only: Option<&str>) -> Result<String, String> {
        if let Some(id) = only {
            let p = self.project.db.prop(id).ok_or_else(|| format!("there is no prop \"{id}\""))?;
            // (A building has no model file: its model is built from its measurements, `model_at`.)
            if (0..=p.states.len()).all(|k| p.model_at(k).is_empty()) {
                return Err(format!("{id} isn't drawn as a 3D model: it has no pictures to render from one"));
            }
        }
        if self.gpu == crate::Gpu::No {
            return Err("rendering needs a graphics device (the editor's window has one)".into());
        }
        let done = self.prop_pictures(only);
        if done.is_empty() {
            return Err(match only {
                Some(id) => format!("{id}'s 3D model isn't loaded (look at its model's problems)"),
                None => "No prop with a loaded 3D model to render".into(),
            });
        }
        self.reload_assets();
        Ok(format!("Rendered the pictures of {} from their models: {}", crate::words::count_of(done.len(), "prop"), done.join(", ")))
    }

    /// [`Self::render_prop_pictures`] without saving the definitions: the pictures are written
    /// and read, the props show them (a change like any other, undone with what made it).
    /// Returns the props done.
    pub fn prop_pictures(&mut self, only: Option<&str>) -> Vec<String> {
        use rustpg_engine::defs::{Appearance, SheetDef, SpriteRef};
        use rustpg_engine::entity::Facing;
        use rustpg_engine::imageio::Rgba;
        let db = self.project.db.clone();
        let mut done = Vec::new();
        for p in db.props.iter().filter(|p| only.is_none_or(|o| o == p.id)) {
            let n = p.states.len() + 1;
            let models: Vec<String> = (0..n).map(|k| p.model_at(k).into_owned()).collect();
            if models[0].is_empty() || !models.iter().all(|m| self.assets.models.has(m)) {
                continue;
            }
            // Each state: its pose cropped around the feet (left / right of them, above them).
            let mut pics: Vec<(Rgba, u32, u32)> = Vec::new();
            for m in &models {
                let look = Appearance { model: m.clone(), ..Default::default() };
                let gear = rustpg_engine::render::model::Gear::default();
                let Some((img, (cw, ch))) = self.assets.models.sheet(&db, &look, &gear, &["idle".to_string()], &[Facing::Down], 1, gfx::color::Color::new(0.0, 0.0, 0.0, 0.0)) else { break };
                let (fx, fy) = (cw / 2, ch * 3 / 4);
                // (Its solid pixels: the half-clear ground shadow doesn't widen it. A building's front
                // corner reaches below the feet: the picture ends where the model does.)
                let (mut lo_x, mut hi_x, mut top, mut bottom) = (fx, fx, fy, fy);
                for y in 0..img.height as u32 {
                    for x in 0..img.width as u32 {
                        if img.get_pixel(x, y).a > 0.8 {
                            lo_x = lo_x.min(x);
                            hi_x = hi_x.max(x + 1);
                            top = top.min(y);
                            bottom = bottom.max(y);
                        }
                    }
                }
                let half = (fx - lo_x).max(hi_x - fx) + 1;
                let (w, h) = (half * 2, bottom - top + 1);
                let mut out = Rgba::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let (sx, sy) = (fx as i32 - half as i32 + x as i32, top as i32 + y as i32);
                        if sx >= 0 && (sx as u32) < img.width as u32 {
                            let c = img.get_pixel(sx as u32, sy as u32);
                            out.set(x as i32, y as i32, [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, (c.a * 255.0) as u8]);
                        }
                    }
                }
                pics.push((out, w, h));
            }
            if pics.len() != n {
                continue;
            }
            let (fw, fh) = (pics.iter().map(|p| p.1).max().unwrap_or(2), pics.iter().map(|p| p.2).max().unwrap_or(2));
            let mut sheet = Rgba::new(fw * n as u32, fh);
            for (k, (img, w, h)) in pics.iter().enumerate() {
                let (ox, oy) = (k as u32 * fw + (fw - w) / 2, fh - h);
                for y in 0..*h {
                    for x in 0..*w {
                        sheet.set((ox + x) as i32, (oy + y) as i32, img.get(x as i32, y as i32));
                    }
                }
            }
            let rel = format!("sprites/prop_pictures/{}.png", p.id);
            let path = self.project.root.join(&rel);
            let written = sheet.encode().map_err(|e| format!("{e:#}")).and_then(|png| std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, png)).map_err(|e| e.to_string()));
            rustpg_engine::render::shared::forget(&path);
            if let Err(e) = written {
                self.set_status(format!("Writing {rel} failed: {e}"));
                break;
            }
            let sid = format!("{}_picture", p.id);
            let def = SheetDef { scale: rustpg_engine::render::model::PX as u32, ..SheetDef::new(&sid, &rel, fw, fh) };
            self.assets.load_sheet(&self.project, &def);
            let db = &mut self.project.db;
            match db.sheets.iter_mut().find(|s| s.id == sid) {
                Some(s) => *s = def,
                None => db.sheets.push(def),
            }
            if let Some(d) = db.props.iter_mut().find(|d| d.id == p.id) {
                d.sprite = SpriteRef::new(&sid, 0);
                for (k, st) in d.states.iter_mut().enumerate() {
                    st.sprite = SpriteRef::new(&sid, k as u32 + 1);
                }
            }
            done.push(p.id.clone());
        }
        if !done.is_empty() {
            self.project.db.reindex();
            self.defs_dirty = true;
            self.stale = true;
        }
        done
    }
}

/// A change to how an item model is held: the item form's buttons and the `itemhold` script
/// command.
#[derive(Clone, Debug, PartialEq)]
pub enum HoldOp {
    /// Hold point, handle and front estimated from its shape for its hold style.
    Estimate,
    /// The handle runs along the next of the model's main directions (its length, width,
    /// thickness, each both ways), held as far along it as before.
    TurnHandle,
    /// The front turned a quarter about the handle.
    TurnFront,
    /// The other end is the handle.
    Flip,
    /// Held this far along its length (0 = the handle's end, 1 = the far end).
    At(f32),
    /// Another hold style (estimated again for it).
    Style(rustpg_engine::defs::HoldStyle),
}

/// How far along its length (from the handle's end) an item model is held, and its extent
/// along the handle: `(fraction, min, max)` of the points projected on the axis.
pub fn hold_fraction(m: &rustpg_engine::defs::ItemModel, pts: &[Vec3]) -> (f32, f32, f32) {
    let a = Vec3::from(m.axis).normalize_or(Vec3::Y);
    let (lo, hi) = pts.iter().map(|p| p.dot(a)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
    if lo > hi {
        return (0.0, 0.0, 0.0);
    }
    (((Vec3::from(m.grip).dot(a) - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0), lo, hi)
}

/// The front an item model shows: its own, else the automatic one.
pub fn front_of(m: &rustpg_engine::defs::ItemModel, pts: &[Vec3]) -> Vec3 {
    if m.front != [0.0; 3] {
        return Vec3::from(m.front);
    }
    Vec3::from(rustpg_engine::model::auto_front(m.axis, rustpg_engine::model::spread(pts).1))
}

/// How far along its length an item is held by its kind when its shape can't tell (bows: the
/// middle; [`rustpg_engine::defs::ItemDef::hold_by_kind`]), for these model points.
pub fn kind_at(d: &rustpg_engine::defs::ItemDef, pts: &[Vec3]) -> Option<f32> {
    d.hold_by_kind(rustpg_engine::model::extents(pts)).2
}

/// Applies `op` to an item model with these points and triangles; estimates hold it `at` this
/// far along when given (the item's kind says so, [`kind_at`]).
pub fn hold_op(m: &mut rustpg_engine::defs::ItemModel, op: &HoldOp, pts: &[Vec3], indices: &[u16], at: Option<f32>) {
    use rustpg_engine::model::estimate_hold;
    // Rounded to an axis when it is one (no -0.0000001 noise in the file).
    let snap = |v: Vec3| {
        let v = v.normalize_or(Vec3::Y);
        v.to_array().map(|c| if c.abs() < 1e-4 { 0.0 } else if (c.abs() - 1.0).abs() < 1e-4 { c.signum() } else { c })
    };
    match op {
        HoldOp::Estimate | HoldOp::Style(_) => {
            if let HoldOp::Style(s) = op {
                m.hold = *s;
            }
            (m.grip, m.axis, m.front) = estimate_hold(pts, indices, m.hold);
            if let Some(t) = at {
                hold_op(m, &HoldOp::At(t), pts, indices, None);
            }
        }
        HoldOp::TurnHandle => {
            // The model's main directions (its length first) and their opposites.
            let [d0, d1, d2] = rustpg_engine::model::main_axes(pts);
            let dirs = [d0, -d0, d1, -d1, d2, -d2];
            let a = Vec3::from(m.axis).normalize_or(Vec3::Y);
            let now = dirs.iter().position(|d| d.dot(a) > 0.999);
            let next = dirs[now.map_or(0, |i| (i + 1) % dirs.len())];
            let (t, _, _) = hold_fraction(m, pts);
            let front = front_of(m, pts);
            m.axis = snap(next);
            if m.hold != rustpg_engine::defs::HoldStyle::Strap {
                // On the line through the middle, as far along as before.
                let mid = rustpg_engine::model::spread(pts).0;
                let (_, plo, phi) = hold_fraction(m, pts);
                m.grip = (mid - next * mid.dot(next) + next * (plo + t * (phi - plo))).to_array();
            }
            // A front along the new handle can't be: the automatic one.
            m.front = if front.dot(next).abs() > 0.9 { [0.0; 3] } else { snap(front - next * front.dot(next)) };
        }
        HoldOp::TurnFront => {
            let a = Vec3::from(m.axis).normalize_or(Vec3::Y);
            let f = front_of(m, pts);
            m.front = snap(gfx::math::Quat::from_axis_angle(a, std::f32::consts::FRAC_PI_2) * f);
        }
        HoldOp::Flip => {
            let a = Vec3::from(m.axis).normalize_or(Vec3::Y);
            let (_, lo, hi) = hold_fraction(m, pts);
            let g = Vec3::from(m.grip);
            m.grip = (g + a * (lo + hi - 2.0 * g.dot(a))).to_array();
            m.axis = snap(-a);
        }
        HoldOp::At(t) => {
            let a = Vec3::from(m.axis).normalize_or(Vec3::Y);
            let (now, lo, hi) = hold_fraction(m, pts);
            m.grip = (Vec3::from(m.grip) + a * ((t.clamp(0.0, 1.0) - now) * (hi - lo))).to_array();
        }
    }
}

impl Workspace {
    /// `itemhold ITEM OP [ARG]`: what the item form's buttons do (`estimate`, `turnhandle`,
    /// `turnfront`, `flip`, `at FRACTION`, `style grip|upright|hang|strap`, `size PX`), saved.
    pub fn item_hold(&mut self, id: &str, op: &str, arg: &str) -> String {
        use rustpg_engine::defs::HoldStyle;
        let Some(file) = self.project.db.item(id).and_then(|d| d.model.as_ref()).map(|m| m.file.clone()) else { return format!("{id} has no 3D model") };
        let Some((pts, _)) = self.assets.models.item_points(&file) else { return format!("{file} isn't loaded") };
        let indices = self.assets.models.item_indices(&file);
        let op = match op {
            "estimate" => HoldOp::Estimate,
            "turnhandle" => HoldOp::TurnHandle,
            "turnfront" => HoldOp::TurnFront,
            "flip" => HoldOp::Flip,
            "at" => HoldOp::At(arg.parse().unwrap_or(0.1)),
            "style" => match HoldStyle::ALL.iter().find(|s| s.label().eq_ignore_ascii_case(arg)) {
                Some(s) => HoldOp::Style(*s),
                None => return format!("No hold style {arg} (grip, upright, hang, strap)"),
            },
            "size" => {
                let Some(m) = self.project.db.items.iter_mut().find(|d| d.id == id).and_then(|d| d.model.as_mut()) else { return String::new() };
                m.size = arg.parse().unwrap_or(m.size);
                return self.item_hold_saved(id);
            }
            _ => return format!("itemhold: unknown {op}"),
        };
        let Some(d) = self.project.db.items.iter_mut().find(|d| d.id == id) else { return String::new() };
        let at = kind_at(d, &pts);
        let Some(m) = d.model.as_mut() else { return String::new() };
        hold_op(m, &op, &pts, &indices, at);
        self.item_hold_saved(id)
    }

    fn item_hold_saved(&mut self, id: &str) -> String {
        self.defs_dirty = true;
        self.save_defs();
        self.assets.models.clear_poses();
        let Some(d) = self.project.db.item(id) else { return String::new() };
        let Some(m) = &d.model else { return String::new() };
        let name = if d.name.is_empty() { id } else { d.name.as_str() };
        let pts = self.assets.models.item_points(&m.file).map(|p| p.0).unwrap_or_default();
        format!("{name}: {}", hold_words(m, &pts))
    }
}

/// How an item model is held, in a creator's words: "held in the fist, 37 % along from the
/// handle's end, the handle along its length, its wider side to the front; 22 pixels long".
pub fn hold_words(m: &rustpg_engine::defs::ItemModel, pts: &[Vec3]) -> String {
    use rustpg_engine::defs::HoldStyle;
    let how = match m.hold {
        HoldStyle::Grip => "held in the fist",
        HoldStyle::Upright => "held upright",
        HoldStyle::Hang => "hanging from the hand",
        HoldStyle::Strap => "strapped to the forearm",
        HoldStyle::Back => "worn on the back",
    };
    let mut out = how.to_string();
    if !pts.is_empty() {
        let (at, _, _) = hold_fraction(m, pts);
        out += &format!(", {:.0} % along from the handle's end", at * 100.0);
        let length = rustpg_engine::model::main_axes(pts)[0];
        let axis = Vec3::from(m.axis).normalize_or(Vec3::Y);
        out += if axis.dot(length).abs() > 0.9 { ", the handle along its length" } else { ", the handle across its length" };
    }
    out += if m.front == [0.0; 3] { ", its wider side to the front" } else { ", its front turned by hand" };
    format!("{out}; {} pixels long", m.size)
}

#[cfg(test)]
mod hold_word_tests {
    use super::*;

    #[test]
    fn a_hold_is_said_in_words_not_numbers() {
        // A stick 10 long along y, held a quarter of the way up, as a grip.
        let pts: Vec<Vec3> = (0..=10).flat_map(|k| [Vec3::new(0.0, k as f32, 0.0), Vec3::new(0.5, k as f32, 0.0)]).collect();
        let m = rustpg_engine::defs::ItemModel { file: "stick.glb".into(), grip: [0.25, 2.5, 0.0], axis: [0.0, 1.0, 0.0], size: 22.0, front: [0.0; 3], hold: Default::default() };
        let said = hold_words(&m, &pts);
        assert_eq!(said, "held in the fist, 25 % along from the handle's end, the handle along its length, its wider side to the front; 22 pixels long");
        assert!(!said.contains('['), "no raw numbers: {said}");
    }
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;
    use rustpg_engine::defs::{ItemDef, SheetDef, SpriteRef};

    /// Two model files painted alike give their texture to one picture they share, a body's clips
    /// are tightened, and what the engine reads of them is what it read before.
    #[test]
    fn compact_models_keep_the_looks() {
        use rustpg_engine::defs::ModelDef;
        use rustpg_engine::model::Model;
        let dir = std::env::temp_dir().join(format!("rustpg-compact-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let lib = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/starter_library/models/");
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        std::fs::create_dir_all(dir.join("models")).unwrap();
        // (A prop's model with its picture inside, twice under two names: painted alike.)
        let anvil = std::fs::read(format!("{lib}anvil_3d.glb")).unwrap();
        std::fs::write(dir.join("models/anvil_a.glb"), &anvil).unwrap();
        std::fs::write(dir.join("models/anvil_b.glb"), &anvil).unwrap();
        for n in ["human_m.glb", "human_m_clips.glb"] {
            std::fs::copy(format!("{lib}{n}"), dir.join("models").join(n)).unwrap();
        }
        let (pic, jpeg) = rustpg_engine::model::inner_texture(&anvil).unwrap().expect("the anvil carries its picture");
        assert!(jpeg);
        let robe = anvil.clone();
        let want = Model::load(&robe).unwrap().texture.unwrap().bytes;
        ws.project.db.models.push(ModelDef::new("robe", "models/anvil_a.glb"));
        ws.project.db.models.push(ModelDef::new("robe_strong", "models/anvil_b.glb"));
        ws.project.db.models.push(ModelDef { clip_files: vec!["models/human_m_clips.glb".into()], ..ModelDef::new("body", "models/human_m.glb") });
        let said = ws.compact_models().unwrap();
        assert!(said.contains("1 texture shared by 2 models"), "{said}");
        let d = ws.project.db.model("robe").unwrap();
        assert!(d.texture.starts_with("models/textures/") && d.texture.ends_with(".jpg"), "{}", d.texture);
        assert_eq!(ws.project.db.model("robe_strong").unwrap().texture, d.texture);
        assert_eq!(std::fs::read(dir.join(&d.texture)).unwrap(), pic, "the picture is the file's own, byte for byte");
        let small = std::fs::read(dir.join("models/anvil_a.glb")).unwrap();
        assert!(small.len() + pic.len() / 2 < robe.len(), "the file lost its picture");
        let m = Model::load(&small).unwrap();
        assert!(m.texture.is_none(), "the file has no picture of its own any more");
        assert_eq!(m.vertices, Model::load(&robe).unwrap().vertices);
        assert_eq!(rustpg_engine::model::texture_file(&pic).unwrap().bytes, want, "the shared picture reads as the file's texture did");
        // The saved definitions name it.
        let saved = std::fs::read_to_string(dir.join("defs/models.ron")).unwrap();
        assert!(saved.contains(&d.texture), "{saved}");
        // A definition written again without it (the figure kit's) is pointed at it again; the files stay.
        let texture = d.texture.clone();
        ws.project.db.models.iter_mut().find(|m| m.id == "robe").unwrap().texture.clear();
        let body = std::fs::read(dir.join("models/human_m_clips.glb")).unwrap();
        let said = ws.compact_models().unwrap();
        assert!(said.contains("0 tightened") && said.contains("by 1 model"), "{said}");
        assert_eq!(ws.project.db.model("robe").unwrap().texture, texture);
        assert_eq!(std::fs::read(dir.join("models/anvil_a.glb")).unwrap(), small);
        assert_eq!(std::fs::read(dir.join("models/human_m_clips.glb")).unwrap(), body, "clips are tightened once");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Render its icon* again draws into the frame it rendered into before, while nothing else shows it.
    /// A building has no model file, yet it is drawn as a model (built from its measurements):
    /// *Render its pictures* takes it, where a painted prop is refused.
    #[test]
    fn a_buildings_pictures_can_be_asked_for() {
        use rustpg_engine::defs::PropDef;
        let dir = std::env::temp_dir().join(format!("rustpg-render-building-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.props.push(PropDef { building: Some(Default::default()), ..PropDef::fresh("hut") });
        ws.project.db.props.push(PropDef::fresh("sign"));
        // (Without a graphics device that is as far as it gets: the refusal is the device's, not the prop's.)
        assert_eq!(ws.render_prop_pictures(Some("hut")).unwrap_err(), "rendering needs a graphics device (the editor's window has one)");
        assert_eq!(ws.render_prop_pictures(Some("sign")).unwrap_err(), "sign isn't drawn as a 3D model: it has no pictures to render from one");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_rendered_icon_is_rendered_again_into_its_own_frame() {
        let dir = std::env::temp_dir().join(format!("rustpg-icon-frame-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let db = &mut ws.project.db;
        db.sheets.push(SheetDef::new("icons_3d", "sprites/icons_3d.png", 32, 32));
        db.sheets.push(SheetDef::new("items", "sprites/items.png", 32, 32));
        db.items.push(ItemDef { id: "axe".into(), icon: SpriteRef::new("icons_3d", 3), ..ItemDef::fresh("axe") });
        db.items.push(ItemDef { id: "saw".into(), icon: SpriteRef::new("items", 3), ..ItemDef::fresh("saw") });
        assert_eq!(ws.own_rendered_icon("axe", 8), Some(3));
        assert_eq!(ws.own_rendered_icon("saw", 8), None, "not a rendered icon");
        assert_eq!(ws.own_rendered_icon("axe", 3), None, "past the sheet's end");
        // Another item shows that frame too: it is left alone, the next render takes a new one.
        ws.project.db.items[1].icon = SpriteRef::new("icons_3d", 3);
        assert_eq!(ws.own_rendered_icon("axe", 8), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
