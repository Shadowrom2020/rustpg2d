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
use editor_core::schema::{self, Field, Node, Shape};
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

mod inline;
mod labels;
mod pickers;
mod plain;
mod problems;
mod rows;
mod summary;
#[cfg(test)]
mod tests;
mod variants;

pub use inline::{cell, cell_width, fits_cell, set_root};
pub use labels::{asked_field, field_button_clicked, is_narrow, name, name_toggle, pointed_field, set_field_button, set_field_note, set_narrow, FieldButton, FieldNote, NARROW_BELOW};
pub use pickers::{library_of, recent_picks, set_recent_picks};
pub(crate) use pickers::{named, picker};
pub use plain::value_ui;
pub(crate) use problems::inside;
pub use problems::{set_problems, take_extra, Extra, FieldProblem};
pub(crate) use rows::{body, choice_fields, fields_but};
pub use rows::{node_ui, Row};

use labels::{field_button, field_note};
use problems::{POINTER, PROBLEMS};
use rows::field_ui;

/// Lists longer than this aren't laid out (a structure's cells): they stay as they are.
const MAX_LIST: usize = 200;

thread_local! {
    /// The states of the prop whose form is drawn (a prop's own, a recipe's station's): fields
    /// that name one of them offer them as a choice.
    static PROP_STATES: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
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
