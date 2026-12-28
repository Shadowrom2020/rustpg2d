//! The map tab's picture: the map drawn with the tools' overlays, zones, ghosts and marks (`draw_map`), the names over it, and
//! the pictures agents and the editor's *Pictures* get (`shot`).

use editor_core::doc::MapDoc;
use editor_core::mapedit::{entity_kind, Brush, Snap};
use editor_core::workspace::{Selection, ViewOpts};
use editor_core::{build, Workspace};
use eframe::egui;
use gfx::prelude::{vec2, Color, Vec2};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::map::{CollisionOverride, Map, ZoneKind, ZoneShape};
use rustpg_engine::refactor::RefKind;
use rustpg_engine::render::ground::GroundRenderer;
use rustpg_engine::render::lighting::LightPass;
use rustpg_engine::render;

use crate::buildtool::{BuildMode, RoofDraw};
use crate::scene::{zone_color, Look, Scene};
use super::input::rect_of;
use super::{doc_of, Drag, GroundMode, MapView, Parts, Tool};

fn c32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, (c.a * 255.0) as u8)
}

/// The outline of what is selected on the map, and the frame of what is selected lying flat.
const SELECTED: Color = Color::new(1.0, 0.85, 0.2, 1.0);
/// The outline of what a click would select (the Select tool), and its frame lying flat.
const HOVERED: Color = Color::new(1.0, 1.0, 1.0, 0.85);

/// Whether placed thing `e` lies flat on the ground (a flat prop): not in the scene, so framed
/// rather than outlined.
fn lies_flat(scene: &Scene, e: &rustpg_engine::entity::EntityInstance) -> bool {
    e.kind == EntityKind::Prop && scene.db.prop(&e.def).is_some_and(|d| d.flat)
}

/// A zone on the map (world pixels): its rectangle, or a round one's ellipse, filled with `fill`
/// and outlined `width` wide in `line`.
fn draw_zone(z: &rustpg_engine::map::Zone, ts: f32, fill: Option<Color>, width: f32, line: Color) {
    use gfx::prelude::*;
    let r = z.pixel_rect(ts);
    match z.shape {
        rustpg_engine::map::ZoneShape::Rectangle => {
            if let Some(f) = fill {
                draw_rectangle(r.x, r.y, r.w, r.h, f);
            }
            draw_rectangle_lines(r.x, r.y, r.w, r.h, width, line);
        }
        rustpg_engine::map::ZoneShape::Round => {
            let c = r.center();
            if let Some(f) = fill {
                draw_ellipse(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, f);
            }
            draw_ellipse_lines(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, width, line);
        }
    }
}

/// What a zone says about itself on the map.
fn zone_label(z: &rustpg_engine::map::Zone) -> String {
    match &z.kind {
        ZoneKind::Portal { target_map, target_spawn, .. } => format!("{} > {target_map}:{target_spawn}", z.name),
        ZoneKind::Transition { target_map, .. } if target_map.is_empty() => format!("{} (not linked)", z.name),
        ZoneKind::Transition { target_map, target_zone } => format!("{} <> {target_map}:{target_zone}", z.name),
        ZoneKind::Spawner { character, count, .. } => format!("{} [{count}x {character}]", z.name),
        ZoneKind::Encounter { monsters, difficulty, .. } => {
            let list: Vec<String> = monsters.iter().map(|m| if m.count > 1 { format!("{}x {}", m.count, m.character) } else { m.character.clone() }).collect();
            format!("{} [{}: {}]", z.name, difficulty.label(), list.join(", "))
        }
        ZoneKind::Drop { height_ft, .. } => format!("{} [drop {height_ft} ft]", z.name),
        ZoneKind::WorldExit { world, place } => format!("{} > world {world}:{place}", z.name),
        _ => z.name.clone(),
    }
}

/// Draws structure `def` half see-through with its own tiles' corner on tile `origin` of the
/// map being drawn: its ground, scenery and things as they would land (the Place tool's ghost).
/// The structure is made into a small map once (`structdoc::as_map`, as its own tab shows it)
/// and again only when its definition changes.
fn draw_ghost(cache: &mut Option<(String, u64, Map, GroundRenderer)>, scene: &Scene, def: &rustpg_engine::defs::StructureDef, origin: (i32, i32)) {
    use gfx::prelude::*;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{def:?}").hash(&mut h);
    let print = h.finish();
    if !cache.as_ref().is_some_and(|(id, p, ..)| *id == def.id && *p == print) {
        *cache = Some((def.id.clone(), print, editor_core::structdoc::as_map(def), GroundRenderer::new()));
    }
    let Some((_, _, map, ground)) = cache.as_mut() else { return };
    // The ghost's map seen from where its corner lands: the same view, moved.
    let ts = scene.ts();
    let m = editor_core::structdoc::MARGIN as i32;
    let shift = vec2((origin.0 - m) as f32 * ts, (origin.1 - m) as f32 * ts);
    let look = Look { center: scene.look.center - shift, ..scene.look };
    let ghost = Scene { db: scene.db, assets: scene.assets, look, hour: scene.hour, softness: scene.softness, whole_walls: scene.whole_walls, outlined: Default::default() };
    let tint = crate::scene::GHOST;
    set_camera(&look.ground());
    let view = look.visible();
    ground.draw(map, scene.db, scene.assets, view, tint);
    ghost.draw_objects(map, view, false, tint, false, &crate::scene::Hide::default(), &[]);
}

/// How far to move `r` so it lies inside `within` (as far as it fits: wider than it, its left
/// edge is kept; taller, its top).
fn inside(r: egui::Rect, within: egui::Rect) -> egui::Vec2 {
    let axis = |lo: f32, hi: f32, min: f32, max: f32| if lo < min { min - lo } else if hi > max { (max - hi).max(min - lo) } else { 0.0 };
    egui::vec2(axis(r.min.x, r.max.x, within.min.x, within.max.x), axis(r.min.y, r.max.y, within.min.y, within.max.y))
}

impl MapView {
    /// What the view outlines ([`crate::scene::Outlined`]): the selected things and scenery in
    /// [`SELECTED`], and with the Select tool what a click would select in [`HOVERED`].
    fn outlined(&self, ws: &Workspace, map: &Map, look: crate::scene::Look) -> crate::scene::Outlined {
        let mut out = crate::scene::Outlined::default();
        for s in &self.sel {
            match s {
                Selection::Entity(u) => out.things.push((*u, SELECTED)),
                Selection::Scenery(d) => out.scenery.push((*d, SELECTED)),
                _ => {}
            }
        }
        if let (Some(w), None, Tool::Select) = (self.hover, &self.drag, self.tool) {
            match self.things_at(ws, map, look.to_screen(w)).first() {
                Some(Selection::Entity(u)) if !self.sel.contains(&Selection::Entity(*u)) => out.things.push((*u, HOVERED)),
                Some(Selection::Scenery(d)) if !self.sel.contains(&Selection::Scenery(*d)) => out.scenery.push((*d, HOVERED)),
                _ => {}
            }
        }
        out
    }

