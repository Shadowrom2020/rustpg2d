//! Prop states by the hour ([`crate::defs::PropState::hours`]): placed props and scenery whose
//! definition has such states show the one the clock is in (a window's glass by day, at dusk, at
//! night), unless an event, a script or the map's Inspector chose another state. Looked at once
//! an in-game minute; the lights of such scenery are taken again only when a shown state changed.
//! Nothing of it is saved: the clock decides again after loading.

use gfx::prelude::*;

use super::Game;
use crate::decor::Decor;
use crate::defs::Database;
use crate::entity::EntityKind;
use crate::map::Map;
use crate::render::lighting::Light;

/// The bits of [`Decor::state`] that hold the state (the others its turn).
const STATE_BITS: u8 = (1 << Decor::TURN_SHIFT) - 1;

/// The current map's scenery that follows the clock.
#[derive(Default)]
pub(super) struct Hours {
    /// The in-game minute last looked at (`None`: not yet on this map).
    seen: Option<i64>,
    /// Scenery of props with states by the hour, in the map's order: its place in the map's list
    /// and its state byte as placed (its turn and the state chosen in the editor).
    decor: Vec<(usize, u8)>,
    /// Their lights, in the states they show now.
    pub lights: Vec<Light>,
}

impl Hours {
    /// The scenery of `map` that follows the clock.
    pub fn of(map: &Map, db: &Database) -> Self {
        let decor = map
            .decor
            .iter()
            .enumerate()
            .filter(|(_, d)| map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| p.has_hours()))
            .map(|(i, d)| (i, d.state))
            .collect();
        Hours { seen: None, decor, lights: Vec::new() }
    }

    /// The scenery (its place in the map's list) the clock moves: placed in its first state (one
    /// the editor chose stays).
    pub fn follows_clock(&self) -> impl Iterator<Item = usize> + '_ {
        self.decor.iter().filter(|(_, own)| own & STATE_BITS == 0).map(|&(i, _)| i)
    }

    /// Puts the scenery back in the states it was placed in (the map is kept for a later visit,
    /// when the clock decides again).
    pub fn restore(&self, map: &mut Map) {
        for &(i, own) in &self.decor {
            if let Some(d) = map.decor.get_mut(i) {
                d.state = own;
            }
        }
    }
}

impl Game {
    /// Shows the states the clock is in (once an in-game minute; at once on a new map).
    pub(super) fn follow_the_hour(&mut self) {
        let minute = (self.world.total_hours() * 60.0).floor() as i64;
        if self.loaded.hours.seen == Some(minute) {
            return;
        }
        let first = self.loaded.hours.seen.is_none();
        self.loaded.hours.seen = Some(minute);
        // Outside: the windows of houses whose lamps follow the clock follow them.
        if !first {
            self.windows_follow_the_hour();
        }
        let hour = self.world.hour;
        let db = &self.project.db;
        // Scenery: the state byte keeps its turn; what the editor chose wins over the clock.
        let mut changed = first;
        for &(i, own) in &self.loaded.hours.decor {
            let map = &mut self.loaded.map;
            let Some(p) = map.decor.get(i).and_then(|d| map.decor_defs.get(d.def as usize)).and_then(|id| db.prop(id)) else { continue };
            let shown = p.shown_state((own & STATE_BITS) as usize, Some(hour)).min(STATE_BITS as usize) as u8;
            let byte = (own & !STATE_BITS) | shown;
            if map.decor[i].state != byte {
                map.decor[i].state = byte;
                changed = true;
            }
        }
        if changed {
            let ts = self.ts();
            let map = &self.loaded.map;
            // (Inside, a window's own light is not used: daylight comes through it.)
            let indoors = map.lighting.mode == crate::map::LightMode::Indoors;
            self.loaded.hours.lights = self
                .loaded
                .hours
                .decor
                .iter()
                .filter_map(|&(i, _)| {
                    let d = map.decor.get(i)?;
                    let p = db.prop(map.decor_defs.get(d.def as usize)?).filter(|p| !(indoors && p.window > 0.0))?;
                    let l = p.state_light(d.state_index())?;
                    let lift = self.assets.sprite_size(p.state_look(d.state_index()).0, ts).y * 0.65;
                    Some(Light::of(vec2(d.x as f32, d.y as f32), lift, l))
                })
                .collect();
        }
        // Placed props: a state an event or a script set (other than the first) wins; the
        // first state, or one the clock set, follows the clock.
        for e in self.loaded.entities.iter_mut().filter(|e| e.kind == EntityKind::Prop) {
            if e.state != 0 && !e.by_hour {
                continue;
            }
            let Some(p) = db.prop(&e.def).filter(|p| p.has_hours()) else { continue };
            let s = p.state_at_hour(hour);
            if s != e.state {
                e.state = s;
                e.solid = p.state_look(s).1;
            }
            e.by_hour = s != 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decor::DecorLayer;
    use crate::defs::{PropDef, PropState, SpriteRef};

    #[test]
    fn scenery_that_follows_the_clock_is_found_and_put_back() {
        let night = PropState { name: "night".into(), sprite: SpriteRef::new("s", 1), solid: false, light: None, model: String::new(), hours: Some([21.0, 6.0]) };
        let mut db = Database::default();
        db.props.push(PropDef { states: vec![night], ..PropDef::fresh("window") });
        db.props.push(PropDef::fresh("barrel"));
        db.reindex();
        let mut map = Map::new("m", 4, 4);
        let (w, b) = (map.decor_slot("window"), map.decor_slot("barrel"));
        let mut turned = Decor { def: w, x: 16, y: 32, flip: false, state: 0, layer: DecorLayer::Sorted };
        turned.set_turn(3);
        map.decor.extend([Decor { def: b, ..turned }, turned]);
        let hours = Hours::of(&map, &db);
        assert_eq!(hours.decor, vec![(1, turned.state)]);
        // Shown at night (its turn kept), then put back as placed.
        map.decor[1].state = (map.decor[1].state & !STATE_BITS) | 1;
        assert_eq!((map.decor[1].state_index(), map.decor[1].turn()), (1, 3));
        hours.restore(&mut map);
        assert_eq!(map.decor[1], turned);
    }
}
