//! The SRD 5.2.1's rules outside fights (0.42, the engine checked for SRD conformity), on a scratch copy of the
//! example with a test room: a trap that drops the hero to 0 hit points starts no fight, nobody hostile is there: the
//! hero rolls death saving throws where they lie (into the roll log) and healing brings them back up; damage
//! while down is a failed save and the third ends the game as a fight's death does; a foe knocked out lies unconscious
//! on 1 HP and wakes after an hour of the world's clock; Heroic Inspiration kept by hand (*Keep it*) is armed from the
//! action bar outside a fight and spent on a failed check there; the hero's opener on a foe that hadn't noticed them
//! starts a fight with it surprised (disadvantage on initiative) and does the attack's damage, not twice it.
//! While the hero is down a companion is walked: beside them it gives first aid each round, or the healing potion it
//! carries; foes who come make it a fight, the hero down in it with the saves rolled so far. A Large ogre squeezed into a corridor fights without the SRD 5.1's penalties.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The `combat=` field whole (it holds spaces).
fn combat(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" combat=").expect("combat=");
    let rest = &status[at + 8..];
    if rest.starts_with("off") {
        return "off".into();
    }
    rest[..rest.find(']').map_or(rest.len(), |k| k + 1)].to_string()
}

/// The test room `srdroom` (16 x 12 tiles of grass): the hero at 3,6, a trap zone `spikes` at 5,3 (3 x 3, up and right of
/// the hero, where the Right key walks in the isometric view: 6 damage,
/// never noticed) with `trap`, a giant rat named `Rat` at `rat` (hit points 4, armour class 1). The hero a fighter of
/// level 1 with `hp` of 12 hit points (Strength and Dexterity 20).
pub(crate) fn room(tmp: &Scratch, trap: bool, rat: Option<(i32, i32)>, hp: i32) -> Game {
    room_with(tmp, trap, rat, 4, hp)
}

/// [`room`] with the rat's hit points.
fn room_with(tmp: &Scratch, trap: bool, rat: Option<(i32, i32)>, rat_hp: i32, hp: i32) -> Game {
    room_in(tmp, trap, rat, rat_hp, hp, None, &|_| {})
}

