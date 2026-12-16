//! A round building stops the hero at its round wall, not at its hitbox: on a test map two towers
//! 5 tiles across stand side by side, one round, one the same building as a box. The hero walks
//! along a line that cuts the corner of their hitboxes: past the round one as on open ground,
//! held up at the box. Walking at a tower's middle from the south-east, the hero stops at the
//! round wall, inside the hitbox's corner, where the box stops them a tile further out. A click on
//! the far side of a round tower, big or small, walks the hero round it.
//!
//! A round room (a ring of wall, a doorway in it to the south-east) is walked into through its
//! doorway and out again, holds the hero in elsewhere, goes down in front of the hero where it
//! would hide them (its sectors cut to kerbs, counted in `walls=`), and someone standing inside is
//! reached by a click from outside: the hero walks round and in, and talks to them.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::{Behavior, BuildingShape, Opening, PropDef, RoofKind, TextureRef};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// How far apart the two towers stand (world pixels, east to west).
const TWIN: f32 = 480.0;

/// The test map: grass, the round tower's hitbox from (160, 160) to (320, 320) (its middle at
/// 240, 240), the box tower's [`TWIN`] px east of it.
fn test_map() -> Map {
    let mut m = Map::new("towers", 40, 24);
    if let Some(grass) = m.material_value("grass") {
        m.ground.paint_rect((0.0, 0.0), (40.0 * 32.0, 24.0 * 32.0), grass);
    }
    for (prop, x, y) in [("test_tower_round", 240, 320), ("test_tower_box", 240 + TWIN as i32, 320), ("test_tower_small", 240, 640)] {
        let def = m.decor_slot(prop);
        m.decor.push(Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    }
    m
}

/// The hero put at `feet` (world pixels) on the towers' map, then a right-click on tile `to`:
/// the tile the hero is on after 600 frames at most, and whether that was `to`.
fn click_walk(game: &mut Game, root: &std::path::Path, feet: Vec2, to: (i32, i32)) -> ((i32, i32), bool) {
    walk(game, root, feet, KeyCode::Up, 1);
    let pos = game.tile_to_screen(to.0 as f32, to.1 as f32);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    let there = until(game, 600, |g| tile(g) == to);
    (tile(game), there)
}

/// One press of `key`.
fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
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
    walk_on(game, root, "towers", feet, key, n)
}

