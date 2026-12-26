//! Script functions aimed at characters and places: `damage_area` from the developer console hits
//! the characters in the area while a fight waits for the hero's turn, and `apply_condition` /
//! `remove_condition` find a character placed without a name by its definition's id (as `place`
//! does). In a test room of grass on a scratch copy of the example: the hero at 3,6, an unnamed
//! giant rat (armour class 1, 5000 hit points) at 6,6.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room with its unnamed rat; the hero with 1000 hit points.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("targetroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Character, "giant-rat", 6.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0));
    rustpg_engine::map::io::save(&m, &root.join("maps/targetroom.map")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    if let Some(s) = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").and_then(|c| c.stats.as_mut()) {
        s.hp = 5000;
        s.ac = 1;
    }
    let mut game = Game::new(project, StartOptions { map: Some("targetroom".into()), pos: Some(vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "targetroom"), "the test room: {}", field(&game, "map"));
    frames(&mut game, 30);
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game
}

/// The rat's hit points, from `foes=` (`["giant-rat:HP/MAX@X,Y"]`).
fn rat_hp(game: &Game) -> i32 {
    let foes = field(game, "foes");
    let at = foes.find("giant-rat:").unwrap_or_else(|| panic!("no rat in foes={foes}")) + "giant-rat:".len();
    foes[at..].split('/').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("foes={foes}"))
}

#[test]
fn damage_area_hits_in_a_fight_on_the_heros_turn() {
    if !crate::common::start("script_targets::damage_area_hits_in_a_fight_on_the_heros_turn", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("script-targets-area");
    let mut game = room(&tmp);
    let before = rat_hp(&game);
    // Outside a fight first.
    game.console_command("damage_area(6.5, 6.5, 1.0, 7)");
    assert!(until(&mut game, 60, |g| rat_hp(g) == before - 7), "outside a fight: {} -> {}", before, field(&game, "foes"));
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    for _ in 0..3000 {
        if field(&game, "combat").split(':').nth(1) == Some("player") && game.turn_command("specs") != "not the player's turn" {
            break;
        }
        frames(&mut game, 1);
    }
    let before = rat_hp(&game);
    game.console_command("damage_area(6.5, 6.5, 1.0, 9)");
    frames(&mut game, 30);
    assert_eq!(rat_hp(&game), before - 9, "on the hero's turn: combat={}", field(&game, "combat"));
}

#[test]
fn conditions_find_an_unnamed_character_by_its_definition() {
    if !crate::common::start("script_targets::conditions_find_an_unnamed_character_by_its_definition", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("script-targets-conditions");
    let mut game = room(&tmp);
    assert!(!field(&game, "npc_effects").contains("giant-rat:"), "no condition before: {}", field(&game, "npc_effects"));
    game.console_command("apply_condition(\"giant-rat\", \"blinded\", 60)");
    assert!(until(&mut game, 30, |g| field(g, "npc_effects").contains("giant-rat:blinded")), "the unnamed rat blinded: {}", field(&game, "npc_effects"));
    game.console_command("remove_condition(\"giant-rat\", \"blinded\")");
    assert!(until(&mut game, 30, |g| !field(g, "npc_effects").contains("giant-rat:")), "and no longer: {}", field(&game, "npc_effects"));
}
