//! The map tab's side: the Outliner, everything on the map with its eyes and locks, over the Inspector.

use editor_core::schema;
use editor_core::workspace::Selection;
use eframe::egui;
use rustpg_engine::decor::Decor;
use rustpg_engine::entity::EntityKind;

use super::{doc_of, MapView, Parts, Tool};

/// The name of the variant an enum's data is of (`"Spawn"`, `{"Portal": {…}}`).
fn variant_name(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => o.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

/// What an eye or a lock of the Outliner asks: these things, the lock (or the eye), set or not.
type MarkAsk = Option<(Vec<Selection>, bool, bool)>;

/// The Outliner's eye (`lock` false) or lock: drawn while it is set or the pointer is `near`
/// its row; named `name` for tests and screen readers. True when clicked.
fn mark_button(ui: &mut egui::Ui, lock: bool, on: bool, near: bool, name: &str) -> bool {
    let size = egui::vec2(16.0, ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let resp = resp.on_hover_text(if lock { "Locked: drawn, but a click on the map goes through it to what lies beneath (in this editor only)" } else { "Hidden: not drawn on the map and not clicked there (in this editor only)" });
    if on || near || resp.hovered() {
        let color = if on { ui.visuals().strong_text_color() } else if resp.hovered() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        let stroke = egui::Stroke::new(1.4, color);
        let c = rect.center();
        let painter = ui.painter();
        if lock {
            // A padlock: its body, and the shackle closed (locked) or lifted open.
            let body = egui::Rect::from_center_size(c + egui::vec2(0.0, 2.5), egui::vec2(10.0, 7.0));
            painter.rect_filled(body, 1.5, color);
            let lift = if on { 0.0 } else { 2.5 };
            let arch: Vec<egui::Pos2> = (0..=8).map(|k| {
                let a = std::f32::consts::PI * (1.0 + k as f32 / 8.0);
                c + egui::vec2(3.2 * a.cos(), -1.0 - lift + 3.5 * a.sin())
            }).collect();
            painter.add(egui::Shape::line(arch, stroke));
            // (Open: the right leg still in the body, the left one out of it.)
            painter.line_segment([c + egui::vec2(3.2, -1.0 - lift), c + egui::vec2(3.2, -1.0)], stroke);
        } else {
            // An eye: open while shown, struck through while hidden.
            let almond: Vec<egui::Pos2> = (0..16).map(|k| {
                let t = std::f32::consts::TAU * k as f32 / 16.0;
                c + egui::vec2(6.5 * t.cos(), 3.6 * t.sin() * (1.0 - 0.25 * t.cos().abs()))
            }).collect();
            painter.add(egui::Shape::closed_line(almond, stroke));
            painter.circle_filled(c, 1.8, color);
            if on {
                painter.line_segment([c + egui::vec2(-6.0, 5.0), c + egui::vec2(6.0, -5.0)], egui::Stroke::new(1.8, color));
            }
        }
    }
    resp.clicked()
}

/// A row of the Outliner: its eye, its lock and the thing's name (dimmed while hidden).
fn outliner_row(ui: &mut egui::Ui, label: &str, selected: bool, (hidden, locked): (bool, bool), sel: Selection, mark: &mut MarkAsk) -> egui::Response {
    ui.horizontal(|ui| {
        let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
        let near = ui.rect_contains_pointer(row);
        // (The name first, the eye and the lock at the row's right end: drawn only near the
        // pointer, before the name they left a wide gap after the group's fold arrow.)
        let text = if hidden { egui::RichText::new(label).weak() } else { egui::RichText::new(label) };
        let width = (ui.available_width() - MARKS_WIDTH).max(24.0);
        let resp = ui.scope(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Button::selectable(selected, text).truncate())
        }).inner;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(scroll_bar_room(ui));
            if mark_button(ui, true, locked, near, &format!("{} {label}", if locked { "Unlock" } else { "Lock" })) {
                *mark = Some((vec![sel], true, !locked));
            }
            if mark_button(ui, false, hidden, near, &format!("{} {label}", if hidden { "Show" } else { "Hide" })) {
                *mark = Some((vec![sel], false, !hidden));
            }
        });
        resp
    })
    .inner
}

