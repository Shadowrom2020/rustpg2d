//! Classes by the SRD 5.2.1: a cleric of level 3 prepares the number of spells its class table
//! says, its domain spells always prepared on top; changing a prepared spell spends one of the
//! changes a long rest gives; Channel Divinity comes back one use a short rest; a bard changes one
//! prepared spell only when it gains a level.

use std::collections::BTreeMap;
use std::path::Path;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{copy, until, Scratch};

fn said(status: &str, key: &str) -> String {
    status.split_whitespace().find(|w| w.starts_with(key)).unwrap_or_default().to_string()
}

/// `prepared=[…]` of the status (a list with spaces).
fn prepared(status: &str) -> Vec<String> {
    let Some(at) = status.find("prepared=[") else { return Vec::new() };
    let rest = &status[at + "prepared=[".len()..];
    rest[..rest.find(']').unwrap_or(0)].split(", ").map(|s| s.trim_matches('"').to_string()).filter(|s| !s.is_empty()).collect()
}

/// A long rest (a night's sleep fades the screen) until `swaps=` says `want`.
fn long_rest(game: &mut Game, want: &str) {
    let before = said(&game.status(), "clock=");
    game.console_command("long_rest()");
    // (The clock moves on by the night once the sleep is over.)
    let done = until(game, 600, |g| { let s = g.status(); said(&s, "clock=") != before && said(&s, "swaps=") == want && !g.fading() });
    assert!(done, "after a long rest: {}", game.status());
}

/// A short rest: its window opens, Escape ends it (an hour passes).
fn short_rest(game: &mut Game) {
    game.console_command("short_rest()");
    frames(game, 3);
    assert!(said(&game.status(), "rest=").starts_with("rest=short"), "{}", game.status());
    let key = key_from_name("escape").expect("the escape key");
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
    assert!(said(&game.status(), "rest=").starts_with("rest=closed"), "{}", game.status());
}

/// The level-up windows waiting, each with its first options.
fn close_levelups(game: &mut Game) {
    for _ in 0..20 {
        if said(&game.status(), "levelup=") == "levelup=-" {
            return;
        }
        let out = game.levelup_command("");
        eprintln!("[classes] level-up: {out}");
        frames(game, 3);
    }
    panic!("the level-up windows stay open: {}", said(&game.status(), "levelup="));
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
}

