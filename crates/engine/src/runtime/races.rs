//! Races at runtime: the player's race (`WorldState.person.race`, merged with its parent race
//! for a subrace) sets the walking speed and the size; a new hero gets its SRD data (scores,
//! proficiencies, languages, resistances, the creator's choices and background:
//! [`crate::races::build_hero`]; the background's Origin feat and a race's feat with what was
//! chosen with them); characters whose body belongs to a race with a size are drawn and collide at
//! that size.

use std::collections::BTreeMap;
use std::rc::Rc;

use gfx::prelude::*;

use super::Game;
use crate::races::RaceDef;

/// Races merged with their parent races, worked out once (asked many times a frame).
#[derive(Default)]
pub(super) struct RaceCache {
    /// The player's merged race by id ([`Game::player_race`]).
    pub(super) hero: std::cell::RefCell<Option<(String, Option<std::rc::Rc<crate::races::RaceDef>>)>>,
    /// Party members' races merged with their parent races, by id (`Game::member_race`: asked many times a frame).
    pub(super) members: std::cell::RefCell<std::collections::HashMap<String, Option<std::rc::Rc<crate::races::RaceDef>>>>,
}

/// What the creator chose (a new game without the creator: the player character's race only).
#[derive(Clone, Debug, Default)]
pub(super) struct HeroChoices {
    pub race: String,
    /// Base scores before racial bonuses (`None` = the project's *Rules*).
    pub base: Option<crate::srd::Abilities>,
    pub choices: BTreeMap<String, Vec<String>>,
    pub background: String,
    /// The class ("" = none) and the class skills picked.
    pub class: String,
    pub class_skills: Vec<String>,
    /// Level 1's class choices made in the creator (feature -> option ids, `cantrips` / `spells`
    /// for the spells picked); empty = the level-up window asks.
    pub level_picks: BTreeMap<String, Vec<String>>,
    /// The starter store's purchases and the gold left (copper pieces) instead of the class's
    /// equipment (`None` = the equipment).
    pub store: Option<(Vec<(String, u32)>, u32)>,
    /// The background's gold instead of its equipment.
    pub background_gold: bool,
    /// The feats the hero starts with: the background's Origin feat, a race's (a human's
    /// Versatile), with what was chosen with them.
    pub feats: Vec<crate::feats::TakenFeat>,
}

/// Takes out of a background's starting equipment (`second`) what the class's gives too, one each: a wizard and sage needs no
/// second robe, staff or book. Only gear: food, packs, ammunition and coins are used up, and a thing either set gives several
/// of (daggers to throw) is meant by number. `bought`: what the creator's store sold instead of the class's equipment; only what
/// is of that equipment counts (a second thing bought on purpose stays).
pub(super) fn give_once(db: &crate::defs::Database, class: &crate::classes::ClassDef, bought: Option<&[(String, u32)]>, second: &mut Vec<crate::inventory::ItemStack>) {
    let ammo = crate::item_category::ammo_of(db);
    let one = |item: &str| class.equipment.iter().filter(|s| s.item == item).map(|s| s.count).sum::<u32>() == 1 && bought.is_none_or(|b| b.iter().any(|(i, n)| i == item && *n == 1));
    let used_up = |item: &str| db.item(item).is_none_or(|d| d.consumable || d.coin_cp > 0 || ammo.contains(item));
    second.retain(|s| !(s.count == 1 && one(&s.item) && !used_up(&s.item)));
}

