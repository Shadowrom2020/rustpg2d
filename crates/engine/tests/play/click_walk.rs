//! Click-walking at a coarse frame step (1/20 s: a step of the hero is longer than the waypoint's
//! old arrival distance, and the hero stepped past a waypoint and back for ever): the clicked tile
//! is reached, also on each edge of a map (the Wayside's west, east and north, the harbour's south).

use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A left click on tile (x, y): the hero walks there.
fn click_tile(game: &mut Game, x: f32, y: f32) {
    let pos = game.tile_to_screen(x, y);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 1);
}

/// Clicks tile (x, y) and waits for the hero to stand there with the walk done.
fn walk_to(game: &mut Game, x: i32, y: i32) {
    click_tile(game, x as f32, y as f32);
    let there = format!("({x},{y})");
    assert!(until(game, 400, |g| field(g, "tile") == there && g.order_debug() == "none"), "the hero walks to {there}: at {} order={}", field(game, "tile"), game.order_debug());
}

#[test]
fn click_walking_at_a_coarse_step_reaches_the_tile_and_every_edge() {
    if !crate::common::start("click_walk::click_walking_at_a_coarse_step_reaches_the_tile_and_every_edge", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("click_walk");
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/walk_test.rhai"), "fn walk_quiet() {}\nfn walk_harbour() { teleport(\"harbour\", \"arrive\"); }\n").unwrap();
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let at = vec2(2.0 * 32.0 + 16.0, 5.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("wayside".into()), pos: Some(at), cutscene: Some("walk_quiet".into()), ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| !g.fading()), "the map is entered");
    frames(&mut game, 5);
    assert_eq!(field(&game, "tile"), "(2,5)");
    // Along the road, then its west end, the north edge, the east end.
    for (x, y) in [(10, 5), (0, 5), (3, 0), (20, 3), (27, 5)] {
        walk_to(&mut game, x, y);
    }
    // The harbour's south edge.
    game.run_script("walk_harbour");
    assert!(until(&mut game, 400, |g| field(g, "map") == "harbour" && !g.fading()), "the harbour: {}", game.status());
    frames(&mut game, 5);
    walk_to(&mut game, 5, 28);
    walk_to(&mut game, 5, 31);
}
