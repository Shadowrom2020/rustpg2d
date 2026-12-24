//! What the whole playthrough of the example found (`Documentation/dev/complete-test-game.md`), in test rooms and in the
//! village: a right-click's order dropped when a fight starts, someone to talk to behind a market stall seen and
//! clicked, a small animal clicked beside and under party members, toasts waiting for a window to close, a
//! feat's spells cast outside fights, the calendar in another language at once. Of the second round: the harmless answer
//! chosen first and the saves counted, a loot window shut by a map change, a fight's short effects ending with it, a
//! contagion named on the sheet and given to a member, a shop titled with its trader, recipes told apart, a refused use
//! said, the nearest body opened, a sleeper clicked in the bed, the party placed beside others, the same seed the same
//! fight, and the example's own contagion caught and healed.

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

/// The party member `name` (already in the room) joins the hero.
fn join(game: &mut Game, name: &str) {
    game.console_command(&format!("follow(\"{name}\")"));
    frames(game, 3);
    assert!(whole(game, "companions", "]").contains(&format!("{name}:")), "{name} follows: {}", game.status());
}

#[test]
fn a_question_that_loses_something_starts_on_its_harmless_answer() {
    if !crate::common::start("playthrough_finds::a_question_that_loses_something_starts_on_its_harmless_answer", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-menu");
    let mut game = room(&tmp, &[], "");
    let saves = tmp.join("proj/saves");
    for k in 0..9 {
        game.save_game(&format!("s{k}")).expect("saved");
    }
    let before: Vec<Vec<u8>> = (0..9).map(|k| std::fs::read(saves.join(format!("s{k}.ron"))).unwrap()).collect();
    game.world.set_var("later", 1);
    let press2 = |g: &mut Game, key: KeyCode| {
        press(g, key);
        frames(g, 2);
    };
    // Pause › Save game: the ten saves (nine and the one started from), without the row of a new one.
    press2(&mut game, KeyCode::Escape);
    press2(&mut game, KeyCode::Down);
    press2(&mut game, KeyCode::Down);
    press2(&mut game, KeyCode::E);
    assert_eq!((field(&game, "menu").as_str(), game.menu_counted().as_str()), ("save", "1-6 of 10"));
    // E twice on a save: asked, then not overwritten.
    press2(&mut game, KeyCode::Down);
    press2(&mut game, KeyCode::E);
    assert!(field(&game, "menu").starts_with("confirmoverwrite"), "{}", field(&game, "menu"));
    press2(&mut game, KeyCode::E);
    assert_eq!(field(&game, "menu"), "save");
    // Del and E: not deleted; the list scrolled to its end counts to the last save.
    press2(&mut game, KeyCode::Up);
    press2(&mut game, KeyCode::Up);
    assert_eq!(game.menu_counted(), "4-10 of 10");
    press2(&mut game, KeyCode::Escape);
    press2(&mut game, KeyCode::Down);
    press2(&mut game, KeyCode::E);
    assert_eq!(field(&game, "menu"), "load");
    press2(&mut game, KeyCode::Delete);
    assert!(field(&game, "menu").starts_with("confirmdelete"), "{}", field(&game, "menu"));
    press2(&mut game, KeyCode::E);
    assert_eq!(field(&game, "menu"), "load");
    for (k, old) in before.iter().enumerate() {
        assert!(std::fs::read(saves.join(format!("s{k}.ron"))).ok().as_ref() == Some(old), "save {k} is as it was");
    }
    // Quit to the main menu: E goes back to the game's menu.
    press2(&mut game, KeyCode::Escape);
    press2(&mut game, KeyCode::Up);
    press2(&mut game, KeyCode::Up);
    press2(&mut game, KeyCode::Up);
    press2(&mut game, KeyCode::Up);
    println!("{}", field(&game, "menu"));
    press2(&mut game, KeyCode::E);
    assert_eq!(field(&game, "menu"), "confirmquit");
    press2(&mut game, KeyCode::E);
    assert_eq!(field(&game, "map"), "findroom", "still in the game: {}", field(&game, "menu"));
    assert_ne!(field(&game, "menu"), "title");
}

#[test]
fn a_body_is_opened_by_word_and_its_window_shuts_with_the_map() {
    if !crate::common::start("playthrough_finds::a_body_is_opened_by_word_and_its_window_shuts_with_the_map", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-loot");
    let mut game = room(&tmp, &[("Mina", "guard_f", 12, 6), ("Tom", "guard_f", 6, 9)], "");
    assert!(game.loot_nearest_body("").unwrap_err().contains("no body"), "nobody lies here yet");
    for name in ["Mina", "Tom"] {
        game.console_command(&format!("give_item_to(\"{name}\", \"potion\", 1)"));
        frames(&mut game, 2);
    }
    let guard = |g: &Game, name: &str| g.named_entity_tile(name).is_some();
    assert!(guard(&game, "Mina") && guard(&game, "Tom"));
    for name in ["Mina", "Tom"] {
        game.console_command(&format!("heal_character(\"{name}\", -500)"));
    }
    frames(&mut game, 90);
    assert!(game.loot_nearest_body("letter").unwrap_err().contains("letter"));
    let said = game.loot_nearest_body("").unwrap_or_else(|why| panic!("{why}: {}", field(&game, "corpses")));
    assert!(said.ends_with("at 6,9"), "the nearer one: {said}");
    assert!(until(&mut game, 400, |g| g.loot_slot_named("coin").is_ok() || !g.loot_slot_named("coin").unwrap_err().contains("no loot window")), "walked there and opened: {}", field(&game, "corpses"));
    assert!(game.loot_nearest_body("").unwrap_err().starts_with("refused"), "a window is open");
    game.console_command("teleport(\"house\", \"entrance\")");
    assert!(until(&mut game, 400, |g| field(g, "map") == "house" && !g.fading()), "{}", game.status());
    assert!(game.loot_slot_named("potion").unwrap_err().contains("no loot window"), "nothing of the other map's is open");
}

#[test]
fn a_fights_short_effects_end_with_it() {
    if !crate::common::start("playthrough_finds::a_fights_short_effects_end_with_it", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-shield");
    let mut game = room(&tmp, &[("Rat", "giant-rat", 8, 9)], "");
    game.turn_command("start");
    assert!(until(&mut game, 200, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.console_command("apply_condition(\"player\", \"blinded\", 5); apply_condition(\"player\", \"poisoned\", 600)");
    assert!(until(&mut game, 60, |g| g.sheet_conditions().len() == 2), "{:?}", game.sheet_conditions());
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 600, |g| field(g, "combat") == "off"), "over: {}", game.status());
    let left = game.sheet_conditions();
    assert!(left.len() == 1 && left[0].contains("Poisoned"), "what held for a round is over, the poison isn't: {left:?}");
}

#[test]
fn a_contagion_is_named_on_the_sheet_and_a_member_catches_one() {
    if !crate::common::start("playthrough_finds::a_contagion_is_named_on_the_sheet_and_a_member_catches_one", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-sick");
    let mut game = room(&tmp, &[("Mina", "guard_f", 5, 6)], "");
    join(&mut game, "Mina");
    game.console_command("infect Mina rat_bite_fever");
    assert_eq!(game.console_lines().last().map(String::as_str), Some("Mina has rat_bite_fever"));
    game.console_command("infect Bob rat_bite_fever");
    assert_eq!(game.console_lines().last().map(String::as_str), Some("no party member 'Bob' here"));
    frames(&mut game, 3);
    assert_eq!(field(&game, "diseases"), "-", "the hero is well");
    assert!(field(&game, "memberdiseases").contains("Mina[rat_bite_fever:sick"), "{}", field(&game, "memberdiseases"));
    assert!(game.sheet_conditions().is_empty(), "{:?}", game.sheet_conditions());
    game.console_command("infect player rat_bite_fever");
    assert!(until(&mut game, 60, |g| field(g, "diseases").contains("rat_bite_fever:sick")), "{}", field(&game, "diseases"));
    assert_eq!(game.sheet_conditions(), ["Contagion: Rat-Bite Fever"]);
}

#[test]
fn shops_and_recipes_say_what_they_are() {
    if !crate::common::start("playthrough_finds::shops_and_recipes_say_what_they_are", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-shop");
    let mut game = room(&tmp, &[("beth", "farmer_f", 5, 6), ("", "farmer_f", 7, 6), ("farmer_3", "farmer_f", 9, 6)], "");
    let uids: Vec<u32> = ["beth", "", "farmer_3"].iter().map(|n| rustpg_engine::map::io::load(&tmp.join("proj/maps/findroom.map")).unwrap().entities.iter().find(|e| e.name == *n).unwrap().uid).collect();
    let titles: Vec<String> = uids.iter().map(|u| game.shop_title(*u)).collect();
    assert_eq!(titles, ["Beth", "Farmer (female)", "Farmer (female)"], "the trader's own name, else the definition's");
    game.console_command("open_crafting(\"anvil\")");
    assert!(until(&mut game, 60, |g| !g.crafting_rows().is_empty()), "{}", field(&game, "crafting"));
    let rows = game.crafting_rows();
    let mut once = rows.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), rows.len(), "no two rows alike: {rows:?}");
    assert!(rows.iter().filter(|r| r.contains(" from ")).count() >= 2, "forged and reworked: {rows:?}");
}

#[test]
fn a_refused_use_is_said() {
    if !crate::common::start("playthrough_finds::a_refused_use_is_said", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-use");
    let mut game = room(&tmp, &[], "");
    game.console_command("give_item(\"potion\", 2); give_item(\"furn_chair\", 1)");
    frames(&mut game, 3);
    // (No home of the hero's: nowhere to put a chair.)
    let chair = game.item_command("use", "furn_chair");
    assert!(chair.starts_with("refused: "), "{chair}");
    assert_eq!(game.world.item_count("furn_chair"), 1);
    game.world.player_hp = Some(1);
    assert_eq!(game.item_command("use", "potion"), "used");
    assert_eq!(game.world.item_count("potion"), 1);
}

#[test]
fn a_sleeper_is_clicked_in_the_bed() {
    if !crate::common::start("playthrough_finds::a_sleeper_is_clicked_in_the_bed", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-bed");
    let root = tmp.join("proj");
    example_copy(&root);
    let project = Project::load(&root).expect("the example loads");
    let mut game = Game::new(project, StartOptions { title: false, map: Some("home_mira".into()), spawn: Some("entrance".into()), dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "home_mira" && !g.fading()), "{}", game.status());
    frames(&mut game, 30);
    let at = game.talkto_point("pip_sick").expect("Pip");
    // His body, which lies across the screen: at its middle and towards head and feet.
    for d in [(0.0, 0.0), (12.0, -6.0), (-12.0, 6.0)] {
        let p = at + Vec2::new(d.0, d.1);
        click(&mut game, p, None);
        assert_eq!(game.talkto_misses("pip_sick", p), None, "at {p}");
    }
    click(&mut game, at, Some(MouseButton::Right));
    assert!(until(&mut game, 400, |g| field(g, "dialog") == "true"), "talked to: {} {}", game.order_debug(), game.status());
    assert!(!game.status().contains("Sleep for"), "no question of the bed's: {}", game.status());
}

#[test]
fn the_party_arrives_beside_whoever_stands_there() {
    if !crate::common::start("playthrough_finds::the_party_arrives_beside_whoever_stands_there", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-arrive");
    let mut game = room(&tmp, &[("Mina", "guard_f", 4, 6), ("Tom", "guard_f", 5, 6), ("Pia", "guard_f", 6, 6)], "");
    for name in ["Mina", "Tom", "Pia"] {
        join(&mut game, name);
    }
    // The mill (Biscuit) and Mira's home (Mira, Pip): small rooms with someone in them.
    for (map, spawn, hour) in [("mill", "entrance", 10.0), ("home_mira", "entrance", 12.0), ("home_mira", "entrance", 22.0)] {
        game.world.hour = hour;
        game.console_command(&format!("teleport(\"{map}\", \"{spawn}\")"));
        assert!(until(&mut game, 400, |g| field(g, "map") == map && !g.fading()), "{}", game.status());
        game.console_command("set_active(\"biscuit\", true)");
        let at: Vec<(&str, Vec2)> = ["Mina", "Tom", "Pia", "biscuit", "mira", "pip_sick", "jorun"].into_iter().filter_map(|n| Some((n, game.named_entity_feet(n)?))).collect();
        assert!(map == "mill" || at.len() > 3, "someone is there already: {at:?}");
        for (k, a) in at.iter().enumerate() {
            for b in at.iter().skip(k + 1) {
                assert!(a.1.distance(b.1) > 0.6, "{map} at {hour}: {a:?} on {b:?}");
            }
        }
    }
}

#[test]
fn the_same_seed_is_the_same_fight() {
    if !crate::common::start("playthrough_finds::the_same_seed_is_the_same_fight", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let fought = |name: &str| {
        let sub = Scratch::new(name);
        let mut game = room(&sub, &[("Mina", "guard_f", 4, 7), ("Rat", "giant-rat", 12, 5), ("Rat2", "giant-rat", 13, 8), ("Rat3", "giant-rat", 12, 9)], "");
        join(&mut game, "Mina");
        rustpg_engine::srd::dice::seed(11);
        rustpg_engine::gfx::rand::srand(11);
        for line in ["ai player on", "ai Mina on", "fast", "start"] {
            game.turn_command(line);
        }
        assert!(until(&mut game, 400, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
        let mut log = String::new();
        for _ in 0..20000 {
            frames(&mut game, 1);
            if field(&game, "combat") == "off" {
                return (log, field(&game, "hp"), field(&game, "tile"));
            }
            log = game.turn_command("log 60");
        }
        panic!("it ends: {}", game.status())
    };
    let first = fought("finds-seed-a");
    for k in ["finds-seed-b", "finds-seed-c"] {
        assert_eq!(fought(k), first);
    }
}

/// Reads on until a question is asked (its options) or the talk is over (none).
fn talk(game: &mut Game) -> Vec<String> {
    for _ in 0..40 {
        frames(game, 90);
        let options = whole(game, "dialog_options", "]");
        if options.len() > 2 {
            return options.trim_matches(['[', ']']).split("\", \"").map(|o| o.trim_matches('"').to_string()).collect();
        }
        if field(game, "dialog") == "false" && field(game, "busy") == "false" {
            return Vec::new();
        }
        press(game, KeyCode::E);
    }
    panic!("the talk doesn't end: {}", game.status());
}

#[test]
fn the_mines_rat_gives_a_fever_and_brother_ansel_heals_it() {
    if !crate::common::start("playthrough_finds::the_mines_rat_gives_a_fever_and_brother_ansel_heals_it", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("finds-fever");
    let mut game = room(&tmp, &[("Rat", "diseased_rat", 5, 6)], "");
    // The mine's rat nest has one.
    let mine = rustpg_engine::map::io::load(&tmp.join("proj/maps/mine.map")).unwrap();
    let nest = mine.zones.iter().find(|z| z.name == "rat_nest").expect("the rat nest");
    assert!(format!("{:?}", nest.kind).contains("diseased_rat"), "{:?}", nest.kind);
    // Bitten until the save fails.
    game.world.hero_own.max_hp = 500;
    game.world.player_hp = Some(500);
    game.console_command("heal_character(\"Rat\", 1)");
    game.turn_command("start");
    game.turn_command("fast");
    assert!(until(&mut game, 200, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    for _ in 0..60 {
        if field(&game, "diseases") != "-" {
            break;
        }
        until(&mut game, 2000, |g| g.party_turn());
        game.turn_command("end");
        frames(&mut game, 5);
    }
    assert!(field(&game, "diseases").contains("rat_bite_fever:sick"), "{} {}", field(&game, "diseases"), game.turn_command("log 40"));
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 600, |g| field(g, "combat") == "off"), "over: {}", game.status());
    // To the chapel: his talk as ever, then he sees the fever.
    game.world.hour = 10.0;
    game.console_command("give_money(10000); teleport(\"chapel\", \"entrance\")");
    assert!(until(&mut game, 400, |g| field(g, "map") == "chapel" && !g.fading()), "{}", game.status());
    frames(&mut game, 30);
    let money = field(&game, "money").parse::<i64>().unwrap();
    let ansel = (0..8u32).any(|k| game.raise(&rustpg_engine::events::TriggerOn::Interact, rustpg_engine::runtime::EventOwner::Entity(0x5800_0000 + k)));
    assert!(ansel, "Brother Ansel is in the chapel");
    let mut options = talk(&mut game);
    assert_eq!(options.last().map(String::as_str), Some("Farewell."), "{options:?}");
    for _ in 1..options.len() {
        press(&mut game, KeyCode::Down);
        frames(&mut game, 2);
    }
    press(&mut game, KeyCode::E);
    options = talk(&mut game);
    assert_eq!(options, ["Please heal me (25 gold)", "Not now"], "{}", game.status());
    press(&mut game, KeyCode::E);
    assert!(talk(&mut game).is_empty());
    assert_eq!((field(&game, "diseases").as_str(), field(&game, "money").parse::<i64>().unwrap()), ("-", money - 2500));
}
