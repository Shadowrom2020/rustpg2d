//! What is done with the selection: the menu's and the script's acts, turning, *Try it*.

use editor_core::workspace::Selection;
use editor_core::{build, Workspace};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::refactor::RefKind;

use super::{Ask, MapView, Parts, Tool};

/// The quarter turn after `turn` for what is about to be placed: a window that hangs on walls
/// goes from a north wall's (facing south) to a west wall's (facing east) and back.
fn next_turn(ws: &Workspace, place: Option<&(RefKind, String)>, turn: u8) -> u8 {
    match place {
        Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(build::hangs_on_wall) => {
            if turn == 3 {
                0
            } else {
                3
            }
        }
        _ => (turn + 1) % 4,
    }
}

impl MapView {
    /// *Try it*: asks for the game with the hero beside the thing (in the zone; for the map's
    /// own events where the view looks) and the event raised: event `at` alone, or (`None`) every
    /// event of the thing that waits for `on`, as the game raises it.
    pub fn try_event(&mut self, p: &mut Parts, whose: Selection, on: rustpg_engine::events::TriggerOn, at: Option<rustpg_engine::runtime::EventAt>) {
        use rustpg_engine::runtime::EventAt;
        let ts = p.ws.ts();
        let Some(doc) = p.ws.doc.as_ref() else { return };
        let map = &doc.map;
        let none = |_: RefKind, _: &str| None;
        let when = editor_core::events::trigger_summary(&serde_json::to_value(&on).unwrap_or_default(), &none);
        // (Raised by its name, every event of the owner that waits for it plays, its definition's
        // first. Said, so that what plays is no surprise.)
        let waiting = match whose {
            Selection::Entity(uid) => map.entity(uid).map_or(0, |e| e.triggers.iter().chain(p.ws.project.db.def_triggers(e.kind, &e.def)).filter(|t| t.on == on).count()),
            Selection::Zone(uid) => map.zones.iter().find(|z| z.uid == uid).map_or(0, |z| z.triggers.iter().filter(|t| t.on == on).count()),
            _ => map.triggers.iter().filter(|t| t.on == on).count(),
        };
        let more = match at {
            None if waiting > 1 => format!("; all {waiting} of its events that wait for it play, as in the game"),
            Some(EventAt::Definition(k)) => format!("; its definition's event {}", k + 1),
            _ => String::new(),
        };
        let (tile, what) = match whose {
            Selection::Entity(uid) => {
                let Some(tile) = editor_core::mapedit::beside(map, &p.ws.project.db, uid, ts) else { return };
                (tile, format!("when {when} ({})", p.ws.describe_object(whose)))
            }
            Selection::Zone(uid) => {
                let Some(z) = map.zones.iter().find(|z| z.uid == uid) else { return };
                (((z.x + z.w / 2) as i32, (z.y + z.h / 2) as i32), format!("when {when} (zone {})", z.name))
            }
            _ => {
                let c = self.center();
                (((c.x / ts).floor() as i32, (c.y / ts).floor() as i32), format!("when {when} ({})", map.name))
            }
        };
        p.asks.push(Ask::Try(tile, on, whose, at, format!("{what}{more}")));
    }

