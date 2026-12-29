//! Long jumps in a fight (SRD 5.2.1, *Long Jump*: part of the move, the Strength score in feet after 10 feet on foot, half
//! from standing), on a scratch copy of the example: a room with a gap two tiles (10 ft) wide right across it, a *Drop* zone
//! (a pit) or a chasm, the hero with 30 ft of speed west of it and a rat with hit points enough for everything. The run-up is
//! walked as part of the move also when a shorter walk leads to the edge; without the Strength, the movement or the run-up
//! the far side is out of reach; over a chasm the jump is asked first; a foe beside the hero strikes as it leaves.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::ground::{ChasmFloor, MaterialDef};
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The hero's turn in a fight in the room (20 x 9 tiles of grass, the gap on columns 9 and 10): on tile `at` with
/// `strength`, the rat on `rat`.
fn fight(root: &std::path::Path, chasm: bool, at: (i32, i32), strength: i32, rat: (i32, i32)) -> Game {
    rustpg_engine::srd::dice::seed(7);
    let mut project = Project::load(root).expect("the example loads");
    let grass = project.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
    project.db.materials.push(MaterialDef { id: "t_chasm".into(), name: "t_chasm".into(), depth: 64.0, floor: ChasmFloor::Dark, deadly: false, ..grass });
    let mut m = Map::new("gaproom", 20, 9);
    let g = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 9.0 * 32.0), g);
    if chasm {
        let v = m.material_value("t_chasm").unwrap();
        m.ground.paint_rect((9.0 * 32.0, 0.0), (11.0 * 32.0, 9.0 * 32.0), v);
    } else {
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "pit".into(), x: 9, y: 0, w: 2, h: 9, kind: ZoneKind::Drop { height_ft: 20, target_map: String::new(), target_spawn: String::new() }, triggers: vec![], loot: None, shape: ZoneShape::default() });
    }
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "giant-rat", rat.0 as f32 * 32.0 + 16.0, rat.1 as f32 * 32.0 + 31.0);
    e.name = "Rat".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/gaproom.map")).unwrap();
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.stats = Some(StatBlock { abilities: Abilities([strength, 14, 14, 8, 12, 10]), hp: 1000, ac: 10, speed_ft: 30, ..Default::default() });
    let def = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").expect("the giant rat");
    def.behavior = rustpg_engine::defs::Behavior::Static;
    def.stats.as_mut().expect("the rat's stat block").hp = 5000;
    let pos = vec2(at.0 as f32 * 32.0 + 16.0, at.1 as f32 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { map: Some("gaproom".into()), pos: Some(pos), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == "gaproom" && !g.fading()), "{}", game.status());
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game.turn_command("fast on");
    if field(&game, "combat") == "off" {
        game.turn_command("start");
    }
    // The hero's first turn, where it was put (the rat, had it the first, may have come).
    assert!(until(&mut game, 400, |g| field(g, "combat").contains(":player:0/30")), "the hero's turn: {}", field(&game, "combat"));
    game.console_command(&format!(r#"place("player", {}, {}); place("Rat", {}, {})"#, at.0, at.1, rat.0, rat.1));
    frames(&mut game, 5);
    assert_eq!(field(&game, "tile"), format!("({},{})", at.0, at.1));
    game
}

/// Walks to `x, y` by `turn move` and waits until it stands there, `moved` feet of its 30 used.
fn walks(game: &mut Game, x: i32, y: i32, moved: &str) {
    assert_eq!(game.turn_command(&format!("move {x} {y}")), "ok");
    let there = until(game, 200, |g| field(g, "tile") == format!("({x},{y})") && field(g, "combat").contains(&format!(":player:{moved}")));
    assert!(there, "at {} with {}", field(game, "tile"), field(game, "combat"));
}

/// A left click at screen point `pos`.
fn click(game: &mut Game, pos: Vec2) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

#[test]
fn a_fighter_jumps_a_gap_as_part_of_its_move() {
    if !crate::common::start("fight_jumps::a_fighter_jumps_a_gap_as_part_of_its_move", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_jumps");
    let root = tmp.join("proj");
    example_copy(&root);
    let far = (1, 1);
    // One tile before the edge, no straight way to it long enough: a step back, the run-up, the jump. 15 ft on foot, 15 jumped.
    let mut g = fight(&root, false, (7, 4), 15, far);
    assert_eq!(["reach 11 4", "reach 12 4", "reach 8 4"].map(|w| g.turn_command(w)), ["30:jump", "-", "5"]);
    walks(&mut g, 11, 4, "30/30");
    assert_eq!((field(&g, "fall"), field(&g, "chasm_menu")), ("-".into(), "-".into()), "a pit is jumped without asking, as outside fights");
    assert!(g.turn_command("log 5").contains("jumps across"), "{}", g.turn_command("log 5"));

    // At the edge the run-up there and back leaves too little movement; a Dash gives it. From standing 15 Strength jumps 7 ft.
    let mut g = fight(&root, false, (8, 4), 15, far);
    assert_eq!(g.turn_command("reach 11 4"), "-");
    assert_eq!(g.turn_command("move 11 4"), "Too far");
    assert_eq!(g.turn_command("action dash"), "ok");
    frames(&mut g, 2);
    assert_eq!(g.turn_command("reach 11 4"), "35:jump");

    // Strength 20 jumps the 10 ft from standing; Strength 9 not even with a run-up.
    let mut g = fight(&root, false, (8, 4), 20, far);
    assert_eq!(g.turn_command("reach 11 4"), "15:jump");
    walks(&mut g, 11, 4, "15/30");
    let mut g = fight(&root, false, (6, 4), 9, far);
    assert_eq!(g.turn_command("reach 11 4"), "-");

    // The run-up already walked this turn counts, one walked along the gap doesn't.
    let mut g = fight(&root, false, (5, 4), 15, far);
    walks(&mut g, 8, 4, "15/30");
    assert_eq!(g.turn_command("reach 11 4"), "15:jump");
    let mut g = fight(&root, false, (8, 6), 15, far);
    walks(&mut g, 8, 4, "10/30");
    assert_eq!(g.turn_command("reach 11 4"), "-");

    // A foe beside it strikes as it leaves.
    let mut g = fight(&root, false, (8, 4), 20, (7, 4));
    walks(&mut g, 11, 4, "15/30");
    assert!(g.turn_command("log 6").contains("opportunity attack"), "{}", g.turn_command("log 6"));
}

#[test]
fn a_fighter_is_asked_before_it_jumps_a_chasm() {
    if !crate::common::start("fight_jumps::a_fighter_is_asked_before_it_jumps_a_chasm", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_jumps_chasm");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut g = fight(&root, true, (7, 4), 15, (1, 1));
    assert_eq!(g.turn_command("reach 11 4"), "30:jump");
    // *Stay*, then *Jump across*, by clicks on the tile over the chasm.
    for (row, tile, combat) in [("stay", "(7,4)", ":player:0/30"), ("jump", "(11,4)", ":player:30/30")] {
        let p = g.tile_to_screen(11.0, 4.0);
        click(&mut g, p);
        assert_eq!(field(&g, "chasm_menu"), "jump:10ft@11,4>jump");
        let p = g.chasm_choice_pos(row).expect("the menu's row");
        click(&mut g, p);
        frames(&mut g, 60);
        assert_eq!(field(&g, "chasm_menu"), "-");
        assert_eq!(field(&g, "tile"), tile, "{row}");
        assert!(field(&g, "combat").contains(combat), "{row}: {}", field(&g, "combat"));
    }
    assert!(field(&g, "chasm").starts_with('-'), "nobody fell: {}", field(&g, "chasm"));
}
