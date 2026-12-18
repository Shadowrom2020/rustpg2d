//! Clicks inside the example's buildings (0.41, *Interiors*). A thin inner wall cuts only the edge
//! it stands on from route planning, not its row of tiles: a right-click into the shop's east nook
//! or the mill's bedroom walks there through the door, never across the wall (the hero's tiles
//! frame by frame never step over it). The mill's bedroom door is no way out because the front
//! door's mat touches its corner. A right-click on a door two or more tiles off walks there and
//! uses it. In the tavern's kitchen the way to the cellar stair past Greta is free. A door is found
//! by the pointer where its mesh is drawn: with the stone house's bedroom door open, the floor seen
//! through its doorway is floor and the bed beside it is the bed. With the hero before a front
//! door, a right-click on the floor stays inside: only one on the door leaves. A right-click on
//! open floor uses nothing in front: not the chapel's pew beside the tile.

use std::path::Path;

use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A save with the hero's feet at pixel `feet` of `map`, as slot `NAME`; its name.
fn save_px(root: &Path, name: &str, map: &str, feet: (i32, i32), facing: &str) -> String {
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let state = format!(
        "(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"{map}\", player_pos: ({}.0, {}.0), player_facing: {facing}, hour: 12.0)",
        feet.0, feet.1
    );
    std::fs::write(root.join("saves").join(format!("{name}.ron")), state).unwrap();
    name.to_string()
}

/// The game with the hero on tile (x, y) of `map`, a little west of its middle (clear of a thin
/// wall along its east side): one game, a save loaded for each place.
fn stand(game: &mut Option<Game>, root: &Path, map: &str, x: i32, y: i32, facing: &str) {
    stand_px(game, root, map, (x * 32 + 13, y * 32 + 22), facing);
}

/// [`stand`] with the hero's feet at pixel `feet`.
fn stand_px(game: &mut Option<Game>, root: &Path, map: &str, feet: (i32, i32), facing: &str) {
    inject_mouse(None);
    let (x, y) = (feet.0.div_euclid(32), (feet.1 - 1).div_euclid(32));
    let slot = save_px(root, &format!("{map}_{}_{}", feet.0, feet.1), map, feet, facing);
    let game = match game {
        Some(game) => {
            game.load_game(&slot).expect("the save loads");
            game
        }
        None => {
            let start = StartOptions { load: Some(root.join("saves").join(format!("{slot}.ron"))), title: false, ..Default::default() };
            game.insert(Game::new(Project::load(root).expect("the example loads"), start).expect("the game starts"))
        }
    };
    until(game, 120, |g| !g.fading());
    frames(game, 20);
    assert_eq!((field(game, "map"), field(game, "tile")), (map.to_string(), format!("({x},{y})")));
}

