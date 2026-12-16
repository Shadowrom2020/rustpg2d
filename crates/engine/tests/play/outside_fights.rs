//! The SRD 5.2.1's rules outside fights (0.42, the engine checked for SRD conformity), on a scratch copy of the
//! example with a test room: a trap that drops the hero to 0 hit points opens the party's turns without foes, where
//! the hero rolls death saving throws (in the fight's log and the roll log) and healing brings them back up; damage
//! while down is a failed save and the third ends the game as a fight's death does; a foe knocked out lies unconscious
//! on 1 HP and wakes after an hour of the world's clock; Heroic Inspiration kept by hand (*Keep it*) is armed from the
//! action bar outside a fight and spent on a failed check there; the hero's opener on a foe that hadn't noticed them
//! starts a fight with it surprised (disadvantage on initiative) and does the attack's damage, not twice it.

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
fn room(tmp: &Scratch, trap: bool, rat: Option<(i32, i32)>, hp: i32) -> Game {
    room_with(tmp, trap, rat, 4, hp)
}

/// [`room`] with the rat's hit points.
fn room_with(tmp: &Scratch, trap: bool, rat: Option<(i32, i32)>, rat_hp: i32, hp: i32) -> Game {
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
    game.world.hero_own.max_hp = 12;
    game.world.player_hp = Some(hp);
    frames(&mut game, 2);
    game
}

/// The hero walks right into the trap and falls: the party's turns without foes, the hero alone and down.
fn walk_into_the_trap(game: &mut Game) {
    inject(&[KeyCode::Right], &[]);
    let fell = until(game, 400, |g| combat(g) != "off");
    inject(&[], &[]);
    assert!(fell, "the trap drops the hero: {}", game.status());
    assert_eq!(field(game, "hp"), "Some(0)", "0 hit points: {}", game.status());
    let c = combat(game);
    assert!(c.contains("player") && !c.contains("Rat"), "the party's turns, no foes: {c}");
    assert!(field(game, "death_saves").contains("player:"), "the hero rolls death saves: {}", game.status());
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
    // The death saves come a moment apart, each into the roll log and the fight's log.
    let rolled = until(&mut game, 200, |g| g.world.rolls.iter().filter(|r| r.id == "death-save").count() >= 2 || combat(g) == "off");
    assert!(rolled, "death saves rolled: {}", game.status());
    let log = game.turn_command("log 20");
    eprintln!("[outside_fights] {log} / {}", field(&game, "death_saves"));
    assert!(log.contains("death save"), "the saves in the fight's log: {log}");
    // Healing brings the hero back up (a potion's or a companion's healing; here the script's `heal`).
    if combat(&game) != "off" {
        game.console_command("heal(5)");
        assert!(until(&mut game, 100, |g| combat(g) == "off"), "healed: the turns end: {}", game.status());
    }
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
    assert_eq!(combat(&game), "off", "dead: the turns are over: {}", game.status());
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
    game.world.hour += 1.1;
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
    assert!(game.world.rolls.iter().any(|r| r.label.contains("heroic inspiration")), "the roll again in the log: {:?}", game.world.rolls.iter().map(|r| r.label.clone()).collect::<Vec<_>>());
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
