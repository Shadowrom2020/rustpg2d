//! Things of a map used and struck (`runtime/objects.rs`), and an animation played over them (`runtime/animations.rs`): a
//! lever thrown unlocks a door and thrown back locks it; a sign says what is written on it where it stands; a crate struck
//! by hand loses hit points until it breaks and its *Defeated* event runs; a blow under a door's threshold does nothing, one
//! over it opens it; a played animation runs for its length, on a place and on a character it follows.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, list, press, put, run, text, FRIEND};

/// The room: the hero at 3,6; a lever *lever* at 8,6 and the *door* it works at 8,2; a *sign* at 12,6, another without words at
/// 12,9; a crate *box* at 16,6; *Anna*, friendly, at 20,6.
fn room(tmp: &Scratch) -> Game {
    let mut game = testroom::open(
        tmp,
        "thingroom",
        26,
        (3, 6),
        |m| {
            let lever = put(m, EntityKind::Prop, "lever", "lever", 8, 6);
            put(m, EntityKind::Prop, "front_door", "door", 8, 2);
            let sign = put(m, EntityKind::Prop, "sign", "sign", 12, 6);
            put(m, EntityKind::Prop, "sign", "bare", 12, 9);
            let crate_ = put(m, EntityKind::Prop, "crate", "box", 16, 6);
            put(m, EntityKind::Character, FRIEND, "Anna", 20, 6);
            let throw = |state: &str, locked: bool| vec![Action::SetState { target: "self".into(), state: state.into() }, Action::SetLocked { target: "door".into(), locked }];
            let is_on = Condition { cond: Cond::PropState { target: "self".into(), state: "on".into() }, negate: false };
            let thrown = Trigger { actions: vec![Action::If { conditions: vec![is_on], then: throw("off", true), otherwise: throw("on", false) }], ..Trigger::new(TriggerOn::Interact) };
            for e in &mut m.entities {
                if e.uid == lever {
                    e.triggers.push(thrown.clone());
                } else if e.uid == sign {
                    e.text = "To the mill".into();
                } else if e.uid == crate_ {
                    e.triggers.push(Trigger { actions: vec![Action::SetVar { name: "t_broken".into(), op: VarOp::Add, value: 1 }], ..Trigger::new(TriggerOn::Defeat) });
                }
            }
        },
        |p| {
            p.config.day_minutes = 0.0;
            let lock = p.db.prop("locked_chest").unwrap().lock.clone();
            let door = p.db.props.iter_mut().find(|d| d.id == "front_door").unwrap();
            door.lock = lock;
            assert_eq!(door.object.as_ref().map(|o| o.threshold), Some(5));
        },
    );
    // (Strength 30: +10 meets a crate's armour class but on a one.)
    game.world.person.abilities = Abilities([30, 10, 10, 10, 10, 10]);
    testroom::hit_points(&mut game, 40, 40);
    game
}

/// The hero stands left of tile `x`, `y` and looks at it.
fn before(g: &mut Game, x: i32, y: i32) {
    run(g, &format!(r#"place("player", {}, {y})"#, x - 1), 3);
    run(g, r#"face("player", "right")"#, 3);
}

#[test]
fn a_lever_a_sign_and_a_crate_do_what_they_are_for() {
    if !crate::common::start("things_used::a_lever_a_sign_and_a_crate_do_what_they_are_for", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("things_used");
    let mut game = room(&tmp);
    let g = &mut game;

    // The lever, thrown there and back.
    before(g, 8, 6);
    for (state, locked) in [("on", "false"), ("off", "true"), ("on", "false")] {
        press(g, KeyCode::E);
        frames(g, 5);
        // (A prop in its first state isn't listed.)
        assert_eq!(list(g, "props").contains(&"lever:on@8,6".to_string()), state == "on", "{:?}", list(g, "props"));
        assert_eq!(ask(g, r#"is_locked("door")"#), locked, "the lever is {state}");
    }

    // The sign's own words; the one without any says nothing.
    before(g, 12, 6);
    press(g, KeyCode::E);
    assert!(until(g, 60, |g| field(g, "dialog") == "true"), "{}", g.status());
    frames(g, 40);
    assert_eq!(text(g, "dialog_text"), "To the mill");
    press(g, KeyCode::E);
    frames(g, 5);
    before(g, 12, 9);
    press(g, KeyCode::E);
    frames(g, 10);
    assert_eq!(field(g, "dialog"), "false");

    // The crate, by hand (1 + 10 a hit, three hit points): one blow that hits breaks it, and its event runs once.
    before(g, 16, 6);
    assert_eq!(list(g, "objects"), Vec::<String>::new());
    for _ in 0..8 {
        press(g, KeyCode::X);
        frames(g, 30);
        if g.world.var("t_broken") == 1 {
            break;
        }
    }
    assert_eq!((list(g, "objects"), g.world.var("t_broken")), (vec!["box:0/3@16,6".to_string()], 1));
    assert!(list(g, "props").iter().any(|p| p == "crate:broken@16,6"), "{:?}", list(g, "props"));
    press(g, KeyCode::X);
    frames(g, 30);
    run(g, r#"damage_prop("box", 50)"#, 5);
    assert_eq!(g.world.var("t_broken"), 1, "a broken thing breaks no more");

    // The door: poison does it nothing, nor a blow under its threshold; one over it takes hit points, the rest breaks it.
    run(g, r#"set_locked("door", true)"#, 5);
    run(g, r#"damage_prop("door", 60, "poison")"#, 3);
    run(g, r#"damage_prop("door", 4)"#, 3);
    assert!(!list(g, "objects").iter().any(|o| o.starts_with("door:")), "{:?}", list(g, "objects"));
    run(g, r#"damage_prop("door", 6)"#, 3);
    let door = list(g, "objects").into_iter().find(|o| o.starts_with("door:")).expect("it is dented");
    let (left, whole) = door["door:".len()..].split('@').next().unwrap().split_once('/').map(|(a, b)| (a.parse::<i32>().unwrap(), b.parse::<i32>().unwrap())).unwrap();
    assert_eq!(left, whole - 6);
    run(g, &format!(r#"damage_prop("door", {whole}, "fire")"#), 5);
    assert_eq!(ask(g, r#"is_locked("door")"#), "false", "its lock went with it");
}

#[test]
fn a_played_animation_runs_its_length_where_it_was_played() {
    if !crate::common::start("things_used::a_played_animation_runs_its_length_where_it_was_played", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("things_anim");
    let mut game = room(&tmp);
    let g = &mut game;
    let playing = |g: &Game| list(g, "fx").into_iter().filter(|f| f.starts_with("anim:")).collect::<Vec<_>>();
    assert!(playing(g).is_empty());
    run(g, r#"effect("slash", 10, 4)"#, 1);
    let fx = playing(g);
    assert_eq!(fx.len(), 1, "{fx:?}");
    assert!(fx[0].starts_with("anim:slash@10.0,4.0:"), "{fx:?}");
    let age = |f: &str| f.rsplit(':').next().unwrap().parse::<f32>().unwrap();
    let first = age(&fx[0]);
    frames(g, 1);
    let then = age(&playing(g)[0]);
    assert!((then - first - 0.05).abs() < 0.011, "a frame older: {first} {then}");
    assert!(until(g, 60, |g| playing(g).is_empty()), "over: {:?}", playing(g));
    // An animation there is not: said, nothing played.
    run(g, r#"effect("t_none", 10, 4)"#, 2);
    assert!(playing(g).is_empty());
}
