//! World maps (`defs/world_maps.ron`): a picture of a world (or a plain parchment) with *places*
//! on it, each leading to a game map and a spawn point there, and *routes* between places (a line
//! through points, the time a journey takes, its terrain, what it needs). A project may have
//! several (a continent, a region). The game opens one through a *World exit* zone, the action
//! *Open world map* or a script, and plays the journey on its travel screen (`runtime/travel.rs`);
//! where the party is, what it knows and the journey under way are saved (`WorldState`).
//!
//! On the way (0.38, part 2): a route, or its terrain, has an encounter table as encounter zones
//! have (`srd::encounter`), rolled stretch by stretch; a rolled encounter is fought on the small
//! battle map the world map names for the route's terrain, and the journey goes on after it (or
//! turns back when the party flees). A route carries events too (a common event or a script
//! function, at a point of the journey or by chance), which may delay the journey, turn it back or
//! end it at another place (`runtime/roadside.rs` plays them).
//!
//! Mounts and vehicles (0.38, part 3: `vehicles.rs`): a route names the kinds that can travel it
//! (none: on foot and mounted), a place may sell passage or hire out a vehicle for one journey, and
//! a journey is made with the vehicle chosen (its speed, its picture as the party's mark, its own
//! encounter table beside or instead of the route's).

use serde::{Deserialize, Serialize};

use crate::srd::encounter::{Difficulty, EncounterEntry};

/// A point on a world map, measured in the world's points from its top-left corner (the
/// picture's pixels when the world's size is the picture's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// What a journey's time is counted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TimeUnit {
    /// Hours on the road without a stop: past a day's eight hours of travel it is a forced march
    /// (when that rule is on).
    #[default]
    Hours,
    /// Days of travel: each day eight hours on the road and a night's camp (a long rest).
    Days,
}

/// What a route needs before the party can take it. Both empty: it is always open.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Needs {
    /// A flag that must be set (a bridge repaired, a pass cleared). Empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub flag: String,
    /// An item the hero must carry (a map, a permit). Empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
    /// What players read while the route is closed ("The bridge is down."). Empty: the game says
    /// the item that is missing, or that the way is closed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

impl Needs {
    pub fn is_empty(&self) -> bool {
        self.flag.is_empty() && self.item.is_empty()
    }
}

/// An encounter table on the way: of a route, or of a terrain (for its routes without one). Its
/// monsters are picked as an encounter zone's are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Encounters {
    /// The monsters met (character definitions) and how many: with a fixed group all of them,
    /// with a difficulty at most that many of each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub monsters: Vec<EncounterEntry>,
    /// The listed monsters as they are (*Fixed group*), or a group picked from them for the
    /// party's level and size (*Low*, *Moderate*, *High*: the SRD 5.2.1's encounter difficulties).
    pub difficulty: Difficulty,
    /// The chance of an encounter in each stretch of the journey, in percent. A shorter last
    /// stretch has a smaller chance (a six-hour road with 50 % a day: about 16 %).
    pub chance: f32,
    /// How long a stretch is, in hours of the journey: 24 = the chance is per day.
    pub every: f32,
}

impl Default for Encounters {
    fn default() -> Self {
        Encounters { monsters: Vec::new(), difficulty: Difficulty::Fixed, chance: 25.0, every: 24.0 }
    }
}

impl Encounters {
    /// No monsters: no encounters.
    pub fn is_empty(&self) -> bool {
        self.monsters.is_empty()
    }
}

/// A kind of land on a world map: the battle map its encounters are fought on and its encounter
/// table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Terrain {
    /// The terrain as routes name it ("road", "forest track"). Empty: every terrain without an
    /// entry of its own (the fallback).
    pub terrain: String,
    /// The small map an encounter on it is fought on: a spawn point for the party, a *Spawn* zone
    /// for the monsters and a *World exit* zone as the way on (or back).
    pub battle_map: String,
    /// The spawn point there where the party arrives ("" = the map's first spawn point).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spawn: String,
    /// The *Spawn* zone whose tiles the monsters stand on ("" = the zone named "foes").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub foes: String,
    /// The encounters on routes of this terrain that have no table of their own.
    #[serde(skip_serializing_if = "Encounters::is_empty")]
    pub encounters: Encounters,
}

impl Terrain {
    /// The monsters' zone on the battle map.
    pub fn foes_zone(&self) -> &str {
        if self.foes.is_empty() {
            "foes"
        } else {
            &self.foes
        }
    }
}

/// When an event on the way happens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum When {
    /// At a share of the journey, counted from where it started (0.5 = halfway).
    Share { share: f32 },
    /// After so many hours on the way.
    After { hours: f32 },
    /// By chance: `chance` percent in each stretch of `every` hours of the journey (24 = a day).
    Chance { chance: f32, every: f32 },
}

