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
//! - The example's ready-made casters (Fenwick, Corwin, Edda) bring the spells their definitions name (a wizard's known,
//!   a bard's prepared), one their class can't have skipped; Fenwick's spells in the fight's Cast window.
//! - A member of the player's own made on the hero's pages: a wizard with its spells, an alignment and a god, the store's
//!   purchases in its own bag, what the store left in the hero's purse, its background's feat; saved and loaded.
//! - The example's own party joins quietly at a new game's start (no toasts, no lines: its hook `party_join` sees
//!   `start`), and with its toast and its line when it joins later.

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
    game.world.story.vars.get(name).copied().unwrap_or(0)
}

/// The picture of the screen into `RUSTPG_PARTY_SHOT`, when it is set.
fn keep(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_PARTY_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        crate::common::picture().export_png(&Path::new(&dir).join(name).to_string_lossy());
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
    while !game.world.party.levelups.is_empty() {
        let who = game.world.party.levelups[0].who.clone();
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
    let names: Vec<String> = game.world.party.members.iter().map(|c| c.name.clone()).collect();
    assert_eq!(names, ["Brannoc", "Ilse", "Tam"], "in the order picked");
    // Each at the hero's level, its *Joined the party* once.
    let level = game.world.player_level();
    for c in &game.world.party.members {
        assert_eq!(c.sheet.level, level, "{} at the hero's level", c.name);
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
        let c = game.world.party.members.iter().find(|c| c.name == name).unwrap();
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
    assert!(pages.contains("p1/6 "), "the hero's pages: who, class, background and scores, feats, beliefs, store: {pages}");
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
    let sela = game.world.party.members.iter().find(|c| c.name == "Sela").expect("Sela is a member").clone();
    assert_eq!(sela.map, rustpg_engine::state::OWN_MAP, "placed nowhere");
    assert_eq!(var(&game, "own_joined"), 1, "the hook party_join for her");
    // Her class's gear: the fighter's armor and weapon worn.
    let own = game.world.party.own_members.first().expect("her definition").def.clone();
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
    assert!(game.world.party.members.is_empty());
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
    // Autoplay's `builder pick NAME` for a card scrolled out of view scrolls to it first, then clicks it as a player would.
    assert!(game.party_builder_pos("pick", "12").is_none(), "the last card out of view");
    assert!(game.party_builder_show("12"));
    builder(&mut game, "pick", "12");
    let c = creator(&game);
    assert!(c.split("cards[").nth(1).unwrap().split(']').next().unwrap().split(',').nth(11).unwrap().ends_with('*'), "the twelfth picked by a click: {c}");
    assert!(game.party_builder_pos("pick", "1").is_none(), "scrolled down to it: {c}");
}

/// A member's record by its name (the name it is placed under, in any case).
fn member(game: &Game, name: &str) -> rustpg_engine::state::Companion {
    game.world.party.members.iter().find(|c| c.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("{name} is no member: {}", companions(game))).clone()
}

fn sorted(v: &[String]) -> Vec<String> {
    let mut v = v.to_vec();
    v.sort();
    v
}

fn ids(v: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

#[test]
fn a_ready_made_casters_spells_come_from_its_definition() {
    if !crate::common::start("party_builder::a_ready_made_casters_spells_come_from_its_definition", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_spells");
    let mut project = party_project(&tmp, false, true);
    // The example's wizard, bard and cleric (placed in its taverns), its own definitions with their spells.
    project.config.party_building.ready_made = vec!["party_wizard".into(), "party_bard".into(), "party_cleric".into()];
    // Two more the wizard can't have: a cleric's spell (not on its list), a spell of level 3 (no slots of it at level 1).
    let wizard = project.db.characters.iter_mut().find(|c| c.id == "party_wizard").expect("the example's wizard");
    wizard.class.as_mut().unwrap().picks.get_mut("spells").expect("its spells").extend(["cure-wounds".to_string(), "fireball".to_string()]);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    for name in ["Fenwick", "Corwin", "Edda"] {
        builder(&mut game, "pick", name);
    }
    assert!(creator(&game).starts_with("party 4/4 "), "{}", creator(&game));
    builder(&mut game, "begin", "");
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && !g.fading() && field(g, "party") == "4/4"), "the three join: {}", game.status());
    // (Their definitions name their spells: no level-up window asks for any.)
    assert!(game.world.party.levelups.is_empty(), "nothing to choose: {:?}", game.world.party.levelups);
    frames(&mut game, 5);
    // The wizard knows its cantrips and its spellbook's six; the cleric's spell and the level 3 one are left out.
    let fenwick = member(&game, "fenwick");
    assert_eq!(sorted(&fenwick.sheet.spells.iter().cloned().collect::<Vec<_>>()), ids(&["fire-bolt", "light", "ray-of-frost", "magic-missile", "shield", "mage-armor", "sleep", "detect-magic", "burning-hands"]), "the wizard's spellbook");
    assert!(fenwick.sheet.prepared.is_empty(), "a wizard prepares from its spellbook itself: {:?}", fenwick.sheet.prepared);
    // The bard knows its cantrips and has its four spells prepared (a bard prepares four at level 1).
    let corwin = member(&game, "corwin");
    assert_eq!(sorted(&corwin.sheet.spells.iter().cloned().collect::<Vec<_>>()), ids(&["vicious-mockery", "dancing-lights"]));
    assert_eq!(sorted(&corwin.sheet.prepared), ids(&["healing-word", "cure-wounds", "thunderwave", "faerie-fire"]), "the bard's prepared spells");
    // The cleric's cantrips (its prepared spells left to it).
    let edda = member(&game, "edda");
    assert_eq!(sorted(&edda.sheet.spells.iter().cloned().collect::<Vec<_>>()), ids(&["sacred-flame", "guidance", "spare-the-dying"]));
    assert!(!game.status().contains("learned"), "nothing learned: they had them: {}", game.status());

    // In a fight in the annex, on Fenwick's turn, the Cast window lists them.
    game.console_command(r#"teleport("annex", "door")"#);
    assert!(until(&mut game, 400, |g| field(g, "map") == "annex" && !g.fading()), "{}", game.status());
    frames(&mut game, 10);
    game.console_command(r#"place("Gob", 12, 8)"#);
    frames(&mut game, 3);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    game.turn_command("fast on");
    let mut cast = String::new();
    for _ in 0..10 {
        assert!(until(&mut game, 4000, |g| g.party_turn() && field(g, "react") == "-"), "a turn the player plays: {}", game.status());
        if field(&game, "combat").split(':').nth(1).is_some_and(|w| w.eq_ignore_ascii_case("fenwick")) {
            assert_eq!(game.turn_command("action magic"), "ok", "the Cast window opens");
            frames(&mut game, 5);
            cast = game.turn_command("menu");
            keep("loose-spells.png");
            break;
        }
        game.turn_command("end");
    }
    for spell in ["Fire Bolt", "Ray of Frost", "Magic Missile", "Shield", "Sleep", "Burning Hands"] {
        assert!(cast.contains(spell), "{spell} in Fenwick's Cast window: {cast}");
    }
    assert!(!cast.contains("Fireball") && !cast.contains("Cure Wounds"), "what he can't have isn't there: {cast}");
}

/// The creator's page (`who`, `class`, … `store`) from its status field.
fn page(c: &str) -> String {
    c.split("|p").last().and_then(|rest| rest.split(' ').nth(1)).unwrap_or_default().to_string()
}

/// What follows `key` in the creator's field, up to the next space.
fn after<'a>(c: &'a str, key: &str) -> &'a str {
    c.split(key).nth(1).and_then(|r| r.split(' ').next()).unwrap_or_default()
}

#[test]
fn an_own_member_gets_the_heros_pages_beliefs_store_and_spells() {
    if !crate::common::start("party_builder::an_own_member_gets_the_heros_pages_beliefs_store_and_spells", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_own_full");
    let project = party_project(&tmp, false, true);
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    builder(&mut game, "create", "");
    inject_text("Ysolde");
    frames(&mut game, 3);
    // The creator's pages by keys: a wizard, its spells, an alignment and a god, one more of the store's first item.
    let (mut align, mut god, mut cart, mut left, mut chosen, mut bg, mut feat) = (String::new(), String::new(), String::new(), 0u32, String::new(), String::new(), String::new());
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..40 {
        let c = creator(&game);
        if c.starts_with("party ") {
            break;
        }
        let p = page(&c);
        if !seen.contains(&p) {
            seen.push(p.clone());
        }
        match p.as_str() {
            "class" => {
                for _ in 0..20 {
                    if creator(&game).contains(" class:wizard(") {
                        break;
                    }
                    press(&mut game, "right");
                }
                assert!(creator(&game).contains(" class:wizard("), "a wizard: {}", creator(&game));
                press(&mut game, "enter");
            }
            "spells" => {
                // Each row picked from the top (those past what a wizard knows are refused), then *Next*.
                for _ in 0..200 {
                    press(&mut game, "enter");
                    if page(&creator(&game)) != "spells" {
                        break;
                    }
                    press(&mut game, "down");
                }
            }
            "beliefs" => {
                // (The Alignment row, then the God row, then *Next*.)
                press(&mut game, "right");
                press(&mut game, "down");
                press(&mut game, "right");
                let c = creator(&game);
                (align, god) = (after(&c, " align:").to_string(), after(&c, " god:").to_string());
                keep("loose-own-alignment.png");
                press(&mut game, "down");
                press(&mut game, "enter");
            }
            "store" => {
                press(&mut game, "right");
                let c = creator(&game);
                cart = c.split(" cart[").nth(1).and_then(|r| r.split(']').next()).unwrap_or_default().to_string();
                left = after(&c, " gold:").split('/').next().unwrap_or_default().parse().unwrap_or(0);
                (chosen, bg) = (c.split(" spells[").nth(1).and_then(|r| r.split(']').next()).unwrap_or_default().to_string(), after(&c, " bg:").to_string());
                feat = c.split(" feats[").nth(1).and_then(|r| r.split('(').next()).unwrap_or_default().to_string();
                keep("loose-own-store.png");
                press(&mut game, "up");
                press(&mut game, "up");
                press(&mut game, "enter");
            }
            _ => press(&mut game, "enter"),
        }
        frames(&mut game, 3);
    }
    assert_eq!(seen, ["who", "class", "background", "feats", "spells", "beliefs", "store"], "the hero's pages, a wizard's spells among them");
    assert!(creator(&game).starts_with("party 2/4 ") && creator(&game).contains("own[Ysolde]"), "{}", creator(&game));
    assert!(!align.is_empty() && align != "-" && !god.is_empty() && god != "-", "an alignment and a god chosen: {align} {god}");
    assert_eq!(chosen.split(',').filter(|s| !s.is_empty()).count(), 9, "three cantrips and six spells: {chosen}");
    assert!(!cart.is_empty() && !bg.is_empty() && bg != "-" && !feat.is_empty(), "a cart, a background, its feat: {cart} {bg} {feat}");
    builder(&mut game, "begin", "");
    assert!(until(&mut game, 400, |g| field(g, "map") == "partyhall" && !g.fading() && field(g, "party") == "2/4"), "Ysolde joins: {}", game.status());
    frames(&mut game, 5);
    keep("loose-own-joined.png");
    // Kept: the background, the god (`own=`), the alignment on its stat block.
    let own = game.world.party.own_members[0].clone();
    let short = own.def.stats.as_ref().map(|b| b.alignment).expect("a stat block");
    assert_eq!(short.id().replace(' ', "-"), align, "the alignment chosen");
    assert_eq!((own.background.as_str(), own.god.as_str()), (bg.trim_end_matches("(gold)"), god.as_str()));
    assert_eq!(field(&game, "own"), format!("Ysolde[bg={};al={};god={god}]", own.background, short.short()));
    // The store's purchases in her own bag (worn or carried), what it left in the hero's purse.
    let mut has: std::collections::BTreeMap<String, u32> = Default::default();
    for s in own.def.inventory.iter().chain(own.def.equipment.body.iter()).chain(own.def.equipment.weapon.iter()).chain(own.def.equipment.offhand.iter()) {
        *has.entry(s.item.clone()).or_default() += s.count;
    }
    for entry in cart.split(' ').filter(|e| !e.is_empty()) {
        let (item, n) = entry.rsplit_once(':').unwrap();
        assert!(has.get(item).copied().unwrap_or(0) >= n.parse::<u32>().unwrap(), "{entry} of the store in her bag: {has:?}");
    }
    assert!(game.world.party.money >= left, "what her store left ({left} cp) in the hero's purse: {}", game.world.party.money);
    // Her spells: what she picked, known (a wizard's cantrips and spellbook).
    let ysolde = member(&game, "Ysolde");
    assert_eq!(sorted(&ysolde.sheet.spells.iter().cloned().collect::<Vec<_>>()), sorted(&chosen.split(',').map(str::to_string).collect::<Vec<_>>()), "her spells");
    // Her background's feat among hers (`feats=` lists the party's).
    assert!(field(&game, "feats").contains(&format!("Ysolde={feat}")) || game.status().contains(&format!("Ysolde={feat}")), "her feat {feat}: {}", field(&game, "feats"));
    // Saved and loaded: all of it stays.
    game.save_game("ysolde").expect("saved");
    game.load_game("ysolde").expect("loaded");
    assert!(until(&mut game, 300, |g| field(g, "map") == "partyhall" && !g.fading()), "loaded: {}", game.status());
    assert_eq!(game.world.party.own_members[0], own, "her record after loading");
    assert_eq!(sorted(&member(&game, "Ysolde").sheet.spells.iter().cloned().collect::<Vec<_>>()), sorted(&ysolde.sheet.spells.iter().cloned().collect::<Vec<_>>()));
}

#[test]
fn the_picked_members_join_quietly_at_a_new_games_start() {
    if !crate::common::start("party_builder::the_picked_members_join_quietly_at_a_new_games_start", 1280, 720, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("party_builder_quiet");
    let root = tmp.join("proj");
    example_copy(&root);
    // The example as it is (its twelve, its hooks), without the creator: *Your party* first.
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    let start = project.config.start_map.clone();
    let mut game = Game::new(project, StartOptions { title: true, dev: true, ..Default::default() }).expect("the game starts");
    new_game(&mut game);
    assert!(creator(&game).starts_with("party 1/"), "{}", creator(&game));
    builder(&mut game, "pick", "Corwin");
    builder(&mut game, "pick", "Edda");
    builder(&mut game, "begin", "");
    assert!(until(&mut game, 600, |g| field(g, "map") == start && !g.fading() && field(g, "party").starts_with("3/")), "the two join: {}", game.status());
    frames(&mut game, 3);
    keep("loose-begin-quiet.png");
    let said = |g: &Game, text: &str| g.world.story.dialog_log.iter().any(|l| l.text.contains(text));
    // No toasts of joining or learning, no line said; the hook ran for both (and saw `start`).
    let status = game.status();
    assert!(!status.contains("joins you") && !status.contains("learned"), "quiet: {status}");
    assert!(status.contains("party_join:2"), "the hook party_join for both: {status}");
    // (The example's intro plays at a new game: its lines and the welcome after it.)
    for _ in 0..400 {
        if field(&game, "cutscene") == "-" && field(&game, "dialog") == "false" && field(&game, "busy") == "false" {
            break;
        }
        press(&mut game, "e");
        frames(&mut game, 10);
    }
    assert!(field(&game, "cutscene") == "-" && field(&game, "dialog") == "false", "the intro is over: {}", game.status());
    frames(&mut game, 60);
    assert!(!said(&game, "Mind the verses") && !said(&game, "Brookwen guide us"), "no join line: {:?}", game.world.story.dialog_log);
    assert_eq!(member(&game, "corwin").sheet.prepared.len(), 4, "Corwin's spells, quietly");

    // Later in play a join shows everything: Corwin sent away (his lines), asked back from afar (by the name he is
    // placed under).
    game.console_command(r#"leave_party("corwin")"#);
    for _ in 0..30 {
        if !until(&mut game, 90, |g| field(g, "dialog") == "true") {
            break;
        }
        frames(&mut game, 80);
        press(&mut game, "e");
        frames(&mut game, 5);
        press(&mut game, "e");
    }
    assert!(field(&game, "party").starts_with("2/"), "{}", game.status());
    game.console_command(r#"join_party("corwin")"#);
    assert!(until(&mut game, 30, |g| g.status().contains("Corwin joins you.")), "the toast: {}", game.status());
    assert!(until(&mut game, 120, |g| field(g, "dialog") == "true"), "his line: {}", game.status());
    frames(&mut game, 80);
    press(&mut game, "e");
    frames(&mut game, 5);
    press(&mut game, "e");
    frames(&mut game, 5);
    assert!(said(&game, "Mind the verses"), "Corwin's join line: {:?}", game.world.story.dialog_log);
}
