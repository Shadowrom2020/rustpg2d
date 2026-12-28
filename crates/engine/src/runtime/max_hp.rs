//! Hit point maximums that drop (SRD 5.2.1, *Damage and Healing*: "Certain effects drain life energy, reducing a creature's Hit
//! Point maximum"): a hit, a save action or a spell takes some of it ([`crate::srd::MaxHpLoss`]: a wight's Life Drain, Harm), a
//! curse some every 24 hours (a mummy's), a poison some at each long rest (an otyugh's, `turns/casting.rs`). What is gone stands
//! among the conditions of whoever lost it (`conditions::max_hp_lost`), so it is saved and goes along with them; a long rest
//! or Greater Restoration gives it back; at 0 the creature dies.

use super::turns::Taken;
use super::who::Who;
use super::Game;
use crate::srd::conditions::{self, Buff};
use crate::srd::MaxHpLoss;

impl Game {
    /// Whether nothing gives `who` hit points back (Chill Touch, a mummy's curse).
    pub(super) fn cant_regain_hp(&self, who: Who) -> bool {
        conditions::no_healing(self.who_conditions(who), self.in_water(who))
    }

    /// Says that a healing did nothing for `who`.
    pub(super) fn says_no_healing(&mut self, who: Who) {
        let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("can't regain hit points"));
        if self.fight.is_some() {
            self.fight_log(line.clone());
        }
        self.ui.toast(line);
    }

    /// `target` was hit by `what`, or failed the save against it (`saved`: made it), and took `taken`: what `loss` takes off
    /// its hit point maximum.
    pub(super) fn lose_max_hp(&mut self, target: Who, loss: &MaxHpLoss, taken: &Taken, saved: bool, what: &str) {
        if loss.is_none() || (saved && !loss.on_save) {
            return;
        }
        let hurt: i32 = taken.iter().filter(|x| loss.damage_type.is_none() || x.1 == loss.damage_type).map(|x| x.0).sum();
        let rolled = if loss.dice.is_empty() { 0 } else { super::turns::roll_damage(&loss.dice, false) };
        self.lower_max_hp(target, if loss.by_damage { hurt } else { 0 } + rolled, loss.least as i32, what);
    }

    /// `n` off `who`'s hit point maximum, down to `least` (0: it dies there), until a long rest or magic brings it back.
    fn lower_max_hp(&mut self, who: Who, n: i32, least: i32, what: &str) {
        let out = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.out);
        let max = self.who_hp(who).1;
        // (Aura of Life: it can't be lowered. Dead already, or without hit points: nothing to take.)
        if n <= 0 || max <= 0 || out || (who.is_hero() && self.game_over.is_some()) || conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, Buff::MaxHpKept)) {
            return;
        }
        let n = n.min(max - least);
        if n <= 0 {
            return;
        }
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::lower_max_hp(l, n);
        }
        self.count_max_hp_lost(who);
        self.says_weakened(who, what, n);
        if n >= max {
            self.max_hp_gone(who);
        }
    }

    /// A spell of `source` raises `who`'s hit point maximum by `n` for `secs` seconds (0 = until it is ended), and its hit points by
    /// as much as the maximum rose: nothing more under the same spell already (Aid, Heroes' Feast), and a weaker casting takes
    /// nothing from a stronger one ("the most potent effect applies").
    pub(super) fn raise_max_hp(&mut self, who: Who, n: i32, secs: f32, source: &str) {
        let before = self.who_hp(who).1;
        let Some(l) = self.who_conditions_mut(who).filter(|_| n > 0) else { return };
        let spell = |s: &str| s.split('@').next().unwrap_or_default().to_string();
        if l.iter().any(|a| spell(&a.source) == spell(source) && matches!(a.buff, Some(Buff::MoreMaxHp { hp }) if hp > n)) {
            return;
        }
        conditions::apply_buff(l, Buff::MoreMaxHp { hp: n }, secs, source);
        self.count_max_hp_lost(who);
        let (hp, max) = self.who_hp(who);
        let more = max - before;
        if more <= 0 {
            return;
        }
        if self.fight.is_some() {
            let line = crate::lang::tr_ui("{}: +{} hit point maximum").replacen("{}", &self.who_name(who), 1).replacen("{}", &more.to_string(), 1);
            self.fight_log(line);
        }
        // (One at 0 hit points is up again. It doesn't regain them: what keeps healing away doesn't keep these.)
        if hp <= 0 {
            self.combat_heal(who, more);
        } else {
            self.set_hp(who, (hp + more).min(max));
        }
    }

    /// Says that `what` took `n` off `who`'s hit point maximum: in a fight's log, else a message when it is one of the party.
    pub(super) fn says_weakened(&mut self, who: Who, what: &str, n: i32) {
        let named = |g: &Self| crate::lang::tr_ui("{} weakens {}: -{} hit point maximum.").replacen("{}", what, 1).replacen("{}", &g.who_name(who), 1).replacen("{}", &n.to_string(), 1);
        if self.fight.is_some() {
            let line = named(self);
            self.fight_log(line);
        } else if self.sheet(who).is_some() {
            let line = if who.is_hero() { crate::lang::tr_ui("{} weakens you: -{} hit point maximum.").replacen("{}", what, 1).replacen("{}", &n.to_string(), 1) } else { named(self) };
            self.ui.toast(line);
        }
    }

    /// The maximum of `who`'s entity follows what is taken off it now, and its hit points never stay above it (the hero's
    /// maximum is worked out each time it is asked for).
    pub(super) fn count_max_hp_lost(&mut self, who: Who) {
        let lost = conditions::max_hp_lost(self.who_conditions(who));
        if let Some(e) = self.loaded.entities.who_mut(who).filter(|e| !who.is_hero() && e.max_hp > 0 && e.max_hp_lost != lost) {
            (e.max_hp, e.max_hp_lost) = ((e.max_hp + e.max_hp_lost - lost).max(1), lost);
        }
        let (hp, max) = self.who_hp(who);
        if hp > max && max > 0 {
            self.set_hp(who, max);
        }
    }

    /// `who`'s hit point maximum reached 0: it dies (SRD 5.2.1, *Hit Point Maximum of 0*).
    pub(super) fn max_hp_gone(&mut self, who: Who) {
        if self.fight.as_ref().is_some_and(|c| c.fighter(who).is_some()) {
            return self.dies(who);
        }
        match self.who_index(who) {
            None => {
                self.world.hero.hp = Some(0);
                self.player_defeated();
            }
            Some(i) if self.loaded.entities[i].summon.is_some() => self.unsummon(i),
            Some(i) if self.loaded.entities[i].companion.is_some() => self.member_dies(i, true),
            Some(i) => {
                self.set_hp_at(i, 0);
                self.defeat(i);
            }
        }
    }

    /// `who` finished a long rest: its hit point maximum is back, unless something keeps it away.
    pub(super) fn max_hp_rested(&mut self, who: Who) {
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::max_hp_rested(l);
        }
        self.count_max_hp_lost(who);
    }

    /// Magic gives `who` back all that was taken off its hit point maximum, a contagion's part too (Greater Restoration).
    pub(super) fn give_back_max_hp(&mut self, who: Who) {
        let sick: i32 = self.diseases_of(who).iter().map(|d| d.hp_lost).sum();
        let n = self.disease_hp_lost(who) + conditions::max_hp_more(self.who_conditions(who));
        if n <= 0 {
            return;
        }
        if let Some(l) = self.who_conditions_mut(who) {
            conditions::restore_max_hp(l);
        }
        if let Some(s) = self.sheet_mut(who) {
            s.diseases.iter_mut().for_each(|d| d.hp_lost = 0);
        }
        self.count_max_hp_lost(who);
        // (A contagion's part of a member's stands on its entity: `diseases.rs`.)
        if let Some(e) = self.loaded.entities.who_mut(who).filter(|_| !who.is_hero()) {
            e.max_hp += sick;
        }
        let line = crate::lang::tr_ui("{}: +{} hit point maximum").replacen("{}", &self.who_name(who), 1).replacen("{}", &n.to_string(), 1);
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
    }

    /// Every frame (cheap): what `who`'s curses take off its hit point maximum every 24 hours (a mummy's: 3d6).
    pub(super) fn curse_takes_max_hp(&mut self, who: Who) {
        if !conditions::curses(self.who_conditions(who)).any(|d| !d.max_hp_dice.is_empty()) {
            return;
        }
        let now = self.world.total_hours();
        let mut due: Vec<(String, String)> = Vec::new();
        for a in self.who_conditions_mut(who).into_iter().flatten() {
            let Some(Buff::Curse { name, does }) = a.buff.as_ref().filter(|b| matches!(b, Buff::Curse { does, .. } if !does.max_hp_dice.is_empty())) else { continue };
            let last = *a.since.get_or_insert(now);
            if now - last >= 24.0 {
                due.push((name.clone(), does.max_hp_dice.clone()));
                a.since = Some(last + 24.0);
            }
        }
        for (name, dice) in due {
            let what = self.curse_name(&name);
            self.lower_max_hp(who, super::turns::roll_damage(&dice, false), 0, &what);
        }
    }
}
