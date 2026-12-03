//! Corpses (`runtime/corpses.rs`): a defeated character stays where it fell holding its loot; the
//! pointer frames it while it holds something, a right-click opens its loot window, a *Looted*
//! trigger fires when the window closes with things taken; `corpses()` and `loot_left()` answer;
//! a save keeps the corpse, its contents and its time; by the clock it goes (what it holds to the
//! ground), and that loot a day later, a quest item excepted. On a scratch copy of the example with
//! a test room: the hero, two characters in the two-bone test model (a `die` clip of one second)
//! with loot of their own, and one in the same model mapped without the clip that has nothing.

use std::path::Path;

use rustpg2d_engine::defs::{ClipMap, LootEntry, ModelDef};
use rustpg2d_engine::entity::{EntityInstance, EntityKind};
use rustpg2d_engine::events::{Action, Trigger, TriggerOn};
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::inventory::ItemStack;
use rustpg2d_engine::map::Map;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// Feet of a character on tile (x, y), in world pixels.
fn feet(x: i32, y: i32) -> (f32, f32) {
    (x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0)
}

/// The screen point just above the feet of what lies on tile (x, y) (`tile_to_screen` gives a
/// tile's middle).
fn over(game: &Game, x: i32, y: i32) -> Vec2 {
    game.tile_to_screen(x as f32, y as f32 + 0.45) - vec2(0.0, 6.0)
}

/// What the pointer marks over tile (x, y) (`marked=`).
fn marked_over(game: &mut Game, x: i32, y: i32) -> String {
    inject_mouse(Some(MouseInject { pos: over(game, x, y), ..Default::default() }));
    frames(game, 2);
    let m = field(game, "marked");
    inject_mouse(None);
    m
}

