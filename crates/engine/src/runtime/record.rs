//! What events did, kept while the editor's Play tab asks for it ([`Game::record_events`]) and never else: each event that
//! ran with whose it is, its actions one by one and what each changed (a flag set, a variable, a quest's step, an item
//! given), and for every flag, variable and quest the last change of all, with the event it came from. Only looked at:
//! nothing here can take a change back. The oldest events go once there are [`EVENTS`] of them.
//!
//! What an action did is read off the world before and after it (`Seen`): so what a script function, a hook or a quest's
//! reward changes is found like what *Set flag* does. What changed between two actions was no event's doing (the player, a
//! fight, the editor's State panel), but for what an action that waits was asked for (a *Choice*'s answer).

use std::collections::{BTreeMap, VecDeque};

use super::firing::EventAt;
use super::Game;
use crate::entity::EntityKind;
use crate::events::runner::ActionCtx;
use crate::events::{Action, TriggerOn};
use crate::inventory::ItemStack;
use crate::quest::{QuestProgress, QuestStatus};
use crate::state::{Equipment, WorldState};

/// The events kept: the newest.
const EVENTS: usize = 200;
/// The actions kept of one event (one that goes round and round): its first ones; the rest is counted.
const STEPS: usize = 100;

/// Where an event that ran is written down.
#[derive(Clone, Debug, PartialEq)]
pub enum Cause {
    /// An event of a list of events, by what it waited for.
    Trigger { on: TriggerOn, whose: Whose, at: usize },
    /// A quest described in the quest editor: offered, talked about, a step done.
    Quest(String),
    /// A common event that runs by itself (one that is called is part of its caller).
    Common(String),
    /// A timer that ran out.
    Timer(String),
    /// Something else of the game: a script's hook, a spell's or a window's function, a question the game asks.
    Game,
}

/// Whose list of events a trigger is in.
#[derive(Clone, Debug, PartialEq)]
pub enum Whose {
    /// A placed character, prop or item: its map and number.
    Placed { map: String, uid: u32 },
    Definition { kind: EntityKind, def: String },
    Zone { map: String, uid: u32, name: String },
    Map(String),
    /// An item's *on use*.
    Item(String),
}

/// An event that ran.
#[derive(Clone, Debug)]
pub struct Event {
    /// Its number, counted from 1.
    pub id: u32,
    pub cause: Cause,
    /// The thing it belonged to while it ran, "self" of its actions: its number and name.
    pub owner: Option<(u32, String)>,
    pub map: String,
    /// The game's play time when it began, in seconds.
    pub at: f64,
    pub steps: Vec<Did>,
    /// Actions it did after those kept.
    pub more: u32,
    /// The event whose action set this one off (0 = none).
    pub from: u32,
    /// How often it ran, for a common event that goes round and round (only its last round is kept).
    pub times: u32,
}

/// An action of an event, and what it did.
#[derive(Clone, Debug)]
pub struct Did {
    pub action: Action,
    /// An *If* or an *Ability check*: whether it held.
    pub branch: Option<bool>,
    /// The event waited for it (a line read, a walk).
    pub waits: bool,
    pub changes: Vec<Change>,
}

/// What a change is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    Flag,
    Variable,
    Text,
    Quest,
    Item,
    Money,
    Experience,
    HitPoints,
    Standing,
    Party,
    Map,
    Clock,
    /// A character, prop or item of the map: shown or hidden, a prop's state.
    Thing,
}

impl What {
    pub fn label(self) -> &'static str {
        match self {
            What::Flag => "flag",
            What::Variable => "variable",
            What::Text => "text",
            What::Quest => "quest",
            What::Item => "item",
            What::Money => "coins",
            What::Experience => "experience",
            What::HitPoints => "hit points",
            What::Standing => "standing",
            What::Party => "party",
            What::Map => "map",
            What::Clock => "clock",
            What::Thing => "thing",
        }
    }
}

/// One thing that changed: `flag gate_open: off -> on`.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub what: What,
    /// The flag's, the variable's… ("" for what there is one of: the coins, the hero's hit points).
    pub name: String,
    pub from: String,
    pub to: String,
    /// When, on the record's own clock ([`Game::recorded_clock`]).
    pub when: f64,
    /// The event it came from (0 = no event's doing).
    pub event: u32,
}

