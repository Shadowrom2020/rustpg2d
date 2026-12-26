//! The controls of the values that fit on a row, by what they hold: a text (an id, a name, a file with *Browse…*), a colour, a
//! number with its unit, a switch, a choice, the few parts of a fixed row; and the same as a table's cell.

use eframe::egui;
use editor_core::schema::{self, Field, Node, Shape};
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

use super::labels::{fill_width, text_width};
use super::pickers::{choose, choose_named, named, pick};
use super::variants::variant_combo;
use super::{Cx, PROP_STATES};

thread_local! {
    /// The name of the part of a value with a few of them being drawn ("Background red",
    /// "Hitbox 2"): the parts share their row's label, so each is named after it.
    static PART: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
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
pub(super) fn is_inline(shape: &Shape) -> bool {
    match shape {
        Shape::Text | Shape::Color | Shape::Int { .. } | Shape::Float | Shape::Bool => true,
        Shape::Choice(variants) => variants.iter().all(|v| v.data.is_none()),
        Shape::Fixed(nodes) => nodes.len() <= 4 && nodes.iter().all(|n| matches!(n.shape(), Shape::Text | Shape::Int { .. } | Shape::Float | Shape::Bool)),
        Shape::Optional(inner) => is_inline(&inner.shape()),
        _ => false,
    }
}

/// The control of a value that fits on a row. True when it changed.
pub(super) fn inline(ui: &mut egui::Ui, cx: &mut Cx, node: Node, site: &str, v: &mut Value, by: egui::Id) -> bool {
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

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::form::tests::{form, form_with};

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
}
