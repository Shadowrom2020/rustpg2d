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
