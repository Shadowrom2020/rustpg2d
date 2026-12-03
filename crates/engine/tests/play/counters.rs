//! A counter someone keeps, by mouse and by key: in the example's tavern and in Tilda's shop the
//! counters are decorations (scenery, no props). The pointer on the counter's tile in front of
//! the keeper marks the keeper, a right-click there walks to the tile in front and talks to them,
//! and E from that tile reaches them across it: one rule (`Game::talked_across`).

use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg2d_engine::runtime::{Arrival, Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The pointer on tile (x, y) for a frame, with the right button pressed or not.
fn pointer(game: &mut Game, x: f32, y: f32, right: bool) {
    let pos = game.tile_to_screen(x, y);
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

/// Whether someone talks to the hero: a dialog or a talking picture is up.
fn talking(game: &Game) -> bool {
    field(game, "dialog") == "true" || field(game, "image") != "-"
}

/// Ends the talk: E while a dialog is up (the first E shows the whole line, the next one goes
/// on), Escape while the keeper's shop it led to is open; at most 30 keys.
fn end_talk(game: &mut Game) {
    let (e, esc) = (key_from_name("e").unwrap(), key_from_name("escape").unwrap());
    for _ in 0..30 {
        let key = if talking(game) {
            e
        } else if field(game, "shop") != "None" {
            esc
        } else {
            return;
        };
        inject(&[key], &[key]);
        frames(game, 1);
        inject(&[], &[]);
        frames(game, 20);
    }
}

#[test]
fn a_counter_someone_keeps_by_mouse_and_by_key() {
    if !crate::common::start("counters::a_counter_someone_keeps_by_mouse_and_by_key", 640, 360, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("counters");
    example_copy(&tmp.join("proj"));
    let root = tmp.join("proj");

    // (Keeper, map, the counter's tile in front of the keeper, the tile in front of it.) One game
    // for both: it starts on the first map as a game started there does (its spawn, its *Map
    // enter* events), and walks into the second one the same way.
    let cases = [("greta", "tavern", (3, 4), (3, 5)), ("tilda", "shop", (6, 4), (6, 5))];
    let start = StartOptions { map: Some(cases[0].1.into()), title: false, ..Default::default() };
    let mut game = Game::new(Project::load(&root).expect("the example loads"), start).expect("the game starts");
    for (k, (keeper, map, counter, front)) in cases.into_iter().enumerate() {
        if k > 0 {
            game.transition(map, Arrival::Spawn(String::new()));
        }
        // (The fade in: input waits for it.)
        frames(&mut game, 90);
        assert_eq!(field(&game, "map"), map);
        // (The world as it is on arriving, for the E below: a talk may change what the next one
        // says, Tilda's first talk is a line, later ones open her shop.)
        let arrived = format!("arrived_{map}");
        game.save_game(&arrived).expect("saved on arriving");
        // The pointer on the counter in front of the keeper marks the keeper.
        pointer(&mut game, counter.0 as f32, counter.1 as f32, false);
        let marked = field(&game, "marked");
        assert!(marked.starts_with(&format!("{keeper}#")), "{map}: the pointer on the counter marks {keeper}, not {marked}");
        // A counter's tile with no one behind it is a tile.
        pointer(&mut game, counter.0 as f32 + 2.0, counter.1 as f32, false);
        assert_eq!(field(&game, "marked"), format!("tile@{},{}", counter.0 + 2, counter.1), "{map}: nobody keeps that part");
        // A right-click on it walks to the tile in front and talks to the keeper across it (within
        // 300 frames).
        pointer(&mut game, counter.0 as f32, counter.1 as f32, true);
        until(&mut game, 300, talking);
        assert_eq!(field(&game, "tile"), format!("({},{})", front.0, front.1), "{map}: in front of the counter");
        assert!(talking(&game), "{map}: {keeper} talks: {}", &game.status()[..300]);
        inject_mouse(None);
        // The talk ended, so E below has to start one of its own.
        end_talk(&mut game);
        assert!(!talking(&game) && field(&game, "shop") == "None", "{map}: the talk with {keeper} ends: dialog={} image={} shop={}", field(&game, "dialog"), field(&game, "image"), field(&game, "shop"));

        // E from in front of the counter, facing it, reaches the keeper too (the same rule). (The
        // world as it was on arriving, the hero put in front as a game started there is: on the
        // same map they are only moved.)
        game.load_game(&arrived).expect("the save on arriving loads");
        frames(&mut game, 90);
        let ts = 32.0;
        game.transition(map, Arrival::Pos(vec2((front.0 as f32 + 0.5) * ts, (front.1 as f32 + 1.0) * ts - 1.0)));
        frames(&mut game, 90);
        let (up, e) = (key_from_name("up").unwrap(), key_from_name("e").unwrap());
        inject(&[up], &[up]);
        frames(&mut game, 3);
        inject(&[], &[]);
        frames(&mut game, 10);
        assert_eq!(field(&game, "tile"), format!("({},{})", front.0, front.1), "{map}: still in front of the counter");
        inject(&[e], &[e]);
        frames(&mut game, 1);
        inject(&[], &[]);
        frames(&mut game, 30);
        assert!(talking(&game), "{map}: E reaches {keeper} across the counter: {}", ["tile", "talk", "shop", "busy", "dialog", "marked", "player"].map(|f| format!("{f}={}", field(&game, f))).join(" "));
        end_talk(&mut game);
    }
}
