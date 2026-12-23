//! A definition's icon in the editor (0.42: a picture file of its own, [`rustpg_engine::icons`]):
//! a blank one made to draw on, a picture copied in, a library asset's taken, the file moved
//! with a rename, and what the Problems list says of definitions without one. Each change of a
//! definition's icon is one step of the history (the files it wrote are put back on undo).

use std::path::Path;

use rustpg_engine::icons;
use rustpg_engine::imageio::Rgba;
use rustpg_engine::refactor::RefKind;

use crate::history::{Extra, Written};
use crate::workspace::Workspace;

/// "item", "spell"… in a sentence.
fn word(kind: RefKind) -> String {
    kind.label().to_lowercase()
}

impl Workspace {
    /// The icon file `kind` `id` names ("" = none); None: no such definition, or a kind without
    /// icons ([`icons::KINDS`]).
    pub fn icon_of(&self, kind: RefKind, id: &str) -> Option<String> {
        icons::of(&self.project.db, kind, id).cloned()
    }

    /// Whether the icon `kind` `id` names is a file of the project.
    pub fn icon_there(&self, kind: RefKind, id: &str) -> bool {
        self.icon_of(kind, id).is_some_and(|f| !f.is_empty() && self.project.path(&f).is_file())
    }

    /// The icons were written: read again (the game and its Play tab read them when they start).
    pub fn icons_written(&mut self) {
        if self.gpu != crate::Gpu::No {
            self.assets.load_icons(&self.project);
        }
        self.stale = true;
        self.problems.stale = true;
    }

    /// Writes `bytes` as `kind` `id`'s icon file `rel` and names it there: one step of the history
    /// (`what` names it), the file as it was put back on undo.
    fn write_icon(&mut self, kind: RefKind, id: &str, rel: &str, bytes: &[u8], what: &str) -> Result<(), String> {
        let what = format!("{what}: {}", self.def_step_name(kind, id, None));
        self.write_icons(vec![(kind, id.to_string(), rel.to_string(), bytes.to_vec())], &what)
    }

    /// Writes each (kind, id, file, bytes) as that definition's icon file and names it there, all
    /// in one step of the history (`what`), the files as they were put back on undo.
    pub(crate) fn write_icons(&mut self, list: Vec<(RefKind, String, String, Vec<u8>)>, what: &str) -> Result<(), String> {
        if let Some((.., rel, _)) = list.iter().find(|(.., rel, _)| !rustpg_engine::project::safe_rel(rel)) {
            return Err(format!("{rel} isn't a place inside the project"));
        }
        let mut files = Vec::new();
        let mut failed = None;
        for (_, _, rel, bytes) in &list {
            let path = self.project.root.join(rel);
            let was = std::fs::read(&path).ok();
            if let Err(e) = std::fs::create_dir_all(path.parent().expect("a folder")).and_then(|_| crate::files::write_file(&path, bytes)) {
                failed = Some(format!("writing {rel}: {e}"));
                break;
            }
            rustpg_engine::render::shared::forget(&path);
            files.push((path, was));
        }
        if let Some(e) = failed {
            // (What was written goes back as it was.)
            for (path, was) in files {
                let _ = match was {
                    Some(b) => crate::files::write_file(&path, b),
                    None => std::fs::remove_file(&path),
                };
            }
            return Err(e);
        }
        self.begin(what);
        for (kind, id, rel, _) in &list {
            if let Some(f) = icons::of_mut(&mut self.project.db, *kind, id) {
                *f = rel.clone();
            }
        }
        self.defs_dirty = true;
        self.db_hist.record(Extra::Copied(Box::new(Written { files, docs: Vec::new() })));
        self.icons_written();
        Ok(())
    }

