//! Sequential action execution with support for blocking actions.

use std::collections::VecDeque;

use super::{Action, Cond, Condition, VarOp};
use crate::character::Who;
use crate::state::WorldState;

/// Context an action runs in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionCtx {
    /// Entity uid that owns the trigger (`"self"` in targets).
    pub owner: Option<u32>,
    /// The item of the *Use item* event that fired the trigger ("" for other events;
    /// `used_item()` in scripts).
    pub item: String,
    /// Who set the event off (0.44, "whoever speaks"): the one who talked, used or opened something, entered a zone,
    /// picked a lock, used an item. Its conditions (*Has item*, *Knows spell*, *Has class*…), *Give item*, *Take item*,
    /// *Heal player*, an *Ability check*, `{speaker}` and the scripts' `has_item()`… mean that one; an event nobody in
    /// particular set off (a timer, a map's start, a quest step) reads the hero, and rolls its checks by the leader.
    /// `None`: nobody in particular; the hero who set it off himself rolls his own checks.
    pub subject: Option<Who>,
    /// The number of the recorded event it belongs to, while the editor's play keeps a record of what events do
    /// (`runtime/record.rs`; 0 = none).
    pub event: u32,
}

impl ActionCtx {
    /// The party member who set the event off, if one did (its runtime uid).
    pub fn member(&self) -> Option<u32> {
        self.subject.and_then(Who::npc)
    }
}

/// Result of a host executing an action.
pub enum Step {
    /// Done, continue with the next action.
    Continue,
    /// Wait until `ActionHost::blocked` returns false.
    Block,
    /// Run these actions next (before the rest of the queue).
    Insert(Vec<(Action, ActionCtx)>),
}

/// Implemented by the game: executes world-specific actions.
pub trait ActionHost {
    fn world(&mut self) -> &mut WorldState;
    fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step;
    /// The runner carries out `action` now (a recorded game notes it, and gives an event nobody named a number in
    /// [`ActionCtx::event`]: the rest of its queue gets it too).
    fn action_begins(&mut self, _action: &Action, _ctx: &mut ActionCtx) {}
    /// … and has: how an *If* or an *Ability check* went, whether the event waits for it.
    fn action_done(&mut self, _ctx: &ActionCtx, _branch: Option<bool>, _waits: bool) {}
    /// Whether the last blocking action is still in progress.
    fn blocked(&mut self) -> bool;
    fn script_condition(&mut self, function: &str, ctx: &ActionCtx) -> bool;
    /// Current state name of a prop (for "Prop state" conditions).
    fn prop_state(&mut self, _target: &str, _ctx: &ActionCtx) -> Option<String> {
        None
    }
    /// "sit" / "lie" / "stand" of a character (or "player") on furniture, "" otherwise.
    fn pose(&mut self, _target: &str, _ctx: &ActionCtx) -> String {
        String::new()
    }
    /// The player's standing with a faction (the saved one, else where it starts).
    fn standing(&mut self, faction: &str) -> i32 {
        self.world().story.standing.get(faction).copied().unwrap_or(0)
    }
    /// Called after `GiveItem`: `count` were added, `lost` didn't fit (for messages and sounds).
    fn item_given(&mut self, _item: &str, _count: u32, _lost: u32) {}
    /// *Give item* of an event: into the bag of whoever set it off ([`ActionCtx::subject`]: a member's, else the hero's
    /// inventory). The game says what an item used gave in one line ("You unpack the Scholar's Pack: 7 items.").
    fn give_event_item(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        match ctx.member() {
            Some(m) => self.give_to_member(m, item, count),
            None => {
                let lost = self.world().give_item(item, count);
                self.item_given(item, count - lost, lost);
            }
        }
    }
    /// *Give item* for the party member `member` who set the event off ([`ActionCtx::subject`]): into its own bag. The
    /// default gives to the hero.
    fn give_to_member(&mut self, _member: u32, item: &str, count: u32) {
        let lost = self.world().give_item(item, count);
        self.item_given(item, count - lost, lost);
    }
    /// *Take item* from party member `member`'s bag. The default takes from the hero.
    fn take_from_member(&mut self, _member: u32, item: &str, count: u32) {
        self.world().take_item(item, count);
    }
    /// A condition read for the party member `member` who set the event off (*Has item*: its bag and gear, *Knows
    /// spell*, *Has class*…): `Some(holds)`, or `None` when the condition is the hero's or the party's whoever acts
    /// (a flag, a quest, the purse). The default reads everything as the hero's.
    fn member_condition(&mut self, _member: u32, _cond: &Cond) -> Option<bool> {
        None
    }
    /// Whether the hero has a class feature or racial trait (*Has feature*).
    fn hero_has_feature(&mut self, _feature: &str) -> bool {
        false
    }
    /// An event's *Ability check* (`save`: a saving throw) by whoever set it off: a member's by its own stat block, the
    /// hero's own, or for an event nobody set off the leader's check (a saving throw: the hero's). Whether it passed.
    fn event_check(&mut self, ctx: &ActionCtx, what: &str, save: bool, dc: i32, mode: crate::srd::Mode) -> bool {
        let w = self.world();
        let rec = match ctx.subject {
            _ if save => w.check(what, dc, mode, true),
            Some(Who::HERO) => w.check(what, dc, mode, false),
            _ => w.lead_check(what, dc, mode),
        };
        rec.is_some_and(|r| r.success == Some(true))
    }
}

