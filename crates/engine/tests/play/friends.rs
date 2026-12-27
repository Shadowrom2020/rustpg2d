//! Attacking a friendly being, and what comes of it (0.46): no plain click attacks one, the key and an aimed attack or area
//! ask first and *Leave it* leaves everyone in peace; a villager turned hostile runs off the map and is back some hours later,
//! one who fights strikes back, one who *flees when hurt* does both; a standing low enough has them begin by themselves; a
//! giver's death cancels its quests, unless another gives them or the quest goes on without one.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::Nerve;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::quest::{QuestDef, QuestStatus, StepGoal};
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{click, hit_points, open, press, put, run, FOE, FRIEND};

fn start(name: &str) -> bool {
    crate::common::start(&format!("friends::{name}"), 960, 540, 1.0 / 20.0)
}

/// A room 32 wide with the hero (strong, 1000 hit points) at 4,6 and `V`, a commoner who runs, at 5,6 beside them.
/// Characters: `t_villager` (Flees), `t_smith` (FleesWhenHurt, 40 hit points), the test room's two.
fn room(tmp: &Scratch, map: impl FnOnce(&mut Map), project: impl FnOnce(&mut Project)) -> Game {
    let mut game = open(
        tmp,
        "friends",
        32,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, "t_villager", "V", 5, 6);
            let uid = m.alloc_uid();
            m.zones.push(Zone { uid, name: "far".into(), x: 29, y: 6, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: ZoneShape::default() });
            map(m);
        },
        |p| {
            for (id, nerve, hp) in [("t_villager", Nerve::Flees, 4), ("t_smith", Nerve::FleesWhenHurt, 40)] {
                let mut c = p.db.character(FRIEND).unwrap().clone();
                (c.id, c.name, c.nerve) = (id.into(), id[2..].into(), nerve);
                c.stats = Some(StatBlock { hp, ..rustpg_engine::srd::commoner() });
                p.db.characters.push(c);
            }
            let hero = p.config.player.clone();
            let c = p.db.characters.iter_mut().find(|c| c.id == hero).unwrap();
            c.stats = Some(StatBlock { abilities: Abilities([30, 30, 10, 20, 10, 10]), hp: 1000, ..Default::default() });
            project(p);
        },
    );
    hit_points(&mut game, 1000, 1000);
    // (It faces V: the key asks about who is in front.)
    run(&mut game, "face(\"player\", \"right\")", 2);
    game
}

fn log(g: &mut Game) -> String {
    g.turn_command("log 60")
}

/// Whose turn it is, once the player has one to play.
fn my_turn(g: &mut Game) {
    assert!(until(g, 4000, |g| (g.party_turn() && field(g, "react") == "-") || field(g, "combat") == "off"), "a turn of the player's: {}", g.status());
}

fn answer(g: &mut Game, which: &str) {
    let p = g.attack_answer_pos(which).unwrap_or_else(|| panic!("the question is open: {}", g.status()));
    click(g, p);
    frames(g, 2);
}

/// The one named `name` as `corpses=` and `turned=` see it.
fn dead(g: &Game, name: &str) -> bool {
    field(g, "corpses").contains(name)
}

/// The hero, whose attack begins a fight, kills `V` in it.
fn kill_v(g: &mut Game) {
    press(g, KeyCode::T);
    answer(g, "yes");
    for _ in 0..30 {
        if dead(g, "V") {
            break;
        }
        frames(g, 10);
        if g.turn_command("menu").starts_with("finish[") {
            g.turn_command("pick 0");
        } else if g.party_turn() {
            g.turn_command("attack V");
            frames(g, 5);
            if g.turn_command("menu").starts_with("finish[") {
                g.turn_command("pick 0");
            }
            g.turn_command("end");
        }
    }
    assert!(dead(g, "V"), "V is dead: {}\n{}", g.status(), log(g));
}

