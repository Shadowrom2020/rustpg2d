//! The plugins' keys in play (`crate::plugins::KeyDef`): each frame, where the player is (walking
//! around, in a fight, with a window open, or somewhere keys don't count) and the bindings whose
//! key was pressed (or is held) there call their script function. The keys themselves, the
//! player's choices and the clashes are `input.rs`'s; the Controls page lists them (`menu.rs`).

use super::input::{self, place};
use super::screens::Keys;
use super::Game;

/// The enabled plugins as the game runs them (not saved).
#[derive(Default)]
pub(super) struct Plugins {
    /// The enabled plugins (`status` `plugins=`) and the HUD elements they bring (not saved).
    pub(super) ids: Vec<String>,
    pub(super) hud: std::collections::BTreeMap<String, crate::script_ui::HudElement>,
    /// The plugins' keys called while held last frame (by id: `plugins.rs`), each called once
    /// more when let go.
    pub(super) held: std::collections::BTreeSet<String>,
    /// Calls of plugins' keys by id (`status` `plugin_keys=`).
    pub(super) key_calls: std::collections::BTreeMap<String, u64>,
}

impl Game {
    /// Where the player is for plugins' keys ([`input::place`]).
    fn plugin_key_place(&self) -> u8 {
        if self.on_title() || self.events.runner.busy() || !matches!(self.map_change.fade, super::Fade::None) || self.game_over.is_some() || self.screen_keys(Keys::None) {
            place::NONE
        } else if self.screen_keys(Keys::Window) {
            place::WINDOW
        } else if self.fight.is_some() {
            place::FIGHT
        } else {
            place::EXPLORING
        }
    }

    /// Calls the functions of the plugins' keys pressed (or held) this frame where they count;
    /// a held binding is called once more when its key is let go (or stops counting).
    pub(super) fn update_plugin_keys(&mut self) {
        let at = self.plugin_key_place();
        input::set_plugin_place(at);
        for k in input::plugin_keys() {
            let id = k.id();
            let chord = input::plugin_chord(&id).filter(|_| input::counts(k.def.when, at));
            let call = if k.def.held {
                let down = chord.is_some_and(|c| c.down());
                // Held: every frame, and once when let go.
                let was = if down { !self.plugins.held.insert(id.clone()) } else { self.plugins.held.remove(&id) };
                down || was
            } else {
                chord.is_some_and(|c| c.pressed())
            };
            if !call {
                continue;
            }
            *self.plugins.key_calls.entry(id).or_default() += 1;
            if !k.def.function.is_empty() {
                self.run_now(&k.def.function);
            }
        }
    }

    /// Runs a script function at once: what it changes is changed now, the actions it queues
    /// (dialogs, waits) go to the event runner.
    fn run_now(&mut self, function: &str) {
        let ctx = crate::events::runner::ActionCtx::default();
        self.sync_script_player();
        self.script_event(&ctx);
        let actions = self.scripts.call(&mut self.world, function, None);
        if !actions.is_empty() {
            self.events.runner.push(&actions, &ctx);
        }
        self.take_window_request();
    }

    /// For `status`: `[id:Key:calls …]` per plugin key (`-` without a key), a clash added as
    /// `!what` (an action's id or the other key's id), `*` while held; then where the keys count
    /// now (`plugin_keys_at=`).
    pub(super) fn plugin_keys_status(&self) -> (Vec<String>, &'static str) {
        let keys = input::plugin_keys()
            .into_iter()
            .map(|k| {
                let id = k.id();
                let chord = input::plugin_chord(&id);
                let clashes: String = input::plugin_conflicts(&id)
                    .into_iter()
                    .map(|c| match c {
                        input::Clash::Act(a) => format!("!{}", a.id()),
                        input::Clash::Plugin(p) => format!("!{p}"),
                    })
                    .collect();
                let held = if self.plugins.held.contains(&id) { "*" } else { "" };
                format!("{id}:{}:{}{clashes}{held}", chord.map_or("-".to_string(), |c| c.label()), self.plugins.key_calls.get(&id).copied().unwrap_or(0))
            })
            .collect();
        let at = match input::plugin_place() {
            place::EXPLORING => "exploring",
            place::FIGHT => "fight",
            place::WINDOW => "window",
            _ => "none",
        };
        (keys, at)
    }
}
