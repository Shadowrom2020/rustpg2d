//! Doors (`PropDef::door`): E opens and closes them; a lock keeps a door shut until its key or a
//! lockpick opens it, and closing a door with its key locks it again. Characters with the
//! wits for it (`turns/ai_doors.rs`: people, a goblin, a werewolf, no wolf) open unlocked doors on their way (and locked ones they carry the key
//! of) as they reach them and close them behind them.
//!
//! Two kinds of door have no leaf to work (0.41, *Interiors*): a doorway, whose first state is its
//! "open" one (an opening in a wall: nothing to open or close, E passes it by), and a curtain,
//! whose shut state blocks nothing (whoever walks into it pushes it open; it falls shut once they
//! are through). Both bound rooms as doors do.

use gfx::prelude::*;

use super::occupancy::{Occupancy, OCC_PROP};
use super::{Game, Source};
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::path::TilePos;

/// The state an open door is in.
pub(super) const OPEN: &str = "open";
/// Seconds a door a character opened stays open once the doorway is clear.
const CLOSE_AFTER: f32 = 1.0;

/// A door a character opened on its way: closed again (and locked, if it was) once clear.
#[derive(Clone, Debug)]
pub(super) struct NpcDoor {
    uid: u32,
    relock: bool,
    clear: f32,
}

impl Game {
    /// Whether entity `i` is a door.
    pub(super) fn is_door(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.kind == EntityKind::Prop && self.project.db.prop(&e.def).is_some_and(|d| d.door)
    }

    /// Whether door `i` is a doorway: its first state is its open one, so it is never shut.
    fn always_open(&self, i: usize) -> bool {
        self.project.db.prop(&self.loaded.entities[i].def).is_some_and(|d| d.default_state == OPEN)
    }

    /// Whether door `i` is walked through shut (a curtain): its shut state blocks nothing, and it
    /// has an open one.
    fn walked_through(&self, i: usize) -> bool {
        self.project.db.prop(&self.loaded.entities[i].def).is_some_and(|d| !d.solid && d.default_state != OPEN && d.state_index(OPEN).is_some_and(|s| s > 0))
    }

    /// Whether door `i` stands open.
    pub(super) fn door_open(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        self.project.db.prop(&e.def).and_then(|d| d.state_index(OPEN)).is_some_and(|s| s == e.state)
    }

    /// Whether door `i` has a leaf that is opened and shut: no doorway, no curtain, and it has an open state.
    pub(super) fn has_leaf(&self, i: usize) -> bool {
        !self.always_open(i) && !self.walked_through(i) && self.project.db.prop(&self.loaded.entities[i].def).is_some_and(|d| d.state_index(OPEN).is_some())
    }

    /// Whether door `i` was broken open and offers nothing to open or shut any more (one that leads out of the map still does that).
    pub(super) fn door_broken(&self, i: usize) -> bool {
        self.object_broken(i) && self.is_door(i) && self.door_way_out(i).is_none()
    }

    /// Door `i` falls shut: the state it was placed in, or its definition's first one when it was placed open.
    pub(super) fn shut_door(&mut self, i: usize) {
        let mut shut = self.initial_state(i);
        if shut == OPEN {
            shut = self.project.db.prop(&self.loaded.entities[i].def).map_or(shut, |d| d.default_state.clone());
        }
        self.set_prop_state(i, &shut);
    }

    /// Whether the player or a character stands in door `i` (it can't be closed then).
    pub(super) fn doorway_taken(&self, i: usize) -> bool {
        let r = self.loaded.entities[i].body.rect();
        let uid = self.loaded.entities[i].uid;
        self.player().rect().overlaps(&r) || self.loaded.entities.iter().any(|e| e.active && e.uid != uid && e.kind == EntityKind::Character && e.body.rect().overlaps(&r))
    }

