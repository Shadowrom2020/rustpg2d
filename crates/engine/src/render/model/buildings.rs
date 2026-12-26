//! The building props' models: built when they are needed ([`BuildingKit`]), or again when edited.

use super::*;

impl Models {
    /// Building `id` (or any other model: nothing) is in its place: once every building asked
    /// for is, the pictures read for them are let go of ([`BuildingKit::forget`]).
    pub(super) fn building_arrived(&self, id: &str) {
        let Some(b) = self.buildings.as_ref().filter(|b| b.builds(id)) else { return };
        let mut waits = self.building_waits.borrow_mut();
        waits.remove(id);
        if waits.is_empty() {
            b.forget();
        }
    }

    /// Builds the models of the building props of `db` ([`crate::building`]), their pictures read
    /// through `read`.
    pub(super) fn add_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        let others = neighbours(db, &[]);
        // Their meshes and pictures here (the pictures are read through `picture`), then each
        // made a model with its texture ready for the card side by side ([`Levels`]: a
        // building's texture is large, and the first frame showing it only uploads it).
        let built: Vec<std::sync::Mutex<Option<(ModelDef, crate::building::Built)>>> = db
            .props
            .iter()
            .filter(|p| p.model.is_empty())
            .filter_map(|p| {
                let shape = p.building.as_ref()?;
                let built = crate::building::build_joined(shape, p.hitbox, crate::building::style_of(db, shape), crate::building::seed(&p.id, None), picture, &others);
                let id = crate::building::model_id(&p.id);
                Some(std::sync::Mutex::new(Some((building_def(&id, &p.name, built.height), built))))
            })
            .collect();
        let cores = crate::threads::run_side_by_side(&built, crate::threads::threads_now(), &|b| {
            let (def, built) = b.lock().ok()?.take()?;
            Some(building_core(&def, built))
        });
        for (core, levels) in cores.into_iter().flatten() {
            let l = Loaded::with_picture(std::sync::Arc::new(core), self.lets_go_of_pictures);
            *l.levels.borrow_mut() = levels;
            self.put_building(l);
        }
    }

    /// Builds the building props' models again (a picture of theirs changed in the editor), their pictures
    /// through `picture`: the old ones and their rendered poses go. Loading on demand, each is built when it is next
    /// asked for, its pictures read from their files.
    pub fn rebuild_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        self.cache.borrow_mut().forget(|k| crate::building::prop_of(&k.model).is_some());
        if let Some(kit) = self.buildings.clone() {
            kit.start_again(db);
            self.drop_buildings(|id| !kit.builds(id));
            self.empty_buildings(|_| true);
            for id in kit.ids() {
                self.await_building(id);
            }
            return;
        }
        self.drop_buildings(|_| true);
        self.add_buildings(db, picture);
    }

    /// Builds the models of building props `changed` again (their shapes, or the style they name, are being edited: `db` may
    /// still hold the old ones), and those of the buildings joined to them, their pictures through `picture`; a
    /// prop that is no building loses its. The ids of the models built again (or to be built again when next asked
    /// for: [`Models::rebuild_buildings`]) or gone.
    pub fn rebuild_some(&mut self, changed: &[crate::defs::PropDef], db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) -> Vec<String> {
        let mut out = Vec::new();
        let is_changed = |id: &str| changed.iter().any(|p| p.id == id);
        let partners: Vec<&crate::defs::PropDef> = db.props.iter().filter(|o| !is_changed(&o.id) && o.building.as_ref().is_some_and(|b| b.joins.iter().any(|j| is_changed(&j.prop)))).collect();
        let all: Vec<&crate::defs::PropDef> = changed.iter().chain(partners).collect();
        let is_one = |id: &str| crate::building::prop_of(id).is_some_and(|b| all.iter().any(|q| q.id == b));
        self.cache.borrow_mut().forget(|k| is_one(&k.model));
        if let Some(kit) = self.buildings.clone() {
            kit.follow(db, changed);
            out.extend(self.empty_buildings(is_one));
            self.drop_buildings(|id| is_one(id) && !kit.builds(id));
            for q in all.iter().filter(|q| q.building.is_some() && q.model.is_empty()) {
                self.await_building(crate::building::model_id(&q.id));
            }
        } else {
            let others = neighbours(db, changed);
            self.drop_buildings(is_one);
            for q in &all {
                if let (Some(shape), true) = (&q.building, q.model.is_empty()) {
                    let built = crate::building::build_joined(shape, q.hitbox, crate::building::style_of(db, shape), crate::building::seed(&q.id, None), picture, &others);
                    let (core, levels) = building_core(&building_def(&crate::building::model_id(&q.id), &q.name, built.height), built);
                    let l = Loaded::of(std::sync::Arc::new(core));
                    *l.levels.borrow_mut() = levels;
                    self.put_building(l);
                }
            }
        }
        out.extend(all.iter().map(|q| crate::building::model_id(&q.id)));
        out.sort();
        out.dedup();
        out
    }

    /// The windows of building model `id` as its mesh has them, when it is loaded.
    pub(crate) fn panes(&self, id: &str) -> Option<&[crate::building::Pane]> {
        Some(self.loaded_now(id)?.panes.as_slice())
    }
}

