//! Renaming and deleting a file of the project's asset folders (`textures/`, `models/`, `sounds/`,
//! `materials/`, `fonts/`, `tilesets/`): what agents' `rename_file` and `delete_file` do. A
//! rename follows the file into every definition and the settings that name it (a field holding
//! exactly its path); a script or a plugin that mentions it can't be followed, so the rename is
//! refused then unless forced, as a delete is when anything names the file. Each is one step of
//! the history (`Extra::Written` puts the file back on undo); a deleted file is also copied into
//! `editor/backup/<time>/` first, as `map.delete_map` does.

use rustpg_content::unused::ASSET_DIRS;
use rustpg_engine::defs::Def;
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

use crate::history::{Extra, Written};
use crate::workspace::Workspace;

/// What names a file: the definitions and settings that hold its path (followed by a rename) and
/// the scripts and plugin files that mention it (not followed).
#[derive(Debug, Default, PartialEq)]
pub struct FileUsers {
    pub defs: Vec<(RefKind, String)>,
    pub settings: bool,
    pub texts: Vec<String>,
}

impl FileUsers {
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty() && !self.settings && self.texts.is_empty()
    }

    /// "the model hero, the settings, scripts/main.rhai" (at most `max` named, then how many more).
    pub fn said(&self, max: usize) -> String {
        // ("Sound" in a sentence is "sound"; "3D model" stays.)
        let word = |l: &str| if l.chars().nth(1).is_some_and(char::is_lowercase) { l.to_lowercase() } else { l.to_string() };
        let mut all: Vec<String> = self.defs.iter().map(|(k, id)| format!("{} {id}", word(k.label()))).collect();
        if self.settings {
            all.push("the game's settings".into());
        }
        all.extend(self.texts.iter().cloned());
        let more = if all.len() > max { format!(" and {} more", all.len() - max) } else { String::new() };
        all.truncate(max);
        format!("{}{more}", all.join(", "))
    }
}

/// Whether `v` holds the string `rel` anywhere; with `to`, each is replaced by it.
fn swap_strings(v: &mut Value, rel: &str, to: Option<&str>) -> bool {
    match v {
        Value::String(s) if s == rel => {
            if let Some(to) = to {
                *s = to.to_string();
            }
            true
        }
        Value::Array(a) => a.iter_mut().fold(false, |found, x| swap_strings(x, rel, to) | found),
        Value::Object(o) => o.values_mut().fold(false, |found, x| swap_strings(x, rel, to) | found),
        _ => false,
    }
}

/// `path` as a file of an asset folder: `/` separators, no `..`, under one of [`ASSET_DIRS`].
pub fn asset_rel(path: &str) -> Result<String, String> {
    let rel = path.trim().replace('\\', "/");
    let folder = rel.split('/').next().unwrap_or("");
    if !rustpg_engine::project::safe_rel(&rel) || !rel.contains('/') || !ASSET_DIRS.contains(&folder) {
        return Err(format!("\"{rel}\": give a path inside the project under {}/ (maps, definitions and scripts have tools of their own)", ASSET_DIRS.join("/, ")));
    }
    Ok(rel)
}

impl Workspace {
    /// What names the file `rel` (project-relative).
    pub fn file_users(&self, rel: &str) -> FileUsers {
        let db = &self.project.db;
        let mut out = FileUsers::default();
        for kind in RefKind::DEFS {
            let found: Vec<String> = rustpg_engine::with_def_kind!(kind, |T| T::list(db).iter().filter(|d| serde_json::to_value(d).is_ok_and(|mut v| swap_strings(&mut v, rel, None))).map(|d| d.id().to_string()).collect(), else => Vec::new());
            out.defs.extend(found.into_iter().map(|id| (kind, id)));
        }
        out.settings = swap_strings(&mut self.config_value(), rel, None);
        let plugins = self.project.root.join(rustpg_engine::plugins::PLUGINS_DIR);
        let mut texts = self.project.script_files();
        texts.extend(rustpg_engine::sys::files_in(&plugins).unwrap_or_default());
        for f in texts {
            if std::fs::read_to_string(&f).is_ok_and(|t| t.contains(rel)) {
                out.texts.push(f.strip_prefix(&self.project.root).unwrap_or(&f).to_string_lossy().replace('\\', "/"));
            }
        }
        out
    }

