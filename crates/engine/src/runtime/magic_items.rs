//! Magic items at runtime (`ItemDef::magic`, `srd/magic_items.rs`): which items work (worn or
//! held, attuned when they need it), attunement (at most three; an hour outside fights), their
//! effects folded into the traits the numbers read, ability scores raised by items, charges on
//! the stacks (`ItemStack::spent`) and their return at dawn, what using an item does (its spell
//! parts), and spells cast from items.

use crate::classes::{BonusTo, ClassTraits, FeatureEffect};
use crate::defs::{EquipSlot, ItemDef};
use crate::skills::{SpellDef, SpellRange};
use crate::srd::magic_items::ItemSpell;
use crate::srd::Ability;

use super::who::Who;
use super::Game;

/// The slots whose items work while equipped (not the tool, which is only held while used).
const WORKING: [EquipSlot; 13] = [
    EquipSlot::Clothing,
    EquipSlot::Head,
    EquipSlot::Body,
    EquipSlot::Weapon,
    EquipSlot::Offhand,
    EquipSlot::Back,
    EquipSlot::Neck,
    EquipSlot::Cloak,
    EquipSlot::Belt,
    EquipSlot::Feet,
    EquipSlot::Hands,
    EquipSlot::Ring,
    EquipSlot::Ring2,
];

/// A spell an item casts, as the Cast window offers it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::runtime) struct ItemCast {
    pub item: String,
    pub spell: ItemSpell,
    /// The slot level it is cast at and the charges that costs.
    pub slot: u32,
    pub charges: u32,
}

impl Game {
    // ------------------------------------------------------------------ what works

    /// The magic items `who` is attuned to.
    pub(super) fn attuned_of(&self, who: Who) -> Vec<String> {
        self.sheet(who).map_or(Vec::new(), |s| s.attuned.clone())
    }

    /// Whether `who` is attuned to `item`.
    pub(super) fn is_attuned(&self, who: Who, item: &str) -> bool {
        self.sheet(who).is_some_and(|s| s.attuned.iter().any(|a| a == item))
    }

    /// The magic items working for `who`: equipped (a weapon in hand, armor, rings…), attuned
    /// when they need it.
    pub(super) fn magic_in_effect(&self, who: Who) -> Vec<&ItemDef> {
        let Some(eq) = self.gear(who) else { return Vec::new() };
        let attuned = self.attuned_of(who);
        WORKING
            .iter()
            .filter_map(|s| eq.item(*s))
            .filter_map(|id| self.project.db.item(id))
            .filter(|d| d.magic.is_some() && (!d.needs_attunement() || attuned.contains(&d.id)))
            .collect()
    }

    /// The passive effects of `who`'s working magic items.
    pub(super) fn item_effects(&self, who: Who) -> Vec<FeatureEffect> {
        self.magic_in_effect(who).into_iter().flat_map(|d| d.magic.as_ref().map(|m| m.effects.clone()).unwrap_or_default()).collect()
    }

    /// Class traits plus the items' effects: None only without a class and without item effects.
    pub(super) fn with_items(&self, who: Who, class: Option<ClassTraits>, level: u32) -> Option<ClassTraits> {
        let effects = self.item_effects(who);
        if effects.is_empty() {
            return class;
        }
        let mut t = class.unwrap_or_else(|| ClassTraits { level, ..ClassTraits::plain() });
        t.add_effects(&effects, None, "");
        Some(t)
    }

    /// A flat bonus from `who`'s items (and features).
    pub(super) fn bonus_of(&self, who: Who, to: BonusTo) -> i32 {
        self.who_traits(who).map_or(0, |t| t.bonus(to))
    }

    /// The +N of an item (its `magic.bonus`; 0 = none or not attuned when it must be).
    pub(super) fn item_bonus(&self, who: Who, item: &str) -> i32 {
        let Some(d) = self.project.db.item(item) else { return 0 };
        if d.needs_attunement() && !self.is_attuned(who, item) {
            return 0;
        }
        d.magic_bonus()
    }

