//! The asset library as the workspace uses it: opened when first needed, assets copied from it
//! into the project and from the project into it.

use anyhow::{Context, Result};
use rustpg2d_engine::library::{self, AssetRef, Bundle};
use rustpg2d_engine::project::Project;

use crate::workspace::Workspace;

/// The asset library, opened on first use.
#[derive(Default)]
pub struct LibState {
    pub lib: Option<Project>,
    pub error: Option<String>,
    /// The library changed: whoever shows its pictures loads them again.
    pub tex_dirty: bool,
}

impl LibState {
    pub fn ensure_loaded(&mut self) {
        if self.lib.is_some() || self.error.is_some() {
            return;
        }
        let dir = library::library_dir();
        match crate::starter::open_library(&dir) {
            Ok(p) => {
                self.lib = Some(p);
                self.tex_dirty = true;
            }
            Err(e) => self.error = Some(format!("Cannot open the asset library at {}: {e:#}", library::library_dir().display())),
        }
    }
}

/// What a new game starts with, from the asset library (those it has): ground materials,
/// scatter sets, walls, the hero and the heroine's figure, a few items and props.
pub const BASICS: [(rustpg2d_engine::refactor::RefKind, &str); 25] = {
    use rustpg2d_engine::refactor::RefKind::*;
    [
        (Material, "grass"),
        (Material, "meadow"),
        (Material, "dirt"),
        (Material, "sand"),
        (Material, "water"),
        (Material, "cobblestone"),
        (Material, "flagstones"),
        (Material, "wood_floor"),
        (Scatter, "forest"),
        (Scatter, "rocks"),
        (Prop, "stone_wall"),
        (Prop, "wood_fence"),
        (Character, "hero"),
        (Model, "hero"),
        (Model, "heroine"),
        (Item, "coin"),
        (Item, "apple"),
        (Item, "potion"),
        (Item, "sword"),
        (Item, "key"),
        (Prop, "chest"),
        (Prop, "sign"),
        (Prop, "barrel"),
        (Prop, "well"),
        (Prop, "boulder"),
    ]
};

impl Workspace {
    /// Adds library assets (with their dependencies) to the project.
    pub fn library_to_project(&mut self, assets: &[AssetRef]) -> Result<String> {
        let report = self.library_merge(assets)?;
        Ok(format!("Added to the project: {}. Save the definitions to keep them.", report.summary()))
    }

