//! Changing maps: where the hero arrives ([`Arrival`]), the fade round it ([`Fade`]), the map taken from the cache or read
//! ([`Game::take_map`]), entered ([`Game::enter_map`]) and left ([`Game::transition`]).

use super::*;

/// A map change under way, and the maps kept from the ones before.
pub(super) struct MapChange {
    /// The screen fading out before the change, or in after it.
    pub(super) fade: Fade,
    /// The next map, read beside the frame while the screen fades out (`mapread.rs`).
    pub(super) read: Option<super::mapread::MapRead>,
    /// The tile grids made with the map read beside the frame, for entering it.
    pub(super) grids: Option<(String, crate::ground::TileGrids)>,
    /// The map ahead made ready during the fade-out that leads there (`arrival.rs`).
    pub(super) prep: Option<super::arrival::ArrivalPrep>,
    /// The maps left last, the newest first ([`MAP_CACHE`]).
    pub(super) cache: std::collections::VecDeque<crate::map::Map>,
    /// The map entered in the last update lets go of the models the maps left behind in the next
    /// (`needs.rs`, `Game::let_go_of_left_maps`).
    pub(super) let_go_due: bool,
    /// How much of the sign on a long map change's black shows, 0..1 (`loadsign.rs`).
    pub(super) sign: f32,
    /// Seconds every map change's black lasts at least (`RUSTPG_ARRIVAL_HOLD`, [`Game::hold_arrival`]).
    pub(super) hold: f32,
}

impl MapChange {
    pub(super) fn new() -> MapChange {
        MapChange {
            fade: Fade::In { t: FADE_TIME },
            read: None,
            grids: None,
            prep: None,
            cache: VecDeque::new(),
            let_go_due: false,
            sign: 0.0,
            hold: super::Game::arrival_hold_from_env(),
        }
    }
}

/// How many recently left maps are kept in memory.
const MAP_CACHE: usize = 4;

pub(super) const FADE_TIME: f32 = 0.25;

#[derive(Clone, Debug)]
pub enum Arrival {
    Spawn(String),
    /// Next to the named zone (the far end of a map transition).
    Beside(String),
    Pos(Vec2),
    Edge { edge: Edge, pos: Vec2, link: EdgeLink },
}

pub(super) enum Fade {
    None,
    Out { t: f32, map: String, arrival: Arrival },
    In { t: f32 },
}

impl Game {
    /// A frame of the fade-out before a map change: the map ahead made ready a step a frame
    /// meanwhile; the screen stays black a little longer when that isn't done at the black point
    /// (`arrival::ARRIVAL_WAIT`), then the map is changed.
    pub(super) fn fade_out(&mut self, dt: f32) {
        let hold = self.map_change.hold;
        let Fade::Out { t, .. } = &mut self.map_change.fade else { return };
        *t += dt;
        // (A hold asked for keeps the black at least that long: `loadsign.rs`.)
        let (black, held, late) = (*t >= FADE_TIME, *t < FADE_TIME + hold, *t >= FADE_TIME + arrival::ARRIVAL_WAIT.max(hold));
        // (A frame that made a step doesn't change the map too: the two would make one long frame.)
        let stepped = !self.arrival_ready() && !late;
        if stepped {
            self.prepare_arrival();
        }
        self.update_loading_sign(dt);
        if black && !held && ((self.arrival_ready() && !stepped) || late) {
            if let Fade::Out { map, arrival, .. } = std::mem::replace(&mut self.map_change.fade, Fade::In { t: FADE_TIME }) {
                self.finish_transition(map, arrival);
            }
        }
    }

    /// How black the fade makes the screen now (0..1).
    pub(super) fn fade_cover(&self) -> f32 {
        match &self.map_change.fade {
            Fade::None => 0.0,
            Fade::Out { t, .. } => (t / FADE_TIME).min(1.0),
            Fade::In { t } => (t / FADE_TIME).max(0.0),
        }
    }

