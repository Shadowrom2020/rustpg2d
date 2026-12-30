//! Companions: placed characters that joined the player (`Action::Companion`, `follow(name)`).
//! They follow the party's leader in its formation (`formation.rs`; A*, like patrols), come along to other maps
//! (`WorldState.party.members`), fight hostile characters near the player with their weapon, and
//! are hunted and hurt by enemies like the player. Talking to one runs its own triggers. At 0 HP
//! a companion falls unconscious and rolls death saves as the hero does: stable, it lies where it is until healed or
//! its hours are over; dead, it is no member any more (`dead_members.rs`); dismissed, it goes back to where it is
//! placed.

use gfx::prelude::*;

use super::patrol::Walk;
use super::who::Who;
use super::{Game, RtEntity};
use crate::character::CharacterState;
use crate::entity::{EntityKind, Facing};
use crate::events::Trigger;
use crate::lang::tr_ui;
use super::hitpoints::record;
use crate::state::{Companion, Order, WorldState};

/// The party as it goes about: who is walked and how, and the questions about its members (who they are is
/// `WorldState`'s).
#[derive(Default)]
pub(super) struct Party {
    /// Who the keys and clicks walk outside fights: the whole party, or one of it alone (`walking.rs`; not saved).
    pub(super) walking: super::walking::Walking,
    /// The party's formation as it walks (`formation.rs`): the leader's heading and trail, the hero's own following
    /// when a member leads (not saved).
    pub(super) formation: super::formation::FormationRt,
    /// The friendly character the player is walking into and for how long (it steps aside).
    pub(super) bump: Option<(u32, f32)>,
    /// A map change waiting for the answer to "Leave … behind?" (knocked-down companions).
    pub(super) leaving: Option<(String, super::Arrival)>,
    /// Seconds before leaving the map may ask again (after "Stay").
    pub(super) leave_hold: f32,
    /// A spell that brings back the dead without the body waiting for the answer to whom (`dead_members.rs`): the dead
    /// members offered, by key, and the hit points they come back with (0 = all).
    pub(super) reviving: Option<(Vec<String>, i32)>,
    /// A waiting character asked whether it joins again: where it is placed (map, uid), until the answer.
    pub(super) rejoin_ask: Option<(String, u32)>,
}

/// Runtime uids of party members (`COMPANION_UID_BASE` + [`Companion::number`], the same on every map), apart from
/// placed entities and dropped items.
pub(super) const COMPANION_UID_BASE: u32 = 0x5000_0000;
/// Runtime uids of the party's summoned creatures (this and up, one past those on the map), apart from the members'.
const SUMMON_UID_BASE: u32 = 0x5400_0000;
const _: () = assert!(COMPANION_UID_BASE < SUMMON_UID_BASE && SUMMON_UID_BASE < super::schedule::VISITOR_UID_BASE);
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
    /// A summoned creature's order and the post it was told to keep (world pixels); a party member's stand in its record,
    /// saved with it: [`order_in`], [`post_in`].
    own_order: Order,
    own_post: Option<Vec2>,
    /// It fought in its last step (`status()`, its battle stance).
    pub fighting: bool,
    /// The AI plays its turns in fights: a summoned creature's (`make_summoned`); a party member's turns are the
    /// player's (0.44), but for autoplay's test word `turn ai NAME on` (not saved).
    pub ai: bool,
    /// Pounds it carries (its bag and its gear), its carrying capacity and the load they make (once a frame:
    /// `survival.rs`; a capacity of 0 = not yet worked out).
    pub carried: f32,
    pub capacity: f32,
    /// In its Wild Shape (`CharacterState::shape`): its own model, back when the shape ends (it is drawn as the beast, its
    /// gear not shown; not saved: the shape's look is put on again from the saved shape).
    pub own_look: Option<Box<crate::defs::Appearance>>,
    pub load: crate::srd::survival::Load,
}

impl Game {
    /// The placed entity `uid` of `map` (from the current map, the cache or the file).
    pub(super) fn placed_instance(&self, map: &str, uid: u32) -> Option<crate::entity::EntityInstance> {
        // (A member the player made is placed nowhere: its instance is made from its definition, `waiting.rs`.)
        if map == crate::state::OWN_MAP {
            return self.own_instance(uid);
        }
        let find = |m: &crate::map::Map| m.entities.iter().find(|e| e.uid == uid).cloned();
        if self.loaded.map.name == map {
            return find(&self.loaded.map);
        }
        if let Some(m) = self.map_change.cache.iter().find(|m| m.name == map) {
            return find(m);
        }
        // From disk once per game (every map change used to read the file again).
        self.other_maps.placed.borrow_mut().entry((map.to_string(), uid)).or_insert_with(|| self.project.load_map(map).ok().as_ref().and_then(find)).clone()
    }