    /// [`Workspace::library_to_project`] with what was merged: what came, what was there, what
    /// came under another id.
    pub fn library_merge(&mut self, assets: &[AssetRef]) -> Result<library::MergeReport> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().context("library not available")?;
        let b = Bundle::collect_with_needed_scripts(&lib.db, &lib.root, rustpg2d_engine::project::TILE_SIZE, "library", assets)?;
        let root = self.project.root.clone();
        let lib_root = lib.root.clone();
        let report = b.merge_into(&mut self.project.db, &root)?;
        // What came from a pack is remembered as that pack's: whose work it is (the game's
        // credits), and which version it came as (updates).
        let installed = crate::packs::installed_at(&lib_root);
        let mut noted = false;
        for (kind, id) in &report.added {
            let lib_id = report.renamed.iter().find(|(k, _, new)| k == kind && new == id).map_or(id, |(_, old, _)| old);
            let Some(p) = crate::packs::owner_of(&installed, &self.lib.lib.as_ref().expect("checked above").db, &lib_root, &(*kind, lib_id.clone())) else { continue };
            let m = &p.manifest;
            self.meta.assets.entry(crate::meta::Meta::key(*kind, id)).or_default().origin = Some(crate::meta::Origin { pack: m.id.clone(), version: m.version.clone() });
            self.meta.packs.insert(m.id.clone(), crate::meta::PackCredit { title: m.title.clone(), author: m.author.clone(), licence: m.licence.clone(), attribution: m.attribution.clone() });
            noted = true;
        }
        if noted {
            self.save_meta();
        }
        self.defs_dirty = true;
        self.after_scripts_merged();
        self.reload_assets();
        Ok(report)
    }

    /// Character `id` takes the look of the library's character `lib_id`: its model, pieces and
    /// colours, and what it wears and holds; the models, pieces and items they need come into
    /// the project (under other ids when the project has different ones of theirs). One step.
    pub fn look_from_library(&mut self, id: &str, lib_id: &str) -> Result<String, String> {
        use rustpg2d_engine::refactor::RefKind;
        let pos = self.project.db.characters.iter().position(|c| c.id == id).ok_or_else(|| format!("there is no character \"{id}\""))?;
        self.lib.ensure_loaded();
        let Some(theirs) = self.lib.lib.as_ref().and_then(|l| l.db.character(lib_id)).cloned() else {
            return Err(match &self.lib.error {
                Some(e) => format!("the asset library can't be read: {e}"),
                None => format!("the asset library has no character \"{lib_id}\""),
            });
        };
        let mut a = theirs.appearance.clone();
        let mut eq = theirs.equipment.clone();
        let mut need: Vec<AssetRef> = Vec::new();
        if !a.model.is_empty() {
            need.push((RefKind::Model, a.model.clone()));
        }
        need.extend(a.parts.values().filter(|p| *p != rustpg2d_engine::defs::NO_PART && !p.is_empty()).map(|p| (RefKind::Model, p.clone())));
        need.extend(rustpg2d_engine::defs::EquipSlot::ALL.iter().filter_map(|s| eq.item(*s)).map(|i| (RefKind::Item, i.to_string())));
        let lib_db = &self.lib.lib.as_ref().expect("read above").db;
        need.retain(|n| library::exists(lib_db, n));
        let report = self.library_merge(&need).map_err(|e| format!("{e:#}"))?;
        let renamed = |kind: RefKind, old: &str| report.renamed.iter().find(|(k, o, _)| *k == kind && o == old).map(|r| r.2.clone());
        if let Some(m) = renamed(RefKind::Model, &a.model) {
            a.model = m;
        }
        for p in a.parts.values_mut() {
            if let Some(m) = renamed(RefKind::Model, p) {
                *p = m;
            }
        }
        for slot in rustpg2d_engine::defs::EquipSlot::ALL {
            if let Some(new) = eq.item(slot).and_then(|i| renamed(RefKind::Item, i)) {
                crate::looks::wear(&mut eq, slot, Some(&new));
            }
        }
        let c = &self.project.db.characters[pos];
        let name = if c.name.is_empty() { c.id.clone() } else { c.name.clone() };
        let other = if theirs.name.is_empty() { lib_id.to_string() } else { theirs.name.clone() };
        let c = &mut self.project.db.characters[pos];
        (c.appearance, c.equipment) = (a, eq);
        self.begin(&format!("Change the look of {name}"));
        self.refresh_refs();
        self.stale = true;
        Ok(format!("{name} looks like the library's {other} now ({} came into the project)", crate::words::count_of(report.added.len(), "thing")))
    }

    /// Gives a project that was just made what a game starts with, from the asset library
    /// (what of [`BASICS`] the library has): ground to paint with, a hero who is the player's
    /// character, a few props and items; its first map gets grass. `name`: what the game is
    /// called. Everything is saved. Returns what was done, in words.
    pub fn start_with_basics(&mut self, name: &str) -> Result<String, String> {
        if !name.trim().is_empty() {
            self.project.config.name = name.trim().to_string();
            self.defs_dirty = true;
        }
        self.lib.ensure_loaded();
        let mut said = Vec::new();
        let want: Vec<AssetRef> = match &self.lib.lib {
            Some(lib) => BASICS.iter().map(|(k, id)| (*k, id.to_string())).filter(|a| rustpg2d_engine::library::exists(&lib.db, a)).collect(),
            None => Vec::new(),
        };
        if want.is_empty() {
            said.push("the asset library has none of the basics: the project starts empty".to_string());
        } else {
            let before: std::collections::BTreeSet<AssetRef> = library::all_assets(&self.project.db).into_iter().collect();
            self.library_to_project(&want).map_err(|e| format!("{e:#}"))?;
            // What came is the new game's own: noted, so the clean-up never offers it on leaving.
            for (kind, id) in library::all_assets(&self.project.db).into_iter().filter(|a| !before.contains(a)) {
                self.meta.assets.entry(crate::meta::Meta::key(kind, &id)).or_default().basics = true;
            }
            self.save_meta();
            said.push(format!("{} from the asset library", crate::words::count_of(want.len(), "thing")));
            let db = &self.project.db;
            let has = |id: &str| db.model(id).is_some();
            let (male, female) = (if has("hero") { "hero" } else { "" }, if has("heroine") { "heroine" } else { "" });
            let hero = db.character("hero").is_some();
            let c = &mut self.project.config;
            c.srd = !rustpg2d_engine::srd::rules::srd_content(db).is_empty();
            if hero {
                c.player = "hero".into();
                said.push("the hero is the player's character".into());
            }
            c.creation.body_male = male.into();
            c.creation.body_female = female.into();
            // Its first map: grass, when that came along and nothing is painted yet.
            let start = self.project.config.start_map.clone();
            if self.project.db.material("grass").is_some() && self.maps.contains(&start) {
                self.open_map(&start);
                if let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == start && d.map.materials.is_empty()) {
                    if let Some(v) = doc.map.material_value("grass") {
                        doc.map.ground.fill(v);
                        doc.mark_changed();
                        said.push(format!("grass on the map {start}"));
                    }
                }
            }
        }
        self.defs_dirty = true;
        self.save_all();
        Ok(said.join(", "))
    }

    /// A new definition that starts as an asset of the library: the asset comes into the project
    /// with what it needs (pictures, sounds, models, the script functions its events call) and
    /// the new one is it under the name given: its id is made from the name. With no name the
    /// asset is added as it is. A library asset the project has already stays, and the new one
    /// is a copy of the project's. One step of the history. Returns the new one's id.
    pub fn make_from_library(&mut self, kind: rustpg2d_engine::refactor::RefKind, lib_id: &str, name: &str) -> Result<String, String> {
        let name = name.trim();
        self.lib.ensure_loaded();
        if !self.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, lib_id)) {
            return Err(match &self.lib.error {
                Some(e) => format!("the asset library can't be read: {e}"),
                None => format!("the asset library has no {} \"{lib_id}\"", kind.label().to_lowercase()),
            });
        }
        let had = self.project.db.has(kind, lib_id);
        if had && name.is_empty() {
            return Err(format!("the project has \"{lib_id}\" already: give the new one a name to make a copy of it"));
        }
        self.library_to_project(&[(kind, lib_id.to_string())]).map_err(|e| format!("{e:#}"))?;
        let id = if name.is_empty() {
            lib_id.to_string()
        } else if !had && crate::defs::id_from_name(name) == lib_id {
            // (Called what the library's own is filed under: that one, under the name typed.)
            if let Some(mut value) = self.def_value(kind, lib_id) {
                if let Some(field) = ["name", "title"].into_iter().find(|f| value.get(*f).is_some_and(|v| v.is_string())) {
                    value[field] = serde_json::Value::String(name.to_string());
                    self.set_def_value(kind, lib_id, value)?;
                }
            }
            lib_id.to_string()
        } else {
            let id = self.make_def(kind, name, Some(lib_id))?;
            if !had {
                // (Only the new one was asked for: what it was made from goes again, what it needs stays.)
                self.delete_def(kind, lib_id, true)?;
            }
            id
        };
        self.begin(&format!("New {} from the library: {}", kind.label().to_lowercase(), if name.is_empty() { lib_id } else { name }));
        self.refresh_refs();
        self.stale = true;
        Ok(id)
    }

    /// One asset of the library with what it needs, as a small workspace of its own to look
    /// at: its pictures and its figure are drawn from it as from a project (what *New…* shows
    /// of the library asset picked). Nothing is written. None when the library has no such
    /// asset.
    pub fn library_look(&mut self, kind: rustpg2d_engine::refactor::RefKind, id: &str) -> Option<Workspace> {
        self.lib.ensure_loaded();
        self.library_look_of(kind, id)
    }

    /// [`Workspace::library_look`] of a library already read (None while it isn't: a list's
    /// pictures wait for it).
    pub fn library_look_of(&self, kind: rustpg2d_engine::refactor::RefKind, id: &str) -> Option<Workspace> {
        let lib = self.lib.lib.as_ref().filter(|l| l.db.has(kind, id))?;
        let bundle = Bundle::collect(&lib.db, &lib.root, rustpg2d_engine::project::TILE_SIZE, "", &[(kind, id.to_string())]).ok()?;
        // (Its files are read where they are: the library's folder.)
        let project = Project { root: lib.root.clone(), config: lib.config.clone(), db: bundle.db };
        Some(Workspace::with_project(project, true, self.gpu))
    }

    /// Sends project assets (with their dependencies and the script functions they need) to the
    /// asset library without asking: the AI agent server's `library_send`. `replace` overwrites
    /// the library's version of assets it already has (updating a library from the project its
    /// assets come from, e.g. the starter library from the example project) instead of adding
    /// them under new ids; `drop_script_triggers` leaves triggers that run the project's
    /// script functions behind.
    pub fn project_to_library(&mut self, assets: &[AssetRef], replace: bool, drop_script_triggers: bool) -> Result<String> {
        let b = Bundle::collect_for_library(&self.project.db, &self.project.root, rustpg2d_engine::project::TILE_SIZE, &self.project.config.name, assets, drop_script_triggers)?;
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_mut().with_context(|| self.lib.error.clone().unwrap_or_else(|| "library not available".into()))?;
        let report = if replace {
            let root = lib.root.clone();
            let r = b.replace_into(&mut lib.db, &root)?;
            lib.save_defs()?;
            r
        } else {
            library::add_to_library(lib, b)?
        };
        self.lib.tex_dirty = true;
        Ok(format!("Library ({}): {}", lib.root.display(), report.summary()))
    }

    /// What *Send to library* of `assets` meets before anything is sent: of them and what they
    /// need, the assets the library has under the same id with other content (its definition, or
    /// a picture, sound or model it shows). Identical ones are skipped by any send; these are asked
    /// about: replaced by the project's, or added beside as copies under new ids.
    pub fn library_differing(&mut self, assets: &[AssetRef]) -> Result<Vec<AssetRef>> {
        let b = Bundle::collect_for_library(&self.project.db, &self.project.root, rustpg2d_engine::project::TILE_SIZE, &self.project.config.name, assets, false)?;
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().with_context(|| self.lib.error.clone().unwrap_or_else(|| "library not available".into()))?;
        Ok(crate::packs::compare(&lib.db, &lib.root, &b).2)
    }

    /// *Send to library* as the window answers it: `replace` puts the project's versions in place
    /// of the library's (what is overwritten is copied beside the library first, as a pack's
    /// install does; not when the library is the repository's starter library, which git keeps),
    /// else what differs comes in as copies under new ids. Returns what was done.
    pub fn send_to_library(&mut self, assets: &[AssetRef], replace: bool) -> Result<String> {
        let mut backup = None;
        if replace && !self.library_differing(assets)?.is_empty() {
            let root = self.lib.lib.as_ref().context("library not available")?.root.clone();
            if !crate::repo_mode::is_starter_source(&root) {
                let b = Bundle::collect_for_library(&self.project.db, &self.project.root, rustpg2d_engine::project::TILE_SIZE, &self.project.config.name, assets, false)?;
                let files = crate::packs::files_differing(&root, &b);
                let names: Vec<&str> = assets.iter().map(|a| a.1.as_str()).collect();
                backup = Some(crate::packs::backup_touched(&root, &files, &[], &format!("sending {} to the library", names.join(", "))).map_err(anyhow::Error::msg)?);
            }
        }
        // (The engine's report says renames with an arrow, which the editor's font lacks.)
        let said = self.project_to_library(assets, replace, false)?.replace(" → ", " as ");
        Ok(match backup {
            Some(b) => format!("{said}. Backup of what was replaced: {}", b.display()),
            None => said,
        })
    }

    /// A merge may have appended functions to the project's scripts/library.rhai: an unchanged
    /// open copy of it in the script editor is reloaded.
    pub(crate) fn after_scripts_merged(&mut self) {
        let path = self.project.scripts_dir().join(library::LIBRARY_SCRIPT);
        if self.db.script_file.as_deref() == Some(path.as_path()) && !self.db.script_dirty {
            self.db.script_text = std::fs::read_to_string(&path).unwrap_or_default();
            self.db.script_saved = self.db.script_text.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::refactor::RefKind;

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

    #[test]
    fn a_character_takes_the_look_of_a_library_character_with_what_it_needs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-look-from-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(Project::load(&root.join("assets/starter_library")).unwrap());
        let theirs = ws.lib.lib.as_ref().unwrap().db.character("owlbear").expect("the library has an owlbear").appearance.clone();
        assert!(!ws.project.db.has(RefKind::Model, &theirs.model), "the example hasn't its model");
        let before = ws.project.db.character("guard").unwrap().clone();
        let said = ws.look_from_library("guard", "owlbear").unwrap();
        ws.history_frame(None);
        assert!(said.starts_with("Town Guard looks like the library's Owlbear now"), "{said}");
        let now = ws.project.db.character("guard").unwrap().clone();
        assert_eq!(now.appearance.model, theirs.model);
        assert!(ws.project.db.has(RefKind::Model, &theirs.model));
        assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Change the look of Town Guard"));
        assert!(ws.look_from_library("guard", "nobody_at_all").is_err());
        ws.undo().unwrap();
        assert_eq!(ws.project.db.character("guard").unwrap(), &before);
        let _ = std::fs::remove_dir_all(dir);
    }
}