#[test]
fn a_click_never_attacks_a_friend_and_the_key_asks_first() {
    if !start("a_click_never_attacks_a_friend_and_the_key_asks_first") {
        return;
    }
    let tmp = Scratch::new("friends_ask");
    let mut game = room(&tmp, |_| {}, |_| {});
    let g = &mut game;
    let v = g.tile_to_screen(5.0, 6.0);
    for _ in 0..3 {
        click(g, v);
        frames(g, 5);
    }
    assert_eq!((field(g, "combat"), field(g, "attack_ask"), field(g, "turned")), ("off".into(), "-".into(), "-".into()), "a click never attacks: {}", g.status());

    // The key asks, with *Leave it* chosen; the world waits.
    press(g, KeyCode::T);
    assert_eq!(field(g, "attack_ask"), "V:leave", "{}", g.status());
    press(g, KeyCode::Enter);
    assert_eq!((field(g, "combat"), field(g, "attack_ask"), field(g, "turned")), ("off".into(), "-".into(), "-".into()), "Enter leaves it: {}", g.status());
    press(g, KeyCode::T);
    press(g, KeyCode::Escape);
    assert_eq!((field(g, "attack_ask"), field(g, "turned")), ("-".into(), "-".into()), "Esc leaves it");
    press(g, KeyCode::T);
    answer(g, "no");
    assert_eq!((field(g, "combat"), field(g, "attack_ask"), field(g, "turned")), ("off".into(), "-".into(), "-".into()), "the click on Leave it too");

    // Yes: hostile for a day, and the fight is on with the blow.
    press(g, KeyCode::T);
    press(g, KeyCode::Down);
    assert_eq!(field(g, "attack_ask"), "V:attack");
    press(g, KeyCode::Enter);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    assert!(field(g, "turned").starts_with("V:"), "{}", field(g, "turned"));
}

#[test]
fn a_villager_turned_hostile_runs_off_the_map_and_comes_back() {
    if !start("a_villager_turned_hostile_runs_off_the_map_and_comes_back") {
        return;
    }
    let tmp = Scratch::new("friends_flees");
    let mut game = room(
        &tmp,
        |m| {
            let who = m.entities.iter_mut().find(|e| e.name == "V").unwrap();
            who.triggers.push(Trigger { actions: vec![Action::SetFlag { name: "v_turned".into(), value: true }], ..Trigger::new(TriggerOn::TurnsHostile) });
        },
        |_| {},
    );
    let g = &mut game;
    // Calmed down at once, it is as if nothing had been; hostile again, it runs.
    run(g, "turn_hostile(\"V\")", 1);
    run(g, "calm_down(\"V\")", 3);
    assert_eq!(field(g, "turned"), "-", "{}", g.status());
    g.world.story.flags.remove("v_turned");
    run(g, "turn_hostile(\"V\")", 3);
    assert!(field(g, "turned").starts_with("V:flees"), "{}", field(g, "turned"));
    assert!(g.world.story.flags.contains("v_turned"), "its Turns hostile trigger ran");
    assert_eq!(field(g, "combat"), "off", "one who runs starts no fight");
    assert!(until(g, 1200, |g| field(g, "turned").starts_with("V:fled")), "it gets off the map: {}", g.status());
    assert_eq!(field(g, "combat"), "off");

    // The save says it is gone, and so does the map entered again; hours later it is back, still hostile; a day after the turn it has calmed down.
    g.save_game("quick").unwrap();
    let left: f64 = field(g, "turned").trim_start_matches("V:fled:").trim_end_matches('h').parse().unwrap();
    assert!((7.0..=8.0).contains(&left), "{left}");
    // (Far enough from its place: nobody appears before the party's eyes.)
    run(g, "teleport(\"friends\", \"far\")", 60);
    assert!(until(g, 200, |g| !g.fading()) && field(g, "turned").starts_with("V:fled"), "the map entered again: {}", g.status());
    run(g, "pass_time(9)", 40);
    assert!(!field(g, "turned").contains("fled"), "it is back: {}", g.status());
    run(g, "pass_time(16)", 40);
    assert_eq!(field(g, "turned"), "-", "calm again: {}", g.status());
}

