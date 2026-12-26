//! The SRD rolls on screen: a short line for every new ability check and saving throw ("Persuasion:
//! 16 vs DC 12 - success"), the journal's *Rolls* page and the `rolls=` status.

use gfx::prelude::*;

use super::parchment::Inks;
use super::text::{draw_plain, draw_text, fit_plain, measure_plain};
use super::Game;
use crate::srd::abilities::{self, Ability};
use crate::srd::RollRecord;

/// The roll log's row height.
const ROW: f32 = 26.0;

/// A roll's name in the current language: skills and abilities translated, a saving throw as
/// "WIS save", a tool check as "DEX (Thieves' Tools)"; a plain roll as it was written. A
/// character's roll keeps its name in front ("Brom: Athletics"), a helped one its helper ("Athletics
/// (Finn helps)"), one an item adds to its item ("Sleight of Hand (+5 Gloves of Thievery)").
pub(super) fn roll_label(r: &RollRecord) -> String {
    let (who, rest) = match r.label.split_once(": ") {
        Some((who, rest)) => (Some(who), rest),
        None => (None, r.label.as_str()),
    };
    // (A roll again by Heroic Inspiration says so.)
    let reroll_tail = format!(" ({})", crate::state::HEROIC_REROLL);
    let (rest, reroll) = match rest.strip_suffix(reroll_tail.as_str()) {
        Some(r) => (r, true),
        None => (rest, false),
    };
    let helper = rest.strip_suffix(" helps)").and_then(|h| h.rsplit_once(" (")).map(|(_, h)| h);
    // (An item's bonus to the check: "(+5 Gloves of Thievery)".)
    let items: Vec<&str> = rest.split(" (+").skip(1).filter_map(|b| b.split(')').next()).collect();
    let Some(mut base) = check_name(&r.id) else { return r.label.clone() };
    for b in items {
        base = format!("{base} (+{b})");
    }
    let base = match helper {
        Some(h) => format!("{base} ({})", crate::lang::tr_ui("{} helps").replacen("{}", h, 1)),
        None => base,
    };
    let base = if reroll { format!("{base} ({})", crate::lang::tr_ui("heroic inspiration")) } else { base };
    match who {
        Some(w) => format!("{w}: {base}"),
        None => base,
    }
}

/// A check's or save's name by its id, translated (`None` = not a check: a dice roll).
fn check_name(id: &str) -> Option<String> {
    if let Some(a) = id.strip_prefix("save:").and_then(Ability::parse) {
        return Some(crate::lang::tr_ui(&format!("{} saving throw", a.shown())).into_owned());
    }
    if let Some((a, tool)) = id.split_once(':') {
        let ab = Ability::parse(a)?;
        return Some(format!("{} ({})", ab.shown(), crate::lang::tr_ui(&abilities::proficiency_name(tool))));
    }
    if let Some((_, name, _)) = abilities::skill(id) {
        return Some(crate::lang::tr_ui(name).into_owned());
    }
    Ability::parse(id).map(|a| crate::lang::tr_ui(a.name()).into_owned())
}

/// The line shown when a check is rolled.
pub(super) fn roll_toast(r: &RollRecord) -> String {
    let label = roll_label(r);
    let ok = r.success == Some(true);
    let text = match (ok, r.natural) {
        (true, 20) => format!("{label}: {} vs DC {} - success (natural 20)", r.total, r.dc),
        (false, 1) => format!("{label}: {} vs DC {} - failure (natural 1)", r.total, r.dc),
        (true, _) => format!("{label}: {} vs DC {} - success", r.total, r.dc),
        (false, _) => format!("{label}: {} vs DC {} - failure", r.total, r.dc),
    };
    crate::lang::tr_ui(&text).into_owned()
}

impl Game {
    /// Once per frame: a line on screen for each check rolled since the last frame (by the
    /// game, the action runner or a script), when the project shows them.
    pub(super) fn show_new_rolls(&mut self) {
        let count = self.world.dice.roll_count;
        if count == self.seen.rolls {
            return;
        }
        let new = (count.saturating_sub(self.seen.rolls) as usize).min(self.world.dice.rolls.len());
        self.seen.rolls = count;
        // (In a fight the fight's log shows every roll.)
        if !self.project.config.rules.show_checks || self.fight.is_some() {
            return;
        }
        let lines: Vec<String> = self.world.dice.rolls[self.world.dice.rolls.len() - new..].iter().filter(|r| r.success.is_some()).map(roll_toast).collect();
        for l in lines {
            self.ui.toast(l);
        }
    }

