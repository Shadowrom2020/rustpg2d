//! The Equip action and `equip(target, item, slot)` put an item into the slot asked for: a light
//! melee weapon into the left hand (fighting with two weapons); a slot that doesn't take the
//! item puts nothing on.

use std::path::Path;

use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{copy, Scratch};

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
}

/// What the hero holds: (right hand, left hand) from `status`'s `equip=` (the slots in
/// `EquipSlot::ALL`'s order: clothing, head, body, weapon, left hand, …).
fn hands(game: &Game) -> (String, String) {
    let s = game.status();
    let k = s.find(" equip=[").expect("equip=");
    let rest = &s[k + " equip=[".len()..];
    let slots: Vec<String> = rest[..rest.find(']').unwrap()].split(", ").map(|x| x.trim_matches('"').to_string()).collect();
    (slots[3].clone(), slots[4].clone())
}

#[test]
fn equip_puts_a_light_weapon_into_the_left_hand() {
    if !crate::common::start("equip_slot::equip_puts_a_light_weapon_into_the_left_hand", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("equip-slot");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The developer console runs script lines; the house starts no story.)
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    let run = |game: &mut Game, line: &str| {
        game.console_command(line);
        frames(game, 3);
        hands(game)
    };
    let held = |r: &str, l: &str| (r.to_string(), l.to_string());
    assert_eq!(run(&mut game, r#"equip("player", "sword")"#).0, "sword");
    // A dagger into the left hand: the sword stays in the right.
    let both = run(&mut game, r#"equip("player", "dagger", "offhand")"#);
    eprintln!("[equip] {both:?}");
    assert_eq!(both, held("sword", "dagger"));
    // A greataxe isn't for the left hand: nothing changes.
    assert_eq!(run(&mut game, r#"equip("player", "greataxe", "offhand")"#), both, "the greataxe isn't put into the left hand");
    // Into its own slot it needs both hands: the dagger goes back into the bag.
    let axe = run(&mut game, r#"equip("player", "greataxe")"#);
    eprintln!("[equip] {axe:?}");
    assert_eq!(axe, held("greataxe", "-"));
    assert!(game.status().contains("\"dagger\""), "the dagger is in the bag");
}
