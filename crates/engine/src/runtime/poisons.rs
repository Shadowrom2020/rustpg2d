//! The SRD's poisons in play (`srd/poisons.rs`): using an injury or contact poison coats the
//! user's weapon (the hero's or a party member's own, 0.44; or ammunition; in a fight a Bonus Action, SRD 5.2.1); the next hit with it
//! delivers the dose (`deliver_coating` after a fight's hit). *Expose to poison* (`Action::Poison`, `poison()`) gives any poison to the
//! hero or a character: a Constitution save (with advantage from Antitoxin, Protection from
//! Poison or a dwarf's resilience), the damage and the conditions.

use super::turns::Who;
use super::Game;
use crate::srd::conditions::{self, Buff, Condition};

/// The source of an unconsciousness from a poison: damage ends it.
const POISON_SLEEP: &str = "poison";
use crate::srd::poisons::{Coating, PoisonDef};
use crate::srd::{DamageType, Mode};

/// The source prefix of an unconsciousness a hit ends (Sleep's).
pub(super) const WAKE_ON_HIT: &str = "wake:";

impl Game {
    /// The poison of item `item`, if it is one.
    fn poison_of(&self, item: &str) -> Option<PoisonDef> {
        self.project.db.item(item).and_then(|d| d.poison.clone())
    }

