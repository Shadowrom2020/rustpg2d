//! Whom a spell or a breath takes (SRD 5.2.1; the blocks and spells are the starter library's own): a dragon's line over all who
//! stand in it, turned to catch the most; a Humanoid alone, a grappled creature alone; as many of the caster's choice as the
//! text says; one amount of healing divided; what stays at a place cast where nobody stands; and what Slow does to the slowed.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::conditions::{apply_buff, Buff};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};
use crate::failed_saves::{alone, hero, log, stats};
use crate::follow_ups::library;
use crate::monster_tricks::held;
use crate::multiattack::library_spells;
use crate::spell_pieces::{my_turn, next_turn, npc_effects, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("areas_and_counts::{name}"), 640, 360, 1.0 / 20.0)
}

/// A meadow of 24 by 14 tiles: the hero at `hero`, the guards kit and fen (100 hit points) at `guards` following them, and the
/// goblin `Gob` at 14,6 with the block of `beast`, which acts first, saves nothing and stays where it is.
pub(crate) fn meadow(tmp: &Scratch, hero: (i32, i32), guards: [(i32, i32); 2], beast: &StatBlock) -> Game {
    meadow_with(tmp, hero, guards, beast, |_| {})
}

/// [`meadow`], the guards' block changed by `guard`.
pub(crate) fn meadow_with(tmp: &Scratch, hero: (i32, i32), guards: [(i32, i32); 2], beast: &StatBlock, guard: impl Fn(&mut StatBlock)) -> Game {
    meadow_on(tmp, hero, guards, beast, guard, "grass")
}

