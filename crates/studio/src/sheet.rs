//! The event sheet: what happens in the game as rows to read. A trigger is *When* (its event),
//! *If* (its conditions) and *Do* (its actions); every condition and action is one line that
//! says what it does (`editor_core::events`), opened in place to change it, dragged to another
//! place in its list, copied to another list. New actions are picked from a searched palette
//! grouped as the manual groups them.
//!
//! The sheet is how the forms show lists of triggers, conditions and actions wherever they
//! are (a placed character, a zone, a definition, the branches of an *If*): `form.rs` hands
//! such a list here. The values stay the files' own (JSON); nothing is stored differently.

use eframe::egui;
use editor_core::events;
use editor_core::schema::{Node, Shape};
use rustpg2d_engine::refactor::RefKind;
use serde_json::Value;

use crate::form::{self, Cx, Row};

/// What the rows of a list are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Trigger,
    Condition,
    Action,
}

impl Kind {
    fn of(node: Node) -> Option<Kind> {
        match node.type_name() {
            "Trigger" => Some(Kind::Trigger),
            "Condition" => Some(Kind::Condition),
            "Action" => Some(Kind::Action),
            _ => None,
        }
    }

    /// (one of them, several of them)
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Kind::Trigger => ("event", "events"),
            Kind::Condition => ("condition", "conditions"),
            Kind::Action => ("action", "actions"),
        }
    }
}

/// A row being dragged to another place of its list.
#[derive(Clone, Copy)]
struct RowDrag {
    list: egui::Id,
    from: usize,
}

/// What a row's menu or a drag asked for.
enum Op {
    Remove(usize),
    /// Takes the row out and puts it where row `to` is.
    Move { from: usize, to: usize },
    Duplicate(usize),
    /// Puts a copied row in before row `k` (or at the end).
    Paste(usize, Value),
    /// Takes an answer of the choice in row `choice` away, with what it leads to.
    RemoveAnswer { choice: usize, answer: usize },
}

/// Whether the events shown from here on can be tried in the game at once (a placed thing's,
/// on the map being worked on): their headers get *Try it*.
pub fn set_tryable(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("events can be tried"), on));
}

fn place_id() -> egui::Id {
    egui::Id::unique("whose events these are")
}

/// Whose the events shown from here on are (`None`: the form's site tells): *+ Add an event…*
/// offers only those that reach it there.
pub fn set_place(ctx: &egui::Context, place: Option<events::TriggerPlace>) {
    ctx.data_mut(|d| d.insert_temp(place_id(), place));
}

/// The events *+ Add an event…* offers at `site`, each as a new trigger.
fn new_events(ctx: &egui::Context, site: &str) -> Vec<Value> {
    match ctx.data(|d| d.get_temp::<Option<events::TriggerPlace>>(place_id())).flatten() {
        Some(place) => place.templates(),
        None => events::trigger_templates(events::owner_of(site)),
    }
}

/// The event *Try it* was pressed on since the last look (its `on` and its place in its list),
/// if any.
pub fn take_tried(ctx: &egui::Context) -> Option<(Value, usize)> {
    ctx.data_mut(|d| d.remove_temp::<(Value, usize)>(egui::Id::unique("event tried")))
}

fn tryable(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("events can be tried"))).unwrap_or(false)
}

/// A definition's events, shown read-only under a placed thing's own: they play for it too.
#[derive(Clone)]
pub struct Inherited {
    pub kind: RefKind,
    pub id: String,
    /// The definition's name, for the heading.
    pub name: String,
    /// Its triggers, as the files hold them.
    pub triggers: Vec<Value>,
}

fn inherited_id() -> egui::Id {
    egui::Id::unique("a definition's events under the placed ones")
}

/// Asks the forms drawn next to show these events of a definition under the *Events* field
/// (`None`: no more).
pub fn set_inherited(ctx: &egui::Context, events: Option<Inherited>) {
    ctx.data_mut(|d| d.insert_temp(inherited_id(), events));
}

fn inherited_tried_id() -> egui::Id {
    egui::Id::unique("a definition's event tried")
}

/// The definition's event *Try it* was pressed on since the last look (its `on` and its place
/// in the definition's list), if any.
pub fn take_tried_inherited(ctx: &egui::Context) -> Option<(Value, usize)> {
    ctx.data_mut(|d| d.remove_temp::<(Value, usize)>(inherited_tried_id()))
}

/// Under the field `key` of a form: the definition's events [`set_inherited`] asked for (when
/// the field is the events and the definition has any), each a line folded with its conditions
/// and actions as sentences under it, and *Try it*. Changed in the definition's own tab.
pub fn inherited(ui: &mut egui::Ui, cx: &mut Cx, key: &str) {
    if key != "triggers" {
        return;
    }
    let Some(inh) = ui.ctx().data(|d| d.get_temp::<Option<Inherited>>(inherited_id())).flatten() else { return };
    if inh.triggers.is_empty() {
        return;
    }
    let tryable = tryable(ui.ctx());
    ui.add_space(6.0);
    ui.label(egui::RichText::new(format!("From its definition ({})", inh.name)).strong())
        .on_hover_text("These events of its definition play for this one too, before its own; they are the same for every one placed");
    if ui.link(format!("Change them in {}", inh.name)).on_hover_text("Opens the definition in its tab").clicked() {
        cx.asks.push(form::Ask::Open(inh.kind, inh.id.clone()));
    }
    let list_id = ui.make_persistent_id(("definition's events", &inh.kind, &inh.id));
    for (k, item) in inh.triggers.iter().enumerate() {
        let id = list_id.with(k);
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let text = line(cx, Kind::Trigger, item);
        let once = item.get("once").and_then(Value::as_bool).unwrap_or(false);
        let header = state.show_header(ui, |ui| {
            let buttons = if tryable { 56.0 } else { 0.0 } + if once { 40.0 } else { 0.0 };
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - buttons).max(40.0));
                ui.add(egui::Label::new(egui::RichText::new(text.as_str())).truncate());
            });
            if once {
                ui.weak("once");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if tryable && ui.small_button("Try it").on_hover_text("Plays the game beside it with this event of its definition alone raised: what it does, with the test setup's flags and things").clicked() {
                    let on = item.get("on").cloned().unwrap_or(Value::Null);
                    ui.data_mut(|d| d.insert_temp(inherited_tried_id(), (on, k)));
                }
            });
        });
        let (toggle, _, shown) = header.body(|ui| {
            let sentences = |ui: &mut egui::Ui, word: &str, kind: Kind, list: &[Value], empty: &str| {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(34.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(egui::RichText::new(word).strong()));
                    ui.vertical(|ui| {
                        if list.is_empty() {
                            ui.weak(empty);
                        }
                        for (j, v) in list.iter().enumerate() {
                            ui.add(egui::Label::new(format!("{}. {}", j + 1, line(cx, kind, v))).wrap());
                        }
                    });
                });
            };
            let of = |key: &str| item.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            sentences(ui, "If", Kind::Condition, of("conditions"), "always");
            sentences(ui, "Do", Kind::Action, of("actions"), "nothing");
        });
        form::name_toggle(&toggle, shown.is_some(), &format!("its definition's event {}: {text}", k + 1));
    }
}

