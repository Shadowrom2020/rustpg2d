//! Loading the project's models: all at once, on demand or beside the frame ([`Need`]), what a model is
//! once read ([`core_of`]), and letting go of those no longer needed ([`Models::let_go`]). Ask for a model
//! through [`Models::get`] / [`Models::item`]: they load one that hasn't arrived yet.

use super::*;

use crate::model::MANNEQUIN;

const BUILTIN: &str = "<engine>/mannequin.glb";

const BUILTIN_CLIPS: &str = "<engine>/mannequin_clips.glb";

const MANNEQUIN_GLB: &[u8] = include_bytes!("../../../models/mannequin.glb");

const MANNEQUIN_CLIPS: &[u8] = include_bytes!("../../../models/mannequin_clips.glb");

#[derive(Clone)]
pub(super) struct Fitted {
    base: Model,
    template: Model,
    clips: Vec<crate::defs::ClipMap>,
}

/// A model's definition as it plays: without clips of its own, a fitted model plays the
/// template's.
fn effective(def: &ModelDef, fitted: Option<&Fitted>) -> ModelDef {
    match fitted {
        Some(f) if def.clips.is_empty() => ModelDef { clips: f.clips.clone(), ..def.clone() },
        _ => def.clone(),
    }
}

/// A model's (or an item model's) place among the project's: filled when it is first asked for,
/// or when loading beside the frame hands it over; `None` when its files didn't load (said once).
pub(super) type Slot<T> = std::cell::OnceCell<Option<T>>;

/// A slot filled already.
pub(super) fn ready<T>(v: T) -> Slot<T> {
    let s = Slot::new();
    let _ = s.set(Some(v));
    s
}

/// Where the models of [`Models`] are kept: a slot each, empty until it is loaded, `None` in it when it failed.
/// Only this file sees the maps, so a model is asked for through [`Models::get`] / [`Models::item`]
/// (which load one that hasn't arrived) and never found missing by looking here.
#[derive(Default)]
pub(super) struct Store {
    loaded: HashMap<String, Slot<Loaded>>,
    /// Held items' models by file.
    items: HashMap<String, Slot<ItemMesh>>,
}

/// Something of the project's 3D models to load: a model by its id, an item's model by its file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Model(String),
    Item(String),
}

/// What loading a [`Need`] made (CPU data only: textures are made from it on the main thread),
/// and how long it took (ms).
pub(super) enum Made {
    Model(std::sync::Arc<Core>),
    Item(std::sync::Arc<ItemCore>),
    /// A building prop's model ([`BuildingKit`]) with the page its texture is on
    /// or the page its texture is on.
    Building(std::sync::Arc<Core>, Option<std::sync::Arc<SharedPage>>),
}

/// The definitions of the models loading on demand, shared with the loading threads: a load takes
/// the list as it is when it begins, an edit puts a new one in.
pub(super) type Defs = std::sync::Arc<std::sync::Mutex<std::sync::Arc<Vec<ModelDef>>>>;

/// Reads a project file (a path relative to the project) on any thread.
pub type Reader = std::sync::Arc<dyn Fn(&str) -> std::io::Result<Vec<u8>> + Send + Sync>;

/// A project file's [`super::super::shared::Stamp`] (None: never shared).
pub type Stamper = std::sync::Arc<dyn Fn(&str) -> Option<super::super::shared::Stamp> + Send + Sync>;

/// What the loaded models hold on the CPU ([`Models::held`]'s estimate, MB) above which entering a
/// map lets go of the models neither it nor the map before needs ([`Models::let_go`]), and loading
/// the rest beside the frame stops ([`Models::take_arrived`]). Two of
/// the example's maps need 22 to 67 MB, the stress project's 200 x 200 map 98; every model and
/// item model of the example holds 267 MB, of the stress project 296. `RUSTPG_MODELS_MB` sets it
/// for a run (measuring, tests).
pub const LET_GO_ABOVE_MB: f64 = 192.0;

/// How many places' buildings ([`Models::place`]) are kept at most before those not asked for go.
const PLACES_KEPT: usize = 600;

/// What [`Models::let_go`] let go of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LetGo {
    pub models: usize,
    pub items: usize,
    /// About how much memory they held (MB).
    pub mb: f64,
    /// What the loaded models still hold (MB).
    pub kept_mb: f64,
}

