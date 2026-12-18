//! Heroic Inspiration (SRD 5.2.1, *Heroic Inspiration*): the hero holds one at a time (`WorldState::heroic_inspiration`),
//! given by a script (`give_heroic_inspiration()`) or the *Heroic inspiration* action. It rerolls the hero's first
//! failed d20 test (a check or a saving throw in `WorldState::check`, an attack roll and a death saving throw in a
//! fight): by itself with the option *Auto*, or once the player armed it with *Keep it* (the fight's class window, the
//! action bar's *Class* list outside fights).
//! The HUD shows it as a badge, the character window as a row; `inspiration=` in the status.

use super::Game;

impl Game {
    /// Once a frame: with *Auto* a held inspiration is armed; what was given or spent is said.
    pub(super) fn inspiration_frame(&mut self) {
        let keep = self.settings.keep_inspiration;
        if !keep {
            self.world.inspiration_armed = self.world.heroic_inspiration;
        } else if !self.inspiration_kept {
            // (Switched to *Keep it*: what *Auto* armed waits for the player again.)
            self.world.inspiration_armed = false;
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
    /// list): the next failed d20 test of the hero's is rolled again (a check or a saving throw outside fights; an
    /// attack roll and a death save too in one).
    pub(super) fn arm_inspiration(&mut self) -> Result<(), &'static str> {
        if !self.world.heroic_inspiration {
            return Err("No Heroic Inspiration");
        }
        self.world.inspiration_armed = true;
        if self.fight.is_some() {
            let line = format!("{}: {}", self.who_name(super::turns::Who::Player), crate::lang::tr_ui("Heroic Inspiration ready"));
            self.fight_log(line);
        } else {
            self.ui.toast(crate::lang::tr_ui("Heroic Inspiration ready").into_owned());
        }
        Ok(())
    }

    /// Whether the hero holds Heroic Inspiration kept for the player to arm (the option *Keep it*): the action bar
    /// offers it outside fights, the class window in one.
    pub(super) fn inspiration_kept_by_hand(&self) -> bool {
        self.settings.keep_inspiration && self.world.heroic_inspiration
    }

    /// `inspiration=none|held|armed`.
    pub(super) fn inspiration_status(&self) -> &'static str {
        match (self.world.heroic_inspiration, self.world.inspiration_armed) {
            (false, _) => "none",
            (true, false) => "held",
            (true, true) => "armed",
        }
    }

    /// `exhaustion=LEVEL` with what it does (SRD 5.2.1): `2:d20-4:speed-10ft`; `0` without.
    pub(super) fn exhaustion_status(&self) -> String {
        let r = crate::srd::conditions::rules(&self.world.effects);
        match crate::srd::conditions::exhaustion(&self.world.effects) {
            0 => "0".into(),
            n => format!("{n}:d20-{}:speed-{}ft", r.d20_penalty, r.speed_less_ft),
        }
    }
}
