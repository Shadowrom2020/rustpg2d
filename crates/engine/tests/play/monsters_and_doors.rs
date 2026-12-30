//! Doors in a monster's way in a fight (`runtime/turns/ai_doors.rs`): two halls with a wall of thin pieces between them and a door in
//! it, the hero south of it and a foe north. An ogre breaks a locked door down and comes through, a goblin opens one that isn't locked
//! (and a locked one with its key), a wolf leaves it alone and the fight ends; a chest is never struck, a hidden hero draws nobody to the
//! door, a short way round is walked; a broken door stays open, saved and loaded too; and a long reach goes over a table, not
//! through a shut door.
//!
//! Who opens one goes by Intelligence alone (7 or more): a werewolf does, a wolf, a gnoll or a skeleton doesn't, in a fight, on the hunt
//! and in the party. A gnoll (a fiend) and a skeleton break it down instead.
//!
//! And the doors of everyone else: outside fights those with wits open them too and a wolf stays behind one, also with its prey right
//! behind it; a villager's day leads
//! through them; Mending makes a broken one whole and shut; a broken one isn't marked; and in a fight the party opens and shuts them
//! (`runtime/turns/doors.rs`), one a turn for nothing, as a monster does, and a locked one with its key as an action.

use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::{Behavior, LockSpec};
use rustpg_engine::entity::{EntityKind, ScheduleStop};
use rustpg_engine::gfx::prelude::{vec2, KeyCode, MouseButton};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::follow_ups::library;
use crate::testroom::{ask, click_with, hit_points, list, open, point, press, put, run, FOE, FRIEND};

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
    wall_at(m, def, WALL, gaps);
}

fn wall_at(m: &mut Map, def: u16, y: i32, gaps: &[i32]) {
    for x in (0..m.width as i32).filter(|x| !gaps.contains(x)) {
        m.decor.push(Decor { def, x: x * 32 + 16, y: (y + 1) * 32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
    }
}

/// The door in the wall, locked or not.
fn door(m: &mut Map, locked: bool) {
    let uid = door_at(m, "Way", DOOR, WALL);
    let e = m.entities.iter_mut().find(|e| e.uid == uid).unwrap();
    e.lock = locked.then(|| LockSpec { key: "key".into(), relock: true, ..Default::default() });
}

/// The door `name`, not locked, on tile `x`, `y` of a wall.
fn door_at(m: &mut Map, name: &str, x: i32, y: i32) -> u32 {
    let uid = put(m, EntityKind::Prop, "room_door", name, x, y);
    m.entities.iter_mut().find(|e| e.uid == uid).unwrap().y = ((y + 1) * 32) as f32;
    uid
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
        // (Somebody with wits, who may join the party.)
        p.db.characters.iter_mut().filter(|c| c.id == FRIEND).for_each(|c| c.stats = Some(block("goblin")));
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
fn a_gnoll_breaks_a_locked_door_and_comes_through() {
    if !start("a_gnoll_breaks_a_locked_door_and_comes_through") {
        return;
    }
    let tmp = Scratch::new("gnoll_door");
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        door(m, true);
        foe(m, "Gnoll", (DOOR, WALL - 2), block("gnoll-warrior"));
    });
    let g = &mut game;
    begins(g);
    let mut said = String::new();
    assert!(rounds(g, 30, &mut said, |g| door_is(g) == "open"), "{} {said}", door_is(g));
    said = log(g);
    assert!(said.contains("Foe > Door") && !said.contains("opens the door"), "it struck the door: {said}");
    assert!(rounds(g, 6, &mut said, |g| row(g, "Gnoll") > WALL || g.world.hero.hp != Some(5000)), "it comes through: {} {said}", field(g, "combat"));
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
        if locked {
            // (Unlocking is its action: through the door, but no blow in that turn.)
            assert!(rounds(g, 3, &mut said, |g| door_is(g) == "open"), "{} {said}", door_is(g));
            assert!(until(g, 4000, |g| field(g, "combat").split(':').nth(1) == Some("player")), "{}", field(g, "combat"));
            said = log(g);
            assert!(said.contains("Foe opens the door") && !said.contains("Foe > "), "{said}");
            assert_eq!(g.world.hero.hp, Some(5000));
            assert!(row(g, "Gob") >= WALL, "it walked on: {}", field(g, "combat"));
        }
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
        door(m, false);
        foe(m, "Wolf", (DOOR, WALL - 2), block("wolf"));
    });
    let g = &mut game;
    // (It knows the hero is there, but has no way: it stays where it is.)
    frames(g, 60);
    assert_eq!(row(g, "Wolf"), WALL - 2, "{}", field(g, "foes"));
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

