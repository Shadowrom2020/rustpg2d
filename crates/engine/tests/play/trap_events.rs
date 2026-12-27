//! What traps and chasms set off (`runtime/traps.rs`, `runtime/chasms.rs`): a trap walked into springs, once, and its
//! *Trap sprung* event runs; one the hero found is disarmed with E, by hand, and its *Trap disarmed* event runs in place of
//! the other; one that needs tools stays armed without them; a script disarms one. Whoever falls into a chasm fires the map's
//! *Fell into a chasm*, a character its own too.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::ground::{ChasmFloor, MaterialDef};
use rustpg_engine::map::{Zone, ZoneKind, ZoneShape};
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::traps::TrapSpec;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, list, press, put, FOE};

fn count(on: TriggerOn, var: &str) -> Trigger {
    Trigger { actions: vec![Action::SetVar { name: var.into(), op: VarOp::Add, value: 1 }], ..Trigger::new(on) }
}

/// The room: the hero at 3,6 (240 hit points); the trap *pit* at 6,6, which can't be found and does 6; *wire* at 12,6, found at once,
/// cut without a check; *plate* at 12,10, found at once, for thieves' tools alone; *spikes* at 14,2; a chasm on columns 20 to 22; *Foe* at 18,8.
fn room(tmp: &Scratch) -> Game {
    let mut game = testroom::open(
        tmp,
        "traproom",
        30,
        (3, 6),
        |m| {
            for (name, x, y, detect_dc, disarm_dc) in [("pit", 6, 6, 0, 12), ("wire", 12, 6, 1, 1), ("plate", 12, 10, 1, 12), ("spikes", 14, 2, 0, 12)] {
                let uid = m.alloc_uid();
                let trap = TrapSpec { detect_dc, disarm_dc, damage: "6".into(), ..Default::default() };
                let triggers = vec![count(TriggerOn::TrapSprung, &format!("t_{name}_sprung")), count(TriggerOn::TrapDisarmed, &format!("t_{name}_disarmed"))];
                m.zones.push(Zone { uid, name: name.into(), x, y, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers, loot: None, shape: ZoneShape::default() });
            }
            let foe = put(m, EntityKind::Character, FOE, "Foe", 18, 8);
            m.entities.iter_mut().find(|e| e.uid == foe).unwrap().triggers.push(count(TriggerOn::Fell, "t_foe_fell"));
            m.triggers.push(count(TriggerOn::Fell, "t_fell"));
            let chasm = m.material_value("t_chasm").unwrap();
            m.ground.paint_rect((20.0 * 32.0, 0.0), (23.0 * 32.0, 12.0 * 32.0), chasm);
        },
        |p| {
            let grass = p.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
            p.db.materials.push(MaterialDef { id: "t_chasm".into(), name: "Chasm".into(), depth: 64.0, floor: ChasmFloor::Dark, ..grass });
            p.config.day_minutes = 0.0;
            // (The foe looks on: it is there to be pushed.)
            let foe = p.db.characters.iter_mut().find(|c| c.id == FOE).unwrap();
            (foe.hostile, foe.behavior, foe.faction) = (false, rustpg_engine::defs::Behavior::Static, String::new());
        },
    );
    testroom::hit_points(&mut game, 240, 240);
    game
}

fn vars(game: &Game, names: [&str; 2]) -> [i64; 2] {
    names.map(|n| game.world.var(n))
}

