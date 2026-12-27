//! Invisible spawner and encounter zones that keep a group of characters (usually enemies) on
//! the map: a spawner's `count` of one character, an encounter's listed monsters or a group
//! picked within the party's XP budget (`srd::encounter`).

use gfx::prelude::*;

use super::Game;
use crate::entity::{EntityKind, Facing};
use crate::map::{Respawn, ZoneKind};

/// The map's spawners as they run.
pub(super) struct Spawning {
    pub(super) spawners: Vec<SpawnerRt>,
    /// The clock (`WorldState::total_hours`) when the spawners last counted down.
    pub(super) clock: f64,
    /// The uid the next spawned character gets.
    pub(super) next_uid: u32,
}

impl Spawning {
    pub(super) fn new() -> Spawning {
        Spawning {
            spawners: Vec::new(),
            clock: 0.0,
            next_uid: SPAWN_UID_BASE,
        }
    }
}

/// Spawned characters get uids from here up, so they never collide with placed entities.
/// Spawned characters get uids from here (below `state::DROPPED_UID_BASE`).
pub(super) const SPAWN_UID_BASE: u32 = crate::state::FIRST_UID_OF_PLAY;
const _: () = assert!(SPAWN_UID_BASE < crate::state::DROPPED_UID_BASE);
/// Respawns don't happen closer than this to the player (tiles).
const MIN_PLAYER_DIST: f32 = 3.0;

pub(super) struct SpawnerRt {
    zone: u32,
    /// The group: a character per member.
    group: Vec<String>,
    /// An encounter's difficulty and budget (`encounters=`).
    difficulty: Option<(crate::srd::encounter::Difficulty, u32)>,
    respawn: Respawn,
    rect: (u32, u32, u32, u32),
    /// Pending respawn countdowns (`Respawn::After`): minutes of the game's clock left.
    timers: Vec<f32>,
}

/// The minutes the game's clock moved on from `last` to `now` (in hours, `WorldState::total_hours`):
/// none when it went back (the hour set to an earlier one).
fn minutes_passed(last: f64, now: f64) -> f32 {
    ((now - last).max(0.0) * 60.0) as f32
}

/// Counts the countdowns `timers` down by `minutes`; how many are due. None is due while a fight
/// runs (`fight`): who is due waits for its end (still counting).
fn count_down(timers: &mut [f32], minutes: f32, fight: bool) -> usize {
    for t in timers.iter_mut() {
        *t -= minutes;
    }
    if fight {
        return 0;
    }
    timers.iter().filter(|t| **t <= 0.0).count()
}

impl Game {

    /// Is the spawner zone `zone` of map `map` switched off (`SetSpawners`)?
    fn spawner_off(&self, map: &str, zone: &str) -> bool {
        self.world.maps.spawners_off.get(map).is_some_and(|s| s.contains("") || s.contains(zone))
    }

    /// `SetSpawners`: switches spawners off (or on again). On the current map the characters of
    /// switched-off spawners vanish (with a puff), switched-on ones start spawning.
    pub(super) fn set_spawners(&mut self, map: &str, zone: &str, active: bool) {
        let map = if map.is_empty() { self.loaded.map.name.clone() } else { map.to_string() };
        let set = self.world.maps.spawners_off.entry(map.clone()).or_default();
        if active {
            // All on again, or one zone switched off by name (after "all off" use all on).
            if zone.is_empty() {
                set.clear();
            } else {
                set.remove(zone);
            }
        } else {
            set.insert(zone.to_string());
        }
        if set.is_empty() {
            self.world.maps.spawners_off.remove(&map);
        }
        if map != self.loaded.map.name {
            return;
        }
        // The current map: the spawned characters of switched-off spawners vanish.
        let ts = self.ts();
        let names: std::collections::HashMap<u32, String> = self.loaded.map.zones.iter().map(|z| (z.uid, z.name.clone())).collect();
        let off: Vec<u32> = self.spawning.spawners.iter().map(|s| s.zone).filter(|z| self.spawner_off(&map, names.get(z).map_or("", |n| n.as_str()))).collect();
        for e in self.loaded.entities.iter_mut().filter(|e| e.active && e.spawned_by.is_some_and(|z| off.contains(&z))) {
            e.active = false;
            self.effects.puffs.push((e.body.pos - vec2(0.0, ts * 0.4), 0.0));
        }
        if active {
            // Rebuild: spawners switched on start over with their full group.
            self.loaded.entities.retain(|e| e.spawned_by.is_none());
            self.setup_spawners();
        } else {
            self.spawning.spawners.retain(|s| !off.contains(&s.zone));
        }
    }

