//! Whom an action takes and what it gives back (SRD 5.2.1): a vampire's Bite only on one that is grappled, incapacitated or
//! restrained, its healing by the necrotic damage taken; a succubus's Draining Kiss only on whom she charmed herself; the AI
//! that grapples or charms first. And what a hit leaves: Uncanny Dodge halves all of it, a hit without damage is no failed death
//! save. The monsters' attacks, actions and spells are the starter library's own.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::SpellDef;
use rustpg_engine::srd::conditions::max_hp_lost;
use rustpg_engine::srd::{Abilities, DamageType, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, hero, log, stats};
use crate::follow_ups::library;
use crate::spell_pieces::{my_turn, next_turn, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("bites::{name}"), 640, 360, 1.0 / 20.0)
}

/// The goblin fights as `id` does: its attacks (`bonus` to hit), its actions (`dc`), its spells; first in the order.
fn like(id: &str, bonus: i32, dc: i32) -> impl Fn(&mut Project) {
    let from = library(id);
    move |p: &mut Project| {
        alone(p);
        stats(p, "goblin", |s| takes(s, &from, bonus, dc));
    }
}

fn takes(s: &mut StatBlock, from: &StatBlock, bonus: i32, dc: i32) {
    (s.initiative, s.attacks, s.actions, s.spellcasting) = (Some(60), from.attacks.clone(), from.actions.clone(), from.spellcasting.clone());
    (s.multiattack, s.multiattack_of) = (from.multiattack, from.multiattack_of.clone());
    s.attacks.iter_mut().for_each(|a| a.bonus = bonus);
    // (Without the vampire's Charm: `multiattack.rs`.)
    s.actions.retain(|a| a.spell.is_empty());
    s.actions.iter_mut().for_each(|a| a.dc = dc);
    if let Some(c) = &mut s.spellcasting {
        c.dc = dc;
    }
}

/// The goblin's hit points in the fight.
fn gob(g: &Game) -> i32 {
    let s = g.status();
    s.split(" combat=").nth(1).and_then(|x| x.split("-Gob:").nth(1)).and_then(|x| x.split('/').next()).and_then(|x| x.parse().ok()).unwrap_or_else(|| panic!("no goblin: {s}"))
}

pub(crate) fn hurt_gob(g: &mut Game, n: i32) {
    g.console_command(&format!(r#"heal_character("Gob", -{n})"#));
    frames(g, 4);
}

fn condition(g: &mut Game, c: &str) {
    g.console_command(&format!(r#"apply_condition("player", "{c}", 60)"#));
    frames(g, 2);
}

fn lost(g: &Game) -> i32 {
    max_hp_lost(&g.world.hero.effects)
}

/// The lines of the log that start with `with`.
fn lines(g: &mut Game, with: &str) -> Vec<String> {
    log(g).split(" | ").filter(|x| x.starts_with(with)).map(str::to_string).collect()
}

#[test]
fn a_vampire_bites_only_whom_something_holds_and_drinks() {
    if !start("a_vampire_bites_only_whom_something_holds_and_drinks") {
        return;
    }
    for (id, state) in [("vampire", "restrained"), ("vampire-spawn", "stunned"), ("vampire-spawn", "grappled")] {
        let tmp = Scratch::new("bite_held");
        // (Its claws never land: it holds no one itself.)
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, like(id, -90, 99));
        let g = &mut game;
        my_turn(g);
        hurt_gob(g, 100);
        condition(g, "poisoned");
        next_turn(g);
        assert!(lines(g, "Goblin Archer: Bite").is_empty() && lost(g) == 0 && !lines(g, "Goblin Archer > ").is_empty(), "{id}, a target nothing holds: {}", log(g));
        condition(g, state);
        let (before, hp) = (gob(g), g.world.hero.hp.unwrap());
        assert_eq!(g.turn_command("end"), "ok");
        assert!(until(g, 2000, |g| lost(g) > 0), "{id}, {state}: {}", log(g));
        let n = lost(g);
        assert_eq!(gob(g) - before, n, "{id}: as much as the necrotic damage taken: {}", log(g));
        assert!(hp - g.world.hero.hp.unwrap() > n && lines(g, "Goblin Archer: +") == [format!("Goblin Archer: +{n} HP")], "{id}: not for the piercing part: {}", log(g));
        // Half taken, half drunk.
        let resists = rustpg_engine::srd::conditions::Buff::Resistance { types: vec!["necrotic".into()] };
        rustpg_engine::srd::conditions::apply_buff(&mut g.world.hero.effects, resists, 0.0, "test");
        my_turn(g);
        condition(g, state);
        let before = gob(g);
        assert_eq!(g.turn_command("end"), "ok");
        assert!(until(g, 2000, |g| lost(g) > n), "{id}: {}", log(g));
        assert_eq!(gob(g) - before, lost(g) - n, "{id}: {}", log(g));
    }
    // A made save: nothing taken, nothing regained.
    let tmp = Scratch::new("bite_saved");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, like("vampire", -90, -99));
    let g = &mut game;
    my_turn(g);
    hurt_gob(g, 100);
    condition(g, "restrained");
    let before = gob(g);
    next_turn(g);
    assert!(!lines(g, "Goblin Archer: Bite").is_empty() && (gob(g), lost(g)) == (before, 0), "{}", log(g));
}

#[test]
fn it_takes_hold_first_to_bite_after() {
    if !start("it_takes_hold_first_to_bite_after") {
        return;
    }
    // With its claws, or, where they don't grapple, with its hands.
    for hands in [false, true] {
        let tmp = Scratch::new("bite_first");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            like("vampire-spawn", 90, 99)(p);
            if hands {
                stats(p, "goblin", |s| {
                    s.attacks[0].on_hit.clear();
                    s.abilities = Abilities([30, 1, 1, 1, 1, 1]);
                });
            }
        });
        let g = &mut game;
        my_turn(g);
        // (An Unarmed Strike's Grapple is none of its Multiattack's attacks: it takes the whole action, and the Bite comes a turn later.)
        assert!(!hands || log(g).contains("grapple") && lines(g, "Goblin Archer: Bite").is_empty() && lines(g, "Goblin Archer > ").is_empty(), "{}", log(g));
        next_turn(g);
        let l = log(g);
        let (held, bitten) = (l.find("Alex: Grappled").or(l.find("grapple")), l.find("Goblin Archer: Bite"));
        assert!(hero(g).contains(&"grappled") && held.is_some() && held < bitten && lost(g) > 0, "hands {hands}: {held:?} {bitten:?} {:?} {l}", hero(g));
    }
}