impl Default for When {
    fn default() -> Self {
        When::Share { share: 0.5 }
    }
}

/// An event on the way: a common event or a script function, run while the journey waits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RouteEvent {
    /// The event's id, unique on its route (it runs once a journey).
    pub id: String,
    /// When on the way it happens.
    pub when: When,
    /// The common event it runs ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub common: String,
    /// The script function it runs ("" = none), after the common event.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub function: String,
    /// It happens only when these hold (checked when its time comes).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<crate::events::Condition>,
    /// It happens once in a game, not on every journey.
    pub once: bool,
}

/// A place on a world map: a point, and the game map it leads to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Place {
    /// The place's id, unique on its world map (routes and scripts name it).
    pub id: String,
    /// Its name on the map (translated).
    pub name: String,
    /// A line or two shown when it is picked (translated).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Where it lies on the world map, in the world's points from the top-left corner.
    pub x: f32,
    pub y: f32,
    /// The game map arriving here leads to.
    pub map: String,
    /// The spawn point on that map where the party arrives ("" = the map's first spawn point).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spawn: String,
    /// Known from the start. Otherwise it shows once discovered: the party entered its map, a
    /// *World exit* or *Open world map* named it, or a script made it known (`know_place`).
    pub known: bool,
    /// Passage sold here, or vehicles hired out, for one journey from here (a ship's passage, a
    /// horse for hire).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub passage: Vec<crate::vehicles::Passage>,
}

impl Default for Place {
    fn default() -> Self {
        Place { id: String::new(), name: String::new(), description: String::new(), x: 0.0, y: 0.0, map: String::new(), spawn: String::new(), known: true, passage: Vec::new() }
    }
}

/// Where a route ends at one of its places, when that is not the place's own arrival point: the
/// ship lands at the quay, the road comes in at the gate.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Landing {
    /// The map the party arrives on ("" = the place's map).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub map: String,
    /// The spawn point on that map ("" = the place's spawn point; on a map of its own, the
    /// map's first spawn point).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spawn: String,
}

impl Landing {
    /// Nothing set: the place's own arrival point.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty() && self.spawn.is_empty()
    }
}

/// A route between two places: travelled both ways.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Route {
    /// The route's id, unique on its world map ("road_to_harbour").
    pub id: String,
    /// The place at one end (its id; the route is travelled both ways).
    pub from: String,
    /// The place at the other end.
    pub to: String,
    /// The points it bends through on its way from `from` to `to` (none: a straight line).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Point>,
    /// How long the journey takes, in `unit`s.
    pub time: f32,
    pub unit: TimeUnit,
    /// The kind of land it crosses ("road", "forest", "hills"): shown with its time.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub terrain: String,
    /// Who can travel it: *foot* (the party walking) and the kinds of vehicles (land, river, sea,
    /// or your own). Empty: on foot and mounted (land), as a road.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vehicles: Vec<String>,
    /// What it needs to be taken (a flag, an item).
    #[serde(skip_serializing_if = "Needs::is_empty")]
    pub needs: Needs,
    /// Its own encounter table (no monsters: its terrain's).
    #[serde(skip_serializing_if = "Encounters::is_empty")]
    pub encounters: Encounters,
    /// What happens on the way: at a point of the journey or by chance.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<RouteEvent>,
    /// Where the party arrives when it travels this route to its `from` place (nothing set: the
    /// place's own arrival point).
    #[serde(skip_serializing_if = "Landing::is_empty")]
    pub from_arrival: Landing,
    /// Where the party arrives when it travels this route to its `to` place (nothing set: the
    /// place's own arrival point).
    #[serde(skip_serializing_if = "Landing::is_empty")]
    pub to_arrival: Landing,
}

impl Default for Route {
    fn default() -> Self {
        Route { id: String::new(), from: String::new(), to: String::new(), points: Vec::new(), time: 4.0, unit: TimeUnit::Hours, terrain: "road".into(), vehicles: Vec::new(), needs: Needs::default(), encounters: Encounters::default(), events: Vec::new(), from_arrival: Landing::default(), to_arrival: Landing::default() }
    }
}

/// The hours of travel in a day of a route counted in days (the SRD's day of travel).
pub const TRAVEL_HOURS_A_DAY: f32 = 8.0;

