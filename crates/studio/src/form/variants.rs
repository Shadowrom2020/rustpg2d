//! An enum's kinds: the choice among them, and what stays of a value when its kind changes.

use eframe::egui;
use editor_core::schema::Variant;
use serde_json::Value;

use super::labels::choice_width;

/// The choice among an enum's variants. Returns the one picked now.
pub(super) fn variant_combo(ui: &mut egui::Ui, variants: &[Variant], now: Option<usize>, by: egui::Id) -> Option<usize> {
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
pub(super) fn variant_list(ui: &mut egui::Ui, variants: &[Variant], now: Option<usize>, search: bool) -> Option<usize> {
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
pub(super) fn switched(old: &Value, variant: &Variant) -> Value {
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

#[cfg(test)]
mod tests {
    use super::*;
    use editor_core::schema::{self, Shape};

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

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::form::tests::form;
    use rustpg_engine::refactor::RefKind;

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
}
