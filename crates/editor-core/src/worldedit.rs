//! A world map worked on as a document (0.38, the World map tab): places added, moved, renamed and
//! removed, routes drawn between them with points in between, a field of either set. Each change
//! is one step of the history, named by what was done (*The Emberbrook Region: place Gull Isle
//! moved*). The window's canvas, the editor script and agents (`edit_world_map`) all change world
//! maps through these functions; the commands of the group `world.` ([`crate::commands::COMMANDS`])
//! are thin wrappers over them, as `mapcmds.rs` is for maps.
//!
//! Points are the world map's own (its *Width* x *Height*, the picture's pixels when they are the
//! picture's size); a place or a point must lie on the picture. A route's points are numbered
//! from 1 in commands and messages, from 0 here.

use std::collections::BTreeSet;

use rustpg2d_engine::refactor::RefKind;
use rustpg2d_engine::worldmaps::{Place, Point, Route, WorldMapDef};
use serde_json::Value;

use crate::workspace::Workspace;

type Out = Result<String, String>;

/// An id made from `name` (lower case, words joined by `_`) that `taken` hasn't yet: `fen_hold`,
/// `fen_hold_2`; `fallback` when the name gives none.
fn fresh_id(name: &str, fallback: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            base.push(c);
        } else if !base.ends_with('_') && !base.is_empty() {
            base.push('_');
        }
    }
    let base = base.trim_end_matches('_');
    let base = if base.is_empty() { fallback } else { base };
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base}_{k}")).find(|id| !taken(id)).unwrap_or_default()
}

/// The id a new place called `name` gets on world map `w`.
pub fn new_place_id(w: &WorldMapDef, name: &str) -> String {
    fresh_id(name, "place", &|id| w.place(id).is_some())
}

/// The id a new route from `from` to `to` gets on world map `w` (`village_to_harbour`).
pub fn new_route_id(w: &WorldMapDef, from: &str, to: &str) -> String {
    fresh_id(&format!("{from} to {to}"), "route", &|id| w.route(id).is_some())
}

/// Whether `id` can be a place's or a route's id: letters, digits, `_` and `-`.
fn good_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// Whether point `x`, `y` lies on world map `w`'s picture (its edges count).
pub fn on_picture(w: &WorldMapDef, x: f32, y: f32) -> bool {
    x.is_finite() && y.is_finite() && (0.0..=w.width).contains(&x) && (0.0..=w.height).contains(&y)
}

/// The line of `route` on `w` from its first place through its points to its other place, with
/// a missing place's end left out.
pub fn line_of(w: &WorldMapDef, route: &Route) -> Vec<Point> {
    let end = |id: &str| w.place(id).map(|p| Point { x: p.x, y: p.y });
    end(&route.from).into_iter().chain(route.points.iter().copied()).chain(end(&route.to)).collect()
}

/// How far `p` is from the segment `a`..`b`.
pub fn distance_to(p: Point, a: Point, b: Point) -> f32 {
    let (abx, aby) = (b.x - a.x, b.y - a.y);
    let len = abx * abx + aby * aby;
    let t = if len > 0.0 { (((p.x - a.x) * abx + (p.y - a.y) * aby) / len).clamp(0.0, 1.0) } else { 0.0 };
    ((a.x + abx * t - p.x).powi(2) + (a.y + aby * t - p.y).powi(2)).sqrt()
}

/// Where a new point at `p` goes among `route`'s points: before the point the nearest stretch of
/// its line ends at (the stretch from the first place to the first point: 0).
pub fn point_slot(w: &WorldMapDef, route: &Route, p: Point) -> usize {
    let line = line_of(w, route);
    // (Without its first place the line starts at the first point: stretch k ends before point k + 1.)
    let shift = usize::from(w.place(&route.from).is_none());
    let nearest = line.windows(2).enumerate().min_by(|(_, a), (_, b)| distance_to(p, a[0], a[1]).total_cmp(&distance_to(p, b[0], b[1]))).map_or(0, |(k, _)| k);
    (nearest + shift).min(route.points.len())
}

/// The places of world map `world` that `v` names: a World exit zone's place, an *Open world map*
/// action's place or *Travel to*, a vehicle given there (any object naming the world and a place).
pub fn named_places(v: &Value, world: &str, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            if o.get("world").and_then(Value::as_str) == Some(world) {
                for key in ["place", "travel_to"] {
                    if let Some(p) = o.get(key).and_then(Value::as_str).filter(|p| !p.is_empty()) {
                        out.insert(p.to_string());
                    }
                }
            }
            o.values().for_each(|x| named_places(x, world, out));
        }
        Value::Array(a) => a.iter().for_each(|x| named_places(x, world, out)),
        _ => {}
    }
}

