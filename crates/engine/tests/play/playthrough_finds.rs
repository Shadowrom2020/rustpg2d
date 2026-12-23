//! What the whole playthrough of the example found (`Documentation/dev/complete-test-game.md`), in test rooms and in the
//! village: a right-click's order dropped when a fight starts, someone to talk to behind a market stall seen and
//! clicked, a small animal clicked beside and under party members, toasts waiting for a window to close, a
//! feat's spells cast outside fights, the calendar in another language at once.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// Characters (and stalls) of the test room: name, definition, tile.
type Cast<'a> = &'a [(&'a str, &'a str, i32, i32)];

/// A test room `findroom` (20 x 14 tiles of grass) at noon with the hero at 3,6 and `cast`; `more` = more fields of the save.
fn room(tmp: &Scratch, cast: Cast, more: &str) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("findroom", 20, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 14.0 * 32.0), grass);
    for &(name, def, x, y) in cast {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, if def.starts_with("stall") { EntityKind::Prop } else { EntityKind::Character }, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        if def != "giant-rat" {
            e.behavior = Some(rustpg_engine::defs::Behavior::Static);
        }
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/findroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let text = format!("(version: 3, flags: [\"intro_seen\"], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"findroom\", player_pos: (112.0, 208.0), player_facing: Right, day: 1, hour: 12.0{more})");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.triggers.clear();
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "findroom" && !g.fading()), "the test room: {}", game.status());
    game
}

