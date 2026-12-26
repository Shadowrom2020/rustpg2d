//! What monsters do with spells and with their own odd actions (SRD 5.2.1; the blocks are the starter library's own): a dragon's
//! legendary spells, a priest's Divine Aid, a rust monster's antennae, a sphinx's Weight of Years, ink under water, a djinni's
//! whirlwind that wanders; Spirit Guardians coming over a foe, the cheaper slot for one who is down, Spare the Dying from further off.

use rustpg_engine::defs::EquipSlot;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Ability, StatBlock, StatSpell, StatSpellcasting};

use crate::areas_and_counts::{companion_hp, meadow, meadow_on, meadow_with, saves};
use crate::common::{field, frames, until, Scratch};
use crate::enemies_and_slots::{acts_like, cast, casting};
use crate::failed_saves::{hero, log};
use crate::follow_ups::library;
use crate::slots_and_sight::tile_of;
use crate::spell_pieces::{my_turn, next_turn};

fn start(name: &str) -> bool {
    crate::common::start(&format!("monster_spells::{name}"), 640, 360, 1.0 / 20.0)
}

fn lines(g: &mut Game, what: &[&str]) -> usize {
    log(g).split(" | ").filter(|l| what.iter().all(|w| l.contains(w))).count()
}

#[test]
fn a_dragons_legendary_actions_cast_its_spells() {
    if !start("a_dragons_legendary_actions_cast_its_spells") {
        return;
    }
    // "The dragon uses Spellcasting to cast Command (level 2 version)", "... Scorching Ray", "... Fear", "... Invisibility on itself",
    // "... Guiding Bolt (level 2 version)", "... Mind Spike (level 4 version)", "... Hold Monster", "The mummy casts Command".
    for (id, names) in [
        ("adult-red-dragon", &["Commanding Presence", "Fiery Rays"][..]),
        ("adult-black-dragon", &["Frightful Presence"]),
        ("adult-blue-dragon", &["Cloaked Flight", "Sonic Boom"]),
        ("adult-brass-dragon", &["Blazing Light", "Scorching Sands"]),
        ("adult-gold-dragon", &["Guiding Light"]),
        ("adult-copper-dragon", &["Mind Jolt", "Giggling Magic"]),
        ("adult-silver-dragon", &["Chill"]),
        ("adult-white-dragon", &["Frightful Presence"]),
        ("lich", &["Frightening Gaze"]),
        ("mummy-lord", &["Dread Command", "Dreadful Glare"]),
    ] {
        let mut b = library(id);
        // (Only what is legendary.)
        assert_eq!(b.legendary_points, 3, "{id}");
        let left: Vec<String> = b.legendary.iter().map(|l| l.action.clone()).collect();
        b.actions.retain(|a| left.contains(&a.name));
        b.attacks.clear();
        b.multiattack_of.clear();
        b.spellcasting.iter_mut().for_each(|s| s.spells.clear());
        let tmp = Scratch::new("legend");
        let mut game = meadow(&tmp, (9, 6), [(8, 5), (8, 8)], &b);
        let g = &mut game;
        g.turn_command("ai kit on");
        g.turn_command("ai fen on");
        g.world.hero.hp = Some(5000);
        for _ in 0..4 {
            my_turn(g);
            assert_eq!(g.turn_command("end"), "ok");
            frames(g, 2);
        }
        my_turn(g);
        for n in names {
            assert!(lines(g, &[&format!(": {n}")]) > 0, "{id}: no {n}: {}", log(g));
        }
    }
}