enum Waiting {
    None,
    Timer(f32),
    Host,
}

pub struct ActionRunner {
    queue: VecDeque<(Action, ActionCtx)>,
    waiting: Waiting,
    /// The recorded event of the action it waits for ([`ActionCtx::event`]).
    event: u32,
}

impl Default for ActionRunner {
    fn default() -> Self {
        ActionRunner { queue: VecDeque::new(), waiting: Waiting::None, event: 0 }
    }
}

/// Safety valve against triggers that emit each other forever.
const MAX_STEPS_PER_FRAME: usize = 10_000;

impl ActionRunner {
    pub fn push(&mut self, actions: &[Action], ctx: &ActionCtx) {
        self.queue.extend(actions.iter().cloned().map(|a| (a, ctx.clone())));
    }

    /// Adds the queued actions of `other` after this runner's own.
    pub fn append(&mut self, other: ActionRunner) {
        self.queue.extend(other.queue);
    }

    fn push_front(&mut self, items: Vec<(Action, ActionCtx)>) {
        for item in items.into_iter().rev() {
            self.queue.push_front(item);
        }
    }

    /// True while a sequence is running (gameplay input should be paused).
    pub fn busy(&self) -> bool {
        !self.queue.is_empty() || !matches!(self.waiting, Waiting::None)
    }

    /// The recorded events it is busy with, each with the actions it still has to do, the one it waits for first.
    pub fn events(&self) -> Vec<(u32, usize)> {
        let mut out: Vec<(u32, usize)> = if matches!(self.waiting, Waiting::None) || self.event == 0 { Vec::new() } else { vec![(self.event, 0)] };
        for (_, ctx) in self.queue.iter().filter(|(_, c)| c.event != 0) {
            match out.iter_mut().find(|(e, _)| *e == ctx.event) {
                Some((_, left)) => *left += 1,
                None => out.push((ctx.event, 1)),
            }
        }
        out
    }

    pub fn clear(&mut self) {
        self.queue.clear();
        self.waiting = Waiting::None;
    }

