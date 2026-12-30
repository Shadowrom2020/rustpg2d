//! Healing in a fight and at 0 hit points: falling, death saving throws, getting up again, dying at once, knocked out.

use super::*;

impl Game {
    /// Healing in a fight: a creature at 0 HP gets up.
    pub(in crate::runtime) fn combat_heal(&mut self, who: Who, amount: i32) {
        if amount <= 0 {
            return;
        }
        // (Chill Touch, a mummy's curse: no hit points back for now.)
        if self.cant_regain_hp(who) {
            let name = self.who_name(who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("can't regain hit points")));
            return;
        }
        self.gain_hp(who, amount);
        let down = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.down);
        if down {
            self.revive(who, 0);
        } else if self.fight.is_none() {
            // (Outside a fight, a potion or a healing spell: a member lying stable gets up, and its HP is saved.)
            if let Some(i) = self.who_index(who) {
                self.companion_healed(i);
            }
        }
    }

    /// The hero or a party member drops to 0 HP: unconscious, death saves from its next turn.
    pub(super) fn falls(&mut self, who: Who) {
        self.frees_the_curse(who);
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::apply(l, &ConditionSpec::new(Condition::Unconscious, 0.0));
        }
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.down = true;
                f.mon.felled_by = self.resolving.killer;
                f.saves = DeathSaves::default();
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("falls unconscious")));
        }
        self.check_over();
    }

    /// Back up from 0 HP (healed, a natural 20, the fight's end): at least `hp` HP.
    pub(in crate::runtime) fn revive(&mut self, who: Who, hp: i32) {
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::remove(l, Condition::Unconscious);
        }
        self.set_hp(who, self.who_hp(who).0.max(hp));
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.down = false;
            f.mon.felled_by = None;
            f.saves = DeathSaves::default();
        }
    }

    /// Out of the fight for good: characters are defeated (loot, Defeat triggers, XP); the hero
    /// dies (game over), a party member dies.
    pub(in crate::runtime) fn dies(&mut self, who: Who) {
        // (Dead already, by a burst in the middle of what killed it: nobody dies twice.)
        if self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.out) {
            return;
        }
        // (One who can't: on 1 hit point, and its events say what happens.)
        if self.who_index(who).is_some_and(|i| self.spared(i)) {
            return;
        }
        self.frees_the_curse(who);
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.out = true;
                f.down = false;
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("dies")));
        }
        // (Whom it swallowed is out; dead inside another, it lies beside that one.)
        self.opens_up(who);
        match who {
            Who::HERO => {
                self.world.hero.hp = Some(0);
                self.nobody_inside();
                self.fight = None;
                self.player_defeated();
            }
            _ => {
                if let Some(i) = self.who_index(who) {
                    self.set_hp_at(i, 0);
                    // (A summoned creature vanishes.)
                    if self.loaded.entities[i].summon.is_some() {
                        self.unsummon(i);
                        self.check_over();
                        return;
                    }
                    // (A magmin's Death Burst: before its body is gone, on those around it.)
                    self.bursts(who);
                    if self.loaded.entities[i].companion.is_some() {
                        // (A party member dies by the rules: its body lies where it fell, `dead_members.rs`.)
                        self.member_dies(i, true);
                    } else {
                        self.defeat(i);
                    }
                }
                self.check_over();
            }
        }
    }

    /// Massive damage: dead at once, no death saves ("dies instantly").
    pub(super) fn dies_instantly(&mut self, who: Who) {
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("massive damage")));
        self.dies(who);
    }

    /// A foe the player chose to knock out: out of the fight, unconscious on 1 HP (SRD 5.2.1); it counts
    /// as defeated (experience, loot, *Defeat* triggers) but lies where it fell until the hero
    /// leaves the map (saved as defeated), and `knocked_out` remembers it.
    pub(super) fn knocked_out(&mut self, who: Who) {
        self.frees_the_curse(who);
        let name = self.who_name(who);
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.out = true;
                f.down = false;
            }
            c.log(format!("{name} {}", crate::lang::tr_ui("is knocked out")));
        }
        self.opens_up(who);
        if let Some(i) = self.who_index(who) {
            self.knock_out_entity(i);
        }
        self.check_over();
    }

    /// `who` is down (the current fighter; outside a fight one dying, `dying.rs`): a death saving throw (into the roll log).
    pub(super) fn death_save(&mut self, who: Who) {
        // (Beacon of Hope: advantage.)
        let hope = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Hope));
        let roll = || if hope { crate::srd::dice::die(20).max(crate::srd::dice::die(20)) } else { crate::srd::dice::die(20) };
        // (Exhaustion: 2 less a level, SRD 5.2.1.)
        let pen = conditions::d20_penalty(self.who_conditions(who));
        let name = self.who_name(who);
        if self.saves_of(who).is_none_or(|s| s.stable) {
            return;
        }
        let record = |label: String, d: u32| crate::srd::RollRecord { label, id: "death-save".into(), dice: format!("d20 ({d})"), modifier: -pen as i64, total: d as i64 - pen as i64, dc: 10, success: Some(rules::death_save_succeeds(d, pen)), natural: if d == 20 || d == 1 { d as u8 } else { 0 }, mode: if hope { Mode::Advantage } else { Mode::Normal } };
        let mut label = format!("{name}: {}", crate::lang::tr_ui("death save"));
        let mut d = roll();
        // (Heroic Inspiration: the hero's (a party member's) failed death save is rolled again; the failure stays in the log.)
        if !rules::death_save_succeeds(d, pen) && self.holds_inspiration(who) && self.spend_heroic(who) {
            self.world.log_roll(record(label.clone(), d));
            self.say_of_fallen(format!("{name}: {}", crate::lang::tr_ui("heroic inspiration")));
            d = roll();
            label = format!("{label} ({})", crate::state::HEROIC_REROLL);
        }
        let Some(saves) = self.saves_of(who) else { return };
        let out = saves.roll(d, pen);
        let (s, fl) = (saves.successes, saves.failures);
        self.world.log_roll(record(label, d));
        self.say_of_fallen(format!("{name}: {} {d} ({s}/{fl})", crate::lang::tr_ui("death save")));
        match out {
            DeathOutcome::Up => self.revive(who, 1),
            DeathOutcome::Dead => {
                self.turns.dying.retain(|d| d.who != who);
                self.dies(who)
            }
            DeathOutcome::Stable => {
                self.say_of_fallen(format!("{name} {}", crate::lang::tr_ui("is stable")));
                self.check_over();
            }
            DeathOutcome::Going => {}
        }
    }
}
