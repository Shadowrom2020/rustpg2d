//! A curtain is walked through (0.41, *Interiors*): the store room of the example's dock tavern is
//! closed by a curtain at the east end of the space behind the bar. A click beyond it walks the hero through: the curtain opens as the hero
//! walks into it and falls shut again once the hero is through.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The curtain's state in the `doors` field of the status (`curtain:STATE@13,3`).
fn curtain(game: &Game) -> String {
    let status = game.status();
    let at = status.find("\"curtain:").map(|k| &status[k + 9..]).unwrap_or("");
    at.split('@').next().unwrap_or("").to_string()
}

#[test]
fn a_curtain_opens_for_whoever_walks_into_it_and_falls_shut_behind() {
    if !crate::common::start("curtains::a_curtain_opens_for_whoever_walks_into_it_and_falls_shut_behind", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("curtains");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    let at = vec2(9.0 * 32.0 + 16.0, 3.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("dock_tavern".into()), pos: Some(at), ..Default::default() }).expect("the game starts");
    // (Morning: the innkeeper stands behind the counter west of the way to the curtain.)
    game.set_hour(9.0);
    assert!(until(&mut game, 400, |g| !g.fading()), "the tavern is entered");
    frames(&mut game, 5);
    assert_eq!(curtain(&game), "closed", "doors={}", game.status());
    // A click into the store room, beyond the curtain (tile 13, 3).
    let pos = game.tile_to_screen(15.0, 3.0);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    let mut opened = false;
    for _ in 0..300 {
        frames(&mut game, 1);
        opened |= curtain(&game) == "open";
        if field(&game, "tile") == "(15,3)" && game.order_debug() == "none" {
            break;
        }
    }
    assert_eq!(field(&game, "tile"), "(15,3)", "the hero walks through the curtain: order={} toasts={} marked={}", game.order_debug(), field(&game, "toasts"), field(&game, "marked"));
    assert!(opened, "the curtain opens as the hero walks into it");
    assert!(until(&mut game, 120, |g| curtain(g) == "closed"), "the curtain falls shut behind the hero: doors={}", game.status());
}

/// A curtain opens only for someone stepping into its opening: a character standing just south of
/// one that hangs east-west, the body grazing its cloth, leaves it shut.
#[test]
fn a_curtain_stays_shut_for_someone_who_only_grazes_it() {
    if !crate::common::start("curtains::a_curtain_stays_shut_for_someone_who_only_grazes_it", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("curtains-graze");
    let root = tmp.join("proj");
    example_copy(&root);
    // A second curtain on the tavern's open floor (its opening tile 2, 8), a villager standing just
    // south of it in tile (2, 9), the top of the body over the curtain's line.
    let path = root.join("maps/dock_tavern.map");
    let mut m = rustpg_engine::map::io::load(&path).expect("the dock tavern loads");
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance { name: "side_curtain".into(), ..EntityInstance::new(uid, EntityKind::Prop, "curtain", 2.0 * 32.0 + 16.0, 9.0 * 32.0) });
    let uid = m.alloc_uid();
    m.entities.push(EntityInstance { name: "grazer".into(), behavior: Some(rustpg_engine::defs::Behavior::Static), ..EntityInstance::new(uid, EntityKind::Character, "villager", 2.0 * 32.0 + 16.0, 9.0 * 32.0 + 10.0) });
    rustpg_engine::map::io::save(&m, &path).unwrap();
    let project = Project::load(&root).expect("the example project loads");
    let at = vec2(9.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let mut game = Game::new(project, StartOptions { title: false, map: Some("dock_tavern".into()), pos: Some(at), ..Default::default() }).expect("the game starts");
    game.set_hour(9.0);
    assert!(until(&mut game, 400, |g| !g.fading()), "the tavern is entered");
    frames(&mut game, 30);
    let doors = game.status().split(" doors=").nth(1).unwrap_or_default().split(']').next().unwrap_or_default().to_string();
    assert!(doors.contains("side_curtain:closed@2,8"), "grazed, not walked into: {doors}");
}
