//! What a map's first drawn frame would make, made before it: while the map is entered (behind the
//! loading or the fade, [`Game::prepare_view`]) and, for a map change, already during the frames of
//! the fade-out ([`Game::prepare_arrival`]). The first frame of a map used to make the ground's
//! atlas of its materials (200 ms of a debug build's frame on the village: its mipmaps), the cell
//! textures and the water's field, and every model's shape for the see-through cover and its mesh
//! and texture on the card (130 ms there).
//!
//! During the fade-out, one step a frame: the map read beside the frame (`mapread.rs`) is taken as
//! soon as its thread is done; the ground's atlas of its materials is made on a thread of its own
//! when the card hasn't one, and sent to the card when it is done; the models the map needs are asked of the loader
//! first of everything (its workers load them beside the frame); once they have arrived, the still
//! meshes of the props and decorations round the arrival are made on a thread of their own (posed,
//! skinned, their textures' mipmaps), and on another the textures of its figures in their colours
//! and of the items they hold (a figure's first pose made its texture: 10 to 15 ms of a debug
//! build's frame); the frames then send them to the card a few milliseconds' worth at a time. The screen stays black a little longer when that isn't done at the black point
//! ([`ARRIVAL_WAIT`]); what still isn't done then is done there ([`Game::prepare_view`]).

use gfx::prelude::*;

use super::Game;
use crate::entity::EntityKind;
use crate::map::Map;
use crate::render::{self, model::Need};

/// Milliseconds of a fade-out frame that sending models made ahead to the card may take.
const UPLOAD_MS: f64 = 6.0;
/// Seconds the screen may stay black after the fade-out while the map ahead isn't ready yet (its
/// read, its ground's atlas, its models: a debug build reads the village in about 300 ms, longer
/// than the fade). What still isn't done then is done in the frame the map is entered.
pub(super) const ARRIVAL_WAIT: f32 = 1.0;
/// Workers loading a map's models during its fade-out.
const LOADING_THREADS: usize = 4;

/// A map change being made ready during its fade-out ([`Game::prepare_arrival`]).
#[derive(Default)]
pub(super) struct ArrivalPrep {
    /// The map, and where the party arrives on it.
    map: String,
    arrival: Option<super::Arrival>,
    /// The ground's atlas of a map kept in the cache, made on a thread.
    atlas: Option<std::thread::JoinHandle<render::ground::AtlasMade>>,
    /// Its water field was made (or it has none).
    water: bool,
    /// The minimap's picture of it was begun beside the frame (`minipre.rs`).
    minimap: bool,
    /// The models it needs, asked of the loader (None: not yet).
    needs: Option<Vec<Need>>,
    /// The still meshes being made on a thread, and those made, waiting for the card.
    making: Option<std::thread::JoinHandle<Vec<render::scene3d::ModelMade>>>,
    made: Vec<render::scene3d::ModelMade>,
    /// Everything asked for was made.
    done: bool,
    /// When it started (seconds), for `[perf] map step=arrival_ready`.
    started: f64,
    /// Models made and sent to the card.
    models: usize,
    /// The still meshes round the arrival were asked for (its models had all arrived).
    stills: bool,
    /// The textures of its figures and items being made on a thread, and those made, waiting for
    /// the card.
    texturing: Option<std::thread::JoinHandle<Vec<render::model::TextureMade>>>,
    textures: Vec<render::model::TextureMade>,
    /// The stages said (`[perf] map step=arrival_stage`), each once.
    said: Vec<&'static str>,
}

impl ArrivalPrep {
    /// `[perf] map step=arrival_stage ms=SINCE_STARTED map=M stage=NAME`: when each part of the arrival
    /// was reached (the map taken, its atlas on the card, its water started, its models asked and
    /// arrived, the stills and textures made and sent), once each.
    fn stage(&mut self, name: &'static str) {
        if crate::perf::on() && !self.said.contains(&name) {
            self.said.push(name);
            crate::perf::step("map", "arrival_stage", (crate::sys::now_secs() - self.started) * 1000.0, &format!("map={} stage={name}", self.map));
        }
    }
}

