//! The party (0.44): it holds at most `ProjectConfig::party_size` characters, the hero included (a member beyond it
//! is refused, nothing changes, the game says so), a member with a class who joins below the hero's level is given
//! exactly the least experience of the hero's level (one above keeps its own), and the script words `join_party`,
//! `leave_party`, `party_size()`, `party_max()`, `party_full()`; on a scratch copy of the example in a test room.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero (a level 3 fighter) at 3,6 and, beside them, Kit, Lin and Max (the definition `guard_f`, a
/// level 1 fighter) and Bo (the definition `guard`, a level 5 fighter); the party's size `size`.
fn room(tmp: &Scratch, size: u32) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("partyroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (name, def, x, y) in [("kit", "guard_f", 5, 6), ("lin", "guard_f", 5, 4), ("max", "guard_f", 5, 8), ("bo", "guard", 7, 6)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        if name == "kit" {
            // (What her *Joined the party* sees: her experience as the join left it.)
            e.triggers = vec![Trigger { actions: vec![Action::RunScript { function: "kit_joined".into() }], ..Trigger::new(TriggerOn::JoinedParty) }];
        }
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/partyroom.map")).unwrap();
    std::fs::write(root.join("scripts/party_test.rhai"), "fn kit_joined() { set_var(\"seen_xp\", xp(\"kit\")); }\n").unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"partyroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.progression.enabled = true;
    project.config.party_size = size;
    for c in project.db.characters.iter_mut() {
        if c.id == "guard_f" || c.id == "guard" {
            c.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
            c.level = if c.id == "guard" { 5 } else { 1 };
            // (No triggers of their own: nothing but the party's rules acts on a join.)
            c.triggers.clear();
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "partyroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 3;
    game.world.hero.xp = 900;
    game
}

fn member<'a>(game: &'a Game, name: &str) -> Option<&'a rustpg_engine::state::Companion> {
    game.world.companions.iter().find(|c| c.name == name)
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.vars.get(name).copied().unwrap_or(0)
}