fn clip_id(kind: Kind) -> egui::Id {
    egui::Id::unique(("event sheet clipboard", kind))
}

fn copied(ui: &egui::Ui, kind: Kind) -> Option<Value> {
    ui.data(|d| d.get_temp::<Value>(clip_id(kind)))
}

/// A definition's name, for the lines.
fn name_of(cx: &Cx, kind: RefKind, id: &str) -> Option<String> {
    cx.lists.iter().find(|(k, _)| *k == kind).and_then(|(_, l)| l.iter().find(|(i, _)| i == id)).map(|(_, n)| n.clone()).filter(|n| !n.is_empty())
}

/// What a condition or an action is called (*Say*, *Has item*), for the steps' names.
fn label_of(kind: Kind, v: &Value) -> String {
    match kind {
        Kind::Action => {
            let name = events::variant(v).0;
            events::action_templates().iter().find(|(_, variant, _)| variant == name).map_or_else(|| name.to_string(), |(label, ..)| label.clone())
        }
        Kind::Condition => {
            let name = events::variant(v.get("cond").unwrap_or(v)).0;
            events::condition_templates().iter().find(|(_, t)| events::variant(t.get("cond").unwrap_or(t)).0 == name).map_or_else(|| name.to_string(), |(label, _)| label.clone())
        }
        Kind::Trigger => when_of(v),
    }
}

/// An event's words: *When talked to*.
fn when_of(v: &Value) -> String {
    let none = |_: RefKind, _: &str| None;
    format!("When {}", events::trigger_summary(v.get("on").unwrap_or(&Value::Null), &none))
}

/// What a row's operation was, in words: *an action moved*, *a condition removed (Has item)*.
fn op_words(kind: Kind, op: &Op, list: &[Value]) -> String {
    let (one, _) = kind.words();
    let a = if kind == Kind::Condition { "a" } else { "an" };
    let named = |k: usize, how: &str| list.get(k).map_or_else(|| format!("{a} {one} {how}"), |v| format!("{a} {one} {how} ({})", label_of(kind, v)));
    match op {
        Op::Remove(k) => named(*k, "removed"),
        Op::Move { .. } => format!("{a} {one} moved"),
        Op::Duplicate(k) => named(*k, "duplicated"),
        Op::Paste(_, v) => format!("{a} {one} pasted ({})", label_of(kind, v)),
        Op::RemoveAnswer { .. } => "an answer removed".to_string(),
    }
}

fn line(cx: &Cx, kind: Kind, v: &Value) -> String {
    let names = |k: RefKind, id: &str| name_of(cx, k, id);
    match kind {
        Kind::Action => events::action_summary(v, &names),
        Kind::Condition => events::condition_summary(v, &names),
        Kind::Trigger => {
            let n = v.get("actions").and_then(Value::as_array).map_or(0, Vec::len);
            // (Its first condition tells two events of the same kind apart.)
            let conds = v.get("conditions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let when = match conds {
                [] => String::new(),
                [one] => format!(", if {}", events::condition_summary(one, &names)),
                [first, more @ ..] => format!(", if {} and {} more", events::condition_summary(first, &names), more.len()),
            };
            format!("When {}{when} · {n} action{}", events::trigger_summary(v.get("on").unwrap_or(&Value::Null), &names), if n == 1 { "" } else { "s" })
        }
    }
}

/// A list of triggers, conditions or actions as rows of the sheet. `None`: the list holds
/// something else (the form shows it its own way).
pub fn list(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize) -> Option<bool> {
    let kind = Kind::of(inner)?;
    Some(match kind {
        Kind::Trigger => triggers(ui, cx, inner, site, list, depth),
        _ => rows(ui, cx, inner, site, list, depth, kind, ""),
    })
}

/// Applies what a row asked for; `open`: the row that is open, which stays the same row.
fn apply(list: &mut Vec<Value>, op: Op, open: &mut Option<usize>) {
    match op {
        Op::Remove(k) if k < list.len() => {
            list.remove(k);
            *open = match *open {
                Some(o) if o == k => None,
                Some(o) if o > k => Some(o - 1),
                o => o,
            };
        }
        Op::Move { from, to } if from < list.len() && to < list.len() && from != to => {
            let item = list.remove(from);
            list.insert(to, item);
            *open = open.map(|o| if o == from { to } else if from < o && o <= to { o - 1 } else if to <= o && o < from { o + 1 } else { o });
        }
        Op::Duplicate(k) if k < list.len() => {
            list.insert(k + 1, list[k].clone());
            *open = open.map(|o| if o > k { o + 1 } else { o });
        }
        Op::Paste(k, v) => {
            let k = k.min(list.len());
            list.insert(k, v);
            *open = open.map(|o| if o >= k { o + 1 } else { o });
        }
        Op::RemoveAnswer { choice, answer } => {
            events::remove_answer(list, choice, answer);
            *open = None;
        }
        _ => {}
    }
}

