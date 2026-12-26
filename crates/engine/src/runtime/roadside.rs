//! Encounters and events on the way (0.38): what happens during a journey on a world map's travel
//! screen (`travel.rs`). A route's encounter table (its own, else its terrain's: `worldmaps.rs`) is
//! rolled stretch by stretch with the dice (`srd::dice`: autoplay `seed`, `RUSTPG_SEED`); an
//! encounter that comes up stops the journey and puts the party on the terrain's battle map with the
//! monsters picked as an encounter zone's are, and the fight starts. Won, the party takes the road on
//! by the battle map's *World exit* zone (loot first); leaving by it while foes stand, or getting
//! away in the fight, is a flight: the journey turns back to where it started. A route's events (a
//! common event or a script function, at a point of the journey or by chance) run on the travel
//! screen while the journey waits; scripts may delay the journey, turn it back or end it at another
//! place (`journey_delay`, `journey_turn_back`, `journey_detour`). A journey made with a vehicle
//! rolls the vehicle's own table too, beside the route's or instead of it (`encounters_of`).

use super::screens::Rule;
use super::{Arrival, Game};
use crate::entity::{EntityKind, Facing};
use crate::events::runner::ActionCtx;
use crate::events::Action;
use crate::worldmaps::{roll_stretch, RoadFight, Roll, RouteEvent, When, WorldMapDef};

/// The monsters of an encounter on the way count as spawned by this zone (no map has one so high:
/// they are never saved one by one; the journey keeps who still stands).
pub(super) const ROAD_FOES: u32 = u32::MAX - 1;

/// Whether encounters on the way are rolled, always come up or never do (tests and autoplay
/// `encounters`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoadEncounters {
    #[default]
    Rolled,
    Always,
    Never,
}

impl RoadEncounters {
    pub fn id(self) -> &'static str {
        match self {
            RoadEncounters::Rolled => "rolled",
            RoadEncounters::Always => "always",
            RoadEncounters::Never => "never",
        }
    }
}

/// What the roadside keeps while the game runs (not saved: saves wait for events and fights).
#[derive(Default)]
pub(super) struct Roadside {
    pub mode: RoadEncounters,
    /// The route's event running (its id): the journey waits for it.
    pub event: Option<String>,
    /// The battle map was entered: the fight starts once the fade is over.
    pub start_fight: bool,
    /// The fight ended because the party got away from it.
    pub got_away: bool,
    /// The hero stepped onto the battle map's way out during the fight.
    pub stepped_out: bool,
}

/// A number in 0..1 from the dice.
fn random() -> f32 {
    crate::srd::dice::below(1_000_000) as f32 / 1_000_000.0
}

/// What is due on the way.
enum Due {
    /// An encounter of a table (its roll's name: "" the route's, `@vehicle` the vehicle's).
    Encounter(String),
    Event(RouteEvent),
}

impl Game {
    /// Encounters on the way from now on: rolled (the default), always or never.
    pub fn set_road_encounters(&mut self, mode: RoadEncounters) {
        self.roadside.mode = mode;
    }

    pub fn road_encounters(&self) -> RoadEncounters {
        self.roadside.mode
    }

    /// Loading a game: nothing of the roadside's waits any more (the mode stays).
    pub(super) fn reset_roadside(&mut self) {
        self.roadside = Roadside { mode: self.roadside.mode, ..Default::default() };
    }

    /// The route's event running on the travel screen: the journey waits.
    pub(super) fn road_event_running(&self) -> bool {
        self.roadside.event.is_some()
    }

    /// Whether the event on the way still runs: its actions, a dialog, a shop, a window it opened.
    pub(super) fn road_event_busy(&self) -> bool {
        self.events.runner.busy() || self.modal() || self.screen_says(Rule::RoadWaits)
    }

    /// The event on the way ended: the journey goes on.
    pub(super) fn road_event_done(&mut self) {
        self.roadside.event = None;
    }

