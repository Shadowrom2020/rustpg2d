//! What stands on something follows it: the example's wares lie on counters (blocks) and on the
//! village's stalls (3D props) as scenery whose 3D model is raised to their tops. With the hero
//! behind the bakery's counter the counter is cut down to a stub, and its wares must lie on the
//! stub, not float where its top was; with the hero behind the bread stall the stall turns
//! see-through, and its wares with it (`Game::supports`, the status field `on_top=`).
//!
//! A window on a wall lies on the wall's face, not on its top (its model reaches below the wall's
//! top): it goes with its wall while the wall is cut (`:hidden`), and is back once the hero steps
//! out. A room built here from the example's props: a south wall with a window facing south (as on
//! a north wall, a placed prop), an east wall with the same window turned to face east (as on a
//! west wall, scenery), a shelf against the south wall's face outside and wares put down beside
//! the east wall's face (raised off the ground, but on neither wall): those two stay.
//!
//! Needs a graphics adapter (the models must be loaded). Without one the test is skipped, unless
//! `RUSTPG2D_GPU_TESTS=1` asks for it.

use std::path::{Path, PathBuf};

use rustpg2d_engine::decor::{Decor, DecorLayer};
use rustpg2d_engine::entity::{EntityInstance, EntityKind};
use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::map::Map;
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

/// `on_top=` as its entries.
fn on_top(game: &Game) -> Vec<String> {
    let on = field(game, "on_top");
    if on == "-" {
        Vec::new()
    } else {
        on.split('|').map(str::to_string).collect()
    }
}

/// The south window (a placed prop) and the east window (scenery, turned) of the test room as
/// `on_top=` names them while they are gone with their walls.
const SOUTH_GONE: &str = "window_plain@8,8>grey_stone_wall_thin:hidden";
const EAST_GONE: &str = "window_plain@12,5>grey_stone_wall_thin_side:hidden";

