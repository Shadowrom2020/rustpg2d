//! What somebody wears, holds and carries (0.45, *A firm base*): asked and changed by who, the same for the hero and a
//! party member, whose bag and gear stand in their sheet (`CharacterState::inventory`, `equipment`: slots, as many as the
//! project says and those of the backpack worn). Everyone else on the map (villagers, enemies, summoned creatures,
//! corpses) has its own on its entity (`RtEntity.person.things`: a list without slots, saved by map in
//! `WorldState.maps.npc_items`, `npc_items.rs`).

use super::npc_items::{add_to, take_from};
use super::who::Who;
use super::{Game, RtEntity};
use crate::defs::EquipSlot;
use crate::entity::EntityInstance;
use crate::inventory::{Inventory, ItemStack};
use crate::project::Project;
use crate::state::{Equipment, NpcItems};

/// What only a character has of its own: its look, its things, the words of its faction, its conditions (`RtEntity::person`).
#[derive(Default)]
pub(super) struct Person {
    /// Characters: the model (its definition's, or the placed character's own).
    pub(super) appearance: crate::defs::Appearance,
    /// Characters: what they wear and hold, and carry (dropped when defeated).
    pub(super) things: crate::state::NpcItems,
    /// The placed character's own portrait (`EntityInstance::portrait`).
    pub(super) portrait: Option<String>,
    /// The prop it carries in both hands ("" = none; `Action::Carry` or as placed,
    /// `EntityInstance::carrying`; saved with the entity's state).
    pub(super) carrying: String,
    /// What the character drops when defeated.
    pub(super) loot: Vec<crate::defs::LootEntry>,
    /// The placed character's own faction ("" = its definition's, else its race's).
    pub(super) faction_placed: String,
    /// The faction a *Set faction* action gave it (saved; None = its own).
    pub(super) faction_set: Option<String>,
    /// Until when it stays hostile (the world's hours; 0 = it didn't turn) and, when it fled its map, when it is back
    /// (`nerve.rs`; saved in `MapsState::turned`).
    pub(super) turned: f64,
    pub(super) back: f64,
    /// Running status effects (not saved, like the HP) of who is not in the party: the hero's and a member's stand in
    /// their record (`CharacterState::effects`). Ask `Game::effects_of` or `who_conditions`.
    pub(super) own_effects: Vec<crate::srd::ActiveCondition>,
}

super::entity::rare!(Person);

/// Said when taking off a backpack (or swapping it for a smaller one) would leave its things nowhere.
pub(super) const MAKE_ROOM: &str = "Make room first: the backpack's slots aren't empty";