    /// The hour of the journey under way the next thing on the way may happen at (a point event,
    /// a stretch to roll, something rolled): the journey's steps end there.
    pub(super) fn road_next_point(&self) -> Option<f32> {
        let j = self.world.travel.journey.as_ref().filter(|j| !j.back && j.fight.is_none())?;
        let route = self.project.db.world_map(&j.world)?.route(&j.route)?;
        let ahead = |h: f32| (h > j.done + 1e-4).then_some(h);
        let points = route.events.iter().filter(|e| !j.ran.contains(&e.id)).filter_map(|e| match e.when {
            When::Share { share } => ahead(share.clamp(0.0, 1.0) * j.hours),
            When::After { hours } => ahead(hours.max(0.0)),
            When::Chance { .. } => None,
        });
        let rolls = j.rolls.iter().flat_map(|r| [ahead(r.next), r.at.and_then(ahead)]).flatten();
        points.chain(rolls).min_by(|a, b| a.total_cmp(b))
    }

    /// Rolls what is due at this point of the journey and starts what came up (an encounter, an
    /// event). True when the journey stops for it.
    pub(super) fn road_points(&mut self) -> bool {
        let Some(mut j) = self.world.travel.journey.clone().filter(|j| !j.back && j.fight.is_none()) else { return false };
        let Some(route) = self.project.db.world_map(&j.world).and_then(|w| w.route(&j.route)).cloned() else { return false };
        let vehicle = self.journey_vehicle_def();
        let tables: Vec<(String, crate::worldmaps::Encounters)> = self.project.db.world_map(&j.world).map(|w| w.encounters_of(&route, vehicle).into_iter().map(|(k, t)| (k.to_string(), t.clone())).collect()).unwrap_or_default();
        let due = |h: f32| j.done + 1e-4 >= h;
        // Events at a point of the journey (once a journey).
        let mut found = route
            .events
            .iter()
            .find(|e| {
                !j.ran.contains(&e.id)
                    && match e.when {
                        When::Share { share } => due(share.clamp(0.0, 1.0) * j.hours),
                        When::After { hours } => due(hours.max(0.0)),
                        When::Chance { .. } => false,
                    }
            })
            .cloned()
            .map(Due::Event);
        // The chances, a stretch at a time: the encounters ("", the vehicle's) and the events by chance.
        for (what, _) in &tables {
            if !j.rolls.iter().any(|r| r.what == *what) {
                j.rolls.push(Roll { what: what.clone(), ..Default::default() });
            }
        }
        for e in route.events.iter().filter(|e| matches!(e.when, When::Chance { .. })) {
            if !j.ran.contains(&e.id) && !j.rolls.iter().any(|r| r.what == e.id) {
                j.rolls.push(Roll { what: e.id.clone(), ..Default::default() });
            }
        }
        let mode = self.roadside.mode;
        for r in &mut j.rolls {
            let (chance, every) = if WorldMapDef::is_encounter_roll(&r.what) {
                let Some((_, t)) = tables.iter().find(|(w, _)| *w == r.what) else { continue };
                let chance = match mode {
                    RoadEncounters::Rolled => t.chance,
                    RoadEncounters::Always => 100.0,
                    RoadEncounters::Never => 0.0,
                };
                (chance, t.every)
            } else {
                match route.events.iter().find(|e| e.id == r.what).map(|e| e.when) {
                    Some(When::Chance { chance, every }) => (chance, every),
                    _ => continue,
                }
            };
            while r.at.is_none() && j.done + 1e-4 >= r.next && r.next < j.hours - 1e-4 {
                r.at = roll_stretch(chance, every, r.next, j.hours, &mut random);
                r.next += every.max(0.1);
            }
        }
        if found.is_none() {
            if let Some(r) = j.rolls.iter_mut().find(|r| r.at.is_some_and(|at| j.done + 1e-4 >= at)) {
                r.at = None;
                found = if WorldMapDef::is_encounter_roll(&r.what) { Some(Due::Encounter(r.what.clone())) } else { route.events.iter().find(|e| e.id == r.what).cloned().map(Due::Event) };
            }
        }
        if let Some(Due::Event(e)) = &found {
            j.ran.push(e.id.clone());
            // (Rolled once a journey.)
            j.rolls.retain(|r| r.what != e.id);
        }
        self.world.travel.journey = Some(j);
        match found {
            Some(Due::Encounter(what)) => self.road_encounter(&what),
            Some(Due::Event(e)) => self.road_event(&route.id, &e),
            None => false,
        }
    }

