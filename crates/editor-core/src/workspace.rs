//! The workspace: an open project with its definitions, its open maps and what was changed. The
//! window, the editor script and the agent server all work on one of these.
//!
//! A workspace can live without a window and without a graphics adapter: textures (and with
//! them thumbnails and map pictures) are loaded only when it was opened with [`Gpu::Yes`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use rustpg_engine::map::Map;
use rustpg_engine::project::{Project, ProjectConfig};
use rustpg_engine::render::Assets;

use crate::doc::MapDoc;
use crate::files;
use crate::history::DbHistory;
use crate::project_file::ProjectFile;

/// What is selected on the map being worked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Selection {
    #[default]
    None,
    Entity(u32),
    Zone(u32),
    /// A piece of scenery (a decoration: it has no number, it is told by what it is).
    Scenery(rustpg_engine::decor::Decor),
    /// A rectangle of tiles `(x, y, w, h)` (copy / cut / delete).
    Region((u32, u32, u32, u32)),
}

/// What a map view shows besides the map.
#[derive(Clone, Copy, Debug)]
pub struct ViewOpts {
    pub grid: bool,
    pub collision: bool,
    pub zones: bool,
    /// The map's darkness and lights at `hour` (outdoor maps).
    pub lighting: bool,
    pub hour: f32,
    pub weather: bool,
    pub parallax: bool,
    /// Inside a building (a map lit *Indoors*) the near walls drawn whole, to build them; off:
    /// low, as the game draws them.
    pub whole_walls: bool,
}

impl Default for ViewOpts {
    fn default() -> ViewOpts {
        ViewOpts { grid: false, collision: false, zones: true, lighting: false, hour: 12.0, weather: false, parallax: true, whole_walls: false }
    }
}

/// Where a map view looks: the world point in its middle and screen pixels per world pixel.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub center: gfx::math::Vec2,
    pub zoom: f32,
}

/// A script as an editor shows it: the file and its text with the edits not written yet. Agents
/// and renames that rewrite the file keep it in step.
#[derive(Default)]
pub struct ScriptBuffer {
    pub script_file: Option<PathBuf>,
    pub script_text: String,
    pub script_saved: String,
    pub script_dirty: bool,
}

/// May textures be loaded (is `gfx` set up on this thread)?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gpu {
    Yes,
    /// No pictures: texture previews stay empty, map overviews aren't built.
    No,
}

