//! Mounts and vehicles (`defs/vehicles.ron`, 0.38): what carries the party on a world map's
//! journeys (`worldmaps.rs`) — a horse, a cart, a river boat, a ship. A vehicle is for travel only:
//! its picture is the party's mark on the travel screen, it is never ridden on ordinary maps or in
//! fights. It has a *kind* (land, river, sea or the creator's own name), and a route says which
//! kinds can travel it (`Route::vehicles`: a road on foot or mounted, a river only by boat, the sea
//! only by ship). Its speed divides a route's time, it carries so many and so much, it may have an
//! encounter table of its own (beside or instead of the route's) and, when the project's rules
//! count upkeep, a cost a day.
//!
//! The party owns vehicles (bought in a shop, given by the story or a script), each lying at a
//! place of a world map where the party left it (`WorldState.travel.vehicles`); a place may also sell
//! passage or hire out a vehicle for one journey (`Place::passage`). The travel screen
//! (`runtime/travel.rs`) offers the ways there are and plays the journey with the one chosen
//! (`Journey::vehicle`).

use serde::{Deserialize, Serialize};

use crate::worldmaps::Encounters;

/// The party on foot: the kind a route without kinds of its own takes, with [`LAND`].
pub const FOOT: &str = "foot";
/// Mounts and carts: horses, mules, wagons.
pub const LAND: &str = "land";
/// Boats on rivers and lakes.
pub const RIVER: &str = "river";
/// Ships at sea.
pub const SEA: &str = "sea";

/// The roll of a vehicle's own encounter table on a journey (`Roll::what`; the route's is "").
pub const VEHICLE_ROLL: &str = "@vehicle";

/// How a vehicle's encounter table goes with the route's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TableUse {
    /// Both are rolled, each with its own chance.
    #[default]
    Beside,
    /// Only the vehicle's is rolled on its journeys (the route's monsters don't reach a ship).
    Instead,
}

/// An item a vehicle uses up a day (fodder, the crew's rations).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Supply {
    pub item: String,
    pub count: u32,
}

/// What a vehicle costs a day when the project's rules count upkeep (*Rules*, *Upkeep of
/// vehicles*).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Upkeep {
    /// Money a day (a stable, a crew's pay), in copper pieces.
    pub money: u32,
    /// Items a day, taken from the hero's bag (fodder, rations).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Supply>,
    /// Also paid while it waits where the party left it (each midnight). Unpaid days are owed and
    /// must be paid before it travels again.
    pub waiting: bool,
}

impl Upkeep {
    /// It costs nothing.
    pub fn is_empty(&self) -> bool {
        self.money == 0 && self.items.iter().all(|s| s.item.is_empty() || s.count == 0)
    }
}

/// A mount or vehicle for journeys on world maps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct VehicleDef {
    pub id: String,
    /// Its name as players read it ("Riding horse", "The Gull").
    pub name: String,
    /// A line or two about it (the travel screen, a shop).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// What it travels on: land (a horse, a cart), river (a boat), sea (a ship), or a kind of your
    /// own. Routes name the kinds that can travel them.
    pub kind: String,
    /// How fast it is: a route's time is divided by it (2 = a journey in half the time).
    pub speed: f32,
    /// How many of the party it carries, the hero and the companions (0 = any number).
    pub seats: u32,
    /// How much the hero may carry along, in pounds (0 = any load).
    pub load: f32,
    /// What it costs to buy, in copper pieces (a shop's ware without a price of its own).
    pub price: u32,
    /// Its picture on the world map, the party's mark while it travels and where it waits: a
    /// picture file of the project (up to 64 x 64 pixels; the default place is
    /// `icons/vehicles/<id>.png`).
    pub picture: String,
    /// Its own encounter table on its journeys (a ship's: pirates, a sea monster). None: the
    /// route's alone.
    #[serde(skip_serializing_if = "Encounters::is_empty")]
    pub encounters: Encounters,
    /// Whether its table is rolled beside the route's, or instead of it.
    pub table: TableUse,
    /// What a day costs when the rules count upkeep.
    #[serde(skip_serializing_if = "Upkeep::is_empty")]
    pub upkeep: Upkeep,
}