    /// What a save keeps of this map's spawners (`WorldState.maps.spawners_here`): who still stands and
    /// the countdowns running.
    pub(super) fn sync_spawners(&mut self) {
        let left = |sp: &SpawnerRt| {
            let alive = self.loaded.entities.iter().filter(|e| e.spawned_by == Some(sp.zone) && e.active && !e.lying.knocked_out).map(|e| e.def.clone()).collect();
            (sp.zone, crate::state::SpawnerLeft { alive, timers: sp.timers.clone() })
        };
        self.world.maps.spawners_here = self.spawning.spawners.iter().map(left).collect();
    }

    /// Called on map enter: creates the spawners' characters (not of switched-off spawners). A
    /// loaded game goes on with those who stood when it was saved.
    pub(super) fn setup_spawners(&mut self) {
        self.spawning.spawners.clear();
        self.spawning.clock = self.world.total_hours();
        let map = self.loaded.map.name.clone();
        let mut saved = std::mem::take(&mut self.world.maps.spawners_here);
        if !self.saving.resuming {
            saved.clear();
        }
        let zones: Vec<_> = self
            .loaded
            .map
            .zones
            .iter()
            .filter(|z| !self.spawner_off(&map, &z.name))
            .filter_map(|z| match &z.kind {
                ZoneKind::Spawner { character, count, respawn } => Some((z.uid, vec![character.clone(); *count as usize], None, respawn.clone(), (z.x, z.y, z.w, z.h))),
                ZoneKind::Encounter { monsters, difficulty, respawn, .. } => {
                    let (group, budget) = self.encounter_group(&map, z.uid, monsters, *difficulty);
                    Some((z.uid, group, Some((*difficulty, budget)), respawn.clone(), (z.x, z.y, z.w, z.h)))
                }
                _ => None,
            })
            .collect();
        for (zone, group, difficulty, respawn, rect) in zones {
            let killed = match respawn {
                Respawn::Never => self.world.maps.spawner_kills.get(&map).and_then(|m| m.get(&zone)).copied().unwrap_or(0),
                _ => 0,
            };
            let count = group.len() as u32;
            let left = saved.remove(&zone);
            let timers = left.as_ref().map(|l| l.timers.clone()).unwrap_or_default();
            self.spawning.spawners.push(SpawnerRt { zone, group, difficulty, respawn, rect, timers });
            let si = self.spawning.spawners.len() - 1;
            match left {
                Some(left) => {
                    for character in &left.alive {
                        self.spawn_as(si, character, false);
                    }
                }
                None => {
                    for _ in 0..count.saturating_sub(killed) {
                        self.spawn_one(si, false);
                    }
                }
            }
        }
    }

    /// An encounter's group: the listed monsters, or (with a difficulty) a group picked from them
    /// within the XP budget of the party here (the hero and the companions on the map) at the
    /// hero's level; the same for a map and zone every time. Returns the group and the budget.
    pub(super) fn encounter_group(&self, map: &str, zone: u32, monsters: &[crate::srd::encounter::EncounterEntry], difficulty: crate::srd::encounter::Difficulty) -> (Vec<String>, u32) {
        self.encounter_group_seeded(monsters, difficulty, crate::srd::encounter::seed_of(map, zone))
    }

