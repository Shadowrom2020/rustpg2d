//! The form of a definition, made from the field schema (`editor_core::schema`): sections, a
//! label and help for every field, the control that fits what the field holds (a choice for an
//! enum, a picker for an id, a fixed row for a size's two numbers, lists with add / remove /
//! move, groups that fold). It edits the definition's JSON form; the workspace turns that back
//! into the definition and refuses what isn't one.
//!
//! Fields a file leaves out (they hold their default) are shown with that default, so a form
//! shows everything a definition can have. Parts with an editor of their own (triggers, stat
//! blocks, buildings) come as hand-made controls plugged in here; until then they are forms too.

use eframe::egui;
use editor_core::schema::{self, Field, Node, Shape, Variant};
use egui::collapsing_header::CollapsingState;
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

/// Lists longer than this aren't laid out (a structure's cells): they stay as they are.
const MAX_LIST: usize = 200;
/// A picker shows this many matches (type to narrow them down).
const MAX_PICKS: usize = 150;
const LABEL_WIDTH: f32 = 190.0;

thread_local! {
    /// The labels of the lists being drawn, the innermost last: their entries' and buttons'
    /// names say which list they belong to ("Open entry 1 of Items", "Add to Items").
    static LISTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The name of the part of a value with a few of them being drawn ("Background red",
    /// "Hitbox 2"): the parts share their row's label, so each is named after it.
    static PART: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The JSON pointer of the value being drawn (`/weapon/damage`, `/states/2/name`): problems
    /// are marked at their field by it.
    static POINTER: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// The states of the prop whose form is drawn (a prop's own, a recipe's station's): fields
    /// that name one of them offer them as a choice.
    static PROP_STATES: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
    /// What the project check found wrong with the definition being drawn, by field, and which
    /// of them were said at a field already.
    static PROBLEMS: std::cell::RefCell<Vec<(FieldProblem, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// What the forms asked of the window besides [`Ask`] (fixes, assets of the library): taken
    /// by the window once a frame ([`take_extra`]).
    static EXTRA: std::cell::RefCell<Vec<Extra>> = const { std::cell::RefCell::new(Vec::new()) };
    /// What the asset library has, by kind (the pickers' *From the library*); `None` = not offered.
    static LIBRARY: std::cell::RefCell<Option<Lists>> = const { std::cell::RefCell::new(None) };
    /// The ids picked last in the pickers, by kind (`RefKind::name`), newest first: offered at
    /// the top of a picker under *Last used*. The window keeps them per project in the editor's
    /// settings (`layout::Keeper`).
    static RECENT: std::cell::RefCell<std::collections::BTreeMap<String, Vec<String>>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// A picker remembers this many ids per kind as used last.
pub const RECENT_PICKS: usize = 5;

/// The ids picked last, by kind (to keep them).
pub fn recent_picks() -> std::collections::BTreeMap<String, Vec<String>> {
    RECENT.with(|r| r.borrow().clone())
}

/// The ids picked last, by kind, as kept for the project opened.
pub fn set_recent_picks(picks: std::collections::BTreeMap<String, Vec<String>>) {
    RECENT.with(|r| *r.borrow_mut() = picks);
}

/// `id` of `kind` was picked: the first of the last used.
pub fn note_pick(kind: RefKind, id: &str) {
    if id.is_empty() {
        return;
    }
    RECENT.with(|r| {
        let mut r = r.borrow_mut();
        let list = r.entry(kind.name().to_string()).or_default();
        if list.first().map(String::as_str) == Some(id) {
            return;
        }
        list.retain(|x| x != id);
        list.insert(0, id.to_string());
        list.truncate(RECENT_PICKS);
    });
}

/// The last used of `kind`, newest first.
fn recent_of(kind: RefKind) -> Vec<String> {
    RECENT.with(|r| r.borrow().get(kind.name()).cloned().unwrap_or_default())
}

/// Id and name of definitions, by kind (what the asset library has).
pub type Lists = std::rc::Rc<Vec<(RefKind, Vec<(String, String)>)>>;

/// A problem of the project check at a field of the definition being drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldProblem {
    /// The field's JSON pointer in the definition (`/teaches`, `/icon/sheet`).
    pub pointer: String,
    pub error: bool,
    pub text: String,
    /// A definition it says doesn't exist: *Create it* (and *Take it from the library* when
    /// `library` has it) are offered beside the sentence, as in the Problems list.
    pub missing: Option<(RefKind, String)>,
    pub library: bool,
}

/// What a form asks of the window besides [`Ask`].
#[derive(Clone, Debug, PartialEq)]
pub enum Extra {
    /// Make the missing definition (empty), as the Problems list's *Create it*.
    Create(RefKind, String),
    /// Take the missing definition from the library, as the Problems list's fix.
    FromLibrary(RefKind, String),
    /// A picker's *From the library*: the library's asset was picked; it comes into the project
    /// with what it needs (in the same step as the field's change).
    Bring(RefKind, String),
}

/// What the forms asked since the last call.
pub fn take_extra() -> Vec<Extra> {
    EXTRA.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

fn ask_extra(x: Extra) {
    EXTRA.with(|e| {
        let mut e = e.borrow_mut();
        if !e.contains(&x) {
            e.push(x);
        }
    });
}

/// The problems of the definition whose form is drawn next (none: `Vec::new()`).
pub fn set_problems(list: Vec<FieldProblem>) {
    PROBLEMS.with(|p| *p.borrow_mut() = list.into_iter().map(|x| (x, false)).collect());
}

/// What the asset library has, by kind, for the pickers (`None`: they don't offer it).
pub fn set_library(lib: Option<Lists>) {
    LIBRARY.with(|l| *l.borrow_mut() = lib);
}

thread_local! {
    /// What [`library_of`] made the lists from: the library's place and how many it has.
    static LIBRARY_KEY: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The pickers offer what this library has (`None`: nothing); its lists are made again only when
/// it changed.
pub fn library_of(lib: Option<&rustpg_engine::project::Project>) {
    let Some(lib) = lib else {
        LIBRARY_KEY.with(|k| k.set((0, 0)));
        set_library(None);
        return;
    };
    let db = &lib.db;
    let count = db.items.len() + db.props.len() + db.characters.len() + db.models.len() + db.textures.len() + db.sounds.len() + db.spells.len() + db.materials.len();
    let key = (lib as *const _ as usize, count);
    if LIBRARY_KEY.with(|k| k.get()) == key {
        return;
    }
    LIBRARY_KEY.with(|k| k.set(key));
    set_library(Some(std::rc::Rc::new(rustpg_content::library::KINDS.iter().map(|k| (*k, editor_core::defs::list(&lib.db, *k))).collect())));
}

/// Draws `f` one step further into the value (`key` a field's name, an entry's number).
fn at_key<R>(key: &str, f: impl FnOnce() -> R) -> R {
    let len = POINTER.with(|p| {
        let mut p = p.borrow_mut();
        let len = p.len();
        p.push('/');
        p.push_str(&key.replace('~', "~0").replace('/', "~1"));
        len
    });
    let r = f();
    POINTER.with(|p| p.borrow_mut().truncate(len));
    r
}

fn pointer_here() -> String {
    POINTER.with(|p| p.borrow().clone())
}

/// The problems at `here` or inside it not said yet: marked as said.
fn problems_at(here: &str, exact: bool) -> Vec<FieldProblem> {
    PROBLEMS.with(|p| {
        let mut out = Vec::new();
        for (x, said) in p.borrow_mut().iter_mut() {
            let fits = x.pointer == here || (!exact && x.pointer.starts_with(here) && x.pointer[here.len()..].starts_with('/'));
            if !*said && fits {
                *said = true;
                out.push(x.clone());
            }
        }
        out
    })
}

/// Whether a problem is at exactly `here` (its row is marked).
fn has_problem_at(here: &str) -> Option<bool> {
    PROBLEMS.with(|p| p.borrow().iter().filter(|(x, _)| x.pointer == here).map(|(x, _)| x.error).max())
}

/// The problems' sentences under a field, with the fixes the Problems list offers.
fn say_problems(ui: &mut egui::Ui, list: &[FieldProblem]) {
    for p in list {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(label_width(ui).min(40.0));
            let color = if p.error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
            ui.colored_label(color, format!("{}: {}", if p.error { "Error" } else { "Warning" }, p.text));
            if let Some((kind, id)) = &p.missing {
                let what = crate::shell::lower(kind.label());
                if p.library {
                    let b = ui.small_button("Take it from the library").on_hover_text(format!("The library has a {what} \"{id}\": it comes with what it needs"));
                    name(&b, format!("Take {what} {id} from the library"));
                    if b.clicked() {
                        ask_extra(Extra::FromLibrary(*kind, id.clone()));
                    }
                }
                let b = ui.small_button("Create it").on_hover_text(format!("Makes an empty {what} \"{id}\" and opens it to fill in"));
                name(&b, format!("Create {what} {id}"));
                if b.clicked() {
                    ask_extra(Extra::Create(*kind, id.clone()));
                }
            }
        });
    }
}

/// A text that takes one of `options` (a prop's states, the project's kinds of tool): a choice,
/// *none* when `none` is allowed; a value that is none of them is shown in red. True when it
/// changed.
fn choose(ui: &mut egui::Ui, options: &[String], none: bool, s: &mut String, by: egui::Id) -> bool {
    let known = s.is_empty() || options.iter().any(|o| o == s);
    let text: egui::WidgetText = if s.is_empty() {
        egui::RichText::new("none").weak().into()
    } else if known {
        s.clone().into()
    } else {
        egui::RichText::new(format!("{s}  (not one of them)")).color(ui.visuals().error_fg_color).into()
    };
    let mut pick = None;
    egui::ComboBox::from_id_salt("choose").selected_text(text).width(choice_width(ui, 220.0)).height(340.0).show_ui(ui, |ui| {
        if none && ui.selectable_label(s.is_empty(), egui::RichText::new("none").weak()).clicked() {
            pick = Some(String::new());
        }
        for o in options {
            if ui.selectable_label(o == s, o.as_str()).clicked() {
                pick = Some(o.clone());
            }
        }
    })
    .response
    .labelled_by(by);
    match pick {
        Some(p) if p != *s => {
            *s = p;
            true
        }
        _ => false,
    }
}

/// [`choose`] with a label a value: (label, value).
fn choose_named(ui: &mut egui::Ui, options: &[(String, String)], s: &mut String, by: egui::Id) -> bool {
    let text = options.iter().find(|(_, v)| v == s).map_or_else(|| s.clone(), |(l, _)| l.clone());
    let mut pick = None;
    egui::ComboBox::from_id_salt("choose").selected_text(text).width(choice_width(ui, 220.0)).height(340.0).show_ui(ui, |ui| {
        for (label, value) in options {
            if ui.selectable_label(value == s, label.as_str()).clicked() {
                pick = Some(value.clone());
            }
        }
    })
    .response
    .labelled_by(by);
    match pick {
        Some(p) if p != *s => {
            *s = p;
            true
        }
        _ => false,
    }
}

/// A part's control named after its part (see `PART`), when one is being drawn.
fn name_part(r: &egui::Response, role: egui::Role) {
    if let Some(name) = PART.with(|p| p.borrow().clone()) {
        r.widget_info(|| egui::WidgetInfo::labeled(role, r.enabled(), name.as_str()));
    }
}

/// The names of the parts of a value with `n` of them: a colour's red, green, blue (and
/// alpha), else their numbers.
fn part_names(nodes: &[Node]) -> Vec<String> {
    let byte = nodes.iter().all(|n| matches!(n.shape(), Shape::Int { max: Some(255), .. }));
    match nodes.len() {
        3 | 4 if byte => ["red", "green", "blue", "alpha"].iter().take(nodes.len()).map(|s| s.to_string()).collect(),
        n => (1..=n).map(|k| k.to_string()).collect(),
    }
}

/// The list being drawn (its label), "" outside one.
fn list_name() -> String {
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

/// Gives a control its name for screen readers, tests and the script's `clickon` (its text
/// may say less: "+ Add", "x").
pub fn name(r: &egui::Response, name: impl Into<String>) {
    let name = name.into();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.enabled(), name.as_str()));
}

/// Names the triangle that folds a group: "Open Items" / "Close Items".
pub fn name_toggle(r: &egui::Response, open: bool, what: &str) {
    name(r, format!("{} {what}", if open { "Close" } else { "Open" }));
}

/// What a form asks the window for.
pub enum Ask {
    /// Open this definition (or map) in a tab.
    Open(RefKind, String),
    /// Make a new definition of this kind.
    New(RefKind),
}

/// The pictures a form can show: a texture's frame, a definition's thumbnail, a sheet's frames to pick
/// from. (A form without them, in tests, shows the fields alone.)
pub trait Pictures {
    fn texture(&mut self, tex: &rustpg_engine::defs::TextureRef) -> Option<crate::thumbs::Thumb>;
    fn of(&mut self, kind: RefKind, id: &str) -> Option<crate::thumbs::Thumb>;
    fn frames(&self, sheet: &str) -> Option<crate::thumbs::SheetFrames>;
    /// The picture of the asset library's `kind` `id` (the pickers' *From library…*).
    fn library(&mut self, _kind: RefKind, _id: &str) -> Option<crate::thumbs::Thumb> {
        None
    }
}

/// What a form needs from around it.
pub struct Cx<'a> {
    /// Id and name of every definition, by kind (the pickers' lists).
    pub lists: &'a [(RefKind, Vec<(String, String)>)],
    pub maps: &'a [String],
    /// Also the fields for advanced use.
    pub show_all: bool,
    /// A table's cells: every text on one line.
    pub compact: bool,
    pub pictures: Option<&'a mut dyn Pictures>,
    /// The names the project uses (flags, variables, script functions…), offered where one is typed.
    pub refs: Option<&'a editor_core::refs::Refs>,
    pub asks: Vec<Ask>,
    /// What the form's change was, in words: the name of its step in the history.
    pub said: Said,
}

