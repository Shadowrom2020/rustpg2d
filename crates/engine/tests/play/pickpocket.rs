//! A hand in somebody's pocket outside fights (0.45): `pick_pocket(NAME)` and, sneaking beside someone, E's question. All the
//! coins first, then one thing at a time; the character's *Pocket picked* and *Pocket: caught* triggers; one who caught a hand
//! is on guard; what is taken stays taken in a save. Fast Hands in a fight: `rogue.rs`.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, start, until, Scratch};
use crate::testroom::{open, press, put, run, text, FRIEND};

/// The hero, quick-fingered or all thumbs, with Friend beside them, who carries 7 coins, 2 apples and wears a guard's things.
fn room(tmp: &Scratch, dex: i32) -> Game {
    open(
        tmp,
        "pocket",
        16,
        (4, 6),
        |m| {
            let uid = put(m, EntityKind::Character, FRIEND, "Friend", 5, 6);
            let e = m.entities.iter_mut().find(|e| e.uid == uid).unwrap();
            for (on, var) in [(TriggerOn::PocketPicked, "picked"), (TriggerOn::PocketNoticed, "caught"), (TriggerOn::Interact, "talked")] {
                e.triggers.push(Trigger { actions: vec![Action::SetVar { name: var.into(), op: rustpg_engine::events::VarOp::Add, value: 1 }], ..Trigger::new(on) });
            }
        },
        |p| {
            let hero = p.config.player.clone();
            let c = p.db.characters.iter_mut().find(|c| c.id == hero).unwrap();
            c.stats = Some(StatBlock { abilities: Abilities([10, dex, 10, 10, 10, 10]), hp: 100, ..Default::default() });
            let f = p.db.characters.iter_mut().find(|c| c.id == FRIEND).unwrap();
            f.stats.as_mut().unwrap().abilities = Abilities([10; 6]);
            f.inventory.clear();
        },
    )
}

#[test]
fn a_pocket_is_picked_or_the_hand_caught() {
    if !start("pickpocket::a_pocket_is_picked_or_the_hand_caught", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pickpocket");
    let mut g = room(&tmp, 40);
    run(&mut g, r#"give_item_to("Friend", "coin", 7); give_item_to("Friend", "apple", 2)"#, 3);
    let (money, apples) = (g.world.money_cp(), g.world.item_count("apple"));
    // Standing upright, E talks; sneaking it asks, and Talk talks.
    run(&mut g, r#"face("player", "right")"#, 3);
    press(&mut g, KeyCode::E);
    frames(&mut g, 5);
    assert_eq!((g.world.var("talked"), field(&g, "dialog_text").as_str()), (1, "\"\""), "{}", g.status());
    press(&mut g, KeyCode::V);
    assert!(field(&g, "sneak").starts_with("on"), "{}", field(&g, "sneak"));
    press(&mut g, KeyCode::E);
    frames(&mut g, 10);
    assert_eq!(text(&g, "dialog_text"), "Friend", "asked: {}", g.status());
    let answer = |g: &mut Game, downs: usize| {
        frames(g, 60);
        for _ in 0..downs {
            press(g, KeyCode::S);
        }
        press(g, KeyCode::E);
        frames(g, 10);
    };
    answer(&mut g, 0);
    assert_eq!(g.world.var("talked"), 2, "Talk: {}", g.status());
    press(&mut g, KeyCode::E);
    answer(&mut g, 1);
    // (Dexterity 40: +15 against a passive Perception of 10.)
    assert_eq!((g.world.var("picked"), g.world.var("caught"), g.world.var("talked")), (1, 0, 2), "{}", g.status());
    assert!(g.world.money_cp() > money, "all seven coins");
    assert_eq!(g.world.item_count("apple"), apples, "nothing else with them");
    let coins = g.world.money_cp();
    // Then one thing at a time, by the script function.
    run(&mut g, r#"pick_pocket("Friend")"#, 5);
    assert_eq!((g.world.item_count("apple"), g.world.money_cp()), (apples + 1, coins));
    // What was taken stays taken in a save.
    g.save_game("theft").expect("saved");
    g.load_game("theft").expect("loaded");
    frames(&mut g, 5);
    assert!(until(&mut g, 300, |g| !g.fading()), "{}", g.status());
    for _ in 0..2 {
        run(&mut g, r#"pick_pocket("Friend")"#, 5);
    }
    assert_eq!((g.world.item_count("apple"), g.world.var("picked")), (apples + 2, 4), "the last apple, then an empty pocket");
    assert!(g.world.var("_pocket_answer") == 0 && !g.world.story.vars.contains_key("_pocket_answer"));

    // All thumbs: caught, and on guard then.
    let tmp = Scratch::new("pickpocket_caught");
    let mut g = room(&tmp, 1);
    run(&mut g, r#"give_item_to("Friend", "coin", 7)"#, 3);
    let money = g.world.money_cp();
    g.seed(39);
    run(&mut g, r#"pick_pocket("Friend")"#, 5);
    assert_eq!((g.world.var("caught"), g.world.var("picked"), g.world.money_cp()), (1, 0, money), "{:?}", g.world.dice.rolls);
    let rolls = g.world.dice.rolls.len();
    run(&mut g, r#"pick_pocket("Friend")"#, 5);
    assert_eq!((g.world.var("caught"), g.world.dice.rolls.len()), (1, rolls), "no second try");
}