impl Models {
    /// Loads the models of `db` (files through `read`, relative to the project).
    pub fn load(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync)) -> Models {
        Models::load_shared(db, read, &|_| None)
    }

    /// [`Models::load`], taking a model already loaded in this process when its definition and
    /// files are the same (`stamp`: a file's [`super::super::shared::stamp`]; None for one never shares).
    /// Every model and item model is read, side by side on the cores ([`super::super::loading`]).
    pub fn load_shared(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync), stamp: &(dyn Fn(&str) -> Option<super::super::shared::Stamp> + Sync)) -> Models {
        let mut m = Models::default();
        let mut watch = crate::perf::Watch::start();
        m.add_mannequin(db);
        let needs: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
        let made = crate::threads::run_side_by_side(&needs, crate::threads::threads_now(), &|n| make(n, &db.models, read, stamp));
        let mut times = Vec::new();
        for (n, r) in needs.iter().zip(made) {
            if let Ok((_, ms)) = &r {
                times.push((*ms, n.clone()));
            }
            m.install_at_once(db, n, r);
        }
        if crate::perf::on() {
            watch.step("load", "models", &format!("n={} loaded={}", db.models.len(), m.loaded_count()));
            say_slowest(&mut times);
        }
        m.add_buildings(db, &crate::building::picture_reader(db, read));
        watch.step("load", "buildings", &format!("n={}", m.store.loaded.keys().filter(|id| crate::building::prop_of(id).is_some()).count()));
        let files = item_files(db);
        let made = crate::threads::run_side_by_side(&files, crate::threads::threads_now(), &|n| make(n, &db.models, read, stamp));
        for (n, r) in files.iter().zip(made) {
            m.install_at_once(db, n, r);
        }
        watch.step("load", "item_models", &format!("n={} items={}", m.store.items.values().filter(|s| s.get().is_some_and(Option::is_some)).count(), db.items.len()));
        m
    }

    /// The models of `db` loaded on demand (the game): the mannequin at once, then what `first`
    /// names (the first map's needs) side by side, the rest beside the frame; whatever is asked
    /// for before it arrived is loaded when it is asked for. Files are read through `read` (any
    /// thread). The building props' models are built only when asked for (a map that shows them,
    /// [`Models::need`] / [`Models::need_beside`]), never beside the frame for nothing ([`BuildingKit`]).
    /// (`RUSTPG_LOAD=asked`: nothing beside the frame but what a map about to be entered needs.)
    pub fn lazy(db: &Database, read: Reader, stamp: Stamper, first: &[Need]) -> Models {
        Models::lazy_with(db, read, stamp, first, !super::super::shared::enabled(), !super::super::loading::only_asked())
    }

    /// The models of `db` loaded when they are asked for (the editor): the mannequin at once, any
    /// other model or item model when a question about it is asked ([`Models::get`], on the
    /// asking thread), what a map or a picture names side by side ([`Models::need`]) or beside the
    /// frame ([`Models::need_beside`]); nothing is loaded for nothing. Their pictures are kept (the
    /// editor reads them).
    pub fn on_demand(db: &Database, read: Reader, stamp: Stamper) -> Models {
        Models::lazy_with(db, read, stamp, &[], false, false)
    }

    /// [`Models::lazy`], letting go of the pictures nothing reads again when `lets_go_of_pictures`,
    /// the rest loaded beside the frame when `the_rest`.
    pub(super) fn lazy_with(db: &Database, read: Reader, stamp: Stamper, first: &[Need], lets_go_of_pictures: bool, the_rest: bool) -> Models {
        let mut m = Models { lets_go_of_pictures, loads_the_rest: the_rest, ..Models::default() };
        for c in &db.characters {
            let a = &c.appearance;
            let k = db.body_size(&a.model) * a.scale();
            let most = m.drawn_most.entry(a.model.clone()).or_insert(1.0);
            *most = most.max(k);
        }
        let mut watch = crate::perf::Watch::start();
        m.add_mannequin(db);
        for d in &db.models {
            m.store.loaded.entry(d.id.clone()).or_default();
        }
        m.on_demand = db.models.iter().map(|d| d.id.clone()).collect();
        let buildings = BuildingKit::of(db, read.clone());
        for id in buildings.ids() {
            m.store.loaded.entry(id.clone()).or_default();
            m.on_demand.insert(id);
        }
        let buildings = std::sync::Arc::new(buildings);
        m.buildings = Some(buildings.clone());
        m.let_go_above = std::env::var("RUSTPG_MODELS_MB").ok().and_then(|v| v.parse().ok());
        let files = item_files(db);
        for n in &files {
            if let Need::Item(f) = n {
                m.store.items.entry(f.clone()).or_default();
            }
        }
        let defs: Defs = std::sync::Arc::new(std::sync::Mutex::new(std::sync::Arc::new(db.models.clone())));
        m.defs = Some((defs.clone(), db.models.iter().enumerate().map(|(k, d)| (d.id.clone(), k)).collect()));
        let (r, s) = (read.clone(), stamp.clone());
        let work: super::super::loading::Work<Need, (Made, f64)> = std::sync::Arc::new(move |n: &Need| match n {
            Need::Model(id) if buildings.builds(id) => buildings.build(id),
            n => {
                // (The definitions as they are now: one edited before it loads loads as edited. Not
                // locked while it loads: an edit doesn't wait for it.)
                let now = lock(&defs).clone();
                make(n, &now, &*r, &*s)
            }
        });
        m.rework = Some(work.clone());
        APPLIED.with(|a| a.set(super::super::detail::plan()));
        let loader = super::super::loading::Loader::new(work);
        if the_rest {
            // (The rest in the definitions' order, after what is needed first.)
            loader.queue(db.models.iter().map(|d| Need::Model(d.id.clone())).filter(|n| !first.contains(n)).chain(files.into_iter().filter(|n| !first.contains(n))));
        }
        m.loader = Some(loader);
        // (Loading on demand without a first map: nothing to wait for.)
        let mut times = if first.is_empty() && !the_rest { Vec::new() } else { m.need_timed(first) };
        if crate::perf::on() {
            watch.step("load", "models", &format!("n={} loaded={} first={} later={}", db.models.len(), m.loaded_count(), first.len(), m.loading()));
            say_slowest(&mut times);
        }
        // (The first map's buildings were built with its models, side by side: the others when
        // a map that shows them is about to be entered.)
        let ids = m.buildings.as_ref().map_or_else(Vec::new, |b| b.ids());
        watch.step("load", "buildings", &format!("n={} built={}", ids.len(), ids.iter().filter(|id| m.is_loaded(id)).count()));
        m
    }

    /// Loads what `needs` names that isn't loaded yet, side by side (a map's needs before its
    /// first frame), then goes on loading the rest beside the frame. Nothing for models loaded at
    /// once.
    pub fn need(&self, needs: &[Need]) {
        let _ = self.need_timed(needs);
    }

    fn need_timed(&self, needs: &[Need]) -> Vec<(f64, Need)> {
        let Some(loader) = &self.loader else { return Vec::new() };
        let missing: Vec<Need> = self.missing(needs);
        let t0 = crate::perf::on().then(crate::sys::now_secs);
        let mut times = Vec::new();
        for (n, r) in loader.take_many(&missing, crate::threads::threads_now()) {
            if let Ok((_, ms)) = &r {
                times.push((*ms, n.clone()));
            }
            self.install(&n, r);
        }
        if let Some(t0) = t0 {
            crate::perf::say(&format!("models needed={} loaded_now={} ms={:.1} waiting={}", needs.len(), missing.len(), (crate::sys::now_secs() - t0) * 1000.0, loader.pending()));
        }
        loader.background(crate::threads::THREADS_BESIDE);
        times
    }

    /// Asks for what `needs` names that isn't loaded yet first of everything loading beside the
    /// frame, on up to `threads` workers, without waiting (a map about to be entered, during its
    /// fade-out); [`Models::all_loaded`] tells when it has arrived.
    pub fn need_beside(&self, needs: &[Need], threads: usize) {
        let Some(loader) = &self.loader else { return };
        *self.beside.borrow_mut() = needs.to_vec();
        let missing: Vec<Need> = self.missing(needs);
        if missing.is_empty() {
            return;
        }
        let mut waits = self.building_waits.borrow_mut();
        waits.extend(missing.iter().filter_map(|n| if let Need::Model(id) = n { self.buildings.as_ref().filter(|b| b.builds(id)).map(|_| id.clone()) } else { None }));
        drop(waits);
        loader.queue_first(&missing);
        loader.background(threads);
    }

    /// Whether everything `needs` names has arrived (or failed; arrivals are taken in each frame's
    /// [`Models::begin_frame`]).
    pub fn all_loaded(&self, needs: &[Need]) -> bool {
        self.missing(needs).is_empty()
    }

    /// What of `needs` isn't loaded (nor failed) yet; a building at a place without a model of its own ([`Models::place`]):
    /// its prop's.
    fn missing(&self, needs: &[Need]) -> Vec<Need> {
        let mut out: Vec<Need> = Vec::new();
        for n in needs {
            let own = match n {
                Need::Model(id) if crate::building::place_of(id).is_some() && !self.store.loaded.contains_key(id) => crate::building::prop_of(id).map(|p| Need::Model(crate::building::model_id(p))),
                _ => None,
            };
            let n = own.as_ref().unwrap_or(n);
            if self.slot_empty(n) && (own.is_none() || !out.contains(n)) {
                out.push(n.clone());
            }
        }
        out
    }

    /// Whether `n` is one of the project's and not loaded (nor failed) yet.
    fn slot_empty(&self, n: &Need) -> bool {
        match n {
            Need::Model(id) => self.store.loaded.get(id).is_some_and(|s| s.get().is_none()),
            Need::Item(f) => self.store.items.get(f).is_some_and(|s| s.get().is_none()),
        }
    }

    /// What the CPU holds of model `l` (an estimate: its mesh, clips and texture's picture).
    fn bytes_of(l: &Loaded) -> usize {
        l.model.bytes() + Self::picture_bytes(l) + l.emissive.as_ref().map_or(0, |t| t.bytes.len())
    }

    /// What model `l`'s picture holds in memory (none once it was let go of: [`Loaded::lets_go`]),
    /// with its mipmaps made ready where it was loaded (a building's, [`Loaded::levels`]).
    fn picture_bytes(l: &Loaded) -> usize {
        // (A picture shared by several models is counted by its share; `image` holds one more.)
        l.image().map_or(0, |t| t.bytes.len() / (std::sync::Arc::strong_count(&t) - 1).max(1)) + l.levels.borrow().as_ref().map_or(0, Levels::bytes)
    }

    /// What the page of building `l` holds in memory, the first time it is met (none once it is on the card).
    fn page_bytes(l: &Loaded, seen: &mut std::collections::HashSet<usize>) -> usize {
        l.page.as_ref().filter(|p| seen.insert(std::sync::Arc::as_ptr(p) as usize)).map_or(0, |p| p.bytes())
    }

    /// What the CPU holds of every loaded model and item model (a shared picture once).
    pub(super) fn held_bytes(&self) -> usize {
        let mut pages = std::collections::HashSet::new();
        self.store.loaded.values().filter_map(|s| s.get()).flatten().map(|l| Self::bytes_of(l) + Self::page_bytes(l, &mut pages)).sum::<usize>() + self.store.items.values().filter_map(|s| s.get()).flatten().map(Self::item_bytes).sum::<usize>()
    }

    fn item_bytes(m: &ItemMesh) -> usize {
        m.points.len() * std::mem::size_of::<(Vec3, Vec3)>() + m.uvs.len() * std::mem::size_of::<Vec2>() + m.indices.len() * 2 + [&m.image, &m.glow].iter().map(|i| i.as_ref().map_or(0, |i| i.bytes.len())).sum::<usize>()
    }

    /// The memory (MB) above which [`Models::let_go`] lets go ([`LET_GO_ABOVE_MB`] unless set).
    pub fn set_let_go_above(&mut self, mb: f64) {
        self.let_go_above = Some(mb);
    }

    /// Whether model `id` is loaded now (not loaded yet, let go of, or failed: false). Asking
    /// [`Models::has`] would load it.
    pub fn is_loaded(&self, id: &str) -> bool {
        self.store.loaded.get(id).is_some_and(|s| s.get().is_some_and(Option::is_some))
    }

    /// Whether item model `file` is loaded now.
    pub fn item_is_loaded(&self, file: &str) -> bool {
        self.store.items.get(file).is_some_and(|s| s.get().is_some_and(Option::is_some))
    }

    /// A map was entered that needs `now` (the game: loaded on demand). When the loaded models
    /// hold more than [`LET_GO_ABOVE_MB`], lets go of every model and item model neither `now`
    /// nor the map before needs, with the textures made from them (on the main thread, where
    /// textures are made and dropped), and stops loading the rest beside the frame: from then
    /// on a model is read when a map or a look asks for it. Entering the map before again finds
    /// its models kept; one let go of is read again when asked for (side by side with the rest
    /// of a map's needs). None when nothing was let go (below the budget, or nothing to let go).
    pub fn let_go(&mut self, db: &Database, now: &[Need]) -> Option<LetGo> {
        let previous = std::mem::replace(&mut self.previous, now.to_vec());
        let loader = self.loader.as_ref()?;
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        // What the workers have finished is taken first: left waiting, it was put in its place
        // by the next frame, after everything here had been let go (at the start half the
        // example's models, a quarter of a gigabyte nothing needed).
        self.take_arrived();
        let held = self.held_bytes();
        if mb(held) <= self.let_go_above.unwrap_or(LET_GO_ABOVE_MB) {
            return None;
        }
        loader.forget_waiting();
        self.rest_stopped.set(true);
        // (A building still being built arrives all the same; the pictures read for those let go.)
        self.building_waits.get_mut().clear();
        if let Some(b) = &self.buildings {
            b.forget();
        }
        let keep: std::collections::HashSet<&Need> = now.iter().chain(&previous).collect();
        let mut gone = LetGo::default();
        for (id, slot) in &mut self.store.loaded {
            // (A model that failed stays failed: said once.)
            if !self.on_demand.contains(id) || !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Model(id.clone())) {
                continue;
            }
            if let Some(Some(_)) = slot.take() {
                gone.models += 1;
            }
        }
        for (file, slot) in &mut self.store.items {
            if !slot.get().is_some_and(Option::is_some) || keep.contains(&Need::Item(file.clone())) {
                continue;
            }
            if let Some(Some(_)) = slot.take() {
                gone.items += 1;
            }
        }
        // (A building's place no map near asks for is no model of the project's any more.)
        let places: Vec<String> = self.store.loaded.iter().filter(|(id, s)| crate::building::place_of(id).is_some() && s.get().is_none() && !keep.contains(&Need::Model((*id).clone()))).map(|(id, _)| id.clone()).collect();
        for id in places {
            self.store.loaded.remove(&id);
            self.on_demand.remove(&id);
        }
        // Items lying on the ground made from item models let go of.
        let items = &self.store.items;
        self.lying.borrow_mut().retain(|id, _| {
            let item = id.strip_prefix(LYING).and_then(|i| db.item(i)).and_then(|d| d.model.as_ref());
            item.is_some_and(|m| items.get(&m.file).is_some_and(|s| s.get().is_some_and(Option::is_some)))
        });
        // What is still held is counted again, not subtracted model by model: a picture several
        // models share is counted by its share ([`Models::bytes_of`]), which grows for those still
        // held as the others go, so the shares of the ones let go add up to more than was held.
        let kept = self.held_bytes();
        (gone.mb, gone.kept_mb) = (mb(held.saturating_sub(kept)), mb(kept));
        (gone.models + gone.items > 0).then_some(gone)
    }

    /// What the loaded models hold, for `RUSTPG_PERF`'s memory lines: `models=N items=N
    /// cpu_mb=N pictures_mb=N gpu_mb=N` (their meshes, clips and textures' pictures, of which the
    /// models' pictures with the mipmaps made ready of them; the textures made from them for
    /// drawing, as the card holds them; estimates).
    pub fn held(&self) -> String {
        let (mut models, mut items, mut cpu, mut pictures, mut gpu) = (0, 0, 0usize, 0usize, 0usize);
        // (On the card as gfx counts it, [`gfx::texture::textures_held`]: every mipmap level and
        // the glow; a texture two owners hold once.)
        let (mut seen, mut pages) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        let mut on_card = |t: &Texture2D| if seen.insert(t.key()) { t.bytes() + t.emissive().map_or(0, Texture2D::bytes) } else { 0 };
        for l in self.store.loaded.values().filter_map(|s| s.get()).flatten() {
            models += 1;
            let page = Self::page_bytes(l, &mut pages);
            cpu += Self::bytes_of(l) + page;
            pictures += Self::picture_bytes(l) + page;
            gpu += l.textures.borrow().values().map(&mut on_card).sum::<usize>();
        }
        for m in self.store.items.values().filter_map(|s| s.get()).flatten() {
            items += 1;
            cpu += Self::item_bytes(m);
            gpu += m.texture.borrow().as_ref().map_or(0, &mut on_card);
        }
        let mb = |b: usize| b as f64 / (1024.0 * 1024.0);
        format!("models={models} items={items} cpu_mb={:.0} pictures_mb={:.0} gpu_mb={:.0}", mb(cpu), mb(pictures), mb(gpu))
    }

    /// Models (and item models) still waiting to be loaded beside the frame.
    pub fn loading(&self) -> usize {
        self.loader.as_ref().map_or(0, |l| l.pending())
    }

    /// Models loaded so far (failed ones not counted).
    pub(super) fn loaded_count(&self) -> usize {
        self.store.loaded.values().filter(|s| s.get().is_some_and(Option::is_some)).count()
    }

    /// Errors and warnings of the models loaded on demand after the start (said when they were
    /// loaded).
    pub fn later_errors(&self) -> Vec<String> {
        self.later.borrow().clone()
    }

    /// Why model `id` didn't load (as said when it was loaded, at once or later on demand); None
    /// when it loaded or wasn't asked for yet.
    pub fn error_of(&self, id: &str) -> Option<String> {
        let head = format!("model {id}:");
        self.errors.iter().find(|e| e.starts_with(&head)).cloned().or_else(|| self.later.borrow().iter().find(|e| e.starts_with(&head)).cloned())
    }

    /// Notes why models didn't load as found elsewhere ([`Models::check_all`]'s lines, `model ID: …`),
    /// so [`Models::error_of`] knows them before anything asks for those models.
    pub fn note_errors(&self, lines: &[String]) {
        let mut later = self.later.borrow_mut();
        for l in lines {
            if l.starts_with("model ") && !self.errors.contains(l) && !later.contains(l) {
                later.push(l.clone());
            }
        }
    }

    /// What is loaded now of the project's models and item models (not the mannequin, not the
    /// buildings, which are built from the definitions): what a set loaded again for the same
    /// project asks for first ([`Models::need`]), to keep what was shown.
    pub fn loaded_needs(&self) -> Vec<Need> {
        let mut out: Vec<Need> = self.store.loaded.iter().filter(|(id, s)| id.as_str() != MANNEQUIN && crate::building::prop_of(id).is_none() && s.get().is_some_and(Option::is_some)).map(|(id, _)| Need::Model(id.clone())).collect();
        out.extend(self.store.items.iter().filter(|(_, s)| s.get().is_some_and(Option::is_some)).map(|(f, _)| Need::Item(f.clone())));
        out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        out
    }

    /// Every model and item model of `db` read from its files once, `threads` side by side, and let
    /// go of at once (at most `threads` held at a time; one this process holds already is taken
    /// as it is: [`super::super::shared`]): what didn't load, said as loading says it (`model ID: …`,
    /// `item model ID (FILE): …`). The editor's check of every model, which it doesn't load to
    /// show.
    pub fn check_all(db: &Database, read: &(dyn Fn(&str) -> std::io::Result<Vec<u8>> + Sync), stamp: &(dyn Fn(&str) -> Option<super::super::shared::Stamp> + Sync), threads: usize) -> Vec<String> {
        let mut needs: Vec<Need> = db.models.iter().map(|d| Need::Model(d.id.clone())).collect();
        needs.extend(item_files(db));
        // (What was made is dropped in the thread that made it: only the error comes back.)
        let failed = crate::threads::run_side_by_side(&needs, threads.max(1), &|n| make(n, &db.models, read, stamp).err());
        let mut out = Vec::new();
        for (n, e) in needs.iter().zip(failed) {
            let Some(e) = e else { continue };
            match n {
                Need::Model(id) => out.push(format!("model {id}: {e}")),
                Need::Item(file) => out.extend(db.items.iter().filter(|it| it.model.as_ref().is_some_and(|m| &m.file == file)).map(|it| format!("item model {} ({file}): {e}", it.id))),
            }
        }
        out
    }

    /// The built-in mannequin (characters without a model are drawn as it), unless the project
    /// has its own.
    fn add_mannequin(&mut self, db: &Database) {
        if db.model(MANNEQUIN).is_some() {
            return;
        }
        let def = ModelDef { clips: crate::model::guess_clips(&crate::model::clip_names(MANNEQUIN_CLIPS).unwrap_or_default()), clip_files: vec![BUILTIN_CLIPS.into()], ..ModelDef::new(MANNEQUIN, BUILTIN) };
        let builtin = |p: &str| -> std::io::Result<Vec<u8>> {
            Ok(match p {
                BUILTIN => MANNEQUIN_GLB.to_vec(),
                _ => MANNEQUIN_CLIPS.to_vec(),
            })
        };
        match load_one(&def, &db.models, &builtin, &|_| Some((0, 0, 0, 0))) {
            Ok(core) => {
                self.store.loaded.insert(MANNEQUIN.into(), ready(Loaded::of(core)));
            }
            Err(e) => crate::say!(Models, "the built-in mannequin: {e:#}"),
        }
    }

    /// Puts what loading `n` made into its place, loaded all at once: errors into [`Self::errors`]
    /// (said as they always were).
    fn install_at_once(&mut self, db: &Database, n: &Need, r: Result<(Made, f64), String>) {
        match (n, r) {
            (Need::Model(id), Ok((Made::Model(core), _))) => {
                self.store.loaded.insert(id.clone(), ready(Loaded::of(core)));
            }
            (Need::Model(id), Ok((Made::Building(core, page), _))) => {
                self.store.loaded.insert(id.clone(), ready(Loaded { page, ..Loaded::of(core) }));
            }
            (Need::Item(file), Ok((Made::Item(core), _))) => {
                self.store.items.insert(file.clone(), ready(ItemMesh { core, texture: RefCell::new(None) }));
            }
            (Need::Model(id), r) => {
                let e = r.err().unwrap_or_default();
                crate::say!(Models, "{id}: {e}");
                self.errors.push(format!("model {id}: {e}"));
                let slot = Slot::new();
                let _ = slot.set(None);
                self.store.loaded.insert(id.clone(), slot);
            }
            (Need::Item(file), r) => {
                let e = r.err().unwrap_or_default();
                for it in db.items.iter().filter(|it| it.model.as_ref().is_some_and(|m| &m.file == file)) {
                    crate::say!(Models, "item {}: {e}", it.id);
                    self.errors.push(format!("item model {} ({file}): {e}", it.id));
                }
                let slot = Slot::new();
                let _ = slot.set(None);
                self.store.items.insert(file.clone(), slot);
            }
        }
    }

    /// Puts what loading `n` made into its place (if it is still empty): a failure is said here,
    /// once.
    fn install(&self, n: &Need, r: Result<(Made, f64), String>) {
        match n {
            Need::Model(id) => {
                if let Some(slot) = self.store.loaded.get(id).filter(|s| s.get().is_none()) {
                    let _ = slot.set(self.made_model(id, r));
                }
                self.building_arrived(id);
            }
            Need::Item(file) => {
                if let Some(slot) = self.store.items.get(file).filter(|s| s.get().is_none()) {
                    let _ = slot.set(self.made_item(file, r));
                }
            }
        }
    }

    fn made_model(&self, id: &str, r: Result<(Made, f64), String>) -> Option<Loaded> {
        let mut l = self.made_model_as_is(id, r)?;
        l.drawn_most = self.drawn_most.get(id).copied().unwrap_or(1.0);
        Some(l)
    }

    fn made_model_as_is(&self, id: &str, r: Result<(Made, f64), String>) -> Option<Loaded> {
        match r {
            Ok((Made::Model(core), _)) => {
                let mut l = Loaded::with_picture(core, self.lets_go_of_pictures);
                // A definition edited while it was being read ([`Models::set_def`]): taken as an
                // edit of a loaded one is, or read again when its files changed.
                if let Some(now) = self.def_now(id).filter(|d| l.def != effective(d, l.fitted.as_deref())) {
                    match redefine(&mut l, &now) {
                        Ok(pieces) => self.cache.borrow_mut().forget(|k| pieces.unwrap_or(false) || k.model == id),
                        Err(()) => {
                            // (Read again with the definition as it is now: taken as it comes.)
                            return match self.loader.as_ref()?.take(&Need::Model(id.to_string())) {
                                Ok((Made::Model(core), _)) => Some(Loaded::with_picture(core, self.lets_go_of_pictures)),
                                r => self.made_model(id, r),
                            };
                        }
                    }
                }
                Some(l)
            }
            Ok((Made::Building(core, page), _)) => Some(Loaded { page, ..Loaded::of(core) }),
            r => {
                let e = r.err().unwrap_or_else(|| "not a model".into());
                crate::say!(Models, "{id}: {e}");
                self.later.borrow_mut().push(format!("model {id}: {e}"));
                None
            }
        }
    }

    fn made_item(&self, file: &str, r: Result<(Made, f64), String>) -> Option<ItemMesh> {
        match r {
            Ok((Made::Item(core), _)) => Some(ItemMesh { core, texture: RefCell::new(None) }),
            r => {
                let e = r.err().unwrap_or_else(|| "not an item model".into());
                crate::say!(Models, "item model {file}: {e}");
                self.later.borrow_mut().push(format!("item model {file}: {e}"));
                None
            }
        }
    }

    /// Model `id`'s definition as models loading on demand read it now (None: loaded at once, or
    /// not one of the project's).
    fn def_now(&self, id: &str) -> Option<ModelDef> {
        let (defs, at) = self.defs.as_ref()?;
        lock(defs).get(*at.get(id)?).cloned()
    }

    /// Loaded model `id` (loaded now when it is the project's and hasn't arrived yet).
    pub(super) fn get(&self, id: &str) -> Option<&Loaded> {
        let slot = self.store.loaded.get(id)?;
        slot.get_or_init(|| {
            let loader = self.loader.as_ref()?;
            // (`RUSTPG_PERF`: what a frame waited for here, a model asked for that hadn't arrived.)
            let _t = crate::perf::span("model_on_the_spot");
            let watch = crate::perf::Watch::start();
            let made = self.made_model(id, loader.take(&Need::Model(id.to_string())));
            self.building_arrived(id);
            crate::perf::step("map", "model_on_the_spot", watch.total(), &format!("id={id}"));
            made
        })
        .as_ref()
    }

    /// Item model `file` (loaded now when it hasn't arrived yet).
    pub(super) fn item(&self, file: &str) -> Option<&ItemMesh> {
        let slot = self.store.items.get(file)?;
        slot.get_or_init(|| {
            let loader = self.loader.as_ref()?;
            self.made_item(file, loader.take(&Need::Item(file.to_string())))
        })
        .as_ref()
    }

    /// Takes what loading beside the frame finished.
    pub(super) fn take_arrived(&self) {
        let Some(loader) = &self.loader else { return };
        let arrived = loader.drain();
        if arrived.is_empty() {
            return;
        }
        for (n, r) in arrived {
            self.install(&n, r);
        }
        // Loading the rest beside the frame stops once the models hold more than the budget (what
        // a map about to be entered asked for still comes): until the next map is entered nothing
        // would stop it, and from a small map it read every model of the project (the example's
        // 1.1 GB, once the buildings no longer filled the budget at the start).
        if self.loads_the_rest && !self.rest_stopped.get() && self.held_bytes() as f64 / (1024.0 * 1024.0) > self.let_go_above.unwrap_or(LET_GO_ABOVE_MB) {
            self.rest_stopped.set(true);
            loader.forget_waiting();
            let asked: Vec<Need> = self.beside.borrow().iter().filter(|n| self.slot_empty(n)).cloned().collect();
            if !asked.is_empty() {
                loader.queue_first(&asked);
                loader.background(crate::threads::THREADS_BESIDE);
            }
            if crate::perf::on() {
                crate::perf::say(&format!("models rest_stopped held_mb={:.0} asked={}", self.held_bytes() as f64 / (1024.0 * 1024.0), asked.len()));
            }
        }
    }

    /// Whether model `id` is the very same loaded model here and in `other`: read once and shared
    /// ([`super::super::shared`]).
    pub fn shares(&self, other: &Models, id: &str) -> bool {
        matches!((self.get(id), other.get(id)), (Some(a), Some(b)) if std::sync::Arc::ptr_eq(&a.core, &b.core))
    }

    /// Model `id` when it is loaded now (never loads it).
    pub(super) fn loaded_now(&self, id: &str) -> Option<&Loaded> {
        self.store.loaded.get(id)?.get()?.as_ref()
    }

    /// Whether `id` is one of the models here that hasn't failed: loaded, or not asked for yet (never
    /// loads it).
    pub(crate) fn loaded_or_awaited(&self, id: &str) -> bool {
        self.store.loaded.get(id).is_some_and(|s| !matches!(s.get(), Some(None)))
    }

    /// Every model loaded now, with its id (never loads one): what a change of the texture detail goes
    /// through, which only concerns textures already made.
    pub(super) fn all_loaded_now(&self) -> impl Iterator<Item = (&String, &Loaded)> {
        self.store.loaded.iter().filter_map(|(id, s)| Some((id, s.get()?.as_ref()?)))
    }

    /// Puts a building's model, just built, into its place (in the old one's).
    pub(super) fn put_building(&mut self, l: Loaded) {
        self.store.loaded.insert(l.def.id.clone(), ready(l));
    }

    /// The buildings standing somewhere that `needs` names ([`crate::building::place_id`]) get a place among the models,
    /// filled as any other's: before [`Models::need`] or [`Models::need_beside`] ask for them. Nothing for models loaded at
    /// once (a building shows its prop's model at every place then).
    pub fn place(&mut self, needs: &[Need]) {
        let Some(kit) = &self.buildings else { return };
        // (An editor moves a building about: its places before go now and then.)
        let held = self.store.loaded.keys().filter(|id| crate::building::place_of(id).is_some()).count();
        if held > PLACES_KEPT.max(needs.len()) {
            let keep: std::collections::HashSet<&Need> = needs.iter().collect();
            self.store.loaded.retain(|id, _| crate::building::place_of(id).is_none() || keep.contains(&Need::Model(id.clone())));
        }
        for n in needs {
            if let Need::Model(id) = n {
                if crate::building::place_of(id).is_some() && !self.store.loaded.contains_key(id) && kit.builds(id) {
                    self.store.loaded.insert(id.clone(), Slot::new());
                    self.on_demand.insert(id.clone());
                }
            }
        }
    }

    /// Empties the slots of the building models that `which` says, by model id: they are built again when next asked for.
    pub(super) fn empty_buildings(&mut self, which: impl Fn(&str) -> bool) -> Vec<String> {
        let ids: Vec<String> = self.store.loaded.keys().filter(|id| crate::building::prop_of(id).is_some() && which(id)).cloned().collect();
        for id in &ids {
            self.store.loaded.insert(id.clone(), Slot::new());
        }
        ids
    }

    /// Gives building model `id` a place to be built into.
    pub(super) fn await_building(&mut self, id: String) {
        self.store.loaded.entry(id.clone()).or_default();
        self.on_demand.insert(id);
    }

    /// Takes the models of the buildings away that `which` says, by model id (they are built again, or
    /// their prop is no building any more).
    pub(super) fn drop_buildings(&mut self, which: impl Fn(&str) -> bool) {
        self.store.loaded.retain(|id, _| crate::building::prop_of(id).is_none() || !which(id));
    }

    /// Models `ids` are read from their files again, by their definitions in `db` (a clip file was written: nothing else need
    /// differ): when next asked for, those loaded at once now, through `read`. One that isn't loaded yet only takes its definition.
    pub fn read_again(&mut self, db: &Database, ids: &[String], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) {
        for id in ids {
            let (Some(def), true) = (db.model(id), self.store.loaded.contains_key(id)) else { continue };
            let head = format!("model {id}:");
            self.errors.retain(|e| !e.starts_with(&head));
            self.later.get_mut().retain(|e| !e.starts_with(&head));
            if self.loader.is_some() {
                self.store.loaded.insert(id.clone(), Slot::new());
                self.set_def(def);
            } else {
                let need = Need::Model(id.clone());
                let made = make(&need, &db.models, read, &|_| None);
                self.install_at_once(db, &need, made);
            }
        }
        let mut c = self.cache.borrow_mut();
        c.forget(|k| ids.contains(&k.model));
        c.live.retain(|k, _| !ids.contains(&k.model));
    }

    /// Takes an edited definition (height, clips, colour features…) without reading the files
    /// again; its poses render anew. A model loading on demand that isn't loaded yet is read with
    /// it when it is asked for ([`Models::on_demand`]). False when it can't be taken so: the files
    /// changed, the model failed or is new, or models loaded at once haven't it (reload).
    pub fn set_def(&mut self, def: &ModelDef) -> bool {
        // (The definitions loading reads from follow every edit: one let go of or still being
        // read takes it too.)
        let known = match &self.defs {
            Some((defs, at)) => match at.get(&def.id) {
                Some(&k) => {
                    let mut d = lock(defs);
                    if d.get(k) != Some(def) {
                        std::sync::Arc::make_mut(&mut *d)[k] = def.clone();
                    }
                    true
                }
                None => false,
            },
            None => false,
        };
        let Some(slot) = self.store.loaded.get_mut(&def.id) else { return false };
        let Some(l) = slot.get_mut() else { return known };
        let Some(l) = l.as_mut() else { return false };
        match redefine(l, def) {
            Ok(None) => true,
            Ok(Some(pieces)) => {
                let mut c = self.cache.borrow_mut();
                c.forget(|k| pieces || k.model == def.id);
                c.live.retain(|k, _| !pieces && k.model != def.id);
                true
            }
            Err(()) => false,
        }
    }
}

