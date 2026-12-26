//! What a creature's stat block does besides hitting (SRD 5.2.1; the blocks and spells are the starter library's own): a roper's
//! Tentacles and its Reel, copper and gold dragons' second breaths, a clay golem's Hasten, a vampire's Beguile once a round, a
//! tarrasque's Claw and Tail; and what goes on or ends with a spell: concentration when nobody is held any more, saves and charms
//! when temporary hit points take the damage, more targets from a higher slot in a fight and outside of one.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::statblock::spend_multi;
use rustpg_engine::srd::{Abilities, MultiUse, StatBlock};

use crate::bites::hurt_gob;
use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, goblin_with, hero, log, stats, two_dice};
use crate::follow_ups::library;
use crate::multiattack::{as_whole, its_turn, library_spells, uses};
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_prep, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("monster_tricks::{name}"), 640, 360, 1.0 / 20.0)
}

fn concentration(g: &Game) -> String {
    field(g, "concentration").split(':').next().unwrap_or_default().to_string()
}

/// The goblin and the rats are humanoids that save with +2 and hit nobody; the library's spells.
pub(crate) fn held(p: &mut Project) {
    library_spells(p);
    alone(p);
    for id in ["goblin", "giant-rat"] {
        stats(p, id, |s| {
            (s.creature_type, s.abilities, s.initiative, s.speed_ft) = ("humanoid".into(), Abilities([10, 10, 10, 10, 14, 10]), Some(-60), 0);
            s.attacks.iter_mut().for_each(|a| a.bonus = -90);
        });
    }
}

