//! The rope (0.44, *A party*): at the example's shallow chasm (Whisperwood's ravine, 10 ft, rows 4 to 6 of its
//! north-west corner), on a scratch copy of the example, a party member (the guard Lin, joined) falls in and climbs
//! out: without a rope the Athletics check is a plain roll, with a rope only in her own bag too (nobody above fastens
//! it), with a rope in the hero's bag above it has advantage (`chasm=`'s last event `climbed:…:rope` /
//! `slipped:…:rope`, the roll log's mode). Then the hero falls in with the rope in Lin's bag: the climb menu says the
//! advantage (`chasm_menu=climb:dc10:rope`), the check has it and the toast names whose rope it was. Once Lin has left
//! the party, the hero alone gets nothing from a rope, neither from its own nor from hers.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Mode, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The ravine's tiles the test drops into (Lin's and the hero's), with ground south of them.
const LIN_PIT: (i32, i32) = (6, 6);
const HERO_PIT: (i32, i32) = (4, 6);

/// Whisperwood with the guard Lin (joined, told to stay) at 6,8 and the hero at 4,8, south of the ravine.
fn forest(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let path = root.join("maps/forest.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("Whisperwood loads");
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", 6.0 * 32.0 + 16.0, 8.0 * 32.0 + 31.0);
    e.name = "Lin".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &path).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        // (Nothing of their own on joining; hit points enough for every fall.)
        c.triggers.clear();
        c.stats.get_or_insert_with(StatBlock::default).hp = 300;
    }
    let pos = vec2(4.0 * 32.0 + 16.0, 8.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { map: Some("forest".into()), pos: Some(pos), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 400, |g| field(g, "map") == "forest" && !g.fading()), "Whisperwood: {}", game.status());
    game.world.person.own.max_hp = 300;
    game.world.hero.hp = Some(300);
    game.console_command(r#"follow("Lin")"#);
    game.console_command(r#"order("Lin", "stay")"#);
    frames(&mut game, 3);
    assert!(field(&game, "companions").contains("Lin:") || field(&game, "companions").contains("lin:"), "Lin follows: {}", game.status());
    assert!(game.chasm_command(&format!("at {} {}", LIN_PIT.0, LIN_PIT.1)).starts_with("64/"), "the ravine, 10 ft: {}", game.chasm_command("at 6 6"));
    assert!(game.chasm_command(&format!("at {} {}", HERO_PIT.0, HERO_PIT.1)).starts_with("64/"), "the ravine at the hero's pit");
    game
}

/// `who` falls into `pit` and tries to climb out at once: the climb's last event and the mode of its Athletics roll.
fn fall_and_climb(game: &mut Game, who: &str, pit: (i32, i32)) -> (String, Mode) {
    let said = game.chasm_command(&format!("fall {who} {} {}", pit.0, pit.1));
    assert!(said.starts_with("fell "), "{who} falls: {said}");
    let menu = field(game, "chasm_menu");
    let said = game.chasm_command(&format!("climb {who}"));
    assert!(said.starts_with("climbed ") || said.starts_with("slipped "), "{who} tries to climb out: {said} (menu {menu})");
    let roll = game.world.dice.rolls.last().expect("the climb's roll").clone();
    assert!(roll.label.contains("Athletics"), "the last roll is the climb's: {roll:?}");
    eprintln!("[rope] {who}: {} {:?} {} (menu {menu})", roll.label, roll.mode, roll.dice);
    // (Slipped back: out again, so the next case starts from the rim.)
    while game.chasm_command(&format!("climb {who}")).starts_with("slipped ") {}
    (last_of(&said), roll.mode)
}

/// The chasm event the climb left (`climbed:…` / `slipped:…`), from the command's own answer.
fn last_of(said: &str) -> String {
    let at = said.find(" last=").expect("last=");
    said[at + 6..].split(' ').next().unwrap_or_default().to_string()
}

#[test]
fn a_comrades_rope_gives_the_climb_advantage() {
    if !crate::common::start("party_rope::a_comrades_rope_gives_the_climb_advantage", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_rope");
    let mut game = forest(&tmp);

    // No rope anywhere: a plain roll.
    let (ev, mode) = fall_and_climb(&mut game, "Lin", LIN_PIT);
    assert_eq!(mode, Mode::Normal, "no rope: {ev}");
    assert!(!ev.ends_with(":rope") && ev.contains(":dc10"), "{ev}");

    // A rope in Lin's own bag: nobody above fastens it.
    game.console_command(r#"give_item_to("Lin", "rope-hempen-50-feet", 1)"#);
    frames(&mut game, 3);
    let (ev, mode) = fall_and_climb(&mut game, "Lin", LIN_PIT);
    assert_eq!(mode, Mode::Normal, "her own rope: {ev}");
    assert!(!ev.ends_with(":rope"), "{ev}");

    // The hero above with a rope: advantage.
    game.console_command(r#"give_item("rope-hempen-50-feet", 1)"#);
    frames(&mut game, 2);
    let (ev, mode) = fall_and_climb(&mut game, "Lin", LIN_PIT);
    assert_eq!(mode, Mode::Advantage, "the hero's rope: {ev}");
    assert!(ev.ends_with(":rope") && ev.contains(":dc10"), "{ev}");

    // Out of the rope's reach (30 ft, six tiles from the hero at 4,8): further along the ravine the rope doesn't help.
    let far = (11..40).map(|x| (x, 6)).find(|t| game.chasm_command(&format!("at {} {}", t.0, t.1)).starts_with("64/")).expect("the ravine goes on east of x 10");
    let (ev, mode) = fall_and_climb(&mut game, "Lin", far);
    assert_eq!(mode, Mode::Normal, "seven tiles or more from the hero's rope, at {far:?}: {ev}");
    assert!(!ev.ends_with(":rope"), "{ev}");

    // The hero falls in, Lin above with her rope: the menu says it, the check has advantage, the toast names it.
    game.console_command(r#"take_item("rope-hempen-50-feet", 1)"#);
    frames(&mut game, 2);
    let said = game.chasm_command(&format!("fall player {} {}", HERO_PIT.0, HERO_PIT.1));
    assert!(said.starts_with("fell "), "the hero falls: {said}");
    assert_eq!(field(&game, "chasm_menu"), "climb:dc10:rope>climb", "the climb offered with the rope's advantage");
    let said = game.chasm_command("climb player");
    let roll = game.world.dice.rolls.last().expect("the climb's roll").clone();
    assert!(roll.label.contains("Athletics") && roll.mode == Mode::Advantage, "the hero's climb with Lin's rope: {roll:?} {said}");
    assert!(last_of(&said).ends_with(":rope"), "{said}");
    frames(&mut game, 2);
    assert!(game.status().contains("Lin's rope: advantage"), "the toast names the rope: {}", game.status());
    while game.chasm_command("climb player").starts_with("slipped ") {}

    // Lin leaves: the hero alone, its own rope or hers count for nothing.
    game.console_command(r#"give_item("rope-hempen-50-feet", 1)"#);
    game.console_command(r#"stop_following("Lin")"#);
    frames(&mut game, 3);
    let (ev, mode) = fall_and_climb(&mut game, "player", HERO_PIT);
    assert_eq!(mode, Mode::Normal, "a lone hero: {ev}");
    assert!(!ev.ends_with(":rope"), "{ev}");
}
