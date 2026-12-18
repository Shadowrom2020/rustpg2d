//! The water's field is made beside the game (0.41, `render/water.rs`): a map entered, a decoration
//! moved in the water, the ground painted never make it in the frame. Pinned without clocks: the
//! frame that asks for a field it hasn't yet gets the last one of the map, its coarse one or none
//! (never one made there), a decoration moved mends the same texture on the card, and a picture of
//! a map waits for its field. The Wilds (4,096 cells a side) get a texel a cell; entered from
//! another map they show with their coarse field, the detailed one replacing it when it is done.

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
        map.decor.push(rustpg_engine::decor::Decor { def: 0, x: 3100 + k * 47, y: 3100 + (k * 131) % 1800, flip: false, state: 0, layer: Default::default(), angle: 0 });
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
    assert_eq!(field.detail_from, f64::NEG_INFINITY, "waited for: its banks show at once");
    assert_eq!(renderer.water_said("lake"), "8");
    assert!(field.shown([vec2(3000.0, 3000.0), vec2(4000.0, 3000.0), vec2(4000.0, 4000.0), vec2(3000.0, 4000.0)]));
    assert!(!field.shown([vec2(100.0, 100.0), vec2(900.0, 100.0), vec2(900.0, 900.0), vec2(100.0, 900.0)]));

    // A decoration moved in the water, one placed: the field drawn meanwhile is the one there was,
    // and the one after is the same on the card, mended (twice: the first change keeps what mends
    // it, made anew beside the frames; the second mends it).
    for step in 0..2 {
        map.decor[step].x += 40;
        map.decor.push(rustpg_engine::decor::Decor { def: 0, x: 4400 + step as i32 * 90, y: 4300, flip: false, state: 0, layer: Default::default(), angle: 0 });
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
    assert_eq!((field.px, field.detail_from), (8.0, f64::NEG_INFINITY), "a picture shows the detailed field whole");

    // Drawn frame by frame (as a map entered is): the coarse field first, without its banks; the
    // detailed one after it fades them in from when it arrived.
    let mut frames = GroundRenderer::new();
    let mut coarse = None;
    let detailed = loop {
        let f = drawn(&mut frames, &map, &db, &assets);
        match f {
            Some(f) if f.px == 8.0 => break f,
            Some(f) => coarse = Some(f),
            None => {}
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let coarse = coarse.expect("a coarse field drawn meanwhile");
    assert!(coarse.px > 8.0 && coarse.detail_from == f64::INFINITY, "the coarse field shows no banks");
    assert!(detailed.detail_from.is_finite(), "the detailed one fades its banks in");
}

/// The first texel where two fields' texels on the card differ (None: they are equal).
fn first_difference(a: &[[u8; 8]], b: &[[u8; 8]], w: usize) -> Option<(usize, usize, [u8; 8], [u8; 8])> {
    if a.len() != b.len() {
        return Some((usize::MAX, usize::MAX, [0; 8], [0; 8]));
    }
    a.iter().zip(b).position(|(x, y)| x != y).map(|i| (i % w, i / w, a[i], b[i]))
}

/// The editor's map view mends its water field as the ground is painted
/// (`GroundRenderer::mend_water`): water at the lake's bank, ground into it, the river cut, a stroke
/// far from any water, each undone as the editor's undo does it (the cells set back): every time the
/// field on the card holds what a field made anew holds, a texel for a texel, and it stays the same
/// texture on the card (the pages that changed sent again, not a new texture).
#[test]
fn a_ground_stroke_mends_the_field_on_the_card() {
    if !crate::common::start("water_field::a_ground_stroke_mends_the_field_on_the_card", 640, 360, 1.0 / 20.0) {
        return;
    }
    let (mut map, db) = lake();
    let assets = Assets::empty(32.0);
    let mut renderer = GroundRenderer::new();
    renderer.mend_water();
    let _ = drawn(&mut renderer, &map, &db, &assets);
    renderer.water_finish("lake");
    let first = drawn(&mut renderer, &map, &db, &assets).expect("the lake's field");
    assert_eq!(first.px, 8.0);
    let texture = first.texture.key();
    type Stroke<'a> = (&'a str, &'a dyn Fn(&mut Map) -> Vec<(i32, i32, u8)>);
    let strokes: [Stroke; 4] = [
        ("water at the bank", &|m| m.ground.paint_circle((3000.0, 3500.0), 60.0, 2)),
        ("ground into the lake", &|m| m.ground.paint_circle((4500.0, 4000.0), 80.0, 1)),
        ("the river cut", &|m| m.ground.paint_rect((9000.0, 3900.0), (9100.0, 4200.0), 1)),
        ("far from any water", &|m| m.ground.paint_circle((12000.0, 1000.0), 50.0, 0)),
    ];
    let check = |renderer: &mut GroundRenderer, map: &Map, what: &str| {
        let _ = drawn(renderer, map, &db, &assets);
        renderer.water_finish("lake");
        let got = drawn(renderer, map, &db, &assets).expect("a field");
        assert_eq!(renderer.water_said("lake"), "8", "{what}");
        assert_eq!(got.texture.key(), texture, "{what}: the same texture on the card, mended");
        let mut fresh = GroundRenderer::new();
        fresh.wait_for_water();
        let want = drawn(&mut fresh, map, &db, &assets).expect("a field made anew");
        let difference = first_difference(&got.texels_on_card(), &want.texels_on_card(), got.size.x as usize);
        assert!(difference.is_none(), "{what}: the field on the card differs from one made anew at {difference:?}");
    };
    let mut undo = Vec::new();
    for (what, stroke) in strokes {
        undo.push((what, stroke(&mut map)));
        check(&mut renderer, &map, what);
    }
    while let Some((what, cells)) = undo.pop() {
        for (x, y, v) in cells {
            map.ground.set(x, y, v);
        }
        check(&mut renderer, &map, &format!("{what} undone"));
    }
}

/// A map about to be entered (`Game::prepare_arrival`) starts its water field before its ground's
/// atlas is made (what the field reads of its materials comes from their definitions): the field
/// made then is the one the map is drawn with once its atlas is there, not made again.
#[test]
fn the_water_field_starts_before_the_atlas() {
    if !crate::common::start("water_field::the_water_field_starts_before_the_atlas", 640, 360, 1.0 / 20.0) {
        return;
    }
    let (map, db) = lake();
    let assets = Assets::empty(32.0);
    let mut renderer = GroundRenderer::new();
    assert!(renderer.wants(&map, &db, assets.generation), "no atlas yet");
    assert!(renderer.prepare_water(&map, &db, assets.generation), "the field is begun without the atlas");
    assert!(renderer.wants(&map, &db, assets.generation), "and no atlas was made for it");
    renderer.water_finish("lake");
    assert_eq!(renderer.water_said("lake"), "8");
    // The first frame makes the atlas; its kinds are the field's: the field is drawn, nothing made anew.
    let first = drawn(&mut renderer, &map, &db, &assets).expect("the field made ahead");
    assert_eq!(renderer.water_said("lake"), "8", "the field was not made again for the atlas's kinds");
    let second = drawn(&mut renderer, &map, &db, &assets).expect("the field");
    assert!(Rc::ptr_eq(&first, &second) && first.px == 8.0);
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
    let start = StartOptions { map: Some("harbour".into()), spawn: Some("arrive".into()), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    // (The first map's field: made beside the loading, waited for at its end.)
    assert_eq!(field(&game, "water_field"), "8", "the harbour's field when the game starts");
    // Into the Wilds: the map shows once its coarse field is there (the arrival doesn't wait for the
    // detailed one), the detailed one replaces it when it is done; back to the harbour and into the
    // Wilds again: their fields were kept.
    game.console_command("teleport wilds camp");
    assert!(until(&mut game, 400, |g| field(g, "map") == "wilds"), "the Wilds are entered");
    let now = field(&game, "water_field");
    assert!(now.starts_with("coarse:") || now == "8", "the Wilds show with their coarse field at least: {now}");
    assert!(until(&mut game, 2000, |g| field(g, "water_field") == "8"), "the Wilds' detailed field arrives: {}", field(&game, "water_field"));
    for (map, spawn) in [("harbour", "arrive"), ("wilds", "camp")] {
        game.console_command(&format!("teleport {map} {spawn}"));
        assert!(until(&mut game, 400, |g| field(g, "map") == map), "{map} is entered");
        assert_eq!(field(&game, "water_field"), "8", "{map}'s field was kept");
    }
}