/// The pointer at screen point `pos`, with a click of `b`.
fn click(game: &mut Game, pos: Vec2, b: Option<MouseButton>) {
    let held: Vec<MouseButton> = b.into_iter().collect();
    inject_mouse(Some(MouseInject { pos, down: held.clone(), pressed: held, ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 5);
}

/// The field `key` of the status up to `end` (one with spaces in it).
fn whole(game: &Game, key: &str, end: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {key}=")).unwrap_or_else(|| panic!("no {key}= in {status}"));
    let rest = &status[at + key.len() + 2..];
    rest[..rest.find(end).map_or(rest.len(), |k| k + end.len())].to_string()
}

#[test]
fn a_right_clicks_order_is_dropped_when_a_fight_starts() {
    if !crate::common::start("playthrough_finds::a_right_clicks_order_is_dropped_when_a_fight_starts", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-order");
    let mut game = room(&tmp, &[("Mina", "guard_f", 12, 6), ("Rat", "giant-rat", 16, 9)], "");
    let at = game.tile_to_screen(12.0, 6.0);
    click(&mut game, at, Some(MouseButton::Right));
    assert_ne!(game.order_debug(), "none", "on the way to Mina: {}", game.status());
    let said = game.turn_command("start");
    assert!(until(&mut game, 200, |g| field(g, "combat") != "off"), "a fight ({said}): {}", game.status());
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 600, |g| field(g, "combat") == "off" && g.enemies_alive() == 0), "won: {}", game.status());
    let tile = field(&game, "tile");
    frames(&mut game, 200);
    assert_eq!((game.order_debug().as_str(), field(&game, "tile")), ("none", tile), "nobody walks to Mina by themselves: {}", game.status());
}

#[test]
fn someone_behind_a_stall_is_seen_and_clicked() {
    if !crate::common::start("playthrough_finds::someone_behind_a_stall_is_seen_and_clicked", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-stall");
    // (The green bread stall: its counter stands on row 9, its awning and back hide the rows behind it.)
    let mut game = room(&tmp, &[("", "stall_bread", 10, 9), ("Mina", "villager_f", 10, 7)], "");
    frames(&mut game, 60);
    let at = game.tile_to_screen(10.0, 7.0);
    click(&mut game, at, None);
    assert!(field(&game, "cover").contains("stall_bread"), "see-through over her: {}", field(&game, "cover"));
    assert_eq!(game.thing_under_pointer().map(|p| p.name).as_deref(), Some("Mina"), "{}", game.status());
    assert_eq!(game.talkto_misses("Mina", at), None);
    // The stall itself is still there for the pointer where nobody is behind it.
    let counter = game.tile_to_screen(10.0, 9.0);
    click(&mut game, counter, None);
    assert_eq!(game.thing_under_pointer().map(|p| p.def).as_deref(), Some("stall_bread"), "{}", field(&game, "marked"));
    click(&mut game, at, Some(MouseButton::Right));
    assert!(until(&mut game, 400, |g| g.order_debug() == "none"), "walked to her: {}", game.order_debug());
}

#[test]
fn a_small_animal_is_clicked_among_the_party() {
    if !crate::common::start("playthrough_finds::a_small_animal_is_clicked_among_the_party", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-cat");
    let mut game = room(&tmp, &[("Biscuit", "cat_ginger", 8, 6), ("Kit", "guard_f", 9, 6), ("Pip", "guard_f", 8, 7), ("Tom", "guard_f", 12, 9), ("Mouser", "cat_ginger", 12, 9)], "");
    frames(&mut game, 5);
    // (Kit and Pip a tile nearer the viewer, drawn over the cat's tile; Tom stands on the other cat's.)
    for name in ["Biscuit", "Kit", "Pip", "Mouser"] {
        let (x, y) = game.named_entity_tile(name).unwrap();
        let at = game.tile_to_screen(x, y);
        click(&mut game, at, None);
        assert_eq!(game.talkto_misses(name, at), None, "{name} at {x},{y}, {at}");
    }
    // Tom is clicked at his shoulders.
    let at = game.tile_to_screen(12.0, 9.0) - Vec2::new(0.0, 40.0);
    assert_eq!(game.talkto_misses("Tom", at), None);
    // What the autoplay's `talkto` says when a click can't reach someone.
    assert!(game.talkto_misses("Biscuit", at).unwrap().contains("Tom"));
    assert_eq!(game.talkto_misses("Biscuit", Vec2::new(-5.0, 10.0)).as_deref(), Some("is off the screen"));
}

#[test]
fn toasts_wait_until_a_window_is_closed() {
    if !crate::common::start("playthrough_finds::toasts_wait_until_a_window_is_closed", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-toasts");
    let mut game = room(&tmp, &[], "");
    frames(&mut game, 60);
    let toasts = |g: &Game| whole(g, "toasts", "]");
    assert!(until(&mut game, 200, |g| toasts(g) == "[]"), "quiet: {}", toasts(&game));
    press(&mut game, KeyCode::F5);
    assert!(toasts(&game).contains("Game saved@16"), "{}", toasts(&game));
    // The character window, the pause menu: the toast waits, however long they are open.
    for key in [KeyCode::C, KeyCode::Escape] {
        press(&mut game, key);
        frames(&mut game, 100);
        assert_eq!(toasts(&game), "[\"Game saved@held\"]");
        assert_eq!(game.menu_open(), key == KeyCode::Escape);
        // (The bar's autoplay words do nothing under the pause menu.)
        assert_eq!(game.bar_pick_entry("rest"), key != KeyCode::Escape);
        if key == KeyCode::C {
            press(&mut game, KeyCode::Escape);
        }
        press(&mut game, KeyCode::Escape);
        frames(&mut game, 2);
        assert!(toasts(&game).contains("Game saved@16"), "back: {}", toasts(&game));
    }
    assert!(until(&mut game, 200, |g| toasts(g) == "[]"), "and gone in its time: {}", toasts(&game));
}

#[test]
fn the_date_changes_with_the_language() {
    if !crate::common::start("playthrough_finds::the_date_changes_with_the_language", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-date");
    let mut game = room(&tmp, &[], "");
    frames(&mut game, 60);
    let date = |g: &Game| g.world.texts.get("calendar_text").cloned().unwrap_or_default();
    assert_eq!(date(&game), "Tideday, Spring 2");
    // Pause menu › Options › Gameplay: the language's row, until it is German.
    press(&mut game, KeyCode::Escape);
    for _ in 0..4 {
        press(&mut game, KeyCode::Down);
    }
    press(&mut game, KeyCode::E);
    let tab = game.window_tab_pos("gameplay").expect("the options' tabs");
    click(&mut game, tab, Some(MouseButton::Left));
    for _ in 0..12 {
        if field(&game, "lang") == "de" {
            break;
        }
        let next = game.option_click_pos(5, "next").expect("the options are open");
        click(&mut game, next, Some(MouseButton::Left));
    }
    assert_eq!((field(&game, "lang").as_str(), game.menu_open()), ("de", true), "{}", game.status());
    assert_eq!(date(&game), "Gezeitentag, Frühling 2", "at once, the menu still open");
}

/// A fighter with the origin feat Magic Initiate (Light, Sacred Flame, Cure Wounds) casts its spells outside fights: from
/// the bar, from *Spells*, the level 1 spell once a long rest; Sacred Flame needs someone to throw it at.
#[test]
fn a_feats_spells_are_cast_outside_fights() {
    if !crate::common::start("playthrough_finds::a_feats_spells_are_cast_outside_fights", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-feat");
    let hero = ", player_hp: Some(3), player_race: \"human\", abilities: (15, 13, 14, 10, 13, 10), class: Some((class: \"fighter\", picks: {\"fighter-fighting-style\": [\"feat:archery\"]})), feats: [(id: \"magic-initiate\", picks: [\"list:cleric\", \"casting:wis\", \"spell:light\", \"spell:sacred-flame\", \"spell:cure-wounds\"])]";
    let mut game = room(&tmp, &[], hero);
    frames(&mut game, 5);
    assert!(game.bar_pick_entry("class"), "{}", game.status());
    let status = game.status();
    let list = status.split(":open=class[").nth(1).and_then(|l| l.split(']').next()).unwrap_or_default().to_string();
    assert!(list.contains("Light") && list.contains("Cure Wounds"), "{list}");
    for row in list.split('|').filter(|r| r.contains("Light") || r.contains("Cure Wounds")) {
        assert!(!row.contains('!'), "can be cast: {row}");
    }
    assert!(list.split('|').any(|r| r.contains("Sacred Flame") && r.contains("No enemy in sight")), "{list}");
    press(&mut game, KeyCode::Escape);
    // Cure Wounds by its id, on the hero alone: healed, its use spent; no second one before a long rest.
    let hp = |g: &Game| g.world.player_hp.unwrap_or(0);
    assert_eq!(hp(&game), 3);
    game.cast_spell("cure-wounds");
    frames(&mut game, 60);
    let healed = hp(&game);
    assert!(healed > 3, "healed: {}", game.status());
    game.world.player_hp = Some(1);
    game.cast_spell("cure-wounds");
    frames(&mut game, 60);
    assert_eq!(hp(&game), 1, "the use is spent: {}", game.status());
    game.cast_spell("light");
    frames(&mut game, 60);
    assert!(field(&game, "light").starts_with("true"), "a light: {}", field(&game, "light"));
}
