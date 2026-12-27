//! What happens around a creature by itself (SRD 5.2.1, `StatBlock::auras`): what bursts when it dies, on whom, once, and what a
//! save halves; auras at the end of its turn, at the start or the end of another's and on whoever comes in, once a turn; which end
//! with it, or while it can't act; villagers who stand by. The blocks are the starter library's own where one has the thing.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::statblock::StatAttack;
use rustpg_engine::srd::{Abilities, AuraWhen, Size, Speeds, StatAura, StatBlock};

use crate::areas_and_counts::{companion_hp, meadow, meadow_on, saves};
use crate::common::{example_copy, field, frames, until, Scratch};
use crate::failed_saves::{alone, gobs_attack, hero, log, stats, two_dice};
use crate::follow_ups::library;
use crate::spell_pieces::{my_turn, npc_effects, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("bursts_and_auras::{name}"), 640, 360, 1.0 / 20.0)
}

/// The block of `id` that only stands there: its auras, one blow that never lands (without one it would shoot the goblin's bow), no action. Of
/// one tile, and too weak to wrestle.
fn quiet(id: &str) -> StatBlock {
    let b = library(id);
    assert!(!b.auras.is_empty(), "{id}");
    let nudge = StatAttack { name: "Nudge".into(), bonus: -50, dice: "0".into(), reach_ft: 5, ..Default::default() };
    StatBlock { attacks: vec![nudge], multiattack: 0, multiattack_of: vec![], actions: vec![], legendary: vec![], legendary_points: 0, legendary_resistance: 0, size: Size::Medium, speeds: Speeds { fly: 0, ..b.speeds }, abilities: Abilities([1; 6]), ..b }
}

fn with(id: &str, change: impl Fn(&mut StatAura)) -> StatBlock {
    let mut b = quiet(id);
    b.auras.iter_mut().for_each(change);
    b
}

/// The hero ends the turn, kit and fen pass theirs, and the hero's next one comes.
fn next_turn(g: &mut Game) {
    assert_eq!(g.turn_command("end"), "ok");
    pass(g);
}

fn pass(g: &mut Game) {
    for _ in 0..4 {
        frames(g, 2);
        assert!(until(g, 2000, |g| ["player", "kit", "fen"].iter().any(|w| field(g, "combat").split(':').nth(1) == Some(w))), "{} {}", field(g, "combat"), log(g));
        if field(g, "combat").split(':').nth(1) == Some("player") {
            return;
        }
        g.turn_command("end");
    }
    panic!("the hero's turn: {}", field(g, "combat"));
}

fn hp(g: &Game) -> i32 {
    g.world.hero.hp.unwrap()
}

/// Everyone hostile on tile `x`, `y` is dealt more than it has.
fn kill(g: &mut Game, x: i32, y: i32) {
    g.console_command(&format!("damage_area({x}.5, {y}.9, 0.5, 5000)"));
    frames(g, 3);
}

/// A meadow without a fight: the hero at 3,6 and `who` (a definition, a name, a tile) on it.
fn quiet_meadow(tmp: &Scratch, who: &[(&str, &str, i32, i32)], tweak: impl Fn(&mut Project)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("meadow", 30, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (30.0 * 32.0, 14.0 * 32.0), grass);
    for (def, name, x, y) in who {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, *x as f32 * 32.0 + 16.0, *y as f32 * 32.0 + 31.0);
        e.name = name.to_string();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/meadow.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    std::fs::write(root.join("saves/start.ron"), "(version: 4, place: (map: \"meadow\", pos: (112.0, 208.0), facing: Right), clock: (day: 1, hour: 12.0))").unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    tweak(&mut project);
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "meadow" && !g.fading()), "the meadow: {}", game.status());
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    frames(&mut game, 1);
    game
}

/// The hit points of the character `name` (`-1`: gone).
fn npc_hp(g: &Game, name: &str) -> i32 {
    g.named_entity_hp(name).unwrap_or(-1)
}

