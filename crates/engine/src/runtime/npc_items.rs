//! What characters who aren't in the party wear, hold and carry (a member's are in its sheet: `things.rs`): changes by
//! actions / scripts (saved per NPC in `WorldState.maps.npc_items`), and dropping it all when defeated.

use gfx::prelude::*;

use super::Game;
use crate::defs::EquipSlot;
use crate::inventory::ItemStack;

/// Adds `stack` to a list of stacks: to the one of its item (one with used charges stays apart).
pub(super) fn add_to(list: &mut Vec<ItemStack>, stack: ItemStack) {
    match list.iter_mut().find(|s| s.item == stack.item && s.spent == 0 && stack.spent == 0) {
        Some(s) => s.count += stack.count,
        None => list.push(stack),
    }
}

/// Removes up to `count`; returns how many were removed.
pub(super) fn take_from(list: &mut Vec<ItemStack>, item: &str, count: u32) -> u32 {
    let mut taken = 0;
    for s in list.iter_mut().filter(|s| s.item == item) {
        let n = s.count.min(count - taken);
        s.count -= n;
        taken += n;
    }
    list.retain(|s| s.count > 0);
    taken
}

impl Game {
    /// Saves NPC `i`'s items (spawned and summoned characters are not saved individually, a member's are its sheet's).
    pub(super) fn persist_npc_items(&mut self, i: usize) {
        let e = &self.loaded.entities[i];
        if e.spawned_by.is_some() || e.companion.is_some() {
            return;
        }
        let (uid, things) = (e.uid, e.person.things.clone());
        self.world.maps.npc_items.entry(self.loaded.map.name.clone()).or_default().insert(uid, things);
    }

    /// Puts `item` on character `i` (events, scripts): into `slot` when given and it may be held there, else its own.
    /// One who isn't in the party gets the item if it has none; what it wore there goes to its carried items. A party
    /// member puts it on as the hero does (given one, when it has none, if its bag has room).
    pub(super) fn npc_equip_to(&mut self, i: usize, item: &str, slot: Option<EquipSlot>) -> bool {
        let db = &self.project.db;
        if let Some(why) = slot.and_then(|s| crate::hands::slot_refusal(db, s, item)) {
            crate::say!(Game, "equip: {why}");
            return false;
        }
        let Some(into) = slot.or_else(|| db.slot_of(item)) else {
            crate::say!(Game, "equip: '{item}' can't be worn or held");
            return false;
        };
        let who = self.loaded.entities[i].who();
        if self.sheet(who).is_some() {
            if self.carried_count(who, item) == 0 {
                self.bag_add(who, ItemStack::new(item, 1));
            }
            return self.equip_item_to(who, item, slot);
        }
        let e = &mut self.loaded.entities[i];
        let things = &mut e.person.things;
        let (gear, list) = (&mut things.equipment, &mut things.inventory);
        // Take it from what the NPC carries if it has one.
        take_from(list, item, 1);
        // (A two-handed weapon and something in the left hand don't go together.)
        let other = crate::hands::hand_conflict(&self.project.db, gear, item, into).and_then(|s| gear.slot_mut(s).take());
        let old = gear.slot_mut(into).replace(ItemStack::new(item, 1));
        for s in other.into_iter().chain(old) {
            add_to(list, s);
        }
        self.things_changed(who);
        true
    }

    /// Takes off what character `i` wears in `slot`, into its carried items (events, scripts).
    pub(super) fn npc_unequip(&mut self, i: usize, slot: EquipSlot) {
        let who = self.loaded.entities[i].who();
        if self.sheet(who).is_some() {
            self.unequip(who, slot, None);
            return;
        }
        let t = &mut self.loaded.entities[i].person.things;
        if let Some(old) = t.equipment.slot_mut(slot).take() {
            add_to(&mut t.inventory, old);
        }
        self.things_changed(who);
    }

    /// A defeated NPC without a corpse (knocked out, or a project without corpses) drops
    /// everything it wore and carried (next to its loot).
    pub(super) fn drop_npc_items(&mut self, i: usize) {
        let e = &mut self.loaded.entities[i];
        let feet = e.body.pos;
        let things = std::mem::take(&mut e.person.things);
        let mut stacks: Vec<ItemStack> = things.equipment.stacks().cloned().collect();
        stacks.extend(things.inventory);
        if stacks.is_empty() {
            return;
        }
        self.persist_npc_items(i);
        let (u, now) = (self.u(), self.world.total_hours());
        for (k, s) in stacks.into_iter().enumerate() {
            // Spread out in a ring outside the loot table's spots; left behind (`corpses.rs`).
            self.place_pile(s, feet + super::corpses::loot_spot(k + 6) * u, Some(now));
        }
    }

    /// NPC items for `Game::status()`: "name:clothing,weapon|carried" (all of an item in one).
    pub(super) fn npc_items_status(&self) -> Vec<String> {
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active)
            .filter_map(|e| {
                let worn: Vec<&str> = self.gear_of(e).stacks().map(|s| s.item.as_str()).collect();
                let mut bag: Vec<(&str, u32)> = Vec::new();
                for s in self.bag_of(e) {
                    match bag.iter_mut().find(|b| b.0 == s.item) {
                        Some(b) => b.1 += s.count,
                        None => bag.push((&s.item, s.count)),
                    }
                }
                if worn.is_empty() && bag.is_empty() {
                    return None;
                }
                let carried: Vec<String> = bag.iter().map(|(item, n)| format!("{item}x{n}")).collect();
                let name = if e.name.is_empty() { &e.def } else { &e.name };
                Some(format!("{name}:{}|{}", worn.join(","), carried.join(",")))
            })
            .collect()
    }
}
