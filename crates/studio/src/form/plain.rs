//! The form of a value the schema says nothing about, by what it holds.

use eframe::egui;
use editor_core::schema;
use serde_json::Value;

use super::labels::{fill_width, label_cell};
use super::summary::summary;
use super::MAX_LIST;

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
