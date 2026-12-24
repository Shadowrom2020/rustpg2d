//! A new game without the character creator: the player character's definition makes the hero
//! (its race, its class with subclass and choices, its level, its stat block's scores, hit
//! points, speed, senses, proficiencies, languages and defenses), and from then on the hero is an
//! ordinary SRD character (a level-up adds the hit die and CON to the set hit points; a save keeps
//! them). With the character creator on, the definition's class, level and stat block stay out
//! of it: the creator decides.

use std::collections::BTreeMap;
use std::path::Path;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};
use rustpg_engine::state::WorldState;

use crate::common::{copy, Scratch};

fn said<'a>(status: &'a str, key: &str) -> &'a str {
    status.split_whitespace().find(|w| w.starts_with(key)).unwrap_or_default()
}

/// A part of `sheet=` (`lang:`, `res:`, `dv:`, `speed:`, `hp:`).
fn sheet<'a>(status: &'a str, part: &str) -> &'a str {
    said(status, "sheet=").split('|').find(|p| p.starts_with(part)).unwrap_or_default()
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
}

/// The example with its hero defined as a dwarf evoker of level 3: a stat block (INT 16, CON 14,
/// 30 hit points, 35 ft, darkvision and blindsight, Common and Elvish, fire resistance, immune to
/// being poisoned; Arcana and History), the subclass, three cantrips, five spells for the
/// spellbook and Scholar's expertise.
fn game(root: &Path, creator: bool) -> Game {
    let mut project = Project::load(root).expect("the example project loads");
    project.config.creation.enabled = creator;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    let mut picks = BTreeMap::new();
    picks.insert("cantrips".to_string(), vec!["fire-bolt".to_string(), "light".into(), "ray-of-frost".into()]);
    picks.insert("spells".to_string(), ["magic-missile", "shield", "sleep", "mage-armor", "misty-step"].map(String::from).to_vec());
    // (Scholar, level 2: expertise in a skill of the wizard's.)
    picks.insert("scholar".to_string(), vec!["arcana".to_string()]);
    hero.race = "dwarf".into();
    hero.class = Some(HeroClass { class: "wizard".into(), subclass: "evocation".into(), picks, ..Default::default() });
    hero.level = 3;
    hero.stats = Some(StatBlock {
        abilities: Abilities([8, 14, 14, 16, 12, 10]),
        proficiencies: vec!["arcana".into(), "history".into()],
        hp: 30,
        ac: 18,
        speed_ft: 35,
        senses: "darkvision 90 ft., blindsight 10 ft., passive Perception 11".into(),
        languages: "Common, Elvish".into(),
        resistances: vec!["fire".into()],
        condition_immunities: vec!["poisoned".into()],
        ..Default::default()
    });
    Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts")
}

