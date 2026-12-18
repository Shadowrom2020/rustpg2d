//! Shift+Tab is *Previous tab* wherever Tab is *Next tab* (here the journal's tabs; the shop, the
//! store, the action bar and travel read the same two actions): it goes back one tab and never on.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// Keys held, the last of them pressed for a frame, then a few frames without.
fn press_with(game: &mut Game, held: &[&str], name: &str) {
    let key = |n: &str| key_from_name(n).unwrap_or_else(|| panic!("no key {n}"));
    let mut down: Vec<_> = held.iter().map(|n| key(n)).collect();
    down.push(key(name));
    inject(&down, &[key(name)]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
}

#[test]
fn shift_tab_goes_to_the_previous_tab() {
    if !crate::common::start("tab_keys::shift_tab_goes_to_the_previous_tab", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("tab_keys");
    let root = tmp.join("proj");
    example_copy(&root);
    // The market square of the village at ten, the intro seen (no cut-scene).
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves").join("quick.ron");
    std::fs::write(&save, "(version: 3, flags: [\"intro_seen\"], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1104.0, 816.0), player_facing: Up, hour: 10.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    frames(&mut game, 90);
    press_with(&mut game, &[], "j");
    let tab = |g: &Game| field(g, "journal").split(':').next().unwrap_or("").to_string();
    let first = tab(&game);
    assert_ne!(first, "closed", "{}", game.status());
    press_with(&mut game, &[], "tab");
    let second = tab(&game);
    assert_ne!(second, first, "Tab goes on: {}", game.status());
    press_with(&mut game, &[], "tab");
    let third = tab(&game);
    assert!(third != second && third != first, "Tab goes on again: {}", game.status());
    press_with(&mut game, &["shift"], "tab");
    assert_eq!(tab(&game), second, "Shift+Tab goes back one: {}", game.status());
    press_with(&mut game, &["shift"], "tab");
    assert_eq!(tab(&game), first, "and back again: {}", game.status());
}
