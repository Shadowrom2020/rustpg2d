//! A project's plugins as the editor works with them: what each is (its `plugin.ron`), on or
//! off, its parameters' values, its place in the order; one added from the asset library or a
//! plugin file, one taken out (its folder kept aside first). The engine's `plugins.rs` is the
//! format and what the game does with them, `rustpg-content`'s puts their files into a project and takes them out.

use std::path::{Path, PathBuf};

use rustpg_engine::plugins::{self, ParamValue, PluginDef};
use rustpg_engine::keys;

use crate::workspace::Workspace;

/// A plugin of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginRow {
    pub id: String,
    pub enabled: bool,
    /// Its `plugin.ron`; else why it can't be read (its folder is gone, the file is broken).
    pub def: Result<PluginDef, String>,
    /// It needs a newer script API than this editor's game has: the game leaves it out.
    pub too_new: bool,
    /// The parameters the project set (the others hold their defaults).
    pub values: std::collections::BTreeMap<String, ParamValue>,
}

/// A key of a plugin of the project ([`Workspace::plugin_keys`]).
#[derive(Clone, Debug, PartialEq)]
pub struct PluginKeyRow {
    pub def: plugins::KeyDef,
    /// The project's default (`off`: turned off, "": none); `None` = the plugin's.
    pub set: Option<String>,
    /// What its default clashes with in this game (the engine's actions' and other plugins' keys).
    pub clashes: Vec<String>,
}

impl PluginKeyRow {
    /// The key in this game (`off`, "" = none, else a key with its modifiers).
    pub fn now(&self) -> String {
        self.set.clone().unwrap_or_else(|| keys::Chord::parse(&self.def.key).map_or(self.def.key.trim().to_ascii_lowercase(), |c| c.name()))
    }

    pub fn off(&self) -> bool {
        self.set.as_deref() == Some(plugins::KEY_OFF)
    }
}

/// A plugin the asset library has.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryPlugin {
    pub id: String,
    pub def: PluginDef,
    /// The version the project has of it (`None`: it isn't in the project).
    pub in_project: Option<String>,
}

impl LibraryPlugin {
    /// The library's is newer than the project's.
    pub fn newer(&self) -> bool {
        self.in_project.as_ref().is_some_and(|v| plugins::compare_versions(&self.def.version, v) == std::cmp::Ordering::Greater)
    }
}

impl Workspace {
    /// The project's plugins in their order (the order their hooks run in).
    pub fn plugins(&self) -> Vec<PluginRow> {
        self.project
            .config
            .plugins
            .iter()
            .map(|r| {
                let def = plugins::read_def(&self.project.root, &r.id).map_err(|e| format!("{e:#}"));
                let too_new = def.as_ref().is_ok_and(|d| !plugins::api_fits(&d.api));
                PluginRow { id: r.id.clone(), enabled: r.enabled, def, too_new, values: r.parameters.clone() }
            })
            .collect()
    }

    /// The plugins the asset library has, with what the project has of each.
    pub fn library_plugins(&mut self) -> Vec<LibraryPlugin> {
        self.lib.ensure_loaded();
        let Some(root) = self.lib.lib.as_ref().map(|l| l.root.clone()) else { return Vec::new() };
        plugins::installed(&root)
            .into_iter()
            .filter_map(|id| {
                let def = plugins::read_def(&root, &id).ok()?;
                let in_project = self.project.config.plugins.iter().any(|r| r.id == id).then(|| plugins::read_def(&self.project.root, &id).map(|d| d.version).unwrap_or_default());
                Some(LibraryPlugin { id, def, in_project })
            })
            .collect()
    }

    /// What a plugin's arrival or leaving changes around it: its scripts are the game's now
    /// (or no longer), and the settings are written (its files are in the project already).
    fn plugins_changed(&mut self) -> Result<(), String> {
        self.defs_dirty = true;
        let saved = self.save_defs();
        self.refresh_refs();
        self.problems.stale = true;
        self.scripts_rev += 1;
        saved
    }

