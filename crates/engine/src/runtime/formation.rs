//! The party walks in a formation (0.44, design points 10 and 12; the formations themselves are `crate::formation`).
//! While the whole party walks outside fights, everyone but the leader heads for its slot of the chosen formation,
//! turned to the way the leader walks (eight ways; it turns once the leader has walked about two tiles in the new way,
//! and standing still keeps it). The order is the party's: the leader in front (slot 0), then the hero unless it leads,
//! then the members in the order they joined, then summoned creatures.
//!
//! Narrow places: a slot is used only when it is free and the straight way to it from the leader is (no wall, no
//! thin wall, no corner cut); from the first character in the order whose slot isn't, everyone behind it files in
//! along the leader's trail (the tiles it walked last, the k-th one back for the k-th in the order) and spreads into the
//! formation again once there is room. A follower that finds no way to its slot trails for a while too. Party members
//! walk through one another and through the hero (`Walker::through_hero`), so nobody blocks the leader's way back
//! through a one-tile passage.
//!
//! A member who leads (`WorldState::leader`) is the one the keys and clicks move while the whole party walks
//! ([`Game::walked`]: its zones, traps and map exits count, the camera is on it) and the hero follows in its slot by
//! [`Game::hero_walk_to_tile`]. Fights start where everyone stands; nothing is moved into the formation then or after.

use std::collections::VecDeque;

use gfx::prelude::*;

use super::input::{self, Act};
use super::occupancy::OCC_PROP;
use super::patrol::{Walk, Walker};
use super::walking::Walking;
use super::{Game, Mover};
use crate::entity::Facing;
use crate::formation as form;
use crate::lang::tr_ui;
use crate::path::TilePos;

/// The leader's last tiles kept for filing in.
const TRAIL: usize = 32;
/// Tiles the leader walks before its way is judged again (twice the same new way turns the formation).
const TURN_STEP: f32 = 1.0;
/// Seconds a follower that found no way to its slot files in along the trail.
const TRAIL_FOR: f32 = 2.0;
/// Seconds before a follower that found no way searches again.
const RETRY_AFTER: f32 = 1.0;
/// Farther than this (tiles) from the leader: placed in the formation at once (after a teleport).
pub(super) const CATCH_UP: f32 = 14.0;
/// How far from anyone standing there a member is put when the party is placed (tiles).
const APART: f32 = 0.75;

/// Where a follower is in the formation (`status`'s `formation=`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Place {
    /// On its slot's tile.
    #[default]
    In,
    /// On its way to its slot.
    Going,
    /// Filing in along the leader's trail.
    Trail,
    /// It found no way (it waits a moment before looking again).
    Blocked,
}

impl Place {
    fn id(self) -> &'static str {
        match self {
            Place::In => "in",
            Place::Going => "going",
            Place::Trail => "trail",
            Place::Blocked => "blocked",
        }
    }
}

/// The hero following a member who leads.
#[derive(Clone, Debug, Default)]
struct HeroFollow {
    walker: Walker,
    goal: Option<TilePos>,
    retry: f32,
    trail_for: f32,
    place: Place,
}

/// The formation as the party walks it (not saved: it is formed again on every map).
#[derive(Clone, Debug, Default)]
pub(super) struct FormationRt {
    /// The way the leader walks (each part -1, 0 or 1); (0, 0) until it is known.
    heading: (i32, i32),
    /// A new way seen once (twice in a row turns the formation).
    pending: Option<(i32, i32)>,
    /// Where the leader stood when its way was last judged.
    anchor: Option<Vec2>,
    /// The leader's last tiles, the newest last.
    trail: VecDeque<TilePos>,
    /// Who led last frame (`None` = not yet seen; the runtime uid of a member, `Some(None)` = the hero).
    leader: Option<Option<u32>>,
    /// This frame's order: the leader first; `None` = the hero, else an entity index.
    order: Vec<Option<usize>>,
    /// From this place in the order on, everyone files in along the trail.
    trail_from: usize,
    hero: HeroFollow,
}

