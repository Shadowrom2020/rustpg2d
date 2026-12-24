//! The event sheet: what happens in the game as rows to read. A trigger is *When* (its event),
//! *If* (its conditions) and *Do* (its actions); every condition and action is one line that
//! says what it does (`editor_core::events`), opened in place to change it, dragged to another
//! place in its list, copied to another list. New actions are picked from a searched palette
//! grouped as the manual groups them.
//!
//! The sheet is how the forms show lists of triggers, conditions and actions wherever they
//! are (a placed character, a zone, a definition, the branches of an *If*): `form/rows.rs` hands
//! such a list here. The values stay the files' own (JSON); nothing is stored differently.

use eframe::egui;
use editor_core::events;
use editor_core::schema::{Node, Shape};
use rustpg_engine::refactor::RefKind;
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

/// Where a list of the sheet is: the outermost list shown (`root`: the Inspector's events of a
/// thing, a definition's) and the list's place under it as a JSON pointer ("" = the root list
/// itself, `/0/actions`, `/0/actions/2/If/then`). Rows move between lists of one root.
#[derive(Clone, Debug, PartialEq)]
struct At {
    root: egui::Id,
    path: String,
}

/// The row whose fields are being shown (the lists in them are under it), while they are.
fn item_id() -> egui::Id {
    egui::Id::unique("event sheet: the row being shown")
}

/// Runs `f` with the row at `at` as the one whose fields are shown.
fn inside<R>(ctx: &egui::Context, at: At, f: impl FnOnce() -> R) -> R {
    let before = ctx.data(|d| d.get_temp::<Option<At>>(item_id())).flatten();
    ctx.data_mut(|d| d.insert_temp(item_id(), Some(at)));
    let r = f();
    ctx.data_mut(|d| d.insert_temp(item_id(), before));
    r
}

/// The pointer a list at `site` has under the row its form is of: `Action.If.then` is `/If/then`.
fn tail_of(site: &str) -> String {
    site.split('.').skip(1).map(|s| format!("/{s}")).collect()
}

/// Rows being dragged: of which root and list, which rows, what they held when the drag began.
#[derive(Clone)]
struct RowDrag {
    root: egui::Id,
    list: String,
    kind: Kind,
    rows: Vec<usize>,
    values: Vec<Value>,
}

/// Rows let go in another list of the same root: moved there by the root, once everything is
/// drawn (both lists are parts of its value).
#[derive(Clone, Debug, Default, PartialEq)]
struct CrossMove {
    from: String,
    rows: Vec<usize>,
    values: Vec<Value>,
    to: String,
    /// Before which row of the list at `to` they go (its length: at the end).
    at: usize,
}

fn cross_id(root: egui::Id) -> egui::Id {
    root.with("rows moved across")
}

/// Rows chosen together (Ctrl+click, Shift+click): of which list, which, and where a Shift+click
/// range starts. One list of a root at a time.
#[derive(Clone, Debug, Default)]
struct Chosen {
    list: String,
    rows: std::collections::BTreeSet<usize>,
    anchor: usize,
}

fn chosen_id(root: egui::Id) -> egui::Id {
    root.with("rows chosen")
}

/// The rows of the list at `at` that are chosen.
fn chosen_of(ctx: &egui::Context, at: &At) -> std::collections::BTreeSet<usize> {
    ctx.data(|d| d.get_temp::<Chosen>(chosen_id(at.root))).filter(|c| c.list == at.path).map(|c| c.rows).unwrap_or_default()
}

/// A click on row `k` with Ctrl (`range` false: taken or let go) or Shift (`range`: every row
/// from the last one clicked).
fn choose(ctx: &egui::Context, at: &At, k: usize, range: bool) {
    let id = chosen_id(at.root);
    let mut c = ctx.data(|d| d.get_temp::<Chosen>(id)).filter(|c| c.list == at.path).unwrap_or(Chosen { list: at.path.clone(), rows: Default::default(), anchor: k });
    if range {
        c.rows = (c.anchor.min(k)..=c.anchor.max(k)).collect();
    } else {
        if !c.rows.remove(&k) {
            c.rows.insert(k);
        }
        c.anchor = k;
    }
    ctx.data_mut(|d| d.insert_temp(id, c));
}

fn unchoose(ctx: &egui::Context, root: egui::Id) {
    ctx.data_mut(|d| d.remove_temp::<Chosen>(chosen_id(root)));
}

/// What the modifiers of a click ask for: `Some(false)` with Ctrl (one row more or less),
/// `Some(true)` with Shift (a range), `None` for a plain click.
fn choosing(ui: &egui::Ui) -> Option<bool> {
    ui.input(|i| if i.modifiers.shift { Some(true) } else if i.modifiers.command { Some(false) } else { None })
}

