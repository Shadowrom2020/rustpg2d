//! A quest told in words, from what the project holds (the quest designer at the top of a
//! quest's tab): who gives it and where that character stands, how it is offered, what each
//! step wants counted on the maps (the item and where it lies, the character to talk to, the
//! monsters to defeat and how many there are), the rewards, what it leads on to, and what would
//! keep a player from finishing it. Also the 0.35 designer's step buttons: a quest's steps are
//! three lists (`stages`, `targets`, `steps`) that a step added, moved or removed keeps together.

use std::collections::BTreeMap;

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn};
use rustpg_engine::map::{Map, ZoneKind};
use rustpg_engine::quest::{QuestCheck, QuestDef, QuestOp, QuestStep, QuestTarget, StepGoal};
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

use crate::search::Target;
use crate::workspace::Workspace;

/// Something placed on a map, as the quest designer counts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub map: String,
    pub uid: u32,
    pub kind: EntityKind,
    pub def: String,
    pub name: String,
    pub tile: (i32, i32),
    /// How many (a placed item's stack).
    pub count: u32,
    /// What its container holds at the start: (item, count).
    pub holds: Vec<(String, u32)>,
    /// What it sells.
    pub sells: Vec<String>,
    /// The script functions its own triggers run when it is defeated.
    pub on_defeat: Vec<String>,
    /// The other maps its daily schedule takes it to (a visitor there).
    pub visits: Vec<String>,
}

/// A zone of a map, as the quest designer counts it.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedZone {
    pub map: String,
    pub uid: u32,
    pub name: String,
    pub tile: (i32, i32),
    /// The characters a spawner or an encounter brings: (definition, how many).
    pub brings: Vec<(String, u32)>,
}

/// What is placed on every map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub things: Vec<Placed>,
    pub zones: Vec<PlacedZone>,
    /// Actions of every map's triggers (the map's, its zones', its entities'), with the place.
    actions: Vec<(Target, String, Action)>,
}

/// A line of the story; `to`: where a click on it leads.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub to: Option<Target>,
}

impl Line {
    fn plain(text: impl Into<String>) -> Line {
        Line { text: text.into(), to: None }
    }

    fn to(text: impl Into<String>, to: Target) -> Line {
        Line { text: text.into(), to: Some(to) }
    }
}

/// One step of the quest in words.
#[derive(Clone, Debug, PartialEq)]
pub struct StepStory {
    /// "Step 2: Open the east gate and find the old shrine…" (the journal's line).
    pub title: String,
    /// How it is done, what it wants and where that is.
    pub lines: Vec<Line>,
    /// For the script's line: `has:key`, `talk:elder`, `flag:shrine_lit`, `defeat:giant-rat`, `reach`, `manual`.
    pub short: String,
}

/// A quest told in words.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestStory {
    pub id: String,
    pub title: String,
    /// One line about the whole quest (the 0.35 designer's): "Given by Elder Rowan · 3 steps · 25 Coin, 300 XP".
    pub summary: String,
    /// Who gives it and where they stand (empty: no giver).
    pub giver: Vec<Line>,
    /// How it is offered or started.
    pub offer: Vec<Line>,
    pub steps: Vec<StepStory>,
    pub rewards: Vec<Line>,
    /// The quests it comes after, and those that come after it.
    pub before: Vec<Line>,
    pub after: Vec<Line>,
    /// What would keep a player from finishing it: (error, text). Errors first.
    pub worries: Vec<(bool, String)>,
    /// For the script's line: where the giver stands (`village:23,14`), `-` when nowhere.
    pub giver_at: String,
}

impl QuestStory {
    /// The script's line: `ID giver=NAME@MAP:X,Y offer=asks|says|silent|started|none steps=N[1:has:key …] rewards=coin*25,300xp next=IDS problems=E/W`.
    pub fn status(&self, q: &QuestDef) -> String {
        let giver = if q.has_giver() { format!("{}@{}", q.giver, self.giver_at) } else { "-".into() };
        let offer = if !q.has_giver() {
            if self.offer.iter().any(|l| l.to.is_some()) { "started" } else { "none" }
        } else if !q.offer.question.trim().is_empty() {
            "asks"
        } else if q.offer.lines.iter().any(|l| !l.trim().is_empty()) {
            "says"
        } else {
            "silent"
        };
        let steps: Vec<String> = self.steps.iter().enumerate().map(|(k, s)| format!("{}:{}", k + 1, s.short)).collect();
        let mut rewards: Vec<String> = q.rewards.items.iter().map(|i| format!("{}*{}", i.item, i.count)).collect();
        if q.xp > 0 {
            rewards.push(format!("{}xp", q.xp));
        }
        let next: Vec<String> = self.after.iter().filter_map(|l| match &l.to {
            Some(Target::Def(RefKind::Quest, id)) => Some(id.clone()),
            _ => None,
        }).collect();
        let errors = self.worries.iter().filter(|w| w.0).count();
        format!(
            "{} giver={giver} offer={offer} steps={}[{}] rewards={} next={} problems={errors}/{}",
            self.id,
            self.steps.len(),
            steps.join(" "),
            if rewards.is_empty() { "-".into() } else { rewards.join(",") },
            if next.is_empty() { "-".into() } else { next.join(",") },
            self.worries.len() - errors
        )
    }
}

/// The tile an entity stands on (its feet).
fn tile_of(x: f32, y: f32, ts: f32) -> (i32, i32) {
    ((x / ts).floor() as i32, ((y - 1.0) / ts).floor() as i32)
}

/// The script functions a trigger list runs when its owner is defeated.
fn defeat_functions(ts: &[Trigger]) -> Vec<String> {
    let defeat: Vec<Trigger> = ts.iter().filter(|t| t.on == TriggerOn::Defeat).cloned().collect();
    crate::mcp::exec_maps::functions_in(&defeat)
}

/// Every action of a trigger list, nested ones included.
fn actions_of(ts: &[Trigger], out: &mut Vec<Action>) {
    for t in ts {
        rustpg_engine::events::walk_actions(&t.actions, &mut |a| out.push(a.clone()));
    }
}

fn places_of_map(map: &Map, ts: f32, out: &mut Places) {
    let name = &map.name;
    for e in &map.entities {
        let holds = e.container.as_ref().map(|c| c.items.iter().map(|s| (s.item.clone(), s.count)).collect()).unwrap_or_default();
        let sells = e.shop.as_ref().map(|s| s.items.iter().map(|i| i.item.clone()).collect()).unwrap_or_default();
        out.things.push(Placed { map: name.clone(), uid: e.uid, kind: e.kind, def: e.def.clone(), name: e.name.clone(), tile: tile_of(e.x, e.y, ts), count: e.count.max(1), holds, sells, on_defeat: defeat_functions(&e.triggers), visits: e.schedule.iter().map(|s| s.map.clone()).filter(|m| !m.is_empty() && *m != *name).collect() });
        let mut acts = Vec::new();
        actions_of(&e.triggers, &mut acts);
        let who = if e.name.is_empty() { e.def.clone() } else { e.name.clone() };
        out.actions.extend(acts.into_iter().map(|a| (Target::Entity(name.clone(), e.uid), format!("{who} on {name}"), a)));
    }
    for z in &map.zones {
        let brings = match &z.kind {
            ZoneKind::Spawner { character, count, .. } => vec![(character.clone(), *count)],
            ZoneKind::Encounter { monsters, .. } => monsters.iter().map(|m| (m.character.clone(), m.count)).collect(),
            _ => Vec::new(),
        };
        out.zones.push(PlacedZone { map: name.clone(), uid: z.uid, name: z.name.clone(), tile: ((z.x + z.w / 2) as i32, (z.y + z.h / 2) as i32), brings });
        let mut acts = Vec::new();
        actions_of(&z.triggers, &mut acts);
        out.actions.extend(acts.into_iter().map(|a| (Target::Zone(name.clone(), z.uid), format!("zone {} on {name}", z.name), a)));
    }
    let mut acts = Vec::new();
    actions_of(&map.triggers, &mut acts);
    out.actions.extend(acts.into_iter().map(|a| (Target::MapTriggers(name.clone()), format!("the events of {name}"), a)));
}

