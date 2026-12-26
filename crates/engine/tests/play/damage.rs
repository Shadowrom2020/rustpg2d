//! The SRD 5.2.1's rules about damage, the same in a fight and outside one (0.45), on a scratch copy of the example in a
//! test room: only an attack roll is a critical hit on a paralyzed or unconscious creature, one from within 5 feet; a
//! trap, a fall, a poison or an area does its damage once, whoever takes it. A character in a beast's shape is itself again
//! at 0 hit points, the rest of the damage carried over. Whoever is hurt while concentrating makes the save, and a Warding
//! Bond's caster takes the same.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::conditions::Buff;
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};

/// The test room `hurtroom` (16 x 12 tiles of grass): the hero at 3,6, a wizard of level 5 with 100 hit points; Brom, a
/// guard, at 4,7 and Fenwick, the example's gnome wizard, at 2,7 (joined with [`join`]); far off the goblins Gob (12,3)
/// and Nab (12,9), both with 300 hit points, an armour class of 1, abilities of 1 and no wish to look for a fight; and a trap
/// zone at 6,1 (2 x 2) that does 6 damage, never noticed.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("hurtroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x, y) in [("guard", "Brom", 4, 7), ("party_wizard", "fen", 2, 7), ("goblin", "Gob", 12, 3), ("goblin", "Nab", 12, 9)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    let uid = m.alloc_uid();
    let trap = TrapSpec { detect_dc: 60, damage: "6".into(), ..Default::default() };
    m.zones.push(Zone { uid, name: "spikes".into(), x: 6, y: 1, w: 2, h: 2, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::Rectangle });
    rustpg_engine::map::io::save(&m, &root.join("maps/hurtroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"hurtroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut() {
        match c.id.as_str() {
            "party_wizard" => {
                c.triggers.clear();
                c.stats.get_or_insert_with(StatBlock::default).abilities.0[2] = 28;
            }
            "guard" => {
                c.triggers.clear();
                c.class = None;
                let s = c.stats.get_or_insert_with(StatBlock::default);
                (s.hp, s.resistances) = (60, Vec::new());
            }
            "goblin" => {
                let s = c.stats.get_or_insert_with(StatBlock::default);
                (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
            }
            _ => {}
        }
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "hurtroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 5;
    game.world.person.abilities = Abilities([16, 12, 28, 20, 10, 20]);
    game.world.hero.spells = ["fire-bolt".to_string()].into();
    game.world.person.own.max_hp = 100;
    game.world.hero.hp = Some(100);
    // (Nobody notices anybody: a fight starts only when a test says so.)
    for foe in ["Gob", "Nab"] {
        game.console_command(&format!(r#"apply_condition("{foe}", "paralyzed", 0)"#));
    }
    frames(&mut game, 3);
    game
}

/// `name` joins, its joining line read away.
fn join(game: &mut Game, name: &str) {
    game.console_command(&format!(r#"join_party("{name}")"#));
    assert!(until(game, 30, |g| g.world.party.members.iter().any(|c| c.name == name)), "{name} joins: {}", game.status());
    frames(game, 4);
    for _ in 0..6 {
        if field(game, "dialog") != "true" {
            break;
        }
        inject(&[KeyCode::E], &[KeyCode::E]);
        frames(game, 1);
        inject(&[], &[]);
        frames(game, 12);
    }
    // (Fenwick catches up with the hero's level: his choices taken.)
    for _ in 0..20 {
        if field(game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(game, 3);
    }
    assert!(until(game, 60, |g| field(g, "dialog") == "false" && field(g, "busy") == "false"), "the joining line is closed: {}", game.status());
}

/// The status's `NAME=[…]` whole (its entries hold spaces).
fn list(game: &Game, name: &str) -> String {
    let status = game.status();
    status.split(&format!(" {name}=[")).nth(1).and_then(|s| s.split(']').next()).unwrap_or_default().to_string()
}

/// A character's hit points as `companions=` or `foes=` says them (-1: not in it).
fn hp(game: &Game, name: &str) -> i32 {
    let all = format!("{} {}", list(game, "companions"), list(game, "foes")).replace('"', " ").replace(',', " ");
    all.split_whitespace().find_map(|s| s.strip_prefix(&format!("{name}:"))).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or(-1)
}

/// The log's lines (newest last) and the last attack roll.
fn attacked(game: &mut Game, line: &str) -> (String, rustpg_engine::srd::RollRecord) {
    let before = game.world.dice.rolls.len();
    for _ in 0..5 {
        assert!(until(game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && field(g, "react") == "-" && g.heros_turn()), "the hero's turn: {}", field(game, "combat"));
        assert_eq!(game.turn_command(line), "ok", "{line}: {}", game.status());
        frames(game, 6);
        let log = game.turn_command("log 40");
        let roll = game.world.dice.rolls.iter().rev().find(|r| r.id == "attack").cloned().unwrap_or_else(|| panic!("an attack roll after {before}: {log}"));
        game.turn_command("end");
        frames(game, 2);
        // (A natural 1 misses, a natural 20 is critical by itself: rolled again.)
        if roll.natural == 0 {
            return (log.split(" | ").filter(|l| l.contains("critical hit") || l.contains(": hit") || l.contains(" hit")).last().unwrap_or_default().to_string(), roll);
        }
    }
    panic!("{line}: no plain roll in five");
}

/// Outside a fight a paralyzed creature takes an area's, a trap's and a script's damage once.
#[test]
fn damage_that_is_no_attack_is_not_doubled_on_the_helpless() {
    if !crate::common::start("damage::damage_that_is_no_attack_is_not_doubled_on_the_helpless", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_helpless");
    let mut game = room(&tmp);
    assert!(list(&game, "npc_effects").contains("Gob:paralyzed"), "Gob is paralyzed: {}", list(&game, "npc_effects"));
    let whole = hp(&game, "Gob");
    game.console_command("damage_area(12, 3, 2, 10)");
    frames(&mut game, 1);
    assert_eq!(field(&game, "combat"), "off", "outside a fight");
    assert_eq!(hp(&game, "Gob"), whole - 10, "an area's damage once: {}", game.status());
    game.console_command(r#"heal_character("Gob", -7)"#);
    frames(&mut game, 1);
    assert_eq!(hp(&game, "Gob"), whole - 17, "a script's damage once: {}", game.status());
    // A party member, unconscious when the trap goes off under it.
    join(&mut game, "Brom");
    let whole = hp(&game, "Brom");
    game.walk_alone("Brom").expect("Brom walks alone");
    game.console_command(r#"place("Brom", 5, 4)"#);
    frames(&mut game, 2);
    inject(&[KeyCode::Right], &[]);
    let sprung = until(&mut game, 200, |g| hp(g, "Brom") < whole);
    inject(&[], &[]);
    assert!(sprung, "the trap springs on Brom: {}", game.status());
    assert_eq!(hp(&game, "Brom"), whole - 6, "a trap's damage: {}", game.status());
}

/// In a fight: an area's damage once too; an attack that hits a paralyzed creature is a critical hit from within 5 feet,
/// a spell's as a weapon's, and an ordinary one from farther off.
#[test]
fn only_an_attack_from_beside_the_helpless_is_a_critical_hit() {
    if !crate::common::start("damage::only_an_attack_from_beside_the_helpless_is_a_critical_hit", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_critical");
    let mut game = room(&tmp);
    game.console_command(r#"place("Gob", 4, 6)"#);
    frames(&mut game, 2);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let whole = hp(&game, "Gob");
    game.console_command("damage_area(4, 6, 2, 10)");
    frames(&mut game, 2);
    assert_eq!(hp(&game, "Gob"), whole - 10, "an area's damage once: {}", game.status());
    let (near, roll) = attacked(&mut game, "attack Gob strike");
    assert!(near.contains("critical hit"), "a blow from beside it: {near} / {roll:?}");
    let (near, roll) = attacked(&mut game, "cast fire-bolt Gob");
    assert!(near.contains("critical hit"), "a spell attack from beside it: {near} / {roll:?}");
    let (far, roll) = attacked(&mut game, "cast fire-bolt Nab");
    assert!(far.contains("hit") && !far.contains("critical"), "a spell attack from afar: {far} / {roll:?}");
}

/// A character (a foe, a party member) in a beast's shape with the beast's hit points is itself again at 0, what was left of
/// the damage taken by its own; one that took its hit points into the shape falls as itself.
fn beasts_fall(game: &mut Game) {
    for name in ["Gob", "Brom"] {
        let whole = hp(game, name);
        game.console_command(&format!(r#"change_shape("{name}", "giant-rat", false)"#));
        frames(game, 2);
        let beast = hp(game, name);
        assert!(beast > 0 && beast < 20, "{name} is a rat with a rat's hit points: {beast} / {}", field(game, "shape"));
        assert!(game.status().contains(">giant-rat"), "in its shape: {}", field(game, "shape"));
        game.console_command(&format!(r#"heal_character("{name}", -{})"#, beast + 4));
        frames(game, 2);
        assert_eq!(hp(game, name), whole - 4, "{name} is itself, the rest carried over: {}", game.status());
        assert_eq!(field(game, "shape"), "-", "no shape: {}", field(game, "shape"));
    }
}

#[test]
fn a_beasts_shape_ends_at_0_hit_points_outside_a_fight_as_in_one() {
    if !crate::common::start("damage::a_beasts_shape_ends_at_0_hit_points_outside_a_fight_as_in_one", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_shape");
    let mut game = room(&tmp);
    join(&mut game, "Brom");
    assert_eq!(field(&game, "combat"), "off", "outside a fight");
    beasts_fall(&mut game);
    assert_eq!(field(&game, "combat"), "off", "nobody fell: {}", game.status());
    // Its own hit points in the shape: at 0 the goblin itself is defeated.
    game.console_command(r#"change_shape("Nab", "giant-rat", true)"#);
    frames(&mut game, 2);
    game.console_command(r#"heal_character("Nab", -100)"#);
    frames(&mut game, 2);
    assert_eq!(hp(&game, "Nab"), -1, "defeated: {}", game.status());
    assert_eq!(game.world.story.bestiary.get("goblin"), Some(&1), "as a goblin: {:?}", game.world.story.bestiary);
    // The same in a fight.
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    beasts_fall(&mut game);
}

/// The Constitution saves made since roll `from`: their DC and whether each succeeded.
fn con_saves(game: &Game, from: usize) -> Vec<(i32, bool)> {
    game.world.dice.rolls.iter().skip(from).filter(|r| r.id == "save:con").map(|r| (r.dc, r.success == Some(true))).collect()
}

/// Whether Fenwick concentrates on `spell` (`companions=`).
fn fen_on(game: &Game, spell: &str) -> bool {
    list(game, "companions").split('"').any(|s| s.starts_with("fen:") && s.contains(&format!(":conc={spell}")))
}

/// Fenwick, walked alone, casts `spell` on himself (as from a scroll: no slot).
fn fen_casts(game: &mut Game, spell: &str) {
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(game, 2);
    assert_eq!(game.cast_out_of_fight(spell, None, true), Ok(()), "Fenwick casts {spell}");
    frames(game, 2);
    game.walk_alone("party").expect("the party walks");
    frames(game, 2);
    assert!(fen_on(game, spell), "he concentrates: {}", list(game, "companions"));
}

/// Outside a fight the hero and a party member who are hurt while they concentrate make the Constitution save: DC 10, or
/// half the damage up to 30, temporary hit points or not. (Constitution 28: DC 10 always met, DC 30 never.)
#[test]
fn damage_outside_a_fight_asks_for_concentration() {
    if !crate::common::start("damage::damage_outside_a_fight_asks_for_concentration", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_concentration");
    let mut game = room(&tmp);
    join(&mut game, "fen");
    // The hero.
    assert_eq!(game.cast_out_of_fight("expeditious-retreat", None, true), Ok(()));
    frames(&mut game, 2);
    let holds = |g: &Game| g.world.hero.concentration.as_ref().is_some_and(|c| c.0.starts_with("expeditious-retreat"));
    assert!(holds(&game), "the hero concentrates: {:?}", game.world.hero.concentration);
    let from = game.world.dice.rolls.len();
    game.console_command("heal(-3)");
    frames(&mut game, 1);
    assert_eq!(field(&game, "hp"), "Some(97)");
    assert_eq!(con_saves(&game, from), [(10, true)], "a scratch: DC 10");
    game.world.hero.temp_hp = 50;
    let from = game.world.dice.rolls.len();
    game.console_command("heal(-24)");
    frames(&mut game, 1);
    assert_eq!((field(&game, "hp").as_str(), game.world.hero.temp_hp), ("Some(97)", 26), "temporary hit points took it");
    assert_eq!(con_saves(&game, from).first().map(|r| r.0), Some(12), "half the damage, whoever's hit points took it");
    game.world.hero.temp_hp = 0;
    if !holds(&game) {
        assert_eq!(game.cast_out_of_fight("expeditious-retreat", None, true), Ok(()));
        frames(&mut game, 2);
    }
    let from = game.world.dice.rolls.len();
    game.console_command("heal(-70)");
    frames(&mut game, 1);
    assert_eq!(con_saves(&game, from), [(30, false)], "at most 30");
    assert!(game.world.hero.concentration.is_none(), "the spell is lost: {:?}", game.world.hero.concentration);
    assert!(!game.world.hero.effects.iter().any(|e| e.source.starts_with("expeditious-retreat")), "and what it gave: {:?}", game.world.hero.effects);
    // Fenwick.
    fen_casts(&mut game, "expeditious-retreat");
    let (whole, from) = (hp(&game, "fen"), game.world.dice.rolls.len());
    game.console_command(r#"heal_character("fen", -3)"#);
    frames(&mut game, 1);
    assert_eq!(hp(&game, "fen"), whole - 3, "hurt: {}", list(&game, "companions"));
    assert_eq!(con_saves(&game, from), [(10, true)], "his save");
    assert!(fen_on(&game, "expeditious-retreat"), "he holds it: {}", list(&game, "companions"));
    game.world.party.members.iter_mut().find(|c| c.name == "fen").expect("Fenwick").sheet.temp_hp = 80;
    let from = game.world.dice.rolls.len();
    game.console_command(r#"heal_character("fen", -64)"#);
    frames(&mut game, 1);
    assert_eq!(hp(&game, "fen"), whole - 3, "temporary hit points took it: {}", list(&game, "companions"));
    assert_eq!(con_saves(&game, from), [(30, false)], "his save against 30");
    assert!(!fen_on(&game, "expeditious-retreat"), "he lost it: {}", list(&game, "companions"));
    assert_eq!(field(&game, "combat"), "off", "all of it outside a fight");
}

/// Warding Bond outside a fight: its caster takes what the one it protects takes, the hero for a member and a member for the
/// hero, and makes the concentration save for it; the caster at 0 hit points takes nothing more.
#[test]
fn warding_bond_shares_damage_outside_a_fight() {
    if !crate::common::start("damage::warding_bond_shares_damage_outside_a_fight", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_bond");
    let mut game = room(&tmp);
    join(&mut game, "Brom");
    join(&mut game, "fen");
    game.console_command(r#"cast_spell("warding-bond", "Brom", true)"#);
    assert!(until(&mut game, 100, |g| list(g, "npc_effects").contains("Brom:")), "the hero casts it on Brom: {}", game.status());
    let bond = game.world.party.members.iter().find(|c| c.name == "Brom").and_then(|c| c.sheet.effects.iter().find(|a| matches!(a.buff, Some(Buff::Bond { .. })))).cloned();
    let mut bond = bond.unwrap_or_else(|| panic!("the bond is on Brom: {}", list(&game, "npc_effects")));
    let (brom, hero) = (hp(&game, "Brom"), game.world.hero.hp.unwrap());
    game.console_command(r#"heal_character("Brom", -9)"#);
    frames(&mut game, 1);
    let lost = brom - hp(&game, "Brom");
    assert!(lost > 0, "Brom is hurt: {}", list(&game, "companions"));
    assert_eq!(game.world.hero.hp, Some(hero - lost), "the hero takes the same");
    // The other way about: Fenwick bound to the hero (the effect put on by hand), concentrating.
    fen_casts(&mut game, "expeditious-retreat");
    let uid = game.world.party.members.iter().find(|c| c.name == "fen").and_then(|c| c.sheet.effects.iter().find_map(|a| a.source.split('@').nth(1).map(str::to_string))).expect("Fenwick's uid");
    (bond.buff, bond.source) = (Some(Buff::Bond { mark: uid.clone() }), format!("warding-bond@{uid}"));
    game.world.hero.effects.push(bond);
    let (fen, hero, from) = (hp(&game, "fen"), game.world.hero.hp.unwrap(), game.world.dice.rolls.len());
    game.console_command("heal(-8)");
    frames(&mut game, 1);
    let lost = hero - game.world.hero.hp.unwrap();
    assert!(lost > 0, "the hero is hurt: {}", field(&game, "hp"));
    assert_eq!(hp(&game, "fen"), fen - lost, "Fenwick takes the same: {}", list(&game, "companions"));
    assert_eq!(con_saves(&game, from), [(10, true)], "and keeps his spell with a save");
    assert_eq!(field(&game, "combat"), "off", "all of it outside a fight");
}

/// The bond's end (SRD 5.2.1): its caster and the one it protects more than 60 feet (12 tiles) apart, cast again on either of
/// the two, or its caster at 0 hit points, each said; at 60 feet it holds.
#[test]
fn warding_bond_ends_apart_cast_again_or_with_its_caster_down() {
    if !crate::common::start("damage::warding_bond_ends_apart_cast_again_or_with_its_caster_down", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_bond_ends");
    let mut game = room(&tmp);
    join(&mut game, "Brom");
    join(&mut game, "fen");
    let bound = |g: &Game, name: &str| g.world.party.members.iter().any(|c| c.name == name && c.sheet.effects.iter().any(|a| matches!(a.buff, Some(Buff::Bond { .. }))));
    let bind = |game: &mut Game, name: &str| {
        game.console_command(&format!(r#"cast_spell("warding-bond", "{name}", true)"#));
        assert!(until(game, 100, |g| bound(g, name)), "the hero casts it on {name}: {}", game.status());
    };
    bind(&mut game, "Brom");
    // (Fenwick bound to the hero as well: another creature, both bonds hold.)
    bind(&mut game, "fen");
    assert!(bound(&game, "Brom") && bound(&game, "fen"), "{}", list(&game, "npc_effects"));
    // 12 tiles from the hero it holds, 13 are too far.
    game.console_command(r#"order("Brom", "stay"); place("player", 1, 6); place("Brom", 13, 6)"#);
    frames(&mut game, 3);
    assert!(bound(&game, "Brom"), "60 feet apart: {}", game.status());
    game.console_command(r#"place("Brom", 14, 6)"#);
    frames(&mut game, 3);
    assert!(!bound(&game, "Brom"), "65 feet apart: {}", game.status());
    assert!(bound(&game, "fen"), "Fenwick is beside the hero: {}", list(&game, "npc_effects"));
    assert!(game.status().contains("Warding Bond: ends"), "said: {}", game.status());
    // Fenwick holds a bond on the hero (put on by hand); cast on Fenwick, one of its two, it ends and the new one stands.
    let number = game.world.party.members.iter().find(|c| c.name == "fen").expect("Fenwick").sheet.effects.iter().find(|a| matches!(a.buff, Some(Buff::Bond { .. }))).cloned();
    let mut back = number.expect("the hero's bond on him");
    fen_casts(&mut game, "expeditious-retreat");
    let uid = game.world.party.members.iter().find(|c| c.name == "fen").and_then(|c| c.sheet.effects.iter().find_map(|a| a.source.strip_prefix("expeditious-retreat@").map(str::to_string))).expect("Fenwick's uid");
    (back.buff, back.source) = (Some(Buff::Bond { mark: uid.clone() }), format!("warding-bond@{uid}"));
    game.world.hero.effects.push(back);
    frames(&mut game, 2);
    let mine = |g: &Game| g.world.hero.effects.iter().any(|a| matches!(a.buff, Some(Buff::Bond { .. })));
    assert!(mine(&game) && bound(&game, "fen"), "both hold: {}", field(&game, "effects"));
    game.console_command(r#"cast_spell("warding-bond", "fen", true)"#);
    assert!(until(&mut game, 100, |g| !mine(g)), "cast again on one of the two: {}", field(&game, "effects"));
    assert!(bound(&game, "fen"), "the new one stands");
    game.console_command(r#"place("Brom", 4, 7)"#);
    frames(&mut game, 3);
    bind(&mut game, "Brom");
    // At 0 hit points the hero holds no bond.
    (game.world.hero.hp, game.world.hero.temp_hp) = (Some(5), 0);
    game.console_command("heal(-6)");
    frames(&mut game, 2);
    assert_eq!(game.world.hero.hp, Some(0));
    assert!(!bound(&game, "Brom") && !bound(&game, "fen"), "the caster is down: {}", list(&game, "npc_effects"));
}

/// Polymorph (SRD 5.2.1), outside a fight and in one: the target keeps its hit points and gains the beast's as temporary ones;
/// when they are gone it is itself again and the rest of the damage is its own.
#[test]
fn polymorph_gives_the_beasts_hit_points_as_temporary_ones() {
    if !crate::common::start("damage::polymorph_gives_the_beasts_hit_points_as_temporary_ones", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_polymorph");
    let mut game = room(&tmp);
    join(&mut game, "Brom");
    let shape = |g: &Game| field(g, "shape").to_string();
    // (A fellow of the party is willing: no save.)
    game.console_command(r#"cast_spell("polymorph", "Brom", true)"#);
    assert!(until(&mut game, 40, |g| shape(g).contains("guard>")), "Brom is a beast: {}", game.status());
    let (whole, form) = (hp(&game, "Brom"), shape(&game));
    assert!(form.starts_with("guard>"), "Brom is a beast: {form}");
    assert_eq!(whole, 60, "his own hit points: {}", list(&game, "companions"));
    let temp = |g: &Game| list(g, "companions").split(":temp=").nth(1).and_then(|t| t.split([':', '@']).next()?.parse::<i32>().ok()).unwrap_or(0);
    let beast = temp(&game);
    assert!(beast > 0, "the beast's as temporary ones: {}", list(&game, "companions"));
    game.console_command(&format!(r#"heal_character("Brom", -{})"#, beast - 1));
    frames(&mut game, 1);
    assert_eq!((hp(&game, "Brom"), temp(&game)), (60, 1), "they take it first: {}", list(&game, "companions"));
    assert_eq!(shape(&game), form, "still a beast");
    game.console_command(r#"heal_character("Brom", -5)"#);
    frames(&mut game, 1);
    assert_eq!((hp(&game, "Brom"), temp(&game)), (56, 0), "the rest is his own: {}", list(&game, "companions"));
    assert_eq!(shape(&game), "-", "himself again");
    assert_eq!(field(&game, "concentration"), "-", "the spell is over");
    // The hero in such a shape: the last temporary hit point ends it, their own untouched.
    let own = game.world.person.abilities;
    game.world.hero.shape = Some(rustpg_engine::state::HeroShape { form: "wolf".into(), source: "polymorph@player".into(), abilities: own, seconds: 600.0, on_temp_hp: true });
    (game.world.hero.temp_hp, game.world.hero.hp) = (11, Some(90));
    frames(&mut game, 2);
    assert_eq!(game.world.hero.hp, Some(90), "the hero's own in the shape: {}", game.status());
    game.console_command("heal(-11)");
    frames(&mut game, 1);
    assert_eq!((game.world.hero.hp, game.world.hero.temp_hp, shape(&game).as_str()), (Some(90), 0, "-"), "themselves again");
    // A foe in a fight. (Its Wisdom of 1 never meets the DC.)
    game.console_command(r#"cast_spell("polymorph", "Gob", true)"#);
    assert!(until(&mut game, 100, |g| shape(g).starts_with("goblin>")), "Gob is a beast: {}", game.status());
    assert!(shape(&game).ends_with(":300/300"), "with its own hit points: {}", shape(&game));
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.console_command(r#"heal_character("Gob", -100)"#);
    assert!(until(&mut game, 400, |g| shape(g) == "-"), "Gob is itself again: {}", shape(&game));
    let left = hp(&game, "Gob");
    assert!(left > 200 && left < 300, "the beast's took their part: {left}");
}

/// Seeds with which Brom's Wisdom save (+0 against 16) is a success and a failure: the first d20s are [19, 19, 19, 18] and [5, 5, 2, 4].
const SAVES: u64 = 131;
const FAILS: u64 = 39;

/// The Wisdom saves made since roll `from`: whether each succeeded.
fn wis_saves(game: &Game, from: usize) -> Vec<bool> {
    game.world.dice.rolls.iter().skip(from).filter(|r| r.id == "save:wis").map(|r| r.success == Some(true)).collect()
}

/// Whoever is willing makes no save against *Polymorph* (SRD 5.2.1: a creature may choose to fail one): the caster
/// themselves and a fellow of the party, outside a fight and in one. Anybody else does, and keeps their shape on a success.
#[test]
fn the_willing_make_no_save_against_polymorph() {
    if !crate::common::start("damage::the_willing_make_no_save_against_polymorph", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_willing");
    let mut game = room(&tmp);
    let shape = |g: &Game| field(g, "shape").to_string();
    // Brom, a bystander yet: one seed has him save, the other fail.
    for (seed, saves) in [(SAVES, true), (FAILS, false)] {
        let from = game.world.dice.rolls.len();
        game.seed(seed);
        game.console_command(r#"cast_spell("polymorph", "Brom", true)"#);
        frames(&mut game, 40);
        assert_eq!(wis_saves(&game, from), [saves], "one save, seed {seed}: {:?}", game.world.dice.rolls);
        assert_eq!(shape(&game).contains("guard>"), !saves, "his shape after it, seed {seed}: {}", shape(&game));
    }
    game.console_command(r#"heal_character("Brom", -40)"#);
    frames(&mut game, 2);
    assert_eq!(shape(&game), "-", "himself again");
    // The same Brom in the party: no save, with the seed that had him save.
    join(&mut game, "Brom");
    let from = game.world.dice.rolls.len();
    game.seed(SAVES);
    game.console_command(r#"cast_spell("polymorph", "Brom", true)"#);
    assert!(until(&mut game, 40, |g| shape(g).contains("guard>")), "a beast at the first cast: {}", shape(&game));
    assert!(wis_saves(&game, from).is_empty(), "no save: {:?}", game.world.dice.rolls);
    game.console_command(r#"heal_character("Brom", -40)"#);
    frames(&mut game, 2);
    assert_eq!(shape(&game), "-", "himself again");
    // The hero on themselves: the window with the beasts they know, no save.
    game.world.story.bestiary.insert("wolf".into(), 1);
    game.console_command(r#"cast_spell("polymorph", "player", true)"#);
    frames(&mut game, 30);
    inject(&[KeyCode::E], &[KeyCode::E]);
    frames(&mut game, 1);
    inject(&[], &[]);
    assert!(until(&mut game, 20, |g| shape(g).starts_with("player>")), "the hero is a beast: {}", game.status());
    assert!(wis_saves(&game, from).is_empty(), "no save: {:?}", game.world.dice.rolls);
    game.console_command("heal(-60)");
    frames(&mut game, 2);
    assert_eq!(shape(&game), "-", "themselves again");
    // In a fight, by the same side.
    game.console_command(r#"heal_character("Brom", 60)"#);
    game.console_command(r#"give_item("component-pouch", 1)"#);
    game.world.hero.level = 7;
    game.world.hero.spells.insert("polymorph".into());
    game.console_command("start_combat()");
    assert!(until(&mut game, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && g.heros_turn()), "the hero's turn: {}", field(&game, "combat"));
    let from = game.world.dice.rolls.len();
    assert_eq!(game.turn_command("cast polymorph Brom"), "ok", "{}", game.status());
    assert!(until(&mut game, 100, |g| shape(g).contains("guard>")), "a beast: {}", shape(&game));
    assert!(wis_saves(&game, from).is_empty(), "no save: {:?}", game.world.dice.rolls);
}

/// The caster the player plays chooses the beast for whomever *Polymorph* takes, a foe too, among those the party knows (0.45);
/// closed without a choice it is one of them all the same, and the AI's caster chooses by itself.
#[test]
fn the_player_chooses_the_beast_of_a_polymorphed_foe() {
    if !crate::common::start("damage::the_player_chooses_the_beast_of_a_polymorphed_foe", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_beast");
    let mut game = room(&tmp);
    let shape = |g: &Game| field(g, "shape").to_string();
    // (Goblins of challenge rating 1: a wolf, 1/4, a giant rat, 1/8, are within it.)
    for foe in ["wolf", "giant-rat"] {
        game.world.story.bestiary.insert(foe.into(), 1);
    }
    game.console_command(r#"give_item("component-pouch", 1)"#);
    game.world.hero.level = 11;
    game.world.hero.spells.insert("polymorph".into());
    let my_turn = |g: &mut Game| {
        if g.heros_turn() {
            g.turn_command("end");
            frames(g, 2);
        }
        assert!(until(g, 20_000, |g| field(g, "combat").split(':').nth(1) == Some("player") && g.heros_turn()), "the hero's turn: {}", field(g, "combat"));
    };
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    my_turn(&mut game);
    assert_eq!(game.turn_command("cast polymorph Gob"), "ok", "{}", game.status());
    assert!({ frames(&mut game, 60); game.turn_command("menu").contains("Wolf") }, "the window with the beasts: {} {}", shape(&game), game.turn_command("menu"));
    assert_eq!(shape(&game), "-", "nothing before the choice");
    let menu = game.turn_command("menu");
    assert!(menu.contains("Wolf") && menu.contains("Giant Rat"), "{menu}");
    assert_eq!(game.turn_command("pick 0"), "ok");
    frames(&mut game, 5);
    assert!(shape(&game).starts_with("goblin>wolf"), "the wolf chosen: {}", shape(&game));
    // Closed with Esc: the weakest of them.
    my_turn(&mut game);
    game.world.hero.slots_spent = Default::default();
    assert_eq!(game.turn_command("cast polymorph Nab"), "ok", "{}", game.status());
    frames(&mut game, 60);
    assert_eq!(shape(&game), "-", "the first spell is over, the second waits");
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 5);
    assert!(shape(&game).starts_with("goblin>giant-rat"), "the weakest known: {}", shape(&game));
    // The hero played by the AI: no window.
    my_turn(&mut game);
    game.turn_command("ai player on");
    game.console_command(r#"cast_spell("polymorph", "Gob", true)"#);
    assert!(until(&mut game, 100, |g| shape(g).contains("goblin>") && !shape(g).contains("goblin>giant-rat")), "by itself: {}", shape(&game));
}

/// A spell of two damage types on one lying at 0 hit points is one hit: one failed death save, not one a type.
#[test]
fn a_spell_of_two_damage_types_fails_one_death_save() {
    if !crate::common::start("damage::a_spell_of_two_damage_types_fails_one_death_save", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("damage_two_types");
    let mut game = room(&tmp);
    join(&mut game, "fen");
    let mut d = rustpg_engine::skills::SpellDef::fresh("two-fold");
    d.range = rustpg_engine::skills::SpellRange::Feet(60);
    d.parts = ron::from_str(r#"[Save(ability: Dex, half: true), Damage(by_level: [(0, "2")], damage_type: Some(Fire)), Damage(by_level: [(0, "2")], damage_type: Some(Radiant))]"#).unwrap();
    game.project.db.spells.push(d);
    game.project.db.reindex();
    game.world.hero.spells.insert("two-fold".to_string());
    game.world.hero.prepared.push("two-fold".to_string());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let mine = |g: &Game| field(g, "combat").split(':').nth(1) == Some("player");
    for _ in 0..8 {
        assert!(until(&mut game, 4000, |g| mine(g) || field(g, "combat").split(':').nth(1) == Some("fen")), "{}", field(&game, "combat"));
        if mine(&game) {
            break;
        }
        assert_eq!(game.turn_command("end"), "ok");
        frames(&mut game, 2);
    }
    let saves = |g: &Game| field(g, "death_saves");
    // (A little at a time: all at once would kill him outright.)
    for _ in 0..200 {
        if !saves(&game).contains("fen:") {
            game.console_command(r#"heal_character("fen", -1)"#);
            frames(&mut game, 1);
        }
    }
    assert!(saves(&game).contains("fen:0/0"), "Fenwick is down: {}", game.status());
    assert_eq!(game.turn_command("cast two-fold fen"), "ok", "{}", game.status());
    frames(&mut game, 6);
    assert!(saves(&game).contains("fen:0/1"), "one hit: {} {}", saves(&game), game.turn_command("log 12"));
}
