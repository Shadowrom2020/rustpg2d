//! The things of a map as they run: the body everything that moves has ([`Body`]), a runtime entity ([`RtEntity`]) and
//! the map in play with them ([`Loaded`]); made from their definitions and what the save says of them, found by name,
//! moved each frame ([`Game::update_entities`]) and kept in the world's state ([`Game::persist`]).

use super::*;

/// Tiles a second a walk in a fight goes at least.
pub(super) const FIGHT_WALK: f32 = 5.0;

/// A moving thing: the player or a runtime entity.
#[derive(Clone, Debug)]
pub(super) struct Body {
    pub(super) pos: Vec2,
    pub(super) facing: Facing,
    pub(super) hitbox: Vec2,
    pub(super) speed: f32,
    pub(super) moving: bool,
    pub(super) anim: f32,
    /// Scripted movement target (ignores collision).
    pub(super) move_target: Option<Vec2>,
    /// The direction it last moved in (unit vector; for drawing it turned diagonally) and where
    /// it stood when the frame's update began.
    pub(super) heading: Vec2,
    pub(super) step_from: Vec2,
    /// The half walk cycle of the last footstep (`soundscape.rs`).
    pub(super) step_half: u32,
    /// A prop turned freely: degrees beyond its facing ([`crate::entity::EntityInstance::angle`];
    /// 0 for everything else). Its hitbox turns about its middle ([`Body::turned_at`]).
    pub(super) turned: f32,
}

impl Body {
    /// Standing at `pos`.
    pub(super) fn at(pos: Vec2, facing: Facing, hitbox: Vec2, speed: f32) -> Body {
        Body { pos, facing, hitbox, speed, moving: false, anim: 0.0, move_target: None, heading: Vec2::ZERO, step_from: pos, step_half: 0, turned: 0.0 }
    }

    /// Advances the walk animation. Wrapped at a whole number of animation cycles (8 frames a
    /// second, up to 8 frames a cycle), so the timer keeps its precision in long sessions.
    pub(super) fn animate(&mut self, dt: f32) {
        self.anim = (self.anim + dt) % 60.0;
    }

    /// Notes the last frame's step as the heading (jumps of two tiles or more, such as
    /// teleports, don't count) and starts measuring the next one.
    pub(super) fn track_heading(&mut self) {
        let d = self.pos - self.step_from;
        if d.length_squared() > 1e-4 && d.length() < 64.0 {
            self.heading = d.normalize();
        }
        self.step_from = self.pos;
    }

    /// Its hitbox standing at `p`: the upright rectangle round it when it is turned by an angle.
    pub(super) fn rect_at(&self, p: Vec2) -> Rect {
        match self.turned_at(p) {
            Some(t) => t.bounds(),
            None => Rect::new(p.x - self.hitbox.x / 2.0, p.y - self.hitbox.y, self.hitbox.x, self.hitbox.y),
        }
    }
    pub(super) fn rect(&self) -> Rect {
        self.rect_at(self.pos)
    }

    /// Its hitbox at `p` turned by [`Body::turned`] about its middle; None when it isn't turned.
    pub(super) fn turned_at(&self, p: Vec2) -> Option<crate::grid::Turned> {
        (self.turned != 0.0).then(|| crate::grid::Turned::of(Rect::new(p.x - self.hitbox.x / 2.0, p.y - self.hitbox.y, self.hitbox.x, self.hitbox.y), self.turned))
    }

    /// Whether its hitbox (turned, when it is) overlaps `r`.
    pub(super) fn overlaps(&self, r: &Rect) -> bool {
        self.rect().overlaps(r) && self.turned_at(self.pos).is_none_or(|t| t.overlaps(*r))
    }
}

/// A part of an entity few have, on the heap from the first time it is written to: read before, it is the part's defaults
/// (nobody's: [`Nothing`]). So a crate and a stone cost no schedule, no weapon and no conditions. A loop over everybody
/// that writes every frame asks [`Rare::get_mut`] first, or it gives everyone the part.
pub(super) struct Rare<T>(Option<Box<T>>);

/// The defaults of a [`Rare`] part, one for all who have none ([`rare!`]).
pub(super) trait Nothing: Default + 'static {
    fn nothing() -> &'static Self;
}

macro_rules! rare {
    ($t:ty) => {
        impl super::entity::Nothing for $t {
            fn nothing() -> &'static Self {
                static NOTHING: std::sync::LazyLock<$t> = std::sync::LazyLock::new(Default::default);
                &NOTHING
            }
        }
    };
}
pub(super) use rare;

impl<T> Rare<T> {
    /// The part, only when it is there.
    pub(super) fn get_mut(&mut self) -> Option<&mut T> {
        self.0.as_deref_mut()
    }

    /// The bytes it has on the heap.
    fn bytes(&self) -> usize {
        self.0.as_ref().map_or(0, |_| std::mem::size_of::<T>())
    }
}

impl<T> Default for Rare<T> {
    fn default() -> Self {
        Rare(None)
    }
}

