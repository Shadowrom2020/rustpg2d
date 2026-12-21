//! Companions: placed characters that joined the player (`Action::Companion`, `follow(name)`).
//! They follow the player to the tile behind them (A*, like patrols), come along to other maps
//! (`WorldState::companions`), fight hostile characters near the player with their weapon, and
//! are hunted and hurt by enemies like the player. Talking to one runs its own triggers. At 0 HP
//! a companion falls and lies where it is until healed (`ProjectConfig::companion_down`: or it
//! gets up after a while, or goes home); dismissed, it goes back to where it is placed.

use gfx::prelude::*;

use super::patrol::{Walk, Walker};
use super::{Game, Mover, RtEntity};
use crate::entity::{EntityKind, Facing};
use crate::events::Trigger;
use crate::lang::tr_ui;
use crate::path::TilePos;
use crate::state::Companion;

/// Runtime uids of companions (`COMPANION_UID_BASE + index`), apart from placed entities and
/// dropped items.
pub(super) const COMPANION_UID_BASE: u32 = 0x5000_0000;
/// Farther than this (tiles) from the player: it catches up at once (after a teleport).
const CATCH_UP: f32 = 14.0;
/// It stops following closer than this (tiles).
const NEAR: f32 = 1.6;
/// Seconds a companion waits before searching a way again after finding none (the player up a
/// ladder, behind a shut door): one search a second instead of one per frame.
const RETRY_AFTER: f32 = 1.0;
/// Seconds per HP regained while no enemy hunts.
const REGEN: f32 = 4.0;
/// A passive companion backs away from hunting enemies this close (tiles).
const BACK_OFF: f32 = 2.5;

/// What makes a runtime entity a companion.
#[derive(Clone, Debug)]
pub(super) struct Link {
    /// Where it is placed (save keys, going home).
    pub map: String,
    pub uid: u32,
    /// Its placed instance's triggers (talking to it).
    pub triggers: Vec<Trigger>,
    walker: Walker,
    goal: Option<TilePos>,
    /// Seconds before it plans a way again after finding none.
    retry: f32,
    regen: f32,
    /// Knocked down: seconds it has been lying there.
    pub down: Option<f32>,
    /// How it fights (the player's order).
    pub order: crate::state::Order,
    /// Told to stay: where it waits (world pixels).
    pub post: Option<Vec2>,
    /// It fought in its last step (`status()`, its battle stance).
    pub fighting: bool,
    /// The AI plays its turns in fights: a summoned creature's (`make_summoned`); a party member's turns are the
    /// player's (0.44), but for autoplay's test word `turn ai NAME on` (not saved).
    pub ai: bool,
    /// Pounds it carries (its bag and its gear), its carrying capacity and the load they make (once a frame:
    /// `survival.rs`; a capacity of 0 = not yet worked out).
    pub carried: f32,
    pub capacity: f32,
    /// In its Wild Shape (`Companion::shape`): its own model, back when the shape ends (it is drawn as the beast, its
    /// gear not shown; not saved: the shape's look is put on again from the saved shape).
    pub own_look: Option<Box<crate::defs::Appearance>>,
    pub load: crate::srd::survival::Load,
}

impl Game {
    /// The placed entity `uid` of `map` (from the current map, the cache or the file).
    fn placed_instance(&self, map: &str, uid: u32) -> Option<crate::entity::EntityInstance> {
        let find = |m: &crate::map::Map| m.entities.iter().find(|e| e.uid == uid).cloned();
        if self.loaded.map.name == map {
            return find(&self.loaded.map);
        }
        if let Some(m) = self.cache.iter().find(|m| m.name == map) {
            return find(m);
        }
        // From disk once per game (every map change used to read the file again).
        self.placed_cache.borrow_mut().entry((map.to_string(), uid)).or_insert_with(|| self.project.load_map(map).ok().as_ref().and_then(find)).clone()
    }

    /// Runtime entities of the companions (entering a map; placed around the player later).
    pub(super) fn build_companions(&self) -> Vec<RtEntity> {
        let mut out = Vec::new();
        for (k, c) in self.world.companions.iter().enumerate() {
            let Some(inst) = self.placed_instance(&c.map, c.uid) else {
                eprintln!("[game] companion {}#{} is no longer placed; it is left out", c.map, c.uid);
                continue;
            };
            let mut rt = self.build_placed(&c.map, &inst);
            make_companion(&mut rt, &c.map, inst.triggers.clone(), k);
            if let Some(hp) = c.hp {
                rt.hp = hp.clamp(1, rt.max_hp.max(1));
            }
            if let Some(l) = &mut rt.companion {
                l.order = c.order;
                l.post = c.post.map(|[x, y]| vec2(x, y));
            }
            // (In its Wild Shape: drawn as the beast, on every map and after loading.)
            if let Some(shape) = &c.shape {
                self.wear_beast_look(&mut rt, &shape.form);
            }
            if let Some([x, y]) = c.post {
                rt.body.pos = vec2(x, y);
                rt.home = rt.body.pos;
            }
            // Still lying where it fell (a save loaded on that map).
            if let Some([x, y]) = c.down {
                rt.hp = 0;
                rt.body.pos = vec2(x, y);
                rt.home = rt.body.pos;
                if let Some(l) = &mut rt.companion {
                    l.down = Some(0.0);
                }
            }
            out.push(rt);
        }
        out
    }