    /// Runtime entities of the companions (entering a map; placed around the player later).
    pub(super) fn build_companions(&mut self) -> Vec<RtEntity> {
        let mut out = Vec::new();
        for c in &self.world.party.members {
            let Some(inst) = self.placed_instance(&c.map, c.uid) else {
                crate::say!(Game, "companion {}#{} is no longer placed; it is left out", c.map, c.uid);
                continue;
            };
            let mut rt = self.build_placed(&c.map, &inst);
            make_companion(&mut rt, &c.map, inst.triggers.clone(), member_uid(c));
            self.dress_member(&mut rt, &c.sheet.equipment);
            // (The hit points it has are its sheet's, `hitpoints.rs`; the most it can have by its class: `place_companions`.)
            less_lost(&mut rt, &c.sheet);
            // (In its Wild Shape: drawn as the beast, on every map and after loading.)
            if let Some(shape) = &c.sheet.shape {
                self.wear_beast_look(&mut rt, &shape.form);
            }
            if let Some([x, y]) = c.post {
                rt.body.pos = vec2(x, y);
                rt.home = rt.body.pos;
            }
            // Still lying where it fell (a save loaded on that map).
            if let Some([x, y]) = c.down {
                rt.body.pos = vec2(x, y);
                rt.home = rt.body.pos;
            }
            out.push(rt);
        }
        out
    }

    /// Puts the party in its formation on free spots (entering a map, landing after a fall: `formation.rs`).
    pub(super) fn place_companions(&mut self) {
        // The most hit points each party member can have: by its class and level, less what its contagions took. (Those it
        // has stay as they are: arriving heals nobody.)
        let classed: Vec<u32> = self.loaded.entities.iter().filter(|e| e.companion.is_some()).map(|e| e.uid).collect();
        for uid in classed {
            self.count_member_hp(uid);
        }
        self.place_party();
        // (Those waiting for the party here: on free spots.)
        self.place_waiting();
    }

    /// Moves / fights for companion `i`. Returns false if `i` is no companion.
    pub(super) fn companion_step(&mut self, i: usize, dt: f32) -> bool {
        if self.loaded.entities[i].companion.is_none() {
            return false;
        }
        if self.companion_lying(i) {
            return true;
        }
        // One of the party walks alone (`walking.rs`): the one walked moves by the keys and the clicks, the others hold
        // where they stand (a post they were told to keep stays as it was); they heal and cast as ever. A member who
        // leads the whole party's walk is moved by the keys and clicks too (`formation.rs`).
        if self.walking_alone() || self.walked() == Some(i) {
            let fighting = self.companion_magic(i, dt);
            if let Some(l) = self.loaded.entities[i].companion.as_mut() {
                l.fighting = fighting;
            }
            if self.walked() != Some(i) {
                self.loaded.entities[i].body.moving = false;
            }
            return true;
        }
        let ts = self.ts();
        let pos = self.loaded.entities[i].body.pos;
        // (From the one in front: the hero, or the member who leads.)
        let dist = pos.distance(self.walked_body().pos);
        let post = self.loaded.entities[i].companion.as_ref().and(post_in(&self.world, &self.loaded.entities[i]));
        // (What it carries: over its capacity it walks at 5 ft and stays behind, over twice it can't move; neither
        // catches up by itself.)
        let load = self.loaded.entities[i].companion.as_ref().map_or(Default::default(), |l| l.load);
        let pace = match load {
            crate::srd::survival::Load::Light => 1.0,
            l => l.speed(30) as f32 / 30.0,
        };
        // (The spells on it, Longstrider's ten feet; one of them may hold it where it is.)
        let boons = self.boon_pace(self.loaded.entities[i].who(), 30);
        if dist > super::formation::CATCH_UP * ts && post.is_none() && pace >= 1.0 && boons > 0.0 {
            self.catch_up(self.loaded.entities[i].who());
            return true;
        }
        // (No hit points come back by themselves, 0.44: as the hero's, a member's come back by rests, hit dice and
        // healing: `hitpoints.rs`.)
        // A spell (healing someone) between fights; fights are fought in turns (`turns/`).
        let fighting = self.companion_magic(i, dt);
        if let Some(l) = self.loaded.entities[i].companion.as_mut() {
            l.fighting = fighting;
        }
        if fighting {
            return true;
        }
        let pace = pace * boons;
        if pace <= 0.0 {
            self.loaded.entities[i].body.moving = false;
            return true;
        }
        if self.companion_back_off(i, dt) {
            return true;
        }
        let who = self.loaded.entities[i].who();
        if self.waits_to_follow(who, dt) {
            return true;
        }
        // Told to stay: back to its post, then wait there.
        if let Some(post) = post {
            if pos.distance(post) > 0.4 * ts {
                let goal = self.tile_of(post);
                let mut walker = self.loaded.entities[i].follow.heading_for(goal);
                let walked = self.walk_to_tile(who, goal, &mut walker, Some(self.player().speed * pace), dt);
                let f = &mut self.loaded.entities[i].follow;
                f.walker = walker;
                if walked != Walk::Walking {
                    f.goal = None;
                    if matches!(walked, Walk::Unreachable | Walk::GaveUp) {
                        f.retry = super::formation::RETRY_AFTER;
                    }
                }
            } else {
                self.loaded.entities[i].body.moving = false;
            }
            return true;
        }
        // The party's formation: its slot, or the leader's trail in narrow places (`formation.rs`).
        self.follow(who, self.player().speed * pace, dt);
        true
    }

