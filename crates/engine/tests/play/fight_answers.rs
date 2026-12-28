//! The questions a fight asks its player, answered by hand (`runtime/turns/reactions.rs`, `menu.rs`), and every way a fight
//! ends (`turns/ending.rs`): the Shield spell against a hit refused and taken, Heroic Inspiration kept until it is armed, a
//! failed save rolled again with it, the last blow that kills or knocks out; the foes dead, at peace, left behind, out of
//! reach, the hero down while a friend wins, the hero dead.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::{Behavior, EquipSlot};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn, VarOp};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::{Area, Shape};
use rustpg_engine::srd::statblock::{StatAction, StatAttack, StatBlock};
use rustpg_engine::srd::{Abilities, Ability, DamageType};

use crate::common::{field, frames, until, Scratch};
use crate::fight_menu::{button, log, my_turn, row, turn};
use crate::testroom::{self, list, put, run, take_levels, FOE, FRIEND};

/// `t_brute` hits for 5 whatever the armour below 27, `t_gas` breathes on a CON save no one below 20 makes, `t_weak` has
/// one hit point; all only fight hand to hand.
fn foes(p: &mut Project) {
    let base = p.db.character(FOE).unwrap().clone();
    let claw = |bonus| StatAttack { name: "Claw".into(), bonus, dice: "1d1+4".into(), damage_type: Some(DamageType::Slashing), reach_ft: 5, ..Default::default() };
    let body = StatBlock { abilities: Abilities([10; 6]), ac: 1, hp: 500, ..Default::default() };
    let gas = StatAction { name: "Gas".into(), area: Some(Area { shape: Shape::Cone, feet: 30, width: 0 }), save: Ability::Con, dc: 21, dice: "1d1".into(), damage_type: Some(DamageType::Poison), recharge: 2, ..Default::default() };
    for (id, s) in [
        ("t_brute", StatBlock { attacks: vec![claw(7)], ..body.clone() }),
        ("t_gas", StatBlock { actions: vec![gas], attacks: vec![claw(7)], ..body.clone() }),
        ("t_weak", StatBlock { hp: 1, attacks: vec![claw(0)], ..body.clone() }),
    ] {
        let mut c = base.clone();
        (c.id, c.name, c.stats) = (id.into(), id.into(), Some(s));
        c.behavior = Behavior::chase(6.0);
        *c.equipment.slot_mut(EquipSlot::Weapon) = None;
        p.db.characters.push(c);
    }
}

fn room(tmp: &Scratch, name: &str, map: impl FnOnce(&mut Map)) -> Game {
    let mut game = testroom::open(
        tmp,
        name,
        40,
        (4, 6),
        |m| {
            let count = |name: &str| vec![Action::SetVar { name: name.into(), op: VarOp::Add, value: 1 }];
            m.triggers.push(Trigger { actions: count("t_ended"), ..Trigger::new(TriggerOn::CombatEnd) });
            map(m);
        },
        foes,
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), level: 5, ..Default::default() });
    g.world.hero.level = 5;
    g.world.person.abilities = Abilities([18, 10, 10, 16, 10, 10]);
    g.world.hero.spells = ["shield".to_string()].into_iter().collect();
    g.world.hero.prepared = vec!["shield".into()];
    *g.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("sword", 1));
    testroom::hit_points(g, 200, 200);
    frames(g, 5);
    game
}

/// Until the Reaction window asks (the hero's own turns ended at once), at most `n` turns.
fn asked(g: &mut Game, n: usize) {
    for _ in 0..n {
        assert!(until(g, 2000, |g| field(g, "react") != "-" || turn(g).0 == "player"), "{}", field(g, "combat"));
        if field(g, "react") != "-" {
            return;
        }
        my_turn(g);
        button(g, "end");
    }
    panic!("never asked: {}", log(g));
}

fn hp(g: &Game) -> i32 {
    g.world.hero.hp.unwrap()
}

fn count(g: &mut Game, line: &str) -> usize {
    log(g).matches(line).count()
}

