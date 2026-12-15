//! The indexes the game's update keeps instead of searching every entity each frame (who stands
//! near which tiles for collision, the map's placed entities by uid for the clock's events) answer
//! as the search does, in the example's village while its people walk, when a stand-in is added,
//! a character is put elsewhere at once, hidden and shown again, after the map was left and
//! entered again, and after a saved game was loaded (`Game::indexes_agree`).

use rustpg_engine::entity::EntityKind;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

/// `frames`, the indexes checked after every one (between a frame's update and the next one's
/// rebuild is where something moved within the frame must have been listed again).
fn checked(game: &mut Game, n: usize, what: &str) {
    for k in 0..n {
        frames(game, 1);
        if let Err(e) = game.indexes_agree() {
            panic!("{what}, after {} frames: {e}", k + 1);
        }
    }
}

#[test]
fn the_update_s_indexes_answer_as_a_search_does() {
    if !crate::common::start("scaling::the_update_s_indexes_answer_as_a_search_does", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("scaling");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");
    let project = Project::load(&root).expect("the example loads");
    // A named character of the village to move around, and a character definition for a stand-in.
    let village = project.load_map("village").expect("the village loads");
    let walker = village.entities.iter().find(|e| e.kind == EntityKind::Character && !e.name.is_empty()).expect("a named character in the village").name.clone();
    let stand_in = project.db.characters.first().expect("a character definition").id.clone();

    // A saved game in the village at noon, loaded (no *Map enter* events: the intro stays away).
    let save = root.join("saves/scaling_test.ron");
    std::fs::create_dir_all(save.parent().unwrap()).unwrap();
    std::fs::write(&save, "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1904.0, 991.0), player_facing: Up, hour: 12.0)").unwrap();
    let start = StartOptions { load: Some(save), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    game.indexes_agree().expect("loaded");
    checked(&mut game, 120, "people walking in the village");

    // Added: stand-ins beside the hero.
    for _ in 0..3 {
        game.add_stand_in(EntityKind::Character, &stand_in).expect("room for a stand-in");
        game.indexes_agree().expect("a stand-in added, before the next frame");
    }
    checked(&mut game, 30, "with stand-ins");

    // Put elsewhere at once (more than a tile), hidden and shown again.
    game.console_command(&format!("place(\"{walker}\", 30, 30)"));
    checked(&mut game, 20, "a character put elsewhere");
    game.console_command(&format!("set_active(\"{walker}\", false)"));
    checked(&mut game, 20, "a character hidden");
    game.console_command(&format!("set_active(\"{walker}\", true)"));
    game.console_command(&format!("place(\"{walker}\", 50, 40)"));
    checked(&mut game, 20, "a character shown again and put elsewhere");

    // Another map, and back.
    game.console_command("teleport forest west");
    checked(&mut game, 150, "the forest");
    assert_eq!(field(&game, "map"), "forest");
    game.console_command("teleport village start");
    checked(&mut game, 150, "the village again");
    assert_eq!(field(&game, "map"), "village");
}
