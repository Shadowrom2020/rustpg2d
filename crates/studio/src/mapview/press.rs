//! What a press on the map does with the tools that make something: placing, building, painting the ground, a water's way,
//! a zone or a transition drawn.

use editor_core::mapedit::{entity_kind, Snap};
use editor_core::schema::{self, Shape};
use editor_core::workspace::Selection;
use editor_core::{build, Workspace};
use gfx::prelude::Vec2;
use rustpg_engine::map::ZoneKind;
use rustpg_engine::refactor::RefKind;

use crate::buildtool::{BuildMode, RoofDraw};
use super::panels::water_way_said;
use super::{Drag, GroundMode, MapView, Parts};

impl MapView {
    /// The Place tool's press: what is picked is put down.
    pub(super) fn place_press(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32), at: Vec2) {
        self.sel.clear();
        let Some((kind, id)) = self.place.clone() else {
            p.ws.set_status("Pick what to place in the list on the left first");
            return;
        };
        if kind == RefKind::Prop && self.place_along {
            // (Put down when the button goes up: the line's pieces are shown meanwhile.)
            self.drag = Some(Drag::Along { from: self.along_end(p.ws, world), at });
            return;
        }
        let r = match kind {
            RefKind::Structure => p.ws.place_structure(&id, tile).map(|made| self.sel = made.into_iter().map(Selection::Entity).collect()),
            RefKind::Scatter => {
                let Some(before) = p.ws.snap_map() else { return };
                self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                p.ws.scatter(&id, world, self.scatter_size, self.seed);
                self.drag = Some(Drag::Scatter { last: world, before });
                Ok(())
            }
            RefKind::Prop if !p.ws.prop_acts(&id) => {
                if p.ws.project.db.prop(&id).is_some_and(|d| d.snap > 0 && !build::hangs_on_wall(d)) {
                    // (On its own grid: a drag makes a row, put down when the button goes up.)
                    self.drag = Some(Drag::Row { from: world });
                    Ok(())
                } else {
                    self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let flip = self.place_flip && (self.seed >> 33) & 1 == 1;
                    // (Where it goes is the workspace's to say: a window onto the wall piece there.)
                    let at = match Snap::of_keys(self.shift, self.ctrl) {
                        Snap::Own => world,
                        snap => p.ws.scenery_spot_with(&id, world, snap),
                    };
                    p.ws.place_scenery_angled(&id, at, self.place_layer, flip, self.place_turn, self.place_angle).map(|d| self.sel = vec![Selection::Scenery(d)])
                }
            }
            _ => match entity_kind(kind) {
                Some(ek) => {
                    // (A wall torch onto the wall there, turned to its face.)
                    p.ws.place_entity_angled(ek, &id, world, Snap::of_keys(self.shift, self.ctrl), self.place_turn, self.place_angle).map(|uid| self.sel = vec![Selection::Entity(uid)])
                }
                None => Err(format!("a {} isn't placed on a map", kind.name())),
            },
        };
        if let Err(e) = r {
            p.ws.set_status(e);
        }
    }

    /// The Build tool's press.
    pub(super) fn build_press(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32)) {
        self.sel.clear();
        self.build.defaults(&p.ws.project.db);
        let ts = p.ws.ts();
        match self.build.mode {
            BuildMode::Walls => {
                let Some(def) = p.ws.project.db.prop(&self.build.wall).filter(|d| build::is_wall(d)).cloned() else {
                    p.ws.set_status("Pick a wall in the list on the left first");
                    return;
                };
                let Some(before) = p.ws.snap_map() else { return };
                self.drag = Some(if self.shift {
                    Drag::Wall { last: None, from: world, before, pieces: 0 }
                } else {
                    let at = build::wall_point(&def, world, ts);
                    let pieces = p.ws.wall_to(&def.id, at, at);
                    Drag::Wall { last: Some(at), from: world, before, pieces }
                });
            }
            BuildMode::Room | BuildMode::House => self.drag = Some(Drag::BuildRect { from: world }),
            BuildMode::Roof => match self.build.roof_draw {
                RoofDraw::Rectangle => self.drag = Some(Drag::BuildRect { from: world }),
                RoofDraw::Paint => self.drag = Some(Drag::RoofPaint { clearing: self.build.cells.contains(&tile) }),
                RoofDraw::Fill => match p.ws.roof_fill(world) {
                    Ok(cells) => {
                        p.ws.set_status(format!("Marked {} tiles inside the walls: Build roof makes it", cells.len()));
                        self.build.cells.extend(cells);
                    }
                    Err(e) => p.ws.set_status(e),
                },
            },
            BuildMode::Doors => {
                let piece = match self.build.put {
                    build::Put::Door => &self.build.door,
                    build::Put::Window => &self.build.window,
                    build::Put::Gap => "",
                };
                let done = p.ws.put_opening(world, self.build.put, piece);
                p.ws.set_status(done.unwrap_or_else(|e| e));
            }
            BuildMode::Level => {
                let window = if self.build.level_up { self.build.room_window.clone() } else { String::new() };
                let done = p.ws.add_level(tile, self.build.level_up, &self.build.level_name, &window);
                if done.is_ok() {
                    self.build.level_name.clear();
                }
                p.ws.set_status(done.unwrap_or_else(|e| e));
            }
        }
    }

    /// The Build tool's right button: what was built is taken away again.
    pub(super) fn build_right(&mut self, p: &mut Parts, world: Vec2, tile: (i32, i32)) {
        let done = match self.build.mode {
            BuildMode::Walls | BuildMode::Room => p.ws.take_wall(world),
            BuildMode::Doors => p.ws.take_opening(world, &self.build.wall),
            BuildMode::Roof if self.build.roof_draw != RoofDraw::Rectangle => {
                self.build.cells.remove(&tile);
                return;
            }
            _ => return,
        };
        p.ws.set_status(done.unwrap_or_else(|e| e));
    }

    /// A water's way dragged from `from` to `to` (a drag shorter than half a tile is a click: it
    /// picks the body of water for the panel's buttons).
    pub(super) fn water_way_drawn(&mut self, p: &mut Parts, from: Vec2, to: Vec2) {
        use rustpg_engine::map::WaterFlow;
        if from.distance(to) >= p.ws.ts() * 0.5 {
            let r = p.ws.set_water_way(from, Some(WaterFlow::Toward(rustpg_engine::map::bearing(to - from))));
            if r.is_ok() {
                self.water_at = Some(from);
            }
            p.ws.set_status(r.unwrap_or_else(|e| e));
            return;
        }
        match p.ws.water_way_at(from) {
            None => {
                self.water_at = None;
                p.ws.set_status("There is no water there");
            }
            Some(way) => {
                self.water_at = Some(from);
                p.ws.set_status(water_way_said(way));
            }
        }
    }

    /// The roof over the tiles marked (*Build roof*, Enter).
    pub(super) fn build_marked(&mut self, p: &mut Parts) {
        let b = &self.build;
        match p.ws.build_roof(&b.cells, &b.style, b.roof, &b.wall) {
            Ok(msg) => {
                self.build.cells.clear();
                p.ws.set_status(msg);
            }
            Err(e) => p.ws.set_status(e),
        }
    }

    /// The Terrain tool's press.
    pub(super) fn terrain_press(&mut self, p: &mut Parts, world: Vec2) {
        // (Smoothing rounds whatever is painted: no material.)
        if self.ground_mode == GroundMode::Smooth {
            let changes = p.ws.ground_smooth(self.brush, world, world);
            self.drag = Some(Drag::Smooth { last: world, changes });
            return;
        }
        // (A water's way needs no material either.)
        if self.ground_mode == GroundMode::Water {
            self.drag = Some(Drag::WaterWay { from: world });
            return;
        }
        let Some(material) = self.material.clone() else {
            p.ws.set_status("Pick a material in the list on the left first");
            return;
        };
        let value = match p.ws.ground_value(if self.shift { "" } else { &material }) {
            Ok(v) => v,
            Err(e) => {
                p.ws.set_status(e);
                return;
            }
        };
        match self.ground_mode {
            GroundMode::Brush => {
                let cells = p.ws.ground_dab(self.brush, world, value);
                self.drag = Some(Drag::Ground { last: world, value, cells });
            }
            GroundMode::Line | GroundMode::Rect | GroundMode::Circle | GroundMode::Ellipse => self.drag = Some(Drag::GroundShape { from: world, value }),
            GroundMode::Smooth | GroundMode::Water => {}
            GroundMode::Fill => {
                let cells = p.ws.ground_fill(world, value);
                let n = p.ws.ground_commit(cells, value);
                p.ws.set_status(format!("Filled {n} cells"));
            }
        }
    }

    /// A transition zone was drawn: the first of a pair waits for its other side; the second,
    /// on another map, makes them each other's.
    pub(super) fn transition_drawn(&mut self, p: &mut Parts, name: &str, uid: u32) {
        let Some(zone) = p.ws.doc.as_ref().and_then(|d| d.map.zones.iter().find(|z| z.uid == uid)).filter(|z| matches!(&z.kind, ZoneKind::Transition { target_map, .. } if target_map.is_empty())).map(|z| z.name.clone()) else { return };
        match p.link.clone().filter(|(map, zone)| p.ws.transition_waits(map, zone)) {
            Some((other, there)) if other != name => {
                // (The zone's own step gets its name before the link's two.)
                p.ws.history_frame(None);
                match p.ws.link_transitions((&other, &there), (name, &zone)) {
                    Ok(()) => {
                        *p.link = None;
                        p.ws.set_status(format!("{name} and {other} are linked: walking into one side arrives beside the other"));
                    }
                    // (The side just drawn is the first one then.)
                    Err(e) => {
                        *p.link = Some((name.to_string(), zone));
                        p.ws.set_status(format!("{e}: the zone drawn here waits for its other side now"));
                    }
                }
            }
            _ => {
                *p.link = Some((name.to_string(), zone));
                p.ws.set_status("Now open the map of its other side: its Zones tool is ready there to drag the Transition");
            }
        }
    }

    /// The Zones tool's kind as a zone starts with it.
    pub(super) fn zone_of_kind(&self, ws: &Workspace) -> Result<ZoneKind, String> {
        let Some(Shape::Choice(variants)) = schema::zone().at("/kind").map(|n| n.shape()) else { return Err("zones have no kinds".into()) };
        let v = variants.iter().find(|v| v.name == self.zone_kind).ok_or_else(|| format!("\"{}\" is not a kind of zone", self.zone_kind))?;
        let mut kind: ZoneKind = serde_json::from_value(v.blank()).map_err(|e| e.to_string())?;
        // (What a blank one can't know: someone to spawn, and more than none of them.)
        if let ZoneKind::Spawner { character, count, .. } = &mut kind {
            *character = ws.project.db.characters.first().map(|c| c.id.clone()).unwrap_or_default();
            *count = (*count).max(1);
        }
        Ok(kind)
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::mapview::ui_tests::{tab, State};
    use crate::mapview::Tool;
    use eframe::egui;
    use egui_kittest::Harness;
    use gfx::prelude::vec2;
    use rustpg_engine::entity::EntityKind;
    use rustpg_engine::map::{CollisionOverride, Map};

    type H = Harness<'static, State>;
    type Tile = (f32, f32);

    /// An empty meadow of 40 x 30 tiles, all of it in view.
    fn meadow(test: &str) -> H {
        let mut h = tab(test, "meadow", |ws| _ = ws.run_line("map.new meadow 40 30 grass").unwrap());
        h.run();
        let ts = h.state().ws.ts();
        h.state_mut().view.look_at(vec2(20.0 * ts, 15.0 * ts), 0.6);
        h.run();
        h
    }

    /// The button pressed on tile `path[0]` (its middle), the pointer led along the others, let go on the last.
    fn drag(h: &mut H, path: &[Tile], button: egui::PointerButton, modifiers: egui::Modifiers) {
        let ts = h.state().ws.ts();
        let at = |h: &H, t: Tile| h.state().view.window_pos(ts, t.0, t.1);
        assert!(path.iter().all(|t| !h.state().view.outside(ts, t.0, t.1)), "{path:?} is in view");
        let mut pos = at(h, path[0]);
        h.event(egui::Event::ModifiersChanged(modifiers));
        h.hover_at(pos);
        h.run();
        h.event(egui::Event::PointerButton { pos, button, pressed: true, modifiers });
        h.run();
        for t in &path[1..] {
            let to = at(h, *t);
            for k in 1..=4 {
                h.hover_at(pos + (to - pos) * (k as f32 / 4.0));
                h.run();
            }
            pos = to;
        }
        h.event(egui::Event::PointerButton { pos, button, pressed: false, modifiers });
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run();
        h.run();
    }

    fn left(h: &mut H, path: &[Tile]) {
        drag(h, path, egui::PointerButton::Primary, egui::Modifiers::NONE);
    }

    fn map(h: &H) -> &Map {
        &h.state().ws.doc.as_ref().unwrap().map
    }

    /// The map as its file would be, what an undo has to bring back to the byte; but for the next number for a new thing, which
    /// only counts up (nothing gets the number of something undone).
    fn bytes(h: &H) -> Vec<u8> {
        let mut m = map(h).clone();
        m.next_uid = 0;
        rustpg_engine::map::io::encode(&m).unwrap()
    }

    /// `press` changes the map in ONE step of the history, called `label`: one undo has the map of before, one redo that of after.
    fn one_step(h: &mut H, label: &str, press: impl FnOnce(&mut H)) {
        h.state_mut().ws.history_frame(None);
        let before = bytes(h);
        press(h);
        h.state_mut().ws.history_frame(None);
        let after = bytes(h);
        assert!(before != after, "{label}: nothing changed ({})", h.state().ws.status.0);
        let undone = h.state_mut().ws.undo().unwrap_or_else(|| panic!("{label}: nothing to undo"));
        assert!(undone.starts_with(&format!("Undid: {label}")), "{undone}, wanted {label}");
        assert!(bytes(h) == before, "{label}: one undo takes all of it back");
        h.state_mut().ws.redo().unwrap_or_else(|| panic!("{label}: nothing to redo"));
        assert!(bytes(h) == after, "{label}: and one redo brings it again");
    }

    /// `press` changes nothing and says why.
    fn refused(h: &mut H, why: &str, press: impl FnOnce(&mut H)) {
        let before = bytes(h);
        press(h);
        assert!(bytes(h) == before, "{why}: the map changed");
        assert!(h.state().ws.status.0.contains(why), "{}, wanted {why}", h.state().ws.status.0);
    }

    fn done(h: H) {
        let dir = h.state().dir.clone();
        drop(h);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_place_tool_puts_down_what_is_picked() {
        let mut h = meadow("press-place");
        h.state_mut().view.tool = Tool::Place;
        h.run();
        refused(&mut h, "Pick what to place", |h| left(h, &[(10.0, 10.0)]));
        // Someone, something with states, an item: each stands on the tile clicked and is selected.
        for (kind, id, of, x) in [(RefKind::Character, "guard", EntityKind::Character, 8), (RefKind::Prop, "chest", EntityKind::Prop, 10), (RefKind::Item, "apple", EntityKind::Item, 12)] {
            h.state_mut().view.place = Some((kind, id.into()));
            one_step(&mut h, "Place", |h| left(h, &[(x as f32, 10.0)]));
            let e = map(&h).entities.last().unwrap().clone();
            let ts = h.state().ws.ts();
            assert_eq!((e.kind, e.def.as_str(), (e.x / ts) as i32, (e.y / ts) as i32), (of, id, x, 10));
            // (The step was undone and done again: the selection is the workspace's to keep.)
            left(&mut h, &[(x as f32, 13.0)]);
            let uid = map(&h).entities.last().unwrap().uid;
            assert_eq!(h.state().view.sel, vec![Selection::Entity(uid)]);
        }
        // Scenery on a grid of its own: a click puts one piece, a drag a row of them, one step.
        let fence = h.state().ws.project.db.props.iter().find(|d| d.snap > 0 && !build::hangs_on_wall(d) && !h.state().ws.prop_acts(&d.id)).map(|d| d.id.clone()).expect("the example has scenery on a grid");
        h.state_mut().view.place = Some((RefKind::Prop, fence));
        one_step(&mut h, "Place", |h| left(h, &[(6.0, 20.0)]));
        assert_eq!(map(&h).decor.len(), 1);
        one_step(&mut h, "Place", |h| left(h, &[(10.0, 20.0), (18.0, 20.0)]));
        assert!(map(&h).decor.len() > 3, "a row: {}", map(&h).decor.len());
        // The scatter brush: all its dabs along a stroke are one step.
        let n = map(&h).decor.len() + map(&h).entities.len();
        h.state_mut().view.place = Some((RefKind::Scatter, "forest".into()));
        one_step(&mut h, "Scatter", |h| left(h, &[(24.0, 8.0), (32.0, 8.0), (32.0, 14.0)]));
        assert!(map(&h).decor.len() + map(&h).entities.len() > n + 2);
        // The right button lets go of it.
        drag(&mut h, &[(20.0, 24.0)], egui::PointerButton::Secondary, egui::Modifiers::NONE);
        assert_eq!(h.state().view.place, None);
        done(h);
    }

    #[test]
    fn the_terrain_tool_paints_in_every_way() {
        let mut h = meadow("press-terrain");
        h.state_mut().view.tool = Tool::Terrain;
        h.run();
        refused(&mut h, "Pick a material", |h| left(h, &[(10.0, 10.0)]));
        let ts = h.state().ws.ts();
        let at = |h: &H, x: f32, y: f32| h.state().ws.ground_at(vec2((x + 0.5) * ts, (y + 0.5) * ts)).unwrap_or_default();
        let dirt = h.state().ws.project.db.materials.iter().map(|m| m.id.clone()).find(|m| m.contains("dirt") || m.contains("path")).expect("a material of a path");
        h.state_mut().view.material = Some(dirt.clone());
        // What each way fills between the two corners dragged: a tile that must have it, one that mustn't.
        for (mode, path, has, not) in [
            (GroundMode::Brush, vec![(4.0, 4.0), (10.0, 4.0)], (7.0, 4.0), (7.0, 7.0)),
            (GroundMode::Line, vec![(4.0, 8.0), (12.0, 12.0)], (8.0, 10.0), (12.0, 8.0)),
            (GroundMode::Rect, vec![(16.0, 4.0), (22.0, 9.0)], (17.0, 8.0), (23.0, 10.0)),
            (GroundMode::Circle, vec![(28.0, 7.0), (31.0, 7.0)], (30.0, 7.0), (31.0, 10.0)),
            (GroundMode::Ellipse, vec![(10.0, 20.0), (15.0, 22.0)], (13.0, 20.0), (15.0, 22.0)),
        ] {
            h.state_mut().view.ground_mode = mode;
            assert_ne!(at(&h, has.0, has.1), dirt);
            one_step(&mut h, "", |h| left(h, &path));
            assert_eq!(at(&h, has.0, has.1), dirt, "{mode:?} at {has:?}");
            assert_ne!(at(&h, not.0, not.1), dirt, "{mode:?} at {not:?}");
        }
        // The rectangle's corners rounded under the brush; Shift erases; the right button picks what lies there.
        h.state_mut().view.ground_mode = GroundMode::Smooth;
        h.state_mut().view.brush.size = ts * 1.5;
        one_step(&mut h, "Smooth the ground", |h| left(h, &[(22.0, 9.0), (22.0, 8.0)]));
        h.state_mut().view.ground_mode = GroundMode::Brush;
        one_step(&mut h, "", |h| drag(h, &[(18.0, 6.0), (19.0, 6.0)], egui::PointerButton::Primary, egui::Modifiers::SHIFT));
        assert_ne!(at(&h, 18.0, 6.0), dirt);
        drag(&mut h, &[(30.0, 25.0)], egui::PointerButton::Secondary, egui::Modifiers::NONE);
        assert_eq!(h.state().view.material.as_deref(), Some("grass"));
        // Filled: the whole patch the click is in, no further.
        h.state_mut().view.material = Some("water".into());
        h.state_mut().view.ground_mode = GroundMode::Fill;
        one_step(&mut h, "", |h| left(h, &[(10.0, 20.0)]));
        assert_eq!((at(&h, 13.0, 20.0).as_str(), at(&h, 30.0, 7.0), at(&h, 30.0, 25.0).as_str()), ("water", dirt, "grass"));
        // The way of that water: nothing on dry land, a drag along it, a click that asks.
        h.state_mut().view.ground_mode = GroundMode::Water;
        refused(&mut h, "no water there", |h| left(h, &[(30.0, 25.0)]));
        one_step(&mut h, "", |h| left(h, &[(8.0, 20.0), (12.0, 20.0)]));
        let way = h.state().ws.water_way_at(vec2(10.5 * ts, 20.5 * ts));
        assert!(matches!(way, Some(Some(rustpg_engine::map::WaterFlow::Toward(_)))), "{way:?}");
        left(&mut h, &[(10.0, 20.0)]);
        assert!(h.state().view.water_at.is_some());
        done(h);
    }

    #[test]
    fn the_build_tool_builds_and_takes_away() {
        let mut h = meadow("press-build");
        h.state_mut().view.tool = Tool::Build;
        h.run();
        // A wall along the drag, one step; the right button takes one of its pieces.
        one_step(&mut h, "Build", |h| left(h, &[(5.0, 5.0), (12.0, 5.0)]));
        let walls = map(&h).decor.len();
        assert!(walls >= 4, "{walls} pieces");
        // (With Shift: the straight line between the two ends, put down when the button goes up.)
        one_step(&mut h, "Build", |h| drag(h, &[(5.0, 9.0), (12.0, 9.0)], egui::PointerButton::Primary, egui::Modifiers::SHIFT));
        let more = map(&h).decor.len();
        assert!(more >= walls * 2 - 2, "{walls} and {more}");
        // A room, a house: rectangles; a click alone asks for one.
        h.state_mut().view.build.mode = BuildMode::Room;
        refused(&mut h, "Drag a rectangle", |h| left(h, &[(20.0, 5.0)]));
        h.state_mut().view.build.all_sides = true;
        // (Closed: a doorway would leave the room open, and a roof's click says so.)
        h.state_mut().view.build.room_door = build::NO_DOOR.into();
        one_step(&mut h, "Build", |h| left(h, &[(18.0, 4.0), (24.0, 9.0)]));
        let room = map(&h).decor.len();
        assert!(room >= more + 16, "four walls: {more} and {room}");
        // Its roof: the tiles inside the walls marked by a click, painted ones added and taken out, then built as one step.
        h.state_mut().view.build.mode = BuildMode::Roof;
        h.state_mut().view.build.roof_draw = RoofDraw::Fill;
        refused(&mut h, "", |h| left(h, &[(34.0, 25.0)]));
        assert!(h.state().view.build.cells.is_empty(), "no walls round it: {}", h.state().ws.status.0);
        left(&mut h, &[(21.0, 7.0)]);
        let cells = h.state().view.build.cells.len();
        assert!(cells >= 12 && h.state().view.build.cells.contains(&(21, 7)), "{cells}: {}", h.state().ws.status.0);
        h.state_mut().view.build.roof_draw = RoofDraw::Paint;
        left(&mut h, &[(30.0, 20.0), (32.0, 20.0)]);
        assert_eq!(h.state().view.build.cells.len(), cells + 3);
        drag(&mut h, &[(30.0, 20.0)], egui::PointerButton::Secondary, egui::Modifiers::NONE);
        left(&mut h, &[(31.0, 20.0), (32.0, 20.0)]);
        assert_eq!(h.state().view.build.cells.len(), cells, "painted over marked ones: they are taken out");
        one_step(&mut h, "Build a roof over", |h| {
            h.state_mut().view.build.make = true;
            h.run();
            h.run();
        });
        assert!(h.state().view.build.cells.is_empty());
        // A house, then a door and a window put into it and the door taken out again.
        h.state_mut().view.build.mode = BuildMode::House;
        one_step(&mut h, "Build", |h| left(h, &[(6.0, 16.0), (12.0, 21.0)]));
        h.state_mut().view.build.mode = BuildMode::Doors;
        refused(&mut h, "", |h| left(h, &[(34.0, 25.0)]));
        // (The wall of the first step, between two of its ends.)
        h.state_mut().view.build.put = build::Put::Gap;
        let n = map(&h).decor.len();
        one_step(&mut h, "", |h| left(h, &[(8.0, 5.0)]));
        assert_eq!(map(&h).decor.len(), n - 1, "{}", h.state().ws.status.0);
        h.state_mut().view.build.mode = BuildMode::Walls;
        one_step(&mut h, "", |h| drag(h, &[(10.0, 9.0)], egui::PointerButton::Secondary, egui::Modifiers::NONE));
        assert_eq!(map(&h).decor.len(), n - 2, "{}", h.state().ws.status.0);
        done(h);
    }

    #[test]
    fn zones_and_collision_are_drawn_and_transitions_joined() {
        let mut h = meadow("press-zones");
        h.state_mut().view.tool = Tool::Zones;
        h.run();
        for (kind, x) in [("Trigger", 4.0), ("Spawner", 10.0), ("FishingSpot", 16.0)] {
            h.state_mut().view.zone_kind = kind.into();
            one_step(&mut h, "", |h| left(h, &[(x, 4.0), (x + 3.0, 6.0)]));
            let z = map(&h).zones.last().unwrap();
            assert_eq!((z.x, z.y, z.w, z.h), (x as u32, 4, 4, 3), "{kind}");
        }
        assert!(matches!(&map(&h).zones[map(&h).zones.len() - 2].kind, ZoneKind::Spawner { character, count, .. } if !character.is_empty() && *count > 0));
        h.state_mut().view.zone_kind = "NoSuch".into();
        refused(&mut h, "is not a kind of zone", |h| left(h, &[(24.0, 4.0), (26.0, 6.0)]));
        // A transition waits for its other side; drawn on the other map, the two lead to each other.
        h.state_mut().view.zone_kind = "Transition".into();
        left(&mut h, &[(36.0, 10.0), (37.0, 14.0)]);
        let here = map(&h).zones.last().unwrap().name.clone();
        assert_eq!(h.state().link, Some(("meadow".to_string(), here.clone())));
        let dir = h.state().dir.clone();
        let there = {
            let s = h.state_mut();
            s.ws.run_line("map.new far_side 20 20 grass").unwrap();
            s.ws.history_frame(None);
            s.ws.open_map("far_side");
            let kind = s.view.zone_of_kind(&s.ws).unwrap();
            let uid = s.ws.add_zone_shaped(kind, (0, 8, 2, 4), rustpg_engine::map::ZoneShape::Rectangle).unwrap();
            let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
            s.view.transition_drawn(&mut parts, "far_side", uid);
            s.ws.doc.as_ref().unwrap().map.zones.iter().find(|z| z.uid == uid).unwrap().clone()
        };
        assert_eq!(h.state().link, None, "{}", h.state().ws.status.0);
        assert!(matches!(&there.kind, ZoneKind::Transition { target_map, target_zone, .. } if target_map == "meadow" && *target_zone == here), "{:?}", there.kind);
        h.state_mut().ws.open_map("meadow");
        let back = map(&h).zones.iter().find(|z| z.name == here).unwrap().kind.clone();
        assert!(matches!(&back, ZoneKind::Transition { target_map, target_zone, .. } if target_map == "far_side" && *target_zone == there.name), "{back:?}");

        // Collision: left blocks a line of tiles, right opens them, Shift gives them back to the ground.
        h.state_mut().view.tool = Tool::Collision;
        h.run();
        let shift = egui::Modifiers::SHIFT;
        for (button, mods, value) in [
            (egui::PointerButton::Primary, egui::Modifiers::NONE, CollisionOverride::Solid),
            (egui::PointerButton::Secondary, egui::Modifiers::NONE, CollisionOverride::Walkable),
            (egui::PointerButton::Primary, shift, CollisionOverride::Auto),
        ] {
            one_step(&mut h, "Paint collision", |h| drag(h, &[(20.0, 20.0), (24.0, 20.0)], button, mods));
            assert!((20..=24).all(|x| map(&h).collision_at(x, 20) == value), "{value:?}");
            assert_eq!(map(&h).collision_at(25, 20), CollisionOverride::Auto);
        }
        drop(h);
        let _ = std::fs::remove_dir_all(dir);
    }
}