/// "1 x Coin" for one, "25 x Coin" for more.
fn count_of(n: u32, what: &str) -> String {
    if n == 1 {
        what.to_string()
    } else {
        format!("{n} x {what}")
    }
}

/// Where the places of a list are, by map: "forest (5), wilds (1)".
fn by_map<'a>(maps: impl Iterator<Item = (&'a str, u32)>) -> String {
    let mut m: BTreeMap<&str, u32> = BTreeMap::new();
    for (map, n) in maps {
        *m.entry(map).or_default() += n;
    }
    m.iter().map(|(map, n)| format!("{map} ({n})")).collect::<Vec<_>>().join(", ")
}

/// What telling quests looks through, gathered once ([`Workspace::quest_cx`]).
pub(crate) struct QuestCx {
    /// Every action of the maps, definitions and quests: where it is, and the way there.
    actions: Vec<(Target, String, Action)>,
    /// Quests named in scripts: (quest, function, "file:line", the way there).
    script_quests: Vec<(String, String, String, Target)>,
    /// Flags and variables: who sets and reads them (read when first asked).
    survey: std::cell::OnceCell<Vec<crate::names::Named>>,
}

impl Workspace {
    /// What is placed on every map: the open ones as they are being worked on, the others from
    /// their files.
    pub fn places(&self) -> Places {
        let ts = self.project.config.tile_size as f32;
        let mut out = Places::default();
        let open = self.open_maps();
        for name in &self.maps {
            match open.iter().find(|d| d.map.name == *name) {
                Some(doc) => places_of_map(&doc.map, ts, &mut out),
                None => {
                    if let Ok(map) = self.project.load_map(name) {
                        places_of_map(&map, ts, &mut out);
                    }
                }
            }
        }
        out
    }

    /// [`Workspace::places`] from the maps the project check has just read (the open ones as
    /// they are being worked on): the check reads no map twice.
    pub(crate) fn places_checked(&self) -> Places {
        let ts = self.project.config.tile_size as f32;
        let mut out = Places::default();
        let open = self.open_maps();
        for name in &self.maps {
            match open.iter().find(|d| d.map.name == *name) {
                Some(doc) => places_of_map(&doc.map, ts, &mut out),
                None => {
                    if let Some(map) = self.problems.checked_map(name) {
                        places_of_map(map, ts, &mut out);
                    }
                }
            }
        }
        out
    }

    /// Quest `id` told in words, counted on the maps as they are now.
    pub fn quest_story(&self, id: &str) -> Option<QuestStory> {
        self.quest_story_in(id, &self.places())
    }

    /// [`Workspace::quest_story`] over places read before (the window keeps them a moment): its
    /// worries with what the project check found besides about it (after a check).
    pub fn quest_story_in(&self, id: &str, places: &Places) -> Option<QuestStory> {
        let mut story = self.quest_told(id, places)?;
        // (Only a check of the project as it is: one made before the giver was picked would say
        // beside "Given by Tilda" that nothing starts it.)
        if self.problems.built && !self.problems.stale {
            // (The check lists the quest's own worries too, word for word: those aren't doubled.)
            let own: Vec<String> = story.worries.iter().map(|w| w.1.clone()).collect();
            for p in self.problems.list.iter().filter(|p| p.target == Target::Def(RefKind::Quest, id.to_string()) && !own.contains(&p.text)) {
                // (A whole sentence stays as it is; a part of one says what it is about.)
                let text = if p.text.starts_with(|c: char| c.is_lowercase()) { format!("It {}", p.text) } else { p.text.clone() };
                if !story.worries.iter().any(|(_, w)| w.eq_ignore_ascii_case(&text)) {
                    story.worries.push((p.severity == crate::problems::Severity::Error, text));
                }
            }
            story.worries.sort_by_key(|w| !w.0);
            story.worries.dedup();
        }
        Some(story)
    }

    /// The quest told in words with its own worries only (what the project check lists of it).
    pub(crate) fn quest_told(&self, id: &str, places: &Places) -> Option<QuestStory> {
        self.quest_told_with(id, places, &self.quest_cx(places))
    }

    /// What telling any quest looks through, gathered once (the check tells every quest): every
    /// action of the maps, definitions and quests with where it is, the quests scripts name.
    pub(crate) fn quest_cx(&self, places: &Places) -> QuestCx {
        let db = &self.project.db;
        let title = |q: &str| db.quest(q).map(|d| d.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| q.to_string());
        let mut actions: Vec<(Target, String, Action)> = places.actions.clone();
        rustpg_engine::events::walk_db_triggers(db, &mut |site, ts| {
            let (target, place) = match site {
                rustpg_engine::events::TriggerSite::Item(d) => (Target::Def(RefKind::Item, d.id.clone()), format!("item {}", if d.name.is_empty() { &d.id } else { &d.name })),
                rustpg_engine::events::TriggerSite::Prop(d) => (Target::Def(RefKind::Prop, d.id.clone()), format!("prop {}", d.id)),
                rustpg_engine::events::TriggerSite::Character(d) => (Target::Def(RefKind::Character, d.id.clone()), format!("character {}", if d.name.is_empty() { &d.id } else { &d.name })),
                _ => return,
            };
            let mut acts = Vec::new();
            actions_of(ts, &mut acts);
            actions.extend(acts.into_iter().map(|a| (target.clone(), place.clone(), a)));
        });
        for other in &db.quests {
            let mut acts: Vec<Action> = Vec::new();
            let lists = other.steps.iter().flat_map(|s| [&s.on_start, &s.on_done]).chain([&other.rewards.actions]);
            for l in lists {
                rustpg_engine::events::walk_actions(l, &mut |a| acts.push(a.clone()));
            }
            actions.extend(acts.into_iter().map(|a| (Target::Def(RefKind::Quest, other.id.clone()), format!("the quest {}", title(&other.id)), a)));
        }
        let mut script_quests = Vec::new();
        for f in self.project.script_files() {
            let Ok(src) = std::fs::read_to_string(&f) else { continue };
            let file = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            for (a, kind) in rustpg_engine::script_refs::id_refs(&src) {
                if kind == rustpg_engine::script_refs::IdKind::Quest {
                    let at = src[..a.span.0.min(src.len())].chars().count();
                    script_quests.push((a.value.clone(), a.func.clone(), format!("{file}:{}", a.line), Target::Script(f.clone(), at)));
                }
            }
        }
        QuestCx { actions, script_quests, survey: Default::default() }
    }

