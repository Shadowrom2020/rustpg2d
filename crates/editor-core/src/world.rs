//! The world as its maps and the ways between them: what the World view shows. Every map with
//! a small picture (a pixel a tile) and its portals, transitions, edges and world exits (each
//! route of the travel screen from the exit's place a way); which maps nothing leads to; which
//! ways lead nowhere.

use rustpg_engine::map::{Edge, Map, ZoneKind};
use rustpg_engine::render::Overview;

use crate::workspace::Workspace;

/// How a way leaves a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A portal zone: stepping in arrives on a spawn zone.
    Portal,
    /// A transition zone, one of a pair.
    Transition,
    /// The map's edge: walking off it arrives on the neighbour.
    Edge,
    /// A world exit zone: the travel screen, whose routes from its place arrive on the other
    /// places' maps (a way for each route).
    Travel,
    /// An event's *Teleport* action: on something placed on the map, or the map's own.
    Event,
}

/// A way from one map to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub way: Way,
    /// The zone it starts in ("" for an edge) and the middle of that place, in tiles.
    pub zone: String,
    /// That zone's uid (0 for an edge).
    pub zone_uid: u32,
    pub from: (f32, f32),
    pub to_map: String,
    /// The spawn or transition zone it arrives on ("" for an edge or when none is named), and
    /// its middle on the other map (`None`: there is no such zone there).
    pub to_zone: String,
    pub to: Option<(f32, f32)>,
    /// What is wrong with it ("" = nothing): no target, a map that isn't there, a transition
    /// whose other side doesn't lead back.
    pub problem: String,
    /// A world exit's way to a place's map: the world map and the place the exit puts the party
    /// at (the World view draws such ways through the world map's card).
    pub via: Option<(String, String)>,
}

/// A world map as the World view shows it: a card with its picture and its places, each leading
/// to its map.
pub struct WorldCard {
    pub id: String,
    pub name: String,
    /// The world's size in its own points (the places' points are measured in these).
    pub width: f32,
    pub height: f32,
    /// Its picture, small (RGBA, top row first; empty: plain parchment), and its size in pixels.
    pub picture: Vec<u8>,
    pub picture_size: (u32, u32),
    pub places: Vec<CardPlace>,
    /// Its routes as lines from place to place through their points.
    pub routes: Vec<Vec<(f32, f32)>>,
}

/// A place on a world map's card.
pub struct CardPlace {
    pub id: String,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// The map it leads to, the spawn point there and that point's middle on the map (in tiles;
    /// `None`: the map has no such spawn point, or the map isn't there).
    pub map: String,
    pub spawn: String,
    pub to: Option<(f32, f32)>,
    /// What is wrong with it ("" = nothing): no map, a map that isn't there.
    pub problem: String,
}

/// One map of the world.
pub struct WorldMap {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// A pixel a tile, top row first (RGBA).
    pub picture: Vec<u8>,
    pub links: Vec<Link>,
    /// Does any other map lead here (or is it where the game starts)?
    pub reached: bool,
    /// How many maps lie between the start map and this one (the start map: 0; `None`: no way).
    pub distance: Option<u32>,
}

fn middle(z: &rustpg_engine::map::Zone) -> (f32, f32) {
    (z.x as f32 + z.w as f32 / 2.0, z.y as f32 + z.h as f32 / 2.0)
}