#[test]
fn a_burst_hurts_those_near_and_a_save_halves_it() {
    if !start("a_burst_hurts_those_near_and_a_save_halves_it") {
        return;
    }
    // The magma mephit's: "each creature in a 5-foot Emanation": the hero beside it, kit at its corner, fen three tiles off.
    for (dc, hurt) in [(99, 20), (-50, 10)] {
        let tmp = Scratch::new("burst");
        let beast = with("magma-mephit", |a| (a.does.dc, a.does.dice) = (dc, "20".into()));
        let mut game = meadow(&tmp, (13, 6), [(15, 7), (17, 6)], &beast);
        let g = &mut game;
        my_turn(g);
        assert_eq!((hp(g), companion_hp(g, "kit")), (1000, 100), "nothing before it dies: {}", log(g));
        kill(g, 14, 6);
        // (Once: twice would be twice as much. The fight is over with it, and its log.)
        assert_eq!((1000 - hp(g), 100 - companion_hp(g, "kit"), companion_hp(g, "fen")), (hurt, hurt, 100), "DC {dc}");
        assert!(until(g, 100, |g| field(g, "combat") == "off"));
    }
}

#[test]
fn a_burst_sets_off_another_and_nobody_dies_twice() {
    if !start("a_burst_sets_off_another_and_nobody_dies_twice") {
        return;
    }
    let burst = with("magmin", |a| (a.does.dc, a.does.dice) = (99, "9".into())).auras;
    let tmp = Scratch::new("burst_chain");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        alone(p);
        stats(p, "giant-rat", |s| (s.hp, s.auras) = (5, burst.clone()));
    });
    let g = &mut game;
    my_turn(g);
    let full = hp(g);
    kill(g, 10, 6);
    let l = log(g);
    assert_eq!((l.matches(": Death Burst").count(), l.matches("Rat dies").count()), (2, 2), "{l}");
    assert_eq!(hp(g), full, "ten feet off at least: {l}");
    assert!(field(g, "combat") != "off", "the goblin is still there");

    // One that dies on its own turn has ended it.
    let tmp = Scratch::new("burst_own_turn");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        alone(p);
        stats(p, "giant-rat", |s| s.hp = 5);
    });
    let g = &mut game;
    my_turn(g);
    g.turn_command("end");
    assert!(until(g, 4000, |g| field(g, "combat").split(':').nth(1).is_some_and(|w| w.starts_with("Rat"))), "a rat's turn: {}", field(g, "combat"));
    let who = field(g, "combat").split(':').nth(1).unwrap().to_string();
    let at = g.named_entity_tile(&who).unwrap();
    kill(g, at.0 as i32, at.1 as i32);
    assert_eq!(npc_hp(g, &who), -1, "{}", log(g));
    my_turn(g);

    // A script that ends them all, and a creature that is only knocked out: nothing bursts.
    let tmp = Scratch::new("burst_script");
    let mut game = meadow(&tmp, (13, 6), [(15, 7), (17, 6)], &quiet("magmin"));
    let g = &mut game;
    my_turn(g);
    g.console_command("defeat_enemies()");
    frames(g, 5);
    assert_eq!((hp(g), field(g, "combat").as_str()), (1000, "off"), "{}", log(g));
}

#[test]
fn who_strikes_down_what_bursts_may_fall_with_it() {
    if !start("who_strikes_down_what_bursts_may_fall_with_it") {
        return;
    }
    let burst = with("magmin", |a| (a.does.dc, a.does.dice) = (99, "9".into())).auras;
    let tmp = Scratch::new("burst_falls");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        alone(p);
        stats(p, "goblin", |s| (s.hp, s.ac, s.auras, s.speed_ft) = (1, 1, burst.clone(), 0));
        stats(p, "giant-rat", |s| (s.speed_ft, s.attacks) = (1, vec![]));
    });
    let g = &mut game;
    my_turn(g);
    g.world.hero.hp = Some(4);
    g.console_command("apply_condition(\"Gob\", \"paralyzed\", 60)");
    frames(g, 1);
    // Struck down by the hero's own blow: it bursts over the hero, who falls on their own turn; the rats' come, then the death save.
    for _ in 0..12 {
        if log(g).contains("Death Burst") {
            break;
        }
        g.turn_command("attack Gob");
        frames(g, 2);
        if field(g, "menu").contains("knock") || g.turn_command("menu").contains("Kill") {
            g.turn_command("pick 0");
        }
        frames(g, 2);
        if field(g, "combat").split(':').nth(1) == Some("player") && !log(g).contains("Death Burst") {
            g.turn_command("end");
            frames(g, 2);
            my_turn(g);
            g.world.hero.hp = Some(4);
        }
    }
    let l = log(g);
    assert!(l.contains("Death Burst") && l.contains("falls unconscious"), "{l}");
    g.turn_command("end");
    assert!(until(g, 400, |g| g.world.hero.hp != Some(0) || g.world.dice.rolls.iter().any(|r| r.id == "death-save")), "its next turn comes: {} {}", field(g, "combat"), log(g));
}