pub struct Workspace {
    pub project: Project,
    /// False without a project (the home screen): `project` is then an empty placeholder.
    pub project_open: bool,
    /// The project file this workspace's folder is the working copy of.
    pub project_file: Option<ProjectFile>,
    /// The project's maps by name, sorted.
    pub maps: Vec<String>,
    /// The map being worked on.
    pub doc: Option<MapDoc>,
    /// The other open maps, with their undo histories.
    pub parked: BTreeMap<String, MapDoc>,
    /// The structures open as maps to work on (`structdoc.rs`), by id: each as its
    /// definition was when its map was last brought in line with it.
    pub struct_docs: BTreeMap<String, rustpg_engine::defs::StructureDef>,
    pub assets: Assets,
    pub gpu: Gpu,
    /// The definitions or project settings differ from the files.
    pub defs_dirty: bool,
    /// Definitions and project settings as last loaded / saved: `defs_dirty` is cleared again
    /// when the edits are reverted.
    pub defs_saved: Box<(rustpg_engine::defs::Database, ProjectConfig)>,
    /// Undo / redo of definition and project-setting changes.
    pub db_hist: DbHistory,
    /// The creator's own order: folders, tags, notes, favourites (`editor/meta.ron`).
    pub meta: crate::meta::Meta,
    /// What a load left out (unreadable definition entries or map objects), until dismissed.
    pub notices: Vec<String>,
    /// What loading the definitions left out, for the problems list.
    pub defs_warnings: Vec<String>,
    /// The last message for the person, and when (seconds of [`crate::now`]).
    pub status: (String, f64),
    /// The selection, camera and view options of the map being worked on.
    pub sel: Selection,
    pub cam: Cam,
    pub view: ViewOpts,
    /// The script open in an editor (named `db` as the 0.35 editor's Database state was, so the
    /// code that came over reads the same).
    pub db: ScriptBuffer,
    /// What the person is looking at and whether a question is open, as the window tells it
    /// (for agents asking about the editor's state).
    pub looking_at: String,
    pub asking: Option<String>,
    pub refs: crate::refs::Refs,
    pub map_refs: std::collections::HashMap<String, crate::refs::MapRefs>,
    pub problems: crate::problems::Problems,
    pub search: crate::search::Search,
    pub usages: crate::search::Usages,
    /// Generate art (Meshy): the jobs and the account's settings.
    pub art: crate::art::ArtState,
    pub art_settings: crate::art::ArtSettings,
    /// The asset library.
    pub lib: crate::library::LibState,
    /// Every undoable change in the order it was made.
    pub timeline: crate::timeline::Timeline,
    /// What each building prop's model was built from (`build.rs`: built again when its
    /// definition changes); `None` until the first look.
    pub buildings: Option<std::collections::HashMap<String, u64>>,
    /// The agent server and what it saw change on disk.
    pub mcp: crate::mcp::McpState,
    pub watch: crate::mcp::watcher::Watch,
    /// The search index is older than the project.
    pub search_stale: bool,
    /// Counts the times script files were rewritten on disk by a rename: a script editor showing
    /// one reloads it when this moved.
    pub scripts_rev: u64,
    /// Something changed that the problems list, the search index and the pickers' lists
    /// depend on: whoever keeps those looks here and clears it.
    pub stale: bool,
    /// Definitions and maps renamed or deleted since the window last looked: (kind, the old id,
    /// the new one; `None` = deleted). Their tabs follow the new id, or close.
    pub gone: Vec<(rustpg_engine::refactor::RefKind, String, Option<String>)>,
    /// The game is being exported on a thread (`exportjob.rs`), reading the project's files:
    /// saving waits until it is done.
    pub exporting: bool,
    /// What the game in the Play tab showed (dialogs, quests taken and done), for the tours.
    pub seen: crate::tours::PlaySeen,
    /// What the status line offers beside its message (a button), with the message's time: it
    /// goes with the message ([`Workspace::status_offer`]).
    pub offer: Option<(crate::mapedit::Offer, f64)>,
    /// What was copied on a map, pasted on any: by the commands `map.copy` / `map.cut` and by
    /// the map view's Ctrl+C / Ctrl+X (one clipboard).
    pub clip: Option<crate::mapedit::Clip>,
    /// What a command selected on a map (its name), waiting for that map's view to show it
    /// selected (the view takes it; [`Workspace::sel`] is already the first of it).
    pub picked: Option<(String, Vec<Selection>)>,
    /// The clips being made for the models (`clipedit.rs`).
    pub made: crate::clipedit::Made,
    /// What clips are carried over from besides the project's models, by key (`carryfrom.rs`).
    pub(crate) sources: BTreeMap<String, Box<crate::carryfrom::Source>>,
    /// The models looked over (`modelcheck.rs`), each until its files or definitions change.
    pub(crate) checked: crate::modelcheck::Kept,
}

/// Whether the editor loads every 3D model at once when a project opens, as before 0.42
/// (`RUSTPG_MODELS=all`, kept for a release: measuring, a way back); else a model is loaded when it
/// is first shown.
pub fn models_all_at_once() -> bool {
    std::env::var("RUSTPG_MODELS").is_ok_and(|v| v == "all")
}

/// The project's pictures and 3D models as the editor loads them: every picture; the models when
/// first shown ([`Assets::load_on_demand`], what `first` names side by side at once), or all at
/// once ([`models_all_at_once`]).
fn load_assets(project: &Project, first: &[rustpg_engine::render::model::Need]) -> Assets {
    if models_all_at_once() {
        Assets::load(project)
    } else {
        Assets::load_on_demand(project, first)
    }
}

/// Empty assets: no textures.
fn no_assets() -> Assets {
    Assets { tile_size: rustpg_engine::project::TILE_SIZE as f32, sheets: Default::default(), materials: Default::default(), material_frames: Default::default(), material_colors: Default::default(), ground_pictures: Default::default(), ground_files: Default::default(), generation: 0, errors: Vec::new(), models: Default::default(), lit_sheets: Default::default(), sheet_detail: Default::default(), icons: Default::default(), stand_ins: Default::default(), hung: Default::default() }
}

