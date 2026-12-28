//! The lists pickers, completion and checks need: the project's ids, the names placed on its maps,
//! the flags and variables its triggers use. [`Workspace::refresh_refs`] gathers them.

use std::collections::HashMap;

use rustpg_engine::entity::EntityKind;
use rustpg_engine::script::ScriptHost;
use rustpg_engine::map::{Map, ZoneKind};

use crate::filestamp::FileStamp;
use crate::workspace::Workspace;

/// What a placed character is seen doing ([`Refs::works`]).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Does {
    /// It plays this animation: at work, carrying something.
    Anim(String),
    /// It sits or lies on a placed prop of this definition.
    Uses(String),
    /// It has this item in hand or on its back.
    Holds(String),
}

/// Values offered by pickers and checked by the script check.
#[derive(Default, Clone)]
pub struct Refs {
    pub items: Vec<String>,
    /// Prop definition ids.
    pub props: Vec<String>,
    pub maps: Vec<String>,
    /// "self", "player" and entity names on the current map.
    pub targets: Vec<String>,
    pub functions: Vec<String>,
    /// Those of them the enabled plugins' scripts bring.
    pub plugin_functions: Vec<String>,
    /// Cut-scene assets (*Play cutscene* takes their ids beside script functions).
    pub cutscenes: Vec<String>,
    /// Animation ids (`defs/animations.ron`).
    pub animations: Vec<String>,
    /// map -> spawn names
    pub spawns: HashMap<String, Vec<String>>,
    /// map -> its transition zones: (zone, target map, target zone)
    pub transitions: HashMap<String, Vec<(String, String, String)>>,
    /// Name of the open map.
    pub current_map: String,
    pub flags: Vec<String>,
    pub sounds: Vec<String>,
    pub characters: Vec<String>,
    /// All prop state names (for "Set prop state" / "Prop state").
    pub states: Vec<String>,
    /// Named entities on all maps (script targets).
    pub entity_names: Vec<String>,
    /// Zones of all maps, by name (quest markers lead to them).
    pub zone_names: Vec<String>,
    /// Dialog speakers for the open map: (value, explanation).
    pub speakers: Vec<(String, String)>,
    /// Flags and variables used by triggers anywhere in the project.
    pub all_flags: Vec<String>,
    pub vars: Vec<String>,
    /// Quest ids with their number of stages.
    pub quests: Vec<String>,
    /// Placed characters' names (every map), then character definitions: quest givers.
    pub people: Vec<String>,
    /// The placed characters of every map: (name, definition).
    pub placed_characters: Vec<(String, String)>,
    /// What the placed characters of every map do where they stand and at their day's stops: (their definition, what).
    pub works: Vec<(String, Does)>,
    pub quest_stages: HashMap<String, Vec<String>>,
    pub skills: Vec<String>,
    pub spells: Vec<String>,
    /// Race ids (Characters › Races).
    pub races: Vec<String>,
    /// Class and subclass ids (Characters › Classes).
    pub classes: Vec<String>,
    /// Magical contagion ids (Rules › Contagions).
    pub diseases: Vec<String>,
    /// Common event ids (Story › Common events).
    pub common_events: Vec<String>,
    /// Faction ids (the World page).
    pub factions: Vec<String>,
    /// Crafting stations named by recipes.
    pub stations: Vec<String>,
    /// Achievement ids.
    pub achievements: Vec<String>,
    /// Texture ids (pictures, effects).
    pub sheets: Vec<String>,
    /// Named animations of sprite sheets (their tags).
    pub sheet_tags: HashMap<String, Vec<rustpg_engine::defs::FrameTag>>,
    /// Emotion names (the tags of Emotions sprite sheets).
    pub emotions: Vec<String>,
    /// The kinds of tool the project's items are (`ItemDef::tool`: "pickaxe", "fishing rod").
    pub tools: Vec<String>,
    /// The piece styles the project's 3D model pieces have (`ModelPart::style`: "leather_armor").
    pub styles: Vec<String>,
    /// The builds the races' bodies come in (`RaceDef::builds`: "strong", "heavy").
    pub builds: Vec<String>,
    /// Each race's bodies (its men's, then its women's): a figure's builds.
    pub race_bodies: Vec<Vec<String>>,
    /// Each prop definition's states, by its id (the first is its default).
    pub prop_states: HashMap<String, Vec<String>>,
}

/// What the dropdowns need from one map ([`Workspace::refresh_refs`]), with the file's stamp.
#[derive(Clone, Default)]
pub struct MapRefs {
    stamp: FileStamp,
    names: Vec<String>,
    zones: Vec<String>,
    /// The placed characters: (name, definition) (quest givers and talk targets).
    people: Vec<(String, String)>,
    works: Vec<(String, Does)>,
    flags: Vec<String>,
    vars: Vec<String>,
    spawns: Vec<String>,
    transitions: Vec<(String, String, String)>,
}