/// Loaded model `l` takes edited definition `def` without its files read again ([`Models::set_def`]):
/// Ok(None) when nothing changed, Ok(Some(pieces)) when it did (`pieces`: other models' poses
/// show it, or its own pieces changed: every pose renders anew, else only its own), Err when the
/// files must be read again (another file, clip files, texture, masks, rig template or another sheet of cloth).
fn redefine(l: &mut Loaded, def: &ModelDef) -> Result<Option<bool>, ()> {
    if l.def == effective(def, l.fitted.as_deref()) {
        return Ok(None);
    }
    let masks = |d: &ModelDef| d.features.iter().map(|f| (f.name.clone(), f.mask.clone())).filter(|(_, m)| !m.is_empty()).collect::<Vec<_>>();
    if l.def.file != def.file || l.def.clip_files != def.clip_files || l.def.shared_clips != def.shared_clips || l.def.texture != def.texture || masks(&l.def) != masks(def) || !super::super::cloth::Grid::same_build(&l.def, def) {
        return Err(());
    }
    if l.def.rig != def.rig {
        // A new fit of the same template is computed from the kept parts; anything else reads
        // the files again.
        let (Some(f), Some(rig)) = (&l.fitted, &def.rig) else { return Err(()) };
        if l.def.rig.as_ref().map(|r| &r.template) != Some(&rig.template) {
            return Err(());
        }
        match f.base.fit_rig(&f.template, rig.turn, &def.nudges()) {
            Ok(m) => l.model = m,
            Err(_) => return Err(()),
        }
        l.long = long_body(&l.model);
    }
    l.height = standing(def, &l.model);
    (l.frame, l.ppu, l.target_y) = layout(def, l.height);
    l.shape = shape_of(def, &l.model);
    // A piece shows on other models' poses, and a body's own pieces are part of its poses.
    let pieces = def.part.is_some() || l.def.part != def.part || l.def.parts != def.parts;
    let def = effective(def, l.fitted.as_deref());
    // (A piece dragged on its bone, a bone made wider, frame after frame: the textures stay.)
    if (ModelDef { part: def.part.clone(), bone_scales: def.bone_scales.clone(), ..l.def.clone() }) != def {
        l.textures.borrow_mut().clear();
    }
    l.def = def;
    l.rooms.borrow_mut().clear();
    Ok(Some(pieces))
}

