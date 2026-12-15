//! A cut-scene shows the world without the pointer's marks: the example's opening moves the
//! camera across the village, and a pointer resting on the window must frame none of the tiles
//! and props that pass under it (`Game::pointer_mark`, the status field `marked=`). After a load
//! (no cut-scene) the same pointer marks what is under it.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

#[test]
fn a_cut_scene_marks_nothing_under_the_pointer() {
    if !crate::common::start("cutscene_pointer::a_cut_scene_marks_nothing_under_the_pointer", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("cutscene-pointer");
    let root = tmp.join("proj");
    example_copy(&root);
    // (The pointer in the middle of the window, moved a little each frame so it never "rests".)
    let point = |k: usize| inject_mouse(Some(MouseInject { pos: vec2(320.0 + (k % 2) as f32 * 2.0, 180.0), ..Default::default() }));

    // A new game: the village's opening cut-scene plays.
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { title: false, ..Default::default() }).expect("the game starts");
    let mut seen = 0;
    for k in 0..240 {
        point(k);
        frames(&mut game, 1);
        if field(&game, "cutscene") != "-" {
            seen += 1;
            assert_eq!(field(&game, "marked"), "-", "frame {k} of the cut-scene: {}", game.status());
        }
    }
    assert!(seen > 100, "the opening cut-scene played for {seen} frames only: {}", game.status());
    drop(game);

    // A loaded game stands in the village without a cut-scene: the pointer marks again.
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves").join("quick.ron");
    std::fs::write(&save, "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1296.0, 976.0), player_facing: Up, hour: 12.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    for k in 0..120 {
        point(k);
        frames(&mut game, 1);
    }
    assert_eq!(field(&game, "cutscene"), "-", "{}", game.status());
    assert_ne!(field(&game, "marked"), "-", "{}", game.status());
    inject_mouse(None);
}
