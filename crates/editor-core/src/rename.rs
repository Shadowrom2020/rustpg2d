//! Renaming ids: a definition, a map or a prop's state, with every reference in the definitions,
//! the project settings, every map and the scripts following.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::refactor::{self, RefKind};

use crate::history::{Extra, Written};
use crate::workspace::Workspace;

/// Ids are letters, digits, `_` and `-`.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Renames a prop state in "Set prop state" actions and "Prop state" conditions aimed at "self".
pub fn rename_state_in_triggers(ts: &mut [rustpg_engine::events::Trigger], old: &str, new: &str) {
    use rustpg_engine::events::{Action, Cond};
    fn actions(acts: &mut [Action], old: &str, new: &str) {
        rustpg_engine::events::walk_actions_mut(acts, &mut |a| match a {
            Action::SetState { target, state } if (target == "self" || target.is_empty()) && state == old => *state = new.to_string(),
            Action::If { conditions, .. } => conds(conditions, old, new),
            Action::Choice { shown_if, .. } => shown_if.iter_mut().for_each(|c| conds(c, old, new)),
            _ => {}
        });
    }
    fn conds(cs: &mut [rustpg_engine::events::Condition], old: &str, new: &str) {
        for c in cs {
            if let Cond::PropState { target, state } = &mut c.cond {
                if (target == "self" || target.is_empty()) && state == old {
                    *state = new.to_string();
                }
            }
        }
    }
    for t in ts {
        conds(&mut t.conditions, old, new);
        actions(&mut t.actions, old, new);
    }
}

impl Workspace {
    /// Follows a renamed prop state in placed props (open maps and maps on disk): their start
    /// state, lock / container overrides and their own triggers aimed at "self". (The state
    /// itself was renamed in the definition by the caller.)
    pub fn rename_prop_state(&mut self, prop: &str, old: &str, new: &str) {
        let fix = |e: &mut EntityInstance| {
            if e.kind != EntityKind::Prop || e.def != prop {
                return false;
            }
            let before = format!("{:?}{:?}{:?}{:?}", e.state, e.lock, e.container, e.triggers);
            if e.state == old {
                e.state = new.to_string();
            }
            if let Some(l) = &mut e.lock {
                if let rustpg_engine::defs::OnUnlock::ToState { state } = &mut l.on_unlock {
                    if state == old {
                        *state = new.to_string();
                    }
                }
            }
            if let Some(c) = &mut e.container {
                if c.open_state == old {
                    c.open_state = new.to_string();
                }
            }
            rename_state_in_triggers(&mut e.triggers, old, new);
            before != format!("{:?}{:?}{:?}{:?}", e.state, e.lock, e.container, e.triggers)
        };
        let mut changed = 0;
        let mut open = Vec::new();
        for doc in self.doc.iter_mut().chain(self.parked.values_mut()) {
            open.push(doc.map.name.clone());
            let n = doc.map.entities.iter_mut().map(|e| fix(e) as usize).sum::<usize>();
            if n > 0 {
                changed += n;
                doc.mark_changed();
            }
        }
        for m in self.maps.clone() {
            if open.contains(&m) {
                continue;
            }
            let Ok(mut map) = self.project.load_map(&m) else { continue };
            let n = map.entities.iter_mut().map(|e| fix(e) as usize).sum::<usize>();
            if n > 0 && self.project.save_map(&map).is_ok() {
                changed += n;
            }
        }
        self.defs_dirty = true;
        self.db_hist.record(Extra::StateRename { prop: prop.to_string(), old: old.to_string(), new: new.to_string() });
        self.set_status(format!("Renamed state '{old}' to '{new}' of '{prop}' ({changed} placed prop(s) updated). Save the definitions to keep it."));
    }

    /// [`Self::try_rename_id`], its outcome as the status message.
    pub fn rename_id(&mut self, kind: RefKind, old: &str, new: &str) {
        match self.try_rename_id(kind, old, new) {
            Ok(msg) => self.set_status(msg),
            Err(e) => self.set_status(e),
        }
    }

