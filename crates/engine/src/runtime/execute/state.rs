//! The actions of the group *Game state*: money, experience, quests, factions, timers, functions.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_state(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        match action {
            Action::Heal { amount } => {
                // (Whoever set the event off: a party member who talks to the healer is healed, 0.44.)
                match ctx.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => self.heal_entity(i, *amount),
                    None => self.heal(*amount),
                }
                Step::Continue
            }
            Action::HealCharacter { target, amount } => {
                self.heal_character(target, *amount, ctx.owner);
                Step::Continue
            }
            Action::CallCommon { id } => Step::Insert(self.common_actions(id, ctx)),
            Action::StartTimer { name, seconds, shown, function, event } => {
                self.start_timer(name, *seconds, *shown, function, event);
                Step::Continue
            }
            Action::StopTimer { name } => {
                self.world.story.timers.remove(name);
                Step::Continue
            }
            Action::SetFaction { target, faction } => {
                self.set_faction(target, faction, ctx.owner);
                Step::Continue
            }
            Action::ChangeStanding { faction, amount } => {
                self.change_standing(faction, *amount);
                Step::Continue
            }
            Action::Quest { quest, op, stage } => {
                // What the quest editor describes around it (step actions, rewards) runs next.
                let follow = self.quest_changed(quest, *op, *stage, ctx.subject);
                if follow.is_empty() {
                    Step::Continue
                } else {
                    Step::Insert(follow)
                }
            }
            Action::Parallel { actions } => {
                if !actions.is_empty() {
                    let mut r = ActionRunner::default();
                    r.push(actions, ctx);
                    self.events.side.push(r);
                }
                Step::Continue
            }
            Action::Autosave => {
                // The event that queued it is still running; it saves once that is done.
                self.saving.autosave_pending = true;
                Step::Continue
            }
            Action::GiveXp { amount, target } => {
                if target.is_empty() || target.eq_ignore_ascii_case("player") {
                    self.give_xp(*amount);
                } else {
                    self.give_member_xp(target, ctx.owner, *amount);
                }
                Step::Continue
            }
            Action::GiveMoney { cp } => {
                self.give_money_action(*cp);
                Step::Continue
            }
            Action::TakeMoney { cp } => {
                self.take_money_action(*cp);
                Step::Continue
            }
            Action::Fall { feet } => {
                self.fall(*feet, "", "", None);
                Step::Continue
            }
            Action::Nourish { food, water } => {
                // (Who uses the item eats or drinks it, a party member too.)
                self.nourish(ctx.member().map_or(super::who::Who::HERO, super::who::Who::of), *food, *water);
                Step::Continue
            }
            Action::SetAlignment { law, morality } => {
                self.set_alignment_axes(*law, *morality);
                Step::Continue
            }
            Action::SetGod { god } => {
                self.set_god(god);
                Step::Continue
            }
            Action::UnlockAchievement { id } => {
                self.unlock_achievement(id);
                Step::Continue
            }
            Action::Emit { name } => {
                Step::Insert(self.collect(&GameEvent::Custom { name: name.clone() }, &Source::Broadcast))
            }
            Action::RunScript { function } => {
                self.sync_script_player();
                self.script_event(ctx);
                self.enter_subject(ctx);
                let actions = self.scripts.call(&mut self.world, function, ctx.owner);
                self.scripts.set_speaker(None);
                Step::Insert(actions.into_iter().map(|a| (a, ctx.clone())).collect())
            }
            _ => not_here(action),
        }
    }
}
