//! The interiors check (0.41, *Interiors*): the maps lit *Indoors* read as the game finds their rooms
//! ([`rustpg_engine::rooms::Rooms`]), without a game. It names a room nothing leads out of (no door to
//! another room, no portal, transition or drop in it, no door that is a way out), a door with no room
//! and no way out on one of its sides, a map with nothing that lights it (no lamp, fire, candle or
//! window), a window on a wall between two rooms (no daylight comes through it), and a portal to
//! another indoor map (a stair to a level) with nothing on that map leading back. Problems shows the
//! lines (`Workspace::refresh_problems`), with *Take it away* and *Add the way back* where the fix is
//! plain (`Workspace::quick_fix`).

use std::collections::{BTreeMap, BTreeSet};

use rustpg_engine::defs::{Database, PropDef};
use rustpg_engine::entity::{EntityKind, Facing};
use rustpg_engine::gfx::prelude::{vec2, Rect, Vec2};
use rustpg_engine::map::{LightMode, Map, ZoneKind};
use rustpg_engine::rooms::{self, Rooms};

/// What is wrong, where: the map, the tile it is about, who (for the Problems list's place), the
/// sentence, and what it is (for the fix).
#[derive(Clone, Debug, PartialEq)]
pub struct InteriorIssue {
    pub map: String,
    pub tile: (i32, i32),
    pub who: String,
    pub text: String,
    pub kind: IssueKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IssueKind {
    /// A room nothing leads out of.
    NoWayOut,
    /// A placed door (its uid) with nothing on one side.
    DoorToNowhere(u32),
    /// The map has no light at all.
    NoLight,
    /// A window on an inner wall.
    InnerWindow,
    /// A portal (its uid) to another indoor map that has no way back.
    NoWayBack(u32),
}

/// The start of each issue's sentence: what [`crate::problems::Problem::quick_fixes`] recognizes.
pub const NO_WAY_OUT: &str = "is a room nothing leads out of";
pub const DOOR_TO_NOWHERE: &str = "the door leads nowhere";
pub const NO_LIGHT: &str = "is lit Indoors but nothing on it gives light";
pub const INNER_WINDOW: &str = "the window is on a wall between two rooms";
pub const NO_WAY_BACK: &str = "the stair leads to the level";

/// Whether prop `p` lights anything: a light of its own or of one of its states, or a window.
pub fn gives_light(p: &PropDef) -> bool {
    p.light.is_some() || p.states.iter().any(|s| s.light.is_some()) || p.window > 0.0
}

/// The two points either side of a thin footprint `r` across its short side (north / south of an
/// east-west piece, west / east of a north-south one), `beyond` pixels past it.
fn sides(r: Rect, beyond: f32) -> (Vec2, Vec2) {
    let c = r.center();
    if r.w >= r.h {
        (vec2(c.x, r.y - beyond), vec2(c.x, r.y + r.h + beyond))
    } else {
        (vec2(r.x - beyond, c.y), vec2(r.x + r.w + beyond, c.y))
    }
}

/// The rooms either side of a thin footprint `r`.
fn rooms_beside(rooms: &Rooms, r: Rect) -> (Option<u16>, Option<u16>) {
    let (a, b) = sides(r, 16.0);
    (rooms.at(a), rooms.at(b))
}

fn tile_of(p: Vec2) -> (i32, i32) {
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    ((p.x / ts).floor() as i32, ((p.y - 1.0) / ts).floor() as i32)
}

/// Whether a zone leads somewhere else (a way out of the room it lies in).
fn leads_away(k: &ZoneKind) -> bool {
    matches!(k, ZoneKind::Portal { .. } | ZoneKind::Transition { .. } | ZoneKind::Drop { .. } | ZoneKind::WorldExit { .. })
}

/// The maps a map's zones lead to.
fn targets(m: &Map) -> BTreeSet<&str> {
    m.zones
        .iter()
        .filter_map(|z| match &z.kind {
            ZoneKind::Portal { target_map, .. } | ZoneKind::Transition { target_map, .. } => Some(target_map.as_str()),
            ZoneKind::Drop { target_map, .. } if !target_map.is_empty() => Some(target_map.as_str()),
            _ => None,
        })
        .collect()
}

/// The windows of a map (scenery and placed) on a wall between two rooms: their feet (pixels).
pub fn inner_windows(map: &Map, db: &Database, rooms: &Rooms) -> Vec<(Vec2, String)> {
    let mut out = Vec::new();
    let mut look = |p: &PropDef, facing: Facing, feet: Vec2| {
        if p.window <= 0.0 {
            return;
        }
        let r = rooms::footprint(p, facing, feet);
        if let (Some(_), Some(_)) = rooms_beside(rooms, r) {
            out.push((feet, if p.name.is_empty() { p.id.clone() } else { p.name.clone() }));
        }
    };
    for d in &map.decor {
        if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
            look(p, if p.turns() { d.facing() } else { Facing::Down }, vec2(d.x as f32, d.y as f32));
        }
    }
    for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
        if let Some(p) = db.prop(&e.def) {
            look(p, e.facing, vec2(e.x, e.y));
        }
    }
    out
}

