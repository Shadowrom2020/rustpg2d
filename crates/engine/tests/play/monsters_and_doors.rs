//! Doors in a monster's way in a fight (`runtime/turns/ai_doors.rs`): two halls with a wall of thin pieces between them and a door in
//! it, the hero south of it and a foe north. An ogre breaks a locked door down and comes through, a goblin opens one that isn't locked
//! (and a locked one with its key), a wolf leaves it alone and the fight ends; a chest is never struck, a hidden hero draws nobody to the
//! door, a short way round is walked; a broken door stays open, saved and loaded too; and a long reach goes over a table, not
//! through a shut door.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::{Behavior, LockSpec};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::follow_ups::library;
use crate::testroom::{hit_points, list, open, press, put, run, FOE};

fn start(name: &str) -> bool {
    crate::common::start(&format!("monsters_and_doors::{name}"), 640, 360, 1.0 / 20.0)
}

/// The row of the wall, the column of the door and the width of the halls.
const WALL: i32 = 5;
const DOOR: i32 = 5;
const WIDE: u32 = 11;
const LOG: &str = "log 400";

/// The wall between the halls, open at the columns `gaps`.
fn wall(m: &mut Map, gaps: &[i32]) {
    let def = m.decor_slot("grey_stone_wall_thin");
    for x in (0..WIDE as i32).filter(|x| !gaps.contains(x)) {
        m.decor.push(Decor { def, x: x * 32 + 16, y: (WALL + 1) * 32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    }
}

/// The door in the wall, locked or not.
fn door(m: &mut Map, locked: bool) {
    let uid = put(m, EntityKind::Prop, "room_door", "Way", DOOR, WALL);
    let e = m.entities.iter_mut().find(|e| e.uid == uid).unwrap();
    e.y = ((WALL + 1) * 32) as f32;
    e.lock = locked.then(|| LockSpec { key: "key".into(), relock: true, ..Default::default() });
}

/// Someone with the stat block `s` on `at`, north of the wall.
fn foe(m: &mut Map, name: &str, at: (i32, i32), s: StatBlock) -> u32 {
    let uid = put(m, EntityKind::Character, FOE, name, at.0, at.1);
    m.entities.iter_mut().find(|e| e.uid == uid).unwrap().stats = Some(s);
    uid
}

/// The library's `id`, whose blows land on a door (never much harm to the hero, who has hit points to spare).
fn block(id: &str) -> StatBlock {
    let mut s = library(id);
    s.attacks.retain(|a| a.range_ft == 0);
    s.attacks.iter_mut().for_each(|a| a.bonus = 20);
    s.hp = 500;
    s
}

/// The halls, the foe one who runs after the hero.
fn halls(tmp: &Scratch, map: impl FnOnce(&mut Map)) -> Game {
    halls_with(tmp, (DOOR, WALL + 2), Behavior::chase(12.0), map)
}

fn halls_with(tmp: &Scratch, hero: (i32, i32), behavior: Behavior, map: impl FnOnce(&mut Map)) -> Game {
    let mut game = open(tmp, "halls", WIDE, hero, map, |p| {
        p.db.characters.iter_mut().filter(|c| c.id == FOE).for_each(|c| c.behavior = behavior.clone());
    });
    hit_points(&mut game, 5000, 5000);
    game.turn_command("fast on");
    game
}

fn log(g: &mut Game) -> String {
    g.turn_command(LOG)
}

fn fighting(g: &Game) -> bool {
    field(g, "combat") != "off"
}

/// `doors=` of the one door: `open`, `closed` or `closed:locked`.
fn door_is(g: &Game) -> String {
    let d = field(g, "doors");
    let d = d.trim_matches(|c| c == '[' || c == ']' || c == '"').strip_prefix("Way:").unwrap_or_else(|| panic!("{d}"));
    d.split('@').next().unwrap().to_string()
}

fn row(g: &Game, name: &str) -> i32 {
    g.named_entity_tile(name).unwrap().1 as i32
}

/// The hero lets `n` rounds go by, or until `done`: whether it came to that. The log so far is kept in `said`.
fn rounds(g: &mut Game, n: usize, said: &mut String, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..n {
        let turn = until(g, 4000, |g| done(g) || !fighting(g) || field(g, "combat").split(':').nth(1) == Some("player"));
        assert!(turn, "somebody's turn never ends: {}", g.status());
        if fighting(g) {
            *said = log(g);
        }
        if done(g) || !fighting(g) {
            break;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    done(g)
}

/// The fight began by itself.
fn begins(g: &mut Game) {
    assert!(until(g, 100, fighting), "a fight: {}", g.status());
}

#[test]
fn an_ogre_breaks_a_locked_door_and_comes_through() {
    if !start("an_ogre_breaks_a_locked_door_and_comes_through") {
        return;
    }
    let tmp = Scratch::new("ogre_door");
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        door(m, true);
        foe(m, "Ogre", (DOOR, WALL - 2), block("ogre"));
    });
    let g = &mut game;
    begins(g);
    let mut said = String::new();
    assert!(rounds(g, 20, &mut said, |g| door_is(g) == "open"), "{} {said}", door_is(g));
    said = log(g);
    assert!(said.contains("Foe > Door") && !said.contains("opens the door"), "it struck the door: {said}");
    assert!(list(g, "objects").iter().any(|o| o.starts_with("Way:0/18")), "{:?}", list(g, "objects"));
    assert!(rounds(g, 6, &mut said, |g| row(g, "Ogre") > WALL || g.world.hero.hp != Some(5000)), "it comes through, squeezing: {} {said}", field(g, "combat"));
    assert!(fighting(g), "{said}");
    // The fight over, nobody shuts a broken door: not by hand, not with its key, not after a save.
    run(g, r#"give_item("key", 1); place("Ogre", 1, 1); defeat_enemies()"#, 40);
    assert!(until(g, 400, |g| !fighting(g)), "{}", g.status());
    let shut = |g: &mut Game| {
        run(g, &format!("place(\"player\", {DOOR}, {}); face(\"player\", \"up\")", WALL + 1), 10);
        press(g, KeyCode::E);
        frames(g, 5);
        door_is(g)
    };
    assert_eq!(shut(g), "open");
    assert!(list(g, "toasts").iter().any(|t| t.contains("The door is broken.")), "{:?}", list(g, "toasts"));
    g.save_game("broken").expect("saved");
    g.load_game("broken").expect("the save loads");
    assert!(until(g, 300, |g| field(g, "map") == "halls" && !g.fading()));
    assert_eq!(door_is(g), "open", "loaded");
    assert_eq!(shut(g), "open", "loaded, and used");
}

#[test]
fn a_goblin_opens_a_door_and_a_locked_one_with_its_key() {
    if !start("a_goblin_opens_a_door_and_a_locked_one_with_its_key") {
        return;
    }
    for locked in [false, true] {
        let tmp = Scratch::new("goblin_door");
        let mut game = halls(&tmp, |m| {
            wall(m, &[DOOR]);
            door(m, locked);
            let uid = foe(m, "Gob", (DOOR, WALL - 2), block("goblin"));
            if locked {
                m.entities.iter_mut().find(|e| e.uid == uid).unwrap().inventory = Some(vec![ItemStack::new("key", 1)]);
            }
        });
        let g = &mut game;
        begins(g);
        let mut said = String::new();
        // (Up to the door, open, on and a blow: one turn.)
        assert!(rounds(g, 3, &mut said, |g| g.world.hero.hp != Some(5000)), "{} {said}", door_is(g));
        said = log(g);
        assert!(said.contains("Foe opens the door") && !said.contains("> Door"), "{said}");
        assert!(row(g, "Gob") >= WALL, "through the open door: {}", field(g, "combat"));
        assert!(list(g, "objects").is_empty(), "nobody struck it");
        // It isn't shut again behind it.
        rounds(g, 2, &mut said, |_| false);
        frames(g, 80);
        assert_eq!(door_is(g), "open", "{said}");
    }
}

#[test]
fn a_wolf_leaves_the_door_alone_and_the_fight_ends() {
    if !start("a_wolf_leaves_the_door_alone_and_the_fight_ends") {
        return;
    }
    let tmp = Scratch::new("wolf_door");
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        // (Locked: outside a fight whoever follows the hero opens a door that isn't.)
        door(m, true);
        foe(m, "Wolf", (DOOR, WALL - 2), block("wolf"));
    });
    let g = &mut game;
    // (It runs up to the door: onto the floor of the door's own tile, on its side of it.)
    frames(g, 60);
    assert_eq!(row(g, "Wolf"), WALL, "{}", field(g, "foes"));
    assert!(!fighting(g), "none begins through the door: {}", field(g, "combat"));
    assert_eq!(g.turn_command("start"), "fight");
    let mut said = String::new();
    rounds(g, 3, &mut said, |_| false);
    assert!(!fighting(g), "it can't get at the hero: {said}");
    assert!(!said.contains("> Door") && !said.contains("opens the door"), "{said}");
    assert!(list(g, "objects").is_empty());
    assert_eq!(g.world.hero.hp, Some(5000));
}

#[test]
fn a_chest_in_the_way_is_never_struck() {
    if !start("a_chest_in_the_way_is_never_struck") {
        return;
    }
    let tmp = Scratch::new("ogre_chest");
    let mut game = halls_with(&tmp, (DOOR, WALL + 2), Behavior::Static, |m| {
        wall(m, &[DOOR]);
        put(m, EntityKind::Prop, "locked_chest", "Way", DOOR, WALL);
        foe(m, "Ogre", (DOOR, WALL - 2), block("ogre"));
    });
    let g = &mut game;
    frames(g, 60);
    assert!(!fighting(g), "{}", g.status());
    assert_eq!(g.turn_command("start"), "fight");
    let mut said = String::new();
    rounds(g, 3, &mut said, |_| false);
    assert!(!fighting(g) && !said.contains("Foe >"), "{said}");
    assert!(list(g, "objects").is_empty(), "{:?}", list(g, "objects"));
}

#[test]
fn a_hidden_hero_draws_nobody_to_the_door() {
    if !start("a_hidden_hero_draws_nobody_to_the_door") {
        return;
    }
    let tmp = Scratch::new("hidden_door");
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        door(m, false);
        let mut s = block("goblin");
        (s.initiative, s.abilities) = (Some(-60), Abilities([10, 10, 10, 10, 1, 10]));
        s.proficiencies.clear();
        foe(m, "Gob", (DOOR, WALL - 2), s);
    });
    let g = &mut game;
    // (A Stealth check no Search of its meets.)
    g.world.person.abilities = Abilities([10, 60, 10, 10, 10, 10]);
    begins(g);
    assert!(until(g, 400, |g| field(g, "combat").split(':').nth(1) == Some("player")));
    assert_eq!(g.turn_command("action hide"), "ok", "{}", log(g));
    let mut said = String::new();
    rounds(g, 3, &mut said, |_| false);
    assert!(fighting(g), "{said}");
    assert_eq!(door_is(g), "closed", "{said}");
    assert!(said.to_lowercase().contains("search"), "it searches: {said}");
}

