//! The Place tool's *Along a line*: a prop placed by a dragged line or by clicked corners, and the ghosts of what is about to be
//! placed.

use editor_core::Workspace;
use editor_core::mapedit::Snap;
use eframe::egui;
use gfx::prelude::Vec2;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::refactor::RefKind;

use crate::scene::Scene;
use super::{Drag, MapView, Parts, Tool};

impl MapView {
    /// The Place tool's *Along a line* for prop `id` (0.43): the switch and the spacing.
    pub(super) fn along_panel(&mut self, ui: &mut egui::Ui, ws: &Workspace, id: &str) {
        ui.checkbox(&mut self.place_along, "Along a line").on_hover_text("Drag from one end to the other, or click corner after corner and double click (or Enter) where the line ends: the prop is placed along the line, each piece turned so its long side follows it (cliff pieces, fences, hedges). A prop that keeps quarter turns (fences, hedges) runs along rows and columns. R turns the pieces further; Backspace takes the last corner back, Esc cancels. Shift: the corners free, else on half tiles");
        if !self.place_along {
            return;
        }
        let own = ws.project.db.prop(id).map_or(1.0, |d| editor_core::along::piece_length(d) / ws.ts());
        ui.horizontal(|ui| {
            let l = ui.label("Spacing");
            ui.add(egui::DragValue::new(&mut self.along_step).range(0.0..=32.0).speed(0.05).max_decimals(2).suffix(" tiles")).labelled_by(l.id).on_hover_text("How far apart the pieces stand at most; 0: each piece's own length (the long side of its hitbox)");
        });
        if self.along_step <= 0.0 {
            ui.weak(format!("0: each piece's own length, {own:.2} tiles"));
        }
    }

    /// The *Along a line* drag's two ends, as they are placed: on half tiles, or free with Shift.
    pub(super) fn along_end(&self, ws: &Workspace, world: Vec2) -> Vec2 {
        if self.shift {
            world.round()
        } else {
            let h = ws.ts() / 2.0;
            (world / h).round() * h
        }
    }

    /// The *Along a line* spacing in world pixels (`None`: each piece's own length).
    pub(super) fn along_step_px(&self, ws: &Workspace) -> Option<f32> {
        (self.along_step > 0.0).then(|| self.along_step * ws.ts())
    }

    /// Where the Place tool puts scenery prop `id` down with the pointer at `w` and how it is turned (quarters): as
    /// pressing would (a window onto the wall piece under the pointer, turned to its face).
    pub(super) fn scenery_ghost_spot(&self, ws: &Workspace, id: &str, w: Vec2) -> (Vec2, u8) {
        match Snap::of_keys(self.shift, self.ctrl) {
            Snap::Own => ws.scenery_place(id, w, self.place_turn),
            snap => (ws.scenery_spot_with(id, w, snap), self.place_turn),
        }
    }