    /// For `status()`: the last six rolls, oldest first (`persuasion:16/12:ok`, `2d6:7`).
    pub(super) fn rolls_status(&self) -> String {
        let r = &self.world.dice.rolls;
        r[r.len().saturating_sub(6)..].iter().map(|r| r.status()).collect::<Vec<_>>().join(",")
    }

    /// The journal's *Rolls* page on its parchment (`r`: the sheet): the roll log as ruled lines,
    /// newest at the bottom, scrolled with the journal's log scroll; failures in red ink.
    pub(super) fn draw_roll_log(&self, r: Rect, scroll: usize, inks: Inks) -> usize {
        let log = &self.world.dice.rolls;
        let ink = |a: f32| Color::new(inks.ink.r, inks.ink.g, inks.ink.b, inks.ink.a * a);
        let x = r.x + 38.0;
        let right = r.right() - 34.0;
        if log.is_empty() {
            let t = crate::lang::tr_ui("No rolls yet. Ability checks, saving throws and dice rolls are kept here.");
            for (k, line) in super::text::wrap(&t, 20.0, right - x).iter().enumerate() {
                draw_plain(line, x, r.y + 110.0 + k as f32 * 26.0, 20.0, ink(0.85));
            }
            return 0;
        }
        let (head, top, bottom) = (r.y + 96.0, r.y + 104.0, r.bottom() - 48.0);
        let rows = (((bottom - top) / ROW).floor() as usize).max(1);
        let max_scroll = log.len().saturating_sub(rows);
        let scroll = scroll.min(max_scroll);
        let end = log.len() - scroll;
        let start = end.saturating_sub(rows);
        let w = right - x;
        let cols = [x, x + w * 0.40, x + w * 0.62, x + w * 0.72, x + w * 0.80];
        for (k, h) in ["Roll", "Dice", "Total", "DC", "Result"].iter().enumerate() {
            draw_text(h, cols[k], head, 15.0, ink(0.75));
        }
        let rule = |y: f32, width: f32, a: f32| draw_line(x - 4.0, y.round() + 0.5, right, y.round() + 0.5, width, ink(a));
        rule(top - 1.0, 1.4, 1.0);
        for (row, rec) in log[start..end].iter().enumerate() {
            let y = top + 18.0 + row as f32 * ROW;
            let label = fit_plain(&roll_label(rec), 17.0, cols[1] - cols[0] - 12.0);
            let failed = rec.success == Some(false);
            let col = if failed { inks.red } else { inks.ink };
            draw_plain(&label, cols[0], y, 17.0, col);
            let dice = if rec.modifier != 0 { format!("{} {}", rec.dice, abilities::signed(rec.modifier)) } else { rec.dice.clone() };
            draw_plain(&fit_plain(&dice, 16.0, cols[2] - cols[1] - 10.0), cols[1], y, 16.0, ink(0.8));
            draw_plain(&rec.total.to_string(), cols[2], y, 17.0, inks.ink);
            if let Some(ok) = rec.success {
                draw_plain(&rec.dc.to_string(), cols[3], y, 16.0, ink(0.8));
                let word = match (ok, rec.natural) {
                    (true, 20) => "natural 20",
                    (false, 1) => "natural 1",
                    (true, _) => "success",
                    (false, _) => "failure",
                };
                let word = crate::lang::tr_ui(word);
                draw_plain(&fit_plain(&word, 16.0, right - cols[4]), cols[4], y, 16.0, col);
                if rec.natural == 20 || rec.natural == 1 {
                    // (A natural 20 or 1 underlined.)
                    let ww = measure_plain(&word, 16.0).width.min(right - cols[4]);
                    draw_line(cols[4], y + 3.5, cols[4] + ww, y + 3.5, 0.8, col);
                }
            }
            rule(top + (row + 1) as f32 * ROW, 0.6, 0.3);
        }
        max_scroll
    }
}
