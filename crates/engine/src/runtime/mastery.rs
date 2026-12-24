//! Weapon mastery outside the fight's rules (SRD 5.2.1, *Weapon Mastery*): which kinds of weapons a
//! character's mastery covers, the hero's choices and their changes after a long rest, the list
//! where they are made (the character sheet's M), autoplay's `mastery` and the `masteries=` field.
//! What a property does in a fight is `turns/mastery.rs`.
//!
//! A kind of weapon is an item's SRD name (`longsword`: a +1 longsword is one too), else its id.
//! The hero chooses kinds up to the number the feature gives; places not chosen follow the weapons
//! in hand, and a party member's always do (it uses the mastery of what it holds).

use super::actionbar::{BarPick, BarRow};
use super::turns::Who;
use super::Game;
use crate::defs::{EquipSlot, ItemDef, Mastery};

/// The kind of weapon an item is: its SRD name, else its id.
pub(super) fn weapon_kind(d: &ItemDef) -> &str {
    if d.srd.is_empty() { &d.id } else { &d.srd }
}

/// What the act ids of the mastery list's rows start with.
const ACT: &str = "mastery:";

impl Game {
    /// `who`'s Weapon Mastery: (kinds, melee only, changes after a long rest); None without it.
    pub(super) fn mastery_feature(&self, who: Who) -> Option<(u32, bool, u32)> {
        self.who_traits(who).and_then(|t| t.mastery()).filter(|m| m.0 > 0)
    }

    /// Whether `who` may choose this kind of weapon for its mastery: a simple or martial weapon with
    /// a mastery property, melee for a barbarian's, one it is proficient with.
    fn mastery_allowed(&self, who: Who, d: &ItemDef, melee: bool) -> bool {
        let Some(w) = &d.weapon else { return false };
        if w.category.is_none() || w.mastery.is_none() || (melee && w.ranged.is_some()) {
            return false;
        }
        match who {
            Who::Player => crate::srd::equipment::weapon_proficient(|p| self.world.is_proficient(p), w, &d.srd),
            // (A party member: its stat block's proficiencies; none listed = every weapon it holds.)
            Who::Npc(_) => self.who_block(who).is_none_or(|b| {
                b.proficiencies.is_empty() || crate::srd::equipment::weapon_proficient(|p| b.proficiencies.iter().any(|x| crate::srd::abilities::proficiency_id(x) == p), w, &d.srd)
            }),
        }
    }

    /// The items in `who`'s hands (right, left).
    fn held_items(&self, who: Who) -> Vec<&ItemDef> {
        let ids: Vec<String> = match who {
            Who::Player => [EquipSlot::Weapon, EquipSlot::Offhand].into_iter().filter_map(|s| self.world.hero.equipment.item(s).map(str::to_string)).collect(),
            Who::Npc(_) => {
                let right = self.who_index(who).and_then(|i| self.loaded.entities[i].equipment.item(EquipSlot::Weapon).map(str::to_string));
                right.into_iter().chain(self.offhand_item(who)).collect()
            }
        };
        ids.iter().filter_map(|id| self.project.db.item(id)).collect()
    }

    /// The kinds `who` chose (the hero's, at most as many as it may) and those its free places take
    /// from the weapons in hand: (chosen, in hand).
    pub(super) fn mastery_kinds(&self, who: Who) -> (Vec<String>, Vec<String>) {
        let Some((count, melee, _)) = self.mastery_feature(who) else { return (Vec::new(), Vec::new()) };
        let chosen: Vec<String> = if who == Who::Player { self.world.masteries.iter().take(count as usize).cloned().collect() } else { Vec::new() };
        let mut held = Vec::new();
        for d in self.held_items(who) {
            let kind = weapon_kind(d).to_string();
            if chosen.len() + held.len() < count as usize && !chosen.contains(&kind) && !held.contains(&kind) && self.mastery_allowed(who, d, melee) {
                held.push(kind);
            }
        }
        (chosen, held)
    }