    /// Renames `old` to `new` everywhere (its definition or map file, project settings, every
    /// map, scripts) and says what changed. The definitions are saved at once: the maps on disk
    /// already name the new id.
    pub fn try_rename_id(&mut self, kind: RefKind, old: &str, new: &str) -> Result<String, String> {
        let new = new.trim();
        if new == old || new.is_empty() {
            return Err("the new id is empty or the same as the old one".into());
        }
        if !valid_name(new) {
            return Err("Ids may only contain letters, digits, '_' and '-'".into());
        }
        let taken = if kind == RefKind::Map { self.maps.iter().any(|m| m == new) } else { self.project.db.has(kind, new) };
        if taken {
            return Err(format!("'{new}' is already used"));
        }
        // The thing itself.
        if kind == RefKind::Map {
            if let Err(e) = self.project.rename_map_file(old, new) {
                return Err(format!("Rename failed: {e:#}"));
            }
            for m in &mut self.maps {
                if m == old {
                    *m = new.to_string();
                }
            }
            self.maps.sort();
            // An open map of that name follows.
            if let Some(mut d) = self.parked.remove(old) {
                d.map.name = new.to_string();
                self.parked.insert(new.to_string(), d);
            }
            if let Some(d) = self.doc.as_mut().filter(|d| d.map.name == old) {
                d.map.name = new.to_string();
            }
        } else {
            self.project.db.rename(kind, old, new);
        }
        // (A clip being made for the model follows.)
        if let Some(e) = (kind == RefKind::Model).then_some(old).and_then(|old| self.made.edits.remove(old)) {
            self.made.edits.insert(new.to_string(), e);
        }
        if let Some(p) = self.made.pose.as_mut().filter(|p| kind == RefKind::Model && p.model == old) {
            p.model = new.to_string();
        }
        // (Its icon at the default place moves with it: `icons/items/old.png` to `new.png`.)
        let icons = self.icon_follows_rename(kind, old, new);
        let (refs, maps_changed, scripts, errors, _) = self.rename_references(kind, old, new);
        let mut msg = format!("Renamed '{old}' to '{new}' (written to the project): {refs} reference(s) updated in {maps_changed} map file(s)");
        if !scripts.is_empty() {
            msg.push_str(&format!(", scripts: {}", scripts.join(", ")));
        }
        if !icons.is_empty() {
            msg.push_str(&format!(", icon moved: {}", icons.join(", ")));
        }
        if !errors.is_empty() {
            msg = format!("{msg}; errors: {}", errors.join("; "));
        }
        self.meta_renamed(kind, old, new);
        self.db_hist.record(Extra::Rename { kind, old: old.to_string(), new: new.to_string() });
        self.gone.push((kind, old.to_string(), Some(new.to_string())));
        Ok(msg)
    }

    /// Everything that names `old` (definitions, settings, every map on disk and open,
    /// scripts) names `new` instead; the definitions are saved. Returns how many references
    /// changed, in how many map files, the scripts' changed lines, what went wrong, and the
    /// files written and open maps changed as they were before (to undo it).
    fn rename_references(&mut self, kind: RefKind, old: &str, new: &str) -> (usize, usize, Vec<String>, Vec<String>, Written) {
        let mut refs = refactor::rename_in_db(&mut self.project.db, &mut self.project.config, kind, old, new);
        let mut was = Written::default();
        // Every map on disk, then the open ones (which may have unsaved edits).
        let mut maps_changed = 0;
        let mut errors = Vec::new();
        for name in self.maps.clone() {
            match self.project.load_map(&name) {
                Ok(mut map) => {
                    let n = refactor::rename_in_map(&mut map, kind, old, new);
                    if n > 0 {
                        refs += n;
                        maps_changed += 1;
                        let path = self.project.map_path(&name);
                        was.files.push((path.clone(), std::fs::read(&path).ok()));
                        if let Err(e) = self.project.save_map(&map) {
                            errors.push(format!("{name}: {e:#}"));
                        }
                    }
                }
                Err(e) => errors.push(format!("{name}: {e:#}")),
            }
        }
        for doc in self.doc.iter_mut().chain(self.parked.values_mut()) {
            let (before, dirty) = (doc.map.clone(), doc.is_dirty());
            if refactor::rename_in_map(&mut doc.map, kind, old, new) > 0 {
                was.docs.push((before.name.clone(), Box::new(before), dirty));
                // Old snapshots still contain the old id.
                doc.mark_changed();
                doc.clear_history();
            }
        }
        errors.extend(self.save_defs().err());
        if matches!(kind, RefKind::Material | RefKind::Texture | RefKind::Sound) {
            self.reload_assets();
        }
        self.refresh_refs();
        // Ids passed to script functions (give_item("old"), teleport("old", ...), ...).
        let scripts = self.rename_in_scripts(kind, old, new, &mut errors, &mut was);
        (refs, maps_changed, scripts, errors, was)
    }

