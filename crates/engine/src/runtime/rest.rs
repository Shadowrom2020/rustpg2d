//! Rests (SRD): the short rest's window, where the party spends **hit dice** (the hero's each heal its die + CON, a
//! member's its own die + its CON, 0.44; rolled into the roll log) before an hour passes, and what a long rest does (a
//! night's sleep, the *Long rest* action): as the SRD 5.2.1 says, full HP, all the hit dice back, one level of
//! exhaustion less, for the hero and every member (`Game::long_rest_of`); the conditions with a duration count the hours
//! rested down like any other time.

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{draw_text, measure_text, role, Role};
use super::who::Who;
use super::Game;
use crate::entity::EntityKind;

/// The short rest's window.
pub(super) struct ShortRest {
    /// The row chosen: one of the party (the hero first, then the members here, `rest_party`), past them *Done*.
    sel: usize,
    /// The hit dice each one spent in this rest and the HP they gave.
    got: Vec<(Who, u32, i32)>,
    /// Whom a spell gives its benefits (Prayer of Healing): they alone rest, and no hour passes. None: a rest of the whole party.
    by_spell: Option<Vec<Who>>,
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

/// Hours from `now` (the world's total hours) until a long rest may begin that gives its benefits (0: at once).
fn hours_until_long_rest(world: &crate::state::WorldState, now: f64) -> f64 {
    let left = world.person.last_long_rest.map_or(0.0, |t| t + AWAKE_BETWEEN - now);
    // (A minute's leeway: a journey's camps are exactly a day apart, give or take the clock's rounding.)
    if left <= 1.0 / 60.0 { 0.0 } else { left }
}

impl crate::state::WorldState {
    /// Hours until the party may begin a long rest again (0: now): one a day, by the SRD.
    pub fn hours_until_long_rest(&self) -> f64 {
        hours_until_long_rest(self, self.total_hours())
    }
}

impl Game {
    /// What a question about sleep says first when a long rest isn't possible yet, with how long until it is.
    pub(super) fn no_long_rest_yet(&self) -> Option<String> {
        let left = self.world.hours_until_long_rest();
        if left <= 0.0 {
            return None;
        }
        let ui = |s: &str| crate::lang::tr_ui(s).into_owned();
        let n = left.ceil() as u32;
        Some(if n <= 1 { ui("You rested less than a day ago: no long rest is possible for up to an hour.") } else { ui("You rested less than a day ago: no long rest is possible for another {} hours.").replacen("{}", &n.to_string(), 1) })
    }

    /// Why the hero can't rest now (None = they can): enemies close or a fight going on.
    pub(super) fn cant_rest(&self) -> Option<&'static str> {
        let ts = self.ts();
        let danger = self.loaded.entities.iter().any(|e| e.active && e.hostile && e.max_hp > 0 && self.hp_of(e) > 0 && e.body.pos.distance(self.player().pos) < 8.0 * ts);
        if danger || self.player_in_combat() {
            Some("You can't rest with enemies nearby.")
        } else if self.anyone_dying() {
            Some("Someone of the party is dying.")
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
        let sel = party.iter().position(|w| self.can_spend_hit_die(*w)).unwrap_or(party.len());
        self.windows.rest = Some(ShortRest { sel, got: Vec::new(), by_spell: None });
    }

    /// A spell gives `whom` the benefits of a short rest (Prayer of Healing): the window for the hit dice of those here who can
    /// spend some; without any, or in a fight, what comes back comes back at once.
    pub(super) fn short_rest_by_spell(&mut self, whom: Vec<Who>) {
        let sel = self.rest_party().into_iter().filter(|w| whom.contains(w)).position(|w| self.can_spend_hit_die(w));
        self.windows.rest = Some(ShortRest { sel: sel.unwrap_or(0), got: Vec::new(), by_spell: Some(whom) });
        if sel.is_none() || self.fight.is_some() || !self.combat.enabled() {
            self.finish_short_rest();
        }
    }

