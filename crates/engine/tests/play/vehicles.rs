//! Mounts and vehicles on the example's world map (0.38, part 3): the horse hired in the village
//! takes the coast road in two thirds of its hours for its fare; the rowing boat the party owns goes
//! down the brook, waits at the harbour where it was left (offered there, not on the sea lane nor
//! on Gull Isle), and a game saved on its way loads into the same journey; the sea lane to Gull
//! Isle is closed without a ship ("Only by ship") or the fare, and travelled with the ship's
//! passage there and back; the ship's own table (outlaws and rats on the deck) is met on its
//! journey; with upkeep on, a waiting boat costs its upkeep at midnight, a day not paid is owed and
//! the next journey with it waits until all of it is paid; a captain's script (0.41) reads the
//! passage's fare and hours and sails with `travel_by`, refused without the fare, the voyage fading
//! out as she casts off and in at the isle.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, RoadEncounters, StartOptions};
use rustpg_engine::state::WorldState;

use crate::common::{example_copy, field, frames, until, Scratch};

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

/// The example on a scratch copy (nothing happens on the coast road but the journey), the game
/// started at `map`'s `spawn` without the village's intro, encounters forbidden, the clock at 9.
fn start(tmp: &Scratch, map: &str, spawn: &str, upkeep: bool) -> Game {
    example_copy(&tmp.join("proj"));
    std::fs::write(
        tmp.join("proj/scripts/vehicle_test.rhai"),
        format!(
            "fn vehicle_test() {{ open_world_map(\"{WORLD}\"); }}\nfn vehicle_quiet() {{}}\nfn vehicle_boat() {{ give_vehicle(\"rowing_boat\"); }}\n\
             fn captain_ask() {{ set_var(\"fare\", passage_fare(\"{WORLD}\", \"isle\")); set_var(\"hours\", passage_hours(\"{WORLD}\", \"isle\").to_int()); set_var(\"none\", passage_fare(\"{WORLD}\", \"village\")); }}\n\
             fn captain_sail() {{ travel_by(\"{WORLD}\", \"isle\", \"ship\"); }}\nfn captain_walk() {{ travel_by(\"{WORLD}\", \"village\", \"ship\"); }}\n"
        ),
    )
    .unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.rules.upkeep = upkeep;
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    // (The road's storm is `roadside`'s part.)
    w.routes.iter_mut().for_each(|r| r.events.clear());
    let mut game = Game::new(project, StartOptions { title: false, map: Some(map.into()), spawn: Some(spawn.into()), cutscene: Some("vehicle_quiet".into()), ..Default::default() }).expect("the game starts");
    game.set_road_encounters(RoadEncounters::Never);
    settled(&mut game);
    game.world.clock.hour = 9.0;
    game
}

/// The travel screen opened (by a script) and `place` picked on it.
fn pick(game: &mut Game, place: &str) {
    game.run_script("vehicle_test");
    assert!(until(game, 60, |g| said(g, "travel").starts_with("{open")), "the travel screen opens: {}", game.status());
    let at = game.travel_place_pos(place).unwrap_or_else(|| panic!("{place} is shown"));
    click(game, at);
    assert!(said(game, "travel").contains(&format!("pick={place}")), "{}", said(game, "travel"));
}

/// The way `id` chosen on the open travel screen (`foot`, `own:rowing_boat`, `passage:horse`).
fn way(game: &mut Game, id: &str) {
    let at = game.travel_button_pos(&format!("way:{id}")).unwrap_or_else(|| panic!("the way {id} is offered: {}", said(game, "travel")));
    click(game, at);
    assert!(said(game, "travel").contains(&format!("way={id} ")), "{id} chosen: {}", said(game, "travel"));
}