    /// The hero's ability scores raised by items and buffs (a Belt of Giant Strength's 21, a
    /// potion's): `world.abilities` holds the raised scores while `ability_base` keeps the base.
    /// Once a frame.
    pub(super) fn refresh_item_abilities(&mut self) {
        let mut floors: Vec<(Ability, i32)> = self.item_effects(Who::HERO).into_iter().filter_map(|e| if let FeatureEffect::AbilityScore { ability, score } = e { Some((ability, score)) } else { None }).collect();
        floors.extend(crate::srd::conditions::buffs(&self.world.hero.effects).filter_map(|b| if let crate::srd::conditions::Buff::AbilityScore { ability, score } = b { Some((*ability, *score)) } else { None }));
        let base = self.world.person.ability_base.unwrap_or(self.world.person.abilities);
        if floors.is_empty() {
            if let Some(b) = self.world.person.ability_base.take() {
                self.world.person.abilities = b;
            }
            return;
        }
        let mut raised = base;
        for (a, s) in floors {
            if raised.score(a) < s {
                raised.set(a, s);
            }
        }
        self.world.person.ability_base = Some(base);
        self.world.person.abilities = raised;
    }

    /// Once a frame: ability scores raised by items, dawn, and the training (save advantages,
    /// checks with advantage, proficiencies) when the worn items or attunements changed.
    pub(super) fn update_magic_items(&mut self) {
        self.end_unworn();
        self.refresh_item_abilities();
        self.check_dawn();
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for s in self.world.hero.equipment.stacks() {
            s.item.hash(&mut h);
        }
        self.world.hero.attuned.hash(&mut h);
        let key = h.finish();
        if key != self.seen.magic {
            self.seen.magic = key;
            self.refresh_training();
        }
    }

    // ------------------------------------------------------------------ attunement

    /// What an item's `attune_by` asks of `who`: every class it has levels in, its race, whether it casts spells.
    pub(super) fn attuner(&self, who: Who) -> crate::srd::magic_items::Attuner {
        let race = self.race_of(who).map_or(String::new(), |r| r.0.id.clone());
        crate::srd::magic_items::Attuner { classes: self.who_classes(who).into_iter().map(|c| c.0.class).collect(), race, caster: self.spellcasting(who).is_some() }
    }

