//! Spawners count their *After time* in minutes of the game's clock and bring nobody back while a
//! fight runs (`runtime/spawner.rs`): a giant rat of a spawner (an hour) defeated at a fight's
//! start stays gone through the fight's rounds, and through an hour and a half put on the clock
//! while the fight runs; when the fight is over it is back at once, in its zone, not beside the
//! hero. On a scratch copy of the example with a test room: the hero (hit points enough for the
//! fight), a wolf that keeps the fight going and the rat's den out of its reach.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::{Map, Respawn, Zone, ZoneKind};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The fight's round and whose turn it is, from `combat=` (`R:WHO:…`).
fn round(game: &Game) -> (u32, String) {
    let c = field(game, "combat");
    let mut parts = c.split(':');
    (parts.next().and_then(|r| r.parse().ok()).unwrap_or(0), parts.next().unwrap_or_default().to_string())
}

/// Plays the fight on to round `to` (the hero ends each of their turns; the wolf's AI plays its own).
fn play_to(game: &mut Game, to: u32) {
    for _ in 0..40_000 {
        let (r, who) = round(game);
        if r >= to || field(game, "combat") == "off" {
            break;
        }
        if who == "player" {
            game.turn_command("end");
        }
        frames(game, 1);
    }
}

#[test]
fn a_spawner_counts_the_clock_and_brings_nobody_back_during_a_fight() {
    if !crate::common::start("respawn::a_spawner_counts_the_clock_and_brings_nobody_back_during_a_fight", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("respawn");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("respawntest", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut wolf = EntityInstance::new(uid, EntityKind::Character, "wolf", 2.0 * 32.0 + 16.0, 10.0 * 32.0 + 31.0);
    wolf.name = "Wolf".into();
    m.entities.push(wolf);
    let uid = m.alloc_uid();
    let kind = ZoneKind::Spawner { character: "giant-rat".into(), count: 1, respawn: Respawn::After { minutes: 60.0 } };
    m.zones.push(Zone { uid, name: "den".into(), x: 10, y: 3, w: 3, h: 3, kind, triggers: vec![], loot: None, shape: Default::default() });
    rustpg_engine::map::io::save(&m, &root.join("maps/respawntest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"respawntest\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 10.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The clock stands outside fights here: only the rounds and the test move it.)
    project.config.day_minutes = 0.0;
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "respawntest" && !g.fading()), "the test room: {}", game.status());
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    assert!(game.spawner_status().starts_with("den 1/1 (0 pending"), "the rat is in its den: {}", game.spawner_status());

    // A fight; the rat falls at once, the wolf fights on.
    game.console_command("start_combat(); damage_area(11, 4, 2.5, 200)");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off" && g.spawner_status().starts_with("den 0/1 (1 pending")), "a fight, the rat down: {} / {}", field(&game, "combat"), game.spawner_status());
    game.turn_command("fast on");
    let first = round(&game).0;
    play_to(&mut game, first + 5);
    assert_eq!(round(&game).0, first + 5, "five rounds: {}", field(&game, "combat"));
    assert!(game.spawner_status().starts_with("den 0/1 (1 pending"), "half a minute of rounds: not back: {}", game.spawner_status());
    // An hour and a half on the clock while the fight runs: due, but nobody comes back during it.
    game.advance_time(1.5);
    frames(&mut game, 20);
    assert_ne!(field(&game, "combat"), "off", "the fight runs on");
    assert!(game.spawner_status().starts_with("den 0/1 (1 pending"), "nobody back during the fight: {}", game.spawner_status());

    // The fight over: the rat is back at once, in its den, not beside the hero.
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 600, |g| field(g, "combat") == "off"), "the fight is over: {}", field(&game, "combat"));
    assert!(until(&mut game, 60, |g| g.spawner_status().starts_with("den 1/1 (0 pending")), "back after the fight: {}", game.spawner_status());
    let (rx, ry) = game.nearest_enemy_tile().expect("the rat is back");
    assert!((10.0..13.0).contains(&rx) && (3.0..6.0).contains(&ry), "in its den: {rx},{ry}");
}