    /// [`Workspace::quest_told`] with what was gathered once.
    pub(crate) fn quest_told_with(&self, id: &str, places: &Places, cx: &QuestCx) -> Option<QuestStory> {
        let db = &self.project.db;
        let q = db.quest(id)?.clone();
        let names = |k: RefKind, id: &str| -> Option<String> {
            match k {
                RefKind::Item => db.item(id).map(|d| d.name.clone()),
                RefKind::Character => db.character(id).map(|d| d.name.clone()),
                RefKind::Quest => db.quest(id).map(|d| d.title.clone()),
                RefKind::Spell => db.spell(id).map(|d| d.name.clone()),
                _ => None,
            }
            .filter(|n| !n.is_empty())
        };
        let item_name = |item: &str| names(RefKind::Item, item).unwrap_or_else(|| item.to_string());
        let quest_title = |q: &str| names(RefKind::Quest, q).unwrap_or_else(|| q.to_string());
        let cond_text = |c: &Condition| serde_json::to_value(c).map(|v| crate::events::condition_summary(&v, &names)).unwrap_or_default();
        let mut worries: Vec<(bool, String)> = Vec::new();
        // The quest's own actions and every definition's and map's: what starts it, what moves it on.
        let all_actions = &cx.actions;
        // What scripts do with it: (function called, place, target).
        let script_calls: Vec<(String, String, Target)> = cx.script_quests.iter().filter(|(q, ..)| q == id).map(|(_, f, place, t)| (f.clone(), place.clone(), t.clone())).collect();
        let quest_ops = |ops: &[QuestOp], calls: &[&str]| -> Vec<Line> {
            let mut out: Vec<Line> = all_actions
                .iter()
                .filter(|(_, _, a)| matches!(a, Action::Quest { quest, op, .. } if quest == id && ops.contains(op)))
                .map(|(t, place, _)| Line::to(format!("by {place}"), t.clone()))
                .collect();
            out.extend(script_calls.iter().filter(|(f, ..)| calls.contains(&f.as_str())).map(|(f, place, t)| Line::to(format!("by {f}() in {place}"), t.clone())));
            out.dedup();
            out
        };

        // Who gives it, and where they stand.
        let who_is = |who: &str| -> Vec<&Placed> {
            let named: Vec<&Placed> = places.things.iter().filter(|p| p.kind == EntityKind::Character && p.name == who).collect();
            if named.is_empty() {
                places.things.iter().filter(|p| p.kind == EntityKind::Character && p.def == who).collect()
            } else {
                named
            }
        };
        let stands = |shown: &str, p: &Placed| {
            let visits = if p.visits.is_empty() { String::new() } else { format!(" (its day takes it to {} too)", p.visits.join(", ")) };
            Line::to(format!("{shown} stands on {} at {},{}{visits}", p.map, p.tile.0, p.tile.1), Target::Entity(p.map.clone(), p.uid))
        };
        let known_person = |who: &str| db.character(who).is_some() || places.things.iter().any(|p| p.kind == EntityKind::Character && p.name == who);
        let mut giver = Vec::new();
        let mut giver_at = "-".to_string();
        let giver_name = if q.giver_name.trim().is_empty() { names(RefKind::Character, &q.giver).unwrap_or_else(|| q.giver.clone()) } else { q.giver_name.clone() };
        if q.has_giver() {
            let def = places.things.iter().find(|p| p.name == q.giver).map_or(q.giver.clone(), |p| p.def.clone());
            giver.push(match db.character(&def) {
                Some(_) => Line::to(format!("Given by {giver_name} (the character {def})"), Target::Def(RefKind::Character, def.clone())),
                None => Line::plain(format!("Given by {giver_name}")),
            });
            let at = who_is(&q.giver);
            if let Some(p) = at.first() {
                giver_at = format!("{}:{},{}", p.map, p.tile.0, p.tile.1);
            }
            giver.extend(at.iter().take(6).map(|p| stands(&giver_name, p)));
            if at.len() > 6 {
                giver.push(Line::plain(format!("and {} more places", at.len() - 6)));
            }
            // (Whoever has hit points can die: what then becomes of the quest is said where the giver is.)
            if db.character(&def).is_some_and(|c| c.combatant) {
                giver.push(Line::plain(if q.goes_on_without_giver { format!("The quest goes on when {giver_name} dies") } else { format!("When {giver_name} dies, the quest is cancelled") }));
            }
            if !known_person(&q.giver) {
                worries.push((true, format!("Its giver \"{}\" is neither a character placed under that name nor a character definition: nobody offers it", q.giver)));
            } else if at.is_empty() {
                worries.push((true, format!("Its giver {giver_name} isn't placed on any map: nobody offers it")));
            }
        }

        // How it is offered (or started), and what it comes after.
        let mut offer = Vec::new();
        let mut before = Vec::new();
        if q.has_giver() {
            let others: Vec<&Condition> = q.requires.iter().filter(|c| !(matches!(&c.cond, Cond::Quest { check: QuestCheck::Completed, .. }) && !c.negate)).collect();
            for c in &q.requires {
                if let (Cond::Quest { quest, check: QuestCheck::Completed, .. }, false) = (&c.cond, c.negate) {
                    before.push(Line::to(format!("After {}", quest_title(quest)), Target::Def(RefKind::Quest, quest.clone())));
                }
            }
            offer.push(Line::plain(if others.is_empty() && before.is_empty() {
                format!("Talking to {giver_name} offers it from the start, with a ! over their head")
            } else {
                format!("Talking to {giver_name} offers it (a ! over their head) once {}", others.iter().map(|c| cond_text(c)).chain(before.iter().map(|l| format!("the quest {} is done", l.text.trim_start_matches("After ")))).collect::<Vec<_>>().join(" and "))
            }));
            let lines = q.offer.lines.iter().filter(|l| !l.trim().is_empty()).count();
            if lines > 0 {
                offer.push(Line::plain(format!("{giver_name} says {} first: \"{}\"", if lines == 1 { "one line".to_string() } else { format!("{lines} lines") }, short(q.offer.lines.iter().find(|l| !l.trim().is_empty()).map_or("", |l| l.as_str())))));
            }
            if q.offer.question.trim().is_empty() {
                offer.push(Line::plain("It starts after that, without a question"));
            } else {
                let or = |s: &str, d: &str| if s.trim().is_empty() { d.to_string() } else { s.to_string() };
                offer.push(Line::plain(format!("Asks \"{}\": answering \"{}\" starts it, \"{}\" leaves it for next time", short(&q.offer.question), or(&q.offer.accept, "Yes"), or(&q.offer.decline, "No"))));
            }
        } else {
            let starts = quest_ops(&[QuestOp::Start], &["start_quest"]);
            if starts.is_empty() {
                offer.push(Line::plain("No giver, and no event or script starts it"));
                worries.push((true, "Nothing starts it: it has no giver, and no event or script starts it".into()));
            } else {
                offer.push(Line::plain("No giver: started"));
                offer.extend(starts);
            }
        }
        // (A follow-up by its giver's conditions names this one; one started by this one's actions too.)
        let mut after: Vec<Line> = db
            .quests
            .iter()
            .filter(|o| o.id != q.id && o.requires.iter().any(|c| !c.negate && matches!(&c.cond, Cond::Quest { quest, check: QuestCheck::Completed, .. } if quest == id)))
            .map(|o| Line::to(format!("Then {}: its giver offers it once this one is done", if o.title.is_empty() { &o.id } else { &o.title }), Target::Def(RefKind::Quest, o.id.clone())))
            .collect();
        let mut own: Vec<Action> = Vec::new();
        for l in q.steps.iter().flat_map(|s| [&s.on_start, &s.on_done]).chain([&q.rewards.actions]) {
            rustpg_engine::events::walk_actions(l, &mut |a| own.push(a.clone()));
        }
        for a in &own {
            if let Action::Quest { quest, op: QuestOp::Start, .. } = a {
                if quest != id && !after.iter().any(|l| l.to == Some(Target::Def(RefKind::Quest, quest.clone()))) {
                    after.push(Line::to(format!("Then {}: this one starts it", quest_title(quest)), Target::Def(RefKind::Quest, quest.clone())));
                }
            }
        }

        // The steps.
        let mut steps = Vec::new();
        for (k, journal) in q.stages.iter().enumerate() {
            let n = k + 1;
            let step = q.steps.get(k).cloned().unwrap_or_default();
            let mut lines = Vec::new();
            let mut short_of = "manual".to_string();
            match &step.done {
                StepGoal::Manual => {
                    let movers = quest_ops(&[QuestOp::Advance, QuestOp::SetStage, QuestOp::Complete, QuestOp::Fail, QuestOp::Cancel], &["advance_quest", "set_quest_stage", "complete_quest"]);
                    if movers.is_empty() {
                        lines.push(Line::plain("Done when a Quest action or a script moves it on (none does yet)"));
                        worries.push((false, format!("Step {n} is moved on by events or scripts, but none names this quest")));
                    } else {
                        lines.push(Line::plain("Done when a Quest action or a script moves it on:"));
                        lines.extend(movers.into_iter().take(6));
                    }
                }
                StepGoal::Reach => {
                    short_of = "reach".into();
                    lines.push(Line::plain("Done on reaching its marker (stepping into the zone, using the thing of that name)"));
                }
                StepGoal::Talk { character, when, .. } => {
                    let who = if character.trim().is_empty() { q.giver.clone() } else { character.clone() };
                    short_of = format!("talk:{}", if who.is_empty() { "?" } else { &who });
                    if who.is_empty() {
                        lines.push(Line::plain("Done by talking to the giver, but the quest has none"));
                        worries.push((true, format!("Step {n} waits for a talk with the giver, but the quest has no giver")));
                    } else {
                        let shown = if character.trim().is_empty() { giver_name.clone() } else { names(RefKind::Character, &who).unwrap_or_else(|| who.clone()) };
                        lines.push(Line::plain(format!("Done by talking to {shown}{}", if when.is_empty() { String::new() } else { format!(" while {}", when.iter().map(cond_text).collect::<Vec<_>>().join(" and ")) })));
                        let at = who_is(&who);
                        lines.extend(at.iter().take(4).map(|p| stands(&shown, p)));
                        if !known_person(&who) {
                            worries.push((true, format!("Step {n} waits for a talk with \"{who}\", which is neither a placed character's name nor a character definition")));
                        } else if at.is_empty() {
                            worries.push((true, format!("Step {n} waits for a talk with {shown}, who isn't placed on any map")));
                        }
                        for c in when {
                            self.condition_lines(c, n, places, &cx.survey, &mut lines, &mut worries);
                        }
                    }
                }
                StepGoal::Conditions(conds) => {
                    if conds.is_empty() {
                        lines.push(Line::plain("Done at once: it waits for conditions, but has none"));
                        worries.push((false, format!("Step {n} is done when its conditions hold, but has none: it is done at once")));
                    } else {
                        lines.push(Line::plain(format!("Done when {}", conds.iter().map(cond_text).collect::<Vec<_>>().join(" and "))));
                        short_of = conds.first().map(|c| short(&cond_key(c))).unwrap_or_default();
                        for c in conds {
                            self.condition_lines(c, n, places, &cx.survey, &mut lines, &mut worries);
                        }
                    }
                }
            }
            // Its marker.
            if let Some(t) = q.target_of(k as u32) {
                match marker_place(places, t) {
                    Some(to) => lines.push(Line::to(format!("Its marker points at {} on {}", t.name, t.map), to)),
                    None => {
                        lines.push(Line::plain(format!("Its marker points at {} on {}, which isn't there", t.name, t.map)));
                        worries.push((true, format!("Step {n}'s marker names \"{}\" on map {}, and nothing there has that name", t.name, t.map)));
                    }
                }
            } else if matches!(step.done, StepGoal::Reach) {
                worries.push((false, format!("Step {n} is done on reaching its marker, but has none (a map and a name)")));
            }
            if !step.first_to.is_empty() {
                if let Some(to) = marker_place(places, &step.first_to) {
                    lines.push(Line::to(format!("Until then the marker points at {} on {}", step.first_to.name, step.first_to.map), to));
                }
            }
            if !step.giver_line.trim().is_empty() {
                lines.push(Line::plain(format!("{giver_name} says meanwhile: \"{}\"", short(&step.giver_line))));
            }
            let acts = step.on_start.len() + step.on_done.len();
            if acts > 0 {
                lines.push(Line::plain(format!("{} when it starts, {} when it is done", plural(step.on_start.len(), "action"), plural(step.on_done.len(), "action"))));
            }
            steps.push(StepStory { title: format!("Step {n}: {}", if journal.trim().is_empty() { "(no journal line)" } else { journal.trim() }), lines, short: short_of });
        }
        if q.stages.is_empty() {
            worries.push((false, "It has no steps: the journal shows nothing while it is active".into()));
        }
        if q.steps.len() > q.stages.len() || q.targets.len() > q.stages.len() {
            worries.push((false, "It describes more steps than it has journal lines: the extra ones are never reached".into()));
        }

        // The rewards.
        let mut rewards = Vec::new();
        for r in &q.rewards.items {
            match db.item(&r.item) {
                Some(_) => rewards.push(Line::to(count_of(r.count, &item_name(&r.item)), Target::Def(RefKind::Item, r.item.clone()))),
                None => {
                    rewards.push(Line::plain(format!("{} (no such item)", count_of(r.count, &r.item))));
                    worries.push((true, format!("Its reward {} doesn't exist", r.item)));
                }
            }
        }
        if q.xp > 0 {
            rewards.push(Line::plain(format!("{} XP", q.xp)));
        }
        for a in &q.rewards.actions {
            if let Ok(v) = serde_json::to_value(a) {
                rewards.push(Line::plain(crate::events::action_summary(&v, &names)));
            }
        }
        if q.has_giver() && q.offer.lines.iter().chain([&q.offer.question]).all(|l| l.trim().is_empty()) {
            worries.push((false, "Its giver says nothing when offering it: the quest starts silently when they are talked to".into()));
        }
        worries.sort_by_key(|w| !w.0);
        worries.dedup();

        let summary = summary(&q, &giver_name, &before, db);
        Some(QuestStory { id: q.id.clone(), title: q.title.clone(), summary, giver, offer, steps, rewards, before, after, worries, giver_at })
    }