/// [`walk`] on map `map`.
fn walk_on(game: &mut Game, root: &std::path::Path, map: &str, feet: Vec2, key: KeyCode, n: usize) -> ((i32, i32), (i32, i32)) {
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({:.1}, {:.1}), player_facing: Up, hour: 12.0)", feet.x, feet.y);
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
    rustpg_engine::map::io::save(&test_map(), &root.join("maps").join("towers.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let shape = BuildingShape { round: true, roof: RoofKind::Cone, height: 96.0, pitch: 1.5, ..Default::default() };
    for (id, round, size) in [("test_tower_round", true, 160.0), ("test_tower_box", false, 160.0), ("test_tower_small", true, 88.0)] {
        let building = BuildingShape { round, ..shape.clone() };
        project.db.props.push(PropDef { building: Some(building), hitbox: [size, size], solid: true, ..PropDef::fresh(id) });
    }
    project.db.reindex();
    std::fs::write(root.join("saves").join("start.ron"), "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"towers\", player_pos: (624.0, 720.0), player_facing: Up, hour: 12.0)").unwrap();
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

    // A click on the far side of a round tower: the route goes round it and the hero gets there,
    // past the big one and the small one (88 px across: route planning keeps it on the tiles its
    // round wall touches, the corners of its hitbox among them).
    for (what, from, to) in [("the big tower", vec2(144.0, 150.0), (10, 10)), ("the small tower", vec2(176.0, 520.0), (9, 20)), ("the small tower, back", vec2(304.0, 670.0), (5, 16))] {
        let (at, there) = click_walk(&mut game, &root, from, to);
        eprintln!("[round] a click past {what} from {from} to {to:?}: at {at:?}");
        assert!(there, "the hero walks round {what} to {to:?}, not stuck at {at:?}");
    }
}

/// The round room's middle (world pixels): its hitbox 192 px across from (240, 224), the middle
/// of a column of tiles (10) down its middle.
const ROOM: Vec2 = vec2(336.0, 320.0);

/// The room's test map: grass, the room, someone standing inside it.
fn room_map() -> Map {
    let mut m = Map::new("ringroom", 30, 24);
    if let Some(grass) = m.material_value("grass") {
        m.ground.paint_rect((0.0, 0.0), (30.0 * 32.0, 24.0 * 32.0), grass);
    }
    let def = m.decor_slot("test_room");
    m.decor.push(Decor { def, x: ROOM.x as i32, y: ROOM.y as i32 + 96, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    let uid = m.alloc_uid();
    // (Standing still, a line to say: a villager wanders, and has nothing to say to a stranger.)
    let say = Action::Dialog { speaker: "Villager".into(), text: "Round walls, round talk.".into() };
    let triggers = vec![Trigger { on: TriggerOn::Interact, conditions: vec![], actions: vec![say], once: false }];
    let villager = EntityInstance { behavior: Some(Behavior::Static), triggers, ..EntityInstance::new(uid, EntityKind::Character, "villager", ROOM.x - 30.0, ROOM.y + 31.0) };
    m.entities.push(villager);
    // Another one a tile inside the north wall (tile 10, 8; the wall stands on tile 10, 7).
    let uid = m.alloc_uid();
    let say = Action::Dialog { speaker: "Neighbour".into(), text: "Not through the wall, please.".into() };
    let triggers = vec![Trigger { on: TriggerOn::Interact, conditions: vec![], actions: vec![say], once: false }];
    m.entities.push(EntityInstance { behavior: Some(Behavior::Static), triggers, ..EntityInstance::new(uid, EntityKind::Character, "villager", 336.0, 270.0) });
    m
}

#[test]
fn a_round_room_is_walked_into_through_its_doorway() {
    if !crate::common::start("round_buildings::a_round_room_is_walked_into_through_its_doorway", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("round-room");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::map::io::save(&room_map(), &root.join("maps").join("ringroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // Doorways 40 wide and 40 high to the south-east (45 degrees: walked through by keys; route
    // planning takes no narrow one at a slant) and to the south (on the column of tiles down the
    // middle: routes go through it), the wall 16 thick and 48 high.
    let door = |angle: f32| Opening { angle, size: [40.0, 40.0], sill: 0.0, picture: TextureRef::default(), ..Default::default() };
    let shape = BuildingShape { round: true, room_wall: 16.0, height: 48.0, openings: vec![door(45.0), door(0.0)], ..Default::default() };
    project.db.props.push(PropDef { building: Some(shape), hitbox: [192.0, 192.0], solid: true, ..PropDef::fresh("test_room") });
    project.db.reindex();
    std::fs::write(root.join("saves").join("start.ron"), "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"ringroom\", player_pos: (600.0, 600.0), player_facing: Up, hour: 12.0)").unwrap();
    let start = StartOptions { load: Some(root.join("saves").join("start.ron")), title: false, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    frames(&mut game, 90);
    assert_eq!(field(&game, "map"), "ringroom");
    let dist = |t: (i32, i32)| ((t.0 as f32 + 0.5) * 32.0 - ROOM.x).hypot((t.1 as f32 + 0.5) * 32.0 - ROOM.y) / 32.0;
    // The doorway's middle on the wall's outside: 96 px out at 45 degrees (the hero's hitbox is
    // 12 px above the feet: half of that below the line).
    let out = vec2(1.0, 1.0).normalize();
    let doorway = ROOM + out * 96.0 + vec2(0.0, 6.0);

    // In through the south-east doorway (screen up is the world's north-west) across the room.
    let into = walk_on(&mut game, &root, "ringroom", doorway + out * 48.0, KeyCode::Up, 100);
    eprintln!("[room] in through the doorway: {into:?}, {:.1} tiles from the middle", dist(into.1));
    // (Across the room to its far wall: its inner face is 2.5 tiles from the middle.)
    assert!(dist(into.0) > 4.0 && dist(into.1) < 2.8 && into.1 .0 < 11 && into.1 .1 < 10, "the hero walks in: {into:?}");
    // Out again the same way, far past the wall.
    let out_of = walk_on(&mut game, &root, "ringroom", ROOM, KeyCode::Down, 120);
    eprintln!("[room] out through the doorway: {out_of:?}");
    assert!(dist(out_of.1) > 4.0, "the hero walks out: {out_of:?}");
    // Elsewhere the ring holds the hero in (screen right is the world's north-east): stopped
    // inside its wall, and the same from outside.
    let held = walk_on(&mut game, &root, "ringroom", ROOM, KeyCode::Right, 150);
    let kept = walk_on(&mut game, &root, "ringroom", ROOM + vec2(140.0, -140.0), KeyCode::Left, 150);
    eprintln!("[room] at the wall: from inside {held:?} ({:.1}), from outside {kept:?} ({:.1})", dist(held.1), dist(kept.1));
    assert!(dist(held.1) < 3.0 && dist(held.1) > 1.5, "the wall holds the hero in: {held:?}");
    assert!(dist(kept.1) > 3.0, "the wall keeps the hero out: {kept:?}");

    // Near the front wall inside the room (its south) its sectors in front of the hero go down;
    // near the back wall nothing does. (`walls=DRAWN/CUT`: every sector is drawn.)
    let walls = |game: &Game| {
        let w = field(game, "walls");
        let (n, c) = w.split_once('/').unwrap();
        (n.parse::<u32>().unwrap(), c.parse::<u32>().unwrap())
    };
    walk_on(&mut game, &root, "ringroom", ROOM + vec2(0.0, 60.0), KeyCode::Up, 1);
    let front = walls(&game);
    // (The back of the room as the view shows it: its north-west, the far side of the screen.)
    walk_on(&mut game, &root, "ringroom", ROOM - vec2(40.0, 40.0), KeyCode::Up, 1);
    let back = walls(&game);
    eprintln!("[room] walls near the front wall {front:?}, near the back wall {back:?}");
    assert!(front.0 >= 18 && front.1 >= 2, "the front sectors go down: {front:?}");
    assert_eq!(back.1, 0, "near the back wall all stand: {back:?}");

    // Someone inside, reached from outside by a click: the hero walks round to the south doorway,
    // in, and talks to them.
    walk_on(&mut game, &root, "ringroom", ROOM + vec2(150.0, -40.0), KeyCode::Up, 1);
    // (The villager's tile: feet at 306, 351, off the line through the doorway.)
    let pos = game.tile_to_screen(9.0, 10.0);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    let talked = until(&mut game, 600, |g| field(g, "dialog") == "true" || field(g, "image") != "-");
    let at = tile(&game);
    eprintln!("[room] a click on the villager inside: talking {talked} at {at:?} ({:.1})", dist(at));
    assert!(talked, "the villager inside talks: {}", &game.status()[..300.min(game.status().len())]);
    assert!(at == (10, 12) || dist(at) < 2.5, "the hero came in through the south doorway to talk (its tile, or inside): {at:?}");
    // (The line shown whole, then closed.)
    for _ in 0..12 {
        if field(&game, "dialog") != "true" {
            break;
        }
        press(&mut game, KeyCode::E);
        frames(&mut game, 20);
    }
    assert_eq!(field(&game, "dialog"), "false");

    // Someone just inside the wall is not talked to through it, as across a counter: E there,
    // facing them two tiles away with the wall between, says nothing; a click walks round and in.
    let text = "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"ringroom\", player_pos: (336.0, 208.0), player_facing: Down, hour: 12.0)";
    std::fs::write(root.join("saves").join("walk.ron"), text).unwrap();
    game.load_game("walk").unwrap();
    frames(&mut game, 60);
    assert_eq!(tile(&game), (10, 6));
    press(&mut game, KeyCode::E);
    frames(&mut game, 30);
    let through = field(&game, "dialog") == "true";
    // (On the figure: a little north of its feet, which stand at the top of its tile.)
    let pos = game.tile_to_screen(10.0, 7.7);
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    let talked = until(&mut game, 900, |g| field(g, "dialog") == "true");
    let at = tile(&game);
    let line = game.status().split("dialog_text=").nth(1).unwrap_or("").chars().take(40).collect::<String>();
    eprintln!("[room] the neighbour inside the north wall: E through the wall {through}, a click: talking {talked} at {at:?} ({:.1}): {line}", dist(at));
    assert!(!through, "E doesn't talk through the wall");
    assert!(talked && line.contains("Not through the wall") && dist(at) < 2.5, "a click walks in to talk: {at:?} {line}");
}