    /// The icon of `kind` `id` to draw on: the file it names, or (none named, or missing) a blank
    /// picture of 32 x 32 made at the place named or at the default place (`icons/<kind>/<id>.png`)
    /// and named. None named but a picture already at the default place: that one is named (never
    /// painted over). Returns the file.
    pub fn icon_to_draw(&mut self, kind: RefKind, id: &str) -> Result<String, String> {
        let now = self.icon_of(kind, id).ok_or_else(|| format!("there is no {} {id} with an icon", word(kind)))?;
        if !now.is_empty() && self.project.path(&now).is_file() {
            return Ok(now);
        }
        let rel = if now.is_empty() { icons::place(kind, id).expect("a kind with icons") } else { now };
        if let Ok(bytes) = std::fs::read(self.project.root.join(&rel)) {
            self.write_icon(kind, id, &rel, &bytes, "The icon at its usual place")?;
            return Ok(rel);
        }
        self.write_icon(kind, id, &rel, &icons::blank_png(icons::NEW_SIDE, icons::NEW_SIDE), "A blank icon")?;
        Ok(rel)
    }

    /// Picture `file` (a PNG up to [`icons::max_side`] pixels each way) becomes `kind` `id`'s icon,
    /// copied to the default place (`icons/<kind>/<id>.png`; a picture already there is replaced).
    pub fn icon_from_file(&mut self, kind: RefKind, id: &str, file: &Path) -> Result<String, String> {
        self.icon_of(kind, id).ok_or_else(|| format!("there is no {} {id} with an icon", word(kind)))?;
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.icon_from_bytes(kind, id, &bytes, &file.display().to_string())
    }

    /// [`Self::icon_from_file`] of a picture's bytes (`from`: where it came from, for what is said).
    pub fn icon_from_bytes(&mut self, kind: RefKind, id: &str, bytes: &[u8], from: &str) -> Result<String, String> {
        let img = Rgba::decode(bytes).map_err(|e| format!("{from} is no PNG picture: {e:#}"))?;
        let most = icons::max_side(kind);
        if img.w > most || img.h > most || img.w == 0 || img.h == 0 {
            return Err(format!("{from} is {} x {} pixels: {} is at most {most} x {most}", img.w, img.h, if kind == RefKind::Prop { "a prop's picture" } else { "an icon" }));
        }
        let rel = icons::place(kind, id).ok_or_else(|| format!("a {} has no icon", word(kind)))?;
        // (Written as the PNG it is: the same pixels, the file's own bytes.)
        self.write_icon(kind, id, &rel, bytes, if kind == RefKind::Prop { "Picture" } else { "Icon" })?;
        Ok(format!("The {} {id} has the {} {rel} ({} x {})", word(kind), if kind == RefKind::Prop { "picture" } else { "icon" }, img.w, img.h))
    }

    /// The asset library's `kind` `lib_id`'s icon becomes `kind` `id`'s, copied to its default place.
    pub fn icon_from_library(&mut self, kind: RefKind, id: &str, lib_id: &str) -> Result<String, String> {
        self.lib.ensure_loaded();
        let lib = self.lib.lib.as_ref().ok_or("the asset library isn't there")?;
        let file = icons::of(&lib.db, kind, lib_id).filter(|f| !f.is_empty()).ok_or_else(|| format!("the library has no {} {lib_id} with an icon", word(kind)))?;
        let bytes = std::fs::read(lib.root.join(file)).map_err(|e| format!("the library's {file}: {e}"))?;
        let from = format!("the library's {lib_id}");
        self.icon_from_bytes(kind, id, &bytes, &from)
    }

