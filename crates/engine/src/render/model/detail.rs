//! The models' textures follow the texture detail ([`Models::follow_plan`], [`super::super::detail`]), and close
//! views have theirs at full detail ([`Models::set_close`]).

use super::*;

thread_local! {
    /// A close view is being drawn ([`Models::set_close`]).
    static CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The frame a close view was last drawn in.
    pub(super) static CLOSE_FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The textures made at full detail for close views (model, key): let go of once none showed
    /// for [`CLOSE_KEEP_FRAMES`].
    pub(super) static CLOSE_MADE: RefCell<Vec<(String, u64)>> = const { RefCell::new(Vec::new()) };
    /// Full-detail textures a close view asked for of models that let go of their pictures (model,
    /// key, how to make it): their pictures are read again beside the frame ([`Models::close_textures`]),
    /// the texture the map view has drawn meanwhile.
    pub(super) static CLOSE_WANTED: RefCell<Vec<(String, u64, Recipe)>> = const { RefCell::new(Vec::new()) };
    /// The textures made of them (model, key, the frame a close view last showed the model): each
    /// goes [`CLOSE_KEEP_FRAMES`] after that, whatever other close views show (the HUD's portrait
    /// of the hero is one in every frame).
    pub(super) static CLOSE_REREAD: RefCell<Vec<(String, u64, u64)>> = const { RefCell::new(Vec::new()) };
    /// The texture detail the models' textures and poses are made with now ([`Models::follow_plan`]:
    /// the plan the view asks for, once every texture on the card was made again for it). Kept by
    /// thread: textures are made on the main thread (a test's models on its own).
    pub(super) static APPLIED: std::cell::Cell<super::super::detail::Plan> = const { std::cell::Cell::new(super::super::detail::Plan::FULL) };
    /// A texture was kept with other levels than the detail now wants (made while textures were
    /// being made again, or by a job asked for before): [`Models::follow_plan`] makes it again.
    pub(super) static STALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The texture detail the models are made with now ([`APPLIED`]).
pub(super) fn applied() -> super::super::detail::Plan {
    APPLIED.with(|a| a.get())
}

/// How many frames the full-detail textures of a close view are kept after it was last drawn.
pub(super) const CLOSE_KEEP_FRAMES: u64 = 120;

pub(super) fn close_now() -> bool {
    CLOSE.with(|c| c.get())
}

/// Frames the live poses of the detail before are kept after another was taken: figures past a
/// frame's budget of new poses show them meanwhile ([`LIVE_PER_FRAME`]).
const OLD_POSES_FRAMES: u64 = 30;

/// A texture to make again for another texture detail ([`Models::follow_plan`]): the job, without
/// its picture, which is taken on the thread: the one the model holds, or read again (the model
/// let go of it: by its id).
struct Remake {
    job: TextureJob,
    picture: Option<std::sync::Arc<Image>>,
    reread: Option<String>,
}

/// Textures made again for another detail sent to the card a frame at most ([`Models::follow_plan`]):
/// a remake's fifty at once held a frame up for 40 ms, six 11 ms (debug build).
const ADOPT_PER_FRAME: usize = 3;

/// Makes `jobs` on this thread and up to [`crate::threads::THREADS_BESIDE`] more: the pictures let
/// go of read again through `rework` (each model's once), then the textures made ready.
/// `stop`: no longer wanted (another detail asked for): what is left is not made.
fn remade(jobs: Vec<Remake>, rework: Option<super::super::loading::Work<Need, (Made, f64)>>, stop: &std::sync::atomic::AtomicBool) -> Vec<TextureMade> {
    let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
    let watch = crate::perf::Watch::start();
    let mut ids: Vec<String> = jobs.iter().filter_map(|j| j.reread.clone()).collect();
    ids.sort();
    ids.dedup();
    let read = crate::threads::run_side_by_side(&ids, crate::threads::THREADS_BESIDE, &|id| match rework.as_ref().filter(|_| !stopped()).map(|w| w(&Need::Model(id.clone()))) {
        Some(Ok((Made::Model(core), _))) => core.texture.clone(),
        _ => None,
    });
    let pictures: HashMap<&String, std::sync::Arc<Image>> = ids.iter().zip(read).filter_map(|(id, p)| Some((id, p?))).collect();
    let jobs: Vec<std::sync::Mutex<Option<TextureJob>>> = jobs
        .into_iter()
        .filter_map(|Remake { mut job, picture, reread }| {
            let picture = picture.or_else(|| pictures.get(reread.as_ref()?).cloned())?;
            job.image = Some((*picture).clone());
            Some(std::sync::Mutex::new(Some(job)))
        })
        .collect();
    let made: Vec<TextureMade> = crate::threads::run_side_by_side(&jobs, crate::threads::THREADS_BESIDE, &|j| j.lock().ok().and_then(|mut j| j.take()).filter(|_| !stopped()).map(TextureJob::make)).into_iter().flatten().collect();
    if stopped() {
        return Vec::new();
    }
    crate::perf::step("detail", "textures", watch.total(), &format!("made={} read_again={}", made.len(), ids.len()));
    made
}

impl Models {
    /// The loaded models with a texture on the card by the top levels the texture detail leaves out
    /// of theirs now ([`Loaded::detail_skip`]): `N0/N1/N2/N3`, and how many of their textures were
    /// made for another detail than the one now (`:other=N`; `status`'s `texture_detail=`).
    pub fn detail_said(&self) -> String {
        let (mut n, mut other) = ([0usize; 4], 0);
        for l in self.loaded.values().filter_map(|s| s.get().and_then(Option::as_ref)).filter(|l| !l.textures.borrow().is_empty()) {
            n[l.detail_skip(1.0).min(3) as usize] += 1;
            other += l.recipes.borrow().values().filter(|r| !r.close && r.skip != l.skip_at(applied(), r.drawn)).count();
        }
        format!("{}/{}/{}/{}:other={other}", n[0], n[1], n[2], n[3])
    }

    /// Follows texture detail `target` ([`super::super::detail::plan`], each frame): when it changed, every
    /// texture on the card that would leave out other levels at `target` is made again beside the
    /// frame (on a thread; a model that let go of its picture reads it again from its file), the
    /// textures before drawn meanwhile; once all are there, the models take `target` (their poses
    /// and still meshes their new textures) and the textures made for the detail before go. On a
    /// fixed clock ([`super::super::detail::fixed_clock`]) all of it in this frame.
    pub fn follow_plan(&self, target: super::super::detail::Plan) {
        // Made: sent to the card a few a frame, then taken.
        let adopting = self.adopting.borrow_mut().take();
        if let Some((plan, mut made)) = adopting {
            if plan == target {
                let _t = crate::perf::span("detail_adopt");
                let rest = made.split_off(made.len().min(ADOPT_PER_FRAME));
                self.keep_remade(made);
                if rest.is_empty() {
                    self.take_plan(target);
                } else {
                    *self.adopting.borrow_mut() = Some((plan, rest));
                }
                return;
            }
        }
        let mut remake = self.remake.borrow_mut();
        if let Some((plan, handle, stop)) = remake.as_ref() {
            if *plan == target {
                if !handle.is_finished() {
                    return;
                }
                let Some((_, handle, _)) = remake.take() else { return };
                drop(remake);
                *self.adopting.borrow_mut() = Some((target, handle.join().unwrap_or_default()));
                return;
            }
            // (Made for a detail no longer wanted: told to stop, and dropped.)
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            *remake = None;
        }
        drop(remake);
        if applied() == target && !STALE.with(|s| s.replace(false)) {
            return;
        }
        let jobs = self.remake_jobs(target);
        if jobs.is_empty() {
            if applied() != target {
                self.take_plan(target);
            }
            return;
        }
        let rework = self.rework.clone();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        if super::super::detail::fixed_clock() {
            let made = remade(jobs, rework, &stop);
            self.keep_remade(made);
            self.take_plan(target);
            return;
        }
        let told = stop.clone();
        match std::thread::Builder::new().name("rustpg-detail".into()).spawn(crate::say::carried(move || remade(jobs, rework, &told))) {
            Ok(h) => *self.remake.borrow_mut() = Some((target, h, stop)),
            Err(_) => self.take_plan(target),
        }
    }

    /// The textures on the card that `target` wants with other levels left out, as jobs (each
    /// look's once; a picture let go of read again, but not a building's: its texture is whole).
    fn remake_jobs(&self, target: super::super::detail::Plan) -> Vec<Remake> {
        let mut out: Vec<Remake> = Vec::new();
        for (id, slot) in &self.loaded {
            let Some(Some(l)) = slot.get() else { continue };
            let textures = l.textures.borrow();
            let recipes = l.recipes.borrow();
            let mut keys = std::collections::HashSet::new();
            for r in recipes.values().filter(|r| !r.close) {
                let skip = l.skip_at(target, r.drawn);
                let key = keyed(r.base, skip);
                if skip == r.skip || textures.contains_key(&key) || !keys.insert(key) {
                    continue;
                }
                let picture = l.image();
                if picture.is_none() && (!self.on_demand.contains(id) || crate::building::prop_of(id).is_some()) {
                    continue;
                }
                let tints = r.tints.iter().filter_map(|(n, c)| l.masks.iter().find(|m| m.name == *n).map(|m| (m.clone(), *c))).collect();
                let recipe = Recipe { skip, close: false, ..r.clone() };
                let job = TextureJob { target: TextureTarget::Model(id.clone(), key), image: None, glow: l.emissive.clone(), features: r.features.clone(), tints, skip, recipe: Some(recipe) };
                out.push(Remake { reread: picture.is_none().then(|| id.clone()), job, picture });
            }
        }
        out
    }

    /// The full-detail textures close views asked for of models that let go of their pictures
    /// ([`CLOSE_WANTED`]): the pictures read again and the textures made beside the frame (on a
    /// thread; on a fixed clock in this frame, [`super::super::detail::fixed_clock`]), as a change of plan
    /// makes them ([`remade`]); once on the card the close views' poses are made again with them,
    /// and each goes once no close view showed its model for [`CLOSE_KEEP_FRAMES`]
    /// ([`Models::let_go_of_close_rereads`]). (A dialog's bust of a whole model without colour
    /// features, e.g. the example's guard: about 5 MB on the card while it shows.)
    pub(super) fn close_textures(&self) {
        let running = self.close_remake.borrow().as_ref().map(|h| h.is_finished());
        let made = match running {
            Some(false) => return,
            Some(true) => self.close_remake.borrow_mut().take().and_then(|h| h.join().ok()).unwrap_or_default(),
            None => {
                let wanted = CLOSE_WANTED.with(|w| std::mem::take(&mut *w.borrow_mut()));
                let mut jobs: Vec<Remake> = Vec::new();
                for (id, key, recipe) in wanted {
                    let Some(l) = self.loaded_now(&id).filter(|l| self.on_demand.contains(&id) && l.image().is_none() && !l.textures.borrow().contains_key(&key)) else { continue };
                    if jobs.iter().any(|j| j.job.target == TextureTarget::Model(id.clone(), key)) {
                        continue;
                    }
                    let job = TextureJob { target: TextureTarget::Model(id.clone(), key), image: None, glow: l.emissive.clone(), features: Vec::new(), tints: Vec::new(), skip: 0, recipe: Some(recipe) };
                    jobs.push(Remake { job, picture: None, reread: Some(id) });
                }
                if jobs.is_empty() || self.rework.is_none() {
                    return;
                }
                let rework = self.rework.clone();
                let stop = std::sync::atomic::AtomicBool::new(false);
                if !super::super::detail::fixed_clock() {
                    if let Ok(h) = std::thread::Builder::new().name("rustpg-close".into()).spawn(crate::say::carried(move || remade(jobs, rework, &stop))) {
                        *self.close_remake.borrow_mut() = Some(h);
                    }
                    return;
                }
                remade(jobs, rework, &stop)
            }
        };
        if made.is_empty() {
            return;
        }
        let frame = self.cache.borrow().frame;
        for t in &made {
            if let TextureTarget::Model(id, key) = &t.target {
                CLOSE_REREAD.with(|m| m.borrow_mut().push((id.clone(), *key, frame)));
            }
        }
        self.keep_remade(made);
        self.forget_close_poses();
    }

    /// The textures [`Models::close_textures`] made that no close view showed for
    /// [`CLOSE_KEEP_FRAMES`] go (not one the map view draws at this detail too).
    pub(super) fn let_go_of_close_rereads(&self) {
        let frame = self.cache.borrow().frame;
        let gone: Vec<(String, u64)> = CLOSE_REREAD.with(|m| {
            let mut m = m.borrow_mut();
            let gone = m.iter().filter(|(_, _, seen)| frame > seen + CLOSE_KEEP_FRAMES).map(|(id, key, _)| (id.clone(), *key)).collect();
            m.retain(|(_, _, seen)| frame <= seen + CLOSE_KEEP_FRAMES);
            gone
        });
        if gone.is_empty() {
            return;
        }
        for (id, key) in gone {
            let Some(l) = self.loaded_now(&id) else { continue };
            if l.recipes.borrow().get(&key).is_some_and(|r| r.close && keyed(r.base, l.skip_at(applied(), r.drawn)) != key) {
                l.textures.borrow_mut().remove(&key);
                l.recipes.borrow_mut().remove(&key);
            }
        }
        self.forget_close_poses();
    }

    /// The close views' poses go (they hold the textures they were made with): made again when next
    /// asked for.
    fn forget_close_poses(&self) {
        let mut c = self.cache.borrow_mut();
        c.forget(|k| k.detail == 1);
        c.live.retain(|k, _| k.detail != 1);
    }

    /// Sends textures made again for another detail to the card (models let go of meanwhile left out).
    fn keep_remade(&self, made: Vec<TextureMade>) {
        for t in made {
            if let TextureTarget::Model(id, key) = &t.target {
                if let Some(l) = self.loaded_now(id).filter(|l| !l.textures.borrow().contains_key(key)) {
                    l.keep_texture(*key, t.upload(l.model.wrap), t.recipe.clone().unwrap_or_default());
                }
            }
        }
    }

    /// The models take texture detail `target`: their poses are made again with it (the textures
    /// are there), and each texture another of the same look replaces at `target` goes (the close
    /// views' by their own rule).
    fn take_plan(&self, target: super::super::detail::Plan) {
        APPLIED.with(|a| a.set(target));
        self.detail_stamp.set(self.detail_stamp.get() + 1);
        let now = hash(&target);
        let mut c = self.cache.borrow_mut();
        // (Live poses of the detail before stay a little: a figure past the frame's budget of new
        // poses shows one of them meanwhile, its texture with it.)
        c.forget(|k| k.detail != 1 && k.detail != now);
        self.old_poses_until.set(Some(c.frame + OLD_POSES_FRAMES));
        drop(c);
        for l in self.loaded.values().filter_map(|s| s.get().and_then(Option::as_ref)) {
            let gone: Vec<u64> = {
                let textures = l.textures.borrow();
                let recipes = l.recipes.borrow();
                recipes.iter().filter(|(_, r)| !r.close).filter(|(_, r)| { let w = l.skip_at(target, r.drawn); w != r.skip && textures.contains_key(&keyed(r.base, w)) }).map(|(k, _)| *k).collect()
            };
            for k in gone {
                l.textures.borrow_mut().remove(&k);
                l.recipes.borrow_mut().remove(&k);
            }
        }
    }

    /// How many times the models took another texture detail ([`Models::follow_plan`]): the scene's
    /// still meshes take their textures again when it changed.
    pub fn detail_stamp(&self) -> u64 {
        self.detail_stamp.get()
    }

    /// Whether textures are being made again for another texture detail (tests, `status`).
    pub fn remaking(&self) -> bool {
        self.remake.borrow().is_some() || self.adopting.borrow().is_some()
    }

    /// Poses asked for from now on are of a close view (`on`: the creator's figure, the character
    /// window's, a dialog's bust): their textures at full detail ([`super::super::detail`]), made when first
    /// asked for and let go of a while after no close view showed them; `false` after drawing it.
    pub fn set_close(&self, on: bool) {
        CLOSE.with(|c| c.set(on));
        if on {
            CLOSE_FRAME.with(|f| f.set(self.cache.borrow().frame));
        }
    }
}

/// [`SHARED_TEXTURES`]: each file's picture by its bytes' hash and length.
/// A remake of the textures for a plan beside the frame: its plan, its thread and the flag that stops it.
pub(super) type Remaking = (super::super::detail::Plan, std::thread::JoinHandle<Vec<TextureMade>>, std::sync::Arc<std::sync::atomic::AtomicBool>);
