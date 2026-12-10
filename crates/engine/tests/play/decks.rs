//! Walking a pier (props walked on, `PropDef::walk_on`): the harbour's fishing pier of the example, its
//! ramp down from the Long Quay and its deck 12 px over the water. `deck=` says how high the hero stands;
//! a click on the deck's top where it is seen, near its edge over the water, walks to the tile
//! clicked (the pointer finds the deck's top, not the water under the same screen point).

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A left click on the screen point where tile position (x, y) is seen (`Game::tile_to_screen`:
/// on a deck, its top there).
fn click_at(game: &mut Game, x: f32, y: f32) {
    let pos = game.tile_to_screen(x, y);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 1);
}

/// The height `deck=` says the hero stands at (world pixels; None off every deck).
fn deck(game: &Game) -> Option<f32> {
    field(game, "deck").split('/').next()?.parse().ok()
}

/// Clicks at (x, y) and waits for the hero to stand on tile `to` with the walk done.
fn walk_to(game: &mut Game, x: f32, y: f32, to: (i32, i32)) {
    click_at(game, x, y);
    let there = format!("({},{})", to.0, to.1);
    assert!(until(game, 600, |g| field(g, "tile") == there && g.order_debug() == "none"), "the hero walks to {there}: at {} order={}", field(game, "tile"), game.order_debug());
}

#[test]
fn the_hero_walks_up_the_ramp_onto_the_pier_and_a_click_on_its_edge_lands_there() {
    if !crate::common::start("decks::the_hero_walks_up_the_ramp_onto_the_pier_and_a_click_on_its_edge_lands_there", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("decks");
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/deck_test.rhai"), "fn deck_quiet() {}\n").unwrap();
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // On the Long Quay north of the fishing pier (its ramp is row 58, its deck rows 59..65, columns 26 and 27).
    let at = vec2(26.0 * 32.0 + 16.0, 56.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("harbour".into()), pos: Some(at), cutscene: Some("deck_quiet".into()), ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| !g.fading()), "the map is entered");
    frames(&mut game, 5);
    assert_eq!(field(&game, "tile"), "(26,56)");
    let decks = field(&game, "deck");
    assert!(decks.starts_with("-/") && decks != "-/0", "on the quay, beside the map's decks: deck={decks}");
    // Halfway down the ramp: about half the deck's height (the walk ends where the feet reach the
    // tile, a little south of its middle when coming from the north).
    walk_to(&mut game, 26.0, 58.0, (26, 58));
    let h = deck(&game).unwrap_or(-1.0);
    assert!((4.0..=9.0).contains(&h), "about halfway up the ramp (12 px at its top): deck={}", field(&game, "deck"));
    // Out on the deck.
    walk_to(&mut game, 27.0, 60.0, (27, 60));
    assert_eq!(deck(&game), Some(12.0), "the deck: deck={}", field(&game, "deck"));
    // Near the deck's west edge (4 px in from the water): the ground under that screen point is
    // the water west of the pier (column 25, blocked), the deck's top seen there is column 26.
    walk_to(&mut game, 836.0 / 32.0 - 0.5, 61.0, (26, 61));
    assert_eq!(deck(&game), Some(12.0), "the deck's west column: deck={}", field(&game, "deck"));
    // Back up onto the quay: off the deck again.
    walk_to(&mut game, 25.0, 56.0, (25, 56));
    assert!(field(&game, "deck").starts_with("-/"), "off the pier: deck={}", field(&game, "deck"));
}
