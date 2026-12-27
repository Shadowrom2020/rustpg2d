//! The actions of the group *Rules (SRD 5.2.1)*: conditions, rests, fights, damage, checks of several.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_rules(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        match action {
            Action::SetSkill { skill, level } => {
                self.world.set_proficient(skill, *level > 0);
                Step::Continue
            }
            Action::DamageAround { damage, radius, damage_type } => {
                self.damage_around(*damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::DamageArea { x, y, radius, damage, damage_type } => {
                let ts = self.ts();
                self.damage_at(vec2(*x, *y) * ts, *damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::Douse { x, y, radius } => {
                self.douse_at(vec2(*x, *y), *radius);
                Step::Continue
            }
            Action::HealArea { x, y, radius, amount } => {
                let ts = self.ts();
                self.heal_area(vec2(*x, *y) * ts, *radius, *amount);
                Step::Continue
            }
            Action::ApplyEffect { target, effect } => {
                self.apply_effect(target, ctx.owner, effect);
                Step::Continue
            }
            Action::CureEffect { target, kind } => {
                self.cure_effect(target, ctx.owner, *kind);
                Step::Continue
            }
            Action::Sleep { hours } | Action::LongRest { hours } => {
                if self.start_sleep(*hours) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::ShortRest => {
                self.open_short_rest();
                Step::Continue
            }
            Action::StartCombat => {
                self.start_combat(false, false);
                Step::Continue
            }
            Action::SetClass { target, class, level } => {
                self.set_class_of(target, class, *level, ctx.owner);
                Step::Continue
            }
            Action::HeroicInspiration => {
                self.give_inspiration(ctx.member().map_or(Who::HERO, Who::of));
                Step::Continue
            }
            Action::GiveFeat { feat } => {
                self.give_feat(feat);
                Step::Continue
            }
            Action::LiftCurse { target } => {
                self.curse_named(target, ctx.owner, None);
                Step::Continue
            }
            Action::ClimbOut { target } => {
                let who = self.who_named(target, ctx.owner);
                match who {
                    Some(w) => {
                        if let Err(why) = self.climb_out(w) {
                            crate::say!(Events, "Climb out: {target}: {why}");
                        }
                    }
                    None => crate::say!(Events, "Climb out: no character '{target}' on this map"),
                }
                Step::Continue
            }
            Action::DisarmTrap { target } => {
                self.disarm_named_trap(target);
                Step::Continue
            }
            Action::Poison { target, item } => {
                self.poison_named(target, ctx.owner, item);
                Step::Continue
            }
            // (Set off by a party member: that member catches it, or is cured; 0.44.)
            Action::ExposeDisease { disease, save } => {
                self.expose_disease(ctx.subject.unwrap_or(who::Who::HERO), disease, *save);
                Step::Continue
            }
            Action::CureDisease { disease } => {
                self.cure_disease(ctx.subject.unwrap_or(who::Who::HERO), disease);
                Step::Continue
            }
            Action::DamageProp { target, amount, damage_type } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.object_of(i).is_some()) {
                    Some(i) => {
                        let n = self.object_of(i).map_or(0, |o| o.damage_taken(*amount, *damage_type));
                        self.damage_object(i, n);
                    }
                    None => crate::say!(Events, "Damage prop: no prop '{target}' with object statistics here"),
                }
                Step::Continue
            }
            Action::GroupCheck { what, dc, then, otherwise } => {
                let branch = if self.group_check(what, *dc) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            Action::Contest { what, target, against, then, otherwise } => {
                let branch = if self.contest(what, target, against, ctx.owner) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            _ => not_here(action),
        }
    }
}