/// [`meadow_with`], the beast (and the tiles around it) on the ground `under`.
pub(crate) fn meadow_on(tmp: &Scratch, hero: (i32, i32), guards: [(i32, i32); 2], beast: &StatBlock, guard: impl Fn(&mut StatBlock), under: &str) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("meadow", 24, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (24.0 * 32.0, 14.0 * 32.0), grass);
    if under != "grass" {
        let m2 = m.material_value(under).unwrap();
        m.ground.paint_rect((13.0 * 32.0, 5.0 * 32.0), (17.0 * 32.0, 8.0 * 32.0), m2);
    }
    for (def, name, (x, y)) in [("guard_f", "kit", guards[0]), ("guard_f", "fen", guards[1]), ("goblin", "Gob", (14, 6))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/meadow.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (hero.0 as f32 * 32.0 + 16.0, hero.1 as f32 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"meadow\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    library_spells(&mut project);
    stats(&mut project, "goblin", |s| *s = StatBlock { hp: 900, initiative: Some(90), speed_ft: if beast.actions.iter().any(|a| a.leaps) { 5 } else { !beast.auras.is_empty() as u32 }, ..beast.clone() });
    stats(&mut project, "guard_f", |s| {
        (s.hp, s.initiative) = (100, Some(-90));
        guard(s);
    });
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "meadow" && !g.fading()), "the meadow: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "cleric".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 17;
    game.world.person.abilities = Abilities([10, 10, 30, 10, 20, 10]);
    game.world.hero.slots_spent = [0; 9];
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game.console_command(r#"give_item("component-pouch", 1)"#);
    for who in ["kit", "fen"] {
        game.console_command(&format!(r#"follow("{who}")"#));
    }
    frames(&mut game, 1);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    game
}

pub(crate) fn companion_hp(g: &Game, who: &str) -> i32 {
    let s = g.status();
    let c = s.split("companions=[").nth(1).and_then(|c| c.split(']').next()).unwrap_or_default();
    c.split(&format!("{who}:")).nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{who}: {c}"))
}

/// The saves of `ability` asked for in the log.
pub(crate) fn saves(g: &mut Game, ability: &str) -> usize {
    log(g).matches(&format!(": {ability} ")).count()
}

#[test]
fn a_dragons_line_takes_all_who_stand_in_it() {
    if !start("a_dragons_line_takes_all_who_stand_in_it") {
        return;
    }
    // Adult Black Dragon: "each creature in a 60-foot-long, 5-foot-wide Line". From the edge of its space (12,6 on): 12 tiles.
    let only = |id: &str, name: &str| {
        let mut b = library(id);
        b.actions.retain(|a| a.name == name);
        assert_eq!(b.actions.len(), 1, "{id} {name}");
        b.actions[0].dc = 99;
        b.attacks.clear();
        b.multiattack_of.clear();
        (b.legendary, b.legendary_points) = (Vec::new(), 0);
        b
    };
    let dragon = only("adult-black-dragon", "Acid Breath");
    // All in one row; and none straight behind another, where only a line turned between them takes all three.
    for (at, guards, hit) in [((5, 6), [(7, 6), (9, 6)], 3), ((3, 9), [(7, 8), (4, 8)], 3), ((5, 2), [(5, 6), (5, 10)], 1)] {
        let tmp = Scratch::new("line_breath");
        let mut game = meadow(&tmp, at, guards, &dragon);
        let g = &mut game;
        my_turn(g);
        assert!(log(g).contains("Acid Breath"), "{}", log(g));
        assert_eq!(saves(g, "DEX"), hit, "{at:?} {guards:?}: {}", log(g));
    }
    // An ancient one's is 10 feet wide: two beside each other are both in it.
    for (id, hit) in [("ancient-black-dragon", 2), ("adult-black-dragon", 1)] {
        let tmp = Scratch::new("wide_breath");
        let mut game = meadow(&tmp, (6, 6), [(6, 7), (2, 12)], &only(id, "Acid Breath"));
        let g = &mut game;
        my_turn(g);
        assert_eq!(saves(g, "DEX"), hit, "{id}: {}", log(g));
    }
}

#[test]
fn a_humanoid_alone_is_held_and_the_grappled_alone_flung() {
    if !start("a_humanoid_alone_is_held_and_the_grappled_alone_flung") {
        return;
    }
    // "Choose a Humanoid": the rats are beasts here.
    let tmp = Scratch::new("humanoid");
    let mut game = room_with(&tmp, "wizard", 11, &["hold-person", "calm-emotions"], 300, |p| {
        held(p);
        stats(p, "giant-rat", |s| s.creature_type = "beast".into());
        stats(p, "goblin", |s| s.abilities = Abilities([1; 6]));
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast hold-person RatA slot 3"), "Not a creature this spell works on", "{}", log(g));
    assert_eq!(g.world.hero.slots_spent, [0; 9]);
    // (With a slot for two of them: the second is no rat either.)
    assert_eq!(g.turn_command("cast hold-person Gob slot 3"), "ok", "{}", log(g));
    frames(g, 4);
    assert!(npc_effects(g).matches(":paralyzed").count() <= 1 && !log(g).contains("Rat: WIS"), "{}", log(g));
    assert_eq!(saves(g, "WIS"), 1, "{}", log(g));

    // The kraken's Fling: "a Large or smaller creature Grappled by it".
    let kraken = library("kraken");
    for grapples in [false, true] {
        let tmp = Scratch::new("fling");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                s.actions = kraken.actions.iter().filter(|a| a.name == "Fling").cloned().collect();
                (s.initiative, s.speed_ft, s.attacks[0].bonus) = (Some(60), 0, 90);
                if grapples {
                    s.attacks[0].on_hit = kraken.attacks.iter().find(|a| a.name == "Tentacle").unwrap().on_hit.clone();
                }
            });
        });
        let g = &mut game;
        my_turn(g);
        for _ in 0..3 {
            g.world.hero.hp = Some(1000);
            next_turn(g);
        }
        assert_eq!(log(g).contains(": Fling"), grapples, "{:?} {}", hero(g), log(g));
    }
}

#[test]
fn slow_halves_and_hinders_six_of_the_casters_choice() {
    if !start("slow_halves_and_hinders_six_of_the_casters_choice") {
        return;
    }
    // The foes in the 40-foot Cube, not the hero beside them.
    let tmp = Scratch::new("slow");
    let mut game = room_with(&tmp, "wizard", 11, &["slow"], 300, |p| {
        held(p);
        for id in ["goblin", "giant-rat"] {
            stats(p, id, |s| s.abilities = Abilities([1; 6]));
        }
    });
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast slow 7 6"), "ok", "{}", log(g));
    frames(g, 30);
    frames(g, 4);
    let slowed = |who: &str| npc_effects(g).split('"').any(|x| x.starts_with(who) && x.matches("buff:slow").count() == 7);
    assert!(["Gob:", "RatA:", "RatB:"].iter().all(|w| slowed(w)), "{}", npc_effects(g));
    assert!(g.world.hero.effects.iter().all(|a| !a.source.starts_with("slow")), "{:?}", g.world.hero.effects);

    // On the hero: a second attack is gone; a spell with gestures may fail, its action and slot spent.
    let attacks = |slowed: bool| {
        let tmp = Scratch::new("one_attack");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, alone);
        let g = &mut game;
        my_turn(g);
        if slowed {
            apply_buff(&mut g.world.hero.effects, Buff::OneAttack, 60.0, "slow@x");
        }
        // (Its attacks are counted as its turn begins.)
        next_turn(g);
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 6);
        g.turn_command("attack Gob") == "ok"
    };
    assert!(attacks(false) && !attacks(true), "Extra Attack, and none of a slowed fighter");
    for (percent, fails) in [(100, true), (0, false)] {
        let tmp = Scratch::new("gestures");
        let mut game = room_with(&tmp, "wizard", 5, &["magic-missile"], 300, alone);
        let g = &mut game;
        my_turn(g);
        apply_buff(&mut g.world.hero.effects, Buff::SomaticFails { percent }, 60.0, "slow@x");
        assert_eq!(g.turn_command("cast magic-missile Gob"), "ok", "{}", log(g));
        frames(g, 30);
        assert_eq!((log(g).contains("too slow, the spell fails"), g.world.hero.slots_spent[0]), (fails, 1), "{}", log(g));
        assert_ne!(g.turn_command("cast magic-missile Gob"), "ok", "the action is spent");
    }
    // The save for Dexterity is 2 lower, no other.
    let list = {
        let mut l = Vec::new();
        apply_buff(&mut l, Buff::SaveBonus { bonus: -2, ability: Some(rustpg_engine::srd::Ability::Dex) }, 60.0, "slow@x");
        l
    };
    let of = |a| rustpg_engine::srd::conditions::save_bonus(&list, a);
    assert_eq!((of("dex"), of("save:wis")), (-2, 0));
}

