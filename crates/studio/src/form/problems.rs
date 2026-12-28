//! Where in the value the form is drawing (its JSON pointer), what the project check found wrong there, said under the field with
//! its fixes, and what a form asks of the window besides `Ask`.

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use super::labels::{label_width, name};

thread_local! {
    /// The JSON pointer of the value being drawn (`/weapon/damage`, `/states/2/name`): problems
    /// are marked at their field by it.
    pub(super) static POINTER: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// What the project check found wrong with the definition being drawn, by field, and which
    /// of them were said at a field already.
    pub(super) static PROBLEMS: std::cell::RefCell<Vec<(FieldProblem, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// What the forms asked of the window besides [`Ask`](super::Ask) (fixes, assets of the library): taken
    /// by the window once a frame ([`take_extra`]).
    static EXTRA: std::cell::RefCell<Vec<Extra>> = const { std::cell::RefCell::new(Vec::new()) };
}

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

/// What a form asks of the window besides [`Ask`](super::Ask).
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

pub(super) fn ask_extra(x: Extra) {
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

/// Draws `f` one step further into the value (`key` a field's name, an entry's number).
pub(super) fn at_key<R>(key: &str, f: impl FnOnce() -> R) -> R {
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

pub(super) fn pointer_here() -> String {
    POINTER.with(|p| p.borrow().clone())
}

/// The problems at `here` or inside it not said yet: marked as said.
pub(super) fn problems_at(here: &str, exact: bool) -> Vec<FieldProblem> {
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
pub(super) fn has_problem_at(here: &str) -> Option<bool> {
    PROBLEMS.with(|p| p.borrow().iter().filter(|(x, _)| x.pointer == here).map(|(x, _)| x.error).max())
}

/// The problems' sentences under a field, with the fixes the Problems list offers.
pub(super) fn say_problems(ui: &mut egui::Ui, list: &[FieldProblem]) {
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

/// Draws `f` one step further into the value: a list's entry, a field drawn by a hand-made
/// editor (problems are found at their place by it).
pub(crate) fn inside<R>(key: &str, f: impl FnOnce() -> R) -> R {
    at_key(key, f)
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::form::tests::form_with;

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
}