impl Workspace {
    fn world_index(&self, world: &str) -> Result<usize, String> {
        if !self.project_open {
            return Err("no project is open".into());
        }
        self.project.db.world_maps.iter().position(|w| w.id == world).ok_or_else(|| {
            let known: Vec<&str> = self.project.db.world_maps.iter().map(|w| w.id.as_str()).collect();
            format!("there is no world map \"{world}\" ({})", if known.is_empty() { "the project has none".to_string() } else { known.join(", ") })
        })
    }

    /// World map `world`.
    pub fn world_def(&self, world: &str) -> Result<&WorldMapDef, String> {
        Ok(&self.project.db.world_maps[self.world_index(world)?])
    }

    /// Changes world map `world` with `change` as one step named "NAME: `what`" (what `change`
    /// answers), when it answers Ok.
    fn world_change(&mut self, world: &str, what: impl FnOnce(&WorldMapDef) -> String, change: impl FnOnce(&mut WorldMapDef) -> Out) -> Out {
        let k = self.world_index(world)?;
        let step = self.def_step_name(RefKind::WorldMap, world, Some(&what(&self.project.db.world_maps[k])));
        let mut w = self.project.db.world_maps[k].clone();
        let said = change(&mut w)?;
        self.begin(&step);
        self.project.db.world_maps[k] = w;
        self.problems.stale = true;
        Ok(said)
    }

    fn place_said(w: &WorldMapDef, id: &str) -> String {
        w.place(id).map(|p| if p.name.is_empty() || p.name == id { id.to_string() } else { p.name.clone() }).unwrap_or_else(|| id.to_string())
    }

    /// Adds a place called `name` (empty: "New place") at `x`, `y` of world map `world`, known
    /// from the start and leading nowhere yet; its id comes from its name ([`new_place_id`]).
    pub fn world_place_add(&mut self, world: &str, x: f32, y: f32, name: &str) -> Out {
        let name = if name.trim().is_empty() { "New place" } else { name.trim() };
        self.world_change(world, |_| format!("place {name} added"), |w| {
            if !on_picture(w, x, y) {
                return Err(format!("{x}, {y} isn't on the picture ({} x {})", w.width, w.height));
            }
            let id = new_place_id(w, name);
            w.places.push(Place { id: id.clone(), name: name.to_string(), x: x.round(), y: y.round(), ..Default::default() });
            Ok(format!("Added the place {id} ({name}) at {}, {}", x.round(), y.round()))
        })
    }

    /// Moves place `place` of world map `world` to `x`, `y`.
    pub fn world_place_move(&mut self, world: &str, place: &str, x: f32, y: f32) -> Out {
        let (x, y) = (x.round(), y.round());
        self.world_change(world, |w| format!("place {} moved", Self::place_said(w, place)), |w| {
            if !on_picture(w, x, y) {
                return Err(format!("{x}, {y} isn't on the picture ({} x {})", w.width, w.height));
            }
            let p = w.places.iter_mut().find(|p| p.id == place).ok_or_else(|| format!("world map {} has no place \"{place}\"", w.id))?;
            if (p.x, p.y) == (x, y) {
                return Err(format!("the place {place} is at {x}, {y} already"));
            }
            (p.x, p.y) = (x, y);
            Ok(format!("Moved the place {place} to {x}, {y}"))
        })
    }

    /// Removes place `place` of world map `world` with the routes that start or end there (and
    /// those routes from what the other places sell passage on).
    pub fn world_place_remove(&mut self, world: &str, place: &str) -> Out {
        self.world_change(world, |w| format!("place {} removed", Self::place_said(w, place)), |w| {
            if w.place(place).is_none() {
                return Err(format!("world map {} has no place \"{place}\"", w.id));
            }
            w.places.retain(|p| p.id != place);
            let gone: Vec<String> = w.routes.iter().filter(|r| r.from == place || r.to == place).map(|r| r.id.clone()).collect();
            w.routes.retain(|r| !gone.contains(&r.id));
            for s in w.places.iter_mut().flat_map(|p| p.passage.iter_mut()) {
                s.routes.retain(|r| !gone.contains(r));
            }
            Ok(match gone.len() {
                0 => format!("Removed the place {place}"),
                _ => format!("Removed the place {place} and its {}: {}", crate::words::count_of(gone.len(), "route"), gone.join(", ")),
            })
        })
    }

