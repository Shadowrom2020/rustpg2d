//! Enemy behaviour for `Behavior::Chase` characters outside fights: they notice the player and
//! companions (within their sight range in a clear line, or within half of it through walls and
//! trees; sneaking and darkness shorten it) and a fight starts (`turns/`). Characters going for a
//! character of a hostile faction close in on it, round what stands between or through a door
//! they open (`turns/ai_doors.rs`); they remember a foe for a few seconds after
//! losing sight (walking to where they saw it last), give up beyond their leash and walk home,
//! spread out instead of stacking, alert others of their kind (`alert` tiles), and the badly
//! hurt run to an ally, catch their breath and come back. The state lives in [`Ai`] on each
//! character (not saved).

use gfx::prelude::*;

use super::patrol::Walk;
use super::who::Who;
use super::{Game, Mover};
use crate::defs::Behavior;
use crate::entity::Facing;

/// Seconds a character keeps hunting after it lost sight of the player.
const AGGRO_MEMORY: f32 = 4.0;
/// Chasers closer than this (tiles) push each other apart.
const SPREAD: f32 = 1.1;
/// The badly hurt run to allies within this many tiles (not those fighting right at the
/// threat) and come back after this many seconds next to one.
const RALLY_RANGE: f32 = 8.0;
const REGROUP: f32 = 3.0;
/// How long a character sent by *Rush to* follows where it was sent (seconds).
const RUSH_TIME: f32 = 15.0;

/// What a chasing character is doing.
#[derive(Clone, Debug, Default)]
pub(super) struct Ai {
    /// Seconds left of hunting without seeing the player.
    pub aggro: f32,
    /// Where it saw the player last.
    pub last_seen: Vec2,
    /// Walking back home after going too far (ignores the player meanwhile).
    pub returning: bool,
    /// Running away (badly hurt).
    pub fleeing: bool,
    /// Whom it sees and goes for right now (None while it searches).
    pub target: Option<Who>,
    /// Which way a shooter steps to find a clear line (1 or -1; 0 = not chosen yet).
    orbit: f32,
    /// Seconds next to an ally while badly hurt; `rallied` = back in the fight (until it calms down).
    regroup: f32,
    rallied: bool,
    /// It has seen the target itself (not only been alerted): it raised the alarm then.
    spotted: bool,
    /// Sent to someone (`Action::RushTo`): whom it runs to and the
    /// seconds left; over once it sees a foe, gets there or the time is up.
    pub rush: Option<(Who, f32)>,
    /// Seconds before it looks again for a way to one it knows of behind a wall or a door ([`Game::go_round`]).
    no_way: f32,
    /// The way home (`walk_home`), shared with patrols and schedules.
    pub(super) walker: super::patrol::Walker,
}

super::entity::rare!(Ai);

impl Ai {
    /// It neither shoots nor hurts by touch.
    pub fn harmless(&self) -> bool {
        self.returning || self.fleeing
    }
}

/// What [`Game::go_round`] came to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    /// It walks the way.
    Walks,
    /// There is none for it.
    NoWay,
    /// The last stretch, or people in the way: straight on.
    Straight,
}

/// Seconds a hunter without a way stands before it looks for one again.
const LOOK_AGAIN: f32 = 0.5;

/// The `Chase` settings of a behaviour.
struct Chase {
    sight: f32,
    leash: f32,
    flee_below: f32,
    keep_distance: f32,
    group: bool,
    alert: f32,
}

/// What every hunting creature looks at in a frame, found once ([`Game::frame_look`]) instead
/// of once per creature: each look went through all of the map's entities.
pub(super) struct Look {
    /// The party's members (entity indices).
    party: Vec<usize>,
    /// The living characters with a faction (not the party's): index, faction and where they
    /// stood when the frame began.
    factioned: Vec<(usize, u16, Vec2)>,
}

fn chase_of(b: &Behavior) -> Option<Chase> {
    match *b {
        Behavior::Chase { sight, leash, flee_below, keep_distance, group, alert } => Some(Chase { sight, leash, flee_below, keep_distance, group, alert }),
        _ => None,
    }
}

