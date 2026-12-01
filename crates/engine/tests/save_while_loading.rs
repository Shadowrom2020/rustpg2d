//! A save asked for right after a load, while the screen fades and the save's map isn't entered
//! yet, waits for the map and is written as it is entered: before 0.36.2 it was written at once
//! with no map (`current_map: ""`), a save that could not be loaded.
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it (CI does, with Vulkan's software renderer).

use std::path::{Path, PathBuf};

use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};
use rustpg2d_engine::state::WorldState;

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

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
}

fn said<'a>(status: &'a str, key: &str) -> &'a str {
    status.split_whitespace().find(|w| w.starts_with(key)).unwrap_or_default()
}

#[test]
fn a_save_during_the_fade_after_loading_waits_for_the_map() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 360) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-save-while-loading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 20.0));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The house: no story starts there, so nothing runs that a save would wait for.)
    let mut game = Game::new(project, StartOptions { title: false, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    // The start's fade and its Map enter events over (a save waits while an event runs).
    let mut first = Err(anyhow::anyhow!("not saved"));
    for _ in 0..400 {
        frames(&mut game, 1);
        if game.fading() {
            continue;
        }
        first = game.save_game("before");
        if first.is_ok() {
            break;
        }
    }
    first.expect("saved before loading");
    let status = game.status();
    let (map, tile) = (said(&status, "map=").to_string(), said(&status, "tile=").to_string());
    assert!(map.len() > "map=".len(), "a map: {status}");
    let saves = tmp.join("proj/saves");

    // Loaded, and at once saved again (F5 at the first frame of the fade).
    game.load_game("before").expect("the save loads");
    assert!(game.fading(), "loading fades");
    game.save_game("during").expect("the save is taken (it waits)");
    assert_eq!(game.save_waiting(), Some("during"), "the save waits for the map");
    assert!(!saves.join("during.ron").exists(), "nothing is written before the map is entered");
    // The fade's frames: the map is entered when the screen is black, the save written then.
    for _ in 0..60 {
        frames(&mut game, 1);
        if !game.fading() {
            break;
        }
    }
    game.finish_writes();
    assert_eq!(game.save_waiting(), None, "the waiting save was written");
    let text = std::fs::read_to_string(saves.join("during.ron")).expect("the save taken during the fade is written");
    let world = WorldState::from_ron(&text).expect("it reads");
    assert_eq!(format!("map={}", world.current_map), map, "the save names the loaded map");

    // And it loads: the same map, the same tile.
    game.load_game("during").expect("the save taken during the fade loads");
    for _ in 0..60 {
        frames(&mut game, 1);
        if !game.fading() {
            break;
        }
    }
    let status = game.status();
    assert_eq!(said(&status, "map="), map, "{status}");
    assert_eq!(said(&status, "tile="), tile, "{status}");
    let _ = std::fs::remove_dir_all(&tmp);
}
