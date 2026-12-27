//! The conditions no event of the example, no test and no playthrough stage used until 0.46 (13 of 31), each asked by an
//! event of one test map before and after what it asks about changes in the game: it says no, then yes, and *not* it the
//! opposite each time. Knocked out is `fight_answers.rs`'s, in the fight that knocks someone out.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::events::{Action, CmpOp, Cond, Condition, VarOp};
use rustpg_engine::runtime::Game;
use rustpg_engine::srd;
use rustpg_engine::state::Sex;

use crate::common::{frames, Scratch};
use crate::testroom::{self, ask, event};

/// The conditions, by a name for the test's messages.
fn asked() -> Vec<(&'static str, Cond)> {
    vec![
        ("sex", Cond::PlayerSex { sex: Sex::Female }),
        ("race", Cond::PlayerRace { race: "elf".into() }),
        ("hp", Cond::PlayerHp { op: CmpOp::Lt, value: 10 }),
        ("skill", Cond::Skill { skill: "stealth".into(), op: CmpOp::Ge, level: 1 }),
        ("spell", Cond::KnowsSpell { spell: "knock".into() }),
        ("poisoned", Cond::HasEffect { kind: srd::Condition::Poisoned }),
        ("any effect", Cond::HasEffect { kind: srd::Condition::Any }),
        ("standing", Cond::FactionStanding { faction: "t_guild".into(), op: CmpOp::Ge, value: 25 }),
        ("timer", Cond::Timer { name: "t_clock".into(), op: CmpOp::Gt, seconds: 0 }),
        ("text", Cond::TextVar { name: "t_word".into(), value: "Rosehill".into(), ignore_case: false }),
        ("text in any case", Cond::TextVar { name: "t_word".into(), value: "ROSEHILL".into(), ignore_case: true }),
        ("check", Cond::CheckPassed { by: 0 }),
        ("check by 10", Cond::CheckPassed { by: 10 }),
        ("attuned", Cond::Attuned { item: "ring-of-protection".into() }),
        ("feat", Cond::HasFeat { feat: "alert".into() }),
    ]
}

/// The names of the conditions that hold now. Every one is asked twice, as it is and negated: never the same answer.
fn holding(game: &mut Game) -> Vec<&'static str> {
    ask(game, r#"emit("look")"#);
    frames(game, 4);
    let mut yes = Vec::new();
    for (k, (name, _)) in asked().into_iter().enumerate() {
        let (is, not) = (game.world.var(&format!("t_is_{k}")), game.world.var(&format!("t_not_{k}")));
        assert_eq!(is + not, 1, "{name}: {is}, negated {not}");
        if is == 1 {
            yes.push(name);
        }
    }
    yes
}

#[test]
fn every_condition_says_no_then_yes() {
    if !crate::common::start("conditions::every_condition_says_no_then_yes", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("conditions");
    let set = |var: String, value| Action::SetVar { name: var, op: VarOp::Set, value };
    let mut game = testroom::open(
        &tmp,
        "condroom",
        16,
        (3, 6),
        |m| {
            let mut looks = Vec::new();
            for (k, (_, cond)) in asked().into_iter().enumerate() {
                for (var, negate) in [(format!("t_is_{k}"), false), (format!("t_not_{k}"), true)] {
                    looks.push(Action::If { conditions: vec![Condition { cond: cond.clone(), negate }], then: vec![set(var.clone(), 1)], otherwise: vec![set(var, 0)] });
                }
            }
            event(m, "look", looks);
        },
        |p| p.config.day_minutes = 0.0,
    );
    let g = &mut game;
    (g.world.person.sex, g.world.person.race) = (Sex::Male, "human".into());
    // (A wizard: only who has Knock on its list learns it.)
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), level: 1, ..Default::default() });
    testroom::hit_points(g, 40, 40);
    assert_eq!(holding(g), Vec::<&str>::new(), "nothing holds at first");

    // One thing after the other changes, and with it its own condition alone.
    g.world.person.sex = Sex::Female;
    assert_eq!(holding(g), ["sex"]);
    g.world.person.sex = Sex::Male;
    g.world.person.race = "elf".into();
    assert_eq!(holding(g), ["race"]);
    // (A subrace counts as its race.)
    (g.world.person.race, g.world.person.race_parent) = ("t_wood_elf".into(), "elf".into());
    assert_eq!(holding(g), ["race"]);
    (g.world.person.race, g.world.person.race_parent) = ("human".into(), String::new());
    g.world.hero.hp = Some(9);
    assert_eq!(holding(g), ["hp"]);
    g.world.hero.hp = Some(10);
    assert_eq!(holding(g), Vec::<&str>::new());

    assert_eq!((ask(g, r#"learn_spell("knock")"#).as_str(), holding(g)), ("", vec!["spell"]));
    g.world.hero.spells.clear();
    assert_eq!(holding(g), Vec::<&str>::new());

    // By script functions, as an event's script does it; each taken back again.
    for (on, off, names) in [
        (r#"set_proficient("stealth", true)"#, r#"set_proficient("stealth", false)"#, vec!["skill"]),
        (r#"apply_condition("player", "poisoned", 0)"#, r#"remove_condition("player", "poisoned")"#, vec!["poisoned", "any effect"]),
        (r#"apply_condition("player", "blinded", 0)"#, r#"remove_condition("player", "blinded")"#, vec!["any effect"]),
        (r#"change_standing("t_guild", 25)"#, r#"change_standing("t_guild", -1)"#, vec!["standing"]),
        (r#"timer_start("t_clock", 60)"#, r#"timer_stop("t_clock")"#, vec!["timer"]),
        (r#"set_text("t_word", " Rosehill ")"#, r#"set_text("t_word", "")"#, vec!["text", "text in any case"]),
        (r#"set_text("t_word", "rosehill")"#, r#"set_text("t_word", "Rose hill")"#, vec!["text in any case"]),
        // (No d20 fails DC -30 or beats DC 60.)
        (r#"check("wis", -30)"#, r#"check("wis", 60)"#, vec!["check", "check by 10"]),
    ] {
        ask(g, on);
        frames(g, 2);
        assert_eq!(holding(g), names, "after {on}");
        ask(g, off);
        frames(g, 2);
        assert_eq!(holding(g), Vec::<&str>::new(), "after {off}");
    }
    // A check passed by less than ten: the plain condition alone.
    let made = g.world.person.abilities;
    g.world.person.abilities = srd::Abilities([10; 6]);
    for _ in 0..200 {
        if ask(g, r#"check("wis", 10)"#) == "true" && g.world.dice.last_check.as_ref().is_some_and(|c| c.margin() < 10) {
            break;
        }
    }
    assert_eq!(holding(g), ["check"]);
    ask(g, r#"check("wis", 60)"#);
    g.world.person.abilities = made;

    // Attuned to a ring in the bag, and no more when it is laid off; a feat, which stays.
    ask(g, r#"give_item("ring-of-protection", 1)"#);
    frames(g, 5);
    assert_eq!(holding(g), Vec::<&str>::new(), "carried, not attuned");
    assert_eq!(ask(g, r#"attune("ring-of-protection")"#), "true");
    assert_eq!(holding(g), ["attuned"]);
    ask(g, r#"end_attunement("ring-of-protection")"#);
    frames(g, 2);
    assert_eq!(holding(g), Vec::<&str>::new());
    ask(g, r#"give_feat("alert")"#);
    frames(g, 5);
    assert_eq!(holding(g), ["feat"]);
}