impl Default for VehicleDef {
    fn default() -> Self {
        VehicleDef { id: String::new(), name: String::new(), description: String::new(), kind: LAND.into(), speed: 1.0, seats: 0, load: 0.0, price: 0, picture: String::new(), encounters: Encounters::default(), table: TableUse::Beside, upkeep: Upkeep::default() }
    }
}

impl VehicleDef {
    /// A new one as the editor creates it.
    pub fn fresh(id: &str) -> Self {
        VehicleDef { id: id.into(), name: "New vehicle".into(), ..Default::default() }
    }

    /// The clock's hours a journey of `hours` (on foot) takes with it.
    pub fn hours(&self, hours: f32) -> f32 {
        hours / self.speed.max(0.05)
    }
}

/// The hours a journey of `hours` (the route's) takes with `vehicle` (`None`: on foot).
pub fn journey_hours(hours: f32, vehicle: Option<&VehicleDef>) -> f32 {
    vehicle.map_or(hours, |v| v.hours(hours))
}

/// What a place sells: passage on a vehicle, or a vehicle hired out, for one journey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Passage {
    /// The vehicle the party travels on (its kind says the routes it takes).
    pub vehicle: String,
    /// The fare in copper pieces for each hour of the route's time (a route of days: 24 a day).
    pub fare: u32,
    /// The routes from here it is sold for (their ids). Empty: every route from here its kind can
    /// travel.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<String>,
    /// Hired out (the party rides or drives it itself) rather than passage on it: only the travel
    /// screen's word differs. Either way it is for one journey and stays behind at its end.
    pub hire: bool,
}

impl Default for Passage {
    fn default() -> Self {
        Passage { vehicle: String::new(), fare: 1, routes: Vec::new(), hire: false }
    }
}

impl Passage {
    /// The fare for route `r`: [`Passage::fare`] for each hour of its time, at least 1 cp.
    pub fn fare_for(&self, r: &crate::worldmaps::Route) -> u32 {
        ((self.fare as f32 * r.hours()).ceil() as u32).max(1)
    }

    /// The route from `at` to `to` of `w` it is sold for that vehicle `v`'s kind travels (the
    /// first), with the hours with `v` and the fare.
    pub fn way<'a>(&self, w: &'a crate::worldmaps::WorldMapDef, v: &VehicleDef, at: &str, to: &str) -> Option<(&'a crate::worldmaps::Route, f32, u32)> {
        let r = w.routes.iter().find(|r| r.joins(at, to) && r.allows(&v.kind) && self.sold_for(r))?;
        Some((r, v.hours(r.hours()), self.fare_for(r)))
    }

    /// Whether it is sold for route `r` (by its id, or every route when none is named).
    pub fn sold_for(&self, r: &crate::worldmaps::Route) -> bool {
        self.routes.is_empty() || self.routes.contains(&r.id)
    }
}

/// The passage sold at place `at` of world map `w` to `to` (since 0.41: the travel screen's
/// *Passage* row, `passage_fare` / `passage_hours`, `travel_by`): the first passage there (on
/// `only`, a vehicle's id, when given) whose vehicle's kind travels a route between the places it
/// is sold for, with that route, the hours with the vehicle and the fare in copper pieces.
/// `vehicle` finds a vehicle's definition.
pub fn passage_between<'a, 'v>(w: &'a crate::worldmaps::WorldMapDef, vehicle: impl Fn(&str) -> Option<&'v VehicleDef>, at: &str, to: &str, only: Option<&str>) -> Option<(&'a Passage, &'a crate::worldmaps::Route, f32, u32)> {
    if at == to {
        return None;
    }
    w.place(at)?.passage.iter().filter(|p| only.is_none_or(|v| v == p.vehicle)).find_map(|p| {
        let (r, hours, fare) = p.way(w, vehicle(&p.vehicle)?, at, to)?;
        Some((p, r, hours, fare))
    })
}

