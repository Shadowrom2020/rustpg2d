//! The example's intro (a *Map enter* trigger of the village that runs once) plays at the start of a
//! new game and never again: not when the party comes back by a portal, by the world map's travel,
//! nor when a save is loaded; nor after a start that plays a cut-scene instead of the map's *Map
//! enter* triggers (the editor's cut-scene preview, `--cutscene`; the world map's play tests start
//! so), where it played when the party came back to the village.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, RoadEncounters, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn settled(game: &mut Game, map: &str) {
    assert!(until(game, 2400, |g| field(g, "map") == map && !g.fading()), "{map} is entered: {}", game.status());
    frames(game, 5);
}

/// Whether the intro starts within two seconds.
fn intro_plays(game: &mut Game) -> bool {
    until(game, 40, |g| field(g, "cutscene") == "intro")
}

/// The example on a scratch copy (the coast road without its storm, no monsters on the way), with
/// the functions the test calls; `start` = a cut-scene played instead of the village's Map enter
/// triggers.
fn start(tmp: &Scratch, start: Option<&str>) -> Game {
    example_copy(&tmp.join("proj"));
    let script = "fn intro_quiet() {}\nfn intro_house() { teleport(\"house\", \"entrance\"); }\nfn intro_harbour() { travel_to(\"emberbrook_region\", \"harbour\"); }\nfn intro_village() { travel_to(\"emberbrook_region\", \"village\"); }\n";
    std::fs::write(tmp.join("proj/scripts/intro_test.rhai"), script).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    for w in &mut project.db.world_maps {
        w.routes.iter_mut().for_each(|r| r.events.clear());
    }
    let mut game = Game::new(project, StartOptions { title: false, cutscene: start.map(String::from), ..Default::default() }).expect("the game starts");
    game.set_road_encounters(RoadEncounters::Never);
    game
}

/// Into the house (a script's teleport), then out of its door (0.41: E at the door in front of the
/// spot one arrives at): the village entered again.
fn out_and_back_by_the_door(game: &mut Game) {
    game.run_script("intro_house");
    settled(game, "house");
    leave_by_the_door(game);
}

/// Out of the house by its door, just south of the spot one arrives at: turned to it (the closed door
/// stops the step), E goes through.
fn leave_by_the_door(game: &mut Game) {
    press(game, "down");
    press(game, "e");
    settled(game, "village");
}

/// To the harbour on the world map and back.
fn out_and_back_by_travel(game: &mut Game) {
    game.run_script("intro_harbour");
    assert!(until(game, 120, |g| g.world.journey.is_some()), "the journey starts: {}", game.status());
    settled(game, "harbour");
    game.run_script("intro_village");
    assert!(until(game, 120, |g| g.world.journey.is_some()), "the journey back starts: {}", game.status());
    settled(game, "village");
}

#[test]
fn the_villages_intro_plays_at_a_new_game_and_never_again() {
    if !crate::common::start("intro::the_villages_intro_plays_at_a_new_game_and_never_again", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("intro");
    let mut game = start(&tmp, None);
    settled(&mut game, "village");
    assert!(intro_plays(&mut game), "a new game opens with the intro: {}", game.status());
    // (Its lines and the welcome after it: E shows a line whole, the next E closes it.)
    for _ in 0..400 {
        if field(&game, "cutscene") == "-" && field(&game, "dialog") == "false" {
            break;
        }
        press(&mut game, "e");
        frames(&mut game, 10);
    }
    assert!(field(&game, "cutscene") == "-" && field(&game, "dialog") == "false", "the intro is over: {}", game.status());

    out_and_back_by_the_door(&mut game);
    assert!(!intro_plays(&mut game), "back through the door: no intro");
    out_and_back_by_travel(&mut game);
    assert!(!intro_plays(&mut game), "back from the harbour: no intro");
    // A game saved in the house, loaded, and the village entered from there.
    game.run_script("intro_house");
    settled(&mut game, "house");
    game.save_game("house").expect("saved in the house");
    game.finish_writes();
    leave_by_the_door(&mut game);
    game.load_game("house").expect("the save loads");
    settled(&mut game, "house");
    leave_by_the_door(&mut game);
    assert!(!intro_plays(&mut game), "a save loaded, the village entered: no intro");
}

#[test]
fn a_start_with_a_cutscene_instead_never_plays_the_intro() {
    if !crate::common::start("intro::a_start_with_a_cutscene_instead_never_plays_the_intro", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("intro_preview");
    let mut game = start(&tmp, Some("intro_quiet"));
    settled(&mut game, "village");
    assert!(!intro_plays(&mut game), "the cut-scene asked for, not the intro: {}", game.status());
    out_and_back_by_the_door(&mut game);
    assert!(!intro_plays(&mut game), "back through the door: no intro");
    out_and_back_by_travel(&mut game);
    assert!(!intro_plays(&mut game), "back from the harbour: no intro");
}

/// Space held through the intro fast forwards it: the world runs eight steps a frame, its lines show
/// whole and go on by themselves, and it is over within a few seconds (about thirty without it).
#[test]
fn space_held_fast_forwards_the_intro() {
    if !crate::common::start("intro::space_held_fast_forwards_the_intro", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("intro_fast");
    let mut game = start(&tmp, None);
    settled(&mut game, "village");
    assert!(intro_plays(&mut game), "a new game opens with the intro: {}", game.status());
    assert_eq!(field(&game, "fast"), "off", "no fast forward without Space: {}", game.status());
    // Without Space five seconds pass and the intro still plays (its first line waits for the player).
    frames(&mut game, 100);
    assert_eq!(field(&game, "cutscene"), "intro", "the intro waits without Space: {}", game.status());
    inject(&[KeyCode::Space], &[]);
    frames(&mut game, 2);
    assert_eq!(field(&game, "fast"), "on", "Space held: fast forward: {}", game.status());
    assert!(until(&mut game, 160, |g| field(g, "cutscene") == "-"), "with Space held the intro is over within eight seconds: {}", game.status());
    inject(&[], &[]);
    frames(&mut game, 2);
}

/// A save loaded right after a new game started (before its first frame ran the queued *Map
/// enter*): the new game's intro doesn't play on the loaded one. (The smallest save, in the
/// village: the intro hasn't run in it, so the queued event would have started it.)
#[test]
fn a_save_loaded_at_once_doesnt_play_the_new_games_intro() {
    if !crate::common::start("intro::a_save_loaded_at_once_doesnt_play_the_new_games_intro", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("intro_load");
    let mut game = start(&tmp, None);
    let minimal = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/saves/minimal.ron")).expect("the smallest save");
    let save = minimal.replace("player_pos: (100.0, 200.0)", "player_pos: (720.0, 560.0)");
    assert!(save.contains("current_map: \"village\"") && save.contains("(720.0, 560.0)"));
    std::fs::create_dir_all(tmp.join("proj/saves")).unwrap();
    std::fs::write(tmp.join("proj/saves/before.ron"), save).unwrap();
    game.load_game("before").expect("the save loads");
    settled(&mut game, "village");
    assert!(!intro_plays(&mut game), "the loaded game has no intro: {}", game.status());
}