/// The model definition of a building's model `id`: drawn `height` world pixels tall from the
/// ground (a roof alone floats: its own mesh is shorter than that).
fn building_def(id: &str, name: &str, height: f32) -> ModelDef {
    ModelDef { name: name.to_string(), height, stand: height / crate::project::TILE_SIZE as f32, ..ModelDef::new(id, "") }
}

/// A built building's model (`model`, [`crate::building::build_joined`]) made a model of `def`, with its
/// texture made ready for the card ([`Levels`]: a building's texture is large, and the first frame
/// showing it only uploads it).
fn building_core(def: &ModelDef, built: crate::building::Built) -> (Core, Option<Levels>) {
    let crate::building::Built { mut model, panes, .. } = built;
    // (Its texture bled here, as the card's first level: every other use of it reads only its
    // drawn texels.)
    if let Some(t) = model.texture.as_mut() {
        t.bleed(4);
    }
    let core = Core { panes, ..core_of(def, model, None) };
    // (Buildings keep their detail: their pictures are cut at a density of their own, `building.rs`.)
    let levels = core.texture.as_ref().map(|t| Levels::of(t, core.emissive.as_ref(), 0));
    (core, levels)
}

/// A texture reference's picture, as [`BuildingKit`] keeps it: the texture, frame and size in frames.
type CutKey = (String, u32, u32, u32);

/// How many threads read and cut a page's pictures (few: other models load beside it).
const PAGE_THREADS: usize = 4;

/// A value made once by whoever asks first, the others waiting for it (on any thread).
pub(super) type Once<T> = std::sync::Arc<std::sync::OnceLock<T>>;

/// A page of pictures several buildings show ([`crate::building::Pages`]) as a texture: made once, on the thread that builds
/// the first of them, sent to the card once, and gone with the last of them.
#[derive(Default)]
pub(super) struct SharedPage {
    made: std::sync::OnceLock<()>,
    /// The picture and its levels until they are on the card.
    picture: std::sync::Mutex<Option<(Image, Levels)>>,
}

thread_local! {
    /// The pages on the card (the main thread's; textures are made only there).
    static ON_CARD: RefCell<Vec<(std::sync::Weak<SharedPage>, Texture2D)>> = const { RefCell::new(Vec::new()) };
}

impl SharedPage {
    /// Makes its picture when it hasn't one yet (whoever comes meanwhile waits).
    fn make(&self, image: impl FnOnce() -> Image) {
        self.made.get_or_init(|| {
            let mut image = image();
            image.bleed(4);
            let levels = Levels::of(&image, None, 0);
            *lock(&self.picture) = Some((image, levels));
        });
    }

