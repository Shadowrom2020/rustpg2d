//! The bar above the map: the tools, the layers, the switches of what is shown, folded into menus where the room is short.

use eframe::egui;
use gfx::prelude::Vec2;

use super::{doc_of, Ask, MapView, Parts, Tool};

/// A button that opens a menu, with a small triangle pointing down after its text so it reads
/// as a menu, not as a switch or a caption. `lit`: drawn as a switch that is on (something on
/// in the menu). Its name is its text alone.
pub fn menu_caret<R>(ui: &mut egui::Ui, text: &str, lit: bool, hover: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    let button = egui::Button::new(text).right_text("   ").selected(lit);
    let (r, inner) = egui::containers::menu::MenuButton::from_button(button).ui(ui, add);
    let r = r.on_hover_text(hover);
    let s = ui.spacing().button_padding.x.max(4.0) * 0.6;
    let c = egui::pos2(r.rect.right() - ui.spacing().button_padding.x - s, r.rect.center().y + s * 0.15);
    let color = ui.style().interact_selectable(&r, lit).fg_stroke.color;
    ui.painter().add(egui::Shape::convex_polygon(vec![c + egui::vec2(-s, -s * 0.5), c + egui::vec2(s, -s * 0.5), c + egui::vec2(0.0, s * 0.6)], color, egui::Stroke::NONE));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    inner.map(|i| i.inner)
}

/// The parts of the map's bar that fold into a menu when it runs out of room, the least used
/// first: the switches of what is shown go into *Show*, the events graph and the zoom into *More*.
const FOLD_WEATHER: usize = 0;
const FOLD_BLOCKED: usize = 1;
const FOLD_ZONES: usize = 2;
const FOLD_GRID: usize = 3;
const FOLD_LIGHT: usize = 4;
const FOLD_GRAPH: usize = 5;
const FOLD_ZOOM: usize = 6;
const FOLDS: usize = 7;

/// How the map's bar fits its width: one line, its less used parts folded into menus one by
/// one while it is too wide (measured on the frames before), rather than wrapping.
#[derive(Default)]
pub(super) struct BarFit {
    /// How many parts are folded (the first `fold` of the `FOLD_*` order).
    fold: usize,
    /// Each part's width when it was last shown.
    widths: [f32; FOLDS],
    /// Folded as far as it goes and still too wide: it wraps until there is this much room.
    wrap: Option<f32>,
}

impl MapView {
    /// The bar above the map: one line while it fits; when it doesn't, its less used parts fold
    /// into the *Show* and *More* menus (`BarFit`), and only with everything folded it wraps.
    pub(super) fn bar(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let room = ui.available_width();
        let line = if self.bar.wrap.is_some() { ui.horizontal_wrapped(|ui| self.bar_line(ui, p, name)) } else { ui.horizontal(|ui| self.bar_line(ui, p, name)) };
        let used = line.response.rect.width();
        let fit = &mut self.bar;
        let before = (fit.fold, fit.wrap);
        match fit.wrap {
            Some(need) => {
                if room >= need {
                    fit.wrap = None;
                }
            }
            None if used > room + 0.5 => {
                if fit.fold < FOLDS {
                    fit.fold += 1;
                } else {
                    fit.wrap = Some(used);
                }
            }
            // (Unfolded when the part had room the last time it was shown, with some to spare:
            // a menu button that goes away and comes back would otherwise flicker.)
            None if fit.fold > 0 && used + fit.widths[fit.fold - 1] + 12.0 <= room => fit.fold -= 1,
            None => {}
        }
        if (fit.fold, fit.wrap) != before {
            ui.ctx().request_repaint();
        }
    }