impl Game {
    /// The player's race, merged with its parent race (cached until the race changes).
    pub(super) fn player_race(&self) -> Option<Rc<RaceDef>> {
        let id = &self.world.person.race;
        if id.is_empty() {
            return None;
        }
        let mut cache = self.races.hero.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| k != id) {
            *cache = Some((id.clone(), self.project.db.race_full(id).map(Rc::new)));
        }
        cache.as_ref().and_then(|(_, r)| r.clone())
    }

    /// The player's race at the start of a game (no creator): its SRD data, full HP, its size.
    pub(super) fn begin_as_race(&mut self, race: &str) {
        self.begin_as_hero(HeroChoices { race: race.to_string(), ..Default::default() });
    }

    /// A new hero: race, scores, proficiencies, languages, resistances, choices and background
    /// (with its starting equipment), then full HP, the race's size and its faction's greetings.
    pub(super) fn begin_as_hero(&mut self, c: HeroChoices) {
        self.world.person.race = c.race.clone();
        self.world.person.race_parent = self.project.db.race(&c.race).map(|r| r.parent.clone()).unwrap_or_default();
        let race = self.player_race();
        let mut background = self.project.db.background(&c.background).cloned();
        if let (Some(b), Some(cl)) = (&mut background, self.project.db.class(&c.class)) {
            give_once(&self.project.db, cl, c.store.as_ref().map(|(bought, _)| &bought[..]), &mut b.equipment);
        }
        let hero = crate::races::build_hero(race.as_deref(), &self.project.config.rules, c.base, &c.choices, background.as_ref(), Some(&self.project.config.creation));
        *self.world.base_abilities_mut() = hero.abilities;
        self.world.person.proficiencies = hero.proficiencies;
        self.world.person.languages = hero.languages;
        self.world.person.resistances = hero.resistances;
        self.world.person.choices = c.choices;
        self.world.person.background = background.as_ref().map(|b| b.id.clone()).unwrap_or_default();
        match background.as_ref().filter(|b| c.background_gold && b.gold > 0) {
            Some(b) => {
                self.give_cp(b.gold * 100);
            }
            None => {
                for s in background.iter().flat_map(|b| b.equipment.iter()).filter(|s| !s.item.is_empty() && s.count > 0) {
                    self.world.give_item(&s.item, s.count);
                }
            }
        }
        // The background's Origin feat and a race's (with what was chosen with them; a feat's
        // increase raises the scores).
        for f in &c.feats {
            if self.project.db.feat(&f.id).is_none() {
                crate::say!(Feats, "no feat '{}'", f.id);
                continue;
            }
            crate::feats::raise(&self.project.db, self.world.base_abilities_mut(), &f.as_picks());
            self.world.person.feats.push(f.clone());
        }
        // The class: its proficiencies, the skills picked, its starting equipment; level 1's
        // choices wait for the level-up window.
        if !c.class.is_empty() {
            self.set_class(super::who::Who::HERO, &c.class, 0);
            for s in &c.class_skills {
                self.world.set_proficient(s, true);
            }
            // (Bought in the creator's store instead: the purchases and the gold left.)
            let gear: Vec<(String, u32)> = match &c.store {
                Some((bought, _)) => bought.clone(),
                None => self.project.db.class(&c.class).map(|cl| cl.equipment.iter().filter(|s| !s.item.is_empty() && s.count > 0).map(|s| (s.item.clone(), s.count)).collect()).unwrap_or_default(),
            };
            for (item, n) in &gear {
                self.world.give_item(item, *n);
            }
            self.wear_starting_gear(gear.iter().map(|(i, _)| i.as_str()));
            // (Without a store: the gold that comes with the class's equipment.)
            let gold = c.store.as_ref().map_or_else(|| self.project.db.class(&c.class).map_or(0, |cl| cl.equipment_gold * 100), |(_, gold)| *gold);
            if gold > 0 {
                self.give_cp(gold);
            }
            // Level 1's choices made in the creator: no level-up window for them.
            if !c.level_picks.is_empty() {
                self.apply_level_picks("player", "", c.level_picks.clone());
                self.world.party.levelups.retain(|p| !(p.who == "player" && p.level == 1));
            }
        }
        self.refresh_training();
        self.init_skills(false);
        self.world.hero.hp = Some(self.player_max_hp());
        self.refresh_player_size();
        // The race's faction decides who greets and who attacks.
        self.refresh_hostility();
    }

    /// A new hero's starting gear (bought in the creator's store or the class's kit) put on where
    /// the slot is free: armor, then a weapon, then a shield beside a one-handed weapon.
    pub(super) fn wear_starting_gear<'a>(&mut self, items: impl Iterator<Item = &'a str>) {
        use crate::defs::EquipSlot;
        let mut items: Vec<&str> = items.collect();
        // (The class's kit names its main weapon first: bought in the store, the kit's order wins.)
        if let Some(kit) = self.hero_class().map(|c| c.equipment.iter().map(|s| s.item.clone()).collect::<Vec<_>>()) {
            items.sort_by_key(|i| kit.iter().position(|k| k == i).unwrap_or(usize::MAX));
        }
        let (armor, weapon, shield) = starting_wear(&self.project.db, &items);
        if let Some(a) = armor.filter(|_| self.world.hero.equipment.item(EquipSlot::Body).is_none()) {
            self.equip_item(super::who::Who::HERO, &a);
        }
        if let Some(w) = weapon.filter(|_| self.world.hero.equipment.item(EquipSlot::Weapon).is_none()) {
            self.equip_item(super::who::Who::HERO, &w);
        }
        if let Some(s) = shield.filter(|_| self.world.hero.equipment.item(EquipSlot::Offhand).is_none()) {
            if !self.two_handed_equipped() {
                self.equip_item(super::who::Who::HERO, &s);
            }
        }
    }

    /// A new game without the character creator: the player character's definition makes the
    /// hero (its race was taken before: `prepare_world`), then the hero is an ordinary SRD
    /// character. Its stat block's ability scores are the hero's (as written: the race's bonuses
    /// aren't added again); its proficiencies, the languages it names, its damage resistances,
    /// immunities, vulnerabilities and condition immunities are added; its speed, darkvision and
    /// senses are the hero's own (`HeroOwn`), and its hit points the hero's maximum at the start
    /// (kept as the difference to what the rules give, so levels add the hit die and CON to it).
    /// Its class (subclass and choices: ability score improvements raise the scores, `cantrips` /
    /// `spells` are learned) at its level, with the experience of that level; the levels whose
    /// choices it doesn't make wait for the level-up window. Armor class follows the worn gear
    /// and the class as for any hero; the stat block's AC, attacks, challenge, actions and
    /// spellcasting are a monster's and stay unused.
    pub(super) fn begin_as_player_definition(&mut self) {
        let Some(d) = self.project.db.character(&self.project.config.player).cloned() else { return };
        if d.stats.is_none() && d.class.is_none() {
            return;
        }
        if let Some(b) = &d.stats {
            *self.world.base_abilities_mut() = b.abilities;
            for p in &b.proficiencies {
                self.world.set_proficient(p, true);
            }
            // (The plain damage types also where scripts ask: `has_resistance`.)
            self.world.person.resistances.extend(b.resistances.iter().filter_map(|r| crate::srd::DamageType::parse(r)).map(|t| t.id().to_string()));
            // The languages it names ("Common, Elvish").
            let said = b.languages.to_ascii_lowercase();
            self.world.person.languages.extend(crate::backgrounds::LANGUAGES.iter().filter(|(_, name)| said.contains(&name.to_ascii_lowercase())).map(|(id, _)| id.to_string()));
            self.world.person.own = crate::state::HeroOwn {
                max_hp: 0,
                walk_ft: b.speed_ft,
                darkvision_ft: b.darkvision_ft.max(super::turns::vision::sense_ft(&b.senses, "darkvision")),
                senses: b.senses.clone(),
                resistances: b.resistances.clone(),
                immunities: b.immunities.clone(),
                vulnerabilities: b.vulnerabilities.clone(),
                condition_immunities: b.condition_immunities.clone(),
            };
        }
        if let Some(hc) = d.class.as_ref().filter(|hc| !hc.class.is_empty()) {
            let Some(c) = self.project.db.class(&hc.class).cloned() else {
                crate::say!(Classes, "the player character's class '{}' doesn't exist", hc.class);
                return self.finish_defined_hero(d.stats.as_ref().map(|b| b.hp));
            };
            let level = d.level.max(1);
            self.world.hero.level = level;
            self.world.hero.xp = self.world.hero.xp.max(self.project.config.progression.xp_for_level(level));
            self.world.hero.class = Some(crate::classes::HeroClass { class: hc.class.clone(), subclass: hc.subclass.clone(), ..Default::default() });
            // (A new hero chooses its first prepared spells freely.)
            self.world.hero.prepare_swaps = crate::classes::ANY_SWAPS;
            // The choices it makes (subclass, features, ability scores, spells), then the levels
            // still asking for some.
            self.apply_level_picks("player", "", hc.picks.clone());
            let spells_given = hc.picks.contains_key("cantrips") || hc.picks.contains_key("spells");
            // (The window asks only for what the definition leaves open: its picks stay.)
            let mut given: Vec<String> = hc.picks.keys().cloned().collect();
            if spells_given {
                given.extend(["cantrips".to_string(), "spells".to_string()]);
            }
            for l in 1..=level {
                let open = Self::level_choices(&c, l).iter().any(|(f, _)| if f == "subclass" { hc.subclass.is_empty() } else { !hc.picks.contains_key(f) });
                if open || (!spells_given && Self::spell_gains(&c, l) != (0, 0)) {
                    self.world.party.levelups.push(crate::state::PendingLevel { who: "player".into(), level: l, given: given.clone(), ..Default::default() });
                }
            }
        }
        self.finish_defined_hero(d.stats.as_ref().map(|b| b.hp));
    }

    /// After the hero's class, level or scores changed at the start: training, the maximum hit
    /// points the stat block set (`hp`), full hit points.
    fn finish_defined_hero(&mut self, hp: Option<i32>) {
        self.refresh_training();
        self.init_skills(false);
        // (A game without combat has no hit points to set.)
        if let Some(hp) = hp.filter(|hp| *hp > 0 && self.combat.enabled()) {
            self.world.person.own.max_hp = 0;
            self.world.person.own.max_hp = hp - self.player_max_hp();
        }
        self.world.hero.hp = Some(self.player_max_hp());
    }

    /// The hero's darkvision in feet (0 = none).
    pub(super) fn darkvision_ft(&self) -> u32 {
        // (Or from an item: Goggles of Night; or a spell: Darkvision.)
        let items = self.hero_traits().map_or(0, |t| t.darkvision_ft);
        let spell = crate::srd::conditions::buffs(&self.world.hero.effects)
            .filter_map(|b| if let crate::srd::conditions::Buff::Sense { sense: crate::srd::conditions::Sense::Darkvision, feet } = b { Some(*feet) } else { None })
            .max()
            .unwrap_or(0);
        // (And the game's creator's own for the hero.)
        self.player_race().map_or(0, |r| r.darkvision_ft).max(items).max(spell).max(self.world.person.own.darkvision_ft)
    }

    /// The player's hitbox at their body's size (the player character's hitbox × the size of the
    /// race their body belongs to).
    pub(super) fn refresh_player_size(&mut self) {
        let base = self.project.db.character(&self.project.config.player).map_or(vec2(self.ts() * 0.75, self.ts() * 0.5), |c| vec2(c.hitbox[0], c.hitbox[1]));
        let size = self.player_appearance().map_or(1.0, |a| self.look_size(&a));
        self.player_mut().hitbox = base * size;
    }

    /// `race=` for `status`: the player's race and its effect, its size category and the traits
    /// that act for the hero now ("-" without one).
    pub(super) fn race_status(&self) -> String {
        match self.player_race() {
            Some(r) => {
                let traits: Vec<&str> = r.active_traits(&self.world.person.choices, self.world.player_level()).map(|t| t.id.as_str()).collect();
                format!("{}(walk{},hp{:+}/level,size{},{},traits:{})", r.id, r.walk_feet(), r.hp_per_level, self.player_appearance().map_or(1.0, |a| self.look_size(&a)), r.size_of(&self.world.person.choices), if traits.is_empty() { "-".to_string() } else { traits.join("+") })
            }
            None => "-".into(),
        }
    }

    /// `sheet=` for `status`: race|scores|bg:background|lang:…|res:…|dv:feet|speed:feet|choices|
    /// level:N|ac:N|hp:now/max|hd:left/level|cond:poisoned:4.0+exhaustion2.
    pub(super) fn sheet_status(&self) -> String {
        let w = &self.world;
        let join = |s: &std::collections::BTreeSet<String>| s.iter().cloned().collect::<Vec<_>>().join(",");
        let race = self.player_race();
        let choices: Vec<String> = w.person.choices.iter().map(|(k, v)| format!("{k}={}", v.join("+"))).collect();
        format!(
            "{}|{}|bg:{}|lang:{}|res:{}|dv:{}|speed:{}|choices:{}|level:{}|ac:{}|init:{}|hp:{}/{}|hd:{}/{}|cond:{}",
            if w.person.race.is_empty() { "-" } else { &w.person.race },
            w.person.abilities.text(),
            if w.person.background.is_empty() { "-" } else { &w.person.background },
            join(&w.person.languages),
            join(&w.person.resistances),
            race.as_ref().map_or(0, |r| r.darkvision_ft).max(w.person.own.darkvision_ft),
            self.hero_speed_ft(),
            choices.join(";"),
            w.player_level(),
            self.armor_class(),
            crate::srd::abilities::signed(self.hero_initiative_bonus() as i64),
            self.hp(),
            self.player_max_hp(),
            self.hit_dice_count(super::who::Who::HERO).0,
            w.player_level(),
            crate::srd::conditions::describe(&w.hero.effects).join("+")
        )
    }
}

