//! What the settings pages do beyond a form: the factions as a table of standings (added,
//! renamed with every place that names them, removed, their attitudes), the hooks with the
//! project's script functions (a new one written as a stub), where the game starts (a spawn of
//! the start map, one added at a free tile when it has none), and whether a prop's definition
//! reads what a placement says (`self_text()`: the Inspector shows its text then).

use rustpg_engine::factions::{Attitude, Faction};
use rustpg_engine::hooks::{HookDef, HOOKS};
use rustpg_engine::map::{Map, Zone, ZoneKind};
use rustpg_engine::project::ProjectConfig;

use crate::names::NameKind;
use crate::workspace::Workspace;

/// What [`Workspace::says_own_text`] remembers an answer by: the project, the prop, the
/// scripts' revision, its events.
type SaysKey = (std::path::PathBuf, String, u64, String);

/// A spawn point of a map: its name and its tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnSpot {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// An id made of a name: `Forest folk` -> `forest_folk`.
pub fn id_of(name: &str) -> String {
    let mut id = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    id.trim_end_matches('_').to_string()
}

/// What a hook's map holds and whether its function returns it changed (not for the hooks that
/// only say something happened).
fn hook_returns(doc: &str) -> bool {
    !(doc.contains("Return nothing") || doc.starts_with("A new game starts") || doc.starts_with("A game was loaded") || doc.starts_with("The game is about to be saved"))
}

/// The tiles of `map` where nothing stands and nothing blocks the way: the ground walkable, no
/// solid scenery, no one placed, no zone that leads away or hurts; (x, y) row by row.
pub fn free_tiles(map: &Map, db: &rustpg_engine::defs::Database) -> Vec<bool> {
    let mut solid = map.compute_solid();
    let mut shot = solid.clone();
    rustpg_engine::ground::MaterialTable::new(&map.materials, db).apply_to_tiles(map, &mut solid, &mut shot);
    rustpg_engine::decor::mark_solid_tiles(map, db, &mut solid);
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    let w = map.width as i32;
    let mut taken = |x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < w && y < map.height as i32 {
            solid[(y * w + x) as usize] = true;
        }
    };
    for e in &map.entities {
        let (x, y) = rustpg_engine::grid::feet_tile(gfx::math::vec2(e.x, e.y), ts);
        taken(x, y);
    }
    // (Zones one shouldn't arrive in: other spawns, ways off the map, pits, traps, water, where
    // monsters come from. A trigger zone or a soundscape over the whole map is no hindrance.)
    for z in map.zones.iter().filter(|z| !matches!(z.kind, ZoneKind::Trigger | ZoneKind::Ambience { .. })) {
        for y in z.y..z.y + z.h {
            for x in z.x..z.x + z.w {
                taken(x as i32, y as i32);
            }
        }
    }
    solid.into_iter().map(|s| !s).collect()
}

/// The free tile nearest the map's middle (where the game puts a player without a spawn).
pub fn free_tile_near_middle(map: &Map, db: &rustpg_engine::defs::Database) -> Option<(u32, u32)> {
    let free = free_tiles(map, db);
    let (cx, cy) = (map.width as i32 / 2, map.height as i32 / 2);
    let mut best: Option<((i32, i32), i32)> = None;
    for y in 0..map.height as i32 {
        for x in 0..map.width as i32 {
            if free[(y * map.width as i32 + x) as usize] {
                let d = (x - cx).pow(2) + (y - cy).pow(2);
                if best.is_none_or(|(_, b)| d < b) {
                    best = Some(((x, y), d));
                }
            }
        }
    }
    best.map(|((x, y), _)| (x as u32, y as u32))
}

impl Workspace {
    /// Changes the settings as one step named `label` (nothing when nothing changed).
    fn change_config(&mut self, label: &str, f: impl FnOnce(&mut ProjectConfig) -> Result<(), String>) -> Result<(), String> {
        let mut c = self.project.config.clone();
        f(&mut c)?;
        if c != self.project.config {
            self.begin(label);
            self.project.config = c;
            self.defs_dirty = true;
            self.stale = true;
            self.problems.stale = true;
        }
        Ok(())
    }

    // ------------------------------------------------------------ factions

    /// The faction the player starts in: their character's, else its race's ("" = none; a race
    /// picked in the character creator may change it in play).
    pub fn player_faction(&self) -> String {
        self.project.db.faction_of(&self.project.config.player)
    }