    /// A placed character on this map joins (`Action::Companion`).
    pub(super) fn recruit(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        if e.companion.is_some() {
            return;
        }
        if e.kind != EntityKind::Character || e.spawned_by.is_some() || e.uid >= crate::state::DROPPED_UID_BASE || e.hostile {
            crate::say!(Game, at e.said_as(), "Companion: '{}' can't join (only placed, friendly characters can)", e.def);
            return;
        }
        // (A character that doesn't fight has no hit points to fight with: a member with 0 / 0 would fall at once.)
        if self.project.db.character(&e.def).is_some_and(|d| !d.combatant) {
            crate::say!(Game, at e.said_as(), "Companion: '{}' can't join: its definition is no combatant (`combatant` is off)", e.def);
            return;
        }
        // (The party's size: `ProjectConfig::party_size`, the hero included.)
        if self.party_full() {
            let name = self.display_name(i);
            crate::say!(Game, at self.loaded.entities[i].said_as(), "Companion: '{name}' can't join: the party is full ({} of {})", self.party_count(), self.party_max());
            self.ui.toast(tr_ui("The party is full: {} can't join.").replacen("{}", &name, 1));
            return;
        }
        let e = &self.loaded.entities[i];
        // Where it is placed: here, or (a visitor its schedule brought here) on its home map, which keeps it as a member
        // (saves, going home, its schedule's stops when it leaves the party).
        let (map, placed, triggers) = match &e.routine.visitor {
            Some(v) => (v.map.clone(), v.uid, v.triggers.clone()),
            None => {
                let Some(inst) = self.loaded.map.entity(e.uid) else {
                    crate::say!(Game, at e.said_as(), "Companion: '{}' (uid {:#x}) can't join: it is not placed on this map", e.name, e.uid);
                    return;
                };
                (self.loaded.map.name.clone(), e.uid, inst.triggers.clone())
            }
        };
        // (Joining ends what its schedule had it do: it gets up from its seat or bed beside it, and steps back from its
        // work spot, so it follows and can be walked; seated it stood inside the furniture and couldn't move.)
        self.npc_stand_up(i);
        self.leave_work(i);
        // (One who waited for the party waits no more: `waiting.rs`.)
        self.world.party.waiting.retain(|w| !(w.map == map && w.uid == placed));
        let e = &self.loaded.entities[i];
        let home = e.uid;
        let mut member = Companion { map: map.clone(), uid: placed, name: e.name.clone(), ..Default::default() };
        // (Its hit points stand on its sheet from now on; in a shape with its own, those of before.)
        let own = e.shape.as_ref().filter(|s| !s.keep_hp).map_or(e, |s| &s.orig);
        member.sheet.hp = (own.own_hp < own.max_hp).then_some(own.own_hp);
        // (What it wears and carries goes with it into its sheet.)
        (member.sheet.equipment, member.sheet.inventory) = e.person.things.clone().packed(&self.project);
        let e = &mut self.loaded.entities[i];
        e.person.things = Default::default();
        // (And the conditions it is in.)
        member.sheet.effects = std::mem::take(&mut e.person.own_effects);
        if let Some(m) = self.world.maps.npc_items.get_mut(&map) {
            m.remove(&placed);
        }
        // Its runtime uid: by its own number, as long as it is a member.
        self.world.add_member(member);
        let runtime_uid = self.world.party.members.last().map_or(COMPANION_UID_BASE, member_uid);
        make_companion(&mut self.loaded.entities[i], &map, triggers, runtime_uid);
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
                    // (New to the party, it may choose its prepared spells freely, as a new hero.)
                    self.world.party.members[k].sheet.prepare_swaps = crate::classes::ANY_SWAPS;
                }
                // (The window asks only for what the definition leaves open: its picks stay; spells it names are all
                // it starts with, as the hero's definition's.)
                let mut given: Vec<String> = hc.picks.keys().cloned().collect();
                if hc.picks.contains_key("cantrips") || hc.picks.contains_key("spells") {
                    given.extend(["cantrips".to_string(), "spells".to_string()]);
                }
                for l in 1..=level {
                    let open = Self::level_choices(&c, l).iter().any(|(f, _)| if f == "subclass" { hc.subclass.is_empty() } else { !hc.picks.contains_key(f) });
                    if open {
                        self.world.party.levelups.push(crate::state::PendingLevel { who: key.clone(), level: l, given: given.clone(), ..Default::default() });
                    }
                }
                // (Before *Joined the party* fires: its scripts read the member's level as it now is.)
                self.join_at_heros_level(uid);
            }
            self.refresh_member(uid);
            // (The spells its definition names: its class's choices `cantrips` and `spells`.)
            self.give_defined_spells(uid, &hc.picks);
        }
        let name = self.display_name(i);
        // (Quiet at a new game's start: the members picked on *Your party*, `party_builder.rs`.)
        if !self.your_party.joining {
            self.ui.toast(tr_ui("{} joins you.").replacen("{}", &name, 1));
        }
        // Its *Joined the party* triggers (the definition's and the placed one's), and the hook `party_join` (a member
        // the player made has no events of its own; `start` at a new game's start).
        self.fire(crate::events::GameEvent::JoinedParty, super::Source::Entity(uid));
        self.party_hook("party_join", i, &name, map == crate::state::OWN_MAP, self.your_party.joining);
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
        let c = &self.world.party.members[k];
        if c.sheet.level >= level || c.sheet.xp >= least {
            return;
        }
        let lacking = least - c.sheet.xp;
        self.gain_xp(Who::of(uid), lacking as i64);
    }

    /// The characters in the party now: the hero and the companions who joined (summoned creatures don't count).
    pub(super) fn party_count(&self) -> u32 {
        1 + self.world.party.members.len() as u32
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
    fn fire_left(&mut self, i: usize, link: Option<Box<Link>>, own: bool) {
        let uid = self.loaded.entities[i].uid;
        let name = self.display_name(i);
        let had = link.is_some();
        if had {
            self.loaded.entities[i].companion = link;
        }
        self.fire(crate::events::GameEvent::LeftParty, super::Source::Entity(uid));
        if had {
            self.loaded.entities[i].companion = None;
        }
        self.party_hook("party_leave", i, &name, own, false);
    }

    /// Companion `i` leaves: it stays here if this is its map, else it goes back there.
    /// `knocked_out`: it was defeated (it goes home with full HP).
    pub(super) fn dismiss(&mut self, i: usize, knocked_out: bool) {
        // (In its Wild Shape: itself again first.)
        let uid = self.loaded.entities[i].uid;
        if self.member_shape(super::who::Who::of(uid)).is_some() {
            self.revert_member(uid);
        }
        self.sent_from_fight(super::who::Who::of(uid));
        // (Its hit points are its entity's again.)
        let hp = self.hp_of(&self.loaded.entities[i]);
        let Some(link) = self.loaded.entities[i].companion.take() else { return };
        self.loaded.entities[i].own_hp = hp;
        let mut left = self.world.party.members.iter().position(|c| c.map == link.map && c.uid == link.uid).map(|k| self.world.party.members.remove(k));
        // (What it wears and carries stays with it.)
        if let Some(c) = &mut left {
            let things = crate::state::NpcItems::unpacked(&mut c.sheet);
            self.world.maps.npc_items.entry(link.map.clone()).or_default().insert(link.uid, things.clone());
            self.loaded.entities[i].person.things = things;
            self.loaded.entities[i].person.own_effects = std::mem::take(&mut c.sheet.effects);
        }
        // (The spell it concentrated on ends: nobody holds it any more.)
        if let Some((source, _)) = left.and_then(|c| c.sheet.concentration) {
            self.end_spell_of(&source);
        }
        // (It led: the hero leads again.)
        if self.world.party.leader == crate::state::WorldState::member_key(&link.map, link.uid) {
            self.world.hero_leads();
        }
        let name = self.display_name(i);
        let (pos, facing) = (self.loaded.entities[i].body.pos, self.loaded.entities[i].body.facing);
        // A member the player made has no place to go home to: it waits where it is (`waiting.rs`), unless the script
        // of the hook `party_leave` sends it elsewhere.
        if link.map == crate::state::OWN_MAP {
            self.own_member_waits(i, link.uid);
            self.fire_left(i, None, true);
            return;
        }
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
                if let Some(s) = &mut self.loaded.entities[i].routine.schedule {
                    s.current = None;
                }
                self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
                self.fire_left(i, None, false);
                return;
            }
            self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
            self.fire_left(i, Some(link), false);
            return;
        }
        // Gone home: where it is placed (its saved position is forgotten).
        if let Some(inst) = self.placed_instance(&link.map, link.uid) {
            if let Some(st) = self.world.maps.entities.get_mut(&link.map).and_then(|m| m.get_mut(&link.uid)) {
                (st.x, st.y, st.active) = (inst.x, inst.y, true);
            }
            // (One whose schedule brings it to this map, as it was when it joined here: a visitor again, off to the
            // stop of the hour.)
            if !knocked_out && link.map != self.loaded.map.name && self.visitor_again(i, &link.map, link.uid) {
                self.ui.toast(tr_ui("{} stays here.").replacen("{}", &name, 1));
                self.fire_left(i, None, false);
                return;
            }
            if link.map == self.loaded.map.name {
                let mut rt = self.build_placed(&link.map, &inst);
                rt.active = true;
                self.loaded.entities[i] = rt;
                self.place_on_schedule(i);
                self.toast_gone(&name, knocked_out);
                self.fire_left(i, None, false);
                return;
            }
        }
        // Gone from this map (the entity stays, inactive, until the map is entered again:
        // indices of the frame's loops stay valid).
        let e = &mut self.loaded.entities[i];
        e.active = false;
        e.body.moving = false;
        // (Who it is stays known, as a visitor's link: a script of its *Left the party* may send it to wait elsewhere,
        // `wait_at("self", …)`, a few frames later.)
        e.routine.visitor = Some(Box::new(super::schedule::Visitor { map: link.map.clone(), uid: link.uid, triggers: link.triggers.clone() }));
        self.toast_gone(&name, knocked_out);
        self.fire_left(i, Some(link), false);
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
        if e.companion.is_none() || order_in(&self.world, e) != Order::Passive {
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
        let mut record = self.member_of_uid(self.loaded.entities[i].uid).map(|k| &mut self.world.party.members[k]);
        let Some(l) = self.loaded.entities[i].companion.as_mut() else { return };
        if let Some(o) = order {
            *record.as_mut().map_or(&mut l.own_order, |c| &mut c.order) = o;
        }
        if let Some(s) = stay {
            match record {
                Some(c) => c.post = s.then_some([pos.x, pos.y]),
                None => l.own_post = s.then_some(pos),
            }
        }
        if stay.is_some() {
            let f = &mut self.loaded.entities[i].follow;
            (f.walker, f.goal) = Default::default();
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
            if post_in(&self.world, &self.loaded.entities[i]).is_some() {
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
                    crate::say!(Events, "Companion order: unknown order '{order}' (attack, defend, passive, stay, follow)");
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
            crate::say!(Events, "Companion order: '{target}' is no companion here");
        }
        for i in all {
            self.give_order(i, o, stay);
        }
    }

    /// Whether companion `i` is knocked down.
    pub(super) fn is_down(&self, i: usize) -> bool {
        down_in(&self.world, &self.loaded.entities[i])
    }

    /// A knocked-down companion lies still (and gets up when it lay stable after a fight and its hours are over).
    /// Returns false when it isn't down.
    fn companion_lying(&mut self, i: usize) -> bool {
        let Some(c) = record(&self.world, &self.loaded.entities[i]).filter(|c| c.down.is_some()) else { return false };
        let wake = c.wake_at.is_some_and(|t| self.world.game_hours() >= t);
        self.loaded.entities[i].body.moving = false;
        if wake {
            self.set_hp_at(i, self.hp_of(&self.loaded.entities[i]).max(1));
            self.get_up(i);
        }
        true
    }

    /// Companion `i` is down and stable when a fight ends: it lies where it fell and gets up on 1 HP after `hours`
    /// of the world's time (SRD 5.2.1, *Stabilizing*), or sooner when healed.
    pub(super) fn companion_stable(&mut self, i: usize, hours: f64) {
        let wake = self.world.game_hours() + hours;
        let name = self.display_name(i);
        self.set_hp_at(i, 0);
        let e = &mut self.loaded.entities[i];
        e.body.moving = false;
        (e.follow.walker, e.follow.goal) = Default::default();
        let (pos, uid) = (e.body.pos, e.uid);
        if let Some(k) = self.member_of_uid(uid) {
            let c = &mut self.world.party.members[k];
            (c.down, c.wake_at) = (Some([pos.x, pos.y]), Some(wake));
        }
        self.ui.toast(tr_ui("{} is stable and comes to in a few hours.").replacen("{}", &name, 1));
    }

    /// Companion `i` lies at 0 HP outside a fight, its death saves not over (`turns/dying.rs`): it stays where it fell.
    pub(super) fn companion_falls(&mut self, i: usize) {
        let e = &mut self.loaded.entities[i];
        (e.body.moving, e.body.move_target) = (false, None);
        (e.follow.walker, e.follow.goal) = Default::default();
        let (pos, uid) = (e.body.pos, e.uid);
        if let Some(k) = self.member_of_uid(uid) {
            let c = &mut self.world.party.members[k];
            (c.down, c.wake_at) = (Some([pos.x, pos.y]), None);
        }
    }

    /// Companion `i` is a fighter now, or up: the fight says whether it is down.
    pub(super) fn companion_down_no_more(&mut self, i: usize) {
        if let Some(k) = self.member_of_uid(self.loaded.entities[i].uid) {
            let c = &mut self.world.party.members[k];
            (c.down, c.wake_at) = (None, None);
        }
    }

    /// After healing character `i`: a knocked-down companion with HP again gets up.
    pub(super) fn companion_healed(&mut self, i: usize) {
        if self.is_down(i) && self.hp_of(&self.loaded.entities[i]) > 0 {
            self.get_up(i);
        }
    }

    fn get_up(&mut self, i: usize) {
        let name = self.display_name(i);
        let e = &mut self.loaded.entities[i];
        e.fighter.invuln = 1.0;
        self.companion_down_no_more(i);
        self.ui.toast(tr_ui("{} gets back up.").replacen("{}", &name, 1));
    }

    /// Names of the knocked-down companions on this map (leaving asks about them).
    pub(super) fn downed_companions(&self) -> Vec<usize> {
        (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.is_down(i)).collect()
    }

    /// Entity `c` as an enemy's target, when it is a living companion that can be hurt now: its
    /// feet and the middle of its body.
    pub(super) fn companion_target(&self, c: usize) -> Option<(Vec2, Vec2)> {
        self.loaded.entities.get(c).filter(|e| is_hurtable_companion(&self.world, e)).map(|e| (e.body.pos, o_mid(e)))
    }

    /// Living companions that can be hurt (enemies go for them too): index and body middle.
    pub(super) fn companion_targets(&self) -> Vec<(usize, Vec2)> {
        (0..self.loaded.entities.len()).filter(|&i| is_hurtable_companion(&self.world, &self.loaded.entities[i])).map(|i| (i, o_mid(&self.loaded.entities[i]))).collect()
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
                let down = if down_in(&self.world, e) { ":down" } else { "" };
                let order = Some(order_in(&self.world, e)).filter(|o| *o != Order::Attack).map_or(String::new(), |o| format!(":{}", o.id()));
                let stay = if post_in(&self.world, e).is_some() { ":stay" } else { "" };
                let fighting = if l.is_some_and(|l| l.fighting) { ":fighting" } else { "" };
                let magic = self.companion_magic_status(i);
                // (Its Heroic Inspiration, 0.44: held, or armed to be spent.)
                let who = e.who();
                let inspired = if !self.holds_inspiration(who) { "" } else if self.settings.keep_inspiration && self.inspiration_is_armed(who) { ":inspiration_armed" } else { ":inspiration" };
                // (Its hit dice left / all and its temporary hit points, 0.44; a summoned creature has none.)
                let own = l.is_some_and(|l| !l.map.is_empty());
                let hd = if own { let (left, all) = self.hit_dice_count(who); format!(":hd={left}/{all}") } else { String::new() };
                let temp = self.temp_hp_of(who);
                let temp = if own && temp > 0 { format!(":temp={temp}") } else { String::new() };
                // (The spell it concentrates on, 0.45.)
                let conc = self.concentration_of(who).map_or(String::new(), |c| format!(":conc={}", c.split('@').next().unwrap_or_default()));
                format!("{name}:{}/{}{down}{order}{stay}{fighting}{inspired}{hd}{temp}{conc}{magic}@{},{}", self.hp_of(e), e.max_hp, t.0, t.1)
            })
            .collect()
    }
}

