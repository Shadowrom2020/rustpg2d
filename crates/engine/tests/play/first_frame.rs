//! What a first frame used to make, made before it (0.41): the 3D scene's pipelines while the game
//! is made (beside the loading), the ground of a map (its atlas, the cell textures of the chunks in
//! view) and the models of the props round the view while it is entered, behind the loading or
//! the fade. Pinned without clocks: the frames that follow make no pipeline of their own, and a map
//! entered has every chunk and model in view, and its figures' textures, made before anything of
//! it is drawn.

use rustpg_engine::gfx;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

/// A field of the status line (`map=tavern`).
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    status.split(' ').find_map(|f| f.strip_prefix(&format!("{name}="))).unwrap_or_default().to_string()
}

#[test]
fn first_frames_find_their_pipelines_ground_and_models_made() {
    if !crate::common::start_whole("first_frame::first_frames_find_their_pipelines_ground_and_models_made", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("first_frame");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let start = StartOptions { map: Some("tavern".into()), spawn: Some("start".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");

    // The pipelines were asked for before the game was made (every one of the scene's kinds, for
    // the smoothing chosen), and the map's ground and models are on the card.
    let (done, left) = gfx::scene::prepared();
    assert!(done > 0 && done + left >= 17, "pipelines made ahead: {done}, waiting: {left}");
    assert!(game.ground_ready(), "the tavern's ground in view is made before its first frame");
    assert!(game.models_ready(), "the tavern's models in view are made before its first frame");
    let spot = gfx::scene::made_on_the_spot();
    frames(&mut game, 5);
    assert_eq!(gfx::scene::made_on_the_spot(), spot, "the first frames made (or waited for) pipelines of their own");

    // (Those still being made beside the frames finished: the next map's frame finds them all.)
    assert!(until(&mut game, 2000, |_| gfx::scene::prepared().1 == 0), "the pipelines asked for ahead are made");
    let spot = gfx::scene::made_on_the_spot();

    // Into the village (another ground, water, many models): everything in view is made by the
    // time the map is entered, before its first frame is drawn (updates alone, no frame drawn
    // between the change and the check).
    // (The developer console's teleport, as a play-test from the editor has it.)
    game.console_command("teleport village start");
    let mut entered = false;
    for _ in 0..200 {
        gfx::begin_frame();
        game.update(1.0 / 20.0);
        gfx::end_frame();
        if field(&game, "map") == "village" {
            entered = true;
            break;
        }
    }
    assert!(entered, "the village is entered: {}", field(&game, "map"));
    assert!(game.ground_ready(), "the village's ground in view is made as it is entered");
    assert!(game.models_ready(), "the village's models in view are made as it is entered");
    assert!(game.figures_ready(), "the textures of the village's figures are made as it is entered");
    frames(&mut game, 5);
    assert_eq!(gfx::scene::made_on_the_spot(), spot, "the village's first frames made (or waited for) pipelines of their own");
}
