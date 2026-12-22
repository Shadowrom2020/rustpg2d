//! A plugin's key in play and in Options › Controls: the example's Minimap plugin hides and shows
//! the minimap on N (its own key, no action of the game's); the Controls page lists it under the
//! plugin's name beside the Quest glance's key, a key that clashes is named, and the key chosen
//! there is saved with the settings and works in play.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// A key pressed for a frame, then a few frames without it.
fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
}

/// The `plugin_keys=` field: `["minimap/toggle:N:1", …]`.
fn keys(game: &Game) -> String {
    field(game, "plugin_keys")
}

#[test]
fn a_plugins_key_is_listed_rebound_saved_and_pressed() {
    if !crate::common::start("plugin_keys::a_plugins_key_is_listed_rebound_saved_and_pressed", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("plugin-keys");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The house starts no story.)
    let mut game = Game::new(project, StartOptions { title: false, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    assert_eq!(field(&game, "minimap"), "shown");
    assert!(keys(&game).contains("\"minimap/toggle:N:0\""), "the minimap's key is N: {}", keys(&game));

    // N in play: the plugin's function hides the minimap, and shows it again.
    press(&mut game, "n");
    assert_eq!(field(&game, "minimap"), "hidden");
    assert!(keys(&game).contains("\"minimap/toggle:N:1\""), "{}", keys(&game));
    press(&mut game, "n");
    assert_eq!(field(&game, "minimap"), "shown");

    // Options › Gameplay › Controls (the main menu's fifth row is Options).
    press(&mut game, "escape");
    for _ in 0..4 {
        press(&mut game, "down");
    }
    press(&mut game, "enter");
    let tab = game.window_tab_pos("gameplay").expect("the Options window has a Gameplay tab");
    inject_mouse(Some(MouseInject { pos: tab, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos: tab, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    frames(&mut game, 2);
    // (Controls... is the tab's seventh row.)
    for _ in 0..6 {
        press(&mut game, "down");
    }
    press(&mut game, "enter");
    assert_eq!(field(&game, "menu"), "controls");
    // The plugins' names over their keys, after the game's own actions.
    let status = game.status();
    for row in ["\"Minimap\"", "\"Minimap (show / hide)\"", "\"Quest glance\"", "\"Glance at the quests (hold)\""] {
        assert!(status.contains(row), "the Controls page has the row {row}: {status}");
    }
    let mut found = false;
    for _ in 0..12 {
        if game.status().contains("\">Minimap (show / hide)\"") {
            found = true;
            break;
        }
        press(&mut game, "up");
    }
    assert!(found, "the minimap's key is a row to pick");

    // J is the journal's: the row says so, and the key is the plugin's all the same.
    press(&mut game, "enter");
    press(&mut game, "j");
    assert!(keys(&game).contains("\"minimap/toggle:J:2!journal\""), "J clashes with the journal: {}", keys(&game));
    // 9 is nobody's (B is the companions' orders since 0.40, Y the next formation since 0.44).
    press(&mut game, "enter");
    press(&mut game, "9");
    assert!(keys(&game).contains("\"minimap/toggle:9:2\""), "{}", keys(&game));
    let dir = std::env::var("RUSTPG_SETTINGS_DIR").expect("the test's settings folder");
    let saved: String = std::fs::read_dir(&dir).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path().join("settings.ron")).ok()).collect();
    assert!(saved.contains("\"minimap/toggle\": \"9\""), "the key is saved with the settings: {saved}");

    // Back in play, 9 hides the minimap and N does nothing any more.
    for _ in 0..5 {
        if field(&game, "menu") == "-" {
            break;
        }
        press(&mut game, "escape");
    }
    assert_eq!(field(&game, "menu"), "-");
    press(&mut game, "n");
    assert_eq!(field(&game, "minimap"), "shown");
    press(&mut game, "9");
    assert_eq!(field(&game, "minimap"), "hidden");
    assert!(keys(&game).contains("\"minimap/toggle:9:3\""), "{}", keys(&game));
}