/// Turns a summoned creature into a companion with the runtime uid `uid`, played by the AI (not saved: it isn't
/// in `WorldState.party.members`).
pub(super) fn make_summoned(rt: &mut RtEntity, uid: u32) {
    make_companion(rt, "", Vec::new(), uid);
    if let Some(l) = rt.companion.as_mut() {
        l.ai = true;
        // (Its own uid: a summon has no placed self.)
        l.uid = rt.uid;
    }
}

impl Game {
    /// The next free runtime uid of a summoned creature on this map.
    pub(super) fn next_summon_uid(&self) -> u32 {
        self.loaded.entities.iter().filter(|e| (SUMMON_UID_BASE..super::schedule::VISITOR_UID_BASE).contains(&e.uid)).map(|e| e.uid + 1).max().unwrap_or(SUMMON_UID_BASE)
    }

    /// The index in `world.companions` of the party member with the runtime uid `uid` (on this map or not).
    pub(super) fn member_of_uid(&self, uid: u32) -> Option<usize> {
        let n = uid.checked_sub(COMPANION_UID_BASE)?;
        self.world.party.members.iter().position(|c| c.number == n)
    }

    /// The state the hero or party member `who` is played with (its class, slots, contagions…); `None` for anyone who isn't in
    /// the party. A member's conditions and coating are its entity's while it is on this map (`who_conditions`), not the
    /// `effects` and `coating` here.
    pub(super) fn sheet(&self, who: Who) -> Option<&CharacterState> {
        match who.npc() {
            None => Some(&self.world.hero),
            Some(uid) => self.member_of_uid(uid).map(|k| &self.world.party.members[k].sheet),
        }
    }