#[test]
fn concentration_ends_with_the_last_one_held() {
    if !start("concentration_ends_with_the_last_one_held") {
        return;
    }
    // Hold Person with one target (slot 2) and with two (slot 3): it is concentrated on exactly as long as somebody is held.
    for slot in [2, 3] {
        let tmp = Scratch::new("idle_conc");
        let mut game = room_with(&tmp, "wizard", 11, &["hold-person"], 300, held);
        let g = &mut game;
        my_turn(g);
        let (mut most, mut one_of_two, mut ends) = (0, false, 0);
        for _ in 0..20 {
            if concentration(g) == "-" {
                g.world.hero.slots_spent = [0; 9];
                assert_eq!(g.turn_command(&format!("cast hold-person RatA slot {slot}")), "ok", "{}", log(g));
                frames(g, 4);
            }
            for after in [false, true] {
                let n = npc_effects(g).matches(":paralyzed").count();
                assert_eq!(n > 0, concentration(g) == "hold-person", "{n} held: {} {}", npc_effects(g), log(g));
                one_of_two |= most == 2 && n == 1;
                most = most.max(n);
                ends += (n == 0) as u32;
                if !after {
                    next_turn(g);
                }
            }
        }
        assert!(most == slot - 1 && ends > 0 && (slot == 2 || one_of_two), "slot {slot}: {most} held at once, {ends} ends, {one_of_two}: {}", log(g));
        assert!(log(g).contains("Alex: Hold Person ends"), "{}", log(g));
    }
    // A Web holds its area, whoever is in it or not.
    let tmp = Scratch::new("idle_web");
    let mut game = room_with(&tmp, "wizard", 11, &["web"], 300, held);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast web 10 6"), "ok");
    frames(g, 4);
    for rat in ["RatA", "RatB"] {
        g.console_command(&format!(r#"heal_character("{rat}", -400)"#));
        frames(g, 4);
    }
    for _ in 0..2 {
        next_turn(g);
        assert_eq!(concentration(g), "web", "{}", log(g));
    }
}

#[test]
fn damage_temporary_hit_points_take_is_damage_taken() {
    if !start("damage_temporary_hit_points_take_is_damage_taken") {
        return;
    }
    // "The target repeats the save whenever it takes damage".
    let tmp = Scratch::new("temp_hurt");
    let mut game = room_with(&tmp, "wizard", 5, &["blur"], 300, |p| {
        alone(p);
        goblin_with("condition: Some(Charmed), rounds: 100, per_day: 1, after: (repeat_hurt: true)")(p);
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["charmed"], "{}", log(g));
    let saves = |g: &mut Game| log(g).matches("Trick holds").count();
    let before = saves(g);
    (g.world.hero.temp_hp, g.world.hero.hp) = (50, Some(1000));
    g.console_command("hurt 5");
    frames(g, 4);
    assert_eq!((g.world.hero.temp_hp, g.world.hero.hp), (45, Some(1000)), "{}", log(g));
    assert_eq!(saves(g), before + 1, "one save more: {}", log(g));
    // Concentration: the same damage asks for its save.
    assert_eq!(g.turn_command("cast blur"), "ok", "{}", log(g));
    frames(g, 4);
    let rolls = |g: &Game| g.world.dice.rolls.iter().filter(|r| r.id == "save:con" || r.label.contains("oncentration")).count();
    let before = rolls(g);
    g.console_command("hurt 5");
    frames(g, 4);
    assert_eq!((g.world.hero.temp_hp, g.world.hero.hp), (40, Some(1000)), "{}", log(g));
    assert!(rolls(g) > before, "{:?}", g.world.dice.rolls);
}

#[test]
fn a_tarrasque_strikes_with_claw_and_tail() {
    if !start("a_tarrasque_strikes_with_claw_and_tail") {
        return;
    }
    let b = library("tarrasque");
    let tmp = Scratch::new("tarrasque");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, as_whole("tarrasque"));
    let g = &mut game;
    my_turn(g);
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..6 {
        g.world.hero.hp = Some(1000);
        let did = uses(&b, &its_turn(g));
        let mut left = b.multiattack_of.clone();
        assert!(did.iter().all(|u| spend_multi(&mut left, if let Some(a) = u.strip_prefix('!') { MultiUse::Action(a) } else { MultiUse::Attack(u) })), "{did:?}");
        seen.extend(did);
    }
    let n = |w: &str| seen.iter().filter(|x| *x == w).count();
    assert!(n("Claw") >= 3 && n("Tail") >= 3 && n("Bite") >= 5, "{seen:?} {}", log(g));
}

#[test]
fn a_higher_slot_takes_more_creatures() {
    if !start("a_higher_slot_takes_more_creatures") {
        return;
    }
    // In a fight: Charm Person on one, with a level 3 slot on all three.
    for (slot, n) in [(1, 1), (3, 3)] {
        let tmp = Scratch::new("more_targets");
        let mut game = room_with(&tmp, "wizard", 11, &["charm-person", "invisibility"], 300, |p| {
            held(p);
            for id in ["goblin", "giant-rat"] {
                stats(p, id, |s| s.abilities = Abilities([1; 6]));
            }
            // (From one end of the room to the other.)
            p.db.spells.iter_mut().filter(|s| s.id == "charm-person").for_each(|s| s.range = rustpg_engine::skills::SpellRange::Feet(60));
        });
        let g = &mut game;
        my_turn(g);
        assert_eq!(g.turn_command(&format!("cast charm-person RatA slot {slot}")), "ok", "{}", log(g));
        frames(g, 4);
        // (The foes fight the hero: advantage on the save, but every one of them has -5.)
        let charmed = npc_effects(g).matches(":charmed").count();
        let asked = log(g).matches(": WIS").count();
        assert!(asked == n && charmed <= n && charmed + 1 >= n, "slot {slot}: {charmed} of {asked}: {}", log(g));
    }
    // Outside a fight: Longstrider with a level 3 slot on the hero and both who walk along, with a level 1 slot on one.
    for (slot, n) in [(1, 1), (3, 3)] {
        let tmp = Scratch::new("more_friends");
        let mut game = crate::party_concentration::room(&tmp);
        let g = &mut game;
        g.world.hero.class = Some(rustpg_engine::classes::HeroClass { class: "wizard".into(), ..Default::default() });
        g.world.hero.level = 11;
        g.world.hero.hp = Some(30);
        g.world.hero.spells = ["longstrider".to_string()].into();
        g.world.hero.prepared = vec!["longstrider".into()];
        g.console_command(r#"give_item("component-pouch", 1)"#);
        frames(g, 3);
        assert_eq!(g.cast_out_of_fight("longstrider", Some(slot), false), Ok(()));
        frames(g, 4);
        let on = g.world.hero.effects.iter().filter(|a| a.source.starts_with("longstrider@")).count() + g.world.party.members.iter().filter(|m| m.sheet.effects.iter().any(|a| a.source.starts_with("longstrider@"))).count();
        assert_eq!(on, n, "slot {slot}: {}", g.status());
    }
}

#[test]
fn a_roper_seizes_reels_in_and_bites() {
    if !start("a_roper_seizes_reels_in_and_bites") {
        return;
    }
    let roper = library("roper");
    let tmp = Scratch::new("roper");
    let tweak = |p: &mut Project| {
        library_spells(p);
        alone(p);
        // (Two of them, 35 feet away, that hit always and hardly hurt; the hero after them.)
        stats(p, "giant-rat", |s| {
            *s = StatBlock { hp: 900, initiative: Some(60), speed_ft: 0, ..roper.clone() };
            s.attacks.iter_mut().for_each(|a| {
                a.bonus = 90;
                if !a.dice.is_empty() {
                    a.dice = "1".into();
                }
            });
        });
    };
    // (The goblin between them is out of the way: nobody is pulled through another.)
    let mut game = room_prep(&tmp, "fighter", 5, &[], 300, tweak, "", |g| hurt_gob(g, 400));
    let g = &mut game;
    let far = field(g, "tile");
    my_turn(g);
    let l = log(g);
    assert!(hero(g).contains(&"grappled") && hero(g).contains(&"poisoned"), "{:?} {l}", hero(g));
    assert!(l.contains("pulled") && far != field(g, "tile"), "{far} -> {}: {l}", field(g, "tile"));
    let (tentacle, reel, bite) = (l.find("(Tentacle)"), l.find(": Reel"), l.find("(Bite)"));
    assert!(tentacle.is_some() && tentacle < reel && reel < bite, "seized, reeled in, bitten, in one turn: {l}");
    assert!(l.contains("(Tentacle)") && l.split(" | ").filter(|x| x.contains("(Tentacle)")).all(|x| !x.ends_with(", 1")), "a Tentacle hurts nobody: {l}");
    assert!(!l.contains(": STR save") && !l.contains("Alex: DEX"), "Reel asks for no save: {l}");
    // Freed from both, the poison goes with the grapple.
    g.world.person.abilities.0[0] = 90;
    for _ in 0..4 {
        if hero(g).contains(&"grappled") {
            g.turn_command("action grapple");
            frames(g, 3);
            if hero(g).contains(&"grappled") {
                next_turn(g);
            }
        }
    }
    assert!(hero(g).contains(&"grappled") == hero(g).contains(&"poisoned"), "{:?} {}", hero(g), log(g));
}

#[test]
fn a_slowing_breath_leaves_one_thing_a_turn_and_no_reaction() {
    if !start("a_slowing_breath_leaves_one_thing_a_turn_and_no_reaction") {
        return;
    }
    let breath = library("copper-dragon-wyrmling").actions.into_iter().find(|a| a.name == "Slowing Breath").unwrap();
    for dc in [99, -99] {
        let tmp = Scratch::new("slowed");
        let mut game = room_with(&tmp, "wizard", 5, &["shield", "misty-step"], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                (s.initiative, s.actions, s.speed_ft) = (Some(60), vec![breath.clone()], 0);
                s.actions[0].dc = dc;
                s.attacks.clear();
            });
            // (The rats strike from afar after it, before the hero.)
            stats(p, "giant-rat", |s| {
                s.initiative = Some(50);
                s.attacks.truncate(1);
                (s.attacks[0].reach_ft, s.attacks[0].range_ft, s.attacks[0].long_ft, s.attacks[0].bonus) = (60, 0, 0, 4);
            });
        });
        let g = &mut game;
        let slowed = dc > 0;
        // (Asked for when the spell's +5 makes a hit a miss: some of the rats' many bites.)
        let mut asked = 0;
        for _ in 0..12 {
            assert!(until(g, 4000, |g| field(g, "react") != "-" || field(g, "combat").split(':').nth(1) == Some("player")), "{}", field(g, "combat"));
            if field(g, "react") != "-" {
                asked += 1;
                assert_eq!(g.turn_command("pick 1"), "ok");
                frames(g, 3);
            } else if asked == 0 {
                g.world.hero.hp = Some(1000);
                assert_eq!(g.turn_command("end"), "ok");
                frames(g, 2);
            } else {
                break;
            }
        }
        my_turn(g);
        assert!(log(g).contains("Goblin Archer: Slowing Breath") && log(g).contains(": hit, "), "{}", log(g));
        assert_eq!(asked == 0, slowed, "Shield is asked for only of one that can react: {}", log(g));
        let speed = field(g, "combat").split(':').nth(2).and_then(|x| x.split('/').nth(1).map(str::to_string));
        println!("dc {dc}: {} {speed:?}", field(g, "combat"));
        assert_eq!(speed.as_deref(), Some(if slowed { "15" } else { "30" }), "{}", field(g, "combat"));
        assert_eq!(g.turn_command("cast misty-step 3 8"), "ok", "{}", log(g));
        frames(g, 4);
        let then = g.turn_command("action dash");
        assert_eq!(then == "ok", !slowed, "an action after the Bonus Action: {then}");
        if slowed {
            // Until the end of its own turn: gone then, or laid anew by the next breath.
            breath_is_over(g);
        }
    }
}

