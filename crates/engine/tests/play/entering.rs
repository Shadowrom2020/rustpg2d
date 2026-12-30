//! Being put into a zone counts as walking into it (0.47): in a room of zones that count their *Enter* and *Leave*, on a
//! scratch copy of the example, a *Teleport* on the same map into a zone runs its Enter once, one within the zone nothing,
//! one out of it Leave; so do *Put at*, a portal's other end, a drop's landing and the bottom and the rim of a chasm. A trap
//! arrived on springs, a portal arrived in doesn't take the hero back. An Enter that teleports into its own zone, two zones
//! that teleport to each other and an Enter and a Leave that undo each other end, and the next arrival counts again. A save
//! loaded inside a zone and a map entered inside one run no Enter; a save waits while a teleport is on its way. With a
//! member in front its zones are the ones that count.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

fn zone(m: &mut Map, name: &str, at: (u32, u32, u32, u32), kind: ZoneKind, triggers: Vec<Trigger>) {
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: name.into(), x: at.0, y: at.1, w: at.2, h: at.3, kind, triggers, loot: None, shape: ZoneShape::default() });
}

fn count(var: String) -> Action {
    Action::SetVar { name: var, op: VarOp::Add, value: 1 }
}

fn to(spawn: &str) -> Action {
    Action::Teleport { map: String::new(), spawn: spawn.into() }
}

/// The triggers of zone `name`: `in_NAME` and `out_NAME` count, then `enter` and `leave` run.
fn counted(name: &str, enter: Vec<Action>, leave: Vec<Action>) -> Vec<Trigger> {
    let with = |on, var: String, more: Vec<Action>| Trigger { actions: std::iter::once(count(var)).chain(more).collect(), ..Trigger::new(on) };
    vec![with(TriggerOn::Enter, format!("in_{name}"), enter), with(TriggerOn::Leave, format!("out_{name}"), leave)]
}

/// The room, 40 x 16 tiles of grass (a chasm on columns 36 and 37): the hero at (2, 2), the zones in rows below.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let grass = project.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
    project.db.materials.push(rustpg_engine::ground::MaterialDef { id: "t_chasm".into(), name: "t_chasm".into(), depth: 64.0, deadly: false, ..grass });
    let mut m = Map::new("zoneroom", 40, 16);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (40.0 * 32.0, 16.0 * 32.0), grass);
    let chasm = m.material_value("t_chasm").unwrap();
    m.ground.paint_rect((36.0 * 32.0, 0.0), (38.0 * 32.0, 16.0 * 32.0), chasm);
    let trigger = || ZoneKind::Trigger;
    let spawn = |m: &mut Map, name: &str, x, y| zone(m, name, (x, y, 1, 1), ZoneKind::Spawn, vec![]);
    spawn(&mut m, "open", 2, 2);
    // Two places in one zone.
    zone(&mut m, "plain", (6, 5, 4, 4), trigger(), counted("plain", vec![], vec![]));
    spawn(&mut m, "plain", 7, 6);
    spawn(&mut m, "plain2", 9, 8);
    // An Enter that teleports into its own zone.
    zone(&mut m, "self", (13, 5, 4, 4), trigger(), counted("self", vec![to("self")], vec![]));
    spawn(&mut m, "self", 14, 6);
    // Two that teleport to each other.
    zone(&mut m, "ping", (19, 5, 3, 3), trigger(), counted("ping", vec![to("pong")], vec![]));
    spawn(&mut m, "ping", 20, 6);
    zone(&mut m, "pong", (24, 5, 3, 3), trigger(), counted("pong", vec![to("ping")], vec![]));
    spawn(&mut m, "pong", 25, 6);
    // One whose Enter leads out and whose Leave leads in again.
    zone(&mut m, "undo", (29, 5, 3, 3), trigger(), counted("undo", vec![to("open")], vec![to("undo")]));
    spawn(&mut m, "undo", 30, 6);
    // Two portals into each other, each a zone that counts.
    for (name, other, x) in [("west", "east", 6), ("east", "west", 13)] {
        zone(&mut m, name, (x, 11, 2, 2), ZoneKind::Portal { target_map: String::new(), target_spawn: format!("in_{other}"), by_door: false }, counted(name, vec![], vec![]));
        spawn(&mut m, &format!("in_{name}"), x, 11);
    }
    // A drop that lands in "plain".
    zone(&mut m, "drop", (19, 11, 8, 4), ZoneKind::Drop { height_ft: 10, target_map: String::new(), target_spawn: "plain".into() }, counted("drop", vec![], vec![]));
    // The chasm's bottom and its rim.
    zone(&mut m, "bottom", (36, 6, 2, 4), trigger(), counted("bottom", vec![], vec![]));
    zone(&mut m, "rim", (34, 6, 2, 4), trigger(), counted("rim", vec![], vec![]));
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", 4.0 * 32.0 + 16.0, 2.0 * 32.0 + 31.0);
    e.name = "kit".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/zoneroom.map")).unwrap();
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.triggers.clear();
    }
    let mut game = Game::new(project, StartOptions { map: Some("zoneroom".into()), pos: Some(vec2(2.0 * 32.0 + 16.0, 2.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == "zoneroom" && !g.fading()), "the room: {}", game.status());
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    frames(&mut game, 10);
    game
}

/// How often zone `name` was entered and left.
fn seen(game: &Game, name: &str) -> (i64, i64) {
    let var = |v: String| game.world.story.vars.get(&v).copied().unwrap_or(0);
    (var(format!("in_{name}")), var(format!("out_{name}")))
}

fn tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let v: Vec<i32> = t.trim_matches(|c| c == '(' || c == ')').split(',').map(|n| n.parse().unwrap()).collect();
    (v[0], v[1])
}

