//! What the hero and a party member have alike (0.45, *A firm base*): the class and its levels, experience, spells and
//! slots, hit dice, conditions, contagions, the bag and what is worn… The hero's is [`crate::state::WorldState::hero`], a member's
//! [`crate::state::Companion::sheet`]; the running game asks for either with `Game::sheet(who)`.
//!
//! In a save it is one value of its own: `hero: (…)` of the world, `sheet: (…)` of a member's record.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::inventory::Inventory;
use crate::state::{Equipment, HeroShape};

/// The state of one of the party's characters that is the same kind for the hero and a member.
///
/// It is the only place these things stand, also while the member is on the map (`Game::sheet`; its hit points too:
/// `runtime/hitpoints.rs`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct CharacterState {
    /// What it carries: its bag's slots (the hero's inventory), as many as the project says and those of the backpack it
    /// wears.
    pub inventory: Inventory,
    /// What it wears and holds (not part of the bag's slots).
    pub equipment: Equipment,
    /// Its hit points (`None`: all of them), its own also in a beast's shape (Wild Shape, *Polymorph*); a member's in the shape
    /// a *Change shape* gave hit points of its own stay here, the shape's run on its entity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hp: Option<i32>,
    /// Its class (its subclass and choices): the first one, which has every level the classes taken later
    /// (`more_classes`) don't. `None`: the hero has none (a d10 hit die, no features), a member its definition's class at
    /// its level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The classes taken later (multiclassing, SRD 5.2.1), in the order taken, each with its level (`HeroClass::level`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more_classes: Vec<crate::classes::HeroClass>,
    /// The class the last level went to ("" = the first): the level-up window offers it first.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub levelled_class: String,
    /// Experience points gained in total (experience and levels).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub xp: u64,
    /// The level; 0 = 1 for the hero (see [`crate::state::WorldState::player_level`]), its definition's for a member.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    /// The hit points each level up gave (the hit die's roll; level 2 first; a missing entry = the die's average):
    /// `progression::max_hp` adds CON to them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hp_rolls: Vec<i32>,
    /// The hit dice spent since the last long rest by their sides (d10 -> 2).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_spent: BTreeMap<u32, u32>,
    /// Temporary hit points (SRD 5.2.1): lost before hit points, not added together (the higher counts), gone after a
    /// long rest.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub temp_hp: i32,
    /// Uses of the class resources spent since their rest (resource id -> uses: rages, ki, Lay on Hands' hit points;
    /// `relentless-rage` counts Relentless Rage's saves).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spent: BTreeMap<String, i32>,
    /// The spells it knows (spell ids): cantrips, a known caster's spells, a wizard's spellbook.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub spells: BTreeSet<String>,
    /// Spells prepared for the day (prepared casters and wizards).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
    /// The changes of prepared spells it may still make (a spell taken off the list): renewed by a long rest or a level
    /// gained as the class allows (SRD 5.2.1, *Changing Your Prepared Spells*).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub prepare_swaps: u32,
    /// Spell slots spent since their rest, by slot level (index 0 = level 1).
    #[serde(skip_serializing_if = "slots_unspent")]
    pub slots_spent: [u32; 9],
    /// Pact Magic slots spent since a rest, with the Spellcasting feature of another class too (its slots are then apart
    /// from `slots_spent` and come back after a short rest).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub pact_spent: u32,
    /// The spell concentrated on: (its effects' source, `spell@player` or `spell@uid`; seconds left).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concentration: Option<(String, f32)>,
    /// The kinds of weapons it chose for Weapon Mastery (SRD 5.2.1; a kind is an item's SRD name, `longsword`, else its id);
    /// places not chosen follow the weapons in hand.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masteries: Vec<String>,
    /// The changes of those choices it may still make (a kind given up): renewed by a long rest.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub mastery_changes: u32,
    /// Tactical Master: the property the attacks use instead of their weapon's mastery (Push, Sap or Slow; `None` = the
    /// weapon's own).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tactical_mastery: Option<crate::defs::Mastery>,
    /// It holds Heroic Inspiration (SRD 5.2.1: one at a time; spent to reroll a failed d20 test).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inspiration: bool,
    /// Heroic Inspiration is to be spent on the next failed d20 test (always so with the option *Auto*; with *Keep it*
    /// only once the player armed it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inspiration_armed: bool,
    /// The beast shape it is in (Wild Shape; the hero's Polymorph), `None` in its own. A member's `abilities` there are
    /// its own INT, WIS and CHA kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<HeroShape>,
    /// The magic items it is attuned to (item ids, at most three).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attuned: Vec<String>,
    /// Its conditions (poisoned, prone, exhaustion…) and ongoing damage or healing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::srd::ActiveCondition>,
    /// The poison on its weapon or ammunition (one dose; Basic Poison on ammunition: three).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coating: Option<crate::srd::poisons::Coating>,
    /// The magical contagions it caught (incubating or sick; the field keeps the older word).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diseases: Vec<crate::diseases::ActiveDisease>,
    /// Contagions it can't catch again until then (id: game hours; Cackle Fever's year).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub immune_until: BTreeMap<String, f64>,
    /// Food, water and the march of the day (the survival rules; untouched while they are off).
    #[serde(skip_serializing_if = "is_default_survival")]
    pub survival: crate::srd::survival::Survival,
}

