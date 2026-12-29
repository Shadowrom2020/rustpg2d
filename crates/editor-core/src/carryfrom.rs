//! Where clips are carried over from besides the project's own models (`carry.rs`): a model of the asset library, or a `.glb` file
//! anywhere on the disk. Each is held as a small workspace of its own with that one model, read where it lies: nothing of it is taken
//! into the project but the clips carried. A source is named by its key, as a model of the project is by its id: `library:ID`, or
//! `file:NAME:BONES` (the file's name and how many bones it has: the same file elsewhere finds the bone map set for it again).
//!
//! A file of animations alone (Mixamo's *without skin*, the engine's own files of clips) has bones and no mesh: it is given one in
//! memory, a point on each bone ([`bones_alone`]), and is then a model as any other.

use std::path::Path;

use rustpg_engine::defs::ModelDef;
use rustpg_engine::model::guess_clips;
use rustpg_engine::project::{Project, ProjectConfig};
use rustpg_engine::render::model::Models;
use serde_json::{json, Value};

use crate::workspace::Workspace;

/// A source opened: the workspace with its model, the model's id there and what it is called in a sentence.
pub struct Source {
    pub ws: Workspace,
    pub id: String,
    pub said: String,
}

/// What the key of a library model and of a file begins with.
const LIBRARY: &str = "library:";
const FILE: &str = "file:";

/// The id of the library model that key names (None: another source).
pub fn library_id(key: &str) -> Option<&str> {
    key.strip_prefix(LIBRARY)
}

/// Whether `key` names a source that has to be opened (else it is a model of the project).
pub fn is_opened(key: &str) -> bool {
    key.starts_with(LIBRARY) || key.starts_with(FILE)
}

