//! Equipment (head, body, weapon, left hand): equipping from the inventory, two-handed weapons,
//! derived stats.

use gfx::prelude::*;

use super::who::Who;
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
            return self.buff_ac(super::who::Who::HERO, b.ac);
        }
        let dex = self.world.person.abilities.modifier(crate::srd::Ability::Dex);
        let (ac, body, shield) = crate::srd::equipment::armor_class(self.worn_armor(EquipSlot::Body), self.worn_armor(EquipSlot::Offhand), dex);
        // Magic armor and shields: their +N (on what they give); items: a Ring of Protection.
        let me = super::who::Who::HERO;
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
        self.worn_armor(EquipSlot::Body).is_some_and(|a| a.str_min > 0 && self.world.person.abilities.score(crate::srd::Ability::Str) < a.str_min)
    }

    /// The hero's walking speed in feet: the race's, the class's (Fast Movement, Unarmored
    /// Movement), 10 less in armor too heavy, then the load's.
    pub(super) fn hero_speed_ft(&self) -> u32 {
        // (A beast's shape: its speed, or its flying speed.)
        if let Some(b) = self.hero_form_block() {
            return b.speed_ft.max(b.speeds.fly);
        }
        // (The game's creator's own walking speed for the hero, else the race's.)
        let walk = match self.world.person.own.walk_ft {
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
    pub(super) fn who_armor_untrained(&self, who: super::who::Who) -> bool {
        match who.npc() {
            None => !self.armor_trained(),
            Some(uid) => {
                let Some(b) = self.member_block(uid) else { return false };
                [EquipSlot::Body, EquipSlot::Offhand]
                    .into_iter()
                    .filter_map(|s| self.worn(who, s).and_then(|id| self.project.db.item(id)?.armor.as_ref()?.category))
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
    /// (a character's own weapon when it holds none: `RtEntity.fighter.weapon`), or the `left` one's.
    pub(super) fn hand_light(&self, who: super::who::Who, left: bool) -> bool {
        let right = match self.who_index(who) {
            Some(i) => self.loaded.entities[i].fighter.weapon.clone(),
            None => self.current_weapon(),
        };
        if left {
            self.gear(who).is_some_and(|eq| crate::hands::offhand_weapon(&self.project.db, eq).is_some_and(crate::hands::light))
        } else {
            right.is_some_and(|w| crate::hands::light(&w))
        }
    }

    /// Armor and shield worn: the flags checks read (untrained armor: disadvantage on STR and
    /// DEX; Stealth disadvantage). Once a frame.
    pub(super) fn refresh_armor_training(&mut self) {
        let untrained = !self.armor_trained();
        let stealth = [EquipSlot::Body, EquipSlot::Offhand].into_iter().any(|s| self.worn_armor(s).is_some_and(|a| a.stealth_disadvantage));
        self.world.person.training.armor_untrained = untrained;
        self.world.person.training.stealth_disadvantage = stealth;
    }

    /// Whether the hero wears no body armor and holds no shield (unarmored features).
    pub(super) fn unarmored(&self) -> bool {
        [EquipSlot::Body, EquipSlot::Offhand].into_iter().all(|s| self.world.hero.equipment.item(s).and_then(|id| self.project.db.item(id)?.armor.as_ref()).is_none())
    }

    /// What the hero does with damage of a type: the race's resistances, the armor's, and every
    /// type while petrified.
    pub(super) fn player_defenses(&self) -> crate::srd::Defenses {
        let mut resistances: Vec<String> = self.world.person.resistances.iter().cloned().collect();
        resistances.extend(self.armor_pieces().flat_map(|a| a.resistances.iter().cloned()));
        if crate::srd::conditions::rules(&self.world.hero.effects).resist_all {
            resistances.push("all".into());
        }
        // The class's (Purity of Body: poison).
        let t = self.hero_traits();
        resistances.extend(t.iter().flat_map(|t| t.resistances.iter().cloned()));
        let mut immunities = t.map(|t| t.immunities).unwrap_or_default();
        // The game's creator's own for the hero (the player character's stat block).
        let own = &self.world.person.own;
        resistances.extend(own.resistances.iter().cloned());
        immunities.extend(own.immunities.iter().cloned());
        crate::srd::Defenses { resistances, immunities, vulnerabilities: own.vulnerabilities.clone() }
    }

    /// Movement speed factor outside fights from the race, the spells on the hero (Longstrider: [`Game::boon_pace`]), the conditions,
    /// exhaustion's feet and what the hero carries. A fight goes by [`Game::hero_speed_ft`], and counts the spells itself.
    pub(super) fn speed_factor(&self) -> f32 {
        let base = self.player_race().map_or(1.0, |r| r.speed_factor()).clamp(0.3, 2.0);
        let r = crate::srd::conditions::rules(&self.world.hero.effects);
        let boons = self.boon_pace(Who::HERO, (base * 30.0).round() as u32);
        base * boons * r.speed * exhaustion_factor(self.hero_speed_ft(), r.speed_less_ft) * self.load_factor()
    }

    /// How many times as fast `who`, of `feet` speed, walks outside fights by the spells on it (`Buff::Speed`, `SpeedTimes`, `Haste`:
    /// [`Game::buff_speed`]): 1 without any, 0 when one holds it still. Hanging in the air (Levitate) holds nobody outside a fight.
    pub(super) fn boon_pace(&self, who: Who, feet: u32) -> f32 {
        use crate::srd::conditions::Buff;
        if feet == 0 || self.aloft(who) || !crate::srd::conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, Buff::Speed { .. } | Buff::SpeedTimes { .. } | Buff::Haste)) {
            return 1.0;
        }
        self.buff_speed(who, feet) as f32 / feet as f32
    }

    /// Runs a change of `who`'s gear (the hero's, a member's) and sizes its bag for the backpack it then wears: growing
    /// adds empty slots, shrinking packs the stacks of the slots that go into free ones before them. When they don't fit
    /// (a backpack taken off or swapped for a smaller one while its slots hold things) the change is undone.
    fn keeping_room(&mut self, who: Who, change: impl FnOnce(&mut Self) -> bool) -> bool {
        let Some(s) = self.sheet(who) else { return false };
        let (before, slots) = ((s.inventory.clone(), s.equipment.clone()), self.bag_size(who));
        if !change(self) {
            return false;
        }
        let now = self.bag_size(who);
        let Some(s) = self.sheet_mut(who) else { return false };
        match s.inventory.packed_to(now) {
            Some(packed) => s.inventory = packed,
            // (It held more than its slots before, as a save may: no worse than it was.)
            None if now >= slots => s.inventory.resize(now),
            None => {
                (s.inventory, s.equipment) = before;
                self.things_changed(who);
                self.ui.toast(super::things::MAKE_ROOM.into());
                return false;
            }
        }
        self.things_changed(who);
        true
    }

    /// "Equipped Dagger" (a member's by an event or a script: unsaid).
    fn say_equipped(&mut self, who: Who, name: &str) {
        if who == Who::HERO || !self.events.runner.busy() {
            self.ui.toast(format!("Equipped {name}"));
        }
    }

    /// Whether `who` keeps the gear it was made with (`CharacterDef::gear_locked`, a member's; events and scripts may change it): said when it does.
    fn keeps_gear(&mut self, who: Who, why: &str) -> bool {
        let Some(i) = self.who_index(who).filter(|_| !self.events.runner.busy()) else { return false };
        let kept = self.project.db.character(&self.loaded.entities[i].def).is_some_and(|d| d.gear_locked);
        if kept {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(why.replacen("{}", &name, 1));
        }
        kept
    }

    /// Equips one item from slot `i` of `who`'s bag; the previously worn item goes back into the bag (into the freed slot
    /// if possible). Returns false if impossible, which was said.
    pub(super) fn equip_from_slot(&mut self, who: Who, i: usize) -> bool {
        self.equip_from_slot_to(who, i, None)
    }

    /// Like [`Self::equip_from_slot`], into `target` when given (a ring into the second ring slot).
    pub(super) fn equip_from_slot_to(&mut self, who: Who, i: usize, target: Option<EquipSlot>) -> bool {
        let Some(item) = self.sheet(who).and_then(|s| s.inventory.slots.get(i)?.as_ref()).map(|s| s.item.clone()) else { return false };
        if self.keeps_gear(who, "{} can't wear gear.") {
            return false;
        }
        let slot = self.project.db.slot_of(&item);
        if let Err(why) = slot.map_or(Ok(()), |s| self.fight_object_use(who, s, &item)) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return false;
        }
        self.keeping_room(who, |g| g.equip_from_slot_now(who, i, target))
    }

    /// Changing gear in a fight, on one's own turn (the SRD's object interaction): drawing or stowing a weapon is free
    /// once a turn, the next takes the action; a shield takes the action; armor, clothing and helmets take minutes. Free
    /// outside fights and for events and scripts.
    pub(super) fn fight_object_use(&mut self, who: Who, slot: EquipSlot, item: &str) -> Result<(), &'static str> {
        if self.events.runner.busy() {
            return Ok(());
        }
        let Some(c) = self.fight.as_ref() else { return Ok(()) };
        if c.current().who != who || c.current().ai {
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

    fn equip_from_slot_now(&mut self, who: Who, i: usize, target: Option<EquipSlot>) -> bool {
        let Some(stack) = self.sheet(who).and_then(|s| s.inventory.slots.get(i).cloned().flatten()) else { return false };
        let Some(mut slot) = self.project.db.slot_of(&stack.item) else { return false };
        if slot == EquipSlot::Ammo {
            return self.equip_ammo_from(who, i);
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
        let Some(gear) = self.gear(who) else { return false };
        // A ring: the slot asked for, else the first free ring slot.
        if slot == EquipSlot::Ring {
            slot = match target {
                Some(EquipSlot::Ring2) => EquipSlot::Ring2,
                Some(_) => EquipSlot::Ring,
                None if gear.ring.is_some() && gear.ring2.is_none() => EquipSlot::Ring2,
                None => EquipSlot::Ring,
            };
        }
        // A two-handed weapon and something in the left hand don't go together: the other one
        // goes back into the bag first.
        if let Some(other) = crate::hands::hand_conflict(&self.project.db, gear, &stack.item, slot) {
            let name = |g: &Self, id: &str| g.project.db.item(id).map_or(id.to_string(), |d| d.name.clone());
            let (new, old) = (name(self, &stack.item), gear.item(other).map(|id| name(self, id)).unwrap_or_default());
            if !self.unequip_now(who, other, who, None) {
                self.ui.toast(format!("No room to put the {old} away"));
                return false;
            }
            let why = if slot == EquipSlot::Weapon { format!("The {new} needs both hands") } else { format!("Both hands were on the {old}") };
            self.ui.toast(format!("{why}: {old} put away"));
        }
        // (A stack of none, as a save or a script may leave one, has nothing to take.)
        let Some(s) = self.sheet_mut(who) else { return false };
        let Some(one) = s.inventory.take_from_slot(i, Some(1)) else {
            crate::say!(Game, "inventory slot {} holds no {} to put on (a stack of {})", i + 1, stack.item, stack.count);
            return false;
        };
        if let Some(old) = s.equipment.slot_mut(slot).replace(one) {
            if s.inventory.slots[i].is_none() {
                s.inventory.slots[i] = Some(old);
            } else if s.inventory.add_stack(old.clone()) > 0 {
                // No room for the old item: undo.
                if let Some(new) = s.equipment.slot_mut(slot).replace(old) {
                    s.inventory.add_stack(new);
                }
                self.say_bag_full(who);
                return false;
            }
        }
        let name = self.project.db.item(&stack.item).map_or(stack.item.clone(), |d| d.name.clone());
        self.say_equipped(who, &name);
        true
    }

    /// `who`'s bag has no room: "Inventory full", "Fenwick's bag is full."
    pub(super) fn say_bag_full(&mut self, who: Who) {
        let line = match self.who_index(who) {
            Some(i) => crate::lang::tr_ui("{}'s bag is full.").replacen("{}", &self.display_name(i), 1),
            None => "Inventory full".into(),
        };
        self.ui.toast(line);
    }

    /// Puts the whole ammunition stack of slot `i` of `who`'s bag into its ammunition slot: onto the stack there when it is
    /// the same item (as much as fits), else in its place (the old stack goes into slot `i`).
    fn equip_ammo_from(&mut self, who: Who, i: usize) -> bool {
        let Some(stack) = self.sheet(who).and_then(|s| s.inventory.slots.get(i).cloned().flatten()) else { return false };
        let d = self.project.db.item(&stack.item);
        let (name, max) = (d.map_or(stack.item.clone(), |d| d.name.clone()), d.map_or(1, |d| d.max_stack.max(1)));
        let Some(s) = self.sheet_mut(who) else { return false };
        match s.equipment.ammo.as_mut() {
            Some(q) if q.item == stack.item && q.spent == stack.spent => {
                let n = stack.count.min(max.saturating_sub(q.count));
                if n == 0 {
                    self.ui.toast(format!("The {name} stack is full"));
                    return false;
                }
                q.count += n;
                s.inventory.take_from_slot(i, Some(n));
            }
            _ => {
                let Some(new) = s.inventory.take_from_slot(i, None) else {
                    crate::say!(Game, "inventory slot {} holds no {} to put on (a stack of {})", i + 1, stack.item, stack.count);
                    return false;
                };
                if let Some(old) = s.equipment.ammo.replace(new) {
                    s.inventory.slots[i] = Some(old);
                }
            }
        }
        self.say_equipped(who, &name);
        true
    }

    /// The ammunition `who`'s next shot takes for a weapon that shoots `weapon_ammo` (`Ranged::ammo`): (item, how many
    /// are left there, whether it is the ammunition slot's). The slot's stack when it fits the weapon, else the bag's:
    /// the weapon's own ammunition first, then other of its kind, plain before magic. None = none left (or `weapon_ammo`
    /// "").
    pub(super) fn next_ammo(&self, who: Who, weapon_ammo: &str) -> Option<(String, u32, bool)> {
        let db = &self.project.db;
        if let Some(q) = self.gear(who)?.ammo.as_ref().filter(|q| q.count > 0 && db.ammo_fits(&q.item, weapon_ammo)) {
            return Some((q.item.clone(), q.count, true));
        }
        let mut ids: Vec<String> = self.bag_ids(who).into_iter().filter(|id| db.ammo_fits(id, weapon_ammo)).collect();
        ids.sort_by_key(|id| (id != weapon_ammo, db.item(id).is_some_and(|d| d.magic.is_some()), db.item(id).map_or(0, |d| d.magic_bonus())));
        let id = ids.into_iter().next()?;
        let n = self.bag_count(who, &id);
        Some((id, n, false))
    }

    /// `ammo=` for status: the ammunition slot's stack (item:count, `-` = empty), and what the
    /// equipped weapon's next shot takes: `>item:left(slot|bag)`, `>none` when it has none left.
    pub(super) fn ammo_status(&self) -> String {
        let slot = self.world.hero.equipment.ammo.as_ref().map_or("-".to_string(), |s| format!("{}:{}", s.item, s.count));
        let weapon = self.world.hero.equipment.item(EquipSlot::Weapon).and_then(|id| self.project.db.item(id));
        match weapon.and_then(|d| d.weapon.as_ref()?.ranged.as_ref()).map(|r| r.ammo.clone()).filter(|a| !a.is_empty()) {
            Some(a) => match self.next_ammo(Who::HERO, &a) {
                Some((id, n, from_slot)) => format!("{slot}>{id}:{n}({})", if from_slot { "slot" } else { "bag" }),
                None => format!("{slot}>none"),
            },
            None => slot,
        }
    }

    /// Spends one piece of the ammunition [`Self::next_ammo`] picks for `who` (false = none left), counted for the search
    /// after the fight.
    pub(super) fn spend_ammo(&mut self, who: Who, weapon_ammo: &str) -> bool {
        let Some((id, _, from_slot)) = self.next_ammo(who, weapon_ammo) else { return false };
        if let Some(c) = self.fight.as_mut() {
            match c.shot.iter_mut().find(|s| s.0 == id) {
                Some(s) => s.1 += 1,
                None => c.shot.push((id.clone(), 1)),
            }
        }
        if !from_slot {
            self.bag_remove(who, &id, 1);
        } else if let Some(q) = self.worn_mut(who, EquipSlot::Ammo) {
            match q {
                Some(s) if s.count > 1 => s.count -= 1,
                _ => *q = None,
            }
            self.things_changed(who);
        }
        true
    }

    /// Whether the equipped weapon needs both hands.
    pub(super) fn two_handed_equipped(&self) -> bool {
        self.current_weapon().is_some_and(|w| w.has(crate::defs::WeaponProperty::TwoHanded))
    }

    /// Equips the first stack of `item` in `who`'s bag.
    pub(super) fn equip_item(&mut self, who: Who, item: &str) -> bool {
        self.equip_item_to(who, item, None)
    }

    /// Equips the first stack of `item` in `who`'s bag into `slot` when given (a light weapon into the left hand, a ring
    /// into the second ring slot; [`crate::hands::slot_takes`]), else into its own slot.
    pub(super) fn equip_item_to(&mut self, who: Who, item: &str, slot: Option<EquipSlot>) -> bool {
        match self.sheet(who).and_then(|s| s.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == item))) {
            Some(i) => self.equip_from_slot_to(who, i, slot),
            None => false,
        }
    }

    /// Takes off what `who` wears in `slot`; `to` = preferred slot of its bag.
    pub(super) fn unequip(&mut self, who: Who, slot: EquipSlot, to: Option<usize>) -> bool {
        self.unequip_into(who, slot, who, to)
    }

    /// [`Self::unequip`] straight into the bag of another of the party (dragged there).
    pub(super) fn unequip_into(&mut self, who: Who, slot: EquipSlot, other: Who, to: Option<usize>) -> bool {
        let Some(item) = self.worn(who, slot).map(str::to_string) else { return false };
        if self.keeps_gear(who, "{} keeps what it wears.") {
            return false;
        }
        if let Err(why) = self.fight_object_use(who, slot, &item) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return false;
        }
        self.keeping_room(who, |g| g.unequip_now(who, slot, other, to))
    }

    /// `owner`: whose bag it goes into.
    fn unequip_now(&mut self, who: Who, slot: EquipSlot, owner: Who, to: Option<usize>) -> bool {
        let Some(stack) = self.gear(who).and_then(|g| g.get(slot).cloned()) else { return false };
        let Some(inv) = self.sheet_mut(owner).map(|s| &mut s.inventory) else { return false };
        let placed = match to {
            Some(j) if inv.slots.get(j).is_some_and(|s| s.is_none()) => {
                inv.slots[j] = Some(stack.clone());
                true
            }
            _ => inv.space_for(&stack.item) >= stack.count && inv.add_stack(stack.clone()) == 0,
        };
        if !placed {
            self.say_bag_full(owner);
            return false;
        }
        if let Some(s) = self.sheet_mut(who) {
            *s.equipment.slot_mut(slot) = None;
        }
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
            if self.unequip(Who::HERO, EquipSlot::Weapon, None) {
                self.ui.toast("Weapon: bare hands".into());
            }
        } else {
            self.equip_item(Who::HERO, &next);
        }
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
