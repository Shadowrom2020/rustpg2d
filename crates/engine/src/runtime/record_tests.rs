//! What the record of events keeps (`record.rs`) and what the overlays say (`overlays.rs`), in the room of
//! `screens_tests.rs`: a real game, skipped without a graphics device.

use super::screens_tests::{drawn, room, room_map, tick};
use super::*;
use crate::events::{Cond, Condition, TriggerOn, VarOp};

fn event(on: TriggerOn, actions: Vec<Action>) -> Trigger {
    Trigger { on, once: false, conditions: Vec::new(), actions }
}

/// `CAUSE: ACTION[+|-|...] CHANGE; CHANGE | ACTION…`, a line each event.
fn told(g: &Game) -> Vec<String> {
    g.recorded_events()
        .map(|e| {
            let cause = match &e.cause {
                Cause::Trigger { on, whose, at } => {
                    let whose = match whose {
                        Whose::Placed { map, uid } => format!("{map}#{uid}"),
                        Whose::Definition { kind, def } => format!("{} {def}", kind.label()),
                        Whose::Zone { map, name, .. } => format!("{map}@{name}"),
                        Whose::Map(map) => map.clone(),
                        Whose::Item(item) => format!("item {item}"),
                    };
                    format!("{} of {whose} {at}", on.label())
                }
                Cause::Quest(q) => format!("quest {q}"),
                Cause::Common(c) => format!("common {c}"),
                Cause::Timer(t) => format!("timer {t}"),
                Cause::Game => "game".into(),
            };
            let steps: Vec<String> = e
                .steps
                .iter()
                .map(|s| format!("{}{}{}", s.action.label(), match s.branch { Some(true) => "+", Some(false) => "-", None => "" }, s.changes.iter().map(|c| format!(" [{}]", c.said())).collect::<String>()))
                .collect();
            format!("{cause}{}: {}", if e.from == 0 { "" } else { " (set off)" }, steps.join(" | "))
        })
        .collect()
}