/// Somebody's bag, to change it.
enum BagMut<'a> {
    /// The hero's or a member's.
    Slots(&'a mut Inventory),
    /// Anyone else's.
    List(&'a mut Vec<ItemStack>),
}

impl Game {
    // ------------------------------------------------------------------ asked

    /// What entity `e` wears and holds: a party member's from its sheet, anyone else's own.
    pub(super) fn gear_of<'a>(&'a self, e: &'a RtEntity) -> &'a Equipment {
        self.member_of_uid(e.uid).map_or(&e.person.things.equipment, |k| &self.world.party.members[k].sheet.equipment)
    }

    /// Entity `e`'s conditions: a party member's stand in its record (`CharacterState::effects`), anyone else's on it.
    pub(super) fn effects_of<'a>(&'a self, e: &'a RtEntity) -> &'a [crate::srd::ActiveCondition] {
        self.member_of_uid(e.uid).map_or(&e.person.own_effects, |k| &self.world.party.members[k].sheet.effects)
    }

    /// The conditions of everybody on the map but the hero, to change them.
    pub(super) fn all_effects_mut(&mut self) -> impl Iterator<Item = &mut Vec<crate::srd::ActiveCondition>> {
        self.loaded.entities.iter_mut().filter_map(|e| Some(&mut e.person.get_mut()?.own_effects)).chain(self.world.party.members.iter_mut().map(|c| &mut c.sheet.effects))
    }

    /// The stacks entity `e` carries in its bag, in their order.
    pub(super) fn bag_of<'a>(&'a self, e: &'a RtEntity) -> Vec<&'a ItemStack> {
        match self.member_of_uid(e.uid) {
            Some(k) => self.world.party.members[k].sheet.inventory.slots.iter().flatten().filter(|s| s.count > 0).collect(),
            None => e.person.things.inventory.iter().filter(|s| s.count > 0).collect(),
        }
    }

    /// What `who` wears and holds (None: nobody here by that uid).
    pub(super) fn gear(&self, who: Who) -> Option<&Equipment> {
        self.sheet(who).map(|s| &s.equipment).or_else(|| self.who_index(who).map(|i| &self.loaded.entities[i].person.things.equipment))
    }

    /// The item `who` wears or holds in `slot`.
    pub(super) fn worn(&self, who: Who, slot: EquipSlot) -> Option<&str> {
        self.gear(who)?.item(slot)
    }

    /// The stacks in `who`'s bag, in their order.
    pub(super) fn bag(&self, who: Who) -> Vec<&ItemStack> {
        match (self.sheet(who), self.who_index(who)) {
            (Some(s), _) => s.inventory.slots.iter().flatten().filter(|s| s.count > 0).collect(),
            (None, Some(i)) => self.loaded.entities[i].person.things.inventory.iter().filter(|s| s.count > 0).collect(),
            (None, None) => Vec::new(),
        }
    }

    /// The items in `who`'s bag, each once, in their order.
    pub(super) fn bag_ids(&self, who: Who) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.bag(who) {
            if !out.contains(&s.item) {
                out.push(s.item.clone());
            }
        }
        out
    }

    /// How many of `item` are in `who`'s bag (not what it wears).
    pub(super) fn bag_count(&self, who: Who, item: &str) -> u32 {
        self.bag(who).iter().filter(|s| s.item == item).map(|s| s.count).sum()
    }

    /// How many of `item` `who` carries, worn or in its bag; a coin: how many of it the party's purse could pay.
    pub(super) fn carried_count(&self, who: Who, item: &str) -> u32 {
        if self.world.coin_worth(item).is_some() {
            return self.world.item_count(item);
        }
        self.bag_count(who, item) + self.gear(who).map_or(0, |g| g.count(item))
    }

    /// How many of `item` `who` holds in its hands (the weapon's and the other hand's place), not what it wears.
    pub(super) fn held_count(&self, who: Who, item: &str) -> u32 {
        self.gear(who).map_or(0, |g| [&g.weapon, &g.offhand].into_iter().flatten().filter(|s| s.item == item).map(|s| s.count).sum())
    }

    /// Every item `who` carries, worn first, then its bag, each once.
    pub(super) fn carried_all(&self, who: Who) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.gear(who).into_iter().flat_map(|g| g.stacks()).chain(self.bag(who)) {
            if !out.contains(&s.item) {
                out.push(s.item.clone());
            }
        }
        out
    }

    /// The first thing `who` carries (worn first) whose tool kind is `kind` (an axe, a pick), as gathering asks.
    pub(super) fn tool_of_kind(&self, who: Who, kind: &str) -> Option<String> {
        let kinds = self.project.db.tool_kinds();
        self.carried_all(who).into_iter().find(|id| kinds.get(id).is_some_and(|k| k.eq_ignore_ascii_case(kind)))
    }

    /// How many slots a bag has with `gear` worn: the project's, plus those of the backpack.
    fn slots_with(&self, gear: &Equipment) -> usize {
        slots_with(&self.project, gear)
    }

    /// How many slots `who`'s bag has.
    pub(super) fn bag_size(&self, who: Who) -> usize {
        self.gear(who).map_or(0, |g| self.slots_with(g))
    }

    // ------------------------------------------------------------------ changed

    fn things_mut(&mut self, who: Who) -> Option<(&mut Equipment, BagMut<'_>)> {
        // (Field by field, as both are lent at once: `sheet_mut` lends the whole sheet.)
        let Some(uid) = who.npc() else { return Some((&mut self.world.hero.equipment, BagMut::Slots(&mut self.world.hero.inventory))) };
        if let Some(k) = self.member_of_uid(uid) {
            let s = &mut self.world.party.members[k].sheet;
            return Some((&mut s.equipment, BagMut::Slots(&mut s.inventory)));
        }
        let i = self.who_index(who)?;
        let t = &mut self.loaded.entities[i].person.things;
        Some((&mut t.equipment, BagMut::List(&mut t.inventory)))
    }

    /// `slot` of `who`'s gear, to change it: [`Game::things_changed`] after it.
    pub(super) fn worn_mut(&mut self, who: Who, slot: EquipSlot) -> Option<&mut Option<ItemStack>> {
        self.things_mut(who).map(|(g, _)| g.slot_mut(slot))
    }

    /// Every stack `who` wears, holds and carries, to change them: [`Game::things_changed`] after it.
    pub(super) fn all_stacks_mut(&mut self, who: Who) -> Vec<&mut ItemStack> {
        match self.things_mut(who) {
            Some((g, BagMut::Slots(b))) => g.stacks_mut().chain(b.slots.iter_mut().flatten()).collect(),
            Some((g, BagMut::List(l))) => g.stacks_mut().chain(l.iter_mut()).collect(),
            None => Vec::new(),
        }
    }

    /// The stacks of `who` that were counted down to nothing are gone: [`Game::things_changed`] after it.
    pub(super) fn drop_empty(&mut self, who: Who) {
        let Some((gear, bag)) = self.things_mut(who) else { return };
        for slot in EquipSlot::ALL {
            let s = gear.slot_mut(slot);
            *s = s.take().filter(|s| s.count > 0);
        }
        match bag {
            BagMut::Slots(b) => b.slots.iter_mut().for_each(|s| *s = s.take().filter(|s| s.count > 0)),
            BagMut::List(l) => l.retain(|s| s.count > 0),
        }
    }

    /// After a change of what `who` wears or carries: the weapon in its hand (its fights' and shots' look), and, for
    /// someone who isn't in the party, its things saved.
    pub(super) fn things_changed(&mut self, who: Who) {
        let Some(i) = self.who_index(who) else { return };
        let weapon = self.weapon_in(self.gear_of(&self.loaded.entities[i]));
        self.loaded.entities[i].fighter.weapon = weapon;
        if self.sheet(who).is_none() {
            self.persist_npc_items(i);
        }
    }

    /// The weapon held with `gear`.
    pub(super) fn weapon_in(&self, gear: &Equipment) -> Option<crate::defs::Weapon> {
        gear.item(EquipSlot::Weapon).and_then(|id| self.project.db.item(id)?.weapon.clone())
    }

    /// Puts `stack` into `who`'s bag; how many didn't fit (someone who isn't in the party takes everything). A member
    /// learns the spell of a scroll or a spell book it gets, when its class can (`companion_reads`); the hero reads it
    /// himself.
    pub(super) fn bag_add(&mut self, who: Who, stack: ItemStack) -> u32 {
        let (item, count) = (stack.item.clone(), stack.count);
        let left = match self.things_mut(who) {
            Some((_, BagMut::Slots(b))) => b.add_stack(stack),
            Some((_, BagMut::List(l))) => {
                add_to(l, stack);
                0
            }
            None => count,
        };
        if left < count {
            self.things_changed(who);
            if let Some(i) = self.who_index(who) {
                self.companion_reads(i, &item);
            }
        }
        left
    }

    /// `who` gets `count` of `item`: into its bag, coins into the party's purse. How many didn't fit.
    pub(super) fn who_gets(&mut self, who: Who, item: &str, count: u32) -> u32 {
        if who == Who::HERO || self.world.coin_worth(item).is_some() {
            return self.world.give_item(item, count);
        }
        self.bag_add(who, ItemStack::new(item, count))
    }

    /// Takes up to `count` of `item` out of `who`'s bag alone. Returns how many were taken.
    pub(super) fn bag_remove(&mut self, who: Who, item: &str, count: u32) -> u32 {
        let taken = match self.things_mut(who) {
            Some((_, BagMut::Slots(b))) => b.remove(item, count),
            Some((_, BagMut::List(l))) => take_from(l, item, count),
            None => 0,
        };
        if taken > 0 {
            self.things_changed(who);
        }
        taken
    }

    /// Takes up to `count` of `item` out of `who`'s bag, then of what it wears; coins from the party's purse. Returns
    /// how many were taken.
    pub(super) fn bag_take(&mut self, who: Who, item: &str, count: u32) -> u32 {
        if who == Who::HERO || self.world.coin_worth(item).is_some() {
            return self.world.take_item(item, count);
        }
        let Some(s) = self.sheet_mut(who) else { return self.bag_remove(who, item, count) };
        let taken = s.take(item, count);
        if taken > 0 {
            self.things_changed(who);
        }
        taken
    }

    /// Takes up to `count` of `item` out of `who`'s hands (never what it wears). Returns how many were taken.
    pub(super) fn hands_take(&mut self, who: Who, item: &str, count: u32) -> u32 {
        let mut taken = 0;
        if let Some((gear, _)) = self.things_mut(who) {
            for hand in [&mut gear.weapon, &mut gear.offhand] {
                if let Some(st) = hand.as_mut().filter(|st| st.item == item && taken < count) {
                    let n = (count - taken).min(st.count);
                    st.count -= n;
                    taken += n;
                    if st.count == 0 {
                        *hand = None;
                    }
                }
            }
        }
        if taken > 0 {
            self.things_changed(who);
        }
        taken
    }

    // ------------------------------------------------------------------ between two of the party

    /// The slots of the hero's or a party member's bag.
    pub(super) fn bag_slots(&self, who: Who) -> Option<&Inventory> {
        self.sheet(who).map(|s| &s.inventory)
    }

    /// The bags of two of the party, to move things from one to the other.
    fn two_bags(&mut self, a: Who, b: Who) -> Option<(&mut Inventory, &mut Inventory)> {
        let at = |g: &Self, who: Who| match who.npc() {
            None => Some(None),
            Some(uid) => g.member_of_uid(uid).map(Some),
        };
        let (a, b) = (at(self, a)?, at(self, b)?);
        let w = &mut self.world;
        match (a, b) {
            (Some(a), Some(b)) => {
                let [a, b] = w.party.members.get_disjoint_mut([a, b]).ok()?;
                Some((&mut a.sheet.inventory, &mut b.sheet.inventory))
            }
            (Some(a), None) => Some((&mut w.party.members[a].sheet.inventory, &mut w.hero.inventory)),
            (None, Some(b)) => Some((&mut w.hero.inventory, &mut w.party.members[b].sheet.inventory)),
            (None, None) => None,
        }
    }

    /// Moves things between the bags of two of the party (`change`: the bag of `a`, that of `b`); a member reads a scroll
    /// or spell book it got ([`Game::bag_add`]). None when they aren't two of the party.
    pub(super) fn between_bags<T>(&mut self, a: Who, b: Who, change: impl FnOnce(&mut Inventory, &mut Inventory) -> T) -> Option<T> {
        let (a_bag, b_bag) = self.two_bags(a, b)?;
        let (had_a, had_b) = (a_bag.summary(), b_bag.summary());
        let out = change(a_bag, b_bag);
        self.reads_new(a, &had_a);
        self.reads_new(b, &had_b);
        Some(out)
    }

    /// Changes the bag of `who`, one of the party; a member reads what it got as in [`Game::between_bags`].
    pub(super) fn with_bag<T>(&mut self, who: Who, change: impl FnOnce(&mut Inventory) -> T) -> Option<T> {
        let bag = &mut self.sheet_mut(who)?.inventory;
        let had = bag.summary();
        let out = change(bag);
        self.reads_new(who, &had);
        Some(out)
    }

    /// Member `who`, whose bag held `had`, reads the scrolls and spell books that are new in it.
    fn reads_new(&mut self, who: Who, had: &std::collections::BTreeMap<String, u32>) {
        let Some(i) = self.who_index(who) else { return };
        for item in self.bag_ids(who) {
            if self.bag_count(who, &item) > had.get(&item).copied().unwrap_or(0) {
                self.companion_reads(i, &item);
            }
        }
    }

    /// Puts what lies in slot `k` of `from`'s bag on `who` straight away (dragged from one's bag onto the other's gear). What
    /// `who` wore there goes into its own bag, or into `from`'s when that is full. Changes nothing when it can't, which was said.
    pub(super) fn wear_from(&mut self, who: Who, from: Who, k: usize, target: Option<EquipSlot>) -> bool {
        let Some(stack) = self.bag_slots(from).and_then(|b| b.slots.get(k).cloned().flatten()) else { return false };
        let kept = |g: &Self, w: Who| g.sheet(w).map(|s| (s.inventory.clone(), s.equipment.clone()));
        let before = [(who, kept(self, who)), (from, kept(self, from))];
        // (Ammunition goes in whole stacks, anything else one by one; through a slot of its own, so a full bag is no hindrance.)
        let count = if self.project.db.slot_of(&stack.item) == Some(EquipSlot::Ammo) { stack.count } else { 1 };
        let at = self.two_bags(from, who).and_then(|(f, b)| {
            let one = f.take_from_slot(k, Some(count))?;
            b.slots.push(Some(one));
            Some(b.capacity() - 1)
        });
        let worn = at.is_some_and(|at| self.equip_from_slot_to(who, at, target));
        // What is left in that slot (ammunition that didn't fit onto the stack worn, the thing worn before): into its bag, else back.
        let size = self.bag_size(who);
        let fits = worn
            && self.two_bags(who, from).is_some_and(|(b, f)| {
                let over: Vec<ItemStack> = if b.capacity() > size { b.slots.split_off(size).into_iter().flatten().collect() } else { Vec::new() };
                over.into_iter().all(|mut s| {
                    s.count = b.add_stack(s.clone());
                    s.count == 0 || f.add_stack(s) == 0
                })
            });
        if !fits {
            for (w, k) in before {
                if let (Some(s), Some((bag, gear))) = (self.sheet_mut(w), k) {
                    (s.inventory, s.equipment) = (bag, gear);
                }
                self.things_changed(w);
            }
            if worn {
                self.say_bag_full(who);
            }
        }
        fits
    }

    // ------------------------------------------------------------------ into the party and out of it

    /// Party member `i`'s entity holds nothing itself: its sheet does. (The weapon in its hand: its sheet's.)
    pub(super) fn dress_member(&self, e: &mut RtEntity, gear: &Equipment) {
        e.person.things = Default::default();
        e.fighter.weapon = self.weapon_in(gear);
    }
}