    /// Runs event `e` of route `route` when its conditions hold (and, once only, it hasn't run in
    /// this game): its common event, then its script function. True when it runs.
    fn road_event(&mut self, route: &str, e: &RouteEvent) -> bool {
        let world = self.world.travel.journey.as_ref().map(|j| j.world.clone()).unwrap_or_default();
        let key = format!("world:{world}/{route}/{}", e.id);
        if e.once && self.world.story.fired.contains(&key) {
            return false;
        }
        let ctx = ActionCtx::default();
        if !crate::events::runner::conditions_met(self, &e.conditions, &ctx) {
            return false;
        }
        let mut actions = Vec::new();
        if !e.common.is_empty() {
            actions.push(Action::CallCommon { id: e.common.clone() });
        }
        if !e.function.is_empty() {
            actions.push(Action::RunScript { function: e.function.clone() });
        }
        if actions.is_empty() {
            return false;
        }
        if e.once {
            self.world.story.fired.insert(key);
        }
        self.events.runner.push(&actions, &ctx);
        self.roadside.event = Some(e.id.clone());
        true
    }

    /// An encounter of table `what` came up ("" the route's, `@vehicle` the vehicle's): the
    /// monsters are picked, the journey stops and the party goes to the terrain's battle map. False
    /// when there is nothing to fight (no battle map, no monsters).
    fn road_encounter(&mut self, what: &str) -> bool {
        let Some(j) = self.world.travel.journey.clone() else { return false };
        let Some(w) = self.project.db.world_map(&j.world) else { return false };
        let Some(route) = w.route(&j.route) else { return false };
        let Some(table) = w.encounter_table(route, self.journey_vehicle_def(), what).cloned() else { return false };
        let Some(terrain) = w.terrain(&route.terrain).filter(|t| !t.battle_map.is_empty()).cloned() else {
            crate::say!(Travel, "an encounter on route '{}' of world map '{}', but no battle map for its terrain '{}': none happens", route.id, w.id, route.terrain);
            return false;
        };
        let seed = (crate::srd::dice::below(u32::MAX) as u64) << 32 | crate::srd::dice::below(u32::MAX) as u64;
        let (group, budget) = self.encounter_group_seeded(&table.monsters, table.difficulty, seed);
        if group.is_empty() {
            crate::say!(Travel, "an encounter on route '{}', but none of its monsters exists: none happens", route.id);
            return false;
        }
        let fight = RoadFight { map: terrain.battle_map.clone(), spawn: terrain.spawn.clone(), foes: terrain.foes_zone().to_string(), group, difficulty: table.difficulty, budget, clear: false };
        if let Some(jj) = &mut self.world.travel.journey {
            jj.fight = Some(fight);
        }
        self.windows.travel = None;
        self.ui.toast(crate::lang::tr_ui("An encounter on the way!").into_owned());
        self.transition(&terrain.battle_map, Arrival::Spawn(terrain.spawn));
        true
    }

    /// The journey's encounter on this map (entered: by the journey, or a save loaded there).
    fn road_fight_here(&self) -> Option<&RoadFight> {
        self.world.travel.journey.as_ref()?.fight.as_ref().filter(|f| f.map == self.loaded.map.name && !self.loaded.map.name.is_empty())
    }

