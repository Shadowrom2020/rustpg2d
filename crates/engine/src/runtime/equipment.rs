//! Equipment (head, body, weapon, left hand): equipping from the inventory, two-handed weapons,
//! derived stats, armor overlays.

use gfx::prelude::*;

use super::Game;
use crate::defs::{EquipSlot, Weapon};

impl Game {
    /// The equipped weapon's definition.
    pub(super) fn current_weapon(&self) -> Option<Weapon> {
        let id = self.world.hero.equipment.item(EquipSlot::Weapon)?;
        self.project.db.item(id).and_then(|d| d.weapon.clone())
    }

    /// The weapon used for attacks: the equipped one, or an unarmed strike.
    pub(super) fn attack_weapon(&self) -> Weapon {
        self.current_weapon().unwrap_or_else(Weapon::unarmed)
    }

    fn armor_pieces(&self) -> impl Iterator<Item = &crate::defs::Armor> {
        [EquipSlot::Clothing, EquipSlot::Head, EquipSlot::Body, EquipSlot::Offhand]
            .into_iter()
            .filter_map(|s| self.world.hero.equipment.item(s))
            .filter_map(|id| self.project.db.item(id)?.armor.as_ref())
    }

    /// The armor the hero wears in a slot (its definition's armor part).
    fn worn_armor(&self, slot: EquipSlot) -> Option<&crate::defs::Armor> {
        let id = self.world.hero.equipment.item(slot)?;
        self.project.db.item(id)?.armor.as_ref()
    }

    /// The hero's armor class (SRD): body armor's base + DEX up to its cap (10 + DEX without),
    /// a shield's bonus, the class's unarmored formulas and fighting style, the spells' buffs.
    pub(super) fn armor_class(&self) -> i32 {
        // (A beast's shape: its natural armor.)
        if let Some(b) = self.hero_form_block() {
            return self.buff_ac(super::turns::Who::Player, b.ac);
        }
        let dex = self.world.abilities.modifier(crate::srd::Ability::Dex);
        let (ac, body, shield) = crate::srd::equipment::armor_class(self.worn_armor(EquipSlot::Body), self.worn_armor(EquipSlot::Offhand), dex);
        // Magic armor and shields: their +N (on what they give); items: a Ring of Protection.
        let me = super::turns::Who::Player;
        let plus = |s: EquipSlot| self.world.hero.equipment.item(s).filter(|_| self.worn_armor(s).is_some()).map_or(0, |id| self.item_bonus(me, id));
        let (ac, shield) = (ac + if body { plus(EquipSlot::Body) } else { 0 }, if shield > 0 { shield + plus(EquipSlot::Offhand) } else { 0 });
        let items = self.bonus_of(me, crate::classes::BonusTo::Ac);
        // (And spells: Mage Armor, Shield of Faith, Haste.)
        self.buff_ac(me, self.class_armor_class(ac + shield, body, shield) + items)
    }

    /// Whether the hero is proficient with all the armor and the shield worn.
    pub(super) fn armor_trained(&self) -> bool {
        let w = &self.world;
        [EquipSlot::Body, EquipSlot::Offhand]
            .into_iter()
            .filter_map(|s| self.worn_armor(s).and_then(|a| a.category))
            .all(|c| crate::srd::equipment::armor_proficient(|p| w.is_proficient(p), c))
    }

    /// Body armor too heavy for the hero's STR: 10 ft slower (SRD 5.2.1: for every species; the
    /// 5.1 dwarf's exemption is gone).
    pub(super) fn armor_too_heavy(&self) -> bool {
        self.worn_armor(EquipSlot::Body).is_some_and(|a| a.str_min > 0 && self.world.abilities.score(crate::srd::Ability::Str) < a.str_min)
    }