    /// Puts back the files a step wrote at once and the open maps it changed (undo / redo of a
    /// fix across the project): `was` then holds the side they were on, for the way back. Returns the files that could
    /// not be put back, with why (each is whole, as it was).
    pub(crate) fn swap_written(&mut self, was: &mut Written) -> Vec<String> {
        let mut failed = Vec::new();
        for (path, bytes) in &mut was.files {
            let now = std::fs::read(&*path).ok();
            let res = match bytes {
                Some(b) => crate::files::write_file(&*path, b),
                None => std::fs::remove_file(&*path),
            };
            if let Err(e) = res {
                rustpg_engine::say!(Editor, "putting back {}: {e}", path.display());
                // (Nothing there and nothing to be there is no failure.)
                if now.is_some() || bytes.is_some() {
                    failed.push(format!("{} could not be put back: {e}", path.display()));
                }
            }
            rustpg_engine::sys::file_changed(path);
            *bytes = now;
        }
        for (name, map, dirty) in &mut was.docs {
            if let Some(doc) = self.doc.iter_mut().chain(self.parked.values_mut()).find(|d| d.map.name == *name) {
                let now_dirty = doc.is_dirty();
                std::mem::swap(&mut doc.map, &mut **map);
                doc.clear_history();
                // (As it was then: a map that was saved is again, its file written back above.)
                if *dirty {
                    doc.mark_changed();
                } else {
                    doc.mark_saved();
                }
                *dirty = now_dirty;
            }
        }
        if !was.files.is_empty() {
            self.scripts_rev += 1;
            self.watch_resnapshot();
        }
        // A map's file written back (a deleted map undone) or taken away again (redone): the list
        // of maps follows, and a map gone again leaves the open ones.
        let maps_dir = self.project.maps_dir();
        if was.files.iter().any(|(p, _)| p.parent() == Some(maps_dir.as_path()) && p.extension().is_some_and(|e| e == "map")) {
            self.maps = self.project.list_maps();
            for (p, _) in &was.files {
                let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if p.parent() == Some(maps_dir.as_path()) && !p.exists() {
                    self.close_map(&name);
                    self.gone.push((RefKind::Map, name, None));
                }
            }
            self.refresh_refs();
            self.search_stale = true;
        }
        self.stale = true;
        self.problems.stale = true;
        failed
    }

    /// *Use another*: something names `missing`, which doesn't exist; every place that does
    /// names `to` instead (definitions, settings, maps, scripts: written at once, as a rename
    /// is; undo writes them back). Says what changed.
    pub fn use_another(&mut self, kind: RefKind, missing: &str, to: &str) -> Result<String, String> {
        let there = |ws: &Workspace, id: &str| if kind == RefKind::Map { ws.maps.iter().any(|m| m == id) } else { ws.project.db.has(kind, id) };
        if there(self, missing) {
            return Err(format!("{} \"{missing}\" exists: nothing is wrong with what names it", kind.label().to_lowercase()));
        }
        if !there(self, to) {
            return Err(format!("there is no {} \"{to}\"", kind.label().to_lowercase()));
        }
        self.begin(&format!("Use {to} for the missing {} {missing}", kind.label().to_lowercase()));
        let (refs, maps_changed, scripts, errors, was) = self.rename_references(kind, missing, to);
        if refs == 0 && scripts.is_empty() {
            return Err(format!("nothing names {} \"{missing}\" in a way the editor can change: go there and pick another by hand", kind.label().to_lowercase()));
        }
        // (Undone, the files it wrote are written back.)
        self.db_hist.record(Extra::Written(Box::new(was)));
        let mut msg = format!("What named '{missing}' names '{to}' now (written to the project): {refs} reference(s), {maps_changed} map file(s)");
        if !scripts.is_empty() {
            msg.push_str(&format!(", scripts: {}", scripts.join(", ")));
        }
        if !errors.is_empty() {
            msg = format!("{msg}; errors: {}", errors.join("; "));
        }
        self.refresh_problems();
        Ok(msg)
    }

