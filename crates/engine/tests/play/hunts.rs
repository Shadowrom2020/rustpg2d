//! Hunting outside fights (`runtime/ai.rs`), in a room with a wall across it and a way round the wall's end: what an enemy
//! notices and doesn't, how it goes after one that runs behind the wall, loses it and goes home, and how a watchman whose
//! schedule keeps him at his post runs to where he is called and back. Read from `ai=` and where everyone stands.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::{EntityKind, ScheduleStop};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, list, put, run, FOE, FRIEND};

/// A stone wall along column 12 from the top edge down to row 7: the way round is below it.
fn wall(m: &mut Map) {
    let def = m.decor_slot("grey_stone_wall");
    for y in 0..=7 {
        m.decor.push(Decor { def, x: 12 * 32 + 16, y: (y + 1) * 32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    }
}

fn tile(g: &Game, name: &str) -> (i32, i32) {
    let (x, y) = g.named_entity_tile(name).unwrap_or_else(|| panic!("no {name}"));
    (x.floor() as i32, y.floor() as i32)
}

/// What the character of definition `def` is doing (`ai=`), "" when it hunts nobody.
fn doing(g: &Game, def: &str) -> String {
    list(g, "ai").iter().find_map(|a| a.strip_prefix(&format!("{def}:")).map(|a| a.split('@').next().unwrap_or("").to_string())).unwrap_or_default()
}

/// The foes see ten tiles, go fourteen from home and walk slower than the runner.
fn slow_foes(p: &mut Project) {
    for c in p.db.characters.iter_mut().filter(|c| c.id == FOE || c.id == FRIEND) {
        c.speed = if c.id == FOE { 45.0 } else { 90.0 };
        if c.id == FOE {
            c.behavior = Behavior::Chase { sight: 10.0, leash: 14.0, flee_below: 0.0, keep_distance: 0.0, group: false, alert: 0.0 };
        }
    }
}

#[test]
fn an_enemy_chases_round_a_wall_and_goes_home_when_its_prey_is_lost() {
    if !crate::common::start("hunts::an_enemy_chases_round_a_wall_and_goes_home_when_its_prey_is_lost", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hunts_wall");
    let mut game = testroom::open(
        &tmp,
        "wallroom",
        40,
        (37, 1),
        |m| {
            wall(m);
            put(m, EntityKind::Character, FOE, "Foe", 5, 5);
            // (The runner stands before the wall until noon, then goes round it to the room's far side.)
            put(m, EntityKind::Character, FRIEND, "Runner", 9, 5);
            m.entities.last_mut().unwrap().schedule = vec![ScheduleStop::new(0.0, 9, 5), ScheduleStop::new(12.0, 28, 3)];
        },
        slow_foes,
    );
    let g = &mut game;
    // Seen: it closes in and stands before its prey (there is no fight without the party).
    assert!(until(g, 60, |g| doing(g, FOE) == "hunting" && tile(g, "Foe").0 >= 7), "{:?}", list(g, "ai"));
    frames(g, 40);
    assert_eq!((tile(g, "Foe"), field(g, "combat")), ((8, 5), "off".into()));
    // Noon: the runner goes. The foe follows round the wall's end, never through it.
    run(g, "set_hour(12)", 1);
    let mut way = Vec::new();
    let back = until_seen(g, 600, &mut way, |g| doing(g, FOE) == "returning");
    assert!(back, "it never gave up: {way:?}");
    assert!(way.iter().any(|t| *t == (12, 8)) && !way.iter().any(|t| t.0 == 12 && t.1 < 8), "{way:?}");
    // Fourteen tiles from home it gives up, though its prey stands in the open, and walks the same way back to its post.
    let far = tile(g, "Foe");
    assert!((18..=20).contains(&far.0), "{far:?}");
    let mut way = Vec::new();
    assert!(until_seen(g, 800, &mut way, |g| doing(g, FOE).is_empty()), "{way:?}");
    assert_eq!(tile(g, "Foe"), (5, 5), "{way:?}");
    assert!(way.contains(&(12, 8)) || way.contains(&(12, 9)), "{way:?}");

    // Seen once more and gone in a moment: it looks where it saw the runner last, and calms down there.
    run(g, r#"stop_schedule("Runner"); place("Runner", 11, 9)"#, 10);
    assert_eq!(doing(g, FOE), "hunting");
    run(g, r#"set_active("Runner", false)"#, 1);
    assert_eq!(doing(g, FOE), "hunting", "it remembers");
    let mut n = 0;
    while doing(g, FOE) == "hunting" && n < 200 {
        frames(g, 1);
        n += 1;
    }
    assert!((60..=85).contains(&n), "four seconds of memory: {n} frames");
    assert_ne!(tile(g, "Foe"), (5, 5), "it went to look");

    // The hero: unseen behind the wall eight tiles off, noticed round its end. That is a fight.
    run(g, r#"place("Foe", 6, 5); place("player", 14, 5)"#, 60);
    assert_eq!((doing(g, FOE).as_str(), field(g, "combat").as_str()), ("", "off"), "the wall hides the hero");
    run(g, r#"place("player", 13, 10)"#, 5);
    assert!(until(g, 60, |g| field(g, "combat") != "off"), "{:?}", list(g, "ai"));
}

/// Frames until `done` (at most `n`), with every tile the foe comes over in `way`.
fn until_seen(g: &mut Game, n: usize, way: &mut Vec<(i32, i32)>, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..n {
        frames(g, 1);
        let t = tile(g, "Foe");
        if way.last() != Some(&t) {
            way.push(t);
        }
        if done(g) {
            return true;
        }
    }
    false
}

#[test]
fn a_watchman_is_called_from_his_scheduled_post_and_goes_back_to_it() {
    if !crate::common::start("hunts::a_watchman_is_called_from_his_scheduled_post_and_goes_back_to_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hunts_watch");
    let mut game = testroom::open(
        &tmp,
        "watchroom",
        40,
        (37, 1),
        |m| {
            wall(m);
            put(m, EntityKind::Character, FOE, "Foe", 5, 5);
            m.entities.last_mut().unwrap().schedule = vec![ScheduleStop::new(0.0, 5, 5), ScheduleStop::new(12.0, 5, 9)];
            put(m, EntityKind::Character, FOE, "Chief", 17, 4);
            m.triggers.push(Trigger { actions: vec![Action::RushTo { target: "Foe".into(), to: "Chief".into() }], ..Trigger::new(TriggerOn::Hour { hour: 18.0 }) });
        },
        slow_foes,
    );
    let g = &mut game;
    // Noon: the next stop of his day.
    run(g, "set_hour(12)", 1);
    assert!(until(g, 200, |g| tile(g, "Foe") == (5, 9)), "{:?}", tile(g, "Foe"));
    // Six in the evening: called, he runs round the wall to his chief.
    run(g, "set_hour(17.99)", 1);
    let mut way = Vec::new();
    let near = |g: &Game| (tile(g, "Foe").0 - 17).abs() <= 1 && (tile(g, "Foe").1 - 4).abs() <= 1;
    let there = until_seen(g, 700, &mut way, near);
    assert!(there, "{} {way:?}", field(g, "time"));
    assert!(way.iter().any(|t| t.0 == 12 && t.1 >= 8), "{way:?}");
    // Nobody to fight there: back to the post of the hour.
    let home = until_seen(g, 700, &mut way, |g| tile(g, "Foe") == (5, 9));
    assert!(home, "{:?} {way:?}", list(g, "ai"));
}
