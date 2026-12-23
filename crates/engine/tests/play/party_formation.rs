//! The party walks in a formation (0.44, `runtime/formation.rs`). In a test room with the hero and three members (Kit,
//! Pip and Tess, the example's `guard_f`): in each predefined formation the hero walks eight tiles east and every member
//! ends on its slot's tile; walking south turns the formation; through a one-tile door and along a one-tile corridor of
//! eight tiles everyone files in, arrives on the far side and spreads again, and back the same way; an own formation
//! set by script is walked; the chosen and own formations are saved; a fight started mid-walk starts where everyone
//! stands; Kit leads: the keys and clicks move Kit, the hero walks in its slot, a portal takes the whole party along.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::{CollisionOverride, Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};

/// The wall's column (a one-tile door at `DOOR_Y`), the corridor behind it (one tile wide, from the wall to `CORRIDOR_END`).
const WALL_X: u32 = 18;
const DOOR_Y: u32 = 10;
const CORRIDOR_END: u32 = 25;

fn zone(m: &mut Map, name: &str, x: u32, y: u32, kind: ZoneKind) {
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: name.into(), x, y, w: 1, h: 1, kind, triggers: vec![], loot: None, shape: ZoneShape::default() });
}

/// The test room `formroom` (34 x 20 tiles of grass): open ground west of a wall at x 18 whose one door (18,10) opens on
/// a corridor one tile wide to x 25, open ground again beyond; the hero at 4,10, Kit at 4,12, Pip at 6,12, Tess at 6,8;
/// a portal at 2,18 to the spawn `in` of `formroom2`; with `goblin` a goblin that can't hurt anyone much at 14,3.
fn room(tmp: &Scratch, goblin: bool) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(3);
    let mut m = Map::new("formroom", 34, 20);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (34.0 * 32.0, 20.0 * 32.0), grass);
    for y in 0..20 {
        if y != DOOR_Y {
            m.set_collision(WALL_X, y, CollisionOverride::Solid);
        }
    }
    for x in WALL_X + 1..=CORRIDOR_END {
        m.set_collision(x, DOOR_Y - 1, CollisionOverride::Solid);
        m.set_collision(x, DOOR_Y + 1, CollisionOverride::Solid);
    }
    let mut people = vec![("guard_f", "kit", (4, 12)), ("guard_f", "pip", (6, 12)), ("guard_f", "tess", (6, 8))];
    if goblin {
        people.push(("goblin", "Gob", (14, 3)));
    }
    for (def, name, (x, y)) in people {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    zone(&mut m, "out", 2, 18, ZoneKind::Portal { target_map: "formroom2".into(), target_spawn: "in".into(), by_door: false });
    rustpg_engine::map::io::save(&m, &root.join("maps/formroom.map")).unwrap();
    let mut next = Map::new("formroom2", 16, 14);
    let grass = next.material_value("grass").unwrap();
    next.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 14.0 * 32.0), grass);
    zone(&mut next, "in", 8, 7, ZoneKind::Spawn);
    rustpg_engine::map::io::save(&next, &root.join("maps/formroom2.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (4.0 * 32.0 + 16.0, 10.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"formroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    for c in project.db.characters.iter_mut() {
        if c.id == "guard_f" {
            c.triggers.clear();
        } else if c.id == "goblin" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 300);
        }
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "formroom" && !g.fading()), "the test room: {}", game.status());
    game.console_command(r#"join_party("kit"); join_party("pip"); join_party("tess")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.len() == 3), "all three join: {}", game.status());
    frames(&mut game, 4);
    game
}

/// `companions=`, a list with spaces in it.
fn companions(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" companions=[").expect("companions= in the status");
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// Where a member stands (`companions=`'s `@X,Y`).
fn member_tile(game: &Game, name: &str) -> (i32, i32) {
    let list = companions(game);
    let at = list.split('"').find(|e| e.starts_with(&format!("{name}:"))).and_then(|e| e.rsplit_once('@')).map(|a| a.1.to_string());
    let at = at.unwrap_or_else(|| panic!("{name} is in the room: {list}"));
    let (x, y) = at.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

fn hero_tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let v: Vec<i32> = t.trim_matches(|c| c == '(' || c == ')').split(',').filter_map(|s| s.parse().ok()).collect();
    (v[0], v[1])
}

