//! The party's leader (0.44): the hero leads unless a member is made leader, by `set_leader()` or the member window's
//! *Make leader*; outside fights the ability checks made for the party are the leader's (its stat block; the roll log
//! names it); *Take the lead back* and a leader who leaves the party give the lead to the hero again; saved and loaded.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero (STR 1, no proficiencies: Athletics at most 15) at 3,6 and Kit beside them (the definition
/// `guard_f` without a class, a stat block of STR 30, Athletics and CR 20: Athletics at least 17).
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut m = Map::new("leadroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "kit".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/leadroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"leadroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = None;
        c.triggers.clear();
        let mut b = c.stats.clone().unwrap_or_else(rustpg_engine::srd::commoner);
        b.abilities = Abilities([30, 10, 10, 10, 10, 10]);
        b.proficiencies = vec!["athletics".into()];
        b.cr = "20".into();
        c.stats = Some(b);
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "leadroom" && !g.fading()), "the test room: {}", game.status());
    weak_hero(&mut game);
    game
}

fn weak_hero(game: &mut Game) {
    game.world.abilities = Abilities([1, 10, 10, 10, 10, 10]);
    game.world.ability_base = None;
    game.world.proficiencies.clear();
    game.world.heroic_inspiration = false;
    frames(game, 2);
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.vars.get(name).copied().unwrap_or(-1)
}

/// A script's Athletics check against DC 16 (1 = passed) and the roll's line.
fn athletics(game: &mut Game) -> (i64, String) {
    game.console_command(r#"set_var("passed", if check("athletics", 16) { 1 } else { 0 })"#);
    frames(game, 2);
    (var(game, "passed"), game.world.rolls.last().map(|r| r.label.clone()).unwrap_or_default())
}

/// A click of the left button at screen point `pos`.
fn click(game: &mut Game, pos: Vec2) {
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

#[test]
fn the_leader_makes_the_partys_checks() {
    if !crate::common::start("party_lead::the_leader_makes_the_partys_checks", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_lead");
    let mut game = room(&tmp);
    assert_eq!(field(&game, "leader"), "player", "the hero leads alone: {}", game.status());
    game.console_command(r#"join_party("kit")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "kit")), "Kit joins: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(field(&game, "leader"), "player", "joining doesn't change the lead");
    // The hero's check: at most 15 against 16 (Kit helps: advantage, still too weak).
    let (passed, line) = athletics(&mut game);
    assert_eq!(passed, 0, "the hero fails: {line}");
    assert!(line.starts_with("Athletics"), "the hero's line: {line}");

    // By script: Kit leads, at once; the check right after it is Kit's.
    game.console_command(r#"set_leader("kit"); set_var("kit_leads", if leader() == "kit" { 1 } else { 0 }); set_var("passed", if check("athletics", 16) { 1 } else { 0 }); set_var("bonus", modifier("athletics"))"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "kit_leads"), 1, "leader() says kit");
    assert_eq!(var(&game, "passed"), 1, "Kit's check passes: {:?}", game.world.rolls.last());
    assert_eq!(var(&game, "bonus"), 16, "Kit's Athletics: +10 STR, +6 proficiency");
    let kit_name = game.world.leading.as_ref().map(|l| l.name.clone()).expect("Kit's block leads");
    assert!(game.world.rolls.last().is_some_and(|r| r.label == format!("{kit_name}: Athletics")), "the roll names Kit: {:?}", game.world.rolls.last());
    assert_eq!(field(&game, "leader"), "kit");
    // Saving throws stay the hero's.
    game.console_command(r#"set_var("saved", if save("str", 16) { 1 } else { 0 })"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "saved"), 0, "the hero's STR save: {:?}", game.world.rolls.last());
    // Every check of the party is Kit's now, each line naming Kit.
    for _ in 0..5 {
        let (passed, line) = athletics(&mut game);
        assert_eq!((passed, line.as_str()), (1, format!("{kit_name}: Athletics").as_str()));
    }

    // Saved and loaded: Kit still leads.
    game.save_game("lead").expect("saved");
    let saved = std::fs::read_to_string(tmp.join("proj/saves/lead.ron")).unwrap();
    assert!(saved.contains("leader: \"leadroom:"), "the save keeps the leader");
    game.load_game("lead").expect("the save loads");
    frames(&mut game, 2);
    assert!(until(&mut game, 300, |g| field(g, "map") == "leadroom" && !g.fading()), "loaded: {}", game.status());
    weak_hero(&mut game);
    assert_eq!(field(&game, "leader"), "kit", "loaded: {}", game.status());
    assert_eq!(athletics(&mut game).0, 1, "Kit's check after the load");

    // Through the window: *Take the lead back*, then *Make leader* again.
    game.console_command(r#"open_companion("kit")"#);
    assert!(until(&mut game, 30, |g| g.lead_button_pos().is_some()), "Kit's window opens: {}", game.status());
    let at = game.lead_button_pos().unwrap();
    click(&mut game, at);
    assert_eq!(field(&game, "leader"), "player", "the hero takes the lead back: {}", game.status());
    let at = game.lead_button_pos().expect("the window stays open");
    click(&mut game, at);
    assert_eq!(field(&game, "leader"), "kit", "Make leader: {}", game.status());
    rustpg_engine::runtime::input::inject(&[rustpg_engine::gfx::prelude::KeyCode::Escape], &[rustpg_engine::gfx::prelude::KeyCode::Escape]);
    frames(&mut game, 1);
    rustpg_engine::runtime::input::inject(&[], &[]);
    frames(&mut game, 2);
    assert!(game.lead_button_pos().is_none(), "the window closed");
    assert_eq!(athletics(&mut game).0, 1, "Kit's check, chosen in the window");

    // Kit leaves: the hero leads again, and the checks are theirs.
    game.console_command(r#"leave_party("kit")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.is_empty()), "Kit leaves: {}", game.status());
    frames(&mut game, 2);
    assert_eq!(field(&game, "leader"), "player", "the lead back to the hero: {}", game.status());
    let (passed, line) = athletics(&mut game);
    assert_eq!(passed, 0, "the hero's check again: {line}");
    game.save_game("after").expect("saved");
    assert!(!std::fs::read_to_string(tmp.join("proj/saves/after.ron")).unwrap().contains("leader:"), "no leader saved for the hero");
}
