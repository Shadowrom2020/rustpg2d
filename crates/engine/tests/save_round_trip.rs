//! A save game written, loaded and written again is the same file: the example played for a while
//! (walking about, talking, opening what is in reach, a few days' hours passing) is saved, the save
//! loaded into the running game and saved again. A field `WorldState` writes but doesn't read back
//! (or reads into something else) shows up as a difference here.
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it (CI does, with Vulkan's software renderer).

use std::path::{Path, PathBuf};

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::KeyCode;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{input, Game, StartOptions};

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

#[test]
fn a_save_loaded_and_saved_again_is_the_same() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 360) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-save-round-trip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 20.0));
    rustpg2d_engine::srd::dice::seed(3);
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let mut game = Game::new(project, StartOptions { title: false, ..Default::default() }).expect("the game starts");
    // Played for a while: walking in a square, E now and then (a door, a sign, someone to talk
    // to: a dialog's next E closes it), the clock moving on as it does.
    let started = std::time::Instant::now();
    let walk = [KeyCode::Up, KeyCode::Right, KeyCode::Down, KeyCode::Left];
    let tile = |game: &Game| game.status().split_whitespace().find(|w| w.starts_with("tile=")).unwrap_or_default().to_string();
    let mut tiles = std::collections::BTreeSet::new();
    for k in 0..2400 {
        if k % 100 == 0 {
            tiles.insert(tile(&game));
        }
        let dir = walk[(k / 40) % 4];
        if k % 25 == 0 {
            input::inject(&[dir, KeyCode::E], &[KeyCode::E]);
        } else {
            input::inject(&[dir], &[]);
        }
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        if k % 20 == 0 {
            game.draw();
        }
        gfx::end_frame();
    }
    input::inject(&[], &[]);
    assert!(tiles.len() > 3, "the hero walked about: {tiles:?}");
    let saves = tmp.join("proj/saves");
    // A save waits while an event runs: step until nothing does.
    let mut first = Err(anyhow::anyhow!("not saved"));
    for _ in 0..200 {
        first = game.save_game("round1");
        if first.is_ok() {
            break;
        }
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
    }
    first.expect("saved");
    let status = game.status();
    let said: Vec<&str> = status.split_whitespace().filter(|w| ["map=", "tile=", "cutscene=", "clock=", "quests="].iter().any(|k| w.starts_with(k))).collect();
    eprintln!("[round trip] after the play: {}", said.join(" "));
    let one = std::fs::read_to_string(saves.join("round1.ron")).unwrap();
    game.load_game("round1").expect("the save loads");
    // Loading fades out and in, the save's map entered when the screen is black: saved once that
    // is over. (A save during the fade writes no map: the world waits for it. Not mended here.)
    for _ in 0..60 {
        gfx::begin_frame();
        game.step(1.0 / 20.0);
        gfx::end_frame();
        if !game.fading() {
            break;
        }
    }
    game.save_game("round2").expect("saved again");
    let two = std::fs::read_to_string(saves.join("round2.ron")).unwrap();
    eprintln!("[round trip] played and saved in {:.1} s: {} lines", started.elapsed().as_secs_f32(), one.lines().count());
    // What may differ: when it was saved (the real clock), and the play time and hour the fade's
    // frames added.
    let kept = |text: &str| text.lines().filter(|l| !["    saved_at:", "    play_time:", "    hour:"].iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join("\n");
    if kept(&one) != kept(&two) {
        let differ: Vec<String> = one.lines().zip(two.lines()).enumerate().filter(|(_, (a, b))| a != b).take(12).map(|(k, (a, b))| format!("line {}: {a} | {b}", k + 1)).collect();
        panic!("the save written again differs ({} and {} lines):\n{}", one.lines().count(), two.lines().count(), differ.join("\n"));
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