    /// The hero's walking speed in feet: the race's, the class's (Fast Movement, Unarmored
    /// Movement), 10 less in armor too heavy, then the load's.
    pub(super) fn hero_speed_ft(&self) -> u32 {
        // (A beast's shape: its speed, or its flying speed.)
        if let Some(b) = self.hero_form_block() {
            return b.speed_ft.max(b.speeds.fly);
        }
        // (The game's creator's own walking speed for the hero, else the race's.)
        let walk = match self.world.hero_own.walk_ft {
            0 => self.player_race().map_or(30, |r| r.walk_feet()),
            own => own,
        };
        let base = walk + self.class_speed_ft(self.unarmored());
        let base = if self.armor_too_heavy() { base.saturating_sub(10) } else { base };
        // (Fly: its flying speed when faster.)
        let fly = crate::srd::conditions::buffs(&self.world.hero.effects).find_map(|b| if let crate::srd::conditions::Buff::Fly { feet } = b { Some(*feet) } else { None }).unwrap_or(0);
        let base = base.max(fly);
        // What the hero carries (over the carrying capacity: dragging at 5 ft).
        self.hero_load().speed(base)
    }

    /// Whether a combatant wears armor or a shield it isn't proficient with (disadvantage on STR
    /// and DEX rolls and attacks, no spells): the hero's, a classed party member's.
    pub(super) fn who_armor_untrained(&self, who: super::turns::Who) -> bool {
        match who {
            super::turns::Who::Player => !self.armor_trained(),
            super::turns::Who::Npc(uid) => {
                let Some(e) = self.loaded.entities.iter().find(|e| e.uid == uid) else { return false };
                let Some(b) = self.member_block(uid) else { return false };
                [EquipSlot::Body, EquipSlot::Offhand]
                    .into_iter()
                    .filter_map(|s| e.equipment.item(s).and_then(|id| self.project.db.item(id)?.armor.as_ref()?.category))
                    .any(|c| !crate::srd::equipment::armor_proficient(|p| b.proficiencies.iter().any(|x| crate::srd::abilities::proficiency_id(x) == p), c))
            }
        }
    }

    /// `weapon=` for status: the hero's weapon by its SRD name, category and properties, and
    /// whether they are proficient (`longsword:martial:versatile:prof`; `-` bare-handed).
    pub(super) fn weapon_status(&self) -> String {
        let Some(id) = self.world.hero.equipment.item(EquipSlot::Weapon) else { return "-".into() };
        let Some(d) = self.project.db.item(id) else { return "-".into() };
        let Some(w) = &d.weapon else { return "-".into() };
        let cat = match w.category {
            Some(crate::defs::WeaponCategory::Simple) => "simple",
            Some(crate::defs::WeaponCategory::Martial) => "martial",
            None => "-",
        };
        let props: Vec<String> = w.properties.iter().map(|p| p.label().to_ascii_lowercase().replace(' ', "-")).collect();
        let prof = crate::srd::equipment::weapon_proficient(|p| self.world.is_proficient(p), w, &d.srd);
        format!("{}:{cat}:{}:{}", if d.srd.is_empty() { id } else { &d.srd }, props.join("+"), if prof { "prof" } else { "noprof" })
    }

    /// `armor=` for status: body armor and shield categories, `untrained`, `heavy` (too heavy).
    pub(super) fn armor_status(&self) -> String {
        let cat = |s: EquipSlot| self.worn_armor(s).and_then(|a| a.category).map_or("-".to_string(), |c| c.label().to_ascii_lowercase().replace(' ', "-"));
        let mut s = format!("{}+{}", cat(EquipSlot::Body), cat(EquipSlot::Offhand));
        if !self.armor_trained() {
            s += ":untrained";
        }
        if self.armor_too_heavy() {
            s += ":heavy";
        }
        s
    }

    /// Whether the weapon in a hand of `who` is light (two-weapon fighting): the right hand's
    /// (a character's own weapon when it holds none: `RtEntity::weapon`), or the `left` one's.
    pub(super) fn hand_light(&self, who: super::turns::Who, left: bool) -> bool {
        let (right, eq) = match who {
            super::turns::Who::Player => (self.current_weapon(), &self.world.hero.equipment),
            super::turns::Who::Npc(_) => {
                let Some(i) = self.who_index(who) else { return false };
                let e = &self.loaded.entities[i];
                (e.weapon.clone(), &e.equipment)
            }
        };
        if left {
            crate::hands::offhand_weapon(&self.project.db, eq).is_some_and(crate::hands::light)
        } else {
            right.is_some_and(|w| crate::hands::light(&w))
        }
    }

