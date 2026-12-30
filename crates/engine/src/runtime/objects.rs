//! Props as the SRD's objects (`PropDef::object`, `srd/objects.rs`): a swing outside fights
//! attacks one in reach (the hero's melee attack against its armor class, damage past its
//! threshold), and at 0 hit points it breaks (its lock gone; it disappears or takes its broken
//! state; its *Defeated* triggers fire). A locked one with a `force_dc` is forced open with
//! Strength (Athletics) when neither key nor picking opens it.

use gfx::prelude::*;

use super::{Game, Source};
use crate::defs::LockSpec;
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::srd::objects::{Broken, ObjectStats};

/// What only a prop with something to it has: what grows or was gathered on it, its lock, its damage (`RtEntity::prop`).
#[derive(Default)]
pub(super) struct PropPart {
    /// A seed growing on a farm plot.
    pub(super) planted: Option<crate::state::Planted>,
    /// When its prop state last changed (in-game hours; regrowing states).
    pub(super) changed_at: Option<f64>,
    /// Hits a gathering prop has taken (and seconds since the last one).
    pub(super) gather: Option<(u32, f32)>,
    /// Its key lock has been opened.
    pub(super) unlocked: bool,
    /// A prop with object statistics: its hit points when damaged (None = whole; `objects.rs`).
    pub(super) obj_hp: Option<i32>,
    /// On fire: when it takes the next 1d4 (`WorldState.clock.play_clock`; `burning.rs`).
    pub(super) burning: Option<f64>,
}

super::entity::rare!(PropPart);

/// Game hours before another try at forcing what didn't give.
const FORCE_RETRY_HOURS: f64 = 10.0 / 60.0;

impl Game {
    /// Prop `i`'s object statistics (an active prop that has them and isn't broken yet).
    pub(super) fn object_of(&self, i: usize) -> Option<ObjectStats> {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop || !e.active || e.prop.obj_hp == Some(0) {
            return None;
        }
        self.project.db.prop(&e.def)?.object.clone()
    }

    /// Whether prop `i` was broken (struck down to 0 hit points): a door stays open.
    pub(super) fn object_broken(&self, i: usize) -> bool {
        self.loaded.entities[i].prop.obj_hp == Some(0)
    }

    /// Prop `i`'s hit points now and whole.
    pub(super) fn object_hp(&self, i: usize) -> Option<(i32, i32)> {
        let o = self.object_of(i)?;
        let max = o.max_hp();
        Some((self.loaded.entities[i].prop.obj_hp.unwrap_or(max).min(max), max))
    }

    /// Prop `i` has all its hit points again and isn't broken any more.
    pub(super) fn whole_again(&mut self, i: usize) {
        self.loaded.entities[i].prop.get_mut().into_iter().for_each(|p| p.obj_hp = None);
        self.persist(i);
    }

    /// Whether prop `i` is in the state it breaks into.
    pub(super) fn looks_broken(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        self.project.db.prop(&e.def).is_some_and(|d| matches!(d.object.as_ref().map(|o| &o.broken), Some(Broken::ToState { state }) if d.state_index(state) == Some(e.state)))
    }

    /// Whether Mending does something for prop `i`: it is there, damaged or broken (what vanished when it broke is gone).
    pub(super) fn mendable(&self, i: usize) -> bool {
        self.loaded.entities[i].active && (self.object_broken(i) || self.object_hp(i).is_some_and(|(hp, max)| hp < max))
    }

    /// Prop `i` is mended (Mending): whole again, and a broken one in the state it was placed in, a door shut (left open while someone
    /// stands in it). Its lock stays open. False: someone stands where it would close the way.
    pub(super) fn mend_object(&mut self, i: usize) -> bool {
        if self.object_broken(i) {
            let (door, taken) = (self.is_door(i), self.doorway_taken(i));
            if door && !taken {
                self.shut_door(i);
            } else if !door {
                if taken && self.closed_solid(i) {
                    return false;
                }
                let start = self.initial_state(i);
                self.set_prop_state(i, &start);
            }
        }
        self.whole_again(i);
        true
    }

