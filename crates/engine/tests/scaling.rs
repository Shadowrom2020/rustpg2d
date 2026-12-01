//! The indexes the game's update keeps instead of searching every entity each frame (who stands
//! near which tiles for collision, the map's placed entities by uid for the clock's events) answer
//! as the search does, in the example's village while its people walk, when a stand-in is added,
//! a character is put elsewhere at once, hidden and shown again, after the map was left and
//! entered again, and after a saved game was loaded (`Game::indexes_agree`).
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::entity::EntityKind;
use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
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

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

/// `frames`, the indexes checked after every one (between a frame's update and the next one's
/// rebuild is where something moved within the frame must have been listed again).
fn checked(game: &mut Game, n: usize, what: &str) {
    for k in 0..n {
        frames(game, 1);
        if let Err(e) = game.indexes_agree() {
            panic!("{what}, after {} frames: {e}", k + 1);
        }
    }
}

/// A status field (`map`, `tile`…).
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

#[test]
fn the_update_s_indexes_answer_as_a_search_does() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-scaling-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    example_copy(&tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    let root = tmp.join("proj");
    let project = Project::load(&root).expect("the example loads");
    // A named character of the village to move around, and a character definition for a stand-in.
    let village = project.load_map("village").expect("the village loads");
    let walker = village.entities.iter().find(|e| e.kind == EntityKind::Character && !e.name.is_empty()).expect("a named character in the village").name.clone();
    let stand_in = project.db.characters.first().expect("a character definition").id.clone();

    // A saved game in the village at noon, loaded (no *Map enter* events: the intro stays away).
    let save = root.join("saves/scaling_test.ron");
    std::fs::create_dir_all(save.parent().unwrap()).unwrap();
    std::fs::write(&save, "(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1904.0, 991.0), player_facing: Up, hour: 12.0)").unwrap();
    let start = StartOptions { load: Some(save), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    game.indexes_agree().expect("loaded");
    checked(&mut game, 120, "people walking in the village");

    // Added: stand-ins beside the hero.
    for _ in 0..3 {
        game.add_stand_in(EntityKind::Character, &stand_in).expect("room for a stand-in");
        game.indexes_agree().expect("a stand-in added, before the next frame");
    }
    checked(&mut game, 30, "with stand-ins");

    // Put elsewhere at once (more than a tile), hidden and shown again.
    game.console_command(&format!("place(\"{walker}\", 30, 30)"));
    checked(&mut game, 20, "a character put elsewhere");
    game.console_command(&format!("set_active(\"{walker}\", false)"));
    checked(&mut game, 20, "a character hidden");
    game.console_command(&format!("set_active(\"{walker}\", true)"));
    game.console_command(&format!("place(\"{walker}\", 50, 40)"));
    checked(&mut game, 20, "a character shown again and put elsewhere");

    // Another map, and back.
    game.console_command("teleport forest west");
    checked(&mut game, 150, "the forest");
    assert_eq!(field(&game, "map"), "forest");
    game.console_command("teleport village start");
    checked(&mut game, 150, "the village again");
    assert_eq!(field(&game, "map"), "village");
    let _ = std::fs::remove_dir_all(&tmp);
}