impl Game {
    /// Starts making map `name` ready during the fade-out that leads there (its read beside the
    /// frame was started already, unless the map is kept in the cache).
    pub(super) fn start_arrival(&mut self, name: &str, arrival: &super::Arrival) {
        if name.is_empty() || name == self.loaded.map.name {
            self.map_change.prep = None;
            return;
        }
        let mut prep = ArrivalPrep { map: name.to_string(), arrival: Some(arrival.clone()), started: crate::sys::now_secs(), ..Default::default() };
        // (A coarser plan waiting for the view to settle is taken now: the map ahead is made with it.)
        self.settle_detail();
        self.start_atlas(&mut prep);
        self.map_change.prep = Some(prep);
    }

    /// The ground's atlas of the map ahead made on a thread, once the map is here (read or kept in
    /// the cache), when the card hasn't one for its materials.
    fn start_atlas(&self, prep: &mut ArrivalPrep) {
        if let Some(m) = self.map_change.cache.iter().find(|m| m.name == prep.map) {
            if !m.ground.is_empty() && self.painters.ground.wants(m, &self.project.db, self.assets.generation) {
                let (materials, inputs) = (m.materials.clone(), render::ground::AtlasInputs::of(&self.assets, &self.project.db));
                prep.atlas = std::thread::Builder::new().name("rustpg-ground-atlas".into()).spawn(crate::say::carried(move || render::ground::build_atlas(&materials, &inputs))).ok();
            }
        }
    }

    /// Whether the map ahead is ready (or nothing is being made ready).
    pub(super) fn arrival_ready(&self) -> bool {
        self.map_change.prep.as_ref().is_none_or(|p| p.done)
    }

    /// One step of making the map ahead ready, in a frame of the fade-out (see the module's notes).
    pub(super) fn prepare_arrival(&mut self) {
        let Some(mut prep) = self.map_change.prep.take() else { return };
        self.arrival_step(&mut prep);
        self.map_change.prep = Some(prep);
    }

    fn arrival_step(&mut self, prep: &mut ArrivalPrep) {
        if prep.done {
            return;
        }
        let _t = crate::perf::span("prepare_arrival");
        self.arrival_work(prep);
        if prep.done {
            crate::perf::step("map", "arrival_ready", (crate::sys::now_secs() - prep.started) * 1000.0, &format!("map={} models={}", prep.map, prep.models));
        }
    }

