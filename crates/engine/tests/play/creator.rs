//! The character creator's *Background and ability scores* step (one page since 0.42: the
//! background's increase is part of the scores), walked with keys and clicks on the example: the
//! background chosen, its increase placed both ways (+2 / +1 and +1 to each) with the Increase row
//! and with the buttons beside the abilities, moved when the background changes, point buy, a score
//! that would pass 20 refused, and the hero made from it.

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

pub fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

pub fn presses(game: &mut Game, name: &str, n: usize) {
    for _ in 0..n {
        press(game, name);
    }
}

/// A click at `pos` (the interface's points).
pub fn click(game: &mut Game, pos: Vec2) {
    let l = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![l], down: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// The creator's status (`creator=Some("…")`), empty while it is closed.
pub fn creator(game: &Game) -> String {
    let s = game.status();
    let Some(at) = s.find(" creator=Some(\"") else { return String::new() };
    s[at + 15..].split('"').next().unwrap_or_default().to_string()
}

/// A word after `key` in the creator's status (`base`, `total`, `background-abilities=`…).
pub fn after(c: &str, key: &str) -> String {
    let at = c.find(key).unwrap_or_else(|| panic!("no {key} in {c}"));
    c[at + key.len()..].split([' ', ';', ']']).next().unwrap_or_default().to_string()
}

/// Six scores as `STR15,DEX14,…` says them.
pub fn scores(text: &str) -> [i32; 6] {
    let v: Vec<i32> = text.split(',').map(|s| s.trim_start_matches(|c: char| c.is_alphabetic()).parse().unwrap_or_else(|_| panic!("a score in {text}"))).collect();
    v.try_into().unwrap_or_else(|_| panic!("six scores in {text}"))
}

const IDS: [&str; 6] = ["str", "dex", "con", "int", "wis", "cha"];

/// The background's points as placed (`int+int+wis`).
fn points(c: &str) -> String {
    after(c, "background-abilities=")
}

/// The totals are the base, the race's `bonus` and the background's increase, each stopping at 20:
/// what the page shows is what the hero gets.
pub fn totals_are_the_truth(c: &str, bonus: [i32; 6]) {
    let (base, total) = (scores(&after(c, " base ")), scores(&after(c, " total ")));
    let mut want = [0; 6];
    for (i, id) in IDS.iter().enumerate() {
        let n = points(c).split('+').filter(|p| p == id).count() as i32;
        let before = (base[i] + bonus[i]).min(20.max(base[i]));
        want[i] = (before + n).min(20.max(before));
    }
    assert_eq!(total, want, "{c}");
}

/// The example on a scratch copy, its races changed by `races`, the creator opened from the title's
/// *New game*, the class (the fighter) passed: on the background page.
fn on_the_background_page(tmp: &Scratch, races: impl Fn(&mut rustpg_engine::races::RaceDef)) -> Game {
    example_copy(&tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The example's step *Your party* is not this test's matter: the creator ends in the game.)
    project.config.party_building.enabled = false;
    project.db.races.iter_mut().for_each(races);
    let mut game = Game::new(project, StartOptions { title: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 60);
    press(&mut game, "e");
    frames(&mut game, 30);
    for _ in 0..5 {
        if !creator(&game).is_empty() {
            break;
        }
        press(&mut game, "enter");
        frames(&mut game, 30);
    }
    assert!(creator(&game).contains(" who "), "the creator opens on its first step: {}", game.status());
    press(&mut game, "enter");
    assert!(creator(&game).contains("p2/") && creator(&game).contains(" class "), "{}", creator(&game));
    press(&mut game, "enter");
    let c = creator(&game);
    assert!(c.contains("p3/") && c.contains(" background Standard array "), "the third step is the background with the scores: {c}");
    game
}

#[test]
fn the_background_and_the_scores_are_one_step() {
    if !crate::common::start("creator::the_background_and_the_scores_are_one_step", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("creator");
    let mut game = on_the_background_page(&tmp, |_| {});
    let c = creator(&game);
    // One step fewer than before: who, class, background and scores, feats (the human's
    // Versatile), alignment and god, the store.
    assert!(c.contains("p3/6 "), "{c}");
    assert!(c.contains("bg:acolyte "), "{c}");
    // The Acolyte's INT, WIS, CHA: +2 INT and +1 WIS at first.
    assert_eq!(points(&c), "int+int+wis", "{c}");
    totals_are_the_truth(&c, [0; 6]);
    let base0 = scores(&after(&c, " base "));

    // Keys: the Increase row under the six abilities (background, method, six abilities, increase).
    presses(&mut game, "down", 8);
    press(&mut game, "left");
    let c = creator(&game);
    assert_eq!(points(&c), "int+wis+cha", "Left from the first way: +1 to each: {c}");
    totals_are_the_truth(&c, [0; 6]);
    presses(&mut game, "right", 2);
    let c = creator(&game);
    assert_eq!(points(&c), "int+int+cha", "+2 INT, +1 CHA: {c}");
    totals_are_the_truth(&c, [0; 6]);
    assert_eq!(scores(&after(&c, " base ")), base0, "the increase leaves the base alone: {c}");

    // Another background: the increase moves to its abilities at once.
    presses(&mut game, "up", 8);
    press(&mut game, "right");
    let c = creator(&game);
    assert!(c.contains("bg:criminal "), "{c}");
    assert_eq!(points(&c), "dex+dex+con", "the Criminal's DEX, CON, INT: {c}");
    totals_are_the_truth(&c, [0; 6]);

    // The mouse: the buttons beside the abilities.
    assert!(game.creator_increase_pos("str").is_none(), "STR isn't one of the Criminal's three");
    let at = |g: &Game, id: &str| g.creator_increase_pos(id).unwrap_or_else(|| panic!("an increase beside {id}"));
    let p = at(&game, "int");
    click(&mut game, p);
    assert_eq!(points(&creator(&game)), "dex+dex+int", "INT takes the +1, DEX keeps the +2: {}", creator(&game));
    let p = at(&game, "dex");
    click(&mut game, p);
    assert_eq!(points(&creator(&game)), "dex+con+int", "the +2 clicked: +1 to each: {}", creator(&game));
    let p = at(&game, "con");
    click(&mut game, p);
    assert_eq!(points(&creator(&game)), "con+con+int", "from +1 each: CON +2, the next one (INT) +1: {}", creator(&game));
    let p = at(&game, "int");
    click(&mut game, p);
    let c = creator(&game);
    assert_eq!(points(&c), "int+int+con", "the +1 and the +2 swap: {c}");
    totals_are_the_truth(&c, [0; 6]);

    // To the Soldier (STR, DEX, CON), then point buy.
    // (The click selected INT's line: five rows under the background.)
    presses(&mut game, "up", 5);
    presses(&mut game, "right", 3);
    let c = creator(&game);
    assert!(c.contains("bg:soldier "), "{c}");
    assert_eq!(points(&c), "str+str+dex", "{c}");
    press(&mut game, "down");
    press(&mut game, "right");
    let c = creator(&game);
    assert!(c.contains(" background Point buy "), "{c}");
    // STR's line: one point less (point buy starts with all 27 spent: one more is refused).
    press(&mut game, "down");
    let str0 = scores(&after(&creator(&game), " base "))[0];
    press(&mut game, "right");
    assert_eq!(scores(&after(&creator(&game), " base "))[0], str0, "no points left: {}", creator(&game));
    press(&mut game, "left");
    let c = creator(&game);
    assert_eq!(scores(&after(&c, " base "))[0], str0 - 1, "{c}");
    totals_are_the_truth(&c, [0; 6]);
    let total = after(&c, " total ");

    // The rest of the creator: the feats, the store (to its Start button; the points left are said once, Start again leaves
    // them), and the hero.
    let mut warned = false;
    for _ in 0..7 {
        let c = creator(&game);
        if c.is_empty() {
            break;
        }
        if c.contains("Go on again to leave it so.") {
            assert!(c.contains(" store ") && c.contains("msg:Still to choose: Ability points: "), "{c}");
            warned = true;
        } else if c.contains(" store ") {
            presses(&mut game, "up", 2);
        }
        press(&mut game, "enter");
    }
    assert!(warned, "the points not spent are said before the hero is made");
    assert!(creator(&game).is_empty(), "the hero is made: {}", creator(&game));
    let ready = until(&mut game, 600, |g| !g.fading() && g.status().contains(" abilities="));
    assert!(ready, "{}", game.status());
    let status = game.status();
    let said = |key: &str| status[status.find(key).unwrap_or_else(|| panic!("no {key} in {status}")) + key.len()..].split(' ').next().unwrap_or_default().to_string();
    assert_eq!(said(" abilities="), total, "the hero's scores are the page's totals: {status}");
    let profs = said(" profs=");
    for p in ["athletics", "intimidation"] {
        assert!(profs.split(',').any(|x| x == p), "the Soldier's {p}: {profs}");
    }
    assert!(said(" feats=").contains("savage-attacker"), "the Soldier's feat: {status}");
    let inv = &status[status.find(" inv={").expect("inv=")..];
    assert!(inv[..inv.find('}').unwrap_or(inv.len())].contains("\"spear\""), "the Soldier's equipment: {status}");
}

#[test]
fn a_score_above_20_is_refused() {
    if !crate::common::start("creator::a_score_above_20_is_refused", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("creator-20");
    // Races of the project's own with +5 STR: the fighter's 15 is 20 before the background.
    let mut game = on_the_background_page(&tmp, |r| {
        r.ability_bonuses.insert("str".into(), 5);
    });
    let c = creator(&game);
    let mut bonus = [0; 6];
    bonus[0] = 5;
    assert_eq!(scores(&after(&c, " base "))[0], 15, "{c}");
    totals_are_the_truth(&c, bonus);
    // The Soldier: its first way (+2 STR) would pass 20, so the first that doesn't is placed.
    presses(&mut game, "right", 4);
    let c = creator(&game);
    assert!(c.contains("bg:soldier "), "{c}");
    assert_eq!(points(&c), "dex+dex+con", "no point on STR: {c}");
    assert_eq!(scores(&after(&c, " total "))[0], 20, "{c}");
    totals_are_the_truth(&c, bonus);
    // A click on STR's +0 is refused, and says why.
    let p = game.creator_increase_pos("str").expect("STR is one of the Soldier's three");
    click(&mut game, p);
    let c = creator(&game);
    assert_eq!(points(&c), "dex+dex+con", "{c}");
    assert!(c.contains(" msg:STR can't go above 20."), "{c}");
    // The Increase row passes over the ways with a point on STR (the click selected STR's line, the
    // third row: the increase is six rows under it).
    presses(&mut game, "down", 6);
    press(&mut game, "right");
    let c = creator(&game);
    assert_eq!(points(&c), "con+con+dex", "+2 CON, +1 STR passed over: {c}");
    assert!(c.contains(" msg:STR can't go above 20."), "{c}");
    press(&mut game, "right");
    assert_eq!(points(&creator(&game)), "dex+dex+con", "around to the first that fits: {}", creator(&game));
    totals_are_the_truth(&creator(&game), bonus);
}

/// The figure the creator shows (`creator=`'s fourth part, its first word).
fn figure(c: &str) -> String {
    c.split('|').nth(3).and_then(|l| l.split(' ').next()).unwrap_or_default().to_string()
}

/// The class's suggested build (`ClassDef::build`): the example's fighter, the first class the
/// creator offers, starts the human on the strong body; another class follows (none: the slim
/// one; the paladin: strong again) until the player chooses a body by hand, which the class then
/// leaves alone.
#[test]
fn a_class_suggests_a_build_until_one_is_chosen_by_hand() {
    if !crate::common::start("creator::a_class_suggests_a_build_until_one_is_chosen_by_hand", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("creator-build");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let suggests = |id: &str| project.db.class(id).map(|c| c.build.clone()).unwrap_or_default();
    assert_eq!((suggests("fighter"), suggests("paladin"), suggests("monk"), suggests("wizard")), ("strong".into(), "strong".into(), String::new(), String::new()));
    let mut game = Game::new(project, StartOptions { title: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 60);
    press(&mut game, "e");
    frames(&mut game, 30);
    for _ in 0..5 {
        if !creator(&game).is_empty() {
            break;
        }
        press(&mut game, "enter");
        frames(&mut game, 30);
    }
    let c = creator(&game);
    assert!(c.contains("|human|Male|") && c.contains(" who "), "the creator opens on a human man: {c}");
    assert_eq!(figure(&c), "hero_strong", "the fighter's strong build: {c}");
    assert!(c.contains("class:fighter("), "{c}");
    // The class step: the monk suggests none, the paladin the strong build again.
    press(&mut game, "enter");
    press(&mut game, "right");
    let c = creator(&game);
    assert!(c.contains("class:monk("), "{c}");
    assert_eq!(figure(&c), "hero", "no suggestion: the race's first body: {c}");
    press(&mut game, "right");
    let c = creator(&game);
    assert!(c.contains("class:paladin("), "{c}");
    assert_eq!(figure(&c), "hero_strong", "{c}");
    // A body chosen by hand (back on the first step: name, race, sex, body) stays whatever the class.
    press(&mut game, "escape");
    presses(&mut game, "down", 3);
    press(&mut game, "right");
    let c = creator(&game);
    assert_eq!(figure(&c), "hero_heavy", "the Body row steps from strong to heavy: {c}");
    press(&mut game, "enter");
    press(&mut game, "left");
    press(&mut game, "left");
    let c = creator(&game);
    assert!(c.contains("class:fighter("), "{c}");
    assert_eq!(figure(&c), "hero_heavy", "the player's choice is kept: {c}");
}

/// An elf of the drow lineage always has the drow's skin: the lineage's option colours it (as a
/// dragonborn's ancestry does) and the *Skin* row is gone; a high elf chooses a skin again.
#[test]
fn a_drow_has_the_drows_skin() {
    if !crate::common::start("creator::a_drow_has_the_drows_skin", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("creator-drow");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let mut game = Game::new(project, StartOptions { title: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 60);
    press(&mut game, "e");
    frames(&mut game, 30);
    for _ in 0..5 {
        if !creator(&game).is_empty() {
            break;
        }
        press(&mut game, "enter");
        frames(&mut game, 30);
    }
    let rows = |c: &str| c.split(" rows ").nth(1).and_then(|r| r.split('|').next()).unwrap_or_default().to_string();
    let c = creator(&game);
    assert!(rows(&c).contains("/Skin/"), "a human chooses a skin: {c}");
    press(&mut game, "down");
    for _ in 0..12 {
        if creator(&game).contains("|elf|") {
            break;
        }
        press(&mut game, "right");
    }
    let c = creator(&game);
    assert!(c.contains("|elf|"), "the Race row reaches the elf: {c}");
    assert!(c.contains("colors{skin:2e2a36}"), "the first lineage, the drow, colours the skin: {c}");
    assert!(rows(&c).contains("/Ancestry/") && !rows(&c).contains("Skin"), "no Skin row for a drow: {c}");
    let at = rows(&c).split('/').position(|r| r == "Ancestry").expect("the Ancestry row");
    presses(&mut game, "down", at - 1);
    press(&mut game, "right");
    let c = creator(&game);
    assert!(c.contains("colors{}") && rows(&c).contains("/Skin/"), "a high elf chooses a skin: {c}");
    press(&mut game, "left");
    let c = creator(&game);
    assert!(c.contains("colors{skin:2e2a36}") && !rows(&c).contains("Skin"), "and a drow again has none to choose: {c}");
}
