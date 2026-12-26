//! Map tools on the main thread: reading maps as text / images and editing them through the
//! `MapDoc` (undoable strokes and object edits), screenshots of the canvas.

use gfx::math::vec2;
use rustpg_engine::entity::{EntityInstance, EntityKind, Facing};
use rustpg_engine::events::{Trigger, TriggerOwner};
use rustpg_engine::map::{CollisionOverride, Map, Zone, ZoneKind};
use rustpg_engine::refactor::RefKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::workspace::Workspace;
use crate::doc::Objects;
use crate::{schema, unknownfields};

use super::exec::{json, suggestions, text, Reply, ShotSpec};
use super::tools::*;
use super::{grid, patch, ShotRequest};

/// Cells one collision call may touch.
const MAX_CELLS: usize = 4000;

/// Who may carry which triggers.
pub(crate) fn owner_of(kind: EntityKind) -> TriggerOwner {
    match kind {
        EntityKind::Character => TriggerOwner::Character,
        EntityKind::Prop => TriggerOwner::Prop,
        EntityKind::Item => TriggerOwner::Pickup,
    }
}

pub(crate) fn parse_kind(s: &str) -> Result<EntityKind, String> {
    match s.to_lowercase().as_str() {
        "prop" | "props" => Ok(EntityKind::Prop),
        "character" | "characters" | "npc" => Ok(EntityKind::Character),
        "item" | "items" | "pickup" => Ok(EntityKind::Item),
        _ => Err(format!("kind \"{s}\" must be prop, character or item")),
    }
}

pub(crate) fn parse_facing(s: &str) -> Result<Facing, String> {
    match s.to_lowercase().as_str() {
        "down" => Ok(Facing::Down),
        "left" => Ok(Facing::Left),
        "right" => Ok(Facing::Right),
        "up" => Ok(Facing::Up),
        _ => Err(format!("facing \"{s}\" must be down, left, right or up")),
    }
}

