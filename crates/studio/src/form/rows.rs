//! The rows of a form: a field under its label, a value on its row or as a group that folds, lists and maps with their entries, the
//! fields of an enum's kind, and where the editors of their own plug in (`hand_made` by field, `body` by type).

use eframe::egui;
use editor_core::schema::{self, Field, Node, Shape, Variant};
use egui::collapsing_header::CollapsingState;
use serde_json::Value;

use super::inline::{inline, is_inline};
use super::labels::{field_label, group, label_cell, name};
use super::plain::value_ui;
use super::problems::{at_key, has_problem_at, pointer_here, problems_at, say_problems};
use super::summary::summary;
use super::variants::{switched, variant_combo, variant_list};
use super::{Cx, MAX_LIST};

thread_local! {
    /// The labels of the lists being drawn, the innermost last: their entries' and buttons'
    /// names say which list they belong to ("Open entry 1 of Items", "Add to Items").
    static LISTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The list being drawn (its label), "" outside one.
pub(super) fn list_name() -> String {
    LISTS.with(|l| l.borrow().last().cloned().unwrap_or_default())
}

/// Draws `f` as the inside of the list labelled `label`.
fn in_list<R>(label: &str, f: impl FnOnce() -> R) -> R {
    LISTS.with(|l| l.borrow_mut().push(label.to_string()));
    let r = f();
    LISTS.with(|l| l.borrow_mut().pop());
    r
}

/// The name of the list's *+ Add*: "Add to Items".
fn add_name() -> String {
    match list_name() {
        of if of.is_empty() => "Add an entry".to_string(),
        of => format!("Add to {of}"),
    }
}

/// What an entry added to a list starts with where the plainest value of its kind does nothing:
/// type, field, value (a loot line at 0 % never drops).
const NEW_ENTRIES: &[(&str, &str, f64)] = &[("LootEntry", "chance", 100.0)];

/// A new entry of a list: the plainest value of its kind (past [`NEW_ENTRIES`]).
fn new_entry(inner: Node) -> Value {
    let mut new = inner.blank();
    if new.is_null() {
        new = blank_past_default(inner);
    }
    for (ty, key, value) in NEW_ENTRIES.iter().filter(|(ty, ..)| *ty == inner.type_name()) {
        if let Some(map) = new.as_object_mut() {
            map.insert(key.to_string(), Value::from(*value));
        } else {
            rustpg_engine::say!(Form, "a new {ty} isn't a group of fields");
        }
    }
    new
}

/// The list being drawn (by its pointer) just got entry `k`: the next frame shows it open.
fn just_added(ctx: &egui::Context, k: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("form: added", pointer_here())), k));
}

/// The entry the list being drawn just got, once.
fn take_added(ctx: &egui::Context) -> Option<usize> {
    ctx.data_mut(|d| d.remove_temp::<usize>(egui::Id::unique(("form: added", pointer_here()))))
}

/// Where a value is and what it is called: its site in the schema (`ItemDef.max_stack`), its
/// label and its help.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub site: &'a str,
    pub label: &'a str,
    pub help: &'a str,
    /// A field that holds something else than its default: its label's menu (right-click)
    /// puts it back.
    pub reset: bool,
}

