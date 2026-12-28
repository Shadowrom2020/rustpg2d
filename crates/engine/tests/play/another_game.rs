//! Another game takes the place of the one played: a save loaded in the middle of a fight starts as it was written (its hour,
//! the hero's hit points), nothing of the fight goes on or is wound down in it. What else goes and what stays is the table of
//! `runtime/changes_tests.rs`.

use crate::common::{field, frames, until, Scratch};
use crate::screens::room;

#[test]
fn a_save_loaded_in_a_fight_is_as_it_was_written() {
    if !crate::common::start("another_game::a_save_loaded_in_a_fight_is_as_it_was_written", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("another_game_fight");
    let mut game = room(&tmp, true);
    game.world.party.levelups.clear();
    game.save_game("before").expect("saved");
    let (hour, hp) = (game.world.clock.hour, game.world.hero.hp);
    assert!(hp.is_some_and(|hp| hp > 1), "{hp:?}");
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| g.heros_turn()), "the hero's turn: {}", field(&game, "combat"));
    // The hero falls; the save is loaded from there.
    game.console_command(&format!("hurt {}", hp.unwrap()));
    frames(&mut game, 5);
    assert!(field(&game, "combat") != "off" && game.world.hero.hp == Some(0), "down in the fight: {}", game.status());
    game.load_game("before").expect("the save loads");
    assert!(until(&mut game, 400, |g| field(g, "map") == "scroom" && !g.fading()), "the save's map: {}", game.status());
    // (A fight wound down there would have passed 1 to 4 hours, the time it takes to come to, and left the hero on 1 hit point.)
    assert!((game.world.clock.hour - hour).abs() < 0.1, "the save's hour {hour}, not {}", game.world.clock.hour);
    assert_eq!(game.world.hero.hp, hp, "the save's hit points: {}", game.status());
    assert_eq!(field(&game, "combat"), "off", "no fight goes on");
    assert!(!game.status().contains("You come to"), "nobody comes to: {}", field(&game, "toasts"));
}