    /// Its texture, sent to the card when first asked for (the main thread).
    pub(super) fn texture(self: &std::sync::Arc<Self>) -> Option<Texture2D> {
        ON_CARD.with(|c| {
            let mut c = c.borrow_mut();
            c.retain(|(p, _)| p.strong_count() > 0);
            if let Some((_, t)) = c.iter().find(|(p, _)| std::ptr::eq(p.as_ptr(), std::sync::Arc::as_ptr(self))) {
                return Some(t.clone());
            }
            let (image, levels) = lock(&self.picture).take()?;
            let t = levels.upload(&image, None, Default::default());
            c.push((std::sync::Arc::downgrade(self), t.clone()));
            Some(t)
        })
    }

    /// What it holds in memory.
    pub(super) fn bytes(&self) -> usize {
        lock(&self.picture).as_ref().map_or(0, |(i, l)| i.bytes.len() + l.bytes())
    }
}

/// The definitions the buildings are built from, and the pages their pictures lie on.
#[derive(Clone)]
struct Kinds {
    /// The building props, their styles and the textures their pictures are of.
    db: Database,
    pages: crate::building::Pages,
}

/// Builds the building props' models one by one on any thread (the game: when a map that shows
/// them is needed, [`Models::lazy`]): a prop's own, and one for each place it stands at ([`crate::building::place_id`]). How a
/// building looks depends only on the definitions (its shape, its style, those of the buildings it joins:
/// [`neighbours`]), the sheets' pictures and its place. Buildings showing the same pictures share a texture
/// ([`SharedPage`]). The sheets decoded and the pictures cut from them are kept while buildings are being built and let
/// go of once those asked for are all in ([`BuildingKit::forget`]).
pub(super) struct BuildingKit {
    /// (A build takes them as they are when it begins, an edit puts new ones in.)
    now: std::sync::Mutex<std::sync::Arc<Kinds>>,
    read: Reader,
    /// The pages made so far, by number, as long as a building shows them.
    pages: std::sync::Mutex<HashMap<usize, std::sync::Weak<SharedPage>>>,
    pub(super) sheets: std::sync::Mutex<HashMap<String, Once<Option<std::sync::Arc<Image>>>>>,
    pub(super) cuts: std::sync::Mutex<HashMap<CutKey, Once<Option<crate::building::Picture>>>>,
}

/// What of `db` buildings are built from, `changed` in place of its copies there.
fn building_part(db: &Database, changed: &[crate::defs::PropDef]) -> Database {
    let mut props: Vec<crate::defs::PropDef> = db.props.iter().filter(|p| p.building.is_some() && !changed.iter().any(|c| c.id == p.id)).cloned().collect();
    props.extend(changed.iter().filter(|p| p.building.is_some()).cloned());
    let mut out = Database { props, building_styles: db.building_styles.clone(), ..Database::default() };
    let used: std::collections::HashSet<&str> = out.props.iter().filter_map(|p| p.building.as_ref()).flat_map(|b| b.pictures()).chain(out.building_styles.iter().flat_map(|s| s.pictures())).map(|t| t.texture.as_str()).collect();
    let textures = db.textures.iter().filter(|t| used.contains(t.id.as_str())).cloned().collect();
    out.textures = textures;
    out.reindex();
    out
}

impl BuildingKit {
    pub(super) fn of(db: &Database, read: Reader) -> BuildingKit {
        let db = building_part(db, &[]);
        let pages = crate::building::Pages::of(&db);
        BuildingKit { now: std::sync::Mutex::new(std::sync::Arc::new(Kinds { db, pages })), read, pages: Default::default(), sheets: Default::default(), cuts: Default::default() }
    }

    fn now(&self) -> std::sync::Arc<Kinds> {
        lock(&self.now).clone()
    }

    /// Takes the definitions of `db` anew, and every picture.
    fn start_again(&self, db: &Database) {
        let db = building_part(db, &[]);
        let pages = crate::building::Pages::of(&db);
        *lock(&self.now) = std::sync::Arc::new(Kinds { db, pages });
        lock(&self.pages).clear();
        self.forget();
    }

