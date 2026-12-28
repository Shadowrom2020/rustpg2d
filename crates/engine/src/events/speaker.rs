//! Whoever speaks (0.44): an event a party member set off (it talked, used or opened something, walked into a zone;
//! `ActionCtx::member`) reads that member, not the hero. [`Speaker`] is what the conditions and the scripts read about
//! it: which member it is, and beside that only what has to be worked out with the project's definitions. What stands on
//! the member's own sheet (its bag, gear, conditions, contagions, attunements) is read there ([`Speaker::sheet`]), in the
//! world the condition or the script has at hand.
//!
//! It holds no reference to the sheet: the scripts' functions live as long as the script host (Rhai wants them `'static`)
//! and a script *owns* the world while it runs (`ScriptHost::call_inner` takes it out of the game, so that a flag it sets
//! is set for its next line), so nothing may borrow from the world across the call. The member's place in
//! `WorldState.party.members` stands for the reference: nobody joins or leaves while a condition is asked or a script runs
//! (`join_party()` and the like are queued).

use super::Cond;
use crate::character::CharacterState;
use crate::state::{Leading, WorldState};

/// The party member who set an event off, as its conditions and scripts read it.
#[derive(Clone, Debug, Default)]
pub struct Speaker {
    /// Its place in `WorldState.party.members` (None: a summoned creature, which has no sheet).
    pub member: Option<usize>,
    /// Its name as scripts address it (`speaker()`, as `walking()` and `leader()` name it).
    pub name: String,
    /// Its name as players read it (`{speaker}`).
    pub shown: String,
    /// The spells it can cast that its sheet doesn't list: prepared by its class (or the first ones when it chose none), the
    /// cantrips of its features.
    pub spells: Vec<String>,
    /// Its character level and its classes with their levels (the first class first).
    pub level: u32,
    pub classes: Vec<(crate::classes::HeroClass, u32)>,
    /// The feats it took.
    pub feats: Vec<String>,
    /// Its class features and racial traits, by id.
    pub features: Vec<String>,
    /// Its alignment (its stat block's).
    pub alignment: crate::alignment::Alignment,
    /// Its hit points (a beast's own ones in a shape with them) and their most.
    pub hp: i32,
    pub max_hp: i32,
    /// Its hit dice left.
    pub hit_dice: u32,
    /// Its sex (its definition's, else by its look: `Database::character_sex`).
    pub sex: crate::state::Sex,
    /// Its race and the race that one belongs to ("" = none).
    pub race: String,
    pub race_parent: String,
    /// Its scores, proficiencies and level, its gear counted: what its checks roll with ([`Speaker::lead`]).
    pub block: crate::srd::StatBlock,
    /// What an item's `attune_by` asks of it.
    pub attuner: crate::srd::magic_items::Attuner,
    /// What the running script gave it and took from it (item, how many): the game does it after the script, with the *Give
    /// item* and *Take item* the script queued ([`Speaker::count`] counts it already).
    pub queued: Vec<(String, i64)>,
}

