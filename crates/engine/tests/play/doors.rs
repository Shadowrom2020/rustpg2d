//! A building's door under the pointer, in the example's village: what is drawn there is what
//! the pointer finds. Tilda's shop has a sign standing in front of it, beside its door: the door
//! drawn on the wall is marked as the door (its doorway, where the portal is) wherever the sign
//! isn't drawn over it, and a right-click on it walks in, from wherever the hero stands, never
//! reading the sign. The other doors with something beside or in front of them (the tavern's,
//! the bakery's, the smithy's and the apothecary's signs, the chapel) are walked into the same way.

use std::path::Path;

use rustpg_engine::building::{Placed, SeenDoor, LIFT};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The pointer at screen point `pos` for a few frames, with a right-click first or not.
fn pointer(game: &mut Game, pos: Vec2, right: bool) {
    let b = MouseButton::Right;
    if right {
        inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
        frames(game, 1);
        inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
        frames(game, 1);
    }
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// A save in the village with the hero's feet on tile (x, y), as slot `door_X_Y` (loading runs no
/// *Map enter* events: the intro stays away); its name.
fn save_at(root: &Path, x: i32, y: i32) -> String {
    let slot = format!("door_{x}_{y}");
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let state = format!(
        "(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"village\", player_pos: ({}.0, {}.0), player_facing: Up)",
        x * 32 + 16,
        y * 32 + 31
    );
    std::fs::write(root.join("saves").join(format!("{slot}.ron")), state).unwrap();
    slot
}

/// The game started with the hero's feet on tile (x, y) of the village, loaded like a saved game.
fn start(root: &Path, x: i32, y: i32) -> Game {
    let save = root.join("saves").join(format!("{}.ron", save_at(root, x, y)));
    let start = StartOptions { load: Some(save), title: false, ..Default::default() };
    let mut game = Game::new(Project::load(root).expect("the example loads"), start).expect("the game starts");
    // (The fade in: input waits for it.)
    frames(&mut game, 90);
    game
}

/// The same game with the hero on tile (x, y) of the village again: the save loaded, as a player
/// loads one (one game for every place: starting a game is what takes long).
fn stand(game: &mut Game, root: &Path, x: i32, y: i32) {
    inject_mouse(None);
    game.load_game(&save_at(root, x, y)).expect("the save loads");
    // (Its fade out and in; the models are there from the start.)
    until(game, 90, |g| !g.fading());
    frames(game, 2);
    assert_eq!(field(game, "map"), "village");
}

/// The door of the village's buildings whose doorway (the tile inside it) is `doorway`.
fn door_of(project: &Project, doorway: (i32, i32)) -> SeenDoor {
    let map = project.load_map("village").expect("the village loads");
    for d in &map.decor {
        let Some(prop) = map.decor_defs.get(d.def as usize).and_then(|id| project.db.prop(id)) else { continue };
        let Some(shape) = &prop.building else { continue };
        let placed = Placed { shape, hitbox: prop.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: d.facing() };
        for door in placed.doors() {
            let inside = door.at - door.out;
            if ((inside.x / 32.0).floor() as i32, (inside.y / 32.0).floor() as i32) == doorway {
                return door;
            }
        }
    }
    panic!("no building of the village has a door into {doorway:?}");
}

/// Where on the screen the door's point `across` (-0.5 .. 0.5 of its width) and `up` (0 .. 1 of
/// its height) is drawn.
fn on_screen(game: &Game, door: &SeenDoor, across: f32, up: f32) -> Vec2 {
    let along = vec2(door.out.y, door.out.x);
    let z = up * door.height;
    let ground = door.at + along * (across * door.width) - vec2(z, z) * LIFT;
    game.tile_to_screen(ground.x / 32.0 - 0.5, ground.y / 32.0 - 0.5)
}

#[test]
fn a_door_drawn_under_the_pointer_is_the_door() {
    if !crate::common::start("doors::a_door_drawn_under_the_pointer_is_the_door", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("doors");
    let root = tmp.join("proj");
    example_copy(&root);
    let project = Project::load(&root).expect("the example loads");

    // Tilda's shop: its doorway (the portal) at 58,26, the sign in front of the house beside it.
    let shop = door_of(&project, (58, 26));
    let mut game = start(&root, 58, 30);
    let (mut doors, mut sign, mut other) = (0, 0, Vec::new());
    for k in 0..=8 {
        for j in 0..=10 {
            let (across, up) = (-0.45 + 0.9 * k as f32 / 8.0, 0.04 + 0.92 * j as f32 / 10.0);
            let at = on_screen(&game, &shop, across, up);
            pointer(&mut game, at, false);
            match field(&game, "marked").as_str() {
                "door@58,26" => doors += 1,
                m if m.starts_with("sign#") => sign += 1,
                m => other.push(format!("{across:.2},{up:.2}: {m}")),
            }
        }
    }
    // (The sign stands beside the door: its picture may reach over the door's edge, and is seen
    // there; nowhere else does anything but the door answer.)
    assert!(other.is_empty(), "the pointer on Tilda's door marks the door ({doors}) or the sign drawn over it ({sign}), not: {other:?}");
    eprintln!("[doors] Tilda's door: the door {doors}, the sign {sign} of 99");
    assert!(doors >= 80, "the door is marked nearly everywhere it is drawn: {doors} of 99 (the sign {sign})");

    // A right-click on the door walks in (within 400 frames), from the street, from beside the
    // sign (where the walk used to end facing it) and from the east; never the sign.
    for from in [(58, 30), (55, 28), (54, 27), (61, 28), (60, 31)] {
        stand(&mut game, &root, from.0, from.1);
        let at = on_screen(&game, &shop, 0.0, 0.6);
        pointer(&mut game, at, true);
        until(&mut game, 400, |g| field(g, "map") != "village");
        assert_eq!(field(&game, "map"), "shop", "a right-click on Tilda's door from {from:?} walks into the shop: {}", &game.status()[..400]);
    }

    // The other doors with something beside or in front of them: walked into the same way.
    for (doorway, inside) in [((29, 12), "tavern"), ((39, 12), "bakery"), ((49, 12), "smithy"), ((24, 40), "apothecary"), ((38, 41), "chapel")] {
        let door = door_of(&project, doorway);
        stand(&mut game, &root, doorway.0, doorway.1 + 4);
        for (across, up) in [(-0.3, 0.2), (0.0, 0.5), (0.3, 0.85)] {
            let at = on_screen(&game, &door, across, up);
            pointer(&mut game, at, false);
            assert_eq!(field(&game, "marked"), format!("door@{},{}", doorway.0, doorway.1), "the pointer on the {inside}'s door ({across}, {up})");
        }
        let at = on_screen(&game, &door, 0.0, 0.7);
        pointer(&mut game, at, true);
        until(&mut game, 400, |g| field(g, "map") != "village");
        assert_eq!(field(&game, "map"), inside, "a right-click on the {inside}'s door walks in");
    }
    inject_mouse(None);
}