/// Every issue of the indoor maps of `maps`.
pub fn check(db: &Database, maps: &BTreeMap<String, Map>) -> Vec<InteriorIssue> {
    let mut out = Vec::new();
    for (name, m) in maps.iter().filter(|(_, m)| m.lighting.mode == LightMode::Indoors) {
        let rooms = Rooms::of(m, db);
        // Ways out: zones that lead away, and the doors standing in a portal left by its door.
        let mut out_of: BTreeSet<u16> = BTreeSet::new();
        for z in m.zones.iter().filter(|z| leads_away(&z.kind)) {
            for y in z.y..z.y + z.h.max(1) {
                for x in z.x..z.x + z.w.max(1) {
                    if let Some(r) = rooms.tile(x as i32, y as i32) {
                        out_of.insert(r);
                    }
                }
            }
        }
        // A round room's doorways lead out of it (its ring counts them closed for the fill).
        for ring in Rooms::rings(m, db) {
            for &(at, out, _) in &ring.doors {
                out_of.extend([8.0, 24.0, 40.0].into_iter().find_map(|d| rooms.at(at - out * (ring.thick + d))));
            }
        }
        // Doors between rooms (both sides), and doors that lead out.
        let mut links: Vec<(u16, u16)> = Vec::new();
        for e in m.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            let Some(p) = db.prop(&e.def).filter(|p| p.door) else { continue };
            let r = rooms::footprint(p, e.facing, vec2(e.x, e.y));
            let (a, b) = rooms_beside(&rooms, r);
            let way_out = rooms::way_out(m, p, r);
            if way_out {
                out_of.extend(a.into_iter().chain(b));
            }
            match (a, b) {
                (Some(a), Some(b)) => links.push((a, b)),
                _ if way_out => {}
                // (A door standing in the open on a map with no rooms at all is no interior's.)
                (None, None) if rooms.count == 0 => {}
                _ => {
                    let who = if e.name.is_empty() { format!("{} at {},{}", p.name, tile_of(vec2(e.x, e.y)).0, tile_of(vec2(e.x, e.y)).1) } else { e.name.clone() };
                    out.push(InteriorIssue {
                        map: name.clone(),
                        tile: tile_of(vec2(e.x, e.y)),
                        who,
                        text: format!("{DOOR_TO_NOWHERE}: on one side of it is no room, and no portal left by its door stands there (a door in an outer wall that is the way out needs a portal Left by its door in front of it)"),
                        kind: IssueKind::DoorToNowhere(e.uid),
                    });
                }
            }
        }
        // The rooms joined to a way out through doors.
        let mut reached = out_of.clone();
        loop {
            let before = reached.len();
            for (a, b) in &links {
                if reached.contains(a) || reached.contains(b) {
                    reached.insert(*a);
                    reached.insert(*b);
                }
            }
            if reached.len() == before {
                break;
            }
        }
        // (A map with no way out at all is reached by a script or a trigger: its rooms aren't named.)
        let any_way = m.zones.iter().any(|z| leads_away(&z.kind)) || [&m.edges.north, &m.edges.south, &m.edges.east, &m.edges.west].iter().any(|e| e.is_some());
        if any_way {
            for room in (1..=rooms.count).filter(|r| !reached.contains(r)) {
                let Some(&(y, x, _)) = rooms.runs(room).first() else { continue };
                out.push(InteriorIssue {
                    map: name.clone(),
                    tile: (x as i32, y as i32),
                    who: format!("the room at {x},{y} ({} tiles)", rooms.size(room)),
                    text: format!("{NO_WAY_OUT}: no door joins it to another room and no portal or transition stands in it, so nobody gets in or out"),
                    kind: IssueKind::NoWayOut,
                });
            }
        }
        // Light.
        let lit = m.decor.iter().any(|d| m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(gives_light))
            || m.entities.iter().any(|e| {
                e.light.is_some()
                    || match e.kind {
                        EntityKind::Prop => db.prop(&e.def).is_some_and(gives_light),
                        EntityKind::Character => db.character(&e.def).is_some_and(|c| c.light.is_some()),
                        EntityKind::Item => db.item(&e.def).is_some_and(|i| i.light.is_some()),
                    }
            });
        if !lit {
            out.push(InteriorIssue {
                map: name.clone(),
                tile: (0, 0),
                who: "lighting".into(),
                text: format!("{NO_LIGHT} (no lamp, candle, fire or window): it is dark but for the dim fill. Place a lamp or a candle, or put windows on its outer walls"),
                kind: IssueKind::NoLight,
            });
        }
        for (feet, label) in inner_windows(m, db, &rooms) {
            let t = tile_of(feet);
            out.push(InteriorIssue {
                map: name.clone(),
                tile: t,
                who: format!("{label} at {},{}", t.0, t.1),
                text: format!("{INNER_WINDOW}: no daylight comes through it (windows let in light on outer walls)"),
                kind: IssueKind::InnerWindow,
            });
        }
        // Stairs: a portal to another indoor map, which has nothing leading back.
        for z in &m.zones {
            let ZoneKind::Portal { target_map, .. } = &z.kind else { continue };
            let Some(there) = maps.get(target_map).filter(|t| t.lighting.mode == LightMode::Indoors && target_map != name) else { continue };
            if !targets(there).contains(name.as_str()) {
                out.push(InteriorIssue {
                    map: name.clone(),
                    tile: (z.x as i32, z.y as i32),
                    who: format!("zone {}", z.name),
                    text: format!("{NO_WAY_BACK} {target_map}, but nothing on {target_map} leads back here"),
                    kind: IssueKind::NoWayBack(z.uid),
                });
            }
        }
    }
    out
}

