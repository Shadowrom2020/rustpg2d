//! Alchemist's fire as a flask that bursts (`Weapon::burst_save`: an attack roll, then a Dexterity save for half and no fire), things
//! of cloth and wood on fire (`runtime/burning.rs`: struck in a fight, lit by a flask, by spells and by a fire elemental's aura, burning
//! down once a round in a fight and outside one, put out by water and by hand, saved and loaded), and *Counterspell* against a spell
//! being readied. The items, spells and blocks are the example's and the starter library's own.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::objects::Material;
use rustpg_engine::srd::{Abilities, Ability, DamageType, StatSpell, StatSpellcasting};

use crate::common::{field, frames, until, Scratch};
use crate::curses_and_ways::lines;
use crate::enemies_and_slots::cast;
use crate::failed_saves::{alone, log, on_gob, stats};
use crate::follow_ups::library;
use crate::monster_tricks::held;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_with, row_of};
use crate::testroom::{self, list, press, put, run};

fn start(name: &str) -> bool {
    crate::common::start(&format!("burning_things::{name}"), 640, 360, 1.0 / 20.0)
}

/// Crates of the project for these tests: `wood_t` (40 hit points), `stone_t` (stone), `thick_t` (wood, a threshold of 5).
pub(crate) fn things(p: &mut Project) {
    let like = p.db.prop("crate").expect("the example's crate").clone();
    for (id, material, hp, threshold) in [("wood_t", Material::Wood, 40, 0), ("stone_t", Material::Stone, 40, 0), ("thick_t", Material::Wood, 40, 5)] {
        let mut d = like.clone();
        d.id = id.into();
        let o = d.object.as_mut().expect("a crate is an object");
        (o.material, o.hp, o.threshold, o.ac) = (material, hp, threshold, 1);
        d.container = None;
        p.db.props.push(d);
    }
    p.db.reindex();
}

/// The test room of `spell_pieces` with `props` (definition, name, tile) in it.
pub(crate) fn room(tmp: &Scratch, class: &str, level: u32, spells: &[&str], props: &[(&str, &str, i32, i32)], tweak: impl FnOnce(&mut Project)) -> Game {
    let mut game = room_with(tmp, class, level, spells, 900, |p| {
        held(p);
        things(p);
        let mut m = p.load_map("spellroom").expect("the room");
        for (def, name, x, y) in props {
            put(&mut m, EntityKind::Prop, def, name, *x, *y);
        }
        p.save_map(&m).unwrap();
        tweak(p);
    });
    my_turn(&mut game);
    game
}

/// The hero takes a flask of alchemist's fire in hand.
fn flask(g: &mut Game) {
    in_hand(g, "alchemists-fire-flask");
}