impl Route {
    /// The map and the spawn point a journey along this route to `place` (one of its ends, the
    /// place's own `map` and `spawn` given) arrives at: the route's arrival point for that end
    /// where it names one, else the place's. A map of the route's own without a spawn point: the
    /// map's first.
    pub fn arrival_at(&self, place: &Place) -> (String, String) {
        let l = if place.id == self.to { &self.to_arrival } else if place.id == self.from { &self.from_arrival } else { return (place.map.clone(), place.spawn.clone()) };
        match (l.map.is_empty() || l.map == place.map, l.spawn.is_empty()) {
            (true, true) => (place.map.clone(), place.spawn.clone()),
            (true, false) => (place.map.clone(), l.spawn.clone()),
            (false, _) => (l.map.clone(), l.spawn.clone()),
        }
    }

    /// The clock's hours the journey takes.
    pub fn hours(&self) -> f32 {
        match self.unit {
            TimeUnit::Hours => self.time.max(0.0),
            TimeUnit::Days => self.time.max(0.0) * 24.0,
        }
    }

    /// Whether the kind `kind` can travel it ([`crate::vehicles::FOOT`] = on foot).
    pub fn allows(&self, kind: &str) -> bool {
        if self.vehicles.is_empty() {
            kind == crate::vehicles::FOOT || kind == crate::vehicles::LAND
        } else {
            self.vehicles.iter().any(|k| k == kind)
        }
    }

    /// The kinds that can travel it ([`Route::vehicles`], or on foot and land).
    pub fn kinds(&self) -> Vec<String> {
        if self.vehicles.is_empty() {
            vec![crate::vehicles::FOOT.into(), crate::vehicles::LAND.into()]
        } else {
            self.vehicles.clone()
        }
    }

    /// Whether it joins `a` and `b` (either way).
    pub fn joins(&self, a: &str, b: &str) -> bool {
        (self.from == a && self.to == b) || (self.from == b && self.to == a)
    }

    /// The other end seen from `place` (`None`: the route doesn't start or end there).
    pub fn other_end(&self, place: &str) -> Option<&str> {
        if self.from == place {
            Some(&self.to)
        } else if self.to == place {
            Some(&self.from)
        } else {
            None
        }
    }

    /// The hours spent walking between hour `before` and hour `after` of a journey along it (a
    /// route in days walks the first [`TRAVEL_HOURS_A_DAY`] of each day and camps the rest).
    pub fn walked_between(&self, before: f32, after: f32) -> f32 {
        match self.unit {
            TimeUnit::Hours => (after - before).max(0.0),
            TimeUnit::Days => {
                let walked = |t: f32| {
                    let days = (t / 24.0).floor();
                    days * TRAVEL_HOURS_A_DAY + (t - days * 24.0).min(TRAVEL_HOURS_A_DAY)
                };
                (walked(after) - walked(before)).max(0.0)
            }
        }
    }
}

/// A world map: a picture with places on it and the routes between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct WorldMapDef {
    pub id: String,
    /// The world's name (the travel screen's title, translated).
    pub name: String,
    /// The picture of the world (a PNG of the project, e.g. `textures/world.png`), stretched over
    /// the world's size. Empty: plain parchment.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// The music of the journey (a sound's id): it plays while the travel screen of this world map is open and the party
    /// travels. Where the party arrives, the map's own music takes over. Empty: what played before goes on.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub music: String,
    /// The world's width in points (a place's point is measured in these from the top-left
    /// corner). With a picture, give the picture's size in pixels to measure points in its pixels.
    pub width: f32,
    /// The world's height in points.
    pub height: f32,
    /// The places on it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
    /// The routes between the places.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
    /// The kinds of land its routes cross: the battle map encounters on each are fought on and
    /// its encounter table (one with no terrain named: every other terrain's).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terrains: Vec<Terrain>,
}

impl Default for WorldMapDef {
    fn default() -> Self {
        WorldMapDef { id: String::new(), name: String::new(), picture: String::new(), music: String::new(), width: 1024.0, height: 768.0, places: Vec::new(), routes: Vec::new(), terrains: Vec::new() }
    }
}

impl WorldMapDef {
    /// A new one as the editor creates it.
    pub fn fresh(id: &str) -> Self {
        WorldMapDef { id: id.into(), name: "New world map".into(), ..Default::default() }
    }

