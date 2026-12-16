//! A class's levels as a table, plugged into the form in place of the schema's list
//! (`form::hand_made`, the field `ClassDef.levels`): a row per level, 1 to 20; the features
//! gained there (picked among the class's features, or made there with *New feature…*); a column per number the class has at its
//! levels (rages, sneak attack dice, ki…), then its spell slots by slot level, the cantrips and
//! spells it knows.

use eframe::egui;
use editor_core::schema::Field;
use serde_json::Value;

use crate::form::{self, Cx, Row};

/// The SRD's classes have 20 levels.
pub const LEVELS: usize = 20;

/// A number's column title: "Slots 3", "Cantrips", "Rage count".
pub fn column_title(key: &str) -> String {
    if let Some(n) = key.strip_prefix("spellcasting.spell_slots_level_") {
        return format!("Slots {n}");
    }
    match key {
        "spellcasting.cantrips_known" => "Cantrips".into(),
        "spellcasting.spells_known" => "Spells known".into(),
        "spellcasting.prepared_spells" => "Prepared spells".into(),
        _ => editor_core::schema::plain_label(&key.replace('.', " ")),
    }
}

/// The order of the columns: the class's own numbers by name, then the spellcasting ones
/// (cantrips, prepared spells, spells known, the slots by level).
pub fn columns(levels: &[Value]) -> Vec<String> {
    let mut keys: Vec<String> = levels.iter().filter_map(|l| l.get("numbers").and_then(Value::as_object)).flat_map(|m| m.keys().cloned()).collect();
    keys.sort_by_key(|k| {
        let slot = k.strip_prefix("spellcasting.spell_slots_level_").and_then(|n| n.parse::<u32>().ok());
        match (k.starts_with("spellcasting."), slot) {
            (_, Some(n)) => (2, n, String::new()),
            (true, None) => (1, 0, k.clone()),
            (false, None) => (0, 0, k.clone()),
        }
    });
    keys.dedup();
    keys
}

/// The table. True when something changed.
pub fn show(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, row: Row, map: &mut serde_json::Map<String, Value>, _depth: usize) -> bool {
    let mut changed = false;
    // The class's features, to pick from: (id, name, the level it says).
    let features: Vec<(String, String, i64)> = map
        .get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("id")?.as_str()?.to_string(), f.get("name").and_then(Value::as_str).unwrap_or("").to_string(), f.get("level").and_then(Value::as_i64).unwrap_or(0))))
        .collect();
    let name_of = |id: &str| features.iter().find(|(i, ..)| i == id).map_or_else(|| id.to_string(), |(_, n, _)| if n.is_empty() { id.to_string() } else { n.clone() });
    let levels = map.entry(field.key.to_string()).or_insert_with(|| Value::Array(Vec::new()));
    if !levels.is_array() {
        *levels = Value::Array(Vec::new());
    }
    let Value::Array(levels) = levels else { return false };
    // (level, the new feature's name): made after the table, which holds the levels.
    let mut make: Option<(usize, String)> = None;
    let header = egui::CollapsingHeader::new(egui::RichText::new(row.label).strong()).id_salt("class levels").default_open(true).show(ui, |ui| {
        ui.weak(row.help);
        if levels.len() < LEVELS {
            let b = ui.button(format!("Add levels up to {LEVELS}"));
            form::name(&b, format!("Add levels up to {LEVELS}"));
            if b.clicked() {
                while levels.len() < LEVELS {
                    levels.push(serde_json::json!({"features": []}));
                }
                cx.said.field(row.label);
                changed = true;
            }
        }
        let cols = columns(levels);
        egui::ScrollArea::horizontal().id_salt("class levels table").show(ui, |ui| {
            egui::Grid::new("class levels grid").striped(true).spacing([8.0, 3.0]).show(ui, |ui| {
                ui.strong("Level");
                ui.strong("Features");
                for c in &cols {
                    ui.strong(column_title(c)).on_hover_text(c.as_str());
                }
                ui.end_row();
                for (k, level) in levels.iter_mut().enumerate() {
                    let n = k + 1;
                    form::inside(&k.to_string(), || {
                        ui.label(format!("{n}"));
                        // Its features: their names, and a menu that ticks them.
                        let had: Vec<String> = level.get("features").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                        let words = if had.is_empty() { "-".to_string() } else { had.iter().map(|f| name_of(f)).collect::<Vec<_>>().join(", ") };
                        let cell = ui.horizontal(|ui| {
                        let menu = ui.menu_button(words, |ui| {
                            let mut now = had.clone();
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                // (Those it has first: a long list's end is out of sight.)
                                let mut offered: Vec<&(String, String, i64)> = features.iter().collect();
                                offered.sort_by_key(|(id, ..)| !had.contains(id));
                                for (id, name, at) in offered {
                                    let mut on = now.contains(id);
                                    let label = if *at > 0 { format!("{}  (level {at})", if name.is_empty() { id } else { name }) } else { name.clone() };
                                    if ui.checkbox(&mut on, label).changed() {
                                        if on {
                                            now.push(id.clone());
                                        } else {
                                            now.retain(|f| f != id);
                                        }
                                    }
                                }
                                if features.is_empty() {
                                    ui.weak("The class has no features yet (its Features field).");
                                }
                            });
                            now
                        });
                        form::name(&menu.response, format!("Features at level {n}"));
                        if let Some(fname) = crate::classfeatures::new_feature_menu(ui, &format!("New feature at level {n}")) {
                            make = Some((n, fname));
                        }
                        menu.inner
                        });
                        if let Some(now) = cell.inner.filter(|now| *now != had) {
                            level["features"] = Value::from(now);
                            cx.said.field(row.label);
                            changed = true;
                        }
                        for c in &cols {
                            let mut v = level.get("numbers").and_then(|m| m.get(c)).and_then(Value::as_i64).unwrap_or(0);
                            let set = level.get("numbers").and_then(|m| m.get(c)).is_some();
                            let r = ui.add(egui::DragValue::new(&mut v).range(0..=99));
                            let title = column_title(c);
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("{title} at level {n}")));
                            if !set {
                                r.clone().on_hover_text("Not given at this level (0)");
                            }
                            if r.changed() {
                                if !level.get("numbers").is_some_and(Value::is_object) {
                                    level["numbers"] = Value::Object(Default::default());
                                }
                                level["numbers"][c.as_str()] = Value::from(v);
                                cx.said.field(row.label);
                                changed = true;
                            }
                        }
                        ui.end_row();
                    });
                }
            });
        });
        // A new column: a number the class's features read (`focus_points`).
        ui.horizontal(|ui| {
            let id = ui.make_persistent_id("new column");
            let mut name: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("focus_points").desired_width(160.0));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the new number"));
            let key = name.trim().to_lowercase().replace(' ', "_");
            let ok = !key.is_empty() && !cols.contains(&key) && !levels.is_empty();
            let b = ui.add_enabled(ok, egui::Button::new("+ Add a number"));
            b.clone().on_hover_text("A column of numbers by level that the class's features read (its rages, its dice)");
            form::name(&b, "Add a number");
            if b.clicked() {
                for level in levels.iter_mut() {
                    if !level.get("numbers").is_some_and(Value::is_object) {
                        level["numbers"] = Value::Object(Default::default());
                    }
                    level["numbers"][key.as_str()] = Value::from(0);
                }
                name.clear();
                cx.said.field(row.label);
                changed = true;
            }
            ui.data_mut(|d| d.insert_temp(id, name));
        });
    });
    form::name(&header.header_response, "Levels table");
    if let Some((n, fname)) = make {
        let id = crate::classfeatures::fresh_id(map, None, &fname);
        crate::classfeatures::add_feature(map, &id, &fname, n as u32);
        if let Some(level) = map.get_mut(field.key).and_then(Value::as_array_mut).and_then(|l| l.get_mut(n - 1)) {
            match level.get_mut("features").and_then(Value::as_array_mut) {
                Some(list) => list.push(Value::from(id.clone())),
                None => level["features"] = Value::from(vec![id.clone()]),
            }
        }
        // (Its form opens in the Features list below: what it does is to be written next.)
        crate::classfeatures::ask_open(ui.ctx(), &id);
        cx.said.field(&format!("New feature {fname} at level {n}"));
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_come_in_the_order_of_a_class_table() {
        let levels = vec![serde_json::json!({"numbers": {"spellcasting.spell_slots_level_2": 0, "rage_count": 2, "spellcasting.cantrips_known": 3, "spellcasting.spell_slots_level_1": 2}}), serde_json::json!({"numbers": {"focus_points": 2}})];
        let cols = super::columns(&levels);
        assert_eq!(cols, ["focus_points", "rage_count", "spellcasting.cantrips_known", "spellcasting.spell_slots_level_1", "spellcasting.spell_slots_level_2"]);
        let titles: Vec<String> = cols.iter().map(|c| super::column_title(c)).collect();
        assert_eq!(titles, ["Focus points", "Rage count", "Cantrips", "Slots 1", "Slots 2"]);
    }
}