#[test]
fn a_burst_outside_a_fight_spares_the_villager_beside_it() {
    if !start("a_burst_outside_a_fight_spares_the_villager_beside_it") {
        return;
    }
    let burst = with("magmin", |a| (a.does.dc, a.does.dice) = (99, "9".into())).auras;
    let tmp = Scratch::new("burst_outside");
    let mut game = quiet_meadow(&tmp, &[("goblin", "Gob", 24, 6), ("goblin", "Grub", 25, 6), ("villager", "Lena", 24, 7)], |p| {
        stats(p, "goblin", |s| (s.hp, s.auras) = (30, burst.clone()));
    });
    let g = &mut game;
    assert_eq!(field(g, "combat"), "off");
    let (lena, grub) = (npc_hp(g, "Lena"), npc_hp(g, "Grub"));
    assert!(lena > 0 && grub == 30, "{lena} {grub}");
    g.console_command("damage_area(24.5, 6.9, 0.5, 5000)");
    frames(g, 2);
    assert_eq!((npc_hp(g, "Gob"), npc_hp(g, "Grub"), npc_hp(g, "Lena"), hp(g)), (-1, 21, lena, 1000), "its own kind near is hurt, the villager isn't");
}

#[test]
fn heat_burns_at_the_end_of_its_own_turn_and_ends_with_it() {
    if !start("heat_burns_at_the_end_of_its_own_turn_and_ends_with_it") {
        return;
    }
    // The azer sentinel's Fire Aura, "unless the azer has the Incapacitated condition".
    let tmp = Scratch::new("heat");
    let mut game = meadow(&tmp, (13, 6), [(15, 7), (16, 6)], &with("azer-sentinel", |a| a.does.dice = "7".into()));
    let g = &mut game;
    my_turn(g);
    assert_eq!((hp(g), companion_hp(g, "kit"), companion_hp(g, "fen")), (993, 93, 100), "{}", log(g));
    assert!(field(g, "auras").contains(":Fire_Aura:"), "{}", field(g, "auras"));
    next_turn(g);
    assert_eq!((hp(g), companion_hp(g, "kit"), companion_hp(g, "fen")), (986, 86, 100), "once a round: {}", log(g));
    g.console_command("apply_condition(\"Gob\", \"stunned\", 600)");
    frames(g, 1);
    assert_eq!(field(g, "auras"), "-", "stunned: no aura");
    next_turn(g);
    assert_eq!((hp(g), companion_hp(g, "kit")), (986, 86), "{}", log(g));
    kill(g, 14, 6);
    assert_eq!((field(g, "auras").as_str(), hp(g)), ("-", 986));

    // A fire elemental's takes "each creature": its own side too; a salamander's, "of the salamander's choice", doesn't.
    for (id, spared) in [("fire-elemental", false), ("salamander", true)] {
        let aura = with(id, |a| a.does.dice = "2".into()).auras;
        let tmp = Scratch::new("heat_side");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            alone(p);
            stats(p, "giant-rat", |s| (s.hp, s.attacks, s.speed_ft, s.initiative, s.auras) = (50, vec![], 0, Some(60), aura.clone()));
        });
        let g = &mut game;
        my_turn(g);
        assert_eq!(npc_hp(g, "RatA") == 50, spared, "{id}: {}", log(g));
    }
}