    pub fn place(&self, id: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.id == id)
    }

    pub fn route(&self, id: &str) -> Option<&Route> {
        self.routes.iter().find(|r| r.id == id)
    }

    /// The route from `a` to `b` (the first that joins them).
    pub fn route_between(&self, a: &str, b: &str) -> Option<&Route> {
        self.routes.iter().find(|r| r.joins(a, b))
    }

    /// Every route from `a` to `b` (a road and a river may join the same places).
    pub fn routes_between<'a>(&'a self, a: &'a str, b: &'a str) -> impl Iterator<Item = &'a Route> + 'a {
        self.routes.iter().filter(move |r| r.joins(a, b))
    }

    /// The route from `a` to `b` the kind `kind` can travel (the first).
    pub fn route_for(&self, a: &str, b: &str, kind: &str) -> Option<&Route> {
        self.routes.iter().find(|r| r.joins(a, b) && r.allows(kind))
    }

    /// The place whose map is `map` (the first; `None` when no place leads there).
    pub fn place_on_map(&self, map: &str) -> Option<&Place> {
        self.places.iter().find(|p| !map.is_empty() && p.map == map)
    }

    /// The entry of terrain `terrain`: its own, else the one with no terrain named.
    pub fn terrain(&self, terrain: &str) -> Option<&Terrain> {
        self.terrains.iter().find(|t| !t.terrain.is_empty() && t.terrain == terrain).or_else(|| self.terrains.iter().find(|t| t.terrain.is_empty()))
    }

    /// The encounter tables rolled on `route` travelled with `vehicle` (`None`: on foot), each with
    /// its roll's name (`Roll::what`): the route's ("": its own, else its terrain's) and the
    /// vehicle's ([`crate::vehicles::VEHICLE_ROLL`]), beside it or instead of it as the vehicle
    /// says. Empty: no encounters there. The one place that chooses the tables.
    pub fn encounters_of<'a>(&'a self, route: &'a Route, vehicle: Option<&'a crate::vehicles::VehicleDef>) -> Vec<(&'static str, &'a Encounters)> {
        let own = vehicle.map(|v| (&v.encounters, v.table)).filter(|(e, _)| !e.is_empty());
        let mut out = Vec::new();
        if !matches!(own, Some((_, crate::vehicles::TableUse::Instead))) {
            let route_table = if route.encounters.is_empty() { self.terrain(&route.terrain).map(|t| &t.encounters).filter(|e| !e.is_empty()) } else { Some(&route.encounters) };
            out.extend(route_table.map(|t| ("", t)));
        }
        out.extend(own.map(|(e, _)| (crate::vehicles::VEHICLE_ROLL, e)));
        out
    }

    /// The encounter table of the roll `what` on `route` with `vehicle` (see [`WorldMapDef::encounters_of`]).
    pub fn encounter_table<'a>(&'a self, route: &'a Route, vehicle: Option<&'a crate::vehicles::VehicleDef>, what: &str) -> Option<&'a Encounters> {
        self.encounters_of(route, vehicle).into_iter().find(|(w, _)| *w == what).map(|(_, t)| t)
    }

    /// Whether a roll's name is an encounter table's ("" or the vehicle's), not an event's.
    pub fn is_encounter_roll(what: &str) -> bool {
        what.is_empty() || what == crate::vehicles::VEHICLE_ROLL
    }

    /// The maps its terrains' encounters are fought on.
    pub fn battle_maps(&self) -> impl Iterator<Item = &str> {
        self.terrains.iter().map(|t| t.battle_map.as_str()).filter(|m| !m.is_empty())
    }

    /// The points of `route` as a line, from `from`'s point to `to`'s (`None` when one of its
    /// places is missing), turned round when the journey goes the other way (`from` = the
    /// route's `to`).
    pub fn route_line(&self, route: &Route, from: &str) -> Option<Vec<Point>> {
        let (a, b) = (self.place(&route.from)?, self.place(&route.to)?);
        let mut line = vec![Point { x: a.x, y: a.y }];
        line.extend(route.points.iter().copied());
        line.push(Point { x: b.x, y: b.y });
        if from == route.to && from != route.from {
            line.reverse();
        }
        Some(line)
    }
}

/// The point `t` (0..1) of the way along `line`, measured by length.
pub fn along(line: &[Point], t: f32) -> Point {
    let Some(first) = line.first() else { return Point::default() };
    let len = |a: &Point, b: &Point| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let total: f32 = line.windows(2).map(|w| len(&w[0], &w[1])).sum();
    if total <= 0.0 {
        return *first;
    }
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in line.windows(2) {
        let l = len(&w[0], &w[1]);
        if left <= l && l > 0.0 {
            let k = left / l;
            return Point { x: w[0].x + (w[1].x - w[0].x) * k, y: w[0].y + (w[1].y - w[0].y) * k };
        }
        left -= l;
    }
    *line.last().unwrap_or(first)
}

/// Where the party is on a world map (`WorldState.travel.place`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorldPlace {
    /// The world map.
    pub world: String,
    /// The place on it.
    pub place: String,
}