#[test]
fn a_short_way_round_is_walked_instead() {
    if !start("a_short_way_round_is_walked_instead") {
        return;
    }
    // A gap in the wall two columns from the locked door.
    let tmp = Scratch::new("way_round");
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR, DOOR + 2]);
        door(m, true);
        foe(m, "Ogre", (DOOR, WALL - 2), block("ogre"));
    });
    let g = &mut game;
    begins(g);
    let mut said = String::new();
    assert!(rounds(g, 6, &mut said, |g| g.world.hero.hp != Some(5000)), "{} {said}", field(g, "combat"));
    said = log(g);
    assert!(!said.contains("> Door"), "{said}");
    assert_eq!(door_is(g), "closed:locked");
}

#[test]
fn a_long_reach_stops_at_a_shut_door_and_goes_over_a_table() {
    if !start("a_long_reach_stops_at_a_shut_door_and_goes_over_a_table") {
        return;
    }
    // (No wits, no strength: it leaves doors alone. The same foe with a door, then a counter between.)
    let long = || {
        let mut s = block("wolf");
        s.attacks.truncate(1);
        s.attacks[0].reach_ft = 10;
        s.speed_ft = 0;
        s
    };
    for shut in [true, false] {
        let tmp = Scratch::new("long_reach");
        let mut game = halls_with(&tmp, (DOOR, WALL + 1), Behavior::Static, |m| {
            wall(m, &[DOOR]);
            if shut {
                door(m, true);
            } else {
                put(m, EntityKind::Prop, "counter", "Way", DOOR, WALL);
            }
            foe(m, "Long", (DOOR, WALL - 1), long());
        });
        let g = &mut game;
        run(g, r#"give_item("glaive", 1); equip("player", "glaive")"#, 5);
        if !fighting(g) {
            assert_eq!(g.turn_command("start"), "fight");
        }
        assert!(until(g, 400, |g| field(g, "combat").split(':').nth(1) == Some("player")), "{}", g.status());
        let mine = g.turn_command("attack Long strike");
        let said = format!("{} {} {}", g.turn_command("specs"), field(g, "foes"), log(g));
        if shut {
            assert_eq!(mine, "No line of sight", "{said}");
        } else {
            assert_eq!(mine, "ok", "{said}");
        }
        let mut said = String::new();
        rounds(g, 3, &mut said, |_| false);
        assert_eq!(g.world.hero.hp != Some(5000), !shut, "its blow: {said}");
        assert!(!shut || !fighting(g), "it can't get at the hero: {said}");
    }
}
