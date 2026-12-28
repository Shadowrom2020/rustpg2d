//! Light sources of the running game and the HUD clock.

use gfx::prelude::*;

use super::{Game, RtEntity};
use crate::defs::{EquipSlot, LightSpec};
use crate::entity::EntityKind;
use crate::map::LightMode;
use crate::light::Light;
use crate::render::lighting::{self, LitPane};
use super::text::{draw_text, measure_text};

/// A building on the current map: scenery (its number in the map's decorations) or a placed prop
/// (its uid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WindowsOf {
    Decor(usize),
    Entity(u32),
}

impl Game {
    /// Light of a placed entity: its own, else its definition's (props: of the current state).
    fn entity_light(&self, e: &RtEntity) -> Option<LightSpec> {
        if let Some(l) = &e.light {
            return Some(l.clone());
        }
        let db = &self.project.db;
        match e.kind {
            EntityKind::Prop => db.prop(&e.def).and_then(|d| d.state_light(e.state)).cloned(),
            // (A party member's torch or lantern lights as the hero's does, 0.44.)
            EntityKind::Character => {
                let own = db.character(&e.def).and_then(|d| d.light.clone());
                let gear = e.companion.as_ref().and_then(|_| EquipSlot::ALL.iter().filter_map(|s| self.gear_of(e).item(*s)).filter_map(|id| db.item(id)?.light.clone()).max_by(|a, b| a.radius.total_cmp(&b.radius)));
                own.into_iter().chain(gear).max_by(|a, b| a.radius.total_cmp(&b.radius))
            }
            EntityKind::Item => db.item(&e.def).and_then(|d| d.light.clone()),
        }
    }

    /// Light carried by the player: every equipped item that gives light.
    pub(super) fn player_light(&self) -> Option<LightSpec> {
        EquipSlot::ALL
            .iter()
            .filter_map(|s| self.world.hero.equipment.item(*s))
            .filter_map(|id| self.project.db.item(id)?.light.clone())
            .chain(self.spell_light())
            .max_by(|a, b| a.radius.total_cmp(&b.radius))
    }

