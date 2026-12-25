//! The script functions nothing called until 0.45 (120 of the API's 312, 28 of them only by unit tests), by the API's
//! sections: each called from the developer console in a made-up room, and what it answers or changes looked at. The room:
//! the hero at 3,6, an elf (drow), acolyte, a wizard of level 5; *Anna*, a friendly guard, at 6,6; *Wim* at 6,9 with a
//! daily schedule; *Foe*, hostile and far off, at 26,2; *Elder*, the example's elder, at 8,2; a merchant, *Trader*, at 3,2;
//! a crate named *box* at 10,3, a locked chest *safe* at 12,3, a trap *pit* at 12,9; a chasm on
//! columns 16 and 17; for one test a spawner zone *den* of two giant rats in the far corner.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityKind, ScheduleStop};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::ground::{ChasmFloor, MaterialDef};
use rustpg_engine::map::{Respawn, Zone, ZoneKind, ZoneShape};
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, click, list, press, put, run, text, FOE, FRIEND};

const SCRIPT: &str = r#"
fn t_aimed(x, y) { set_var("t_aim", x.floor().to_int() * 100 + y.floor().to_int()); }
"#;

fn room(tmp: &Scratch, den: bool) -> Game {
    let mut game = testroom::open(
        tmp,
        "functionroom",
        30,
        (3, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Anna", 6, 6);
            let wim = put(m, EntityKind::Character, FRIEND, "Wim", 6, 9);
            let stop = |hour, x, y| ScheduleStop { hour, x, y, facing: None, inside: false, map: String::new(), prop: String::new(), activity: None };
            m.entities.iter_mut().find(|e| e.uid == wim).unwrap().schedule = vec![stop(6.0, 6, 9), stop(14.0, 10, 9)];
            put(m, EntityKind::Character, FOE, "Foe", 26, 2);
            put(m, EntityKind::Character, "elder", "Elder", 8, 2);
            put(m, EntityKind::Character, "merchant_f", "Trader", 3, 2);
            put(m, EntityKind::Prop, "crate", "box", 10, 3);
            put(m, EntityKind::Prop, "locked_chest", "safe", 12, 3);
            let uid = m.alloc_uid();
            let trap = TrapSpec { detect_dc: 60, disarm_dc: 12, damage: "6".into(), ..Default::default() };
            m.zones.push(Zone { uid, name: "pit".into(), x: 12, y: 9, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::default() });
            if den {
                let uid = m.alloc_uid();
                m.zones.push(Zone { uid, name: "den".into(), x: 24, y: 8, w: 4, h: 3, kind: ZoneKind::Spawner { character: "giant-rat".into(), count: 2, respawn: Respawn::Never }, triggers: vec![], loot: None, shape: ZoneShape::default() });
            }
            let chasm = m.material_value("t_chasm").unwrap();
            m.ground.paint_rect((16.0 * 32.0, 0.0), (18.0 * 32.0, 12.0 * 32.0), chasm);
        },
        |p| {
            let grass = p.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
            p.db.materials.push(MaterialDef { id: "t_chasm".into(), name: "Chasm".into(), depth: 64.0, floor: ChasmFloor::Dark, ..grass });
            p.config.day_minutes = 0.0;
            p.config.rules.food_water = true;
            std::fs::write(p.root.join("scripts/t_functions.rhai"), SCRIPT).unwrap();
        },
    );
    let g = &mut game;
    let w = &mut g.world;
    w.person.abilities = Abilities([30, 14, 14, 18, 12, 8]);
    (w.person.race, w.person.background) = ("elf".into(), "acolyte".into());
    w.person.choices.insert("elven-lineage".into(), vec!["drow".into()]);
    w.person.languages = ["common".to_string(), "elvish".to_string()].into();
    w.person.resistances = ["poison".to_string()].into();
    w.hero.class = Some(HeroClass { class: "wizard".into(), subclass: "evoker".into(), ..Default::default() });
    w.hero.level = 5;
    w.hero.xp = 6500;
    testroom::hit_points(g, 200, 200);
    ask(g, "set_hour(10)");
    frames(g, 5);
    game
}