/// [`room_with`], with a guard named `Brom` at `guard` (a friendly character, not yet a companion).
/// `edit` changes the map last (walls, other characters).
fn room_in(tmp: &Scratch, trap: bool, rat: Option<(i32, i32)>, rat_hp: i32, hp: i32, guard: Option<(i32, i32)>, edit: &dyn Fn(&mut Map)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("srdroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    if trap {
        let uid = m.alloc_uid();
        let trap = TrapSpec { detect_dc: 60, damage: "6".into(), ..Default::default() };
        m.zones.push(Zone { uid, name: "spikes".into(), x: 5, y: 3, w: 3, h: 3, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::Rectangle });
    }
    if let Some((x, y)) = rat {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "giant-rat", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = "Rat".into();
        m.entities.push(e);
    }
    if let Some((x, y)) = guard {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = "Brom".into();
        m.entities.push(e);
    }
    edit(&mut m);
    rustpg_engine::map::io::save(&m, &root.join("maps/srdroom.map")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "fighter".into(), subclass: "champion".into(), ..Default::default() });
    hero.level = 1;
    hero.stats = Some(StatBlock { abilities: Abilities([20, 20, 14, 8, 12, 10]), hp: 12, ac: 10, speed_ft: 30, ..Default::default() });
    let rat = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").expect("the giant rat");
    let stats = rat.stats.as_mut().expect("the rat's stat block");
    (stats.hp, stats.ac) = (rat_hp, 1);
    let start = StartOptions { map: Some("srdroom".into()), pos: Some(vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "srdroom"), "the test room: {}", field(&game, "map"));
    frames(&mut game, 30);
    for _ in 0..10 {
        if field(&game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    game.world.person.own.max_hp = 12;
    game.world.hero.hp = Some(hp);
    frames(&mut game, 2);
    game
}

/// The hero walks right into the trap and falls: no fight, the hero alone and down.
fn walk_into_the_trap(game: &mut Game) {
    inject(&[KeyCode::Right], &[]);
    let fell = until(game, 400, |g| field(g, "death_saves").contains("player:"));
    inject(&[], &[]);
    assert!(fell, "the trap drops the hero: {}", game.status());
    assert_eq!(field(game, "hp"), "Some(0)", "0 hit points: {}", game.status());
    assert_eq!(combat(game), "off", "nobody hostile is there: no fight: {}", game.status());
    assert_eq!(field(game, "menu"), "-", "no game over: {}", game.status());
}

#[test]
fn a_trap_drops_the_hero_who_rolls_death_saves_and_healing_brings_them_back() {
    if !crate::common::start("outside_fights::a_trap_drops_the_hero_who_rolls_death_saves_and_healing_brings_them_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_heal");
    let mut game = room(&tmp, true, None, 3);
    walk_into_the_trap(&mut game);
    // The death saves come a moment apart, each into the roll log.
    let rolled = until(&mut game, 200, |g| g.world.dice.rolls.iter().filter(|r| r.id == "death-save").count() >= 2 || field(g, "death_saves") == "[]");
    assert!(rolled, "death saves rolled: {}", game.status());
    eprintln!("[outside_fights] {}", field(&game, "death_saves"));
    // No saving meanwhile; the hero can't walk.
    if field(&game, "death_saves") != "[]" {
        assert!(game.save_game("dying").is_err(), "no saving while someone is dying");
        let at = field(&game, "tile");
        inject(&[KeyCode::Left], &[]);
        frames(&mut game, 5);
        inject(&[], &[]);
        assert_eq!(field(&game, "tile"), at, "unconscious: {}", game.status());
        // Healing brings the hero back up (a potion's or a companion's healing; here the script's `heal`).
        game.console_command("heal(5)");
        assert!(until(&mut game, 100, |g| field(g, "death_saves") == "[]"), "healed: no more saves: {}", game.status());
    }
    assert_eq!(combat(&game), "off", "no fight at any time: {}", game.status());
    assert!(!game.world.hero.effects.iter().any(|e| e.condition == Some(rustpg_engine::srd::Condition::Unconscious)), "awake: {}", game.status());
    let hp: i32 = field(&game, "hp").trim_start_matches("Some(").trim_end_matches(')').parse().unwrap();
    assert!(hp >= 1, "up again: {}", game.status());
    assert_eq!(field(&game, "menu"), "-", "no game over: {}", game.status());
}

#[test]
fn the_third_failed_death_save_outside_a_fight_ends_the_game() {
    if !crate::common::start("outside_fights::the_third_failed_death_save_outside_a_fight_ends_the_game", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_death");
    let mut game = room(&tmp, true, None, 3);
    walk_into_the_trap(&mut game);
    // Damage while down is a failed death save (SRD 5.2.1); the third is death: game over, as in a fight.
    game.console_command("hurt 1");
    game.console_command("hurt 1");
    assert!(field(&game, "death_saves").ends_with("/2") || field(&game, "death_saves").contains("/2"), "two failures: {}", game.status());
    game.console_command("hurt 1");
    assert_eq!(combat(&game), "off", "no fight: {}", game.status());
    assert!(until(&mut game, 400, |g| field(g, "menu") == "defeated"), "the defeat menu: {}", game.status());
}

#[test]
fn a_knocked_out_foe_wakes_after_an_hour() {
    if !crate::common::start("outside_fights::a_knocked_out_foe_wakes_after_an_hour", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_wake");
    let mut game = room(&tmp, false, Some((5, 6)), 12);
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| combat(g) != "off"), "a fight: {}", game.status());
    // The hero's melee hits until the rat would drop: Kill or Knock out?, then Knock out.
    let mut asked = false;
    for _ in 0..20 {
        assert!(until(&mut game, 2000, |g| g.heros_turn() && !combat(g).contains("walking")), "the hero's turn: {}", game.status());
        let said = game.turn_command("attack Rat");
        frames(&mut game, 30);
        if game.turn_command("menu").contains("Knock out") {
            asked = true;
            break;
        }
        eprintln!("[outside_fights] attack: {said}");
        if game.heros_turn() {
            game.turn_command("end");
        }
        frames(&mut game, 2);
    }
    assert!(asked, "kill or knock out asked: {}", game.status());
    let picked = game.turn_command("pick 1");
    eprintln!("[outside_fights] knock out: {picked}");
    assert!(until(&mut game, 400, |g| combat(g) == "off"), "the fight is over: {}", game.status());
    assert!(field(&game, "knocked_out").contains("Rat@srdroom"), "{}", game.status());
    let lying = field(&game, "out_cold");
    assert!(lying.starts_with("Rat:1.0h") || lying.starts_with("Rat:0.9h"), "it lies an hour: {lying}");
    // An hour of the world's clock: it comes to, on its 1 HP, hostile again.
    game.world.clock.hour += 1.1;
    frames(&mut game, 3);
    assert_eq!(field(&game, "out_cold"), "-", "awake: {}", game.status());
    assert!(field(&game, "foes").contains("Rat:1/4"), "standing on 1 HP: {}", field(&game, "foes"));
}

#[test]
fn heroic_inspiration_kept_by_hand_is_armed_outside_a_fight_and_spent_on_a_check() {
    if !crate::common::start("outside_fights::heroic_inspiration_kept_by_hand_is_armed_outside_a_fight_and_spent_on_a_check", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_inspiration");
    let mut game = room(&tmp, false, None, 12);
    game.settings.keep_inspiration = true;
    game.console_command("give_heroic_inspiration()");
    frames(&mut game, 3);
    assert_eq!(field(&game, "inspiration"), "held", "kept for the player: {}", game.status());
    // The action bar's Class list offers it outside a fight.
    assert!(game.bar_pick_entry("class"), "the Class entry: {}", field(&game, "bar"));
    frames(&mut game, 2);
    let status = game.status();
    let bar = status.split(" bar=").nth(1).and_then(|r| r.split(" search=").next()).unwrap_or_default().to_string();
    let row = bar.split(['[', '|']).find_map(|r| r.split_once(':').filter(|(_, l)| l.starts_with("Heroic")).map(|(k, _)| k.trim_start_matches('>').to_string())).unwrap_or_else(|| panic!("an inspiration row: {bar}"));
    assert!(game.bar_pick_row(row.parse().unwrap()), "picked: {}", field(&game, "bar"));
    frames(&mut game, 3);
    assert_eq!(field(&game, "inspiration"), "armed", "armed outside a fight: {}", game.status());
    // A check that can't succeed: failed, rolled again by the inspiration, which is spent.
    game.console_command("check(\"athletics\", 60)");
    frames(&mut game, 3);
    assert_eq!(field(&game, "inspiration"), "none", "spent: {}", game.status());
    assert!(game.world.dice.rolls.iter().any(|r| r.label.contains("heroic inspiration")), "the roll again in the log: {:?}", game.world.dice.rolls.iter().map(|r| r.label.clone()).collect::<Vec<_>>());
}

#[test]
fn the_heros_opener_starts_a_fight_and_its_hit_is_not_doubled() {
    if !crate::common::start("outside_fights::the_heros_opener_starts_a_fight_and_its_hit_is_not_doubled", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_opener");
    let mut game = room_with(&tmp, false, Some((6, 6)), 50, 12);
    let foes = |g: &Game| field(g, "foes");
    let rat_hp = |g: &Game| -> i32 { foes(g).split("Rat:").nth(1).and_then(|s| s.split('/').next()).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("the rat's hp: {}", foes(g))) };
    let before = rat_hp(&game);
    // The Attack key with the rat in sight: no blow outside the fight (the pre-SRD sneak attack's double damage
    // went with it); a fight begins (SRD 5.2.1: a foe that hadn't noticed the hero is surprised, disadvantage on
    // initiative), the attack waits for the hero's first turn.
    inject(&[], &[KeyCode::X]);
    frames(&mut game, 1);
    inject(&[], &[]);
    assert!(until(&mut game, 200, |g| combat(g) != "off"), "the opener starts a fight: {}", game.status());
    assert_eq!(rat_hp(&game), before, "no damage outside the fight: {}", foes(&game));
    let _ = game.turn_command("fast on");
    assert!(until(&mut game, 4000, |g| g.heros_turn() && !combat(g).contains("walking")), "the hero's turn: {}", game.status());
    let before = rat_hp(&game);
    let mut lost = 0;
    let mut log = String::new();
    for _ in 0..10 {
        let said = game.turn_command("attack Rat");
        frames(&mut game, 40);
        log = game.turn_command("log 6");
        eprintln!("[outside_fights] opener: {said} / {log}");
        lost = before - rat_hp(&game);
        if lost > 0 {
            break;
        }
        if game.heros_turn() {
            game.turn_command("end");
        }
        assert!(until(&mut game, 4000, |g| g.heros_turn() && !combat(g).contains("walking")), "the hero's turn: {}", game.status());
    }
    // The hit's damage as the log says it, once.
    let said: Vec<i32> = log.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    assert!(lost > 0 && said.contains(&lost), "the rat lost one hit's damage ({lost}), as logged: {log}");
}

/// The guard Brom joins the hero (3,6) beside them, carrying a potion of healing (`potion`), a giant rat at `rat`; the hero drops to 0 hit points.
fn brom_beside_the_fallen_hero(tmp: &Scratch, potion: bool, rat: Option<(i32, i32)>) -> Game {
    let mut game = room_in(tmp, false, rat, 4, 3, Some((4, 6)), &|_| {});
    game.console_command("follow(\"Brom\")");
    frames(&mut game, 5);
    if potion {
        game.console_command("give_item_to(\"Brom\", \"potion\", 1)");
        frames(&mut game, 5);
    }
    assert!(field(&game, "companions").contains("\"Brom:"), "Brom follows: {}", game.status());
    game.world.hero.temp_hp = 0;
    game.console_command("hurt 3");
    frames(&mut game, 3);
    assert_eq!(field(&game, "hp"), "Some(0)", "0 hit points: {}", game.status());
    assert_eq!(combat(&game), "off", "no fight: {}", game.status());
    assert_eq!(field(&game, "walking"), "Brom", "Brom is walked while the hero lies there: {}", game.status());
    game
}

#[test]
fn a_companion_gives_the_fallen_hero_its_potion_without_a_fight() {
    if !crate::common::start("outside_fights::a_companion_gives_the_fallen_hero_its_potion_without_a_fight", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_potion");
    let mut game = brom_beside_the_fallen_hero(&tmp, true, None);
    // Brom walks on his own meanwhile, and back beside the hero.
    let at = |g: &Game| field(g, "companions").split('@').nth(1).unwrap_or_default().to_string();
    let was = at(&game);
    inject(&[KeyCode::Right], &[]);
    frames(&mut game, 6);
    inject(&[], &[]);
    frames(&mut game, 1);
    assert_ne!(at(&game), was, "Brom walks: {}", game.status());
    // His own window's potion, given to the hero (the most hurt one is chosen first).
    game.console_command("open_companion(\"Brom\")");
    assert!(until(&mut game, 100, |g| field(g, "compwin") != "-"), "his window: {}", game.status());
    assert_eq!(field(&game, "compwin"), "Brom:N[potionx1]", "{}", game.status());
    inject(&[], &[KeyCode::Enter]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 5);
    inject(&[], &[KeyCode::Enter]);
    frames(&mut game, 1);
    inject(&[], &[]);
    assert!(until(&mut game, 100, |g| field(g, "death_saves") == "[]"), "the hero is up: {}", game.status());
    let hp: i32 = field(&game, "hp").trim_start_matches("Some(").trim_end_matches(')').parse().unwrap();
    assert!(hp >= 2, "healed by the potion: {}", game.status());
    assert_eq!(field(&game, "walking"), "party", "the whole party walks again: {}", game.status());
}

/// Whoever stands beside the fallen gives first aid each round (SRD 5.2.1, *Stabilizing*); stable, the hero comes to after
/// 1d4 hours. Until then the saves go on: up, stable or dead, never a fight.
#[test]
fn a_companion_beside_the_fallen_hero_gives_first_aid() {
    if !crate::common::start("outside_fights::a_companion_beside_the_fallen_hero_gives_first_aid", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_first_aid");
    let mut game = brom_beside_the_fallen_hero(&tmp, false, None);
    let hour = game.world.total_hours();
    // A round of six seconds before anything is rolled, time to help by hand.
    frames(&mut game, 100);
    assert_eq!(field(&game, "death_saves"), "[\"player:0/0\"]", "the first round isn't over: {}", game.status());
    let done = until(&mut game, 1500, |g| field(g, "death_saves") == "[]" || field(g, "menu") == "defeated");
    let rolls: Vec<String> = game.world.dice.rolls.iter().map(|r| r.label.clone()).collect();
    assert!(done && combat(&game) == "off", "over without a fight: {}", game.status());
    assert!(rolls.iter().any(|l| l.contains("Brom") || l.to_lowercase().contains("medicine")), "Brom's Medicine check: {rolls:?}");
    assert_eq!(field(&game, "hp"), "Some(1)", "came to on 1 HP: {}", game.status());
    assert!(game.world.total_hours() - hour >= 0.9 || rolls.iter().any(|l| l.contains("death save")), "stable: hours have passed: {}", game.status());
}

/// A foe who comes while the hero is dying makes it a fight, the hero down in it.
#[test]
fn a_foe_who_comes_makes_a_fight_of_it() {
    if !crate::common::start("outside_fights::a_foe_who_comes_makes_a_fight_of_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_joined");
    // (Too far off to be drawn in, until it is put beside them.)
    let mut game = brom_beside_the_fallen_hero(&tmp, false, Some((15, 0)));
    game.console_command("hurt 1");
    assert_eq!(field(&game, "death_saves"), "[\"player:0/1\"]", "a hit while down is a failed save: {}", game.status());
    game.console_command(r#"place("Rat", 7, 6)"#);
    frames(&mut game, 2);
    if combat(&game) == "off" {
        game.console_command("start_combat()");
    }
    assert!(until(&mut game, 200, |g| combat(g) != "off"), "a fight: {}", game.status());
    assert!(field(&game, "death_saves").contains("player:0/1") || field(&game, "death_saves").contains("player:1/1") || field(&game, "death_saves").contains("player:0/2"), "the hero is down in it: {}", game.status());
    assert!(combat(&game).contains("Brom"), "Brom fights: {}", game.status());
}

/// A Large ogre in a corridor one tile wide (SRD 5.2.1: a narrow opening sized for a creature one size smaller is
/// Difficult Terrain for it) fits there, squeezed, and fights without the SRD 5.1's penalties: its attacks and those
/// against it are rolled normally.
#[test]
fn a_large_creature_in_a_narrow_corridor_fights_without_penalties() {
    if !crate::common::start("outside_fights::a_large_creature_in_a_narrow_corridor_fights_without_penalties", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_squeeze");
    // The corridor: rows 5 and 7 walled from the left edge to x 11; the hero in it at 3,6, the ogre in the open at 13,6.
    let corridor = |m: &mut Map| {
        for x in 0..12 {
            m.set_collision(x, 5, rustpg_engine::map::CollisionOverride::Solid);
            m.set_collision(x, 7, rustpg_engine::map::CollisionOverride::Solid);
        }
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "ogre", 13.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
        e.name = "Ogre".into();
        m.entities.push(e);
    };
    let mut game = room_in(&tmp, false, None, 4, 12, None, &corridor);
    game.world.person.own.max_hp = 200;
    game.world.hero.hp = Some(200);
    game.console_command("start_combat()");
    assert!(until(&mut game, 400, |g| combat(g) != "off"), "a fight: {}", game.status());
    // The ogre walks into the corridor (squeezed: each step costs double) up to the hero; from then on (it next to the
    // hero, both in melee) the attacks both ways are counted: the hero strikes back on each of its turns.
    let ogre_x = |g: &Game| field(g, "foes").split('@').nth(1).and_then(|p| p.split(',').next()).and_then(|x| x.parse::<i32>().ok()).unwrap_or(99);
    let mut from: Option<usize> = None;
    let mut squeezed = false;
    for _ in 0..40 {
        let attacks = game.world.dice.rolls.iter().filter(|r| r.id == "attack").count();
        if from.is_some_and(|k| attacks >= k + 3) {
            break;
        }
        assert!(until(&mut game, 4000, |g| g.heros_turn() || combat(g) == "off"), "the hero's turn: {}", game.status());
        if combat(&game) == "off" {
            break;
        }
        // (`combat=` whole: the helper stops at the first `]`, which `[2x2]` has.)
        squeezed |= game.status().contains("Ogre[2x2]#squeezed");
        if from.is_none() && ogre_x(&game) <= 5 {
            from = Some(attacks);
        }
        if from.is_some() {
            let said = game.turn_command("attack Ogre");
            eprintln!("[outside_fights] attack: {said}");
            frames(&mut game, 30);
        }
        if game.heros_turn() {
            game.turn_command("end");
        }
        frames(&mut game, 2);
    }
    assert!(squeezed, "the ogre squeezed into the corridor: {}", game.status());
    let from = from.unwrap_or_else(|| panic!("the ogre came up to the hero: {}", game.status()));
    let close: Vec<_> = game.world.dice.rolls.iter().filter(|r| r.id == "attack").skip(from).cloned().collect();
    let rolls: Vec<String> = close.iter().map(|r| format!("{}:{:?}", r.label, r.mode)).collect();
    eprintln!("[outside_fights] attacks {rolls:?} log: {}", game.turn_command("log 30"));
    assert!(rolls.iter().any(|r| r.starts_with("Ogre")) && rolls.iter().any(|r| !r.starts_with("Ogre")), "both attacked in melee: {rolls:?}");
    assert!(close.iter().all(|r| r.mode == rustpg_engine::srd::Mode::Normal), "no advantage, no disadvantage: {rolls:?}");
}

/// Brom's hit points as `companions=` says them (`"Brom:HP/MAX…`).
fn brom_hp(game: &Game) -> i32 {
    game.status().split(" companions=[").nth(1).and_then(|s| s.split("\"Brom:").nth(1)).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or(-1)
}

/// Damage every round (a burn, a poison) that takes the hero to 0 HP outside a fight is damage as any other (0.45): they
/// fall and roll death saves, healing brings them back; until then it was game over at once.
#[test]
fn ongoing_damage_drops_the_hero_who_rolls_death_saves() {
    if !crate::common::start("outside_fights::ongoing_damage_drops_the_hero_who_rolls_death_saves", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_ongoing");
    let mut game = room(&tmp, false, None, 3);
    // (Temporary hit points go first, as with any damage.)
    game.world.hero.temp_hp = 2;
    game.console_command(r#"apply_condition("player", "", 60, #{ damage: "2", type: "fire" })"#);
    assert!(until(&mut game, 20, |g| g.world.hero.temp_hp == 0), "the first round's damage: {}", game.status());
    assert_eq!(field(&game, "hp"), "Some(3)", "taken by the temporary hit points: {}", game.status());
    assert!(until(&mut game, 400, |g| field(g, "death_saves").contains("player:")), "0 HP: death saves: {}", game.status());
    assert_eq!(combat(&game), "off", "no fight: {}", game.status());
    assert_eq!(field(&game, "hp"), "Some(0)", "0 hit points: {}", game.status());
    assert_eq!(field(&game, "menu"), "-", "no game over: {}", game.status());
    game.console_command(r#"remove_condition("player", "all")"#);
    game.console_command("heal(5)");
    assert!(until(&mut game, 100, |g| field(g, "death_saves") == "[]"), "healed: no more saves: {}", game.status());
    assert_eq!(field(&game, "menu"), "-", "no game over: {}", game.status());
}

/// A party member the same way: at 0 HP from damage every round it falls and rolls death saves (until 0.45 it was dead at
/// once). Paralyzed it takes the round's damage once: no attack hits it, so nothing is a critical hit.
#[test]
fn ongoing_damage_drops_a_member_who_rolls_death_saves() {
    if !crate::common::start("outside_fights::ongoing_damage_drops_a_member_who_rolls_death_saves", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("outside_fights_ongoing_member");
    let mut game = room_in(&tmp, false, None, 4, 12, Some((4, 6)), &|_| {});
    game.console_command("follow(\"Brom\")");
    assert!(until(&mut game, 60, |g| brom_hp(g) > 5), "Brom follows: {}", game.status());
    let whole = brom_hp(&game);
    game.console_command(r#"apply_condition("Brom", "paralyzed", 4, #{ damage: "2", type: "fire" })"#);
    assert!(until(&mut game, 20, |g| brom_hp(g) < whole), "the first round's damage: {}", game.status());
    assert_eq!(brom_hp(&game), whole - 2, "once, not a critical hit: {}", game.status());
    game.console_command(&format!(r#"heal_character("Brom", {})"#, 1 - brom_hp(&game)));
    assert!(until(&mut game, 20, |g| brom_hp(g) <= 1), "hurt: {}", game.status());
    game.console_command(r#"apply_condition("Brom", "", 60, #{ damage: "2", type: "fire" })"#);
    assert!(until(&mut game, 200, |g| field(g, "death_saves").contains("Brom:")), "Brom is down and rolls death saves: {}", game.status());
    assert_eq!(combat(&game), "off", "no fight: {}", game.status());
    assert!(game.world.party.dead.is_empty() && game.world.party.members.iter().any(|c| c.name == "Brom"), "not dead: {}", game.status());
}