/// A line of the console, and long enough for ten teleports to follow.
fn run(game: &mut Game, line: &str) {
    game.console_command(line);
    frames(game, 200);
    assert!(!game.fading(), "{line}: still going on: {}", game.status());
}

fn teleport(game: &mut Game, spawn: &str) {
    run(game, &format!(r#"teleport("zoneroom", "{spawn}")"#));
}

#[test]
fn a_teleport_into_a_zone_enters_it() {
    if !crate::common::start("entering::a_teleport_into_a_zone_enters_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("entering");
    let mut game = room(&tmp);
    let g = &mut game;

    // In, within, out; and once more.
    teleport(g, "plain");
    assert_eq!((tile(g), seen(g, "plain")), ((7, 6), (1, 0)), "in");
    teleport(g, "plain2");
    assert_eq!((tile(g), seen(g, "plain")), ((9, 8), (1, 0)), "within");
    teleport(g, "open");
    assert_eq!((tile(g), seen(g, "plain")), ((2, 2), (1, 1)), "out");
    // (*Put at*, as it did before.)
    run(g, r#"place("player", 7, 6)"#);
    assert_eq!(seen(g, "plain"), (2, 1), "put in");
    // (Misty Step outside a fight, the farthest free tile the way it faces, as it did before.)
    run(g, r#"place("player", 8, 1)"#);
    inject(&[KeyCode::Down, KeyCode::Left], &[]);
    frames(g, 2);
    inject(&[], &[]);
    // (Not when blinded: "an unoccupied space you can see".)
    run(g, r#"apply_condition("player", "blinded", 600)"#);
    let at = tile(g);
    assert_eq!(g.cast_out_of_fight("misty-step", None, true), Err("You can't see them"));
    assert_eq!(tile(g), at);
    run(g, r#"remove_condition("player", "blinded")"#);
    g.cast_out_of_fight("misty-step", None, true).expect("cast");
    frames(g, 60);
    assert_eq!((tile(g), seen(g, "plain")), ((8, 8), (3, 2)), "a spell's step in");
    run(g, r#"place("player", 7, 6)"#);
    // Walking out and in counts the same.
    inject(&[KeyCode::Up, KeyCode::Left], &[]);
    assert!(until(g, 100, |g| seen(g, "plain") == (3, 3)), "walked out: {}", g.status());
    inject(&[KeyCode::Down, KeyCode::Right], &[]);
    assert!(until(g, 100, |g| seen(g, "plain") == (4, 3)), "walked in: {}", g.status());
    inject(&[], &[]);

    // Loaded where it was saved: no Enter again; the next arrival counts.
    frames(g, 5);
    g.save_game("inside").expect("saved");
    teleport(g, "open");
    assert_eq!(seen(g, "plain"), (4, 4));
    g.load_game("inside").expect("loaded");
    assert!(until(g, 600, |g| field(g, "map") == "zoneroom" && !g.fading()), "loaded: {}", g.status());
    frames(g, 60);
    assert_eq!(seen(g, "plain"), (4, 3), "nothing entered by loading");
    // A save between the teleport and the zone's Enter is refused: it would lose the Enter.
    teleport(g, "open");
    g.console_command(r#"teleport("zoneroom", "plain")"#);
    let mut refused = 0;
    for _ in 0..200 {
        frames(g, 1);
        if seen(g, "plain").0 == 4 && tile(g) == (7, 6) {
            refused += 1;
            assert!(g.save_game("between").is_err(), "a save before the Enter");
        }
    }
    assert!(refused > 0 && seen(g, "plain").0 == 5, "{refused} {:?}", seen(g, "plain"));
    g.save_game("after").expect("saved after it");

    // Entering the map inside the zone: no Enter, as ever.
    let before = seen(g, "plain");
    run(g, r#"teleport("house", "")"#);
    assert_eq!(field(g, "map"), "house");
    run(g, r#"teleport("zoneroom", "plain")"#);
    assert!(until(g, 600, |g| field(g, "map") == "zoneroom" && !g.fading()), "{}", g.status());
    frames(g, 20);
    assert_eq!((tile(g), seen(g, "plain")), ((7, 6), before), "a map change into a zone");
}

#[test]
fn events_that_teleport_into_zones_end() {
    if !crate::common::start("entering::events_that_teleport_into_zones_end", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("entering_loops");
    let mut game = room(&tmp);
    let g = &mut game;
    for n in 1..=2 {
        // Into its own zone: no entering, so once per arrival.
        teleport(g, "self");
        assert_eq!((tile(g), seen(g, "self")), ((14, 6), (n, n - 1)), "its own zone");
        // To each other: each once, back where it began.
        teleport(g, "ping");
        assert_eq!((tile(g), seen(g, "ping"), seen(g, "pong")), ((20, 6), (n, 2 * n - 1), (n, n)), "to each other");
        // Out by Enter, in again by Leave, and there it ends; leaving it then goes the same round the other way.
        teleport(g, "undo");
        assert_eq!((tile(g), seen(g, "undo")), ((30, 6), (2 * n - 1, 2 * n - 1)), "out and in");
        teleport(g, "open");
        assert_eq!((tile(g), seen(g, "undo")), ((2, 2), (2 * n, 2 * n)), "in and out");
    }
}

#[test]
fn falls_portals_and_the_one_in_front() {
    if !crate::common::start("entering::falls_portals_and_the_one_in_front", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("entering_falls");
    let mut game = room(&tmp);
    let g = &mut game;

    // Through a portal into the other one: that one is entered and doesn't lead back.
    run(g, r#"place("player", 6, 11)"#);
    assert_eq!((tile(g), seen(g, "west"), seen(g, "east")), ((13, 11), (1, 1), (1, 0)), "through the portal");
    // Put into a drop: the fall lands in "plain".
    run(g, r#"place("player", 22, 12)"#);
    assert_eq!((seen(g, "drop"), seen(g, "plain")), ((1, 1), (1, 0)), "the fall's landing: {}", g.status());
    assert_eq!(tile(g), (7, 6));

    // Down into the chasm and out of it.
    run(g, r#"place("player", 35, 8)"#);
    assert_eq!((seen(g, "plain"), seen(g, "rim"), seen(g, "bottom")), ((1, 1), (1, 0), (0, 0)));
    let said = g.chasm_command("fall player 36 8");
    assert!(said.contains("player@36,8"), "{said}");
    frames(g, 60);
    assert_eq!((seen(g, "rim"), seen(g, "bottom")), ((1, 1), (1, 0)), "at the bottom: {}", g.status());
    assert!(field(g, "chasm_menu").starts_with("climb:"), "the climb is offered after the event: {}", g.status());
    assert!((0..60).any(|_| g.chasm_command("climb").starts_with("climbed")), "{}", g.status());
    frames(g, 20);
    assert_eq!((seen(g, "rim"), seen(g, "bottom")), ((2, 1), (1, 1)), "on the rim again: {}", g.status());

    // A member in front: its place counts, and a save loaded with it in front runs nothing.
    teleport(g, "open");
    run(g, r#"join_party("kit")"#);
    run(g, r#"set_leader("kit")"#);
    assert_eq!(field(g, "leader"), "kit");
    let before = seen(g, "plain").0;
    teleport(g, "plain");
    assert_eq!(seen(g, "plain").0, before + 1, "the party arrives, Kit in front: {}", g.status());
    let was = seen(g, "plain");
    g.save_game("led").expect("saved");
    g.load_game("led").expect("loaded");
    assert!(until(g, 600, |g| field(g, "map") == "zoneroom" && !g.fading()), "loaded: {}", g.status());
    frames(g, 60);
    assert_eq!(seen(g, "plain"), was, "loaded with Kit in front: {}", g.status());
}
