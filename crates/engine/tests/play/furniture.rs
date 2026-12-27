//! Furniture placed turned, in the example: a bed turned a quarter on its map is lain on along
//! it (the sleeper's spot and the head's side turn with the bed, `PropDef::use_spot_facing`),
//! and someone lying in it is drawn with their tint (an invisible hero lies there faded, as they
//! stand faded: the lying pose was drawn in plain white).

use std::path::Path;

use rustpg_engine::entity::{EntityKind, Facing};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// Where the hero lies (feet, world pixels) and the way the head lies: `pose=lie#UID@X,Y:FACING`.
fn lying(game: &Game, uid: u32) -> (Vec2, String) {
    let pose = field(game, "pose");
    let rest = pose.strip_prefix(&format!("lie#{uid}@")).unwrap_or_else(|| panic!("the hero lies in the bed #{uid}: pose={pose} dialog={}", field(game, "dialog")));
    let (at, facing) = rest.split_once(':').unwrap();
    let (x, y) = at.split_once(',').unwrap();
    (vec2(x.parse().unwrap(), y.parse().unwrap()), facing.to_string())
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The screen's pixels inside `r` (screen pixels), top row first.
fn crop(r: Rect) -> Vec<u8> {
    let shot = crate::common::picture();
    let (w, h) = (shot.width as i32, shot.height as i32);
    let mut out = Vec::new();
    for y in r.y as i32..(r.y + r.h) as i32 {
        for x in r.x as i32..(r.x + r.w) as i32 {
            // (The screen comes bottom row first.)
            let (x, y) = (x.clamp(0, w - 1), (h - 1 - y).clamp(0, h - 1));
            let i = ((y * w + x) * 4) as usize;
            out.extend_from_slice(&shot.bytes[i..i + 4]);
        }
    }
    out
}

/// The game loaded like a saved game on `map` (no *Map enter* events), the hero two tiles below
/// the bed whose feet are at `feet`.
fn below_the_bed(root: &Path, map: &str, feet: Vec2) -> Game {
    let save = root.join("saves/bed_test.ron");
    std::fs::create_dir_all(save.parent().unwrap()).unwrap();
    let state = format!("(version: 4, place: (map: \"{map}\", pos: ({}, {}), facing: Up))", feet.x, feet.y + 64.0);
    std::fs::write(&save, state).unwrap();
    let start = StartOptions { load: Some(save), title: false, ..Default::default() };
    let mut game = Game::new(Project::load(root).expect("the example loads"), start).expect("the game starts");
    frames(&mut game, 90);
    game
}

/// The hero goes to bed `uid` (feet at `feet`) with a right-click on it and says *Sleep*: lying
/// in it, the night's fade beginning. Returns the status line while the bed asked.
fn go_to_bed(game: &mut Game, uid: u32, feet: Vec2) -> String {
    let asked = ask_the_bed(game, feet);
    press(game, KeyCode::E);
    frames(game, 3);
    let _ = lying(game, uid);
    asked
}

/// A right-click on the bed: the hero walks there and is asked, the question typed out. Returns the status line then.
fn ask_the_bed(game: &mut Game, feet: Vec2) -> String {
    let at = game.tile_to_screen(feet.x / 32.0 - 0.5, (feet.y - 12.0) / 32.0 - 0.5);
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos: at, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos: at, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 240);
    game.status()
}

/// The hero, visible or not, goes to bed `uid` (feet at `feet`) and says *Sleep*; returns the
/// game a few frames into the night's fade and the part of the screen around the bed.
fn lie_down(root: &Path, map: &str, uid: u32, feet: Vec2, invisible: bool) -> (Game, Vec<u8>) {
    let mut game = below_the_bed(root, map, feet);
    if invisible {
        game.run_script("bed_test_hide");
        frames(&mut game, 2);
        assert!(field(&game, "effects").contains("invisible"), "the hero is invisible: {}", field(&game, "effects"));
    }
    go_to_bed(&mut game, uid, feet);
    // (The poses rendered; the night only beginning to fall.)
    frames(&mut game, 6);
    let mid = game.tile_to_screen(feet.x / 32.0 - 0.5, (feet.y - 14.0) / 32.0 - 0.5);
    let pixels = crop(Rect::new(mid.x - 60.0, mid.y - 70.0, 120.0, 110.0));
    // (`RUSTPG_FURNITURE_SHOT=DIR` keeps the screen: `bed.png`, `bed-invisible.png`.)
    if let Some(dir) = std::env::var_os("RUSTPG_FURNITURE_SHOT") {
        let name = if invisible { "bed-invisible.png" } else { "bed.png" };
        crate::common::picture().export_png(&Path::new(&dir).join(name).to_string_lossy());
    }
    (game, pixels)
}