impl MapRefs {
    fn of(map: &Map, stamp: FileStamp) -> Self {
        let mut r = MapRefs { stamp, ..Default::default() };
        r.names.extend(map.entities.iter().filter(|e| !e.name.is_empty()).map(|e| e.name.clone()));
        r.zones.extend(map.zones.iter().filter(|z| !z.name.is_empty()).map(|z| z.name.clone()));
        r.people.extend(map.entities.iter().filter(|e| !e.name.is_empty() && e.kind == rustpg_engine::entity::EntityKind::Character).map(|e| (e.name.clone(), e.def.clone())));
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Character) {
            let mut does = |d: Does| r.works.push((e.def.clone(), d));
            for a in e.activity.iter().chain(e.schedule.iter().filter_map(|s| s.activity.as_ref())) {
                does(Does::Anim(if a.anim.is_empty() { a.kind.id().to_string() } else { a.anim.clone() }));
            }
            // (A stop's furniture on another map isn't followed.)
            for s in e.schedule.iter().filter(|s| !s.prop.is_empty() && (s.map.is_empty() || s.map == map.name)) {
                if let Some(p) = map.entities.iter().find(|p| p.kind == EntityKind::Prop && p.name == s.prop) {
                    does(Does::Uses(p.def.clone()));
                }
            }
            if !e.carrying.is_empty() {
                does(Does::Anim("carry".into()));
                does(Does::Anim("walk_carry".into()));
            }
            if let Some(q) = &e.equipment {
                crate::modellacks::in_hands(q).for_each(|i| does(Does::Holds(i.to_string())));
            }
        }
        r.works.sort();
        r.works.dedup();
        collect_map_names(map, &mut r.flags, &mut r.vars);
        r.spawns = map.zones.iter().filter(|z| z.kind == ZoneKind::Spawn).map(|z| z.name.clone()).collect();
        r.transitions = map
            .zones
            .iter()
            .filter_map(|z| match &z.kind {
                ZoneKind::Transition { target_map, target_zone } => Some((z.name.clone(), target_map.clone(), target_zone.clone())),
                _ => None,
            })
            .collect();
        r
    }
}

/// Flag names used anywhere on a map (for suggestions).
/// Flag and variable names used by triggers (conditions and actions, also nested in "If").
pub fn collect_names(ts: &[rustpg_engine::events::Trigger], flags: &mut Vec<String>, vars: &mut Vec<String>) {
    use rustpg_engine::events::{Action, Cond, Condition};
    fn conds(cs: &[Condition], flags: &mut Vec<String>, vars: &mut Vec<String>) {
        for c in cs {
            match &c.cond {
                Cond::Flag { name } => flags.push(name.clone()),
                Cond::Var { name, .. } => vars.push(name.clone()),
                _ => {}
            }
        }
    }
    fn actions(a: &[Action], flags: &mut Vec<String>, vars: &mut Vec<String>) {
        rustpg_engine::events::walk_actions(a, &mut |a| match a {
            Action::SetFlag { name, .. } => flags.push(name.clone()),
            Action::SetVar { name, .. } => vars.push(name.clone()),
            Action::Choice { var, shown_if, .. } => {
                vars.push(var.clone());
                shown_if.iter().for_each(|c| conds(c, flags, vars));
            }
            Action::InputNumber { var, .. } => vars.push(var.clone()),
            Action::If { conditions, .. } => conds(conditions, flags, vars),
            _ => {}
        });
    }
    for t in ts {
        conds(&t.conditions, flags, vars);
        actions(&t.actions, flags, vars);
    }
}

fn collect_flags(map: &Map, out: &mut Vec<String>) {
    let mut vars = Vec::new();
    collect_map_names(map, out, &mut vars);
}

/// Flags and variables used by a map's triggers (map, entities, zones).
fn collect_map_names(map: &Map, flags: &mut Vec<String>, vars: &mut Vec<String>) {
    rustpg_engine::events::walk_map_triggers(&map.name, map, &mut |_, ts| collect_names(ts, flags, vars));
}

