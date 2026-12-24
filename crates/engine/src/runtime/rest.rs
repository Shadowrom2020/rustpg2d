//! Rests (SRD): the short rest's window, where the party spends **hit dice** (the hero's each heal its die + CON, a
//! member's its own die + its CON, 0.44; rolled into the roll log) before an hour passes, and what a long rest does (a
//! night's sleep, the *Long rest* action): as the SRD 5.2.1 says, full HP, all the hit dice back, one level of
//! exhaustion less, for the hero and every member (`member_state.rs`); the conditions with a duration count the hours
//! rested down like any other time.

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{draw_text, measure_text, role, Role};
use super::turns::Who;
use super::Game;

/// The short rest's window.
pub(super) struct ShortRest {
    /// The row chosen: one of the party (the hero first, then the members here, `rest_party`), past them *Done*.
    sel: usize,
    /// The hit dice each one spent in this rest and the HP they gave.
    got: Vec<(Who, u32, i32)>,
}

impl ShortRest {
    fn got(&mut self, who: Who) -> &mut (Who, u32, i32) {
        if let Some(k) = self.got.iter().position(|g| g.0 == who) {
            return &mut self.got[k];
        }
        self.got.push((who, 0, 0));
        self.got.last_mut().expect("just pushed")
    }

    fn of(&self, who: Who) -> (u32, i32) {
        self.got.iter().find(|g| g.0 == who).map_or((0, 0), |g| (g.1, g.2))
    }
}

/// Hours awake between two long rests that both give their benefits (the SRD: one long rest in
/// 24 hours, eight of them asleep).
const AWAKE_BETWEEN: f64 = 16.0;

const W: f32 = 520.0;
/// The window's height without the party's rows, and a row's.
const H_BASE: f32 = 176.0;
const ROW: f32 = 48.0;
/// Where the party's rows start below the window's top.
const ROWS_TOP: f32 = 70.0;

