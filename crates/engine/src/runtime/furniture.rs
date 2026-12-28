//! Furniture the player uses (`PropDef::use_spot`): sitting on chairs and benches (only a pose: no rule of
//! the SRD 5.2.1 heals by sitting, 0.44), standing at counters, and sleeping in beds (a long rest
//! of 8 hours, or until the bed's hour: the clock jumps, HP and spell slots are restored, the
//! world moves on). Moving, attacking or E stands the player up again. A member walked alone uses
//! furniture too (0.44: its `npc_seat`, as a character's on its schedule). The Sleep action /
//! `sleep(hours)` sleeps without a bed.

use gfx::prelude::*;

use super::{Game, Mover, Source};
use crate::defs::{Pose, TextureRef};
use crate::entity::Facing;
use crate::events::runner::{conditions_met, ActionCtx};
use crate::events::{Action, CmpOp, Cond, Condition, GameEvent};
use super::text::{draw_text, measure_text};

/// The furniture the hero uses, and its questions.
#[derive(Default)]
pub(super) struct InUse {
    /// The furniture the player uses, the sleep sequence, and the bed a Sleep action lies in.
    pub(super) seat: Option<Seat>,
    pub(super) sleeping: Option<Sleeping>,
    pub(super) bed: Option<u32>,
    /// When the bed's question promised the hero would wake (the world's total hours, to the
    /// minute the question printed): the minutes the question stood open don't come on top.
    pub(super) bed_wake: Option<f64>,
    /// The furniture question waiting for its answer, and furniture being used after it.
    pub(super) ask: Option<super::housing::FurnitureAsk>,
    pub(super) used: Option<u32>,
}

/// Seconds of the sleep sequence: fading out, dark, fading in.
const FADE_OUT: f32 = 0.8;
const DARK: f32 = 1.4;
const FADE_IN: f32 = 0.8;
/// Hostile characters this close (tiles) keep the player awake.
const UNSAFE: f32 = 8.0;
/// The variable the bed's "Sleep until …?" choice answers into.
const SLEEP_ANSWER: &str = "_sleep_answer";
/// Hours a bed's long rest lasts (as `long_rest()`'s).
const LONG_REST_HOURS: f32 = 8.0;

/// The player using a piece of furniture.
#[derive(Clone, Debug)]
pub(super) struct Seat {
    /// The prop (entity uid).
    pub uid: u32,
    pub pose: Pose,
    /// The player's feet while using it, and the way they look.
    pub pos: Vec2,
    pub facing: Facing,
    /// Where the player stands up (where they stood before).
    pub back: Vec2,
    /// Drawn over the player (a bed's blanket), anchored at the prop's feet.
    cover: TextureRef,
    prop_feet: Vec2,
}

/// A character using a piece of furniture (a schedule stop with a prop).
#[derive(Clone, Debug)]
pub(super) struct NpcSeat {
    pub uid: u32,
    pub pose: Pose,
    pub pos: Vec2,
    pub facing: Facing,
    pub cover: TextureRef,
    pub prop_feet: Vec2,
    /// Where it stood before (it gets up there).
    pub stand: Vec2,
}

impl NpcSeat {
    /// Lying (in a bed).
    pub fn lying(&self) -> bool {
        self.pose == crate::defs::Pose::Lie
    }
}

/// The sleep sequence in progress.
#[derive(Clone, Debug)]
pub(super) struct Sleeping {
    t: f32,
    hours: f32,
    /// The bed slept in (its Woke up triggers run too).
    bed: Option<u32>,
    applied: bool,
    /// Whether the sleep was a long rest with its benefits (not one within a day of the last).
    rested: bool,
}