/// `msg` (what was done), and after it what could not be saved.
pub(crate) fn and_saved(msg: String, saved: Result<(), String>) -> String {
    match saved {
        Ok(()) => msg,
        Err(e) => format!("{msg}. {e}"),
    }
}

impl Workspace {
    /// No project open.
    pub fn empty() -> Workspace {
        let project = Project { root: PathBuf::new(), config: ProjectConfig::new(""), db: Default::default() };
        Workspace::with_project(project, false, Gpu::No)
    }

    pub(crate) fn with_project(project: Project, project_open: bool, gpu: Gpu) -> Workspace {
        if gpu == Gpu::Yes {
            // (The game in the Play tab takes the models and pictures loaded here, unless their
            // files or definitions changed since: it starts without reading them again.)
            rustpg_engine::render::shared::enable();
        }
        let assets = if gpu == Gpu::Yes && project_open { load_assets(&project, &[]) } else { no_assets() };
        let maps = if project_open { project.list_maps() } else { Vec::new() };
        let defs_saved = Box::new((project.db.clone(), project.config.clone()));
        let meta = if project_open { crate::meta::Meta::load(&project.root) } else { Default::default() };
        Workspace { project, project_open, project_file: None, maps, doc: None, parked: BTreeMap::new(), struct_docs: BTreeMap::new(), assets, gpu, defs_dirty: false, defs_saved, db_hist: DbHistory::default(), meta, notices: Vec::new(), defs_warnings: Vec::new(), status: (String::new(), 0.0), sel: Selection::None, cam: Cam { center: gfx::math::Vec2::ZERO, zoom: 1.0 }, view: ViewOpts::default(), db: ScriptBuffer::default(), looking_at: String::new(), asking: None, refs: Default::default(), map_refs: Default::default(), problems: crate::problems::Problems::new(), search: Default::default(), usages: Default::default(), art: Default::default(), art_settings: { let s = files::load_settings(); crate::art::ArtSettings { model: s.meshy_model, budget: s.meshy_budget, ask: s.meshy_ask } }, lib: Default::default(), timeline: Default::default(), buildings: None, mcp: Default::default(), watch: Default::default(), search_stale: true, scripts_rev: 0, stale: true, gone: Vec::new(), exporting: false, seen: Default::default(), offer: None, clip: None, picked: None, made: Default::default(), sources: BTreeMap::new(), checked: Default::default() }
    }

    /// A workspace on the project folder `root` (`file`: the project file it is the working copy
    /// of). Projects of versions before 0.45.0 are refused (`project::refuse_older`).
    pub fn new(root: PathBuf, gpu: Gpu) -> Result<Workspace> {
        rustpg_engine::project::refuse_older(&root)?;
        // (A checkout's example_project has most of its files in the starter library; every other project is left alone.)
        rustpg_checkout::fill_opened(&root, "editor");
        let (project, warnings) = Project::load_with_warnings(&root)?;
        let mut ws = Workspace::with_project(project, true, gpu);
        ws.note_defs_warnings(warnings);
        let first = if ws.maps.contains(&ws.project.config.start_map) { Some(ws.project.config.start_map.clone()) } else { ws.maps.first().cloned() };
        if let Some(m) = first {
            ws.open_map(&m);
        }
        if !ws.assets.errors.is_empty() {
            ws.set_status(format!("{}, see terminal", crate::words::count_of(ws.assets.errors.len(), "asset error")));
        }
        Ok(ws)
    }

