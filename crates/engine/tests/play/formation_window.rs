//! The formation window (0.44, `runtime/formwin.rs`). In a test room with the hero and three members (Kit, Pip and Tess,
//! the example's `guard_f`): the window opens by its key (G); each of the six buttons chooses its formation; the
//! predefined ones can't be dragged; in own formation 1 a portrait dragged to a free tile moves that slot and the party
//! then walks in the new shape, one dropped on another swaps the two, one that would stand in front of the leader is
//! refused; *Reset*; the edit is saved and loaded; Esc closes the window; in a fight it doesn't open.
//! `RUSTPG_FORMWIN_SHOT=DIR` keeps two pictures of it there (`formwin-preset.png`, `formwin-own.png`).

use std::path::Path;

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};

/// The test room `fwroom` (24 x 20 tiles of grass): the hero at 4,10, Kit at 4,12, Pip at 6,12, Tess at 6,8, all three in
/// the party; with `goblin` a goblin that can't hurt anyone much at 12,4.
fn room(tmp: &Scratch, goblin: bool) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("fwroom", 24, 20);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (24.0 * 32.0, 20.0 * 32.0), grass);
    let mut people = vec![("guard_f", "kit", (4, 12)), ("guard_f", "pip", (6, 12)), ("guard_f", "tess", (6, 8))];
    if goblin {
        people.push(("goblin", "Gob", (12, 4)));
    }
    for (def, name, (x, y)) in people {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/fwroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (4.0 * 32.0 + 16.0, 10.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"fwroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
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
    assert!(until(&mut game, 200, |g| field(g, "map") == "fwroom" && !g.fading()), "the test room: {}", game.status());
    game.console_command(r#"join_party("kit"); join_party("pip"); join_party("tess")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.len() == 3), "all three join: {}", game.status());
    frames(&mut game, 4);
    game
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn click(game: &mut Game, pos: Vec2) {
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// The left button pressed at `from`, the pointer moved to `to` (the button held), and kept there `hold` frames.
fn drag_to(game: &mut Game, from: Vec2, to: Vec2, hold: usize) {
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos: from, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    for k in 1..=6 {
        inject_mouse(Some(MouseInject { pos: from.lerp(to, k as f32 / 6.0), down: vec![b], ..Default::default() }));
        frames(game, 1);
    }
    inject_mouse(Some(MouseInject { pos: to, down: vec![b], ..Default::default() }));
    frames(game, hold);
}

/// A portrait (`name`: `player` the hero's) dragged onto grid tile `col`, `row` and let go.
fn drag(game: &mut Game, name: &str, col: i32, row: i32) {
    let (c, r) = game.formwin_member_tile(name).unwrap_or_else(|| panic!("{name} in the window: {}", field(game, "formwin")));
    let from = game.formwin_tile_pos(c, r).unwrap();
    let to = game.formwin_tile_pos(col, row).unwrap();
    drag_to(game, from, to, 1);
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos: to, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos: to, ..Default::default() }));
    frames(game, 2);
}

/// The picture of the screen into `RUSTPG_FORMWIN_SHOT`, when it is set.
fn keep(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_FORMWIN_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        gfx::texture::get_screen_data().export_png(&Path::new(&dir).join(name).to_string_lossy());
    }
}

/// A click of the left button on the middle of map tile `x, y` (the window closed).
fn click_tile(game: &mut Game, x: i32, y: i32) {
    let at: Vec2 = game.tile_to_screen(x as f32, y as f32);
    click(game, at);
    inject_mouse(None);
}

fn hero_tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let v: Vec<i32> = t.trim_matches(|c| c == '(' || c == ')').split(',').filter_map(|s| s.parse().ok()).collect();
    (v[0], v[1])
}

