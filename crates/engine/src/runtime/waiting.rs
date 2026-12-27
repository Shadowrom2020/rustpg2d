//! Characters waiting for the party, joining from afar and the members the player made (0.44).
//!
//! - **Waiting** (`WorldState.party.waiting`): a script's `wait_at(target, map, spawn)` (in a character's *Left the party*,
//!   or anywhere) sends a character who isn't in the party to wait at a map's spawn point: from then on it stands there
//!   (built on that map as a visitor is, from its placement, its schedule off) and its placement stays away, until it
//!   joins again. A member the player made who leaves waits where it left, at its spot.
//! - **Joining from afar**: `join_party(name)` (`Action::Companion`) asks a character on this map first; else a waiting
//!   character, a member the player made, or a character placed on any map, by name or definition id: it comes to the
//!   hero and joins ([`Game::join_placed`]).
//! - **The members the player made** (`WorldState.party.own_members`): a definition each, the game's own (registered in the
//!   database as the dead members' bodies are), placed nowhere: their key is `@own:N` ([`OWN_MAP`]), and every party
//!   system finds them through [`Game::placed_instance`] as it finds a placed member.
//! - **Talking to one who waits**: a waiting character without talk of its own is asked whether it rejoins (the engine's
//!   words), unless a function of the hook `waiting_talk` says it handles it.
//! - **Sent home** ([`Game::send_home`], the *Send home* action, 0.46): the same as waiting, but for nobody: it stands at the spot (or
//!   uses the furniture) named, healed and calm if so asked, until an hour of the clock, then goes on with its day.
//! - The hooks `party_join` / `party_leave` run for every member who joins or leaves (a member the player made has no
//!   events of its own).

use gfx::prelude::*;

use super::schedule::Visitor;
use super::{Game, Mover, RtEntity};
use crate::entity::{EntityInstance, EntityKind};
use crate::lang::tr_ui;
use crate::map::{Map, ZoneKind};
use crate::state::{own_def_id, OwnMember, WaitAsk, Waiting, OWN_MAP};

/// What the project's other maps hold, read from their files once a game (map files don't change while it runs).
#[derive(Default)]
pub(super) struct OtherMaps {
    /// Scheduled characters that visit other maps (found in all maps once).
    pub(super) visitors: Option<Vec<super::schedule::VisitorDef>>,
    /// Every character placed on any map of the project (`waiting.rs`: joining from afar), read once.
    pub(super) characters: Option<Vec<PlacedChar>>,
    /// Placed entities of other maps read from disk for companions (`placed_instance`), once
    /// per game: map files don't change while it runs.
    pub(super) placed: std::cell::RefCell<std::collections::HashMap<(String, u32), Option<crate::entity::EntityInstance>>>,
    /// The maps each map's exits lead to (read once per map, for the quest markers' routes).
    pub(super) links: std::collections::HashMap<String, Vec<String>>,
}

/// Runtime uids of waiting characters (`WAITING_UID_BASE + k`), apart from visitors and furniture.
pub(super) const WAITING_UID_BASE: u32 = 0x5A00_0000;
const _: () = assert!(super::schedule::VISITOR_UID_BASE < WAITING_UID_BASE && WAITING_UID_BASE < crate::state::FURNITURE_UID_BASE);

/// The variable the "Ask … to join again?" choice answers into.
const REJOIN_ANSWER: &str = "_rejoin_answer";

/// A character placed on a map of the project (read once from every map: [`Game::placed_chars`]).
#[derive(Clone, Debug)]
pub(super) struct PlacedChar {
    pub map: String,
    pub uid: u32,
    pub name: String,
    pub def: String,
}

impl Game {
    /// Every character placed on any map of the project (read once a game: a map's placements don't change in play).
    pub(super) fn placed_chars(&mut self) -> &[PlacedChar] {
        if self.other_maps.characters.is_none() {
            let mut out = Vec::new();
            for name in self.project.list_maps() {
                let map = if self.loaded.map.name == name { Ok(self.loaded.map.clone()) } else { self.project.load_map(&name) };
                let Ok(map) = map else { continue };
                out.extend(map.entities.iter().filter(|e| e.kind == EntityKind::Character).map(|e| PlacedChar { map: name.clone(), uid: e.uid, name: e.name.clone(), def: e.def.clone() }));
            }
            self.other_maps.characters = Some(out);
        }
        self.other_maps.characters.as_deref().unwrap_or_default()
    }

