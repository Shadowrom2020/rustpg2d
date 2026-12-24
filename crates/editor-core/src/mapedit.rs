//! Changing the map being worked on: what the map view's tools, its Inspector, the commands and
//! scripts do. Each function here ends as one step of the map's history (found and named by
//! [`Workspace::history_frame`]).

use gfx::math::{vec2, Vec2};
use rustpg_engine::decor::{Decor, DecorLayer};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::{Zone, ZoneKind};
use rustpg_engine::refactor::RefKind;
use serde_json::Value;

use crate::doc::Objects;
use crate::workspace::{Selection, Workspace};

/// The kind of definition a placed thing of `kind` is one of.
pub fn kind_ref(kind: EntityKind) -> RefKind {
    match kind {
        EntityKind::Prop => RefKind::Prop,
        EntityKind::Character => RefKind::Character,
        EntityKind::Item => RefKind::Item,
    }
}

/// The kind of placed thing a definition kind gives (`None`: it isn't placed as an object).
pub fn entity_kind(kind: RefKind) -> Option<EntityKind> {
    match kind {
        RefKind::Prop => Some(EntityKind::Prop),
        RefKind::Character => Some(EntityKind::Character),
        RefKind::Item => Some(EntityKind::Item),
        _ => None,
    }
}

/// A deed the status line offers beside its message, while that message is the latest.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    /// Scenery just put down on map `.0`: *Make interactive* gives it a name, a text, events.
    Interactive(String, Decor),
}

/// A map's objects and scenery at one moment: what [`Workspace::commit_map`] compares with.
pub struct MapSnap {
    objects: Objects,
    decor: Vec<Decor>,
}

impl MapSnap {
    /// The scenery as it was.
    pub fn decor(&self) -> &[Decor] {
        &self.decor
    }
}

/// How something put down or dragged on the map snaps (0.42: props placed freely).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    /// As the thing itself wants: a prop that keeps to the grid
    /// ([`rustpg_engine::defs::PropDef::keeps_grid`]), a character or an item on the tile grid,
    /// scenery on its prop's own grid when it has one; every other prop where the pointer is.
    #[default]
    Own,
    /// Where the pointer is, to the pixel (Shift in the map view).
    Free,
    /// On the tile grid (Ctrl): as a character stands, a wide prop on a tile edge.
    Tiles,
    /// On a grid of half tiles (Ctrl+Shift).
    Half,
}

impl Snap {
    /// The snapping the map view's keys ask for: Shift free, Ctrl tiles, Ctrl+Shift half tiles.
    pub fn of_keys(shift: bool, ctrl: bool) -> Snap {
        match (ctrl, shift) {
            (true, true) => Snap::Half,
            (true, false) => Snap::Tiles,
            (false, true) => Snap::Free,
            (false, false) => Snap::Own,
        }
    }

    /// Its word in a status line.
    pub fn word(self) -> &'static str {
        match self {
            Snap::Own => "own",
            Snap::Free => "free",
            Snap::Tiles => "tiles",
            Snap::Half => "half",
        }
    }
}

/// `true`: free (Shift held), else as the thing wants.
impl From<bool> for Snap {
    fn from(free: bool) -> Snap {
        if free {
            Snap::Free
        } else {
            Snap::Own
        }
    }
}

/// Feet at `p` on a grid of half tiles (`ts / 2`): the feet stand [`rustpg_engine::grid::FEET_INSET`]
/// above a grid line, as on whole tiles.
pub fn half_tile_feet(p: Vec2, ts: f32) -> Vec2 {
    let (h, inset) = (ts / 2.0, rustpg_engine::grid::FEET_INSET);
    vec2((p.x / h).round() * h, ((p.y + inset) / h).round() * h - inset)
}

/// A point of a placed character's day on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A waypoint of its patrol route, by its place in the route.
    Waypoint(usize),
    /// A stop of its daily schedule, by its place in the list.
    Stop(usize),
}

/// Things copied from a map ([`Workspace::copy_objects`]): pasted on any map of the project.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    entities: Vec<EntityInstance>,
    zones: Vec<Zone>,
    /// Scenery with its prop (each map numbers its props itself).
    decor: Vec<(String, Decor)>,
    /// A region of tiles copied with its ground, scenery, blocked tiles and the things standing
    /// in it (zones aren't copied), as a structure is captured.
    region: Option<rustpg_engine::defs::StructureDef>,
    /// The tile the north-west one of them stood on.
    origin: (i32, i32),
    /// The map they were copied from.
    pub from: String,
}

impl Clip {
    /// How many things it holds (a region: the things standing in it, at least one).
    pub fn len(&self) -> usize {
        let region = self.region.as_ref().map_or(0, |r| (r.entities.len() + r.decor.len()).max(1));
        self.entities.len() + self.zones.len() + self.decor.len() + region
    }

    /// The size in tiles of a region copied with its ground.
    pub fn region_size(&self) -> Option<(u32, u32)> {
        self.region.as_ref().map(|r| (r.w, r.h))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// How the brush of the Terrain tool paints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// The radius in world pixels (a line's half width).
    pub size: f32,
    pub square: bool,
    /// Squares, rectangles and line ends on whole tiles (else on the ground's cells).
    pub snap: bool,
}

impl Brush {
    fn grid(&self) -> f32 {
        if self.snap {
            rustpg_engine::project::TILE_SIZE as f32
        } else {
            rustpg_engine::ground::CELL as f32
        }
    }

    /// A rectangle's corner: the nearest grid corner.
    pub fn corner(&self, p: Vec2) -> Vec2 {
        (p / self.grid()).round() * self.grid()
    }

    /// A line's end: the middle of the grid square under it when snapping.
    pub fn line_end(&self, p: Vec2) -> Vec2 {
        if self.snap {
            ((p / self.grid()).floor() + 0.5) * self.grid()
        } else {
            p
        }
    }

    /// A circle's or an ellipse's middle: on the nearest grid corner or middle of a grid square
    /// (snapping to tiles: a round thing centred on a tile or between four).
    pub fn middle(&self, p: Vec2) -> Vec2 {
        let half = self.grid() / 2.0;
        (p / half).round() * half
    }

    /// A circle's radius or an ellipse's half axis: in half grid squares (at least one).
    pub fn radius(&self, r: f32) -> f32 {
        let half = self.grid() / 2.0;
        ((r.abs() / half).round() * half).max(half)
    }

    /// The circle (`circle`: the half axes are equal, the distance to `edge`) or the ellipse (as
    /// far across and down as `edge` lies) dragged from `middle` to `edge`, snapped: (middle, half
    /// axes).
    pub fn ellipse(&self, middle: Vec2, edge: Vec2, circle: bool) -> (Vec2, Vec2) {
        let m = self.middle(middle);
        let d = edge - m;
        if circle {
            let r = self.radius(d.length());
            (m, vec2(r, r))
        } else {
            (m, vec2(self.radius(d.x), self.radius(d.y)))
        }
    }

    /// The square brush at `p`: a block of grid squares about the brush's size around the one
    /// under the pointer, as (top-left, bottom-right).
    pub fn square_at(&self, p: Vec2) -> (Vec2, Vec2) {
        let g = self.grid();
        let n = ((self.size * 2.0 / g).round() as i32).max(1);
        let start = (p / g).floor() - vec2(((n - 1) / 2) as f32, ((n - 1) / 2) as f32);
        (start * g, (start + vec2(n as f32, n as f32)) * g)
    }
}

/// What the zone kinds are called when a new one gets its name (`spawn_12`).
fn zone_prefix(kind: &ZoneKind) -> &'static str {
    match kind {
        ZoneKind::Spawn => "spawn",
        ZoneKind::Portal { .. } => "portal",
        ZoneKind::Trigger => "zone",
        ZoneKind::Spawner { .. } => "spawner",
        ZoneKind::Transition { .. } => "transition",
        ZoneKind::FishingSpot { .. } => "fishing",
        ZoneKind::Ambience { .. } => "ambience",
        ZoneKind::Encounter { .. } => "encounter",
        ZoneKind::Drop { .. } => "drop",
        ZoneKind::Trap { .. } => "trap",
        ZoneKind::WorldExit { .. } => "world_exit",
    }
}

/// The history's name for adding a zone of a kind ("Add a trigger zone", "Add an ambience zone").
fn zone_step_name(kind: &ZoneKind) -> String {
    let what = match kind {
        ZoneKind::FishingSpot { .. } => "fishing spot".to_string(),
        _ => format!("{} zone", kind.label().to_lowercase()),
    };
    let article = if what.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("Add {article} {what}")
}

impl Workspace {
    /// A definition's name for people (its id when it has none).
    pub fn def_label(&self, kind: EntityKind, def: &str) -> String {
        let db = &self.project.db;
        let name = match kind {
            EntityKind::Prop => db.prop(def).map(|d| d.name.clone()),
            EntityKind::Character => db.character(def).map(|d| d.name.clone()),
            EntityKind::Item => db.item(def).map(|d| d.name.clone()),
        };
        name.filter(|n| !n.is_empty()).unwrap_or_else(|| def.to_string())
    }

    /// What a placed thing is called in messages: its name, else its definition's.
    pub fn describe_object(&self, sel: Selection) -> String {
        let Some(doc) = &self.doc else { return String::new() };
        match sel {
            Selection::Entity(uid) => doc.map.entity(uid).map_or_else(String::new, |e| if e.name.is_empty() { self.def_label(e.kind, &e.def) } else { e.name.clone() }),
            Selection::Zone(uid) => doc.map.zones.iter().find(|z| z.uid == uid).map_or_else(String::new, |z| z.name.clone()),
            Selection::Scenery(d) => doc.map.decor_defs.get(d.def as usize).map_or_else(String::new, |id| self.def_label(EntityKind::Prop, id)),
            Selection::Region(_) | Selection::None => String::new(),
        }
    }

    // ------------------------------------------------------------ whole maps

    /// A new map of `width` x `height` tiles, its ground filled with `fill` when one is named:
    /// written as its file and made the map being worked on (the others stay open). Says
    /// what was made.
    pub fn create_map(&mut self, name: &str, width: u32, height: u32, fill: Option<&str>) -> Result<String, String> {
        use rustpg_engine::map::MAX_MAP_SIZE;
        let name = name.trim();
        if !self.project_open {
            return Err("no project is open".into());
        }
        if !crate::rename::valid_name(name) {
            return Err("map names use letters, digits, '_' and '-'".into());
        }
        if self.maps.iter().any(|m| m == name) {
            return Err(format!("a map named \"{name}\" exists"));
        }
        if width == 0 || height == 0 || width > MAX_MAP_SIZE || height > MAX_MAP_SIZE {
            return Err(format!("the size must be 1..{MAX_MAP_SIZE} tiles each way"));
        }
        let mut map = rustpg_engine::map::Map::new(name, width, height);
        let fill = fill.filter(|f| !f.is_empty());
        if let Some(f) = fill {
            if self.project.db.material(f).is_none() {
                return Err(format!("\"{f}\" is not a ground material"));
            }
            if let Some(v) = map.material_value(f) {
                map.ground.fill(v);
            }
        }
        self.load_doc(map);
        let saved = self.save_map();
        if !self.maps.iter().any(|m| m == name) {
            // (Its file couldn't be written: the status says why.)
            self.close_map(name);
            return Err(saved.err().unwrap_or_else(|| self.status.0.clone()));
        }
        self.search_stale = true;
        Ok(format!("Made the map {name} ({width} x {height} tiles{})", fill.map_or(String::new(), |f| format!(", its ground {f}"))))
    }

    /// Every place that uses map `name` but the map itself: other maps' transitions, portals,
    /// edges and triggers, definitions, scripts, the settings (the start map, the title screen).
    pub fn map_usages(&self, name: &str) -> Vec<crate::search::Entry> {
        use crate::search::Target;
        let own = |t: &Target| matches!(t, Target::Map(m) | Target::MapTriggers(m) | Target::Entity(m, _) | Target::Zone(m, _) if m == name);
        self.find_usages(RefKind::Map, name).into_iter().filter(|e| !own(&e.target)).collect()
    }

    /// Deletes map `name`: its file goes, as one step of the history (Undo writes it back), and
    /// a copy is kept under `editor/backup/<time>/maps/` (it outlasts the history). Refused for
    /// the start map, and while something else leads to it or names it unless `force` (what did
    /// then leads nowhere: the check lists each place). Says what was done.
    pub fn delete_map(&mut self, name: &str, force: bool) -> Result<String, String> {
        if !self.project_open {
            return Err("no project is open".into());
        }
        if !self.maps.iter().any(|m| m == name) {
            return Err(format!("\"{name}\" is not a map"));
        }
        if self.project.config.start_map == name {
            return Err(format!("{name} is the start map: the game begins there. Make another map the start map first (the Game page, It starts on)"));
        }
        let uses = self.map_usages(name);
        if !uses.is_empty() && !force {
            let places: Vec<String> = uses.iter().take(6).map(|e| format!("{} ({})", e.label, e.detail)).collect();
            let more = if uses.len() > 6 { format!(" and {} more", uses.len() - 6) } else { String::new() };
            return Err(format!("{name} is used in {}: {}{more}. Its Delete… in the Project browser lists where and deletes it anyway (for scripts and agents: the word force)", crate::words::counted(uses.len(), "place", "places"), places.join(", ")));
        }
        // (An open map's unsaved changes are written first: Undo brings back the latest of it.)
        let path = self.project.map_path(name);
        let project = &self.project;
        if let Some(doc) = self.doc.iter_mut().chain(self.parked.values_mut()).find(|d| d.map.name == name && d.is_dirty()) {
            Workspace::save_doc(project, doc).map_err(|e| format!("{name} can't be written before it goes: {e:#}"))?;
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{} can't be read: {e}", path.display()))?;
        let (y, mo, d, h, mi, s) = rustpg_content::starter_update::utc_now();
        let stamp = format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}");
        let kept = self.project.root.join("editor").join("backup").join(&stamp).join("maps").join(format!("{name}.map"));
        std::fs::create_dir_all(kept.parent().expect("a folder")).and_then(|_| crate::files::write_file(&kept, &bytes)).map_err(|e| format!("a copy of {name} can't be kept in {}: {e}", kept.display()))?;
        std::fs::remove_file(&path).map_err(|e| format!("{} can't be deleted: {e}", path.display()))?;
        rustpg_engine::render::shared::forget(&path);
        self.close_map(name);
        self.maps.retain(|m| m != name);
        // (Its tabs close in the window.)
        self.gone.push((RefKind::Map, name.to_string(), None));
        self.begin(&format!("Delete the map {name}"));
        self.db_hist.record(crate::history::Extra::Written(Box::new(crate::history::Written { files: vec![(path, Some(bytes))], docs: Vec::new() })));
        self.watch_resnapshot();
        self.refresh_refs();
        self.search_stale = true;
        self.stale = true;
        self.problems.stale = true;
        let led = if uses.is_empty() { String::new() } else { format!("; what named it ({}) leads nowhere now: the project check lists each place", crate::words::counted(uses.len(), "place", "places")) };
        Ok(format!("Deleted the map {name} (Undo brings it back; a copy is in editor/backup/{stamp}/maps){led}"))
    }

