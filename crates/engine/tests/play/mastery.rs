//! Weapon mastery (SRD 5.2.1): a fighter's eight mastery properties in a fight against giant rats
//! (hit points enough for the whole fight; their armour class 1, so the hero's attacks hit unless
//! the die shows 1, or 60 for Graze, so they miss unless it shows 20): each property says so in the
//! fight's log and does what it does. The number of kinds a fighter knows by its level, the choices
//! and their changes after a long rest, Tactical Master's property, and a wizard holding a longsword
//! (no mastery: the class has no Weapon Mastery).

use std::collections::BTreeMap;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// Whose turn it is, from `combat=` (`R:WHO:…`).
fn whose(game: &Game) -> String {
    field(game, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

/// Plays the rats' turns (their AI) until the hero's comes, with nothing walking.
fn to_my_turn(game: &mut Game) {
    for _ in 0..3000 {
        if whose(game) == "player" && game.turn_command("specs") != "not the player's turn" && game.turn_command("log 1") != "no fight" {
            // (The turn's walk done: the move command answers.)
            frames(game, 5);
            return;
        }
        frames(game, 1);
    }
    panic!("the hero's turn never came: {}", field(game, "combat"));
}

/// What the hero holds, from `status`'s `equip=` (its slots in order: the right hand is the second).
fn held(game: &Game) -> Vec<String> {
    let s = game.status();
    let k = s.find(" equip=[").expect("equip=");
    let rest = &s[k + " equip=[".len()..];
    rest[..rest.find(']').unwrap()].split(", ").map(|x| x.trim_matches('"').to_string()).collect()
}

/// Puts `weapon` into the right hand (and `offhand` into the left, else nothing), as a test does it:
/// straight into the slots (in a fight a swap would cost the turn's object interaction).
fn hold(game: &mut Game, weapon: &str, offhand: Option<&str>) {
    use rustpg_engine::defs::EquipSlot;
    use rustpg_engine::inventory::ItemStack;
    *game.world.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new(weapon, 1));
    *game.world.equipment.slot_mut(EquipSlot::Offhand) = offhand.map(|o| ItemStack::new(o, 1));
    frames(game, 2);
    assert!(held(game).iter().any(|h| h == weapon), "{weapon} in hand: {:?}", held(game));
}

/// The hero's turn: `weapon` in the right hand (`offhand` in the left), then `line` (a `turn`
/// command); the fight log's lines from that turn; the turn ended after it with `end`.
fn act(game: &mut Game, weapon: &str, offhand: Option<&str>, line: &str, end: bool) -> String {
    to_my_turn(game);
    hold(game, weapon, offhand);
    let before = game.turn_command("log 400").matches(" | ").count();
    let said = game.turn_command(line);
    assert_eq!(said, "ok", "{line}: {said} ({})", field(game, "combat"));
    // (The walk up and the swing played out.)
    for _ in 0..400 {
        frames(game, 1);
        if game.turn_command("specs") != "not the player's turn" && !field(game, "combat").contains("walking") {
            break;
        }
    }
    frames(game, 20);
    let all = game.turn_command("log 400");
    let lines: Vec<&str> = all.split(" | ").collect();
    let out = lines[before.min(lines.len())..].join(" | ");
    eprintln!("[mastery] {weapon} {line}: {out}");
    if end {
        game.turn_command("end");
        frames(game, 2);
    }
    out
}

/// A test room: grass, the hero at (3, 6), three giant rats named A, B, C beside each other (none
/// without `rats`), the hero a fighter of `level` (Strength 30: +10) with 1000 hit points, the rats'
/// armour class `ac`; the weapons of the tests in the bag.
fn room(tmp: &Scratch, level: u32, ac: i32, rats: bool) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("masteryroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (name, x, y) in [("A", 4, 6), ("B", 5, 6), ("C", 5, 7)].into_iter().filter(|_| rats) {
        let uid = m.alloc_uid();
        let mut rat = EntityInstance::new(uid, EntityKind::Character, "giant-rat", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        rat.name = name.into();
        m.entities.push(rat);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/masteryroom.map")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "fighter".into(), subclass: "champion".into(), picks: BTreeMap::new() });
    hero.level = level;
    hero.stats = Some(StatBlock { abilities: Abilities([30, 14, 14, 8, 12, 10]), hp: 1000, ac: 10, speed_ft: 30, ..Default::default() });
    let rat = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").expect("the giant rat");
    let stats = rat.stats.as_mut().expect("the rat's stat block");
    stats.hp = 5000;
    stats.ac = ac;
    let mut game = Game::new(project, StartOptions { map: Some("masteryroom".into()), pos: Some(rustpg_engine::gfx::prelude::vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "masteryroom"), "the test room: {}", game.status());
    frames(&mut game, 60);
    // (The class's choices of each level up to `level`: the first options.)
    for _ in 0..30 {
        if field(&game, "levelup") == "-" {
            break;
        }
        let picks = game.levelup_command("");
        eprintln!("[mastery] level-up: {picks}");
        frames(&mut game, 3);
    }
    assert_eq!(field(&game, "levelup"), "-");
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    // (The fighter's gear: these weapons in the bag, equipped turn by turn.)
    let weapons = ["maul", "warhammer", "sword", "mace", "club", "greataxe", "dagger", "sickle", "greatsword", "iron_sword"];
    for w in weapons {
        game.console_command(&format!("give {w}"));
    }
    assert!(until(&mut game, 1000, |g| { let inv = g.status(); weapons.iter().all(|w| inv.contains(&format!("\"{w}\": 1"))) }), "the weapons in the bag: {}", field(&game, "inv"));
    game
}

#[test]
fn the_eight_mastery_properties_act_in_a_fight() {
    if !crate::common::start("mastery::the_eight_mastery_properties_act_in_a_fight", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("mastery");
    let mut game = room(&tmp, 9, 1, true);
    // A fighter of level 9 knows four kinds; none chosen, the places follow the weapons in hand.
    hold(&mut game, "maul", None);
    assert_eq!(game.mastery_command(""), "+maul:topple/4:changes=0", "{}", game.status());
    assert!(game.turn_command("specs").contains(":mastery=topple"), "{}", game.turn_command("specs"));

    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());

    // Cleave (greataxe): a second rat beside the first takes an attack too.
    let log = act(&mut game, "greataxe", None, "attack A", true);
    assert!(log.contains(": Cleave > "), "Cleave: {log}");

    // Topple (maul): Constitution save against 8 + 10 + 4 = 22, which a rat can't make: Prone.
    let log = act(&mut game, "maul", None, "attack A", true);
    assert!(log.contains(": Topple > Giant Rat (DC 22): Prone"), "Topple: {log}");

    // Push (warhammer): ten feet straight away.
    let log = act(&mut game, "warhammer", None, "attack B", true);
    assert!(log.contains(": Push > Giant Rat: 10 ft"), "Push: {log}");

    // Sap (longsword), Slow (club), Vex (shortsword): marks on the rat hit.
    let log = act(&mut game, "iron_sword", None, "attack A", true);
    assert!(log.contains(": Sap > Giant Rat"), "Sap: {log}");
    let log = act(&mut game, "club", None, "attack A", true);
    assert!(log.contains(": Slow > Giant Rat: -10 ft"), "Slow: {log}");
    let log = act(&mut game, "sword", None, "attack C", true);
    assert!(log.contains(": Vex > Giant Rat"), "Vex: {log}");

    // Nick (dagger, sickle in the left hand): the left hand's attack without the bonus action.
    // (Vex: the next attack on that rat (never knocked prone) rolls two dice, with advantage.)
    let log = act(&mut game, "dagger", Some("sickle"), "attack C", false);
    let hero = log.split(" | ").find(|l| !l.starts_with("Giant Rat") && l.contains("> Giant Rat: d20 (")).unwrap_or_default();
    let dice = hero.split("d20 (").nth(1).and_then(|r| r.split(')').next()).unwrap_or_default();
    assert!(dice.contains('/'), "the attack after Vex has advantage: {log}");
    let said = game.turn_command("offhand C");
    frames(&mut game, 60);
    let log = game.turn_command("log 4");
    eprintln!("[mastery] nick: {said} {log} {}", field(&game, "combat"));
    assert_eq!(said, "ok");
    assert!(log.contains("Nick"), "Nick: {log}");
    let fields: Vec<String> = field(&game, "combat").split(':').map(str::to_string).collect();
    assert!(fields.iter().any(|f| f.starts_with("-B") || f.starts_with("AB")), "the bonus action is still there after Nick: {fields:?}");
    game.turn_command("end");

    // Tactical Master (fighter 9): Push instead of the maul's Topple.
    assert_eq!(game.mastery_command("tactical push"), "ok +dagger:nick,+sickle:nick/4:changes=0:tactical=push");
    let log = act(&mut game, "maul", None, "attack A", true);
    assert!(log.contains(": Push > Giant Rat"), "Tactical Master's Push: {log}");
    assert!(!log.contains("Topple"), "Tactical Master's Push, not Topple: {log}");
}

#[test]
fn graze_choices_and_who_may_use_mastery() {
    if !crate::common::start("mastery::graze_choices_and_who_may_use_mastery", 640, 360, 1.0 / 20.0) {
        return;
    }
    // (No rats: a long rest wants nobody hostile about.)
    let tmp = Scratch::new("mastery-choices");
    let mut game = room(&tmp, 3, 1, false);
    // Level 3: three kinds. Chosen ones stay whatever is held; a change waits for a long rest.
    assert_eq!(game.mastery_command("choose greatsword"), "ok greatsword:graze/3:changes=0");
    assert_eq!(game.mastery_command("choose longsword"), "ok greatsword:graze,longsword:sap/3:changes=0");
    assert_eq!(game.mastery_command("choose shortsword"), "ok greatsword:graze,longsword:sap,shortsword:vex/3:changes=0");
    assert_eq!(game.mastery_command("choose maul"), "Give up a chosen one first");
    assert_eq!(game.mastery_command("drop shortsword"), "Change after a long rest");
    game.console_command("long_rest()");
    assert!(until(&mut game, 3000, |g| field(g, "masteries").ends_with(":changes=1")), "a long rest: {} {}", game.mastery_command(""), field(&game, "toasts"));
    assert_eq!(game.mastery_command("drop shortsword"), "ok greatsword:graze,longsword:sap/3:changes=0");
    assert_eq!(game.mastery_command("drop longsword"), "Change after a long rest", "a fighter changes one a long rest");
    assert_eq!(game.mastery_command("choose maul"), "ok greatsword:graze,longsword:sap,maul:topple/3:changes=0");
    // (A kind not chosen and no free place: the club in hand has no mastery; a chosen one has.)
    hold(&mut game, "club", None);
    assert!(!game.turn_command("specs").contains(":mastery="), "{}", game.turn_command("specs"));
    hold(&mut game, "maul", None);
    assert!(game.turn_command("specs").contains(":mastery=topple"), "{}", game.turn_command("specs"));

    // A wizard holding a longsword: no Weapon Mastery.
    game.console_command(r#"set_class("player", "wizard")"#);
    assert!(until(&mut game, 200, |g| field(g, "class").starts_with("wizard")), "{}", field(&game, "class"));
    hold(&mut game, "iron_sword", None);
    assert_eq!(game.mastery_command(""), "-");
    let specs = game.turn_command("specs");
    assert!(!specs.contains(":mastery="), "a wizard's longsword: {specs}");
    drop(game);

    // Graze (greatsword) against armour class 60: a miss still deals the Strength modifier (10).
    let tmp = Scratch::new("mastery-graze");
    let mut game = room(&tmp, 3, 60, true);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    let mut grazed = false;
    for _ in 0..3 {
        let log = act(&mut game, "greatsword", None, "attack A", true);
        if log.contains(": Graze > Giant Rat: 10") {
            grazed = true;
            break;
        }
    }
    assert!(grazed, "a miss with the greatsword grazes");
}