pub(crate) fn parse_ref_kind(s: &str) -> Result<RefKind, String> {
    RefKind::parse(s).ok_or_else(|| format!("kind \"{s}\" must be one of {}", RefKind::ALL.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")))
}

/// A zone's parsed kind, triggers, loot and the warnings found.
type ZoneParts = (ZoneKind, Vec<Trigger>, Option<Vec<rustpg_engine::defs::LootEntry>>, Vec<String>);

/// The map settings agents patch (`set_map_settings`): the non-tile, non-object parts of a map.
#[derive(Serialize, Deserialize)]
struct MapSettings {
    background: [u8; 3],
    music: String,
    /// None = the project's battle music, "" = none.
    #[serde(default)]
    battle_music: Option<String>,
    lighting: rustpg_engine::map::MapLighting,
    fog: bool,
    weather: rustpg_engine::map::Weather,
    #[serde(default)]
    wind: rustpg_engine::map::Wind,
    parallax: Vec<rustpg_engine::map::ParallaxLayer>,
    edges: rustpg_engine::map::EdgeLinks,
    #[serde(default)]
    water_ways: Vec<rustpg_engine::map::WaterWay>,
}

/// Draws what a screenshot request names and returns the picture.
pub type ShotGrabber<'a> = dyn FnMut(&mut Workspace, &ShotSpec) -> Result<rustpg_engine::imageio::Rgba, String> + 'a;

impl Workspace {
    /// For reads: the named map (the open document's copy or loaded from disk), else the open map.
    pub(crate) fn mcp_read_map(&self, name: &Option<String>) -> Result<Map, String> {
        self.mcp_need_project()?;
        match name {
            Some(n) => {
                if !self.maps.contains(n) {
                    return Err(format!("\"{n}\" is not a map.{}", suggestions(n, self.maps.iter().map(String::as_str))));
                }
                self.mcp_load_map(n)
            }
            None => self.doc.as_ref().map(|d| d.map.clone()).ok_or_else(|| "no map is open in the editor: give `map`".to_string()),
        }
    }

    /// For writes: makes the named map the open one (saving the current one first), or keeps the
    /// open map. Afterwards `self.doc` is that map.
    pub(crate) fn mcp_target_map(&mut self, name: &Option<String>) -> Result<(), String> {
        self.mcp_writable()?;
        match name {
            Some(n) if self.doc.as_ref().is_none_or(|d| &d.map.name != n) => {
                if !self.maps.contains(n) {
                    return Err(format!("\"{n}\" is not a map.{}", suggestions(n, self.maps.iter().map(String::as_str))));
                }
                self.save_all()?;
                self.open_map(n);
                if self.doc.as_ref().is_none_or(|d| &d.map.name != n) {
                    return Err(format!("the editor could not open {n}: {}", self.status.0));
                }
                Ok(())
            }
            Some(_) => Ok(()),
            None if self.doc.is_some() => Ok(()),
            None => Err("no map is open in the editor: give `map`".into()),
        }
    }

    pub(crate) fn mcp_list_maps(&mut self) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let cfg_start = self.project.config.start_map.clone();
        let mut lines = Vec::new();
        for m in self.maps.clone() {
            match self.mcp_load_map(&m) {
                Ok(map) => {
                    let spawns: Vec<String> = map.zones.iter().filter(|z| z.kind == ZoneKind::Spawn).map(|z| z.name.clone()).collect();
                    let mut links: Vec<String> = map
                        .zones
                        .iter()
                        .filter_map(|z| match &z.kind {
                            ZoneKind::Transition { target_map, target_zone } => Some(format!("{target_map}/{target_zone}")),
                            ZoneKind::Portal { target_map, target_spawn, .. } => Some(format!("{target_map}/{target_spawn} (portal)")),
                            _ => None,
                        })
                        .collect();
                    for (side, e) in [("N", &map.edges.north), ("S", &map.edges.south), ("E", &map.edges.east), ("W", &map.edges.west)] {
                        if let Some(e) = e {
                            links.push(format!("{side} edge -> {}", e.target_map));
                        }
                    }
                    lines.push(format!(
                        "{m}: {}x{}{}; materials [{}]; {} decorations, {} entities, {} zones; spawns [{}]; leads to [{}]{}",
                        map.width,
                        map.height,
                        if m == cfg_start { " (start map)" } else { "" },
                        map.materials.join(", "),
                        map.decor.len(),
                        map.entities.len(),
                        map.zones.len(),
                        spawns.join(", "),
                        links.join(", "),
                        if self.doc.as_ref().is_some_and(|d| d.map.name == m) { " [open in the editor]" } else { "" }
                    ));
                }
                Err(e) => lines.push(format!("{m}: cannot load ({e})")),
            }
        }
        if lines.is_empty() {
            lines.push("(no maps yet: create_map)".into());
        }
        text(lines.join("\n"))
    }

    pub(crate) fn mcp_get_map(&mut self, p: GetMapParams) -> Result<Reply, String> {
        let map = self.mcp_read_map(&p.map)?;
        // (Without grids the reply is a list: any region, the whole map of any size.)
        let grids = p.collision.unwrap_or(true) || p.ground.unwrap_or(true);
        let r = grid::region_up_to(map.width, map.height, p.x, p.y, p.w, p.h, if grids { grid::MAX_CELLS } else { u32::MAX })?;
        let mut out = format!(
            "map \"{}\" {}x{} tiles; materials: {}; {} decorations; music {}; lighting {:?}; weather {:?}; fog of war {}; map triggers {}\n",
            map.name,
            map.width,
            map.height,
            if map.materials.is_empty() { "none".to_string() } else { map.materials.join(", ") },
            map.decor.len(),
            if map.music.is_empty() { "-" } else { &map.music },
            map.lighting.mode,
            map.weather.kind,
            map.fog,
            map.triggers.len()
        );
        if p.triggers.unwrap_or(false) {
            out += &format!("map triggers (set_triggers owner {{\"map\":true}} replaces them all): {}\n", serde_json::to_string(&map.triggers).unwrap_or_default());
        }
        if p.collision.unwrap_or(true) {
            // Painted collision, the painted ground (half a tile's cells) and solid decorations; the
            // edges thin walls cut (0.41: their tiles free, as the game walks them).
            let mut solid = map.compute_solid();
            let mut shot = vec![false; solid.len()];
            rustpg_engine::ground::MaterialTable::new(&map.materials, &self.project.db).apply_to_tiles(&map, &mut solid, &mut shot);
            let edges = rustpg_engine::decor::walk_grids(&map, &self.project.db, &mut solid);
            let w = map.width as usize;
            out += &grid::render_collision(&map, &r, &|x, y| solid.get(y as usize * w + x as usize).copied().unwrap_or(false));
            out += &grid::render_cut_edges(&r, &edges, map.width);
        }
        if p.ground.unwrap_or(true) {
            out += &render_ground(&map, &r);
        }
        if p.objects.unwrap_or(true) && !map.decor.is_empty() {
            out += &render_decor(&map, &r, self.ts(), p.decor_kind.as_deref().unwrap_or(""), p.decor_from.unwrap_or(0));
        }
        if p.objects.unwrap_or(true) {
            out += &grid::render_objects(&map, &r, self.ts());
        }
        text(out)
    }

    /// The map's ground value of a material ("" / "-" = erase).
    fn mcp_ground_value(&mut self, material: &str) -> Result<u8, String> {
        if material.is_empty() || material == "-" {
            return Ok(0);
        }
        if self.project.db.material(material).is_none() {
            return Err(format!("\"{material}\" is not a material.{}", suggestions(material, self.project.db.materials.iter().map(|m| m.id.as_str()))));
        }
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        doc.map.material_value(material).ok_or_else(|| format!("the map already uses {} materials", rustpg_engine::ground::MAX_MATERIALS))
    }

    pub(crate) fn mcp_paint_ground(&mut self, p: PaintGroundParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let v = self.mcp_ground_value(&p.material)?;
        let ts = self.ts();
        let px = |q: [f32; 2]| (q[0] * ts, q[1] * ts);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let g = &mut doc.map.ground;
        let mut cells = Vec::new();
        let mut shapes = 0;
        for c in p.circles.iter().flatten() {
            cells.extend(g.paint_circle(px([c[0], c[1]]), c[2] * ts, v));
            shapes += 1;
        }
        for l in p.lines.iter().flatten() {
            let pts: Vec<(f32, f32)> = l.points.iter().map(|q| px(*q)).collect();
            cells.extend(crate::mapops::paint_polyline(g, &pts, l.width.unwrap_or(1.0) * ts, v));
            shapes += 1;
        }
        for poly in p.polygons.iter().flatten() {
            let pts: Vec<(f32, f32)> = poly.iter().map(|q| px(*q)).collect();
            cells.extend(g.paint_polygon(&pts, v));
            shapes += 1;
        }
        for r in p.rects.iter().flatten() {
            cells.extend(g.paint_rect(px([r[0], r[1]]), px([r[0] + r[2], r[1] + r[3]]), v));
            shapes += 1;
        }
        for e in p.ellipses.iter().flatten() {
            cells.extend(g.paint_ellipse(px([e[0], e[1]]), e[2] * ts, e[3] * ts, None, v));
            shapes += 1;
        }
        for e in p.rings.iter().flatten() {
            cells.extend(g.paint_ellipse(px([e[0], e[1]]), e[2] * ts, e[3] * ts, Some(e[4] * ts), v));
            shapes += 1;
        }
        // (Painted first, then rounded: one step, each cell from what it was to what it is now.)
        let mut changes: Vec<(i32, i32, u8, u8)> = cells.into_iter().map(|(x, y, old)| (x, y, old, v)).collect();
        for c in p.smooth.iter().flatten() {
            changes.extend(g.smooth(px([c[0], c[1]]), c[2] * ts));
            shapes += 1;
        }
        if shapes == 0 {
            return Err("give circles, ellipses, rings, lines, polygons, rects and / or smooth".into());
        }
        let n = { let mut seen = std::collections::HashSet::new(); changes.iter().filter(|c| seen.insert((c.0, c.1)) && c.2 != g.get(c.0, c.1)).count() };
        doc.record_ground_changes(changes, &self.assets);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("{} {n} ground cells with {shapes} shapes on \"{name}\".", if v == 0 { "Erased" } else { "Painted" }))
    }

    pub(crate) fn mcp_place_objects(&mut self, p: PlaceObjectsParams) -> Result<Reply, String> {
        use rustpg_engine::decor::{Decor, DecorLayer};
        self.mcp_target_map(&p.map)?;
        let Some(def) = self.project.db.prop(&p.prop).cloned() else {
            return Err(format!("\"{}\" is not a prop.{}", p.prop, suggestions(&p.prop, self.project.db.props.iter().map(|d| d.id.as_str()))));
        };
        let layer = match &p.layer {
            Some(l) => DecorLayer::parse(l).ok_or_else(|| format!("layer \"{l}\" must be Flat, Sorted or Above"))?,
            None => DecorLayer::Sorted,
        };
        let ts = self.ts();
        if let Some(line) = &p.along {
            if p.points.is_some() || p.line.is_some() {
                return Err("give along alone (points and line are placed by a call of their own)".into());
            }
            let points: Vec<gfx::prelude::Vec2> = line.iter().map(|q| vec2(q[0] * ts, q[1] * ts)).collect();
            let (_, said) = self.place_along(&p.prop, &points, p.step.map(|s| s * ts), p.turn.unwrap_or(0.0).round() as i32, p.things.map(|t| !t), p.layer.as_ref().map(|_| layer))?;
            let name = self.doc.as_ref().map_or(String::new(), |d| d.map.name.clone());
            return self.mcp_after_write(format!("{said} on \"{name}\"."));
        }
        // (A window that hangs on walls goes onto the wall piece at its point, turned to its face.)
        let mounts: Vec<Option<(gfx::prelude::Vec2, u8)>> = p
            .points
            .iter()
            .flatten()
            .map(|q| crate::build::hangs_on_wall(&def).then(|| self.wall_mount(&def, vec2(q[0] * ts, q[1] * ts - 0.5), 0).map(|(f, t, _)| (f, t))).flatten())
            .collect();
        let db = &self.project.db;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (mut added, mut removed) = (Vec::new(), Vec::new());
        if let Some(l) = p.line {
            (added, removed) = crate::mapops::wall_line(&mut doc.map, db, &p.prop, vec2(l[0] * ts, l[1] * ts), vec2(l[2] * ts, l[3] * ts), layer);
        }
        let slot = doc.map.decor_slot(&p.prop);
        for (q, mount) in p.points.iter().flatten().zip(mounts) {
            let at = vec2(q[0] * ts, q[1] * ts);
            // (Points are feet, on a cell's bottom edge: the cell they stand in is the one above.)
            let at = if def.snap > 0 { crate::mapops::snap_point(at - vec2(0.0, 0.5), def.snap as f32) } else { at.round() };
            let (at, turn) = mount.unwrap_or((at, 0));
            let mut d = Decor { def: slot, x: at.x.round() as i32, y: at.y.round() as i32, flip: p.flip.unwrap_or(false), state: 0, layer, angle: 0 };
            d.set_turn(turn);
            // (Turned: by quarters when it turns, by any angle when it turns freely.)
            if let (Some(deg), None, true) = (p.angle, mount, def.turns()) {
                d.set_degrees(deg.round() as i32);
                if !def.turns_freely() {
                    d.angle = 0;
                }
            }
            doc.map.decor.push(d);
            added.push(d);
        }
        if added.is_empty() && removed.is_empty() {
            return Err("give points and / or a line".into());
        }
        let n = added.len();
        doc.record_decor(added, removed);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Placed {n} decorations of \"{}\" on \"{name}\" ({} in all).", p.prop, self.doc.as_ref().map_or(0, |d| d.map.decor.len())))
    }

    pub(crate) fn mcp_scatter(&mut self, p: ScatterParams) -> Result<Reply, String> {
        use rustpg_engine::decor::Decor;
        self.mcp_target_map(&p.map)?;
        let Some(set) = self.project.db.scatter_set(&p.set).cloned() else {
            return Err(format!("\"{}\" is not a scatter set.{}", p.set, suggestions(&p.set, self.project.db.scatter.iter().map(|d| d.id.as_str()))));
        };
        let ts = self.ts();
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let mut added = Vec::new();
        for (k, c) in p.circles.iter().enumerate() {
            let (x, y, r) = (c[0] * ts, c[1] * ts, c[2] * ts);
            let near: Vec<(f32, f32)> = doc.map.decor.iter().filter(|d| (d.x as f32 - x).hypot(d.y as f32 - y) <= r + set.spacing).map(|d| (d.x as f32, d.y as f32)).collect();
            for (prop, px, py, flip) in set.scatter((x, y), r, &near, p.seed.unwrap_or(1).wrapping_add(k as u64 * 7919)) {
                let slot = doc.map.decor_slot(&prop);
                let d = Decor { def: slot, x: px as i32, y: py as i32, flip, state: 0, layer: set.layer, angle: 0 };
                doc.map.decor.push(d);
                added.push(d);
            }
        }
        let n = added.len();
        doc.record_decor(added, vec![]);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Scattered {n} decorations of \"{}\" on \"{name}\".", p.set))
    }

    pub(crate) fn mcp_erase_objects(&mut self, p: EraseObjectsParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let ts = self.ts();
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let only = p.prop.as_ref().and_then(|id| doc.map.decor_defs.iter().position(|d| d == id));
        if p.prop.is_some() && only.is_none() {
            return Err("that prop isn't placed as a decoration on this map".into());
        }
        let inside = |d: &rustpg_engine::decor::Decor| only.is_none_or(|s| d.def as usize == s) && p.circles.iter().any(|c| (d.x as f32 - c[0] * ts).hypot(d.y as f32 - c[1] * ts) <= c[2] * ts);
        let removed: Vec<_> = doc.map.decor.iter().filter(|d| inside(d)).copied().collect();
        doc.map.decor.retain(|d| !inside(d));
        let n = removed.len();
        doc.record_decor(vec![], removed);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Removed {n} decorations from \"{name}\"."))
    }

    pub(crate) fn mcp_fill_ground(&mut self, p: FillGroundParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let v = self.mcp_ground_value(&p.material)?;
        let cells_per_tile = rustpg_engine::ground::CELLS as f32;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let cells = doc.map.ground.flood_fill((p.x * cells_per_tile).floor() as i32, (p.y * cells_per_tile).floor() as i32, v);
        let n = cells.len();
        doc.record_ground(cells, v, &self.assets);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Filled {n} ground cells on \"{name}\"."))
    }

    pub(crate) fn mcp_get_object(&mut self, p: ObjectParams) -> Result<Reply, String> {
        let map = self.mcp_read_map(&p.map)?;
        if let Some(e) = map.entities.iter().find(|e| e.uid == p.uid) {
            return text(format!("entity (update_entity patches this):\n{}", json(&patch::entity_json(e, self.ts()))));
        }
        if let Some(z) = map.zones.iter().find(|z| z.uid == p.uid) {
            return text(format!("zone (update_zone patches this):\n{}", json(z)));
        }
        Err(format!("no entity or zone with uid {} on {} (get_map lists them)", p.uid, map.name))
    }

    pub(crate) fn mcp_view_image(&mut self, p: ViewImageParams) -> Result<Reply, String> {
        self.mcp_need_project()?;
        let (path, cell, what) = match p.kind.to_lowercase().as_str() {
            "material" | "materials" => {
                let d = self.project.db.material(&p.id).ok_or_else(|| format!("\"{}\" is not a material.{}", p.id, suggestions(&p.id, self.project.db.materials.iter().map(|t| t.id.as_str()))))?;
                let bytes = std::fs::read(self.project.root.join(&d.texture)).map_err(|e| format!("cannot read {}: {e}", d.texture))?;
                let png = super::play::downscale(&bytes)?;
                return Ok(Reply::TextImages(format!("material {} ({}): its texture {}, repeated over the ground", d.id, d.name, d.texture), vec![png]));
            }
            "texture" | "textures" => {
                let d = self.project.db.texture(&p.id).ok_or_else(|| format!("\"{}\" is not a texture.{}", p.id, suggestions(&p.id, self.project.db.textures.iter().map(|t| t.id.as_str()))))?;
                (d.image.clone(), (d.frame_w, d.frame_h), format!("texture {} ({:?}, {}x{} px frames; frame = row * columns + column)", d.id, d.kind, d.frame_w, d.frame_h))
            }
            "item" | "spell" | "achievement" | "character" | "vehicle" => {
                let kind = parse_ref_kind(&p.kind)?;
                let file = self.icon_of(kind, &p.id).ok_or_else(|| format!("there is no {} \"{}\"", p.kind, p.id))?;
                if file.is_empty() {
                    return Err(format!("{} {} names no icon (write one with write_asset under icons/, then name it in the definition)", p.kind, p.id));
                }
                let bytes = std::fs::read(self.project.path(&file)).map_err(|e| format!("cannot read {file}: {e}"))?;
                let img = rustpg_engine::imageio::Rgba::decode(&bytes).map_err(|e| format!("{file}: {e}"))?;
                // (Shown four times its size: an icon is small.)
                let png = img.resized(img.w * 4, img.h * 4).encode().map_err(|e| e.to_string())?;
                return Ok(Reply::TextImages(format!("{} {}: its icon {file}, {}x{} px (shown 4x)", p.kind, p.id, img.w, img.h), vec![png]));
            }
            k => return Err(format!("kind \"{k}\" must be texture, material, or item, spell, achievement, character, vehicle (its icon)")),
        };
        let bytes = std::fs::read(self.project.root.join(&path)).map_err(|e| format!("cannot read {path}: {e}"))?;
        let mut img = rustpg_engine::imageio::Rgba::decode(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let (cw, ch) = (cell.0.max(1), cell.1.max(1));
        let columns = img.w / cw;
        let mut note = format!("{what}: {}x{} px, {} columns x {} rows", img.w, img.h, columns, img.h / ch);
        if p.grid.unwrap_or(true) && img.w <= 2048 && img.h <= 2048 {
            // Scale up small images so the grid lines don't eat tile pixels.
            let scale = if img.w.max(img.h) <= 512 { 3 } else if img.w.max(img.h) <= 1024 { 2 } else { 1 };
            if scale > 1 {
                img = img.resized(img.w * scale, img.h * scale);
            }
            let (cw, ch) = (cw * scale, ch * scale);
            for y in 0..img.h {
                for x in 0..img.w {
                    if x % cw == 0 || y % ch == 0 {
                        let on = (x / 2 + y / 2) % 2 == 0;
                        img.set(x as i32, y as i32, if on { [255, 0, 255, 255] } else { [0, 0, 0, 255] });
                    }
                }
            }
            note += &format!("; magenta/black grid = cell borders (image shown {scale}x)");
        }
        let png = super::play::downscale(&img.encode().map_err(|e| e.to_string())?)?;
        Ok(Reply::TextImages(note, vec![png]))
    }

    pub(crate) fn mcp_screenshot_map(&mut self, p: ScreenshotParams) -> Result<ShotSpec, String> {
        self.mcp_target_map(&p.map)?;
        let (w, h) = self.doc.as_ref().map(|d| (d.map.width, d.map.height)).unwrap_or((1, 1));
        let (x, y) = (p.x.unwrap_or(0).min(w - 1), p.y.unwrap_or(0).min(h - 1));
        let rw = p.w.unwrap_or(w - x).clamp(1, w - x);
        let rh = p.h.unwrap_or(h - y).clamp(1, h - y);
        let name = self.doc.as_ref().map(|d| d.map.name.clone()).unwrap_or_default();
        Ok(ShotSpec { rect: Some((x, y, rw, rh)), zoom: p.zoom, grid: p.grid, collision: p.collision, zones: p.zones, text: format!("map {name}, tiles x{x}..{} y{y}..{}", x + rw - 1, y + rh - 1) })
    }



    /// Answers the screenshots agents asked for. `grab` draws what a request names (a region of
    /// the map being worked on, or without a region the whole window) and returns the picture;
    /// a workspace without a window passes `None` and the agents are told so.
    pub fn mcp_answer_shots(&mut self, mut grab: Option<&mut ShotGrabber>) {
        if self.mcp.shots.is_empty() {
            return;
        }
        for s in std::mem::take(&mut self.mcp.shots) {
            let img = match grab.as_mut() {
                Some(g) => g(self, &s.spec),
                None if s.spec.rect.is_none() => Err("this editor runs without a window (--headless), so there is no window to take a picture of".to_string()),
                None => Err("this editor runs without a window and found no graphics device to draw maps with (read the map with get_map instead)".to_string()),
            };
            self.mcp_answer_shot(s, img);
        }
    }

    /// The agents' asks for a picture of the whole window (`screenshot_editor`), taken out of the
    /// queue: the window's picture arrives a frame after it is asked for, and is then given to
    /// [`Self::mcp_answer_shot`]. (Pictures of a map stay for [`Self::mcp_answer_shots`].)
    pub fn mcp_window_shots(&mut self) -> Vec<ShotRequest> {
        let (window, maps) = std::mem::take(&mut self.mcp.shots).into_iter().partition(|s| s.spec.rect.is_none());
        self.mcp.shots = maps;
        window
    }

    /// Answers an agent's ask for a picture with `img` (or why there is none): the PNG, made no
    /// larger than agents take, after a line saying what it shows and its size.
    pub fn mcp_answer_shot(&mut self, s: ShotRequest, img: Result<rustpg_engine::imageio::Rgba, String>) {
        let result = img.and_then(|img| {
            let png = super::play::downscale(&img.encode().map_err(|e| e.to_string())?)?;
            Ok(Reply::TextImages(format!("{} ({}x{} px)", s.spec.text, img.w, img.h), vec![png]))
        });
        let ok = result.is_ok();
        let ShotRequest { reply, started, summary, spec } = s;
        let _ = reply.send(result);
        self.mcp.log_call(if spec.rect.is_none() { "screenshot_editor" } else { "screenshot_map" }, summary, ok, started);
    }

    // ------------------------------------------------------------ writes

    pub(crate) fn mcp_create_map(&mut self, p: CreateMapParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        if let Some(f) = p.fill.as_deref().filter(|f| !f.is_empty() && self.project.db.material(f).is_none()) {
            return Err(format!("\"{f}\" is not a material.{}", suggestions(f, self.project.db.materials.iter().map(|m| m.id.as_str()))));
        }
        self.save_all()?;
        self.create_map(&p.name, p.width, p.height, p.fill.as_deref())?;
        self.mcp_after_write(format!("Created map \"{}\" ({}x{}) and opened it{}.", p.name, p.width, p.height, p.fill.as_deref().filter(|f| !f.is_empty()).map_or(String::new(), |f| format!(", the ground filled with {f}"))))
    }

    /// The open map's document (after `mcp_target_map`): an error, not a panic, without one.
    pub(crate) fn mcp_doc(&self) -> Result<&crate::doc::MapDoc, String> {
        self.doc.as_ref().ok_or_else(|| "no map is open in the editor: give `map`".to_string())
    }

    /// The cells of `cells` and / or `rect` (tiles).
    fn cells_of(cells: &Option<Vec<[i32; 2]>>, rect: &Option<[u32; 4]>) -> Result<Vec<(i32, i32)>, String> {
        let mut out: Vec<(i32, i32)> = cells.iter().flatten().map(|c| (c[0], c[1])).collect();
        if let Some([x, y, w, h]) = rect {
            for yy in *y..y + h {
                for xx in *x..x + w {
                    out.push((xx as i32, yy as i32));
                }
            }
        }
        if out.is_empty() {
            return Err("give `cells` and / or `rect`".into());
        }
        if out.len() > MAX_CELLS {
            return Err(format!("at most {MAX_CELLS} cells per call"));
        }
        Ok(out)
    }

    pub(crate) fn mcp_set_collision(&mut self, p: SetCollisionParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let value = match p.value.to_lowercase().as_str() {
            "auto" => CollisionOverride::Auto,
            "solid" => CollisionOverride::Solid,
            "walkable" => CollisionOverride::Walkable,
            v => return Err(format!("value \"{v}\" must be auto, solid or walkable")),
        };
        let cells = Self::cells_of(&p.cells, &p.rect)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        doc.begin_stroke();
        let mut n = 0;
        for (x, y) in cells {
            if doc.map.in_bounds(x, y) {
                doc.paint_collision(x, y, value as u8);
                n += 1;
            }
        }
        doc.end_stroke();
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Collision set to {} on {n} cells of \"{name}\".", p.value.to_lowercase()))
    }

    pub(crate) fn mcp_clear_region(&mut self, p: RectParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let assets = &self.assets;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if p.w == 0 || p.h == 0 || p.x >= doc.map.width || p.y >= doc.map.height {
            return Err("the rect is empty or outside the map".into());
        }
        let before = doc.map.entities.len();
        doc.clear_region((p.x, p.y, p.w.min(doc.map.width - p.x), p.h.min(doc.map.height - p.y)), assets);
        let removed = before - doc.map.entities.len();
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Cleared {}x{} tiles at {},{} on every layer of \"{name}\" ({removed} entities removed).", p.w, p.h, p.x, p.y))
    }

    pub(crate) fn mcp_resize_map(&mut self, p: ResizeParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let (name, old) = self.doc.as_ref().map(|d| (d.map.name.clone(), (d.map.width, d.map.height))).ok_or("no map is open")?;
        self.resize_map(p.width, p.height)?;
        self.mcp_after_write(format!("Resized \"{name}\" from {}x{} to {}x{} (top-left kept).", old.0, old.1, p.width, p.height))
    }

    pub(crate) fn mcp_delete_map(&mut self, p: DeleteMapParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        if !self.maps.contains(&p.map) {
            return Err(format!("no map \"{}\".{}", p.map, suggestions(&p.map, self.maps.iter().map(String::as_str))));
        }
        self.save_all()?;
        let said = self.delete_map(&p.map, p.force.unwrap_or(false))?;
        self.mcp_after_write(format!("{said}."))
    }

    /// Checks the ids a trigger list refers to and the functions it calls.
    pub(crate) fn mcp_check_triggers(&self, owner: TriggerOwner, ts: &[Trigger]) -> Result<Vec<String>, String> {
        for t in ts {
            if !owner.allows(&t.on) {
                let allowed: Vec<&str> = owner.templates().iter().map(|o| o.label()).collect();
                return Err(format!("a {:?} can't have an \"{}\" trigger; allowed: {}", owner, t.on.label(), allowed.join(", ")));
            }
        }
        let mut warnings = Vec::new();
        for (kind, id) in rustpg_engine::refactor::refs_of_triggers(ts) {
            if !self.mcp_id_exists(kind, &id) {
                return Err(format!("the triggers refer to {} \"{id}\", which doesn't exist.{}", rustpg_content::library::kind_label(kind), suggestions(&id, self.mcp_ids_of(kind).iter().map(String::as_str))));
            }
        }
        for f in functions_in(ts) {
            if !self.refs.functions.contains(&f) && self.project.db.cutscene(&f).is_none() {
                warnings.push(format!("script function \"{f}\" is not defined in scripts/ yet"));
            }
        }
        Ok(warnings)
    }

    pub(crate) fn mcp_id_exists(&self, kind: RefKind, id: &str) -> bool {
        if id.is_empty() {
            return true;
        }
        match kind {
            RefKind::Map => self.maps.contains(&id.to_string()),
            _ => rustpg_content::library::exists(&self.project.db, &(kind, id.to_string())),
        }
    }

    pub(crate) fn mcp_ids_of(&self, kind: RefKind) -> Vec<String> {
        if kind == RefKind::Map {
            self.maps.clone()
        } else {
            self.project.db.ids_of(kind)
        }
    }

    pub(crate) fn mcp_place_entity(&mut self, p: PlaceEntityParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let kind = parse_kind(&p.kind)?;
        let ids = self.project.db.ids(kind);
        if !ids.contains(&p.def) {
            return Err(format!("\"{}\" is not a {} definition.{}", p.def, p.kind.to_lowercase(), suggestions(&p.def, ids.iter().map(String::as_str))));
        }
        let ts = self.ts();
        let facing = p.facing.as_deref().map(parse_facing).transpose()?;
        // (A prop that hangs on walls, a wall torch, goes onto the wall at its tile, turned to its face.)
        let mount = match self.entity_place(kind, &p.def, gfx::math::vec2((p.x as f32 + 0.5) * ts, (p.y as f32 + 0.5) * ts), false, if facing == Some(Facing::Right) { 3 } else { 0 }) {
            (feet, Some(f)) => Some((feet, f)),
            _ => None,
        };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        // (With feet: the tile they stand in, the one above a tile's bottom edge.)
        let (tx, ty) = p.feet.map_or((p.x, p.y), |[fx, fy]| (fx.floor() as i32, (fy * ts - 0.5).div_euclid(ts) as i32));
        if !doc.map.in_bounds(tx, ty) {
            return Err(format!("{tx},{ty} is outside the map ({}x{})", doc.map.width, doc.map.height));
        }
        let before = Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        // Like the editor: a prop an even number of tiles wide stands on a tile edge, covering
        // tiles x and x + 1; everything else on the centre of tile x.
        let wide = self.def_tiles_wide(kind, &p.def);
        let spot = match (p.feet, mount) {
            (Some([fx, fy]), _) => gfx::math::vec2((fx * ts).round(), (fy * ts).round()),
            (None, Some((feet, _))) => feet,
            (None, None) => rustpg_engine::grid::snap_feet(gfx::math::vec2((p.x as f32 + 0.5) * ts, (p.y as f32 + 0.5) * ts), wide, ts),
        };
        let mut e = EntityInstance::new(uid, kind, &p.def, spot.x, spot.y);
        if let Some(n) = &p.name {
            e.name = n.clone();
        }
        if let Some(f) = mount.map(|m| m.1).or(facing) {
            e.facing = f;
        }
        // (An angle: the nearest quarter its facing, the rest its angle when it turns freely.)
        if let Some(deg) = p.angle {
            e.set_degrees(deg.round() as i32);
            if !self.project.db.prop(&p.def).is_some_and(|d| d.turns_freely()) {
                e.angle = 0;
            }
        }
        if let Some(s) = &p.state {
            e.state = s.clone();
        }
        if let Some(c) = p.count {
            e.count = c;
        }
        if let Some(patch) = &p.patch {
            e = patch::patch_entity(&e, patch, ts)?;
        }
        let warnings = self.mcp_check_triggers(owner_of(kind), &e.triggers)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        doc.map.entities.push(e.clone());
        doc.record_objects(before, "mcp-entity");
        let name = doc.map.name.clone();
        let edge = if let Some((_, f)) = mount {
            format!(" (on the wall there: its {} face)", if f == Facing::Right { "east" } else { "south" })
        } else if wide.is_multiple_of(2) { format!(" ({wide} tiles wide: it stands on the edge between tiles {} and {}, so tile_x reads {})", p.x, p.x + 1, p.x + 1) } else { String::new() };
        let mut msg = format!("Placed {} \"{}\" on \"{name}\" at {},{}{edge} with uid {uid}.\n{}", p.kind.to_lowercase(), p.def, p.x, p.y, json(&patch::entity_json(&e, ts)));
        for w in warnings {
            msg += &format!("\nWarning: {w}");
        }
        self.mcp_after_write(msg + p.patch.as_ref().map(unknown_in_entity).unwrap_or_default().as_str())
    }

    pub(crate) fn mcp_update_entity(&mut self, p: UpdateParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let ts = self.ts();
        let doc = self.mcp_doc()?;
        let Some(old) = doc.map.entities.iter().find(|e| e.uid == p.uid).cloned() else { return Err(format!("no entity with uid {} on \"{}\"", p.uid, doc.map.name)) };
        let new = patch::patch_entity(&old, &p.patch, ts)?;
        let ids = self.project.db.ids(new.kind);
        if !ids.contains(&new.def) {
            return Err(format!("\"{}\" is not a {:?} definition.{}", new.def, new.kind, suggestions(&new.def, ids.iter().map(String::as_str))));
        }
        if !doc.map.in_bounds((new.x / ts).floor() as i32, (new.y / ts).floor() as i32) {
            return Err("the new position is outside the map".into());
        }
        let warnings = self.mcp_check_triggers(owner_of(new.kind), &new.triggers)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let before = Objects::of(&doc.map);
        if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == p.uid) {
            *e = new.clone();
        }
        doc.record_objects(before, "mcp-entity-update");
        let name = doc.map.name.clone();
        let mut msg = format!("Updated entity {} on \"{name}\".\n{}", p.uid, json(&patch::entity_json(&new, ts)));
        for w in warnings {
            msg += &format!("\nWarning: {w}");
        }
        self.mcp_after_write(msg + unknown_in_entity(&p.patch).as_str())
    }

    pub(crate) fn mcp_remove_entity(&mut self, p: ObjectParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(e) = doc.map.entities.iter().find(|e| e.uid == p.uid).cloned() else { return Err(format!("no entity with uid {} on \"{}\"", p.uid, doc.map.name)) };
        let before = Objects::of(&doc.map);
        doc.map.entities.retain(|x| x.uid != p.uid);
        doc.record_objects(before, "mcp-entity-remove");
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Removed {:?} \"{}\" (uid {}) from \"{name}\".", e.kind, e.def, p.uid))
    }

    /// A zone's kind, triggers and loot from JSON, checked against the project.
    fn zone_parts(&self, kind: &Value, triggers: &Option<Value>, loot: &Option<Value>) -> Result<ZoneParts, String> {
        let kind: ZoneKind = serde_json::from_value(kind.clone()).map_err(|e| format!("kind: {e} (e.g. \"Spawn\", \"Trigger\", {{\"Portal\":{{\"target_map\":\"m\",\"target_spawn\":\"s\"}}}})"))?;
        match &kind {
            ZoneKind::Portal { target_map, target_spawn, .. } => {
                if !self.maps.contains(target_map) {
                    return Err(format!("portal target_map \"{target_map}\" is not a map.{}", suggestions(target_map, self.maps.iter().map(String::as_str))));
                }
                let spawns = self.refs.spawns.get(target_map).cloned().unwrap_or_default();
                if !spawns.contains(target_spawn) {
                    return Err(format!("portal target_spawn \"{target_spawn}\" is not a spawn zone of {target_map}.{}", suggestions(target_spawn, spawns.iter().map(String::as_str))));
                }
            }
            ZoneKind::Drop { target_map, .. } if !target_map.is_empty() && !self.maps.contains(target_map) => {
                return Err(format!("drop target_map \"{target_map}\" is not a map (\"\" = this map).{}", suggestions(target_map, self.maps.iter().map(String::as_str))));
            }
            ZoneKind::Transition { target_map, .. } => {
                if !self.maps.contains(target_map) {
                    return Err(format!("transition target_map \"{target_map}\" is not a map (link_maps makes matching pairs).{}", suggestions(target_map, self.maps.iter().map(String::as_str))));
                }
            }
            ZoneKind::Spawner { character, .. } => {
                if self.project.db.character(character).is_none() {
                    return Err(format!("spawner character \"{character}\" doesn't exist.{}", suggestions(character, self.project.db.characters.iter().map(|c| c.id.as_str()))));
                }
            }
            ZoneKind::Encounter { monsters, .. } => {
                if let Some(m) = monsters.iter().find(|m| self.project.db.character(&m.character).is_none()) {
                    return Err(format!("encounter character \"{}\" doesn't exist.{}", m.character, suggestions(&m.character, self.project.db.characters.iter().map(|c| c.id.as_str()))));
                }
            }
            ZoneKind::FishingSpot { rod } => {
                if !rod.is_empty() && self.project.db.item(rod).is_none() {
                    return Err(format!("fishing rod item \"{rod}\" doesn't exist"));
                }
            }
            ZoneKind::Ambience { sound, .. } => {
                if self.project.db.sounds.iter().all(|s| s.id != *sound) {
                    return Err(format!("ambience sound \"{sound}\" doesn't exist.{}", suggestions(sound, self.project.db.sounds.iter().map(|s| s.id.as_str()))));
                }
            }
            // (No world map: a battle map's way back to the road; the project check says when the
            // map is no battle map.)
            ZoneKind::WorldExit { world, place } if world.is_empty() && place.is_empty() => {}
            ZoneKind::WorldExit { world, place } => {
                let Some(w) = self.project.db.world_map(world) else {
                    return Err(format!("world exit world \"{world}\" is not a world map.{}", suggestions(world, self.project.db.world_maps.iter().map(|w| w.id.as_str()))));
                };
                if w.place(place).is_none() {
                    return Err(format!("world exit place \"{place}\" is not a place of world map {world}.{}", suggestions(place, w.places.iter().map(|p| p.id.as_str()))));
                }
            }
            ZoneKind::Spawn | ZoneKind::Trigger | ZoneKind::Drop { .. } | ZoneKind::Trap { .. } => {}
        }
        let triggers: Vec<Trigger> = match triggers {
            Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("triggers: {e} (see events_reference)"))?,
            None => vec![],
        };
        let warnings = self.mcp_check_triggers(TriggerOwner::Zone, &triggers)?;
        let loot = match loot {
            Some(v) => Some(serde_json::from_value::<Vec<rustpg_engine::defs::LootEntry>>(v.clone()).map_err(|e| format!("loot: {e} (array of {{item, chance, min, max}})"))?),
            None => None,
        };
        if let Some(l) = &loot {
            for e in l {
                if self.project.db.item(&e.item).is_none() {
                    return Err(format!("loot item \"{}\" doesn't exist", e.item));
                }
            }
        }
        Ok((kind, triggers, loot, warnings))
    }

    pub(crate) fn mcp_add_zone(&mut self, p: AddZoneParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let (kind, triggers, loot, warnings) = self.zone_parts(&p.kind, &p.triggers, &p.loot)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if p.w == 0 || p.h == 0 || p.x + p.w > doc.map.width || p.y + p.h > doc.map.height {
            return Err(format!("the zone {},{} {}x{} is empty or outside the map ({}x{})", p.x, p.y, p.w, p.h, doc.map.width, doc.map.height));
        }
        let name = crate::mapops::unique_zone_name(&doc.map, &p.name);
        let before = Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        let z = Zone { uid, name: name.clone(), x: p.x, y: p.y, w: p.w, h: p.h, kind, triggers, loot, shape: if p.round.unwrap_or(false) { rustpg_engine::map::ZoneShape::Round } else { rustpg_engine::map::ZoneShape::Rectangle } };
        doc.map.zones.push(z.clone());
        doc.record_objects(before, "mcp-zone");
        let map_name = doc.map.name.clone();
        let mut msg = format!("Added zone \"{name}\" ({}) to \"{map_name}\" with uid {uid}.{}\n{}", grid::zone_kind(&z.kind), if name != p.name { format!(" (\"{}\" was taken.)", p.name) } else { String::new() }, json(&z));
        for w in warnings {
            msg += &format!("\nWarning: {w}");
        }
        let given = serde_json::json!({"kind": p.kind, "triggers": p.triggers, "loot": p.loot});
        self.mcp_after_write(msg + unknownfields::warnings(schema::zone(), &given).as_str())
    }

    /// The map an encounter tool means: the one named, else the open one.
    fn mcp_encounter_map(&self, map: &Option<String>) -> Result<String, String> {
        self.mcp_need_project()?;
        match map {
            Some(n) if self.maps.contains(n) => Ok(n.clone()),
            Some(n) => Err(format!("\"{n}\" is not a map.{}", suggestions(n, self.maps.iter().map(String::as_str)))),
            None => self.doc.as_ref().map(|d| d.map.name.clone()).ok_or_else(|| "no map is open: name one".to_string()),
        }
    }

    pub(crate) fn mcp_encounter_difficulty(&mut self, p: EncounterParams) -> Result<Reply, String> {
        let map = self.mcp_encounter_map(&p.map)?;
        let f = self.encounter_facts(&map, &p.zone, p.size, p.level)?;
        text(format!("{}\n{}", f.summary(), f.status()))
    }

    pub(crate) fn mcp_scale_encounter(&mut self, p: ScaleEncounterParams) -> Result<Reply, String> {
        let map = self.mcp_encounter_map(&p.map)?;
        let aim = match p.aim.to_ascii_lowercase().as_str() {
            "low" => rustpg_engine::srd::encounter::Difficulty::Low,
            "moderate" => rustpg_engine::srd::encounter::Difficulty::Moderate,
            "high" => rustpg_engine::srd::encounter::Difficulty::High,
            other => return Err(format!("aim \"{other}\": Low, Moderate or High")),
        };
        if p.apply.unwrap_or(false) {
            self.mcp_writable()?;
            let said = self.scale_encounter(&map, &p.zone, p.size, p.level, aim)?;
            let f = self.encounter_facts(&map, &p.zone, p.size, p.level)?;
            return text(format!("{said}\nNow: {}", f.summary()));
        }
        let s = self.encounter_scaling(&map, &p.zone, p.size, p.level, aim)?;
        text(format!("Would scale {} ({}): {}\nproposal={}", s.zone, if s.changes() { "apply: true changes it" } else { "nothing to change" }, s.words(), s.status()))
    }

    pub(crate) fn mcp_update_zone(&mut self, p: UpdateParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let doc = self.mcp_doc()?;
        let Some(old) = doc.map.zones.iter().find(|z| z.uid == p.uid).cloned() else { return Err(format!("no zone with uid {} on \"{}\"", p.uid, doc.map.name)) };
        let new = patch::patch_zone(&old, &p.patch)?;
        let (_, _, _, warnings) = self.zone_parts(&serde_json::to_value(&new.kind).unwrap_or(Value::Null), &Some(serde_json::to_value(&new.triggers).unwrap_or(Value::Null)), &new.loot.as_ref().map(|l| serde_json::to_value(l).unwrap_or(Value::Null)))?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if new.w == 0 || new.h == 0 || new.x + new.w > doc.map.width || new.y + new.h > doc.map.height {
            return Err("the zone's rect is empty or outside the map".into());
        }
        if new.name != old.name && doc.map.zones.iter().any(|z| z.name == new.name) {
            return Err(format!("a zone named \"{}\" exists", new.name));
        }
        let before = Objects::of(&doc.map);
        if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == p.uid) {
            *z = new.clone();
        }
        doc.record_objects(before, "mcp-zone-update");
        let map_name = doc.map.name.clone();
        let mut msg = format!("Updated zone {} on \"{map_name}\".\n{}", p.uid, json(&new));
        for w in warnings {
            msg += &format!("\nWarning: {w}");
        }
        self.mcp_after_write(msg + unknownfields::warnings(schema::zone(), &p.patch).as_str())
    }

    pub(crate) fn mcp_remove_zone(&mut self, p: ObjectParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(z) = doc.map.zones.iter().find(|z| z.uid == p.uid).cloned() else { return Err(format!("no zone with uid {} on \"{}\"", p.uid, doc.map.name)) };
        let before = Objects::of(&doc.map);
        doc.map.zones.retain(|x| x.uid != p.uid);
        doc.record_objects(before, "mcp-zone-remove");
        let name = doc.map.name.clone();
        self.mcp_after_write(format!("Removed zone \"{}\" (uid {}) from \"{name}\".", z.name, p.uid))
    }

    pub(crate) fn mcp_link_maps(&mut self, p: LinkMapsParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let this = self.mcp_doc()?.map.name.clone();
        if p.to_map == this {
            return Err("link_maps connects two different maps".into());
        }
        if !self.maps.contains(&p.to_map) {
            return Err(format!("\"{}\" is not a map.{}", p.to_map, suggestions(&p.to_map, self.maps.iter().map(String::as_str))));
        }
        // (A map the editor has open behind this one is changed there, as a step of its own
        // history: its copy on disk would be written over when it is saved again.)
        let mut other = match self.parked.get(&p.to_map) {
            Some(d) => d.map.clone(),
            None => self.project.load_map(&p.to_map).map_err(|e| format!("{e:#}"))?,
        };
        let [ox, oy, ow, oh] = p.to_rect;
        if ow == 0 || oh == 0 || ox + ow > other.width || oy + oh > other.height {
            return Err(format!("to_rect is empty or outside {} ({}x{})", p.to_map, other.width, other.height));
        }
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let [x, y, w, h] = p.rect;
        if w == 0 || h == 0 || x + w > doc.map.width || y + h > doc.map.height {
            return Err(format!("rect is empty or outside {this} ({}x{})", doc.map.width, doc.map.height));
        }
        let before = Objects::of(&doc.map);
        let mut here = crate::mapops::add_transition(&mut doc.map, (x, y, w, h), &p.to_map, "");
        let mut there = crate::mapops::add_transition(&mut other, (ox, oy, ow, oh), &this, &here);
        if let Some(n) = &p.name {
            let n = n.trim();
            if !n.is_empty() {
                if doc.map.zones.iter().any(|z| z.name == n && z.name != here) || other.zones.iter().any(|z| z.name == n && z.name != there) {
                    return Err(format!("a zone named \"{n}\" exists on one of the maps"));
                }
                for z in doc.map.zones.iter_mut().filter(|z| z.name == here) {
                    z.name = n.to_string();
                }
                for z in other.zones.iter_mut().filter(|z| z.name == there) {
                    z.name = n.to_string();
                }
                here = n.to_string();
                there = n.to_string();
            }
        }
        crate::mapops::set_target(&mut doc.map, &here, &p.to_map, &there);
        crate::mapops::set_target(&mut other, &there, &this, &here);
        doc.record_objects(before, "mcp-link");
        let there_said = if let Some(d) = self.parked.get_mut(&p.to_map) {
            let before = Objects::of(&d.map);
            d.map.zones = other.zones;
            d.record_objects(before, "mcp-link");
            format!("The change to {} is a step of its own (the editor has it open).", p.to_map)
        } else {
            self.project.save_map(&other).map_err(|e| format!("saving {}: {e:#}", p.to_map))?;
            format!("The change to {} was written to disk directly (not undoable there).", p.to_map)
        };
        self.mcp_after_write(format!("Linked \"{this}\" (zone \"{here}\" at {x},{y} {w}x{h}) with \"{}\" (zone \"{there}\" at {ox},{oy} {ow}x{oh}). {there_said}", p.to_map))
    }

    /// Parses an owner value and applies `f` to its trigger list; returns a description.
    fn with_triggers(&mut self, owner: &Value, triggers: Vec<Trigger>, append: bool) -> Result<String, String> {
        let obj = owner.as_object().ok_or("owner must be an object: {\"map\":true}, {\"entity\":UID}, {\"zone\":UID} or {\"def\":{\"kind\":..,\"id\":..}}")?;
        if obj.contains_key("map") {
            let warnings = self.mcp_check_triggers(TriggerOwner::Map, &triggers)?;
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            let before = Objects::of(&doc.map);
            if append {
                doc.map.triggers.extend(triggers);
            } else {
                doc.map.triggers = triggers;
            }
            let n = doc.map.triggers.len();
            doc.record_objects(before, "mcp-triggers");
            return Ok(format!("map \"{}\" now has {n} triggers{}", doc.map.name, warn_text(&warnings)));
        }
        if let Some(uid) = obj.get("entity").and_then(|v| v.as_u64()) {
            let doc = self.doc.as_ref().ok_or("no map is open")?;
            let e = doc.map.entities.iter().find(|e| e.uid == uid as u32).cloned().ok_or_else(|| format!("no entity with uid {uid}"))?;
            let mut ts = if append { e.triggers.clone() } else { vec![] };
            ts.extend(triggers);
            let warnings = self.mcp_check_triggers(owner_of(e.kind), &ts)?;
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            let before = Objects::of(&doc.map);
            let n = ts.len();
            if let Some(x) = doc.map.entities.iter_mut().find(|x| x.uid == uid as u32) {
                x.triggers = ts;
            }
            doc.record_objects(before, "mcp-triggers");
            return Ok(format!("entity {uid} ({} \"{}\") now has {n} triggers{}", e.def, e.name, warn_text(&warnings)));
        }
        if let Some(uid) = obj.get("zone").and_then(|v| v.as_u64()) {
            let doc = self.doc.as_ref().ok_or("no map is open")?;
            let z = doc.map.zones.iter().find(|z| z.uid == uid as u32).cloned().ok_or_else(|| format!("no zone with uid {uid}"))?;
            let mut ts = if append { z.triggers.clone() } else { vec![] };
            ts.extend(triggers);
            let warnings = self.mcp_check_triggers(TriggerOwner::Zone, &ts)?;
            let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
            let before = Objects::of(&doc.map);
            let n = ts.len();
            if let Some(x) = doc.map.zones.iter_mut().find(|x| x.uid == uid as u32) {
                x.triggers = ts;
            }
            doc.record_objects(before, "mcp-triggers");
            return Ok(format!("zone {uid} \"{}\" now has {n} triggers{}", z.name, warn_text(&warnings)));
        }
        if let Some(d) = obj.get("def") {
            let kind = parse_kind(d.get("kind").and_then(|v| v.as_str()).unwrap_or(""))?;
            let id = d.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let owner = match kind {
                EntityKind::Item => TriggerOwner::ItemUse,
                k => owner_of(k),
            };
            let existing: Vec<Trigger> = self.project.db.def_triggers(kind, &id).to_vec();
            if !self.project.db.ids(kind).contains(&id) {
                return Err(format!("\"{id}\" is not a {kind:?} definition"));
            }
            let mut ts = if append { existing } else { vec![] };
            ts.extend(triggers);
            let warnings = self.mcp_check_triggers(owner, &ts)?;
            let n = ts.len();
            let db = &mut self.project.db;
            match kind {
                EntityKind::Item => db.items.iter_mut().find(|x| x.id == id).map(|x| x.on_use = ts),
                EntityKind::Prop => db.props.iter_mut().find(|x| x.id == id).map(|x| x.triggers = ts),
                EntityKind::Character => db.characters.iter_mut().find(|x| x.id == id).map(|x| x.triggers = ts),
            };
            self.defs_dirty = true;
            return Ok(format!("{kind:?} definition \"{id}\" now has {n} triggers{}", warn_text(&warnings)));
        }
        Err("owner must be {\"map\":true}, {\"entity\":UID}, {\"zone\":UID} or {\"def\":{\"kind\":..,\"id\":..}}".into())
    }

    pub(crate) fn mcp_set_triggers(&mut self, p: TriggersParams) -> Result<Reply, String> {
        if p.owner.get("def").is_some() {
            self.mcp_writable()?;
        } else {
            self.mcp_target_map(&p.map)?;
        }
        let unknown: String = p.triggers.iter().map(|t| unknownfields::warnings(schema::trigger(), t)).collect();
        let triggers: Vec<Trigger> = serde_json::from_value(Value::Array(p.triggers)).map_err(|e| format!("triggers: {e} (see events_reference)"))?;
        let msg = self.with_triggers(&p.owner, triggers, false)?;
        self.mcp_after_write(format!("Triggers replaced: {msg}.{unknown}"))
    }

    pub(crate) fn mcp_add_trigger(&mut self, p: AddTriggerParams) -> Result<Reply, String> {
        if p.owner.get("def").is_some() {
            self.mcp_writable()?;
        } else {
            self.mcp_target_map(&p.map)?;
        }
        let unknown = unknownfields::warnings(schema::trigger(), &p.trigger);
        let trigger: Trigger = serde_json::from_value(p.trigger).map_err(|e| format!("trigger: {e} (see events_reference)"))?;
        let msg = self.with_triggers(&p.owner, vec![trigger], true)?;
        self.mcp_after_write(format!("Trigger added: {msg}.{unknown}"))
    }

    pub(crate) fn mcp_set_map_settings(&mut self, p: MapSettingsParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let doc = self.mcp_doc()?;
        let m = &doc.map;
        let cur = MapSettings { background: m.background, music: m.music.clone(), battle_music: m.battle_music.clone(), lighting: m.lighting, fog: m.fog, weather: m.weather, wind: m.wind, parallax: m.parallax.clone(), edges: m.edges.clone(), water_ways: m.water_ways.clone() };
        let new: MapSettings = patch::apply(&cur, &p.patch)?;
        for m in std::iter::once(&new.music).chain(new.battle_music.iter()).filter(|m| !m.is_empty()) {
            if self.project.db.sound(m).is_none() {
                return Err(format!("music \"{m}\" is not a sound.{}", suggestions(m, self.project.db.sounds.iter().map(|s| s.id.as_str()))));
            }
        }
        for (side, e) in [("north", &new.edges.north), ("south", &new.edges.south), ("east", &new.edges.east), ("west", &new.edges.west)] {
            if let Some(e) = e {
                if !self.maps.contains(&e.target_map) {
                    return Err(format!("edges.{side}.target_map \"{}\" is not a map", e.target_map));
                }
            }
        }
        for l in &new.parallax {
            if self.project.db.texture(&l.texture).is_none() {
                return Err(format!("parallax texture \"{}\" is not a texture", l.texture));
            }
        }
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let before = Objects::of(&doc.map);
        doc.map.background = new.background;
        doc.map.music = new.music;
        doc.map.battle_music = new.battle_music;
        doc.map.lighting = new.lighting;
        doc.map.fog = new.fog;
        doc.map.weather = new.weather;
        doc.map.wind = rustpg_engine::map::Wind { toward: new.wind.toward.rem_euclid(360.0), strength: new.wind.strength.clamp(0.0, 1.0) };
        doc.map.parallax = new.parallax;
        doc.map.edges = new.edges;
        doc.map.water_ways = new.water_ways;
        doc.record_objects(before, "mcp-settings");
        let name = doc.map.name.clone();
        let changed: Vec<String> = p.patch.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        self.mcp_after_write(format!("Map settings of \"{name}\" changed: {}.{}", changed.join(", "), unknownfields::warnings(schema::map_settings(), &p.patch)))
    }

    pub(crate) fn mcp_place_structure(&mut self, p: PlaceStructureParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let def = self.project.db.structure(&p.structure).cloned().ok_or_else(|| format!("\"{}\" is not a structure.{}", p.structure, suggestions(&p.structure, self.project.db.structures.iter().map(|s| s.id.as_str()))))?;
        let assets = &self.assets;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let partly = p.x < 0 || p.y < 0 || p.x as u32 + def.w > doc.map.width || p.y as u32 + def.h > doc.map.height;
        let uids = doc.place_structure(&def, p.x, p.y, assets);
        let name = doc.map.name.clone();
        self.mcp_after_write(format!(
            "Placed structure \"{}\" ({}x{}) on \"{name}\" at {},{}; {} entities added (uids {:?}).{}",
            def.id,
            def.w,
            def.h,
            p.x,
            p.y,
            uids.len(),
            uids,
            if partly { " Warning: it reaches outside the map; the part outside was dropped." } else { "" }
        ))
    }

    pub(crate) fn mcp_capture_structure(&mut self, p: CaptureStructureParams) -> Result<Reply, String> {
        self.mcp_target_map(&p.map)?;
        let id = p.id.trim().to_string();
        if id.is_empty() {
            return Err("the structure needs an id".into());
        }
        if self.project.db.structure(&id).is_some() {
            return Err(format!("a structure \"{id}\" exists already (delete_def it first, or pick another id)"));
        }
        let Some(doc) = &self.doc else { return Err("no map is open".into()) };
        if p.w == 0 || p.h == 0 || p.x + p.w > doc.map.width || p.y + p.h > doc.map.height {
            return Err(format!("the region {},{} {}x{} is not inside the map ({}x{})", p.x, p.y, p.w, p.h, doc.map.width, doc.map.height));
        }
        let name = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&id).to_string();
        let mut d = rustpg_engine::defs::StructureDef::capture(&doc.map, &id, &name, (p.x, p.y, p.w, p.h), p.ground.unwrap_or(true));
        d.category = p.category.clone().unwrap_or_default().trim().to_string();
        let msg = format!("New structure \"{id}\" ({}x{} tiles, {} decorations, {} entities) from \"{}\".", d.w, d.h, d.decor.len(), d.entities.len(), doc.map.name);
        self.project.db.structures.push(d);
        self.defs_dirty = true;
        self.mcp_after_write(msg)
    }

    pub(crate) fn mcp_rename(&mut self, p: RenameParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let kind = parse_ref_kind(&p.kind)?;
        if !self.mcp_id_exists(kind, &p.old) || p.old.is_empty() {
            return Err(format!("{} \"{}\" doesn't exist.{}", rustpg_content::library::kind_label(kind), p.old, suggestions(&p.old, self.mcp_ids_of(kind).iter().map(String::as_str))));
        }
        // The status text uses the editor's icon font for its arrow.
        let msg = self.try_rename_id(kind, &p.old, &p.new)?.replace('\u{E13A}', "->");
        self.mcp_after_write(msg)
    }
}