/// A vehicle the party owns, and where it lies (`WorldState.travel.vehicles`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct OwnedVehicle {
    /// The vehicle's definition.
    pub vehicle: String,
    /// The world map and the place on it where it lies ("" = nowhere yet: the place the party
    /// next is at on a world map).
    pub world: String,
    pub place: String,
    /// Days of upkeep owed while it waited (paid before it travels again).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub owed: u32,
}

/// The vehicle a journey is made with (`Journey::vehicle`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct JourneyVehicle {
    /// The vehicle's definition.
    pub vehicle: String,
    /// The party's own (it lies where the journey ends), else passage or hire (it stays behind).
    pub owned: bool,
    /// What was paid for the journey: the fare, or the upkeep, in copper pieces.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub paid: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldmaps::{Route, TimeUnit};

    /// A route without kinds is a road (on foot or mounted); one with kinds takes those alone.
    #[test]
    fn routes_take_the_kinds_they_name() {
        let road = Route::default();
        assert!(road.allows(FOOT) && road.allows(LAND) && !road.allows(RIVER) && !road.allows(SEA));
        let brook = Route { vehicles: vec![RIVER.into()], ..Default::default() };
        assert!(brook.allows(RIVER) && !brook.allows(FOOT) && !brook.allows(LAND));
        let sea = Route { vehicles: vec![SEA.into()], ..Default::default() };
        assert!(sea.allows(SEA) && !sea.allows(RIVER));
        let path = Route { vehicles: vec![FOOT.into()], ..Default::default() };
        assert!(path.allows(FOOT) && !path.allows(LAND), "a mountain path: on foot only");
        let own = Route { vehicles: vec!["air".into(), FOOT.into()], ..Default::default() };
        assert!(own.allows("air") && own.allows(FOOT));
    }

    /// A vehicle's speed divides the route's time; a fare counts the route's hours.
    #[test]
    fn the_time_with_a_speed_and_the_fare() {
        let horse = VehicleDef { speed: 2.0, ..VehicleDef::fresh("horse") };
        let road = Route { time: 6.0, ..Default::default() };
        assert_eq!(journey_hours(road.hours(), Some(&horse)), 3.0);
        assert_eq!(journey_hours(road.hours(), None), 6.0);
        let days = Route { time: 2.0, unit: TimeUnit::Days, ..Default::default() };
        assert_eq!(horse.hours(days.hours()), 24.0, "two days in one");
        let still = VehicleDef { speed: 0.0, ..VehicleDef::fresh("raft") };
        assert!(still.hours(6.0).is_finite());
        let p = Passage { vehicle: "horse".into(), fare: 3, hire: true, ..Default::default() };
        assert_eq!(p.fare_for(&road), 18);
        assert!(p.sold_for(&road));
        let only = Passage { routes: vec!["sea_route".into()], ..p };
        assert!(!only.sold_for(&road));
    }

    /// A vehicle reads with only its id; written back, the defaults stay out.
    #[test]
    fn a_vehicle_reads_with_only_its_id() {
        let v: VehicleDef = ron::from_str("(id: \"cart\")").unwrap();
        assert_eq!((v.kind.as_str(), v.speed, v.seats, v.table), (LAND, 1.0, 0, TableUse::Beside));
        assert!(v.encounters.is_empty() && v.upkeep.is_empty());
        let text = crate::project::ron_text(&v).unwrap();
        assert!(!text.contains("upkeep") && !text.contains("encounters") && !text.contains("description"), "{text}");
        assert_eq!(ron::from_str::<VehicleDef>(&text).unwrap(), v);
        let o: OwnedVehicle = ron::from_str("(vehicle: \"boat\", world: \"w\", place: \"a\")").unwrap();
        assert_eq!(o.owed, 0);
    }
}