#[test]
fn a_stench_sickens_at_the_start_of_a_turn_until_it_is_withstood() {
    if !start("a_stench_sickens_at_the_start_of_a_turn_until_it_is_withstood") {
        return;
    }
    let tmp = Scratch::new("stench");
    let mut game = meadow(&tmp, (13, 6), [(15, 7), (17, 6)], &with("ghast", |a| a.does.dc = 99));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["poisoned"], "as its turn starts: {}", log(g));
    next_turn(g);
    assert_eq!(hero(g), ["poisoned"], "again: {}", log(g));
    assert_eq!(npc_effects(g).matches("fen:").count(), 0, "out of it: {}", npc_effects(g));
    let asked = saves(g, "CON");
    // Out of it: until the start of its next turn, no longer.
    assert_eq!(g.turn_command("move 9 6"), "ok");
    frames(g, 6);
    assert_eq!(hero(g), ["poisoned"]);
    next_turn(g);
    assert!(hero(g).is_empty(), "{:?} {}", hero(g), log(g));
    assert_eq!(asked + 1, saves(g, "CON"), "kit alone has made one since: {}", log(g));

    // Made once: "The target is immune to this ghast's Stench for 24 hours." A hezrou's text says nothing of the kind.
    for (id, times) in [("ghast", 1), ("hezrou", 3)] {
        let tmp = Scratch::new("stench_safe");
        let mut game = meadow(&tmp, (13, 6), [(2, 2), (2, 12)], &with(id, |a| a.does.dc = -50));
        let g = &mut game;
        my_turn(g);
        next_turn(g);
        next_turn(g);
        assert_eq!((saves(g, "CON"), hero(g).len()), (times, 0), "{id}: {}", log(g));
    }
}

#[test]
fn an_aura_takes_whoever_comes_in_or_ends_a_turn_there_once_a_turn() {
    if !start("an_aura_takes_whoever_comes_in_or_ends_a_turn_there_once_a_turn") {
        return;
    }
    // (Without the fire it sets: its 7 alone are counted.)
    let made = |when: &[AuraWhen]| with("fire-elemental", |a| (a.when, a.does.area.as_mut().unwrap().feet, a.does.dice, a.does.after) = (when.to_vec(), 5, "7".into(), Default::default()));
    let tmp = Scratch::new("enters");
    let mut game = meadow(&tmp, (11, 6), [(2, 2), (2, 12)], &made(&[AuraWhen::TurnStart, AuraWhen::Enters]));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hp(g), 1000, "{}", log(g));
    let to = |g: &mut Game, x: i32| {
        assert_eq!(g.turn_command(&format!("move {x} 6")), "ok", "to {x}: {}", log(g));
        frames(g, 8);
        hp(g)
    };
    assert_eq!(to(g, 12), 1000, "ten feet off");
    assert_eq!(to(g, 13), 993, "in: {}", log(g));
    assert_eq!(to(g, 12), 993, "out");
    assert_eq!(to(g, 13), 993, "in again, the same turn: {}", log(g));
    next_turn(g);
    assert_eq!(hp(g), 986, "its turn starts there: {}", log(g));
    assert_eq!(to(g, 12), 986);
    assert_eq!(to(g, 13), 986, "once a turn: {}", log(g));

    let tmp = Scratch::new("ends_there");
    let mut game = meadow(&tmp, (13, 6), [(2, 2), (2, 12)], &made(&[AuraWhen::TurnEnd]));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hp(g), 1000, "not at its start: {}", log(g));
    next_turn(g);
    assert_eq!(hp(g), 993, "at its end: {}", log(g));
    assert_eq!(g.turn_command("move 11 6"), "ok");
    frames(g, 8);
    next_turn(g);
    assert_eq!(hp(g), 993, "gone before: {}", log(g));
}

