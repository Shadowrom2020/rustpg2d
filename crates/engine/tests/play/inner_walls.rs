//! Inside a building the inner walls of the rooms the hero isn't in stand whole (0.41): a map lit
//! *Indoors* with two rooms, one north of the other, an inner wall of twelve thin pieces between
//! them. With the hero in the north room the inner wall is one of its near walls and low; with the
//! hero in the south room it stands whole (the status field `view=`'s `walls=N/C`: C the blocks
//! drawn low). A chest in the north room just behind the inner wall keeps the pieces in front of it
//! low. The pointer on the face of the whole wall marks the floor at its foot, in the hero's room,
//! not the floor of the room behind it.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{LightMode, Map};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// The two rooms (14 x 12 tiles of wooden floor, lit *Indoors*): walls round columns 1 to 12 and
/// rows 2 to 9, the inner wall along the foot of row 5 (y 184 to 192 px): the north room rows 2
/// to 5, the south room rows 6 to 9. With a chest at tile 3, 5 when `chest`.
fn two_rooms(chest: bool) -> Map {
    let ts = 32.0;
    let mut m = Map::new("tworooms", 14, 12);
    m.lighting.mode = LightMode::Indoors;
    let floor = m.material_value("wood_floor").unwrap();
    m.ground.paint_rect((0.0, 0.0), (14.0 * ts, 12.0 * ts), floor);
    let put = |m: &mut Map, prop: &str, x: i32, y: i32| {
        let def = m.decor_slot(prop);
        m.decor.push(Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    };
    for x in 1..=12 {
        for y in [64, 192, 320] {
            put(&mut m, "grey_stone_wall_thin", x * 32 + 16, y);
        }
    }
    for y in 2..=9 {
        put(&mut m, "grey_stone_wall_thin_side", 36, (y + 1) * 32);
        put(&mut m, "grey_stone_wall_thin_side", 412, (y + 1) * 32);
    }
    if chest {
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "chest", 3.0 * ts + 16.0, 5.0 * ts + 24.0));
    }
    m
}

/// `walls=`'s blocks drawn low (in `view=`).
fn low(game: &Game) -> u32 {
    let status = game.status();
    let walls = status.split(" walls=").nth(1).unwrap_or_default().split(' ').next().unwrap_or_default().to_string();
    walls.split('/').nth(1).and_then(|c| c.parse().ok()).unwrap_or_else(|| panic!("no walls= in the status"))
}

#[test]
fn the_inner_walls_of_other_rooms_stand_whole() {
    if !crate::common::start("inner_walls::the_inner_walls_of_other_rooms_stand_whole", 960, 540, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("inner-walls");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save_at = |name: &str, map: &str, x: f32, y: f32| {
        let (x, y) = (x * 32.0 + 16.0, y * 32.0 + 16.0);
        let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({x:.1}, {y:.1}), player_facing: Up, hour: 12.0)");
        std::fs::write(root.join("saves").join(format!("{name}.ron")), text).unwrap();
    };
    rustpg_engine::map::io::save(&two_rooms(false), &root.join("maps").join("tworooms.map")).unwrap();
    rustpg_engine::map::io::save(&two_rooms(true), &root.join("maps").join("chestroom.map")).unwrap();
    // (Map, the hero's tile.) The hero far from every wall that could cover them.
    let cases = [("tworooms", (8, 3)), ("tworooms", (8, 8)), ("chestroom", (8, 8))];
    let mut game: Option<Game> = None;
    let mut lows = Vec::new();
    for (k, (map, tile)) in cases.into_iter().enumerate() {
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
        frames(game, 60);
        assert_eq!((field(game, "map").as_str(), field(game, "tile")), (map, format!("({},{})", tile.0, tile.1)));
        assert_ne!(field(game, "room"), "-", "{map}: the hero is in a room");
        lows.push(low(game));
    }
    eprintln!("[inner_walls] low walls: north {} south {} south with the chest {}", lows[0], lows[1], lows[2]);
    // The twelve pieces of the inner wall are low for the north room, whole for the south one.
    assert_eq!(lows[0], lows[1] + 12, "the inner wall is low only while the hero is north of it: {lows:?}");
    // The chest behind it keeps the pieces whose box covers it low (one or two, not all twelve).
    assert!(lows[2] > lows[1] && lows[2] < lows[0], "the pieces in front of the chest stay low: {lows:?}");

    // The pointer on the inner wall's face, 6, 20 and 40 px above its foot at tile 8, 6 (where nothing stands
    // behind it): the floor at its foot, in the south room, is marked.
    let game = game.as_mut().unwrap();
    game.load_game("case1").unwrap();
    frames(game, 30);
    let foot = game.tile_to_screen(8.5, 6.0);
    let scale = (game.tile_to_screen(9.5, 6.0).x - foot.x) / 32.0;
    for up in [6.0, 20.0, 40.0] {
        inject_mouse(Some(MouseInject { pos: foot - vec2(0.0, up * 0.866 * std::f32::consts::SQRT_2 * scale), ..Default::default() }));
        frames(game, 2);
        assert_eq!(field(game, "marked"), "tile@8,6", "the pointer {up} px up the wall's face marks the floor at its foot");
    }
    inject_mouse(None);
    // Back in the north room the wall is low again.
    game.load_game("case0").unwrap();
    frames(game, 30);
    assert_eq!(low(game), lows[0]);
}