    /// What names place `place` of world map `world` outside the world map itself: World exit
    /// zones, actions (*Open world map*, *Give vehicle*) of maps and definitions, scripts. Each
    /// as "map village", "common event storm", "script roads.rhai".
    pub fn world_place_users(&self, world: &str, place: &str) -> Vec<String> {
        let mut users = Vec::new();
        let names = |v: Value| {
            let mut found = BTreeSet::new();
            named_places(&v, world, &mut found);
            found.contains(place)
        };
        for name in &self.maps {
            let map = match self.open_maps().into_iter().find(|d| d.map.name == *name) {
                Some(doc) => Some(doc.map.clone()),
                None => self.project.load_map(name).ok(),
            };
            let Some(m) = map else { continue };
            if names(serde_json::json!([m.zones, m.triggers, m.entities])) {
                users.push(format!("map {name}"));
            }
        }
        for kind in RefKind::DEFS.into_iter().filter(|k| *k != RefKind::WorldMap) {
            for id in self.project.db.ids_of(kind) {
                if self.def_value(kind, &id).is_some_and(names) {
                    users.push(format!("{} {id}", kind.name()));
                }
            }
        }
        let quoted = format!("\"{place}\"");
        for f in self.project.script_files() {
            if std::fs::read_to_string(&f).is_ok_and(|src| src.contains(&quoted)) {
                users.push(format!("script {}", f.file_name().unwrap_or_default().to_string_lossy()));
            }
        }
        users
    }

    /// Gives place `place` of world map `world` the id `new`, its routes following. Refused while
    /// a map, a definition or a script names it (they would lead nowhere).
    pub fn world_place_rename(&mut self, world: &str, place: &str, new: &str) -> Out {
        let new = new.trim();
        if !good_id(new) {
            return Err(format!("\"{new}\" can't be an id: letters, digits, _ and - only"));
        }
        let users = self.world_place_users(world, place);
        if !users.is_empty() {
            return Err(format!("the place {place} is named by {}: change those first, or keep its id (its Name is what players read)", users.join(", ")));
        }
        self.world_change(world, |_| format!("place {place} renamed {new}"), |w| {
            if w.place(new).is_some() {
                return Err(format!("world map {} has a place \"{new}\" already", w.id));
            }
            let p = w.places.iter_mut().find(|p| p.id == place).ok_or_else(|| format!("world map {} has no place \"{place}\"", w.id))?;
            p.id = new.to_string();
            let mut routes = 0;
            for r in &mut w.routes {
                for end in [&mut r.from, &mut r.to] {
                    if end == place {
                        *end = new.to_string();
                        routes += 1;
                    }
                }
            }
            Ok(format!("The place {place} is {new} now ({} followed)", crate::words::count_of(routes, "route end")))
        })
    }

    /// Draws a route from place `from` to place `to` of world map `world` through `points` (a road
    /// of 4 hours, as a new route is); its id comes from its ends ([`new_route_id`]).
    pub fn world_route_add(&mut self, world: &str, from: &str, to: &str, points: &[Point]) -> Out {
        self.world_change(world, |w| format!("route from {} to {} drawn", Self::place_said(w, from), Self::place_said(w, to)), |w| {
            for end in [from, to] {
                if w.place(end).is_none() {
                    return Err(format!("world map {} has no place \"{end}\" (a route joins two places)", w.id));
                }
            }
            if from == to {
                return Err(format!("a route joins two places: it starts and ends at {from}"));
            }
            if let Some(p) = points.iter().find(|p| !on_picture(w, p.x, p.y)) {
                return Err(format!("the point {}, {} isn't on the picture ({} x {})", p.x, p.y, w.width, w.height));
            }
            let id = new_route_id(w, from, to);
            let others = w.routes_between(from, to).count();
            w.routes.push(Route { id: id.clone(), from: from.into(), to: to.into(), points: points.iter().map(|p| Point { x: p.x.round(), y: p.y.round() }).collect(), ..Default::default() });
            let beside = if others > 0 { format!(" (beside {} between them)", crate::words::count_of(others, "other route")) } else { String::new() };
            Ok(format!("Drew the route {id} from {from} to {to} through {}{beside}", crate::words::count_of(points.len(), "point")))
        })
    }