impl Change {
    /// `flag gate_open: off -> on`.
    pub fn said(&self) -> String {
        let name = if self.name.is_empty() { String::new() } else { format!(" {}", self.name) };
        format!("{}{name}: {} -> {}", self.what.label(), self.from, self.to)
    }
}

/// What of the world is watched, as it was when last looked at. Compared as it stands first, so that a frame in which
/// nothing changed makes nothing.
#[derive(Clone, Default)]
struct Seen {
    flags: std::collections::BTreeSet<String>,
    vars: BTreeMap<String, i64>,
    texts: BTreeMap<String, String>,
    quests: BTreeMap<String, QuestProgress>,
    standing: BTreeMap<String, i32>,
    /// The hero's things, then each member's (its name).
    bags: Vec<(String, Vec<Option<ItemStack>>, Equipment)>,
    money: u32,
    xp: u64,
    hp: Option<i32>,
    map: String,
    day: u32,
    hour: f32,
}

/// How many of each item `bag` holds and wears.
fn counted((_, slots, worn): &(String, Vec<Option<ItemStack>>, Equipment)) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for s in slots.iter().flatten().filter(|s| s.count > 0) {
        *out.entry(s.item.clone()).or_insert(0) += s.count;
    }
    for slot in crate::defs::EquipSlot::ALL {
        if let Some(item) = worn.item(slot) {
            *out.entry(item.to_string()).or_insert(0) += 1;
        }
    }
    out
}

/// How a quest stands, as a change of it says it: `not started`, `stage 1`, `done`.
pub fn quest_said(q: Option<&QuestProgress>) -> String {
    match q {
        None => "not started".into(),
        Some(q) => match q.status {
            QuestStatus::Active => format!("stage {}", q.stage),
            QuestStatus::Completed => "done".into(),
            QuestStatus::Failed => "failed".into(),
            QuestStatus::Cancelled => "cancelled".into(),
        },
    }
}

/// The entries of two lists by name that differ: name, before, after.
fn differing<V: PartialEq + Clone>(before: &BTreeMap<String, V>, now: &BTreeMap<String, V>, said: impl Fn(Option<&V>) -> String) -> Vec<(String, String, String)> {
    if before == now {
        return Vec::new();
    }
    let gone = before.keys().filter(|k| !now.contains_key(*k));
    now.keys().chain(gone).filter(|k| before.get(*k) != now.get(*k)).map(|k| (k.clone(), said(before.get(k)), said(now.get(k)))).collect()
}