    /// [`Game::sheet`], to change it.
    pub(super) fn sheet_mut(&mut self, who: Who) -> Option<&mut CharacterState> {
        match who.npc() {
            None => Some(&mut self.world.hero),
            Some(uid) => self.member_of_uid(uid).map(|k| &mut self.world.party.members[k].sheet),
        }
    }

    /// Whether `who` goes with the hero on this map: the hero, a party member, a summoned creature.
    pub(super) fn in_party(&self, who: Who) -> bool {
        who.is_hero() || self.loaded.entities.who(who).is_some_and(|e| e.companion.is_some())
    }

    /// Whom a rest counts for: the hero, the party members on this map, after a long one those elsewhere too.
    pub(super) fn who_rests(&self, long: bool) -> Vec<Who> {
        let here = |uid: u32| self.loaded.entities.iter().any(|e| e.uid == uid && e.companion.is_some());
        let members = self.world.party.members.iter().map(member_uid).filter(|uid| long || here(*uid));
        // (A mummy lord's curse: a long rest gives its bearer nothing; an incubus's: a short one doesn't.)
        let cursed = |w: &Who| crate::srd::conditions::curses(self.who_conditions(*w)).any(|d| if long { d.no_rest } else { d.no_short_rest });
        std::iter::once(Who::HERO).chain(members.map(Who::of)).filter(|w| !cursed(w)).collect()
    }
}

