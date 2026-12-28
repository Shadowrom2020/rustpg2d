//! The actions of the group *Cut-scenes and effects*: routes, the camera, pictures, sound and light over the scene.

use super::super::*;
use super::not_here;

impl Game {
    /// Carries out one of these actions ([`Game::execute`] has done what comes before every one).
    pub(super) fn execute_scenes(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        match action {
            Action::PlaySound { sound, volume, pitch, pan } => {
                let plain = (*volume - 1.0).abs() < 0.001 && (*pitch - 1.0).abs() < 0.001 && pan.abs() < 0.001;
                // From the character or prop whose trigger plays it: its caption names the side.
                match ctx.owner.and_then(|u| self.loaded.entities.iter().find(|e| e.uid == u)).map(|e| e.body.pos) {
                    Some(at) if plain => self.sound_from(sound, at),
                    _ if plain => self.audio.play(sound),
                    _ => self.audio.play_with(sound, *volume, *pitch, *pan),
                }
                Step::Continue
            }
            Action::PlayMusic { sound, fade } => {
                self.set_peace_music_fade(sound, *fade);
                Step::Continue
            }
            Action::PlayMusicEffect { sound, wait } => {
                let secs = self.audio.play_music_effect(sound);
                if *wait && secs > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ShowPicture { layer, texture: sheet, frame, anchor, on_map, x, y, scale, opacity, rotation, tint, blend } => {
                let look = crate::pictures::PictureLook { x: *x, y: *y, scale: *scale, opacity: *opacity, rotation: *rotation, tint: *tint };
                self.show_picture(*layer, sheet, *frame, *anchor, *on_map, *blend, look);
                Step::Continue
            }
            Action::MovePicture { layer, to, seconds, easing, wait } => {
                if self.move_picture(*layer, to, *seconds, *easing) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ErasePicture { layer } => {
                self.erase_picture(*layer);
                Step::Continue
            }
            Action::Camera { aim, seconds, easing, zoom, wait } => {
                if self.start_camera(aim, ctx.owner, *seconds, *easing, *zoom) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ScrollText { text, speed, background } => {
                self.open_scroll_text(text, *speed, *background);
                Step::Block
            }
            Action::MoveRoute { target, steps, repeat, skip_blocked, wait } => {
                if self.start_route(target, ctx.owner, steps, *repeat, *skip_blocked, *wait) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::TintScreen { color, seconds, wait } => {
                self.world.on_screen.screen.tint_to(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FlashScreen { color, seconds } => {
                self.flash_screen(*color, *seconds);
                Step::Continue
            }
            Action::FadeOut { seconds, color, wait } => {
                self.world.on_screen.screen.fade_out(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FadeIn { seconds, wait } => {
                let covered = self.world.on_screen.screen.cover.is_some();
                self.world.on_screen.screen.fade_in(*seconds);
                if covered && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ShowImage { texture: sheet, wait, scroll, speed, scale } => {
                if self.show_image(sheet, *wait, *scroll, *speed, *scale) && *wait {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::HideImage => {
                self.windows.image = None;
                Step::Continue
            }
            Action::Aim { function } => {
                self.start_aim(function, ctx);
                Step::Continue
            }
            Action::Fly { sprite, x, y, speed, function } => {
                self.spawn_fly(sprite.clone(), vec2(*x, *y), *speed, function.clone());
                Step::Continue
            }
            Action::Effect { sprite, x, y } => {
                self.spawn_effect(sprite.clone(), vec2(*x, *y));
                Step::Continue
            }
            Action::SetUiVisible { visible } => {
                self.hud.hidden = !*visible;
                self.hud.hidden_by_key = false;
                Step::Continue
            }
            Action::Cutscene { function } => {
                self.begin_cutscene(function);
                // A cut-scene asset of that id (from a moment, for a preview), else the script function.
                let from = match &self.events.cutscene_from {
                    Some((id, at)) if id == function => *at,
                    _ => 0.0,
                };
                let body = match self.project.db.cutscene(function) {
                    Some(d) => {
                        self.events.cutscene_from = None;
                        d.actions(from)
                    }
                    None => vec![Action::RunScript { function: function.clone() }],
                };
                let mut steps: Vec<(Action, ActionCtx)> = body.into_iter().map(|a| (a, ctx.clone())).collect();
                steps.push((Action::EndCutscene, ctx.clone()));
                Step::Insert(steps)
            }
            Action::EndCutscene => {
                self.end_cutscene();
                Step::Continue
            }
            Action::WalkTo { target, x, y } => {
                if self.walk_to(target, ctx, *x, *y) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Approach { target, to } => {
                if self.approach(target, to, ctx) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Dim { amount, seconds } => {
                self.dim_to(*amount, *seconds);
                Step::Continue
            }
            Action::Shake { seconds, strength } => {
                self.shake_screen(*seconds, *strength);
                Step::Continue
            }
            _ => not_here(action),
        }
    }
}