    /// Puts the companions on free spots behind the player (entering a map, catching up).
    pub(super) fn place_companions(&mut self) {
        // Party members with a class: hit points by their class and level.
        let classed: Vec<u32> = self.loaded.entities.iter().filter(|e| e.companion.is_some()).map(|e| e.uid).collect();
        for uid in classed {
            self.refresh_member(uid);
        }
        for i in 0..self.loaded.entities.len() {
            if self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.down.is_none() && l.post.is_none()) {
                self.place_companion(i);
            }
        }
    }

    fn place_companion(&mut self, i: usize) {
        let k = self.companion_rank(i);
        let goal = self.companion_goal(k);
        let (body, uid) = (self.loaded.entities[i].body.clone(), self.loaded.entities[i].uid);
        let spot = self.free_spot(&body, self.tile_spot(goal), Mover::Npc(uid));
        let facing = self.player.facing;
        let e = &mut self.loaded.entities[i];
        e.body.pos = spot;
        e.body.facing = facing;
        e.body.moving = false;
        e.home = spot;
        if let Some(l) = &mut e.companion {
            l.walker = Walker::default();
            l.goal = None;
        }
        self.occupy(i);
    }

    /// Position of companion `i` in the line behind the player (0 = first).
    fn companion_rank(&self, i: usize) -> usize {
        self.loaded.entities[..i].iter().filter(|e| e.companion.is_some()).count()
    }

    /// The tile companion number `k` heads for: behind the player (in a line), else beside.
    fn companion_goal(&self, k: usize) -> TilePos {
        let here = self.tile_of(self.player.pos);
        let (dx, dy) = self.player.facing.dir();
        let back = (-dx as i32, -dy as i32);
        let side = (back.1, back.0);
        let n = k as i32 + 1;
        let tries = [
            (here.0 + back.0 * n, here.1 + back.1 * n),
            (here.0 + back.0 * n + side.0, here.1 + back.1 * n + side.1),
            (here.0 + back.0 * n - side.0, here.1 + back.1 * n - side.1),
            (here.0 + side.0 * n, here.1 + side.1 * n),
            (here.0 - side.0 * n, here.1 - side.1 * n),
        ];
        tries.into_iter().find(|t| !self.tile_blocks_npc(t.0, t.1)).unwrap_or(here)
    }

    /// Moves / fights for companion `i`. Returns false if `i` is no companion.
    pub(super) fn companion_step(&mut self, i: usize, dt: f32) -> bool {
        if self.loaded.entities[i].companion.is_none() {
            return false;
        }
        if self.companion_lying(i, dt) {
            return true;
        }
        let ts = self.ts();
        let pos = self.loaded.entities[i].body.pos;
        let dist = pos.distance(self.player.pos);
        let post = self.loaded.entities[i].companion.as_ref().and_then(|l| l.post);
        // (What it carries: over its capacity it walks at 5 ft and stays behind, over twice it can't move; neither
        // catches up by itself.)
        let load = self.loaded.entities[i].companion.as_ref().map_or(Default::default(), |l| l.load);
        let pace = match load {
            crate::srd::survival::Load::Light => 1.0,
            l => l.speed(30) as f32 / 30.0,
        };
        if dist > CATCH_UP * ts && post.is_none() && pace >= 1.0 {
            self.place_companion(i);
            return true;
        }
        self.companion_regen(i, dt);
        // A spell (healing someone) between fights; fights are fought in turns (`turns/`).
        let fighting = self.companion_magic(i, dt);
        if let Some(l) = self.loaded.entities[i].companion.as_mut() {
            l.fighting = fighting;
        }
        if fighting {
            return true;
        }
        if pace <= 0.0 {
            self.loaded.entities[i].body.moving = false;
            return true;
        }
        if self.companion_back_off(i, dt) {
            return true;
        }
        // It found no way a moment ago: wait before searching again.
        {
            let e = &mut self.loaded.entities[i];
            if let Some(l) = e.companion.as_mut().filter(|l| l.retry > 0.0) {
                l.retry -= dt;
                e.body.moving = false;
                return true;
            }
        }
        // Told to stay: back to its post, then wait there.
        if let Some(post) = post {
            if pos.distance(post) > 0.4 * ts {
                let goal = self.tile_of(post);
                let Some(l) = self.loaded.entities[i].companion.as_mut() else { return true };
                if l.goal != Some(goal) {
                    l.goal = Some(goal);
                    l.walker = Walker::default();
                }
                let mut walker = std::mem::take(&mut l.walker);
                let walked = self.walk_to_tile(i, goal, &mut walker, self.player.speed * pace, dt);
                if let Some(l) = self.loaded.entities[i].companion.as_mut() {
                    l.walker = walker;
                    if walked != Walk::Walking {
                        l.goal = None;
                        if matches!(walked, Walk::Unreachable | Walk::GaveUp) {
                            l.retry = RETRY_AFTER;
                        }
                    }
                }
            } else {
                self.loaded.entities[i].body.moving = false;
            }
            return true;
        }
        // Close enough (but not on top of the player, who walks through companions): wait.
        if dist < NEAR * ts && dist > 0.7 * ts {
            let (facing, still) = (self.player.facing, !self.player.moving);
            let e = &mut self.loaded.entities[i];
            e.body.moving = false;
            if still {
                e.body.facing = facing;
            }
            if let Some(l) = &mut e.companion {
                l.walker = Walker::default();
                l.goal = None;
            }
            return true;
        }
        let goal = self.companion_goal(self.companion_rank(i));
        let speed = self.player.speed * pace * if dist > 3.0 * ts { 1.5 } else { 1.0 };
        let Some(l) = self.loaded.entities[i].companion.as_mut() else { return true };
        if l.goal != Some(goal) {
            l.goal = Some(goal);
            l.walker = Walker::default();
        }
        let mut walker = std::mem::take(&mut l.walker);
        let walked = self.walk_to_tile(i, goal, &mut walker, speed, dt);
        if let Some(l) = self.loaded.entities[i].companion.as_mut() {
            l.walker = walker;
            if walked != Walk::Walking {
                l.goal = None; // there: plan again next frame; no way: after a pause
                if matches!(walked, Walk::Unreachable | Walk::GaveUp) {
                    l.retry = RETRY_AFTER;
                }
            }
        }
        true
    }

    /// Regains 1 HP every few seconds while no enemy hunts.
    fn companion_regen(&mut self, i: usize, dt: f32) {
        let calm = !self.loaded.entities.iter().any(|e| e.active && e.hostile && e.ai.aggro > 0.0);
        let e = &mut self.loaded.entities[i];
        if e.max_hp <= 0 || e.hp >= e.max_hp {
            return;
        }
        let Some(l) = &mut e.companion else { return };
        l.regen = if calm { l.regen + dt } else { 0.0 };
        if l.regen >= REGEN {
            l.regen = 0.0;
            e.hp += 1;
        }
    }

    /// Writes companion `i`'s HP into the world state (saved).
    pub(super) fn sync_companion_hp(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        let Some(l) = &e.companion else { return };
        // (In a shape with hit points of its own, Polymorph or Wild Shape: its own ones, which come
        // back with its own shape; a map change or a loaded game brings it back in that shape.)
        let (hp, max) = match &e.shape {
            Some(s) if !s.keep_hp => (s.orig.hp, s.orig.max_hp),
            _ => (e.hp, e.max_hp),
        };
        let hp = (hp < max).then_some(hp);
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == l.map && c.uid == l.uid) {
            c.hp = hp;
        }
    }

    /// A placed character on this map joins (`Action::Companion`).
    pub(super) fn recruit(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        if e.companion.is_some() {
            return;
        }
        if e.kind != EntityKind::Character || e.spawned_by.is_some() || e.uid >= crate::state::DROPPED_UID_BASE || e.hostile {
            eprintln!("[game] Companion: '{}' can't join (only placed, friendly characters can)", e.def);
            return;
        }
        // (The party's size: `ProjectConfig::party_size`, the hero included.)
        if self.party_full() {
            let name = self.display_name(i);
            eprintln!("[game] Companion: '{name}' can't join: the party is full ({} of {})", self.party_count(), self.party_max());
            self.ui.toast(tr_ui("The party is full: {} can't join.").replacen("{}", &name, 1));
            return;
        }
        let e = &self.loaded.entities[i];
        // Where it is placed: here, or (a visitor its schedule brought here) on its home map, which keeps it as a member
        // (saves, going home, its schedule's stops when it leaves the party).
        let (map, placed, triggers) = match &e.visitor {
            Some(v) => (v.map.clone(), v.uid, v.triggers.clone()),
            None => {
                let Some(inst) = self.loaded.map.entity(e.uid) else {
                    eprintln!("[game] Companion: '{}' (uid {:#x}) can't join: it is not placed on this map", e.name, e.uid);
                    return;
                };
                (self.loaded.map.name.clone(), e.uid, inst.triggers.clone())
            }
        };
        // Its runtime uid: one past the companions here (uids stay unique on this map).
        let k = self.next_companion_slot();
        let home = e.uid;
        self.world.companions.push(Companion { map: map.clone(), uid: placed, name: e.name.clone(), hp: (e.hp < e.max_hp).then_some(e.hp), down: None, order: Default::default(), post: None, ..Default::default() });
        make_companion(&mut self.loaded.entities[i], &map, triggers, k);
        // (`make_companion` took the runtime uid as its placed one: a visitor's is its home map's.)
        if let Some(l) = self.loaded.entities[i].companion.as_mut() {
            l.uid = placed;
        }
        // (Joining in a fight it already takes part in, beside the party: the fighter is the companion now, under its
        // new uid, played as companions are.)
        self.rename_fighter(home, self.loaded.entities[i].uid);
        // A party member with a class: its hit points, and the choices of its levels so far that
        // its definition doesn't make (the level-up window asks for them).
        let uid = self.loaded.entities[i].uid;
        if let (Some((hc, level)), Some(key)) = (self.member_class(uid), self.member_key(uid)) {
            if let Some(c) = self.project.db.class(&hc.class).cloned() {
                // (Its level and experience count from now on: `xp(name)` reads them.)
                if let Some(k) = self.member_save_index(uid) {
                    self.member_record(k, &hc, level);
                }
                // (The window asks only for what the definition leaves open: its picks stay.)
                let given: Vec<String> = hc.picks.keys().cloned().collect();
                for l in 1..=level {
                    let open = Self::level_choices(&c, l).iter().any(|(f, _)| if f == "subclass" { hc.subclass.is_empty() } else { !hc.picks.contains_key(f) });
                    if open {
                        self.world.levelups.push(crate::state::PendingLevel { who: key.clone(), level: l, given: given.clone(), ..Default::default() });
                    }
                }
                // (Before *Joined the party* fires: its scripts read the member's level as it now is.)
                self.join_at_heros_level(uid);
            }
            self.refresh_member(uid);
        }
        let name = self.display_name(i);
        self.ui.toast(tr_ui("{} joins you.").replacen("{}", &name, 1));
        // Its *Joined the party* triggers (the definition's and the placed one's).
        self.fire(crate::events::GameEvent::JoinedParty, super::Source::Entity(uid));
    }

    /// A party member with a class who joins below the hero's level is given exactly the least experience of the
    /// hero's level (with experience and levels on): the levels it gains wait in the level-up window as any member's.
    /// One at or above the hero's level keeps what it has.
    fn join_at_heros_level(&mut self, uid: u32) {
        if !self.progression_on() {
            return;
        }
        let Some(k) = self.member_save_index(uid) else { return };
        let level = self.world.player_level();
        let least = self.project.config.progression.xp_for_level(level);
        let c = &self.world.companions[k];
        if c.level >= level || c.xp >= least {
            return;
        }
        let lacking = least - c.xp;
        self.member_xp(uid, lacking as i64);
    }

    /// The characters in the party now: the hero and the companions who joined (summoned creatures don't count).
    pub(super) fn party_count(&self) -> u32 {
        1 + self.world.companions.len() as u32
    }

    /// The most the party holds, the hero included (`ProjectConfig::party_size`, at least the hero).
    pub(super) fn party_max(&self) -> u32 {
        self.project.config.party_size.max(1)
    }

    /// Nobody more can join.
    pub(super) fn party_full(&self) -> bool {
        self.party_count() >= self.party_max()
    }

    /// For `status()`: "N/MAX".
    pub(super) fn party_status(&self) -> String {
        format!("{}/{}", self.party_count(), self.party_max())
    }

    /// A companion's *Left the party* triggers, once it is no member any more (`dismiss`): `i` is
    /// back to its placed self on this map, or (gone home to another) still holds `link`, whose
    /// triggers it carried, for this one event.
    fn fire_left(&mut self, i: usize, link: Option<Box<Link>>) {
        let uid = self.loaded.entities[i].uid;
        let had = link.is_some();
        if had {
            self.loaded.entities[i].companion = link;
        }
        self.fire(crate::events::GameEvent::LeftParty, super::Source::Entity(uid));
        if had {
            self.loaded.entities[i].companion = None;
        }
    }

    /// Companion `i` leaves: it stays here if this is its map, else it goes back there.
    /// `knocked_out`: it was defeated (it goes home with full HP).
    pub(super) fn dismiss(&mut self, i: usize, knocked_out: bool) {
        // (In its Wild Shape: itself again first.)
        let uid = self.loaded.entities[i].uid;
        if self.member_shape(super::turns::Who::Npc(uid)).is_some() {
            self.revert_member(uid);
        }
        let Some(link) = self.loaded.entities[i].companion.take() else { return };
        self.world.companions.retain(|c| !(c.map == link.map && c.uid == link.uid));
        // (It led: the hero leads again.)
        if self.world.leader == crate::state::WorldState::member_key(&link.map, link.uid) {
            self.world.hero_leads();
        }
        let name = self.display_name(i);
        let (pos, facing) = (self.loaded.entities[i].body.pos, self.loaded.entities[i].body.facing);
        if link.map == self.loaded.map.name && !knocked_out {
            // Back to its own self on its own map, where it is now.
            if let Some(inst) = self.loaded.map.entity(link.uid).cloned() {
                let mut rt = self.build_placed(&link.map, &inst);
                rt.body.pos = pos;
                rt.body.facing = facing;
                rt.home = pos;
                rt.active = true;
                self.loaded.entities[i] = rt;
                self.persist(i);
                // A schedule takes it where the hour wants it.
                if let Some(s) = &mut self.loaded.entities[i].schedule {
                    s.current = None;
                }
                self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
                self.fire_left(i, None);
                return;
            }
            self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
            self.fire_left(i, Some(link));
            return;
        }
        // Gone home: where it is placed (its saved position is forgotten).
        if let Some(inst) = self.placed_instance(&link.map, link.uid) {
            if let Some(st) = self.world.entities.get_mut(&link.map).and_then(|m| m.get_mut(&link.uid)) {
                (st.x, st.y, st.active) = (inst.x, inst.y, true);
            }
            // (One whose schedule brings it to this map, as it was when it joined here: a visitor again, off to the
            // stop of the hour.)
            if !knocked_out && link.map != self.loaded.map.name && self.visitor_again(i, &link.map, link.uid) {
                self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
                self.fire_left(i, None);
                return;
            }
            if link.map == self.loaded.map.name {
                let mut rt = self.build_placed(&link.map, &inst);
                rt.active = true;
                self.loaded.entities[i] = rt;
                self.place_on_schedule(i);
                self.toast_gone(&name, knocked_out);
                self.fire_left(i, None);
                return;
            }
        }
        // Gone from this map (the entity stays, inactive, until the map is entered again:
        // indices of the frame's loops stay valid).
        let e = &mut self.loaded.entities[i];
        e.active = false;
        e.body.moving = false;
        self.toast_gone(&name, knocked_out);
        self.fire_left(i, Some(link));
    }

    fn toast_gone(&mut self, name: &str, knocked_out: bool) {
        self.ui.toast(tr_ui(if knocked_out { "{} is knocked out and limps home." } else { "{} heads home." }).replacen("{}", name, 1));
    }

    /// A companion's name for messages.
    pub(super) fn display_name(&self, i: usize) -> String {
        let e = &self.loaded.entities[i];
        self.entity_display_name(e.uid).filter(|n| !n.is_empty()).unwrap_or_else(|| e.name.clone())
    }

    /// A passive companion steps away from the nearest hunting enemy close to it. Returns true
    /// while it does.
    fn companion_back_off(&mut self, i: usize, dt: f32) -> bool {
        let e = &self.loaded.entities[i];
        if e.companion.as_ref().is_none_or(|l| l.order != crate::state::Order::Passive) {
            return false;
        }
        let (me, ts) = (e.body.pos, self.ts());
        let threat = self
            .loaded
            .entities
            .iter()
            .filter(|o| o.active && o.hostile && o.max_hp > 0 && o.ai.aggro > 0.0 && o.body.pos.distance(me) <= BACK_OFF * ts)
            .map(|o| o.body.pos)
            .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
        let Some(from) = threat else { return false };
        let away = (me - from).try_normalize().unwrap_or(vec2(0.0, 1.0));
        self.step_towards_dir(i, away, dt, None);
        true
    }

    /// Gives companion `i` an order: how it fights (`order`) and / or whether it stays where it
    /// is (`stay`: Some(true) = wait here, Some(false) = follow). Saved.
    pub(super) fn give_order(&mut self, i: usize, order: Option<crate::state::Order>, stay: Option<bool>) {
        let pos = self.loaded.entities[i].body.pos;
        let Some(l) = self.loaded.entities[i].companion.as_mut() else { return };
        if let Some(o) = order {
            l.order = o;
        }
        if let Some(s) = stay {
            l.post = s.then_some(pos);
            l.goal = None;
            l.walker = Walker::default();
        }
        let (map, uid, o, post) = (l.map.clone(), l.uid, l.order, l.post);
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == map && c.uid == uid) {
            c.order = o;
            c.post = post.map(|p| [p.x, p.y]);
        }
    }

    /// Autoplay's test word `turn ai NAME on|off`: the AI plays companion `i`'s turns in fights (also in the fight
    /// going on), or the player again. Only for tests that let a member's turns pass by themselves: the player plays
    /// every party member (0.44); not saved, and a map change gives the turns back to the player.
    pub(super) fn set_companion_ai(&mut self, i: usize, on: bool) {
        let Some(l) = self.loaded.entities[i].companion.as_mut() else { return };
        l.ai = on;
        let me = self.loaded.entities[i].uid;
        self.set_fighter_ai(me, on);
    }

    /// Changing maps: companions told to stay catch up and follow again.
    pub(super) fn companions_follow_again(&mut self) {
        for i in 0..self.loaded.entities.len() {
            if self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.post.is_some()) {
                self.give_order(i, None, Some(false));
            }
        }
    }

    /// `Action::CompanionOrder`: "attack" / "defend" / "passive" / "stay" / "follow" for a
    /// companion by name ("self", "all").
    pub(super) fn order_companion(&mut self, target: &str, order: &str, owner: Option<u32>) {
        let (o, stay) = match order.trim().to_lowercase().as_str() {
            "stay" | "wait" => (None, Some(true)),
            "follow" => (None, Some(false)),
            s => match crate::state::Order::from_id(s) {
                Some(o) => (Some(o), None),
                None => {
                    eprintln!("[events] Companion order: unknown order '{order}' (attack, defend, passive, stay, follow)");
                    return;
                }
            },
        };
        let all: Vec<usize> = if target.eq_ignore_ascii_case("all") {
            (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].active).collect()
        } else {
            self.entity_index(target, owner).filter(|&i| self.loaded.entities[i].companion.is_some()).into_iter().collect()
        };
        if all.is_empty() {
            eprintln!("[events] Companion order: '{target}' is no companion here");
        }
        for i in all {
            self.give_order(i, o, stay);
        }
    }

    /// Whether companion `i` is knocked down.
    pub(super) fn is_down(&self, i: usize) -> bool {
        self.loaded.entities[i].companion.as_ref().is_some_and(|l| l.down.is_some())
    }

    /// Companion `i` reached 0 HP: by the project's rule it falls where it is, or goes home.
    pub(super) fn knock_down(&mut self, i: usize) {
        if self.is_down(i) {
            return;
        }
        if self.project.config.companion_down == crate::project::DownRule::GoesHome {
            self.dismiss(i, true);
            return;
        }
        let dead = self.project.config.companion_down == crate::project::DownRule::Dead;
        let now = self.world.game_hours();
        let name = self.display_name(i);
        let e = &mut self.loaded.entities[i];
        e.hp = 0;
        e.body.moving = false;
        e.effects.clear();
        let pos = e.body.pos;
        let Some(l) = &mut e.companion else { return };
        l.down = Some(0.0);
        l.walker = Walker::default();
        l.goal = None;
        let (map, uid) = (l.map.clone(), l.uid);
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == map && c.uid == uid) {
            c.down = Some([pos.x, pos.y]);
            c.hp = Some(0);
            c.dead_at = dead.then_some(now);
        }
        let said = if dead { "{} is dead. Only magic that brings back the dead can help now." } else { "{} is down! Heal them to get them back up." };
        self.ui.toast(tr_ui(said).replacen("{}", &name, 1));
    }

    /// A knocked-down companion lies still (and gets up by itself if the project says so, or when it lay stable after a
    /// fight and its hours are over). Returns false when it isn't down.
    fn companion_lying(&mut self, i: usize, dt: f32) -> bool {
        let rule = self.project.config.companion_down;
        let now = self.world.game_hours();
        let wake = self.companion_wake_at(i).is_some_and(|t| now >= t);
        let e = &mut self.loaded.entities[i];
        let Some(l) = &mut e.companion else { return false };
        let Some(t) = &mut l.down else { return false };
        *t += dt;
        e.body.moving = false;
        let up = matches!(rule, crate::project::DownRule::GetsUp { seconds } if *t >= seconds);
        if up || wake {
            e.hp = e.hp.max(1);
            self.get_up(i);
        }
        true
    }

    /// The game hour companion `i`, stable after a fight, gets up (None: not lying stable).
    fn companion_wake_at(&self, i: usize) -> Option<f64> {
        let l = self.loaded.entities[i].companion.as_ref()?;
        self.world.companions.iter().find(|c| c.map == l.map && c.uid == l.uid).and_then(|c| c.wake_at)
    }

    /// Companion `i` is down and stable when a fight ends: it lies where it fell and gets up on 1 HP after `hours`
    /// of the world's time (SRD 5.2.1, *Stabilizing*), or sooner when healed.
    pub(super) fn companion_stable(&mut self, i: usize, hours: f64) {
        let wake = self.world.game_hours() + hours;
        let name = self.display_name(i);
        let e = &mut self.loaded.entities[i];
        e.hp = 0;
        e.body.moving = false;
        let pos = e.body.pos;
        let Some(l) = &mut e.companion else { return };
        l.down = Some(0.0);
        l.walker = Walker::default();
        l.goal = None;
        let (map, uid) = (l.map.clone(), l.uid);
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == map && c.uid == uid) {
            (c.down, c.hp, c.wake_at) = (Some([pos.x, pos.y]), Some(0), Some(wake));
        }
        self.ui.toast(tr_ui("{} is stable and comes to in a few hours.").replacen("{}", &name, 1));
    }

    /// After healing character `i`: a knocked-down companion with HP again gets up; a
    /// companion's HP is saved.
    pub(super) fn companion_healed(&mut self, i: usize) {
        // (Dead: healing doesn't help, revival spells do.)
        if self.companion_dead_at(i).is_some() {
            self.loaded.entities[i].hp = 0;
            return;
        }
        if self.is_down(i) && self.loaded.entities[i].hp > 0 {
            self.get_up(i);
        }
        self.sync_companion_hp(i);
    }

    /// The game hour companion `i` died (`DownRule::Dead`), `None` alive or only down.
    pub(super) fn companion_dead_at(&self, i: usize) -> Option<f64> {
        let l = self.loaded.entities[i].companion.as_ref()?;
        self.world.companions.iter().find(|c| c.map == l.map && c.uid == l.uid).and_then(|c| c.dead_at)
    }

    /// Companion `i` is no longer dead (a revival spell).
    pub(super) fn companion_raised(&mut self, i: usize) {
        let Some(l) = self.loaded.entities[i].companion.as_ref() else { return };
        let (map, uid) = (l.map.clone(), l.uid);
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == map && c.uid == uid) {
            c.dead_at = None;
        }
    }

    fn get_up(&mut self, i: usize) {
        let name = self.display_name(i);
        let e = &mut self.loaded.entities[i];
        let Some(l) = &mut e.companion else { return };
        l.down = None;
        l.regen = 0.0;
        let (map, uid) = (l.map.clone(), l.uid);
        e.invuln = 1.0;
        if let Some(c) = self.world.companions.iter_mut().find(|c| c.map == map && c.uid == uid) {
            (c.down, c.wake_at) = (None, None);
        }
        self.sync_companion_hp(i);
        self.ui.toast(tr_ui("{} gets back up.").replacen("{}", &name, 1));
    }

    /// Names of the knocked-down companions on this map (leaving asks about them).
    pub(super) fn downed_companions(&self) -> Vec<usize> {
        (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.is_down(i)).collect()
    }

    /// Entity `c` as an enemy's target, when it is a living companion that can be hurt now: its
    /// feet and the middle of its body.
    pub(super) fn companion_target(&self, c: usize) -> Option<(Vec2, Vec2)> {
        self.loaded.entities.get(c).filter(|e| is_hurtable_companion(e)).map(|e| (e.body.pos, o_mid(e)))
    }

    /// Living companions that can be hurt (enemies go for them too): index and body middle.
    pub(super) fn companion_targets(&self) -> Vec<(usize, Vec2)> {
        (0..self.loaded.entities.len()).filter(|&i| is_hurtable_companion(&self.loaded.entities[i])).map(|i| (i, o_mid(&self.loaded.entities[i]))).collect()
    }

    /// For `status()`: "name:hp/max@x,y" per companion on this map.
    pub(super) fn companions_status(&self) -> Vec<String> {
        self.loaded
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| e.companion.is_some())
            .map(|(i, e)| {
                let t = self.tile_of(e.body.pos);
                let name = if e.name.is_empty() { e.def.as_str() } else { e.name.as_str() };
                let l = e.companion.as_ref();
                let down = if l.is_some_and(|l| l.down.is_some()) { ":down" } else { "" };
                let order = l.map(|l| l.order).filter(|o| *o != crate::state::Order::Attack).map_or(String::new(), |o| format!(":{}", o.id()));
                let stay = if l.is_some_and(|l| l.post.is_some()) { ":stay" } else { "" };
                let fighting = if l.is_some_and(|l| l.fighting) { ":fighting" } else { "" };
                let magic = self.companion_magic_status(i);
                // (Its Heroic Inspiration, 0.44: held, or armed to be spent.)
                let who = super::turns::Who::Npc(e.uid);
                let inspired = if !self.holds_inspiration(who) { "" } else if self.settings.keep_inspiration && self.inspiration_is_armed(who) { ":inspiration_armed" } else { ":inspiration" };
                format!("{name}:{}/{}{down}{order}{stay}{fighting}{inspired}{magic}@{},{}", e.hp, e.max_hp, t.0, t.1)
            })
            .collect()
    }
}