    /// `who` (the hero, a party member: 0.44) uses `item`: an injury or contact poison coats the weapon in its hand
    /// (slashing or piercing) or, for a weapon that shoots, its ammunition (Basic Poison: three pieces). In a fight it is
    /// the turn's Bonus Action (SRD 5.2.1). True = the use was this (done or refused with a message).
    pub(super) fn coat_with(&mut self, who: Who, item: &str) -> bool {
        let Some(p) = self.poison_of(item).filter(|p| p.kind.coats()) else { return false };
        let db = &self.project.db;
        let weapon = self.weapon_of(who);
        let w = weapon.as_deref().and_then(|id| db.item(id)).and_then(|d| d.weapon.clone());
        let ammo = w.as_ref().is_some_and(|w| w.ranged.as_ref().is_some_and(|r| !r.ammo.is_empty()));
        let on = match (&weapon, &w) {
            // A bow or crossbow: the ammunition it shoots next.
            (Some(_), Some(w)) if ammo => w.ranged.as_ref().and_then(|r| self.ammo_of(who, &r.ammo)),
            (Some(id), Some(w)) if matches!(w.damage_type, Some(DamageType::Piercing | DamageType::Slashing)) => Some(id.clone()),
            _ => None,
        };
        let Some(on) = on else {
            self.ui.toast(crate::lang::tr_ui("Nothing to coat: hold a piercing or slashing weapon, or one with ammunition.").into_owned());
            return true;
        };
        // In a fight it is the turn's Bonus Action (SRD 5.2.1: injury poison "can be applied as a
        // Bonus Action").
        if let Err(why) = self.fight_bonus_item_use_by(who) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return true;
        }
        let more = if ammo { p.ammunition.saturating_sub(1) } else { 0 };
        let coating = Coating { poison: item.into(), on: on.clone(), left: (p.minutes > 0.0).then_some(p.minutes * 60.0), more };
        match self.who_index(who) {
            Some(i) => self.loaded.entities[i].coating = Some(coating),
            None => self.world.hero.coating = Some(coating),
        }
        if self.fight.is_some() {
            let name = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name));
            self.fight_log(format!("{}: {} ({})", self.who_name(who), name, crate::lang::tr_ui("Bonus action")));
        }
        self.bag_take(who, item, 1);
        let name = crate::lang::tr(&self.project.db.item(&on).map_or(on.clone(), |d| d.name.clone())).to_string();
        let said = match who {
            Who::Player => crate::lang::tr_ui("You coat your {}.").replacen("{}", &name, 1),
            w => crate::lang::tr_ui("{} coats the {}.").replacen("{}", &self.who_name(w), 1).replacen("{}", &name, 1),
        };
        self.ui.toast(said);
        true
    }

    /// The weapon in `who`'s hand (its item).
    fn weapon_of(&self, who: Who) -> Option<String> {
        match self.who_index(who) {
            Some(i) => self.loaded.entities[i].equipment.item(crate::defs::EquipSlot::Weapon).map(str::to_string),
            None => self.world.hero.equipment.item(crate::defs::EquipSlot::Weapon).map(str::to_string),
        }
    }

    /// The ammunition `who` shoots next from a weapon that takes `weapon_ammo`: the hero's ([`Game::next_ammo`]), a
    /// member's ammunition slot, else the first that fits in its bag.
    fn ammo_of(&self, who: Who, weapon_ammo: &str) -> Option<String> {
        let Some(i) = self.who_index(who) else { return self.next_ammo(weapon_ammo).map(|(a, ..)| a) };
        let db = &self.project.db;
        let e = &self.loaded.entities[i];
        e.equipment.ammo.as_ref().filter(|q| q.count > 0 && db.ammo_fits(&q.item, weapon_ammo)).map(|q| q.item.clone()).or_else(|| e.inventory.iter().find(|s| s.count > 0 && db.ammo_fits(&s.item, weapon_ammo)).map(|s| s.item.clone()))
    }

    /// The poison on an attack made of `made_of` (the weapon, the ammunition shot): the coating's
    /// item when it is on one of them.
    pub(super) fn coated_attack(&self, made_of: &[String]) -> String {
        match &self.world.hero.coating {
            Some(c) if made_of.contains(&c.on) => c.poison.clone(),
            _ => String::new(),
        }
    }

    /// The poison on party member `who`'s attack `ranged` or not: its coating, when it is on the weapon in its hand (a
    /// melee attack) or on the ammunition it shoots (a ranged one), else "".
    pub(super) fn member_coated(&self, who: Who, ranged: bool) -> String {
        let Some(i) = self.who_index(who) else { return String::new() };
        let e = &self.loaded.entities[i];
        let Some(c) = &e.coating else { return String::new() };
        let weapon = e.equipment.item(crate::defs::EquipSlot::Weapon);
        let ammo = weapon.and_then(|id| self.project.db.item(id)).and_then(|d| d.weapon.as_ref()?.ranged.as_ref().map(|r| r.ammo.clone())).filter(|a| !a.is_empty());
        let on = match (&ammo, ranged) {
            (Some(a), true) => self.ammo_of(who, a),
            (None, false) => weapon.map(str::to_string),
            _ => None,
        };
        if on.as_deref() == Some(c.on.as_str()) {
            c.poison.clone()
        } else {
            String::new()
        }
    }

    /// `dt` seconds pass for the coating (frames outside fights, rounds on the hero's turns).
    pub(super) fn tick_coating(&mut self, dt: f32) {
        if self.world.hero.coating.as_mut().is_some_and(|c| !c.tick(dt)) {
            self.world.hero.coating = None;
            self.ui.toast(crate::lang::tr_ui("The poison on your weapon has dried.").into_owned());
        }
    }

    /// `dt` seconds pass for party member `who`'s coating (frames outside fights for every member, rounds on its turns).
    pub(super) fn tick_member_coating(&mut self, who: Who, dt: f32) {
        let Some(i) = self.who_index(who) else { return };
        if self.loaded.entities[i].coating.as_mut().is_some_and(|c| !c.tick(dt)) {
            self.loaded.entities[i].coating = None;
        }
    }

    /// Outside fights: every party member's coating dries as time passes.
    pub(super) fn tick_member_coatings(&mut self, dt: f32) {
        let coated: Vec<Who> = self.loaded.entities.iter().filter(|e| e.coating.is_some()).map(|e| Who::Npc(e.uid)).collect();
        for who in coated {
            self.tick_member_coating(who, dt);
        }
    }

    /// A hit with a coated weapon: the dose goes into `target` and the coating is used up (coated
    /// ammunition: one piece of it).
    pub(super) fn deliver_coating(&mut self, who: Who, target: Who, item: &str) {
        self.spend_coating_of(who, item);
        self.expose_to_poison(target, item, Some(who));
    }

    /// One hit's dose of `who`'s coating of poison `item` is spent (the hero's, a party member's).
    pub(super) fn spend_coating_of(&mut self, who: Who, item: &str) {
        let Some(i) = self.who_index(who) else { return self.spend_coating(item) };
        let e = &mut self.loaded.entities[i];
        match &mut e.coating {
            Some(c) if c.poison == item && c.more > 0 => c.more -= 1,
            Some(c) if c.poison == item => e.coating = None,
            _ => {}
        }
    }

    /// One hit's dose of the hero's coating of poison `item` is spent.
    pub(super) fn spend_coating(&mut self, item: &str) {
        match &mut self.world.hero.coating {
            Some(c) if c.poison == item && c.more > 0 => c.more -= 1,
            Some(c) if c.poison == item => self.world.hero.coating = None,
            _ => {}
        }
    }

    /// How `who` saves against poison: with advantage from Antitoxin or Protection from Poison,
    /// and for the hero and a party member from a race that resists poison (a dwarf's, a stout halfling's resilience).
    pub(super) fn poison_save_mode(&self, who: Who) -> Mode {
        let buff = conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, Buff::PoisonSaves));
        let resists = |r: &crate::races::RaceDef| r.resistances.iter().any(|t| t.eq_ignore_ascii_case("poison"));
        let race = match who {
            Who::Player => self.player_race().is_some_and(|r| resists(&r)),
            // (A party member's race, 0.44.)
            Who::Npc(uid) => self.member_race(uid).is_some_and(|(r, _)| resists(&r)),
        };
        if buff || race {
            Mode::Advantage
        } else {
            Mode::Normal
        }
    }

    /// Gives poison `item` to `target` (`by`: who poisoned it, in a fight): its Constitution save,
    /// then the damage (half or none on a success) and the conditions of a failure. False = no
    /// such poison.
    pub(super) fn expose_to_poison(&mut self, target: Who, item: &str, by: Option<Who>) -> bool {
        let Some(p) = self.poison_of(item) else {
            eprintln!("[events] Expose to poison: '{item}' is no poison");
            return false;
        };
        // A bystander (`CharacterDef::combatant` off: no hit points) is left alone: no save, no
        // damage, no condition.
        if self.who_index(target).is_some_and(|i| self.loaded.entities[i].max_hp <= 0) {
            return true;
        }
        let name = self.who_name(target);
        // (Basic Poison: no save, its damage only.)
        let rec = if p.has_save() {
            self.poison_save = true;
            let rec = self.who_check(target, "con", p.dc, true);
            self.poison_save = false;
            rec
        } else {
            None
        };
        let saved = rec.as_ref().is_some_and(|r| r.success == Some(true));
        let missed_by = rec.as_ref().map_or(0, |r| (p.dc as i64 - r.total).max(0));
        let rolled = if p.damage.is_empty() { 0 } else { super::turns::roll_damage(&p.damage, false) };
        let (dmg, given) = p.outcome(rolled, saved, missed_by);
        if self.fight.is_some() {
            let poison = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name));
            let save_text = rec.as_ref().map_or(String::new(), |r| format!(", CON {}/{} {}", r.total, p.dc, crate::lang::tr_ui(if saved { "saved" } else { "failed" })));
            self.fight_log(format!("{name}: {poison}{save_text}{}", if dmg > 0 { format!(", {dmg}") } else { String::new() }));
        }
        if dmg > 0 {
            self.poison_damage(target, dmg, by);
        }
        // The hero passing out outside a fight sleeps it off: the hours go by at once.
        let out = given.iter().filter(|c| c.condition == Some(Condition::Unconscious)).map(|c| c.seconds).fold(0.0, f32::max);
        if target == Who::Player && self.fight.is_none() && out > 0.0 && !given.is_empty() {
            self.world.advance_hours(out / 3600.0);
            let hours = (out / 3600.0).round().max(1.0) as i64;
            self.ui.toast(crate::lang::tr_ui("You pass out and wake {} hours later.").replacen("{}", &hours.to_string(), 1));
            // (What lasted no longer than the sleep is over.)
            for spec in given.iter().filter(|c| c.seconds > out) {
                self.apply_player_effect(spec);
            }
            return true;
        }
        for spec in given {
            match target {
                Who::Player => self.apply_player_effect(&spec),
                Who::Npc(_) => {
                    if let Some(i) = self.who_index(target) {
                        self.apply_entity_effect(i, &spec);
                    }
                }
            }
            // (A poison's sleep: damage wakes it, `wake_poisoned`.)
            if spec.condition == Some(Condition::Unconscious) {
                if let Some(a) = self.who_conditions_mut(target).and_then(|l| l.iter_mut().find(|a| a.condition == Some(Condition::Unconscious) && a.source.is_empty())) {
                    a.source = POISON_SLEEP.into();
                }
            }
        }
        true
    }

    /// `who` took damage: asleep from a poison, it wakes.
    pub(super) fn wake_poisoned(&mut self, who: Who) {
        let woke = match self.who_conditions_mut(who) {
            Some(l) => {
                let before = l.len();
                l.retain(|a| !(a.condition == Some(Condition::Unconscious) && (a.source == POISON_SLEEP || a.source.starts_with(WAKE_ON_HIT))));
                l.len() < before
            }
            None => false,
        };
        if woke && self.fight.is_some() {
            let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui("wakes up"));
            self.fight_log(line);
        }
    }

    /// Poison damage to `target`: in a fight the turns' damage, outside one the hero's or the
    /// character's (through its defenses).
    fn poison_damage(&mut self, target: Who, dmg: i32, by: Option<Who>) {
        if self.fight.is_some() {
            self.combat_damage_parts(target, &[(dmg, Some(DamageType::Poison))], false, by, crate::srd::HitKind::Plain);
            return;
        }
        match target {
            Who::Player => {
                self.hurt_player_by(dmg, Some(DamageType::Poison));
            }
            Who::Npc(_) => {
                let Some(i) = self.who_index(target) else { return };
                let n = self.who_block(target).map_or(dmg, |b| b.defenses().apply(dmg, Some(DamageType::Poison)));
                if n > 0 {
                    self.damage_entity(i, n);
                }
            }
        }
    }

    /// *Expose to poison*: `target` is "player", "self" (the trigger's owner) or a character's
    /// name.
    pub(super) fn poison_named(&mut self, target: &str, owner: Option<u32>, item: &str) {
        let who = if target == "player" {
            Some(Who::Player)
        } else {
            self.entity_index(target, owner).map(|i| Who::Npc(self.loaded.entities[i].uid))
        };
        match who {
            Some(w) => {
                self.expose_to_poison(w, item, None);
            }
            None => eprintln!("[events] Expose to poison: no character '{target}' on this map"),
        }
    }

    /// `coating=` for status: `POISON>ITEM[xN][:SECONDSs]` (`xN`: hits it still delivers, when
    /// more than one) or `-`.
    pub(super) fn coating_status(&self) -> String {
        match &self.world.hero.coating {
            Some(c) => Self::coating_word(c),
            None => "-".into(),
        }
    }

    /// `membercoating=` for status: each party member's coating as `coating=` says it (`kit:POISON>ITEM`, comma
    /// separated; 0.44), `-` = none.
    pub(super) fn member_coating_status(&self) -> String {
        let v: Vec<String> = self.loaded.entities.iter().filter(|e| e.active && e.companion.is_some()).filter_map(|e| Some(format!("{}:{}", self.who_key(Who::Npc(e.uid)), Self::coating_word(e.coating.as_ref()?)))).collect();
        if v.is_empty() { "-".into() } else { v.join(",") }
    }

    fn coating_word(c: &Coating) -> String {
        let n = if c.more > 0 { format!("x{}", c.more + 1) } else { String::new() };
        match c.left {
            Some(l) => format!("{}>{}{n}:{:.0}s", c.poison, c.on, l.max(0.0)),
            None => format!("{}>{}{n}", c.poison, c.on),
        }
    }
}