    fn take_map(&mut self, name: &str) -> Result<Map> {
        if let Some(i) = self.map_change.cache.iter().position(|m| m.name == name) {
            return Ok(self.map_change.cache.remove(i).unwrap());
        }
        // (Read while the screen faded out; one read for another map is let go.)
        if let Some(read) = self.map_change.read.take().filter(|r| r.name() == name) {
            let (map, grids) = read.take()?;
            self.map_change.grids = Some((name.to_string(), grids));
            return Ok(map);
        }
        self.project.load_map(name)
    }

    /// The map's *Map enter* triggers that run once and whose conditions hold now are recorded as
    /// run, without running them (a start with a cut-scene instead of them).
    pub(super) fn map_enter_once_counted(&mut self) {
        let name = self.loaded.map.name.clone();
        let triggers = self.loaded.map.triggers.clone();
        for (i, t) in triggers.iter().enumerate() {
            if t.once && matches!(t.on, crate::events::TriggerOn::MapEnter) && conditions_met(self, &t.conditions, &ActionCtx::default()) {
                self.world.story.fired.insert(format!("{name}/map/{i}"));
            }
        }
    }

    pub(super) fn enter_map(&mut self, map: Map, arrival: Arrival) {
        let watch = crate::perf::Watch::start();
        let mut parts = crate::perf::Watch::start();
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        // What it shows loaded side by side first (the rest of the models arrive beside the frame).
        let mut needs = needs::Needs::default();
        needs.map(&self.project.db, &map);
        if let Some(a) = self.player_appearance() {
            needs.look(&self.project.db, &a, &self.world.hero.equipment);
        }
        let needs = needs.into_list();
        self.assets.models.place(&needs);
        self.assets.models.need(&needs);
        part(&mut parts, "enter_needs");
        self.enter_map_now(map, arrival);
        // (The models the maps left behind are let go of in the next update: 4 to 10 ms of a
        // debug build, kept out of the frame that enters it.)
        self.map_change.let_go_due = true;
        self.prepare_view();
        if crate::perf::on() {
            let name = self.loaded.map.name.clone();
            crate::perf::step("map", "enter", watch.total(), &format!("map={name} entities={}", self.loaded.entities.len()));
            self.perf_memory(&format!("map:{name}"));
            self.perf.borrow_mut().load.entered = Some((name, crate::perf::since_start_ms(), 0, 0.0, 0));
        }
    }