impl Speaker {
    /// Its own sheet (None: a summoned creature).
    pub fn sheet<'a>(&self, world: &'a WorldState) -> Option<&'a CharacterState> {
        world.party.members.get(self.member?).map(|c| &c.sheet)
    }

    /// Its conditions.
    pub fn effects<'a>(&self, world: &'a WorldState) -> &'a [crate::srd::ActiveCondition] {
        self.sheet(world).map_or(&[], |s| &s.effects)
    }

    /// What its checks roll with: its stat block, its conditions as they are now, its name in the roll log.
    pub fn lead(&self, world: &WorldState) -> Leading {
        Leading { name: self.shown.clone(), block: self.block.clone(), effects: self.effects(world).to_vec() }
    }

    /// How many of `item` it carries, worn or in its bag (coins: the party's one purse, which `world` holds).
    pub fn count(&self, item: &str, world: &WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.item_count(item);
        }
        let queued: i64 = self.queued.iter().filter(|q| q.0 == item).map(|q| q.1).sum();
        let has = self.sheet(world).map_or(0, |s| s.inventory.count(item) + s.equipment.count(item));
        (has as i64 + queued).max(0) as u32
    }

    /// Whether it knows (or has prepared) the spell.
    pub fn knows(&self, spell: &str, world: &WorldState) -> bool {
        self.sheet(world).is_some_and(|s| s.spells.contains(spell)) || self.spells.iter().any(|s| s == spell)
    }

    /// Whether it is attuned to the magic item.
    pub fn attuned(&self, item: &str, world: &WorldState) -> bool {
        self.sheet(world).is_some_and(|s| s.attuned.iter().any(|a| a == item))
    }

    /// Whether it has the magical contagion, incubating or sick ("" = any).
    pub fn has_disease(&self, id: &str, world: &WorldState) -> bool {
        self.sheet(world).is_some_and(|s| s.diseases.iter().any(|d| id.is_empty() || d.id == id))
    }

    /// Its level in a class (or subclass), 0 when it has none of it.
    pub fn class_level(&self, class: &str) -> u32 {
        self.classes.iter().find(|(c, _)| c.class == class || (!c.subclass.is_empty() && c.subclass == class)).map_or(0, |c| c.1)
    }

    /// Puts `count` of `item` into its bag as a script's `give_item` does (the game does it with the *Give item* the script
    /// queues): coins into the party's purse (`world`). Returns how many don't fit.
    pub fn give(&mut self, item: &str, count: u32, world: &mut WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.give_item(item, count);
        }
        // (Its bag as it will be: with what the script already gave and took.)
        let Some(mut bag) = self.sheet(world).map(|s| s.inventory.clone()) else { return count };
        for (id, n) in &self.queued {
            if *n > 0 {
                bag.add(id, *n as u32);
            } else {
                bag.remove(id, n.unsigned_abs() as u32);
            }
        }
        let lost = bag.add(item, count);
        self.queued.push((item.to_string(), (count - lost) as i64));
        lost
    }

    /// Takes up to `count` of `item` from what it carries, as a script's `take_item` does. Returns how many are taken.
    pub fn take(&mut self, item: &str, count: u32, world: &mut WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.take_item(item, count);
        }
        let n = self.count(item, world).min(count);
        self.queued.push((item.to_string(), -(n as i64)));
        n
    }

    /// A condition as it reads this member: `Some(holds)`, or `None` when it is the hero's or the party's whoever
    /// set the event off (flags, variables, quests, the purse, reputation, the time).
    pub fn condition(&self, cond: &Cond, world: &WorldState) -> Option<bool> {
        Some(match cond {
            Cond::PlayerSex { sex } => self.sex == *sex,
            Cond::HasDisease { disease } => self.has_disease(disease, world),
            Cond::HasItem { item, count } => self.count(item, world) >= *count,
            Cond::PlayerHp { op, value } => op.apply(self.hp as i64, *value),
            Cond::Skill { skill, op, level } => op.apply(WorldState::proficient_as(&self.lead(world), skill) as i64, *level),
            Cond::KnowsSpell { spell } => self.knows(spell, world),
            Cond::Level { op, value } => op.apply(self.level as i64, *value),
            Cond::HasEffect { kind } => crate::srd::conditions::has(self.effects(world), *kind),
            Cond::PlayerRace { race } => self.race == *race || (!race.is_empty() && self.race_parent == *race),
            Cond::Class { class, op, level } => {
                let found = self.classes.iter().find(|(c, _)| class.is_empty() || c.class == *class || (!c.subclass.is_empty() && c.subclass == *class));
                found.is_some_and(|(_, l)| op.apply(if class.is_empty() { self.level } else { *l } as i64, *level))
            }
            Cond::Attuned { item } => self.attuned(item, world),
            Cond::Passive { what, dc } => world.passive_as(&self.lead(world), what).is_some_and(|v| v >= *dc as i64),
            Cond::HasFeat { feat } => self.feats.iter().any(|f| f == feat),
            Cond::HasFeature { feature } => self.features.iter().any(|f| f == feature),
            Cond::Alignment { law, morality } => crate::alignment::matches(self.alignment, law, morality),
            // (A member worships no god of its own.)
            Cond::Worships { .. } => false,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{CmpOp, Condition};
    use crate::inventory::{Inventory, ItemStack};

    /// A member's conditions read its own bag, spells, class, alignment and hit points; the party's (a flag, the
    /// purse) stay the world's.
    #[test]
    fn a_member_is_read_as_itself() {
        let mut world = WorldState::default();
        world.give_item("torch", 1);
        let mut fen = crate::state::Companion { name: "Fenwick".into(), sheet: CharacterState { inventory: Inventory::new(4), ..Default::default() }, ..Default::default() };
        fen.sheet.inventory.add_stack(ItemStack::new("rope", 2));
        fen.sheet.spells.insert("shield".into());
        world.party.members.push(fen);
        let mut s = Speaker {
            member: Some(0),
            name: "Fenwick".into(),
            spells: vec!["light".into()],
            level: 3,
            classes: vec![(crate::classes::HeroClass { class: "wizard".into(), ..Default::default() }, 3)],
            alignment: crate::alignment::Alignment::NINE[0],
            hp: 9,
            ..Default::default()
        };
        let c = |s: &Speaker, cond: Cond, w: &WorldState| s.condition(&cond, w);
        assert_eq!(c(&s, Cond::HasItem { item: "rope".into(), count: 2 }, &world), Some(true));
        assert_eq!(c(&s, Cond::HasItem { item: "torch".into(), count: 1 }, &world), Some(false), "the hero's torch is not its");
        assert_eq!(c(&s, Cond::KnowsSpell { spell: "light".into() }, &world), Some(true));
        assert_eq!(c(&s, Cond::KnowsSpell { spell: "shield".into() }, &world), Some(true), "on its sheet");
        assert_eq!(c(&s, Cond::Attuned { item: "ring".into() }, &world), Some(false));
        world.party.members[0].sheet.attuned.push("ring".into());
        assert_eq!(c(&s, Cond::Attuned { item: "ring".into() }, &world), Some(true), "its sheet as it is now, not as it was");
        assert_eq!(c(&s, Cond::Class { class: "wizard".into(), op: CmpOp::Ge, level: 3 }, &world), Some(true));
        assert_eq!(c(&s, Cond::Class { class: "fighter".into(), op: CmpOp::Ge, level: 1 }, &world), Some(false));
        assert_eq!(c(&s, Cond::Level { op: CmpOp::Eq, value: 3 }, &world), Some(true));
        assert_eq!(c(&s, Cond::PlayerHp { op: CmpOp::Lt, value: 10 }, &world), Some(true));
        assert_eq!(c(&s, Cond::Worships { god: String::new() }, &world), Some(false));
        assert_eq!(c(&s, Cond::Flag { name: "x".into() }, &world), None, "a flag is the party's");
        assert!(Condition::new(Cond::HasItem { item: "torch".into(), count: 1 }).eval(&world, &mut |_| false));
        // A script's give and take: what fits into its bag; the count follows, the bag when the game does it.
        assert_eq!(s.give("rope", 3, &mut world), 0);
        assert_eq!(s.count("rope", &world), 5);
        assert_eq!(s.take("rope", 9, &mut world), 5);
        assert_eq!(s.count("rope", &world), 0);
        // (Four slots again, as the script left them.)
        let lost: Vec<u32> = ["a", "b", "c", "d", "e"].iter().map(|i| s.give(i, 1, &mut world)).collect();
        assert_eq!(lost, [0, 0, 0, 0, 1]);
        assert_eq!(world.item_count("rope"), 0, "nothing went to the hero");
    }
}
