//! The hero's alignment and god (0.42), on the example: the creator's *Alignment and god* step
//! (a fighter may go on without a god, a cleric may not), the step left out when the project
//! switches the alignment off and has no gods, a cleric taken later by multiclassing asked for
//! its god in the level-up, and the chapel's Brother Ansel and Brookwen's shrine in play: a
//! remark and a choice whose answers follow the hero's alignment (their own conditions), the vow, the blessing of the shrine for
//! Brookwen's followers only.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::events::TriggerOn;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn presses(game: &mut Game, name: &str, n: usize) {
    for _ in 0..n {
        press(game, name);
    }
}

/// The creator's status (`creator=Some("…")`), empty while it is closed.
fn creator(game: &Game) -> String {
    let s = game.status();
    let Some(at) = s.find(" creator=Some(\"") else { return String::new() };
    s[at + 15..].split('"').next().unwrap_or_default().to_string()
}

/// The creator's page as `pN/M id`.
fn page(c: &str) -> String {
    let at = c.find("|p").unwrap_or_else(|| panic!("no page in {c}"));
    c[at + 1..].split(' ').take(2).collect::<Vec<_>>().join(" ")
}

/// A word after `key` in the creator's status.
fn after(c: &str, key: &str) -> String {
    let at = c.find(key).unwrap_or_else(|| panic!("no {key} in {c}"));
    c[at + key.len()..].split(' ').next().unwrap_or_default().to_string()
}

/// The example on a scratch copy (changed by `change`), the creator opened from the title.
fn creator_open(tmp: &Scratch, change: impl Fn(&mut Project)) -> Game {
    example_copy(&tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The example's step *Your party* is not this test's matter: the creator ends in the game.)
    project.config.party_building.enabled = false;
    change(&mut project);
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
    game
}

/// Enter until the creator is on page `id` (at most `n` pages on).
fn on_to(game: &mut Game, id: &str, n: usize) {
    for _ in 0..n {
        if page(&creator(game)).ends_with(&format!(" {id}")) {
            return;
        }
        press(game, "enter");
    }
    assert!(page(&creator(game)).ends_with(&format!(" {id}")), "on to {id}: {}", creator(game));
}

/// From the store (its rows: the items, then Start and Back), the game started.
fn start_from_the_store(game: &mut Game) {
    assert!(page(&creator(game)).ends_with(" store"), "{}", creator(game));
    presses(game, "up", 2);
    press(game, "enter");
    assert!(creator(game).is_empty(), "the hero is made: {}", creator(game));
    assert!(until(game, 600, |g| !g.fading() && g.status().contains(" abilities=")), "{}", game.status());
}