/// `formation=`: the id, the heading and each of the order as (name, place, state).
fn formation(game: &Game) -> (String, String, Vec<(String, usize, String)>) {
    let f = field(game, "formation");
    let mut parts = f.split(';');
    let head = parts.next().unwrap_or_default();
    let (id, heading) = head.split_once(':').unwrap_or((head, ""));
    let order = parts
        .filter_map(|p| {
            let (who, state) = p.split_once('=')?;
            let (name, rest) = who.split_once('#')?;
            let k = rest.split('@').next()?.parse().ok()?;
            Some((name.to_string(), k, state.to_string()))
        })
        .collect();
    (id.to_string(), heading.to_string(), order)
}

/// Everyone of the order is on its slot (the leader leads).
fn settled(game: &Game) -> bool {
    let (_, _, order) = formation(game);
    order.len() == 4 && order.iter().all(|o| o.2 == "lead" || o.2 == "in")
}

/// A click of the left button on the middle of tile `x, y`.
fn click_tile(game: &mut Game, x: i32, y: i32) {
    let at: Vec2 = game.tile_to_screen(x as f32, y as f32);
    inject_mouse(Some(MouseInject { pos: at, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos: at, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 1);
}

/// The one walked (`who`: the hero's tile, or a member's) walks to `to` by clicks, at most five tiles a click (the target
/// stays on the screen); false when it doesn't get there.
fn walk_to(game: &mut Game, to: (i32, i32), who: &dyn Fn(&Game) -> (i32, i32)) -> bool {
    for _ in 0..12 {
        let at = who(game);
        if at == to {
            return true;
        }
        let (dx, dy) = (to.0 - at.0, to.1 - at.1);
        let far = dx.abs().max(dy.abs()) as f32;
        let k = (5.0 / far).min(1.0);
        let hop = (at.0 + (dx as f32 * k).round() as i32, at.1 + (dy as f32 * k).round() as i32);
        click_tile(game, hop.0, hop.1);
        if !until(game, 300, |g| who(g) == hop) {
            return false;
        }
    }
    who(game) == to
}

/// The members' tiles for the hero at `hero` and each member's offset (Kit, Pip, Tess).
fn expected(hero: (i32, i32), offsets: [(i32, i32); 3]) -> Vec<(i32, i32)> {
    offsets.iter().map(|o| (hero.0 + o.0, hero.1 + o.1)).collect()
}

fn members(game: &Game) -> Vec<(i32, i32)> {
    ["kit", "pip", "tess"].iter().map(|n| member_tile(game, n)).collect()
}

#[test]
fn the_party_walks_in_formation() {
    if !crate::common::start("party_formation::the_party_walks_in_formation", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_formation");
    let mut game = room(&tmp, false);
    assert!(field(&game, "formation").starts_with("columns:"), "two columns at first: {}", field(&game, "formation"));
    let hero = |g: &Game| hero_tile(g);

    // Each predefined formation: west, then eight tiles east; the members on their slots (east is +x, the right hand
    // +y; the order is Kit, Pip, Tess as they joined).
    let east: [(&str, [(i32, i32); 3]); 4] = [
        ("columns", [(0, 1), (-1, 0), (-1, 1)]),
        ("wedge", [(-1, -1), (-1, 1), (-1, 0)]),
        ("file", [(-1, 0), (-2, 0), (-3, 0)]),
        ("diamond", [(-1, -1), (-1, 1), (-2, 0)]),
    ];
    for (id, offsets) in east {
        game.console_command(&format!(r#"set_formation("{id}"); set_var("said", if formation() == "{id}" {{ 1 }} else {{ 0 }})"#));
        frames(&mut game, 2);
        assert_eq!(game.world.vars.get("said").copied(), Some(1), "formation() says {id}");
        assert!(walk_to(&mut game, (4, 6), &hero), "{id}: west: {}", game.status());
        assert!(walk_to(&mut game, (12, 6), &hero), "{id}: east: {}", game.status());
        assert!(until(&mut game, 300, settled), "{id}: everyone on its slot: {}", field(&game, "formation"));
        let (got, heading, _) = formation(&game);
        assert_eq!((got.as_str(), heading.as_str()), (id, "E"), "{}", field(&game, "formation"));
        assert_eq!(members(&game), expected((12, 6), offsets), "{id} heading east: {}", field(&game, "formation"));
    }

    // South: the diamond turned (the right hand is west now).
    assert!(walk_to(&mut game, (12, 13), &hero), "south: {}", game.status());
    assert!(until(&mut game, 300, settled), "settled south: {}", field(&game, "formation"));
    assert_eq!(formation(&game).1, "S", "{}", field(&game, "formation"));
    assert_eq!(members(&game), expected((12, 13), [(1, -1), (-1, -1), (0, -2)]), "the diamond heading south: {}", field(&game, "formation"));

    // An own formation by script: the leader with one on each side and one behind.
    game.console_command(r#"set_var("bad", if set_own_formation(1, [[0, 0], [0, 1], [0, 1], [1, 1]]) { 1 } else { 0 }); set_var("good", if set_own_formation(1, [[0, 0], [-1, 0], [1, 0], [0, 1]]) { 1 } else { 0 }); set_formation("own1")"#);
    frames(&mut game, 2);
    assert_eq!((game.world.vars.get("bad").copied(), game.world.vars.get("good").copied()), (Some(0), Some(1)), "two on one tile are refused");
    assert!(walk_to(&mut game, (4, 13), &hero) && walk_to(&mut game, (12, 13), &hero), "own1: {}", game.status());
    assert!(until(&mut game, 300, settled), "own1 settled: {}", field(&game, "formation"));
    assert_eq!(members(&game), expected((12, 13), [(0, -1), (0, 1), (-1, 0)]), "own1 heading east: {}", field(&game, "formation"));

    // Saved and loaded: the chosen formation and the own one are kept.
    game.save_game("formed").expect("saved");
    game.console_command(r#"set_formation("file"); set_own_formation(1, [[0, 0], [0, 1], [0, 2], [0, 3]])"#);
    frames(&mut game, 2);
    game.load_game("formed").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "formroom" && !g.fading()), "loaded: {}", game.status());
    assert!(field(&game, "formation").starts_with("own1:"), "the chosen one is kept: {}", field(&game, "formation"));
    assert_eq!(game.world.formation.own[0], vec![[0, 0], [-1, 0], [1, 0], [0, 1]], "the own one is kept");

    // Through the one-tile door and along the corridor in two columns: everyone files in, arrives and spreads again.
    game.console_command(r#"set_formation("columns")"#);
    assert!(walk_to(&mut game, (13, DOOR_Y as i32), &hero), "before the door: {}", game.status());
    assert!(until(&mut game, 300, settled), "settled before the door: {}", field(&game, "formation"));
    let beyond = (CORRIDOR_END as i32 + 5, DOOR_Y as i32);
    let mut trailed = false;
    for _ in 0..12 {
        let at = hero_tile(&game);
        if at == beyond {
            break;
        }
        let hop = (beyond.0.min(at.0 + 5), beyond.1);
        click_tile(&mut game, hop.0, hop.1);
        for _ in 0..300 {
            trailed |= formation(&game).2.iter().any(|o| o.2 == "trail");
            if hero_tile(&game) == hop {
                break;
            }
            frames(&mut game, 1);
        }
    }
    assert_eq!(hero_tile(&game), beyond, "the hero is through: {}", game.status());
    assert!(trailed, "the members filed in along the trail");
    assert!(until(&mut game, 400, settled), "everyone arrives and spreads again: {}", field(&game, "formation"));
    assert!(members(&game).iter().all(|t| t.0 > CORRIDOR_END as i32), "all on the far side: {:?}", members(&game));
    assert_eq!(members(&game), expected(beyond, [(0, 1), (-1, 0), (-1, 1)]), "two columns again: {}", field(&game, "formation"));

    // And back: the members in the corridor never block the leader's way.
    let back = (12, DOOR_Y as i32);
    for _ in 0..12 {
        let at = hero_tile(&game);
        if at == back {
            break;
        }
        let hop = (back.0.max(at.0 - 5), back.1);
        click_tile(&mut game, hop.0, hop.1);
        assert!(until(&mut game, 200, |g| hero_tile(g) == hop), "the hero walks back to {hop:?} unhindered: {}", game.status());
    }
    assert!(until(&mut game, 400, settled), "back in formation: {}", field(&game, "formation"));
    assert!(members(&game).iter().all(|t| t.0 < WALL_X as i32), "all back on this side: {:?}", members(&game));
    assert_eq!(formation(&game).1, "W");
}

#[test]
fn a_fight_starts_where_everyone_stands() {
    if !crate::common::start("party_formation::a_fight_starts_where_everyone_stands", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_formation_fight");
    let mut game = room(&tmp, true);
    game.console_command(r#"set_formation("wedge")"#);
    click_tile(&mut game, 9, 10);
    frames(&mut game, 6);
    let tiles = |g: &Game| (hero_tile(g), members(g));
    // Mid-walk: the fight starts in the frame after this one; nobody is moved into a formation.
    let before = tiles(&game);
    game.console_command("start_combat()");
    let mut last = before.clone();
    for _ in 0..200 {
        if field(&game, "combat") != "off" {
            break;
        }
        last = tiles(&game);
        frames(&mut game, 1);
    }
    assert_ne!(field(&game, "combat"), "off", "a fight: {}", game.status());
    assert_eq!(tiles(&game), last, "the fight starts where everyone stood the frame before: {}", game.status());
}

#[test]
fn a_member_leads_the_party() {
    if !crate::common::start("party_formation::a_member_leads_the_party", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_formation_lead");
    let mut game = room(&tmp, false);
    game.console_command(r#"set_leader("kit"); set_formation("file")"#);
    frames(&mut game, 3);
    assert_eq!((field(&game, "leader"), field(&game, "walking")), ("kit".to_string(), "party".to_string()), "{}", game.status());
    assert_eq!(field(&game, "camera"), "follow:kit", "the camera is on the leader");
    let (_, _, order) = formation(&game);
    let names: Vec<&str> = order.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["kit", "player", "pip", "tess"], "the leader first, then the hero");

    // A click walks Kit; the hero follows in its slot.
    let kit = |g: &Game| member_tile(g, "kit");
    assert!(walk_to(&mut game, (5, 6), &kit) && walk_to(&mut game, (12, 6), &kit), "Kit walks: {}", game.status());
    assert!(until(&mut game, 300, settled), "everyone on its slot: {}", field(&game, "formation"));
    assert_eq!(hero_tile(&game), (11, 6), "the hero one tile behind Kit: {}", field(&game, "formation"));
    assert_eq!((member_tile(&game, "pip"), member_tile(&game, "tess")), ((10, 6), (9, 6)), "{}", field(&game, "formation"));

    // The keys walk Kit too.
    let before = (kit(&game), hero_tile(&game));
    inject(&[KeyCode::Down], &[KeyCode::Down]);
    frames(&mut game, 12);
    inject(&[], &[]);
    frames(&mut game, 4);
    assert_ne!(kit(&game), before.0, "the keys move Kit: {}", game.status());

    // The portal: Kit walks in, the whole party arrives, the hero in its slot behind Kit.
    assert!(walk_to(&mut game, (2, 17), &kit), "Kit by the portal: {}", game.status());
    click_tile(&mut game, 2, 18);
    assert!(until(&mut game, 400, |g| field(g, "map") == "formroom2" && !g.fading()), "the portal: {}", game.status());
    frames(&mut game, 4);
    assert_eq!((field(&game, "leader"), field(&game, "walking")), ("kit".to_string(), "party".to_string()));
    let k = member_tile(&game, "kit");
    assert_eq!(k, (8, 7), "Kit arrives on the spawn: {}", game.status());
    let h = hero_tile(&game);
    assert!((h.0 - k.0).abs().max((h.1 - k.1).abs()) == 1, "the hero right behind Kit: {h:?} {k:?}");
    for n in ["pip", "tess"] {
        let m = member_tile(&game, n);
        assert!((m.0 - k.0).abs().max((m.1 - k.1).abs()) <= 3, "{n} came along: {m:?}");
    }

    // The hero leads again: the party re-forms behind the hero.
    game.console_command(r#"set_leader("player")"#);
    frames(&mut game, 3);
    assert_eq!(formation(&game).2.first().map(|o| o.0.clone()), Some("player".to_string()), "{}", field(&game, "formation"));
    assert_eq!(field(&game, "camera"), "player");
}