#[cfg(test)]
mod ui_tests {
    use crate::form::{self, Cx};
    use eframe::egui;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::refactor::RefKind;
    use serde_json::Value;

    #[test]
    fn a_class_has_its_levels_as_a_table_of_features_numbers_and_slots() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let db = rustpg_engine::project::Project::load(&dir).unwrap().db;
        let wizard = db.classes.iter().find(|c| c.spellcasting.is_some() && c.levels.len() == 20).expect("the example has a caster with 20 levels");
        let value = serde_json::to_value(wizard).unwrap();
        let lists: Vec<(RefKind, Vec<(String, String)>)> = Vec::new();
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 3000.0)).build_ui_state(
            move |ui, v: &mut Value| {
                let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                form::definition_ui(ui, &mut cx, editor_core::schema::of_kind(RefKind::Class).unwrap(), v);
            },
            value,
        );
        h.run();
        // Twenty rows, the slots as columns: level 3's second-level slots changed in its cell.
        assert!(h.query_all_by_label("Features at level 20").next().is_some());
        let before = h.state()["levels"][2]["numbers"]["spellcasting.spell_slots_level_2"].as_i64();
        assert!(before.is_some());
        let cell = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Slots 2 at level 3");
        cell.focus();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Slots 2 at level 3").type_text("5");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state()["levels"][2]["numbers"]["spellcasting.spell_slots_level_2"].as_i64(), Some(5));
        // A feature ticked at level 1.
        h.get_by_label("Features at level 1").click();
        h.run();
        let first_feature = h.state()["features"].as_array().unwrap().iter().find(|f| !h.state()["levels"][0]["features"].as_array().unwrap().contains(&f["id"])).cloned();
        if let Some(f) = first_feature {
            let name = f["name"].as_str().unwrap().to_string();
            let level = f["level"].as_i64().unwrap_or(0);
            let label = if level > 0 { format!("{name}  (level {level})") } else { name };
            h.get_by_label(&label).click();
            h.run();
            assert!(h.state()["levels"][0]["features"].as_array().unwrap().contains(&f["id"]));
        }
    }
}