    /// [`Game::encounter_group`] picked with `seed` (an encounter on the way: the dice's).
    pub(super) fn encounter_group_seeded(&self, monsters: &[crate::srd::encounter::EncounterEntry], difficulty: crate::srd::encounter::Difficulty, seed: u64) -> (Vec<String>, u32) {
        use crate::srd::encounter;
        if difficulty == encounter::Difficulty::Fixed {
            return (monsters.iter().flat_map(|m| std::iter::repeat_n(m.character.clone(), m.count as usize)).collect(), 0);
        }
        let party = 1 + self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some()).count() as u32;
        let budget = encounter::budget(difficulty, self.world.player_level(), party);
        let pool: Vec<(String, u32, u32)> = monsters
            .iter()
            .filter(|m| self.project.db.character(&m.character).is_some())
            .map(|m| (m.character.clone(), self.character_xp(&m.character), m.count.max(1)))
            .collect();
        (encounter::pick(&pool, budget, seed), budget)
    }

    /// What a character of definition `id` counts in an encounter's difficulty: its stat block's XP, and its class's share.
    fn character_xp(&self, id: &str) -> u32 {
        self.project.db.character(id).map_or(0, crate::srd::encounter::foe_xp)
    }

    /// The member of spawner `si`'s group that is missing now (the first of the group whose
    /// definition has fewer alive than the group lists).
    fn missing_member(&self, si: usize) -> Option<String> {
        let sp = &self.spawning.spawners[si];
        let alive = |def: &str| self.loaded.entities.iter().filter(|e| e.spawned_by == Some(sp.zone) && e.active && e.def == def).count();
        let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for def in &sp.group {
            let n = seen.entry(def.as_str()).or_insert(0);
            *n += 1;
            if alive(def) < *n {
                return Some(def.clone());
            }
        }
        None
    }

    /// Spawns the member of its group the spawner misses.
    fn spawn_one(&mut self, si: usize, effect: bool) -> bool {
        self.missing_member(si).is_some_and(|character| self.spawn_as(si, &character, effect))
    }

    /// Spawns a `character` on a random free tile of the spawner's zone.
    fn spawn_as(&mut self, si: usize, character: &str, effect: bool) -> bool {
        let ts = self.ts();
        let (x, y, w, h) = self.spawning.spawners[si].rect;
        for _ in 0..40 {
            let tx = x + rand::gen_range(0, w.max(1));
            let ty = y + rand::gen_range(0, h.max(1));
            // (A round zone's corners are outside it.)
            if self.tile_blocks_npc(tx as i32, ty as i32) || self.loaded.map.zones.iter().find(|z| z.uid == self.spawning.spawners[si].zone).is_some_and(|z| !z.has_tile(tx as i32, ty as i32)) {
                continue;
            }
            let pos = self.tile_spot((tx as i32, ty as i32));
            if pos.distance(self.player().pos) < MIN_PLAYER_DIST * ts {
                continue;
            }
            let uid = self.spawning.next_uid;
            self.spawning.next_uid += 1;
            let sp = &self.spawning.spawners[si];
            let mut e = self.new_rt_entity(EntityKind::Character, character, uid, "", pos, Facing::Down, true);
            e.spawned_by = Some(sp.zone);
            // The spawner's loot table goes to its characters.
            if let Some(loot) = self.loaded.map.zones.iter().find(|z| z.uid == sp.zone).and_then(|z| z.loot.clone()) {
                e.person.loot = loot;
            }
            self.loaded.entities.push(e);
            self.occupy(self.loaded.entities.len() - 1);
            if effect {
                self.effects.puffs.push((pos - vec2(0.0, ts * 0.4), 0.0));
            }
            return true;
        }
        false
    }

    /// Bookkeeping when a spawned character is defeated.
    pub(super) fn spawned_defeated(&mut self, zone: u32) {
        let map = self.loaded.map.name.clone();
        let Some(sp) = self.spawning.spawners.iter_mut().find(|s| s.zone == zone) else { return };
        match sp.respawn {
            Respawn::Never => {
                *self.world.maps.spawner_kills.entry(map).or_default().entry(zone).or_insert(0) += 1;
            }
            Respawn::After { minutes } => sp.timers.push(minutes.max(0.1)),
            Respawn::OnEnter => {}
        }
    }

    /// Counts the respawns down by the game's clock: what it moved on since the last frame (time
    /// slept, rested, travelled or a fight's rounds too; nothing while the game is paused, where
    /// the clock stands). While a fight runs on the map nobody comes back; who is due appears
    /// when it is over, never within `MIN_PLAYER_DIST` of the hero.
    pub(super) fn update_spawners(&mut self) {
        // Defeated spawned characters are removed (they are never saved).
        self.loaded.entities.retain(|e| e.spawned_by.is_none() || e.active);
        let now = self.world.total_hours();
        let minutes = minutes_passed(self.spawning.clock, now);
        self.spawning.clock = now;
        let fight = self.fight.is_some();
        for si in 0..self.spawning.spawners.len() {
            let due = count_down(&mut self.spawning.spawners[si].timers, minutes, fight);
            if due == 0 {
                continue;
            }
            let sp = &self.spawning.spawners[si];
            let (zone, count) = (sp.zone, sp.group.len() as u32);
            let alive = self.loaded.entities.iter().filter(|e| e.spawned_by == Some(zone)).count() as u32;
            let mut spawned = 0;
            for _ in 0..due.min(count.saturating_sub(alive) as usize) {
                if self.spawn_one(si, true) {
                    spawned += 1;
                }
            }
            // The ones that couldn't spawn (the hero standing on the zone) stay due and try again.
            let mut removed = 0;
            self.spawning.spawners[si].timers.retain(|t| {
                if *t <= 0.0 && removed < spawned {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
        }
    }

    /// Tile of the nearest living hostile character (for automated play-throughs).
    pub fn nearest_enemy_tile(&self) -> Option<(f32, f32)> {
        let ts = self.ts();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && e.hostile)
            .min_by(|a, b| a.body.pos.distance(self.player().pos).total_cmp(&b.body.pos.distance(self.player().pos)))
            .map(|e| {
                let t = crate::grid::feet_tile(e.body.pos, ts);
                (t.0 as f32, t.1 as f32)
            })
    }

    /// Tile of the active entity named `name` (for automated play-throughs: `talkto`).
    pub fn named_entity_tile(&self, name: &str) -> Option<(f32, f32)> {
        let ts = self.ts();
        self.loaded.entities.iter().find(|e| e.active && e.name == name).map(|e| {
            let t = crate::grid::feet_tile(e.body.pos, ts);
            (t.0 as f32, t.1 as f32)
        })
    }

    /// The hit points of the active character named `name` (tests).
    pub fn named_entity_hp(&self, name: &str) -> Option<i32> {
        self.loaded.entities.iter().find(|e| e.active && e.name == name).map(|e| self.hp_of(e))
    }

    /// Where the active entity named `name` stands, in tiles with their fractions (tests).
    pub fn named_entity_feet(&self, name: &str) -> Option<Vec2> {
        self.loaded.entities.iter().find(|e| e.active && e.name == name).map(|e| e.body.pos / self.ts())
    }

    /// Where a click for the active entity named `name` goes (autoplay `talkto`): the first of its tile, its figure's middle
    /// and its head as they were drawn (someone lying in a bed is drawn off their tile) that lands on it; its tile when
    /// none does.
    pub fn talkto_point(&self, name: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let (x, y) = self.named_entity_tile(name)?;
        let tile = self.tile_to_screen(x, y);
        let e = self.loaded.entities.iter().find(|e| e.active && e.name == name)?;
        let drawn = crate::render::scene3d::drawn_figure(e.body.pos).map(|((lo, hi), _)| {
            let c = (lo + hi) / 2.0;
            [c.y, lo.y * 0.2 + hi.y * 0.8].map(|h| self.view().above(vec2(c.x, c.z), h * crate::render::iso::HEIGHT))
        });
        std::iter::once(tile).chain(drawn.into_iter().flatten()).find(|p| self.talkto_misses(name, *p).is_none()).or(Some(tile))
    }

    /// What a right-click at screen point `p` lands on when it isn't the character placed as `name` (autoplay `talkto`):
    /// something else, the interface, or nothing of the screen. None: on them.
    pub fn talkto_misses(&self, name: &str, p: Vec2) -> Option<String> {
        let _in = self.put_in_place();
        if p.x < 0.0 || p.y < 0.0 || p.x > screen_width() || p.y > screen_height() {
            return Some("is off the screen".into());
        }
        if self.hud_at(p) {
            return Some("is under a part of the interface".into());
        }
        let e = |i: usize| &self.loaded.entities[i];
        match self.pick(self.mouse_world_at(p)) {
            Some(super::mouse::Pick::Thing(i, _)) if e(i).name == name => None,
            Some(super::mouse::Pick::Thing(i, _)) => Some(format!("is behind '{}': the click lands on it", if e(i).name.is_empty() { &e(i).def } else { &e(i).name })),
            Some(super::mouse::Pick::Door(_)) => Some("is behind a building: the click lands on its door".into()),
            None => Some("isn't under the pointer there (behind a wall?)".into()),
        }
    }

    /// Spawner summary, e.g. `slime_den 3/4 (+1 pending)`.
    pub fn spawner_status(&self) -> String {
        self.spawning.spawners
            .iter()
            .map(|sp| {
                let name = self.loaded.map.zones.iter().find(|z| z.uid == sp.zone).map_or("?", |z| z.name.as_str());
                let alive = self.loaded.entities.iter().filter(|e| e.spawned_by == Some(sp.zone) && e.active).count();
                let killed = self.world.maps.spawner_kills.get(&self.loaded.map.name).and_then(|m| m.get(&sp.zone)).copied().unwrap_or(0);
                format!("{name} {alive}/{} ({} pending, {killed} killed for good)", sp.group.len(), sp.timers.len())
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// `encounters=` for `status`: each encounter zone as `name:difficulty:budget[member …]=XP:rating`, the group's
    /// XP and how hard that is for the party here at the hero's level (`srd::encounter::rate`).
    pub(super) fn encounter_status(&self) -> Vec<String> {
        let party = 1 + self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some()).count() as u32;
        let level = self.world.player_level();
        self.spawning.spawners
            .iter()
            .filter_map(|sp| {
                let (d, budget) = sp.difficulty?;
                let name = self.loaded.map.zones.iter().find(|z| z.uid == sp.zone).map_or("?", |z| z.name.as_str());
                let xp: u32 = sp.group.iter().map(|c| self.character_xp(c)).sum();
                Some(format!("{name}:{}:{budget}[{}]={xp}:{}", d.id(), sp.group.join(" "), crate::srd::encounter::rate(xp, level, party).id()))
            })
            .collect()
    }

    /// Number of active hostile characters on the map (for status / tests).
    pub fn enemies_alive(&self) -> usize {
        self.loaded.entities.iter().filter(|e| e.active && e.hostile).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::WorldState;

    /// The minutes the clock gives the countdowns when `go` moves it on.
    fn moved(world: &mut WorldState, go: impl FnOnce(&mut WorldState)) -> f32 {
        let last = world.total_hours();
        go(world);
        minutes_passed(last, world.total_hours())
    }

    #[test]
    fn a_respawn_counts_the_clocks_minutes() {
        let mut world = WorldState { clock: crate::state::Clock { hour: 8.0, ..Default::default() }, ..Default::default() };
        let mut timers = vec![60.0];
        // Half an hour on the clock: half the wait.
        let m = moved(&mut world, |w| w.advance_hours(0.5));
        assert!((m - 30.0).abs() < 1e-3, "{m}");
        assert_eq!(count_down(&mut timers, m, false), 0);
        assert!((timers[0] - 30.0).abs() < 1e-3);
        // Ten rounds of a fight (six seconds each) are a minute.
        let mut clock = crate::srd::combat::RoundClock::default();
        let m = moved(&mut world, |w| {
            for _ in 0..10 {
                clock.round_over(w);
            }
        });
        assert!((m - 1.0).abs() < 1e-3, "{m}");
        assert_eq!(count_down(&mut timers, m, false), 0);
        // Not before the hour is over (half a minute short), then due.
        let m = moved(&mut world, |w| w.advance_hours(28.5 / 60.0));
        assert_eq!(count_down(&mut timers, m, false), 0);
        let m = moved(&mut world, |w| w.advance_hours(0.5 / 60.0));
        assert_eq!(count_down(&mut timers, m, false), 1);
    }

    #[test]
    fn a_sleep_brings_everyone_due_back_and_a_pause_nobody() {
        let mut world = WorldState { clock: crate::state::Clock { hour: 22.0, ..Default::default() }, ..Default::default() };
        let mut timers = vec![60.0, 60.0, 600.0];
        // Paused (the menu open, the game in the background): the clock stands, nothing counts.
        let m = moved(&mut world, |_| {});
        assert_eq!((m, count_down(&mut timers, m, false)), (0.0, 0));
        // Eight hours slept, past midnight: the two of an hour are back, the one of ten hours not yet.
        let m = moved(&mut world, |w| w.advance_hours(8.0));
        assert!((m - 480.0).abs() < 1e-2, "{m}");
        assert_eq!(count_down(&mut timers, m, false), 2);
        // The hour set back (the console's settime): no minutes, none taken back.
        world.clock.hour = 1.0;
        assert_eq!(minutes_passed(30.0, world.total_hours()), 0.0);
    }

    #[test]
    fn nobody_is_due_while_a_fight_runs() {
        let mut timers = vec![60.0, 120.0];
        // The fight's rounds count, but nobody comes back while it runs.
        assert_eq!(count_down(&mut timers, 90.0, true), 0);
        assert!((timers[0] + 30.0).abs() < 1e-3, "it went on counting: {timers:?}");
        // The fight over: the one due is back at once, the other waits on.
        assert_eq!(count_down(&mut timers, 0.0, false), 1);
    }
}
