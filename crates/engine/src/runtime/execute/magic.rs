//! The actions of the group *Magic*: learning, teaching and casting spells.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_magic(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        match action {
            Action::TeachSpell { target, spell } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.teach_character(i, spell);
                }
                Step::Continue
            }
            Action::LearnSpell { spell } => {
                match ctx.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => {
                        self.teach_character(i, spell);
                    }
                    None => {
                        self.learn_spell(spell);
                    }
                }
                Step::Continue
            }
            Action::CastSpell { spell, target, free } => {
                self.cast_spell_action(spell, target, *free, ctx.owner, ctx.subject.unwrap_or(who::Who::HERO));
                Step::Continue
            }
            _ => not_here(action),
        }
    }
}