/// Where a member stands (`companions=`'s `@X,Y`).
fn member_tile(game: &Game, name: &str) -> (i32, i32) {
    let status = game.status();
    let at = status.find(" companions=[").expect("companions= in the status");
    let list = status[at..].split(']').next().unwrap_or_default();
    let at = list.split('"').find(|e| e.starts_with(&format!("{name}:"))).and_then(|e| e.rsplit_once('@')).map(|a| a.1.to_string());
    let at = at.unwrap_or_else(|| panic!("{name} is in the room: {list}"));
    let (x, y) = at.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

/// The hero walks to `to` by clicks, at most five tiles a click.
fn walk_to(game: &mut Game, to: (i32, i32)) -> bool {
    for _ in 0..12 {
        let at = hero_tile(game);
        if at == to {
            return true;
        }
        let (dx, dy) = (to.0 - at.0, to.1 - at.1);
        let k = (5.0 / dx.abs().max(dy.abs()) as f32).min(1.0);
        let hop = (at.0 + (dx as f32 * k).round() as i32, at.1 + (dy as f32 * k).round() as i32);
        click_tile(game, hop.0, hop.1);
        if !until(game, 300, |g| hero_tile(g) == hop) {
            return false;
        }
    }
    hero_tile(game) == to
}

/// Everyone of the walking order is on its slot.
fn settled(game: &Game) -> bool {
    let f = field(game, "formation");
    let states: Vec<&str> = f.split(';').skip(1).filter_map(|p| p.split_once('=').map(|x| x.1)).collect();
    states.len() == 4 && states.iter().all(|s| *s == "lead" || *s == "in")
}

#[test]
fn the_formation_window_chooses_and_edits_formations() {
    if !crate::common::start("formation_window::the_formation_window_chooses_and_edits_formations", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("formation_window");
    let mut game = room(&tmp, false);
    assert_eq!(field(&game, "formwin"), "closed");

    // Its key opens it: two columns, the hero leading, the three in the order they joined.
    press(&mut game, KeyCode::G);
    assert_eq!(field(&game, "formwin"), "columns;player@0,0;kit@1,0;pip@0,1;tess@1,1", "{}", game.status());
    // (The game stands still while it is open, as with the member window.)
    assert!(game.formwin_control_pos("reset").is_none(), "no Reset for a predefined formation");

    // Each button chooses its formation (the walking one too).
    for id in ["wedge", "file", "diamond", "own2", "own1", "columns"] {
        let at = game.formwin_button_pos(id).expect("its button");
        click(&mut game, at);
        assert!(field(&game, "formation").starts_with(&format!("{id}:")), "{id}: {}", field(&game, "formation"));
        assert!(field(&game, "formwin").starts_with(id), "{id}: {}", field(&game, "formwin"));
    }
    assert_eq!(field(&game, "formwin"), "columns;player@0,0;kit@1,0;pip@0,1;tess@1,1");

    // A predefined formation: the portraits stay where they are.
    let at = game.formwin_button_pos("wedge").unwrap();
    click(&mut game, at);
    let wedge = field(&game, "formwin");
    assert_eq!(wedge, "wedge;player@0,0;kit@-1,1;pip@1,1;tess@0,1");
    drag(&mut game, "kit", -2, 4);
    assert_eq!(field(&game, "formwin"), wedge, "a predefined one can't be dragged");
    // The picture: the wedge, the pointer over the diamond's button (its name shown).
    let over = game.formwin_button_pos("diamond").unwrap();
    inject_mouse(Some(MouseInject { pos: over, ..Default::default() }));
    frames(&mut game, 4);
    keep("formwin-preset.png");

    // Own formation 1 (two columns at first): Tess to a free tile, two to the left of the leader's column and a row back.
    let at = game.formwin_button_pos("own1").unwrap();
    click(&mut game, at);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@1,0;pip@0,1;tess@1,1");
    drag(&mut game, "tess", -2, 1);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@1,0;pip@0,1;tess@-2,1", "Tess's slot moved");
    assert_eq!(game.world.formation.own[0].len(), 8, "the stored slots past the party are kept: {:?}", game.world.formation.own[0]);
    // Onto Pip: the two swap.
    drag(&mut game, "kit", 0, 1);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@0,1;pip@1,0;tess@-2,1", "Kit and Pip swapped");
    // The hero behind the others: refused, nothing changes.
    drag(&mut game, "player", 0, 3);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@0,1;pip@1,0;tess@-2,1", "refused");
    assert!(game.status().contains("Nobody may stand in front of the leader."), "said so: {}", game.status());
    // The picture: Pip being dragged over a free tile.
    let (from, to) = (game.formwin_tile_pos(1, 0).unwrap(), game.formwin_tile_pos(2, 2).unwrap());
    drag_to(&mut game, from, to, 4);
    keep("formwin-own.png");
    inject_mouse(Some(MouseInject { pos: from, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 2);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@0,1;pip@1,0;tess@-2,1", "let go on its own tile: unchanged");

    // Esc closes it; the party walks in the new shape: heading east, the right hand is south (+y), the rows west.
    press(&mut game, KeyCode::Escape);
    assert_eq!(field(&game, "formwin"), "closed");
    inject_mouse(None);
    assert!(walk_to(&mut game, (4, 6)) && walk_to(&mut game, (12, 6)), "the walk: {}", game.status());
    assert!(until(&mut game, 300, settled), "everyone on its slot: {}", field(&game, "formation"));
    assert!(field(&game, "formation").starts_with("own1:E"), "{}", field(&game, "formation"));
    assert_eq!(member_tile(&game, "tess"), (11, 4), "Tess two to the left, a row back: {}", field(&game, "formation"));
    assert_eq!((member_tile(&game, "kit"), member_tile(&game, "pip")), ((11, 6), (12, 7)), "{}", field(&game, "formation"));

    // Saved and loaded: the edit is kept.
    game.save_game("formed").expect("saved");
    let edited = game.world.formation.own[0].clone();
    press(&mut game, KeyCode::G);
    let at = game.formwin_control_pos("reset").expect("Reset for an own formation");
    click(&mut game, at);
    assert_eq!(field(&game, "formwin"), "own1:edit;player@0,0;kit@1,0;pip@0,1;tess@1,1", "Reset: two columns again");
    assert_eq!(game.world.formation.own[0], rustpg_engine::formation::own_default(0));
    let at = game.formwin_control_pos("close").unwrap();
    click(&mut game, at);
    assert_eq!(field(&game, "formwin"), "closed", "the close button");
    game.load_game("formed").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "fwroom" && !g.fading()), "loaded: {}", game.status());
    assert_eq!(game.world.formation.own[0], edited, "the edit is loaded");
    assert!(field(&game, "formation").starts_with("own1:"), "{}", field(&game, "formation"));
}

#[test]
fn the_formation_window_does_not_open_in_a_fight() {
    if !crate::common::start("formation_window::the_formation_window_does_not_open_in_a_fight", 960, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("formation_window_fight");
    let mut game = room(&tmp, true);
    // Open on a 4:3 screen, then a fight started by an event closes it.
    press(&mut game, KeyCode::G);
    assert!(field(&game, "formwin").starts_with("columns;"), "{}", game.status());
    press(&mut game, KeyCode::G);
    assert_eq!(field(&game, "formwin"), "closed", "its key closes it again");
    game.console_command("start_combat()");
    assert!(until(&mut game, 200, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    press(&mut game, KeyCode::G);
    assert_eq!(field(&game, "formwin"), "closed", "not in a fight: {}", game.status());
}
