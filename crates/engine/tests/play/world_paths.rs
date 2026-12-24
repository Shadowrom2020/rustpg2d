//! The world map's paths `roadside` and `vehicles` leave (0.39), on the example's Emberbrook
//! region: an encounter met by plain chance (the example's coast road, its 25 % a day rolled with
//! seeded dice: no encounter on a seed that rolls none, the fight on one that rolls it); a route
//! event by chance that runs a common event and a script function, which asks `journey_vehicle`
//! and turns the journey back (`journey_turn_back`) on the rowing boat, which ends where it set
//! out; the boat's seats and load refusing the way; *Give vehicle* and *Take vehicle* as quests'
//! rewards, and the script functions `give_vehicle`, `take_vehicle`, `has_vehicle`, `vehicles`,
//! `vehicle_place` and `journey_vehicle` asked by a script. And the paid passage the port town's
//! (0.41) leaves to `vehicles`: the example's own captain talked to, refused, paid and sailing
//! (her `harbour.rhai`, the mast set and furled again); `travel_by` and *Open world map* with *By*
//! (as a quest's reward) taking the party's own boat, refused for its seats, the
//! hired horse refused without its fare and ridden with it, and `passage_fare` / `passage_hours`
//! asked where a horse is hired out (and for a place nothing sold there goes to).

use rustpg_engine::common_events::CommonEventDef;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, VarOp};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::quest::{QuestDef, QuestRewards};
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, RoadEncounters, StartOptions};
use rustpg_engine::state::Companion;
use rustpg_engine::worldmaps::{RouteEvent, When};

use crate::common::{example_copy, field, frames, until, Scratch};

const WORLD: &str = "emberbrook_region";

/// The test's script functions (the journey's, the quests', the questions asked).
const SCRIPT: &str = r#"
fn paths_quiet() {}
fn paths_coast() { travel_to("emberbrook_region", "harbour"); }
fn paths_map() { open_world_map("emberbrook_region"); }
fn paths_boat() { give_vehicle("rowing_boat"); }
fn paths_turn() {
    if journey_vehicle() == "rowing_boat" { set_flag("paths_by_boat", true); }
    journey_turn_back();
}
fn paths_gift() { start_quest("paths_gift"); complete_quest("paths_gift"); }
fn paths_loss() { start_quest("paths_loss"); complete_quest("paths_loss"); }
fn paths_horse() { give_vehicle("horse", "emberbrook_region", "harbour"); }
fn paths_sell() { take_vehicle("rowing_boat"); }
fn paths_fares() {
    set_var("horse_fare", passage_fare("emberbrook_region", "harbour"));
    set_var("horse_minutes", (passage_hours("emberbrook_region", "harbour") * 60.0).round().to_int());
    set_var("no_fare", passage_fare("emberbrook_region", "isle"));
    set_var("no_hours", passage_hours("emberbrook_region", "isle").to_int());
}
fn paths_ride() { travel_by("emberbrook_region", "harbour", "horse"); }
fn paths_row_home() { travel_by("emberbrook_region", "village", "rowing_boat"); }
fn paths_ride_home() { travel_by("emberbrook_region", "village", "horse"); }
fn paths_sail_back() { travel_by("emberbrook_region", "harbour", "ship"); }
fn paths_row() { start_quest("paths_row"); complete_quest("paths_row"); }
fn paths_row_again() { start_quest("paths_row_again"); complete_quest("paths_row_again"); }
fn paths_ask() {
    set_flag("paths_has_boat", has_vehicle("rowing_boat"));
    set_flag("paths_has_horse", has_vehicle("horse"));
    set_var("paths_owned", vehicles().len());
    set_flag("paths_boat_first", vehicles().len() > 0 && vehicles()[0] == "rowing_boat");
    set_flag("paths_boat_village", vehicle_place("rowing_boat") == "village");
    set_flag("paths_horse_harbour", vehicle_place("horse") == "harbour");
    set_flag("paths_no_horse_place", vehicle_place("horse") == "");
    set_flag("paths_on_foot", journey_vehicle() == "");
}
"#;