/// The succubus's spell, which the example doesn't have.
fn dominate(p: &mut Project) {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/spells.ron");
    let all: Vec<SpellDef> = ron::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    p.db.spells.retain(|s| s.id != "dominate-person");
    p.db.spells.extend(all.into_iter().filter(|s| s.id == "dominate-person"));
}

#[test]
fn a_succubus_kisses_only_whom_she_charmed() {
    if !start("a_succubus_kisses_only_whom_she_charmed") {
        return;
    }
    // Charmed by someone else, her own charm resisted: her touch alone.
    let tmp = Scratch::new("kiss_other");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        like("succubus", 90, 99)(p);
        stats(p, "goblin", |s| s.spellcasting = None);
    });
    let g = &mut game;
    my_turn(g);
    condition(g, "charmed");
    next_turn(g);
    assert!(lines(g, "Goblin Archer: Draining Kiss").is_empty() && lines(g, "Goblin Archer > ").len() >= 2 && lost(g) == 0, "{}", log(g));
    // From afar: one of two charms, comes near and kisses.
    let tmp = Scratch::new("kiss_own");
    let she = library("succubus");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        dominate(p);
        alone(p);
        stats(p, "goblin", |s| (s.speed_ft, s.initiative, s.attacks[0].bonus) = (1, Some(-90), -90));
        stats(p, "giant-rat", |s| {
            takes(s, &she, 90, 99);
            s.speed_ft = 30;
        });
    });
    let g = &mut game;
    my_turn(g);
    assert!(hero(g).contains(&"charmed") && lost(g) == 0, "{:?} {}", hero(g), log(g));
    for _ in 0..3 {
        if lost(g) == 0 {
            next_turn(g);
        }
    }
    assert!(lost(g) > 0 && !lines(g, "Giant Rat: Draining Kiss").is_empty(), "{}", log(g));
}