impl Seen {
    /// What of `w` is other than it was, which this then is. (`clock`: the hour too, which else runs by itself.)
    fn look(&mut self, w: &WorldState, clock: bool) -> Vec<(What, String, String, String)> {
        let mut out = Vec::new();
        let story = &w.story;
        if self.flags != story.flags {
            let said = |on: bool| if on { "on" } else { "off" }.to_string();
            out.extend(self.flags.symmetric_difference(&story.flags).map(|f| (What::Flag, f.clone(), said(self.flags.contains(f)), said(story.flags.contains(f)))));
            self.flags = story.flags.clone();
        }
        let mut list = |what: What, d: Vec<(String, String, String)>| {
            let any = !d.is_empty();
            // (What reads the same is no change: a variable first set to 0, a quest's place in the journal.)
            out.extend(d.into_iter().filter(|(_, a, b)| a != b).map(|(n, a, b)| (what, n, a, b)));
            any
        };
        // (A variable never set counts as 0.)
        if list(What::Variable, differing(&self.vars, &story.vars, |v| v.copied().unwrap_or(0).to_string())) {
            self.vars = story.vars.clone();
        }
        if list(What::Text, differing(&self.texts, &story.texts, |v| format!("\"{}\"", v.map_or("", String::as_str)))) {
            self.texts = story.texts.clone();
        }
        if self.quests != story.quests {
            list(What::Quest, differing(&self.quests, &story.quests, quest_said));
            self.quests = story.quests.clone();
        }
        if list(What::Standing, differing(&self.standing, &story.standing, |v| v.map_or("as at the start".into(), i32::to_string))) {
            self.standing = story.standing.clone();
        }
        let members = &w.party.members;
        let same = self.bags.len() == members.len() + 1
            && self.bags[0].1 == w.hero.inventory.slots
            && self.bags[0].2 == w.hero.equipment
            && self.bags[1..].iter().zip(members).all(|(b, m)| b.0 == m.name && b.1 == m.sheet.inventory.slots && b.2 == m.sheet.equipment);
        if !same {
            let hero = (String::new(), w.hero.inventory.slots.clone(), w.hero.equipment.clone());
            let bags: Vec<_> = std::iter::once(hero).chain(members.iter().map(|m| (m.name.clone(), m.sheet.inventory.slots.clone(), m.sheet.equipment.clone()))).collect();
            for (k, b) in bags.iter().enumerate() {
                // (One who just joined brings its things: no change of theirs.)
                let Some(was) = (if k == 0 { self.bags.first() } else { self.bags.iter().skip(1).find(|o| o.0 == b.0) }) else { continue };
                let whose = if b.0.is_empty() { String::new() } else { format!(" ({})", b.0) };
                let d = differing(&counted(was), &counted(b), |n| n.copied().unwrap_or(0).to_string());
                list(What::Item, d.into_iter().map(|(n, x, y)| (format!("{n}{whose}"), x, y)).collect());
            }
            let names = |b: &[(String, Vec<Option<ItemStack>>, Equipment)]| b.iter().skip(1).map(|b| b.0.clone()).collect::<Vec<_>>();
            let (was, now) = (names(&self.bags), names(&bags));
            for n in now.iter().filter(|n| !was.contains(n)) {
                list(What::Party, vec![(n.clone(), "not in it".into(), "in it".into())]);
            }
            for n in was.iter().filter(|n| !now.contains(n)) {
                list(What::Party, vec![(n.clone(), "in it".into(), "not in it".into())]);
            }
            self.bags = bags;
        }
        let one = |what: What, a: String, b: String| (what, String::new(), a, b);
        if self.money != w.party.money {
            let said = |cp: u32| crate::srd::equipment::format_cp(cp, ["gp", "sp", "cp"]);
            out.push(one(What::Money, said(self.money), said(w.party.money)));
            self.money = w.party.money;
        }
        if self.xp != w.hero.xp {
            out.push(one(What::Experience, self.xp.to_string(), w.hero.xp.to_string()));
            self.xp = w.hero.xp;
        }
        if self.hp != w.hero.hp {
            let said = |hp: Option<i32>| hp.map_or("all".to_string(), |n| n.to_string());
            out.push(one(What::HitPoints, said(self.hp), said(w.hero.hp)));
            self.hp = w.hero.hp;
        }
        if self.map != w.place.map {
            out.push(one(What::Map, self.map.clone(), w.place.map.clone()));
            self.map.clone_from(&w.place.map);
        }
        let c = &w.clock;
        if clock && (self.day, self.hour) != (c.day, c.hour) {
            let said = |day: u32, hour: f32| format!("day {}, {}", day + 1, crate::entity::hour_text(hour));
            out.push(one(What::Clock, said(self.day, self.hour), said(c.day, c.hour)));
        }
        (self.day, self.hour) = (c.day, c.hour);
        out
    }
}

/// The record of one game (`Dev::record`; none unless it was asked for).
#[derive(Default)]
pub(super) struct Record {
    /// Seconds the game ran since the record began.
    clock: f64,
    last: u32,
    events: VecDeque<Event>,
    /// The actions being done now, one inside another: the event and whether it is kept.
    doing: Vec<(u32, bool)>,
    /// `None`: the world is another one than it was; looked at without saying what is new.
    seen: Option<Seen>,
    /// The map's things before the action: shown, state.
    things: Vec<(u32, bool, usize)>,
    /// The events that were under way in the last frame: what one waits for comes about between two frames.
    under_way: Vec<u32>,
    changed: BTreeMap<(What, String), Change>,
}

impl Record {
    fn event(&mut self, id: u32) -> Option<&mut Event> {
        self.events.iter_mut().rev().find(|e| e.id == id)
    }

    /// Notes what `w` has become: the doing of the action being done (`now`), else nobody's.
    fn look(&mut self, w: &WorldState, now: Option<u32>) {
        let Some(seen) = &mut self.seen else {
            let mut seen = Seen::default();
            seen.look(w, false);
            self.seen = Some(seen);
            return;
        };
        for (what, name, from, to) in seen.look(w, now.is_some()) {
            // (Nobody's doing, unless an action waits for just that.)
            let of = now.or_else(|| self.events.iter().rev().take(16).find(|e| self.under_way.contains(&e.id) && e.steps.last().is_some_and(|s| s.waits && awaits(&s.action, what, &name))).map(|e| e.id));
            self.keep(Change { what, name, from, to, when: self.clock, event: of.unwrap_or(0) });
        }
    }