/// The Travel button, then the journey's end and the map entered.
fn travel(game: &mut Game) -> f64 {
    let set_out = game.world.total_hours();
    let at = game.travel_button_pos("travel").expect("the travel button");
    click(game, at);
    assert!(game.world.travel.journey.is_some(), "the journey starts: {}", said(game, "travel"));
    assert!(until(game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(game, "journey"));
    settled(game);
    game.world.total_hours() - set_out
}

#[test]
fn the_horse_hired_in_the_village_takes_the_coast_road_quicker_for_its_fare() {
    if !crate::common::start("vehicles::the_horse_hired_in_the_village_takes_the_coast_road_quicker_for_its_fare", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_horse");
    let mut game = start(&tmp, "village", "start", false);
    // (The example's picks: the horse hired out at the village, half again as fast, 25 cp an hour.)
    let w = game.project.db.world_map(WORLD).unwrap();
    let hire = w.place("village").and_then(|p| p.passage.iter().find(|s| s.vehicle == "horse")).expect("the village hires out a horse").clone();
    let road = w.route("coast_road").expect("the coast road").hours();
    let speed = game.project.db.vehicle("horse").expect("the horse").speed;
    assert!(hire.hire && speed > 1.0, "{hire:?} speed {speed}");
    let fare = (hire.fare as f32 * road).ceil() as u32;
    game.give_cp(1000);
    let money = game.money_cp();

    pick(&mut game, "harbour");
    let t = said(&game, "travel");
    assert!(t.contains("way=foot ") && t.contains("ways=foot,passage:horse") && t.contains("route=coast_road"), "on foot by default, the horse offered: {t}");
    way(&mut game, "passage:horse");
    assert!(said(&game, "travel").contains(&format!("cost={fare}")), "{}", said(&game, "travel"));
    let set_out = game.world.total_hours();
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert!(said(&game, "journey").contains(&format!("vehicle=horse(passage) paid={fare}")), "{}", said(&game, "journey"));
    assert_eq!(game.money_cp(), money - fare, "the fare paid when setting out");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    let hours = game.world.total_hours() - set_out;
    assert_eq!(said(&game, "map"), "harbour");
    assert!((hours - (road / speed) as f64).abs() < 0.1, "{hours} hours on horseback, the road takes {road} on foot");
    assert_eq!(said(&game, "vehicles"), "-", "a hired horse goes back with its owner");
}

#[test]
fn the_rowing_boat_waits_where_it_was_left_and_a_save_on_its_way_loads() {
    if !crate::common::start("vehicles::the_rowing_boat_waits_where_it_was_left_and_a_save_on_its_way_loads", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_boat");
    let mut game = start(&tmp, "village", "start", false);
    // (Finn sells it in the example; here a script gives it, where the party is.)
    assert!(game.project.db.vehicle("rowing_boat").is_some_and(|v| v.kind == "river"), "the example's rowing boat");
    game.run_script("vehicle_boat");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village")), "the boat lies in the village: {}", said(&game, "vehicles"));

    // Down the brook (the river route: the boat's kind picks it).
    pick(&mut game, "harbour");
    assert!(said(&game, "travel").contains("ways=foot,own:rowing_boat,passage:horse"), "{}", said(&game, "travel"));
    way(&mut game, "own:rowing_boat");
    assert!(said(&game, "travel").contains("route=brook"), "{}", said(&game, "travel"));
    let brook = game.project.db.world_map(WORLD).and_then(|w| w.route("brook")).unwrap().hours() / game.project.db.vehicle("rowing_boat").unwrap().speed;
    let set_out = game.world.total_hours();
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert!(said(&game, "journey").contains("vehicle=rowing_boat(own)"), "{}", said(&game, "journey"));
    assert!(until(&mut game, 400, |g| g.world.travel.journey.as_ref().is_some_and(|j| j.progress() > 0.4)), "on the way: {}", said(&game, "journey"));
    game.save_game("boat").expect("saved on the brook");
    game.finish_writes();
    let saved = WorldState::from_ron(&std::fs::read_to_string(tmp.join("proj/saves/boat.ron")).unwrap()).expect("the save reads");
    assert!(saved.travel.journey.as_ref().and_then(|j| j.vehicle.as_ref()).is_some_and(|v| v.vehicle == "rowing_boat" && v.owned), "the save holds the boat's journey");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends");
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    let hours = game.world.total_hours() - set_out;
    assert!((hours - brook as f64).abs() < 0.1, "{hours} hours down the brook, {brook} expected");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/harbour"), "the boat lies where the journey ended");

    // At the harbour it is offered back up the brook; not on the sea lane (a ship's).
    pick(&mut game, "village");
    assert!(said(&game, "travel").contains("own:rowing_boat"), "{}", said(&game, "travel"));
    let isle = game.travel_place_pos("isle").expect("Gull Isle is shown");
    click(&mut game, isle);
    assert!(!said(&game, "travel").contains("own:rowing_boat") && said(&game, "travel").contains("ways=passage:ship"), "{}", said(&game, "travel"));
    // Over to Gull Isle on the ship: the boat stays at the harbour, and isn't offered on the isle.
    game.give_cp(1000);
    frames(&mut game, 2);
    travel(&mut game);
    assert_eq!(said(&game, "map"), "gull_isle");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/harbour"));
    pick(&mut game, "harbour");
    assert!(said(&game, "travel").contains("ways=passage:ship"), "only the ship from the isle: {}", said(&game, "travel"));
    // The ship back, then the boat up the brook: it lies in the village (and the village's intro
    // doesn't play again).
    travel(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    pick(&mut game, "village");
    way(&mut game, "own:rowing_boat");
    travel(&mut game);
    assert_eq!(said(&game, "map"), "village");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/village"));
    assert!(!until(&mut game, 40, |g| said(g, "cutscene") == "intro"), "no intro: {}", game.status());

    // The save from the brook: the boat's journey goes on and ends at the harbour.
    game.load_game("boat").expect("the save loads");
    assert!(until(&mut game, 400, |g| said(g, "journey").contains("vehicle=rowing_boat(own)")), "the boat's journey again: {}", game.status());
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "and ends");
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/harbour"));
}

#[test]
fn the_sea_lane_needs_a_ship_and_its_passage_takes_the_party_to_gull_isle_and_back() {
    if !crate::common::start("vehicles::the_sea_lane_needs_a_ship_and_its_passage_takes_the_party_to_gull_isle_and_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_ship");
    let mut game = start(&tmp, "harbour", "arrive", false);
    let lane = game.project.db.world_map(WORLD).and_then(|w| w.route("sea_lane")).cloned().expect("the sea lane");
    assert_eq!(lane.vehicles, vec!["sea".to_string()], "only ships sail the sea lane");
    let cash = game.money_cp();
    assert!(game.pay_cp(cash), "the purse emptied");

    // No ship sold here: "Only by ship".
    let sold = std::mem::take(&mut game.project.db.world_maps.iter_mut().find(|w| w.id == WORLD).unwrap().places.iter_mut().find(|p| p.id == "harbour").unwrap().passage);
    pick(&mut game, "isle");
    assert!(said(&game, "travel").contains("closed=\"Only by ship: you have no way to go there.\""), "{}", said(&game, "travel"));
    press(&mut game, "e");
    assert_eq!(said(&game, "journey"), "-", "no journey without a ship");
    press(&mut game, "escape");
    // The passage, without the fare.
    game.project.db.world_maps.iter_mut().find(|w| w.id == WORLD).unwrap().places.iter_mut().find(|p| p.id == "harbour").unwrap().passage = sold;
    pick(&mut game, "isle");
    let fare = 50 * 6;
    assert!(said(&game, "travel").contains("closed=\"The fare is 3 gp: you can't pay it.\"") && said(&game, "travel").contains("ways=passage:ship"), "{}", said(&game, "travel"));
    press(&mut game, "e");
    assert_eq!(said(&game, "journey"), "-", "no journey without the fare");
    // With the fare: the ship there.
    game.give_cp(1000);
    frames(&mut game, 2);
    let t = said(&game, "travel");
    assert!(t.contains("route=sea_lane hours=6") && t.contains(&format!("way=passage:ship cost={fare}")), "{t}");
    let hours = travel(&mut game);
    assert!((hours - lane.hours() as f64).abs() < 0.1, "{hours} hours at sea");
    assert_eq!(said(&game, "map"), "gull_isle");
    assert_eq!(said(&game, "world_place"), format!("{WORLD}/isle"));
    assert_eq!(game.money_cp(), 1000 - fare);
    // And back: the ship calls at the isle too.
    pick(&mut game, "harbour");
    assert!(said(&game, "travel").contains("way=passage:ship"), "{}", said(&game, "travel"));
    travel(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert_eq!(game.money_cp(), 1000 - 2 * fare);
}

#[test]
fn a_captain_sells_the_passage_in_a_script_and_the_voyage_fades_out_and_in() {
    if !crate::common::start("vehicles::a_captain_sells_the_passage_in_a_script_and_the_voyage_fades_out_and_in", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_captain");
    let mut game = start(&tmp, "harbour", "arrive", false);
    // The fare and hours from the world map's own numbers: 50 cp an hour of the six-hour sea lane.
    game.run_script("captain_ask");
    frames(&mut game, 2);
    let fare = 50 * 6;
    assert_eq!((game.world.var("fare"), game.world.var("hours"), game.world.var("none")), (fare, 6, -1), "no ship sails to the village");

    // Too little money: a message, nothing paid, no journey.
    let cash = game.money_cp();
    assert!(game.pay_cp(cash), "the purse emptied");
    game.give_cp(fare as u32 - 1);
    game.run_script("captain_sail");
    frames(&mut game, 3);
    assert_eq!(said(&game, "journey"), "-", "no journey without the fare");
    assert_eq!(said(&game, "travel"), "-", "the screen stays shut");
    assert_eq!(game.money_cp(), fare as u32 - 1, "nothing paid");
    assert!(game.status().contains("The fare is 3 gp: you can't pay it."), "the reason is said: {}", game.status());
    // No ship goes where no sea route leads.
    game.give_cp(1);
    game.run_script("captain_walk");
    frames(&mut game, 3);
    assert_eq!(said(&game, "journey"), "-", "the ship doesn't take the coast road");

    // With the fare: paid, the map fades out as she casts off, then the voyage, then the isle.
    let set_out = game.world.total_hours();
    game.run_script("captain_sail");
    assert!(until(&mut game, 20, |g| g.world.travel.journey.is_some()), "the voyage starts: {}", game.status());
    assert!(said(&game, "journey").contains(&format!("vehicle=ship(passage) paid={fare}")), "{}", said(&game, "journey"));
    assert_eq!(game.money_cp(), 0, "the fare paid");
    assert!(said(&game, "travel").contains("fade=cast_off"), "{}", said(&game, "travel"));
    // (The fare was taken: the empty purse doesn't close the way the party is on.)
    assert!(!said(&game, "travel").contains("closed=") && said(&game, "travel").contains("route=sea_lane hours=6"), "{}", said(&game, "travel"));
    // (The journey waits while she casts off.)
    let progress = said(&game, "journey");
    frames(&mut game, 5);
    assert_eq!(said(&game, "journey"), progress, "the clock waits for the fade");
    assert!(until(&mut game, 60, |g| !said(g, "travel").contains("fade=")), "the screen fades in: {}", said(&game, "travel"));
    assert!(until(&mut game, 400, |g| said(g, "travel").contains("fade=arrive")), "the arrival fades: {}", said(&game, "journey"));
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the voyage ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "gull_isle");
    assert!((game.world.total_hours() - set_out - 6.0).abs() < 0.1, "six hours at sea");
}

#[test]
fn the_ships_own_encounters_are_met_at_sea_on_its_deck() {
    if !crate::common::start("vehicles::the_ships_own_encounters_are_met_at_sea_on_its_deck", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_pirates");
    let mut game = start(&tmp, "harbour", "arrive", false);
    let ship = game.project.db.vehicle("ship").cloned().expect("the ship");
    assert!(ship.encounters.monsters.iter().any(|m| m.character == "outlaw"), "the ship's own table: {:?}", ship.encounters);
    assert!(game.project.db.world_map(WORLD).and_then(|w| w.route("sea_lane")).is_some_and(|r| r.encounters.is_empty()), "the sea lane has no table of its own");
    rustpg_engine::srd::dice::seed(38);
    game.set_road_encounters(RoadEncounters::Always);
    game.give_cp(1000);
    pick(&mut game, "isle");
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert!(said(&game, "journey").contains("vehicle=ship(passage)"), "{}", said(&game, "journey"));
    assert!(until(&mut game, 1800, |g| field(g, "map") == "ship_deck" && !g.fading()), "the ship's encounter: {}", said(&game, "journey"));
    let j = said(&game, "journey");
    assert!(j.contains("stop=encounter fight=ship_deck:low:") && j.contains("vehicle_encounter@"), "the ship's own table rolled, fought on the deck: {j}");
    let fight = game.world.travel.journey.as_ref().and_then(|j| j.fight.as_ref()).expect("the fight");
    assert!(!fight.group.is_empty() && fight.group.iter().all(|m| ship.encounters.monsters.iter().any(|t| t.character == *m)), "the ship's monsters: {:?}", fight.group);
}

#[test]
fn a_waiting_boat_costs_its_upkeep_and_a_day_unpaid_is_owed() {
    if !crate::common::start("vehicles::a_waiting_boat_costs_its_upkeep_and_a_day_unpaid_is_owed", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("vehicles_upkeep");
    let mut game = start(&tmp, "village", "start", true);
    let boat = game.project.db.vehicle("rowing_boat").cloned().expect("the boat");
    assert!(boat.upkeep.waiting && boat.upkeep.money > 0, "the boat costs its mooring: {:?}", boat.upkeep);
    let day = boat.upkeep.money;
    game.world.give_vehicle("rowing_boat", WORLD, "village");
    assert_eq!(said(&game, "upkeep"), "on,paid=0");
    // (A few coins: the hero starts without.)
    game.give_cp(5);
    let cash = game.money_cp();
    assert!(cash >= day, "{cash}");

    // A day passes: its upkeep is paid.
    game.world.clock.day += 1;
    frames(&mut game, 3);
    assert_eq!(said(&game, "upkeep"), format!("on,paid={day}"));
    assert_eq!(game.money_cp(), cash - day);
    // Another, with an empty purse: owed.
    let rest = game.money_cp();
    assert!(game.pay_cp(rest));
    game.world.clock.day += 1;
    frames(&mut game, 3);
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/village:owed=1"));
    assert_eq!(said(&game, "upkeep"), format!("on,paid={day}"));

    // The next journey with it pays the day owed and its own day; until then it waits.
    pick(&mut game, "harbour");
    way(&mut game, "own:rowing_boat");
    let owed = 2 * day;
    assert!(said(&game, "travel").contains(&format!("closed=\"Upkeep: {owed} cp. You can't pay it.\"")), "{}", said(&game, "travel"));
    press(&mut game, "e");
    assert_eq!(said(&game, "journey"), "-", "the boat waits until its upkeep is paid");
    game.give_cp(10);
    frames(&mut game, 2);
    assert!(said(&game, "travel").contains(&format!("cost={owed}")), "{}", said(&game, "travel"));
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert!(said(&game, "journey").contains(&format!("vehicle=rowing_boat(own) paid={owed}")), "{}", said(&game, "journey"));
    assert_eq!(game.money_cp(), 10 - owed);
    assert_eq!(said(&game, "upkeep"), format!("on,paid={}", day + owed));
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends");
    settled(&mut game);
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/harbour"), "paid off and moored at the harbour");
}
