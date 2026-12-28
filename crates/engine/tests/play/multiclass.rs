//! Multiclassing by the SRD 5.2.1: a fighter with INT 13 takes its second level as a wizard (its
//! hit points by the wizard's d6, its hit dice apart, the wizard's level 1 spells), refused a
//! third class while an own class's prerequisite isn't met; the spell slots of several casting
//! classes by the Multiclass Spellcaster table (cleric 3 / wizard 2, paladin 3 / sorcerer 2), Pact
//! Magic's apart (wizard 2 / warlock 2) and a spell cast with the slot of the other class.

use std::path::Path;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, Ability, StatBlock};

use crate::common::{copy, Scratch};

fn said<'a>(status: &'a str, key: &str) -> &'a str {
    status.split_whitespace().find(|w| w.starts_with(key)).unwrap_or_default()
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
}

/// The hero's classes set by hand: the first at the rest of `level`, the others at theirs.
fn classes(game: &mut Game, first: &str, more: &[(&str, u32)], level: u32) {
    game.world.hero.class = Some(HeroClass { class: first.into(), ..Default::default() });
    game.world.hero.more_classes = more.iter().map(|(c, l)| HeroClass { class: c.to_string(), level: *l, ..Default::default() }).collect();
    game.world.hero.level = level;
    game.world.hero.slots_spent = [0; 9];
    game.world.hero.pact_spent = 0;
    frames(game, 2);
}

#[test]
fn a_fighter_takes_wizard_levels() {
    if !crate::common::start("multiclass::a_fighter_takes_wizard_levels", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("multiclass");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    project.config.progression.hit_points = rustpg_engine::progression::HitPoints::Average;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    hero.level = 1;
    // (STR 15, CON 14: +2; INT 13 lets the fighter take wizard levels, WIS 10 no cleric ones.)
    hero.stats = Some(StatBlock { abilities: Abilities([15, 12, 14, 13, 10, 8]), hp: 12, ac: 10, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    while said(&game.status(), "levelup=") != "levelup=-" {
        eprintln!("[multiclass] level 1: {}", game.levelup_command(""));
        frames(&mut game, 3);
    }
    let status = game.status();
    assert_eq!(said(&status, "class="), "class=fighter:1", "{status}");

    // Level 2 as a wizard: its d6 (average 4 + CON), the hit dice apart, its cantrips and spellbook.
    game.console_command("xp 300");
    frames(&mut game, 3);
    let out = game.levelup_command("class wizard");
    eprintln!("[multiclass] level 2: {out}");
    assert!(!out.contains("not offered"), "{out}");
    frames(&mut game, 3);
    let status = game.status();
    assert_eq!(said(&status, "class="), "class=fighter:1+wizard:1", "{status}");
    assert_eq!(said(&status, "prof="), "prof=+2", "{status}");
    assert_eq!(said(&status, "hit_dice="), "hit_dice=2/2:d10:1/1,d6:1/1", "{status}");
    assert!(said(&status, "sheet=").contains("|hp:18/18|"), "fighter 10 + 2, wizard 4 + 2: {status}");
    assert!(said(&status, "slots=") == "slots=1:2/2", "a wizard's level 1 table: {status}");
    assert!(game.world.hero.spells.len() >= 6 + 3, "cantrips and a spellbook: {:?}", game.world.hero.spells);
    // (The wizard prepares from its spellbook, by its own table.)
    assert!(said(&status, "prepare_max=") != "prepare_max=0", "{status}");

    // Level 3: the level goes to the wizard first now; a cleric is refused (WIS 10).
    game.console_command("xp 900");
    frames(&mut game, 3);
    let out = game.levelup_command("class cleric");
    eprintln!("[multiclass] level 3: {out}");
    assert!(out.contains("not offered: cleric"), "{out}");
    frames(&mut game, 3);
    assert_eq!(said(&game.status(), "class="), "class=fighter:1+wizard:2", "{}", game.status());

    // Below 13 in an own class's primary ability (INT 12): only the classes it has.
    game.world.base_abilities_mut().set(Ability::Int, 12);
    game.world.base_abilities_mut().set(Ability::Wis, 13);
    game.console_command("xp 2700");
    frames(&mut game, 3);
    let out = game.levelup_command("class cleric");
    eprintln!("[multiclass] level 4: {out}");
    assert!(out.contains("not offered: cleric"), "{out}");
    frames(&mut game, 3);
    let status = game.status();
    // (Wizard 3: its subclass, the first one.)
    assert_eq!(said(&status, "class="), "class=fighter:1+wizard/evocation:3", "{status}");
    // With it met again (INT 13): a cleric level is allowed.
    game.world.base_abilities_mut().set(Ability::Int, 13);
    game.console_command("xp 6500");
    frames(&mut game, 3);
    let out = game.levelup_command("class cleric");
    eprintln!("[multiclass] level 5: {out}");
    assert!(!out.contains("not offered"), "{out}");
    frames(&mut game, 3);
    while said(&game.status(), "levelup=") != "levelup=-" {
        game.levelup_command("");
        frames(&mut game, 3);
    }
    let status = game.status();
    assert!(said(&status, "class=").ends_with("+cleric:1"), "{status}");
    assert_eq!(said(&status, "prof="), "prof=+3", "{status}");

    // The Multiclass Spellcaster table: cleric 3 / wizard 2 = level 5.
    classes(&mut game, "cleric", &[("wizard", 2)], 5);
    assert_eq!(said(&game.status(), "slots="), "slots=1:4/4,2:3/3,3:2/2", "{}", game.status());
    // Paladin 3 (half, rounded up: 2) / sorcerer 2 = level 4.
    classes(&mut game, "paladin", &[("sorcerer", 2)], 5);
    assert_eq!(said(&game.status(), "slots="), "slots=1:4/4,2:3/3", "{}", game.status());
    // Wizard 2 / warlock 2: the wizard's own 3, Pact Magic's 2 of level 1 apart.
    classes(&mut game, "wizard", &[("warlock", 2)], 4);
    let status = game.status();
    assert_eq!((said(&status, "slots="), said(&status, "pact=")), ("slots=1:5/5", "pact=1:2/2"), "{status}");
    // A wizard spell cast with a slot: the Pact Magic slot goes first (back after a short rest).
    // (False Life: on the caster, no foe needed.)
    game.world.hero.prepared = vec!["false-life".into()];
    game.world.give_item("component-pouch", 1);
    assert!(prepared_spells(&game).iter().any(|s| s == "false-life"), "{}", game.status());
    assert_eq!(game.cast_out_of_fight("false-life", Some(1), false), Ok(()));
    let status = game.status();
    assert_eq!((said(&status, "slots="), said(&status, "pact=")), ("slots=1:4/5", "pact=1:1/2"), "{status}");
}

/// The spells of the status's `prepared=[…]`.
fn prepared_spells(game: &Game) -> Vec<String> {
    let status = game.status();
    let Some(at) = status.find("prepared=[") else { return Vec::new() };
    let rest = &status[at + "prepared=[".len()..];
    rest[..rest.find(']').unwrap_or(0)].split(", ").map(|s| s.trim_matches('"').to_string()).filter(|s| !s.is_empty()).collect()
}
