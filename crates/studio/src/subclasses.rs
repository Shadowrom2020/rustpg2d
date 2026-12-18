//! A class's subclasses (`ClassDef.subclasses`, plugged into the form by `form::hand_made`):
//! each with its fields and its levels as a table: a row per level that gives features, the
//! features by name (ticked from a menu of the class's features), *Edit* opening a feature's form
//! in place, *New feature…* making a feature in the class's list and giving it at that level in
//! one step, a level added from the class's subclass level up to 20. The features themselves
//! stay in the class's one *Features* list (`classfeatures.rs`): taking one out of a level
//! leaves it there.

use eframe::egui;
use egui::collapsing_header::CollapsingState;
use editor_core::schema::{Field, Shape};
use rustpg_engine::refactor::RefKind;
use serde_json::{Map, Value};

use crate::classfeatures::{self, sub_levels, sub_name};
use crate::classlevels::LEVELS;
use crate::form::{self, Cx, Row};

/// Writes a subclass's levels back, sorted by level.
fn set_levels(sub: &mut Value, mut levels: Vec<(u32, Vec<String>)>) {
    levels.sort_by_key(|(n, _)| *n);
    if let Value::Object(m) = sub {
        m.insert("levels".into(), Value::Array(levels.into_iter().map(|(n, ids)| serde_json::json!([n, ids])).collect()));
    }
}

/// The subclasses. True when something changed.
pub fn show(ui: &mut egui::Ui, cx: &mut Cx, field: &Field, row: Row, map: &mut Map<String, Value>, depth: usize) -> bool {
    let Some(sub_fields) = editor_core::schema::of_kind(RefKind::Class).and_then(|c| c.at("/subclasses/0")).and_then(|n| match n.shape() {
        Shape::Struct(fields) => Some(fields),
        _ => None,
    }) else {
        return false;
    };
    let mut changed = false;
    let from = map.get("subclass_level").and_then(Value::as_u64).unwrap_or(3).clamp(1, LEVELS as u64) as u32;
    let mut subs = std::mem::take(map.entry(field.key.to_string()).or_insert_with(|| Value::Array(Vec::new())));
    if !subs.is_array() {
        subs = Value::Array(Vec::new());
    }
    let Value::Array(list) = &mut subs else { return false };
    let header = egui::CollapsingHeader::new(egui::RichText::new(row.label).strong()).id_salt("class subclasses").default_open(true).show(ui, |ui| {
        if !row.help.is_empty() {
            ui.weak(row.help);
        }
        ui.weak(format!("A character chooses one at level {from} (Subclass level above); each gives the features of its levels on top of the class's."));
        let mut remove = None;
        for (s, sub) in list.iter_mut().enumerate() {
            form::inside(&s.to_string(), || {
                ui.push_id(s, |ui| {
                    let (c, gone) = one(ui, cx, &sub_fields, map, sub, from, depth);
                    changed |= c;
                    if gone {
                        remove = Some(s);
                    }
                })
            });
        }
        if let Some(s) = remove {
            let name = sub_name(&list[s]);
            list.remove(s);
            cx.said.field(&format!("Subclass {name} removed"));
            changed = true;
        }
        let add = ui.button("+ Add a subclass");
        form::name(&add, "Add a subclass");
        if add.clicked() {
            let taken: Vec<String> = list.iter().filter_map(|s| s.get("id").and_then(Value::as_str)).map(str::to_string).collect();
            let mut id = "new-subclass".to_string();
            let mut k = 2;
            while taken.contains(&id) {
                id = format!("new-subclass-{k}");
                k += 1;
            }
            list.push(serde_json::json!({"id": id.clone(), "name": "New subclass", "levels": [[from, []]]}));
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("subclass to open"), id.clone()));
            cx.said.field("Subclass added");
            changed = true;
        }
    });
    form::name(&header.header_response, "Subclasses list");
    map.insert(field.key.to_string(), subs);
    changed
}