    /// Whether the player or a character stands in the opening of door `i`: their feet on a tile
    /// its footprint covers (a curtain opens for them; a body that only grazes its cloth from the
    /// tile beside it, walking along the wall, doesn't open it).
    fn opening_entered(&self, i: usize) -> bool {
        let ts = self.ts();
        let tiles: Vec<TilePos> = Occupancy::covered(self.loaded.entities[i].body.rect(), ts).collect();
        let uid = self.loaded.entities[i].uid;
        let inside = |feet: Vec2| tiles.contains(&crate::grid::feet_tile(feet, ts));
        inside(self.player().pos) || self.loaded.entities.iter().any(|e| e.active && e.uid != uid && e.kind == EntityKind::Character && inside(e.body.pos))
    }

    /// E at door `i`: opens it (unlocking it first: its key or a lockpick) or closes it (with its
    /// key: locks it). Returns false if `i` is no door.
    pub(super) fn use_door(&mut self, i: usize) -> bool {
        if !self.is_door(i) {
            return false;
        }
        let e = &self.loaded.entities[i];
        if self.project.db.prop(&e.def).and_then(|d| d.state_index(OPEN)).is_none() {
            crate::say!(Game, at e.said_as(), "door '{}' has no \"{OPEN}\" state", e.def);
            return false;
        }
        let (uid, at) = (e.uid, e.body.pos);
        // A doorway: nothing to open or close (E is for what else is there).
        if self.always_open(i) && self.door_way_out(i).is_none() {
            return false;
        }
        // A door to elsewhere (a portal left by its door stands in it): through it, once unlocked.
        if let Some((map, spawn)) = self.door_way_out(i).filter(|_| self.active_lock(i).is_none()) {
            self.fire(GameEvent::Interact, Source::Entity(uid));
            self.audio.play(&self.project.config.sfx.portal);
            self.transition(&map, super::Arrival::Spawn(spawn));
            return true;
        }
        // (A wolf of the party, walked alone.)
        if !self.who_opens_doors(self.actor()) {
            self.ui.toast(crate::lang::tr_ui(super::turns::NO_WITS).into_owned());
            return true;
        }
        if self.door_open(i) {
            // Broken: nothing shuts it any more.
            if self.object_broken(i) {
                self.ui.toast(crate::lang::tr_ui("The door is broken.").into_owned());
                self.fire(GameEvent::Interact, Source::Entity(uid));
                return true;
            }
            // With its key closing it locks it.
            if self.try_relock(i, None) {
                return true;
            }
            if self.doorway_taken(i) {
                self.ui.toast("Something is in the way.".into());
                return true;
            }
            self.shut_door(i);
        } else {
            if self.active_lock(i).is_some() {
                // (Unlocking plays its own sound; a lock that doesn't open the door itself. A lock
                // that needs its key or picking: the lock menu, `lockmenu.rs`.)
                if self.use_locked(i) && !self.door_open(i) && self.loaded.entities[i].active {
                    self.set_prop_state(i, OPEN);
                }
                return true;
            }
            self.set_prop_state(i, OPEN);
        }
        let sfx = self.project.config.sfx.portal.clone();
        self.sound_from(&sfx, at);
        self.fire(GameEvent::Interact, Source::Entity(uid));
        true
    }

    /// Where door `i` leads when it is a way out: the portal left by its door
    /// ([`crate::map::ZoneKind::Portal`] `by_door`) its footprint touches in front of or behind it
    /// (its map and spawn). A portal only at the end of its leaf, round the corner of the wall (the
    /// mat of the front door beside a room's door), is not this door's.
    pub(super) fn door_way_out(&self, i: usize) -> Option<(String, String)> {
        let ts = self.ts();
        let r = self.loaded.entities[i].body.rect();
        // (Grown across the door, its thin way, not along it.)
        let r = if r.w < r.h { Rect::new(r.x - 2.0, r.y + 1.0, r.w + 4.0, r.h - 2.0) } else { Rect::new(r.x + 1.0, r.y - 2.0, r.w - 2.0, r.h + 4.0) };
        self.loaded.map.zones.iter().find_map(|z| match &z.kind {
            crate::map::ZoneKind::Portal { target_map, target_spawn, by_door: true } if z.pixel_rect(ts).overlaps(&r) => Some((target_map.clone(), target_spawn.clone())),
            _ => None,
        })
    }

