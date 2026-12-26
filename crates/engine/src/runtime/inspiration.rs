//! Heroic Inspiration (SRD 5.2.1, *Heroic Inspiration*): the hero and each party member hold their own, one at a time
//! (`CharacterState::inspiration`), given by a script (`give_heroic_inspiration()`), the *Heroic inspiration* action or a
//! human's long rest. It rerolls its holder's first failed d20 test (a check or a saving throw, `WorldState::check` for the
//! hero's; an attack roll and a death saving throw in a fight): by itself with the option *Auto*, or once the player armed
//! it with *Keep it* (the fight's class window, the action bar's *Class* list outside fights).
//! The HUD shows the hero's as a badge, the character window as a row; `inspiration=` in the status, a member's in
//! `companions=`.

use super::who::Who;
use super::Game;

impl Game {
    /// Once a frame: with *Auto* a held inspiration is armed; what was given or spent is said.
    pub(super) fn inspiration_frame(&mut self) {
        let keep = self.settings.keep_inspiration;
        if !keep {
            self.world.hero.inspiration_armed = self.world.hero.inspiration;
        } else if !self.seen.inspiration_kept {
            // (Switched to *Keep it*: what *Auto* armed waits for the player again.)
            self.world.hero.inspiration_armed = false;
        }
        self.seen.inspiration_kept = keep;
        for name in std::mem::take(&mut self.world.asks.inspiration_given) {
            if let Some(who) = self.who_named(&name, None) {
                self.say_inspired(who);
            }
        }
        if std::mem::take(&mut self.world.asks.inspiration_spent) {
            self.ui.toast(crate::lang::tr_ui("Heroic Inspiration: the roll is made again.").into_owned());
        }
    }

    /// The class window's *Heroic Inspiration* (with *Keep it*), in a fight or outside one (the action bar's *Class*
    /// list): the next failed d20 test of `who`'s (the hero's, or the party member's whose turn the player plays) is
    /// rolled again (a check or a saving throw outside fights; an attack roll and a death save too in one).
    pub(super) fn arm_inspiration(&mut self, who: Who) -> Result<(), &'static str> {
        if !self.holds_inspiration(who) {
            return Err("No Heroic Inspiration");
        }
        self.sheet_mut(who).ok_or("No Heroic Inspiration")?.inspiration_armed = true;
        if self.fight.is_some() {
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Heroic Inspiration ready"));
            self.fight_log(line);
        } else {
            self.ui.toast(crate::lang::tr_ui("Heroic Inspiration ready").into_owned());
        }
        Ok(())
    }

    /// Whether `who` holds Heroic Inspiration.
    pub(super) fn holds_inspiration(&self, who: Who) -> bool {
        self.sheet(who).is_some_and(|s| s.inspiration)
    }

    /// Whether `who`'s Heroic Inspiration is armed (with *Auto* a held one always is).
    pub(super) fn inspiration_is_armed(&self, who: Who) -> bool {
        self.sheet(who).is_some_and(|s| s.inspiration && (s.inspiration_armed || !self.settings.keep_inspiration))
    }

    /// Spends `who`'s Heroic Inspiration on a failed d20 test when it is held and armed (the game says so). Whether it
    /// was spent.
    pub(super) fn spend_heroic(&mut self, who: Who) -> bool {
        if !self.inspiration_is_armed(who) {
            return false;
        }
        if let Some(s) = self.sheet_mut(who) {
            (s.inspiration, s.inspiration_armed) = (false, false);
        }
        let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Heroic Inspiration: the roll is made again."));
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
        true
    }

    /// `who` gains Heroic Inspiration (one at a time), said in a toast: a human's long rest, the *Heroic inspiration*
    /// action of an event it set off.
    pub(super) fn give_inspiration(&mut self, who: Who) {
        let Some(s) = self.sheet_mut(who).filter(|s| !s.inspiration) else { return };
        s.inspiration = true;
        self.say_inspired(who);
    }

    fn say_inspired(&mut self, who: Who) {
        let line = self.said_of(who, "You gain Heroic Inspiration.", "{} gains Heroic Inspiration.");
        self.ui.toast(line);
    }

    /// Whether `who` (the hero, a party member) holds Heroic Inspiration kept for the player to arm (the option *Keep
    /// it*): the action bar offers it outside fights to the one who acts, the class window in one.
    pub(super) fn inspiration_kept_by_hand(&self, who: Who) -> bool {
        self.settings.keep_inspiration && self.holds_inspiration(who)
    }

    /// `inspiration=none|held|armed`.
    pub(super) fn inspiration_status(&self) -> &'static str {
        match (self.world.hero.inspiration, self.world.hero.inspiration_armed) {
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
