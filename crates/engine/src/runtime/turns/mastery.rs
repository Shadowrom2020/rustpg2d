//! Weapon mastery in a fight (SRD 5.2.1, *Mastery Properties*): what a weapon's property does
//! when its wielder's Weapon Mastery covers it (`AttackSpec::mastery`, set where the attack is
//! made: `runtime/mastery.rs` knows who may use which). Cleave, Push, Topple act on a hit; Graze
//! on a miss; Sap, Slow and Vex leave a mark that lasts to the wielder's next turn (Vex to its
//! end); Nick lets the off-hand's attack come without the bonus action. Each says so in the log.

use super::{AttackSpec, Who};
use crate::defs::Mastery;
use crate::runtime::Game;
use crate::srd::conditions::{self, Condition, ConditionSpec};

/// The marks the properties leave in a fight.
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct MasteryFx {
    /// Vex: (wielder, target, ends of the wielder's turns before it lapses).
    pub vexed: Vec<(Who, Who, u32)>,
    /// Sap: (target, wielder): the target's next attack roll before the wielder's next turn has
    /// disadvantage.
    pub sapped: Vec<(Who, Who)>,
    /// Slow: (target, wielder): 10 ft less speed until the wielder's next turn.
    pub slowed: Vec<(Who, Who)>,
}

/// `dice` ("1d8+3") with `delta` more on its modifier ("1d8+1" for -2; "1d8" for -3).
pub(super) fn dice_plus(dice: &str, delta: i32) -> String {
    let dice = dice.trim();
    // (The modifier: a sign after the dice's `d`.)
    let at = dice.char_indices().skip_while(|(_, c)| *c != 'd').find(|(_, c)| *c == '+' || *c == '-').map(|(i, _)| i);
    let (base, m) = match at {
        Some(i) => (&dice[..i], dice[i..].parse::<i32>().unwrap_or(0)),
        None if !dice.contains('d') => ("", dice.parse::<i32>().unwrap_or(0)),
        None => (dice, 0),
    };
    let m = m + delta;
    match (base.is_empty(), m) {
        (true, _) => m.max(0).to_string(),
        (false, 0) => base.to_string(),
        (false, m) => format!("{base}{m:+}"),
    }
}

impl Game {
    /// The start of `who`'s turn: the Sap and Slow it gave lapse.
    pub(super) fn mastery_turn_start(&mut self, who: Who) {
        if let Some(c) = &mut self.fight {
            c.mastery.sapped.retain(|(_, by)| *by != who);
            c.mastery.slowed.retain(|(_, by)| *by != who);
        }
    }

    /// The end of `who`'s turn: a Vex it gave lapses at the end of its next turn.
    pub(super) fn mastery_turn_end(&mut self, who: Who) {
        if let Some(c) = &mut self.fight {
            for v in c.mastery.vexed.iter_mut().filter(|v| v.0 == who) {
                v.2 = v.2.saturating_sub(1);
            }
            c.mastery.vexed.retain(|v| v.2 > 0);
        }
    }

    /// What the marks do to `who`'s attack roll on `target`, spent by it: (advantage from its Vex
    /// on the target, disadvantage from a Sap on it).
    pub(super) fn mastery_odds(&mut self, who: Who, target: Who) -> (bool, bool) {
        let Some(c) = &mut self.fight else { return (false, false) };
        let vex = c.mastery.vexed.iter().position(|v| v.0 == who && v.1 == target).map(|k| c.mastery.vexed.remove(k)).is_some();
        let sap = c.mastery.sapped.iter().position(|s| s.0 == who).map(|k| c.mastery.sapped.remove(k)).is_some();
        (vex, sap)
    }

    /// The feet Slow takes off `who`'s speed (10 however often it is hit).
    pub(super) fn mastery_slow_ft(&self, who: Who) -> u32 {
        if self.fight.as_ref().is_some_and(|c| c.mastery.slowed.iter().any(|s| s.0 == who)) { 10 } else { 0 }
    }

    /// A log line of a property acting: "Hero: Topple > Goblin: Prone".
    fn mastery_log(&mut self, who: Who, m: Mastery, rest: &str) {
        let line = format!("{}: {}{rest}", self.who_name(who), crate::runtime::mastery::mastery_name(m));
        self.fight_log(line);
    }

    /// A miss of `who`'s on `target` (Graze: the attack's ability modifier as damage of the
    /// weapon's type).
    pub(super) fn mastery_miss(&mut self, who: Who, target: Who, spec: &AttackSpec) {
        if spec.mastery != Some(Mastery::Graze) || spec.ability_mod <= 0 {
            return;
        }
        let n = spec.ability_mod;
        self.mastery_log(who, Mastery::Graze, &format!(" > {}: {n}", self.who_name(target)));
        self.combat_damage_parts(target, &[(n, spec.damage_type)], false, Some(who), spec.hit);
    }

