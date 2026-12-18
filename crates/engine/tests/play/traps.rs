//! Traps in a round zone (`runtime/traps.rs`): the hero notices one by its round edge, where it
//! springs, not by its rectangle. On a scratch copy of the example with a test room: a round trap
//! zone of 9 x 9 tiles anyone notices (detect DC 1); the hero two tiles off its rectangle's corner
//! (three from the circle) doesn't notice it, two tiles off the circle does.

use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::traps::TrapSpec;

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room `traptest` (20 x 16 tiles of grass) with the round trap zone `pit` at 6,4 (9 x 9).
fn test_room() -> Map {
    let mut m = Map::new("traptest", 20, 16);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 16.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let trap = TrapSpec { detect_dc: 1, damage: "1d4".into(), ..Default::default() };
    m.zones.push(Zone { uid, name: "pit".into(), x: 6, y: 4, w: 9, h: 9, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::Round });
    m
}

/// A save with the hero on tile (x, y) of the test room.
fn save_at(root: &std::path::Path, slot: &str, x: i32, y: i32) {
    let (hx, hy) = (x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"traptest\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, hour: 12.0)");
    std::fs::write(root.join(format!("saves/{slot}.ron")), text).unwrap();
}

#[test]
fn a_round_trap_zone_is_noticed_by_its_round_edge() {
    if !crate::common::start("traps::a_round_trap_zone_is_noticed_by_its_round_edge", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("traps_round");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::map::io::save(&test_room(), &root.join("maps/traptest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    // (Two tiles off the rectangle's corner, three off the circle's nearest tile, 7,5.)
    save_at(&root, "far", 4, 2);
    // (Two tiles off the circle: 5,3 to 7,5.)
    save_at(&root, "near", 5, 3);
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { title: false, load: Some(root.join("saves/far.ron")), ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "traptest" && !g.fading()), "the test room: {}", game.status());
    assert_eq!(field(&game, "tile"), "(4,2)", "the hero by the corner");
    // (Noticing is tried once a second.)
    frames(&mut game, 60);
    assert_eq!(field(&game, "traps"), "[\"pit:armed@6,4\"]", "three tiles from its round edge: not noticed");

    game.load_game("near").expect("the save by the circle loads");
    assert!(until(&mut game, 200, |g| field(g, "tile") == "(5,3)" && !g.fading()), "{}", game.status());
    assert!(until(&mut game, 60, |g| field(g, "traps") == "[\"pit:found@6,4\"]"), "two tiles from its round edge: noticed: {}", field(&game, "traps"));
}
