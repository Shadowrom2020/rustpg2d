//! Esc while the hero aims an attack in a fight (choosing a target) cancels the aim and does not
//! open the pause menu; Esc with nothing aimed opens it (`status`: `combat=` `:aim=`, `menu=`).

use rustpg2d_engine::entity::{EntityInstance, EntityKind};
use rustpg2d_engine::map::Map;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, key_from_name};
use rustpg2d_engine::runtime::{Game, StartOptions};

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
fn escape_cancels_the_aim_and_does_not_open_the_menu() {
    if !crate::common::start("aim_escape::escape_cancels_the_aim_and_does_not_open_the_menu", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("aim_escape");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg2d_engine::srd::dice::seed(5);
    let mut m = Map::new("esctest", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut foe = EntityInstance::new(uid, EntityKind::Character, "cursor_foe", 9.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    foe.name = "Foe".into();
    m.entities.push(foe);
    rustpg2d_engine::map::io::save(&m, &root.join("maps/esctest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"esctest\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The example's guard as a foe.)
    let mut foe = project.db.character("guard").expect("the example's guard").clone();
    (foe.id, foe.name, foe.hostile, foe.faction) = ("cursor_foe".into(), "Foe".into(), true, "monsters".into());
    foe.triggers.clear();
    project.db.characters.push(foe);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");

    assert!(until(&mut game, 200, |g| field(g, "map") == "esctest" && !g.fading()), "the test room: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    assert!(until(&mut game, 1200, |g| field(g, "combat").split(':').nth(1) == Some("player")), "the hero's turn: {}", field(&game, "combat"));
    frames(&mut game, 10);
    // Attack: the cursor aims; Esc takes the aim away and the menu stays shut.
    press(&mut game, "x");
    let aimed = |g: &Game| g.status().contains(":aim=");
    if !aimed(&game) {
        // (A choice window first: take the first row.)
        press(&mut game, "enter");
    }
    assert!(aimed(&game), "the hero aims: {}", field(&game, "combat"));
    press(&mut game, "escape");
    assert!(!aimed(&game), "Esc takes the aim away: {}", field(&game, "combat"));
    assert_eq!(field(&game, "menu"), "-", "and does not open the menu: {}", game.status());
    // Nothing aimed: Esc opens the menu as before.
    press(&mut game, "escape");
    assert_eq!(field(&game, "menu"), "main", "{}", game.status());
}
