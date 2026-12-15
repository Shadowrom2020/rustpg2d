//! Speech bubbles go with the interface the player hides (H) and come back with it; hidden by a
//! script (`hide_ui()`) or by a cut-scene, the interface is gone and the bubbles stay: the scene's
//! people still speak; the quest markers go with the interface however it is hidden (`marks_shown=`) (`status`: `barks=`, `barks_shown=`, `ui_hidden=`).

use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A key pressed for a frame, then a few frames without it.
fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
}

#[test]
fn speech_bubbles_go_with_the_interface_the_player_hides() {
    if !crate::common::start("barks::speech_bubbles_go_with_the_interface_the_player_hides", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("barks");
    let root = tmp.join("proj");
    example_copy(&root);
    let script = "fn bark_test() { bark(\"player\", \"Fine weather.\", 60); }\nfn bark_hide() { hide_ui(); }\nfn bark_show() { show_ui(); }\nfn bark_scene() { cutscene(\"bark_scene_steps\"); }\nfn bark_scene_steps() { wait(3.0); }\n";
    std::fs::write(root.join("scripts/bark_test.rhai"), script).unwrap();
    // The market square of the village at ten, the intro seen (no cut-scene).
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves").join("quick.ron");
    std::fs::write(&save, "(version: 3, flags: [\"intro_seen\"], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1104.0, 816.0), player_facing: Up, hour: 10.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    frames(&mut game, 90);
    assert_eq!(field(&game, "cutscene"), "-", "{}", game.status());

    game.run_script("bark_test");
    assert!(until(&mut game, 60, |g| field(g, "barks").contains("player:Fine")), "the hero says a line: {}", game.status());
    assert_eq!((field(&game, "ui_hidden").as_str(), field(&game, "barks_shown").as_str()), ("false", "true"), "{}", game.status());

    // H: the interface and the bubble go; H again: both are back (the line is still being said).
    press(&mut game, "h");
    assert_eq!((field(&game, "ui_hidden").as_str(), field(&game, "barks_shown").as_str()), ("true", "false"), "{}", game.status());
    assert!(field(&game, "barks").contains("player:Fine"), "the line goes on unseen: {}", game.status());
    press(&mut game, "h");
    assert_eq!((field(&game, "ui_hidden").as_str(), field(&game, "barks_shown").as_str()), ("false", "true"), "{}", game.status());

    // A script hides the interface for its scene: the bubbles stay.
    game.run_script("bark_hide");
    assert!(until(&mut game, 60, |g| field(g, "ui_hidden") == "true"), "{}", game.status());
    assert_eq!(field(&game, "barks_shown"), "true", "{}", game.status());
    game.run_script("bark_show");
    assert!(until(&mut game, 60, |g| field(g, "ui_hidden") == "false"), "{}", game.status());

    // Hidden by the player, then a cut-scene: its people speak; after it the player's choice holds.
    press(&mut game, "h");
    assert_eq!(field(&game, "barks_shown"), "false", "{}", game.status());
    game.run_script("bark_scene");
    assert!(until(&mut game, 60, |g| field(g, "cutscene") != "-"), "the cut-scene plays: {}", game.status());
    assert_eq!(field(&game, "barks_shown"), "true", "{}", game.status());
    assert!(until(&mut game, 600, |g| field(g, "cutscene") == "-"), "the cut-scene ends: {}", game.status());
    assert_eq!((field(&game, "ui_hidden").as_str(), field(&game, "barks_shown").as_str()), ("true", "false"), "{}", game.status());

    // The quest markers are part of the interface: gone with it, whoever hid it, back with it.
    press(&mut game, "h");
    assert_eq!((field(&game, "ui_hidden").as_str(), field(&game, "marks_shown").as_str()), ("false", "true"), "{}", game.status());
    press(&mut game, "h");
    assert_eq!(field(&game, "marks_shown"), "false", "{}", game.status());
    press(&mut game, "h");
    game.run_script("bark_hide");
    assert!(until(&mut game, 60, |g| field(g, "ui_hidden") == "true"), "{}", game.status());
    assert_eq!(field(&game, "marks_shown"), "false", "hidden by a script: {}", game.status());
}