    /// Whether character `i` may walk through closed door `d`: it isn't locked, or the character
    /// carries its key.
    pub(super) fn npc_may_open(&self, i: usize, d: usize) -> bool {
        match self.active_lock(d) {
            None => true,
            Some(l) => !l.key.is_empty() && self.bag_of(&self.loaded.entities[i]).iter().any(|s| s.item == l.key),
        }
    }

    /// The closed doors on this map character `i` may walk through, and the tiles each covers.
    fn npc_doors_for(&self, i: usize) -> Vec<(usize, Vec<TilePos>)> {
        let ts = self.ts();
        let doors: Vec<_> = (0..self.loaded.entities.len())
            .filter(|&d| self.loaded.entities[d].active && self.is_door(d) && !self.door_open(d) && self.npc_may_open(i, d))
            .map(|d| (d, Occupancy::covered(self.loaded.entities[d].body.rect(), ts).collect()))
            .collect();
        // (A curtain is no door to open: whoever walks into it pushes it aside.)
        if doors.is_empty() || self.who_opens_doors(self.loaded.entities[i].who()) { doors } else { doors.into_iter().filter(|(d, _)| self.walked_through(*d)).collect() }
    }

    /// Tiles of closed doors character `i` may walk through (route planning goes through them).
    pub(super) fn npc_door_tiles(&self, i: usize) -> Vec<TilePos> {
        self.npc_doors_for(i).into_iter().flat_map(|(_, tiles)| tiles).collect()
    }

    /// Character `i` is about to step onto `tile`: a closed door there that it may pass opens (a
    /// locked one with the key it carries) and closes behind it.
    pub(super) fn npc_open_door(&mut self, i: usize, tile: TilePos) {
        if !self.loaded.occupancy.has(tile.0, tile.1, OCC_PROP) {
            return;
        }
        let Some((d, _)) = self.npc_doors_for(i).into_iter().find(|(_, tiles)| tiles.contains(&tile)) else { return };
        let uid = self.loaded.entities[d].uid;
        let relock = self.open_shut_door(d);
        self.npc_doors.push(NpcDoor { uid, relock, clear: 0.0 });
    }

    /// A character opens door `d`, with its key when it is locked (true: it was).
    pub(super) fn open_shut_door(&mut self, d: usize) -> bool {
        let locked = self.active_lock(d).is_some();
        if locked {
            self.loaded.entities[d].prop.unlocked = true;
        }
        self.set_prop_state(d, OPEN);
        let at = self.loaded.entities[d].body.pos;
        let sfx = self.project.config.sfx.portal.clone();
        self.sound_from(&sfx, at);
        locked
    }

    /// The doors on this map that are shut and in the way (no curtain), locked or not, but those that lead out of the map, and the
    /// tiles each covers.
    pub(super) fn shut_doors(&self) -> Vec<(usize, Vec<TilePos>)> {
        let ts = self.ts();
        (0..self.loaded.entities.len())
            .filter(|&d| self.loaded.entities[d].active && self.loaded.entities[d].solid && self.is_door(d) && !self.door_open(d) && self.door_way_out(d).is_none())
            .map(|d| (d, Occupancy::covered(self.loaded.entities[d].body.rect(), ts).collect::<Vec<_>>()))
            .filter(|(_, tiles)| !tiles.is_empty())
            .collect()
    }

