//! Time that goes by at one go goes by for all that lasts (0.45): a ritual's ten minutes, a search's minute, the hours slept off
//! after a poison, a night's sleep (also one too soon for a long rest's benefits), the hours a test or the end of a fight lets
//! pass. Everywhere the clock moves by the hours, a condition with a duration on the hero and on a party member and the
//! spell the hero concentrates on have run down by the same. (Until 0.45 most of them moved the clock alone.) A journey is
//! `travel.rs`'s, a short rest `party_state.rs`'s.

use rustpg_engine::runtime::Game;
use rustpg_engine::srd::conditions::{ActiveCondition, Condition};

use crate::common::{field, frames, until, Scratch};
use crate::party_concentration::room;

const DAY: f32 = 24.0 * 3600.0;

/// Conditions of a day on the hero and on Fenwick; the hero concentrates on a spell for `conc` seconds more.
fn lasting(game: &mut Game, conc: f32) {
    game.console_command(&format!(r#"apply_condition("player", "poisoned", {DAY})"#));
    game.console_command(&format!(r#"apply_condition("fen", "poisoned", {DAY})"#));
    frames(game, 3);
    game.world.hero.effects.push(ActiveCondition { remaining: Some(conc), source: "blur@player".into(), ..Default::default() });
    game.world.hero.concentration = Some(("blur@player".into(), conc));
}

/// Seconds left: of the hero's poison, of its concentration (0: over), of Fenwick's poison (his record has it once the game is saved).
fn left(game: &mut Game) -> [f32; 3] {
    game.save_game("look").expect("saved");
    let poisoned = |l: &[ActiveCondition]| l.iter().find(|a| a.condition == Some(Condition::Poisoned) && a.source.is_empty()).and_then(|a| a.remaining).unwrap_or(0.0);
    let fen = game.world.party.members.iter().find(|c| c.name == "fen").expect("Fenwick");
    [poisoned(&game.world.hero.effects), game.world.hero.concentration.as_ref().map_or(0.0, |c| c.1), poisoned(&fen.sheet.effects)]
}

/// What `goes_by` does takes `hours` on the clock and off all three.
fn passes(game: &mut Game, what: &str, hours: f64, goes_by: impl FnOnce(&mut Game)) {
    let (was, from) = (left(game), game.world.total_hours());
    goes_by(game);
    let (now, took) = (left(game), game.world.total_hours() - from);
    assert!((took - hours).abs() < 0.01, "{what}: {took} hours on the clock, not {hours}");
    for (k, whose) in ["the hero's condition", "the hero's concentration", "the member's condition"].into_iter().enumerate() {
        let ran = was[k] - now[k];
        // (The frames in between are seconds of play too.)
        let want = (hours * 3600.0) as f32;
        assert!(ran >= want - 1.0 && ran < want + 15.0, "{what}: {whose} ran down by {ran} seconds, not {want}: {}", game.status());
    }
}

#[test]
fn a_ritual_a_search_and_hours_let_pass_run_down_what_lasts() {
    if !crate::common::start("time_passes::a_ritual_a_search_and_hours_let_pass_run_down_what_lasts", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("time_passes");
    let mut game = room(&tmp);
    lasting(&mut game, 5.0 * 3600.0);
    passes(&mut game, "a search", 1.0 / 60.0, |g| {
        assert!(g.bar_pick_entry("search"), "the action bar has Search: {}", field(g, "bar"));
        frames(g, 2);
        assert_ne!(field(g, "search"), "-", "searched: {}", g.status());
    });
    passes(&mut game, "a ritual", 10.0 / 60.0, |g| {
        // (A wizard's: any ritual of the spellbook, no slot.)
        g.walk_alone("fen").expect("Fenwick walks alone");
        frames(g, 2);
        let fen = g.world.party.members.iter_mut().find(|c| c.name == "fen").unwrap();
        fen.sheet.spells.insert("comprehend-languages".into());
        let slots = fen.sheet.slots_spent;
        assert_eq!(g.cast_out_of_fight("comprehend-languages", None, false), Ok(()));
        let fen = g.world.party.members.iter().find(|c| c.name == "fen").unwrap();
        assert_eq!(fen.sheet.slots_spent, slots, "as a ritual, without a slot");
        g.walk_alone("party").expect("the party walks");
    });
    // (What autoplay's `settime +H` calls, and coming to after a fight.)
    passes(&mut game, "hours let pass", 2.0, |g| g.advance_time(2.0));
    // A script's or an event's `pass_time`, half an hour too, and past midnight.
    passes(&mut game, "pass_time(0.5)", 0.5, |g| {
        g.console_command("pass_time(0.5)");
        frames(g, 3);
    });
    let (hour, day) = (game.world.clock.hour, game.world.clock.day);
    game.console_command("pass_time(-1); pass_time(0)");
    frames(&mut game, 3);
    assert!((game.world.clock.hour - hour).abs() < 0.01 && game.world.clock.day == day, "no hours back: {}", game.status());
    // More than the spell had left: it is over.
    game.advance_time(3.0);
    frames(&mut game, 3);
    let now = left(&mut game);
    assert!(now[1] == 0.0 && !game.world.hero.effects.iter().any(|a| a.source == "blur@player"), "the spell is over: {}", game.status());
    assert!(now[0] > 0.0 && now[2] > 0.0, "the day's conditions are not: {now:?}");
}

#[test]
fn a_nights_sleep_and_one_too_soon_run_down_what_lasts() {
    if !crate::common::start("time_passes::a_nights_sleep_and_one_too_soon_run_down_what_lasts", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("time_passes_sleep");
    let mut game = room(&tmp);
    lasting(&mut game, 0.0);
    game.world.hero.concentration = None;
    let sleep = |g: &mut Game| {
        let (was, from) = (left(g), g.world.total_hours());
        g.console_command("sleep(8)");
        assert!(until(g, 600, |g| g.world.total_hours() > from + 7.9), "slept: {}", g.status());
        frames(g, 100);
        let now = left(g);
        [was[0] - now[0], was[2] - now[2]]
    };
    for night in ["a night", "a second one too soon"] {
        for ran in sleep(&mut game) {
            assert!((ran - 8.0 * 3600.0).abs() < 30.0, "{night}: eight hours of a condition, not {ran} seconds");
        }
    }
}

#[test]
fn hours_slept_off_after_a_poison_run_down_what_lasts() {
    if !crate::common::start("time_passes::hours_slept_off_after_a_poison_run_down_what_lasts", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("time_passes_poison");
    let mut game = room(&tmp);
    // Essence of Ether (DC 15): unconscious for 8 hours. (The library's; the example has the basic vial alone.)
    let vial = game.project.db.items.iter_mut().find(|i| i.id == "poison-basic-vial").expect("the vial");
    vial.poison = rustpg_engine::srd::poisons::PoisonDef::preset("essence-of-ether");
    lasting(&mut game, 10.0 * 3600.0);
    // (Another condition than the poison's own Poisoned: a day's.)
    for a in game.world.hero.effects.iter_mut().filter(|a| a.condition == Some(Condition::Poisoned)) {
        a.source = "test".into();
    }
    let from = game.world.total_hours();
    for _ in 0..60 {
        if game.world.total_hours() > from + 7.0 {
            break;
        }
        game.console_command(r#"poison("player", "poison-basic-vial")"#);
        frames(&mut game, 2);
    }
    let took = ((game.world.total_hours() - from) * 3600.0) as f32;
    assert!((took - 8.0 * 3600.0).abs() < 30.0, "passed out for 8 hours, not {took} s: {}", game.status());
    let day = game.world.hero.effects.iter().find(|a| a.source == "test").and_then(|a| a.remaining).unwrap_or(0.0);
    assert!((DAY - day - took).abs() < 30.0, "the day's condition ran down by {} s", DAY - day);
    // (Unconscious is incapacitated, SRD 5.2.1: the spell of ten hours is over all the same.)
    assert!(game.world.hero.concentration.is_none() && !game.world.hero.effects.iter().any(|a| a.source == "blur@player"), "passed out, still concentrating: {}", game.status());
}

/// The example's journeys by signpost are journeys (0.45): what lasts runs down by the hours of the way, where until then only
/// the clock was turned.
#[test]
fn a_journey_by_signpost_runs_down_what_lasts() {
    if !crate::common::start("time_passes::a_journey_by_signpost_runs_down_what_lasts", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("time_passes_signpost");
    let mut game = room(&tmp);
    lasting(&mut game, 23.0 * 3600.0);
    game.console_command("set_hour(6)");
    frames(&mut game, 3);
    let hours: f64 = crate::testroom::ask(&mut game, "signpost_hours(signposts()[0], signposts()[1])").parse().expect("the hours of the way");
    assert!(hours > 0.5 && hours < 17.0, "{hours} hours");
    let to = crate::testroom::ask(&mut game, "signposts()[1].map").trim_matches('"').to_string();
    passes(&mut game, "a journey by signpost", hours, |g| {
        g.console_command(r#"set_var("signpost_from", 0); set_var("signpost_options", 1); set_var("signpost_option_0", 1); set_var("signpost_pick", 0)"#);
        frames(g, 3);
        g.console_command("signpost_travel()");
        assert!(until(g, 400, |g| field(g, "map") == to && !g.fading()), "there: {}", g.status());
    });
}