fn slots_with(project: &Project, gear: &Equipment) -> usize {
    let pack = gear.item(EquipSlot::Back).and_then(|id| project.db.item(id)).map_or(0, |d| d.bag_slots);
    (project.config.inventory_size.max(1) + pack) as usize
}

impl NpcItems {
    /// What the placed character `e` starts with: its own, else its definition's.
    pub fn placed(project: &Project, e: &EntityInstance) -> NpcItems {
        let d = project.db.character(&e.def);
        NpcItems {
            equipment: e.equipment.clone().or_else(|| d.map(|d| d.equipment.clone())).unwrap_or_default(),
            inventory: e.inventory.clone().or_else(|| d.map(|d| d.inventory.clone())).unwrap_or_default(),
        }
    }

    /// These things as a party member's: its gear, and its bag with the slots it has with that gear (more, when it
    /// carries more: nothing is lost).
    pub fn packed(self, project: &Project) -> (Equipment, Inventory) {
        let mut bag = Inventory::new(slots_with(project, &self.equipment));
        bag.set_limits(project.db.stack_limits());
        for s in self.inventory.into_iter().filter(|s| s.count > 0) {
            let n = s.count.div_ceil(bag.max_stack(&s.item)) as usize;
            let mut stack = s;
            stack.count = bag.add_stack(stack.clone());
            if stack.count > 0 {
                bag.resize(bag.capacity() + n);
                bag.add_stack(stack);
            }
        }
        // (No more slots than are needed.)
        bag.resize(slots_with(project, &self.equipment));
        (self.equipment, bag)
    }

    /// The things of a member who leaves the party, as its own again: a stack an item (one with used charges apart).
    pub(super) fn unpacked(sheet: &mut crate::character::CharacterState) -> NpcItems {
        let mut inventory = Vec::new();
        for s in std::mem::replace(&mut sheet.inventory, Inventory::new(0)).slots.into_iter().flatten() {
            add_to(&mut inventory, s);
        }
        NpcItems { equipment: std::mem::take(&mut sheet.equipment), inventory }
    }
}
