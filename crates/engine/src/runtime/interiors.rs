//! Inside a building in the running game (a map lit *Indoors*, 0.41 *Interiors*): the rooms
//! (`crate::rooms`, found when the map is entered), the near walls drawn low, the windows and the
//! light of the hour through them (`render::interior`), the lights whose shadows are drawn, and the
//! `status` field `room=`.

use gfx::prelude::*;

use super::Game;
use crate::entity::{EntityKind, Facing};
use crate::map::{LightMode, Map};
use crate::render::{self, interior};

/// What the light inside is this frame: the rooms' fills, the windows' patches, the light of the
/// hero's room where nothing else lights it.
pub(super) struct IndoorLight {
    pub fills: Vec<(Rect, Color)>,
    pub patches: Vec<interior::Patch>,
    pub fill: Color,
}

impl Game {
    /// Whether the map is the inside of a building (lit *Indoors*).
    pub(super) fn indoors(&self) -> bool {
        self.loaded.map.lighting.mode == LightMode::Indoors
    }

    /// Where `map`'s windows stand (props that let in light: scenery and placed props).
    pub(super) fn window_spots_of(&self, map: &Map) -> Vec<(String, Facing, Vec2)> {
        let db = &self.project.db;
        let mut out = Vec::new();
        for d in &map.decor {
            let Some((id, p)) = map.decor_defs.get(d.def as usize).and_then(|id| Some((id, db.prop(id)?))) else { continue };
            if p.window > 0.0 {
                out.push((id.clone(), if p.turns() { d.facing() } else { Facing::Down }, vec2(d.x as f32, d.y as f32)));
            }
        }
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if db.prop(&e.def).is_some_and(|p| p.window > 0.0) {
                out.push((e.def.clone(), e.facing, vec2(e.x, e.y)));
            }
        }
        out
    }

    /// The map's windows with their openings (their models' sills and tops, once loaded), and its
    /// round rooms'.
    pub(super) fn windows(&self) -> Vec<interior::Window> {
        let db = &self.project.db;
        self.loaded
            .window_spots
            .iter()
            .filter_map(|(id, facing, feet)| {
                let p = db.prop(id)?;
                let span = self.assets.models.span(&p.model_at(0));
                interior::window_of(p, *facing, *feet, span, &self.loaded.rooms)
            })
            .chain(self.loaded.ring_windows.iter().cloned())
            .collect()
    }

    /// How hard it rains on the map (0..1; a building's map takes it as the weather outside its
    /// windows: no rain falls inside).
    pub(super) fn rain(&self) -> f32 {
        let w = self.weather();
        if w.active() && w.kind == crate::map::WeatherKind::Rain {
            w.intensity
        } else {
            0.0
        }
    }

    /// The light inside now (`render::interior`): the windows' patches and the rooms' fills by the
    /// hour and the rain, and the fill of the room of the one whose eyes the screen shows.
    pub(super) fn indoor_light(&self) -> IndoorLight {
        let windows = self.windows();
        let (hour, rain) = (self.world.clock.hour, self.rain());
        let rooms = &self.loaded.rooms;
        IndoorLight {
            fills: interior::fills(&windows, rooms, hour, rain),
            patches: interior::patches(&windows, rooms, hour, rain),
            fill: interior::fill_of(&windows, rooms.at(self.eyes_pos()), hour, rain),
        }
    }

    /// The lights that stand still (scenery's, placed props'): the ground point under each, its
    /// height and reach (world pixels); a carried light doesn't cast (the hero's torch would
    /// darken everything with the hero's own shadow).
    pub(super) fn standing_lamps(&self) -> Vec<(Vec2, f32, f32)> {
        let ts = self.ts();
        let mut out: Vec<(Vec2, f32, f32)> = self.loaded.tile_lights.iter().chain(self.loaded.hours.lights.iter()).map(|l| (l.under, l.height, l.spec.radius * ts)).collect();
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(p) = self.project.db.prop(&e.def).filter(|p| p.window <= 0.0) else { continue };
            let Some(spec) = e.light.clone().or_else(|| p.state_light(e.state).cloned()) else { continue };
            let lift = self.assets.prop_lift(&self.project.db, p, e.state, ts);
            let l = crate::light::Light::of(e.body.pos, lift, &spec);
            out.push((l.under, l.height, spec.radius * ts));
        }
        out
    }

    /// Which of the blocks (`blocks`: their footprints, whether each is a wall piece, its height)
    /// are near walls drawn low inside a building: wall pieces with a room behind them
    /// (`crate::rooms::Rooms::near`), but for the inner walls that stand whole while the one whose
    /// eyes the screen shows is in another room ([`Game::stands_whole`]). None of them on other maps.
    pub(super) fn near_walls(&self, blocks: &[(Rect, bool, f32)]) -> Vec<bool> {
        if !self.indoors() || self.loaded.rooms.count == 0 {
            return vec![false; blocks.len()];
        }
        let rooms = &self.loaded.rooms;
        let here = self.seen_room();
        // (What may not be hidden: the floor of the room seen into, the feet of whoever and whatever
        // can be clicked.)
        let floor: Vec<Vec2> = here.map_or_else(Vec::new, |room| {
            let ts = self.ts();
            rooms.runs(room).into_iter().flat_map(|(y, x0, n)| (x0..x0 + n).map(move |x| vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts))).collect()
        });
        let seen: Vec<Vec2> = if here.is_some() { self.clickable_feet() } else { Vec::new() };
        let near: Vec<bool> = blocks.iter().map(|(r, wall, _)| *wall && rooms.near(*r)).collect();
        let mut whole: Vec<bool> = blocks.iter().zip(&near).map(|((r, _, height), near)| *near && here.is_some_and(|room| self.stands_whole(*r, *height, room, &floor, &seen))).collect();
        // A piece standing whole alone, its wall's other pieces low (they would hide the room's
        // floor or someone in it), is a lone tall stub among them: low as well. Beside a low piece
        // a wall stands whole only as a run at least two tiles and a half long.
        lone_stubs_low(blocks, &near, &mut whole, self.ts());
        near.iter().zip(&whole).map(|(near, whole)| *near && !whole).collect()
    }

    /// Whether the near wall on footprint `r` raised `height` stands whole while the screen shows
    /// room `here` (0.41, [`Game::seen_room`]): an inner wall that isn't one of the near walls of that room
    /// ([`crate::rooms::Rooms::whole_beside`]) and whose drawn box covers neither a tile of that
    /// room (`floor`: their middles) nor the feet of anything that can be clicked (`seen`). What
    /// covers the one watched is cut down as outside ([`Game::block_cuts`]).
    fn stands_whole(&self, r: Rect, height: f32, here: u16, floor: &[Vec2], seen: &[Vec2]) -> bool {
        self.loaded.rooms.whole_beside(r, here) && !floor.iter().chain(seen).any(|p| render::iso::covers(r, height, *p))
    }

    /// The room of the one whose eyes the screen shows (`turns/eyes.rs`: the one walked, in a fight the one of the party
    /// whose turn it is), the last one it stood in while in a doorway (a door's tile is in no room), None on the title
    /// screen and on a map where it hasn't been seen in a room yet.
    pub(super) fn seen_room(&self) -> Option<u16> {
        if self.on_title() {
            return None;
        }
        let mut held = self.view.held_room.borrow_mut();
        let key = (self.loaded.map.name.clone(), self.loaded.rooms.key);
        if held.0 != key {
            *held = (key, Default::default());
        }
        let who = self.eyes();
        if let Some(room) = self.loaded.rooms.at(self.eyes_pos()) {
            held.1.insert(who, room);
        }
        held.1.get(&who).copied()
    }

    /// Where the things that can be clicked stand (characters, items, props that do something;
    /// not blocks, not doors: they stand in the walls): what a wall standing whole may not hide.
    fn clickable_feet(&self) -> Vec<Vec2> {
        let db = &self.project.db;
        self.loaded
            .entities
            .iter()
            .enumerate()
            .filter(|(i, e)| e.active && !(e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(|p| p.block > 0.0 || crate::rooms::is_wall(p))) && self.reacts(*i))
            .map(|(_, e)| e.body.pos)
            .collect()
    }

    /// Whether door `p` with footprint `r` is a way out: a portal left by its door
    /// ([`crate::map::ZoneKind::Portal`] `by_door`) touches it.
    pub(super) fn exit_door_at(&self, p: &crate::defs::PropDef, r: Rect) -> bool {
        crate::rooms::way_out(&self.loaded.map, p, r)
    }

    /// `status()`: `room=` the room the hero stands in (its number, `of` how many the map has, its
    /// size in tiles: `2/3:48`), `-` outside every room (or on a map that isn't *Indoors*).
    pub(super) fn room_status(&self) -> String {
        let rooms = &self.loaded.rooms;
        match rooms.at(self.player().pos) {
            Some(r) => format!("{r}/{}:{}", rooms.count, rooms.size(r)),
            None => "-".into(),
        }
    }

    /// `status()`: `indoor=` inside a building, what lights it now: `windows:N,patches:N,sun:N,
    /// casters:N` (the windows, the patches of daylight, the sun's own patches among them, the
    /// lights that cast shadows in the last frame); `-` elsewhere.
    pub(super) fn indoor_status(&self) -> String {
        if !self.indoors() {
            return "-".into();
        }
        let light = self.indoor_light();
        format!("windows:{},patches:{},sun:{},casters:{}", self.windows().len(), light.patches.len(), light.patches.iter().filter(|p| p.direct).count(), render::scene3d::last_stats().casters)
    }
}