#[test]
fn a_villager_attacked_flees_from_the_fight_and_a_fighter_strikes_back() {
    if !start("a_villager_attacked_flees_from_the_fight_and_a_fighter_strikes_back") {
        return;
    }
    let tmp = Scratch::new("friends_fight");
    // V has hit points for the first blow; G, of its faction and near, fights.
    let mut game = room(
        &tmp,
        |m| {
            put(m, EntityKind::Character, FRIEND, "G", 8, 6);
        },
        |p| {
            for c in p.db.characters.iter_mut().filter(|c| c.id == FRIEND || c.id == "t_villager") {
                c.faction = "t_folk".into();
                if c.id == "t_villager" {
                    c.stats.as_mut().unwrap().hp = 500;
                } else {
                    c.stats.as_mut().unwrap().attacks = vec![rustpg_engine::srd::StatAttack { name: "Club".into(), bonus: 40, dice: "1d4".into(), reach_ft: 5, ..Default::default() }];
                }
            }
            p.config.factions.list.push(rustpg_engine::factions::Faction { id: "t_folk".into(), name: "Folk".into(), ..Default::default() });
        },
    );
    let g = &mut game;
    press(g, KeyCode::T);
    answer(g, "yes");
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    g.turn_command("fast on");
    for _ in 0..30 {
        my_turn(g);
        if field(g, "turned").contains("V:fled") && run_ask(g, "player_hp()") < 1000 {
            break;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    let said = log(g);
    assert!(field(g, "turned").contains("V:fled"), "V ran: {}\n{said}", g.status());
    assert!(field(g, "turned").contains("G:hostile"), "G came to its help: {}", field(g, "turned"));
    assert!(field(g, "combat") != "off", "G fights on: {}", g.status());
    assert!(run_ask(g, "player_hp()") < 1000, "and strikes the hero: {said}");
}

#[test]
fn one_who_flees_when_hurt_fights_until_then() {
    if !start("one_who_flees_when_hurt_fights_until_then") {
        return;
    }
    let tmp = Scratch::new("friends_smith");
    let mut game = room(&tmp, |m| { put(m, EntityKind::Character, "t_smith", "S", 7, 6); }, |_| {});
    let g = &mut game;
    run(g, "turn_hostile(\"S\")", 10);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "whole, it comes for the party by itself: {}", g.status());
    assert!(!field(g, "turned").contains("S:flees"), "{}", field(g, "turned"));
    g.turn_command("fast on");
    my_turn(g);
    for _ in 0..30 {
        my_turn(g);
        if field(g, "combat") == "off" {
            break;
        }
        if run_ask(g, "hp_of(\"S\")") >= 20 {
            g.turn_command("attack S");
            frames(g, 3);
        }
        g.turn_command("end");
        frames(g, 2);
    }
    assert!(field(g, "turned").contains("S:fled"), "hurt, it runs: {}\n{}", g.status(), log(g));
    assert_eq!(field(g, "combat"), "off", "and the fight is over");
}

#[test]
fn an_area_over_a_friend_asks_and_no_spares_them() {
    if !start("an_area_over_a_friend_asks_and_no_spares_them") {
        return;
    }
    let tmp = Scratch::new("friends_area");
    let mut game = room(
        &tmp,
        |m| {
            m.entities.retain(|e| e.name != "V");
            put(m, EntityKind::Character, "t_villager", "V", 14, 6);
            put(m, EntityKind::Character, FOE, "F", 15, 6);
        },
        |p| {
            crate::multiattack::library_spells(p);
            for c in p.db.characters.iter_mut() {
                if c.id == "t_villager" {
                    (c.stats.as_mut().unwrap().hp, c.stats.as_mut().unwrap().speed_ft) = (900, 0);
                } else if c.id == FOE {
                    (c.stats.as_mut().unwrap().speed_ft, c.stats.as_mut().unwrap().initiative) = (0, Some(-60));
                }
            }
        },
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    g.world.hero.level = 9;
    run(g, "give_item(\"component-pouch\", 1); learn_spell(\"fireball\")", 3);
    run(g, "start_combat()", 3);
    assert!(until(g, 600, |g| field(g, "combat") != "off"), "{}", g.status());
    g.turn_command("fast on");
    my_turn(g);
    assert_eq!(g.turn_command("aim fireball 15 6"), "ok");
    frames(g, 2);
    press(g, KeyCode::Enter);
    assert_eq!(field(g, "attack_ask"), "V:leave", "the area lies over V: {}\n{}", g.status(), log(g));
    press(g, KeyCode::Enter);
    assert_eq!((field(g, "attack_ask"), field(g, "turned")), ("-".into(), "-".into()));
    assert!(!log(g).to_lowercase().contains("fireball"), "nothing was cast: {}", log(g));

    assert_eq!(g.turn_command("aim fireball 15 6"), "ok");
    frames(g, 2);
    press(g, KeyCode::Enter);
    answer(g, "yes");
    frames(g, 60);
    let said = log(g);
    assert!(said.to_lowercase().contains("fireball"), "it was cast: {said}");
    assert!(field(g, "turned").contains("V:"), "V is no friend any more: {}", g.status());
    assert!(run_ask(g, "hp_of(\"V\")") < 900, "and was hit: {said}");
}

fn run_ask(g: &mut Game, line: &str) -> i32 {
    crate::testroom::ask(g, line).trim().trim_start_matches("= ").parse().unwrap()
}

#[test]
fn a_fallen_standing_has_them_begin_the_fight_themselves() {
    if !start("a_fallen_standing_has_them_begin_the_fight_themselves") {
        return;
    }
    let tmp = Scratch::new("friends_standing");
    let mut game = room(
        &tmp,
        |m| {
            put(m, EntityKind::Character, FRIEND, "G", 9, 6);
        },
        |p| {
            for c in p.db.characters.iter_mut().filter(|c| c.id == FRIEND || c.id == "t_villager") {
                c.faction = "t_folk".into();
            }
            p.config.factions.list.push(rustpg_engine::factions::Faction { id: "t_folk".into(), name: "Folk".into(), ..Default::default() });
        },
    );
    let g = &mut game;
    run(g, "change_standing(\"t_folk\", -10)", 40);
    assert_eq!((field(g, "combat"), field(g, "turned")), ("off".into(), "-".into()), "not liked, but left alone: {}", g.status());
    run(g, "change_standing(\"t_folk\", -15)", 1);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "G attacks by itself: {}", g.status());
    let order = field(g, "combat");
    assert!(!order.contains('V') || field(g, "turned").contains("V:fle"), "V runs, it doesn't fight: {order}, {}", field(g, "turned"));
}

fn quest(id: &str, on: bool) -> QuestDef {
    let mut q = QuestDef { id: id.into(), title: id.to_uppercase(), giver: "V".into(), goes_on_without_giver: on, stages: vec!["Come back.".into()], ..Default::default() };
    q.steps = vec![rustpg_engine::quest::QuestStep { done: StepGoal::Talk { character: String::new(), lines: vec![], when: vec![], speaker: String::new() }, ..Default::default() }];
    q
}

#[test]
fn a_givers_death_cancels_its_quests() {
    if !start("a_givers_death_cancels_its_quests") {
        return;
    }
    let tmp = Scratch::new("friends_giver");
    let mut game = room(&tmp, |_| {}, |p| p.db.quests.extend([quest("t_open", false), quest("t_goes_on", true), quest("t_done", false), quest("t_new", false)]));
    let g = &mut game;
    run(g, "start_quest(\"t_open\"); start_quest(\"t_goes_on\"); start_quest(\"t_done\")", 3);
    run(g, "complete_quest(\"t_done\")", 3);
    kill_v(g);
    frames(g, 5);
    let status = |g: &Game, q: &str| g.world.story.quests.get(q).map(|p| p.status);
    assert_eq!(status(g, "t_open"), Some(QuestStatus::Cancelled), "{}", g.status());
    assert_eq!(status(g, "t_goes_on"), Some(QuestStatus::Active), "one marked to go on does");
    assert_eq!(status(g, "t_done"), Some(QuestStatus::Completed), "a finished one stays finished");
    assert!(g.status().contains("t_open:0:Cancelled"), "the status says it: {}", g.status());
    assert_eq!(crate::testroom::ask(g, "quest_cancelled(\"t_open\")").trim_start_matches("= "), "true");
    run(g, "start_quest(\"t_new\"); start_quest(\"t_open\")", 3);
    assert_eq!(status(g, "t_new").filter(|s| *s == QuestStatus::Active), None, "one not begun can't be begun any more");
    assert_eq!(status(g, "t_open"), Some(QuestStatus::Cancelled), "nor a cancelled one again");
    assert!(until(g, 200, |g| field(g, "combat") == "off"), "the fight is over with its only foe: {}", g.status());
    // By a script: the one its giver's death left open.
    run(g, "cancel_quest(\"t_goes_on\")", 3);
    assert_eq!(status(g, "t_goes_on"), Some(QuestStatus::Cancelled), "{}", g.status());
    // (Kept by a save: the strict reading refuses a field nobody reads.)
    g.save_game("quick").unwrap();
}