impl Workspace {
    /// The workspace that has the model `key` names, and its id there: this one, or a source's own.
    pub(crate) fn carry_where<'a>(&'a self, key: &'a str) -> (&'a Workspace, &'a str) {
        self.sources.get(key).map_or((self, key), |s| (&s.ws, s.id.as_str()))
    }

    /// The same to draw it from.
    pub fn carry_look(&mut self, key: &str) -> (&mut Workspace, String) {
        if self.sources.contains_key(key) {
            let s = self.sources.get_mut(key).expect("looked up");
            return (&mut s.ws, s.id.clone());
        }
        (self, key.to_string())
    }

    /// The definition of the model `key` names.
    pub fn carry_def(&self, key: &str) -> Option<&ModelDef> {
        let there = self.sources.get(key);
        there.map_or(&self.project, |s| &s.ws.project).db.model(there.map_or(key, |s| &s.id))
    }

    /// What the source `key` is called in a sentence.
    pub fn carry_said(&self, key: &str) -> String {
        self.sources.get(key).map_or_else(|| key.to_string(), |s| s.said.clone())
    }

    /// Whether the source `key` is there to be asked (a model of the project always is).
    pub fn carry_open(&self, key: &str) -> bool {
        !is_opened(key) || self.sources.contains_key(key)
    }

    /// A source nobody looks at any more: its memory is let go of.
    pub fn carry_let_go(&mut self, key: &str) {
        self.sources.remove(key);
    }

    /// How many bones and clips the source `key` has.
    pub fn carry_counts(&self, key: &str) -> Option<(usize, usize)> {
        let (ws, id) = self.carry_where(key);
        ws.assets.models.model(id).map(|m| (m.joints.len(), m.clips.len()))
    }

    /// The models of the asset library with clips: id and name, those that play `anim` first. Opens the library.
    pub fn carry_library(&mut self, anim: Option<&str>) -> Result<Vec<(String, String)>, String> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().ok_or_else(|| self.lib.error.clone().unwrap_or_else(|| "the asset library can't be read".into()))?;
        let mut out: Vec<&ModelDef> = lib.db.models.iter().filter(|m| m.part.is_none() && (!m.clips.is_empty() || m.clip_paths().next().is_some())).collect();
        out.sort_by_key(|m| !anim.is_none_or(|a| m.clip_of(a).is_some()));
        Ok(out.iter().map(|m| (m.id.clone(), m.label().to_string())).collect())
    }

    /// Library model `id` opened as a source, read from the library's folder with its files of clips. Returns its key.
    pub fn carry_from_library(&mut self, id: &str) -> Result<String, String> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().ok_or_else(|| self.lib.error.clone().unwrap_or_else(|| "the asset library can't be read".into()))?;
        let def = lib.db.model(id).ok_or_else(|| format!("the asset library has no model \"{id}\""))?;
        if def.part.is_some() {
            return Err(format!("{id} is a piece other models wear: it has no clips of its own"));
        }
        // (With the model it takes its skeleton from.)
        let template = def.rig.as_ref().map(|r| r.template.clone());
        let models = lib.db.models.iter().filter(|m| m.id == id || Some(&m.id) == template.as_ref()).cloned().collect();
        let root = lib.root.clone();
        let project = Project { root: root.clone(), config: lib.config.clone(), db: Default::default() };
        let source = self.opened(project, models, id, format!("{id} of the library"), &|rel| rustpg_engine::sys::read(&root.join(rel)))?;
        let key = format!("{LIBRARY}{id}");
        self.sources.insert(key.clone(), Box::new(source));
        Ok(key)
    }

    /// The `.glb` at `path` opened as a source: one with a skeleton and clips, with or without a mesh. Returns its key.
    pub fn carry_from_file(&mut self, path: &Path) -> Result<String, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("name a .glb file")?;
        let bytes = std::fs::read(path).map_err(|e| format!("{name} can't be read: {e}"))?;
        let glb = Glb::of(&bytes).ok_or_else(|| format!("{name} is no .glb file (a glTF model or its animations in one file)"))?;
        // (By their names, as an import has them: what the file's clips are for.)
        let clips = guess_clips(&rustpg_engine::model::clip_names(&bytes).map_err(|e| format!("{name} can't be read: {e:#}"))?);
        // (A file of clips made in an editor is known by its name: they are shown as they were made.)
        let of = name.strip_suffix("_made.glb").map(|stem| format!("{stem}.glb"));
        let def = ModelDef { name: name.clone(), clips, clip_files: of.iter().map(|_| name.clone()).collect(), ..ModelDef::new("file", of.as_deref().unwrap_or(&name)) };
        let root = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let open = |bytes: &[u8]| {
            let project = Project { root: root.clone(), config: ProjectConfig::new(""), db: Default::default() };
            self.opened(project, vec![def.clone()], "file", name.clone(), &|_| Ok(bytes.to_vec()))
        };
        let source = if glb.has_mesh() {
            // (A figure too large for the game still has its bones.)
            open(&bytes).or_else(|e| if glb.has_skin() { open(&glb.bones_alone(&name)?).map_err(|_| e) } else { Err(e) })
        } else {
            open(&glb.bones_alone(&name)?)
        }?;
        let bones = source.ws.assets.models.model("file").map_or(0, |m| m.joints.len());
        let key = format!("{FILE}{name}:{bones}");
        self.sources.insert(key.clone(), Box::new(source));
        Ok(key)
    }

    /// `models` as a workspace of their own, `id` looked over: a source needs a skeleton and clips.
    fn opened(&self, mut project: Project, models: Vec<ModelDef>, id: &str, said: String, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync)) -> Result<Source, String> {
        project.db.models = models;
        project.db.reindex();
        let mut ws = Workspace::with_project(project, false, self.gpu);
        ws.assets.models = Models::load(&ws.project.db, read);
        let m = ws.assets.models.model(id).ok_or_else(|| format!("{said} can't be read: {}", ws.assets.models.error_of(id).unwrap_or_else(|| "it isn't loaded".into())))?;
        if m.joints.len() < 2 {
            return Err(format!("{said} has no skeleton: there is nothing to carry over"));
        }
        if m.clips.is_empty() {
            return Err(format!("{said} has no clips"));
        }
        Ok(Source { ws, id: id.to_string(), said })
    }
}

/// A `.glb` taken apart: its document and its data.
struct Glb<'a> {
    doc: Value,
    data: &'a [u8],
}