/// A value under its label: on a row when it fits there, else as a group that folds. True when
/// it changed.
pub fn node_ui(ui: &mut egui::Ui, cx: &mut Cx, node: Node, row: Row, v: &mut Value, depth: usize) -> bool {
    let Row { site, label, help, .. } = row;
    let shape = node.shape();
    if is_inline(&shape) {
        return ui
            .horizontal(|ui| {
                let (by, reset) = field_label(ui, row);
                if reset {
                    *v = node.blank();
                    return true;
                }
                inline(ui, cx, node, site, v, by)
            })
            .inner;
    }
    if depth > 24 {
        ui.weak(format!("{label}: nested too deep to show"));
        return false;
    }
    match shape {
        // Nothing or a group: *Add* when there is none, *Remove* in its header.
        Shape::Optional(inner) => {
            if v.is_null() {
                ui.horizontal(|ui| {
                    label_cell(ui, label, help);
                    ui.weak("none");
                    let add = ui.small_button("+ Add");
                    name(&add, format!("Add {label}"));
                    if add.clicked() {
                        *v = inner.blank();
                        if v.is_null() {
                            *v = blank_past_default(inner);
                        }
                        true
                    } else {
                        false
                    }
                })
                .inner
            } else {
                let about = summary(v);
                let (mut changed, remove) = group(ui, (label, "opt"), [label, help, &about], depth <= 1, |ui| ui.small_button("Remove").clicked(), |ui| body(ui, cx, inner, site, v, depth + 1));
                if remove {
                    *v = Value::Null;
                    changed = true;
                }
                changed
            }
        }
        // One of several kinds, some with fields: the kind on the row, its fields under it.
        Shape::Choice(variants) => {
            let now = schema::variant_of(&variants, v);
            let pick = ui
                .horizontal(|ui| {
                    let (by, reset) = field_label(ui, row);
                    (variant_combo(ui, &variants, now, by), reset)
                })
                .inner;
            let (pick, reset) = pick;
            if reset {
                *v = node.blank();
                return true;
            }
            let mut changed = false;
            if let Some(k) = pick {
                *v = switched(v, &variants[k]);
                changed = true;
            }
            if let Some(n) = schema::variant_of(&variants, v).and_then(|k| variants[k].data) {
                ui.indent("variant", |ui| changed |= variant_data(ui, cx, n, v, depth + 1));
            }
            changed
        }
        Shape::List(_) | Shape::Map(_) | Shape::Fixed(_) => {
            let n = v.as_array().map(Vec::len).or_else(|| v.as_object().map(serde_json::Map::len)).unwrap_or(0);
            let about = if n == 0 { "none".to_string() } else { format!("{n}") };
            // (Events are open, also while there are none: what happens is what one comes for.)
            let events = matches!(&shape, Shape::List(inner) if inner.type_name() == "Trigger");
            let open = depth <= 1 && (events || (n > 0 && n <= 6));
            // An empty list folded: its *+ Add* on its row, as a missing group's is ("Shop none
            // + Add"), so its first entry isn't behind a fold (not for a list of kinds to pick).
            let plain = match &shape {
                Shape::List(inner) => !matches!(inner.shape(), Shape::Choice(variants) if variants.iter().any(|v| v.data.is_some())) && !events,
                _ => false,
            };
            let id = ui.make_persistent_id((label, "list"));
            let folded = !CollapsingState::load_with_default_open(ui.ctx(), id, open).is_open();
            let (changed, add) = group(
                ui,
                (label, "list"),
                [label, help, &about],
                open,
                |ui| {
                    if !(plain && n == 0 && folded) {
                        return false;
                    }
                    let add = ui.small_button("+ Add");
                    name(&add, format!("Add to {label}"));
                    add.clicked()
                },
                |ui| in_list(label, || body(ui, cx, node, site, v, depth + 1)),
            );
            if add {
                if let (Shape::List(inner), Some(list)) = (&shape, v.as_array_mut()) {
                    list.push(new_entry(*inner));
                    cx.said.list = Some("added");
                    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open);
                    state.set_open(true);
                    state.store(ui.ctx());
                    just_added(ui.ctx(), 0);
                    return true;
                }
            }
            changed
        }
        _ => {
            let about = summary(v);
            group(ui, (label, "group"), [label, help, &about], depth <= 1, |_| (), |ui| body(ui, cx, node, site, v, depth + 1)).0
        }
    }
}

/// A value to start with where the default is "nothing".
fn blank_past_default(node: Node) -> Value {
    match node.shape() {
        Shape::Struct(fields) => Value::Object(fields.iter().map(|f| (f.key.to_string(), f.blank())).collect()),
        Shape::Choice(variants) => variants.first().map_or(Value::Null, Variant::blank),
        Shape::List(_) | Shape::Fixed(_) => Value::Array(Vec::new()),
        Shape::Map(_) => Value::Object(Default::default()),
        _ => Value::Null,
    }
}

