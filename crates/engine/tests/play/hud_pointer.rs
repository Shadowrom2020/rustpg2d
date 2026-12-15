//! The pointer over the HUD belongs to the HUD (`Game::hud_has_pointer`): over the example's
//! minimap (a plugin's HUD element in the bottom right corner) and the hero's panel it frames
//! nothing in the world (`marked=hud`), and neither a click nor a right-click there walks the hero
//! or uses what lies under it; just beside the minimap the pointer marks the world again and a
//! click walks there.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::script_ui::Anchor;

use crate::common::{example_copy, field, frames, Scratch};

/// The pointer at `p` for `n` frames, moved a little each frame (it never rests), with `click`
/// pressed in the first.
fn point(game: &mut Game, p: Vec2, click: Option<MouseButton>, n: usize) {
    for k in 0..n {
        let pressed = if k == 0 { click.into_iter().collect() } else { Vec::new() };
        inject_mouse(Some(MouseInject { pos: p + vec2((k % 2) as f32, 0.0), down: pressed.clone(), pressed, ..Default::default() }));
        frames(game, 1);
    }
}

/// The example's minimap where it is drawn (from `status hud=`: `…:minimap:SIDExTILES@ANCHOR+X,Y`).
fn minimap(game: &Game) -> Rect {
    let status = game.status();
    let at = status.find(":minimap:").unwrap_or_else(|| panic!("no minimap among the HUD's elements: {status}"));
    let rest = &status[at + ":minimap:".len()..];
    let end = rest.find(['"', ':', ' ']).unwrap_or(rest.len());
    let (size, place) = rest[..end].split_once('@').expect("SIDExTILES@ANCHOR+X,Y");
    let side: f32 = size.split('x').next().unwrap().parse().unwrap();
    let (anchor, offset) = place.split_once('+').unwrap();
    let (x, y) = offset.split_once(',').unwrap();
    let (x, y) = Anchor::parse(anchor).expect("an anchor").place(screen_width(), screen_height(), side, side, x.parse().unwrap(), y.parse().unwrap());
    Rect::new(x, y, side, side)
}

#[test]
fn the_pointer_over_the_hud_does_not_reach_the_world() {
    if !crate::common::start("hud_pointer::the_pointer_over_the_hud_does_not_reach_the_world", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("hud-pointer");
    let root = tmp.join("proj");
    example_copy(&root);
    // The market square of the village at ten, the intro seen (no cut-scene).
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves").join("quick.ron");
    std::fs::write(&save, "(version: 3, flags: [\"intro_seen\"], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1104.0, 816.0), player_facing: Up, hour: 10.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    let middle = vec2(screen_width() / 2.0, screen_height() / 2.0);
    point(&mut game, middle, None, 90);
    assert_eq!(field(&game, "cutscene"), "-", "{}", game.status());
    let map = minimap(&game);
    let tile = field(&game, "tile");

    // Over the minimap and over the hero's panel (top left): the HUD's, whatever lies under them.
    for (what, p) in [("the minimap", map.center()), ("the hero's panel", vec2(30.0, 30.0))] {
        point(&mut game, p, None, 5);
        assert_eq!(field(&game, "marked"), "hud", "the pointer over {what} at {p} frames nothing in the world: {}", game.status());
        for b in [MouseButton::Left, MouseButton::Right] {
            point(&mut game, p, Some(b), 30);
            assert_eq!(game.order_debug(), "none", "a {b:?} click on {what} reaches the world: {}", game.status());
            assert_eq!(field(&game, "tile"), tile, "a {b:?} click on {what} walks the hero: {}", game.status());
            assert_eq!(field(&game, "dialog"), "false", "a {b:?} click on {what} talks to someone: {}", game.status());
        }
    }

    // Just beside the minimap (left of it, on the square): the world's again.
    let beside = vec2(map.x - 24.0, map.center().y);
    point(&mut game, beside, None, 5);
    let marked = field(&game, "marked");
    assert!(marked != "hud" && marked != "-", "beside the minimap the pointer marks the world: {}", game.status());
    point(&mut game, beside, Some(MouseButton::Left), 2);
    assert!(game.order_debug().starts_with("Walk"), "a click beside the minimap walks there: {} order={}", game.status(), game.order_debug());
    inject_mouse(None);
}
