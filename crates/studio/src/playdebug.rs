//! The Play tab's *Debug* panel: what is drawn over the running game (zones, hitboxes, use spots, ways, senses:
//! `rustpg_engine::runtime::Overlays`), and what its events did (`Game::recorded_events`): which run now, what changed in the
//! last seconds and through which event, the last events with their place as a link, and one of them action by action. An
//! event is only looked at, back and forward: nothing here changes the game.

use eframe::egui;
use rustpg_engine::defs::Database;
use rustpg_engine::refactor::RefKind;
use rustpg_engine::runtime::{quest_said, Cause, Change, Did, Event, Game, Overlays, What, Whose};
use rustpg_engine::state::WorldState;

use crate::play::PlayAsk;

/// Seconds of the game's clock for which a change is marked.
const RECENT: f64 = 10.0;
/// Events `playdebug` prints: the last ones.
const PRINTED: usize = 20;
/// Said when an event's place is asked for and it has none.
pub const NO_PLACE: &str = "That event has no place in the project: the game did it of itself, or whose it was came in play";

/// The overlays' switches: their names for scripts (`Overlays::NAMES`), their labels and what they show.
const SWITCHES: [(&str, &str, &str); 5] = [
    ("zones", "Zones and events", "The map's zones with their names and what their events wait for, placed things with events of their own, the map's own events at the left edge"),
    ("hitboxes", "Hitboxes", "What stops walking: blocked tiles, scenery, and the box of every character, prop and item"),
    ("spots", "Use spots", "Where a seat, a bed or a workplace is used from, and the way its user faces"),
    ("paths", "Ways", "The ways characters are walking now, and where to"),
    ("senses", "Sight and senses", "How far hunting creatures see the party now, by the light, and what they sense without seeing"),
];

/// What the panel shows of a running game.
pub struct Look<'a> {
    /// The newest last.
    events: Vec<&'a Event>,
    /// The last change of everything that changed, the newest first.
    changes: Vec<&'a Change>,
    clock: f64,
    /// The events under way and the actions each still has to do.
    running: Vec<(u32, usize)>,
    world: &'a WorldState,
    db: &'a Database,
}

impl<'a> Look<'a> {
    pub fn of(game: &'a Game) -> Look<'a> {
        let mut changes: Vec<&Change> = game.recorded_changes().collect();
        changes.sort_by(|a, b| b.when.total_cmp(&a.when));
        Look { events: game.recorded_events().collect(), changes, clock: game.recorded_clock(), running: game.running_events(), world: &game.world, db: &game.project.db }
    }

    fn event(&self, id: u32) -> Option<&'a Event> {
        self.events.iter().rev().find(|e| e.id == id).copied()
    }

