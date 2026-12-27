//! Characters who can't die (`CharacterDef::cannot_die`, 0.46): whatever would kill one, or knock it out, asks [`Game::spared`]
//! first: it stays on 1 hit point and its *Would have died* events run.

use super::who::Who;
use super::{Game, Source};
use crate::entity::EntityKind;
use crate::events::GameEvent;
use crate::srd::conditions;

/// Seconds in which blows that land together (a volley's, a fall's and what it lands in) run its events once.
const TOGETHER: f64 = 0.5;

impl Game {
    /// Whether nothing kills character `i` (its definition's *Cannot die*).
    pub(super) fn cannot_die(&self, i: usize) -> bool {
        self.loaded.entities.get(i).is_some_and(|e| e.kind == EntityKind::Character && self.project.db.character(&e.def).is_some_and(|d| d.cannot_die))
    }

    /// Character `i` would die, fall to 0 hit points or be knocked out now. One who can't stays on 1 hit point (at five levels of
    /// exhaustion when six would kill it) and its *Would have died* events run: true. False: it can, nothing happened.
    pub(super) fn spared(&mut self, i: usize) -> bool {
        if !self.cannot_die(i) {
            return false;
        }
        let who = Who::of(self.loaded.entities[i].uid);
        if let Some(l) = self.who_conditions_mut(who) {
            if conditions::rules(l).dead {
                conditions::set_exhaustion(l, 5);
            }
        }
        self.set_hp_at(i, 1);
        let now = gfx::prelude::get_time();
        if (now - self.loaded.entities[i].fighter.spared_at).abs() < TOGETHER {
            return true;
        }
        self.loaded.entities[i].fighter.spared_at = now;
        if self.fighting(self.loaded.entities[i].uid) {
            let line = crate::lang::tr_ui("{} stays on 1 hit point").replacen("{}", &self.who_name(who), 1);
            self.fight_log(line);
        }
        self.fire(GameEvent::WouldHaveDied, Source::Entity(self.loaded.entities[i].uid));
        true
    }
}
