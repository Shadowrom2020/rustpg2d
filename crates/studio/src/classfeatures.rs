//! A class's features (`ClassDef.features`, plugged into the form by `form::hand_made`): the one
//! list that holds every feature of the class, of its subclasses and the options of their
//! choices, each entry saying whose it is (the class at level 3, a subclass at its level, an
//! option of a choice, used by nothing) and filtered by that; a feature nothing uses can be
//! deleted. Also what the levels tables share: a new feature's id, the *New feature…* menu.

use eframe::egui;
use egui::collapsing_header::CollapsingState;
use egui::containers::{menu, PopupCloseBehavior};
use editor_core::schema::{Field, Node};
use rustpg_engine::refactor::RefKind;
use serde_json::{Map, Value};

use crate::form::{self, Cx, Row};

/// The ids in a JSON list of strings.
fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// A feature's id, name and level (as the class's list says them).
pub fn list(map: &Map<String, Value>) -> Vec<(String, String, i64)> {
    map.get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("id")?.as_str()?.to_string(), f.get("name").and_then(Value::as_str).unwrap_or("").to_string(), f.get("level").and_then(Value::as_i64).unwrap_or(0))))
        .collect()
}

/// A subclass's (level, feature ids) as its file holds them (`[[3, ["frenzy"]]]`).
pub fn sub_levels(sub: &Value) -> Vec<(u32, Vec<String>)> {
    sub.get("levels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let l = l.as_array()?;
            Some((l.first()?.as_u64()? as u32, strings(l.get(1))))
        })
        .collect()
}

/// A subclass's name in words (its id while it has none).
pub fn sub_name(sub: &Value) -> String {
    let name = sub.get("name").and_then(Value::as_str).unwrap_or("").trim();
    match name {
        "" => sub.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("New subclass").to_string(),
        n => n.to_string(),
    }
}

/// Where a feature of the class is used.
#[derive(Debug, Default, PartialEq)]
pub struct Uses {
    /// The class's levels that give it.
    pub class: Vec<u32>,
    /// (subclass's index, level) that give it.
    pub subs: Vec<(usize, u32)>,
    /// The features whose choice offers it as an option.
    pub option_of: Vec<String>,
    /// The features that need it first (`requires`).
    pub needed_by: Vec<String>,
}

impl Uses {
    pub fn unused(&self) -> bool {
        self.class.is_empty() && self.subs.is_empty() && self.option_of.is_empty() && self.needed_by.is_empty()
    }
}

/// Where feature `id` is used in the class `map`.
pub fn uses(map: &Map<String, Value>, id: &str) -> Uses {
    let mut u = Uses::default();
    for (k, level) in map.get("levels").and_then(Value::as_array).into_iter().flatten().enumerate() {
        if strings(level.get("features")).iter().any(|f| f == id) {
            u.class.push(k as u32 + 1);
        }
    }
    for (s, sub) in map.get("subclasses").and_then(Value::as_array).into_iter().flatten().enumerate() {
        for (n, ids) in sub_levels(sub) {
            if ids.iter().any(|f| f == id) {
                u.subs.push((s, n));
            }
        }
    }
    for f in map.get("features").and_then(Value::as_array).into_iter().flatten() {
        let fid = f.get("id").and_then(Value::as_str).unwrap_or("");
        if f.pointer("/choice/Options/options").is_some_and(|o| strings(Some(o)).iter().any(|x| x == id)) {
            u.option_of.push(fid.to_string());
        }
        if strings(f.get("requires")).iter().any(|x| x == id) {
            u.needed_by.push(fid.to_string());
        }
    }
    u
}

/// Whose a feature is, in words: "the class at level 2; Path of the Berserker at level 3; an
/// option of Fighting Style" ("used by nothing").
pub fn whose(map: &Map<String, Value>, id: &str) -> String {
    let u = uses(map, id);
    let features = list(map);
    let name_of = |id: &str| features.iter().find(|(i, ..)| i == id).map(|(_, n, _)| n.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());
    let subs: Vec<&Value> = map.get("subclasses").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
    let mut words = Vec::new();
    if !u.class.is_empty() {
        words.push(format!("the class at level {}", join_levels(&u.class)));
    }
    for (s, sub) in subs.iter().enumerate() {
        let at: Vec<u32> = u.subs.iter().filter(|(k, _)| *k == s).map(|(_, n)| *n).collect();
        if !at.is_empty() {
            words.push(format!("{} at level {}", sub_name(sub), join_levels(&at)));
        }
    }
    for f in &u.option_of {
        words.push(format!("an option of {}", name_of(f)));
    }
    for f in &u.needed_by {
        words.push(format!("needed by {}", name_of(f)));
    }
    if words.is_empty() {
        "used by nothing".into()
    } else {
        words.join("; ")
    }
}