#[test]
fn a_turned_bed_is_lain_on_along_it_and_its_sleeper_keeps_their_tint() {
    if !crate::common::start("furniture::a_turned_bed_is_lain_on_along_it_and_its_sleeper_keeps_their_tint", 1280, 720, 1.0 / 60.0) {
        return;
    }
    // (The bed is looked at on the screen.)
    crate::common::see_every_frame();
    let tmp = Scratch::new("furniture");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::write(root.join("scripts/bed_test.rhai"), "fn bed_test_hide() { apply_condition(\"player\", \"invisible\", 600); }\n").unwrap();

    // The first placed bed of the example (an upright one: the head Up), turned a quarter.
    let project = Project::load(&root).expect("the example loads");
    let (mut map, i) = project
        .list_maps()
        .into_iter()
        .filter_map(|m| project.load_map(&m).ok())
        .find_map(|m| m.entities.iter().position(|e| e.kind == EntityKind::Prop && e.def == "bed").map(|i| (m, i)))
        .expect("the example has a placed bed");
    map.entities[i].facing = Facing::Right;
    project.save_map(&map).unwrap();
    let (uid, feet) = (map.entities[i].uid, vec2(map.entities[i].x, map.entities[i].y));
    let bed = project.db.prop("bed").unwrap();
    let (offset, head) = bed.use_spot_facing(Facing::Right).unwrap();
    assert_eq!(head, Facing::Left, "the head's side turns with the bed");

    let (game, seen) = lie_down(&root, &map.name, uid, feet, false);
    let (at, facing) = lying(&game, uid);
    let want = feet + Vec2::from(offset);
    assert!(at.distance(want) < 1.0, "the sleeper lies at the turned spot {want} (the unturned one: {}), not {at}", feet + Vec2::from(bed.use_spot.as_ref().unwrap().offset));
    assert_eq!(facing, "left", "the head on the turned bed's head side");
    drop(game);

    // Invisible, the sleeper is drawn faded.
    let (game, faded) = lie_down(&root, &map.name, uid, feet, true);
    drop(game);
    let differing = seen.as_chunks::<4>().0.iter().zip(faded.as_chunks::<4>().0).filter(|(p, q)| p.iter().zip(q.iter()).any(|(a, b)| a.abs_diff(*b) > 24)).count();
    let share = differing as f32 * 100.0 / (seen.len() / 4) as f32;
    eprintln!("[furniture] {share:.2} % of the pixels around the bed differ with the sleeper invisible");
    assert!(share > 5.0, "an invisible sleeper looks different from a visible one around the bed: {share:.2} % of the pixels differ");
}

/// Until the hero is awake and on their feet again; true if they woke.
fn wake(game: &mut Game) -> bool {
    until(game, 600, |g| field(g, "pose") == "-")
}

/// The minute a bed's question names (`until 22:10?`), as `HH:MM`.
fn named_minute(asked: &str) -> String {
    let at = asked.find("until ").expect("the question says until when") + "until ".len();
    asked[at..at + 5].to_string()
}

/// `hp:NOW/MAX` of the `sheet=` field.
fn hp(game: &Game) -> (i32, i32) {
    let sheet = field(game, "sheet");
    let hp = sheet.split('|').find_map(|p| p.strip_prefix("hp:")).unwrap_or_default().to_string();
    let (now, max) = hp.split_once('/').unwrap_or_default();
    (now.parse().unwrap_or(-1), max.parse().unwrap_or(-1))
}