/// One field of an object: shown with its default while the object leaves it out.
pub(super) fn field_ui(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, map: &mut serde_json::Map<String, Value>, depth: usize) -> bool {
    let (site, label, help) = (field.site(), field.label(), field.node.help());
    // What still holds its default is shown dimmed: what was set stands out.
    let at_default = map.get(field.key).is_none_or(|v| *v == field.blank());
    let row = Row { site: &site, label: &label, help: &help, reset: !at_default };
    // (*Find a setting*: the groups on the way to the setting asked for open, the field is marked.)
    let way = crate::findsetting::way(&site);
    let (drawn, said) = at_key(field.key, || {
        let here = pointer_here();
        let drawn = ui.push_id(field.key, |ui| {
            // (A field the project check found wrong: its label in the problem's colour.)
            match has_problem_at(&here) {
                Some(error) => ui.visuals_mut().widgets.noninteractive.fg_stroke.color = if error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color },
                None if at_default => ui.visuals_mut().widgets.noninteractive.fg_stroke.color = ui.visuals().weak_text_color(),
                None => {}
            }
            match hand_made(ui, cx, field, row, map, depth) {
                Some(changed) => changed,
                None => field_value_ui(ui, cx, field, row, map, depth),
            }
        });
        // What the check found here (or inside, where no field of its own said it).
        (drawn, problems_at(&here, false))
    });
    say_problems(ui, &said);
    if way {
        crate::findsetting::way_done();
    }
    crate::findsetting::mark(ui, &site, drawn.response.rect);
    let changed = drawn.inner;
    if changed {
        cx.said.field(&label);
    }
    changed
}

/// The fields with an editor of their own instead of the schema's form (a class's levels as a
/// table, its features saying whose each is, its subclasses with their levels as tables): `None`
/// for the others.
fn hand_made(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, row: Row, map: &mut serde_json::Map<String, Value>, depth: usize) -> Option<bool> {
    match row.site {
        "ClassDef.levels" => Some(crate::classlevels::show(ui, cx, field, row, map, depth)),
        "ClassDef.features" => Some(crate::classfeatures::show(ui, cx, field, row, map, depth)),
        "ClassDef.subclasses" => Some(crate::subclasses::show(ui, cx, field, row, map, depth)),
        _ => None,
    }
}

/// The fields a value doesn't use while a field beside them holds one of some choices: (the
/// value's type, the field, the field beside it, those choices). Left out of the form then (its
/// value stays as it is in the file).
const UNUSED_BESIDE: &[(&str, &str, &str, &[&str])] = &[
    // (An *Indoors* map's light comes from its windows and lamps, an *Always bright* one has no
    // darkness; only a map that follows the clock turns to a night colour: `render::lighting::ambient`.)
    ("MapLighting", "darkness", "mode", &["Indoors", "Bright"]),
    ("MapLighting", "night_color", "mode", &["Indoors", "Bright", "Dark"]),
];

/// Whether field `key` of a value of type `ty` is unused while `map` holds what it does ([`UNUSED_BESIDE`]).
fn unused_beside(ty: &str, key: &str, map: &serde_json::Map<String, Value>) -> bool {
    UNUSED_BESIDE.iter().any(|(t, k, beside, choices)| *t == ty && *k == key && map.get(*beside).and_then(Value::as_str).is_some_and(|now| choices.contains(&now)))
}

/// The fields of an object but those `skip` names, as a form shows them (what a hand-made
/// editor leaves to the form). True when something changed.
pub(crate) fn fields_but(ui: &mut egui::Ui, cx: &mut Cx, fields: &[Field], map: &mut serde_json::Map<String, Value>, skip: &[&str], depth: usize) -> bool {
    let mut changed = false;
    for field in fields.iter().filter(|f| !skip.contains(&f.key)) {
        changed |= field_ui(ui, cx, field, map, depth);
    }
    changed
}

