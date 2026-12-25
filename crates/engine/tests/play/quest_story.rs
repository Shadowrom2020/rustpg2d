//! One quest played from the giver's offer mark to its reward (`runtime/quests.rs`, `markers.rs`): declined, then taken, a
//! word with someone, a place to reach, things to gather that lie there only since it began, the reward, and the next quest
//! its giver offers after it. Read from `offers=`, `markers=`, `quests=` and what is said.

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, CmpOp, Cond, Condition, VarOp};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::map::{Zone, ZoneKind};
use rustpg_engine::quest::{QuestDef, QuestOffer, QuestRewards, QuestStep, QuestTarget, RewardItem, StepGoal};
use rustpg_engine::runtime::Game;

use crate::common::{field, frames, Scratch};
use crate::testroom::{self, list as field_list, press, put, run, text, FRIEND};

/// The hero beside `x`, `y`, facing it from below, presses E; every line said, until nobody speaks or a question is asked.
fn talk(g: &mut Game, x: i32, y: i32) -> Vec<String> {
    run(g, &format!(r#"place("player", {x}, {}); face("player", "up")"#, y + 1), 5);
    press(g, KeyCode::E);
    listen(g)
}

fn listen(g: &mut Game) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..10 {
        // (Time for the line to be written out.)
        frames(g, 40);
        if field(g, "dialog") != "true" {
            break;
        }
        said.push(text(g, "dialog_text"));
        if field(g, "dialog_options") != "[]" {
            break;
        }
        press(g, KeyCode::E);
    }
    said
}

/// The answer `k` of the question asked, and what is said after it.
fn answer(g: &mut Game, k: usize) -> Vec<String> {
    for _ in 0..k {
        press(g, KeyCode::Down);
    }
    press(g, KeyCode::E);
    listen(g)
}

fn quest(g: &Game, id: &str) -> String {
    field_list(g, "quests").iter().find_map(|q| q.strip_prefix(&format!("{id}:")).map(Into::into)).unwrap_or_default()
}

#[test]
fn a_quest_is_offered_taken_done_step_by_step_and_rewarded() {
    if !crate::common::start("quest_story::a_quest_is_offered_taken_done_step_by_step_and_rewarded", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("quest_story");
    let mut game = testroom::open(
        &tmp,
        "questroom",
        40,
        (8, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Elder", 8, 3);
            put(m, EntityKind::Character, FRIEND, "Smith", 14, 3);
            for (k, x) in [30, 32].into_iter().enumerate() {
                put(m, EntityKind::Item, "apple", &format!("Apple {k}"), x, 9);
            }
            let uid = m.alloc_uid();
            m.zones.push(Zone { uid, name: "glade".into(), x: 22, y: 4, w: 3, h: 3, kind: ZoneKind::Trigger, triggers: vec![], loot: None, shape: Default::default() });
        },
        |p| {
            p.db.quests.clear();
            let at = |name: &str| QuestTarget { map: "questroom".into(), name: name.into() };
            let note = |what: &str| Action::SetVar { name: what.into(), op: VarOp::Add, value: 1 };
            p.db.quests.push(QuestDef {
                id: "t_apples".into(),
                title: "Apples".into(),
                stages: vec!["Ask the smith".into(), "Go to the glade".into(), "Gather two apples".into(), "Back to the elder".into()],
                giver: "Elder".into(),
                offer: QuestOffer { lines: vec!["I am hungry.".into()], question: "Will you help?".into(), accept: "I will".into(), decline: "Not now".into(), accepted: vec!["Ask the smith.".into()], declined: vec!["A pity.".into()] },
                targets: vec![at("Smith"), at("glade"), QuestTarget::default(), at("Elder")],
                steps: vec![
                    QuestStep { done: StepGoal::Talk { character: "Smith".into(), lines: vec!["Apples lie past the glade.".into()], when: vec![], speaker: String::new() }, giver_line: "The smith knows.".into(), on_start: vec![note("t_began")], on_done: vec![note("t_asked")], ..Default::default() },
                    QuestStep { done: StepGoal::Reach, on_done: vec![note("t_reached")], ..Default::default() },
                    QuestStep { done: StepGoal::Conditions(vec![Condition::new(Cond::HasItem { item: "apple".into(), count: 2 })]), ..Default::default() },
                    QuestStep { done: StepGoal::Talk { character: String::new(), lines: vec!["Thank you.".into()], when: vec![], speaker: String::new() }, on_done: vec![Action::TakeItem { item: "apple".into(), count: 2 }], ..Default::default() },
                ],
                rewards: QuestRewards { items: vec![RewardItem { item: "torch".into(), count: 3 }], actions: vec![note("t_rewarded")] },
                objects: vec![at("Apple 0"), at("Apple 1")],
                ..Default::default()
            });
            p.db.quests.push(QuestDef {
                id: "t_next".into(),
                title: "More".into(),
                stages: vec!["Wait".into()],
                giver: "Elder".into(),
                requires: vec![Condition::new(Cond::Var { name: "t_rewarded".into(), op: CmpOp::Ge, value: 1 })],
                offer: QuestOffer { lines: vec!["There is more.".into()], ..Default::default() },
                ..Default::default()
            });
        },
    );
    let g = &mut game;
    let read = |g: &Game| (field_list(g, "offers").join(" "), field_list(g, "markers").join(" "), quest(g, "t_apples"));
    let shows = |g: &mut Game, offers: &str, markers: &str, stage: &str| {
        // (The offers are looked at every half second.)
        frames(g, 15);
        assert_eq!(read(g), (offers.to_string(), markers.to_string(), stage.to_string()));
    };
    shows(g, "t_apples@Elder", "", "");
    let lies = |g: &Game| ["Apple 0", "Apple 1"].iter().filter(|a| g.named_entity_tile(a).is_some()).count();
    // Turned down, it is offered again; taken, its mark goes to whom to ask.
    assert_eq!(talk(g, 8, 3), ["I am hungry.", "Will you help?"]);
    assert_eq!(answer(g, 1), ["A pity."]);
    shows(g, "t_apples@Elder", "", "");
    assert_eq!((g.world.var("t_began"), talk(g, 8, 3).len()), (0, 2));
    assert_eq!(answer(g, 0), ["Ask the smith."]);
    shows(g, "", "t_apples@14,3", "0:Active");
    assert_eq!(g.world.var("t_began"), 1);
    // Its giver has a word for it meanwhile; the smith's is what counts.
    assert_eq!(talk(g, 8, 3), ["The smith knows."]);
    shows(g, "", "t_apples@14,3", "0:Active");
    assert_eq!(talk(g, 14, 3), ["Apples lie past the glade."]);
    shows(g, "", "t_apples@23,5", "1:Active");
    assert_eq!((g.world.var("t_asked"), g.world.var("t_reached")), (1, 0));
    // There by walking into the zone.
    run(g, r#"place("player", 23, 5)"#, 15);
    shows(g, "", "", "2:Active");
    assert_eq!(g.world.var("t_reached"), 1);
    // The apples, one after the other.
    for (x, stage, marker) in [(30, "2:Active", ""), (32, "3:Active", "t_apples@8,3")] {
        run(g, &format!(r#"place("player", {x}, 10); face("player", "up")"#), 5);
        press(g, KeyCode::E);
        shows(g, "", marker, stage);
    }
    assert_eq!(lies(g), 0, "both taken");
    // Handed in: the apples gone, the reward there, the next one offered; that one starts without a question.
    assert_eq!(talk(g, 8, 3), ["Thank you."]);
    shows(g, "t_next@Elder", "", "3:Completed");
    assert_eq!((g.world.var("t_rewarded"), testroom::ask(g, r#"item_count("apple")"#), testroom::ask(g, r#"item_count("torch")"#)), (1, "0".into(), "3".into()));
    assert_eq!(talk(g, 8, 3), ["There is more."]);
    shows(g, "", "", "3:Completed");
    assert_eq!(quest(g, "t_next"), "0:Active");
}

#[test]
#[ignore = "fault: a target's height is taken off its place on the ground (markers.rs, quest_markers), so its mark hangs beside it"]
fn the_marker_stands_over_the_character_a_quest_leads_to() {
    if !crate::common::start("quest_story::the_marker_stands_over_the_character_a_quest_leads_to", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("quest_marker");
    let mut game = testroom::open(
        &tmp,
        "markroom",
        40,
        (8, 6),
        |m| {
            put(m, EntityKind::Character, FRIEND, "Smith", 12, 6);
        },
        |p| {
            p.db.quests.clear();
            let targets = vec![QuestTarget { map: "markroom".into(), name: "Smith".into() }];
            p.db.quests.push(QuestDef { id: "t_find".into(), title: "Find him".into(), stages: vec!["Go to the smith".into()], targets, ..Default::default() });
        },
    );
    let g = &mut game;
    run(g, r#"start_quest("t_find")"#, 15);
    // (The mark's spot on the ground is his tile; how high it hangs is another number, as a Talk step's.)
    assert_eq!(field_list(g, "markers"), ["t_find@12,6"]);
}