/// The hero is on tile `x`, `y` (put there), looking right.
fn stand(game: &mut Game, x: i32, y: i32) {
    ask(game, &format!(r#"place("player", {x}, {y})"#));
    assert!(until(game, 60, |g| field(g, "tile") == format!("({x},{y})")), "{}", field(game, "tile"));
    ask(game, r#"face("player", "right")"#);
    frames(game, 3);
}

#[test]
fn a_trap_springs_or_is_disarmed_and_its_events_run() {
    if !crate::common::start("trap_events::a_trap_springs_or_is_disarmed_and_its_events_run", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("trap_events");
    let mut game = room(&tmp);
    let g = &mut game;

    // Walked into: it springs, does its damage and runs its event; walked over again it is sprung for good.
    assert_eq!(ask(g, r#"trap_state("pit")"#), "armed");
    ask(g, r#"walk_to("player", 6, 6)"#);
    assert!(until(g, 200, |g| field(g, "tile") == "(6,6)"), "{}", field(g, "tile"));
    frames(g, 5);
    assert_eq!((g.world.hero.hp, vars(g, ["t_pit_sprung", "t_pit_disarmed"])), (Some(234), [1, 0]));
    assert_eq!(ask(g, r#"trap_state("pit")"#), "sprung");
    stand(g, 4, 6);
    stand(g, 6, 6);
    frames(g, 5);
    assert_eq!((g.world.hero.hp, vars(g, ["t_pit_sprung", "t_pit_disarmed"])), (Some(234), [1, 0]), "once");

    // Found beside it (the passive look, once a second), then disarmed with E; walked over it does nothing any more.
    stand(g, 11, 6);
    assert!(until(g, 100, |g| list(g, "traps").contains(&"wire:found@12,6".to_string())), "{}", g.status());
    press(g, KeyCode::E);
    assert!(until(g, 40, |g| list(g, "traps").contains(&"wire:disarmed@12,6".to_string())), "{:?}", list(g, "traps"));
    frames(g, 3);
    stand(g, 12, 6);
    frames(g, 5);
    assert_eq!((g.world.hero.hp, vars(g, ["t_wire_sprung", "t_wire_disarmed"])), (Some(234), [0, 1]));

    // One with a DC wants thieves' tools: without them it stays as it is, and springs under whoever steps on it.
    stand(g, 11, 10);
    assert!(until(g, 100, |g| list(g, "traps").contains(&"plate:found@12,10".to_string())), "{:?}", list(g, "traps"));
    press(g, KeyCode::E);
    frames(g, 5);
    assert!(field(g, "toasts").contains("tools") || g.status().contains("You need thieves' tools"), "{}", g.status());
    assert!(list(g, "traps").contains(&"plate:found@12,10".to_string()), "{:?}", list(g, "traps"));
    stand(g, 12, 10);
    frames(g, 5);
    assert_eq!((g.world.hero.hp, vars(g, ["t_plate_sprung", "t_plate_disarmed"])), (Some(228), [1, 0]));

    // A script (a lever) disarms one by its name: its event runs, once.
    ask(g, r#"disarm_trap("spikes")"#);
    frames(g, 5);
    ask(g, r#"disarm_trap("spikes")"#);
    frames(g, 5);
    assert_eq!((ask(g, r#"trap_state("spikes")"#).as_str(), vars(g, ["t_spikes_sprung", "t_spikes_disarmed"])), ("disarmed", [0, 1]));
}

#[test]
fn a_fall_into_a_chasm_runs_the_maps_and_the_characters_events() {
    if !crate::common::start("trap_events::a_fall_into_a_chasm_runs_the_maps_and_the_characters_events", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("trap_falls");
    let mut game = room(&tmp);
    let g = &mut game;
    // Pushed about on the grass: nobody falls.
    g.chasm_command("push Foe -1 0 1");
    frames(g, 5);
    assert_eq!(vars(g, ["t_fell", "t_foe_fell"]), [0, 0]);
    // The hero falls: the map's event.
    g.chasm_command("fall player 20 4");
    // (What can be done down there is offered at once; the event runs when that menu is closed.)
    assert!(field(g, "chasm").contains("player@20,4"), "{}", field(g, "chasm"));
    press(g, KeyCode::Escape);
    assert!(until(g, 60, |g| g.world.var("t_fell") == 1), "{}", g.status());
    assert_eq!((ask(g, r#"in_chasm("player")"#).as_str(), vars(g, ["t_fell", "t_foe_fell"])), ("true", [1, 0]));
    assert!(g.world.hero.hp < Some(240), "the fall hurt: {:?}", g.world.hero.hp);
    // The foe pushed over the rim (a save it can't make): the map's and its own.
    let said = g.chasm_command("push Foe 1 0 4 dc 60");
    assert!(until(g, 60, |g| g.world.var("t_foe_fell") == 1), "{said} {} {}", field(g, "chasm"), g.status());
    frames(g, 5);
    assert_eq!((ask(g, r#"in_chasm("Foe")"#).as_str(), vars(g, ["t_fell", "t_foe_fell"])), ("true", [2, 1]));
}
