//! A long fight and what hangs on the clock (`runtime/turns`, `round_passed`): in a fight the
//! clock moves only by the rounds' ends, six seconds each; rain on the map waters the crops by
//! them as it does outside fights; a day that ends in the fight counts the hero's hunger once.
//! (Never checked before 0.38: they follow the clock's own code, `RoundClock::round_over`,
//! `water_crops`, `update_survival`.) On a scratch copy of the example with a test room: the hero
//! (with hit points enough for the whole fight: he only ends his turns) and a giant rat, a farm
//! plot with wheat that is a few minutes from its second stage, rain, a minute before
//! midnight, the food rule on and the hero long unfed.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The fight's round and whose turn it is, from `combat=` (`R:WHO:…`).
fn round(game: &Game) -> (u32, String) {
    let c = field(game, "combat");
    let mut parts = c.split(':');
    (parts.next().and_then(|r| r.parse().ok()).unwrap_or(0), parts.next().unwrap_or_default().to_string())
}

/// Plays the fight on to round `to` (the hero ends each of their turns; the rat's AI plays its own).
/// (A foe that can't get at the hero ends the fight, `got_away`: the rat has to reach him.)
fn play_to(game: &mut Game, to: u32) {
    for _ in 0..40_000 {
        let (r, who) = round(game);
        if r >= to || field(game, "combat") == "off" {
            break;
        }
        if who == "player" {
            game.turn_command("end");
        }
        frames(game, 1);
    }
}

#[test]
fn a_long_fight_moves_the_clock_by_its_rounds_waters_crops_in_rain_and_counts_hunger_once() {
    if !crate::common::start("long_fight::a_long_fight_moves_the_clock_by_its_rounds_waters_crops_in_rain_and_counts_hunger_once", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("long_fight");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("longfight", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut rat = EntityInstance::new(uid, EntityKind::Character, "giant-rat", 13.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    rat.name = "Rat".into();
    m.entities.push(rat);
    let plot = m.alloc_uid();
    let (px, py) = (2.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
    m.entities.push(EntityInstance::new(plot, EntityKind::Prop, "soil_plot", px, py));
    rustpg_engine::map::io::save(&m, &root.join("maps/longfight.map")).unwrap();
    // Day 1 at 23:57.6; the wheat planted 7.92 hours ago (its second stage comes at 8 hours). 40
    // rounds are 0.0667 hours: past midnight, and with the rain's half again the wheat's second
    // stage (7.92 + 0.0667 + 0.0333 = 8.02; without the rain 7.99, still the first).
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!(
        "(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{\"longfight\": {{{plot}: (active: true, frame: 0, x: {px:.1}, y: {py:.1}, facing: Down, planted: Some((seed: \"wheat_seeds\", at: 40.04, bonus: 0.0)))}}}}, fired: [], current_map: \"longfight\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 23.96)"
    );
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The clock stands outside fights here, so only the rounds move it; the food rule on.)
    project.config.day_minutes = 0.0;
    project.config.rules.food_water = true;
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "longfight" && !g.fading()), "the test room: {}", game.status());
    // Long unfed (beyond the days a body lasts), but with water today: the day's end makes the
    // hero hungry, a level of exhaustion, and nothing else.
    game.world.hero.survival.unfed = 50.0;
    game.world.hero.survival.water = 1.0;
    // (Fifty rounds of a giant rat's bites: 2 to 10 hit points each that hits.)
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    game.console_command("set_weather(\"rain\", 0.8)");
    assert!(until(&mut game, 100, |g| field(g, "weather").starts_with("rain")), "rain: {}", field(&game, "weather"));
    assert_eq!(field(&game, "crops"), "[\"wheat_seeds:1/3@2,3\"]");
    let exhaustion = |g: &Game| rustpg_engine::srd::conditions::exhaustion(&g.world.hero.effects);
    assert_eq!(exhaustion(&game), 0);

    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let first = round(&game).0;
    play_to(&mut game, first + 40);
    assert_eq!(round(&game).0, first + 40, "the fight went on for 40 rounds: {}", field(&game, "combat"));
    // The clock: by the rounds alone, six seconds each, over midnight.
    assert_eq!(game.world.day, 2, "midnight passed in the fight");
    let hour = game.world.hour;
    assert!((hour - (23.96 + 40.0 * 6.0 / 3600.0 - 24.0)).abs() < 0.002, "40 rounds are 4 minutes: the hour is {hour}");
    // The rain watered the wheat by the rounds: its second stage (without the rain the first).
    assert_eq!(field(&game, "crops"), "[\"wheat_seeds:2/3@2,3\"]");
    // The day that ended in the fight counted the hunger once.
    assert_eq!(exhaustion(&game), 1, "one level of exhaustion for the day without food: {}", field(&game, "effects"));
    assert_eq!(game.world.hero.survival.unfed, 51.0);
    // Ten more rounds in the same day: nothing more.
    play_to(&mut game, first + 50);
    assert_eq!(exhaustion(&game), 1);
    assert_eq!(game.world.hero.survival.unfed, 51.0);
}