impl<T> From<T> for Rare<T> {
    fn from(part: T) -> Self {
        Rare(Some(Box::new(part)))
    }
}

impl<T: Nothing> std::ops::Deref for Rare<T> {
    type Target = T;
    fn deref(&self) -> &T {
        match &self.0 {
            Some(part) => part,
            None => T::nothing(),
        }
    }
}

impl<T: Nothing> std::ops::DerefMut for Rare<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.get_or_insert_with(Default::default)
    }
}

/// A thing of the map as it runs: what every one has, and the parts only some have ([`Rare`]).
pub(super) struct RtEntity {
    pub(super) uid: u32,
    pub(super) kind: EntityKind,
    pub(super) def: String,
    pub(super) name: String,
    pub(super) body: Body,
    pub(super) home: Vec2,
    pub(super) active: bool,
    /// Hidden by the game's design: placed inactive or switched off with *Set active*. Daily
    /// schedules only show / hide characters that aren't hidden (they move in and out of sight
    /// with `away`); `active` is what is drawn now.
    pub(super) hidden: bool,
    /// Current state of a prop (index into its definition's states; 0 = default).
    pub(super) state: usize,
    /// `state` is the one the clock shows (`hours.rs`), not one an event or a script set.
    pub(super) by_hour: bool,
    pub(super) solid: bool,
    /// A low prop (`PropDef::low`): while solid it stops walking but not shots.
    pub(super) low: bool,
    /// A flat prop (`PropDef::flat`): drawn on the ground under everyone.
    pub(super) flat: bool,
    /// The emotion shown over its head (`emotions.rs`; not saved).
    pub(super) emote: Option<Box<emotions::Emote>>,
    /// A line it is saying (`barks.rs`).
    pub(super) bark: Option<Box<barks::Bark>>,
    /// How it follows the party's leader (`formation.rs`).
    pub(super) follow: Rare<formation::Following>,
    pub(super) behavior: Behavior,
    // Combat (max_hp 0 = can't be damaged: no combatant).
    pub(super) own_hp: i32,
    pub(super) max_hp: i32,
    /// What was taken off `max_hp` when it was last counted (`Game::count_max_hp_lost`: a bite's poison, a wight's Life Drain).
    pub(super) max_hp_lost: i32,
    pub(super) hostile: bool,
    /// Its faction (index into `Game::factions`).
    pub(super) faction: Option<u16>,
    pub(super) act_facing: Facing,
    /// Spawner zone uid for characters created by a spawner (not saved).
    pub(super) spawned_by: Option<u32>,
    /// In a beast's shape: the character it was (Polymorph).
    pub(super) shape: Option<Box<shapes::NpcShape>>,
    /// A summoned creature (Find Familiar, Conjure Animals).
    pub(super) summon: Option<Box<shapes::Summoned>>,
    /// A summoned creature that vanished: taken out of the list when the next frame starts
    /// (`Game::unsummon`), so entity indices stay right for the rest of this one.
    pub(super) gone: bool,
    /// Stack size of item pickups.
    pub(super) count: u32,
    /// Gone indoors at a schedule stop: inactive until the next stop (saved as active).
    pub(super) away: bool,
    /// It follows the player (where it is placed, its triggers, its way).
    pub(super) companion: Option<Box<companions::Link>>,
    /// Light of this placed entity instead of its definition's.
    pub(super) light: Option<crate::defs::LightSpec>,
    /// Chasing characters: hunting, returning home, fleeing (not saved).
    pub(super) ai: Rare<ai::Ai>,
    /// What only who fights has: the weapon in its hand, its blow, its hurt and its health bar (`combat.rs`).
    pub(super) fighter: Rare<combat::Fighter>,
    /// What only a character with a day of its own has: a schedule, a route, work, a seat, a stroll (`schedule.rs`).
    pub(super) routine: Rare<schedule::Routine>,
    /// What only a character has of its own: its look, its things, the words of its faction, its conditions (`things.rs`).
    pub(super) person: Rare<things::Person>,
    /// What only a prop with something to it has: what grows or was gathered on it, its lock, its damage (`objects.rs`).
    pub(super) prop: Rare<objects::PropPart>,
    /// What only who lies, lay or fell has (`bodies.rs`).
    pub(super) lying: Rare<bodies::Lying>,
}

