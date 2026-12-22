//! Building the party (0.44, `runtime/party_builder.rs`, `runtime/waiting.rs`) on a scratch copy of the example whose
//! start map is a test hall: three ready-made characters (Brannoc and Ilse placed on a second map, the annex; Tam in the
//! hall itself), offered on the step *Your party* after the character creator.
//!
//! - Through the creator to the step: three cards picked by clicks, a fourth member refused (the party is full); the
//!   game begins with the party of four on the start map in formation, each at the hero's level, its *Joined the
//!   party* fired, their placements away.
//! - A member of the player's own made in the creator run again (named, the creator's pages driven by keys), saved and
//!   loaded, in a fight, dismissed (it waits where it left), asked again by talking to it, sent to the annex by
//!   `wait_at` (and a ready-made one too, joined from the annex by `join_party`), both found there after a map change.
//! - The step switched off: no page; members of the player's own off: no button; *Begin* alone; picking refused beyond
//!   the party's size.
//! - Twelve cards in a 4:3 window: eight shown, the rest reached by the keys (the page scrolls) and by the wheel.

use std::path::Path;

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::{PartyBuilding, Project};
use rustpg_engine::runtime::input::{inject, inject_mouse, inject_text, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// A click at `pos` (the interface's points).
fn click(game: &mut Game, pos: Vec2) {
    let l = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![l], down: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// A click on a control of *Your party* (`pick NAME`, `create`, `begin`…).
fn builder(game: &mut Game, what: &str, arg: &str) {
    let at = game.party_builder_pos(what, arg).unwrap_or_else(|| panic!("no {what} {arg} on the page: {}", creator(game)));
    click(game, at);
}

/// The creator's status (`creator=Some("…")`: the step *Your party* while its page is open), empty while it is closed.
fn creator(game: &Game) -> String {
    let s = game.status();
    let Some(at) = s.find(" creator=Some(\"") else { return String::new() };
    s[at + 15..].split('"').next().unwrap_or_default().to_string()
}

/// The `companions=` field whole.
fn companions(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" companions=").expect("companions=");
    let rest = &status[at + 12..];
    rest[..rest.find(']').map_or(rest.len(), |k| k + 1)].to_string()
}

/// A member's tile from `companions=` (`name:hp/max…@x,y`).
fn member_tile(game: &Game, name: &str) -> (i32, i32) {
    let c = companions(game);
    let part = c.split(&format!("\"{name}:")).nth(1).unwrap_or_else(|| panic!("{name} in {c}"));
    let at = part.split('"').next().unwrap().rsplit('@').next().unwrap();
    let (x, y) = at.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

fn hero_tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let t = t.trim_matches(|c| c == '(' || c == ')');
    let (x, y) = t.split_once(',').unwrap_or_else(|| panic!("tile={t}"));
    (x.parse().unwrap(), y.parse().unwrap())
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.vars.get(name).copied().unwrap_or(0)
}

/// The picture of the screen into `RUSTPG_PARTY_SHOT`, when it is set.
fn keep(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_PARTY_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        gfx::texture::get_screen_data().export_png(&Path::new(&dir).join(name).to_string_lossy());
    }
}

fn zone(m: &mut Map, name: &str, x: u32, y: u32) {
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: name.into(), x, y, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: ZoneShape::default() });
}

/// A character placed at `x, y` whose own triggers count its joins and leaves (`joined` / `left`).
fn person(m: &mut Map, def: &str, name: &str, x: u32, y: u32) {
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
    e.name = name.into();
    let count = |var: &str| vec![Action::SetVar { name: var.into(), op: rustpg_engine::events::VarOp::Add, value: 1 }];
    e.triggers = vec![Trigger { actions: count("joined"), ..Trigger::new(TriggerOn::JoinedParty) }, Trigger { actions: count("left"), ..Trigger::new(TriggerOn::LeftParty) }];
    m.entities.push(e);
}

