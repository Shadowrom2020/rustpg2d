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
//! A member who leads (`WorldState.party.leader`) is the one the keys and clicks move while the whole party walks
//! ([`Game::walked`]: its zones, traps and map exits count, the camera is on it) and the hero follows in its slot by
//! [`Game::follow`], as a member does. Fights start where everyone stands; nothing is moved into the formation then or after.

use std::collections::VecDeque;

use gfx::prelude::*;

use super::input::{self, Act};
use super::occupancy::OCC_PROP;
use super::patrol::{Walk, Walker};
use super::walking::Walking;
use super::who::Who;
use super::{Game, Mover, RtEntity};
use crate::entity::Facing;
use crate::formation as form;
use crate::lang::tr_ui;
use crate::path::TilePos;
use crate::state::WorldState;

/// The leader's last tiles kept for filing in.
const TRAIL: usize = 32;
/// Tiles the leader walks before its way is judged again (twice the same new way turns the formation).
const TURN_STEP: f32 = 1.0;
/// Seconds a follower that found no way to its slot files in along the trail.
const TRAIL_FOR: f32 = 2.0;
/// Seconds before a follower that found no way searches again.
pub(super) const RETRY_AFTER: f32 = 1.0;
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

/// How somebody follows the party's leader: a member, or the hero while a member leads (`RtEntity::follow`).
#[derive(Clone, Debug, Default)]
pub(super) struct Following {
    pub walker: Walker,
    pub goal: Option<TilePos>,
    /// Seconds before it plans a way again after finding none.
    pub retry: f32,
    /// Seconds it still files in along the leader's trail (it found no way to its slot).
    pub trail_for: f32,
    /// Where it is in the formation (`formation=`).
    pub place: Place,
}

super::entity::rare!(Following);

impl Following {
    /// Forgets the way it was following (another one of the party is walked now, or the party re-forms).
    pub(super) fn forget(&mut self) {
        *self = Following { place: self.place, ..Default::default() };
    }

    /// The way to `goal`, planned afresh when it is another one than before.
    pub(super) fn heading_for(&mut self, goal: TilePos) -> Walker {
        if self.goal != Some(goal) {
            self.goal = Some(goal);
            self.walker = Walker::default();
        }
        std::mem::take(&mut self.walker)
    }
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
    /// Who led last frame (`None` = not yet seen).
    leader: Option<Who>,
    /// This frame's order: the leader first.
    order: Vec<Who>,
    /// From this place in the order on, everyone files in along the trail.
    trail_from: usize,
}