/// The field's value, or its default while the object leaves it out.
fn field_value_ui(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, row: Row, map: &mut serde_json::Map<String, Value>, depth: usize) -> bool {
    match map.get_mut(field.key) {
        Some(v) => node_ui(ui, cx, field.node, row, v, depth),
        None => {
            let mut v = field.blank();
            let changed = node_ui(ui, cx, field.node, row, &mut v, depth);
            if changed {
                map.insert(field.key.to_string(), v);
            }
            changed
        }
    }
}

/// The fields of the kind an enum value `v` (of the shape `node`) is, without the kind's choice
/// (the event sheet offers the kinds itself). Returns whether they changed.
pub(crate) fn choice_fields(ui: &mut egui::Ui, cx: &mut Cx, node: Node, v: &mut Value, depth: usize) -> bool {
    let Shape::Choice(variants) = node.shape() else { return false };
    match schema::variant_of(&variants, v).and_then(|k| variants[k].data) {
        Some(n) => variant_data(ui, cx, n, v, depth),
        None => false,
    }
}

/// What an enum value's variant holds (`n`): its fields, or its one value.
fn variant_data(ui: &mut egui::Ui, cx: &mut Cx, n: Node, v: &mut Value, depth: usize) -> bool {
    let Some((variant, data)) = v.as_object_mut().and_then(|m| m.iter_mut().next()) else { return false };
    // A variant with one value (not fields): its site is the variant itself.
    let site = format!("{}.{}", n.ty, n.variant);
    at_key(&variant.clone(), || {
        if matches!(n.shape(), Shape::Struct(_)) {
            body(ui, cx, n, &site, data, depth)
        } else {
            node_ui(ui, cx, n, Row { site: &site, label: "Value", help: "", reset: false }, data, depth)
        }
    })
}

/// A texture reference: its picture beside its fields, and the texture's frames to pick one from.
fn texture_ui(ui: &mut egui::Ui, cx: &mut Cx, fields: &[Field], v: &mut Value, depth: usize) -> bool {
    let now: Option<rustpg_engine::defs::TextureRef> = serde_json::from_value(v.clone()).ok();
    let Value::Object(map) = v else { return false };
    let mut changed = false;
    ui.horizontal(|ui| {
        crate::thumbs::boxed(ui, 64.0, || cx.pictures.as_mut().zip(now.as_ref()).and_then(|(p, s)| p.texture(s)));
        ui.vertical(|ui| {
            for field in fields {
                changed |= field_ui(ui, cx, field, map, depth);
            }
            let sheet = now.as_ref().map(|s| s.texture.clone()).unwrap_or_default();
            let Some(frames) = cx.pictures.as_ref().and_then(|p| p.frames(&sheet)).filter(|f| f.count > 1) else { return };
            let pick = ui
                .menu_button("Pick the frame…", |ui| {
                    let mut pick = None;
                    egui::ScrollArea::both().max_height(380.0).max_width(560.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                        for row in 0..frames.count.div_ceil(frames.columns) {
                            ui.horizontal(|ui| {
                                for frame in (row * frames.columns..((row + 1) * frames.columns).min(frames.count)).take(64) {
                                    let (rect, r) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Frame {frame}")));
                                    if !ui.is_rect_visible(rect) {
                                        continue;
                                    }
                                    let chosen = now.as_ref().is_some_and(|s| s.frame == frame);
                                    if chosen || r.hovered() {
                                        ui.painter().rect_filled(rect, 3.0, if chosen { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.hovered.bg_fill });
                                    }
                                    if let Some(t) = cx.pictures.as_mut().and_then(|p| p.texture(&rustpg_engine::defs::TextureRef::new(&sheet, frame))) {
                                        t.paint(ui, rect.shrink(2.0));
                                    }
                                    if r.on_hover_text(format!("Frame {frame}")).clicked() {
                                        pick = Some(frame);
                                    }
                                }
                            });
                        }
                    });
                    if pick.is_some() {
                        ui.close();
                    }
                    pick
                })
                .inner
                .flatten();
            if let Some(frame) = pick {
                map.insert("frame".into(), Value::from(frame));
                changed = true;
            }
        });
    });
    changed
}

