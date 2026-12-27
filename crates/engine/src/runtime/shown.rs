//! What is seen and heard of a fight's attack waits for the attacker's blow. The rules decide everything on the
//! attack roll (`turns::make_attack`: hit points, conditions, death, the log, experience, triggers, whose turn it is);
//! while the attack is made a [`Hold`] stands, and what the player would see or hear of its result is put in a short
//! queue instead ([`Show`]): the damage number or "miss", the hit sound, the target's white flash, hurt clip and health
//! bar, a defeated figure's fall or burst. Each comes when the attacker's clip reaches its blow (the clip's hit share
//! of its length after the roll); a shot or a thrown weapon leaves the hand then (the release) and what it does shows
//! when it arrives. Until then the target is drawn as it was: standing, its hit points as they were in the HUD, the
//! turn order and its bar ([`Game::shown_hp`]). A thrown weapon is seen in the hand until the release and its pile on
//! the ground from the arrival (the inventory and the pile are the rules': changed at the roll). A question asked at
//! the roll (Kill or Knock out, Divine Smite, the hero's Shield or Parry) stops the attacker's clip before its swing:
//! what waits is set aside ([`Game::ask_before_blow`]) and the clip starts again on the answer ([`Game::after_blow`]).
//! Nothing here is saved; `turn fast` shows everything at once, a map change or a loaded game forgets what waits, and
//! a fight waits for it before the next step or its end (`bodies::fight_wait`).

use gfx::prelude::*;

use super::combat::{Aloft, ShotLook};
use super::juice::NumberKind;
use super::who::Who;
use super::Game;

/// While an attack is made: seconds from now to its release (a shot leaves the hand, the blow comes down) and to
/// when it lands (a shot arrives; the same for a blow); `from`: where what it shows starts in the queue.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hold {
    pub release: f32,
    pub land: f32,
    pub from: usize,
    /// A spell's shot from another it hit (Chromatic Orb's leap): no clip of the attacker's to stop or start.
    pub leap: bool,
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
    /// The tiles something has just covered (a death burst): tinted for a moment, in a fight.
    Covered(Vec<crate::path::TilePos>),
    /// A shot or a thrown weapon in flight (from, to, hit, the target's size, its look): at the release.
    Shot(Aloft, Aloft, bool, f32, ShotLook),
    /// The hit's animation on the target.
    Anim(String, Who),
    /// A thrown weapon (`who`'s, the left hand's when true, the item) leaves the hand: seen there until the release.
    Release(Who, bool, String),
    /// A thrown weapon's pile (its uid): drawn from the arrival.
    Pile(u32),
    /// A question to the player about the hit (the Reaction window's rows): opened when it lands.
    Ask(super::turns::menu::MenuKind, Vec<super::turns::menu::MenuRow>),
}

struct Pending {
    left: f32,
    show: Show,
}

#[derive(Default)]
pub(super) struct Shown {
    pub hold: Option<Hold>,
    list: Vec<Pending>,
    /// What an attack shows, set aside while a question about it is asked before its swing, and whose clip stopped.
    asked: Vec<Pending>,
    asked_by: Option<Who>,
    /// A weapon thrown that has left the hand: its swing plays out (it still chooses the attack clip).
    swung: Option<(Who, String)>,
}

impl Game {
    /// Shows `show` now, or, while an attack is made, at its moment.
    pub(super) fn show(&mut self, show: Show) {
        match self.shown.hold {
            Some(h) => {
                let left = if matches!(show, Show::Shot(..) | Show::Release(..)) { h.release } else { h.land };
                self.shown.list.push(Pending { left, show });
            }
            None => self.show_now(show),
        }
    }

    /// A question about `who`'s attack is asked at its roll (Kill or Knock out, Divine Smite, the hero's Shield or
    /// Parry): its clip stops before the swing and what the attack shows is set aside until the answer
    /// ([`Self::after_blow`] starts the clip again). Nothing to do when nothing waits for its blow (`turn fast`).
    pub(super) fn ask_before_blow(&mut self, who: Who) {
        let Some(h) = self.shown.hold.filter(|h| !h.leap) else { return };
        let from = h.from.min(self.shown.list.len());
        self.shown.asked = self.shown.list.split_off(from);
        self.shown.asked_by = Some(who);
        self.stop_fight_strike(who);
    }

