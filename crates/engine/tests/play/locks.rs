//! The lock menu (0.42): using a locked chest asks what to try instead of trying everything by
//! itself. On a scratch copy of the example, in a test room with the example's *Locked Chest*
//! (pick DC 12, force DC 12) given the bronze key as its key: the menu offers only what can work
//! (`lock_menu=`), Esc, a right-click and *Leave it* close it with the chest still locked, and the
//! key, picking, Knock and forcing each open it (the chest then goes on to its open state);
//! a failed try leaves nothing to try, and the popup says why (`lock_note=`). Pointing at the
//! chest outlines it as locked, after it opened as usable (`outline=`).

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{example_copy, field, frames, until, Scratch};

/// A key pressed for a frame, then a few frames without it.
fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 3);
}

/// A click of `button` at screen point `pos`, then the pointer resting there.
fn click(game: &mut Game, pos: Vec2, button: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![button], down: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// The lock menu's row `which` clicked.
fn choose(game: &mut Game, which: &str) {
    let pos = game.lock_choice_pos(which).unwrap_or_else(|| panic!("no row {which} in {}", field(game, "lock_menu")));
    click(game, pos, MouseButton::Left);
}

/// The popup's text (`lock_note="…"`, which has spaces).
fn note(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" lock_note=\"").expect("lock_note= in the status") + " lock_note=\"".len();
    status[at..].split('"').next().unwrap_or_default().to_string()
}

