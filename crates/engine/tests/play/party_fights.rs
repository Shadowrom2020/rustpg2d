//! A companion in a fight, on a scratch copy of the example in a test room: the guard Dagny (placed as `dagny`, the
//! definition *Town Guard (female)*) joins the hero and goes by her own name in the fight's log; the hero's area spell
//! (Vitriolic Sphere, a 20-foot sphere) hurts her when she stands in it (SRD 5.2.1: an area hits every creature in it);
//! on her turn, which the player plays (0.44), she drinks the Potion of Healing from her own bag, whose healing is in
//! the item's magic parts (its *Bonus Action*, SRD 5.2.1 *Potion of Healing*); she never drinks it by herself.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The test room: the hero (a wizard of level 7 with Vitriolic Sphere) at 3,6, the guard `dagny` at `dagny` following
/// them with `hp` hit points, a goblin `Gob` at 9,6 that can't hurt anyone much (every ability 1, AC 1, 300 HP).
fn room(tmp: &Scratch, dagny: (i32, i32), hp: i32) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("partyroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, (x, y)) in [("guard_f", "dagny", dagny), ("goblin", "Gob", (9, 6))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/partyroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, flags: [], vars: {{}}, entities: {{}}, fired: [], current_map: \"partyroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut() {
        if c.id == "goblin" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
        } else if c.id == "guard_f" {
            c.stats.get_or_insert_with(StatBlock::default).hp = hp;
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "partyroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 7;
    game.world.abilities = Abilities([10, 12, 30, 20, 10, 10]);
    game.world.hero.slots_spent = [0; 9];
    game.world.hero.spells = ["vitriolic-sphere".to_string()].into_iter().collect();
    game.world.hero.prepared = ["vitriolic-sphere".to_string()].into_iter().collect();
    game.world.hero_own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game.console_command(r#"give_item("component-pouch", 1)"#);
    game.console_command(r#"follow("dagny")"#);
    frames(&mut game, 5);
    assert!(field(&game, "companions").contains("dagny:"), "Dagny follows: {}", game.status());
    game
}

/// Dagny's hit points (status `companions=["dagny:HP/MAX…"]`).
fn dagny_hp(game: &Game) -> i32 {
    let c = field(game, "companions");
    c.split("dagny:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("Dagny's hit points: {c}"))
}

fn start_fight(game: &mut Game) {
    game.console_command("start_combat()");
    assert!(until(game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
}

#[test]
fn a_companion_goes_by_her_name_and_the_heros_area_spell_hurts_her() {
    if !crate::common::start("party_fights::a_companion_goes_by_her_name_and_the_heros_area_spell_hurts_her", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_fights_area");
    // (Dagny beside the goblin, six tiles from the hero: in the sphere round the goblin, the hero not.)
    let mut game = room(&tmp, (8, 6), 300);
    start_fight(&mut game);
    assert!(until(&mut game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-"), "the hero's turn: {}", field(&game, "combat"));
    let before = dagny_hp(&game);
    assert_eq!(game.turn_command("cast vitriolic-sphere Gob"), "ok");
    frames(&mut game, 6);
    let log = game.turn_command("log 12");
    assert!(dagny_hp(&game) < before, "the sphere hurt Dagny: {before} -> {} | {log}", dagny_hp(&game));
    // Her own name in the log, not her definition's.
    assert!(log.contains("Dagny: DEX"), "her save under her name: {log}");
    assert!(!log.contains("Town Guard"), "not the definition's name: {log}");
}

#[test]
fn a_companion_drinks_her_own_potion_on_her_turn_played_by_the_player() {
    if !crate::common::start("party_fights::a_companion_drinks_her_own_potion_on_her_turn_played_by_the_player", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_fights_potion");
    let mut game = room(&tmp, (4, 6), 30);
    game.console_command(r#"give_item_to("dagny", "potion", 1)"#);
    frames(&mut game, 3);
    start_fight(&mut game);
    // Below a third of her 30 hit points: she doesn't drink by herself (the hero's turns pass, hers wait for the player).
    game.console_command(r#"heal_character("dagny", -21)"#);
    assert!(until(&mut game, 100, |g| dagny_hp(g) == 9), "Dagny at 9 of 30: {}", field(&game, "companions"));
    let whose = |g: &Game| field(g, "combat").split(':').nth(1).unwrap_or_default().to_string();
    let mut hers = false;
    for _ in 0..6 {
        assert!(until(&mut game, 4000, |g| g.party_turn() && field(g, "react") == "-"), "a turn the player plays: {}", game.status());
        if whose(&game) == "dagny" {
            hers = true;
            break;
        }
        game.turn_command("end");
        frames(&mut game, 2);
    }
    assert!(hers, "her turn comes: {}", game.turn_command("log 12"));
    assert_eq!(dagny_hp(&game), 9, "she drank nothing by herself: {}", game.turn_command("log 12"));
    // Her turn: the potion from her bag (healing in its magic parts), her Bonus Action.
    // (She is asked whom to heal, as the hero is, the one hurt most first: E, herself.)
    assert_eq!(game.turn_command("use potion"), "ok");
    assert!(until(&mut game, 20, |g| field(g, "aim") == "heal:dagny"), "whom to heal: {}", field(&game, "aim"));
    rustpg_engine::runtime::input::inject(&[], &[rustpg_engine::gfx::prelude::KeyCode::E]);
    frames(&mut game, 1);
    rustpg_engine::runtime::input::inject(&[], &[]);
    frames(&mut game, 4);
    assert!(dagny_hp(&game) > 9, "she drank: {}", game.turn_command("log 12"));
    let log = game.turn_command("log 12");
    assert!(log.contains("Dagny drinks Potion of Healing."), "the log says it: {log}");
}
