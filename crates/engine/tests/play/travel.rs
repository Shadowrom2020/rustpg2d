//! Travel on the example's world map (0.38): a script opens the travel screen (*Open world map*),
//! a route closed by a flag says why and opens once the flag is set, Esc leaves; the journey to the
//! harbour moves the clock by the road's hours and feeds the party from its bag at midnight (food
//! and water on; the waterskins drunk are kept, empty), the harbour's map is entered at its spawn
//! point, what lasts (a condition, a concentration) run down by the road's hours; a game saved halfway loads into the same journey and finishes it. (Walking into a *World
//! exit* is the autoplay runs' part.)

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, RoadEncounters, StartOptions};
use rustpg_engine::state::WorldState;

use crate::common::{example_copy, frames, until, Scratch};

const WORLD: &str = "emberbrook_region";

/// A field of the status line, braces and all (`travel={open world=…}`).
fn said(game: &Game, name: &str) -> String {
    let status = game.status();
    let Some(at) = status.find(&format!(" {name}=")) else { panic!("no {name}= in the status") };
    let rest = &status[at + name.len() + 2..];
    let end = if rest.starts_with('{') { rest.find('}').map_or(rest.len(), |i| i + 1) } else { rest.find(' ').unwrap_or(rest.len()) };
    rest[..end].to_string()
}

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn click(game: &mut Game, pos: Vec2) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 1);
}

fn settled(game: &mut Game) {
    assert!(until(game, 400, |g| !g.fading() && !g.status().contains("map= ")), "the map is entered: {}", game.status());
    frames(game, 5);
}

