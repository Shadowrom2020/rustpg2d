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
    /// hour and the rain, and the fill of the hero's room.
    pub(super) fn indoor_light(&self) -> IndoorLight {
        let windows = self.windows();
        let (hour, rain) = (self.world.hour, self.rain());
        let rooms = &self.loaded.rooms;
        IndoorLight {
            fills: interior::fills(&windows, rooms, hour, rain),
            patches: interior::patches(&windows, rooms, hour, rain),
            fill: interior::fill_of(&windows, rooms.at(self.player.pos), hour, rain),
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
            let lift = self.assets.sprite_size(p.state_look(e.state).0, ts).y * 0.65;
            let l = render::lighting::Light::of(e.body.pos, lift, &spec);
            out.push((l.under, l.height, spec.radius * ts));
        }
        out
    }

    /// Which of the blocks (`blocks`: their footprints) are near walls drawn low inside a building:
    /// wall pieces with a room behind them (`crate::rooms::Rooms::near`). The same at every moment,
    /// whoever walks where. None of them on other maps.
    pub(super) fn near_walls(&self, blocks: &[(Rect, bool)]) -> Vec<bool> {
        if !self.indoors() || self.loaded.rooms.count == 0 {
            return vec![false; blocks.len()];
        }
        blocks.iter().map(|(r, wall)| *wall && self.loaded.rooms.near(*r)).collect()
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
        match rooms.at(self.player.pos) {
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
