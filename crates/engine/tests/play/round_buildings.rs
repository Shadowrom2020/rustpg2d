//! A round building stops the hero at its round wall, not at its hitbox: on a test map two towers
//! 5 tiles across stand side by side, one round, one the same building as a box. The hero walks
//! along a line that cuts the corner of their hitboxes: past the round one as on open ground,
//! held up at the box. Walking at a tower's middle from the south-east, the hero stops at the
//! round wall, inside the hitbox's corner, where the box stops them a tile further out.

use rustpg2d_engine::decor::{Decor, DecorLayer};
use rustpg2d_engine::defs::{BuildingShape, PropDef, RoofKind};
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::map::Map;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::inject;
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// How far apart the two towers stand (world pixels, east to west).
const TWIN: f32 = 480.0;

/// The test map: grass, the round tower's hitbox from (160, 160) to (320, 320) (its middle at
/// 240, 240), the box tower's [`TWIN`] px east of it.
fn test_map() -> Map {
    let mut m = Map::new("towers", 40, 24);
    if let Some(grass) = m.material_value("grass") {
        m.ground.paint_rect((0.0, 0.0), (40.0 * 32.0, 24.0 * 32.0), grass);
    }
    for (prop, x) in [("test_tower_round", 240), ("test_tower_box", 240 + TWIN as i32)] {
        let def = m.decor_slot(prop);
        m.decor.push(Decor { def, x, y: 320, flip: false, state: 0, layer: DecorLayer::Sorted });
    }
    m
}

/// The hero's tile (`tile=`).
fn tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let (x, y) = t.trim_matches(|c| c == '(' || c == ')').split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

/// The hero put at `feet` (world pixels) by loading a save there, then walking with `key` held for
/// `n` frames: the tiles before and after.
fn walk(game: &mut Game, root: &std::path::Path, feet: Vec2, key: KeyCode, n: usize) -> ((i32, i32), (i32, i32)) {
    let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"towers\", player_pos: ({:.1}, {:.1}), player_facing: Up, hour: 12.0)", feet.x, feet.y);
    std::fs::write(root.join("saves").join("walk.ron"), text).unwrap();
    game.load_game("walk").unwrap();
    frames(game, 60);
    let before = tile(game);
    inject(&[key], &[]);
    frames(game, n);
    inject(&[], &[]);
    frames(game, 2);
    (before, tile(game))
}

#[test]
fn a_round_tower_stops_the_hero_at_its_round_wall() {
    if !crate::common::start("round_buildings::a_round_tower_stops_the_hero_at_its_round_wall", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("round-buildings");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg2d_engine::map::io::save(&test_map(), &root.join("maps").join("towers.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let shape = BuildingShape { round: true, roof: RoofKind::Cone, height: 96.0, pitch: 1.5, ..Default::default() };
    for (id, round) in [("test_tower_round", true), ("test_tower_box", false)] {
        let building = BuildingShape { round, ..shape.clone() };
        project.db.props.push(PropDef { building: Some(building), hitbox: [160.0, 160.0], solid: true, ..PropDef::fresh(id) });
    }
    project.db.reindex();
    std::fs::write(root.join("saves").join("start.ron"), "(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"towers\", player_pos: (624.0, 720.0), player_facing: Up, hour: 12.0)").unwrap();
    let start = StartOptions { load: Some(root.join("saves").join("start.ron")), title: false, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    frames(&mut game, 90);
    assert_eq!(field(&game, "map"), "towers");

    // Past the corner: along x + y = 620 (screen right is the world's north-east), the hero's
    // hitbox (20 x 12 above the feet) cuts 42 px deep into the box's corner (the box holds the
    // hero back while they slide along its side) but keeps 3 px off the round wall.
    let offset = |a: (i32, i32), b: (i32, i32)| (b.0 - a.0, b.1 - a.1);
    let free = walk(&mut game, &root, vec2(230.0, 390.0 + 288.0), KeyCode::Right, 150);
    let round = walk(&mut game, &root, vec2(230.0, 390.0), KeyCode::Right, 150);
    let boxed = walk(&mut game, &root, vec2(230.0 + TWIN, 390.0), KeyCode::Right, 150);

    eprintln!("[round] past the corner: on open ground {free:?}, by the round tower {round:?}, by the box {boxed:?}");
    assert!(offset(free.0, free.1).0 >= 5, "the hero walks: {free:?}");
    assert_eq!(offset(round.0, round.1), offset(free.0, free.1), "past the round tower's hitbox corner as on open ground");
    assert_ne!(offset(boxed.0, boxed.1), offset(free.0, free.1), "the box stops the hero at its corner");

    // At the middle from the south-east (screen up is the world's north-west): stopped at the
    // round wall inside the hitbox (tiles 5 to 9), and for good; the box keeps the hero out of its
    // hitbox (they slide along its side).
    let round = walk(&mut game, &root, vec2(360.0, 360.0), KeyCode::Up, 120);
    inject(&[KeyCode::Up], &[]);
    frames(&mut game, 30);
    inject(&[], &[]);
    frames(&mut game, 2);
    let held = tile(&game);
    let boxed = walk(&mut game, &root, vec2(360.0 + TWIN, 360.0), KeyCode::Up, 120);
    eprintln!("[round] at the middle: the round tower {round:?} (half a second later {held:?}), the box {boxed:?}");
    assert_eq!(round.1, (9, 9), "the hero stops at the round wall, in the hitbox's corner tile");
    assert_eq!(held, (9, 9), "the round wall holds");
    let by_box = offset((15, 0), boxed.1);
    assert!(by_box.0 >= 10 || by_box.1 >= 10, "the box keeps the hero out of its hitbox: {by_box:?}");
}