    /// R while placing (`step`: 15 or 1 degrees, negative with Shift): what turns freely turns
    /// that far, anything else a quarter (back with Shift).
    pub(super) fn turn_placing(&mut self, ws: &Workspace, step: i32) {
        let free = matches!(&self.place, Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(|d| d.turns_freely()));
        if free {
            let (t, a) = rustpg_engine::decor::split_degrees(rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle) + step);
            (self.place_turn, self.place_angle) = (t, a);
        } else if step < 0 && !matches!(&self.place, Some((RefKind::Prop, id)) if ws.project.db.prop(id).is_some_and(build::hangs_on_wall)) {
            self.place_turn = (self.place_turn + 3) % 4;
        } else {
            self.place_turn = next_turn(ws, self.place.as_ref(), self.place_turn);
        }
    }

    /// R on the selection (`step` as [`Self::turn_placing`]): each thing that turns freely turns
    /// `step` degrees, anything else a quarter (back with Shift); each one a step of the history.
    pub fn turn_selection(&mut self, p: &mut Parts, name: &str, step: i32) {
        p.ws.open_map(name);
        for k in 0..self.sel.len() {
            let s = self.sel[k];
            let r = match s {
                _ if p.ws.turns_freely(s) => p.ws.turn_by(s, step).map(|now| self.sel[k] = now),
                Selection::Entity(_) | Selection::Scenery(_) if step < 0 => p.ws.turn_by(s, -90).map(|now| self.sel[k] = now),
                Selection::Entity(uid) => p.ws.turn_entity(uid),
                Selection::Scenery(d) => p.ws.turn_scenery(d).map(|new| self.sel[k] = Selection::Scenery(new)),
                _ => Ok(()),
            };
            if let Err(e) = r {
                p.ws.set_status(e);
            }
        }
    }

    /// Something done with the selection: `delete`, `duplicate`, `turn`, `turnback`, `interactive`,
    /// `scenery`, `copy`, `cut`, `paste`, `row`, `column`, `route`, `hide`, `show`, `lock`,
    /// `unlock`.
    pub fn act(&mut self, p: &mut Parts, name: &str, what: &str) {
        p.ws.open_map(name);
        match what {
            "delete" => {
                let n = p.ws.delete_objects(&self.sel);
                if n > 0 {
                    p.ws.set_status(format!("Deleted {n}"));
                }
                self.sel.clear();
            }
            "duplicate" => {
                let made = p.ws.duplicate_objects(&self.sel);
                if !made.is_empty() {
                    self.sel = made;
                }
            }
            // (As R and Shift+R: a quarter, or 15 degrees for what turns freely.)
            "turn" => self.turn_selection(p, name, 15),
            "turnback" => self.turn_selection(p, name, -15),
            "interactive" => {
                if let [Selection::Scenery(d)] = self.sel.as_slice() {
                    match p.ws.make_interactive(*d) {
                        Ok(uid) => self.sel = vec![Selection::Entity(uid)],
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            "scenery" => {
                if let [Selection::Entity(uid)] = self.sel.as_slice() {
                    match p.ws.make_scenery(*uid) {
                        Ok(d) => self.sel = vec![Selection::Scenery(d)],
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            "copy" | "cut" => match p.ws.copy_objects(&self.sel) {
                Some(clip) => {
                    let (n, clip_size) = (clip.len(), clip.region_size());
                    p.ws.clip = Some(clip);
                    if what == "cut" {
                        p.ws.delete_objects(&self.sel);
                        self.sel.clear();
                    }
                    let done = if what == "cut" { "Cut" } else { "Copied" };
                    p.ws.set_status(match clip_size {
                        Some((w, h)) => format!("{done} a region of {w} x {h} tiles with its ground: Ctrl+V puts it down under the pointer, on this map or another"),
                        None => format!("{done} {n}: Ctrl+V puts {} down under the pointer, on this map or another", if n == 1 { "it" } else { "them" }),
                    });
                }
                None => p.ws.set_status("Select something to copy first"),
            },
            // (Under the pointer; from a menu: where the menu was opened.)
            "paste" | "paste here" => match p.ws.clip.clone() {
                Some(clip) => {
                    let ts = p.ws.ts();
                    let at = self.hover.filter(|_| what == "paste").map_or(if what == "paste" { let c = self.center(); ((c.x / ts).floor() as i32, (c.y / ts).floor() as i32) } else { self.menu_tile }, |w| ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32));
                    let made = p.ws.paste_objects(&clip, at);
                    if made.is_empty() {
                        p.ws.set_status("Nothing of it fits on the map there");
                    } else {
                        p.ws.set_status(match clip.region_size() {
                            Some((w, h)) => format!("Pasted a region of {w} x {h} tiles with its ground"),
                            None => format!("Pasted {}", made.len()),
                        });
                        self.sel = made;
                    }
                }
                None => p.ws.set_status("Nothing was copied yet (Ctrl+C on a selection)"),
            },
            "row" | "column" => self.sel = p.ws.align_objects(&self.sel, what == "row"),
            // (`try K`: event K of the selected thing alone, from 1; with nothing selected the
            // map's own. `try def K`: event K of the selected thing's definition.)
            what if what.starts_with("try") => {
                use rustpg_engine::runtime::EventAt;
                let word = what.trim_start_matches("try").trim();
                let (def, word) = match word.strip_prefix("def") {
                    Some(rest) if rest.is_empty() || rest.starts_with(' ') => (true, rest.trim()),
                    _ => (false, word),
                };
                let k = word.parse::<usize>().unwrap_or(1).max(1) - 1;
                let whose = self.sel.first().copied().unwrap_or(Selection::None);
                // (An event by its name, `try Interact`: every event waiting for it, its
                // definition's too, as the game raises it.)
                let named: Option<rustpg_engine::events::TriggerOn> = serde_json::from_value(serde_json::Value::String(word.to_string())).ok();
                let db = &p.ws.project.db;
                let one = p.ws.doc.as_ref().and_then(|d| match whose {
                    Selection::Entity(uid) if def => d.map.entity(uid).and_then(|e| db.def_triggers(e.kind, &e.def).get(k)).map(|t| t.on.clone()),
                    Selection::Entity(uid) => d.map.entity(uid).and_then(|e| e.triggers.get(k)).map(|t| t.on.clone()),
                    Selection::Zone(uid) => d.map.zones.iter().find(|z| z.uid == uid).and_then(|z| z.triggers.get(k)).map(|t| t.on.clone()),
                    _ => d.map.triggers.get(k).map(|t| t.on.clone()),
                });
                let at = if def { EventAt::Definition(k) } else { EventAt::Own(k) };
                match (named, one) {
                    (Some(on), _) => self.try_event(p, whose, on, None),
                    (None, Some(on)) => self.try_event(p, whose, on, Some(at)),
                    (None, None) if def => p.ws.set_status(format!("Its definition has no event {}", k + 1)),
                    (None, None) => p.ws.set_status(format!("It has no event {}", k + 1)),
                }
            }
            // The Outliner's eye and lock for what is selected (the creator's view only).
            "hide" | "show" | "lock" | "unlock" => {
                let (lock, on) = (matches!(what, "lock" | "unlock"), matches!(what, "hide" | "lock"));
                let n = p.ws.set_view_marks(name, &self.sel, lock, on);
                p.ws.set_status(match what {
                    "hide" => format!("Hidden: {n}"),
                    "show" => format!("Shown again: {n}"),
                    "lock" => format!("Locked: {n}"),
                    _ => format!("Unlocked: {n}"),
                });
            }
            // (The map's clicks add waypoints to the selected character's route, or stop doing so.)
            "route" => {
                self.route_edit = match (self.route_edit, self.sel.as_slice()) {
                    (None, [Selection::Entity(uid)]) => Some(*uid),
                    _ => None,
                };
                self.stops_edit = None;
                self.tool = Tool::Select;
            }
            // (The map's clicks add stops to the selected character's daily schedule, or stop doing so.)
            "stops" => {
                let character = |uid: u32| p.ws.doc.as_ref().and_then(|d| d.map.entity(uid)).is_some_and(|e| e.kind == EntityKind::Character);
                self.stops_edit = match (self.stops_edit, self.sel.as_slice()) {
                    (None, [Selection::Entity(uid)]) if character(*uid) => Some(*uid),
                    _ => None,
                };
                if self.stops_edit.is_some() {
                    p.ws.set_status("Click the map to add stops to the day; a bed, a chair or a bench is a stop there. Esc ends.");
                }
                self.route_edit = None;
                self.tool = Tool::Select;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::mapview::ui_tests::{State, village};
    use eframe::egui;

    #[test]
    fn several_things_are_put_in_a_row_copied_and_replaced() {
        let mut h = village("many");
        h.run();
        let uid = |h: &Harness<'static, State>, name: &str| h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == name).unwrap().uid;
        let (elder, mira) = (uid(&h, "elder"), uid(&h, "mira"));
        h.get_by_role_and_label(egui::accesskit::Role::Button, "elder").click();
        h.run();
        h.state_mut().view.sel.push(Selection::Entity(mira));
        h.run();
        // Two selected: in a row with the first.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "In a row").click();
        h.run();
        let y = |h: &Harness<'static, State>, uid: u32| h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().y;
        assert_eq!(y(&h, elder), y(&h, mira));
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Put in a row");
        // Copied and pasted: two more, selected, with names of their own.
        let entities = h.state().ws.doc.as_ref().unwrap().map.entities.len();
        {
            let s = h.state_mut();
            let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
            s.view.act(&mut parts, "village", "copy");
            s.view.act(&mut parts, "village", "paste");
        }
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.entities.len(), entities + 2);
        assert_eq!(s.view.sel.len(), 2);
        assert!(!s.view.sel.contains(&Selection::Entity(elder)));
        // One clipboard: what the view copied the command pastes too, and what the command made
        // is the view's selection then.
        let before = s.view.sel.clone();
        h.state_mut().ws.run_line("map.paste 20 20").unwrap();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.entities.len(), entities + 4);
        assert_eq!(s.view.sel.len(), 2);
        assert!(s.view.sel.iter().all(|x| !before.contains(x)), "{:?}", s.view.sel);
        h.state_mut().ws.undo();
        h.state_mut().view.sel = before;
        h.run();
        // One of them replaced by a guard, picked from the searched list.
        h.state_mut().view.sel.truncate(1);
        h.run();
        let Selection::Entity(copy) = h.state().view.sel[0] else { panic!() };
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Replace with…").click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search what to replace with");
        search.focus();
        search.type_text("town guard");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Town Guard").click();
        h.run();
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entity(copy).unwrap().def, "guard");
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Replace with Town Guard");
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entities.len(), entities);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