impl Game {
    /// Whether hostile character `i` knows of the party: it is hunting someone, or it notices
    /// the hero or a companion now (within its sight; behind walls and trees only when closer
    /// than half of it; the hero later while sneaking or in the dark). Only those take part when
    /// a fight starts near them.
    pub(super) fn aware_of_party(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.ai.aggro > 0.0 {
            return true;
        }
        let ts = self.ts();
        let sight = chase_of(&e.behavior).map_or(8.0, |c| c.sight);
        let pos = e.body.pos;
        let eye = pos - vec2(0.0, e.body.hitbox.y / 2.0 + 2.0);
        let notices = |feet: Vec2, mid: Vec2, range: f32| {
            let d = feet.distance(pos);
            d <= range && (d <= range * 0.5 || self.line_clear(eye, mid))
        };
        // (The member the keys walk sneaks and is seen by the light where it stands, as the hero: `stealth.rs`.)
        let walked = self.walked();
        self.notices_hero(i, sight)
            || self.companion_targets().into_iter().any(|(c, mid)| if Some(c) == walked { self.notices_one(i, sight, self.loaded.entities[c].who()) } else { notices(self.loaded.entities[c].body.pos, mid, sight * ts) })
    }

    /// Characters `i` and `j` are on the same side (the same kind or the same faction).
    fn kin(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.loaded.entities[i], &self.loaded.entities[j]);
        a.def == b.def || (a.faction.is_some() && a.faction == b.faction) || (a.faction.is_none() && b.faction.is_none() && a.hostile && b.hostile)
    }

    /// The frame's [`Look`]: the party and the characters with a faction, as they are now.
    pub(super) fn frame_look(&self) -> Look {
        let mut look = Look { party: Vec::new(), factioned: Vec::new() };
        for (j, o) in self.loaded.entities.iter().enumerate() {
            if o.companion.is_some() {
                look.party.push(j);
            } else if let (true, Some(f)) = (o.active && o.kind == crate::entity::EntityKind::Character && o.max_hp > 0 && self.hp_of(o) > 0 && !self.keeps_out(j), o.faction) {
                look.factioned.push((j, f, o.body.pos));
            }
        }
        look
    }

    /// Character `j` as `i`'s foe, as it is now: a living character of a faction hostile to
    /// `i`'s (not a companion: they are on the player's side); its feet and the middle of its body.
    fn npc_foe(&self, i: usize, j: usize) -> Option<(Vec2, Vec2)> {
        let o = self.loaded.entities.get(j)?;
        let foe = j != i && o.active && o.kind == crate::entity::EntityKind::Character && o.companion.is_none() && o.max_hp > 0 && self.hp_of(o) > 0 && self.foes(i, j) && !self.keeps_out(j);
        foe.then(|| (o.body.pos, o.body.pos - vec2(0.0, o.body.hitbox.y / 2.0)))
    }

    /// The push away from other chasers standing too close to character `i` (0 when alone).
    fn spread(&self, i: usize, pos: Vec2) -> Vec2 {
        let r = SPREAD * self.ts();
        let mut push = Vec2::ZERO;
        for (j, o) in self.loaded.entities.iter().enumerate() {
            if j == i || !o.active || o.ai.aggro <= 0.0 || chase_of(&o.behavior).is_none() {
                continue;
            }
            let d = pos - o.body.pos;
            let len = d.length();
            if len < r {
                // Exactly on top of each other: the lower index steps aside.
                let away = d.try_normalize().unwrap_or(if i < j { vec2(1.0, 0.0) } else { vec2(-1.0, 0.0) });
                push += away * (1.0 - len / r);
            }
        }
        push
    }

    /// Hostile character `i` was hurt by the player's side from `from` (the attacker's feet): out
    /// of sight or not, it hunts there (long enough to walk the way), surprised and alerting its
    /// kind like on sighting the player. Its leash still sends it home.
    pub(super) fn notice_attack(&mut self, i: usize, from: Vec2) {
        let e = &self.loaded.entities[i];
        let Some(Chase { alert, .. }) = chase_of(&e.behavior) else { return };
        if !e.hostile || e.companion.is_some() || self.game_over.is_some() {
            return;
        }
        let (was_hunting, spotted) = (e.ai.aggro > 0.0, e.ai.spotted);
        let walk = from.distance(e.body.pos) / e.body.speed.max(1.0);
        let e = &mut self.loaded.entities[i];
        e.ai.returning = false;
        e.ai.aggro = e.ai.aggro.max(AGGRO_MEMORY).max(walk * 1.5 + 1.0);
        e.ai.last_seen = from;
        e.ai.spotted = true;
        if !was_hunting {
            self.auto_emote(i, "surprise");
        }
        if !spotted && alert > 0.0 {
            self.alert_kind(i, from, alert);
        }
    }

    /// `Action::RushTo`: fighting character `i` runs to `to` (the player or a character) and
    /// follows it for [`RUSH_TIME`], fighting whoever it sees on the way (`chase`).
    pub(super) fn rush_to(&mut self, i: usize, to: Who) {
        if chase_of(&self.loaded.entities[i].behavior).is_none() {
            crate::say!(Events, at self.loaded.entities[i].said_as(), "Rush to: {} doesn't fight (no Chase behaviour)", self.loaded.entities[i].name);
            return;
        }
        if to == self.loaded.entities[i].who() {
            return;
        }
        let Some(goal) = self.body(to).map(|b| b.pos) else { return };
        let e = &mut self.loaded.entities[i];
        e.ai.returning = false;
        e.ai.rush = Some((to, RUSH_TIME));
        e.ai.last_seen = goal;
        e.ai.aggro = e.ai.aggro.max(0.5);
        self.auto_emote(i, "anger");
    }

    /// Character `i` noticed `target`: others of its kind within `tiles` come too.
    fn alert_kind(&mut self, i: usize, target: Vec2, tiles: f32) {
        let ts = self.ts();
        let pos = self.loaded.entities[i].body.pos;
        let near: Vec<usize> = (0..self.loaded.entities.len())
            .filter(|&j| {
                let o = &self.loaded.entities[j];
                j != i && o.active && self.kin(i, j) && o.companion.is_none() && o.ai.aggro <= 0.0 && !o.ai.returning && chase_of(&o.behavior).is_some() && o.body.pos.distance(pos) <= tiles * ts
            })
            .collect();
        for j in near {
            let o = &mut self.loaded.entities[j];
            o.ai.aggro = AGGRO_MEMORY;
            o.ai.last_seen = target;
            self.auto_emote(j, "surprise");
        }
    }

    /// The ally a badly hurt character `i` runs to: the nearest other hostile chaser within
    /// [`RALLY_RANGE`] that isn't fleeing itself nor fighting right at the threat.
    fn rally_point(&self, i: usize, pos: Vec2, threat: Vec2) -> Option<usize> {
        let ts = self.ts();
        let ents = &self.loaded.entities;
        (0..ents.len())
            .filter(|&j| {
                let o = &ents[j];
                j != i && o.active && self.kin(i, j) && o.companion.is_none() && !o.ai.harmless() && chase_of(&o.behavior).is_some() && self.hp_of(o) > 0 && o.body.pos.distance(pos) <= RALLY_RANGE * ts && o.body.pos.distance(threat) > 3.0 * ts
            })
            .min_by(|&a, &b| ents[a].body.pos.distance(pos).total_cmp(&ents[b].body.pos.distance(pos)))
    }

    /// Whether a hunter with its feet at `from` and its eye at `eye` sees `mid` over the feet `to` and may run straight there: no thin wall
    /// between either (one in the hunter's own tile hides nothing from [`Game::line_clear`]).
    fn runs_straight(&self, (from, eye): (Vec2, Vec2), (to, mid): (Vec2, Vec2)) -> bool {
        let up = vec2(0.0, crate::grid::FEET_INSET);
        let tiles: Vec<_> = std::iter::once(self.tile_of(from)).chain(crate::grid::line_tiles(from - up, to - up, self.ts())).collect();
        // (Nor a shut door in the hunter's own tile.)
        let door = || self.loaded.occupancy.has(tiles[0].0, tiles[0].1, super::occupancy::OCC_PROP) && self.shut_doors().iter().any(|(_, on)| on.contains(&tiles[0]));
        self.line_clear(eye, mid) && !door() && !tiles.windows(2).any(|w| self.loaded.occupancy.step_cut(w[0], w[1]))
    }

    /// Character `i` goes for `goal`, which something hides from it (a wall, a shut door, a tree): along the way round, or through a door
    /// it opens.
    fn go_round(&mut self, i: usize, goal: Vec2, dt: f32) -> Round {
        let ai = &mut self.loaded.entities[i].ai;
        if ai.no_way > 0.0 {
            ai.no_way -= dt;
            return Round::NoWay;
        }
        let mut walker = std::mem::take(&mut ai.walker);
        let tile = self.tile_of(goal);
        if walker.path.last().is_some_and(|t| *t != tile) {
            walker.path.clear();
        }
        let walked = self.walk_to_tile(self.loaded.entities[i].who(), tile, &mut walker, None, dt);
        let ai = &mut self.loaded.entities[i].ai;
        ai.walker = walker;
        match walked {
            Walk::Walking => Round::Walks,
            Walk::Unreachable => {
                ai.no_way = LOOK_AGAIN;
                Round::NoWay
            }
            Walk::Arrived | Walk::GaveUp => Round::Straight,
        }
    }

    /// Moves a `Chase` character; returns false when it isn't hunting (it wanders / patrols).
    pub(super) fn chase(&mut self, i: usize, dt: f32, look: &Look) -> bool {
        let ts = self.ts();
        let e = &self.loaded.entities[i];
        let Some(Chase { sight, leash, flee_below, keep_distance, group, alert }) = chase_of(&e.behavior) else { return false };
        // Its conditions: blinded it sees a tile, charmed it leaves the player alone, frightened
        // it runs from them.
        let effects = self.effects_of(e);
        let rules = (!effects.is_empty()).then(|| crate::srd::conditions::rules(effects));
        let sight = if rules.as_ref().is_some_and(|r| r.blinded) { sight.min(1.0) } else { sight };
        let (charmed, frightened) = rules.as_ref().map_or((false, false), |r| (r.charmed, r.frightened));
        if self.game_over.is_some() {
            self.loaded.entities[i].ai = Default::default();
            return false;
        }
        let e = &self.loaded.entities[i];
        let pos = e.body.pos;
        // Gave up: walk home first.
        if e.ai.returning {
            if self.walk_home(i, dt) {
                return true;
            }
            self.loaded.entities[i].ai = Default::default();
            return false;
        }
        if leash > 0.0 && pos.distance(e.home) > leash * ts {
            self.loaded.entities[i].ai = Ai { returning: true, ..Default::default() }.into();
            return self.walk_home(i, dt);
        }

        let eye = pos - vec2(0.0, e.body.hitbox.y / 2.0 + 2.0);
        // Noticed within sight; behind walls and trees only when closer than half of it. The
        // player and companions that can be hurt: it goes for the nearest it notices.
        let notices_within = |feet: Vec2, mid: Vec2, range: f32| {
            let d = feet.distance(pos);
            d <= range && (d <= range * 0.5 || self.line_clear(eye, mid))
        };
        let notices = |feet: Vec2, mid: Vec2| notices_within(feet, mid, sight * ts);
        let mut seen: Vec<(Who, Vec2, Vec2)> = Vec::new();
        let player_mid = self.player().pos - vec2(0.0, self.player().hitbox.y / 2.0);
        // The player and companions only when it is hostile to the player. The player is
        // noticed later while sneaking and in the dark (`stealth.rs`).
        if e.hostile && !charmed {
            if self.notices_hero(i, sight) {
                seen.push((Who::HERO, self.player().pos, player_mid));
            }
            let walked = self.walked();
            for &c in &look.party {
                let Some((feet, mid)) = self.companion_target(c) else { continue };
                let noticed = if Some(c) == walked { self.notices_one(i, sight, self.loaded.entities[c].who()) } else { notices(feet, mid) };
                if noticed {
                    seen.push((self.loaded.entities[c].who(), feet, mid));
                }
            }
        }
        // Characters of hostile factions: those that stood within its sight (and a step more)
        // when the frame began, looked at as they are now.
        if let Some(mine) = e.faction {
            let reach = (sight + 2.0) * ts;
            for &(j, theirs, stood) in &look.factioned {
                if j == i || stood.distance(pos) > reach || !self.factions.hostile(Some(mine), Some(theirs)) {
                    continue;
                }
                let Some((feet, mid)) = self.npc_foe(i, j) else { continue };
                if notices(feet, mid) {
                    seen.push((self.loaded.entities[j].who(), feet, mid));
                }
            }
        }
        let nearest = seen.into_iter().min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)));
        let sees = nearest.is_some();
        let (foe, target, target_mid) = nearest.map_or((None, self.player().pos, player_mid), |(f, t, m)| (Some(f), t, m));
        let to = target - pos;
        let dist = to.length();
        let hurt = frightened || (e.max_hp > 0 && flee_below > 0.0 && (self.hp_of(e) as f32) < flee_below * e.max_hp as f32);
        let ranged = e.fighter.weapon.as_ref().and_then(|w| w.ranged.as_ref()).map(|r| r.range * ts);
        // Sent somewhere (*Rush to*): where that one is now.
        let rush = self.loaded.entities[i].ai.rush.map(|(to, left)| {
            let goal = self.loaded.entities.who(to).filter(|o| o.active).map(|o| o.body.pos);
            (to, left, goal)
        });
        let e = &mut self.loaded.entities[i];
        let was_hunting = e.ai.aggro > 0.0;
        let was_fleeing = e.ai.fleeing;
        e.ai.target = foe;
        if sees {
            e.ai.aggro = AGGRO_MEMORY;
            e.ai.last_seen = target;
        } else {
            e.ai.aggro -= dt;
        }
        e.ai.rush = None;
        if let (false, Some((to, left, Some(goal)))) = (sees, rush) {
            // Running there until it sees a foe, arrives (next to a character; the hero it sees before) or gives up.
            let arrived = !to.is_hero() && pos.distance(goal) < 1.5 * ts;
            if left > dt && !arrived {
                e.ai.rush = Some((to, left - dt));
                e.ai.last_seen = goal;
                e.ai.aggro = e.ai.aggro.max(0.5);
            }
        }
        let hurt = hurt && !(group && e.ai.rallied);
        // Emotions (automatic): noticing someone, losing them, running away.
        // The first time it sees the target itself (alerted ones too), it alerts its kind.
        let ai = &mut self.loaded.entities[i].ai;
        let spotted = ai.spotted;
        ai.spotted |= sees;
        if sees && !spotted && alert > 0.0 {
            self.alert_kind(i, target, alert);
        }
        if sees && !was_hunting {
            self.auto_emote(i, "surprise");
        } else if !sees && was_hunting && self.loaded.entities[i].ai.aggro <= 0.0 {
            self.auto_emote(i, "confused");
        } else if hurt && !was_fleeing && (sees || was_hunting) {
            self.auto_emote(i, "fear");
        }
        // The player or a companion noticed (and it doesn't run): a fight starts.
        if foe.is_some_and(|f| self.in_party(f)) && !hurt && self.start_combat(false, true) {
            return true;
        }
        let e = &mut self.loaded.entities[i];
        if e.ai.aggro <= 0.0 {
            e.ai = Ai { walker: std::mem::take(&mut e.ai.walker), ..Default::default() }.into();
            return false;
        }
        // Badly hurt: run away from the player (seen or remembered); group fighters run to an
        // ally instead, catch their breath there and come back.
        e.ai.fleeing = hurt;
        if hurt {
            let from = if sees { target } else { e.ai.last_seen };
            let away = (pos - from).try_normalize().unwrap_or(vec2(0.0, 1.0));
            // Once it reached an ally, it catches its breath there (the ally may have left to fight).
            let resting = e.ai.regroup > 0.0;
            let ally = if group && !resting { self.rally_point(i, pos, from) } else { None };
            if resting || ally.is_some() {
                let d = ally.map_or(Vec2::ZERO, |a| self.loaded.entities[a].body.pos - pos);
                if let (Some(_), true) = (ally, d.length() > 1.5 * ts) {
                    let dir = (d.normalize() + away * 0.4).normalize_or_zero();
                    self.step_towards_dir(i, dir, dt, None);
                } else {
                    // Next to the ally: it tells it (whatever its kind) and keeps the threat in mind.
                    if let Some(ally) = ally {
                        let a = &mut self.loaded.entities[ally].ai;
                        if a.aggro <= 0.0 {
                            a.aggro = AGGRO_MEMORY;
                            a.last_seen = from;
                            self.auto_emote(ally, "surprise");
                        }
                    }
                    let e = &mut self.loaded.entities[i];
                    Self::hold(&mut e.body, -away);
                    e.ai.aggro = e.ai.aggro.max(AGGRO_MEMORY);
                    e.ai.last_seen = from;
                    e.ai.regroup += dt.max(1e-4);
                    if e.ai.regroup >= REGROUP {
                        e.ai.rallied = true;
                        e.ai.fleeing = false;
                        e.ai.regroup = 0.0;
                        self.auto_emote(i, "anger");
                    }
                }
                return true;
            }
            self.step_towards_dir(i, away, dt, None);
            return true;
        }
        if !sees {
            // Hunt: walk to where the player was seen last (or where it was sent); then give up.
            let goal = e.ai.last_seen;
            if pos.distance(goal) < ts * 0.3 {
                e.ai.aggro = 0.0;
                e.body.moving = false;
                return false;
            }
            // (No way to somewhere near that it doesn't see, behind a door it can't open: it stays.)
            let hidden = pos.distance(goal) <= sight * ts * 0.5 && !self.runs_straight((pos, eye), (goal, goal - vec2(0.0, self.player().hitbox.y / 2.0)));
            match if hidden { self.go_round(i, goal, dt) } else { Round::Straight } {
                Round::Walks => return true,
                Round::NoWay => {
                    Self::hold(&mut self.loaded.entities[i].body, goal - pos);
                    return true;
                }
                Round::Straight => {}
            }
            // Around trees and walls (A*, planned again when the goal moves to another tile); the
            // last stretch, and a goal it can't reach, straight.
            let tile = self.tile_of(goal);
            let mut walker = std::mem::take(&mut self.loaded.entities[i].ai.walker);
            if walker.path.last().is_some_and(|t| *t != tile) {
                walker.path.clear();
            }
            let walked = self.walk_to_tile(self.loaded.entities[i].who(), tile, &mut walker, None, dt);
            self.loaded.entities[i].ai.walker = walker;
            if walked == Walk::Walking {
                return true;
            }
            let mut dir = (goal - pos).normalize_or_zero();
            if group {
                dir = (dir + self.spread(i, pos)).normalize_or_zero();
            }
            self.step_towards_dir(i, dir, dt, None);
            return true;
        }
        let dir = to.try_normalize().unwrap_or(vec2(0.0, 1.0));
        // Shooters: hold position within range; with a kept distance, back off when too close.
        if let Some(range) = ranged {
            // No clear shot (a wall or a tall prop between): step sideways to find one, or go round.
            if dist <= range && !self.line_clear(eye, target_mid) {
                let side = vec2(-dir.y, dir.x);
                let (left, right) = (self.line_clear(eye + side * 1.5 * ts, target_mid), self.line_clear(eye - side * 1.5 * ts, target_mid));
                if !left && !right && self.go_round(i, target, dt) == Round::Walks {
                    return true;
                }
                let clear = |s: f32| if s > 0.0 { left } else { right };
                let e = &mut self.loaded.entities[i];
                if e.ai.orbit == 0.0 {
                    e.ai.orbit = if rand::gen_range(0, 2) == 0 { 1.0 } else { -1.0 };
                }
                let orbit = e.ai.orbit;
                let s = if !clear(orbit) && clear(-orbit) { -orbit } else { orbit };
                e.ai.orbit = s;
                // Sideways (on along the wall until a line opens); stuck: the other way.
                if self.step_dir(i, side * s, dt, Some(dir), 1.0) < 0.2 {
                    self.loaded.entities[i].ai.orbit = -s;
                }
                return true;
            }
            if keep_distance > 0.0 {
                let keep = keep_distance * ts;
                if dist < keep * 0.9 {
                    self.step_towards_dir(i, -dir, dt, Some(dir));
                    return true;
                }
                if dist <= range * 0.9 {
                    Self::hold(&mut self.loaded.entities[i].body, dir);
                    return true;
                }
            } else if dist < range * 0.6 {
                Self::hold(&mut self.loaded.entities[i].body, dir);
                return true;
            }
        }
        // Behind a wall, a shut door, a tree: round it, or through the door; without a way it stays where it is.
        if !self.runs_straight((pos, eye), (target, target_mid)) {
            match self.go_round(i, target, dt) {
                Round::Walks => return true,
                Round::NoWay => {
                    Self::hold(&mut self.loaded.entities[i].body, dir);
                    return true;
                }
                Round::Straight => {}
            }
        }
        // Next to its foe: it stands (the fight starts when the player is near).
        if dist < 1.2 * ts {
            Self::hold(&mut self.loaded.entities[i].body, dir);
            return true;
        }
        let dir = if group { (dir + self.spread(i, pos)).normalize_or_zero() } else { dir };
        self.step_towards_dir(i, dir, dt, None);
        true
    }

    /// Stands still facing `dir`.
    fn hold(body: &mut super::Body, dir: Vec2) {
        body.facing = Facing::from_vec(dir.x, dir.y).unwrap_or(body.facing);
        body.moving = false;
    }

    /// Moves character `i` along `dir` at its speed; when an obstacle stops most of that step it
    /// slides along it (the direction 45 or 90 degrees off that gets farthest along `dir`).
    /// `face`: look that way instead of where it walks (backing off while aiming).
    pub(super) fn step_towards_dir(&mut self, i: usize, dir: Vec2, dt: f32, face: Option<Vec2>) {
        self.step_dir(i, dir, dt, face, 1.0);
    }

    /// [`Self::step_towards_dir`] at `scale` of the character's speed; returns how much of the
    /// step it got along `dir` (1 = all of it, 0 = stuck).
    fn step_dir(&mut self, i: usize, dir: Vec2, dt: f32, face: Option<Vec2>, scale: f32) -> f32 {
        let e = &self.loaded.entities[i];
        let (body, uid) = (e.body.clone(), e.uid);
        let full = body.speed * dt * scale;
        let mut new_pos = self.try_move(&body, dir * full, Mover::itself(Who::of(uid)), false);
        let mut moved_dir = dir;
        if new_pos.distance(body.pos) < full * 0.5 {
            // Progress = how far a step gets along `dir` (sliding the wrong way scores below 0).
            let mut best = (new_pos - body.pos).dot(dir);
            for angle in [45.0f32, -45.0, 90.0, -90.0] {
                let d = Vec2::from_angle(angle.to_radians()).rotate(dir);
                let p = self.try_move(&body, d * full, Mover::itself(Who::of(uid)), false);
                let progress = (p - body.pos).dot(dir);
                if progress > best + 0.001 {
                    best = progress;
                    new_pos = p;
                    moved_dir = d;
                }
            }
        }
        let progress = if full > 0.0 { ((new_pos - body.pos).dot(dir) / full).max(0.0) } else { 1.0 };
        let e = &mut self.loaded.entities[i];
        let look = face.unwrap_or(moved_dir);
        e.body.facing = Facing::from_vec(look.x, look.y).unwrap_or(e.body.facing);
        e.body.moving = new_pos != e.body.pos;
        e.body.pos = new_pos;
        e.body.animate(dt);
        progress
    }

    /// Walks character `i` home the way patrols walk (round props and, when blocked, people);
    /// returns false once it is there, or once it gave up (this is home now).
    fn walk_home(&mut self, i: usize, dt: f32) -> bool {
        let e = &self.loaded.entities[i];
        let (pos, home) = (e.body.pos, e.home);
        if pos.distance(home) < 3.0 {
            self.loaded.entities[i].body.moving = false;
            return false;
        }
        let goal = self.tile_of(home);
        let mut walker = std::mem::take(&mut self.loaded.entities[i].ai.walker);
        // A way planned while hunting leads elsewhere.
        if walker.path.last().is_some_and(|t| *t != goal) {
            walker.path.clear();
        }
        let walked = if self.tile_of(pos) == goal {
            // On the home tile: the last step goes straight to the spot.
            let e = &self.loaded.entities[i];
            let step = (home - pos).clamp_length_max(e.body.speed * dt);
            let (body, uid) = (e.body.clone(), e.uid);
            let new_pos = self.try_move(&body, step, Mover::itself(Who::of(uid)), false);
            let e = &mut self.loaded.entities[i];
            e.body.facing = Facing::from_vec(step.x, step.y).unwrap_or(e.body.facing);
            e.body.moving = new_pos != pos;
            e.body.pos = new_pos;
            e.body.animate(dt);
            if new_pos.distance(pos) < 0.01 {
                if walker.blocked(dt) { Walk::GaveUp } else { Walk::Walking }
            } else {
                walker.moved();
                Walk::Walking
            }
        } else {
            self.walk_to_tile(self.loaded.entities[i].who(), goal, &mut walker, None, dt)
        };
        self.loaded.entities[i].ai.walker = walker;
        match walked {
            Walk::Walking | Walk::Arrived => true,
            Walk::Unreachable | Walk::GaveUp => {
                // Can't get home: this is home now.
                let e = &mut self.loaded.entities[i];
                e.home = e.body.pos;
                e.body.moving = false;
                false
            }
        }
    }

    /// A character's HP dropped from `before` (it is still alive): fires its *HP below %*
    /// triggers whose threshold was crossed.
    pub(super) fn hp_dropped(&mut self, i: usize, before: i32) {
        let e = &self.loaded.entities[i];
        if e.max_hp <= 0 || self.hp_of(e) <= 0 || self.hp_of(e) >= before {
            return;
        }
        let (from, to) = (before as f32 / e.max_hp as f32, self.hp_of(e) as f32 / e.max_hp as f32);
        let uid = e.uid;
        self.fire(crate::events::GameEvent::HpBelow { from, to }, super::Source::Entity(uid));
    }

    /// For `status()`: what the hunting characters are doing (`hunting` = searching or closing
    /// in, `regroup` = badly hurt, next to an ally).
    pub(super) fn ai_status(&self) -> Vec<String> {
        let ts = self.ts();
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.active && (e.ai.aggro > 0.0 || e.ai.returning || e.ai.fleeing)
            })
            .map(|i| {
                let e = &self.loaded.entities[i];
                let what = if e.ai.returning {
                    "returning"
                } else if e.ai.fleeing && e.ai.regroup > 0.0 {
                    "regroup"
                } else if e.ai.fleeing {
                    "fleeing"
                } else {
                    "hunting"
                };
                format!("{}:{what}@{},{}", e.def, (e.body.pos.x / ts).floor(), (e.body.pos.y / ts).floor())
            })
            .collect()
    }
}