impl RtEntity {
    /// What it takes: itself and the parts it has on the heap (not what those hold behind their own lists).
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of::<RtEntity>() + self.follow.bytes() + self.ai.bytes() + self.fighter.bytes() + self.routine.bytes() + self.person.bytes() + self.prop.bytes() + self.lying.bytes()
    }

    /// Who a message is about (`say!`): its number and its name, its definition's id without one.
    pub(super) fn said_as(&self) -> (u32, String) {
        (self.uid, if self.name.is_empty() { self.def.clone() } else { self.name.clone() })
    }

    /// An entity with nothing said about it yet but who, what and where it is ([`Game::new_rt_entity`] fills it from its
    /// definition; the hero's is this one).
    pub(super) fn bare(uid: u32, kind: EntityKind, body: Body) -> RtEntity {
        RtEntity {
            uid,
            kind,
            def: String::new(),
            name: String::new(),
            home: body.pos,
            act_facing: body.facing,
            active: true,
            hidden: false,
            solid: false,
            low: false,
            flat: false,
            max_hp_lost: 0,
            emote: None,
            bark: None,
            behavior: Behavior::Static,
            own_hp: 0,
            max_hp: 0,
            hostile: false,
            faction: None,
            spawned_by: None,
            shape: None,
            summon: None,
            gone: false,
            count: 1,
            state: 0,
            by_hour: false,
            away: false,
            companion: None,
            light: None,
            ai: Default::default(),
            follow: Default::default(),
            fighter: Default::default(),
            routine: Default::default(),
            person: Default::default(),
            prop: Default::default(),
            lying: Default::default(),
            body,
        }
    }

    /// Who it is.
    pub(super) fn who(&self) -> Who {
        Who::of(self.uid)
    }

    /// Whether `update_entities` moves it this frame: a character that is here and active. Only
    /// such a one gets to its `move_target`; one that is away (indoors on its schedule) or
    /// inactive keeps a target it never reaches, so a cut-scene's wait for the walkers
    /// (`blocked`) counts only these.
    pub(super) fn walks(&self) -> bool {
        self.active && !self.away && self.kind == EntityKind::Character
    }
}

pub(super) struct Loaded {
    pub(super) map: Map,
    pub(super) solid: Vec<bool>,
    /// Cells with a ladder tile (the player climbs them, characters keep off).
    pub(super) ladder: Vec<bool>,
    /// Ladder cells of climbable walls and ropes with an Athletics DC (`PropDef::climb_dc`).
    pub(super) climb_dc: std::collections::HashMap<(i32, i32), u32>,
    /// Cells whose tiles stop shots and sight (solid tiles that aren't low; props are in
    /// `occupancy`, see [`Game::blocks_shot`]).
    pub(super) shot: Vec<bool>,
    /// The hero and everybody and everything else (`who.rs`).
    pub(super) entities: Entities,
    /// Lights of light-giving tiles (computed when the map is entered).
    pub(super) tile_lights: Vec<crate::light::Light>,
    /// The scenery buildings' windows lit from inside at full strength: each one's light and its
    /// pane on a wall the view shows ([`crate::building::glows`], found when the map is entered).
    pub(super) window_glows: Vec<crate::building::Glow>,
    /// The buildings whose windows stay dark at night: their door leads inside a building left
    /// with every light out (`WorldState.maps.lit_inside`; found when the map is entered).
    pub(super) dark_windows: Vec<lights::WindowsOf>,
    /// The tiles solid entities stand on, rebuilt every frame ([`Game::rebuild_occupancy`]).
    pub(super) occupancy: occupancy::Occupancy,
    /// What the painted ground's materials do (walking, footsteps), by cell value.
    pub(super) materials: crate::ground::MaterialTable,
    /// The chasm tiles and their cell value ([`crate::ground::MaterialTable::chasm_tiles`]);
    /// shared with the scripts (`is_chasm`).
    pub(super) chasms: std::rc::Rc<std::collections::HashMap<crate::grid::TilePos, u8>>,
    /// Tiles painted solid in the collision layer (the painted ground is tested cell by cell).
    pub(super) walls: Vec<bool>,
    /// The map's decorations by chunk, and what each `decor_defs` slot does.
    pub(super) decor_index: crate::decor::DecorIndex,
    pub(super) decor_looks: Vec<crate::decor::DecorLook>,
    /// Scenery whose state follows the clock, and its lights (`hours.rs`).
    pub(super) hours: hours::Hours,
    /// Where each of the map's placed entities is in `map.entities`, by uid ([`Loaded::placed`]).
    pub(super) placed: occupancy::ByUid,
    /// What is walked on above the ground (`decks.rs`): the scenery's, found when the map is
    /// entered, and with the placed props' ([`Game::refresh_decks`]).
    pub(super) scenery_decks: crate::decks::Decks,
    pub(super) decks: crate::decks::Decks,
    /// The tiles with chasm cells a deck carries over ([`Game::refresh_decks`], `chasms.rs`): no
    /// chasm in play there, and walked over the deck without any collision paint.
    pub(super) bridged: std::rc::Rc<std::collections::HashSet<crate::grid::TilePos>>,
    /// Whether the project has props that are walked on: only then are placed ones looked for.
    pub(super) deck_defs: bool,
    /// The map's rooms (`crate::rooms`), found when a map lit *Indoors* is entered (none on others).
    pub(super) rooms: crate::rooms::Rooms,
    /// Where its windows stand on a map lit *Indoors*: the prop, its facing and feet (their
    /// openings are taken each frame: `Game::windows`, their models may still be loading).
    pub(super) window_spots: Vec<(String, Facing, Vec2)>,
    /// The round rooms' windows (`render::interior::ring_windows`), found when an *Indoors* map is entered.
    pub(super) ring_windows: Vec<crate::render::interior::Window>,
}