/// The runtime uid of party member `c` (by its number: `WorldState::add_member`).
pub(super) fn member_uid(c: &Companion) -> u32 {
    COMPANION_UID_BASE + c.number
}

/// Turns a placed character's runtime entity into a companion with the runtime uid `uid`.
pub(super) fn make_companion(rt: &mut RtEntity, map: &str, triggers: Vec<Trigger>, uid: u32) {
    let home_uid = rt.uid;
    rt.uid = uid;
    rt.active = true;
    rt.away = false;
    rt.routine.patrol = None;
    rt.routine.schedule = None;
    // (A visitor no more: its schedule's stops wait until it leaves the party.)
    rt.routine.visitor = None;
    rt.body.move_target = None;
    // The player walks through companions (they never block a corridor).
    rt.solid = false;
    rt.follow = Default::default();
    rt.companion = Some(Box::new(Link {
        map: map.to_string(),
        uid: home_uid,
        triggers,
        own_order: Default::default(),
        own_post: None,
        fighting: false,
        ai: false,
        carried: 0.0,
        capacity: 0.0,
        load: Default::default(),
        own_look: None,
    }));
}

/// What a member's contagions took of its hit point maximum stays taken (0.44): `rt` just built, `sheet` its sheet.
pub(super) fn less_lost(rt: &mut RtEntity, sheet: &CharacterState) {
    let lost: i32 = sheet.diseases.iter().map(|d| d.hp_lost).sum();
    if lost > 0 {
        rt.max_hp = (rt.max_hp - lost).max(1);
    }
}