    pub fn update(&mut self, host: &mut dyn ActionHost, dt: f32) {
        match &mut self.waiting {
            Waiting::None => {}
            Waiting::Timer(t) => {
                *t -= dt;
                if *t > 0.0 {
                    return;
                }
                self.waiting = Waiting::None;
            }
            Waiting::Host => {
                if host.blocked() {
                    return;
                }
                self.waiting = Waiting::None;
            }
        }

        for _ in 0..MAX_STEPS_PER_FRAME {
            let Some((action, mut ctx)) = self.queue.pop_front() else { return };
            let named = ctx.event;
            host.action_begins(&action, &mut ctx);
            if ctx.event != named {
                // (What was queued with it is the same event.)
                self.queue.iter_mut().take_while(|(_, c)| c.event == named && c.owner == ctx.owner && c.subject == ctx.subject && c.item == ctx.item).for_each(|(_, c)| c.event = ctx.event);
            }
            self.event = ctx.event;
            let mut branch = None;
            match &action {
                Action::Wait { seconds } => self.waiting = Waiting::Timer(*seconds),
                // Switched off: skipped, as if it weren't there.
                Action::Off { .. } => {}
                Action::If { conditions, then, otherwise } => {
                    let met = conditions_met(host, conditions, &ctx);
                    branch = Some(met);
                    let next = if met { then } else { otherwise };
                    self.push_front(next.iter().cloned().map(|a| (a, ctx.clone())).collect());
                }
                // Answers offered only under their conditions: the question asked with those
                // that hold, the answer's own number kept.
                Action::Choice { speaker, text, options, var, shown_if } if !shown_if.is_empty() => {
                    let shown: Vec<usize> = (0..options.len()).filter(|k| shown_if.get(*k).is_none_or(|c| conditions_met(host, c, &ctx))).collect();
                    let asked = Action::choice_of_shown(speaker, text, options, var, &shown);
                    self.push_front(asked.into_iter().map(|a| (a, ctx.clone())).collect());
                }
                Action::Check { what, save, dc, mode, then, otherwise } => {
                    let passed = host.event_check(&ctx, what, *save, *dc, *mode);
                    branch = Some(passed);
                    let next = if passed { then } else { otherwise };
                    self.push_front(next.iter().cloned().map(|a| (a, ctx.clone())).collect());
                }
                Action::Roll { dice, var } => {
                    let w = host.world();
                    if let Some(r) = w.roll_dice(dice) {
                        if !var.trim().is_empty() {
                            w.set_var(var, r.total);
                        }
                    }
                }
                Action::SetFlag { name, value } => host.world().set_flag(name, *value),
                Action::SetVar { name, op, value } => {
                    let w = host.world();
                    let v = match op {
                        VarOp::Set => *value,
                        VarOp::Add => w.var(name) + value,
                    };
                    w.set_var(name, v);
                }
                Action::GiveItem { item, count } => host.give_event_item(&ctx, item, *count),
                Action::TakeItem { item, count } => match ctx.member() {
                    Some(m) => host.take_from_member(m, item, *count),
                    None => {
                        host.world().take_item(item, *count);
                    }
                },
                _ => match host.execute(&action, &ctx) {
                    Step::Continue => {}
                    Step::Block => self.waiting = Waiting::Host,
                    Step::Insert(mut items) => {
                        // (What follows from it is its event's too, but for another one's actions it raised.)
                        items.iter_mut().filter(|(_, c)| c.event == 0).for_each(|(_, c)| c.event = ctx.event);
                        self.push_front(items);
                    }
                },
            }
            let waits = !matches!(self.waiting, Waiting::None);
            host.action_done(&ctx, branch, waits);
            if waits {
                return;
            }
        }
        crate::say!(Events, "action runner hit {MAX_STEPS_PER_FRAME} steps in one frame; possible event loop");
    }
}