    /// A swing at prop `i` (outside fights): the hero's melee attack against its armor class
    /// (the roll log has both rolls), damage past its threshold. True = it was an object.
    pub(super) fn strike_object(&mut self, i: usize) -> bool {
        let Some(o) = self.object_of(i) else { return false };
        let spec = self.melee_spec(super::who::Who::HERO);
        let (bonus, dice, kind) = spec.map_or((self.world.check_bonus("str", false).unwrap_or(0) as i32, "1+STR".to_string(), Some(crate::srd::DamageType::Bludgeoning)), |s| (s.bonus, s.dice.clone(), s.damage_type));
        let pos = self.loaded.entities[i].body.pos - vec2(0.0, self.ts() * 0.6);
        let hit = self.world.roll_dice(&format!("1d20{bonus:+}")).map_or(0, |r| r.total);
        let hit_sfx = self.project.config.sfx.hit.clone();
        self.sound_from(&hit_sfx, pos);
        if hit < o.armor_class() as i64 {
            self.miss_number((self.loaded.entities[i].body.pos, self.ts() * 0.6));
            return true;
        }
        let rolled = self.world.roll_dice(&dice).map_or(1, |r| r.total.max(1) as i32);
        let dmg = o.damage_taken(rolled, kind);
        self.damage_object(i, dmg);
        true
    }

    /// `n` damage to prop `i` (already past its threshold): the number over it, and breaking
    /// at 0. A hit below the threshold shows "0".
    pub(super) fn damage_object(&mut self, i: usize, n: i32) {
        let Some((hp, _)) = self.object_hp(i) else { return };
        let pos = (self.loaded.entities[i].body.pos, self.ts() * 0.6);
        self.damage_number(pos, n.max(0), super::juice::NumberKind::Hit);
        if n <= 0 {
            return;
        }
        let left = (hp - n).max(0);
        // (Breaking sets the 0 itself: a prop at 0 is no object any more.)
        if left == 0 {
            self.break_object(i);
        } else {
            self.loaded.entities[i].prop.obj_hp = Some(left);
            self.persist(i);
        }
    }

    /// Prop `i` breaks: its lock is gone, it disappears or takes its broken state, its
    /// *Defeated* triggers fire.
    pub(super) fn break_object(&mut self, i: usize) {
        let Some(o) = self.object_of(i) else { return };
        let name = self.project.db.prop(&self.loaded.entities[i].def).map_or(String::new(), |d| crate::lang::tr(&d.name).to_string());
        self.ui.toast(crate::lang::tr_ui("{} breaks.").replacen("{}", &name, 1));
        let e = &mut self.loaded.entities[i];
        e.prop.unlocked = true;
        e.prop.obj_hp = Some(0);
        e.prop.burning = None;
        match &o.broken {
            Broken::Disappear => e.active = false,
            Broken::ToState { state } => {
                let state = state.clone();
                self.set_prop_state(i, &state);
            }
        }
        self.persist(i);
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::Defeat, Source::Entity(uid));
    }

    /// Forcing locked prop `i` open (*Force it open* in the lock menu): Strength
    /// (Athletics) against its `force_dc`; a failure waits a while. `None` = it can't be forced.
    pub(super) fn try_force(&mut self, i: usize, lock: &LockSpec) -> Option<bool> {
        let dc = self.object_of(i).map_or(0, |o| o.force_dc);
        if dc == 0 {
            return None;
        }
        let at = (self.loaded.map.name.clone(), self.loaded.entities[i].uid);
        if self.locks.jams.get(&at).is_some_and(|until| self.world.total_hours() < *until) {
            self.lock_note(i, "It won't budge.".into());
            return Some(false);
        }
        let ok = self.actor_check("athletics", dc as i32, crate::srd::Mode::Normal).is_some_and(|r| r.success == Some(true));
        if !ok {
            self.locks.jams.insert(at, self.world.total_hours() + FORCE_RETRY_HOURS);
            self.lock_note(i, "It won't budge.".into());
            return Some(false);
        }
        self.locks.jams.remove(&at);
        self.ui.toast(crate::lang::tr_ui("You force it open.").into_owned());
        let hit = self.project.config.sfx.hit.clone();
        let pos = self.loaded.entities[i].body.pos;
        self.sound_from(&hit, pos);
        self.apply_unlock(i, &lock.on_unlock);
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::Unlock, Source::Entity(uid));
        Some(true)
    }

    /// `objects=` for status: the damaged or broken props, `name:hp/max@x,y` (the definition id
    /// when unnamed).
    pub(super) fn objects_status(&self) -> Vec<String> {
        self.loaded
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Prop)
            .filter_map(|e| {
                let hp = e.prop.obj_hp?;
                let max = self.project.db.prop(&e.def).and_then(|d| d.object.as_ref()).map_or(0, |o| o.max_hp());
                let t = self.tile_of(e.body.pos);
                Some(format!("{}:{hp}/{max}@{},{}", if e.name.is_empty() { &e.def } else { &e.name }, t.0, t.1))
            })
            .collect()
    }
}
