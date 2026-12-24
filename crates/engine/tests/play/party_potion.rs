//! A party member lying stable after a fight gets up when healed outside a fight (0.44, `turns::combat_heal`): Kit,
//! down at 0 HP with hours still to lie (`Companion::wake_at`) in a save, is given a Potion of Healing as the
//! autoplay word `use potion` gives it (the choice of whom opens on the one hurt most, Kit); Kit has hit points
//! again and stands up, and still stands after saving and loading.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero at 3,6 of `potionroom` with a Potion of Healing and hit points to spare, Kit and Lin
/// (the definition `guard_f` without a class, 12 HP) joined. The clock stands still.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("potionroom", 20, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 12.0 * 32.0), grass);
    for (name, x, y) in [("kit", 4, 7), ("lin", 4, 5)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/potionroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"potionroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = None;
        c.triggers.clear();
        c.equipment = Default::default();
        c.inventory.clear();
        let mut b = c.stats.clone().unwrap_or_else(rustpg_engine::srd::commoner);
        b.abilities = Abilities([10, 10, 10, 10, 10, 10]);
        b.size = rustpg_engine::srd::Size::Medium;
        b.hp = 12;
        c.stats = Some(b);
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "potionroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero_own.max_hp = 500;
    game.world.player_hp = Some(500);
    game.console_command(r#"give_item("potion", 1)"#);
    for name in ["kit", "lin"] {
        game.console_command(&format!(r#"join_party("{name}")"#));
        assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == name)), "{name} joins: {}", game.status());
    }
    frames(&mut game, 4);
    game
}

/// A member's part of `companions=` (`kit:12/12@4,7`, `kit:0/12:down@4,7`).
fn member(game: &Game, name: &str) -> String {
    let all = companions(game);
    all.split('"').find(|p| p.starts_with(&format!("{name}:"))).unwrap_or_else(|| panic!("no {name} in companions={all}")).to_string()
}

/// The whole `companions=` list (`field` stops at its first space).
fn companions(game: &Game) -> String {
    let all = game.status();
    all.split(" companions=").nth(1).and_then(|s| s.split(" party=").next()).unwrap_or("-").to_string()
}

/// A member's HP from its part of `companions=`.
fn hp(game: &Game, name: &str) -> i32 {
    let part = member(game, name);
    part[name.len() + 1..].split('/').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("an HP in {part}"))
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The bug of 0.44's playtest: a member lying stable after a fight, healed with a potion afterwards, got its hit
/// points but stayed down until its hours were over.
#[test]
fn a_potion_raises_a_member_lying_stable() {
    if !crate::common::start("party_potion::a_potion_raises_a_member_lying_stable", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_potion");
    let mut game = room(&tmp);

    // Kit stable at 0 HP where it fell, to come to in eight hours, as a fight leaves it; saved and loaded so.
    let wake = game.world.game_hours() + 8.0;
    let (x, y) = (4.0 * 32.0 + 16.0, 7.0 * 32.0 + 31.0);
    let kit = game.world.companions.iter_mut().find(|c| c.name == "kit").expect("Kit is a member");
    (kit.hp, kit.down, kit.wake_at) = (Some(0), Some([x, y]), Some(wake));
    game.save_game("stable").expect("saved");
    game.load_game("stable").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "potionroom" && !g.fading()), "loaded: {}", game.status());
    frames(&mut game, 10);
    assert!(member(&game, "kit").starts_with("kit:0/") && member(&game, "kit").contains(":down"), "Kit lies at 0 HP: {}", companions(&game));
    assert!(!member(&game, "lin").contains(":down"), "Lin stands: {}", companions(&game));
    assert_eq!(field(&game, "combat"), "off", "no fight: {}", game.status());
    assert!(game.world.game_hours() < wake, "Kit's hours aren't over: only the potion can raise it");

    // The potion, as `use potion`: the choice opens on Kit (the most hurt), the confirm key gives it.
    assert_eq!(game.item_command("use", "potion"), "used");
    assert!(until(&mut game, 30, |g| field(g, "aim") == "heal:kit"), "the choice opens on Kit: {}", game.status());
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 60, |g| hp(g, "kit") > 0), "Kit was healed: {}", companions(&game));
    frames(&mut game, 30);
    assert_eq!(game.world.hero.inventory.count("potion"), 0, "the potion was drunk");
    let kit_hp = hp(&game, "kit");
    assert!(!member(&game, "kit").contains(":down"), "Kit got up with {kit_hp} HP: {}", companions(&game));
    assert!(!field(&game, "bodies").split(',').any(|b| b.starts_with("kit:") && !b.starts_with("kit:rising")), "Kit lies no more: bodies={}", field(&game, "bodies"));
    let saved = game.world.companions.iter().find(|c| c.name == "kit").expect("still a member");
    assert_eq!((saved.down, saved.wake_at, saved.hp.unwrap_or(12) > 0), (None, None, true), "the world state knows it: {saved:?}");

    // Saved and loaded: still standing, with its hit points.
    game.save_game("healed").expect("saved");
    game.load_game("healed").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "potionroom" && !g.fading()), "loaded: {}", game.status());
    frames(&mut game, 10);
    assert!(!member(&game, "kit").contains(":down") && hp(&game, "kit") == kit_hp, "Kit still stands with {kit_hp} HP: {}", companions(&game));
}