/// The scratch project: the hall (the start map, 24 x 14 tiles of grass: the spawn `start` at 5,7, Tam at 18,3) and the
/// annex (16 x 12: Brannoc at 4,4, Ilse at 6,4, the spawn `door` at 8,8, a goblin far off at 14,10 that can't hurt
/// anyone much); the three ready-made characters copies of the example's `guard_f`, fighters of level 1 with a line of
/// description. *Your party* on, members of the player's own as `own`, the creator as `creator`.
fn party_project(tmp: &Scratch, creator: bool, own: bool) -> Project {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut hall = Map::new("partyhall", 24, 14);
    let grass = hall.material_value("grass").unwrap();
    hall.ground.paint_rect((0.0, 0.0), (24.0 * 32.0, 14.0 * 32.0), grass);
    zone(&mut hall, "start", 5, 7);
    person(&mut hall, "pc_tam", "Tam", 18, 3);
    rustpg_engine::map::io::save(&hall, &root.join("maps/partyhall.map")).unwrap();
    let mut annex = Map::new("annex", 16, 12);
    let grass = annex.material_value("grass").unwrap();
    annex.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    zone(&mut annex, "door", 8, 8);
    person(&mut annex, "pc_brannoc", "Brannoc", 4, 4);
    person(&mut annex, "pc_ilse", "Ilse", 6, 4);
    let uid = annex.alloc_uid();
    let mut gob = EntityInstance::new(uid, EntityKind::Character, "goblin", 14.0 * 32.0 + 16.0, 10.0 * 32.0 + 31.0);
    gob.name = "Gob".into();
    annex.entities.push(gob);
    rustpg_engine::map::io::save(&annex, &root.join("maps/annex.map")).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.start_map = "partyhall".into();
    project.config.start_spawn = "start".into();
    project.config.creation.enabled = creator;
    project.config.progression.enabled = true;
    project.config.party_size = 4;
    // (The example's own hooks send a member who leaves to a tavern: here the engine's own behaviour is tested.)
    project.config.hooks.retain(|h| !matches!(h.hook.as_str(), "party_join" | "party_leave" | "waiting_talk"));
    project.config.party_building = PartyBuilding { enabled: true, ready_made: vec!["pc_brannoc".into(), "pc_ilse".into(), "pc_tam".into()], own_members: own };
    let guard = project.db.character("guard_f").cloned().expect("the example's guard_f");
    for (id, name, line) in [("pc_brannoc", "Brannoc", "A sellsword from the north. He talks little."), ("pc_ilse", "Ilse", "A soldier who lost her company. She wants a new one."), ("pc_tam", "Tam", "The miller's son, eager to see the world.")] {
        let mut d = guard.clone();
        (d.id, d.name, d.description) = (id.into(), name.into(), line.into());
        d.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
        d.level = 1;
        d.triggers.clear();
        project.db.characters.push(d);
    }
    for c in project.db.characters.iter_mut().filter(|c| c.id == "goblin") {
        let s = c.stats.get_or_insert_with(StatBlock::default);
        (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
    }
    project.db.reindex();
    project
}

/// The title screen's *New game*: the creator (or, without it, the step *Your party*) opens.
fn new_game(game: &mut Game) {
    frames(game, 60);
    press(game, "e");
    frames(game, 30);
    for _ in 0..5 {
        if !creator(game).is_empty() {
            return;
        }
        press(game, "enter");
        frames(game, 30);
    }
    panic!("New game opens nothing: {}", game.status());
}

/// Takes the level-up windows a join opened (each member's open choices, the first offered).
fn settle(game: &mut Game) {
    while !game.world.levelups.is_empty() {
        let who = game.world.levelups[0].who.clone();
        assert!(game.levelup_command("").starts_with(&who));
    }
    frames(game, 2);
}

/// The creator's pages gone through by keys (Enter; on the store, up to its *Next* first) until it closes or the step
/// *Your party* opens.
fn through_the_creator(game: &mut Game) {
    for _ in 0..20 {
        let c = creator(game);
        if c.is_empty() || c.starts_with("party ") {
            return;
        }
        if c.contains(" store ") {
            press(game, "up");
            press(game, "up");
        }
        press(game, "enter");
        frames(game, 5);
    }
    panic!("the creator doesn't end: {}", creator(game));
}

#[test]
fn three_ready_made_members_join_from_where_they_are_placed() {
    if !crate::common::start("party_builder::three_ready_made_members_join_from_where_they_are_placed", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_ready");
    let project = party_project(&tmp, true, true);
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    assert!(creator(&game).contains(" who "), "the creator first: {}", creator(&game));
    through_the_creator(&mut game);
    let c = creator(&game);
    assert!(c.starts_with("party 1/4 cards[Brannoc,Ilse,Tam] own[] sel:card:Brannoc create"), "after the creator's last page, *Your party*: {c}");
    // Back goes to the creator's last page, and on again.
    builder(&mut game, "back", "");
    assert!(creator(&game).contains(" store "), "back on the creator's last page: {}", creator(&game));
    // (Its *Next* still selected.)
    press(&mut game, "enter");
    assert!(creator(&game).starts_with("party 1/4 "), "{}", creator(&game));

    // Three cards picked by clicks (and one dropped and picked again).
    for name in ["Brannoc", "Tam", "Tam", "Ilse", "Tam"] {
        builder(&mut game, "pick", name);
    }
    let c = creator(&game);
    assert!(c.starts_with("party 4/4 cards[Brannoc*,Ilse*,Tam*] own[]"), "three picked: {c}");
    keep("builder-cards.png");
    // A fourth can't come: the party is full.
    builder(&mut game, "create", "");
    let c = creator(&game);
    assert!(c.starts_with("party 4/4 ") && c.contains("msg:The party is full (4 of 4)."), "no member made beyond the size: {c}");

    builder(&mut game, "begin", "");
    assert!(creator(&game).is_empty(), "the page closes");
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && field(g, "party") == "4/4"), "the game begins with the party of four: {}", game.status());
    // (The ready-made fighters leave their level's choices open: the level-up window asks for them.)
    settle(&mut game);
    assert!(until(&mut game, 400, |g| !g.fading()), "the fade ends");
    frames(&mut game, 10);
    let names: Vec<String> = game.world.companions.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, ["Brannoc", "Ilse", "Tam"], "in the order picked");
    // Each at the hero's level, its *Joined the party* once.
    let level = game.world.player_level();
    for c in &game.world.companions {
        assert_eq!(c.level, level, "{} at the hero's level", c.name);
    }
    assert_eq!(var(&game, "joined"), 3, "*Joined the party* fired for each");
    // All on the start map beside the hero, in the formation (two columns: nobody further than three tiles).
    let hero = hero_tile(&game);
    for name in ["Brannoc", "Ilse", "Tam"] {
        let t = member_tile(&game, name);
        assert!((t.0 - hero.0).abs() <= 3 && (t.1 - hero.1).abs() <= 3, "{name} at {t:?} beside the hero at {hero:?}: {}", field(&game, "formation"));
    }
    // Their placements are away while they are members (the annex's two, and Tam's in the hall).
    for (map, name) in [("annex", "Brannoc"), ("annex", "Ilse"), ("partyhall", "Tam")] {
        let c = game.world.companions.iter().find(|c| c.name == name).unwrap();
        assert_eq!(c.map, map, "{name} is placed on {map}");
        assert!(game.world.with_party(map, c.uid));
    }
    game.console_command(r#"set_var("tams", hp_of("Tam"))"#);
    frames(&mut game, 3);
    assert!(var(&game, "tams") > 0, "Tam is here, as a member");
    keep("builder-begun.png");
}

