//! The party's stores (0.48, `open_store`): a chest's window for a bag that lies on no map, and the three spells of the starter
//! library built on it (*Secret Chest*, *Demiplane*, *Instant Summons*), cast in a room of the test's own.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::{vec2, KeyCode, MouseButton};
use rustpg_engine::map::Map;
use rustpg_engine::runtime::{Arrival, Game};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};
use crate::spell_pieces::{my_turn, next_turn, room as fight_room};
use crate::testroom::{ask, click, click_with, list, open, press, put, run, FOE, FRIEND};

fn start(name: &str) -> bool {
    crate::common::start(&format!("stores::{name}"), 1280, 720, 1.0 / 20.0)
}

/// The hero, a wizard of level 20 who knows `spells`, at 6,6 with an empty bag but for a pouch; a friend at 7,6, a chest at 9,6.
fn room(tmp: &Scratch, spells: &[&str]) -> Game {
    let maps = tmp.join("proj/maps");
    let mut game = open(
        tmp,
        "storeroom",
        30,
        (6, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Friend", 7, 6);
            put(m, EntityKind::Prop, "chest", "Chest", 9, 6);
            // (Another map, where nothing happens.)
            let mut far = Map::new("farroom", 30, 12);
            far.ground = m.ground.clone();
            rustpg_engine::map::io::save(&far, &maps.join("farroom.map")).unwrap();
        },
        |_| {},
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    g.world.hero.level = 20;
    g.world.person.abilities = Abilities([20; 6]);
    g.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    g.world.hero.prepared = spells.iter().map(|s| s.to_string()).collect();
    for s in g.world.hero.inventory.slots.iter_mut() {
        *s = None;
    }
    run(g, r#"give_item("component-pouch", 1)"#, 5);
    game
}

fn cast(g: &mut Game, spell: &str) {
    g.world.hero.slots_spent = [0; 9];
    assert!(g.cast_spell(spell), "{spell}: {:?}", list(g, "toasts"));
    frames(g, 5);
}

fn count(g: &mut Game, item: &str) -> i64 {
    ask(g, &format!(r#"item_count("{item}")"#)).parse().unwrap()
}

fn has_window(g: &Game) -> bool {
    field(g, "loot") != "-"
}

fn close(g: &mut Game) {
    press(g, KeyCode::Escape);
    frames(g, 3);
    assert!(!has_window(g), "{}", field(g, "loot"));
}

/// The slot of the bag that holds `item`.
fn bag_slot(g: &Game, item: &str) -> usize {
    g.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == item)).unwrap_or_else(|| panic!("no {item} in the bag"))
}

/// A click on `item` in the bag: the stack goes into the store.
fn put_in(g: &mut Game, item: &str) {
    let at = g.slot_screen_pos("player", bag_slot(g, item)).expect("its slot");
    click(g, at);
    frames(g, 2);
}

/// What was said until nobody speaks or a choice stands open.
fn heard(g: &mut Game) -> String {
    let mut out = Vec::new();
    until(g, 20, |g| field(g, "dialog") == "true");
    for _ in 0..40 {
        if field(g, "dialog") != "true" || !list(g, "dialog_options").is_empty() {
            break;
        }
        let t = crate::testroom::text(g, "dialog_text");
        if out.last() != Some(&t) {
            out.push(t);
        }
        press(g, KeyCode::E);
        frames(g, 3);
    }
    out.join(" ")
}

/// Picks the answer that reads `what`.
fn pick(g: &mut Game, what: &str) {
    assert!(until(g, 100, |g| !list(g, "dialog_options").is_empty()), "a choice: {}", g.status());
    frames(g, 60);
    let options = list(g, "dialog_options");
    let k = options.iter().position(|o| o == what).unwrap_or_else(|| panic!("no {what} in {options:?}"));
    for _ in 0..k {
        press(g, KeyCode::Down);
    }
    press(g, KeyCode::E);
    frames(g, 6);
}

fn uses(g: &mut Game, item: &str) {
    let slot = bag_slot(g, item);
    press(g, KeyCode::C);
    frames(g, 3);
    let at = g.slot_screen_pos("player", slot).expect("its slot");
    click(g, at);
    click(g, at);
    frames(g, 5);
}

fn goes(g: &mut Game, map: &str, x: f32, y: f32) {
    g.transition(map, Arrival::Pos(vec2(x * 32.0, y * 32.0)));
    assert!(until(g, 400, |g| field(g, "map") == map && !g.fading()), "{}", g.status());
    frames(g, 5);
}

fn saved_and_loaded(g: &mut Game) {
    let map = field(g, "map");
    g.save_game("stores").expect("saved");
    g.finish_writes();
    g.load_game("stores").expect("loads");
    assert!(until(g, 400, |g| field(g, "map") == map && !g.fading()));
    frames(g, 10);
}

#[test]
fn a_store_keeps_its_things_over_saves_and_maps_and_refuses_what_is_too_much() {
    if !start("a_store_keeps_its_things_over_saves_and_maps_and_refuses_what_is_too_much") {
        return;
    }
    let tmp = Scratch::new("store_keeps");
    let mut game = room(&tmp, &[]);
    let g = &mut game;
    assert_eq!((ask(g, r#"has_store("wagon")"#).as_str(), list(g, "stores").len()), ("false", 0));
    run(g, r#"give_item("lantern", 1); give_item("apple", 5); give_item("torch", 2); open_store("wagon", "The wagon", 2)"#, 10);
    assert_eq!(field(g, "loot"), "player:[]");
    assert_eq!(ask(g, r#"has_store("wagon")"#), "true");
    // Two stacks go in, the third finds no slot and stays; a single one more of the same goes on its stack.
    put_in(g, "lantern");
    put_in(g, "apple");
    put_in(g, "torch");
    assert_eq!(field(g, "loot"), "player:[lanternx1,applex5]");
    assert_eq!((count(g, "torch"), count(g, "apple")), (2, 0));
    assert!(list(g, "toasts").iter().any(|t| t.contains("No room")), "{:?}", list(g, "toasts"));
    // One out by a right-click.
    let at = g.slot_screen_pos("chest", 1).unwrap();
    click_with(g, at, MouseButton::Right);
    assert_eq!(list(g, "stores"), ["wagon:2/2[lanternx1,applex4]"]);
    close(g);
    // Saved, loaded, on another map: the same store.
    saved_and_loaded(g);
    assert_eq!(list(g, "stores"), ["wagon:2/2[lanternx1,applex4]"]);
    goes(g, "farroom", 10.5, 6.5);
    run(g, r#"open_store("wagon", "The wagon", 2)"#, 10);
    assert_eq!(field(g, "loot"), "player:[lanternx1,applex4]");
    // T takes everything out.
    press(g, KeyCode::T);
    frames(g, 3);
    assert_eq!((list(g, "stores"), count(g, "lantern"), count(g, "apple")), (vec!["wagon:0/2[]".to_string()], 1, 5));
    close(g);
    // Larger, then smaller again: what is in a slot beyond the limit stays.
    run(g, r#"open_store("wagon", "The wagon", 4)"#, 10);
    for item in ["lantern", "apple", "torch"] {
        put_in(g, item);
    }
    close(g);
    run(g, r#"open_store("wagon", "The wagon", 1)"#, 10);
    assert_eq!(list(g, "stores"), ["wagon:3/3[lanternx1,applex5,torchx2]"]);
}

#[test]
fn a_member_opens_a_store_beside_its_own_bag() {
    if !start("a_member_opens_a_store_beside_its_own_bag") {
        return;
    }
    let tmp = Scratch::new("store_member");
    let mut game = room(&tmp, &[]);
    let g = &mut game;
    run(g, r#"join_party("Friend")"#, 20);
    run(g, r#"give_item_to("Friend", "chest-replica", 1); give_item_to("Friend", "lantern", 1)"#, 5);
    run(g, r#"open_store("secret-chest", "Secret Chest", 12)"#, 5);
    close(g);
    // The member uses the replica out of its own window.
    run(g, r#"open_companion("Friend")"#, 10);
    let slot = g.world.party.members[0].sheet.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == "chest-replica")).unwrap();
    let at = g.slot_screen_pos("bag", slot).unwrap();
    click(g, at);
    click(g, at);
    assert!(until(g, 60, has_window), "{}", g.status());
    assert_eq!(field(g, "loot"), "Friend:[]");
    let rope = g.world.party.members[0].sheet.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == "lantern")).unwrap();
    let at = g.slot_screen_pos("player", rope).unwrap();
    click(g, at);
    frames(g, 2);
    assert_eq!((field(g, "loot").as_str(), ask(g, r#"item_count("lantern", "Friend")"#).as_str()), ("Friend:[lanternx1]", "0"));
}

#[test]
fn a_thing_is_fetched_from_wherever_it_lies() {
    if !start("a_thing_is_fetched_from_wherever_it_lies") {
        return;
    }
    let tmp = Scratch::new("store_fetch");
    let mut game = room(&tmp, &[]);
    let g = &mut game;
    let fetch = |g: &mut Game| ask(g, r#"fetch_item("torch")"#);
    assert_eq!(fetch(g), "");
    // The ground of this map: two lie there, one comes, the other stays to be picked up.
    run(g, r#"give_item("torch", 2)"#, 3);
    let slot = bag_slot(g, "torch");
    press(g, KeyCode::C);
    frames(g, 3);
    let at = g.slot_screen_pos("player", slot).unwrap();
    click(g, at);
    press(g, KeyCode::G);
    press(g, KeyCode::Escape);
    frames(g, 3);
    assert_eq!((count(g, "torch"), list(g, "dropped").len()), (0, 1), "{:?}", list(g, "dropped"));
    assert_eq!(fetch(g), "ground");
    frames(g, 3);
    assert_eq!(count(g, "torch"), 1);
    assert!(list(g, "dropped")[0].starts_with("torchx1@"), "{:?}", list(g, "dropped"));
    // From another map: nothing lies there any more when the hero comes back.
    goes(g, "farroom", 10.5, 6.5);
    assert_eq!((fetch(g).as_str(), count(g, "torch")), ("ground", 2));
    assert_eq!(fetch(g), "", "none is left but the hero's own");
    goes(g, "storeroom", 6.5, 6.5);
    assert!(list(g, "dropped").is_empty(), "{:?}", list(g, "dropped"));
    // Out of a store, with no slot free it stays there.
    run(g, r#"open_store("wagon", "The wagon", 4)"#, 10);
    put_in(g, "torch");
    close(g);
    let free = g.world.hero.inventory.slots.iter().filter(|s| s.is_none()).count();
    run(g, &format!(r#"give_item("bread", {})"#, 99 * free), 3);
    while g.world.hero.inventory.slots.iter().any(|s| s.is_none()) {
        run(g, r#"give_item("bread", 99)"#, 1);
    }
    assert_eq!((fetch(g).as_str(), count(g, "torch")), ("full", 0));
    g.world.hero.inventory.remove("bread", 99);
    assert_eq!((fetch(g).as_str(), count(g, "torch")), ("store", 1));
    // What is carried, and what it weighs.
    assert!(ask(g, "carried_items()").contains(r#""torch""#));
    assert_eq!(ask(g, r#"item_title("torch") + "/" + item_title("t_none") + "/" + (item_weight("torch") > 0)"#), format!("{}//true", ask(g, r#"item_title("torch")"#)));
}

#[test]
fn the_secret_chest_comes_when_its_replica_is_used() {
    if !start("the_secret_chest_comes_when_its_replica_is_used") {
        return;
    }
    let tmp = Scratch::new("store_chest");
    let mut game = room(&tmp, &["secret-chest"]);
    let g = &mut game;
    crate::common::see_every_frame();
    run(g, r#"give_item("lantern", 1); give_item("apple", 5); give_item("potion", 3); give_item("sword", 1)"#, 5);
    cast(g, "secret-chest");
    assert_eq!((field(g, "loot").as_str(), count(g, "chest-replica")), ("player:[]", 1));
    for item in ["lantern", "apple", "sword"] {
        put_in(g, item);
    }
    picture("secret-chest");
    close(g);
    assert_eq!(list(g, "stores"), ["secret-chest:3/12[lanternx1,applex5,swordx1]"]);
    // On another map, without a slot: the replica.
    goes(g, "farroom", 10.5, 6.5);
    let slots = g.world.hero.slots_spent;
    uses(g, "chest-replica");
    assert!(until(g, 40, has_window), "{}", g.status());
    assert_eq!((field(g, "loot").as_str(), g.world.hero.slots_spent), ("player:[lanternx1,applex5,swordx1]", slots));
    close(g);
    assert_eq!(count(g, "chest-replica"), 1, "it isn't used up");
    // Cast again: the same chest, no second replica.
    cast(g, "secret-chest");
    assert_eq!((field(g, "loot").as_str(), count(g, "chest-replica")), ("player:[lanternx1,applex5,swordx1]", 1));
}

/// The screen's picture in the folder `RUSTPG_KEPT_PICTURES` names, when it does.
fn picture(name: &str) {
    if let Ok(dir) = std::env::var("RUSTPG_KEPT_PICTURES") {
        std::fs::create_dir_all(&dir).unwrap();
        crate::common::picture().export_png(&format!("{dir}/{name}.png"));
    }
}

#[test]
fn the_demiplane_is_the_same_room_each_time() {
    if !start("the_demiplane_is_the_same_room_each_time") {
        return;
    }
    let tmp = Scratch::new("store_demiplane");
    let mut game = room(&tmp, &["demiplane"]);
    let g = &mut game;
    crate::common::see_every_frame();
    run(g, r#"give_item("lantern", 1); give_item("apple", 5)"#, 5);
    cast(g, "demiplane");
    assert_eq!(field(g, "loot"), "player:[]");
    // All 64 of its slots are on the screen, and the bag's beside them.
    let last = g.slot_screen_pos("chest", 63).expect("its last slot");
    let bag = g.slot_screen_pos("player", 0).unwrap();
    assert!(g.slot_screen_pos("chest", 64).is_none() && last.x + 24.0 < bag.x && last.y + 24.0 < 720.0, "{last:?} {bag:?}");
    put_in(g, "lantern");
    picture("demiplane");
    close(g);
    saved_and_loaded(g);
    goes(g, "farroom", 10.5, 6.5);
    cast(g, "demiplane");
    assert_eq!(field(g, "loot"), "player:[lanternx1]");
}

#[test]
fn a_marked_thing_comes_to_the_hand() {
    if !start("a_marked_thing_comes_to_the_hand") {
        return;
    }
    let tmp = Scratch::new("store_summons");
    let mut game = room(&tmp, &["instant-summons"]);
    let g = &mut game;
    // Without ten diamonds it isn't cast.
    assert!(!g.cast_spell("instant-summons"));
    run(g, r#"give_item("diamond", 30); give_item("lantern", 1); give_item("sword", 1); give_item("chainmail", 1)"#, 5);
    let light = ask(g, r#"carried_items().filter(|id| item_weight(id) <= 10).len()"#);
    cast(g, "instant-summons");
    assert!(until(g, 100, |g| !list(g, "dialog_options").is_empty()));
    let options = list(g, "dialog_options");
    let title = |g: &mut Game, id: &str| ask(g, &format!(r#"item_title("{id}")"#));
    let (sword, splint, rope) = (title(g, "sword"), title(g, "chainmail"), title(g, "lantern"));
    assert!(options.contains(&sword) && !options.contains(&splint), "{light}: {options:?}");
    // Nothing marked: the diamonds stay.
    pick(g, "Nothing");
    assert_eq!((count(g, "diamond"), count(g, "summoning-sapphire")), (30, 0));
    cast(g, "instant-summons");
    pick(g, &sword);
    assert!(heard(g).contains(&sword));
    assert_eq!((count(g, "diamond"), count(g, "summoning-sapphire")), (20, 1));
    // In the hand already: the gem stays whole.
    uses(g, "summoning-sapphire");
    assert!(heard(g).contains("you have it with you"));
    // A companion carries it: it stays there, and the gem says who.
    run(g, r#"join_party("Friend")"#, 20);
    run(g, r#"take_item("sword", 1); give_item_to("Friend", "sword", 1)"#, 5);
    uses(g, "summoning-sapphire");
    assert!(heard(g).contains("Friend carries it"));
    assert_eq!(count(g, "summoning-sapphire"), 1);
    // In the chest of a map far away: there it is.
    run(g, r#"take_item_from("Friend", "sword", 1); use_thing("Chest")"#, 20);
    assert!(has_window(g), "{}", g.status());
    let map = field(g, "map");
    let uid = *g.world.maps.containers[&map].keys().next().unwrap();
    g.world.maps.containers.get_mut(&map).unwrap().get_mut(&uid).unwrap().add("sword", 1);
    close(g);
    // (A second mark, on the rope.)
    cast(g, "instant-summons");
    pick(g, &rope);
    heard(g);
    assert_eq!(count(g, "summoning-sapphire"), 2);
    goes(g, "farroom", 10.5, 6.5);
    saved_and_loaded(g);
    uses(g, "summoning-sapphire");
    pick(g, &sword);
    assert!(heard(g).contains("turns to dust"));
    assert_eq!((count(g, "sword"), count(g, "summoning-sapphire")), (1, 1));
    assert_eq!(g.world.maps.containers[&map][&uid].count("sword"), 0);
    // The other gem knows the rope alone now.
    uses(g, "summoning-sapphire");
    assert!(heard(g).contains(&rope));
}

#[test]
fn the_chest_is_called_in_a_fight_for_the_action() {
    if !start("the_chest_is_called_in_a_fight_for_the_action") {
        return;
    }
    let tmp = Scratch::new("store_fight");
    let mut game = fight_room(&tmp, "wizard", 20, &["secret-chest", "demiplane"], 200);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast secret-chest"), "ok", "{}", g.turn_command("log 5"));
    assert!(until(g, 60, has_window), "{}", g.status());
    close(g);
    next_turn(g);
    uses(g, "chest-replica");
    assert!(until(g, 60, has_window), "{} {}", g.turn_command("log 5"), g.status());
    close(g);
    assert_ne!(field(g, "combat"), "off");
    assert!(ask(g, r#"near(0, 0, 0).filter(|t| t.hostile).len()"#) != "0", "{FOE}");
}
