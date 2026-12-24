//! What the pointer and the keys do on a map's tab: a frame's input (`input_frame`), the shortcuts (`keys`) and the right
//! button's menu.

use editor_core::build;
use editor_core::mapedit::{entity_kind, kind_ref, Brush, Snap};
use editor_core::workspace::Selection;
use eframe::egui;
use gfx::prelude::{vec2, Rect, Vec2};
use rustpg_engine::decor::Decor;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::map::{CollisionOverride, ZoneKind, ZoneShape};
use rustpg_engine::refactor::RefKind;

use crate::buildtool::BuildMode;
use super::{doc_of, Ask, Drag, GroundMode, MapView, Parts, Tool};

pub(super) fn rect_of(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)
}

/// The tiles from `a` to `b` (a painted line).
fn line(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    (0..=n).map(|k| (a.0 + ((b.0 - a.0) as f32 * k as f32 / n as f32).round() as i32, a.1 + ((b.1 - a.1) as f32 * k as f32 / n as f32).round() as i32)).collect()
}

impl MapView {
    pub(super) fn input_frame(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str, resp: &egui::Response) {
        let (rect, ppp, ts) = (self.rect, self.ppp, p.ws.ts());
        let over = resp.contains_pointer();
        let i = ui.input(|i| {
            let ptr = &i.pointer;
            (ptr.latest_pos(), ptr.primary_pressed(), ptr.primary_down(), ptr.primary_released(), ptr.secondary_pressed(), ptr.secondary_down(), ptr.button_pressed(egui::PointerButton::Middle), ptr.button_down(egui::PointerButton::Middle), i.modifiers, i.smooth_scroll_delta.y, i.key_down(egui::Key::Space), ptr.delta())
        });
        let (pos, pressed, down, released, rpressed, rdown, mpressed, mdown, mods, scroll, space, delta) = i;
        // (A drag of another window over this one, or a drop let go there: where its pointer is.)
        let pos = crate::dragref::elsewhere(ui.ctx()).or(pos);
        let at = pos.map(|q| vec2((q.x - rect.min.x) * ppp, (q.y - rect.min.y) * ppp));
        let look = self.look();
        // (Selecting and placing on a pier or a bridge: the point of its top under the pointer;
        // painting and zones: the ground's.)
        let decks = match self.tool {
            Tool::Select | Tool::Place => p.ws.doc.as_ref().filter(|d| d.map.name == name).map(|d| rustpg_engine::decks::Decks::of_placed(&d.map, &p.ws.project.db)),
            _ => None,
        };
        let world = at.map(|a| look.to_world(a)).map(|g| decks.as_ref().map_or(g, |d| d.seen_at(g)));
        self.hover = world.filter(|_| over || self.drag.is_some());
        let tile_of = |w: Vec2| ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
        if (pressed || rpressed || mpressed) && over {
            resp.request_focus();
            // The map pressed on is the one being worked on.
            p.ws.open_map(name);
        }
        let focused = resp.has_focus();
        if focused {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            self.keys(ui, p, name);
        }
        // *Along a line* by clicks: placed when asked (Enter, `mapalong done`); let go of when the tool or the prop is.
        if std::mem::take(&mut self.along_done) {
            self.along_finish(p);
        }
        if self.along_prop().is_none() {
            self.along_corners.clear();
        }

        // The wheel zooms around the pointer.
        if let (true, Some(w), Some((c, z))) = (over && scroll != 0.0, world, self.cam) {
            let new = (z * 1.15f32.powf((scroll / 50.0).clamp(-3.0, 3.0))).clamp(0.02, 16.0);
            self.cam = Some((w + (c - w) * (z / new), new));
        }
        // The middle button, or Space with the left one, moves the view.
        if over && (mpressed || (pressed && space)) {
            self.drag = Some(Drag::Pan);
        }
        if matches!(self.drag, Some(Drag::Pan)) {
            if !(mdown || down) {
                self.drag = None;
            } else if let Some((c, z)) = self.cam {
                self.cam = Some((c - look.pan(vec2(delta.x, delta.y) * ppp), z));
            }
            return;
        }
        let (Some(at), Some(world)) = (at, world) else { return };
        let tile = tile_of(world);
        let add = mods.shift || mods.command;
        // A definition dragged out of the Project browser is put down where it is let go; an
        // asset of the Library tab comes into the project first (with what it needs), the same step.
        // (Only what a map takes: anything else let go here, a folder or an event's row, is left alone.)
        let from_library = crate::dragref::released::<crate::librarypage::FromLibrary>(resp, |_| true).map(|d| (d.0, d.1.clone()));
        let from_project = || crate::dragref::released::<crate::dragref::Payload>(resp, |_| true).map(|d| (d.0, d.1.clone()));
        if let Some(dropped) = from_library.clone().or_else(from_project) {
            p.ws.open_map(name);
            if from_library.is_some() {
                if !editor_core::library::placeable(dropped.0) {
                    p.ws.set_status(format!("A {} isn't put on a map: drag it onto the Project browser to bring it in", dropped.0.label().to_lowercase()));
                    return;
                }
                if let Err(e) = p.ws.bring_from_library(dropped.0, &dropped.1, &format!("Place {} from the library", dropped.1)) {
                    p.ws.set_status(e);
                    return;
                }
            }
            let (kind, id) = (dropped.0, dropped.1.as_str());
            let r = match kind {
                RefKind::Structure => p.ws.place_structure(id, tile).map(|made| self.sel = made.into_iter().map(Selection::Entity).collect()),
                RefKind::Prop if !p.ws.prop_acts(id) => p.ws.place_scenery(id, world, None, false, 0).map(|d| self.sel = vec![Selection::Scenery(d)]),
                _ => match entity_kind(kind) {
                    Some(ek) => {
                        p.ws.place_entity_at(ek, id, world, mods.shift, 0).map(|uid| self.sel = vec![Selection::Entity(uid)])
                    }
                    None => Err(format!("a {} isn't placed on a map", kind.name())),
                },
            };
            if let Err(e) = r {
                p.ws.set_status(e);
            }
            return;
        }

        self.shift = mods.shift;
        self.ctrl = mods.command;
        if pressed && over {
            self.cycle = None;
            let Some(doc) = p.ws.doc.as_ref() else { return };
            // A corner of the selected zone.
            if let Some((uid, _, fixed)) = self.handles(p.ws, &doc.map).into_iter().find(|(_, h, _)| h.distance(at) <= 7.0 * ppp) {
                self.drag = p.ws.snap_map().map(|before| Drag::Resize { uid, fixed, before });
                return;
            }
            // A point of the selected character's day; while waypoints are added, a new one.
            if let ([Selection::Entity(uid)], Tool::Select) = (self.sel.as_slice(), self.tool) {
                let uid = *uid;
                let mid = |t: (i32, i32)| look.to_screen(vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts));
                if let Some((spot, _)) = p.ws.spots_of(uid).into_iter().find(|(_, t)| mid(*t).distance(at) <= 8.0 * ppp) {
                    self.drag = p.ws.snap_map().map(|before| Drag::Spot { uid, spot, before });
                    return;
                }
                if self.route_edit == Some(uid) {
                    match p.ws.add_waypoint(uid, tile) {
                        Ok(n) => p.ws.set_status(format!("Waypoint {n}: click on for more, Esc ends")),
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                if self.stops_edit == Some(uid) {
                    // (A bed, a chair or a bench under the pointer: the stop goes to it.)
                    let seat = self.things_at(p.ws, &doc.map, at).into_iter().find_map(|s| match s {
                        Selection::Entity(u) => doc.map.entity(u).filter(|e| e.kind == EntityKind::Prop && p.ws.project.db.prop(&e.def).is_some_and(|d| d.use_spot.is_some())).map(|e| e.uid),
                        _ => None,
                    });
                    match p.ws.add_stop(uid, tile, seat) {
                        Ok(said) => p.ws.set_status(format!("Added {}: click on for more, Esc ends", said.split_once(": ").map_or(said.as_str(), |s| s.1))),
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
            }
            // Alt+drag: a region of tiles, with whatever is on them (copied with its ground).
            if self.tool == Tool::Select && mods.alt {
                self.drag = Some(Drag::Region { from: tile });
                return;
            }
            match self.tool {
                Tool::Select | Tool::Zones => {
                    let stack = if self.tool == Tool::Zones { self.zones_at(p.ws, &doc.map, at) } else { self.things_at(p.ws, &doc.map, at) };
                    // A zone or a piece of scenery that isn't selected is picked by a click; a
                    // drag from it draws (a box, a new zone) as on empty ground, so that a house
                    // or a big zone isn't moved by a drag meant for something else.
                    let lone_zone = stack.first().copied().filter(|s| matches!(s, Selection::Zone(_) | Selection::Scenery(_)) && !self.sel.contains(s));
                    // (Ctrl or Shift on one already selected: a click takes it out, a drag moves the
                    // selection snapped by those keys.)
                    let toggle = stack.first().copied().filter(|f| add && self.sel.contains(f) && !matches!(f, Selection::Zone(_)));
                    match stack.first().copied().filter(|_| lone_zone.is_none() || add) {
                        Some(first) if add && toggle.is_none() => match self.sel.iter().position(|x| *x == first) {
                            Some(k) => drop(self.sel.remove(k)),
                            None => self.sel.push(first),
                        },
                        Some(first) => {
                            // A press on one of the selected moves them all; else the front one
                            // is selected (and a click without a drag goes on to what is behind).
                            let hit = stack.iter().copied().find(|s| self.sel.contains(s));
                            if hit.is_none() {
                                self.sel = vec![first];
                            } else if self.sel.len() == 1 && stack.len() > 1 && toggle.is_none() {
                                self.cycle = Some(stack.clone());
                            }
                            let lead = hit.unwrap_or(first);
                            let mut origs: Vec<(Selection, Vec2)> = self
                                .sel
                                .iter()
                                .filter_map(|s| match s {
                                    Selection::Entity(u) => doc.map.entity(*u).map(|e| (*s, vec2(e.x, e.y))),
                                    Selection::Zone(u) => doc.map.zones.iter().find(|z| z.uid == *u).map(|z| (*s, vec2(z.x as f32, z.y as f32))),
                                    Selection::Scenery(d) => Some((*s, vec2(d.x as f32, d.y as f32))),
                                    _ => None,
                                })
                                .collect();
                            let grab = match lead {
                                Selection::Entity(u) => doc.map.entity(u).map_or(Vec2::ZERO, |e| world - vec2(e.x, e.y)),
                                Selection::Scenery(d) => world - vec2(d.x as f32, d.y as f32),
                                _ => Vec2::ZERO,
                            };
                            // (The lead goes first: a single thing snaps to the grid by itself.)
                            origs.sort_by_key(|(s, _)| *s != lead);
                            self.drag = p.ws.snap_map().map(|before| Drag::Move { from: world, grab, origs, before, moved: false, toggle });
                        }
                        None if self.tool == Tool::Zones => self.drag = Some(Drag::NewZone { from: tile, at, pick: lone_zone }),
                        None => {
                            if !add {
                                self.sel.clear();
                            }
                            self.drag = Some(Drag::Box { from: at, pick: lone_zone });
                        }
                    }
                }
                Tool::Place => self.place_press(p, world, tile, at),
                Tool::Build => self.build_press(p, world, tile),
                Tool::Terrain => self.terrain_press(p, world),
                Tool::Collision => {
                    let value = if mods.shift { CollisionOverride::Auto } else { CollisionOverride::Solid } as u8;
                    if let Some(doc) = &mut p.ws.doc {
                        doc.begin_stroke();
                        doc.paint_collision(tile.0, tile.1, value);
                    }
                    self.drag = Some(Drag::Paint { last: tile, value });
                }
            }
        }
        // The Collision tool's right button opens tiles.
        if self.tool == Tool::Collision && self.drag.is_none() && rpressed && over {
            if let Some(doc) = &mut p.ws.doc {
                doc.begin_stroke();
                doc.paint_collision(tile.0, tile.1, CollisionOverride::Walkable as u8);
            }
            self.drag = Some(Drag::Paint { last: tile, value: CollisionOverride::Walkable as u8 });
        }
        // Right-click with the Place tool stops placing; with the Terrain tool it picks the
        // material under the pointer.
        if self.tool == Tool::Place && rpressed && over {
            self.place = None;
        }
        if self.tool == Tool::Build && rpressed && over {
            self.build_right(p, world, tile);
        }
        if let (Some(uid), true) = (self.route_edit, rpressed && over) {
            if !p.ws.remove_waypoint(uid) {
                p.ws.set_status("It has no waypoint left");
            }
        }
        if let (Some(uid), true) = (self.stops_edit, rpressed && over) {
            if !p.ws.remove_stop(uid) {
                p.ws.set_status("It has no stop left");
            }
        }
        if self.tool == Tool::Terrain && rpressed && over {
            match p.ws.ground_at(world) {
                Some(m) => {
                    p.ws.set_status(format!("Material: {m}"));
                    self.material = Some(m);
                }
                None => p.ws.set_status("No painted ground here"),
            }
        }

        let held = down || (rdown && matches!(self.drag, Some(Drag::Paint { .. })));
        match self.drag.take() {
            Some(Drag::Move { from, grab, mut origs, before, mut moved, toggle }) if held => {
                moved |= (look.to_screen(world) - look.to_screen(from)).length() >= 4.0 * ppp;
                if moved {
                    let d = (tile_of(world).0 - tile_of(from).0, tile_of(world).1 - tile_of(from).1);
                    // One thing alone snaps as it does when it is placed (0.42: a prop that doesn't keep
                    // to the grid and scenery go where they are dragged; Ctrl: on tiles, Ctrl+Shift:
                    // on half tiles, Shift: free).
                    let snap = Snap::of_keys(mods.shift, mods.command);
                    let snapped = match origs.as_slice() {
                        [(Selection::Entity(u), _)] => p.ws.doc.as_ref().and_then(|doc| doc.map.entity(*u)).map(|e| p.ws.snap_feet(e.kind, &e.def, world - grab, snap)),
                        [(Selection::Scenery(dec), _)] => {
                            let prop = p.ws.doc.as_ref().and_then(|doc| doc.map.decor_defs.get(dec.def as usize).cloned()).unwrap_or_default();
                            Some(match snap {
                                Snap::Own => p.ws.scenery_spot(&prop, world - grab + vec2(0.0, -0.5)),
                                other => p.ws.scenery_spot_with(&prop, world - grab, other),
                            })
                        }
                        _ => None,
                    };
                    // (Several things: by whole tiles, or to the pixel when they all go anywhere or
                    // Shift says so; half tiles with Ctrl+Shift.)
                    let free = |s: &Selection| p.ws.doc.as_ref().is_some_and(|doc| match s {
                        Selection::Entity(u) => doc.map.entity(*u).is_some_and(|e| e.kind == EntityKind::Prop && p.ws.project.db.prop(&e.def).is_some_and(|q| !q.keeps_grid())),
                        Selection::Scenery(dec) => doc.map.decor_defs.get(dec.def as usize).and_then(|id| p.ws.project.db.prop(id)).is_some_and(|q| q.snap == 0),
                        _ => false,
                    });
                    let step = match snap {
                        Snap::Free => Some(Vec2::ONE),
                        Snap::Own if origs.iter().all(|(s, _)| free(s)) => Some(Vec2::ONE),
                        Snap::Half => Some(Vec2::splat(ts / 2.0)),
                        _ => None,
                    };
                    let by = step.map_or(vec2(d.0 as f32, d.1 as f32) * ts, |q| ((world - from) / q).round() * q);
                    if let Some(doc) = &mut p.ws.doc {
                        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
                        for (s, orig) in origs.iter_mut() {
                            let to = snapped.unwrap_or(*orig + by);
                            let to = vec2(to.x.clamp(0.0, mw as f32 * ts), to.y.clamp(0.0, mh as f32 * ts));
                            match s {
                                Selection::Entity(u) => {
                                    if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == *u) {
                                        (e.x, e.y) = (to.x, to.y);
                                    }
                                }
                                Selection::Zone(u) => {
                                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == *u) {
                                        z.x = (orig.x as i32 + d.0).clamp(0, (mw - z.w as i32).max(0)) as u32;
                                        z.y = (orig.y as i32 + d.1).clamp(0, (mh - z.h as i32).max(0)) as u32;
                                    }
                                }
                                Selection::Scenery(cur) => {
                                    // (Scenery is told by what it is: the selection follows it.)
                                    let new = Decor { x: to.x as i32, y: to.y as i32, ..*cur };
                                    if let Some(x) = doc.map.decor.iter_mut().find(|x| **x == *cur) {
                                        *x = new;
                                        *cur = new;
                                    }
                                }
                                _ => {}
                            }
                        }
                        doc.overview.decor_stale = true;
                    }
                    self.sel = origs.iter().map(|o| o.0).collect();
                }
                self.drag = Some(Drag::Move { from, grab, origs, before, moved, toggle });
            }
            Some(Drag::Move { before, moved, origs, toggle, .. }) => {
                if let (false, Some(t)) = (moved, toggle) {
                    self.sel.retain(|s| *s != t);
                } else if moved {
                    let label = match origs.as_slice() {
                        [(one, _)] => format!("Move {}", p.ws.describe_object(*one)),
                        many => format!("Move {} things", many.len()),
                    };
                    p.ws.commit_map(*before, &label);
                } else if let Some(stack) = self.cycle.take() {
                    // A click on what was selected already: the next thing under the pointer.
                    let k = stack.iter().position(|s| self.sel.contains(s)).unwrap_or(0);
                    self.sel = vec![stack[(k + 1) % stack.len()]];
                }
            }
            Some(Drag::Resize { uid, fixed, before }) if held => {
                // (The corner under the pointer: the nearest tile line.)
                let corner = ((world.x / ts).round() as i32, (world.y / ts).round() as i32);
                if let Some(doc) = &mut p.ws.doc {
                    let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
                    let (x0, x1) = (corner.0.min(fixed.0).clamp(0, mw - 1), corner.0.max(fixed.0).clamp(1, mw));
                    let (y0, y1) = (corner.1.min(fixed.1).clamp(0, mh - 1), corner.1.max(fixed.1).clamp(1, mh));
                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
                        (z.x, z.y, z.w, z.h) = (x0 as u32, y0 as u32, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
                    }
                }
                self.drag = Some(Drag::Resize { uid, fixed, before });
            }
            Some(Drag::Resize { uid, before, .. }) => {
                let label = format!("Size zone {}", p.ws.describe_object(Selection::Zone(uid)));
                p.ws.commit_map(*before, &label);
            }
            Some(Drag::Box { from, pick }) if held => self.drag = Some(Drag::Box { from, pick }),
            Some(Drag::Box { from, pick }) => {
                if (at - from).length() < 4.0 * ppp {
                    if let Some(pick) = pick {
                        self.sel = vec![pick];
                    }
                } else {
                    let r = Rect::new(from.x.min(at.x), from.y.min(at.y), (from.x - at.x).abs(), (from.y - at.y).abs());
                    if let Some(doc) = p.ws.doc.as_ref() {
                        let mut found: Vec<Selection> = Vec::new();
                        if self.picks.things && self.layers[2] {
                            found.extend(doc.map.entities.iter().filter(|e| r.contains(look.to_screen(vec2(e.x, e.y)))).map(|e| Selection::Entity(e.uid)));
                        }
                        if self.picks.scenery && self.layers[1] {
                            found.extend(doc.map.decor.iter().filter(|d| r.contains(look.to_screen(vec2(d.x as f32, d.y as f32)))).map(|d| Selection::Scenery(*d)));
                        }
                        if self.opts.zones && self.picks.zones {
                            found.extend(doc.map.zones.iter().filter(|z| r.contains(look.to_screen(z.pixel_rect(ts).center()))).map(|z| Selection::Zone(z.uid)));
                        }
                        let (hidden, locked) = (p.ws.view_marks(name, false), p.ws.view_marks(name, true));
                        found.retain(|s| !hidden.has(&doc.map, s) && !locked.has(&doc.map, s));
                        for s in found {
                            if !self.sel.contains(&s) {
                                self.sel.push(s);
                            }
                        }
                    }
                }
            }
            Some(Drag::Region { from }) if held => self.drag = Some(Drag::Region { from }),
            Some(Drag::Region { from }) => {
                if let Some(doc) = p.ws.doc.as_ref() {
                    let (x, y, w, h) = rect_of(from, tile);
                    let (x0, y0) = (x.max(0), y.max(0));
                    let (x1, y1) = ((x + w).min(doc.map.width as i32), (y + h).min(doc.map.height as i32));
                    if x1 > x0 && y1 > y0 {
                        self.sel = vec![Selection::Region((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))];
                    }
                }
            }
            Some(Drag::NewZone { from, at: start, pick }) if held => self.drag = Some(Drag::NewZone { from, at: start, pick }),
            Some(Drag::NewZone { from, at: start, pick }) => match pick.filter(|_| (at - start).length() < 4.0 * ppp) {
                Some(pick) => self.sel = vec![pick],
                None => match self.zone_of_kind(p.ws).and_then(|kind| p.ws.add_zone_shaped(kind, rect_of(from, tile), if self.zone_round { ZoneShape::Round } else { ZoneShape::Rectangle })) {
                    Ok(uid) => {
                        self.sel = vec![Selection::Zone(uid)];
                        self.transition_drawn(p, name, uid);
                    }
                    Err(e) => p.ws.set_status(e),
                },
            },
            Some(Drag::Paint { last, value }) if held => {
                if tile != last {
                    if let Some(doc) = &mut p.ws.doc {
                        for t in line(last, tile).into_iter().skip(1) {
                            doc.paint_collision(t.0, t.1, value);
                        }
                    }
                }
                self.drag = Some(Drag::Paint { last: tile, value });
            }
            Some(Drag::Paint { .. }) => {
                if let Some(doc) = &mut p.ws.doc {
                    doc.end_stroke();
                }
                p.ws.begin("Paint collision");
            }
            Some(Drag::Ground { last, value, mut cells }) if held => {
                if world.distance(last) >= 1.0 {
                    cells.extend(p.ws.ground_stroke(self.brush, last, world, value));
                    self.drag = Some(Drag::Ground { last: world, value, cells });
                } else {
                    self.drag = Some(Drag::Ground { last, value, cells });
                }
            }
            Some(Drag::Ground { value, cells, .. }) => {
                p.ws.ground_commit(cells, value);
            }
            Some(Drag::GroundShape { from, value }) if held => self.drag = Some(Drag::GroundShape { from, value }),
            Some(Drag::WaterWay { from }) if held => self.drag = Some(Drag::WaterWay { from }),
            Some(Drag::WaterWay { from }) => self.water_way_drawn(p, from, world),
            Some(Drag::Smooth { last, mut changes }) if held => {
                if world.distance(last) >= 1.0 {
                    changes.extend(p.ws.ground_smooth(self.brush, last, world));
                    self.drag = Some(Drag::Smooth { last: world, changes });
                } else {
                    self.drag = Some(Drag::Smooth { last, changes });
                }
            }
            Some(Drag::Smooth { changes, .. }) => {
                let n = p.ws.ground_commit_changes(changes, "Smooth the ground");
                p.ws.set_status(if n == 0 { "Nothing to round there: no painted edge under the brush, or it is round already".to_string() } else { format!("Rounded {n} cells") });
            }
            Some(Drag::GroundShape { from, value }) => {
                let cells = match self.ground_mode {
                    GroundMode::Rect => p.ws.ground_rect(self.brush, from, world, value),
                    m if m.round() => {
                        let brush = Brush { snap: self.brush.snap || mods.command, ..self.brush };
                        p.ws.ground_ellipse(brush, from, world, m == GroundMode::Circle, self.ground_ring, value)
                    }
                    _ => p.ws.ground_line(self.brush, from, world, value),
                };
                let n = p.ws.ground_commit(cells, value);
                p.ws.set_status(format!("Painted {n} cells"));
            }
            Some(Drag::Along { from, at: start }) if held => self.drag = Some(Drag::Along { from, at: start }),
            Some(Drag::Along { from, at: start }) => {
                // (Let go within a few pixels of where it went down: a click, a corner of a line put down by clicks.)
                let click = (at - start).length() < 4.0 * ppp;
                self.along_released(p, from, world, click, resp.double_clicked());
            }
            Some(Drag::Row { from }) if held => self.drag = Some(Drag::Row { from }),
            Some(Drag::Row { from }) => {
                if let Some((RefKind::Prop, prop)) = self.place.clone() {
                    let r = if p.ws.scenery_spot(&prop, from) == p.ws.scenery_spot(&prop, world) {
                        p.ws.place_scenery(&prop, from, self.place_layer, false, self.place_turn).map(|d| self.sel = vec![Selection::Scenery(d)])
                    } else {
                        p.ws.place_row(&prop, from, world, self.place_layer).map(|n| p.ws.set_status(format!("Placed a row of {n}")))
                    };
                    if let Err(e) = r {
                        p.ws.set_status(e);
                    }
                }
            }
            Some(Drag::Scatter { last, before }) if held => {
                let mut last = last;
                if let (Some((RefKind::Scatter, set)), true) = (self.place.clone(), world.distance(last) >= self.scatter_size * 0.5) {
                    self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                    p.ws.scatter(&set, world, self.scatter_size, self.seed);
                    if let Some(doc) = &mut p.ws.doc {
                        doc.overview.decor_stale = true;
                    }
                    last = world;
                }
                self.drag = Some(Drag::Scatter { last, before });
            }
            Some(Drag::Scatter { before, .. }) => {
                let name = self.place.as_ref().and_then(|(_, id)| p.ws.project.db.scatter_set(id)).map_or_else(String::new, |s| if s.name.is_empty() { s.id.clone() } else { s.name.clone() });
                p.ws.commit_map(*before, &format!("Scatter {name}"));
            }
            Some(Drag::Wall { last, from, before, pieces }) => {
                // The wall goes on to where the pointer is; let go, it is one step.
                let wall = self.build.wall.clone();
                let (mut last, mut pieces) = (last, pieces);
                if let (Some(l), Some(def)) = (last, p.ws.project.db.prop(&wall)) {
                    let to = build::wall_point(def, world, ts);
                    if to != l {
                        pieces += p.ws.wall_to(&wall, l, to);
                        last = Some(to);
                    }
                }
                if held {
                    self.drag = Some(Drag::Wall { last, from, before, pieces });
                } else {
                    if last.is_none() {
                        pieces += p.ws.wall_line(&wall, from, world);
                    }
                    let what = p.ws.def_label(EntityKind::Prop, &wall);
                    // (With a door chosen: the new wall's middle piece becomes it.)
                    let door = if self.build.wall_door.is_empty() || pieces == 0 { None } else { p.ws.door_in_new_wall(before.decor(), &self.build.wall_door) };
                    let with = if door.is_some() { " with a door" } else { "" };
                    p.ws.commit_map(*before, &format!("Build {pieces} pieces of {what}{with}"));
                    p.ws.set_status(if pieces == 0 { format!("{what} stands there already") } else { format!("Built {pieces} pieces of {what}{with}") });
                }
            }
            Some(Drag::BuildRect { from }) if held => self.drag = Some(Drag::BuildRect { from }),
            Some(Drag::BuildRect { from }) => {
                if (look.to_screen(world) - look.to_screen(from)).length() < 4.0 * ppp {
                    p.ws.set_status("Drag a rectangle: from one corner to the other");
                } else {
                    let r = build::drag_rect(from, world, ts);
                    let b = &self.build;
                    let done = match b.mode {
                        BuildMode::Room if b.round => p.ws.build_round_room(r, &b.wall, &b.floor),
                        BuildMode::Room => p.ws.build_room_with(r, &b.wall, &b.floor, b.all_sides, b.room_roof.then_some((b.style.as_str(), b.roof)), if b.all_sides { &b.room_door } else { "" }, if b.all_sides { &b.room_window } else { "" }),
                        BuildMode::House if b.round => p.ws.build_round_house(r, &b.style, b.storeys, b.round_roof),
                        BuildMode::House => p.ws.build_house(r, &b.style, b.storeys),
                        _ => p.ws.build_roof(&build::tiles_in(r, ts), &b.style, b.roof, &b.wall),
                    };
                    p.ws.set_status(done.unwrap_or_else(|e| e));
                }
            }
            Some(Drag::RoofPaint { clearing }) if held => {
                if clearing {
                    self.build.cells.remove(&tile);
                } else if p.ws.doc.as_ref().is_some_and(|d| d.map.in_bounds(tile.0, tile.1)) {
                    self.build.cells.insert(tile);
                }
                self.drag = Some(Drag::RoofPaint { clearing });
            }
            Some(Drag::RoofPaint { .. }) => {}
            Some(Drag::Spot { uid, spot, before }) if held => {
                p.ws.set_spot(uid, spot, tile);
                self.drag = Some(Drag::Spot { uid, spot, before });
            }
            Some(Drag::Spot { uid, spot, before }) => {
                let label = p.ws.spot_label(uid, spot);
                p.ws.commit_map(*before, &label);
            }
            Some(Drag::Pan) | None => {}
        }
        let _ = released;

        // A double click opens what was clicked: a thing's definition, a portal's other side.
        if resp.double_clicked() && self.tool == Tool::Select {
            if let (Some(doc), Some(first)) = (p.ws.doc.as_ref(), self.sel.first()) {
                match first {
                    Selection::Entity(u) => {
                        if let Some(e) = doc.map.entity(*u) {
                            p.asks.push(Ask::OpenDef(kind_ref(e.kind), e.def.clone()));
                        }
                    }
                    Selection::Zone(u) => {
                        if let Some(ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. }) = doc.map.zones.iter().find(|z| z.uid == *u).map(|z| &z.kind) {
                            if !target_map.is_empty() {
                                p.asks.push(Ask::OpenMap(target_map.clone()));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub(super) fn keys(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let k = ui.input(|i| {
            let plain = !i.modifiers.command && !i.modifiers.alt;
            let key = |k: egui::Key| plain && i.key_pressed(k);
            let tool = Tool::offered(name).find(|t| key(t.key()));
            let pan = vec2(i.key_down(egui::Key::ArrowRight) as i32 as f32 - i.key_down(egui::Key::ArrowLeft) as i32 as f32, i.key_down(egui::Key::ArrowDown) as i32 as f32 - i.key_down(egui::Key::ArrowUp) as i32 as f32);
            let size = key(egui::Key::CloseBracket) as i32 - key(egui::Key::OpenBracket) as i32;
            // R turns (0.42: what turns freely 15 degrees, Alt+R one; Shift+R back).
            let r = !i.modifiers.command && i.key_pressed(egui::Key::R);
            let turn = r.then(|| if i.modifiers.alt { 1 } else { 15 } * if i.modifiers.shift { -1 } else { 1 });
            (tool, key(egui::Key::G), turn, key(egui::Key::Delete) || key(egui::Key::Backspace), i.modifiers.command && i.key_pressed(egui::Key::D), key(egui::Key::Escape), key(egui::Key::Home), pan, i.stable_dt, size, key(egui::Key::Enter))
        });
        let (tool, grid, turn, delete, duplicate, escape, home, pan, dt, size, enter) = k;
        // (The window turns Ctrl+C, X and V into events of their own.)
        let clip = ui.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Copy => Some("copy"),
            egui::Event::Cut => Some("cut"),
            egui::Event::Paste(_) => Some("paste"),
            _ => None,
        }));
        if let Some(what) = clip {
            if what != "paste" && !self.sel.is_empty() {
                // (Something on the clipboard, so that Ctrl+V arrives here afterwards.)
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
            }
            self.act(p, name, what);
        }
        if enter && self.tool == Tool::Build && self.build.mode == BuildMode::Roof && !self.build.cells.is_empty() {
            self.build.make = true;
        }
        // *Along a line* by clicks: Enter places the corners, Backspace takes the last back, Esc lets go of them (below).
        let corners = !self.along_corners.is_empty();
        if enter && corners {
            self.along_done = true;
        }
        let delete = if corners && delete {
            self.along_corners.pop();
            false
        } else {
            delete
        };
        if size != 0 {
            // [ and ]: the brush's size.
            let ts = p.ws.ts();
            match self.tool {
                Tool::Terrain => self.brush.size = (self.brush.size + size as f32 * ts / 8.0).clamp(ts / 8.0, ts * 4.0),
                Tool::Place => self.scatter_size = (self.scatter_size + size as f32 * ts / 4.0).clamp(ts / 4.0, ts * 8.0),
                _ => {}
            }
        }
        if let Some(t) = tool {
            self.tool = t;
        }
        if grid {
            self.opts.grid = !self.opts.grid;
        }
        if let Some(step) = turn {
            if self.tool == Tool::Place && self.place.is_some() {
                // (What is about to be placed turns, not what was placed last.)
                self.turn_placing(p.ws, step);
            } else {
                self.turn_selection(p, name, step);
            }
        }
        if delete && !self.sel.is_empty() {
            self.act(p, name, "delete");
        }
        if duplicate && !self.sel.is_empty() {
            self.act(p, name, "duplicate");
        }
        if escape {
            // Esc: stop placing, else let go of the selection, else back to Select.
            if self.route_edit.is_some() || self.stops_edit.is_some() {
                self.route_edit = None;
                self.stops_edit = None;
            } else if corners {
                self.along_corners.clear();
                p.ws.set_status("The line's corners let go of");
            } else if self.tool == Tool::Place && self.place.is_some() {
                self.place = None;
            } else if self.tool == Tool::Build && !self.build.cells.is_empty() {
                self.build.cells.clear();
            } else if !self.sel.is_empty() {
                self.sel.clear();
            } else {
                self.tool = Tool::Select;
            }
        }
        if home {
            self.fit(p.ws, name);
        }
        if pan != Vec2::ZERO {
            let look = self.look();
            if let Some((c, z)) = self.cam {
                self.cam = Some((c + look.pan(pan * 600.0 * dt.min(0.05)), z));
            }
        }
    }

    pub(super) fn context_menu(&mut self, p: &mut Parts, name: &str, resp: &egui::Response) {
        // (While waypoints are added the right button takes the last one away.)
        if self.tool != Tool::Select || self.route_edit.is_some() || self.stops_edit.is_some() {
            return;
        }
        // The right button selects what is under it (unless that is selected already).
        if resp.secondary_clicked() {
            if let (Some(doc), Some(w)) = (doc_of(p.ws, name), self.hover) {
                let ts = p.ws.ts();
                self.menu_tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
                let at = self.look().to_screen(w);
                let stack = self.things_at(p.ws, &doc.map, at);
                if !stack.iter().any(|s| self.sel.contains(s)) {
                    self.sel = stack.first().map(|s| vec![*s]).unwrap_or_default();
                }
            }
        }
        let mut act = None;
        let def = match (self.sel.as_slice(), doc_of(p.ws, name)) {
            ([Selection::Entity(u)], Some(doc)) => doc.map.entity(*u).map(|e| (kind_ref(e.kind), e.def.clone())),
            ([Selection::Scenery(d)], Some(doc)) => doc.map.decor_defs.get(d.def as usize).map(|id| (RefKind::Prop, id.clone())),
            _ => None,
        };
        let scenery = matches!(self.sel.as_slice(), [Selection::Scenery(_)]);
        let any = !self.sel.is_empty();
        let tile = self.menu_tile;
        let setup = {
            let setup = p.ws.test_setup();
            if setup == Default::default() { "No test setup yet: a new hero, nothing done".to_string() } else { format!("The test setup: {}", setup.summary()) }
        };
        let playable = !editor_core::structdoc::is_scratch(name);
        resp.context_menu(|ui| {
            if playable && ui.button("Play from here").on_hover_text(format!("A new game with the hero on tile {}, {}: the map's Map enter events run", tile.0, tile.1)).clicked() {
                p.asks.push(Ask::PlayHere(tile, false));
                ui.close();
            }
            if playable && ui.button("Play from here with the test setup").on_hover_text(format!("{}. A game in progress loaded here: the map's Map enter events don't run. The Play tab's State panel keeps a running game's state as the setup.", setup)).clicked() {
                p.asks.push(Ask::PlayHere(tile, true));
                ui.close();
            }
            if playable && ui.button("Test setup…").on_hover_text("What a test-play starts with: the hero's level, class and bag, flags, variables, quests, the hour, the party").clicked() {
                p.asks.push(Ask::TestSetup);
                ui.close();
            }
            if p.ws.clip.is_some() && ui.button("Paste here").on_hover_text("What was copied, on this tile (Ctrl+V: under the pointer)").clicked() {
                act = Some("paste here");
                ui.close();
            }
            if !any {
                return;
            }
            ui.separator();
            if ui.button("Copy").on_hover_text("Ctrl+C; pasted on this map or another").clicked() {
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
                act = Some("copy");
                ui.close();
            }
            if ui.button("Cut").on_hover_text("Ctrl+X").clicked() {
                ui.ctx().copy_text(format!("{} things of the map {name}", self.sel.len()));
                act = Some("cut");
                ui.close();
            }
            if let Some((rk, id)) = &def {
                if ui.button("Edit definition").clicked() {
                    p.asks.push(Ask::OpenDef(*rk, id.clone()));
                    ui.close();
                }
                if ui.button("Find usages").on_hover_text("Where this definition is placed and named, on every map").clicked() {
                    p.asks.push(Ask::Usages(*rk, id.clone()));
                    ui.close();
                }
                if ui.button("Turn").clicked() {
                    act = Some("turn");
                    ui.close();
                }
                if scenery && ui.button("Make interactive").clicked() {
                    act = Some("interactive");
                    ui.close();
                }
            }
            if ui.button("Duplicate").clicked() {
                act = Some("duplicate");
                ui.close();
            }
            if ui.button("Delete").clicked() {
                act = Some("delete");
                ui.close();
            }
        });
        if let Some(act) = act {
            self.act(p, name, act);
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::mapview::ui_tests::{State, village};

    #[test]
    fn the_schedules_button_makes_the_maps_clicks_add_stops() {
        let mut h = village("stops");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "tomas").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "tomas").click();
        h.run();
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!(h.state().view.stops_edit, Some(uid));
        assert!(h.state().view.status(&h.state().ws, "village").contains(&format!("stops=e{uid}")));
        // Waypoints and stops are not added at the same time; the button again ends it.
        h.get_by_label("Add waypoints").click();
        h.run();
        assert_eq!((h.state().view.route_edit, h.state().view.stops_edit), (Some(uid), None));
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!((h.state().view.route_edit, h.state().view.stops_edit), (None, Some(uid)));
        h.get_by_label("Add stops on the map").click();
        h.run();
        h.run();
        assert_eq!(h.state().view.stops_edit, None);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Props placed freely (0.42): a chest dragged goes where the pointer takes it, to the pixel;
    /// with Ctrl it lands on a tile, with Ctrl+Shift on half tiles; R turns it 15 degrees,
    /// Alt+R one, Shift+R back; a chair (a seat: it keeps the grid) turns by quarters.
    #[test]
    fn a_free_prop_is_dragged_to_the_pixel_or_snapped_and_turned_by_keys() {
        let mut h = village("free");
        h.run();
        h.state_mut().ws.run_line("map.place prop chest 30 40").unwrap();
        h.state_mut().ws.run_line("map.place prop chair 34 40").unwrap();
        h.state_mut().ws.history_frame(None);
        let ts = h.state().ws.ts();
        let (chest, chair) = {
            let map = &h.state().ws.doc.as_ref().unwrap().map;
            let last = |def: &str| map.entities.iter().filter(|e| e.def == def).map(|e| e.uid).max().unwrap();
            (last("chest"), last("chair"))
        };
        assert!(h.state().ws.turns_freely(Selection::Entity(chest)) && !h.state().ws.turns_freely(Selection::Entity(chair)));
        let feet = |h: &Harness<'static, State>, uid: u32| h.state().ws.doc.as_ref().unwrap().map.entity(uid).map(|e| vec2(e.x, e.y)).unwrap();
        let start = feet(&h, chest);
        assert_eq!(start, vec2(30.5 * ts, 41.0 * ts - rustpg_engine::grid::FEET_INSET));
        h.state_mut().view.cam = Some((start, 2.0));
        h.state_mut().view.sel = vec![Selection::Entity(chest)];
        h.run();
        // A drag from the chest's tile, by a third of a tile across and a fifth down.
        let drag = |h: &mut Harness<'static, State>, from: (f32, f32), by: (f32, f32), mods: egui::Modifiers| {
            let ts = h.state().ws.ts();
            let (a, b) = (h.state().view.window_pos(ts, from.0, from.1), h.state().view.window_pos(ts, from.0 + by.0, from.1 + by.1));
            h.event(egui::Event::ModifiersChanged(mods));
            h.hover_at(a);
            h.run();
            h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: mods });
            h.run();
            for k in 1..=4 {
                h.hover_at(a + (b - a) * (k as f32 / 4.0));
                h.run();
            }
            h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: mods });
            h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
            h.run();
            h.run();
        };
        drag(&mut h, (30.0, 40.0), (0.33, 0.2), egui::Modifiers::NONE);
        let now = feet(&h, chest);
        let moved = now - start;
        assert!((moved.x - 0.33 * ts).abs() <= 1.5 && (moved.y - 0.2 * ts).abs() <= 1.5, "free: to the pixel, moved by {moved:?}");
        assert_eq!(now, now.round(), "whole pixels");
        assert_eq!(h.state().view.sel, vec![Selection::Entity(chest)]);
        // Ctrl: on a tile (its feet at the tile's foot), Ctrl+Shift: on half tiles.
        let ctrl = egui::Modifiers::COMMAND | egui::Modifiers::CTRL;
        drag(&mut h, (now.x / ts - 0.5, (now.y - 2.0) / ts - 0.5), (1.4, 0.1), ctrl);
        let snapped = feet(&h, chest);
        assert_eq!((snapped.y + rustpg_engine::grid::FEET_INSET) % ts, 0.0, "on a tile: {snapped:?}");
        assert_eq!(snapped.x % (ts / 2.0), 0.0, "{snapped:?}");
        drag(&mut h, (snapped.x / ts - 0.5, (snapped.y - 2.0) / ts - 0.5), (0.6, 0.3), ctrl | egui::Modifiers::SHIFT);
        let half = feet(&h, chest);
        assert_eq!(((half.y + rustpg_engine::grid::FEET_INSET) % (ts / 2.0), half.x % (ts / 2.0)), (0.0, 0.0), "on half tiles: {half:?}");
        assert!(half != snapped);
        // The status line says where it stands and how it is turned.
        assert!(h.state().view.status(&h.state().ws, "village").contains(&format!("placed=[{},{}@0]", half.x, half.y)), "{}", h.state().view.status(&h.state().ws, "village"));
        // R, Alt+R, Shift+R on the canvas (it has the keys once it was pressed on).
        let degrees = |h: &Harness<'static, State>, uid: u32| h.state().ws.degrees_of(Selection::Entity(uid)).unwrap();
        h.key_press(egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 15);
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 16);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::R);
        h.run();
        assert_eq!(degrees(&h, chest), 1);
        assert!(h.state().view.status(&h.state().ws, "village").contains("@1]"));
        // Each turn a step: undone one by one.
        h.state_mut().ws.run("edit.undo", &[]).unwrap();
        assert_eq!(degrees(&h, chest), 16);
        // The chair keeps to quarter turns.
        h.state_mut().view.sel = vec![Selection::Entity(chair)];
        let was = degrees(&h, chair);
        h.key_press(egui::Key::R);
        h.run();
        assert_eq!((degrees(&h, chair) - was).rem_euclid(90), 0);
        assert_ne!(degrees(&h, chair), was);
        assert!(h.state().view.status(&h.state().ws, "village").contains("q]"));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
