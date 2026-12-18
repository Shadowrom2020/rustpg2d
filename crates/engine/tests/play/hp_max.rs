//! Hit points never stay above a lowered maximum (`Game::keep_hp_within_max`): a script that makes
//! the example's hero (10 hit points, no class) a wizard (a d6 a level) left them at 10 of 6. On a
//! scratch copy of the example, a save in the house.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// `hp:NOW/MAX` of the `sheet=` field.
fn hp(game: &Game) -> (i32, i32) {
    let sheet = field(game, "sheet");
    let hp = sheet.split('|').find_map(|p| p.strip_prefix("hp:")).unwrap_or_default().to_string();
    let (now, max) = hp.split_once('/').unwrap_or_default();
    (now.parse().unwrap_or(-1), max.parse().unwrap_or(-1))
}

#[test]
fn hit_points_come_down_to_a_lowered_maximum() {
    if !crate::common::start("hp_max::hit_points_come_down_to_a_lowered_maximum", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hp_max");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let text = "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"house\", player_pos: (176.0, 176.0), player_facing: Down, hour: 12.0)";
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "house" && !g.fading()), "the house: {}", game.status());
    let (now, max) = hp(&game);
    assert!(now == max && max > 8, "full hit points to start with: {now}/{max}");
    game.console_command("set_class(\"player\", \"wizard\")");
    assert!(until(&mut game, 100, |g| hp(g).1 < max), "the wizard's lower maximum: {}", field(&game, "sheet"));
    frames(&mut game, 2);
    let (now, lowered) = hp(&game);
    assert_eq!(now, lowered, "the hit points came down to the new maximum ({now}/{lowered}, were {max})");
}