    fn enter_map_now(&mut self, mut map: Map, arrival: Arrival) {
        let mut leaving = crate::perf::Watch::start();
        // (Leaving the map ends a fight: those who fought stay behind, the party gets up and is
        // let go as when a fight ends; its events belong to the map left.)
        self.wind_down();
        self.dying_settled();
        // (For the map_enter hook: "" after loading or a new game, which clear it.)
        let from = self.loaded.map.name.clone();
        // The corpses of the map left go, their loot left on its ground (`corpses.rs`).
        if !from.is_empty() && from != map.name {
            self.corpses_left_behind(&from);
        }
        self.clear_routes();
        self.reset_camera();
        // Doors characters opened on the old map close behind them.
        self.close_npc_doors_now();
        // Furniture the player placed here joins the map's props (containers, states, locks).
        map.entities.extend(self.furniture_instances(&map.name));
        // Off any furniture (it belongs to the old map); pictures belong to the event before.
        self.furniture.seat = None;
        self.windows.image = None;
        // A loot window left open shows a container of the old map: its uid is another thing's here; so are the merchant's of
        // an open shop, the station's of a workbench, a lock's of its menu, a foe's who concentrates on a spell.
        self.inv.leave_container();
        self.shop = Default::default();
        self.crafting = Default::default();
        self.locks.leave_map();
        self.pockets = Default::default();
        self.skills.npc_concentration.clear();
        // (Lasting areas end with the map: a wall's tiles and pieces are taken off it, or it comes back from the cache with them.)
        self.end_areas_here();
        // (A leap under way would walk on to its goal's tile on the next map.)
        self.chasms.leap = None;
        self.juice.forget_numbers();
        // Patrolling characters continue where they were when the player comes back.
        self.persist_patrols();
        let ts = self.ts();
        // (`RUSTPG_PERF`: the parts of entering, `[perf] map step=enter_PART`.)
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        part(&mut leaving, "enter_leave");
        let mut watch = crate::perf::Watch::start();
        // Tiles painted solid in the collision layer; the painted ground adds tiles with half
        // their cells blocked (for planning), decorations what they cover (occupancy).
        // (Made beside the frame with the map when it was read there.)
        let grids = self.map_change.grids.take().filter(|(name, _)| *name == map.name).map(|(_, g)| g).unwrap_or_else(|| crate::ground::TileGrids::of(&map, &self.project.db.materials));
        let crate::ground::TileGrids { solid, shot, walls, table: materials, chasms } = grids;
        let chasms = std::rc::Rc::new(chasms);
        let mut ladder = vec![false; solid.len()];
        let mut climb_dc = std::collections::HashMap::new();
        part(&mut watch, "enter_solid");
        let entities = self.build_entities(&map);
        part(&mut watch, "enter_entities");
        // What is walked on above the ground (piers, bridges).
        let scenery_decks = crate::decks::Decks::of_map(&map, &self.project.db);
        let deck_defs = self.project.db.props.iter().any(|p| p.walk_on.is_some());
        let mut tile_lights = Vec::new();
        let indoors = map.lighting.mode == crate::map::LightMode::Indoors;
        let mut occupancy = occupancy::Occupancy::new(map.width, map.height);
        // Decorations: solid ones are marked for good, ladders climbed, lamps lit.
        let decor_looks: Vec<crate::decor::DecorLook> = map.decor_defs.iter().map(|id| crate::decor::DecorLook::of(&self.project.db, id, 0)).collect();
        for d in &map.decor {
            let Some(look) = decor_looks.get(d.def as usize) else { continue };
            let (x, y, w, h) = look.rect_at(d);
            if let (true, Some(ring)) = (look.solid, look.ring_at(d)) {
                occupancy.add_ring(&ring, look.low, ts);
            } else if let (true, Some(t)) = (look.solid, look.turned_at(d)) {
                // (Turned by an angle: the tiles its turned hitbox covers; no thin edges.)
                occupancy.add_decor_on(t.bounds(), t.covered_tiles(ts).into_iter(), std::iter::empty(), look.low, ts);
            } else if look.solid {
                // (A thin piece along a tile's side doesn't take the tile from planning: it cuts the
                // edge it stands on, `decor::thin_sides`. With a room across, its tile still stops
                // sight and closes in fights, as before; with the map's edge or solid ground across,
                // nothing: `decor::on_closed_edge`.)
                let r = Rect::new(x, y, w, h);
                let closed = |cx: i32, cy: i32| !map.in_bounds(cx, cy) || solid[(cy as u32 * map.width + cx as u32) as usize];
                let thin = |tx: i32, ty: i32| !look.round && !crate::decor::thin_sides(r, tx, ty, ts).is_empty();
                let tiles = crate::decor::covered_tiles(r, look.round, ts).filter(|&(tx, ty)| !thin(tx, ty));
                let sight = crate::decor::covered_tiles(r, look.round, ts).filter(|&(tx, ty)| thin(tx, ty) && !crate::decor::on_closed_edge(r, tx, ty, ts, closed));
                occupancy.add_decor_on(r, tiles, sight, look.low, ts);
                if !look.round {
                    occupancy.cut_edges(r, closed, |tx, ty| map.in_bounds(tx, ty) && map.collision_at(tx as u32, ty as u32) == crate::map::CollisionOverride::Walkable);
                }
            }
            // Undergrowth and rubble (difficult in fights), bushes and tall grass (obscuring): the
            // tiles of its hitbox, at least the one at its feet.
            if look.difficult || look.obscures {
                let flags = if look.difficult { occupancy::OCC_ROUGH } else { 0 } | if look.obscures { occupancy::OCC_FOLIAGE } else { 0 };
                let mut tiles: Vec<(i32, i32)> = if w > 0.0 && h > 0.0 { crate::grid::tiles_of_rect(Rect::new(x, y, w, h), ts).collect() } else { Vec::new() };
                tiles.push(crate::grid::feet_tile(vec2(d.x as f32, d.y as f32), ts));
                for (tx, ty) in tiles {
                    occupancy.mark(tx, ty, flags);
                }
            }
            if look.climb {
                for (tx, ty) in crate::grid::tiles_of_rect(Rect::new(x, y, w, h), ts) {
                    if map.in_bounds(tx, ty) {
                        ladder[(ty as u32 * map.width + tx as u32) as usize] = true;
                        if look.climb_dc > 0 {
                            climb_dc.insert((tx, ty), look.climb_dc);
                        }
                    }
                }
            }
            // (Inside, a window's own light is not used: daylight comes through it, `render::interior`.)
            if let Some(p) = self.project.db.prop(&map.decor_defs[d.def as usize]).filter(|p| !p.has_hours() && !(indoors && p.window > 0.0)) {
                if let Some(l) = p.state_light(d.state_index()) {
                    let lift = self.assets.prop_lift(&self.project.db, p, d.state_index(), ts);
                    let feet = vec2(d.x as f32, d.y as f32);
                    let deck = if p.walk_on.is_some() { 0.0 } else { scenery_decks.height_at(crate::decks::prop_middle(p, feet, d.facing(), d.flip)) };
                    tile_lights.push(crate::decks::raised_light(crate::light::Light::of(feet, lift, l), deck));
                }
            }
        }
        // Tiles painted walkable in the collision layer let everyone through.
        for (i, _) in map.collision.iter().enumerate().filter(|(_, &c)| c == crate::map::CollisionOverride::Walkable as u8) {
            occupancy.unmark((i as u32 % map.width) as i32, (i as u32 / map.width) as i32, occupancy::OCC_PROP | occupancy::OCC_HIGH);
        }
        // Drop zones: pits and ledges characters keep off.
        for z in map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Drop { .. })) {
            for ty in z.y..z.y + z.h {
                for tx in (z.x..z.x + z.w).filter(|&tx| z.has_tile(tx as i32, ty as i32)) {
                    occupancy.mark(tx as i32, ty as i32, occupancy::OCC_DROP);
                }
            }
        }
        occupancy.keep_as_base();
        part(&mut watch, "enter_decor");
        let decor_index = crate::decor::DecorIndex::build(&map.decor, map.width, map.height);
        part(&mut watch, "enter_decor_index");
        let hours = hours::Hours::of(&map, &self.project.db);
        part(&mut watch, "enter_hours");
        let dark_windows = self.dark_windows_of(&map, &entities);
        let window_glows = crate::building::map_glows(&map, &self.project.db, |_| true, |i| dark_windows.contains(&lights::WindowsOf::Decor(i)));
        // Inside: the rooms, and where the windows stand.
        let (rooms, window_spots) = if indoors { (crate::rooms::Rooms::of(&map, &self.project.db), self.window_spots_of(&map)) } else { Default::default() };
        let ring_windows = if indoors { crate::render::interior::ring_windows(&map, &self.project.db, &rooms) } else { Vec::new() };
        part(&mut watch, "enter_windows");
        // (The hero comes along.)
        let entities = Entities::new(self.loaded.entities.take_hero(), entities);
        let mut old = std::mem::replace(&mut self.loaded, Loaded { map, solid, ladder, climb_dc, shot, entities, tile_lights, window_glows, dark_windows, occupancy, materials, chasms, walls, decor_index, decor_looks, hours, placed: Default::default(), decks: scenery_decks.clone(), scenery_decks, bridged: Default::default(), deck_defs, rooms, window_spots, ring_windows });
        // (What is said from here on is said on this map.)
        self.said_list().now(self.world.clock.play_time, &self.loaded.map.name);
        self.loaded.index_placed();
        old.hours.restore(&mut old.map);
        self.note_inside_ways();
        self.follow_the_hour();
        self.rebuild_occupancy();
        // Quest objects show only once their quest is under way; offers and the markers' routes
        // are found again for this map.
        self.apply_quest_objects();
        self.quest_watch.offer_timer = 0.0;
        // Scheduled characters are where their day has taken them.
        for i in 0..self.loaded.entities.len() {
            self.place_on_schedule(i);
        }
        self.restore_turned();
        self.rebuild_occupancy();
        part(&mut watch, "enter_placed");
        if !old.map.name.is_empty() && old.map.name != self.loaded.map.name {
            self.map_change.cache.push_front(old.map);
            self.map_change.cache.truncate(MAP_CACHE);
        }
        let pos = arrival::arrival_point(&self.loaded.map, Some(&arrival), ts, true);
        // Never inside something solid (a gate post at a map edge, a prop placed on a spawn); at
        // the bottom of a chasm (a loaded game) where it lies, anywhere else up on the ground.
        let ts_now = self.ts();
        if self.world.place.in_chasm.is_some() && self.chasm_below(crate::grid::feet_tile(pos, ts_now)).is_some() {
            self.player_mut().pos = pos;
        } else {
            self.world.place.in_chasm = None;
            self.player_mut().pos = self.free_spot(self.player(), pos, Mover::HERO);
        }
        // (A map change ends walking alone: the whole party arrives, `walking.rs`.)
        self.party.walking = walking::Walking::Party;
        self.place_companions();
        self.player_mut().move_target = None;
        self.world.place.map = self.loaded.map.name.clone();
        // Zones we arrive in don't fire Enter (avoids bouncing back through portals; a loaded game goes on where it stood).
        self.events.zones_inside = self.zones_at(self.walked_body().pos);
        (self.events.put_in, self.events.passed) = Default::default();
        self.effects.entering_map();
        self.forget_shown();
        self.mouse.order = None;
        self.setup_spawners();
        // Veins and crops that regrew while the player was away.
        self.update_regrow();
        part(&mut watch, "enter_arrive");
        let music = self.loaded.map.music.clone();
        if self.saving.resuming {
            // (What played when the game was saved; else the map's own. What played before loading, the title's music or
            // another game's, ends: also when that is silence.)
            let saved = self.world.place.music.take().filter(|m| m.is_empty() || self.project.db.sound(m).is_some());
            self.set_peace_music(&saved.unwrap_or(music));
        } else if !music.is_empty() {
            self.set_peace_music(&music);
        }
        part(&mut watch, "enter_music");
        // Loading a saved game resumes it: the player didn't enter the map, so its "Map enter"
        // triggers don't run again (their effects are part of the save).
        if std::mem::take(&mut self.saving.resuming) {
            self.events.pending.retain(|(e, _)| !matches!(e, GameEvent::MapEnter));
        } else {
            self.events.pending.push((GameEvent::MapEnter, Source::Map));
        }
        // A character's own *Map enter* triggers run also when a save is loaded: what they do to
        // it (a lycanthrope's shape at night) isn't part of the save.
        let entering: Vec<u32> = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.listens(i, |t| matches!(t, crate::events::TriggerOn::MapEnter))).map(|i| self.loaded.entities[i].uid).collect();
        self.events.pending.extend(entering.into_iter().map(|uid| (GameEvent::MapEnter, Source::Entity(uid))));
        if self.hooked("map_enter") {
            let name = self.loaded.map.name.clone();
            self.hook("map_enter", crate::hooks::map([("map", name.into()), ("from", from.into())]));
        }
        // The world places this map is are known now.
        self.discover_places_here();
        // An encounter on the way: its monsters on its battle map (`roadside.rs`).
        self.road_map_entered();
        // Who lies here lies already (a downed companion, a hero loaded lying down).
        self.settle_bodies();
        part(&mut watch, "enter_events");
    }

    /// Starts a fade-out; the map switches when the screen is black.
    pub fn transition(&mut self, map: &str, arrival: Arrival) {
        let _in = self.put_in_place();
        if matches!(self.map_change.fade, Fade::Out { .. }) || self.party.leaving.is_some() {
            return;
        }
        // Knocked-down companions can't come along: ask first (once; "Stay" holds still a moment
        // so walking into the map's edge doesn't ask again at once).
        // (Loading a save isn't leaving: the companions come from the save.)
        let leaving_map = !map.is_empty() && map != self.loaded.map.name && !self.saving.resuming;
        if leaving_map && !self.downed_companions().is_empty() {
            if self.party.leave_hold > 0.0 {
                return;
            }
            self.ask_leave_behind(map, arrival);
            return;
        }
        if leaving_map {
            self.companions_follow_again();
        }
        self.read_map_beside(map);
        self.start_arrival(map, &arrival);
        self.map_change.fade = Fade::Out { t: 0.0, map: map.to_string(), arrival };
    }

    /// Starts reading map `name` on a thread for the change at the end of the fade-out
    /// ([`Game::take_map`] takes it), unless it is the map here, kept in the cache, or read already.
    fn read_map_beside(&mut self, name: &str) {
        if name.is_empty() || name == self.loaded.map.name || self.map_change.cache.iter().any(|m| m.name == name) || self.map_change.read.as_ref().is_some_and(|r| r.name() == name) {
            return;
        }
        self.map_change.read = mapread::MapRead::start(name, self.project.map_path(name), self.project.db.materials.clone());
    }

    pub(super) fn finish_transition(&mut self, map_name: String, arrival: Arrival) {
        if map_name.is_empty() || map_name == self.loaded.map.name {
            // Same map: just reposition.
            let ts = self.ts();
            let m = &self.loaded.map;
            // (A portal to another place of this map: the one walked alone goes, `walking.rs`.)
            let from = self.walked_body().pos;
            let to = match &arrival {
                Arrival::Pos(p) => *p,
                Arrival::Spawn(s) => m.spawn_point(s).map_or(from, |z| z.arrival_point(ts)),
                Arrival::Beside(n) => m.zones.iter().find(|z| z.name == *n).map_or(from, |z| z.beside_point(m.width, m.height, ts)),
                Arrival::Edge { .. } => from,
            };
            match self.walked() {
                // (A member who leads the whole party: the party goes along, in formation, `formation.rs`.)
                Some(_) if self.party.walking == walking::Walking::Party => {
                    self.player_mut().pos = self.free_spot(self.player(), to, Mover::HERO);
                    self.place_companions();
                }
                Some(i) => {
                    let body = self.loaded.entities[i].body.clone();
                    self.loaded.entities[i].body.pos = self.free_spot(&body, to, Mover::walked(self.loaded.entities[i].who()));
                    self.occupy(i);
                }
                None => {
                    self.player_mut().pos = to;
                    // (The whole party comes along, in formation.)
                    if self.party.walking == walking::Walking::Party {
                        self.place_companions();
                    }
                }
            }
            // (A teleport counts as entering: the zones there fire.)
            self.put_down();
            return;
        }
        // A real map change (not loading a save) is autosaved once its Map enter triggers ran.
        if !self.saving.resuming && !self.on_title() {
            self.saving.autosave_pending = true;
        }
        let mut watch = crate::perf::Watch::start();
        // (What the fade-out made ready and didn't send to the card yet goes there now.)
        self.finish_arrival();
        match self.take_map(&map_name) {
            Ok(map) => {
                watch.step("map", "read", &format!("map={map_name}"));
                self.enter_map(map, arrival);
                self.write_waiting_save();
                if crate::perf::on() {
                    crate::perf::step("map", "change", watch.total(), &format!("map={map_name}"));
                }
            }
            Err(e) => {
                crate::say!(Game, "cannot load map '{map_name}': {e:#}");
                self.ui.toast(format!("Missing map: {map_name}"));
                // (Otherwise the next real map change would skip its Map enter triggers too.)
                self.saving.resuming = false;
                if let Some(slot) = self.saving.waiting.take() {
                    crate::say!(Game, "the save {slot} asked for while loading is not written: the map {map_name} could not be read");
                    self.ui.toast(format!("Save failed: missing map {map_name}"));
                }
            }
        }
    }

    pub(super) fn fade_active(&self) -> bool {
        !matches!(self.map_change.fade, Fade::None)
    }

    /// The screen fades in or out (the start, a map change): the world is frozen and the keys
    /// that walk or use something do nothing. Autoplay's key presses wait for it.
    pub fn fading(&self) -> bool {
        self.fade_active()
    }
}