    /// Removes route `route` of world map `world` (and it from what the places sell passage on).
    pub fn world_route_remove(&mut self, world: &str, route: &str) -> Out {
        self.world_change(world, |_| format!("route {route} removed"), |w| {
            if w.route(route).is_none() {
                return Err(format!("world map {} has no route \"{route}\"", w.id));
            }
            w.routes.retain(|r| r.id != route);
            for s in w.places.iter_mut().flat_map(|p| p.passage.iter_mut()) {
                s.routes.retain(|r| r != route);
            }
            Ok(format!("Removed the route {route}"))
        })
    }

    /// Gives route `route` of world map `world` the id `new`, the passages sold on it following.
    pub fn world_route_rename(&mut self, world: &str, route: &str, new: &str) -> Out {
        let new = new.trim();
        if !good_id(new) {
            return Err(format!("\"{new}\" can't be an id: letters, digits, _ and - only"));
        }
        self.world_change(world, |_| format!("route {route} renamed {new}"), |w| {
            if w.route(new).is_some() {
                return Err(format!("world map {} has a route \"{new}\" already", w.id));
            }
            let r = w.routes.iter_mut().find(|r| r.id == route).ok_or_else(|| format!("world map {} has no route \"{route}\"", w.id))?;
            r.id = new.to_string();
            for s in w.places.iter_mut().flat_map(|p| p.passage.iter_mut()) {
                for r in s.routes.iter_mut().filter(|r| *r == route) {
                    *r = new.to_string();
                }
            }
            Ok(format!("The route {route} is {new} now"))
        })
    }

    /// Adds a point at `x`, `y` to route `route` of world map `world`: before its point `at`
    /// (from 0; `None`: into the stretch of its line nearest to it, [`point_slot`]).
    pub fn world_point_add(&mut self, world: &str, route: &str, x: f32, y: f32, at: Option<usize>) -> Out {
        let p = Point { x: x.round(), y: y.round() };
        self.world_change(world, |_| format!("route {route}: a point added"), |w| {
            if !on_picture(w, p.x, p.y) {
                return Err(format!("{}, {} isn't on the picture ({} x {})", p.x, p.y, w.width, w.height));
            }
            let r = w.route(route).ok_or_else(|| format!("world map {} has no route \"{route}\"", w.id))?;
            let k = match at {
                Some(k) if k > r.points.len() => return Err(format!("the route {route} has {}: a new one goes before 1 to {} (or after the last)", crate::words::count_of(r.points.len(), "point"), r.points.len() + 1)),
                Some(k) => k,
                None => point_slot(w, r, p),
            };
            if let Some(r) = w.routes.iter_mut().find(|r| r.id == route) {
                r.points.insert(k, p);
            }
            Ok(format!("Added point {} of the route {route} at {}, {}", k + 1, p.x, p.y))
        })
    }

    /// Moves point `k` (from 0) of route `route` of world map `world` to `x`, `y`.
    pub fn world_point_move(&mut self, world: &str, route: &str, k: usize, x: f32, y: f32) -> Out {
        let p = Point { x: x.round(), y: y.round() };
        self.world_change(world, |_| format!("route {route}: point {} moved", k + 1), |w| {
            if !on_picture(w, p.x, p.y) {
                return Err(format!("{}, {} isn't on the picture ({} x {})", p.x, p.y, w.width, w.height));
            }
            let r = w.routes.iter_mut().find(|r| r.id == route).ok_or_else(|| format!("world map {} has no route \"{route}\"", w.id))?;
            let n = r.points.len();
            let at = r.points.get_mut(k).ok_or_else(|| format!("the route {route} has no point {} (it has {})", k + 1, n))?;
            if *at == p {
                return Err(format!("point {} of the route {route} is at {}, {} already", k + 1, p.x, p.y));
            }
            *at = p;
            Ok(format!("Moved point {} of the route {route} to {}, {}", k + 1, p.x, p.y))
        })
    }

    /// Removes point `k` (from 0) of route `route` of world map `world`.
    pub fn world_point_remove(&mut self, world: &str, route: &str, k: usize) -> Out {
        self.world_change(world, |_| format!("route {route}: point {} removed", k + 1), |w| {
            let r = w.routes.iter_mut().find(|r| r.id == route).ok_or_else(|| format!("world map {} has no route \"{route}\"", w.id))?;
            if k >= r.points.len() {
                return Err(format!("the route {route} has no point {} (it has {})", k + 1, r.points.len()));
            }
            r.points.remove(k);
            Ok(format!("Removed point {} of the route {route} ({} left)", k + 1, r.points.len()))
        })
    }

