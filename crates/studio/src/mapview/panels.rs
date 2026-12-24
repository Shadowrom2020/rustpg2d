//! What the map tab's tools offer on the left: the Terrain, Place, Zones, Collision and Build tools' panels.

use editor_core::build;
use editor_core::schema::{self, Shape};
use eframe::egui;
use rustpg_engine::decor::DecorLayer;
use rustpg_engine::refactor::RefKind;

use super::{Ask, GroundMode, MapView, Parts, Tool};

/// How a body of water runs, in a sentence (the Terrain tool's *Water's way*).
pub(super) fn water_way_said(way: Option<rustpg_engine::map::WaterFlow>) -> String {
    use rustpg_engine::map::WaterFlow;
    match way {
        None => "This water finds its own way: still when it reaches no edge of the map, else toward where it leaves the map".into(),
        Some(WaterFlow::Still) => "This water is still: only the wind moves it".into(),
        Some(WaterFlow::Toward(d)) => format!("This water runs toward {d:.0} degrees ({})", editor_core::mapedit::compass_word(d)),
    }
}

/// The Place tool's word on a prop that hangs on walls (`build::hangs_on_wall`).
const WALL_HINT: &str = "Click a wall piece or a house's south or east wall, or the floor in front of it: it goes on the wall's face, in the middle of a piece, where clicked along a house (R: a north wall or a west wall, where a corner has both).";

/// What a scenery layer is called.
pub(super) fn layer_label(l: DecorLayer) -> &'static str {
    match l {
        DecorLayer::Flat => "On the ground",
        DecorLayer::Sorted => "Standing",
        DecorLayer::Above => "Above everyone",
    }
}