impl Workspace {
    /// Every map of the project as the World view shows it (open maps as they are now, the
    /// others from their files).
    pub fn survey_world(&self) -> Vec<WorldMap> {
        let maps: Vec<Map> = self
            .maps
            .iter()
            .filter_map(|name| match self.open_maps().into_iter().find(|d| d.map.name == *name) {
                Some(doc) => Some(doc.map.clone()),
                None => self.project.load_map(name).ok(),
            })
            .collect();
        let find = |name: &str| maps.iter().find(|m| m.name == name);
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let mut world: Vec<WorldMap> = maps
            .iter()
            .map(|map| {
                let mut links = Vec::new();
                for z in &map.zones {
                    let (way, to_map, to_zone) = match &z.kind {
                        ZoneKind::Portal { target_map, target_spawn, .. } => (Way::Portal, target_map, target_spawn),
                        ZoneKind::Transition { target_map, target_zone } => (Way::Transition, target_map, target_zone),
                        // (A battle map's way back to the road names no world map: the journey's.)
                        ZoneKind::WorldExit { world, .. } if world.is_empty() && self.project.db.world_maps.iter().any(|w| w.battle_maps().any(|b| b == map.name)) => continue,
                        ZoneKind::WorldExit { world, place } => {
                            // (A way for each route from the zone's place, and to the battle map of
                            // a route that meets monsters; what is wrong with the world map itself
                            // the project check says.)
                            let Some(w) = self.project.db.world_map(world) else {
                                links.push(Link { way: Way::Travel, zone: z.name.clone(), zone_uid: z.uid, from: middle(z), to_map: String::new(), to_zone: String::new(), to: None, problem: format!("there is no world map \"{world}\""), via: None });
                                continue;
                            };
                            for r in w.routes.iter().filter(|r| r.from == *place || r.to == *place) {
                                let meets = !w.encounters_of(r, None).is_empty() || self.project.db.vehicles.iter().any(|v| r.allows(&v.kind) && !v.encounters.is_empty());
                                if let Some(t) = w.terrain(&r.terrain).filter(|t| !t.battle_map.is_empty() && meets) {
                                    if !links.iter().any(|l: &Link| l.zone_uid == z.uid && l.to_map == t.battle_map) {
                                        let there = find(&t.battle_map).and_then(|o| o.zones.iter().find(|x| x.kind == ZoneKind::Spawn && (t.spawn.is_empty() || x.name == t.spawn)));
                                        let problem = if find(&t.battle_map).is_none() { format!("there is no map \"{}\"", t.battle_map) } else { String::new() };
                                        links.push(Link { way: Way::Travel, zone: z.name.clone(), zone_uid: z.uid, from: middle(z), to_map: t.battle_map.clone(), to_zone: t.spawn.clone(), to: there.map(middle), problem, via: None });
                                    }
                                }
                                let other = if r.from == *place { &r.to } else { &r.from };
                                let Some(p) = w.place(other).filter(|p| !p.map.is_empty()) else { continue };
                                // (The route's own arrival point at that end, else the place's.)
                                let (to_map, to_spawn) = r.arrival_at(p);
                                let there = find(&to_map).and_then(|o| o.zones.iter().find(|x| x.name == to_spawn));
                                let problem = if find(&to_map).is_none() { format!("there is no map \"{to_map}\"") } else { String::new() };
                                links.push(Link { way: Way::Travel, zone: z.name.clone(), zone_uid: z.uid, from: middle(z), to_map, to_zone: to_spawn, to: there.map(middle), problem, via: Some((world.clone(), place.clone())) });
                            }
                            continue;
                        }
                        _ => continue,
                    };
                    let other = find(to_map);
                    let there = other.and_then(|o| o.zones.iter().find(|x| x.name == *to_zone));
                    let problem = match (way, other, there) {
                        (_, _, _) if to_map.is_empty() => "it leads nowhere yet".to_string(),
                        (_, None, _) => format!("there is no map \"{to_map}\""),
                        (Way::Portal, Some(_), None) => format!("{to_map} has no spawn zone \"{to_zone}\""),
                        (Way::Portal, Some(_), Some(x)) if x.kind != ZoneKind::Spawn => format!("\"{to_zone}\" on {to_map} isn't a spawn zone"),
                        (Way::Transition, Some(_), None) => format!("{to_map} has no zone \"{to_zone}\""),
                        (Way::Transition, Some(_), Some(x)) if !matches!(&x.kind, ZoneKind::Transition { target_map: back, target_zone: zone } if *back == map.name && *zone == z.name) => {
                            format!("\"{to_zone}\" on {to_map} doesn't lead back here")
                        }
                        _ => String::new(),
                    };
                    links.push(Link { way, zone: z.name.clone(), zone_uid: z.uid, from: middle(z), to_map: to_map.clone(), to_zone: to_zone.clone(), to: there.map(middle), problem, via: None });
                }
                for e in Edge::ALL {
                    let Some(l) = map.edges.get(e) else { continue };
                    let (w, h) = (map.width as f32, map.height as f32);
                    let from = match e {
                        Edge::North => (w / 2.0, 0.0),
                        Edge::South => (w / 2.0, h),
                        Edge::East => (w, h / 2.0),
                        Edge::West => (0.0, h / 2.0),
                    };
                    // (It arrives on the opposite edge of the neighbour.)
                    let to = find(&l.target_map).map(|o| {
                        let (ow, oh) = (o.width as f32, o.height as f32);
                        match e {
                            Edge::North => (ow / 2.0, oh),
                            Edge::South => (ow / 2.0, 0.0),
                            Edge::East => (0.0, oh / 2.0),
                            Edge::West => (ow, oh / 2.0),
                        }
                    });
                    let problem = if to.is_none() { format!("there is no map \"{}\"", l.target_map) } else { String::new() };
                    links.push(Link { way: Way::Edge, zone: String::new(), zone_uid: 0, from, to_map: l.target_map.clone(), to_zone: String::new(), to, problem, via: None });
                }
                // Events that teleport: a hatch, a ladder, a lever (the placed thing's own events and the map's; a
                // definition's events belong to no one map).
                let mut teleports: Vec<(String, (f32, f32), &[rustpg_engine::events::Trigger])> =
                    map.entities.iter().map(|e| (if e.name.is_empty() { e.def.clone() } else { e.name.clone() }, (e.x / ts, e.y / ts), e.triggers.as_slice())).collect();
                teleports.push(("The map's events".to_string(), (map.width as f32 / 2.0, map.height as f32 / 2.0), map.triggers.as_slice()));
                for (who, from, triggers) in teleports {
                    for t in triggers {
                        rustpg_engine::events::walk_actions(&t.actions, &mut |a| {
                            let rustpg_engine::events::Action::Teleport { map: to_map, spawn } = a else { return };
                            if to_map.is_empty() || *to_map == map.name || links.iter().any(|l: &Link| l.way == Way::Event && l.zone == who && l.to_map == *to_map && l.to_zone == *spawn) {
                                return;
                            }
                            let other = find(to_map);
                            let there = other.and_then(|o| o.zones.iter().find(|x| x.kind == ZoneKind::Spawn && (spawn.is_empty() || x.name == *spawn)));
                            let problem = match (other, there) {
                                (None, _) => format!("there is no map \"{to_map}\""),
                                (Some(_), None) if !spawn.is_empty() => format!("{to_map} has no spawn zone \"{spawn}\""),
                                _ => String::new(),
                            };
                            links.push(Link { way: Way::Event, zone: who.clone(), zone_uid: 0, from, to_map: to_map.clone(), to_zone: spawn.clone(), to: there.map(middle), problem, via: None });
                        });
                    }
                }
                let picture = Overview::with_decor(map, &self.assets, &self.project.db).image.bytes;
                WorldMap { name: map.name.clone(), width: map.width, height: map.height, picture, links, reached: false, distance: None }
            })
            .collect();
        // Which maps the others lead to, and how far each is from where the game starts.
        let start = self.project.config.start_map.clone();
        let targets: Vec<Vec<String>> = world.iter().map(|m| m.links.iter().map(|l| l.to_map.clone()).collect()).collect();
        for (k, map) in world.iter_mut().enumerate() {
            map.reached = map.name == start || targets.iter().enumerate().any(|(j, t)| j != k && t.contains(&map.name));
        }
        let mut frontier = vec![start];
        let mut depth = 0;
        while !frontier.is_empty() {
            let mut next = Vec::new();
            for name in frontier {
                let Some(k) = world.iter().position(|m| m.name == name && m.distance.is_none()) else { continue };
                world[k].distance = Some(depth);
                next.extend(targets[k].iter().cloned());
            }
            frontier = next;
            depth += 1;
        }
        world
    }