/// The hero's uid: beyond every uid of placed things (counted up from 1) and of what the game makes (`COMPANION_UID_BASE`,
/// `SPAWN_UID_BASE`…). In no map and no save, and no script sees it: they say `player`.
pub const HERO_UID: u32 = u32::MAX;

/// Somebody: the hero, a party member, anyone else on the map, by runtime uid (`Game::body(who)`, `Game::sheet(who)`…).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Who(u32);

impl Who {
    /// The hero.
    pub const HERO: Who = Who(HERO_UID);

    /// Whoever has the runtime uid `uid`.
    pub fn of(uid: u32) -> Who {
        Who(uid)
    }

    pub fn is_hero(self) -> bool {
        self == Who::HERO
    }

    /// The runtime uid of anyone but the hero: for the rules in which the hero really differs, and for what keeps `None`
    /// as the hero (events, saves).
    pub fn npc(self) -> Option<u32> {
        (!self.is_hero()).then_some(self.0)
    }

    /// The runtime uid ([`HERO_UID`] for the hero).
    pub fn uid(self) -> u32 {
        self.0
    }
}

impl CharacterState {
    /// Its first stack of `item`: worn first, then the bag.
    pub fn stack_of(&self, item: &str) -> Option<&crate::inventory::ItemStack> {
        self.equipment.stacks().find(|s| s.item == item).or_else(|| self.inventory.slots.iter().flatten().find(|s| s.item == item))
    }

    /// [`CharacterState::stack_of`], to change it.
    pub fn stack_of_mut(&mut self, item: &str) -> Option<&mut crate::inventory::ItemStack> {
        if self.equipment.stacks().any(|s| s.item == item) {
            return self.equipment.stacks_mut().find(|s| s.item == item);
        }
        self.inventory.slots.iter_mut().flatten().find(|s| s.item == item)
    }

    /// Takes up to `count` of `item` from the bag, then from what is worn; how many were taken.
    pub fn take(&mut self, item: &str, count: u32) -> u32 {
        let mut taken = self.inventory.remove(item, count);
        for slot in crate::defs::EquipSlot::ALL {
            if taken == count {
                break;
            }
            let s = self.equipment.slot_mut(slot);
            if let Some(st) = s.as_mut().filter(|st| st.item == item) {
                let n = (count - taken).min(st.count);
                st.count -= n;
                taken += n;
                if st.count == 0 {
                    *s = None;
                }
            }
        }
        taken
    }
}

fn slots_unspent(s: &[u32; 9]) -> bool {
    s.iter().all(|n| *n == 0)
}