    fn arrival_work(&mut self, prep: &mut ArrivalPrep) {
        // The map read beside the frame: into the cache, where the change takes it; its atlas to
        // the card.
        if self.map_change.read.as_ref().is_some_and(|r| r.name() == prep.map && r.done()) {
            let read = self.map_change.read.take().map(|r| r.take());
            match read {
                Some(Ok((map, grids))) => {
                    self.map_change.grids = Some((prep.map.clone(), grids));
                    self.map_change.cache.push_front(map);
                    self.start_atlas(prep);
                    prep.stage(if prep.atlas.is_some() { "read" } else { "read_atlas_kept" });
                }
                // (Read again at the black point, which says why it can't be.)
                Some(Err(_)) | None => prep.done = true,
            }
            return;
        }
        if prep.atlas.as_ref().is_some_and(|t| t.is_finished()) {
            if let Some(made) = prep.atlas.take().and_then(|t| t.join().ok()) {
                self.painters.ground.adopt(made);
            }
            prep.stage("atlas");
            return;
        }
        let Some(i) = self.map_change.cache.iter().position(|m| m.name == prep.map) else {
            // (Not read beside the frame: it is read at the black point.)
            if !self.map_change.read.as_ref().is_some_and(|r| r.name() == prep.map) {
                prep.done = true;
            }
            return;
        };
        // Its minimap's picture begun: the target on the card, what it shows made on a thread
        // (`minipre::start`; the map out of the cache for a moment, as the start borrows the game).
        if !prep.minimap {
            prep.minimap = true;
            if let Some(m) = self.map_change.cache.remove(i) {
                self.start_minimap_pre(&m);
                self.map_change.cache.insert(i, m);
            }
            prep.stage("minimap");
            return;
        }
        let Some(map) = self.map_change.cache.get(i) else { return };
        // Its water field, made on a thread of its own beside its atlas (what it reads of the
        // materials comes from their definitions: `ground::atlas_kinds`); the arrival is ready once
        // something of it can be drawn: a large map's coarse field, the detailed one coming after the
        // map shows.
        if !prep.water {
            prep.water = true;
            self.painters.ground.prepare_water(map, &self.project.db, self.assets.generation);
            prep.stage("water");
        }
        let Some(needs) = &prep.needs else {
            // Its models first of everything loading beside the frame.
            let mut n = super::needs::Needs::default();
            n.map(&self.project.db, map);
            if let Some(a) = self.player_appearance() {
                n.look(&self.project.db, &a, &self.world.hero.equipment);
            }
            let list = n.into_list();
            self.assets.models.place(&list);
            self.assets.models.need_beside(&list, LOADING_THREADS);
            prep.needs = Some(list);
            prep.stage("models_asked");
            return;
        };
        if !prep.stills && prep.making.is_none() && prep.made.is_empty() {
            if !self.assets.models.all_loaded(needs) {
                return;
            }
            prep.stills = true;
            // The textures its figures and items make when first drawn, on a thread of their own.
            let items: Vec<String> = needs.iter().filter_map(|n| if let Need::Item(f) = n { Some(f.clone()) } else { None }).collect();
            prep.stage("models_loaded");
            let tex = self.assets.models.texture_jobs(&self.project.db, &self.figure_looks(map), &items);
            if !tex.is_empty() {
                // (Side by side on it: on cores but one, at most eight; the textures in the jobs' order.)
                let jobs: Vec<std::sync::Mutex<Option<render::model::TextureJob>>> = tex.into_iter().map(|j| std::sync::Mutex::new(Some(j))).collect();
                prep.texturing = std::thread::Builder::new()
                    .name("rustpg-arrival-textures".into())
                    .spawn(move || {
                        let made = crate::threads::run_side_by_side(&jobs, crate::threads::threads_now(), &|j| j.lock().ok().and_then(|mut j| j.take()).map(render::model::TextureJob::make));
                        made.into_iter().flatten().collect()
                    })
                    .ok();
            }
            let ts = self.ts();
            let at = arrival_point(map, prep.arrival.as_ref(), ts, false);
            let ids = render::scene3d::models_unprepared(self.assets.generation, &self.models_round(map, at));
            let jobs: Vec<(String, render::model::StillJob)> = ids.into_iter().filter_map(|id| Some((id.clone(), self.assets.models.still_job(&id)?))).collect();
            if jobs.is_empty() {
                // (The figures next.)
                return;
            }
            prep.making = std::thread::Builder::new()
                .name("rustpg-arrival".into())
                .spawn(move || {
                    jobs.into_iter()
                        .map(|(id, job)| {
                            let (g, t) = job.make_all();
                            (id, g, t)
                        })
                        .collect()
                })
                .ok();
            return;
        }
        if prep.making.as_ref().is_some_and(|t| t.is_finished()) {
            prep.made = prep.making.take().and_then(|t| t.join().ok()).unwrap_or_default();
            prep.made.reverse();
            prep.stage("stills_made");
        }
        if prep.texturing.as_ref().is_some_and(|t| t.is_finished()) {
            prep.textures = prep.texturing.take().and_then(|t| t.join().ok()).unwrap_or_default();
            prep.stage("textures_made");
        }
        // A few milliseconds' worth to the card a frame.
        let t0 = crate::sys::now_secs();
        while (crate::sys::now_secs() - t0) * 1000.0 < UPLOAD_MS {
            if let Some(m) = prep.made.pop() {
                render::scene3d::adopt_model(&self.assets.models, self.assets.generation, m);
                prep.models += 1;
            } else if let Some(t) = prep.textures.pop() {
                self.assets.models.adopt_texture(t);
            } else {
                break;
            }
        }
        if prep.stills && prep.made.is_empty() && prep.making.is_none() && prep.textures.is_empty() && prep.texturing.is_none() {
            prep.stage("uploaded");
        }
        // (Done once the water can be drawn too, its field being made on its thread (a large map's
        // detailed field may come after), and the atlas is on the card.)
        let water = prep.water && self.painters.ground.water_drawable(&prep.map);
        if water {
            prep.stage("water_drawable");
        }
        if prep.stills && prep.made.is_empty() && prep.making.is_none() && prep.textures.is_empty() && prep.texturing.is_none() && water && prep.atlas.is_none() {
            prep.done = true;
        }
    }

