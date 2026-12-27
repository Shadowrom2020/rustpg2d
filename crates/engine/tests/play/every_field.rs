//! The parts of the `status` line no other test read (autoplay, the editor's Play tab and the agents' `play_test` go by
//! them): each set up in a room of the test's own, then read before and after. Grouped as what they report: the people and
//! the place, the story, what the hero carries and is under, the settings, the sound and the screen, the developer's part.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::common_events::CommonTrigger;
use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::{Activity, ActivityKind, EntityKind, PatrolRoute};
use rustpg_engine::events::Action;
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::{LightMode, Map, ParallaxLayer, Respawn, Zone, ZoneKind};
use rustpg_engine::menus::TitleBackground;
use rustpg_engine::runtime::input::inject_text;
use rustpg_engine::runtime::Game;
use rustpg_engine::settings::Settings;
use rustpg_engine::srd::conditions::{ActiveCondition, Buff};
use rustpg_engine::srd::encounter::{Difficulty, EncounterEntry};
use rustpg_engine::srd::DamageType;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, event, list as field_list, press, put, run, take_levels, FOE, FRIEND};

/// The status field `name` to the start of field `next` (a value with spaces in it).
fn field_whole(g: &Game, name: &str, next: &str) -> String {
    let status = g.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in the status")) + name.len() + 2;
    let end = status[at..].find(&format!(" {next}=")).unwrap_or_else(|| panic!("no {next}= after {name}="));
    status[at..at + end].to_string()
}

fn zone(m: &mut Map, name: &str, (x, y, w, h): (u32, u32, u32, u32), kind: ZoneKind) {
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: name.into(), x, y, w, h, kind, triggers: vec![], loot: None, shape: Default::default() });
}