    /// What a condition of step `n` asks for, counted on the maps: where the item is, how many
    /// of the character there are, what sets the flag or variable.
    fn condition_lines(&self, c: &Condition, n: usize, places: &Places, survey: &std::cell::OnceCell<Vec<crate::names::Named>>, lines: &mut Vec<Line>, worries: &mut Vec<(bool, String)>) {
        let db = &self.project.db;
        if c.negate {
            return;
        }
        match &c.cond {
            Cond::HasItem { item, .. } => {
                let Some(def) = db.item(item) else {
                    worries.push((true, format!("Step {n} wants the item {item}, which doesn't exist")));
                    return;
                };
                let name = if def.name.is_empty() { item.clone() } else { def.name.clone() };
                let mut found = 0;
                for p in places.things.iter().filter(|p| p.kind == EntityKind::Item && p.def == *item).take(4) {
                    lines.push(Line::to(format!("{} lies on {} at {},{}", count_of(p.count, &name), p.map, p.tile.0, p.tile.1), Target::Entity(p.map.clone(), p.uid)));
                    found += 1;
                }
                for p in places.things.iter().filter(|p| p.holds.iter().any(|(i, _)| i == item)).take(4) {
                    let who = if p.name.is_empty() { p.def.clone() } else { p.name.clone() };
                    lines.push(Line::to(format!("{name} is in {who} on {} at {},{}", p.map, p.tile.0, p.tile.1), Target::Entity(p.map.clone(), p.uid)));
                    found += 1;
                }
                let sellers: Vec<String> = db.characters.iter().filter(|d| d.shop.as_ref().is_some_and(|s| s.items.iter().any(|i| i.item == *item))).map(|d| d.id.clone()).collect();
                for p in places.things.iter().filter(|p| p.sells.iter().any(|i| i == item) || sellers.contains(&p.def)).take(3) {
                    lines.push(Line::to(format!("{} sells it, on {}", if p.name.is_empty() { &p.def } else { &p.name }, p.map), Target::Entity(p.map.clone(), p.uid)));
                    found += 1;
                }
                for r in db.recipes.iter().filter(|r| r.result == *item).take(3) {
                    lines.push(Line::to(format!("Made by the recipe {}{}", r.id, if r.station.is_empty() { String::new() } else { format!(" at a {}", r.station) }), Target::Def(RefKind::Recipe, r.id.clone())));
                    found += 1;
                }
                let held: Vec<&str> = db.props.iter().filter(|d| d.container.as_ref().is_some_and(|c| c.items.iter().any(|s| s.item == *item)) || d.gather.as_ref().is_some_and(|g| g.loot.iter().any(|l| l.item == *item))).map(|d| d.id.as_str()).collect();
                for p in places.things.iter().filter(|p| p.kind == EntityKind::Prop && held.contains(&p.def.as_str())).take(3) {
                    lines.push(Line::to(format!("{name} comes from {} on {} at {},{}", if p.name.is_empty() { &p.def } else { &p.name }, p.map, p.tile.0, p.tile.1), Target::Entity(p.map.clone(), p.uid)));
                    found += 1;
                }
                let droppers: Vec<&str> = db.characters.iter().filter(|d| d.loot.iter().any(|l| l.item == *item)).map(|d| d.id.as_str()).collect();
                if !droppers.is_empty() {
                    lines.push(Line::plain(format!("Dropped by {}", droppers.iter().take(4).copied().collect::<Vec<_>>().join(", "))));
                    found += 1;
                }
                // What gives it by its events: definitions placed somewhere, places of the maps.
                let gives = |ts: &[Trigger]| {
                    let mut acts = Vec::new();
                    actions_of(ts, &mut acts);
                    acts.iter().any(|a| matches!(a, Action::GiveItem { item: i, .. } if i == item))
                };
                let giving: Vec<&str> = db.props.iter().filter(|d| gives(&d.triggers)).map(|d| d.id.as_str()).chain(db.characters.iter().filter(|d| gives(&d.triggers)).map(|d| d.id.as_str())).collect();
                for p in places.things.iter().filter(|p| p.kind != EntityKind::Item && giving.contains(&p.def.as_str())).take(3) {
                    lines.push(Line::to(format!("{} gives it (its events), on {} at {},{}", if p.name.is_empty() { &p.def } else { &p.name }, p.map, p.tile.0, p.tile.1), Target::Entity(p.map.clone(), p.uid)));
                    found += 1;
                }
                for (t, place, _) in places.actions.iter().filter(|(.., a)| matches!(a, Action::GiveItem { item: i, .. } if i == item)).take(3) {
                    lines.push(Line::to(format!("Given by {place}"), t.clone()));
                    found += 1;
                }
                // (Given by a script or another quest is a way too; not listed one by one.)
                let given = self.project.script_files().iter().any(|f| std::fs::read_to_string(f).is_ok_and(|s| rustpg_engine::script_refs::id_refs(&s).iter().any(|(a, _)| a.func == "give_item" && a.value == *item)))
                    || db.quests.iter().any(|q| q.rewards.items.iter().any(|r| r.item == *item));
                if found == 0 && given {
                    lines.push(Line::plain(format!("{name} is given by an event or a script")));
                } else if found == 0 {
                    worries.push((true, format!("Step {n} wants {name}, but no map has it, nobody sells or drops it, and nothing gives it")));
                }
            }
            Cond::Defeated { character, count, .. } => {
                self.foes(character, *count as u32, n, places, lines, worries);
            }
            Cond::Quest { quest, .. } => {
                if db.quest(quest).is_some() {
                    lines.push(Line::to(format!("The quest {} is told in its own tab", db.quest(quest).map_or(quest.as_str(), |q| q.title.as_str())), Target::Def(RefKind::Quest, quest.clone())));
                } else {
                    worries.push((true, format!("Step {n} waits for the quest {quest}, which doesn't exist")));
                }
            }
            Cond::Flag { name } | Cond::Var { name, .. } => {
                let kind = if matches!(c.cond, Cond::Flag { .. }) { crate::names::NameKind::Flag } else { crate::names::NameKind::Variable };
                let all = survey.get_or_init(|| self.survey_names());
                let setters: Vec<crate::names::NameUse> = all.iter().find(|x| x.kind == kind && x.name == *name).map(|x| x.uses.iter().filter(|u| u.how == crate::names::How::Set).cloned().collect()).unwrap_or_default();
                if setters.is_empty() {
                    worries.push((true, format!("Step {n} waits for the {} {name}, but nothing sets it", kind.label())));
                    return;
                }
                lines.push(Line::plain(format!("The {} {name} is set by:", kind.label())));
                let mut functions = Vec::new();
                for u in setters.iter().take(5) {
                    lines.push(Line::to(format!("  {}", u.place), u.target.clone()));
                    if let Target::Script(path, at) = &u.target {
                        if let Some(f) = std::fs::read_to_string(path).ok().and_then(|src| function_around(&src, *at)) {
                            functions.push(f);
                        }
                    }
                }
                // A script function run when something is defeated: those are the foes to count.
                for f in functions {
                    let defs: Vec<String> = db.characters.iter().filter(|d| defeat_functions(&d.triggers).contains(&f)).map(|d| d.id.clone()).collect();
                    for d in &defs {
                        lines.push(Line::plain(format!("  {f}() runs when a {} is defeated", names_or(db, d))));
                        self.foes(d, 0, n, places, lines, worries);
                    }
                    let own: Vec<&Placed> = places.things.iter().filter(|p| p.on_defeat.contains(&f) && !defs.contains(&p.def)).collect();
                    if !own.is_empty() {
                        lines.push(Line::plain(format!("  {f}() runs when one of {} placed characters is defeated: {}", own.len(), by_map(own.iter().map(|p| (p.map.as_str(), 1))))));
                    }
                }
            }
            _ => {}
        }
    }