    /// A workspace on the project file or folder at `path`. A folder is converted into a project
    /// file beside it first (the folder is left as it was), unless folders are allowed
    /// (`RUSTPG_FOLDER_PROJECTS`) or it is the repository's example.
    pub fn open_path(path: PathBuf, gpu: Gpu) -> Result<Workspace> {
        use crate::project_file::folders_allowed;
        if path.is_dir() {
            if !path.join("project.ron").is_file() {
                bail!("{} is not an R(ust)PG project (no project.ron)", path.display());
            }
            if folders_allowed() || crate::repo_mode::is_example(&path) {
                let ws = Workspace::new(path.clone(), gpu)?;
                files::remember_recent(&path);
                return Ok(ws);
            }
            // A folder becomes a project file only once it loads: what can't be read is said
            // about the folder's own files (which the creator can mend), and nothing is left
            // beside it.
            let (file, made) = match crate::project_file::converted_name(&path) {
                f if crate::project_file::is_project_file(&f) => (f, false),
                _ => {
                    rustpg_engine::project::refuse_older(&path)?;
                    Project::load_with_warnings(&path)?;
                    ProjectFile::convert_folder(&path)?
                }
            };
            let mut ws = match Workspace::open_path(file.clone(), gpu) {
                Ok(ws) => ws,
                Err(e) => {
                    if made {
                        ProjectFile::discard_conversion(&file);
                        files::forget_recent(&file);
                        return Err(e);
                    }
                    // (A project file an older editor made from the folder while it couldn't be
                    // read: the folder may be mended since. The file may hold work: it is left.)
                    if Project::load_with_warnings(&path).is_ok() {
                        bail!("{} was made from this folder before and can't be opened ({e:#}). The folder itself reads fine: move that file away and open the folder again to make it anew.", file.display());
                    }
                    return Err(e);
                }
            };
            files::forget_recent(&path);
            // (Its save games come along, as a copy.)
            let to = ws.project.saves_dir();
            let saves = made.then(|| crate::playsaves::take_over(&path.join(rustpg_engine::pack::SAVES), &to)).and_then(|taken| match taken {
                Ok(t) => t.said("The folder", &to),
                Err(e) => Some(format!("The folder's saved games could not be copied to {}: {e:#}", files::said_path(&to))),
            });
            if let Some(pf) = ws.project_file.as_mut().filter(|_| saves.is_some()) {
                pf.on_open = saves.clone();
            }
            ws.set_status(if made {
                format!("Converted the project folder {} into the project file {} (the folder is left as it was){}", path.display(), file.display(), saves.map_or(String::new(), |s| format!(". {s}")))
            } else {
                format!("{} was converted before: opened its project file {}", path.display(), file.display())
            });
            return Ok(ws);
        }
        let mut pf = ProjectFile::open(&path)?;
        let mut ws = Workspace::new(pf.work.clone(), gpu)?;
        files::remember_recent(&pf.path);
        if let Some(n) = pf.note.take() {
            ws.set_status(n.clone());
            pf.on_open = Some(n);
        }
        ws.project_file = Some(pf);
        Ok(ws)
    }

    /// Where the project is for the person: its project file, else its folder.
    pub fn project_location(&self) -> PathBuf {
        self.project_file.as_ref().map_or_else(|| self.project.root.clone(), |pf| pf.path.clone())
    }

    /// The folder holding the project file (or the project folder).
    pub fn project_parent(&self) -> Option<PathBuf> {
        let loc = crate::project_file::canonical(&self.project_location());
        loc.parent().map(Path::to_path_buf)
    }

    /// Writes the project file now if its working copy changed: before the project is closed or
    /// the program quits.
    pub fn finish_project_file(&mut self) {
        let Some(pf) = &mut self.project_file else { return };
        let res = pf.sync_now();
        let note = pf.note.take();
        if note.is_some() {
            // The work went to a separate copy: list it with the recent projects.
            files::remember_recent(&pf.path);
        }
        if let Err(e) = res {
            self.set_status(format!("Writing the project file failed: {e:#}"));
        } else if let Some(n) = note {
            self.set_status(n);
        }
    }

    /// Now and then: writes the project file (on a thread) when the working copy changed.
    pub fn project_file_tick(&mut self) {
        let Some(pf) = &mut self.project_file else { return };
        let was_error = pf.error.is_some();
        pf.tick(crate::now());
        if let Some(n) = pf.note.take() {
            files::remember_recent(&pf.path);
            self.set_status(n);
        } else if let Some(e) = pf.error.clone().filter(|_| !was_error) {
            self.set_status(e);
        }
    }

    /// Back to no project (the project file is written first).
    pub fn close_project(&mut self) {
        self.finish_project_file();
        // (The agent server is the editor's, not the project's: it goes on listening.)
        let mcp = std::mem::take(&mut self.mcp);
        *self = Workspace::empty();
        self.mcp = mcp;
    }