#[test]
fn the_hero_is_made_from_its_definition_without_the_creator() {
    if !crate::common::start("hero_from_definition::the_hero_is_made_from_its_definition_without_the_creator", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hero-from-definition");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));

    // The creator off: the definition decides.
    let mut game_off = game(&tmp.join("proj"), false);
    let status = game_off.status();
    eprintln!("[hero] creator off: {} {} {} {} {} {} {} {}", said(&status, "class="), said(&status, "abilities="), said(&status, "hp="), said(&status, "slots="), said(&status, "levelup="), said(&status, "race="), said(&status, "sheet="), said(&status, "senses="));
    assert_eq!(said(&status, "class="), "class=wizard/evocation:3", "{status}");
    // The stat block's scores as written (the dwarf's +2 CON isn't added again).
    assert_eq!(said(&status, "abilities="), "abilities=STR8,DEX14,CON14,INT16,WIS12,CHA10", "{status}");
    // The stat block's hit points (the rules alone give 20: a d6 at level 3 with CON +2).
    assert_eq!(said(&status, "hp="), "hp=Some(30)", "{status}");
    assert_eq!(sheet(&status, "hp:"), "hp:30/30", "{status}");
    // A wizard's slots at level 3: four of level 1, two of level 2.
    assert_eq!(said(&status, "slots="), "slots=1:4/4,2:2/2", "{status}");
    // Every choice made in the definition: no level-up window waits.
    assert_eq!(said(&status, "levelup="), "levelup=-", "{status}");
    // The race the form names: a dwarf, with what dwarves have (poison resistance; the SRD 5.2.1's species give no language).
    assert!(said(&status, "race=").starts_with("race=dwarf"), "{status}");
    // The stat block's speed (not the dwarf's 30 ft), the dwarf's darkvision 120 ft (above the stat block's 90), blindsight.
    assert_eq!(sheet(&status, "speed:"), "speed:35", "{status}");
    assert_eq!(sheet(&status, "dv:"), "dv:120", "{status}");
    assert!(said(&status, "senses=").contains(":darkvision") && status.contains("see:blindsight10"), "{status}");
    // Languages: the stat block's (Common and Elvish).
    let lang = sheet(&status, "lang:");
    for l in ["common", "elvish"] {
        assert!(lang.contains(l), "{l} in {lang}");
    }
    // Resistances: the race's and the stat block's.
    let res = sheet(&status, "res:");
    assert!(res.contains("poison") && res.contains("fire"), "{res}");
    // Armor class from the gear (a tunic, no armor: 10 + DEX), not the stat block's 18.
    assert_eq!(sheet(&status, "ac:"), "ac:12", "{status}");
    let profs = said(&status, "profs=");
    for p in ["arcana", "history", "save:int", "save:wis"] {
        assert!(profs.contains(p), "{p} in {profs}");
    }
    // The spells it knows (cantrips and the spellbook).
    for s in ["fire-bolt", "magic-missile", "misty-step"] {
        assert!(status.contains(&format!("\"{s}\"")), "{s} known: {status}");
    }
    frames(&mut game_off, 30);
    // Immune to being poisoned, as the stat block says.
    game_off.console_command(r#"apply_condition("player", "poisoned", 60)"#);
    frames(&mut game_off, 3);
    assert!(!said(&game_off.status(), "effects=").contains("poisoned"), "{}", game_off.status());

    // A level-up: the wizard's d6 average, CON and the dwarf's Dwarven Toughness (+1) added to the set 30 (an ordinary hero from now on).
    game_off.console_command("xp 1800");
    frames(&mut game_off, 3);
    let status = game_off.status();
    eprintln!("[hero] level 4: {} {}", said(&status, "class="), sheet(&status, "hp:"));
    assert_eq!(said(&status, "class="), "class=wizard/evocation:4", "{status}");
    assert_eq!(sheet(&status, "hp:"), "hp:37/37", "{status}");

    // Saved and loaded: the hit points stay.
    game_off.save_game("hero").expect("saved");
    game_off.load_game("hero").expect("loaded");
    frames(&mut game_off, 30);
    assert_eq!(sheet(&game_off.status(), "hp:"), "hp:37/37", "{}", game_off.status());
    // A save from before (without the hero's own numbers) still loads: the rules' hit points.
    let saves = tmp.join("proj/saves");
    let text = std::fs::read_to_string(saves.join("hero.ron")).unwrap();
    assert!(text.contains("\n        own: ("), "the save keeps the hero's own numbers");
    let start = text.find("        own: (").unwrap();
    let end = start + text[start..].find("\n        ),\n").unwrap() + "\n        ),\n".len();
    let old = format!("{}{}", &text[..start], &text[end..]);
    WorldState::from_ron(&old).expect("a save without the hero's own numbers reads");
    std::fs::write(saves.join("old.ron"), old).unwrap();
    game_off.load_game("old").expect("the old save loads");
    frames(&mut game_off, 30);
    // (Its current hit points are the save's own.)
    assert!(sheet(&game_off.status(), "hp:").ends_with("/30"), "the rules' 26 and the dwarf's +4 without the set offset: {}", game_off.status());
    drop(game_off);

    // The creator on: the creator decides; the definition's class, level and stat block are left alone.
    let game_on = game(&tmp.join("proj"), true);
    let status = game_on.status();
    eprintln!("[hero] creator on: {} {} {}", said(&status, "class="), said(&status, "abilities="), said(&status, "hp="));
    assert_eq!(said(&status, "class="), "class=-", "{status}");
    assert_ne!(said(&status, "abilities="), "abilities=STR8,DEX14,CON14,INT16,WIS12,CHA10", "{status}");
    assert!(!status.contains("\"fire-bolt\""), "{status}");
    assert_ne!(sheet(&status, "speed:"), "speed:35", "{status}");
}
