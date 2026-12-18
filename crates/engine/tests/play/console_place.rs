//! `place(target, x, y)` (the console's, a script's) finds a character by its placed name, else by its
//! definition's id: a giant rat placed without a name (as a spawner's are) is put beside the hero by
//! `place("giant-rat", …)`.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

#[test]
fn place_finds_a_character_by_its_definition() {
    if !crate::common::start("console_place::place_finds_a_character_by_its_definition", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("console_place");
    let root = tmp.join("proj");
    example_copy(&root);
    // An unnamed giant rat far from the hero's spot in the village (tile 59, 30).
    let path = root.join("maps/village.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the village loads");
    assert!(!m.entities.iter().any(|e| e.def == "giant-rat"), "no giant rat in the village before");
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Character, "giant-rat", 20.0 * 32.0 + 16.0, 20.0 * 32.0 + 31.0));
    rustpg_engine::map::io::save(&m, &path).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    std::fs::write(root.join("saves/start.ron"), "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1904.0, 991.0), player_facing: Up, hour: 12.0)").unwrap();
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 5);
    assert!(!field(&game, "statblocks").contains("giant-rat:"), "the rat is far away: {}", field(&game, "statblocks"));
    game.console_command("place(\"giant-rat\", 61, 30)");
    frames(&mut game, 2);
    assert!(field(&game, "statblocks").contains("giant-rat:"), "the rat beside the hero: {}", field(&game, "statblocks"));
}
