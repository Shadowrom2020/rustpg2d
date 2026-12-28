//! The actions no event of the example, no play test and no playthrough stage used until 0.45 (37 of 120), each run by an
//! event of one made-up map (a custom event an action, fired by the script's `emit`) and looked at by what it changes for
//! the player: the hero's sheet, the characters and things of the room, the screen. The room: the hero at 3,6; *Anna*,
//! a friendly cleric, at 6,6; *Wim* at 6,9 with a daily schedule; *Foe*, hostile and far off at 26,2; a crate at 10,3 named
//! *box*; a trap zone *pit* at 12,9; a chasm on columns 16 and 17.

use rustpg_engine::alignment::{Law, Morality};
use rustpg_engine::camera::CameraAim;
use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityKind, Facing, ScheduleStop};
use rustpg_engine::events::{Action, FxSprite, VarOp};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::ground::{ChasmFloor, MaterialDef};
use rustpg_engine::map::{Wind, Zone, ZoneKind, ZoneShape};
use rustpg_engine::pictures::{Easing, PictureTargets};
use rustpg_engine::routes::RouteStep;
use rustpg_engine::runtime::input::inject_mouse;
use rustpg_engine::runtime::Game;
use rustpg_engine::script_ui::Anchor;
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, click, event, list, press, put, FOE, FRIEND};

const SCRIPT: &str = r#"
fn t_aimed(x, y) { set_var("t_aim_x", x.floor().to_int()); set_var("t_aim_y", y.floor().to_int()); }
fn t_landed(x, y) { set_var("t_landed", x.floor().to_int()); }
fn t_rang() { add_var("t_rang", 1); }
"#;

fn set(var: &str, value: i64) -> Action {
    Action::SetVar { name: var.into(), op: VarOp::Set, value }
}

/// The room with `events` (a name and its actions) on its map.
fn room(tmp: &Scratch, events: Vec<(&str, Vec<Action>)>) -> Game {
    let mut game = testroom::open(
        tmp,
        "actionroom",
        30,
        (3, 6),
        |m| {
            let anna = put(m, EntityKind::Character, FRIEND, "Anna", 6, 6);
            assert!(anna > 0);
            let wim = put(m, EntityKind::Character, FRIEND, "Wim", 6, 9);
            let stop = |hour, x, y| ScheduleStop { hour, x, y, facing: None, inside: false, map: String::new(), prop: String::new(), activity: None };
            m.entities.iter_mut().find(|e| e.uid == wim).unwrap().schedule = vec![stop(6.0, 6, 9), stop(14.0, 10, 9)];
            put(m, EntityKind::Character, FOE, "Foe", 26, 2);
            put(m, EntityKind::Prop, "crate", "box", 10, 3);
            let uid = m.alloc_uid();
            let trap = TrapSpec { detect_dc: 60, disarm_dc: 12, damage: "6".into(), ..Default::default() };
            m.zones.push(Zone { uid, name: "pit".into(), x: 12, y: 9, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::default() });
            let chasm = m.material_value("t_chasm").unwrap();
            m.ground.paint_rect((16.0 * 32.0, 0.0), (18.0 * 32.0, 12.0 * 32.0), chasm);
            for (name, actions) in events {
                event(m, name, actions);
            }
        },
        |p| {
            let grass = p.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
            p.db.materials.push(MaterialDef { id: "t_chasm".into(), name: "Chasm".into(), depth: 64.0, floor: ChasmFloor::Dark, ..grass });
            p.config.day_minutes = 0.0;
            std::fs::write(p.root.join("scripts/t_actions.rhai"), SCRIPT).unwrap();
        },
    );
    game.world.person.abilities = Abilities([30, 10, 14, 16, 10, 10]);
    testroom::hit_points(&mut game, 200, 200);
    ask(&mut game, "set_hour(10)");
    frames(&mut game, 5);
    game
}

