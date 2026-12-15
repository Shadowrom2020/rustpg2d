//! The minimap's picture made in bands (0.42, `runtime/parchment.rs`): those round the hero first,
//! the decorations' things and the ground's masks made beside the frame (`runtime/minipre.rs`).
//! Whatever the bands' order and however many a frame, with or without what was made beside the
//! frame, the whole picture is the same to the byte as the one drawn as before (from the top, a
//! band's ground and then the things of the band above, nothing clipped). On the Wilds (1,024 tile rows: 32 bands) and the
//! village (props placed on it).

use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The minimap's picture of the map the game is on, made whole in one frame.
fn made(game: &mut Game, near: Option<f32>, steps: u32, beside: bool) -> Vec<u8> {
    gfx::begin_frame();
    let picture = game.minimap_picture_made(near, steps, beside).expect("the HUD has a minimap and the map a picture");
    gfx::end_frame();
    picture.bytes
}

/// The picture made in several orders is the one drawn as before (from the top, nothing clipped).
fn same_in_every_order(game: &mut Game, map: &str, rows: f32) {
    let top = made(game, Some(f32::NAN), 1, false);
    assert!(top.chunks(4).any(|p| p != &top[..4]), "{map}: the picture shows something");
    for (near, steps, beside) in [(None, 1, false), (None, 1, true), (Some(rows / 2.0), 1, false), (Some(rows / 2.0), 1, true), (Some(rows - 1.0), 2, true), (Some(rows * 0.3), 3, false)] {
        let other = made(game, near, steps, beside);
        let differ = top.chunks(4).zip(other.chunks(4)).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{map}: the picture made round row {near:?}, {steps} bands at a time, beside the frame {beside}: {differ} pixels differ from the one drawn as before");
    }
}

#[test]
fn any_band_order_gives_the_same_picture() {
    if !crate::common::start("minimap::any_band_order_gives_the_same_picture", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("minimap");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let start = StartOptions { map: Some("wilds".into()), spawn: Some("camp".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    frames(&mut game, 3);
    assert_eq!(field(&game, "minimap"), "shown", "the example's HUD has a minimap");
    same_in_every_order(&mut game, "wilds", 1024.0);

    game.console_command("teleport village start");
    assert!(until(&mut game, 400, |g| field(g, "map") == "village"), "on the village");
    frames(&mut game, 10);
    same_in_every_order(&mut game, "village", 128.0);
}
