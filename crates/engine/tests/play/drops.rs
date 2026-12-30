//! Jumps over a *Drop* zone (a pit, a ledge) and back, on a scratch copy of the example: in a test room with a pit two
//! tiles wide right across it, the hero jumps it by a click with three tiles of floor on the far side (the 10-ft run-up and
//! the edge), by the keys the same, and from a ledge two tiles deep, where no run-up fits, by a standing jump when strong
//! enough for half the distance, else not at all. In the example's old mine the party gets back from the shaft's far side,
//! where Grumbold stands and the climb out of the shaft ends: by a click and by the keys, and a weak hero on foot past it.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{CollisionOverride, Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

fn tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let v: Vec<i32> = t.trim_matches(|c| c == '(' || c == ')').split(',').map(|n| n.parse().unwrap()).collect();
    (v[0], v[1])
}

/// A left click on the middle of tile `x, y`.
fn click(game: &mut Game, x: i32, y: i32) {
    let pos = game.tile_to_screen(x as f32, y as f32);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// A game on map `map` with the hero on tile `at`, their Strength `strength`.
fn game_on(root: &std::path::Path, map: &str, at: (i32, i32), strength: i32) -> Game {
    rustpg_engine::srd::dice::seed(7);
    let mut project = Project::load(root).expect("the example loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.stats = Some(StatBlock { abilities: Abilities([strength, 8, 14, 8, 12, 10]), hp: 100, ac: 10, speed_ft: 30, ..Default::default() });
    let pos = vec2(at.0 as f32 * 32.0 + 16.0, at.1 as f32 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { map: Some(map.into()), pos: Some(pos), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == map && !g.fading()), "{}", game.status());
    game.console_command("defeat_enemies()");
    frames(&mut game, 30);
    game
}

/// The room: 20 x 9 tiles of grass, a pit on columns 9 and 10 the whole height, the far side `deep` tiles deep (walled after).
fn pit(root: &std::path::Path, deep: i32) {
    let mut m = Map::new("pitroom", 20, 9);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 9.0 * 32.0), grass);
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: "pit".into(), x: 9, y: 0, w: 2, h: 9, kind: ZoneKind::Drop { height_ft: 20, target_map: String::new(), target_spawn: String::new() }, triggers: vec![], loot: None, shape: ZoneShape::default() });
    for y in 0..9 {
        m.set_collision(11 + deep as u32, y, CollisionOverride::Solid);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/pitroom.map")).unwrap();
}

#[test]
fn a_pit_is_jumped_back_from_a_narrow_ledge() {
    if !crate::common::start("drops::a_pit_is_jumped_back_from_a_narrow_ledge", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("drops_pit");
    let root = tmp.join("proj");
    example_copy(&root);
    // Three tiles deep: the run-up of 10 ft and the edge.
    pit(&root, 3);
    let mut game = game_on(&root, "pitroom", (12, 4), 12);
    click(&mut game, 5, 4);
    assert!(until(&mut game, 200, |g| tile(g) == (5, 4)), "jumped back by a click: {}", game.status());
    assert_eq!(field(&game, "fall"), "-", "no fall: {}", game.status());
    // Two tiles deep, no room for a run-up: 20 Strength jumps the 10 ft standing, 12 doesn't.
    pit(&root, 2);
    for (strength, over) in [(20, true), (12, false)] {
        let mut game = game_on(&root, "pitroom", (12, 4), strength);
        click(&mut game, 5, 4);
        assert_eq!(until(&mut game, 200, |g| tile(g) == (5, 4)), over, "Strength {strength}: {}", game.status());
        assert_eq!(field(&game, "fall"), "-", "never planned into the pit: {}", game.status());
    }
}

#[test]
fn the_old_mines_shaft_has_a_way_back() {
    if !crate::common::start("drops::the_old_mines_shaft_has_a_way_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("drops_mine");
    let root = tmp.join("proj");
    example_copy(&root);
    // By a click, too weak for the jump: round the shaft.
    let mut game = game_on(&root, "mine", (44, 7), 8);
    click(&mut game, 40, 7);
    assert!(until(&mut game, 400, |g| tile(g) == (40, 7)), "back by a click: {}", game.status());
    assert_eq!(field(&game, "fall"), "-", "{}", game.status());
    // By the keys, straight at it from the far wall: over it (Left and Up together walk along the row).
    let mut game = game_on(&root, "mine", (45, 7), 12);
    inject(&[KeyCode::Left, KeyCode::Up], &[]);
    let over = until(&mut game, 100, |g| tile(g).0 <= 40);
    inject(&[], &[]);
    frames(&mut game, 10);
    assert!(over, "jumped by the keys: {}", game.status());
    assert_eq!(field(&game, "fall"), "-", "{}", game.status());
}
