//! What is seen and heard of a fight's attack waits for the attacker's blow. The rules decide everything on the
//! attack roll (`turns::make_attack`: hit points, conditions, death, the log, experience, triggers, whose turn it is);
//! while the attack is made a [`Hold`] stands, and what the player would see or hear of its result is put in a short
//! queue instead ([`Show`]): the damage number or "miss", the hit sound, the target's white flash, hurt clip and health
//! bar, a defeated figure's fall or burst. Each comes when the attacker's clip reaches its blow (the clip's hit share
//! of its length after the roll); a shot or a thrown weapon leaves the hand then (the release) and what it does shows
//! when it arrives. Until then the target is drawn as it was: standing, its hit points as they were in the HUD, the
//! turn order and its bar ([`Game::shown_hp`]). Nothing here is saved; `turn fast` shows everything at once, a map
//! change or a loaded game forgets what waits, and a fight waits for it before the next step or its end
//! (`bodies::fight_wait`).

use gfx::prelude::*;

use super::combat::{Aloft, ShotLook};
use super::juice::NumberKind;
use super::turns::Who;
use super::Game;

/// While an attack is made: seconds from now to its release (a shot leaves the hand, the blow comes down) and to
/// when it lands (a shot arrives; the same for a blow).
#[derive(Clone, Copy, Debug)]
pub(super) struct Hold {
    pub release: f32,
    pub land: f32,
}

/// Something seen or heard of an attack's result.
pub(super) enum Show {
    /// The target's hit points as the attack found them: shown until it lands, the figure drawn standing.
    Target(Who, i32),
    Number((Vec2, f32), i32, NumberKind),
    Miss((Vec2, f32)),
    Sound(String),
    SoundAt(String, Vec2),
    /// A character hit: its white flash, hurt clip and health bar (from its hit points before the hit).
    Hurt(Who, i32),
    /// The hero hit: their hurt clip and white flash, the red flash over the screen and the shake.
    HeroHurt,
    /// A defeated figure without a `die` clip: its white burst.
    Burst(Vec2),
    /// A shot or a thrown weapon in flight (from, to, hit, the target's size, its look): at the release.
    Shot(Aloft, Aloft, bool, f32, ShotLook),
    /// The hit's animation on the target.
    Anim(String, Who),
}

struct Pending {
    left: f32,
    show: Show,
}

#[derive(Default)]
pub(super) struct Shown {
    pub hold: Option<Hold>,
    list: Vec<Pending>,
}

impl Game {
    /// Shows `show` now, or, while an attack is made, at its moment.
    pub(super) fn show(&mut self, show: Show) {
        match self.shown.hold {
            Some(h) => {
                let left = if matches!(show, Show::Shot(..)) { h.release } else { h.land };
                self.shown.list.push(Pending { left, show });
            }
            None => self.show_now(show),
        }
    }

    /// Runs `f` (an attack on `target` going on after a question to the player: Kill or Knock out, a reaction) with
    /// what it shows waiting for `who`'s blow when that is still to come (an answer given at once).
    pub(super) fn after_blow<R>(&mut self, who: Who, target: Who, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.shown.hold.take();
        self.shown.hold = self.blow_left(who).map(|t| Hold { release: t, land: t });
        if self.holding() {
            let hp = self.who_hp(target).0;
            self.show(Show::Target(target, hp));
        }
        let r = f(self);
        self.shown.hold = outer;
        r
    }

    /// Whether what is shown now waits for an attack's moment.
    pub(super) fn holding(&self) -> bool {
        self.shown.hold.is_some()
    }

