//! Doors used in a fight: whoever stands beside one opens or shuts it as part of its move, once a turn for nothing (the one object a
//! turn that drawing or stowing a weapon counts for too: [`super::Turn::uses_object`]); another costs the action. A locked one is
//! unlocked and opened by one who carries its key, as its action, and stays shut for the others (its lock is picked or forced outside
//! fights, or it is broken down: `burning.rs`). One without the wits for doors uses none ([`Game::who_opens_doors`]). A curtain and a door that leads out of the
//! map are none to use here. What the computer does at one is `ai_doors.rs`.

use gfx::prelude::*;

use super::{Game, TilePos, Turn, Who};
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::runtime::Source;

/// Why a wolf opens no door, said when the player tries it with one.
pub(in crate::runtime) const NO_WITS: &str = "It doesn't know how doors work.";

impl Turn {
    /// A thing is used on this turn: the first for nothing, the next takes the action.
    pub(in crate::runtime) fn uses_object(&mut self) -> Result<(), &'static str> {
        if !self.interacted {
            self.interacted = true;
        } else if self.action {
            return Err("Action used");
        } else {
            self.action = true;
        }
        Ok(())
    }
}

impl Game {
    /// The door on tile `t` that can be opened or shut in a fight, also a locked one; never a broken one.
    pub(in crate::runtime) fn fight_door_at(&self, t: TilePos) -> Option<usize> {
        (0..self.loaded.entities.len()).find(|&i| self.loaded.entities[i].active && self.works_in_fight(i) && self.entity_tiles(i).contains(&t))
    }

    /// The door of [`Self::fight_door_at`] whose picture or tile is under ground point `p` the mouse gave.
    pub(super) fn fight_door_under(&self, p: Vec2) -> Option<usize> {
        match self.entity_under(p) {
            Some(i) if self.works_in_fight(i) => Some(i),
            Some(i) if self.loaded.entities[i].kind == EntityKind::Character => None,
            _ => self.fight_door_at(self.tile_of(p + vec2(0.0, 1.0))),
        }
    }

    /// Whether `i` is a door with a leaf that is opened and shut in a fight ([`Self::fight_door_at`]).
    pub(in crate::runtime) fn works_in_fight(&self, i: usize) -> bool {
        self.is_door(i) && self.has_leaf(i) && !self.object_broken(i) && self.door_way_out(i).is_none()
    }

    /// Whether someone whose space holds tile `s` reaches the door on `tiles` from there: a tile beside it, not round the corner of the
    /// wall it is in.
    fn beside_door(&self, s: TilePos, tiles: &[TilePos]) -> bool {
        tiles.iter().any(|t| {
            let (dx, dy) = ((t.0 - s.0).abs(), (t.1 - s.1).abs());
            dx.max(dy) <= 1 && (dx + dy < 2 || !self.blocks_shot(t.0, s.1) || !self.blocks_shot(s.0, t.1))
        })
    }

    /// The current fighter opens or shuts door `i`, or walks next to it first and does it there.
    pub(in crate::runtime) fn use_door_or_walk(&mut self, i: usize) -> Result<(), &'static str> {
        let c = self.fight.as_ref().ok_or("No fight")?;
        let (me, tiles) = (c.current().who, self.entity_tiles(i));
        if self.who_space(me).iter().any(|s| self.beside_door(*s, &tiles)) {
            return self.use_door_in_fight(me, i);
        }
        self.door_would_move(me, i)?;
        let n = self.space_n(me);
        let beside = |t: &TilePos| {
            let a = super::rules::space_anchor(*t, n);
            (0..n).any(|x| (0..n).any(|y| self.beside_door((a.0 + x, a.1 + y), &tiles)))
        };
        let goal = c.reach.iter().filter(|(t, _)| beside(t)).min_by_key(|(t, (cost, _))| (*cost, **t)).map(|(t, _)| *t).ok_or("Too far")?;
        let path = Self::path_to(&c.reach, self.who_tile(me), goal);
        let uid = self.loaded.entities[i].uid;
        if let Some(c) = &mut self.fight {
            c.then_door = Some(uid);
        }
        self.walk(path);
        Ok(())
    }

    /// Whether `who` can open door `i`, or shut it, now: it knows how, the door isn't locked or it carries the key, and nobody stands in it.
    fn door_would_move(&self, who: Who, i: usize) -> Result<(), &'static str> {
        let tiles = self.entity_tiles(i);
        let stands_in = || self.fight.as_ref().is_some_and(|c| c.order.iter().any(|f| !f.out && self.who_space(f.who).iter().any(|t| tiles.contains(t))));
        if !self.who_opens_doors(who) {
            Err(NO_WITS)
        } else if self.shows_locked(i) && !self.door_opens_for(who, i) {
            Err("It's locked.")
        } else if self.shows_locked(i) {
            // (Unlocking is an action: the SRD's Utilize.)
            self.fight_use_free(who, false)
        } else if self.door_open(i) && (stands_in() || self.doorway_taken(i)) {
            Err("Something is in the way.")
        } else {
            Ok(())
        }
    }

    /// `who`, on its turn, opens the shut door `i` beside it or shuts the open one.
    pub(in crate::runtime) fn use_door_in_fight(&mut self, who: Who, i: usize) -> Result<(), &'static str> {
        let tiles = self.entity_tiles(i);
        if !self.who_space(who).iter().any(|s| self.beside_door(*s, &tiles)) {
            return Err("Out of reach");
        }
        self.door_would_move(who, i)?;
        if self.shows_locked(i) {
            self.fight_use(who, false)?;
        } else {
            self.fight.as_mut().ok_or("No fight")?.turn.uses_object()?;
        }
        self.faces_object(who, i);
        // (A trap on it springs, or is disarmed first, as outside fights.)
        if self.prop_trap_on_use(i) {
            return Ok(());
        }
        let opens = !self.door_open(i);
        if opens {
            self.unlock_and_open(i);
        } else {
            self.shut_door(i);
            let sfx = self.project.config.sfx.portal.clone();
            self.sound_from(&sfx, self.loaded.entities[i].body.pos);
        }
        self.door_moved(who, opens);
        let uid = self.loaded.entities[i].uid;
        self.fire(GameEvent::Interact, Source::Entity(uid));
        Ok(())
    }

    /// The one who acts opens the shut door `i`: its lock first, with the key it carries (a lock without a key simply opens).
    pub(super) fn unlock_and_open(&mut self, i: usize) {
        if self.try_unlock(i, None) && !self.door_open(i) {
            self.open_shut_door(i);
        }
    }

    /// `who` opened or shut a door in a fight: the ways are others now, and the log says it.
    pub(super) fn door_moved(&mut self, who: Who, opened: bool) {
        self.rebuild_occupancy();
        if let Some(c) = &mut self.fight {
            c.reach_key = None;
        }
        let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui(if opened { "opens the door" } else { "shuts the door" }));
        self.fight_log(line);
    }
}

#[cfg(test)]
mod tests {
    use super::Turn;

    #[test]
    fn one_thing_a_turn_is_free_and_the_next_takes_the_action() {
        let mut t = Turn::default();
        assert_eq!((t.uses_object(), t.interacted, t.action), (Ok(()), true, false));
        assert_eq!((t.uses_object(), t.action), (Ok(()), true));
        assert_eq!(t.uses_object(), Err("Action used"));
        // The action gone first: one is still free.
        let mut t = Turn { action: true, ..Default::default() };
        assert_eq!((t.uses_object(), t.uses_object()), (Ok(()), Err("Action used")));
    }
}