/// The test room `walltest` (16 x 12 tiles of wooden floor): a thin south wall along row 8's
/// bottom edge (x 1 to 12: y 280 to 288 px), a thin east wall along column 12's east edge (y 1 to 8:
/// x 408 to 416 px); a window on each, where the editor hangs one on a piece (`build::mount_on`):
/// facing south on the south wall's piece at tile 8 (a placed prop, its feet on the face), turned
/// to face east on the east wall's piece at row 4 (scenery, its feet 6 px west of the face, 20 px
/// south of the piece's middle); a bookshelf standing against the south wall's face outside at
/// tile 10, wares put down on the floor beside the east wall's face at row 4.
fn test_room() -> Map {
    let ts = 32.0;
    let mut m = Map::new("walltest", 16, 12);
    let floor = m.material_value("wood_floor").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * ts, 12.0 * ts), floor);
    let put = |m: &mut Map, prop: &str, x: i32, y: i32, turn: u8| {
        let def = m.decor_slot(prop);
        let mut d = Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted };
        d.set_turn(turn);
        m.decor.push(d);
    };
    for x in 1..=12 {
        put(&mut m, "grey_stone_wall_thin", x * 32 + 16, 288, 0);
    }
    for y in 1..=8 {
        put(&mut m, "grey_stone_wall_thin_side", 412, (y + 1) * 32, 0);
    }
    put(&mut m, "window_plain", 416 - 6, 4 * 32 + 16 + 20, 3);
    put(&mut m, "bookshelf", 10 * 32 + 16, 320, 0);
    put(&mut m, "wares_bread", 432, 160, 0);
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "window_plain", 8.0 * ts + 16.0, 288.0));
    m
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
    rustpg2d_engine::map::io::save(&test_room(), &root.join("maps").join("walltest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    // A save standing on tile (x, y) of a map (loading runs no *Map enter* events), as slot `name`.
    let save_at = |name: &str, map: &str, x: f32, y: f32| {
        let (x, y) = (x * 32.0 + 16.0, y * 32.0 + 16.0);
        let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({x:.1}, {y:.1}), player_facing: Up, hour: 12.0)");
        std::fs::write(root.join("saves").join(format!("{name}.ron")), text).unwrap();
    };

    // (Map, tile, what `on_top=` must hold: the bakery's counter is row 5, x 2 to 7, its wares on 2,
    // 6 and 7; only the part of it in front of the hero is cut down (`iso::hides`): behind its west
    // end at 1,3 the pieces at 2 and 3, the bread at 2 on the stub, the pies and the bread at 6 and 7
    // on the counter's top; behind its middle at 4,4 the east part with them; in front at 5,8 none.
    // The bread stall's wares lie on it at 39,27; behind it at 39,24 it fades, in front at 39,29 it
    // doesn't. In the test room: behind the south wall at 8,7 its window goes with it; behind the
    // east wall at 11,4 its window goes with it, the wares beside that wall stay; outside, south of
    // the room at 8,10, both windows are back; the bookshelf is never listed.)
    // One game for every case, a save loaded for each; one case's map is never the next's, so a
    // wall held cut at one place (`render::iso::HOLD`) can't carry over to the next, as it can't
    // in a game started there.
    let cases: [(&str, (i32, i32), &[&str]); 8] = [
        ("bakery", (1, 3), &["wares_bread@2,5>counter:stub"]),
        ("walltest", (8, 7), &[SOUTH_GONE]),
        ("bakery", (4, 4), &["wares_pies@6,5>counter:stub", "wares_bread@7,5>counter:stub"]),
        ("village", (39, 24), &["wares_bread_stall@39,27>stall_bread:0.35"]),
        ("walltest", (11, 4), &[EAST_GONE]),
        ("bakery", (5, 8), &[]),
        ("walltest", (8, 10), &[]),
        ("village", (39, 29), &[]),
    ];
    let mut game: Option<Game> = None;
    for (k, (map, tile, want)) in cases.into_iter().enumerate() {
        let slot = format!("case{k}");
        save_at(&slot, map, tile.0 as f32, tile.1 as f32);
        let game = match &mut game {
            Some(game) => {
                game.load_game(&slot).unwrap();
                game
            }
            None => {
                let start = StartOptions { load: Some(root.join("saves").join(format!("{slot}.ron"))), title: false, ..Default::default() };
                game.insert(Game::new(Project::load(&root).expect("the example loads"), start).expect("the game starts"))
            }
        };
        frames(game, 120);
        assert_eq!(field(game, "map"), map);
        assert_eq!(field(game, "tile"), format!("({},{})", tile.0, tile.1));
        let got = on_top(game);
        assert_eq!(got, want, "{map} at {tile:?}: on_top={got:?}");
        if map == "walltest" {
            // The pointer doesn't find the south window while it is gone; it does once it is back.
            // (Over its glass: its feet are on the wall's face, its sill 14 px above the floor.)
            let feet = game.tile_to_screen(8.0, 8.5);
            let scale = (game.tile_to_screen(9.0, 8.5).x - feet.x) / 32.0;
            inject_mouse(Some(MouseInject { pos: feet - vec2(0.0, 28.0 * scale * 1.2), ..Default::default() }));
            frames(game, 2);
            let pointed = game.thing_under_pointer().map(|p| p.def);
            inject_mouse(None);
            let gone = want.contains(&SOUTH_GONE);
            assert_eq!(pointed.as_deref() == Some("window_plain"), !gone, "at {tile:?} the pointer over the south window finds {pointed:?}");
        }
    }

    // Walking along the south wall inside, from 1,7 eastwards past the window (sliding along the
    // wall in row 8): shown, gone once the hero is near, back once they are past, never in and out
    // on the way (the cut is held a little longer).
    let game = game.as_mut().unwrap();
    save_at("walk", "walltest", 1.0, 7.0);
    game.load_game("walk").unwrap();
    frames(game, 60);
    let (right, down) = (key_from_name("right").unwrap(), key_from_name("down").unwrap());
    let mut seen: Vec<(bool, String)> = Vec::new();
    for _ in 0..240 {
        // (Right and down on the screen: east in the world, along the wall.)
        inject(&[right, down], &[]);
        frames(game, 1);
        let gone = on_top(game).iter().any(|e| e == SOUTH_GONE);
        if seen.last().is_none_or(|(g, _)| *g != gone) {
            seen.push((gone, field(game, "tile")));
        }
        if field(game, "tile").starts_with("(12,") {
            break;
        }
    }
    inject(&[], &[]);
    eprintln!("[walk] the south window gone (tile): {seen:?}");
    let states: Vec<bool> = seen.iter().map(|(g, _)| *g).collect();
    assert_eq!(states, [false, true, false], "the window goes once and comes back once: {seen:?}");
    assert!(field(game, "tile").starts_with("(12,"), "walked to the room's east end: {}", field(game, "tile"));
    let _ = std::fs::remove_dir_all(&tmp);
}