/// Turns a summoned creature into companion number `k`, played by the AI (not saved: it isn't
/// in `WorldState::companions`).
pub(super) fn make_summoned(rt: &mut RtEntity, k: usize) {
    make_companion(rt, "", Vec::new(), k);
    if let Some(l) = rt.companion.as_mut() {
        l.ai = true;
        // (Its own uid: a summon has no placed self.)
        l.uid = rt.uid;
    }
}

impl Game {
    /// The next free companion number on this map (its runtime uid).
    pub(super) fn next_companion_slot(&self) -> usize {
        self.loaded.entities.iter().filter(|e| (COMPANION_UID_BASE..super::schedule::VISITOR_UID_BASE).contains(&e.uid)).map(|e| e.uid - COMPANION_UID_BASE + 1).max().unwrap_or(0) as usize
    }
}

/// Turns a placed character's runtime entity into companion number `k`.
fn make_companion(rt: &mut RtEntity, map: &str, triggers: Vec<Trigger>, k: usize) {
    let home_uid = rt.uid;
    rt.uid = COMPANION_UID_BASE + k as u32;
    rt.active = true;
    rt.away = false;
    rt.patrol = None;
    rt.schedule = None;
    // (A visitor no more: its schedule's stops wait until it leaves the party.)
    rt.visitor = None;
    rt.body.move_target = None;
    // The player walks through companions (they never block a corridor).
    rt.solid = false;
    rt.companion = Some(Box::new(Link {
        map: map.to_string(),
        uid: home_uid,
        triggers,
        walker: Walker::default(),
        goal: None,
        retry: 0.0,
        regen: 0.0,
        down: None,
        order: Default::default(),
        post: None,
        fighting: false,
        ai: false,
        carried: 0.0,
        capacity: 0.0,
        load: Default::default(),
        own_look: None,
    }));
}