fn join_levels(levels: &[u32]) -> String {
    levels.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
}

/// Whose a feature is, for the filter: the class, subclass `k` (an option of a choice belongs to
/// whoever has the choice).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Owner {
    Class,
    Sub(usize),
}

/// The owners of feature `id`.
pub fn owners(map: &Map<String, Value>, id: &str) -> Vec<Owner> {
    let mut out = Vec::new();
    owners_into(map, id, 0, &mut out);
    out
}

fn owners_into(map: &Map<String, Value>, id: &str, depth: usize, out: &mut Vec<Owner>) {
    let u = uses(map, id);
    if !u.class.is_empty() && !out.contains(&Owner::Class) {
        out.push(Owner::Class);
    }
    for (s, _) in u.subs {
        if !out.contains(&Owner::Sub(s)) {
            out.push(Owner::Sub(s));
        }
    }
    if depth < 4 {
        for f in u.option_of {
            owners_into(map, &f, depth + 1, out);
        }
    }
}

/// What the Features list shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Class,
    /// The subclass with this id.
    Sub(String),
    Options,
    Unused,
}

impl Filter {
    fn label(&self, map: &Map<String, Value>) -> String {
        match self {
            Filter::All => "All features".into(),
            Filter::Class => "The class's own".into(),
            Filter::Sub(id) => subclasses(map).into_iter().find(|(i, _)| i == id).map_or_else(|| id.clone(), |(_, n)| n),
            Filter::Options => "Options of choices".into(),
            Filter::Unused => "Used by nothing".into(),
        }
    }

    /// Whether feature `id` shows.
    pub fn shows(&self, map: &Map<String, Value>, id: &str) -> bool {
        match self {
            Filter::All => true,
            Filter::Class => owners(map, id).contains(&Owner::Class),
            Filter::Sub(sid) => subclasses(map).iter().position(|(i, _)| i == sid).is_some_and(|s| owners(map, id).contains(&Owner::Sub(s))),
            Filter::Options => !uses(map, id).option_of.is_empty(),
            Filter::Unused => uses(map, id).unused(),
        }
    }
}

/// The class's subclasses: (id, name).
fn subclasses(map: &Map<String, Value>) -> Vec<(String, String)> {
    map.get("subclasses").and_then(Value::as_array).into_iter().flatten().map(|s| (s.get("id").and_then(Value::as_str).unwrap_or("").to_string(), sub_name(s))).collect()
}

/// A name as an id: "Storm Aura" = `storm-aura`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().to_lowercase().chars() {
        // (Warden's Watch: `wardens-watch`.)
        if c == '\'' || c == '\u{2019}' {
            continue;
        }
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A new feature's id, unique among the class's features: the name's (after the subclass's id,
/// `berserker-storm-aura`, when `prefix` names one), with `-2`, `-3`… when taken.
pub fn fresh_id(map: &Map<String, Value>, prefix: Option<&str>, name: &str) -> String {
    let base = match (prefix.filter(|p| !p.is_empty()), slug(name)) {
        (Some(p), s) if s.is_empty() => format!("{p}-feature"),
        (Some(p), s) => format!("{p}-{s}"),
        (None, s) if s.is_empty() => "feature".to_string(),
        (None, s) => s,
    };
    let taken: Vec<String> = list(map).into_iter().map(|(i, ..)| i).collect();
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Adds a feature to the class's list: its id, name and level (its text to be written).
pub fn add_feature(map: &mut Map<String, Value>, id: &str, name: &str, level: u32) {
    let features = map.entry("features").or_insert_with(|| Value::Array(Vec::new()));
    if !features.is_array() {
        *features = Value::Array(Vec::new());
    }
    if let Value::Array(list) = features {
        list.push(serde_json::json!({"id": id, "name": name.trim(), "level": level, "text": ""}));
    }
}

/// The shape of one feature (the form of an entry of the Features list).
pub fn feature_node() -> Option<Node<'static>> {
    editor_core::schema::of_kind(RefKind::Class)?.at("/features/0")
}

