//! The clothes a background hands out are wearable: a new hero (the example's creator walked with
//! its first choices: a fighter, the Acolyte) has the Acolyte's robes in the bag, not on; put on,
//! they go into the clothing slot and the figure shows the robe; taken off, they are back in the
//! bag and the robe is gone from the figure.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, key_from_name};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, frames, until, Scratch};

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The creator's status (`creator=Some("…")`), empty while it is closed.
fn creator(game: &Game) -> String {
    let s = game.status();
    let Some(at) = s.find(" creator=Some(\"") else { return String::new() };
    s[at + 15..].split('"').next().unwrap_or_default().to_string()
}

/// What the clothing slot holds (`equip=`'s first slot, `-` = nothing).
fn clothing(game: &Game) -> String {
    let s = game.status();
    let rest = &s[s.find(" equip=[").expect("equip=") + " equip=[".len()..];
    rest[..rest.find(']').unwrap()].split(", ").next().unwrap_or_default().trim_matches('"').to_string()
}

/// The player's figure's pieces by style (`parts=`'s `player:…`).
fn player_parts(game: &Game) -> String {
    let s = game.status();
    let rest = &s[s.find(" parts=[").expect("parts=") + " parts=[".len()..];
    let rest = &rest[..rest.find(']').unwrap_or(rest.len())];
    rest.split(' ').find_map(|p| p.trim_matches([',', '"']).strip_prefix("player:")).unwrap_or_default().to_string()
}

/// The bag's ids (`inv={…}`).
fn bag(game: &Game) -> String {
    let s = game.status();
    let rest = &s[s.find(" inv={").expect("inv=")..];
    rest[..rest.find('}').unwrap_or(rest.len())].to_string()
}

#[test]
fn starting_clothes_are_worn_when_put_on() {
    if !crate::common::start("starter_clothes::starting_clothes_are_worn_when_put_on", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("starter-clothes");
    example_copy(&tmp.join("proj"));
    let mut project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The example's step *Your party* is not this test's matter: the creator ends in the game.)
    project.config.party_building.enabled = false;
    let robes = project.db.item("robes").expect("the library's robes");
    assert_eq!((robes.wear.as_str(), robes.max_stack), ("robe", 1), "robes are worn as the kit's robe, one to a slot");
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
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
    assert!(creator(&game).contains(" who "), "the creator opens: {}", game.status());
    // Every step with its first choices (the background's is the Acolyte), the store to its Start button.
    let mut background = String::new();
    for _ in 0..12 {
        let c = creator(&game);
        if c.is_empty() {
            break;
        }
        if let Some(at) = c.find("bg:") {
            background = c[at + 3..].split(' ').next().unwrap_or_default().to_string();
        }
        if c.contains(" store ") {
            press(&mut game, "up");
            press(&mut game, "up");
        }
        press(&mut game, "enter");
    }
    assert!(creator(&game).is_empty(), "the hero is made: {}", creator(&game));
    assert_eq!(background, "acolyte", "the first background");
    assert!(until(&mut game, 600, |g| !g.fading() && g.status().contains(" abilities=")), "{}", game.status());
    frames(&mut game, 10);

    // In the bag, not on: the hero wears what it started in (the example's hero: a blue tunic, under the fighter's mail).
    assert!(bag(&game).contains("\"robes\""), "the Acolyte's robes are in the bag: {}", bag(&game));
    let started_in = clothing(&game);
    assert_ne!(started_in, "robes", "nothing from the background is put on by itself: {}", game.status());
    // (Script lines wait for the intro's cutscene. Armour shows over the clothes: the mail off
    // first, so the clothes show.)
    // (Space hurries the cut-scene on, E answers its lines.)
    let space = key_from_name("space").unwrap();
    for _ in 0..400 {
        if game.status().contains(" busy=false") {
            break;
        }
        inject(&[space], &[]);
        frames(&mut game, 10);
        press(&mut game, "e");
    }
    inject(&[], &[]);
    assert!(until(&mut game, 60, |g| g.status().contains(" busy=false")), "the intro ends: {}", game.status());
    game.console_command(r#"unequip("player", "body")"#);
    assert!(until(&mut game, 60, |g| !g.status().contains("\"chainmail\", \"greatsword\"")), "the mail comes off: {}", game.status());
    let before = player_parts(&game);
    eprintln!("[clothes] started in {started_in}: {before}");
    assert!(!before.split('+').any(|p| p == "robe" || p == "chain_mail"), "{before}");

    // Put on: the clothing slot holds them, the figure wears the robe.
    assert_eq!(game.item_command("equip", "robes"), "ok");
    frames(&mut game, 3);
    assert_eq!(clothing(&game), "robes", "{}", game.status());
    let worn = player_parts(&game);
    eprintln!("[clothes] robes on: {worn}");
    assert!(worn.split('+').any(|p| p == "robe"), "the figure shows the robe: {worn}");
    assert!(!bag(&game).contains("\"robes\""), "out of the bag: {}", bag(&game));

    // Taken off: back into the bag, the robe gone from the figure.
    game.console_command(r#"unequip("player", "clothing")"#);
    assert!(until(&mut game, 60, |g| clothing(g) == "-"), "{}", game.status());
    assert_eq!(clothing(&game), "-", "{}", game.status());
    assert!(bag(&game).contains("\"robes\""), "back in the bag: {}", bag(&game));
    let off = player_parts(&game);
    eprintln!("[clothes] robes off: {off}");
    assert!(!off.split('+').any(|p| p == "robe"), "the robe is off: {off}");
}