    /// The looks of the characters map `map` places and the hero's, with what they wear and hold
    /// (a worker its tool).
    fn figure_looks(&self, map: &Map) -> Vec<(crate::defs::Appearance, render::model::Gear)> {
        let db = &self.project.db;
        let mut out = Vec::new();
        for e in map.entities.iter().filter(|e| e.active && e.kind == EntityKind::Character) {
            let Some(d) = db.character(&e.def) else { continue };
            let tool = e.activity.as_ref().map(|a| a.tool.as_str()).filter(|t| !t.is_empty());
            out.push((e.appearance.clone().unwrap_or_else(|| d.appearance.clone()), render::model::Gear::of(e.equipment.as_ref().unwrap_or(&d.equipment), "", tool)));
        }
        if let Some(a) = self.player_appearance() {
            out.push((a, render::model::Gear::of(&self.world.hero.equipment, "", None)));
        }
        out
    }

    /// At the black point: what was made ahead and isn't on the card yet goes there (a thread
    /// still making, the meshes' or the textures', is waited for: it is nearer done than starting
    /// again).
    pub(super) fn finish_arrival(&mut self) {
        let Some(mut prep) = self.map_change.prep.take() else { return };
        if !prep.done {
            crate::perf::step("map", "arrival_unready", (crate::sys::now_secs() - prep.started) * 1000.0, &format!("map={} models={} left={}", prep.map, prep.models, prep.made.len()));
        }
        if let Some(made) = prep.atlas.take().and_then(|t| t.join().ok()) {
            self.painters.ground.adopt(made);
        }
        if let Some(made) = prep.making.take().and_then(|t| t.join().ok()) {
            prep.made.extend(made);
        }
        for m in prep.made {
            render::scene3d::adopt_model(&self.assets.models, self.assets.generation, m);
        }
        if let Some(made) = prep.texturing.take().and_then(|t| t.join().ok()) {
            prep.textures.extend(made);
        }
        for t in prep.textures {
            self.assets.models.adopt_texture(t);
        }
    }

    /// The still models of the props and decorations of `map` round point `at` (world pixels): in
    /// a view's size round it and a view more on every side (the camera may stand off the party;
    /// a tall building or a tree stands into the view from below it).
    fn models_round(&self, map: &Map, at: Vec2) -> Vec<String> {
        let view = render::camera_view(&self.camera());
        let near = Rect::new(at.x - view.w * 1.5, at.y - view.h * 1.5, view.w * 3.0, view.h * 3.0);
        self.models_in(map, near, map.name == self.loaded.map.name)
    }