    /// The mastery property `who` uses with item `item` (a weapon it attacks with): the weapon's own
    /// when its Weapon Mastery covers the kind (Tactical Master: the hero's choice of Push, Sap or
    /// Slow instead), else none. Monsters have none.
    pub(super) fn mastery_for(&self, who: Who, item: &str) -> Option<Mastery> {
        let d = self.project.db.item(item)?;
        let own = d.weapon.as_ref()?.mastery?;
        let (chosen, held) = self.mastery_kinds(who);
        let kind = weapon_kind(d);
        if !chosen.iter().chain(&held).any(|k| k == kind) {
            return None;
        }
        let tactical = self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::TacticalMaster));
        Some(match self.tactical_of(who) {
            Some(m @ (Mastery::Push | Mastery::Sap | Mastery::Slow)) if tactical => m,
            _ => own,
        })
    }

    /// Tactical Master's choice of `who`: the hero's, a party member's own (0.44; `CharacterState::tactical_mastery`).
    pub(super) fn tactical_of(&self, who: Who) -> Option<Mastery> {
        match who {
            Who::Player => self.world.hero.tactical_mastery,
            Who::Npc(uid) => self.member_save_index(uid).and_then(|k| self.world.companions[k].sheet.tactical_mastery),
        }
    }

    /// Sets Tactical Master's choice of `who` (the hero's, a party member's).
    pub(super) fn set_tactical(&mut self, who: Who, m: Option<Mastery>) {
        match who {
            Who::Player => self.world.hero.tactical_mastery = m,
            Who::Npc(uid) => {
                if let Some(k) = self.member_save_index(uid) {
                    self.world.companions[k].sheet.tactical_mastery = m;
                }
            }
        }
    }

    /// The next of Tactical Master's choices after `m`: Push, Sap, Slow, then the weapon's own again.
    pub(super) fn next_tactical(m: Option<Mastery>) -> Option<Mastery> {
        match m {
            None => Some(Mastery::Push),
            Some(Mastery::Push) => Some(Mastery::Sap),
            Some(Mastery::Sap) => Some(Mastery::Slow),
            _ => None,
        }
    }

    /// The kinds of weapons the project has that the hero may choose: (kind, its name, its mastery),
    /// by name.
    fn mastery_choices(&self) -> Vec<(String, String, Mastery)> {
        let Some((_, melee, _)) = self.mastery_feature(Who::Player) else { return Vec::new() };
        let mut kinds: Vec<&str> = self.project.db.items.iter().filter(|d| d.weapon.as_ref().is_some_and(|w| w.mastery.is_some())).map(weapon_kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let mut out: Vec<(String, String, Mastery)> = kinds
            .into_iter()
            .filter_map(|kind| {
                // (The plain item names the kind: a longsword rather than a flame tongue.)
                let d = self.kind_item(kind)?;
                let m = d.weapon.as_ref()?.mastery?;
                self.mastery_allowed(Who::Player, d, melee).then(|| (kind.to_string(), crate::lang::tr(&d.name), m))
            })
            .collect();
        out.sort_by(|a, b| a.1.cmp(&b.1));
        out
    }

    /// The item that stands for a kind of weapon: a plain one named by the kind first.
    fn kind_item(&self, kind: &str) -> Option<&ItemDef> {
        self.project.db.items.iter().filter(|d| weapon_kind(d) == kind && d.weapon.is_some()).min_by_key(|d| (d.magic.is_some(), d.id != d.srd))
    }

    /// A kind's name and mastery as the list and the sheet say it: "Longsword (Sap)".
    fn kind_text(&self, kind: &str) -> String {
        match self.kind_item(kind) {
            Some(d) => format!("{} ({})", crate::lang::tr(&d.name), d.weapon.as_ref().and_then(|w| w.mastery).map_or(String::new(), mastery_name)),
            None => kind.to_string(),
        }
    }

    /// The line the sheet adds to the Weapon Mastery feature: what is chosen, what follows the
    /// hands, the changes left.
    pub(super) fn mastery_sheet_line(&self) -> Option<String> {
        let (count, ..) = self.mastery_feature(Who::Player)?;
        let (chosen, held) = self.mastery_kinds(Who::Player);
        let mut parts: Vec<String> = chosen.iter().map(|k| self.kind_text(k)).collect();
        parts.extend(held.iter().map(|k| format!("{} - {}", self.kind_text(k), crate::lang::tr_ui("in hand"))));
        let free = count as usize - chosen.len();
        let list = if parts.is_empty() { "-".to_string() } else { parts.join(", ") };
        let mut line = format!("{} {}/{count}: {list}.", crate::lang::tr_ui("Weapon masteries"), chosen.len());
        if free > 0 {
            line.push_str(&format!(" {}", crate::lang::tr_ui("Places not chosen follow the weapons in hand.")));
        }
        line.push_str(&format!(" {}", crate::lang::tr_ui("M: choose")));
        Some(line)
    }

    /// The hero's Weapon Mastery list (the sheet's M): the kinds to choose, Tactical Master's
    /// property first when the hero has it. False when the hero has no Weapon Mastery.
    pub(super) fn open_mastery_list(&mut self) -> bool {
        let Some((count, ..)) = self.mastery_feature(Who::Player) else { return false };
        let (chosen, held) = self.mastery_kinds(Who::Player);
        let full = chosen.len() >= count as usize;
        let mut rows = Vec::new();
        if self.who_traits(Who::Player).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::TacticalMaster)) {
            let now = self.world.hero.tactical_mastery.map_or_else(|| crate::lang::tr_ui("the weapon's own").into_owned(), mastery_name);
            rows.push(BarRow { label: crate::lang::tr_ui("Tactical Master").into_owned(), detail: now, why: None, pick: BarPick::Act(format!("{ACT}tactical")) });
        }
        for (kind, name, m) in self.mastery_choices() {
            let on = chosen.contains(&kind);
            let detail = if on {
                crate::lang::tr_ui("chosen").into_owned()
            } else if held.contains(&kind) {
                crate::lang::tr_ui("in hand").into_owned()
            } else {
                String::new()
            };
            let why = if on && self.world.mastery_changes == 0 {
                Some("Change after a long rest")
            } else if !on && full {
                Some("Give up a chosen one first")
            } else {
                None
            };
            rows.push(BarRow { label: format!("{name} ({})", mastery_name(m)), detail, why, pick: BarPick::Act(format!("{ACT}{kind}")) });
        }
        let title = format!("{} {}/{count}", crate::lang::tr_ui("Weapon masteries"), chosen.len());
        self.open_bar_list(crate::menus::BarEntry::Custom { label: title, function: String::new(), detail: String::new() }, rows);
        true
    }

    /// A row of the mastery list picked (`mastery:KIND`, `mastery:tactical`): the kind chosen or
    /// given up, or the next Tactical Master property; the list opens again on that row.
    pub(super) fn mastery_act(&mut self, act: &str) -> bool {
        let Some(what) = act.strip_prefix(ACT) else { return false };
        let result = if what == "tactical" {
            self.world.hero.tactical_mastery = Self::next_tactical(self.world.hero.tactical_mastery);
            Ok(())
        } else if self.world.masteries.iter().any(|k| k == what) {
            self.drop_mastery(what)
        } else {
            self.choose_mastery(what)
        };
        if let Err(why) = result {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
        if self.open_mastery_list() {
            let rows: Vec<BarPick> = self.bar.list.as_ref().map(|l| l.rows.iter().map(|r| r.pick.clone()).collect()).unwrap_or_default();
            if let (Some(k), Some(l)) = (rows.iter().position(|p| *p == BarPick::Act(act.to_string())), self.bar.list.as_mut()) {
                l.sel = k;
            }
        }
        true
    }

    /// The hero chooses a kind of weapon for its mastery (a free place).
    pub(super) fn choose_mastery(&mut self, kind: &str) -> Result<(), &'static str> {
        let (count, ..) = self.mastery_feature(Who::Player).ok_or("No Weapon Mastery")?;
        if !self.mastery_choices().iter().any(|c| c.0 == kind) {
            return Err("Not a weapon you can master");
        }
        if self.world.masteries.iter().any(|k| k == kind) {
            return Ok(());
        }
        if self.world.masteries.len() >= count as usize {
            return Err("Give up a chosen one first");
        }
        self.world.masteries.push(kind.to_string());
        Ok(())
    }

    /// The hero gives up a kind chosen: one of the changes a long rest allows.
    pub(super) fn drop_mastery(&mut self, kind: &str) -> Result<(), &'static str> {
        if !self.world.masteries.iter().any(|k| k == kind) {
            return Err("Not chosen");
        }
        if self.world.mastery_changes == 0 {
            return Err("Change after a long rest");
        }
        self.world.mastery_changes -= 1;
        self.world.masteries.retain(|k| k != kind);
        Ok(())
    }

    /// A long rest: the changes of the choices the feature allows (the barbarian's and the
    /// fighter's one, the others' all).
    pub(super) fn mastery_after_long_rest(&mut self) {
        // (Choices above the number, from a level lost or a class changed, go.)
        let (count, changes) = self.mastery_feature(Who::Player).map_or((0, 0), |m| (m.0, m.2));
        self.world.masteries.truncate(count as usize);
        self.world.mastery_changes = if changes == 0 { count } else { changes.min(count) };
    }

    /// Autoplay `mastery [choose KIND | drop KIND | open | tactical push|sap|slow|off]`: what
    /// happened, or the `masteries=` field.
    pub fn mastery_command(&mut self, args: &str) -> String {
        let mut it = args.split_whitespace();
        let (cmd, arg) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        let r = match cmd {
            "" => return self.masteries_status(),
            "choose" => self.choose_mastery(arg),
            "drop" => self.drop_mastery(arg),
            "open" => {
                self.close_window();
                if self.open_mastery_list() { Ok(()) } else { Err("No Weapon Mastery") }
            }
            // (In a fight, on a party member's turn: that member's choice.)
            "tactical" => match (arg, Mastery::parse(arg)) {
                ("off", _) => {
                    self.set_tactical(self.acting(), None);
                    Ok(())
                }
                (_, Some(m @ (Mastery::Push | Mastery::Sap | Mastery::Slow))) => {
                    self.set_tactical(self.acting(), Some(m));
                    Ok(())
                }
                _ => Err("Push, Sap or Slow"),
            },
            _ => Err("choose, drop, open or tactical"),
        };
        match r {
            Ok(()) => format!("ok {}", self.masteries_status()),
            Err(why) => why.to_string(),
        }
    }

    /// `masteries=` for status: the hero's kinds and their properties (`longsword:sap`; `+` = a free
    /// place taken by a weapon in hand), the number, the changes left, Tactical Master's choice:
    /// `longsword:sap,+dagger:nick/3:changes=1[:tactical=push]`; `-` without Weapon Mastery.
    pub(super) fn masteries_status(&self) -> String {
        let Some((count, ..)) = self.mastery_feature(Who::Player) else { return "-".into() };
        let (chosen, held) = self.mastery_kinds(Who::Player);
        let prop = |k: &str| self.kind_item(k).and_then(|d| d.weapon.as_ref()?.mastery).map_or("-".to_string(), |m| m.id());
        let mut parts: Vec<String> = chosen.iter().map(|k| format!("{k}:{}", prop(k))).collect();
        parts.extend(held.iter().map(|k| format!("+{k}:{}", prop(k))));
        let mut s = format!("{}/{count}:changes={}", parts.join(","), self.world.mastery_changes);
        if let Some(m) = self.world.hero.tactical_mastery {
            s.push_str(&format!(":tactical={}", m.id()));
        }
        s
    }
}

/// A mastery property's name in the player's language ("Slow (mastery)": the travel pace's Slow is
/// another word in some languages).
pub(super) fn mastery_name(m: Mastery) -> String {
    crate::lang::tr_ui_in(&format!("{} (mastery)", m.label()), m.label())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_the_srd_name_else_the_id() {
        let mut d = ItemDef { id: "flame-tongue".into(), srd: "longsword".into(), ..Default::default() };
        assert_eq!(weapon_kind(&d), "longsword");
        d.srd.clear();
        assert_eq!(weapon_kind(&d), "flame-tongue");
    }

    #[test]
    fn masteries_read_and_say_their_names() {
        for m in Mastery::ALL {
            assert_eq!(Mastery::parse(&m.id()), Some(m));
            assert_eq!(mastery_name(m), m.label());
        }
        assert_eq!(Mastery::parse("TOPPLE"), Some(Mastery::Topple));
        assert_eq!(Mastery::parse("smash"), None);
    }
}
