//! Timers (`crate::timers`): counted down while no screen is open (`Game::time_stands`), drawn at the top of
//! the screen when shown, and what they run when they run out.

use gfx::prelude::*;

use super::skin;
use super::text::{draw_plain, measure_plain, role, Role};
use super::Game;
use crate::events::runner::ActionCtx;
use crate::events::Action;

impl Game {
    /// *Start timer*.
    pub(super) fn start_timer(&mut self, name: &str, seconds: f32, shown: bool, function: &str, event: &str) {
        self.world.story.timers.insert(name.to_string(), crate::timers::Timer::new(seconds, shown, function, event));
    }

    /// Counts the timers down (not asked while the world's time stands: `Game::time_stands`) and queues what the ones
    /// that ran out run.
    pub(super) fn update_timers(&mut self, dt: f32) {
        if self.world.story.timers.is_empty() {
            return;
        }
        for (name, t) in crate::timers::tick(&mut self.world.story.timers, dt) {
            let mut run = Vec::new();
            if !t.function.is_empty() {
                run.push(Action::RunScript { function: t.function.clone() });
            }
            if !t.event.is_empty() {
                run.push(Action::Emit { name: t.event.clone() });
            }
            if run.is_empty() {
                crate::say!(Timers, "timer '{name}' ran out (it runs nothing)");
            }
            let event = self.recorded(None, |_| super::record::Cause::Timer(name));
            self.events.runner.push(&run, &ActionCtx { event, ..Default::default() });
        }
    }

    /// The shown timers, at the top middle of the screen (with the HUD).
    pub(super) fn draw_timers(&self) {
        let shown: Vec<&crate::timers::Timer> = self.world.story.timers.values().filter(|t| t.shown).collect();
        if shown.is_empty() {
            return;
        }
        let _font = role(Role::Hud);
        let size = 26.0;
        let mut y = 12.0;
        for t in shown {
            let text = crate::timers::clock(t.left);
            let w = measure_plain(&text, size).width + 28.0;
            let r = Rect::new(((screen_width() - w) / 2.0).round(), y, w.round(), 38.0);
            self.hud_part(r);
            skin::toast_box(r, 1.0);
            // The last ten seconds in the skin's "bad news" colour.
            let col = if t.left <= 10.0 { skin::text(skin::Text::Negative, Color::new(1.0, 0.45, 0.4, 1.0)) } else { skin::toast_text(1.0) };
            draw_plain(&text, r.x + 14.0, r.y + 28.0, size, col);
            y += 44.0;
        }
    }

    /// Where the shown timers end at the top of the screen (0 without any, or with the HUD
    /// hidden): toasts go below them.
    pub(super) fn timers_bottom(&self) -> f32 {
        let n = self.world.story.timers.values().filter(|t| t.shown).count();
        if n == 0 || self.on_title() || self.hud.hidden {
            0.0
        } else {
            12.0 + n as f32 * 44.0
        }
    }

    /// For `status()`: `name:seconds` (`+shown`).
    pub(super) fn timers_status(&self) -> Vec<String> {
        self.world.story.timers.iter().map(|(n, t)| format!("{n}:{:.1}{}", t.left, if t.shown { "+shown" } else { "" })).collect()
    }
}