/// A definition's form changed it to `value`: the workspace takes it (when it is a definition)
/// as a step of the history named by what changed (*Small red-roofed cottage: Ridge*).
/// Err: why it isn't one yet.
pub fn take(ws: &mut editor_core::Workspace, kind: RefKind, id: &str, value: Value, said: &Said) -> Result<(), String> {
    // (Named as it was before: typing a new name is a change of the old one.)
    let step = ws.def_step_name(kind, id, said.words());
    ws.set_def_value(kind, id, value)?;
    ws.begin(&step);
    Ok(())
}

/// What a form's change was, in words ("Ridge", "Openings, an entry added"): the innermost
/// field that changed names it, with what a list's buttons did to it. (The label alone, never
/// "Ridge changed": a label that is a phrase, *It starts on*, reads badly with a verb after it.)
#[derive(Default)]
pub struct Said {
    words: Option<String>,
    /// What a list's buttons did ("added", "removed", "moved"), for the list's field to name.
    list: Option<&'static str>,
    /// The event sheet named the change in its own words (an inner sheet's stay).
    sheet: bool,
}

impl Said {
    /// The words for the change (none while nothing changed).
    pub fn words(&self) -> Option<&str> {
        self.words.as_deref()
    }

    /// The event sheet's words for what it did: *an action added to When talked to (Say)*.
    /// They name the change over the words of a field inside a row it opened; the words of a
    /// sheet inside that row (an *If*'s actions) stay.
    pub fn sheet(&mut self, words: String) {
        if !self.sheet {
            (self.words, self.sheet, self.list) = (Some(words), true, None);
        }
    }

    /// A field labelled `label` changed (only the first, innermost one names the change).
    pub(crate) fn field(&mut self, label: &str) {
        if self.words.is_none() {
            self.words = Some(match self.list.take() {
                Some(how) => format!("{label}, an entry {how}"),
                None => label.to_string(),
            });
        }
    }
}

impl Cx<'_> {
    /// Id and name of everything of `kind` a field can name.
    fn ids(&self, kind: RefKind) -> Vec<(String, String)> {
        match kind {
            RefKind::Map => self.maps.iter().map(|m| (m.clone(), m.clone())).collect(),
            // Proficiencies have no definitions: the SRD's skills and tools.
            RefKind::Skill => {
                use rustpg_engine::srd::abilities::{SKILLS, TOOLS};
                SKILLS.iter().chain(TOOLS.iter()).map(|(id, name, _)| (id.to_string(), name.to_string())).collect()
            }
            _ => self.lists.iter().find(|(k, _)| *k == kind).map(|(_, l)| l.clone()).unwrap_or_default(),
        }
    }

    /// The names in use of a kind a text field takes.
    fn names(&self, names: schema::Names) -> Vec<String> {
        use schema::Names;
        let Some(r) = self.refs else { return Vec::new() };
        let mut list = match names {
            Names::Function => r.functions.clone(),
            Names::Flag => r.all_flags.clone(),
            Names::Variable => r.vars.clone(),
            Names::Faction => r.factions.clone(),
            Names::State => r.states.clone(),
            Names::Target => r.targets.iter().chain(&r.entity_names).cloned().collect(),
            Names::Station => r.stations.clone(),
            Names::Emotion => r.emotions.clone(),
            Names::Placed => r.entity_names.iter().chain(&r.zone_names).cloned().collect(),
            Names::Tool => r.tools.clone(),
            Names::Style => r.styles.clone(),
            Names::Build => r.builds.clone(),
        };
        let mut seen = std::collections::HashSet::new();
        list.retain(|n| !n.is_empty() && seen.insert(n.clone()));
        list
    }

    /// The builds of the figure `model` when it is a race's body: that race's bodies (its men's,
    /// then its women's). `None` for any other model.
    fn builds_of(&self, model: &str) -> Option<Vec<String>> {
        self.refs?.race_bodies.iter().find(|b| b.iter().any(|x| x == model)).cloned()
    }

    /// The kind and name of `id` among `kinds`.
    fn find(&self, kinds: &[RefKind], id: &str) -> Option<(RefKind, String)> {
        kinds.iter().find_map(|k| self.ids(*k).into_iter().find(|(i, _)| i == id).map(|(_, name)| (*k, name)))
    }

    /// The characters placed on the project's maps: (their name there, their definition), each
    /// name once.
    fn placed(&self) -> Vec<(String, String)> {
        let mut list: Vec<(String, String)> = self.refs.map(|r| r.placed_characters.clone()).unwrap_or_default();
        list.retain(|(name, _)| !name.trim().is_empty());
        list.dedup_by(|a, b| a.0 == b.0);
        list
    }
}

/// A few words on what a list entry or group is: its variant, its id, name or first text.
fn summary(v: &Value) -> String {
    let short = |s: &str| -> String {
        let line = s.lines().next().unwrap_or("");
        if line.chars().count() > 48 {
            format!("{}…", line.chars().take(48).collect::<String>())
        } else {
            line.to_string()
        }
    };
    match v {
        // A trigger: when it runs and how much it does.
        Value::Object(m) if m.contains_key("on") && m.contains_key("actions") => {
            let n = m["actions"].as_array().map_or(0, Vec::len);
            format!("When: {} · {n} action{}", summary(&m["on"]), if n == 1 { "" } else { "s" })
        }
        // A stop of a daily schedule: when and where ("07:00 at 34, 22", "13:00 in tavern").
        Value::Object(m) if m.get("hour").is_some_and(Value::is_number) && m.get("x").is_some_and(Value::is_number) && m.get("y").is_some_and(Value::is_number) => {
            let minutes = (m["hour"].as_f64().unwrap_or(0.0) * 60.0).round().max(0.0) as u32;
            let text = |k: &str| m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
            let mut s = format!("{:02}:{:02}", minutes / 60, minutes % 60);
            match (text("prop"), text("map")) {
                (Some(prop), map) => s += &format!(" at {prop}{}", map.map(|m| format!(" in {m}")).unwrap_or_default()),
                (None, Some(map)) => s += &format!(" in {map}"),
                (None, None) => s += &format!(" at {}, {}", m["x"], m["y"]),
            }
            if m.get("inside").and_then(Value::as_bool) == Some(true) {
                s += ", inside";
            }
            s
        }
        // A patrol: its waypoints and how it goes round them.
        Value::Object(m) if m.get("points").is_some_and(Value::is_array) && m.get("mode").is_some_and(Value::is_string) => {
            let n = m["points"].as_array().map_or(0, Vec::len);
            format!("{n} waypoint{} · {}", if n == 1 { "" } else { "s" }, schema::variant_label(m["mode"].as_str().unwrap_or("")))
        }
        Value::Object(m) => {
            let named = ["name", "id", "title", "label", "item", "def", "text", "spell", "sound", "function"].iter().find_map(|k| m.get(*k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()));
            match named {
                Some(s) => short(s),
                // An enum with data: its variant, and what that says of itself.
                None if m.len() == 1 && m.keys().next().is_some_and(|k| k.starts_with(char::is_uppercase)) => {
                    let (name, data) = m.iter().next().map(|(k, v)| (schema::variant_label(k), summary(v))).unwrap_or_default();
                    if data.is_empty() || data == "none" {
                        name
                    } else {
                        format!("{name}: {data}")
                    }
                }
                // Else its first text that says something ("None" is a choice of nothing, not a
                // name: a feat's prerequisite with a level and a score said "None"), or what of it
                // is set, its numbers and lists: "level 4 · abilities 2 · score 13".
                None => match m.values().filter_map(Value::as_str).find(|s| !s.is_empty() && *s != "None") {
                    Some(s) => short(s),
                    None => m
                        .iter()
                        .filter_map(|(k, x)| {
                            let k = k.replace('_', " ");
                            match x {
                                Value::Number(n) if n.as_f64().is_some_and(|f| f != 0.0) => Some(format!("{k} {n}")),
                                Value::Array(a) if !a.is_empty() => Some(format!("{k} {}", a.len())),
                                _ => None,
                            }
                        })
                        .take(3)
                        .collect::<Vec<_>>()
                        .join(" · "),
                },
            }
        }
        Value::String(s) => short(s),
        Value::Null => "none".into(),
        Value::Array(a) => editor_core::words::count_of(a.len(), "entry"),
        other => other.to_string(),
    }
}

fn root_id() -> egui::Id {
    egui::Id::unique("forms' project folder")
}

/// The folder of the project whose forms are shown: a file picked for a field is copied in
/// there. (None: forms of something that is no project's, in tests: *Browse…* isn't offered.)
pub fn set_root(ctx: &egui::Context, root: Option<std::path::PathBuf>) {
    ctx.data_mut(|d| match root {
        Some(root) => {
            d.insert_temp(root_id(), root);
        }
        None => {
            d.remove_temp::<std::path::PathBuf>(root_id());
        }
    });
}