    /// A map was entered: on the encounter's battle map its monsters still standing take their
    /// places and the fight is to start. On any other map: once the way is clear the journey waits (a
    /// ship's hold, a cabin: the party comes back and leaves by the battle map's way out); with monsters
    /// still standing the stopped journey is over (the party left the battle map some other way).
    pub(super) fn road_map_entered(&mut self) {
        let Some(f) = self.world.travel.journey.as_ref().and_then(|j| j.fight.clone()) else { return };
        if f.map != self.loaded.map.name {
            if f.clear {
                return;
            }
            crate::say!(Travel, "the party left the battle map {} by another way: the journey ends", f.map);
            self.world.travel.journey = None;
            return;
        }
        self.place_road_foes(&f.group, &f.foes);
        self.roadside.start_fight = !f.clear && !f.group.is_empty();
    }

    /// The encounter's monsters on the tiles of the zone `zone` (in a ring around the party when the
    /// map has no such zone), facing the party.
    fn place_road_foes(&mut self, group: &[String], zone: &str) {
        let ts = self.ts();
        let hero = crate::grid::feet_tile(self.player().pos, ts);
        let mut tiles: Vec<(i32, i32)> = match self.loaded.map.zones.iter().find(|z| z.name == zone) {
            Some(z) => (z.y..z.y + z.h).flat_map(|y| (z.x..z.x + z.w).map(move |x| (x as i32, y as i32))).filter(|&(x, y)| z.has_tile(x, y)).collect(),
            None => {
                crate::say!(Travel, "battle map {} has no zone '{zone}' for the monsters: they stand around the party", self.loaded.map.name);
                (-5..=5).flat_map(|dy| (-5..=5).map(move |dx| (dx, dy))).filter(|&(dx, dy): &(i32, i32)| dx.abs().max(dy.abs()) >= 4).map(|(dx, dy)| (hero.0 + dx, hero.1 + dy)).collect()
            }
        };
        tiles.retain(|&(x, y)| self.loaded.map.in_bounds(x, y) && (x, y) != hero && !self.tile_blocks_npc(x, y) && !self.prop_blocks(x, y));
        // (Near enough to join the fight when it starts, where the zone has such tiles.)
        let reach = |&(x, y): &(i32, i32)| (((x - hero.0).pow(2) + (y - hero.1).pow(2)) as f32).sqrt() < super::turns::JOIN_TILES - 1.0;
        if tiles.iter().any(reach) {
            tiles.retain(reach);
        }
        // (Where each stands: by the dice.)
        for k in (1..tiles.len()).rev() {
            tiles.swap(k, crate::srd::dice::below(k as u32 + 1) as usize);
        }
        if tiles.len() < group.len() {
            crate::say!(Travel, "battle map {}: room for {} of the {} monsters", self.loaded.map.name, tiles.len(), group.len());
        }
        for (def, t) in group.iter().zip(tiles) {
            let pos = self.tile_spot(t);
            let facing = Facing::from_vec((hero.0 - t.0) as f32, (hero.1 - t.1) as f32).unwrap_or(Facing::Down);
            let uid = self.spawning.next_uid;
            self.spawning.next_uid += 1;
            let mut e = self.new_rt_entity(EntityKind::Character, def, uid, "", pos, facing, true);
            e.spawned_by = Some(ROAD_FOES);
            e.hostile = true;
            self.loaded.entities.push(e);
            self.occupy(self.loaded.entities.len() - 1);
        }
    }

    /// `who`, one of the encounter's monsters, got away from the fight: it isn't in the way any more.
    pub(super) fn road_foe_gone(&mut self, who: super::who::Who) {
        if let Some(i) = self.who_index(who).filter(|i| self.loaded.entities[*i].spawned_by == Some(ROAD_FOES)) {
            self.loaded.entities[i].active = false;
        }
    }

    /// The encounter's monsters still standing here.
    fn road_foes_left(&self) -> Vec<String> {
        self.loaded.entities.iter().filter(|e| e.spawned_by == Some(ROAD_FOES) && e.active && !e.lying.knocked_out && self.hp_of(e) > 0).map(|e| e.def.clone()).collect()
    }

    /// A fight on the way won, not yet marked clear ([`Self::update_roadside`] marks it and asks for
    /// the autosave the fight's end asked for too).
    pub(super) fn road_fight_unsettled(&self) -> bool {
        self.fight.is_none() && self.road_fight_here().is_some_and(|f| !f.clear) && self.road_foes_left().is_empty()
    }

