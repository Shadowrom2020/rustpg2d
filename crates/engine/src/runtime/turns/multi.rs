//! What belongs to a creature's Multiattack (`StatBlock::multiattack_of`): the attacks, save actions and spells it names, each
//! so many times; whatever it doesn't name takes the whole action instead (SRD 5.2.1, *Multiattack*). And the AI's judgement
//! whether something is worth the place of attacks.

use super::ai_cast::{average, control_weight};
use super::{AttackSpec, Game, Turn, Who};
use crate::srd::conditions::{self, Condition};
use crate::srd::statblock::{multi_attacks_left, spend_multi};
use crate::srd::{MultiUse, StatAction, StatBlock};

impl Turn {
    /// Whether the Attack action (a Multiattack) is under way and goes on, or is still to be taken.
    pub(super) fn attacks_on(&self) -> bool {
        self.attacks_left > 0 && (!self.action || self.begun)
    }

    /// Whether `what` can be used now: as part of the Multiattack under way, else with the action.
    pub(super) fn can_use(&self, what: MultiUse) -> bool {
        !self.action || self.names(what)
    }

    /// Whether the Multiattack has `what` as one of its parts left.
    pub(super) fn names(&self, what: MultiUse) -> bool {
        (!self.action || self.begun) && self.multi.iter().any(|p| p.takes(what))
    }

    /// The Attack action begins anew, with these attacks and parts (a turn's start, Action Surge).
    pub(super) fn attack_anew(&mut self, attacks: u32, parts: Vec<crate::srd::MultiPart>) {
        self.attacks_left = if parts.is_empty() { attacks } else { multi_attacks_left(&parts) };
        (self.multi, self.begun) = (parts, false);
    }

    /// `what` was used: one of the Multiattack's parts, else the whole action.
    pub(super) fn used(&mut self, what: MultiUse) {
        let named = self.names(what);
        self.action = true;
        if named && spend_multi(&mut self.multi, what) {
            self.begun = true;
            self.attacks_left = multi_attacks_left(&self.multi);
        } else if matches!(what, MultiUse::Attack(_)) && self.multi.is_empty() {
            self.begun = true;
            self.attacks_left = self.attacks_left.saturating_sub(1);
        } else {
            self.multi.clear();
            self.attacks_left = 0;
        }
    }
}

/// The average damage of an attack that hits.
fn worth(s: &AttackSpec) -> i32 {
    average(&s.dice) + s.extra.iter().filter(|x| x.moved_ft == 0).map(|x| average(&x.dice)).sum::<i32>()
}

/// The average damage of a failed save against `a`.
pub(super) fn action_damage(a: &StatAction) -> i32 {
    average(&a.dice) + a.extra.iter().map(|x| average(&x.dice)).sum::<i32>()
}

impl Game {
    /// The parts of `who`'s Multiattack (none for one with a class, and for one whose Multiattack is so many of any attack).
    pub(super) fn multi_parts(&self, who: Who) -> Vec<crate::srd::MultiPart> {
        if who == Who::HERO && self.world.hero.shape.is_none() {
            return Vec::new();
        }
        self.who_block(who).map(|b| b.multiattack_of).unwrap_or_default()
    }

    /// The name of `spec` as the Multiattack's parts know it: a strike with the bare hand by one whose weapons are thrown takes
    /// the place of any of its attacks.
    fn multi_name(&self, who: Who, spec: &AttackSpec) -> String {
        let c = self.fight.as_ref().map(|c| &c.turn.multi);
        let own = self.who_block(who).is_none_or(|b| b.attacks.iter().any(|a| a.name == spec.name));
        match c.and_then(|m| m.iter().flat_map(|p| &p.attacks).next()).filter(|_| !own) {
            Some(n) => n.clone(),
            None => spec.name.clone(),
        }
    }

    /// Whether `who`, whose turn it is, can attack with `spec` now: as part of its Multiattack, or with its whole action.
    pub(super) fn attack_fits(&self, who: Who, spec: &AttackSpec) -> bool {
        let name = self.multi_name(who, spec);
        self.fight.as_ref().is_some_and(|c| c.turn.attacks_on() && (c.turn.multi.is_empty() || c.turn.can_use(MultiUse::Attack(&name))))
    }