#[test]
fn a_gaze_takes_the_reaction_and_lasts_the_turn() {
    if !start("a_gaze_takes_the_reaction_and_lasts_the_turn") {
        return;
    }
    // The chain devil's Unnerving Gaze: one creature a round, "until the end of its turn".
    let tmp = Scratch::new("gaze");
    let mut game = meadow(&tmp, (12, 6), [(12, 8), (12, 4)], &with("chain-devil", |a| a.does.dc = 99));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["frightened"], "{}", log(g));
    assert_eq!(field(g, "auras"), "-", "its Reaction is spent");
    assert_eq!(g.turn_command("end"), "ok");
    frames(g, 2);
    assert!(hero(g).is_empty(), "over with the turn: {:?} {}", hero(g), log(g));
    assert_eq!((log(g).matches(": Unnerving Gaze").count(), npc_effects(g).contains("frightened")), (1, false), "{}", log(g));

    // The pit fiend's Fear Aura: any enemy of its, not while it is incapacitated.
    let tmp = Scratch::new("fear");
    let mut game = meadow(&tmp, (11, 6), [(2, 2), (2, 12)], &with("pit-fiend", |a| a.does.dc = 99));
    let g = &mut game;
    my_turn(g);
    assert_eq!(hero(g), ["frightened"], "{}", log(g));
    g.console_command("apply_condition(\"Gob\", \"stunned\", 600)");
    next_turn(g);
    assert!(hero(g).is_empty(), "{:?} {}", hero(g), log(g));

    // The sea hag's Vile Appearance: "any Beast or Humanoid that ... can see".
    for (blind, afraid) in [(false, true), (true, false)] {
        let tmp = Scratch::new("vile");
        let mut game = meadow(&tmp, (11, 6), [(2, 2), (2, 12)], &with("sea-hag", |a| a.does.dc = 99));
        let g = &mut game;
        my_turn(g);
        if blind {
            g.console_command("apply_condition(\"player\", \"blinded\", 600)");
        }
        next_turn(g);
        assert_eq!(hero(g).contains(&"frightened"), afraid, "blind {blind}: {}", log(g));
    }
}

#[test]
fn a_mouthers_babble_and_its_ground() {
    if !start("a_mouthers_babble_and_its_ground") {
        return;
    }
    let tmp = Scratch::new("gibbering");
    let mut game = meadow(&tmp, (11, 6), [(2, 2), (2, 12)], &with("gibbering-mouther", |a| a.does.dc = 99));
    let g = &mut game;
    // (Each turn the d8 says one of three things; the hero's turn does nothing else but end.)
    let kinds = ["confused, does nothing", "confused, wanders off", "confused, strikes at random"];
    let mut seen = [0; 3];
    for _ in 0..16 {
        pass(g);
        let l = log(g);
        let own = l.rsplit(": Gibbering").next().unwrap();
        kinds.iter().zip(&mut seen).for_each(|(k, n)| *n += own.contains(k) as u32);
        assert!(!l.contains("knows what it does"), "a d8, no d10: {l}");
        // (Wherever it went, back within earshot.)
        g.console_command("place(\"player\", 11, 6)");
        g.turn_command("end");
    }
    assert!(seen[0] > seen[1] && seen[1] > 0 && seen[2] > 0, "{seen:?}: {}", log(g));

    // Withstood: the turn is its own; the ground within ten feet of the mouther costs double.
    let tmp = Scratch::new("aberrant_ground");
    let mut game = meadow(&tmp, (11, 6), [(2, 2), (2, 12)], &with("gibbering-mouther", |a| a.does.dc = -50));
    let g = &mut game;
    my_turn(g);
    assert!(!log(g).contains("confused"), "{}", log(g));
    assert_eq!(g.turn_command("move 10 6"), "ok");
    frames(g, 8);
    assert_eq!(g.turn_command("move 13 6"), "ok");
    frames(g, 20);
    // (5 back, 5 to the edge of it, 10 each for the two tiles within: 30.)
    assert_eq!(g.turn_command("move 12 6"), "Too far", "{}: {}", field(g, "combat"), log(g));
}

#[test]
fn a_captain_gives_its_side_heart() {
    if !start("a_captain_gives_its_side_heart") {
        return;
    }
    let aura = quiet("hobgoblin-captain").auras;
    for (captain, held) in [(false, false), (true, false), (true, true)] {
        let tmp = Scratch::new("authority");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                (s.initiative, s.speed_ft) = (Some(60), 0);
                if captain {
                    s.auras = aura.clone();
                }
                if held {
                    // (One that isn't there just now: it asks for water, and there is none.)
                    s.auras[0].does.in_water = true;
                }
            });
        });
        let g = &mut game;
        my_turn(g);
        let line = gobs_attack(g);
        assert_eq!(two_dice(&line), captain && !held, "{captain} {held}: {line}");
    }
}