    /// How many of character `def` there are (placed, and brought by spawners and encounters),
    /// against `wanted` (0: as many as there are).
    fn foes(&self, def: &str, wanted: u32, n: usize, places: &Places, lines: &mut Vec<Line>, worries: &mut Vec<(bool, String)>) {
        let db = &self.project.db;
        let name = names_or(db, def);
        if db.character(def).is_none() {
            worries.push((true, format!("Step {n} counts the character {def}, which doesn't exist")));
            return;
        }
        let placed: Vec<&Placed> = places.things.iter().filter(|p| p.kind == EntityKind::Character && p.def == def).collect();
        let zones: Vec<(&PlacedZone, u32)> = places.zones.iter().filter_map(|z| z.brings.iter().find(|(c, _)| c == def).map(|(_, k)| (z, *k))).collect();
        let total = placed.len() as u32 + zones.iter().map(|(_, k)| *k).sum::<u32>();
        let mut text = format!("{name}: {} placed", placed.len());
        if !placed.is_empty() {
            text += &format!(" on {}", by_map(placed.iter().map(|p| (p.map.as_str(), 1))));
        }
        if !zones.is_empty() {
            text += &format!(", {} brought by spawner and encounter zones on {}", zones.iter().map(|(_, k)| *k).sum::<u32>(), by_map(zones.iter().map(|(z, k)| (z.map.as_str(), *k))));
        }
        let to = placed.first().map(|p| Target::Entity(p.map.clone(), p.uid)).or_else(|| zones.first().map(|(z, _)| Target::Zone(z.map.clone(), z.uid)));
        lines.push(Line { text, to });
        // (Spawners may bring more again: their count is no limit.)
        if total == 0 {
            worries.push((true, format!("Step {n} wants {name} defeated, but none is placed and no spawner brings one")));
        } else if wanted > total && zones.is_empty() {
            worries.push((true, format!("Step {n} wants {wanted} {name} defeated, but there are only {total}")));
        }
    }