    /// Whether `spec` is an attack of `who`'s Multiattack (true without named parts).
    pub(super) fn attack_named(&self, who: Who, spec: &AttackSpec) -> bool {
        let name = self.multi_name(who, spec);
        self.fight.as_ref().is_some_and(|c| c.turn.multi.is_empty() || c.turn.names(MultiUse::Attack(&name)))
    }

    /// `who` made an attack of its Attack action with `spec`.
    pub(super) fn attack_spent(&mut self, who: Who, spec: &AttackSpec) {
        let name = self.multi_name(who, spec);
        if let Some(c) = &mut self.fight {
            c.turn.attacked = true;
            c.turn.used(MultiUse::Attack(&name));
        }
    }

    /// Whether a ready save action `a` of `who`'s can be used this turn: with the Bonus Action, as part of its Multiattack, or
    /// with the whole action.
    pub(super) fn action_open(&self, a: &StatAction) -> bool {
        self.fight.as_ref().is_some_and(|c| if a.bonus { !c.turn.bonus } else { c.turn.can_use(MultiUse::Action(&a.name)) })
    }

    /// Whether `foes` could be given `c` still: one of them neither has it nor is immune to it.
    fn could_have(&self, foes: &[Who], c: Condition) -> bool {
        foes.iter().any(|w| !conditions::has(self.who_conditions(*w), c) && !self.immune_to_condition(*w, c))
    }

    /// Whether save action `a` of `who`'s, which catches `caught`, is worth what it takes: always one of the Multiattack's own
    /// parts, one with limited uses, one that takes a foe out of the fight; instead of attacks only for as much damage as
    /// theirs, for a condition (in one attack's place), or when `who` can attack nobody this turn.
    pub(super) fn action_worth(&self, who: Who, a: &StatAction, caught: &[Who], hits: bool) -> bool {
        let Some(t) = self.fight.as_ref().map(|c| &c.turn) else { return false };
        if a.bonus || t.multi.is_empty() || !hits {
            return true;
        }
        let what = MultiUse::Action(&a.name);
        let gives = a.condition.filter(|c| self.could_have(caught, *c));
        if t.names(what) {
            return gives.is_some() || a.recharge > 0 || a.per_day > 0 || self.worth_the_place(who, what, action_damage(a) * caught.len() as i32);
        }
        a.recharge > 0 || a.per_day > 0 || a.dice.is_empty() || gives.is_some_and(|c| control_weight(c) >= 3) || self.worth_the_place(who, what, action_damage(a) * caught.len() as i32)
    }

    /// Whether `damage` is at least what `who`'s attacks deal in the place `what` takes of its Multiattack: an attack of the same
    /// part, the other way's share, the whole of it when no part names `what`.
    pub(super) fn worth_the_place(&self, who: Who, what: MultiUse, damage: i32) -> bool {
        let (Some(t), Some(b)) = (self.fight.as_ref().map(|c| &c.turn), self.who_block(who)) else { return false };
        let specs = self.attack_specs(who);
        let best = |names: &[String]| specs.iter().filter(|s| names.iter().any(|n| n.eq_ignore_ascii_case(&s.name))).map(worth).max().unwrap_or(0);
        let way = |w: u32| t.multi.iter().filter(|p| p.way == w).map(|p| best(&p.attacks) * p.times as i32).sum::<i32>();
        match t.multi.iter().filter(|p| p.takes(what)).min_by_key(|p| p.attacks.len()) {
            Some(p) if !p.attacks.is_empty() => damage >= best(&p.attacks),
            Some(p) => t.multi.iter().filter(|x| x.way != p.way).map(|x| way(x.way)).max().is_none_or(|other| damage * p.times as i32 >= other),
            None => damage >= b.multiattack_of.iter().map(|p| way(p.way)).max().unwrap_or(0),
        }
    }
}

/// Whether `b` has a save action that asks for what `state` says of its target, and that isn't only a legendary one.
pub(super) fn asks_for(b: &StatBlock, state: crate::srd::TargetState) -> impl Iterator<Item = &StatAction> {
    b.actions.iter().filter(move |a| !a.legendary_only && a.only_on.contains(&state))
}