    /// The library's definitions of `kind` with an icon: (id, name), for *From library…*.
    pub fn library_icons(&mut self, kind: RefKind) -> Vec<(String, String)> {
        self.lib.ensure_loaded();
        let Some(lib) = self.lib.lib.as_ref() else { return Vec::new() };
        let db = &lib.db;
        let name = |id: &str| -> Option<String> {
            Some(match kind {
                RefKind::Item => db.item(id)?.name.clone(),
                RefKind::Spell => db.spell(id)?.name.clone(),
                RefKind::Achievement => db.achievements.iter().find(|d| d.id == id)?.name.clone(),
                RefKind::Character => db.character(id)?.name.clone(),
                RefKind::Vehicle => db.vehicle(id)?.name.clone(),
                RefKind::Prop => db.prop(id)?.name.clone(),
                RefKind::Feat => db.feat(id)?.name.clone(),
                RefKind::God => db.god(id)?.name.clone(),
                _ => return None,
            })
        };
        let mut out: Vec<(String, String)> = icons::named(db).into_iter().filter(|(f, k, id)| *k == kind && icons::of(db, kind, id) == Some(f)).map(|(_, _, id)| (name(&id).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone()), id)).map(|(n, id)| (id, n)).collect();
        out.sort_by_key(|a| a.1.to_lowercase());
        out
    }

    /// `kind` `old` was renamed `new`: its icon at the default place moves to the new id's
    /// (`icons/items/old.png` to `icons/items/new.png`), a character's moods' portraits with it.
    /// Returns the files moved (as they were: put back by the rename back).
    pub(crate) fn icon_follows_rename(&mut self, kind: RefKind, old: &str, new: &str) -> Vec<String> {
        let mut moved = Vec::new();
        let Some(old_place) = icons::place(kind, old) else { return moved };
        let mut pairs = vec![(old_place, icons::place(kind, new).expect("a kind with icons"))];
        if kind == RefKind::Character {
            if let Some(c) = self.project.db.character(new) {
                pairs.extend(c.moods.keys().map(|m| (icons::mood_place(old, m), icons::mood_place(new, m))));
            }
        }
        for (from, to) in pairs {
            let (a, b) = (self.project.root.join(&from), self.project.root.join(&to));
            let named = icons::named(&self.project.db).iter().any(|(f, k, id)| *f == from && *k == kind && id == new);
            if !named || !a.is_file() || b.exists() || std::fs::create_dir_all(b.parent().expect("a folder")).and_then(|_| std::fs::rename(&a, &b)).is_err() {
                continue;
            }
            rustpg_engine::render::shared::forget(&a);
            rustpg_engine::render::shared::forget(&b);
            // (The definition and the settings name the new place.)
            rustpg_engine::icons::for_each_mut(&mut self.project.db, &mut |f| {
                if *f == from {
                    *f = to.clone();
                }
            });
            moved.push(format!("{from} -> {to}"));
        }
        if !moved.is_empty() {
            self.defs_dirty = true;
            self.icons_written();
        }
        moved
    }

    /// The definitions whose icon is wanting: (kind, id, what is wrong), for the Problems list:
    /// none named (an item, a spell or an achievement shows a plain stand-in), a file that isn't
    /// there or no picture, a picture larger than [`icons::max_side`]. (A prop without a picture is
    /// none: the editor shows its model.)
    pub fn icon_problems(&self) -> Vec<(RefKind, String, String)> {
        let db = &self.project.db;
        let mut out = Vec::new();
        let mut seen = std::collections::HashMap::new();
        let mut look = |file: &str, most: u32| -> Option<String> {
            seen.entry((file.to_string(), most))
                .or_insert_with(|| match std::fs::read(self.project.path(file)) {
                    Err(_) => Some(format!("its icon {file} isn't there")),
                    Ok(b) => match Rgba::decode(&b) {
                        Err(_) => Some(format!("its icon {file} is no PNG picture")),
                        Ok(i) if i.w > most || i.h > most => Some(format!("its icon {file} is {} x {} pixels (at most {most} x {most})", i.w, i.h)),
                        Ok(_) => None,
                    },
                })
                .clone()
        };
        for (file, kind, id) in icons::named(db) {
            if let Some(wrong) = look(&file, icons::max_side(kind)) {
                // (A prop's is its picture.)
                out.push((kind, id, if kind == RefKind::Prop { wrong.replacen("its icon", "its picture", 1) } else { wrong }));
            }
        }
        // (Characters and vehicles without a picture show their model and a plain mark: no problem.)
        let without = db.items.iter().filter(|d| d.icon.is_empty()).map(|d| (RefKind::Item, &d.id)).chain(db.spells.iter().filter(|d| d.icon.is_empty()).map(|d| (RefKind::Spell, &d.id))).chain(db.achievements.iter().filter(|d| d.icon.is_empty()).map(|d| (RefKind::Achievement, &d.id))).chain(db.feats.iter().filter(|d| d.icon.is_empty()).map(|d| (RefKind::Feat, &d.id))).chain(db.gods.iter().filter(|d| d.icon.is_empty()).map(|d| (RefKind::God, &d.id)));
        for (kind, id) in without {
            out.push((kind, id.clone(), "it has no icon: a plain square stands in (Draw… or Browse… on its tab)".to_string()));
        }
        if !self.project.config.player_portrait.is_empty() {
            if let Some(wrong) = look(&self.project.config.player_portrait.clone(), icons::MAX_SIDE) {
                out.push((RefKind::Character, self.project.config.player.clone(), format!("the player's portrait: {}", wrong.trim_start_matches("its icon "))));
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-icons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.items.push(rustpg_engine::defs::ItemDef::fresh("lantern"));
        ws.history_frame(None);
        (dir, ws)
    }

    #[test]
    fn a_blank_icon_is_made_to_draw_on_and_undone() {
        let (dir, mut ws) = project("blank");
        assert!(ws.icon_problems().iter().any(|(k, id, w)| *k == RefKind::Item && id == "lantern" && w.contains("no icon")));
        assert_eq!(ws.icon_to_draw(RefKind::Item, "lantern").unwrap(), "icons/items/lantern.png");
        ws.history_frame(None);
        let img = Rgba::decode(&std::fs::read(dir.join("icons/items/lantern.png")).unwrap()).unwrap();
        assert_eq!((img.w, img.h), (32, 32));
        assert_eq!(ws.project.db.item("lantern").unwrap().icon, "icons/items/lantern.png");
        assert!(ws.icon_problems().iter().all(|(_, id, _)| id != "lantern"));
        // Asked again: the same file, nothing written.
        assert_eq!(ws.icon_to_draw(RefKind::Item, "lantern").unwrap(), "icons/items/lantern.png");
        // Undone: no icon, no file.
        ws.undo();
        assert!(ws.project.db.item("lantern").unwrap().icon.is_empty());
        assert!(!dir.join("icons/items/lantern.png").exists());
        // A file named but missing: the Problems list says so.
        ws.project.db.items[0].icon = "icons/items/gone.png".into();
        assert!(ws.icon_problems().iter().any(|(_, id, w)| id == "lantern" && w == "its icon icons/items/gone.png isn't there"));
        // None named, but a picture at its usual place: that one is named, its pixels kept.
        ws.project.db.items[0].icon.clear();
        let red = Rgba { w: 2, h: 2, px: [200, 30, 30, 255].repeat(4) }.encode().unwrap();
        std::fs::create_dir_all(dir.join("icons/items")).unwrap();
        std::fs::write(dir.join("icons/items/lantern.png"), &red).unwrap();
        assert_eq!(ws.icon_to_draw(RefKind::Item, "lantern").unwrap(), "icons/items/lantern.png");
        assert_eq!(ws.project.db.item("lantern").unwrap().icon, "icons/items/lantern.png");
        assert_eq!(std::fs::read(dir.join("icons/items/lantern.png")).unwrap(), red);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_picture_is_copied_in_and_follows_a_rename() {
        let (dir, mut ws) = project("copy");
        let mut img = Rgba::new(24, 24);
        img.set(3, 4, [200, 10, 10, 255]);
        let src = dir.join("art.png");
        std::fs::write(&src, img.encode().unwrap()).unwrap();
        let said = ws.icon_from_file(RefKind::Item, "lantern", &src).unwrap();
        assert_eq!(said, "The item lantern has the icon icons/items/lantern.png (24 x 24)");
        assert_eq!(std::fs::read(dir.join("icons/items/lantern.png")).unwrap(), std::fs::read(&src).unwrap());
        // Too large: refused.
        std::fs::write(&src, Rgba::new(65, 20).encode().unwrap()).unwrap();
        assert!(ws.icon_from_file(RefKind::Item, "lantern", &src).unwrap_err().contains("at most 64 x 64"));
        ws.history_frame(None);
        // Renamed: the icon at its default place goes with it.
        ws.try_rename_id(RefKind::Item, "lantern", "lamp").unwrap();
        assert_eq!(ws.project.db.item("lamp").unwrap().icon, "icons/items/lamp.png");
        assert!(dir.join("icons/items/lamp.png").is_file() && !dir.join("icons/items/lantern.png").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
