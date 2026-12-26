//! Encounters and events on the way (0.38), on the example's coast road to Saltmere: an encounter
//! (forced: `RoadEncounters::Always`) stops the journey and puts the party on the battle map *The
//! Wayside* with the monsters, the fight starts; stepping into the way out during the fight flees
//! back to the village with the hours walked counted; the autosave made on arrival loads into the
//! fight again, which is won, and the way out then takes the journey on to the harbour. The road's
//! storm (forbidden encounters: `RoadEncounters::Never`) waits for its question on the travel screen
//! and delays the journey by three hours, or takes it to the Wilds, which become known.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, RoadEncounters, StartOptions};
use rustpg_engine::state::WorldState;

use crate::common::{example_copy, field, frames, until, Scratch};

const WORLD: &str = "emberbrook_region";

/// `journey=` whole (`{route=… stop=encounter fight=…[outlaw wolf]}`: it holds spaces).
fn journey(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" journey=").expect("journey=");
    let rest = &status[at + 9..];
    let end = if rest.starts_with('{') { rest.find('}').map_or(rest.len(), |i| i + 1) } else { rest.find(' ').unwrap_or(rest.len()) };
    rest[..end].to_string()
}

fn in_fight(game: &Game) -> bool {
    field(game, "combat") != "off"
}

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// A left click on tile (x, y): the hero walks there.
fn click_tile(game: &mut Game, x: f32, y: f32) {
    let pos = game.tile_to_screen(x, y);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 1);
}

/// The storm's line read to its end and closed, then its question answered with answer `k`.
fn answer(game: &mut Game, k: usize) {
    let asked = |g: &Game| field(g, "dialog_text").starts_with("\"What");
    assert!(until(game, 100, |g| field(g, "dialog") == "true"), "the storm's line: {}", game.status());
    for _ in 0..4 {
        if asked(game) {
            break;
        }
        // (The first E shows the whole line, the next closes it.)
        press(game, "e");
    }
    assert!(asked(game), "the question: {}", field(game, "dialog_text"));
    // (Typed out: the question's answers show.)
    frames(game, 40);
    for _ in 0..k {
        press(game, "down");
    }
    press(game, "e");
    assert_eq!(field(game, "dialog"), "false", "answered");
}

fn settled(game: &mut Game) {
    assert!(until(game, 400, |g| !g.fading()), "the map is entered: {}", game.status());
    frames(game, 5);
}

/// The example on a scratch copy, the game started in the village (without its intro), the clock
/// at 9 in the morning. `storm`: whether the coast road keeps its storm.
fn start(tmp: &Scratch, storm: bool, mode: RoadEncounters, tweak: impl FnOnce(&mut Project)) -> Game {
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/road_test.rhai"), format!("fn road_test() {{ travel_to(\"{WORLD}\", \"harbour\"); }}\nfn road_quiet() {{}}\nfn road_win() {{ defeat_enemies(); }}\n")).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    let road = w.routes.iter_mut().find(|r| r.id == "coast_road").expect("the coast road");
    assert!(road.encounters.monsters.iter().any(|m| m.character == "outlaw") && road.events.iter().any(|e| e.id == "storm"), "the example's coast road has its monsters and its storm");
    if !storm {
        road.events.clear();
    }
    tweak(&mut project);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), cutscene: Some("road_quiet".into()), ..Default::default() }).expect("the game starts");
    // (Dice where the SRD 5.2.1's Low group, a wolf for a level 1 hero, leaves the hero standing to step out: since 0.42;
    // on 38 its bite knocked the hero prone and the way out was too far.)
    game.seed(39);
    game.set_road_encounters(mode);
    settled(&mut game);
    game.world.clock.hour = 9.0;
    game
}