    fn bar_line(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let fold = self.bar.fold;
        let folded = |k: usize| k < fold;
        // Each part shown in line: how wide it was.
        let mut widths = self.bar.widths;
        let mut part = |ui: &mut egui::Ui, k: usize, add: &mut dyn FnMut(&mut egui::Ui)| {
            if !folded(k) {
                let x = ui.cursor().left();
                add(ui);
                widths[k] = ui.cursor().left() - x;
            }
        };
        for t in Tool::offered(name) {
            let r = ui.selectable_label(self.tool == t, t.label()).on_hover_text(format!("{} ({})", t.help(), t.key().name()));
            crate::tourpanel::mark(ui, &format!("tool:{}", t.label()), r.rect);
            if r.clicked() {
                self.tool = t;
            }
        }
        if self.tool == Tool::Select {
            ui.separator();
            ui.menu_button("Picks", |ui| {
                ui.checkbox(&mut self.picks.things, "Characters, objects and items");
                ui.checkbox(&mut self.picks.scenery, "Scenery").on_hover_text("Trees, walls, buildings and everything else that only stands there");
                ui.checkbox(&mut self.picks.zones, "Zones").on_hover_text("Where zone areas are shown");
            })
            .response
            .on_hover_text("What clicks and boxes select");
        }
        ui.separator();
        ui.menu_button("Layers", |ui| {
            ui.checkbox(&mut self.layers[0], "The painted ground");
            ui.checkbox(&mut self.layers[1], "Scenery");
            ui.checkbox(&mut self.layers[2], "Characters, objects and items");
            ui.separator();
            // (The same switches as the bar's Light and Weather: one place to find every layer.)
            ui.checkbox(&mut self.opts.lighting, "Light and darkness").on_hover_text("The map's darkness at the hour and the light of its lamps, fires and torches (a lamp hidden in the Outliner gives none)");
            if self.opts.lighting {
                ui.add(egui::Slider::new(&mut self.opts.hour, 0.0..=24.0).fixed_decimals(0).suffix(" h")).on_hover_text("The hour of the day shown (also the states of props that follow the clock: windows by day, at dusk, at night)");
            }
            ui.checkbox(&mut self.opts.weather, "Fog and weather").on_hover_text("The map's fog, rain or snow, as the game shows it");
            ui.checkbox(&mut self.opts.parallax, "Parallax layers").on_hover_text("The map's pictures behind it and over it that move slower or faster than the map (its settings' Parallax), as the game draws them");
            ui.checkbox(&mut self.opts.whole_walls, "Walls whole").on_hover_text("Inside a building (a map lit Indoors) the near walls of its rooms are drawn whole, to build them; off, they are low as the game draws them, and the windows on them aren't drawn");
        })
        .response
        .on_hover_text("What of the map is drawn; what is hidden can't be picked either");
        const GRID: &str = "The tiles' lines (G)";
        const ZONES: &str = "Zones and their names";
        const BLOCKED: &str = "Where nobody can walk: red = blocked, yellow = low (water), green = opened by hand; a thick orange line on a tile's side = a thin wall (the tile is walked, the step across it isn't)";
        const LIGHT: &str = "The map's darkness and lights at the hour beside it, and the states props show then";
        const WEATHER: &str = "The map's weather";
        let opts = &mut self.opts;
        let hour = |ui: &mut egui::Ui, hour: &mut f32| {
            ui.add(egui::Slider::new(hour, 0.0..=24.0).fixed_decimals(0).suffix(" h")).on_hover_text("The hour of the day shown (also the states of props that follow the clock: windows by day, at dusk, at night)");
        };
        if fold == 0 {
            ui.weak("Show");
        } else {
            // What doesn't fit on the line: the same switches, in a menu that looks like one (a
            // plain "Show" button read as a caption: the walkthrough's tester never opened it),
            // lit while a switch in it is on, its hover naming what is inside.
            let inside: Vec<&str> = [(FOLD_GRID, "Grid"), (FOLD_ZONES, "Zone areas"), (FOLD_BLOCKED, "Blocked tiles"), (FOLD_LIGHT, "Light"), (FOLD_WEATHER, "Weather")].into_iter().filter(|(k, _)| folded(*k)).map(|(_, w)| w).collect();
            let lit = (folded(FOLD_GRID) && opts.grid) || (folded(FOLD_ZONES) && opts.zones) || (folded(FOLD_BLOCKED) && opts.collision) || (folded(FOLD_LIGHT) && opts.lighting) || (folded(FOLD_WEATHER) && opts.weather);
            menu_caret(ui, "Show", lit, &format!("What is drawn over the map. In here, for want of room on the bar: {}", inside.join(", ")), |ui| {
                if folded(FOLD_GRID) {
                    ui.checkbox(&mut opts.grid, "Grid").on_hover_text(GRID);
                }
                if folded(FOLD_ZONES) {
                    ui.checkbox(&mut opts.zones, "Zone areas").on_hover_text(ZONES);
                }
                if folded(FOLD_BLOCKED) {
                    ui.checkbox(&mut opts.collision, "Blocked tiles").on_hover_text(BLOCKED);
                }
                if folded(FOLD_LIGHT) {
                    ui.checkbox(&mut opts.lighting, "Light").on_hover_text(LIGHT);
                    if opts.lighting {
                        hour(ui, &mut opts.hour);
                    }
                }
                if folded(FOLD_WEATHER) {
                    ui.checkbox(&mut opts.weather, "Weather").on_hover_text(WEATHER);
                }
            });
        }
        part(ui, FOLD_GRID, &mut |ui| {
            ui.toggle_value(&mut opts.grid, "Grid").on_hover_text(GRID);
        });
        part(ui, FOLD_ZONES, &mut |ui| {
            ui.toggle_value(&mut opts.zones, "Zone areas").on_hover_text(ZONES);
        });
        part(ui, FOLD_BLOCKED, &mut |ui| {
            ui.toggle_value(&mut opts.collision, "Blocked tiles").on_hover_text(BLOCKED);
        });
        part(ui, FOLD_LIGHT, &mut |ui| {
            ui.toggle_value(&mut opts.lighting, "Light").on_hover_text(LIGHT);
            if opts.lighting {
                hour(ui, &mut opts.hour);
            }
        });
        part(ui, FOLD_WEATHER, &mut |ui| {
            ui.toggle_value(&mut opts.weather, "Weather").on_hover_text(WEATHER);
        });
        // The zoom and the events graph: on the line, else in *More*.
        let cam = &mut self.cam;
        let mut fit = false;
        let mut graph = false;
        let zoom = cam.map_or(1.0, |c| c.1);
        let zoom_parts = |ui: &mut egui::Ui, cam: &mut Option<(Vec2, f32)>, fit: &mut bool| {
            if ui.button("-").on_hover_text("Zoom out").clicked() {
                *cam = cam.map(|(c, z)| (c, (z / 1.25).max(0.02)));
            }
            ui.label(format!("{:.0}%", zoom * 100.0));
            if ui.button("+").on_hover_text("Zoom in").clicked() {
                *cam = cam.map(|(c, z)| (c, (z * 1.25).min(16.0)));
            }
            if ui.button("Fit").on_hover_text("The whole map (Home)").clicked() {
                *fit = true;
            }
        };
        const GRAPH: &str = "The map's events as a graph: who has events, what they run, raise and set, where they lead";
        // (A structure's own map has no events of its own.)
        let has_graph = !name.starts_with('@');
        part(ui, FOLD_ZOOM, &mut |ui| {
            ui.separator();
            zoom_parts(ui, cam, &mut fit);
        });
        if has_graph {
            part(ui, FOLD_GRAPH, &mut |ui| {
                ui.separator();
                if ui.button("Events graph").on_hover_text(GRAPH).clicked() {
                    graph = true;
                }
            });
        }
        if folded(FOLD_GRAPH) && (has_graph || folded(FOLD_ZOOM)) {
            ui.separator();
            menu_caret(ui, "More", false, "What doesn't fit on the bar: the zoom, the events graph", |ui| {
                if folded(FOLD_ZOOM) {
                    ui.horizontal(|ui| zoom_parts(ui, cam, &mut fit));
                }
                if has_graph && ui.button("Events graph").on_hover_text(GRAPH).clicked() {
                    graph = true;
                }
            });
        }
        self.bar.widths = widths;
        if fit {
            self.fit(p.ws, name);
        }
        if graph {
            p.asks.push(Ask::Graph);
        }
        if doc_of(p.ws, name).is_some_and(|d| d.is_dirty()) {
            ui.weak("changed");
        }
        // (The first side undone, deleted or renamed: nothing waits any more.)
        if p.link.as_ref().is_some_and(|(map, zone)| !p.ws.transition_waits(map, zone)) {
            *p.link = None;
        }
        if let Some((map, zone)) = p.link.clone() {
            // (Another map shown while a transition waits: its Zones tool is ready to draw the other side, once.)
            let ready = (map.clone(), zone.clone());
            if map != name && !name.starts_with('@') && self.link_ready.as_ref() != Some(&ready) {
                self.link_ready = Some(ready);
                self.tool = Tool::Zones;
                self.zone_kind = "Transition".into();
            }
            ui.separator();
            ui.colored_label(ui.visuals().warn_fg_color, format!("{map}: {zone} waits for its other side")).on_hover_text("Open another map: its Zones tool is ready to drag a Transition zone there, and the two become each other's other side.");
            if ui.small_button("Stop").clicked() {
                *p.link = None;
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::mapview::ui_tests::village;
    use editor_core::workspace::Selection;
    use rustpg_engine::map::ZoneKind;

    #[test]
    fn a_waiting_transition_readies_the_zones_tool_of_another_map() {
        let mut h = village("link");
        h.run();
        assert_eq!(h.state().view.tool, Tool::Select);
        h.state_mut().link = Some(("forest".into(), "transition_9".into()));
        h.run();
        assert_eq!((h.state().view.tool, h.state().view.zone_kind.as_str()), (Tool::Zones, "Transition"));
        h.get_by_label("forest: transition_9 waits for its other side");
        h.state_mut().view.tool = Tool::Select;
        h.run();
        assert_eq!(h.state().view.tool, Tool::Select, "readied once, not held");
        let _ = std::fs::remove_dir_all(&h.state().dir);
        // Its own map's tool is left alone.
        let mut h = village("link-own");
        let blank = ZoneKind::Transition { target_map: String::new(), target_zone: String::new() };
        let uid = h.state_mut().ws.add_zone(blank, (3, 3, 2, 1)).unwrap();
        let zone = h.state().ws.describe_object(Selection::Zone(uid));
        h.state_mut().link = Some(("village".into(), zone.clone()));
        h.run_steps(8);
        assert_eq!(h.state().view.tool, Tool::Select);
        let said = format!("village: {zone} waits for its other side");
        h.get_by_label(&said);
        // That side undone, nothing waits any more (the next transition drawn is a first side again).
        h.state_mut().ws.undo().unwrap();
        h.run_steps(8);
        assert!(h.state().link.is_none());
        assert!(h.query_by_label(&said).is_none());
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    #[test]
    fn parallax_layers_are_switched_in_the_layers_menu() {
        let mut h = village("parallax");
        h.run();
        assert!(h.state().view.opts.parallax, "drawn as the game draws them at first");
        assert!(h.state().view.status(&h.state().ws, "village").contains(" parallax=on:"));
        h.get_by_label("Layers").click();
        h.run();
        h.get_by_label("Parallax layers").click();
        h.run();
        assert!(!h.state().view.opts.parallax);
        assert!(h.state().view.status(&h.state().ws, "village").contains(" parallax=off:1"), "the village has a layer of clouds");
        if h.query_all_by_label("Parallax layers").next().is_none() {
            // (The menu closed with the click: opened again.)
            h.get_by_label("Layers").click();
            h.run();
        }
        h.get_by_label("Parallax layers").click();
        h.run();
        assert!(h.state().view.opts.parallax);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