    /// The 0.35 designer's *+ Step*: a new last step (its journal line `journal`); a given
    /// quest's new last step waits for a talk back with the giver (also its first: a quest made
    /// new has none, and a step nothing moves on would keep it from being finished). One step.
    pub fn quest_add_step(&mut self, id: &str, journal: &str) -> Result<String, String> {
        let mut q = self.project.db.quest(id).cloned().ok_or_else(|| format!("there is no quest {id}"))?;
        align(&mut q);
        q.stages.push(journal.to_string());
        let back = q.has_giver();
        q.steps.push(QuestStep { done: if back { StepGoal::Talk { character: String::new(), lines: Vec::new(), when: Vec::new(), speaker: String::new() } } else { StepGoal::Manual }, ..Default::default() });
        q.targets.push(QuestTarget::default());
        let n = q.stages.len();
        self.put_quest(q, &format!("{}: step {n} added", self.def_step_name(RefKind::Quest, id, None).trim_end_matches(" changed")))?;
        Ok(format!("Step {n} added{}", if back { ": done by talking to the giver again" } else { "" }))
    }

    /// Step `n` (from 1) one place earlier, with its marker and how it is done. One step.
    pub fn quest_move_step(&mut self, id: &str, n: usize) -> Result<String, String> {
        let mut q = self.project.db.quest(id).cloned().ok_or_else(|| format!("there is no quest {id}"))?;
        if n < 2 || n > q.stages.len() {
            return Err(format!("step {n} can't move up (the quest has {})", crate::words::count_of(q.stages.len(), "step")));
        }
        align(&mut q);
        q.stages.swap(n - 2, n - 1);
        q.targets.swap(n - 2, n - 1);
        q.steps.swap(n - 2, n - 1);
        self.put_quest(q, &format!("{}: step {n} moved up", self.def_step_name(RefKind::Quest, id, None).trim_end_matches(" changed")))?;
        Ok(format!("Step {n} is step {} now (events and scripts that set stages by number may need a look)", n - 1))
    }

    /// Step `n` (from 1) taken away, with its marker and how it is done. One step.
    pub fn quest_remove_step(&mut self, id: &str, n: usize) -> Result<String, String> {
        let mut q = self.project.db.quest(id).cloned().ok_or_else(|| format!("there is no quest {id}"))?;
        if n < 1 || n > q.stages.len() {
            return Err(format!("there is no step {n} (the quest has {})", crate::words::count_of(q.stages.len(), "step")));
        }
        align(&mut q);
        q.stages.remove(n - 1);
        q.targets.remove(n - 1);
        q.steps.remove(n - 1);
        self.put_quest(q, &format!("{}: step {n} removed", self.def_step_name(RefKind::Quest, id, None).trim_end_matches(" changed")))?;
        Ok(format!("Step {n} removed; the later ones moved up"))
    }

    /// Step `n` (from 1) done when the player has `count` of `item` (the form's *Done when › these
    /// conditions hold › Has item*): the step moves on as soon as they carry them. Replaces how the
    /// step was done before. One step.
    pub fn quest_step_has_item(&mut self, id: &str, n: usize, item: &str, count: u32) -> Result<String, String> {
        let mut q = self.project.db.quest(id).cloned().ok_or_else(|| format!("there is no quest {id}"))?;
        if n < 1 || n > q.stages.len() {
            return Err(format!("there is no step {n} (the quest has {})", crate::words::count_of(q.stages.len(), "step")));
        }
        let name = self.project.db.item(item).map(|d| d.name.clone()).ok_or_else(|| format!("there is no item {item}"))?;
        let count = count.max(1);
        align(&mut q);
        q.steps[n - 1].done = StepGoal::Conditions(vec![Condition { cond: Cond::HasItem { item: item.to_string(), count }, negate: false }]);
        self.put_quest(q, &format!("{}: step {n} done with an item", self.def_step_name(RefKind::Quest, id, None).trim_end_matches(" changed")))?;
        Ok(format!("Step {n} is done when the player has {}", if count == 1 { name } else { format!("{count} x {name}") }))
    }

    fn put_quest(&mut self, mut q: QuestDef, step: &str) -> Result<(), String> {
        // (Trailing empty markers and steps aren't written, as the designer did.)
        while q.targets.last().is_some_and(|t| t.map.is_empty() && t.name.is_empty()) {
            q.targets.pop();
        }
        while q.steps.last().is_some_and(QuestStep::is_empty) {
            q.steps.pop();
        }
        let value = serde_json::to_value(&q).map_err(|e| e.to_string())?;
        let id = q.id.clone();
        self.begin(step);
        self.set_def_value(RefKind::Quest, &id, value)?;
        self.defs_dirty = true;
        Ok(())
    }
}

/// The three lists of a quest's steps as long as its journal lines.
fn align(q: &mut QuestDef) {
    let n = q.stages.len();
    q.targets.resize(n, QuestTarget::default());
    q.steps.resize(n, QuestStep::default());
}