impl Loaded {
    /// The map's placed entity of `uid` (an index by uid instead of a search of every placed one;
    /// never wrong: see [`occupancy::ByUid`]).
    pub(super) fn placed(&self, uid: u32) -> Option<&crate::entity::EntityInstance> {
        self.placed.find(&self.map.entities, uid, |e| e.uid)
    }

    /// The index of [`Loaded::placed`] made again (after `map.entities` changed).
    pub(super) fn index_placed(&mut self) {
        self.placed = occupancy::ByUid::of(self.map.entities.iter().map(|e| e.uid));
    }

    /// About what the runtime holds for the map beside the map itself and the occupancy (bytes;
    /// `RUSTPG_PERF`'s memory lines): the walking and sight grids, the live entities, lights and
    /// windows, the decorations' index and what each decoration does. Lists count their length
    /// times their element's size; what an entity holds behind its own lists is not counted, its parts are ([`RtEntity::bytes`]).
    pub(super) fn runtime_bytes(&self) -> usize {
        use std::mem::size_of;
        self.solid.len() + self.ladder.len() + self.shot.len() + self.walls.len()
            + self.entities.iter().map(RtEntity::bytes).sum::<usize>()
            + self.tile_lights.len() * size_of::<crate::light::Light>()
            + self.window_glows.len() * size_of::<crate::building::Glow>()
            + self.decor_index.bytes()
            + self.decor_looks.len() * size_of::<crate::decor::DecorLook>()
            + self.climb_dc.len() * size_of::<((i32, i32), u32)>()
    }
}