    /// All light sources on the current map this frame.
    pub(super) fn lights(&self) -> Vec<Light> {
        let ts = self.ts();
        let mut out = self.loaded.tile_lights.clone();
        out.extend(self.loaded.hours.lights.iter().cloned());
        if !self.on_title() {
            if let Some(l) = self.player_light() {
                out.push(Light::of(self.player().pos, ts * 0.6, &l));
            }
            // (A party member's Light spell goes with it.)
            if let Some((at, l)) = self.member_light() {
                out.push(Light::of(at, ts * 0.6, &l));
            }
        }
        let indoors = self.indoors();
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            // (Inside, a window's own light is not used: daylight comes through it.)
            if indoors && e.kind == EntityKind::Prop && self.project.db.prop(&e.def).is_some_and(|p| p.window > 0.0) {
                continue;
            }
            let Some(l) = self.entity_light(e) else { continue };
            // Roughly the middle of the prop (the flame of a tall lamp is near its top).
            let lift = match e.kind {
                EntityKind::Prop => self.project.db.prop(&e.def).map_or(ts * 0.5, |d| self.assets.prop_lift(&self.project.db, d, e.state, ts)),
                EntityKind::Character => ts * 0.6,
                EntityKind::Item => ts * 0.35,
            };
            // (What hangs on a house's wall lights from where it is drawn.)
            out.push(Light::of(self.drawn_feet(e), lift, &l));
        }
        out.extend(self.fx_lights());
        out.extend(self.animation_lights());
        let strength = self.window_strength();
        if strength > 0.0 {
            self.each_window_light(|l| out.push(Light { spec: LightSpec { intensity: l.spec.intensity * strength, ..l.spec.clone() }, ..l.clone() }));
        }
        out
    }

    /// How brightly the windows of lived-in buildings glow now ([`lighting::window_light`]).
    pub(super) fn window_strength(&self) -> f32 {
        lighting::window_light(self.loaded.map.lighting, self.world.clock.hour)
    }

    /// How brightly building `b`'s windows glow now: as every building's
    /// ([`Game::window_strength`]), none when its inside was left with every light out.
    pub(super) fn windows_strength(&self, b: WindowsOf) -> f32 {
        if self.loaded.dark_windows.contains(&b) {
            0.0
        } else {
            self.window_strength()
        }
    }

    /// The buildings of `map` (its scenery and the placed props `entities`) whose windows stay dark
    /// at night: their doors (the portals and transitions at their walls,
    /// [`crate::building::door_owner`]) lead inside where every light was left out on every floor
    /// the hero has seen ([`Game::floors_of`], [`crate::building::windows_dark`] over
    /// [`Game::inside_lit`]).
    pub(super) fn dark_windows_of(&self, map: &crate::map::Map, entities: &[RtEntity]) -> Vec<WindowsOf> {
        if self.world.maps.lit_inside.is_empty() {
            return Vec::new();
        }
        let db = &self.project.db;
        let mut owners = Vec::new();
        let mut footprints = Vec::new();
        for (i, d) in map.decor.iter().enumerate() {
            let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) else { continue };
            let Some(shape) = p.building.as_ref() else { continue };
            owners.push(WindowsOf::Decor(i));
            footprints.push(crate::building::Placed { shape, hitbox: p.hitbox, feet: vec2(d.x as f32, d.y as f32), facing: d.facing() }.footprint(d.flip));
        }
        for e in entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            let Some(p) = db.prop(&e.def) else { continue };
            let Some(shape) = p.building.as_ref() else { continue };
            owners.push(WindowsOf::Entity(e.uid));
            footprints.push(crate::building::Placed { shape, hitbox: p.hitbox, feet: e.body.pos, facing: e.body.facing }.footprint(false));
        }
        let ts = self.ts();
        let mut inside: Vec<Vec<Option<bool>>> = vec![Vec::new(); owners.len()];
        for z in &map.zones {
            let target = match &z.kind {
                crate::map::ZoneKind::Portal { target_map, .. } | crate::map::ZoneKind::Transition { target_map, .. } => target_map,
                _ => continue,
            };
            if let Some(b) = crate::building::door_owner(&footprints, z.pixel_rect(ts), ts) {
                inside[b].push(self.inside_lit(target));
                inside[b].extend(self.floors_of(target).iter().map(|m| self.inside_lit(m)));
            }
        }
        owners.into_iter().zip(inside).filter(|(_, seen)| crate::building::windows_dark(seen.iter().copied())).map(|(b, _)| b).collect()
    }

    /// The other floors of the building whose inside is map `door` (its upper floors, its cellar):
    /// the insides the hero has seen (`WorldState.maps.lit_inside`) that the ways out of `door` lead
    /// to, and theirs in turn (`WorldState.maps.inside_ways`); not `door` itself, nor a map outside.
    pub(super) fn floors_of(&self, door: &str) -> Vec<String> {
        let w = &self.world;
        if !w.maps.lit_inside.contains_key(door) {
            return Vec::new();
        }
        let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::from([door]);
        let mut todo = vec![door];
        while let Some(m) = todo.pop() {
            for next in w.maps.inside_ways.get(m).into_iter().flatten() {
                if w.maps.lit_inside.contains_key(next) && seen.insert(next.as_str()) {
                    todo.push(next.as_str());
                }
            }
        }
        seen.remove(door);
        seen.into_iter().map(String::from).collect()
    }

    /// Whether a light burns now in inside `map` as the hero last left it: one that doesn't follow
    /// the clock (`WorldState.maps.lit_inside`), or one that does at this hour (`WorldState.maps.lit_hours`);
    /// None where the hero hasn't been.
    pub(super) fn inside_lit(&self, map: &str) -> Option<bool> {
        let hour = self.world.clock.hour;
        self.world.maps.lit_inside.get(map).map(|&lit| lit || self.world.maps.lit_hours.get(map).is_some_and(|h| h.iter().any(|r| crate::defs::in_hours(hour, *r))))
    }

    /// The lights burning inside now (props with a light in their state: a lamp, a candle, a
    /// hearth; scenery or placed; not a window): whether one burns that doesn't follow the clock,
    /// and the hours ([from, to)) when one that does burns, worked out from their states' hours.
    fn lights_inside_now(&self) -> (bool, Vec<[f32; 2]>) {
        let db = &self.project.db;
        let m = &self.loaded.map;
        let lamp = |p: &crate::defs::PropDef| p.window <= 0.0;
        // (Scenery follows the clock where it was placed in its first state, `Hours`; a placed prop in
        // its first state or one the clock set, `Game::follow_the_hour`.)
        let follows: Vec<usize> = self.loaded.hours.follows_clock().collect();
        let mut lit = false;
        let mut clocked: Vec<&crate::defs::PropDef> = Vec::new();
        for (i, d) in m.decor.iter().enumerate() {
            let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| lamp(p)) else { continue };
            if follows.contains(&i) {
                clocked.push(p);
            } else {
                lit |= p.state_light(d.state_index()).is_some();
            }
        }
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(p) = db.prop(&e.def).filter(|p| lamp(p)) else { continue };
            if p.has_hours() && e.light.is_none() && (e.state == 0 || e.by_hour) {
                clocked.push(p);
            } else {
                lit |= self.entity_light(e).is_some();
            }
        }
        // (Lamps the clock keeps burning all day are as good as any other.)
        match lit_hours(&clocked) {
            None => (true, Vec::new()),
            Some(hours) => (lit, hours),
        }
    }

    /// Inside a building (a map lit *Indoors*): keeps whether a light burns in it now
    /// (`WorldState.maps.lit_inside`, `lit_hours`), for its windows seen from outside.
    pub(super) fn note_lit_inside(&mut self) {
        if !self.indoors() || self.loaded.map.name.is_empty() {
            return;
        }
        let (lit, hours) = self.lights_inside_now();
        let name = &self.loaded.map.name;
        if self.world.maps.lit_inside.get(name) != Some(&lit) {
            self.world.maps.lit_inside.insert(name.clone(), lit);
        }
        if hours.is_empty() {
            if self.world.maps.lit_hours.contains_key(name) {
                self.world.maps.lit_hours.remove(name);
            }
        } else if self.world.maps.lit_hours.get(name) != Some(&hours) {
            self.world.maps.lit_hours.insert(name.clone(), hours);
        }
    }

    /// Entering an inside (a map lit *Indoors*): keeps where its ways out lead
    /// (`WorldState.maps.inside_ways`), so its building's other floors are known from outside.
    pub(super) fn note_inside_ways(&mut self) {
        let m = &self.loaded.map;
        if !self.indoors() || m.name.is_empty() {
            return;
        }
        let ways: std::collections::BTreeSet<String> = m
            .zones
            .iter()
            .filter_map(|z| match &z.kind {
                crate::map::ZoneKind::Portal { target_map, .. } | crate::map::ZoneKind::Transition { target_map, .. } => Some(target_map.clone()),
                _ => None,
            })
            .filter(|t| !t.is_empty() && *t != m.name)
            .collect();
        if ways.is_empty() {
            self.world.maps.inside_ways.remove(&m.name);
        } else {
            self.world.maps.inside_ways.insert(m.name.clone(), ways);
        }
    }

    /// Outside, once an in-game minute: the windows of houses whose lamps inside follow the clock
    /// go dark or light up as those lamps do (`WorldState.maps.lit_hours`), without the hero going in.
    pub(super) fn windows_follow_the_hour(&mut self) {
        if self.indoors() || self.world.maps.lit_hours.is_empty() {
            return;
        }
        let dark = self.dark_windows_of(&self.loaded.map, &self.loaded.entities);
        if dark != self.loaded.dark_windows {
            self.loaded.window_glows = crate::building::map_glows(&self.loaded.map, &self.project.db, |_| true, |i| dark.contains(&WindowsOf::Decor(i)));
            self.loaded.dark_windows = dark;
        }
    }

    /// `status()`: `lit_windows=` the buildings whose windows glow now of those with lit windows
    /// on the map (`3/5`), then `,out:` the insides the hero left with every light out (those that
    /// follow the clock out at this hour), on any map (`WorldState.maps.lit_inside`; `3/5,out:house|mill`).
    pub(super) fn lit_windows_status(&self) -> String {
        let db = &self.project.db;
        let m = &self.loaded.map;
        let lit = |p: &crate::defs::PropDef| p.building.as_ref().is_some_and(|s| s.walls && s.lit_windows && !s.is_room() && s.openings.iter().any(|o| o.sill > 0.0));
        let mut all: Vec<WindowsOf> = m.decor.iter().enumerate().filter(|(_, d)| m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(lit)).map(|(i, _)| WindowsOf::Decor(i)).collect();
        all.extend(self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(lit)).map(|e| WindowsOf::Entity(e.uid)));
        let glowing = all.iter().filter(|b| self.windows_strength(**b) > 0.0).count();
        let out: Vec<&str> = self.world.maps.lit_inside.keys().filter(|name| self.inside_lit(name) == Some(false)).map(|name| name.as_str()).collect();
        let mut s = format!("{glowing}/{}", all.len());
        if !out.is_empty() {
            s.push_str(&format!(",out:{}", out.join("|")));
        }
        s
    }

    /// The light of every lit window on the map at full strength ([`crate::building::glows`]): the scenery's found when the map was entered
    /// ([`crate::building::map_glows`]), placed buildings' now.
    fn each_window_light(&self, mut f: impl FnMut(&Light)) {
        self.loaded.window_glows.iter().filter_map(|g| g.0.as_ref()).for_each(&mut f);
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(p) = self.project.db.prop(&e.def).filter(|p| p.building.is_some()) else { continue };
            if self.loaded.dark_windows.contains(&WindowsOf::Entity(e.uid)) {
                continue;
            }
            crate::building::glows(p, e.body.facing, e.body.pos, false).filter_map(|g| g.0).for_each(|l| f(&l));
        }
    }

    /// The panes of the lit windows on walls the view shows, for the light pass to light where
    /// they show (none by day).
    pub(super) fn window_panes(&self) -> Vec<LitPane> {
        let mut out = Vec::new();
        if self.window_strength() > 0.0 {
            let m = &self.loaded.map;
            let dark = &self.loaded.dark_windows;
            for d in m.decor.iter().enumerate().filter(|(i, _)| !dark.contains(&WindowsOf::Decor(*i))).map(|(_, d)| d) {
                if let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)).filter(|p| p.building.is_some()) {
                    out.extend(self.assets.lit_panes(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip));
                }
            }
            for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop && !dark.contains(&WindowsOf::Entity(e.uid))) {
                if let Some(p) = self.project.db.prop(&e.def).filter(|p| p.building.is_some()) {
                    out.extend(self.assets.lit_panes(p, e.body.facing, e.body.pos, false));
                }
            }
        }
        out
    }

    /// Sets the time of day (automated play-throughs, debugging).
    pub fn set_hour(&mut self, hour: f32) {
        let _in = self.put_in_place();
        self.world.clock.hour = hour.rem_euclid(24.0);
    }

    /// "Hh:mm" of the in-game clock.
    pub fn clock_text(&self) -> String {
        let _in = self.put_in_place();
        crate::entity::hour_text(self.world.clock.hour)
    }

    /// `clock=`: the world's clock to the second, `DAY:HH:MM:SS` (days passed), and in a fight
    /// `+Ns`: the seconds the rounds' ends gave the world outside it that it hasn't played yet.
    pub(super) fn clock_status(&self) -> String {
        let secs = (self.world.clock.hour as f64 * 3600.0).round() as u64;
        let owed = if self.fight.is_some() { format!("+{:.1}s", self.turns.clock.owed) } else { String::new() };
        format!("{}:{:02}:{:02}:{:02}{owed}", self.world.clock.day, secs / 3600, secs / 60 % 60, secs % 60)
    }

    /// Small clock (top right) on maps with day and night.
    pub(super) fn draw_clock(&self) {
        let _font = super::text::role(super::text::Role::Hud);
        if !matches!(self.loaded.map.lighting.mode, LightMode::Outdoor | LightMode::Indoors) {
            return;
        }
        let night = crate::light::is_night(self.world.clock.hour);
        let text = format!("{} {}", if night { "Night" } else { "Day" }, self.clock_text());
        let size = 20.0;
        let w = measure_text(&text, None, size as u16, 1.0).width;
        let (x, y) = (screen_width() - w - 18.0, 30.0);
        self.hud_part(Rect::new(x - 8.0, y - 20.0, w + 16.0, 28.0));
        if super::ui::contrast() {
            draw_rectangle(x - 8.0, y - 20.0, w + 16.0, 28.0, BLACK);
            draw_rectangle_lines(x - 8.0, y - 20.0, w + 16.0, 28.0, 2.0, Color::new(1.0, 0.85, 0.2, 1.0));
        } else {
            draw_rectangle(x - 8.0, y - 20.0, w + 16.0, 28.0, Color::new(0.04, 0.04, 0.08, 0.6));
        }
        draw_text(&text, x, y, size, if night { Color::new(0.7, 0.8, 1.0, 1.0) } else { Color::new(1.0, 0.92, 0.6, 1.0) });
    }
}