    fn change(&self, what: What, name: &str) -> Option<&'a Change> {
        self.changes.iter().find(|c| c.what == what && c.name == name).copied()
    }

    /// Seconds since a change, while it still counts as new.
    fn recent(&self, c: &Change) -> Option<f64> {
        let age = (self.clock - c.when).max(0.0);
        (age < RECENT).then_some(age)
    }

    fn name(&self, kind: RefKind, id: &str) -> Option<String> {
        let db = self.db;
        let name = match kind {
            RefKind::Item => db.item(id).map(|d| &d.name),
            RefKind::Prop => db.prop(id).map(|d| &d.name),
            RefKind::Character => db.character(id).map(|d| &d.name),
            RefKind::Quest => db.quest(id).map(|d| &d.title),
            _ => None,
        };
        name.filter(|n| !n.is_empty()).cloned()
    }

    /// What set the event off: `the player uses it or talks to it`, `Quest Lost ring`, `Timer bomb`.
    fn cause(&self, e: &Event) -> String {
        let named = |kind, id: &str| self.name(kind, id).unwrap_or_else(|| id.to_string());
        match &e.cause {
            Cause::Trigger { on, .. } => editor_core::events::trigger_summary(&serde_json::to_value(on).unwrap_or_default(), &|k, id| self.name(k, id)),
            Cause::Quest(id) => format!("Quest {}", named(RefKind::Quest, id)),
            Cause::Common(id) => format!("Common event {id}"),
            Cause::Timer(name) => format!("Timer {name}"),
            Cause::Game => "The game itself".into(),
        }
    }

    /// Whose the event is, and where: `village, Mira`, `village, zone gate`, `item bell`.
    fn place(&self, e: &Event) -> String {
        let owner = e.owner.as_ref().map(|(_, n)| n.as_str()).unwrap_or("?");
        match &e.cause {
            Cause::Trigger { whose, .. } => match whose {
                Whose::Placed { map, .. } => format!("{map}, {owner}"),
                Whose::Definition { def, .. } => format!("{}, {owner} ({def})", e.map),
                Whose::Zone { map, name, uid } => format!("{map}, zone {}", if name.is_empty() { format!("#{uid}") } else { name.clone() }),
                Whose::Map(map) => format!("{map}, the map"),
                Whose::Item(id) => format!("item {}", self.name(RefKind::Item, id).unwrap_or_else(|| id.clone())),
            },
            _ if e.owner.is_some() => format!("{}, {owner}", e.map),
            _ => e.map.clone(),
        }
    }

    /// Each action of the event in a sentence.
    fn steps(&self, e: &Event) -> Vec<String> {
        e.steps.iter().map(|s| editor_core::events::action_summary(&serde_json::to_value(&s.action).unwrap_or_default(), &|k, id| self.name(k, id))).collect()
    }

    /// What a script reads: a line for every change still new, then one for each of the last events, the newest last.
    pub fn lines(&self) -> Vec<String> {
        let by = |c: &Change| if c.event == 0 { "by no event".to_string() } else { format!("by event {}", c.event) };
        let mut out: Vec<String> = self.changes.iter().rev().filter_map(|c| self.recent(c).map(|age| format!("changed {age:.1} s ago {}: {}", by(c), c.said()))).collect();
        out.extend(self.events[self.events.len().saturating_sub(PRINTED)..].iter().map(|e| self.line(e)));
        out
    }

    /// An event in one line: its number, when, where, what set it off, its actions and what each did.
    fn line(&self, e: &Event) -> String {
        let did: Vec<String> = (e.steps.iter().zip(self.steps(e)))
            .map(|(s, said)| if s.changes.is_empty() { format!("{said}{}", went(s)) } else { format!("{said}{} [{}]", went(s), s.changes.iter().map(Change::said).collect::<Vec<_>>().join("; ")) })
            .collect();
        let from = if e.from == 0 { String::new() } else { format!(" (set off by {})", e.from) };
        format!("event {}: {:.1} s  {}  {}{from}: {}", e.id, e.at, self.place(e), self.cause(e), did.join(" | ")).replace('\n', " ")
    }

    /// The event with this number, or the last one whose line has this text.
    pub fn find(&self, asked: &str) -> Option<&'a Event> {
        match asked.parse() {
            Ok(id) => self.event(id),
            Err(_) => self.events.iter().rev().find(|e| !asked.is_empty() && self.line(e).contains(asked)).copied(),
        }
    }
}

/// How an *If* or a check went, and whether the event waited for the action.
fn went(s: &Did) -> &'static str {
    match s.branch {
        Some(true) => " (it held)",
        Some(false) => " (it didn't hold)",
        None if s.waits => " (waited for)",
        None => "",
    }
}

/// The panel's own state.
#[derive(Default)]
pub struct Debug {
    /// What is drawn over the game (also while the panel is closed).
    pub overlays: Overlays,
    /// The event looked at (its number; 0 = none) and which of its actions, from 0.
    pub event: u32,
    pub step: usize,
    /// What the lists of flags, variables and quests are searched for.
    filter: String,
    /// The sentences of the picked event's actions, made again when it has done more.
    said: (u32, Vec<String>),
}