/// What a shared model was made from: its definition, its rig template's, its files' stamps.
type CoreKey = (ModelDef, Option<ModelDef>, Vec<super::super::shared::Stamp>);

/// Models loaded in this process (the editor's and its play-test's), see [`super::super::shared`].
static SHARED: super::super::shared::Cache<CoreKey, Core> = super::super::shared::Cache::new();

/// Model `def` loaded, or taken from another owner in this process when it is loaded from the
/// same definition and files (`stamp`). `defs`: the project's models (rig templates). Pure work on
/// the files' bytes: any thread.
fn load_one(def: &ModelDef, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::super::shared::Stamp>) -> anyhow::Result<std::sync::Arc<Core>> {
    let template = def.rig.as_ref().and_then(|r| defs.iter().find(|d| d.id == r.template)).filter(|t| t.id != def.id);
    let files = |d: &'_ ModelDef| d.files().cloned().collect::<Vec<_>>();
    let stamps: Option<Vec<_>> = files(def).iter().chain(template.map(files).unwrap_or_default().iter()).map(|f| stamp(f)).collect();
    let Some(stamps) = stamps else { return read_one(def, defs, read).map(std::sync::Arc::new) };
    let key = (def.clone(), template.cloned(), stamps);
    if let Some(core) = SHARED.get(&def.id, &key) {
        return Ok(core);
    }
    let core = std::sync::Arc::new(read_one(def, defs, read)?);
    SHARED.put(&def.id, key, &core);
    Ok(core)
}