    /// `RUSTPG_PERF`'s memory lines at `at`: `[perf] mem at=AT …` and `[perf] held at=AT …`, what
    /// the editor's pictures and models hold ([`Assets::held`]) and every texture alive on the card
    /// (`textures=N textures_gpu_mb=N`, the Play tab's game's too). Nothing when the report is off.
    pub fn perf_memory(&self, at: &str) {
        if !rustpg_engine::perf::on() {
            return;
        }
        rustpg_engine::perf::memory(at);
        let (n, bytes) = gfx::texture::textures_held();
        rustpg_engine::perf::say(&format!("held at={at} {} textures={n} textures_gpu_mb={:.1}", self.assets.held(), rustpg_engine::perf::mb(bytes)));
    }

    /// Pixels of a tile.
    pub fn ts(&self) -> f32 {
        self.assets.tile_size
    }

    pub fn set_status(&mut self, s: impl Into<String>) {
        // (Never the editor's hidden working copy: the file the creator knows and can mend.)
        let s = crate::project_file::creator_words(&s.into());
        println!("[editor] {s}");
        self.status = (s, crate::now());
    }

    /// Notes what loading `file` left out (its objects or entries that can't be read), after
    /// backing the file up: saving it again would drop them for good.
    pub fn note_load_warnings(&mut self, file: &Path, warnings: &[String]) {
        if warnings.is_empty() {
            return;
        }
        let rel = file.strip_prefix(&self.project.root).unwrap_or(file).display().to_string();
        // (Definition warnings already start with their file.)
        let details: Vec<&str> = warnings.iter().map(|w| w.strip_prefix(rel.as_str()).map_or(w.as_str(), str::trim_start)).collect();
        for d in &details {
            rustpg_engine::say!(Editor, "{rel}: {d}");
        }
        let backup = files::back_up_once(file).map(|b| format!(" (backup: {})", b.file_name().unwrap_or_default().to_string_lossy())).unwrap_or_default();
        let n = warnings.len();
        self.notices.push(format!("{rel}: {n} entr{} can't be read and will be lost when the file is saved again{backup}. {}", if n == 1 { "y" } else { "ies" }, details.join(" ")));
    }

    /// [`Self::note_load_warnings`] for the definitions: each warning starts with its file
    /// (`defs/items.ron entry 7 …`).
    pub fn note_defs_warnings(&mut self, warnings: Vec<String>) {
        self.defs_warnings = warnings.clone();
        let mut by_file: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in warnings {
            let file = w.split_whitespace().next().unwrap_or("defs").to_string();
            by_file.entry(file).or_default().push(w);
        }
        for (file, ws) in by_file {
            let path = self.project.root.join(&file);
            self.note_load_warnings(&path, &ws);
        }
    }

    // ------------------------------------------------------------ maps

    /// Makes `name` the map being worked on. The map that was is kept open with its history.
    pub fn open_map(&mut self, name: &str) {
        if self.doc.as_ref().is_some_and(|d| d.map.name == name) {
            return;
        }
        if let Some(d) = self.doc.take() {
            self.parked.insert(d.map.name.clone(), d);
        }
        if let Some(d) = self.parked.remove(name) {
            self.doc = Some(d);
            return;
        }
        let mut warnings = Vec::new();
        match rustpg_engine::map::io::load_with(&self.project.map_path(name), &mut |w| warnings.push(w)) {
            Ok(map) => {
                self.note_load_warnings(&self.project.map_path(name), &warnings);
                self.load_doc(map);
                self.set_status(format!("Opened {name}"));
            }
            Err(e) => self.set_status(format!("Failed to open {name}: {e:#}")),
        }
    }

    /// Reads an open map again from its file: what the editor had of it, with its undo steps,
    /// is dropped (its file was changed by another program). Returns false when the map
    /// isn't open or its file can't be read (then it stays as it is).
    pub fn reload_map(&mut self, name: &str) -> bool {
        let front = self.doc.as_ref().is_some_and(|d| d.map.name == name);
        if !front && !self.parked.contains_key(name) {
            return false;
        }
        let mut warnings = Vec::new();
        let map = match rustpg_engine::map::io::load_with(&self.project.map_path(name), &mut |w| warnings.push(w)) {
            Ok(map) => map,
            Err(e) => {
                self.set_status(format!("{name} changed on disk but can't be read: {e:#}"));
                return false;
            }
        };
        self.note_load_warnings(&self.project.map_path(name), &warnings);
        let doc = MapDoc::new(map, &self.assets);
        if front {
            self.doc = Some(doc);
        } else {
            self.parked.insert(name.to_string(), doc);
        }
        self.stale = true;
        true
    }

