//! The water's field is made beside the game (0.41, `render/water.rs`): a map entered, a decoration
//! moved in the water, the ground painted never make it in the frame. Pinned without clocks: the
//! frame that asks for a field it hasn't yet gets the last one of the map, its coarse one or none
//! (never one made there), a decoration moved mends the same texture on the card, and a picture of
//! a map waits for its field. The Wilds (4,096 cells a side) get a texel a cell, and are entered
//! from another map without waiting for it.

use std::rc::Rc;

use rustpg_engine::defs::Database;
use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::ground::{MaterialDef, WaterLook};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::render::ground::GroundRenderer;
use rustpg_engine::render::water::Field;
use rustpg_engine::render::Assets;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, until, Scratch};

/// A map of 512 tiles a side (2,048 cells: a coarse field first) with a lake, a river through it
/// and decorations standing in them; its materials.
fn lake() -> (Map, Database) {
    let mut map = Map::new("lake", 512, 512);
    map.materials = vec!["grass".into(), "water".into()];
    map.ground.fill(1);
    map.ground.paint_rect((3000.0, 3000.0), (6000.0, 5000.0), 2);
    map.ground.paint_rect((0.0, 4000.0), (16383.0, 4100.0), 2);
    for k in 0..60 {
        map.decor.push(rustpg_engine::decor::Decor { def: 0, x: 3100 + k * 47, y: 3100 + (k * 131) % 1800, flip: false, state: 0, layer: Default::default() });
    }
    let db = Database { materials: vec![MaterialDef::fresh("grass"), MaterialDef { water: Some(WaterLook::default()), ..MaterialDef::fresh("water") }], ..Default::default() };
    (map, db)
}

/// The field `renderer` draws `map` with this frame.
fn drawn(renderer: &mut GroundRenderer, map: &Map, db: &Database, assets: &Assets) -> Option<Rc<Field>> {
    gfx::begin_frame();
    let ground = renderer.scene_ground(map, db, assets, Rect::new(3000.0, 3000.0, 1280.0, 720.0)).expect("the map's ground");
    gfx::end_frame();
    ground.water
}

#[test]
fn the_water_field_is_made_beside_the_frames() {
    if !crate::common::start("water_field::the_water_field_is_made_beside_the_frames", 640, 360, 1.0 / 20.0) {
        return;
    }
    let (mut map, db) = lake();
    let assets = Assets::empty(32.0);
    let mut renderer = GroundRenderer::new();
    // The first frame: none made there (its coarse field at most, which is coarser than a cell).
    let first = drawn(&mut renderer, &map, &db, &assets);
    assert!(first.as_ref().is_none_or(|f| f.px > 8.0), "the first frame made the detailed field itself");
    renderer.water_finish("lake");
    let field = drawn(&mut renderer, &map, &db, &assets).expect("the lake's field");
    assert_eq!((field.px, field.size), (8.0, vec2(2048.0, 2048.0)), "a texel a cell");
    assert_eq!(renderer.water_said("lake"), "8");
    assert!(field.shown([vec2(3000.0, 3000.0), vec2(4000.0, 3000.0), vec2(4000.0, 4000.0), vec2(3000.0, 4000.0)]));
    assert!(!field.shown([vec2(100.0, 100.0), vec2(900.0, 100.0), vec2(900.0, 900.0), vec2(100.0, 900.0)]));

    // A decoration moved in the water, one placed: the field drawn meanwhile is the one there was,
    // and the one after is the same on the card, mended (twice: the first change keeps what mends
    // it, made anew beside the frames; the second mends it).
    for step in 0..2 {
        map.decor[step].x += 40;
        map.decor.push(rustpg_engine::decor::Decor { def: 0, x: 4400 + step as i32 * 90, y: 4300, flip: false, state: 0, layer: Default::default() });
        let meanwhile = drawn(&mut renderer, &map, &db, &assets).expect("a field meanwhile");
        let before = drawn(&mut renderer, &map, &db, &assets).expect("a field");
        assert!(Rc::ptr_eq(&meanwhile, &before) && renderer.water_said("lake").ends_with("+mending") || renderer.water_said("lake") == "8", "step {step}: {}", renderer.water_said("lake"));
        renderer.water_finish("lake");
        let after = drawn(&mut renderer, &map, &db, &assets).expect("a field");
        assert_eq!(renderer.water_said("lake"), "8");
        if step == 1 {
            assert!(Rc::ptr_eq(&before, &after), "the second change mended the field on the card");
        }
    }

    // The ground painted: the last field drawn meanwhile, a new one once it is made.
    map.ground.paint_rect((8000.0, 8000.0), (8400.0, 8400.0), 2);
    let meanwhile = drawn(&mut renderer, &map, &db, &assets).expect("a field meanwhile");
    assert_eq!(meanwhile.px, 8.0);
    renderer.water_finish("lake");
    let painted = drawn(&mut renderer, &map, &db, &assets).expect("a field");
    assert!(!Rc::ptr_eq(&meanwhile, &painted), "a new field for the new ground");

    // A picture of the map waits for its field.
    let mut picture = GroundRenderer::new();
    picture.wait_for_water();
    let field = drawn(&mut picture, &map, &db, &assets).expect("the field, waited for");
    assert_eq!(field.px, 8.0);
}

/// The status line's field.
fn field(game: &Game, name: &str) -> String {
    let status = game.status();
    status.split(' ').find_map(|f| f.strip_prefix(&format!("{name}="))).unwrap_or_default().to_string()
}

#[test]
fn the_wilds_have_a_texel_a_cell() {
    if !crate::common::start("water_field::the_wilds_have_a_texel_a_cell", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("water_field");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let start = StartOptions { map: Some("wilds".into()), spawn: Some("camp".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    // (Made beside the loading, waited for at its end.)
    assert_eq!(field(&game, "water_field"), "8", "the Wilds' field when the game starts");
    // To the harbour and back: entered while the field is made beside the fade (drawn coarse, or
    // without one, until it is there), never made in a frame.
    for (map, spawn) in [("harbour", "arrive"), ("wilds", "camp")] {
        game.console_command(&format!("teleport {map} {spawn}"));
        assert!(until(&mut game, 400, |g| field(g, "map") == map), "{map} is entered");
        let now = field(&game, "water_field");
        assert!(now == "8" || now.starts_with("coarse:") || now == "making" || now == "-", "{map}: {now}");
        assert!(until(&mut game, 2000, |g| field(g, "water_field") == "8"), "{map}'s field arrives: {}", field(&game, "water_field"));
    }
}
