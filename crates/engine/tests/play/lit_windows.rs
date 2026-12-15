//! A house's windows outside follow its lamps inside (0.41, *Interiors*). At night every lived-in
//! building's windows glow; Mira's house (`home_mira`, lit by its fireplace and a candle stand, no
//! scenery torch) has its two lights put out inside, the hero leaves, and outside its windows stay
//! dark while the others glow (`status` `lit_windows=GLOWING/ALL,out:home_mira`); so after a save
//! and a load. A house never entered glows as before. A house of two floors follows the lamps on both,
//! and a lamp the clock lights lights its windows outside at its hours (the second test).

use std::path::Path;

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A save at 22:00 with the hero's feet at pixel `feet` of `map`, as slot `name` (the village's
/// *Map enter* events counted as run: no intro when the hero comes out).
fn save_at(root: &Path, name: &str, map: &str, feet: (i32, i32)) {
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let fired: Vec<String> = (0..32).map(|i| format!("\"village/map/{i}\"")).collect();
    let fired = fired.join(", ");
    let state = format!(
        "(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [{fired}], current_map: \"{map}\", player_pos: ({}.0, {}.0), player_facing: Down, hour: 22.0)",
        feet.0, feet.1
    );
    std::fs::write(root.join("saves").join(format!("{name}.ron")), state).unwrap();
}

/// `lit_windows=` as (glowing, all, the insides left dark).
fn windows(game: &Game) -> (usize, usize, String) {
    let f = field(game, "lit_windows");
    let (count, out) = f.split_once(",out:").unwrap_or((&f, ""));
    let (glowing, all) = count.split_once('/').unwrap();
    (glowing.parse().unwrap(), all.parse().unwrap(), out.to_string())
}

