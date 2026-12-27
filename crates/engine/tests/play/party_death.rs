//! Death in the party (0.44, `runtime/dead_members.rs`): a member who failed three death saves is dead: no member any
//! more (`party=`), in the dead list (`dead=`, `is_dead`, `dead_members`), its body a corpse holding its things and the
//! body itself; Revivify within a minute of play brings it back and refuses after it; the body looted, taken from the
//! loot window into the hero's bag (the hero's load rises by the body's weight), handed to another member (its load
//! rises), carried over to another map (saved and loaded on the way) and laid down there, Raise Dead on it (its
//! diamonds used up) brings the member back into the party; a body that decayed: Raise Dead refuses, `revive()` by
//! script brings it back.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{screen_height, vec2, KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Arrival, Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};

/// The test rooms: the hero (a cleric of level 9 with Revivify and Raise Dead, STR 16: 240 lb) at 3,6 of `deathroom`,
/// Kit and Lin (the definition `guard_f` without a class: STR 10, Medium, a 150 lb body, nothing carried) joined; the
/// empty `farroom` beside it. The clock stands still unless the test moves it.
fn room(tmp: &Scratch) -> Game {
    room_with(tmp, false)
}

/// [`room`], with `foe`: a goblin at 9,6 (300 hit points, harmless: every score 1).
fn room_with(tmp: &Scratch, foe: bool) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("deathroom", 20, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 12.0 * 32.0), grass);
    for (name, x, y) in [("kit", 4, 7), ("lin", 4, 5)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    if foe {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "goblin", 9.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
        e.name = "Gob".into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/deathroom.map")).unwrap();
    let mut far = Map::new("farroom", 14, 10);
    far.ground.paint_rect((0.0, 0.0), (14.0 * 32.0, 10.0 * 32.0), grass);
    rustpg_engine::map::io::save(&far, &root.join("maps/farroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"deathroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = None;
        c.triggers.clear();
        c.equipment = Default::default();
        c.inventory.clear();
        let mut b = c.stats.clone().unwrap_or_else(rustpg_engine::srd::commoner);
        b.abilities = Abilities([10, 10, 10, 10, 10, 10]);
        b.size = rustpg_engine::srd::Size::Medium;
        b.hp = 12;
        c.stats = Some(b);
    }
    for c in project.db.characters.iter_mut().filter(|c| c.id == "goblin") {
        let s = c.stats.get_or_insert_with(rustpg_engine::srd::StatBlock::default);
        (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
        c.hostile = true;
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "deathroom" && !g.fading()), "the test room: {}", game.status());
    hero_ready(&mut game);
    game.world.hero.slots_spent = [0; 9];
    game.world.hero.spells = ["revivify", "raise-dead"].iter().map(|s| s.to_string()).collect();
    game.world.hero.prepared = ["revivify", "raise-dead"].iter().map(|s| s.to_string()).collect();
    game.console_command(r#"give_item("diamond", 20); give_item("component-pouch", 1)"#);
    for name in ["kit", "lin"] {
        game.console_command(&format!(r#"join_party("{name}")"#));
        assert!(until(&mut game, 30, |g| g.world.party.members.iter().any(|c| c.name == name)), "{name} joins: {}", game.status());
    }
    frames(&mut game, 4);
    game
}

/// The hero as the test wants them (again after loading): a cleric of level 9, STR 16, hit points to spare.
fn hero_ready(game: &mut Game) {
    game.world.hero.class = Some(HeroClass { class: "cleric".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 9;
    game.world.person.abilities = Abilities([16, 12, 14, 12, 18, 12]);
    game.world.person.ability_base = None;
    game.world.person.own.max_hp = 500;
    game.world.hero.hp = Some(500);
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.story.vars.get(name).copied().unwrap_or(-99)
}

/// The pounds of a `load=` value (`150/240`, `200/150:dragging`).
fn pounds(load: &str) -> i64 {
    load.split('/').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("a load: {load}"))
}

/// A member's part of `loads=`.
fn load_of(game: &Game, name: &str) -> String {
    let all = field(game, "loads");
    all.split(',').find_map(|p| p.strip_prefix(&format!("{name}:"))).unwrap_or_else(|| panic!("no {name} in loads={all}")).to_string()
}

/// A member's HP from `companions=` (`"kit:12/12@4,7"`), None when it isn't one.
fn hp(game: &Game, name: &str) -> Option<i32> {
    let all = game.status();
    let list = all.split(" companions=").nth(1)?.split(" party=").next()?;
    let part = list.split(&format!("\"{name}:")).nth(1)?;
    part.split('/').next()?.parse().ok()
}

fn diamonds(game: &Game) -> u32 {
    game.world.hero.inventory.count("diamond")
}

fn click(game: &mut Game, pos: Vec2, b: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// Kit at 0 HP outside a fight (no fight: nobody hostile is there), then hurt three times while down: three failed death saves.
fn kill_by_saves(game: &mut Game) {
    let now = hp(game, "kit").unwrap_or_else(|| panic!("Kit is a member: {}", game.status()));
    game.console_command(&format!(r#"heal_character("kit", -{now})"#));
    assert!(until(game, 60, |g| field(g, "death_saves").contains("kit:")), "Kit is down and rolls death saves: {}", game.status());
    for _ in 0..3 {
        if !game.world.party.members.iter().any(|c| c.name == "kit") {
            break;
        }
        game.console_command(r#"heal_character("kit", -1)"#);
        frames(game, 3);
    }
    assert!(until(game, 60, |g| g.world.party.dead.iter().any(|d| d.member.name == "kit") && field(g, "combat") == "off"), "Kit died, and no fight: {}", game.status());
}

/// Opens the loot window of Kit's corpse by a right-click on it. (It lies where Kit fell, anywhere on its tile.)
fn open_corpse(game: &mut Game) {
    let (x, y) = game.world.maps.corpses.values().flatten().find(|c| c.name == "kit").map(|c| (c.x, c.y)).expect("Kit's corpse");
    let at = game.tile_to_screen(x / 32.0 - 0.5, y / 32.0 - 0.5) - vec2(0.0, 6.0);
    click(game, at, MouseButton::Right);
    assert!(until(game, 200, |g| field(g, "corpses").contains(":open")), "the loot window opens: {}", game.status());
}

/// The tile of Kit's body from `dead=` (`kit:lying@4,7`).
fn body_tile(game: &Game) -> (i32, i32) {
    let dead = field(game, "dead");
    let at = dead.strip_prefix("kit:lying@").unwrap_or_else(|| panic!("Kit's body lies here: {dead}"));
    let (x, y) = at.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

#[test]
fn a_dead_member_is_carried_and_brought_back() {
    if !crate::common::start("party_death::a_dead_member_is_carried_and_brought_back", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_death");
    let mut game = room(&tmp);
    assert_eq!((field(&game, "party"), field(&game, "dead")), ("3/4".to_string(), "-".to_string()), "{}", game.status());
    game.console_command(r#"give_item_to("kit", "potion", 1)"#);
    frames(&mut game, 3);

    // Three failed death saves: dead, no member, its body where it fell holding the potion and the body itself.
    kill_by_saves(&mut game);
    assert_eq!(field(&game, "party"), "2/4", "a dead member doesn't count: {}", game.status());
    assert!(hp(&game, "kit").is_none(), "no companion any more: {}", game.status());
    let (bx, by) = body_tile(&game);
    assert!(field(&game, "corpses").contains("kit#") && field(&game, "corpses").contains(&format!("@{bx},{by}:2:")), "the corpse holds the potion and the body: {}", field(&game, "corpses"));
    game.console_command(r#"set_var("dead", if is_dead("kit") { 1 } else { 0 }); set_var("n", dead_members().len()); set_var("body", if has_body("kit") { 1 } else { 0 }); set_var("alive", if is_dead("lin") { 1 } else { 0 })"#);
    frames(&mut game, 2);
    assert_eq!((var(&game, "dead"), var(&game, "n"), var(&game, "body"), var(&game, "alive")), (1, 1, 1, 0), "the scripts see it");
    // (A dead member can't lead.)
    game.console_command(r#"set_leader("kit")"#);
    frames(&mut game, 2);
    assert_eq!(field(&game, "leader"), "player");

    // Revivify within the minute of play: back with 1 hit point and its things, three diamonds used up.
    let before = diamonds(&game);
    assert_eq!(game.cast_out_of_fight("revivify", None, false), Ok(()));
    frames(&mut game, 3);
    assert_eq!((hp(&game, "kit"), field(&game, "party"), field(&game, "dead")), (Some(1), "3/4".to_string(), "-".to_string()), "Kit is back: {}", game.status());
    assert_eq!(diamonds(&game), before - 3, "Revivify's diamonds");
    assert_eq!(field(&game, "corpses"), "-", "no body left");
    game.console_command(r#"set_var("potions", item_count("potion", "kit"))"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "potions"), 1, "the potion is Kit's again");

    // Dead again; a minute of play later Revivify refuses (the clock stands still: the minute is play's own).
    kill_by_saves(&mut game);
    let clock = game.world.clock.play_clock;
    frames(&mut game, 1240);
    assert!(game.world.clock.play_clock - clock >= 61.0, "a minute of play passed: {}", game.world.clock.play_clock - clock);
    assert_eq!(game.cast_out_of_fight("revivify", None, false), Ok(()));
    frames(&mut game, 2);
    assert!(game.status().contains("dead too long for this spell"), "Revivify refuses: {}", game.status());
    assert!(field(&game, "dead").starts_with("kit:lying@"), "still dead: {}", game.status());

    // Looted: the potion taken; then the body itself, into the hero's bag: the hero carries 150 lb more.
    let hero_before = pounds(&field(&game, "load"));
    // (Lin, who may stand right before the body, out of the pointer's way.)
    game.console_command(r#"place("lin", 6, 4)"#);
    frames(&mut game, 1);
    open_corpse(&mut game);
    let slot = game.slot_screen_pos("chest", 0).expect("the corpse's first slot");
    click(&mut game, slot, MouseButton::Left);
    assert!(field(&game, "corpses").contains(":1:"), "the potion taken, the body left: {}", field(&game, "corpses"));
    let slot = game.slot_screen_pos("chest", 1).expect("the body's slot");
    click(&mut game, slot, MouseButton::Left);
    frames(&mut game, 3);
    assert_eq!(field(&game, "corpses"), "-", "the body was taken: the corpse is gone");
    assert_eq!(field(&game, "dead"), "kit:carried>player");
    let body = game.world.hero.inventory.slots.iter().flatten().find(|s| s.item.starts_with("body:")).expect("the body in the hero's bag").item.clone();
    // (Named as players read the member, not by its script name `kit`, with the engine's own icon.)
    let def = game.project.db.item(&body).expect("the body's item");
    assert_eq!((def.name.as_str(), def.icon.as_str()), ("Kit's body", rustpg_engine::icons::BODY_ICON), "the body's item");
    assert!(game.status().contains("Took Kit's body"), "the toast names it: {}", field(&game, "toasts"));
    assert_eq!(pounds(&field(&game, "load")) - hero_before, 150, "the body weighs 150 lb: {}", field(&game, "load"));

    // Handed to Lin in his window: his load rises by it, the hero's falls back.
    let lin_before = pounds(&load_of(&game, "lin"));
    game.console_command(r#"open_companion("lin")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("lin")), "Lin's window: {}", game.status());
    let k = game.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item.starts_with("body:"))).unwrap();
    let slot = game.slot_screen_pos("player", k).expect("the body in the hero's panel");
    click(&mut game, slot, MouseButton::Left);
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 3);
    assert_eq!(field(&game, "dead"), "kit:carried>lin", "{}", game.status());
    assert_eq!(pounds(&load_of(&game, "lin")) - lin_before, 150, "Lin carries the body: {}", field(&game, "loads"));
    assert_eq!(pounds(&field(&game, "load")), hero_before, "the hero no longer");
    game.console_command(r#"set_var("body", if has_body("kit") { 1 } else { 0 })"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "body"), 1, "the party carries it");

    // Saved and loaded with the body carried and the dead list: as it was.
    game.save_game("carrying").expect("saved");
    game.finish_writes();
    game.load_game("carrying").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "deathroom" && !g.fading()), "loaded: {}", game.status());
    frames(&mut game, 4);
    hero_ready(&mut game);
    frames(&mut game, 2);
    assert_eq!((field(&game, "dead"), field(&game, "party")), ("kit:carried>lin".to_string(), "2/4".to_string()), "after loading: {}", game.status());
    assert_eq!(pounds(&load_of(&game, "lin")) - lin_before, 150, "Lin still carries it: {}", field(&game, "loads"));

    // Over to the other map; the body taken back from Lin and laid down there from the hero's bag.
    game.transition("farroom", Arrival::Pos(vec2(5.0 * 32.0 + 16.0, 5.0 * 32.0 + 16.0)));
    assert!(until(&mut game, 300, |g| field(g, "map") == "farroom" && !g.fading()), "the other map: {}", game.status());
    frames(&mut game, 10);
    assert_eq!(field(&game, "dead"), "kit:carried>lin", "the body came along: {}", game.status());
    game.console_command(r#"open_companion("lin")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("lin")), "Lin's window: {}", game.status());
    let slot = game.slot_screen_pos("bag", 0).expect("Lin's first bag slot");
    click(&mut game, slot, MouseButton::Right);
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 3);
    assert_eq!(field(&game, "dead"), "kit:carried>player", "{}", game.status());
    inject(&[KeyCode::I], &[KeyCode::I]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 3);
    let k = game.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item.starts_with("body:"))).unwrap();
    let from = game.slot_screen_pos("player", k).expect("the body's slot in the hero's bag");
    let to = vec2(8.0, screen_height() / 2.0);
    let l = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos: from, pressed: vec![l], down: vec![l], ..Default::default() }));
    frames(&mut game, 1);
    for s in 1..=8 {
        inject_mouse(Some(MouseInject { pos: from.lerp(to, s as f32 / 8.0), down: vec![l], ..Default::default() }));
        frames(&mut game, 1);
    }
    inject_mouse(Some(MouseInject { pos: to, released: vec![l], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    frames(&mut game, 3);
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 3);
    assert!(field(&game, "dead").starts_with("kit:lying@"), "laid down on this map: {}", game.status());
    assert!(field(&game, "corpses").contains("kit#"), "the body lies here: {}", field(&game, "corpses"));

    // Raise Dead on it: five diamonds used up, Kit in the party again with 1 hit point.
    let before = diamonds(&game);
    assert_eq!(game.cast_out_of_fight("raise-dead", None, false), Ok(()));
    frames(&mut game, 3);
    assert_eq!((hp(&game, "kit"), field(&game, "party"), field(&game, "dead")), (Some(1), "3/4".to_string(), "-".to_string()), "Kit is back: {}", game.status());
    assert_eq!(diamonds(&game), before - 5, "Raise Dead's diamonds");

    // Dead at once (massive damage); the body decays: Raise Dead refuses, a script's revive() brings Kit back.
    game.console_command(r#"heal_character("kit", -500)"#);
    assert!(until(&mut game, 30, |g| g.world.party.dead.iter().any(|d| d.member.name == "kit")), "massive damage kills: {}", game.status());
    game.advance_time(2.0);
    frames(&mut game, 3);
    assert_eq!(field(&game, "dead"), "kit:gone", "the body decayed: {}", game.status());
    game.console_command(r#"set_var("body", if has_body("kit") { 1 } else { 0 })"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "body"), 0);
    // (A fresh 5th-level slot: a cleric of level 9 has one.)
    game.world.hero.slots_spent = [0; 9];
    assert_eq!(game.cast_out_of_fight("raise-dead", None, false), Ok(()));
    frames(&mut game, 2);
    assert!(game.status().contains("No one fallen within reach"), "Raise Dead needs the body: {}", game.status());
    assert_eq!(field(&game, "dead"), "kit:gone");
    game.console_command(r#"set_var("asked", if revive("kit", 0) { 1 } else { 0 }); set_var("nobody", if revive("nobody") { 1 } else { 0 })"#);
    frames(&mut game, 3);
    assert_eq!((var(&game, "asked"), var(&game, "nobody")), (1, 0));
    assert_eq!((field(&game, "party"), field(&game, "dead")), ("3/4".to_string(), "-".to_string()), "revived by script: {}", game.status());
    let back = hp(&game, "kit").expect("Kit is a member again");
    assert!(back > 1, "with all its hit points: {back}");
}

/// The answers of the open choice (`dialog_options=[…]`).
fn dialog_options(game: &Game) -> Vec<String> {
    let s = game.status();
    let Some(at) = s.find(" dialog_options=[") else { return Vec::new() };
    let list = &s[at + 17..s[at..].find(']').map_or(s.len(), |e| at + e)];
    list.split("\", \"").map(|o| o.trim_matches('"').to_string()).filter(|o| !o.is_empty()).collect()
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

#[test]
fn true_resurrection_needs_no_body() {
    if !crate::common::start("party_death::true_resurrection_needs_no_body", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_death_true");
    let mut game = room(&tmp);
    game.world.hero.level = 17;
    game.world.hero.spells = ["true-resurrection", "raise-dead"].iter().map(|s| s.to_string()).collect();
    game.world.hero.prepared = ["true-resurrection", "raise-dead"].iter().map(|s| s.to_string()).collect();
    game.console_command(r#"give_item("flawless-diamond", 1)"#);
    frames(&mut game, 2);
    // Both dead at once (massive damage), their bodies gone with the hero's leaving the map and coming back.
    game.console_command(r#"heal_character("kit", -500); heal_character("lin", -500)"#);
    assert!(until(&mut game, 30, |g| g.world.party.dead.len() == 2), "both dead: {}", game.status());
    assert_eq!(field(&game, "party"), "1/4");
    game.transition("farroom", Arrival::Pos(vec2(5.0 * 32.0 + 16.0, 5.0 * 32.0 + 16.0)));
    assert!(until(&mut game, 300, |g| field(g, "map") == "farroom" && !g.fading()), "the other map: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(field(&game, "dead"), "kit:gone,lin:gone", "the bodies decayed as the map was left: {}", game.status());
    // Raise Dead needs a body; True Resurrection asks whom, and the one chosen stands beside the hero, whole.
    assert_eq!(game.cast_out_of_fight("raise-dead", None, false), Ok(()));
    frames(&mut game, 2);
    assert!(game.status().contains("No one fallen within reach"), "{}", game.status());
    assert_eq!(game.cast_out_of_fight("true-resurrection", None, false), Ok(()));
    assert!(until(&mut game, 120, |g| dialog_options(g).len() == 2), "whom: {}", game.status());
    assert_eq!(dialog_options(&game), vec!["Kit".to_string(), "Lin".to_string()], "the names players read");
    frames(&mut game, 120);
    press(&mut game, KeyCode::Down);
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 120, |g| g.world.party.members.iter().any(|c| c.name == "lin")), "Lin is back: {}", game.status());
    assert_eq!((field(&game, "party"), field(&game, "dead")), ("2/4".to_string(), "kit:gone".to_string()), "{}", game.status());
    assert_eq!(game.world.hero.inventory.count("flawless-diamond"), 0, "the diamond used up");
    let lin = hp(&game, "lin").expect("Lin is a member");
    assert_eq!(lin, 12, "with all its hit points");
}

#[test]
fn revivify_in_a_fight_at_the_square_of_the_body() {
    if !crate::common::start("party_death::revivify_in_a_fight_at_the_square_of_the_body", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_death_fight");
    let mut game = room_with(&tmp, true);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    // Kit killed in the fight (massive damage): out of the order, its body where it fell.
    game.console_command(r#"heal_character("kit", -500)"#);
    assert!(until(&mut game, 60, |g| g.world.party.dead.len() == 1), "Kit died: {}", game.status());
    let (bx, by) = body_tile(&game);
    // The hero's turn (the others' turns passed by the AI): Revivify at the square of the body, next to the hero.
    game.turn_command("ai lin on");
    game.turn_command("ai Gob on");
    assert!(until(&mut game, 1200, |g| field(g, "combat").split(':').nth(1) == Some("player")), "the hero's turn: {}", field(&game, "combat"));
    let rounds = game.world.clock.play_clock;
    assert_eq!(game.turn_command(&format!("cast revivify {bx} {by}")), "ok", "{}", game.status());
    frames(&mut game, 5);
    assert!(game.world.clock.play_clock - rounds < 60.0);
    assert_eq!((hp(&game, "kit"), field(&game, "party"), field(&game, "dead")), (Some(1), "3/4".to_string(), "-".to_string()), "Kit is back: {}", game.status());
    let status = game.status();
    assert!(status.contains("+kit:1/"), "back in the fight's order: {status}");
}

/// Passes turns in the fight until the hero's comes `times` times (the hero ends each, the others' are the AI's).
fn hero_turns(game: &mut Game, times: usize) {
    for k in 0..times {
        let hero = |g: &Game| g.heros_turn();
        assert!(until(game, 1200, hero), "the hero's turn {k}: {}", game.status());
        assert_eq!(game.turn_command("end"), "ok", "{}", game.status());
        frames(game, 2);
    }
}

/// A member sent away (`leave_party`) and another killed: the turns go on without either, whether the first left
/// before the fight or during it.
#[test]
fn a_fight_goes_on_after_one_left_and_one_died() {
    if !crate::common::start("party_death::a_fight_goes_on_after_one_left_and_one_died", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_death_left");
    for during in [false, true] {
        let mut game = room_with(&tmp, true);
        let leave = r#"leave_party("lin")"#;
        if !during {
            game.console_command(leave);
        }
        game.console_command("start_combat()");
        assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
        for name in ["kit", "Gob"] {
            game.turn_command(&format!("ai {name} on"));
        }
        if during {
            game.console_command(leave);
        }
        frames(&mut game, 2);
        assert_eq!(field(&game, "party"), "2/4", "Lin left (in the fight: {during}): {}", game.status());
        game.console_command(r#"heal_character("kit", -500)"#);
        assert!(until(&mut game, 60, |g| g.world.party.dead.len() == 1), "Kit died: {}", game.status());
        hero_turns(&mut game, 3);
    }
}
