//! People who turn hostile to the party (0.46): who fights and who runs (`CharacterDef::nerve`), what an attack on a
//! friendly being sets off (it is hostile for a day, those of its faction who fight come to help), how one who runs leaves
//! the map and is back later, and what a giver's death does to its quests.
//!
//! A character that isn't hostile and would run ([`Nerve::Flees`], [`Nerve::FleesWhenHurt`]) keeps out of others' fights:
//! no foe hunts it, no poison, area or shove touches it ([`Game::keeps_out`]). The party attacks one only by the player's
//! choice (`attackask.rs`). What lasts is saved by where it is placed (`MapsState::turned`).

use gfx::prelude::*;

use super::patrol::{Walk, Walker};
use super::who::Who;
use super::{Game, RtEntity, Source};
use crate::defs::{Behavior, Nerve};
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::grid::TilePos;
use crate::map::ZoneKind;
use crate::quest::{QuestOp, QuestStatus};

/// The world's hours an attacked character stays hostile (its faction's standing decides after that).
const TURNED_HOURS: f64 = 24.0;
/// The world's hours until one who fled its map is back.
const AWAY_HOURS: f64 = 8.0;
/// How near (tiles) those of its faction who fight have to be to hear an attacked character call.
const CALL_TILES: f32 = 12.0;
/// Below this share of its hit points one who *flees when hurt* runs.
const HURT: f32 = 0.5;
/// How much faster than it walks one who runs away is.
const RUN: f32 = 1.6;
/// Seconds those who came to a call go on looking for the party.
pub(super) const ROUSED: f32 = 20.0;
/// One who comes back does so out of the party's sight: at least this many tiles away.
const BACK_TILES: f32 = 10.0;
/// How far (steps) a way out is looked for.
const FAR: i32 = 400;

/// Who runs and who was struck, on this map. Not saved.
#[derive(Default)]
pub(super) struct Nerves {
    /// Those the party attacked (uids): they take part in its fight even when they run.
    pub(super) struck: Vec<u32>,
    /// Those running for a way out.
    flights: std::collections::HashMap<u32, Flight>,
    /// The open question whether to attack a friend (`attackask.rs`).
    pub(super) ask: Option<super::attackask::AttackAsk>,
    /// The player said yes: what they chose is done without asking again.
    pub(super) granted: bool,
    /// Seconds to the next look at who is calm again or back.
    timer: f32,
}

impl Nerves {
    /// The way the one with this uid still has to run (none: it doesn't run away).
    pub(super) fn way(&self, uid: u32) -> &[TilePos] {
        self.flights.get(&uid).map_or(&[], |f| &f.walker.path)
    }
}

/// One on the run: the way out it heads for.
struct Flight {
    goal: Option<TilePos>,
    walker: Walker,
    /// Seconds until a way out is looked for again.
    wait: f32,
}

/// Where character `e` is placed ("map/uid": a visitor's home, else `map`); None: nowhere (a spawner's, a party member).
fn placed_key(e: &RtEntity, map: &str) -> Option<String> {
    if let Some(v) = &e.routine.visitor {
        return Some(format!("{}/{}", v.map, v.uid));
    }
    (e.spawned_by.is_none() && e.companion.is_none() && e.lying.corpse.is_none()).then(|| format!("{map}/{}", e.uid))
}

impl Game {
    /// What `who`'s definition says it does when it is hostile.
    fn nerve_of(&self, e: &RtEntity) -> Nerve {
        self.project.db.character(&e.def).map_or(Nerve::Fights, |d| d.nerve)
    }

    /// Whether character `i` runs from the party now: by its definition, hurt enough for one who flees when hurt.
    pub(super) fn runs(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.companion.is_none()
            && match self.nerve_of(e) {
                Nerve::Fights => false,
                Nerve::Flees => true,
                Nerve::FleesWhenHurt => (self.hp_of(e) as f32) < HURT * e.max_hp as f32,
            }
    }

    /// Whether character `i` keeps out of others' fights and nothing harms it: no hit points (no *combatant*), or one who
    /// would run and has no quarrel with the party.
    pub(super) fn keeps_out(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.kind == EntityKind::Character && (e.max_hp <= 0 || (!e.hostile && e.companion.is_none() && self.nerve_of(e) != Nerve::Fights && !self.fighting(e.uid)))
    }

    /// Whether `who` is a friendly being the party would have to choose to attack: someone who can be hurt, is up, isn't
    /// hostile and isn't of the party.
    pub(super) fn is_friend(&self, who: Who) -> bool {
        self.who_index(who).is_some_and(|i| {
            let e = &self.loaded.entities[i];
            e.kind == EntityKind::Character && e.active && !e.hostile && e.companion.is_none() && e.max_hp > 0 && self.hp_of(e) > 0 && !e.lying.knocked_out && e.lying.corpse.is_none()
        })
    }