#[test]
fn the_record_says_what_each_event_did() {
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(std::env::var("RUSTPG_GPU_TESTS").map_or(true, |v| v != "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    gfx::time::set_fixed_step(Some(0.05));
    let mut g = room();
    let _in = g.put_in_place();
    let g = &mut g;
    let quest = g.project.db.quests.iter().find(|q| q.stages.len() > 1 && q.steps.is_empty()).or(g.project.db.quests.first()).expect("the example has quests").id.clone();
    let set = |name: &str, value| Action::SetFlag { name: name.into(), value };
    let add = |name: &str, value| Action::SetVar { name: name.into(), op: VarOp::Add, value };
    let mut map = room_map();
    let seller = map.entities.iter().find(|e| e.def == "merchant_f").expect("the merchant").uid;
    map.entities.iter_mut().find(|e| e.uid == seller).unwrap().triggers = vec![
        event(TriggerOn::Sleep, vec![set("slept", true)]),
        event(
            TriggerOn::Interact,
            vec![
                set("gate", true),
                add("coins_found", 3),
                Action::If { conditions: vec![Condition::new(Cond::Flag { name: "gate".into() })], then: vec![Action::GiveItem { item: "potion".into(), count: 2 }], otherwise: Vec::new() },
                set("gate", true),
                Action::Emit { name: "bell".into() },
                Action::SetActive { target: "self".into(), active: false },
            ],
        ),
    ];
    map.triggers = vec![event(TriggerOn::Custom { name: "bell".into() }, vec![Action::Quest { quest: quest.clone(), op: crate::quest::QuestOp::Start, stage: 0 }])];
    map.zones.push(crate::map::Zone { name: "gate".into(), uid: 900, x: 2, y: 5, w: 3, h: 3, triggers: vec![event(TriggerOn::Enter, vec![set("inside", true)])], kind: ZoneKind::Trigger, loot: None, shape: Default::default() });
    g.enter_map(map, Arrival::Pos(vec2(112.0, 208.0)));
    g.map_change.fade = Fade::None;
    tick(g, &[]);

    // Off: nothing is numbered, nothing is kept.
    g.raise(&TriggerOn::Interact, EventOwner::Entity(seller));
    tick(g, &[]);
    assert!(g.world.flag("gate") && g.recorded_events().next().is_none() && g.recorded_changes().next().is_none() && g.dev.record.is_none());

    g.record_events(true);
    tick(g, &[]);
    assert_eq!(told(g), Vec::<String>::new(), "what there was before is no change");
    g.world.story.quests.remove(&quest);
    g.world.set_flag("gate", false);
    let i = g.loaded.entities.iter().position(|e| e.uid == seller).unwrap();
    (g.loaded.entities[i].active, g.loaded.entities[i].hidden) = (true, false);
    let had = g.world.item_count("potion");
    tick(g, &[]);
    // What no event did: known, of no event.
    let gate = g.recorded_changes().find(|c| c.name == "gate").expect("the flag changed").clone();
    assert_eq!((gate.said().as_str(), gate.event), ("flag gate: on -> off", 0));

    g.raise(&TriggerOn::Interact, EventOwner::Entity(seller));
    tick(g, &[]);
    let name = g.recorded_events().next().and_then(|e| e.owner.clone()).expect("whose event it was").1;
    let lines = told(g);
    assert_eq!(
        lines[0],
        format!("Interact of screensroom#{seller} 1: Set flag [flag gate: off -> on] | Set variable [variable coins_found: 3 -> 6] | If+ | Give item [item potion: {had} -> {}] | Set flag | Emit event | Set active [thing {name}: here -> not here]", had + 2),
        "{lines:#?}"
    );
    // The event it raised is one of its own, set off by it.
    assert!(lines[1].starts_with("Custom event of screensroom 0 (set off): Quest [quest ") && lines[1].contains(&format!("[quest {quest}: not started -> stage 0]")), "{lines:#?}");
    let last = g.recorded_changes().find(|c| c.what == What::Quest).expect("the quest's change");
    assert_eq!(last.event, 2 + g.recorded_events().next().unwrap().id - 1);

    // A question's answer comes while the event waits for it: its doing. (Set as the answer would be.)
    g.record_forgotten();
    assert!(g.recorded_events().next().is_none());
    let ask = Action::Choice { speaker: String::new(), text: "?".into(), options: vec!["a".into(), "b".into()], var: "answer".into(), shown_if: Vec::new() };
    g.world.story.vars.remove("answer");
    g.events.runner.push(&[ask, set("asked", true)], &ActionCtx::default());
    tick(g, &[]);
    let id = g.recorded_events().next().expect("it began").id;
    assert_eq!(g.running_events(), [(id, 1)], "it waits, an action left");
    tick(g, &[]);
    g.world.set_var("answer", 1);
    g.world.set_var("other", 1);
    tick(g, &[]);
    g.ui = Ui::default();
    tick(g, &[]);
    assert_eq!(told(g), ["game: Choice [variable answer: 0 -> 1] | Set flag [flag asked: off -> on]"], "one event, though pushed without a name");
    assert!(g.running_events().is_empty());

    // Bounded: an event that goes round and round, and many events.
    g.record_forgotten();
    g.events.runner.push(&vec![add("n", 1); 250], &ActionCtx::default());
    tick(g, &[]);
    let e = g.recorded_events().next().unwrap();
    assert_eq!((e.steps.len(), e.more, g.world.var("n")), (100, 150, 250));
    for k in 0..230 {
        g.fire(GameEvent::Custom { name: "bell".into() }, Source::Map);
        if k % 20 == 0 {
            tick(g, &[]);
        }
    }
    tick(g, &[]);
    assert!(g.recorded_events().count() <= 200);

    // The overlays: none unless asked for; the zones' names with what their events wait for.
    let label = "gate (Trigger): Enter";
    assert!(!drawn(g).iter().any(|t| t == label || t == "screensroom: events of the map"));
    g.set_overlays(Overlays { zones: true, hitboxes: true, spots: true, paths: true, senses: true });
    let words = drawn(g);
    assert!(words.iter().any(|t| t == label) && words.iter().any(|t| t == "screensroom: events of the map") && words.iter().any(|t| t == "Custom event bell"), "{words:?}");
    g.set_overlays(Overlays::default());

    // A new game's events are its own.
    g.reset_world();
    assert!(g.recorded_events().next().is_none() && g.recorded_changes().next().is_none() && g.dev.record.is_some());
}