    fn plugin_installed(&mut self, done: rustpg_content::plugins::Installed) -> String {
        let saved = self.plugins_changed();
        let said = match done.replaced {
            Some(old) if old != done.version => format!("{} {} replaces {old}; its place, on or off and its values stay", done.name, done.version),
            Some(_) => format!("{} {} is in the project again as it came", done.name, done.version),
            None => format!("{} {} is in the project, switched on", done.name, done.version),
        };
        crate::workspace::and_saved(said, saved)
    }

    /// Adds the library's plugin `id` to the project (a newer version replaces the one there).
    pub fn add_plugin_from_library(&mut self, id: &str) -> Result<String, String> {
        self.lib.ensure_loaded();
        let root = self.lib.lib.as_ref().map(|l| l.root.clone()).ok_or("there is no asset library")?;
        if !plugins::installed(&root).iter().any(|p| p == id) {
            return Err(format!("the asset library has no plugin \"{id}\""));
        }
        self.keep_plugin_aside(id)?;
        self.begin(&format!("Add the plugin {id}"));
        let done = rustpg_content::plugins::install_from(&mut self.project, &root, id).map_err(|e| format!("{e:#}"))?;
        Ok(self.plugin_installed(done))
    }

    /// Adds the plugins of a file someone shared: a pack (`.rpgpack`, what a plugin is shared
    /// as; a pack holding several adds each).
    pub fn add_plugin_file(&mut self, file: &Path) -> Result<String, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
        let found = rustpg_content::plugins::from_file(&bytes).map_err(|e| format!("{}: {e:#}", file.display()))?;
        if let Some((id, ..)) = found.iter().find(|(id, ..)| !plugins::valid_id(id)) {
            return Err(format!("\"{id}\" is no plugin's id"));
        }
        let ids: Vec<&str> = found.iter().map(|(id, ..)| id.as_str()).collect();
        self.begin(&format!("Add the plugin {}", ids.join(", ")));
        let mut said = Vec::new();
        for (id, def, files) in &found {
            self.keep_plugin_aside(id)?;
            let done = rustpg_content::plugins::install(&mut self.project, id, def, files).map_err(|e| format!("{e:#}"))?;
            said.push(self.plugin_installed(done));
        }
        Ok(said.join("; "))
    }

    /// A plugin's folder copied under `editor/backup/<time>/plugins/` before it is replaced or
    /// removed (an undo brings its entry back, not its files). Returns where, if it was there.
    fn keep_plugin_aside(&self, id: &str) -> Result<Option<PathBuf>, String> {
        let dir = plugins::plugin_dir(&self.project.root, id);
        if !dir.is_dir() {
            return Ok(None);
        }
        let (y, mo, d, h, mi, s) = rustpg_content::starter_update::utc_now();
        let to = self.project.root.join("editor").join("backup").join(format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")).join("plugins").join(id);
        for (rel, bytes) in rustpg_engine::pack::read_dir_files(&dir).map_err(|e| format!("{e:#}"))? {
            let p = to.join(&rel);
            std::fs::create_dir_all(p.parent().unwrap_or(&to)).map_err(|e| e.to_string())?;
            crate::files::write_file(&p, bytes).map_err(|e| format!("keeping {rel}: {e}"))?;
        }
        Ok(Some(to))
    }

    /// Takes a plugin out of the project: its entry and its folder (kept aside first).
    pub fn remove_plugin(&mut self, id: &str) -> Result<String, String> {
        if !self.project.config.plugins.iter().any(|r| r.id == id) {
            return Err(format!("the project has no plugin \"{id}\""));
        }
        let kept = self.keep_plugin_aside(id)?;
        self.begin(&format!("Remove the plugin {id}"));
        rustpg_content::plugins::remove(&mut self.project, id).map_err(|e| format!("{e:#}"))?;
        let saved = self.plugins_changed();
        let said = match kept {
            Some(to) => format!("{id} is out of the project; its files are kept in {}", to.strip_prefix(&self.project.root).unwrap_or(&to).display().to_string().replace('\\', "/")),
            None => format!("{id} is out of the project"),
        };
        Ok(crate::workspace::and_saved(said, saved))
    }

    fn plugin_ref(&mut self, id: &str) -> Result<&mut plugins::PluginRef, String> {
        self.project.config.plugins.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("the project has no plugin \"{id}\""))
    }

    /// Switches a plugin on or off (off: the game leaves it out; its values stay).
    pub fn set_plugin_enabled(&mut self, id: &str, on: bool) -> Result<(), String> {
        if self.plugin_ref(id)?.enabled != on {
            self.begin(&format!("Switch the plugin {id} {}", if on { "on" } else { "off" }));
            self.plugin_ref(id)?.enabled = on;
            self.defs_dirty = true;
        }
        Ok(())
    }

    /// Sets a parameter of a plugin (`None`: back to the plugin's default).
    pub fn set_plugin_param(&mut self, id: &str, name: &str, value: Option<ParamValue>) -> Result<(), String> {
        let def = plugins::read_def(&self.project.root, id).map_err(|e| format!("{e:#}"))?;
        let param = def.parameters.iter().find(|p| p.name == name).ok_or_else(|| format!("{} has no parameter \"{name}\" (it has: {})", def.name, def.parameters.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")))?;
        // (A value that is the default isn't kept: the plugin's next version may change it.)
        let value = value.filter(|v| *v != param.default_value());
        if let Some(v) = &value {
            if param.value(Some(v)) != *v {
                return Err(format!("{} takes a {}", param.shown_label(), param.kind.label()));
            }
        }
        if self.plugin_ref(id)?.parameters.get(name) == value.as_ref() {
            return Ok(());
        }
        self.begin_unnamed(&format!("Change {} of the plugin {id}", param.shown_label()));
        let r = self.plugin_ref(id)?;
        match value {
            Some(v) => {
                r.parameters.insert(name.to_string(), v);
            }
            None => {
                r.parameters.remove(name);
            }
        }
        self.defs_dirty = true;
        Ok(())
    }

    /// Moves a plugin one place up or down in the order (hooks of the same priority run in it).
    pub fn move_plugin(&mut self, id: &str, up: bool) -> Result<(), String> {
        let list = &self.project.config.plugins;
        let at = list.iter().position(|r| r.id == id).ok_or_else(|| format!("the project has no plugin \"{id}\""))?;
        let to = if up { at.checked_sub(1) } else { (at + 1 < list.len()).then_some(at + 1) };
        if let Some(to) = to {
            self.begin(&format!("Move the plugin {id}"));
            self.project.config.plugins.swap(at, to);
            self.defs_dirty = true;
        }
        Ok(())
    }

    /// The keys of a plugin as this game has them: each with the plugin's default, the project's
    /// own (`None`: the plugin's), and what it clashes with (the plugin on: against the engine's
    /// keys and the other enabled plugins' defaults).
    pub fn plugin_keys(&self, id: &str) -> Vec<PluginKeyRow> {
        let Some(r) = self.project.config.plugins.iter().find(|r| r.id == id) else { return Vec::new() };
        let Ok(def) = plugins::read_def(&self.project.root, id) else { return Vec::new() };
        let game = plugins::game_keys(&self.project);
        let (clashes, _) = keys::default_clashes(&game);
        def.keys
            .iter()
            .map(|k| {
                let kid = format!("{id}/{}", k.name);
                let clashes = clashes.iter().find(|(c, _)| *c == kid).map_or(Vec::new(), |(_, found)| {
                    found
                        .iter()
                        .map(|c| match c {
                            keys::Clash::Act(a) => a.label().to_string(),
                            keys::Clash::Plugin(other) => game.iter().find(|g| g.id() == *other).map_or(other.clone(), |g| format!("{}: {}", g.plugin_name, g.def.shown_label())),
                        })
                        .collect()
                });
                PluginKeyRow { def: k.clone(), set: r.keys.get(&k.name).cloned(), clashes }
            })
            .collect()
    }

    /// Gives a plugin's key another default in this game: a key with its modifiers (`m`,
    /// `alt+q`), "" = none (the player may bind one), `off` = turned off; `None` = back to the
    /// plugin's own. Says what was done ("" when nothing changed).
    pub fn set_plugin_key(&mut self, id: &str, name: &str, value: Option<&str>) -> Result<String, String> {
        let def = plugins::read_def(&self.project.root, id).map_err(|e| format!("{e:#}"))?;
        let key = def.keys.iter().find(|k| k.name == name).cloned().ok_or_else(|| format!("{} has no key \"{name}\" (it has: {})", def.name, def.keys.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(", ")))?;
        let value = value.map(|v| v.trim().to_ascii_lowercase());
        let value = match value {
            Some(v) if !v.is_empty() && v != plugins::KEY_OFF => match keys::Chord::parse(&v) {
                // (Written as the game reads it back.)
                Some(c) => Some(c.name()),
                None => return Err(format!("\"{v}\" is no key: a key's name with ctrl, shift or alt before it (n, f6, alt+q, ctrl+shift+m)")),
            },
            other => other,
        };
        // (The plugin's own key isn't kept as the project's: the plugin's next version may change it.)
        let own = keys::Chord::parse(&key.key).map_or(key.key.trim().to_ascii_lowercase(), |c| c.name());
        let value = value.filter(|v| *v != own);
        if self.plugin_ref(id)?.keys.get(&key.name) == value.as_ref() {
            return Ok(String::new());
        }
        let said = match value.as_deref() {
            None => format!("{} has the plugin's key again ({})", key.shown_label(), if own.is_empty() { "none" } else { own.as_str() }),
            Some(plugins::KEY_OFF) => format!("{} is turned off: players don't see it", key.shown_label()),
            Some("") => format!("{} has no key: players may bind one", key.shown_label()),
            Some(k) => format!("{} is {k} in this game", key.shown_label()),
        };
        self.begin_unnamed(&format!("Change the key {} of the plugin {id}", key.shown_label()));
        let r = self.plugin_ref(id)?;
        match value {
            Some(v) => {
                r.keys.insert(key.name.clone(), v);
            }
            None => {
                r.keys.remove(&key.name);
            }
        }
        self.defs_dirty = true;
        self.problems.stale = true;
        Ok(said)
    }

    /// `[minimap/toggle:n quest_glance/glance:off …]`: the enabled plugins' keys as the game has
    /// them (the project's defaults applied; `-` = none), a clash added as `!what`, for scripts.
    pub fn plugin_keys_status(&self) -> String {
        let mut rows = Vec::new();
        for r in self.project.config.plugins.iter().filter(|r| r.enabled) {
            for k in self.plugin_keys(&r.id) {
                let now = k.now();
                let clashes: String = k.clashes.iter().map(|c| format!("!{}", c.replace(' ', "_"))).collect();
                rows.push(format!("{}/{}:{}{clashes}", r.id, k.def.name, if now.is_empty() { "-" } else { now.as_str() }));
            }
        }
        format!("[{}]", rows.join(" "))
    }

    /// `[calendar:on:1.0 minimap:off:1.2]` for scripts.
    pub fn plugins_status(&self) -> String {
        let rows: Vec<String> = self.plugins().iter().map(|p| format!("{}:{}:{}", p.id, if p.enabled { "on" } else { "off" }, p.def.as_ref().map_or("?", |d| d.version.as_str()))).collect();
        format!("[{}]", rows.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_is_added_set_up_moved_and_taken_out() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        assert!(ws.plugins().is_empty());
        // The library's plugins are offered; one it doesn't have is refused.
        let offered = ws.library_plugins();
        assert!(offered.iter().any(|p| p.id == "calendar" && p.in_project.is_none() && !p.def.parameters.is_empty()), "{:?}", offered.iter().map(|p| &p.id).collect::<Vec<_>>());
        assert!(ws.add_plugin_from_library("no_such_plugin").is_err());
        // Added: its files are the project's, it is on, and the settings are written.
        let said = ws.add_plugin_from_library("calendar").unwrap();
        assert!(said.starts_with("Calendar ") && said.ends_with("switched on"), "{said}");
        ws.add_plugin_from_library("minimap").unwrap();
        ws.history_frame(None);
        assert!(dir.join("plugins/calendar/plugin.ron").is_file());
        assert_eq!(ws.plugins_status().split(' ').count(), 2);
        assert!(rustpg_engine::project::Project::load(&dir).unwrap().config.plugins.iter().any(|r| r.id == "calendar" && r.enabled));
        assert!(ws.library_plugins().iter().any(|p| p.id == "calendar" && p.in_project.is_some() && !p.newer()));
        // A parameter: checked against its kind; its default isn't kept as a value.
        ws.set_plugin_param("calendar", "days_per_season", Some(ParamValue::Number(30.0))).unwrap();
        assert!(ws.set_plugin_param("calendar", "days_per_season", Some(ParamValue::Text("many".into()))).unwrap_err().contains("number"));
        assert!(ws.set_plugin_param("calendar", "moons", Some(ParamValue::Number(2.0))).unwrap_err().contains("no parameter"));
        ws.set_plugin_param("calendar", "show_year", Some(ParamValue::Flag(false))).unwrap();
        ws.history_frame(None);
        let row = ws.plugins().into_iter().find(|p| p.id == "calendar").unwrap();
        assert_eq!(row.values.get("days_per_season"), Some(&ParamValue::Number(30.0)));
        assert!(!row.values.contains_key("show_year"), "false is its default");
        // Off, and moved behind the other one: steps, undone as steps.
        ws.set_plugin_enabled("calendar", false).unwrap();
        ws.history_frame(None);
        ws.move_plugin("calendar", false).unwrap();
        ws.history_frame(None);
        assert!(ws.plugins_status().starts_with("[minimap:on:") && ws.plugins_status().contains("calendar:off:"), "{}", ws.plugins_status());
        ws.undo().unwrap();
        ws.undo().unwrap();
        assert!(ws.plugins_status().starts_with("[calendar:on:"), "{}", ws.plugins_status());
        // Added again: its values stay. Taken out: its folder is kept aside.
        ws.add_plugin_from_library("calendar").unwrap();
        assert_eq!(ws.plugins().iter().find(|p| p.id == "calendar").unwrap().values.get("days_per_season"), Some(&ParamValue::Number(30.0)));
        let said = ws.remove_plugin("calendar").unwrap();
        assert!(said.contains("editor/backup/"), "{said}");
        assert!(!dir.join("plugins/calendar").exists() && ws.plugins().iter().all(|p| p.id != "calendar"));
        let kept = std::fs::read_dir(dir.join("editor/backup")).unwrap().flatten().any(|e| e.path().join("plugins/calendar/plugin.ron").is_file());
        assert!(kept, "its files are kept under editor/backup");
        assert!(ws.remove_plugin("calendar").is_err());
        // A plugin file brings one in too.
        let file = dir.join("hard_mode.rpgpack");
        std::fs::write(&file, rustpg_content::plugins::pack(&root.join("assets/starter_library"), "hard_mode").unwrap()).unwrap();
        let said = ws.add_plugin_file(&file).unwrap();
        assert!(said.ends_with("switched on"), "{said}");
        assert!(ws.plugins().iter().any(|p| p.id == "hard_mode" && p.def.is_ok()));
        assert!(ws.add_plugin_file(&dir.join("nothing.rpgpack")).is_err());
        // A pack without a plugin brings none.
        let chest = dir.join("chest.rpgpack");
        ws.make_def(rustpg_engine::refactor::RefKind::Prop, "Chest", None).unwrap();
        std::fs::write(&chest, ws.make_pack(&rustpg_content::packs::PackManifest::new("Chest"), &[(rustpg_engine::refactor::RefKind::Prop, "chest".into())], &[], Vec::new()).unwrap().to_bytes().unwrap()).unwrap();
        assert!(ws.add_plugin_file(&chest).unwrap_err().contains("holds no plugin"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_plugins_keys_get_other_defaults_are_turned_off_and_their_clashes_are_named() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-plugin-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        ws.add_plugin_from_library("minimap").unwrap();
        ws.add_plugin_from_library("quest_glance").unwrap();
        ws.history_frame(None);
        // The starter plugins' keys: N and O, clashing with nothing.
        assert_eq!(ws.plugin_keys_status(), "[minimap/toggle:n quest_glance/glance:o]");
        let clash = |ws: &mut Workspace| ws.project_check().warnings.into_iter().filter(|w| w.starts_with("The plugin key")).collect::<Vec<_>>();
        assert!(clash(&mut ws).is_empty(), "{:?}", clash(&mut ws));
        // J for the glance: the journal's key, named on the page and by the project check.
        let said = ws.set_plugin_key("quest_glance", "glance", Some("J")).unwrap();
        ws.history_frame(None);
        assert_eq!(said, "Glance at the quests (hold) is j in this game");
        assert_eq!(ws.plugin_keys("quest_glance")[0].clashes, ["Journal"]);
        assert_eq!(clash(&mut ws), ["The plugin key 'quest_glance/glance' (j) clashes with the game's 'Journal': give it another key on the Scripts & plugins page, or turn it off."]);
        // N: the minimap's key (said once, by the first of the two).
        ws.set_plugin_key("quest_glance", "glance", Some("n")).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.plugin_keys_status(), "[minimap/toggle:n!Quest_glance:_Glance_at_the_quests_(hold) quest_glance/glance:n!Minimap:_Minimap_(show_/_hide)]");
        assert_eq!(clash(&mut ws).len(), 1);
        assert!(clash(&mut ws)[0].starts_with("The plugin key 'minimap/toggle' (n) clashes with the plugin key 'quest_glance/glance'"), "{:?}", clash(&mut ws));
        // Alt+N doesn't clash; Ctrl+N does, with sneaking's Left Ctrl.
        ws.set_plugin_key("quest_glance", "glance", Some("alt+n")).unwrap();
        ws.history_frame(None);
        assert!(clash(&mut ws).is_empty());
        ws.set_plugin_key("quest_glance", "glance", Some("Ctrl + N")).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.plugin_keys("quest_glance")[0].now(), "ctrl+n");
        assert_eq!(ws.plugin_keys("quest_glance")[0].clashes, ["Sneak (on / off)"]);
        // No key, turned off, and what isn't a key.
        assert!(ws.set_plugin_key("quest_glance", "glance", Some("nonsense")).unwrap_err().contains("is no key"));
        assert!(ws.set_plugin_key("quest_glance", "peek", Some("o")).unwrap_err().contains("has no key \"peek\""));
        assert_eq!(ws.set_plugin_key("minimap", "toggle", Some("off")).unwrap(), "Minimap (show / hide) is turned off: players don't see it");
        ws.history_frame(None);
        assert!(ws.plugin_keys("minimap")[0].off());
        assert!(rustpg_engine::plugins::game_keys(&ws.project).iter().all(|k| k.plugin != "minimap"), "a binding turned off isn't the game's");
        // Saved with the project's settings; undone as a step; the plugin's own key isn't kept as the project's.
        ws.save_defs().unwrap();
        assert_eq!(rustpg_engine::project::Project::load(&dir).unwrap().config.plugins[0].keys.get("toggle").map(String::as_str), Some("off"));
        ws.undo().unwrap();
        assert!(!ws.plugin_keys("minimap")[0].off());
        ws.set_plugin_key("quest_glance", "glance", Some("o")).unwrap();
        ws.history_frame(None);
        assert!(ws.project.config.plugins.iter().all(|r| r.keys.is_empty()));
        assert_eq!(ws.set_plugin_key("quest_glance", "glance", None).unwrap(), "");
        let _ = std::fs::remove_dir_all(dir);
    }
}
