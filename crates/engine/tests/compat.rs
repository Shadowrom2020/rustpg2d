//! Files written by 0.35 keep loading: the example project's definitions and its village as of
//! the tag v0.35.0-alpha.1, and a quick save of the 0.35 game and of each release's game since. A project of an older version is
//! refused with the one message (see `fixtures/README.md`).

use std::path::{Path, PathBuf};

use rustpg2d_engine::defs::{CharacterDef, ItemDef, PropDef, StructureDef};
use rustpg2d_engine::map::io;
use rustpg2d_engine::map::ZoneKind;
use rustpg2d_engine::project::{self, Project};
use rustpg2d_engine::skills::SpellDef;
use rustpg2d_engine::state::{WorldState, SAVE_VERSION};

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(rel)
}

/// The 0.35 example's definitions load whole: no entry is left out, and the fields this version
/// dropped (an item's `held` picture, a spell's `effect`) are read and left out.
#[test]
fn definitions_of_0_35_0_load() {
    let root = fixture("project-0.35.0");
    assert!(!project::made_before_035(&root));
    let (p, warnings) = Project::load_with_warnings(&root).expect("the 0.35 project loads");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(p.config.name, "R(ust)PG2D example");
    assert_eq!(p.config.rules_version, rustpg2d_engine::srd::RULES_VERSION);
    let db = &p.db;
    for (what, n) in [("items", db.items.len()), ("props", db.props.len()), ("characters", db.characters.len()), ("spells", db.spells.len()), ("classes", db.classes.len()), ("races", db.races.len()), ("models", db.models.len()), ("materials", db.materials.len()), ("structures", db.structures.len()), ("quests", db.quests.len()), ("sheets", db.sheets.len())] {
        assert!(n > 0, "no {what}");
    }
    let text = |f: &str| std::fs::read_to_string(root.join("defs").join(f)).unwrap();
    assert!(text("items.ron").contains("held:") && text("spells.ron").contains("effect: Parts"), "the fixture has the fields 0.36 dropped");
    // Weapons and armor carry their SRD categories as written (nothing is upgraded on reading).
    assert!(db.items.iter().filter_map(|i| i.weapon.as_ref()).all(|w| w.category.is_some()));
    assert!(db.items.iter().filter_map(|i| i.armor.as_ref()).all(|a| a.category.is_some()));
    assert!(db.spells.iter().all(|s| s.story_only || !s.parts.is_empty()), "every spell has its parts");
}

/// The 0.35 definitions written by today's writer read back the same, without the dropped fields.
#[test]
fn definitions_of_0_35_0_round_trip() {
    let db = Project::load(&fixture("project-0.35.0")).unwrap().db;
    fn again<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(v: &Vec<T>) -> String {
        let text = project::ron_text(v).unwrap();
        let back: Vec<T> = ron::from_str(&text).unwrap();
        assert_eq!(&back, v);
        text
    }
    assert!(!again::<ItemDef>(&db.items).contains("held:"));
    again::<PropDef>(&db.props);
    again::<CharacterDef>(&db.characters);
    assert!(!again::<SpellDef>(&db.spells).contains("effect: Parts"));
    again::<StructureDef>(&db.structures);
}

/// The 0.35 village (map format version 3) loads whole and is written again the same.
#[test]
fn map_of_0_35_0_loads() {
    let path = fixture("maps/village-0.35.0.map");
    let mut warnings = Vec::new();
    let m = io::load_with(&path, &mut |w| warnings.push(w)).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(m.name, "village");
    assert!(!m.ground.is_empty() && !m.materials.is_empty() && !m.decor.is_empty() && !m.entities.is_empty());
    assert!(m.zones.iter().any(|z| z.kind == ZoneKind::Spawn && z.name == "start"));
    // Written again, it reads back the same (0.35 wrote an empty `body` in placed characters'
    // looks, a field this version dropped: the file's bytes differ by that).
    let bytes = io::encode(&m).unwrap();
    let back = io::decode(&bytes).unwrap();
    assert_eq!(io::Meta::of(&back), io::Meta::of(&m));
    assert_eq!((&back.materials, &back.decor_defs, &back.decor, &back.collision), (&m.materials, &m.decor_defs, &m.decor, &m.collision));
    assert_eq!(io::encode(&back).unwrap(), bytes, "and again byte for byte");
}