/// Whether companion `e` is knocked down (a summoned creature never is: it vanishes at 0 hit points).
pub(super) fn down_in(world: &WorldState, e: &RtEntity) -> bool {
    record(world, e).is_some_and(|c| c.down.is_some())
}

/// Whether `e` is a companion on its feet.
pub(super) fn up_in(world: &WorldState, e: &RtEntity) -> bool {
    e.companion.is_some() && !down_in(world, e)
}

/// How companion `e` fights: the order the player gave it.
pub(super) fn order_in(world: &WorldState, e: &RtEntity) -> Order {
    record(world, e).map(|c| c.order).or(e.companion.as_ref().map(|l| l.own_order)).unwrap_or_default()
}

/// Where companion `e` waits when it was told to stay (world pixels; None: it follows).
pub(super) fn post_in(world: &WorldState, e: &RtEntity) -> Option<Vec2> {
    match record(world, e) {
        Some(c) => c.post.map(|[x, y]| vec2(x, y)),
        None => e.companion.as_ref()?.own_post,
    }
}

fn is_hurtable_companion(world: &WorldState, e: &RtEntity) -> bool {
    e.active && up_in(world, e) && e.max_hp > 0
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
        self.world.story.vars.remove(LEAVE_ANSWER);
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
        self.events.runner.push(&[ask], &crate::events::runner::ActionCtx::default());
        self.party.leaving = Some((map.to_string(), arrival));
    }

    /// Goes on with a map change once "Leave … behind?" is answered.
    pub(super) fn update_leaving(&mut self, dt: f32) {
        self.party.leave_hold = (self.party.leave_hold - dt).max(0.0);
        if self.party.leaving.is_none() || self.events.runner.busy() || self.ui.dialog_open() {
            return;
        }
        let Some((map, arrival)) = self.party.leaving.take() else { return };
        if self.world.story.vars.remove(LEAVE_ANSWER) == Some(0) {
            for i in self.downed_companions() {
                self.dismiss(i, true);
            }
            self.transition(&map, arrival);
        } else {
            self.party.leave_hold = 1.5;
        }
    }

    /// A knocked-down companion: lying on its side where it fell, greyed.
    pub(super) fn draw_downed(&self, e: &RtEntity) -> bool {
        if !e.person.appearance.has_look() {
            return false;
        }
        let grey = Color::new(0.62, 0.62, 0.7, 1.0);
        // Its `die` clip played as it fell, then its last frame (`bodies.rs`).
        if self.die_len(&e.person.appearance).is_some() {
            let gear = self.character_gear(self.shown_gear(e), &e.person.carrying, None);
            return self.draw_fallen(&e.person.appearance, gear, false, e.body.facing, e.lying.fall.map_or(0.0, |f| f.t), e.body.pos, grey, false);
        }
        let (_, fh) = self.character_frame_size(&e.person.appearance);
        let u = self.u();
        draw_ellipse(e.body.pos.x, e.body.pos.y - 2.0 * u, fh * 0.45, 4.0 * u, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
        let center = e.body.pos - vec2(0.0, 6.0 * u);
        match self.model_cell(&e.person.appearance, &super::paperdoll::Gear::default(), (Facing::Down, super::paperdoll::Anim::Idle(0))) {
            Some(cell) => {
                self.assets.models.draw_rotated(&cell, center, -std::f32::consts::FRAC_PI_2, self.look_size(&e.person.appearance), grey);
                true
            }
            None => false,
        }
    }
}
