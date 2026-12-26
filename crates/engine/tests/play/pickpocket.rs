//! A hand in somebody's pocket outside fights (0.45): `pick_pocket(NAME)` and, sneaking beside someone, E's question. All the
//! coins first, then one thing at a time; the character's *Pocket picked* and *Pocket: caught* triggers; one who caught a hand
//! says so and is on guard; what is taken stays taken in a save. The example's villagers think less of the hero besides (the
//! starter library's `pocket_caught()`). Fast Hands in a fight: `rogue.rs`.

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
    let factions = field(&g, "factions");
    g.seed(39);
    run(&mut g, r#"pick_pocket("Friend")"#, 5);
    assert_eq!((g.world.var("caught"), g.world.var("picked"), g.world.money_cp()), (1, 0, money), "{:?}", g.world.dice.rolls);
    let rolls = g.world.dice.rolls.len();
    run(&mut g, r#"pick_pocket("Friend")"#, 5);
    assert_eq!((g.world.var("caught"), g.world.dice.rolls.len()), (1, rolls), "no second try");
    // The friend says so over the head; no faction thinks otherwise of the hero for it.
    assert_eq!(said(&g), format!("\"Friend:{HANDS_OFF}\""));
    assert_eq!((field(&g, "factions"), g.world.story.standing.len()), (factions, 0));
}

/// The lines over people's heads, as `barks=` says them.
fn said(g: &Game) -> String {
    let status = g.status();
    status.split(" barks=[").nth(1).expect("barks= in the status").split(']').next().unwrap().to_string()
}

const HANDS_OFF: &str = "Hey! Get your hand out of my pocket!";

/// The example's villagers (definitions and scripts as they are): one who catches the hero's hand likes them less, by 15 points
/// of friendship and not under 0; who looks on doesn't, and who knows no friendship only says the game's line.
#[test]
fn a_villager_likes_a_thief_less() {
    if !start("pickpocket::a_villager_likes_a_thief_less", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("pickpocket_friends");
    let mut g = open(
        &tmp,
        "street",
        16,
        (4, 6),
        |m| {
            for (def, name, x, y) in [("villager", "tomas", 5, 6), ("villager_f", "ida", 5, 5), ("villager", "stranger", 3, 6), ("chicken", "hen", 4, 4)] {
                put(m, EntityKind::Character, def, name, x, y);
            }
        },
        |p| {
            let hero = p.config.player.clone();
            for c in p.db.characters.iter_mut().filter(|c| c.id == hero || c.id.starts_with("villager") || c.id == "chicken") {
                let abilities = if c.id == hero { [10, 1, 10, 10, 10, 10] } else { [10, 10, 10, 10, 60, 10] };
                c.stats = Some(StatBlock { abilities: Abilities(abilities), hp: 100, creature_type: if c.id == "chicken" { "beast".into() } else { "humanoid".into() }, ..Default::default() });
                c.behavior = rustpg_engine::defs::Behavior::Static;
            }
        },
    );
    run(&mut g, r#"set_var("friend_tomas", 40); set_var("friend_ida", 40); give_item_to("hen", "coin", 1)"#, 3);
    let friends = |g: &Game| (g.world.var("friend_tomas"), g.world.var("friend_ida"), g.world.var("friend_stranger"));
    run(&mut g, r#"pick_pocket("tomas")"#, 5);
    assert_eq!(friends(&g), (25, 40, 0), "{}", g.status());
    assert!(g.status().contains(r#"friends=["Ida:40", "Tomas:25"]"#), "the People page: {}", g.status());
    assert_eq!(said(&g), format!("\"tomas:{HANDS_OFF}\""), "he alone");
    assert!(text(&g, "dialog_text").contains("I thought better of you"), "{}", text(&g, "dialog_text"));
    frames(&mut g, 60);
    press(&mut g, KeyCode::E);
    frames(&mut g, 5);
    assert_eq!(text(&g, "dialog_text"), "", "said: {}", g.status());

    // Never under 0.
    run(&mut g, r#"set_var("friend_ida", 10); pick_pocket("ida")"#, 5);
    assert_eq!(friends(&g), (25, 0, 0));
    frames(&mut g, 60);
    press(&mut g, KeyCode::E);
    frames(&mut g, 200);
    // Not in the list of friends: only the game's own line.
    run(&mut g, r#"pick_pocket("stranger")"#, 5);
    assert_eq!((friends(&g), said(&g)), ((25, 0, 0), format!("\"stranger:{HANDS_OFF}\"")), "{}", g.status());
    assert!(!g.world.story.vars.contains_key("friend_stranger"));
    // A hen with a coin has no words.
    frames(&mut g, 200);
    let tries = g.world.dice.rolls.len();
    run(&mut g, r#"pick_pocket("hen")"#, 5);
    assert_eq!((g.world.dice.rolls.len(), said(&g)), (tries + 1, String::new()), "{}", g.status());
    // A friendship past five hearts by a script alone: a loss earns no reward, the next gain does.
    run(&mut g, r#"set_var("friend_tomas", 60); set_var("lost", if friend_add("tomas", -8) { 1 } else { 0 })"#, 3);
    assert_eq!((g.world.var("friend_tomas"), g.world.var("lost"), g.world.flag("friend_reward_tomas")), (52, 0, false), "{}", g.status());
    run(&mut g, r#"set_var("won", if friend_add("tomas", 2) { 1 } else { 0 })"#, 3);
    assert_eq!((g.world.var("friend_tomas"), g.world.var("won"), g.world.flag("friend_reward_tomas")), (54, 1, true), "{}", g.status());
}