/// What a patch of a placed object has that nothing reads (`tile_x` / `tile_y` are the tools' own: `patch::patch_entity`).
fn unknown_in_entity(patch: &Value) -> String {
    let mut p = patch.clone();
    if let Value::Object(m) = &mut p {
        m.retain(|k, _| k != "tile_x" && k != "tile_y");
    }
    unknownfields::warnings(schema::entity(), &p)
}

fn warn_text(w: &[String]) -> String {
    if w.is_empty() {
        String::new()
    } else {
        format!("; warnings: {}", w.join("; "))
    }
}

/// Script function names a trigger list calls (RunScript, Cutscene, Aim, Fly, Script conditions).
pub(crate) fn functions_in(ts: &[Trigger]) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    if k == "function" {
                        if let Some(s) = v.as_str() {
                            if !s.is_empty() {
                                out.push(s.to_string());
                            }
                        }
                    } else {
                        walk(v, out);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    if let Ok(v) = serde_json::to_value(ts) {
        walk(&v, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// The painted ground of a region as text: one glyph per tile (the material in the tile's middle),
/// with a legend; '.' = no ground.
fn render_ground(map: &Map, r: &grid::Region) -> String {
    const GLYPHS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789@#$%&*+=?";
    let n = rustpg_engine::ground::CELLS as i32;
    let mut used = std::collections::BTreeSet::new();
    let mut rows = String::new();
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            let v = map.ground.get(x as i32 * n + n / 2, y as i32 * n + n / 2);
            used.insert(v);
            rows.push(if v == 0 { '.' } else { GLYPHS.get(v as usize - 1).copied().unwrap_or(b'?') as char });
        }
        rows.push('\n');
    }
    let legend: Vec<String> = used.into_iter().filter(|v| *v > 0).map(|v| format!("{}={}", GLYPHS.get(v as usize - 1).copied().unwrap_or(b'?') as char, map.material_of(v).unwrap_or("?"))).collect();
    format!("ground ({} materials; {}):\n{rows}", map.materials.len(), if legend.is_empty() { "none painted".to_string() } else { legend.join(", ") })
}

/// The decorations of a region: a count per prop and layer, and each one when there are few.
/// Decorations one `get_map` lists at most (`decor_from` pages on).
const DECOR_PAGE: usize = 200;

/// The decorations in the region (those whose prop id contains `kind`): a count per prop and layer, then from the
/// `from`-th on (in rows from the top, then from the left) up to [`DECOR_PAGE`] of them, and where the next page
/// starts. (Until 0.40 a region with more than 60 listed none: a big map couldn't be read whole.)
fn render_decor(map: &Map, r: &grid::Region, ts: f32, kind: &str, from: usize) -> String {
    let mut inside: Vec<&rustpg_engine::decor::Decor> = map
        .decor
        .iter()
        .filter(|d| d.x as f32 >= r.x as f32 * ts && (d.x as f32) < (r.x + r.w) as f32 * ts && d.y as f32 >= r.y as f32 * ts && (d.y as f32) < (r.y + r.h) as f32 * ts)
        .filter(|d| map.decor_defs.get(d.def as usize).is_some_and(|id| id.contains(kind)))
        .collect();
    inside.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal));
    let mut counts: std::collections::BTreeMap<(String, String), usize> = Default::default();
    for d in &inside {
        *counts.entry((map.decor_defs[d.def as usize].clone(), d.layer.label().to_lowercase())).or_default() += 1;
    }
    let which = if kind.is_empty() { String::new() } else { format!(" with \"{kind}\" in their id") };
    let mut out = format!("decorations here{which}: {} ({})\n", inside.len(), counts.iter().map(|((p, l), n)| format!("{p} x{n} {l}")).collect::<Vec<_>>().join(", "));
    let page: Vec<_> = inside.iter().skip(from).take(DECOR_PAGE).collect();
    for d in &page {
        out += &format!("D {} @{:.2},{:.2}{}{}\n", map.decor_defs[d.def as usize], d.x as f32 / ts, d.y as f32 / ts, if d.flip { " flipped" } else { "" }, if d.layer == rustpg_engine::decor::DecorLayer::Sorted { String::new() } else { format!(" {}", d.layer.label().to_lowercase()) });
    }
    let next = from + page.len();
    if next < inside.len() {
        out += &format!("listed decorations {from}..{} of {}: decor_from {next} lists the next ones (decor_kind narrows them)\n", next.max(1) - 1, inside.len());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `link_maps` changes the other map where the editor holds it, not only on disk: a map open
    /// behind the one in front was written over by its next save, its transition lost (found by
    /// building a game through the agent server: `crates/studio/examples/mcp_build.rs`).
    #[test]
    fn linking_reaches_a_map_open_behind_the_one_in_front() {
        let dir = std::env::temp_dir().join(format!("rustpg-mcp-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.create_map("glen", 10, 8, None).unwrap();
        ws.create_map("grove", 10, 8, None).unwrap();
        ws.open_map("glen");
        assert!(ws.parked.contains_key("grove"), "grove is open behind glen");
        ws.mcp_link_maps(LinkMapsParams { map: None, rect: [9, 2, 1, 3], to_map: "grove".into(), to_rect: [0, 2, 1, 3], name: None }).unwrap();
        // Read as the agent reads it, and once grove is in front again and saved.
        let transitions = |m: &Map| m.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Transition { .. })).count();
        assert_eq!(transitions(&ws.mcp_load_map("grove").unwrap()), 1);
        ws.open_map("grove");
        ws.save_all().unwrap();
        assert_eq!(transitions(&ws.doc.as_ref().unwrap().map), 1);
        assert_eq!(transitions(&ws.project.load_map("grove").unwrap()), 1, "on disk too");
        // A map the editor doesn't hold is written as before.
        ws.create_map("cave", 6, 6, None).unwrap();
        ws.open_map("grove");
        ws.parked.remove("cave");
        ws.mcp_link_maps(LinkMapsParams { map: None, rect: [9, 6, 1, 2], to_map: "cave".into(), to_rect: [0, 1, 1, 2], name: None }).unwrap();
        assert_eq!(transitions(&ws.project.load_map("cave").unwrap()), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn said(r: Result<Reply, String>) -> String {
        match r {
            Ok(Reply::Text(t)) => t,
            Ok(_) => "(not text)".into(),
            Err(e) => format!("Error: {e}"),
        }
    }

    /// `get_map` lists every decoration of a big map: a page of 200 at a time (`decor_from`), only those of a
    /// kind (`decor_kind`), and the objects of a map larger than a grid's limit when no grid is asked for.
    #[test]
    fn an_agent_reads_every_decoration_of_a_big_map() {
        let dir = std::env::temp_dir().join(format!("rustpg-mcp-decor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.create_map("wood", 120, 60, None).unwrap();
        {
            let map = &mut ws.doc.as_mut().unwrap().map;
            map.decor_defs = vec!["pine".into(), "oak".into()];
            // 250 pines and 30 oaks, one a tile.
            for k in 0..280 {
                let d = rustpg_engine::decor::Decor { def: u16::from(k >= 250), x: (k % 100) * 32 + 16, y: (k / 100) * 32 + 31, flip: false, state: 0, layer: Default::default(), angle: 0 };
                map.decor.push(d);
            }
        }
        let get = |ws: &mut Workspace, kind: Option<&str>, from: Option<usize>, grids: bool| {
            let p = GetMapParams { map: None, x: None, y: None, w: if grids { Some(100) } else { None }, h: if grids { Some(10) } else { None }, collision: Some(grids), objects: None, ground: Some(grids), triggers: None, decor_kind: kind.map(String::from), decor_from: from };
            said(ws.mcp_get_map(p))
        };
        let lines = |t: &str| t.lines().filter(|l| l.starts_with("D ")).count();
        let first = get(&mut ws, None, None, true);
        assert_eq!(lines(&first), 200, "{first}");
        assert!(first.contains("decorations here: 280") && first.contains("decor_from 200"), "{first}");
        let rest = get(&mut ws, None, Some(200), true);
        assert_eq!(lines(&rest), 80, "the rest");
        assert!(!rest.contains("decor_from"), "no page after the last: {rest}");
        let oaks = get(&mut ws, Some("oak"), None, true);
        assert_eq!(lines(&oaks), 30);
        assert!(oaks.lines().filter(|l| l.starts_with("D ")).all(|l| l.starts_with("D oak ")), "{oaks}");
        // The whole 120 x 60 map (more than a grid's 4000 tiles): refused with grids, listed without.
        let p = GetMapParams { map: None, x: None, y: None, w: None, h: None, collision: None, objects: None, ground: None, triggers: None, decor_kind: None, decor_from: None };
        assert!(said(ws.mcp_get_map(p)).starts_with("Error:"));
        let all = get(&mut ws, Some("pine"), Some(200), false);
        assert_eq!(lines(&all), 50, "{all}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `delete_map`: an unknown map is named with suggestions, the start map stays, one led to
    /// is refused with the places unless `force`; deleted, the editor's Undo brings it back.
    #[test]
    fn an_agent_deletes_a_map() {
        let dir = std::env::temp_dir().join(format!("rustpg-mcp-delmap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.create_map("glen", 10, 8, None).unwrap();
        ws.create_map("grove", 10, 8, None).unwrap();
        ws.mcp_link_maps(LinkMapsParams { map: Some("glen".into()), rect: [9, 2, 1, 3], to_map: "grove".into(), to_rect: [0, 2, 1, 3], name: None }).unwrap();
        ws.history_frame(None);
        assert!(said(ws.mcp_delete_map(DeleteMapParams { map: "grov".into(), force: None })).contains("grove"));
        assert!(said(ws.mcp_delete_map(DeleteMapParams { map: "start".into(), force: Some(true) })).contains("start map"));
        let refused = said(ws.mcp_delete_map(DeleteMapParams { map: "grove".into(), force: None }));
        assert!(refused.starts_with("Error:") && refused.contains("on glen") && refused.contains("force"), "{refused}");
        let done = said(ws.mcp_delete_map(DeleteMapParams { map: "grove".into(), force: Some(true) }));
        ws.history_frame(None);
        assert!(done.starts_with("Deleted the map grove") && !ws.maps.iter().any(|m| m == "grove"), "{done}");
        assert!(ws.mcp_project_info().is_ok());
        // (The editor's Undo: the agents' `undo` takes back steps on the open map only.)
        ws.undo().unwrap();
        assert!(ws.maps.iter().any(|m| m == "grove") && ws.project.map_path("grove").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `create_project` while no project is open: refused for a relative path, a file without
    /// the project file's ending, a folder with things in it; made and opened (the agent server
    /// goes on with it), then refused because a project is open.
    #[test]
    fn an_agent_makes_a_project_when_none_is_open() {
        let dir = std::env::temp_dir().join(format!("rustpg-mcp-newproject-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("full")).unwrap();
        std::fs::write(dir.join("full/notes.txt"), "mine").unwrap();
        crate::files::config_dir_here(Some(dir.join("cfg")));
        let mut ws = Workspace::empty();
        let ask = |path: &std::path::Path| CreateProjectParams { path: path.display().to_string(), name: Some("Lantern Glen".into()), basics: Some(false), map: Some([20, 16]), creator: None, sex: None };
        assert!(said(ws.mcp_project_info()).contains("create_project"));
        assert!(said(ws.mcp_create_project(CreateProjectParams { path: "glen.rpgproject".into(), ..ask(&dir) })).contains("absolute"));
        let (path, other) = if crate::project_file::folders_allowed() {
            assert!(said(ws.mcp_create_project(ask(&dir.join("full")))).contains("isn't empty"));
            (dir.join("glen"), dir.join("glen2"))
        } else {
            assert!(said(ws.mcp_create_project(ask(&dir.join("glen")))).contains(".rpgproject"));
            std::fs::write(dir.join("full/old.rpgproject"), "mine").unwrap();
            assert!(said(ws.mcp_create_project(ask(&dir.join("full/old.rpgproject")))).contains("isn't empty"));
            (dir.join("glen.rpgproject"), dir.join("glen2.rpgproject"))
        };
        let made = said(ws.mcp_create_project(ask(&path)));
        assert!(made.starts_with("Made the project \"Lantern Glen\"") && made.contains("Maps: start"), "{made}");
        assert!(ws.project_open && ws.mcp.made.is_some());
        assert_eq!(ws.doc.as_ref().map(|d| (d.map.width, d.map.height)), Some((20, 16)));
        assert!(path.exists());
        // Nothing beside it but the folder that was there (and the editor's own settings).
        let mut beside: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        beside.sort();
        assert_eq!(beside, ["cfg", "full", path.file_name().unwrap().to_str().unwrap()]);
        assert!(said(ws.mcp_create_project(ask(&other))).contains("a project is open"));
        ws.close_project();
        crate::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