    /// Makes `map` the map being worked on (a new or loaded one).
    pub fn load_doc(&mut self, map: Map) {
        if let Some(d) = self.doc.take() {
            self.parked.insert(d.map.name.clone(), d);
        }
        self.doc = Some(MapDoc::new(map, &self.assets));
        self.stale = true;
    }

    /// Closes an open map without saving it. False when it isn't open.
    pub fn close_map(&mut self, name: &str) -> bool {
        if self.doc.as_ref().is_some_and(|d| d.map.name == name) {
            self.doc = None;
            if let Some(next) = self.parked.keys().next().cloned() {
                self.doc = self.parked.remove(&next);
            }
            return true;
        }
        self.parked.remove(name).is_some()
    }

    /// Every open map: the one being worked on first.
    pub fn open_maps(&self) -> Vec<&MapDoc> {
        self.doc.iter().chain(self.parked.values()).collect()
    }

    pub(crate) fn save_doc(project: &Project, doc: &mut MapDoc) -> Result<String> {
        doc.end_stroke();
        project.save_map(&doc.map)?;
        doc.mark_saved();
        Ok(doc.map.name.clone())
    }

    /// Writes the map being worked on. What went wrong is the status message too.
    pub fn save_map(&mut self) -> Result<(), String> {
        // (A structure's map has no file: it is saved with the definitions it is part of.)
        let Some(doc) = self.doc.as_mut().filter(|d| !crate::structdoc::is_scratch(&d.map.name)) else { return Ok(()) };
        match Workspace::save_doc(&self.project, doc) {
            Ok(name) => {
                self.watch_note(&self.project.map_path(&name));
                if !self.maps.contains(&name) {
                    self.maps.push(name.clone());
                    self.maps.sort();
                }
                self.stale = true;
                self.set_status(format!("Saved map {name}"));
                Ok(())
            }
            Err(e) => {
                let e = format!("Save failed: {e:#}");
                self.set_status(e.clone());
                Err(e)
            }
        }
    }

    /// Writes the definitions and the project settings (the files whose content changed). What went wrong is the status
    /// message too, and stays unsaved: a caller with a message of its own afterwards passes it on (`?`, [`and_saved`]).
    pub fn save_defs(&mut self) -> Result<(), String> {
        let (defs, config) = (self.project.save_defs(), self.project.save_config());
        let failed: Vec<String> = [defs.err(), config.err()].into_iter().flatten().map(|e| format!("{e:#}")).collect();
        match failed.is_empty() {
            true => {
                self.defs_dirty = false;
                *self.defs_saved = (self.project.db.clone(), self.project.config.clone());
                // The files written are the editor's own: a change made before the watcher looks
                // again (an undo in the same frame) must not make them look changed by another program.
                self.watch_note_defs();
                // (What loading left out is gone now.)
                self.defs_warnings.clear();
                self.stale = true;
                self.set_status("Saved definitions");
                Ok(())
            }
            false => {
                // (What could be written is the editor's own too.)
                self.watch_note_defs();
                let e = format!("Saving definitions failed: {}", failed.join("; "));
                self.set_status(e.clone());
                Err(e)
            }
        }
    }

    /// Is anything unsaved?
    pub fn is_dirty(&self) -> bool {
        self.defs_dirty || self.open_maps().iter().any(|d| d.is_dirty() && !crate::structdoc::is_scratch(&d.map.name))
    }