/// A field of the status line, braces and all (`journey={route=… rolls=…}`).
fn said(game: &Game, name: &str) -> String {
    let status = game.status();
    let Some(at) = status.find(&format!(" {name}=")) else { panic!("no {name}= in the status") };
    let rest = &status[at + name.len() + 2..];
    let end = if rest.starts_with('{') { rest.find('}').map_or(rest.len(), |i| i + 1) } else { rest.find(' ').unwrap_or(rest.len()) };
    rest[..end].to_string()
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

/// The example on a scratch copy with the test's script, `change` applied to its project, the game
/// started in the village (without its intro), the clock at 9.
fn start(tmp: &Scratch, change: impl FnOnce(&mut Project)) -> Game {
    start_at(tmp, "village", "start", change)
}

/// As [`start`], at `map`'s `spawn`.
fn start_at(tmp: &Scratch, map: &str, spawn: &str, change: impl FnOnce(&mut Project)) -> Game {
    example_copy(&tmp.join("proj"));
    std::fs::write(tmp.join("proj/scripts/paths_test.rhai"), SCRIPT).unwrap();
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    change(&mut project);
    let mut game = Game::new(project, StartOptions { title: false, map: Some(map.into()), spawn: Some(spawn.into()), cutscene: Some("paths_quiet".into()), ..Default::default() }).expect("the game starts");
    settled(&mut game);
    game.world.clock.hour = 9.0;
    game
}

fn route<'a>(project: &'a mut Project, id: &str) -> &'a mut rustpg_engine::worldmaps::Route {
    let w = project.db.world_maps.iter_mut().find(|w| w.id == WORLD).expect("the example has the Emberbrook region");
    w.routes.iter_mut().find(|r| r.id == id).unwrap_or_else(|| panic!("the route {id}"))
}

/// The travel screen opened (by a script) and `place` picked on it, then the way `way`.
fn pick(game: &mut Game, place: &str, way: &str) {
    game.run_script("paths_map");
    assert!(until(game, 60, |g| said(g, "travel").starts_with("{open")), "the travel screen opens: {}", game.status());
    let at = game.travel_place_pos(place).unwrap_or_else(|| panic!("{place} is shown"));
    click(game, at);
    assert!(said(game, "travel").contains(&format!("pick={place}")), "{}", said(game, "travel"));
    let at = game.travel_button_pos(&format!("way:{way}")).unwrap_or_else(|| panic!("the way {way} is offered: {}", said(game, "travel")));
    click(game, at);
    assert!(said(game, "travel").contains(&format!("way={way} ")), "{way} chosen: {}", said(game, "travel"));
}

/// `rolls=` of the journey: the encounters' roll, `encounter@NEXT/AT` (`AT` `-`: none this stretch).
fn encounter_roll(game: &Game) -> Option<String> {
    let j = said(game, "journey");
    let rolls = j.split(' ').find_map(|f| f.strip_prefix("rolls="))?.trim_end_matches('}').to_string();
    rolls.split(',').find(|r| r.starts_with("encounter@")).map(str::to_string)
}

