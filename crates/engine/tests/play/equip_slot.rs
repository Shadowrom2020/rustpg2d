//! The Equip action and `equip(target, item, slot)` put an item into the slot asked for: a light
//! melee weapon into the left hand (fighting with two weapons); a slot that doesn't take the
//! item puts nothing on.

use std::path::Path;

use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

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

/// An item's description wraps over the lines the details panel has (the character window cut it
/// to one line before): all of it when it fits, a size smaller when that makes it fit, else the
/// last line shown ends in "..." (`text::wrap_to_fit`, what `draw_item_detail` draws).
#[test]
fn item_descriptions_wrap_over_the_lines_there_are() {
    use rustpg_engine::runtime::text::{measure_plain, wrap, wrap_to_fit};
    if !crate::common::start("equip_slot::item_descriptions_wrap_over_the_lines_there_are", 640, 360, 1.0 / 20.0) {
        return;
    }
    let long = "Oil usually comes in a clay flask that holds 1 pint. As an action, you can splash the oil in this flask onto a creature within 5 feet of you or throw it up to 20 feet, shattering it on impact. Make a ranged attack against a target creature or object, treating the oil as an improvised weapon.";
    let width = 400.0;
    assert!(measure_plain(long, 18.0).width > 3.0 * width, "the text is longer than three lines");
    // Room for three more lines: up to four shown, none wider than the panel, cut when more are left.
    let (size, lines) = wrap_to_fit(long, 18.0, width, 3.0 * 18.0);
    assert!((2..=4).contains(&lines.len()) && (14.0..=18.0).contains(&size), "{size}: {lines:?}");
    for l in &lines {
        assert!(measure_plain(l, size).width <= width + 0.5, "{l} is wider than the panel");
    }
    if wrap(long, size, width).len() > lines.len() {
        assert!(lines.last().unwrap().ends_with("..."), "cut: {lines:?}");
    }
    // Room for a single line: one line, cut.
    let (_, lines) = wrap_to_fit(long, 18.0, width, 0.0);
    assert!(lines.len() == 1 && lines[0].ends_with("..."), "{lines:?}");
    // Plenty of room: all of it at the normal size.
    let (size, lines) = wrap_to_fit(long, 18.0, width, 20.0 * 18.0);
    assert_eq!(size, 18.0);
    assert_eq!(lines, wrap(long, 18.0, width));
    assert!(lines.len() >= 4 && !lines.last().unwrap().ends_with("..."), "{lines:?}");
}