    /// Before a save: the journey keeps the monsters still standing.
    pub(super) fn road_sync(&mut self) {
        if self.road_fight_here().is_none() {
            return;
        }
        let left = self.road_foes_left();
        if let Some(f) = self.world.travel.journey.as_mut().and_then(|j| j.fight.as_mut()) {
            f.group = left;
        }
    }

    /// Once a frame on the encounter's battle map: the fight starts after the fade; won, the way
    /// is clear (the battle map's way out takes the road on; without one the journey goes on at
    /// once); fled, the journey turns back.
    pub(super) fn update_roadside(&mut self) {
        if self.road_fight_here().is_none() {
            self.roadside.start_fight = false;
            return;
        }
        if !matches!(self.map_change.fade, super::Fade::None) {
            return;
        }
        if std::mem::take(&mut self.roadside.start_fight) && self.fight.is_none() {
            self.start_combat(false, false);
        }
        let fled = std::mem::take(&mut self.roadside.got_away) | std::mem::take(&mut self.roadside.stepped_out);
        let left = self.road_foes_left();
        if fled && !left.is_empty() {
            self.road_flee();
            return;
        }
        if self.fight.is_some() || !left.is_empty() || self.game_over.is_some() {
            return;
        }
        let Some(f) = self.world.travel.journey.as_mut().and_then(|j| j.fight.as_mut()) else { return };
        if f.clear {
            return;
        }
        f.clear = true;
        f.group.clear();
        self.saving.autosave_pending = true;
        if self.road_way_out().is_some() {
            self.ui.toast(crate::lang::tr_ui("The way is clear: leave the battlefield to travel on.").into_owned());
        } else {
            self.road_travel_on();
        }
    }

    /// The battle map's way out: its first *World exit* zone.
    fn road_way_out(&self) -> Option<u32> {
        self.loaded.map.zones.iter().find(|z| matches!(z.kind, crate::map::ZoneKind::WorldExit { .. })).map(|z| z.uid)
    }

    /// Whether tile `t` is on the battle map's way out while the journey's fight is here.
    pub(super) fn road_way_out_at(&self, t: (i32, i32)) -> bool {
        self.road_fight_here().is_some() && self.loaded.map.zones.iter().any(|z| matches!(z.kind, crate::map::ZoneKind::WorldExit { .. }) && z.has_tile(t.0, t.1))
    }

    /// The hero walked into a *World exit* zone: on the encounter's battle map it is the way on
    /// (foes beaten) or a flight (foes standing). False elsewhere (the zone opens its world map).
    pub(super) fn road_exit_entered(&mut self) -> bool {
        if self.road_fight_here().is_none() {
            return false;
        }
        if self.road_foes_left().is_empty() {
            self.road_travel_on();
        } else {
            self.road_flee();
        }
        true
    }

    /// The way is clear and the party leaves the battle map: the journey goes on from where it
    /// stopped (the travel screen opens again by itself).
    fn road_travel_on(&mut self) {
        if let Some(j) = &mut self.world.travel.journey {
            j.fight = None;
        }
    }

    /// The party flees: the fight ends and the journey turns back to the place it started from,
    /// the way back taking the hours the way there took.
    fn road_flee(&mut self) {
        if self.fight.is_some() {
            self.end_combat();
        }
        // (Left behind: they start no fight again before the party is gone.)
        for e in self.loaded.entities.iter_mut().filter(|e| e.spawned_by == Some(ROAD_FOES)) {
            e.active = false;
        }
        let Some(mut j) = self.world.travel.journey.clone() else { return };
        j.fight = None;
        if let Some(w) = self.project.db.world_map(&j.world) {
            j.turn_back(w);
        }
        self.world.travel.journey = Some(j);
        self.ui.toast(crate::lang::tr_ui("You flee back the way you came.").into_owned());
    }