/// After the hero's turn ends nothing of the breath is left until the next one.
fn breath_is_over(g: &mut Game) {
    assert!(g.world.hero.effects.iter().any(|a| a.source.contains("Slowing Breath")));
    assert_eq!(g.turn_command("end"), "ok");
    assert!(until(g, 200, |g| !g.world.hero.effects.iter().any(|a| a.source.contains("Slowing Breath"))), "{}", log(g));
}

#[test]
fn a_weakening_breath_is_not_breathed_on_the_weakened() {
    if !start("a_weakening_breath_is_not_breathed_on_the_weakened") {
        return;
    }
    let breath = library("gold-dragon-wyrmling").actions.into_iter().find(|a| a.name == "Weakening Breath").unwrap();
    let tmp = Scratch::new("weakened");
    let mut game = room_with(&tmp, "fighter", 1, &[], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| {
            (s.initiative, s.actions, s.speed_ft) = (Some(60), vec![breath.clone()], 0);
            s.actions[0].dc = 99;
        });
    });
    let g = &mut game;
    my_turn(g);
    for _ in 0..4 {
        g.world.hero.hp = Some(1000);
        assert_eq!(log(g).matches("Goblin Archer: Weakening Breath").count(), 1, "once, while it holds: {}", log(g));
        assert_eq!(g.turn_command("attack Gob"), "ok");
        frames(g, 6);
        let hit = log(g).split(" | ").filter(|x| x.starts_with("Alex > ") && x.contains("d20")).last().unwrap_or_default().to_string();
        assert!(two_dice(&hit), "a Strength attack with disadvantage: {hit}");
        next_turn(g);
    }
    assert!(log(g).contains("Weakening Breath holds"), "the save again each turn: {}", log(g));
    // A made save ends it, and the breath may come again.
    g.world.hero.effects.retain(|a| !a.source.contains("Weakening Breath"));
    next_turn(g);
    assert_eq!(log(g).matches("Goblin Archer: Weakening Breath").count(), 2, "{}", log(g));
}