impl crate::workspace::Workspace {
    /// The fix *Take it away* of a window on an inner wall: the windows on map `map` standing on
    /// tile `at` that lie between two rooms are taken away (one step), and the map is saved.
    pub fn take_inner_window(&mut self, map: &str, at: (i32, i32)) -> Result<String, String> {
        let front = self.doc.as_ref().map(|d| d.map.name.clone());
        self.open_map(map);
        let Some(snap) = self.snap_map().filter(|_| self.doc.as_ref().is_some_and(|d| d.map.name == map)) else { return Err(format!("the map {map} can't be opened")) };
        let db = self.project.db.clone();
        let Some(doc) = self.doc.as_mut() else { return Err(format!("the map {map} can't be opened")) };
        let rooms = Rooms::of(&doc.map, &db);
        let inner: Vec<Vec2> = inner_windows(&doc.map, &db, &rooms).into_iter().map(|(f, _)| f).filter(|f| tile_of(*f) == at).collect();
        let before = (doc.map.decor.len(), doc.map.entities.len());
        let defs = doc.map.decor_defs.clone();
        doc.map.decor.retain(|d| !(inner.contains(&vec2(d.x as f32, d.y as f32)) && defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| p.window > 0.0)));
        doc.map.entities.retain(|e| !(e.kind == EntityKind::Prop && inner.contains(&vec2(e.x, e.y)) && db.prop(&e.def).is_some_and(|p| p.window > 0.0)));
        let gone = before.0 + before.1 - doc.map.decor.len() - doc.map.entities.len();
        if gone == 0 {
            if let Some(f) = front {
                self.open_map(&f);
            }
            return Err(format!("no window between two rooms stands at tile {}, {} of {map} any more", at.0, at.1));
        }
        self.commit_map(*snap, "Take a window off an inner wall");
        self.save_map()?;
        if let Some(f) = front.filter(|f| f != map) {
            self.open_map(&f);
        }
        Ok(format!("Took the window at tile {}, {} of {map} away", at.0, at.1))
    }

    /// The fix *Add the way back* of a stair (portal `uid` on map `map`) to a level with nothing
    /// leading back: on the level, a portal of one tile back to `map` on a free tile beside the
    /// spawn it arrives at, leading to a spawn beside the stair's portal on `map` (made when there
    /// is none within two tiles). Both maps saved.
    pub fn add_way_back(&mut self, map: &str, uid: u32) -> Result<String, String> {
        use rustpg_engine::map::Zone;
        let front = self.doc.as_ref().map(|d| d.map.name.clone());
        let back_to = |ws: &mut Self| {
            if let Some(f) = front.clone() {
                ws.open_map(&f);
            }
        };
        self.open_map(map);
        let Some(doc) = self.doc.as_ref().filter(|d| d.map.name == map) else { return Err(format!("the map {map} can't be opened")) };
        let Some(z) = doc.map.zones.iter().find(|z| z.uid == uid).cloned() else {
            back_to(self);
            return Err(format!("{map} has no zone {uid} any more"));
        };
        let ZoneKind::Portal { target_map, target_spawn, .. } = z.kind.clone() else {
            back_to(self);
            return Err("that zone is no portal".into());
        };
        let db = self.project.db.clone();
        let free = |m: &Map, near: (i32, i32), avoid: &[(i32, i32)]| -> Option<(i32, i32)> {
            let grids = rustpg_engine::ground::TileGrids::of(m, &db.materials);
            let mut solid = grids.solid;
            rustpg_engine::decor::mark_solid_tiles(m, &db, &mut solid);
            let taken = |x: i32, y: i32| m.zones.iter().any(|z| x >= z.x as i32 && y >= z.y as i32 && x < (z.x + z.w.max(1)) as i32 && y < (z.y + z.h.max(1)) as i32);
            [(0, 1), (1, 0), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)]
                .into_iter()
                .map(|(dx, dy)| (near.0 + dx, near.1 + dy))
                .find(|&(x, y)| m.in_bounds(x, y) && !solid[(y as u32 * m.width + x as u32) as usize] && !taken(x, y) && !avoid.contains(&(x, y)))
        };
        // Here: a spawn within two tiles of the stair, or a new one beside it.
        let here = (z.x as i32, z.y as i32);
        let near_spawn = doc.map.zones.iter().filter(|s| s.kind == ZoneKind::Spawn).find(|s| (s.x as i32 - here.0).abs() <= 2 && (s.y as i32 - here.1).abs() <= 2).map(|s| s.name.clone());
        let spawn_here = match near_spawn {
            Some(n) => n,
            None => {
                let Some((x, y)) = free(&doc.map, here, &[]) else {
                    back_to(self);
                    return Err(format!("no free tile beside the stair on {map} for the spawn the way back arrives at"));
                };
                let name = crate::mapops::unique_zone_name(&doc.map, &format!("from_{target_map}"));
                let label = format!("Add the spawn {name} beside the stair to {target_map}");
                self.begin(&label);
                let Some(doc) = self.doc.as_mut() else { return Err(format!("the map {map} can't be opened")) };
                let before = crate::doc::Objects::of(&doc.map);
                let uid = doc.map.alloc_uid();
                doc.map.zones.push(Zone { uid, name: name.clone(), x: x as u32, y: y as u32, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: Vec::new(), loot: None, shape: Default::default() });
                doc.record_objects(before, "zone");
                self.save_map()?;
                name
            }
        };
        // There: the portal back beside the spawn it arrives at.
        self.open_map(&target_map);
        let Some(doc) = self.doc.as_ref().filter(|d| d.map.name == target_map) else {
            back_to(self);
            return Err(format!("the map {target_map} can't be opened"));
        };
        let arrive = doc.map.zones.iter().filter(|s| s.kind == ZoneKind::Spawn).find(|s| target_spawn.is_empty() || s.name == target_spawn).map(|s| (s.x as i32, s.y as i32));
        let Some(arrive) = arrive else {
            back_to(self);
            return Err(format!("{target_map} has no spawn \"{target_spawn}\" to put the way back beside"));
        };
        let Some((x, y)) = free(&doc.map, arrive, &[]) else {
            back_to(self);
            return Err(format!("no free tile beside the spawn on {target_map} for the way back"));
        };
        let name = crate::mapops::unique_zone_name(&doc.map, &format!("to_{map}"));
        let label = format!("Add the way back from {target_map} to {map}");
        self.begin(&label);
        let Some(doc) = self.doc.as_mut() else { return Err(format!("the map {target_map} can't be opened")) };
        let before = crate::doc::Objects::of(&doc.map);
        let uid = doc.map.alloc_uid();
        doc.map.zones.push(Zone { uid, name: name.clone(), x: x as u32, y: y as u32, w: 1, h: 1, kind: ZoneKind::Portal { target_map: map.to_string(), target_spawn: spawn_here.clone(), by_door: false }, triggers: Vec::new(), loot: None, shape: Default::default() });
        doc.record_objects(before, "zone");
        self.save_map()?;
        self.stale = true;
        back_to(self);
        Ok(format!("{target_map} leads back to {map} by the portal {name} at tile {x}, {y} (to the spawn {spawn_here})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::decor::Decor;
    use rustpg_engine::entity::EntityInstance;
    use rustpg_engine::map::{MapLighting, Zone};

    /// A database with a thin wall piece, a door, a window and a candle.
    fn db() -> Database {
        let mut db = Database::default();
        let wall = PropDef { block: 48.0, hitbox: [32.0, 8.0], solid: true, ..PropDef::fresh("wall") };
        let door = PropDef { door: true, hitbox: [32.0, 8.0], solid: true, model: "door".into(), ..PropDef::fresh("door") };
        let window = PropDef { window: 1.0, hitbox: [40.0, 12.0], model: "window".into(), ..PropDef::fresh("window") };
        let candle = PropDef { light: Some(Default::default()), ..PropDef::fresh("candle") };
        db.props = vec![wall, door, window, candle];
        db.reindex();
        db
    }

    fn piece(m: &mut Map, id: &str, x: i32, y: i32, turn: u8) {
        let slot = m.decor_slot(id);
        let mut d = Decor { def: slot, x, y, flip: false, state: 0, layer: Default::default(), angle: 0 };
        d.set_turn(turn);
        m.decor.push(d);
    }

    /// Two rooms side by side on a 12 x 8 map: tiles 1..=4 and 5..=9 of rows 2..=4, a wall between
    /// them on the west side of column 5 (thin pieces: east-west ones 32 x 8 at the foot of the row
    /// above or the top of the row below, north-south ones turned, 8 x 32, on a column's side).
    fn two_rooms() -> Map {
        let mut m = Map::new("inside", 12, 8);
        m.lighting = MapLighting { mode: LightMode::Indoors, ..m.lighting };
        for x in 1..10 {
            piece(&mut m, "wall", x * 32 + 16, 2 * 32, 0);
            piece(&mut m, "wall", x * 32 + 16, 5 * 32 + 8, 0);
        }
        for y in 2..5 {
            // (Turned: the feet are the footprint's foot middle; 8 wide, 32 deep.)
            piece(&mut m, "wall", 32 - 4, y * 32 + 32, 3);
            piece(&mut m, "wall", 5 * 32 + 4, y * 32 + 32, 3);
            piece(&mut m, "wall", 10 * 32 + 4, y * 32 + 32, 3);
        }
        m
    }

    fn issues(m: &Map) -> Vec<InteriorIssue> {
        let db = db();
        check(&db, &BTreeMap::from([(m.name.clone(), m.clone())]))
    }

    #[test]
    fn a_closed_room_without_door_or_portal_has_no_way_out_and_a_dark_map_is_named() {
        let mut m = two_rooms();
        let rooms = Rooms::of(&m, &db());
        assert_eq!(rooms.count, 2, "two rooms: {rooms:?}");
        // A portal in the west room only: the east one has no way out; nothing gives light.
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "out".into(), x: 2, y: 3, w: 1, h: 1, kind: ZoneKind::Portal { target_map: "street".into(), target_spawn: "door".into(), by_door: false }, triggers: vec![], loot: None, shape: Default::default() });
        let found = issues(&m);
        let kinds: Vec<&IssueKind> = found.iter().map(|i| &i.kind).collect();
        assert_eq!(kinds, vec![&IssueKind::NoWayOut, &IssueKind::NoLight], "{found:?}");
        assert!(found[0].text.starts_with(NO_WAY_OUT) && found[0].tile == (5, 2), "{found:?}");
        // A door in the wall between them (its middle piece taken out): both rooms are reached.
        let mid = m.decor.iter().position(|d| d.x == 5 * 32 + 4 && d.y == 4 * 32).unwrap();
        m.decor.remove(mid);
        let uid = m.alloc_uid();
        let mut door = EntityInstance::new(uid, EntityKind::Prop, "door", (5 * 32 + 4) as f32, (4 * 32) as f32);
        door.facing = Facing::Right;
        m.entities.push(door);
        piece(&mut m, "candle", 3 * 32, 3 * 32, 0);
        assert_eq!(issues(&m), vec![], "a door joins the rooms, a candle lights them");
    }

    #[test]
    fn a_door_to_nowhere_a_window_between_rooms_and_a_stair_without_its_partner() {
        let mut m = two_rooms();
        piece(&mut m, "candle", 3 * 32, 3 * 32, 0);
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "up".into(), x: 2, y: 3, w: 1, h: 1, kind: ZoneKind::Portal { target_map: "upper".into(), target_spawn: "stair".into(), by_door: false }, triggers: vec![], loot: None, shape: Default::default() });
        let uid2 = m.alloc_uid();
        m.zones.push(Zone { uid: uid2, name: "in east".into(), x: 7, y: 3, w: 1, h: 1, kind: ZoneKind::Portal { target_map: "street".into(), target_spawn: "door".into(), by_door: false }, triggers: vec![], loot: None, shape: Default::default() });
        // A door in the north wall of the west room, nothing beyond it.
        let n = m.decor.iter().position(|d| d.x == 2 * 32 + 16 && d.y == 2 * 32).unwrap();
        m.decor.remove(n);
        let duid = m.alloc_uid();
        m.entities.push(EntityInstance::new(duid, EntityKind::Prop, "door", (2 * 32 + 16) as f32, (2 * 32) as f32));
        // A window on the wall between the rooms (turned onto its east face).
        piece(&mut m, "window", 5 * 32 + 8 + 6, 3 * 32 + 16 + 20, 3);
        // The upper level, indoors, with no way back.
        let mut upper = Map::new("upper", 12, 8);
        upper.lighting = MapLighting { mode: LightMode::Indoors, ..upper.lighting };
        let db = db();
        let found = check(&db, &BTreeMap::from([(m.name.clone(), m.clone()), ("upper".to_string(), upper.clone())]));
        let kinds: Vec<IssueKind> = found.iter().filter(|i| i.map == "inside").map(|i| i.kind.clone()).collect();
        assert_eq!(kinds, vec![IssueKind::DoorToNowhere(duid), IssueKind::InnerWindow, IssueKind::NoWayBack(uid)], "{found:?}");
        // The upper level is dark (and has no rooms).
        assert!(found.iter().any(|i| i.map == "upper" && i.kind == IssueKind::NoLight));
        // A way back on the upper level: the stair is no longer named.
        let zu = upper.alloc_uid();
        upper.zones.push(Zone { uid: zu, name: "down".into(), x: 2, y: 3, w: 1, h: 1, kind: ZoneKind::Portal { target_map: "inside".into(), target_spawn: "".into(), by_door: false }, triggers: vec![], loot: None, shape: Default::default() });
        let found = check(&db, &BTreeMap::from([(m.name.clone(), m), ("upper".to_string(), upper)]));
        assert!(!found.iter().any(|i| matches!(i.kind, IssueKind::NoWayBack(_))), "{found:?}");
    }
}
