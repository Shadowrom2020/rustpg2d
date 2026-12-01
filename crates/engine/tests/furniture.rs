//! Furniture placed turned, in the example: a bed turned a quarter on its map is lain on along
//! it (the sleeper's spot and the head's side turn with the bed, `PropDef::use_spot_facing`),
//! and someone lying in it is drawn with their tint (an invisible hero lies there faded, as they
//! stand faded: the lying pose was drawn in plain white).
//!
//! Needs a graphics adapter (the game loads its pictures and models). Without one the test is
//! skipped, unless `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::entity::{EntityKind, Facing};
use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, inject_mouse, MouseInject};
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

/// Where the hero lies (feet, world pixels) and the way the head lies: `pose=lie#UID@X,Y:FACING`.
fn lying(game: &Game, uid: u32) -> (Vec2, String) {
    let pose = field(game, "pose");
    let rest = pose.strip_prefix(&format!("lie#{uid}@")).unwrap_or_else(|| panic!("the hero lies in the bed #{uid}: pose={pose} dialog={}", field(game, "dialog")));
    let (at, facing) = rest.split_once(':').unwrap();
    let (x, y) = at.split_once(',').unwrap();
    (vec2(x.parse().unwrap(), y.parse().unwrap()), facing.to_string())
}

fn frames(game: &mut Game, n: usize) {
    for _ in 0..n {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The screen's pixels inside `r` (screen pixels), top row first.
fn crop(r: Rect) -> Vec<u8> {
    let shot = gfx::texture::get_screen_data();
    let (w, h) = (shot.width as i32, shot.height as i32);
    let mut out = Vec::new();
    for y in r.y as i32..(r.y + r.h) as i32 {
        for x in r.x as i32..(r.x + r.w) as i32 {
            // (The screen comes bottom row first.)
            let (x, y) = (x.clamp(0, w - 1), (h - 1 - y).clamp(0, h - 1));
            let i = ((y * w + x) * 4) as usize;
            out.extend_from_slice(&shot.bytes[i..i + 4]);
        }
    }
    out
}

/// The hero, visible or not, goes to bed `uid` (feet at `feet`) with a right-click on it and
/// says *Sleep*; returns the game a few frames into the night's fade and the part of the screen
/// around the bed.
fn lie_down(root: &Path, map: &str, uid: u32, feet: Vec2, invisible: bool) -> (Game, Vec<u8>) {
    let save = root.join("saves/bed_test.ron");
    std::fs::create_dir_all(save.parent().unwrap()).unwrap();
    // (Loaded like a saved game: no *Map enter* events. Two tiles below the bed.)
    let state = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({}, {}), player_facing: Up)", feet.x, feet.y + 64.0);
    std::fs::write(&save, state).unwrap();
    let start = StartOptions { load: Some(save), title: false, ..Default::default() };
    let mut game = Game::new(Project::load(root).expect("the example loads"), start).expect("the game starts");
    frames(&mut game, 90);
    if invisible {
        game.run_script("bed_test_hide");
        frames(&mut game, 2);
        assert!(field(&game, "effects").contains("invisible"), "the hero is invisible: {}", field(&game, "effects"));
    }
    let at = game.tile_to_screen(feet.x / 32.0 - 0.5, (feet.y - 12.0) / 32.0 - 0.5);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos: at, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos: at, released: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    // Walks there and is asked; the question typed out, E says *Sleep* (the first answer).
    frames(&mut game, 240);
    press(&mut game, KeyCode::E);
    frames(&mut game, 3);
    let _ = lying(&game, uid);
    // (The poses rendered; the night only beginning to fall.)
    frames(&mut game, 6);
    let mid = game.tile_to_screen(feet.x / 32.0 - 0.5, (feet.y - 14.0) / 32.0 - 0.5);
    let pixels = crop(Rect::new(mid.x - 60.0, mid.y - 70.0, 120.0, 110.0));
    // (`RUSTPG2D_FURNITURE_SHOT=DIR` keeps the screen: `bed.png`, `bed-invisible.png`.)
    if let Some(dir) = std::env::var_os("RUSTPG2D_FURNITURE_SHOT") {
        let name = if invisible { "bed-invisible.png" } else { "bed.png" };
        gfx::texture::get_screen_data().export_png(&Path::new(&dir).join(name).to_string_lossy());
    }
    (game, pixels)
}

#[test]
fn a_turned_bed_is_lain_on_along_it_and_its_sleeper_keeps_their_tint() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let tmp: PathBuf = std::env::temp_dir().join(format!("rustpg2d-furniture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let root = tmp.join("proj");
    example_copy(&root);
    // (This test is the only one of its binary: the environment is its own.)
    std::env::set_var("RUSTPG2D_MUTE", "1");
    std::env::set_var("RUSTPG2D_SETTINGS_DIR", tmp.join("settings"));
    gfx::time::set_fixed_step(Some(1.0 / 60.0));
    std::fs::write(root.join("scripts/bed_test.rhai"), "fn bed_test_hide() { apply_condition(\"player\", \"invisible\", 600); }\n").unwrap();

    // The first placed bed of the example (an upright one: the head Up), turned a quarter.
    let project = Project::load(&root).expect("the example loads");
    let (mut map, i) = project
        .list_maps()
        .into_iter()
        .filter_map(|m| project.load_map(&m).ok())
        .find_map(|m| m.entities.iter().position(|e| e.kind == EntityKind::Prop && e.def == "bed").map(|i| (m, i)))
        .expect("the example has a placed bed");
    map.entities[i].facing = Facing::Right;
    project.save_map(&map).unwrap();
    let (uid, feet) = (map.entities[i].uid, vec2(map.entities[i].x, map.entities[i].y));
    let bed = project.db.prop("bed").unwrap();
    let (offset, head) = bed.use_spot_facing(Facing::Right).unwrap();
    assert_eq!(head, Facing::Left, "the head's side turns with the bed");

    let (game, seen) = lie_down(&root, &map.name, uid, feet, false);
    let (at, facing) = lying(&game, uid);
    let want = feet + Vec2::from(offset);
    assert!(at.distance(want) < 1.0, "the sleeper lies at the turned spot {want} (the unturned one: {}), not {at}", feet + Vec2::from(bed.use_spot.as_ref().unwrap().offset));
    assert_eq!(facing, "left", "the head on the turned bed's head side");
    drop(game);

    // Invisible, the sleeper is drawn faded.
    let (game, faded) = lie_down(&root, &map.name, uid, feet, true);
    drop(game);
    let differing = seen.as_chunks::<4>().0.iter().zip(faded.as_chunks::<4>().0).filter(|(p, q)| p.iter().zip(q.iter()).any(|(a, b)| a.abs_diff(*b) > 24)).count();
    let share = differing as f32 * 100.0 / (seen.len() / 4) as f32;
    eprintln!("[furniture] {share:.2} % of the pixels around the bed differ with the sleeper invisible");
    assert!(share > 5.0, "an invisible sleeper looks different from a visible one around the bed: {share:.2} % of the pixels differ");
    let _ = std::fs::remove_dir_all(&tmp);
}