/// Model `def` read from its files.
pub(super) fn read_one(def: &ModelDef, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) -> anyhow::Result<Core> {
    use anyhow::Context;
    // (A texture file of its own is not the model's but the core's: one copy for all that name it.)
    let load = |def: &ModelDef| -> anyhow::Result<Model> {
        let bytes = read(&def.file).with_context(|| format!("reading {}", def.file))?;
        let mut model = Model::load(&bytes)?;
        if !def.texture.is_empty() {
            model.texture = None;
        }
        for f in &def.clip_files {
            model.add_clips(&read(f).with_context(|| format!("reading {f}"))?)?;
        }
        for f in &def.shared_clips {
            model.add_clips_retargeted(&read(f).with_context(|| format!("reading {f}"))?)?;
        }
        Ok(model)
    };
    let mut model = load(def)?;
    let mut fitted = None;
    if let Some(rig) = &def.rig {
        let tdef = defs.iter().find(|d| d.id == rig.template).filter(|t| t.id != def.id).ok_or_else(|| anyhow::anyhow!("no rig template \"{}\"", rig.template))?;
        let template = load(tdef).with_context(|| format!("rig template {}", tdef.id))?;
        let fit = model.fit_rig(&template, rig.turn, &def.nudges())?;
        fitted = Some(Box::new(Fitted { base: std::mem::replace(&mut model, fit), template, clips: tdef.clips.clone() }));
    }
    let mut core = core_of(def, model, fitted);
    if !def.texture.is_empty() {
        let pic = read(&def.texture).with_context(|| format!("reading {}", def.texture))?;
        let t = shared_texture(&pic).with_context(|| def.texture.clone())?;
        // (Measured against the texture it shows: [`core_of`] had none.)
        core.texels = texel_density(&core.model, t.width as f32, t.height as f32) * core.height / def.height.max(4.0);
        core.picture_side = t.width.min(t.height) as u32;
        core.texture = Some(t);
    }
    (core.masks, core.mask_notes) = feature_masks(def, core.texture.as_deref(), read);
    Ok(core)
}