#[test]
fn a_journey_to_the_harbour_takes_its_hours_and_survives_a_save() {
    if !crate::common::start("travel::a_journey_to_the_harbour_takes_its_hours_and_survives_a_save", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("travel");
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/travel_test.rhai"), format!("fn travel_test() {{ open_world_map(\"{WORLD}\"); }}\nfn travel_quiet() {{}}\n")).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.rules.food_water = true;
    project.config.rules.forced_march = true;
    // (The hill path closed by a flag, for the refusal.)
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    let hill = w.routes.iter_mut().find(|r| r.to == "old_mine" || r.from == "old_mine").expect("a route to the old mine");
    hill.needs.flag = "hill_gate_open".into();
    hill.needs.text = "The hill gate is shut.".into();
    w.places.iter_mut().for_each(|p| p.known = true);
    // (The coast road: on foot, the way the screen picks first; the brook beside it is a boat's.)
    let road = w.route("coast_road").expect("the coast road to the harbour").hours();
    // (The road's storm on the way is `roadside`'s part: left out here.)
    w.routes.iter_mut().for_each(|r| r.events.clear());
    // (Without the village's intro: a cut-scene of nothing instead of its Map enter events.)
    let mut game = Game::new(project, StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), cutscene: Some("travel_quiet".into()), ..Default::default() }).expect("the game starts");
    // (Nor are monsters met on the way: also `roadside`'s.)
    game.set_road_encounters(RoadEncounters::Never);
    settled(&mut game);
    assert_eq!(said(&game, "world_place"), format!("{WORLD}/village"), "the village is a place of the region");

    // The story opens the world map (an Open world map action through the script function).
    game.world.give_item("rations-1-day", 2);
    game.world.give_item("waterskin", 2);
    game.world.clock.hour = 20.0;
    game.run_script("travel_test");
    assert!(until(&mut game, 60, |g| said(g, "travel").starts_with("{open")), "the travel screen opens: {}", game.status());
    assert!(said(&game, "travel").contains("at=village"), "{}", said(&game, "travel"));

    // The hill path is closed: picked, it says why, and confirming refuses.
    let mine = game.travel_place_pos("old_mine").expect("the old mine is shown");
    click(&mut game, mine);
    assert!(said(&game, "travel").contains("closed=\"The hill gate is shut.\""), "{}", said(&game, "travel"));
    press(&mut game, "e");
    assert_eq!(said(&game, "journey"), "-", "no journey on a closed road");
    game.world.set_flag("hill_gate_open", true);
    frames(&mut game, 2);
    assert!(said(&game, "travel").contains("route="), "open once the flag is set: {}", said(&game, "travel"));

    // Esc leaves without travelling.
    press(&mut game, "escape");
    assert_eq!(said(&game, "travel"), "-");
    assert_eq!(said(&game, "map"), "village");

    // Again, and to the harbour by two clicks: the journey starts.
    game.run_script("travel_test");
    assert!(until(&mut game, 60, |g| said(g, "travel").starts_with("{open")));
    let harbour = game.travel_place_pos("harbour").expect("the harbour is shown");
    click(&mut game, harbour);
    let route = said(&game, "travel");
    assert!(route.contains("pick=harbour") && route.contains("route="), "{route}");
    let (start_hour, rations) = (game.world.clock.hour, game.world.item_count("rations-1-day"));
    // (A condition of a day and a spell concentrated on for a day: they run down on the way.)
    let deafened = rustpg_engine::srd::conditions::ActiveCondition { condition: Some(rustpg_engine::srd::Condition::Deafened), remaining: Some(86400.0), ..Default::default() };
    game.world.hero.effects.push(deafened);
    game.world.hero.effects.push(rustpg_engine::srd::conditions::ActiveCondition { remaining: Some(86400.0), source: "blur@player".into(), ..Default::default() });
    game.world.hero.concentration = Some(("blur@player".into(), 86400.0));
    click(&mut game, harbour);
    assert!(said(&game, "journey").contains("to=harbour"), "{}", game.status());

    // Halfway: saved (F5 works on the travel screen).
    assert!(until(&mut game, 400, |g| g.world.travel.journey.as_ref().is_some_and(|j| j.progress() > 0.4)), "the journey goes on: {}", said(&game, "journey"));
    game.save_game("mid").expect("saved during the journey");
    game.finish_writes();
    let text = std::fs::read_to_string(tmp.join("proj/saves/mid.ron")).unwrap();
    let saved = WorldState::from_ron(&text).expect("the save reads");
    let j = saved.travel.journey.as_ref().expect("the save holds the journey");
    assert!(j.to == "harbour" && j.done > 0.0 && j.done < j.hours, "{j:?}");

    // Arrival: the harbour's map, the road's hours on the clock, a ration eaten at midnight.
    assert!(until(&mut game, 600, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert_eq!(said(&game, "world_place"), format!("{WORLD}/harbour"));
    let hours = (game.world.clock.hour - start_hour).rem_euclid(24.0);
    // (The fade into the harbour's map adds a game minute or so.)
    assert!((hours - road).abs() < 0.1, "{hours} hours passed, the road takes {road}");
    let deaf = game.world.hero.effects.iter().find(|a| a.condition == Some(rustpg_engine::srd::Condition::Deafened)).and_then(|a| a.remaining).unwrap_or(0.0);
    let conc = game.world.hero.concentration.as_ref().map_or(0.0, |c| c.1);
    for (what, left) in [("the condition", deaf), ("the concentration", conc)] {
        assert!((86400.0 - left - road * 3600.0).abs() < 120.0, "{what} ran down by the road's {road} hours: {left} s left of a day");
    }
    assert!(start_hour + road >= 24.0 && game.world.item_count("rations-1-day") < rations, "a ration was eaten at midnight: {}", said(&game, "survival"));
    assert_eq!((game.world.item_count("waterskin"), game.world.item_count("waterskin_empty")), (0, 2), "a day's water drunk, the skins kept empty");

    // The save from halfway loads into the journey, which finishes by itself.
    game.load_game("mid").expect("the save loads");
    assert!(until(&mut game, 400, |g| said(g, "travel").starts_with("{open") && g.world.travel.journey.is_some()), "the journey is under way again: {}", game.status());
    assert!(until(&mut game, 600, |g| g.world.travel.journey.is_none()), "and ends");
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
}

#[test]
fn a_road_of_days_camps_each_night_with_a_long_rest() {
    if !crate::common::start("travel::a_road_of_days_camps_each_night_with_a_long_rest", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("travel_days");
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/travel_test.rhai"), format!("fn travel_test() {{ travel_to(\"{WORLD}\", \"harbour\"); }}\nfn travel_quiet() {{}}\n")).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.rules.food_water = true;
    project.config.rules.forced_march = true;
    // (The coast road three days long.)
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    let road = w.routes.iter_mut().find(|r| r.id == "coast_road").expect("the coast road");
    road.time = 3.0;
    road.unit = rustpg_engine::worldmaps::TimeUnit::Days;
    // (Nothing on the way: the storm and the monsters are `roadside`'s part.)
    road.events.clear();
    let mut game = Game::new(project, StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), cutscene: Some("travel_quiet".into()), ..Default::default() }).expect("the game starts");
    game.set_road_encounters(RoadEncounters::Never);
    settled(&mut game);
    // (Enough to eat and drink: a waterskin is half a day's water.)
    game.world.give_item("rations-1-day", 4);
    game.world.give_item("waterskin", 8);
    game.world.clock.hour = 9.0;
    let (start, day) = (game.world.total_hours(), game.world.clock.day);
    game.run_script("travel_test");
    assert!(until(&mut game, 60, |g| g.world.travel.journey.is_some()), "Travel to starts the journey: {}", game.status());
    // (The long rests taken on the way, as they happen.)
    let rests = std::cell::RefCell::new(Vec::<f64>::new());
    let ended = until(&mut game, 800, |g| {
        if let Some(t) = g.world.person.last_long_rest.filter(|t| *t > start && rests.borrow().last() != Some(t)) {
            rests.borrow_mut().push(t);
        }
        g.world.travel.journey.is_none()
    });
    assert!(ended, "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert_eq!(game.world.clock.day, day + 3, "three days on the clock");
    // Every night's camp a long rest, a day apart (the last one ends on arrival): none refused as too soon.
    let after: Vec<i64> = rests.borrow().iter().map(|t| (t - start).round() as i64).collect();
    assert_eq!(after, vec![24, 48, 72], "the camps' long rests, hours after leaving");
    assert_eq!(rustpg_engine::srd::conditions::exhaustion(&game.world.hero.effects), 0, "fed, watered and rested: {}", said(&game, "survival"));
    assert!(game.world.hero.survival.march < 0.1, "the march starts again after a camp: {} hours", game.world.hero.survival.march);
    assert_eq!(game.world.item_count("rations-1-day"), 1, "a ration each midnight");
}

/// A world map's music (0.48): it starts with the travel screen, what played before comes back when the screen is left
/// without a journey, and at the journey's end the map arrived at plays its own.
#[test]
fn a_world_maps_music_plays_on_the_travel_screen_and_the_journey() {
    if !crate::common::start("travel::a_world_maps_music_plays_on_the_travel_screen_and_the_journey", 640, 360, 1.0 / 20.0) {
        return;
    }
    const ROAD: &str = "music_verdant_realm";
    let tmp = Scratch::new("travel_music");
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/travel_test.rhai"), format!("fn travel_test() {{ open_world_map(\"{WORLD}\"); }}\nfn travel_quiet() {{}}\n")).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    w.music = ROAD.into();
    w.places.iter_mut().for_each(|p| p.known = true);
    w.routes.iter_mut().for_each(|r| r.events.clear());
    let mut game = Game::new(project, StartOptions { title: false, map: Some("village".into()), spawn: Some("start".into()), cutscene: Some("travel_quiet".into()), ..Default::default() }).expect("the game starts");
    game.set_road_encounters(RoadEncounters::Never);
    settled(&mut game);
    let plays = |g: &Game, id: &str| g.status().contains(&format!(" music=Some(\"{id}\") "));
    let before = said(&game, "music");
    assert!(before != format!("Some(\"{ROAD}\")"), "the village plays its own: {before}");

    // The screen opens: the world map's music fades in.
    game.run_script("travel_test");
    assert!(until(&mut game, 60, |g| said(g, "travel").starts_with("{open")), "the travel screen opens: {}", game.status());
    assert!(until(&mut game, 120, |g| plays(g, ROAD)), "the world map's music plays: {}", said(&game, "music"));

    // Esc leaves without travelling: what played before is back.
    press(&mut game, "escape");
    assert_eq!(said(&game, "travel"), "-");
    assert!(until(&mut game, 120, |g| said(g, "music") == before), "the village's music is back: {} (was {before})", said(&game, "music"));

    // The journey to the harbour: the world map's music on the way, the harbour's own at its end.
    game.run_script("travel_test");
    assert!(until(&mut game, 60, |g| said(g, "travel").starts_with("{open")));
    let harbour = game.travel_place_pos("harbour").expect("the harbour is shown");
    click(&mut game, harbour);
    click(&mut game, harbour);
    assert!(said(&game, "journey").contains("to=harbour"), "{}", game.status());
    assert!(until(&mut game, 120, |g| plays(g, ROAD)), "on the way: {}", said(&game, "music"));
    assert!(until(&mut game, 900, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert!(until(&mut game, 120, |g| !plays(g, ROAD)), "the journey's music is over at the harbour: {}", said(&game, "music"));
}