/// A field that names a file of the project: its place typed, or *Browse…*: the file picked
/// is copied into the project's `folder` (one already in the project stays where it is).
fn file_field(ui: &mut egui::Ui, s: &mut String, by: egui::Id, folder: &str, files: &'static str, exts: &'static [&'static str]) -> bool {
    let mut changed = ui.add(egui::TextEdit::singleline(s).hint_text(format!("{folder}/…")).desired_width(text_width(ui, 230.0))).labelled_by(by).changed();
    let Some(root) = ui.data(|d| d.get_temp::<std::path::PathBuf>(root_id())) else { return changed };
    let key = crate::pick::Key::FormFile(by.value());
    let start = Some(root.join(if s.is_empty() { folder } else { s.as_str() }));
    let hover = format!("A file ({}): it is copied into the project's {folder} folder", exts.iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(", "));
    if let Some(picked) = crate::pick::browse(ui, key, "Browse…", &hover, || crate::pick::Want::File(files, exts), start) {
        match editor_core::files::import_asset(&root, &picked, folder) {
            Ok(rel) => {
                changed |= *s != rel;
                *s = rel;
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("{e:#}"));
            }
        }
    }
    changed
}

/// Forms shown from here on are in a narrow panel (a map's Inspector): shorter labels and
/// fields. Switch it off again after the form.
pub fn set_narrow(ctx: &egui::Context, narrow: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("narrow forms"), narrow));
}

fn narrow(ui: &egui::Ui) -> bool {
    is_narrow(ui.ctx())
}

/// Whether forms are drawn narrow now ([`set_narrow`]).
pub fn is_narrow(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::unique("narrow forms"))).unwrap_or(false)
}

/// A definition's tab narrower than this draws its form narrow.
pub const NARROW_BELOW: f32 = 640.0;

fn label_width(ui: &egui::Ui) -> f32 {
    if narrow(ui) {
        112.0
    } else {
        LABEL_WIDTH
    }
}

/// The width of a text field: `wide` in a form with room, less in a narrow one: never more than
/// the row has left beside a button (*Pick from 18*, *Browse…*: about 100 points with its gap), so
/// a narrow panel (the map's Inspector with a placed container's *Open state*, a world map's
/// route) doesn't scroll sideways.
fn text_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        (wide * 0.6).min(190.0).min(ui.available_width() - 110.0).max(60.0)
    } else {
        wide
    }
}

/// The width of a choice (a picker, a kind): `wide`, or in a narrow form what the row has
/// left beside a small button.
fn choice_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        (ui.available_width() - 60.0).clamp(80.0, wide)
    } else {
        wide
    }
}

/// The width of a plain text field: `wide` in a form with room; in a narrow one, what the row
/// has left (up to `wide`), so it grows with its panel.
fn fill_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        ui.available_width().min(wide).max(60.0)
    } else {
        wide
    }
}

/// The label of a row, with the field's help when the pointer rests on it. Returns the label's
/// id: the row's controls are named by it (screen readers, and the tests, find "Stack size").
fn label_cell(ui: &mut egui::Ui, label: &str, help: &str) -> egui::Id {
    let width = label_width(ui);
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        let r = ui.add(egui::Label::new(label).truncate());
        let id = r.id;
        if !help.is_empty() {
            r.on_hover_text(help);
        }
        id
    })
    .inner
}

/// A field the pointer rests on, or whose label's menu asked *About this field*: its label
/// and what it is for, with the frame it was said in.
#[derive(Clone, Default)]
struct Pointed {
    label: String,
    help: String,
    frame: u64,
    asked: bool,
}

fn pointed_id() -> egui::Id {
    egui::Id::unique("form field pointed at")
}

fn point_at(ctx: &egui::Context, row: &Row, asked: bool) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        // (Asked for by its menu: kept until the window took it, whatever the pointer does.)
        if !asked && d.get_temp::<Pointed>(pointed_id()).is_some_and(|p| p.asked) {
            return;
        }
        d.insert_temp(pointed_id(), Pointed { label: row.label.to_string(), help: row.help.to_string(), frame, asked });
    });
}

/// The field the pointer rests on now (F1 is about it): its label and what it is for.
pub fn pointed_field(ctx: &egui::Context) -> Option<(String, String)> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Pointed>(pointed_id())).filter(|p| frame.saturating_sub(p.frame) <= 1).map(|p| (p.label, p.help))
}

/// The field whose menu asked *About this field*, once.
pub fn asked_field(ctx: &egui::Context) -> Option<(String, String)> {
    ctx.data_mut(|d| {
        let p = d.get_temp::<Pointed>(pointed_id()).filter(|p| p.asked)?;
        d.remove_temp::<Pointed>(pointed_id());
        Some((p.label, p.help))
    })
}

/// The label of a field's row; true when *Back to the default* was picked from its menu.
fn field_label(ui: &mut egui::Ui, row: Row) -> (egui::Id, bool) {
    let width = label_width(ui);
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        let mut r = ui.add(egui::Label::new(row.label).truncate().sense(egui::Sense::click()));
        let id = r.id;
        if r.hovered() {
            point_at(ui.ctx(), &row, false);
        }
        if !row.help.is_empty() {
            r = r.on_hover_text(format!("{}\n\nF1: more about it", row.help));
        }
        let mut reset = false;
        r.context_menu(|ui| {
            if ui.button("About this field").on_hover_text("What it is for, and where the manual names it (F1 with the pointer on it does the same)").clicked() {
                point_at(ui.ctx(), &row, true);
                ui.close();
            }
            if ui.add_enabled(row.reset, egui::Button::new("Back to the default")).clicked() {
                reset = true;
                ui.close();
            }
        });
        (id, reset)
    })
    .inner
}

/// A group's header: folds, shows the label with its help and a few words on what is inside
/// (`[label, help, about]`), and what `extra` adds at its end. Returns (changed in the body, what `extra` returned).
fn group<R>(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, [label, help, about]: [&str; 3], open: bool, extra: impl FnOnce(&mut egui::Ui) -> R, body: impl FnOnce(&mut egui::Ui) -> bool) -> (bool, R) {
    let id = ui.make_persistent_id(salt);
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open);
    if crate::findsetting::group_open() {
        state.set_open(true);
    }
    // (A list's entry is named by its list: "entry 1 of Items".)
    let what = match label.strip_suffix('.').filter(|n| n.parse::<usize>().is_ok()) {
        Some(n) if !list_name().is_empty() => format!("entry {n} of {}", list_name()),
        Some(n) => format!("entry {n}"),
        None => label.to_string(),
    };
    let (toggle, header, body) = state
        .show_header(ui, |ui| {
            let r = ui.label(label);
            if !help.is_empty() {
                r.on_hover_text(help);
            }
            if !about.is_empty() {
                ui.weak(about);
            }
            extra(ui)
        })
        .body(body);
    name_toggle(&toggle, body.is_some(), &what);
    (body.is_some_and(|b| b.inner), header.inner)
}

/// A text as a colour and back ("#rrggbb", "#rrggbbaa").
fn color(ui: &mut egui::Ui, s: &mut String, by: egui::Id) -> bool {
    let hex = s.trim_start_matches('#');
    let part = |k: usize| u8::from_str_radix(hex.get(k * 2..k * 2 + 2).unwrap_or("ff"), 16).unwrap_or(255);
    let mut rgba = [part(0), part(1), part(2), if hex.len() >= 8 { part(3) } else { 255 }];
    let changed = ui.color_edit_button_srgba_unmultiplied(&mut rgba).labelled_by(by).changed();
    if changed {
        *s = format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2]);
        if rgba[3] != 255 {
            s.push_str(&format!("{:02x}", rgba[3]));
        }
    }
    ui.weak(s.as_str());
    changed
}

/// The picker of an id of `kinds`: what it names now (missing ones in red), a searchable list,
/// *none*, a new one, and a link to what it names.
pub(crate) fn picker(ui: &mut egui::Ui, cx: &mut Cx, kinds: &[RefKind], s: &mut String, by: egui::Id) -> bool {
    pick(ui, cx, kinds, false, false, s, by)
}

