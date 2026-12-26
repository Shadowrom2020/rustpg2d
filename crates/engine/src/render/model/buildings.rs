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
        let others = neighbours(db, None);
        // Their meshes and pictures here (the pictures are read through `picture`), then each
        // made a model with its texture ready for the card side by side ([`Levels`]: a
        // building's texture is large, and the first frame showing it only uploads it).
        let built: Vec<std::sync::Mutex<Option<(ModelDef, Model)>>> = db
            .props
            .iter()
            .filter(|p| p.model.is_empty())
            .filter_map(|p| {
                let shape = p.building.as_ref()?;
                let built = crate::building::build_joined(shape, p.hitbox, picture, &others);
                let id = crate::building::model_id(&p.id);
                Some(std::sync::Mutex::new(Some((building_def(&id, &p.name, built.height), built.model))))
            })
            .collect();
        let cores = crate::threads::run_side_by_side(&built, crate::threads::threads_now(), &|b| {
            let (def, model) = b.lock().ok()?.take()?;
            Some(building_core(&def, model))
        });
        for (core, levels) in cores.into_iter().flatten() {
            let l = Loaded::with_picture(std::sync::Arc::new(core), self.lets_go_of_pictures);
            *l.levels.borrow_mut() = levels;
            self.put_building(l);
        }
    }

    /// Builds the building props' models again (one changed in the editor), their pictures
    /// through `picture`: the old ones and their rendered poses go.
    pub fn rebuild_buildings(&mut self, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) {
        self.drop_buildings(|_| true);
        self.cache.borrow_mut().forget(|k| crate::building::prop_of(&k.model).is_some());
        self.add_buildings(db, picture);
    }

    /// Builds building prop `p`'s model again (its shape is being edited: `db` may still hold the
    /// old one), and those of the buildings joined to it, their pictures through `picture`; a
    /// prop that is no building loses it. The ids of the models built again or gone.
    pub fn rebuild_building(&mut self, p: &crate::defs::PropDef, db: &Database, picture: &dyn Fn(&crate::defs::TextureRef) -> Option<crate::building::Picture>) -> Vec<String> {
        let mut changed = Vec::new();
        let others = neighbours(db, Some(p));
        let partners: Vec<&crate::defs::PropDef> = db.props.iter().filter(|o| o.id != p.id && o.building.as_ref().is_some_and(|b| b.joins.iter().any(|j| j.prop == p.id))).collect();
        for q in std::iter::once(p).chain(partners) {
            let id = crate::building::model_id(&q.id);
            self.drop_buildings(|b| b == id);
            self.cache.borrow_mut().forget(|k| k.model == id);
            if let (Some(shape), true) = (&q.building, q.model.is_empty()) {
                let built = crate::building::build_joined(shape, q.hitbox, picture, &others);
                let def = building_def(&id, &q.name, built.height);
                self.put_building(loaded(&def, &Database::default(), built.model, None));
            }
            changed.push(id);
        }
        changed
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
fn building_core(def: &ModelDef, mut model: Model) -> (Core, Option<Levels>) {
    // (Its texture bled here, as the card's first level: every other use of it reads only its
    // drawn texels.)
    if let Some(t) = model.texture.as_mut() {
        t.bleed(4);
    }
    let core = core_of(def, model, None);
    // (Buildings keep their detail: their pictures are cut at a density of their own, `building.rs`.)
    let levels = core.texture.as_ref().map(|t| Levels::of(t, core.emissive.as_ref(), 0));
    (core, levels)
}

/// A texture reference's picture, as [`BuildingKit`] keeps it: the texture, frame and size in frames.
type CutKey = (String, u32, u32, u32);

/// A value made once by whoever asks first, the others waiting for it (on any thread).
pub(super) type Once<T> = std::sync::Arc<std::sync::OnceLock<T>>;

/// Builds the building props' models one by one on any thread (the game: when a map that shows
/// them is needed, [`Models::lazy`]), each exactly the model [`Models::add_buildings`] makes: how a
/// building looks depends only on the definitions (its shape, those of the buildings it joins:
/// [`neighbours`]) and the sheets' pictures. The sheets decoded and the pictures cut from them
/// are kept while buildings are being built (those of a map share their walls and roofs) and let
/// go of once those asked for are all in ([`BuildingKit::forget`]).
pub(super) struct BuildingKit {
    /// The building props and the sheets their pictures are on.
    db: Database,
    read: Reader,
    pub(super) sheets: std::sync::Mutex<HashMap<String, Once<Option<std::sync::Arc<Image>>>>>,
    pub(super) cuts: std::sync::Mutex<HashMap<CutKey, Once<Option<crate::building::Picture>>>>,
}

impl BuildingKit {
    pub(super) fn of(db: &Database, read: Reader) -> BuildingKit {
        let props: Vec<crate::defs::PropDef> = db.props.iter().filter(|p| p.building.is_some()).cloned().collect();
        let mut files = Vec::new();
        for shape in props.iter().filter_map(|p| p.building.as_ref()) {
            crate::building::sheet_files(db, shape, &mut files);
        }
        let sheets = db.textures.iter().filter(|s| files.contains(&s.image)).cloned().collect();
        BuildingKit { db: Database { props, textures: sheets, ..Database::default() }, read, sheets: Default::default(), cuts: Default::default() }
    }

    /// The model ids of the buildings it builds (the props' without a model of their own, as
    /// [`Models::add_buildings`]), in the props' order.
    pub(super) fn ids(&self) -> Vec<String> {
        self.db.props.iter().filter(|p| p.model.is_empty()).map(|p| crate::building::model_id(&p.id)).collect()
    }

    /// Whether model `id` is one of the buildings it builds.
    pub(super) fn builds(&self, id: &str) -> bool {
        crate::building::prop_of(id).and_then(|p| self.db.prop(p)).is_some_and(|p| p.model.is_empty())
    }

    /// Building model `id` built (as [`make`] makes a model), how long it took (ms).
    pub(super) fn build(&self, id: &str) -> Result<(Made, f64), String> {
        let t0 = crate::sys::now_secs();
        let p = crate::building::prop_of(id).and_then(|p| self.db.prop(p)).filter(|p| p.model.is_empty()).ok_or("no such building")?;
        let shape = p.building.as_ref().ok_or("no such building")?;
        let built = crate::building::build_joined(shape, p.hitbox, &|sp| self.picture(sp), &neighbours(&self.db, None));
        let (core, levels) = building_core(&building_def(id, &p.name, built.height), built.model);
        Ok((Made::Building(std::sync::Arc::new(core), levels), (crate::sys::now_secs() - t0) * 1000.0))
    }

    /// Texture reference `sp`'s picture, as [`crate::building::picture_reader`] reads it: cut once.
    pub(super) fn picture(&self, sp: &crate::defs::TextureRef) -> Option<crate::building::Picture> {
        let cell = lock(&self.cuts).entry((sp.texture.clone(), sp.frame, sp.w, sp.h)).or_default().clone();
        cell.get_or_init(|| {
            let def = self.db.textures.iter().find(|s| s.id == sp.texture)?;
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

/// Building props' shapes and footprints by id, `changed` instead of its copy in `db`.
fn neighbours<'a>(db: &'a Database, changed: Option<&'a crate::defs::PropDef>) -> impl Fn(&str) -> Option<(crate::defs::BuildingShape, [f32; 2])> + 'a {
    move |id: &str| {
        let p = changed.filter(|p| p.id == id).or_else(|| db.prop(id))?;
        Some((p.building.clone()?, p.hitbox))
    }
}
