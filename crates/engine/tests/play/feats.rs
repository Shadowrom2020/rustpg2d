//! Feats (SRD 5.2.1) taken where a class offers them: a fighter defined with the Defense fighting
//! style feat, its Ability Score Improvement at level 4 (a feat it doesn't qualify for refused, the
//! points placed by the feat's rows) and Grappler at level 6; a feat given outright once.

use std::collections::BTreeMap;
use std::path::Path;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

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

#[test]
fn feats_are_taken_at_level_ups_and_given() {
    if !crate::common::start("feats::feats_are_taken_at_level_ups_and_given", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("feats");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    let mut picks = BTreeMap::new();
    picks.insert("fighter-fighting-style".to_string(), vec!["feat:defense".to_string()]);
    hero.class = Some(HeroClass { class: "fighter".into(), subclass: "champion".into(), picks, ..Default::default() });
    hero.level = 3;
    hero.stats = Some(StatBlock { abilities: Abilities([15, 13, 14, 8, 12, 10]), hp: 28, ac: 10, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    let status = game.status();
    assert_eq!(said(&status, "feats="), "feats=defense", "{status}");
    // (The Fighting Style feat is on the character sheet's list, as the background's feat.)
    let names = game.sheet_feature_names();
    assert!(names.iter().any(|n| n == "Defense"), "{names:?}");

    // Level 4: Ability Score Improvement. An epic boon is not offered (level 19); the feat of that
    // name is, with a row a point.
    game.console_command("xp 2700");
    frames(&mut game, 3);
    let out = game.levelup_command("fighter-ability-score-improvement-1 feat:boon-of-fate");
    eprintln!("[feats] level 4: {out}");
    assert!(out.contains("not offered: feat:boon-of-fate"), "{out}");
    assert!(out.contains(r#"["feat:ability-score-improvement", "ability:str", "ability:dex"]"#), "{out}");
    frames(&mut game, 3);
    let status = game.status();
    assert_eq!(said(&status, "abilities="), "abilities=STR16,DEX14,CON14,INT8,WIS12,CHA10", "{status}");
    assert_eq!(said(&status, "feats="), "feats=ability-score-improvement,defense", "{status}");

    // Level 6: Grappler (Strength or Dexterity 13+), its point on Dexterity.
    game.console_command("xp 14000");
    frames(&mut game, 3);
    // (Level 5 brings features without a choice: its window is closed first.)
    if said(&game.status(), "levelup=").starts_with("levelup=player:5") {
        let five = game.levelup_command("");
        eprintln!("[feats] level 5: {five}");
    }
    let out = game.levelup_command("fighter-ability-score-improvement-2 feat:grappler,ability:dex");
    eprintln!("[feats] level 6: {out}");
    assert!(out.contains(r#"["feat:grappler", "ability:dex"]"#), "{out}");
    frames(&mut game, 3);
    let status = game.status();
    assert_eq!(said(&status, "abilities="), "abilities=STR16,DEX15,CON14,INT8,WIS12,CHA10", "{status}");
    assert_eq!(said(&status, "feats="), "feats=ability-score-improvement,grappler,defense", "{status}");

    // Given outright, once: Alert is no repeatable feat.
    game.console_command(r#"give_feat("alert")"#);
    frames(&mut game, 3);
    let init = |s: &str| s.split('|').find_map(|p| p.strip_prefix("init:")).map(str::to_string).unwrap_or_default();
    let before = init(said(&status, "sheet="));
    game.console_command(r#"give_feat("alert")"#);
    frames(&mut game, 3);
    let status = game.status();
    assert_eq!(said(&status, "feats="), "feats=ability-score-improvement,grappler,defense,alert", "{status}");
    // Alert: the sheet's initiative counts the proficiency bonus (+3 at level 6) as the fight's roll does.
    assert_eq!((before.as_str(), init(said(&status, "sheet=")).as_str()), ("+2", "+5"), "{status}");
}