fn is_hurtable_companion(e: &RtEntity) -> bool {
    e.active && e.companion.as_ref().is_some_and(|l| l.down.is_none()) && e.max_hp > 0
}

/// The middle of a character's body (what is aimed at).
fn o_mid(e: &RtEntity) -> Vec2 {
    e.body.pos - vec2(0.0, e.body.hitbox.y / 2.0)
}

/// The variable the "Leave … behind?" choice answers into.
const LEAVE_ANSWER: &str = "_leave_answer";

impl Game {
    /// Asks whether to leave the knocked-down companions behind before changing maps.
    pub(super) fn ask_leave_behind(&mut self, map: &str, arrival: super::Arrival) {
        let names: Vec<String> = self.downed_companions().into_iter().map(|i| self.display_name(i)).collect();
        let who = match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => tr_ui("{} and {}").replacen("{}", &rest.join(", "), 1).replacen("{}", last, 1),
            _ => names.concat(),
        };
        self.world.vars.remove(LEAVE_ANSWER);
        // (In the player's language: the Choice's own lookup is the project's, which hasn't these.
        // The answer is read by its place, not its words.)
        let text = if names.len() == 1 { "{} is down. Leave them behind? They will limp home." } else { "{} are down. Leave them behind? They will limp home." };
        let ask = crate::events::Action::Choice {
            speaker: String::new(),
            text: tr_ui(text).replacen("{}", &who, 1),
            options: vec![tr_ui("Leave").into_owned(), tr_ui("Stay").into_owned()],
            var: LEAVE_ANSWER.into(),
            shown_if: Vec::new(),
        };
        self.runner.push(&[ask], &crate::events::runner::ActionCtx::default());
        self.leaving = Some((map.to_string(), arrival));
    }

    /// Goes on with a map change once "Leave … behind?" is answered.
    pub(super) fn update_leaving(&mut self, dt: f32) {
        self.leave_hold = (self.leave_hold - dt).max(0.0);
        if self.leaving.is_none() || self.runner.busy() || self.ui.dialog_open() {
            return;
        }
        let Some((map, arrival)) = self.leaving.take() else { return };
        if self.world.vars.remove(LEAVE_ANSWER) == Some(0) {
            for i in self.downed_companions() {
                self.dismiss(i, true);
            }
            self.transition(&map, arrival);
        } else {
            self.leave_hold = 1.5;
        }
    }

    /// A knocked-down companion: lying on its side where it fell, greyed.
    pub(super) fn draw_downed(&self, e: &RtEntity) -> bool {
        if !e.appearance.has_look() {
            return false;
        }
        let grey = Color::new(0.62, 0.62, 0.7, 1.0);
        // Its `die` clip played as it fell, then its last frame (`bodies.rs`).
        if self.die_len(&e.appearance).is_some() {
            let gear = self.character_gear(super::paperdoll::shown_equipment(e), &e.carrying, None);
            return self.draw_fallen(&e.appearance, gear, false, e.body.facing, e.fall.map_or(0.0, |f| f.t), e.body.pos, grey, false);
        }
        let (_, fh) = self.character_frame_size(&e.appearance);
        let u = self.u();
        draw_ellipse(e.body.pos.x, e.body.pos.y - 2.0 * u, fh * 0.45, 4.0 * u, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
        let center = e.body.pos - vec2(0.0, 6.0 * u);
        match self.model_cell(&e.appearance, &super::paperdoll::Gear::default(), (Facing::Down, super::paperdoll::Anim::Idle(0))) {
            Some(cell) => {
                self.assets.models.draw_rotated(&cell, center, -std::f32::consts::FRAC_PI_2, self.look_size(&e.appearance), grey);
                true
            }
            None => false,
        }
    }
}
