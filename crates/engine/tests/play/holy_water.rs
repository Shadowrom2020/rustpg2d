//! Holy water (`Weapon::harms`): thrown like the acid vial and alchemist's fire (`burning_things.rs`), it harms only Fiends and
//! Undead: 2d8 radiant, half on a Dexterity save; any other creature and any object takes nothing, the flask is gone all the same.
//! It stays the costly component of *Protection from Evil and Good*, from the bag or out of the hand.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::Map;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::Abilities;

use crate::burning_things::{gob, held_item, in_hand, left, on_fire, room, things};
use crate::common::{frames, until, Scratch};
use crate::curses_and_ways::lines;
use crate::enemies_and_slots::cast;
use crate::failed_saves::{log, stats};
use crate::spell_pieces::next_turn;
use crate::testroom::{self, press, put, run};

const FLASK: &str = "holy-water-flask";

fn start(name: &str) -> bool {
    crate::common::start(&format!("holy_water::{name}"), 640, 360, 1.0 / 20.0)
}

/// The hero throws a flask at the goblin: what it lost, and the log's last line.
fn throw(g: &mut Game) -> (i32, String) {
    in_hand(g, FLASK);
    let before = gob(g);
    assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
    frames(g, 3);
    assert_eq!(held_item(g), "", "it shatters, hit or miss");
    (before - gob(g), g.turn_command("log 1"))
}

#[test]
fn it_harms_the_undead_and_fiends_and_a_save_halves_it() {
    if !start("it_harms_the_undead_and_fiends_and_a_save_halves_it") {
        return;
    }
    for kind in ["Undead", "fiend (demon)"] {
        // Failed and passed: how much each did, 2d8 or half of it (twice the dice on a critical hit).
        let mut done: [Vec<i32>; 2] = Default::default();
        for dex in [1, 30] {
            let tmp = Scratch::new("holy_harms");
            let mut game = room(&tmp, "fighter", 5, &[], &[], |p| stats(p, "goblin", |s| (s.creature_type, s.abilities, s.hp) = (kind.into(), Abilities([1, dex, 1, 1, 1, 1]), 900)));
            let g = &mut game;
            for _ in 0..12 {
                let (dealt, line) = throw(g);
                // (The save is the log's last line; none = a miss.)
                if !line.contains("DEX") {
                    assert_eq!(dealt, 0, "a miss: {}", log(g));
                } else {
                    assert!(line.contains("/12"), "8 + 1 + 3: {line}");
                    let saved = line.contains("saved");
                    assert!(if saved { (1..=16).contains(&dealt) } else { (2..=32).contains(&dealt) }, "{dealt} {line}");
                    done[saved as usize].push(dealt);
                }
                next_turn(g);
            }
            assert!(lines(g, &["no effect"]).is_empty(), "{}", log(g));
        }
        let mean = |v: &[i32]| v.iter().sum::<i32>() as f32 / v.len() as f32;
        assert!(done.iter().all(|v| v.len() >= 5), "{kind} {done:?}");
        // (9 and 4 or so: the dice alone, no Strength of +3 on them.)
        assert!(mean(&done[0]) > 1.4 * mean(&done[1]) && done[0].iter().any(|d| *d < 9), "{kind} {done:?}");
    }
}

#[test]
fn it_does_nothing_to_anyone_else_or_to_things() {
    if !start("it_does_nothing_to_anyone_else_or_to_things") {
        return;
    }
    let tmp = Scratch::new("holy_nothing");
    let props = [("wood_t", "box", 5, 4), ("stone_t", "urn", 3, 3)];
    let mut game = room(&tmp, "fighter", 5, &[], &props, |p| stats(p, "goblin", |s| s.creature_type = "humanoid".into()));
    let g = &mut game;
    let mut hits = 0;
    for _ in 0..5 {
        let (dealt, line) = throw(g);
        assert_eq!(dealt, 0, "{}", log(g));
        // (A one misses.)
        assert!(line.contains("no effect") || g.turn_command("log 2").contains("miss"), "{}", log(g));
        assert!(!g.turn_command("log 3").contains("DEX"), "no saving throw: {}", log(g));
        hits += line.contains("no effect") as i32;
        next_turn(g);
    }
    assert!(hits >= 3, "{}", log(g));
    for (name, at) in [("box", "5 4"), ("urn", "3 3")] {
        let mut hits = 0;
        for _ in 0..3 {
            in_hand(g, FLASK);
            assert_eq!(g.turn_command(&format!("attack {at}")), "ok", "{}", log(g));
            frames(g, 3);
            assert_eq!(held_item(g), "");
            let last = g.turn_command("log 2");
            assert!(last.contains("no effect") || last.contains("miss"), "{}", log(g));
            hits += last.contains("no effect") as i32;
            next_turn(g);
        }
        assert!(left(g, name, 40) == 40 && !on_fire(g, name), "{} {}", left(g, name, 40), log(g));
        assert!(hits > 0, "{}", log(g));
    }
}