/// Each expression answers what stands beside it.
fn say(game: &mut Game, asked: &[(&str, &str)]) {
    for (line, answer) in asked {
        assert_eq!(ask(game, line), *answer, "{line}");
    }
}

fn num(game: &mut Game, line: &str) -> i64 {
    let said = ask(game, line);
    said.parse::<f64>().unwrap_or_else(|_| panic!("{line}: {said}")) as i64
}

fn tile(game: &Game, name: &str) -> (i32, i32) {
    let (x, y) = game.named_entity_tile(name).unwrap_or_else(|| panic!("no {name}"));
    (x as i32, y as i32)
}

#[test]
fn the_functions_on_the_heros_sheet_answer_and_change_it() {
    if !crate::common::start("every_function::the_functions_on_the_heros_sheet_answer_and_change_it", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_function_sheet");
    let mut game = room(&tmp, false);
    let g = &mut game;

    // Who the hero is.
    let version = env!("CARGO_PKG_VERSION").split('.').take(2).collect::<Vec<_>>().join(".");
    say(g, &[("api_version()", &version), ("player_race()", "elf"), ("background()", "acolyte"), (r#"race_choice("elven-lineage")"#, r#"["drow"]"#), (r#"race_choice("t_none")"#, "[]")]);
    say(g, &[(r#"knows_language("elvish")"#, "true"), (r#"knows_language("dwarvish")"#, "false"), (r#"has_resistance("poison")"#, "true"), (r#"has_resistance("fire")"#, "false")]);
    let sex = ask(g, "player_sex()");
    assert_eq!((ask(g, "is_male()"), ask(g, "is_female()")), ((sex == "male").to_string(), (sex == "female").to_string()), "{sex}");
    say(g, &[(r#"ability("str")"#, "30"), (r#"ability("cha")"#, "8")]);
    // The class.
    say(g, &[("class()", "wizard"), ("subclass()", "evoker"), ("class_level()", "5"), (r#"class_level("wizard")"#, "5"), (r#"class_level("bard")"#, "0"), ("classes()", r#"["wizard"]"#), ("proficiency()", "3"), ("hit_dice()", "5")]);
    say(g, &[(r#"has_feature("arcane-recovery")"#, "true"), (r#"has_feature("rage")"#, "false"), (r#"resource("rage")"#, "0")]);
    run(g, r#"set_class("player", "cleric", 1)"#, 5);
    say(g, &[("class()", "cleric"), ("level_up_pending()", "true")]);
    testroom::take_levels(g);
    say(g, &[("level_up_pending()", "false")]);
    run(g, r#"set_class("player", "barbarian", 1)"#, 5);
    testroom::take_levels(g);
    say(g, &[("class()", "barbarian"), (r#"resource("rage")"#, "2"), (r#"is_proficient("save:str")"#, "true")]);
    // Proficiencies, the armor class (10 + DEX 2 + CON 2 without armor), the passive check.
    say(g, &[(r#"set_proficient("arcana", true); is_proficient("arcana")"#, "true"), (r#"set_proficient("arcana", false); is_proficient("arcana")"#, "false")]);
    for slot in ["body", "offhand", "head", "clothing"] {
        run(g, &format!(r#"unequip("player", "{slot}")"#), 2);
    }
    say(g, &[("armor_class()", "14")]);
    say(g, &[(r#"set_proficient("perception", false); passive("perception")"#, "11"), (r#"set_proficient("perception", true); passive("perception")"#, "13"), (r#"passive("t_nothing")"#, "-1")]);
    // Feats, the alignment, the god.
    say(g, &[(r#"has_feat("alert")"#, "false")]);
    run(g, r#"give_feat("alert")"#, 5);
    say(g, &[(r#"has_feat("alert")"#, "true"), ("feats().contains(\"alert\")", "true")]);
    run(g, r#"set_alignment("lawful good")"#, 3);
    say(g, &[("alignment()", "lawful good"), ("alignment_law()", "lawful"), ("alignment_morality()", "good")]);
    run(g, r#"set_alignment_law("chaotic")"#, 3);
    say(g, &[("alignment()", "chaotic good")]);
    run(g, r#"set_alignment_morality("evil")"#, 3);
    say(g, &[("alignment()", "chaotic evil")]);
    run(g, r#"set_alignment("")"#, 3);
    say(g, &[("alignment()", ""), ("alignment_law()", ""), ("alignment_morality()", "")]);
    run(g, r#"set_god("brookwen")"#, 3);
    say(g, &[(r#"worships("brookwen")"#, "true"), (r#"worships("solenna")"#, "false"), (r#"worships("")"#, "true")]);
    // The faction and the standing with others.
    run(g, r#"set_faction("player", "elves"); set_faction("Anna", "dwarves")"#, 3);
    say(g, &[("player_faction()", "elves"), (r#"faction_of("player")"#, "elves"), (r#"faction_of("Anna")"#, "dwarves")]);
    let before = num(g, r#"standing("dwarves")"#);
    run(g, r#"change_standing("dwarves", -30)"#, 3);
    assert_eq!(num(g, r#"standing("dwarves")"#), before - 30);

    // Heroic Inspiration, one at a time.
    say(g, &[("has_heroic_inspiration()", "false"), ("give_heroic_inspiration()", "true"), ("has_heroic_inspiration()", "true"), ("take_heroic_inspiration()", "true"), ("take_heroic_inspiration()", "false"), ("has_heroic_inspiration()", "false")]);
    // A contagion, a curse, a magic item's attunement.
    g.console_command("infect player rat_bite_fever");
    say(g, &[(r#"has_disease("rat_bite_fever")"#, "true"), (r#"has_disease("")"#, "true")]);
    run(g, r#"cure_disease("rat_bite_fever")"#, 3);
    say(g, &[(r#"has_disease("rat_bite_fever")"#, "false")]);
    run(g, r#"curse("player", "t_hex")"#, 3);
    say(g, &[(r#"has_curse("t_hex")"#, "true"), (r#"has_curse("t_other")"#, "false"), (r#"has_curse("")"#, "true")]);
    run(g, r#"remove_curse("player")"#, 3);
    say(g, &[(r#"has_curse("")"#, "false")]);
    run(g, r#"give_item("ring-of-protection", 1)"#, 3);
    say(g, &[(r#"attuned("ring-of-protection")"#, "false"), (r#"attune("ring-of-protection")"#, "true"), (r#"attuned("ring-of-protection")"#, "true")]);
    // Eating: two days' worth.
    let unfed = g.world.hero.survival.food;
    run(g, "eat(2)", 3);
    assert!(g.world.hero.survival.food > unfed, "fed: {} -> {}", unfed, g.world.hero.survival.food);
    // The bestiary's count, an achievement, what can be made.
    let killed = num(g, &format!(r#"defeated_count("{FOE}")"#));
    run(g, "defeat_enemies()", 40);
    assert_eq!(num(g, &format!(r#"defeated_count("{FOE}")"#)), killed + 1);
    say(g, &[(r#"achievement_unlocked("cat_person")"#, "false")]);
    run(g, r#"unlock_achievement("cat_person")"#, 3);
    say(g, &[(r#"achievement_unlocked("cat_person")"#, "true"), (r#"can_craft("grind_flour")"#, "false")]);
    run(g, r#"give_item("wheat", 10)"#, 3);
    say(g, &[(r#"can_craft("grind_flour")"#, "true")]);
    assert_eq!(g.script_errors(), Vec::<String>::new());
}

#[test]
fn the_functions_of_magic_rolls_and_rests_answer_and_do_as_they_say() {
    if !crate::common::start("every_function::the_functions_of_magic_rolls_and_rests_answer_and_do_as_they_say", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_function_magic");
    let mut game = room(&tmp, false);
    let g = &mut game;

    // Spells: learned by the class's list, prepared, their slots spent and given back.
    say(g, &[(r#"knows_spell("mage-armor")"#, "false")]);
    run(g, r#"learn_spell("mage-armor"); learn_spell("magic-missile"); learn_spell("cure-wounds")"#, 3);
    say(g, &[(r#"knows_spell("mage-armor")"#, "true"), (r#"knows_spell("cure-wounds")"#, "false")]);
    // (One chosen: with none, the engine prepares the best itself.)
    g.world.hero.prepared = vec!["magic-missile".into()];
    say(g, &[(r#"is_prepared("mage-armor")"#, "false"), (r#"prepare_spell("mage-armor")"#, "true"), (r#"is_prepared("mage-armor")"#, "true")]);
    say(g, &[("spell_slots(1)", "4"), ("spell_slots(3)", "2"), ("spell_slots(4)", "0"), ("slots_left(1)", "4")]);
    run(g, r#"cast_spell("mage-armor")"#, 10);
    say(g, &[("slots_left(1)", "3")]);
    ask(g, "restore_slots()");
    say(g, &[("slots_left(1)", "4"), ("concentrating()", "")]);
    run(g, r#"learn_spell("invisibility"); cast_spell("invisibility", "player", true)"#, 20);
    say(g, &[("concentrating()", "invisibility")]);
    // Aimed by the player's next click.
    run(g, r#"aim("t_aimed")"#, 5);
    let at = g.tile_to_screen(7.0, 5.0);
    click(g, at);
    frames(g, 5);
    assert_eq!(g.world.var("t_aim"), 705);
    rustpg_engine::runtime::input::inject_mouse(None);

    // Rolls: against others, of everybody, the last search.
    say(g, &[(r#"group_check("athletics", 1)"#, "true"), (r#"group_check("athletics", 90)"#, "false"), ("search_roll()", "-1")]);
    // (Strength 30 against her 1: 11 to 30 against -4 to 15.)
    let won = (0..20).filter(|_| ask(g, r#"contest("athletics", "Anna")"#) == "true").count();
    assert!(won >= 15, "{won} of 20 contests won");
    let won = (0..20).filter(|_| ask(g, r#"contest("performance", "Anna", "athletics")"#) == "true").count();
    assert!(won > 0, "{won} of 20 with CHA 8 against her Strength 1");
    run(g, r#"lockpick(1, "t_pick")"#, 3);
    assert_eq!(g.world.var("t_pick"), 1);

    // By day and night, sneaking, sitting, asleep.
    say(g, &[("is_night()", "false")]);
    run(g, "set_hour(23)", 3);
    say(g, &[("is_night()", "true"), ("is_sneaking()", "false")]);
    press(g, KeyCode::V);
    frames(g, 5);
    say(g, &[("is_sneaking()", "true"), ("is_sitting()", "false"), ("is_sleeping()", "false")]);
    press(g, KeyCode::V);
    run(g, "defeat_enemies()", 60);
    let from = g.world.total_hours();
    run(g, "sleep(8)", 6);
    say(g, &[("is_sleeping()", "true")]);
    assert!(until(g, 400, |g| field(g, "busy") == "false"), "{}", g.status());
    say(g, &[("is_sleeping()", "false")]);
    assert!((g.world.total_hours() - from - 8.0).abs() < 0.1, "8 hours: {}", g.world.total_hours() - from);

    // A fall of 20 ft: 2d6.
    let hp = num(g, "player_hp()");
    run(g, "fall(20)", 3);
    let hurt = hp - num(g, "player_hp()");
    assert!((2..=12).contains(&hurt) && field(g, "fall") == format!("20ft:{hurt}"), "{hurt} {}", field(g, "fall"));

    // The fight's round, and who was knocked out.
    say(g, &[("combat_round()", "0"), (r#"knocked_out("Nobody")"#, "false")]);
    run(g, r#"set_faction("Anna", "monsters")"#, 5);
    run(g, "start_combat()", 5);
    assert!(until(g, 200, |g| field(g, "combat") != "off"), "{}", g.status());
    say(g, &[("combat_round()", "1")]);
    assert_eq!(g.script_errors(), Vec::<String>::new());
}

#[test]
fn the_functions_on_characters_and_things_answer_and_move_them() {
    if !crate::common::start("every_function::the_functions_on_characters_and_things_answer_and_move_them", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_function_world");
    let mut game = room(&tmp, false);
    let g = &mut game;

    // Their stat blocks, their shapes, what they carry, what they feel.
    say(g, &[(r#"npc_stat("Anna", "str")"#, "1"), (r#"npc_stat("Anna", "ac")"#, "1"), (r#"npc_stat("Anna", "hp")"#, "5000"), (r#"npc_stat("Anna", "speed")"#, "30"), (r#"npc_stat("Nobody", "ac")"#, "-1")]);
    run(g, r#"change_shape("Anna", "giant-rat")"#, 5);
    assert_ne!(num(g, r#"npc_stat("Anna", "str")"#), 1, "the rat's");
    run(g, r#"own_shape("Anna")"#, 5);
    say(g, &[(r#"npc_stat("Anna", "str")"#, "1"), ("player_carrying()", "")]);
    run(g, r#"carry("player", "crate")"#, 3);
    say(g, &[("player_carrying()", "crate")]);
    run(g, r#"stop_carrying("player")"#, 3);
    say(g, &[("player_carrying()", "")]);
    run(g, r#"emote("Anna", "joy", #{ seconds: -1 })"#, 5);
    assert_eq!(list(g, "emotes"), ["Anna:joy"]);
    run(g, r#"clear_emote("Anna")"#, 5);
    assert!(list(g, "emotes").is_empty(), "{:?}", list(g, "emotes"));

    // The party: who is in it, how she fights, where she waits, what she learns.
    say(g, &[("companion_count()", "0"), (r#"order_of("Anna")"#, ""), (r#"is_staying("Anna")"#, "false"), (r#"is_own_member("Anna")"#, "false")]);
    run(g, r#"follow("Anna")"#, 5);
    say(g, &[("companion_count()", "1"), (r#"order_of("Anna")"#, "attack")]);
    run(g, r#"order("Anna", "defend"); order("Anna", "stay")"#, 5);
    say(g, &[(r#"order_of("Anna")"#, "defend"), (r#"is_staying("Anna")"#, "true")]);
    run(g, r#"order("Anna", "follow")"#, 5);
    say(g, &[(r#"is_staying("Anna")"#, "false")]);
    run(g, r#"set_class("Anna", "cleric", 1)"#, 5);
    testroom::take_levels(g);
    run(g, r#"teach_spell("Anna", "cure-wounds")"#, 5);
    say(g, &[(r#"npc_knows_spell("Anna", "cure-wounds")"#, "true"), (r#"npc_knows_spell("Anna", "fire-bolt")"#, "false")]);
    run(g, r#"walk_alone("Anna")"#, 3);
    say(g, &[("walking()", "Anna")]);
    run(g, "walk_together()", 3);
    say(g, &[("walking()", "party")]);
    run(g, r#"stop_following("Anna")"#, 5);
    say(g, &[("companion_count()", "0")]);

    // The schedule and the patrol, off and on.
    run(g, r#"stop_schedule("Wim")"#, 3);
    run(g, "set_hour(15)", 60);
    assert_eq!(tile(g, "Wim"), (6, 9));
    run(g, r#"follow_schedule("Wim")"#, 3);
    assert!(until(g, 300, |g| tile(g, "Wim") == (10, 9)), "{:?}", list(g, "schedule"));
    run(g, r#"patrol("Anna", [[6, 2], [9, 6]])"#, 5);
    assert!(until(g, 60, |g| list(g, "patrol").iter().any(|p| p.starts_with("Anna"))), "{:?}", list(g, "patrol"));
    run(g, r#"stop_patrol("Anna")"#, 40);
    let stands = tile(g, "Anna");
    frames(g, 60);
    assert_eq!(tile(g, "Anna"), stands, "{:?}", list(g, "patrol"));

    // The stock of a merchant.
    run(g, r#"set_stock("Trader", "bread", 4)"#, 5);
    say(g, &[(r#"stock_of("Trader", "bread")"#, "4"), (r#"stock_of("Anna", "bread")"#, "0")]);
    run(g, r#"set_stock("Trader", "bread", 0)"#, 5);
    say(g, &[(r#"stock_of("Trader", "bread")"#, "0")]);
    // The worried elder's portrait while an event runs.
    run(g, r#"mood("Elder", "worried"); say("Elder", "Hm.")"#, 5);
    assert_eq!(field(g, "dialog"), "true");
    press(g, KeyCode::E);
    press(g, KeyCode::E);
    assert!(until(g, 100, |g| field(g, "dialog") == "false"));

    // Things: hit points, breaking, locks, the trap.
    let hp = num(g, r#"prop_hp("box")"#);
    assert!(hp > 0, "{hp}");
    say(g, &[(r#"prop_hp("nothing")"#, "-1"), (r#"is_locked("safe")"#, "true"), (r#"is_locked("box")"#, "false")]);
    run(g, r#"damage_prop("box", 1)"#, 3);
    assert_eq!(num(g, r#"prop_hp("box")"#), hp - 1);
    run(g, r#"damage_prop("box", 500, "poison")"#, 3);
    assert_eq!(num(g, r#"prop_hp("box")"#), hp - 1, "poison does nothing to a crate");
    run(g, r#"damage_prop("box", 500, "fire")"#, 3);
    assert!(list(g, "props").iter().any(|p| p.starts_with("crate:broken@")), "{:?}", list(g, "props"));
    run(g, r#"set_locked("safe", false)"#, 3);
    say(g, &[(r#"is_locked("safe")"#, "false"), (r#"trap_state("pit")"#, "armed"), (r#"trap_state("box")"#, "")]);
    run(g, r#"disarm_trap("pit")"#, 3);
    say(g, &[(r#"trap_state("pit")"#, "disarmed")]);

    // Damage around the hero.
    run(g, r#"place("Foe", 5, 4)"#, 1);
    let foe = num(g, r#"hp_of("Foe")"#);
    run(g, r#"damage_around(5, 4); damage_around(1, 1)"#, 2);
    assert_eq!(num(g, r#"hp_of("Foe")"#), foe - 5, "within 4 tiles, not within 1");
    run(g, "defeat_enemies()", 40);

    // The chasm: which tiles it is, who lies in it, out again.
    say(g, &[("is_chasm(16, 6)", "true"), ("is_chasm(15, 6)", "false"), (r#"in_chasm("player")"#, "false")]);
    g.chasm_command("fall player 16 6");
    frames(g, 5);
    say(g, &[(r#"in_chasm("player")"#, "true")]);
    // (The window that asks what to do down there holds the world: closed.)
    press(g, KeyCode::Escape);
    run(g, r#"climb_out("player")"#, 5);
    assert!(until(g, 100, |g| field(g, "chasm") == "-"), "{}", field(g, "chasm"));
    say(g, &[(r#"in_chasm("player")"#, "false")]);

    // The places of a world map.
    say(g, &[(r#"knows_place("emberbrook_region", "village")"#, "true"), (r#"knows_place("emberbrook_region", "old_mine")"#, "false"), ("journey_to()", ""), ("world_place()", "")]);
    ask(g, r#"know_place("emberbrook_region", "old_mine")"#);
    say(g, &[(r#"knows_place("emberbrook_region", "old_mine")"#, "true")]);
    assert_eq!(g.script_errors(), Vec::<String>::new());
}

fn rats(game: &Game) -> usize {
    list(game, "foes").iter().filter(|f| f.starts_with("giant-rat:")).count()
}

#[test]
fn a_chief_calls_a_fighter_who_runs_to_him() {
    if !crate::common::start("every_function::a_chief_calls_a_fighter_who_runs_to_him", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_function_rush");
    let mut game = room(&tmp, false);
    let g = &mut game;
    // (This side of the chasm, out of sight of the hero and of the elder; the others, foes of its faction too, away.)
    run(g, r#"set_active("Anna", false); set_active("Wim", false); set_active("Trader", false); place("player", 14, 10); place("Foe", 3, 10)"#, 40);
    let from = tile(g, "Foe");
    assert!(!list(g, "ai").iter().any(|a| a.contains("hunting")), "it knows of nobody: {:?}", list(g, "ai"));
    run(g, r#"rush_to("Foe", "Elder")"#, 5);
    assert!(list(g, "ai").iter().any(|a| a.contains("hunting")), "{:?}", list(g, "ai"));
    let near = |g: &Game| (tile(g, "Foe").0 - tile(g, "Elder").0).abs().max((tile(g, "Foe").1 - tile(g, "Elder").1).abs()) <= 2;
    assert!(until(g, 200, near), "from {from:?} to {:?}, the elder at {:?}", tile(g, "Foe"), tile(g, "Elder"));
}

#[test]
fn the_functions_of_the_screen_the_weather_and_the_story_show_what_they_say() {
    if !crate::common::start("every_function::the_functions_of_the_screen_the_weather_and_the_story_show_what_they_say", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_function_screen");
    let mut game = room(&tmp, true);
    let g = &mut game;

    // The camera: there, after a character, back.
    run(g, "camera_to(9, 4, #{ seconds: 0, wait: false }); wait(1)", 3);
    assert_eq!(field(g, "camera"), "tile:9,4");
    assert!(until(g, 60, |g| field(g, "busy") == "false"));
    run(g, r#"camera_follow("Anna", #{ seconds: 0 }); wait(1); camera_reset(0); wait(1)"#, 3);
    assert_eq!(field(g, "camera"), "follow:Anna");
    assert!(until(g, 30, |g| field(g, "camera") == "player") && field(g, "busy") == "true", "back while the event still waits: {}", field(g, "camera"));
    assert!(until(g, 60, |g| field(g, "busy") == "false"));
    // The screen: shaken, tinted and clear, a picture taken away.
    say(g, &[("player_facing()", "down")]);
    run(g, "shake(1, 2)", 2);
    assert_ne!(field(g, "shake"), "0.00", "{}", field(g, "shake"));
    run(g, r##"tint_screen("#c86432", 0)"##, 3);
    assert!(field(g, "screen").starts_with("tint:200,100,50"), "{}", field(g, "screen"));
    run(g, "clear_tint(0)", 5);
    assert!(field(g, "screen") == "-" || field(g, "screen").ends_with(",0.00"), "{}", field(g, "screen"));
    run(g, r#"show_image("title_logo", #{ wait: false }); wait(0.5); hide_image(); wait(1)"#, 3);
    assert_eq!(field(g, "image"), "title_logo:behind");
    assert!(until(g, 20, |g| field(g, "image") == "-") && field(g, "busy") == "true");
    assert!(until(g, 60, |g| field(g, "busy") == "false"));
    // The HUD: a map put on it, everything of the scripts away.
    let before = list(g, "hud").len();
    run(g, r#"hud_minimap("t_map", 10, 20, 120, #{ anchor: "top_right", tiles: 32 }); hud_text("t_line", 4, 5, "Hello")"#, 3);
    assert!(list(g, "hud").iter().any(|h| h == "t_map:minimap:120x32@top_right+10,20"), "{:?}", list(g, "hud"));
    assert_eq!(list(g, "hud").len(), before + 2);
    run(g, "hud_clear()", 3);
    assert_eq!(list(g, "hud").len(), before, "the plugins' stay: {:?}", list(g, "hud"));
    say(g, &[(r#"plugin_key_label("t_none")"#, "")]);
    say(g, &[(r#"plugin_key_label("minimap/toggle")"#, "N")]);
    let lights: usize = field(g, "lights").parse().unwrap();
    run(g, "player_light(5, 1, #{ flicker: true })", 3);
    assert_eq!(field(g, "lights").parse::<usize>().unwrap(), lights + 1);

    // Weather and wind.
    run(g, r#"set_weather("rain", 0.6)"#, 3);
    assert!(ask(g, "weather_intensity()").starts_with("0.6"), "{}", ask(g, "weather_intensity()"));
    run(g, r#"set_weather("none")"#, 3);
    say(g, &[("weather_intensity().to_int()", "0")]);
    let own = (ask(g, "wind_toward()"), ask(g, "wind_strength()"));
    run(g, r#"set_map_wind("functionroom", 270, 0.75)"#, 3);
    assert_eq!((num(g, "wind_toward()"), num(g, "wind_strength() * 100")), (270, 75));
    run(g, "reset_wind()", 3);
    assert_eq!((ask(g, "wind_toward()"), ask(g, "wind_strength()")), own);

    // Asked for a number; a line at the top; a variable set after the line before it was read.
    run(g, r#"input_number("How many?", "t_many", 1, 9)"#, 5);
    assert!(field(g, "input").starts_with("number:t_many="), "{}", field(g, "input"));
    press(g, KeyCode::Up);
    press(g, KeyCode::Enter);
    assert!(until(g, 40, |g| field(g, "input") == "-"), "{}", field(g, "input"));
    assert!((1..=9).contains(&g.world.var("t_many")), "{}", g.world.var("t_many"));
    run(g, r#"say_at("top", "Anna", "Up here."); queue_set_var("t_read", 1)"#, 60);
    assert_eq!((text(g, "dialog_text").as_str(), g.world.var("t_read")), ("Up here.", 0));
    press(g, KeyCode::E);
    press(g, KeyCode::E);
    assert!(until(g, 100, |g| g.world.var("t_read") == 1), "{}", g.status());

    // Music, a common event, a quest's next stage, spawners, the autosave.
    run(g, r#"play_music("music_village")"#, 3);
    run(g, r#"play_music_effect("fanfare_victory")"#, 2);
    assert!(field(g, "music_effect").starts_with("fanfare_victory:"), "{}", field(g, "music_effect"));
    run(g, r#"call_common("quest_reward")"#, 5);
    assert!(list(g, "emotes").iter().any(|e| e.ends_with(":joy")), "the reward's joy: {:?}", list(g, "emotes"));
    say(g, &[(r#"quest_stage("strange_lights")"#, "-1")]);
    run(g, r#"start_quest("strange_lights")"#, 5);
    say(g, &[(r#"quest_stage("strange_lights")"#, "0")]);
    run(g, r#"advance_quest("strange_lights")"#, 5);
    say(g, &[(r#"quest_stage("strange_lights")"#, "1")]);
    assert!(until(g, 100, |g| rats(g) == 2), "the den's rats: {:?}", list(g, "foes"));
    for (off, on) in [(r#"disable_spawners("functionroom")"#, r#"enable_spawners("functionroom")"#), (r#"disable_spawners("", "den")"#, r#"enable_spawners("", "den")"#)] {
        run(g, off, 5);
        assert_eq!(rats(g), 0, "{off}: {:?}", list(g, "foes"));
        run(g, on, 5);
        assert!(until(g, 100, |g| rats(g) == 2), "{on}: {:?}", list(g, "foes"));
    }
    assert!(until(g, 200, |g| field(g, "busy") == "false"));
    let saved = tmp.join("proj/saves/autosave.ron");
    let _ = std::fs::remove_file(&saved);
    run(g, "autosave()", 5);
    assert!(until(g, 40, |g| field(g, "autosave") == "saved") && saved.exists());
    inject(&[], &[]);
    assert_eq!(g.script_errors(), Vec::<String>::new());
}