#[test]
fn divine_aid_is_a_bonus_action_and_shares_its_uses() {
    if !start("divine_aid_is_a_bonus_action_and_shares_its_uses") {
        return;
    }
    // "Divine Aid (2/Day). The deva casts Cure Wounds, Lesser Restoration, or Remove Curse": a bonus action, twice in all.
    let tmp = Scratch::new("aid");
    let aid = |s: &str, level| StatSpell { spell: s.into(), level, innate: true, per_day: 1, aid: true };
    let magic = StatSpellcasting { ability: Ability::Wis, dc: 12, attack: 4, spells: vec![aid("cure-wounds", 1), aid("healing-word", 1)], ..Default::default() };
    let mut game = meadow_with(&tmp, (6, 9), [(4, 2), (6, 2)], &acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0), |s| (s.spellcasting, s.speed_ft) = (Some(magic.clone()), 0));
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    my_turn(g);
    // (Fen, badly hurt, is healed; hurt again, she isn't: one use for both spells and both casters have one each.)
    for _ in 0..4 {
        let hurt = 90 - (100 - companion_hp(g, "fen"));
        g.console_command(&format!(r#"heal_character("fen", -{})"#, hurt.max(0)));
        next_turn(g);
    }
    let heals = [lines(g, &["Kit: Healing Word"]) + lines(g, &["Kit: Cure Wounds"]), lines(g, &["Fen: Healing Word"]) + lines(g, &["Fen: Cure Wounds"])];
    assert_eq!(heals, [1, 1], "{}", log(g));
}

#[test]
fn antennae_rust_armor_and_blade() {
    if !start("antennae_rust_armor_and_blade") {
        return;
    }
    // "Failure: The object takes a -1 penalty to the AC it offers (armor) or to its attack rolls (weapon). Armor is destroyed if the
    // penalty reduces its AC to 10"; "Multiattack: one Bite attack and uses Antennae twice"; "Reflexive Antennae: an attack roll hits".
    let mut b = library("rust-monster");
    b.actions[0].dc = 99;
    b.attacks[0].bonus = -90;
    let tmp = Scratch::new("rust");
    let mut game = meadow(&tmp, (12, 6), [(1, 1), (1, 12)], &b);
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    let armor = g.project.db.items.iter().find(|i| i.armor.as_ref().is_some_and(|a| a.base_ac == 13) && i.magic.is_none() && format!("{:?}", i.id).contains("chain")).map(|i| i.id.clone());
    let armor = armor.unwrap_or_else(|| "chain_shirt".into());
    my_turn(g);
    *g.world.hero.equipment.slot_mut(EquipSlot::Body) = Some(ItemStack::new(&armor, 1));
    *g.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
    frames(g, 2);
    next_turn(g);
    let worn = g.world.hero.equipment.get(EquipSlot::Body).map(|s| s.spent);
    assert_eq!(worn, Some(2), "{armor}: {}", log(g));
    // The third takes it to 10: gone; then the blade.
    next_turn(g);
    assert!(g.world.hero.equipment.get(EquipSlot::Body).is_none(), "{}", log(g));
    assert_eq!(g.world.hero.equipment.get(EquipSlot::Weapon).map(|s| s.spent), Some(1), "{}", log(g));
    assert_eq!(lines(g, &["falls to rust"]), 1);
    // A blow that hits it: the antennae answer.
    let mut spent = 1;
    for _ in 0..6 {
        g.turn_command("attack Gob");
        frames(g, 40);
        let now = g.world.hero.equipment.get(EquipSlot::Weapon).map_or(5, |s| s.spent);
        if now > spent {
            spent = 9;
            break;
        }
        next_turn(g);
        spent = g.world.hero.equipment.get(EquipSlot::Weapon).map_or(5, |s| s.spent);
        if spent == 5 {
            break;
        }
    }
    assert_eq!(spent, 9, "the reflexive antennae: {}", log(g));
}

#[test]
fn years_weigh_and_ink_wants_water() {
    if !start("years_weigh_and_ink_wants_water") {
        return;
    }
    // "Failure: The target gains 1 Exhaustion level."
    let tmp = Scratch::new("years");
    let mut game = meadow(&tmp, (9, 6), [(1, 1), (1, 12)], &acts_like("sphinx-of-valor", "Weight of Years", 99));
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    my_turn(g);
    next_turn(g);
    let level = |g: &Game| g.world.hero.effects.iter().find(|e| e.condition.is_some_and(|c| c.id() == "exhaustion")).map(|e| e.level);
    assert_eq!(level(g), Some(2), "{}", log(g));
    // "each creature in a 15-foot Emanation originating from the kraken while it is underwater": Blinded and Poisoned.
    for (under, all) in [("grass", vec![]), ("water", vec!["blinded", "poisoned"])] {
        let tmp = Scratch::new("ink");
        let mut game = meadow_on(&tmp, (10, 6), [(1, 1), (1, 12)], &acts_like("kraken", "Toxic Ink", 99), |_| {}, under);
        let g = &mut game;
        my_turn(g);
        assert_eq!(hero(g), all, "{under}: {}", log(g));
    }
}

#[test]
fn a_whirlwind_wanders_and_holds_whom_it_takes() {
    if !start("a_whirlwind_wanders_and_holds_whom_it_takes") {
        return;
    }
    // "The djinni can move the whirlwind up to 20 feet at the start of each of its turns. Whenever the whirlwind enters a creature's
    // space or a creature enters the whirlwind, the creature makes a Strength saving throw": Kit and Fen, out of its first place.
    let tmp = Scratch::new("whirl");
    let mut b = acts_like("djinni", "Create Whirlwind", 99);
    b.actions[0].at_will = true;
    let mut game = meadow(&tmp, (9, 6), [(20, 2), (21, 12)], &b);
    let g = &mut game;
    g.turn_command("ai kit on");
    g.turn_command("ai fen on");
    my_turn(g);
    assert!(lines(g, &["Create Whirlwind"]) > 0 && field(g, "areas").contains("action:Create"), "{} {}", field(g, "areas"), log(g));
    let n = saves(g, "STR");
    let mut moved = false;
    for _ in 0..4 {
        next_turn(g);
        moved |= lines(g, &["Create Whirlwind", "moves"]) > 0;
    }
    assert!(moved, "{}", log(g));
    assert!(saves(g, "STR") > n, "{}", log(g));
}

#[test]
fn spirit_guardians_come_over_a_foe() {
    if !start("spirit_guardians_come_over_a_foe") {
        return;
    }
    // "whenever the Emanation enters a creature's space and whenever a creature enters the Emanation or ends its turn there ... A
    // creature makes this save only once per turn."
    let tmp = Scratch::new("guardians");
    let mut game = casting(&tmp, &["spirit-guardians"], 1, "humanoid");
    let g = &mut game;
    // (The goblin beside the hero is in it from the start; the rats, seven tiles off, are not.)
    cast(g, "spirit-guardians slot 3");
    let rats = |g: &mut Game| lines(g, &["Rat", "WIS"]);
    assert_eq!(rats(g), 0, "{}", log(g));
    assert_eq!(g.turn_command("move 3 3"), "ok", "{}", log(g));
    frames(g, 100);
    let mut there = false;
    for (x, y) in [(7, 5), (7, 6), (6, 5), (7, 7)] {
        next_turn(g);
        if g.turn_command(&format!("move {x} {y}")) == "ok" {
            frames(g, 150);
            there = true;
            break;
        }
    }
    assert!(there, "{}", log(g));
    assert_eq!(rats(g), 2, "each rat once as it comes over them: {}", log(g));
}

#[test]
fn the_cheaper_slot_brings_up_who_is_down() {
    if !start("the_cheaper_slot_brings_up_who_is_down") {
        return;
    }
    // Aid (level 2, from where Kit stands) and Cure Wounds (level 1, after a walk) would both do; Spare the Dying "The range doubles
    // when you reach levels 5 (30 feet)".
    let down = |spells: &[(&str, u32)], at: [(i32, i32); 2], level: u32, speed: u32| {
        let tmp = Scratch::new("cheaper");
        let magic = StatSpellcasting { level, ability: Ability::Wis, dc: 12, attack: 4, slots: vec![4, 3], spells: spells.iter().map(|(s, l)| StatSpell { spell: (*s).into(), level: *l, ..Default::default() }).collect() };
        let mut game = meadow_with(&tmp, (6, 9), at, &acts_like("bronze-dragon-wyrmling", "Repulsion Breath", 0), |s: &mut StatBlock| (s.spellcasting, s.speed_ft) = (Some(magic.clone()), speed));
        let g = &mut game;
        g.turn_command("ai kit on");
        my_turn(g);
        if speed == 1 {
            // (Five tiles, 25 feet, between them.)
            let (kit, fen) = (tile_of(g, "kit"), tile_of(g, "fen"));
            for _ in 0..(kit.0 + 5 - fen.0).max(0) {
                assert_eq!(g.chasm_command("push fen 1 0 1"), "moved 1");
                frames(g, 10);
            }
        }
        g.console_command(r#"heal_character("fen", -100)"#);
        frames(g, 4);
        g.turn_command("end");
        assert!(until(g, 4000, |g| field(g, "combat").split(':').nth(1) != Some("player")));
        my_turn(g);
        (log(g), if log(g).contains("Cure Wounds") { companion_hp(g, "fen") } else { 0 }, g.status().split("companions=[").nth(1).unwrap().split(']').next().unwrap().to_string())
    };
    let (l, hp, _) = down(&[("aid", 2), ("cure-wounds", 1)], [(4, 2), (9, 2)], 3, 30);
    assert!(l.contains("Cure Wounds") && !l.contains("Aid") && hp > 0, "{l}");
    for (level, reaches) in [(4, false), (5, true)] {
        let (l, _, at) = down(&[("spare-the-dying", 0)], [(4, 9), (9, 10)], level, 1);
        assert_eq!(l.contains("is stable"), reaches, "level {level}: {l} {at}");
    }
}
