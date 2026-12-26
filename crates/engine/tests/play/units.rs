//! Lengths and weights in the player's units (`lang::feet`, `pounds`): the example played in
//! English shows feet, switched to German the SRD's metric edition (5 ft = 1.5 m), the rules
//! still counting in feet.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

/// `units=` (`metric:"9 m"`).
fn units(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" units=").expect("units=");
    let rest = &status[at + 7..];
    // (The speed is quoted: it holds a space.)
    let end = rest.find("\" ").map_or(rest.len(), |i| i + 1);
    rest[..end].to_string()
}

#[test]
fn lengths_are_shown_in_the_languages_units() {
    if !crate::common::start("units::lengths_are_shown_in_the_languages_units", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("units");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let start = StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), lang: Some("en".into()), ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    // (What the test asks the engine for itself, a length in its units, is this game's.)
    let _in = game.put_in_place();
    assert!(until(&mut game, 400, |g| !g.fading()), "the village: {}", game.status());
    frames(&mut game, 2);
    // English: feet, as the rules count them.
    assert_eq!(units(&game), "imperial:\"30 ft\"");
    // German: metres by the SRD's metric edition, with its decimal comma; back in English, feet.
    game.set_language("de");
    frames(&mut game, 2);
    assert_eq!(units(&game), "metric:\"9 m\"");
    assert_eq!(rustpg_engine::lang::feet(5.0), "1,5 m");
    assert_eq!(rustpg_engine::lang::pounds(240.0), "120 kg");
    game.set_language("en");
    frames(&mut game, 2);
    assert_eq!(units(&game), "imperial:\"30 ft\"");
}