    /// Adds a faction by its name (its id made of it); neutral to every other.
    pub fn faction_add(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        let base = id_of(name);
        if base.is_empty() {
            return Err("a faction needs a name with letters or digits".into());
        }
        let list = &self.project.config.factions.list;
        let mut id = base.clone();
        let mut k = 2;
        while list.iter().any(|f| f.id == id) {
            id = format!("{base}_{k}");
            k += 1;
        }
        let f = Faction { id: id.clone(), name: name.to_string(), ..Default::default() };
        self.change_config(&format!("Add the faction {name}"), |c| {
            c.factions.list.push(f);
            Ok(())
        })?;
        Ok(format!("Added the faction {name} ({id}), neutral to every other"))
    }

    /// Gives a faction another name (players read it; its id stays).
    pub fn faction_set_name(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("a faction needs a name".into());
        }
        self.change_config(&format!("Rename the faction {id}"), |c| {
            let f = c.factions.list.iter_mut().find(|f| f.id == id).ok_or_else(|| format!("there is no faction \"{id}\""))?;
            f.name = name;
            Ok(())
        })
    }

    /// Whether killing one of a faction's characters costs the player nothing (*Kills don't matter*).
    pub fn faction_set_kills_dont_matter(&mut self, id: &str, on: bool) -> Result<(), String> {
        self.change_config(&format!("Kills of the faction {id} {}", if on { "don't matter" } else { "matter" }), |c| {
            let f = c.factions.list.iter_mut().find(|f| f.id == id).ok_or_else(|| format!("there is no faction \"{id}\""))?;
            f.kills_dont_matter = on;
            Ok(())
        })
    }

    /// Gives a faction another id, followed everywhere it is named (characters, races, placed
    /// characters, actions, conditions, scripts). One step.
    pub fn faction_set_id(&mut self, old: &str, new: &str) -> Result<String, String> {
        self.rename_name(NameKind::Faction, old, new)
    }

    /// Takes a faction out (and its attitudes). What still names it keeps the name: says where.
    pub fn faction_remove(&mut self, id: &str) -> Result<String, String> {
        if self.project.config.factions.get(id).is_none() {
            return Err(format!("there is no faction \"{id}\""));
        }
        self.change_config(&format!("Remove the faction {id}"), |c| {
            c.factions.list.retain(|f| f.id != id);
            c.factions.relations.retain(|r| r.a != id && r.b != id);
            Ok(())
        })?;
        let uses = self.faction_uses(id);
        Ok(if uses.is_empty() {
            format!("Removed the faction {id}")
        } else {
            let places: Vec<String> = uses.iter().take(3).map(|u| u.place.clone()).collect();
            format!("Removed the faction {id}; {} still name it ({}{}): they belong to no faction until it is back", crate::words::count_of(uses.len(), "place"), places.join(", "), if uses.len() > 3 { ", …" } else { "" })
        })
    }

    /// How two factions treat each other (the table is symmetric).
    pub fn faction_set_attitude(&mut self, a: &str, b: &str, attitude: Attitude) -> Result<(), String> {
        if a == b {
            return Err("a faction is always friendly to itself".into());
        }
        for f in [a, b] {
            if self.project.config.factions.get(f).is_none() {
                return Err(format!("there is no faction \"{f}\""));
            }
        }
        self.change_config(&format!("{a} and {b}: {}", attitude.label()), |c| {
            c.factions.set_attitude(a, b, attitude);
            Ok(())
        })
    }

    /// `factions=id:name… player=ID table=a/b:attitude… kills_dont_matter=id…` for scripts.
    pub fn factions_status(&self) -> String {
        let f = &self.project.config.factions;
        let list: Vec<String> = f.list.iter().map(|x| format!("{}:{}", x.id, x.name.replace(' ', "_"))).collect();
        let rel: Vec<String> = f.relations.iter().map(|r| format!("{}/{}:{}", r.a, r.b, r.attitude.label())).collect();
        let free: Vec<&str> = f.list.iter().filter(|x| x.kills_dont_matter).map(|x| x.id.as_str()).collect();
        format!("factions=[{}] player={} table=[{}] kills_dont_matter=[{}]", list.join(" "), if self.player_faction().is_empty() { "-".into() } else { self.player_faction() }, rel.join(" "), free.join(" "))
    }

    // ------------------------------------------------------------ hooks

    /// Registers `function` at `hook` (last of that hook's, priority 0, on).
    pub fn hook_add(&mut self, hook: &str, function: &str) -> Result<String, String> {
        if !rustpg_engine::hooks::known(hook) {
            return Err(format!("\"{hook}\" isn't a hook the engine calls"));
        }
        if function.trim().is_empty() {
            return Err("pick a script function".into());
        }
        let d = HookDef { hook: hook.to_string(), function: function.trim().to_string(), priority: 0, enabled: true };
        self.change_config(&format!("Hook {hook}: {function}"), |c| {
            c.hooks.push(d);
            Ok(())
        })?;
        let known = self.refs.functions.iter().any(|f| f == function);
        Ok(if known { format!("{function} runs at {hook} now") } else { format!("{function} runs at {hook} now; the scripts have no such function yet") })
    }

    /// Changes the hook entry `k` (of the settings' list): its function, priority, on / off.
    pub fn hook_set(&mut self, k: usize, function: Option<&str>, priority: Option<i32>, enabled: Option<bool>) -> Result<(), String> {
        let Some(d) = self.project.config.hooks.get(k) else { return Err(format!("there is no hook entry {k}")) };
        let label = match (function, priority, enabled) {
            (Some(f), ..) => format!("Hook {}: {f}", d.hook),
            (_, Some(p), _) => format!("Hook {}: priority {p}", d.hook),
            (.., Some(on)) => format!("Hook {}: {}", d.hook, if on { "on" } else { "off" }),
            _ => return Ok(()),
        };
        self.change_config(&label, |c| {
            let d = &mut c.hooks[k];
            if let Some(f) = function {
                d.function = f.trim().to_string();
            }
            if let Some(p) = priority {
                d.priority = p;
            }
            if let Some(on) = enabled {
                d.enabled = on;
            }
            Ok(())
        })
    }

    /// Moves hook entry `k` before (`up`) or after the next entry of the same hook: of equal
    /// priorities the one listed first runs first.
    pub fn hook_move(&mut self, k: usize, up: bool) -> Result<(), String> {
        let hooks = &self.project.config.hooks;
        let Some(d) = hooks.get(k) else { return Err(format!("there is no hook entry {k}")) };
        let same: Vec<usize> = (0..hooks.len()).filter(|&i| hooks[i].hook == d.hook).collect();
        let at = same.iter().position(|&i| i == k).unwrap_or(0);
        let other = if up { at.checked_sub(1).map(|a| same[a]) } else { same.get(at + 1).copied() };
        let Some(o) = other else { return Err(format!("it is the {} of the hook {}", if up { "first" } else { "last" }, d.hook)) };
        let label = format!("Hook {}: {} {}", d.hook, d.function, if up { "earlier" } else { "later" });
        self.change_config(&label, |c| {
            c.hooks.swap(k, o);
            Ok(())
        })
    }

    /// Takes hook entry `k` out (its function stays in the scripts).
    pub fn hook_remove(&mut self, k: usize) -> Result<String, String> {
        let Some(d) = self.project.config.hooks.get(k).cloned() else { return Err(format!("there is no hook entry {k}")) };
        self.change_config(&format!("Hook {}: {} taken out", d.hook, d.function), |c| {
            c.hooks.remove(k);
            Ok(())
        })?;
        Ok(format!("{} no longer runs at {} (the function stays in the scripts)", d.function, d.hook))
    }

    /// *+ New function*: writes a function for `hook` into `scripts/hooks.rhai` (what its map
    /// holds as comments, the map handed back where the hook takes a changed one) and registers
    /// it. Says the function's name. `unsaved`: the scripts open with changes not saved (the
    /// window's script tabs, each with its own state): refused while hooks.rhai is one of them.
    pub fn hook_new_function(&mut self, hook: &str, unsaved: &[std::path::PathBuf]) -> Result<String, String> {
        let Some((_, fields, doc)) = HOOKS.iter().find(|h| h.0 == hook) else { return Err(format!("\"{hook}\" isn't a hook the engine calls")) };
        let path = self.project.scripts_dir().join("hooks.rhai");
        let same = |p: &std::path::PathBuf| *p == path || p.canonicalize().ok().is_some_and(|c| path.canonicalize().ok() == Some(c));
        if (self.db.script_file.as_ref() == Some(&path) && self.db.script_dirty) || unsaved.iter().any(same) {
            return Err("hooks.rhai is open with changes that aren't saved: save it first (Ctrl+S), then add the function".into());
        }
        let mut name = format!("on_{hook}");
        let mut k = 2;
        while self.refs.functions.contains(&name) {
            name = format!("on_{hook}_{k}");
            k += 1;
        }
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let mut text = old.clone();
        if !text.is_empty() && !text.ends_with("\n\n") {
            text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
        }
        let doc = doc.replace('`', "");
        text.push_str(&format!("// The {hook} hook: {doc}\n"));
        if !fields.is_empty() {
            text.push_str(&format!("// m holds: {fields}\n"));
        }
        if hook_returns(&doc) {
            text.push_str(&format!("fn {name}(m) {{\n    // Change what m holds and hand it back (or return () to keep it as it was).\n    m\n}}\n"));
        } else {
            text.push_str(&format!("fn {name}(m) {{\n    // Queue what should happen here (give_item, set_flag...).\n}}\n"));
        }
        std::fs::create_dir_all(self.project.scripts_dir()).map_err(|e| e.to_string())?;
        crate::files::write_file(&path, &text).map_err(|e| format!("writing {}: {e}", path.display()))?;
        if self.db.script_file.as_ref() == Some(&path) {
            self.db.script_text = text.clone();
            self.db.script_saved = text;
        }
        self.scripts_rev += 1;
        self.refresh_refs();
        self.watch_resnapshot();
        self.hook_add(hook, &name)?;
        Ok(format!("{name} is in scripts/hooks.rhai and runs at {hook}"))
    }

    /// `hooks=hook:function:priority:on|off…` for scripts.
    pub fn hooks_status(&self) -> String {
        let list: Vec<String> = self.project.config.hooks.iter().map(|d| format!("{}:{}:{}:{}", d.hook, d.function, d.priority, if d.enabled { "on" } else { "off" })).collect();
        format!("hooks=[{}]", list.join(" "))
    }

    // ------------------------------------------------------------ where the game starts

    /// A map as it is now: the open one with its changes, else its file.
    pub fn map_now(&self, name: &str) -> Option<Map> {
        match self.open_maps().into_iter().find(|d| d.map.name == name) {
            Some(d) => Some(d.map.clone()),
            None => self.project.load_map(name).ok(),
        }
    }

    /// The spawn points of map `name`, in its order.
    pub fn spawns_of(&self, name: &str) -> Vec<SpawnSpot> {
        let Some(map) = self.map_now(name) else { return Vec::new() };
        map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Spawn)).map(|z| SpawnSpot { name: z.name.clone(), x: z.x, y: z.y, w: z.w, h: z.h }).collect()
    }

    /// A picture of map `name`, a pixel a tile, top row first (RGBA): (width, height, pixels).
    pub fn map_picture(&self, name: &str) -> Option<(u32, u32, Vec<u8>)> {
        let map = self.map_now(name)?;
        let o = rustpg_engine::render::Overview::with_decor(&map, &self.assets, &self.project.db);
        Some((map.width, map.height, o.image.bytes))
    }

    /// `start=MAP@SPAWN spawns=[name@x,y …]` for scripts.
    pub fn start_status(&self) -> String {
        let c = &self.project.config;
        let spawns: Vec<String> = self.spawns_of(&c.start_map).iter().map(|s| format!("{}@{},{}", s.name, s.x, s.y)).collect();
        format!("start={}@{} spawns=[{}]", c.start_map, c.start_spawn, spawns.join(" "))
    }

    /// Where the hero stands when the game starts: the start map and the middle tile of its
    /// spawn point (none: the free tile nearest the map's middle). None without a start map.
    /// (*Try it* of a definition placed nowhere plays there, a stand-in of it beside the hero.)
    pub fn start_tile(&self) -> Option<(String, (i32, i32))> {
        let c = &self.project.config;
        let map = self.map_now(&c.start_map)?;
        let spawn = map.zones.iter().find(|z| matches!(z.kind, ZoneKind::Spawn) && z.name == c.start_spawn);
        let tile = match spawn {
            Some(z) => ((z.x + z.w / 2) as i32, (z.y + z.h / 2) as i32),
            None => free_tile_near_middle(&map, &self.project.db).map(|(x, y)| (x as i32, y as i32))?,
        };
        Some((c.start_map.clone(), tile))
    }

    /// Where the game starts: the start map and its spawn point. Another map without a spawn
    /// given takes that map's first spawn point (or keeps the name when it has none).
    pub fn set_start(&mut self, map: &str, spawn: Option<&str>) -> Result<String, String> {
        if !self.maps.iter().any(|m| m == map) {
            return Err(format!("there is no map \"{map}\""));
        }
        let spawns = self.spawns_of(map);
        let spawn = match spawn {
            Some(s) if spawns.iter().any(|x| x.name == s) => s.to_string(),
            Some(s) => return Err(format!("the map {map} has no spawn point \"{s}\"")),
            None if spawns.iter().any(|x| x.name == self.project.config.start_spawn) => self.project.config.start_spawn.clone(),
            None => spawns.first().map_or(self.project.config.start_spawn.clone(), |s| s.name.clone()),
        };
        let at = spawns.iter().find(|s| s.name == spawn).map(|s| format!(" (tile {}, {})", s.x, s.y)).unwrap_or_default();
        self.change_config(&format!("The game starts on {map} at {spawn}"), |c| {
            c.start_map = map.to_string();
            c.start_spawn = spawn.clone();
            Ok(())
        })?;
        Ok(if spawns.is_empty() { format!("The game starts on {map}, which has no spawn point yet: in its middle") } else { format!("The game starts on {map} at {spawn}{at}") })
    }

    /// The fix for "the start map has no spawn point": a spawn zone of the setting's name (or
    /// `start`) on the free tile nearest the map's middle, and the setting naming it. One step
    /// (the map and the settings together).
    pub fn add_start_spawn(&mut self) -> Result<String, String> {
        let start = self.project.config.start_map.clone();
        if !self.maps.contains(&start) {
            return Err(format!("the start map \"{start}\" doesn't exist"));
        }
        let front = self.doc.as_ref().map(|d| d.map.name.clone());
        self.open_map(&start);
        let db = &self.project.db;
        let Some(doc) = self.doc.as_mut().filter(|d| d.map.name == start) else { return Err(format!("the map {start} can't be opened")) };
        let Some((x, y)) = free_tile_near_middle(&doc.map, db) else {
            if let Some(f) = front {
                self.open_map(&f);
            }
            return Err(format!("{start} has no free tile to stand on"));
        };
        let want = if self.project.config.start_spawn.trim().is_empty() { "start".to_string() } else { self.project.config.start_spawn.clone() };
        let name = if doc.map.zones.iter().any(|z| z.name == want) { crate::mapops::unique_zone_name(&doc.map, &want) } else { want };
        let label = format!("Add the spawn point {name} to {start}");
        self.begin(&label);
        let Some(doc) = self.doc.as_mut() else { return Err(format!("the map {start} can't be opened")) };
        let before = crate::doc::Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        doc.map.zones.push(Zone { uid, name: name.clone(), x, y, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: Vec::new(), loot: None, shape: Default::default() });
        doc.record_objects(before, "zone");
        self.project.config.start_spawn = name.clone();
        self.defs_dirty = true;
        self.stale = true;
        if let Some(f) = front.filter(|f| *f != start) {
            self.open_map(&f);
        }
        self.refresh_problems();
        Ok(format!("{start} has the spawn point {name} at tile {x}, {y}, where the game starts"))
    }

    // ------------------------------------------------------------ a placement's text

    /// Whether prop `id`'s events read what each placement says (they run a script function
    /// that calls `self_text()`): the Inspector shows a placed one's text first then.
    pub fn says_own_text(&self, id: &str) -> bool {
        let Some(p) = self.project.db.prop(id) else { return false };
        if p.triggers.is_empty() {
            return false;
        }
        let Ok(events) = serde_json::to_string(&p.triggers) else { return false };
        // (Asked each frame while one is selected: the scripts are read again every few seconds.)
        thread_local! {
            static SEEN: std::cell::RefCell<std::collections::HashMap<SaysKey, (bool, std::time::Instant)>> = Default::default();
        }
        let key = (self.project.root.clone(), id.to_string(), self.scripts_rev, events.clone());
        if let Some(b) = SEEN.with(|s| s.borrow().get(&key).filter(|(_, at)| at.elapsed().as_secs_f32() < 3.0).map(|(b, _)| *b)) {
            return b;
        }
        let says = self.reads_own_text(&events);
        SEEN.with(|s| {
            let mut s = s.borrow_mut();
            if s.len() > 256 {
                s.clear();
            }
            s.insert(key, (says, std::time::Instant::now()));
        });
        says
    }

    /// Whether a script function named in `events` (as JSON) calls `self_text()`.
    fn reads_own_text(&self, events: &str) -> bool {
        let mut files = self.project.script_files();
        let (plugins, _) = rustpg_engine::plugins::enabled(&self.project);
        for (pid, _) in plugins {
            files.extend(rustpg_engine::project::script_files_in(&rustpg_engine::plugins::plugin_dir(&self.project.root, &pid).join("scripts")));
        }
        files.iter().filter_map(|f| std::fs::read_to_string(f).ok()).any(|src| {
            rustpg_engine::script_refs::functions(&src).into_iter().any(|f| f.text.contains("self_text(") && events.contains(&format!("\"{}\"", f.name)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::create_project;

    fn ws(name: &str) -> (Workspace, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg_gamesettings_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir).unwrap();
        (Workspace::new(dir.clone(), crate::Gpu::No).unwrap(), dir)
    }

    #[test]
    fn factions_are_added_set_against_each_other_renamed_everywhere_and_removed() {
        let (mut ws, dir) = ws("factions");
        assert_eq!(id_of(" Forest folk! "), "forest_folk");
        ws.faction_add("Forest folk").unwrap();
        ws.faction_add("Bandits").unwrap();
        assert!(ws.faction_add("Forest folk").unwrap().contains("forest_folk_2"), "a second of the same name gets an id of its own");
        ws.faction_set_attitude("forest_folk", "bandits", Attitude::Hostile).unwrap();
        assert_eq!(ws.project.config.factions.attitude("bandits", "forest_folk"), Attitude::Hostile);
        assert!(ws.faction_set_attitude("bandits", "bandits", Attitude::Hostile).is_err());
        // A character of the bandits and a script that changes the standing with them.
        let player = "hero".to_string();
        let mut c = rustpg_engine::defs::CharacterDef::fresh(&player);
        c.faction = "bandits".into();
        ws.project.db.characters.retain(|x| x.id != player);
        ws.project.db.characters.push(c);
        ws.project.config.player = player.clone();
        ws.project.db.reindex();
        ws.defs_dirty = true;
        ws.save_defs().unwrap();
        std::fs::write(dir.join("scripts").join("deal.rhai"), "fn deal() { change_standing(\"bandits\", 10); }\n").unwrap();
        assert_eq!(ws.player_faction(), "bandits");
        assert!(ws.factions_status().contains("player=bandits"), "{}", ws.factions_status());
        let said = ws.faction_set_id("bandits", "outlaws").unwrap();
        assert!(said.contains("deal.rhai"), "{said}");
        assert_eq!(ws.project.db.faction_of(&player), "outlaws");
        assert_eq!(ws.project.config.factions.attitude("outlaws", "forest_folk"), Attitude::Hostile, "the table follows");
        assert!(std::fs::read_to_string(dir.join("scripts").join("deal.rhai")).unwrap().contains("\"outlaws\""));
        assert!(ws.faction_set_id("outlaws", "forest_folk").is_err(), "two would become one");
        ws.faction_set_name("outlaws", "The Outlaws").unwrap();
        assert_eq!(ws.project.config.factions.get("outlaws").unwrap().name, "The Outlaws");
        let said = ws.faction_remove("outlaws").unwrap();
        assert!(said.contains("still name it"), "{said}");
        assert!(ws.project.config.factions.relations.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hooks_are_registered_ordered_switched_off_and_get_a_new_function() {
        let (mut ws, dir) = ws("hooks");
        let said = ws.hook_new_function("damage", &[]).unwrap();
        assert!(said.contains("on_damage"), "{said}");
        let text = std::fs::read_to_string(dir.join("scripts").join("hooks.rhai")).unwrap();
        assert!(text.contains("fn on_damage(m)") && text.contains("attacker, target") && text.contains("\n    m\n"), "{text}");
        assert!(ws.refs.functions.iter().any(|f| f == "on_damage"));
        // hooks.rhai open in a tab with changes not saved (any tab, shown or not): refused, the file as it was.
        let hooks_file = dir.join("scripts").join("hooks.rhai");
        let other = dir.join("scripts").join("main.rhai");
        assert!(ws.hook_new_function("damage", &[other.clone(), hooks_file]).unwrap_err().contains("save it first"));
        assert_eq!(std::fs::read_to_string(dir.join("scripts").join("hooks.rhai")).unwrap(), text);
        // A second one for the same hook: a name of its own; a hook that only tells hands nothing back.
        ws.hook_new_function("damage", &[other]).unwrap();
        ws.hook_new_function("new_game", &[]).unwrap();
        let text = std::fs::read_to_string(dir.join("scripts").join("hooks.rhai")).unwrap();
        assert!(text.contains("fn on_damage_2(m)") && text.contains("fn on_new_game(m) {\n    // Queue"), "{text}");
        assert!(rustpg_engine::script::ScriptHost::new().load_source(&text).is_ok(), "the stubs compile");
        assert_eq!(ws.hooks_status(), "hooks=[damage:on_damage:0:on damage:on_damage_2:0:on new_game:on_new_game:0:on]");
        ws.hook_move(1, true).unwrap();
        assert!(ws.hook_move(0, true).is_err(), "the first can't go earlier");
        ws.hook_set(0, None, Some(5), Some(false)).unwrap();
        ws.hook_set(1, Some("on_new_game"), None, None).unwrap();
        assert_eq!(ws.hooks_status(), "hooks=[damage:on_damage_2:5:off damage:on_new_game:0:on new_game:on_new_game:0:on]");
        assert!(ws.hook_add("nonsense", "on_damage").is_err());
        ws.hook_remove(2).unwrap();
        assert_eq!(ws.project.config.hooks.len(), 2);
        // Saved and read back: off stays off.
        ws.save_defs().unwrap();
        let back = rustpg_engine::project::Project::load(&dir).unwrap();
        assert!(!back.config.hooks[0].enabled && back.config.hooks[1].enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_start_is_a_spawn_of_the_start_map_and_one_is_added_where_there_is_none() {
        let (mut ws, dir) = ws("start");
        let start = ws.project.config.start_map.clone();
        let spawns = ws.spawns_of(&start);
        assert!(!spawns.is_empty(), "a new project starts at a spawn");
        assert!(ws.set_start(&start, Some("nowhere")).is_err());
        assert!(ws.set_start("nowhere", None).is_err());
        // The setting names a spawn the map lacks: the fix adds it at a free tile.
        ws.project.config.start_spawn = "gate".into();
        let said = ws.add_start_spawn().unwrap();
        assert!(said.contains("gate"), "{said}");
        let map = ws.map_now(&start).unwrap();
        let z = map.spawn_point("gate").expect("the spawn is on the map");
        assert!(free_tiles(&ws.project.load_map(&start).unwrap(), &ws.project.db)[(z.y * map.width + z.x) as usize], "it stands on a free tile");
        // One step: undone, the spawn is gone and the setting back.
        ws.history_frame(None);
        assert_eq!(ws.project.config.start_spawn, "gate");
        assert!(ws.undo().is_some());
        assert!(ws.map_now(&start).unwrap().spawn_point("gate").is_none());
        let said = ws.set_start(&start, Some(&spawns[0].name)).unwrap();
        assert!(said.contains(&spawns[0].name), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_prop_whose_events_read_its_placements_text_is_known() {
        let (mut ws, dir) = ws("signtext");
        let mut p = rustpg_engine::defs::PropDef::fresh("road_sign");
        assert!(!ws.says_own_text("road_sign"));
        let mut t = rustpg_engine::events::Trigger::new(rustpg_engine::events::TriggerOn::Interact);
        t.actions.push(rustpg_engine::events::Action::RunScript { function: "read_sign".into() });
        p.triggers.push(t);
        ws.project.db.props.push(p);
        ws.project.db.reindex();
        std::fs::write(dir.join("scripts").join("signs.rhai"), "fn read_sign() { let t = self_text(); if t != \"\" { say(t); } }\nfn other() { say(\"x\"); }\n").unwrap();
        assert!(ws.says_own_text("road_sign"));
        std::fs::write(dir.join("scripts").join("signs.rhai"), "fn read_sign() { say(\"Hello\"); }\n").unwrap();
        ws.scripts_rev += 1;
        assert!(!ws.says_own_text("road_sign"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
