//! The export's project check (`rustpg_content::release::check`) as the editor asks it after
//! every write of an agent, every refresh of *Problems* and every `project_info`: answered again
//! only when something it reads changed. The check reads the project's settings, the files the
//! definitions name, the translations and plugins it offers, the list of maps, and loads the
//! start map from its file to look for its spawn point; on the stress project (a 200 x 200 start
//! map with 3,500 things) that load was most of an agent's `place_entity` (`[perf] editor
//! step=after_write_check`). What it reads is gathered cheaply here ([`CheckKey`]: the settings as
//! text, each named file's path and whether it is there, the start map's spawn point from the map
//! open in the editor or else its file's stamp …): the same key, the same answer, so what an agent
//! reads back is never older than the project.

use rustpg_content::release::Check;

use crate::filestamp::FileStamp;
use crate::workspace::Workspace;

/// Everything [`rustpg_content::release::check`]'s errors and warnings depend on.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CheckKey {
    /// `project.ron` as it is in the editor (start map and spawn, player, tile size, languages,
    /// fonts, plugins).
    config: String,
    /// The maps there are.
    maps: Vec<String>,
    /// The start map's spawn point: there or not, from the map open in the editor when its file
    /// is as the editor wrote or read it, else the file's stamp (the check reads the file).
    start: StartMap,
    /// Whether the player character is defined.
    player: bool,
    /// The files the definitions and fonts name, each with whether it is there.
    files: Vec<(String, bool)>,
    /// The fonts the settings use that are defined.
    fonts: Vec<bool>,
    /// The offered languages' files: there or not.
    langs: Vec<bool>,
    /// The enabled plugins: their folder's and `plugin.ron`'s stamps.
    plugins: Vec<(FileStamp, FileStamp)>,
}

#[derive(Clone, Debug, PartialEq, Default)]
enum StartMap {
    #[default]
    None,
    Open(bool),
    File(FileStamp),
}

/// The last check and what it was asked of.
#[derive(Default)]
pub struct CheckMemo {
    last: Option<(CheckKey, Vec<String>, Vec<String>)>,
    /// Checks run and answered from the memo (for tests and `[perf]`).
    pub runs: u32,
    pub reused: u32,
}

impl Workspace {
    /// What the project check depends on, now.
    fn check_key(&self) -> CheckKey {
        let p = &self.project;
        let root = &p.root;
        let cfg = &p.config;
        let db = &p.db;
        let in_memory = self.doc.iter().chain(self.parked.values()).find(|d| d.map.name == cfg.start_map);
        let maps = p.list_maps();
        let file = p.map_path(&cfg.start_map);
        let start = match in_memory {
            _ if !maps.contains(&cfg.start_map) => StartMap::None,
            Some(d) if !d.is_dirty() && self.watch.as_known(&file) => StartMap::Open(d.map.zones.iter().any(|z| z.name == cfg.start_spawn)),
            _ => StartMap::File(FileStamp::of(&file)),
        };
        let models = db.models.iter().flat_map(|d| d.files());
        let item_models = db.items.iter().filter_map(|d| d.model.as_ref().map(|m| &m.file));
        let fonts = cfg.fonts.ids().filter_map(|id| db.font(id)).flat_map(|d| std::iter::once(&d.file).chain((!d.license.is_empty()).then_some(&d.license)));
        let named = db.textures.iter().map(|d| &d.image).chain(db.materials.iter().flat_map(|d| std::iter::once(&d.texture).chain([&d.second_texture, &d.detail, &d.wall_texture].into_iter().filter(|f| !f.is_empty())))).chain(db.sounds.iter().map(|d| &d.file)).chain(models).chain(item_models).chain(fonts);
        CheckKey {
            config: ron::to_string(cfg).unwrap_or_default(),
            start,
            maps,
            player: db.character(&cfg.player).is_some(),
            files: named.map(|rel| (rel.clone(), !rel.is_empty() && root.join(rel).exists())).collect(),
            fonts: cfg.fonts.ids().map(|id| db.font(id).is_some()).collect(),
            langs: cfg.languages.iter().map(|code| root.join(format!("lang/{code}.ron")).exists()).collect(),
            plugins: cfg.plugins.iter().filter(|r| r.enabled).map(|r| {
                let dir = root.join(rustpg_engine::plugins::PLUGINS_DIR).join(&r.id);
                (FileStamp::of(&dir), FileStamp::of(&dir.join("plugin.ron")))
            }).collect(),
        }
    }