/// The room the Outliner's eye and lock take at a row's right end.
const MARKS_WIDTH: f32 = 2.0 * 16.0 + 3.0 * 4.0 + 14.0;

/// What the list's scroll bar covers at the right end of a row (floating, it would take the
/// lock's clicks).
fn scroll_bar_room(ui: &egui::Ui) -> f32 {
    let s = &ui.spacing().scroll;
    s.bar_width + s.bar_outer_margin
}

/// Whether a placed thing gives light in the state it is placed in (as `Scene::lights` finds it).
pub fn gives_light(db: &rustpg_engine::defs::Database, e: &rustpg_engine::entity::EntityInstance) -> bool {
    e.light.is_some()
        || match e.kind {
            EntityKind::Prop => db.prop(&e.def).is_some_and(|d| d.state_light(d.state_index(&e.state).unwrap_or(0)).is_some()),
            EntityKind::Character => db.character(&e.def).is_some_and(|d| d.light.is_some()),
            EntityKind::Item => db.item(&e.def).is_some_and(|d| d.light.is_some()),
        }
}

/// The scenery of a map that gives light, by what it is: one piece of each and how many.
pub fn scenery_lights(db: &rustpg_engine::defs::Database, map: &rustpg_engine::map::Map) -> Vec<(Decor, usize)> {
    let mut by: std::collections::BTreeMap<u16, (Decor, usize)> = std::collections::BTreeMap::new();
    for d in &map.decor {
        if map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| p.state_light(d.state_index()).is_some()) {
            by.entry(d.def).or_insert((*d, 0)).1 += 1;
        }
    }
    by.into_values().collect()
}

/// A group of the Outliner (Characters, Scenery, Zones…) with an eye and a lock for all its
/// rows (`all`: one of each); `force_open` while the list is searched.
#[allow(clippy::too_many_arguments)]
fn outliner_group(ui: &mut egui::Ui, id: &str, title: &str, default_open: bool, force_open: bool, all: &[Selection], marks: &dyn Fn(&Selection) -> (bool, bool), mark: &mut MarkAsk, body: impl FnOnce(&mut egui::Ui, &mut MarkAsk)) {
    use egui::collapsing_header::CollapsingState;
    let cid = ui.make_persistent_id(("outliner group", id));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), cid, default_open);
    if force_open {
        state.set_open(true);
    }
    let (all_hidden, all_locked) = (all.iter().all(|s| marks(s).0), all.iter().all(|s| marks(s).1));
    let (mut toggle, mut asked): (bool, MarkAsk) = (false, None);
    let (triangle, _, shown) = state
        .show_header(ui, |ui| {
            let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ui.spacing().interact_size.y));
            let near = ui.rect_contains_pointer(row);
            toggle = ui.add(egui::Label::new(title).selectable(false).sense(egui::Sense::click())).clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(scroll_bar_room(ui));
                if mark_button(ui, true, all_locked, near, &format!("{} all {id}", if all_locked { "Unlock" } else { "Lock" })) {
                    asked = Some((all.to_vec(), true, !all_locked));
                }
                if mark_button(ui, false, all_hidden, near, &format!("{} all {id}", if all_hidden { "Show" } else { "Hide" })) {
                    asked = Some((all.to_vec(), false, !all_hidden));
                }
            });
        })
        .body(|ui| body(ui, mark));
    crate::form::name_toggle(&triangle, shown.is_some(), id);
    if asked.is_some() {
        *mark = asked;
    }
    if toggle {
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), cid, default_open);
        state.toggle(ui);
        state.store(ui.ctx());
    }
}

impl MapView {
    // ------------------------------------------------------------ outliner and inspector