/// The inside of a group (no header of its own).
pub(crate) fn body(ui: &mut egui::Ui, cx: &mut Cx, node: Node, site: &str, v: &mut Value, depth: usize) -> bool {
    let mut changed = false;
    match node.shape() {
        Shape::Optional(inner) => changed |= body(ui, cx, inner, site, v, depth),
        Shape::Struct(fields) => {
            if !v.is_object() {
                *v = blank_past_default(node);
            }
            if node.type_name() == "TextureRef" && cx.pictures.is_some() {
                return texture_ui(ui, cx, &fields, v, depth);
            }
            // A stat block: its editor of its own (abilities in a row, attacks as cards).
            if node.type_name() == "StatBlock" {
                return crate::statblock::body(ui, cx, &fields, v, depth);
            }
            let Value::Object(map) = v else { return false };
            let unused: Vec<&str> = fields.iter().map(|f| f.key).filter(|key| unused_beside(node.type_name(), key, map)).collect();
            for field in fields.iter().filter(|f| !unused.contains(&f.key)) {
                changed |= field_ui(ui, cx, field, map, depth);
            }
            // (What the schema doesn't know: shown as it is.)
            let extra: Vec<String> = map.keys().filter(|k| !fields.iter().any(|f| f.key == k.as_str())).cloned().collect();
            for key in extra {
                if let Some(x) = map.get_mut(&key) {
                    ui.push_id(&key, |ui| changed |= value_ui(ui, &schema::plain_label(&key), x));
                }
            }
        }
        Shape::Choice(variants) => {
            let now = schema::variant_of(&variants, v);
            let pick = ui
                .horizontal(|ui| {
                    let by = label_cell(ui, "Kind", &now.map(|k| variants[k].help()).unwrap_or_default());
                    variant_combo(ui, &variants, now, by)
                })
                .inner;
            if let Some(k) = pick {
                *v = switched(v, &variants[k]);
                changed = true;
            }
            if let Some(n) = schema::variant_of(&variants, v).and_then(|k| variants[k].data) {
                changed |= variant_data(ui, cx, n, v, depth);
            }
        }
        Shape::List(inner) => {
            if !v.is_array() {
                *v = Value::Array(Vec::new());
            }
            let Value::Array(list) = v else { return false };
            if list.len() > MAX_LIST {
                ui.weak(format!("{} entries (too many to lay out here)", list.len()));
                return false;
            }
            // Triggers, conditions and actions are rows of the event sheet.
            if let Some(changed) = crate::sheet::list(ui, cx, inner, site, list, depth) {
                return changed;
            }
            let inner_shape = inner.shape();
            let rows = is_inline(&inner_shape);
            let (mut remove, mut up, mut down) = (None, None, None);
            let n = list.len();
            let added = take_added(ui.ctx());
            for (k, item) in list.iter_mut().enumerate() {
                at_key(&k.to_string(), || ui.push_id(k, |ui| {
                    let entry = match list_name() {
                        of if of.is_empty() => format!("entry {}", k + 1),
                        of => format!("entry {} of {of}", k + 1),
                    };
                    let mut buttons = |ui: &mut egui::Ui| {
                        let mut button = |text: &str, hover: &str, what: &str| {
                            let r = ui.small_button(text).on_hover_text(hover);
                            name(&r, format!("{what} {entry}"));
                            r.clicked()
                        };
                        if k > 0 && button("^", "Move up", "Move up") {
                            up = Some(k);
                        }
                        if k + 1 < n && button("v", "Move down", "Move down") {
                            down = Some(k);
                        }
                        if button("x", "Remove", "Remove") {
                            remove = Some(k);
                        }
                    };
                    if rows {
                        ui.horizontal(|ui| {
                            let by = ui.weak(format!("{}.", k + 1)).id;
                            changed |= inline(ui, cx, inner, site, item, by);
                            buttons(ui);
                        });
                    } else {
                        // (An entry just added opens: its fields are what comes next.)
                        if added == Some(k) {
                            let mut state = CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id("entry"), true);
                            state.set_open(true);
                            state.store(ui.ctx());
                        }
                        let about = summary(item);
                        changed |= group(ui, "entry", [&format!("{}.", k + 1), "", &about], false, buttons, |ui| body(ui, cx, inner, site, item, depth + 1)).0;
                    }
                }));
            }
            if let Some(k) = remove {
                list.remove(k);
                cx.said.list = Some("removed");
                changed = true;
            }
            if let Some(k) = up {
                list.swap(k, k - 1);
                cx.said.list = Some("moved");
                changed = true;
            }
            if let Some(k) = down {
                list.swap(k, k + 1);
                cx.said.list = Some("moved");
                changed = true;
            }
            // A new entry: of an enum, the variant picked from a list; else the plainest value.
            match inner_shape {
                Shape::Choice(variants) if variants.iter().any(|v| v.data.is_some()) => {
                    let add = ui.menu_button("+ Add…", |ui| egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| variant_list(ui, &variants, None, variants.len() > 12)).inner);
                    name(&add.response, add_name());
                    let pick = add.inner.flatten();
                    if let Some(k) = pick {
                        list.push(variants[k].blank());
                        just_added(ui.ctx(), list.len() - 1);
                        cx.said.list = Some("added");
                        changed = true;
                    }
                }
                _ => {
                    let add = ui.button("+ Add");
                    name(&add, add_name());
                    if add.clicked() {
                        list.push(new_entry(inner));
                        just_added(ui.ctx(), list.len() - 1);
                        cx.said.list = Some("added");
                        changed = true;
                    }
                }
            }
        }
        Shape::Fixed(nodes) => {
            if v.as_array().is_none_or(|a| a.len() != nodes.len()) {
                *v = node.blank();
            }
            for (k, (n, item)) in nodes.iter().zip(v.as_array_mut().into_iter().flatten()).enumerate() {
                at_key(&k.to_string(), || ui.push_id(k, |ui| changed |= node_ui(ui, cx, *n, Row { site: &format!("{site}.{k}"), label: &format!("{}.", k + 1), help: "", reset: false }, item, depth + 1)));
            }
        }
        Shape::Map(inner) => {
            if !v.is_object() {
                *v = Value::Object(Default::default());
            }
            let Value::Object(map) = v else { return false };
            if map.len() > MAX_LIST {
                ui.weak(format!("{} entries (too many to lay out here)", map.len()));
                return false;
            }
            let mut remove = None;
            for (key, item) in map.iter_mut() {
                ui.push_id(key.as_str(), |ui| {
                    ui.horizontal(|ui| {
                        let x = ui.small_button("x").on_hover_text("Remove");
                        name(&x, format!("Remove {key}"));
                        if x.clicked() {
                            remove = Some(key.clone());
                        }
                        ui.vertical(|ui| at_key(key, || changed |= node_ui(ui, cx, inner, Row { site, label: key, help: "", reset: false }, item, depth + 1)));
                    });
                });
            }
            if let Some(key) = remove {
                map.shift_remove(&key);
                cx.said.list = Some("removed");
                changed = true;
            }
            ui.horizontal(|ui| {
                let id = ui.scope_id().with("new key");
                let mut name: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("name").desired_width(140.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the new entry"));
                let add = ui.add_enabled(!name.trim().is_empty() && !map.contains_key(name.trim()), egui::Button::new("+ Add"));
                self::name(&add, add_name());
                if add.clicked() {
                    let mut new = inner.blank();
                    if new.is_null() {
                        new = blank_past_default(inner);
                    }
                    map.insert(name.trim().to_string(), new);
                    name.clear();
                    cx.said.list = Some("added");
                    changed = true;
                }
                ui.data_mut(|d| d.insert_temp(id, name));
            });
        }
        // What fits on a row, standing alone in a group (a list entry's only value).
        shape if is_inline(&shape) => {
            changed |= ui
                .horizontal(|ui| {
                    let by = label_cell(ui, "Value", "");
                    inline(ui, cx, node, site, v, by)
                })
                .inner
        }
        _ => changed |= value_ui(ui, "Value", v),
    }
    changed
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::form::sections_ui;
    use crate::form::tests::form;
    use rustpg_engine::refactor::RefKind;

    /// A shop's stock, from nothing: the empty list's *+ Add* is on its folded row, and the
    /// entry it adds opens with its fields; so does the next one added inside the list.
    #[test]
    fn an_empty_list_adds_from_its_row_and_a_new_entry_opens() {
        let mut h = form(RefKind::Character, "elder");
        h.state_mut().value["shop"] = serde_json::json!({"title": "", "currency": "coin", "items": [], "sell_rate": 50, "open_on_talk": true});
        h.run();
        assert!(h.query_all_by_label("Open Items").next().is_some(), "the empty list starts folded");
        h.get_by_label("Add to Items").click();
        h.run();
        h.run();
        assert_eq!(h.state().value["shop"]["items"].as_array().map(Vec::len), Some(1));
        assert!(h.query_all_by_label("Close Items").next().is_some(), "the list opened");
        assert!(h.query_all_by_label("Close entry 1 of Items").next().is_some(), "its entry opened");
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Item").next().is_some(), "its fields show");
        // The list's own *+ Add* (one of that name: the row's is gone while it is open).
        h.get_by_label("Add to Items").click();
        h.run();
        h.run();
        assert!(h.query_all_by_label("Close entry 2 of Items").next().is_some(), "the next one opens too");
        // Any empty list of plain entries does it: a loot table, whose new line drops at once
        // (at 0 % it never would).
        h.state_mut().value["loot"] = serde_json::json!([]);
        h.run();
        h.get_by_label("Add to Loot").click();
        h.run();
        assert_eq!(h.state().value["loot"][0]["chance"], 100.0);
    }

    #[test]
    fn darkness_and_night_colour_only_where_the_light_mode_uses_them() {
        // (The map's settings as its Inspector shows them; its light inside comes from windows and lamps.)
        struct Map {
            value: Value,
        }
        let mut value = schema::map_settings().blank();
        value["lighting"] = serde_json::json!({ "mode": "Outdoor", "darkness": 0.7 });
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 3000.0)).build_ui_state(
            |ui, s: &mut Map| {
                let mut cx = Cx { lists: &[], maps: &[], show_all: false, compact: true, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                sections_ui(ui, &mut cx, schema::map_settings(), &mut s.value, schema::MAP_SECTIONS);
            },
            Map { value },
        );
        h.run();
        let shown = |h: &Harness<'_, Map>, label: &str| h.query_all_by_label(label).next().is_some();
        assert!(shown(&h, "Darkness") && shown(&h, "Night colour"), "a map that follows the clock has its darkness and night colour");
        let mode = |h: &mut Harness<'_, Map>, to: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Mode").click();
            h.run();
            h.get_by_label(to).click();
            h.run_steps(3);
            assert_eq!(h.state().value["lighting"]["mode"], to);
        };
        mode(&mut h, "Indoors");
        assert!(!shown(&h, "Darkness") && !shown(&h, "Night colour"), "an Indoors map uses neither its darkness nor its night colour");
        assert_eq!(h.state().value["lighting"]["darkness"], 0.7, "kept as it is in the file");
        mode(&mut h, "Dark");
        assert!(shown(&h, "Darkness") && !shown(&h, "Night colour"), "a dark map has its darkness again, no night colour (always black)");
        mode(&mut h, "Bright");
        assert!(!shown(&h, "Darkness") && !shown(&h, "Night colour"), "an always bright map has no darkness");
        mode(&mut h, "Outdoor");
        assert!(shown(&h, "Darkness") && shown(&h, "Night colour"), "both again for a map that follows the clock");
    }
}