    /// A place's or a route's fields as data (`place:ID`, `route:ID`), as the document's form
    /// shows them.
    pub fn world_thing_value(&self, world: &str, thing: &str) -> Option<Value> {
        let w = self.world_def(world).ok()?;
        match thing.split_once(':')? {
            ("place", id) => serde_json::to_value(w.place(id)?).ok(),
            ("route", id) => serde_json::to_value(w.route(id)?).ok(),
            _ => None,
        }
    }

    /// Replaces a place or a route (`place:ID`, `route:ID`) of world map `world` with `value`
    /// (its data; its id stays: [`Workspace::world_place_rename`] changes that). `what`: the
    /// field that changed, for the step's name.
    pub fn world_thing_set(&mut self, world: &str, thing: &str, value: Value, what: Option<&str>) -> Out {
        let (kind, id) = thing.split_once(':').filter(|(k, _)| matches!(*k, "place" | "route")).ok_or_else(|| format!("{thing}: place:ID or route:ID"))?;
        let (kind, id) = (kind.to_string(), id.to_string());
        if value.get("id").and_then(Value::as_str) != Some(id.as_str()) {
            return Err(format!("the id of a {kind} changes with world.{kind}_rename, which follows it"));
        }
        let said = |w: &WorldMapDef| if kind == "place" { Self::place_said(w, &id) } else { id.clone() };
        self.world_change(world, |w| format!("{kind} {}: {}", said(w), what.unwrap_or("changed")), |w| {
            match kind.as_str() {
                "place" => {
                    let new: Place = serde_json::from_value(value).map_err(|e| format!("that isn't a place: {e}"))?;
                    let p = w.places.iter_mut().find(|p| p.id == id).ok_or_else(|| format!("world map {} has no place \"{id}\"", w.id))?;
                    if *p == new {
                        return Err("nothing changed".into());
                    }
                    *p = new;
                }
                _ => {
                    let new: Route = serde_json::from_value(value).map_err(|e| format!("that isn't a route: {e}"))?;
                    let r = w.routes.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("world map {} has no route \"{id}\"", w.id))?;
                    if *r == new {
                        return Err("nothing changed".into());
                    }
                    *r = new;
                }
            }
            Ok(format!("Changed the {kind} {id}{}", what.map(|w| format!(": {w}")).unwrap_or_default()))
        })
    }
}

// The commands (`world.*`): words in, a sentence out.

fn word<'a>(a: &'a [String], k: usize, what: &str) -> Result<&'a str, String> {
    a.get(k).map(String::as_str).filter(|w| !w.is_empty()).ok_or_else(|| format!("which {what}?"))
}

fn num<T: std::str::FromStr>(a: &[String], k: usize, what: &str) -> Result<T, String> {
    let w = word(a, k, what)?;
    w.parse().map_err(|_| format!("{w} isn't a number ({what})"))
}

/// A point's number as commands say it (from 1), as an index (from 0).
fn point_number(a: &[String], k: usize) -> Result<usize, String> {
    let n: usize = num(a, k, "point (from 1)")?;
    n.checked_sub(1).ok_or_else(|| "points are counted from 1".to_string())
}

/// `world.place_add WORLD X Y NAME…`
pub(crate) fn place_add(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_place_add(word(a, 0, "world map")?, num(a, 1, "x")?, num(a, 2, "y")?, &a.get(3..).unwrap_or_default().join(" "))
}

/// `world.place_move WORLD PLACE X Y`
pub(crate) fn place_move(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_place_move(word(a, 0, "world map")?, word(a, 1, "place")?, num(a, 2, "x")?, num(a, 3, "y")?)
}

/// `world.place_remove WORLD PLACE`
pub(crate) fn place_remove(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_place_remove(word(a, 0, "world map")?, word(a, 1, "place")?)
}

/// `world.place_rename WORLD PLACE NEW`
pub(crate) fn place_rename(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_place_rename(word(a, 0, "world map")?, word(a, 1, "place")?, word(a, 2, "new id")?)
}