    /// Takes the definitions of `db` with `changed` in place of its copies; the pages made stay as they are.
    fn follow(&self, db: &Database, changed: &[crate::defs::PropDef]) {
        let mut now = lock(&self.now);
        let mut pages = now.pages.clone();
        let db = building_part(db, changed);
        pages.follow(&db, changed);
        *now = std::sync::Arc::new(Kinds { db, pages });
    }

    /// The model ids of the buildings it builds (the props' without a model of their own, as
    /// [`Models::add_buildings`]), in the props' order.
    pub(super) fn ids(&self) -> Vec<String> {
        self.now().db.props.iter().filter(|p| p.model.is_empty()).map(|p| crate::building::model_id(&p.id)).collect()
    }

    /// Whether model `id` is one of the buildings it builds (a prop's own or one at a place).
    pub(super) fn builds(&self, id: &str) -> bool {
        crate::building::prop_of(id).is_some_and(|p| self.now().db.prop(p).is_some_and(|p| p.model.is_empty()))
    }

    /// Building model `id` built (as [`make`] makes a model), how long it took (ms).
    pub(super) fn build(&self, id: &str) -> Result<(Made, f64), String> {
        let t0 = crate::sys::now_secs();
        let now = self.now();
        let p = crate::building::prop_of(id).and_then(|p| now.db.prop(p)).filter(|p| p.model.is_empty()).ok_or("no such building")?;
        let shape = p.building.as_ref().ok_or("no such building")?;
        let k = now.pages.page_of(&p.id).ok_or("its pictures have no page")?;
        let seed = crate::building::seed(&p.id, crate::building::place_of(id));
        let built = crate::building::build_on_page(shape, p.hitbox, crate::building::style_of(&now.db, shape), seed, &now.pages, k, &neighbours(&now.db, &[]));
        let (core, _) = building_core(&building_def(id, &p.name, built.height), built);
        let page = {
            let mut pages = lock(&self.pages);
            let held = pages.get(&k).and_then(|p| p.upgrade());
            held.unwrap_or_else(|| {
                let page = std::sync::Arc::new(SharedPage::default());
                pages.insert(k, std::sync::Arc::downgrade(&page));
                page
            })
        };
        page.make(|| now.pages.image(k, PAGE_THREADS, &|sp| self.picture(&now.db, sp)));
        Ok((Made::Building(std::sync::Arc::new(core), Some(page)), (crate::sys::now_secs() - t0) * 1000.0))
    }

    /// Texture reference `sp`'s picture, as [`crate::building::picture_reader`] reads it: cut once.
    pub(super) fn picture(&self, db: &Database, sp: &crate::defs::TextureRef) -> Option<crate::building::Picture> {
        let cell = lock(&self.cuts).entry((sp.texture.clone(), sp.frame, sp.w, sp.h)).or_default().clone();
        cell.get_or_init(|| {
            let def = db.textures.iter().find(|s| s.id == sp.texture)?;
            crate::building::cut_picture(def, &*self.sheet(&def.image)?, sp)
        })
        .clone()
    }

    /// The picture of sheet file `file` decoded (once).
    fn sheet(&self, file: &str) -> Option<std::sync::Arc<Image>> {
        let cell = lock(&self.sheets).entry(file.to_string()).or_default().clone();
        cell.get_or_init(|| crate::building::decode_sheet(&*self.read, file).map(std::sync::Arc::new)).clone()
    }

    /// Lets go of the sheets and pictures read so far (a building still being built holds those it
    /// reads until it is done).
    pub(super) fn forget(&self) {
        lock(&self.sheets).clear();
        lock(&self.cuts).clear();
    }
}

/// `m` locked, also when a thread panicked holding it (what it guards is whole either way).
pub(super) fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Building props' shapes and footprints by id, `changed` instead of their copies in `db`.
fn neighbours<'a>(db: &'a Database, changed: &'a [crate::defs::PropDef]) -> impl Fn(&str) -> Option<(crate::defs::BuildingShape, [f32; 2])> + 'a {
    move |id: &str| {
        let p = changed.iter().find(|p| p.id == id).or_else(|| db.prop(id))?;
        Some((p.building.clone()?, p.hitbox))
    }
}