impl Debug {
    pub fn pick(&mut self, event: u32) {
        (self.event, self.step) = (event, 0);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, look: &Look, asks: &mut Vec<PlayAsk>) {
        ui.add_space(4.0);
        ui.strong("Drawn over the game");
        ui.horizontal_wrapped(|ui| {
            for (name, label, help) in SWITCHES {
                if let Some(on) = self.overlays.get_mut(name) {
                    ui.checkbox(on, label).on_hover_text(help);
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("play debug").auto_shrink([false, false]).show(ui, |ui| {
            self.running(ui, look);
            self.just_now(ui, look);
            self.events(ui, look, asks);
            self.picked(ui, look, asks);
            self.held(ui, look);
        });
    }

    fn running(&mut self, ui: &mut egui::Ui, look: &Look) {
        ui.strong("Running now");
        if look.running.is_empty() {
            ui.weak("No event.");
        }
        for (id, left) in &look.running {
            let Some(e) = look.event(*id) else { continue };
            let doing = e.steps.last().map_or("", |s| s.action.label());
            let left = if *left == 0 { String::new() } else { format!(", {left} to go") };
            let text = format!("{id}: {} · {}: {doing}{left}", look.cause(e), look.place(e));
            if ui.add(egui::Button::selectable(self.event == *id, text.as_str()).truncate()).on_hover_text(&text).clicked() {
                self.pick(*id);
            }
        }
    }

    /// A change's age, and the event it came from, a click on which picks it.
    fn by(&mut self, ui: &mut egui::Ui, look: &Look, c: &Change) {
        ui.weak(format!("{:.0} s ago", (look.clock - c.when).max(0.0)));
        if c.event == 0 {
            ui.weak("by no event").on_hover_text("The player, a fight, a window of the game or the State panel changed it");
        } else if ui.link(format!("by event {}", c.event)).on_hover_text("Shows the event below").clicked() {
            self.pick(c.event);
        }
    }

    /// What changed in the last seconds, of every kind.
    fn just_now(&mut self, ui: &mut egui::Ui, look: &Look) {
        ui.add_space(6.0);
        let recent: Vec<&Change> = look.changes.iter().filter(|c| look.recent(c).is_some()).copied().collect();
        ui.strong(format!("Changed just now ({})", recent.len()));
        if recent.is_empty() {
            ui.weak(format!("Nothing in the last {RECENT:.0} seconds."));
        }
        for c in recent {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().warn_fg_color, c.said());
                self.by(ui, look, c);
            });
        }
    }

    /// The last events, the newest at the top: a click on one shows it, one on its place goes there.
    fn events(&mut self, ui: &mut egui::Ui, look: &Look, asks: &mut Vec<PlayAsk>) {
        ui.add_space(6.0);
        ui.strong(format!("Last events ({})", look.events.len()));
        if look.events.is_empty() {
            ui.weak("None yet. Every event that runs is listed here with what it did.");
            return;
        }
        let row = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical().id_salt("last events").auto_shrink([false, true]).max_height(9.0 * (row + ui.spacing().item_spacing.y)).show_rows(ui, row, look.events.len(), |ui, rows| {
            for k in rows {
                let e = look.events[look.events.len() - 1 - k];
                ui.horizontal(|ui| {
                    ui.weak(format!("{:.1} s", e.at)).on_hover_text("The game's play time");
                    if ui.link(look.place(e)).on_hover_text("Click: where the event is written, in the editor").clicked() {
                        asks.push(PlayAsk::Event(Box::new(e.clone())));
                    }
                    let changes: usize = e.steps.iter().map(|s| s.changes.len()).sum();
                    let times = if e.times > 1 { format!(", {} times", e.times) } else { String::new() };
                    let what = if changes == 0 { String::new() } else { format!(" · {changes} changed") };
                    let text = format!("{}: {}{what}{times}", e.id, look.cause(e));
                    if ui.add(egui::Button::selectable(self.event == e.id, text.as_str()).truncate()).on_hover_text(&text).clicked() {
                        self.pick(e.id);
                    }
                });
            }
        });
    }

    /// The picked event: its actions, the one looked at marked, and all it had done until then.
    fn picked(&mut self, ui: &mut egui::Ui, look: &Look, asks: &mut Vec<PlayAsk>) {
        ui.add_space(6.0);
        if self.event == 0 {
            ui.weak("A click on an event shows its actions and what each did.");
            return;
        }
        let Some(e) = look.event(self.event) else {
            ui.weak(format!("Event {} is no longer kept.", self.event));
            return;
        };
        if self.said.0 != e.id || self.said.1.len() != e.steps.len() {
            self.said = (e.id, look.steps(e));
        }
        self.step = self.step.min(e.steps.len().saturating_sub(1));
        ui.strong(format!("Event {}: {}", e.id, look.cause(e)));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Go to it").on_hover_text("Where the event is written, in the editor").clicked() {
                asks.push(PlayAsk::Event(Box::new(e.clone())));
            }
            ui.weak(look.place(e));
            if e.from != 0 && ui.link(format!("set off by event {}", e.from)).clicked() {
                self.pick(e.from);
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(self.step > 0, egui::Button::new("Back")).on_hover_text("The action before. Only looked at: the game stays as it is").clicked() {
                self.step -= 1;
            }
            if ui.add_enabled(self.step + 1 < e.steps.len(), egui::Button::new("Forward")).on_hover_text("The next action").clicked() {
                self.step += 1;
            }
            ui.label(format!("Action {} of {}", self.step + 1, e.steps.len()));
        });
        let mut at = None;
        for (k, (s, said)) in e.steps.iter().zip(&self.said.1).enumerate() {
            let text = format!("{}. {}{}", k + 1, said.lines().next().unwrap_or(""), went(s));
            let text = if k > self.step { egui::RichText::new(&text).weak() } else { egui::RichText::new(&text) };
            if ui.add(egui::Button::selectable(k == self.step, text).truncate()).on_hover_text(said).clicked() {
                at = Some(k);
            }
            for c in &s.changes {
                ui.indent(("change", k), |ui| ui.colored_label(if k > self.step { ui.visuals().weak_text_color() } else { ui.visuals().warn_fg_color }, c.said()));
            }
        }
        if e.more > 0 {
            ui.weak(format!("… and {} actions more", e.more));
        }
        self.step = at.unwrap_or(self.step);
        let until: Vec<String> = e.steps.iter().take(self.step + 1).flat_map(|s| &s.changes).map(Change::said).collect();
        ui.weak(if until.is_empty() { "Until here it changed nothing.".to_string() } else { format!("Until here: {}", until.join("; ")) });
    }

    /// The flags, variables and quests, those that changed a moment ago marked.
    fn held(&mut self, ui: &mut egui::Ui, look: &Look) {
        ui.separator();
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search flags, variables and quests").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search flags, variables and quests"));
        let f = self.filter.trim().to_lowercase();
        let story = &look.world.story;
        // (A flag just cleared is no longer among those set: it is shown while its change is new.)
        let cleared = look.changes.iter().filter(|c| c.what == What::Flag && look.recent(c).is_some() && !story.flags.contains(&c.name)).map(|c| (c.name.clone(), "off".to_string()));
        let mut flags: Vec<(String, String)> = story.flags.iter().map(|n| (n.clone(), "on".to_string())).chain(cleared).collect();
        flags.sort();
        let vars = story.vars.iter().map(|(n, v)| (n.clone(), v.to_string())).collect();
        let quests = story.quests.iter().map(|(n, q)| (n.clone(), quest_said(Some(q)))).collect();
        for (title, what, rows) in [("Flags", What::Flag, flags), ("Variables", What::Variable, vars), ("Quests", What::Quest, quests)] {
            egui::CollapsingHeader::new(format!("{title} ({})", rows.len())).id_salt(title).default_open(true).show(ui, |ui| {
                for (name, value) in rows.iter().filter(|(n, _)| f.is_empty() || n.to_lowercase().contains(&f)) {
                    let text = format!("{name}: {value}");
                    match look.change(what, name).filter(|c| look.recent(c).is_some()) {
                        Some(c) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.colored_label(ui.visuals().warn_fg_color, text).on_hover_text(c.said());
                                self.by(ui, look, c);
                            });
                        }
                        None => {
                            ui.label(text);
                        }
                    }
                }
                if rows.is_empty() {
                    ui.weak("None.");
                }
            });
        }
    }

    /// `on|off overlays=zones,paths|- events=N running=ID:LEFT,…|- changed=N event=ID:STEP/STEPS|-`.
    pub fn status(&self, look: &Look, shown: bool) -> String {
        let or_none = |l: Vec<String>| if l.is_empty() { "-".to_string() } else { l.join(",") };
        let drawn = or_none(Overlays::NAMES.iter().filter(|n| self.overlays.get(n) == Some(true)).map(|n| n.to_string()).collect());
        let running = or_none(look.running.iter().map(|(id, left)| format!("{id}:{left}")).collect());
        let changed = look.changes.iter().filter(|c| look.recent(c).is_some()).count();
        let picked = look.event(self.event).map_or("-".to_string(), |e| format!("{}:{}/{}", e.id, (self.step + 1).min(e.steps.len()), e.steps.len()));
        format!("{} overlays={drawn} events={} running={running} changed={changed} event={picked}", if shown { "on" } else { "off" }, look.events.len())
    }
}