/// *New feature…*: a menu with the new feature's name to type and *Make the feature*. The name
/// when it was clicked. `what` names the button ("New feature at level 3 of Path of the Berserker").
pub fn new_feature_menu(ui: &mut egui::Ui, what: &str) -> Option<String> {
    // (Clicks inside, into the name's field, keep it open.)
    let config = menu::MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let (button, inner) = menu::MenuButton::new("New feature…").config(config).ui(ui, |ui| {
        let id = ui.make_persistent_id("new feature name");
        let mut name: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
        ui.label("Its name:");
        let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("Storm Aura").desired_width(200.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the new feature"));
        let ok = !name.trim().is_empty();
        let make = ui.add_enabled(ok, egui::Button::new("Make the feature"));
        form::name(&make, "Make the feature");
        let enter = ok && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let made = (make.clicked() || enter).then(|| name.trim().to_string());
        if made.is_some() {
            name.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(id, name));
        made
    });
    button.clone().on_hover_text("Makes a feature in the class's Features list, its level set, and gives it here; then write what it does.");
    form::name(&button, what);
    inner.and_then(|i| i.inner)
}

/// Asks the Features list to show feature `id` open (one made in the class's levels table).
pub fn ask_open(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("class feature to open"), id.to_string()));
}

fn take_open(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::unique("class feature to open")))
}

