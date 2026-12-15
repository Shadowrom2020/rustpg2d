//! What a character carries in both hands (*Carry prop*, `carry()`) stays with the game: a save
//! loaded shows it in their arms without the trigger that gave it running again, and a character
//! placed carrying (`EntityInstance::carrying`) starts out with it.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

/// The status's `held=[…]` list (its items are apart by ", ").
fn held_now(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" held=[").expect("held= in the status");
    status[at..].split(']').next().unwrap_or_default().to_string()
}

#[test]
fn a_carried_prop_is_kept_by_a_save() {
    if !crate::common::start("carried::a_carried_prop_is_kept_by_a_save", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("carried");
    let root = tmp.join("proj");
    example_copy(&root);
    // Two porters beside the hero's spot in the village (tile 59, 30): one placed carrying a crate.
    let path = root.join("maps/village.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the village loads");
    for (name, x, carrying) in [("porter_a", 61.0, "crate"), ("porter_b", 62.0, "")] {
        let uid = m.alloc_uid();
        let e = EntityInstance { name: name.into(), behavior: Some(rustpg_engine::defs::Behavior::Static), carrying: carrying.into(), ..EntityInstance::new(uid, EntityKind::Character, "villager", x * 32.0 + 16.0, 31.0 * 32.0 + 31.0) };
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &path).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    std::fs::write(root.join("saves/start.ron"), "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (1904.0, 991.0), player_facing: Up, hour: 12.0)").unwrap();
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 5);
    let held = held_now(&game);
    assert!(held.contains("porter_a:crate") && !held.contains("porter_b:"), "placed carrying: {held}");
    // The crate changes hands by the script's carry(), then the game is saved and loaded.
    game.console_command("carry(\"porter_a\", \"\"); carry(\"porter_b\", \"crate\")");
    frames(&mut game, 3);
    let held = held_now(&game);
    assert!(held.contains("porter_b:crate") && !held.contains("porter_a:"), "after carry(): {held}");
    game.save_game("carried").expect("saved");
    game.load_game("carried").expect("the save loads");
    assert!(until(&mut game, 120, |g| !g.fading()), "the load's fade ends");
    frames(&mut game, 3);
    let held = held_now(&game);
    assert!(held.contains("porter_b:crate") && !held.contains("porter_a:"), "after loading: {held}");
}