    /// The placed instance of the member the player made as `uid` (placed nowhere: made from its definition).
    pub(super) fn own_instance(&self, uid: u32) -> Option<EntityInstance> {
        let m = self.world.party.own_members.iter().find(|m| m.uid == uid)?;
        let mut e = EntityInstance::new(uid, EntityKind::Character, &own_def_id(uid), 0.0, 0.0);
        e.name = m.def.name.clone();
        Some(e)
    }

    /// The definitions of the members the player made, in the database as the project's own (a new game, a loaded one).
    pub(super) fn sync_own_defs(&mut self) {
        let prefix = own_def_id(0);
        let prefix = prefix.trim_end_matches('0');
        self.project.db.characters.retain(|d| !d.id.starts_with(prefix));
        let made: Vec<crate::defs::CharacterDef> = self.world.party.own_members.iter().map(|m| crate::defs::CharacterDef { id: own_def_id(m.uid), ..m.def.clone() }).collect();
        self.project.db.characters.extend(made);
        self.project.db.reindex();
    }

    /// A member the player made on *Your party* (0.44) becomes one of the game's: its uid, its definition. Returns its uid.
    pub(super) fn new_own_member(&mut self, made: OwnMember) -> u32 {
        let uid = self.world.party.own_members.iter().map(|m| m.uid).max().unwrap_or(0) + 1;
        self.world.party.own_members.push(OwnMember { uid, def: crate::defs::CharacterDef { id: own_def_id(uid), ..made.def }, ..made });
        self.sync_own_defs();
        uid
    }

    /// The runtime entities of the characters waiting on `map` (entering it).
    pub(super) fn build_waiting(&self, map: &Map) -> Vec<RtEntity> {
        let mut out = Vec::new();
        let mut at_spawn: Vec<String> = Vec::new();
        for (k, w) in self.world.party.waiting.iter().enumerate().filter(|(_, w)| w.at_map == map.name) {
            let n = at_spawn.iter().filter(|s| **s == w.spawn).count();
            at_spawn.push(w.spawn.clone());
            let pos = self.waiting_pos(w, map, n);
            if let Some(rt) = self.waiting_entity(w, WAITING_UID_BASE + k as u32, pos) {
                out.push(rt);
            }
        }
        out
    }