    pub(super) fn rest_open(&self) -> bool {
        self.windows.rest.is_some()
    }

    /// Who rests in the window: the hero, then each party member on this map that is on its feet (0.44); those a spell rests alone.
    fn rest_party(&self) -> Vec<Who> {
        let mut v = vec![Who::HERO];
        v.extend(self.members_here().into_iter().filter(|&(i, _)| self.loaded.entities[i].active && self.hp_of(&self.loaded.entities[i]) > 0 && !self.is_down(i)).map(|(i, _)| self.loaded.entities[i].who()));
        if let Some(whom) = self.windows.rest.as_ref().and_then(|r| r.by_spell.as_ref()) {
            v.retain(|w| whom.contains(w));
        }
        v
    }

    /// `who` spends a hit die in the window ([`Game::spend_hit_die`]).
    fn spend_hit_die_of(&mut self, who: Who) {
        let gain = self.spend_hit_die(who);
        if let (Some(gain), Some(r)) = (gain, &mut self.windows.rest) {
            let g = r.got(who);
            g.1 += 1;
            g.2 += gain;
        }
    }

    /// Ends the short rest: an hour passes (not when a spell gave it).
    fn finish_short_rest(&mut self) {
        // (Song of Rest: each one who spent hit dice heals one die more.)
        let got = self.windows.rest.as_ref().map(|r| r.got.clone()).unwrap_or_default();
        let die = self.song_of_rest_die();
        for (who, spent, _) in got {
            let (hp, max) = self.who_hp(who);
            if spent == 0 || die == 0 || hp >= max || hp <= 0 {
                continue;
            }
            let n = self.world.roll_dice(&format!("1d{die}")).map_or(0, |r| r.total.max(0) as i32);
            self.gain_hp(who, n);
            self.ui.toast(self.named(who, format!("{} +{n}", crate::lang::tr_ui("Song of Rest"))));
        }
        // (Arcane / Natural Recovery: before the resources come back.)
        let spell = self.windows.rest.take().and_then(|r| r.by_spell);
        let by_spell = spell.is_some();
        let whom = spell.unwrap_or_else(|| self.who_rests(false));
        for &who in &whom {
            self.slot_recovery(who);
        }
        self.rest_resources(&whom, false);
        self.rest_slots(&whom, false);
        if by_spell {
            return;
        }
        self.pass_hours(1.0);
        self.ui.toast("An hour passes.".into());
    }

    /// `hours` go by at once: every place that takes the game's time at one go calls this (a rest, a night's sleep, attuning,
    /// a ritual, a search, a journey's step, coming to after a fight or a poison, [`Game::advance_time`]). On the
    /// clock, for the crops, and for all that lasts: everyone's conditions and spells on them (no ongoing damage is
    /// dealt), concentration, shapes and summons, poison on weapons, lasting areas, spells' lights.
    pub(super) fn pass_hours(&mut self, hours: f32) {
        let hours = hours.max(0.0);
        let secs = hours * 3600.0;
        self.world.advance_hours(hours);
        self.water_crops(hours);
        self.fires_burn_on(secs as f64);
        let mut all = vec![Who::HERO];
        // (Party members on another map too.)
        all.extend(self.world.party.members.iter().map(|c| Who::of(super::companions::member_uid(c))));
        for w in self.loaded.entities.iter().filter(|e| e.kind == EntityKind::Character).map(|e| e.who()) {
            if !all.contains(&w) {
                all.push(w);
            }
        }
        for w in all {
            if self.who_conditions(w).is_empty() {
                continue;
            }
            if let Some(list) = self.who_conditions_mut(w) {
                crate::srd::conditions::pass_hours(list, hours);
            }
        }
        self.tick_concentration(secs);
        self.tick_shapes(secs, None);
        self.tick_coatings(secs);
        // (What has run out ends on the next frame; an area left over doesn't make up for the rounds.)
        for a in &mut self.areas {
            a.left -= secs;
        }
        for l in &mut self.effects.lights {
            l.left -= secs;
        }
        if let Some(l) = &mut self.skills.light {
            l.1 -= secs;
        }
    }

