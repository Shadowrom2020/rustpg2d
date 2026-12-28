//! The form driven as a creator would: clicks and typing through egui's AccessKit tree (no window). The harnesses the tests of
//! the folder's files share, and the tests of a whole form.

use super::*;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

pub(super) struct State {
    pub(super) kind: RefKind,
    pub(super) value: Value,
    pub(super) show_all: bool,
    pub(super) lists: Vec<(RefKind, Vec<(String, String)>)>,
    pub(super) asks: Vec<String>,
}

/// A form on a definition of the example project.
pub(super) fn form(kind: RefKind, id: &str) -> Harness<'static, State> {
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

/// A form of `kind` on `value` with the names in use `refs`.
pub(super) fn form_with(kind: RefKind, value: Value, refs: editor_core::refs::Refs) -> Harness<'static, (Value, editor_core::refs::Refs)> {
    let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Item, vec![("sword".into(), "Sword".into())]), (RefKind::Spell, Vec::new())];
    Harness::builder().with_size(egui::vec2(1000.0, 4000.0)).build_ui_state(
        move |ui, (value, refs): &mut (Value, editor_core::refs::Refs)| {
            let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(refs), asks: Vec::new(), said: Default::default() };
            definition_ui(ui, &mut cx, schema::of_kind(kind).unwrap(), value);
        },
        (value, refs),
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