#[test]
fn a_house_left_dark_inside_keeps_its_windows_dark() {
    if !crate::common::start("lit_windows::a_house_left_dark_inside_keeps_its_windows_dark", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("lit_windows");
    let root = tmp.join("proj");
    example_copy(&root);
    // The lights of Mira's house get names to be put out by.
    let path = root.join("maps/home_mira.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("Mira's house loads");
    for (uid, name) in [(5, "mira_fire"), (12, "mira_candle")] {
        let e = m.entities.iter_mut().find(|e| e.uid == uid).expect("the light is placed");
        e.name = name.into();
    }
    rustpg_engine::map::io::save(&m, &path).unwrap();
    save_at(&root, "outside", "village", (57 * 32 + 16, 44 * 32 + 22));
    save_at(&root, "inside", "home_mira", (5 * 32 + 16, 7 * 32 + 22));
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/outside.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    until(&mut game, 120, |g| !g.fading());
    frames(&mut game, 5);

    // Never entered: every lit building glows at night.
    let (glowing, all, out) = windows(&game);
    eprintln!("[lit_windows] at first: {glowing}/{all} out={out:?}");
    assert!(all > 1 && glowing == all && out.is_empty(), "every house glows at night before any was entered: {glowing}/{all} {out}");

    // Inside, the lights put out: what is kept says so.
    game.load_game("inside").expect("the save loads");
    until(&mut game, 120, |g| !g.fading());
    frames(&mut game, 5);
    assert_eq!(field(&game, "map"), "home_mira");
    assert_eq!(windows(&game).2, "", "a lit inside is kept as lit");
    game.console_command("set_state(\"mira_fire\", \"out\"); set_state(\"mira_candle\", \"out\");");
    frames(&mut game, 5);
    assert_eq!(windows(&game).2, "home_mira", "the house's lights are out: {}", field(&game, "props"));

    // Outside again: its windows are dark, the others glow.
    game.console_command("teleport(\"village\", \"home_mira_door\");");
    until(&mut game, 240, |g| field(g, "map") == "village" && !g.fading());
    frames(&mut game, 5);
    let (glowing, now, out) = windows(&game);
    eprintln!("[lit_windows] after leaving it dark: {glowing}/{now} out={out:?}");
    assert_eq!((glowing, now, out.as_str()), (all - 1, all, "home_mira"), "Mira's house alone stays dark");

    // So after a save and a load.
    // (Arriving runs the village's events first: saving waits for them.)
    let mut saved = game.save_game("left_dark");
    for _ in 0..300 {
        if saved.is_ok() {
            break;
        }
        frames(&mut game, 1);
        saved = game.save_game("left_dark");
    }
    saved.unwrap_or_else(|e| panic!("the game saves: {e}; {}", game.status()));
    game.load_game("outside").expect("the save loads");
    until(&mut game, 120, |g| !g.fading());
    frames(&mut game, 5);
    assert_eq!(windows(&game).0, all, "the other save knows nothing of it");
    game.load_game("left_dark").expect("the save loads");
    until(&mut game, 120, |g| !g.fading());
    frames(&mut game, 5);
    assert_eq!(windows(&game), (all - 1, all, "home_mira".to_string()), "kept in the save");
}

/// The `target_spawn` of `from`'s portal or transition to `to` (where one arrives on `to`).
fn arrival(root: &Path, from: &str, to: &str) -> String {
    let m = rustpg_engine::map::io::load(&root.join(format!("maps/{from}.map"))).expect("the map loads");
    m.zones
        .iter()
        .find_map(|z| match &z.kind {
            rustpg_engine::map::ZoneKind::Portal { target_map, target_spawn, .. } if target_map == to => Some(target_spawn.clone()),
            rustpg_engine::map::ZoneKind::Transition { target_map, target_zone } if target_map == to => Some(target_zone.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{from} leads to {to}"))
}

/// Names the lights of map `name` (every placed prop with a light in its state: `PREFIX` + its uid)
/// and gives back the console line that puts them all out; with `clock`, a lamp lit by the clock
/// alone (`clock_lamp`, 20:00 to 21:00) is placed there too.
fn name_lights(root: &Path, project: &Project, name: &str, prefix: &str, clock: bool) -> String {
    let path = root.join(format!("maps/{name}.map"));
    let mut m = rustpg_engine::map::io::load(&path).expect("the map loads");
    let mut line = String::new();
    for e in m.entities.iter_mut() {
        let Some(p) = project.db.prop(&e.def) else { continue };
        if p.window <= 0.0 && p.state_light(p.state_index(&e.state).unwrap_or(0)).is_some() {
            e.name = format!("{prefix}{}", e.uid);
            line += &format!("set_state(\"{}\", \"out\"); ", e.name);
        }
    }
    assert!(!line.is_empty(), "{name} has lights to put out");
    if clock {
        let uid = m.alloc_uid();
        let spot = m.entities.iter().find(|e| e.name.starts_with(prefix)).map(|e| (e.x + 32.0, e.y)).unwrap();
        m.entities.push(rustpg_engine::entity::EntityInstance::new(uid, rustpg_engine::entity::EntityKind::Prop, "clock_lamp", spot.0, spot.1));
    }
    rustpg_engine::map::io::save(&m, &path).unwrap();
    line
}

/// A house of two floors (the farmhouse and its cellar): its windows glow while a light burns on
/// either floor the hero has seen, and go dark once both are out; a lamp in the cellar lit by the
/// clock alone lights them outside at its hours, without the hero going in again.
#[test]
fn a_house_follows_its_lamps_on_every_floor_and_by_the_clock() {
    if !crate::common::start("lit_windows::a_house_follows_its_lamps_on_every_floor_and_by_the_clock", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("lit_floors");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut project = Project::load(&root).expect("the example loads");
    // The clock's lamp: a candle stand without light in its first state, lit from 20:00 to 21:00.
    let mut lamp = project.db.prop("candle_stand").expect("the candle stand").clone();
    let light = lamp.light.take().expect("a lit candle stand");
    let first = lamp.states.first().cloned().expect("a state");
    lamp.id = "clock_lamp".into();
    lamp.states = vec![rustpg_engine::defs::PropState { name: "lit".into(), light: Some(light), hours: Some([20.0, 21.0]), ..first }];
    project.db.props.push(lamp);
    project.db.reindex();
    let farm_out = name_lights(&root, &project, "farmhouse", "farm_", false);
    let cellar_out = name_lights(&root, &project, "farmhouse_cellar", "cellar_", true);
    let (into_farm, into_cellar, out_door) = (arrival(&root, "village", "farmhouse"), arrival(&root, "farmhouse", "farmhouse_cellar"), arrival(&root, "farmhouse", "village"));
    save_at(&root, "outside", "village", (57 * 32 + 16, 44 * 32 + 22));
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/outside.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    until(&mut game, 120, |g| !g.fading());
    frames(&mut game, 5);
    let go = |game: &mut Game, map: &str, spawn: &str| {
        game.console_command(&format!("teleport(\"{map}\", \"{spawn}\");"));
        assert!(until(game, 240, |g| field(g, "map") == map && !g.fading()), "arrived on {map}: {}", game.status());
        frames(game, 5);
    };
    let (_, all, _) = windows(&game);

    // The ground floor put out, the cellar seen lit: outside the house still glows.
    go(&mut game, "farmhouse", &into_farm);
    game.console_command(&farm_out);
    frames(&mut game, 5);
    assert_eq!(windows(&game).2, "farmhouse", "the ground floor's lights are out");
    go(&mut game, "farmhouse_cellar", &into_cellar);
    assert_eq!(windows(&game).2, "farmhouse", "the cellar is lit");
    go(&mut game, "village", &out_door);
    let seen = windows(&game);
    eprintln!("[lit_windows] the cellar lit: {seen:?}");
    assert_eq!(seen, (all, all, "farmhouse".to_string()), "the cellar's light keeps the house lit");

    // The cellar put out too: dark outside.
    go(&mut game, "farmhouse_cellar", &into_cellar);
    game.console_command(&cellar_out);
    frames(&mut game, 5);
    go(&mut game, "village", &out_door);
    game.console_command("set_hour(22.0);");
    frames(&mut game, 5);
    let seen = windows(&game);
    eprintln!("[lit_windows] both floors out: {seen:?}");
    assert_eq!(seen, (all - 1, all, "farmhouse|farmhouse_cellar".to_string()), "every floor out: the house is dark");

    // The clock lights the cellar's lamp at 20:00 and puts it out at 21:00: the windows follow at once
    // (the evening, when windows glow at all).
    game.console_command("set_hour(20.5);");
    frames(&mut game, 5);
    let seen = windows(&game);
    eprintln!("[lit_windows] 20:30: {seen:?}");
    assert_eq!(seen, (all, all, "farmhouse".to_string()), "the clock's lamp burns: the house glows");
    game.console_command("set_hour(21.5);");
    frames(&mut game, 5);
    assert_eq!(windows(&game), (all - 1, all, "farmhouse|farmhouse_cellar".to_string()), "out again at 21:00");
}