impl Game {
    /// Why the hero can't rest now (None = they can): enemies close or a fight going on.
    pub(super) fn cant_rest(&self) -> Option<&'static str> {
        let ts = self.ts();
        let danger = self.loaded.entities.iter().any(|e| e.active && e.hostile && e.max_hp > 0 && e.hp > 0 && e.body.pos.distance(self.player().pos) < 8.0 * ts);
        if danger || self.player_in_combat() {
            Some("You can't rest with enemies nearby.")
        } else {
            None
        }
    }

    /// Opens the short rest's window (*Short rest*, R on the sheet, `short_rest()`).
    pub(super) fn open_short_rest(&mut self) {
        if !self.combat.enabled() {
            return;
        }
        if let Some(why) = self.cant_rest() {
            self.ui.toast(why.into());
            return;
        }
        // (On the first one who can spend a die, else on *Done*.)
        let party = self.rest_party();
        let sel = party.iter().position(|w| self.can_spend(*w)).unwrap_or(party.len());
        self.rest = Some(ShortRest { sel, got: Vec::new() });
    }

    pub(super) fn rest_open(&self) -> bool {
        self.rest.is_some()
    }

    /// Who rests in the window: the hero, then each party member on this map that is on its feet (0.44).
    fn rest_party(&self) -> Vec<Who> {
        let mut v = vec![Who::Player];
        v.extend(self.members_here().into_iter().filter(|&(i, _)| self.loaded.entities[i].active && self.loaded.entities[i].hp > 0 && !self.is_down(i)).map(|(i, _)| Who::Npc(self.loaded.entities[i].uid)));
        v
    }

    fn can_spend(&self, who: Who) -> bool {
        match who {
            Who::Player => self.can_spend_hit_die(),
            Who::Npc(uid) => self.member_can_spend_hit_die(uid),
        }
    }

    fn can_spend_hit_die(&self) -> bool {
        self.hit_dice_left() > 0 && self.hp() < self.player_max_hp()
    }

    /// `who` spends a hit die in the window: the hero's (below), a member's ([`Game::member_spend_hit_die`]).
    fn spend_hit_die_of(&mut self, who: Who) {
        let gain = match who {
            Who::Player => self.spend_hit_die(),
            Who::Npc(uid) => self.member_spend_hit_die(uid),
        };
        if let (Some(gain), Some(r)) = (gain, &mut self.rest) {
            let g = r.got(who);
            g.1 += 1;
            g.2 += gain;
        }
    }

    /// Spends a hit die of the hero's: d10 + CON (at least 0) HP, into the roll log. The HP gained (None: none to spend).
    fn spend_hit_die(&mut self) -> Option<i32> {
        if !self.can_spend_hit_die() {
            return None;
        }
        let left = self.hit_dice_left();
        self.world.hit_dice = Some(left - 1);
        // (Several classes' hit dice: the largest left first.)
        let by_die = self.hit_dice_left_by_die();
        let die = if by_die.len() > 1 {
            let d = by_die.iter().find(|x| x.1 > 0).map_or(self.hit_die() as u32, |x| x.0);
            *self.world.hero.hit_dice_spent.entry(d).or_default() += 1;
            d as i32
        } else {
            self.hit_die()
        };
        let gain = self.world.roll_dice(&format!("1d{die}+CON")).map_or(0, |r| r.total.max(0) as i32);
        // (A disease halves it, or lets only magic heal.)
        let gain = self.disease_hit_dice_heal(super::turns::Who::Player, gain);
        let max = self.player_max_hp();
        let hp = (self.hp() + gain).min(max);
        self.world.player_hp = Some(hp);
        Some(gain)
    }

    /// Ends the short rest: an hour passes.
    fn finish_short_rest(&mut self) {
        // (Song of Rest: each one who spent hit dice heals one die more.)
        let got = self.rest.as_ref().map(|r| r.got.clone()).unwrap_or_default();
        let die = self.song_of_rest_die();
        for (who, spent, _) in got {
            let (hp, max) = self.who_hp(who);
            if spent == 0 || die == 0 || hp >= max || hp <= 0 {
                continue;
            }
            let n = self.world.roll_dice(&format!("1d{die}")).map_or(0, |r| r.total.max(0) as i32);
            match who {
                Who::Player => self.world.player_hp = Some((self.hp() + n).min(self.player_max_hp())),
                Who::Npc(_) => {
                    if let Some(i) = self.who_index(who) {
                        let e = &mut self.loaded.entities[i];
                        e.hp = (e.hp + n).min(e.max_hp);
                        self.sync_companion_hp(i);
                    }
                }
            }
            let name = if who == Who::Player { String::new() } else { format!("{}: ", self.who_name(who)) };
            self.ui.toast(format!("{name}{} +{n}", crate::lang::tr_ui("Song of Rest")));
        }
        // (Arcane / Natural Recovery: before the resources come back.)
        for who in self.who_rests(false) {
            self.slot_recovery(who);
        }
        self.rest = None;
        self.rest_resources(false);
        self.rest_slots(false);
        self.world.advance_hours(1.0);
        self.ui.toast("An hour passes.".into());
    }

    /// The window's input; true while it is open (it pauses the game).
    pub(super) fn update_rest(&mut self) -> bool {
        if self.rest.is_none() {
            return false;
        }
        let m = input::mouse_pos();
        let party = self.rest_party();
        let rows = self.rest_rows(party.len());
        let Some(r) = &mut self.rest else { return false };
        let n = rows.len();
        r.sel = r.sel.min(n - 1);
        if input::act_pressed(Act::Up) {
            r.sel = (r.sel + n - 1) % n;
        }
        if input::act_pressed(Act::Down) {
            r.sel = (r.sel + 1) % n;
        }
        let hovered = rows.iter().position(|row| row.contains(m));
        if let Some(h) = hovered {
            if mouse_delta_position() != Vec2::ZERO {
                r.sel = h;
            }
        }
        let press = if input::act_pressed(Act::Confirm) { Some(r.sel) } else if input::mouse_pressed(MouseButton::Left) { hovered } else { None };
        if input::act_pressed(Act::Cancel) || press == Some(n - 1) {
            self.finish_short_rest();
        } else if let Some(who) = press.and_then(|k| party.get(k).copied()) {
            self.spend_hit_die_of(who);
        }
        true
    }

    fn rest_panel(&self, members: usize) -> Rect {
        let (sw, sh) = (screen_width(), screen_height());
        let h = H_BASE + members as f32 * ROW;
        Rect::new(((sw - W) / 2.0).round(), ((sh - h) / 2.0).round(), W, h)
    }

    /// The rows: one for each of the party (a hit die of theirs), then *Done*.
    fn rest_rows(&self, party: usize) -> Vec<Rect> {
        let p = self.rest_panel(party);
        let mut v: Vec<Rect> = (0..party).map(|k| Rect::new(p.x + 24.0, p.y + ROWS_TOP + k as f32 * ROW, W - 48.0, ROW - 6.0)).collect();
        v.push(Rect::new(p.x + 24.0, p.y + ROWS_TOP + party as f32 * ROW + 6.0, W - 48.0, 30.0));
        v
    }

    /// The window.
    pub(super) fn draw_rest(&self) {
        let Some(r) = &self.rest else { return };
        let _font = role(Role::Dialog);
        let party = self.rest_party();
        let p = self.rest_panel(party.len());
        skin::panel(p.x, p.y, p.w, p.h);
        draw_text("Short rest", p.x + 24.0, p.y + 36.0, 26.0, skin::title());
        draw_text("Spend a hit die", p.x + 24.0, p.y + 60.0, 16.0, skin::disabled());
        let rows = self.rest_rows(party.len());
        for (k, row) in rows.iter().enumerate() {
            if k == r.sel && !skin::cursor(*row, Color::new(0.85, 0.7, 0.3, 0.22)) {
                draw_rectangle_lines(row.x, row.y, row.w, row.h, 1.5, skin::highlight());
            }
            let Some(&who) = party.get(k) else {
                draw_text("Done", row.x + 12.0, row.y + 21.0, 20.0, if k == r.sel { skin::highlight() } else { skin::normal() });
                continue;
            };
            // Its name and hit points (what this rest gave in green), below its hit dice and CON.
            let can = self.can_spend(who);
            let name_color = if !can { skin::disabled() } else if k == r.sel { skin::highlight() } else { skin::normal() };
            let (hp, max) = self.who_hp(who);
            let hp_text = format!("{} {} / {max}", crate::lang::tr_ui("Hit points"), hp.max(0));
            let (spent, healed) = r.of(who);
            let plus = if spent > 0 { format!("+{healed} HP") } else { String::new() };
            let pw = if plus.is_empty() { 0.0 } else { measure_text(&plus, None, 18, 1.0).width + 12.0 };
            let hw = super::text::measure_plain(&hp_text, 18.0).width;
            let name = self.who_name(who);
            super::text::draw_plain(&name, row.x + 12.0, row.y + 19.0, super::text::fit_size(&name, 20.0, row.w - hw - pw - 36.0, 13.0), name_color);
            super::text::draw_plain(&hp_text, row.right() - 12.0 - pw - hw, row.y + 19.0, 18.0, skin::normal());
            if !plus.is_empty() {
                draw_text(&plus, row.right() - 12.0 - pw + 12.0, row.y + 19.0, 18.0, skin::text(skin::Text::Positive, Color::new(0.6, 0.95, 0.6, 1.0)));
            }
            let con = self.who_mod(who, crate::srd::Ability::Con);
            let dice = format!("{} {}   ({} {})", crate::lang::tr_ui("Hit dice"), self.who_hit_dice_shown(who), crate::srd::Ability::Con.shown(), crate::srd::abilities::signed(con as i64));
            super::text::draw_plain(&dice, row.x + 12.0, row.y + 37.0, 15.0, skin::dim());
        }
        super::hints::draw_hint_in("{key:up}/{key:down} + {key:confirm} or click · {key:cancel}: done", p.x + 24.0, skin::hint_baseline(p.bottom()), 16.0, W - 48.0, skin::disabled());
    }

    /// For `status()`: `closed`, or `short:LEFT/LEVEL` while the window is open (the hero's hit dice), then `>NAME` the row
    /// chosen (`player`, a member's name, `done`).
    pub(super) fn rest_status(&self) -> String {
        let long = self.world.last_long_rest.map_or(String::new(), |t| format!(":long:{:.1}", self.world.total_hours() - t));
        match &self.rest {
            None => format!("closed{long}"),
            Some(r) => {
                let party = self.rest_party();
                let at = match party.get(r.sel) {
                    Some(Who::Player) => "player".to_string(),
                    Some(w) => self.who_index(*w).map_or("?".into(), |i| self.loaded.entities[i].name.replace(' ', "_")),
                    None => "done".into(),
                };
                format!("short:{}/{}{long}>{at}", self.hit_dice_left(), self.world.player_level())
            }
        }
    }

    /// A long rest's effect (a night's sleep of `hours`; nothing when the last one ended less than
    /// 16 hours before this one began), by the SRD 5.2.1's *Long Rest*: HP full, temporary hit points gone, all the hit dice back,
    /// one level of exhaustion less, Heroic Inspiration for a human (Resourceful); the conditions with a duration run on by the hours rested (those
    /// shorter than the rest end, nothing else). False when it gave nothing (too soon after the last one).
    pub(super) fn long_rest_effects(&mut self, hours: f32) -> bool {
        // One long rest in 24 hours: this one starts at least 16 hours after the last one ended.
        // (A minute's leeway: a journey's camps are exactly a day apart, give or take the clock's rounding.)
        let now = self.world.total_hours();
        if self.world.last_long_rest.is_some_and(|t| now - hours as f64 - t < AWAKE_BETWEEN - 1.0 / 60.0) {
            self.ui.toast(crate::lang::tr_ui("You rested less than a day ago.").into_owned());
            return false;
        }
        self.world.last_long_rest = Some(now);
        // (Temporary hit points last until a long rest.)
        self.world.hero.temp_hp = 0;
        if self.combat.enabled() {
            // (None: all of them.)
            self.world.hit_dice = None;
            self.world.hero.hit_dice_spent.clear();
        }
        self.rest_resources(true);
        // (With food and water counting, only after eating and drinking that day.)
        // (A disease can keep its exhaustion: Cackle Fever's, Sewer Plague's.)
        if self.rest_survival() && !self.disease_keeps_exhaustion(super::turns::Who::Player) {
            crate::srd::conditions::lower_exhaustion(&mut self.world.hero.effects, 1);
        }
        crate::srd::conditions::pass_hours(&mut self.world.hero.effects, hours);
        if self.combat.enabled() {
            // (A disease can keep natural healing away: only magic heals.)
            if !self.disease_blocks_rest_healing(super::turns::Who::Player) {
                self.world.player_hp = Some(self.player_max_hp());
            }
        }
        // (The party members rest as the hero does, 0.44.)
        self.members_long_rest(hours);
        // Diseases run their course: a save against each one's DC (or worse sight), the hero's and each member's here.
        self.rest_diseases(super::turns::Who::Player);
        for (i, _) in self.members_here() {
            let uid = self.loaded.entities[i].uid;
            self.rest_diseases(super::turns::Who::Npc(uid));
        }
        self.rest_slots(true);
        // (A night's rest lasts past dawn: the items' charges come back.)
        self.recharge_items();
        // (A human's Resourceful: Heroic Inspiration.)
        if self.hero_traits().is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::InspirationOnLongRest)) {
            self.world.give_inspiration();
        }
        self.members_inspiration_on_rest();
        // (Weapon Mastery: its choices may change.)
        self.mastery_after_long_rest();
        true
    }
}
