//! A cut-scene shows the world without the pointer's marks: the example's opening moves the
//! camera across the village, and a pointer resting on the window must frame none of the tiles
//! and props that pass under it (`Game::pointer_mark`, the status field `marked=`). After a load
//! (no cut-scene) the same pointer marks what is under it.
//!
//! Needs a graphics adapter (the models must be loaded). Without one the test is skipped, unless
//! `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg2d_engine::runtime::{Game, StartOptions};

/// A scratch copy of the example project (without save games).
fn example_copy(to: &Path) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), to);
}

/// One field of the game's status line.
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

#[test]
fn a_cut_scene_marks_nothing_under_the_pointer() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-cutscene-pointer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let root = tmp.join("proj");
    example_copy(&root);
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    // (The pointer in the middle of the window, moved a little each frame so it never "rests".)
    let point = |k: usize| inject_mouse(Some(MouseInject { pos: vec2(640.0 + (k % 2) as f32 * 2.0, 360.0), ..Default::default() }));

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
    std::fs::write(&save, "(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1296.0, 976.0), player_facing: Up, hour: 12.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    for k in 0..120 {
        point(k);
        frames(&mut game, 1);
    }
    assert_eq!(field(&game, "cutscene"), "-", "{}", game.status());
    assert_ne!(field(&game, "marked"), "-", "{}", game.status());
    inject_mouse(None);
    let _ = std::fs::remove_dir_all(&tmp);
}