/// [`picker`]; `placed`: the field also takes a character placed on a map by its name there
/// (`schema::PLACED_NAMES`): those are offered first, and such a name isn't missing. `styles`:
/// it also takes a piece's style (`schema::STYLES_TOO`), offered first too.
fn pick(ui: &mut egui::Ui, cx: &mut Cx, kinds: &[RefKind], placed: bool, styles: bool, s: &mut String, by: egui::Id) -> bool {
    let known = cx.find(kinds, s);
    let placed = if placed { cx.placed() } else { Vec::new() };
    let styles: Vec<String> = if styles { cx.names(schema::Names::Style) } else { Vec::new() };
    // (A definition's id goes first: the engine finds a placed name or a definition, either.)
    let on_map = known.is_none().then(|| placed.iter().find(|(name, _)| name == s).map(|(_, def)| def.clone())).flatten();
    let a_style = known.is_none() && styles.iter().any(|x| x == s);
    // What the library has of these kinds that the project hasn't: picked, it comes along.
    let library: Vec<(RefKind, Vec<(String, String)>)> = LIBRARY.with(|l| {
        l.borrow().as_ref().map_or(Vec::new(), |lib| {
            kinds
                .iter()
                .filter(|k| k.is_def() && rustpg_content::library::KINDS.contains(k))
                .filter_map(|k| {
                    let have = cx.ids(*k);
                    let offered: Vec<(String, String)> = lib.iter().find(|(lk, _)| lk == k)?.1.iter().filter(|(id, _)| !have.iter().any(|(h, _)| h == id)).cloned().collect();
                    (!offered.is_empty()).then_some((*k, offered))
                })
                .collect()
        })
    });
    let text: egui::WidgetText = match (&known, s.is_empty()) {
        (_, true) => egui::RichText::new("none").weak().into(),
        (Some((_, name)), _) if name != s => format!("{name}  ({s})").into(),
        (Some(_), _) => s.clone().into(),
        (None, _) if on_map.is_some() => format!("{s}  (placed, {})", on_map.as_deref().unwrap_or_default()).into(),
        (None, _) if a_style => format!("{s}  (style)").into(),
        (None, _) => egui::RichText::new(format!("{s}  (missing)")).color(ui.visuals().error_fg_color).into(),
    };
    let mut changed = false;
    let combo = egui::ComboBox::from_id_salt("pick").selected_text(text).width(choice_width(ui, 280.0)).height(340.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        let fid = ui.scope_id().with("filter");
        let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
        let r = ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search").desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search"));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let f = filter.trim().to_lowercase();
        let mut pick = None;
        if ui.selectable_label(s.is_empty(), egui::RichText::new("none").weak()).clicked() {
            pick = Some(String::new());
        }
        // *Last used*: what was picked last of these kinds (and is still there), first, so the
        // usual few needn't be searched for. (Not while searching: the search finds them.)
        let recent: Vec<(RefKind, String, String)> = if f.is_empty() {
            kinds
                .iter()
                .flat_map(|k| {
                    let all = cx.ids(*k);
                    recent_of(*k).into_iter().filter_map(move |id| all.iter().find(|(i, _)| *i == id).map(|(i, n)| (*k, i.clone(), n.clone())))
                })
                .take(RECENT_PICKS)
                .collect()
        } else {
            Vec::new()
        };
        if !recent.is_empty() {
            ui.weak("Last used");
            for (kind, id, n) in &recent {
                let label = if n == id { id.clone() } else { format!("{n}  ({id})") };
                let row = |ui: &mut egui::Ui| {
                    let r = ui.selectable_label(id == s, &label);
                    // (Its own name: the same row comes again in the list below.)
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, id == s, format!("Last used: {label}")));
                    r.clicked()
                };
                let clicked = if crate::thumbs::has_pictures(*kind) && cx.pictures.is_some() {
                    ui.horizontal(|ui| {
                        crate::thumbs::boxed(ui, 20.0, || cx.pictures.as_mut().and_then(|p| p.of(*kind, id)));
                        row(ui)
                    })
                    .inner
                } else {
                    row(ui)
                };
                if clicked {
                    pick = Some(id.clone());
                }
            }
            ui.separator();
        }
        // *From library…*: what the asset library has of the kind that the project hasn't, at the
        // top (picked, it comes in with what it needs).
        for (kind, offered) in &library {
            let what = crate::shell::lower(&crate::shell::plural(kind.label()));
            let opened = ui.data(|d| d.get_temp::<bool>(fid.with(("lib", kind.name())))).unwrap_or(false);
            let b = ui.add(egui::Button::selectable(opened, format!("From library… ({})", offered.len()))).on_hover_text(format!("The asset library's {what} this project hasn't: the one picked comes in with what it needs"));
            name(&b, format!("From library: {what}"));
            if b.clicked() {
                ui.data_mut(|d| d.insert_temp(fid.with(("lib", kind.name())), !opened));
            }
            if opened {
                library_hits(ui, &mut cx.pictures, *kind, offered, &f, &mut pick);
                ui.separator();
            }
        }
        // Characters placed on the maps, by their name there.
        let hits: Vec<&(String, String)> = placed.iter().filter(|(name, def)| f.is_empty() || name.to_lowercase().contains(&f) || def.to_lowercase().contains(&f)).collect();
        if !hits.is_empty() {
            ui.weak("Placed on a map");
            for (name, def) in hits.iter().take(MAX_PICKS) {
                if ui.selectable_label(name == s, format!("{name}  (placed, {def})")).clicked() {
                    pick = Some(name.clone());
                }
            }
            if hits.len() > MAX_PICKS {
                ui.weak(format!("… {} more: type to find them", hits.len() - MAX_PICKS));
            }
        }
        // Piece styles: each body wears its own piece of the style.
        let style_hits: Vec<&String> = styles.iter().filter(|x| f.is_empty() || x.to_lowercase().contains(&f)).collect();
        if !style_hits.is_empty() {
            ui.weak("Piece styles");
            for x in style_hits.into_iter().take(MAX_PICKS) {
                if ui.selectable_label(x == s, format!("{x}  (style)")).clicked() {
                    pick = Some(x.clone());
                }
            }
        }
        for kind in kinds {
            let all = cx.ids(*kind);
            let hits: Vec<&(String, String)> = all.iter().filter(|(id, name)| f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f)).collect();
            if kinds.len() > 1 || !placed.is_empty() {
                ui.weak(crate::shell::plural(kind.label()));
            }
            let pictures = crate::thumbs::has_pictures(*kind) && cx.pictures.is_some();
            for (id, name) in hits.iter().take(MAX_PICKS) {
                let label = if name == id { id.clone() } else { format!("{name}  ({id})") };
                let clicked = if pictures {
                    ui.horizontal(|ui| {
                        crate::thumbs::boxed(ui, 20.0, || cx.pictures.as_mut().and_then(|p| p.of(*kind, id)));
                        ui.selectable_label(id == s, label).clicked()
                    })
                    .inner
                } else {
                    ui.selectable_label(id == s, label).clicked()
                };
                if clicked {
                    pick = Some(id.clone());
                }
            }
            if hits.len() > MAX_PICKS {
                ui.weak(format!("… {} more: type to find them", hits.len() - MAX_PICKS));
            }
        }
        ui.separator();
        for kind in kinds.iter().filter(|k| k.is_def()) {
            if ui.button(format!("+ New {}…", crate::shell::lower(kind.label()))).clicked() {
                cx.asks.push(Ask::New(*kind));
                ui.close();
            }
        }
        // (Typed: what the library has that fits, after the project's own.)
        for (kind, offered) in &library {
            if !f.is_empty() && !ui.data(|d| d.get_temp::<bool>(fid.with(("lib", kind.name())))).unwrap_or(false) {
                library_hits(ui, &mut cx.pictures, *kind, offered, &f, &mut pick);
            }
        }
        if let Some(id) = pick {
            *s = id;
            changed = true;
            filter.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(fid, filter));
    });
    let combo = combo.response.labelled_by(by);
    // (An asset dragged from the Project browser onto the field names it, if it is of its kind.)
    if let Some(id) = crate::dragref::onto(ui, &combo, kinds) {
        *s = id;
        changed = true;
    }
    // (What was picked is the first of the last used: a definition, or one the library brings.)
    if changed && !s.is_empty() {
        let kind = cx.find(kinds, s).map(|(k, _)| k).or_else(|| library.iter().find(|(_, offered)| offered.iter().any(|(id, _)| id == s)).map(|(k, _)| *k));
        if let Some(kind) = kind.filter(|k| k.is_def()) {
            note_pick(kind, s);
        }
    }
    if let Some((kind, _)) = known.filter(|(k, _)| *k != RefKind::Skill) {
        if ui.small_button("Open").on_hover_text(format!("Open this {} in a tab", crate::shell::lower(kind.label()))).clicked() {
            cx.asks.push(Ask::Open(kind, s.clone()));
        }
    } else if let Some(def) = on_map.filter(|d| cx.find(&[RefKind::Character], d).is_some()) {
        if ui.small_button("Open").on_hover_text("Open its character in a tab").clicked() {
            cx.asks.push(Ask::Open(RefKind::Character, def));
        }
    }
    changed
}

/// The library's assets of `kind` that fit what is typed, to pick (one picked is brought in),
/// with their pictures as the Library tab shows them (asked for only while on screen).
fn library_hits(ui: &mut egui::Ui, pictures: &mut Option<&mut dyn Pictures>, kind: RefKind, offered: &[(String, String)], f: &str, pick: &mut Option<String>) {
    let hits: Vec<&(String, String)> = offered.iter().filter(|(id, name)| f.is_empty() || id.to_lowercase().contains(f) || name.to_lowercase().contains(f)).collect();
    if hits.is_empty() {
        return;
    }
    ui.weak(format!("In the asset library ({})", hits.len()));
    for (id, n) in hits.iter().take(MAX_PICKS) {
        let label = if n == id || n.is_empty() { format!("{id}  (library)") } else { format!("{n}  ({id}, library)") };
        let clicked = if crate::thumbs::has_pictures(kind) && pictures.is_some() {
            ui.horizontal(|ui| {
                crate::thumbs::boxed(ui, 20.0, || pictures.as_mut().and_then(|p| p.library(kind, id)));
                ui.selectable_label(false, label).clicked()
            })
            .inner
        } else {
            ui.selectable_label(false, label).clicked()
        };
        if clicked {
            *pick = Some(id.clone());
            ask_extra(Extra::Bring(kind, id.clone()));
        }
    }
}

/// A name the project makes up (a flag, a script function): typed, or taken from the ones in
/// use, which the button beside the field lists (those that contain what is typed first).
pub(crate) fn named(ui: &mut egui::Ui, known: &[String], s: &mut String, by: egui::Id) -> bool {
    let mut changed = ui.add(egui::TextEdit::singleline(s).desired_width(text_width(ui, 230.0))).labelled_by(by).changed();
    if known.is_empty() {
        return changed;
    }
    let typed = s.trim().to_lowercase();
    // (What the project has, to pick from: not how often the field's own name is used.)
    let pick = ui
        .menu_button(format!("Pick from {}", known.len()), |ui| {
            let mut pick = None;
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                let (first, rest): (Vec<&String>, Vec<&String>) = known.iter().partition(|n| !typed.is_empty() && n.to_lowercase().contains(&typed));
                for name in first.into_iter().chain(rest).take(300) {
                    if ui.selectable_label(name == s, name.as_str()).clicked() {
                        pick = Some(name.clone());
                    }
                }
            });
            if pick.is_some() {
                ui.close();
            }
            pick
        })
        .inner
        .flatten();
    if let Some(name) = pick {
        *s = name;
        changed = true;
    }
    changed
}

/// The choice among an enum's variants. Returns the one picked now.
fn variant_combo(ui: &mut egui::Ui, variants: &[Variant], now: Option<usize>, by: egui::Id) -> Option<usize> {
    let text = now.map_or_else(|| "?".to_string(), |k| variants[k].label());
    let mut pick = None;
    let many = variants.len() > 12;
    let behavior = if many { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
    let r = egui::ComboBox::from_id_salt("variant").selected_text(text).width(choice_width(ui, 200.0)).height(340.0).close_behavior(behavior).show_ui(ui, |ui| {
        pick = variant_list(ui, variants, now, many);
        if pick.is_some() {
            ui.close();
        }
    });
    let r = r.response.labelled_by(by);
    if let Some(k) = now.filter(|k| !variants[*k].help().is_empty()) {
        r.on_hover_text(variants[k].help());
    }
    pick
}

/// The variants as a list to click, with a search field when there are many.
fn variant_list(ui: &mut egui::Ui, variants: &[Variant], now: Option<usize>, search: bool) -> Option<usize> {
    let fid = ui.scope_id().with("filter");
    let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
    if search {
        let r = ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search").desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search"));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
    }
    let f = filter.trim().to_lowercase();
    let mut pick = None;
    for (k, v) in variants.iter().enumerate() {
        let label = v.label();
        if !f.is_empty() && !label.to_lowercase().contains(&f) {
            continue;
        }
        let r = ui.selectable_label(now == Some(k), label);
        let help = v.help();
        if r.clicked() {
            pick = Some(k);
        }
        if !help.is_empty() {
            r.on_hover_text(help);
        }
    }
    if pick.is_some() {
        filter.clear();
    }
    ui.data_mut(|d| d.insert_temp(fid, filter));
    pick
}

/// The fields of an enum value with data, when it has them by name.
fn data_of(v: &Value) -> Option<&serde_json::Map<String, Value>> {
    v.as_object().filter(|m| m.len() == 1).and_then(|m| m.values().next()).and_then(Value::as_object)
}

/// `variant` with the values it starts with, keeping what the old variant had under the same
/// names (the target of an action stays when its kind changes).
fn switched(old: &Value, variant: &Variant) -> Value {
    let mut new = variant.blank();
    if let Some(had) = data_of(old).cloned() {
        if let Some(fields) = new.as_object_mut().and_then(|m| m.values_mut().next()).and_then(Value::as_object_mut) {
            for (key, v) in fields.iter_mut() {
                if let Some(o) = had.get(key).filter(|o| std::mem::discriminant(*o) == std::mem::discriminant(v)) {
                    *v = o.clone();
                }
            }
        }
    }
    new
}

/// The unit and range of the number at `site` (a part of a fixed row, `PropDef.hitbox.0`, has
/// its row's).
fn unit_of(site: &str) -> Option<(&'static str, Option<f64>, Option<f64>)> {
    let mut site = site;
    while let Some((rest, last)) = site.rsplit_once('.').filter(|(_, l)| l.parse::<usize>().is_ok()) {
        let _ = last;
        site = rest;
    }
    let key = site.rsplit('.').next().unwrap_or("");
    schema::unit(site, key)
}

/// Whether a value of this shape fits on a row beside its label.
fn is_inline(shape: &Shape) -> bool {
    match shape {
        Shape::Text | Shape::Color | Shape::Int { .. } | Shape::Float | Shape::Bool => true,
        Shape::Choice(variants) => variants.iter().all(|v| v.data.is_none()),
        Shape::Fixed(nodes) => nodes.len() <= 4 && nodes.iter().all(|n| matches!(n.shape(), Shape::Text | Shape::Int { .. } | Shape::Float | Shape::Bool)),
        Shape::Optional(inner) => is_inline(&inner.shape()),
        _ => false,
    }
}

