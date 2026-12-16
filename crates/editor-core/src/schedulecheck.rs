//! The schedule check: every placed character's day walked on the maps as they are saved, without
//! a game. A stop is found wrong when its tile is off the map, when nothing walkable leads there
//! (from where the character is placed, or on another map from that map's doors), when the
//! furniture it names isn't on its map or is no furniture, and when its activity works at a prop
//! the map doesn't have or has nothing in front of it to work at (hammering, chopping, mining,
//! plain work at the air). Problems shows the lines (`Workspace::refresh_problems`); a test of the
//! example's content fails on any (`crates/editor-core/tests/content.rs`).

use std::collections::BTreeMap;

use rustpg_engine::defs::Database;
use rustpg_engine::entity::{Activity, ActivityKind, EntityInstance, EntityKind, Facing};
use rustpg_engine::gfx::prelude::{vec2, Rect};
use rustpg_engine::map::{Map, ZoneKind};

/// What is wrong with a stop: the map it is placed on, its uid, who (name or definition), whether
/// it is an error (else a warning), and the sentence.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduleIssue {
    pub map: String,
    pub uid: u32,
    pub who: String,
    pub error: bool,
    pub text: String,
}

/// A map's tiles for walking as route planning counts them when nothing moves: the collision layer
/// and the painted ground, solid decorations, solid placed props (not doors: characters open them);
/// and the edges thin walls cut (0.41: a thin wall's tile is walked, the step across its side isn't,
/// `rustpg_engine::decor::walk_grids`).
pub(crate) struct Walk {
    pub tiles: Vec<bool>,
    pub edges: Vec<u8>,
}

/// The [`Walk`] of `map`.
pub(crate) fn walk_of(map: &Map, db: &Database) -> Walk {
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    let mut solid = rustpg_engine::ground::TileGrids::of(map, &db.materials).solid;
    let edges = rustpg_engine::decor::walk_grids(map, db, &mut solid);
    for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop && e.active) {
        let Some(d) = db.prop(&e.def).filter(|d| d.solid && !d.door && !d.flat) else { continue };
        let [w, h] = d.hitbox_facing(e.facing);
        // (A tile whose inner square, 2 px in, the hitbox overlaps: as planning counts them.)
        let r = Rect::new(e.x - w / 2.0, e.y - h, w, h);
        for (tx, ty) in rustpg_engine::grid::tiles_of_rect(r, ts) {
            if map.in_bounds(tx, ty) && r.overlaps(&Rect::new(tx as f32 * ts + 2.0, ty as f32 * ts + 2.0, ts - 4.0, ts - 4.0)) {
                solid[(ty as u32 * map.width + tx as u32) as usize] = true;
            }
        }
    }
    Walk { tiles: solid.into_iter().map(|s| !s).collect(), edges }
}

/// The tiles of `map` that can be stood on ([`walk_of`]).
pub(crate) fn walkable(map: &Map, db: &Database) -> Vec<bool> {
    walk_of(map, db).tiles
}

/// The tiles reached on foot from `from`, by the steps the game's routes take
/// (`rustpg_engine::path::reachable`: eight ways, no corner cut, not across a thin wall).
fn reached(map: &Map, walk: &Walk, from: &[(i32, i32)]) -> Vec<bool> {
    let (w, h) = (map.width, map.height);
    let free = |x: i32, y: i32| map.in_bounds(x, y) && walk.tiles[(y as u32 * w + x as u32) as usize];
    let cut = |a: (i32, i32), b: (i32, i32)| rustpg_engine::decor::step_cut(&walk.edges, w, a, b);
    let mut starts = Vec::new();
    for &(x, y) in from {
        // (A start on a blocked tile, a character standing in a doorway: from its free neighbours.)
        if free(x, y) {
            starts.push((x, y));
        } else {
            starts.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(|(dx, dy)| (x + dx, y + dy)).filter(|&t| !cut((x, y), t)));
        }
    }
    rustpg_engine::path::reachable(w, h, &starts, |x, y| !free(x, y), cut)
}