/// What loading `n` makes, and how long it took (ms): any thread.
pub(super) fn make(n: &Need, defs: &[ModelDef], read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::super::shared::Stamp>) -> Result<(Made, f64), String> {
    let t0 = crate::sys::now_secs();
    let made = match n {
        Need::Model(id) => match defs.iter().find(|d| &d.id == id) {
            Some(def) => load_one(def, defs, read, stamp).map(Made::Model).map_err(|e| format!("{e:#}")),
            None => Err("no such model".into()),
        },
        Need::Item(file) => load_item(file, read, stamp).map(Made::Item).map_err(|e| format!("{e:#}")),
    };
    made.map(|m| (m, (crate::sys::now_secs() - t0) * 1000.0))
}

/// Item models read in this process (the editor's and its play-test's), by file.
static SHARED_ITEMS: super::super::shared::Cache<super::super::shared::Stamp, ItemCore> = super::super::shared::Cache::new();

/// An item's 3D model read from `file` (or taken from another owner in this process: [`super::super::shared`]).
fn load_item(file: &str, read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>, stamp: &dyn Fn(&str) -> Option<super::super::shared::Stamp>) -> anyhow::Result<std::sync::Arc<ItemCore>> {
    let st = stamp(file);
    if let Some(core) = st.and_then(|st| SHARED_ITEMS.get(file, &st)) {
        return Ok(core);
    }
    let model = Model::load(&read(file)?)?;
    let mut points = Vec::new();
    model.skin(&model.pose(None, 0.0), &mut points);
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
    let len = (hi - lo).max_element().max(1e-4);
    let uvs = model.vertices.iter().map(|v| v.uv).collect();
    let colors = model.vertices.iter().map(|v| v.color).collect();
    let cov = crate::model::spread(&points.iter().map(|p| p.0).collect::<Vec<_>>()).1;
    let core = std::sync::Arc::new(ItemCore { points, uvs, colors, indices: model.indices, image: model.texture, glow: model.emissive, wrap: model.wrap, len, cov });
    if let Some(st) = st {
        SHARED_ITEMS.put(file, st, &core);
    }
    Ok(core)
}