/// Evaluates conditions, calling into the host for script conditions.
pub fn conditions_met(host: &mut dyn ActionHost, conds: &[Condition], ctx: &ActionCtx) -> bool {
    conds.iter().all(|c| match &c.cond {
        Cond::Script { function } => host.script_condition(function, ctx) != c.negate,
        Cond::PropState { target, state } => (host.prop_state(target, ctx).as_deref() == Some(state.as_str())) != c.negate,
        Cond::Pose { target, pose } => (host.pose(target, ctx) == *pose) != c.negate,
        Cond::FactionStanding { faction, op, value } => op.apply(host.standing(faction) as i64, *value) != c.negate,
        // (Set off by a party member: what it carries, knows and is, 0.44.)
        cond => match ctx.member().and_then(|m| host.member_condition(m, cond)) {
            Some(holds) => holds != c.negate,
            None if matches!(cond, Cond::HasFeature { .. }) => matches!(cond, Cond::HasFeature { feature } if host.hero_has_feature(feature)) != c.negate,
            None => c.eval(host.world(), &mut |_| false),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Host {
        world: WorldState,
        log: Vec<String>,
        dialog_open: bool,
    }

    impl ActionHost for Host {
        fn world(&mut self) -> &mut WorldState {
            &mut self.world
        }
        fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
            match action {
                Action::Dialog { text, .. } => {
                    self.log.push(format!("dialog:{text}"));
                    self.dialog_open = true;
                    Step::Block
                }
                // (The question answered at once: the shown answer at place `pick`.)
                Action::Choice { options, var, .. } => {
                    self.log.push(format!("ask:{}", options.join("/")));
                    let pick = self.world.var("pick");
                    self.world.set_var(var, pick);
                    Step::Continue
                }
                Action::Emit { name } => {
                    self.log.push(format!("emit:{name}"));
                    Step::Insert(vec![(Action::SetFlag { name: name.clone(), value: true }, ctx.clone())])
                }
                other => {
                    self.log.push(other.label().to_string());
                    Step::Continue
                }
            }
        }
        fn blocked(&mut self) -> bool {
            self.dialog_open
        }
        fn script_condition(&mut self, f: &str, _: &ActionCtx) -> bool {
            f == "yes"
        }
    }

    /// A *Choice*'s answers with conditions: only those whose conditions hold are offered, the
    /// variable gets the answer's own number, and with none left nothing is asked (-1).
    #[test]
    fn a_choices_answers_are_offered_under_their_conditions() {
        let mut host = Host::default();
        let flag = |name: &str| vec![Condition::new(Cond::Flag { name: name.into() })];
        let ask = |shown_if: Vec<Vec<Condition>>| Action::Choice { speaker: String::new(), text: "?".into(), options: vec!["a".into(), "b".into(), "c".into(), "d".into()], var: "v".into(), shown_if };
        let mut r = ActionRunner::default();
        // b only with the flag "good", c only with "evil": a good hero sees a, b, d.
        host.world.set_flag("good", true);
        for (pick, own) in [(0, 0), (1, 1), (2, 3)] {
            host.world.set_var("pick", pick);
            r.push(&[ask(vec![vec![], flag("good"), flag("evil")])], &ActionCtx::default());
            r.update(&mut host, 0.016);
            assert_eq!(host.log.last().unwrap(), "ask:a/b/d");
            assert_eq!(host.world.var("v"), own, "the shown place {pick} is answer {own}");
        }
        // An evil one: a, c, d; the third shown is d (3) again, the second c (2).
        host.world.set_flag("good", false);
        host.world.set_flag("evil", true);
        for (pick, own) in [(1, 2), (2, 3)] {
            host.world.set_var("pick", pick);
            r.push(&[ask(vec![vec![], flag("good"), flag("evil")])], &ActionCtx::default());
            r.update(&mut host, 0.016);
            assert_eq!(host.log.last().unwrap(), "ask:a/c/d");
            assert_eq!(host.world.var("v"), own);
        }
        // Nothing to offer: not asked, -1.
        let n = host.log.len();
        r.push(&[ask(vec![flag("x"), flag("x"), flag("x"), flag("x")])], &ActionCtx::default());
        r.update(&mut host, 0.016);
        assert_eq!(host.log.len(), n, "not asked: {:?}", host.log);
        assert_eq!(host.world.var("v"), -1);
        // The conditions are left out of a file when there are none, and an old one reads.
        let plain = ask(Vec::new());
        assert!(!ron::to_string(&plain).unwrap().contains("shown_if"));
        let old: Action = ron::from_str(r#"Choice(speaker: "", text: "?", options: ["a"], var: "v")"#).unwrap();
        assert!(old.answer_conditions().is_empty());
    }

    /// *Ability check* rolls once, runs its success or failure branch and is remembered for
    /// *Check passed*; *Roll dice* puts its total into a variable.
    #[test]
    fn checks_branch_and_are_remembered() {
        let mut host = Host::default();
        host.world.person.abilities = crate::srd::Abilities([10, 10, 10, 10, 10, 30]);
        host.world.set_proficient("persuasion", true);
        let mut r = ActionRunner::default();
        let check = |dc| Action::Check {
            what: "persuasion".into(),
            save: false,
            dc,
            mode: crate::srd::Mode::Normal,
            then: vec![Action::Emit { name: "won".into() }],
            otherwise: vec![Action::Emit { name: "lost".into() }],
        };
        // CHA 30 (+10) and proficiency (+2): DC 5 always passes, DC 40 never does.
        r.push(&[check(5), Action::Roll { dice: "2d6+CHA".into(), var: "r".into() }], &ActionCtx::default());
        r.update(&mut host, 0.016);
        assert_eq!(host.log, vec!["emit:won"]);
        assert!(Condition::new(Cond::CheckPassed { by: 0 }).eval(&host.world, &mut |_| false));
        assert!((12..=22).contains(&host.world.var("r")), "{}", host.world.var("r"));
        r.push(&[check(40)], &ActionCtx::default());
        r.update(&mut host, 0.016);
        assert_eq!(host.log.last().unwrap(), "emit:lost");
        assert!(!Condition::new(Cond::CheckPassed { by: 0 }).eval(&host.world, &mut |_| false));
        let log: Vec<String> = host.world.dice.rolls.iter().map(|r| r.status()).collect();
        assert_eq!(log.len(), 3, "{log:?}");
        assert!(log[0].starts_with("persuasion:") && log[0].contains(":ok") && log[1].starts_with("2d6"), "{log:?}");
    }

    /// With a party member leading (0.44), *Ability check* rolls with its stat block and the line names it; a saving
    /// throw stays the hero's; so do `passive` and *Proficient in* of a save.
    #[test]
    fn the_leader_makes_ability_checks() {
        let mut host = Host::default();
        host.world.person.abilities = crate::srd::Abilities([1, 1, 1, 1, 1, 1]);
        let block = crate::srd::StatBlock { abilities: crate::srd::Abilities([10, 10, 10, 10, 10, 30]), proficiencies: vec!["persuasion".into()], cr: "20".into(), ..Default::default() };
        host.world.party.leading = Some(crate::state::Leading { name: "Dagny".into(), block, effects: Vec::new() });
        let mut r = ActionRunner::default();
        let check = |save: bool, what: &str| Action::Check {
            what: what.into(),
            save,
            dc: 16,
            mode: crate::srd::Mode::Normal,
            then: vec![Action::Emit { name: "won".into() }],
            otherwise: vec![Action::Emit { name: "lost".into() }],
        };
        // CHA 30 (+10) and proficiency at CR 20 (+6): at least 17; the hero's CHA save at most 15.
        r.push(&[check(false, "persuasion"), check(true, "cha")], &ActionCtx::default());
        r.update(&mut host, 0.016);
        assert_eq!(host.log, vec!["emit:won", "emit:lost"]);
        assert_eq!(host.world.dice.rolls[0].label, "Dagny: Persuasion");
        assert!(!host.world.dice.rolls[1].label.contains("Dagny"), "{:?}", host.world.dice.rolls[1]);
        assert_eq!(host.world.lead_passive("persuasion"), Some(26));
        assert_eq!(host.world.passive("persuasion"), Some(5));
        assert!(host.world.lead_proficient("persuasion") && !host.world.lead_proficient("save:cha"));
        // The hero leads again: the hero's own.
        host.world.hero_leads();
        assert_eq!(host.world.lead_passive("persuasion"), Some(5));
    }

    #[test]
    fn sequencing_blocks_and_branches() {
        let mut host = Host::default();
        let mut r = ActionRunner::default();
        let ctx = ActionCtx::default();
        r.push(
            &[
                Action::GiveItem { item: "key".into(), count: 1 },
                Action::Dialog { speaker: String::new(), text: "one".into() },
                Action::If {
                    conditions: vec![Condition::new(Cond::HasItem { item: "key".into(), count: 1 })],
                    then: vec![Action::Emit { name: "opened".into() }],
                    otherwise: vec![Action::Dialog { speaker: String::new(), text: "locked".into() }],
                },
                Action::Wait { seconds: 1.0 },
                Action::Dialog { speaker: String::new(), text: "two".into() },
            ],
            &ctx,
        );
        r.update(&mut host, 0.016);
        assert_eq!(host.log, vec!["dialog:one"]);
        assert!(r.busy());
        r.update(&mut host, 0.016); // still blocked by dialog
        assert_eq!(host.log.len(), 1);
        host.dialog_open = false;
        r.update(&mut host, 0.016); // runs If -> emit, then hits Wait
        assert_eq!(host.log, vec!["dialog:one", "emit:opened"]);
        assert!(host.world.flag("opened"));
        r.update(&mut host, 0.5);
        assert_eq!(host.log.len(), 2);
        r.update(&mut host, 0.6);
        assert_eq!(host.log.last().unwrap(), "dialog:two");
        host.dialog_open = false;
        r.update(&mut host, 0.016);
        assert!(!r.busy());
        assert_eq!(host.world.item_count("key"), 1);
    }

    #[test]
    fn a_switched_off_action_is_skipped_and_read_back_from_its_file() {
        let mut host = Host::default();
        let mut r = ActionRunner::default();
        let off = Action::Off { action: Box::new(Action::SetFlag { name: "skipped".into(), value: true }) };
        r.push(&[Action::SetFlag { name: "before".into(), value: true }, off.clone(), Action::SetFlag { name: "after".into(), value: true }], &ActionCtx::default());
        r.update(&mut host, 0.0);
        assert!(host.world.flag("before") && host.world.flag("after") && !host.world.flag("skipped"));
        // As a map's RON and a definition's: the action inside it kept as it was; renames reach it.
        let ron = ron::to_string(&off).unwrap();
        assert_eq!(ron::from_str::<Action>(&ron).unwrap(), off);
        let mut named = Vec::new();
        off.walk(&mut |a| named.push(a.label()));
        assert_eq!(named, ["Switched off", "Set flag"]);
    }

    #[test]
    fn script_conditions_use_host() {
        let mut host = Host::default();
        let mut r = ActionRunner::default();
        r.push(
            &[Action::If {
                conditions: vec![Condition::new(Cond::Script { function: "yes".into() })],
                then: vec![Action::SetFlag { name: "a".into(), value: true }],
                otherwise: vec![Action::SetFlag { name: "b".into(), value: true }],
            }],
            &ActionCtx::default(),
        );
        r.update(&mut host, 0.0);
        assert!(host.world.flag("a") && !host.world.flag("b"));
    }

    /// A host that keeps one party member's bag (uid 7) beside the hero's inventory.
    #[derive(Default)]
    struct BagHost {
        inner: Host,
        bag: std::collections::BTreeMap<String, u32>,
    }

    impl ActionHost for BagHost {
        fn world(&mut self) -> &mut WorldState {
            &mut self.inner.world
        }
        fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
            self.inner.execute(action, ctx)
        }
        fn blocked(&mut self) -> bool {
            false
        }
        fn script_condition(&mut self, _: &str, _: &ActionCtx) -> bool {
            false
        }
        fn give_to_member(&mut self, user: u32, item: &str, count: u32) {
            assert_eq!(user, 7);
            *self.bag.entry(item.into()).or_default() += count;
        }
        fn take_from_member(&mut self, user: u32, item: &str, count: u32) {
            assert_eq!(user, 7);
            let n = self.bag.entry(item.into()).or_default();
            *n = n.saturating_sub(count);
        }
        fn member_condition(&mut self, user: u32, cond: &Cond) -> Option<bool> {
            assert_eq!(user, 7);
            match cond {
                Cond::HasItem { item, count } => Some(self.bag.get(item).copied().unwrap_or(0) >= *count),
                _ => None,
            }
        }
    }

    /// An event a party member set off (0.44, `ActionCtx::subject`): *Give item*, *Take item* and *Has item* mean its
    /// own bag, not the hero's; set off by the hero or nobody they are the hero's as before.
    #[test]
    fn a_members_use_gives_and_takes_from_its_own_bag() {
        let mut host = BagHost::default();
        let mut r = ActionRunner::default();
        let acts = [
            Action::GiveItem { item: "torch".into(), count: 3 },
            Action::TakeItem { item: "torch".into(), count: 1 },
            Action::If {
                conditions: vec![Condition::new(Cond::HasItem { item: "torch".into(), count: 2 })],
                then: vec![Action::SetFlag { name: "two".into(), value: true }],
                otherwise: vec![],
            },
        ];
        r.push(&acts, &ActionCtx { subject: Some(Who::of(7)), ..Default::default() });
        r.update(&mut host, 0.0);
        assert_eq!(host.bag.get("torch"), Some(&2));
        assert_eq!(host.inner.world.item_count("torch"), 0, "the hero got nothing");
        assert!(host.inner.world.flag("two"), "Has item counted the member's bag");
        // Set off by nobody: the hero's.
        host.inner.world.set_flag("two", false);
        r.push(&acts, &ActionCtx::default());
        r.update(&mut host, 0.0);
        assert_eq!(host.inner.world.item_count("torch"), 2);
        assert_eq!(host.bag.get("torch"), Some(&2));
        assert!(host.inner.world.flag("two"));
    }
}