/// `party_size()`, `party_max()` and `party_full()` (as 1 / 0) as a script reads them.
fn said(game: &mut Game) -> (i64, i64, i64) {
    game.console_command(r#"set_var("n", party_size()); set_var("most", party_max()); set_var("full", if party_full() { 1 } else { 0 })"#);
    frames(game, 2);
    (var(game, "n"), var(game, "most"), var(game, "full"))
}

/// Asks `who` to join and waits a moment (a refusal changes nothing to wait for); the level-up choices a join brings
/// are made with the first options, as the window's Done (the window open would hold the next events back).
fn ask(game: &mut Game, who: &str) {
    game.console_command(&format!(r#"join_party("{who}")"#));
    frames(game, 4);
    settle(game);
}

fn settle(game: &mut Game) {
    while !game.world.levelups.is_empty() {
        let who = game.world.levelups[0].who.clone();
        assert!(game.levelup_command("").starts_with(&who));
    }
    frames(game, 2);
}

#[test]
fn the_party_holds_no_more_than_its_size() {
    if !crate::common::start("party::the_party_holds_no_more_than_its_size", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_size");
    let mut game = room(&tmp, 2);
    assert_eq!(field(&game, "party"), "1/2", "the hero alone: {}", game.status());
    assert_eq!(said(&mut game), (1, 2, 0));
    // The hero and one more.
    ask(&mut game, "kit");
    assert!(member(&game, "kit").is_some(), "Kit joins: {}", game.status());
    assert_eq!(field(&game, "party"), "2/2");
    assert_eq!(said(&mut game), (2, 2, 1));
    // Full: Lin is refused, nothing changes, the game says so.
    ask(&mut game, "lin");
    assert!(member(&game, "lin").is_none(), "Lin can't join a full party: {}", game.status());
    assert_eq!(game.world.companions.len(), 1);
    let status = game.status();
    let companions = status.split(" companions=").nth(1).and_then(|c| c.split(" party=").next()).unwrap_or_default().to_string();
    assert!(!companions.contains("lin:"), "Lin is no companion on the map: {status}");
    assert!(status.contains("The party is full: ") && status.contains(" can't join."), "the message: {status}");
    // `leave_party`: room again.
    game.console_command(r#"leave_party("kit")"#);
    assert!(until(&mut game, 30, |g| member(g, "kit").is_none()), "Kit leaves: {}", game.status());
    assert_eq!(field(&game, "party"), "1/2");
    // Size 1: the hero alone, nobody joins.
    game.project.config.party_size = 1;
    assert_eq!(said(&mut game), (1, 1, 1));
    assert_eq!(field(&game, "party"), "1/1");
    ask(&mut game, "kit");
    assert!(game.world.companions.is_empty(), "nobody joins a party of one: {}", game.status());
    // Size 4: three more, then full; the fourth asked (Bo) is refused. `follow` is still a way in.
    game.project.config.party_size = 4;
    ask(&mut game, "kit");
    ask(&mut game, "lin");
    game.console_command(r#"follow("max")"#);
    frames(&mut game, 4);
    assert_eq!(field(&game, "party"), "4/4", "{}", game.status());
    assert_eq!(said(&mut game), (4, 4, 1));
    ask(&mut game, "bo");
    assert!(member(&game, "bo").is_none() && game.world.companions.len() == 3, "Bo can't join: {}", game.status());
    // `stop_following` is still a way out.
    game.console_command(r#"stop_following("lin")"#);
    assert!(until(&mut game, 30, |g| member(g, "lin").is_none()), "Lin leaves: {}", game.status());
    assert_eq!(said(&mut game), (3, 4, 0));
}

#[test]
fn a_member_joins_at_the_heros_level() {
    if !crate::common::start("party::a_member_joins_at_the_heros_level", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_level");
    let mut game = room(&tmp, 4);
    let least = rustpg_engine::progression::Progression::default().xp_for_level(3);
    // Kit (level 1) joins the level 3 hero: exactly the least experience of level 3, not more.
    game.console_command(r#"join_party("kit")"#);
    assert!(until(&mut game, 30, |g| member(g, "kit").is_some()), "Kit joins: {}", game.status());
    let k = member(&game, "kit").expect("Kit joins");
    assert_eq!((k.sheet.level, k.sheet.xp), (3, least), "Kit at the hero's level");
    assert_eq!((game.world.hero.level, game.world.hero.xp), (3, 900), "the hero's experience is untouched");
    // Her levels' choices wait in the level-up window (a fighter's level 3: the subclass).
    let waiting: Vec<u32> = game.world.levelups.iter().filter(|p| p.who != "player").map(|p| p.level).collect();
    assert!(waiting.contains(&3), "Kit's level 3 waits: {waiting:?}");
    // Her *Joined the party* script saw it already.
    settle(&mut game);
    assert!(until(&mut game, 30, |g| var(g, "seen_xp") != 0), "Kit's Joined the party ran: {:?}", game.world.vars);
    assert_eq!(var(&game, "seen_xp"), least as i64, "her event sees the experience the join gave");
    // Bo (level 5) above the hero's level keeps his own.
    ask(&mut game, "bo");
    let b = member(&game, "bo").expect("Bo joins");
    assert_eq!((b.sheet.level, b.sheet.xp), (5, rustpg_engine::progression::Progression::default().xp_for_level(5)), "Bo keeps level 5");
}

/// The test world for a visitor: `vee` (the definition `guard_f`, no class) is placed on `home` and spends the whole day
/// on `inn` by her schedule; `far` is a third map. The hero starts on `inn`.
fn visitor_world(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    for name in ["home", "inn", "far"] {
        let mut m = Map::new(name, 16, 12);
        let grass = m.material_value("grass").unwrap();
        m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
        if name == "home" {
            let uid = m.alloc_uid();
            let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", 9.0 * 32.0 + 16.0, 9.0 * 32.0 + 31.0);
            e.name = "vee".into();
            e.schedule = vec![rustpg_engine::entity::ScheduleStop { map: "inn".into(), ..rustpg_engine::entity::ScheduleStop::new(0.0, 6, 6) }];
            m.entities.push(e);
        }
        rustpg_engine::map::io::save(&m, &root.join(format!("maps/{name}.map"))).unwrap();
    }
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"inn\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = None;
        c.triggers.clear();
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "inn" && !g.fading()), "the inn: {}", game.status());
    game
}

/// The part of the status line from ` KEY=` to the next field (lists hold spaces).
fn part(game: &Game, key: &str) -> String {
    let status = game.status();
    let Some(at) = status.find(&format!(" {key}=")) else { return String::new() };
    let rest = &status[at + key.len() + 2..];
    let end = rest.find("] ").map_or(rest.len(), |e| e + 1);
    rest[..end].to_string()
}

/// How many times Vee is on this map: under her schedule (`schedule=`) and in the party (`companions=`), and as a member.
fn vee(game: &Game) -> (usize, usize, bool) {
    (part(game, "schedule").matches("\"vee:").count(), part(game, "companions").matches("\"vee:").count(), member(game, "vee").is_some())
}

fn go(game: &mut Game, map: &str) {
    game.console_command(&format!("teleport {map}"));
    assert!(until(game, 300, |g| field(g, "map") == map && !g.fading()), "to {map}: {}", game.status());
    frames(game, 4);
}

fn save_and_load(game: &mut Game, slot: &str, map: &str) {
    game.save_game(slot).expect("saved");
    game.load_game(slot).expect("the save loads");
    frames(game, 2);
    assert!(until(game, 300, |g| field(g, "map") == map && !g.fading()), "loaded on {map}: {}", game.status());
    frames(game, 4);
}

#[test]
fn a_visitor_joins_where_it_stands() {
    if !crate::common::start("party::a_visitor_joins_where_it_stands", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_visitor");
    let mut game = visitor_world(&tmp);
    // Vee is at the inn by her schedule, placed at home.
    assert_eq!(vee(&game), (1, 0, false), "Vee visits the inn: {}", game.status());
    ask(&mut game, "vee");
    let m = member(&game, "vee").expect("Vee joins at the inn").clone();
    assert_eq!(m.map, "home", "a member by where she is placed");
    assert_eq!(vee(&game), (0, 1, true), "once, as a member: {}", game.status());
    // Saved and loaded at the inn: still once, as a member.
    save_and_load(&mut game, "visitor1", "inn");
    assert_eq!(vee(&game), (0, 1, true), "loaded at the inn: {}", game.status());
    // She follows onto a third map, and onto her home map without meeting herself there.
    go(&mut game, "far");
    assert_eq!(vee(&game), (0, 1, true), "she follows to far: {}", game.status());
    go(&mut game, "home");
    assert_eq!(vee(&game), (0, 1, true), "at home she is a member, not also placed: {}", game.status());
    go(&mut game, "far");
    save_and_load(&mut game, "visitor2", "far");
    assert_eq!(vee(&game), (0, 1, true), "loaded on far: {}", game.status());
    // She leaves on far: gone from it, back under her schedule.
    game.console_command(r#"leave_party("vee")"#);
    assert!(until(&mut game, 30, |g| member(g, "vee").is_none()), "Vee leaves: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(vee(&game), (0, 0, false), "nobody on far: {}", game.status());
    save_and_load(&mut game, "visitor3", "far");
    // At home: her schedule has her at the inn.
    go(&mut game, "home");
    let s = part(&game, "schedule");
    assert_eq!(vee(&game), (1, 0, false), "home: {s}");
    assert!(s.contains("(elsewhere)"), "at home she is elsewhere (the inn): {s}");
    // At the inn: there once, at her stop.
    go(&mut game, "inn");
    let s = part(&game, "schedule");
    assert_eq!(vee(&game), (1, 0, false), "the inn: {s}");
    assert!(s.contains("\"vee:00:00>inn@6,6\""), "at her stop: {s}");
    // Joined and left at the inn itself: she stays and goes on with her day there, once, also after a load.
    ask(&mut game, "vee");
    assert_eq!(vee(&game), (0, 1, true), "joined again: {}", game.status());
    game.console_command(r#"leave_party("vee")"#);
    assert!(until(&mut game, 30, |g| member(g, "vee").is_none()), "Vee leaves at the inn: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(vee(&game), (1, 0, false), "under her schedule at the inn: {}", game.status());
    save_and_load(&mut game, "visitor4", "inn");
    let s = part(&game, "schedule");
    assert_eq!(vee(&game), (1, 0, false), "loaded at the inn: {s}");
    assert!(s.contains("\"vee:00:00>inn@6,6\""), "at her stop: {s}");
}