    pub(super) fn side(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let half = (ui.available_height() * 0.38).max(120.0);
        ui.add_space(4.0);
        let mut clear: Option<bool> = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("On this map").strong());
            // (The menu on the right, the search taking what is left.)
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("...", |ui| {
                    if ui.button("Show all").on_hover_text("Everything hidden on this map is drawn again").clicked() {
                        clear = Some(false);
                        ui.close();
                    }
                    if ui.button("Unlock all").on_hover_text("Everything locked on this map can be clicked again").clicked() {
                        clear = Some(true);
                        ui.close();
                    }
                })
                .response
                .on_hover_text("Show all, Unlock all")
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Outliner menu"));
                ui.add(egui::TextEdit::singleline(&mut self.outliner_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search this map"));
            });
        });
        if let Some(lock) = clear {
            let n = p.ws.clear_view_marks(name, lock);
            p.ws.set_status(match (n, lock) {
                (0, false) => "Nothing on this map is hidden".to_string(),
                (0, true) => "Nothing on this map is locked".to_string(),
                (n, false) => format!("Shown again: {n}"),
                (n, true) => format!("Unlocked: {n}"),
            });
        }
        let f = self.outliner_filter.trim().to_lowercase();
        let mut click: Option<(Selection, bool)> = None;
        let mut pick_scenery: Option<u16> = None;
        let mut empty_tool: Option<Tool> = None;
        // An eye or a lock clicked: these things, the lock or the eye, set or not.
        let mut mark: Option<(Vec<Selection>, bool, bool)> = None;
        if let Some(doc) = doc_of(p.ws, name) {
            let ws = &*p.ws;
            let (hidden, locked) = (ws.view_marks(name, false), ws.view_marks(name, true));
            let marks = |sel: &Selection| (hidden.has(&doc.map, sel), locked.has(&doc.map, sel));
            egui::ScrollArea::vertical().id_salt("outliner").max_height(half).auto_shrink([false, false]).show(ui, |ui| {
                let groups = [("Characters", EntityKind::Character), ("Objects", EntityKind::Prop), ("Items", EntityKind::Item)];
                for (title, kind) in groups {
                    let rows: Vec<(u32, String, &str)> = doc
                        .map
                        .entities
                        .iter()
                        .filter(|e| e.kind == kind)
                        .map(|e| (e.uid, if e.name.is_empty() { ws.def_label(e.kind, &e.def) } else { e.name.clone() }, e.def.as_str()))
                        .filter(|(_, label, def)| f.is_empty() || label.to_lowercase().contains(&f) || def.to_lowercase().contains(&f))
                        .collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let all: Vec<Selection> = rows.iter().map(|r| Selection::Entity(r.0)).collect();
                    outliner_group(ui, title, &format!("{title} ({})", rows.len()), kind == EntityKind::Character, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for (uid, label, def) in rows {
                            let s = Selection::Entity(uid);
                            let r = outliner_row(ui, &label, self.sel.contains(&s), marks(&s), s, mark).on_hover_text(format!("{def} · number {uid}"));
                            if r.clicked() {
                                click = Some((s, ui.input(|i| i.modifiers.command || i.modifiers.shift)));
                            }
                        }
                    });
                }
                // Scenery by what it is (there is too much of it to list each piece).
                let mut scenery: std::collections::BTreeMap<(String, u16), (usize, Decor)> = std::collections::BTreeMap::new();
                for d in &doc.map.decor {
                    if let Some(id) = doc.map.decor_defs.get(d.def as usize) {
                        let label = ws.def_label(EntityKind::Prop, id);
                        if f.is_empty() || label.to_lowercase().contains(&f) || id.to_lowercase().contains(&f) {
                            scenery.entry((label, d.def)).or_insert((0, *d)).0 += 1;
                        }
                    }
                }
                if !scenery.is_empty() {
                    let all: Vec<Selection> = scenery.values().map(|(_, d)| Selection::Scenery(*d)).collect();
                    let title = format!("Scenery ({})", scenery.values().map(|v| v.0).sum::<usize>());
                    outliner_group(ui, "Scenery", &title, false, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for ((label, slot), (n, one)) in &scenery {
                            let chosen = self.sel.iter().any(|s| matches!(s, Selection::Scenery(d) if d.def == *slot));
                            let s = Selection::Scenery(*one);
                            if outliner_row(ui, &format!("{label} x {n}"), chosen, marks(&s), s, mark).on_hover_text("Selects every one of them on this map").clicked() {
                                pick_scenery = Some(*slot);
                            }
                        }
                    });
                }
                // What gives light (lamps, fires, a character with a torch): the same things as
                // above, found again here; hidden, they give no light in the view.
                let db = &ws.project.db;
                let lit: Vec<(Selection, String, String)> = doc
                    .map
                    .entities
                    .iter()
                    .filter(|e| gives_light(db, e))
                    .map(|e| (Selection::Entity(e.uid), if e.name.is_empty() { ws.def_label(e.kind, &e.def) } else { e.name.clone() }, e.def.clone()))
                    .chain(
                        scenery_lights(db, &doc.map)
                            .into_iter()
                            .map(|(one, n)| (Selection::Scenery(one), format!("{} x {n}", doc.map.decor_defs.get(one.def as usize).map_or_else(String::new, |id| ws.def_label(EntityKind::Prop, id))), doc.map.decor_defs.get(one.def as usize).cloned().unwrap_or_default())),
                    )
                    .filter(|(_, label, def)| f.is_empty() || label.to_lowercase().contains(&f) || def.to_lowercase().contains(&f))
                    .collect();
                if !lit.is_empty() {
                    let all: Vec<Selection> = lit.iter().map(|l| l.0).collect();
                    outliner_group(ui, "Lights", &format!("Lights ({})", lit.len()), false, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for (s, label, def) in &lit {
                            let chosen = match s {
                                Selection::Scenery(one) => self.sel.iter().any(|x| matches!(x, Selection::Scenery(d) if d.def == one.def)),
                                _ => self.sel.contains(s),
                            };
                            let r = outliner_row(ui, label, chosen, marks(s), *s, mark).on_hover_text(format!("{def}: gives light (hidden, it gives none in this view)"));
                            if r.clicked() {
                                match s {
                                    Selection::Scenery(one) => pick_scenery = Some(one.def),
                                    _ => click = Some((*s, ui.input(|i| i.modifiers.command || i.modifiers.shift))),
                                }
                            }
                        }
                    });
                }
                let zones: Vec<&rustpg_engine::map::Zone> = doc.map.zones.iter().filter(|z| f.is_empty() || z.name.to_lowercase().contains(&f)).collect();
                // Nothing here yet: what the list is for, and the tools that fill it.
                if doc.map.entities.is_empty() && doc.map.decor.is_empty() && doc.map.zones.is_empty() {
                    ui.weak("Nothing stands on this map yet. Characters, objects, items and zones are listed here once they are there.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Place something").on_hover_text("The Place tool: pick a character, a prop or an item, then click the map").clicked() {
                            empty_tool = Some(Tool::Place);
                        }
                        if ui.small_button("Paint its ground").on_hover_text("The Terrain tool: pick a material, then drag over the map").clicked() {
                            empty_tool = Some(Tool::Terrain);
                        }
                    });
                } else if !f.is_empty() && scenery.is_empty() && zones.is_empty() && !doc.map.entities.iter().any(|e| e.name.to_lowercase().contains(&f) || e.def.to_lowercase().contains(&f)) {
                    ui.weak("Nothing on this map fits what is typed.");
                }
                if !zones.is_empty() {
                    let all: Vec<Selection> = zones.iter().map(|z| Selection::Zone(z.uid)).collect();
                    outliner_group(ui, "Zones", &format!("Zones ({})", zones.len()), true, !f.is_empty(), &all, &marks, &mut mark, |ui, mark| {
                        for z in zones {
                            let s = Selection::Zone(z.uid);
                            let kind = schema::variant_label(&variant_name(&serde_json::to_value(&z.kind).unwrap_or_default()));
                            let r = outliner_row(ui, &z.name, self.sel.contains(&s), marks(&s), s, mark).on_hover_text(format!("{kind} · {} x {} tiles at {}, {}", z.w, z.h, z.x, z.y));
                            if r.clicked() {
                                click = Some((s, ui.input(|i| i.modifiers.command || i.modifiers.shift)));
                            }
                        }
                    });
                }
            });
        }
        if let Some((what, lock, on)) = mark {
            p.ws.set_view_marks(name, &what, lock, on);
        }
        if let Some(t) = empty_tool {
            self.tool = t;
        }
        if let Some((s, add)) = click {
            if add {
                match self.sel.iter().position(|x| *x == s) {
                    Some(k) => drop(self.sel.remove(k)),
                    None => self.sel.push(s),
                }
            } else {
                self.select(s);
            }
        }
        if let (Some(slot), Some(doc)) = (pick_scenery, doc_of(p.ws, name)) {
            self.sel = doc.map.decor.iter().filter(|d| d.def == slot).map(|d| Selection::Scenery(*d)).collect();
        }
        ui.separator();
        // (Up and down only: its rows shrink and wrap to the panel's width (narrow forms), so it
        // never scrolls sideways; a bar there was a sign of a row that didn't.)
        // (A tour points at the Inspector of a thing that is selected, when the control it
        // means is scrolled out of view.)
        if matches!(self.sel.as_slice(), [Selection::Entity(_)]) {
            crate::tourpanel::mark(ui, "inspector:thing", ui.available_rect_before_wrap());
        }
        egui::ScrollArea::vertical().id_salt("inspector").auto_shrink([false, false]).show(ui, |ui| {
            crate::form::set_narrow(ui.ctx(), true);
            self.inspector(ui, p, name);
            crate::form::set_narrow(ui.ctx(), false);
            ui.add_space(18.0);
        });
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::mapview::ui_tests::{State, village};
    use gfx::prelude::vec2;
    use crate::scene::Scene;

    #[test]
    fn scenery_is_listed_by_what_it_is_and_made_interactive() {
        let mut h = village("scenery");
        h.run();
        // The Outliner's Scenery group (found by the search) selects every piece of a prop.
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search this map");
        search.focus();
        search.type_text("young oak");
        h.run();
        let oaks = h.state().ws.doc.as_ref().unwrap().map.decor.iter().filter(|d| h.state().ws.doc.as_ref().unwrap().map.decor_defs[d.def as usize] == "oak_tree").count();
        assert!(oaks > 1);
        h.get_by_label(&format!("Young Oak x {oaks}")).click();
        h.run();
        assert_eq!(h.state().view.sel.len(), oaks);
        assert!(h.query_all_by_label(&format!("{oaks} things selected")).next().is_some());
        // What is selected, with the ground under it, becomes a structure named by what is typed.
        let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "The structure's name");
        field.focus();
        field.type_text("Oak grove");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Save as structure").click();
        h.run();
        let grove = h.state().ws.project.db.structure("oak_grove").expect("the structure is made").clone();
        assert!(grove.decor.len() >= oaks && grove.w > 1 && grove.h > 1, "{} decorations on {}x{}", grove.decor.len(), grove.w, grove.h);
        assert_eq!(h.state().asks, ["open structure oak_grove"]);
        assert!(h.state_mut().ws.undo().is_some_and(|m| m.contains("Save Oak grove as a structure")));
        assert!(h.state().ws.project.db.structure("oak_grove").is_none());
        // One piece: its own small form, and the way to an object of the map and back.
        let one = h.state().view.sel[0];
        h.state_mut().view.sel = vec![one];
        h.run();
        let (entities, decor) = (h.state().ws.doc.as_ref().unwrap().map.entities.len(), h.state().ws.doc.as_ref().unwrap().map.decor.len());
        h.get_by_label("Make interactive").click();
        h.run();
        let map = &h.state().ws.doc.as_ref().unwrap().map;
        assert_eq!((map.entities.len(), map.decor.len()), (entities + 1, decor - 1));
        assert!(matches!(h.state().view.sel.as_slice(), [Selection::Entity(_)]));
        assert!(h.query_all_by_label("Section Placed here").next().is_some(), "an object has the full form");
        h.get_by_label("Make scenery").click();
        h.run();
        let map = &h.state().ws.doc.as_ref().unwrap().map;
        assert_eq!((map.entities.len(), map.decor.len()), (entities, decor));
        assert_eq!(h.state().ws.timeline.done.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Make Young Oak interactive", "Make Young Oak scenery"]);
        h.state_mut().asks.clear();
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn things_are_hidden_and_locked_in_the_outliner_and_clicks_go_through_them() {
        let mut h = village("marks");
        h.run();
        let (uid, feet) = {
            let e = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "elder").unwrap();
            (e.uid, vec2(e.x, e.y))
        };
        let elder = Selection::Entity(uid);
        let under = |h: &Harness<'static, State>| {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            s.view.things_at(&s.ws, map, s.view.look().to_screen(feet - vec2(0.0, 8.0)))
        };
        assert!(under(&h).contains(&elder), "the elder is hit where he stands");
        let steps = h.state().ws.timeline.done.len();
        // The eye: hidden, he is no longer hit; the menu's *Show all* brings him back.
        h.get_by_label("Hide elder").click();
        h.run();
        assert!(h.state().ws.view_marks("village", false).entities.contains(&uid));
        assert!(!under(&h).contains(&elder));
        assert!(h.query_all_by_label("Show elder").next().is_some(), "the eye now shows him again");
        assert!(h.state().view.status(&h.state().ws, "village").contains("hidden=1 locked=0"));
        h.get_by_label("Outliner menu").click();
        h.run();
        h.get_by_label("Show all").click();
        h.run();
        assert!(h.state().ws.view_marks("village", false).is_empty());
        // The lock: still there, but a click goes through him.
        h.get_by_label("Lock elder").click();
        h.run();
        assert!(!under(&h).contains(&elder));
        h.get_by_label("Unlock elder").click();
        h.run();
        assert!(under(&h).contains(&elder));
        // A group's eye hides every row of it.
        let characters = h.state().ws.doc.as_ref().unwrap().map.entities.iter().filter(|e| e.kind == EntityKind::Character).count();
        h.get_by_label("Hide all Characters").click();
        h.run();
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), characters);
        assert!(h.query_all_by_label("Show all Characters").next().is_some());
        // The script's word works on the selection; none of it was a step of the history.
        h.state_mut().view.sel = vec![elder];
        {
            let s = h.state_mut();
            let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
            s.view.act(&mut parts, "village", "show");
        }
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), characters - 1);
        assert_eq!(h.state().ws.timeline.done.len(), steps);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn lights_are_listed_and_a_hidden_lamp_gives_no_light() {
        let mut h = village("lights");
        h.run();
        // The lights of the view as the picture gets them: what is hidden gives none.
        let lights = |h: &Harness<'static, State>| {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            let hidden = s.ws.view_marks("village", false);
            let hide = crate::scene::Hide { things: !s.view.layers[2], scenery: !s.view.layers[1], uids: hidden.entities.clone(), slots: hidden.slots(map) };
            Scene { db: &s.ws.project.db, assets: &s.ws.assets, look: s.view.look(), hour: None, softness: 1.0, whole_walls: false, outlined: Default::default() }.lights(map, &hide).len()
        };
        let (lamps, pieces) = {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            (map.entities.iter().filter(|e| e.active && gives_light(&s.ws.project.db, e)).count(), scenery_lights(&s.ws.project.db, map).iter().map(|l| l.1).sum::<usize>())
        };
        let all = lights(&h);
        assert!(lamps > 0 && all == lamps + pieces, "the village has lamps: {lamps} placed, {pieces} of scenery, {all} lights");
        // The group lists them; one lamp's eye takes its light away, and gives it back. (The
        // characters folded away: the Outliner's rows below them are in view.)
        h.get_by_label("Close Characters").click();
        h.run();
        h.get_by_label("Open Lights").click();
        h.run();
        let label = {
            let s = h.state();
            let e = s.ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.active && gives_light(&s.ws.project.db, e)).unwrap();
            if e.name.is_empty() { s.ws.def_label(e.kind, &e.def) } else { e.name.clone() }
        };
        let rows = h.query_all_by_label(&format!("Hide {label}")).count();
        assert!(rows >= 1, "{label} is among the lights");
        h.query_all_by_label(&format!("Hide {label}")).last().unwrap().click();
        h.run();
        assert_eq!(h.state().ws.view_marks("village", false).entities.len(), 1);
        assert_eq!(lights(&h), all - 1);
        // Every light hidden at once: the view is dark but for nothing; shown again, all back.
        h.get_by_label("Hide all Lights").click();
        h.run();
        assert_eq!(lights(&h), 0);
        h.get_by_label("Show all Lights").click();
        h.run();
        assert_eq!(lights(&h), all);
        // The layers too: scenery switched off gives no light of its scenery.
        h.state_mut().view.layers[1] = false;
        assert_eq!(lights(&h), lamps);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
