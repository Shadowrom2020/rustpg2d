//! The minimap's picture of a map about to be entered, its CPU part made beside the frame: the
//! things of its decorations (sorted, and thinned as the minimap thins them) and the masks of
//! every band of its ground (`mapdraw.rs`), on a thread started when the map is there (a map
//! change's fade-out, the start of a game). The map's first frames then only merge the props
//! placed now into the things and draw (`parchment.rs` `begin_ink_picture_with`); its picture on
//! the card is made in the fade-out too (`worldmap.target_ahead`). Nothing of the game is touched
//! on the thread: it reads a copy of the map's ground and decorations and plain tables made from
//! the definitions, and gives the same things and masks as made in the frame.

use std::collections::HashMap;

use crate::ground::MapKind;
use crate::map::Map;
use crate::mapdraw::{self, Masks, PropLook, Thing};

/// What a minimap's picture of a map needs made beside the frame.
pub(super) struct MiniPre {
    pub map: String,
    /// The trees' spacing it was made for, the masks' texels a tile.
    pub spacing: f32,
    pub k: u32,
    /// The decorations' things, sorted; and thinned.
    pub decor: Vec<Thing>,
    pub thinned: Vec<Thing>,
    pub kinds: Vec<MapKind>,
    /// Every band's masks (none when the ground shows nothing: `draw_ink_ground` draws none then).
    pub masks: Vec<Masks>,
    /// The props the map places (definition, feet, quarter turns) as it was given them; the
    /// things with them merged in and thinned, and the walls' open edges of those: what the
    /// minimap shows when the props placed on entering it are these.
    pub placed: Vec<(String, gfx::prelude::Vec2, u8)>,
    pub merged: Vec<Thing>,
    pub edges: Vec<[bool; 4]>,
}

/// What the thread is given besides the map.
pub(super) struct Ask {
    pub shown: f32,
    pub ppt: f32,
    pub spacing: f32,
    pub ts: f32,
    /// What the map shows of each prop its decorations and its placed props name.
    pub looks: HashMap<String, PropLook>,
    pub kinds: Vec<MapKind>,
    /// The props it places, as the map has them (definition, feet, quarter turns).
    pub placed: Vec<(String, gfx::prelude::Vec2, u8)>,
}

/// A minimap's picture being made beside the frame.
pub(super) struct Pending {
    pub map: String,
    pub shown: f32,
    thread: std::thread::JoinHandle<MiniPre>,
}

/// What a frame finds of it ([`super::Game::minimap_pre`]).
pub(super) enum Got {
    /// Still being made: the picture waits for it.
    Waiting,
    Made(MiniPre),
    /// None for this map (or it couldn't be made): the picture is made in the frame.
    None,
}

/// The CPU part of map `map`'s minimap picture (any thread).
pub(super) fn make(map: &Map, ask: &Ask) -> MiniPre {
    let look = |id: &str| ask.looks.get(id).copied();
    let decor = mapdraw::decor_things(map, &look);
    let mut thinned = decor.clone();
    mapdraw::thin_things(&mut thinned, ask.spacing);
    let placed = mapdraw::placed_things_with(ask.placed.iter().map(|(d, p, t)| (d.as_str(), *p, *t)), &look);
    let mut merged = mapdraw::merge_things(&decor, &placed);
    mapdraw::thin_things(&mut merged, ask.spacing);
    let edges = mapdraw::open_edges(&mapdraw::wall_boxes(&merged));
    let k = mapdraw::texels_per_tile(ask.ppt / super::parchment::SUPERSAMPLE);
    let (mw, mh) = (map.width.max(1) as f32, map.height.max(1) as f32);
    let world = gfx::prelude::vec2(mw * ask.ts, mh * ask.ts);
    let shows = !map.ground.is_empty() && !ask.kinds.iter().all(|k| matches!(k, MapKind::Plain | MapKind::Auto));
    let masks = if shows { (0..super::parchment::bands(mh)).map(|b| mapdraw::masks(map, &ask.kinds, super::parchment::band_of(b, world, ask.ts).1, k)).collect() } else { Vec::new() };
    MiniPre { map: map.name.clone(), spacing: ask.spacing, k, decor, thinned, kinds: ask.kinds.clone(), masks, placed: ask.placed.clone(), merged, edges }
}

/// What of map `m` the thread reads: its size, materials, ground and decorations.
fn light_copy(m: &Map) -> Map {
    let mut c = Map::new(&m.name, 1, 1);
    c.width = m.width;
    c.height = m.height;
    c.materials = m.materials.clone();
    c.ground = m.ground.clone();
    c.decor_defs = m.decor_defs.clone();
    c.decor = m.decor.clone();
    c
}