/// The control of a value that fits on a row. True when it changed.
fn inline(ui: &mut egui::Ui, cx: &mut Cx, node: Node, site: &str, v: &mut Value, by: egui::Id) -> bool {
    match node.shape() {
        Shape::Text => {
            let kinds = schema::reference(site);
            if !v.is_string() {
                *v = Value::String(String::new());
            }
            let Value::String(s) = v else { return false };
            let key = site.rsplit('.').next().unwrap_or("");
            if let Some(bodies) = (site == "Appearance.model").then(|| cx.builds_of(s)).flatten() {
                // (A race's body: the builds its race has, not every model; another figure is
                // chosen in the character workshop's *Change…*.)
                let models = cx.ids(RefKind::Model);
                let named: Vec<(String, String)> = bodies.into_iter().map(|b| (models.iter().find(|(i, _)| *i == b).map_or_else(|| format!("{b}  (missing)"), |(_, n)| if *n == b { b.clone() } else { format!("{n}  ({b})") }), b)).collect();
                choose_named(ui, &named, s, by)
            } else if !kinds.is_empty() {
                // (A tour may point at the picker: `field:QuestDef.giver`.)
                let r = ui.scope(|ui| pick(ui, cx, kinds, schema::takes_placed_name(site), schema::STYLES_TOO.contains(&site), s, by));
                crate::tourpanel::mark(ui, &format!("field:{site}"), r.response.rect);
                r.inner
            } else if let Some(states) = PROP_STATES.with(|p| p.borrow().clone()).filter(|_| schema::names_own_state(site)) {
                // (A state of the prop the form is about: its own states, not every prop's.)
                choose(ui, &states, true, s, by)
            } else if let Some(names) = schema::names(site, key).filter(|_| schema::name_is_chosen(site)) {
                choose(ui, &cx.names(names), true, s, by)
            } else if let Some(names) = schema::names(site, key) {
                named(ui, &cx.names(names), s, by)
            } else if let Some((folder, files, exts)) = schema::file_field(site).filter(|_| !cx.compact) {
                file_field(ui, s, by, folder, files, exts)
            } else if !cx.compact && (s.contains('\n') || s.len() > 60) {
                ui.add(egui::TextEdit::multiline(s).desired_rows(2).desired_width(fill_width(ui, 460.0))).labelled_by(by).changed()
            } else {
                let r = ui.add(egui::TextEdit::singleline(s).desired_width(fill_width(ui, 280.0))).labelled_by(by);
                name_part(&r, egui::Role::TextInput);
                r.changed()
            }
        }
        Shape::Color => {
            if !v.is_string() {
                *v = Value::String("#ffffff".into());
            }
            let Value::String(s) = v else { return false };
            color(ui, s, by)
        }
        Shape::Int { min, max } => {
            let mut i = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0);
            let unit = unit_of(site);
            let (umin, umax) = unit.map_or((None, None), |(_, a, b)| (a.map(|a| a as i64), b.map(|b| b as i64)));
            let range = umin.max(min).unwrap_or(i64::MIN)..=umax.or(max).unwrap_or(i64::MAX);
            let mut drag = egui::DragValue::new(&mut i).range(range);
            if let Some((u, ..)) = unit.filter(|(u, ..)| !u.is_empty()) {
                drag = drag.suffix(format!(" {u}"));
            }
            let r = ui.add(drag).labelled_by(by);
            name_part(&r, egui::Role::SpinButton);
            let changed = r.changed();
            if changed {
                *v = Value::from(i);
            }
            // (What 0 means, where the help says it: a chest of size 0 has one slot.)
            if i == 0 {
                if let Some(means) = node.zero_means() {
                    ui.weak(format!("0 = {means}"));
                }
            }
            changed
        }
        Shape::Float => {
            let mut f = v.as_f64().unwrap_or(0.0);
            let unit = unit_of(site);
            let mut drag = egui::DragValue::new(&mut f).speed(0.05).max_decimals(3);
            if let Some((u, min, max)) = unit {
                drag = drag.range(min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY));
                if !u.is_empty() {
                    drag = drag.suffix(format!(" {u}"));
                }
            }
            let r = ui.add(drag).labelled_by(by);
            name_part(&r, egui::Role::SpinButton);
            let changed = r.changed();
            if changed {
                // (As the engine's f32 writes it: 0.4, not 0.4000000059604645.)
                *v = serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number);
            }
            changed
        }
        Shape::Bool => {
            let mut b = v.as_bool().unwrap_or(false);
            let r = ui.checkbox(&mut b, "").labelled_by(by);
            name_part(&r, egui::Role::CheckBox);
            let changed = r.changed();
            if changed {
                *v = Value::Bool(b);
            }
            changed
        }
        Shape::Choice(variants) => match variant_combo(ui, &variants, schema::variant_of(&variants, v), by) {
            Some(k) => {
                *v = variants[k].blank();
                true
            }
            None => false,
        },
        Shape::Fixed(nodes) => {
            if v.as_array().is_none_or(|a| a.len() != nodes.len()) {
                *v = node.blank();
            }
            let mut changed = false;
            // (Each part named after the row: "Background red", "Hitbox 2".)
            let key = site.rsplit('.').next().unwrap_or("");
            let label = schema::label(site, key);
            let parts = part_names(&nodes);
            for (k, (n, item)) in nodes.iter().zip(v.as_array_mut().into_iter().flatten()).enumerate() {
                PART.with(|p| *p.borrow_mut() = Some(format!("{label} {}", parts[k])));
                ui.push_id(k, |ui| changed |= inline(ui, cx, *n, &format!("{site}.{k}"), item, by));
            }
            PART.with(|p| *p.borrow_mut() = None);
            changed
        }
        Shape::Optional(inner) => {
            if v.is_null() {
                ui.weak("none");
                if ui.small_button("Set").clicked() {
                    *v = inner.blank();
                    // (A default of "nothing": the plainest value instead.)
                    if v.is_null() {
                        *v = match inner.shape() {
                            Shape::Text => Value::String(String::new()),
                            Shape::Bool => Value::Bool(false),
                            Shape::Float => Value::from(0.0),
                            _ => Value::from(0),
                        };
                    }
                    return true;
                }
                false
            } else {
                let mut changed = inline(ui, cx, inner, site, v, by);
                if ui.small_button("x").on_hover_text("Back to none").clicked() {
                    *v = Value::Null;
                    changed = true;
                }
                changed
            }
        }
        _ => false,
    }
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

/// Whether a field's value fits into a table's cell (a text, a number, a switch, a choice,
/// an id).
pub fn fits_cell(field: &Field) -> bool {
    is_inline(&field.node.shape())
}

/// How wide a table's column for the field is, in points.
pub fn cell_width(field: &Field) -> f32 {
    fn width(shape: &Shape, picker: bool) -> f32 {
        match shape {
            Shape::Text if picker => 360.0,
            Shape::Text | Shape::Color => 300.0,
            Shape::Int { .. } | Shape::Float => 76.0,
            Shape::Bool => 48.0,
            Shape::Choice(_) => 224.0,
            Shape::Fixed(nodes) => nodes.len() as f32 * 60.0 + 16.0,
            Shape::Optional(inner) => width(&inner.shape(), picker) + 34.0,
            _ => 120.0,
        }
    }
    width(&field.node.shape(), !field.reference().is_empty() || schema::names(&field.site(), field.key).is_some())
}

/// A field's control alone, as a table's cell shows it (the default while the object leaves
/// the field out). `by`: the column's header, which names the control. True when it changed.
pub fn cell(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, map: &mut serde_json::Map<String, Value>, by: egui::Id) -> bool {
    let site = field.site();
    let changed = match map.get_mut(field.key) {
        Some(v) => inline(ui, cx, field.node, &site, v, by),
        None => {
            let mut v = field.blank();
            let changed = inline(ui, cx, field.node, &site, &mut v, by);
            if changed {
                map.insert(field.key.to_string(), v);
            }
            changed
        }
    };
    if changed {
        cx.said.field(&field.label());
    }
    changed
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
fn field_ui(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, map: &mut serde_json::Map<String, Value>, depth: usize) -> bool {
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

/// Draws `f` one step further into the value: a list's entry, a field drawn by a hand-made
/// editor (problems are found at their place by it).
pub(crate) fn inside<R>(key: &str, f: impl FnOnce() -> R) -> R {
    at_key(key, f)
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

/// The form of a definition: its sections with their fields (the id is in the tab's header).
/// True when something changed.
pub fn definition_ui(ui: &mut egui::Ui, cx: &mut Cx, node: Node, value: &mut Value) -> bool {
    sections_ui(ui, cx, node, value, schema::sections(node.ty))
}

/// [`definition_ui`] with the sections given: (title, the fields' keys; `~` before a key: for
/// advanced use). A section without a title is not shown (what the form's owner shows itself).
pub fn sections_ui(ui: &mut egui::Ui, cx: &mut Cx, node: Node, value: &mut Value, sections: &[(&str, &str)]) -> bool {
    // (Its event sheet offers the events that reach it; a placed thing's Inspector tells its own,
    // which needs the definition.)
    if node.type_name() != "EntityInstance" {
        crate::sheet::set_place(ui.ctx(), editor_core::events::TriggerPlace::of_value(node.type_name(), value, None));
    }
    // The states a field of this form may name: a prop's own, a recipe's station's.
    let states = prop_states_of(node.type_name(), value, cx.refs);
    PROP_STATES.with(|p| *p.borrow_mut() = states);
    POINTER.with(|p| p.borrow_mut().clear());
    // (Each problem is said once a frame, at the innermost field drawn that holds it.)
    PROBLEMS.with(|p| p.borrow_mut().iter_mut().for_each(|x| x.1 = false));
    let changed = sections_inner(ui, cx, node, value, sections);
    PROP_STATES.with(|p| *p.borrow_mut() = None);
    crate::sheet::set_place(ui.ctx(), None);
    changed
}

/// The states of the prop a form of type `ty` is about: a prop's own (its first state, then the
/// others), a recipe's station's. `None`: no prop in question.
pub fn prop_states_of(ty: &str, value: &Value, refs: Option<&editor_core::refs::Refs>) -> Option<Vec<String>> {
    match ty {
        "PropDef" => {
            let first = value.get("default_state").and_then(Value::as_str).unwrap_or("").to_string();
            let mut states = vec![first];
            states.extend(value.get("states").and_then(Value::as_array).into_iter().flatten().filter_map(|s| s.get("name").and_then(Value::as_str)).map(str::to_string));
            states.retain(|s| !s.is_empty());
            Some(states)
        }
        "RecipeDef" => {
            let station = value.get("station").and_then(Value::as_str).filter(|s| !s.is_empty())?;
            refs?.prop_states.get(station).map(|s| s.iter().filter(|x| !x.is_empty()).cloned().collect())
        }
        _ => None,
    }
}

fn sections_inner(ui: &mut egui::Ui, cx: &mut Cx, node: Node, value: &mut Value, sections: &[(&str, &str)]) -> bool {
    let (Shape::Struct(fields), Value::Object(map)) = (node.shape(), value) else { return false };
    let mut changed = false;
    let mut placed: Vec<&str> = vec!["id"];
    for (title, list) in sections {
        let keys: Vec<(&str, bool)> = list.split_whitespace().map(|k| (k.trim_start_matches('~'), k.starts_with('~'))).collect();
        placed.extend(keys.iter().map(|(k, _)| *k));
        if title.is_empty() {
            continue;
        }
        let shown: Vec<&Field> = keys.iter().filter(|(k, advanced)| *k != "id" && (cx.show_all || !advanced)).filter_map(|(k, _)| fields.iter().find(|f| f.key == *k)).collect();
        if shown.is_empty() {
            continue;
        }
        let section = egui::CollapsingHeader::new(egui::RichText::new(*title).strong()).id_salt(("section", *title)).default_open(true).show(ui, |ui| {
            for field in shown {
                changed |= field_ui(ui, cx, field, map, 1);
                field_button(ui, field.key);
                field_note(ui, field.key, map.get(field.key));
                crate::sheet::inherited(ui, cx, field.key);
            }
        });
        // (Its own name: a section is often called as a field in it is, *Giver*.)
        name(&section.header_response, format!("Section {title}"));
    }
    // Fields without a section (a kind the tables don't know yet).
    let rest: Vec<&Field> = fields.iter().filter(|f| !placed.contains(&f.key)).collect();
    if !rest.is_empty() {
        egui::CollapsingHeader::new(egui::RichText::new(if sections.is_empty() { "Fields" } else { "More" }).strong()).default_open(true).show(ui, |ui| {
            for field in rest {
                changed |= field_ui(ui, cx, field, map, 1);
            }
        });
    }
    changed
}

/// A button the form's owner asks for under one of its fields (*Add stops on the map* under a
/// placed character's *Schedule*): what it does is the owner's, told by [`field_button_clicked`].
#[derive(Clone, Default)]
pub struct FieldButton {
    /// The field's key.
    pub key: &'static str,
    pub text: &'static str,
    /// Shown as switched on.
    pub on: bool,
    pub help: &'static str,
}

fn field_button_id() -> egui::Id {
    egui::Id::unique("form's field button")
}

fn field_button_click_id() -> egui::Id {
    egui::Id::unique("form's field button clicked")
}

/// Asks the forms drawn next for a button under a field (`None`: no more).
pub fn set_field_button(ctx: &egui::Context, button: Option<FieldButton>) {
    ctx.data_mut(|d| match button {
        Some(b) => {
            d.insert_temp(field_button_id(), b);
        }
        None => {
            d.remove_temp::<FieldButton>(field_button_id());
        }
    });
}

/// Whether the field's button was clicked since this was last asked.
pub fn field_button_clicked(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(field_button_click_id())).unwrap_or(false)
}

/// Words the form's owner puts under a field while it holds nothing (a placed character's
/// *Behavior*: what its definition does then).
#[derive(Clone, Default)]
pub struct FieldNote {
    /// The field's key.
    pub key: &'static str,
    pub text: String,
}

fn field_note_id() -> egui::Id {
    egui::Id::unique("form's field note")
}

/// Asks the forms drawn next for words under an empty field (`None`: no more).
pub fn set_field_note(ctx: &egui::Context, note: Option<FieldNote>) {
    ctx.data_mut(|d| match note {
        Some(n) => {
            d.insert_temp(field_note_id(), n);
        }
        None => {
            d.remove_temp::<FieldNote>(field_note_id());
        }
    });
}

fn field_note(ui: &mut egui::Ui, key: &str, value: Option<&Value>) {
    if value.is_some_and(|v| !v.is_null()) {
        return;
    }
    let Some(n) = ui.ctx().data(|d| d.get_temp::<FieldNote>(field_note_id())).filter(|n| n.key == key) else { return };
    ui.weak(n.text);
}

fn field_button(ui: &mut egui::Ui, key: &str) {
    let Some(b) = ui.ctx().data(|d| d.get_temp::<FieldButton>(field_button_id())).filter(|b| b.key == key) else { return };
    if ui.add(egui::Button::selectable(b.on, b.text)).on_hover_text(b.help).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(field_button_click_id(), true));
    }
}