    fn show_now(&mut self, show: Show) {
        let hold = self.shown.hold.take();
        match show {
            Show::Target(..) => {}
            Show::Number(at, n, kind) => self.damage_number(at, n, kind),
            Show::Miss(at) => self.miss_number(at),
            Show::Sound(id) => self.audio.play(&id),
            Show::SoundAt(id, at) => self.sound_from(&id, at),
            Show::Hurt(who, before) => {
                if let Some(e) = self.who_index(who).map(|i| &mut self.loaded.entities[i]).filter(|e| e.active) {
                    e.flash = super::juice::HIT_FLASH;
                    e.hurt = 0.25;
                    // (The health bar shows again; what the hit took drains away from where the bar stood.)
                    if e.bar <= 0.0 && e.max_hp > 0 {
                        e.bar_lag = before.max(0) as f32 / e.max_hp as f32;
                    }
                    e.bar = super::juice::BAR_TIME;
                }
            }
            Show::HeroHurt => {
                self.hurt_feedback();
                (self.combat.hurt, self.combat.flash) = (0.25, super::juice::HIT_FLASH);
            }
            Show::Burst(at) => self.effects.push((at, 0.0)),
            Show::Shot(from, to, hit, size, look) => self.fly_visual(from, to, hit, size, look),
            Show::Anim(id, who) => self.animate_on(&id, self.anim_target(who)),
        }
        self.shown.hold = hold;
    }

    /// What waits comes when its moment has come (in the order it was made).
    pub(super) fn update_shown(&mut self, dt: f32) {
        if self.shown.list.is_empty() {
            return;
        }
        for p in &mut self.shown.list {
            p.left -= dt;
        }
        let (due, wait): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.shown.list).into_iter().partition(|p| p.left <= 0.0);
        self.shown.list = wait;
        for p in due {
            self.show_now(p.show);
        }
    }

    /// A reaction (Shield, Parry) turned the hit of a shot that hasn't left the hand yet into a miss: it will fly
    /// past. False when no shot waits.
    pub(super) fn waiting_shot_misses(&mut self) -> bool {
        match self.shown.list.iter_mut().rev().find_map(|p| match &mut p.show {
            Show::Shot(_, _, hit, ..) if *hit => Some(hit),
            _ => None,
        }) {
            Some(hit) => {
                *hit = false;
                true
            }
            None => false,
        }
    }

    /// Everything that waits, shown now (`turn fast` switched on).
    pub(super) fn show_all_now(&mut self) {
        for p in std::mem::take(&mut self.shown.list) {
            self.show_now(p.show);
        }
    }

    /// Forgets what waits (another map, a loaded game: nothing of it is there to see).
    pub(super) fn forget_shown(&mut self) {
        self.shown.list.clear();
        self.shown.hold = None;
    }

    /// Seconds until the last of what waits is shown (0: nothing waits).
    pub(super) fn shown_left(&self) -> f32 {
        self.shown.list.iter().map(|p| p.left).fold(0.0, f32::max)
    }

    /// Whether `who` is held as an attack found it (an attack on it waits for its moment): standing, its hit points
    /// as they were.
    pub(super) fn held(&self, who: Who) -> bool {
        self.shown.list.iter().any(|p| matches!(p.show, Show::Target(w, _) if w == who))
    }

    /// Whether character `e` (or the one a corpse was) is held ([`Self::held`]).
    pub(super) fn held_figure(&self, e: &super::RtEntity) -> bool {
        !self.shown.list.is_empty() && (self.held(Who::Npc(e.uid)) || e.corpse.is_some_and(|of| self.held(Who::Npc(of))))
    }

    /// `who`'s hit points and their most as shown: those the first attack still to land found.
    pub(super) fn shown_hp(&self, who: Who) -> (i32, i32) {
        let (hp, max) = self.who_hp(who);
        let held = self.shown.list.iter().find_map(|p| match p.show {
            Show::Target(w, hp) if w == who => Some(hp),
            _ => None,
        });
        (held.unwrap_or(hp), max)
    }

    /// `shown=` for `status`: how many things wait for an attack's moment and the seconds until the last, `3:0.21`;
    /// `-` for none.
    pub(super) fn shown_status(&self) -> String {
        if self.shown.list.is_empty() {
            "-".into()
        } else {
            format!("{}:{:.2}", self.shown.list.len(), self.shown_left())
        }
    }
}