fn is_default_survival(s: &crate::srd::survival::Survival) -> bool {
    *s == crate::srd::survival::Survival::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srd::{conditions, Condition, ConditionSpec};
    use crate::state::{Companion, WorldState};

    /// Every field set (written out one by one: a new field must be put here).
    fn full() -> CharacterState {
        let hero_class = |id: &str| crate::classes::HeroClass { class: id.into(), ..Default::default() };
        let mut effects = Vec::new();
        conditions::apply(&mut effects, &ConditionSpec::new(Condition::Poisoned, 30.0));
        CharacterState {
            inventory: Inventory::with_stacks(3, &[crate::inventory::ItemStack { spent: 2, ..crate::inventory::ItemStack::new("wand", 1) }], Default::default()),
            equipment: Equipment { weapon: Some(crate::inventory::ItemStack::new("dagger", 1)), ..Default::default() },
            hp: Some(17),
            class: Some(hero_class("wizard")),
            more_classes: vec![crate::classes::HeroClass { level: 2, ..hero_class("cleric") }],
            levelled_class: "cleric".into(),
            xp: 6500,
            level: 5,
            hp_rolls: vec![4, 5, 5, 6],
            hit_dice_spent: BTreeMap::from([(6, 1), (8, 2)]),
            temp_hp: 7,
            spent: BTreeMap::from([("arcane-recovery".into(), 1)]),
            spells: BTreeSet::from(["light".into(), "shield".into()]),
            prepared: vec!["shield".into()],
            prepare_swaps: 1,
            slots_spent: [1, 2, 0, 0, 0, 0, 0, 0, 0],
            pact_spent: 1,
            concentration: Some(("blur@player".into(), 42.5)),
            masteries: vec!["longsword".into()],
            mastery_changes: 2,
            inspiration: true,
            tactical_mastery: Some(crate::defs::Mastery::Sap),
            inspiration_armed: true,
            shape: Some(HeroShape { form: "wolf".into(), source: "polymorph@player".into(), on_temp_hp: true, ..Default::default() }),
            attuned: vec!["ring-of-protection".into()],
            effects,
            coating: Some(crate::srd::poisons::Coating { poison: "poison-basic-vial".into(), on: "dagger".into(), left: Some(60.0), more: 0 }),
            diseases: vec![crate::diseases::ActiveDisease { id: "sight-rot".into(), dc: 15, sick: true, hp_lost: 2, ..Default::default() }],
            immune_until: BTreeMap::from([("cackle-fever".into(), 99.5)]),
            survival: crate::srd::survival::Survival { food: 0.5, day: Some(3), ..Default::default() },
        }
    }

    /// The hero's and a member's are one value each in a save (`hero: (…)`, `sheet: (…)`), nothing of them beside it, and
    /// read back the same; the save written again is the same.
    #[test]
    fn a_save_keeps_its_layout() {
        let mut w = WorldState { hero: full(), place: crate::state::Place { map: "village".into(), ..Default::default() }, ..Default::default() };
        w.party.members.push(Companion { map: "village".into(), uid: 7, name: "fen".into(), sheet: full(), ..Default::default() });
        w.party.dead.push(crate::state::DeadMember { member: w.party.members[0].clone(), def: "party_wizard".into(), ..Default::default() });
        let text = w.to_ron().unwrap();
        assert!(text.contains("\n    hero: (\n") && text.contains("\n                sheet: (\n"), "{text}");
        let fields = ["inventory:", "equipment:", "hp: Some(17)", "class: Some", "more_classes:", "levelled_class:", "xp: 6500", "level: 5", "hp_rolls:", "hit_dice_spent:", "temp_hp: 7", "spent:", "spells:", "prepared:", "prepare_swaps: 1", "slots_spent:", "pact_spent:", "concentration:", "masteries:", "mastery_changes: 2", "tactical_mastery:", "inspiration: true", "inspiration_armed:", "shape:", "attuned:", "effects:", "coating:", "diseases:", "immune_until:", "survival:"];
        for f in fields {
            assert!(text.contains(&format!("\n        {f}")) && !text.contains(&format!("\n    {f}")), "the hero's {f} in `hero`: {text}");
            assert!(text.contains(&format!("\n                    {f}")) && !text.contains(&format!("\n                {f}")), "the member's {f} in `sheet`: {text}");
        }
        let back = WorldState::from_ron(&text).unwrap();
        assert_eq!((&back.hero, &back.party.members, &back.party.dead), (&w.hero, &w.party.members, &w.party.dead));
        assert_eq!(back.to_ron().unwrap(), text);
        // (On one line too, as `ron::to_string` writes.)
        let short: WorldState = ron::from_str(&ron::to_string(&w).unwrap()).unwrap();
        assert_eq!((short.hero, short.party.members), (w.hero, w.party.members));
    }
}