    /// The map being worked on made `width` x `height` tiles, as one step: what is at its top
    /// left stays, ground and scenery beyond the new edges go (characters, objects and zones
    /// out there are kept: the check names them).
    pub fn resize_map(&mut self, width: u32, height: u32) -> Result<String, String> {
        use rustpg_engine::map::MAX_MAP_SIZE;
        if width == 0 || height == 0 || width > MAX_MAP_SIZE || height > MAX_MAP_SIZE {
            return Err(format!("the size must be 1..{MAX_MAP_SIZE} tiles each way"));
        }
        // A structure's own map: the structure gets the size (its map is made again from it).
        if let Some(id) = self.doc.as_ref().and_then(|d| crate::structdoc::structure_of(&d.map.name)).map(str::to_string) {
            let old = self.project.db.structure(&id).map(|s| (s.w, s.h)).ok_or_else(|| format!("there is no structure \"{id}\""))?;
            if (width, height) != (width.clamp(1, 64), height.clamp(1, 64)) {
                return Err("a structure is 1..64 tiles each way".into());
            }
            if old == (width, height) {
                return Ok(format!("The structure {id} is {width} x {height} tiles already"));
            }
            self.resize_structure(&id, width, height)?;
            return Ok(format!("The structure {id}: {} x {} tiles became {width} x {height} (its top left kept)", old.0, old.1));
        }
        let assets = &self.assets;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if crate::structdoc::is_scratch(&doc.map.name) {
            return Err("this map is the editor's own and keeps its size".into());
        }
        let (name, old) = (doc.map.name.clone(), (doc.map.width, doc.map.height));
        if old == (width, height) {
            return Ok(format!("{name} is {width} x {height} tiles already"));
        }
        let before = doc.map.clone();
        doc.map.resize(width, height);
        doc.record_map(before, assets);
        self.begin_unnamed(&format!("Resize the map {name}"));
        self.stale = true;
        Ok(format!("{name}: {} x {} tiles became {width} x {height} (its top left kept)", old.0, old.1))
    }

    // ------------------------------------------------------------ steps

    /// The map's objects and scenery now: change them, then [`Self::commit_map`].
    pub fn snap_map(&self) -> Option<Box<MapSnap>> {
        self.doc.as_ref().map(|d| Box::new(MapSnap { objects: Objects::of(&d.map), decor: d.map.decor.clone() }))
    }

    /// What changed on the map since `snap` becomes one step of its history called `label`.
    /// False when nothing changed.
    pub fn commit_map(&mut self, snap: MapSnap, label: &str) -> bool {
        self.commit_built(snap, Vec::new(), 0, label)
    }

    /// [`Self::commit_map`] with ground painted in the same step: `cells` (x, y, what was
    /// there) now hold `value`.
    pub fn commit_built(&mut self, snap: MapSnap, cells: Vec<(i32, i32, u8)>, value: u8, label: &str) -> bool {
        let Some(doc) = &mut self.doc else { return false };
        // Scenery has no numbers: what is there now and wasn't, and the other way round.
        let mut was: std::collections::HashMap<Decor, i32> = std::collections::HashMap::new();
        for d in &snap.decor {
            *was.entry(*d).or_default() += 1;
        }
        let mut added = Vec::new();
        for d in &doc.map.decor {
            match was.get_mut(d) {
                Some(n) if *n > 0 => *n -= 1,
                _ => added.push(*d),
            }
        }
        // (With where they stood: undone, they go back to their places.)
        let (at, removed): (Vec<usize>, Vec<Decor>) = snap.decor.iter().enumerate().filter(|(_, d)| was.get_mut(*d).is_some_and(|n| if *n > 0 { *n -= 1; true } else { false })).map(|(k, d)| (k, *d)).unzip();
        let objects = Objects::of(&doc.map) != snap.objects;
        if !objects && added.is_empty() && removed.is_empty() && cells.is_empty() {
            return false;
        }
        doc.record_build(cells, value, added, removed, at, objects.then_some(snap.objects), &self.assets);
        self.begin_unnamed(label);
        self.stale = true;
        true
    }

    // ------------------------------------------------------------ scenery

    /// Whether a prop does something by itself (events, states to switch between (a lamp lit
    /// and out), things in it, a lock, a use, something to gather, a trap, an object that
    /// breaks) or says it is a thing to use (`interactive`: a sign): placed, it is an object of
    /// the map. A prop that only stands there is scenery; so is one whose states only follow
    /// the clock (a window's glass by day and at night: `PropState::hours`).
    /// (`states` are the states besides the first, `default_state`.)
    pub fn prop_acts(&self, prop: &str) -> bool {
        self.project.db.prop(prop).is_some_and(|p| {
            p.interactive
                || !p.triggers.is_empty() || p.states.iter().any(|s| s.hours.is_none()) || p.container.is_some() || p.lock.is_some() || p.use_spot.is_some() || p.gather.is_some() || p.regrow.is_some() || p.plot || p.door || p.climb || p.object.is_some() || p.trap.is_some()
        })
    }

    /// Where scenery of `prop` stands when it is put down at `world`: on the prop's own grid
    /// when it has one, else where the pointer is.
    pub fn scenery_spot(&self, prop: &str, world: Vec2) -> Vec2 {
        match self.project.db.prop(prop).map_or(0, |p| p.snap) {
            0 => world.round(),
            s => crate::mapops::snap_point(world, s as f32),
        }
    }

    /// [`Self::scenery_spot`] snapped as `snap` says ([`Snap::Own`]: as that).
    pub fn scenery_spot_with(&self, prop: &str, world: Vec2, snap: Snap) -> Vec2 {
        let ts = self.ts();
        match snap {
            Snap::Own => self.scenery_spot(prop, world),
            Snap::Free => world.round(),
            Snap::Tiles => rustpg_engine::grid::snap_feet(world, self.def_tiles_wide(EntityKind::Prop, prop), ts),
            Snap::Half => half_tile_feet(world, ts),
        }
    }

    /// Where scenery of `prop` put down at `world` (the pointer) stands and how it is turned: a
    /// window that hangs on walls (`build::hangs_on_wall`) on the wall piece there, in its middle
    /// and turned to the piece's face (`Workspace::wall_mount`); anything else as
    /// [`Self::scenery_spot`] says, turned `turn`.
    pub fn scenery_place(&self, prop: &str, world: Vec2, turn: u8) -> (Vec2, u8) {
        let mount = self.project.db.prop(prop).filter(|p| crate::build::hangs_on_wall(p)).and_then(|p| self.wall_mount(p, world, turn));
        match mount {
            Some((feet, t, _)) => (feet, t),
            None => (self.scenery_spot(prop, world), turn),
        }
    }

    /// Puts `prop` down as scenery at `world` (the pointer: see [`Self::scenery_place`]), a
    /// quarter `turn`ed when it turns, in `layer` (`None`: on the ground when it is flat, else
    /// standing).
    pub fn place_scenery(&mut self, prop: &str, world: Vec2, layer: Option<DecorLayer>, flip: bool, turn: u8) -> Result<Decor, String> {
        self.place_scenery_angled(prop, world, layer, flip, turn, 0)
    }

    /// [`Self::place_scenery`] turned `angle` degrees beyond its quarter turns too (a prop that
    /// turns freely; 0.42).
    pub fn place_scenery_angled(&mut self, prop: &str, world: Vec2, layer: Option<DecorLayer>, flip: bool, turn: u8, angle: i16) -> Result<Decor, String> {
        let Some(def) = self.project.db.prop(prop) else { return Err(format!("there is no prop \"{prop}\"")) };
        let (flat, turns, free) = (def.flat, def.turns(), def.turns_freely());
        let (at, turn) = self.scenery_place(prop, world, turn);
        let label = self.def_label(EntityKind::Prop, prop);
        let ts = self.ts();
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if !doc.map.in_bounds((at.x / ts).floor() as i32, ((at.y - 0.5) / ts).floor() as i32) {
            return Err("that is outside the map".into());
        }
        let slot = doc.map.decor_slot(prop);
        let mut d = Decor { def: slot, x: at.x as i32, y: at.y as i32, flip, state: 0, layer: layer.unwrap_or(if flat { DecorLayer::Flat } else { DecorLayer::Sorted }), angle: 0 };
        if turns {
            d.set_turn(turn);
        }
        if free {
            d.angle = angle;
        }
        doc.map.decor.push(d);
        doc.record_decor(vec![d], vec![]);
        let map = doc.map.name.clone();
        self.begin_unnamed(&format!("Place {label}"));
        self.stale = true;
        self.set_status(format!("Placed {label} at {}, {} as scenery. Make interactive", (at.x / ts).floor(), ((at.y - 0.5) / ts).floor()));
        self.offer = Some((Offer::Interactive(map, d), self.status.1));
        Ok(d)
    }

    /// A row of `prop` as scenery from `a` to `b` along its grid (walls, fences). Returns how
    /// many were put down.
    pub fn place_row(&mut self, prop: &str, a: Vec2, b: Vec2, layer: Option<DecorLayer>) -> Result<usize, String> {
        let Some(def) = self.project.db.prop(prop) else { return Err(format!("there is no prop \"{prop}\"")) };
        let layer = layer.unwrap_or(if def.flat { DecorLayer::Flat } else { DecorLayer::Sorted });
        let label = self.def_label(EntityKind::Prop, prop);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (added, removed) = crate::mapops::wall_line(&mut doc.map, &self.project.db, prop, a, b, layer);
        let n = added.len();
        doc.record_decor(added, removed);
        self.begin_unnamed(&format!("Place a row of {label}"));
        self.stale = true;
        Ok(n)
    }

    /// Replaces a piece of scenery with `new` (its layer, mirroring, state or turn changed).
    pub fn set_scenery(&mut self, old: Decor, new: Decor) -> bool {
        let label = format!("Change {}", self.describe_object(Selection::Scenery(old)));
        let Some(doc) = &mut self.doc else { return false };
        let Some(k) = doc.map.decor.iter().position(|x| *x == old).filter(|_| old != new) else { return false };
        doc.map.decor.remove(k);
        doc.map.decor.push(new);
        doc.record_decor_at(vec![new], vec![old], vec![k]);
        self.begin_unnamed(&label);
        true
    }