/// `doors=` of the door `name`.
fn state_of(g: &Game, name: &str) -> String {
    list(g, "doors").iter().find_map(|d| d.strip_prefix(&format!("{name}:")).map(|d| d.split('@').next().unwrap().to_string())).unwrap_or_else(|| panic!("no door {name}"))
}

/// Until it is the hero's turn; the fight goes on.
fn my_turn(g: &mut Game) {
    assert!(until(g, 4000, |g| field(g, "combat").split(':').nth(1) == Some("player")), "the hero's turn: {}", field(g, "combat"));
}

/// Until it is `who`'s turn, the others of the party letting theirs go by.
fn turn_of(g: &mut Game, who: &str) {
    let whose = |g: &Game| field(g, "combat").split(':').nth(1).unwrap_or_default().to_string();
    for _ in 0..4 {
        until(g, 4000, |g| ["player", "Friend"].contains(&whose(g).as_str()));
        if whose(g) == who {
            return;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    panic!("{who}'s turn: {}", field(g, "combat"));
}

/// Whether the turn's action is there still (`combat=R:WHO:M/S:AB…`).
fn action_left(g: &Game) -> bool {
    field(g, "combat").split(':').nth(3).unwrap().starts_with('A')
}

/// One who holds a fight open and never comes: strong enough to break a door, rooted to its place, last in the order.
fn rooted() -> StatBlock {
    let mut s = block("ogre");
    // (A speed of 0 would be the default one.)
    (s.speed_ft, s.initiative) = (1, Some(-60));
    s
}

/// The halls in a fight on the hero's first turn: doors at the columns `doors` of the wall, the foe `s` at `at`, the hero at `hero`.
fn fight_at_doors(tmp: &Scratch, hero: (i32, i32), doors: &[i32], at: (i32, i32), s: StatBlock) -> Game {
    let mut game = halls_with(tmp, hero, Behavior::Static, |m| {
        wall(m, doors);
        for x in doors {
            door_at(m, &format!("D{x}"), *x, WALL);
        }
        foe(m, "Foe", at, s);
    });
    let g = &mut game;
    if !fighting(g) {
        assert_eq!(g.turn_command("start"), "fight");
    }
    my_turn(g);
    game
}

#[test]
fn outside_a_fight_a_wolf_stays_behind_a_door_a_goblin_opens() {
    if !start("outside_a_fight_a_wolf_stays_behind_a_door_a_goblin_opens") {
        return;
    }
    for who in ["goblin", "werewolf", "wolf", "giant-rat", "gnoll-warrior"] {
        let opens = ["goblin", "werewolf"].contains(&who);
        let tmp = Scratch::new("hunt_door");
        // (It knows of what is within half its sight through a door too: the prey is farther off than that. The hero far off; the prey is somebody else, so no fight begins.)
        let mut game = open(&tmp, "longhalls", 40, (37, WALL + 4), |m| {
            wall(m, &[DOOR]);
            door(m, false);
            foe(m, "Hunter", (DOOR, WALL - 3), block(who));
            put(m, EntityKind::Character, FRIEND, "Prey", DOOR, WALL + 3);
        }, |p| p.db.characters.iter_mut().filter(|c| c.id == FOE).for_each(|c| (c.behavior, c.speed) = (Behavior::chase(7.0), 40.0)));
        let g = &mut game;
        let hunts = |g: &Game| list(g, "ai").iter().any(|a| a.contains(":hunting"));
        frames(g, 20);
        assert!(!hunts(g), "{who}: nothing is seen through a shut door");
        // Seen through the open door, which falls shut before it is there: it goes where it saw its prey.
        run(g, r#"set_state("Way", "open")"#, 1);
        assert!(until(g, 40, hunts), "{who}: {:?}", list(g, "ai"));
        run(g, r#"set_state("Way", "closed")"#, 1);
        // (One already before it opens it at once.)
        assert!(opens || door_is(g) == "closed", "{who}");
        let opened = until(g, 200, |g| door_is(g) == "open");
        let through = opened && until(g, 100, |g| row(g, "Hunter") > WALL);
        assert_eq!((opened, through), (opens, opens), "{who}: {} in row {}", door_is(g), row(g, "Hunter"));
        assert!(!fighting(g), "{who}");
        assert!(list(g, "objects").is_empty(), "{who}: nobody strikes a door outside a fight");
    }
}

#[test]
fn a_villagers_day_leads_through_doors() {
    if !start("a_villagers_day_leads_through_doors") {
        return;
    }
    // (With a commoner's statistics, and with none at all.)
    for stats in [Some(library("commoner")), None] {
        let tmp = Scratch::new("day_door");
        let mut game = open(&tmp, "dayhalls", 30, (27, WALL + 4), |m| {
            wall(m, &[DOOR]);
            door(m, false);
            put(m, EntityKind::Character, FRIEND, "Villager", DOOR, WALL - 2);
            m.entities.last_mut().unwrap().schedule = vec![ScheduleStop::new(0.0, DOOR, WALL - 2), ScheduleStop::new(13.0, DOOR, WALL + 3)];
        }, |p| p.db.characters.iter_mut().filter(|c| c.id == FRIEND).for_each(|c| c.stats = stats.clone()));
        let g = &mut game;
        assert_eq!((row(g, "Villager"), door_is(g).as_str()), (WALL - 2, "closed"));
        run(g, "set_hour(13)", 1);
        assert!(until(g, 200, |g| door_is(g) == "open"), "{}", field(g, "schedule"));
        assert!(until(g, 200, |g| row(g, "Villager") == WALL + 3), "{}", field(g, "schedule"));
        assert!(until(g, 100, |g| door_is(g) == "closed"), "shut behind them");
    }
}

#[test]
fn mending_makes_a_broken_door_whole_and_shut() {
    if !start("mending_makes_a_broken_door_whole_and_shut") {
        return;
    }
    let tmp = Scratch::new("mend_door");
    let mut game = halls_with(&tmp, (DOOR, WALL + 1), Behavior::Static, |m| {
        wall(m, &[DOOR]);
        door(m, true);
    });
    let g = &mut game;
    g.world.hero.class = Some(rustpg_engine::classes::HeroClass { class: "wizard".into(), ..Default::default() });
    g.world.hero.spells = std::iter::once("mending".to_string()).collect();
    run(g, r#"give_item("component-pouch", 1)"#, 5);
    let broken = |g: &mut Game| {
        run(g, r#"damage_prop("Way", 100)"#, 5);
        assert_eq!(door_is(g), "open");
        assert!(list(g, "objects").iter().any(|o| o.starts_with("Way:0/18")), "{:?}", list(g, "objects"));
    };
    let mended = |g: &mut Game| {
        assert!(g.cast_spell("mending"), "{:?}", list(g, "toasts"));
        frames(g, 10);
        assert!(list(g, "objects").is_empty(), "whole: {:?} {:?}", list(g, "objects"), list(g, "toasts"));
    };
    let used = |g: &mut Game| {
        run(g, r#"face("player", "up")"#, 5);
        press(g, KeyCode::E);
        frames(g, 5);
        door_is(g)
    };
    assert_eq!(door_is(g), "closed:locked");
    broken(g);
    mended(g);
    assert_eq!(door_is(g), "closed", "shut, its lock not restored");
    assert_eq!((used(g), used(g)), ("open".into(), "closed".into()), "it opens and shuts again");
    // Whole in a save too, and it can be broken again.
    g.save_game("mended").expect("saved");
    g.load_game("mended").expect("the save loads");
    assert!(until(g, 300, |g| field(g, "map") == "halls" && !g.fading()));
    assert_eq!(door_is(g), "closed");
    broken(g);
    // Someone stands in it: whole, but open as long as they do.
    run(g, &format!("place(\"player\", {DOOR}, {WALL})"), 5);
    mended(g);
    assert_eq!(door_is(g), "open");
    run(g, &format!("place(\"player\", {DOOR}, {})", WALL + 1), 5);
    assert_eq!(used(g), "closed");
}

#[test]
fn a_broken_door_is_not_marked_and_one_a_script_shuts_is_a_door_again() {
    if !start("a_broken_door_is_not_marked_and_one_a_script_shuts_is_a_door_again") {
        return;
    }
    let tmp = Scratch::new("broken_mark");
    let mut game = halls_with(&tmp, (DOOR, WALL + 2), Behavior::Static, |m| {
        wall(m, &[DOOR]);
        door(m, true);
    });
    let g = &mut game;
    let lockable = |g: &mut Game| ask(g, &format!("near({DOOR}.5, {WALL}.9, 1)[0].lockable"));
    // The pointer over the doorway and over all the picture of the door above and beside it: how often it is marked.
    let marked = |g: &mut Game| {
        let at = g.tile_to_screen(DOOR as f32, WALL as f32 + 0.4);
        let mut n = 0;
        for dx in -5..=5 {
            for dy in -8..=2 {
                point(g, at + vec2(dx as f32 * 6.0, dy as f32 * 8.0));
                n += usize::from(field(g, "marked").starts_with("Way#"));
            }
        }
        n
    };
    run(g, r#"set_locked("Way", false)"#, 5);
    assert!(marked(g) > 5, "a whole door is marked: {}", marked(g));
    assert_eq!(lockable(g), "true");
    run(g, r#"damage_prop("Way", 100)"#, 5);
    assert_eq!((door_is(g).as_str(), marked(g)), ("open", 0), "a broken one isn't");
    assert_eq!(lockable(g), "false", "nor has it a lock for Arcane Lock");
    // A script may still shut it: it is a whole door again, that can be opened, shut and broken.
    run(g, r#"set_state("Way", "closed")"#, 5);
    assert_eq!(door_is(g), "closed");
    assert!(list(g, "objects").is_empty() && marked(g) > 5, "{:?}", list(g, "objects"));
    run(g, r#"damage_prop("Way", 100)"#, 5);
    assert_eq!(door_is(g), "open");
    // (Broken, and told to be what it is: still broken.)
    run(g, r#"set_state("Way", "open")"#, 5);
    assert!(!list(g, "objects").is_empty());
    run(g, r#"set_locked("Way", true)"#, 5);
    assert!(list(g, "objects").is_empty(), "locked by a script, it is whole: {:?}", list(g, "objects"));
    assert!(door_is(g).ends_with(":locked"), "{}", door_is(g));
}

#[test]
fn the_hero_opens_a_door_in_a_fight_and_walks_through() {
    if !start("the_hero_opens_a_door_in_a_fight_and_walks_through") {
        return;
    }
    let tmp = Scratch::new("hero_door");
    // Three tiles before the door, by the keys: the cursor on it, E walks up and opens it.
    let mut game = fight_at_doors(&tmp, (DOOR, WALL + 3), &[DOOR], (0, 0), rooted());
    let g = &mut game;
    let door = format!("D{DOOR}");
    // (The view comes to rest.)
    frames(g, 60);
    let at = g.tile_to_screen(DOOR as f32, WALL as f32);
    point(g, at);
    assert_eq!(field(g, "outline"), "usable", "{}", field(g, "combat"));
    press(g, KeyCode::E);
    assert!(until(g, 200, |g| state_of(g, &door) == "open"), "{} {:?}", field(g, "combat"), list(g, "toasts"));
    my_turn(g);
    assert!(action_left(g), "it cost no action: {}", field(g, "combat"));
    assert!(log(g).contains("opens the door"), "{}", log(g));
    // Through it in the same turn, the movement left.
    assert_eq!(g.turn_command(&format!("move {DOOR} {}", WALL - 1)), "ok", "{}", field(g, "combat"));
    let mine = until(g, 200, |g| field(g, "tile").contains(&format!("{DOOR},{}", WALL - 1)));
    assert!(mine, "{} {}", field(g, "tile"), field(g, "combat"));
    assert!(field(g, "combat").starts_with("1:player"), "{}", field(g, "combat"));
    // The next turn: a right-click shuts it behind the hero.
    g.turn_command("end");
    my_turn(g);
    frames(g, 40);
    let doorway = g.tile_to_screen(DOOR as f32, WALL as f32);
    click_with(g, doorway, MouseButton::Right);
    frames(g, 5);
    assert_eq!(state_of(g, &door), "closed", "{:?} {}", list(g, "toasts"), log(g));
    assert!(action_left(g) && log(g).contains("shuts the door"), "{}", log(g));
}

#[test]
fn a_second_door_in_a_turn_takes_the_action() {
    if !start("a_second_door_in_a_turn_takes_the_action") {
        return;
    }
    let tmp = Scratch::new("two_doors");
    let (a, b) = (DOOR, DOOR + 2);
    let mut game = fight_at_doors(&tmp, (DOOR + 1, WALL + 1), &[a, b], (0, 0), rooted());
    let g = &mut game;
    let use_door = |g: &mut Game, x: i32| g.turn_command(&format!("door {x} {WALL}"));
    assert_eq!(use_door(g, a), "ok");
    assert!(action_left(g));
    assert_eq!((use_door(g, b).as_str(), action_left(g)), ("ok", false));
    assert_eq!((use_door(g, a).as_str(), state_of(g, "D5").as_str()), ("Action used", "open"));
    g.turn_command("end");
    my_turn(g);
    assert_eq!((use_door(g, a).as_str(), action_left(g)), ("ok", true), "{} {}", field(g, "foes"), log(g));
    g.turn_command("end");
    my_turn(g);
    // One someone stands in stays open.
    run(g, r#"place("Foe", 7, 5)"#, 5);
    assert_eq!((use_door(g, b).as_str(), state_of(g, "D7").as_str()), ("Something is in the way.", "open"));
    assert!(action_left(g));
    run(g, r#"place("Foe", 0, 0)"#, 5);
    assert_eq!(use_door(g, b), "ok");
    assert!(action_left(g), "what was refused cost nothing");
}

#[test]
fn a_locked_door_stays_shut_in_a_fight() {
    if !start("a_locked_door_stays_shut_in_a_fight") {
        return;
    }
    let tmp = Scratch::new("fight_lock");
    let mut game = halls_with(&tmp, (DOOR, WALL + 1), Behavior::Static, |m| {
        wall(m, &[DOOR]);
        door(m, true);
        foe(m, "Foe", (0, 0), rooted());
    });
    let g = &mut game;
    assert_eq!(g.turn_command("start"), "fight");
    my_turn(g);
    assert_eq!(g.turn_command(&format!("door {DOOR} {WALL}")), "It's locked.");
    assert_eq!((door_is(g).as_str(), action_left(g)), ("closed:locked", true));
    // Broken by a script, it is no door to use any more.
    run(g, r#"damage_prop("Way", 100)"#, 5);
    assert_eq!(g.turn_command(&format!("door {DOOR} {WALL}")), "No door there");
}

#[test]
fn a_door_shut_on_a_wolf_ends_the_fight() {
    if !start("a_door_shut_on_a_wolf_ends_the_fight") {
        return;
    }
    let tmp = Scratch::new("shut_out");
    let mut wolf = block("wolf");
    wolf.initiative = Some(-60);
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        door(m, false);
        foe(m, "Wolf", (DOOR, 0), wolf);
    });
    let g = &mut game;
    run(g, &format!("set_state(\"Way\", \"open\"); place(\"player\", {DOOR}, {})", WALL + 1), 1);
    begins(g);
    my_turn(g);
    assert_eq!(g.turn_command(&format!("door {DOOR} {WALL}")), "ok", "{}", field(g, "combat"));
    let mut said = String::new();
    rounds(g, 3, &mut said, |_| false);
    assert!(!fighting(g), "it can't get at the hero: {said}");
    assert_eq!((door_is(g).as_str(), g.world.hero.hp), ("closed", Some(5000)), "{said}");
    assert!(said.contains("shuts the door"), "{said}");
}

#[test]
fn a_monster_opens_one_door_a_turn() {
    if !start("a_monster_opens_one_door_a_turn") {
        return;
    }
    let tmp = Scratch::new("door_a_turn");
    let mut gob = block("goblin");
    gob.initiative = Some(-60);
    let mut game = halls(&tmp, |m| {
        wall(m, &[DOOR]);
        door(m, false);
        let def = m.decor_slot("grey_stone_wall_thin");
        wall_at(m, def, WALL - 2, &[DOOR]);
        door_at(m, "Far", DOOR, WALL - 2);
        foe(m, "Gob", (DOOR, WALL - 4), gob);
    });
    let g = &mut game;
    if !fighting(g) {
        assert_eq!(g.turn_command("start"), "fight");
    }
    my_turn(g);
    assert_eq!((state_of(g, "Far").as_str(), state_of(g, "Way").as_str()), ("closed", "closed"));
    g.turn_command("end");
    my_turn(g);
    assert_eq!((state_of(g, "Far").as_str(), state_of(g, "Way").as_str()), ("open", "closed"), "{}", log(g));
    assert_eq!(row(g, "Gob"), WALL - 1, "it waits before the next: {}", log(g));
    g.turn_command("end");
    my_turn(g);
    assert_eq!(state_of(g, "Way"), "open", "{}", log(g));
    assert_eq!(log(g).matches("opens the door").count(), 2, "{}", log(g));
}

#[test]
fn the_party_played_by_the_computer_opens_the_door_in_its_way() {
    if !start("the_party_played_by_the_computer_opens_the_door_in_its_way") {
        return;
    }
    for hero in [true, false] {
        for locked in [false, true] {
            let tmp = Scratch::new("ai_door");
            let mut game = halls_with(&tmp, (DOOR, WALL + 2), Behavior::Static, |m| {
                wall(m, &[DOOR]);
                door(m, locked);
                foe(m, "Foe", (DOOR, WALL - 4), StatBlock { attacks: Vec::new(), ..rooted() });
                if !hero {
                    put(m, EntityKind::Character, FRIEND, "Friend", DOOR + 1, WALL + 2);
                }
            });
            let g = &mut game;
            if !hero {
                run(g, r#"join_party("Friend")"#, 10);
                assert_eq!(g.turn_command("ai Friend on"), "ok");
            }
            assert_eq!(g.turn_command("start"), "fight");
            if hero {
                g.turn_command("ai player on");
                until(g, 1500, |g| !fighting(g) || state_of(g, "Way") == "open");
            } else {
                rounds(g, 3, &mut String::new(), |g| state_of(g, "Way") == "open");
            }
            let what = format!("hero {hero}, locked {locked}: {} {:?} {}", field(g, "combat"), list(g, "toasts"), log(g));
            assert_eq!(state_of(g, "Way"), if locked { "closed:locked" } else { "open" }, "{what}");
            assert!(list(g, "objects").is_empty(), "{what}");
        }
    }
}

#[test]
fn in_a_fight_a_door_is_opened_by_intelligence_alone() {
    if !start("in_a_fight_a_door_is_opened_by_intelligence_alone") {
        return;
    }
    // (A gnoll, Intelligence 6, Strength 14: a fiend, breaks it; a skeleton, Intelligence 6, too: an undead. A wolf, as strong as the gnoll, leaves it.)
    for (who, opens, breaks) in [("werewolf", true, false), ("gnoll-warrior", false, true), ("skeleton", false, true), ("wolf", false, false)] {
        let tmp = Scratch::new("int_door");
        let mut game = halls(&tmp, |m| {
            wall(m, &[DOOR]);
            door(m, false);
            foe(m, "Foe", (DOOR, WALL - 2), block(who));
        });
        let g = &mut game;
        if !fighting(g) {
            g.turn_command("start");
        }
        let mut said = String::new();
        rounds(g, 3, &mut said, |g| door_is(g) == "open" || !list(g, "objects").is_empty());
        said = format!("{who}: {said} {}", log(g));
        assert_eq!(said.contains("opens the door"), opens, "{said}");
        assert_eq!(said.contains("> Door"), breaks, "{said}");
        assert_eq!(fighting(g), opens || breaks, "{said}");
        assert!(opens || breaks || door_is(g) == "closed", "{said}");
    }
}

#[test]
fn a_hunter_goes_through_the_door_its_prey_is_behind() {
    if !start("a_hunter_goes_through_the_door_its_prey_is_behind") {
        return;
    }
    // (Within half its sight it knows of its prey through a wall or a shut door. The door isn't on the straight way; the hero far off.)
    for (who, opens) in [("goblin", true), ("werewolf", true), ("wolf", false)] {
        for gap in [false, true] {
            let tmp = Scratch::new("near_door");
            let mut game = open(&tmp, "nearhalls", 40, (37, WALL + 4), |m| {
                // (With a way round, farther along the wall.)
                wall(m, if gap { &[DOOR, DOOR + 6] } else { &[DOOR] });
                door(m, false);
                foe(m, "Hunter", (DOOR + 2, WALL - 1), block(who));
                put(m, EntityKind::Character, FRIEND, "Prey", DOOR + 2, WALL + 2);
            }, |p| p.db.characters.iter_mut().filter(|c| c.id == FOE).for_each(|c| (c.behavior, c.speed) = (Behavior::chase(12.0), 60.0)));
            let g = &mut game;
            frames(g, 10);
            assert!(list(g, "ai").iter().any(|a| a.contains(":hunting")), "{who}: {:?}", list(g, "ai"));
            let opened = until(g, 100, |g| door_is(g) == "open");
            let there = until(g, 200, |g| row(g, "Hunter") > WALL);
            assert_eq!((opened, there), (opens, opens || gap), "{who}, a way round {gap}: {} in row {}", door_is(g), row(g, "Hunter"));
            if !there {
                // It stays where it is: neither at the wall nor against the door.
                let at = g.named_entity_tile("Hunter").unwrap();
                assert_eq!((at.0 as i32, at.1 as i32), (DOOR + 2, WALL - 1), "{who}");
            }
            assert!(!fighting(g), "{who}");
        }
    }
}

#[test]
fn a_wolf_of_the_party_stays_behind_a_shut_door() {
    if !start("a_wolf_of_the_party_stays_behind_a_shut_door") {
        return;
    }
    for (who, opens) in [("wolf", false), ("goblin", true)] {
        let tmp = Scratch::new("pack_door");
        let mut game = open(&tmp, "packhalls", WIDE, (DOOR, WALL + 1), |m| {
            wall(m, &[DOOR]);
            door(m, false);
            put(m, EntityKind::Character, FRIEND, "Friend", DOOR, WALL + 2);
            let mut far = rooted();
            far.attacks.clear();
            foe(m, "Foe", (0, 0), far);
        }, |p| {
            p.db.characters.iter_mut().filter(|c| c.id == FOE).for_each(|c| c.behavior = Behavior::Static);
            p.db.characters.iter_mut().filter(|c| c.id == FRIEND).for_each(|c| c.stats = Some(block(who)));
        });
        let g = &mut game;
        hit_points(g, 5000, 5000);
        g.turn_command("fast on");
        run(g, r#"join_party("Friend")"#, 10);
        // The hero beyond the shut door: who follows opens it or waits.
        run(g, &format!("place(\"player\", {DOOR}, {})", WALL - 2), 1);
        let came = until(g, 200, |g| row(g, "Friend") < WALL);
        assert_eq!(came, opens, "{who}: {} in row {}", door_is(g), row(g, "Friend"));
        if opens {
            continue;
        }
        assert_eq!((door_is(g).as_str(), row(g, "Friend") > WALL), ("closed", true));
        // Walked alone, it opens none either, by the key or by a click behind it.
        g.walk_alone("Friend").expect("the wolf walks alone");
        run(g, &format!("place(\"Friend\", {DOOR}, {}); face(\"Friend\", \"up\")", WALL + 1), 5);
        press(g, KeyCode::E);
        frames(g, 5);
        assert_eq!(door_is(g), "closed");
        assert!(list(g, "toasts").iter().any(|t| t.contains("doesn't know how doors work")), "{:?}", list(g, "toasts"));
        g.walk_alone("party").expect("the party walks");
        // Nor in a fight, on its own turn.
        assert_eq!(g.turn_command("start"), "fight");
        turn_of(g, "Friend");
        assert_eq!(g.turn_command(&format!("door {DOOR} {WALL}")), "It doesn't know how doors work.");
        assert_eq!(door_is(g), "closed");
    }
}

#[test]
fn the_key_opens_a_locked_door_in_a_fight_for_the_action() {
    if !start("the_key_opens_a_locked_door_in_a_fight_for_the_action") {
        return;
    }
    let tmp = Scratch::new("fight_key");
    let mut game = halls_with(&tmp, (DOOR, WALL + 3), Behavior::Static, |m| {
        wall(m, &[DOOR]);
        door(m, true);
        foe(m, "Foe", (0, 0), rooted());
        put(m, EntityKind::Character, FRIEND, "Friend", DOOR + 1, WALL + 3);
    });
    let g = &mut game;
    let use_door = |g: &mut Game| g.turn_command(&format!("door {DOOR} {WALL}"));
    run(g, r#"join_party("Friend"); give_item("key", 1)"#, 10);
    assert_eq!(g.turn_command("start"), "fight");
    turn_of(g, "player");
    // Up to it, unlocked and opened: the action, not the free use of a thing.
    assert_eq!(use_door(g), "ok", "{}", log(g));
    assert!(until(g, 200, |g| door_is(g) == "open"), "{} {:?}", door_is(g), list(g, "toasts"));
    my_turn(g);
    assert!(!action_left(g), "{}", field(g, "combat"));
    assert!(log(g).contains("opens the door"), "{}", log(g));
    assert_eq!(g.turn_command("attack Foe strike"), "Action used");
    assert_eq!((use_door(g).as_str(), door_is(g).as_str()), ("ok", "closed"), "the free one is left: shut again, not locked");
    // Locked again, the action gone: not in this turn. (The key was used up, as its lock says: another one.)
    run(g, r#"set_locked("Way", true); give_item("key", 1)"#, 5);
    assert_eq!((use_door(g).as_str(), door_is(g).as_str()), ("Action used", "closed:locked"));
    // The other one hasn't the key; with one of its own it does the same.
    g.turn_command("end");
    turn_of(g, "Friend");
    assert_eq!((use_door(g).as_str(), action_left(g)), ("It's locked.", true));
    run(g, r#"give_item_to("Friend", "key", 1)"#, 5);
    assert_eq!(use_door(g), "ok");
    assert!(until(g, 200, |g| door_is(g) == "open"), "{} {:?}", door_is(g), list(g, "toasts"));
    assert!(field(g, "combat").contains(":Friend:") && !action_left(g), "{}", field(g, "combat"));
}
