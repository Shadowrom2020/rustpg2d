//! Key locks on props (gates, doors, chests). Using a locked one opens the lock menu
//! (`lockmenu.rs`) with what the one who acts can do about it ([`Game::actor`]: the hero, or the member walked alone
//! or leading: its own key and thieves' tools, its own roll); a door or gate without a key or a lock to pick simply
//! opens.

use super::{Game, Source};
use crate::defs::{LockSpec, OnUnlock};
use crate::events::GameEvent;

/// Locks in play: what a pick failed on, the lock menu and popup, and the use that waits for one.
#[derive(Default)]
pub(super) struct Locks {
    /// Locks a pick failed on: (map, uid) -> the game hour (`WorldState::total_hours`) from which
    /// it can be tried again.
    pub(super) jams: std::collections::HashMap<(String, u32), f64>,
    /// The open lock menu: what can be tried on a locked door or chest (`lockmenu.rs`).
    pub(super) menu: Option<super::lockmenu::LockMenu>,
    /// The popup over a locked thing a use just met (`lockmenu.rs`).
    pub(super) note: Option<super::lockmenu::LockNote>,
    /// The thing whose lock the lock menu just opened: its use goes on without locking it again.
    pub(super) just_unlocked: Option<u32>,
    /// What Knock cast from the lock menu opens (else the nearest lock).
    pub(super) knock_target: Option<u32>,
    /// Who handles the thieves' tools right now when nobody plays it (the AI's Fast Hands): the one who acts
    /// ([`Game::actor`]) as long as the try lasts.
    pub(super) hands: Option<super::who::Who>,
}

impl Locks {
    /// The map is left: what names a thing of it is over (the jams name their map and stay).
    pub(super) fn leave_map(&mut self) {
        *self = Locks { jams: std::mem::take(&mut self.jams), ..Default::default() };
    }
}

impl Game {
    /// The lock of entity `i` if it is still locked.
    pub(super) fn active_lock(&self, i: usize) -> Option<LockSpec> {
        let e = &self.loaded.entities[i];
        if e.prop.unlocked {
            return None;
        }
        let inst = self.loaded.map.entity(e.uid)?;
        self.project.db.lock_of(inst).cloned()
    }

    /// The lock of entity `i` if it is open and can be locked again (not when it was broken open).
    pub(super) fn relockable(&self, i: usize) -> Option<LockSpec> {
        let e = &self.loaded.entities[i];
        if !e.prop.unlocked || !e.active || self.object_broken(i) {
            return None;
        }
        let inst = self.loaded.map.entity(e.uid)?;
        self.project.db.lock_of(inst).filter(|l| l.can_relock()).cloned()
    }