    /// Armor and shield worn: the flags checks read (untrained armor: disadvantage on STR and
    /// DEX; Stealth disadvantage). Once a frame.
    pub(super) fn refresh_armor_training(&mut self) {
        let untrained = !self.armor_trained();
        let stealth = [EquipSlot::Body, EquipSlot::Offhand].into_iter().any(|s| self.worn_armor(s).is_some_and(|a| a.stealth_disadvantage));
        self.world.training.armor_untrained = untrained;
        self.world.training.stealth_disadvantage = stealth;
    }

    /// Whether the hero wears no body armor and holds no shield (unarmored features).
    pub(super) fn unarmored(&self) -> bool {
        [EquipSlot::Body, EquipSlot::Offhand].into_iter().all(|s| self.world.hero.equipment.item(s).and_then(|id| self.project.db.item(id)?.armor.as_ref()).is_none())
    }

    /// What the hero does with damage of a type: the race's resistances, the armor's, and every
    /// type while petrified.
    pub(super) fn player_defenses(&self) -> crate::srd::Defenses {
        let mut resistances: Vec<String> = self.world.resistances.iter().cloned().collect();
        resistances.extend(self.armor_pieces().flat_map(|a| a.resistances.iter().cloned()));
        if crate::srd::conditions::rules(&self.world.hero.effects).resist_all {
            resistances.push("all".into());
        }
        // The class's (Purity of Body: poison).
        let t = self.hero_traits();
        resistances.extend(t.iter().flat_map(|t| t.resistances.iter().cloned()));
        let mut immunities = t.map(|t| t.immunities).unwrap_or_default();
        // The game's creator's own for the hero (the player character's stat block).
        let own = &self.world.hero_own;
        resistances.extend(own.resistances.iter().cloned());
        immunities.extend(own.immunities.iter().cloned());
        crate::srd::Defenses { resistances, immunities, vulnerabilities: own.vulnerabilities.clone() }
    }

    /// Movement speed factor from the race, the conditions, exhaustion's feet and what the hero carries.
    pub(super) fn speed_factor(&self) -> f32 {
        let base = self.player_race().map_or(1.0, |r| r.speed_factor()).clamp(0.3, 2.0);
        let r = crate::srd::conditions::rules(&self.world.hero.effects);
        base * r.speed * exhaustion_factor(self.hero_speed_ft(), r.speed_less_ft) * self.load_factor()
    }

    /// The player's inventory size: the project's, plus the slots of the backpack worn.
    pub(super) fn player_capacity(&self) -> usize {
        let bag = self.world.hero.equipment.item(EquipSlot::Back).and_then(|id| self.project.db.item(id)).map_or(0, |d| d.bag_slots);
        (self.project.config.inventory_size.max(1) + bag) as usize
    }

    /// Sizes the inventory to [`Self::player_capacity`]: growing adds empty slots; shrinking packs
    /// the stacks of the slots that go into free slots before them first. False (and nothing
    /// changed) when they don't fit.
    pub(super) fn fit_inventory(&mut self) -> bool {
        match self.world.hero.inventory.packed_to(self.player_capacity()) {
            Some(packed) => {
                self.world.hero.inventory = packed;
                true
            }
            None => false,
        }
    }

    /// Runs an equipment change; when it would take away inventory slots that hold items
    /// which don't fit elsewhere (a backpack taken off or swapped for a smaller one), undoes it.
    fn keeping_room(&mut self, change: impl FnOnce(&mut Self) -> bool) -> bool {
        let before = (self.world.hero.inventory.clone(), self.world.hero.equipment.clone());
        if !change(self) {
            return false;
        }
        if self.fit_inventory() {
            return true;
        }
        (self.world.hero.inventory, self.world.hero.equipment) = before;
        self.ui.toast("Make room first: the backpack's slots aren't empty".into());
        false
    }