fn names_or(db: &rustpg_engine::defs::Database, def: &str) -> String {
    db.character(def).map(|d| d.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| def.to_string())
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// A text cut for a line of the story.
fn short(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 80 {
        format!("{}...", one.chars().take(78).collect::<String>())
    } else {
        one
    }
}

/// A condition as the script's line names it: `has:key`, `flag:shrine_lit`, `var:pest_rats`.
fn cond_key(c: &Condition) -> String {
    match &c.cond {
        Cond::HasItem { item, .. } => format!("has:{item}"),
        Cond::Flag { name } => format!("flag:{name}"),
        Cond::Var { name, .. } => format!("var:{name}"),
        Cond::Defeated { character, .. } => format!("defeat:{character}"),
        Cond::Quest { quest, .. } => format!("quest:{quest}"),
        other => serde_json::to_value(other).ok().and_then(|v| match v {
            Value::Object(m) => m.keys().next().cloned(),
            Value::String(s) => Some(s),
            _ => None,
        }).unwrap_or_default().to_lowercase(),
    }
}

/// What a marker points at: the thing or zone of that name on its map, or a character of that
/// name whose schedule brings it there (where it is placed).
fn marker_place(places: &Places, t: &QuestTarget) -> Option<Target> {
    let (map, name) = (t.map.trim(), t.name.trim());
    places
        .things
        .iter()
        .find(|p| p.map == map && p.name == name)
        .or_else(|| places.things.iter().find(|p| p.name == name && p.visits.iter().any(|v| v == map)))
        .map(|p| Target::Entity(p.map.clone(), p.uid))
        .or_else(|| places.zones.iter().find(|z| z.map == map && z.name == name).map(|z| Target::Zone(z.map.clone(), z.uid)))
}

/// The script function whose text holds char `at` of `src`.
fn function_around(src: &str, at: usize) -> Option<String> {
    let byte = crate::scripts::byte_of(src, at);
    rustpg_engine::script_refs::functions(src).into_iter().rfind(|f| f.at <= byte).map(|f| f.name)
}

/// The 0.35 designer's line: "Given by Elder Rowan  ·  after The Strange Lights  ·  3 steps  ·  25 Coin, 300 XP".
fn summary(q: &QuestDef, giver: &str, before: &[Line], db: &rustpg_engine::defs::Database) -> String {
    let mut parts = Vec::new();
    if q.has_giver() {
        parts.push(format!("Given by {giver}"));
        parts.extend(before.iter().map(|l| l.text.replacen("After", "after", 1)));
        let others = q.requires.iter().filter(|c| !matches!(c.cond, Cond::Quest { check: QuestCheck::Completed, .. }) || c.negate).count();
        if others > 0 {
            parts.push(plural(others, "more condition"));
        }
    } else {
        parts.push("Started by events or scripts".into());
    }
    parts.push(plural(q.stages.len(), "step"));
    let mut reward: Vec<String> = q.rewards.items.iter().map(|i| count_of(i.count, &db.item(&i.item).map(|d| d.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| i.item.clone()))).collect();
    if q.xp > 0 {
        reward.push(format!("{} XP", q.xp));
    }
    if !q.rewards.actions.is_empty() {
        reward.push(plural(q.rewards.actions.len(), "more action"));
    }
    if !reward.is_empty() {
        parts.push(reward.join(", "));
    }
    parts.join("  ·  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Workspace {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        Workspace::new(root, crate::Gpu::No).unwrap()
    }

    #[test]
    fn the_strange_lights_are_told_with_giver_key_shrine_and_reward() {
        let ws = example();
        let s = ws.quest_story("strange_lights").unwrap();
        assert_eq!(s.summary, "Given by Elder Rowan  ·  3 steps  ·  25 x Gold Piece, 300 XP, 2 more actions");
        // The giver: his character, and where he stands, with the way there.
        assert!(s.giver[0].text.starts_with("Given by Elder Rowan (the character "), "{:?}", s.giver);
        let at = s.giver.iter().find(|l| l.text.starts_with("Elder Rowan stands on village at ")).unwrap_or_else(|| panic!("{:?}", s.giver));
        assert!(matches!(&at.to, Some(Target::Entity(m, _)) if m == "village"));
        assert!(s.offer.iter().any(|l| l.text.starts_with("Asks \"Would you investigate the old shrine for us?\": answering \"Of course!\" starts it")), "{:?}", s.offer);
        // Step 1: the key, in the chest of the elder's house; its marker leads to that chest.
        let one = &s.steps[0];
        assert_eq!(one.short, "has:key");
        assert!(one.lines.iter().any(|l| l.text.contains(" is in gate_key_chest on house at ")), "{:?}", one.lines);
        assert!(one.lines.iter().any(|l| l.text == "Its marker points at gate_key_chest on house" && l.to.is_some()));
        // Step 2: the flag, and what sets it.
        assert_eq!(s.steps[1].short, "flag:shrine_lit");
        assert!(s.steps[1].lines.iter().any(|l| l.text == "The flag shrine_lit is set by:"), "{:?}", s.steps[1].lines);
        // Step 3: back to the giver.
        assert_eq!(s.steps[2].short, "talk:elder");
        // It leads on; nothing keeps a player from it.
        assert!(s.after.iter().any(|l| l.text.starts_with("Then ")), "{:?}", s.after);
        assert!(s.worries.iter().all(|w| !w.0), "{:?}", s.worries);
        let line = s.status(ws.project.db.quest("strange_lights").unwrap());
        assert!(line.starts_with("strange_lights giver=elder@village:") && line.contains(" offer=asks steps=3[1:has:key 2:flag:shrine_lit 3:talk:elder] rewards=coin*25,300xp "), "{line}");
    }

    #[test]
    fn pest_control_counts_the_giant_rats_through_the_script_that_counts_them() {
        let ws = example();
        let s = ws.quest_story("pest_control").unwrap();
        assert!(s.giver.iter().any(|l| l.text.starts_with("Tilda stands on shop at ")), "{:?}", s.giver);
        // The variable is set in a script function, which the giant rats run when defeated:
        // those are counted on the maps.
        let lines: Vec<&str> = s.steps[0].lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(s.steps[0].short, "var:pest_rats");
        assert!(lines.iter().any(|l| l.contains("rat_defeated() runs when a Giant Rat is defeated")), "{lines:#?}");
        assert!(lines.iter().any(|l| l.starts_with("Giant Rat: ") && l.contains(" placed")), "{lines:#?}");
        assert!(s.worries.iter().all(|w| !w.0), "{:?}", s.worries);
    }

    #[test]
    fn every_quest_of_the_example_is_told_and_a_broken_one_is_worried_about() {
        let mut ws = example();
        for q in ws.project.db.quests.clone() {
            let s = ws.quest_story(&q.id).unwrap();
            assert_eq!(s.steps.len(), q.stages.len());
            assert!(s.worries.iter().all(|w| !w.0), "{}: {:?}", q.id, s.worries);
        }
        // (In memory only: nothing is saved.)
        let mut q = ws.project.db.quest("strange_lights").unwrap().clone();
        q.giver = "nobody_here".into();
        q.targets[1].name = "no_shrine".into();
        q.steps[0].done = StepGoal::Conditions(vec![Condition { cond: Cond::HasItem { item: "no_such_item".into(), count: 1 }, negate: false }]);
        q.rewards.items[0].item = "no_coin".into();
        let k = ws.project.db.quests.iter().position(|x| x.id == q.id).unwrap();
        ws.project.db.quests[k] = q;
        let s = ws.quest_story("strange_lights").unwrap();
        let w: Vec<&str> = s.worries.iter().map(|w| w.1.as_str()).collect();
        for want in ["Its giver \"nobody_here\" is neither", "Step 2's marker names \"no_shrine\" on map forest", "Step 1 wants the item no_such_item, which doesn't exist", "Its reward no_coin doesn't exist"] {
            assert!(w.iter().any(|x| x.starts_with(want)), "{want}: {w:#?}");
        }
        // A quest without a giver that nothing starts.
        ws.project.db.quests.push(QuestDef { id: "lonely".into(), title: "Lonely".into(), stages: vec!["Wait".into()], ..Default::default() });
        ws.project.db.reindex();
        let s = ws.quest_story("lonely").unwrap();
        assert!(s.worries.iter().any(|w| w.0 && w.1.starts_with("Nothing starts it")), "{:?}", s.worries);
        assert!(s.summary.starts_with("Started by events or scripts"));
    }

    /// The project check and the quest's tab tell one truth: a step that waits for the giver of
    /// a quest without one is an error in both, once each (not doubled after the check).
    #[test]
    fn the_check_lists_what_the_quests_tab_worries_about() {
        let dir = std::env::temp_dir().join(format!("rustpg-quests-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let talk = QuestStep { done: StepGoal::Talk { character: String::new(), lines: Vec::new(), when: Vec::new(), speaker: String::new() }, ..Default::default() };
        ws.project.db.quests.push(QuestDef { id: "ring".into(), title: "The ring".into(), stages: vec!["Find it".into(), "Bring it back".into()], steps: vec![QuestStep::default(), talk], ..Default::default() });
        ws.project.db.reindex();
        ws.refresh_refs();
        let tab = ws.quest_story("ring").unwrap().worries;
        let want = "Step 2 waits for a talk with the giver, but the quest has no giver";
        assert!(tab.iter().any(|w| w.0 && w.1 == want), "{tab:?}");
        ws.refresh_problems();
        let lines: Vec<String> = ws.problems.list.iter().map(|p| p.line()).collect();
        assert!(lines.contains(&format!("error [definitions] quest ring: {want}")), "{lines:#?}");
        // Every worry of the tab is in the check, errors as errors, and leads to the quest.
        for (error, text) in &tab {
            let p = ws.problems.list.iter().find(|p| p.text == *text).unwrap_or_else(|| panic!("{text}: {lines:#?}"));
            assert_eq!(p.severity == crate::problems::Severity::Error, *error);
            assert_eq!(p.target, Target::Def(RefKind::Quest, "ring".into()));
        }
        assert!(ws.problems.counts().0 >= 2, "and nothing starts it: {lines:#?}");
        // After the check the tab says each once.
        let after = ws.quest_story("ring").unwrap().worries;
        assert_eq!(after, tab, "nothing doubled");
        // What the check found of its own is said as it was written: a whole sentence stays one
        // ("It Nothing starts it" was said), a part of one is about the quest.
        let quest = Target::Def(RefKind::Quest, "ring".into());
        let first = ws.problems.list.iter().position(|p| p.target == quest).unwrap();
        let mut sentence = ws.problems.list[first].clone();
        sentence.text = "Nothing gives it in this test".into();
        let mut part = sentence.clone();
        part.text = "is looked at in this test".into();
        ws.problems.list.extend([sentence, part]);
        let said = ws.quest_story("ring").unwrap().worries;
        assert!(said.iter().any(|w| w.1 == "Nothing gives it in this test") && said.iter().any(|w| w.1 == "It is looked at in this test"), "{said:?}");
        // A check made before the project changed says nothing in the tab: the tab is told from
        // the project as it is, and it says the opposite once the giver is picked.
        ws.problems.stale = true;
        let stale = ws.quest_story("ring").unwrap().worries;
        assert!(!stale.iter().any(|w| w.1.contains("in this test")), "{stale:?}");
        assert_eq!(stale, ws.quest_told("ring", &ws.places()).unwrap().worries);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn steps_are_added_moved_and_removed_with_their_markers_each_one_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-quests-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.project.db.quests.push(QuestDef { id: "ashes".into(), title: "Ashes".into(), stages: vec!["Find the ashes".into()], giver: "elder".into(), targets: vec![QuestTarget { map: "start".into(), name: "urn".into() }], ..Default::default() });
        ws.project.db.reindex();
        ws.history_frame(None);
        let before = ws.timeline.done.len();
        // A second step of a given quest: back to the giver.
        assert_eq!(ws.quest_add_step("ashes", "Bring them back").unwrap(), "Step 2 added: done by talking to the giver again");
        ws.history_frame(None);
        let q = ws.project.db.quest("ashes").unwrap().clone();
        assert_eq!(q.stages, ["Find the ashes", "Bring them back"]);
        assert!(matches!(q.steps[1].done, StepGoal::Talk { .. }));
        assert_eq!(ws.timeline.done.len(), before + 1);
        assert_eq!(ws.timeline.done.last().unwrap().label, "Ashes: step 2 added");
        // Moved up: the marker moves with its step.
        ws.quest_move_step("ashes", 2).unwrap();
        ws.history_frame(None);
        let q = ws.project.db.quest("ashes").unwrap().clone();
        assert_eq!(q.stages, ["Bring them back", "Find the ashes"]);
        assert_eq!(q.targets[1].name, "urn");
        assert!(q.targets[0].name.is_empty() && matches!(q.steps[0].done, StepGoal::Talk { .. }));
        // Removed, and undone.
        ws.quest_remove_step("ashes", 1).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.project.db.quest("ashes").unwrap().stages, ["Find the ashes"]);
        assert!(ws.quest_remove_step("ashes", 5).is_err() && ws.quest_move_step("ashes", 1).is_err());
        ws.undo();
        assert_eq!(ws.project.db.quest("ashes").unwrap().stages, ["Bring them back", "Find the ashes"]);
        // Step 2 done when the player has two of an item: its conditions, told in the story; one step.
        ws.history_frame(None);
        ws.project.db.items.push(rustpg_engine::defs::ItemDef { name: "Ash urn".into(), ..rustpg_engine::defs::ItemDef::fresh("ash_urn") });
        ws.project.db.reindex();
        let item = ("ash_urn".to_string(), "Ash urn".to_string());
        let before = ws.timeline.done.len();
        assert_eq!(ws.quest_step_has_item("ashes", 2, &item.0, 2).unwrap(), format!("Step 2 is done when the player has 2 x {}", item.1));
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), before + 1);
        assert_eq!(ws.timeline.done.last().unwrap().label, "Ashes: step 2 done with an item");
        let q = ws.project.db.quest("ashes").unwrap().clone();
        assert!(matches!(&q.steps[1].done, StepGoal::Conditions(c) if c.len() == 1 && c[0].cond == Cond::HasItem { item: item.0.clone(), count: 2 }), "{:?}", q.steps[1].done);
        assert_eq!(ws.quest_story("ashes").unwrap().steps[1].short, format!("has:{}", item.0));
        assert!(ws.quest_step_has_item("ashes", 3, &item.0, 1).is_err() && ws.quest_step_has_item("ashes", 1, "no_such_item", 1).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
