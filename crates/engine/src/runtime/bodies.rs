//! Bodies: a figure that falls (defeated, knocked out, a companion downed, lying prone or
//! unconscious) plays its model's `die` clip once, in the way it faced, and then lies in the
//! clip's last frame for as long as it lies ([`Fall`]). This is drawing only: a defeated character
//! is out of everything (the occupancy grid, targets, the turn order, the HUD) from the moment it
//! is defeated, and what is drawn of it afterwards is its body, which goes once the clip is over
//! and it has faded ([`BODY_FADE`]), unless it stays ([`Fall::stays`]). Nothing of it is saved: a
//! save made while a clip plays loads as defeated (gone), a figure lying when a map is entered or
//! a save is loaded lies from the start ([`Game::settle_bodies`]).
//!
//! A model without a `die` clip behaves as before: a defeated figure vanishes in a white burst at
//! once, one lying down is its standing pose turned on its side (`effects.rs` `draw_lying`).

use gfx::prelude::*;

use super::paperdoll::{Anim, Gear};
use super::{Game, RtEntity};
use crate::defs::Appearance;
use crate::entity::{EntityKind, Facing};
use crate::state::WorldState;

/// What only who lies, lay or fell has (`RtEntity::lying`).
#[derive(Default)]
pub(super) struct Lying {
    /// Knocked out in a fight: lies unconscious on 1 HP, saved as defeated (gone when the map is left before it wakes).
    pub(super) knocked_out: bool,
    /// Knocked out: the world's hour it wakes (SRD 5.2.1, *Knocking Out a Creature*: at the end of a Short Rest, an
    /// hour) and whether it was hostile ([`Game::knocked_out_wake`]).
    pub(super) wakes: Option<(f64, bool)>,
    /// At the bottom of a chasm it fell into: the rim tile it fell from (`chasms.rs`; saved).
    pub(super) in_chasm: Option<crate::grid::TilePos>,
    /// Fallen: defeated (its body, while `active` is false), knocked out, downed, prone or
    /// unconscious; drawn in its model's `die` clip (`bodies.rs`; not saved).
    pub(super) fall: Option<Fall>,
    /// Standing up again after lying: seconds since, and how far through its `die` clip the fall had come (`bodies.rs`;
    /// not saved).
    pub(super) rise: Option<(f32, f32)>,
    /// A corpse (`corpses.rs`): the uid of the character it was (its body lies here, inactive,
    /// holding the loot in `WorldState.maps.containers` under this entity's own uid).
    pub(super) corpse: Option<u32>,
}

super::entity::rare!(Lying);

/// The longest a fight waits for a falling figure's clip before the next turn, or its end
/// (seconds): a longer clip plays on while the fight goes on.
pub(super) const FIGHT_WAIT: f32 = 1.5;
/// The longest the hero's own fall (knocked prone, unconscious) takes in a fight, and the fight waits for it before the
/// next turn (seconds): a longer clip (a model's "Dead", which staggers for a second before it falls) is played faster,
/// so the hero is seen on the ground before their turn comes and they stand up.
pub(super) const HERO_FALL_WAIT: f32 = 1.0;
/// How long a figure takes to stand up from lying (seconds): the fall's clip played back, its fall to the ground
/// ([`RISE_BACK`]) and then, quickly, the rest of it to its first frame (the figure upright, as before it fell).
pub(super) const RISE_TIME: f32 = 0.5;
/// The most of the fall's clip standing up plays back at its pace (seconds of the clip: its fall to the ground, not a
/// stagger before); the rest is the rise's last [`RISE_TAIL`].
const RISE_BACK: f32 = 1.0;
/// The share of [`RISE_TIME`] that plays a longer clip's rest back to its first frame (out of the crouch it ends the
/// fall to the ground in, without a jump to standing).
const RISE_TAIL: f32 = 0.3;
/// The longest the hero's own fall plays before the game-over screen comes up (seconds).
pub(super) const GAME_OVER_WAIT: f32 = 2.5;
/// How long a body that goes fades out after its clip (seconds).
pub(super) const BODY_FADE: f32 = 0.8;
/// The time of a fall that happened before the map was entered: it lies already.
const LONG_AGO: f32 = 1.0e6;

