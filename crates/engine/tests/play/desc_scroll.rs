//! A long description scrolls in its box instead of being cut (`runtime::ui::Scrolls`, since 0.42):
//! the character window's details panel shows the Oil flask's with a scroll bar; the wheel over the
//! panel, Page Down and dragging the bar's thumb reach its last line; another item starts at the
//! top, and a short description shows no bar. The Spells tab's description scrolls the same way,
//! and the wheel over it leaves the spell list's selection alone.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, Scratch};

fn press(game: &mut Game, name: &str) {
    let key = key_from_name(name).unwrap_or_else(|| panic!("no key {name}"));
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The pointer at `pos` for a frame with `wheel`, then resting there.
fn wheel_at(game: &mut Game, pos: Vec2, wheel: f32) {
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, wheel, ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// A left click at `pos`.
fn click(game: &mut Game, pos: Vec2) {
    let l = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![l], down: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// A drag with the left button from `a` to `b`.
fn drag(game: &mut Game, a: Vec2, b: Vec2) {
    let l = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() }));
    frames(game, 1);
    for k in 1..=6 {
        inject_mouse(Some(MouseInject { pos: a.lerp(b, k as f32 / 6.0), down: vec![l], ..Default::default() }));
        frames(game, 1);
    }
    inject_mouse(Some(MouseInject { pos: b, released: vec![l], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos: b, ..Default::default() }));
    frames(game, 2);
}

/// The Spells tab's list selection (`skills=`'s `listsel=`).
fn listsel(game: &Game) -> String {
    let s = game.status();
    let at = s.find("listsel=").expect("listsel= in the status");
    s[at..].split([' ', '}']).next().unwrap_or_default().to_string()
}

/// `desc_scroll=`'s box `name`: (the first line shown, the last it can be); `None` without a bar.
fn scrolled(game: &Game, name: &str) -> Option<(usize, usize)> {
    let f = field(game, "desc_scroll");
    let part = f.split(',').find_map(|p| p.strip_prefix(&format!("{name}:")))?;
    let (top, max) = part.split_once('/')?;
    Some((top.parse().ok()?, max.parse().ok()?))
}

#[test]
fn long_descriptions_scroll_in_their_boxes() {
    if !crate::common::start("desc_scroll::long_descriptions_scroll_in_their_boxes", 640, 360, 1.0 / 30.0) {
        return;
    }
    let tmp = Scratch::new("desc_scroll");
    example_copy(&tmp.join("proj"));
    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    // (The house starts no story; the developer console gives the items.)
    let mut game = Game::new(project, StartOptions { title: false, dev: true, map: Some("house".into()), spawn: Some("start".into()), ..Default::default() }).expect("the game starts");
    frames(&mut game, 30);
    game.console_command("give oil-flask 1");
    game.console_command("give bread 1");
    frames(&mut game, 5);
    press(&mut game, "i");
    frames(&mut game, 3);

    // The Oil flask (slot 0, selected as the window opens): a bar, at the top.
    let (top, max) = scrolled(&game, "item").unwrap_or_else(|| panic!("the oil's description has a scroll bar: {}", game.status()));
    assert_eq!(top, 0, "it starts at the top");
    assert!(max >= 2, "a long text: {max} lines hidden");
    // The wheel over the panel: a line down.
    let panel = game.desc_panel_pos("item").expect("the details panel is on screen");
    wheel_at(&mut game, panel, -1.0);
    assert_eq!(scrolled(&game, "item"), Some((1, max)), "the wheel scrolls a line");
    // Page Down until the end: the last line is reached, and it stops there.
    for _ in 0..max + 2 {
        press(&mut game, "pagedown");
    }
    assert_eq!(scrolled(&game, "item"), Some((max, max)), "Page Down reaches the last line");
    press(&mut game, "pageup");
    assert!(scrolled(&game, "item").is_some_and(|(t, _)| t < max), "Page Up goes back");
    // The thumb dragged to the top, then to the end.
    let (a, b) = game.desc_thumb_drag("item", 0.0).expect("a thumb");
    drag(&mut game, a, b);
    assert_eq!(scrolled(&game, "item"), Some((0, max)), "dragged to the top");
    let (a, b) = game.desc_thumb_drag("item", 1.0).expect("a thumb");
    drag(&mut game, a, b);
    assert_eq!(scrolled(&game, "item"), Some((max, max)), "dragged to the end");

    // Bread: a short text, no bar.
    let bread = game.slot_screen_pos("player", 1).expect("slot 1");
    click(&mut game, bread);
    assert_eq!(scrolled(&game, "item"), None, "a short text has no bar: {}", field(&game, "desc_scroll"));
    // Back to the oil: from the top again.
    let oil = game.slot_screen_pos("player", 0).expect("slot 0");
    click(&mut game, oil);
    assert_eq!(scrolled(&game, "item"), Some((0, max)), "another item, then the oil again: from the top");
    press(&mut game, "escape");
    frames(&mut game, 3);
    assert_eq!(field(&game, "desc_scroll"), "-", "nothing scrolls once the window is closed");

    // The Spells tab: Find Familiar's long description scrolls; the wheel over it doesn't move the list.
    game.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    assert!(game.learn_spell("find-familiar"), "the wizard learns Find Familiar");
    frames(&mut game, 3);
    press(&mut game, "l");
    frames(&mut game, 3);
    let spell = (0..12).find_map(|_| {
        let s = scrolled(&game, "spell");
        if s.is_none() {
            press(&mut game, "down");
        }
        s
    });
    let (top, max) = spell.unwrap_or_else(|| panic!("a spell with a scroll bar on the Spells tab: {}", game.status()));
    assert_eq!(top, 0);
    let list = listsel(&game);
    let panel = game.desc_panel_pos("spell").expect("the description's box");
    wheel_at(&mut game, panel, -1.0);
    assert_eq!(scrolled(&game, "spell"), Some((1, max)), "the wheel scrolls the description");
    assert_eq!(listsel(&game), list, "and leaves the list's selection alone");
}