/// A bed of the example is a long rest of 8 hours (`UseSpot::long_rest`, on by default): a hurt,
/// tired hero with spent spell slots and hit dice lies down at 14:00 and wakes 8 hours later with
/// all of it back, and is told how long they slept; a second sleep within the day still passes 8
/// hours, without the rest's benefits. The same bed set to its hour (*Long rest* off) sleeps
/// until 7:00, as beds did before 0.40.
#[test]
fn a_bed_gives_a_long_rest_of_eight_hours_or_sleeps_until_its_hour() {
    if !crate::common::start("furniture::a_bed_gives_a_long_rest_of_eight_hours_or_sleeps_until_its_hour", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("bed-rest");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::write(root.join("scripts/bed_test.rhai"), "fn bed_test_tired() { apply_condition(\"player\", \"exhaustion\", 0, #{ level: 2 }); }\n").unwrap();
    let project = Project::load(&root).expect("the example loads");
    let (map, uid, feet) = project
        .list_maps()
        .into_iter()
        .filter_map(|m| project.load_map(&m).ok())
        .find_map(|m| m.entities.iter().find(|e| e.kind == EntityKind::Prop && e.def == "bed").map(|e| (m.name.clone(), e.uid, vec2(e.x, e.y))))
        .expect("the example has a placed bed");
    assert!(project.db.prop("bed").and_then(|d| d.use_spot.as_ref()).is_some_and(|s| s.long_rest), "the example's bed is a long rest (the default)");
    let exhaustion = |g: &Game| rustpg_engine::srd::conditions::exhaustion(&g.world.hero.effects);

    let mut game = below_the_bed(&root, &map, feet);
    game.run_script("bed_test_tired");
    frames(&mut game, 2);
    game.world.clock.hour = 14.0;
    game.world.hero.hp = Some(1);
    game.world.hero.slots_spent = [2, 1, 0, 0, 0, 0, 0, 0, 0];
    game.world.hero.hit_dice_spent = [(10, 1)].into();
    game.world.person.last_long_rest = None;
    assert_eq!(exhaustion(&game), 2, "the hero is tired: {}", field(&game, "effects"));
    let asked = go_to_bed(&mut game, uid, feet);
    assert!(asked.contains("Sleep for 8 hours, until 22:"), "the bed asks for a long rest of 8 hours: {asked}");
    let lay = game.world.total_hours();
    let named = named_minute(&asked);
    assert!(wake(&mut game), "the hero wakes: pose={}", field(&game, "pose"));
    // The minute the question named, not the minutes it stood open on top.
    assert_eq!(rustpg_engine::entity::hour_text(game.world.clock.hour), named, "the hero wakes at the minute the bed said: {asked}");
    let slept = game.world.total_hours() - lay;
    eprintln!("[furniture] the bed #{uid} on {map} at {feet}: slept {slept:.2} hours, woke at {}; sheet={} rest={} effects={} toasts={}", field(&game, "time"), field(&game, "sheet"), field(&game, "rest"), field(&game, "effects"), field(&game, "toasts"));
    // (From lying down: the minutes the question stood open were part of the 8 hours.)
    assert!((7.5..=8.001).contains(&slept), "up to 8 hours pass from lying down, not {slept:.2}");
    let (now, max) = hp(&game);
    assert!(now == max && max > 1, "the hit points are back: {now}/{max}");
    assert_eq!(game.world.hero.slots_spent, [0; 9], "the spell slots are back");
    assert!(game.world.hero.hit_dice_spent.is_empty(), "all the hit dice are back (SRD 5.2.1): rest={}", field(&game, "rest"));
    assert_eq!(exhaustion(&game), 1, "a level of exhaustion less: {}", field(&game, "effects"));
    let said = game.status();
    assert!(said.contains("You slept 8 hours.") && said.contains("You feel rested."), "the hero is told how long they slept: {said}");

    // Again within the day: 8 hours pass, the rest gives nothing (one long rest in 24 hours).
    game.world.hero.hp = Some(1);
    frames(&mut game, 200);
    let asked = go_to_bed(&mut game, uid, feet);
    let (lay, named) = (game.world.total_hours(), named_minute(&asked));
    assert!(wake(&mut game), "the hero wakes again");
    let slept = game.world.total_hours() - lay;
    assert!((7.5..=8.001).contains(&slept), "the second sleep passes 8 hours too, not {slept:.2}");
    assert_eq!(rustpg_engine::entity::hour_text(game.world.clock.hour), named, "and wakes at the minute the bed said: {asked}");
    assert_eq!(hp(&game).0, 1, "a second long rest within the day heals nothing");
    let said = game.status();
    assert!(said.contains("You slept 8 hours.") && said.contains("You rested less than a day ago.") && !said.contains("You feel rested."), "the hero is told the rest gave nothing: {said}");
    drop(game);

    // The bed set to its hour sleeps until 7:00 (17 hours from 14:00), a long rest too.
    let props = root.join("defs/props.ron");
    let text = std::fs::read_to_string(&props).unwrap();
    std::fs::write(&props, text.replace("sleep_until: 7.0,", "long_rest: false, sleep_until: 7.0,")).unwrap();
    let mut game = below_the_bed(&root, &map, feet);
    assert!(game.project.db.prop("bed").and_then(|d| d.use_spot.as_ref()).is_some_and(|s| !s.long_rest), "the bed is set to its hour");
    game.world.clock.hour = 14.0;
    game.world.hero.hp = Some(1);
    game.world.person.last_long_rest = None;
    let asked = go_to_bed(&mut game, uid, feet);
    assert!(asked.contains("Sleep until 07:00?"), "the bed asks to sleep until its hour: {asked}");
    let day = game.world.clock.day;
    assert!(wake(&mut game), "the hero wakes");
    // (Its hours end at the minute it named, however long the question stood open.)
    assert_eq!(rustpg_engine::entity::hour_text(game.world.clock.hour), "07:00", "woke at the minute the bed said: {asked}");
    assert!((game.world.clock.hour - 7.0).abs() < 0.1 && game.world.clock.day == day + 1, "woke at 7:00 the next day, not {} (day {} after {day})", game.world.clock.hour, game.world.clock.day);
    let (now, max) = hp(&game);
    assert_eq!(now, max, "sleeping until the hour is a long rest too");
    assert!(game.status().contains("You slept 17 hours."), "the hero is told how long they slept: {}", field(&game, "toasts"));
}

/// A bed asked about and declined is forgotten: the next sleep that isn't that bed's (a story's `sleep(3)`) neither lies down in
/// it nor lasts till the minute its question named.
#[test]
fn a_bed_declined_is_not_the_next_sleeps() {
    if !crate::common::start("furniture::a_bed_declined_is_not_the_next_sleeps", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("bed-declined");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::write(root.join("scripts/bed_test.rhai"), "fn bed_test_sleep() { sleep(3); }\n").unwrap();
    let project = Project::load(&root).expect("the example loads");
    let (map, feet) = project
        .list_maps()
        .into_iter()
        .filter_map(|m| project.load_map(&m).ok())
        .find_map(|m| m.entities.iter().find(|e| e.kind == EntityKind::Prop && e.def == "bed").map(|e| (m.name.clone(), vec2(e.x, e.y))))
        .expect("the example has a placed bed");
    let mut game = below_the_bed(&root, &map, feet);
    game.world.clock.hour = 14.0;
    let asked = ask_the_bed(&mut game, feet);
    assert!(asked.contains("Sleep for 8 hours"), "the bed asks: {asked}");
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::E);
    frames(&mut game, 30);
    assert_eq!(field(&game, "pose"), "-", "not now: {}", game.status());
    let from = game.world.total_hours();
    game.run_script("bed_test_sleep");
    frames(&mut game, 30);
    assert_eq!(field(&game, "pose"), "-", "in no bed: {}", game.status());
    assert!(until(&mut game, 600, |g| g.world.total_hours() - from > 2.5), "{}", game.status());
    frames(&mut game, 30);
    let slept = game.world.total_hours() - from;
    assert!((2.9..3.3).contains(&slept), "three hours, not the bed's eight: {slept:.2}");
}

/// Furniture is placed on the tile in front whichever way its owner faces, also right after a script's `place()`, which puts
/// the feet on a tile's lower edge (until 0.45 facing up from there found the owner's own tile: "There's no room there.").
#[test]
fn furniture_stands_in_front_right_after_a_place() {
    if !crate::common::start("furniture::furniture_stands_in_front_right_after_a_place", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("furniture-place");
    let mut game = crate::screens::room(&tmp, false);
    game.world.maps.homes.insert("scroom".into());
    game.world.give_item("furn_chair", 4);
    for (k, (to, dx, dy)) in [("up", 0, -1), ("down", 0, 1), ("left", -1, 0), ("right", 1, 0)].into_iter().enumerate() {
        let x = 9 + 3 * (k as i32 % 2);
        let y = 5 + 5 * (k as i32 / 2);
        game.console_command(&format!("place(\"player\", {x}, {y})"));
        frames(&mut game, 3);
        game.console_command(&format!("face(\"player\", \"{to}\")"));
        frames(&mut game, 3);
        assert_eq!(game.item_command("use", "furn_chair"), "used", "facing {to}: {}", field(&game, "toasts"));
        frames(&mut game, 3);
        let placed = &game.world.maps.furniture["scroom"];
        assert_eq!(placed.len(), k + 1, "a chair facing {to}: {}", game.status());
        let at = ((placed[k].x / 32.0).floor() as i32, ((placed[k].y - 1.0) / 32.0).floor() as i32);
        assert_eq!(at, (x + dx, y + dy), "facing {to} it stands on the tile in front of {x},{y}");
        // (`RUSTPG_FURNITURE_SHOT=DIR` keeps the screen.)
        if let Some(dir) = std::env::var_os("RUSTPG_FURNITURE_SHOT") {
            crate::common::picture().export_png(&std::path::Path::new(&dir).join(format!("placed-{to}.png")).to_string_lossy());
        }
    }
}