    /// Whether character `e` turned hostile and hasn't calmed down yet.
    pub(super) fn turned(&self, e: &RtEntity) -> bool {
        e.person.turned > self.world.game_hours()
    }

    /// Whether hostile one `i`, who runs, stays out of the party's fight (it wasn't the one attacked).
    pub(super) fn runs_from_fight(&self, i: usize) -> bool {
        self.runs(i) && !self.nerves.struck.contains(&self.loaded.entities[i].uid)
    }

    // ------------------------------------------------------------------ turning

    /// Character `i` turns hostile to the party for a day (an attack, an event), or, with `on` off, calms down (its
    /// faction's standing and its definition decide again). It gets up, leaves its work, and its *Turns hostile* triggers run.
    pub(super) fn turn_hostile(&mut self, i: usize, on: bool) {
        let map = self.loaded.map.name.clone();
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Character || e.companion.is_some() || e.lying.corpse.is_some() {
            return;
        }
        let key = placed_key(e, &map);
        if !on {
            if let Some(k) = key {
                self.world.maps.turned.remove(&k);
            }
            let uid = self.loaded.entities[i].uid;
            self.nerves.flights.remove(&uid);
            self.nerves.struck.retain(|u| *u != uid);
            if self.loaded.entities[i].person.turned > 0.0 {
                self.loaded.entities[i].person.turned = 0.0;
            }
            self.refresh_hostility();
            return;
        }
        // (Out cold: what it wakes as.)
        let until = self.world.game_hours() + TURNED_HOURS;
        let was = e.hostile;
        let e = &mut self.loaded.entities[i];
        e.person.turned = until;
        if let Some((_, hostile)) = &mut e.lying.wakes {
            *hostile = true;
        } else {
            e.hostile = true;
        }
        if let Some(k) = key {
            self.world.maps.turned.insert(k, crate::state::Turned { until, back: 0.0 });
        }
        if !was && self.loaded.entities[i].active && !self.loaded.entities[i].lying.knocked_out {
            self.roused(i);
        }
    }