    /// Scenery becomes an object of the map (with a number, a name to give, events and states):
    /// the same prop on the same spot. Returns its number.
    pub fn make_interactive(&mut self, d: Decor) -> Result<u32, String> {
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(prop) = doc.map.decor_defs.get(d.def as usize).cloned() else { return Err("it is gone from the map".into()) };
        if !crate::doc::remove_one(&mut doc.map.decor, &d) {
            return Err("it is gone from the map".into());
        }
        let uid = doc.map.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Prop, &prop, d.x as f32, d.y as f32);
        if let Some(def) = self.project.db.prop(&prop) {
            if def.turns() {
                e.facing = d.facing();
            }
            if def.turns_freely() {
                e.angle = d.angle;
            }
            if d.state_index() > 0 {
                e.state = def.state_name(d.state_index()).to_string();
            }
        }
        doc.map.entities.push(e);
        let label = self.def_label(EntityKind::Prop, &prop);
        self.commit_map(*snap, &format!("Make {label} interactive"));
        Ok(uid)
    }

    /// What the status line offers beside its message now (nothing once another message came).
    pub fn status_offer(&self) -> Option<&Offer> {
        self.offer.as_ref().filter(|(_, at)| *at == self.status.1).map(|(o, _)| o)
    }

    /// Does what the status line offers (its button). Returns the map and the number of what
    /// was made.
    pub fn take_offer(&mut self) -> Result<(String, u32), String> {
        let offer = self.status_offer().cloned().ok_or("nothing is offered now")?;
        self.offer = None;
        match offer {
            Offer::Interactive(map, d) => {
                if self.doc.as_ref().is_none_or(|doc| doc.map.name != map) {
                    self.open_map(&map);
                }
                let uid = self.make_interactive(d)?;
                let label = self.describe_object(Selection::Entity(uid));
                self.set_status(format!("{label} is interactive: its name, events and what it says are in the Inspector"));
                Ok((map, uid))
            }
        }
    }

    /// What keeps a placed prop from being scenery: something of its own that scenery can't
    /// hold. `None`: it can be.
    pub fn keeps_from_scenery(&self, uid: u32) -> Option<&'static str> {
        let e = self.doc.as_ref()?.map.entity(uid)?;
        if e.kind != EntityKind::Prop {
            return Some("only props can be scenery");
        }
        if !e.name.is_empty() {
            return Some("it has a name (events and scripts may use it)");
        }
        if !e.triggers.is_empty() || e.container.is_some() || e.lock.is_some() || e.loot.is_some() || e.light.is_some() {
            return Some("it has events or things of its own");
        }
        None
    }

    /// A placed prop with nothing of its own becomes scenery on the same spot.
    pub fn make_scenery(&mut self, uid: u32) -> Result<Decor, String> {
        if let Some(why) = self.keeps_from_scenery(uid) {
            return Err(why.into());
        }
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(e) = doc.map.entity(uid).cloned() else { return Err("it is gone from the map".into()) };
        let def = self.project.db.prop(&e.def);
        let slot = doc.map.decor_slot(&e.def);
        let state = def.and_then(|p| p.state_index(&e.state)).unwrap_or(0) as u8;
        let mut d = Decor { def: slot, x: e.x.round() as i32, y: e.y.round() as i32, flip: false, state, layer: if def.is_some_and(|p| p.flat) { DecorLayer::Flat } else { DecorLayer::Sorted }, angle: 0 };
        if def.is_some_and(|p| p.turns()) {
            d.set_turn(rustpg_engine::decor::facing_turn(e.facing));
        }
        if def.is_some_and(|p| p.turns_freely()) {
            d.angle = e.angle;
        }
        doc.map.entities.retain(|x| x.uid != uid);
        doc.map.decor.push(d);
        let label = self.def_label(EntityKind::Prop, &e.def);
        self.commit_map(*snap, &format!("Make {label} scenery"));
        Ok(d)
    }

    /// A dab of scatter set `set` around `at` (radius in world pixels), keeping its spacing to
    /// what stands there. Not a step by itself: [`Self::snap_map`] before the stroke,
    /// [`Self::commit_map`] after it. Returns how many were put down.
    pub fn scatter(&mut self, set: &str, at: Vec2, radius: f32, seed: u64) -> usize {
        let Some(set) = self.project.db.scatter_set(set).cloned() else { return 0 };
        let Some(doc) = &mut self.doc else { return 0 };
        let near: Vec<(f32, f32)> = doc.map.decor.iter().filter(|d| vec2(d.x as f32, d.y as f32).distance(at) <= radius + set.spacing).map(|d| (d.x as f32, d.y as f32)).collect();
        let (w, h) = (doc.map.width as f32 * self.assets.tile_size, doc.map.height as f32 * self.assets.tile_size);
        let mut n = 0;
        for (prop, x, y, flip) in set.scatter((at.x, at.y), radius, &near, seed) {
            if x < 0.0 || y < 0.0 || x >= w || y > h {
                continue;
            }
            let slot = doc.map.decor_slot(&prop);
            doc.map.decor.push(Decor { def: slot, x: x as i32, y: y as i32, flip, state: 0, layer: set.layer, angle: 0 });
            n += 1;
        }
        n
    }

    /// The tiles the things of `what` stand on, as one rectangle `(x, y, w, h)`: what *Save as
    /// structure* takes. Big things count with their footprint.
    pub fn tiles_of(&self, what: &[Selection]) -> Option<(u32, u32, u32, u32)> {
        let map = &self.doc.as_ref()?.map;
        let ts = self.ts();
        let mut area: Option<(f32, f32, f32, f32)> = None;
        let mut add = |x0: f32, y0: f32, x1: f32, y1: f32| {
            area = Some(match area {
                Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
                None => (x0, y0, x1, y1),
            });
        };
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    let Some(e) = map.entity(uid) else { continue };
                    let [w, h] = match e.kind {
                        EntityKind::Prop => self.project.db.prop(&e.def).map_or([1.0, 1.0], |p| p.hitbox_facing(e.facing)),
                        _ => [1.0, 1.0],
                    };
                    add(e.x - w / 2.0, e.y - h, e.x + w / 2.0, e.y);
                }
                Selection::Scenery(d) => {
                    let [w, h] = map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)).map_or([1.0, 1.0], |p| if p.turns() { p.hitbox_facing(d.facing()) } else { p.hitbox });
                    add(d.x as f32 - w / 2.0, d.y as f32 - h, d.x as f32 + w / 2.0, d.y as f32);
                }
                Selection::Zone(uid) => {
                    if let Some(z) = map.zones.iter().find(|z| z.uid == uid) {
                        add(z.x as f32 * ts, z.y as f32 * ts, (z.x + z.w) as f32 * ts, (z.y + z.h) as f32 * ts);
                    }
                }
                Selection::Region(_) | Selection::None => {}
            }
        }
        let (x0, y0, x1, y1) = area?;
        let (tx0, ty0) = ((x0 / ts).floor().max(0.0) as u32, (y0 / ts).floor().max(0.0) as u32);
        let (tx1, ty1) = (((x1 - 0.5) / ts).floor().max(0.0) as u32, ((y1 - 0.5) / ts).floor().max(0.0) as u32);
        let (tx1, ty1) = (tx1.min(map.width.saturating_sub(1)), ty1.min(map.height.saturating_sub(1)));
        (tx1 >= tx0 && ty1 >= ty0).then_some((tx0, ty0, tx1 - tx0 + 1, ty1 - ty0 + 1))
    }

    /// Makes a structure called `name` of the tiles `rect` of the map being worked on: what
    /// stands there, and the painted ground when `ground` (off for things that sit on any
    /// ground). Returns its id (made from the name).
    pub fn save_as_structure(&mut self, rect: (u32, u32, u32, u32), name: &str, ground: bool) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("the structure needs a name".into());
        }
        let base = crate::defs::id_from_name(name);
        let id = rustpg_engine::refactor::unique_id(&base, |c| self.project.db.structure(c).is_some());
        let Some(doc) = &self.doc else { return Err("no map is open".into()) };
        if rect.2 == 0 || rect.3 == 0 || rect.0 + rect.2 > doc.map.width || rect.1 + rect.3 > doc.map.height {
            return Err("that is outside the map".into());
        }
        let d = rustpg_engine::defs::StructureDef::capture(&doc.map, &id, name, rect, ground);
        self.begin(&format!("Save {name} as a structure"));
        self.project.db.structures.push(d);
        self.project.db.reindex();
        self.defs_dirty = true;
        self.stale = true;
        Ok(id)
    }

    /// Places structure `id` with its middle on `tile`. Returns the numbers of what it added.
    pub fn place_structure(&mut self, id: &str, tile: (i32, i32)) -> Result<Vec<u32>, String> {
        let Some(def) = self.project.db.structure(id).cloned() else { return Err(format!("there is no structure \"{id}\"")) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let origin = (tile.0 - (def.w as i32 - 1) / 2, tile.1 - (def.h as i32 - 1) / 2);
        let made = doc.place_structure(&def, origin.0, origin.1, &self.assets);
        let label = if def.name.is_empty() { id } else { &def.name };
        self.begin_unnamed(&format!("Place {label}"));
        self.stale = true;
        self.set_status(format!("Placed {label} at {}, {} ({} x {} tiles)", origin.0, origin.1, def.w, def.h));
        Ok(made)
    }

    // ------------------------------------------------------------ the ground

    /// The value the map's ground holds for `material` (registering it on the map); "" = no
    /// ground (erasing).
    pub fn ground_value(&mut self, material: &str) -> Result<u8, String> {
        if material.is_empty() {
            return Ok(0);
        }
        if self.project.db.material(material).is_none() {
            return Err(format!("there is no material \"{material}\""));
        }
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        doc.map.material_value(material).ok_or_else(|| format!("A map can use at most {} materials", rustpg_engine::ground::MAX_MATERIALS))
    }

    /// One dab of the brush at `p`. Returns the cells it changed (for [`Self::ground_commit`]).
    pub fn ground_dab(&mut self, brush: Brush, p: Vec2, value: u8) -> Vec<(i32, i32, u8)> {
        let Some(doc) = &mut self.doc else { return Vec::new() };
        if brush.square {
            let (a, b) = brush.square_at(p);
            doc.map.ground.paint_rect((a.x, a.y), (b.x, b.y), value)
        } else {
            doc.map.ground.paint_circle((p.x, p.y), brush.size, value)
        }
    }

    /// The brush dragged from `a` to `b`.
    pub fn ground_stroke(&mut self, brush: Brush, a: Vec2, b: Vec2, value: u8) -> Vec<(i32, i32, u8)> {
        if brush.square {
            // Dabs every few pixels along the way.
            let steps = (b.distance(a) / (rustpg_engine::ground::CELL as f32 * 0.5)).ceil().max(1.0) as i32;
            return (1..=steps).flat_map(|k| self.ground_dab(brush, a.lerp(b, k as f32 / steps as f32), value)).collect();
        }
        let Some(doc) = &mut self.doc else { return Vec::new() };
        doc.map.ground.paint_line((a.x, a.y), (b.x, b.y), brush.size * 2.0, value)
    }

    /// A straight line as wide as the brush (a road, a stream).
    pub fn ground_line(&mut self, brush: Brush, a: Vec2, b: Vec2, value: u8) -> Vec<(i32, i32, u8)> {
        let (a, b) = (brush.line_end(a), brush.line_end(b));
        let Some(doc) = &mut self.doc else { return Vec::new() };
        doc.map.ground.paint_line((a.x, a.y), (b.x, b.y), brush.size * 2.0, value)
    }

    /// A filled rectangle between two corners (a floor, a field).
    pub fn ground_rect(&mut self, brush: Brush, a: Vec2, b: Vec2, value: u8) -> Vec<(i32, i32, u8)> {
        let (a, b) = (brush.corner(a), brush.corner(b));
        let Some(doc) = &mut self.doc else { return Vec::new() };
        doc.map.ground.paint_rect((a.x, a.y), (b.x, b.y), value)
    }

    /// A filled circle or ellipse dragged from `middle` to `edge` (a lake, a clearing, a round
    /// plaza: [`Brush::ellipse`]), or with `ring` a band as wide as the brush along its outline
    /// (a path round a pond).
    pub fn ground_ellipse(&mut self, brush: Brush, middle: Vec2, edge: Vec2, circle: bool, ring: bool, value: u8) -> Vec<(i32, i32, u8)> {
        let (m, r) = brush.ellipse(middle, edge, circle);
        let Some(doc) = &mut self.doc else { return Vec::new() };
        doc.map.ground.paint_ellipse((m.x, m.y), r.x, r.y, ring.then_some(brush.size * 2.0), value)
    }

    /// The smoothing brush dragged from `a` to `b` (a dab at `a` alone when they are the same):
    /// the painted edges under it are rounded ([`rustpg_engine::ground::Ground::smooth`]).
    /// Returns the cells it changed as (x, y, old, new) for [`Self::ground_commit_changes`].
    pub fn ground_smooth(&mut self, brush: Brush, a: Vec2, b: Vec2) -> Vec<(i32, i32, u8, u8)> {
        let Some(doc) = &mut self.doc else { return Vec::new() };
        let steps = (b.distance(a) / (brush.size * 0.5).max(rustpg_engine::ground::CELL as f32)).ceil() as i32;
        (0..=steps).flat_map(|k| {
            let p = if steps == 0 { a } else { a.lerp(b, k as f32 / steps as f32) };
            doc.map.ground.smooth((p.x, p.y), brush.size)
        }).collect()
    }

    /// Cells changed to values of their own (a smoothing stroke: (x, y, old, new), a cell maybe
    /// more than once) become one step called `label`. Returns how many cells changed.
    pub fn ground_commit_changes(&mut self, changes: Vec<(i32, i32, u8, u8)>, label: &str) -> usize {
        let Some(doc) = &mut self.doc else { return 0 };
        let depth = doc.undo_depth();
        // (A cell's first old value is the one before the stroke; its value now the one after.)
        let mut seen = std::collections::HashSet::new();
        let n = changes.iter().filter(|c| seen.insert((c.0, c.1)) && c.2 != doc.map.ground.get(c.0, c.1)).count();
        doc.record_ground_changes(changes, &self.assets);
        if doc.undo_depth() == depth {
            return 0;
        }
        self.begin_unnamed(label);
        self.stale = true;
        n
    }

    /// The connected area of one material (or of no ground) around `p`.
    pub fn ground_fill(&mut self, p: Vec2, value: u8) -> Vec<(i32, i32, u8)> {
        let c = rustpg_engine::ground::CELL as f32;
        let Some(doc) = &mut self.doc else { return Vec::new() };
        doc.map.ground.flood_fill((p.x / c).floor() as i32, (p.y / c).floor() as i32, value)
    }

    /// The material painted at `p`.
    pub fn ground_at(&self, p: Vec2) -> Option<String> {
        let c = rustpg_engine::ground::CELL as f32;
        let map = &self.doc.as_ref()?.map;
        map.material_of(map.ground.get((p.x / c).floor() as i32, (p.y / c).floor() as i32)).map(str::to_string)
    }

    /// The ground cells of the body of water at `p` (world pixels: the water there, or the nearest
    /// within a tile), joined by their sides with the decks over it, as the game finds a body of
    /// water: a mask over the ground's cells. None when there is no water near `p`.
    fn water_body(&self, p: Vec2) -> Option<Vec<bool>> {
        let map = &self.doc.as_ref()?.map;
        let (w, h) = map.ground.size();
        let kind: Vec<(bool, bool)> = (0..=255u8).map(|v| map.material_of(v).and_then(|id| self.project.db.material(id)).map_or((false, false), |d| (d.water.is_some(), d.lies_over))).collect();
        let at = |x: i32, y: i32| kind[map.ground.get(x, y) as usize];
        let start = near_cell(p, (w, h), |x, y| at(x, y).0)?;
        let mut mask = vec![false; (w * h) as usize];
        mask[(start.1 as u32 * w + start.0 as u32) as usize] = true;
        let mut queue = vec![start];
        while let Some((x, y)) = queue.pop() {
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if nx < 0 || ny < 0 || nx as u32 >= w || ny as u32 >= h {
                    continue;
                }
                let k = (ny as u32 * w + nx as u32) as usize;
                let (water, deck) = at(nx, ny);
                if !mask[k] && (water || deck) {
                    mask[k] = true;
                    queue.push((nx, ny));
                }
            }
        }
        Some(mask)
    }

    /// The index of the way set on the body of water at `p` in the map's `water_ways` (None: no water
    /// there, Some(None): it finds its own way).
    fn water_way_index(&self, p: Vec2) -> Option<Option<usize>> {
        let mask = self.water_body(p)?;
        let map = &self.doc.as_ref()?.map;
        let size = map.ground.size();
        let w = size.0;
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        // (The last way naming the body counts, as in the game.)
        Some(map.water_ways.iter().rposition(|way| near_cell(vec2(way.at.0, way.at.1) * ts, size, |x, y| mask[(y as u32 * w + x as u32) as usize]).is_some()))
    }

    /// How the body of water at `p` (world pixels) runs: None when there is no water there,
    /// Some(None) when it finds its own way (still when closed, else toward where it leaves the
    /// map), Some(Some(way)) when one is set.
    pub fn water_way_at(&self, p: Vec2) -> Option<Option<rustpg_engine::map::WaterFlow>> {
        let i = self.water_way_index(p)?;
        Some(i.map(|i| self.doc.as_ref().expect("a map").map.water_ways[i].way))
    }

    /// Sets the way the body of water at `p` (world pixels) runs: still, toward a compass bearing,
    /// or (None) its own way again. The other ways set on the same body go; one step of the history.
    pub fn set_water_way(&mut self, p: Vec2, way: Option<rustpg_engine::map::WaterFlow>) -> Result<String, String> {
        use rustpg_engine::map::{WaterFlow, WaterWay};
        let Some(mask) = self.water_body(p) else { return Err("there is no water there".into()) };
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let way = way.map(|w| match w {
            WaterFlow::Toward(d) => WaterFlow::Toward(d.rem_euclid(360.0).round()),
            still => still,
        });
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let size = doc.map.ground.size();
        let w = size.0;
        let kept: Vec<WaterWay> = doc.map.water_ways.iter().copied().filter(|way| near_cell(vec2(way.at.0, way.at.1) * ts, size, |x, y| mask[(y as u32 * w + x as u32) as usize]).is_none()).collect();
        let mut new = kept.clone();
        // (The point in tiles, to a sixteenth: map files stay short.)
        let q = |v: f32| (v / ts * 16.0).round() / 16.0;
        if let Some(way) = way {
            new.push(WaterWay { at: (q(p.x), q(p.y)), way });
        }
        // (Still water, or water left to its own way, is so wherever its point lies; a way downstream
        // is measured from its point.)
        let same = match way {
            None | Some(WaterFlow::Still) => doc.map.water_ways.len() - kept.len() == usize::from(way.is_some()) && doc.map.water_ways.iter().all(|w| kept.contains(w) || w.way == WaterFlow::Still),
            Some(_) => new == doc.map.water_ways,
        };
        if same {
            return Ok("Nothing changed: the water runs so already".into());
        }
        self.begin_unnamed("Set the water's way");
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let before = Objects::of(&doc.map);
        doc.map.water_ways = new;
        doc.record_objects_alone(before, "water-way");
        self.stale = true;
        Ok(match way {
            None => "The water finds its own way (still when closed, else toward where it leaves the map)".into(),
            Some(WaterFlow::Still) => "The water is still".into(),
            Some(WaterFlow::Toward(d)) => format!("The water runs toward {d:.0} degrees ({})", compass_word(d)),
        })
    }

    /// Painted cells (as the painting functions returned them, now holding `value`) become one
    /// step. Returns how many cells changed.
    pub fn ground_commit(&mut self, cells: Vec<(i32, i32, u8)>, value: u8) -> usize {
        let Some(doc) = &mut self.doc else { return 0 };
        // (A stroke passes a cell many times: its first value is the one before the stroke.)
        let mut seen = std::collections::HashSet::new();
        let cells: Vec<(i32, i32, u8)> = cells.into_iter().filter(|c| seen.insert((c.0, c.1)) && c.2 != value).collect();
        let n = cells.len();
        if n == 0 {
            return 0;
        }
        let what = doc.map.material_of(value).map(str::to_string);
        doc.record_ground(cells, value, &self.assets);
        let label = match what.and_then(|id| self.project.db.material(&id).map(|m| if m.name.is_empty() { id.clone() } else { m.name.clone() })) {
            Some(name) => format!("Paint {name}"),
            None => "Erase ground".to_string(),
        };
        self.begin_unnamed(&label);
        self.stale = true;
        n
    }

    /// The placed thing or zone called `name` on the map being worked on.
    /// A placed one of the definition `def` of `kind`, to try the definition's events on (*Try
    /// it* in its own tab): on the start map first, then on the maps in their order (the open
    /// ones as they are being worked on). Its map, uid, and the tile beside it the hero stands
    /// on ([`beside`]).
    pub fn placed_one(&self, kind: EntityKind, def: &str) -> Option<(String, u32, (i32, i32))> {
        let start = &self.project.config.start_map;
        let order = std::iter::once(start).chain(self.maps.iter().filter(|m| *m != start));
        let open = self.open_maps();
        for name in order {
            let loaded;
            let map = match open.iter().find(|d| d.map.name == *name) {
                Some(d) => &d.map,
                None => match self.project.load_map(name) {
                    Ok(m) => {
                        loaded = m;
                        &loaded
                    }
                    Err(_) => continue,
                },
            };
            if let Some(e) = map.entities.iter().find(|e| e.kind == kind && e.def == def) {
                return Some((name.clone(), e.uid, beside(map, &self.project.db, e.uid, self.ts())?));
            }
        }
        None
    }

    pub fn find_object(&self, name: &str) -> Option<Selection> {
        let map = &self.doc.as_ref()?.map;
        map.entities.iter().find(|e| e.name == name).map(|e| Selection::Entity(e.uid)).or_else(|| map.zones.iter().find(|z| z.name == name).map(|z| Selection::Zone(z.uid)))
    }

    /// The name of the step a change made in the Inspector's form is, as a definition's form
    /// names its own (*elder: Facing*, *Zone bark_well: Lines, an entry added*, *village:
    /// Darkness* for the map's settings): `what` is what the form said changed (none: *Change
    /// elder*). Named before the change: a new name typed is a change of the old one.
    pub fn object_step_name(&self, sel: Selection, what: Option<&str>) -> String {
        let map = self.doc.as_ref().map_or_else(String::new, |d| d.map.name.clone());
        let (who, plain) = match sel {
            Selection::Zone(_) => (format!("Zone {}", self.describe_object(sel)), format!("Change zone {}", self.describe_object(sel))),
            Selection::None => (map, "Change the map's settings".to_string()),
            _ => (self.describe_object(sel), format!("Change {}", self.describe_object(sel))),
        };
        match what.filter(|w| !w.trim().is_empty()) {
            Some(what) => format!("{who}: {what}"),
            None => plain,
        }
    }

    /// A placed object as data (how the Inspector's form sees it).
    pub fn entity_value(&self, uid: u32) -> Option<Value> {
        self.doc.as_ref()?.map.entity(uid).and_then(|e| serde_json::to_value(e).ok())
    }

    /// Replaces placed object `uid` with `value` (its data). Nothing changes when the value
    /// isn't a valid object: the error says why.
    pub fn set_entity_value(&mut self, uid: u32, value: Value) -> Result<(), String> {
        let new: EntityInstance = serde_json::from_value(value).map_err(|e| e.to_string())?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(old) = doc.map.entity(uid) else { return Err("it is gone from the map".into()) };
        if new.uid != uid || new.kind != old.kind {
            return Err("what a placed thing is doesn't change: place another".into());
        }
        if !self.project.db.has(kind_ref(new.kind), &new.def) {
            return Err(format!("there is no {} \"{}\"", kind_ref(new.kind).name(), new.def));
        }
        if new == *old {
            return Ok(());
        }
        let before = Objects::of(&doc.map);
        if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) {
            *e = new;
        }
        doc.record_objects(before, "inspector");
        let what = self.describe_object(Selection::Entity(uid));
        self.begin_unnamed(&format!("Change {what}"));
        self.stale = true;
        Ok(())
    }

    /// The settings of the map being worked on as data (light, weather, music, what lies
    /// beyond its edges, its own events).
    pub fn map_settings_value(&self) -> Option<Value> {
        serde_json::to_value(rustpg_engine::map::MapSettings::of(&self.doc.as_ref()?.map)).ok()
    }

    /// Replaces the map's settings with `value`. Nothing changes when it isn't valid settings,
    /// or names music, a sheet or a map the project doesn't have.
    pub fn set_map_settings_value(&mut self, value: Value) -> Result<(), String> {
        let new: rustpg_engine::map::MapSettings = serde_json::from_value(value).map_err(|e| e.to_string())?;
        for m in std::iter::once(&new.music).chain(new.battle_music.iter()).filter(|m| !m.is_empty()) {
            if self.project.db.sound(m).is_none() {
                return Err(format!("there is no sound \"{m}\""));
            }
        }
        for (side, e) in [("north", &new.edges.north), ("south", &new.edges.south), ("east", &new.edges.east), ("west", &new.edges.west)] {
            if let Some(e) = e.as_ref().filter(|e| !self.maps.contains(&e.target_map)) {
                return Err(format!("the {side} edge leads to \"{}\", which isn't a map", e.target_map));
            }
        }
        if let Some(l) = new.parallax.iter().find(|l| self.project.db.texture(&l.texture).is_none()) {
            return Err(format!("there is no texture \"{}\"", l.texture));
        }
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if new == rustpg_engine::map::MapSettings::of(&doc.map) {
            return Ok(());
        }
        let before = Objects::of(&doc.map);
        new.apply(&mut doc.map);
        doc.record_objects(before, "map-settings");
        self.begin_unnamed("Change the map's settings");
        self.stale = true;
        Ok(())
    }

    /// A zone as data.
    pub fn zone_value(&self, uid: u32) -> Option<Value> {
        self.doc.as_ref()?.map.zones.iter().find(|z| z.uid == uid).and_then(|z| serde_json::to_value(z).ok())
    }

    /// Replaces zone `uid` with `value`. Nothing changes when the value isn't a valid zone, or
    /// the zone would leave the map.
    pub fn set_zone_value(&mut self, uid: u32, value: Value) -> Result<(), String> {
        let new: Zone = serde_json::from_value(value).map_err(|e| e.to_string())?;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(old) = doc.map.zones.iter().find(|z| z.uid == uid) else { return Err("it is gone from the map".into()) };
        if new.uid != uid {
            return Err("a zone keeps its number".into());
        }
        if new.name.trim().is_empty() {
            return Err("a zone needs a name: events and other maps find it by it".into());
        }
        if doc.map.zones.iter().any(|z| z.uid != uid && z.name == new.name) {
            return Err(format!("another zone of this map is called \"{}\"", new.name));
        }
        if new.w == 0 || new.h == 0 || new.x + new.w > doc.map.width || new.y + new.h > doc.map.height {
            return Err(format!("the zone must lie on the map ({} x {} tiles)", doc.map.width, doc.map.height));
        }
        if new == *old {
            return Ok(());
        }
        let before = Objects::of(&doc.map);
        if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
            *z = new;
        }
        doc.record_objects(before, "inspector-zone");
        let what = self.describe_object(Selection::Zone(uid));
        self.begin_unnamed(&format!("Change zone {what}"));
        self.stale = true;
        Ok(())
    }

    /// Where something of `def` stands when it is put down at `world`: on the tile grid (a prop
    /// an even number of tiles wide on a tile edge, so it covers whole tiles), or anywhere.
    /// `snap` says how ([`Snap`]): as it wants (`Own`: a prop that doesn't keep to the grid where
    /// the pointer is, 0.42), free, on tiles or on half tiles.
    pub fn snap_feet(&self, kind: EntityKind, def: &str, world: Vec2, snap: impl Into<Snap>) -> Vec2 {
        let free_prop = kind == EntityKind::Prop && self.project.db.prop(def).is_some_and(|p| !p.keeps_grid());
        match snap.into() {
            Snap::Free => world.round(),
            Snap::Own if free_prop => world.round(),
            Snap::Half => half_tile_feet(world, self.ts()),
            Snap::Own | Snap::Tiles => rustpg_engine::grid::snap_feet(world, self.def_tiles_wide(kind, def), self.ts()),
        }
    }

    /// Where something of `def` put down at `world` (the pointer) stands, and how it faces when
    /// that is decided here: a prop that hangs on walls (`build::hangs_on_wall`: a wall torch) on
    /// the wall there, turned to its face (`Workspace::wall_mount`, `turn` deciding at a corner),
    /// unless `free`; anything else as [`Self::snap_feet`] says.
    pub fn entity_place(&self, kind: EntityKind, def: &str, world: Vec2, snap: impl Into<Snap>, turn: u8) -> (Vec2, Option<rustpg_engine::entity::Facing>) {
        let snap = snap.into();
        if snap != Snap::Free && kind == EntityKind::Prop {
            if let Some((feet, t, _)) = self.project.db.prop(def).filter(|p| crate::build::hangs_on_wall(p)).and_then(|p| self.wall_mount(p, world, turn)) {
                return (feet, Some(rustpg_engine::decor::turn_facing(t)));
            }
        }
        (self.snap_feet(kind, def, world, snap), None)
    }

    /// Puts `def` down at `world` (the pointer) where [`Self::entity_place`] says, facing so.
    /// Returns its number on the map.
    pub fn place_entity_at(&mut self, kind: EntityKind, def: &str, world: Vec2, snap: impl Into<Snap>, turn: u8) -> Result<u32, String> {
        self.place_entity_angled(kind, def, world, snap, turn, 0)
    }

    /// [`Self::place_entity_at`] turned `turn` quarters and `angle` degrees beyond them (a prop
    /// that turns freely; 0.42).
    pub fn place_entity_angled(&mut self, kind: EntityKind, def: &str, world: Vec2, snap: impl Into<Snap>, turn: u8, angle: i16) -> Result<u32, String> {
        let (feet, facing) = self.entity_place(kind, def, world, snap, turn);
        let prop = (kind == EntityKind::Prop).then(|| self.project.db.prop(def)).flatten();
        let (turns, free) = (prop.is_some_and(|p| p.turns()), prop.is_some_and(|p| p.turns_freely()));
        // (Turned before it was put down: R in the map view.)
        let facing = match facing {
            None if turns && turn > 0 => Some(rustpg_engine::decor::turn_facing(turn)),
            f => f,
        };
        let uid = self.place_entity_facing(kind, def, feet, facing)?;
        if free && angle != 0 {
            if let Some(e) = self.doc.as_mut().and_then(|d| d.map.entities.iter_mut().find(|e| e.uid == uid)) {
                e.angle = angle;
            }
        }
        Ok(uid)
    }

    /// Places a `def` with its feet at `feet` (world pixels). Returns its number on the map.
    pub fn place_entity(&mut self, kind: EntityKind, def: &str, feet: Vec2) -> Result<u32, String> {
        self.place_entity_facing(kind, def, feet, None)
    }

    /// [`Self::place_entity`] facing `facing` (`None`: its own way).
    pub fn place_entity_facing(&mut self, kind: EntityKind, def: &str, feet: Vec2, facing: Option<rustpg_engine::entity::Facing>) -> Result<u32, String> {
        if !self.project.db.has(kind_ref(kind), def) {
            return Err(format!("there is no {} \"{def}\"", kind_ref(kind).name()));
        }
        let ts = self.ts();
        let label = self.def_label(kind, def);
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if !doc.map.in_bounds((feet.x / ts).floor() as i32, ((feet.y - 0.5) / ts).floor() as i32) {
            return Err("that is outside the map".into());
        }
        let before = Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        let mut e = EntityInstance::new(uid, kind, def, feet.x, feet.y);
        if let Some(f) = facing {
            e.facing = f;
        }
        doc.map.entities.push(e);
        doc.record_objects(before, "place");
        self.begin_unnamed(&format!("Place {label}"));
        self.stale = true;
        self.set_status(format!("Placed {label} at {}, {}", (feet.x / ts).floor(), ((feet.y - 0.5) / ts).floor()));
        Ok(uid)
    }

    /// Adds a zone of `kind` over the tiles `(x, y, w, h)` (cut to the map). Returns its number.
    pub fn add_zone(&mut self, kind: ZoneKind, rect: (i32, i32, i32, i32)) -> Result<u32, String> {
        self.add_zone_shaped(kind, rect, rustpg_engine::map::ZoneShape::Rectangle)
    }

    /// [`Self::add_zone`] of a shape: the rectangle, or the circle or ellipse that fits in it.
    pub fn add_zone_shaped(&mut self, kind: ZoneKind, rect: (i32, i32, i32, i32), shape: rustpg_engine::map::ZoneShape) -> Result<u32, String> {
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
        let (x0, y0) = (rect.0.max(0), rect.1.max(0));
        let (x1, y1) = ((rect.0 + rect.2).min(mw), (rect.1 + rect.3).min(mh));
        if x1 <= x0 || y1 <= y0 {
            return Err("that is outside the map".into());
        }
        let before = Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        let (prefix, step) = (zone_prefix(&kind), zone_step_name(&kind));
        let name = crate::mapops::unique_zone_name(&doc.map, &format!("{prefix}_{uid}"));
        doc.map.zones.push(Zone { uid, name, x: x0 as u32, y: y0 as u32, w: (x1 - x0) as u32, h: (y1 - y0) as u32, kind, triggers: Vec::new(), loot: None, shape });
        doc.record_objects(before, "zone");
        self.begin_unnamed(&step);
        self.stale = true;
        Ok(uid)
    }

    /// Removes placed things, scenery and zones from the map. Returns how many went.
    pub fn delete_objects(&mut self, what: &[Selection]) -> usize {
        // A region of tiles is emptied: its ground, scenery, blocked tiles and things (as *Cut*
        // takes them; zones stay). One step.
        if let [Selection::Region(r)] = what {
            let Some(doc) = &mut self.doc else { return 0 };
            doc.clear_region(*r, &self.assets);
            self.begin_unnamed(&format!("Clear a region of {} x {} tiles", r.2, r.3));
            self.stale = true;
            return 1;
        }
        let label = match what {
            [one] => format!("Delete {}", self.describe_object(*one)),
            _ => format!("Delete {} things", what.len()),
        };
        let Some(snap) = self.snap_map() else { return 0 };
        let Some(doc) = &mut self.doc else { return 0 };
        let n = doc.map.entities.len() + doc.map.zones.len() + doc.map.decor.len();
        doc.map.entities.retain(|e| !what.contains(&Selection::Entity(e.uid)));
        doc.map.zones.retain(|z| !what.contains(&Selection::Zone(z.uid)));
        for s in what {
            if let Selection::Scenery(d) = s {
                crate::doc::remove_one(&mut doc.map.decor, d);
            }
        }
        let gone = n - doc.map.entities.len() - doc.map.zones.len() - doc.map.decor.len();
        let map = doc.map.name.clone();
        self.commit_map(*snap, &label);
        // (A thing deleted takes its eye and lock in the Outliner with it.)
        self.forget_gone_marks(&map);
        gone
    }

    /// Copies placed things, scenery and zones, a tile to the east of themselves. Returns the
    /// copies.
    pub fn duplicate_objects(&mut self, what: &[Selection]) -> Vec<Selection> {
        let ts = self.ts();
        let label = match what {
            [one] => format!("Duplicate {}", self.describe_object(*one)),
            _ => format!("Duplicate {} things", what.len()),
        };
        let Some(snap) = self.snap_map() else { return Vec::new() };
        let Some(doc) = &mut self.doc else { return Vec::new() };
        let mut made = Vec::new();
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    let Some(mut e) = doc.map.entity(uid).cloned() else { continue };
                    e.uid = doc.map.alloc_uid();
                    e.x += ts;
                    if !e.name.is_empty() {
                        e.name = format!("{}_copy", e.name);
                    }
                    made.push(Selection::Entity(e.uid));
                    doc.map.entities.push(e);
                }
                Selection::Zone(uid) => {
                    let Some(mut z) = doc.map.zones.iter().find(|z| z.uid == uid).cloned() else { continue };
                    z.uid = doc.map.alloc_uid();
                    z.x = (z.x + 1).min(doc.map.width.saturating_sub(z.w));
                    z.name = crate::mapops::unique_zone_name(&doc.map, &format!("{}_copy", z.name));
                    made.push(Selection::Zone(z.uid));
                    doc.map.zones.push(z);
                }
                Selection::Scenery(d) => {
                    if !doc.map.decor.contains(&d) {
                        continue;
                    }
                    let copy = Decor { x: d.x + ts as i32, ..d };
                    doc.map.decor.push(copy);
                    made.push(Selection::Scenery(copy));
                }
                Selection::Region(_) | Selection::None => {}
            }
        }
        self.commit_map(*snap, &label);
        made
    }

    // ------------------------------------------------------------ a character's day

    /// Adds a waypoint on `tile` to placed character `uid`'s patrol route (its first one starts
    /// the route). One step. Returns how many it has now.
    pub fn add_waypoint(&mut self, uid: u32, tile: (i32, i32)) -> Result<usize, String> {
        let who = self.describe_object(Selection::Entity(uid));
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if !doc.map.in_bounds(tile.0, tile.1) {
            return Err("that is outside the map".into());
        }
        let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid && e.kind == EntityKind::Character) else { return Err("only a character walks a route".into()) };
        let route = e.patrol.get_or_insert_with(Default::default);
        if route.points.last() == Some(&tile) {
            return Err("its last waypoint is there already".into());
        }
        route.points.push(tile);
        let n = route.points.len();
        self.commit_map(*snap, &format!("Add a waypoint for {who}"));
        Ok(n)
    }

    /// Takes the last waypoint of placed character `uid`'s patrol route away (the last one
    /// left: the route with it). One step. False when it has none.
    pub fn remove_waypoint(&mut self, uid: u32) -> bool {
        let who = self.describe_object(Selection::Entity(uid));
        let Some(snap) = self.snap_map() else { return false };
        let Some(e) = self.doc.as_mut().and_then(|d| d.map.entities.iter_mut().find(|e| e.uid == uid)) else { return false };
        let Some(route) = &mut e.patrol else { return false };
        route.points.pop();
        if route.points.is_empty() {
            e.patrol = None;
        }
        self.commit_map(*snap, &format!("Take a waypoint of {who} away"))
    }

    /// Adds a stop to placed character `uid`'s daily schedule on `tile`, an hour after its
    /// latest one (08:00 for the first). `at`: a placed prop with a use spot (a bed, a chair, a
    /// bench) on the map, by number: the stop goes to that prop (named first when it has no
    /// name: a stop finds its prop by name). One step, named *tomas: a stop at 12:00*. Returns
    /// that name.
    pub fn add_stop(&mut self, uid: u32, tile: (i32, i32), at: Option<u32>) -> Result<String, String> {
        let who = self.describe_object(Selection::Entity(uid));
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let db = &self.project.db;
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        if !doc.map.in_bounds(tile.0, tile.1) {
            return Err("that is outside the map".into());
        }
        if !doc.map.entities.iter().any(|e| e.uid == uid && e.kind == EntityKind::Character) {
            return Err("only a character has a daily schedule".into());
        }
        // The prop it goes to: where its feet are, and its name.
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let mut prop: Option<(String, (i32, i32))> = None;
        if let Some(pid) = at {
            let Some(p) = doc.map.entities.iter().find(|e| e.uid == pid && e.kind == EntityKind::Prop) else { return Err("that is no object of this map".into()) };
            if db.prop(&p.def).is_none_or(|d| d.use_spot.is_none()) {
                return Err(format!("{} has no spot to sit or lie on", if p.name.is_empty() { &p.def } else { &p.name }));
            }
            let name = if p.name.is_empty() { rustpg_engine::refactor::unique_id(&p.def, |c| doc.map.entities.iter().any(|o| o.name == c)) } else { p.name.clone() };
            let feet = ((p.x / ts).floor() as i32, ((p.y - 1.0) / ts).floor() as i32);
            if let Some(p) = doc.map.entities.iter_mut().find(|e| e.uid == pid) {
                p.name = name.clone();
            }
            prop = Some((name, feet));
        }
        let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) else { return Err("it is gone from the map".into()) };
        let hour = e.schedule.iter().map(|s| s.hour).max_by(f32::total_cmp).map_or(8.0, |h| (h.floor() + 1.0) % 24.0);
        let (x, y) = prop.as_ref().map_or(tile, |p| p.1);
        let mut stop = rustpg_engine::entity::ScheduleStop::new(hour, x, y);
        if let Some((name, _)) = &prop {
            stop.prop = name.clone();
        }
        let label = format!("{who}: a stop at {}", stop.time_text());
        e.schedule.push(stop);
        self.commit_map(*snap, &label);
        Ok(label)
    }

    /// Takes the last stop of placed character `uid`'s schedule away. One step. False when it
    /// has none.
    pub fn remove_stop(&mut self, uid: u32) -> bool {
        let who = self.describe_object(Selection::Entity(uid));
        let Some(snap) = self.snap_map() else { return false };
        let Some(e) = self.doc.as_mut().and_then(|d| d.map.entities.iter_mut().find(|e| e.uid == uid)) else { return false };
        let Some(stop) = e.schedule.pop() else { return false };
        self.commit_map(*snap, &format!("{who}: the stop at {} taken away", stop.time_text()))
    }

    /// Where the points of placed character `uid`'s day are on this map: its patrol route's
    /// waypoints and its schedule's stops here, as tiles.
    pub fn spots_of(&self, uid: u32) -> Vec<(Spot, (i32, i32))> {
        let Some(doc) = &self.doc else { return Vec::new() };
        let Some(e) = doc.map.entity(uid) else { return Vec::new() };
        let route = e.patrol.iter().flat_map(|r| r.points.iter().enumerate().map(|(k, p)| (Spot::Waypoint(k), *p)));
        let stops = e.schedule.iter().enumerate().filter(|(_, s)| s.map.is_empty() || s.map == doc.map.name).map(|(k, s)| (Spot::Stop(k), (s.x, s.y)));
        route.chain(stops).collect()
    }

    /// Puts a point of placed character `uid`'s day on `tile`. No step by itself (a drag moves
    /// it many times): take [`Self::snap_map`] before and [`Self::commit_map`] after.
    pub fn set_spot(&mut self, uid: u32, spot: Spot, tile: (i32, i32)) {
        let Some(doc) = &mut self.doc else { return };
        if !doc.map.in_bounds(tile.0, tile.1) {
            return;
        }
        let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) else { return };
        match spot {
            Spot::Waypoint(k) => {
                if let Some(p) = e.patrol.as_mut().and_then(|r| r.points.get_mut(k)) {
                    *p = tile;
                }
            }
            Spot::Stop(k) => {
                if let Some(s) = e.schedule.get_mut(k) {
                    (s.x, s.y) = tile;
                }
            }
        }
    }

    /// What moving a point of placed character `uid`'s day is called in the history.
    pub fn spot_label(&self, uid: u32, spot: Spot) -> String {
        let who = self.describe_object(Selection::Entity(uid));
        match spot {
            Spot::Waypoint(k) => format!("Move waypoint {} of {who}", k + 1),
            Spot::Stop(k) => {
                let time = self.doc.as_ref().and_then(|d| d.map.entity(uid)).and_then(|e| e.schedule.get(k)).map_or_else(String::new, |s| s.time_text());
                format!("Move {who}'s {time} stop")
            }
        }
    }

    /// The things `what` as they are, to be pasted on this map or another (`None`: nothing of
    /// them is there).
    pub fn copy_objects(&self, what: &[Selection]) -> Option<Clip> {
        let ts = self.ts();
        let doc = self.doc.as_ref()?;
        // A region of tiles: with its ground, as a structure is captured.
        if let Some(Selection::Region(r)) = what.iter().find(|s| matches!(s, Selection::Region(_))) {
            let region = rustpg_engine::defs::StructureDef::capture(&doc.map, "clipboard", "Clipboard", *r, true);
            return Some(Clip { region: Some(region), origin: (r.0 as i32, r.1 as i32), from: doc.map.name.clone(), ..Default::default() });
        }
        let mut clip = Clip::default();
        let tile = |x: f32, y: f32| ((x / ts).floor() as i32, ((y - 0.5) / ts).floor() as i32);
        let mut tiles = Vec::new();
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    if let Some(e) = doc.map.entity(uid) {
                        tiles.push(tile(e.x, e.y));
                        clip.entities.push(e.clone());
                    }
                }
                Selection::Zone(uid) => {
                    if let Some(z) = doc.map.zones.iter().find(|z| z.uid == uid) {
                        tiles.push((z.x as i32, z.y as i32));
                        clip.zones.push(z.clone());
                    }
                }
                Selection::Scenery(d) => {
                    if let Some(prop) = doc.map.decor_defs.get(d.def as usize).filter(|_| doc.map.decor.contains(&d)) {
                        tiles.push(tile(d.x as f32, d.y as f32));
                        clip.decor.push((prop.clone(), d));
                    }
                }
                Selection::Region(_) | Selection::None => {}
            }
        }
        clip.origin = (tiles.iter().map(|t| t.0).min()?, tiles.iter().map(|t| t.1).min()?);
        clip.from = doc.map.name.clone();
        Some(clip)
    }

    /// Puts copied things on the map being worked on, the tile their north-west one stood on
    /// landing on `tile`: with new numbers, names that are free here, zones cut to the map; what
    /// would stand outside the map is left out. One step. Returns what was put down.
    pub fn paste_objects(&mut self, clip: &Clip, tile: (i32, i32)) -> Vec<Selection> {
        if let Some(region) = &clip.region {
            return self.paste_region(region, tile);
        }
        let ts = self.ts();
        let Some(snap) = self.snap_map() else { return Vec::new() };
        let Some(doc) = &mut self.doc else { return Vec::new() };
        let (dx, dy) = (tile.0 - clip.origin.0, tile.1 - clip.origin.1);
        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
        let inside = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x < mw as f32 * ts && y <= mh as f32 * ts;
        let mut made = Vec::new();
        for e in &clip.entities {
            let mut e = e.clone();
            (e.x, e.y) = (e.x + dx as f32 * ts, e.y + dy as f32 * ts);
            if !inside(e.x, e.y) {
                continue;
            }
            e.uid = doc.map.alloc_uid();
            if !e.name.is_empty() {
                e.name = rustpg_engine::refactor::unique_id(&e.name, |c| doc.map.entities.iter().any(|o| o.name == c));
            }
            made.push(Selection::Entity(e.uid));
            doc.map.entities.push(e);
        }
        for z in &clip.zones {
            let mut z = z.clone();
            let (x, y) = (z.x as i32 + dx, z.y as i32 + dy);
            if x >= mw || y >= mh || x + z.w as i32 <= 0 || y + z.h as i32 <= 0 {
                continue;
            }
            let (x0, y0) = (x.max(0), y.max(0));
            (z.w, z.h) = (((x + z.w as i32).min(mw) - x0) as u32, ((y + z.h as i32).min(mh) - y0) as u32);
            (z.x, z.y) = (x0 as u32, y0 as u32);
            z.uid = doc.map.alloc_uid();
            z.name = crate::mapops::unique_zone_name(&doc.map, &z.name);
            made.push(Selection::Zone(z.uid));
            doc.map.zones.push(z);
        }
        for (prop, d) in &clip.decor {
            let new = Decor { def: doc.map.decor_slot(prop), x: d.x + dx * ts as i32, y: d.y + dy * ts as i32, ..*d };
            if inside(new.x as f32, new.y as f32) && !doc.map.decor.contains(&new) {
                doc.map.decor.push(new);
                made.push(Selection::Scenery(new));
            }
        }
        let label = match made.as_slice() {
            [one] => format!("Paste {}", self.describe_object(*one)),
            many => format!("Paste {} things", many.len()),
        };
        self.commit_map(*snap, &label);
        made
    }

    /// A region copied with its ground put down with its north-west tile on `tile`: its
    /// ground, scenery, blocked tiles and things (named ones get names free on this map), what
    /// falls outside the map left out. One step. Returns the region where it landed.
    fn paste_region(&mut self, region: &rustpg_engine::defs::StructureDef, tile: (i32, i32)) -> Vec<Selection> {
        let Some(doc) = &mut self.doc else { return Vec::new() };
        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
        let (x0, y0) = (tile.0.max(0), tile.1.max(0));
        let (x1, y1) = ((tile.0 + region.w as i32).min(mw), (tile.1 + region.h as i32).min(mh));
        if x1 <= x0 || y1 <= y0 {
            return Vec::new();
        }
        let mut region = region.clone();
        let mut taken: std::collections::HashSet<String> = doc.map.entities.iter().map(|e| e.name.clone()).filter(|n| !n.is_empty()).collect();
        for e in region.entities.iter_mut().filter(|e| !e.name.is_empty()) {
            e.name = rustpg_engine::refactor::unique_id(&e.name, |c| taken.contains(c));
            taken.insert(e.name.clone());
        }
        doc.place_structure(&region, tile.0, tile.1, &self.assets);
        self.begin_unnamed(&format!("Paste a region of {} x {} tiles", region.w, region.h));
        self.stale = true;
        vec![Selection::Region((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))]
    }

    /// The placed things and scenery of `what` that are of `kind` become definition `id` of
    /// that kind, each where it stands, as it is otherwise (name, events, facing). One step.
    /// Returns the selection as it is now, or why nothing can be replaced.
    pub fn replace_objects(&mut self, what: &[Selection], kind: RefKind, id: &str) -> Result<Vec<Selection>, String> {
        let Some(ek) = entity_kind(kind) else { return Err(format!("a {} isn't placed on a map", kind.name())) };
        let known = match ek {
            EntityKind::Prop => self.project.db.prop(id).is_some(),
            EntityKind::Character => self.project.db.character(id).is_some(),
            EntityKind::Item => self.project.db.item(id).is_some(),
        };
        if !known {
            return Err(format!("there is no {} \"{id}\"", kind.name()));
        }
        let Some(snap) = self.snap_map() else { return Err("no map is open".into()) };
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let (mut now, mut n) = (Vec::new(), 0);
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid && e.kind == ek && e.def != id) {
                        e.def = id.to_string();
                        n += 1;
                    }
                    now.push(*s);
                }
                Selection::Scenery(d) if ek == EntityKind::Prop => {
                    let slot = doc.map.decor_slot(id);
                    // (A state the new prop may not have: back to its first.)
                    let mut new = Decor { def: slot, state: 0, ..d };
                    new.set_turn(d.turn());
                    match doc.map.decor.iter_mut().find(|x| **x == d).filter(|_| slot != d.def) {
                        Some(x) => {
                            *x = new;
                            n += 1;
                            now.push(Selection::Scenery(new));
                        }
                        None => now.push(*s),
                    }
                }
                _ => now.push(*s),
            }
        }
        if n == 0 {
            return Err(format!("nothing selected is a {} to replace", kind.label().to_lowercase()));
        }
        let name = self.def_label(ek, id);
        self.commit_map(*snap, &if n == 1 { format!("Replace with {name}") } else { format!("Replace {n} things with {name}") });
        Ok(now)
    }

    /// Puts the things `what` in a line with the first of them: `row` on its row (the same
    /// distance from the map's north edge), else in its column. One step. Returns them as they
    /// are now.
    pub fn align_objects(&mut self, what: &[Selection], row: bool) -> Vec<Selection> {
        let ts = self.ts();
        let Some(snap) = self.snap_map() else { return what.to_vec() };
        let Some(doc) = &mut self.doc else { return what.to_vec() };
        // Where the first one is: its feet (a zone: its north-west corner).
        let lead = what.iter().find_map(|s| match *s {
            Selection::Entity(uid) => doc.map.entity(uid).map(|e| (e.x, e.y)),
            Selection::Scenery(d) => Some((d.x as f32, d.y as f32)),
            Selection::Zone(uid) => doc.map.zones.iter().find(|z| z.uid == uid).map(|z| (z.x as f32 * ts, z.y as f32 * ts)),
            _ => None,
        });
        let Some((lx, ly)) = lead else { return what.to_vec() };
        let (mw, mh) = (doc.map.width, doc.map.height);
        let mut now = Vec::new();
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) {
                        if row {
                            e.y = ly;
                        } else {
                            e.x = lx;
                        }
                    }
                    now.push(*s);
                }
                Selection::Zone(uid) => {
                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
                        if row {
                            z.y = ((ly / ts).floor() as u32).min(mh.saturating_sub(z.h));
                        } else {
                            z.x = ((lx / ts).floor() as u32).min(mw.saturating_sub(z.w));
                        }
                    }
                    now.push(*s);
                }
                Selection::Scenery(d) => {
                    let to = if row { Decor { y: ly as i32, ..d } } else { Decor { x: lx as i32, ..d } };
                    match doc.map.decor.iter_mut().find(|x| **x == d) {
                        Some(x) => {
                            *x = to;
                            now.push(Selection::Scenery(to));
                        }
                        None => now.push(*s),
                    }
                }
                Selection::Region(_) | Selection::None => {}
            }
        }
        self.commit_map(*snap, if row { "Put in a row" } else { "Put in a column" });
        now
    }

    /// Moves placed things, scenery and zones by `dx`, `dy` tiles (fractions move things and
    /// scenery to the pixel, 0.42; zones by whole tiles, and they stay on the map). Returns them as
    /// they are now (scenery is told by where it is).
    pub fn move_objects(&mut self, what: &[Selection], dx: f32, dy: f32) -> Vec<Selection> {
        let ts = self.ts();
        let (px, py) = ((dx * ts).round(), (dy * ts).round());
        let (zx, zy) = (dx.round() as i32, dy.round() as i32);
        let Some(snap) = self.snap_map() else { return what.to_vec() };
        let Some(doc) = &mut self.doc else { return what.to_vec() };
        let (mw, mh) = (doc.map.width as i32, doc.map.height as i32);
        let inside = |x: f32, y: f32| x >= 0.0 && y >= 0.0 && x < mw as f32 * ts && y <= mh as f32 * ts;
        let mut now = Vec::new();
        for s in what {
            match *s {
                Selection::Entity(uid) => {
                    if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) {
                        let to = vec2(e.x + px, e.y + py);
                        if inside(to.x, to.y) {
                            (e.x, e.y) = (to.x, to.y);
                        }
                    }
                    now.push(*s);
                }
                Selection::Zone(uid) => {
                    if let Some(z) = doc.map.zones.iter_mut().find(|z| z.uid == uid) {
                        z.x = (z.x as i32 + zx).clamp(0, (mw - z.w as i32).max(0)) as u32;
                        z.y = (z.y as i32 + zy).clamp(0, (mh - z.h as i32).max(0)) as u32;
                    }
                    now.push(*s);
                }
                Selection::Scenery(d) => {
                    let to = Decor { x: d.x + px as i32, y: d.y + py as i32, ..d };
                    match doc.map.decor.iter_mut().find(|x| **x == d).filter(|_| inside(to.x as f32, to.y as f32)) {
                        Some(x) => {
                            *x = to;
                            now.push(Selection::Scenery(to));
                        }
                        None => now.push(*s),
                    }
                }
                Selection::Region(_) | Selection::None => {}
            }
        }
        self.commit_map(*snap, "Move");
        now
    }

    /// Turns a placed prop a quarter further (props that turn: a 3D model or pictures from four
    /// sides) or a character to its next side.
    pub fn turn_entity(&mut self, uid: u32) -> Result<(), String> {
        let what = self.describe_object(Selection::Entity(uid));
        let Some(doc) = &mut self.doc else { return Err("no map is open".into()) };
        let Some(e) = doc.map.entity(uid) else { return Err("it is gone from the map".into()) };
        if e.kind == EntityKind::Prop && !self.project.db.prop(&e.def).is_some_and(|d| d.turns()) {
            return Err("Only props with a 3D model or pictures from four sides turn".into());
        }
        if e.kind == EntityKind::Item {
            return Err("Items lie as they are".into());
        }
        let before = Objects::of(&doc.map);
        if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) {
            e.facing = rustpg_engine::decor::turn_facing(rustpg_engine::decor::facing_turn(e.facing) + 1);
        }
        doc.record_objects(before, "turn");
        self.begin_unnamed(&format!("Turn {what}"));
        Ok(())
    }

    /// Turns a piece of scenery a quarter further (props that turn). Returns it as it is now.
    pub fn turn_scenery(&mut self, d: Decor) -> Result<Decor, String> {
        let prop = self.doc.as_ref().and_then(|doc| doc.map.decor_defs.get(d.def as usize).cloned()).unwrap_or_default();
        let Some(p) = self.project.db.prop(&prop).filter(|p| p.turns()) else {
            return Err("Only props with a 3D model or pictures from four sides turn".into());
        };
        let mut new = d;
        if crate::build::hangs_on_wall(p) {
            // A window: from a north wall to a west wall and back, onto a wall piece of the other
            // way where it hangs (a room's corner), else turned where it is.
            // (Looked for from the middle of the floor tile in front of it.)
            let turn = if d.turn() == 3 { 0 } else { 3 };
            let (ts, [w, depth]) = (self.ts(), p.hitbox);
            // (A house's corner: from the tile inside its wall instead.)
            let (front, inside) = if d.turn() == 3 {
                let y = d.y as f32 - w / 2.0;
                (vec2(d.x as f32 + depth / 2.0 + ts / 2.0, y), vec2(d.x as f32 + depth / 2.0 - ts / 2.0, y))
            } else {
                (vec2(d.x as f32, d.y as f32 + ts / 2.0), vec2(d.x as f32, d.y as f32 - ts / 2.0))
            };
            new.set_turn(turn);
            if let Some((feet, t, _)) = [front, inside].into_iter().find_map(|at| self.wall_mount(p, at, turn).filter(|m| m.1 == turn)) {
                (new.x, new.y) = (feet.x.round() as i32, feet.y.round() as i32);
                new.set_turn(t);
            }
        } else {
            new.set_turn((d.turn() + 1) % 4);
        }
        if self.set_scenery(d, new) {
            Ok(new)
        } else {
            Err("it is gone from the map".into())
        }
    }

    // ------------------------------------------------------------ free placement (0.42)

    /// The prop of a placed prop or a piece of scenery (None for characters, items, zones).
    fn prop_of_sel(&self, s: Selection) -> Option<&rustpg_engine::defs::PropDef> {
        let map = &self.doc.as_ref()?.map;
        let id = match s {
            Selection::Entity(uid) => map.entity(uid).filter(|e| e.kind == EntityKind::Prop).map(|e| e.def.clone())?,
            Selection::Scenery(d) => map.decor_defs.get(d.def as usize).cloned()?,
            _ => return None,
        };
        self.project.db.prop(&id)
    }

    /// Whether `s` (a placed prop or scenery) turns by any angle
    /// ([`rustpg_engine::defs::PropDef::turns_freely`]).
    pub fn turns_freely(&self, s: Selection) -> bool {
        self.prop_of_sel(s).is_some_and(|p| p.turns_freely())
    }

    /// How far `s` is turned in all, in degrees (0 to 359; a character by its facing). None for
    /// what doesn't turn or isn't on the map.
    pub fn degrees_of(&self, s: Selection) -> Option<i32> {
        let map = &self.doc.as_ref()?.map;
        match s {
            Selection::Entity(uid) => map.entity(uid).filter(|e| e.kind != EntityKind::Item).map(|e| e.degrees()),
            Selection::Scenery(d) => Some(d.degrees()),
            _ => None,
        }
    }

    /// Where `s` stands: its feet in world pixels (a zone: its top-left corner).
    pub fn feet_of(&self, s: Selection) -> Option<Vec2> {
        let map = &self.doc.as_ref()?.map;
        let ts = self.ts();
        match s {
            Selection::Entity(uid) => map.entity(uid).map(|e| vec2(e.x, e.y)),
            Selection::Scenery(d) => Some(vec2(d.x as f32, d.y as f32)),
            Selection::Zone(uid) => map.zones.iter().find(|z| z.uid == uid).map(|z| vec2(z.x as f32 * ts, z.y as f32 * ts)),
            _ => None,
        }
    }

    /// Turns `s` (a placed thing or scenery) to `degrees` in all, as one step of the history. A
    /// prop that turns freely takes any angle (the nearest quarter its facing, the rest its
    /// `angle`); one that keeps to the quarters, and a character, only quarter turns. Returns it
    /// as it is now (scenery is told by what it is).
    pub fn set_degrees(&mut self, s: Selection, degrees: i32) -> Result<Selection, String> {
        let what = self.describe_object(s);
        let free = self.turns_freely(s);
        let turns = match s {
            Selection::Entity(uid) => {
                let e = self.doc.as_ref().and_then(|d| d.map.entity(uid)).ok_or("it is gone from the map")?;
                match e.kind {
                    EntityKind::Item => return Err("Items lie as they are".into()),
                    EntityKind::Character => true,
                    EntityKind::Prop => self.prop_of_sel(s).is_some_and(|p| p.turns()),
                }
            }
            Selection::Scenery(_) => self.prop_of_sel(s).is_some_and(|p| p.turns()),
            _ => return Err("only placed things and scenery turn".into()),
        };
        if !turns {
            return Err("Only props with a 3D model or pictures from four sides turn".into());
        }
        if !free && degrees.rem_euclid(90) != 0 {
            return Err(format!("{what} keeps to quarter turns (0, 90, 180 or 270): a door, a seat, a bed, a wall piece, a counter turns no other way"));
        }
        let snap = self.snap_map().ok_or("no map is open")?;
        let doc = self.doc.as_mut().ok_or("no map is open")?;
        let now = match s {
            Selection::Entity(uid) => {
                if let Some(e) = doc.map.entities.iter_mut().find(|e| e.uid == uid) {
                    e.set_degrees(degrees);
                }
                s
            }
            Selection::Scenery(d) => {
                let mut new = d;
                new.set_degrees(degrees);
                match doc.map.decor.iter_mut().find(|x| **x == d) {
                    Some(x) => *x = new,
                    None => return Err("it is gone from the map".into()),
                }
                Selection::Scenery(new)
            }
            _ => s,
        };
        self.commit_map(*snap, &format!("Turn {what}"));
        Ok(now)
    }

    /// Turns `s` by `degrees` more (negative: back), as [`Self::set_degrees`].
    pub fn turn_by(&mut self, s: Selection, degrees: i32) -> Result<Selection, String> {
        let now = self.degrees_of(s).ok_or("Items lie as they are")?;
        self.set_degrees(s, now + degrees)
    }

    /// Puts `s` (a placed thing or scenery) with its feet at `feet` (world pixels, to the pixel),
    /// as one step of the history. Returns it as it is now.
    pub fn move_to(&mut self, s: Selection, feet: Vec2) -> Result<Selection, String> {
        let what = self.describe_object(s);
        let ts = self.ts();
        let snap = self.snap_map().ok_or("no map is open")?;
        let doc = self.doc.as_mut().ok_or("no map is open")?;
        let (mw, mh) = (doc.map.width as f32 * ts, doc.map.height as f32 * ts);
        if feet.x < 0.0 || feet.y < 0.0 || feet.x >= mw || feet.y > mh {
            return Err("that is outside the map".into());
        }
        let now = match s {
            Selection::Entity(uid) => {
                let e = doc.map.entities.iter_mut().find(|e| e.uid == uid).ok_or("it is gone from the map")?;
                (e.x, e.y) = (feet.x.round(), feet.y.round());
                s
            }
            Selection::Scenery(d) => {
                let new = Decor { x: feet.x.round() as i32, y: feet.y.round() as i32, ..d };
                let x = doc.map.decor.iter_mut().find(|x| **x == d).ok_or("it is gone from the map")?;
                *x = new;
                Selection::Scenery(new)
            }
            _ => return Err("only placed things and scenery are put by their feet (zones: map.move)".into()),
        };
        self.commit_map(*snap, &format!("Move {what}"));
        Ok(now)
    }
}


