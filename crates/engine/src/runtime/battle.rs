//! Combat states: who is battle-ready, and the battle music.
//!
//! A character is **in combat** while it takes part in a fight (`turns/`) or hunts someone
//! (`ai.rs`: aggro); the player during a fight and while they swing. The state lasts [`HOLD`]
//! seconds after the last of these, so it doesn't flicker. In combat characters stand in their
//! weapon's stance and hold a one-handed weapon (out of combat it hangs at the hip:
//! `render/model.rs`, `Gear::ready`). A fight switches the music to the battle track
//! (`ProjectConfig::battle_music`, a map may name another or none) and back to the map's own
//! when it is over.

use super::Game;

/// Seconds a combat state lasts after its last reason.
pub(super) const HOLD: f32 = 4.0;

#[derive(Default)]
pub(super) struct Battle {
    /// Seconds the battle music stays on: like the hero's `combat_t`, but only for enemies (a swing at
    /// nothing in town draws the sword, it doesn't start the battle music).
    pub threat_t: f32,
    /// The music outside combat: the map's track, or one a *Play music* action chose.
    pub peace: String,
    /// A fight was on last frame.
    pub threatened: bool,
    /// Enemies the player defeated in this fight (the victory fanfare when it ends).
    pub won: u32,
}

impl Game {
    /// Counts the combat states down and up again (once a frame, with the world's update).
    pub(super) fn update_battle(&mut self, dt: f32) {
        let fighters: Vec<u32> = self.loaded.entities.iter().filter(|e| self.fighting(e.uid)).map(|e| e.uid).collect();
        for e in &mut self.loaded.entities {
            let fighting = e.active && (fighters.contains(&e.uid) || (e.ai.aggro > 0.0 && !e.ai.returning));
            if !fighting && e.fighter.get_mut().is_none() {
                continue;
            }
            e.fighter.combat_t = if fighting { HOLD } else { (e.fighter.combat_t - dt).max(0.0) };
        }
        let threat = self.fight.is_some();
        // (Defeated: the fight is over, whatever the enemies still think.)
        let threat = threat && self.game_over.is_none();
        // The fight is over with enemies defeated: the project's victory fanfare.
        if self.battle.threatened && !threat && self.battle.won > 0 && self.game_over.is_none() {
            let fanfare = self.project.config.sfx.victory.clone();
            if !fanfare.is_empty() && self.project.db.sound(&fanfare).is_some() {
                self.audio.play_music_effect(&fanfare);
            }
        }
        if !threat {
            self.battle.won = 0;
        }
        self.battle.threatened = threat;
        let me = self.game_over.is_none() && (threat || self.loaded.entities.hero.fighter.strike > 0.0);
        self.loaded.entities.hero.fighter.combat_t = if threat || me { HOLD } else { (self.loaded.entities.hero.fighter.combat_t - dt).max(0.0) };
        self.battle.threat_t = if threat { HOLD } else { (self.battle.threat_t - dt).max(0.0) };
        self.update_battle_music(dt);
    }

    pub(super) fn player_in_combat(&self) -> bool {
        self.loaded.entities.hero.fighter.combat_t > 0.0
    }

    pub(super) fn npc_in_combat(&self, i: usize) -> bool {
        self.loaded.entities.get(i).is_some_and(|e| e.fighter.combat_t > 0.0)
    }

    /// The battle track of this map: its own (`""` = none), else the project's.
    pub(super) fn battle_music(&self) -> &str {
        self.loaded.map.battle_music.as_deref().unwrap_or(&self.project.config.battle_music)
    }

    /// Fades to the battle track while the player is in combat, else to the peace track.
    fn update_battle_music(&mut self, dt: f32) {
        let battle = self.battle_music();
        let fight = self.battle.threat_t > 0.0;
        let wanted = if fight && !battle.is_empty() && self.project.db.sound(battle).is_some() { battle.to_string() } else { self.battle.peace.clone() };
        // (A map without music of its own keeps what plays: nothing to come back to.)
        if !wanted.is_empty() || fight || self.audio.current_music() == Some(battle) {
            self.audio.fade_music_to(&wanted);
        }
        self.audio.tick_music(dt);
    }

    /// The music outside combat (map enter, *Play music*): played now unless a fight is on.
    pub(super) fn set_peace_music(&mut self, id: &str) {
        self.set_peace_music_fade(id, 0.0);
    }

    /// Like [`set_peace_music`](Self::set_peace_music), crossfading over `fade` seconds.
    pub(super) fn set_peace_music_fade(&mut self, id: &str, fade: f32) {
        self.battle.peace = id.to_string();
        if self.battle.threat_t <= 0.0 || self.battle_music().is_empty() {
            self.audio.crossfade_music(id, fade);
        }
    }

    /// `battle=` for `status`: the player's combat (`on:SECS` / `off`) and the characters in it.
    pub(super) fn battle_status(&self) -> String {
        let who: Vec<String> = self.loaded.entities.iter().filter(|e| e.active && e.fighter.combat_t > 0.0).map(|e| if e.name.is_empty() { e.def.clone() } else { e.name.clone() }).collect();
        let me = if self.player_in_combat() { format!("on:{:.1}", self.loaded.entities.hero.fighter.combat_t) } else { "off".into() };
        format!("{me}[{}]", who.join(","))
    }
}