    /// Where a waiting character stands on `map`: where it left, else beside the spawn point (the `n`-th waiting there
    /// a tile further, left and right in turn: the hero arrives on the spawn point itself).
    fn waiting_pos(&self, w: &Waiting, map: &Map, n: usize) -> Vec2 {
        if let Some([x, y]) = w.pos {
            return vec2(x, y);
        }
        let ts = self.ts();
        if w.home && map.spawn_point(&w.spawn).is_none() {
            if let Some(e) = map.entities.iter().find(|e| e.kind == EntityKind::Prop && e.name == w.spawn && !w.spawn.is_empty()) {
                return vec2(e.x, e.y);
            }
            if let Some((x, y)) = w.spawn.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))) {
                return self.tile_spot((x, y));
            }
        }
        let zone = map.spawn_point(&w.spawn).or_else(|| map.zones.iter().find(|z| matches!(z.kind, ZoneKind::Spawn)));
        let at = zone.map_or(vec2(map.width as f32 * ts / 2.0, map.height as f32 * ts / 2.0), |z| z.arrival_point(ts));
        let step = (n / 2 + 1) as f32 * if n.is_multiple_of(2) { 1.0 } else { -1.0 };
        at + vec2(step * ts, 0.0)
    }

    /// The runtime entity of a waiting character: built from its placement as a visitor is (its look, items and
    /// triggers come along), standing at `pos` with its schedule and patrol off.
    fn waiting_entity(&self, w: &Waiting, uid: u32, pos: Vec2) -> Option<RtEntity> {
        let inst = self.placed_instance(&w.map, w.uid)?;
        let mut rt = self.build_placed(&w.map, &inst);
        rt.uid = uid;
        rt.routine.visitor = Some(Box::new(Visitor { map: w.map.clone(), uid: w.uid, triggers: inst.triggers.clone() }));
        rt.routine.schedule = None;
        rt.routine.patrol = None;
        (rt.active, rt.hidden, rt.away, rt.lying.in_chasm) = (true, false, false, None);
        (rt.body.pos, rt.home) = (pos, pos);
        if let Some(hp) = w.hp {
            rt.own_hp = hp.clamp(1, rt.max_hp.max(1));
        }
        Some(rt)
    }

    /// One sent home (entity `i`) uses the furniture its spot names, if it names some that is free.
    fn settle_home(&mut self, i: usize) {
        let Some((map, uid)) = self.home_of(i) else { return };
        let Some(spot) = self.world.party.waiting.iter().find(|w| w.home && w.map == map && w.uid == uid).map(|w| w.spawn.clone()) else { return };
        let named = |e: &RtEntity| e.active && e.kind == EntityKind::Prop && e.name == spot;
        let usable = !spot.is_empty() && self.loaded.entities.iter().any(|e| named(e) && self.project.db.prop(&e.def).is_some_and(|d| d.use_spot.is_some()));
        if usable && self.loaded.map.spawn_point(&spot).is_none() {
            self.npc_use_furniture(i, &spot);
        }
    }

    /// A uid for one more waiting character on this map.
    fn next_waiting_uid(&self) -> u32 {
        self.loaded.entities.iter().filter(|e| (WAITING_UID_BASE..crate::state::FURNITURE_UID_BASE).contains(&e.uid)).map(|e| e.uid + 1).max().unwrap_or(WAITING_UID_BASE)
    }

    /// Entering a map: the characters waiting here on free spots (a spawn point's neighbours may be walls).
    pub(super) fn place_waiting(&mut self) {
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if !(WAITING_UID_BASE..crate::state::FURNITURE_UID_BASE).contains(&e.uid) || e.companion.is_some() || !e.active {
                continue;
            }
            let spot = self.free_spot(&e.body, e.body.pos, Mover::itself(e.who()));
            let e = &mut self.loaded.entities[i];
            (e.body.pos, e.home) = (spot, spot);
            self.occupy(i);
            self.settle_home(i);
        }
    }

    /// Where character `i` is placed (its map and uid there): a member's, a visitor's or a waiting one's home, else (a
    /// placed character of this map) this map. None for what isn't a placed character.
    pub(super) fn home_of(&self, i: usize) -> Option<(String, u32)> {
        let e = self.loaded.entities.get(i)?;
        if let Some(l) = &e.companion {
            return (!l.map.is_empty()).then(|| (l.map.clone(), l.uid));
        }
        if let Some(v) = &e.routine.visitor {
            return Some((v.map.clone(), v.uid));
        }
        (e.kind == EntityKind::Character && e.spawned_by.is_none() && e.uid < super::companions::COMPANION_UID_BASE).then(|| (self.loaded.map.name.clone(), e.uid))
    }

    /// Entity `j` is the character placed as `uid` on `map` (not as a party member).
    fn is_placed_one(&self, j: usize, map: &str, uid: u32) -> bool {
        self.loaded.entities[j].companion.is_none() && self.home_of(j).is_some_and(|(m, u)| m == map && u == uid)
    }

    /// `join_party(target)` for one who isn't on this map (`Action::Companion`): a waiting character, a member the
    /// player made, or a character placed on any map, by name or definition id. False: nobody of that name.
    pub(super) fn join_anywhere(&mut self, target: &str) -> bool {
        let t = target.trim();
        if t.is_empty() || t == "self" {
            return false;
        }
        if let Some(w) = self.world.waiting_named(t).cloned() {
            return self.join_placed(&w.map, w.uid);
        }
        if let Some(uid) = self.world.own_named(t).map(|m| m.uid) {
            return self.join_placed(OWN_MAP, uid);
        }
        let found = self.placed_chars().to_vec();
        let world = &self.world;
        let free = |p: &&PlacedChar| !world.with_party(&p.map, p.uid);
        let by_name = found.iter().filter(free).find(|p| p.name.eq_ignore_ascii_case(t)).or_else(|| found.iter().filter(free).find(|p| p.def == t)).cloned();
        match by_name {
            Some(p) => self.join_placed(&p.map, p.uid),
            None => false,
        }
    }

    /// The character placed as `uid` on `map` ([`OWN_MAP`]: a member the player made) joins the party from wherever it
    /// is: here as it stands, else it comes to the hero's side. True when it is a member now.
    pub(super) fn join_placed(&mut self, map: &str, uid: u32) -> bool {
        if self.world.is_companion(map, uid) {
            return true;
        }
        if self.world.party.dead.iter().any(|d| d.member.map == map && d.member.uid == uid) {
            crate::say!(Game, "Companion: {map}#{uid} is dead and can't join");
            return false;
        }
        // On this map already (placed here, visiting, waiting here): it joins as it stands, shown again if it was away.
        let here = (0..self.loaded.entities.len()).filter(|&j| self.is_placed_one(j, map, uid)).max_by_key(|&j| self.loaded.entities[j].active);
        let i = match here {
            Some(j) => {
                let e = &mut self.loaded.entities[j];
                if !e.active || e.away || e.hidden {
                    (e.active, e.away, e.hidden) = (true, false, false);
                    e.routine.schedule = None;
                    let spot = self.free_spot(&self.loaded.entities[j].body, self.player().pos, Mover::itself(self.loaded.entities[j].who()));
                    let e = &mut self.loaded.entities[j];
                    (e.body.pos, e.home) = (spot, spot);
                    self.occupy(j);
                }
                j
            }
            None => {
                let Some(inst) = self.placed_instance(map, uid) else {
                    crate::say!(Game, "Companion: {map}#{uid} is placed nowhere; it can't join");
                    return false;
                };
                if inst.kind != EntityKind::Character {
                    return false;
                }
                let w = Waiting { map: map.to_string(), uid, ..Default::default() };
                let Some(mut rt) = self.waiting_entity(&w, self.next_waiting_uid(), self.player().pos) else { return false };
                let spot = self.free_spot(&rt.body, self.player().pos, Mover::itself(rt.who()));
                (rt.body.pos, rt.home) = (spot, spot);
                self.loaded.entities.push(rt);
                let j = self.loaded.entities.len() - 1;
                self.occupy(j);
                j
            }
        };
        self.recruit(i);
        let joined = self.world.is_companion(map, uid);
        // (Refused, a full party: one who came from afar goes again.)
        if !joined && here.is_none() {
            self.loaded.entities[i].active = false;
        }
        joined
    }

    /// Member `i`, one the player made (`uid`), leaves the party: it waits where it is (a waiting character of this map,
    /// saved), or another place a script of *Left the party* names.
    pub(super) fn own_member_waits(&mut self, i: usize, uid: u32) {
        let (pos, facing) = (self.loaded.entities[i].body.pos, self.loaded.entities[i].body.facing);
        let name = self.display_name(i);
        let w = Waiting { map: OWN_MAP.into(), uid, name: name.clone(), at_map: self.loaded.map.name.clone(), pos: Some([pos.x, pos.y]), ..Default::default() };
        self.world.party.waiting.retain(|x| !(x.map == OWN_MAP && x.uid == uid));
        self.world.party.waiting.push(w.clone());
        let Some(mut rt) = self.waiting_entity(&w, self.next_waiting_uid(), pos) else { return };
        rt.body.facing = facing;
        self.loaded.entities[i] = rt;
        self.occupy(i);
        self.ui.toast(tr_ui("{} waits here.").replacen("{}", &name, 1));
    }

    /// The hooks `party_join` / `party_leave` (0.44): `#{name, own, map, start, def}` for every member `i` who joins or
    /// leaves (`start`: it joins as one of the members picked on *Your party*, at a new game's start; `def`: its
    /// character definition's id).
    pub(super) fn party_hook(&mut self, hook: &str, i: usize, name: &str, own: bool, start: bool) {
        if !self.hooked(hook) {
            return;
        }
        let map = self.loaded.map.name.clone();
        let def = self.loaded.entities.get(i).map(|e| e.def.clone()).unwrap_or_default();
        self.hook(hook, crate::hooks::map([("name", name.into()), ("own", own.into()), ("map", map.into()), ("start", start.into()), ("def", def.into())]));
    }

    /// Every frame: the characters scripts sent to wait (`wait_at`), and a waiting character's answer whether it joins.
    pub(super) fn update_waiting(&mut self) {
        for ask in std::mem::take(&mut self.world.asks.waits) {
            self.apply_wait(ask);
        }
        self.homes_over();
        if self.party.rejoin_ask.is_none() || self.events.runner.busy() || self.ui.dialog_open() {
            return;
        }
        let Some((map, uid)) = self.party.rejoin_ask.take() else { return };
        if self.world.story.vars.remove(REJOIN_ANSWER) == Some(0) {
            self.join_placed(&map, uid);
        }
    }

    /// Who a `wait_at` names: its placement (map, uid) and name. "self" is the script's owner; a name is looked for
    /// here, among those who wait, the members the player made, the party and on every map.
    fn wait_target(&mut self, target: &str, owner: Option<u32>) -> Option<(String, u32, String)> {
        let t = target.trim();
        let named = |g: &Game, i: usize| -> Option<(String, u32, String)> {
            let (m, u) = g.home_of(i)?;
            Some((m, u, g.display_name(i)))
        };
        if t.is_empty() || t == "self" {
            let i = self.loaded.entities.iter().position(|e| Some(e.uid) == owner)?;
            return named(self, i);
        }
        if let Some(i) = self.loaded.entities.iter().position(|e| e.name.eq_ignore_ascii_case(t) && e.kind == EntityKind::Character && e.active) {
            if let Some(x) = named(self, i) {
                return Some(x);
            }
        }
        if let Some(w) = self.world.waiting_named(t) {
            return Some((w.map.clone(), w.uid, w.name.clone()));
        }
        if let Some(m) = self.world.own_named(t) {
            return Some((OWN_MAP.into(), m.uid, m.def.name.clone()));
        }
        if let Some(c) = self.world.party.members.iter().find(|c| c.name.eq_ignore_ascii_case(t)) {
            return Some((c.map.clone(), c.uid, c.name.clone()));
        }
        let p = self.placed_chars().iter().find(|p| p.name.eq_ignore_ascii_case(t) || p.def == t).cloned()?;
        let name = if p.name.is_empty() { self.project.db.character(&p.def).map_or(p.def.clone(), |d| d.name.clone()) } else { p.name.clone() };
        Some((p.map, p.uid, name))
    }

    /// `wait_at`: the character waits from now on at the map's spawn point (its placement away; here or there).
    fn apply_wait(&mut self, ask: WaitAsk) {
        let Some((map, uid, name)) = self.wait_target(&ask.target, ask.owner) else {
            crate::say!(Script, "wait_at: '{}' is no character this game knows", ask.target);
            return;
        };
        if self.world.is_companion(&map, uid) {
            crate::say!(Script, "wait_at: '{name}' is in the party: leave_party(\"{name}\") first");
            return;
        }
        if self.world.party.dead.iter().any(|d| d.member.map == map && d.member.uid == uid) {
            crate::say!(Script, "wait_at: '{name}' is dead");
            return;
        }
        let to = if ask.map.trim().is_empty() { self.loaded.map.name.clone() } else { ask.map.trim().to_string() };
        if to != self.loaded.map.name && !self.project.list_maps().contains(&to) {
            crate::say!(Script, "wait_at: there is no map '{to}'");
            return;
        }
        self.waits_at(Waiting { map, uid, name, at_map: to, spawn: ask.spawn.trim().to_string(), ..Default::default() });
    }

    /// The placed character `w` is from now on where it says, here or on another map.
    fn waits_at(&mut self, w: Waiting) {
        let (map, uid, to) = (w.map.clone(), w.uid, w.at_map.clone());
        self.world.party.waiting.retain(|x| !(x.map == map && x.uid == uid));
        self.world.party.waiting.push(w.clone());
        // Who stands here now goes (its placement, a visitor, one waiting here before)…
        for j in 0..self.loaded.entities.len() {
            if self.is_placed_one(j, &map, uid) {
                let e = &mut self.loaded.entities[j];
                (e.active, e.away, e.body.moving) = (false, true, false);
                e.routine.schedule = None;
                e.routine.patrol = None;
            }
        }
        // … and stands at the spawn point when that is on this map.
        if to == self.loaded.map.name {
            let n = self.world.party.waiting.iter().filter(|x| x.at_map == to && x.spawn == w.spawn).count() - 1;
            let pos = self.waiting_pos(&w, &self.loaded.map, n);
            if let Some(mut rt) = self.waiting_entity(&w, self.next_waiting_uid(), pos) {
                let spot = self.free_spot(&rt.body, pos, Mover::itself(rt.who()));
                (rt.body.pos, rt.home) = (spot, spot);
                self.loaded.entities.push(rt);
                let j = self.loaded.entities.len() - 1;
                self.occupy(j);
                self.settle_home(j);
            }
        }
    }

    /// The *Send home* action (`send_home` in scripts): character `target` goes to `place` (map, spot), out of the fight it may be in,
    /// and stays there until the clock next shows `until`. `heal`: whole again; `calm`: no longer hostile for an attack.
    pub(super) fn send_home(&mut self, target: &str, owner: Option<u32>, (map, spot): (&str, &str), until: Option<f32>, heal: bool, calm: bool) {
        let Some((home, uid, name)) = self.wait_target(target, owner) else {
            crate::say!(Events, "Send home: '{target}' is no character this game knows");
            return;
        };
        if self.world.is_companion(&home, uid) || self.world.party.dead.iter().any(|d| d.member.map == home && d.member.uid == uid) {
            crate::say!(Events, "Send home: '{name}' is in the party");
            return;
        }
        let to = if map.trim().is_empty() { self.loaded.map.name.clone() } else { map.trim().to_string() };
        if to != self.loaded.map.name && !self.project.list_maps().contains(&to) {
            crate::say!(Events, "Send home: there is no map '{to}'");
            return;
        }
        let here = (0..self.loaded.entities.len()).find(|&j| self.loaded.entities[j].active && self.is_placed_one(j, &home, uid));
        let mut hp = None;
        if let Some(j) = here {
            let who = self.loaded.entities[j].who();
            if self.loaded.entities[j].lying.corpse.is_some() {
                crate::say!(Events, "Send home: '{name}' is dead");
                return;
            }
            self.npc_stand_up(j);
            if calm {
                self.turn_hostile(j, false);
            }
            if !heal {
                hp = Some(self.hp_of(&self.loaded.entities[j]).max(1));
            }
            self.sent_from_fight(who);
        } else if calm {
            self.world.maps.turned.remove(&format!("{home}/{uid}"));
        }
        let until = until.map(|h| {
            let (now, hour) = (self.world.total_hours(), self.world.clock.hour);
            let left = (h - hour).rem_euclid(24.0);
            // (Not within the hour: the next day's then.)
            now + if left < 1.0 { left + 24.0 } else { left } as f64
        });
        self.waits_at(Waiting { map: home, uid, name, at_map: to, spawn: spot.trim().to_string(), home: true, until, hp, ..Default::default() });
    }

    /// Forgets those sent home whose hour has come, before the entities of a map are made. Returns them.
    pub(super) fn homes_due(&mut self) -> Vec<Waiting> {
        let now = self.world.total_hours();
        let list = &mut self.world.party.waiting;
        if !list.iter().any(|w| w.home && w.until.is_some_and(|t| t <= now)) {
            return Vec::new();
        }
        let (due, stay) = std::mem::take(list).into_iter().partition(|w| w.home && w.until.is_some_and(|t| t <= now));
        *list = stay;
        due
    }

    /// Every frame: those sent home whose hour has come go on with their day, here or gone from here.
    fn homes_over(&mut self) {
        if self.fight.is_some() || self.events.runner.busy() {
            return;
        }
        let due = self.homes_due();
        if due.is_empty() {
            return;
        }
        for w in due {
            let standing = (0..self.loaded.entities.len()).find(|&j| self.loaded.entities[j].active && self.is_placed_one(j, &w.map, w.uid));
            if w.map == self.loaded.map.name {
                // Placed here: its placement as it is on entering the map, at the stop of the hour.
                if let Some(j) = standing {
                    self.npc_stand_up(j);
                    self.loaded.entities[j].active = false;
                    self.loaded.entities[j].routine.visitor = None;
                }
                let Some(inst) = self.placed_instance(&w.map, w.uid) else { continue };
                let rt = self.build_placed(&w.map, &inst);
                let j = match self.uid_index(w.uid) {
                    Some(j) => {
                        self.loaded.entities[j] = rt;
                        j
                    }
                    None => {
                        self.loaded.entities.push(rt);
                        self.loaded.entities.len() - 1
                    }
                };
                self.occupy(j);
                self.place_on_schedule(j);
            } else if let Some(j) = standing {
                self.npc_stand_up(j);
                if !self.visitor_again(j, &w.map, w.uid) {
                    self.loaded.entities[j].active = false;
                }
            }
        }
        self.refresh_hostility();
    }

    /// Character `i` waits for the party on this map (`WorldState.party.waiting`).
    pub(super) fn waits_here(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.companion.is_none() && e.routine.visitor.as_ref().is_some_and(|v| self.world.party.waiting.iter().any(|w| !w.home && w.map == v.map && w.uid == v.uid))
    }

    /// Talking to character `i` who waits for the party and has no talk of its own: the engine asks whether it joins
    /// again (unless a function of the hook `waiting_talk` handles it). True when that was done (nothing else to say).
    pub(super) fn ask_rejoin(&mut self, i: usize) -> bool {
        if !self.waits_here(i) || self.listens(i, |t| matches!(t, crate::events::TriggerOn::Interact)) {
            return false;
        }
        let Some((map, uid)) = self.home_of(i) else { return false };
        let name = self.display_name(i);
        if self.hooked("waiting_talk") {
            let m = self.hook("waiting_talk", crate::hooks::map([("name", name.clone().into()), ("own", (map == OWN_MAP).into()), ("cancel", false.into())]));
            if crate::hooks::flag(&m, "cancel") {
                return true;
            }
        }
        self.world.story.vars.remove(REJOIN_ANSWER);
        let ask = crate::events::Action::Choice {
            speaker: name.clone(),
            text: tr_ui("Shall I join you again?").into_owned(),
            options: vec![tr_ui("Yes, join us.").into_owned(), tr_ui("Not now.").into_owned()],
            var: REJOIN_ANSWER.into(),
            shown_if: Vec::new(),
        };
        self.events.runner.push(&[ask], &crate::events::runner::ActionCtx::default());
        self.party.rejoin_ask = Some((map, uid));
        true
    }

    /// For `status()`: the waiting characters, `NAME@MAP:SPAWN` (at a spawn point) or `NAME@MAP:X,Y` (where it left,
    /// its tile), `-` for none. A space in a name as `_`.
    pub(super) fn waiting_status(&self) -> String {
        let ts = self.ts();
        let list: Vec<String> = self
            .world
            .party.waiting
            .iter()
            .map(|w| {
                let at = match w.pos {
                    Some([x, y]) => format!("{},{}", (x / ts).floor(), ((y - 1.0) / ts).floor()),
                    None => w.spawn.clone(),
                };
                let until = match (w.home, w.until) {
                    (true, Some(t)) => format!("(home:{:.1}h)", (t - self.world.total_hours()).max(0.0)),
                    (true, None) => "(home)".into(),
                    _ => String::new(),
                };
                format!("{}@{}:{at}{until}", w.name.replace(' ', "_"), w.at_map)
            })
            .collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(",")
        }
    }

    /// `own=`: the members the player made, each with what the creator chose for it that the party's other fields
    /// don't show: `Sela[bg=soldier;al=LG;god=brookwen]` (`-` = none chosen), `-` without any.
    pub(super) fn own_members_status(&self) -> String {
        let list: Vec<String> = self
            .world
            .party.own_members
            .iter()
            .map(|m| {
                let or = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
                let al = m.def.stats.as_ref().map_or(crate::alignment::Alignment::Unaligned, |b| b.alignment);
                let al = if al.is_unaligned() { "-" } else { al.short() };
                format!("{}[bg={};al={al};god={}]", m.def.name.replace(' ', "_"), or(&m.background), or(&m.god))
            })
            .collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(",")
        }
    }
}