    /// Renames (or moves) the asset file `old` to `new`, both project-relative, the definitions
    /// and settings that name it following. Refused when a script or plugin mentions it, unless
    /// `force`. One step of the history.
    pub fn rename_file(&mut self, old: &str, new: &str, force: bool) -> Result<String, String> {
        if !self.project_open {
            return Err("no project is open".into());
        }
        let (old, new) = (asset_rel(old)?, asset_rel(new)?);
        let (from, to) = (self.project.root.join(&old), self.project.root.join(&new));
        if !from.is_file() {
            return Err(format!("there is no file {old} in the project"));
        }
        if old == new {
            return Ok(format!("{old} has that name already"));
        }
        let ext = |p: &str| p.rsplit_once('.').map(|(_, e)| e.to_lowercase());
        if ext(&old) != ext(&new) {
            return Err(format!("{new} must keep the file's kind (.{})", ext(&old).unwrap_or_default()));
        }
        if to.exists() {
            return Err(format!("{new} is there already: delete it first, or choose another name"));
        }
        let users = self.file_users(&old);
        if !users.texts.is_empty() && !force {
            return Err(format!("{old} is mentioned in {}, which a rename can't follow; change them and rename again, or rename anyway with force", users.texts.join(", ")));
        }
        let bytes = std::fs::read(&from).map_err(|e| format!("{old} can't be read: {e}"))?;
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        }
        std::fs::rename(&from, &to).map_err(|e| format!("{old} can't be renamed: {e}"))?;
        rustpg_engine::render::shared::forget(&from);
        rustpg_engine::render::shared::forget(&to);
        self.begin(&format!("Rename the file {old} to {new}"));
        for (kind, id) in &users.defs {
            if let Some(mut v) = self.def_value(*kind, id) {
                swap_strings(&mut v, &old, Some(&new));
                self.set_def_value(*kind, id, v)?;
            }
        }
        if users.settings {
            let mut v = self.config_value();
            swap_strings(&mut v, &old, Some(&new));
            self.set_config_value(v)?;
        }
        self.defs_dirty = true;
        self.db_hist.record(Extra::Written(Box::new(Written { files: vec![(from, Some(bytes)), (to, None)], docs: Vec::new() })));
        self.after_file_change();
        let followed = if users.defs.is_empty() && !users.settings { String::new() } else { format!("; followed in {}", FileUsers { texts: Vec::new(), ..users }.said(8)) };
        let left = if users.texts.is_empty() { String::new() } else { format!("; still the old name in {} (change it there)", users.texts.join(", ")) };
        Ok(format!("Renamed {old} to {new} (Undo renames it back){followed}{left}"))
    }

    /// Deletes the asset file `rel`, refused while anything names it unless `force`. A copy goes
    /// into `editor/backup/<time>/`; one step of the history (Undo brings it back).
    pub fn delete_file(&mut self, rel: &str, force: bool) -> Result<String, String> {
        if !self.project_open {
            return Err("no project is open".into());
        }
        let rel = asset_rel(rel)?;
        let path = self.project.root.join(&rel);
        if !path.is_file() {
            return Err(format!("there is no file {rel} in the project"));
        }
        let users = self.file_users(&rel);
        if !users.is_empty() && !force {
            return Err(format!("{rel} is used by {}: delete or change those first, or delete it anyway with force", users.said(8)));
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{rel} can't be read: {e}"))?;
        let (y, mo, d, h, mi, s) = rustpg_content::starter_update::utc_now();
        let stamp = format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}");
        let kept = self.project.root.join("editor").join("backup").join(&stamp).join(&rel);
        std::fs::create_dir_all(kept.parent().expect("a folder")).and_then(|_| crate::files::write_file(&kept, &bytes)).map_err(|e| format!("a copy of {rel} can't be kept in {}: {e}", kept.display()))?;
        std::fs::remove_file(&path).map_err(|e| format!("{rel} can't be deleted: {e}"))?;
        rustpg_engine::render::shared::forget(&path);
        self.begin(&format!("Delete the file {rel}"));
        self.db_hist.record(Extra::Written(Box::new(Written { files: vec![(path, Some(bytes))], docs: Vec::new() })));
        self.after_file_change();
        let left = if users.is_empty() { String::new() } else { format!("; {} name it still and find nothing now: the project check lists them", users.said(8)) };
        Ok(format!("Deleted {rel} (Undo brings it back; a copy is in editor/backup/{stamp}){left}"))
    }

    /// What follows a file renamed or deleted: the art read again, lists and checks looked at again.
    fn after_file_change(&mut self) {
        if self.gpu != crate::Gpu::No {
            self.reload_assets();
        }
        self.watch_resnapshot();
        self.refresh_refs();
        self.search_stale = true;
        self.stale = true;
        self.problems.stale = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-assetfiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        std::fs::create_dir_all(dir.join("sounds")).unwrap();
        std::fs::write(dir.join("sounds/bell.ogg"), b"bell").unwrap();
        std::fs::write(dir.join("sounds/stray.ogg"), b"stray").unwrap();
        ws.project.db.sounds.push(rustpg_engine::defs::SoundDef { id: "bell".into(), file: "sounds/bell.ogg".into(), volume: 1.0, caption: String::new(), loop_from: 0.0, loop_to: 0.0 });
        ws.project.db.reindex();
        ws.save_all().unwrap();
        ws.history_frame(None);
        (dir, ws)
    }

    /// A rename follows the file into the definition that names it, and Undo puts both back.
    #[test]
    fn a_renamed_file_is_followed_and_undone() {
        let (dir, mut ws) = project("rename");
        let said = ws.rename_file("sounds/bell.ogg", "sounds/chimes/bell.ogg", false).unwrap();
        ws.history_frame(None);
        assert!(said.contains("followed in sound bell"), "{said}");
        assert_eq!(ws.project.db.sound("bell").unwrap().file, "sounds/chimes/bell.ogg");
        assert!(dir.join("sounds/chimes/bell.ogg").is_file() && !dir.join("sounds/bell.ogg").exists());
        ws.save_all().unwrap();
        assert!(std::fs::read_to_string(dir.join("defs/sounds.ron")).unwrap().contains("sounds/chimes/bell.ogg"), "saved");
        ws.undo();
        assert_eq!(ws.project.db.sound("bell").unwrap().file, "sounds/bell.ogg");
        assert!(dir.join("sounds/bell.ogg").is_file() && !dir.join("sounds/chimes/bell.ogg").exists(), "the file is back");
        // Nothing leaves the project, nothing is written over, the kind stays.
        assert!(ws.rename_file("sounds/bell.ogg", "../bell.ogg", false).is_err());
        assert!(ws.rename_file("defs/sounds.ron", "sounds/x.ron", false).is_err());
        assert!(ws.rename_file("sounds/bell.ogg", "sounds/stray.ogg", false).unwrap_err().contains("there already"));
        assert!(ws.rename_file("sounds/bell.ogg", "sounds/bell.wav", false).unwrap_err().contains("kind"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A script that mentions the file stops the rename and the delete unless forced.
    #[test]
    fn a_script_naming_the_file_stops_it_unless_forced() {
        let (dir, mut ws) = project("script");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(dir.join("scripts/ring.rhai"), "fn ring() { log(\"sounds/stray.ogg\"); }\n").unwrap();
        let err = ws.rename_file("sounds/stray.ogg", "sounds/old.ogg", false).unwrap_err();
        assert!(err.contains("scripts/ring.rhai"), "{err}");
        assert!(ws.delete_file("sounds/stray.ogg", false).unwrap_err().contains("scripts/ring.rhai"));
        let said = ws.rename_file("sounds/stray.ogg", "sounds/old.ogg", true).unwrap();
        assert!(said.contains("still the old name in scripts/ring.rhai"), "{said}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A file in use is deleted only when forced; a copy is kept and Undo brings it back.
    #[test]
    fn a_deleted_file_is_kept_and_comes_back() {
        let (dir, mut ws) = project("delete");
        let err = ws.delete_file("sounds/bell.ogg", false).unwrap_err();
        assert!(err.contains("sound bell"), "{err}");
        let said = ws.delete_file("sounds/stray.ogg", false).unwrap();
        ws.history_frame(None);
        assert!(!dir.join("sounds/stray.ogg").exists());
        let stamp = said.split("editor/backup/").nth(1).and_then(|s| s.split(')').next()).expect("the backup's folder");
        assert_eq!(std::fs::read(dir.join("editor/backup").join(stamp).join("sounds/stray.ogg")).unwrap(), b"stray");
        ws.undo();
        assert_eq!(std::fs::read(dir.join("sounds/stray.ogg")).unwrap(), b"stray", "Undo brings it back");
        let said = ws.delete_file("sounds/bell.ogg", true).unwrap();
        assert!(said.contains("sound bell name it still"), "{said}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