/// `world.route_add WORLD FROM TO [X,Y …]`
pub(crate) fn route_add(ws: &mut Workspace, a: &[String]) -> Out {
    let points = a
        .get(3..)
        .unwrap_or_default()
        .iter()
        .map(|w| w.split_once(',').and_then(|(x, y)| Some(Point { x: x.trim().parse().ok()?, y: y.trim().parse().ok()? })).ok_or_else(|| format!("{w}: a point is X,Y")))
        .collect::<Result<Vec<_>, _>>()?;
    ws.world_route_add(word(a, 0, "world map")?, word(a, 1, "place it starts at")?, word(a, 2, "place it ends at")?, &points)
}

/// `world.route_remove WORLD ROUTE`
pub(crate) fn route_remove(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_route_remove(word(a, 0, "world map")?, word(a, 1, "route")?)
}

/// `world.route_rename WORLD ROUTE NEW`
pub(crate) fn route_rename(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_route_rename(word(a, 0, "world map")?, word(a, 1, "route")?, word(a, 2, "new id")?)
}

/// `world.point_add WORLD ROUTE X Y [K]`
pub(crate) fn point_add(ws: &mut Workspace, a: &[String]) -> Out {
    let at = if a.get(4).is_some_and(|w| !w.is_empty()) { Some(point_number(a, 4)?) } else { None };
    ws.world_point_add(word(a, 0, "world map")?, word(a, 1, "route")?, num(a, 2, "x")?, num(a, 3, "y")?, at)
}

/// `world.point_move WORLD ROUTE K X Y`
pub(crate) fn point_move(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_point_move(word(a, 0, "world map")?, word(a, 1, "route")?, point_number(a, 2)?, num(a, 3, "x")?, num(a, 4, "y")?)
}

/// `world.point_remove WORLD ROUTE K`
pub(crate) fn point_remove(ws: &mut Workspace, a: &[String]) -> Out {
    ws.world_point_remove(word(a, 0, "world map")?, word(a, 1, "route")?, point_number(a, 2)?)
}