impl Game {
    /// Builds the runtime state of an entity from its definition.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new_rt_entity(
        &self,
        kind: EntityKind,
        def: &str,
        uid: u32,
        name: &str,
        pos: Vec2,
        facing: Facing,
        active: bool,
    ) -> RtEntity {
        let ts = self.ts();
        let low = kind == EntityKind::Prop && self.project.db.prop(def).is_some_and(|d| d.low);
        let flat = kind == EntityKind::Prop && self.project.db.prop(def).is_some_and(|d| d.flat);
        let (hitbox, speed, solid, behavior) = match kind {
            EntityKind::Prop => match self.project.db.prop(def) {
                Some(d) => (Vec2::from(d.hitbox_facing(facing)), 0.0, d.solid, Behavior::Static),
                None => (vec2(ts, ts), 0.0, false, Behavior::Static),
            },
            // (Bigger races have bigger hitboxes.)
            EntityKind::Character => match self.project.db.character(def) {
                Some(d) => (vec2(d.hitbox[0], d.hitbox[1]) * self.look_size(&d.appearance), d.speed, true, d.behavior.clone()),
                None => (vec2(ts * 0.75, ts * 0.5), 50.0, true, Behavior::Static),
            },
            EntityKind::Item => (vec2(ts * 0.75, ts * 0.75), 0.0, false, Behavior::Static),
        };
        let (max_hp, hostile) = match (kind, self.project.db.character(def)) {
            // (SRD hit points: a combatant has its stat block's, without one a commoner's.)
            (EntityKind::Character, Some(d)) => {
                let hp = if d.combatant { d.stats.as_ref().map_or_else(|| crate::srd::commoner().hp, |s| s.hp).max(1) } else { 0 };
                (hp, self.hostile_to_player(def, &self.project.db.faction_of(def)))
            }
            _ => (0, false),
        };
        // (Asked for every thing, a crate too: the dice of what follows don't hang on it.)
        let wander_timer = rand::gen_range(0.5, 2.0);
        let mut rt = RtEntity {
            def: def.to_string(),
            name: name.to_string(),
            active,
            solid,
            low,
            flat,
            behavior,
            own_hp: max_hp,
            max_hp,
            hostile,
            faction: if kind == EntityKind::Character { self.factions.index(&self.project.db.faction_of(def)) } else { None },
            ..RtEntity::bare(uid, kind, Body::at(pos, facing, hitbox, speed))
        };
        if kind == EntityKind::Character {
            rt.routine.wander_timer = wander_timer;
            if let Some(d) = self.project.db.character(def) {
                rt.fighter.weapon = self.weapon_in(&d.equipment);
                rt.person = things::Person { loot: d.loot.clone(), appearance: d.appearance.clone(), things: crate::state::NpcItems { equipment: d.equipment.clone(), inventory: d.inventory.clone() }, ..Default::default() }.into();
            }
        }
        rt
    }

    /// Switches prop `i` to the named state (look + solidity) and saves it.
    pub(super) fn set_prop_state(&mut self, i: usize, name: &str) -> bool {
        let e = &self.loaded.entities[i];
        let Some(d) = self.project.db.prop(&e.def) else { return false };
        let Some(idx) = d.state_index(name) else {
            crate::say!(Game, at e.said_as(), "prop '{}' has no state '{name}'", e.def);
            return false;
        };
        let solid = d.state_look(idx).1;
        let now = self.world.total_hours();
        let e = &mut self.loaded.entities[i];
        e.state = idx;
        e.by_hour = false;
        e.solid = solid;
        e.prop.changed_at = Some(now);
        self.persist(i);
        true
    }

    pub(super) fn build_entities(&mut self, map: &Map) -> Vec<RtEntity> {
        let mut watch = crate::perf::Watch::start();
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        // (Those sent home whose hour has come are at their day's work again.)
        self.homes_due();
        let mut out = self.build_map_entities(map);
        part(&mut watch, "entities_placed");
        out.extend(self.build_companions());
        part(&mut watch, "entities_companions");
        out.extend(self.build_visitors(&map.name));
        part(&mut watch, "entities_visitors");
        out.extend(self.build_waiting(map));
        out.extend(self.build_corpses(map));
        part(&mut watch, "entities_corpses");
        // Items the player dropped here earlier (and loot left behind).
        for p in self.world.maps.dropped.get(&map.name).into_iter().flatten() {
            let mut rt = self.new_rt_entity(EntityKind::Item, &p.item, p.uid, "", vec2(p.x, p.y), Facing::Down, true);
            rt.count = p.count;
            out.push(rt);
        }
        out
    }

    fn build_map_entities(&self, map: &Map) -> Vec<RtEntity> {
        // Recruited companions are built apart (they follow the player).
        // (So are those waiting for the party elsewhere: `waiting.rs`.)
        map.entities.iter().filter(|e| !self.world.with_party(&map.name, e.uid) && !self.world.waits_away(&map.name, e.uid)).map(|e| self.build_placed(&map.name, e)).collect()
    }

    /// The runtime entity of placed entity `e` of map `map`, with what changed in this game.
    pub(super) fn build_placed(&self, map: &str, e: &crate::entity::EntityInstance) -> RtEntity {
        let st = self.world.entity_state(map, e.uid);
        let pos = st.map_or(vec2(e.x, e.y), |s| vec2(s.x, s.y));
        let count = st.and_then(|s| s.count).unwrap_or(e.count);
        let mut rt = self.new_rt_entity(
            e.kind,
            &e.def,
            e.uid,
            &e.name,
            pos,
            st.map_or(e.facing, |s| s.facing),
            st.map_or(e.active, |s| s.active),
        );
        rt.count = count;
        // Placed inactive (or switched off and saved so): hidden until *Set active* shows it.
        rt.hidden = e.kind == EntityKind::Character && !st.map_or(e.active, |s| s.active);
        rt.light = e.light.clone();
        // (The parts only some have are made only for what has something in them: `Rare`.)
        if let Some(s) = st.filter(|s| s.changed_at.is_some() || s.planted.is_some()) {
            (rt.prop.changed_at, rt.prop.planted) = (s.changed_at, s.planted.clone());
        }
        if e.portrait.is_some() {
            rt.person.portrait = e.portrait.clone();
        }
        if e.activity.is_some() {
            rt.routine.activity = e.activity.clone();
        }
        let carrying = st.and_then(|s| s.carrying.as_ref()).unwrap_or(&e.carrying);
        if !carrying.is_empty() {
            rt.person.carrying = carrying.clone();
        }
        if let Some(rim) = st.and_then(|s| s.in_chasm) {
            rt.lying.in_chasm = Some(rim);
        }
        // (Working all day, it faces the way it is placed, whatever it faced when saved.)
        rt.act_facing = e.facing;
        // A prop turned freely: its hitbox and model turned by the angle too.
        if e.kind == EntityKind::Prop && e.angle != 0 && self.project.db.prop(&e.def).is_some_and(|d| d.turns_freely()) {
            rt.body.turned = e.angle as f32;
        }
        // SRD hit points: the placed character's own stat block's (its definition's: `new_rt_entity`).
        if e.kind == EntityKind::Character && rt.max_hp > 0 {
            if let Some(hp) = e.stats.as_ref().map(|s| s.hp).filter(|hp| *hp > 0) {
                (rt.max_hp, rt.own_hp) = (hp, hp);
            }
        }
        // A bystander (no hit points: `combatant: false`) saved at the bottom of a chasm would lie there for good (only
        // fighters climb out, `chasms.rs`): it stands on the rim it fell from.
        if e.kind == EntityKind::Character && rt.max_hp <= 0 {
            if let Some(rim) = rt.lying.get_mut().and_then(|l| l.in_chasm.take()) {
                rt.body.pos = crate::grid::feet_spot(rim, self.ts());
            }
        }
        if e.kind == EntityKind::Character {
            if let Some(loot) = &e.loot {
                rt.person.loot = loot.clone();
            }
            if let Some(p) = &e.patrol {
                rt.routine.patrol = Some(patrol::Patrol::new(p.clone()));
            }
            // How it moves: the placed character's own (a wanderer kept still at its counter).
            if let Some(b) = &e.behavior {
                rt.behavior = b.clone();
            }
            // Look and items: the placed NPC's own, then what changed in this game.
            if let Some(a) = &e.appearance {
                // (Its own looks; the size stays the definition's.)
                rt.person.appearance = crate::defs::Appearance { size: rt.person.appearance.size, ..a.clone() };
            }
            rt.person.things = self.placed_things(map, e);
            rt.fighter.weapon = self.weapon_in(&rt.person.things.equipment);
            if let Some(ps) = st.and_then(|s| s.patrol.as_ref()) {
                let p = rt.routine.patrol.get_or_insert_with(Default::default);
                p.restore(ps);
            }
            // Faction: the placed character's own, then what *Set faction* gave it.
            rt.person.faction_placed = e.faction.clone();
            rt.person.faction_set = st.and_then(|s| s.faction.clone());
            if !rt.person.faction_placed.is_empty() || rt.person.faction_set.is_some() {
                self.apply_faction(&mut rt);
            }
            if !e.schedule.is_empty() {
                let mut s = schedule::Schedule::new(e.schedule.clone(), map);
                s.on = !st.is_some_and(|s| s.schedule_off);
                rt.routine.schedule = Some(s);
            }
        }
        if let Some(s) = st.filter(|s| s.unlocked || s.hp.is_some() || s.burning.is_some()) {
            (rt.prop.unlocked, rt.prop.obj_hp, rt.prop.burning) = (s.unlocked, s.hp, s.burning);
        }
        if let Some(d) = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten() {
            // The saved state, else the one it was placed in.
            let name = st.and_then(|s| s.state.clone()).unwrap_or_else(|| e.state.clone());
            if let Some(idx) = d.state_index(&name) {
                rt.state = idx;
                rt.solid = d.state_look(idx).1;
            }
        }
        rt
    }

    /// What character `e` placed on `map` wears and carries: what changed in this game, else its own, else its
    /// definition's.
    pub(super) fn placed_things(&self, map: &str, e: &crate::entity::EntityInstance) -> crate::state::NpcItems {
        if let Some(saved) = self.world.maps.npc_items.get(map).and_then(|m| m.get(&e.uid)) {
            return saved.clone();
        }
        crate::state::NpcItems::placed(&self.project, e)
    }

    pub(super) fn entity_index(&self, target: &str, owner: Option<u32>) -> Option<usize> {
        let uid = match target {
            "" | "self" => owner?,
            // (`#uid`: one a script found, `near()`; whatever its name.)
            key if key.strip_prefix('#').is_some_and(|n| n.parse::<u32>().is_ok()) => key[1..].parse().ok()?,
            // Active ones first (a companion that left this map stays behind, inactive).
            name => return self.loaded.entities.iter().position(|e| e.name == name && e.active).or_else(|| self.loaded.entities.iter().position(|e| e.name == name)),
        };
        self.loaded.entities.iter().position(|e| e.uid == uid)
    }

    /// [`Self::entity_index`], else an active character of that definition (one placed without a
    /// name, as the spawners' are): what `place` and the conditions' actions aim at.
    pub(super) fn character_index(&self, target: &str, owner: Option<u32>) -> Option<usize> {
        self.entity_index(target, owner).or_else(|| self.loaded.entities.iter().position(|e| e.active && e.kind == EntityKind::Character && !target.is_empty() && e.def == target))
    }

    /// The name a placed thing goes by: a party member placed with a name of its own goes by it, made readable
    /// ("dagny": Dagny, "old_finn": Old Finn); everything else by its definition's name.
    pub(super) fn entity_display_name(&self, uid: u32) -> Option<String> {
        let e = self.loaded.entities.iter().find(|e| e.uid == uid)?;
        let db = &self.project.db;
        match e.kind {
            EntityKind::Character if e.companion.is_some() && !e.name.trim().is_empty() => Some(journal::display_name(e.name.trim())),
            EntityKind::Character => db.character(&e.def).map(|d| d.name.clone()),
            EntityKind::Prop => db.prop(&e.def).map(|d| d.name.clone()),
            EntityKind::Item => db.item(&e.def).map(|d| d.name.clone()),
        }
    }

    /// Replaces `{self}` (the trigger's owner) and `{uid:N}` (from `say(SELF, ...)` in
    /// scripts) with entity names, e.g. in dialog speakers.
    pub(super) fn entity_names_in(&self, text: &str, owner: Option<u32>) -> String {
        if !text.contains('{') {
            return text.to_string();
        }
        let mut out = text.replace("{self}", &owner.and_then(|u| self.entity_display_name(u)).unwrap_or_default());
        let mut from = 0;
        while let Some(k) = out[from..].find("{uid:") {
            let i = from + k;
            let Some(j) = out[i..].find('}') else { break };
            let uid = out[i + 5..i + j].parse::<u32>().ok();
            let name = uid.and_then(|u| self.entity_display_name(u)).unwrap_or_default();
            out.replace_range(i..i + j + 1, &name);
            from = i + name.len(); // (a name itself may contain "{uid:")
        }
        out
    }

    pub(super) fn persist(&mut self, idx: usize) {
        if self.loaded.map.name.is_empty() {
            return; // between maps (the fade-out of a loaded game): nothing to save it under
        }
        let e = &self.loaded.entities[idx];
        if e.spawned_by.is_some() || e.companion.is_some() || e.routine.visitor.is_some() || e.lying.corpse.is_some() {
            return; // spawner characters are not saved individually, companions in `companions`, visitors follow their schedule, corpses in `corpses`
        }
        if e.uid >= crate::state::DROPPED_UID_BASE {
            // Dropped items live in the world state's list of piles.
            let (map, uid, count) = (self.loaded.map.name.clone(), e.uid, if e.active { e.count } else { 0 });
            self.world.set_dropped_count(&map, uid, count);
            return;
        }
        // (A state the clock shows isn't saved: it decides again after loading.)
        let state = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten().map(|d| d.state_name(if e.by_hour { 0 } else { e.state }).to_string());
        let st = EntityState {
            // Indoors at a schedule stop is not inactive (the schedule brings it out again);
            // a hidden character stays hidden wherever its schedule is. (One the party knocked out who was no enemy comes to:
            // it is there again the next time.)
            active: (e.active || e.away) && !e.hidden && !(e.lying.knocked_out && !self.turned(e)),
            x: e.body.pos.x,
            y: e.body.pos.y,
            facing: e.body.facing,
            count: (e.kind == EntityKind::Item).then_some(e.count),
            unlocked: e.prop.unlocked,
            state,
            patrol: e.routine.patrol.as_ref().map(|p| p.state()),
            schedule_off: e.routine.schedule.as_ref().is_some_and(|s| !s.on),
            changed_at: e.prop.changed_at,
            planted: e.prop.planted.clone(),
            faction: e.person.faction_set.clone(),
            hp: e.prop.obj_hp,
            carrying: (e.kind == EntityKind::Character).then(|| e.person.carrying.clone()),
            in_chasm: e.lying.in_chasm,
            burning: e.prop.burning,
        };
        let map = self.loaded.map.name.clone();
        let uid = e.uid;
        self.world.set_entity_state(&map, uid, st);
    }

    /// The characters' frame: `frame_dt` for those in a fight (their walks on screen), `wdt` the
    /// world's time for the others ([`crate::srd::combat::RoundClock`]: in a fight they stand
    /// still but for the six seconds each round gives them).
    pub(super) fn update_entities(&mut self, frame_dt: f32, wdt: f32, frozen: bool) {
        let ts = self.ts();
        let look = self.frame_look();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            // (Outside a fight on the rounds' time; but the fight stands while an event plays, which waits for whoever is on
            // its way: that one gets there.)
            let sent = self.events.runner.busy() && e.body.move_target.is_some();
            let dt = if self.fight.is_some() && !self.fighting(e.uid) && !sent { wdt } else { frame_dt };
            // (Fled off the map: back when `nerve.rs` says so.)
            if self.fled(e) {
                continue;
            }
            if e.away && !frozen {
                // Indoors: only the clock brings it out.
                if dt > 0.0 {
                    let _t = crate::perf::span("schedule");
                    self.schedule_step(i, dt);
                }
                continue;
            }
            // (Away and frozen: inactive as well, so never moved either.)
            if !e.walks() {
                continue;
            }
            // Outside the fight while it has no world time to give: standing still.
            if dt <= 0.0 {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            if let Some(target) = e.body.move_target {
                // (A fight's walks go briskly: turns shouldn't wait for slow walkers.)
                let speed = if self.fighting(e.uid) { e.body.speed.max(FIGHT_WALK * ts) } else { e.body.speed.max(30.0) };
                let (pos, done) = step_towards(e.body.pos, target, speed * dt);
                let e = &mut self.loaded.entities[i];
                e.body.facing = Facing::from_vec(target.x - e.body.pos.x, target.y - e.body.pos.y)
                    .unwrap_or(e.body.facing);
                e.body.pos = pos;
                e.body.moving = !done;
                e.body.animate(dt);
                if done {
                    e.body.move_target = None;
                    e.home = pos;
                    self.persist(i);
                }
                continue;
            }
            // In a fight its turns move it (`turns/`); at the bottom of a chasm it only climbs out
            // (`chasms.rs`).
            if frozen || self.fighting(self.loaded.entities[i].uid) || self.loaded.entities[i].lying.in_chasm.is_some() {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            // Characters drink a potion they carry when it's critical (and so on); not a party member, whose items
            // the player uses (0.44: a summoned creature still does by itself).
            if self.loaded.entities[i].companion.as_ref().is_none_or(|l| l.ai) {
                self.npc_use_items(i, dt);
            }
            // Slow / haste scale the time the character moves in; stunned ones stand still.
            let f = self.npc_speed_factor(i);
            if f <= 0.0 {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            let dt = dt * f;
            let t = crate::perf::span("chase");
            if self.companion_step(i, dt) || self.nerve_step(i, dt) || self.chase(i, dt, &look) {
                continue;
            }
            drop(t);
            let t = crate::perf::span("schedule");
            let sched = self.schedule_step(i, dt);
            drop(t);
            // At work (fishing, hammering...): stays where it is.
            if sched != Some(true) && self.activity_step(i, dt) {
                continue;
            }
            let t = crate::perf::span("patrol");
            match sched {
                Some(true) => continue,
                // At its stop: wander around it (or stand), patrol routes wait.
                Some(false) => {}
                None if self.patrol_step(i, dt) => continue,
                None => {}
            }
            drop(t);
            let _t = crate::perf::span("wander");
            let e = &self.loaded.entities[i];
            let radius = match e.behavior {
                Behavior::Wander { radius } => radius,
                Behavior::Chase { .. } => 3.0,
                Behavior::Static => continue,
            };
            let e = &mut self.loaded.entities[i];
            e.routine.wander_timer -= dt;
            if e.routine.wander_timer <= 0.0 {
                if e.routine.wander_dir == Vec2::ZERO && rand::gen_range(0, 3) > 0 {
                    let dirs = [vec2(1., 0.), vec2(-1., 0.), vec2(0., 1.), vec2(0., -1.)];
                    e.routine.wander_dir = dirs[rand::gen_range(0, 4)];
                    e.routine.wander_timer = rand::gen_range(0.4, 1.4);
                } else {
                    e.routine.wander_dir = Vec2::ZERO;
                    e.routine.wander_timer = rand::gen_range(1.0, 3.0);
                }
            }
            if e.routine.wander_dir == Vec2::ZERO {
                e.body.moving = false;
                continue;
            }
            let delta = e.routine.wander_dir * e.body.speed * dt;
            let (home, body, uid) = (e.home, e.body.clone(), e.uid);
            let next = body.pos + delta;
            let within = next.distance(home) <= radius * ts || next.distance(home) < body.pos.distance(home);
            let new_pos = if within { self.try_move(&body, delta, Mover::itself(crate::character::Who::of(uid)), true) } else { body.pos };
            let e = &mut self.loaded.entities[i];
            if new_pos == e.body.pos {
                e.routine.wander_dir = Vec2::ZERO; // bumped into something
            }
            e.body.facing = Facing::from_vec(delta.x, delta.y).unwrap_or(e.body.facing);
            e.body.pos = new_pos;
            e.body.moving = new_pos != body.pos;
            e.body.animate(dt);
        }
    }

    /// `moves=`: the placed characters here that move their own way instead of their
    /// definition's, `NAME:static|wander|chase@x,y` (tiles).
    pub(super) fn moves_status(&self) -> Vec<String> {
        let ts = self.ts();
        let own: Vec<u32> = self.loaded.map.entities.iter().filter(|e| e.behavior.is_some()).map(|e| e.uid).collect();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && own.contains(&e.uid))
            .map(|e| {
                let how = match e.behavior {
                    Behavior::Static => "static",
                    Behavior::Wander { .. } => "wander",
                    Behavior::Chase { .. } => "chase",
                };
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                format!("{who}:{how}@{},{}", (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor())
            })
            .collect()
    }

    /// `foes=`: the hostile characters on the map, `name:hp/max@x,y` (tiles; the definition id
    /// when unnamed), for scripted combat checks.
    pub(super) fn foes_status(&self) -> Vec<String> {
        let ts = self.ts();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && e.hostile && e.max_hp > 0)
            .map(|e| {
                let t = crate::grid::feet_tile(e.body.pos, ts);
                format!("{}:{}/{}@{},{}", if e.name.is_empty() { &e.def } else { &e.name }, self.hp_of(e), e.max_hp, t.0, t.1)
            })
            .collect()
    }
}

