//! The SRD's traps in play (`srd/traps.rs`): trap zones (`ZoneKind::Trap`) and trapped props
//! (`PropDef::trap`). The one who acts (the hero, a member walked alone or leading: 0.44) notices one within 2 tiles
//! by its passive Perception or Investigation (once a second) or by a Search; E on a found one disarms it (DEX with its
//! own Thieves' Tools; failing
//! by 5 or more springs it); walking into an armed zone or using an armed prop springs it: an
//! attack roll or a saving throw, damage, a condition, a fall. Its state is saved
//! (`WorldState.maps.traps`); *Trap sprung* / *Trap disarmed* triggers follow.

use gfx::prelude::*;

use super::who::Who;
use super::{Game, Source};
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::map::{ZoneKind, ZoneShape};
use crate::srd::traps::{TrapSpec, TrapState};
use crate::srd::Mode;

/// Tiles within which the hero notices a trap.
const NOTICE_TILES: i32 = 2;
/// Game hours before another try at disarming one that didn't give.
const DISARM_RETRY_HOURS: f64 = 10.0 / 60.0;

/// What thieves' tools can do for someone in a fight ([`Game::tools_jobs`]): disarm a trap, pick the lock of a thing (its uid).
#[derive(Clone, Debug)]
pub(super) enum ToolsJob {
    Trap(TrapAt, Box<TrapSpec>),
    Lock(u32),
}

/// A trap on the map: where, its spec, its tiles (x, y, w, h) and their shape (a zone's).
type TrapHere = (TrapAt, TrapSpec, Area);

/// A trap's tiles: a rectangle (x, y, w, h), whole or the round area in it.
type Area = ((i32, i32, i32, i32), ZoneShape);

/// Where a trap is: a zone or a prop, by uid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TrapAt {
    Zone(u32),
    Prop(u32),
}

impl Game {
    fn trap_key(&self, uid: u32) -> String {
        format!("{}/{uid}", self.loaded.map.name)
    }

    pub(super) fn trap_state(&self, uid: u32) -> TrapState {
        self.world.maps.traps.get(&self.trap_key(uid)).cloned().unwrap_or_default()
    }

    fn set_trap_state(&mut self, uid: u32, st: TrapState) {
        let key = self.trap_key(uid);
        self.world.maps.traps.insert(key, st);
    }