/// `world.set WORLD place:ID|route:ID /POINTER VALUE…`: one field (JSON, else the words as text).
pub(crate) fn set(ws: &mut Workspace, a: &[String]) -> Out {
    let (world, thing, pointer) = (word(a, 0, "world map")?, word(a, 1, "place:ID or route:ID")?, word(a, 2, "field (/name, /time)")?);
    let value = ws.world_thing_value(world, thing).ok_or_else(|| format!("world map {world} has no {thing} (place:ID or route:ID)"))?;
    let text = a.get(3..).unwrap_or_default().join(" ");
    let new = serde_json::from_str(&text).unwrap_or(Value::String(text));
    if !pointer.starts_with('/') || pointer == "/id" {
        return Err(format!("{pointer}: a field starts with / (/name, /known, /time); the id changes with world.place_rename / world.route_rename"));
    }
    let mut value = value;
    match value.pointer_mut(pointer) {
        Some(v) => *v = new,
        None => {
            let (parent, key) = pointer.rsplit_once('/').unwrap_or(("", pointer));
            match value.pointer_mut(parent) {
                Some(Value::Object(m)) => drop(m.insert(key.to_string(), new)),
                _ => return Err(format!("there is no {pointer}")),
            }
        }
    }
    let field = pointer.trim_start_matches('/').replace('/', " ");
    ws.world_thing_set(world, thing, value, Some(&field))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(test: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg2d-worldedit-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::WorldMap, "Region", None).unwrap();
        // (Without the places and the route a new one starts with.)
        let mut v = ws.def_value(RefKind::WorldMap, "region").unwrap();
        (v["places"], v["routes"]) = (serde_json::json!([]), serde_json::json!([]));
        ws.set_def_value(RefKind::WorldMap, "region", v).unwrap();
        ws.history_frame(None);
        (dir, ws)
    }

    fn region(ws: &Workspace) -> &WorldMapDef {
        ws.world_def("region").unwrap()
    }

    /// Places are added on the picture with ids from their names, moved and removed with their
    /// routes; each change is one step of the history, undone as one.
    #[test]
    fn places_are_added_moved_and_removed_a_step_each() {
        let (dir, mut ws) = project("places");
        assert_eq!(ws.run_line("world.place_add region 100 120 Fen Hold").unwrap(), "Added the place fen_hold (Fen Hold) at 100, 120");
        ws.history_frame(None);
        assert_eq!(ws.run_line("world.place_add region 300 200 Fen Hold").unwrap(), "Added the place fen_hold_2 (Fen Hold) at 300, 200");
        ws.history_frame(None);
        assert!(ws.run_line("world.place_add region 2000 10 Far away").unwrap_err().contains("isn't on the picture (1024 x 768)"));
        assert!(ws.run_line("world.place_add atlas 10 10").unwrap_err().contains("no world map \"atlas\" (region)"));
        let steps = ws.timeline.done.len();
        assert_eq!(ws.world_place_move("region", "fen_hold", 140.4, 160.6).unwrap(), "Moved the place fen_hold to 140, 161");
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps + 1, "one step");
        assert_eq!(ws.timeline.done.last().unwrap().label, "Region: place Fen Hold moved");
        assert_eq!(region(&ws).place("fen_hold").map(|p| (p.x, p.y)), Some((140.0, 161.0)));
        assert!(ws.world_place_move("region", "fen_hold", 140.0, 161.0).is_err(), "it is there already");
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!(region(&ws).place("fen_hold").map(|p| (p.x, p.y)), Some((100.0, 120.0)), "undone as one");
        ws.redo().unwrap();
        ws.history_frame(None);
        // Removed with its routes, and those from the passages sold elsewhere.
        ws.run_line("world.route_add region fen_hold fen_hold_2 200,150").unwrap();
        ws.history_frame(None);
        let mut v = ws.world_thing_value("region", "place:fen_hold_2").unwrap();
        v["passage"] = serde_json::json!([{ "vehicle": "boat", "fare": 3, "routes": ["fen_hold_to_fen_hold_2"] }]);
        ws.world_thing_set("region", "place:fen_hold_2", v, Some("Passage")).unwrap();
        ws.history_frame(None);
        assert_eq!(ws.run_line("world.place_remove region fen_hold").unwrap(), "Removed the place fen_hold and its 1 route: fen_hold_to_fen_hold_2");
        ws.history_frame(None);
        let w = region(&ws);
        assert!(w.place("fen_hold").is_none() && w.routes.is_empty() && w.places[0].passage[0].routes.is_empty(), "{w:?}");
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!((region(&ws).places.len(), region(&ws).routes.len()), (2, 1));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Routes join two places through points that are added into the nearest stretch, moved and
    /// removed; two routes between the same places are both kept and told apart by their ids.
    #[test]
    fn routes_are_drawn_with_points_added_moved_and_removed() {
        let (dir, mut ws) = project("routes");
        ws.world_place_add("region", 100.0, 100.0, "Village").unwrap();
        ws.world_place_add("region", 500.0, 100.0, "Harbour").unwrap();
        ws.history_frame(None);
        assert!(ws.run_line("world.route_add region village village").unwrap_err().contains("starts and ends at village"));
        assert!(ws.run_line("world.route_add region village moon").unwrap_err().contains("no place \"moon\""));
        assert!(ws.run_line("world.route_add region village harbour 300").unwrap_err().contains("a point is X,Y"));
        assert_eq!(ws.run_line("world.route_add region village harbour 300,50").unwrap(), "Drew the route village_to_harbour from village to harbour through 1 point");
        ws.history_frame(None);
        assert_eq!(ws.run_line("world.route_add region harbour village").unwrap(), "Drew the route harbour_to_village from harbour to village through 0 points (beside 1 other route between them)");
        ws.history_frame(None);
        assert_eq!(region(&ws).routes_between("village", "harbour").count(), 2);
        // A point near the stretch from the village to the first point goes before it; one near
        // the stretch to the harbour after it.
        assert_eq!(ws.run_line("world.point_add region village_to_harbour 200 80").unwrap(), "Added point 1 of the route village_to_harbour at 200, 80");
        ws.history_frame(None);
        assert_eq!(ws.run_line("world.point_add region village_to_harbour 400 80").unwrap(), "Added point 3 of the route village_to_harbour at 400, 80");
        ws.history_frame(None);
        assert_eq!(ws.run_line("world.point_add region village_to_harbour 250 40 2").unwrap(), "Added point 2 of the route village_to_harbour at 250, 40");
        ws.history_frame(None);
        let xs = |ws: &Workspace| region(ws).route("village_to_harbour").unwrap().points.iter().map(|p| p.x).collect::<Vec<_>>();
        assert_eq!(xs(&ws), vec![200.0, 250.0, 300.0, 400.0]);
        assert_eq!(ws.run_line("world.point_move region village_to_harbour 4 420 90").unwrap(), "Moved point 4 of the route village_to_harbour to 420, 90");
        ws.history_frame(None);
        assert!(ws.run_line("world.point_move region village_to_harbour 9 1 1").unwrap_err().contains("no point 9 (it has 4)"));
        assert!(ws.run_line("world.point_remove region village_to_harbour 0").unwrap_err().contains("counted from 1"));
        assert_eq!(ws.run_line("world.point_remove region village_to_harbour 2").unwrap(), "Removed point 2 of the route village_to_harbour (3 left)");
        ws.history_frame(None);
        assert_eq!(xs(&ws), vec![200.0, 300.0, 420.0]);
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!(xs(&ws), vec![200.0, 250.0, 300.0, 420.0], "the point is back");
        // A field set by words; the id only by a rename, which passages follow.
        assert_eq!(ws.run_line("world.set region route:harbour_to_village /time 2.5").unwrap(), "Changed the route harbour_to_village: time");
        ws.history_frame(None);
        assert_eq!(region(&ws).route("harbour_to_village").map(|r| r.time), Some(2.5));
        assert!(ws.run_line("world.set region route:harbour_to_village /id x").is_err());
        // (A command line loses its quotes: JSON comes through the function, as the agents' tool sends it.)
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        set(&mut ws, &words(&["region", "place:harbour", "/passage", r#"[{"vehicle":"ship","routes":["harbour_to_village"]}]"#])).unwrap();
        ws.run_line("world.set region place:harbour /name Saltmere Harbour").unwrap();
        ws.history_frame(None);
        assert_eq!(region(&ws).place("harbour").map(|p| p.name.as_str()), Some("Saltmere Harbour"));
        assert_eq!(ws.run_line("world.route_rename region harbour_to_village sea_lane").unwrap(), "The route harbour_to_village is sea_lane now");
        ws.history_frame(None);
        assert_eq!(region(&ws).place("harbour").unwrap().passage[0].routes, vec!["sea_lane".to_string()]);
        assert_eq!(ws.run_line("world.route_remove region sea_lane").unwrap(), "Removed the route sea_lane");
        ws.history_frame(None);
        assert!(region(&ws).route("sea_lane").is_none() && region(&ws).place("harbour").unwrap().passage[0].routes.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A place's id changes with its routes, unless a map or a script names it.
    #[test]
    fn a_place_is_renamed_unless_something_names_it() {
        let (dir, mut ws) = project("rename");
        ws.world_place_add("region", 100.0, 100.0, "Village").unwrap();
        ws.world_place_add("region", 500.0, 100.0, "Harbour").unwrap();
        ws.world_route_add("region", "village", "harbour", &[]).unwrap();
        ws.history_frame(None);
        assert!(ws.run_line("world.place_rename region village a b").is_ok(), "the words after the id are left out");
        ws.history_frame(None);
        assert_eq!(region(&ws).route("village_to_harbour").map(|r| r.from.as_str()), Some("a"));
        assert!(ws.run_line("world.place_rename region a harbour").unwrap_err().contains("has a place \"harbour\" already"));
        assert!(ws.run_line("world.place_rename region a \"two words\"").unwrap_err().contains("can't be an id"));
        // A world exit on the start map names the harbour.
        ws.open_map("start");
        let map = &mut ws.doc.as_mut().unwrap().map;
        let uid = map.alloc_uid();
        map.zones.push(rustpg2d_engine::map::Zone { uid, name: "out".into(), x: 1, y: 1, w: 1, h: 1, kind: rustpg2d_engine::map::ZoneKind::WorldExit { world: "region".into(), place: "harbour".into() }, triggers: vec![], loot: None, shape: Default::default() });
        ws.save_map();
        assert_eq!(ws.world_place_users("region", "harbour"), vec!["map start".to_string()]);
        assert!(ws.run_line("world.place_rename region harbour port").unwrap_err().contains("named by map start"));
        std::fs::write(dir.join("scripts").join("trips.rhai"), "fn trip() { travel_to(\"region\", \"a\"); }\n").unwrap();
        assert_eq!(ws.world_place_users("region", "a"), vec!["script trips.rhai".to_string()]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ids_come_from_names() {
        let taken = |id: &str| id == "fen_hold";
        assert_eq!(fresh_id("  Fen  Hold! ", "place", &taken), "fen_hold_2");
        assert_eq!(fresh_id("Saltmere Harbour", "place", &taken), "saltmere_harbour");
        assert_eq!(fresh_id("!!", "place", &taken), "place");
    }
}
