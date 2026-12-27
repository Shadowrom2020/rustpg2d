//! The SRD 5.2.1's *Curses*: a curse is a lasting boon-or-bane entry (`Buff::Curse`, named) on the
//! hero or a character that lasts its time or until magic ends it (a *Cure* part with *Curse*:
//! Remove Curse, Greater Restoration). A cursed magic item curses whoever attunes to it, and that
//! attunement can't be ended while the curse holds (*Cursed Items*); ending the curse also ends the
//! attunement. A spell that is a curse (Hex, Bestow Curse) or a creature's (a lamia's touch) marks what
//! it gives with one (`CurseDoes::with_it`): it all ends together. What a curse does beyond that is
//! content (events, scripts: `curse()`, `remove_curse()`, `has_curse()`).

use super::who::Who;
use super::Game;
use crate::srd::conditions::{self, Buff};

/// The source of a curse's entry: `curse:` and its name (so several curses stand side by side).
const SOURCE: &str = "curse:";

impl Game {
    /// Curses `who` with curse `name` for `seconds` (0 = until magic ends it).
    pub(super) fn curse(&mut self, who: Who, name: &str, seconds: f32) {
        let shown = self.curse_name(name);
        let Some(l) = self.who_conditions_mut(who) else { return };
        conditions::apply_buff(l, Buff::Curse { name: name.to_string(), does: Default::default() }, seconds, &format!("{SOURCE}{name}"));
        if self.sheet(who).is_some() {
            // (The name last: `said_of` puts a member's into the first place.)
            self.ui.toast(self.said_of(who, "You are cursed: {}.", "{} is cursed: {}.").replacen("{}", &shown, 1));
        }
    }

    /// Ends every curse on `who` (and its attunement to cursed items): how many ended.
    pub(super) fn lift_curses(&mut self, who: Who) -> usize {
        let tag = self.who_tag(who);
        let Some(l) = self.who_conditions_mut(who) else { return 0 };
        // (What a spell or an action gave with its curse: Hex, a lamia's Corrupting Touch.)
        let with_it: Vec<String> = l.iter().filter(|a| matches!(&a.buff, Some(Buff::Curse { does, .. }) if does.with_it)).map(|a| a.source.clone()).collect();
        let before = l.iter().filter(|a| matches!(a.buff, Some(Buff::Curse { .. }))).count();
        l.retain(|a| !matches!(a.buff, Some(Buff::Curse { .. })) && !with_it.contains(&a.source));
        for source in &with_it {
            self.curse_ends(source, &tag);
        }
        let n = before;
        for item in self.attuned_of(who).iter().filter(|a| self.item_is_cursed(a)).cloned().collect::<Vec<_>>() {
            self.end_attunement(who, &item);
        }
        if n > 0 && self.sheet(who).is_some() {
            self.ui.toast(self.said_of(who, "The curse is lifted.", "The curse on {} is lifted."));
        }
        n
    }

    /// The curse of `source` (`hex@player`) on the one of tag `tag` is over: its caster's extra damage against that one too, and
    /// the caster's concentration when nobody else bears it.
    fn curse_ends(&mut self, source: &str, tag: &str) {
        let Some(by) = conditions::caster_tag(source).and_then(|t| self.who_of_tag(t)) else { return };
        if let Some(l) = self.who_conditions_mut(by) {
            l.retain(|a| a.source != source || !matches!(&a.buff, Some(Buff::HitDamage { mark, .. }) if mark == tag));
        }
        self.unborne(source);
    }

    /// The curses on `who`, by name.
    pub(super) fn curses_of(&self, who: Who) -> Vec<String> {
        conditions::buffs(self.who_conditions(who))
            .filter_map(|b| match b {
                Buff::Curse { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Whether item `item` bears a curse.
    fn item_is_cursed(&self, item: &str) -> bool {
        self.project.db.item(item).and_then(|d| d.magic.as_ref()).is_some_and(|m| m.cursed)
    }

    /// `who` is attuned to cursed item `item` and its curse holds them to it.
    pub(super) fn cursed_item_holds(&self, who: Who, item: &str) -> bool {
        self.item_is_cursed(item) && self.curses_of(who).iter().any(|c| c == item)
    }

    /// A curse's name as shown: a cursed item's name, else the name itself (translated).
    pub(super) fn curse_name(&self, name: &str) -> String {
        match self.project.db.item(name) {
            Some(d) => crate::lang::tr(&d.name),
            None => crate::lang::tr(name),
        }
    }

    /// `curse(target, name, seconds)`, `remove_curse(target)`: `target` is "player", "self" (the
    /// trigger's owner) or a character's name on this map.
    pub(super) fn curse_named(&mut self, target: &str, owner: Option<u32>, name: Option<(&str, f32)>) {
        let who = self.who_named(target, owner);
        let Some(who) = who else {
            crate::say!(Events, "curse: no character '{target}' on this map");
            return;
        };
        match name {
            Some((n, secs)) => self.curse(who, n, secs),
            None => {
                self.lift_curses(who);
            }
        }
    }

    /// `curses=` for status: the hero's curses by name, `-` for none.
    pub(super) fn curses_status(&self) -> String {
        let c = self.curses_of(Who::HERO);
        if c.is_empty() {
            "-".into()
        } else {
            c.join(",")
        }
    }
}