    /// A hit of `who`'s on `target` that dealt `dealt` damage: the property of its weapon acts.
    pub(super) fn mastery_hit(&mut self, who: Who, target: Who, spec: &AttackSpec, dealt: i32) {
        let Some(m) = spec.mastery else { return };
        let standing = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| !f.out && !f.down);
        let tname = self.who_name(target);
        match m {
            Mastery::Cleave => self.cleave(who, target, spec),
            Mastery::Push if standing && self.who_size(target) <= crate::srd::Size::Large => {
                let before = self.who_tile(target);
                // (Up to 10 ft straight away: a tile at a time while the way is free.)
                // (Over a chasm's edge: the save against the chasm's own DC, Push has none.)
                if self.push_away(who, target, crate::runtime::chasms::Edge::Chasms) {
                    self.push_away(who, target, crate::runtime::chasms::Edge::Chasms);
                }
                let tiles = before.0.abs_diff(self.who_tile(target).0).max(before.1.abs_diff(self.who_tile(target).1));
                self.mastery_log(who, m, &format!(" > {tname}: {}", crate::lang::feet(tiles as f32 * 5.0)));
            }
            Mastery::Sap if standing => {
                if let Some(c) = &mut self.fight {
                    c.mastery.sapped.retain(|s| s.0 != target || s.1 != who);
                    c.mastery.sapped.push((target, who));
                }
                self.mastery_log(who, m, &format!(" > {tname}"));
            }
            Mastery::Slow if standing && dealt > 0 => {
                if let Some(c) = &mut self.fight {
                    c.mastery.slowed.retain(|s| s.0 != target || s.1 != who);
                    c.mastery.slowed.push((target, who));
                }
                self.mastery_log(who, m, &format!(" > {tname}: -{}", crate::lang::feet(10.0)));
            }
            Mastery::Topple if standing => {
                let dc = 8 + spec.ability_mod + self.who_prof(who);
                let saved = self.who_check(target, "con", dc, true).is_some_and(|r| r.success == Some(true));
                let result = if saved {
                    crate::lang::tr_ui("saved").into_owned()
                } else {
                    if let Some(l) = self.who_conditions_mut(target) {
                        conditions::apply(l, &ConditionSpec::new(Condition::Prone, 0.0));
                    }
                    crate::lang::tr_ui(Condition::Prone.name()).into_owned()
                };
                self.mastery_log(who, m, &format!(" > {tname} ({} {dc}): {result}", crate::lang::tr_ui("DC")));
            }
            Mastery::Vex if dealt > 0 => {
                // (Its next attack roll on the target before the end of its next turn: on its own turn
                // the end of this one doesn't count.)
                let own = self.fight.as_ref().is_some_and(|c| c.current().who == who);
                if let Some(c) = &mut self.fight {
                    c.mastery.vexed.retain(|v| v.0 != who || v.1 != target);
                    c.mastery.vexed.push((who, target, if own { 2 } else { 1 }));
                }
                self.mastery_log(who, m, &format!(" > {tname}"));
            }
            _ => {}
        }
    }

    /// Cleave: a melee hit lets `who` roll an attack on a second foe within 5 ft of the first and
    /// in its reach, its damage without the ability modifier (unless that is negative); once a turn.
    fn cleave(&mut self, who: Who, first: Who, spec: &AttackSpec) {
        if spec.ranged {
            return;
        }
        let Some(c) = &self.fight else { return };
        let Some(side) = c.fighter(who).map(|f| f.side) else { return };
        let second = c
            .order
            .iter()
            .filter(|f| f.side != side && !f.out && !f.down && f.who != first && f.who != who)
            .map(|f| f.who)
            .filter(|w| self.who_dist(first, *w) <= 1 && self.who_dist(who, *w) <= spec.reach.max(1))
            .min_by_key(|w| self.who_dist(who, *w));
        let Some(second) = second else { return };
        if !self.once(who, "cleave") {
            return;
        }
        let tname = self.who_name(second);
        self.mastery_log(who, Mastery::Cleave, &format!(" > {tname}"));
        let cut = AttackSpec { mastery: None, dice: dice_plus(&spec.dice, -spec.ability_mod.max(0)), ..spec.clone() };
        self.make_attack(who, second, &cut);
    }

    /// Whether `who`'s next off-hand attack may come with Nick (a weapon in either hand whose
    /// Nick it can use, not yet this turn): then it costs no bonus action.
    pub(super) fn nick_ready(&self, who: Who) -> bool {
        let Some(c) = &self.fight else { return false };
        if c.once.contains(&(who, "nick")) {
            return false;
        }
        let right = match who {
            Who::Player => self.world.hero.equipment.item(crate::defs::EquipSlot::Weapon).map(str::to_string),
            Who::Npc(_) => self.who_index(who).and_then(|i| self.loaded.entities[i].equipment.item(crate::defs::EquipSlot::Weapon).map(str::to_string)),
        };
        right.into_iter().chain(self.offhand_item(who)).any(|id| self.mastery_for(who, &id) == Some(Mastery::Nick))
    }

    /// The mastery and ability modifier of the attacks of a party member with a class, from the
    /// weapon in its right hand (monsters use none).
    pub(super) fn member_mastery(&self, who: Who, specs: &mut [AttackSpec]) {
        let Some(item) = self.who_index(who).and_then(|i| self.loaded.entities[i].equipment.item(crate::defs::EquipSlot::Weapon).map(str::to_string)) else { return };
        let Some(m) = self.mastery_for(who, &item) else { return };
        let Some(b) = self.who_block(who) else { return };
        for s in specs.iter_mut().filter(|s| !s.spell) {
            s.mastery = Some(m);
            s.ability_mod = b.abilities.modifier(s.ability.unwrap_or(crate::srd::Ability::Str));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dice_plus;

    #[test]
    fn a_modifier_comes_off_the_dice() {
        assert_eq!(dice_plus("1d8+3", -3), "1d8");
        assert_eq!(dice_plus("1d8+3", -2), "1d8+1");
        assert_eq!(dice_plus("2d6", -0), "2d6");
        assert_eq!(dice_plus("1d10-1", 0), "1d10-1");
        assert_eq!(dice_plus("1d12+5", -4), "1d12+1");
        assert_eq!(dice_plus("1d6", 2), "1d6+2");
        assert_eq!(dice_plus("4", -3), "1");
    }
}