pub(super) fn step_towards(pos: Vec2, target: Vec2, step: f32) -> (Vec2, bool) {
    let d = target - pos;
    if d.length() <= step {
        (target, true)
    } else {
        (pos + d.normalize() * step, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain thing is small: a part it doesn't have reads as its defaults and is made when it is written to.
    #[test]
    fn the_common_entity_is_small() {
        let mut e = RtEntity::bare(1, EntityKind::Prop, Body::at(Vec2::ZERO, Facing::Down, vec2(32.0, 16.0), 0.0));
        assert!(std::mem::size_of::<RtEntity>() <= 384, "{} bytes: what only some have goes into a part (`Rare`)", std::mem::size_of::<RtEntity>());
        assert_eq!((e.fighter.strike_len, e.fighter.bar, e.lying.corpse, e.person.things.equipment.is_empty()), (0.5, 0.0, None, true));
        assert_eq!(e.bytes(), std::mem::size_of::<RtEntity>(), "reading makes no part");
        assert!(e.lying.get_mut().is_none());
        e.lying.corpse = Some(7);
        assert_eq!((e.lying.corpse, e.lying.knocked_out), (Some(7), false));
        assert_eq!(e.bytes(), std::mem::size_of::<RtEntity>() + std::mem::size_of::<bodies::Lying>());
    }
}