impl Game {
    /// The member who leads while the whole party walks outside fights (its entity index): it walks in front, by the
    /// keys and the clicks. None while the hero leads, one of the party walks alone, or the leader can't walk.
    pub(super) fn leading_member(&self) -> Option<usize> {
        if self.walking != Walking::Party || self.fight.is_some() || self.world.leader.is_empty() {
            return None;
        }
        let uid = self.leader_uid()?;
        let i = self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())?;
        self.walkable(i).then_some(i)
    }

    /// Whether member `i` walks with the party (not down, not told to stay, here).
    fn follows(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.active && e.companion.as_ref().is_some_and(|l| l.down.is_none() && l.post.is_none())
    }

    /// The party's walking order now: the leader, the hero unless it leads, the members as they joined, the summoned.
    fn party_order(&self) -> Vec<Option<usize>> {
        let mut out = self.party_order_led(self.walked());
        for i in 0..self.loaded.entities.len() {
            if self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.map.is_empty()) && self.follows(i) && out[0] != Some(i) {
                out.push(Some(i));
            }
        }
        out
    }

    /// The party's members in the walking order with `lead` in front (`None` = the hero): the hero unless it leads, then
    /// the members who walk with the party as they joined; no summoned creatures (the formation window's order).
    pub(super) fn party_order_led(&self, lead: Option<usize>) -> Vec<Option<usize>> {
        let mut out = vec![lead];
        if lead.is_some() {
            out.push(None);
        }
        let find = |c: &crate::state::Companion| self.loaded.entities.iter().position(|e| e.active && e.companion.as_ref().is_some_and(|l| l.map == c.map && l.uid == c.uid));
        for c in &self.world.companions {
            if let Some(i) = find(c).filter(|&i| Some(i) != lead && self.follows(i)) {
                out.push(Some(i));
            }
        }
        out
    }

    /// Member `i`'s place in this frame's order.
    pub(super) fn formation_place(&self, i: usize) -> Option<usize> {
        self.formation.order.iter().position(|w| *w == Some(i))
    }

    /// The way the party walks: its heading, else the leader's facing.
    fn party_heading(&self) -> (i32, i32) {
        if self.formation.heading != (0, 0) {
            return self.formation.heading;
        }
        let (x, y) = self.walked_body().facing.dir();
        (x as i32, y as i32)
    }

    /// The tile of slot `k` (its place in the order) with the leader where it stands now.
    fn slot_tile(&self, k: usize) -> TilePos {
        let lead = self.tile_of(self.walked_body().pos);
        let n = self.formation.order.len().max(k + 1);
        let place = self.world.formation.places(n).get(k).copied().unwrap_or([0, k as i32]);
        let (dx, dy) = form::turned(place, self.party_heading());
        (lead.0 + dx, lead.1 + dy)
    }

    /// A tile nobody may stand on to keep a slot (a wall, a ladder, a drop, a prop).
    fn slot_blocked(&self, t: TilePos) -> bool {
        !self.loaded.map.in_bounds(t.0, t.1) || self.tile_blocks_npc(t.0, t.1) || self.loaded.occupancy.has(t.0, t.1, OCC_PROP)
    }

    /// Whether slot tile `to` can be stood on and the straight way to it from the leader's tile `from` is open (no
    /// wall, no thin wall, no corner cut on a diagonal step).
    fn slot_open(&self, from: TilePos, to: TilePos) -> bool {
        if self.slot_blocked(to) {
            return false;
        }
        let occ = &self.loaded.occupancy;
        let mut a = from;
        for b in tile_line(from, to) {
            if self.slot_blocked(b) || occ.step_cut(a, b) {
                return false;
            }
            if a.0 != b.0 && a.1 != b.1 {
                let (c1, c2) = ((b.0, a.1), (a.0, b.1));
                if self.slot_blocked(c1) || self.slot_blocked(c2) || occ.step_cut(a, c1) || occ.step_cut(c1, b) || occ.step_cut(a, c2) || occ.step_cut(c2, b) {
                    return false;
                }
            }
            a = b;
        }
        true
    }

    /// Where the `k`-th of the order heads now, and whether it files in along the trail: its slot, else the tile the
    /// leader stood on `k` steps ago, else (no trail yet) behind or beside the leader.
    pub(super) fn follow_goal(&self, k: usize) -> (TilePos, bool) {
        let slot = self.slot_tile(k);
        if k < self.formation.trail_from {
            return (slot, false);
        }
        let trail = &self.formation.trail;
        if trail.len() > k {
            return (trail[trail.len() - 1 - k], true);
        }
        (self.beside_leader(k), true)
    }

    /// Behind the leader (k tiles back), else beside it: where the `k`-th goes without a slot or a trail.
    fn beside_leader(&self, k: usize) -> TilePos {
        let here = self.tile_of(self.walked_body().pos);
        let (fx, fy) = self.party_heading();
        let back = (-fx, -fy);
        let side = (-back.1, back.0);
        let n = k as i32;
        let tries = [
            (here.0 + back.0 * n, here.1 + back.1 * n),
            (here.0 + back.0 * n + side.0, here.1 + back.1 * n + side.1),
            (here.0 + back.0 * n - side.0, here.1 + back.1 * n - side.1),
            (here.0 + side.0 * n, here.1 + side.1 * n),
            (here.0 - side.0 * n, here.1 - side.1 * n),
        ];
        tries.into_iter().find(|t| !self.slot_blocked(*t)).unwrap_or(here)
    }

    /// Where the `k`-th of the order is put when the party is placed (arriving on a map, after a fall): its slot where
    /// that is free and open, else behind or beside the leader.
    fn place_tile(&self, k: usize) -> TilePos {
        let lead = self.tile_of(self.walked_body().pos);
        let slot = self.slot_tile(k);
        if self.slot_open(lead, slot) {
            slot
        } else {
            self.beside_leader(k)
        }
    }

    /// The formation starts afresh behind the leader: its heading from the leader's facing, a trail of its tile alone.
    fn reform(&mut self) {
        let lead = self.walked();
        let pos = self.walked_body().pos;
        let (x, y) = self.walked_body().facing.dir();
        let t = self.tile_of(pos);
        let leader = lead.map(|i| self.loaded.entities[i].uid);
        let order = self.party_order();
        let f = &mut self.formation;
        f.heading = (x as i32, y as i32);
        f.pending = None;
        f.anchor = Some(pos);
        f.trail = VecDeque::from([t]);
        f.leader = Some(leader);
        f.hero = HeroFollow::default();
        f.trail_from = order.len();
        f.order = order;
    }

    /// Puts the party in formation where it is free (arriving on a map, landing after a fall): a member who leads
    /// stands where the hero arrived and the hero takes its slot; members told to stay and those down stay where they
    /// are.
    pub(super) fn place_party(&mut self) {
        if let Some(li) = self.leading_member() {
            let (at, facing) = (self.player().pos, self.player().facing);
            let (body, uid) = (self.loaded.entities[li].body.clone(), self.loaded.entities[li].uid);
            let spot = self.free_spot(&body, at, Mover::walked(crate::character::Who::of(uid)));
            let e = &mut self.loaded.entities[li];
            (e.body.pos, e.body.facing, e.body.moving, e.home) = (spot, facing, false, spot);
            self.forget_follow(li);
            self.occupy(li);
            self.zones_inside = self.zones_at(spot);
        }
        self.reform();
        let order = self.formation.order.clone();
        for (k, who) in order.into_iter().enumerate().skip(1) {
            match who {
                Some(i) => self.place_member(i, k),
                None => self.place_hero(k),
            }
        }
    }

    /// The free spot nearest tile `goal` for the `k`-th of the order where nobody stands already: hitboxes are small (a
    /// cat's more so), so feet that only just clear another's still stand in their figure. (The party behind the `k`-th is
    /// still to be placed and doesn't count.) A crowded room: any free spot.
    fn spot_apart(&self, k: usize, goal: TilePos, body: &super::Body, mover: Mover) -> Vec2 {
        let ts = self.ts();
        let order = &self.formation.order;
        let hero = order.iter().position(|w| w.is_none()).is_some_and(|h| h < k);
        let others: Vec<Vec2> = self
            .loaded
            .entities
            .iter()
            .enumerate()
            .filter(|(j, e)| e.active && e.kind == crate::entity::EntityKind::Character && !e.away && !order.iter().skip(k).any(|w| *w == Some(*j)))
            .map(|(_, e)| e.body.pos)
            .chain(hero.then_some(self.player().pos))
            .collect();
        let at = self.tile_spot(goal);
        let fits = |p: Vec2| others.iter().all(|o| o.distance(p) >= APART * ts) && !self.rect_blocked(body.rect_at(p), mover, false);
        // (Up to four tiles off, and not on the other side of a wall.)
        for r in 0..=4i32 {
            let ring = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx.abs().max(dy.abs()) == r);
            let spots = ring.map(|(dx, dy)| (goal.0 + dx, goal.1 + dy)).filter(|t| fits(self.tile_spot(*t)) && self.slot_open(goal, *t));
            if let Some(t) = spots.min_by_key(|t| (t.0 - goal.0).pow(2) + (t.1 - goal.1).pow(2)) {
                return self.tile_spot(t);
            }
        }
        self.free_spot(body, at, mover)
    }

    /// Member `i` onto the free spot nearest the tile of the `k`-th of the order.
    fn place_member(&mut self, i: usize, k: usize) {
        let goal = self.place_tile(k);
        let (body, uid) = (self.loaded.entities[i].body.clone(), self.loaded.entities[i].uid);
        let spot = self.spot_apart(k, goal, &body, Mover::itself(crate::character::Who::of(uid)));
        let facing = self.walked_body().facing;
        let e = &mut self.loaded.entities[i];
        (e.body.pos, e.body.facing, e.body.moving, e.home) = (spot, facing, false, spot);
        self.forget_follow(i);
        self.occupy(i);
    }

    /// The hero (following a member who leads) onto the free spot nearest the `k`-th tile of the order.
    fn place_hero(&mut self, k: usize) {
        let goal = self.place_tile(k);
        self.player_mut().pos = self.spot_apart(k, goal, self.player(), Mover::HERO);
        self.player_mut().facing = self.walked_body().facing;
        self.player_mut().moving = false;
        self.formation.hero = HeroFollow::default();
    }

    /// Member `i` caught up with the party at once (it was far behind: a teleport).
    pub(super) fn catch_up_member(&mut self, i: usize) {
        if let Some(k) = self.formation_place(i) {
            self.place_member(i, k);
        }
    }

    /// Once a frame after the walked one moved, outside fights: a new leader re-forms the party; the leader's trail and
    /// heading; the order and who files in; the hero follows a member who leads.
    pub(super) fn update_formation(&mut self, dt: f32, frozen: bool) {
        if self.fight.is_some() || self.on_title() {
            return;
        }
        let lead = self.walked().map(|i| self.loaded.entities[i].uid);
        if self.formation.leader != Some(lead) {
            let first = self.formation.leader.is_none();
            self.reform();
            if !first {
                for i in 0..self.loaded.entities.len() {
                    self.forget_follow(i);
                }
                if self.walking == Walking::Party {
                    self.zones_inside = self.zones_at(self.walked_body().pos);
                }
            }
        }
        let ts = self.ts();
        let pos = self.walked_body().pos;
        let t = self.tile_of(pos);
        let f = &mut self.formation;
        // (A jump of more than a step, a teleport: the trail starts again there.)
        if let Some(last) = f.trail.back().copied() {
            if (last.0 - t.0).abs().max((last.1 - t.1).abs()) > 2 {
                f.trail.clear();
            }
        }
        if f.trail.back() != Some(&t) {
            f.trail.push_back(t);
            while f.trail.len() > TRAIL {
                f.trail.pop_front();
            }
        }
        match f.anchor {
            Some(a) if a.distance(pos) > 3.0 * ts => f.anchor = Some(pos),
            Some(a) if a.distance(pos) >= TURN_STEP * ts => {
                let d = pos - a;
                if let Some(h) = form::heading_of(d.x, d.y) {
                    if h == f.heading {
                        f.pending = None;
                    } else if f.pending == Some(h) {
                        f.heading = h;
                        f.pending = None;
                    } else {
                        f.pending = Some(h);
                    }
                }
                f.anchor = Some(pos);
            }
            Some(_) => {}
            None => f.anchor = Some(pos),
        }
        self.formation.order = self.party_order();
        // From the first in the order whose slot is out of reach (or who found no way to it) on, the party files in.
        let n = self.formation.order.len();
        let mut from = n;
        for k in 1..n {
            let forced = match self.formation.order[k] {
                Some(i) => self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.trail_for > 0.0),
                None => self.formation.hero.trail_for > 0.0,
            };
            if forced || !self.slot_open(t, self.slot_tile(k)) {
                from = k;
                break;
            }
        }
        self.formation.trail_from = from;
        if lead.is_some() && self.walking == Walking::Party && !frozen {
            self.hero_follow(dt);
        }
    }

    /// The hero follows the member who leads, to its slot or along the trail (as members do: `companion_step`).
    fn hero_follow(&mut self, dt: f32) {
        if self.seat.is_some() || self.hero_jumping() || self.player().move_target.is_some() || self.world.in_chasm.is_some() || self.player_stunned() {
            return;
        }
        let Some(k) = self.formation.order.iter().position(|w| w.is_none()) else { return };
        let ts = self.ts();
        let lead = self.walked_body().pos;
        if self.player().pos.distance(lead) > CATCH_UP * ts {
            self.place_hero(k);
            return;
        }
        let h = &mut self.formation.hero;
        h.trail_for = (h.trail_for - dt).max(0.0);
        if h.retry > 0.0 {
            h.retry -= dt;
            h.place = Place::Blocked;
            self.player_mut().moving = false;
            return;
        }
        let (goal, trailing) = self.follow_goal(k);
        let h = &mut self.formation.hero;
        if h.goal != Some(goal) {
            h.goal = Some(goal);
            h.walker = Walker::default();
        }
        let mut walker = std::mem::take(&mut h.walker);
        let far = self.player().pos.distance(self.tile_spot(goal)) > 2.0 * ts;
        let speed = self.player().speed * self.speed_factor() * if far { 1.5 } else { 1.0 };
        let walked = self.hero_walk_to_tile(goal, &mut walker, speed, dt);
        let still = !self.walked_body().moving;
        let heading = self.party_heading();
        let h = &mut self.formation.hero;
        h.walker = walker;
        h.place = if trailing { Place::Trail } else { Place::Going };
        match walked {
            Walk::Walking => {}
            Walk::Arrived => {
                h.goal = None;
                if !trailing {
                    h.place = Place::In;
                }
                if still {
                    self.player_mut().facing = Facing::from_vec(heading.0 as f32, heading.1 as f32).unwrap_or(self.player().facing);
                }
            }
            Walk::Unreachable | Walk::GaveUp => {
                h.goal = None;
                h.retry = RETRY_AFTER;
                h.place = Place::Blocked;
                if !trailing {
                    h.trail_for = TRAIL_FOR;
                }
            }
        }
    }

    /// Member `i` walks with the party (`companion_step`, once it is clear it follows): to its slot or along the trail,
    /// at `speed` (its own pace; faster when it is far off).
    pub(super) fn member_follow(&mut self, i: usize, speed: f32, dt: f32) {
        let ts = self.ts();
        let Some(k) = self.formation_place(i) else {
            self.loaded.entities[i].body.moving = false;
            return;
        };
        if let Some(l) = self.loaded.entities[i].companion.as_mut() {
            l.trail_for = (l.trail_for - dt).max(0.0);
        }
        let (goal, trailing) = self.follow_goal(k);
        let far = self.loaded.entities[i].body.pos.distance(self.tile_spot(goal)) > 2.0 * ts;
        let speed = speed * if far { 1.5 } else { 1.0 };
        let still = !self.walked_body().moving;
        let heading = self.party_heading();
        let Some(l) = self.loaded.entities[i].companion.as_mut() else { return };
        if l.goal != Some(goal) {
            l.goal = Some(goal);
            l.walker = Walker::default();
        }
        let mut walker = std::mem::take(&mut l.walker);
        walker.through_hero = true;
        let walked = self.walk_to_tile(i, goal, &mut walker, speed, dt);
        let e = &mut self.loaded.entities[i];
        let Some(l) = e.companion.as_mut() else { return };
        l.walker = walker;
        l.place = if trailing { Place::Trail } else { Place::Going };
        match walked {
            Walk::Walking => {}
            Walk::Arrived => {
                // (There: it plans again when the goal moves.)
                l.goal = None;
                if !trailing {
                    l.place = Place::In;
                }
                if still {
                    e.body.facing = Facing::from_vec(heading.0 as f32, heading.1 as f32).unwrap_or(e.body.facing);
                }
            }
            Walk::Unreachable | Walk::GaveUp => {
                // No way: wait a moment, and file in along the trail for a while.
                l.goal = None;
                l.retry = RETRY_AFTER;
                l.place = Place::Blocked;
                if !trailing {
                    l.trail_for = TRAIL_FOR;
                }
            }
        }
    }

    /// The key that steps to the next formation (outside fights), said in a toast. True = it was pressed.
    pub(super) fn update_formation_key(&mut self, allowed: bool) -> bool {
        if !allowed || self.fight.is_some() || !input::act_pressed(Act::NextFormation) {
            return false;
        }
        let now = form::IDS.iter().position(|i| *i == self.world.formation.id()).unwrap_or(0);
        let next = form::IDS[(now + 1) % form::IDS.len()];
        self.world.formation.chosen = next.to_string();
        self.ui.toast(tr_ui("Formation: {}").replacen("{}", &tr_ui(form::label(next)), 1));
        true
    }

    /// `formation=` for status: the chosen one and its heading, then each of the order:
    /// `NAME#K@X,Y=lead|in|going|trail|blocked|wait` (its place in the order, its slot's tile, where it is; `wait`
    /// while one of the party walks alone).
    pub(super) fn formation_status(&self) -> String {
        let mut out = format!("{}:{}", self.world.formation.id(), form::heading_name(self.party_heading()));
        let alone = self.walking_alone();
        for (k, who) in self.formation.order.iter().enumerate() {
            let (name, place) = match who {
                None => ("player".to_string(), self.formation.hero.place),
                Some(i) => {
                    let Some(e) = self.loaded.entities.get(*i) else { continue };
                    let name = if e.name.is_empty() { e.def.clone() } else { e.name.clone() };
                    let held = e.companion.as_ref().map_or(Place::In, |l| if l.retry > 0.0 { Place::Blocked } else { l.place });
                    (name, held)
                }
            };
            let state = if k == 0 {
                "lead"
            } else if alone {
                "wait"
            } else {
                place.id()
            };
            let t = self.slot_tile(k);
            out.push_str(&format!(";{}#{k}@{},{}={state}", name.replace(' ', "_"), t.0, t.1));
        }
        out
    }
}

/// The tiles a straight line from `a` to `b` steps through after `a` (eight ways, `b` last).
fn tile_line(a: TilePos, b: TilePos) -> Vec<TilePos> {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut x, mut y, mut err) = (a.0, a.1, dx + dy);
    let mut out = Vec::new();
    while (x, y) != b && out.len() < 64 {
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        out.push((x, y));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_of_tiles_ends_at_its_end() {
        assert_eq!(super::tile_line((0, 0), (3, 0)), vec![(1, 0), (2, 0), (3, 0)]);
        assert_eq!(super::tile_line((0, 0), (-2, -2)), vec![(-1, -1), (-2, -2)]);
        assert_eq!(super::tile_line((5, 5), (5, 5)), Vec::<(i32, i32)>::new());
        assert_eq!(super::tile_line((0, 0), (1, 3)).last(), Some(&(1, 3)));
    }
}