#[test]
fn an_encounter_comes_up_by_plain_chance_with_seeded_dice() {
    if !crate::common::start("world_paths::an_encounter_comes_up_by_plain_chance_with_seeded_dice", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_chance");
    // (The coast road as the example has it, without its storm: its table 25 % a day, rolled.)
    let mut game = start(&tmp, |p| route(p, "coast_road").events.clear());
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    let table = game.project.db.world_map(WORLD).and_then(|w| w.route("coast_road")).map(|r| r.encounters.clone()).unwrap();
    assert!(table.chance > 0.0 && table.chance < 100.0 && table.every == 24.0, "the coast road's chance: {table:?}");
    assert_eq!(said(&game, "road_encounters"), "rolled", "encounters are rolled unless a test says otherwise");
    game.save_game("before").expect("saved");
    game.finish_writes();

    // Seed after seed (each the same every run) until the dice give the six hours an encounter; the
    // first seed that gives none is travelled to its end: the harbour, without a fight.
    let mut quiet_seen = false;
    let mut met = None;
    for seed in 1..200u64 {
        game.load_game("before").expect("the save loads");
        settled(&mut game);
        rustpg_engine::srd::dice::seed(seed);
        game.run_script("paths_coast");
        assert!(until(&mut game, 60, |g| encounter_roll(g).is_some()), "the journey rolls its encounters: {}", said(&game, "journey"));
        let roll = encounter_roll(&game).unwrap();
        assert!(roll.starts_with("encounter@24.0/"), "one stretch of a day rolled at the start: {roll}");
        if roll.ends_with("/-") {
            if !quiet_seen {
                quiet_seen = true;
                assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
                settled(&mut game);
                assert_eq!(said(&game, "map"), "harbour", "no encounter on seed {seed}: {roll}");
            }
            continue;
        }
        met = Some((seed, roll));
        break;
    }
    assert!(quiet_seen, "a seed without an encounter");
    let (seed, roll) = met.expect("a seed with an encounter on the coast road");
    let at: f32 = roll.rsplit('/').next().unwrap().parse().unwrap();
    assert!((0.0..6.0).contains(&at), "inside the six hours: {roll} (seed {seed})");
    assert!(until(&mut game, 1800, |g| said(g, "map") == "wayside" && !g.fading()), "the encounter rolled on seed {seed} ({roll}) takes the party to the battle map: {}", said(&game, "journey"));
    let j = said(&game, "journey");
    assert!(j.contains("stop=encounter fight=wayside:low:"), "{j}");
    let walked = game.world.travel.journey.as_ref().map(|j| j.done).unwrap();
    assert!((walked - at).abs() < 0.05, "stopped where the dice said: {walked} h, rolled {at}");
    let fight = game.world.travel.journey.as_ref().and_then(|j| j.fight.as_ref()).expect("the fight");
    assert!(!fight.group.is_empty() && fight.group.iter().all(|m| table.monsters.iter().any(|t| t.character == *m)), "the coast road's monsters: {:?}", fight.group);
}

#[test]
fn an_event_by_chance_runs_a_common_event_and_turns_the_boat_back() {
    if !crate::common::start("world_paths::an_event_by_chance_runs_a_common_event_and_turns_the_boat_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_event");
    let mut game = start(&tmp, |p| {
        // A common event that counts, run by an event on the brook (sure to come up in its day's
        // stretch, where the dice say), which then asks the script function.
        p.db.common_events.push(CommonEventDef { id: "paths_common".into(), name: "Paths".into(), actions: vec![Action::SetVar { name: "paths_common".into(), op: VarOp::Add, value: 1 }], ..Default::default() });
        route(p, "brook").events = vec![RouteEvent { id: "eddy".into(), when: When::Chance { chance: 100.0, every: 24.0 }, common: "paths_common".into(), function: "paths_turn".into(), ..Default::default() }];
    });
    game.set_road_encounters(RoadEncounters::Never);
    game.run_script("paths_boat");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village")), "the boat lies in the village: {}", said(&game, "vehicles"));

    // Down the brook in the boat: the event comes up on the way, runs the common event, and its
    // function (the journey made with the boat) turns the journey back.
    pick(&mut game, "harbour", "own:rowing_boat");
    assert!(said(&game, "travel").contains("route=brook"), "{}", said(&game, "travel"));
    let set_out = game.world.total_hours();
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert!(said(&game, "journey").contains("vehicle=rowing_boat(own)"), "{}", said(&game, "journey"));
    assert!(until(&mut game, 800, |g| said(g, "journey").contains(" back")), "the event turns the journey back: {}", said(&game, "journey"));
    let j = said(&game, "journey");
    assert!(j.contains("ran=eddy") && j.contains("to=village"), "{j}");
    assert_eq!(game.world.var("paths_common"), 1, "the common event ran once");
    assert!(game.world.story.flags.contains("paths_by_boat"), "journey_vehicle() named the boat");
    let turned = game.world.travel.journey.as_ref().map(|j| j.done).unwrap();
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the way back ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "village");
    assert_eq!(said(&game, "world_place"), format!("{WORLD}/village"));
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/village"), "the boat is back where it set out");
    assert_eq!(game.world.var("paths_common"), 1, "nothing more on the way back");
    let away = game.world.total_hours() - set_out;
    // (The way back takes the hours the way there took.)
    let there = game.project.db.world_map(WORLD).and_then(|w| w.route("brook")).unwrap().hours() / game.project.db.vehicle("rowing_boat").unwrap().speed;
    assert!(turned > 0.0 && turned < there && (away - 2.0 * turned as f64).abs() < 0.1, "{away} hours away, turned after {turned} of {there}");
}