/// Every item's model file of `db`, once each, in the items' order.
fn item_files(db: &Database) -> Vec<Need> {
    let mut seen = std::collections::HashSet::new();
    db.items.iter().filter_map(|it| it.model.as_ref()).filter(|m| seen.insert(m.file.clone())).map(|m| Need::Item(m.file.clone())).collect()
}

/// `[perf] load model id=ID ms=N`: the ten slowest of `times`.
fn say_slowest(times: &mut [(f64, Need)]) {
    if !crate::perf::on() {
        return;
    }
    times.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (ms, n) in times.iter().filter(|(_, n)| matches!(n, Need::Model(_))).take(10) {
        if let Need::Model(id) = n {
            crate::perf::say(&format!("load model id={id} ms={ms:.1}"));
        }
    }
}

/// A loaded model of `def` from its mesh (`fitted`: the rig template it was fitted to).
pub(super) fn loaded(def: &ModelDef, _db: &Database, model: Model, fitted: Option<Box<Fitted>>) -> Loaded {
    Loaded::of(std::sync::Arc::new(core_of(def, model, fitted)))
}

/// What a model of `def` is from its mesh (`fitted`: the rig template it was fitted to).
pub(super) fn core_of(def: &ModelDef, mut model: Model, fitted: Option<Box<Fitted>>) -> Core {
    let mut align = HashMap::new();
    for c in &model.clips {
        if let Some(yaw) = model.facing_of(Some(c)) {
            align.insert(c.name.clone(), -yaw);
        }
    }
    let rest = model.pose(None, 0.0);
    let hand = |side: &str| -> Option<HandBone> {
        let node = model.node(&format!("{side}hand"))?;
        let parent = model.nodes[node].parent;
        let rot = Mat3::from_mat4(rest[node]);
        // The local axis that points most to the front (+Z) at rest: the thumb side. Not one
        // along the forearm (the fingers' way): a rest pose with the arms reaching forward
        // would hold things along the fingers.
        let wrist = rest[node].w_axis.truncate();
        let fore = parent.map_or(Vec3::ZERO, |p| (wrist - rest[p].w_axis.truncate()).normalize_or_zero());
        let axes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
        let across = axes.into_iter().filter(|a| (rot * *a).normalize_or_zero().dot(fore).abs() < 0.7);
        // (The bone's own +Z gets a head start: on a body whose rest pose turns the hand a little, two axes
        // point to the front almost alike, and the kit's hands all have their thumb on +Z.)
        let front = |a: &Vec3| (rot * *a).normalize_or_zero().z + if *a == Vec3::Z { 0.15 } else { 0.0 };
        let thumb = across.clone().max_by(|a, b| front(a).total_cmp(&front(b)))?;
        // The palm: square to the thumb and the forearm, toward the body's middle.
        let inward = if wrist.x < 0.0 { Vec3::X } else { -Vec3::X };
        let palm = across.filter(|a| a.dot(thumb).abs() < 0.5).max_by(|a, b| (rot * *a).normalize_or_zero().dot(inward).total_cmp(&(rot * *b).normalize_or_zero().dot(inward))).unwrap_or(Vec3::ZERO);
        Some(HandBone { node, parent, thumb, palm })
    };
    let hands = [hand("right"), hand("left")];
    let back = back_bone(&model, &rest);
    let hip = [hip_bone(&model, &rest, false), hip_bone(&model, &rest, true)];
    let height = standing(def, &model);
    let (frame, ppu, target_y) = layout(def, height);
    let long = long_body(&model);
    // (Texels per model unit, then per world pixel: drawn `def.height` world pixels tall.)
    let (texels, picture_side) = model.texture.as_ref().map_or((0.0, 0), |t| (texel_density(&model, t.width as f32, t.height as f32) * height / def.height.max(4.0), t.width.min(t.height) as u32));
    // (The picture is the core's: the mesh keeps none, or every model's texture was held twice.)
    let texture = model.texture.take().map(std::sync::Arc::new);
    let emissive = model.emissive.take();
    let still = (model.clips.is_empty() && model.joints.len() <= 1).then(|| model.bounds());
    let ground = still.filter(|(lo, _)| lo.y < height * 0.1).map(|(lo, hi)| Rect::new(lo.x, lo.z, hi.x - lo.x, hi.z - lo.z));
    let lowest = still.map_or(0.0, |(lo, _)| lo.y);
    let (highest, half) = still.map_or((0.0, 0.0), |(lo, hi)| (hi.y, hi.x.max(-lo.x)));
    let reach = { let (lo, hi) = still.unwrap_or_else(|| model.bounds()); lo.abs().max(hi.abs()).length() };
    let shape = shape_of(def, &model);
    let rig = super::super::sway::rig_of(&model);
    let grid = super::super::cloth::sheet_of(def, &mut model, rig.as_ref()).map(std::sync::Arc::new);
    Core { def: effective(def, fitted.as_deref()), model, texture, emissive, align, hands, back, hip, frame, height, ppu, target_y, fitted, long, ground, reach, lowest, highest, half, masks: Vec::new(), mask_notes: Vec::new(), panes: Vec::new(), shape, rig, grid, texels, picture_side }
}