/// Dialog speakers to offer for a map: placeholders, the characters on it (definition
/// names and named instances) and speakers its dialogs already use.
pub fn speakers_of(map: &Map, db: &rustpg_engine::defs::Database) -> Vec<(String, String)> {
    use rustpg_engine::events::Action;
    let mut out: Vec<(String, String)> = vec![("{self}".into(), "name of the trigger's owner".into()), ("{player}".into(), "the player's name".into()), ("{leader}".into(), "the one who leads the party (the hero unless a member leads)".into())];
    let mut add = |v: String, hint: String| {
        if !v.trim().is_empty() && !out.iter().any(|(o, _)| *o == v) {
            out.push((v, hint));
        }
    };
    for e in map.entities.iter().filter(|e| e.kind == EntityKind::Character) {
        if !e.name.is_empty() {
            let mut c = e.name.chars();
            let nice: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            add(nice.replace('_', " "), format!("'{}' on this map", e.name));
        }
        if let Some(d) = db.character(&e.def) {
            add(d.name.clone(), "character on this map".into());
        }
    }
    fn used(acts: &[Action], out: &mut Vec<String>) {
        rustpg_engine::events::walk_actions(acts, &mut |a| match a {
            Action::Dialog { speaker, .. } | Action::Choice { speaker, .. } => out.push(speaker.clone()),
            _ => {}
        });
    }
    let mut names = Vec::new();
    rustpg_engine::events::walk_map_triggers(&map.name, map, &mut |_, ts| ts.iter().for_each(|t| used(&t.actions, &mut names)));
    names.sort();
    for n in names {
        add(n, "used in a dialog here".into());
    }
    out
}