    /// The window's input; true while it is open (it pauses the game).
    pub(super) fn update_rest(&mut self) -> bool {
        if self.windows.rest.is_none() {
            return false;
        }
        let m = input::mouse_pos();
        let party = self.rest_party();
        let rows = self.rest_rows(party.len());
        let Some(r) = &mut self.windows.rest else { return false };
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
        let Some(r) = &self.windows.rest else { return };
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
            let can = self.can_spend_hit_die(who);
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
            let dice = format!("{} {}   ({} {})", crate::lang::tr_ui("Hit dice"), self.hit_dice_shown(who), crate::srd::Ability::Con.shown(), crate::srd::abilities::signed(con as i64));
            super::text::draw_plain(&dice, row.x + 12.0, row.y + 37.0, 15.0, skin::dim());
        }
        super::hints::draw_hint_in("{key:up}/{key:down} + {key:confirm} or click · {key:cancel}: done", p.x + 24.0, skin::hint_baseline(p.bottom()), 16.0, W - 48.0, skin::disabled());
    }

    /// For `status()`: `closed`, or `short:LEFT/LEVEL` while the window is open (the hero's hit dice), then `>NAME` the row
    /// chosen (`player`, a member's name, `done`).
    pub(super) fn rest_status(&self) -> String {
        let long = self.world.person.last_long_rest.map_or(String::new(), |t| format!(":long:{:.1}", self.world.total_hours() - t));
        match &self.windows.rest {
            None => format!("closed{long}"),
            Some(r) => {
                let party = self.rest_party();
                let at = match party.get(r.sel) {
                    Some(&Who::HERO) => "player".to_string(),
                    Some(w) => self.who_index(*w).map_or("?".into(), |i| self.loaded.entities[i].name.replace(' ', "_")),
                    None => "done".into(),
                };
                let (left, all) = self.hit_dice_count(Who::HERO);
                format!("short:{left}/{all}{long}>{at}")
            }
        }
    }

    /// A long rest's effect (a night's sleep of `hours`; nothing when the last one ended less than
    /// 16 hours before this one began), by the SRD 5.2.1's *Long Rest*: HP full, temporary hit points gone, all the hit dice back,
    /// one level of exhaustion less, Heroic Inspiration for a human (Resourceful). The hours themselves are passed before
    /// ([`Game::pass_hours`]: what lasts runs on by them, also when the rest gives nothing). False when it gave nothing (too soon after the last one).
    pub(super) fn long_rest_effects(&mut self, hours: f32) -> bool {
        // One long rest in 24 hours: this one starts at least 16 hours after the last one ended.
        let now = self.world.total_hours();
        if hours_until_long_rest(&self.world, now - hours as f64) > 0.0 {
            self.ui.toast(crate::lang::tr_ui("You rested less than a day ago.").into_owned());
            return false;
        }
        self.world.person.last_long_rest = Some(now);
        let party = self.who_rests(true);
        self.rest_resources(&party, true);
        for &who in &party {
            self.long_rest_of(who);
        }
        // Diseases run their course: a save against each one's DC (or worse sight), the hero's and each member's here.
        for &who in party.iter().filter(|w| self.loaded.entities.who(**w).is_some()).collect::<Vec<_>>() {
            self.rest_diseases(who);
        }
        self.rest_slots(&party, true);
        // (A night's rest lasts past dawn: the items' charges come back.)
        self.recharge_items();
        for &who in &party {
            // (A human's Resourceful: Heroic Inspiration.)
            if self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::InspirationOnLongRest)) {
                self.give_inspiration(who);
            }
            // (Weapon Mastery: its choices may change.)
            self.mastery_after_long_rest(who);
        }
        true
    }
}
