//! One who can't die (`CharacterDef::cannot_die`, 0.46) is spared by whatever would kill it, its *Would have died* event runs, and
//! the questions before a blow know it; *Send home* takes a character out of the fight to a spot of another map, where it stays until
//! its hour; and sleep that would be no long rest says so before anybody lies down.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::spell_pieces::{my_turn, next_turn, room_with};
use crate::testroom::{ask, hit_points, list, open, press, put, run, text, FRIEND};

fn start(name: &str) -> bool {
    crate::common::start(&format!("undying_and_rest::{name}"), 640, 360, 1.0 / 20.0)
}

/// Counts in the variable `spared`.
fn counts() -> Trigger {
    Trigger { actions: vec![Action::SetVar { name: "spared".into(), op: VarOp::Add, value: 1 }], ..Trigger::new(TriggerOn::WouldHaveDied) }
}

fn spared(g: &mut Game) -> String {
    ask(g, "get_var(\"spared\")")
}

/// A meadow with the hero at 4,6 and `E`, an elder of 12 hit points who can't die, at 5,6; next door a cottage with a spawn point
/// `hearth` and a bed `elders_bed`.
fn elders(tmp: &Scratch, more: impl FnOnce(&mut Project)) -> Game {
    let mut game = open(
        tmp,
        "elders",
        24,
        (4, 6),
        |m| {
            put(m, EntityKind::Character, "t_elder", "E", 5, 6);
            m.entities.last_mut().unwrap().triggers.push(counts());
            let uid = m.alloc_uid();
            m.zones.push(Zone { uid, name: "gate".into(), x: 12, y: 9, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: ZoneShape::default() });
            let mut home = Map::new("cottage", 12, 12);
            let wood = home.material_value("grass").unwrap();
            home.ground.paint_rect((0.0, 0.0), (12.0 * 32.0, 12.0 * 32.0), wood);
            put(&mut home, EntityKind::Prop, "bed", "elders_bed", 6, 5);
            let uid = home.alloc_uid();
            home.zones.push(Zone { uid, name: "hearth".into(), x: 9, y: 9, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: ZoneShape::default() });
            rustpg_engine::map::io::save(&home, &tmp.join("proj/maps/cottage.map")).unwrap();
        },
        |p| {
            let mut c = p.db.character(FRIEND).unwrap().clone();
            (c.id, c.name, c.cannot_die) = ("t_elder".into(), "Elder".into(), true);
            c.stats = Some(StatBlock { hp: 12, ..rustpg_engine::srd::commoner() });
            p.db.characters.push(c);
            let hero = p.config.player.clone();
            let c = p.db.characters.iter_mut().find(|c| c.id == hero).unwrap();
            c.stats = Some(StatBlock { abilities: Abilities([30, 30, 10, 20, 10, 10]), hp: 1000, ..Default::default() });
            more(p);
        },
    );
    hit_points(&mut game, 1000, 1000);
    run(&mut game, "set_var(\"spared\", 0); face(\"player\", \"right\")", 2);
    game
}

/// The hit points of `name` in `status` (`-Gob:290/300`), 0 when it isn't in the fight.
fn hp_of(g: &Game, name: &str) -> i32 {
    g.status().split_whitespace().find_map(|w| w.split_once(&format!("{name}:")).and_then(|(_, r)| r.split('/').next()?.parse().ok())).unwrap_or(0)
}

