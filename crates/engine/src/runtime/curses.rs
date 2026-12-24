//! The SRD 5.2.1's *Curses*: a curse is a lasting boon-or-bane entry (`Buff::Curse`, named) on the
//! hero or a character that lasts its time or until magic ends it (a *Cure* part with *Curse*:
//! Remove Curse, Greater Restoration). A cursed magic item curses whoever attunes to it, and that
//! attunement can't be ended while the curse holds (*Cursed Items*); ending the curse also ends the
//! attunement. What a curse does beyond that is content (events, scripts: `curse()`,
//! `remove_curse()`, `has_curse()`).

use super::turns::Who;
use super::Game;
use crate::srd::conditions::{self, Buff};

/// The source of a curse's entry: `curse:` and its name (so several curses stand side by side).
const SOURCE: &str = "curse:";

impl Game {
    /// Curses `who` with curse `name` for `seconds` (0 = until magic ends it).
    pub(super) fn curse(&mut self, who: Who, name: &str, seconds: f32) {
        let shown = self.curse_name(name);
        let Some(l) = self.who_conditions_mut(who) else { return };
        conditions::apply_buff(l, Buff::Curse { name: name.to_string() }, seconds, &format!("{SOURCE}{name}"));
        if who == Who::Player {
            self.ui.toast(crate::lang::tr_ui("You are cursed: {}.").replacen("{}", &shown, 1));
        }
    }

    /// Ends every curse on `who` (and the hero's attunement to cursed items): how many ended.
    pub(super) fn lift_curses(&mut self, who: Who) -> usize {
        let Some(l) = self.who_conditions_mut(who) else { return 0 };
        let before = l.len();
        l.retain(|a| !matches!(a.buff, Some(Buff::Curse { .. })));
        let n = before - l.len();
        if who == Who::Player {
            let cursed: Vec<String> = self.world.hero.attuned.iter().filter(|a| self.item_is_cursed(a)).cloned().collect();
            for item in &cursed {
                self.end_attunement(item);
            }
            if n > 0 {
                self.ui.toast(crate::lang::tr_ui("The curse is lifted.").into_owned());
            }
        }
        n
    }

    /// The curses on `who`, by name.
    pub(super) fn curses_of(&self, who: Who) -> Vec<String> {
        conditions::buffs(self.who_conditions(who))
            .filter_map(|b| match b {
                Buff::Curse { name } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Whether the hero has curse `name` ("" = any curse).
    pub(super) fn has_curse(&self, name: &str) -> bool {
        self.curses_of(Who::Player).iter().any(|c| name.is_empty() || c == name)
    }

    /// Whether item `item` bears a curse.
    fn item_is_cursed(&self, item: &str) -> bool {
        self.project.db.item(item).and_then(|d| d.magic.as_ref()).is_some_and(|m| m.cursed)
    }

    /// The hero is attuned to cursed item `item` and its curse holds them to it.
    pub(super) fn cursed_item_holds(&self, item: &str) -> bool {
        self.item_is_cursed(item) && self.has_curse(item)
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
        let who = if target == "player" { Some(Who::Player) } else { self.entity_index(target, owner).map(|i| Who::Npc(self.loaded.entities[i].uid)) };
        let Some(who) = who else {
            eprintln!("[events] curse: no character '{target}' on this map");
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
        let c = self.curses_of(Who::Player);
        if c.is_empty() {
            "-".into()
        } else {
            c.join(",")
        }
    }
}