    /// Applies a rename to the project's scripts (backups as `<file>.rhai.bak`). Returns
    /// "file:line,line" for every changed file. Whoever shows a script reloads it when
    /// [`Workspace::scripts_rev`] moved.
    fn rename_in_scripts(&mut self, kind: RefKind, old: &str, new: &str, errors: &mut Vec<String>, was: &mut Written) -> Vec<String> {
        let mut changed = Vec::new();
        for f in self.project.script_files() {
            let Ok(disk) = std::fs::read_to_string(&f) else { continue };
            let (text, lines) = rustpg_engine::script_refs::rename_in_script(&disk, kind, old, new);
            if lines.is_empty() {
                continue;
            }
            was.files.push((f.clone(), Some(disk.clone().into_bytes())));
            let mut bak = f.clone().into_os_string();
            bak.push(".bak");
            if let Err(e) = crate::files::write_file(&bak, &disk).and_then(|_| crate::files::write_file(&f, &text)) {
                errors.push(format!("{}: {e}", f.display()));
                continue;
            }
            let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
            changed.push(format!("{name}:{}", lines.join(",")));
        }
        if !changed.is_empty() {
            self.scripts_rev += 1;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rename is written to the project at once (the maps that aren't open name the new id on
    /// disk, so the definitions must too), it says so, and undo writes everything back.
    #[test]
    fn a_rename_is_written_at_once_and_undo_writes_it_back() {
        let dir = std::env::temp_dir().join(format!("rustpg-rename-written-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::Item, "Sword", None).unwrap();
        ws.open_map("start");
        let ts = ws.ts();
        ws.place_entity(EntityKind::Item, "sword", gfx::prelude::vec2(3.5 * ts, 3.5 * ts)).unwrap();
        ws.save_all().unwrap();
        ws.history_frame(None);
        // (The map isn't open: it is renamed on disk.)
        ws.close_map("start");
        let on_disk = |dir: &std::path::Path| {
            let p = rustpg_engine::project::Project::load(dir).unwrap();
            let placed = p.load_map("start").unwrap().entities.iter().map(|e| e.def.clone()).collect::<Vec<_>>();
            (p.db.item("sword").is_some(), p.db.item("blade").is_some(), placed)
        };
        let said = ws.run_line("edit.rename item sword blade").unwrap();
        assert!(said.contains("(written to the project)"), "{said}");
        assert_eq!(on_disk(&dir), (false, true, vec!["blade".to_string()]));
        assert!(!ws.is_dirty(), "nothing waits: it was written");
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!(on_disk(&dir), (true, false, vec!["sword".to_string()]), "undone: written back");

        // A script that can't be written back (a folder stands where the file beside it goes): undo says so, and the
        // script is whole as it was.
        let script = dir.join("scripts/main.rhai");
        std::fs::write(&script, "fn gift() {\n    give_item(\"swrod\", 1);\n}\n").unwrap();
        ws.refresh_refs();
        ws.use_another(RefKind::Item, "swrod", "sword").unwrap();
        ws.history_frame(None);
        let mended = std::fs::read_to_string(&script).unwrap();
        assert!(mended.contains("give_item(\"sword\""), "{mended}");
        std::fs::create_dir(dir.join("scripts/.main.rhai.writing")).unwrap();
        ws.undo().unwrap();
        assert!(ws.status.0.contains("main.rhai could not be put back"), "{}", ws.status.0);
        assert_eq!(std::fs::read_to_string(&script).unwrap(), mended, "whole, as it was");
        let _ = std::fs::remove_dir_all(dir);
    }
}
