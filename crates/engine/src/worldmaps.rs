//! World maps (`defs/world_maps.ron`): a picture of a world (or a plain parchment) with *places*
//! on it, each leading to a game map and a spawn point there, and *routes* between places (a line
//! through points, the time a journey takes, its terrain, what it needs). A project may have
//! several (a continent, a region). The game opens one through a *World exit* zone, the action
//! *Open world map* or a script, and plays the journey on its travel screen (`runtime/travel.rs`);
//! where the party is, what it knows and the journey under way are saved (`WorldState`).
//!
//! The shapes are made to grow: a route will get an encounter table, events on the way and the
//! kinds of vehicles that can travel it, a place the passage it sells, a journey the vehicle it is
//! made with, each a field with a default.

use serde::{Deserialize, Serialize};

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
}

impl Default for Place {
    fn default() -> Self {
        Place { id: String::new(), name: String::new(), description: String::new(), x: 0.0, y: 0.0, map: String::new(), spawn: String::new(), known: true }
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
    /// What it needs to be taken (a flag, an item).
    #[serde(skip_serializing_if = "Needs::is_empty")]
    pub needs: Needs,
}

impl Default for Route {
    fn default() -> Self {
        Route { id: String::new(), from: String::new(), to: String::new(), points: Vec::new(), time: 4.0, unit: TimeUnit::Hours, terrain: "road".into(), needs: Needs::default() }
    }
}

/// The hours of travel in a day of a route counted in days (the SRD's day of travel).
pub const TRAVEL_HOURS_A_DAY: f32 = 8.0;

impl Route {
    /// The clock's hours the journey takes.
    pub fn hours(&self) -> f32 {
        match self.unit {
            TimeUnit::Hours => self.time.max(0.0),
            TimeUnit::Days => self.time.max(0.0) * 24.0,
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
    /// The picture of the world (a PNG of the project, e.g. `sprites/world.png`), stretched over
    /// the world's size. Empty: plain parchment.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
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
}

impl Default for WorldMapDef {
    fn default() -> Self {
        WorldMapDef { id: String::new(), name: String::new(), picture: String::new(), width: 1024.0, height: 768.0, places: Vec::new(), routes: Vec::new() }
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

    /// The place whose map is `map` (the first; `None` when no place leads there).
    pub fn place_on_map(&self, map: &str) -> Option<&Place> {
        self.places.iter().find(|p| !map.is_empty() && p.map == map)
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

/// Where the party is on a world map (`WorldState::world_place`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorldPlace {
    /// The world map.
    pub world: String,
    /// The place on it.
    pub place: String,
}

/// A journey under way (`WorldState::journey`): saved, so a game loaded in the middle of one goes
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
        self.done >= self.hours - 1e-3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
