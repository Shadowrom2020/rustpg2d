//! Someone lying in a bed is reached from beside the bed, not only from beside their feet (0.41,
//! *Interiors*): in the example's crier's cottage Oswin sleeps at night with his feet at the bed's
//! foot (where the schedule puts him, `lie@1,5`). The hero stands north of the bed's head, between
//! the bed and a candle stand, a pocket with no way out by the planner's tiles. A right-click on
//! Oswin talks to him at once; before, the route searched for a tile beside his feet, found none
//! from the pocket and said *Can't get there*.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A right-click on tile (x, y) as drawn: what is drawn there is what it reaches.
fn right_click(game: &mut Game, x: f32, y: f32) {
    let pos = game.tile_to_screen(x, y);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
}

#[test]
fn a_sleeper_is_talked_to_from_beside_the_head_of_the_bed() {
    if !crate::common::start("sleepers::a_sleeper_is_talked_to_from_beside_the_head_of_the_bed", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("sleepers");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // The hero north of the bed's head (tile 1, 2).
    let at = vec2(32.0 + 16.0, 2.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("crier_cottage".into()), pos: Some(at), ..Default::default() }).expect("the game starts");
    game.set_hour(23.0);
    assert!(until(&mut game, 600, |g| !g.fading() && g.status().contains("oswin:19:00>crier_cottage:lie@")), "Oswin goes to bed: {}", field(&game, "schedule"));
    frames(&mut game, 10);
    assert_eq!(field(&game, "tile"), "(1,2)");
    // The pointer over his drawn body (the bed's tile 1, 4) marks him.
    inject_mouse(Some(MouseInject { pos: game.tile_to_screen(1.0, 4.0), ..Default::default() }));
    frames(&mut game, 2);
    assert!(field(&game, "marked").starts_with("oswin#"), "the pointer marks Oswin: {}", field(&game, "marked"));
    right_click(&mut game, 1.0, 4.0);
    assert!(until(&mut game, 90, |g| field(g, "dialog") == "true"), "Oswin talks: toasts={} order={}", field(&game, "toasts"), game.order_debug());
    assert_eq!(field(&game, "tile"), "(1,2)", "talked to from where the hero stands");
}