    /// Keeps a change with the last action of its event, and as the last one of its name.
    fn keep(&mut self, c: Change) {
        if let Some(step) = self.event(c.event).filter(|e| e.more == 0).and_then(|e| e.steps.last_mut()) {
            step.changes.push(c.clone());
        }
        self.changed.insert((c.what, c.name.clone()), c);
    }
}

/// Whether `action`, which the event waits for, is what brings this change about: the answer to its question, the map it
/// goes to.
fn awaits(action: &Action, what: What, name: &str) -> bool {
    match action {
        Action::Choice { var, .. } | Action::InputNumber { var, .. } | Action::Lockpick { var, .. } => what == What::Variable && var == name,
        Action::InputText { var, .. } => what == What::Text && var == name,
        Action::Teleport { .. } => what == What::Map,
        _ => false,
    }
}

impl Game {
    /// Keeps a record of what events do from now on, or stops and forgets it (the editor's Play tab; a game played by
    /// itself never has one).
    pub fn record_events(&mut self, on: bool) {
        self.dev.record = on.then(Box::default);
    }

    /// The events that ran, the newest last.
    pub fn recorded_events(&self) -> impl DoubleEndedIterator<Item = &Event> {
        self.dev.record.iter().flat_map(|r| r.events.iter()).filter(|e| !e.steps.is_empty())
    }

    /// The last change of everything that changed since the record began.
    pub fn recorded_changes(&self) -> impl Iterator<Item = &Change> {
        self.dev.record.iter().flat_map(|r| r.changed.values())
    }

    /// The record's clock: seconds the game ran since it began.
    pub fn recorded_clock(&self) -> f64 {
        self.dev.record.as_ref().map_or(0.0, |r| r.clock)
    }

    /// The recorded events under way, each with the actions it still has to do: the running one first, then those beside it.
    pub fn running_events(&self) -> Vec<(u32, usize)> {
        let e = &self.events;
        let mut out: Vec<(u32, usize)> = Vec::new();
        for (id, left) in std::iter::once(&e.runner).chain(&e.side).chain(e.common.values()).flat_map(|r| r.events()) {
            // (What an event does at the same time as the rest runs beside it.)
            match out.iter_mut().find(|(o, _)| *o == id) {
                Some((_, n)) => *n += left,
                None => out.push((id, left)),
            }
        }
        out
    }

    /// Before each frame: the clock, and what changed since the last action by itself.
    pub(super) fn record_frame(&mut self, dt: f32) {
        if self.dev.record.is_none() {
            return;
        }
        let title = self.on_title();
        let running = self.running_events();
        let Some(r) = &mut self.dev.record else { return };
        r.clock += dt as f64;
        if title {
            // (The title's own scene is nobody's game.)
            r.seen = None;
        }
        r.look(&self.world, None);
        r.under_way.clear();
        r.under_way.extend(running.into_iter().map(|(id, _)| id));
    }

    /// Another game took the place of the one recorded.
    pub(super) fn record_forgotten(&mut self) {
        if let Some(r) = &mut self.dev.record {
            // (The numbers go on: what is still queued somewhere means none of the new ones.)
            **r = Record { clock: r.clock, last: r.last, ..Default::default() };
        }
    }

    /// The number of a new event for [`ActionCtx::event`]; 0 while nothing is recorded (`cause` isn't asked then).
    pub(super) fn recorded(&mut self, owner: Option<u32>, cause: impl FnOnce(&Game) -> Cause) -> u32 {
        if self.dev.record.is_none() {
            return 0;
        }
        let cause = cause(self);
        let owner = owner.and_then(|uid| self.loaded.entities.iter().find(|e| e.uid == uid)).map(|e| e.said_as());
        let (map, at) = (self.loaded.map.name.clone(), self.world.clock.play_time);
        let running = if matches!(cause, Cause::Common(_)) { self.running_events() } else { Vec::new() };
        let Some(r) = &mut self.dev.record else { return 0 };
        r.last += 1;
        let mut e = Event { id: r.last, cause, owner, map, at, steps: Vec::new(), more: 0, from: r.doing.last().map_or(0, |d| d.0), times: 1 };
        // (One that runs by itself begins again and again: its last round stands for all of them.)
        if matches!(e.cause, Cause::Common(_)) {
            if let Some(k) = r.events.iter().position(|o| o.cause == e.cause && !running.iter().any(|(id, _)| *id == o.id)) {
                e.times += r.events.remove(k).map_or(0, |o| o.times);
            }
        }
        if r.events.len() >= EVENTS {
            r.events.pop_front();
        }
        r.events.push_back(e);
        r.last
    }