/// Starts making map `map`'s minimap picture's CPU part on a thread (None: no thread).
pub(super) fn start(map: &Map, ask: Ask) -> Option<Pending> {
    let copy = light_copy(map);
    let shown = ask.shown;
    let thread = std::thread::Builder::new()
        .name("rustpg-minimap".into())
        .spawn(move || {
            let watch = crate::perf::Watch::start();
            let made = make(&copy, &ask);
            crate::perf::step("map", "minimap_made", watch.total(), &format!("map={} things={} bands={}", made.map, made.decor.len(), made.masks.len()));
            made
        })
        .ok()?;
    Some(Pending { map: map.name.clone(), shown, thread })
}

impl Pending {
    pub(super) fn done(&self) -> bool {
        self.thread.is_finished()
    }

    pub(super) fn take(self) -> Option<MiniPre> {
        self.thread.join().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decor::{Decor, DecorLayer};
    use crate::defs::{Database, PropDef};
    use crate::defs::MapSymbol;
    use crate::ground::MaterialDef;

    /// What the thread makes of a copy of the map is what the frame makes of the map: the
    /// decorations' things, thinned and not, and every band's masks (bands of a map 70 tiles tall:
    /// the last one short).
    #[test]
    fn made_beside_the_frame_is_made_in_the_frame() {
        let ts = 32.0;
        let oak = PropDef { hitbox: [12.0, 10.0], map_symbol: MapSymbol::Tree, ..PropDef::fresh("oak") };
        let rock = PropDef { hitbox: [20.0, 14.0], map_symbol: MapSymbol::Rock, ..PropDef::fresh("rock") };
        let wall = PropDef { hitbox: [32.0, 8.0], map_symbol: MapSymbol::Wall, ..PropDef::fresh("wall") };
        let water = MaterialDef { map_kind: MapKind::Water, ..MaterialDef::fresh("water") };
        let road = MaterialDef { map_kind: MapKind::Road, ..MaterialDef::fresh("road") };
        let mut db = Database { props: vec![oak, rock, wall], materials: vec![water, road], ..Default::default() };
        db.reindex();
        let mut map = Map::new("m", 50, 70);
        map.materials = vec!["water".into(), "road".into()];
        map.ground.paint_rect((300.0, 300.0), (900.0, 1500.0), 1);
        map.ground.paint_rect((0.0, 2000.0), (1599.0, 2100.0), 2);
        let mut seed = 5u32;
        let mut next = move |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for _ in 0..400 {
            let def = map.decor_slot(["oak", "rock", "none"][next(3) as usize]);
            map.decor.push(Decor { def, x: next(1600) as i32, y: next(2240) as i32, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        }
        let kinds = mapdraw::slot_kinds(&map, &db);
        let looks = ["oak", "rock", "wall"].iter().filter_map(|id| Some((id.to_string(), PropLook::of(db.prop(id)?)))).collect();
        let (shown, ppt, spacing) = (6.0, 12.0, 1.5 * ts);
        // Props placed among them: trees, rocks and walls.
        let placed: Vec<(String, gfx::prelude::Vec2, u8)> = (0..60).map(|_| (["oak", "rock", "wall"][next(3) as usize].to_string(), gfx::prelude::vec2(next(1600) as f32, next(2240) as f32), next(4) as u8)).collect();
        let ask = Ask { shown, ppt, spacing, ts, looks, kinds: kinds.clone(), placed: placed.clone() };
        let made = start(&map, ask).expect("a thread").take().expect("made");
        assert_eq!(made.decor, mapdraw::decor_things(&map, &|id| db.prop(id).map(PropLook::of)));
        assert_eq!(made.thinned, mapdraw::things(&map, &db, std::iter::empty(), spacing));
        let with = || placed.iter().map(|(d, p, t)| (d.as_str(), *p, *t));
        let merged = mapdraw::things(&map, &db, with(), spacing);
        assert!(merged.iter().any(|t| matches!(t.sym, MapSymbol::Wall)), "walls among them");
        assert_eq!(made.merged, merged);
        assert_eq!(made.edges, mapdraw::open_edges(&mapdraw::wall_boxes(&merged)));
        let world = gfx::prelude::vec2(50.0 * ts, 70.0 * ts);
        let k = mapdraw::texels_per_tile(ppt / super::super::parchment::SUPERSAMPLE);
        assert_eq!(made.masks.len(), 3);
        for (b, m) in made.masks.iter().enumerate() {
            let want = mapdraw::masks(&map, &kinds, super::super::parchment::band_of(b as u32, world, ts).1, k);
            assert!(m.a == want.a && m.b == want.b && m.c == want.c && (m.w, m.h, m.k, m.origin) == (want.w, want.h, want.k, want.origin), "band {b}");
        }
    }
}