/// The pointer on tile (x, y) for a few frames, right-clicking first when `right`.
fn pointer(game: &mut Game, x: i32, y: i32, right: bool) {
    let pos = game.tile_to_screen(x as f32, y as f32);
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

/// Right-clicks tile (x, y) and plays until the walk is over; the tiles the hero stood on, frame by
/// frame (each once).
fn rclick_walk(game: &mut Game, x: i32, y: i32) -> Vec<String> {
    pointer(game, x, y, true);
    inject_mouse(None);
    let mut seen = vec![field(game, "tile")];
    for _ in 0..600 {
        frames(game, 1);
        let t = field(game, "tile");
        if seen.last() != Some(&t) {
            seen.push(t);
        }
        if game.order_debug() == "none" || game.fading() {
            break;
        }
    }
    frames(game, 5);
    seen
}

/// Whether the walk `tiles` steps between columns `a` and `a + 1` on a row of `rows` (across a
/// wall standing there).
fn crosses(tiles: &[String], a: i32, rows: &[i32]) -> bool {
    let parse = |s: &str| -> (i32, i32) {
        let v: Vec<i32> = s.trim_matches(|c| c == '(' || c == ')').split(',').map(|n| n.parse().unwrap()).collect();
        (v[0], v[1])
    };
    tiles.windows(2).any(|w| {
        let (p, q) = (parse(&w[0]), parse(&w[1]));
        p.0.min(q.0) == a && p.0.max(q.0) == a + 1 && (rows.contains(&p.1) || rows.contains(&q.1))
    })
}

#[test]
fn rooms_behind_thin_walls_are_walked_into_by_clicks() {
    if !crate::common::start("interior_clicks::rooms_behind_thin_walls_are_walked_into_by_clicks", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("interior-clicks");
    let root = tmp.join("proj");
    example_copy(&root);
    std::fs::write(root.join("scripts/clicks_test.rhai"), "fn clicks_key() { give_item(\"greta_key\", 1); }\n").unwrap();
    let mut game = None;

    // The shop: the east nook behind the inner wall along column 8's east side (rows 6 and 7), its
    // door on row 8. From the shop's floor into the nook, through the door.
    stand(&mut game, &root, "shop", 6, 7, "Up");
    let g = game.as_mut().unwrap();
    rclick_walk(g, 8, 8);
    assert!(g.status().contains("room_door:open@8,8"), "a right-click on the nook's door opens it: {}", g.status());
    // (10,9), the corner, stands under a barrel now: the walk goes to the tile beside it.
    let walk = rclick_walk(g, 10, 8);
    assert_eq!(field(g, "tile"), "(10,8)", "into the nook: {walk:?}, toasts {}", field(g, "toasts"));
    assert!(!crosses(&walk, 8, &[6, 7]), "not across the inner wall: {walk:?}");
    // The floor beside the inner wall is walked on, and from it the nook is reached only round the
    // wall's end, through the doorway.
    stand(&mut game, &root, "shop", 8, 7, "Right");
    let g = game.as_mut().unwrap();
    let walk = rclick_walk(g, 9, 7);
    assert_eq!(field(g, "tile"), "(9,7)", "to the nook's floor behind the wall: {walk:?}");
    assert!(!crosses(&walk, 8, &[6, 7]), "round the wall, not across it: {walk:?}");

    // The mill: its bedroom (columns 1 to 4, rows 6 to 8) behind the inner wall, the door on
    // column 4's east side at row 6.
    stand(&mut game, &root, "mill", 5, 6, "Left");
    let g = game.as_mut().unwrap();
    let walk = rclick_walk(g, 3, 6);
    assert_eq!((field(g, "map"), field(g, "tile")), ("mill".to_string(), "(3,6)".to_string()), "into the bedroom: {walk:?}");
    // Its door, the front door's mat beside its corner, is no way out: a right-click on it from the
    // mill's floor works the door, the hero stays in the mill.
    stand(&mut game, &root, "mill", 6, 4, "Down");
    let g = game.as_mut().unwrap();
    rclick_walk(g, 4, 6);
    frames(g, 30);
    assert_eq!(field(g, "map"), "mill", "the bedroom door leads into the bedroom, not out");

    // The tavern's upper floor: a right-click on a guest room's door from the stair, seven tiles
    // off, walks there and asks what to do about its lock (0.42: the lock menu); its key opens it.
    stand(&mut game, &root, "tavern_upper", 13, 11, "Up");
    let g = game.as_mut().unwrap();
    g.run_script("clicks_key");
    frames(g, 5);
    rclick_walk(g, 6, 8);
    assert!(field(g, "lock_menu").starts_with("guest_room_2#") && field(g, "lock_menu").contains(":key,"), "the far door is walked to and its lock menu opens: {}", field(g, "lock_menu"));
    let key = g.lock_choice_pos("key").expect("the key's row");
    inject_mouse(Some(MouseInject { pos: key, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(g, 1);
    inject_mouse(Some(MouseInject { pos: key, released: vec![MouseButton::Left], ..Default::default() }));
    frames(g, 1);
    inject_mouse(None);
    assert!(until(g, 30, |g| g.status().contains("guest_room_2:open")), "the key opens it: {}", field(g, "doors"));

    // The tavern's kitchen: the cellar stair in its west end, Greta at her place in the middle; the
    // way past her is free (the keg rack stands at the east end), so a right-click on the stair
    // from the kitchen's door goes down.
    stand(&mut game, &root, "tavern", 7, 3, "Left");
    let g = game.as_mut().unwrap();
    rclick_walk(g, 1, 3);
    assert!(until(g, 300, |g| field(g, "map") == "tavern_cellar"), "down the cellar stair past Greta: tile={} toasts {}", field(g, "tile"), field(g, "toasts"));
    inject_mouse(None);
}

#[test]
fn doors_are_picked_where_they_are_drawn() {
    if !crate::common::start("interior_clicks::doors_are_picked_where_they_are_drawn", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("interior-doors");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut game = None;

    // The stone house: the hero before the bedroom door (column 3's east side, row 4), which opens.
    stand(&mut game, &root, "stone_house", 4, 4, "Left");
    let g = game.as_mut().unwrap();
    pointer(g, 3, 4, true);
    frames(g, 30);
    assert!(g.status().contains("room_door:open@3,4"), "the door opens: {}", g.status());
    // Through the open doorway: the floor there, and the bed beside it, not the door.
    pointer(g, 2, 4, false);
    // (The open door's model arrives from a thread.)
    until(g, 300, |g| field(g, "marked") == "tile@2,4");
    assert_eq!(field(g, "marked"), "tile@2,4", "the floor seen through the open doorway");
    pointer(g, 1, 3, false);
    assert!(field(g, "marked").starts_with("stone_house_bed#"), "the bed beside the doorway: {}", field(g, "marked"));
    // A right-click on the bedroom's floor walks in.
    let walk = rclick_walk(g, 1, 2);
    assert_eq!(field(g, "tile"), "(1,2)", "into the bedroom: {walk:?}");
    assert!(g.status().contains("room_door:open@3,4"), "the door stays open");

    // The shop's front door: the hero on the tile before it, where the way in from the village
    // puts them. A right-click on the floor beside it (a candle stand there) or on that tile itself
    // stays in the shop (open floor: walked to, nothing else); one on the door's tile leaves by it.
    // (The feet where the spawn puts them: at the foot of its tile, `Zone::arrival_point`.)
    let mat = (6 * 32 + 16, 9 * 32 - 1);
    stand_px(&mut game, &root, "shop", mat, "Down");
    let g = game.as_mut().unwrap();
    rclick_walk(g, 7, 8);
    frames(g, 30);
    assert_eq!(field(g, "map"), "shop", "a right-click beside it stays inside");
    stand_px(&mut game, &root, "shop", mat, "Down");
    let g = game.as_mut().unwrap();
    rclick_walk(g, 6, 8);
    frames(g, 30);
    assert_eq!(field(g, "map"), "shop", "a right-click on the floor the hero stands on stays inside");
    rclick_walk(g, 6, 9);
    assert!(until(g, 300, |g| field(g, "map") == "village"), "a right-click on the door's tile leaves by it: tile={}", field(g, "tile"));

    // The chapel: a right-click on the open floor beside a pew walks there; the hero, facing the
    // pew on arriving, doesn't sit down on it.
    stand(&mut game, &root, "chapel", 5, 8, "Right");
    let g = game.as_mut().unwrap();
    let walk = rclick_walk(g, 7, 8);
    frames(g, 30);
    assert_eq!(field(g, "tile"), "(7,8)", "on the floor, not seated on the pew: {walk:?}");
    inject_mouse(None);
}