#[test]
fn mucus_keeps_wounds_open_out_of_the_water() {
    if !start("mucus_keeps_wounds_open_out_of_the_water") {
        return;
    }
    // (The hero begins on the bank, a tile from the water: the mucus reaches ten feet here.)
    for (under, cursed) in [("grass", false), ("water", true)] {
        let tmp = Scratch::new("mucus");
        let mut game = meadow_on(&tmp, (13, 6), [(2, 2), (2, 12)], &with("aboleth", |a| (a.does.dc, a.does.area.as_mut().unwrap().feet) = (99, 10)), |_| {}, under);
        let g = &mut game;
        my_turn(g);
        assert_eq!(field(g, "curses").contains("Mucus"), cursed, "{under}: {} {} {}", field(g, "curses"), field(g, "foes"), log(g));
        if !cursed {
            continue;
        }
        g.world.hero.hp = Some(500);
        g.console_command("place(\"player\", 13, 6)");
        frames(g, 2);
        g.console_command("heal(10)");
        frames(g, 2);
        assert_eq!(hp(g), 510, "in the water: {} {}", field(g, "combat"), log(g));
        g.console_command("place(\"player\", 11, 6)");
        frames(g, 2);
        g.console_command("heal(10)");
        frames(g, 2);
        assert_eq!(hp(g), 510, "on dry land: {}", log(g));
        // It outlasts the fight, until a Remove Curse.
        kill(g, 14, 6);
        assert!(until(g, 400, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
        assert!(field(g, "curses").contains("Mucus"), "{}", field(g, "curses"));
        g.console_command("remove_curse(\"player\")");
        frames(g, 2);
        g.console_command("heal(10)");
        frames(g, 2);
        assert_eq!(hp(g), 520);
    }
}

#[test]
fn darkness_goes_with_a_darkmantle_and_a_tarrasque_shakes_the_ground() {
    if !start("darkness_goes_with_a_darkmantle_and_a_tarrasque_shakes_the_ground") {
        return;
    }
    let tmp = Scratch::new("darkmantle");
    let mut game = meadow(&tmp, (12, 6), [(2, 2), (2, 12)], &library("darkmantle"));
    let g = &mut game;
    my_turn(g);
    assert!(field(g, "areas").starts_with("action:"), "{} {} {}", field(g, "areas"), field(g, "combat"), log(g));
    kill(g, 14, 6);
    assert!(until(g, 400, |g| field(g, "areas") == "-"), "over with the darkmantle: {}", field(g, "areas"));

    let tmp = Scratch::new("tarrasque");
    let mut beast = library("tarrasque");
    (beast.attacks, beast.multiattack_of) = (vec![], vec![]);
    let mut game = meadow(&tmp, (9, 6), [(8, 8), (2, 12)], &beast);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast bless player slot 1"), "ok", "{}", log(g));
    frames(g, 4);
    assert_ne!(field(g, "concentration"), "-", "{}", g.status());
    g.turn_command("end");
    frames(g, 3);
    assert!(log(g).contains("World-Shaking Movement"), "{}", log(g));
    assert_eq!(field(g, "concentration"), "-", "{}", log(g));
    assert!(hero(g).contains(&"prone") || log(g).contains("prone"), "{:?} {}", hero(g), log(g));
}

#[test]
fn the_computer_keeps_its_own_out_of_the_fire() {
    if !start("the_computer_keeps_its_own_out_of_the_fire") {
        return;
    }
    // The goblin at 4,6 burns whoever ends near it, the rats too: they go round to where they can bite the hero at 3,6 from outside.
    for (fire, kept) in [(true, true), (false, false)] {
        let aura = with("remorhaz", |a| a.does.dice = "1".into()).auras;
        let tmp = Scratch::new("ai_aura");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                (s.speed_ft, s.attacks) = (0, vec![]);
                if fire {
                    s.auras = aura.clone();
                }
            });
            stats(p, "giant-rat", |s| (s.speed_ft, s.hp, s.initiative) = (90, 50, Some(60)));
        });
        let g = &mut game;
        my_turn(g);
        let near = |g: &Game, who: &str| g.named_entity_tile(who).is_some_and(|t| (t.0 - 4.0).abs().max((t.1 - 6.0).abs()) <= 1.0);
        assert_eq!(!near(g, "RatA") && !near(g, "RatB"), kept, "fire {fire}: {:?} {:?} {}", g.named_entity_tile("RatA"), g.named_entity_tile("RatB"), log(g));
    }
}