/// What a row's menu or a drag asked for (rows by their place in the list).
enum Op {
    Remove(Vec<usize>),
    /// Takes the rows out and puts them back together, the first at `to` of the list without them.
    Move { from: Vec<usize>, to: usize },
    /// Copies of the rows, after the last of them.
    Duplicate(Vec<usize>),
    /// Puts copied rows in before row `k` (or at the end).
    Paste(usize, Vec<Value>),
    /// Takes an answer of the choice in row `choice` away, with what it leads to.
    RemoveAnswer { choice: usize, answer: usize },
    /// Actions switched off (kept, skipped by the game), or on again when all of them are off.
    Toggle(Vec<usize>),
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

fn copied(ui: &egui::Ui, kind: Kind) -> Option<Vec<Value>> {
    ui.data(|d| d.get_temp::<Vec<Value>>(clip_id(kind))).filter(|c| !c.is_empty())
}

/// `n` rows of a kind in words: *an action*, *3 actions*.
fn rows_words(kind: Kind, n: usize) -> String {
    let (one, many) = kind.words();
    match n {
        1 => format!("{} {one}", if kind == Kind::Condition { "a" } else { "an" }),
        n => format!("{n} {many}"),
    }
}

/// A definition's name, for the lines.
fn name_of(cx: &Cx, kind: RefKind, id: &str) -> Option<String> {
    cx.lists.iter().find(|(k, _)| *k == kind).and_then(|(_, l)| l.iter().find(|(i, _)| i == id)).map(|(_, n)| n.clone()).filter(|n| !n.is_empty())
}

/// What a condition or an action is called (*Say*, *Has item*), for the steps' names.
fn label_of(kind: Kind, v: &Value) -> String {
    match kind {
        Kind::Action => {
            // (A switched-off action is named by what it is.)
            let name = events::variant(events::switched_off(v).unwrap_or(v)).0;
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
    // (One row is named by what it is: *an action removed (Give item)*; several are counted.)
    let named = |rows: &[usize], how: &str| match rows {
        [k] => list.get(*k).map_or_else(|| format!("{} {how}", rows_words(kind, 1)), |v| format!("{} {how} ({})", rows_words(kind, 1), label_of(kind, v))),
        _ => format!("{} {how}", rows_words(kind, rows.len())),
    };
    match op {
        Op::Remove(k) => named(k, "removed"),
        Op::Move { from, .. } => format!("{} moved", rows_words(kind, from.len())),
        Op::Duplicate(k) => named(k, "duplicated"),
        Op::Paste(_, v) if v.len() == 1 => format!("{} pasted ({})", rows_words(kind, 1), label_of(kind, &v[0])),
        Op::Paste(_, v) => format!("{} pasted", rows_words(kind, v.len())),
        Op::RemoveAnswer { .. } => "an answer removed".to_string(),
        Op::Toggle(k) => {
            let on = k.iter().all(|i| list.get(*i).is_some_and(|v| events::switched_off(v).is_some()));
            named(k, if on { "switched on" } else { "switched off" })
        }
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
///
/// The first list shown of a thing is its root: every list under it (an event's actions, an
/// *If*'s branches) knows its place in it, so rows dragged from one into another are moved by
/// the root, as one change.
pub fn list(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize) -> Option<bool> {
    let kind = Kind::of(inner)?;
    let parent = ui.data(|d| d.get_temp::<Option<At>>(item_id())).flatten();
    let root = parent.is_none();
    let at = match parent {
        Some(p) => At { root: p.root, path: format!("{}{}", p.path, tail_of(site)) },
        None => At { root: ui.make_persistent_id(("event sheet root", site)), path: String::new() },
    };
    let mut changed = match kind {
        Kind::Trigger => triggers(ui, cx, inner, site, list, depth, &at),
        _ => rows(ui, cx, inner, site, list, depth, kind, "", &at),
    };
    if root {
        if let Some(m) = ui.data_mut(|d| d.remove_temp::<CrossMove>(cross_id(at.root))) {
            let mut whole = Value::Array(std::mem::take(list));
            if move_across(&mut whole, &m) {
                let kind = if m.to.ends_with("/conditions") { Kind::Condition } else { Kind::Action };
                cx.said.sheet(format!("{} moved to another list", rows_words(kind, m.rows.len())));
                changed = true;
            }
            if let Value::Array(l) = whole {
                *list = l;
            }
        }
    }
    Some(changed)
}

/// Moves the rows of a [`CrossMove`] within `root` (the whole list the sheet shows, as one
/// value). Refused (false) when they aren't there as they were when the drag began, when the
/// place is inside one of them (an *If* into its own branch), or isn't a list.
fn move_across(root: &mut Value, m: &CrossMove) -> bool {
    let mut rows = m.rows.clone();
    rows.sort_unstable();
    rows.dedup();
    if rows.is_empty() || rows.len() != m.values.len() || rows.iter().any(|r| m.to.starts_with(&format!("{}/{r}/", m.from)) || m.to == format!("{}/{r}", m.from)) {
        return false;
    }
    let Some(Value::Array(src)) = root.pointer(&m.from) else { return false };
    if rows.iter().zip(&m.values).any(|(r, v)| src.get(*r) != Some(v)) || !matches!(root.pointer(&m.to), Some(Value::Array(_))) {
        return false;
    }
    if let Some(Value::Array(src)) = root.pointer_mut(&m.from) {
        for r in rows.iter().rev() {
            src.remove(*r);
        }
    }
    let to = shifted(&m.to, &m.from, &rows);
    let Some(Value::Array(dst)) = root.pointer_mut(&to) else { return false };
    let at = m.at.min(dst.len());
    for (i, v) in m.values.iter().enumerate() {
        dst.insert(at + i, v.clone());
    }
    true
}

/// A list's pointer `to` after rows `removed` were taken out of the list at `from`: a list
/// inside a later row of it moves up with that row.
fn shifted(to: &str, from: &str, removed: &[usize]) -> String {
    let prefix = format!("{from}/");
    let Some(rest) = to.strip_prefix(&prefix) else { return to.to_string() };
    let (idx, tail) = rest.split_once('/').unwrap_or((rest, ""));
    let Ok(i) = idx.parse::<usize>() else { return to.to_string() };
    let i = i - removed.iter().filter(|r| **r < i).count();
    if tail.is_empty() {
        format!("{prefix}{i}")
    } else {
        format!("{prefix}{i}/{tail}")
    }
}

/// Applies what a row asked for; `open`: the row that is open, which stays the same row.
fn apply(list: &mut Vec<Value>, op: Op, open: &mut Option<usize>) {
    // Which row each place held before (None: a new row), so the open one is followed.
    let mut was: Vec<Option<usize>> = (0..list.len()).map(Some).collect();
    let valid = |rows: &[usize], n: usize| -> Vec<usize> {
        let mut r: Vec<usize> = rows.iter().copied().filter(|k| *k < n).collect();
        r.sort_unstable();
        r.dedup();
        r
    };
    match op {
        Op::Remove(rows) => {
            for k in valid(&rows, list.len()).into_iter().rev() {
                list.remove(k);
                was.remove(k);
            }
        }
        Op::Move { from, to } => {
            let rows = valid(&from, list.len());
            if rows.is_empty() {
                return;
            }
            let (mut taken, mut taken_was) = (Vec::new(), Vec::new());
            for k in rows.into_iter().rev() {
                taken.insert(0, list.remove(k));
                taken_was.insert(0, was.remove(k));
            }
            let to = to.min(list.len());
            for (i, (v, w)) in taken.into_iter().zip(taken_was).enumerate() {
                list.insert(to + i, v);
                was.insert(to + i, w);
            }
        }
        Op::Duplicate(rows) => {
            let rows = valid(&rows, list.len());
            let Some(&last) = rows.last() else { return };
            let copies: Vec<Value> = rows.iter().map(|k| list[*k].clone()).collect();
            for (i, v) in copies.into_iter().enumerate() {
                list.insert(last + 1 + i, v);
                was.insert(last + 1 + i, None);
            }
        }
        Op::Paste(k, values) => {
            let k = k.min(list.len());
            for (i, v) in values.into_iter().enumerate() {
                list.insert(k + i, v);
                was.insert(k + i, None);
            }
        }
        Op::RemoveAnswer { choice, answer } => {
            events::remove_answer(list, choice, answer);
            *open = None;
            return;
        }
        Op::Toggle(rows) => {
            let rows = valid(&rows, list.len());
            // (All off: on again; else the ones still on go off.)
            let on = rows.iter().all(|k| events::switched_off(&list[*k]).is_some());
            for k in rows {
                if on || events::switched_off(&list[k]).is_none() {
                    list[k] = events::toggle_off(&list[k]);
                }
            }
        }
    }
    *open = open.and_then(|o| was.iter().position(|w| *w == Some(o)));
}

/// A row's menu, for the rows `rows` (the one clicked, or every chosen one with it) of `list`.
/// Returns what was picked.
fn row_menu(ui: &mut egui::Ui, kind: Kind, rows: &[usize], list: &[Value]) -> Option<Op> {
    let mut op = None;
    let n = list.len();
    let (first, last) = (rows.iter().copied().min().unwrap_or(0), rows.iter().copied().max().unwrap_or(0));
    // (One row: the words alone; several: how many.)
    let what = |verb: &str| if rows.len() == 1 { verb.to_string() } else { format!("{verb} {}", rows_words(kind, rows.len())) };
    if ui.add_enabled(first > 0, egui::Button::new(what("Move up"))).clicked() {
        op = Some(Op::Move { from: rows.to_vec(), to: first - 1 });
    }
    if ui.add_enabled(last + 1 < n, egui::Button::new(what("Move down"))).clicked() {
        op = Some(Op::Move { from: rows.to_vec(), to: first + 1 });
    }
    ui.separator();
    if ui.button(what("Duplicate")).clicked() {
        op = Some(Op::Duplicate(rows.to_vec()));
    }
    let values = || rows.iter().filter_map(|k| list.get(*k).cloned()).collect::<Vec<Value>>();
    if ui.button(what("Copy")).on_hover_text(format!("Pasted into any list of {}: another event, another character, another map", kind.words().1)).clicked() {
        ui.data_mut(|d| d.insert_temp(clip_id(kind), values()));
        ui.close();
    }
    if ui.button(what("Cut")).clicked() {
        ui.data_mut(|d| d.insert_temp(clip_id(kind), values()));
        op = Some(Op::Remove(rows.to_vec()));
    }
    if let Some(v) = copied(ui, kind) {
        if ui.button("Paste above").clicked() {
            op = Some(Op::Paste(first, v));
        }
    }
    if kind == Kind::Action {
        ui.separator();
        let all_off = rows.iter().all(|k| list.get(*k).is_some_and(|v| events::switched_off(v).is_some()));
        let tip = if all_off { "The game does it again" } else { "Kept where it stands, but the game skips it: to try what happens without it" };
        if ui.button(what(if all_off { "Switch on" } else { "Switch off" })).on_hover_text(tip).clicked() {
            op = Some(Op::Toggle(rows.to_vec()));
        }
    }
    ui.separator();
    if ui.button(what("Delete")).clicked() {
        op = Some(Op::Remove(rows.to_vec()));
    }
    if op.is_some() {
        ui.close();
    }
    op
}

/// Conditions or actions: a line each, the open one with its fields under it. `within`: the
/// event they are of (*When talked to*; "" = none), for the step's name; `at`: where the list is.
#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize, kind: Kind, within: &str, at: &At) -> bool {
    let list_id = ui.make_persistent_id(("event sheet", site, kind));
    let mut open: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(list_id)).flatten().filter(|k| *k < list.len());
    let lines: Vec<String> = list.iter().map(|v| line(cx, kind, v)).collect();
    let n = list.len();
    let chosen = chosen_of(ui.ctx(), at);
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
                if talk_row(ui, cx, inner, list, k, depth, at, &chosen, &mut op, within) {
                    cx.said.sheet(format!("{} changed", label_of(kind, &list[k])));
                    changed = true;
                }
                return;
            }
            let is_open = open == Some(k);
            let off = kind == Kind::Action && events::switched_off(&list[k]).is_some();
            let text = if off { egui::RichText::new(lines[k].as_str()).weak().strikethrough() } else { egui::RichText::new(lines[k].as_str()) };
            let r = ui
                .horizontal(|ui| {
                    ui.weak(format!("{}.", k + 1));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").on_hover_text(format!("Remove this {}", kind.words().0)).clicked() {
                            op = Some(Op::Remove(vec![k]));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Button::selectable(is_open || chosen.contains(&k), text).truncate().sense(egui::Sense::click_and_drag()))).inner
                    })
                    .inner
                })
                .inner;
            let r = if off { r.on_hover_text("Switched off: the game skips it (right-click: Switch on)") } else { r };
            if r.clicked() {
                match choosing(ui) {
                    // Ctrl / Shift: rows chosen together, for the menu or a drag.
                    Some(range) => choose(ui.ctx(), at, k, range),
                    None => {
                        unchoose(ui.ctx(), at.root);
                        open = (!is_open).then_some(k);
                    }
                }
            }
            handle(ui, &r, kind, at, k, list, &chosen, &mut op);
            let item = &mut list[k];
            if is_open {
                let row = At { root: at.root, path: format!("{}/{k}", at.path) };
                let ctx = ui.ctx().clone();
                if inside(&ctx, row, || ui.indent("open row", |ui| form::body(ui, cx, inner, site, item, depth + 1)).inner) {
                    cx.said.sheet(format!("{} changed", label_of(kind, item)));
                    changed = true;
                }
            }
        });
    }
    if let Some(op) = op {
        cx.said.sheet(op_words(kind, &op, list));
        apply(list, op, &mut open);
        unchoose(ui.ctx(), at.root);
        changed = true;
    }
    let speaker = (kind == Kind::Action).then(|| events::next_speaker(list));
    let (new, dropped) = add_menu(ui, inner, site, kind, speaker, at, list);
    if let Some(m) = dropped {
        // Rows let go on the end of their own list: moved to its end.
        cx.said.sheet(op_words(kind, &m, list));
        apply(list, m, &mut open);
        changed = true;
    }
    if let Some(new) = new {
        // (A line is written where it stands; anything else opens to be filled in. Pasted rows
        // come as they were.)
        let talk = new.len() > 1 || matches!(events::variant(&new[0]).0, "Dialog" | "Choice");
        let words = if new.len() == 1 { format!("{} added", rows_words(kind, 1)) } else { format!("{} pasted", rows_words(kind, new.len())) };
        let name = if new.len() == 1 { format!(" ({})", label_of(kind, &new[0])) } else { String::new() };
        cx.said.sheet(if within.is_empty() { format!("{words}{name}") } else { format!("{words} to {within}{name}") });
        list.extend(new);
        open = (!talk).then_some(list.len() - 1);
        changed = true;
    }
    ui.data_mut(|d| d.insert_temp(list_id, open));
    changed
}