/// A row's menu. Returns what was picked.
fn row_menu(ui: &mut egui::Ui, kind: Kind, k: usize, n: usize, item: &Value) -> Option<Op> {
    let mut op = None;
    if ui.add_enabled(k > 0, egui::Button::new("Move up")).clicked() {
        op = Some(Op::Move { from: k, to: k - 1 });
    }
    if ui.add_enabled(k + 1 < n, egui::Button::new("Move down")).clicked() {
        op = Some(Op::Move { from: k, to: k + 1 });
    }
    ui.separator();
    if ui.button("Duplicate").clicked() {
        op = Some(Op::Duplicate(k));
    }
    if ui.button("Copy").on_hover_text(format!("Pasted into any list of {}: another event, another character, another map", kind.words().1)).clicked() {
        ui.data_mut(|d| d.insert_temp(clip_id(kind), item.clone()));
        ui.close();
    }
    if ui.button("Cut").clicked() {
        ui.data_mut(|d| d.insert_temp(clip_id(kind), item.clone()));
        op = Some(Op::Remove(k));
    }
    if let Some(v) = copied(ui, kind) {
        if ui.button("Paste above").clicked() {
            op = Some(Op::Paste(k, v));
        }
    }
    ui.separator();
    if ui.button("Delete").clicked() {
        op = Some(Op::Remove(k));
    }
    if op.is_some() {
        ui.close();
    }
    op
}

/// Conditions or actions: a line each, the open one with its fields under it. `within`: the
/// event they are of (*When talked to*; "" = none), for the step's name.
#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize, kind: Kind, within: &str) -> bool {
    let list_id = ui.make_persistent_id(("event sheet", site, kind));
    let mut open: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(list_id)).flatten().filter(|k| *k < list.len());
    let lines: Vec<String> = list.iter().map(|v| line(cx, kind, v)).collect();
    let n = list.len();
    let (mut changed, mut op) = (false, None);
    // What a choice's answers lead to stands under them, not as rows of its own.
    let claimed = if kind == Kind::Action { events::branches(list) } else { Vec::new() };
    for k in 0..n {
        if claimed.contains(&k) {
            continue;
        }
        ui.push_id(k, |ui| {
            // A line of a conversation is written where it stands.
            if kind == Kind::Action && matches!(events::variant(&list[k]).0, "Dialog" | "Choice") {
                if talk_row(ui, cx, inner, list, k, depth, list_id, &mut op, within) {
                    cx.said.sheet(format!("{} changed", label_of(kind, &list[k])));
                    changed = true;
                }
                return;
            }
            let item = &mut list[k];
            let is_open = open == Some(k);
            let r = ui
                .horizontal(|ui| {
                    ui.weak(format!("{}.", k + 1));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").on_hover_text(format!("Remove this {}", kind.words().0)).clicked() {
                            op = Some(Op::Remove(k));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Button::selectable(is_open, lines[k].as_str()).truncate().sense(egui::Sense::click_and_drag()))).inner
                    })
                    .inner
                })
                .inner;
            if r.clicked() {
                open = (!is_open).then_some(k);
            }
            handle(ui, &r, kind, list_id, k, n, item, &mut op);
            if is_open && ui.indent("open row", |ui| form::body(ui, cx, inner, site, item, depth + 1)).inner {
                cx.said.sheet(format!("{} changed", label_of(kind, item)));
                changed = true;
            }
        });
    }
    if let Some(op) = op {
        cx.said.sheet(op_words(kind, &op, list));
        apply(list, op, &mut open);
        changed = true;
    }
    let speaker = (kind == Kind::Action).then(|| events::next_speaker(list));
    if let Some(new) = add_menu(ui, inner, site, kind, speaker) {
        // (A line is written where it stands; anything else opens to be filled in.)
        let talk = matches!(events::variant(&new).0, "Dialog" | "Choice");
        let (one, _) = kind.words();
        let a = if kind == Kind::Condition { "a" } else { "an" };
        cx.said.sheet(if within.is_empty() { format!("{a} {one} added ({})", label_of(kind, &new)) } else { format!("{a} {one} added to {within} ({})", label_of(kind, &new)) });
        list.push(new);
        open = (!talk).then_some(list.len() - 1);
        changed = true;
    }
    ui.data_mut(|d| d.insert_temp(list_id, open));
    changed
}

