//! Whose eyes the screen shows: the darkness (seen with darkvision or without), the room's light, a blinded one's small circle and the
//! foes nobody sees are those of one of the party. Outside fights that is the one the keys walk (`walking.rs`), in a fight the one whose
//! turn it is, and while others have theirs (foes, companions the computer plays) the one of the party who acted last, so nothing
//! changes but when one of the party begins its turn. Blindness darkens the screen on the blinded one's own turn alone.

use gfx::prelude::*;

use super::{Game, Who};
use crate::srd::conditions::{self, Condition};

/// Seconds in which the picture goes over from one pair of eyes to the next.
const BLINK: f32 = 0.35;

/// Whose eyes the screen shows, and how far the picture has gone over to them.
#[derive(Default)]
pub(in crate::runtime) struct Eyes {
    /// The last of the party whose eyes they were.
    who: Option<Who>,
    /// The blinded one the dark lies around.
    blinded: Option<Who>,
    /// How much of a blinded one's darkness is drawn, and how much of darkvision's light (0..1; none before the first frame).
    blind: Option<f32>,
    dark: Option<f32>,
}

impl Game {
    /// The one of the party who looks about on its own turn: the hero, or the member the player plays; standing.
    fn turn_eyes(&self) -> Option<Who> {
        let f = self.fight.as_ref()?.current();
        if f.who.is_hero() {
            return (!f.out && !f.down).then_some(Who::HERO);
        }
        self.played_member().map(Who::of)
    }

    /// Whose eyes the screen shows now.
    pub(in crate::runtime) fn eyes(&self) -> Who {
        let Some(c) = &self.fight else { return self.walked_who() };
        let stands = |w: &Who| c.fighter(*w).is_some_and(|f| !f.out && !f.down);
        self.turn_eyes().or(self.turns.eyes.who.filter(stands)).unwrap_or(Who::HERO)
    }

    /// Whether the screen is dark because the one whose eyes it shows is blinded: in a fight on its own turn alone.
    fn eyes_blind(&self) -> bool {
        let who = self.eyes();
        (self.fight.is_none() || self.turn_eyes() == Some(who)) && conditions::has(self.who_conditions(who), Condition::Blinded)
    }

    /// Where they stand (the feet).
    pub(in crate::runtime) fn eyes_pos(&self) -> Vec2 {
        self.body(self.eyes()).map_or(self.player().pos, |b| b.pos)
    }

    /// Once a frame: the picture goes over to whose eyes they are now (at once outside fights).
    pub(in crate::runtime) fn update_eyes(&mut self, dt: f32) {
        let who = self.eyes();
        let (blind, dark) = (self.eyes_blind(), self.darkvision_of(who) > 0);
        let step = if self.fight.as_ref().is_some_and(|c| !c.fast) { dt / BLINK } else { 1.0 };
        let over = |from: Option<f32>, on: bool| {
            let to = f32::from(on);
            Some(from.map_or(to, |f| f + (to - f).clamp(-step, step)))
        };
        let e = &mut self.turns.eyes;
        if blind {
            e.blinded = Some(who);
        }
        (e.who, e.blind, e.dark) = (Some(who), over(e.blind, blind), over(e.dark, dark));
    }

    /// The scene's darkness `ambient` as those eyes see it: lifted by darkvision.
    pub(in crate::runtime) fn as_seen(&self, ambient: Color) -> Color {
        let k = self.turns.eyes.dark.unwrap_or_else(|| f32::from(self.darkvision_of(self.eyes()) > 0));
        let Some(lit) = crate::render::lighting::darkvision(Some(ambient)).filter(|_| k > 0.0) else { return ambient };
        if k >= 1.0 {
            return lit;
        }
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Color::new(mix(ambient.r, lit.r), mix(ambient.g, lit.g), mix(ambient.b, lit.b), 1.0)
    }

    /// The darkness round a blinded one: whom it lies around, and how much of it (0..1).
    pub(in crate::runtime) fn blind_dark(&self) -> Option<(Who, f32)> {
        let k = self.turns.eyes.blind.unwrap_or_else(|| f32::from(self.eyes_blind()));
        (k > 0.0).then(|| (self.turns.eyes.blinded.unwrap_or_else(|| self.eyes()), k))
    }

    /// `eyes=` for status: whose eyes the screen shows (`player`, a member's name), `:darkvision` when they see the dark as dim, `:blind`
    /// when the screen is dark around them.
    pub(in crate::runtime) fn eyes_status(&self) -> String {
        let who = self.eyes();
        let dark = if self.darkvision_of(who) > 0 { ":darkvision" } else { "" };
        format!("{}{dark}{}", self.who_key(who), if self.eyes_blind() { ":blind" } else { "" })
    }
}