#[test]
fn a_fighter_may_go_on_without_a_god() {
    if !crate::common::start("faith::a_fighter_may_go_on_without_a_god", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("faith-fighter");
    let mut game = creator_open(&tmp, |_| {});
    on_to(&mut game, "beliefs", 6);
    let c = creator(&game);
    // Who, class, background, feats, alignment and god, the store: the human fighter's.
    assert_eq!(page(&c), "p5/6 beliefs", "{c}");
    assert!(c.contains("class:fighter("), "{c}");
    assert_eq!(after(&c, " align:"), "neutral", "Neutral at first: {c}");
    assert_eq!(after(&c, " god:"), "-", "no god at first: {c}");
    // The Alignment row: four to the left of Neutral is Lawful Good, one more around to Chaotic Evil.
    presses(&mut game, "left", 4);
    assert_eq!(after(&creator(&game), " align:"), "lawful-good", "{}", creator(&game));
    press(&mut game, "left");
    assert_eq!(after(&creator(&game), " align:"), "chaotic-evil", "{}", creator(&game));
    presses(&mut game, "right", 2);
    assert_eq!(after(&creator(&game), " align:"), "neutral-good", "{}", creator(&game));
    // The God row: the Ember Court's first, then none again.
    press(&mut game, "down");
    press(&mut game, "right");
    assert_eq!(after(&creator(&game), " god:"), "solenna", "{}", creator(&game));
    press(&mut game, "left");
    assert_eq!(after(&creator(&game), " god:"), "-", "{}", creator(&game));
    // A fighter goes on without one.
    press(&mut game, "enter");
    let c = creator(&game);
    assert_eq!(page(&c), "p6/6 store", "no god needed: {c}");
    assert!(!c.contains(" msg:"), "{c}");
    start_from_the_store(&mut game);
    assert_eq!(field(&game, "alignment"), "neutral-good:NG", "{}", game.status());
    assert_eq!(field(&game, "god"), "-", "{}", game.status());
}

#[test]
fn a_cleric_must_choose_a_god() {
    if !crate::common::start("faith::a_cleric_must_choose_a_god", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("faith-cleric");
    let mut game = creator_open(&tmp, |_| {});
    press(&mut game, "enter");
    assert!(page(&creator(&game)).ends_with(" class"), "{}", creator(&game));
    for _ in 0..20 {
        if creator(&game).contains("class:cleric(") {
            break;
        }
        press(&mut game, "right");
    }
    assert!(creator(&game).contains("class:cleric("), "{}", creator(&game));
    on_to(&mut game, "spells", 4);
    // The cleric's cantrips row by row until all three are chosen, past those the acolyte's feat gave already (the example's
    // cleric prepares its spells later: cantrips are all it chooses here), then up to Start (the rows wrap: above the first are
    // Back and Start).
    let chosen = |g: &Game| after(&creator(g), " spells[").trim_end_matches(']').split(',').filter(|s| !s.is_empty()).count();
    let mut row = 0;
    loop {
        press(&mut game, "right");
        if chosen(&game) == 3 {
            break;
        }
        assert!(row < 50, "{}", creator(&game));
        press(&mut game, "down");
        row += 1;
    }
    presses(&mut game, "up", row + 2);
    press(&mut game, "enter");
    let c = creator(&game);
    assert_eq!(page(&c), "p6/7 beliefs", "the spells chosen: {c}");
    // Without a god the cleric can't go on, and is told why.
    press(&mut game, "enter");
    let c = creator(&game);
    assert_eq!(page(&c), "p6/7 beliefs", "a cleric needs a god: {c}");
    assert!(c.contains(" msg:Your class needs a god: choose one."), "{c}");
    // The Ember Court in its file's order: Solenna, Ormaric, Brookwen, Tamsel, Corvane (the fifth),
    // Vauldren.
    press(&mut game, "down");
    presses(&mut game, "right", 5);
    assert_eq!(after(&creator(&game), " god:"), "corvane", "{}", creator(&game));
    press(&mut game, "enter");
    assert_eq!(page(&creator(&game)), "p7/7 store", "{}", creator(&game));
    start_from_the_store(&mut game);
    assert!(field(&game, "class").starts_with("cleric"), "{}", game.status());
    assert_eq!(field(&game, "god"), "corvane:CN", "{}", game.status());
    assert_eq!(field(&game, "alignment"), "neutral:N", "{}", game.status());
}

#[test]
fn without_alignment_and_gods_the_step_is_left_out() {
    if !crate::common::start("faith::without_alignment_and_gods_the_step_is_left_out", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("faith-off");
    let mut game = creator_open(&tmp, |p| {
        p.config.creation.alignment = false;
        p.db.gods.clear();
    });
    let mut seen = Vec::new();
    for _ in 0..6 {
        let c = creator(&game);
        if c.contains(" store ") {
            break;
        }
        seen.push(page(&c));
        press(&mut game, "enter");
    }
    assert_eq!(seen, ["p1/5 who", "p2/5 class", "p3/5 background", "p4/5 feats"], "{}", creator(&game));
    assert_eq!(after(&creator(&game), " align:"), "-", "{}", creator(&game));
    start_from_the_store(&mut game);
    assert_eq!(field(&game, "alignment"), "-", "{}", game.status());
    assert_eq!(field(&game, "god"), "-", "{}", game.status());
}

#[test]
fn a_cleric_taken_later_asks_for_its_god() {
    if !crate::common::start("faith::a_cleric_taken_later_asks_for_its_god", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("faith-multiclass");
    example_copy(&tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    hero.level = 1;
    // (STR 15 and WIS 13: a fighter that may take cleric levels.)
    hero.stats = Some(StatBlock { abilities: Abilities([15, 12, 14, 10, 13, 8]), hp: 12, ac: 10, speed_ft: 30, ..Default::default() });
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 10);
    while field(&game, "levelup") != "-" {
        game.levelup_command("");
        frames(&mut game, 3);
    }
    assert_eq!(field(&game, "god"), "-", "a fighter was asked for none: {}", game.status());
    game.console_command("xp 300");
    frames(&mut game, 3);
    let out = game.levelup_command("class cleric god brookwen");
    assert!(!out.contains("not offered") && !out.contains("ignored"), "{out}");
    frames(&mut game, 3);
    assert!(field(&game, "class").contains("cleric:1"), "{}", game.status());
    assert_eq!(field(&game, "god"), "brookwen:NG", "{}", game.status());
}

/// `dialog_text="…"` of the status.
fn dialog_text(game: &Game) -> String {
    let s = game.status();
    let Some(at) = s.find(" dialog_text=\"") else { return String::new() };
    s[at + 14..].split("\" ").next().unwrap_or_default().to_string()
}

/// `dialog_options=[…]` of the status, as its words.
fn dialog_options(game: &Game) -> Vec<String> {
    let s = game.status();
    let Some(at) = s.find(" dialog_options=[") else { return Vec::new() };
    let list = &s[at + 17..s[at..].find(']').map_or(s.len(), |e| at + e)];
    list.split("\", \"").map(|o| o.trim_matches('"').to_string()).filter(|o| !o.is_empty()).collect()
}

/// E pressed until the dialog asks (a choice open: its answers) or closes; every text read on
/// the way.
fn talk_until_asked(game: &mut Game, read: &mut Vec<String>) -> Vec<String> {
    for _ in 0..40 {
        frames(game, 30);
        let text = dialog_text(game);
        if !text.is_empty() && read.last() != Some(&text) {
            read.push(text);
        }
        let options = dialog_options(game);
        if !options.is_empty() || (field(game, "dialog") == "false" && field(game, "busy") == "false") {
            return options;
        }
        press(game, "e");
    }
    panic!("the dialog neither asks nor closes: {}", game.status());
}

/// The answer `k` of the open question taken (once its text is typed out: an E before only shows
/// the rest).
fn answer(game: &mut Game, k: usize) {
    frames(game, 120);
    presses(game, "down", k);
    press(game, "e");
}

/// Brother Ansel's *Interact*. He is placed in the village; at the start hour his schedule has him
/// in the chapel as a visitor (a runtime uid from `0x5800_0000` on), so the uid is looked for there.
fn talk_to_ansel(game: &mut Game) -> bool {
    (0..8u32).any(|k| game.raise(&TriggerOn::Interact, EventOwner::Entity(0x5800_0000 + k)))
}

#[test]
fn the_chapel_follows_the_heros_alignment_and_god() {
    if !crate::common::start("faith::the_chapel_follows_the_heros_alignment_and_god", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("faith-chapel");
    let root = tmp.join("proj");
    example_copy(&root);
    let project = Project::load(&root).expect("the example loads");
    let chapel = project.load_map("chapel").expect("the chapel");
    let shrine = chapel.entities.iter().find(|e| e.name == "brookwen_shrine").expect("Brookwen's shrine in the chapel").uid;
    let mut game = Game::new(project, StartOptions { title: false, map: Some("chapel".into()), spawn: Some("entrance".into()), ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "chapel" && !g.fading()), "{}", game.status());
    assert_eq!(game.faith_command("alignment", "neutral good"), "ok neutral-good:NG");

    // A neutral good hero: Brookwen's own mercy, and the good answer among the three.
    let mut read = Vec::new();
    assert!(talk_to_ansel(&mut game), "Brother Ansel talks");
    let options = talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("Brookwen's own mercy is in you")), "{read:?}");
    assert_eq!(options, ["Tell me of Brookwen.", "I want to help Emberbrook.", "Farewell."], "{read:?}");
    // Asked of Brookwen, then the vow: the hero takes her as god.
    answer(&mut game, 0);
    let options = talk_until_asked(&mut game, &mut read);
    assert_eq!(options, ["I will follow the river.", "Not today."], "{read:?}");
    answer(&mut game, 0);
    talk_until_asked(&mut game, &mut read);
    assert!(until(&mut game, 200, |g| field(g, "dialog") == "false" && field(g, "busy") == "false"), "{}", game.status());
    assert_eq!(field(&game, "god"), "brookwen:NG", "{read:?} {}", game.status());
    // Asked again, the good answer (the second shown, its own number 1 of the four): his reply to it.
    assert!(talk_to_ansel(&mut game), "Brother Ansel talks again");
    let options = talk_until_asked(&mut game, &mut read);
    assert_eq!(options, ["Tell me of Brookwen.", "I want to help Emberbrook.", "Farewell."], "{read:?}");
    answer(&mut game, 1);
    talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("Then help the people of Emberbrook")), "{read:?}");
    assert!(until(&mut game, 200, |g| field(g, "dialog") == "false" && field(g, "busy") == "false"), "{}", game.status());

    // Her shrine blesses her follower: Heroic Inspiration, once a day.
    assert_eq!(field(&game, "inspiration"), "none", "{}", game.status());
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(shrine)), "the shrine answers");
    talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("Brookwen blesses her own")), "{read:?}");
    assert_ne!(field(&game, "inspiration"), "none", "held (or armed: the player's option) {}", game.status());
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(shrine)), "the shrine answers again");
    talk_until_asked(&mut game, &mut read);
    assert!(read.last().is_some_and(|t| t.contains("blessed you today already")), "{read:?}");

    // An evil hero: the priest feels the cold, and the evil answer takes the good one's place.
    assert_eq!(game.faith_command("alignment", "evil"), "ok neutral-evil:NE");
    read.clear();
    assert!(talk_to_ansel(&mut game), "Brother Ansel talks again");
    let options = talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("There is a cold in you")), "{read:?}");
    assert_eq!(options, ["Tell me of Brookwen.", "What is in the offering box?", "Farewell."], "{read:?}");
    // (The evil answer is the second shown, its own number 2: his reply to it, then Farewell.)
    answer(&mut game, 1);
    talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("Coins for the poor")), "{read:?}");
    assert!(until(&mut game, 200, |g| field(g, "dialog") == "false" && field(g, "busy") == "false"), "{}", game.status());
    assert!(talk_to_ansel(&mut game), "Brother Ansel talks once more");
    talk_until_asked(&mut game, &mut read);
    answer(&mut game, 2);
    assert!(until(&mut game, 200, |g| field(g, "dialog") == "false" && field(g, "busy") == "false"), "{}", game.status());

    // Without a god, the shrine stays cold.
    assert_eq!(game.faith_command("god", "none"), "ok -");
    read.clear();
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(shrine)), "the shrine answers");
    talk_until_asked(&mut game, &mut read);
    assert!(read.iter().any(|t| t.contains("The shrine stays dry")), "{read:?}");
    // (A hero of no alignment hears no remark and gets two answers.)
    assert_eq!(game.faith_command("alignment", "none"), "ok -");
    read.clear();
    assert!(talk_to_ansel(&mut game), "Brother Ansel talks");
    let options = talk_until_asked(&mut game, &mut read);
    assert_eq!(options, ["Tell me of Brookwen.", "Farewell."], "{read:?}");
    assert_eq!(read.len(), 3, "his welcome, his word on the river and the question, no remark: {read:?}");
}
