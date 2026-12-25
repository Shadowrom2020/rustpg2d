//! What a rogue of level 3, a Thief, does with its bonus action and its feet (SRD 5.2.1): in a fight against giant rats, Steady Aim gives the next attack roll of the turn advantage and takes the speed, only before moving; Fast Hands
//! picks the lock of a chest and disarms a found trap in reach, uses an item and casts from a wand, the action left. Its turn
//! played by the AI aims too. Second-Story Work jumps by Dexterity and climbs out of a chasm without a check. Scripts and
//! conditions ask for a feature by its id.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{runner, Cond, Condition};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton};
use rustpg_engine::ground::{ChasmFloor, MaterialDef};
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A room of grass, 20 x 12: the hero at (3, 6) with a chest locked at DC 12 beside them at (4, 5) and a trap of DC 12 at
/// (2, 7); two giant rats at (9, 6) and (9, 8); a chasm two tiles wide (10 ft, 20 ft deep) on columns 14
/// and 15. The hero, Strength 8 and Dexterity 30, is a Thief of level 3, or has no class.
fn room(tmp: &Scratch, class: bool) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(3);
    let mut project = Project::load(&root).expect("the example loads");
    let grass = project.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
    project.db.materials.push(MaterialDef { id: "t_chasm".into(), name: "Chasm".into(), depth: 128.0, floor: ChasmFloor::Dark, ..grass });
    let mut m = Map::new("rogueroom", 20, 12);
    let (g, chasm) = (m.material_value("grass").unwrap(), m.material_value("t_chasm").unwrap());
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 12.0 * 32.0), g);
    m.ground.paint_rect((14.0 * 32.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), chasm);
    for (name, x, y) in [("A", 9, 6), ("B", 9, 8)].into_iter().filter(|_| class) {
        let uid = m.alloc_uid();
        let mut rat = EntityInstance::new(uid, EntityKind::Character, "giant-rat", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        rat.name = name.into();
        m.entities.push(rat);
    }
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "locked_chest", 4.0 * 32.0 + 16.0, 5.0 * 32.0 + 31.0));
    let uid = m.alloc_uid();
    let trap = TrapSpec { detect_dc: 1, disarm_dc: 12, damage: "1d4".into(), ..Default::default() };
    m.zones.push(Zone { uid, name: "pit".into(), x: 2, y: 7, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::default() });
    rustpg_engine::map::io::save(&m, &root.join("maps/rogueroom.map")).unwrap();
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    if class {
        hero.class = Some(HeroClass { class: "rogue".into(), subclass: "thief".into(), ..Default::default() });
        hero.level = 3;
    }
    hero.stats = Some(StatBlock { abilities: Abilities([8, 30, 14, 10, 12, 10]), hp: 1000, ac: 30, speed_ft: 30, ..Default::default() });
    let rat = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").expect("the giant rat");
    let stats = rat.stats.as_mut().expect("the rat's stat block");
    (stats.hp, stats.ac) = (5000, 20);
    let mut game = Game::new(project, StartOptions { map: Some("rogueroom".into()), pos: Some(rustpg_engine::gfx::prelude::vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "rogueroom"), "the test room: {}", game.status());
    frames(&mut game, 60);
    for _ in 0..30 {
        if field(&game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    assert_eq!(field(&game, "levelup"), "-");
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    use rustpg_engine::defs::EquipSlot;
    use rustpg_engine::inventory::ItemStack;
    *game.world.hero.equipment.slot_mut(EquipSlot::Weapon) = Some(ItemStack::new("bow", 1));
    *game.world.hero.equipment.slot_mut(EquipSlot::Offhand) = None;
    game.world.give_item("arrows", 100);
    game
}

/// The turn as `combat=` says it: whose, moved/speed, what is left of action and bonus action.
fn turn(game: &Game) -> (String, String, String) {
    let c = field(game, "combat");
    let v: Vec<&str> = c.split(':').collect();
    let at = |k: usize| v.get(k).copied().unwrap_or_default().to_string();
    (at(1), at(2), at(3).split('@').next().unwrap_or_default().to_string())
}

/// The rats' turns over, the hero's come, nothing walking.
fn my_turn(game: &mut Game) {
    for _ in 0..3000 {
        if turn(game).0 == "player" && game.turn_command("specs") != "not the player's turn" {
            frames(game, 5);
            return;
        }
        frames(game, 1);
    }
    panic!("the hero's turn never came: {}", field(game, "combat"));
}

fn next_turn(game: &mut Game) {
    game.turn_command("end");
    frames(game, 2);
    my_turn(game);
}

/// The fight log's lines `line` (a `turn` command that answers "ok") adds.
fn act(game: &mut Game, line: &str) -> String {
    let lines = |g: &mut Game| g.turn_command("log 400").split(" | ").map(str::to_string).collect::<Vec<_>>();
    let before = lines(game).len();
    let said = game.turn_command(line);
    assert_eq!(said, "ok", "{line}: {}", field(game, "combat"));
    frames(game, 40);
    lines(game)[before..].join(" | ")
}

#[test]
fn a_thiefs_bonus_actions() {
    if !crate::common::start("rogue::a_thiefs_bonus_actions", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("rogue");
    let mut game = room(&tmp, true);
    assert!(field(&game, "traps").contains("pit:found"), "the trap beside them is seen: {}", field(&game, "traps"));
    game.console_command("give thieves-tools");
    game.console_command("give wand-of-magic-missiles");
    game.console_command("give torch");
    frames(&mut game, 30);
    game.turn_command("start");
    my_turn(&mut game);

    // Steady Aim: the bonus action, no speed, the next attack roll with advantage and only that one.
    let said = act(&mut game, "class steady-aim");
    assert!(said.contains("Steady Aim"), "{said}");
    assert_eq!((turn(&game).1.as_str(), turn(&game).2.as_str()), ("0/0", "A-"), "{}", field(&game, "combat"));
    assert!(field(&game, "class_fx").contains("steady"), "{}", game.status());
    assert_eq!(game.turn_command("move 3 7"), "Too far", "its speed is 0");
    game.world.dice.rolls.clear();
    act(&mut game, "attack A");
    let first = game.world.dice.rolls.iter().find(|r| r.label == "Alex: attack").cloned();
    eprintln!("[rogue] {:?}", game.world.dice.rolls.iter().map(|r| (&r.label, r.mode)).collect::<Vec<_>>());
    assert_eq!(first.map(|r| r.mode), Some(rustpg_engine::srd::Mode::Advantage));
    assert!(!field(&game, "class_fx").contains("steady"), "spent: {}", field(&game, "class_fx"));
    // (Dashing doesn't undo it, and the next turn has its speed again.)
    next_turn(&mut game);
    act(&mut game, "class steady-aim");
    act(&mut game, "action dash");
    assert_eq!(turn(&game).1, "0/0", "a dash of nothing");
    next_turn(&mut game);
    assert_eq!(turn(&game).1, "0/30");
    // Only before moving.
    assert_eq!(game.turn_command("move 3 7"), "ok");
    frames(&mut game, 40);
    assert_eq!(game.turn_command("class steady-aim"), "Only before moving");
    assert_eq!(game.turn_command("move 3 6"), "ok");
    frames(&mut game, 40);

    // Fast Hands: the lock of the chest beside them, then the trap, each a bonus action; the action stays.
    let said = act(&mut game, "class fast-hands-tools");
    eprintln!("[rogue] {said}");
    assert_eq!(turn(&game).2, "A-", "{}", field(&game, "combat"));
    assert!(field(&game, "traps").contains("pit:disarmed"), "the trap first: {} ({said})", field(&game, "traps"));
    next_turn(&mut game);
    game.world.dice.rolls.clear();
    let said = act(&mut game, "class fast-hands-tools");
    let labels: Vec<String> = game.world.dice.rolls.iter().map(|r| format!("{} {:?}", r.label, r.success)).collect();
    eprintln!("[rogue] {said} {labels:?} {}", field(&game, "props"));
    assert!(labels.iter().any(|l| l.contains("Thieves' Tools") && l.contains("true")), "{labels:?}");
    assert_eq!(turn(&game).2, "A-");
    next_turn(&mut game);
    assert_eq!(game.turn_command("class fast-hands-tools"), "No lock or trap in reach", "both are done");

    // An item that takes the Utilize action: the bonus action first, then the action, then no more.
    assert_eq!(game.turn_command("use wand-of-magic-missiles"), "ok");
    assert_eq!(game.turn_command("pick 0"), "ok", "{}", game.turn_command("menu"));
    frames(&mut game, 5);
    assert_eq!(turn(&game).2, "AB", "nothing cast yet: {}", field(&game, "combat"));
    press_enter(&mut game);
    assert_eq!(turn(&game).2, "A-", "the wand with the bonus action: {}", field(&game, "combat"));
    assert!(game.turn_command("log 20").contains("Magic Missile"), "{}", game.turn_command("log 20"));
    next_turn(&mut game);
    // Without the feature it takes the action.
    game.world.hero.class.as_mut().unwrap().subclass = String::new();
    frames(&mut game, 3);
    assert_eq!(game.turn_command("use wand-of-magic-missiles"), "ok");
    game.turn_command("pick 0");
    press_enter(&mut game);
    assert_eq!(turn(&game).2, "-B", "{}", field(&game, "combat"));
    game.world.hero.class.as_mut().unwrap().subclass = "thief".into();
    next_turn(&mut game);

    // Played by the AI it aims before it strikes a rat beside it.
    *game.world.hero.equipment.slot_mut(rustpg_engine::defs::EquipSlot::Weapon) = Some(rustpg_engine::inventory::ItemStack::new("dagger", 1));
    frames(&mut game, 2);
    let before = game.turn_command("log 400").matches("Steady Aim").count();
    game.turn_command("ai player on");
    frames(&mut game, 200);
    game.turn_command("ai player off");
    my_turn(&mut game);
    assert!(game.turn_command("log 400").matches("Steady Aim").count() > before, "{}", game.turn_command("log 40"));
}

/// Fast Hands in a pocket (0.45): the bonus action for a try at what a foe beside the thief carries, its coins first; one who
/// catches the hand is on guard, one who carries nothing and wears no clothes has no pocket.
#[test]
fn fast_hands_pick_a_pocket() {
    if !crate::common::start("rogue::fast_hands_pick_a_pocket", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("rogue_pocket");
    let mut game = room(&tmp, true);
    // (Rat A, a purse about its neck.)
    game.console_command(r#"give_item_to("A", "coin", 7)"#);
    game.console_command(r#"place("A", 4, 6)"#);
    game.console_command(r#"place("B", 4, 7)"#);
    frames(&mut game, 30);
    game.turn_command("start");
    my_turn(&mut game);
    let (money, action) = (game.world.money_cp(), turn(&game).2);
    assert_eq!(action, "AB");
    game.world.dice.rolls.clear();
    let said = act(&mut game, "class fast-hands-pocket A");
    assert!(game.world.dice.rolls.iter().any(|r| r.label.contains("Sleight of Hand") && r.success == Some(true)), "{:?}", game.world.dice.rolls);
    assert!(said.contains("Pick a pocket > Giant Rat unnoticed"), "{said}");
    assert_eq!(turn(&game).2, "A-", "the bonus action: {}", field(&game, "combat"));
    assert!(game.world.money_cp() > money, "its coins: {} after {money}", game.world.money_cp());
    next_turn(&mut game);
    assert_eq!(game.turn_command("class fast-hands-pocket B"), "No pocket to pick", "a rat with nothing");
}

/// A cell of two tiles, 2,6 and 3,6, whose only way out is a gate at 4,6 locked at DC 12; a rat outside.
fn cell(m: &mut Map, trap: bool) {
    use crate::testroom::put;
    for (x, y) in [(1, 5), (2, 5), (3, 5), (4, 5), (1, 6), (1, 7), (2, 7), (3, 7), (4, 7)] {
        put(m, EntityKind::Prop, "t_wall", "", x, y);
    }
    let gate = put(m, EntityKind::Prop, "t_gate", "gate", 4, 6);
    assert!(m.entities.iter().any(|e| e.uid == gate));
    if trap {
        let uid = m.alloc_uid();
        let trap = TrapSpec { detect_dc: 1, disarm_dc: 12, damage: "1d4".into(), ..Default::default() };
        m.zones.push(Zone { uid, name: "pit".into(), x: 2, y: 6, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::default() });
    }
}

/// The gate of [`cell`], and the thief: a rogue of level 3 with Dexterity 30.
fn gate_and_thief(p: &mut Project, thief: &str) {
    use rustpg_engine::defs::{LockSpec, OnUnlock, PropDef};
    let gate = PropDef { id: "t_gate".into(), name: "Gate".into(), solid: true, hitbox: [30.0, 30.0], lock: Some(LockSpec { pick_dc: 12, on_unlock: OnUnlock::Disappear, ..Default::default() }), ..Default::default() };
    p.db.props.push(PropDef { id: "t_wall".into(), lock: None, ..gate.clone() });
    p.db.props.push(gate);
    p.config.creation.enabled = false;
    let c = p.db.characters.iter_mut().find(|c| c.id == thief).expect("the thief");
    c.class = Some(HeroClass { class: "rogue".into(), subclass: "thief".into(), ..Default::default() });
    c.level = 3;
    c.stats = Some(StatBlock { abilities: Abilities([8, 30, 14, 10, 12, 10]), hp: 1000, ac: 30, speed_ft: 30, ..Default::default() });
    c.inventory.push(rustpg_engine::inventory::ItemStack::new("thieves-tools", 1));
}

/// A thief the AI plays uses thieves' tools with the bonus action it has left (0.45): shut in with a foe outside, the found trap
/// is disarmed and the gate's lock picked; so does a party member, with her own tools and check.
#[test]
fn the_ai_uses_thieves_tools() {
    if !crate::common::start("rogue::the_ai_uses_thieves_tools", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("rogue_ai");
    let mut game = crate::testroom::open(
        &tmp,
        "cell",
        20,
        (3, 6),
        |m| {
            cell(m, true);
            crate::testroom::put(m, EntityKind::Character, crate::testroom::FOE, "Foe", 8, 6);
        },
        |p| {
            let hero = p.config.player.clone();
            gate_and_thief(p, &hero);
            // (His levels after the start: their window would stand over the map's fade.)
            let c = p.db.characters.iter_mut().find(|c| c.id == hero).unwrap();
            (c.class, c.level) = (None, 1);
        },
    );
    game.console_command(r#"set_class("player", "rogue", 3)"#);
    frames(&mut game, 5);
    crate::testroom::take_levels(&mut game);
    game.world.hero.class.as_mut().unwrap().subclass = "thief".into();
    game.console_command("give thieves-tools");
    frames(&mut game, 30);
    assert!(field(&game, "traps").contains("pit:found"), "{}", field(&game, "traps"));
    game.turn_command("ai player on");
    game.turn_command("start");
    game.turn_command("fast");
    let gone = |g: &mut Game| crate::testroom::ask(g, r#"if is_locked("gate") { "shut" } else { "open" }"#) == "open";
    assert!(!gone(&mut game));
    let mut open = false;
    for _ in 0..300 {
        frames(&mut game, 20);
        open = open || gone(&mut game);
        if open {
            break;
        }
    }
    let log = game.turn_command("log 60");
    assert!(field(&game, "traps").contains("pit:disarmed"), "{} {log}", field(&game, "traps"));
    assert!(open, "the gate is open: {log}");

    // A party member the AI plays in the cell, the hero and the foe outside: her tools, her check.
    let tmp = Scratch::new("rogue_ai_member");
    let mut game = crate::testroom::open(
        &tmp,
        "cell2",
        20,
        (8, 6),
        |m| {
            cell(m, false);
            crate::testroom::put(m, EntityKind::Character, crate::testroom::FRIEND, "Friend", 3, 6);
            crate::testroom::put(m, EntityKind::Character, crate::testroom::FOE, "Foe", 11, 6);
        },
        |p| {
            gate_and_thief(p, crate::testroom::FRIEND);
            // (No spear to throw over the wall: then she would rather attack.)
            let c = p.db.characters.iter_mut().find(|c| c.id == crate::testroom::FRIEND).unwrap();
            *c.equipment.slot_mut(rustpg_engine::defs::EquipSlot::Weapon) = Some(rustpg_engine::inventory::ItemStack::new("club", 1));
        },
    );
    crate::testroom::hit_points(&mut game, 1000, 1000);
    game.console_command(r#"join_party("Friend")"#);
    frames(&mut game, 5);
    crate::testroom::take_levels(&mut game);
    assert!(!game.world.hero.inventory.slots.iter().flatten().any(|s| s.item == "thieves-tools"), "the hero has none");
    game.turn_command("start");
    game.turn_command("fast");
    game.turn_command("ai Friend on");
    let mut open = false;
    for _ in 0..4000 {
        if game.heros_turn() {
            game.turn_command("end");
        }
        frames(&mut game, 1);
        open = open || gone(&mut game);
        if open {
            break;
        }
    }
    let rolled: Vec<String> = game.world.dice.rolls.iter().map(|r| r.label.clone()).collect();
    let log = game.turn_command("log 60");
    assert!(open && rolled.iter().any(|l| l.contains("Thieves' Tools") && l.contains("Friend")), "she opened the gate herself: {rolled:?} {log}");
}

/// The aimed spell cast with Enter, on the foe the cursor is on.
fn press_enter(game: &mut Game) {
    for _ in 0..4 {
        inject(&[KeyCode::Enter], &[KeyCode::Enter]);
        frames(game, 1);
        inject(&[], &[]);
        frames(game, 10);
        if !field(game, "combat").contains("aim=") {
            break;
        }
    }
    frames(game, 60);
}

#[test]
fn second_story_work_jumps_by_dexterity_and_climbs() {
    if !crate::common::start("rogue::second_story_work_jumps_by_dexterity_and_climbs", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("rogue_story");
    let mut game = room(&tmp, false);
    let has = |g: &mut Game, id: &str| {
        let holds = runner::conditions_met(g, &[Condition::new(Cond::HasFeature { feature: id.into() })], &Default::default());
        g.console_command(&format!(r#"set_var("t_has", if has_feature("{id}") {{ 1 }} else {{ 0 }}); set_var("t_named", if has_feature("{id}", "player") {{ 1 }} else {{ 0 }}); set_var("t_nobody", if has_feature("{id}", "Nobody") {{ 1 }} else {{ 0 }})"#));
        frames(g, 2);
        assert_eq!((g.world.var("t_has") == 1, g.world.var("t_named") == 1, g.world.var("t_nobody")), (holds, holds, 0), "{id}: scripts say the same");
        holds
    };
    assert!(!has(&mut game, "second-story-work") && !has(&mut game, "thieves-cant"));
    // Strength 8 jumps 8 ft with a run-up, not the chasm's 10; the climb out of it asks for a check.
    let offered = |g: &mut Game| {
        let pos = g.tile_to_screen(17.0, 6.0);
        inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Right], down: vec![MouseButton::Right], ..Default::default() }));
        frames(g, 1);
        inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Right], ..Default::default() }));
        frames(g, 1);
        inject_mouse(None);
        frames(g, 2);
        field(g, "chasm_menu")
    };
    game.console_command(r#"place("player", 10, 6)"#);
    frames(&mut game, 60);
    assert_eq!(offered(&mut game), "-");
    assert!(game.status().contains("Too far to jump."), "{}", game.status());
    game.chasm_command("fall player 14 6");
    let menu = field(&game, "chasm_menu");
    assert!(menu.starts_with("climb:dc10"), "20 ft: DC 10: {menu}");
    assert!((0..60).any(|_| game.chasm_command("climb").starts_with("climbed")), "out again: {}", field(&game, "chasm"));
    frames(&mut game, 5);

    game.console_command(r#"set_class("player", "rogue", 3)"#);
    frames(&mut game, 5);
    for _ in 0..30 {
        if field(&game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    assert!(has(&mut game, "second-story-work") && has(&mut game, "thieves-cant"), "{}", game.status());
    game.console_command(r#"place("player", 10, 6)"#);
    frames(&mut game, 60);
    let jump = offered(&mut game);
    assert!(jump.starts_with("jump:10ft"), "by Dexterity 30: {jump}");
    let p = game.chasm_choice_pos("jump").expect("the jump row");
    inject_mouse(Some(MouseInject { pos: p, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos: p, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    assert!(until(&mut game, 400, |g| field(g, "tile") == "(17,6)"), "across: {}", field(&game, "tile"));
    game.chasm_command("fall player 14 6");
    let said = game.chasm_command("climb");
    assert!(said.starts_with("climbed") && said.contains(":dc0"), "no check: {said}");
}