/// The hero's attack at the foe on tile `x`, `y`, by the bar's button and a click.
fn attack(g: &mut Game, x: i32, y: i32) {
    button(g, "attack");
    let at = g.tile_to_screen(x as f32, y as f32);
    testroom::click(g, at);
    frames(g, 5);
}

#[test]
fn a_hit_asks_for_the_shield_spell_and_the_answer_counts() {
    if !crate::common::start("fight_answers::a_hit_asks_for_the_shield_spell_and_the_answer_counts", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_answers_shield");
    let mut game = room(&tmp, "askroom", |m| {
        put(m, EntityKind::Character, "t_brute", "Brute", 5, 6);
    });
    let g = &mut game;
    g.turn_command("start");
    asked(g, 30);
    assert_eq!(field(g, "react"), "shield|pass");
    let before = hp(g);
    frames(g, 100);
    assert_eq!((field(g, "react"), hp(g)), ("shield|pass".into(), before), "the fight waits for the answer");
    row(g, "No reaction");
    frames(g, 40);
    assert_eq!((field(g, "react"), hp(g)), ("-".into(), before - 5), "the hit lands");
    assert_eq!((count(g, "Shield"), g.world.hero.slots_spent[0]), (0, 0));
    asked(g, 30);
    let before = hp(g);
    row(g, "Shield");
    frames(g, 40);
    assert_eq!((field(g, "react"), hp(g)), ("-".into(), before), "the hit is a miss");
    assert_eq!((count(g, "Shield (reaction)"), g.world.hero.slots_spent[0]), (1, 1));
}

#[test]
fn the_shield_spell_ends_when_the_heros_next_turn_begins() {
    if !crate::common::start("fight_answers::the_shield_spell_ends_when_the_heros_next_turn_begins", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_answers_shield_ends");
    let mut game = room(&tmp, "shieldroom", |m| {
        put(m, EntityKind::Character, "t_brute", "Brute", 5, 6);
    });
    let g = &mut game;
    g.turn_command("start");
    asked(g, 30);
    row(g, "Shield");
    my_turn(g);
    let held: Vec<(String, Option<f32>)> = g.world.hero.effects.iter().filter(|e| e.source.starts_with("shield")).map(|e| (e.source.clone(), e.remaining)).collect();
    assert!(held.is_empty(), "still on the hero in the turn after: {held:?}");
}

#[test]
fn inspiration_kept_waits_until_the_player_arms_it_for_a_failed_save() {
    if !crate::common::start("fight_answers::inspiration_kept_waits_until_the_player_arms_it_for_a_failed_save", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_answers_reroll");
    let mut game = room(&tmp, "gasroom", |m| {
        put(m, EntityKind::Character, "t_gas", "Gas", 6, 6);
    });
    let g = &mut game;
    g.settings.keep_inspiration = true;
    g.world.hero.spells.clear();
    g.world.hero.prepared.clear();
    frames(g, 2);
    run(g, "give_heroic_inspiration()", 2);
    assert_eq!(field(g, "inspiration"), "held");
    g.turn_command("start");
    // Failed saves while it is held: nothing is rolled again.
    for _ in 0..12 {
        my_turn(g);
        if count(g, "Alex: CON") >= 2 {
            break;
        }
        button(g, "end");
    }
    assert!(count(g, "Alex: CON") >= 2, "{}", log(g));
    assert_eq!(field(g, "inspiration"), "held");
    // Armed from the class window, it costs nothing of the turn, and the next failure is rolled again, once.
    button(g, "class");
    row(g, "Heroic Inspiration");
    assert_eq!((field(g, "inspiration"), turn(g).2), ("armed".into(), "AB".into()));
    for _ in 0..12 {
        button(g, "end");
        my_turn(g);
        if field(g, "inspiration") != "armed" {
            break;
        }
    }
    assert_eq!(field(g, "inspiration"), "none", "{}", log(g));
    let rolls: Vec<(String, Option<bool>)> = g.world.dice.rolls.iter().filter(|r| r.id == "save:con").map(|r| (r.label.clone(), r.success)).collect();
    assert_eq!(rolls.iter().filter(|(l, _)| l.contains("heroic inspiration")).count(), 1, "{rolls:?}");
    assert_eq!(rolls[rolls.len() - 2], ("CON save".into(), Some(false)), "the failure before it: {rolls:?}");
}

#[test]
fn the_last_blow_knocks_out_or_kills_as_the_player_says() {
    if !crate::common::start("fight_answers::the_last_blow_knocks_out_or_kills_as_the_player_says", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_answers_finish");
    let mut game = room(&tmp, "finishroom", |m| {
        put(m, EntityKind::Character, "t_weak", "Ann", 5, 6);
        put(m, EntityKind::Character, "t_weak", "Bob", 4, 5);
        let asks = ["Ann", "Bob", "t_weak"].map(|n| {
            let set = |value| vec![Action::SetVar { name: format!("t_out_{n}"), op: VarOp::Set, value }];
            Action::If { conditions: vec![Condition { cond: Cond::KnockedOut { name: n.into() }, negate: false }], then: set(1), otherwise: set(0) }
        });
        testroom::event(m, "who_lies", asks.to_vec());
    });
    let g = &mut game;
    g.turn_command("start");
    for (x, y, answer) in [(5, 6, "Knock out"), (4, 5, "Kill")] {
        for _ in 0..8 {
            my_turn(g);
            attack(g, x, y);
            if g.turn_command("menu").contains("Knock out") {
                break;
            }
            // (A one is a miss.)
            frames(g, 40);
            button(g, "end");
        }
        assert!(field(g, "combat") != "off", "the fight waits: {}", g.turn_command("menu"));
        row(g, answer);
        frames(g, 60);
        if field(g, "combat") != "off" && turn(g).0 == "player" {
            button(g, "end");
        }
    }
    // One lies there alive, the other is dead; the fight is over and said to be once.
    assert!(until(g, 600, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    frames(g, 10);
    assert_eq!((field(g, "knocked_out"), field(g, "out_cold")), ("Ann@finishroom".into(), "Ann:1.0h".into()));
    assert!(field(g, "corpses").contains("Bob") && !field(g, "corpses").contains("Ann"), "{}", field(g, "corpses"));
    assert_eq!((g.world.var("t_ended"), field(g, "autosave")), (1, "saved".into()));
    // An event's *Knocked out* knows the two apart, by the name and by the definition.
    run(g, r#"emit("who_lies")"#, 5);
    assert_eq!(["Ann", "Bob", "t_weak"].map(|n| g.world.var(&format!("t_out_{n}"))), [1, 0, 1]);
}

#[test]
fn a_fight_ends_by_flight_by_water_and_by_peace() {
    if !crate::common::start("fight_answers::a_fight_ends_by_flight_by_water_and_by_peace", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_endings");
    let mut game = room(&tmp, "endroom", |m| {
        put(m, EntityKind::Character, "t_brute", "Brute", 6, 6);
        // (An island at 22,6 in a lake.)
        let (water, grass) = (m.material_value("water").unwrap(), m.material_value("grass").unwrap());
        m.ground.paint_rect((19.0 * 32.0, 3.0 * 32.0), (26.0 * 32.0, 10.0 * 32.0), water);
        m.ground.paint_rect((22.0 * 32.0, 6.0 * 32.0), (23.0 * 32.0, 7.0 * 32.0), grass);
    });
    let g = &mut game;
    let fight = |g: &mut Game| {
        run(g, r#"place("player", 4, 6); place("Brute", 6, 6)"#, 5);
        g.turn_command("start");
        assert!(until(g, 600, |g| field(g, "combat") != "off"));
        my_turn(g);
    };
    // (The end is decided when the round is over; its event counts it once.)
    let ends = |g: &mut Game, n: i64, why: &str| {
        if field(g, "combat") != "off" {
            g.turn_command("end");
        }
        assert!(until(g, 1200, |g| field(g, "combat") == "off"), "{}", log(g));
        assert!(list(g, "toasts").iter().any(|t| t.starts_with(why)) || why.is_empty(), "{:?}", list(g, "toasts"));
        frames(g, 100);
        assert_eq!((g.world.var("t_ended"), field(g, "combat")), (n, "off".into()));
        // (The toasts of this one gone.)
        frames(g, 200);
    };
    g.turn_command("fast on");
    // Away: fifteen tiles and more off.
    fight(g);
    g.console_command(r#"place("player", 38, 6)"#);
    ends(g, 1, "You got away.");
    // On an island in the lake a foe without a shot gets at nobody.
    fight(g);
    g.console_command(r#"place("player", 22, 6); place("Brute", 16, 6)"#);
    ends(g, 2, "Your foes can't reach you.");
    // Peace made in the middle of it: over at once, both alive.
    fight(g);
    g.console_command(r#"set_faction("Brute", "humans")"#);
    assert!(until(g, 10, |g| field(g, "combat") == "off"));
    ends(g, 3, "");
    assert!(g.named_entity_tile("Brute").is_some());
}

#[test]
fn the_hero_down_comes_to_when_a_friend_wins_and_is_lost_alone() {
    if !crate::common::start("fight_answers::the_hero_down_comes_to_when_a_friend_wins_and_is_lost_alone", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_down");
    let mut game = room(&tmp, "downroom", |m| {
        put(m, EntityKind::Character, "t_brute", "Brute", 5, 6);
        put(m, EntityKind::Character, FRIEND, "Anna", 4, 7);
        put(m, EntityKind::Character, "t_brute", "Second", 30, 6);
    });
    let g = &mut game;
    g.world.hero.spells.clear();
    g.world.hero.prepared.clear();
    run(g, r#"follow("Anna")"#, 5);
    take_levels(g);
    run(g, r#"order("Anna", "passive"); place("Anna", 2, 11)"#, 5);
    testroom::hit_points(g, 1, 200);
    g.turn_command("fast on");
    g.turn_command("start");
    // (The hero only waits; Anna's turns are the AI's.)
    g.turn_command("ai Anna on");
    for _ in 0..40 {
        assert!(until(g, 3000, |g| hp(g) == 0 || turn(g).0 == "player"), "{}", field(g, "combat"));
        if hp(g) == 0 {
            break;
        }
        g.turn_command("end");
        frames(g, 1);
    }
    assert!(list(g, "death_saves").iter().any(|d| d.starts_with("player:")), "down, not dead: {:?} {}", list(g, "death_saves"), log(g));
    // The brute gives up: the hero lies stable for one to four hours and comes to on one hit point.
    let hour = g.world.clock.hour;
    g.console_command(r#"set_faction("Brute", "humans")"#);
    assert!(until(g, 600, |g| field(g, "combat") == "off"));
    frames(g, 5);
    let slept = g.world.clock.hour - hour;
    assert!((0.9..4.1).contains(&slept) && hp(g) == 1, "{slept} hours, hp {}", hp(g));
    assert!(list(g, "toasts").iter().any(|t| t.starts_with("You come to after")), "{:?}", list(g, "toasts"));
    assert_eq!((field(g, "menu"), g.world.var("t_ended")), ("-".into(), 1));
    // Alone (the brute, a friend since the peace, is gone too) against the next one: three failed death saves, and the defeat's menu.
    run(g, r#"stop_following("Anna"); set_active("Anna", false); set_active("Brute", false); place("Second", 6, 6)"#, 5);
    g.turn_command("start");
    g.turn_command("ai player on");
    assert!(until(g, 6000, |g| field(g, "menu") != "-"), "{} {}", field(g, "combat"), log(g));
    assert_eq!((field(g, "menu"), field(g, "combat"), hp(g)), ("defeated".into(), "off".into(), 0));
}