    /// The Terrain tool's *Water's way*: the ways set on the map (an arrow downstream, a ring for
    /// still water), the body picked and the way being dragged (world pixels, `px` a screen pixel).
    fn draw_water_ways(&self, map: &rustpg_engine::map::Map, w: Vec2, px: f32) {
        use gfx::prelude::*;
        use rustpg_engine::map::WaterFlow;
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let (col, dim) = (Color::new(0.45, 0.85, 1.0, 1.0), Color::new(0.45, 0.85, 1.0, 0.25));
        let arrow = |a: Vec2, b: Vec2, col: Color| {
            draw_line(a.x, a.y, b.x, b.y, 3.0 * px, col);
            let d = (b - a).normalize_or_zero() * ts * 0.45;
            let side = vec2(-d.y, d.x) * 0.6;
            for h in [b - d + side, b - d - side] {
                draw_line(b.x, b.y, h.x, h.y, 3.0 * px, col);
            }
        };
        for way in &map.water_ways {
            let at = vec2(way.at.0, way.at.1) * ts;
            match way.way {
                WaterFlow::Still => {
                    draw_circle(at.x, at.y, ts * 0.6, dim);
                    draw_circle_lines(at.x, at.y, ts * 0.6, 3.0 * px, col);
                }
                WaterFlow::Toward(deg) => {
                    let d = rustpg_engine::map::compass(deg) * ts * 1.2;
                    arrow(at - d, at + d, col);
                }
            }
        }
        if let Some(at) = self.water_at {
            draw_circle_lines(at.x, at.y, ts * 0.25, 2.0 * px, Color::new(1.0, 1.0, 1.0, 1.0));
        }
        match &self.drag {
            Some(Drag::WaterWay { from }) if from.distance(w) >= ts * 0.5 => arrow(*from, w, Color::new(1.0, 1.0, 1.0, 1.0)),
            _ => draw_circle_lines(w.x, w.y, ts * 0.25, 1.5 * px, col),
        }
    }

    // ------------------------------------------------------------ drawing

    pub(super) fn draw(&mut self, ws: &mut Workspace, name: &str) {
        if ws.gpu == editor_core::Gpu::No {
            return;
        }
        let started = std::time::Instant::now();
        // (The map is taken out while it is drawn: its overview is refreshed on the way.)
        let current = ws.doc.as_ref().is_some_and(|d| d.map.name == name);
        let Some(mut doc) = (if current { ws.doc.take() } else { ws.parked.remove(name) }) else { return };
        // The models the map shows, loaded side by side before it is drawn (the editor loads a
        // model when it is first shown: one by one as the drawing asks would take longer).
        let needs = rustpg_engine::runtime::needs::map_needs(&ws.project.db, &doc.map, true);
        ws.assets.models.place(&needs);
        if !ws.assets.models.all_loaded(&needs) {
            ws.assets.models.need(&needs);
        }
        if doc.overview.decor_stale {
            doc.overview.refresh_decor(&doc.map, &ws.assets, &ws.project.db);
        }
        {
            let ws = &*ws;
            let scene = self.scene(ws);
            let (w, h) = self.size;
            let mut screen = self.screen.take().unwrap_or_else(|| gfx::Screen::new(w, h, 1.0));
            screen.resize(w, h, 1.0);
            let mut input = std::mem::take(&mut self.input);
            gfx::with_screen(&mut screen, &mut input, || self.draw_map(&scene, ws, &mut doc));
            (self.screen, self.input) = (Some(screen), input);
        }
        if current {
            ws.doc = Some(doc);
        } else {
            ws.parked.insert(name.to_string(), doc);
        }
        self.draw_ms = started.elapsed().as_secs_f32() * 1000.0;
        if rustpg_engine::perf::first("editor first_map_tab") {
            rustpg_engine::perf::say(&format!("editor first_map_tab ms={:.1} took_ms={:.1} map={name}", rustpg_engine::perf::since_start_ms(), self.draw_ms));
            ws.perf_memory("first_map_tab");
        }
    }

    /// A picture of tiles of the map being worked on, as the game shows them: what an agent's
    /// `screenshot_map` asked for. (Names are not written into it: `get_map` has them.)
    pub fn shot(ws: &mut Workspace, spec: &editor_core::mcp::exec::ShotSpec) -> Result<rustpg_engine::imageio::Rgba, String> {
        Self::shot_with(ws, spec, Vec::new())
    }

    /// [`MapView::shot`] with `sel` selected (outlined as the map tab shows a selection).
    fn shot_with(ws: &mut Workspace, spec: &editor_core::mcp::exec::ShotSpec, sel: Vec<Selection>) -> Result<rustpg_engine::imageio::Rgba, String> {
        let Some((x, y, w, h)) = spec.rect else { return Err("a picture of the whole window is taken by the window, not of a map: ask for tiles".into()) };
        if ws.gpu == editor_core::Gpu::No {
            return Err("this editor has no graphics adapter: read the map with get_map instead".into());
        }
        let Some(name) = ws.doc.as_ref().map(|d| d.map.name.clone()) else { return Err("no map is open".into()) };
        let ts = ws.ts();
        let opts = ViewOpts { grid: spec.grid.unwrap_or(false), collision: spec.collision.unwrap_or(false), zones: spec.zones.unwrap_or(false), ..ViewOpts::default() };
        let mut view = MapView { opts, plain_grid: true, sel, ..Default::default() };
        // (A picture doesn't show a water field still being made.)
        view.ground.wait_for_water();
        // The picture's size for the tiles at the zoom asked for (room above for what stands
        // on the northern tiles), at most 2048 pixels a side.
        let (rw, rh) = (w as f32 * ts, h as f32 * ts);
        let full = |zoom: f32| vec2((rw + rh) * zoom / render::iso::UPRIGHT, (rw + rh) * 0.5 * zoom / render::iso::UPRIGHT + 3.0 * ts * zoom);
        let mut zoom = spec.zoom.unwrap_or(1.0).clamp(0.1, 4.0);
        let size = full(zoom);
        zoom *= (2048.0 / size.x.max(size.y)).min(1.0);
        let size = full(zoom);
        view.size = ((size.x.ceil() as u32).max(16), (size.y.ceil() as u32).max(16));
        // (The room above is taken from the middle: the tiles sit that much lower.)
        let center = vec2(x as f32 * ts + rw / 2.0, y as f32 * ts + rh / 2.0);
        view.cam = Some((center, zoom));
        let lift = view.look().pan(vec2(0.0, 1.5 * ts * zoom));
        view.cam = Some((center - lift, zoom));
        // (Figures' poses are made a few a frame: drawn again, with the frame's budget anew,
        // until no new pose was made. Else a figure shows a nearby moment of its pose.)
        let poses = |ws: &Workspace| ws.assets.models.made().1;
        for _ in 0..16 {
            let before = poses(ws);
            ws.assets.models.begin_frame();
            view.draw(ws, &name);
            if poses(ws) == before {
                break;
            }
        }
        let screen = view.screen.as_ref().ok_or("the map could not be drawn")?;
        let img = screen.texture().get_texture_data();
        Ok(rustpg_engine::imageio::Rgba { w: img.width as u32, h: img.height as u32, px: img.bytes })
    }