    /// The still models of the props and decorations of `map` inside `near`; `entered`: the map is
    /// the one entered (its props as they are now, else as the map places them).
    fn models_in(&self, map: &Map, near: Rect, entered: bool) -> Vec<String> {
        let db = &self.project.db;
        let mut ids = std::collections::BTreeSet::new();
        if entered {
            for e in self.loaded.entities.iter().filter(|e| e.kind == EntityKind::Prop && near.contains(e.body.pos)) {
                if let Some(p) = db.prop(&e.def) {
                    ids.insert(self.assets.model_here(p, e.state, e.body.pos).into_owned());
                }
            }
        } else {
            for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop && near.contains(vec2(e.x, e.y))) {
                if let Some(p) = db.prop(&e.def) {
                    ids.insert(self.assets.model_here(p, p.state_index(&e.state).unwrap_or(0), vec2(e.x, e.y)).into_owned());
                }
            }
        }
        for d in map.decor.iter().filter(|d| near.contains(vec2(d.x as f32, d.y as f32))) {
            if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
                ids.insert(self.assets.model_here(p, d.state_index(), vec2(d.x as f32, d.y as f32)).into_owned());
            }
        }
        ids.remove("");
        ids.into_iter().filter(|id| self.assets.models.has(id)).collect()
    }

    /// Makes ahead what the first frame drawn of the map here would make, while the map is entered
    /// (behind the loading or the fade): the ground in view (its materials' atlas, the chunks' cell
    /// textures, the water's field) and the models of the props and decorations in and round the
    /// view (their shapes for the see-through cover, their meshes and textures on the card; the
    /// CPU work side by side on threads) and the textures of the figures it places, in their colours,
    /// with what they hold. `[perf] map step=prepare`.
    pub(super) fn prepare_view(&mut self) {
        let watch = crate::perf::Watch::start();
        // (The view the next frame shows, not the one the last frame kept: that was the map left.)
        let kept = self.view.iso.take();
        let view = render::camera_view(&self.camera());
        self.view.iso.set(kept);
        let _ = self.painters.ground.scene_ground(&self.loaded.map, &self.project.db, &self.assets, view);
        let ids = self.models_in(&self.loaded.map, Rect::new(view.x - view.w, view.y - view.h, view.w * 3.0, view.h * 3.0), true);
        let unmade = if crate::perf::on() { render::scene3d::models_unprepared(self.assets.generation, &ids) } else { Vec::new() };
        render::scene3d::prepare_models(&self.assets.models, self.assets.generation, &ids);
        // Its figures' textures (made in the black of a map change already, unless it was cut short).
        let jobs = self.assets.models.texture_jobs(&self.project.db, &self.figure_looks(&self.loaded.map), &[]);
        if !jobs.is_empty() {
            let jobs: Vec<std::sync::Mutex<Option<render::model::TextureJob>>> = jobs.into_iter().map(|j| std::sync::Mutex::new(Some(j))).collect();
            let made = crate::threads::run_side_by_side(&jobs, crate::threads::threads_now(), &|j| j.lock().ok().and_then(|mut j| j.take()).map(render::model::TextureJob::make));
            for t in made.into_iter().flatten() {
                self.assets.models.adopt_texture(t);
            }
        }
        crate::perf::step("map", "prepare", watch.total(), &format!("map={} models={} unmade={} first={}", self.loaded.map.name, ids.len(), unmade.len(), unmade.iter().take(6).cloned().collect::<Vec<_>>().join(",")));
    }

    /// Draws the first frame once behind the loading and sends it to the card (nothing of it is
    /// shown: the first frame draws over it). What only the first drawing of a game costs (the
    /// scene's first pass, the live figures' poses, the HUD's letters, the frame's buffers: 50 to
    /// 80 ms in a debug build) is then paid by the loading, not by the frame after it.
    pub(super) fn draw_ahead(&mut self) {
        if !gfx::ready() {
            return;
        }
        let watch = crate::perf::Watch::start();
        // (A frame leaves the screen at the interface's scale: what is drawn into it next, e.g. the
        // editor's dialog preview, finds it as it was.)
        let scale = ui_scale();
        self.draw();
        gfx::flush();
        set_ui_scale(scale);
        crate::perf::step("load", "draw_ahead", watch.total(), "");
    }

    /// Whether every chunk of the ground in view has its cell texture (tests: entering a map
    /// leaves none for the first frame).
    pub fn ground_ready(&self) -> bool {
        let view = render::camera_view(&self.camera());
        self.painters.ground.chunks_ready(&self.loaded.map, view)
    }

    /// Whether the textures of the figures the map entered places (in their colours, with what
    /// they hold) are made (tests: a map change makes them in its black, not in its first frames).
    pub fn figures_ready(&self) -> bool {
        self.assets.models.texture_jobs(&self.project.db, &self.figure_looks(&self.loaded.map), &[]).is_empty()
    }

    /// Whether the still models of the props and decorations in view are made for the scene
    /// (tests: entering a map leaves none for the first frame).
    pub fn models_ready(&self) -> bool {
        let _in = self.put_in_place();
        let view = render::camera_view(&self.camera());
        render::scene3d::models_unprepared(self.assets.generation, &self.models_in(&self.loaded.map, view, true)).is_empty()
    }
}

/// Where the party arrives on map `m` ([`super::Arrival`]; None: its middle); `say`: a spawn or
/// zone it hasn't is said.
pub(super) fn arrival_point(m: &Map, arrival: Option<&super::Arrival>, ts: f32, say: bool) -> Vec2 {
    use super::Arrival;
    use crate::map::ZoneKind;
    let center = vec2(m.width as f32 * ts / 2.0, m.height as f32 * ts / 2.0);
    match arrival {
        None => center,
        Some(Arrival::Pos(p)) => *p,
        Some(Arrival::Spawn(name)) => {
            let spawn = m.spawn_point(name).or_else(|| m.zones.iter().find(|z| matches!(z.kind, ZoneKind::Spawn)));
            if spawn.is_none() && say {
                crate::say!(Game, "map '{}' has no spawn '{name}', using center", m.name);
            }
            spawn.map_or(center, |z| z.arrival_point(ts))
        }
        Some(Arrival::Edge { edge, pos, link }) => crate::map::transition::edge_destination(*edge, *pos, link, m.width, m.height, &m.edges, ts),
        Some(Arrival::Beside(name)) => match m.zones.iter().find(|z| z.name == *name) {
            Some(z) => z.beside_point(m.width, m.height, ts),
            None => {
                if say {
                    crate::say!(Game, "map '{}' has no transition zone '{name}', using center", m.name);
                }
                center
            }
        },
    }
}
