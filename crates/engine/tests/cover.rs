//! The see-through cover: a 3D prop drawn in front of the hero fades while it covers them. The
//! village's bread stall reaches far beyond its hitbox (a counter row; the awning and the back
//! stand over the two rows behind it): standing there, the hero was drawn behind the stall's
//! picture and not at all on the screen, in a fight and out of it. Where a model is drawn is now
//! asked of its rendered picture and the ground it stands over (`Assets::prop_drawn_rect`,
//! `prop_ground`, `render::iso::prism_cover`).
//!
//! Needs a graphics adapter. Without one the test is skipped, unless `RUSTPG2D_GPU_TESTS=1` asks
//! for it.

use std::path::{Path, PathBuf};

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

/// One field of the game's status line.
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

#[test]
fn a_stall_turns_see_through_over_the_hero_behind_it() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-cover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    example_copy(&tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    let root = tmp.join("proj");

    // (Tile, where the feet are: what a fight's start and `place` give; the stall's counter is row 27,
    // its picture reaches over rows 24 to 26. Then a tile in front of it, south: nothing fades.)
    for (tile, feet, fades) in [((40, 25), (1296.0, 831.0), true), ((39, 24), (1264.0, 799.0), true), ((39, 29), (1264.0, 959.0), false)] {
        // A save standing there (loading runs no *Map enter* events: the village's are quiet).
        let save = tmp.join(format!("at_{}_{}.ron", tile.0, tile.1));
        let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"village\", player_pos: ({:.1}, {:.1}), player_facing: Up, hour: 12.0)", feet.0, feet.1);
        std::fs::write(&save, text).unwrap();
        let start = StartOptions { load: Some(save), title: false, ..Default::default() };
        let mut game = Game::new(Project::load(&root).expect("the example loads"), start).expect("the game starts");
        for _ in 0..120 {
            gfx::begin_frame();
            game.frame();
            gfx::end_frame();
        }
        assert_eq!(field(&game, "tile"), format!("({},{})", tile.0, tile.1));
        let cover = field(&game, "cover");
        assert_eq!(cover != "0", fades, "at {tile:?}: cover={cover} (the bread stall {} fade)", if fades { "must" } else { "mustn't" });
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