#[test]
fn a_miss_does_nothing() {
    if !start("a_miss_does_nothing") {
        return;
    }
    let tmp = Scratch::new("holy_miss");
    let mut game = room(&tmp, "fighter", 5, &[], &[], |p| stats(p, "goblin", |s| (s.creature_type, s.ac) = ("undead".into(), 60)));
    let g = &mut game;
    let (dealt, _) = throw(g);
    assert!(!lines(g, &["miss"]).is_empty() && lines(g, &["DEX"]).is_empty() && lines(g, &["no effect"]).is_empty(), "{}", log(g));
    assert_eq!(dealt, 0);
}

#[test]
fn outside_a_fight_it_shatters_on_a_thing_for_nothing() {
    if !start("outside_a_fight_it_shatters_on_a_thing_for_nothing") {
        return;
    }
    let tmp = Scratch::new("holy_calm");
    let map = |m: &mut Map| {
        put(m, EntityKind::Prop, "wood_t", "box", 7, 6);
    };
    let mut game = testroom::open(&tmp, "holyroom", 26, (4, 6), map, things);
    let g = &mut game;
    run(g, r#"face("player", "right")"#, 3);
    for _ in 0..3 {
        in_hand(g, FLASK);
        press(g, KeyCode::X);
        frames(g, 30);
        assert_eq!(held_item(g), "", "thrown");
    }
    assert!(left(g, "box", 40) == 40 && !on_fire(g, "box"), "{}", g.status());
}

#[test]
fn a_spell_still_uses_a_flask_up() {
    if !start("a_spell_still_uses_a_flask_up") {
        return;
    }
    let spell = "protection-from-evil-and-good";
    let tmp = Scratch::new("holy_spell");
    let mut game = room(&tmp, "cleric", 5, &[spell], &[], |_| {});
    let g = &mut game;
    let line = format!("{spell} player slot 1");
    assert_ne!(g.turn_command(&format!("cast {line}")), "ok", "none at hand");
    // From the bag, one of two.
    g.console_command(&format!(r#"give_item("{FLASK}", 2)"#));
    frames(g, 3);
    cast(g, &line);
    assert_eq!(g.world.item_count(FLASK), 1, "{}", log(g));
    next_turn(g);
    // The last one, ready to throw in the hand.
    g.console_command(&format!(r#"equip("player", "{FLASK}")"#));
    frames(g, 3);
    assert_eq!(held_item(g), FLASK);
    cast(g, &line);
    assert_eq!((g.world.item_count(FLASK), held_item(g).as_str()), (0, ""), "{}", log(g));
    next_turn(g);
    assert_ne!(g.turn_command(&format!("cast {line}")), "ok", "none left");
}

/// A costly component is taken from the bag and out of the hands, never from what the caster wears.
#[test]
fn a_spell_leaves_what_its_caster_wears() {
    if !start("a_spell_leaves_what_its_caster_wears") {
        return;
    }
    let spell = "protection-from-evil-and-good";
    let tmp = Scratch::new("holy_worn");
    let mut game = room(&tmp, "cleric", 5, &[spell], &[], |p| {
        p.db.spells.iter_mut().find(|s| s.id == spell).unwrap().costly.as_mut().unwrap().item = "leather_cap".into();
    });
    let g = &mut game;
    let worn = |g: &Game| g.world.hero.equipment.head.as_ref().map_or(String::new(), |s| s.item.clone());
    let in_bag = |g: &Game| g.world.hero.inventory.count("leather_cap");
    g.world.hero.equipment.head = Some(rustpg_engine::inventory::ItemStack::new("leather_cap", 1));
    assert_eq!((worn(g).as_str(), in_bag(g)), ("leather_cap", 0), "worn, none in the bag");
    let line = format!("{spell} player slot 1");
    assert_ne!(g.turn_command(&format!("cast {line}")), "ok", "the cap on the head is no component at hand");
    assert_eq!(worn(g), "leather_cap");
    // A second one in the bag is used up, the worn one stays.
    g.console_command(r#"give_item("leather_cap", 1)"#);
    frames(g, 3);
    assert_eq!(in_bag(g), 1);
    cast(g, &line);
    assert_eq!((worn(g).as_str(), in_bag(g)), ("leather_cap", 0), "{}", log(g));
}

#[test]
fn the_computer_throws_it_only_at_whom_it_harms() {
    if !start("the_computer_throws_it_only_at_whom_it_harms") {
        return;
    }
    for (kind, thrown) in [("humanoid", false), ("undead", true)] {
        let tmp = Scratch::new("holy_ai");
        let mut game = room(&tmp, "fighter", 1, &[], &[], |p| {
            stats(p, "goblin", |s| s.creature_type = kind.into());
            stats(p, "giant-rat", |s| s.creature_type = "beast".into());
        });
        let g = &mut game;
        // (They are kept where they are: with a foe at its heels one who only throws disengages, turn after turn.)
        for foe in ["Gob", "RatA", "RatB"] {
            g.console_command(&format!(r#"apply_condition("{foe}", "restrained", 6000)"#));
        }
        in_hand(g, FLASK);
        g.turn_command("ai player on");
        until(g, 400, |g| held_item(g).is_empty());
        let threw = held_item(g).is_empty();
        assert_eq!(threw, thrown, "{kind}: {}", log(g));
        // Living foes only: it fights with bare hands and keeps the flask.
        if !thrown {
            assert_eq!(held_item(g), FLASK);
            assert!(!lines(g, &["(Unarmed strike)"]).is_empty(), "{}", log(g));
        }
    }
}
