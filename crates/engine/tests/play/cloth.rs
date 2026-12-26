//! Long clothes in play (0.46): the hero's robe moves while the hero walks and swings on after a stop, hangs still on one who stands
//! (indoors: no wind), and is hanging already when a map is entered.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// How fast the hero's cloth swings (`cloth=FULL+LIGHT+HELD:SWING`).
fn swing(game: &Game) -> Option<f32> {
    field(game, "cloth").rsplit(':').next().and_then(|s| s.parse().ok())
}

/// The fastest it swings in the next `n` frames.
fn most(game: &mut Game, n: usize) -> f32 {
    (0..n).fold(0.0, |most, _| {
        frames(game, 1);
        swing(game).unwrap_or(0.0).max(most)
    })
}

#[test]
fn a_robe_moves_with_a_walker_and_hangs_still_on_one_who_stands() {
    if !crate::common::start("cloth::a_robe_moves_with_a_walker_and_hangs_still_on_one_who_stands", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("cloth");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    assert_eq!(swing(&game), None, "nothing long is worn: {}", field(&game, "cloth"));
    game.console_command("equip(\"player\", \"robes\")");
    assert!(until(&mut game, 120, |g| swing(g).is_some()), "the robe is a sheet of cloth: {}", field(&game, "cloth"));
    frames(&mut game, 240);
    // (No more than the figure's own breathing and shifting of its weight.)
    let still = most(&mut game, 60);
    assert!(still < 0.25, "a standing hero's robe hangs still: {still}");
    // Walking (whichever way there is room), the cloth moves, and moves on after the stop.
    let at = |g: &Game| field(g, "tile");
    let (from, mut walked) = (at(&game), false);
    let mut fastest = 0.0f32;
    for way in ["left", "right", "up", "down"] {
        let key = key_from_name(way).unwrap();
        inject(&[key], &[key]);
        for _ in 0..25 {
            frames(&mut game, 1);
            fastest = fastest.max(swing(&game).unwrap());
            walked |= at(&game) != from;
            inject(&[key], &[]);
        }
    }
    inject(&[], &[]);
    assert!(walked, "the hero walked");
    assert!(fastest > 0.8, "a walker's robe moves: {fastest}");
    frames(&mut game, 6);
    let on = most(&mut game, 3);
    assert!(on > still * 1.5, "it swings on after the stop: {on} against {still}");
    frames(&mut game, 240);
    let rest = most(&mut game, 60);
    assert!(rest < 0.25, "and comes to rest: {rest}");
    // Seated for long, the lap lies still too.
    game.console_command("move_route(\"player\", [\"anim sit 8\"], #{wait: false})");
    frames(&mut game, 240);
    let lap = most(&mut game, 60);
    assert!(field(&game, "cloth").contains(':') && lap < 0.8, "a sitter's lap lies still: {lap}");
    frames(&mut game, 240);
    // Another map entered: hanging from the first frame, not falling into place.
    game.console_command("teleport tavern start");
    assert!(until(&mut game, 600, |g| field(g, "map") == "tavern"), "{}", field(&game, "map"));
    let first = most(&mut game, 60);
    assert!(first < 0.3, "the robe hangs already: {first}");
}