/// What a row's handle does besides being clicked: dragged (with the rows chosen with it) onto
/// another row of a list of the same kind under the same root, it goes there; the right button
/// opens the row's menu.
#[allow(clippy::too_many_arguments)]
fn handle(ui: &egui::Ui, r: &egui::Response, kind: Kind, at: &At, k: usize, list: &[Value], chosen: &std::collections::BTreeSet<usize>, op: &mut Option<Op>) {
    let mine: Vec<usize> = if chosen.contains(&k) { chosen.iter().copied().filter(|i| *i < list.len()).collect() } else { vec![k] };
    if r.drag_started() {
        r.dnd_set_drag_payload(RowDrag { root: at.root, list: at.path.clone(), kind, rows: mine.clone(), values: mine.iter().map(|i| list[*i].clone()).collect() });
    }
    let fits = |d: &RowDrag| d.root == at.root && d.kind == kind && !(d.list == at.path && d.rows.contains(&k));
    if let Some(d) = r.dnd_hover_payload::<RowDrag>().filter(|d| fits(d)) {
        let below = d.list == at.path && d.rows.first().is_some_and(|f| *f < k);
        let y = if below { r.rect.bottom() } else { r.rect.top() };
        ui.painter().hline(r.rect.x_range(), y, egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    if let Some(d) = crate::dragref::released::<RowDrag>(r, |d| fits(d)) {
        *op = drop_rows(ui.ctx(), &d, at, k);
    }
    r.context_menu(|ui| {
        if let Some(picked) = row_menu(ui, kind, &mine, list) {
            *op = Some(picked);
        }
    });
}

/// Rows let go before row `k` of the list at `at` (its length: at its end). In their own list
/// they are moved at once (after `k` when they come from above it); from another list the root
/// moves them, once everything is drawn.
fn drop_rows(ctx: &egui::Context, d: &RowDrag, at: &At, k: usize) -> Option<Op> {
    unchoose(ctx, at.root);
    if d.list == at.path {
        let below = d.rows.first().is_some_and(|f| *f < k);
        let before = d.rows.iter().filter(|r| **r < k).count();
        // (Where row k is once they are out; past its end: at the end.)
        return Some(Op::Move { from: d.rows.clone(), to: k - before + usize::from(below) });
    }
    ctx.data_mut(|m| m.insert_temp(cross_id(at.root), CrossMove { from: d.list.clone(), rows: d.rows.clone(), values: d.values.clone(), to: at.path.clone(), at: k }));
    None
}

/// A text of a row's fields, changed in place.
fn text_of(fields: &serde_json::Map<String, Value>, key: &str) -> String {
    fields.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

/// A line of a conversation: who speaks and what is said, written where it stands; a question
/// with its answers side by side (one under the other where there is no room) and, under each,
/// what it leads to. The line being written is shown in the game's own dialog box beside it.
#[allow(clippy::too_many_arguments)]
fn talk_row(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, list: &mut [Value], k: usize, depth: usize, at: &At, chosen: &std::collections::BTreeSet<usize>, op: &mut Option<Op>, within: &str) -> bool {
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
    let picked = chosen.contains(&k);
    let Some(fields) = list[k].as_object_mut().and_then(|m| m.values_mut().next()).and_then(Value::as_object_mut) else { return false };
    let mut changed = false;
    let (mut speaker, mut text) = (text_of(fields, "speaker"), text_of(fields, "text"));
    // (In a narrow panel, an Inspector beside the map, what is said goes under the speaker on
    // a row of its own rather than into a sliver beside it.)
    let mut below = false;
    let hint = if question { "the question" } else { "what is said" };
    let name = if question { "The question" } else { "What is said" };
    let mut writing = false;
    let number = ui
        .horizontal(|ui| {
            let mark = egui::RichText::new(format!("{}.", k + 1));
            let mark = if picked { mark.strong().color(ui.visuals().selection.stroke.color) } else { mark.weak() };
            let r = ui.add(egui::Label::new(mark).sense(egui::Sense::click_and_drag())).on_hover_text("Drag to move the line (Ctrl+click: chosen with others); right-click for more");
            // The speaker's face, when a character of that name is known.
            let face = cx.lists.iter().find(|(kind, _)| *kind == RefKind::Character).and_then(|(_, l)| l.iter().find(|(_, name)| !name.is_empty() && name.eq_ignore_ascii_case(&speaker))).map(|(id, _)| id.clone());
            if let (Some(id), Some(p)) = (face, cx.pictures.as_mut()) {
                crate::thumbs::boxed(ui, 22.0, || p.of(RefKind::Character, &id));
            }
            let who = ui.add(egui::TextEdit::singleline(&mut speaker).hint_text("who").desired_width(96.0));
            who.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Who speaks"));
            changed |= who.changed();
            writing |= who.has_focus();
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
                    *op = Some(Op::Remove(vec![k]));
                }
                if !below {
                    let said = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(hint));
                    said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
                    changed |= said.changed();
                    writing |= said.has_focus();
                }
            });
            r
        })
        .inner;
    if below {
        let said = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(1).desired_width(f32::INFINITY).hint_text(hint));
        said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
        changed |= said.changed();
        writing |= said.has_focus();
    }
    if changed {
        fields.insert("speaker".into(), speaker.clone().into());
        fields.insert("text".into(), text.clone().into());
    }
    let mut options: Vec<String> = fields.get("options").and_then(Value::as_array).map(|o| o.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    let mut var = text_of(fields, "var");
    // The line in the game's own dialog box, while it is being written (or its row chosen).
    if writing || picked {
        crate::dialogpreview::ask(ui, &speaker, &text, question.then_some(options.as_slice()));
    }
    // The number: a click chooses the line (Ctrl: with others, Shift: a range), a drag moves it.
    if number.clicked() {
        match choosing(ui) {
            Some(range) => choose(ui.ctx(), at, k, range),
            None if picked && chosen.len() == 1 => unchoose(ui.ctx(), at.root),
            None => {
                unchoose(ui.ctx(), at.root);
                choose(ui.ctx(), at, k, false);
            }
        }
    }
    handle(ui, &number, Kind::Action, at, k, list, chosen, op);
    if !question {
        return changed;
    }
    // The answers, each with what it leads to: side by side when there is room for them.
    let (mut options_changed, mut add_branch) = (false, None);
    let n_answers = options.len();
    let mut answer = |ui: &mut egui::Ui, o: usize, wide: bool| {
        ui.push_id(o, |ui| {
            ui.horizontal(|ui| {
                ui.weak(format!("answer {}", o + 1));
                // (As wide as there is room for, beside its two buttons.)
                let width = if wide { ui.available_width() - 70.0 } else { (ui.available_width() - 90.0).clamp(80.0, 280.0) };
                let r = ui.add(egui::TextEdit::singleline(&mut options[o]).hint_text("an answer").desired_width(width.max(60.0)));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Answer {}", o + 1)));
                options_changed |= r.changed();
                if ui.small_button("x").on_hover_text("Remove this answer and what it leads to").clicked() {
                    *op = Some(Op::RemoveAnswer { choice: k, answer: o });
                }
            });
            if events::branch_of(list, k, o).is_none() && ui.small_button("+ then…").on_hover_text("What happens after this answer").clicked() {
                add_branch = Some(o);
            }
            // When the answer is offered: its conditions (the Choice's `shown_if`, a list an answer).
            changed |= answer_conditions(ui, cx, inner, list, k, o, depth, at, within);
            // What it leads to: the actions of the If behind the question that asks for it.
            if let Some(j) = events::branch_of(list, k, o) {
                let mut then = list[j].pointer_mut("/If/then").map(Value::take).unwrap_or_default();
                if let Value::Array(then_list) = &mut then {
                    let branch = At { root: at.root, path: format!("{}/{j}/If/then", at.path) };
                    ui.indent("then", |ui| changed |= rows(ui, cx, inner, "Action.If.then", then_list, depth + 1, Kind::Action, within, &branch));
                }
                if let Some(slot) = list[j].pointer_mut("/If/then") {
                    *slot = then;
                }
            }
        });
    };
    ui.indent("answers", |ui| {
        // (Each answer a column of at least 220 points; else one under the other.)
        let side_by_side = n_answers >= 2 && ui.available_width() / n_answers as f32 >= 220.0;
        if side_by_side {
            ui.columns(n_answers, |cols| {
                for (o, col) in cols.iter_mut().enumerate() {
                    answer(col, o, true);
                }
            });
        } else {
            for o in 0..n_answers {
                answer(ui, o, false);
            }
        }
    });
    ui.indent("answers' variable", |ui| {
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
        *op = Some(Op::Paste(events::branch_place(list, k, o), vec![events::new_branch(var.trim(), o)]));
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

/// The conditions answer `o` of the question at `k` is offered under (none: always), as rows of
/// conditions under it; *+ only if…* starts them.
#[allow(clippy::too_many_arguments)]
fn answer_conditions(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, list: &mut [Value], k: usize, o: usize, depth: usize, at: &At, within: &str) -> bool {
    let Some(cond) = inner.at("/Choice/shown_if/0/0") else { return false };
    let mut conds: Vec<Value> = list[k].pointer(&format!("/Choice/shown_if/{o}")).and_then(Value::as_array).cloned().unwrap_or_default();
    let open_id = ui.make_persistent_id("answer's conditions open");
    let open = !conds.is_empty() || ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        let r = ui.small_button("+ only if…").on_hover_text("Offer this answer only while conditions hold (the hero's alignment, a flag, an item…)");
        form::name(&r, format!("Only if, answer {}", o + 1));
        if r.clicked() {
            ui.data_mut(|d| d.insert_temp(open_id, true));
        }
        return false;
    }
    let mut changed = false;
    ui.horizontal_top(|ui| {
        ui.weak("only if").on_hover_text("The answer is offered only while all of these hold; it keeps its number when others are left out");
        ui.vertical(|ui| {
            let place = At { root: at.root, path: format!("{}/{k}/Choice/shown_if/{o}", at.path) };
            changed = rows(ui, cx, cond, "Action.Choice.shown_if", &mut conds, depth + 1, Kind::Condition, within, &place);
        });
    });
    if changed {
        let Some(fields) = list[k].get_mut("Choice").and_then(Value::as_object_mut) else { return false };
        let mut all: Vec<Value> = fields.get("shown_if").and_then(Value::as_array).cloned().unwrap_or_default();
        if all.len() <= o {
            all.resize(o + 1, Value::Array(Vec::new()));
        }
        all[o] = Value::Array(conds);
        // (Answers without conditions at the end need no entry; none at all: no field.)
        while all.last().is_some_and(|w| w.as_array().is_some_and(Vec::is_empty)) {
            all.pop();
        }
        if all.is_empty() {
            fields.remove("shown_if");
        } else {
            fields.insert("shown_if".into(), Value::Array(all));
        }
    }
    changed
}

/// *+ Add…*: what a new row starts as, picked from a searched list (actions: by their groups),
/// or the rows copied last (*Paste*). `speaker`: for a list of actions, who a new line of talk
/// is spoken by. Rows dragged onto it go to the end of the list at `at` (`list`): what that
/// asks for in their own list comes back second.
fn add_menu(ui: &mut egui::Ui, inner: Node, site: &str, kind: Kind, speaker: Option<String>, at: &At, list: &[Value]) -> (Option<Vec<Value>>, Option<Op>) {
    let (one, _) = kind.words();
    let mut pick = None;
    let mut dropped = None;
    let row = ui.horizontal(|ui| {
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
                        let name = serde_json::from_value::<rustpg_engine::events::TriggerOn>(value["on"].clone()).map(|t| t.label().to_lowercase()).unwrap_or_default();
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
        let mut pasted = None;
        if let Some(v) = copied(ui, kind) {
            let what = if v.len() == 1 { format!("The {one} copied last, at the end") } else { format!("The {} copied last, at the end", rows_words(kind, v.len())) };
            if ui.small_button("Paste").on_hover_text(what).clicked() {
                pasted = Some(v);
            }
        }
        pasted
    });
    // The end of the list: where rows dragged here go.
    let r = row.response;
    let fits = |d: &RowDrag| d.root == at.root && d.kind == kind;
    if let Some(_d) = r.dnd_hover_payload::<RowDrag>().filter(|d| fits(d)) {
        ui.painter().hline(r.rect.x_range(), r.rect.top(), egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    if let Some(d) = crate::dragref::released::<RowDrag>(&r, |d| fits(d) && !(d.list == at.path && d.rows.iter().all(|k| *k + 1 >= list.len()) && d.rows.len() == 1)) {
        dropped = drop_rows(ui.ctx(), &d, at, list.len());
    }
    (row.inner.or_else(|| pick.map(|p| vec![p])), dropped)
}

/// *When* inside an event: the event it waits for, picked among those that reach its owner
/// there (as *+ Add an event…* offers them, for the list at `site`), then what that event
/// names. A kind already set that doesn't reach it there is kept, and said so.
fn when_row(ui: &mut egui::Ui, cx: &mut Cx, node: Node, site: &str, v: &mut Value, depth: usize) -> bool {
    let none = |_: RefKind, _: &str| None;
    let offered: Vec<Value> = new_events(ui.ctx(), site).into_iter().filter_map(|t| t.get("on").cloned()).collect();
    let now = events::variant(v).0.to_string();
    let reaches = offered.iter().any(|on| events::variant(on).0 == now);
    let help = |on: &Value| match node.shape() {
        Shape::Choice(variants) => variants.iter().find(|x| x.name == events::variant(on).0).map(|x| x.help()).unwrap_or_default(),
        _ => String::new(),
    };
    let mut changed = false;
    ui.horizontal(|ui| {
        let by = ui.allocate_ui_with_layout(egui::vec2(34.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(egui::RichText::new("When").strong()).on_hover_text("The event this waits for: the ones that can come to it here")).inner.id;
        let shown = events::trigger_summary(v, &none);
        let width = (ui.available_width() - 8.0).clamp(120.0, 320.0);
        let r = egui::ComboBox::from_id_salt("when").selected_text(egui::RichText::new(&shown)).truncate().width(width).height(360.0).show_ui(ui, |ui| {
            for on in &offered {
                let same = events::variant(on).0 == now;
                let tip = help(on);
                let r = ui.selectable_label(same, events::trigger_summary(on, &none));
                let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                // (The same kind keeps what was chosen for it: its flag, its hour…)
                if r.clicked() && !same {
                    *v = on.clone();
                    changed = true;
                }
            }
            if !reaches {
                ui.separator();
                let _ = ui.selectable_label(true, format!("{shown} (kept: it doesn't come here)"));
            }
        });
        let r = r.response.labelled_by(by);
        if !reaches {
            r.on_hover_text("This event can't come to what these events belong to (kept as it was set: pick one of the others to change it)");
        } else if let Some(tip) = Some(help(v)).filter(|t| !t.is_empty()) {
            r.on_hover_text(tip);
        }
    });
    if !reaches {
        ui.colored_label(ui.visuals().warn_fg_color, "Not among the events that come to it here: pick one above to change it.");
    }
    changed |= form::choice_fields(ui, cx, node, v, depth);
    changed
}

/// Triggers: each *When … · n actions*, opened as When / If / Do.
fn triggers(ui: &mut egui::Ui, cx: &mut Cx, inner: Node, site: &str, list: &mut Vec<Value>, depth: usize, at: &At) -> bool {
    let Shape::Struct(fields) = inner.shape() else { return false };
    let list_id = ui.make_persistent_id(("event sheet", site, Kind::Trigger));
    let lines: Vec<String> = list.iter().map(|v| line(cx, Kind::Trigger, v)).collect();
    let n = list.len();
    let (mut changed, mut op) = (false, None);
    for k in 0..n {
        let once = list[k].get("once").and_then(Value::as_bool).unwrap_or(false);
        let within = when_of(&list[k]);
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
                if let Some(picked) = row_menu(ui, Kind::Trigger, &[k], list) {
                    op = Some(picked);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("x").on_hover_text("Remove this event with all it does").clicked() {
                    op = Some(Op::Remove(vec![k]));
                }
                if tryable && ui.small_button("Try it").on_hover_text("Plays the game beside it with this event alone raised: what it does, with the test setup's flags and things").clicked() {
                    let on = list[k].get("on").cloned().unwrap_or(Value::Null);
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("event tried"), (on, k)));
                }
            });
        });
        let item = &mut list[k];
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
                            if when_row(ui, cx, field.node, site, v, depth + 1) {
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
                                    let place = At { root: at.root, path: format!("{}/{k}/{}", at.path, field.key) };
                                    changed |= rows(ui, cx, of, &fsite, items, depth + 1, if conditions { Kind::Condition } else { Kind::Action }, &within, &place);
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
        let when = |rows: &[usize]| rows.first().and_then(|k| list.get(*k)).map(when_of).unwrap_or_default();
        cx.said.sheet(match &op {
            Op::Remove(k) => format!("an event removed ({})", when(k)),
            Op::Move { .. } => "an event moved".to_string(),
            Op::Duplicate(k) => format!("an event duplicated ({})", when(k)),
            Op::Paste(_, v) => format!("an event pasted ({})", v.first().map(when_of).unwrap_or_default()),
            Op::RemoveAnswer { .. } | Op::Toggle(_) => "an event changed".to_string(),
        });
        apply(list, op, &mut None);
        changed = true;
    }
    if let (Some(new), _) = add_menu(ui, inner, site, Kind::Trigger, None, at, list) {
        cx.said.sheet(if new.len() == 1 { format!("an event added ({})", when_of(&new[0])) } else { format!("{} events pasted", new.len()) });
        list.extend(new);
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
    fn an_answer_is_offered_only_under_its_conditions() {
        let mut h = sheet();
        let ask = serde_json::json!({"Choice": {"speaker": "Halden", "text": "Well?", "options": ["Tell me", "Help", "Farewell"], "var": "ask"}});
        h.state_mut().elder = vec![serde_json::json!({"on": "Interact", "conditions": [], "actions": [ask], "once": false})];
        h.run();
        assert_eq!(h.query_all_by_label_contains("Only if, answer").count(), 3, "each answer offers conditions");
        // The second answer only for a good hero: its conditions start, a condition is picked.
        h.get_by_label("Only if, answer 2").click();
        h.run();
        let alignment = events::condition_templates().iter().find(|(_, v)| v.pointer("/cond/Alignment").is_some()).unwrap().0.clone();
        h.query_all_by_label("+ Add a condition…").last().unwrap().click();
        h.run();
        // (Searched: the list is longer than its menu.)
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the conditions");
        search.focus();
        search.type_text("Alignment");
        h.run();
        h.get_by_label(alignment.as_str()).click();
        h.run();
        let choice = h.state().elder[0]["actions"][0]["Choice"].clone();
        assert_eq!(choice["shown_if"].as_array().unwrap().len(), 2, "{choice}");
        assert_eq!(choice["shown_if"][0], serde_json::json!([]));
        assert!(choice["shown_if"][1][0].pointer("/cond/Alignment").is_some(), "{choice}");
        assert!(h.state().elder[0]["conditions"].as_array().unwrap().is_empty(), "the event's own conditions are untouched");
        assert_eq!(h.query_all_by_label_contains("Only if, answer").count(), 2, "the second answer shows its conditions");
        // Read by the engine as it is written.
        let back: rustpg_engine::events::Action = serde_json::from_value(h.state().elder[0]["actions"][0].clone()).unwrap();
        assert_eq!(back.answer_conditions().len(), 2);
        // Its condition taken away again: no conditions are kept.
        let cond = events::condition_summary(&choice["shown_if"][1][0], &none);
        h.query_all_by_label_contains(&cond).last().unwrap().click_secondary();
        h.run();
        h.get_by_label("Delete").click();
        h.run();
        assert!(h.state().elder[0]["actions"][0]["Choice"].get("shown_if").is_none(), "{}", h.state().elder[0]);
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
    fn the_kind_of_an_event_offers_what_reaches_it_and_keeps_what_is_set() {
        let none = |_: RefKind, _: &str| None;
        // The words of an event of a zone that never comes to a character: the player stepping in.
        let zone_only = events::trigger_templates(Some(rustpg_engine::events::TriggerOwner::Zone)).into_iter().map(|t| t["on"].clone()).find(|on| !events::trigger_templates(Some(rustpg_engine::events::TriggerOwner::Character)).iter().any(|t| t["on"] == *on)).unwrap();
        let zone_words = events::trigger_summary(&zone_only, &none);
        let mut h = sheet();
        h.state_mut().elder = vec![serde_json::json!({"on": "Interact", "conditions": [], "actions": [], "once": false})];
        h.run();
        // The character's one event is open: its When offers what reaches a character.
        h.get_by_label("When").click();
        h.run();
        assert!(h.query_all_by_label("it is defeated").next().is_some());
        assert!(h.query_all_by_label(&zone_words).next().is_none(), "a character never gets {zone_words}");
        h.get_by_label("it is defeated").click();
        h.run();
        assert_eq!(h.state().elder[0]["on"], "Defeat");
        assert!(h.state().said.last().unwrap().contains("became When it is defeated"), "{:?}", h.state().said);
        // A kind that never comes here (old data, or copied from a zone) is kept and said so.
        h.state_mut().elder[0]["on"] = zone_only.clone();
        h.run();
        assert!(h.query_all_by_label_contains("Not among the events that come to it here").next().is_some());
        h.get_by_label("When").click();
        h.run();
        assert!(h.query_all_by_label(&format!("{zone_words} (kept: it doesn't come here)")).next().is_some());
        assert_eq!(h.state().elder[0]["on"], zone_only, "looking doesn't change it");
    }

    #[test]
    fn rows_keep_their_place_when_one_is_moved_or_removed() {
        let mut list: Vec<Value> = (0..5).map(Value::from).collect();
        let mut open = Some(3);
        apply(&mut list, Op::Move { from: vec![0], to: 4 }, &mut open);
        assert_eq!((list.clone(), open), (vec![1.into(), 2.into(), 3.into(), 4.into(), 0.into()], Some(2)));
        apply(&mut list, Op::Remove(vec![0]), &mut open);
        assert_eq!(open, Some(1));
        apply(&mut list, Op::Paste(0, vec![9.into()]), &mut open);
        assert_eq!((list[0].clone(), open), (9.into(), Some(2)));
        apply(&mut list, Op::Duplicate(vec![2]), &mut open);
        assert_eq!((list.len(), list[2].clone(), list[3].clone(), open), (6, 3.into(), 3.into(), Some(2)));
        apply(&mut list, Op::Remove(vec![2]), &mut open);
        assert_eq!(open, None);
        apply(&mut list, Op::Move { from: vec![9], to: 0 }, &mut open);
        assert_eq!(list.len(), 5);
        // Several rows as one: moved together (the open one followed), duplicated after the last,
        // pasted in order, removed.
        let mut list: Vec<Value> = (0..6).map(Value::from).collect();
        let mut open = Some(4);
        apply(&mut list, Op::Move { from: vec![1, 4], to: 3 }, &mut open);
        assert_eq!((list.clone(), open), ([0, 2, 3, 1, 4, 5].map(Value::from).to_vec(), Some(4)));
        apply(&mut list, Op::Duplicate(vec![0, 2]), &mut open);
        assert_eq!(list, [0, 2, 3, 0, 3, 1, 4, 5].map(Value::from).to_vec());
        assert_eq!(open, Some(6));
        apply(&mut list, Op::Paste(1, vec![7.into(), 8.into()]), &mut open);
        assert_eq!(&list[..4], &[0, 7, 8, 2].map(Value::from));
        apply(&mut list, Op::Remove(vec![1, 2, 99]), &mut open);
        assert_eq!((list.len(), open), (8, Some(6)));
        // Switched off and on: the rows hold what they held, wrapped.
        let mut acts = vec![serde_json::json!({"Wait": {"seconds": 1.0}}), serde_json::json!({"Emit": {"name": "x"}})];
        let was = acts.clone();
        apply(&mut acts, Op::Toggle(vec![0, 1]), &mut None);
        assert_eq!(acts[0], serde_json::json!({"Off": {"action": {"Wait": {"seconds": 1.0}}}}));
        assert!(events::switched_off(&acts[1]).is_some());
        apply(&mut acts, Op::Toggle(vec![0, 1]), &mut None);
        assert_eq!(acts, was);
    }

    #[test]
    fn rows_move_between_lists_of_one_root_and_never_into_themselves() {
        // Two events: the first's second action is an If with a branch.
        let mut root = serde_json::json!([
            {"on": "Interact", "conditions": [], "actions": [{"Emit": {"name": "a"}}, {"If": {"conditions": [], "then": [{"Emit": {"name": "b"}}], "otherwise": []}}, {"Emit": {"name": "c"}}], "once": false},
            {"on": "Defeat", "conditions": [], "actions": [], "once": false}
        ]);
        let a = root.pointer("/0/actions/0").unwrap().clone();
        let c = root.pointer("/0/actions/2").unwrap().clone();
        // `a` and `c` into the second event's actions.
        let m = CrossMove { from: "/0/actions".into(), rows: vec![0, 2], values: vec![a.clone(), c.clone()], to: "/1/actions".into(), at: 0 };
        assert!(move_across(&mut root, &m));
        assert_eq!(root[1]["actions"], serde_json::json!([a.clone(), c.clone()]));
        assert_eq!(root[0]["actions"].as_array().unwrap().len(), 1);
        // Into the If's branch, which moved up by the one taken out before it.
        let m = CrossMove { from: "/1/actions".into(), rows: vec![1], values: vec![c.clone()], to: "/0/actions/0/If/then".into(), at: 1 };
        assert!(move_across(&mut root, &m));
        assert_eq!(root[0]["actions"][0]["If"]["then"][1], c);
        // Out of a branch into its own list, after a row taken out before the branch's If.
        let m = CrossMove { from: "/0/actions".into(), rows: vec![0], values: vec![root[0]["actions"][0].clone()], to: "/0/actions/0/If/then".into(), at: 0 };
        assert!(!move_across(&mut root.clone(), &m), "an If never goes into its own branch");
        assert_eq!(shifted("/0/actions/3/If/then", "/0/actions", &[0, 1]), "/0/actions/1/If/then");
        assert_eq!(shifted("/1/actions", "/0/actions", &[0]), "/1/actions");
        // Not as they were when the drag began (changed meanwhile): nothing moves.
        let stale = CrossMove { from: "/1/actions".into(), rows: vec![0], values: vec![serde_json::json!({"Emit": {"name": "zzz"}})], to: "/0/actions".into(), at: 0 };
        let before = root.clone();
        assert!(!move_across(&mut root, &stale));
        assert_eq!(root, before);
    }

    #[test]
    fn rows_are_chosen_together_copied_switched_off_and_dragged_into_another_event() {
        let mut h = sheet();
        let acts = serde_json::json!([{"Emit": {"name": "one"}}, {"Emit": {"name": "two"}}, {"Wait": {"seconds": 1.0}}]);
        h.state_mut().elder = vec![
            serde_json::json!({"on": "Interact", "conditions": [], "actions": acts, "once": false}),
            serde_json::json!({"on": "Defeat", "conditions": [], "actions": [], "once": false}),
        ];
        h.run();
        // Both events open (two of them: closed at first).
        for k in [1, 2] {
            h.query_all_by_label_contains(&format!("Open event {k}:")).next().unwrap().click();
            h.run();
        }
        let line = |h: &Harness<'static, State>, k: usize| events::action_summary(&h.state().elder[0]["actions"][k], &none);
        // Ctrl+click on two rows chooses them (no row opens); the menu acts on both.
        let (one, two) = (line(&h, 0), line(&h, 1));
        h.get_by_role_and_label(egui::accesskit::Role::Button, one.as_str()).click_modifiers(egui::Modifiers::COMMAND);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, two.as_str()).click_modifiers(egui::Modifiers::COMMAND);
        h.run();
        assert!(h.query_all_by_label("Kind").next().is_none(), "choosing opens no row");
        h.get_by_role_and_label(egui::accesskit::Role::Button, two.as_str()).click_secondary();
        h.run();
        h.get_by_label("Copy 2 actions").click();
        h.run();
        // Pasted at the end of the other event's list: both, in order, one step's words.
        h.query_all_by_label("Paste").last().unwrap().click();
        h.run();
        assert_eq!(h.state().elder[1]["actions"], serde_json::json!([{"Emit": {"name": "one"}}, {"Emit": {"name": "two"}}]));
        assert_eq!(h.state().said.last().unwrap(), "2 actions pasted to When it is defeated");
        // Switched off: kept, marked, skipped by the game; on again.
        let wait = line(&h, 2);
        h.get_by_role_and_label(egui::accesskit::Role::Button, wait.as_str()).click_secondary();
        h.run();
        h.get_by_label("Switch off").click();
        h.run();
        assert!(events::switched_off(&h.state().elder[0]["actions"][2]).is_some());
        assert_eq!(h.state().said.last().unwrap(), &format!("an action switched off ({})", label_of("Wait")));
        let off = line(&h, 2);
        assert!(off.starts_with("(off) "), "{off}");
        h.get_by_role_and_label(egui::accesskit::Role::Button, off.as_str()).click_secondary();
        h.run();
        h.get_by_label("Switch on").click();
        h.run();
        assert_eq!(h.state().elder[0]["actions"][2], serde_json::json!({"Wait": {"seconds": 1.0}}));
        // Shift+click chooses a range; dragged by one of them onto the other event's first
        // row, both go there (taken out of the first event) as one change.
        h.query_all_by_role_and_label(egui::accesskit::Role::Button, one.as_str()).next().unwrap().click_modifiers(egui::Modifiers::COMMAND);
        h.run();
        let wait = line(&h, 2);
        h.get_by_role_and_label(egui::accesskit::Role::Button, wait.as_str()).click_modifiers(egui::Modifiers::SHIFT);
        h.run();
        let changes = h.state().said.len();
        let from = h.get_by_role_and_label(egui::accesskit::Role::Button, wait.as_str()).rect().center();
        let to = h.query_all_by_role_and_label(egui::accesskit::Role::Button, one.as_str()).nth(1).unwrap().rect().center();
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        for k in 1..=5 {
            h.hover_at(from + (to - from) * (k as f32 / 5.0));
            h.run();
        }
        h.drop_at(to);
        h.run();
        assert_eq!(h.state().elder[0]["actions"], serde_json::json!([]));
        assert_eq!(h.state().elder[1]["actions"].as_array().unwrap().len(), 5);
        assert_eq!(h.state().elder[1]["actions"][0], serde_json::json!({"Emit": {"name": "one"}}));
        assert_eq!(h.state().elder[1]["actions"][2], serde_json::json!({"Wait": {"seconds": 1.0}}));
        assert_eq!(&h.state().said[changes..], ["3 actions moved to another list"]);
    }

    #[test]
    fn a_questions_answers_stand_side_by_side_and_the_line_is_shown_in_the_games_box() {
        let mut h = sheet();
        h.state_mut().elder = vec![serde_json::json!({"on": "Interact", "conditions": [], "actions": [
            {"Choice": {"speaker": "Elder", "text": "Will you help?", "options": ["Yes", "No"], "var": "help"}}
        ], "once": false})];
        h.run();
        let (a1, a2) = (h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Answer 1").rect(), h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Answer 2").rect());
        assert!((a1.center().y - a2.center().y).abs() < 2.0 && a2.left() > a1.right(), "side by side: {a1:?} {a2:?}");
        // Narrow (an Inspector beside a map): one under the other.
        h.set_size(egui::vec2(380.0, 1400.0));
        h.run();
        let (a1, a2) = (h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Answer 1").rect(), h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Answer 2").rect());
        assert!(a2.top() > a1.bottom(), "one under the other: {a1:?} {a2:?}");
        // Writing the question asks for it in the game's dialog box, with its answers.
        assert!(crate::dialogpreview::take(&h.ctx).is_none());
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "The question").focus();
        h.run();
        h.run();
        assert!(h.query_all_by_label("The line in the game's dialog box").next().is_some());
        let asked = crate::dialogpreview::take(&h.ctx).expect("the line is asked for");
        assert_eq!((asked.speaker.as_str(), asked.text.as_str(), asked.options.clone()), ("Elder", "Will you help?", Some(vec!["Yes".to_string(), "No".to_string()])));
    }
}