/// A field whose value holds spaces, up to its closing `}` (`vars={"a": 1, "b": 2}`).
fn braced(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}={{")).unwrap_or_else(|| panic!("no {name}= in the status"));
    let rest = &status[at + name.len() + 2..];
    rest[..rest.find('}').map_or(rest.len(), |k| k + 1)].to_string()
}

/// The one corpse of `name` in `corpses=` (`NAME#UID@X,Y:ITEMS:MIN[:open]`), split at its colons.
fn corpse(game: &Game, name: &str) -> Option<Vec<String>> {
    let all = field(game, "corpses");
    let one = &all[all.find(&format!("{name}#"))?..];
    // (The tile holds a comma too: the entry ends at the first comma after it.)
    let tile_end = one.find(':')?;
    let one = &one[..one[tile_end..].find(',').map_or(one.len(), |k| tile_end + k)];
    Some(one.split(':').map(str::to_string).collect())
}

#[test]
fn a_corpse_holds_the_loot_until_its_time_is_up_and_the_quest_item_stays() {
    if !crate::common::start("corpses::a_corpse_holds_the_loot_until_its_time_is_up_and_the_quest_item_stays", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("corpses");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model_two_bones.glb"), root.join("models/faller.glb")).unwrap();
    // The room: Rob beside the hero, Ida further on, Stiff (no die clip, nothing on it) beyond.
    let mut m = Map::new("corpsetest", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x, y) in [("victim", "Rob", 5, 6), ("victim_quest", "Ida", 8, 6), ("stiff", "Stiff", 11, 6)] {
        let (fx, fy) = feet(x, y);
        let mut e = EntityInstance::new(m.alloc_uid(), EntityKind::Character, def, fx, fy);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg2d_engine::map::io::save(&m, &root.join("maps/corpsetest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = feet(4, 6);
    let text = format!("(flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"corpsetest\", player_pos: ({hx:.1}, {:.1}), player_facing: Right, hour: 12.0)", hy - 15.0);
    std::fs::write(root.join("saves/start.ron"), text).unwrap();

    let mut project = Project::load(&root).expect("the example loads");
    // (The clock moves only when the test says: minutes and hours left are exact.)
    project.config.day_minutes = 0.0;
    assert_eq!((project.config.corpse_minutes, project.config.ground_loot_hours), (90, 24), "the defaults");
    let bend = |anim: &str| ClipMap { anim: anim.into(), clip: "bend".into(), fps: 10.0, hit: None };
    project.db.models.push(ModelDef { clips: vec![bend("walk"), bend("idle"), bend("die")], ..ModelDef::new("faller", "models/faller.glb") });
    project.db.models.push(ModelDef { clips: vec![bend("walk"), bend("idle")], ..ModelDef::new("stiff", "models/faller.glb") });
    // Characters made from the example's guard (its stat block), friendly and standing still,
    // carrying only what the test gives them.
    let guard = project.db.character("guard").expect("the example's guard").clone();
    let mut victim = guard.clone();
    (victim.id, victim.name, victim.hostile, victim.faction) = ("victim".into(), "Victim".into(), false, String::new());
    victim.appearance.model = "faller".into();
    victim.behavior = rustpg2d_engine::defs::Behavior::Static;
    victim.equipment = Default::default();
    victim.inventory = vec![ItemStack::new("arrows", 3)];
    victim.loot = vec![LootEntry::new("potion", 100.0, 2, 2)];
    victim.triggers = vec![Trigger { actions: vec![Action::SetFlag { name: "looted".into(), value: true }], ..Trigger::new(TriggerOn::Looted) }];
    let mut quest = victim.clone();
    (quest.id, quest.inventory, quest.triggers) = ("victim_quest".into(), Vec::new(), Vec::new());
    quest.loot = vec![LootEntry::new("potion", 100.0, 1, 1), LootEntry::new("letter", 100.0, 1, 1)];
    let mut stiff = victim.clone();
    (stiff.id, stiff.inventory, stiff.loot, stiff.triggers) = ("stiff".into(), Vec::new(), Vec::new(), Vec::new());
    stiff.appearance.model = "stiff".into();
    project.db.characters.extend([victim, quest, stiff]);
    project.db.items.iter_mut().find(|i| i.id == "letter").expect("the example's letter").quest = true;
    project.db.reindex();
    let start = StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    assert!(until(&mut game, 600, |g| !g.fading() && field(g, "map") == "corpsetest"), "the room is entered");
    frames(&mut game, 10);
    assert_eq!(field(&game, "corpses"), "-");
    assert_eq!(field(&game, "ground_loot"), "-");

    // Defeated: each stays where it fell, holding its loot (rolled once) and what it carried.
    for name in ["Rob", "Ida", "Stiff"] {
        game.console_command(&format!("heal_character(\"{name}\", -100)"));
    }
    frames(&mut game, 90);
    let rob = corpse(&game, "Rob").unwrap_or_else(|| panic!("Rob's corpse: {}", field(&game, "corpses")));
    assert_eq!((rob[0].split('@').nth(1), rob[1].as_str(), rob[2].as_str()), (Some("5,6"), "5", "90"), "Rob's corpse holds 2 potions and 3 arrows, for 90 minutes: {rob:?}");
    assert_eq!(corpse(&game, "Ida").map(|c| c[1].clone()).as_deref(), Some("2"));
    assert_eq!(corpse(&game, "Stiff").map(|c| c[1].clone()).as_deref(), Some("0"), "Stiff had nothing");
    assert_eq!(field(&game, "ground_loot"), "-", "nothing on the ground");
    let bodies = field(&game, "bodies");
    assert!(bodies.contains("Rob:body") && bodies.contains("Ida:body") && bodies.contains("Stiff:laid"), "lying, Stiff on its side: {bodies}");
    assert!(!game.status().contains("\"Rob:"), "Rob is no character any more");

    // The pointer frames a corpse that holds something, not an empty one.
    let rob_uid: u32 = rob[0].split('#').nth(1).and_then(|s| s.split('@').next()).unwrap().parse().unwrap();
    assert!(rob_uid >= rustpg2d_engine::state::CORPSE_UID_BASE);
    assert_eq!(marked_over(&mut game, 5, 6), format!("Rob#{rob_uid}@5,6"));
    assert_eq!(marked_over(&mut game, 11, 6), "tile@11,6", "Stiff's corpse holds nothing");
    // The scripts see them.
    game.console_command("set_var(\"corpses_here\", corpses().len()); set_var(\"rob_left\", loot_left(corpses()[0])); set_var(\"nothing\", loot_left(12345))");
    frames(&mut game, 2);
    let vars = braced(&game, "vars");
    assert!(vars.contains("\"corpses_here\": 3") && vars.contains("\"rob_left\": 5") && vars.contains("\"nothing\": -1"), "vars={vars}");

    // A right-click opens Rob's loot window; one stack taken, the window closed: *Looted* fires.
    let at = over(&game, 5, 6);
    inject_mouse(Some(MouseInject { pos: at, pressed: vec![MouseButton::Right], down: vec![MouseButton::Right], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos: at, released: vec![MouseButton::Right], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    assert!(until(&mut game, 120, |g| corpse(g, "Rob").is_some_and(|c| c.last().map(String::as_str) == Some("open"))), "the window opens: {}", field(&game, "corpses"));
    let slot = game.slot_screen_pos("chest", 0).expect("the corpse's first slot");
    inject_mouse(Some(MouseInject { pos: slot, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos: slot, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    frames(&mut game, 2);
    assert_eq!(corpse(&game, "Rob").map(|c| c[1].clone()).as_deref(), Some("3"), "the potions taken: {}", field(&game, "corpses"));
    assert!(!braced(&game, "flags").contains("\"looted\""), "not yet: the window is open");
    inject(&[], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    assert!(until(&mut game, 60, |g| braced(g, "flags").contains("\"looted\"")), "Looted fired: flags={} corpses={}", braced(&game, "flags"), field(&game, "corpses"));
    assert!(braced(&game, "inv").contains("\"potion\": 2"), "the potions in the bag: {}", braced(&game, "inv"));

    // Half an hour later, saved; loaded: the corpses, their contents and their time are back.
    game.advance_time(0.5);
    frames(&mut game, 2);
    let before = field(&game, "corpses");
    assert!(corpse(&game, "Rob").is_some_and(|c| c[1] == "3" && c[2] == "60"), "{before}");
    game.save_game("mid").expect("saved");
    game.finish_writes();
    game.load_game("mid").expect("loads");
    assert!(until(&mut game, 600, |g| !g.fading() && field(g, "map") == "corpsetest"), "the save is back");
    frames(&mut game, 5);
    assert_eq!(field(&game, "corpses"), before, "the same corpses after loading");
    let bodies = field(&game, "bodies");
    assert!(bodies.contains("Rob:body") && bodies.contains("Stiff:laid"), "lying already: {bodies}");
    assert_eq!(marked_over(&mut game, 5, 6), format!("Rob#{rob_uid}@5,6"), "framed after loading");

    // Two hours on: the corpses went, what they held lies on the ground where they lay.
    game.advance_time(2.0);
    frames(&mut game, 2);
    assert_eq!(field(&game, "corpses"), "-");
    let ground = field(&game, "ground_loot");
    for want in ["arrowsx3@5,6:", "potionx1@", "letterx1@"] {
        assert!(ground.contains(want), "{want} on the ground: {ground}");
    }
    assert!(ground.contains("letterx1@") && ground.contains(":stays"), "the letter is a quest item: {ground}");
    assert!(ground.contains("arrowsx3@5,6:23.0"), "the loot lasts a day from when the corpse went (1.5 hours after it fell): {ground}");
    assert!(!field(&game, "bodies").contains("Rob"), "the body went too");

    // A day later: only the quest item is left.
    game.advance_time(24.0);
    frames(&mut game, 2);
    let ground = field(&game, "ground_loot");
    assert!(ground.starts_with("letterx1@") && ground.ends_with(":stays") && ground.matches('@').count() == 1, "ground_loot={ground}");
}