/// The standing figure's height in model units: [`ModelDef::stand`] when the file is only a
/// piece of it, else the mesh's own.
pub(super) fn standing(def: &ModelDef, model: &Model) -> f32 {
    if def.stand > 0.0 {
        return def.stand;
    }
    let (lo, hi) = model.bounds();
    (hi.y - lo.y).max(1e-3)
}

/// Whether a model at rest is much longer from front to back than it is wide: an animal on four
/// legs, a fish. (People, with their arms, are wider than deep; a spider is as wide as long.)
pub(super) fn long_body(model: &Model) -> bool {
    let (lo, hi) = model.bounds();
    let size = hi - lo;
    size.z > size.x * 1.5 && size.z > size.y * 0.6
}

/// A model's frame (image pixels), pixels per model unit and camera target height: the standing
/// figure 2 x `def.height` image pixels tall in a frame with room for raised arms and swings.
fn layout(def: &ModelDef, height: f32) -> ((u32, u32), f32, f32) {
    let fig = def.height.max(4.0) * PX;
    let ppu = fig / height;
    let frame = (((fig * 1.1) as u32 + 1) & !1, ((fig * 1.3) as u32 + 1) & !1);
    let target_y = (frame.1 as f32 / 2.0 - FEET_MARGIN) / (ppu * ELEVATION.to_radians().cos());
    (frame, ppu, target_y)
}