#[test]
fn an_own_member_is_made_saved_fights_waits_and_joins_again() {
    if !crate::common::start("party_builder::an_own_member_is_made_saved_fights_waits_and_joins_again", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_own");
    // (The creator off: the step is the new game's first page.)
    let mut project = party_project(&tmp, false, true);
    // The hooks of joining and leaving count every member's, also the one the player made (which has no events).
    std::fs::write(tmp.join("proj/scripts/party_test.rhai"), "fn on_join(m) { if m.own { set_var(\"own_joined\", get_var(\"own_joined\") + 1); } }\nfn on_leave(m) { if m.own { set_var(\"own_left\", get_var(\"own_left\") + 1); } }\n").unwrap();
    for (hook, function) in [("party_join", "on_join"), ("party_leave", "on_leave")] {
        project.config.hooks.push(rustpg_engine::hooks::HookDef { hook: hook.into(), function: function.into(), priority: 0, enabled: true });
    }
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    let c = creator(&game);
    assert!(c.starts_with("party 1/4 cards[Brannoc,Ilse,Tam] own[]") && c.contains(" create"), "without the creator the step comes first: {c}");

    // Create a member: the creator again, for a member (no name yet: it asks for one).
    builder(&mut game, "create", "");
    let c = creator(&game);
    assert!(c.contains(" who ") && c.ends_with(" for:member") && c.starts_with('|'), "the creator, for a member, unnamed: {c}");
    assert!(!c.contains(" store") || !c.contains("p6/"), "{c}");
    press(&mut game, "enter");
    assert!(creator(&game).contains("msg:Give the new member a name."), "a name first: {}", creator(&game));
    // A name of the cards' is taken.
    inject_text("Tam");
    frames(&mut game, 3);
    press(&mut game, "enter");
    assert!(creator(&game).contains("msg:Tam is taken"), "{}", creator(&game));
    for _ in 0..3 {
        press(&mut game, "backspace");
    }
    inject_text("Sela");
    frames(&mut game, 3);
    assert!(creator(&game).starts_with("Sela|"), "{}", creator(&game));
    let pages = creator(&game);
    assert!(pages.contains("p1/4 "), "who, class, background and scores, feats: no beliefs, no store: {pages}");
    through_the_creator(&mut game);
    let c = creator(&game);
    assert!(c.starts_with("party 2/4 cards[Brannoc,Ilse,Tam] own[Sela] sel:begin"), "Sela on the list: {c}");
    // Removed and made again (Esc on the creator's first page comes back without one).
    builder(&mut game, "remove", "Sela");
    assert!(creator(&game).starts_with("party 1/4 ") && creator(&game).contains("own[]"), "{}", creator(&game));
    builder(&mut game, "create", "");
    press(&mut game, "escape");
    assert!(creator(&game).starts_with("party 1/4 "), "cancelled: no member: {}", creator(&game));
    builder(&mut game, "create", "");
    inject_text("Sela");
    frames(&mut game, 3);
    through_the_creator(&mut game);
    assert!(creator(&game).starts_with("party 2/4 cards[Brannoc,Ilse,Tam] own[Sela]"), "{}", creator(&game));
    keep("builder-own.png");

    builder(&mut game, "begin", "");
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && !g.fading() && field(g, "party") == "2/4"), "the game begins with Sela: {}", game.status());
    frames(&mut game, 10);
    let sela = game.world.companions.iter().find(|c| c.name == "Sela").expect("Sela is a member").clone();
    assert_eq!(sela.map, rustpg_engine::state::OWN_MAP, "placed nowhere");
    assert_eq!(var(&game, "own_joined"), 1, "the hook party_join for her");
    // Her class's gear: the fighter's armor and weapon worn.
    let own = game.world.own_members.first().expect("her definition").def.clone();
    assert_eq!(own.class.as_ref().map(|c| c.class.as_str()), Some("fighter"));
    assert!(own.equipment.body.is_some() && own.equipment.weapon.is_some(), "the fighter's armor and weapon: {:?}", own.equipment);
    let def = game.project.db.character(&rustpg_engine::state::own_def_id(sela.uid)).expect("her definition is the game's").clone();
    assert_eq!(def.name, "Sela");

    // Saved and loaded: she is still a member, her definition with the game.
    game.save_game("own").expect("saved");
    game.load_game("own").expect("loaded");
    assert!(until(&mut game, 300, |g| field(g, "map") == "partyhall" && !g.fading()), "loaded: {}", game.status());
    assert!(companions(&game).contains("\"Sela:"), "Sela after loading: {}", companions(&game));
    assert!(game.project.db.character(&rustpg_engine::state::own_def_id(sela.uid)).is_some());

    // A fight in the annex: she fights on the party's side and the player plays her turn.
    game.console_command(r#"teleport("annex", "door")"#);
    assert!(until(&mut game, 400, |g| field(g, "map") == "annex" && !g.fading()), "{}", game.status());
    frames(&mut game, 10);
    assert!(companions(&game).contains("\"Sela:"), "she came along: {}", companions(&game));
    game.console_command(r#"place("Gob", 10, 8)"#);
    frames(&mut game, 3);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let status = game.status();
    assert!(status.contains("+Sela"), "Sela fights on the party's side: {status}");
    let mut hers = false;
    for _ in 0..8 {
        assert!(until(&mut game, 4000, |g| g.party_turn() && field(g, "react") == "-"), "a turn the player plays: {}", game.status());
        if field(&game, "combat").split(':').nth(1) == Some("Sela") {
            hers = true;
            assert_eq!(game.turn_command("end"), "ok");
            break;
        }
        game.turn_command("end");
    }
    assert!(hers, "her turn comes: {}", game.turn_command("log 12"));
    game.console_command("defeat_enemies()");
    assert!(until(&mut game, 1200, |g| field(g, "combat") == "off"), "the fight ends: {}", game.status());

    // Dismissed: she waits where she left (the annex), asked again by talking to her.
    game.console_command(r#"leave_party("Sela")"#);
    assert!(until(&mut game, 30, |g| field(g, "party") == "1/4"), "{}", game.status());
    frames(&mut game, 5);
    let w = field(&game, "waiting");
    assert!(w.starts_with("Sela@annex:"), "she waits where she left: {w}");
    assert_eq!(var(&game, "own_left"), 1, "the hook party_leave for her");
    let at = w.rsplit(':').next().unwrap();
    let (x, y): (i32, i32) = { let (a, b) = at.split_once(',').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) };
    game.console_command(&format!(r#"place("player", {}, {y}); face("player", "right")"#, x - 1));
    frames(&mut game, 10);
    press(&mut game, "e");
    assert!(until(&mut game, 120, |g| field(g, "dialog") == "true"), "she asks: {}", game.status());
    frames(&mut game, 120);
    press(&mut game, "e");
    assert!(until(&mut game, 60, |g| field(g, "party") == "2/4"), "she joins again: {}", game.status());
    assert_eq!(field(&game, "waiting"), "-", "she waits no more");
    assert_eq!(var(&game, "own_joined"), 2);

    // Sent to wait in the hall by wait_at (in the hook's place a script of her own could): there after a map change;
    // so is Brannoc, joined from the annex's placement by name on another map, then sent the same way.
    game.console_command(r#"leave_party("Sela"); wait_at("Sela", "partyhall", "start")"#);
    frames(&mut game, 10);
    assert_eq!(field(&game, "waiting"), "Sela@partyhall:start");
    game.console_command(r#"teleport("partyhall", "start")"#);
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && !g.fading()), "{}", game.status());
    frames(&mut game, 10);
    game.console_command(r#"join_party("Brannoc")"#);
    assert!(until(&mut game, 30, |g| companions(g).contains("\"Brannoc:")), "Brannoc comes from the annex: {}", companions(&game));
    game.console_command(r#"leave_party("Brannoc")"#);
    frames(&mut game, 5);
    game.console_command(r#"wait_at("Brannoc", "annex", "door")"#);
    frames(&mut game, 10);
    let w = field(&game, "waiting");
    assert!(w.contains("Sela@partyhall:start") && w.contains("Brannoc@annex:door"), "{w}");
    game.console_command(r#"set_var("sela_here", hp_of("Sela"))"#);
    frames(&mut game, 3);
    assert!(var(&game, "sela_here") > 0, "Sela stands in the hall: {}", game.status());
    game.console_command(r#"teleport("annex", "door")"#);
    assert!(until(&mut game, 400, |g| field(g, "map") == "annex" && !g.fading()), "{}", game.status());
    frames(&mut game, 10);
    game.console_command(r#"set_var("brannoc_here", hp_of("Brannoc")); set_var("sela_there", hp_of("Sela"))"#);
    frames(&mut game, 3);
    assert!(var(&game, "brannoc_here") > 0, "Brannoc waits in the annex: {}", game.status());
    assert_eq!(var(&game, "sela_there"), -1, "Sela isn't here: she waits in the hall");
    // From here, join_party asks the one waiting on another map.
    game.console_command(r#"join_party("Sela")"#);
    assert!(until(&mut game, 30, |g| companions(g).contains("\"Sela:")), "Sela comes: {}", companions(&game));
    assert_eq!(field(&game, "waiting"), "Brannoc@annex:door");
}

#[test]
fn the_step_off_own_members_off_alone_and_a_full_party() {
    if !crate::common::start("party_builder::the_step_off_own_members_off_alone_and_a_full_party", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_off");
    // The step switched off: New game starts the game at once (no creator, no page).
    let mut project = party_project(&tmp, false, true);
    project.config.party_building.enabled = false;
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    frames(&mut game, 60);
    press(&mut game, "e");
    frames(&mut game, 30);
    for _ in 0..5 {
        if field(&game, "map") == "partyhall" && field(&game, "menu") == "-" {
            break;
        }
        press(&mut game, "enter");
        frames(&mut game, 30);
    }
    assert!(creator(&game).is_empty() && field(&game, "menu") == "-", "no page: {}", game.status());
    assert_eq!(field(&game, "party"), "1/4");
    drop(game);

    // Members of the player's own off, the party's size 2: no button; one card picked, a second refused; dropped
    // again, *Begin* alone.
    let tmp2 = Scratch::new("party_builder_off2");
    let mut project = party_project(&tmp2, false, false);
    project.config.party_size = 2;
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    let c = creator(&game);
    assert!(c.starts_with("party 1/2 cards[Brannoc,Ilse,Tam] own[]") && !c.contains(" create"), "no Create a member: {c}");
    assert!(game.party_builder_pos("create", "").is_none());
    builder(&mut game, "pick", "Ilse");
    builder(&mut game, "pick", "Tam");
    let c = creator(&game);
    assert!(c.starts_with("party 2/2 cards[Brannoc,Ilse*,Tam]") && c.contains("msg:The party is full (2 of 2)."), "Tam refused: {c}");
    // Keys: the selected card dropped with Enter (the click left Tam selected: Left goes to Ilse).
    press(&mut game, "left");
    press(&mut game, "enter");
    assert!(creator(&game).starts_with("party 1/2 cards[Brannoc,Ilse,Tam]"), "Ilse dropped: {}", creator(&game));
    builder(&mut game, "begin", "");
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && !g.fading()), "alone: {}", game.status());
    frames(&mut game, 10);
    assert_eq!(field(&game, "party"), "1/2", "the hero alone");
    assert!(game.world.companions.is_empty());
}

#[test]
fn twelve_cards_scroll_in_a_four_by_three_window() {
    if !crate::common::start("party_builder::twelve_cards_scroll_in_a_four_by_three_window", 1024, 768, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_twelve");
    let mut project = party_project(&tmp, false, true);
    // Nine more ready-made characters, placed in a row in the hall.
    let path = tmp.join("proj").join("maps/partyhall.map");
    let mut hall = rustpg_engine::map::io::load(&path).unwrap();
    let guard = project.db.character("pc_tam").cloned().unwrap();
    for k in 1..=9u32 {
        let id = format!("pc_extra{k}");
        let mut d = guard.clone();
        (d.id, d.name, d.description) = (id.clone(), format!("Extra {k}"), "One more who wants to come along.".into());
        project.db.characters.push(d);
        project.config.party_building.ready_made.push(id.clone());
        person(&mut hall, &id, &format!("Extra {k}"), 2 + k * 2, 11);
    }
    rustpg_engine::map::io::save(&hall, &path).unwrap();
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    let c = creator(&game);
    assert!(c.starts_with("party 1/4 cards[Brannoc,Ilse,Tam,Extra_1,"), "twelve cards: {c}");
    assert_eq!(c.split("cards[").nth(1).unwrap().split(']').next().unwrap().split(',').count(), 12);
    // Eight shown: the ninth has no place on the page until it scrolls.
    assert!(game.party_builder_pos("pick", "8").is_some() && game.party_builder_pos("pick", "9").is_none(), "eight cards shown");
    let panel_fits = |g: &Game| ["begin", "back", "create"].iter().all(|w| g.party_builder_pos(w, "").is_some_and(|p| p.x > 0.0 && p.x < 1024.0 && p.y > 0.0 && p.y < 768.0));
    assert!(panel_fits(&game), "the buttons inside the 4:3 window");
    // Down four times from the first card: the ninth (two to a row), the page scrolled one row.
    for _ in 0..4 {
        press(&mut game, "down");
    }
    assert!(creator(&game).contains(" sel:card:Extra_6"), "the ninth selected: {}", creator(&game));
    assert!(game.party_builder_pos("pick", "9").is_some() && game.party_builder_pos("pick", "1").is_none(), "scrolled a row");
    press(&mut game, "enter");
    assert!(creator(&game).contains("Extra_6*"), "picked by Enter: {}", creator(&game));
    keep("builder-43.png");
    // The wheel scrolls back up.
    let centre = game.party_builder_pos("pick", "9").unwrap();
    inject_mouse(Some(MouseInject { pos: centre, wheel: 1.0, ..Default::default() }));
    frames(&mut game, 3);
    assert!(game.party_builder_pos("pick", "1").is_some(), "the wheel scrolls back: {}", creator(&game));
}