/// One subclass: its header, its fields, its levels. (changed, removed).
fn one(ui: &mut egui::Ui, cx: &mut Cx, fields: &[Field], class: &mut Map<String, Value>, sub: &mut Value, from: u32, depth: usize) -> (bool, bool) {
    if !sub.is_object() {
        *sub = serde_json::json!({});
    }
    let name = sub_name(sub);
    let levels = sub_levels(sub);
    let count: usize = levels.iter().map(|(_, ids)| ids.len()).sum();
    let at = levels.iter().filter(|(_, ids)| !ids.is_empty()).map(|(n, _)| n.to_string()).collect::<Vec<_>>().join(", ");
    let about = match count {
        0 => "no features yet".to_string(),
        1 => format!("1 feature, at level {at}"),
        c => format!("{c} features, at levels {at}"),
    };
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id("subclass"), false);
    // (One just added opens: its name and levels are what comes next.)
    let sub_id = sub.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    if ui.data(|d| d.get_temp::<String>(egui::Id::unique("subclass to open"))).is_some_and(|id| id == sub_id) {
        ui.data_mut(|d| d.remove_temp::<String>(egui::Id::unique("subclass to open")));
        state.set_open(true);
    }
    let (toggle, header, body) = state
        .show_header(ui, |ui| {
            ui.strong(name.as_str());
            ui.weak(about.as_str());
            let x = ui.small_button("Remove");
            form::name(&x, format!("Remove subclass {name}"));
            x.on_hover_text("Removes the subclass; its features stay in the class's Features list (delete them there when nothing uses them).").clicked()
        })
        .body(|ui| {
            let Value::Object(m) = sub else { return false };
            let mut changed = form::fields_but(ui, cx, fields, m, &["levels"], depth + 1);
            ui.add_space(4.0);
            ui.strong("Its levels");
            ui.weak("The features the subclass gives at each level: tick them from the class's features, or make one with New feature…");
            changed |= table(ui, cx, class, sub, &name, from, depth);
            changed
        });
    form::name_toggle(&toggle, body.is_some(), &format!("subclass {name}"));
    (body.is_some_and(|b| b.inner), header.inner)
}

/// Where it is kept whether feature `id`'s form is open at level `n` of the subclass whose
/// table is `base`.
fn edit_id(base: egui::Id, n: u32, id: &str) -> egui::Id {
    base.with(("edit feature", n, id))
}