/// A figure that fell: seconds since, and whether its body stays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Fall {
    pub t: f32,
    /// A defeated figure's body stays where it fell, lying in the clip's last frame, instead of
    /// fading away once the clip is over: a corpse's (`corpses.rs`).
    pub stays: bool,
}

impl Fall {
    /// Lying since before now (no clip to play).
    pub(super) fn lying() -> Fall {
        Fall { t: LONG_AGO, stays: false }
    }
}

/// The pose `t` seconds into a fall whose clip lasts `len` seconds (its last frame from then on).
pub(super) fn die_pose(t: f32, len: f32) -> Anim {
    Anim::Die(((t / len.max(1e-3)).clamp(0.0, 1.0) * 1000.0) as u16)
}

/// The seconds into a `die` clip `len` seconds long to draw a figure standing up at, `t` seconds into its rise from
/// `from` (the share of the clip its fall had come to): the fall to the ground played back, quick off the ground and
/// slower as the figure comes up, then what is left before it (a stagger) back to the clip's first frame, so the rise
/// ends upright, as the figure stood before it fell.
pub(super) fn rise_time(t: f32, from: f32, len: f32) -> f32 {
    let at = from.clamp(0.0, 1.0) * len;
    let back = at.min(RISE_BACK);
    let rest = at - back;
    let p = (t / RISE_TIME).clamp(0.0, 1.0);
    // (No stagger before the fall: the whole rise is the fall played back.)
    let tail = if rest > 1e-3 { RISE_TAIL } else { 0.0 };
    if tail == 0.0 || p < 1.0 - tail {
        let k = p / (1.0 - tail);
        at - back * (1.0 - (1.0 - k).powi(2))
    } else {
        // (Eased out too: it settles upright rather than stopping at full speed.)
        let k = (p - (1.0 - tail)) / tail;
        rest * (1.0 - k * k * (3.0 - 2.0 * k))
    }
}

/// How much longer a wait for a fall `t` seconds old lasts: up to the end of its clip (`len`, None
/// without one: no wait), at most `cap` seconds from its start.
pub(super) fn wait_left(t: f32, len: Option<f32>, cap: f32) -> f32 {
    len.map_or(0.0, |l| (l.min(cap) - t).max(0.0))
}

/// How opaque the body of a defeated figure is `t` seconds after it fell (clip `len` seconds): whole
/// while the clip plays, then fading out over [`BODY_FADE`]; 0 = gone. A body that stays stays whole.
pub(super) fn body_alpha(t: f32, len: f32, stays: bool) -> f32 {
    if stays {
        1.0
    } else {
        (1.0 - (t - len) / BODY_FADE).clamp(0.0, 1.0)
    }
}

/// Whether a placed character lies on the ground now (still in the game, not defeated): a downed
/// companion, prone or unconscious ([`laid`]), or down at 0 hit points in a fight (a troll
/// regenerating, a character rolling death saves).
fn down(world: &WorldState, e: &RtEntity, effects: &[crate::srd::ActiveCondition]) -> bool {
    e.active && e.kind == EntityKind::Character && (laid(world, e, effects) || (e.max_hp > 0 && super::hitpoints::hp_in(world, e) <= 0))
}

/// Whether a character lies on the ground whatever its model: a downed companion, prone or
/// unconscious (without a `die` clip: its standing pose on its side; one only down at 0 HP stands).
fn laid(world: &WorldState, e: &RtEntity, effects: &[crate::srd::ActiveCondition]) -> bool {
    super::companions::down_in(world, e) || (!effects.is_empty() && crate::srd::conditions::rules(effects).lying)
}

/// What a fallen figure has on: what it wears, and in its hands what it still holds (`holds`: lying prone, awake),
/// else nothing (dead, unconscious or downed: its weapon fell with it).
fn body_gear(g: Gear, holds: bool) -> Gear {
    if holds {
        g
    } else {
        Gear { worn: g.worn, back: g.back, ..Gear::default() }
    }
}

/// Whether a figure lying with `effects` and `hp` hit points still holds what is in its hands: prone and awake (SRD
/// 5.2.1: an unconscious creature drops what it holds; a prone one doesn't).
pub(super) fn holds_lying(effects: &[crate::srd::ActiveCondition], hp: i32) -> bool {
    hp > 0 && !crate::srd::conditions::has(effects, crate::srd::Condition::Unconscious) && !crate::srd::conditions::rules(effects).dead
}