/// A project of a version before 0.35 (here 0.27's `project.ron`: no rules version) is refused
/// with the message that sends it to 0.35.
#[test]
fn projects_before_0_35_are_refused() {
    let root = fixture("project-0.27.0");
    assert!(project::made_before_035(&root));
    assert_eq!(project::refuse_before_035(&root).unwrap_err().to_string(), project::MADE_BEFORE_035);
}

/// A quick save written by the 0.35 game loads, and today's writer writes it the same way.
#[test]
fn save_of_0_35_0_loads() {
    let s = std::fs::read_to_string(fixture("saves/save-0.35.0.ron")).unwrap();
    let w = WorldState::from_ron(&s).unwrap();
    assert_eq!((w.version, w.current_map.as_str()), (SAVE_VERSION, "house"));
    assert!(w.flags.contains("fixture_flag"));
    assert_eq!(w.vars.get("fixture_var"), Some(&7));
    assert_eq!(w.inventory.count("potion"), 2);
    assert!(w.quests.contains_key("lost_cat") && w.player_hp.is_some());
    // (0.35 wrote the hero's mana of before the SRD rules; 0.36 reads and drops it.)
    assert!(s.contains("\n    mana: 20.0,\n"));
    assert_eq!(w.to_ron().unwrap(), s.trim_end().replace("\n    mana: 20.0,\n", "\n"), "written again unchanged but for the mana");
}

/// The quick saves of the releases since 0.35 (the fixtures' README says how they were played):
/// each loads with what it holds (quests, the bag, a level-up, a fight's leftovers), and today's
/// writer writes it again byte for byte.
#[test]
fn saves_of_the_releases_since_0_35_load() {
    for release in ["0.36.0-alpha.1", "0.36.1-alpha.1"] {
        let s = std::fs::read_to_string(fixture(&format!("saves/save-{release}.ron"))).unwrap();
        let w = WorldState::from_ron(&s).unwrap_or_else(|e| panic!("the save of {release}: {e:#}"));
        assert_eq!((w.version, w.current_map.as_str()), (SAVE_VERSION, "forest"), "{release}");
        assert!(w.flags.contains("fixture_flag") && w.vars.get("fixture_var") == Some(&7), "{release}");
        assert_eq!((w.inventory.count("potion"), w.money), (2, 25), "{release}");
        let stage = |q: &str| w.quests.get(q).map(|q| q.stage);
        assert_eq!((stage("lost_cat"), stage("pest_control")), (Some(0), Some(1)), "{release}");
        // A level-up (its hit points rolled), and the fight: the rat defeated, the rolls kept.
        assert_eq!((w.level, w.xp, w.player_hp, w.hp_rolls.len()), (2, 325, Some(20), 1), "{release}");
        assert_eq!(w.vars.get("rats_defeated"), Some(&1), "{release}");
        assert!(w.rolls.iter().any(|r| r.id == "attack" && r.label.starts_with("Giant Rat")), "{release}");
        assert!(w.entities["forest"].values().any(|e| !e.active), "{release}: the defeated rat");
        assert_eq!(w.to_ron().unwrap(), s.trim_end(), "{release}: written again unchanged");
    }
}

#[test]
fn minimal_save_loads_with_defaults() {
    let s = std::fs::read_to_string(fixture("saves/minimal.ron")).unwrap();
    let w = WorldState::from_ron(&s).unwrap();
    assert_eq!((w.current_map.as_str(), w.player_pos), ("village", (100.0, 200.0)));
    assert_eq!(w.hour, project::default_start_hour());
    assert!(w.player_hp.is_none() && w.quests.is_empty() && w.companions.is_empty());
    // Written by today's code and read back: the same save, with the version.
    let text = w.to_ron().unwrap();
    assert!(text.contains(&format!("version: {SAVE_VERSION}")));
    assert_eq!(WorldState::from_ron(&text).unwrap().to_ron().unwrap(), text);
}

