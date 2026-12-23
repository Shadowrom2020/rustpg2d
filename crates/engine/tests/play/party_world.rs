//! A party member walked alone does in the world what the hero does (0.44, `runtime/walking.rs`, `Game::actor`): on a
//! scratch copy of the example in a test room, the hero and Milo (the example's rogue, `party_rogue`, his thieves' tools
//! in his bag) joined. Walked alone, Milo climbs the rope, sits on a chair and gets up, gathers at a copper vein with his
//! own pickaxe into his own bag (refused without one though the hero carries one), plants his own seed, jumps a pit,
//! picks the locked chest's lock rolling his own Dexterity (the hero's key isn't offered to him; his own key is), and
//! coats his own weapon with poison. In a dark room his torch lights and the checks see by his light and his eyes,
//! not the hero's darkvision.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::{LightMode, Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};

/// The feet of tile `x, y` (world pixels), where a placed thing stands.
fn feet(x: f32, y: f32) -> (f32, f32) {
    (x * 32.0 + 16.0, y * 32.0 + 31.0)
}

/// The test room `worldroom` (20 x 14 tiles of grass, `dark`: always dark): the hero at 3,6, Milo at 5,6, a climbing
/// rope at 9,3, a chair at 12,6, a copper vein at 12,10, a farm plot at 14,10, the locked chest (the bronze key's,
/// pick DC 12) at 16,6 and a pit (a drop) one tile wide down the column 8 from row 9 to the bottom.
fn room(tmp: &Scratch, dark: bool) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("worldroom", 20, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 14.0 * 32.0), grass);
    if dark {
        m.lighting.mode = LightMode::Dark;
        m.lighting.darkness = 1.0;
    }
    let uid = m.alloc_uid();
    let (x, y) = feet(5.0, 6.0);
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_rogue", x, y);
    e.name = "milo".into();
    m.entities.push(e);
    for (def, tx, ty) in [("chair", 12.0, 6.0), ("vein_copper", 12.0, 10.0), ("soil_plot", 14.0, 10.0), ("locked_chest", 16.0, 6.0)] {
        let uid = m.alloc_uid();
        let (x, y) = feet(tx, ty);
        m.entities.push(EntityInstance::new(uid, EntityKind::Prop, def, x, y));
    }
    let rope = m.decor_slot("climbing_rope");
    let (x, y) = feet(9.0, 3.0);
    m.decor.push(Decor { def: rope, x: x as i32, y: y as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: "pit".into(), x: 8, y: 9, w: 1, h: 5, kind: ZoneKind::Drop { height_ft: 20, target_map: String::new(), target_spawn: String::new() }, triggers: vec![], loot: None, shape: ZoneShape::default() });
    rustpg_engine::map::io::save(&m, &root.join("maps/worldroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"worldroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_rogue") {
        c.triggers.clear();
    }
    let chest = project.db.props.iter_mut().find(|p| p.id == "locked_chest").expect("the example's locked chest");
    chest.lock.as_mut().expect("its lock").key = "bronze_key".into();
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "worldroom" && !g.fading()), "the test room: {}", game.status());
    game.world.abilities = Abilities([10; 6]);
    game.console_command(r#"join_party("milo")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "milo")), "Milo joins: {}", game.status());
    frames(&mut game, 4);
    for _ in 0..6 {
        if field(&game, "dialog") != "true" {
            break;
        }
        press(&mut game, KeyCode::E);
        frames(&mut game, 10);
    }
    assert_eq!(field(&game, "dialog"), "false", "the joining line is closed: {}", game.status());
    game.walk_alone("milo").expect("Milo walks alone");
    frames(&mut game, 3);
    assert_eq!(field(&game, "actor"), "milo", "Milo acts: {}", game.status());
    game
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// A click of `button` on the middle of tile `x, y`.
fn click_tile(game: &mut Game, x: i32, y: i32, b: MouseButton) {
    let pos = game.tile_to_screen(x as f32, y as f32);
    click_at(game, pos, b);
}

fn click_at(game: &mut Game, pos: Vec2, b: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// `companions=`, a list with spaces in it.
fn companions(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" companions=[").expect("companions= in the status");
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// Where Milo stands (`companions=`'s `@X,Y`).
fn milo_tile(game: &Game) -> (i32, i32) {
    let list = companions(game);
    let at = list.split('"').find(|e| e.starts_with("milo:")).and_then(|e| e.rsplit_once('@')).map(|(_, t)| t.to_string()).unwrap_or_default();
    let (x, y) = at.split_once(',').unwrap_or(("-1", "-1"));
    (x.parse().unwrap_or(-1), y.parse().unwrap_or(-1))
}

/// How many of `item` Milo carries (the script's `item_count(item, "milo")`).
fn milo_has(game: &mut Game, item: &str) -> i64 {
    game.console_command(&format!(r#"set_var("n", item_count("{item}", "milo"))"#));
    frames(game, 2);
    game.world.var("n")
}

/// The toasts shown now (`toasts=…`, to the end of the status).
fn toasts(game: &Game) -> String {
    let s = game.status();
    s[s.find(" toasts=").unwrap_or(0)..].to_string()
}

#[test]
fn a_member_walked_alone_climbs_sits_gathers_and_jumps() {
    if !crate::common::start("party_world::a_member_walked_alone_climbs_sits_gathers_and_jumps", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_world_do");
    let mut game = room(&tmp, false);

    // The rope: a click on it walks Milo onto it, and he climbs (the hero stays where he is).
    click_tile(&mut game, 9, 3, MouseButton::Left);
    assert!(until(&mut game, 200, |g| field(g, "climbing").starts_with("true")), "Milo climbs the rope: {} at {:?}", field(&game, "climbing"), milo_tile(&game));
    assert_eq!(field(&game, "tile"), "(3,6)", "the hero stays");
    assert!(!toasts(&game).contains("can't do"), "nothing refused: {}", toasts(&game));

    // The chair: a right click walks him there and he sits; a key stands him up.
    click_tile(&mut game, 12, 6, MouseButton::Right);
    assert!(until(&mut game, 300, |g| field(g, "actorpose").starts_with("sit#")), "Milo sits: {} at {:?}", field(&game, "actorpose"), milo_tile(&game));
    assert_eq!(field(&game, "pose"), "-", "the hero doesn't");
    frames(&mut game, 10);
    assert!(field(&game, "actorpose").starts_with("sit#"), "he stays seated: {}", field(&game, "actorpose"));
    inject(&[KeyCode::Down], &[KeyCode::Down]);
    frames(&mut game, 2);
    inject(&[], &[]);
    assert!(until(&mut game, 20, |g| field(g, "actorpose") == "-"), "a key stands him up: {}", field(&game, "actorpose"));

    // The vein: the hero's pickaxe doesn't help him; with his own, three hits fill his bag, not the hero's.
    game.world.give_item("pickaxe", 1);
    click_tile(&mut game, 12, 10, MouseButton::Right);
    assert!(until(&mut game, 300, |g| toasts(g).contains("Milo needs a pickaxe for the ")), "refused without his own pickaxe: {}", toasts(&game));
    assert!(!field(&game, "gather").contains("vein_copper"), "no hit: {}", field(&game, "gather"));
    game.console_command(r#"give_item_to("milo", "pickaxe", 1)"#);
    frames(&mut game, 3);
    let mut held = String::new();
    for _ in 0..3 {
        press(&mut game, KeyCode::E);
        frames(&mut game, 2);
        held.push_str(&field(&game, "held"));
        frames(&mut game, 28);
    }
    // (The stroke shows his pickaxe in his hand, as the hero's shows theirs.)
    assert!(held.to_lowercase().contains("milo:pickaxe"), "his pickaxe in his hand while he strikes: {held}");
    assert!(until(&mut game, 60, |g| g.status().contains("vein_copper:mined out")), "the vein is mined out: {} {}", field(&game, "props"), field(&game, "gather"));
    assert!(milo_has(&mut game, "copper_ore") > 0, "the ore is in Milo's bag: {}", field(&game, "npcs"));
    assert_eq!(game.world.item_count("copper_ore"), 0, "not in the hero's");

    // The plot: his own seed, out of his own bag.
    game.world.give_item("wheat_seeds", 2);
    game.console_command(r#"give_item_to("milo", "wheat_seeds", 1)"#);
    frames(&mut game, 3);
    click_tile(&mut game, 14, 10, MouseButton::Right);
    assert!(until(&mut game, 300, |g| field(g, "crops").contains("wheat_seeds")), "Milo planted: {} {}", field(&game, "crops"), toasts(&game));
    assert_eq!(milo_has(&mut game, "wheat_seeds"), 0, "his seed went");
    assert_eq!(game.world.item_count("wheat_seeds"), 2, "the hero's stay");

    // The pit: walked to two tiles before it, then running at it, he jumps it by his own Strength.
    click_tile(&mut game, 6, 11, MouseButton::Left);
    assert!(until(&mut game, 300, |g| milo_tile(g) == (6, 11)), "Milo before the pit: {:?}", milo_tile(&game));
    frames(&mut game, 5);
    let run = [KeyCode::Right, KeyCode::LeftShift];
    inject(&run, &run);
    let landed = until(&mut game, 60, |g| milo_tile(g).0 >= 9);
    inject(&[], &[]);
    frames(&mut game, 10);
    assert!(landed, "Milo is past the pit: {:?} fall={}", milo_tile(&game), field(&game, "fall"));
    assert_eq!(field(&game, "fall"), "-", "he didn't fall");
}

#[test]
fn a_member_walked_alone_uses_its_own_key_tools_and_poison() {
    if !crate::common::start("party_world::a_member_walked_alone_uses_its_own_key_tools_and_poison", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_world_lock");
    let mut game = room(&tmp, false);
    // The hero carries the key; Milo his thieves' tools (his definition's).
    game.world.give_item("bronze_key", 1);
    click_tile(&mut game, 16, 6, MouseButton::Right);
    assert!(until(&mut game, 300, |g| field(g, "lock_menu") != "-"), "the lock menu opens for Milo: {} at {:?}", game.status(), milo_tile(&game));
    let menu = field(&game, "lock_menu");
    assert!(menu.contains("pick:12") && !menu.contains("key"), "his tools, not the hero's key: {menu}");
    let pos = game.lock_choice_pos("pick").expect("the pick row");
    click_at(&mut game, pos, MouseButton::Left);
    frames(&mut game, 5);
    let roll = game.world.rolls.last().cloned().expect("a roll");
    assert!(roll.label.to_lowercase().contains("milo") && roll.label.contains("Thieves"), "Milo rolls: {}", roll.label);
    // (DEX 17 and his proficiency, against the hero's DEX 10 without one.)
    assert!(roll.modifier >= 3, "his own modifier: {} ({})", roll.modifier, roll.label);
    let picked = field(&game, "props").contains("locked_chest:open");
    if picked {
        assert!(toasts(&game).contains("Milo picks the lock."), "the toast names him: {}", toasts(&game));
    }
    if !picked {
        // The lock held: his own key opens it.
        game.console_command(r#"give_item_to("milo", "bronze_key", 1)"#);
        frames(&mut game, 3);
        press(&mut game, KeyCode::E);
        assert!(until(&mut game, 30, |g| field(g, "lock_menu").contains("key")), "his own key is offered: {}", field(&game, "lock_menu"));
        let pos = game.lock_choice_pos("key").expect("the key row");
        click_at(&mut game, pos, MouseButton::Left);
        assert!(until(&mut game, 30, |g| field(g, "props").contains("locked_chest:open")), "his key opens it: {}", field(&game, "props"));
    }

    // Poison: he coats the weapon in his own hand from his own bag.
    game.console_command(r#"give_item_to("milo", "poison-basic-vial", 1)"#);
    frames(&mut game, 3);
    assert_eq!(game.item_command("use", "poison-basic-vial"), "used");
    frames(&mut game, 3);
    assert!(field(&game, "membercoating").starts_with("milo:poison-basic-vial>"), "Milo's weapon is coated: {}", field(&game, "membercoating"));
    assert_eq!(field(&game, "coating"), "-", "not the hero's");
    assert_eq!(milo_has(&mut game, "poison-basic-vial"), 0, "the vial is used up");
}

#[test]
fn a_member_walked_alone_sees_by_its_own_torch_and_eyes() {
    if !crate::common::start("party_world::a_member_walked_alone_sees_by_its_own_torch_and_eyes", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_world_dark");
    let mut game = room(&tmp, true);
    // The hero sees in the dark; Milo (a human) doesn't. Milo walks away from the hero.
    game.world.hero_own.darkvision_ft = 60;
    click_tile(&mut game, 14, 3, MouseButton::Left);
    assert!(until(&mut game, 300, |g| milo_tile(g) == (14, 3)), "Milo walks off: {:?}", milo_tile(&game));
    frames(&mut game, 5);
    let senses = field(&game, "senses");
    assert!(senses.starts_with("light:dark") && !senses.contains("darkvision"), "Milo's eyes in the dark: {senses}");
    let lights = field(&game, "lights").parse::<usize>().unwrap_or(0);

    // His torch lights: one light more, and the checks see by it.
    game.console_command(r#"equip("milo", "torch", "offhand")"#);
    frames(&mut game, 5);
    assert_eq!(field(&game, "lights").parse::<usize>().unwrap_or(0), lights + 1, "his torch is a light: {}", field(&game, "lights"));
    let senses = field(&game, "senses");
    assert!(!senses.starts_with("light:dark"), "the light at Milo: {senses}");
    let sneak = field(&game, "sneak");
    let light: f32 = sneak.split(":light").nth(1).and_then(|s| s.split(':').next()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    assert!(light > 0.3, "lit where he stands: {sneak}");

    // The whole party again: the hero acts, with his darkvision.
    game.walk_alone("party").expect("the party walks");
    frames(&mut game, 5);
    assert!(field(&game, "senses").contains(":darkvision"), "the hero's darkvision again: {}", field(&game, "senses"));
}