    /// An action of the event `ctx.event` begins ([`crate::events::runner::ActionHost::action_begins`]).
    pub(super) fn record_begins(&mut self, action: &Action, ctx: &mut ActionCtx) {
        if self.dev.record.is_none() || matches!(action, Action::Off { .. }) {
            return;
        }
        if ctx.event == 0 {
            ctx.event = self.recorded(ctx.owner, |_| Cause::Game);
        }
        let Some(r) = &mut self.dev.record else { return };
        // (What changed until now was not its doing, but of the action it is done within.)
        r.look(&self.world, r.doing.last().map(|d| d.0));
        r.things.clear();
        r.things.extend(self.loaded.entities.iter().map(|e| (e.uid, e.active, e.state)));
        let kept = r.event(ctx.event).is_some_and(|e| {
            let room = e.steps.len() < STEPS;
            if room {
                e.steps.push(Did { action: action.clone(), branch: None, waits: false, changes: Vec::new() });
            } else {
                e.more += 1;
            }
            room
        });
        r.doing.push((ctx.event, kept));
    }

    /// … and is done.
    pub(super) fn record_done(&mut self, branch: Option<bool>, waits: bool) {
        let Some(mut r) = self.dev.record.take() else { return };
        // (Nothing begun: an action switched off, a record begun in the middle.)
        if let Some((event, kept)) = r.doing.pop() {
            r.look(&self.world, Some(event));
            for (k, e) in self.loaded.entities.iter().enumerate() {
                let Some((_, active, state)) = r.things.get(k).filter(|t| t.0 == e.uid).or_else(|| r.things.iter().find(|t| t.0 == e.uid)).copied() else { continue };
                let mut say = |from: String, to: String| r.keep(Change { what: What::Thing, name: e.said_as().1, from, to, when: r.clock, event });
                if active != e.active {
                    let said = |on: bool| if on { "here" } else { "not here" }.to_string();
                    say(said(active), said(e.active));
                }
                if state != e.state {
                    if let Some(d) = self.project.db.prop(&e.def).filter(|_| e.kind == EntityKind::Prop) {
                        say(d.state_name(state).to_string(), d.state_name(e.state).to_string());
                    }
                }
            }
            // (An action done within another one: that one's own doing is what follows.)
            r.things.clear();
            r.things.extend(self.loaded.entities.iter().map(|e| (e.uid, e.active, e.state)));
            if let Some(step) = r.event(event).filter(|_| kept).and_then(|e| e.steps.last_mut()) {
                (step.branch, step.waits) = (branch, waits);
            }
        }
        self.dev.record = Some(r);
    }

    /// Whose list the trigger with this once-key (`collect_only`'s) is in, and its place there.
    pub(super) fn trigger_place(&self, key: &str, owner: Option<u32>) -> (Whose, EventAt) {
        let (list, k) = key.rsplit_once('/').unwrap_or((key, "0"));
        let k = k.parse().unwrap_or(0);
        if let Some(item) = list.strip_prefix("item:") {
            return (Whose::Item(item.to_string()), EventAt::Own(k));
        }
        if list.contains("/def:") {
            if let Some(e) = owner.and_then(|uid| self.loaded.entities.iter().find(|e| e.uid == uid)) {
                return (Whose::Definition { kind: e.kind, def: e.def.clone() }, EventAt::Definition(k));
            }
        }
        let (map, what) = list.rsplit_once('/').unwrap_or((list, ""));
        let uid = |s: &str| s.parse().unwrap_or(0);
        let whose = if let Some(u) = what.strip_prefix("e:").map(uid) {
            Whose::Placed { map: map.to_string(), uid: u }
        } else if let Some(u) = what.strip_prefix("z:").map(uid) {
            Whose::Zone { map: map.to_string(), uid: u, name: self.loaded.map.zones.iter().find(|z| z.uid == u).map_or(String::new(), |z| z.name.clone()) }
        } else {
            Whose::Map(map.to_string())
        };
        (whose, EventAt::Own(k))
    }
}