/// The event `name` fired and run to its end.
fn go(game: &mut Game, name: &str) {
    ask(game, &format!(r#"emit("{name}")"#));
    frames(game, 2);
    assert!(until(game, 600, |g| field(g, "busy") == "false"), "{name} is over: {}", game.status());
    frames(game, 1);
}

/// The tile of the character `name`.
fn tile(game: &Game, name: &str) -> (i32, i32) {
    let (x, y) = game.named_entity_tile(name).unwrap_or_else(|| panic!("no {name}"));
    (x as i32, y as i32)
}

fn hp(game: &mut Game, name: &str) -> i32 {
    ask(game, &format!(r#"hp_of("{name}")"#)).parse().unwrap()
}

#[test]
fn the_actions_on_the_hero_change_the_sheet() {
    if !crate::common::start("every_action::the_actions_on_the_hero_change_the_sheet", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_action_hero");
    let check = |dc| Action::GroupCheck { what: "athletics".into(), dc, then: vec![set("t_group", 1)], otherwise: vec![set("t_group", 2)] };
    let mut game = room(
        &tmp,
        vec![
            ("roll", vec![Action::Roll { dice: "2d6+10".into(), var: "t_roll".into() }]),
            ("group_easy", vec![check(1)]),
            ("group_hard", vec![check(90)]),
            ("pick_easy", vec![Action::Lockpick { difficulty: 1, var: "t_pick".into() }]),
            ("pick_hard", vec![Action::Lockpick { difficulty: 60, var: "t_pick".into() }]),
            ("skill_on", vec![Action::SetSkill { skill: "stealth".into(), level: 1 }]),
            ("skill_off", vec![Action::SetSkill { skill: "stealth".into(), level: 0 }]),
            ("align", vec![Action::SetAlignment { law: Some(Law::Chaotic), morality: Some(Morality::Good) }]),
            ("align_law", vec![Action::SetAlignment { law: Some(Law::Lawful), morality: None }]),
            ("align_none", vec![Action::SetAlignment { law: None, morality: None }]),
            ("learn", vec![Action::LearnSpell { spell: "fire-bolt".into() }]),
            ("learn_not", vec![Action::LearnSpell { spell: "cure-wounds".into() }]),
            ("inspire", vec![Action::HeroicInspiration]),
            ("fall", vec![Action::Fall { feet: 30 }]),
            ("sleep", vec![Action::DefeatEnemies, Action::Sleep { hours: 8.0 }]),
            ("off", vec![Action::Off { action: Box::new(set("t_off", 1)) }, set("t_after_off", 1)]),
            ("parallel", vec![Action::Parallel { actions: vec![Action::Wait { seconds: 1.0 }, set("t_beside", 1)] }, set("t_at_once", 1)]),
            ("timer", vec![Action::StartTimer { name: "t_bell".into(), seconds: 1.0, shown: true, function: "t_rang".into(), event: "rung".into() }]),
            ("rung", vec![set("t_rung", 1)]),
            ("timer_stop", vec![Action::StartTimer { name: "t_dud".into(), seconds: 1.0, shown: false, function: "t_rang".into(), event: String::new() }, Action::StopTimer { name: "t_dud".into() }]),
            ("autosave", vec![Action::Autosave]),
        ],
    );
    let g = &mut game;

    go(g, "roll");
    assert!((12..=22).contains(&g.world.var("t_roll")), "2d6+10: {}", g.world.var("t_roll"));
    let shown = g.world.dice.rolls.last().map(|r| r.total);
    assert_eq!(shown, Some(g.world.var("t_roll")), "in the roll log: {}", field(g, "rolls"));
    go(g, "group_easy");
    assert_eq!(g.world.var("t_group"), 1, "everybody meets DC 1");
    go(g, "group_hard");
    assert_eq!(g.world.var("t_group"), 2, "nobody meets DC 90");
    go(g, "pick_easy");
    assert_eq!(g.world.var("t_pick"), 1);
    go(g, "pick_hard");
    assert_eq!(g.world.var("t_pick"), 0);

    go(g, "skill_on");
    assert!(field(g, "profs").split(',').any(|p| p == "stealth"), "{}", field(g, "profs"));
    go(g, "skill_off");
    assert!(!field(g, "profs").split(',').any(|p| p == "stealth"), "{}", field(g, "profs"));
    go(g, "align");
    assert_eq!(field(g, "alignment"), "chaotic-good:CG");
    go(g, "align_law");
    assert_eq!(field(g, "alignment"), "lawful-good:LG", "the morality stays");
    go(g, "align_none");
    assert_eq!(field(g, "alignment"), "-");

    // (Only what the hero's class lists.)
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    go(g, "learn");
    assert_eq!(ask(g, r#"knows_spell("fire-bolt")"#), "true");
    go(g, "learn_not");
    assert_eq!(ask(g, r#"knows_spell("cure-wounds")"#), "false", "no wizard's spell");
    assert_eq!(field(g, "inspiration"), "none");
    go(g, "inspire");
    assert_eq!(field(g, "inspiration"), "armed", "held, for the next failure");

    // Off: skipped, and what follows runs. Parallel: what follows doesn't wait for it.
    go(g, "off");
    assert_eq!((g.world.var("t_off"), g.world.var("t_after_off")), (0, 1));
    go(g, "parallel");
    assert_eq!((g.world.var("t_at_once"), g.world.var("t_beside")), (1, 0), "beside it, a second later");
    assert!(until(g, 40, |g| g.world.var("t_beside") == 1));

    // The timer: on the screen while it runs, then its function and its event once; a stopped one runs nothing.
    go(g, "timer");
    assert!(list(g, "timers").iter().any(|t| t.starts_with("t_bell:") && t.ends_with("+shown")), "{:?}", list(g, "timers"));
    assert_eq!(g.world.var("t_rang"), 0);
    assert!(until(g, 40, |g| g.world.var("t_rung") == 1), "{:?}", list(g, "timers"));
    go(g, "timer_stop");
    assert!(list(g, "timers").is_empty(), "{:?}", list(g, "timers"));
    frames(g, 40);
    assert_eq!(g.world.var("t_rang"), 1, "the stopped one never rang");

    // A fall of 30 ft: 3d6, and prone.
    go(g, "fall");
    let fell = field(g, "fall");
    let damage: i32 = fell.strip_prefix("30ft:").and_then(|d| d.parse().ok()).unwrap_or_else(|| panic!("fall={fell}"));
    assert!((3..=18).contains(&damage), "3d6: {damage}");
    assert_eq!(g.world.hero.hp, Some(200 - damage));
    assert_eq!(ask(g, r#"has_condition("prone")"#), "true");

    // The night's sleep: eight hours on, whole again.
    frames(g, 100);
    let from = g.world.total_hours();
    go(g, "sleep");
    let slept = g.world.total_hours() - from;
    assert!((slept - 8.0).abs() < 0.1, "8 hours: {slept}");
    let max: i32 = ask(g, "player_max_hp()").parse().unwrap();
    assert_eq!(g.world.hero.hp, Some(max), "rested");

    // The autosave: written once the event is over.
    let saved = tmp.join("proj/saves/autosave.ron");
    let _ = std::fs::remove_file(&saved);
    go(g, "autosave");
    assert!(until(g, 40, |g| field(g, "autosave") == "saved") && saved.exists(), "autosave={}", field(g, "autosave"));
}

#[test]
fn the_actions_on_characters_and_things_move_heal_and_break_them() {
    if !crate::common::start("every_action::the_actions_on_characters_and_things_move_heal_and_break_them", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_action_world");
    let mut game = room(
        &tmp,
        vec![
            ("approach", vec![Action::Approach { target: "Anna".into(), to: "player".into() }]),
            (
                "route",
                vec![
                    Action::MoveRoute {
                        target: "Anna".into(),
                        steps: vec![RouteStep::Move { dir: Facing::Down, tiles: 2 }, RouteStep::Jump { dx: 2, dy: 0 }, RouteStep::Script { function: "t_rang".into() }, RouteStep::Turn { dir: Facing::Up }],
                        repeat: false,
                        skip_blocked: true,
                        wait: true,
                    },
                    set("t_route_done", 1),
                ],
            ),
            ("schedule_off", vec![Action::Schedule { target: "Wim".into(), active: false }]),
            ("schedule_on", vec![Action::Schedule { target: "Wim".into(), active: true }]),
            ("join", vec![Action::Companion { target: "Anna".into(), join: true }]),
            ("leave", vec![Action::Companion { target: "Anna".into(), join: false }]),
            ("teach", vec![Action::TeachSpell { target: "Anna".into(), spell: "cure-wounds".into() }]),
            ("teach_not", vec![Action::TeachSpell { target: "Anna".into(), spell: "fire-bolt".into() }]),
            ("around", vec![Action::DamageAround { damage: 7, radius: 4.0, damage_type: None }]),
            ("heal_area", vec![Action::HealArea { x: 3.5, y: 6.5, radius: 5.0, amount: 9 }]),
            ("douse", vec![Action::Douse { x: 3.5, y: 6.5, radius: 5.0 }]),
            ("box", vec![Action::DamageProp { target: "box".into(), amount: 500, damage_type: None }]),
            ("disarm", vec![Action::DisarmTrap { target: "pit".into() }]),
            ("climb", vec![Action::ClimbOut { target: "player".into() }]),
        ],
    );
    let g = &mut game;

    // Approach: she stands beside the hero, and both look at each other.
    go(g, "approach");
    assert_eq!(tile(g, "Anna"), (4, 6), "a tile before the hero");
    assert_eq!(ask(g, "player_facing()"), "right");
    // The route: two down, a jump two to the right, the script, and only then does the event go on.
    let rang = g.world.var("t_rang");
    go(g, "route");
    assert_eq!((tile(g, "Anna"), g.world.var("t_rang"), g.world.var("t_route_done")), ((6, 8), rang + 1, 1));
    assert!(list(g, "routes").is_empty(), "{:?}", list(g, "routes"));

    // The schedule off: the hour of the next stop comes and he stays; on again: he goes.
    assert!(list(g, "schedule").iter().any(|s| s.starts_with("Wim:06:00@6,9")), "{:?}", list(g, "schedule"));
    go(g, "schedule_off");
    ask(g, "set_hour(15)");
    frames(g, 100);
    assert_eq!(tile(g, "Wim"), (6, 9), "{:?}", list(g, "schedule"));
    go(g, "schedule_on");
    assert!(until(g, 300, |g| tile(g, "Wim") == (10, 9)), "{:?}", list(g, "schedule"));

    // The companion joins, learns what her class lists and no more, and leaves.
    go(g, "join");
    assert_eq!(ask(g, r#"is_companion("Anna")"#), "true");
    ask(g, r#"set_class("Anna", "cleric", 1)"#);
    frames(g, 5);
    testroom::take_levels(g);
    go(g, "teach");
    assert_eq!(ask(g, r#"npc_knows_spell("Anna", "cure-wounds")"#), "true");
    go(g, "teach_not");
    assert_eq!(ask(g, r#"npc_knows_spell("Anna", "fire-bolt")"#), "false", "no cleric's spell");

    // Healing in an area: the hero and she, both hurt. Not who stands outside it.
    g.world.hero.hp = Some(100);
    ask(g, r#"heal_character("Anna", -2); heal_character("Wim", -20)"#);
    frames(g, 5);
    let (anna, wim) = (hp(g, "Anna"), hp(g, "Wim"));
    go(g, "heal_area");
    assert_eq!((g.world.hero.hp, hp(g, "Anna"), hp(g, "Wim")), (Some(109), anna + 2, wim), "within 5 tiles, up to their most");
    // Water over the hero, on fire.
    rustpg_engine::srd::conditions::apply_buff(&mut g.world.hero.effects, rustpg_engine::srd::conditions::Buff::Burning, 0.0, "t_fire");
    go(g, "douse");
    assert!(!rustpg_engine::srd::conditions::burning(&g.world.hero.effects), "{:?}", g.world.hero.effects);
    go(g, "leave");
    assert_eq!(ask(g, r#"is_companion("Anna")"#), "false");

    // Damage around the hero: the foe out of its reach is unhurt, near it is hurt; the hero never.
    let foe = hp(g, "Foe");
    go(g, "around");
    assert_eq!(hp(g, "Foe"), foe, "too far off");
    ask(g, r#"place("Foe", 5, 4)"#);
    frames(g, 1);
    go(g, "around");
    assert_eq!((hp(g, "Foe"), g.world.hero.hp), (foe - 7, Some(109)));
    ask(g, "defeat_enemies()");
    frames(g, 40);

    // The crate breaks; the trap is no danger any more.
    go(g, "box");
    assert!(list(g, "props").iter().any(|p| p.starts_with("crate:broken@10,3")), "{:?}", list(g, "props"));
    assert_eq!(ask(g, r#"trap_state("pit")"#), "armed");
    go(g, "disarm");
    assert_eq!(ask(g, r#"trap_state("pit")"#), "disarmed");
    ask(g, r#"place("player", 12, 9)"#);
    frames(g, 20);
    assert_eq!(g.world.hero.hp, Some(109), "it doesn't spring");

    // Out of the chasm: Strength 30 (+10) against DC 10.
    g.chasm_command("fall player 16 6");
    frames(g, 5);
    assert_eq!(ask(g, r#"in_chasm("player")"#), "true", "{}", field(g, "chasm"));
    // (The window that asks what to do down there holds the world: closed.)
    press(g, KeyCode::Escape);
    go(g, "climb");
    assert!(until(g, 100, |g| field(g, "chasm") == "-"), "{}", field(g, "chasm"));
    assert_eq!(ask(g, r#"in_chasm("player")"#), "false");
}

#[test]
fn the_actions_on_the_screen_show_move_and_take_away() {
    if !crate::common::start("every_action::the_actions_on_the_screen_show_move_and_take_away", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_action_screen");
    let sprite = FxSprite { texture: "fireball".into(), ..Default::default() };
    let mut game = room(
        &tmp,
        vec![
            ("camera", vec![Action::Camera { aim: CameraAim::Tile { x: 9, y: 4 }, seconds: 0.5, easing: Easing::InOut, zoom: 2.0, wait: true }, Action::Wait { seconds: 1.0 }]),
            ("camera_follow", vec![Action::Camera { aim: CameraAim::Follow { target: "Anna".into() }, seconds: 0.0, easing: Easing::Linear, zoom: 1.0, wait: true }, Action::Wait { seconds: 1.0 }]),
            ("picture", vec![Action::ShowPicture { layer: 3, texture: "title_logo".into(), frame: 0, anchor: Anchor::TopLeft, on_map: false, x: 20.0, y: 30.0, scale: 1.0, opacity: 1.0, rotation: 0.0, tint: [255; 3], blend: Default::default() }]),
            ("picture_move", vec![Action::MovePicture { layer: 3, to: PictureTargets { x: Some(120.0), opacity: Some(0.5), ..Default::default() }, seconds: 0.5, easing: Easing::Linear, wait: true }, set("t_moved", 1)]),
            ("picture_gone", vec![Action::ErasePicture { layer: 3 }]),
            ("tint", vec![Action::TintScreen { color: [200, 100, 50, 128], seconds: 0.0, wait: false }]),
            ("flash", vec![Action::FlashScreen { color: [255, 255, 255, 255], seconds: 1.0 }]),
            ("image", vec![Action::ShowImage { texture: "title_logo".into(), wait: false, scroll: false, speed: 40.0, scale: 0.0 }, Action::Wait { seconds: 1.0 }, Action::HideImage, Action::Wait { seconds: 1.0 }]),
            ("light_at", vec![Action::LightAt { x: 8.5, y: 5.5, radius: 4.0, seconds: 1.0, color: [255, 200, 120], flicker: false }]),
            ("player_light", vec![Action::PlayerLight { radius: 5.0, seconds: 1.0, color: [255, 200, 120], flicker: true }]),
            ("wind", vec![Action::SetWind { map: String::new(), wind: Some(Wind { toward: 450.0, strength: 0.8 }) }]),
            ("wind_own", vec![Action::SetWind { map: String::new(), wind: None }]),
            ("fly", vec![Action::Fly { sprite, x: 9.5, y: 6.5, speed: 10.0, function: "t_landed".into() }]),
            ("aim", vec![Action::Aim { function: "t_aimed".into() }]),
            ("cutscene_end", vec![Action::SetUiVisible { visible: false }, Action::EndCutscene, set("t_cut", 1)]),
        ],
    );
    let g = &mut game;
    let fire = |g: &mut Game, name: &str| {
        ask(g, &format!(r#"emit("{name}")"#));
        frames(g, 2);
    };

    fire(g, "camera");
    assert_eq!(field(g, "camera"), "tile:9,4@2x>", "on its way");
    assert!(until(g, 20, |g| field(g, "camera") == "tile:9,4@2x"), "there: {}", field(g, "camera"));
    assert!(until(g, 100, |g| field(g, "camera") == "player"), "and back when the event is over: {}", field(g, "camera"));
    fire(g, "camera_follow");
    assert_eq!(field(g, "camera"), "follow:Anna");
    assert!(until(g, 100, |g| field(g, "camera") == "player" && field(g, "busy") == "false"));

    go(g, "picture");
    assert_eq!(list(g, "pictures"), ["3:title_logo@20,30:1.00"]);
    fire(g, "picture_move");
    assert!(list(g, "pictures")[0].ends_with('>') && g.world.var("t_moved") == 0, "on its way: {:?}", list(g, "pictures"));
    assert!(until(g, 40, |g| g.world.var("t_moved") == 1));
    assert_eq!(list(g, "pictures"), ["3:title_logo@120,30:0.50"], "what isn't named stays");
    go(g, "picture_gone");
    assert!(list(g, "pictures").is_empty());

    go(g, "tint");
    assert_eq!(field(g, "screen"), "tint:200,100,50,0.50");
    fire(g, "flash");
    assert!(field(g, "screen").contains(";flash:0."), "{}", field(g, "screen"));
    assert!(until(g, 40, |g| field(g, "screen") == "tint:200,100,50,0.50"), "the flash is over, the tint stays: {}", field(g, "screen"));

    fire(g, "image");
    assert_eq!(field(g, "image"), "title_logo:behind");
    assert!(until(g, 40, |g| field(g, "image") == "-") && field(g, "busy") == "true", "taken away before the event ends: {}", field(g, "image"));
    assert!(until(g, 60, |g| field(g, "busy") == "false"));

    let lights: usize = field(g, "lights").parse().unwrap();
    go(g, "light_at");
    assert!(list(g, "fx").contains(&"light@8.5,5.5".to_string()), "{:?}", list(g, "fx"));
    assert!(until(g, 60, |g| !list(g, "fx").iter().any(|f| f.starts_with("light@"))), "gone after its second: {:?}", list(g, "fx"));
    go(g, "player_light");
    assert_eq!(field(g, "lights").parse::<usize>().unwrap(), lights + 1, "one light more");
    assert!(until(g, 60, |g| field(g, "lights").parse::<usize>().unwrap() == lights), "and out again");

    let own = field(g, "wind");
    assert!(own.ends_with("(map)"), "{own}");
    go(g, "wind");
    assert_eq!(field(g, "wind"), "90deg:0.80(set)", "450 degrees is 90");
    go(g, "wind_own");
    assert_eq!(field(g, "wind"), own);

    // The fireball flies there, then calls its function; the aim waits for the player's click, Esc calls it off.
    fire(g, "fly");
    assert!(list(g, "fx").iter().any(|f| f.starts_with("fly:fireball@")), "{:?}", list(g, "fx"));
    assert_eq!(g.world.var("t_landed"), 0);
    assert!(until(g, 60, |g| g.world.var("t_landed") == 9), "landed: {:?}", list(g, "fx"));
    go(g, "aim");
    press(g, KeyCode::Escape);
    let at = g.tile_to_screen(7.0, 5.0);
    click(g, at);
    frames(g, 5);
    assert_eq!(g.world.var("t_aim_x"), 0, "called off");
    inject_mouse(None);
    frames(g, 100);
    go(g, "aim");
    let at = g.tile_to_screen(7.0, 5.0);
    click(g, at);
    frames(g, 5);
    assert_eq!((g.world.var("t_aim_x"), g.world.var("t_aim_y")), (7, 5));
    inject_mouse(None);

    // The end of a cut-scene that isn't one: nothing, and the event goes on.
    go(g, "cutscene_end");
    assert_eq!((g.world.var("t_cut"), field(g, "cutscene").as_str()), (1, "-"));
}