#[test]
fn prepared_spells_follow_the_class_table() {
    if !crate::common::start("classes::prepared_spells_follow_the_class_table", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("classes");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    let mut picks = BTreeMap::new();
    picks.insert("divine-order".to_string(), vec!["divine-order-protector".to_string()]);
    hero.class = Some(HeroClass { class: "cleric".into(), subclass: "life".into(), picks, ..Default::default() });
    hero.level = 3;
    hero.stats = Some(StatBlock { abilities: Abilities([10, 12, 14, 8, 16, 13]), hp: 24, ac: 10, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    // (Level 1's cantrips were not chosen in the definition: the first ones. The window asks for
    // nothing else: the definition's Divine Order stays Protector.)
    close_levelups(&mut game);
    let picks = game.world.hero.class.as_ref().expect("the hero's class").picks.clone();
    assert_eq!(picks.get("divine-order").cloned(), Some(vec!["divine-order-protector".to_string()]), "the definition's pick kept: {picks:?}");
    let status = game.status();
    // The cleric's table: 6 prepared spells at level 3; a new hero chooses them freely.
    assert_eq!((said(&status, "prepare_max="), said(&status, "swaps=")), ("prepare_max=6".into(), "swaps=99".into()), "{status}");
    let list = prepared(&status);
    // Life Domain: Aid, Bless, Cure Wounds, Lesser Restoration on top of the six.
    for always in ["aid", "bless", "cure-wounds", "lesser-restoration"] {
        assert!(list.iter().any(|s| s == always), "{always} in {list:?}");
    }
    assert_eq!(game.prepare_command("unprepare", "bless"), "This spell is always prepared");
    // (The Spells tab offers no button for it, only for the chosen ones.)
    assert_eq!(game.spell_prepare_button("bless"), None);
    let chosen = list.iter().find(|s| !["aid", "bless", "cure-wounds", "lesser-restoration"].contains(&s.as_str())).expect("a chosen spell").clone();
    assert_eq!(game.spell_prepare_button(&chosen), Some("Unprepare (P)"));
    // (The list is full: nothing more can be prepared before one is taken off.)
    let other = ["shield-of-faith", "guiding-bolt", "command", "sanctuary", "healing-word", "inflict-wounds", "detect-magic"].into_iter().find(|s| !list.iter().any(|x| x == s)).expect("a spell not prepared");
    assert_eq!(game.prepare_command("prepare", other), "No more spells can be prepared");
    assert_eq!(game.prepare_command("unprepare", &chosen), "ok");
    assert_eq!(game.prepare_command("prepare", other), "ok");
    let status = game.status();
    assert_eq!(said(&status, "swaps="), "swaps=98", "{status}");
    assert!(prepared(&status).iter().any(|s| s == other) && !prepared(&status).contains(&chosen), "{status}");
    // A script fills the list as the hero may: no spell past the count, the always prepared ones not counted.
    let scripted = |g: &mut Game, spell: &str| {
        g.console_command(&format!(r#"set_var("t_done", if prepare_spell("{spell}") {{ 1 }} else {{ 0 }})"#));
        frames(g, 2);
        g.world.var("t_done") == 1
    };
    assert!(!scripted(&mut game, &chosen), "the list is full");
    assert_eq!(game.prepare_command("unprepare", other), "ok");
    assert!(scripted(&mut game, &chosen) && prepared(&game.status()).contains(&chosen), "one place is free: {}", game.status());
    assert_eq!(game.prepare_command("unprepare", &chosen), "ok");
    assert_eq!(game.prepare_command("prepare", other), "ok");

    // No changes left: taking one off waits for a long rest, which gives them all back.
    game.world.hero.prepare_swaps = 0;
    assert_eq!(game.prepare_command("unprepare", other), "You can change your prepared spells after a long rest");
    long_rest(&mut game, "swaps=99");

    // Channel Divinity (2 at level 3): one use back after a short rest, all after a long one.
    game.world.hero.spent.insert("channel-divinity".into(), 2);
    frames(&mut game, 2);
    assert!(game.status().contains("player:channel-divinity:0/2"), "{}", game.status());
    // (The hour passes for what lasts too: a spell of a minute and its concentration are over, two hours are one.)
    game.console_command(r#"cast_spell("bless", "player", true); apply_condition("player", "poisoned", 7200)"#);
    assert!(until(&mut game, 100, |g| said(&g.status(), "concentration=") != "concentration=-"), "{}", game.status());
    let left = |g: &Game| g.world.hero.effects.iter().filter_map(|a| a.remaining).fold(0.0, f32::max);
    assert!(left(&game) > 7000.0 && game.world.hero.effects.iter().any(|a| a.buff.is_some()), "{:?}", game.world.hero.effects);
    short_rest(&mut game);
    assert_eq!(said(&game.status(), "concentration="), "concentration=-", "{}", game.status());
    assert!((3000.0..3600.0).contains(&left(&game)) && game.world.hero.effects.iter().all(|a| a.buff.is_none()), "{:?}", game.world.hero.effects);
    assert!(game.status().contains("player:channel-divinity:1/2"), "{}", game.status());
    short_rest(&mut game);
    assert!(game.status().contains("player:channel-divinity:2/2"), "{}", game.status());

    // A bard changes one prepared spell when it gains a level, none after a long rest.
    game.console_command(r#"set_class("player", "bard")"#);
    frames(&mut game, 3);
    close_levelups(&mut game);
    let status = game.status();
    assert_eq!(said(&status, "swaps="), "swaps=99", "{status}");
    game.world.hero.prepare_swaps = 0;
    long_rest(&mut game, "swaps=0");
    let status = game.status();
    let one = prepared(&status).first().cloned().expect("a bard's prepared spell");
    assert_eq!(game.prepare_command("unprepare", &one), "You can change a prepared spell when you gain a level");
    game.console_command("xp 2700");
    frames(&mut game, 5);
    close_levelups(&mut game);
    let status = game.status();
    assert_eq!(said(&status, "swaps="), "swaps=1", "{status}");
    assert_eq!(game.prepare_command("unprepare", &one), "ok");
    assert_eq!(said(&game.status(), "swaps="), "swaps=0");
}

#[test]
fn features_the_game_does_not_play_out_say_so() {
    if !crate::common::start("classes::features_the_game_does_not_play_out_say_so", 640, 360, 1.0 / 20.0) {
        return;
    }
    const NOTE: &str = "Not played out by the game: for the story only.";
    let tmp = Scratch::new("classes-story");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "rogue".into(), subclass: "thief".into(), ..Default::default() });
    hero.level = 2;
    hero.stats = Some(StatBlock { abilities: Abilities([10, 16, 14, 12, 12, 10]), hp: 17, ac: 13, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    close_levelups(&mut game);
    // The sheet: Thieves' Cant is told only, Sneak Attack and Cunning Action are played out.
    let cant = game.sheet_feature_text("Thieves' Cant").expect("Thieves' Cant on the sheet");
    assert!(cant.starts_with(&format!("{NOTE}\nYou know Thieves' Cant")), "{cant}");
    for played in ["Sneak Attack", "Cunning Action"] {
        let text = game.sheet_feature_text(played).unwrap_or_else(|| panic!("{played} on the sheet: {:?}", game.sheet_feature_names()));
        assert!(!text.contains(NOTE), "{text}");
    }
    // Level 3's window has nothing to say: Steady Aim and the Thief's features are played out (0.45); level 17's names what isn't.
    assert_eq!(game.levelup_story_line(), None, "no window is open");
    game.console_command("xp 900");
    assert!(until(&mut game, 60, |g| said(&g.status(), "levelup=").ends_with("(open)")), "{}", game.status());
    assert_eq!(game.levelup_story_line(), None);
    close_levelups(&mut game);
    for played in ["Steady Aim", "Fast Hands", "Second-Story Work"] {
        assert!(!game.sheet_feature_text(played).unwrap_or_else(|| panic!("{played} on the sheet")).contains(NOTE), "{played}");
    }
    // Level 5's: Cunning Strike.
    game.console_command("xp 5600");
    let mut lines = Vec::new();
    for _ in 0..200 {
        lines.extend(game.levelup_story_line());
        if said(&game.status(), "levelup=") == "-" && !lines.is_empty() {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    assert!(lines.iter().any(|l| l == "Not played out by the game, for the story only: Cunning Strike"), "{lines:?}");
}
