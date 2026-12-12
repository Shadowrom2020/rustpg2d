//! A house's windows outside follow its lamps inside (0.41, *Interiors*). At night every lived-in
//! building's windows glow; Mira's house (`home_mira`, lit by its fireplace and a candle stand, no
//! scenery torch) has its two lights put out inside, the hero leaves, and outside its windows stay
//! dark while the others glow (`status` `lit_windows=GLOWING/ALL,out:home_mira`); so after a save
//! and a load. A house never entered glows as before.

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
        "(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [{fired}], current_map: \"{map}\", player_pos: ({}.0, {}.0), player_facing: Down, hour: 22.0)",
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