    /// `who` attunes to `item` (carried or worn): an hour outside fights, at most three.
    pub(super) fn attune(&mut self, who: Who, item: &str) -> Result<(), &'static str> {
        let d = self.project.db.item(item).cloned().ok_or("No such item")?;
        if self.fight.is_some() {
            return Err("Not in a fight");
        }
        let by = self.attuner(who);
        by.attune(self.sheet_mut(who).ok_or("Only party members attune")?, item, d.magic.as_ref().filter(|m| m.attunement).map(|m| m.attune_by.as_slice()))?;
        // (The SRD: a short rest focused on the item.)
        self.pass_hours(1.0);
        self.refresh_training();
        let name = crate::lang::tr(&d.name);
        self.ui.toast(crate::lang::tr_ui("Attuned to {}").replacen("{}", &name, 1));
        // (A cursed item: its curse falls on whoever attunes, SRD 5.2.1 *Cursed Items*; `curse` says so.)
        if d.magic.as_ref().is_some_and(|m| m.cursed) {
            self.curse(who, item, 0.0);
        }
        Ok(())
    }

    /// `who` ends attunement to `item` (free); not to a cursed item while its curse holds.
    pub(super) fn end_attunement(&mut self, who: Who, item: &str) -> bool {
        if self.cursed_item_holds(who, item) {
            let line = crate::lang::tr_ui("A curse binds you to it.").into_owned();
            self.ui.toast(self.named(who, line));
            return false;
        }
        if !self.is_attuned(who, item) {
            return false;
        }
        if let Some(s) = self.sheet_mut(who) {
            s.attuned.retain(|a| a != item);
        }
        self.refresh_training();
        let name = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name));
        self.ui.toast(crate::lang::tr_ui("No longer attuned to {}").replacen("{}", &name, 1));
        true
    }

    /// Attune / end attunement, whichever applies (the key of the character window and of a party member's).
    pub(super) fn toggle_attunement(&mut self, who: Who, item: &str) {
        if self.is_attuned(who, item) {
            self.end_attunement(who, item);
        } else if let Err(why) = self.attune(who, item) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
    }

    // ------------------------------------------------------------------ charges

    /// The most charges left on one of `who`'s stacks of `item` (None: it has none / no charges).
    pub(super) fn charges_left(&self, who: Who, item: &str) -> Option<u32> {
        let max = self.project.db.item(item).map(|d| d.max_charges()).filter(|n| *n > 0)?;
        self.gear(who)?.stacks().chain(self.bag(who)).filter(|s| s.item == item).map(|s| max.saturating_sub(s.spent)).max()
    }

    /// Spends `n` charges of `who`'s `item` (the stack with the most left). The last charge of
    /// an item that can be destroyed rolls a d20: on a 1 it crumbles.
    pub(super) fn spend_charges(&mut self, who: Who, item: &str, n: u32) -> Result<(), &'static str> {
        let Some(d) = self.project.db.item(item).cloned() else { return Err("No such item") };
        let max = d.max_charges();
        let Some(s) = self.all_stacks_mut(who).into_iter().filter(|s| s.item == item).max_by_key(|s| max.saturating_sub(s.spent)) else { return Err("You don't have it") };
        let left = max.saturating_sub(s.spent);
        if left < n {
            return Err("No charges left");
        }
        s.spent = (s.spent + n).min(max);
        let crumbles = left == n && d.magic.as_ref().is_some_and(|m| m.destroy_on_last) && crate::srd::dice::die(20) == 1;
        // (A plain item's last use, a healer's kit's, uses it up.)
        if crumbles || (left == n && d.magic.is_none() && d.uses > 0) {
            s.count = s.count.saturating_sub(1);
            self.drop_empty(who);
        }
        if crumbles {
            self.ui.toast(crate::lang::tr_ui("The {} crumbles to dust").replacen("{}", &crate::lang::tr(&d.name), 1));
        }
        self.things_changed(who);
        Ok(())
    }

    /// Sets the charges left on the hero's first stack of `item` (scripts, the console).
    pub(super) fn set_charges(&mut self, item: &str, left: u32) -> bool {
        let max = self.project.db.item(item).map_or(0, |d| d.max_charges());
        let Some(s) = self.all_stacks_mut(Who::HERO).into_iter().find(|s| s.item == item) else { return false };
        s.spent = max.saturating_sub(left.min(max));
        true
    }

    /// Dawn: every charged item the hero and the party members carry regains its charges.
    pub(super) fn recharge_items(&mut self) {
        let db = &self.project.db;
        let members = self.world.party.members.iter_mut().map(|c| &mut c.sheet);
        for sheet in std::iter::once(&mut self.world.hero).chain(members) {
            for s in sheet.equipment.stacks_mut().chain(sheet.inventory.slots.iter_mut().flatten()).filter(|s| s.spent > 0) {
                if let Some(m) = db.item(&s.item).and_then(|d| d.magic.as_ref()) {
                    s.spent = m.recharged(s.spent, |dice| crate::srd::Expr::parse(dice).map(|e| e.roll(&crate::srd::dice::NoMods).total.max(0) as u32).unwrap_or(0));
                }
            }
        }
    }

    /// Recharges the items when the clock passed dawn (6:00) since the last check. Once a frame.
    pub(super) fn check_dawn(&mut self) {
        let dawn = ((self.world.total_hours() - 6.0) / 24.0).floor() as i64;
        match self.world.clock.last_dawn {
            Some(d) if dawn > d => {
                self.world.clock.last_dawn = Some(dawn);
                self.recharge_items();
                // (Monsters' slots and innate spells come back too.)
                self.skills.monster_spent.clear();
            }
            Some(_) => {}
            None => self.world.clock.last_dawn = Some(dawn),
        }
    }

    // ------------------------------------------------------------------ using

    /// The spell an item's use parts make (resolved like a spell on its user or target).
    pub(super) fn use_spell(d: &ItemDef) -> Option<SpellDef> {
        let m = d.magic.as_ref().filter(|m| !m.use_parts.is_empty())?;
        let mut s = SpellDef::fresh(&format!("item:{}", d.id));
        s.name = d.name.clone();
        s.level = 1;
        s.components = String::new();
        s.range = SpellRange::Touch;
        s.parts = m.use_parts.clone();
        s.duration_rounds = (m.use_seconds / crate::srd::conditions::ROUND).round() as u32;
        s.duration = String::new();
        Some(s)
    }

    /// The items `who` wears whose magic is used while worn (`MagicItem::use_worn`), each with whether it is on now and why it can't be
    /// used.
    pub(super) fn worn_uses(&self, who: Who) -> Vec<(String, bool, Option<&'static str>)> {
        let Some(eq) = self.gear(who) else { return Vec::new() };
        let worn = WORKING.iter().filter_map(|s| eq.item(*s)).filter_map(|id| self.project.db.item(id));
        worn.filter_map(|d| {
            let m = d.magic.as_ref().filter(|m| m.use_worn && !m.use_parts.is_empty())?;
            let on = self.use_is_on(who, d);
            let turn = self.fight.as_ref().map(|c| &c.turn);
            let why = if on {
                turn.is_some_and(|t| t.bonus && !m.use_ends_free).then_some("Bonus action used")
            } else if m.attunement && !self.is_attuned(who, &d.id) {
                Some("Not attuned")
            } else if m.use_charges > 0 && self.charges_left(who, &d.id).unwrap_or(0) < m.use_charges {
                Some("No charges left")
            } else if self.in_antimagic(who) {
                Some("Antimagic: no magic works here")
            } else {
                (turn.is_some_and(|t| t.action) && !self.utilizes_with_bonus(who)).then_some("Action used")
            };
            Some((d.id.clone(), on, why))
        })
        .collect()
    }

    /// Whether what using `d` gave `who` lasts still.
    fn use_is_on(&self, who: Who, d: &ItemDef) -> bool {
        let source = format!("item:{}@{}", d.id, self.who_tag(who));
        self.who_conditions(who).iter().any(|a| a.source == source)
    }

    /// `who` uses what it wears (`MagicItem::use_worn`): on for the Magic action and its charges, or, on already, off for a Bonus Action
    /// or nothing.
    pub(super) fn use_worn(&mut self, who: Who, item: &str) -> Result<(), &'static str> {
        let (_, on, why) = self.worn_uses(who).into_iter().find(|u| u.0 == item).ok_or("Nothing happens")?;
        if let Some(why) = why {
            return Err(why);
        }
        let d = self.project.db.item(item).cloned().ok_or("No such item")?;
        let (name, what) = (self.who_name(who), crate::lang::tr(&d.name));
        let m = d.magic.clone().unwrap_or_default();
        if on {
            if let Some(c) = self.fight.as_mut().filter(|_| !m.use_ends_free) {
                c.turn.bonus = true;
            }
            self.end_use(who, item);
            return Ok(());
        }
        self.fight_use(who, false)?;
        if m.use_charges > 0 {
            self.spend_charges(who, item, m.use_charges)?;
        }
        let line = crate::lang::tr_ui("{} uses {}.").replacen("{}", &name, 1).replacen("{}", &what, 1);
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        self.use_magic(&d, who, who);
        Ok(())
    }

    /// What using worn `item` gave `who` is over.
    fn end_use(&mut self, who: Who, item: &str) {
        let source = format!("item:{item}@{}", self.who_tag(who));
        self.end_spell_of(&source);
        let what = self.project.db.item(item).map_or(item.to_string(), |d| crate::lang::tr(&d.name));
        let line = format!("{}: {what} {}", self.who_name(who), crate::lang::tr_ui("ends"));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
    }

    /// What a worn item's use gave ends with it off, or no longer attuned (`MagicItem::use_worn`). Once a frame.
    fn end_unworn(&mut self) {
        let members = self.world.party.members.iter().map(|m| Who::of(super::companions::member_uid(m)));
        for who in std::iter::once(Who::HERO).chain(members).collect::<Vec<_>>() {
            let mut used: Vec<String> = self.who_conditions(who).iter().filter_map(|a| a.source.strip_prefix("item:")?.split('@').next().map(str::to_string)).collect();
            used.dedup();
            used.retain(|id| self.project.db.item(id).and_then(|d| d.magic.as_ref()).is_some_and(|m| m.use_worn));
            for id in used {
                if !self.magic_in_effect(who).iter().any(|d| d.id == id) {
                    self.end_use(who, &id);
                }
            }
        }
    }

    /// The magic of using item `d`, `by` on `target` or on everyone around `by` (`MagicItem::use_feet`).
    pub(super) fn use_magic(&mut self, d: &ItemDef, by: Who, target: Who) {
        let (Some(mut s), Some(m)) = (Self::use_spell(d), d.magic.as_ref()) else { return };
        if let Ok(e) = crate::srd::Expr::parse(&m.use_minutes) {
            s.duration_rounds = e.roll(&crate::srd::dice::NoMods).total.max(1) as u32 * 10;
        }
        let mut targets = vec![target];
        if m.use_feet > 0 {
            let area = SpellDef { range: SpellRange::Caster, area: Some(crate::skills::Area { shape: crate::skills::Shape::Sphere, feet: m.use_feet, width: 0 }), ..s.clone() };
            let tiles: Vec<_> = self.area_tiles(by, &area, self.who_tile(by)).into_iter().filter(|t| self.clear_way(by, *t)).collect();
            let up = |e: &&super::RtEntity| e.active && e.kind == crate::entity::EntityKind::Character && e.max_hp > 0 && self.hp_of(e) > 0;
            let all = std::iter::once(Who::HERO).chain(self.loaded.entities.iter().filter(up).map(|e| e.who()));
            let near: Vec<Who> = all.filter(|w| *w != by && !self.parted(by, *w) && self.who_space(*w).iter().any(|t| tiles.contains(t))).collect();
            targets = std::iter::once(by).chain(near).collect();
        }
        self.resolve_spell(by, &s, 1, &targets, None);
        // (A ring's: until it comes off or is used again, not a round as an instantaneous spell's.)
        if m.use_worn && s.duration_rounds == 0 {
            let source = format!("{}@{}", s.id, self.who_tag(by));
            for w in targets {
                self.who_conditions_mut(w).into_iter().flatten().filter(|a| a.source == source).for_each(|a| a.remaining = None);
            }
        }
    }

    /// Whether using the item does something by its magic (its use parts heal: "heal whom?").
    pub(super) fn item_use_heals(&self, item: &str) -> bool {
        self.project.db.item(item).and_then(Self::use_spell).is_some_and(|s| s.heals())
    }

    // ------------------------------------------------------------------ spells from items

    /// The spells `who`'s items cast now: each slot level it can reach with the charges left
    /// (a wand of Magic Missiles: slot 1 for 1 charge, slot 2 for 2…). Worn items and the bag
    /// (a wand is held to use it: drawn as the action).
    pub(super) fn item_casts(&self, who: Who) -> Vec<(ItemCast, Option<&'static str>)> {
        let mut ids: Vec<String> = Vec::new();
        if let Some(eq) = self.gear(who) {
            ids.extend(EquipSlot::ALL.iter().filter_map(|s| eq.item(*s).map(str::to_string)));
        }
        ids.extend(self.bag_ids(who));
        let mut seen = Vec::new();
        let attuned = self.attuned_of(who);
        let mut out = Vec::new();
        for id in ids {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id.clone());
            let Some(d) = self.project.db.item(&id) else { continue };
            let Some(m) = &d.magic else { continue };
            let left = if m.charges == 0 { u32::MAX } else { self.charges_left(who, &id).unwrap_or(0) };
            let why = self.raging(who).then_some("No spells while raging").or((m.attunement && !attuned.contains(&id)).then_some("Not attuned"));
            // (Hat of Many Spells: a class list's spells the user doesn't know, each of a level it has a slot for.)
            let mut spells: Vec<ItemSpell> = Vec::new();
            for sp in &m.spells {
                if sp.list.is_empty() {
                    spells.push(sp.clone());
                    continue;
                }
                let known = self.known_spells(who);
                for d in self.project.db.spells.iter().filter(|d| d.level >= 1 && !d.story_only && d.classes.iter().any(|c| c == &sp.list) && !known.contains(&d.id)) {
                    if self.lowest_slot(who, d.level) == Some(d.level) {
                        spells.push(ItemSpell { spell: d.id.clone(), ..sp.clone() });
                    }
                }
            }
            for sp in &spells {
                let Some(sd) = self.project.db.spell(&sp.spell) else { continue };
                let base = if sp.slot > 0 { sp.slot } else { sd.level };
                let top = if sp.upcast_to > base { sp.upcast_to } else { base };
                for slot in base..=top {
                    let charges = sp.charges + (slot - base);
                    let why = why.or((charges > left).then_some("No charges left"));
                    out.push((ItemCast { item: id.clone(), spell: sp.clone(), slot, charges }, why));
                    // (Only the first unaffordable step is shown.)
                    if charges > left {
                        break;
                    }
                }
            }
        }
        out
    }

    /// The spells `who` knows (the hero's learned ones, a character's by its class or stat block).
    fn known_spells(&self, who: Who) -> Vec<String> {
        match who {
            Who::HERO => self.world.hero.spells.iter().cloned().collect(),
            w => self.cast_options(w).into_iter().map(|(s, _)| s).collect(),
        }
    }

    /// An item spell with a check (`ItemSpell::check`: Hat of Many Spells) cast by `who` at slot `slot`: the check,
    /// DC 10 + the level; on a failure the slot (`slot_cost`) is spent all the same and one of the item's mishaps
    /// happens (at `at` in a fight). Whether the spell goes on to be cast.
    pub(super) fn item_spell_check(&mut self, who: Who, cast: &ItemCast, at: Option<super::turns::casting::CastAt>) -> bool {
        if cast.spell.check.is_empty() {
            return true;
        }
        let dc = 10 + cast.slot as i32;
        let rec = self.who_check(who, &cast.spell.check, dc, false);
        let ok = rec.as_ref().is_some_and(|r| r.success == Some(true));
        let item = self.project.db.item(&cast.item).map_or(cast.item.clone(), |d| crate::lang::tr(&d.name));
        // (The check as the roll log names it: `INT (Arcana)`.)
        let what = rec.as_ref().map_or_else(|| cast.spell.check.clone(), |r| r.label.rsplit(": ").next().unwrap_or(&r.label).to_string());
        let line = format!("{item}: {what} {}/{dc} {}", rec.as_ref().map_or(0, |r| r.total), crate::lang::tr_ui(if ok { "success" } else { "failure" }));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        if ok {
            return true;
        }
        if cast.spell.slot_cost {
            self.spend_slot(who, cast.slot);
        }
        self.item_mishap(who, &cast.item, at);
        false
    }

    /// One of item `item`'s mishaps, picked by weight, happens to `who` (`MagicItem::mishaps`).
    fn item_mishap(&mut self, who: Who, item: &str, at: Option<super::turns::casting::CastAt>) {
        let Some(list) = self.project.db.item(item).and_then(|d| d.magic.as_ref()).map(|m| m.mishaps.clone()) else { return };
        let weights: Vec<u32> = list.iter().map(|m| m.weight).collect();
        let total: u32 = weights.iter().sum();
        if total == 0 {
            return;
        }
        let Some(m) = crate::srd::magic_items::pick_weighted(&weights, crate::srd::dice::die(total)).and_then(|k| list.get(k)).cloned() else { return };
        let name = self.who_name(who);
        if !m.text.is_empty() {
            let line = format!("{name}: {}", crate::lang::tr(&m.text));
            if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        }
        if let Some(d) = (!m.spell.is_empty()).then(|| self.project.db.spell(&m.spell).map(|d| d.in_mode(0))).flatten() {
            let point = self.who_tile(who);
            let (targets, point) = match at.filter(|_| !m.on_self && self.fight.is_some()) {
                Some(at) => self.spell_targets(who, &d, d.level, at).unwrap_or((Vec::new(), point)),
                None => (vec![who], point),
            };
            let line = format!("{name}: {}", crate::lang::tr(&d.name));
            if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
            self.resolve_spell(who, &d, d.level.max(1), &targets, Some(point));
        }
        if !m.parts.is_empty() {
            let mut d = SpellDef::new(&format!("mishap:{item}"), "", "", "");
            d.range = SpellRange::Caster;
            d.parts = m.parts.clone();
            d.duration_rounds = 1;
            self.resolve_spell(who, &d, 1, &[who], None);
        }
        // (What doesn't fit into its bag lies at its feet.)
        if !m.item.is_empty() && self.sheet(who).is_some() {
            if self.who_gets(who, &m.item, 1) > 0 {
                let feet = self.body(who).map_or(self.player().pos, |b| b.pos);
                self.place_drop(&m.item, 1, feet);
            }
            let what = self.project.db.item(&m.item).map_or(m.item.clone(), |d| crate::lang::tr(&d.name));
            let line = format!("{name}: +{what}");
            if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        }
    }

    /// Use on a wand in a fight: the Cast window with its spells (on a turn the player plays).
    pub(super) fn open_item_casts(&mut self, item: &str) {
        if !self.players_turn() {
            return;
        }
        let who = self.fight.as_ref().map_or(Who::HERO, |c| c.current().who);
        let rows = self.item_cast_rows(who, Some(item));
        if !self.open_fight_menu(super::turns::menu::MenuKind::Cast, rows) {
            self.ui.toast(crate::lang::tr_ui("Nothing happens").into_owned());
        }
    }

    /// Casting a spell from an item: its DC (0 = the caster's own) while it resolves.
    pub(super) fn item_dc(&self) -> Option<u32> {
        self.resolving.item.as_ref().map(|c| c.spell.dc).filter(|dc| *dc > 0)
    }

    /// `who` casts the first spell of the wand or staff `item` it carries outside a fight, with its charges; one with ways of its
    /// own (`SpellPart::Mode`) asks which first, in the action bar's list.
    pub(super) fn cast_from_item_by(&mut self, who: Who, item: &str) -> Result<(), &'static str> {
        let (cast, why) = self.item_casts(who).into_iter().find(|(c, _)| c.item == item).ok_or("Nothing happens")?;
        if let Some(why) = why {
            return Err(why);
        }
        match self.project.db.spell(&cast.spell.spell).filter(|d| !d.modes().is_empty() && !d.starts_fight()).cloned() {
            Some(d) => {
                self.open_mode_list(who, &d, cast.slot, |k| super::actionbar::BarPick::ItemMode(item.to_string(), k));
                Ok(())
            }
            None => self.cast_from_item_in_mode(who, item, 0),
        }
    }

    /// [`Self::cast_from_item_by`] past the choice of a mode. (One that begins a fight, a wand's bolt, is refused as before.)
    pub(super) fn cast_from_item_in_mode(&mut self, who: Who, item: &str, mode: usize) -> Result<(), &'static str> {
        let (cast, why) = self.item_casts(who).into_iter().find(|(c, _)| c.item == item).ok_or("Nothing happens")?;
        if let Some(why) = why {
            return Err(why);
        }
        // (Hat of Many Spells: its check first; a failure is a mishap instead.)
        if !self.item_spell_check(who, &cast, None) {
            return Ok(());
        }
        self.resolving.item = Some(cast.clone());
        self.resolving.mode = mode;
        let r = self.cast_out_of_fight_by(who, &cast.spell.spell, Some(cast.slot), true);
        (self.resolving.item, self.resolving.mode) = (None, 0);
        r?;
        if cast.spell.slot_cost {
            self.spend_slot(who, cast.slot);
        }
        if cast.charges > 0 {
            self.spend_charges(who, item, cast.charges)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ autoplay

    /// Autoplay `attune ITEM`, `unattune ITEM`, `use ITEM`, `equip ITEM`: what happened.
    pub fn item_command(&mut self, cmd: &str, item: &str) -> String {
        let _in = self.put_in_place();
        match cmd {
            "attune" => match self.attune(Who::HERO, item) {
                Ok(()) => "ok".into(),
                Err(why) => why.into(),
            },
            "unattune" => if self.end_attunement(Who::HERO, item) { "ok".into() } else { "not attuned".into() },
            "equip" => if self.equip_item(Who::HERO, item) { "ok".into() } else { "can't".into() },
            _ => {
                let (before, toasts) = (self.use_trace(), self.ui.toast_count());
                // (The one who acts uses its own; what it doesn't carry, the hero.)
                let actor = self.actor();
                let who = if self.carried_count(actor, item) > 0 { actor } else { Who::HERO };
                if self.carried_count(who, item) == 0 {
                    return "you don't have it".into();
                }
                if let Err(why) = self.use_item_said(who, item) {
                    return format!("refused: {why}");
                }
                // (Nothing is different after it: the use was refused, for what the game said, "There's no room there.")
                if self.use_trace() != before {
                    return "used".into();
                }
                match self.ui.toasts_after(toasts) {
                    said if said.is_empty() => "refused: nothing changed".into(),
                    said => format!("refused: {}", said.join(" ")),
                }
            }
        }
    }

    /// What using an item can change, as text (autoplay's `use` compares it): the saved game, an event begun, a question
    /// asked (whom to heal, where to aim), the turn's actions.
    fn use_trace(&self) -> String {
        let bags: Vec<String> = self.loaded.entities.iter().filter(|e| e.companion.is_some()).map(|e| self.hp_of(e).to_string()).collect();
        let turn = self.fight.as_ref().map(|c| (c.turn.action, c.turn.bonus, c.menu.is_some(), c.aim.clone(), c.log.len()));
        format!("{} {bags:?} {turn:?} {} {} {}", ron::to_string(&self.world).unwrap_or_default(), self.events.runner.busy(), self.heal_picking(), self.furniture.seat.is_some())
    }

    // ------------------------------------------------------------------ status

    /// `attuned=` for status: the hero's attuned items.
    pub(super) fn attuned_status(&self) -> String {
        if self.world.hero.attuned.is_empty() { "-".into() } else { self.world.hero.attuned.join(",") }
    }

    /// `charges=` for status: item:left/max of the hero's charged items.
    pub(super) fn charges_status(&self) -> String {
        let v: Vec<String> = self
            .carried_all(Who::HERO)
            .into_iter()
            .filter_map(|id| {
                let max = self.project.db.item(&id)?.max_charges();
                (max > 0).then(|| format!("{id}:{}/{max}", self.charges_left(Who::HERO, &id).unwrap_or(0)))
            })
            .collect();
        if v.is_empty() { "-".into() } else { v.join(",") }
    }
}
