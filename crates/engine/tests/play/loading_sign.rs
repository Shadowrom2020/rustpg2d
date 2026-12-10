//! The sign on a long map change's black (0.41, `runtime/loadsign.rs`): the map's name and a moving
//! mark fade in once the screen has stayed black longer than the project says, and fade out with
//! the black; a map ready sooner shows none, and the project's setting turns it off. Pinned without
//! clocks: frames of a fixed step, the black held back as `RUSTPG_ARRIVAL_HOLD` holds it.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, Scratch};

/// A field of the status line (`loading_sign=-`).
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    status.split(' ').find_map(|f| f.strip_prefix(&format!("{name}="))).unwrap_or_default().to_string()
}

/// How much of the sign shows (0 for `-`) and the map it names.
fn sign(game: &Game) -> (String, f32) {
    let s = field(game, "loading_sign");
    match s.rsplit_once(':') {
        Some((map, a)) => (map.to_string(), a.parse().unwrap_or(0.0)),
        None => (String::new(), 0.0),
    }
}

/// Frames (of a twentieth of a second) through a map change to `to`, until its fade-in is over:
/// for each, how long the screen had been black when it began (None outside the black), the
/// sign and the map.
fn change(game: &mut Game, to: &str) -> Vec<(usize, (String, f32), String)> {
    game.console_command(&format!("teleport {to} start"));
    let mut seen = Vec::new();
    for k in 0..200 {
        frames(game, 1);
        seen.push((k, sign(game), field(game, "map")));
        if field(game, "map") == to && sign(game).1 == 0.0 && k > 10 {
            break;
        }
    }
    seen
}

#[test]
fn a_long_black_shows_the_maps_name_and_a_short_one_nothing() {
    if !crate::common::start("loading_sign::a_long_black_shows_the_maps_name_and_a_short_one_nothing", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("loading_sign");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    assert_eq!((project.config.loading_sign.shown, project.config.loading_sign.after), (true, 0.5), "on by default, after half a second");
    let start = StartOptions { map: Some("tavern".into()), spawn: Some("start".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    frames(&mut game, 5);
    assert_eq!(field(&game, "loading_sign"), "-");

    // Held 1.5 s black: the fade-out takes 5 frames, the sign starts after 10 more (0.5 s) and is
    // whole 6 frames later (0.3 s); the map is entered at 1.5 s and the sign fades with the black.
    game.hold_arrival(1.5);
    let seen = change(&mut game, "village");
    let first = seen.iter().find(|(_, (_, a), _)| *a > 0.0).map(|(k, ..)| *k).expect("the sign shows");
    assert!((15..=17).contains(&first), "the sign fades in after half a second of black: frame {first} of {seen:?}");
    assert!(seen.iter().all(|(_, (map, a), _)| *a == 0.0 || map == "village"), "it names the map ahead: {seen:?}");
    let whole = seen.iter().find(|(_, (_, a), _)| *a >= 0.99).map(|(k, ..)| *k).expect("it shows whole");
    assert!(whole <= first + 7, "whole within 0.3 s: {whole}");
    let entered = seen.iter().find(|(_, _, m)| m == "village").map(|(k, ..)| *k).expect("the village is entered");
    assert!((33..=37).contains(&entered), "the black held 1.5 s: entered at frame {entered}");
    assert!(seen[entered].1 .1 > 0.0, "still shown as the map is entered: {:?}", seen[entered]);
    let gone = seen.iter().skip(entered).find(|(_, (_, a), _)| *a == 0.0).map(|(k, ..)| *k).expect("it goes with the black");
    assert!(gone <= entered + 6, "gone with the fade-in (0.25 s): {gone}");
    assert!(seen.windows(2).skip(entered).all(|w| w[1].1 .1 <= w[0].1 .1), "it only fades out once the map is entered: {seen:?}");

    // Ready sooner (the tavern, kept in the cache, no hold): no sign at all.
    game.hold_arrival(0.0);
    let seen = change(&mut game, "tavern");
    assert!(seen.iter().all(|(_, (_, a), _)| *a == 0.0), "a quick change shows none: {seen:?}");

    // Turned off in the project: none, however long the black.
    game.project.config.loading_sign.shown = false;
    game.hold_arrival(1.5);
    let seen = change(&mut game, "village");
    assert!(seen.iter().any(|(_, _, m)| m == "village"), "the village is entered");
    assert!(seen.iter().all(|(_, (_, a), _)| *a == 0.0), "turned off: none: {seen:?}");
}