/// The tile beside thing `uid` of `map` the hero stands on to try its events: south of it first
/// (it is seen from there), then west, east, north, two south; one that can be stood on (no
/// blocked tile, nothing solid, nobody there), else its own.
pub fn beside(map: &rustpg_engine::map::Map, db: &rustpg_engine::defs::Database, uid: u32, ts: f32) -> Option<(i32, i32)> {
    use rustpg_engine::map::CollisionOverride;
    let e = map.entity(uid)?;
    let at = ((e.x / ts).floor() as i32, ((e.y - 0.5) / ts).floor() as i32);
    let mut solid = vec![false; (map.width * map.height) as usize];
    rustpg_engine::decor::mark_solid_tiles(map, db, &mut solid);
    let free = |t: (i32, i32)| {
        map.in_bounds(t.0, t.1)
            && map.collision_at(t.0 as u32, t.1 as u32) != CollisionOverride::Solid
            && !solid[(t.1 as u32 * map.width + t.0 as u32) as usize]
            && !map.entities.iter().any(|o| ((o.x / ts).floor() as i32, ((o.y - 0.5) / ts).floor() as i32) == t)
    };
    Some([(0, 1), (-1, 0), (1, 0), (0, -1), (0, 2)].into_iter().map(|d| (at.0 + d.0, at.1 + d.1)).find(|t| free(*t)).unwrap_or(at))
}