    /// The traps on this map: where, the spec, its tiles (a zone's, by its shape; a prop's tile).
    fn traps_here(&self) -> Vec<TrapHere> {
        let mut out = Vec::new();
        for z in &self.loaded.map.zones {
            if let ZoneKind::Trap { trap } = &z.kind {
                out.push((TrapAt::Zone(z.uid), trap.clone(), (z.tiles(), z.shape)));
            }
        }
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            if let Some(t) = self.project.db.prop(&e.def).and_then(|d| d.trap.clone()) {
                let p = self.tile_of(e.body.pos);
                out.push((TrapAt::Prop(e.uid), t, ((p.0, p.1, 1, 1), ZoneShape::Rectangle)));
            }
        }
        out
    }

    fn uid_of(at: TrapAt) -> u32 {
        match at {
            TrapAt::Zone(u) | TrapAt::Prop(u) => u,
        }
    }

    /// Tiles between the hero and a trap's tiles (0 = on one): a round zone's by its round edge,
    /// where it springs.
    fn tiles_to(&self, (r, shape): Area) -> i32 {
        // (From the one who acts: a member walked alone, or on its turn in a fight, notices and disarms what is near it.)
        shape.tiles_from(r, if self.fight.is_some() { self.who_tile(self.actor()) } else { self.walked_tile() })
    }

    /// Once a second: armed traps within 2 tiles of the one who acts are noticed by its passive Perception or
    /// Investigation (dim light counts).
    pub(super) fn notice_traps(&mut self) {
        let now = self.world.total_hours();
        for (at, spec, r) in self.traps_here() {
            let uid = Self::uid_of(at);
            let st = self.trap_state(uid);
            if st.found || !st.armed(spec.reset, now) || spec.detect_dc <= 0 || self.tiles_to(r) > NOTICE_TILES {
                continue;
            }
            let passive = self.actor_passive(spec.detect.skill());
            if passive >= spec.detect_dc as i64 {
                self.found_trap(uid, st);
            }
        }
    }

    /// A Search whose Perception roll came to `roll`: armed traps within 2 tiles whose DC it
    /// reaches are found; one found by Investigation (a pressure plate, a needle) takes an
    /// Investigation roll, made once when such a trap is in reach.
    pub(super) fn search_traps(&mut self, roll: i64) -> bool {
        let now = self.world.total_hours();
        let mut study: Option<i64> = None;
        let mut any = false;
        for (at, spec, r) in self.traps_here() {
            let uid = Self::uid_of(at);
            let st = self.trap_state(uid);
            if st.found || !st.armed(spec.reset, now) || spec.detect_dc <= 0 || self.tiles_to(r) > NOTICE_TILES {
                continue;
            }
            let total = match spec.detect {
                crate::srd::traps::Detect::Perception => roll,
                crate::srd::traps::Detect::Investigation => *study.get_or_insert_with(|| self.actor_roll_check("investigation").map_or(0, |r| r.total)),
            };
            if total >= spec.detect_dc as i64 {
                self.found_trap(uid, st);
                any = true;
            }
        }
        any
    }

    /// Find Traps: the armed traps within `tiles` of the hero are found. Returns how many.
    pub(super) fn reveal_traps(&mut self, tiles: i32) -> usize {
        let now = self.world.total_hours();
        let mut n = 0;
        for (at, spec, r) in self.traps_here() {
            let uid = Self::uid_of(at);
            let mut st = self.trap_state(uid);
            if st.found || !st.armed(spec.reset, now) || self.tiles_to(r) > tiles {
                continue;
            }
            st.found = true;
            self.set_trap_state(uid, st);
            n += 1;
        }
        n
    }

    fn found_trap(&mut self, uid: u32, mut st: TrapState) {
        st.found = true;
        self.set_trap_state(uid, st);
        self.ui.toast(self.actor_said("You spot a trap.", "{} spots a trap."));
    }

    /// The hero walked into zone `uid`: an armed trap there springs.
    pub(super) fn enter_trap_zone(&mut self, uid: u32) {
        let Some(spec) = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| if let ZoneKind::Trap { trap } = &z.kind { Some(trap.clone()) } else { None }) else { return };
        if self.trap_state(uid).armed(spec.reset, self.world.total_hours()) {
            self.spring_trap(TrapAt::Zone(uid), &spec);
        }
    }

    /// E: disarming a found, armed trap the hero stands in or beside (zones) or faces (prop `i`).
    /// True = E was used for it.
    pub(super) fn try_disarm(&mut self, prop: Option<usize>) -> bool {
        let now = self.world.total_hours();
        let target = match prop {
            Some(i) => {
                let e = &self.loaded.entities[i];
                let Some(spec) = self.project.db.prop(&e.def).and_then(|d| d.trap.clone()) else { return false };
                (TrapAt::Prop(e.uid), spec)
            }
            None => {
                let Some((at, spec, _)) = self.traps_here().into_iter().find(|(at, spec, r)| matches!(at, TrapAt::Zone(_)) && self.tiles_to(*r) <= 1 && {
                    let st = self.trap_state(Self::uid_of(*at));
                    st.found && st.armed(spec.reset, now)
                }) else {
                    return false;
                };
                (at, spec)
            }
        };
        self.disarm_trap(target.0, &target.1)
    }

    /// The one who acts disarms trap `at` (its check with thieves' tools). False: it isn't found, or not armed.
    fn disarm_trap(&mut self, at: TrapAt, spec: &TrapSpec) -> bool {
        let now = self.world.total_hours();
        let uid = Self::uid_of(at);
        let st = self.trap_state(uid);
        if !st.found || !st.armed(spec.reset, now) {
            return false;
        }
        if spec.disarm_dc <= 0 {
            self.ui.toast(crate::lang::tr_ui("This trap can't be disarmed. Go around it.").into_owned());
            return true;
        }
        // (DC 1: a trip wire cut, a spike wedged; no check and no tools, SRD 5.2.1.)
        if spec.disarm_dc == 1 {
            let mut st = st;
            st.disarmed = true;
            st.retry_at = None;
            self.set_trap_state(uid, st);
            self.ui.toast(self.actor_said("You disarm the trap.", "{} disarms the trap."));
            self.fire(GameEvent::TrapDisarmed, Self::source(at));
            return true;
        }
        // (The thieves' tools of the one who acts: its own, 0.44.)
        if !self.has_lock_tools() {
            self.ui.toast(self.actor_said("You need thieves' tools to disarm it.", "{} needs thieves' tools to disarm it."));
            return true;
        }
        if st.retry_at.is_some_and(|t| now < t) {
            self.ui.toast(crate::lang::tr_ui("The mechanism won't give. Try again later.").into_owned());
            return true;
        }
        let Some(rec) = self.actor_check("dex:thieves-tools", spec.disarm_dc, Mode::Normal) else { return true };
        let mut st = st;
        if rec.success == Some(true) {
            st.disarmed = true;
            st.retry_at = None;
            self.set_trap_state(uid, st);
            self.ui.toast(self.actor_said("You disarm the trap.", "{} disarms the trap."));
            self.fire(GameEvent::TrapDisarmed, Self::source(at));
        } else if rec.total < (spec.disarm_dc - 5) as i64 {
            self.set_trap_state(uid, st);
            self.spring_trap_on(at, spec, self.fumbler());
        } else {
            st.retry_at = Some(now + DISARM_RETRY_HOURS);
            self.set_trap_state(uid, st);
            self.ui.toast(crate::lang::tr_ui("The mechanism won't give. Try again later.").into_owned());
        }
        true
    }

    /// What thieves' tools can do for `who` in a fight (Fast Hands), and the tiles within 5 feet it is on: the traps found
    /// there that can be disarmed, then the locks that can be picked and aren't jammed.
    pub(super) fn tools_jobs(&self, who: Who) -> Vec<(ToolsJob, Vec<(i32, i32)>)> {
        let now = self.world.total_hours();
        let (at, n) = (self.space_anchor(who), self.space_n(who));
        let near: Vec<(i32, i32)> = (at.1 - 1..=at.1 + n).flat_map(|y| (at.0 - 1..=at.0 + n).map(move |x| (x, y))).collect();
        let mut out = Vec::new();
        for (trap, spec, (r, shape)) in self.traps_here() {
            let st = self.trap_state(Self::uid_of(trap));
            if !st.found || !st.armed(spec.reset, now) || spec.disarm_dc <= 0 || st.retry_at.is_some_and(|t| now < t) {
                continue;
            }
            let tiles: Vec<_> = near.iter().copied().filter(|t| shape.tiles_from(r, *t) == 0).collect();
            if !tiles.is_empty() {
                out.push((ToolsJob::Trap(trap, Box::new(spec)), tiles));
            }
        }
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if !e.active || e.kind != EntityKind::Prop || self.active_lock(i).is_none_or(|l| l.pick_dc == 0) || self.lock_jammed(i) {
                continue;
            }
            let tiles: Vec<_> = self.entity_tiles(i).into_iter().filter(|t| near.contains(t)).collect();
            if !tiles.is_empty() {
                out.push((ToolsJob::Lock(e.uid), tiles));
            }
        }
        out
    }

    /// The tile of the first thing [`Self::tools_jobs`] finds.
    pub(super) fn tools_tile(&self, who: Who) -> Option<(i32, i32)> {
        self.tools_jobs(who).first().and_then(|j| j.1.first().copied())
    }

    /// Whether `who` can use thieves' tools in a fight now, else why not.
    pub(super) fn tools_ready(&self, who: Who) -> Result<(), &'static str> {
        if self.tools_jobs(who).is_empty() {
            Err("No lock or trap in reach")
        } else if !self.has_tools(who) {
            Err("You need thieves' tools")
        } else {
            Ok(())
        }
    }

    /// `who`, whose turn it is, picks the lock or disarms the trap of `job`. (A trap nobody found on the thing whose lock it
    /// picks springs first, as outside a fight.)
    pub(super) fn use_tools(&mut self, who: Who, job: ToolsJob) {
        // (One the AI plays: its own check, its own fingers in the trap.)
        self.locks.hands = (self.actor() != who).then_some(who);
        self.tools_try(who, job);
        self.locks.hands = None;
    }

    fn tools_try(&mut self, who: Who, job: ToolsJob) {
        match job {
            ToolsJob::Trap(at, spec) => {
                self.disarm_trap(at, &spec);
            }
            ToolsJob::Lock(uid) => {
                let Some(i) = self.uid_index(uid) else { return };
                let hidden = self.traps_here().into_iter().find(|(at, spec, _)| matches!(at, TrapAt::Prop(u) if *u == uid) && !self.trap_state(uid).found && self.trap_state(uid).armed(spec.reset, self.world.total_hours()));
                if let Some((at, spec, _)) = hidden {
                    self.spring_trap_on(at, &spec, self.fumbler());
                    if self.fight.is_none() || self.who_hp(who).0 <= 0 {
                        return;
                    }
                }
                if let Some(lock) = self.active_lock(i) {
                    self.pick_lock(i, &lock);
                }
            }
        }
    }

    /// Using prop `i` (E): an armed trap on it springs (not found) or is disarmed (found). True =
    /// E was used up by the trap (a disarming attempt).
    pub(super) fn prop_trap_on_use(&mut self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        let Some(spec) = self.project.db.prop(&e.def).and_then(|d| d.trap.clone()) else { return false };
        let uid = e.uid;
        let st = self.trap_state(uid);
        if !st.armed(spec.reset, self.world.total_hours()) {
            return false;
        }
        if st.found {
            return self.try_disarm(Some(i));
        }
        let by = self.actor();
        self.spring_trap(TrapAt::Prop(uid), &spec);
        // (Felled by it: what it guards stays shut.)
        self.who_hp(by).0 <= 0 || self.game_over.is_some()
    }

    fn source(at: TrapAt) -> Source {
        match at {
            TrapAt::Zone(u) => Source::Zone(u),
            TrapAt::Prop(u) => Source::Entity(u),
        }
    }

    /// The trap springs on the hero: its text, an attack roll or a save, damage (rolled its
    /// number of times: darts), the second save (poison), the condition, a fall; its numbers by
    /// the hero's level when it scales; then its *Trap sprung* triggers.
    pub(super) fn spring_trap(&mut self, at: TrapAt, spec: &TrapSpec) {
        self.spring_trap_on(at, spec, self.walked());
    }

    /// Whom a trap set off by hand hits when it isn't the hero: the member who acts (walked alone, on its turn in a fight).
    fn fumbler(&self) -> Option<usize> {
        self.who_index(self.actor())
    }

    /// [`Self::spring_trap`] on party member `v` (None: the hero).
    fn spring_trap_on(&mut self, at: TrapAt, spec: &TrapSpec, v: Option<usize>) {
        let spec = &spec.at_level(self.world.player_level());
        let uid = Self::uid_of(at);
        let mut st = self.trap_state(uid);
        st.sprung_at = Some(self.world.total_hours());
        st.sprung += 1;
        st.found = true;
        self.set_trap_state(uid, st);
        let text = if spec.text.is_empty() { crate::lang::tr_ui("A trap!").into_owned() } else { crate::lang::tr(&spec.text).to_string() };
        self.ui.toast(text);
        let hit_sfx = self.project.config.sfx.hit.clone();
        self.audio.play(&hit_sfx);
        // A member walked alone set it off (`walking.rs`): it springs on that one.
        if let Some(v) = v {
            self.trap_hits_member(v, spec);
            self.fire(GameEvent::TrapSprung, Self::source(at));
            return;
        }
        // The first part: an attack roll, a save, or simply hits.
        let mut hit = true;
        let mut dmg = 0;
        if spec.attack > 0 {
            let roll = self.world.roll_dice(&format!("1d20{:+}", spec.attack)).map_or(0, |r| r.total);
            hit = roll >= self.armor_class() as i64;
        }
        if hit && !spec.damage.is_empty() {
            let times = if spec.times.is_empty() { 1 } else { self.world.roll_dice(&spec.times).map_or(1, |r| r.total.max(1)) };
            for _ in 0..times.min(100) {
                dmg += self.world.roll_dice(&spec.damage).map_or(0, |r| r.total.max(0) as i32);
            }
        }
        if let Some(save) = spec.save {
            let saved = self.world.check(save.ability.id(), save.dc, Mode::Normal, true).is_some_and(|r| r.success == Some(true));
            dmg = TrapSpec::after_save(dmg, saved, save.half);
            hit = !saved;
        }
        if dmg > 0 {
            self.hurt_player_by(dmg, spec.damage_type);
        } else if spec.attack > 0 && !hit {
            self.miss_number((self.player().pos, self.ts()));
        }
        // The second part after a hit (the poison of darts and needles).
        if hit && self.game_over.is_none() {
            if let Some(save) = spec.then_save {
                // (A poison's save: Antitoxin and a dwarf's resilience give advantage.)
                let mode = if spec.then_type == Some(crate::srd::DamageType::Poison) { self.poison_save_mode(super::who::Who::HERO) } else { Mode::Normal };
                let saved = self.world.check(save.ability.id(), save.dc, mode, true).is_some_and(|r| r.success == Some(true));
                let rolled = if spec.then_damage.is_empty() { 0 } else { self.world.roll_dice(&spec.then_damage).map_or(0, |r| r.total.max(0) as i32) };
                let n = TrapSpec::after_save(rolled, saved, save.half);
                if n > 0 {
                    self.hurt_player_by(n, spec.then_type);
                }
                hit = !saved;
            }
            if hit {
                if let Some(c) = &spec.condition {
                    self.give_condition(super::who::Who::HERO, c);
                }
            }
        }
        if spec.fall_ft > 0 && self.game_over.is_none() {
            self.fall(spec.fall_ft, "", "", None);
        }
        self.fire(GameEvent::TrapSprung, Self::source(at));
    }

    /// A trap springs on party member `v`, walked alone (`walking.rs`): its attack roll against the member's Armor Class,
    /// the saves the member's, the damage (through its resistances), the second save, the condition and a fall its.
    fn trap_hits_member(&mut self, v: usize, spec: &TrapSpec) {
        let who = self.loaded.entities[v].who();
        let blow = |t: Option<crate::srd::DamageType>| super::combat::Blow { damage_type: t, ..Default::default() };
        let mut hit = true;
        let mut dmg = 0;
        if spec.attack > 0 {
            let roll = self.world.roll_dice(&format!("1d20{:+}", spec.attack)).map_or(0, |r| r.total);
            hit = roll >= self.who_ac(who) as i64;
        }
        if hit && !spec.damage.is_empty() {
            let times = if spec.times.is_empty() { 1 } else { self.world.roll_dice(&spec.times).map_or(1, |r| r.total.max(1)) };
            for _ in 0..times.min(100) {
                dmg += self.world.roll_dice(&spec.damage).map_or(0, |r| r.total.max(0) as i32);
            }
        }
        if let Some(save) = spec.save {
            let saved = self.who_check(who, save.ability.id(), save.dc, true).is_some_and(|r| r.success == Some(true));
            dmg = TrapSpec::after_save(dmg, saved, save.half);
            hit = !saved;
        }
        let pos = self.loaded.entities[v].body.pos;
        if dmg > 0 {
            self.strike_entity(v, dmg, blow(spec.damage_type));
        } else if spec.attack > 0 && !hit {
            self.miss_number((pos, self.ts()));
        }
        let standing = |g: &Game| g.loaded.entities.get(v).is_some_and(|e| e.active && g.hp_of(e) > 0);
        if hit && standing(self) {
            if let Some(save) = spec.then_save {
                let saved = self.who_check(who, save.ability.id(), save.dc, true).is_some_and(|r| r.success == Some(true));
                let rolled = if spec.then_damage.is_empty() { 0 } else { self.world.roll_dice(&spec.then_damage).map_or(0, |r| r.total.max(0) as i32) };
                let n = TrapSpec::after_save(rolled, saved, save.half);
                if n > 0 {
                    self.strike_entity(v, n, blow(spec.then_type));
                }
                hit = !saved;
            }
            if hit && standing(self) {
                if let Some(c) = &spec.condition {
                    self.give_condition(self.loaded.entities[v].who(), c);
                }
            }
        }
        if spec.fall_ft > 0 && standing(self) {
            let dice = super::movement::fall_dice(spec.fall_ft);
            let n = if dice.is_empty() { 0 } else { self.world.roll_dice(&dice).map_or(0, |r| r.total as i32) };
            self.moves.last_fall = Some((spec.fall_ft, n));
            if n > 0 {
                self.strike_entity(v, n, blow(Some(crate::srd::DamageType::Bludgeoning)));
            }
        }
    }

    /// Disarms the trap of the zone or prop named `name` on this map (`disarm_trap`, a lever).
    pub(super) fn disarm_named_trap(&mut self, name: &str) {
        let at = self.traps_here().into_iter().map(|(at, _, _)| at).find(|at| self.trap_name(*at) == name);
        match at {
            Some(at) => {
                let uid = Self::uid_of(at);
                let mut st = self.trap_state(uid);
                if st.disarmed {
                    return;
                }
                st.disarmed = true;
                self.set_trap_state(uid, st);
                self.fire(GameEvent::TrapDisarmed, Self::source(at));
            }
            None => crate::say!(Events, "disarm_trap: no trap '{name}' on this map"),
        }
    }

    /// A trap's name: its zone's or prop's ("" = unnamed).
    fn trap_name(&self, at: TrapAt) -> String {
        match at {
            TrapAt::Zone(u) => self.loaded.map.zones.iter().find(|z| z.uid == u).map_or(String::new(), |z| z.name.clone()),
            TrapAt::Prop(u) => self.loaded.entities.iter().find(|e| e.uid == u).map_or(String::new(), |e| e.name.clone()),
        }
    }

    /// The traps on this map for scripts: (name, state word).
    pub(super) fn trap_list(&self) -> Vec<(String, String)> {
        let now = self.world.total_hours();
        self.traps_here()
            .into_iter()
            .map(|(at, spec, _)| (self.trap_name(at), self.trap_state(Self::uid_of(at)).word(spec.reset, now).to_string()))
            .collect()
    }

    /// Found, armed traps drawn in the world: a red outline around a zone, a mark over a prop.
    pub(super) fn draw_traps(&self) {
        let ts = self.ts();
        let now = self.world.total_hours();
        for (at, spec, (r, shape)) in self.traps_here() {
            let st = self.trap_state(Self::uid_of(at));
            if !st.found || !st.armed(spec.reset, now) {
                continue;
            }
            let red = Color::new(0.9, 0.2, 0.15, 0.85);
            match at {
                TrapAt::Zone(_) => {
                    let (x, y, w, h) = (r.0 as f32 * ts, r.1 as f32 * ts, r.2 as f32 * ts, r.3 as f32 * ts);
                    let fill = Color::new(0.9, 0.2, 0.15, 0.15);
                    if shape == ZoneShape::Round {
                        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                        draw_ellipse(cx, cy, w / 2.0, h / 2.0, 0.0, fill);
                        draw_ellipse_lines(cx, cy, w / 2.0, h / 2.0, 0.0, 2.0, red);
                    } else {
                        draw_rectangle(x, y, w, h, fill);
                        draw_rectangle_lines(x, y, w, h, 2.0, red);
                    }
                }
                TrapAt::Prop(_) => {
                    let (cx, cy) = ((r.0 as f32 + 0.5) * ts, r.1 as f32 * ts - ts * 0.4);
                    // (Over the prop, standing: its feet are its tile's bottom.)
                    self.upright(vec2(cx, (r.1 + 1) as f32 * ts), || {
                        draw_triangle(vec2(cx, cy - 7.0), vec2(cx - 7.0, cy + 5.0), vec2(cx + 7.0, cy + 5.0), red);
                        draw_line(cx, cy - 3.0, cx, cy + 1.0, 1.5, WHITE);
                    });
                }
            }
        }
    }

    /// `traps=` for status: `name:armed|found|disarmed|sprung@x,y` (the uid when unnamed).
    pub(super) fn traps_status(&self) -> Vec<String> {
        let now = self.world.total_hours();
        self.traps_here()
            .into_iter()
            .map(|(at, spec, (r, _))| {
                let uid = Self::uid_of(at);
                let name = Some(self.trap_name(at)).filter(|n| !n.is_empty()).unwrap_or_else(|| uid.to_string());
                format!("{name}:{}@{},{}", self.trap_state(uid).word(spec.reset, now), r.0, r.1)
            })
            .collect()
    }
}