/// The test room (12 x 10 tiles of grass) with the locked chest at 5,6 and the hero at 4,6
/// facing it (the save `start`).
fn room(tmp: &Scratch) -> (Game, u32) {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("lockroom", 12, 10);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (12.0 * 32.0, 10.0 * 32.0), grass);
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "locked_chest", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0));
    rustpg_engine::map::io::save(&m, &root.join("maps/lockroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let text = "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"lockroom\", player_pos: (144.0, 208.0), player_facing: Right, day: 1, hour: 12.0)";
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let chest = project.db.props.iter_mut().find(|p| p.id == "locked_chest").expect("the example's locked chest");
    let lock = chest.lock.as_mut().expect("its lock");
    lock.key = "bronze_key".into();
    assert_eq!((lock.pick_dc, chest.object.as_ref().map(|o| o.force_dc)), (12, Some(12)), "the chest's DCs");
    let game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    (game, uid)
}

/// The start again (the chest locked), the hero with `abilities`, `items` and no class.
fn again(game: &mut Game, abilities: [i32; 6], items: &[&str]) {
    inject_mouse(None);
    game.load_game("start").expect("the save loads");
    assert!(until(game, 300, |g| field(g, "map") == "lockroom" && field(g, "tile") == "(4,6)" && !g.fading()), "the test room: {}", game.status());
    frames(game, 10);
    game.world.abilities = Abilities(abilities);
    for item in items {
        game.world.give_item(item, 1);
    }
    frames(game, 2);
    assert_eq!(field(game, "props"), "[]", "the chest is closed");
}

#[test]
fn the_lock_menu_offers_what_works_and_waits_for_the_choice() {
    if !crate::common::start("locks::the_lock_menu_offers_what_works_and_waits_for_the_choice", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("locks_menu");
    let (mut game, uid) = room(&tmp);
    let opened = "[\"locked_chest:open@5,6\"]";

    // Pointing at it: the locked outline and its popup.
    again(&mut game, [10; 6], &[]);
    inject_mouse(Some(MouseInject { pos: game.tile_to_screen(5.0, 6.0), ..Default::default() }));
    frames(&mut game, 3);
    assert_eq!(field(&game, "outline"), "locked", "the pointer on the locked chest: {}", field(&game, "marked"));

    // Nothing but forcing: E opens the menu, which waits; Esc leaves it.
    inject_mouse(None);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:force:12,leave>force:12"));
    assert_eq!(field(&game, "outline"), "locked", "outlined while its menu asks");
    frames(&mut game, 20);
    assert_eq!(field(&game, "props"), "[]", "nothing tried before a choice");
    press(&mut game, "escape");
    assert_eq!(field(&game, "lock_menu"), "-", "Esc leaves it");
    assert_eq!(field(&game, "menu"), "-", "and opens no pause menu");
    assert_eq!(field(&game, "props"), "[]");
    // A right-click leaves it too.
    press(&mut game, "e");
    assert_ne!(field(&game, "lock_menu"), "-");
    let p = game.tile_to_screen(9.0, 2.0);
    click(&mut game, p, MouseButton::Right);
    assert_eq!(field(&game, "lock_menu"), "-", "a right-click leaves it");
    assert_eq!(field(&game, "tile"), "(4,6)", "without walking");
    // Down, then Enter on *Leave it*.
    press(&mut game, "e");
    press(&mut game, "down");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:force:12,leave>leave"));
    press(&mut game, "enter");
    assert_eq!(field(&game, "lock_menu"), "-");
    assert_eq!(field(&game, "props"), "[]", "left locked");

    // The key, the tools and a Strength of 30: all three, the key first; the key opens it.
    again(&mut game, [30, 10, 10, 10, 10, 10], &["bronze_key", "thieves-tools"]);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:key,pick:12,force:12,leave>key"));
    choose(&mut game, "key");
    assert!(until(&mut game, 30, |g| field(g, "props") == opened), "the key opens it: {}", field(&game, "props"));
    assert_eq!(field(&game, "lock_menu"), "-");
    inject_mouse(Some(MouseInject { pos: game.tile_to_screen(5.0, 6.0), ..Default::default() }));
    frames(&mut game, 3);
    assert_ne!(field(&game, "outline"), "locked", "open, it is no longer outlined as locked");

    // Picking with a Dexterity of 30 (a DC 12 can't fail).
    again(&mut game, [10, 30, 10, 10, 10, 10], &["thieves-tools"]);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:pick:12,force:12,leave>pick:12"));
    choose(&mut game, "pick");
    assert!(until(&mut game, 30, |g| field(g, "props") == opened), "picked: {}", field(&game, "props"));

    // Forcing with a Strength of 30.
    again(&mut game, [30, 10, 10, 10, 10, 10], &[]);
    press(&mut game, "e");
    press(&mut game, "enter");
    assert!(until(&mut game, 30, |g| field(g, "props") == opened), "forced: {}", field(&game, "props"));

    // Knock, prepared by a wizard of level 5: its level 2 slot spent.
    again(&mut game, [1, 10, 10, 20, 10, 10], &["component-pouch"]);
    game.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 5;
    game.world.hero.slots_spent = [0; 9];
    game.world.spells = ["knock".to_string()].into();
    game.world.hero.prepared = ["knock".to_string()].into();
    frames(&mut game, 2);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:knock,force:12,leave>knock"));
    choose(&mut game, "knock");
    assert!(until(&mut game, 60, |g| field(g, "props") == opened), "Knock opens it: {} {}", field(&game, "props"), field(&game, "toasts"));
    assert_eq!(game.world.hero.slots_spent[1], 1, "a level 2 slot spent");

    // A failed force (Strength 1) jams it: nothing left to try, the popup says why.
    again(&mut game, [1, 10, 10, 10, 10, 10], &[]);
    press(&mut game, "e");
    choose(&mut game, "force");
    assert_eq!(field(&game, "props"), "[]", "Strength 1 doesn't force it");
    assert_eq!(note(&game), "It won't budge.");
    frames(&mut game, 5);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), "-", "nothing to try: no menu");
    assert_eq!(note(&game), "The lock won't give. Try again later.");

    // A lock with words of its own: the reason still comes first, the lock's words under it.
    let own = "An iron-banded chest.";
    game.project.db.props.iter_mut().find(|p| p.id == "locked_chest").and_then(|p| p.lock.as_mut()).expect("its lock").locked_text = own.into();
    frames(&mut game, 2);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), "-", "still jammed: no menu");
    assert_eq!(note(&game), format!("The lock won't give. Try again later. / {own}"), "the reason first, then the lock's words");
    // With something else to try (the key), the menu opens and says both above its rows.
    game.world.give_item("bronze_key", 1);
    frames(&mut game, 2);
    press(&mut game, "e");
    assert_eq!(field(&game, "lock_menu"), format!("locked_chest#{uid}:key,leave>key"), "picking and forcing wait while jammed");
    assert_eq!(game.lock_menu_note(), vec!["The lock won't give. Try again later.".to_string(), own.to_string()], "the menu's note: the reason, then the lock's words");
    press(&mut game, "escape");
    // Not jammed and nothing to try: the lock's own words are the reason.
    again(&mut game, [10; 6], &[]);
    game.world.day += 1;
    game.project.db.props.iter_mut().find(|p| p.id == "locked_chest").and_then(|p| p.lock.as_mut()).unwrap().pick_dc = 0;
    if let Some(o) = game.project.db.props.iter_mut().find(|p| p.id == "locked_chest").and_then(|p| p.object.as_mut()) {
        o.force_dc = 0;
    }
    frames(&mut game, 2);
    press(&mut game, "e");
    assert_eq!(note(&game), own, "the lock's words alone, once");
    inject_mouse(None);
}