/// The prop named `name` on `map`.
fn prop_named<'m>(map: &'m Map, name: &str) -> Option<&'m EntityInstance> {
    map.entities.iter().find(|e| e.kind == EntityKind::Prop && e.name == name)
}

/// Whether something stands on tile `t` of `map` to work at: a placed prop or a decoration whose
/// feet or hitbox are there, or a blocked tile (a wall, a solid thing).
fn something_at(map: &Map, db: &Database, walk: &Walk, t: (i32, i32)) -> bool {
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    if !map.in_bounds(t.0, t.1) {
        return false;
    }
    if !walk.tiles[(t.1 as u32 * map.width + t.0 as u32) as usize] {
        return true;
    }
    let tile = Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts);
    let covers = |x: f32, y: f32, hb: [f32; 2]| tile.contains(vec2(x, y - 1.0)) || Rect::new(x - hb[0] / 2.0, y - hb[1], hb[0], hb[1]).overlaps(&tile);
    map.entities.iter().any(|e| e.kind == EntityKind::Prop && e.active && covers(e.x, e.y, db.prop(&e.def).map_or([0.0, 0.0], |d| d.hitbox_facing(e.facing))))
        || map.decor.iter().any(|d| {
            let hb = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).map_or([0.0, 0.0], |p| p.hitbox);
            covers(d.x as f32, d.y as f32, hb)
        })
}

/// The entrances of `map` a visitor comes in by: the doors (portals, transitions) leading to `from`,
/// else all of them and its spawn points.
fn entrances(map: &Map, from: &str) -> Vec<(i32, i32)> {
    let centre = |z: &rustpg_engine::map::Zone| (z.x as i32 + z.w as i32 / 2, z.y as i32 + z.h as i32 / 2);
    let doors: Vec<_> = map.zones.iter().filter(|z| matches!(&z.kind, ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. } if target_map == from)).map(centre).collect();
    if !doors.is_empty() {
        return doors;
    }
    map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Portal { .. } | ZoneKind::Transition { .. } | ZoneKind::Spawn)).map(centre).collect()
}

/// Every placed character's schedule and all-day activity on `maps` (by name) checked.
pub fn check(db: &Database, maps: &BTreeMap<String, Map>) -> Vec<ScheduleIssue> {
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    let mut out = Vec::new();
    // (Each map's walkable tiles and what is reached from a start, worked out once.)
    let mut walks: BTreeMap<&str, Walk> = BTreeMap::new();
    for (name, m) in maps {
        walks.insert(name, walk_of(m, db));
    }
    for (home, m) in maps {
        for e in m.entities.iter().filter(|e| e.kind == EntityKind::Character) {
            let who = if e.name.is_empty() { e.def.clone() } else { e.name.clone() };
            let placed = rustpg_engine::grid::feet_tile(vec2(e.x, e.y), ts);
            let mut say = |error: bool, text: String| out.push(ScheduleIssue { map: home.clone(), uid: e.uid, who: who.clone(), error, text });
            if e.schedule.is_empty() {
                if let Some(a) = &e.activity {
                    activity_issues(db, m, &walks[home.as_str()], a, (placed, e.facing), "its activity", &mut say);
                }
                continue;
            }
            let home_reach = reached(m, &walks[home.as_str()], &[placed]);
            for s in &e.schedule {
                let at = format!("its stop at {}", s.time_text());
                let map_name = if s.map.is_empty() { home.as_str() } else { s.map.as_str() };
                let Some(sm) = maps.get(map_name) else { continue };
                if !sm.in_bounds(s.x, s.y) {
                    say(true, format!("{at} is at {},{}, off map {map_name}", s.x, s.y));
                    continue;
                }
                let walk = &walks[map_name];
                let reach_here = if map_name == home.as_str() { home_reach.clone() } else { reached(sm, walk, &entrances(sm, home)) };
                let idx = |x: i32, y: i32| sm.in_bounds(x, y).then(|| (y as u32 * sm.width + x as u32) as usize);
                let ok = |x: i32, y: i32| idx(x, y).is_some_and(|i| reach_here[i]);
                // Furniture and going indoors end a step short (the furniture's foot, a doorway).
                let near_ok = (s.inside || !s.prop.is_empty()) && [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].iter().any(|(dx, dy)| ok(s.x + dx, s.y + dy));
                if !ok(s.x, s.y) && !near_ok {
                    let why = if idx(s.x, s.y).is_some_and(|i| !walk.tiles[i]) { "stands on a blocked tile" } else { "can't be walked to" };
                    let from = if map_name == home.as_str() { "from where it is placed".to_string() } else { format!("from the doors of map {map_name}") };
                    say(true, format!("{at} ({},{}{}) {why} {from}", s.x, s.y, if s.map.is_empty() { String::new() } else { format!(" on {}", s.map) }));
                }
                if !s.prop.is_empty() {
                    match prop_named(sm, &s.prop) {
                        None => say(true, format!("{at} uses furniture \"{}\", which map {map_name} doesn't have", s.prop)),
                        Some(p) if db.prop(&p.def).is_some_and(|d| d.use_spot.is_none()) => say(true, format!("{at} uses \"{}\", which is no furniture (its prop has no use spot)", s.prop)),
                        Some(_) => {}
                    }
                }
                if let Some(a) = &s.activity {
                    activity_issues(db, sm, walk, a, ((s.x, s.y), s.facing.unwrap_or(e.facing)), &at, &mut say);
                }
            }
        }
    }
    out
}