/// A page of fields of an object (the settings' pages): the ones `list` names, in its order
/// (`~` before a name: for advanced use). True when something changed.
pub fn page_ui(ui: &mut egui::Ui, cx: &mut Cx, node: Node, value: &mut Value, list: &str) -> bool {
    let (Shape::Struct(fields), Value::Object(map)) = (node.shape(), value) else { return false };
    let mut changed = false;
    for key in list.split_whitespace() {
        let advanced = key.starts_with('~');
        if advanced && !cx.show_all {
            continue;
        }
        if let Some(field) = fields.iter().find(|f| f.key == key.trim_start_matches('~')) {
            changed |= field_ui(ui, cx, field, map, 1);
        }
    }
    changed
}

/// The control of a plain value the schema says nothing about. True when it changed.
fn plain(ui: &mut egui::Ui, v: &mut Value, by: egui::Id) -> bool {
    match v {
        Value::Bool(b) => ui.checkbox(b, "").labelled_by(by).changed(),
        Value::Number(n) => {
            if n.is_f64() {
                let mut f = n.as_f64().unwrap_or(0.0);
                let changed = ui.add(egui::DragValue::new(&mut f).speed(0.05).max_decimals(3)).labelled_by(by).changed();
                if changed {
                    *v = serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number);
                }
                changed
            } else {
                let mut i = n.as_i64().unwrap_or(0);
                let changed = ui.add(egui::DragValue::new(&mut i)).labelled_by(by).changed();
                if changed {
                    *v = Value::from(i);
                }
                changed
            }
        }
        Value::String(s) => {
            if s.contains('\n') || s.len() > 60 {
                ui.add(egui::TextEdit::multiline(s).desired_rows(2).desired_width(fill_width(ui, 460.0))).labelled_by(by).changed()
            } else {
                ui.add(egui::TextEdit::singleline(s).desired_width(fill_width(ui, 280.0))).labelled_by(by).changed()
            }
        }
        // Nothing set: what is typed is read as data (a number, "a text", true, {…}).
        Value::Null => {
            let id = ui.next_auto_id();
            let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("none").desired_width(160.0)).labelled_by(by).on_hover_text("Not set. Type a value and press Enter: a number, \"a text\", true, or data in braces.");
            let mut changed = false;
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Ok(parsed) = serde_json::from_str::<Value>(&text).or_else(|_| serde_json::from_str::<Value>(&format!("{text:?}"))) {
                    *v = parsed;
                    text.clear();
                    changed = true;
                }
            }
            ui.data_mut(|d| d.insert_temp(id, text));
            changed
        }
        _ => false,
    }
}

/// The form of a value the schema says nothing about, by what it holds. True when it changed.
pub fn value_ui(ui: &mut egui::Ui, label: &str, v: &mut Value) -> bool {
    let mut changed = false;
    match v {
        Value::Object(map) => {
            let title = format!("{label}  ({})", summary(&Value::Object(map.clone())));
            changed |= egui::CollapsingHeader::new(title)
                .id_salt(label)
                .default_open(map.len() <= 6)
                .show(ui, |ui| {
                    let mut changed = false;
                    for (key, val) in map.iter_mut() {
                        ui.push_id(key.as_str(), |ui| changed |= value_ui(ui, &schema::plain_label(key), val));
                    }
                    changed
                })
                .body_returned
                .unwrap_or(false);
        }
        Value::Array(list) => {
            let n = list.len();
            if n > MAX_LIST {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.weak(format!("{n} entries (too many to lay out here)"));
                });
                return false;
            }
            egui::CollapsingHeader::new(format!("{label}  ({n})")).id_salt(label).default_open(n > 0 && n <= 4).show(ui, |ui| {
                let mut remove = None;
                for (k, item) in list.iter_mut().enumerate() {
                    ui.push_id(k, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("x").on_hover_text("Remove").clicked() {
                                remove = Some(k);
                            }
                            ui.vertical(|ui| changed |= value_ui(ui, &format!("{}.", k + 1), item));
                        });
                    });
                }
                if let Some(k) = remove {
                    list.remove(k);
                    changed = true;
                }
                if ui.button("+ Add").clicked() {
                    list.push(list.last().cloned().unwrap_or(Value::Null));
                    changed = true;
                }
            });
        }
        _ => {
            ui.horizontal(|ui| {
                let by = label_cell(ui, label, "");
                changed |= plain(ui, v, by);
            });
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(&serde_json::json!({"item": "potion", "count": 2})), "potion");
        assert_eq!(summary(&serde_json::json!({"Dialog": {"speaker": "", "text": "Hello"}})), "Dialog: Hello");
        assert_eq!(summary(&serde_json::json!({"SetUiVisible": {"visible": true}})), "Set ui visible");
        assert_eq!(summary(&Value::Null), "none");
        // A struct with no name: what of it is set, never its "None" (a feat's prerequisite).
        assert_eq!(summary(&serde_json::json!({"level": 4, "abilities": ["Str", "Dex"], "score": 13, "feature": "None"})), "level 4 · abilities 2 · score 13");
        assert_eq!(summary(&serde_json::json!({"level": 0, "feature": "FightingStyle"})), "FightingStyle");
        assert_eq!(summary(&serde_json::json!({"level": 0, "feature": "None"})), "");
        // A schedule's stop: its hour and place, not its facing.
        assert_eq!(summary(&serde_json::json!({"hour": 7.0, "x": 34, "y": 22, "facing": "Up", "inside": false})), "07:00 at 34, 22");
        assert_eq!(summary(&serde_json::json!({"hour": 13.5, "x": 4, "y": 5, "facing": null, "inside": false, "map": "tavern"})), "13:30 in tavern");
        assert_eq!(summary(&serde_json::json!({"hour": 22.0, "x": 4, "y": 5, "inside": true, "prop": "bed"})), "22:00 at bed, inside");
        assert_eq!(summary(&serde_json::json!({"points": [[1, 2], [3, 4]], "mode": "PingPong", "pause": 1.5, "speed": 0.0})), "2 waypoints · Ping pong");
        assert_eq!(summary(&serde_json::json!({"on": {"UseItem": {"item": "potion"}}, "conditions": [], "actions": [1, 2], "once": false})), "When: Use item: potion · 2 actions");
        assert_eq!(summary(&serde_json::json!({"on": "Interact", "conditions": [], "actions": [1], "once": false})), "When: Interact · 1 action");
    }

    #[test]
    fn a_changed_kind_keeps_what_fits() {
        let Shape::Struct(fields) = schema::trigger().shape() else { panic!() };
        let Shape::List(action) = fields.iter().find(|f| f.key == "actions").unwrap().node.shape() else { panic!() };
        let Shape::Choice(variants) = action.shape() else { panic!() };
        let take = variants.iter().find(|v| v.name == "TakeItem").unwrap();
        let new = switched(&serde_json::json!({"GiveItem": {"item": "potion", "count": 3}}), take);
        assert_eq!(new, serde_json::json!({"TakeItem": {"item": "potion", "count": 3}}));
    }
}