    fn draw_map(&mut self, scene: &Scene, ws: &Workspace, doc: &mut MapDoc) {
        use gfx::prelude::*;
        // What stands and is selected is outlined in the selection's colour, what a click would
        // select in white (what lies flat is framed below).
        let outlined = self.outlined(ws, &doc.map, scene.look);
        let scene = &Scene { outlined, ..*scene };
        let (ts, look) = (scene.ts(), scene.look);
        let cam = look.ground();
        let view = look.visible();
        let px = 1.0 / look.zoom;
        let time = get_time();
        clear_background(Color::from_rgba(32, 34, 40, 255));
        set_camera(&cam);

        let weather = if self.opts.weather { doc.map.weather } else { rustpg_engine::map::Weather::default() };
        let base = if self.opts.lighting { render::lighting::ambient(doc.map.lighting, self.opts.hour) } else { None };
        // Inside a building: the daylight through the windows, as the game has it (no shadows here).
        let indoors = doc.map.lighting.mode == rustpg_engine::map::LightMode::Indoors;
        render::scene3d::set_indoors(indoors);
        let inside = (indoors && base.is_some()).then(|| {
            let rooms = rustpg_engine::rooms::Rooms::of(&doc.map, scene.db);
            let windows = render::interior::map_windows(&doc.map, scene.db, &scene.assets.models, &rooms);
            let rain = if weather.active() && weather.kind == rustpg_engine::map::WeatherKind::Rain { weather.intensity } else { 0.0 };
            let middle = rooms.at(look.center);
            (render::interior::fills(&windows, &rooms, self.opts.hour, rain), render::interior::patches(&windows, &rooms, self.opts.hour, rain), render::interior::fill_of(&windows, middle, self.opts.hour, rain))
        });
        // (Nothing falls inside a building: the weather is outside, in the windows' light.)
        let weather = if indoors { rustpg_engine::map::Weather::default() } else { weather };
        // Lights only where it is dark (weather alone just tints the daylight), as in the game.
        let hidden = ws.view_marks(&doc.map.name, false);
        let hide = crate::scene::Hide { things: !self.layers[2], scenery: !self.layers[1], uids: hidden.entities.clone(), slots: hidden.slots(&doc.map) };
        let lighting = render::weather::tint_ambient(base, weather).map(|a| if base.is_some() { (a, scene.lights(&doc.map, &hide), scene.window_panes(&doc.map, &hide)) } else { (a, Vec::new(), Vec::new()) });
        let brightness = lighting.as_ref().map_or(1.0, |(c, ..)| (c.r + c.g + c.b) / 3.0);
        let (mw, mh) = (doc.map.width as f32 * ts, doc.map.height as f32 * ts);
        let bg = doc.map.background;
        draw_rectangle(0.0, 0.0, mw, mh, Color::from_rgba(bg[0], bg[1], bg[2], 255));
        // A structure's map: the tiles around its own are room for what hangs over its edge.
        let own = editor_core::structdoc::structure_of(&doc.map.name).map(|_| editor_core::structdoc::own_tiles(&doc.map)).map(|(x, y, w, h)| Rect::new(x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts));
        if let Some(o) = own {
            let dim = Color::from_rgba(32, 34, 40, 170);
            draw_rectangle(0.0, 0.0, mw, o.y, dim);
            draw_rectangle(0.0, o.y + o.h, mw, mh - o.y - o.h, dim);
            draw_rectangle(0.0, o.y, o.x, o.h, dim);
            draw_rectangle(o.x + o.w, o.y, mw - o.x - o.w, o.h, dim);
        }
        if self.opts.parallax {
            render::parallax::draw(scene.assets, &doc.map.parallax, false, view, time as f32);
        }
        let overview = render::visible_tiles(view, ts) > render::OVERVIEW_THRESHOLD;
        if overview {
            doc.overview.draw(&doc.map, ts);
        }
        let map = &doc.map;
        if !overview && self.layers[0] {
            // (The ground is part of the scene, with what lies on it: drawn from here until the
            // scene is collected, `render::scene3d::flats_begin`.)
            render::scene3d::ground(self.ground.scene_ground(map, scene.db, scene.assets, view));
            render::scene3d::flats_begin();
            for z in map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::FishingSpot { .. })) {
                render::fish::draw_shadows(z.pixel_rect(ts), z.shape == ZoneShape::Round, z.uid, time as f32, ts);
            }
        }
        // (In three dimensions the lamps light the scene's surfaces from their sides.)
        if let Some((ambient, lights, _)) = &lighting {
            render::scene3d::lamps(inside.as_ref().map_or(*ambient, |i| i.2), lights, ts, time);
        }
        if let Some((_, patches, _)) = &inside {
            render::scene3d::indoor(patches.clone(), Vec::new());
        }
        let ghosts = self.placing_ghosts(scene, ws);
        scene.draw_objects(map, view, overview, WHITE, matches!(self.tool, Tool::Terrain | Tool::Place), &hide, &ghosts);
        if self.opts.parallax {
            render::parallax::draw(scene.assets, &map.parallax, true, view, time as f32);
        }
        if let Some((ambient, lights, panes)) = lighting {
            let (fills, patches) = inside.as_ref().map_or((&[][..], &[][..]), |i| (&i.0[..], &i.1[..]));
            self.light_pass.get_or_insert_with(LightPass::new).draw_indoors(&cam, ambient, fills, patches, &lights, &panes, ts, time);
            // The lamps' streaks on the water, as the game draws them: after the light map.
            render::scene3d::draw_glow();
            set_camera(&cam);
        }
        if weather.active() && !overview {
            self.weather_fx.update(get_frame_time().min(0.05), weather, map.wind.blowing(map.lighting, weather), view, ts / 32.0);
            self.weather_fx.draw(weather, view, ts / 32.0, brightness);
        }

        // The tiles in view.
        let x0 = (view.x / ts).floor().max(0.0) as u32;
        let y0 = (view.y / ts).floor().max(0.0) as u32;
        let x1 = ((view.x + view.w) / ts).ceil().clamp(0.0, map.width as f32) as u32;
        let y1 = ((view.y + view.h) / ts).ceil().clamp(0.0, map.height as f32) as u32;
        let tile_px = ts * look.zoom;

        if (self.opts.collision || self.tool == Tool::Collision) && tile_px >= 3.0 {
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 * ts, y as f32 * ts);
                    match map.collision_at(x, y) {
                        CollisionOverride::Solid => draw_rectangle(fx, fy, ts, ts, Color::new(1.0, 0.1, 0.1, 0.55)),
                        CollisionOverride::Walkable => draw_rectangle(fx, fy, ts, ts, Color::new(0.2, 1.0, 0.3, 0.3)),
                        CollisionOverride::Auto => {}
                    }
                }
            }
            // The painted ground cell by cell (red: solid, yellow: low such as water), and the
            // hitboxes of solid scenery.
            if !map.ground.is_empty() && tile_px >= 8.0 {
                use rustpg_engine::ground::{MaterialTable, Walk, CELL, CELLS};
                let table = MaterialTable::new(&map.materials, scene.db);
                let c = CELL as f32;
                for cy in (y0 * CELLS) as i32..(y1 * CELLS) as i32 {
                    for cx in (x0 * CELLS) as i32..(x1 * CELLS) as i32 {
                        if map.collision_at(cx as u32 / CELLS, cy as u32 / CELLS) == CollisionOverride::Walkable {
                            continue;
                        }
                        match table.walk_of(map.ground.get(cx, cy)) {
                            Walk::Solid => draw_rectangle(cx as f32 * c, cy as f32 * c, c, c, Color::new(1.0, 0.2, 0.2, 0.3)),
                            Walk::Low => draw_rectangle(cx as f32 * c, cy as f32 * c, c, c, Color::new(1.0, 0.85, 0.1, 0.3)),
                            Walk::Walk => {}
                        }
                    }
                }
            }
            for d in &map.decor {
                let Some(prop) = map.decor_defs.get(d.def as usize).and_then(|id| scene.db.prop(id)).filter(|q| q.solid) else { continue };
                let [w, h] = if prop.turns() { prop.hitbox_facing(d.facing()) } else { prop.hitbox };
                let r = Rect::new(d.x as f32 - w / 2.0, d.y as f32 - h, w, h);
                if r.overlaps(&view) {
                    let c = if prop.low { Color::new(1.0, 0.85, 0.1, 0.9) } else { Color::new(1.0, 0.2, 0.2, 0.9) };
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, c);
                }
            }
            // The edges thin walls cut (0.41): their tiles are walked, the step across the side
            // isn't (as the game plans routes: `decor::thin_wall_edges`): a line on that side.
            let edges = rustpg_engine::decor::thin_wall_edges(map, scene.db, &[]);
            let edge = Color::new(1.0, 0.3, 0.05, 1.0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let e = edges[(y * map.width + x) as usize];
                    let (fx, fy) = (x as f32 * ts, y as f32 * ts);
                    if e & rustpg_engine::decor::EDGE_S != 0 {
                        draw_line(fx, fy + ts, fx + ts, fy + ts, 6.0 * px, edge);
                    }
                    if e & rustpg_engine::decor::EDGE_E != 0 {
                        draw_line(fx + ts, fy, fx + ts, fy + ts, 6.0 * px, edge);
                    }
                }
            }
        }
        if self.opts.grid && tile_px >= 8.0 {
            let (c, width) = if self.plain_grid { (Color::new(1.0, 1.0, 1.0, 0.45), 1.5 * px) } else { (Color::new(1.0, 1.0, 1.0, 0.1), px) };
            for x in x0..=x1 {
                draw_line(x as f32 * ts, y0 as f32 * ts, x as f32 * ts, y1 as f32 * ts, width, c);
            }
            for y in y0..=y1 {
                draw_line(x0 as f32 * ts, y as f32 * ts, x1 as f32 * ts, y as f32 * ts, width, c);
            }
        }
        if let Some(o) = own {
            draw_rectangle_lines(o.x, o.y, o.w, o.h, 2.0 * px, Color::new(1.0, 1.0, 1.0, 0.45));
        }
        if self.opts.zones {
            for z in map.zones.iter().filter(|z| !hidden.zones.contains(&z.uid)) {
                let c = zone_color(&z.kind);
                let selected = self.sel.contains(&Selection::Zone(z.uid));
                draw_zone(z, ts, Some(Color::new(c.r, c.g, c.b, if selected { 0.34 } else { 0.2 })), if selected { 3.0 * px } else { 1.5 * px }, if selected { YELLOW } else { c });
            }
            for e in rustpg_engine::map::Edge::ALL {
                if let Some(r) = map.edges.strip_rect(e, map.width, map.height, ts) {
                    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.2, 1.0, 0.4, 0.18));
                }
            }
        }

        // The selection: the outline round what stands (drawn by the scene, its line laid now), a
        // frame round what lies flat, and what blocks the way under a single one; a region of
        // tiles as a frame on the ground.
        render::scene3d::draw_outline();
        set_camera(&cam);
        for s in &self.sel {
            if let Selection::Region((x, y, w, h)) = *s {
                let (x, y, w, h) = (x as f32 * ts, y as f32 * ts, w as f32 * ts, h as f32 * ts);
                draw_rectangle(x, y, w, h, Color::new(1.0, 0.9, 0.3, 0.12));
                draw_rectangle_lines(x, y, w, h, 3.0 * px, YELLOW);
            }
            if let Selection::Scenery(d) = s {
                let (r, flat) = scene.decor_rect(map, d);
                if flat {
                    draw_rectangle_lines(r.x - px, r.y - px, r.w + 2.0 * px, r.h + 2.0 * px, 2.0 * px, SELECTED);
                }
            }
            let Selection::Entity(uid) = s else { continue };
            let Some(e) = map.entity(*uid) else { continue };
            if self.sel.len() == 1 {
                if let Some(hb) = scene.entity_hitbox(e) {
                    draw_rectangle(hb.x, hb.y, hb.w, hb.h, Color::new(1.0, 0.5, 0.1, 0.25));
                    draw_rectangle_lines(hb.x, hb.y, hb.w, hb.h, 1.5 * px, ORANGE);
                }
            }
            if lies_flat(scene, e) {
                let r = scene.entity_rect(e);
                scene.standing(vec2(e.x, e.y), || draw_rectangle_lines(r.x - px, r.y - px, r.w + 2.0 * px, r.h + 2.0 * px, 2.0 * px, SELECTED));
            }
        }

        // The selected character's patrol route (joined waypoints, an arrow the way it walks)
        // and daily schedule (dashed, in the order of the hours); the labels are egui's.
        if let [Selection::Entity(uid)] = self.sel.as_slice() {
            if let Some(e) = map.entity(*uid) {
                let mid = |x: i32, y: i32| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
                if let Some(r) = &e.patrol {
                    let col = Color::new(0.3, 0.95, 1.0, 0.85);
                    let n = r.points.len();
                    let closes = r.mode == rustpg_engine::entity::PatrolMode::Loop && n > 2;
                    for k in 0..n.saturating_sub(1) + usize::from(closes) {
                        let (a, b) = (mid(r.points[k].0, r.points[k].1), mid(r.points[(k + 1) % n].0, r.points[(k + 1) % n].1));
                        draw_line(a.x, a.y, b.x, b.y, 2.0 * px, col);
                        let (m, d) = (a.lerp(b, 0.5), (b - a).normalize_or_zero() * 6.0 * px);
                        let nrm = vec2(-d.y, d.x);
                        draw_triangle(m + d, m - d + nrm, m - d - nrm, col);
                    }
                    for p in &r.points {
                        let q = mid(p.0, p.1);
                        draw_circle(q.x, q.y, 5.0 * px, Color::new(0.05, 0.2, 0.3, 0.9));
                        draw_circle_lines(q.x, q.y, 5.0 * px, 1.5 * px, col);
                    }
                }
                let mut stops: Vec<&rustpg_engine::entity::ScheduleStop> = e.schedule.iter().filter(|s| s.map.is_empty() || s.map == map.name).collect();
                stops.sort_by(|a, b| a.hour.total_cmp(&b.hour));
                let col = Color::new(1.0, 0.72, 0.25, 0.85);
                let n = stops.len();
                for k in 0..if n > 2 { n } else { n.saturating_sub(1) } {
                    let (a, b) = (mid(stops[k].x, stops[k].y), mid(stops[(k + 1) % n].x, stops[(k + 1) % n].y));
                    let (len, dir) = (a.distance(b), (b - a).normalize_or_zero());
                    let mut d = 0.0;
                    while d < len {
                        let (p0, p1) = (a + dir * d, a + dir * (d + 7.0 * px).min(len));
                        draw_line(p0.x, p0.y, p1.x, p1.y, 2.0 * px, col);
                        d += 12.0 * px;
                    }
                }
                for s in &stops {
                    let q = mid(s.x, s.y);
                    draw_circle(q.x, q.y, 4.0 * px, col);
                }
            }
        }

        // A cut-scene's moment: each actor where it is then (a walker's ring thin). (The
        // camera's frame is the screen's, drawn with the names.)
        if let Some(scrub) = &self.scrub {
            let col = Color::new(1.0, 0.55, 0.85, 1.0);
            for (_, t, walking) in &scrub.actors {
                let c = vec2((t.x + 0.5) * ts, (t.y + 0.5) * ts);
                draw_circle(c.x, c.y, 14.0 * px.max(1.0 / 3.0), Color::new(0.3, 0.05, 0.25, 0.55));
                draw_circle_lines(c.x, c.y, 14.0 * px.max(1.0 / 3.0), if *walking { 2.0 } else { 3.5 } * px, col);
            }
        }

        // The tiles marked for a roof, with their outline.
        if self.tool == Tool::Build && self.build.mode == BuildMode::Roof {
            let (cells, col) = (&self.build.cells, Color::new(1.0, 0.85, 0.2, 0.9));
            for &(x, y) in cells {
                let (cx, cy) = (x as f32 * ts, y as f32 * ts);
                draw_rectangle(cx, cy, ts, ts, Color::new(0.85, 0.35, 0.25, 0.35));
                for (n, a, b) in [((x, y - 1), (cx, cy), (cx + ts, cy)), ((x, y + 1), (cx, cy + ts), (cx + ts, cy + ts)), ((x - 1, y), (cx, cy), (cx, cy + ts)), ((x + 1, y), (cx + ts, cy), (cx + ts, cy + ts))] {
                    if !cells.contains(&n) {
                        draw_line(a.0, a.1, b.0, b.1, 2.0 * px, col);
                    }
                }
            }
        }

        // What the tool is about to do.
        if let Some(w) = self.hover {
            let tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
            let (fx, fy) = (tile.0 as f32 * ts, tile.1 as f32 * ts);
            match (&self.drag, self.tool) {
                (Some(Drag::Region { from }), _) => {
                    let (rx, ry, rw, rh) = rect_of(*from, tile);
                    draw_rectangle(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, Color::new(1.0, 0.9, 0.3, 0.16));
                    draw_rectangle_lines(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, 2.0 * px, YELLOW);
                }
                (Some(Drag::NewZone { from, .. }), _) => {
                    let (rx, ry, rw, rh) = rect_of(*from, tile);
                    if self.zone_round {
                        // (The rectangle faintly, the round zone in it.)
                        draw_rectangle_lines(rx as f32 * ts, ry as f32 * ts, rw as f32 * ts, rh as f32 * ts, px, Color::new(0.35, 0.75, 1.0, 0.5));
                    }
                    let shape = if self.zone_round { ZoneShape::Round } else { ZoneShape::Rectangle };
                    let new = rustpg_engine::map::Zone { uid: 0, name: String::new(), x: rx.max(0) as u32, y: ry.max(0) as u32, w: rw as u32, h: rh as u32, kind: ZoneKind::Trigger, triggers: Vec::new(), loot: None, shape };
                    draw_zone(&new, ts, Some(Color::new(0.35, 0.75, 1.0, 0.18)), 2.0 * px, SKYBLUE);
                }
                (_, Tool::Place) => {
                    let ghost = crate::scene::GHOST;
                    match &self.place {
                        Some((RefKind::Structure, id)) => {
                            if let Some(def) = scene.db.structure(id) {
                                let (ox, oy) = (tile.0 - (def.w as i32 - 1) / 2, tile.1 - (def.h as i32 - 1) / 2);
                                draw_ghost(&mut self.ghost, scene, def, (ox, oy));
                                set_camera(&cam);
                                draw_rectangle_lines(ox as f32 * ts, oy as f32 * ts, def.w as f32 * ts, def.h as f32 * ts, 2.0 * px, Color::new(0.4, 1.0, 0.55, 0.8));
                            }
                        }
                        Some((RefKind::Scatter, _)) => draw_circle_lines(w.x, w.y, self.scatter_size, 1.5 * px, Color::new(0.4, 1.0, 0.5, 1.0)),
                        // *Along a line* (0.43): the line as it will be placed (the corners clicked, the rubber band to the
                        // pointer; held to rows and columns for what keeps quarter turns) and the pieces where they will
                        // stand, at their real angle.
                        Some((RefKind::Prop, id)) if self.place_along => {
                            let to = self.along_end(ws, w);
                            let from = match &self.drag {
                                Some(Drag::Along { from, .. }) => Some(*from),
                                _ => None,
                            };
                            let line = self.along_line(ws, id, from, to);
                            if let Some(def) = scene.db.prop(id) {
                                if line.len() >= 2 && line.windows(2).any(|q| q[0].distance(q[1]) >= 1.0) {
                                    let turn = rustpg_engine::decor::total_degrees(self.place_turn, self.place_angle);
                                    if let Ok(pieces) = ws.along_pieces(id, &line, self.along_step_px(ws), turn) {
                                        // (The pieces themselves are in the scene: `placing_ghosts`. Each one's turned
                                        // footprint here, where it will block.)
                                        for piece in &pieces {
                                            let facing = rustpg_engine::decor::turn_facing(if def.turns() { rustpg_engine::decor::split_degrees(piece.degrees).0 } else { 0 });
                                            let middle = rustpg_engine::decks::prop_middle(def, piece.feet, facing, false);
                                            let (sin, cos) = (piece.degrees as f32).to_radians().sin_cos();
                                            let [hw, hh] = [def.hitbox[0] / 2.0, def.hitbox[1] / 2.0];
                                            let corner = |x: f32, y: f32| middle + vec2(x * cos - y * sin, x * sin + y * cos);
                                            let c = [corner(-hw, -hh), corner(hw, -hh), corner(hw, hh), corner(-hw, hh)];
                                            for k in 0..4 {
                                                let (a, b) = (c[k], c[(k + 1) % 4]);
                                                draw_line(a.x, a.y, b.x, b.y, 1.0 * px, Color::new(1.0, 0.9, 0.2, 0.9));
                                            }
                                        }
                                    }
                                }
                                // The line itself: the parts set solid, the one to the pointer fainter; a ring at each corner.
                                for (k, q) in line.windows(2).enumerate() {
                                    let set = k + 1 < self.along_corners.len() || (self.along_corners.is_empty() && from.is_some());
                                    draw_line(q[0].x, q[0].y, q[1].x, q[1].y, 2.0 * px, if set { YELLOW } else { Color::new(1.0, 0.9, 0.2, 0.6) });
                                }
                                for q in &line {
                                    draw_circle_lines(q.x, q.y, 3.0 * px, 1.5 * px, YELLOW);
                                }
                            }
                        }
                        Some((RefKind::Prop, id)) if !ws.prop_acts(id) => {
                            if scene.db.prop(id).is_some() {
                                // (A window goes onto the wall piece under the pointer, turned to its face.)
                                let at = self.scenery_ghost_spot(ws, id, w).0;
                                if let Some(Drag::Row { from }) = &self.drag {
                                    // The row runs along the longer way, as it will be put down.
                                    let a = ws.scenery_spot(id, *from);
                                    let b = if (at.x - a.x).abs() >= (at.y - a.y).abs() { vec2(at.x, a.y) } else { vec2(a.x, at.y) };
                                    draw_line(a.x, a.y, b.x, b.y, 3.0 * px, YELLOW);
                                }
                                // (The prop itself is in the scene: `placing_ghosts`.)
                                draw_circle_lines(at.x, at.y, 3.0 * px, 1.5 * px, YELLOW);
                            }
                        }
                        Some((kind, def)) => {
                            if let Some(ek) = entity_kind(*kind) {
                                // (A wall torch on the wall under the pointer, turned to its face.)
                                let (feet, facing) = ws.entity_place(ek, def, w, Snap::of_keys(self.shift, self.ctrl), self.place_turn);
                                // (Turned before it is put down: R.)
                                let prop = scene.db.prop(def);
                                let facing = facing.or_else(|| prop.filter(|q| q.turns() && self.place_turn > 0).map(|_| rustpg_engine::decor::turn_facing(self.place_turn)));
                                let place_angle = if prop.is_some_and(|q| q.turns_freely()) { self.place_angle as f32 } else { 0.0 };
                                let facing = if place_angle != 0.0 { facing.or(Some(rustpg_engine::entity::Facing::Down)) } else { facing };
                                // (A prop turned is in the scene, at its real angle: `placing_ghosts`.)
                                if facing.is_none() || prop.is_none() {
                                    scene.standing(feet, || scene.draw_def(ek, def, feet, ghost));
                                }
                                draw_circle_lines(feet.x, feet.y, 3.0 * px, 1.5 * px, YELLOW);
                            }
                        }
                        None => draw_rectangle_lines(fx, fy, ts, ts, px, Color::new(1.0, 1.0, 1.0, 0.25)),
                    }
                }
                (_, Tool::Build) => {
                    let col = Color::new(1.0, 0.85, 0.2, 0.9);
                    let b = &self.build;
                    let wall = scene.db.prop(&b.wall).filter(|d| build::is_wall(d));
                    match (&self.drag, b.mode) {
                        // The rectangle a room, a house or a roof will stand on.
                        (Some(Drag::BuildRect { from }), mode) => {
                            let r = build::drag_rect(*from, w, ts);
                            if b.round && matches!(mode, BuildMode::Room | BuildMode::House) {
                                // (The rectangle faintly, the round room or house in it.)
                                let c = r.center();
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, px, Color::new(1.0, 0.85, 0.2, 0.5));
                                draw_ellipse(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, Color::new(1.0, 0.85, 0.2, 0.15));
                                draw_ellipse_lines(c.x, c.y, r.w / 2.0, r.h / 2.0, 0.0, 3.0 * px, col);
                            } else {
                                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 0.85, 0.2, 0.15));
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0 * px, col);
                            }
                        }
                        // A straight wall (Shift) from where the drag began.
                        (Some(Drag::Wall { last: None, from, .. }), _) => {
                            let a = vec2(build::edge(from.x, ts), build::edge(from.y, ts));
                            let e = if (w.x - from.x).abs() >= (w.y - from.y).abs() { vec2(build::edge(w.x, ts), a.y) } else { vec2(a.x, build::edge(w.y, ts)) };
                            draw_line(a.x, a.y, e.x, e.y, 4.0 * px, col);
                        }
                        (_, BuildMode::Roof) if b.roof_draw != RoofDraw::Rectangle => draw_rectangle_lines(fx, fy, ts, ts, 2.0 * px, col),
                        // The stair's tile (going up, the two it rises over north of it).
                        (_, BuildMode::Level) => {
                            draw_rectangle_lines(fx, fy, ts, ts, 3.0 * px, col);
                            if b.level_up {
                                draw_rectangle_lines(fx, fy - 2.0 * ts, ts, 2.0 * ts, 1.5 * px, Color::new(1.0, 0.85, 0.2, 0.5));
                            }
                        }
                        (_, BuildMode::Doors) => {
                            // What a click would change.
                            if let Some(hit) = ws.build_pick(w, |d| build::is_wall(d) || build::is_house(d)) {
                                if hit.prop.building.as_ref().is_some_and(|b| b.round) {
                                    let c = hit.rect.center();
                                    draw_ellipse_lines(c.x, c.y, hit.rect.w / 2.0, hit.rect.h / 2.0, 0.0, 3.0 * px, col);
                                } else {
                                    draw_rectangle_lines(hit.rect.x, hit.rect.y, hit.rect.w, hit.rect.h, 3.0 * px, col);
                                }
                            }
                        }
                        (_, BuildMode::Walls) => match wall {
                            // Where the wall starts: a thick one's tile, a thin one's corner.
                            Some(def) if !build::thin(def) => {
                                let c = build::point_px(def, build::wall_point(def, w, ts), ts);
                                draw_rectangle_lines(c.x - ts / 2.0, c.y - ts / 2.0, ts, ts, 2.0 * px, col);
                            }
                            _ => draw_circle(build::edge(w.x, ts), build::edge(w.y, ts), 4.0 * px, col),
                        },
                        _ => draw_circle(build::edge(w.x, ts), build::edge(w.y, ts), 4.0 * px, col),
                    }
                }
                (_, Tool::Terrain) => {
                    let erase = self.shift || self.material.as_deref() == Some("");
                    let col = if erase { RED } else { Color::new(0.4, 1.0, 0.5, 1.0) };
                    let fill = Color::new(col.r, col.g, col.b, 0.25);
                    let (r, brush) = (self.brush.size, self.brush);
                    let square = |a: Vec2, b: Vec2| {
                        let (lo, hi) = (a.min(b), a.max(b));
                        draw_rectangle(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, fill);
                        draw_rectangle_lines(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y, 1.5 * px, col);
                    };
                    let round = Brush { snap: brush.snap || self.ctrl, ..brush };
                    match (&self.drag, self.ground_mode) {
                        (Some(Drag::GroundShape { from, .. }), GroundMode::Rect) => square(brush.corner(*from), brush.corner(w)),
                        (Some(Drag::GroundShape { from, .. }), m) if m.round() => {
                            let (c, r) = round.ellipse(*from, w, m == GroundMode::Circle);
                            if self.ground_ring {
                                let (o, i) = (r + Vec2::splat(brush.size), (r - Vec2::splat(brush.size)).max(Vec2::ZERO));
                                draw_ellipse_lines(c.x, c.y, o.x, o.y, 0.0, 1.5 * px, col);
                                draw_ellipse_lines(c.x, c.y, i.x, i.y, 0.0, 1.5 * px, col);
                                draw_ellipse_lines(c.x, c.y, r.x, r.y, 0.0, (brush.size * 2.0).max(px), Color::new(col.r, col.g, col.b, 0.3));
                            } else {
                                draw_ellipse(c.x, c.y, r.x, r.y, 0.0, fill);
                                draw_ellipse_lines(c.x, c.y, r.x, r.y, 0.0, 1.5 * px, col);
                            }
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, m) if m.round() => {
                            let c = round.middle(w);
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, GroundMode::Water) => self.draw_water_ways(map, w, px),
                        (_, GroundMode::Smooth) => {
                            let blue = Color::new(0.5, 0.8, 1.0, 1.0);
                            draw_circle(w.x, w.y, r, Color::new(blue.r, blue.g, blue.b, 0.15));
                            draw_circle_lines(w.x, w.y, r, 1.5 * px, blue);
                        }
                        (Some(Drag::GroundShape { from, .. }), _) => {
                            let (a, b) = (brush.line_end(*from), brush.line_end(w));
                            draw_line(a.x, a.y, b.x, b.y, (r * 2.0).max(px), Color::new(col.r, col.g, col.b, 0.35));
                            draw_circle_lines(a.x, a.y, r, 1.5 * px, col);
                            draw_circle_lines(b.x, b.y, r, 1.5 * px, col);
                        }
                        (_, GroundMode::Rect) => {
                            let c = brush.corner(w);
                            draw_circle(c.x, c.y, 3.0 * px, col);
                        }
                        (_, GroundMode::Fill) => {
                            let c = rustpg_engine::ground::CELL as f32;
                            draw_rectangle_lines((w.x / c).floor() * c, (w.y / c).floor() * c, c, c, 2.0 * px, col);
                        }
                        (_, GroundMode::Line) => {
                            let a = brush.line_end(w);
                            draw_circle_lines(a.x, a.y, r, 1.5 * px, col);
                        }
                        _ if brush.square => {
                            let (a, b) = brush.square_at(w);
                            square(a, b);
                        }
                        _ => draw_circle_lines(w.x, w.y, r, 1.5 * px, col),
                    }
                }
                (None, Tool::Select) => {
                    // What a click would select.
                    let at = look.to_screen(w);
                    match self.things_at(ws, map, at).first() {
                        // (What stands is outlined by the scene: `Self::outlined`; what lies flat is framed.)
                        Some(Selection::Entity(uid)) if !self.sel.contains(&Selection::Entity(*uid)) => {
                            if let Some(e) = map.entity(*uid).filter(|e| lies_flat(scene, e)) {
                                let r = scene.entity_rect(e);
                                scene.standing(vec2(e.x, e.y), || draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, HOVERED));
                            }
                        }
                        Some(Selection::Scenery(d)) if !self.sel.contains(&Selection::Scenery(*d)) => {
                            let (r, flat) = scene.decor_rect(map, d);
                            if flat {
                                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5 * px, HOVERED);
                            }
                        }
                        Some(Selection::Zone(uid)) if !self.sel.contains(&Selection::Zone(*uid)) => {
                            if let Some(z) = map.zones.iter().find(|z| z.uid == *uid) {
                                draw_zone(z, ts, None, 1.5 * px, Color::new(1.0, 1.0, 1.0, 0.8));
                            }
                        }
                        Some(_) => {}
                        None => draw_rectangle_lines(fx, fy, ts, ts, px, Color::new(1.0, 1.0, 1.0, 0.25)),
                    }
                }
                (None, Tool::Zones | Tool::Collision) => draw_rectangle_lines(fx, fy, ts, ts, 1.5 * px, Color::new(1.0, 1.0, 1.0, 0.6)),
                _ => {}
            }
        }
        draw_rectangle_lines(0.0, 0.0, mw, mh, 2.0 * px, Color::new(1.0, 1.0, 1.0, 0.5));
        set_default_camera();
    }

    /// What egui writes and draws over the picture: names, the selection box, the handles.
    pub(super) fn labels(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let Some(doc) = doc_of(p.ws, name) else { return };
        let (ts, look) = (p.ws.ts(), self.look());
        let painter = ui.painter_at(self.rect);
        let canvas = self.rect;
        let font = egui::FontId::proportional(12.0);
        let tag = |at: egui::Pos2, text: &str, color: egui::Color32, back: egui::Color32| {
            let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
            let mut r = egui::Rect::from_center_size(at, galley.size() + egui::vec2(8.0, 3.0));
            // (A label that would show in part shows whole inside the canvas: near its edge it
            // was cut off, "to_village > village:house_door" read "e:house_door".)
            if canvas.intersects(r) {
                r = r.translate(inside(r, canvas.shrink(2.0)));
            }
            painter.rect_filled(r, 3.0, back);
            painter.galley(r.min + egui::vec2(4.0, 1.5), galley, color);
        };
        let back = egui::Color32::from_black_alpha(150);
        let hidden = p.ws.view_marks(name, false);
        if self.opts.zones {
            for z in doc.map.zones.iter().filter(|z| !hidden.zones.contains(&z.uid)) {
                let selected = self.sel.contains(&Selection::Zone(z.uid));
                let r = z.pixel_rect(ts);
                if r.w * look.zoom > 26.0 || selected {
                    let c = zone_color(&z.kind);
                    tag(self.to_points(look.to_screen(r.center())), &zone_label(z), if selected { egui::Color32::YELLOW } else { c32(Color::new(c.r * 0.5 + 0.5, c.g * 0.5 + 0.5, c.b * 0.5 + 0.5, 1.0)) }, back);
                }
            }
        }
        if look.zoom >= 1.2 {
            let view = look.visible();
            for e in doc.map.entities.iter().filter(|e| !e.name.is_empty() && view.contains(vec2(e.x, e.y)) && self.layers[2] && !hidden.entities.contains(&e.uid)) {
                tag(self.to_points(look.to_screen(vec2(e.x, e.y))) + egui::vec2(0.0, 9.0), &e.name, egui::Color32::from_rgb(255, 255, 160), egui::Color32::from_black_alpha(110));
            }
        }
        if let [Selection::Entity(uid)] = self.sel.as_slice() {
            if let Some(e) = doc.map.entity(*uid) {
                let mid = |x: i32, y: i32| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
                for (k, pt) in e.patrol.iter().flat_map(|r| r.points.iter().enumerate()) {
                    tag(self.to_points(look.to_screen(mid(pt.0, pt.1))) - egui::vec2(0.0, 12.0), &(k + 1).to_string(), egui::Color32::from_rgb(120, 240, 255), back);
                }
                for s in e.schedule.iter().filter(|s| s.map.is_empty() || s.map == doc.map.name) {
                    let text = if s.inside { format!("{} in", s.time_text()) } else { s.time_text() };
                    tag(self.to_points(look.to_screen(mid(s.x, s.y))) - egui::vec2(0.0, 12.0), &text, egui::Color32::from_rgb(255, 200, 110), back);
                }
            }
        }
        if let Some(scrub) = &self.scrub {
            for (who, t, _) in &scrub.actors {
                tag(self.to_points(look.to_screen(vec2((t.x + 0.5) * ts, (t.y + 0.5) * ts))) - egui::vec2(0.0, 16.0), who, egui::Color32::from_rgb(255, 150, 220), back);
            }
            // What the camera frames: the game's window (1280 x 720 at the normal view size)
            // around its middle, as big here as this view shows the world.
            if let Some((c, zoom)) = scrub.camera {
                let game = render::iso::normal_scale(1280.0, 720.0) * render::iso::UPRIGHT * zoom.max(0.1);
                let size = egui::vec2(1280.0, 720.0) * (look.zoom / game) / self.ppp;
                let mid = self.to_points(look.to_screen(vec2((c.x + 0.5) * ts, (c.y + 0.5) * ts)));
                let frame = egui::Rect::from_center_size(mid, size);
                painter.rect_stroke(frame, 0.0, egui::Stroke::new(2.0, egui::Color32::from_rgb(100, 215, 255)), egui::StrokeKind::Inside);
                tag(frame.center_top() + egui::vec2(0.0, 10.0), "the camera", egui::Color32::from_rgb(100, 215, 255), back);
            }
        }
        for (_, h, _) in self.handles(p.ws, &doc.map) {
            let c = self.to_points(h);
            painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 2.0, egui::Color32::YELLOW);
            painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 2.0, egui::Stroke::new(1.0, egui::Color32::BLACK), egui::StrokeKind::Inside);
        }
        if let (Some(Drag::Box { from, .. }), Some(w)) = (&self.drag, self.hover) {
            let r = egui::Rect::from_two_pos(self.to_points(*from), self.to_points(look.to_screen(w)));
            painter.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(255, 220, 60, 28));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.5, egui::Color32::YELLOW), egui::StrokeKind::Inside);
        }
        // Where the pointer is, in tiles.
        if let Some(w) = self.hover {
            let tile = ((w.x / ts).floor() as i32, (w.y / ts).floor() as i32);
            if doc.map.in_bounds(tile.0, tile.1) {
                painter.text(self.rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, format!("{}, {}", tile.0, tile.1), font.clone(), egui::Color32::from_white_alpha(200));
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::mapview::ui_tests::copy;

    /// A selected thing is outlined along its shape in the selection's colour (0.42; a box before),
    /// also turned: the house drawn with a prop that stands (not flat on the floor) turned by 30
    /// degrees and selected outlines it in [`SELECTED`] alone, and the picture gains the outline's
    /// gold where the picture without the selection has none. Needs a graphics adapter.
    #[test]
    fn a_selected_thing_is_outlined_along_its_shape() {
        let required = crate::golden::gpu_required();
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-outline", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::Yes).unwrap();
        ws.open_map("house");
        let db = ws.project.db.clone();
        let doc = ws.doc.as_mut().unwrap();
        let (w, h) = (doc.map.width, doc.map.height);
        // (A prop with a model that stands upright and turns freely: a chair, a table, a chest.)
        let e = doc
            .map
            .entities
            .iter_mut()
            .find(|e| e.kind == rustpg_engine::entity::EntityKind::Prop && db.prop(&e.def).is_some_and(|d| d.turns_freely() && !d.model.is_empty() && !d.flat))
            .expect("a prop that turns freely in the house");
        e.angle = 30;
        let (uid, def) = (e.uid, e.def.clone());
        let spec = editor_core::mcp::exec::ShotSpec { rect: Some((0, 0, w, h)), zoom: Some(1.0), grid: None, collision: None, zones: None, text: String::new() };
        let plain = MapView::shot(&mut ws, &spec).expect("the house is drawn");
        assert_eq!(rustpg_engine::render::scene3d::outlined_last(), None, "nothing selected: nothing outlined");
        let selected = MapView::shot_with(&mut ws, &spec, vec![Selection::Entity(uid)]).expect("the house is drawn");
        let (colours, rect) = rustpg_engine::render::scene3d::outlined_last().expect("the selection is outlined");
        assert_eq!(colours, vec![SELECTED], "the {def} in the selection's colour");
        assert!(rect.w > 4.0 && rect.h > 4.0 && rect.w < 400.0 && rect.h < 400.0, "the {def}'s part of the picture: {rect:?}");
        // The outline's gold, where the plain picture has none.
        let gold = |px: &[u8]| px[0] > 220 && (180..=235).contains(&px[1]) && px[2] < 110;
        let gained = selected.px.chunks(4).zip(plain.px.chunks(4)).filter(|(a, b)| gold(a) && !gold(b)).count();
        assert!(gained > 40, "the {def}'s outline: {gained} gold pixels more");
        if let Ok(out) = std::env::var("RUSTPG_OUTLINE_SHOT") {
            std::fs::write(out, selected.encode().unwrap()).unwrap();
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A label near the canvas's edge is moved inside it, whole; one that fits stays put.
    #[test]
    fn a_label_is_kept_inside_the_canvas() {
        let canvas = egui::Rect::from_min_max(egui::pos2(100.0, 50.0), egui::pos2(600.0, 400.0));
        let at = |x: f32, y: f32, w: f32| egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(w, 16.0));
        assert_eq!(inside(at(300.0, 200.0, 120.0), canvas), egui::Vec2::ZERO);
        // Cut off at the left: moved right until its left edge is the canvas's.
        let r = at(120.0, 200.0, 120.0);
        assert_eq!(r.translate(inside(r, canvas)).min.x, 100.0);
        // At the right and the bottom: moved back in.
        let r = at(590.0, 398.0, 120.0);
        let moved = r.translate(inside(r, canvas));
        assert_eq!((moved.max.x, moved.max.y), (600.0, 400.0));
        // Wider than the canvas: its start is kept in view.
        let r = at(150.0, 200.0, 900.0);
        assert_eq!(r.translate(inside(r, canvas)).min.x, 100.0);
    }
}