impl Game {
    /// The member who leads while the whole party walks outside fights (its entity index): it walks in front, by the
    /// keys and the clicks. None while the hero leads, one of the party walks alone, or the leader can't walk.
    pub(super) fn leading_member(&self) -> Option<usize> {
        if self.party.walking != Walking::Party || self.fight.is_some() || self.world.party.leader.is_empty() {
            return None;
        }
        let uid = self.leader_uid()?;
        let i = self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())?;
        self.walkable(i).then_some(i)
    }

    /// The party's walking order now: the leader, the hero unless it leads, the members as they joined, the summoned.
    fn party_order(&self) -> Vec<Who> {
        let mut out = self.party_order_led(self.walked_who());
        for e in &self.loaded.entities {
            if e.companion.as_ref().is_some_and(|l| l.map.is_empty()) && follows(&self.world, e) && out[0] != e.who() {
                out.push(e.who());
            }
        }
        out
    }

    /// The party's members in the walking order with `lead` in front: the hero unless it leads, then
    /// the members who walk with the party as they joined; no summoned creatures (the formation window's order).
    pub(super) fn party_order_led(&self, lead: Who) -> Vec<Who> {
        let mut out = vec![lead];
        if !lead.is_hero() {
            out.push(Who::HERO);
        }
        let find = |c: &crate::state::Companion| self.loaded.entities.iter().find(|e| e.active && e.companion.as_ref().is_some_and(|l| l.map == c.map && l.uid == c.uid));
        out.extend(self.world.party.members.iter().filter_map(find).filter(|e| e.who() != lead && follows(&self.world, e)).map(|e| e.who()));
        out
    }

    /// `who`'s place in this frame's order.
    fn formation_place(&self, who: Who) -> Option<usize> {
        self.party.formation.order.iter().position(|w| *w == who)
    }

    /// The way the party walks: its heading, else the leader's facing.
    fn party_heading(&self) -> (i32, i32) {
        if self.party.formation.heading != (0, 0) {
            return self.party.formation.heading;
        }
        let (x, y) = self.walked_body().facing.dir();
        (x as i32, y as i32)
    }

    /// The tile of slot `k` (its place in the order) with the leader where it stands now.
    fn slot_tile(&self, k: usize) -> TilePos {
        let lead = self.tile_of(self.walked_body().pos);
        let n = self.party.formation.order.len().max(k + 1);
        let place = self.world.party.formation.places(n).get(k).copied().unwrap_or([0, k as i32]);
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
        if k < self.party.formation.trail_from {
            return (slot, false);
        }
        let trail = &self.party.formation.trail;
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
        let leader = self.walked_who();
        let pos = self.walked_body().pos;
        let (x, y) = self.walked_body().facing.dir();
        let t = self.tile_of(pos);
        let order = self.party_order();
        let f = &mut self.party.formation;
        f.heading = (x as i32, y as i32);
        f.pending = None;
        f.anchor = Some(pos);
        f.trail = VecDeque::from([t]);
        f.leader = Some(leader);
        f.trail_from = order.len();
        f.order = order;
        self.loaded.entities.hero.follow = Default::default();
    }

    /// Puts the party in formation where it is free (arriving on a map, landing after a fall): a member who leads
    /// stands where the hero arrived and the hero takes its slot; members told to stay and those down stay where they
    /// are.
    pub(super) fn place_party(&mut self) {
        if let Some(li) = self.leading_member() {
            let (at, facing) = (self.player().pos, self.player().facing);
            let leader = &self.loaded.entities[li];
            let spot = self.free_spot(&leader.body, at, Mover::walked(leader.who()));
            let e = &mut self.loaded.entities[li];
            (e.body.pos, e.body.facing, e.body.moving, e.home) = (spot, facing, false, spot);
            e.follow.forget();
            self.occupy(li);
        }
        self.reform();
        let order = self.party.formation.order.clone();
        for (k, who) in order.into_iter().enumerate().skip(1) {
            self.place_in_party(who, k);
        }
    }

    /// The free spot nearest tile `goal` for the `k`-th of the order where nobody stands already: hitboxes are small (a
    /// cat's more so), so feet that only just clear another's still stand in their figure. (The party behind the `k`-th is
    /// still to be placed and doesn't count.) A crowded room: any free spot.
    fn spot_apart(&self, k: usize, goal: TilePos, body: &super::Body, mover: Mover) -> Vec2 {
        let ts = self.ts();
        let order = &self.party.formation.order;
        let others: Vec<Vec2> = self
            .loaded
            .entities
            .everyone()
            .filter(|e| e.active && e.kind == crate::entity::EntityKind::Character && !e.away && !order.iter().skip(k).any(|w| *w == e.who()))
            .map(|e| e.body.pos)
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

    /// `who` onto the free spot nearest the tile of the `k`-th of the order.
    fn place_in_party(&mut self, who: Who, k: usize) {
        let goal = self.place_tile(k);
        let Some(body) = self.body(who) else { return };
        let spot = self.spot_apart(k, goal, body, following(who));
        let facing = self.walked_body().facing;
        let Some(e) = self.loaded.entities.who_mut(who) else { return };
        (e.body.pos, e.body.facing, e.body.moving, e.home) = (spot, facing, false, spot);
        e.follow.forget();
        if let Some(i) = self.who_index(who) {
            self.occupy(i);
        }
    }

    /// `who` caught up with the party at once (it was far behind: a teleport).
    pub(super) fn catch_up(&mut self, who: Who) {
        if let Some(k) = self.formation_place(who) {
            self.place_in_party(who, k);
        }
    }

    /// Once a frame after the walked one moved, outside fights: a new leader re-forms the party; the leader's trail and
    /// heading; the order and who files in; the hero follows a member who leads.
    pub(super) fn update_formation(&mut self, dt: f32, frozen: bool) {
        if self.fight.is_some() || self.on_title() {
            return;
        }
        let lead = self.walked_who();
        if self.party.formation.leader != Some(lead) {
            let first = self.party.formation.leader.is_none();
            self.reform();
            if !first {
                self.loaded.entities.iter_mut().filter_map(|e| e.follow.get_mut()).for_each(Following::forget);
                if self.party.walking == Walking::Party {
                    self.events.zones_inside = self.zones_at(self.walked_body().pos);
                }
            }
        }
        let ts = self.ts();
        let pos = self.walked_body().pos;
        let t = self.tile_of(pos);
        let f = &mut self.party.formation;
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
        self.party.formation.order = self.party_order();
        // From the first in the order whose slot is out of reach (or who found no way to it) on, the party files in.
        let n = self.party.formation.order.len();
        let mut from = n;
        for k in 1..n {
            let forced = self.loaded.entities.who(self.party.formation.order[k]).is_some_and(|e| e.follow.trail_for > 0.0);
            if forced || !self.slot_open(t, self.slot_tile(k)) {
                from = k;
                break;
            }
        }
        self.party.formation.trail_from = from;
        if !lead.is_hero() && self.party.walking == Walking::Party && !frozen {
            self.hero_follow(dt);
        }
    }

    /// The hero follows the member who leads, to its slot or along the trail (as members do: `companion_step`).
    fn hero_follow(&mut self, dt: f32) {
        if self.furniture.seat.is_some() || self.hero_jumping() || self.player().move_target.is_some() || self.world.place.in_chasm.is_some() || self.player_stunned() {
            return;
        }
        // (Held where it is by a spell: it stays behind.)
        if self.boon_pace(Who::HERO, 30) <= 0.0 {
            self.player_mut().moving = false;
            return;
        }
        let ts = self.ts();
        if self.player().pos.distance(self.walked_body().pos) > CATCH_UP * ts {
            self.catch_up(Who::HERO);
            return;
        }
        if !self.waits_to_follow(Who::HERO, dt) {
            self.follow(Who::HERO, self.player().speed * self.speed_factor(), dt);
        }
    }

    /// `who` found no way a moment ago: it stands and waits before searching again.
    pub(super) fn waits_to_follow(&mut self, who: Who, dt: f32) -> bool {
        let Some(e) = self.loaded.entities.who_mut(who).filter(|e| e.follow.retry > 0.0) else { return false };
        e.follow.retry -= dt;
        e.follow.trail_for = (e.follow.trail_for - dt).max(0.0);
        e.body.moving = false;
        true
    }

    /// `who` walks with the party (`companion_step` once it is clear it follows; the hero while a member leads): to its
    /// slot or along the trail, at `speed` (its own pace; faster when it is far off).
    pub(super) fn follow(&mut self, who: Who, speed: f32, dt: f32) {
        let ts = self.ts();
        let place = self.formation_place(who);
        let Some(e) = self.loaded.entities.who_mut(who) else { return };
        let Some(k) = place else {
            e.body.moving = false;
            return;
        };
        e.follow.trail_for = (e.follow.trail_for - dt).max(0.0);
        let pos = e.body.pos;
        let (goal, trailing) = self.follow_goal(k);
        let far = pos.distance(self.tile_spot(goal)) > 2.0 * ts;
        let speed = speed * if far { 1.5 } else { 1.0 };
        let still = !self.walked_body().moving;
        let heading = self.party_heading();
        let Some(e) = self.loaded.entities.who_mut(who) else { return };
        let mut walker = e.follow.heading_for(goal);
        walker.through_hero = true;
        let walked = self.walk_to_tile(who, goal, &mut walker, Some(speed), dt);
        let Some(e) = self.loaded.entities.who_mut(who) else { return };
        let f = &mut e.follow;
        f.walker = walker;
        f.place = if trailing { Place::Trail } else { Place::Going };
        match walked {
            Walk::Walking => {}
            Walk::Arrived => {
                // (There: it plans again when the goal moves.)
                f.goal = None;
                if !trailing {
                    f.place = Place::In;
                }
                if still {
                    e.body.facing = Facing::from_vec(heading.0 as f32, heading.1 as f32).unwrap_or(e.body.facing);
                }
            }
            Walk::Unreachable | Walk::GaveUp => {
                // No way: wait a moment, and file in along the trail for a while.
                f.goal = None;
                f.retry = RETRY_AFTER;
                f.place = Place::Blocked;
                if !trailing {
                    f.trail_for = TRAIL_FOR;
                }
            }
        }
    }

    /// The key that steps to the next formation (outside fights), said in a toast. True = it was pressed.
    pub(super) fn update_formation_key(&mut self, allowed: bool) -> bool {
        if !allowed || self.fight.is_some() || !input::act_pressed(Act::NextFormation) {
            return false;
        }
        let now = form::IDS.iter().position(|i| *i == self.world.party.formation.id()).unwrap_or(0);
        let next = form::IDS[(now + 1) % form::IDS.len()];
        self.world.party.formation.chosen = next.to_string();
        self.ui.toast(tr_ui("Formation: {}").replacen("{}", &tr_ui(form::label(next)), 1));
        true
    }

    /// `formation=` for status: the chosen one and its heading, then each of the order:
    /// `NAME#K@X,Y=lead|in|going|trail|blocked|wait` (its place in the order, its slot's tile, where it is; `wait`
    /// while one of the party walks alone).
    pub(super) fn formation_status(&self) -> String {
        let mut out = format!("{}:{}", self.world.party.formation.id(), form::heading_name(self.party_heading()));
        let alone = self.walking_alone();
        for (k, who) in self.party.formation.order.iter().enumerate() {
            let Some(e) = self.loaded.entities.who(*who) else { continue };
            let name = if who.is_hero() { "player" } else if e.name.is_empty() { &e.def } else { &e.name };
            let place = if e.follow.retry > 0.0 { Place::Blocked } else { e.follow.place };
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

/// Whether `e` is a member who walks with the party (not down, not told to stay, here).
fn follows(world: &WorldState, e: &RtEntity) -> bool {
    e.active && super::companions::up_in(world, e) && super::companions::post_in(world, e).is_none()
}

/// How `who` moves following the leader: the hero as when the keys walk it (a drop or a ladder under its feet doesn't
/// hold it), a member by itself.
pub(super) fn following(who: Who) -> Mover {
    if who.is_hero() {
        Mover::HERO
    } else {
        Mover::itself(who)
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