impl MapView {
    // ------------------------------------------------------------ the tool's panel

    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.tool.label()).strong());
        ui.weak(self.tool.help());
        ui.separator();
        match self.tool {
            Tool::Select | Tool::Collision => {}
            Tool::Terrain => self.terrain_panel(ui, p),
            Tool::Place => self.place_panel(ui, p),
            Tool::Build => self.build.panel(ui, p),
            Tool::Zones => {
                let Some(Shape::Choice(variants)) = schema::zone().at("/kind").map(|n| n.shape()) else { return };
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.zone_round, false, "Rectangle").on_hover_text("The new zone is the rectangle dragged");
                    ui.selectable_value(&mut self.zone_round, true, "Round").on_hover_text("The new zone is the circle or ellipse that fits in the rectangle dragged (a round clearing's encounter, a pond's fishing spot); its Shape in the Inspector changes it later");
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for v in &variants {
                        let r = ui.selectable_label(self.zone_kind == v.name, schema::variant_label(v.name));
                        let help = v.help();
                        let r = if help.is_empty() { r } else { r.on_hover_text(help) };
                        if r.clicked() {
                            self.zone_kind = v.name.to_string();
                        }
                    }
                });
            }
        }
    }

    fn terrain_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        let ts = p.ws.ts();
        ui.horizontal_wrapped(|ui| {
            for m in GroundMode::ALL {
                if ui.selectable_label(self.ground_mode == m, m.label()).on_hover_text(m.help()).clicked() {
                    self.ground_mode = m;
                }
            }
        });
        if self.ground_mode == GroundMode::Water {
            self.water_panel(ui, p);
            return;
        }
        if matches!(self.ground_mode, GroundMode::Brush | GroundMode::Line | GroundMode::Smooth) || (self.ground_mode.round() && self.ground_ring) {
            let mut tiles = self.brush.size * 2.0 / ts;
            let r = ui.add(egui::Slider::new(&mut tiles, 0.25..=8.0).step_by(0.25).suffix(" tiles")).on_hover_text("The brush's width; [ and ] change it");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Brush width"));
            if r.changed() {
                self.brush.size = tiles * ts / 2.0;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if self.ground_mode == GroundMode::Brush {
                ui.selectable_value(&mut self.brush.square, false, "Round");
                ui.selectable_value(&mut self.brush.square, true, "Square");
            }
            if self.ground_mode.round() {
                ui.selectable_value(&mut self.ground_ring, false, "Filled").on_hover_text("A lake, a clearing, a plaza");
                ui.selectable_value(&mut self.ground_ring, true, "Ring").on_hover_text("Only a band as wide as the brush along its edge: a path round a pond");
            }
            if !matches!(self.ground_mode, GroundMode::Fill | GroundMode::Smooth) {
                ui.checkbox(&mut self.brush.snap, "On tiles").on_hover_text("Squares, rectangles, line ends, circles and ellipses lie on whole tiles (else on the ground's cells, an eighth of a tile); Ctrl does it for one circle or ellipse");
            }
        });
        ui.separator();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if ui.add(egui::Button::selectable(self.material.as_deref() == Some(""), "Erase (no ground)").truncate()).on_hover_text("Takes the painted ground away (Shift does it with any material)").clicked() {
                pick = Some(String::new());
            }
            let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == RefKind::Material) else { return };
            for (id, label) in list {
                let r = ui
                    .horizontal(|ui| {
                        if let Some(rs) = p.rs {
                            crate::thumbs::boxed(ui, 30.0, || p.thumbs.of(p.ws, rs, RefKind::Material, id));
                        }
                        ui.add(egui::Button::selectable(self.material.as_deref() == Some(id.as_str()), if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(id)
                    })
                    .inner;
                if r.clicked() {
                    pick = Some(id.clone());
                }
                if r.double_clicked() {
                    p.asks.push(Ask::OpenDef(RefKind::Material, id.clone()));
                }
            }
        });
        if let Some(pick) = pick {
            self.material = Some(pick);
        }
    }

    /// The Terrain tool's *Water's way*: how the body of water clicked last runs, and buttons that
    /// set it.
    fn water_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        use rustpg_engine::map::WaterFlow;
        ui.label(GroundMode::Water.help());
        ui.separator();
        let Some(at) = self.water_at else {
            ui.label("Click a body of water on the map.");
            return;
        };
        let Some(way) = p.ws.water_way_at(at) else {
            self.water_at = None;
            return;
        };
        ui.label(water_way_said(way));
        let mut set = None;
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(way == Some(WaterFlow::Still), "Still").on_hover_text("A pond, a lake, a moat: only the wind moves it").clicked() {
                set = Some(Some(WaterFlow::Still));
            }
            if ui.selectable_label(way.is_none(), "Its own way").on_hover_text("Still when it reaches no edge of the map, else it runs toward where it leaves the map").clicked() {
                set = Some(None);
            }
        });
        ui.label("Runs toward");
        ui.horizontal_wrapped(|ui| {
            for k in 0..8 {
                let deg = k as f32 * 45.0;
                let word = editor_core::mapedit::compass_word(deg);
                let on = matches!(way, Some(WaterFlow::Toward(d)) if editor_core::mapedit::compass_word(d) == word);
                let r = ui.selectable_label(on, word).on_hover_text(format!("Downstream toward the {word} of the map ({deg:.0} degrees)"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Runs {word}")));
                if r.clicked() {
                    set = Some(Some(WaterFlow::Toward(deg)));
                }
            }
        });
        if let Some(way) = set {
            let r = p.ws.set_water_way(at, way);
            p.ws.set_status(r.unwrap_or_else(|e| e));
        }
    }

    fn place_panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        const KINDS: [(RefKind, &str); 5] = [(RefKind::Character, "Characters"), (RefKind::Prop, "Props"), (RefKind::Item, "Items"), (RefKind::Structure, "Structures"), (RefKind::Scatter, "Scatter sets")];
        ui.add(egui::TextEdit::singleline(&mut self.place_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search what to place"));
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.place_kind.is_none(), "All").clicked() {
                self.place_kind = None;
            }
            for (kind, label) in KINDS {
                let r = ui.selectable_label(self.place_kind == Some(kind), label);
                crate::tourpanel::mark(ui, &format!("place:{}", kind.name()), r.rect);
                if r.clicked() {
                    self.place_kind = Some(kind);
                }
            }
        });
        if let Some((kind, id)) = self.place.clone() {
            ui.horizontal(|ui| {
                ui.weak(format!("Placing {id}"));
                if ui.small_button("Stop").on_hover_text("Esc, or right-click on the map").clicked() {
                    self.place = None;
                }
            });
            match kind {
                RefKind::Prop if !p.ws.prop_acts(&id) => {
                    let def = p.ws.project.db.prop(&id);
                    ui.weak("Scenery: it stands there. Select it and Make interactive to give it a name and events.");
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Layer").on_hover_text("On the ground under everyone, standing among everyone by its feet, or above everyone (treetops, roofs)");
                        ui.selectable_value(&mut self.place_layer, None, "Its own");
                        for l in DecorLayer::ALL {
                            ui.selectable_value(&mut self.place_layer, Some(l), layer_label(l));
                        }
                    });
                    ui.checkbox(&mut self.place_flip, "Mirror at random").on_hover_text("Each one placed is mirrored left to right half of the time");
                    if def.is_some_and(|d| d.turns()) && ui.button(format!("Turned {} degrees · Turn", rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle))).on_hover_text("R: a quarter, or 15 degrees for what turns freely (Shift+R back, Alt+R one degree)").clicked() {
                        self.turn_placing(p.ws, 15);
                    }
                    if def.is_some_and(build::hangs_on_wall) {
                        ui.weak(WALL_HINT);
                    }
                    if def.is_some_and(|d| d.snap > 0 && !build::hangs_on_wall(d)) {
                        ui.weak("Drag for a row of them.");
                    }
                }
                RefKind::Prop => {
                    ui.weak("An object: it does something (events, states, things in it) or is a thing to use (Interactive when placed), so it is placed with a name to give and events of its own.");
                    if p.ws.project.db.prop(&id).is_some_and(build::hangs_on_wall) {
                        ui.weak(WALL_HINT);
                    }
                }
                RefKind::Scatter => {
                    let ts = p.ws.ts();
                    let mut tiles = self.scatter_size * 2.0 / ts;
                    let r = ui.add(egui::Slider::new(&mut tiles, 0.5..=16.0).step_by(0.5).suffix(" tiles")).on_hover_text("The brush's width; [ and ] change it");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Brush width"));
                    if r.changed() {
                        self.scatter_size = tiles * ts / 2.0;
                    }
                }
                _ => {}
            }
            if kind == RefKind::Prop {
                self.along_panel(ui, p.ws, &id);
            }
        }
        ui.separator();
        let f = self.place_filter.trim().to_lowercase();
        let mut pick = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Nothing to place: the project has none (of the kind picked), or nothing fits.
            let offered = |kind: RefKind| p.lists.iter().find(|(k, _)| *k == kind).map_or(0, |(_, l)| l.len());
            let there: usize = KINDS.iter().filter(|(k, _)| self.place_kind.is_none_or(|x| x == *k)).map(|(k, _)| offered(*k)).sum();
            if there == 0 {
                let what = self.place_kind.map_or("nothing to place".to_string(), |k| format!("no {}", crate::shell::lower(&crate::shell::plural(k.label()))));
                ui.weak(format!("This game has {what} yet."));
                if ui.small_button(format!("New {}…", crate::shell::lower(self.place_kind.unwrap_or(RefKind::Prop).label()))).clicked() {
                    p.asks.push(Ask::New(self.place_kind.unwrap_or(RefKind::Prop)));
                }
                ui.weak("The asset library (in the Project browser, under Game) has ready-made ones.");
            } else if !f.is_empty() && !KINDS.iter().filter(|(k, _)| self.place_kind.is_none_or(|x| x == *k)).any(|(k, _)| p.lists.iter().find(|(x, _)| x == k).is_some_and(|(_, l)| l.iter().any(|(id, label)| id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)))) {
                ui.weak("Nothing fits what is typed.");
            }
            for (kind, title) in KINDS {
                if self.place_kind.is_some_and(|k| k != kind) {
                    continue;
                }
                let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == kind) else { continue };
                let rows: Vec<&(String, String)> = list.iter().filter(|(id, label)| f.is_empty() || id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)).collect();
                if rows.is_empty() {
                    continue;
                }
                if self.place_kind.is_none() {
                    ui.weak(title);
                }
                for (id, label) in rows {
                    let armed = self.place.as_ref().is_some_and(|(k, i)| *k == kind && i == id);
                    let r = ui
                        .horizontal(|ui| {
                            if let (Some(rs), true) = (p.rs, crate::thumbs::has_pictures(kind)) {
                                crate::thumbs::boxed(ui, 30.0, || p.thumbs.of(p.ws, rs, kind, id));
                            }
                            ui.add(egui::Button::selectable(armed, if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(format!("{} · {id}", kind.label()))
                        })
                        .inner;
                    if r.clicked() {
                        pick = Some((kind, id.clone()));
                    }
                    if r.double_clicked() {
                        p.asks.push(Ask::OpenDef(kind, id.clone()));
                    }
                }
            }
        });
        if let Some(pick) = pick {
            self.place = Some(pick);
            self.place_turn = 0;
            self.place_angle = 0;
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use crate::mapview::ui_tests::village;
    use gfx::prelude::vec2;
    use crate::buildtool::BuildMode;

    #[test]
    fn the_tools_offer_what_they_place() {
        let mut h = village("tools");
        h.run();
        // Zones: every kind the engine has, by name.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Zones").click();
        h.run();
        for kind in ["Spawn", "Portal", "Trigger", "Spawner", "Transition", "Fishing spot", "Ambience", "Encounter", "Drop", "Trap"] {
            assert!(h.query_all_by_label(kind).next().is_some(), "no zone kind \"{kind}\"");
        }
        h.get_by_label("Encounter").click();
        h.run();
        assert_eq!(h.state().view.zone_kind, "Encounter");
        // (A round zone: the shape above the kinds.)
        assert!(!h.state().view.zone_round);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Round").click();
        h.run();
        assert!(h.state().view.zone_round);
        // Place: the list is searched, and a click arms what the map's clicks put down.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Place").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search what to place");
        search.focus();
        search.type_text("town guard");
        h.run();
        assert!(h.query_all_by_label("Villager").next().is_none(), "the list is searched");
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Town Guard").click();
        h.run();
        assert_eq!(h.state().view.place, Some((RefKind::Character, "guard".to_string())));
        // Terrain: the materials, and a pick.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain").click();
        h.run();
        assert!(h.query_all_by_label("Erase (no ground)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Cobblestone").click();
        h.run();
        assert_eq!(h.state().view.material.as_deref(), Some("cobblestone"));
        // The round shapes: Circle as a ring, then Smooth.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Circle").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Ring").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Circle);
        assert!(h.state().view.ground_ring);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Smooth").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Smooth);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Terrain tool's *Water's way*: no material list, a body of water picked, then its way set
    /// by the panel's buttons (downstream south, then still, then its own way again).
    #[test]
    fn the_water_s_way_is_set_by_the_terrain_tool() {
        use rustpg_engine::map::WaterFlow;
        let mut h = village("water-way");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Terrain").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Water's way").click();
        h.run();
        assert_eq!(h.state().view.ground_mode, GroundMode::Water);
        assert!(h.query_all_by_label("Erase (no ground)").next().is_none(), "no materials: a way needs none");
        assert!(h.query_all_by_label("Click a body of water on the map.").next().is_some());
        // A point in the village's water (its first water cell in the map's order).
        let at = {
            let ws = &h.state().ws;
            let map = &ws.doc.as_ref().unwrap().map;
            let (w, hh) = map.ground.size();
            let water = |v: u8| map.material_of(v).and_then(|id| ws.project.db.material(id)).is_some_and(|d| d.water.is_some());
            let c = rustpg_engine::ground::CELL as f32;
            (0..hh as i32).flat_map(|y| (0..w as i32).map(move |x| (x, y))).find(|&(x, y)| water(map.ground.get(x, y))).map(|(x, y)| vec2((x as f32 + 0.5) * c, (y as f32 + 0.5) * c)).expect("the village has water")
        };
        h.state_mut().view.water_at = Some(at);
        h.run();
        h.get_by_label("Runs south").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(Some(WaterFlow::Toward(180.0))));
        assert!(h.query_all_by_label("This water runs toward 180 degrees (south)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Still").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(Some(WaterFlow::Still)));
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Its own way").click();
        h.run();
        assert_eq!(h.state().ws.water_way_at(at), Some(None));
        assert!(h.state().ws.status.0.contains("finds its own way"), "{}", h.state().ws.status.0);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_build_tool_offers_walls_looks_and_doors_and_builds_a_marked_roof() {
        let mut h = village("build");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Build").click();
        h.run();
        // It starts with the first wall, building, door and window there are, so a drag builds.
        let b = &h.state().view.build;
        assert_eq!((b.mode, b.wall.as_str()), (BuildMode::Walls, "stone_wall"));
        assert!(!b.style.is_empty() && !b.door.is_empty() && !b.window.is_empty());
        // Walls: the wall props (not the pieces a set turns for its sides); a click picks one.
        assert!(h.query_all_by_label("Plaster panel (thin)").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Timber frame").click();
        h.run();
        assert_eq!(h.state().view.build.wall, "timber_frame");
        // House: the buildings to build like.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "House").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Stone house").click();
        h.run();
        assert_eq!(h.state().view.build.style, "house_stone");
        // Doors: what a click puts in.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Doors").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "A window").click();
        h.run();
        assert_eq!(h.state().view.build.put, build::Put::Window);
        // Roof: tiles marked by hand get their roof with Build roof, one step with its props.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Roof").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Paint tiles").click();
        h.run();
        assert!(h.query_all_by_label("0 tiles marked").next().is_some());
        let (decor, props) = (h.state().ws.doc.as_ref().unwrap().map.decor.len(), h.state().ws.project.db.props.len());
        h.state_mut().view.build.cells = [(40, 30), (41, 30), (41, 31)].into();
        h.run();
        assert!(h.query_all_by_label("3 tiles marked").next().is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Build roof").click();
        h.run();
        h.run();
        let s = h.state();
        assert!(s.view.build.cells.is_empty());
        assert_eq!((s.ws.doc.as_ref().unwrap().map.decor.len(), s.ws.project.db.props.len()), (decor + 2, props + 2));
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Build a roof over 3 tiles");
        assert!(s.ws.project.db.props.last().unwrap().id.starts_with("house_stone_roof_"));
        // One undo takes the roof and its props away.
        h.state_mut().ws.undo().unwrap();
        let s = h.state();
        assert_eq!((s.ws.doc.as_ref().unwrap().map.decor.len(), s.ws.project.db.props.len()), (decor, props));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