/// The three files 0.35 shared things in (an asset package, a plugin file, the starter library
/// file) are read as packs: what they hold comes back, under a manifest made up from what the
/// file says (`legacy`); written again, each is a pack of now.
#[test]
fn shared_files_of_0_35_0_are_read_as_packs() {
    use rustpg2d_engine::packs::{kind_of, FileKind, Pack, STARTER_ID};
    let read = |name: &str| std::fs::read(fixture(&format!("packs/{name}"))).unwrap();
    // An asset package: the barrel, its picture, a script function.
    let bytes = read("asset-package-0.35.0.r2dpack");
    assert_eq!(kind_of(&bytes).unwrap(), FileKind::OldPackage);
    let pack = Pack::from_bytes(&bytes).unwrap();
    assert!(pack.manifest.legacy && pack.manifest.id == "barrels" && pack.manifest.title == "Barrels");
    let barrel = pack.assets.db.prop("barrel").expect("the barrel");
    assert_eq!((barrel.name.as_str(), barrel.sprite.sheet.as_str()), ("Barrel", "barrel_painted"));
    assert!(pack.assets.files.contains_key("sprites/painted/barrel.png") && pack.assets.scripts.contains_key("barrel_knock"));
    assert_eq!(pack.code(), ["script function barrel_knock"]);
    // A plugin file: the plugin with its definition and script.
    let bytes = read("plugin-0.35.0.r2dplugin");
    assert_eq!(kind_of(&bytes).unwrap(), FileKind::OldPlugin);
    let pack = Pack::from_bytes(&bytes).unwrap();
    assert_eq!((pack.manifest.id.as_str(), pack.manifest.title.as_str(), pack.manifest.version.as_str(), pack.manifest.legacy), ("plugin.hard_mode", "Hard mode", "1.0", true));
    assert_eq!(pack.plugins.len(), 1);
    assert!(pack.plugins[0].files.iter().any(|(f, _)| f == "scripts/hard_mode.rhai"));
    let (id, def, _) = rustpg2d_engine::plugins::from_file(&bytes).unwrap().remove(0);
    assert_eq!((id.as_str(), def.name.as_str()), ("hard_mode", "Hard mode"));
    // The starter library file: the starter pack, with its plugin and history.
    let bytes = read("starter-0.35.0.r2dlib");
    assert_eq!(kind_of(&bytes).unwrap(), FileKind::OldStarter);
    let pack = Pack::from_bytes(&bytes).unwrap();
    assert_eq!((pack.manifest.id.as_str(), pack.manifest.version.as_str(), pack.manifest.legacy), (STARTER_ID, "0.35.0-alpha.1", true));
    assert!(pack.assets.db.prop("barrel").is_some() && pack.plugins.iter().any(|p| p.id == "hard_mode"));
    assert!(pack.history.as_deref().is_some_and(|h| h.contains("prop:barrel")));
    // Written again: packs of now, holding the same.
    for name in ["asset-package-0.35.0.r2dpack", "plugin-0.35.0.r2dplugin", "starter-0.35.0.r2dlib"] {
        let old = Pack::from_bytes(&read(name)).unwrap();
        let now = old.to_bytes().unwrap();
        assert_eq!(kind_of(&now).unwrap(), FileKind::Pack, "{name}");
        let back = Pack::from_bytes(&now).unwrap();
        assert!(!back.manifest.legacy && back.manifest.id == old.manifest.id, "{name}");
        assert!(back.assets.db == old.assets.db && back.assets.files == old.assets.files && back.plugins == old.plugins && back.history == old.history, "{name}");
    }
}
