//! A counter someone keeps, by mouse and by key: in the example's tavern and in Tilda's shop the
//! counters are decorations (scenery, no props). The pointer on the counter's tile in front of
//! the keeper marks the keeper, a right-click there walks to the tile in front and talks to them,
//! and E from that tile reaches them across it: one rule (`Game::talked_across`).
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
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

/// One field of the game's status line (`marked`, `tile`, `dialog`…).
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

/// The pointer on tile (x, y) for a frame, with the right button pressed or not.
fn pointer(game: &mut Game, x: f32, y: f32, right: bool) {
    let pos = game.tile_to_screen(x, y);
    let b = MouseButton::Right;
    if right {
        inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
        frames(game, 1);
        inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
        frames(game, 1);
    }
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

fn start(root: &Path, map: &str, pos: Option<Vec2>) -> Game {
    let start = StartOptions { map: Some(map.into()), pos, title: false, ..Default::default() };
    let mut game = Game::new(Project::load(root).expect("the example loads"), start).expect("the game starts");
    // (The fade in: input waits for it.)
    frames(&mut game, 90);
    game
}

#[test]
fn a_counter_someone_keeps_by_mouse_and_by_key() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-counters-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    example_copy(&tmp.join("proj"));
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    let root = tmp.join("proj");

    // (Keeper, map, the counter's tile in front of the keeper, the tile in front of it.)
    for (keeper, map, counter, front) in [("greta", "tavern", (3, 4), (3, 5)), ("tilda", "shop", (6, 4), (6, 5))] {
        let mut game = start(&root, map, None);
        // The pointer on the counter in front of the keeper marks the keeper.
        pointer(&mut game, counter.0 as f32, counter.1 as f32, false);
        let marked = field(&game, "marked");
        assert!(marked.starts_with(&format!("{keeper}#")), "{map}: the pointer on the counter marks {keeper}, not {marked}");
        // A counter's tile with no one behind it is a tile.
        pointer(&mut game, counter.0 as f32 + 2.0, counter.1 as f32, false);
        assert_eq!(field(&game, "marked"), format!("tile@{},{}", counter.0 + 2, counter.1), "{map}: nobody keeps that part");
        // A right-click on it walks to the tile in front and talks to the keeper across it.
        pointer(&mut game, counter.0 as f32, counter.1 as f32, true);
        frames(&mut game, 300);
        assert_eq!(field(&game, "tile"), format!("({},{})", front.0, front.1), "{map}: in front of the counter");
        let talking = field(&game, "dialog") == "true" || field(&game, "image") != "-";
        assert!(talking, "{map}: {keeper} talks: {}", &game.status()[..300]);
        inject_mouse(None);
        drop(game);

        // E from in front of the counter, facing it, reaches the keeper too (the same rule).
        let ts = 32.0;
        let mut game = start(&root, map, Some(vec2((front.0 as f32 + 0.5) * ts, (front.1 as f32 + 1.0) * ts - 1.0)));
        let (up, e) = (key_from_name("up").unwrap(), key_from_name("e").unwrap());
        inject(&[up], &[up]);
        frames(&mut game, 3);
        inject(&[], &[]);
        frames(&mut game, 10);
        assert_eq!(field(&game, "tile"), format!("({},{})", front.0, front.1), "{map}: still in front of the counter");
        inject(&[e], &[e]);
        frames(&mut game, 1);
        inject(&[], &[]);
        frames(&mut game, 30);
        let talking = field(&game, "dialog") == "true" || field(&game, "image") != "-";
        assert!(talking, "{map}: E reaches {keeper} across the counter: {}", &game.status()[..300]);
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