impl Game {
    /// How long a look's `die` clip lasts (seconds), None when its model has none.
    pub(super) fn die_len(&self, a: &Appearance) -> Option<f32> {
        self.assets.models.cycle_seconds(&self.look(a).model, "die")
    }

    /// Whether the hero lies on the ground now: prone or unconscious, or defeated.
    fn player_down(&self) -> bool {
        self.game_over.is_some() || (!self.world.hero.effects.is_empty() && crate::srd::conditions::rules(&self.world.hero.effects).lying)
    }

    /// A figure defeated just now: its body plays the `die` clip (true), or, without one, it is
    /// gone at once (false: the caller makes the white burst). One lying already (down at 0 HP,
    /// unconscious) goes on lying where its fall left it.
    pub(super) fn body_falls(&mut self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        let Some(len) = self.die_len(&e.person.appearance).filter(|_| e.kind == EntityKind::Character) else { return false };
        // (Lying already: its fade starts now.)
        let e = &mut self.loaded.entities[i];
        e.lying.fall = Some(e.lying.fall.map_or_else(Fall::default, |f| Fall { t: f.t.min(len), ..f }));
        true
    }

    /// The falls go on: a figure that lies down starts falling, one that got up stands again, a
    /// defeated one's body goes once its clip is over and it has faded.
    pub(super) fn update_bodies(&mut self, dt: f32) {
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            // (Held standing until the blow that fells it lands, `shown.rs`: its fall starts then.)
            let dt = if self.held_figure(e) { 0.0 } else { dt };
            let (old, len) = (e.lying.fall, self.die_len(&e.person.appearance));
            let fall = match (e.lying.fall, e.active, down(&self.world, e, self.effects_of(e))) {
                (None, true, true) => Some(Fall::default()),
                (Some(_), true, false) => None,
                (Some(f), true, true) => Some(Fall { t: f.t + dt, ..f }),
                (Some(f), false, _) => {
                    let t = f.t + dt;
                    let len = self.die_len(&e.person.appearance);
                    (f.stays || len.is_some_and(|l| body_alpha(t, l, false) > 0.0)).then_some(Fall { t, ..f })
                }
                (f, ..) => f,
            };
            let e = &mut self.loaded.entities[i];
            // (Most never lay.)
            if fall.is_none() && e.lying.get_mut().is_none() {
                continue;
            }
            // Standing up again: the fall played back (`RISE_TIME`), from as far as it had come; a new fall ends it.
            e.lying.rise = match (old, fall, e.active) {
                (Some(f), None, true) => len.map(|l| (0.0, (f.t / l.max(1e-3)).min(1.0))).filter(|(_, from)| *from > 0.0),
                (_, None, true) => e.lying.rise.map(|(t, from)| (t + dt, from)).filter(|(t, _)| *t < RISE_TIME),
                _ => None,
            };
            e.lying.fall = fall;
        }
        // (Standing up: the fall played back, `RISE_TIME`.)
        self.loaded.entities.hero.lying.rise = self.loaded.entities.hero.lying.rise.map(|(t, from)| (t + dt, from)).filter(|(t, _)| *t < RISE_TIME);
        let dt = if self.held(super::who::Who::HERO) { 0.0 } else { dt * self.hero_fall_speed() };
        self.loaded.entities.hero.lying.fall = match (self.loaded.entities.hero.lying.fall, self.player_down()) {
            (None, true) => Some(Fall::default()),
            (Some(f), true) => Some(Fall { t: f.t + dt, ..f }),
            (Some(f), false) => {
                // (Up again: from as far as the fall had come.)
                let len = self.player_appearance().and_then(|a| self.die_len(&a));
                self.loaded.entities.hero.lying.rise = len.map(|l| (0.0, (f.t / l.max(1e-3)).min(1.0))).filter(|(_, from)| *from > 0.0);
                None
            }
            (None, false) => None,
        };
    }

    /// Who lies on the ground when a map is entered or a save loaded lies already (no fall
    /// played again).
    pub(super) fn settle_bodies(&mut self) {
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            let fall = if e.lying.corpse.is_some() { Some(Fall { stays: true, ..Fall::lying() }) } else { down(&self.world, e, self.effects_of(e)).then(Fall::lying) };
            let e = &mut self.loaded.entities[i];
            if fall.is_none() && e.lying.get_mut().is_none() {
                continue;
            }
            e.lying.fall = fall;
            e.lying.rise = None;
        }
        self.loaded.entities.hero.lying.fall = self.player_down().then(Fall::lying);
        self.loaded.entities.hero.lying.rise = None;
    }

    /// The seconds into the hero's `die` clip to draw them at: falling or lying, or standing up again (the clip played
    /// back from as far as the fall had come); None when they stand.
    pub(super) fn player_fall_t(&self) -> Option<f32> {
        if let Some(f) = self.loaded.entities.hero.lying.fall {
            return Some(f.t);
        }
        let (t, from) = self.loaded.entities.hero.lying.rise?;
        let len = self.player_appearance().and_then(|a| self.die_len(&a))?;
        Some(rise_time(t, from, len))
    }

    /// The seconds into character `e`'s `die` clip to draw it standing up at; None when it isn't standing up (or its
    /// model has no clip).
    pub(super) fn rise_t(&self, e: &RtEntity) -> Option<f32> {
        let (t, from) = e.lying.rise.filter(|_| e.active)?;
        Some(rise_time(t, from, self.die_len(&e.person.appearance)?))
    }

    /// How fast the hero's fall plays: in a fight (not defeated) a clip longer than [`HERO_FALL_WAIT`] is played in that
    /// time; else at its own pace.
    fn hero_fall_speed(&self) -> f32 {
        if self.fight.is_none() || self.game_over.is_some() {
            return 1.0;
        }
        self.player_appearance().and_then(|a| self.die_len(&a)).map_or(1.0, |len| (len / HERO_FALL_WAIT).max(1.0))
    }

    /// How long the fight still waits for the clips of figures that fell (at most
    /// [`FIGHT_WAIT`] from each one's start, the hero's [`HERO_FALL_WAIT`]; 0: none).
    pub(super) fn fight_wait(&self) -> f32 {
        let entities = self.loaded.entities.iter().filter_map(|e| e.lying.fall.map(|f| (f.t, self.die_len(&e.person.appearance))));
        // (The hero knocked prone or unconscious: their fall is seen to its end before the next turn.)
        let hero = match self.loaded.entities.hero.lying.fall.filter(|_| self.game_over.is_none()) {
            Some(f) => wait_left(f.t, self.player_appearance().and_then(|a| self.die_len(&a)), f32::MAX) / self.hero_fall_speed(),
            None => 0.0,
        };
        // (A figure standing up: its rise is seen to its end before it acts, `RISE_TIME`.)
        let rising = self.loaded.entities.iter().filter_map(|e| e.lying.rise.filter(|_| e.active)).map(|(t, _)| (RISE_TIME - t).max(0.0)).fold(0.0, f32::max);
        // (And for what is seen of an attack still to land: `shown.rs`.)
        entities.map(|(t, len)| wait_left(t, len, FIGHT_WAIT)).fold(self.shown_left().max(hero).max(rising), f32::max)
    }

    /// The hero defeated: the game-over screen waits for the rest of the hero's fall, at most
    /// [`GAME_OVER_WAIT`] from its start (seconds; 0 without a `die` clip or lying already).
    pub(super) fn game_over_wait(&mut self) -> f32 {
        let fall = *self.loaded.entities.hero.lying.fall.get_or_insert_with(Fall::default);
        wait_left(fall.t, self.player_appearance().and_then(|a| self.die_len(&a)), GAME_OVER_WAIT)
    }

    /// Draws a figure that fell `t` seconds ago facing `facing` (in `gear`, of which it still `holds` what is in its
    /// hands: [`holds_lying`]): in its `die` clip, or without one (`laid`) its standing pose on its side. False when
    /// nothing was drawn (no clip and not `laid`: it is drawn as it stands; or not rendered yet).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_fallen(&self, a: &Appearance, gear: Gear, holds: bool, facing: Facing, t: f32, feet: Vec2, tint: Color, laid: bool) -> bool {
        match self.die_len(a) {
            Some(len) => self.draw_character(a, &body_gear(gear, holds), (facing, die_pose(t, len)), feet, tint),
            None if laid => self.draw_lying(a, &body_gear(gear, holds), feet, tint),
            None => false,
        }
    }

    /// Draws the body of defeated character `e` (its fall, then fading out). Always true: a body
    /// whose pose isn't rendered yet is left out for a frame, never drawn as the missing box.
    pub(super) fn draw_body(&self, e: &RtEntity, tint: Color) -> bool {
        let Some(f) = e.lying.fall else { return true };
        // (A corpse wears what it still holds.)
        let worn = if e.lying.corpse.is_some() { self.corpse_worn(e) } else { self.gear_of(e).clone() };
        let Some(len) = self.die_len(&e.person.appearance) else {
            // A corpse of a figure without a `die` clip: its standing pose on its side.
            if e.lying.corpse.is_some() {
                let gear = body_gear(self.character_gear(&worn, &e.person.carrying, None), false);
                self.draw_lying(&e.person.appearance, &gear, e.body.pos, tint);
            }
            return true;
        };
        let alpha = body_alpha(f.t, len, f.stays);
        if alpha > 0.0 {
            let gear = self.character_gear(&worn, &e.person.carrying, None);
            self.draw_fallen(&e.person.appearance, gear, false, e.body.facing, f.t, e.body.pos, Color { a: tint.a * alpha, ..tint }, false);
        }
        true
    }

    /// How opaque the shadow under character `e` is drawn (1 = as anyone's): a body fades with it.
    pub(super) fn body_shadow(&self, e: &RtEntity) -> f32 {
        match e.lying.fall.filter(|_| !e.active) {
            Some(f) => self.die_len(&e.person.appearance).map_or(if e.lying.corpse.is_some() { 1.0 } else { 0.0 }, |len| body_alpha(f.t, len, f.stays)),
            None => 1.0,
        }
    }

    /// `bodies=`: who lies or falls on this map, as `who:state` (`dying@P`: defeated, P per cent
    /// through its `die` clip; `body`: defeated, the clip over, lying until it has faded or for good;
    /// `falling@P`: knocked out, downed, prone, unconscious or down at 0 HP, the clip playing;
    /// `lying`: its last frame held; `laid`: lying without a `die` clip, its standing pose on its
    /// side; `down`: down at 0 HP without a `die` clip, standing; `rising@P`: standing up again, P per
    /// cent through it); the hero as `player`; `-` for none.
    pub(super) fn bodies_status(&self) -> String {
        let state = |f: Fall, len: Option<f32>, defeated: bool, laid: bool| -> String {
            let p = len.map(|l| (f.t / l.max(1e-3) * 100.0).min(100.0) as u32);
            match (p, defeated) {
                (Some(p), true) if p < 100 => format!("dying@{p}"),
                (Some(_), true) => "body".into(),
                (Some(p), false) if p < 100 => format!("falling@{p}"),
                (Some(_), false) => "lying".into(),
                (None, _) if laid => "laid".into(),
                (None, _) => "down".into(),
            }
        };
        let mut out: Vec<String> = Vec::new();
        if let (Some(f), Some(a)) = (self.loaded.entities.hero.lying.fall, self.player_appearance()) {
            let lying = !self.world.hero.effects.is_empty() && crate::srd::conditions::rules(&self.world.hero.effects).lying;
            out.push(format!("player:{}", state(f, self.die_len(&a), self.game_over.is_some(), lying)));
        } else if let Some((t, _)) = self.loaded.entities.hero.lying.rise {
            out.push(format!("player:rising@{}", (t / RISE_TIME * 100.0).min(100.0) as u32));
        }
        for e in self.loaded.entities.iter() {
            let who = if e.name.is_empty() { &e.def } else { &e.name };
            if let Some(f) = e.lying.fall {
                out.push(format!("{who}:{}", state(f, self.die_len(&e.person.appearance), !e.active, laid(&self.world, e, self.effects_of(e)) || e.lying.corpse.is_some())));
            } else if let Some((t, _)) = e.lying.rise.filter(|_| e.active) {
                out.push(format!("{who}:rising@{}", (t / RISE_TIME * 100.0).min(100.0) as u32));
            }
        }
        if out.is_empty() {
            "-".into()
        } else {
            out.join(",")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fall_plays_the_clip_once_and_lies_in_its_last_frame() {
        let len = 2.4;
        assert_eq!(die_pose(0.0, len), Anim::Die(0));
        assert_eq!(die_pose(1.2, len), Anim::Die(500));
        // Its end and long after: the last frame (where the body lies).
        assert_eq!(die_pose(len, len), Anim::Die(1000));
        assert_eq!(die_pose(LONG_AGO, len), Anim::Die(1000));
        assert_eq!(die_pose(Fall::lying().t, len), Anim::Die(1000));
        // The model's clip: Die(1000) is its last frame, Die(0) its first.
        let (anim, time, once) = crate::render::model::anim_req(Anim::Die(1000), 7.0);
        assert_eq!((anim, time, once), ("die", 1.0, true));
        assert_eq!(Anim::Die(300).name(), "die");
    }

    #[test]
    fn the_fight_waits_for_a_short_clip_and_not_for_a_long_one_beyond_its_cap() {
        // No clip: no wait (the burst, as before).
        assert_eq!(wait_left(0.0, None, FIGHT_WAIT), 0.0);
        // A short clip: its whole length.
        assert_eq!(wait_left(0.0, Some(0.9), FIGHT_WAIT), 0.9);
        assert!((wait_left(0.5, Some(0.9), FIGHT_WAIT) - 0.4).abs() < 1e-6);
        // A long one (Meshy's 2.2 to 3.0 s): at most the cap from the fall's start, then it plays on.
        assert_eq!(wait_left(0.0, Some(3.0), FIGHT_WAIT), FIGHT_WAIT);
        assert_eq!(wait_left(1.6, Some(3.0), FIGHT_WAIT), 0.0);
        // Lying already (a map entered, a save loaded): nothing to wait for.
        assert_eq!(wait_left(Fall::lying().t, Some(2.2), FIGHT_WAIT), 0.0);
    }

    #[test]
    fn standing_up_plays_the_fall_back_and_ends_upright() {
        // A short clip (0.8 s): the whole of it played back, quick off the ground at first.
        assert!((rise_time(0.0, 1.0, 0.8) - 0.8).abs() < 1e-5);
        assert!(rise_time(RISE_TIME * 0.25, 1.0, 0.8) < 0.8 * 0.6);
        assert!(rise_time(RISE_TIME, 1.0, 0.8).abs() < 1e-5);
        // A long one (a stagger before the fall, 2.4 s): its fall to the ground at its pace, then the rest quickly, to
        // its first frame (no jump out of a crouch); never back past the start, always going back.
        let len = 2.4;
        let at_tail = rise_time(RISE_TIME * (1.0 - RISE_TAIL), 1.0, len);
        assert!((at_tail - (len - RISE_BACK)).abs() < 1e-4, "{at_tail}");
        assert!(rise_time(RISE_TIME, 1.0, len).abs() < 1e-5);
        let mut last = len + 1.0;
        for k in 0..=50 {
            let t = rise_time(RISE_TIME * k as f32 / 50.0, 1.0, len);
            assert!(t <= last + 1e-5 && t >= 0.0, "{k}: {t} after {last}");
            last = t;
        }
        // A fall cut short (half way through a short clip): from there.
        assert!((rise_time(0.0, 0.5, 0.8) - 0.4).abs() < 1e-5);
    }

    #[test]
    fn a_body_that_goes_fades_after_its_clip_and_one_that_stays_stays() {
        let len = 2.2;
        assert_eq!(body_alpha(0.0, len, false), 1.0);
        assert_eq!(body_alpha(len, len, false), 1.0);
        assert!((body_alpha(len + BODY_FADE / 2.0, len, false) - 0.5).abs() < 1e-5);
        assert!(body_alpha(len + BODY_FADE, len, false) < 1e-4);
        assert_eq!(body_alpha(len + BODY_FADE + 0.01, len, false), 0.0);
        assert_eq!(body_alpha(len + 100.0, len, true), 1.0);
    }
}
