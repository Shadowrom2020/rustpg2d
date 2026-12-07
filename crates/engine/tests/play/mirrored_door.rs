//! A building placed mirrored has its door where it is drawn: the pointer finds it there (and not
//! where the plain building's door would be), as for the same building unmirrored. The example's
//! tavern, not square, with its decoration flipped in a scratch copy.

use rustpg2d_engine::building::{Placed, SeenDoor, LIFT};
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

fn pointer(game: &mut Game, pos: Vec2) {
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 3);
}

/// Where on the screen a door's middle, `up` (0 .. 1 of its height) up its wall, is drawn.
fn on_screen(game: &Game, door: &SeenDoor, up: f32) -> Vec2 {
    let ground = door.at - Vec2::splat(up * door.height) * LIFT;
    game.tile_to_screen(ground.x / 32.0 - 0.5, ground.y / 32.0 - 0.5)
}

#[test]
fn a_mirrored_buildings_door_is_where_it_is_drawn() {
    if !crate::common::start("mirrored_door::a_mirrored_buildings_door_is_where_it_is_drawn", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("mirrored_door");
    let root = tmp.join("proj");
    example_copy(&root);
    let project = Project::load(&root).expect("the example loads");
    let mut map = project.load_map("village").expect("the village loads");
    // The tavern: the building whose doorway is the tile 29,12 (its door seen from the south).
    let mut found = None;
    for (k, d) in map.decor.iter().enumerate() {
        let Some(prop) = map.decor_defs.get(d.def as usize).and_then(|id| project.db.prop(id)) else { continue };
        let Some(shape) = &prop.building else { continue };
        let placed = Placed { shape, hitbox: prop.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: d.facing() };
        for door in placed.doors() {
            let inside = door.at - door.out;
            if ((inside.x / 32.0).floor() as i32, (inside.y / 32.0).floor() as i32) == (29, 12) {
                found = Some((k, door, vec2(d.x as f32, d.y as f32), prop.hitbox));
            }
        }
    }
    let (k, plain, feet, hitbox) = found.expect("the tavern's door");
    assert!((hitbox[0] - hitbox[1]).abs() > 16.0, "the tavern is not square: {hitbox:?}");
    map.decor[k].flip = true;
    rustpg2d_engine::map::io::save(&map, &root.join("maps/village.map")).unwrap();
    // Mirrored about the middle of its footprint: x and y swapped.
    let middle = feet - vec2(0.0, hitbox[1] / 2.0);
    let swap = |p: Vec2| middle + vec2(p.y - middle.y, p.x - middle.x);
    let mirrored = SeenDoor { at: swap(plain.at), out: vec2(plain.out.y, plain.out.x), ..plain };

    std::fs::create_dir_all(root.join("saves")).unwrap();
    let save = root.join("saves/mirror.ron");
    std::fs::write(&save, "(flags: [\"intro_seen\"], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"village\", player_pos: (944.0, 560.0), player_facing: Up, hour: 10.0)").unwrap();
    let mut game = Game::new(Project::load(&root).expect("the example loads"), StartOptions { load: Some(save), title: false, ..Default::default() }).expect("the game starts");
    frames(&mut game, 90);
    let at = on_screen(&game, &mirrored, 0.5);
    pointer(&mut game, at);
    let marked = field(&game, "marked");
    assert!(marked.starts_with("door@"), "the pointer on the mirrored door marks it: {marked}");
    // Where the plain door was, the mirrored house's wall is no door (the wall, or the ground, is there).
    let at = on_screen(&game, &plain, 0.5);
    pointer(&mut game, at);
    let at_plain = field(&game, "marked");
    assert!(!at_plain.starts_with("door@"), "the plain door's place is no door on the mirrored house: {at_plain}");
    inject_mouse(None);
}