/// The list. True when something changed.
pub fn show(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, row: Row, map: &mut Map<String, Value>, depth: usize) -> bool {
    let Some(node) = feature_node() else { return false };
    let mut changed = false;
    // What each says before the list is borrowed: (whose, used, shown).
    let filter_id = ui.make_persistent_id("class features filter");
    let mut filter: Filter = ui.data_mut(|d| d.get_temp(filter_id).unwrap_or_default());
    let open = take_open(ui.ctx());
    if open.is_some() {
        filter = Filter::All;
    }
    let ids: Vec<String> = list(map).into_iter().map(|(i, ..)| i).collect();
    let about: Vec<(String, bool, bool)> = ids.iter().map(|id| (whose(map, id), uses(map, id).unused(), filter.shows(map, id))).collect();
    let mut choices = vec![Filter::All, Filter::Class];
    choices.extend(subclasses(map).into_iter().map(|(i, _)| Filter::Sub(i)));
    choices.extend([Filter::Options, Filter::Unused]);
    let labels: Vec<String> = choices.iter().map(|c| c.label(map)).collect();
    let now = filter.label(map);
    let features = map.entry(field.key.to_string()).or_insert_with(|| Value::Array(Vec::new()));
    if !features.is_array() {
        *features = Value::Array(Vec::new());
    }
    let Value::Array(features) = features else { return false };
    let header = egui::CollapsingHeader::new(egui::RichText::new(row.label).strong()).id_salt("class features").default_open(true).show(ui, |ui| {
        ui.weak(row.help);
        ui.horizontal(|ui| {
            ui.label("Show");
            let combo = egui::ComboBox::from_id_salt("class features show").selected_text(now.as_str()).show_ui(ui, |ui| {
                for (c, label) in choices.iter().zip(&labels) {
                    let r = ui.selectable_label(*c == filter, label.as_str());
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *c == filter, format!("Show {label}")));
                    if r.clicked() {
                        filter = c.clone();
                    }
                }
            });
            combo.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Show features of"));
            let shown = about.iter().filter(|a| a.2).count();
            ui.weak(format!("{shown} of {}", about.len()));
        });
        let mut delete = None;
        for (k, item) in features.iter_mut().enumerate() {
            let Some((whose, unused, shown)) = about.get(k) else { continue };
            let id = ids.get(k).cloned().unwrap_or_default();
            if !shown && open.as_deref() != Some(id.as_str()) {
                continue;
            }
            ui.push_id(k, |ui| {
                let name = item.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or(id.as_str()).to_string();
                let text_only = item.get("text_only").and_then(Value::as_bool).unwrap_or(false);
                let mut state = CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id("feature"), false);
                let asked = open.as_deref() == Some(id.as_str());
                if asked || crate::findsetting::group_open() {
                    state.set_open(true);
                }
                let (toggle, header, body) = state
                    .show_header(ui, |ui| {
                        let r = ui.strong(name.as_str());
                        if asked {
                            r.scroll_to_me(Some(egui::Align::Center));
                        }
                        ui.weak(whose.as_str());
                        if text_only {
                            ui.weak("(text only)").on_hover_text("The game doesn't play it out: the player's windows say so with its text.");
                        }
                        let del = ui.add_enabled(*unused, egui::Button::new("Delete").small());
                        form::name(&del, format!("Delete feature {name}"));
                        let del = del.on_hover_text("Deletes the feature: nothing uses it.").on_disabled_hover_text("Used: take it out of the levels, choices and features that name it first.");
                        del.clicked()
                    })
                    .body(|ui| form::inside(&k.to_string(), || form::body(ui, cx, node, row.site, item, depth + 1)));
                form::name_toggle(&toggle, body.is_some(), &format!("feature {name}"));
                if header.inner {
                    delete = Some((k, name));
                }
                changed |= body.is_some_and(|b| b.inner);
            });
        }
        if let Some((k, name)) = delete {
            features.remove(k);
            cx.said.field(&format!("{name} deleted"));
            changed = true;
        }
        let add = ui.button("+ Add a feature");
        form::name(&add, "Add a feature");
        add.clone().on_hover_text("A feature to give at a level of the class (its levels table) or of a subclass, or to offer as an option of a choice");
        if add.clicked() {
            let taken: Vec<&str> = ids.iter().map(String::as_str).collect();
            let mut id = "new-feature".to_string();
            let mut n = 2;
            while taken.contains(&id.as_str()) {
                id = format!("new-feature-{n}");
                n += 1;
            }
            features.push(serde_json::json!({"id": id, "name": "New feature", "level": 1, "text": ""}));
            ask_open(ui.ctx(), &id);
            cx.said.field("New feature added");
            changed = true;
        }
    });
    ui.data_mut(|d| d.insert_temp(filter_id, filter));
    form::name(&header.header_response, "Features list");
    changed
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Map, Value};

    fn class() -> Map<String, Value> {
        let v = json!({
            "levels": [{"features": ["rage"]}, {"features": ["style"]}],
            "subclasses": [{"id": "berserker", "name": "Path of the Berserker", "levels": [[3, ["frenzy"]], [6, ["frenzy-more"]]]}],
            "features": [
                {"id": "rage", "name": "Rage", "level": 1},
                {"id": "style", "name": "Fighting Style", "level": 2, "choice": {"Options": {"choose": 1, "options": ["archery"]}}},
                {"id": "archery", "name": "Archery", "level": 2},
                {"id": "frenzy", "name": "Frenzy", "level": 3},
                {"id": "frenzy-more", "name": "More Frenzy", "level": 6, "requires": ["frenzy"]},
                {"id": "lost", "name": "Lost", "level": 1}
            ]
        });
        v.as_object().unwrap().clone()
    }

    #[test]
    fn each_feature_says_whose_it_is() {
        let m = class();
        assert_eq!(super::whose(&m, "rage"), "the class at level 1");
        assert_eq!(super::whose(&m, "archery"), "an option of Fighting Style");
        assert_eq!(super::whose(&m, "frenzy"), "Path of the Berserker at level 3; needed by More Frenzy");
        assert_eq!(super::whose(&m, "lost"), "used by nothing");
    }

    #[test]
    fn the_filter_follows_options_to_their_owner() {
        use super::Filter;
        let m = class();
        let shown = |f: Filter| -> Vec<String> { super::list(&m).into_iter().map(|(i, ..)| i).filter(|i| f.shows(&m, i)).collect() };
        assert_eq!(shown(Filter::Class), ["rage", "style", "archery"]);
        assert_eq!(shown(Filter::Sub("berserker".into())), ["frenzy", "frenzy-more"]);
        assert_eq!(shown(Filter::Options), ["archery"]);
        assert_eq!(shown(Filter::Unused), ["lost"]);
    }

    #[test]
    fn a_new_feature_gets_an_id_of_its_own() {
        let m = class();
        assert_eq!(super::slug(" Storm Aura! "), "storm-aura");
        assert_eq!(super::slug("Warden's Watch"), "wardens-watch");
        assert_eq!(super::fresh_id(&m, Some("berserker"), "Storm Aura"), "berserker-storm-aura");
        assert_eq!(super::fresh_id(&m, None, "Rage"), "rage-2");
        assert_eq!(super::fresh_id(&m, None, "!!"), "feature");
    }
}