    /// Runs `f` (an attack on `target` going on after a question to the player: Kill or Knock out, a reaction) with
    /// what it shows waiting for `who`'s blow: the clip that stopped for the question starts now and what was set
    /// aside comes back ([`Self::ask_before_blow`]); a blow still to come waits as well (an answer given at once).
    pub(super) fn after_blow<R>(&mut self, who: Who, target: Who, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.shown.hold.take();
        let from = self.shown.list.len();
        if self.shown.asked_by.take() == Some(who) {
            self.start_fight_strike(who);
            let asked = std::mem::take(&mut self.shown.asked);
            self.shown.list.extend(asked);
        }
        self.shown.hold = self.blow_left(who).map(|t| Hold { release: t, land: t, from, leap: false });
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
                    e.fighter.flash = super::juice::HIT_FLASH;
                    e.fighter.hurt = 0.25;
                    // (The health bar shows again; what the hit took drains away from where the bar stood.)
                    if e.fighter.bar <= 0.0 && e.max_hp > 0 {
                        e.fighter.bar_lag = before.max(0) as f32 / e.max_hp as f32;
                    }
                    e.fighter.bar = super::juice::BAR_TIME;
                }
            }
            Show::HeroHurt => {
                self.hurt_feedback();
                (self.loaded.entities.hero.fighter.hurt, self.loaded.entities.hero.fighter.flash) = (0.25, super::juice::HIT_FLASH);
            }
            Show::Covered(tiles) => {
                if let Some(c) = &mut self.fight {
                    c.covered = (tiles, super::turns::COVERED);
                }
            }
            Show::Burst(at) => self.effects.puffs.push((at, 0.0)),
            Show::Shot(from, to, hit, size, look) => self.fly_visual(from, to, hit, size, look),
            Show::Anim(id, who) => self.animate_on(&id, who),
            Show::Release(who, _, item) => self.shown.swung = Some((who, item)),
            Show::Pile(_) => {}
            Show::Ask(kind, rows) => {
                // (Answered meanwhile, `turn react`: nothing to ask.)
                if self.fight.as_ref().is_some_and(|c| c.pending_react.is_some()) {
                    self.open_fight_menu(kind, rows);
                }
            }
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

    /// Everything that waits, shown now (`turn fast` switched on; what a question set aside too).
    pub(super) fn show_all_now(&mut self) {
        self.shown.asked_by = None;
        let asked = std::mem::take(&mut self.shown.asked);
        for p in std::mem::take(&mut self.shown.list).into_iter().chain(asked) {
            self.show_now(p.show);
        }
    }

    /// Forgets what waits (another map, a loaded game: nothing of it is there to see).
    pub(super) fn forget_shown(&mut self) {
        self.shown.list.clear();
        self.shown.asked.clear();
        self.shown.asked_by = None;
        self.shown.swung = None;
        self.shown.hold = None;
    }

    /// Everything that waits, also what a question set aside.
    fn waiting(&self) -> impl Iterator<Item = &Show> {
        self.shown.list.iter().chain(&self.shown.asked).map(|p| &p.show)
    }

    /// The weapon `who` threw and still holds as seen (its release still to come): the left hand's when true.
    pub(super) fn thrown_in_hand(&self, who: Who) -> Option<(bool, &str)> {
        self.waiting().find_map(|s| match s {
            Show::Release(w, offhand, item) if *w == who => Some((*offhand, item.as_str())),
            _ => None,
        })
    }

    /// `gear` of `who` with the weapon it threw back in its hand until the release ([`Self::thrown_in_hand`]).
    pub(super) fn thrown_back(&self, who: Who, mut gear: super::paperdoll::Gear) -> super::paperdoll::Gear {
        // (A character's melee attack made with a bow in hand: a swing, `Gear::melee`.)
        gear.melee = self.who_index(who).is_some_and(|i| self.loaded.entities[i].fighter.strike > 0.0 && self.loaded.entities[i].fighter.strike_melee);
        if let Some((offhand, item)) = self.thrown_in_hand(who) {
            let hand = if offhand { &mut gear.offhand } else { &mut gear.weapon };
            if hand.is_none() {
                *hand = Some(item.to_string());
            }
        } else if let Some((_, item)) = self.shown.swung.as_ref().filter(|(w, _)| *w == who && self.strike_left(who) > 0.0) {
            // (Gone from the hand: the swing it began plays out.)
            gear.swing = Some(item.clone());
        }
        gear
    }

    /// Whether the pile of a thrown weapon (`uid`) waits for its arrival: not drawn yet.
    pub(super) fn pile_waits(&self, uid: u32) -> bool {
        (!self.shown.list.is_empty() || !self.shown.asked.is_empty()) && self.waiting().any(|s| matches!(s, Show::Pile(u) if *u == uid))
    }

    /// How many things wait in the queue now (where an attack's start: [`Hold::from`]).
    pub(super) fn shown_queued(&self) -> usize {
        self.shown.list.len()
    }

    /// Seconds until the last of what waits is shown (0: nothing waits).
    pub(super) fn shown_left(&self) -> f32 {
        self.shown.list.iter().map(|p| p.left).fold(0.0, f32::max)
    }

    /// Whether `who` is held as an attack found it (an attack on it waits for its moment): standing, its hit points
    /// as they were.
    pub(super) fn held(&self, who: Who) -> bool {
        self.waiting().any(|s| matches!(s, Show::Target(w, _) if *w == who))
    }

    /// Whether character `e` (or the one a corpse was) is held ([`Self::held`]).
    pub(super) fn held_figure(&self, e: &super::RtEntity) -> bool {
        (!self.shown.list.is_empty() || !self.shown.asked.is_empty()) && (self.held(e.who()) || e.lying.corpse.is_some_and(|of| self.held(Who::of(of))))
    }

    /// `who`'s hit points and their most as shown: those the first attack still to land found.
    pub(super) fn shown_hp(&self, who: Who) -> (i32, i32) {
        let (hp, max) = self.who_hp(who);
        let held = self.waiting().find_map(|s| match s {
            Show::Target(w, hp) if *w == who => Some(*hp),
            _ => None,
        });
        (held.unwrap_or(hp), max)
    }

    /// `shown=` for `status`: how many things wait for an attack's moment and the seconds until the last, `3:0.21`,
    /// then `:throw` (a thrown weapon still seen in the hand), `:pile` (its pile not drawn yet), `:asked` (set aside
    /// while a question before the swing is open); `-` for none.
    pub(super) fn shown_status(&self) -> String {
        if self.shown.list.is_empty() && self.shown.asked.is_empty() {
            return "-".into();
        }
        let mut out = format!("{}:{:.2}", self.shown.list.len() + self.shown.asked.len(), self.shown_left());
        if self.waiting().any(|s| matches!(s, Show::Release(..))) {
            out.push_str(":throw");
        }
        if self.waiting().any(|s| matches!(s, Show::Pile(_))) {
            out.push_str(":pile");
        }
        if !self.shown.asked.is_empty() {
            out.push_str(":asked");
        }
        out
    }
}
