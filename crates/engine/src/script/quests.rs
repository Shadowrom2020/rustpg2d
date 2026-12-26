//! Script functions: quests (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    engine.register_fn("quest_stage", with!(ctx, |c, q: &str| c.world.quest(q).map_or(-1, |p| p.stage as i64)));
    // The active quests, newest first (as the journal lists them): #{ id, title, goal, stage }.
    engine.register_fn("quest_log", with!(ctx, |c| {
        let mut active: Vec<(&String, &crate::quest::QuestProgress)> = c.world.story.quests.iter().filter(|(_, p)| p.status == crate::quest::QuestStatus::Active).collect();
        active.sort_by_key(|(_, p)| std::cmp::Reverse(p.order));
        active
            .into_iter()
            .map(|(id, p)| {
                let def = c.quests.iter().find(|(q, ..)| q == id);
                let mut m = rhai::Map::new();
                m.insert("id".into(), id.clone().into());
                m.insert("title".into(), def.map_or(id.clone(), |d| d.1.clone()).into());
                m.insert("goal".into(), def.and_then(|d| d.2.get(p.stage as usize)).cloned().unwrap_or_default().into());
                m.insert("stage".into(), (p.stage as i64).into());
                Dynamic::from_map(m)
            })
            .collect::<rhai::Array>()
    }));
    engine.register_fn("quest_active", with!(ctx, |c, q: &str| c.world.check_quest(q, crate::quest::QuestCheck::Active, 0)));
    engine.register_fn("quest_done", with!(ctx, |c, q: &str| c.world.check_quest(q, crate::quest::QuestCheck::Completed, 0)));
    engine.register_fn("quest_cancelled", with!(ctx, |c, q: &str| c.world.check_quest(q, crate::quest::QuestCheck::Cancelled, 0)));
    {
        use crate::quest::QuestOp;
        let op = |o: QuestOp| move |q: &str| Action::Quest { quest: q.into(), op: o, stage: 0 };
        let (st, adv, done, fail, cancel) = (op(QuestOp::Start), op(QuestOp::Advance), op(QuestOp::Complete), op(QuestOp::Fail), op(QuestOp::Cancel));
        engine.register_fn("start_quest", with!(ctx, |c, q: &str| c.actions.push(st(q))));
        engine.register_fn("advance_quest", with!(ctx, |c, q: &str| c.actions.push(adv(q))));
        engine.register_fn("complete_quest", with!(ctx, |c, q: &str| c.actions.push(done(q))));
        engine.register_fn("fail_quest", with!(ctx, |c, q: &str| c.actions.push(fail(q))));
        engine.register_fn("cancel_quest", with!(ctx, |c, q: &str| c.actions.push(cancel(q))));
    }
    engine.register_fn("set_quest_stage", with!(ctx, |c, q: &str, n: i64| c.actions.push(Action::Quest {
        quest: q.into(),
        op: crate::quest::QuestOp::SetStage,
        stage: n.max(0) as u32
    })));
}