    /// Character `i` just became hostile: up from its seat or bed, its work left, and its *Turns hostile* triggers.
    pub(super) fn roused(&mut self, i: usize) {
        self.npc_stand_up(i);
        self.leave_work(i);
        let runs = self.runs(i);
        self.auto_emote(i, if runs { "fear" } else { "anger" });
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::TurnsHostile, Source::Entity(uid));
    }

    /// The party attacks friendly character `i`, by the player's choice: it turns hostile, those of its faction near who
    /// fight come to its help, and in a fight going on they are in it.
    pub(super) fn provoke(&mut self, i: usize) {
        let ts = self.ts();
        let (uid, pos, faction) = (self.loaded.entities[i].uid, self.loaded.entities[i].body.pos, self.faction_id(&self.loaded.entities[i]));
        if !self.nerves.struck.contains(&uid) {
            self.nerves.struck.push(uid);
        }
        let mut roused = vec![i];
        if !faction.is_empty() {
            roused.extend((0..self.loaded.entities.len()).filter(|&k| {
                let e = &self.loaded.entities[k];
                let near = k != i && self.is_friend(e.who()) && e.body.pos.distance(pos) <= CALL_TILES * ts;
                near && self.nerve_of(e) == Nerve::Fights && self.faction_id(e) == faction && crate::srd::conditions::can_act(self.effects_of(e)) && self.npc_pose(k) != "lie"
            }));
        }
        let seen = self.walked_body().pos;
        for &k in &roused {
            self.turn_hostile(k, true);
            // (They know whom they are after, wherever they stood.)
            let ai = &mut self.loaded.entities[k].ai;
            (ai.aggro, ai.last_seen, ai.returning) = (ROUSED, seen, false);
        }
        if self.fight.is_some() {
            // (An ally in this very fight changes sides.)
            for &k in &roused {
                let who = self.loaded.entities[k].who();
                if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
                    f.side = super::turns::Side::Enemy;
                }
            }
            self.start_combat(false, true);
        }
    }

    // ------------------------------------------------------------------ outside a fight

    /// Hostile character `i`'s frame outside a fight, when the party's standing or an attack made it hostile (the monsters
    /// that hunt have `ai.rs`): one who runs heads for a way out, one who fights and knows of the party starts the fight.
    /// False: nothing of the kind, it goes about its day.
    pub(super) fn nerve_step(&mut self, i: usize, dt: f32) -> bool {
        let e = &self.loaded.entities[i];
        // (One nothing can harm, a child, runs all the same, but starts no fight.)
        let harmless = e.max_hp <= 0 && self.nerve_of(e) == Nerve::Flees;
        if !e.hostile || e.companion.is_some() || self.game_over.is_some() || (self.hp_of(e) <= 0 && !harmless) {
            return false;
        }
        let uid = e.uid;
        let chases = matches!(e.behavior, Behavior::Chase { .. });
        if self.runs(i) {
            if !self.nerves.flights.contains_key(&uid) {
                if !self.aware_of_party(i) {
                    return false;
                }
                self.npc_stand_up(i);
                self.leave_work(i);
                self.auto_emote(i, "fear");
                self.nerves.flights.insert(uid, Flight { goal: None, walker: Walker::default(), wait: 0.0 });
            }
            self.flight_step(i, dt);
            return true;
        }
        self.nerves.flights.remove(&uid);
        // (One marked hostile that neither hunts nor turned stands as it was made to: a guardian for the party to come to.)
        let marked = self.project.db.character(&self.loaded.entities[i].def).is_some_and(|d| d.hostile);
        if chases || (marked && !self.turned(&self.loaded.entities[i])) {
            return false;
        }
        let aware = self.aware_of_party(i);
        let ai = &mut self.loaded.entities[i].ai;
        if ai.aggro > 0.0 {
            ai.aggro -= dt;
        }
        aware && crate::srd::conditions::can_act(self.effects_of(&self.loaded.entities[i])) && self.start_combat(false, true)
    }

    /// The next stretch of `i`'s flight: to the way out it chose, gone when it gets there; without one, away from the party.
    fn flight_step(&mut self, i: usize, dt: f32) {
        let (uid, who) = (self.loaded.entities[i].uid, self.loaded.entities[i].who());
        let Some(mut f) = self.nerves.flights.remove(&uid) else { return };
        f.wait -= dt;
        if f.goal.is_none() && f.wait <= 0.0 {
            f.goal = self.way_out(self.tile_of(self.loaded.entities[i].body.pos)).map(|w| w.0);
            (f.wait, f.walker) = (3.0, Walker::default());
        }
        let speed = self.loaded.entities[i].body.speed.max(60.0) * RUN;
        match f.goal {
            Some(goal) if dist(self.tile_of(self.loaded.entities[i].body.pos), goal) <= 1 => {
                self.leaves_map(i);
                return;
            }
            Some(goal) => match self.walk_to_tile(who, goal, &mut f.walker, Some(speed), dt) {
                Walk::Walking => {}
                Walk::Arrived => {
                    self.leaves_map(i);
                    return;
                }
                Walk::Unreachable | Walk::GaveUp => (f.goal, f.wait) = (None, 1.0),
            },
            None => {
                let pos = self.loaded.entities[i].body.pos;
                let away = (pos - self.walked_body().pos).try_normalize().unwrap_or(vec2(0.0, 1.0));
                self.step_towards_dir(i, away, dt, None);
            }
        }
        self.nerves.flights.insert(uid, f);
    }

    /// The tiles that lead off this map: its ways to others (portals, transitions, the edges of a map that goes on), or
    /// every open tile of its edge when it has none.
    fn ways_out(&self) -> Vec<TilePos> {
        let m = &self.loaded.map;
        let (w, h) = (m.width as i32, m.height as i32);
        let mut out: Vec<TilePos> = m
            .zones
            .iter()
            .filter(|z| matches!(z.kind, ZoneKind::Portal { .. } | ZoneKind::Transition { .. }))
            .flat_map(|z| (0..z.w as i32).flat_map(move |x| (0..z.h as i32).map(move |y| (z.x as i32 + x, z.y as i32 + y))))
            .collect();
        let edge = |e: crate::map::Edge| -> Vec<TilePos> {
            match e {
                crate::map::Edge::North => (0..w).map(|x| (x, 0)).collect(),
                crate::map::Edge::South => (0..w).map(|x| (x, h - 1)).collect(),
                crate::map::Edge::West => (0..h).map(|y| (0, y)).collect(),
                crate::map::Edge::East => (0..h).map(|y| (w - 1, y)).collect(),
            }
        };
        let open = |t: &TilePos| !self.terrain_closed(*t);
        out.extend(crate::map::Edge::ALL.into_iter().filter(|e| m.edges.get(*e).is_some()).flat_map(edge).filter(open));
        if out.is_empty() {
            out.extend(crate::map::Edge::ALL.into_iter().flat_map(edge).filter(open));
        }
        out
    }

    /// The way out one at `from` runs for: the nearest that no one of the party is nearer to, else the nearest; and the
    /// steps to it from everywhere.
    pub(super) fn way_out(&self, from: TilePos) -> Option<(TilePos, std::collections::HashMap<TilePos, i32>)> {
        let mine = self.walk_distances(&[from], FAR, false);
        let mut party = vec![self.who_tile(Who::HERO)];
        party.extend(self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some() && self.hp_of(e) > 0).map(|e| self.tile_of(e.body.pos)));
        let theirs = self.walk_distances(&party, FAR, false);
        let out = self.ways_out();
        // (A door's tile is closed until it opens: from the tile before it.)
        let steps = |field: &std::collections::HashMap<TilePos, i32>, t: TilePos| field.get(&t).copied().or_else(|| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|d| field.get(&(t.0 + d.0, t.1 + d.1))).min().map(|n| n + 1));
        let goal = out.into_iter().filter_map(|t| steps(&mine, t).map(|n| (steps(&theirs, t).is_some_and(|p| p <= n), n, t))).min()?.2;
        Some((goal, self.walk_distances(&[goal], FAR, false)))
    }

    /// Character `i` got away: off this map, back at its place in some hours.
    pub(super) fn leaves_map(&mut self, i: usize) {
        let map = self.loaded.map.name.clone();
        let back = self.world.game_hours() + AWAY_HOURS;
        let e = &self.loaded.entities[i];
        let (uid, until, key) = (e.uid, e.person.turned, placed_key(e, &map));
        self.nerves.flights.remove(&uid);
        self.nerves.struck.retain(|u| *u != uid);
        if let Some(k) = key {
            self.world.maps.turned.insert(k, crate::state::Turned { until, back });
        }
        let name = self.friend_name(i);
        self.ui.toast(crate::lang::tr_ui("{} has fled").replacen("{}", &name, 1));
        let home = self.placed_spot(uid);
        let e = &mut self.loaded.entities[i];
        (e.active, e.away, e.body.moving, e.body.move_target) = (false, true, false, None);
        e.person.back = back;
        e.ai = Default::default();
        if let Some(p) = home {
            (e.body.pos, e.home) = (p, p);
        }
        self.persist(i);
    }

    /// Where the character with uid `uid` is placed on this map.
    fn placed_spot(&self, uid: u32) -> Option<Vec2> {
        self.loaded.map.entities.iter().find(|e| e.uid == uid).map(|e| vec2(e.x, e.y))
    }

    /// A map was entered: who turned hostile is so still, who fled is still away.
    pub(super) fn restore_turned(&mut self) {
        let (map, now) = (self.loaded.map.name.clone(), self.world.game_hours());
        self.nerves = Default::default();
        self.world.maps.turned.retain(|_, t| t.until > now || t.back > now);
        if self.world.maps.turned.is_empty() {
            return;
        }
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if e.kind != EntityKind::Character {
                continue;
            }
            let Some(t) = placed_key(e, &map).and_then(|k| self.world.maps.turned.get(&k).copied()) else { continue };
            let e = &mut self.loaded.entities[i];
            e.person.turned = t.until;
            e.hostile |= t.until > now;
            if t.back > now {
                e.person.back = t.back;
                (e.active, e.away) = (false, true);
            }
        }
    }

    /// Whether character `e` fled this map and isn't back yet.
    pub(super) fn fled(&self, e: &RtEntity) -> bool {
        e.person.back > 0.0
    }

    /// Now and then: who has calmed down, and who is back.
    pub(super) fn update_nerves(&mut self, dt: f32) {
        self.nerves.timer -= dt;
        if self.nerves.timer > 0.0 || self.fight.is_some() {
            return;
        }
        self.nerves.timer = 1.0;
        let (now, ts) = (self.world.game_hours(), self.ts());
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            let (turned, back) = (e.person.turned, e.person.back);
            if turned > 0.0 && turned <= now {
                self.turn_hostile(i, false);
            }
            let spot = self.loaded.entities[i].body.pos;
            if back > 0.0 && back <= now && spot.distance(self.walked_body().pos) >= BACK_TILES * ts {
                let e = &mut self.loaded.entities[i];
                e.person.back = 0.0;
                (e.away, e.active) = (false, !e.hidden);
                self.place_on_schedule(i);
                self.occupy(i);
                self.persist(i);
            }
        }
    }

    // ------------------------------------------------------------------ in a fight

    /// Fighter `who`, who runs (`runs`): the exit it heads for, where it can get to this turn on the way there, and whether
    /// it stands at the exit already. None: no way out.
    pub(super) fn escape_way(&self, who: Who, reach: &super::turns::Reach) -> Option<(TilePos, bool)> {
        let here = self.who_tile(who);
        let (goal, field) = self.way_out(here)?;
        if dist(here, goal) <= 1 {
            return Some((here, true));
        }
        let steps = |t: TilePos| field.get(&t).copied().unwrap_or(FAR);
        let (best, _) = reach.iter().map(|(t, (cost, _))| (*t, *cost)).min_by_key(|(t, cost)| (steps(*t), *cost, *t))?;
        (steps(best) < steps(here)).then_some((best, false))
    }

    // ------------------------------------------------------------------ a giver's death

    /// Character `i` died: what lasts of it is over, a visitor stays dead on its own map too, and the quests it gave are
    /// cancelled when nobody else gives them ([`QuestDef::goes_on_without_giver`](crate::quest::QuestDef) keeps one going).
    pub(super) fn person_died(&mut self, i: usize) {
        let map = self.loaded.map.name.clone();
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Character {
            return;
        }
        let (uid, name, def, key) = (e.uid, e.name.clone(), e.def.clone(), placed_key(e, &map));
        self.nerves.flights.remove(&uid);
        self.nerves.struck.retain(|u| *u != uid);
        if let Some(k) = &key {
            self.world.maps.turned.remove(k);
        }
        // (A visitor isn't saved with this map: its home knows it is dead.)
        if let Some(v) = self.loaded.entities[i].routine.visitor.as_ref().map(|v| (v.map.clone(), v.uid)) {
            let pos = self.loaded.entities[i].body.pos;
            let st = self.world.entity_state(&v.0, v.1).cloned().unwrap_or_else(|| crate::state::EntityState::at(pos.x, pos.y));
            self.world.set_entity_state(&v.0, v.1, crate::state::EntityState { active: false, ..st });
        }
        let quests: Vec<crate::quest::QuestDef> = self.project.db.quests.iter().filter(|q| q.has_giver() && (q.giver == name || q.giver == def) && !q.goes_on_without_giver).cloned().collect();
        for q in quests {
            let open = self.world.quest(&q.id).is_none_or(|p| p.status == QuestStatus::Active);
            if !open || self.other_giver(&q.giver, key.as_deref()) {
                continue;
            }
            let who = if q.giver_name.trim().is_empty() { self.project.db.character(&def).map_or(def.clone(), |d| d.name.clone()) } else { q.giver_name.clone() };
            // (Nothing follows a cancelled quest: no rewards, no step's actions.)
            self.quest_changed(&q.id, QuestOp::Cancel, 0, None);
            if let Some(p) = self.world.story.quests.get_mut(&q.id) {
                p.died = who;
            }
        }
    }

    /// Whether somebody else alive gives what `giver` (a placed name or a definition) gives: placed anywhere, not `dead`.
    fn other_giver(&mut self, giver: &str, dead: Option<&str>) -> bool {
        let here = self.loaded.map.name.clone();
        let (world, project) = (&self.world, &self.project);
        let lives = |map: &str, list: &[crate::entity::EntityInstance]| {
            list.iter().any(|e| e.kind == EntityKind::Character && (e.name == giver || e.def == giver) && dead != Some(&format!("{map}/{}", e.uid)) && world.entity_state(map, e.uid).map_or(e.active, |s| s.active))
        };
        lives(&here, &self.loaded.map.entities) || project.list_maps().iter().filter(|m| **m != here).any(|m| project.load_map(m).is_ok_and(|l| lives(m, &l.entities)))
    }

    // ------------------------------------------------------------------ status

    /// `turned=`: who turned hostile or fled on this map, `NAME:hostile|flees|fled:HOURSh` (the hours it lasts); `-` nobody.
    pub(super) fn turned_status(&self) -> String {
        let now = self.world.game_hours();
        let list: Vec<String> = self
            .loaded
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Character)
            .filter_map(|e| {
                let (how, until) = if self.fled(e) {
                    ("fled", e.person.back)
                } else if self.nerves.flights.contains_key(&e.uid) {
                    ("flees", e.person.turned)
                } else if self.turned(e) && e.active {
                    ("hostile", e.person.turned)
                } else {
                    return None;
                };
                Some(format!("{}:{how}:{:.0}h", if e.name.is_empty() { &e.def } else { &e.name }, (until - now).max(0.0)))
            })
            .collect();
        if list.is_empty() { "-".into() } else { list.join(",") }
    }
}

fn dist(a: TilePos, b: TilePos) -> i32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) as i32
}