    /// `road_encounters=`: rolled, always or never.
    pub(super) fn road_encounters_status(&self) -> &'static str {
        self.roadside.mode.id()
    }

    /// The journey's part of `journey=`: ` delay=…h back stop=event:ID|encounter fight=MAP:difficulty:budget[…] clear rolls=what@next/at`.
    pub(super) fn road_status(&self, j: &crate::worldmaps::Journey) -> String {
        let mut s = String::new();
        if j.delay > 0.0 {
            s.push_str(&format!(" delay={:.1}h", j.delay));
        }
        if j.back {
            s.push_str(" back");
        }
        if let Some(id) = &self.roadside.event {
            s.push_str(&format!(" stop=event:{id}"));
        }
        if let Some(f) = &j.fight {
            s.push_str(&format!(" stop=encounter fight={}:{}:{}[{}]", f.map, f.difficulty.id(), f.budget, f.group.join(" ")));
            if f.clear {
                s.push_str(" clear");
            }
        }
        if !j.rolls.is_empty() {
            let name = |what: &str| match what {
                "" => "encounter".to_string(),
                crate::vehicles::VEHICLE_ROLL => "vehicle_encounter".to_string(),
                other => other.to_string(),
            };
            let rolls: Vec<String> = j.rolls.iter().map(|r| format!("{}@{:.1}/{}", name(&r.what), r.next, r.at.map_or("-".into(), |a| format!("{a:.1}")))).collect();
            s.push_str(&format!(" rolls={}", rolls.join(",")));
        }
        if !j.ran.is_empty() {
            s.push_str(&format!(" ran={}", j.ran.join(",")));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use crate::srd::dice;
    use crate::worldmaps::roll_stretch;

    /// The encounters a journey of `hours` meets with `chance` percent per stretch of `every`
    /// hours, rolled stretch by stretch as the roadside does.
    fn encounters(chance: f32, every: f32, hours: f32) -> usize {
        let mut random = || dice::below(1_000_000) as f32 / 1_000_000.0;
        let mut next = 0.0;
        let mut n = 0;
        while next < hours - 1e-4 {
            if roll_stretch(chance, every, next, hours, &mut random).is_some() {
                n += 1;
            }
            next += every;
        }
        n
    }

    /// 50 % a day: a six-hour road meets one about one journey in six (1 − 0.5 ^ ¼ = 16 %), a road
    /// of three days one encounter a day half the time (1.5 a journey; none 12.5 %). Seeded: the
    /// same each run.
    #[test]
    fn the_chance_per_day_counts_over_the_road() {
        dice::seed(7);
        let trials = 4000;
        let short: usize = (0..trials).map(|_| encounters(50.0, 24.0, 6.0)).sum();
        let share = short as f32 / trials as f32;
        assert!((share - (1.0 - 0.5f32.powf(0.25))).abs() < 0.02, "six hours: {share}");
        let (mut met, mut none) = (0, 0);
        for _ in 0..trials {
            let n = encounters(50.0, 24.0, 72.0);
            met += n;
            none += (n == 0) as usize;
        }
        let (per, never) = (met as f32 / trials as f32, none as f32 / trials as f32);
        assert!((per - 1.5).abs() < 0.06 && (never - 0.125).abs() < 0.02, "three days: {per} a journey, none {never}");
        // Seeded: the same rolls again.
        dice::seed(7);
        assert_eq!((0..trials).map(|_| encounters(50.0, 24.0, 6.0)).sum::<usize>(), short);
        // Forced and forbidden.
        assert_eq!(encounters(100.0, 24.0, 6.0), 1);
        assert_eq!(encounters(100.0, 24.0, 72.0), 3);
        assert_eq!(encounters(0.0, 24.0, 72.0), 0);
        // Where it happens: inside its stretch, and never past the road's end.
        let mut random = || dice::below(1_000_000) as f32 / 1_000_000.0;
        for _ in 0..200 {
            let at = roll_stretch(100.0, 24.0, 48.0, 60.0, &mut random).unwrap();
            assert!((48.0..60.0).contains(&at), "{at}");
        }
    }
}