/// A journey under way (`WorldState.travel.journey`): saved, so a game loaded in the middle of one goes
/// on with it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Journey {
    /// The world map, the route and the way it is travelled (from one place to the other).
    pub world: String,
    pub route: String,
    pub from: String,
    pub to: String,
    /// The hours it takes, and the hours behind the party.
    pub hours: f32,
    pub done: f32,
    /// Hours the party waits before it walks on (an event's delay): on the clock, not on the way.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub delay: f32,
    /// Turned back toward the place it started from (an event, a flight): nothing more happens on
    /// the way.
    #[serde(skip_serializing_if = "is_false")]
    pub back: bool,
    /// The way when it no longer follows its route from `from` (turned back, a detour): the line
    /// from where it started (or turned) to where it ends; `leg_share` of it was behind the party
    /// at hour `leg_from` of the journey, when this way was taken.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<Point>,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub leg_share: f32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub leg_from: f32,
    /// The chances on the way, rolled stretch by stretch.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<Roll>,
    /// The route's events that ran on this journey (their ids).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ran: Vec<String>,
    /// The encounter it stopped for, fought on a battle map; the journey goes on once it is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fight: Option<RoadFight>,
    /// The vehicle it is made with (`None`: on foot).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle: Option<crate::vehicles::JourneyVehicle>,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// A chance on the way (the route's encounters, or an event by chance), rolled stretch by stretch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Roll {
    /// What it is: "" = an encounter of the route's table, `@vehicle` one of the vehicle's, else
    /// the id of the route's event.
    pub what: String,
    /// The hour of the journey its next stretch starts (rolled when the party gets there).
    pub next: f32,
    /// The hour of the journey it happens, when the last roll came up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<f32>,
}

/// An encounter on the way, fought on a battle map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RoadFight {
    /// The battle map, the spawn point the party arrived at and the monsters' zone.
    pub map: String,
    pub spawn: String,
    pub foes: String,
    /// The monsters still standing (character definitions; written again when the game is saved).
    pub group: Vec<String>,
    /// The table's difficulty and the XP budget the group was picked within.
    pub difficulty: Difficulty,
    pub budget: u32,
    /// Won: the way is clear (the party takes the road on when it leaves the battle map).
    pub clear: bool,
}

impl Journey {
    /// How far it has come (0..1).
    pub fn progress(&self) -> f32 {
        if self.hours <= 0.0 {
            1.0
        } else {
            (self.done / self.hours).clamp(0.0, 1.0)
        }
    }

    pub fn finished(&self) -> bool {
        // (Steps of a frame's hours add up a hair short of the whole.)
        self.done >= self.hours - 1e-3 && self.delay <= 1e-4
    }

    /// The way it takes on world map `w`, from where it started (or turned) to where it ends.
    pub fn line_of(&self, w: &WorldMapDef) -> Option<Vec<Point>> {
        if !self.line.is_empty() {
            return Some(self.line.clone());
        }
        w.route_line(w.route(&self.route)?, &self.from)
    }

    /// The share of its way behind the party (by the hours walked: on a road of days the party
    /// stands still while it camps).
    fn share(&self, w: &WorldMapDef) -> f32 {
        let r = w.route(&self.route).cloned().unwrap_or_default();
        let whole = r.walked_between(self.leg_from, self.hours);
        let part = if whole > 0.0 {
            r.walked_between(self.leg_from, self.done) / whole
        } else if self.hours > self.leg_from {
            (self.done - self.leg_from) / (self.hours - self.leg_from)
        } else {
            1.0
        };
        (self.leg_share + (1.0 - self.leg_share) * part.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }

    /// Where the party is on world map `w`.
    pub fn mark(&self, w: &WorldMapDef) -> Option<Point> {
        self.line_of(w).map(|line| along(&line, self.share(w)))
    }

    /// The party waits `hours` more before it walks on.
    pub fn delay_by(&mut self, hours: f32) {
        self.delay += hours.max(0.0);
    }

    /// The journey turns back: the way walked so far, back to the place it started from, takes the
    /// hours it took. Nothing more happens on the way.
    pub fn turn_back(&mut self, w: &WorldMapDef) {
        if self.back {
            return;
        }
        let Some(line) = self.line_of(w) else { return };
        let mut way = part_of(&line, self.share(w));
        way.reverse();
        self.line = way;
        (self.leg_share, self.leg_from) = (0.0, self.done);
        self.hours = self.done * 2.0;
        self.to = self.from.clone();
        self.back = true;
        self.rolls.clear();
        self.fight = None;
    }

    /// The journey ends at `place` of world map `w` instead (a detour): from where the party is,
    /// a straight way there taking `hours` (`None`: the hours that were left). False when `w` has
    /// no such place.
    pub fn detour(&mut self, w: &WorldMapDef, place: &str, hours: Option<f32>) -> bool {
        let (Some(p), Some(line)) = (w.place(place), self.line_of(w)) else { return false };
        let mut way = part_of(&line, self.share(w));
        let here = way.last().copied().unwrap_or_default();
        let (walked, rest) = (length(&way), ((p.x - here.x).powi(2) + (p.y - here.y).powi(2)).sqrt());
        way.push(Point { x: p.x, y: p.y });
        self.line = way;
        self.leg_share = if walked + rest > 0.0 { walked / (walked + rest) } else { 0.0 };
        self.leg_from = self.done;
        let left = hours.unwrap_or(self.hours - self.done).max(0.0);
        self.hours = self.done + left;
        self.to = place.to_string();
        true
    }
}

/// The length of a line.
fn length(line: &[Point]) -> f32 {
    line.windows(2).map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()).sum()
}

