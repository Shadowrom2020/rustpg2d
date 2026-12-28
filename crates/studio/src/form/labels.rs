//! What stands around a field's control: its label with the help and the label's menu, the widths (narrow in a small panel), a
//! group's header, the names of controls, and the button or words the form's owner puts under a field.

use eframe::egui;
use egui::collapsing_header::CollapsingState;
use serde_json::Value;

use super::rows::{list_name, Row};

const LABEL_WIDTH: f32 = 190.0;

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

pub(super) fn label_width(ui: &egui::Ui) -> f32 {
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
pub(super) fn text_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        (wide * 0.6).min(190.0).min(ui.available_width() - 110.0).max(60.0)
    } else {
        wide
    }
}

/// The width of a choice (a picker, a kind): `wide`, or in a narrow form what the row has
/// left beside a small button.
pub(super) fn choice_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        (ui.available_width() - 60.0).clamp(80.0, wide)
    } else {
        wide
    }
}

/// The width of a plain text field: `wide` in a form with room; in a narrow one, what the row
/// has left (up to `wide`), so it grows with its panel.
pub(super) fn fill_width(ui: &egui::Ui, wide: f32) -> f32 {
    if narrow(ui) {
        ui.available_width().min(wide).max(60.0)
    } else {
        wide
    }
}

/// The label of a row, with the field's help when the pointer rests on it. Returns the label's
/// id: the row's controls are named by it (screen readers, and the tests, find "Stack size").
pub(super) fn label_cell(ui: &mut egui::Ui, label: &str, help: &str) -> egui::Id {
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
pub(super) fn field_label(ui: &mut egui::Ui, row: Row) -> (egui::Id, bool) {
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
pub(super) fn group<R>(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, [label, help, about]: [&str; 3], open: bool, extra: impl FnOnce(&mut egui::Ui) -> R, body: impl FnOnce(&mut egui::Ui) -> bool) -> (bool, R) {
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

pub(super) fn field_note(ui: &mut egui::Ui, key: &str, value: Option<&Value>) {
    if value.is_some_and(|v| !v.is_null()) {
        return;
    }
    let Some(n) = ui.ctx().data(|d| d.get_temp::<FieldNote>(field_note_id())).filter(|n| n.key == key) else { return };
    ui.weak(n.text);
}

pub(super) fn field_button(ui: &mut egui::Ui, key: &str) {
    let Some(b) = ui.ctx().data(|d| d.get_temp::<FieldButton>(field_button_id())).filter(|b| b.key == key) else { return };
    if ui.add(egui::Button::selectable(b.on, b.text)).on_hover_text(b.help).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(field_button_click_id(), true));
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::form::tests::form;
    use rustpg_engine::refactor::RefKind;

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
}