/// What a row's handle does besides being clicked: dragged onto another row of its list it
/// takes that row's place; the right button opens the row's menu.
#[allow(clippy::too_many_arguments)]
fn handle(ui: &egui::Ui, r: &egui::Response, kind: Kind, list_id: egui::Id, k: usize, n: usize, item: &Value, op: &mut Option<Op>) {
    r.dnd_set_drag_payload(RowDrag { list: list_id, from: k });
    if let Some(d) = r.dnd_hover_payload::<RowDrag>().filter(|d| d.list == list_id && d.from != k) {
        let y = if d.from < k { r.rect.bottom() } else { r.rect.top() };
        ui.painter().hline(r.rect.x_range(), y, egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    if let Some(d) = r.dnd_release_payload::<RowDrag>().filter(|d| d.list == list_id && d.from != k) {
        *op = Some(Op::Move { from: d.from, to: k });
    }
    r.context_menu(|ui| {
        if let Some(picked) = row_menu(ui, kind, k, n, item) {
            *op = Some(picked);
        }
    });
}

/// A text of a row's fields, changed in place.
fn text_of(fields: &serde_json::Map<String, Value>, key: &str) -> String {
    fields.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

/// A line of a conversation: who speaks and what is said, written where it stands; a question
/// with its answers and, under each, what it leads to.
#[allow(clippy::too_many_arguments)]
fn talk_row(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, list: &mut [Value], k: usize, depth: usize, list_id: egui::Id, op: &mut Option<Op>, within: &str) -> bool {
    let n = list.len();
    let question = events::variant(&list[k]).0 == "Choice";
    // Who has spoken in this list so far, to pick from.
    let mut speakers: Vec<String> = vec!["{self}".into(), "{player}".into()];
    for a in list.iter() {
        if let Some(sp) = a.get("Dialog").or_else(|| a.get("Choice")).and_then(|d| d.get("speaker")).and_then(Value::as_str).filter(|sp| !sp.is_empty()) {
            if !speakers.iter().any(|x| x == sp) {
                speakers.push(sp.to_string());
            }
        }
    }
    let item_now = list[k].clone();
    let Some(fields) = list[k].as_object_mut().and_then(|m| m.values_mut().next()).and_then(Value::as_object_mut) else { return false };
    let mut changed = false;
    let (mut speaker, mut text) = (text_of(fields, "speaker"), text_of(fields, "text"));
    // (In a narrow panel, an Inspector beside the map, what is said goes under the speaker on
    // a row of its own rather than into a sliver beside it.)
    let mut below = false;
    let hint = if question { "the question" } else { "what is said" };
    let name = if question { "The question" } else { "What is said" };
    ui.horizontal(|ui| {
        let r = ui.add(egui::Label::new(egui::RichText::new(format!("{}.", k + 1)).weak()).sense(egui::Sense::click_and_drag())).on_hover_text("Drag to move the line; right-click for more");
        handle(ui, &r, Kind::Action, list_id, k, n, &item_now, op);
        // The speaker's face, when a character of that name is known.
        let face = cx.lists.iter().find(|(kind, _)| *kind == RefKind::Character).and_then(|(_, l)| l.iter().find(|(_, name)| !name.is_empty() && name.eq_ignore_ascii_case(&speaker))).map(|(id, _)| id.clone());
        if let (Some(id), Some(p)) = (face, cx.pictures.as_mut()) {
            crate::thumbs::boxed(ui, 22.0, || p.of(RefKind::Character, &id));
        }
        let who = ui.add(egui::TextEdit::singleline(&mut speaker).hint_text("who").desired_width(96.0));
        who.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Who speaks"));
        changed |= who.changed();
        ui.menu_button("…", |ui| {
            for sp in &speakers {
                let label = match sp.as_str() {
                    "{self}" => "{self}  (whose event it is)".to_string(),
                    "{player}" => "{player}  (the hero)".to_string(),
                    other => other.to_string(),
                };
                if ui.button(label).clicked() {
                    speaker = sp.clone();
                    changed = true;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Who has spoken here, and the names that fill themselves in");
        if question {
            ui.weak("asks").on_hover_text("A question: the player picks one of the answers under it");
        }
        below = ui.available_width() < 240.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.small_button("x").on_hover_text("Remove this line").clicked() {
                *op = Some(Op::Remove(k));
            }
            if !below {
                let said = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(hint));
                said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
                changed |= said.changed();
            }
        });
    });
    if below {
        let said = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(hint));
        said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
        changed |= said.changed();
    }
    if changed {
        fields.insert("speaker".into(), speaker.into());
        fields.insert("text".into(), text.into());
    }
    if !question {
        return changed;
    }
    // The answers, each with what it leads to.
    let mut var = text_of(fields, "var");
    let mut options: Vec<String> = fields.get("options").and_then(Value::as_array).map(|o| o.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    let (mut options_changed, mut add_branch) = (false, None);
    ui.indent("answers", |ui| {
        for (o, option) in options.iter_mut().enumerate() {
            ui.push_id(o, |ui| {
                ui.horizontal(|ui| {
                    ui.weak(format!("answer {}", o + 1));
                    // (As wide as there is room for, beside its two buttons.)
                    let r = ui.add(egui::TextEdit::singleline(option).hint_text("an answer").desired_width((ui.available_width() - 90.0).clamp(80.0, 280.0)));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Answer {}", o + 1)));
                    options_changed |= r.changed();
                    if ui.small_button("x").on_hover_text("Remove this answer and what it leads to").clicked() {
                        *op = Some(Op::RemoveAnswer { choice: k, answer: o });
                    }
                    if events::branch_of(list, k, o).is_none() && ui.small_button("+ then…").on_hover_text("What happens after this answer").clicked() {
                        add_branch = Some(o);
                    }
                });
                // What it leads to: the actions of the If behind the question that asks for it.
                if let Some(j) = events::branch_of(list, k, o) {
                    let mut then = list[j].pointer_mut("/If/then").map(Value::take).unwrap_or_default();
                    if let Value::Array(then_list) = &mut then {
                        ui.indent("then", |ui| changed |= rows(ui, cx, inner, "Action.If.then", then_list, depth + 1, Kind::Action, within));
                    }
                    if let Some(slot) = list[j].pointer_mut("/If/then") {
                        *slot = then;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.small_button("+ Answer").clicked() {
                options.push(String::new());
                options_changed = true;
            }
            let label = ui.weak("the answer's number is kept in").on_hover_text("A variable: 0 for the first answer, 1 for the second…");
            let r = ui.add(egui::TextEdit::singleline(&mut var).hint_text("a variable").desired_width(130.0)).labelled_by(label.id);
            options_changed |= r.changed();
        });
    });
    if let Some(o) = add_branch {
        // (An answer leads somewhere through the variable it is kept in: one is made up if needed.)
        if var.trim().is_empty() {
            var = format!("answer_{}", k + 1);
            options_changed = true;
        }
        *op = Some(Op::Paste(events::branch_place(list, k, o), events::new_branch(var.trim(), o)));
    }
    if options_changed {
        if let Some(fields) = list[k].as_object_mut().and_then(|m| m.values_mut().next()).and_then(Value::as_object_mut) {
            // (The branches follow the variable when it is given another name.)
            let old = text_of(fields, "var");
            fields.insert("options".into(), Value::Array(options.into_iter().map(Value::from).collect()));
            fields.insert("var".into(), var.clone().into());
            if old != var && !old.is_empty() {
                for a in list.iter_mut().skip(k + 1) {
                    // (Up to the next question kept in the old name: its answers are its own.)
                    if a.pointer("/Choice/var").and_then(Value::as_str) == Some(old.as_str()) {
                        break;
                    }
                    if let Some(name) = a.pointer_mut("/If/conditions/0/cond/Var/name").filter(|n| n.as_str() == Some(old.as_str())) {
                        *name = Value::from(var.clone());
                    }
                }
            }
        }
        changed = true;
    }
    changed
}

/// *+ Add…*: what a new row starts as, picked from a searched list (actions: by their groups).
/// `speaker`: for a list of actions, who a new line of talk is spoken by.
fn add_menu(ui: &mut egui::Ui, inner: Node, site: &str, kind: Kind, speaker: Option<String>) -> Option<Value> {
    let (one, _) = kind.words();
    let mut pick = None;
    ui.horizontal(|ui| {
        if let Some(speaker) = &speaker {
            let r = ui.button("+ Line").on_hover_text("A line of talk, written here: who speaks and what is said");
            crate::tourpanel::mark_here(ui, "line", r.rect);
            if r.clicked() {
                pick = Some(serde_json::json!({"Dialog": {"speaker": speaker, "text": ""}}));
            }
        }
        let add = ui.menu_button(format!("+ Add {} {one}…", if kind == Kind::Condition { "a" } else { "an" }), |ui| {
            ui.set_min_width(260.0);
            let fid = ui.scope_id().with("search");
            let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
            let r = ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search").desired_width(f32::INFINITY));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Search the {one}s")));
            if ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            let f = filter.trim().to_lowercase();
            // What each kind is for, from the engine's own comments.
            let help = |variant: &str| match inner.shape() {
                Shape::Choice(variants) => variants.iter().find(|v| v.name == variant).map(|v| v.help()).unwrap_or_default(),
                _ => String::new(),
            };
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| match kind {
                Kind::Action => {
                    let all = events::action_templates();
                    for (group, _) in events::ACTION_GROUPS {
                        let rows: Vec<&(String, String, Value)> = all.iter().filter(|(label, variant, _)| events::action_group(variant) == *group && (f.is_empty() || label.to_lowercase().contains(&f))).collect();
                        if rows.is_empty() {
                            continue;
                        }
                        ui.weak(*group);
                        for (label, variant, value) in rows {
                            let r = ui.button(label.as_str());
                            let tip = help(variant);
                            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                            if r.clicked() {
                                pick = Some(value.clone());
                            }
                        }
                    }
                }
                Kind::Condition => {
                    for (label, value) in events::condition_templates().iter().filter(|(label, _)| f.is_empty() || label.to_lowercase().contains(&f)) {
                        if ui.button(label.as_str()).clicked() {
                            pick = Some(value.clone());
                        }
                    }
                }
                Kind::Trigger => {
                    let none = |_: RefKind, _: &str| None;
                    for value in new_events(ui.ctx(), site) {
                        let when = format!("When {}", events::trigger_summary(value.get("on").unwrap_or(&Value::Null), &none));
                        // (Searched by its words and by the name the manual's table gives it.)
                        let name = serde_json::from_value::<rustpg2d_engine::events::TriggerOn>(value["on"].clone()).map(|t| t.label().to_lowercase()).unwrap_or_default();
                        if !f.is_empty() && !when.to_lowercase().contains(&f) && !name.contains(&f) {
                            continue;
                        }
                        if ui.button(when).clicked() {
                            pick = Some(value);
                        }
                    }
                }
            });
            if pick.is_some() {
                filter.clear();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(fid, filter));
        });
        // (A tour points here: `thing:add:event` in the Inspector of a thing on a map.)
        crate::tourpanel::mark_here(ui, &format!("add:{one}"), add.response.rect);
        if let Some(v) = copied(ui, kind) {
            if ui.small_button("Paste").on_hover_text(format!("The {one} copied last, at the end")).clicked() {
                pick = Some(v);
            }
        }
    });
    pick
}

/// Triggers: each *When … · n actions*, opened as When / If / Do.
fn triggers(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize) -> bool {
    let Shape::Struct(fields) = inner.shape() else { return false };
    let list_id = ui.make_persistent_id(("event sheet", site, Kind::Trigger));
    let lines: Vec<String> = list.iter().map(|v| line(cx, Kind::Trigger, v)).collect();
    let n = list.len();
    let (mut changed, mut op) = (false, None);
    for (k, item) in list.iter_mut().enumerate() {
        let once = item.get("once").and_then(Value::as_bool).unwrap_or(false);
        let within = when_of(item);
        let id = list_id.with(k);
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, n == 1);
        let tryable = tryable(ui.ctx());
        let header = state.show_header(ui, |ui| {
            // (The line is cut short to leave room for the buttons at the end of the row: a
            // narrow Inspector would scroll sideways for them otherwise.)
            let buttons = 34.0 + if tryable { 56.0 } else { 0.0 } + if once { 40.0 } else { 0.0 };
            let line = egui::Label::new(egui::RichText::new(lines[k].as_str()).strong()).truncate().sense(egui::Sense::click());
            let r = ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - buttons).max(40.0));
                ui.add(line)
            })
            .inner;
            if once {
                ui.weak("once");
            }
            r.context_menu(|ui| {
                if let Some(picked) = row_menu(ui, Kind::Trigger, k, n, item) {
                    op = Some(picked);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("x").on_hover_text("Remove this event with all it does").clicked() {
                    op = Some(Op::Remove(k));
                }
                if tryable && ui.small_button("Try it").on_hover_text("Plays the game beside it with this event alone raised: what it does, with the test setup's flags and things").clicked() {
                    let on = item.get("on").cloned().unwrap_or(Value::Null);
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("event tried"), (on, k)));
                }
            });
        });
        let (toggle, _, shown) = header.body(|ui| {
            ui.push_id(k, |ui| {
                let Value::Object(map) = item else { return };
                for field in &fields {
                    let fsite = field.site();
                    let part = |ui: &mut egui::Ui, word: &str, tip: &str| {
                        ui.allocate_ui_with_layout(egui::vec2(34.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(egui::RichText::new(word).strong()).on_hover_text(tip));
                    };
                    match field.key {
                        "on" => {
                            let v = map.entry("on").or_insert(Value::Null);
                            if form::node_ui(ui, cx, field.node, Row { site: &fsite, label: "When", help: "The event this waits for", reset: false }, v, depth + 1) {
                                let none = |_: RefKind, _: &str| None;
                                cx.said.sheet(format!("{within} became When {}", events::trigger_summary(v, &none)));
                                changed = true;
                            }
                        }
                        "conditions" | "actions" => {
                            let Shape::List(of) = field.node.shape() else { continue };
                            let v = map.entry(field.key).or_insert_with(|| Value::Array(Vec::new()));
                            let Value::Array(items) = v else { continue };
                            let conditions = field.key == "conditions";
                            ui.horizontal_top(|ui| {
                                if conditions {
                                    part(ui, "If", "All of these must hold when the event comes; none: always");
                                } else {
                                    part(ui, "Do", "What happens then, from the first to the last");
                                }
                                ui.vertical(|ui| {
                                    if conditions && items.is_empty() {
                                        ui.weak("always");
                                    }
                                    changed |= rows(ui, cx, of, &fsite, items, depth + 1, if conditions { Kind::Condition } else { Kind::Action }, &within);
                                });
                            });
                        }
                        _ => {
                            let v = map.entry(field.key).or_insert_with(|| field.node.blank());
                            let (label, help) = (field.label(), field.node.help());
                            if form::node_ui(ui, cx, field.node, Row { site: &fsite, label: &label, help: &help, reset: false }, v, depth + 1) {
                                cx.said.sheet(format!("{label} of {within} changed"));
                                changed = true;
                            }
                        }
                    }
                }
            });
        });
        // (Named by its number and line: "Open event 1: When the player uses it or talks to it".)
        form::name_toggle(&toggle, shown.is_some(), &format!("event {}: {}", k + 1, lines[k]));
        if k + 1 < n {
            ui.add_space(2.0);
        }
    }
    if let Some(op) = op {
        cx.said.sheet(match &op {
            Op::Remove(k) => format!("an event removed ({})", list.get(*k).map(when_of).unwrap_or_default()),
            Op::Move { .. } => "an event moved".to_string(),
            Op::Duplicate(k) => format!("an event duplicated ({})", list.get(*k).map(when_of).unwrap_or_default()),
            Op::Paste(_, v) => format!("an event pasted ({})", when_of(v)),
            Op::RemoveAnswer { .. } => "an answer removed".to_string(),
        });
        apply(list, op, &mut None);
        changed = true;
    }
    if let Some(new) = add_menu(ui, inner, site, Kind::Trigger, None) {
        cx.said.sheet(format!("an event added ({})", when_of(&new)));
        list.push(new);
        // (A new event is open: its actions are what comes next.)
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), list_id.with(list.len() - 1), true);
        state.set_open(true);
        state.store(ui.ctx());
        changed = true;
    }
    changed
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use editor_core::schema;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        /// Two owners' triggers: a character's and a prop's.
        elder: Vec<Value>,
        well: Vec<Value>,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
        /// What each change was called, in the order they came (the steps' names).
        said: Vec<String>,
    }

    fn sheet() -> Harness<'static, State> {
        let lists = vec![(RefKind::Item, vec![("potion".to_string(), "Healing Potion".to_string())])];
        Harness::builder().with_size(egui::vec2(900.0, 1400.0)).build_ui_state(
            |ui, s: &mut State| {
                let mut cx = Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                ui.push_id("elder", |ui| list(ui, &mut cx, schema::trigger(), "CharacterDef.triggers", &mut s.elder, 1));
                ui.separator();
                ui.push_id("well", |ui| list(ui, &mut cx, schema::trigger(), "PropDef.triggers", &mut s.well, 1));
                let said = cx.said.words().map(str::to_string);
                s.said.extend(said);
            },
            State { elder: Vec::new(), well: Vec::new(), lists, said: Vec::new() },
        )
    }

    fn none(_: RefKind, _: &str) -> Option<String> {
        None
    }

    /// The palette's name of an action kind.
    fn label_of(variant: &str) -> &'static str {
        events::action_templates().iter().find(|(_, v, _)| v == variant).map(|(l, _, _)| l.as_str()).unwrap()
    }

    fn kinds(actions: &Value) -> Vec<String> {
        actions.as_array().unwrap().iter().map(|a| events::variant(a).0.to_string()).collect()
    }

    #[test]
    fn the_sheet_names_what_it_did_in_its_own_words() {
        let mut h = sheet();
        h.run();
        h.query_all_by_label("+ Add an event…").next().unwrap().click();
        h.run();
        h.get_by_label("When the player uses it or talks to it").click();
        h.run();
        assert_eq!(h.state().said.last().unwrap(), "an event added (When the player uses it or talks to it)");
        h.get_by_label("+ Add an action…").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, label_of("GiveItem")).click();
        h.run();
        assert_eq!(*h.state().said.last().unwrap(), format!("an action added to When the player uses it or talks to it ({})", label_of("GiveItem")));
        h.get_by_label("+ Add a condition…").click();
        h.run();
        let first = events::condition_templates()[0].0.clone();
        h.get_by_label(first.as_str()).click();
        h.run();
        assert_eq!(*h.state().said.last().unwrap(), format!("a condition added to When the player uses it or talks to it ({first})"));
        // A second action, then moved up by its menu; the condition taken away by its x.
        h.get_by_label("+ Add an action…").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, label_of("SetFlag")).click();
        h.run();
        let second = events::action_summary(&h.state().elder[0]["actions"][1], &none);
        h.query_all_by_label_contains(&second).last().unwrap().click_secondary();
        h.run();
        h.get_by_label("Move up").click();
        h.run();
        assert_eq!(h.state().said.last().unwrap(), "an action moved");
        let cond = events::condition_summary(&h.state().elder[0]["conditions"][0], &none);
        h.query_all_by_label_contains(&cond).last().unwrap().click_secondary();
        h.run();
        h.get_by_label("Delete").click();
        h.run();
        assert_eq!(*h.state().said.last().unwrap(), format!("a condition removed ({first})"));
        // A line of talk written where it stands: the action changed, by its name.
        h.get_by_label("+ Line").click();
        h.run();
        let said = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "What is said");
        said.focus();
        said.type_text("Welcome.");
        h.run();
        assert_eq!(*h.state().said.last().unwrap(), format!("{} changed", label_of("Dialog")));
        assert!(h.state().said.iter().all(|w| w != "Triggers"), "{:?}", h.state().said);
    }

    #[test]
    fn an_event_is_built_reordered_and_copied_to_another_owner() {
        let mut h = sheet();
        h.run();
        // A new event of the character: what a character's events can be, the likeliest first.
        h.query_all_by_label("+ Add an event…").next().unwrap().click();
        h.run();
        assert!(h.query_all_by_label("When the player steps in").next().is_none(), "a character never gets a zone's event");
        assert!(h.query_all_by_label("When it is defeated").next().is_some());
        h.get_by_label("When the player uses it or talks to it").click();
        h.run();
        assert_eq!(h.state().elder.len(), 1);
        assert_eq!(h.state().elder[0]["on"], "Interact");
        // It is open: a condition, then three actions from the palette.
        assert!(h.query_all_by_label("always").next().is_some());
        h.get_by_label("+ Add a condition…").click();
        h.run();
        let first = events::condition_templates()[0].0.clone();
        h.get_by_label(first.as_str()).click();
        h.run();
        assert_eq!(h.state().elder[0]["conditions"].as_array().unwrap().len(), 1);
        for variant in ["Dialog", "GiveItem", "SetFlag"] {
            h.get_by_label("+ Add an action…").click();
            h.run();
            // (The palette is grouped as the manual groups the actions.)
            assert!(h.query_all_by_label("Talking").next().is_some() && h.query_all_by_label("Game state").next().is_some());
            h.get_by_role_and_label(egui::accesskit::Role::Button, label_of(variant)).click();
            h.run();
        }
        assert_eq!(kinds(&h.state().elder[0]["actions"]), ["Dialog", "GiveItem", "SetFlag"]);
        // The last row is open with its fields; closed, each row is one line of what it does.
        assert!(h.query_all_by_label("Kind").next().is_some());
        let flag_line = events::action_summary(&h.state().elder[0]["actions"][2], &none);
        h.get_by_role_and_label(egui::accesskit::Role::Button, flag_line.as_str()).click();
        h.run();
        assert!(h.query_all_by_label("Kind").next().is_none());
        // Reordered from its menu.
        h.get_by_role_and_label(egui::accesskit::Role::Button, flag_line.as_str()).click_secondary();
        h.run();
        h.get_by_label("Move up").click();
        h.run();
        assert_eq!(kinds(&h.state().elder[0]["actions"]), ["Dialog", "SetFlag", "GiveItem"]);
        // An action copied: pasted at the end of the same list.
        h.get_by_role_and_label(egui::accesskit::Role::Button, flag_line.as_str()).click_secondary();
        h.run();
        h.get_by_label("Duplicate").click();
        h.run();
        assert_eq!(kinds(&h.state().elder[0]["actions"]), ["Dialog", "SetFlag", "SetFlag", "GiveItem"]);
        // The whole event copied to the prop.
        let header = line(&Cx { lists: &h.state().lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() }, Kind::Trigger, &h.state().elder[0]);
        assert!(header.starts_with("When the player uses it or talks to it, if ") && header.ends_with(" · 4 actions"), "{header}");
        h.get_by_label(header.as_str()).click_secondary();
        h.run();
        h.get_by_label("Copy").click();
        h.run();
        // (Both lists offer Paste now; the second is the prop's.)
        h.query_all_by_label("Paste").nth(1).unwrap().click();
        h.run();
        assert_eq!(h.state().well, h.state().elder);
        // Removed with its x.
        h.query_all_by_label("x").next().unwrap().click();
        h.run();
        assert!(h.state().elder.is_empty() && h.state().well.len() == 1);
    }

    #[test]
    fn a_conversation_is_written_line_by_line_with_a_question_and_its_answers() {
        let mut h = sheet();
        h.state_mut().elder = vec![serde_json::json!({"on": "Interact", "conditions": [], "actions": [], "once": false})];
        h.run();
        let actions = |h: &Harness<'static, State>| h.state().elder[0]["actions"].clone();
        // Two lines: the second speaker is typed, the third line is the first speaker's again.
        h.get_by_label("+ Line").click();
        h.run();
        let who = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Who speaks");
        who.focus();
        who.type_text("Elder");
        let said = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "What is said");
        said.focus();
        said.type_text("The shrine has gone dark.");
        h.run();
        assert_eq!(actions(&h), serde_json::json!([{"Dialog": {"speaker": "Elder", "text": "The shrine has gone dark."}}]));
        h.get_by_label("+ Line").click();
        h.run();
        let who = h.query_all_by_role_and_label(egui::accesskit::Role::TextInput, "Who speaks").nth(1).unwrap();
        who.focus();
        who.type_text("{player}");
        h.run();
        h.get_by_label("+ Line").click();
        h.run();
        assert_eq!(actions(&h)[2]["Dialog"]["speaker"], "Elder", "two people take turns");
        // A question from the palette, with two answers.
        h.get_by_label("+ Add an action…").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, label_of("Choice")).click();
        h.run();
        let q = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "The question");
        q.focus();
        q.type_text("Will you look?");
        h.run();
        let before = actions(&h)[3]["Choice"]["options"].as_array().unwrap().len();
        for _ in before..2 {
            h.get_by_label("+ Answer").click();
            h.run();
        }
        let a1 = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Answer 1");
        a1.focus();
        a1.type_text("Yes");
        h.run();
        // What the first answer leads to: an If behind the question, shown under the answer.
        h.query_all_by_label("+ then…").next().unwrap().click();
        h.run();
        let now = actions(&h);
        assert_eq!(now.as_array().unwrap().len(), 5);
        let var = now[3]["Choice"]["var"].as_str().unwrap().to_string();
        assert!(!var.is_empty(), "a variable is made up for the answer");
        assert_eq!(now[4], events::new_branch(&var, 0));
        assert_eq!(h.query_all_by_label("+ then…").count(), 1, "the first answer has its branch, the second doesn't yet");
        // A line under the answer goes into that branch.
        h.query_all_by_label("+ Line").next().unwrap().click();
        h.run();
        assert_eq!(actions(&h)[4]["If"]["then"].as_array().unwrap().len(), 1);
        assert_eq!(events::variant(&actions(&h)[4]["If"]["then"][0]).0, "Dialog");
        // The answer taken away takes its branch with it.
        {
            let s = h.state_mut();
            let list = s.elder[0]["actions"].as_array_mut().unwrap();
            apply(list, Op::RemoveAnswer { choice: 3, answer: 0 }, &mut None);
        }
        h.run();
        assert_eq!(actions(&h).as_array().unwrap().len(), 4);
        assert_eq!(h.query_all_by_label("+ then…").count(), 1);
    }

    #[test]
    fn a_placed_thing_is_offered_only_the_events_that_reach_it_searched() {
        // A placed character, then a plain placed prop, as the map's Inspector shows them.
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 1400.0)).build_ui_state(
            |ui, s: &mut (Vec<Value>, Value)| {
                let mut cx = Cx { lists: &[], maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                set_place(ui.ctx(), events::TriggerPlace::of_value("EntityInstance", &s.1, Some(&serde_json::json!({"id": "barrel"}))));
                list(ui, &mut cx, schema::trigger(), "EntityInstance.triggers", &mut s.0, 1);
                set_place(ui.ctx(), None);
            },
            (Vec::new(), serde_json::json!({"uid": 1, "kind": "Character", "def": "elder", "x": 0.0, "y": 0.0})),
        );
        h.run();
        h.get_by_label("+ Add an event…").click();
        h.run();
        for never in ["When it is unlocked", "When it is locked again", "When the player wakes up", "When its trap springs", "When its trap is disarmed", "When the player steps in"] {
            assert!(h.query_all_by_label(never).next().is_none(), "a character never gets {never}");
        }
        assert!(h.query_all_by_label("When it is defeated").next().is_some());
        // Searched: by its words, or by the name the manual's table gives it.
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the events").type_text("fight");
        h.run();
        assert!(h.query_all_by_label("When a fight starts").next().is_some() && h.query_all_by_label("When it is defeated").next().is_none());
        h.get_by_label("When a fight starts").click();
        h.run();
        assert_eq!(h.state().0[0]["on"], "CombatStart");
        // A barrel: neither locked nor a bed, no trap, nothing that breaks.
        h.state_mut().1 = serde_json::json!({"uid": 2, "kind": "Prop", "def": "barrel", "x": 0.0, "y": 0.0});
        h.run();
        h.get_by_label("+ Add an event…").click();
        h.run();
        for never in ["When it is unlocked", "When the player wakes up", "When its trap springs", "When it is defeated", "When a fight starts"] {
            assert!(h.query_all_by_label(never).next().is_none(), "a barrel never gets {never}");
        }
        assert!(h.query_all_by_label("When the hero searches here").next().is_some());
    }

    #[test]
    fn rows_keep_their_place_when_one_is_moved_or_removed() {
        let mut list: Vec<Value> = (0..5).map(Value::from).collect();
        let mut open = Some(3);
        apply(&mut list, Op::Move { from: 0, to: 4 }, &mut open);
        assert_eq!((list.clone(), open), (vec![1.into(), 2.into(), 3.into(), 4.into(), 0.into()], Some(2)));
        apply(&mut list, Op::Remove(0), &mut open);
        assert_eq!(open, Some(1));
        apply(&mut list, Op::Paste(0, 9.into()), &mut open);
        assert_eq!((list[0].clone(), open), (9.into(), Some(2)));
        apply(&mut list, Op::Duplicate(2), &mut open);
        assert_eq!((list.len(), list[2].clone(), list[3].clone(), open), (6, 3.into(), 3.into(), Some(2)));
        apply(&mut list, Op::Remove(2), &mut open);
        assert_eq!(open, None);
        apply(&mut list, Op::Move { from: 9, to: 0 }, &mut open);
        assert_eq!(list.len(), 5);
    }
}