/// The first `t` (0..1) of `line` by length, ending at the point `t` of the way.
pub fn part_of(line: &[Point], t: f32) -> Vec<Point> {
    let end = along(line, t);
    let mut left = t.clamp(0.0, 1.0) * length(line);
    let mut out = Vec::new();
    for w in line.windows(2) {
        out.push(w[0]);
        let l = ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        if left <= l {
            break;
        }
        left -= l;
    }
    if out.is_empty() {
        out.extend(line.first().copied());
    }
    if out.last() != Some(&end) {
        out.push(end);
    }
    out
}

/// Rolls the stretch of a journey that starts at hour `start` (of `hours` in all) and is `every`
/// hours long, with `chance` percent: the hour of the journey something happens in it, or
/// `None`. A shorter last stretch has a smaller chance (the same chance an hour: 1 − (1 − p) ^
/// (its hours / `every`)). `random` gives numbers in 0..1.
pub fn roll_stretch(chance: f32, every: f32, start: f32, hours: f32, random: &mut dyn FnMut() -> f32) -> Option<f32> {
    let every = every.max(0.1);
    let len = every.min(hours - start);
    if len <= 1e-4 {
        return None;
    }
    let p = (chance / 100.0).clamp(0.0, 1.0);
    let p = 1.0 - (1.0 - p).powf(len / every);
    (random() < p).then(|| start + random() * len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_its_own_arrival_point_at_either_end() {
        let mut w = world();
        w.places[1].spawn = "gate".into();
        let harbour = w.places[1].clone();
        let village = w.places[0].clone();
        // Nothing set: the place's own.
        assert_eq!(w.routes[0].arrival_at(&harbour), ("harbour".to_string(), "gate".to_string()));
        // A spawn point on the place's map; the other end keeps the place's.
        w.routes[0].to_arrival = Landing { map: String::new(), spawn: "quay".into() };
        assert_eq!(w.routes[0].arrival_at(&harbour), ("harbour".to_string(), "quay".to_string()));
        assert_eq!(w.routes[0].arrival_at(&village), ("village".to_string(), String::new()));
        // Another map: its spawn point, or its first when none is named (never the place's, which is on another map).
        w.routes[0].from_arrival = Landing { map: "village_dock".into(), spawn: String::new() };
        assert_eq!(w.routes[0].arrival_at(&village), ("village_dock".to_string(), String::new()));
        // Written only when set, and read back.
        let text = ron::to_string(&w.routes[0]).unwrap();
        assert!(text.contains("to_arrival") && text.contains("from_arrival"), "{text}");
        assert_eq!(ron::from_str::<Route>(&text).unwrap(), w.routes[0]);
        assert!(!ron::to_string(&world().routes[0]).unwrap().contains("arrival"));
    }

    fn world() -> WorldMapDef {
        let p = |id: &str, x: f32, y: f32| Place { id: id.into(), name: id.into(), x, y, map: id.into(), ..Default::default() };
        WorldMapDef {
            id: "region".into(),
            places: vec![p("village", 0.0, 0.0), p("harbour", 100.0, 0.0)],
            routes: vec![Route { id: "road".into(), from: "village".into(), to: "harbour".into(), points: vec![Point { x: 50.0, y: 50.0 }], time: 2.0, unit: TimeUnit::Days, ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn a_route_is_a_line_through_its_points_either_way() {
        let w = world();
        let r = w.route("road").unwrap();
        assert!(r.joins("harbour", "village") && w.route_between("harbour", "village").is_some());
        assert_eq!(r.other_end("harbour"), Some("village"));
        let line = w.route_line(r, "village").unwrap();
        assert_eq!(line.len(), 3);
        assert_eq!(along(&line, 0.0), Point { x: 0.0, y: 0.0 });
        assert_eq!(along(&line, 0.5), Point { x: 50.0, y: 50.0 });
        assert_eq!(along(&line, 1.0), Point { x: 100.0, y: 0.0 });
        let back = w.route_line(r, "harbour").unwrap();
        assert_eq!(along(&back, 0.0), Point { x: 100.0, y: 0.0 });
        assert_eq!(r.hours(), 48.0);
    }

    #[test]
    fn days_of_travel_walk_eight_hours_and_camp() {
        let w = world();
        let r = w.route("road").unwrap();
        assert_eq!(r.walked_between(0.0, 6.0), 6.0);
        assert_eq!(r.walked_between(0.0, 20.0), 8.0);
        assert_eq!(r.walked_between(20.0, 30.0), 6.0);
        assert_eq!(r.walked_between(0.0, 48.0), 16.0);
        let hours = Route { unit: TimeUnit::Hours, time: 12.0, ..Default::default() };
        assert_eq!(hours.walked_between(2.0, 12.0), 10.0);
    }

    /// A project without `defs/world_maps.ron` (before 0.38) has none; one with the file reads it.
    #[test]
    fn projects_without_world_maps_load() {
        let none = crate::project::parse_defs(|_| Ok(None)).unwrap();
        assert!(none.world_maps.is_empty());
        let some = crate::project::parse_defs(|n| Ok((n == "world_maps").then(|| "[(id: \"region\", name: \"The region\")]".to_string()))).unwrap();
        assert_eq!(some.world_map("region").map(|w| w.name.as_str()), Some("The region"));
    }

    /// A route's encounters are its own, else its terrain's, else the fallback terrain's; a world
    /// map and a journey of part 1 (without tables, terrains, events) read as before.
    #[test]
    fn encounter_tables_come_from_the_route_or_its_terrain() {
        let mut w = world();
        let wolves = Encounters { monsters: vec![EncounterEntry { character: "wolf".into(), count: 2 }], ..Default::default() };
        let r = w.route("road").unwrap().clone();
        assert!(w.encounters_of(&r, None).is_empty() && w.terrain("road").is_none());
        w.terrains.push(Terrain { terrain: String::new(), battle_map: "clearing".into(), ..Default::default() });
        assert_eq!(w.terrain("road").map(|t| t.battle_map.as_str()), Some("clearing"), "the fallback");
        assert!(w.encounters_of(&r, None).is_empty(), "the fallback has no table");
        w.terrains.push(Terrain { terrain: "road".into(), battle_map: "road_fight".into(), encounters: wolves.clone(), ..Default::default() });
        assert_eq!(w.terrain("road").map(|t| (t.battle_map.as_str(), t.foes_zone())), Some(("road_fight", "foes")));
        assert_eq!(w.encounters_of(&r, None), vec![("", &wolves)]);
        let own = Route { encounters: Encounters { monsters: vec![EncounterEntry { character: "outlaw".into(), count: 1 }], chance: 50.0, ..Default::default() }, ..r.clone() };
        assert_eq!(w.encounters_of(&own, None).first().map(|e| e.1.chance), Some(50.0));
        assert_eq!(w.battle_maps().collect::<Vec<_>>(), vec!["clearing", "road_fight"]);
        let old: WorldMapDef = ron::from_str("(id: \"w\", routes: [(id: \"r\", from: \"a\", to: \"b\")])").unwrap();
        assert!(old.terrains.is_empty() && old.routes[0].encounters.is_empty() && old.routes[0].events.is_empty());
        let j: Journey = ron::from_str("(world: \"w\", route: \"r\", from: \"a\", to: \"b\", hours: 6.0, done: 2.5)").unwrap();
        assert!(j.fight.is_none() && j.rolls.is_empty() && !j.back && j.delay == 0.0 && j.line.is_empty() && j.vehicle.is_none());
        assert!(old.routes[0].vehicles.is_empty() && old.routes[0].allows(crate::vehicles::FOOT) && old.places.iter().all(|p| p.passage.is_empty()), "a part 1 route is a road");
        // Written back, what is empty stays out.
        let text = crate::project::ron_text(&w).unwrap();
        assert!(!text.contains("events") && !text.contains("spawn:"), "{text}");
        assert_eq!(ron::from_str::<WorldMapDef>(&text).unwrap(), w);
    }

    /// Turned back, a journey walks the way it came back to its start in the hours it took; a
    /// detour goes straight from where the party is to another place; the mark doesn't jump.
    #[test]
    fn a_journey_turns_back_or_takes_a_detour() {
        let mut w = world();
        w.places.push(Place { id: "cove".into(), x: 50.0, y: 100.0, known: false, ..Default::default() });
        w.routes[0].unit = TimeUnit::Hours;
        w.routes[0].time = 8.0;
        let start = Journey { world: "region".into(), route: "road".into(), from: "village".into(), to: "harbour".into(), hours: 8.0, done: 4.0, ..Default::default() };
        // Halfway along village (0,0) -> (50,50) -> harbour (100,0): at the bend.
        let here = start.mark(&w).unwrap();
        assert!((here.x - 50.0).abs() < 0.01 && (here.y - 50.0).abs() < 0.01, "{here:?}");
        let mut back = start.clone();
        back.turn_back(&w);
        assert_eq!((back.to.as_str(), back.hours, back.done, back.back), ("village", 8.0, 4.0, true));
        assert_eq!(back.mark(&w), Some(here), "it turns where it stands");
        back.done = 6.0;
        let p = back.mark(&w).unwrap();
        assert!((p.x - 25.0).abs() < 0.01 && (p.y - 25.0).abs() < 0.01, "halfway back: {p:?}");
        back.done = 8.0;
        assert_eq!(back.mark(&w), Some(Point { x: 0.0, y: 0.0 }));
        let mut once = back.clone();
        once.turn_back(&w);
        assert_eq!(once, back, "turned back once");

        let mut detour = start.clone();
        assert!(!detour.detour(&w, "nowhere", None));
        assert!(detour.detour(&w, "cove", Some(2.0)));
        assert_eq!((detour.to.as_str(), detour.hours, detour.done), ("cove", 6.0, 4.0));
        let p = detour.mark(&w).unwrap();
        assert!((p.x - 50.0).abs() < 0.01 && (p.y - 50.0).abs() < 0.01, "no jump: {p:?}");
        detour.done = 5.0;
        let p = detour.mark(&w).unwrap();
        assert!((p.x - 50.0).abs() < 0.01 && (p.y - 75.0).abs() < 0.5, "on the way to the cove: {p:?}");
        // Delays come first and keep the journey from finishing.
        detour.done = 6.0;
        detour.delay_by(3.0);
        assert!(!detour.finished());
        detour.delay = 0.0;
        assert!(detour.finished());
    }

    /// A vehicle's own table is rolled beside the route's or instead of it; one without a table
    /// leaves the route's alone. Routes between the same places are told apart by their kinds.
    #[test]
    fn the_tables_chosen_with_a_vehicle() {
        use crate::vehicles::{TableUse, VehicleDef, VEHICLE_ROLL};
        let mut w = world();
        let wolves = Encounters { monsters: vec![EncounterEntry { character: "wolf".into(), count: 2 }], ..Default::default() };
        let pirates = Encounters { monsters: vec![EncounterEntry { character: "outlaw".into(), count: 3 }], chance: 40.0, ..Default::default() };
        w.routes[0].encounters = wolves.clone();
        let r = w.routes[0].clone();
        let plain = VehicleDef::fresh("cart");
        assert_eq!(w.encounters_of(&r, Some(&plain)), vec![("", &wolves)], "no table of its own: the route's");
        let ship = VehicleDef { encounters: pirates.clone(), table: TableUse::Beside, ..VehicleDef::fresh("ship") };
        assert_eq!(w.encounters_of(&r, Some(&ship)), vec![("", &wolves), (VEHICLE_ROLL, &pirates)]);
        assert_eq!(w.encounter_table(&r, Some(&ship), VEHICLE_ROLL), Some(&pirates));
        let alone = VehicleDef { table: TableUse::Instead, ..ship };
        assert_eq!(w.encounters_of(&r, Some(&alone)), vec![(VEHICLE_ROLL, &pirates)]);
        assert!(w.encounter_table(&r, Some(&alone), "").is_none());
        assert!(WorldMapDef::is_encounter_roll("") && WorldMapDef::is_encounter_roll(VEHICLE_ROLL) && !WorldMapDef::is_encounter_roll("storm"));
        // A river beside the road: each kind finds its own.
        w.routes.push(Route { id: "brook".into(), from: "harbour".into(), to: "village".into(), vehicles: vec!["river".into()], ..Default::default() });
        assert_eq!(w.routes_between("village", "harbour").count(), 2);
        assert_eq!(w.route_for("village", "harbour", "foot").map(|r| r.id.as_str()), Some("road"));
        assert_eq!(w.route_for("village", "harbour", "river").map(|r| r.id.as_str()), Some("brook"));
        assert!(w.route_for("village", "harbour", "sea").is_none());
    }

    #[test]
    fn a_world_map_reads_with_only_its_id() {
        let w: WorldMapDef = ron::from_str("(id: \"w\", places: [(id: \"a\", map: \"village\")], routes: [(id: \"r\", from: \"a\", to: \"b\")])").unwrap();
        assert_eq!((w.width, w.height), (1024.0, 768.0));
        assert!(w.places[0].known);
        assert_eq!((w.routes[0].time, w.routes[0].unit, w.routes[0].terrain.as_str()), (4.0, TimeUnit::Hours, "road"));
        // Written back, the defaults stay out.
        let text = crate::project::ron_text(&w).unwrap();
        assert!(!text.contains("needs") && !text.contains("picture"), "{text}");
        assert_eq!(ron::from_str::<WorldMapDef>(&text).unwrap(), w);
    }
}