    /// Every world map of the project as the World view shows it: its picture (at most `side`
    /// pixels on its longer side), its places with the maps they lead to, its routes.
    pub fn survey_world_maps(&self, side: u32) -> Vec<WorldCard> {
        let load = |name: &str| match self.open_maps().into_iter().find(|d| d.map.name == name) {
            Some(doc) => Some(doc.map.clone()),
            None => self.project.load_map(name).ok(),
        };
        let mut out = Vec::new();
        for w in &self.project.db.world_maps {
            let img = (!w.picture.is_empty()).then(|| std::fs::read(self.project.root.join(&w.picture)).ok()).flatten().and_then(|bytes| rustpg_engine::imageio::Rgba::decode(&bytes).ok());
            let (picture, picture_size) = img.map_or((Vec::new(), (0, 0)), |img| {
                let k = (side as f32 / img.w.max(img.h).max(1) as f32).min(1.0);
                let small = img.resized(((img.w as f32 * k).round() as u32).max(1), ((img.h as f32 * k).round() as u32).max(1));
                let size = (small.w, small.h);
                (small.px, size)
            });
            let mut places = Vec::new();
            for p in &w.places {
                let map = if p.map.is_empty() { None } else { load(&p.map) };
                let to = map.as_ref().and_then(|m| m.zones.iter().find(|z| z.kind == ZoneKind::Spawn && (p.spawn.is_empty() || z.name == p.spawn))).map(middle);
                let problem = match (&map, p.map.is_empty()) {
                    (_, true) => "it leads to no map".to_string(),
                    (None, false) => format!("there is no map \"{}\"", p.map),
                    _ => String::new(),
                };
                places.push(CardPlace { id: p.id.clone(), name: if p.name.is_empty() { p.id.clone() } else { p.name.clone() }, x: p.x, y: p.y, map: p.map.clone(), spawn: p.spawn.clone(), to, problem });
            }
            let routes = w.routes.iter().map(|r| crate::worldedit::line_of(w, r).into_iter().map(|p| (p.x, p.y)).collect()).collect();
            out.push(WorldCard { id: w.id.clone(), name: if w.name.is_empty() { w.id.clone() } else { w.name.clone() }, width: w.width.max(1.0), height: w.height.max(1.0), picture, picture_size, places, routes });
        }
        out
    }

