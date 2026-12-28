//! The actions of the group *Talking*: what is said, asked and shown on a face.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_talking(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        match action {
            Action::Dialog { speaker: raw, text } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_dialog(&speaker, &text);
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::Choice { speaker: raw, text, options, var, .. } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                let options: Vec<String> = options.iter().map(|o| self.world.expand_text(o)).collect();
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_choice(&speaker, &text, &options, var);
                // (A party member answers: the box says so before the answers.)
                self.ui.set_answerer(&self.answerer(ctx));
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::InputNumber { text, var, digits, min, max } => {
                self.open_input(input_box::Ask::Number { min: *min, max: *max, digits: *digits }, text, var);
                Step::Block
            }
            Action::InputText { text, var, max_len } => {
                self.open_input(input_box::Ask::Text { max_len: (*max_len).max(1) }, text, var);
                Step::Block
            }
            Action::Bark { target, lines, seconds } => {
                // (A character who isn't here, e.g. elsewhere on its daily routine, says nothing.)
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.start_bark(who, lines, *seconds);
                }
                Step::Continue
            }
            Action::Emote { target, emotion, seconds, wait } => {
                match self.emote_target(target, ctx.owner) {
                    Some(who) if self.start_emote(who, emotion, *seconds) && *wait => {
                        let secs = if *seconds > 0.0 { *seconds } else { emotions::DEFAULT_SECONDS };
                        Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                    }
                    Some(_) => Step::Continue,
                    None => {
                        crate::say!(Events, "Show emotion: no character '{target}'");
                        Step::Continue
                    }
                }
            }
            Action::ClearEmote { target } => {
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.clear_emote(who);
                }
                Step::Continue
            }
            Action::Carry { target, prop } => {
                if target.eq_ignore_ascii_case("player") {
                    self.world.person.carrying = prop.clone();
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.loaded.entities[i].person.carrying = prop.clone();
                    // (Kept with the game: a loaded save shows it without the trigger running again.)
                    self.persist(i);
                }
                Step::Continue
            }
            Action::Mood { target, mood } => {
                self.set_mood(target, mood, ctx.owner);
                Step::Continue
            }
            _ => not_here(action),
        }
    }
}