#[test]
fn a_hastened_golem_strikes_three_times() {
    if !start("a_hastened_golem_strikes_three_times") {
        return;
    }
    let b = library("clay-golem");
    let tmp = Scratch::new("hasten");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, as_whole("clay-golem"));
    let g = &mut game;
    my_turn(g);
    for _ in 0..7 {
        (g.world.hero.hp, g.world.hero.effects) = (Some(1000), Vec::new());
        its_turn(g);
    }
    let (mut fast, mut slow) = (0, 0);
    // (Its turn is the first of every round; the log keeps the last few.)
    for round in log(g).split("Round ").skip(1) {
        let lines: Vec<String> = round.split(" | ").map(str::to_string).collect();
        let slams = uses(&b, &lines).iter().filter(|x| *x == "Slam").count();
        let hastened = lines.iter().any(|l| l == "Goblin Archer: Hasten");
        assert_eq!(slams, if hastened { 3 } else { 2 }, "{lines:?}");
        *(if hastened { &mut fast } else { &mut slow }) += 1;
    }
    assert!(fast > 0 && slow > 0, "recharged on 5 and 6: {fast} hastened turns, {slow} others");
}

#[test]
fn a_vampire_beguiles_once_a_round() {
    if !start("a_vampire_beguiles_once_a_round") {
        return;
    }
    for id in ["vampire", "vampire-bat"] {
        let from = library(id);
        let tmp = Scratch::new("beguile");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            as_whole(id)(p);
            stats(p, "goblin", |s| {
                (s.legendary, s.legendary_points) = (from.legendary.clone(), from.legendary_points);
                s.actions.retain(|a| a.name == "Beguile");
                s.actions[0].dc = 99;
            });
        });
        let g = &mut game;
        my_turn(g);
        // (The log keeps its newest lines only: each round is counted while it is there. The hero may get no turn to end: told to
        // grovel round after round, theirs ends as it begins.)
        let mut rounds = std::collections::BTreeMap::new();
        for _ in 0..4000 {
            if rounds.len() >= 5 {
                break;
            }
            g.world.hero.hp = Some(1000);
            if field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-" {
                g.turn_command("end");
            }
            frames(g, 2);
            for r in log(g).split("Round ").skip(1) {
                let n = rounds.entry(r.split(' ').next().unwrap_or_default().to_string()).or_insert(0);
                *n = r.matches("Goblin Archer: Beguile").count().max(*n);
            }
        }
        let l = log(g);
        // (Between its turns there are three others': one Beguile, whatever points are left.)
        assert!(rounds.values().sum::<usize>() >= 3 && rounds.values().all(|n| *n <= 1), "{id}: {rounds:?} {l}");
        // (The word that serves it: on its knees whom the vampire holds, standing still whom the bat flits away from.)
        assert!(l.contains(if id == "vampire" { "Alex: Grovel" } else { "Alex: Halt" }), "{id}: {l}");
        assert_eq!(l.contains("(Grave Strike)"), id == "vampire", "{id}: {l}");
    }
}