impl Glb<'_> {
    fn of(bytes: &[u8]) -> Option<Glb<'_>> {
        let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
        if bytes.get(..4)? != b"glTF" || bytes.get(16..20)? != b"JSON" {
            return None;
        }
        let end = number(12)?.checked_add(20)?;
        let doc: Value = serde_json::from_slice(bytes.get(20..end)?).ok()?;
        let data = number(end).and_then(|n| bytes.get(end + 8..(end + 8).checked_add(n)?)).unwrap_or_default();
        Some(Glb { doc, data })
    }

    fn list(&self, what: &str) -> &[Value] {
        self.doc[what].as_array().map_or(&[], Vec::as_slice)
    }

    fn has_mesh(&self) -> bool {
        self.list("nodes").iter().any(|n| n.get("mesh").is_some())
    }

    fn has_skin(&self) -> bool {
        !self.list("skins").is_empty()
    }

    /// The nodes that are its skeleton: its largest skin's, else what moves in its animations with all that hangs on it, from the
    /// lowest node that has every moving one under it.
    fn bones(&self) -> Vec<usize> {
        let index = |v: &Value| v.as_u64().map(|k| k as usize);
        let nodes = self.list("nodes");
        if let Some(joints) = self.list("skins").iter().filter_map(|s| s["joints"].as_array()).max_by_key(|j| j.len()) {
            return joints.iter().filter_map(index).filter(|&j| j < nodes.len()).collect();
        }
        let mut parent = vec![None; nodes.len()];
        for (k, n) in nodes.iter().enumerate() {
            for c in n["children"].as_array().into_iter().flatten().filter_map(index).filter(|&c| c < nodes.len()) {
                parent[c] = Some(k);
            }
        }
        // (From a node up to the root, itself first; a file whose nodes go in a circle ends.)
        let up = |k: usize| std::iter::successors(Some(k), |&k| parent[k]).take(nodes.len()).collect::<Vec<_>>();
        let moving: Vec<usize> = self.list("animations").iter().flat_map(|a| a["channels"].as_array().into_iter().flatten()).filter_map(|c| index(&c["target"]["node"])).filter(|&k| k < nodes.len()).collect();
        let Some(first) = moving.first() else { return Vec::new() };
        let ways: Vec<Vec<usize>> = moving.iter().map(|&k| up(k)).collect();
        let top = up(*first).into_iter().find(|k| ways.iter().all(|w| w.contains(k)));
        (0..nodes.len()).filter(|&k| up(k).iter().any(|a| top.map_or_else(|| moving.contains(a), |t| *a == t))).collect()
    }

    /// The file with a mesh that is nothing but a point on each of its bones, in place of any it has: read as a model it is its skeleton
    /// and its clips, as large as the skeleton stands.
    fn bones_alone(&self, name: &str) -> Result<Vec<u8>, String> {
        let bones = self.bones();
        if bones.is_empty() {
            return Err(format!("{name} has no skeleton: there is nothing to carry over"));
        }
        let n = bones.len().min(u16::MAX as usize - 1);
        let mut doc = self.doc.clone();
        let mut data = self.data.to_vec();
        data.resize(data.len().next_multiple_of(4), 0);
        // Every point in the middle of its bone (no inverse bind matrices: the bone's own frame), a triangle without a size on each.
        let places = vec![0u8; n * 12];
        let on: Vec<u8> = (0..n as u16).flat_map(|k| [k, 0, 0, 0]).flat_map(u16::to_le_bytes).collect();
        let weights: Vec<u8> = (0..n).flat_map(|_| [1.0f32, 0.0, 0.0, 0.0]).flat_map(f32::to_le_bytes).collect();
        let corners: Vec<u8> = (0..n as u16).flat_map(|k| [k; 3]).flat_map(u16::to_le_bytes).collect();
        let (float, short) = (5126, 5123);
        let mut parts = Vec::new();
        for (bytes, component, kind, count) in [(places, float, "VEC3", n), (on, short, "VEC4", n), (weights, float, "VEC4", n), (corners, short, "SCALAR", 3 * n)] {
            let view = push(&mut doc, "bufferViews", json!({"buffer": 0, "byteOffset": data.len(), "byteLength": bytes.len()}));
            data.extend(bytes);
            data.resize(data.len().next_multiple_of(4), 0);
            let mut accessor = json!({"bufferView": view, "componentType": component, "type": kind, "count": count});
            if kind == "VEC3" {
                (accessor["min"], accessor["max"]) = (json!([0.0, 0.0, 0.0]), json!([0.0, 0.0, 0.0]));
            }
            parts.push(push(&mut doc, "accessors", accessor));
        }
        if self.list("buffers").is_empty() {
            doc["buffers"] = json!([{}]);
        }
        doc["buffers"][0]["byteLength"] = json!(data.len());
        for node in doc["nodes"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            node.remove("mesh");
            node.remove("skin");
        }
        doc["meshes"] = json!([{"primitives": [{"attributes": {"POSITION": parts[0], "JOINTS_0": parts[1], "WEIGHTS_0": parts[2]}, "indices": parts[3]}]}]);
        doc["skins"] = json!([{"joints": bones[..n]}]);
        let node = push(&mut doc, "nodes", json!({"mesh": 0, "skin": 0}));
        if let Some(roots) = doc["scenes"][0]["nodes"].as_array_mut() {
            roots.push(json!(node));
        }
        written(doc, &data).map_err(|e| format!("{name} can't be read: {e}"))
    }
}