    /// Makes two transition zones each other's other side: `a` and `b` are (map, zone). Both
    /// maps are opened when they aren't; each change is a step of its map. The map being worked on
    /// stays it, also when nothing could be linked (then neither map is changed).
    pub fn link_transitions(&mut self, a: (&str, &str), b: (&str, &str)) -> Result<(), String> {
        if a.0 == b.0 {
            return Err("a transition joins two different maps (on one map, a portal leads to a spawn zone)".into());
        }
        let back = self.doc.as_ref().map(|d| d.map.name.clone());
        let linked = self.link_both(a, b);
        if let Some(back) = back {
            self.open_map(&back);
        }
        linked?;
        self.begin_unnamed(&format!("Link {} and {}", a.0, b.0));
        self.stale = true;
        Ok(())
    }

    /// The work of `link_transitions`: both sides are looked for before either is changed.
    /// Leaves the last map it opened as the one being worked on.
    fn link_both(&mut self, a: (&str, &str), b: (&str, &str)) -> Result<(), String> {
        for (map, zone) in [a, b] {
            self.open_map(map);
            let doc = self.doc.as_ref().filter(|d| d.map.name == map).ok_or_else(|| format!("{map} can't be opened"))?;
            if !doc.map.zones.iter().any(|z| z.name == zone) {
                return Err(format!("{map} has no zone \"{zone}\""));
            }
        }
        for (here, there) in [(a, b), (b, a)] {
            self.open_map(here.0);
            let Some(doc) = self.doc.as_mut() else { continue };
            let before = crate::doc::Objects::of(&doc.map);
            crate::mapops::set_target(&mut doc.map, here.1, there.0, there.1);
            doc.record_objects(before, "link");
        }
        Ok(())
    }

    /// Whether a transition drawn as the first of a pair can still get its other side: undone,
    /// deleted or renamed, nothing waits any more. (Of a map that isn't open only that it is there
    /// is asked: its zones changed with it open.)
    pub fn transition_waits(&self, map: &str, zone: &str) -> bool {
        match self.open_maps().into_iter().find(|d| d.map.name == map) {
            Some(doc) => doc.map.zones.iter().any(|z| z.name == zone && matches!(z.kind, ZoneKind::Transition { .. })),
            None => self.maps.iter().any(|m| m == map),
        }
    }
}