    /// The closed doors on this map a click's route takes the one the keys walk through (none, when it doesn't know how doors work) (they open as the hero
    /// reaches them: [`Self::hero_open_door`]), and the tiles each covers: those not locked and not
    /// a way out of the map (that one is used, not walked through).
    pub(super) fn hero_doors(&self) -> Vec<(usize, Vec<TilePos>)> {
        let ts = self.ts();
        if !self.who_opens_doors(self.actor()) {
            return Vec::new();
        }
        (0..self.loaded.entities.len())
            .filter(|&d| self.loaded.entities[d].active && self.is_door(d) && !self.door_open(d) && self.active_lock(d).is_none() && self.door_way_out(d).is_none())
            .map(|d| (d, Occupancy::covered(self.loaded.entities[d].body.rect(), ts).collect()))
            .collect()
    }

    /// The hero walking a click's route is about to step onto `tile`: a closed door there that the
    /// route goes through ([`Self::hero_doors`]) opens, as E opens it. It stays open.
    pub(super) fn hero_open_door(&mut self, tile: TilePos) {
        if !self.loaded.occupancy.has(tile.0, tile.1, OCC_PROP) {
            return;
        }
        if let Some((d, _)) = self.hero_doors().into_iter().find(|(_, tiles)| tiles.contains(&tile)) {
            self.use_door(d);
        }
    }

    /// Closes the doors characters opened once nobody stands in them any more; a curtain someone
    /// walks into opens (their feet in its opening: [`Self::opening_entered`]) and falls shut the
    /// same way once they are through.
    pub(super) fn update_npc_doors(&mut self, dt: f32) {
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            if e.active && e.kind == EntityKind::Prop && self.is_door(i) && self.walked_through(i) && !self.door_open(i) && self.opening_entered(i) {
                let uid = e.uid;
                self.set_prop_state(i, OPEN);
                self.npc_doors.push(NpcDoor { uid, relock: false, clear: 0.0 });
            }
        }
        let mut k = 0;
        while k < self.npc_doors.len() {
            let uid = self.npc_doors[k].uid;
            // (Gone, or closed by the player meanwhile.)
            let Some(i) = self.loaded.entities.iter().position(|e| e.active && e.uid == uid).filter(|&i| self.door_open(i)) else {
                self.npc_doors.remove(k);
                continue;
            };
            let taken = self.doorway_taken(i);
            let d = &mut self.npc_doors[k];
            d.clear = if taken { 0.0 } else { d.clear + dt };
            if d.clear < CLOSE_AFTER {
                k += 1;
                continue;
            }
            let relock = d.relock;
            self.npc_doors.remove(k);
            self.close_npc_door(i, relock);
        }
    }

    fn close_npc_door(&mut self, i: usize, relock: bool) {
        // (Broken meanwhile: it stays open.)
        if self.object_broken(i) {
            return;
        }
        if relock {
            self.apply_lock(i);
        } else {
            let closed = self.initial_state(i);
            self.set_prop_state(i, &closed);
        }
    }

    /// Leaving the map: the doors characters opened close at once.
    pub(super) fn close_npc_doors_now(&mut self) {
        for d in std::mem::take(&mut self.npc_doors) {
            if let Some(i) = self.loaded.entities.iter().position(|e| e.active && e.uid == d.uid).filter(|&i| self.door_open(i)) {
                self.close_npc_door(i, d.relock);
            }
        }
    }

    /// For `status()`: the doors on this map as name:open|closed[:locked]@x,y.
    pub(super) fn doors_status(&self) -> Vec<String> {
        let ts = self.ts();
        (0..self.loaded.entities.len())
            .filter(|&i| self.loaded.entities[i].active && self.is_door(i))
            .map(|i| {
                let e = &self.loaded.entities[i];
                let name = if e.name.is_empty() { e.def.as_str() } else { e.name.as_str() };
                let (x, y) = crate::grid::feet_tile(e.body.pos, ts);
                let open = if self.door_open(i) { "open" } else { "closed" };
                let locked = if self.active_lock(i).is_some() { ":locked" } else { "" };
                format!("{name}:{open}{locked}@{x},{y}")
            })
            .collect()
    }
}