#[test]
fn an_encounter_on_the_road_is_fled_then_won_and_the_journey_goes_on() {
    if !crate::common::start("roadside::an_encounter_on_the_road_is_fled_then_won_and_the_journey_goes_on", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("roadside_fight");
    // (At 60 frames a second: the hero walks by clicks.)
    let mut game = start(&tmp, false, RoadEncounters::Always, |_| {});
    assert_eq!(field(&game, "road_encounters"), "always");
    let set_out = game.world.total_hours();
    game.run_script("road_test");
    assert!(until(&mut game, 180, |g| g.world.travel.journey.is_some()), "the journey starts: {}", game.status());

    // An encounter on the way: the journey stops, the party is on the battle map, the fight starts.
    assert!(until(&mut game, 1800, |g| field(g, "map") == "wayside" && !g.fading()), "the encounter takes the party to the battle map: {}", journey(&game));
    let stopped = journey(&game);
    assert!(stopped.contains("stop=encounter fight=wayside:low:"), "{stopped}");
    assert!(until(&mut game, 600, in_fight), "the fight starts: {}", game.status());
    let walked = game.world.travel.journey.as_ref().map(|j| j.done).expect("the journey is kept");
    assert!(walked > 0.0 && walked < 6.0, "stopped on the way: {walked} h");
    // The autosave on arrival, made before the fight: the monsters still to fight.
    assert!(until(&mut game, 300, |g| field(g, "autosave") == "saved"), "the arrival is saved");
    game.finish_writes();
    let saved = WorldState::from_ron(&std::fs::read_to_string(tmp.join("proj/saves/autosave.ron")).unwrap()).expect("the autosave reads");
    let fight = saved.travel.journey.as_ref().and_then(|j| j.fight.as_ref()).expect("the autosave holds the encounter");
    assert!(saved.place.map == "wayside" && !fight.group.is_empty() && !fight.clear, "{} {fight:?}", saved.place.map);
    // (Kept: the village's arrival after the flight is autosaved over it.)
    std::fs::copy(tmp.join("proj/saves/autosave.ron"), tmp.join("proj/saves/wayside.ron")).unwrap();

    // Fled: on the hero's turn a step into the way out (the road's west end, behind the party).
    assert!(until(&mut game, 3600, |g| field(g, "combat").split(':').nth(1) == Some("player")), "the hero's turn comes: {}", field(&game, "combat"));
    let said = game.turn_command("move 0 9");
    assert!(until(&mut game, 1200, |g| journey(g).contains(" back")), "stepping out flees ({said}): {} {}", journey(&game), field(&game, "tile"));
    assert!(!in_fight(&game), "the fight is over");
    assert!(journey(&game).contains("to=village"), "back the way it came: {}", journey(&game));
    assert!(until(&mut game, 2400, |g| g.world.travel.journey.is_none()), "the way back ends: {}", journey(&game));
    settled(&mut game);
    assert_eq!(field(&game, "map"), "village");
    let away = game.world.total_hours() - set_out;
    // (The way there and back, and the fight's minutes.)
    assert!(away >= 2.0 * walked as f64 - 0.01 && away < 2.0 * walked as f64 + 0.5, "{away} hours away, {walked} walked each way");

    // The autosave from the battle map: the fight again, won this time.
    game.load_game("wayside").expect("the autosave loads");
    assert!(until(&mut game, 1200, |g| field(g, "map") == "wayside" && in_fight(g)), "the fight starts again: {}", game.status());
    assert!(journey(&game).contains("stop=encounter"), "{}", journey(&game));
    let fought_from = game.world.total_hours();
    game.run_script("road_win");
    assert!(until(&mut game, 1800, |g| !in_fight(g) && journey(g).contains(" clear")), "won: {} {}", field(&game, "combat"), journey(&game));
    assert!(game.world.travel.journey.as_ref().is_some_and(|j| !j.back), "the journey isn't turned back");
    // The fight's end and the way cleared: one autosave, one toast (with the way clear in it).
    let autosaved = |g: &Game| g.status().matches("\"Autosaved@").count();
    assert!(until(&mut game, 120, |g| autosaved(g) > 0), "autosaved: {}", game.status());
    frames(&mut game, 30);
    assert_eq!(autosaved(&game), 1, "one autosave: {}", game.status());
    game.finish_writes();
    let saved = WorldState::from_ron(&std::fs::read_to_string(tmp.join("proj/saves/autosave.ron")).unwrap()).expect("the autosave reads");
    assert!(saved.travel.journey.as_ref().and_then(|j| j.fight.as_ref()).is_some_and(|f| f.clear), "saved with the way clear");
    // The way on: walking into a way out of the battle map (the road's west end, two tiles away;
    // where the monsters fell, east, their bodies are to loot).
    click_tile(&mut game, 1.0, 9.0);
    assert!(until(&mut game, 600, |g| g.world.travel.journey.as_ref().is_some_and(|j| j.fight.is_none())), "the way out takes the road on: {} at {}", journey(&game), field(&game, "tile"));
    assert!(until(&mut game, 2400, |g| g.world.travel.journey.is_none()), "the journey ends: {}", journey(&game));
    settled(&mut game);
    assert_eq!(field(&game, "map"), "harbour");
    let rest = game.world.total_hours() - fought_from;
    assert!(rest >= 6.0 - walked as f64 - 0.01 && rest < 6.0 - walked as f64 + 0.75, "the rest of the road: {rest} hours, {walked} were walked before the fight");
}

#[test]
fn a_foe_that_got_away_leaves_the_way_clear() {
    if !crate::common::start("roadside::a_foe_that_got_away_leaves_the_way_clear", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("roadside_fled");
    // (Every monster of the road runs from the first blow on: nobody is beaten, all get away.)
    let mut game = start(&tmp, false, RoadEncounters::Always, |p| {
        for d in &mut p.db.characters {
            if let rustpg_engine::defs::Behavior::Chase { flee_below, .. } = &mut d.behavior {
                *flee_below = 2.0;
            }
            if let Some(s) = &mut d.stats {
                (s.speed_ft, s.initiative) = (90, Some(-90));
            }
        }
    });
    game.world.person.own.max_hp = 500;
    game.world.hero.hp = Some(500);
    game.run_script("road_test");
    assert!(until(&mut game, 1200, |g| field(g, "map") == "wayside" && in_fight(g)), "the encounter: {}", game.status());
    game.turn_command("fast on");
    // (The hero only ends their turns: nobody falls.)
    for _ in 0..12 {
        if !until(&mut game, 1200, |g| !in_fight(g) || field(g, "combat").split(':').nth(1) == Some("player")) || !in_fight(&game) {
            break;
        }
        game.turn_command("end");
        frames(&mut game, 2);
    }
    assert!(!in_fight(&game), "they are gone: {}", field(&game, "combat"));
    assert!(until(&mut game, 300, |g| journey(g).contains(" clear")), "the way is clear: {}", journey(&game));
    // The way out goes on to the harbour, not back.
    click_tile(&mut game, 1.0, 9.0);
    assert!(until(&mut game, 600, |g| g.world.travel.journey.as_ref().is_some_and(|j| j.fight.is_none())), "the way out: {} at {}", journey(&game), field(&game, "tile"));
    assert!(journey(&game).contains("to=harbour") && !journey(&game).contains(" back"), "{}", journey(&game));
}

#[test]
fn the_storm_on_the_road_delays_the_journey_or_takes_it_to_the_wilds() {
    if !crate::common::start("roadside::the_storm_on_the_road_delays_the_journey_or_takes_it_to_the_wilds", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("roadside_storm");
    let mut game = start(&tmp, true, RoadEncounters::Never, |_| {});
    assert!(game.world.travel.known_places.get(WORLD).is_none_or(|k| !k.contains("wilds")), "the Wilds aren't known at the start");
    game.save_game("before").expect("saved");
    game.finish_writes();

    // Halfway: the storm's question over the travel screen; the journey waits for it.
    let set_out = game.world.total_hours();
    game.run_script("road_test");
    assert!(until(&mut game, 600, |g| journey(g).contains("stop=event:storm")), "the storm stops the journey: {}", journey(&game));
    assert!(field(&game, "travel").starts_with("{open"), "on the travel screen: {}", field(&game, "travel"));
    let halfway = game.world.travel.journey.as_ref().map(|j| j.done).unwrap();
    assert!((halfway - 3.0).abs() < 0.01, "halfway: {halfway}");
    assert!(game.save_game("storm").is_err(), "no saving while the event runs");
    // (Its dialog over the screen: the skip line under it is gone.)
    assert_eq!(game.travel_hint(), None, "no hint behind the storm's dialog");
    frames(&mut game, 40);
    assert_eq!(game.world.travel.journey.as_ref().map(|j| j.done), Some(halfway), "the journey waits");
    // The line read, the question answered: wait it out (the first answer).
    answer(&mut game, 0);
    assert!(game.travel_hint().is_some_and(|h| h.contains("skip")), "on the way again: skip, {:?}", game.travel_hint());
    let waiting = journey(&game);
    assert!(waiting.contains(" delay=") && !waiting.contains("stop=") && waiting.contains("progress=0.50"), "waiting it out delays the journey: {waiting}");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", journey(&game));
    settled(&mut game);
    assert_eq!(field(&game, "map"), "harbour");
    let hours = game.world.total_hours() - set_out;
    assert!((hours - 9.0).abs() < 0.2, "six hours on the road and three under the cliffs: {hours}");

    // Again from the village: the trail inland, a detour to the Wilds, known from then on.
    game.load_game("before").expect("the save loads");
    settled(&mut game);
    let set_out = game.world.total_hours();
    game.run_script("road_test");
    assert!(until(&mut game, 600, |g| journey(g).contains("stop=event:storm")), "the storm again: {}", journey(&game));
    answer(&mut game, 1);
    assert!(until(&mut game, 100, |g| journey(g).contains("to=wilds")), "the trail inland: {}", journey(&game));
    assert!(game.world.travel.known_places.get(WORLD).is_some_and(|k| k.contains("wilds")), "the Wilds are known");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the detour ends: {}", journey(&game));
    settled(&mut game);
    assert_eq!(field(&game, "map"), "wilds");
    assert_eq!(field(&game, "world_place"), format!("{WORLD}/wilds"));
    let hours = game.world.total_hours() - set_out;
    assert!((hours - 6.0).abs() < 0.2, "three hours to the storm, the three left to the Wilds: {hours}");
}