/// A subclass's levels as a table. True when something changed.
fn table(ui: &mut egui::Ui, cx: &mut Cx, class: &mut Map<String, Value>, sub: &mut Value, name: &str, from: u32, depth: usize) -> bool {
    let mut changed = false;
    let mut levels = sub_levels(sub);
    levels.sort_by_key(|(n, _)| *n);
    let features = classfeatures::list(class);
    let name_of = |id: &str| features.iter().find(|(i, ..)| i == id).map(|(_, n, _)| n.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| id.to_string());
    let sub_id = sub.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let node = classfeatures::feature_node();
    let base = ui.make_persistent_id("subclass levels");
    let mut new_levels = levels.clone();
    let mut remove_level = None;
    // (level, the new feature's name)
    let mut make: Option<(u32, String)> = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        if levels.is_empty() {
            ui.weak("No levels yet: add one below.");
        }
        for (row, (n, ids)) in levels.iter().enumerate() {
            let n = *n;
            ui.push_id(("level", n), |ui| {
                if row > 0 {
                    ui.separator();
                }
                ui.horizontal_top(|ui| {
                    // (The level, and under it what takes it out.)
                    ui.allocate_ui_with_layout(egui::vec2(96.0, 20.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(96.0);
                        ui.strong(format!("Level {n}"));
                        let x = ui.small_button("Remove level");
                        form::name(&x, format!("Remove level {n} of {name}"));
                        if x.on_hover_text("Takes the level out of the subclass; its features stay in the class's Features list").clicked() {
                            remove_level = Some(n);
                        }
                    });
                    ui.vertical(|ui| {
                        let mut take_out = None;
                        for id in ids {
                            let fname = name_of(id);
                            let open_id = edit_id(base, n, id);
                            let mut open: bool = ui.data_mut(|d| d.get_temp(open_id).unwrap_or(false));
                            ui.horizontal(|ui| {
                                ui.label(fname.as_str()).on_hover_text(id.as_str());
                                let e = ui.small_button(if open { "Done" } else { "Edit" });
                                form::name(&e, format!("Edit {fname} at level {n} of {name}"));
                                if e.on_hover_text("Its form here: name, text, effects, choice (the same feature as in the class's Features list)").clicked() {
                                    open = !open;
                                }
                                let t = ui.small_button("Take out");
                                form::name(&t, format!("Take {fname} out of level {n} of {name}"));
                                if t.on_hover_text("Takes it out of this level only: the feature stays in the class's Features list (delete it there when nothing uses it).").clicked() {
                                    take_out = Some(id.clone());
                                }
                            });
                            ui.data_mut(|d| d.insert_temp(open_id, open));
                            if open {
                                let at = class.get_mut("features").and_then(Value::as_array_mut).and_then(|l| l.iter().position(|f| f.get("id").and_then(Value::as_str) == Some(id.as_str())).map(|k| (k, l)));
                                match (at, node) {
                                    (Some((k, list)), Some(node)) => {
                                        egui::Frame::group(ui.style()).show(ui, |ui| {
                                            ui.push_id(("form", id.as_str()), |ui| {
                                                if form::body(ui, cx, node, "ClassDef.features", &mut list[k], depth + 2) {
                                                    cx.said.field(&fname);
                                                    changed = true;
                                                }
                                            });
                                        });
                                    }
                                    _ => {
                                        ui.weak(format!("The class has no feature {id} (its Features list)."));
                                    }
                                }
                            }
                        }
                        if let Some(id) = take_out {
                            if let Some((_, l)) = new_levels.iter_mut().find(|(m, _)| *m == n) {
                                l.retain(|f| *f != id);
                            }
                            cx.said.field(&format!("{} taken out of level {n} of {name}", name_of(&id)));
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            // Its features ticked from the class's.
                            let menu = ui.menu_button("Pick features…", |ui| {
                                let mut now = ids.clone();
                                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                    // (Those it has first: a long list's end is out of sight.)
                                    let mut offered: Vec<&(String, String, i64)> = features.iter().collect();
                                    offered.sort_by_key(|(id, ..)| !ids.contains(id));
                                    for (id, fname, at) in offered {
                                        let mut on = now.contains(id);
                                        let shown = if fname.trim().is_empty() { id.as_str() } else { fname.as_str() };
                                        let label = if *at > 0 { format!("{shown}  (level {at})") } else { shown.to_string() };
                                        if ui.checkbox(&mut on, label).changed() {
                                            if on {
                                                now.push(id.clone());
                                            } else {
                                                now.retain(|f| f != id);
                                            }
                                        }
                                    }
                                    if features.is_empty() {
                                        ui.weak("The class has no features yet: make one with New feature…");
                                    }
                                });
                                now
                            });
                            form::name(&menu.response, format!("Features at level {n} of {name}"));
                            if let Some(now) = menu.inner.filter(|now| now != ids) {
                                if let Some((_, l)) = new_levels.iter_mut().find(|(m, _)| *m == n) {
                                    *l = now;
                                }
                                cx.said.field(&format!("Features at level {n} of {name}"));
                                changed = true;
                            }
                            if let Some(fname) = classfeatures::new_feature_menu(ui, &format!("New feature at level {n} of {name}")) {
                                make = Some((n, fname));
                            }
                        });
                    });
                });
            });
        }
    });
    // A level to add: from the subclass level up to 20, those it hasn't.
    let free: Vec<u32> = (from..=LEVELS as u32).filter(|n| !levels.iter().any(|(m, _)| m == n)).collect();
    if !free.is_empty() {
        let add = ui.menu_button("+ Add a level…", |ui| {
            let mut pick = None;
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for n in &free {
                    let b = ui.button(format!("Level {n}"));
                    form::name(&b, format!("Add level {n}"));
                    if b.clicked() {
                        pick = Some(*n);
                    }
                }
            });
            pick
        });
        form::name(&add.response, format!("Add a level to {name}"));
        if let Some(n) = add.inner.flatten() {
            new_levels.push((n, Vec::new()));
            cx.said.field(&format!("Level {n} added to {name}"));
            changed = true;
        }
    }
    if let Some(n) = remove_level {
        new_levels.retain(|(m, _)| *m != n);
        cx.said.field(&format!("Level {n} of {name} removed"));
        changed = true;
    }
    if let Some((n, fname)) = make {
        let id = classfeatures::fresh_id(class, Some(&sub_id), &fname);
        classfeatures::add_feature(class, &id, &fname, n);
        if let Some((_, l)) = new_levels.iter_mut().find(|(m, _)| *m == n) {
            l.push(id.clone());
        }
        // (Its form opens: what it does is to be written next.)
        ui.data_mut(|d| d.insert_temp(edit_id(base, n, &id), true));
        cx.said.field(&format!("New feature {fname} at level {n} of {name}"));
        changed = true;
    }
    if new_levels != levels {
        set_levels(sub, new_levels);
    }
    changed
}

