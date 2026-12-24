//! Heroic Inspiration (SRD 5.2.1, *Heroic Inspiration*): the hero holds one at a time (`WorldState::heroic_inspiration`),
//! given by a script (`give_heroic_inspiration()`) or the *Heroic inspiration* action. It rerolls the hero's first
//! failed d20 test (a check or a saving throw in `WorldState::check`, an attack roll and a death saving throw in a
//! fight): by itself with the option *Auto*, or once the player armed it with *Keep it* (the fight's class window, the
//! action bar's *Class* list outside fights).
//! The HUD shows it as a badge, the character window as a row; `inspiration=` in the status. Each party member holds
//! its own (`Companion::inspiration`, 0.44): a human's at a long rest, spent on its own failed attack rolls, checks,
//! saves and death saves the same way, armed in its Class window on its turn with *Keep it*; `companions=` says it.

use super::turns::Who;
use super::Game;

impl Game {
    /// Once a frame: with *Auto* a held inspiration is armed; what was given or spent is said.
    pub(super) fn inspiration_frame(&mut self) {
        let keep = self.settings.keep_inspiration;
        if !keep {
            self.world.hero.inspiration_armed = self.world.heroic_inspiration;
        } else if !self.inspiration_kept {
            // (Switched to *Keep it*: what *Auto* armed waits for the player again.)
            self.world.hero.inspiration_armed = false;
        }
        self.inspiration_kept = keep;
        if std::mem::take(&mut self.world.inspiration_given) {
            self.ui.toast(crate::lang::tr_ui("You gain Heroic Inspiration.").into_owned());
        }
        if std::mem::take(&mut self.world.inspiration_spent) {
            self.ui.toast(crate::lang::tr_ui("Heroic Inspiration: the roll is made again.").into_owned());
        }
    }

    /// The class window's *Heroic Inspiration* (with *Keep it*), in a fight or outside one (the action bar's *Class*
    /// list): the next failed d20 test of `who`'s (the hero's, or the party member's whose turn the player plays) is
    /// rolled again (a check or a saving throw outside fights; an attack roll and a death save too in one).
    pub(super) fn arm_inspiration(&mut self, who: Who) -> Result<(), &'static str> {
        match who {
            Who::Player => {
                if !self.world.heroic_inspiration {
                    return Err("No Heroic Inspiration");
                }
                self.world.hero.inspiration_armed = true;
            }
            Who::Npc(uid) => {
                let k = self.member_save_index(uid).filter(|k| self.world.companions[*k].inspiration).ok_or("No Heroic Inspiration")?;
                self.world.companions[k].sheet.inspiration_armed = true;
            }
        }
        if self.fight.is_some() {
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Heroic Inspiration ready"));
            self.fight_log(line);
        } else {
            self.ui.toast(crate::lang::tr_ui("Heroic Inspiration ready").into_owned());
        }
        Ok(())
    }

    /// Whether `who` holds Heroic Inspiration: the hero's, a party member's own (0.44).
    pub(super) fn holds_inspiration(&self, who: Who) -> bool {
        match who {
            Who::Player => self.world.heroic_inspiration,
            Who::Npc(uid) => self.member_save_index(uid).is_some_and(|k| self.world.companions[k].inspiration),
        }
    }

    /// Whether `who`'s Heroic Inspiration is armed (with *Auto* a held one always is).
    pub(super) fn inspiration_is_armed(&self, who: Who) -> bool {
        match who {
            Who::Player => self.world.hero.inspiration_armed,
            Who::Npc(uid) => self.member_save_index(uid).is_some_and(|k| self.world.companions[k].inspiration && (self.world.companions[k].sheet.inspiration_armed || !self.settings.keep_inspiration)),
        }
    }

    /// Spends `who`'s Heroic Inspiration on a failed d20 test when it is held and armed: the hero's
    /// (`WorldState::spend_inspiration`), a party member's own (0.44; the game says so). Whether it was spent.
    pub(super) fn spend_heroic(&mut self, who: Who) -> bool {
        let Who::Npc(uid) = who else { return self.world.spend_inspiration() };
        if !self.inspiration_is_armed(who) {
            return false;
        }
        let Some(k) = self.member_save_index(uid) else { return false };
        let c = &mut self.world.companions[k];
        (c.inspiration, c.sheet.inspiration_armed) = (false, false);
        let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Heroic Inspiration: the roll is made again."));
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
        true
    }

    /// A long rest: party members whose traits give Heroic Inspiration at one gain theirs (a human's Resourceful, as
    /// the hero's).
    pub(super) fn members_inspiration_on_rest(&mut self) {
        let uids: Vec<u32> = self.loaded.entities.iter().filter(|e| e.companion.as_ref().is_some_and(|l| !l.ai)).map(|e| e.uid).collect();
        for uid in uids {
            if !self.who_traits(Who::Npc(uid)).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::InspirationOnLongRest)) {
                continue;
            }
            let Some(k) = self.member_save_index(uid) else { continue };
            if !self.world.companions[k].inspiration {
                self.world.companions[k].inspiration = true;
                let line = crate::lang::tr_ui("{} gains Heroic Inspiration.").replacen("{}", &self.who_name(Who::Npc(uid)), 1);
                self.ui.toast(line);
            }
        }
    }

    /// *Give Heroic Inspiration* for an event party member `uid` set off (0.44): it gains its own (said in a toast).
    pub(super) fn give_member_inspiration(&mut self, uid: u32) {
        let Some(k) = self.member_save_index(uid) else { return };
        if !self.world.companions[k].inspiration {
            self.world.companions[k].inspiration = true;
            let line = crate::lang::tr_ui("{} gains Heroic Inspiration.").replacen("{}", &self.who_name(Who::Npc(uid)), 1);
            self.ui.toast(line);
        }
    }

    /// Whether `who` (the hero, a party member) holds Heroic Inspiration kept for the player to arm (the option *Keep
    /// it*): the action bar offers it outside fights to the one who acts, the class window in one.
    pub(super) fn inspiration_kept_by_hand(&self, who: Who) -> bool {
        self.settings.keep_inspiration && self.holds_inspiration(who)
    }

    /// `inspiration=none|held|armed`.
    pub(super) fn inspiration_status(&self) -> &'static str {
        match (self.world.heroic_inspiration, self.world.hero.inspiration_armed) {
            (false, _) => "none",
            (true, false) => "held",
            (true, true) => "armed",
        }
    }

    /// `exhaustion=LEVEL` with what it does (SRD 5.2.1): `2:d20-4:speed-10ft`; `0` without.
    pub(super) fn exhaustion_status(&self) -> String {
        let r = crate::srd::conditions::rules(&self.world.hero.effects);
        match crate::srd::conditions::exhaustion(&self.world.hero.effects) {
            0 => "0".into(),
            n => format!("{n}:d20-{}:speed-{}ft", r.d20_penalty, r.speed_less_ft),
        }
    }
}