#[test]
fn nothing_kills_one_who_cannot_die() {
    if !start("nothing_kills_one_who_cannot_die") {
        return;
    }
    let tmp = Scratch::new("undying");
    let mut game = elders(&tmp, |_| {});
    let g = &mut game;
    // The question before a blow at a friend: no death to pay for.
    press(g, KeyCode::T);
    let notes = g.attack_ask_text();
    assert!(notes.iter().any(|n| n.contains("can't be killed")) && !notes.iter().any(|n| n.contains("death costs")), "{notes:?}");
    press(g, KeyCode::Escape);
    // Six levels of exhaustion kill anybody else: five stay.
    run(g, r#"apply_condition("E", "exhaustion", 0, #{ level: 6 })"#, 5);
    assert_eq!((spared(g).as_str(), field(g, "corpses").contains('E')), ("1", false), "{}", g.status());
    frames(g, 30);
    // "Defeat all enemies", when it is one.
    run(g, r#"turn_hostile("E")"#, 1);
    run(g, "defeat_enemies()", 5);
    assert_eq!((spared(g).as_str(), field(g, "corpses").contains('E')), ("2", false), "{}", g.status());
    assert!(g.named_entity_tile("E").is_some());
}

#[test]
fn a_blow_and_a_power_word_leave_it_on_one_hit_point() {
    if !start("a_blow_and_a_power_word_leave_it_on_one_hit_point") {
        return;
    }
    let tmp = Scratch::new("undying_fight");
    let mut game = room_with(&tmp, "wizard", 17, &["power-word-kill", "fire-bolt"], 100, |p| {
        crate::monster_tricks::held(p);
        let c = p.db.characters.iter_mut().find(|c| c.id == "giant-rat").unwrap();
        c.cannot_die = true;
        c.triggers = vec![counts()];
        let s = c.stats.as_mut().unwrap();
        (s.hp, s.ac) = (30, 1);
    });
    let g = &mut game;
    my_turn(g);
    // "if the target has 100 Hit Points or fewer, it dies": not this one.
    assert_eq!(g.turn_command("cast power-word-kill RatA"), "ok");
    frames(g, 30);
    assert_eq!((hp_of(g, "RatA"), field(g, "corpses").contains("Rat")), (1, false), "{}", g.turn_command("log 20"));
    assert_eq!(g.world.story.vars.get("spared"), Some(&1));
    assert!(g.turn_command("log 20").contains("stays on 1 hit point"), "{}", g.turn_command("log 20"));
    // A spell's damage, again and again.
    for _ in 0..6 {
        next_turn(g);
        assert_eq!(g.turn_command("cast fire-bolt RatA"), "ok");
        frames(g, 30);
        assert_eq!(hp_of(g, "RatA"), 1, "{}", g.turn_command("log 20"));
    }
    assert!(field(g, "combat") != "off", "it still fights");
}

#[test]
fn one_sent_home_leaves_the_fight_and_is_back_at_its_hour() {
    if !start("one_sent_home_leaves_the_fight_and_is_back_at_its_hour") {
        return;
    }
    let tmp = Scratch::new("sent_home");
    let mut game = elders(&tmp, |p| {
        // What content makes of it: struck down, it is carried home until seven.
        let c = p.db.characters.iter_mut().find(|c| c.id == "t_elder").unwrap();
        c.triggers = vec![Trigger { actions: vec![Action::SendHome { target: "self".into(), map: "cottage".into(), spot: "elders_bed".into(), until: Some(7.0), heal: true, calm: true }], ..Trigger::new(TriggerOn::WouldHaveDied) }];
    });
    let g = &mut game;
    g.world.clock.hour = 14.0;
    press(g, KeyCode::T);
    press(g, KeyCode::Down);
    press(g, KeyCode::Enter);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    for _ in 0..20 {
        if field(g, "waiting") != "-" {
            break;
        }
        if g.party_turn() {
            assert!(!g.turn_command("menu").starts_with("finish["), "nobody asks to kill or knock out one who can't die");
            g.turn_command("attack E");
            frames(g, 20);
            g.turn_command("end");
        }
        frames(g, 20);
    }
    let waiting = field(g, "waiting");
    assert!(waiting.starts_with("Elder@cottage:elders_bed(home:"), "{waiting} {}", g.status());
    // The fight has nobody left to fight, and nobody died.
    assert!(until(g, 300, |g| field(g, "combat") == "off"), "{}", g.status());
    assert_eq!((field(g, "corpses").contains('E'), field(g, "turned"), spared(g)), (false, "-".into(), "1".into()), "{}", g.status());
    assert!(!field(g, "npcs").contains("\"E:"), "gone from the meadow: {}", field(g, "npcs"));
    // Saved and loaded it is still away; at home it lies in its bed.
    g.save_game("away").unwrap();
    g.load_game("away").unwrap();
    assert!(until(g, 300, |g| !g.fading() && field(g, "map") == "elders"));
    assert_eq!(field(g, "waiting").split('(').next(), Some("Elder@cottage:elders_bed"));
    run(g, r#"teleport("cottage", "hearth")"#, 5);
    assert!(until(g, 300, |g| !g.fading() && field(g, "map") == "cottage"), "{}", g.status());
    frames(g, 10);
    let at = g.named_entity_tile("E").expect("the elder is at home");
    assert!((at.0 - 6.0).abs() < 1.6 && (at.1 - 5.0).abs() < 1.6, "in its bed: {at:?}");
    assert_eq!(ask(g, r#"hp_of("E")"#), "12", "healed");
    // Its hour comes: it goes on with its day where it belongs.
    run(g, "pass_time(17.5)", 10);
    assert_eq!((field(g, "waiting").as_str(), g.named_entity_tile("E").is_some()), ("-", false), "{}", g.status());
    run(g, r#"teleport("elders", "gate")"#, 5);
    assert!(until(g, 300, |g| !g.fading() && field(g, "map") == "elders"), "{}", g.status());
    let at = g.named_entity_tile("E").expect("the elder is back");
    assert!((at.0 - 5.0).abs() < 1.1 && (at.1 - 6.0).abs() < 1.1, "{at:?}");
}

#[test]
fn a_night_that_is_no_long_rest_is_said_before() {
    if !start("a_night_that_is_no_long_rest_is_said_before") {
        return;
    }
    let tmp = Scratch::new("no_long_rest");
    let mut game = open(&tmp, "camp", 16, (4, 6), |_| {}, |p| p.config.rules.camp_item.clear());
    let g = &mut game;
    hit_points(g, 5, 40);
    g.world.clock.hour = 10.0;
    assert_eq!(ask(g, "hours_until_long_rest()"), "0.0");
    // A long rest that ended five hours ago: eleven more of the sixteen.
    g.world.person.last_long_rest = Some(g.world.total_hours() - 5.0);
    let hours: f64 = ask(g, "hours_until_long_rest()").parse().unwrap();
    assert!((10.9..=11.0).contains(&hours), "{hours}");
    let asked = |g: &mut Game, left: u32| {
        assert!(g.bar_pick_entry("rest"), "{}", g.status());
        frames(g, 2);
        let rows = g.status().split("open=rest[").nth(1).unwrap_or_default().split(']').next().unwrap_or_default().to_string();
        let k = rows.split('|').position(|r| r.contains("camp")).unwrap_or_else(|| panic!("Make camp: {rows}"));
        assert!(g.bar_pick_row(k), "{rows}");
        frames(g, 60);
        assert!(text(g, "dialog_text").contains(&format!("no long rest is possible for another {left} hours")), "{}", g.status());
        assert_eq!(list(g, "dialog_options"), ["Sleep anyway", "Short rest", "Not now"], "{}", g.status());
    };
    let now = g.world.total_hours();
    // *Not now*: nothing, no time gone.
    asked(g, 11);
    press(g, KeyCode::Down);
    press(g, KeyCode::Down);
    press(g, KeyCode::E);
    frames(g, 20);
    assert!(g.world.total_hours() - now < 0.2 && field(g, "rest").starts_with("closed"), "{}", g.status());
    // A short rest: its window.
    asked(g, 11);
    press(g, KeyCode::Down);
    press(g, KeyCode::E);
    frames(g, 20);
    assert!(field(g, "rest").starts_with("short"), "{}", field(g, "rest"));
    press(g, KeyCode::Escape);
    frames(g, 10);
    // (An hour went by with it.) Sleep anyway: eight hours, and nothing more.
    let (now, hp) = (g.world.total_hours(), g.world.hero.hp);
    asked(g, 10);
    press(g, KeyCode::E);
    assert!(until(g, 600, |g| g.world.total_hours() - now > 7.9 && !g.fading()), "{}", g.status());
    assert_eq!(g.world.hero.hp, hp, "healed nothing");
}