impl Workspace {
    /// Rebuilds dropdown suggestions (items, maps, spawns, script functions, ...).
    pub fn refresh_refs(&mut self) {
        let mut spawns: HashMap<String, Vec<String>> = HashMap::new();
        let mut transitions: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
        // Names used anywhere in the project (for the script editor's completion).
        let mut all_names: Vec<String> = Vec::new();
        let mut zone_names: Vec<String> = Vec::new();
        let mut all_flags: Vec<String> = Vec::new();
        let mut all_vars: Vec<String> = Vec::new();
        let mut people: Vec<(String, String)> = Vec::new();
        let mut works: Vec<(String, Does)> = Vec::new();
        for m in &self.maps {
            let refs = match &self.doc {
                Some(d) if &d.map.name == m => MapRefs::of(&d.map, FileStamp::default()),
                _ => {
                    let path = self.project.map_path(m);
                    match self.map_refs.get_mut(m).and_then(|r| (r.stamp.there() && r.stamp.still_kept(&path)).then_some(r)) {
                        Some(r) => r.clone(),
                        None => match (FileStamp::of(&path), self.project.load_map(m)) {
                            (stamp, Ok(x)) => {
                                let r = MapRefs::of(&x, stamp);
                                self.map_refs.insert(m.clone(), r.clone());
                                r
                            }
                            (_, Err(_)) => continue,
                        },
                    }
                }
            };
            all_names.extend(refs.names);
            zone_names.extend(refs.zones);
            people.extend(refs.people);
            works.extend(refs.works);
            all_flags.extend(refs.flags);
            all_vars.extend(refs.vars);
            spawns.insert(m.clone(), refs.spawns);
            transitions.insert(m.clone(), refs.transitions);
        }
        rustpg_engine::events::walk_db_triggers(&self.project.db, &mut |_, ts| collect_names(ts, &mut all_flags, &mut all_vars));
        for v in [&mut all_names, &mut zone_names, &mut all_flags, &mut all_vars] {
            v.retain(|s| !s.is_empty());
            v.sort();
            v.dedup();
        }
        let mut scripts = ScriptHost::new();
        // (The enabled plugins' functions count too: hooks and menu entries may name them.)
        let plugin_dirs: Vec<std::path::PathBuf> = rustpg_engine::plugins::enabled(&self.project).0.iter().map(|(id, _)| rustpg_engine::plugins::plugin_dir(&self.project.root, id).join("scripts")).collect();
        let plugin_functions = plugin_dirs.iter().flat_map(|d| rustpg_engine::project::script_files_in(d)).filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|src| crate::scripts::defined_functions(&src)).collect();
        scripts.set_extra_dirs(plugin_dirs);
        scripts.load_dir(&self.project.scripts_dir());
        let mut targets = vec!["self".to_string(), "player".to_string()];
        let mut flags = Vec::new();
        if let Some(doc) = &self.doc {
            targets.extend(doc.map.entities.iter().filter(|e| !e.name.is_empty()).map(|e| e.name.clone()));
            collect_flags(&doc.map, &mut flags);
        }
        flags.sort();
        flags.dedup();
        self.refs = Refs {
            items: self.project.db.items.iter().map(|i| i.id.clone()).collect(),
            props: self.project.db.props.iter().map(|p| p.id.clone()).collect(),
            maps: self.maps.clone(),
            targets,
            functions: scripts.function_names(),
            plugin_functions,
            spawns,
            transitions,
            current_map: self.doc.as_ref().map(|d| d.map.name.clone()).unwrap_or_default(),
            flags,
            sounds: self.project.db.sounds.iter().map(|s| s.id.clone()).collect(),
            characters: self.project.db.characters.iter().map(|c| c.id.clone()).collect(),
            states: {
                let mut v: Vec<String> = self.project.db.props.iter().flat_map(|p| p.state_names()).collect();
                v.sort();
                v.dedup();
                v
            },
            entity_names: all_names,
            zone_names,
            speakers: self.doc.as_ref().map(|d| speakers_of(&d.map, &self.project.db)).unwrap_or_default(),
            all_flags,
            vars: all_vars,
            quests: self.project.db.quests.iter().map(|q| q.id.clone()).collect(),
            people: {
                let mut names: Vec<String> = people.iter().map(|(n, _)| n.clone()).collect();
                names.sort();
                names.dedup();
                names.extend(self.project.db.characters.iter().map(|c| c.id.clone()));
                names
            },
            placed_characters: {
                people.sort();
                people.dedup();
                people
            },
            works: {
                works.sort();
                works.dedup();
                works
            },
            quest_stages: self.project.db.quests.iter().map(|q| (q.id.clone(), q.stages.clone())).collect(),
            // Proficiency ids (SRD skills, tools, saving throws) for skill fields.
            skills: rustpg_engine::srd::abilities::proficiency_choices(),
            races: self.project.db.races.iter().map(|r| r.id.clone()).collect(),
            classes: self.project.db.classes.iter().flat_map(|c| std::iter::once(c.id.clone()).chain(c.subclasses.iter().map(|s| s.id.clone()))).collect(),
            common_events: self.project.db.common_events.iter().map(|r| r.id.clone()).collect(),
            cutscenes: self.project.db.cutscenes.iter().map(|r| r.id.clone()).collect(),
            animations: self.project.db.animations.iter().map(|r| r.id.clone()).collect(),
            diseases: self.project.db.diseases.iter().map(|r| r.id.clone()).collect(),
            factions: self.project.config.factions.list.iter().map(|f| f.id.clone()).collect(),
            spells: self.project.db.spells.iter().map(|q| q.id.clone()).collect(),
            achievements: self.project.db.achievements.iter().map(|a| a.id.clone()).collect(),
            stations: {
                let mut v: Vec<String> = self.project.db.recipes.iter().map(|r| r.station.clone()).filter(|s| !s.is_empty()).collect();
                v.sort();
                v.dedup();
                v
            },
            sheets: self.project.db.textures.iter().map(|q| q.id.clone()).collect(),
            sheet_tags: self.project.db.textures.iter().filter(|q| !q.tags.is_empty()).map(|q| (q.id.clone(), q.tags.clone())).collect(),
            emotions: self.project.db.textures.iter().filter(|q| q.kind == rustpg_engine::defs::TextureKind::Emotions).flat_map(|q| q.tags.iter().map(|t| t.name.clone())).collect(),
            tools: {
                let mut v: Vec<String> = self.project.db.items.iter().map(|i| i.tool.clone()).filter(|t| !t.is_empty()).collect();
                v.sort_by_key(|t| t.to_lowercase());
                v.dedup();
                v
            },
            styles: {
                let mut v: Vec<String> = self.project.db.models.iter().filter_map(|m| m.part.as_ref()).map(|p| p.style.clone()).filter(|s| !s.is_empty()).collect();
                v.sort_by_key(|s| s.to_lowercase());
                v.dedup();
                v
            },
            builds: crate::looks::builds(&self.project.db),
            race_bodies: self.project.db.races.iter().map(|r| r.bodies_male.iter().chain(&r.bodies_female).cloned().collect()).filter(|b: &Vec<String>| !b.is_empty()).collect(),
            prop_states: self.project.db.props.iter().map(|p| (p.id.clone(), p.state_names())).collect(),
        };
    }

}

#[cfg(test)]
mod tests {
    use crate::Workspace;

    /// A map that isn't open, written twice within a step of the clock and as long the second time: the names offered are
    /// those it has now.
    #[test]
    fn a_map_written_again_at_once_gives_its_new_names() {
        crate::filestamp::tests::coarse_clock();
        let dir = std::env::temp_dir().join(format!("rustpg_refs_again_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.doc = None;
        ws.refresh_refs();
        let old = ws.project.load_map("start").unwrap().zones[0].name.clone();
        assert!(ws.refs.zone_names.contains(&old), "{:?}", ws.refs.zone_names);
        let new = crate::filestamp::tests::rename_zone_at_once(&ws, "start");
        ws.refresh_refs();
        assert!(ws.refs.zone_names.contains(&new) && !ws.refs.zone_names.contains(&old), "{:?}", ws.refs.zone_names);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