/// The near walls standing whole (`standing`, of `blocks`) that are stubs among low ones: a run
/// of touching standing pieces shorter than two tiles and a half whose run touches a near piece
/// (`near`) that is low goes low with it. A short wall with nothing low beside it (between a door
/// and a corner) stands.
fn lone_stubs_low(blocks: &[(Rect, bool, f32)], near: &[bool], standing: &mut [bool], ts: f32) {
    let whole: Vec<usize> = (0..blocks.len()).filter(|&i| standing[i]).collect();
    let low: Vec<usize> = (0..blocks.len()).filter(|&i| near[i] && !standing[i]).collect();
    let touch = |a: Rect, b: Rect| Rect::new(a.x - 2.0, a.y - 2.0, a.w + 4.0, a.h + 4.0).overlaps(&b);
    let mut seen = vec![false; whole.len()];
    for start in 0..whole.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut run, mut todo) = (vec![start], vec![start]);
        while let Some(k) = todo.pop() {
            for m in 0..whole.len() {
                if !seen[m] && touch(blocks[whole[k]].0, blocks[whole[m]].0) {
                    seen[m] = true;
                    run.push(m);
                    todo.push(m);
                }
            }
        }
        let bounds = run.iter().map(|&k| blocks[whole[k]].0).reduce(|a, b| a.combine_with(b)).unwrap_or_default();
        let among_low = run.iter().any(|&k| low.iter().any(|&l| touch(blocks[whole[k]].0, blocks[l].0)));
        if among_low && bounds.w.max(bounds.h) < ts * 2.5 {
            for k in run {
                standing[whole[k]] = false;
            }
        }
    }
}