pub(crate) fn in_hand(g: &mut Game, item: &str) {
    g.console_command(&format!(r#"give_item("{item}", 1); equip("player", "{item}")"#));
    frames(g, 3);
    assert_eq!(held_item(g), item);
}

pub(crate) fn held_item(g: &Game) -> String {
    g.world.hero.equipment.weapon.as_ref().map_or(String::new(), |s| s.item.clone())
}

pub(crate) fn gob(g: &Game) -> i32 {
    g.named_entity_hp("Gob").unwrap()
}

/// Hit points of the prop `name` (whole: `whole`), as `objects=` has them.
pub(crate) fn left(g: &Game, name: &str, whole: i32) -> i32 {
    list(g, "objects").iter().find_map(|o| o.strip_prefix(&format!("{name}:"))?.split('/').next()?.parse().ok()).unwrap_or(whole)
}

pub(crate) fn on_fire(g: &Game, name: &str) -> bool {
    list(g, "burning").iter().any(|b| b.starts_with(&format!("{name}@")))
}

/// Sets `name` on tile `x`, `y` alight with flasks (a throw may miss on a one).
fn light(g: &mut Game, name: &str, x: i32, y: i32) {
    for _ in 0..4 {
        flask(g);
        assert_eq!(g.turn_command(&format!("attack {x} {y}")), "ok", "{}", log(g));
        frames(g, 3);
        if on_fire(g, name) {
            return;
        }
        next_turn(g);
    }
    panic!("{name} doesn't burn: {}", log(g));
}

#[test]
fn a_flask_hits_and_a_dexterity_save_halves_it() {
    if !start("a_flask_hits_and_a_dexterity_save_halves_it") {
        return;
    }
    // (The scores of the goblin's Dexterity: 1 seldom meets the DC of 12, 8 + 1 + 3; 30 always does but on a one's 11.)
    let mut saves = [0, 0];
    for dex in [1, 30] {
        let tmp = Scratch::new("flask");
        let mut game = room(&tmp, "fighter", 5, &[], &[], |p| stats(p, "goblin", |s| s.abilities = Abilities([1, dex, 1, 1, 1, 1])));
        let g = &mut game;
        let (mut seen, mut hits) = (Vec::new(), 0);
        for _ in 0..12 {
            // (It burnt at the start of its turn: only what the throw itself does counts.)
            flask(g);
            let (before, burnt, said) = (gob(g), on_gob(g).contains("urning"), lines(g, &["DEX"]).len());
            // A plain attack throws it, at whatever distance: it is no club.
            assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
            frames(g, 3);
            assert_eq!(held_item(g), "", "it shatters, hit or miss");
            let dealt = before - gob(g);
            if dealt == 0 && lines(g, &["DEX"]).len() == said {
                assert!(burnt || !on_gob(g).contains("urning"));
            } else {
                hits += 1;
                let line = lines(g, &["DEX"]).pop().expect("the save is said");
                let saved = line.contains("saved");
                assert!(line.contains("/12"), "8 + 1 + 3: {line}");
                saves[saved as usize] += 1;
                if !saved {
                    assert!((1..=8).contains(&dealt), "{dealt} {line}");
                    assert!(on_gob(g).contains("urning"), "{} {}", npc_effects(g), log(g));
                } else {
                    // Half of 1d4 (of 2d4 on a critical hit), rounded down.
                    assert!((0..=4).contains(&dealt), "{dealt} {line}");
                    assert_eq!(on_gob(g).contains("urning"), burnt, "no fire: {} {}", npc_effects(g), log(g));
                }
                seen.push(dealt);
            }
            next_turn(g);
        }
        assert!(hits >= 9, "against AC 1: {hits} {}", log(g));
        // The dice alone, no Strength of +3 on them.
        assert!(seen.iter().min() < Some(&4), "{seen:?}");
    }
    assert!(saves[0] >= 3 && saves[1] >= 3, "failed and passed: {saves:?}");
}

#[test]
fn a_flask_that_misses_does_nothing() {
    if !start("a_flask_that_misses_does_nothing") {
        return;
    }
    let tmp = Scratch::new("flask_miss");
    let mut game = room(&tmp, "fighter", 5, &[], &[], |p| stats(p, "goblin", |s| s.ac = 60));
    let g = &mut game;
    let mut misses = 0;
    for _ in 0..4 {
        flask(g);
        let before = gob(g);
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 3);
        // (A natural 20 hits whatever the armor class.)
        if lines(g, &["DEX"]).is_empty() {
            assert_eq!(gob(g), before);
            assert!(!on_gob(g).contains("urning") && held_item(g).is_empty(), "{}", log(g));
            misses += 1;
        } else {
            break;
        }
        next_turn(g);
    }
    assert!(misses > 0, "{}", log(g));
}

#[test]
fn a_vial_of_acid_hits_and_a_dexterity_save_halves_it() {
    if !start("a_vial_of_acid_hits_and_a_dexterity_save_halves_it") {
        return;
    }
    // Failed and passed: how much each did, 2d6 or half of it (twice the dice on a critical hit).
    let mut done: [Vec<i32>; 2] = Default::default();
    for dex in [1, 30] {
        let tmp = Scratch::new("acid_vial");
        let props = [("wood_t", "box", 5, 4), ("stone_t", "urn", 3, 3)];
        let mut game = room(&tmp, "fighter", 5, &[], &props, |p| stats(p, "goblin", |s| s.abilities = Abilities([1, dex, 1, 1, 1, 1])));
        let g = &mut game;
        for _ in 0..10 {
            in_hand(g, "acid-vial");
            let before = gob(g);
            assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
            frames(g, 3);
            assert_eq!(held_item(g), "", "it shatters, hit or miss");
            let dealt = before - gob(g);
            // (The save is the log's last line; none = a miss.)
            let line = g.turn_command("log 1");
            if !line.contains("DEX") {
                assert_eq!(dealt, 0, "a miss: {}", log(g));
            } else {
                assert!(line.contains("/12"), "8 + 1 + 3: {line}");
                let saved = line.contains("saved");
                assert!(if saved { (1..=12).contains(&dealt) } else { (2..=24).contains(&dealt) }, "{dealt} {line}");
                assert!(!on_gob(g).contains("urning"), "acid lights nothing");
                done[saved as usize].push(dealt);
            }
            next_turn(g);
        }
        // Objects make no save, and take all of it, wood or stone; it doesn't burn.
        for (name, at) in [("box", "5 4"), ("urn", "3 3")] {
            for _ in 0..3 {
                in_hand(g, "acid-vial");
                assert_eq!(g.turn_command(&format!("attack {at}")), "ok", "{}", log(g));
                assert!(!g.turn_command("log 1").contains("DEX"), "{}", log(g));
                next_turn(g);
            }
            assert!(left(g, name, 40) <= 36 && !on_fire(g, name), "{} {}", left(g, name, 40), log(g));
        }
    }
    let mean = |v: &[i32]| v.iter().sum::<i32>() as f32 / v.len() as f32;
    assert!(done.iter().all(|v| v.len() >= 5), "{done:?}");
    assert!(mean(&done[0]) > 1.4 * mean(&done[1]), "{done:?}");
}

#[test]
fn a_vial_of_acid_that_misses_does_nothing() {
    if !start("a_vial_of_acid_that_misses_does_nothing") {
        return;
    }
    let tmp = Scratch::new("acid_miss");
    let mut game = room(&tmp, "fighter", 5, &[], &[], |p| stats(p, "goblin", |s| s.ac = 60));
    let g = &mut game;
    in_hand(g, "acid-vial");
    let before = gob(g);
    assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
    frames(g, 3);
    assert!(!lines(g, &["miss"]).is_empty() && lines(g, &["DEX"]).is_empty(), "{}", log(g));
    assert_eq!((gob(g), held_item(g).as_str()), (before, ""));
}

#[test]
fn rain_puts_out_what_burns_after_a_round() {
    if !start("rain_puts_out_what_burns_after_a_round") {
        return;
    }
    let tmp = Scratch::new("rain_fight");
    let mut game = room(&tmp, "fighter", 5, &[], &[("wood_t", "box", 5, 4)], |p| stats(p, "goblin", |s| s.abilities = Abilities([1; 6])));
    let g = &mut game;
    // Snow puts out nothing.
    g.console_command(r#"set_weather("snow", 1.0)"#);
    light(g, "box", 5, 4);
    for _ in 0..6 {
        next_turn(g);
        flask(g);
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 3);
        if on_gob(g).contains("urning") {
            break;
        }
    }
    next_turn(g);
    assert!(on_fire(g, "box") && on_gob(g).contains("urning"), "{}", log(g));
    // Rain, however light: the fire does its damage once more and is out, on the creature as its turn begins, on the thing at the round's end.
    g.console_command(r#"set_weather("rain", 0.1)"#);
    frames(g, 3);
    assert!(field(g, "weather").starts_with("rain:0.10"));
    assert!(on_fire(g, "box") && on_gob(g).contains("urning"), "not before the round is over");
    let (thing, foe) = (left(g, "box", 40), gob(g));
    next_turn(g);
    assert!(!on_fire(g, "box") && !on_gob(g).contains("urning"), "{:?} {} {}", list(g, "burning"), npc_effects(g), log(g));
    assert!((1..=4).contains(&(thing - left(g, "box", 40))) && (1..=4).contains(&(foe - gob(g))), "{}", log(g));
    assert_eq!(lines(g, &["the rain puts out the fire"]).len(), 2, "{}", log(g));
    let kept = (left(g, "box", 40), gob(g));
    next_turn(g);
    assert_eq!((left(g, "box", 40), gob(g)), kept);
}

#[test]
fn rain_puts_out_fires_outside_a_fight_but_not_indoors() {
    if !start("rain_puts_out_fires_outside_a_fight_but_not_indoors") {
        return;
    }
    for inside in [false, true] {
        let tmp = Scratch::new("rain_calm");
        let map = |m: &mut Map| {
            put(m, EntityKind::Prop, "wood_t", "box", 7, 6);
            m.weather = rustpg_engine::map::Weather { kind: rustpg_engine::map::WeatherKind::Rain, intensity: 0.5 };
            if inside {
                m.lighting.mode = rustpg_engine::map::LightMode::Indoors;
            }
        };
        let mut game = testroom::open(&tmp, "rainroom", 26, (4, 6), map, |p| {
            things(p);
            p.config.day_minutes = 0.0;
        });
        let g = &mut game;
        run(g, r#"face("player", "right")"#, 3);
        for _ in 0..5 {
            flask(g);
            press(g, KeyCode::X);
            frames(g, 20);
            if on_fire(g, "box") {
                break;
            }
        }
        assert!(on_fire(g, "box"), "it can be lit in the rain: {}", g.status());
        let first = left(g, "box", 40);
        rustpg_engine::srd::conditions::apply_buff(&mut g.world.hero.effects, rustpg_engine::srd::conditions::Buff::Burning, 0.0, "t_fire");
        assert!(rustpg_engine::srd::conditions::burning(&g.world.hero.effects));
        // Six seconds: once 1d4.
        assert!(until(g, 130, |g| left(g, "box", 40) < first), "{}", g.status());
        assert_eq!(on_fire(g, "box"), inside, "{:?}", list(g, "burning"));
        assert!(until(g, 30, |g| !rustpg_engine::srd::conditions::burning(&g.world.hero.effects)), "within a round");
        let second = left(g, "box", 40);
        frames(g, 130);
        assert_eq!(left(g, "box", 40) < second, inside);
    }
}

#[test]
fn a_crate_burns_down_in_a_fight() {
    if !start("a_crate_burns_down_in_a_fight") {
        return;
    }
    let tmp = Scratch::new("crate_fight");
    let mut game = room(&tmp, "fighter", 1, &[], &[("wood_t", "box", 5, 4), ("stone_t", "urn", 3, 3), ("thick_t", "gate", 2, 3), ("wood_t", "beside", 6, 4)], |_| {});
    let g = &mut game;
    // A bare tile is nothing to attack.
    assert_eq!(g.turn_command("attack 14 1"), "No one there");
    light(g, "box", 5, 4);
    let hurt = left(g, "box", 40);
    assert!((32..=39).contains(&hurt), "the flask's own damage, no save: {hurt} {}", log(g));
    assert!(!lines(g, &["starts burning"]).is_empty(), "{}", log(g));
    // Once a round, 1d4.
    let mut last = hurt;
    let mut rounds = 0;
    while on_fire(g, "box") {
        next_turn(g);
        let now = left(g, "box", 40);
        assert!((1..=4).contains(&(last - now)), "{last} {now} {}", log(g));
        assert_eq!(left(g, "beside", 40), 40, "a fire doesn't go from one to the next");
        assert!(!on_fire(g, "beside"));
        last = now;
        rounds += 1;
        assert!(rounds < 45, "{last}");
    }
    assert!(rounds >= 8, "{rounds}");
    assert_eq!(last, 0);
    assert!(list(g, "props").iter().any(|p| p == "wood_t:broken@5,4"), "broken as by blows: {:?}", list(g, "props"));
    // Stone is hit and doesn't burn; nor does wood too thick for a fire's 1d4 to harm.
    for (name, x) in [("urn", 3), ("gate", 2)] {
        for _ in 0..3 {
            flask(g);
            assert_eq!(g.turn_command(&format!("attack {x} 3")), "ok", "{}", log(g));
            next_turn(g);
            assert!(!on_fire(g, name), "{}", log(g));
        }
    }
    assert!(left(g, "urn", 40) < 40, "{}", log(g));
    // A blow at a thing: the weapon's own attack, only within its reach.
    g.console_command(r#"give_item("longsword", 1); equip("player", "longsword")"#);
    frames(g, 3);
    assert_eq!(g.turn_command("attack 6 4"), "Out of reach");
    assert_eq!(left(g, "beside", 40), 40);
}

#[test]
fn a_crate_burns_down_outside_a_fight_and_is_saved_burning() {
    if !start("a_crate_burns_down_outside_a_fight_and_is_saved_burning") {
        return;
    }
    let tmp = Scratch::new("crate_calm");
    let map = |m: &mut Map| {
        put(m, EntityKind::Prop, "wood_t", "box", 7, 6);
        put(m, EntityKind::Prop, "chest", "chest", 12, 6);
        put(m, EntityKind::Prop, "wood_t", "other", 7, 9);
        put(m, EntityKind::Prop, "wood_t", "float", 20, 6);
        let water = m.material_value("water").unwrap();
        m.ground.paint_rect((19.0 * 32.0, 5.0 * 32.0), (22.0 * 32.0, 8.0 * 32.0), water);
    };
    let mut game = testroom::open(&tmp, "fireroom", 26, (4, 6), map, |p| {
        things(p);
        p.config.day_minutes = 0.0;
    });
    let g = &mut game;
    // X throws the flask at the crate ahead, 15 feet away.
    let toss = |g: &mut Game, name: &str| {
        for _ in 0..5 {
            flask(g);
            press(g, KeyCode::X);
            frames(g, 30);
            assert_eq!(held_item(g), "", "thrown");
            if on_fire(g, name) {
                return;
            }
        }
        panic!("{name} doesn't burn: {}", g.status());
    };
    run(g, r#"face("player", "right")"#, 3);
    toss(g, "box");
    // 1d4 every six seconds of play.
    let first = left(g, "box", 40);
    assert!(until(g, 130, |g| left(g, "box", 40) < first), "{}", g.status());
    let second = left(g, "box", 40);
    assert!((1..=4).contains(&(first - second)));
    frames(g, 100);
    assert_eq!(left(g, "box", 40), second, "not before six seconds are over");
    // A save made while it burns loads it burning, with what it has lost.
    g.save_game("fire").expect("saved");
    run(g, r#"damage_prop("box", 500)"#, 5);
    assert!(!on_fire(g, "box"), "broken, it burns no more");
    g.load_game("fire").expect("loaded");
    assert!(until(g, 200, |g| field(g, "map") == "fireroom" && !g.fading()));
    assert!(on_fire(g, "box") && left(g, "box", 40) <= second, "{:?} {:?}", list(g, "burning"), list(g, "objects"));
    assert!(until(g, 130, |g| left(g, "box", 40) < second), "{}", g.status());
    // Water: rain over it puts it out, and it burns no further.
    run(g, "douse(7.5, 6.5, 2)", 3);
    assert!(!on_fire(g, "box"), "{:?}", list(g, "burning"));
    let kept = left(g, "box", 40);
    frames(g, 260);
    assert_eq!(left(g, "box", 40), kept);
    // By hand: E at what burns.
    toss(g, "box");
    run(g, r#"place("player", 6, 6)"#, 3);
    run(g, r#"face("player", "right")"#, 3);
    press(g, KeyCode::E);
    frames(g, 5);
    assert!(!on_fire(g, "box"), "{:?}", list(g, "burning"));
    assert!(!on_fire(g, "other"));
    // An hour's rest burns a chest down: it stands open, and its things can be taken.
    run(g, r#"place("player", 9, 6)"#, 3);
    run(g, r#"face("player", "right")"#, 3);
    // (Its ten hit points: a flask may break it by itself on the way.)
    toss(g, "chest");
    run(g, "short_rest()", 20);
    assert!(until(g, 400, |g| !on_fire(g, "chest")), "{:?}", list(g, "burning"));
    assert_eq!(left(g, "chest", 10), 0, "{:?}", list(g, "objects"));
    assert!(list(g, "props").iter().any(|p| p.starts_with("chest:open@")), "{:?}", list(g, "props"));
    // What stands in water doesn't catch fire.
    run(g, r#"place("player", 18, 6)"#, 3);
    run(g, r#"face("player", "right")"#, 3);
    flask(g);
    press(g, KeyCode::X);
    frames(g, 30);
    assert!(held_item(g).is_empty() && !on_fire(g, "float"), "{:?}", list(g, "burning"));
    // Nothing ahead: the flask stays in the hand.
    run(g, r#"face("player", "up")"#, 3);
    flask(g);
    press(g, KeyCode::X);
    frames(g, 30);
    assert_eq!(held_item(g), "alchemists-fire-flask");
}

#[test]
fn spells_light_what_can_burn_and_water_puts_it_out() {
    if !start("spells_light_what_can_burn_and_water_puts_it_out") {
        return;
    }
    let spells = ["fire-bolt", "fireball", "burning-hands", "flaming-sphere", "meteor-swarm", "create-or-destroy-water", "sleet-storm", "scorching-ray"];
    let tmp = Scratch::new("spells_light");
    let props = [("wood_t", "box", 6, 3), ("stone_t", "urn", 7, 3), ("wood_t", "far", 14, 10)];
    let mut game = room(&tmp, "wizard", 20, &spells, &props, |p| {
        p.db.spells.iter_mut().for_each(|s| s.classes.push("wizard".into()));
        // (Two rounds of a fire's damage leave them standing.)
        p.db.props.iter_mut().filter(|d| d.id.ends_with("_t")).for_each(|d| d.object.as_mut().unwrap().hp = 900);
    });
    let g = &mut game;
    let fresh = |g: &mut Game| {
        next_turn(g);
        g.world.hero.slots_spent = [0; 9];
    };
    // Fire Bolt at the crate itself: "a creature or an object".
    for _ in 0..4 {
        cast(g, "fire-bolt 6 3");
        if on_fire(g, "box") {
            break;
        }
        fresh(g);
    }
    assert!(on_fire(g, "box") && left(g, "box", 900) < 900, "{}", log(g));
    fresh(g);
    // Scorching Ray's text knows no object.
    assert_ne!(g.turn_command("cast scorching-ray 6 3"), "ok");
    // Rain puts it out.
    cast(g, "create-or-destroy-water 6 3 mode Rain");
    assert!(!on_fire(g, "box"), "{}", log(g));
    fresh(g);
    // Fireball lights it and does no damage to it; stone and what stands outside don't burn.
    let before = left(g, "box", 900);
    cast(g, "fireball 9 3");
    assert!(on_fire(g, "box") && !on_fire(g, "urn") && !on_fire(g, "far"), "{:?} {}", list(g, "burning"), log(g));
    assert_eq!((left(g, "box", 900), left(g, "urn", 900)), (before, 900));
    fresh(g);
    // Sleet Storm: "exposed flames in the area are doused".
    cast(g, "sleet-storm 8 3");
    assert!(!on_fire(g, "box"), "{}", log(g));
    fresh(g);
    // Flaming Sphere: what it is rolled against.
    cast(g, "flaming-sphere 8 5");
    assert!(!on_fire(g, "box"), "{}", log(g));
    fresh(g);
    assert_eq!(g.turn_command("cast flaming-sphere 6 3 slot 0"), "ok", "{}", log(g));
    frames(g, 3);
    assert!(on_fire(g, "box"), "{} {}", field(g, "areas"), log(g));
    // Somebody beside it puts it out with Help, an action.
    assert_eq!(g.turn_command("help 6 3"), "Out of reach");
    fresh(g);
    // Meteor Swarm hurts every object there, and lights what burns.
    cast(g, "meteor-swarm 10 9");
    assert!(on_fire(g, "far") && left(g, "far", 900) <= 860, "{:?} {}", list(g, "objects"), log(g));
    assert!(left(g, "urn", 900) <= 860 && !on_fire(g, "urn"), "{:?}", list(g, "objects"));
}

#[test]
fn a_neighbour_puts_out_a_burning_thing() {
    if !start("a_neighbour_puts_out_a_burning_thing") {
        return;
    }
    let tmp = Scratch::new("put_out");
    let mut game = room(&tmp, "fighter", 1, &[], &[("wood_t", "box", 3, 5)], |_| {});
    let g = &mut game;
    light(g, "box", 3, 5);
    // (The throw was the action.)
    assert_eq!(g.turn_command("help 3 5"), "Action used");
    next_turn(g);
    assert_eq!(g.turn_command("help 3 5"), "ok", "{}", log(g));
    assert!(!on_fire(g, "box"), "{}", log(g));
    let kept = left(g, "box", 40);
    assert_ne!(g.turn_command("attack Gob"), "ok", "it was the action: {}", log(g));
    next_turn(g);
    assert_eq!(left(g, "box", 40), kept);
}

#[test]
fn a_fire_elemental_lights_the_things_around_it() {
    if !start("a_fire_elemental_lights_the_things_around_it") {
        return;
    }
    // "At the end of each of the elemental's turns … Creatures and flammable objects in the Emanation start burning": the goblin has its aura.
    let tmp = Scratch::new("aura_things");
    let props = [("wood_t", "near", 5, 5), ("stone_t", "urn", 5, 7), ("wood_t", "far", 12, 10)];
    let mut game = room(&tmp, "fighter", 5, &[], &props, |p| {
        let auras = library("fire-elemental").auras;
        assert!(!auras.is_empty());
        stats(p, "goblin", |s| (s.auras, s.speed_ft) = (auras.clone(), 0));
    });
    let g = &mut game;
    next_turn(g);
    assert!(on_fire(g, "near") && !on_fire(g, "urn") && !on_fire(g, "far"), "{:?} {}", list(g, "burning"), log(g));
}

/// The goblin knows Counterspell, `dc` against it.
fn counterer(p: &mut Project, dc: i32) {
    let magic = StatSpellcasting { ability: Ability::Int, dc, attack: 5, spells: vec![StatSpell { spell: "counterspell".into(), level: 3, innate: true, per_day: 3, ..Default::default() }], ..Default::default() };
    stats(p, "goblin", |s| (s.spellcasting, s.speed_ft, s.attacks) = (Some(magic.clone()), 0, Vec::new()));
}

#[test]
fn a_spell_being_readied_can_be_countered() {
    if !start("a_spell_being_readied_can_be_countered") {
        return;
    }
    let ready = |g: &mut Game, what: &str| {
        assert_eq!(g.turn_command("action ready"), "ok", "{}", log(g));
        let k = row_of(g, what);
        let said = g.turn_command(&format!("pick {k}"));
        frames(g, 3);
        said
    };
    let spent = |g: &Game| g.world.hero.slots_spent.iter().map(|n| *n as i32).sum::<i32>();
    // (A Constitution save against 60 always fails, against 1 never; the hero has 30 in it.)
    for (dc, countered) in [(60, true), (1, false)] {
        let tmp = Scratch::new("counter_ready");
        let mut game = room(&tmp, "wizard", 9, &["scorching-ray", "fire-bolt", "hold-person"], &[], |p| {
            alone(p);
            counterer(p, dc);
        });
        let g = &mut game;
        assert_eq!(ready(g, "Scorching Ray"), "ok", "{}", log(g));
        assert_eq!(lines(g, &["is countered"]).len(), countered as usize, "{}", log(g));
        assert_eq!(field(g, "concentration") == "-", countered, "nothing is held: {} {}", field(g, "concentration"), log(g));
        // The action is gone; the slot came back.
        assert_eq!(spent(g), !countered as i32, "{:?}", g.world.hero.slots_spent);
        assert_eq!(g.turn_command("cast fire-bolt Gob"), "Action used", "{}", log(g));
        next_turn(g);
        // (Not countered, it goes at the goblin when that stirs.)
        assert!(!countered || lines(g, &["(readied)"]).is_empty(), "nothing was readied: {}", log(g));
        // The same for a spell cast: what the slot does is the same.
        g.world.hero.slots_spent = [0; 9];
        cast(g, "scorching-ray Gob");
        assert_eq!((lines(g, &["is countered"]).len(), spent(g)), if countered { (2, 0) } else { (0, 1) }, "{}", log(g));
        next_turn(g);
        // A cantrip isn't worth its Counterspell, as when it is cast.
        assert_eq!(ready(g, "Fire Bolt"), "ok", "{}", log(g));
        assert_ne!(field(g, "concentration"), "-", "{}", log(g));
    }
    // What the caster concentrates on goes on when the readying is countered, as for any countered spell; and where the goblin can't
    // see the caster, nothing is countered.
    let tmp = Scratch::new("counter_blind");
    let mut game = room(&tmp, "wizard", 9, &["scorching-ray"], &[], |p| {
        alone(p);
        counterer(p, 60);
    });
    let g = &mut game;
    g.console_command(r#"apply_condition("Gob", "blinded", 600)"#);
    frames(g, 5);
    assert!(on_gob(g).contains("blinded"), "{}", npc_effects(g));
    assert_eq!(ready(g, "Scorching Ray"), "ok", "{}", log(g));
    assert_ne!(field(g, "concentration"), "-", "{}", log(g));
    assert_eq!(spent(g), 1);
}

#[test]
fn the_fire_spells_of_the_projects_say_so() {
    // SRD 5.2.1's own list: the spells whose text sets flammable objects alight.
    let want = ["burning-hands", "delayed-blast-fireball", "fire-bolt", "fire-storm", "fireball", "flaming-sphere", "meteor-swarm"];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for dir in ["assets/starter_library", "example_project"] {
        let spells: Vec<rustpg_engine::skills::SpellDef> = ron::from_str(&std::fs::read_to_string(root.join(dir).join("defs/spells.ron")).unwrap()).unwrap();
        let mut found: Vec<&str> = spells.iter().filter(|s| s.ignites().is_some()).map(|s| s.id.as_str()).collect();
        found.sort_unstable();
        assert_eq!(found, want, "{dir}");
        assert_eq!(spells.iter().filter(|s| s.ignites() == Some(true)).map(|s| s.id.as_str()).collect::<Vec<_>>(), ["meteor-swarm"], "{dir}");
        let items: Vec<rustpg_engine::defs::ItemDef> = ron::from_str(&std::fs::read_to_string(root.join(dir).join("defs/items.ron")).unwrap()).unwrap();
        let bursts: Vec<_> = items.iter().filter(|i| i.weapon.as_ref().is_some_and(|w| w.burst_save.is_some())).collect();
        let told: Vec<_> = bursts.iter().map(|i| (i.id.as_str(), i.weapon.as_ref().unwrap())).map(|(id, w)| (id, w.burst_save, w.dice.as_str(), w.damage_type)).collect();
        let want = [("acid-vial", Some(Ability::Dex), "2d6", Some(DamageType::Acid)), ("alchemists-fire-flask", Some(Ability::Dex), "1d4", Some(DamageType::Fire)), ("holy-water-flask", Some(Ability::Dex), "2d8", Some(DamageType::Radiant))];
        assert_eq!(told, want, "{dir}");
        let harms: Vec<_> = items.iter().filter_map(|i| i.weapon.as_ref().filter(|w| !w.harms.is_empty()).map(|w| (i.id.as_str(), w.harms.join(" ")))).collect();
        assert_eq!(harms, [("holy-water-flask", "fiend undead".to_string())], "{dir}");
    }
}