/// `rolls=` of the journey for the route event `id`: `ID@NEXT/AT` (`AT` `-`: not this stretch).
fn event_roll(game: &Game, id: &str) -> Option<String> {
    let j = said(game, "journey");
    let rolls = j.split(' ').find_map(|f| f.strip_prefix("rolls="))?.trim_end_matches('}').to_string();
    rolls.split(',').find(|r| r.starts_with(&format!("{id}@"))).map(str::to_string)
}

#[test]
fn an_event_by_plain_chance_runs_its_common_event_where_the_seeded_dice_say() {
    if !crate::common::start("world_paths::an_event_by_plain_chance_runs_its_common_event_where_the_seeded_dice_say", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_event_chance");
    // The coast road with an event of its own instead of the storm: a common event alone (no script function), 50 % a day.
    let mut game = start(&tmp, |p| {
        p.db.common_events.push(CommonEventDef { id: "paths_common".into(), name: "Paths".into(), actions: vec![Action::SetVar { name: "paths_common".into(), op: VarOp::Add, value: 1 }], ..Default::default() });
        route(p, "coast_road").events = vec![RouteEvent { id: "gulls".into(), when: When::Chance { chance: 50.0, every: 24.0 }, common: "paths_common".into(), ..Default::default() }];
    });
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    game.set_road_encounters(RoadEncounters::Never);
    game.save_game("before").expect("saved");
    game.finish_writes();

    // Seed after seed: the first that rolls no event is travelled to the harbour without it, the first that rolls one
    // runs the common event at the hour the dice gave, once, and the journey goes on to the harbour.
    let (mut quiet, mut met) = (false, false);
    for seed in 1..200u64 {
        game.load_game("before").expect("the save loads");
        settled(&mut game);
        rustpg_engine::srd::dice::seed(seed);
        game.run_script("paths_coast");
        assert!(until(&mut game, 60, |g| event_roll(g, "gulls").is_some()), "the journey rolls the event: {}", said(&game, "journey"));
        let roll = event_roll(&game, "gulls").unwrap();
        assert!(roll.starts_with("gulls@24.0/"), "one stretch of a day rolled at the start: {roll}");
        let comes = !roll.ends_with("/-");
        if (comes && met) || (!comes && quiet) {
            continue;
        }
        let at: Option<f32> = comes.then(|| roll.rsplit('/').next().unwrap().parse().unwrap());
        if let Some(at) = at {
            assert!((0.0..6.0).contains(&at), "inside the six hours: {roll} (seed {seed})");
            assert!(until(&mut game, 800, |g| g.world.var("paths_common") == 1), "the event comes up (seed {seed}, {roll}): {}", said(&game, "journey"));
            let j = said(&game, "journey");
            assert!(j.contains("ran=gulls") && !j.contains("gulls@"), "run once, not rolled again: {j}");
            let walked = game.world.travel.journey.as_ref().map(|j| j.done).unwrap();
            assert!((walked - at).abs() < 0.1, "where the dice said: {walked} h, rolled {at}");
        }
        assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
        settled(&mut game);
        assert_eq!(said(&game, "map"), "harbour", "seed {seed}: {roll}");
        assert_eq!(game.world.var("paths_common"), comes as i64, "the common event ran {} (seed {seed}: {roll})", if comes { "once" } else { "not at all" });
        (quiet, met) = (quiet || !comes, met || comes);
        if quiet && met {
            break;
        }
    }
    assert!(quiet && met, "a seed without the event ({quiet}) and one with it ({met})");
}

#[test]
fn the_boat_refuses_too_many_and_too_heavy_a_load() {
    if !crate::common::start("world_paths::the_boat_refuses_too_many_and_too_heavy_a_load", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_refusals");
    let mut game = start(&tmp, |_| {});
    game.set_road_encounters(RoadEncounters::Never);
    let boat = game.project.db.vehicle("rowing_boat").cloned().expect("the boat");
    assert!(boat.seats == 3 && boat.load == 300.0, "the example's boat: {} seats, {} lb", boat.seats, boat.load);
    game.run_script("paths_boat");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village")), "{}", said(&game, "vehicles"));

    // The hero and three companions: one too many for its three seats. (Counted from the party's
    // list, as recruiting writes it.)
    for (k, name) in ["Ada", "Bran", "Cole"].iter().enumerate() {
        game.world.add_member(Companion { map: "village".into(), uid: 900_000 + k as u32, name: name.to_string(), ..Default::default() });
    }
    pick(&mut game, "harbour", "own:rowing_boat");
    assert!(said(&game, "travel").contains("closed=\"Too many for Rowing boat.\""), "{}", said(&game, "travel"));
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert_eq!(said(&game, "journey"), "-", "no journey for four in the boat");
    // Two companions: the seats do.
    game.world.party.members.pop();
    frames(&mut game, 2);
    assert!(!said(&game, "travel").contains("closed="), "three in the boat: {}", said(&game, "travel"));
    // Thirteen chests (325 lb): too heavy a load.
    assert_eq!(game.world.give_item("chest", 13), 0, "the chests fit");
    frames(&mut game, 2);
    assert!(said(&game, "travel").contains("closed=\"Too heavy a load for Rowing boat.\""), "{}", said(&game, "travel"));
    let button = game.travel_button_pos("travel").unwrap();
    click(&mut game, button);
    assert_eq!(said(&game, "journey"), "-", "no journey with the load");
    // On foot the load is the hero's own matter: the road takes it.
    let foot = game.travel_button_pos("way:foot").expect("on foot is offered");
    click(&mut game, foot);
    assert!(said(&game, "travel").contains("way=foot ") && !said(&game, "travel").contains("closed="), "{}", said(&game, "travel"));
}

#[test]
fn quests_give_and_take_vehicles_and_scripts_ask_after_them() {
    if !crate::common::start("world_paths::quests_give_and_take_vehicles_and_scripts_ask_after_them", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_rewards");
    let mut game = start(&tmp, |p| {
        let quest = |id: &str, reward: Action| QuestDef { id: id.into(), title: id.into(), stages: vec!["Go".into()], rewards: QuestRewards { actions: vec![reward], ..Default::default() }, ..Default::default() };
        p.db.quests.push(quest("paths_gift", Action::GiveVehicle { vehicle: "rowing_boat".into(), world: String::new(), place: String::new() }));
        p.db.quests.push(quest("paths_loss", Action::TakeVehicle { vehicle: "horse".into() }));
    });
    let flag = |g: &Game, f: &str| g.world.story.flags.contains(f);
    // Nothing owned: the script's answers.
    game.run_script("paths_ask");
    frames(&mut game, 2);
    assert!(!flag(&game, "paths_has_boat") && game.world.var("paths_owned") == 0 && flag(&game, "paths_no_horse_place") && flag(&game, "paths_on_foot"));

    // A quest's reward: the boat, where the party is.
    game.run_script("paths_gift");
    assert!(until(&mut game, 60, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village")), "the reward gives the boat here: {} {:?}", said(&game, "vehicles"), game.world.quest("paths_gift"));
    // A script gives the horse at the harbour.
    game.run_script("paths_horse");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village,horse@{WORLD}/harbour")), "{}", said(&game, "vehicles"));
    game.run_script("paths_ask");
    frames(&mut game, 2);
    assert!(flag(&game, "paths_has_boat") && flag(&game, "paths_has_horse"), "has_vehicle");
    assert_eq!(game.world.var("paths_owned"), 2, "vehicles()");
    assert!(flag(&game, "paths_boat_first"), "vehicles(): the oldest first");
    assert!(flag(&game, "paths_boat_village") && flag(&game, "paths_horse_harbour") && !flag(&game, "paths_no_horse_place"), "vehicle_place");
    assert!(flag(&game, "paths_on_foot"), "journey_vehicle() without a journey");

    // A script sells the boat; another quest's reward takes the horse.
    game.run_script("paths_sell");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("horse@{WORLD}/harbour")), "take_vehicle: {}", said(&game, "vehicles"));
    game.run_script("paths_loss");
    assert!(until(&mut game, 60, |g| said(g, "vehicles") == "-"), "the reward takes the horse: {}", said(&game, "vehicles"));
    game.run_script("paths_ask");
    frames(&mut game, 2);
    assert!(!flag(&game, "paths_has_boat") && !flag(&game, "paths_has_horse") && game.world.var("paths_owned") == 0 && flag(&game, "paths_no_horse_place"), "nothing owned again");
}

/// A key pressed for a frame, then a few frames.
fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
}

/// The dialog's text (`dialog_text=` runs to the next field: it has spaces).
fn dialog_text(game: &Game) -> String {
    let status = game.status();
    let Some(at) = status.find(" dialog_text=") else { return String::new() };
    let rest = &status[at + 13..];
    rest[..rest.find(" inv=").unwrap_or(rest.len())].to_string()
}

/// The captain talked to with a right-click on her tile (the hero walks up first), her question
/// typed out, the answer `down` rows below the first taken with E; then her reply, which must say
/// `reply`, read and closed.
fn ask_captain(game: &mut Game, at: (f32, f32), down: usize, reply: &str) {
    let pos = game.tile_to_screen(at.0, at.1);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    assert!(until(game, 600, |g| field(g, "dialog") == "true"), "the captain talks: tile={} {}", field(game, "tile"), said(game, "talk"));
    assert!(dialog_text(game).contains("Coming aboard?"), "her question: {}", dialog_text(game));
    frames(game, 100);
    for _ in 0..down {
        press(game, "down");
    }
    press(game, "e");
    assert!(until(game, 60, |g| dialog_text(g).contains(reply)), "her reply says '{reply}': {}", dialog_text(game));
    for _ in 0..6 {
        if field(game, "dialog") != "true" {
            break;
        }
        press(game, "e");
        frames(game, 20);
    }
    assert_eq!(field(game, "dialog"), "false", "the talk ends");
}

/// The mast's state as the harbour's saved world holds it (the live map's is written there on saving).
fn mast_state(game: &mut Game, uid: u32) -> Option<String> {
    game.save_game("mast").expect("saved");
    game.finish_writes();
    game.world.maps.entities.get("harbour").and_then(|m| m.get(&uid)).and_then(|e| e.state.clone())
}

#[test]
fn the_example_captain_sells_the_passage_to_gull_isle_by_her_talk() {
    if !crate::common::start("world_paths::the_example_captain_sells_the_passage_to_gull_isle_by_her_talk", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_captain");
    // (The sea lane as the example has it; no encounters at sea: that is `vehicles`' part.)
    let mut game = start_at(&tmp, "harbour", "arrive", |_| {});
    game.set_road_encounters(RoadEncounters::Never);
    // Captain Isolde on the Grey Heron's deck and its mast, as the example places them.
    let harbour = rustpg_engine::map::io::load(&tmp.join("proj/maps/harbour.map")).expect("the harbour loads");
    let captain = harbour.entities.iter().find(|e| e.kind == EntityKind::Character && e.def == "sea_captain").expect("the captain in the harbour");
    let at = ((captain.x / 32.0).floor(), (captain.y / 32.0).floor());
    let mast = harbour.entities.iter().find(|e| e.def == "cog_mast").expect("the ship's mast").uid;
    let fare = 50 * 6;

    // An empty purse: she says so, nothing is paid and nobody sails.
    let cash = game.money_cp();
    assert!(game.pay_cp(cash), "the purse emptied");
    ask_captain(&mut game, at, 0, "your purse says otherwise");
    frames(&mut game, 5);
    assert_eq!(said(&game, "journey"), "-", "no voyage without the fare");
    assert_eq!(game.money_cp(), 0);

    // With the fare, *Not today*: nothing.
    game.give_cp(1000);
    ask_captain(&mut game, at, 1, "Suit yourself");
    frames(&mut game, 5);
    assert_eq!(said(&game, "journey"), "-", "no voyage when the hero declines");
    assert_eq!(game.money_cp(), 1000);

    // *Sail to Gull Isle*: the mast set, the fare paid, the ship casts off and the voyage takes the
    // sea lane's six hours to the isle.
    let set_out = game.world.total_hours();
    ask_captain(&mut game, at, 0, "Set the sail!");
    assert!(until(&mut game, 60, |g| g.world.travel.journey.is_some()), "the voyage starts: {}", game.status());
    assert!(said(&game, "journey").contains("route=sea_lane from=harbour to=isle") && said(&game, "journey").contains(&format!("vehicle=ship(passage) paid={fare}")), "{}", said(&game, "journey"));
    assert_eq!(game.money_cp(), 1000 - fare, "the fare paid");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the voyage ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "gull_isle");
    assert!((game.world.total_hours() - set_out - 6.0).abs() < 0.1, "six hours at sea");
    assert_eq!(mast_state(&mut game, mast).as_deref(), Some("set"), "the sail was set as she cast off");

    // Back in port (the passage sold on the isle too), the sail is furled again.
    game.run_script("paths_sail_back");
    assert!(until(&mut game, 60, |g| g.world.travel.journey.is_some()), "the voyage back starts: {}", game.status());
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the voyage back ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert_eq!(game.money_cp(), 1000 - 2 * fare);
    assert_eq!(mast_state(&mut game, mast).as_deref(), Some("furled"), "furled on entering the harbour");
}

#[test]
fn travel_by_and_an_event_take_the_partys_boat_and_a_hired_horse_for_its_fare() {
    if !crate::common::start("world_paths::travel_by_and_an_event_take_the_partys_boat_and_a_hired_horse_for_its_fare", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("world_paths_by");
    let mut game = start(&tmp, |p| {
        // *Open world map* with *To* and *By* as quests' rewards (an action, not the script's `travel_by`).
        let by_boat = Action::OpenWorldMap { world: WORLD.into(), place: String::new(), travel_to: "harbour".into(), by: "rowing_boat".into() };
        for id in ["paths_row", "paths_row_again"] {
            p.db.quests.push(QuestDef { id: id.into(), title: id.into(), stages: vec!["Go".into()], rewards: QuestRewards { actions: vec![by_boat.clone()], ..Default::default() }, ..Default::default() });
        }
        let w = p.db.world_maps.iter_mut().find(|w| w.id == WORLD).unwrap();
        w.routes.iter_mut().for_each(|r| r.events.clear());
    });
    game.set_road_encounters(RoadEncounters::Never);
    let w = game.project.db.world_map(WORLD).unwrap();
    let road = w.route("coast_road").expect("the coast road").clone();
    let hire = w.place("village").and_then(|p| p.passage.iter().find(|s| s.vehicle == "horse")).expect("the village hires out a horse").clone();
    let speed = game.project.db.vehicle("horse").expect("the horse").speed;
    let brook = w.route("brook").unwrap().hours() / game.project.db.vehicle("rowing_boat").unwrap().speed;
    let fare = hire.fare_for(&road);

    // What the village sells, asked by a script: the horse to the harbour; nothing to the isle.
    game.run_script("paths_fares");
    frames(&mut game, 2);
    assert_eq!(game.world.var("horse_fare"), fare as i64, "passage_fare: the horse's hire for the coast road");
    assert_eq!(game.world.var("horse_minutes"), (road.hours() / speed * 60.0).round() as i64, "passage_hours: the road's hours on horseback");
    assert_eq!((game.world.var("no_fare"), game.world.var("no_hours")), (-1, -1), "nothing sold from the village to the isle");

    // The horse without its fare: a message, nothing paid, no journey.
    let cash = game.money_cp();
    assert!(game.pay_cp(cash), "the purse emptied");
    game.give_cp(fare - 1);
    game.run_script("paths_ride");
    frames(&mut game, 3);
    assert_eq!(said(&game, "journey"), "-", "no ride without the fare");
    assert_eq!(said(&game, "travel"), "-", "the screen stays shut");
    assert_eq!(game.money_cp(), fare - 1, "nothing paid");
    assert!(game.status().contains("you can't pay it."), "the reason is said: {}", game.status());

    // The party's boat by the quest's action: four are too many for its three seats.
    game.run_script("paths_boat");
    assert!(until(&mut game, 30, |g| said(g, "vehicles") == format!("rowing_boat@{WORLD}/village")), "{}", said(&game, "vehicles"));
    for (k, name) in ["Ada", "Bran", "Cole"].iter().enumerate() {
        game.world.add_member(Companion { map: "village".into(), uid: 900_000 + k as u32, name: name.to_string(), ..Default::default() });
    }
    game.run_script("paths_row");
    frames(&mut game, 5);
    assert_eq!(said(&game, "journey"), "-", "no journey for four in the boat");
    assert!(game.status().contains("Too many for Rowing boat."), "the reason is said: {}", game.status());
    // Three: the action rows them down the brook, with nothing to pay, fading out as it casts off.
    game.world.party.members.pop();
    let set_out = game.world.total_hours();
    game.run_script("paths_row_again");
    assert!(until(&mut game, 20, |g| g.world.travel.journey.is_some()), "the journey starts: {}", game.status());
    let j = said(&game, "journey");
    assert!(j.contains("route=brook from=village to=harbour") && j.contains("vehicle=rowing_boat(own)") && !j.contains("paid="), "{j}");
    assert!(said(&game, "travel").contains("fade=cast_off"), "{}", said(&game, "travel"));
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert!((game.world.total_hours() - set_out - brook as f64).abs() < 0.1, "down the brook in its hours");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/harbour"), "the boat lies where it went");
    assert_eq!(game.money_cp(), fare - 1, "the own boat costs nothing (no upkeep)");

    // No horse is hired out at the harbour: `travel_by` does nothing. The boat back up the brook by the script.
    game.run_script("paths_ride_home");
    frames(&mut game, 3);
    assert_eq!(said(&game, "journey"), "-", "no horse at the harbour");
    game.run_script("paths_row_home");
    assert!(until(&mut game, 20, |g| g.world.travel.journey.is_some()), "the boat back: {}", game.status());
    assert!(said(&game, "journey").contains("route=brook from=harbour to=village"), "{}", said(&game, "journey"));
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the journey ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "village");

    // With the fare the horse is hired: paid as the party sets out, the road in its hours on horseback,
    // and the horse stays behind (the boat in the village).
    game.give_cp(1);
    let set_out = game.world.total_hours();
    game.run_script("paths_ride");
    assert!(until(&mut game, 20, |g| g.world.travel.journey.is_some()), "the ride starts: {}", game.status());
    let j = said(&game, "journey");
    assert!(j.contains(&format!("route={} from=village to=harbour", road.id)) && j.contains(&format!("vehicle=horse(passage) paid={fare}")), "{j}");
    assert_eq!(game.money_cp(), 0, "the fare paid");
    assert!(until(&mut game, 800, |g| g.world.travel.journey.is_none()), "the ride ends: {}", said(&game, "journey"));
    settled(&mut game);
    assert_eq!(said(&game, "map"), "harbour");
    assert!((game.world.total_hours() - set_out - (road.hours() / speed) as f64).abs() < 0.1, "the road on horseback");
    assert_eq!(said(&game, "vehicles"), format!("rowing_boat@{WORLD}/village"), "a hired horse isn't the party's");
}