/// The form driven as a creator would: clicks and typing through egui's AccessKit tree (no window).
#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        kind: RefKind,
        value: Value,
        show_all: bool,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
        asks: Vec<String>,
    }

    /// A form on a definition of the example project.
    fn form(kind: RefKind, id: &str) -> Harness<'static, State> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let db = rustpg_engine::project::Project::load(&dir).unwrap().db;
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&db, *k))).collect();
        let value = {
            use rustpg_engine::defs::Def;
            rustpg_engine::with_def_kind!(kind, |T| T::list(&db).iter().find(|d| d.id() == id).map(|d| serde_json::to_value(d).unwrap()), else => None).unwrap_or_else(|| panic!("the example has no {id}"))
        };
        let state = State { kind, value, show_all: false, lists, asks: Vec::new() };
        Harness::builder().with_size(egui::vec2(900.0, 4000.0)).build_ui_state(
            |ui, state: &mut State| {
                let mut cx = Cx { lists: &state.lists, maps: &[], show_all: state.show_all, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(state.kind).unwrap(), &mut state.value);
                for ask in cx.asks {
                    state.asks.push(match ask {
                        Ask::Open(k, id) => format!("open {} {id}", k.name()),
                        Ask::New(k) => format!("new {}", k.name()),
                    });
                }
            },
            state,
        )
    }

    struct Shop {
        ws: editor_core::Workspace,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
        id: String,
    }

    /// A prop's form as a definition's tab shows it, on a project of its own: what changes is
    /// taken as a step of the history once a frame.
    fn prop_form(name: &str, value: Value) -> (Harness<'static, Shop>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-form-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = editor_core::Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.new_def(RefKind::Prop, "cottage").unwrap();
        let mut v = ws.def_value(RefKind::Prop, "cottage").unwrap();
        for (k, x) in value.as_object().unwrap() {
            v[k] = x.clone();
        }
        ws.set_def_value(RefKind::Prop, "cottage", v).unwrap();
        ws.history_frame(None);
        let lists = vec![(RefKind::Prop, editor_core::defs::list(&ws.project.db, RefKind::Prop))];
        let h = Harness::builder().with_size(egui::vec2(900.0, 4000.0)).build_ui_state(
            |ui, s: &mut Shop| {
                let mut value = s.ws.def_value(RefKind::Prop, &s.id).unwrap();
                let mut cx = Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                if definition_ui(ui, &mut cx, schema::of_kind(RefKind::Prop).unwrap(), &mut value) {
                    let said = std::mem::take(&mut cx.said);
                    take(&mut s.ws, RefKind::Prop, &s.id, value, &said).unwrap();
                }
                let focus = ui.ctx().memory(|m| m.focused()).map(|id| id.value());
                s.ws.history_frame(focus);
            },
            Shop { ws, lists, id: "cottage".into() },
        );
        (h, dir)
    }

    fn steps(h: &Harness<Shop>) -> Vec<String> {
        h.state().ws.timeline.done.iter().map(|c| c.label.clone()).collect()
    }

    #[test]
    fn a_quests_giver_is_a_placed_character_or_a_definition() {
        struct Quest {
            value: Value,
            lists: Vec<(RefKind, Vec<(String, String)>)>,
            refs: editor_core::refs::Refs,
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let db = rustpg_engine::project::Project::load(&dir).unwrap().db;
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&db, *k))).collect();
        let value = serde_json::to_value(db.quests.iter().find(|q| q.id == "pest_control").unwrap()).unwrap();
        assert_eq!(value["giver"], "tilda", "the example's quest is given by Tilda, placed on the shop's map");
        // (The names on the maps, as the workspace gathers them: sorted by name.)
        let refs = editor_core::refs::Refs { placed_characters: vec![("mira".into(), "villager".into()), ("tilda".into(), "merchant_f".into())], ..Default::default() };
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 4000.0)).build_ui_state(
            |ui, s: &mut Quest| {
                let mut cx = Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(&s.refs), asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(RefKind::Quest).unwrap(), &mut s.value);
            },
            Quest { value, lists, refs },
        );
        h.run();
        // A placed name: not missing, said where it comes from, its character a click away.
        assert!(h.query_all_by_value("tilda  (missing)").next().is_none(), "the giver tilda is placed on a map");
        assert!(h.query_all_by_value("tilda  (placed, merchant_f)").next().is_some());
        // The list offers the placed characters first, then the definitions.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Giver").click();
        h.run();
        assert!(h.query_all_by_label("Placed on a map").next().is_some() && h.query_all_by_label("Characters").next().is_some());
        h.get_by_label("mira  (placed, villager)").click();
        h.run();
        assert_eq!(h.state().value["giver"], "mira");
        // A definition's id is taken as before; a name nothing has is missing.
        h.state_mut().value["giver"] = "nobody".into();
        h.run();
        assert!(h.query_all_by_value("nobody  (missing)").next().is_some());
    }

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
    fn a_change_in_a_form_is_named_in_the_history_by_its_definition_and_field() {
        let (mut h, dir) = prop_form("names", serde_json::json!({"name": "Small cottage", "states": [{"name": "shut", "texture": {"texture": "", "frame": 0}}], "building": {}}));
        h.run();
        let before = steps(&h).len();
        // Typing a new name letter by letter is one step, named once (by the old name).
        let name = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        name.click();
        h.run();
        for letter in ["!", "!", "?"] {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name").type_text(letter);
            h.run();
        }
        assert_eq!(h.state().ws.def_value(RefKind::Prop, "cottage").unwrap()["name"], "Small cottage!!?");
        assert_eq!(steps(&h)[before..], ["Small cottage: Name"]);
        // A list's buttons, found by the list's name (their text is only "+ Add", "x"): what
        // was done to which list.
        h.get_by_label("Add to States").click();
        h.run();
        assert!(h.query_all_by_label("Close entry 2 of States").next().is_some(), "an entry's triangle is named by its list, and the new one is open");
        h.get_by_label("Remove entry 1 of States").click();
        h.run();
        assert_eq!(h.state().ws.def_value(RefKind::Prop, "cottage").unwrap()["states"].as_array().map(Vec::len), Some(1));
        // A field of a group: its own label.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Ridge").click();
        h.run();
        h.get_by_label("North south").click();
        h.run();
        assert_eq!(
            steps(&h)[before + 1..],
            ["Small cottage!!?: States, an entry added", "Small cottage!!?: States, an entry removed", "Small cottage!!?: Ridge"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_form_has_sections_labels_and_hides_advanced_fields() {
        let mut h = form(RefKind::Character, "elder");
        h.run();
        for label in ["Section Basics", "Section Look", "Section Rules", "Section Gear", "Name", "Race", "Stat block"] {
            assert!(h.query_all_by_label(label).next().is_some(), "no \"{label}\"");
        }
        // (A character's form has no field for advanced use since 0.42: a prop's *Snap* is one.)
        let mut h = form(RefKind::Prop, "chest");
        h.run();
        assert!(h.query_all_by_label("Snap").next().is_none(), "advanced fields stay out of the way");
        h.state_mut().show_all = true;
        h.run();
        assert!(h.query_all_by_label("Snap").next().is_some());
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

    /// A struct's row says what of it is set, not its first text: Grappler's prerequisite has a
    /// level and a score (its feature "None" is no name).
    #[test]
    fn a_struct_row_says_what_is_set() {
        let mut h = form(RefKind::Feat, "grappler");
        h.run();
        assert!(h.query_all_by_label("level 4 · abilities 2 · score 13").next().is_some(), "the prerequisite's row says what it needs");
    }

    #[test]
    fn the_parts_of_a_value_are_named_after_their_row() {
        // (The script's `clickon` and screen readers tell them apart: a hitbox's two numbers, a
        // light's red, green and blue.)
        let mut h = form(RefKind::Prop, "street_lamp");
        h.run();
        for part in ["Hitbox 1", "Hitbox 2"] {
            assert!(h.query_all_by_role_and_label(egui::accesskit::Role::SpinButton, part).next().is_some(), "no \"{part}\"");
        }
        let count = |part: &str| h.query_all_by_label_contains(part).count();
        assert!(count(" red") >= 1 && count(" red") == count(" green") && count(" green") == count(" blue"), "a light's colour in three named parts");
    }

    #[test]
    fn a_choice_is_picked_from_its_list() {
        let mut h = form(RefKind::Item, "iron_sword");
        h.run();
        assert_eq!(h.state().value.get("use_on"), None, "left out of the file while it is the default");
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Used on").click();
        h.run();
        h.get_by_label("Ally").click();
        h.run();
        assert_eq!(h.state().value["use_on"], "Ally");
    }

    #[test]
    fn a_field_that_names_a_file_takes_one_from_a_dialog_into_the_project() {
        // A project's folder of the test's own, and a sound file outside it.
        let dir = std::env::temp_dir().join(format!("rustpg-form-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("game")).unwrap();
        let outside = dir.join("Door slam.ogg");
        std::fs::write(&outside, b"OggS not really").unwrap();
        let mut h = form(RefKind::Sound, "chime");
        h.run();
        // Without a project there is nothing to copy into: no button.
        assert!(h.query_all_by_label("Browse…").next().is_none());
        set_root(&h.ctx, Some(dir.join("game")));
        h.run();
        // The dialog's answer (as a script gives it): the file is copied in, the field names the copy.
        crate::pick::answer_next(&outside);
        h.get_by_label("Browse…").click();
        h.run_steps(3);
        assert_eq!(h.state().value["file"], "sounds/Door slam.ogg");
        assert_eq!(std::fs::read(dir.join("game/sounds/Door slam.ogg")).unwrap(), b"OggS not really");
        set_root(&h.ctx, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_fields_label_tells_the_window_what_was_asked_about() {
        let mut h = form(RefKind::Item, "potion");
        h.run();
        assert!(asked_field(&h.ctx).is_none());
        // Its menu's *About this field*: the label and what the schema says it is for, once.
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Stack size").click_secondary();
        h.run();
        h.get_by_label("About this field").click();
        h.run();
        let (label, help) = asked_field(&h.ctx).expect("the field asked about");
        assert_eq!(label, "Stack size");
        assert!(help.contains("inventory slot"), "{help}");
        assert!(asked_field(&h.ctx).is_none(), "taken once");
        // The pointer on a label: F1 is about that field (for as long as it rests there).
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Value").hover();
        h.run_steps(2);
        assert_eq!(pointed_field(&h.ctx).map(|(label, _)| label).as_deref(), Some("Value"));
    }

    #[test]
    fn a_field_goes_back_to_its_default_from_its_label() {
        let mut h = form(RefKind::Item, "iron_sword");
        h.run();
        assert_eq!(h.state().value["max_stack"], 1);
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Stack size").click_secondary();
        h.run();
        h.get_by_label("Back to the default").click();
        h.run();
        assert_eq!(h.state().value["max_stack"], 99);
    }

    /// A form of `kind` on `value` with the names in use `refs`.
    fn form_with(kind: RefKind, value: Value, refs: editor_core::refs::Refs) -> Harness<'static, (Value, editor_core::refs::Refs)> {
        let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Item, vec![("sword".into(), "Sword".into())]), (RefKind::Spell, Vec::new())];
        Harness::builder().with_size(egui::vec2(1000.0, 4000.0)).build_ui_state(
            move |ui, (value, refs): &mut (Value, editor_core::refs::Refs)| {
                let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(refs), asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(kind).unwrap(), value);
            },
            (value, refs),
        )
    }

    #[test]
    fn a_figures_model_is_one_of_its_races_builds_and_a_class_suggests_one() {
        let refs = editor_core::refs::Refs { builds: vec!["strong".into(), "heavy".into()], race_bodies: vec![vec!["hero".into(), "hero_strong".into(), "hero_heavy".into(), "heroine".into()]], ..Default::default() };
        let models: Vec<(String, String)> = [("hero", "Slim"), ("hero_strong", "Strong"), ("hero_heavy", "Heavy"), ("heroine", "Slim"), ("troll", "Troll")].iter().map(|(i, n)| (i.to_string(), n.to_string())).collect();
        let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Model, models), (RefKind::Item, Vec::new()), (RefKind::Spell, Vec::new())];
        let harness = |kind: RefKind, value: Value| {
            let (lists, refs) = (lists.clone(), refs.clone());
            Harness::builder().with_size(egui::vec2(1000.0, 4000.0)).build_ui_state(
                move |ui, value: &mut Value| {
                    let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(&refs), asks: Vec::new(), said: Default::default() };
                    definition_ui(ui, &mut cx, schema::of_kind(kind).unwrap(), value);
                },
                value,
            )
        };
        // A race's body: its race's builds only, by name.
        let mut h = harness(RefKind::Character, serde_json::json!({"id": "smith", "name": "Smith", "appearance": {"model": "hero"}}));
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Model").click();
        h.run();
        assert!(h.query_all_by_label("Heavy  (hero_heavy)").next().is_some() && h.query_all_by_label("Slim  (heroine)").next().is_some());
        assert!(h.query_all_by_label_contains("troll").next().is_none(), "another race's figure isn't offered");
        h.get_by_label("Strong  (hero_strong)").click();
        h.run();
        assert_eq!(h.state()["appearance"]["model"], "hero_strong");
        // Any other figure: every model, as before.
        h.state_mut()["appearance"]["model"] = "troll".into();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Model").click();
        h.run();
        assert!(h.query_all_by_label("Search").next().is_some(), "the searchable picker of every model");
        assert!(h.query_all_by_label("Slim  (heroine)").next().is_some() && h.query_all_by_label("Troll  (troll)").next().is_some());
        // A class's suggested build: one of the builds the races' bodies come in.
        let mut h = harness(RefKind::Class, serde_json::json!({"id": "fighter", "name": "Fighter"}));
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Suggested build").click();
        h.run();
        h.get_by_label("strong").click();
        h.run();
        assert_eq!(h.state()["build"], "strong");
    }

    #[test]
    fn numbers_show_their_unit_and_names_are_chosen_from_what_the_project_has() {
        let refs = editor_core::refs::Refs { tools: vec!["fishing rod".into(), "pickaxe".into()], styles: vec!["leather_armor".into()], ..Default::default() };
        // A prop's states: its container's state when opened is one of the prop's own.
        let prop = serde_json::json!({"id": "chest", "name": "Chest", "default_state": "shut", "states": [{"name": "open", "texture": {"texture": "", "frame": 0}}], "container": {"size": 4}, "gather": {"tool": "", "hits": 1}});
        let mut h = form_with(RefKind::Prop, prop, refs.clone());
        h.run();
        // (Units are in the field: a hitbox's two numbers in pixels.)
        assert_eq!(unit_of("PropDef.hitbox.0").map(|u| u.0), Some("px"));
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Open state").click();
        h.run();
        assert!(h.query_all_by_label("shut").next().is_some() && h.query_all_by_label("open").next().is_some());
        h.get_all_by_label("open").last().unwrap().click();
        h.run();
        assert_eq!(h.state().0["container"]["open_state"], "open");
        // Gathering asks for a kind of tool some item is: a choice.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Tool").click();
        h.run();
        h.get_by_label("pickaxe").click();
        h.run();
        assert_eq!(h.state().0["gather"]["tool"], "pickaxe");
        // An item's own kind of tool is typed (it makes the name up); what it is shown as is a style.
        let mut h = form_with(RefKind::Item, serde_json::json!({"id": "rod", "name": "Rod"}), refs);
        h.run();
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::TextInput, "Tool").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Shown as").click();
        h.run();
        h.get_by_label("leather_armor").click();
        h.run();
        assert_eq!(h.state().0["wear"], "leather_armor");
        assert_eq!(unit_of("ItemDef.weight").map(|u| u.0), Some("lb"));
    }

    #[test]
    fn a_problem_is_said_at_its_field_with_its_fix() {
        let _ = take_extra();
        set_problems(vec![FieldProblem { pointer: "/teaches".into(), error: true, text: "refers to spell \"no_such_spell\", which doesn't exist".into(), missing: Some((RefKind::Spell, "no_such_spell".into())), library: true }]);
        let mut h = form_with(RefKind::Item, serde_json::json!({"id": "sword", "name": "Sword", "teaches": "no_such_spell"}), Default::default());
        h.run();
        let found: Vec<String> = h.query_all_by_label_contains("no_such").map(|n| format!("{n:?}")).collect();
        assert!(h.query_all_by_label("Error: refers to spell \"no_such_spell\", which doesn't exist").next().is_some(), "the sentence under the field: {found:?}");
        h.get_by_label("Create spell no_such_spell").click();
        h.run();
        h.get_by_label("Take spell no_such_spell from the library").click();
        h.run();
        assert_eq!(take_extra(), [Extra::Create(RefKind::Spell, "no_such_spell".into()), Extra::FromLibrary(RefKind::Spell, "no_such_spell".into())]);
        set_problems(Vec::new());
    }

    #[test]
    fn a_picker_brings_an_asset_from_the_library() {
        let _ = take_extra();
        set_library(Some(std::rc::Rc::new(vec![(RefKind::Spell, vec![("fire-bolt".into(), "Fire Bolt".into())]), (RefKind::Item, vec![("sword".into(), "Sword".into())])])));
        let mut h = form_with(RefKind::Item, serde_json::json!({"id": "scroll", "name": "Scroll"}), Default::default());
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Teaches").click();
        h.run();
        // (What the project has already isn't offered again: only the spell.)
        h.get_by_label("From library: spells").click();
        h.run();
        h.get_by_label("Fire Bolt  (fire-bolt, library)").click_accesskit();
        h.run();
        assert_eq!(h.state().0["teaches"], "fire-bolt");
        assert_eq!(take_extra(), [Extra::Bring(RefKind::Spell, "fire-bolt".into())]);
        set_library(None);
    }

    /// Pictures that say which library assets were asked for.
    struct LibAsked(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

    impl Pictures for LibAsked {
        fn texture(&mut self, _: &rustpg_engine::defs::TextureRef) -> Option<crate::thumbs::Thumb> {
            None
        }
        fn of(&mut self, _: RefKind, _: &str) -> Option<crate::thumbs::Thumb> {
            None
        }
        fn frames(&self, _: &str) -> Option<crate::thumbs::SheetFrames> {
            None
        }
        fn library(&mut self, _: RefKind, id: &str) -> Option<crate::thumbs::Thumb> {
            self.0.borrow_mut().push(id.to_string());
            Some(crate::thumbs::Thumb { texture: egui::TextureId::Managed(0), uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(0.01, 0.01)), size: egui::vec2(8.0, 8.0) })
        }
    }

    #[test]
    fn a_pickers_library_list_shows_the_librarys_pictures_of_what_is_on_screen() {
        // Many spells in the library: the open list asks for the pictures of the rows it shows.
        let spells: Vec<(String, String)> = (0..120).map(|k| (format!("spell-{k:03}"), format!("Spell {k:03}"))).collect();
        set_library(Some(std::rc::Rc::new(vec![(RefKind::Spell, spells)])));
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Spell, Vec::new())];
        let seen = asked.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 900.0)).build_ui_state(
            move |ui, value: &mut Value| {
                let mut pics = LibAsked(seen.clone());
                let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: Some(&mut pics), refs: None, asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(RefKind::Item).unwrap(), value);
            },
            serde_json::json!({"id": "scroll", "name": "Scroll"}),
        );
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Teaches").click();
        h.run();
        assert!(asked.borrow().is_empty(), "nothing asked for before the library's list opens");
        h.get_by_label("From library: spells").click();
        h.run();
        h.run();
        let got = asked.borrow().clone();
        assert!(got.contains(&"spell-000".to_string()), "the first rows have their pictures: {got:?}");
        assert!(!got.contains(&"spell-099".to_string()), "rows scrolled out of the list aren't drawn: {got:?}");
        set_library(None);
    }

    #[test]
    fn an_id_is_picked_by_searching_and_opens_what_it_names() {
        let mut h = form(RefKind::Prop, "rug_small");
        h.run();
        // The picture's sheet is named by a picker with a link to it.
        h.get_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Texture").next().unwrap().click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text("glow");
        h.run();
        h.get_by_label("glow").click();
        h.run();
        assert_eq!(h.state().value["texture"]["texture"], "glow");
        h.get_all_by_label("Open").next().unwrap().click();
        h.run();
        assert_eq!(h.state().asks, ["open texture glow"]);
    }

    #[test]
    fn a_picker_offers_the_last_used_first() {
        use egui_kittest::kittest::NodeT;
        set_recent_picks(Default::default());
        let mut h = form(RefKind::Prop, "rug_small");
        h.run();
        let open = |h: &mut Harness<'static, State>| {
            h.get_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Texture").next().unwrap().click();
            h.run();
        };
        let pick = |h: &mut Harness<'static, State>, typed: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text(typed);
            h.run();
            h.get_by_label(typed).click();
            h.run();
        };
        // Nothing picked yet: no *Last used*.
        open(&mut h);
        assert!(h.query_by_label("Last used").is_none());
        pick(&mut h, "glow");
        open(&mut h);
        pick(&mut h, "rug_wide");
        assert_eq!(h.state().value["texture"]["texture"], "rug_wide");
        assert_eq!(recent_picks().get("texture"), Some(&vec!["rug_wide".to_string(), "glow".to_string()]));
        // Opened again: the two at the top, newest first, a click picks one.
        open(&mut h);
        assert!(h.query_by_label("Last used").is_some());
        let rows: Vec<String> = h.query_all_by_label_contains("Last used: ").filter_map(|n| n.accesskit_node().label()).collect();
        assert_eq!(rows, ["Last used: rug_wide", "Last used: glow"]);
        h.get_by_label("Last used: glow").click();
        h.run();
        assert_eq!(h.state().value["texture"]["texture"], "glow");
        assert_eq!(recent_picks().get("texture"), Some(&vec!["glow".to_string(), "rug_wide".to_string()]));
        // While searching the search finds them: no second row of the same.
        open(&mut h);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text("door");
        h.run();
        assert!(h.query_by_label("Last used").is_none());
    }

    #[test]
    fn an_empty_flag_field_offers_the_projects_flags_without_saying_it_is_in_use() {
        // (A route's *Needs › Flag*, empty, in a project with 21 flags.)
        let known: Vec<String> = (1..=21).map(|k| format!("flag_{k}")).collect();
        let mut h = Harness::builder().with_size(egui::vec2(600.0, 400.0)).build_ui_state(
            move |ui, s: &mut String| {
                let by = ui.label("Flag").id;
                ui.horizontal(|ui| named(ui, &known, s, by));
            },
            String::new(),
        );
        h.run();
        assert!(h.query_all_by_label_contains("in use").next().is_none(), "an empty name is in use nowhere");
        h.get_by_label("Pick from 21").click();
        h.run();
        h.get_by_label("flag_7").click();
        h.run();
        assert_eq!(h.state(), "flag_7");
    }

    /// In a narrow form (the map's Inspector) a name's field leaves room for its *Pick from N* in
    /// the row: a placed container's *Open state* doesn't push the panel sideways.
    #[test]
    fn a_narrow_forms_name_field_leaves_room_for_its_pick_button() {
        let known: Vec<String> = (1..=18).map(|k| format!("state_{k}")).collect();
        let mut h = Harness::builder().with_size(egui::vec2(600.0, 200.0)).build_ui_state(
            move |ui, s: &mut String| {
                set_narrow(ui.ctx(), true);
                // (A row of the Inspector, 300 points wide: its label, the field, the button.)
                ui.allocate_ui(egui::vec2(300.0, 40.0), |ui| {
                    ui.horizontal(|ui| {
                        let by = ui.add_sized(egui::vec2(100.0, 18.0), egui::Label::new("Open state")).id;
                        named(ui, &known, s, by)
                    })
                });
                set_narrow(ui.ctx(), false);
            },
            "open".to_string(),
        );
        h.run();
        let button = h.get_by_label("Pick from 18").rect();
        // (The harness's panel starts 8 points in.)
        let row = 8.0 + 300.0;
        assert!(button.max.x <= row + 0.5, "the button ends in the row ({row}): {button:?}");
    }
}