/// The ground cell at `p` (world pixels) for which `wet` holds, or the nearest one within a tile
/// (as the game finds the water a way is set on).
fn near_cell(p: Vec2, (w, h): (u32, u32), wet: impl Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    let c = rustpg_engine::ground::CELL as f32;
    let (ix, iy) = ((p.x / c).floor() as i32, (p.y / c).floor() as i32);
    let r = rustpg_engine::ground::CELLS as i32;
    let mut best: Option<(i32, (i32, i32))> = None;
    for y in (iy - r).max(0)..=(iy + r).min(h as i32 - 1) {
        for x in (ix - r).max(0)..=(ix + r).min(w as i32 - 1) {
            let d2 = (x - ix).pow(2) + (y - iy).pow(2);
            if d2 <= r * r && best.is_none_or(|(b, _)| d2 < b) && wet(x, y) {
                best = Some((d2, (x, y)));
            }
        }
    }
    best.map(|(_, xy)| xy)
}

/// A compass bearing in words: north, north-east, east…
pub fn compass_word(deg: f32) -> &'static str {
    const WORDS: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    WORDS[((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

#[cfg(test)]
mod map_tests {
    use crate::Workspace;

    /// Adding a zone is named after its kind in the history, with the right article.
    #[test]
    fn zone_steps_are_named_after_their_kind() {
        use rustpg_engine::map::ZoneKind;
        let names: Vec<String> = [
            ZoneKind::Spawn,
            ZoneKind::Trigger,
            ZoneKind::Transition { target_map: "m".into(), target_zone: "z".into() },
            ZoneKind::FishingSpot { rod: String::new() },
            ZoneKind::Ambience { sound: String::new(), volume: 1.0, fade: 1.0 },
        ]
        .iter()
        .map(super::zone_step_name)
        .collect();
        assert_eq!(names, ["Add a spawn zone", "Add a trigger zone", "Add a map transition zone", "Add a fishing spot", "Add an ambience zone"]);
    }

    /// *Try it* in a definition's tab finds a placed one of it, with a tile beside it.
    #[test]
    fn a_definitions_events_are_tried_for_a_placed_one_of_it() {
        use rustpg_engine::entity::EntityKind;
        let dir = std::env::temp_dir().join(format!("rustpg-placed-one-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let id = ws.make_def(rustpg_engine::refactor::RefKind::Character, "Hen", None).unwrap();
        ws.history_frame(None);
        assert!(ws.placed_one(EntityKind::Character, &id).is_none(), "not placed yet");
        // (Placed nowhere: tried for a stand-in beside the hero where the game starts.)
        let start = ws.project.config.start_map.clone();
        let spawn = ws.spawns_of(&start).into_iter().find(|s| s.name == ws.project.config.start_spawn).expect("a new project starts at a spawn");
        assert_eq!(ws.start_tile(), Some((start, (spawn.x as i32, spawn.y as i32))));
        ws.create_map("yard", 12, 10, None).unwrap();
        let ts = ws.ts();
        let uid = ws.place_entity(EntityKind::Character, &id, gfx::math::vec2(5.5 * ts, 4.0 * ts)).unwrap();
        ws.save_all().unwrap();
        let (map, at, tile) = ws.placed_one(EntityKind::Character, &id).expect("placed on yard");
        assert_eq!((map.as_str(), at), ("yard", uid));
        assert_eq!(tile, (5, 4), "south of it, where nothing stands: {tile:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A map deleted: never the start map; one that is led to only with `force`, saying where;
    /// its file gone as one step (Undo writes it back, Redo takes it again) with a copy kept.
    #[test]
    fn a_map_is_deleted_as_a_step_unless_it_starts_the_game_or_is_led_to() {
        use rustpg_engine::map::ZoneKind;
        let dir = std::env::temp_dir().join(format!("rustpg-delmap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.create_map("cave", 10, 8, None).unwrap();
        ws.create_map("loft", 6, 6, None).unwrap();
        // The start map leads to the cave; a zone of the cave leading to itself doesn't count.
        ws.open_map("start");
        ws.add_zone(ZoneKind::Transition { target_map: "cave".into(), target_zone: "in".into() }, (1, 1, 1, 2)).unwrap();
        ws.open_map("cave");
        ws.add_zone(ZoneKind::Transition { target_map: "cave".into(), target_zone: "back".into() }, (2, 2, 1, 1)).unwrap();
        ws.save_all().unwrap();
        ws.history_frame(None);
        assert!(ws.run_line("map.delete_map start force").unwrap_err().contains("start map"));
        assert!(ws.delete_map("nowhere", false).unwrap_err().contains("not a map"));
        let uses = ws.map_usages("cave");
        assert_eq!(uses.len(), 1, "{:?}", uses.iter().map(|e| e.target.describe()).collect::<Vec<_>>());
        let refused = ws.delete_map("cave", false).unwrap_err();
        assert!(refused.contains("used in 1 place") && refused.contains("on start") && refused.contains("force"), "{refused}");
        // The title screen's background names the loft: a use too.
        ws.project.config.title.background = rustpg_engine::menus::TitleBackground::Map { map: "loft".into(), at: None, hour: None, drift: true };
        assert!(ws.map_usages("loft").iter().any(|e| e.detail.contains("title screen")));
        ws.project.config.title.background = Default::default();
        ws.history_frame(None);
        // Deleted anyway: one step; its file gone, kept aside, no longer open or listed.
        let steps = ws.timeline.done.len();
        let path = ws.project.map_path("cave");
        let bytes = std::fs::read(&path).unwrap();
        let said = ws.run_line("map.delete_map cave force").unwrap();
        ws.history_frame(None);
        assert!(said.contains("Deleted the map cave") && said.contains("leads nowhere"), "{said}");
        assert_eq!(ws.timeline.done.len(), steps + 1);
        assert!(!path.exists() && !ws.maps.iter().any(|m| m == "cave"));
        assert!(ws.open_maps().iter().all(|d| d.map.name != "cave"));
        let kept: Vec<_> = std::fs::read_dir(dir.join("editor/backup")).unwrap().flatten().map(|e| e.path().join("maps/cave.map")).collect();
        assert!(kept.iter().any(|k| std::fs::read(k).ok().as_ref() == Some(&bytes)), "a copy is kept: {kept:?}");
        // Undone: the file as it was, listed again; redone: gone again.
        ws.undo().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(ws.maps.iter().any(|m| m == "cave"));
        ws.open_map("cave");
        assert_eq!(ws.doc.as_ref().map(|d| d.map.name.as_str()), Some("cave"));
        ws.redo().unwrap();
        assert!(!path.exists() && !ws.maps.iter().any(|m| m == "cave") && ws.open_maps().iter().all(|d| d.map.name != "cave"));
        // Nothing leads to the loft: deleted without the word.
        assert!(ws.delete_map("loft", false).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_map_is_made_with_its_ground_and_resized_as_a_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-newmap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        // A name that is no file name, one that is taken, a size that is none: refused.
        assert!(ws.create_map("my forest", 20, 15, None).unwrap_err().contains("letters"));
        assert!(ws.create_map("start", 20, 15, None).unwrap_err().contains("exists"));
        assert!(ws.create_map("forest", 0, 15, None).unwrap_err().contains("size"));
        assert!(ws.create_map("forest", 20, 15, Some("no_such_ground")).unwrap_err().contains("not a ground material"));
        // Made: its file is there, it is the map being worked on, the one before stays open.
        ws.open_map("start");
        let said = ws.create_map("forest", 20, 15, None).unwrap();
        assert!(said.contains("forest (20 x 15 tiles)"), "{said}");
        assert!(ws.maps.iter().any(|m| m == "forest"));
        assert_eq!(ws.doc.as_ref().map(|d| (d.map.name.as_str(), d.map.width, d.map.height, d.is_dirty())), Some(("forest", 20, 15, false)));
        assert_eq!(ws.open_maps().len(), 2);
        assert!(ws.project.load_map("forest").is_ok(), "the map's file was written");
        // Resized: one step, undone as one.
        ws.history_frame(None);
        let steps = ws.timeline.done.len();
        let said = ws.resize_map(8, 6).unwrap();
        assert!(said.contains("20 x 15 tiles became 8 x 6"), "{said}");
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1);
        assert_eq!(ws.doc.as_ref().map(|d| (d.map.width, d.map.height)), Some((8, 6)));
        ws.run("edit.undo", &[]).unwrap();
        assert_eq!(ws.doc.as_ref().map(|d| (d.map.width, d.map.height)), Some((20, 15)));
        // The same size again is no step; the commands do the same.
        assert!(ws.resize_map(20, 15).unwrap().contains("already"));
        assert!(ws.resize_map(0, 4).is_err());
        let said = ws.run_line("map.new cellar 8 6").unwrap();
        assert!(said.contains("cellar (8 x 6 tiles)"), "{said}");
        assert!(ws.run_line("map.new cellar").unwrap_err().contains("exists"));
        assert!(ws.run_line("map.new attic wide 6").unwrap_err().contains("isn't a number"));
        ws.run_line("map.resize 10 7").unwrap();
        assert_eq!(ws.doc.as_ref().map(|d| (d.map.name.as_str(), d.map.width, d.map.height)), Some(("cellar", 10, 7)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `map.water_way` sets one way a body of water: another on the same body replaces it, one on
    /// another body stands beside it, `auto` takes it away; each is a step undone whole, and there
    /// is no way where there is no water.
    #[test]
    fn a_body_of_water_has_one_way() {
        use gfx::math::vec2;
        use rustpg_engine::ground::{MaterialDef, WaterLook};
        use rustpg_engine::map::WaterFlow;
        let dir = std::env::temp_dir().join(format!("rustpg-water-way-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let water = MaterialDef { water: Some(WaterLook::default()), ..MaterialDef::fresh("water") };
        ws.project.db.materials.extend([MaterialDef::fresh("grass"), water]);
        ws.project.db.reindex();
        ws.open_map("start");
        ws.run_line("map.paint_rect grass 0 0 30 30").unwrap();
        // A brook along column 5 and a pond apart from it.
        ws.run_line("map.paint_rect water 5 0 2 30").unwrap();
        ws.run_line("map.paint_rect water 15 10 4 4").unwrap();
        ws.history_frame(None);
        let ts = ws.ts();
        let ways = |ws: &Workspace| ws.doc.as_ref().unwrap().map.water_ways.clone();
        assert_eq!(ws.water_way_at(vec2(5.5 * ts, 3.5 * ts)), Some(None), "its own way");
        assert_eq!(ws.water_way_at(vec2(10.5 * ts, 3.5 * ts)), None, "no water");
        assert!(ws.run_line("map.water_way 10 3 south").unwrap_err().contains("no water"));
        assert!(ws.run_line("map.water_way 5 3 uphill").unwrap_err().contains("no way"));
        let steps = ws.timeline.done.len();
        let said = ws.run_line("map.water_way 5 3 south").unwrap();
        assert!(said.contains("180 degrees (south)"), "{said}");
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1, "one step");
        // Set again further down the same brook: it replaces the first.
        ws.run_line("map.water_way 6 25 170").unwrap();
        ws.history_frame(None);
        assert_eq!(ways(&ws).len(), 1);
        assert_eq!(ws.water_way_at(vec2(5.5 * ts, 1.5 * ts)), Some(Some(WaterFlow::Toward(170.0))));
        // Half a tile off the water still finds it (the nearest water within a tile).
        ws.run_line("map.water_way 14.6 11 still").unwrap();
        ws.history_frame(None);
        assert_eq!(ways(&ws).len(), 2);
        assert_eq!(ws.water_way_at(vec2(17.5 * ts, 13.5 * ts)), Some(Some(WaterFlow::Still)));
        assert!(ws.run_line("map.water_way 16 12 still").unwrap().contains("Nothing changed"));
        // Auto takes the brook's way away; undone, it is back.
        ws.run_line("map.water_way 5 10 auto").unwrap();
        ws.history_frame(None);
        assert_eq!(ways(&ws).len(), 1);
        assert_eq!(ws.water_way_at(vec2(5.5 * ts, 1.5 * ts)), Some(None));
        ws.run("edit.undo", &[]).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.water_way_at(vec2(5.5 * ts, 1.5 * ts)), Some(Some(WaterFlow::Toward(170.0))));
        // Saved and read back.
        ws.run("file.save_all", &[]).unwrap();
        assert_eq!(ws.project.load_map("start").unwrap().water_ways, ways(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `map.circle` fills the cells of its disc and nothing else, as one step undone and redone
    /// whole; `map.ellipse` with a ring leaves its middle; `map.smooth` rounds a square's corner
    /// as a step of its own; the Terrain tool's circle snaps to tiles.
    #[test]
    fn circles_ellipses_and_smoothing_are_steps_of_the_ground() {
        use super::Brush;
        use gfx::math::vec2;
        use rustpg_engine::ground::{MaterialDef, CELL};
        let dir = std::env::temp_dir().join(format!("rustpg-round-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.materials.extend([MaterialDef::fresh("grass"), MaterialDef::fresh("water"), MaterialDef::fresh("path")]);
        ws.project.db.reindex();
        ws.open_map("start");
        ws.run_line("map.paint_rect grass 0 0 30 30").unwrap();
        ws.history_frame(None);
        let ts = ws.ts();
        let (water, grass) = (ws.ground_value("water").unwrap(), ws.ground_value("grass").unwrap());
        let ground = |ws: &Workspace| ws.doc.as_ref().unwrap().map.ground.clone();
        // (Cell by cell: chunks are kept apart or of one value, with their edit counters.)
        let same = |a: &rustpg_engine::ground::Ground, b: &rustpg_engine::ground::Ground| a.size() == b.size() && (0..a.size().1 as i32).all(|y| (0..a.size().0 as i32).all(|x| a.get(x, y) == b.get(x, y)));
        let before = ground(&ws);
        // A circle of radius 4 tiles round the middle of tile 10, 10.
        let steps = ws.timeline.done.len();
        let said = ws.run_line("map.circle water 10 10 4").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1, "one step");
        let (cx, cy, r) = (10.5 * ts, 10.5 * ts, 4.0 * ts);
        let after = ground(&ws);
        let (w, h) = after.size();
        let mut disc = 0;
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let (px, py) = ((x as f32 + 0.5) * CELL as f32, (y as f32 + 0.5) * CELL as f32);
                let inside = (px - cx).powi(2) + (py - cy).powi(2) <= r * r;
                assert_eq!(after.get(x, y), if inside { water } else { before.get(x, y) }, "cell {x},{y}");
                disc += inside as usize;
            }
        }
        assert!(said.contains(&format!("Painted {disc} cells")), "{said}");
        ws.run("edit.undo", &[]).unwrap();
        assert!(same(&ground(&ws), &before), "undone whole");
        ws.run("edit.redo", &[]).unwrap();
        assert!(same(&ground(&ws), &after), "redone whole");
        // A ring round it, a tile wide: the water inside stays, the path runs round.
        ws.run_line("map.ellipse path 10 10 6 4 ring 1").unwrap();
        let path = ws.ground_value("path").unwrap();
        let g = ground(&ws);
        let cell = |tx: f32, ty: f32| ((tx * ts / CELL as f32) as i32, (ty * ts / CELL as f32) as i32);
        let at = |g: &rustpg_engine::ground::Ground, t: (f32, f32)| g.get(cell(t.0, t.1).0, cell(t.0, t.1).1);
        assert_eq!(at(&g, (10.5, 10.5)), water);
        assert_eq!(at(&g, (16.5, 10.5)), path, "on the ellipse's end, 6 tiles to the right");
        assert_eq!(at(&g, (10.5, 6.5)), path, "on its top, 4 tiles up");
        assert!(ws.run_line("map.ellipse path 10 10 0 4").is_err() && ws.run_line("map.circle path 10 10 2 hoop").is_err());
        // A square of water smoothed at its corner: the corner's cell is grass again, one step.
        ws.run_line("map.paint_rect water 20 20 4 4").unwrap();
        ws.history_frame(None);
        let corner = cell(20.0, 20.0);
        assert_eq!(ground(&ws).get(corner.0, corner.1), water);
        let steps = ws.timeline.done.len();
        let said = ws.run_line("map.smooth 20 20 1").unwrap();
        ws.history_frame(None);
        assert!(said.starts_with("Rounded"), "{said}");
        assert_eq!(ground(&ws).get(corner.0, corner.1), grass);
        assert_eq!(ws.timeline.done.len(), steps + 1);
        ws.run("edit.undo", &[]).unwrap();
        assert_eq!(ground(&ws).get(corner.0, corner.1), water);
        assert!(ws.run_line("map.smooth 5 25 1").unwrap().contains("Nothing changed"));
        // The tool's drag: snapped to tiles, the middle on a tile's corner or middle, the radius in half tiles.
        let snap = Brush { size: 16.0, square: false, snap: true };
        let (m, r) = snap.ellipse(vec2(3.3 * ts, 3.6 * ts), vec2(6.2 * ts, 3.6 * ts), true);
        assert_eq!((m, r), (vec2(3.5 * ts, 3.5 * ts), vec2(2.5 * ts, 2.5 * ts)));
        let (_, r) = snap.ellipse(vec2(3.5 * ts, 3.5 * ts), vec2(6.6 * ts, 4.4 * ts), false);
        assert_eq!(r, vec2(3.0 * ts, 1.0 * ts));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn placing_says_what_and_where_and_scenery_offers_make_interactive() {
        use rustpg_engine::defs::{PropDef, PropState, TextureRef};
        use rustpg_engine::entity::EntityKind;
        let dir = std::env::temp_dir().join(format!("rustpg-placing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // A sign (nothing of its own: scenery), a lever and a lamp (a state besides the first: things).
        let sign = PropDef { name: "Sign".into(), ..PropDef::fresh("sign") };
        let lever = PropDef { name: "Lever".into(), default_state: "off".into(), states: vec![PropState { name: "on".into(), texture: TextureRef::default(), solid: false, light: None, model: String::new(), hours: None }], ..PropDef::fresh("lever") };
        ws.project.db.props.extend([sign, lever]);
        ws.project.db.reindex();
        ws.history_frame(None);
        assert!(!ws.prop_acts("sign") && ws.prop_acts("lever"), "one state besides the first is enough to switch");
        // A prop that says it is a thing to use is one, with nothing else of its own.
        ws.project.db.props.push(PropDef { name: "Notice".into(), interactive: true, ..PropDef::fresh("notice") });
        ws.project.db.reindex();
        assert!(ws.prop_acts("notice"), "interactive: placed as a thing");
        let ts = ws.ts();
        // Scenery: said where, with *Make interactive* offered beside the message.
        let d = ws.place_scenery("sign", gfx::math::vec2(6.5 * ts, 7.0 * ts), None, false, 0).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.status.0, "Placed Sign at 6, 6 as scenery. Make interactive");
        assert_eq!(ws.status_offer(), Some(&super::Offer::Interactive("start".into(), d)));
        let (map, uid) = ws.take_offer().unwrap();
        ws.history_frame(None);
        assert_eq!(map, "start");
        let doc = ws.doc.as_ref().unwrap();
        assert!(doc.map.decor.is_empty() && doc.map.entity(uid).is_some_and(|e| e.def == "sign"), "the same sign, now a thing of the map");
        assert!(ws.status.0.contains("is interactive"), "{}", ws.status.0);
        assert!(ws.status_offer().is_none() && ws.take_offer().is_err(), "offered once");
        // Another message takes the offer away with it.
        ws.place_scenery("sign", gfx::math::vec2(9.5 * ts, 7.0 * ts), None, false, 0).unwrap();
        ws.set_status("Something else");
        assert!(ws.status_offer().is_none());
        // A thing placed says what and where too.
        ws.place_entity(EntityKind::Prop, "lever", gfx::math::vec2(3.5 * ts, 4.0 * ts)).unwrap();
        assert_eq!(ws.status.0, "Placed Lever at 3, 3");
        // Scenery in another state becomes a thing in that state.
        let mut d = ws.place_scenery("sign", gfx::math::vec2(2.5 * ts, 9.0 * ts), None, false, 0).unwrap();
        ws.history_frame(None);
        let slot = ws.doc.as_mut().unwrap().map.decor_slot("lever");
        let old = d;
        d.def = slot;
        d.state = 1;
        assert!(ws.set_scenery(old, d));
        let uid = ws.make_interactive(d).unwrap();
        assert_eq!(ws.doc.as_ref().unwrap().map.entity(uid).map(|e| e.state.as_str()), Some("on"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_region_is_copied_with_its_ground_and_pasted_as_one_step() {
        use crate::workspace::Selection;
        use rustpg_engine::entity::{EntityInstance, EntityKind};
        use rustpg_engine::map::CollisionOverride;
        let dir = std::env::temp_dir().join(format!("rustpg-region-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.materials.push(rustpg_engine::ground::MaterialDef { id: "stone".into(), name: "Stone".into(), ..Default::default() });
        ws.project.db.reindex();
        ws.open_map("start");
        ws.history_frame(None);
        // A 3 x 3 patch of stone at tiles 2..5, a blocked tile in it, a named barrel on it.
        let stone = ws.ground_value("stone").unwrap();
        let ts = ws.ts();
        let doc = ws.doc.as_mut().unwrap();
        doc.map.ground.paint_rect((2.0 * ts, 2.0 * ts), (5.0 * ts - 0.1, 5.0 * ts - 0.1), stone);
        doc.map.set_collision(3, 3, CollisionOverride::Solid);
        let uid = doc.map.alloc_uid();
        let mut barrel = EntityInstance::new(uid, EntityKind::Prop, "barrel", 3.5 * ts, 3.9 * ts);
        barrel.name = "barrel".into();
        doc.map.entities.push(barrel);
        let at = |x: f32, y: f32| gfx::math::vec2((x + 0.5) * ts, (y + 0.5) * ts);
        assert_eq!(ws.ground_at(at(4.0, 4.0)).as_deref(), Some("stone"));
        // Copied as a region; single things are still copied without ground.
        let clip = ws.copy_objects(&[Selection::Region((2, 2, 3, 3))]).unwrap();
        assert_eq!((clip.region_size(), clip.len()), (Some((3, 3)), 1));
        assert!(ws.copy_objects(&[Selection::Entity(uid)]).unwrap().region_size().is_none());
        // Pasted with its north-west tile on 10, 10: the ground, the blocked tile, the barrel
        // under a name of its own; the region where it landed is what is selected.
        ws.history_frame(None);
        let steps = ws.timeline.done.len();
        let made = ws.paste_objects(&clip, (10, 10));
        assert_eq!(made, [Selection::Region((10, 10, 3, 3))]);
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1, "one step");
        assert_eq!(ws.ground_at(at(10.0, 10.0)).as_deref(), Some("stone"));
        assert_eq!(ws.ground_at(at(12.0, 12.0)).as_deref(), Some("stone"));
        assert_eq!(ws.ground_at(at(13.0, 13.0)), None, "only the region");
        let map = &ws.doc.as_ref().unwrap().map;
        assert_eq!(map.collision_at(11, 11), CollisionOverride::Solid);
        assert!(map.entities.iter().any(|e| e.def == "barrel" && e.name == "barrel_2" && (e.x / ts) as i32 == 11), "{:?}", map.entities.iter().map(|e| (&e.def, &e.name, e.x, e.y)).collect::<Vec<_>>());
        // Undone in one step: all of it gone.
        ws.run("edit.undo", &[]).unwrap();
        assert_eq!(ws.ground_at(at(10.0, 10.0)), None);
        let map = &ws.doc.as_ref().unwrap().map;
        assert!(map.collision_at(11, 11) != CollisionOverride::Solid && !map.entities.iter().any(|e| e.name == "barrel_2"));
        // Pasted over the map's edge: what fits.
        assert_eq!(ws.paste_objects(&clip, (38, 28)), [Selection::Region((38, 28, 2, 2))]);
        assert!(ws.paste_objects(&clip, (60, 60)).is_empty());
        // Deleting a region empties it (cut = copy, then this), one step.
        ws.history_frame(None);
        let steps = ws.timeline.done.len();
        assert_eq!(ws.delete_objects(&[Selection::Region((2, 2, 3, 3))]), 1);
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1);
        assert_eq!(ws.ground_at(at(3.0, 3.0)), None);
        assert!(!ws.doc.as_ref().unwrap().map.entities.iter().any(|e| e.uid == uid));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Props placed freely (0.42): placed, put and turned by any angle, each a step of the
    /// history; what keeps the grid keeps to quarter turns; a structure keeps the angles.
    #[test]
    fn props_are_placed_put_and_turned_freely_each_a_step() {
        use crate::workspace::Selection;
        use gfx::math::vec2;
        use rustpg_engine::defs::PropDef;
        use rustpg_engine::entity::EntityKind;
        let dir = std::env::temp_dir().join(format!("rustpg-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // A shelf (a model, nothing of a grid: turns freely), a wall piece (its own snap grid:
        // keeps the quarters) and a chest to open (a thing, turns freely too).
        let shelf = PropDef { name: "Shelf".into(), model: "shelf.glb".into(), hitbox: [60.0, 14.0], ..PropDef::fresh("shelf") };
        let panel = PropDef { name: "Panel".into(), model: "panel.glb".into(), hitbox: [32.0, 8.0], snap: 32, ..PropDef::fresh("panel") };
        let chest = PropDef { name: "Chest".into(), model: "chest.glb".into(), hitbox: [28.0, 16.0], interactive: true, ..PropDef::fresh("chest") };
        ws.project.db.props.extend([shelf, panel, chest]);
        ws.project.db.reindex();
        assert!(ws.project.db.prop("shelf").unwrap().turns_freely() && !ws.project.db.prop("panel").unwrap().turns_freely());
        ws.open_map("start");
        ws.history_frame(None);
        let ts = ws.ts();
        // Placed free, off the grid, turned 30 degrees: kept to the pixel and the degree.
        let at = vec2(5.0 * ts + 7.0, 4.0 * ts + 3.0);
        assert_eq!(ws.snap_feet(EntityKind::Prop, "shelf", at, super::Snap::Own), at, "a free prop: to the pixel");
        assert_eq!(ws.snap_feet(EntityKind::Prop, "shelf", at, super::Snap::Tiles).y, 5.0 * ts - rustpg_engine::grid::FEET_INSET, "Ctrl: on the tile");
        assert_eq!(ws.snap_feet(EntityKind::Prop, "shelf", at, super::Snap::Half), vec2(5.0 * ts, 4.0 * ts - rustpg_engine::grid::FEET_INSET), "Ctrl+Shift: on half tiles");
        assert_eq!(ws.snap_feet(EntityKind::Prop, "panel", at, super::Snap::Own).y, 5.0 * ts - rustpg_engine::grid::FEET_INSET, "what keeps the grid: on tiles");
        let d = ws.place_scenery_angled("shelf", at, None, false, 0, 30).unwrap();
        ws.history_frame(None);
        assert_eq!((d.x, d.y, d.degrees()), (167, 131, 30));
        let steps = ws.timeline.done.len();
        // Put somewhere else by its feet, then turned on: one step each.
        let s = ws.move_to(Selection::Scenery(d), vec2(200.4, 150.6)).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.feet_of(s), Some(vec2(200.0, 151.0)));
        let s = ws.turn_by(s, 15).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.degrees_of(s), Some(45));
        let s = ws.turn_by(s, 1).unwrap();
        ws.history_frame(None);
        let Selection::Scenery(now) = s else { panic!() };
        assert_eq!((now.degrees(), now.turn(), now.angle), (46, 1, -44), "past 45 the nearest quarter is the next one");
        assert_eq!(ws.timeline.done.len(), steps + 3);
        ws.run("edit.undo", &[]).unwrap();
        assert_eq!(ws.doc.as_ref().unwrap().map.decor[0].degrees(), 45, "one degree undone");
        ws.run("edit.undo", &[]).unwrap();
        ws.run("edit.undo", &[]).unwrap();
        let back = ws.doc.as_ref().unwrap().map.decor[0];
        assert_eq!((back.x, back.y, back.degrees()), (167, 131, 30), "where it was placed");
        ws.run("edit.redo", &[]).unwrap();
        assert_eq!((ws.doc.as_ref().unwrap().map.decor[0].x, ws.doc.as_ref().unwrap().map.decor[0].y), (200, 151));
        // What keeps the grid turns by quarters only.
        let p = ws.place_scenery("panel", vec2(3.5 * ts, 3.0 * ts), None, false, 0).unwrap();
        ws.history_frame(None);
        assert!(ws.set_degrees(Selection::Scenery(p), 30).unwrap_err().contains("quarter turns"));
        assert_eq!(ws.set_degrees(Selection::Scenery(p), 90).map(|s| ws.degrees_of(s)), Ok(Some(90)));
        ws.history_frame(None);
        // A thing (the chest): placed free and turned, made scenery and back, the angle kept.
        let uid = ws.place_entity_angled(EntityKind::Prop, "chest", vec2(8.0 * ts + 5.0, 9.0 * ts), super::Snap::Own, 0, -20).unwrap();
        ws.history_frame(None);
        let e = ws.doc.as_ref().unwrap().map.entity(uid).unwrap().clone();
        assert_eq!((e.x, e.y, e.degrees()), (8.0 * ts + 5.0, 9.0 * ts, 340));
        let sc = ws.make_scenery(uid).unwrap();
        ws.history_frame(None);
        assert_eq!(sc.degrees(), 340);
        let uid = ws.make_interactive(sc).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.doc.as_ref().unwrap().map.entity(uid).unwrap().degrees(), 340);
        // Saved as a structure and placed again: the same angles.
        let id = ws.save_as_structure((0, 0, 12, 12), "Corner", false).unwrap();
        ws.history_frame(None);
        let def = ws.project.db.structure(&id).unwrap().clone();
        let mut degrees: Vec<i32> = def.decor.iter().map(|d| d.degrees()).collect();
        degrees.sort();
        assert_eq!(degrees, [30, 90], "the shelf and the panel");
        assert_eq!(def.entities.iter().map(|e| e.degrees()).collect::<Vec<_>>(), [340]);
        ws.create_map("other", 20, 20, None).unwrap();
        ws.open_map("other");
        ws.history_frame(None);
        ws.place_structure(&id, (10, 10)).unwrap();
        ws.history_frame(None);
        let map = &ws.doc.as_ref().unwrap().map;
        let mut placed: Vec<i32> = map.decor.iter().map(|d| d.degrees()).collect();
        placed.sort();
        assert_eq!(placed, [30, 90]);
        assert_eq!(map.entities.iter().map(|e| e.degrees()).collect::<Vec<_>>(), [340]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