#[cfg(test)]
mod ui_tests {
    use eframe::egui;
    use editor_core::Workspace;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::refactor::RefKind;

    struct State {
        ws: Workspace,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
    }

    /// The example's barbarian in a new project, its form drawn as its tab draws it (a change is
    /// a step of the history).
    fn harness(name: &str) -> (Harness<'static, State>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-subclasses-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let db = rustpg_engine::project::Project::load(&example).unwrap().db;
        let barbarian = db.classes.iter().find(|c| c.id == "barbarian").expect("the example has the barbarian").clone();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.set_def_value(RefKind::Class, "barbarian", serde_json::to_value(&barbarian).unwrap()).unwrap();
        ws.history_frame(None);
        let lists = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let h = Harness::builder().with_size(egui::vec2(1400.0, 4000.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                let mut value = s.ws.def_value(RefKind::Class, "barbarian").unwrap();
                let mut cx = crate::form::Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if crate::form::definition_ui(ui, &mut cx, editor_core::schema::of_kind(RefKind::Class).unwrap(), &mut value) {
                        let said = std::mem::take(&mut cx.said);
                        crate::form::take(&mut s.ws, RefKind::Class, "barbarian", value, &said).unwrap();
                    }
                });
            },
            State { ws, lists },
        );
        (h, dir)
    }

    fn class(h: &Harness<'static, State>) -> rustpg_engine::classes::ClassDef {
        h.state().ws.project.db.classes.iter().find(|c| c.id == "barbarian").unwrap().clone()
    }

    #[test]
    fn a_subclass_shows_its_levels_and_makes_and_edits_its_features() {
        let (mut h, dir) = harness("make");
        h.run();
        let before = class(&h);
        h.get_by_label("Open subclass Path of the Berserker").click();
        h.run();
        // Its levels: the features by name.
        h.get_by_label("Edit Frenzy at level 3 of Path of the Berserker");
        h.get_by_label("Edit Retaliation at level 10 of Path of the Berserker");
        // New feature at level 3: made in the class's list, given at level 3, in one step.
        h.get_by_label("New feature at level 3 of Path of the Berserker").click();
        h.run();
        h.get_by_label("Name of the new feature").focus();
        h.run();
        h.get_by_label("Name of the new feature").type_text("Storm Aura");
        h.run();
        h.get_by_label("Make the feature").click();
        h.run();
        h.run();
        let now = class(&h);
        let made = now.features.iter().find(|f| f.id == "berserker-storm-aura").expect("the new feature is in the class's list");
        assert_eq!((made.name.as_str(), made.level), ("Storm Aura", 3));
        assert_eq!(now.subclasses[0].levels[0], (3, vec!["frenzy".to_string(), "berserker-storm-aura".to_string()]));
        let labels: Vec<String> = h.state().ws.timeline.done.iter().map(|c| c.label.clone()).collect();
        assert_eq!(labels, ["Barbarian: New feature Storm Aura at level 3 of Path of the Berserker"]);
        // Its form is open in place: its text written there.
        let text = h.query_all_by_label("Text").last().expect("the new feature's form is open");
        text.focus();
        h.run();
        h.query_all_by_label("Text").last().unwrap().type_text("Lightning crackles around you.");
        h.run();
        h.run();
        assert_eq!(class(&h).features.iter().find(|f| f.id == "berserker-storm-aura").unwrap().text, "Lightning crackles around you.");
        // Taken out of the level: still in the class's list, said as used by nothing.
        h.get_by_label("Take Storm Aura out of level 3 of Path of the Berserker").click();
        h.run();
        h.run();
        let now = class(&h);
        assert_eq!(now.subclasses[0].levels[0], (3, vec!["frenzy".to_string()]));
        assert!(now.features.iter().any(|f| f.id == "berserker-storm-aura"));
        // A level added (from the subclass level on): a row of its own.
        h.get_by_label("Add a level to Path of the Berserker").click();
        h.run();
        h.get_by_label("Add level 4").click();
        h.run();
        h.run();
        assert!(class(&h).subclasses[0].levels.iter().any(|(n, ids)| *n == 4 && ids.is_empty()));
        h.get_by_label("Remove level 4 of Path of the Berserker");
        // Every step undone: as it was.
        for _ in 0..h.state().ws.timeline.done.len() {
            h.state_mut().ws.undo();
        }
        h.run();
        assert_eq!(class(&h), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_features_list_says_whose_each_is_and_filters_by_it() {
        let (mut h, dir) = harness("whose");
        h.run();
        // Rage is the class's at level 1, Frenzy the Berserker's at 3.
        assert!(h.query_all_by_label("the class at level 1").next().is_some());
        assert!(h.query_all_by_label("Path of the Berserker at level 3").next().is_some());
        let all = class(&h).features.len();
        h.get_by_label(&format!("{all} of {all}"));
        // Only the subclass's.
        h.get_by_label("Show features of").click();
        h.run();
        h.get_by_label("Show Path of the Berserker").click();
        h.run();
        h.run();
        let value = serde_json::to_value(class(&h)).unwrap();
        let map = value.as_object().unwrap();
        let theirs = class(&h).features.iter().filter(|f| crate::classfeatures::Filter::Sub("berserker".into()).shows(map, &f.id)).count();
        assert!(theirs >= 4, "{theirs}");
        h.get_by_label(&format!("{theirs} of {all}"));
        assert!(h.query_by_label("Open feature Rage").is_none());
        h.get_by_label("Open feature Frenzy");
        // A feature made at a level of the class's table: in the list, open, with the class at that level.
        h.get_by_label("New feature at level 2").click();
        h.run();
        h.get_by_label("Name of the new feature").focus();
        h.run();
        h.get_by_label("Name of the new feature").type_text("Thick Skin");
        h.run();
        h.get_by_label("Make the feature").click();
        h.run();
        h.run();
        let now = class(&h);
        assert!(now.levels[1].features.contains(&"thick-skin".to_string()));
        assert_eq!(now.features.iter().find(|f| f.id == "thick-skin").map(|f| f.level), Some(2));
        h.get_by_label("Close feature Thick Skin");
        // Taken out of level 2: used by nothing, and then it can be deleted.
        h.get_by_label("Features at level 2").click();
        h.run();
        h.get_by_label("Thick Skin  (level 2)").click();
        h.run();
        h.run();
        assert!(!class(&h).levels[1].features.contains(&"thick-skin".to_string()));
        h.get_by_label("Show features of").click();
        h.run();
        h.get_by_label("Show Used by nothing").click();
        h.run();
        h.run();
        h.get_by_label("Delete feature Thick Skin").click();
        h.run();
        h.run();
        assert!(!class(&h).features.iter().any(|f| f.id == "thick-skin"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
