//! What stands on something follows it: the example's wares lie on counters (blocks) and on the
//! village's stalls (3D props) as scenery whose 3D model is raised to their tops. With the hero
//! behind the bakery's counter the counter is cut down to a stub, and its wares must lie on the
//! stub, not float where its top was; with the hero behind the bread stall the stall turns
//! see-through, and its wares with it (`Game::supports`, the status field `on_top=`).
//!
//! Needs a graphics adapter (the models must be loaded). Without one the test is skipped, unless
//! `RUSTPG2D_GPU_TESTS=1` asks for it.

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
fn wares_follow_the_counter_and_the_stall_they_lie_on() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-on-top-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    example_copy(&tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    let root = tmp.join("proj");

    // (Map, tile, what `on_top=` must hold: the bakery's counter is row 5, x 2 to 7, its wares on 2,
    // 6 and 7; only the part of it in front of the hero is cut down (`iso::hides`): behind its west
    // end at 1,3 the pieces at 2 and 3, the bread at 2 on the stub, the pies and the bread at 6 and 7
    // on the counter's top; behind its middle at 4,4 the east part with them; in front at 5,8 none.
    // The bread stall's wares lie on it at 39,27; behind it at 39,24 it fades, in front at 39,29 it
    // doesn't.)
    let cases: [(&str, (i32, i32), &[&str]); 5] = [
        ("bakery", (1, 3), &["wares_bread@2,5>counter:stub"]),
        ("bakery", (4, 4), &["wares_pies@6,5>counter:stub", "wares_bread@7,5>counter:stub"]),
        ("bakery", (5, 8), &[]),
        ("village", (39, 24), &["wares_bread_stall@39,27>stall_bread:0.35"]),
        ("village", (39, 29), &[]),
    ];
    for (map, tile, want) in cases {
        // A save standing there (loading runs no *Map enter* events).
        let save = tmp.join(format!("{map}_{}_{}.ron", tile.0, tile.1));
        let (x, y) = (tile.0 as f32 * 32.0 + 16.0, tile.1 as f32 * 32.0 + 16.0);
        let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({x:.1}, {y:.1}), player_facing: Up, hour: 12.0)");
        std::fs::write(&save, text).unwrap();
        let start = StartOptions { load: Some(save), title: false, ..Default::default() };
        let mut game = Game::new(Project::load(&root).expect("the example loads"), start).expect("the game starts");
        for _ in 0..120 {
            gfx::begin_frame();
            game.frame();
            gfx::end_frame();
        }
        assert_eq!(field(&game, "tile"), format!("({},{})", tile.0, tile.1));
        let on_top = field(&game, "on_top");
        let got: Vec<&str> = if on_top == "-" { Vec::new() } else { on_top.split('|').collect() };
        assert_eq!(got, want, "{map} at {tile:?}: on_top={on_top:?}");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