    /// The props the Place tool is about to put down with the pointer where it is (one prop, or the pieces of *Along a
    /// line*), for the scene to draw with the map's own at their real angle ([`crate::scene::Ghost`]).
    pub(super) fn placing_ghosts<'a>(&self, scene: &Scene, ws: &'a Workspace) -> Vec<crate::scene::Ghost<'a>> {
        let (Some(w), Tool::Place) = (self.hover, self.tool) else { return Vec::new() };
        if matches!(self.drag, Some(Drag::Region { .. } | Drag::NewZone { .. })) {
            return Vec::new();
        }
        let db = &ws.project.db;
        let turned = |def: &rustpg_engine::defs::PropDef, degrees: i32| {
            let (t, a) = rustpg_engine::decor::split_degrees(degrees);
            if def.turns() {
                (rustpg_engine::decor::turn_facing(t), if def.turns_freely() { a as f32 } else { 0.0 })
            } else {
                (rustpg_engine::entity::Facing::Down, 0.0)
            }
        };
        match &self.place {
            Some((RefKind::Prop, id)) if self.place_along => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let from = match &self.drag {
                    Some(Drag::Along { from, .. }) => Some(*from),
                    _ => None,
                };
                let line = self.along_line(ws, id, from, self.along_end(ws, w));
                if !line.windows(2).any(|q| q[0].distance(q[1]) >= 1.0) {
                    return Vec::new();
                }
                let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
                ws.along_pieces(id, &line, self.along_step_px(ws), turn).map_or_else(
                    |_| Vec::new(),
                    |pieces| {
                        pieces
                            .iter()
                            .map(|piece| {
                                let (facing, angle) = turned(def, piece.degrees);
                                (def, facing, angle, piece.feet, 0.0)
                            })
                            .collect()
                    },
                )
            }
            Some((RefKind::Prop, id)) if !ws.prop_acts(id) => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let (at, turn) = self.scenery_ghost_spot(ws, id, w);
                let facing = rustpg_engine::decor::turn_facing(if def.turns() { turn } else { 0 });
                let angle = if def.turns_freely() { self.place_angle as f32 } else { 0.0 };
                // (On a pier or a bridge: standing on its top, as it will be drawn.)
                let on = if def.walk_on.is_some() { 0.0 } else { ws.doc.as_ref().map_or(0.0, |d| scene.decks(&d.map).height_at(rustpg_engine::decks::prop_middle(def, at, facing, false))) };
                vec![(def, facing, angle, at, on)]
            }
            Some((RefKind::Prop, id)) => {
                let Some(def) = db.prop(id) else { return Vec::new() };
                let (feet, facing) = ws.entity_place(EntityKind::Prop, id, w, Snap::of_keys(self.shift, self.ctrl), self.place_turn);
                let facing = facing.or_else(|| (def.turns() && self.place_turn > 0).then(|| rustpg_engine::decor::turn_facing(self.place_turn)));
                let angle = if def.turns_freely() { self.place_angle as f32 } else { 0.0 };
                let facing = if angle != 0.0 { facing.or(Some(rustpg_engine::entity::Facing::Down)) } else { facing };
                facing.map(|f| vec![(def, f, angle, feet, 0.0)]).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The prop *Along a line* places, when it is on with the Place tool.
    pub(super) fn along_prop(&self) -> Option<String> {
        match &self.place {
            Some((RefKind::Prop, id)) if self.place_along && self.tool == Tool::Place => Some(id.clone()),
            _ => None,
        }
    }

    /// The points of the line being made as they will be placed (world pixels): the corners clicked, then `from` (where a
    /// drag went down, when no corner is clicked yet) and the end at `to`; held to rows and columns for a prop that keeps
    /// quarter turns (`along::held`).
    pub(super) fn along_line(&self, ws: &Workspace, prop: &str, from: Option<Vec2>, to: Vec2) -> Vec<Vec2> {
        let mut points = self.along_corners.clone();
        if points.is_empty() {
            points.extend(from);
        }
        points.push(to);
        ws.along_held(prop, &points)
    }

    /// The button went up on an *Along a line* press at `from` (world, snapped): a drag (`click` false) without corners
    /// places the line from `from` to here at once; a click (or a drag while corners are set) sets the next corner here,
    /// and a double click or a click on the last corner again places the line through them all.
    pub(super) fn along_released(&mut self, p: &mut Parts, from: Vec2, world: Vec2, click: bool, double: bool) {
        let Some(prop) = self.along_prop() else { return };
        let to = self.along_end(p.ws, world);
        if !click && self.along_corners.is_empty() {
            // (As dragged: `place_along` holds it to a row or a column as the preview showed, and says so.)
            let line = [from, to];
            let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
            match p.ws.place_along(&prop, &line, self.along_step_px(p.ws), turn, None, self.place_layer) {
                Ok((placed, _)) => self.sel = placed,
                Err(e) => p.ws.set_status(e),
            }
            return;
        }
        let Some(&last) = self.along_corners.last() else {
            self.along_corners.push(to);
            p.ws.set_status("First corner: click the next ones; a double click (or Enter) where the line ends places it, Backspace takes the last corner back, Esc cancels");
            return;
        };
        // (The corners are kept as clicked: the line is held to rows and columns where it is drawn and placed, and the
        // sentence then says so.)
        let again = to.distance(last) < 1.0;
        if !again {
            self.along_corners.push(to);
        }
        if double || again {
            self.along_finish(p);
        } else {
            p.ws.set_status(format!("Corner {}: click the next one; a double click (or Enter) places the line, Backspace takes this corner back, Esc cancels", self.along_corners.len()));
        }
    }

    /// The corners clicked are placed as one line, one step of the history (a double click, Enter, `mapalong done`).
    pub(super) fn along_finish(&mut self, p: &mut Parts) {
        let corners = std::mem::take(&mut self.along_corners);
        let Some(prop) = self.along_prop() else { return };
        if corners.len() < 2 {
            p.ws.set_status("A line needs two corners at least: click where it starts, where it turns, and double click where it ends");
            return;
        }
        let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
        match p.ws.place_along(&prop, &corners, self.along_step_px(p.ws), turn, None, self.place_layer) {
            Ok((placed, _)) => self.sel = placed,
            Err(e) => p.ws.set_status(e),
        }
    }

    /// The script's `mapalong on|off [STEP]`: the Place tool's *Along a line* and its spacing in tiles (0: each piece's own length).
    /// `mapalong done|cancel|back`: the corners clicked placed as a line (as Enter), let go of (Esc), the last one taken back
    /// (Backspace).
    pub fn along_word(&mut self, args: &[String]) -> Result<(), String> {
        match args.first().map(String::as_str) {
            Some("on") => self.place_along = true,
            Some("off") => {
                self.place_along = false;
                self.along_corners.clear();
            }
            Some("done") => {
                self.along_done = true;
                return Ok(());
            }
            Some("cancel") => {
                self.along_corners.clear();
                return Ok(());
            }
            Some("back") => {
                self.along_corners.pop();
                return Ok(());
            }
            _ => return Err("mapalong on|off [STEP] | done | cancel | back".into()),
        }
        if let Some(w) = args.get(1) {
            self.along_step = w.parse::<f32>().map_err(|_| format!("{w} isn't a number of tiles"))?.max(0.0);
        }
        self.tool = Tool::Place;
        Ok(())
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::mapview::ui_tests::{State, village};
    use gfx::prelude::vec2;

    /// The Place tool's *Along a line* (0.43): switched on in the panel, a drag places the railing along the line as one
    /// step, each piece turned to it (the railing is long north to south: turned a quarter back on a line east).
    #[test]
    fn a_drag_places_a_prop_along_a_line() {
        let mut h = village("along");
        h.run();
        let ts = h.state().ws.ts();
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "pier_railing".into()));
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        assert!(h.state().view.status(&h.state().ws, "village").contains("along=off"));
        h.get_by_label("Along a line").click();
        h.run();
        assert!(h.state().view.status(&h.state().ws, "village").contains("along=on:own"), "{}", h.state().view.status(&h.state().ws, "village"));
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 40.0), h.state().view.window_pos(ts, 34.0, 40.0));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        assert_eq!(decor(&h).len(), before, "nothing placed while dragging");
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        let now = decor(&h);
        assert_eq!(now.len(), before + 4, "4 tiles of a railing 32 long: {}", h.state().ws.status.0);
        assert!(now[before..].iter().all(|d| d.degrees() == 270), "{:?}", &now[before..]);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        assert_eq!(h.state().view.sel.len(), 4, "the pieces stay selected");
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(decor(&h).len(), before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Along a line* with a prop that keeps quarter turns (the wooden fence): a slanted drag is held to the row it runs
    /// along most, in the preview while dragging and when placed (no staircase of pieces).
    #[test]
    fn a_slanted_drag_of_a_fence_is_held_to_a_row() {
        let mut h = village("along-held");
        h.run();
        let ts = h.state().ws.ts();
        assert!(h.state().ws.project.db.prop("wood_fence").is_some_and(editor_core::along::keeps_quarters));
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "wood_fence".into()));
        h.state_mut().view.place_along = true;
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 40.0), h.state().view.window_pos(ts, 35.0, 41.5));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        // The preview's line: from the start to the end held to the start's row.
        let s = h.state();
        let Some(Drag::Along { from, .. }) = s.view.drag.as_ref() else { panic!("dragging along a line") };
        let from = *from;
        let line = s.view.along_line(&s.ws, "wood_fence", Some(from), s.view.along_end(&s.ws, s.view.hover.unwrap()));
        assert_eq!(line.len(), 2);
        assert_eq!(line[1].y, line[0].y, "held to the row: {line:?}");
        assert!(line[1].x - line[0].x > 4.0 * ts, "{line:?}");
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        let now = decor(&h);
        assert!(now.len() > before, "placed: {}", h.state().ws.status.0);
        assert!(now[before..].iter().all(|d| d.y == now[before].y && d.degrees() % 90 == 0), "one row: {:?}", &now[before..]);
        assert!(h.state().ws.status.0.contains("held to rows and columns"), "{}", h.state().ws.status.0);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Along a line* by clicks: each click a corner (the status says how many), a click on the last corner again (as the
    /// second click of a double click) or Enter places the whole line as one step; Backspace takes the last corner back,
    /// Esc lets go of them all; a click is a press let go within a few pixels.
    #[test]
    fn clicks_set_the_corners_of_a_line() {
        let mut h = village("along-clicks");
        h.run();
        let ts = h.state().ws.ts();
        h.state_mut().view.tool = Tool::Place;
        h.state_mut().view.place = Some((RefKind::Prop, "pier_railing".into()));
        h.state_mut().view.place_along = true;
        h.state_mut().view.cam = Some((vec2(32.0 * ts, 40.0 * ts), 2.0));
        h.run();
        let click = |h: &mut Harness<'static, State>, x: f32, y: f32| {
            let at = h.state().view.window_pos(ts, x, y);
            h.hover_at(at);
            h.run();
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
            h.run();
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
            h.run();
            h.run();
        };
        let status = |h: &Harness<'static, State>| h.state().view.status(&h.state().ws, "village");
        let decor = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.decor.clone();
        let (before, steps) = (decor(&h).len(), h.state().ws.timeline.done.len());
        // Three corners: nothing placed yet, the status counts them.
        click(&mut h, 30.0, 38.0);
        click(&mut h, 34.0, 38.0);
        click(&mut h, 34.0, 41.0);
        assert!(status(&h).contains("along=on:own:corners3"), "{}", status(&h));
        assert_eq!(decor(&h).len(), before, "nothing placed before the line is finished");
        assert_eq!(h.state().ws.timeline.done.len(), steps);
        // Backspace takes the last back, a click sets another.
        h.key_press(egui::Key::Backspace);
        h.run();
        assert!(status(&h).contains(":corners2"), "{}", status(&h));
        click(&mut h, 34.0, 42.0);
        assert!(status(&h).contains(":corners3"), "{}", status(&h));
        // The last corner clicked again (a double click's second click): the whole line, one step, 4 + 4 pieces.
        click(&mut h, 34.0, 42.0);
        let now = decor(&h);
        assert_eq!(now.len(), before + 8, "{}", h.state().ws.status.0);
        assert_eq!(h.state().ws.timeline.done.len(), steps + 1, "one step");
        assert!(!status(&h).contains(":corners"), "{}", status(&h));
        assert_eq!(h.state().view.sel.len(), 8, "the pieces stay selected");
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(decor(&h).len(), before, "undone whole");
        // Esc lets go of the corners: nothing placed.
        click(&mut h, 30.0, 38.0);
        click(&mut h, 33.0, 38.0);
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(!status(&h).contains(":corners"), "{}", status(&h));
        assert_eq!(decor(&h).len(), before);
        assert_eq!(h.state().view.place, Some((RefKind::Prop, "pier_railing".into())), "the first Esc only lets go of the corners");
        // Enter places the corners set (two: one row of 3).
        click(&mut h, 30.0, 38.0);
        click(&mut h, 33.0, 38.0);
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        assert_eq!(decor(&h).len(), before + 3, "{}", h.state().ws.status.0);
        assert!(!status(&h).contains(":corners"));
        // A drag without corners still places at once.
        let (a, b) = (h.state().view.window_pos(ts, 30.0, 44.0), h.state().view.window_pos(ts, 32.0, 44.0));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        assert_eq!(decor(&h).len(), before + 3 + 2, "{}", h.state().ws.status.0);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