#[test]
fn healing_takes_the_friends_it_may_and_divides_what_it_has() {
    if !start("healing_takes_the_friends_it_may_and_divides_what_it_has") {
        return;
    }
    let harmless = StatBlock { attacks: Vec::new(), actions: Vec::new(), ..library("goblin") };
    let hurt = |g: &mut Game| {
        g.world.hero.hp = Some(700);
        for w in ["kit", "fen"] {
            g.console_command(&format!(r#"heal_character("{w}", -60)"#));
        }
        g.console_command(r#"heal_character("Gob", -400)"#);
        frames(g, 4);
    };
    let known = |g: &mut Game, id: &str| {
        g.world.hero.spells = [id.to_string()].into();
        g.world.hero.prepared = vec![id.into()];
    };
    // Aid: "up to three creatures", each 5 more.
    let tmp = Scratch::new("aid");
    let mut game = meadow(&tmp, (5, 6), [(6, 6), (6, 7)], &harmless);
    let g = &mut game;
    my_turn(g);
    hurt(g);
    known(g, "aid");
    assert_eq!(g.turn_command("cast aid player slot 2"), "ok", "{}", log(g));
    frames(g, 4);
    assert_eq!((g.world.hero.hp, companion_hp(g, "kit"), companion_hp(g, "fen")), (Some(705), 45, 45), "{}", log(g));
    // Mass Cure Wounds: the hurt friends in the sphere, not the foe in it.
    let tmp = Scratch::new("mass_cure");
    let mut game = meadow(&tmp, (9, 6), [(10, 6), (10, 7)], &harmless);
    let g = &mut game;
    my_turn(g);
    hurt(g);
    known(g, "mass-cure-wounds");
    assert_eq!(g.turn_command("cast mass-cure-wounds 11 6 slot 5"), "ok", "{}", log(g));
    frames(g, 4);
    assert!(g.world.hero.hp > Some(700) && companion_hp(g, "kit") > 40 && companion_hp(g, "fen") > 40 && !log(g).contains("Gob: +") && !log(g).contains("Goblin Archer: +"), "{}", log(g));
    // Mass Heal: 700 for all of them together, who lacks the most first; the healed are cured, the hale not touched.
    for (missing, both) in [(100, 200), (680, 100)] {
        let tmp = Scratch::new("mass_heal");
        let mut game = meadow(&tmp, (5, 6), [(6, 6), (6, 7)], &harmless);
        let g = &mut game;
        my_turn(g);
        hurt(g);
        let most: i32 = g.status().split("|hp:").nth(1).and_then(|x| x.split(['/', '|']).nth(1)?.parse().ok()).expect("the hero's most hit points");
        g.world.hero.hp = Some(most - missing);
        known(g, "mass-heal");
        assert_eq!(g.turn_command("cast mass-heal player slot 9"), "ok", "{}", log(g));
        frames(g, 4);
        // (680 for the hero, the 20 left for one guard.)
        let guards = companion_hp(g, "kit") + companion_hp(g, "fen");
        assert_eq!((g.world.hero.hp, guards), (Some(most), both), "{}", log(g));
    }
}

#[test]
fn what_stays_at_a_place_is_cast_where_nobody_stands() {
    if !start("what_stays_at_a_place_is_cast_where_nobody_stands") {
        return;
    }
    let areas = ["web", "entangle", "grease", "fog-cloud", "darkness", "silence", "spike-growth", "black-tentacles", "stinking-cloud", "cloudkill", "sleet-storm", "ice-storm", "moonbeam", "insect-plague", "incendiary-cloud", "blade-barrier", "wall-of-fire", "wall-of-thorns", "wind-wall", "wall-of-ice", "wall-of-stone", "wall-of-force", "daylight", "guardian-of-faith"];
    let tmp = Scratch::new("empty_ground");
    let mut game = room_with(&tmp, "wizard", 20, &areas, 300, held);
    let g = &mut game;
    for id in areas {
        my_turn(g);
        g.world.hero.slots_spent = [0; 9];
        // (Aimed as the player does: the cursor on an empty tile, confirmed.)
        let at = if id == "guardian-of-faith" { "7 2" } else { "12 1" };
        let r = g.turn_command(&format!("cast {id} {at}"));
        assert_eq!(r, "ok", "{id}: {}", log(g));
        frames(g, 6);
        if id != "daylight" {
            assert!(field(g, "areas").contains(&format!("{id}:")), "{id}: {}", field(g, "areas"));
        }
        g.world.hero.effects.clear();
        next_turn(g);
    }
    // What only strikes may strike empty ground too (SRD: a point within range).
    g.world.hero.spells.insert("fireball".into());
    g.world.hero.prepared.push("fireball".into());
    g.world.hero.slots_spent = [0; 9];
    assert_eq!(g.turn_command("cast fireball 14 0"), "ok", "{}", log(g));

    // A wall of fire lies across the aimed place, through those who stand there, who save as it appears.
    let tmp = Scratch::new("wall_of_fire");
    let mut game = room_with(&tmp, "wizard", 20, &["wall-of-fire"], 300, held);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast wall-of-fire 10 6"), "ok", "{}", log(g));
    frames(g, 4);
    assert_eq!(saves(g, "DEX"), 2, "both rats, one above the other: {}", log(g));
    let tiles: usize = field(g, "areas").split(':').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    assert!(tiles >= 11, "{}", field(g, "areas"));
}