    /// Writes everything that changed: every open map, the definitions, then (soon, on a thread)
    /// the project file. What could not be saved is the status message too.
    pub fn save_all(&mut self) -> Result<(), String> {
        // (The export copies the maps, pictures and scripts as it goes: nothing is written under it.)
        if self.exporting {
            if self.is_dirty() {
                let e = "Not saved yet: the game is being exported from the project's files. Save once it is done.";
                self.set_status(e);
                return Err(e.into());
            }
            return Ok(());
        }
        self.sync_structures();
        let mut failed = Vec::new();
        if self.doc.as_ref().is_some_and(|d| d.is_dirty()) {
            failed.extend(self.save_map().err());
        }
        let mut written = Vec::new();
        for doc in self.parked.values_mut().filter(|d| d.is_dirty() && !crate::structdoc::is_scratch(&d.map.name)) {
            match Workspace::save_doc(&self.project, doc) {
                Ok(name) => written.push(self.project.map_path(&name)),
                Err(e) => failed.push(format!("Save failed: {}: {e:#}", doc.map.name)),
            }
        }
        for path in written {
            self.watch_note(&path);
        }
        if self.defs_dirty {
            failed.extend(self.save_defs().err());
        }
        if let Some(pf) = &mut self.project_file {
            pf.check_soon();
        }
        if failed.is_empty() {
            return Ok(());
        }
        // (Said last: a map's failure isn't covered by "Saved definitions".)
        let e = failed.join("; ");
        self.set_status(e.clone());
        Err(e)
    }

    /// Loads textures and models again (art or asset definitions changed). The models loaded now
    /// are loaded again at once (taken as they are where their definitions and files are the
    /// same: `render::shared`), the others when they are shown.
    pub fn reload_assets(&mut self) {
        self.stale = true;
        if self.gpu == Gpu::No {
            return;
        }
        let shown = self.assets.models.loaded_needs();
        // (Made while the old set is still held: what didn't change is taken from it.)
        let assets = load_assets(&self.project, &shown);
        self.assets = assets;
        rustpg_engine::sys::give_back_memory();
        self.buildings = None;
        if let Some(doc) = &mut self.doc {
            doc.rebuild_overview(&self.assets);
        }
        for doc in self.parked.values_mut() {
            doc.rebuild_overview(&self.assets);
        }
        let n = self.assets.errors.len();
        self.set_status(if n == 0 { "Assets reloaded".to_string() } else { format!("Assets reloaded with {}", crate::words::count_of(n, "error")) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::refactor::RefKind;

    /// What can't be saved is said by whoever saved it, and stays unsaved: a list of definitions, a map (whose failure
    /// the definitions' *Saved* must not cover), a change that saves by itself; the project's old files are whole.
    #[test]
    fn a_failed_save_is_said() {
        let dir = std::env::temp_dir().join(format!("rustpg-failed-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let sword = ws.make_def(RefKind::Item, "Sword", None).unwrap();
        ws.defs_dirty = true;
        // (A folder stands where the file beside items.ron goes, as a full disk would refuse it.)
        let blocked = dir.join("defs/.items.ron.writing");
        std::fs::create_dir(&blocked).unwrap();
        let e = ws.run("file.save_all", &[]).unwrap_err();
        assert!(e.starts_with("Saving definitions failed") && e.contains("items.ron"), "{e}");
        assert!(ws.status.0.ends_with(&e), "the status line says it too: {}", ws.status.0);
        assert!(ws.is_dirty(), "still unsaved");
        assert!(rustpg_engine::project::Project::load(&dir).unwrap().db.items.is_empty(), "the old file is whole");
        // A rename writes the definitions at once: its message says that they weren't.
        let said = ws.try_rename_id(RefKind::Item, &sword, "blade").unwrap();
        assert!(said.contains("Saving definitions failed"), "{said}");
        std::fs::remove_dir(&blocked).unwrap();
        // A map that can't be written, with definitions that can.
        ws.open_map("start");
        ws.doc.as_mut().unwrap().mark_changed();
        let blocked = dir.join("maps/.start.map.writing");
        std::fs::create_dir(&blocked).unwrap();
        let e = ws.save_all().unwrap_err();
        assert!(e.starts_with("Save failed") && e.contains("start.map") && ws.status.0 == e, "{e} / {}", ws.status.0);
        assert!(!ws.defs_dirty && ws.is_dirty(), "the definitions are saved, the map isn't");
        std::fs::remove_dir(&blocked).unwrap();
        ws.save_all().unwrap();
        assert!(!ws.is_dirty());
        assert!(rustpg_engine::project::Project::load(&dir).unwrap().db.item("blade").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}