#[cfg(test)]
mod stub_tests {
    use super::*;

    /// A wall standing whole stays so as a run of pieces two tiles and a half long or more; a short
    /// run beside a low piece of its wall (a piece alone, a corner pillar) goes low; a short run with
    /// nothing low beside it stands, and a pillar at the end of a standing run stands with it.
    #[test]
    fn lone_stubs_go_low_with_their_wall() {
        let ts = 32.0;
        let piece = |x: f32, y: f32| (Rect::new(x, y, 32.0, 8.0), true, 48.0);
        let pillar = |x: f32, y: f32| (Rect::new(x, y, 8.0, 8.0), true, 48.0);
        // A run of three with a pillar at its east end; a piece beside a low one; a pillar beside a
        // low piece; a short piece alone with nothing low beside it; the two low pieces.
        let blocks = [piece(0.0, 0.0), piece(32.0, 0.0), piece(64.0, 0.0), pillar(96.0, 0.0), piece(300.0, 0.0), pillar(500.0, 300.0), piece(700.0, 0.0), piece(332.0, 0.0), piece(508.0, 300.0)];
        let near = vec![true; blocks.len()];
        let mut standing = vec![true, true, true, true, true, true, true, false, false];
        lone_stubs_low(&blocks, &near, &mut standing, ts);
        assert_eq!(standing, vec![true, true, true, true, false, false, true, false, false]);
        // Two pieces left of a wall the rest of which went low: a stub too.
        let mut standing = vec![true, true, false, false, false, false, false, false, false];
        lone_stubs_low(&blocks, &near, &mut standing, ts);
        assert_eq!(standing, vec![false; 9]);
        // A low piece that isn't a near wall makes no stub.
        let mut standing = vec![false, false, false, false, true, false, false, false, false];
        let far = vec![true, true, true, true, true, true, true, false, false];
        lone_stubs_low(&blocks, &far, &mut standing, ts);
        assert!(standing[4]);

    }
}