/// The hours ([from, to), merged, from the earliest) when one of `lamps` burns as the clock moves
/// them: each lamp's state at an hour is [`crate::defs::PropDef::state_at_hour`], lit when that state
/// has a light. Worked out between the hours their states change at, so it holds to the minute.
/// None: one burns all day.
fn lit_hours(lamps: &[&crate::defs::PropDef]) -> Option<Vec<[f32; 2]>> {
    let mut marks: Vec<f32> = lamps.iter().flat_map(|p| p.states.iter().filter_map(|s| s.hours)).flat_map(|[a, b]| [a.rem_euclid(24.0), b.rem_euclid(24.0)]).collect();
    marks.sort_by(f32::total_cmp);
    marks.dedup();
    if marks.is_empty() {
        return Some(Vec::new());
    }
    let burns = |h: f32| lamps.iter().any(|p| p.state_light(p.state_at_hour(h)).is_some());
    // The stretches between two marks (the last one round midnight to the first), lit or not.
    let n = marks.len();
    let stretches: Vec<([f32; 2], bool)> = (0..n)
        .map(|i| {
            let (a, b) = (marks[i], if i + 1 < n { marks[i + 1] } else { marks[0] + 24.0 });
            ([a, b.rem_euclid(24.0)], burns(((a + b) / 2.0).rem_euclid(24.0)))
        })
        .collect();
    if stretches.iter().all(|s| s.1) {
        return None;
    }
    // Merged, starting after a dark stretch so none is cut at the list's end.
    let first = stretches.iter().position(|s| !s.1).unwrap_or(0);
    let mut out: Vec<[f32; 2]> = Vec::new();
    let mut open = false;
    for k in 1..=n {
        let (r, lit) = stretches[(first + k) % n];
        match (lit, open) {
            (true, true) => out.last_mut().unwrap()[1] = r[1],
            (true, false) => {
                out.push(r);
                open = true;
            }
            (false, _) => open = false,
        }
    }
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{PropDef, PropState};

    fn lamp(id: &str, base_light: bool, states: &[(&str, bool, Option<[f32; 2]>)]) -> PropDef {
        let light = |on: bool| on.then(|| LightSpec { radius: 64.0, ..Default::default() });
        PropDef {
            light: light(base_light),
            states: states.iter().map(|(name, on, hours)| PropState { name: (*name).into(), texture: crate::defs::TextureRef::new("s", 1), solid: false, light: light(*on), model: String::new(), hours: *hours }).collect(),
            ..PropDef::fresh(id)
        }
    }

    /// The hours a clock's lamps burn: one lit in the evening, one out at night (lit in its first
    /// state), the two together, none.
    #[test]
    fn the_hours_lamps_burn_by_the_clock() {
        let evening = lamp("evening", false, &[("lit", true, Some([18.0, 23.0]))]);
        assert_eq!(lit_hours(&[&evening]), Some(vec![[18.0, 23.0]]));
        let night_out = lamp("day", true, &[("out", false, Some([22.0, 6.0]))]);
        assert_eq!(lit_hours(&[&night_out]), Some(vec![[6.0, 22.0]]));
        // Together: lit from 6 to 23 (the evening lamp burns past the other's going out).
        assert_eq!(lit_hours(&[&night_out, &evening]), Some(vec![[6.0, 23.0]]));
        // Lit over midnight.
        let late = lamp("late", false, &[("lit", true, Some([21.0, 2.0]))]);
        let hours = lit_hours(&[&late]).unwrap();
        assert_eq!(hours, vec![[21.0, 2.0]]);
        assert!(crate::defs::in_hours(23.5, hours[0]) && crate::defs::in_hours(1.0, hours[0]) && !crate::defs::in_hours(3.0, hours[0]));
        // Lit all day, and no clock at all.
        let always = lamp("always", true, &[("still", true, Some([1.0, 2.0]))]);
        assert_eq!(lit_hours(&[&always]), None);
        assert_eq!(lit_hours(&[]), Some(Vec::new()));
    }
}