/// `playdebug`: what changed in the last seconds and the last events, a line each, then the status; `on|off` shows the panel,
/// `zones|hitboxes|spots|paths|senses|all on|off` what is drawn over the game, `event N|TEXT|-` picks an event by its number or the last whose line has the text,
/// `step K` / `back` / `forward` one of its actions, `goto N|TEXT` goes to where it is written.
pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    let Some(p) = shell.play.as_mut() else { return "failed: no game is running".into() };
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let steps = p.recorded(&p.debug.event.to_string()).map_or(0, |e| e.steps.len());
    match (arg(0), arg(1)) {
        ("", _) => {
            let mut out = p.debug_lines();
            out.push(p.debug_status());
            return out.join("\n[playdebug] ");
        }
        ("on" | "off", _) => p.bar.show_debug = arg(0) == "on",
        ("all", on) => Overlays::NAMES.iter().for_each(|n| {
            if let Some(o) = p.debug.overlays.get_mut(n) {
                *o = on != "off";
            }
        }),
        ("event", "-") => p.debug.pick(0),
        ("event" | "goto", _) => {
            let asked = args[1..].join(" ");
            let Some(e) = p.recorded(&asked).cloned() else { return format!("failed: no event {asked} is kept") };
            if arg(0) == "goto" {
                if shell.ws.event_place(&e).is_none() {
                    return format!("failed: {NO_PLACE}");
                }
                shell.play_asked(PlayAsk::Event(Box::new(e)));
                return "gone to".into();
            }
            p.debug.pick(e.id);
        }
        ("step", k) => match k.parse::<usize>() {
            Ok(k) if (1..=steps).contains(&k) => p.debug.step = k - 1,
            _ => return format!("failed: no action {k} of the picked event, which has {steps}"),
        },
        ("back", _) if p.debug.step > 0 => p.debug.step -= 1,
        ("forward", _) if p.debug.step + 1 < steps => p.debug.step += 1,
        ("back" | "forward", _) => return "failed: there is no action that way".into(),
        (name, on) => match p.debug.overlays.get_mut(name) {
            Some(o) => *o = on != "off",
            None => return format!("failed: playdebug has no '{name}': on, off, {}, all, event, step, back, forward, goto", Overlays::NAMES.join(", ")),
        },
    }
    p.debug_status()
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use rustpg_engine::events::{Action, TriggerOn};

    struct State {
        debug: Debug,
        events: Vec<Event>,
        changes: Vec<Change>,
        clock: f64,
        running: Vec<(u32, usize)>,
        world: WorldState,
        db: Database,
        asks: Vec<PlayAsk>,
    }

    fn look(s: &State) -> Look<'_> {
        Look { events: s.events.iter().collect(), changes: s.changes.iter().collect(), clock: s.clock, running: s.running.clone(), world: &s.world, db: &s.db }
    }

    fn change(what: What, name: &str, from: &str, to: &str, when: f64, event: u32) -> Change {
        Change { what, name: name.into(), from: from.into(), to: to.into(), when, event }
    }

    /// Mira's event 3 (a flag, coins, a line it waits for) set off event 4 of the zone *gate*.
    fn harness() -> Harness<'static, State> {
        let did = |action, waits, changes| Did { action, branch: None, waits, changes };
        let gate = change(What::Flag, "gate_open", "off", "on", 20.0, 3);
        let gold = change(What::Variable, "gold_found", "2", "5", 8.0, 3);
        let mira = Event {
            id: 3,
            cause: Cause::Trigger { on: TriggerOn::Interact, whose: Whose::Placed { map: "village".into(), uid: 7 }, at: 0 },
            owner: Some((7, "Mira".into())),
            map: "village".into(),
            at: 12.34,
            steps: vec![
                did(Action::SetFlag { name: "gate_open".into(), value: true }, false, vec![gate.clone()]),
                did(Action::SetVar { name: "gold_found".into(), op: rustpg_engine::events::VarOp::Add, value: 3 }, false, vec![gold.clone()]),
                did(Action::Wait { seconds: 1.0 }, true, Vec::new()),
            ],
            more: 0,
            from: 0,
            times: 1,
        };
        let mut zone = Event { id: 4, cause: Cause::Trigger { on: TriggerOn::Custom { name: "bell".into() }, whose: Whose::Zone { map: "village".into(), uid: 9, name: "gate".into() }, at: 0 }, owner: None, from: 3, ..mira.clone() };
        zone.steps.truncate(1);
        zone.steps[0].changes.clear();
        let mut world = WorldState::default();
        world.story.flags.extend(["gate_open".to_string(), "met_elder".to_string()]);
        world.story.vars.insert("gold_found".into(), 5);
        let changes = vec![change(What::Flag, "lamp", "on", "off", 21.0, 0), gate, gold];
        let state = State { debug: Debug::default(), events: vec![mira, zone], changes, clock: 22.0, running: vec![(3, 2)], world, db: Database::default(), asks: Vec::new() };
        let mut h = Harness::builder().with_size(egui::vec2(460.0, 1000.0)).build_ui_state(
            |ui, s: &mut State| {
                let mut debug = std::mem::take(&mut s.debug);
                let mut asks = Vec::new();
                debug.show(ui, &look(s), &mut asks);
                s.debug = debug;
                s.asks.extend(asks);
            },
            state,
        );
        h.run();
        h
    }

    /// The switches of what is drawn over the game: all off, each its own.
    #[test]
    fn the_overlays_are_switched_one_by_one() {
        assert_eq!(SWITCHES.map(|s| s.0), Overlays::NAMES);
        let mut h = harness();
        assert!(!h.state().debug.overlays.any());
        for (k, (name, label, _)) in SWITCHES.iter().enumerate() {
            h.get_by_label(label).click();
            h.run();
            let o = h.state().debug.overlays;
            assert_eq!(Overlays::NAMES.iter().filter(|n| o.get(n) == Some(true)).count(), k + 1);
            assert_eq!(o.get(name), Some(true));
        }
    }

    /// The running event, what changed in the last seconds and by which event, and the lists with those marked.
    #[test]
    fn what_changed_just_now_is_marked_with_its_event() {
        let h = harness();
        for text in ["3: the player uses it or talks to it · village, Mira: Wait, 2 to go", "Changed just now (2)", "flag gate_open: off -> on", "flag lamp: on -> off", "by no event", "Flags (3)", "gate_open: on", "met_elder: on", "lamp: off", "gold_found: 5", "Quests (0)"] {
            assert!(h.query_all_by_label(text).next().is_some(), "the panel says {text}");
        }
        // (Changed 14 seconds ago: no longer marked, its value there.)
        assert!(h.query_by_label("variable gold_found: 2 -> 5").is_none());
        assert_eq!(h.query_all_by_label("by event 3").count(), 2, "with the change and in the list of flags");
    }

    /// An event clicked shows its actions; *Back* and *Forward* only look; its place and the event that set it off are links.
    #[test]
    fn an_event_is_looked_through_and_leads_to_its_place() {
        let mut h = harness();
        assert!(h.query_by_label("A click on an event shows its actions and what each did.").is_some());
        h.get_by_label("4: the event bell is raised").click();
        h.run();
        assert!(h.query_by_label("Until here it changed nothing.").is_some());
        h.get_by_label("set off by event 3").click();
        h.run();
        assert!(h.query_by_label("Action 1 of 3").is_some() && h.query_by_label("Until here: flag gate_open: off -> on").is_some());
        h.get_by_label("Forward").click();
        h.run();
        assert!(h.query_by_label("Action 2 of 3").is_some() && h.query_by_label("Until here: flag gate_open: off -> on; variable gold_found: 2 -> 5").is_some());
        assert_eq!(h.state().debug.status(&look(h.state()), true), "on overlays=- events=2 running=3:2 changed=2 event=3:2/3");
        h.get_by_label("Back").click();
        h.run();
        assert_eq!(h.state().debug.step, 0);
        assert!(h.state().world.story.flags.contains("gate_open"), "looking changes nothing");
        h.get_by_label("village, zone gate").click();
        h.run();
        h.get_by_label("Go to it").click();
        h.run();
        assert!(matches!(&h.state().asks[..], [PlayAsk::Event(a), PlayAsk::Event(b)] if a.id == 4 && b.id == 3));
        // An event that is gone from the record.
        h.state_mut().events.remove(0);
        h.run();
        assert!(h.query_by_label("Event 3 is no longer kept.").is_some());
    }

    #[test]
    fn a_script_reads_the_changes_and_the_events() {
        let h = harness();
        let lines = look(h.state()).lines();
        assert_eq!(lines[0], "changed 2.0 s ago by event 3: flag gate_open: off -> on");
        assert_eq!(lines[1], "changed 1.0 s ago by no event: flag lamp: on -> off");
        assert!(lines[2].starts_with("event 3: 12.3 s  village, Mira  the player uses it or talks to it: ") && lines[2].contains("[flag gate_open: off -> on] | "), "{lines:#?}");
        let found = |s: &str| look(h.state()).find(s).map(|e| e.id);
        assert_eq!((found("3"), found("gate_open: off -> on"), found("village"), found("7"), found("")), (Some(3), Some(3), Some(4), None, None));
        assert!(lines[3].starts_with("event 4: 12.3 s  village, zone gate  the event bell is raised (set off by 3): "), "{lines:#?}");
    }
}