    /// Equips one item from inventory slot `i`; the previously worn item goes back to the
    /// inventory (into the freed slot if possible). Returns false if impossible.
    pub(super) fn equip_from_slot(&mut self, i: usize) -> bool {
        self.equip_from_slot_to(i, None)
    }

    /// Like [`Self::equip_from_slot`], into `target` when given (a ring into the second ring
    /// slot).
    pub(super) fn equip_from_slot_to(&mut self, i: usize, target: Option<EquipSlot>) -> bool {
        let Some(item) = self.world.hero.inventory.slots.get(i).cloned().flatten().map(|s| s.item) else { return false };
        let slot = self.project.db.slot_of(&item);
        if let Err(why) = slot.map_or(Ok(()), |s| self.fight_object_use(s, &item)) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return false;
        }
        self.keeping_room(|g| g.equip_from_slot_now(i, target))
    }

    /// Changing the hero's equipment in a fight, on the hero's turn (the SRD's object
    /// interaction): drawing or stowing a weapon is free once a turn, the next takes the action;
    /// a shield takes the action; armor, clothing and helmets take minutes. Free outside fights
    /// and for events and scripts.
    pub(super) fn fight_object_use(&mut self, slot: EquipSlot, item: &str) -> Result<(), &'static str> {
        if self.runner.busy() {
            return Ok(());
        }
        let Some(c) = self.fight.as_ref() else { return Ok(()) };
        if c.current().who != super::turns::Who::Player || c.current().ai {
            return Err("Not your turn");
        }
        if matches!(slot, EquipSlot::Body | EquipSlot::Clothing | EquipSlot::Head | EquipSlot::Back) {
            return Err("Takes minutes");
        }
        let shield = self.project.db.item(item).and_then(|d| d.armor.as_ref()).is_some_and(|a| a.category == Some(crate::defs::ArmorCategory::Shield));
        let c = self.fight.as_mut().ok_or("No fight")?;
        if shield || c.turn.interacted {
            if c.turn.action {
                return Err("Action used");
            }
            c.turn.action = true;
        } else {
            c.turn.interacted = true;
        }
        Ok(())
    }

    fn equip_from_slot_now(&mut self, i: usize, target: Option<EquipSlot>) -> bool {
        let Some(stack) = self.world.hero.inventory.slots.get(i).cloned().flatten() else { return false };
        let Some(mut slot) = self.project.db.slot_of(&stack.item) else { return false };
        if slot == EquipSlot::Ammo {
            return self.equip_ammo_from(i);
        }
        // A weapon asked into the left hand: a light melee one (two-weapon fighting).
        if slot == EquipSlot::Weapon && target == Some(EquipSlot::Offhand) {
            let Some(d) = self.project.db.item(&stack.item) else { return false };
            if let Some(why) = crate::hands::left_hand_refusal(d) {
                let toast = why.replace("{}", &d.name);
                self.ui.toast(toast);
                return false;
            }
            slot = EquipSlot::Offhand;
        }
        // A ring: the slot asked for, else the first free ring slot.
        if slot == EquipSlot::Ring {
            slot = match target {
                Some(EquipSlot::Ring2) => EquipSlot::Ring2,
                Some(_) => EquipSlot::Ring,
                None if self.world.hero.equipment.ring.is_some() && self.world.hero.equipment.ring2.is_none() => EquipSlot::Ring2,
                None => EquipSlot::Ring,
            };
        }
        // A two-handed weapon and something in the left hand don't go together: the other one
        // goes back into the inventory first.
        if let Some(other) = self.hand_conflict(&stack.item, slot) {
            let name = |g: &Self, id: &str| g.project.db.item(id).map_or(id.to_string(), |d| d.name.clone());
            let (new, old) = (name(self, &stack.item), self.world.hero.equipment.item(other).map(|id| name(self, id)).unwrap_or_default());
            if !self.unequip_now(other, None) {
                self.ui.toast(format!("No room to put the {old} away"));
                return false;
            }
            let why = if slot == EquipSlot::Weapon { format!("The {new} needs both hands") } else { format!("Both hands were on the {old}") };
            self.ui.toast(format!("{why}: {old} put away"));
        }
        // (A stack of none, as a save or a script may leave one, has nothing to take.)
        let Some(one) = self.world.hero.inventory.take_from_slot(i, Some(1)) else {
            eprintln!("[game] inventory slot {} holds no {} to put on (a stack of {})", i + 1, stack.item, stack.count);
            return false;
        };
        let old = self.world.hero.equipment.slot_mut(slot).replace(one);
        if let Some(old) = old {
            let inv = &mut self.world.hero.inventory;
            if inv.slots[i].is_none() {
                inv.slots[i] = Some(old);
            } else if inv.add_stack(old.clone()) > 0 {
                // No room for the old item: undo.
                let new = self.world.hero.equipment.slot_mut(slot).replace(old).unwrap();
                self.world.hero.inventory.add_stack(new);
                self.ui.toast("Inventory full".into());
                return false;
            }
        }
        let name = self.project.db.item(&stack.item).map_or(stack.item.clone(), |d| d.name.clone());
        self.ui.toast(format!("Equipped {name}"));
        true
    }

    /// Puts the whole ammunition stack of inventory slot `i` into the ammunition slot: onto the
    /// stack there when it is the same item (as much as fits), else in its place (the old stack
    /// goes into slot `i`).
    fn equip_ammo_from(&mut self, i: usize) -> bool {
        let Some(stack) = self.world.hero.inventory.slots.get(i).cloned().flatten() else { return false };
        let name = self.project.db.item(&stack.item).map_or(stack.item.clone(), |d| d.name.clone());
        match self.world.hero.equipment.ammo.as_mut() {
            Some(q) if q.item == stack.item && q.spent == stack.spent => {
                let max = self.project.db.item(&stack.item).map_or(1, |d| d.max_stack.max(1));
                let n = stack.count.min(max.saturating_sub(q.count));
                if n == 0 {
                    self.ui.toast(format!("The {name} stack is full"));
                    return false;
                }
                q.count += n;
                self.world.hero.inventory.take_from_slot(i, Some(n));
            }
            _ => {
                let Some(new) = self.world.hero.inventory.take_from_slot(i, None) else {
                    eprintln!("[game] inventory slot {} holds no {} to put on (a stack of {})", i + 1, stack.item, stack.count);
                    return false;
                };
                if let Some(old) = self.world.hero.equipment.ammo.replace(new) {
                    self.world.hero.inventory.slots[i] = Some(old);
                }
            }
        }
        self.ui.toast(format!("Equipped {name}"));
        true
    }

    /// The ammunition the hero's next shot takes for a weapon that shoots `weapon_ammo`
    /// (`Ranged::ammo`): (item, how many are left there, whether it is the ammunition slot's).
    /// The slot's stack when it fits the weapon, else the bag's: the weapon's own ammunition
    /// first, then other of its kind, plain before magic. None = none left (or `weapon_ammo` "").
    pub(super) fn next_ammo(&self, weapon_ammo: &str) -> Option<(String, u32, bool)> {
        let db = &self.project.db;
        if let Some(q) = self.world.hero.equipment.ammo.as_ref().filter(|q| q.count > 0 && db.ammo_fits(&q.item, weapon_ammo)) {
            return Some((q.item.clone(), q.count, true));
        }
        let mut ids: Vec<String> = self.world.hero.inventory.item_ids().into_iter().filter(|id| db.ammo_fits(id, weapon_ammo)).collect();
        ids.sort_by_key(|id| (id != weapon_ammo, db.item(id).is_some_and(|d| d.magic.is_some()), db.item(id).map_or(0, |d| d.magic_bonus())));
        let id = ids.into_iter().next()?;
        let n = self.world.hero.inventory.count(&id);
        Some((id, n, false))
    }

    /// `ammo=` for status: the ammunition slot's stack (item:count, `-` = empty), and what the
    /// equipped weapon's next shot takes: `>item:left(slot|bag)`, `>none` when it has none left.
    pub(super) fn ammo_status(&self) -> String {
        let slot = self.world.hero.equipment.ammo.as_ref().map_or("-".to_string(), |s| format!("{}:{}", s.item, s.count));
        let weapon = self.world.hero.equipment.item(EquipSlot::Weapon).and_then(|id| self.project.db.item(id));
        match weapon.and_then(|d| d.weapon.as_ref()?.ranged.as_ref()).map(|r| r.ammo.clone()).filter(|a| !a.is_empty()) {
            Some(a) => match self.next_ammo(&a) {
                Some((id, n, from_slot)) => format!("{slot}>{id}:{n}({})", if from_slot { "slot" } else { "bag" }),
                None => format!("{slot}>none"),
            },
            None => slot,
        }
    }

    /// The ammunition party member `i`'s next shot takes for a weapon that shoots `weapon_ammo`, by the hero's rule
    /// ([`Self::next_ammo`]) from its own ammunition slot and bag (0.44): (item, how many are left there, whether it is
    /// the slot's). None = none left.
    pub(super) fn member_next_ammo(&self, i: usize, weapon_ammo: &str) -> Option<(String, u32, bool)> {
        let db = &self.project.db;
        let e = &self.loaded.entities[i];
        if let Some(q) = e.equipment.ammo.as_ref().filter(|q| q.count > 0 && db.ammo_fits(&q.item, weapon_ammo)) {
            return Some((q.item.clone(), q.count, true));
        }
        let mut ids: Vec<String> = e.inventory.iter().filter(|s| s.count > 0 && db.ammo_fits(&s.item, weapon_ammo)).map(|s| s.item.clone()).collect();
        ids.sort_by_key(|id| (id != weapon_ammo, db.item(id).is_some_and(|d| d.magic.is_some()), db.item(id).map_or(0, |d| d.magic_bonus())));
        let id = ids.into_iter().next()?;
        let n = e.inventory.iter().filter(|s| s.item == id).map(|s| s.count).sum();
        Some((id, n, false))
    }

    /// Party member `i` spends one piece of the ammunition [`Self::member_next_ammo`] picks (false = none left).
    pub(super) fn member_spend_ammo(&mut self, i: usize, weapon_ammo: &str) -> bool {
        let Some((id, _, from_slot)) = self.member_next_ammo(i, weapon_ammo) else { return false };
        self.count_shot(&id);
        if from_slot {
            let q = &mut self.loaded.entities[i].equipment.ammo;
            if let Some(s) = q.as_mut() {
                s.count -= 1;
                if s.count == 0 {
                    *q = None;
                }
            }
            self.persist_npc_items(i);
        } else {
            self.npc_give(i, &id, -1);
        }
        true
    }

    /// A piece of ammunition shot in a fight: counted for the search after it.
    fn count_shot(&mut self, id: &str) {
        if let Some(c) = self.fight.as_mut() {
            match c.shot.iter_mut().find(|s| s.0 == id) {
                Some(s) => s.1 += 1,
                None => c.shot.push((id.to_string(), 1)),
            }
        }
    }

    /// Spends one piece of the ammunition [`Self::next_ammo`] picks (false = none left).
    pub(super) fn spend_ammo(&mut self, weapon_ammo: &str) -> bool {
        let Some((id, _, from_slot)) = self.next_ammo(weapon_ammo) else { return false };
        // (Counted for the search after the fight.)
        self.count_shot(&id);
        if from_slot {
            let q = &mut self.world.hero.equipment.ammo;
            if let Some(s) = q.as_mut() {
                s.count -= 1;
                if s.count == 0 {
                    *q = None;
                }
            }
        } else {
            self.world.hero.inventory.remove(&id, 1);
        }
        true
    }

    /// The equipped slot that has to be emptied before `item` goes into `slot`
    /// ([`crate::hands::hand_conflict`]).
    fn hand_conflict(&self, item: &str, slot: EquipSlot) -> Option<EquipSlot> {
        crate::hands::hand_conflict(&self.project.db, &self.world.hero.equipment, item, slot)
    }

    /// Whether the equipped weapon needs both hands.
    pub(super) fn two_handed_equipped(&self) -> bool {
        self.current_weapon().is_some_and(|w| w.has(crate::defs::WeaponProperty::TwoHanded))
    }

    /// Equips the first inventory stack of `item`.
    pub(super) fn equip_item(&mut self, item: &str) -> bool {
        self.equip_item_to(item, None)
    }

    /// Equips the first inventory stack of `item` into `slot` when given (a light weapon into
    /// the left hand, a ring into the second ring slot; [`crate::hands::slot_takes`]), else
    /// into its own slot.
    pub(super) fn equip_item_to(&mut self, item: &str, slot: Option<EquipSlot>) -> bool {
        match self.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == item)) {
            Some(i) => self.equip_from_slot_to(i, slot),
            None => false,
        }
    }

    /// Takes off an equipped item; `to` = preferred inventory slot.
    pub(super) fn unequip(&mut self, slot: EquipSlot, to: Option<usize>) -> bool {
        let Some(item) = self.world.hero.equipment.item(slot).map(str::to_string) else { return false };
        if let Err(why) = self.fight_object_use(slot, &item) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return false;
        }
        self.keeping_room(|g| g.unequip_now(slot, to))
    }

    fn unequip_now(&mut self, slot: EquipSlot, to: Option<usize>) -> bool {
        let Some(stack) = self.world.hero.equipment.get(slot).cloned() else { return false };
        let inv = &mut self.world.hero.inventory;
        let placed = match to {
            Some(j) if inv.slots.get(j).is_some_and(|s| s.is_none()) => {
                inv.slots[j] = Some(stack.clone());
                true
            }
            _ => inv.space_for(&stack.item) >= stack.count && inv.add_stack(stack.clone()) == 0,
        };
        if !placed {
            self.ui.toast("Inventory full".into());
            return false;
        }
        *self.world.hero.equipment.slot_mut(slot) = None;
        true
    }

    /// Q: cycles bare hands → owned weapons (sorted by name) → bare hands.
    pub(super) fn cycle_weapon(&mut self) {
        let mut ids: Vec<String> = self
            .world
            .hero
            .inventory
            .item_ids()
            .into_iter()
            .chain(self.world.hero.equipment.item(EquipSlot::Weapon).map(str::to_string))
            .filter(|id| self.project.db.item(id).is_some_and(|d| d.weapon.is_some()))
            .collect();
        ids.sort();
        ids.dedup();
        ids.insert(0, String::new());
        let cur = self.world.hero.equipment.item(EquipSlot::Weapon).unwrap_or("").to_string();
        let pos = ids.iter().position(|w| *w == cur).unwrap_or(0);
        let next = ids[(pos + 1) % ids.len()].clone();
        if next.is_empty() {
            if self.unequip(EquipSlot::Weapon, None) {
                self.ui.toast("Weapon: bare hands".into());
            }
        } else {
            self.equip_item(&next);
        }
    }

    /// Draws the player's idle front frame scaled into `dest` (character sheet portrait).
    pub(super) fn draw_portrait(&self, dest: Rect) {
        let Some(a) = self.player_appearance() else { return };
        let (fw, fh) = self.character_frame_size(&a);
        let scale = (dest.w / fw).min(dest.h / fh).floor().max(1.0);
        let (w, h) = (fw * scale, fh * scale);
        let gear = self.player_gear();
        self.draw_character_in(&a, &gear, Rect::new(dest.x + (dest.w - w) / 2.0, dest.y + dest.h - h, w, h));
    }
}

/// What is left of a walking speed of `ft` feet when exhaustion takes `less` feet off (SRD 5.2.1), as a factor of it.
pub(super) fn exhaustion_factor(ft: u32, less: u32) -> f32 {
    if less == 0 || ft == 0 {
        1.0
    } else {
        ft.saturating_sub(less) as f32 / ft as f32
    }
}