impl Game {
    /// The player's pose: "sit", "lie", "stand" (at furniture) or "" (on their feet).
    pub(super) fn pose_name(&self) -> &'static str {
        match self.furniture.seat.as_ref().map(|s| s.pose) {
            Some(Pose::Sit) => "sit",
            Some(Pose::Lie) => "lie",
            Some(Pose::Stand) => "stand",
            None => "",
        }
    }

    /// For `status()`: "sit#uid@x,y:facing" (the furniture, where the feet are in world pixels,
    /// the way the user looks: a bed's head side), "lie#…", "stand#…" or "-".
    pub(super) fn pose_status(&self) -> String {
        match &self.furniture.seat {
            Some(s) => format!("{}#{}@{},{}:{}", self.pose_name(), s.uid, s.pos.x.round(), s.pos.y.round(), s.facing.label().to_lowercase()),
            None => "-".into(),
        }
    }

    /// `actorpose=` for `status()`: the pose of the one walked as [`Game::pose_status`] says it (a member walked alone on
    /// furniture: `sit#uid@x,y:facing`; the hero's own otherwise).
    pub(super) fn actor_pose_status(&self) -> String {
        let Some(i) = self.walked() else { return self.pose_status() };
        match &self.loaded.entities[i].routine.npc_seat {
            Some(s) => format!("{}#{}@{},{}:{}", self.npc_pose(i), s.uid, s.pos.x.round(), s.pos.y.round(), s.facing.label().to_lowercase()),
            None => "-".into(),
        }
    }

    /// Interacting with prop `i` after its own triggers: uses it if it is furniture and nothing
    /// else started (a dialog, an event, a container). The one who uses it is the one walked (0.44: a member walked
    /// alone sits, stands at a counter or lies down in a bed too).
    pub(super) fn try_use_furniture(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        let Some((spot, turned)) = self.project.db.prop(&e.def).and_then(|d| Some((d.use_spot.clone()?, d.use_spot_facing(e.body.facing)?))) else { return };
        let member = self.walked();
        let seated = match member {
            Some(m) => self.loaded.entities[m].routine.npc_seat.is_some(),
            None => self.furniture.seat.is_some(),
        };
        if self.events.runner.busy() || self.ui.dialog_open() || self.inventory_open() || seated {
            return;
        }
        let (uid, feet) = (e.uid, e.body.pos);
        if self.furniture_taken(uid) {
            self.ui.toast("Someone is using it.".into());
            return;
        }
        if !spot.conditions.is_empty() && !conditions_met(self, &spot.conditions, &ActionCtx { owner: Some(uid), ..Default::default() }) {
            let msg = if spot.refuse_text.is_empty() { "You can't use that now.".to_string() } else { self.world.expand_text(&spot.refuse_text) };
            self.ui.toast(msg);
            return;
        }
        if spot.pose == Pose::Lie {
            if let Some(why) = self.cant_sleep() {
                self.ui.toast(why.into());
                return;
            }
            // Asks first; the answer's Long rest (as `long_rest()`'s) or Sleep action lies the
            // player down in this bed.
            self.furniture.bed = Some(uid);
            // (The clock runs while the question stands open: the wake-up is fixed now, to the minute it names.)
            let wake_in = |game: &Self, hours: f32| {
                let at = game.world.total_hours() + hours as f64;
                ((at * 60.0).round() / 60.0).max(game.world.total_hours())
            };
            // (Texts the engine fills in go through the runtime translation: its templates know
            // "Sleep until {}?"; the content translation the dialog applies only knows whole texts.)
            let ui = |s: &str| crate::lang::tr_ui(s).into_owned();
            let (question, sleep) = if spot.long_rest {
                let until = crate::entity::hour_text(self.world.clock.hour + LONG_REST_HOURS);
                self.furniture.bed_wake = Some(wake_in(self, LONG_REST_HOURS));
                (ui(&format!("Sleep for 8 hours, until {until}?")), Action::LongRest { hours: LONG_REST_HOURS })
            } else {
                let hours = (spot.sleep_until - self.world.clock.hour).rem_euclid(24.0);
                let hours = if hours < 0.5 { hours + 24.0 } else { hours };
                let until = crate::entity::hour_text(spot.sleep_until);
                self.furniture.bed_wake = Some(wake_in(self, hours));
                (ui(&format!("Sleep until {until}?")), Action::Sleep { hours })
            };
            self.ask_sleep(question, sleep, Some(uid));
            return;
        }
        match member {
            Some(m) => self.seat_member(m, uid, &spot, turned, feet),
            None => self.take_seat(uid, &spot, turned, feet),
        }
    }

    /// Asks whether to sleep (a bed's question, *Make camp*'s when no long rest is possible yet). Within a day of the last long rest it
    /// says so before and how long until the next one, and offers to sleep anyway (the hours pass, nothing more), a short
    /// rest, or neither.
    pub(super) fn ask_sleep(&mut self, question: String, sleep: Action, bed: Option<u32>) {
        let ui = |s: &str| crate::lang::tr_ui(s).into_owned();
        let not_yet = self.no_long_rest_yet();
        let (text, options) = match &not_yet {
            Some(why) if self.combat.enabled() => (format!("{why} {question}"), vec![ui("Sleep anyway"), ui("Short rest"), ui("Not now")]),
            Some(why) => (format!("{why} {question}"), vec![ui("Sleep anyway"), ui("Not now")]),
            None => (question, vec![ui("Sleep"), ui("Not now")]),
        };
        let answered = |value: i32| vec![Condition::new(Cond::Var { name: SLEEP_ANSWER.into(), op: CmpOp::Eq, value: value.into() })];
        let short = if options.len() == 3 { vec![Action::If { conditions: answered(1), then: vec![Action::ShortRest], otherwise: vec![] }] } else { Vec::new() };
        let ask = Action::Choice { speaker: String::new(), text, options, var: SLEEP_ANSWER.into(), shown_if: Vec::new() };
        let then = Action::If { conditions: answered(0), then: vec![sleep], otherwise: short };
        self.events.runner.push(&[ask, then], &ActionCtx { owner: bed, ..Default::default() });
    }

    /// The question before a camp's night when it would be no long rest.
    pub(super) fn ask_camp(&mut self) {
        // (Not in a bed asked about before.)
        (self.furniture.bed, self.furniture.bed_wake) = (None, None);
        let until = crate::entity::hour_text(self.world.clock.hour + LONG_REST_HOURS);
        let question = crate::lang::tr_ui(&format!("Sleep for 8 hours, until {until}?")).into_owned();
        self.ask_sleep(question, Action::LongRest { hours: LONG_REST_HOURS }, None);
    }

    /// Puts party member `m` (walked alone) on furniture `uid`, as [`Game::take_seat`] puts the hero.
    fn seat_member(&mut self, m: usize, uid: u32, spot: &crate::defs::UseSpot, (offset, facing): ([f32; 2], Facing), prop_feet: Vec2) {
        let k = self.ts() / 32.0;
        let pos = prop_feet + vec2(offset[0], offset[1]) * k;
        self.mouse.order = None;
        let e = &mut self.loaded.entities[m];
        e.routine.npc_seat = Some(NpcSeat { uid, pose: spot.pose, pos, facing, cover: spot.cover.clone(), prop_feet, stand: e.body.pos });
        e.body.pos = pos;
        e.body.facing = facing;
        e.body.moving = false;
        e.body.move_target = None;
        self.occupy(m);
    }

    /// While party member `i`, walked alone, uses furniture: it stays put; a movement key, attack or E stands it up (as
    /// [`Game::update_seat`] the hero). True while it is seated.
    pub(super) fn update_member_seat(&mut self, i: usize, key_consumed: bool) -> bool {
        let Some(seat) = self.loaded.entities[i].routine.npc_seat.clone() else { return false };
        use super::input::{self, Act};
        let moving = [Act::Left, Act::Right, Act::Up, Act::Down].into_iter().any(input::act_down);
        let leave = !key_consumed && (moving || input::any_act_pressed(&[Act::Attack, Act::Confirm]));
        if leave || self.mouse.order.is_some() {
            self.mouse.order = None;
            self.npc_stand_up(i);
            return true;
        }
        let b = &mut self.loaded.entities[i].body;
        (b.pos, b.facing, b.moving) = (seat.pos, seat.facing, false);
        true
    }

    /// Puts the player on furniture `uid` (feet at `prop_feet`), at the spot's offset and facing
    /// as the placed copy turns them (`PropDef::use_spot_facing`).
    fn take_seat(&mut self, uid: u32, spot: &crate::defs::UseSpot, (offset, facing): ([f32; 2], Facing), prop_feet: Vec2) {
        let k = self.ts() / 32.0;
        let pos = prop_feet + vec2(offset[0], offset[1]) * k;
        self.furniture.seat = Some(Seat { uid, pose: spot.pose, pos, facing, back: self.player().pos, cover: spot.cover.clone(), prop_feet });
        self.mouse.order = None;
        self.player_mut().move_target = None;
        self.player_mut().pos = pos;
        self.player_mut().facing = facing;
        self.player_mut().moving = false;
    }

    /// Back on one's feet where the player stood before.
    pub(super) fn stand_up(&mut self) {
        if let Some(s) = self.furniture.seat.take() {
            self.player_mut().pos = s.back;
            self.player_mut().moving = false;
        }
    }

    /// While using furniture: stays put; a movement key, attack or E stands up (sitting heals nothing: hit points
    /// come back by rests, hit dice and healing). Returns true while the player is seated.
    pub(super) fn update_seat(&mut self, key_consumed: bool) -> bool {
        let Some(seat) = &self.furniture.seat else { return false };
        use super::input::{self, Act};
        // A movement key held (not just pressed: held keys from before don't count, the player
        // got here with E), an attack or E again.
        let moving = [Act::Left, Act::Right, Act::Up, Act::Down].into_iter().any(input::act_down);
        let leave = !key_consumed && (moving || input::any_act_pressed(&[Act::Attack, Act::Confirm]));
        if leave || self.mouse.order.is_some() {
            self.mouse.order = None;
            self.stand_up();
            return true;
        }
        let (pos, facing) = (seat.pos, seat.facing);
        let b = self.player_mut();
        (b.pos, b.facing, b.moving) = (pos, facing, false);
        true
    }

    /// Why the player can't sleep right now (None = they can).
    fn cant_sleep(&self) -> Option<&'static str> {
        let ts = self.ts();
        let at = self.walked_body().pos;
        let danger = self.loaded.entities.iter().any(|e| e.active && e.hostile && e.max_hp > 0 && (e.body.pos.distance(self.player().pos) < UNSAFE * ts || e.body.pos.distance(at) < UNSAFE * ts));
        if danger {
            Some("You can't sleep with enemies nearby.")
        } else if self.cutscene_active() {
            Some("Not now.")
        } else {
            None
        }
    }

    /// The Sleep action: starts the sleep sequence (in the bed the player chose, if any).
    /// Returns false if the player can't sleep now.
    pub(super) fn start_sleep(&mut self, hours: f32) -> bool {
        let bed = self.furniture.bed.take();
        // A bed's question named the minute the hero wakes: sleep until then, however long it stood open.
        let wake = self.furniture.bed_wake.take().filter(|_| bed.is_some());
        let hours = wake.map_or(hours, |at| (at - self.world.total_hours()).max(0.0) as f32);
        if let Some(why) = self.cant_sleep() {
            self.ui.toast(why.into());
            return false;
        }
        if let Some(uid) = bed {
            let found = self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| {
                let d = self.project.db.prop(&e.def)?;
                Some((d.use_spot.clone()?, d.use_spot_facing(e.body.facing)?, e.body.pos))
            });
            // (In the bed: the one walked, a member walked alone too.)
            match (found, self.walked()) {
                (Some((spot, turned, feet)), Some(m)) => self.seat_member(m, uid, &spot, turned, feet),
                (Some((spot, turned, feet)), None) => self.take_seat(uid, &spot, turned, feet),
                _ => {}
            }
        }
        self.furniture.sleeping = Some(Sleeping { t: 0.0, hours: hours.clamp(0.0, 48.0), bed, applied: false, rested: false });
        true
    }

    /// The events are over: a bed whose question was answered with *Not now* isn't the one the next sleep is in.
    pub(super) fn bed_left(&mut self) {
        (self.furniture.bed, self.furniture.bed_wake) = (None, None);
    }

    pub(super) fn sleeping(&self) -> bool {
        self.furniture.sleeping.is_some()
    }

    /// Runs the sleep sequence. Returns true while it lasts (the world is paused).
    pub(super) fn update_sleep(&mut self, dt: f32) -> bool {
        let Some(s) = &mut self.furniture.sleeping else { return false };
        s.t += dt;
        let (t, hours, bed) = (s.t, s.hours, s.bed);
        if t >= FADE_OUT && !s.applied {
            s.applied = true;
            let rested = self.pass_time(hours);
            if let Some(s) = &mut self.furniture.sleeping {
                s.rested = rested;
            }
        }
        if t >= FADE_OUT + DARK + FADE_IN {
            let rested = self.furniture.sleeping.take().is_some_and(|s| s.rested);
            self.stand_up();
            // (A member walked alone who slept in the bed gets up too.)
            if let Some(m) = self.walked().filter(|&m| bed.is_some() && self.loaded.entities[m].routine.npc_seat.as_ref().map(|s| s.uid) == bed) {
                self.npc_stand_up(m);
            }
            // How long the hero slept; rested only when the long rest gave its benefits (not
            // within a day of the last one: `long_rest_effects` said so in a toast of its own).
            let slept = hours.round().max(1.0) as u32;
            let msg = if slept == 1 { crate::lang::tr_ui("You slept an hour.").into_owned() } else { crate::lang::tr_ui("You slept {} hours.").replacen("{}", &slept.to_string(), 1) };
            self.ui.toast(msg);
            if rested {
                self.ui.toast("You feel rested.".into());
            }
            self.fire(GameEvent::Sleep, Source::Map);
            if let Some(uid) = bed {
                self.fire(GameEvent::Sleep, Source::Entity(uid));
            }
            self.saving.autosave_pending = true;
        }
        true
    }

    /// What a night's sleep does: the hours pass ([`Game::pass_hours`]), a long rest (an hour or more: HP,
    /// hit dice, exhaustion; `rest.rs`), enemies due to respawn by then are back
    /// (the spawners count the clock's hours: `update_spawners`),
    /// scheduled characters are where the hour wants. True when the long rest gave its benefits.
    fn pass_time(&mut self, hours: f32) -> bool {
        self.pass_hours(hours);
        let rested = hours >= 1.0 && self.long_rest_effects(hours);
        for i in 0..self.loaded.entities.len() {
            let e = &mut self.loaded.entities[i];
            let Some(sch) = &mut e.routine.schedule else { continue };
            sch.current = None;
            if e.away {
                e.away = false;
                e.active = !e.hidden;
            }
            self.place_on_schedule(i);
        }
        rested
    }

    /// The darkness of the sleep sequence (0..1), drawn over everything but the menus.
    pub(super) fn draw_sleep(&self) {
        let Some(s) = &self.furniture.sleeping else { return };
        let a = if s.t < FADE_OUT {
            s.t / FADE_OUT
        } else if s.t < FADE_OUT + DARK {
            1.0
        } else {
            1.0 - (s.t - FADE_OUT - DARK) / FADE_IN
        };
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.02, a.clamp(0.0, 1.0)));
        if s.t >= FADE_OUT * 0.5 && s.t < FADE_OUT + DARK + FADE_IN * 0.5 {
            let z = "Z z z";
            let w = measure_text(z, None, 40, 1.0).width;
            draw_text(z, (sw - w) / 2.0, sh / 2.0, 40.0, Color::new(0.7, 0.75, 1.0, a.clamp(0.0, 1.0)));
        }
    }

    /// Where the player sorts among the map's objects: on furniture, right after it (what is
    /// drawn over the user, a blanket or a chair's back, comes with the player).
    pub(super) fn player_sort_y(&self) -> f32 {
        match &self.furniture.seat {
            Some(s) => s.prop_feet.y + 0.5,
            None => self.player().pos.y,
        }
    }

    /// Draws the player using furniture (instead of the normal drawing). Returns false when the
    /// player isn't seated.
    pub(super) fn draw_seated_player(&self, tint: Color) -> bool {
        let Some(seat) = &self.furniture.seat else { return false };
        let Some(a) = self.player_appearance() else { return false };
        self.draw_on_furniture(&a, &self.player_gear(), (seat.pose, seat.pos, seat.facing), (&seat.cover, seat.prop_feet), tint);
        true
    }

    /// Draws a character using furniture: `pose` with the feet at `pos` facing `facing`, then
    /// what the furniture draws over its user (`cover` at the prop's feet). `gear`: what it has
    /// on as it stands (seated it wears the same pieces, in bed only its clothes).
    pub(super) fn draw_on_furniture(&self, a: &crate::defs::Appearance, gear: &super::paperdoll::Gear, seat: (Pose, Vec2, Facing), cover: (&TextureRef, Vec2), tint: Color) {
        self.assets.draw_on_furniture(&self.project.db, a, gear, seat, cover, get_time() as f32, tint);
    }

    /// Whether a character (or the player) is using prop `uid`.
    pub(super) fn furniture_taken(&self, uid: u32) -> bool {
        self.furniture.seat.as_ref().is_some_and(|s| s.uid == uid) || self.loaded.entities.iter().any(|e| e.active && e.routine.npc_seat.as_ref().is_some_and(|s| s.uid == uid))
    }

    /// Character `i` uses the prop named `prop` on this map (its schedule stop): snaps to the
    /// prop's spot and takes its pose. False if there is no such free furniture.
    pub(super) fn npc_use_furniture(&mut self, i: usize, prop: &str) -> bool {
        let Some(p) = self.loaded.entities.iter().position(|e| e.active && e.kind == crate::entity::EntityKind::Prop && e.name == prop) else {
            crate::say!(Game, "schedule: no prop named '{prop}' on {}", self.loaded.map.name);
            return false;
        };
        let (puid, feet) = (self.loaded.entities[p].uid, self.loaded.entities[p].body.pos);
        let Some(spot) = self.project.db.prop(&self.loaded.entities[p].def).and_then(|d| d.use_spot.clone()) else {
            crate::say!(Game, "schedule: '{prop}' is no furniture (no use spot)");
            return false;
        };
        if self.furniture_taken(puid) {
            return false;
        }
        let (offset, facing) = self.project.db.prop(&self.loaded.entities[p].def).and_then(|d| d.use_spot_facing(self.loaded.entities[p].body.facing)).unwrap_or((spot.offset, spot.facing));
        let pos = feet + Vec2::from(offset);
        let e = &mut self.loaded.entities[i];
        e.routine.npc_seat = Some(NpcSeat { uid: puid, pose: spot.pose, pos, facing, cover: spot.cover.clone(), prop_feet: feet, stand: e.body.pos });
        e.body.pos = pos;
        e.body.facing = facing;
        e.body.moving = false;
        self.occupy(i);
        true
    }

    /// Character `i` gets up from its furniture (where it stood before).
    pub(super) fn npc_stand_up(&mut self, i: usize) {
        if let Some(s) = self.loaded.entities[i].routine.npc_seat.take() {
            // (Clear of the furniture, or it couldn't move.)
            let (body, uid) = (self.loaded.entities[i].body.clone(), self.loaded.entities[i].uid);
            let p = self.free_spot(&body, s.stand, Mover::itself(crate::character::Who::of(uid)));
            self.loaded.entities[i].body.pos = p;
            self.occupy(i);
        }
    }

    /// "sit" / "lie" / "stand" of character `i` on furniture, "" on its feet.
    pub(super) fn npc_pose(&self, i: usize) -> &'static str {
        match self.loaded.entities[i].routine.npc_seat.as_ref().map(|s| s.pose) {
            Some(Pose::Sit) => "sit",
            Some(Pose::Lie) => "lie",
            Some(Pose::Stand) => "stand",
            None => "",
        }
    }
}