/// The `.glb` of document `doc` with its `data`.
fn written(doc: Value, data: &[u8]) -> serde_json::Result<Vec<u8>> {
    let mut text = serde_json::to_vec(&doc)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = Vec::with_capacity(28 + text.len() + data.len());
    out.extend(b"glTF");
    for v in [2, 28 + text.len() + data.len(), text.len()] {
        out.extend((v as u32).to_le_bytes());
    }
    out.extend(b"JSON");
    out.extend(text);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(data);
    Ok(out)
}

/// `v` at the end of the document's list `what` (made when it has none): its number there.
fn push(doc: &mut Value, what: &str, v: Value) -> usize {
    if !doc[what].is_array() {
        doc[what] = json!([]);
    }
    let list = doc[what].as_array_mut().expect("just made");
    list.push(v);
    list.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carry::tests::two;
    use crate::carry::Carried;
    use crate::clipedit::alike;
    use rustpg_engine::refactor::RefKind;

    /// `two` with another project beside it as the asset library: the wolf with its files, a piece, a model without a skeleton.
    fn with_library(tag: &str) -> (Workspace, std::path::PathBuf) {
        let (mut ws, dir) = two(tag, ("cat", &["cat.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        let lib = dir.join("a library");
        crate::files::create_project(&lib).unwrap();
        std::fs::create_dir_all(lib.join("models")).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/models");
        for (file, to) in [("wolf.glb", "grey.glb"), ("wolf_clips.glb", "grey_moves.glb"), ("cat_basket_3d.glb", "basket.glb")] {
            std::fs::copy(from.join(file), lib.join("models").join(to)).unwrap();
        }
        let mut p = Project::load(&lib).unwrap();
        let plays = ws.project.db.model("wolf").unwrap().clips.clone();
        p.db.models.push(ModelDef { name: "Grey Wolf".into(), clip_files: vec!["models/grey_moves.glb".into()], clips: plays.clone(), ..ModelDef::new("grey", "models/grey.glb") });
        p.db.models.push(ModelDef { clips: plays, ..ModelDef::new("basket", "models/basket.glb") });
        p.db.models.push(ModelDef { part: Some(Default::default()), ..ModelDef::new("hat", "models/basket.glb") });
        p.db.reindex();
        ws.lib.lib = Some(p);
        (ws, dir)
    }

    /// Every file under `dir`.
    fn files(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().flat_map(|e| if e.path().is_dir() { files(&e.path()) } else { vec![e.path().to_string_lossy().to_string()] }).collect();
        out.sort();
        out
    }

    /// A library wolf's bite on the cat: the same clip as from a wolf of the project, one step, nothing else of the library in the project.
    #[test]
    fn a_clip_is_carried_from_a_library_model() {
        let (mut ws, dir) = with_library("carryfrom-library");
        assert_eq!(ws.carry_library(Some("attack")).unwrap(), [("grey".to_string(), "Grey Wolf".to_string()), ("basket".to_string(), "basket".to_string())]);
        assert_eq!(ws.carry_from_library("bear").unwrap_err(), "the asset library has no model \"bear\"");
        assert!(ws.carry_from_library("hat").unwrap_err().starts_with("hat is a piece other models wear"));
        assert_eq!(ws.carry_from_library("basket").unwrap_err(), "basket of the library has no skeleton: there is nothing to carry over");
        let key = ws.carry_from_library("grey").unwrap();
        assert_eq!((key.as_str(), ws.carry_said(&key).as_str()), ("library:grey", "grey of the library"));
        assert_eq!(ws.bone_map("cat", &key).unwrap(), ws.bone_map("cat", "wolf").unwrap());
        assert!(!ws.same_bones("wolf", &key), "there is no model of the project to share with");
        assert!(ws.carry_clips_of(&key).iter().any(|c| c.0 == "wolf_attack" && c.2.as_deref() == Some("attack")));
        assert!(alike(&ws.clip_carried("cat", &key, "wolf_attack").unwrap(), &ws.clip_carried("cat", "wolf", "wolf_attack").unwrap()));
        assert_eq!(ws.clip_carried("cat", &key, "bite").unwrap_err(), "grey of the library has no clip \"bite\"");
        assert_eq!(ws.bone_map_set("cat", &key, "head", Some("nose")).unwrap_err(), "grey of the library has no bone nose");
        // The map set by hand is kept under the library's id, beside that of the project's wolf.
        ws.bone_map_set("cat", &key, "head", None).unwrap();
        assert!(ws.meta.of(RefKind::Model, "cat").unwrap().bone_maps.keys().eq(["library:grey"]));
        let (was, models, steps) = (files(&dir), ws.project.db.models.len(), ws.timeline.done.len());
        let said = ws.carry_clips("cat", &key, &[Carried { clip: "wolf_attack".into(), name: None, plays: Some("attack".into()) }], false).unwrap();
        assert_eq!(said, "Carried over from grey of the library: wolf_attack, played by attack. In models/cat_made.glb");
        ws.history_frame(None);
        let plays = ws.project.db.model("cat").unwrap().clip_of("attack").cloned().unwrap();
        assert!(plays.as_made && plays.hit == Some(0.48) && ws.made_clips("cat") == ["wolf_attack"]);
        let new: Vec<String> = files(&dir).into_iter().filter(|f| !was.contains(f)).collect();
        assert!(new.len() == 1 && new[0].ends_with("cat_made.glb"), "{new:?}");
        assert_eq!((ws.project.db.models.len(), ws.timeline.done.len()), (models, steps + 1));
        ws.undo().unwrap();
        assert!(!dir.join("models/cat_made.glb").exists() && ws.project.db.model("cat").unwrap().clip_of("attack").is_none());
        // Let go of and opened again the map is as it was left; without it nothing is there to ask.
        ws.carry_let_go(&key);
        assert!(!ws.carry_open(&key) && ws.bone_map("cat", &key).is_err());
        ws.carry_from_library("grey").unwrap();
        assert_eq!(ws.bone_map("cat", &key).unwrap().of("head"), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A file of animations alone, a figure's own file, a file of made clips: each as the model it belongs to would give its clips.
    #[test]
    fn a_clip_is_carried_from_a_file() {
        let (mut ws, dir) = two("carryfrom-file", ("cat", &["cat.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        let away = dir.join("downloads");
        std::fs::create_dir_all(&away).unwrap();
        let alone = away.join("a wolf bites.glb");
        std::fs::copy(dir.join("models/wolf_clips.glb"), &alone).unwrap();
        let key = ws.carry_from_file(&alone).unwrap();
        // (Without a mesh its skeleton is what its animations move: the wolf's 48 bones, however the file is called.)
        assert_eq!(key, "file:a wolf bites.glb:48");
        assert_eq!(ws.bone_map("cat", &key).unwrap(), ws.bone_map("cat", "wolf").unwrap());
        assert!(ws.carry_clips_of(&key).iter().any(|c| c.0 == "wolf_attack" && c.2.as_deref() == Some("attack")), "by its name");
        let (a, b) = (ws.clip_carried("cat", &key, "wolf_attack").unwrap(), ws.clip_carried("cat", "wolf", "wolf_attack").unwrap());
        assert!(alike(&a, &b));
        // It is drawn as its skeleton, as large as that is.
        let (there, id) = ws.carry_look(&key);
        let look = rustpg_engine::defs::Appearance { model: id, ..Default::default() };
        let pose = there.assets.models.clip_pose(&there.project.db, &look, there.clip_of("file", "wolf_attack"), 0.3).unwrap();
        assert!(pose.joints.len() == 48 && pose.radius > 0.1, "{}", pose.radius);
        ws.bone_map_set("cat", &key, "head", None).unwrap();
        let said = ws.carry_clips("cat", &key, &[Carried { clip: "wolf_attack".into(), name: Some("bite".into()), plays: Some("attack".into()) }], false).unwrap();
        assert_eq!(said, "Carried over from a wolf bites.glb: wolf_attack as bite, played by attack. In models/cat_made.glb");
        ws.history_frame(None);
        let meta = std::fs::read_to_string(dir.join("editor/meta.ron")).unwrap();
        assert!(meta.contains("file:a wolf bites.glb:48") && !meta.contains("downloads"), "{meta}");
        let steps = ws.timeline.done.len();
        ws.undo().unwrap();
        assert!(ws.made_clips("cat").is_empty() && !dir.join("models/cat_made.glb").exists() && ws.timeline.done.len() == steps - 1);
        ws.redo().unwrap();
        // The file the editor made for the cat, on the wolf: its clip is as it was made, not turned.
        assert_eq!(ws.made_clips("cat"), ["bite"]);
        let made = ws.carry_from_file(&dir.join("models/cat_made.glb")).unwrap();
        let (there, id) = ws.carry_where(&made);
        assert!(there.made_clips(id) == ["bite"] && there.clip_turned(id, "bite") == 0.0);
        assert!(ws.clip_carried("wolf", &made, "bite").is_ok());
        // A figure's file with its mesh and its clips.
        let bones = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures/model_two_bones.glb");
        let two = ws.carry_from_file(&bones).unwrap();
        assert!(two.starts_with("file:model_two_bones.glb:") && ws.carry_clips_of(&two).iter().any(|c| c.0 == "bend"), "{two}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A figure whose mesh the engine doesn't take, with too many vertices, still gives its clips, by its bones alone.
    #[test]
    fn a_figure_too_large_for_the_game_still_gives_its_clips() {
        let (mut ws, dir) = two("carryfrom-large", ("wolf", &["wolf.glb"]), ("cow", &["cow.glb"]), "cattle_idle01");
        let cow = std::fs::read(dir.join("models/cow.glb")).unwrap();
        let glb = Glb::of(&cow).unwrap();
        let (mut doc, mut data, many) = (glb.doc.clone(), glb.data.to_vec(), 70000);
        data.resize(data.len().next_multiple_of(4), 0);
        let view = push(&mut doc, "bufferViews", json!({"buffer": 0, "byteOffset": data.len(), "byteLength": many * 12}));
        data.resize(data.len() + many * 12, 0);
        let places = push(&mut doc, "accessors", json!({"bufferView": view, "componentType": 5126, "type": "VEC3", "count": many, "min": [0.0, 0.0, 0.0], "max": [0.0, 0.0, 0.0]}));
        doc["meshes"][0]["primitives"][0]["attributes"]["POSITION"] = json!(places);
        doc["buffers"][0]["byteLength"] = json!(data.len());
        let bytes = written(doc, &data).unwrap();
        assert!(rustpg_engine::model::Model::load(&bytes).unwrap_err().to_string().contains("more than 65535 vertices"));
        let file = dir.join("large.glb");
        std::fs::write(&file, &bytes).unwrap();
        let key = ws.carry_from_file(&file).unwrap();
        assert!(alike(&ws.clip_carried("wolf", &key, "cattle_idle01").unwrap(), &ws.clip_carried("wolf", "cow", "cattle_idle01").unwrap()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_has_nothing_to_carry_is_refused_in_a_sentence() {
        let (mut ws, dir) = two("carryfrom-refused", ("cat", &["cat.glb"]), ("wolf", &["wolf.glb", "wolf_clips.glb"]), "wolf_attack");
        let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/models");
        std::fs::write(dir.join("notes.glb"), "no model at all").unwrap();
        // (Cut off in the middle of its animations.)
        let whole = std::fs::read(starter.join("wolf_clips.glb")).unwrap();
        std::fs::write(dir.join("half.glb"), &whole[..whole.len() / 2]).unwrap();
        // (A figure alone, its skin and mesh taken away: bones, nothing that moves them.)
        let figure = std::fs::read(starter.join("wolf.glb")).unwrap();
        let glb = Glb::of(&figure).unwrap();
        assert!(glb.has_mesh() && glb.has_skin() && glb.bones().len() == 48);
        std::fs::write(dir.join("bones.glb"), glb.bones_alone("wolf.glb").unwrap()).unwrap();
        let mut said = |p: &Path| ws.carry_from_file(p).unwrap_err();
        assert!(said(&dir.join("gone.glb")).starts_with("gone.glb can't be read: "));
        assert_eq!(said(&dir.join("notes.glb")), "notes.glb is no .glb file (a glTF model or its animations in one file)");
        assert!(said(&dir.join("half.glb")).starts_with("half.glb can't be read: "), "{}", said(&dir.join("half.glb")));
        assert_eq!(said(&starter.join("cat_basket_3d.glb")), "cat_basket_3d.glb has no skeleton: there is nothing to carry over");
        assert_eq!(said(&starter.join("wolf.glb")), "wolf.glb has no clips");
        assert_eq!(said(&dir.join("bones.glb")), "bones.glb has no clips");
        assert!(ws.sources.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
