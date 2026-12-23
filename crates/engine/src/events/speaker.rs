//! Whoever speaks (0.44): an event a party member set off (it talked, used or opened something, walked into a zone;
//! [`super::runner::Subject::Member`]) reads that member, not the hero. [`Speaker`] is what the conditions and the
//! scripts read about it, gathered by the game when such an event's conditions are checked or its script runs.

use super::Cond;
use crate::inventory::Inventory;
use crate::state::{Leading, WorldState};

/// The party member who set an event off, as its conditions and scripts read it.
#[derive(Clone, Debug, Default)]
pub struct Speaker {
    /// Its runtime uid.
    pub uid: u32,
    /// Its name as scripts address it (`speaker()`, as `walking()` and `leader()` name it).
    pub name: String,
    /// Its name as players read it (`{speaker}`).
    pub shown: String,
    /// What it carries: its bag and what it wears and holds (item id, count).
    pub items: Vec<(String, u32)>,
    /// Its bag as it is, with its size: what a script's `give_item` finds room for.
    pub bag: Inventory,
    /// The spells it knows (cantrips, a spellbook's) and has prepared.
    pub spells: Vec<String>,
    /// Its character level and its classes with their levels (the first class first).
    pub level: u32,
    pub classes: Vec<(crate::classes::HeroClass, u32)>,
    /// The magic items it is attuned to, the feats it took.
    pub attuned: Vec<String>,
    pub feats: Vec<String>,
    /// Its alignment (its stat block's).
    pub alignment: crate::alignment::Alignment,
    /// Its hit points and their most.
    pub hp: i32,
    pub max_hp: i32,
    /// Its ability scores.
    pub abilities: crate::srd::Abilities,
    /// Its sex (its definition's, else by its look: `Database::character_sex`).
    pub sex: crate::state::Sex,
    /// Its race and the race that one belongs to ("" = none).
    pub race: String,
    pub race_parent: String,
    /// Its conditions (poisoned, exhaustion…).
    pub effects: Vec<crate::srd::ActiveCondition>,
    /// The magical contagions it has, incubating or sick (their ids).
    pub diseases: Vec<String>,
    /// What its checks roll with (its stat block, its conditions, its name in the roll log).
    pub lead: Leading,
}

impl Speaker {
    /// How many of `item` it carries (coins: the party's one purse, which `world` holds).
    pub fn count(&self, item: &str, world: &WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.item_count(item);
        }
        self.items.iter().filter(|(id, _)| id == item).map(|(_, n)| *n).sum()
    }

    /// Whether it knows (or has prepared) the spell.
    pub fn knows(&self, spell: &str) -> bool {
        self.spells.iter().any(|s| s == spell)
    }

    /// Its level in a class (or subclass), 0 when it has none of it.
    pub fn class_level(&self, class: &str) -> u32 {
        self.classes.iter().find(|(c, _)| c.class == class || (!c.subclass.is_empty() && c.subclass == class)).map_or(0, |c| c.1)
    }

    /// Puts `count` of `item` into its bag as a script's `give_item` does (the game does the same with the *Give item*
    /// the script queues): coins into the party's purse (`world`). Returns how many didn't fit.
    pub fn give(&mut self, item: &str, count: u32, world: &mut WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.give_item(item, count);
        }
        let lost = self.bag.add(item, count);
        self.add_count(item, (count - lost) as i64);
        lost
    }

    /// Takes up to `count` of `item` from what it carries, as a script's `take_item` does. Returns how many were taken.
    pub fn take(&mut self, item: &str, count: u32, world: &mut WorldState) -> u32 {
        if world.coin_worth(item).is_some() {
            return world.take_item(item, count);
        }
        let n = self.count(item, world).min(count);
        self.bag.remove(item, n);
        self.add_count(item, -(n as i64));
        n
    }

    fn add_count(&mut self, item: &str, by: i64) {
        match self.items.iter_mut().find(|(id, _)| id == item) {
            Some(e) => e.1 = (e.1 as i64 + by).max(0) as u32,
            None if by > 0 => self.items.push((item.to_string(), by as u32)),
            None => {}
        }
    }

    /// A condition as it reads this member: `Some(holds)`, or `None` when it is the hero's or the party's whoever
    /// set the event off (flags, variables, quests, the purse, reputation, the time).
    pub fn condition(&self, cond: &Cond, world: &WorldState) -> Option<bool> {
        Some(match cond {
            Cond::PlayerSex { sex } => self.sex == *sex,
            Cond::HasDisease { disease } => self.diseases.iter().any(|d| disease.is_empty() || d == disease),
            Cond::HasItem { item, count } => self.count(item, world) >= *count,
            Cond::PlayerHp { op, value } => op.apply(self.hp as i64, *value),
            Cond::Skill { skill, op, level } => op.apply(WorldState::proficient_as(&self.lead, skill) as i64, *level),
            Cond::KnowsSpell { spell } => self.knows(spell),
            Cond::Level { op, value } => op.apply(self.level as i64, *value),
            Cond::HasEffect { kind } => crate::srd::conditions::has(&self.effects, *kind),
            Cond::PlayerRace { race } => self.race == *race || (!race.is_empty() && self.race_parent == *race),
            Cond::Class { class, op, level } => {
                let found = self.classes.iter().find(|(c, _)| class.is_empty() || c.class == *class || (!c.subclass.is_empty() && c.subclass == *class));
                found.is_some_and(|(_, l)| op.apply(if class.is_empty() { self.level } else { *l } as i64, *level))
            }
            Cond::Attuned { item } => self.attuned.iter().any(|a| a == item),
            Cond::Passive { what, dc } => world.passive_as(&self.lead, what).is_some_and(|v| v >= *dc as i64),
            Cond::HasFeat { feat } => self.feats.iter().any(|f| f == feat),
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

    /// A member's conditions read its own bag, spells, class, alignment and hit points; the party's (a flag, the
    /// purse) stay the world's.
    #[test]
    fn a_member_is_read_as_itself() {
        let mut world = WorldState::default();
        world.give_item("torch", 1);
        let mut s = Speaker {
            uid: 7,
            name: "Fenwick".into(),
            items: vec![("rope".into(), 2)],
            bag: Inventory::new(4),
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
        assert_eq!(c(&s, Cond::Class { class: "wizard".into(), op: CmpOp::Ge, level: 3 }, &world), Some(true));
        assert_eq!(c(&s, Cond::Class { class: "fighter".into(), op: CmpOp::Ge, level: 1 }, &world), Some(false));
        assert_eq!(c(&s, Cond::Level { op: CmpOp::Eq, value: 3 }, &world), Some(true));
        assert_eq!(c(&s, Cond::PlayerHp { op: CmpOp::Lt, value: 10 }, &world), Some(true));
        assert_eq!(c(&s, Cond::Worships { god: String::new() }, &world), Some(false));
        assert_eq!(c(&s, Cond::Flag { name: "x".into() }, &world), None, "a flag is the party's");
        assert!(Condition::new(Cond::HasItem { item: "torch".into(), count: 1 }).eval(&world, &mut |_| false));
        // A script's give and take: into its bag, what fits; the count follows.
        assert_eq!(s.give("rope", 3, &mut world), 0);
        assert_eq!(s.count("rope", &world), 5);
        assert_eq!(s.take("rope", 9, &mut world), 5);
        assert_eq!(s.count("rope", &world), 0);
        assert_eq!(world.item_count("rope"), 0, "nothing went to the hero");
    }
}