#[test]
fn the_people_and_the_place_are_told() {
    if !crate::common::start("every_field::the_people_and_the_place_are_told", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_field_place");
    let mut game = testroom::open(
        &tmp,
        "fieldroom",
        40,
        (8, 6),
        |m| {
            let paint = |m: &mut Map, what: &str, x: f32, y: f32, w: f32, h: f32| {
                let v = m.material_value(what).unwrap();
                m.ground.paint_rect((x * 32.0, y * 32.0), ((x + w) * 32.0, (y + h) * 32.0), v);
            };
            paint(m, "water", 10.0, 0.0, 4.0, 5.0);
            m.lighting.mode = LightMode::Outdoor;
            m.parallax = vec![ParallaxLayer { texture: "title_logo".into(), ..Default::default() }, ParallaxLayer { texture: "title_logo".into(), above: true, ..Default::default() }];
            put(m, EntityKind::Prop, "chest", "Chest", 7, 4);
            put(m, EntityKind::Character, FRIEND, "Smith", 5, 3);
            m.entities.last_mut().unwrap().activity = Some(Activity { kind: ActivityKind::Craft, tool: String::new(), anim: String::new(), at: "Chest".into() });
            put(m, EntityKind::Character, FRIEND, "Walker", 3, 9);
            m.entities.last_mut().unwrap().patrol = Some(PatrolRoute { points: vec![(3, 9), (7, 9)], mode: Default::default(), pause: 0.2, speed: 0.0 });
            put(m, EntityKind::Character, FRIEND, "Stroller", 16, 9);
            m.entities.last_mut().unwrap().behavior = Some(Behavior::Wander { radius: 2.0 });
            zone(m, "birds", (0, 0, 10, 12), ZoneKind::Ambience { sound: "amb_birds".into(), volume: 0.5, fade: 8.0 });
            let foes = vec![EncounterEntry { character: "t_rat".into(), count: 2 }];
            zone(m, "lair", (34, 2, 5, 5), ZoneKind::Encounter { monsters: foes, difficulty: Difficulty::Fixed, respawn: Respawn::Never, level: 0 });
            let wild = vec![EncounterEntry { character: "t_rat".into(), count: 20 }];
            zone(m, "wild", (34, 8, 5, 3), ZoneKind::Encounter { monsters: wild, difficulty: Difficulty::Moderate, respawn: Respawn::Never, level: 0 });
            event(m, "dent", vec![Action::DamageProp { target: "Chest".into(), amount: 3, damage_type: Some(DamageType::Bludgeoning) }]);
        },
        |p| {
            let mut rat = p.db.character(FOE).unwrap().clone();
            (rat.id, rat.name) = ("t_rat".into(), "Rat".into());
            rat.behavior = Behavior::Static;
            rat.stats.as_mut().unwrap().cr = "1/8".into();
            p.db.characters.push(rat);
        },
    );
    let g = &mut game;
    // Who works, at what; who walks his round; who moves another way than his definition says.
    assert_eq!(field_list(g, "activities"), ["Smith:craft@5,3"]);
    assert!(field_list(g, "work")[0].starts_with("Smith:craft:craft>") && field_list(g, "work")[0].contains("@Chest/-:"), "{:?}", field_list(g, "work"));
    assert!(field_list(g, "moves")[0].starts_with("Stroller:wander@"), "{:?}", field_list(g, "moves"));
    let leg = |g: &Game| field_list(g, "patrol")[0].split('@').next().unwrap_or("").to_string();
    assert_eq!(leg(g), "Walker:1");
    assert!(until(g, 200, |g| leg(g) == "Walker:0") && until(g, 200, |g| leg(g) == "Walker:1"), "there and back: {:?}", field_list(g, "patrol"));
    assert!(until(g, 200, |g| field(g, "astar") != "0/0"), "each leg is planned");
    run(g, r#"stop_patrol("Walker")"#, 2);
    assert!(leg(g).ends_with("(stopped)"), "{}", leg(g));
    // The groups that wait: the listed one as it is, and one picked for a lone hero of the first level (75 points at most).
    assert_eq!(field_list(g, "encounters"), ["lair:fixed:0[t_rat t_rat]=50:low", "wild:moderate:75[t_rat t_rat t_rat]=75:moderate"]);
    // The emotions over heads.
    run(g, r#"emote("Smith", "joy")"#, 3);
    assert_eq!(field_list(g, "emotes"), ["Smith:joy"]);
    // The ground underfoot and the water in view, the pictures behind and before the world, the sun and the moon.
    assert_eq!((field(g, "ground"), field(g, "parallax"), field(g, "indoor")), ("grass/2".into(), "1behind,1above".into(), "-".into()));
    assert!(["plain", "reflections"].contains(&field(g, "water").as_str()), "{}", field(g, "water"));
    assert!(field(g, "sun").starts_with("day@"), "eight in the morning: {}", field(g, "sun"));
    run(g, "set_hour(23)", 3);
    assert!(field(g, "sun").starts_with("moon@"), "{}", field(g, "sun"));
    run(g, r#"place("player", 11, 3)"#, 3);
    assert_eq!(field(g, "ground"), "water/2");
    // The birds: at the zone's volume in it, fainter beside it, silent away from it.
    run(g, r#"place("player", 8, 6)"#, 60);
    assert_eq!(field_list(g, "ambience"), ["amb_birds:0.50"]);
    run(g, r#"place("player", 14, 8)"#, 60);
    let faint: f32 = field_list(g, "ambience")[0].strip_prefix("amb_birds:").and_then(|v| v.parse().ok()).unwrap();
    assert!(faint > 0.1 && faint < 0.4, "{faint}");
    run(g, r#"place("player", 24, 8)"#, 60);
    assert_eq!((field_list(g, "ambience"), field(g, "water")), (vec![], "plain".into()), "the pond is still in view");
    run(g, r#"place("player", 34, 6)"#, 60);
    assert_eq!(field(g, "water"), "-");
    // A chest that was struck.
    assert!(field_list(g, "objects").is_empty());
    run(g, r#"emit("dent")"#, 5);
    assert_eq!(field_list(g, "objects"), ["Chest:7/10@7,4"]);
}

#[test]
fn the_story_is_told() {
    if !crate::common::start("every_field::the_story_is_told", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_field_story");
    let mut game = testroom::open(
        &tmp,
        "storyroom",
        40,
        (8, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Smith", 5, 3);
            put(m, EntityKind::Character, FOE, "Foe", 30, 6);
        },
        |p| {
            for (id, t) in [("t_beside", CommonTrigger::Parallel { flag: "t_beside".into() }), ("t_hold", CommonTrigger::Autorun { flag: "t_hold".into() })] {
                let mut c = p.db.common_events[0].clone();
                (c.id, c.trigger, c.actions) = (id.into(), t, vec![Action::Wait { seconds: 1.0 }]);
                p.db.common_events.push(c);
            }
        },
    );
    let g = &mut game;
    let standing = |g: &Game| field_whole(g, "factions", "hooks").split(' ').find_map(|f| f.strip_prefix("elves:").and_then(|n| n.parse::<i32>().ok())).unwrap();
    let was = standing(g);
    assert_eq!(field_list(g, "plugins"), ["calendar", "minimap", "quest_glance"], "the example's");
    assert_eq!(field_whole(g, "hooks", "plugins"), "[map_enter:1]");
    run(g, r#"unlock_achievement("cat_person"); set_var("friend_smith", 35); set_text("t_motto", "Ever on"); change_standing("elves", 5); set_faction("Smith", "elves")"#, 4);
    assert_eq!((field_list(g, "achievements"), field_list(g, "friends")), (vec!["cat_person".to_string()], vec!["Smith:35".to_string()]));
    assert!(field_whole(g, "texts", "routes").contains(r#""t_motto": "Ever on""#), "{}", field_whole(g, "texts", "routes"));
    assert_eq!(standing(g), was + 5);
    assert!(field_whole(g, "factions", "hooks").ends_with("{Smith=elves*}"), "changed in play: {}", field_whole(g, "factions", "hooks"));
    // A line said is kept in the log.
    assert_eq!(field(g, "dialog_log"), "0");
    run(g, r#"say("Smith", "Good day.")"#, 60);
    press(g, KeyCode::E);
    press(g, KeyCode::E);
    assert_eq!((field(g, "dialog_log"), field(g, "dialog")), ("1".into(), "false".into()));
    // The common events that run by themselves: beside play, and holding the player.
    let ours = |g: &Game| field_list(g, "common").into_iter().filter(|c| c.contains(":t_")).collect::<Vec<_>>();
    run(g, r#"set_flag("t_beside", true)"#, 4);
    assert_eq!((ours(g), field(g, "busy")), (vec!["parallel:t_beside".to_string()], "false".into()));
    run(g, r#"set_flag("t_hold", true)"#, 4);
    assert_eq!((ours(g), field(g, "busy")), (vec!["parallel:t_beside".to_string(), "autorun:t_hold".into()], "true".into()));
    run(g, r#"set_flag("t_beside", false); set_flag("t_hold", false)"#, 60);
    assert_eq!((ours(g), field(g, "busy")), (vec![], "false".into()));
    // Who was defeated, the day after a night's sleep, a place of the world map found by going there.
    assert!(field_list(g, "bestiary").is_empty());
    run(g, "defeat_enemies()", 5);
    assert_eq!(field_list(g, "bestiary"), ["t_foex1"]);
    assert_eq!(field(g, "day"), "0");
    run(g, "sleep(20)", 1);
    assert!(until(g, 400, |g| field(g, "busy") == "false" && !g.fading()));
    assert_eq!((field(g, "day"), &field(g, "time")[..3]), ("1".into(), "04:"));
    let known = |g: &Game| field(g, "places").split([':', ',']).any(|p| p == "old_mine");
    assert!(!known(g), "{}", field(g, "places"));
    run(g, r#"teleport("mine", "")"#, 5);
    assert!(until(g, 300, |g| field(g, "map") == "mine" && !g.fading()));
    assert!(known(g), "{}", field(g, "places"));
    assert_eq!(field_whole(g, "hooks", "plugins"), "[map_enter:2]");
}

#[test]
fn what_the_hero_carries_and_is_under_is_told() {
    if !crate::common::start("every_field::what_the_hero_carries_and_is_under_is_told", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_field_hero");
    let mut game = testroom::open(
        &tmp,
        "heroroom",
        40,
        (8, 6),
        |m| {
            let water = m.material_value("water").unwrap();
            m.ground.paint_rect((6.0 * 32.0, 1.0 * 32.0), (11.0 * 32.0, 5.0 * 32.0), water);
            zone(m, "pond", (6, 1, 5, 4), ZoneKind::FishingSpot { rod: String::new() });
            put(m, EntityKind::Character, FRIEND, "Anna", 9, 7);
            put(m, EntityKind::Character, FOE, "Foe", 34, 6);
        },
        |_| {},
    );
    let g = &mut game;
    testroom::hit_points(g, 200, 200);
    let read = |g: &Game| [field(g, "ammo"), field(g, "charges"), field(g, "exhaustion"), field(g, "detect"), field(g, "orders"), field(g, "minigame")];
    assert_eq!(read(g), ["-", "-", "0", "-", "-", "-"]);
    // A bow with its arrows in the bag, then in their slot; a wand after some shots.
    for line in ["give bow 1", "give arrows 12", "give wand-of-magic-missiles 1"] {
        g.console_command(line);
    }
    assert_eq!(g.item_command("equip", "bow"), "ok");
    assert_eq!((field(g, "ammo"), field(g, "charges")), ("->arrows:12(bag)".into(), "wand-of-magic-missiles:7/7".into()));
    assert_eq!(g.item_command("equip", "arrows"), "ok");
    g.console_command("charges wand-of-magic-missiles 4");
    assert_eq!((field(g, "ammo"), field(g, "charges")), ("arrows:12>arrows:12(slot)".into(), "wand-of-magic-missiles:4/7".into()));
    run(g, r#"apply_condition("player", "exhaustion", 0, #{ level: 2 })"#, 3);
    assert_eq!(field(g, "exhaustion"), "2:d20-4:speed-10ft");
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    run(g, r#"learn_spell("magic-missile")"#, 3);
    assert_eq!(field_whole(g, "skills", "pact"), r#"{spells={"magic-missile"} slots=1:2/2"#);
    // Under Detect Magic the wand is felt once it lies on the ground.
    g.world.hero.effects.push(ActiveCondition { buff: Some(Buff::Detect { what: vec!["magic".into()] }), ..Default::default() });
    frames(g, 2);
    assert_eq!((field(g, "detect"), field_list(g, "dropped")), ("[]".into(), vec![]));
    press(g, KeyCode::I);
    for _ in 0..4 {
        press(g, KeyCode::G);
        if !field_list(g, "dropped").is_empty() {
            break;
        }
        press(g, KeyCode::Right);
    }
    press(g, KeyCode::Escape);
    assert_eq!((field(g, "detect"), field_list(g, "dropped")), ("[wand-of-magic-missiles@8,7]".into(), vec!["wand-of-magic-missilesx1@8,7".to_string()]));
    // The orders for a companion.
    run(g, r#"follow("Anna")"#, 5);
    take_levels(g);
    press(g, KeyCode::B);
    assert_eq!(field(g, "orders"), "Anna:stay_here");
    press(g, KeyCode::Right);
    assert_eq!(field(g, "orders"), "Anna:follow_me");
    press(g, KeyCode::Escape);
    assert_eq!(field(g, "orders"), "-");
    // Fishing: the wait, the bite, E in time, the reeling in; a line nobody holds loses the fish.
    run(g, r#"place("player", 8, 6); face("player", "up")"#, 5);
    press(g, KeyCode::E);
    assert_eq!(field(g, "minigame"), "fishing:wait");
    assert!(until(g, 600, |g| field(g, "minigame") == "fishing:bite"));
    press(g, KeyCode::E);
    assert!(field(g, "minigame").starts_with("fishing:reel(t="), "{}", field(g, "minigame"));
    assert!(until(g, 200, |g| field(g, "minigame").ends_with(":done(false)")), "{}", field(g, "minigame"));
    assert!(until(g, 100, |g| field(g, "minigame") == "-"));
    // Who is in the fight.
    assert_eq!(field(g, "battle"), "off[]");
    run(g, r#"place("Foe", 12, 7)"#, 20);
    let battle = field(g, "battle");
    assert!(battle.starts_with("on:") && battle.ends_with("[Anna,Foe]"), "{battle}");
}

#[test]
fn the_settings_the_sound_and_the_screen_are_told() {
    if !crate::common::start("every_field::the_settings_the_sound_and_the_screen_are_told", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_field_screen");
    std::env::set_var("RUSTPG_PHOTOS_DIR", tmp.join("photos"));
    // (On the tests' fixed clock the option itself counts only when it is said here.)
    std::env::set_var("RUSTPG_TEXTURE_DETAIL", "half");
    let mut game = testroom::open(
        &tmp,
        "screenroom",
        40,
        (8, 6),
        |m| {
            m.music = "music_village".into();
            zone(m, "start", (8, 6, 1, 1), ZoneKind::Spawn);
        },
        |p| {
            p.config.title.background = TitleBackground::Picture { texture: "title_logo".into() };
            Settings { captions: true, interface_size: 0.5, shadows: Some(false), smoothing: Some(false), ..Default::default() }.save(&p.config.name).unwrap();
            let mut den = Map::new("den", 12, 12);
            den.lighting.mode = LightMode::Indoors;
            let floor = den.material_value("wood_floor").unwrap();
            den.ground.paint_rect((0.0, 0.0), (12.0 * 32.0, 12.0 * 32.0), floor);
            let mut set = |prop: &str, x: i32, y: i32| {
                let def = den.decor_slot(prop);
                den.decor.push(Decor { def, x, y, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            };
            for x in 1..=10 {
                set("grey_stone_wall", x * 32 + 16, 3 * 32);
            }
            set("window_plain", 5 * 32 + 16, 3 * 32 + 1);
            zone(&mut den, "in", (5, 6, 1, 1), ZoneKind::Spawn);
            rustpg_engine::map::io::save(&den, &p.maps_dir().join("den.map")).unwrap();
        },
    );
    let g = &mut game;
    // The player's choices, as the settings file held them.
    assert_eq!((field(g, "interface"), field(g, "shadows"), field(g, "smoothing")), ("chosen:0.50:1920x1080".into(), "off".into(), "none".into()));
    assert!(field(g, "texture_detail").starts_with("half:s"), "{}", field(g, "texture_detail"));
    assert_eq!(field(g, "title_bg"), "picture:title_logo");
    assert_eq!(field_list(g, "fonts")[..2], ["ui:sans", "dialog:serif"]);
    let live: u32 = field(g, "models").split('/').next().and_then(|n| n.parse().ok()).unwrap();
    assert!(live >= 1, "the hero's pose at least: {}", field(g, "models"));
    // The sound (muted in the tests: what would be heard; no gapless loop is made then), and its captions.
    assert_eq!((field(g, "music"), field(g, "music_loop"), field(g, "music_fade")), (r#"Some("music_village")"#.into(), "-".into(), "1.00".into()));
    run(g, r#"play_sound("chime")"#, 3);
    assert_eq!((field_list(g, "sounds"), field_list(g, "captions")), (vec!["chime".to_string()], vec!["Music: Market Day".to_string(), "Chime rings".into()]));
    run(g, r#"play_music("music_verdant_realm", 2)"#, 8);
    assert_eq!(field(g, "music"), r#"Some("music_verdant_realm")"#);
    assert!(field(g, "music_fade").contains("<music_village:0."), "the old one still fades: {}", field(g, "music_fade"));
    frames(g, 60);
    assert_eq!((field(g, "music_fade"), field_list(g, "captions")), ("1.00".into(), vec!["Music: Verdant Realm".to_string()]));
    // A picture on the screen; where the plugins' keys count.
    run(g, r#"picture_show(3, "title_logo", 40, 30, #{ opacity: 0.5 })"#, 3);
    assert_eq!(field_list(g, "pictures"), ["3:title_logo@40,30:0.50"]);
    assert_eq!(field(g, "plugin_keys_at"), "exploring");
    press(g, KeyCode::I);
    assert_eq!(field(g, "plugin_keys_at"), "window");
    press(g, KeyCode::Escape);
    // A photo at another hour's light, closer, without the hero; the clock is as it was afterwards.
    press(g, KeyCode::P);
    assert_eq!(field(g, "photo"), "on:1.00x:08h@8,6");
    for key in [KeyCode::H, KeyCode::RightBracket, KeyCode::Equal, KeyCode::Space] {
        press(g, key);
    }
    assert_eq!(field(g, "photo"), "on:1.25x:09h:hidden@8,6");
    assert!(until(g, 200, |g| g.status().contains(" photo_last=")), "{}", field_whole(g, "photo", "window"));
    let last = field_whole(g, "photo", "window");
    let file = std::path::Path::new(last.split("photo_last=").nth(1).unwrap());
    assert!(file.starts_with(tmp.join("photos")) && std::fs::metadata(file).is_ok_and(|m| m.len() > 1000), "{file:?}");
    press(g, KeyCode::Escape);
    assert_eq!((field(g, "photo"), &field(g, "time")[..3]), ("off".into(), "08:"));
    // Inside: the window and the patch of daylight it lays on the floor; no sun.
    run(g, r#"teleport("den", "in")"#, 5);
    assert!(until(g, 200, |g| field(g, "map") == "den" && !g.fading()));
    assert!(field(g, "indoor").starts_with("windows:1,patches:1,"), "{}", field(g, "indoor"));
    assert!(field(g, "sun").starts_with("inside@"), "{}", field(g, "sun"));
}

#[test]
fn the_console_and_the_scripts_read_again_are_told() {
    if !crate::common::start("every_field::the_console_and_the_scripts_read_again_are_told", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("every_field_dev");
    let mut game = testroom::open(&tmp, "devroom", 20, (8, 6), |_| {}, |_| {});
    let g = &mut game;
    assert_eq!((field(g, "console"), field(g, "reloads"), field(g, "reload_error")), ("closed".into(), "0".into(), "false".into()));
    // F4: what is typed there is run, and the console shows it.
    press(g, KeyCode::F4);
    assert_eq!(field(g, "console"), "open");
    inject_text("set_var(\"t_typed\", 7)");
    frames(g, 2);
    press(g, KeyCode::Enter);
    press(g, KeyCode::F4);
    assert_eq!((field(g, "console"), g.world.var("t_typed")), ("closed".into(), 7));
    // A script file written while the game runs is read again; a broken one is told and the last good one goes on.
    let file = tmp.join("proj/scripts/t_new.rhai");
    std::fs::write(&file, "fn t_answer() { 41 }").unwrap();
    assert!(until(g, 40, |g| field(g, "reloads") == "1"), "{}", field(g, "reloads"));
    assert_eq!((testroom::ask(g, "t_answer()"), field(g, "reload_error")), ("41".into(), "false".into()));
    std::fs::write(&file, "fn t_answer() { 42 ").unwrap();
    assert!(until(g, 40, |g| field(g, "reload_error") == "true"), "{}", field(g, "reloads"));
    assert_eq!(testroom::ask(g, "t_answer()"), "41");
    std::fs::write(&file, "fn t_answer() { 43 }").unwrap();
    assert!(until(g, 40, |g| field(g, "reload_error") == "false"), "{}", field(g, "reloads"));
    assert_eq!(testroom::ask(g, "t_answer()"), "43");
}