    /// Locks the opened entity `i` again if the one who acts has its key (`using` = the item being
    /// used on it). Returns false if it can't be relocked by the player now (no key / not
    /// relockable), true if handled (locked, or blocked with a message).
    pub(super) fn try_relock(&mut self, i: usize, using: Option<&str>) -> bool {
        let Some(lock) = self.relockable(i) else { return false };
        if !lock.key.is_empty() {
            let has_key = using.is_none_or(|u| u == lock.key) && self.carried_count(self.actor(), &lock.key) > 0;
            if !has_key {
                return false;
            }
        } else if using.is_some() {
            return false;
        }
        // Closing a door / gate on somebody is not possible.
        if matches!(lock.on_unlock, OnUnlock::ToState { .. }) && self.closed_solid(i) {
            let r = self.loaded.entities[i].body.rect();
            let uid = self.loaded.entities[i].uid;
            let blocked = self.player().rect().overlaps(&r)
                || self.loaded.entities.iter().any(|e| e.active && e.uid != uid && e.kind == crate::entity::EntityKind::Character && e.body.rect().overlaps(&r));
            if blocked {
                self.ui.toast("Something is in the way.".into());
                return true;
            }
        }
        let msg = if !lock.lock_text.is_empty() {
            lock.lock_text.clone()
        } else if lock.key.is_empty() {
            "Closed.".to_string()
        } else {
            format!("Locked with the {}.", self.item_name(&lock.key))
        };
        self.ui.toast(msg);
        let sfx = if lock.key.is_empty() { self.project.config.sfx.portal.clone() } else { self.project.config.sfx.unlock.clone() };
        let at = self.loaded.entities[i].body.pos;
        self.sound_from(&sfx, at);
        self.apply_lock(i);
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::Lock, Source::Entity(uid));
        true
    }

    /// Whether entity `i` is a lootable container.
    pub(super) fn is_container(&self, i: usize) -> bool {
        let uid = self.loaded.entities[i].uid;
        self.loaded.map.entity(uid).is_some_and(|e| self.project.db.container_of(e).is_some())
    }

    /// The state a placed prop starts in (its "closed" state for locks).
    pub(super) fn initial_state(&self, i: usize) -> String {
        let uid = self.loaded.entities[i].uid;
        self.loaded.map.entity(uid).map(|e| e.state.clone()).unwrap_or_default()
    }

    /// Whether entity `i` blocks movement in its closed (initial) state.
    pub(super) fn closed_solid(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        let start = self.initial_state(i);
        self.project.db.prop(&e.def).is_some_and(|d| d.state_index(&start).is_some_and(|s| d.state_look(s).1))
    }

    /// Marks entity `i` locked and undoes the lock's "open" effect (saved).
    pub(super) fn apply_lock(&mut self, i: usize) {
        let uid = self.loaded.entities[i].uid;
        let on = self.loaded.map.entity(uid).and_then(|e| self.project.db.lock_of(e)).map(|l| l.on_unlock.clone());
        let start = self.initial_state(i);
        self.loaded.entities[i].prop.unlocked = false;
        if let Some(OnUnlock::ToState { .. }) = on {
            self.set_prop_state(i, &start);
        }
        self.persist(i);
    }

    /// For scripts (`is_locked`): the props with a lock on this map: (uid, name, locked). A broken one has none any more.
    pub(super) fn lock_list(&self) -> Vec<(u32, String, bool)> {
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].kind == crate::entity::EntityKind::Prop && !self.object_broken(i))
            .filter_map(|i| {
                let e = &self.loaded.entities[i];
                self.loaded.map.entity(e.uid).and_then(|inst| self.project.db.lock_of(inst)).map(|_| (e.uid, e.name.clone(), !e.prop.unlocked))
            })
            .collect()
    }

    pub(super) fn item_name(&self, id: &str) -> String {
        self.project.db.item(id).map_or(id.to_string(), |d| d.name.clone())
    }

    /// Whether entity `i` is locked as the player sees it: a lock that needs its key or picking
    /// (a door or gate whose lock has neither simply opens when used). Outlined in the locked
    /// colour, said by the popup over it.
    pub(super) fn shows_locked(&self, i: usize) -> bool {
        self.loaded.entities[i].active && self.active_lock(i).is_some_and(|l| !l.key.is_empty() || l.pick_dc > 0)
    }

    /// Whether the one who acts carries thieves' tools for picking a lock or disarming a trap (the SRD's; a project
    /// without them needs none): the hero's, or the member's own (0.44).
    pub(super) fn has_lock_tools(&self) -> bool {
        self.has_tools(self.actor())
    }

    /// [`Self::has_lock_tools`] for `who`.
    pub(super) fn has_tools(&self, who: super::who::Who) -> bool {
        let tools = |d: &crate::defs::ItemDef| d.srd == "thieves-tools";
        !self.project.db.items.iter().any(tools) || self.carried_all(who).iter().any(|id| self.project.db.item(id).is_some_and(tools))
    }

    /// Whether a failed try at the lock of entity `i` still holds it shut (picking or forcing waits
    /// a while: [`PICK_RETRY_HOURS`], `objects.rs` FORCE_RETRY_HOURS).
    pub(super) fn lock_jammed(&self, i: usize) -> bool {
        let at = (self.loaded.map.name.clone(), self.loaded.entities[i].uid);
        self.locks.jams.get(&at).is_some_and(|until| self.world.total_hours() < *until)
    }

    /// Picking the lock of entity `i`: a DEX (Thieves' Tools) check against its DC (the roll goes
    /// into the log); a failed lock can be tried again after a while. True when it opened.
    pub(super) fn pick_lock(&mut self, i: usize, lock: &LockSpec) -> bool {
        let uid = self.loaded.entities[i].uid;
        let at = (self.loaded.map.name.clone(), uid);
        if self.lock_jammed(i) {
            self.locked_note(i, super::lockmenu::JAMMED.into(), lock);
            return false;
        }
        let picked = self.pick_check(lock.pick_dc).is_some_and(|r| r.success == Some(true));
        if !picked {
            self.locks.jams.insert(at, self.world.total_hours() + PICK_RETRY_HOURS);
            self.lock_note(i, "The lock holds.".into());
            return false;
        }
        self.locks.jams.remove(&at);
        self.ui.toast(self.actor_said("You pick the lock.", "{} picks the lock."));
        self.audio.play(&self.project.config.sfx.unlock);
        self.apply_unlock(i, &lock.on_unlock);
        self.fire(GameEvent::Unlock, Source::Entity(uid));
        true
    }

    /// Opens the lock of entity `i` with its key or the item being used (`using`), the key used
    /// up when the lock says so; a lock without a key item (a door or gate that simply opens when
    /// used) opens without one. Returns true if the entity is now unlocked; without the key the
    /// popup over it says what is missing. (Using a locked thing by hand goes through the lock
    /// menu instead: [`Game::use_locked`].)
    pub(super) fn try_unlock(&mut self, i: usize, using: Option<&str>) -> bool {
        let Some(lock) = self.active_lock(i) else { return true };
        // No key item: a door / gate that simply opens when used.
        if lock.key.is_empty() {
            if using.is_some() {
                return false;
            }
            if !lock.unlock_text.is_empty() {
                self.ui.toast(lock.unlock_text.clone());
            }
            self.audio.play(&self.project.config.sfx.portal);
            self.apply_unlock(i, &lock.on_unlock);
            let uid = self.loaded.entities[i].uid;
            self.fire(GameEvent::Unlock, Source::Entity(uid));
            return true;
        }
        let key_name = self.item_name(&lock.key);
        // (The key the one who acts carries: the hero's, or the member's own, 0.44.)
        let actor = self.actor();
        let has_key = using.is_none_or(|item| item == lock.key) && self.carried_count(actor, &lock.key) > 0;
        if !has_key {
            let msg = if lock.locked_text.is_empty() { format!("It's locked. You need the {key_name}.") } else { lock.locked_text.clone() };
            self.lock_note(i, msg);
            return false;
        }
        if lock.consume_key {
            self.bag_take(actor, &lock.key, 1);
        }
        let msg = if lock.unlock_text.is_empty() { format!("Unlocked with the {key_name}.") } else { lock.unlock_text.clone() };
        self.ui.toast(msg);
        self.audio.play(&self.project.config.sfx.unlock);
        self.apply_unlock(i, &lock.on_unlock);
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::Unlock, Source::Entity(uid));
        true
    }

    /// Marks entity `i` unlocked and applies the lock's effect (saved).
    pub(super) fn apply_unlock(&mut self, i: usize, on: &OnUnlock) {
        let e = &mut self.loaded.entities[i];
        e.prop.unlocked = true;
        match on {
            OnUnlock::Nothing => {}
            OnUnlock::Disappear => e.active = false,
            OnUnlock::ToState { state } => {
                let state = state.clone();
                self.set_prop_state(i, &state);
            }
        }
        self.persist(i);
    }

    /// A lock picking check of the one who acts: DEX (Thieves' Tools) against `dc`, into the roll log.
    pub(super) fn pick_check(&mut self, dc: u32) -> Option<crate::srd::RollRecord> {
        self.actor_check("dex:thieves-tools", dc as i32, crate::srd::Mode::Normal)
    }
}

/// Game hours before a lock a pick failed on can be tried again (ten minutes).
const PICK_RETRY_HOURS: f64 = 10.0 / 60.0;