/// What is wrong with activity `a` done at tile `t` facing `facing` on `map`.
fn activity_issues(db: &Database, map: &Map, walk: &Walk, a: &Activity, (t, facing): ((i32, i32), Facing), at: &str, say: &mut impl FnMut(bool, String)) {
    if !a.at.is_empty() {
        match prop_named(map, &a.at) {
            None => say(true, format!("{at}: {} works at \"{}\", which map {} doesn't have", a.kind.id(), a.at, map.name)),
            Some(p) if db.prop(&p.def).is_none() => say(true, format!("{at}: {} works at \"{}\", whose prop \"{}\" doesn't exist", a.kind.id(), a.at, p.def)),
            Some(_) => {}
        }
        return;
    }
    // Work at a thing: in front of it (or on its own tile, a stand or a block it stands at).
    if matches!(a.kind, ActivityKind::Craft | ActivityKind::Chop | ActivityKind::Mine | ActivityKind::Work) {
        let (dx, dy) = facing.dir();
        let front = (t.0 + dx as i32, t.1 + dy as i32);
        if !something_at(map, db, walk, front) && !something_at(map, db, walk, t) {
            say(false, format!("{at}: {} faces {} at {},{} with nothing there to work at (name it in *At*, or face the thing)", a.kind.id(), facing.label().to_lowercase(), t.0, t.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::entity::ScheduleStop;

    #[test]
    fn stops_out_of_reach_and_work_at_nothing_are_found() {
        let mut db = Database::default();
        db.props.push(rustpg_engine::defs::PropDef { id: "anvil".into(), solid: true, hitbox: [24.0, 16.0], ..Default::default() });
        db.reindex();
        let mut m = Map::new("town", 12, 8);
        // A wall across the map at x = 6.
        for y in 0..8 {
            m.collision[(y * 12 + 6) as usize] = rustpg_engine::map::CollisionOverride::Solid as u8;
        }
        let mut anvil = EntityInstance::new(1, EntityKind::Prop, "anvil", 2.0 * 32.0 + 16.0, 2.0 * 32.0 + 30.0);
        anvil.name = "anvil".into();
        m.entities.push(anvil);
        let mut smith = EntityInstance::new(2, EntityKind::Character, "smith", 2.0 * 32.0 + 16.0, 4.0 * 32.0 + 30.0);
        let work = |at: &str| Some(Activity { kind: ActivityKind::Craft, tool: String::new(), anim: String::new(), at: at.into() });
        smith.schedule = vec![
            // At the anvil's face: fine.
            ScheduleStop { facing: Some(Facing::Up), activity: work(""), ..ScheduleStop::new(7.0, 2, 3) },
            // Named, and there: fine.
            ScheduleStop { activity: work("anvil"), ..ScheduleStop::new(9.0, 2, 4) },
            // Beyond the wall.
            ScheduleStop::new(12.0, 9, 3),
            // In the open, hammering the air; then at an anvil the map lacks.
            ScheduleStop { facing: Some(Facing::Down), activity: work(""), ..ScheduleStop::new(13.0, 4, 6) },
            ScheduleStop { activity: work("big_anvil"), ..ScheduleStop::new(15.0, 3, 3) },
            // Off the map.
            ScheduleStop::new(18.0, 30, 3),
        ];
        m.entities.push(smith);
        let maps = BTreeMap::from([("town".to_string(), m)]);
        let found: Vec<(bool, String)> = check(&db, &maps).into_iter().map(|i| (i.error, i.text)).collect();
        let says = |part: &str| found.iter().any(|(_, t)| t.contains(part));
        assert_eq!(found.len(), 4, "{found:#?}");
        assert!(says("12:00 (9,3) can't be walked to from where it is placed"), "{found:#?}");
        assert!(says("13:00: craft faces down at 4,6 with nothing there"), "{found:#?}");
        assert!(says("\"big_anvil\", which map town doesn't have"), "{found:#?}");
        assert!(says("off map town"), "{found:#?}");
        // Working at nothing is a warning; the rest are errors.
        assert_eq!(found.iter().filter(|(e, _)| !e).count(), 1);
    }

    /// A thin wall (0.41) cuts the edge it stands on, as in the game: the tile it stands in is
    /// walked (a stop there is no stop on a blocked tile), a room it closes all round can't be
    /// walked into, and one with a doorway in it can.
    #[test]
    fn a_thin_wall_cuts_its_edge_not_its_tile() {
        use rustpg_engine::decor::{Decor, DecorLayer};
        let mut db = Database::default();
        db.props.push(rustpg_engine::defs::PropDef { id: "wall".into(), solid: true, hitbox: [32.0, 8.0], block: 48.0, ..Default::default() });
        db.reindex();
        let mut m = Map::new("house", 10, 8);
        m.decor_defs.push("wall".into());
        // A wall along the foot of row 3, x 0 to 9, with a doorway at x 7 when `door`.
        let walls = |m: &mut Map, door: bool| {
            m.decor.clear();
            for x in (0..10).filter(|&x| !(door && x == 7)) {
                m.decor.push(Decor { def: 0, x: x * 32 + 16, y: 4 * 32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
            }
        };
        walls(&mut m, false);
        let mut maid = EntityInstance::new(1, EntityKind::Character, "maid", 2.0 * 32.0 + 16.0, 6.0 * 32.0 + 30.0);
        maid.schedule = vec![ScheduleStop::new(8.0, 2, 3), ScheduleStop::new(9.0, 2, 4), ScheduleStop::new(10.0, 2, 1)];
        m.entities.push(maid);
        let walk = walk_of(&m, &db);
        assert!(walk.tiles[3 * 10 + 2] && walk.tiles[4 * 10 + 2], "the wall's tile and the one below are walked");
        let found = |m: &Map| check(&db, &BTreeMap::from([("house".to_string(), m.clone())])).into_iter().map(|i| i.text).collect::<Vec<_>>();
        let shut = found(&m);
        assert_eq!(shut.len(), 2, "{shut:#?}");
        assert!(shut.iter().all(|t| t.contains("can't be walked to") && !t.contains("blocked")), "{shut:#?}");
        assert!(!shut.iter().any(|t| t.contains("(2,4)")), "{shut:#?}");
        walls(&mut m, true);
        assert_eq!(found(&m), Vec::<String>::new(), "through the doorway");
    }
}