#[test]
fn uncanny_dodge_halves_the_whole_hit() {
    if !start("uncanny_dodge_halves_the_whole_hit") {
        return;
    }
    let strikes = |p: &mut Project| {
        alone(p);
        stats(p, "goblin", |s| {
            s.initiative = Some(60);
            s.attacks.truncate(1);
            let a = &mut s.attacks[0];
            (a.bonus, a.dice, a.damage_type) = (90, "1".into(), Some(DamageType::Slashing));
            a.extra = vec![ron::from_str(r#"(dice: "20", damage_type: Some(Fire))"#).unwrap()];
        });
    };
    let tmp = Scratch::new("dodge_whole");
    let mut game = room_with(&tmp, "rogue", 5, &[], 300, strikes);
    let g = &mut game;
    // (The Reaction window of the hero's: taken, then refused.)
    for (row, took) in [("Uncanny Dodge", 10), ("No reaction", 21)] {
        assert!(until(g, 2000, |g| field(g, "react") != "-"), "{} {}", field(g, "combat"), log(g));
        assert_eq!(field(g, "react"), "uncanny_dodge|pass");
        let before = g.world.hero.hp.unwrap();
        crate::fight_menu::row(g, row);
        my_turn(g);
        assert_eq!(before - g.world.hero.hp.unwrap(), took, "{row}: {}", log(g));
        let last = lines(g, "Goblin Archer > ").pop().unwrap();
        assert!(last.ends_with(&format!(", {took}")), "{last}");
        assert_eq!(g.turn_command("end"), "ok");
    }
    // A spell's attack roll too.
    let tmp = Scratch::new("dodge_spell");
    let mut game = room_with(&tmp, "rogue", 5, &[], 300, |p| {
        strikes(p);
        stats(p, "goblin", |s| s.spellcasting = Some(ron::from_str(r#"(level: 1, dc: 99, attack: 90, spells: [(spell: "fire-bolt", level: 0)])"#).unwrap()));
        p.db.spells.iter_mut().filter(|s| s.id == "fire-bolt").for_each(|s| s.parts = vec![ron::from_str("Attack(ranged: true)").unwrap(), ron::from_str(r#"Damage(by_level: [(0, "20")], damage_type: Some(Fire))"#).unwrap()]);
    });
    let g = &mut game;
    let before = g.world.hero.hp.unwrap();
    my_turn(g);
    assert!(before - g.world.hero.hp.unwrap() == 10 && log(g).contains("Alex: uncanny dodge"), "{}", log(g));
}

/// The hero's failed death saves (successes / failures in the status).
pub(crate) fn failures(g: &Game) -> u32 {
    let s = field(g, "death_saves");
    s.split("player:").nth(1).and_then(|x| x.split('/').nth(1)).and_then(|x| x.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()).unwrap_or_else(|| panic!("not down: {s}"))
}

#[test]
fn a_hit_without_damage_is_no_failed_death_save() {
    if !start("a_hit_without_damage_is_no_failed_death_save") {
        return;
    }
    // (Its hits on an unconscious one beside it are critical: two failures when any damage is taken.)
    let cases = [("immune", "7", 90, 0), ("resisted to nothing", "1", 90, 0), ("missed", "7", -90, 0), ("hurt", "7", 90, 2), ("temporary", "7", 90, 2)];
    for (what, dice, bonus, want) in cases {
        let tmp = Scratch::new("lying_hit");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                (s.initiative, s.multiattack) = (Some(60), 2);
                s.attacks.truncate(1);
                (s.attacks[0].bonus, s.attacks[0].damage_type) = (bonus, Some(DamageType::Poison));
                s.attacks[0].dice = dice.into();
                s.attacks[0].extra.clear();
            });
        });
        let g = &mut game;
        my_turn(g);
        match what {
            "immune" => g.world.person.own.immunities = vec!["poison".into()],
            "resisted to nothing" => g.world.person.own.resistances = vec!["poison".into()],
            _ => {}
        }
        g.world.hero.temp_hp = 0;
        // (Dropped by something else, on the hero's own turn; the goblin's comes before its first death save.)
        g.console_command("hurt 1000");
        frames(g, 4);
        assert_eq!(failures(g), 0, "{what}: {}", log(g));
        if what == "temporary" {
            g.world.hero.temp_hp = 50;
        }
        let blows = lines(g, "Goblin Archer > ").len();
        g.turn_command("end");
        // (The first blow alone: two critical ones are three failures.)
        let struck = (0..4000).any(|_| {
            frames(g, 1);
            lines(g, "Goblin Archer > ").len() > blows
        });
        assert!(struck, "{what}: {}", log(g));
        println!("{what}: {} {}", field(g, "death_saves"), log(g));
        assert_eq!(failures(g), want, "{what}: {}", log(g));
        if what == "temporary" {
            assert!(g.world.hero.temp_hp < 50, "lost first: {}", g.world.hero.temp_hp);
        }
    }
}