    /// The export's project check of the project as it is on disk and in the editor: run again
    /// only when what it reads changed since the last time ([`CheckKey`]).
    pub fn project_check(&mut self) -> Check {
        let key = self.check_key();
        if let Some((k, errors, warnings)) = &self.problems.check_memo.last {
            if *k == key {
                self.problems.check_memo.reused += 1;
                return Check { errors: errors.clone(), warnings: warnings.clone() };
            }
        }
        let (_, check) = rustpg_content::release::check(&self.project);
        self.problems.check_memo.runs += 1;
        self.problems.check_memo.last = Some((key, check.errors.clone(), check.warnings.clone()));
        check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(c: &Check) -> (Vec<String>, Vec<String>) {
        (c.errors.clone(), c.warnings.clone())
    }

    /// The memo answers what the check itself answers, through the changes the check reads: the
    /// start map's spawn point (open in the editor, and on disk only), a file a definition names,
    /// the settings; and it answers from memory when nothing changed.
    #[test]
    fn the_memo_answers_what_the_check_answers() {
        let dir = std::env::temp_dir().join(format!("rustpg_projectcheck_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let fresh = |ws: &Workspace| said(&rustpg_content::release::check(&ws.project).1);
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        assert_eq!((ws.problems.check_memo.runs, ws.problems.check_memo.reused), (1, 1), "nothing changed: answered from memory");

        // The start map open in the editor loses its spawn point: not saved yet (the check reads
        // the file), then saved, as agents' writes are.
        let start = ws.project.config.start_map.clone();
        ws.open_map(&start);
        ws.watch_resnapshot();
        let spawn = ws.project.config.start_spawn.clone();
        let uid = ws.doc.as_ref().unwrap().map.zones.iter().find(|z| z.name == spawn).map(|z| z.uid).expect("the new project's spawn");
        ws.run_line(&format!("map.delete z{uid}")).unwrap();
        assert!(ws.doc.as_ref().unwrap().is_dirty());
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        ws.save_all().unwrap();
        ws.watch_resnapshot();
        let now = said(&ws.project_check());
        assert_eq!(now, fresh(&ws));
        assert!(now.1.iter().any(|w| w.contains("no spawn point")), "{now:?}");
        let runs = ws.problems.check_memo.runs;
        ws.save_all().unwrap();
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        assert_eq!(ws.problems.check_memo.runs, runs, "the open start map as saved: no second check");

        // A file a definition names goes away behind the editor's back.
        let sheet = ws.project.db.textures.iter().find(|s| ws.project.root.join(&s.image).exists()).map(|s| s.image.clone());
        if let Some(rel) = sheet {
            std::fs::remove_file(ws.project.root.join(&rel)).unwrap();
            let now = said(&ws.project_check());
            assert_eq!(now, fresh(&ws));
            assert!(now.1.iter().any(|w| w.contains(&rel)), "{now:?}");
        }

        // The settings name a player who isn't there.
        ws.project.config.player = "nobody".into();
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        let runs = ws.problems.check_memo.runs;
        assert_eq!(said(&ws.project_check()), fresh(&ws));
        assert_eq!(ws.problems.check_memo.runs, runs, "the same project: no second check");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The start map's file written twice within a step of the clock, as long the second time but its spawn point under
    /// another name: checked again.
    #[test]
    fn a_start_map_written_again_at_once_is_checked_again() {
        crate::filestamp::tests::coarse_clock();
        let dir = std::env::temp_dir().join(format!("rustpg_projectcheck_again_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let start = ws.project.config.start_map.clone();
        let mut map = ws.project.load_map(&start).unwrap();
        map.zones.retain(|z| z.name == ws.project.config.start_spawn);
        ws.project.save_map(&map).unwrap();
        ws.doc = None;
        assert!(!said(&ws.project_check()).1.iter().any(|w| w.contains("no spawn point")));
        crate::filestamp::tests::rename_zone_at_once(&ws, &start);
        let now = said(&ws.project_check());
        assert!(now.1.iter().any(|w| w.contains("no spawn point")), "{now:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
