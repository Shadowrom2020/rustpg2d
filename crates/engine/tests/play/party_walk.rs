//! Walking alone (0.44, `runtime/walking.rs`): outside fights the player walks one party member while the others,
//! the hero included, stay where they are. In a test room with the hero and two members (Kit and Pip): Kit, picked by
//! script, walks by a click and by the keys and the camera follows; a right click on the chest takes its things into
//! Kit's own bag; a trap Kit walks into hits Kit; Pip's row clicked walks Pip, clicked again the whole party; R brings
//! the whole party back and the members follow; a right click on a row opens that member's window; a game saved while
//! Kit walks alone loads as the whole party; a portal Kit walks into brings everyone to the next map and ends it.

use rustpg_engine::defs::ContainerSpec;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::traps::TrapSpec;

use crate::common::{field, frames, until, Scratch};

/// A zone of one tile at `x, y`.
fn zone(m: &mut Map, name: &str, x: u32, y: u32, kind: ZoneKind) {
    let uid = m.alloc_uid();
    m.zones.push(Zone { uid, name: name.into(), x, y, w: 1, h: 1, kind, triggers: vec![], loot: None, shape: ZoneShape::default() });
}

/// The test room `walkroom` (20 x 14 tiles of grass): the hero at 3,6, Kit at 5,6 and Pip at 5,8 (the example's
/// `guard_f`), a chest holding three apples at 12,3, a trap no one notices at 8,10 and a portal at 17,6 to the spawn
/// `in` of `walkroom2`.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("walkroom", 20, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 14.0 * 32.0), grass);
    for (name, x, y) in [("kit", 5.0, 6.0), ("pip", 5.0, 8.0)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", x * 32.0 + 16.0, y * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    let uid = m.alloc_uid();
    let mut chest = EntityInstance::new(uid, EntityKind::Prop, "chest", 12.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
    chest.container = Some(ContainerSpec { size: 8, items: vec![ItemStack::new("apple", 3)], open_state: "open".into(), ..Default::default() });
    m.entities.push(chest);
    let trap = TrapSpec { detect_dc: 40, damage: "1d4".into(), ..Default::default() };
    zone(&mut m, "snare", 8, 10, ZoneKind::Trap { trap });
    zone(&mut m, "out", 17, 6, ZoneKind::Portal { target_map: "walkroom2".into(), target_spawn: "in".into(), by_door: false });
    rustpg_engine::map::io::save(&m, &root.join("maps/walkroom.map")).unwrap();
    let mut next = Map::new("walkroom2", 12, 10);
    let grass = next.material_value("grass").unwrap();
    next.ground.paint_rect((0.0, 0.0), (12.0 * 32.0, 10.0 * 32.0), grass);
    zone(&mut next, "in", 5, 5, ZoneKind::Spawn);
    rustpg_engine::map::io::save(&next, &root.join("maps/walkroom2.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"walkroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.triggers.clear();
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "walkroom" && !g.fading()), "the test room: {}", game.status());
    game
}

/// `companions=`, a list with spaces in it (`field` stops at the first).
fn companions(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" companions=[").expect("companions= in the status");
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// Where a member stands (`companions=`'s `@X,Y`), or None.
fn member_tile(game: &Game, name: &str) -> Option<(i32, i32)> {
    let list = companions(game);
    let at = list.split('"').find(|e| e.starts_with(&format!("{name}:")))?.rsplit_once('@')?.1.to_string();
    let (x, y) = at.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// A member's hit points (`companions=`'s `NAME:HP/MAX`).
fn member_hp(game: &Game, name: &str) -> i32 {
    let list = companions(game);
    let e = list.split('"').find(|e| e.starts_with(&format!("{name}:"))).unwrap_or_default().to_string();
    e.split(':').nth(1).and_then(|s| s.split('/').next()).and_then(|s| s.parse().ok()).unwrap_or(-1)
}

fn hero_tile(game: &Game) -> String {
    field(game, "tile")
}

/// The view's middle tile (`view=iso:ZOOM@X,Y …`).
fn view_tile(game: &Game) -> (i32, i32) {
    let v = field(game, "view");
    let at = v.split('@').nth(1).and_then(|s| s.split(' ').next()).unwrap_or_default().to_string();
    let (x, y) = at.split_once(',').unwrap_or(("-99", "-99"));
    (x.parse().unwrap_or(-99), y.parse().unwrap_or(-99))
}

/// A click of `button` at screen point `pos`.
fn click_with(game: &mut Game, pos: Vec2, b: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// A click on the middle of tile `x, y`.
fn click_tile(game: &mut Game, x: i32, y: i32, b: MouseButton) {
    let at = game.tile_to_screen(x as f32, y as f32);
    click_with(game, at, b);
}

/// A key pressed once.
fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.story.vars.get(name).copied().unwrap_or(-1)
}

#[test]
fn one_member_walks_alone() {
    if !crate::common::start("party_walk::one_member_walks_alone", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_walk");
    let mut game = room(&tmp);
    game.console_command(r#"join_party("kit"); join_party("pip")"#);
    assert!(until(&mut game, 30, |g| g.world.party.members.len() == 2), "both join: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(field(&game, "walking"), "party", "the whole party walks at first");

    // By script: Kit walks alone; walking() says so at once.
    game.console_command(r#"walk_alone("kit"); set_var("said", if walking() == "kit" { 1 } else { 0 })"#);
    frames(&mut game, 3);
    assert_eq!(var(&game, "said"), 1, "walking() says kit");
    assert_eq!(field(&game, "walking"), "kit", "{}", game.status());
    let hero = hero_tile(&game);
    let pip = member_tile(&game, "pip").unwrap_or_else(|| panic!("Pip is in the room: {}", companions(&game)));

    // A click on a far tile walks Kit there; the hero and Pip stay; the camera goes with Kit.
    click_tile(&mut game, 10, 6, MouseButton::Left);
    assert!(until(&mut game, 300, |g| member_tile(g, "kit") == Some((10, 6))), "Kit walks to 10,6: {}", game.status());
    frames(&mut game, 30);
    assert_eq!((hero_tile(&game), member_tile(&game, "pip")), (hero.clone(), Some(pip)), "the others stay: {}", game.status());
    let v = view_tile(&game);
    assert!((v.0 - 10).abs() <= 1 && (v.1 - 6).abs() <= 1, "the camera is at Kit: {v:?} {}", field(&game, "view"));

    // By the keys: Kit walks down the screen; the others still stay.
    inject(&[KeyCode::Down], &[KeyCode::Down]);
    frames(&mut game, 12);
    inject(&[], &[]);
    frames(&mut game, 10);
    let kit = member_tile(&game, "kit").unwrap();
    assert_ne!(kit, (10, 6), "Kit moved by the keys");
    assert_eq!((hero_tile(&game), member_tile(&game, "pip")), (hero.clone(), Some(pip)), "the others stay: {}", game.status());

    // A right click on the chest: Kit walks to it and its loot window opens, as for the hero (0.45), Kit's bag beside it:
    // nothing is taken by itself. One apple is taken by a click, one put back, the rest by *Take all*.
    click_tile(&mut game, 12, 3, MouseButton::Right);
    assert!(until(&mut game, 300, |g| field(g, "loot") == "kit:[applex3]"), "Kit opens the chest: {}", game.status());
    let apples = |g: &mut Game| {
        g.console_command(r#"set_var("kit_apples", item_count("apple", "kit"))"#);
        var(g, "kit_apples")
    };
    assert_eq!(apples(&mut game), 0, "nothing taken yet: {}", game.status());
    let (_, at) = game.loot_slot_named("apple").expect("the apples in the window");
    click_with(&mut game, at, MouseButton::Right);
    assert_eq!(apples(&mut game), 1, "one taken: {}", game.status());
    let at = game.slot_screen_pos("bag", 0).expect("Kit's first slot");
    click_with(&mut game, at, MouseButton::Right);
    assert_eq!(apples(&mut game), 0, "put back: {}", game.status());
    press(&mut game, KeyCode::T);
    press(&mut game, KeyCode::Escape);
    assert_eq!(field(&game, "loot"), "-", "closed: {}", game.status());
    game.console_command(r#"set_var("kit_apples", item_count("apple", "kit"))"#);
    frames(&mut game, 2);
    assert_eq!(var(&game, "kit_apples"), 3, "the apples are in Kit's bag: {}", game.status());
    assert!(!game.world.hero.inventory.slots.iter().flatten().any(|s| s.item == "apple"), "none in the hero's");
    assert_eq!((hero_tile(&game), member_tile(&game, "pip")), (hero.clone(), Some(pip)), "the others stay");

    // Kit walks into the trap: it springs on Kit.
    let hp = member_hp(&game, "kit");
    let hero_hp = field(&game, "hp");
    click_tile(&mut game, 8, 10, MouseButton::Left);
    assert!(until(&mut game, 300, |g| !field(g, "traps").contains("snare:armed")), "the trap springs: {}", game.status());
    frames(&mut game, 4);
    assert!(member_hp(&game, "kit") < hp, "the trap hurt Kit: {hp} -> {}", companions(&game));
    assert_eq!(hero_tile(&game), hero, "the hero is not hurt nor moved");
    assert_eq!(field(&game, "hp"), hero_hp, "the hero's hit points");

    // Pip's row clicked: Pip walks alone; clicked again: the whole party.
    let row = game.party_row_pos("pip").expect("Pip's row");
    click_with(&mut game, row, MouseButton::Left);
    assert_eq!(field(&game, "walking"), "pip", "Pip's row: {}", game.status());
    let kit = member_tile(&game, "kit").unwrap();
    click_tile(&mut game, 5, 12, MouseButton::Left);
    assert!(until(&mut game, 300, |g| member_tile(g, "pip") == Some((5, 12))), "Pip walks to 5,12: {}", game.status());
    inject(&[KeyCode::Right], &[KeyCode::Right]);
    frames(&mut game, 12);
    inject(&[], &[]);
    frames(&mut game, 10);
    assert_ne!(member_tile(&game, "pip"), Some((5, 12)), "Pip moved by the keys");
    assert_eq!((hero_tile(&game), member_tile(&game, "kit")), (hero.clone(), Some(kit)), "the hero and Kit stay: {}", game.status());
    let row = game.party_row_pos("pip").unwrap();
    click_with(&mut game, row, MouseButton::Left);
    assert_eq!(field(&game, "walking"), "party", "Pip's row again: {}", game.status());
    // The hero's row walks the hero alone; Z steps on to the next one.
    let row = game.party_row_pos("player").expect("the hero's row");
    click_with(&mut game, row, MouseButton::Left);
    assert_eq!(field(&game, "walking"), "player", "the hero's row");
    press(&mut game, KeyCode::Z);
    assert_eq!(field(&game, "walking"), "kit", "Z: the next one");

    // R: the whole party again, and the members follow the hero.
    press(&mut game, KeyCode::R);
    assert_eq!(field(&game, "walking"), "party", "R: {}", game.status());
    let far = |g: &Game, name: &str| {
        let h = field(g, "tile");
        let h: Vec<i32> = h.trim_matches(|c| c == '(' || c == ')').split(',').filter_map(|s| s.parse().ok()).collect();
        let m = member_tile(g, name).unwrap_or((99, 99));
        (m.0 - h[0]).abs().max((m.1 - h[1]).abs())
    };
    let before = far(&game, "kit");
    assert!(before > 3, "Kit is far from the hero: {}", game.status());
    assert!(until(&mut game, 300, |g| far(g, "kit") <= 2 && far(g, "pip") <= 2), "the members follow: {}", game.status());

    // A right click on Kit's row opens Kit's window (its bag holds the apples).
    let row = game.party_row_pos("kit").unwrap();
    click_with(&mut game, row, MouseButton::Right);
    assert!(until(&mut game, 10, |g| field(g, "compwin").starts_with("kit")), "Kit's window: {}", game.status());
    assert!(field(&game, "compwin").contains("applex3"), "{}", field(&game, "compwin"));
    assert_eq!(field(&game, "walking"), "party", "a right click walks nobody");
    press(&mut game, KeyCode::Escape);
    assert!(until(&mut game, 10, |g| field(g, "compwin") == "-"), "the window closes");

    // Saved while Kit walks alone: loaded, the whole party walks.
    game.console_command(r#"walk_alone("kit")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "walking"), "kit");
    game.save_game("single").expect("saved");
    game.load_game("single").expect("the save loads");
    frames(&mut game, 2);
    assert!(until(&mut game, 300, |g| field(g, "map") == "walkroom" && !g.fading()), "loaded: {}", game.status());
    assert_eq!(field(&game, "walking"), "party", "loaded as the whole party");

    // Kit walks alone into the portal: the whole party arrives on the next map, walking together.
    game.console_command(r#"walk_alone("kit")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "walking"), "kit");
    click_tile(&mut game, 17, 6, MouseButton::Left);
    assert!(until(&mut game, 400, |g| field(g, "map") == "walkroom2" && !g.fading()), "the portal: {}", game.status());
    frames(&mut game, 4);
    assert_eq!(field(&game, "walking"), "party", "a map change ends walking alone");
    assert!(member_tile(&game, "kit").is_some() && member_tile(&game, "pip").is_some(), "both came along: {}", companions(&game));
}

/// `schedule=`, a list with spaces in it.
fn schedules(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" schedule=[").expect("schedule= in the status");
    status[at..].split(']').next().unwrap_or_default().to_string()
}

/// The farther of the two distances (in tiles) between a member and the hero.
fn from_hero(game: &Game, name: &str) -> i32 {
    let h = field(game, "tile");
    let h: Vec<i32> = h.trim_matches(|c| c == '(' || c == ')').split(',').filter_map(|s| s.parse().ok()).collect();
    let m = member_tile(game, name).unwrap_or((99, 99));
    (m.0 - h[0]).abs().max((m.1 - h[1]).abs())
}

/// A visitor seated at its schedule's stop (Mae, placed on `visithome`, sits on the chair `seat1` of `visitroom` all
/// day) joins: she gets up, follows the hero across the room, walks alone by a click with the camera at her, and
/// talks to Tess (a third character with a line, six tiles from her, far from the hero) from where she stands; R works again once the
/// dialog is closed.
#[test]
fn a_seated_visitor_joins_and_walks_alone() {
    if !crate::common::start("party_walk::a_seated_visitor_joins_and_walks_alone", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_walk_seated");
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    let mut home = Map::new("visithome", 8, 8);
    let grass = home.material_value("grass").unwrap();
    home.ground.paint_rect((0.0, 0.0), (8.0 * 32.0, 8.0 * 32.0), grass);
    let uid = home.alloc_uid();
    let mut mae = EntityInstance::new(uid, EntityKind::Character, "guard_f", 3.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
    mae.name = "mae".into();
    mae.schedule = vec![rustpg_engine::entity::ScheduleStop { hour: 0.0, x: 4, y: 10, facing: None, inside: false, map: "visitroom".into(), prop: "seat1".into(), activity: None }];
    home.entities.push(mae);
    rustpg_engine::map::io::save(&home, &root.join("maps/visithome.map")).unwrap();
    let mut m = Map::new("visitroom", 20, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 14.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut chair = EntityInstance::new(uid, EntityKind::Prop, "chair", 4.0 * 32.0 + 16.0, 9.0 * 32.0 + 31.0);
    chair.name = "seat1".into();
    m.entities.push(chair);
    let uid = m.alloc_uid();
    let mut tess = EntityInstance::new(uid, EntityKind::Character, "guard_f", 9.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
    tess.name = "tess".into();
    // (Standing still: a guard wanders by her definition, and where she wandered to decided whether the click hit her.)
    tess.behavior = Some(rustpg_engine::defs::Behavior::Static);
    let mut talk = rustpg_engine::events::Trigger::new(rustpg_engine::events::TriggerOn::Interact);
    talk.actions.push(rustpg_engine::events::Action::Dialog { speaker: "Tess".into(), text: "Well met.".into() });
    tess.triggers.push(talk);
    m.entities.push(tess);
    rustpg_engine::map::io::save(&m, &root.join("maps/visitroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (10.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"visitroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.triggers.clear();
    }
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "visitroom" && !g.fading()), "the test room: {}", game.status());
    assert!(until(&mut game, 40, |g| schedules(g).contains("mae:") && schedules(g).contains(":sit@")), "Mae sits at her stop: {}", schedules(&game));

    // She joins: she gets up beside the chair and is no scheduled visitor any more.
    game.console_command(r#"join_party("mae")"#);
    assert!(until(&mut game, 30, |g| member_tile(g, "mae").is_some()), "Mae joins: {}", game.status());
    frames(&mut game, 4);
    assert!(!schedules(&game).contains("mae:"), "no schedule now: {}", schedules(&game));
    let seat = member_tile(&game, "mae").unwrap();

    // The whole party: the hero walks across the room and Mae follows.
    click_tile(&mut game, 15, 11, MouseButton::Left);
    assert!(until(&mut game, 300, |g| field(g, "tile") == "(15,11)"), "the hero walks: {}", game.status());
    assert!(until(&mut game, 300, |g| from_hero(g, "mae") <= 2), "Mae follows from {seat:?}: {}", companions(&game));

    // Walked alone: a click walks her (not the hero) and the camera says so.
    game.console_command(r#"walk_alone("mae")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "walking"), "mae");
    assert_eq!(field(&game, "camera"), "follow:mae", "the camera names the walked member");
    let hero = field(&game, "tile");
    click_tile(&mut game, 3, 3, MouseButton::Left);
    assert!(until(&mut game, 400, |g| member_tile(g, "mae") == Some((3, 3))), "Mae walks to 3,3: {}", companions(&game));
    frames(&mut game, 20);
    let v = view_tile(&game);
    assert!((v.0 - 3).abs() <= 1 && (v.1 - 3).abs() <= 1, "the camera is at Mae: {}", field(&game, "view"));
    assert_eq!(field(&game, "tile"), hero, "the hero stays");

    // A right click on Tess: Mae walks over and talks to her; the hero stays.
    // (Where she stands now, on her figure: a little above her feet.)
    let t = game.named_entity_tile("tess").expect("Tess is here");
    let at = game.tile_to_screen(t.0, t.1 - 0.3);
    click_with(&mut game, at, MouseButton::Right);
    assert!(until(&mut game, 400, |g| field(g, "dialog") == "true"), "Tess talks: {}", game.status());
    let (mx, my) = member_tile(&game, "mae").unwrap();
    let t = game.named_entity_tile("tess").unwrap();
    // (Within a tile and a half of her, as the hero talks: two tiles counted by the tiles their feet are on.)
    assert!((mx, my) != (3, 3) && (mx - t.0 as i32).abs() <= 2 && (my - t.1 as i32).abs() <= 2, "Mae walked over and talks from beside Tess at {t:?}: {mx},{my}");
    assert_eq!(field(&game, "tile"), hero, "the hero stays");
    // (R waits while the dialog is open, as every key of the world does.)
    press(&mut game, KeyCode::R);
    assert_eq!(field(&game, "walking"), "mae", "R in a dialog");
    frames(&mut game, 50);
    for _ in 0..4 {
        if field(&game, "dialog") == "false" {
            break;
        }
        press(&mut game, KeyCode::E);
        frames(&mut game, 10);
    }
    assert_eq!(field(&game, "dialog"), "false", "the dialog closes");
    press(&mut game, KeyCode::R);
    assert_eq!(field(&game, "walking"), "party", "R after the dialog: {}", game.status());
    assert_eq!(field(&game, "camera"), "player");
}
