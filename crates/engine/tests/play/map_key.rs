//! The map screen's key (`runtime/parchment.rs`): on the example's village, with room beside the
//! map, it lists the symbols drawn on it in the symbol picture's order and the player's pin, a
//! quest's flag once a quest leads somewhere here.

use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, key_from_name};
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

/// `worldmap=` whole (`{open zoom=… key=…}`: it holds spaces).
fn worldmap(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" worldmap={").expect("worldmap=");
    let rest = &status[at + 10..];
    rest[..rest.find('}').map_or(rest.len(), |i| i + 1)].to_string()
}

fn key(game: &Game) -> String {
    let w = worldmap(game);
    w.split(' ').find_map(|f| f.strip_prefix("key=")).map(|k| k.trim_end_matches('}').to_string()).unwrap_or_default()
}

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The example's village (no intro), M pressed: the map screen, its key.
fn map_screen(tmp: &Scratch) -> Game {
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/key_test.rhai"), "fn key_quiet() {}\nfn key_quest() { start_quest(\"strange_lights\"); }\n").unwrap();
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let start = StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), cutscene: Some("key_quiet".into()), ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    assert!(until(&mut game, 400, |g| !g.fading()), "the village: {}", game.status());
    frames(&mut game, 5);
    press(&mut game, "m");
    assert!(until(&mut game, 120, |g| worldmap(g).starts_with("{open") && key(g) != "-"), "the map screen with its key: {}", worldmap(&game));
    game
}

#[test]
fn the_map_screen_has_a_key_of_its_symbols() {
    if !crate::common::start("map_key::the_map_screen_has_a_key_of_its_symbols", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("map_key");
    let mut game = map_screen(&tmp);
    // (The village's trees, bushes, rocks, well, signposts, statue, graves, watchtower, mill, stalls.)
    assert_eq!(key(&game), "tree,conifer,bush,rock,well,sign,landmark,grave,tower,windmill,stall,you");
    // A quest that leads somewhere from here: its flag in the key.
    press(&mut game, "m");
    game.run_script("key_quest");
    frames(&mut game, 10);
    press(&mut game, "m");
    assert!(until(&mut game, 120, |g| key(g).ends_with(",you,quest")), "the quest's flag: {}", worldmap(&game));
}