/// What of a new hero's starting gear it puts on: (body armor, weapon, shield), the first of each.
pub(super) fn starting_wear(db: &crate::defs::Database, items: &[&str]) -> (Option<String>, Option<String>, Option<String>) {
    use crate::defs::{ArmorCategory, EquipSlot};
    let shield = |id: &str| db.item(id).and_then(|d| d.armor.as_ref()).is_some_and(|a| a.category == Some(ArmorCategory::Shield));
    let armor = items.iter().find(|i| db.slot_of(i) == Some(EquipSlot::Body) && !shield(i)).map(|s| s.to_string());
    let weapon = items.iter().find(|i| db.slot_of(i) == Some(EquipSlot::Weapon) && db.item(i).is_some_and(|d| d.weapon.is_some())).map(|s| s.to_string());
    let shield = items.iter().find(|i| shield(i)).map(|s| s.to_string());
    (armor, weapon, shield)
}

#[cfg(test)]
mod tests {
    /// The creator's store: what is bought is worn where it belongs (armor, the first weapon, a
    /// shield); packs and the rest stay in the bag.
    #[test]
    fn starting_gear_is_worn() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).expect("the example loads");
        let db = &project.db;
        let pick = |want: &dyn Fn(&crate::defs::ItemDef) -> bool| db.items.iter().find(|d| want(d)).map(|d| d.id.clone()).expect("an item of that kind");
        let shield = pick(&|d| d.armor.as_ref().is_some_and(|a| a.category == Some(crate::defs::ArmorCategory::Shield)));
        let mail = pick(&|d| d.armor.as_ref().is_some_and(|a| a.category == Some(crate::defs::ArmorCategory::Heavy)));
        let sword = pick(&|d| d.weapon.is_some() && db.slot_of(&d.id) == Some(crate::defs::EquipSlot::Weapon));
        let other = pick(&|d| d.armor.is_none() && d.weapon.is_none());
        let items = [other.as_str(), shield.as_str(), sword.as_str(), mail.as_str()];
        assert_eq!(super::starting_wear(db, &items), (Some(mail), Some(sword), Some(shield)));
        assert_eq!(super::starting_wear(db, &[other.as_str()]), (None, None, None));
    }
}
