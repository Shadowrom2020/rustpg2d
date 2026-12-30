//! Spellcasting (SRD 5.2.1) of the hero and party members: their class's spellcasting
//! ([`crate::classes::Spellcasting`]), spell slots by class level (pact magic: the warlock's come
//! back after a short rest), the spells they know (cantrips, a wizard's spellbook) and prepare,
//! the spell save DC and attack bonus, concentration, scrolls, and casting outside fights (the
//! Spells tab, the action bar's Cast, `cast_spell`). Casting in a fight and the parts' effects are
//! `turns/casting.rs`.

use super::who::Who;
use super::Game;
use crate::classes::{CasterKind, ClassDef, Spellcasting};
use crate::skills::SpellDef;

/// What holds while one spell, attack or saving throw is being resolved: set just before, taken back just after.
#[derive(Default)]
pub(super) struct Resolving {
    /// A spell being cast from an item (its DC; charges spent when cast).
    pub(super) item: Option<super::magic_items::ItemCast>,
    /// The spellcasting ability of the spell being cast by a race's trait or a feat (Magic
    /// Initiate): it counts instead of the class's while the spell resolves.
    pub(super) ability: std::cell::Cell<Option<crate::srd::Ability>>,
    /// The mode chosen for the next spell cast (`SpellPart::Mode`: the Cast window's or the action bar's
    /// choice, autoplay's `mode`); back to the first once it is cast.
    pub(super) mode: usize,
    /// A smite spell's rest after its hit (`smite_spell_rest`): its damage came with the hit, its parts don't
    /// deal it again (a `Repeat`'s burning still reads it).
    pub(super) smite_rest: bool,
    /// A monster's save action resolving: its DC (`turns/monster_actions.rs`).
    pub(super) action_dc: Option<i32>,
    /// An attack's damage is being dealt whose target's reaction is decided already (no Superior Hunter's Defense by rule).
    pub(super) reacted_to: bool,
    /// And the action itself, whose condition its targets get (`turns/features.rs` `lay_effect`).
    pub(super) action: Option<crate::srd::StatAction>,
    /// The condition a saving throw being rolled is against (Brave, Fey Ancestry) and whether it
    /// is against magic (Gnome Cunning).
    pub(super) save_against: Option<crate::srd::Condition>,
    pub(super) magic_save: bool,
    /// A saving throw against poison is being rolled (`poisons.rs`: its advantages count).
    pub(super) poison_save: bool,
    /// An opportunity attack is being made (Escape the Horde).
    pub(super) opportunity: bool,
    /// A disease's fit is hurting the hero (`diseases.rs`: no fit of the fit).
    pub(super) disease_fit: bool,
    /// How the fight's log says the damage about to be dealt, once it is known what is taken of it (`turns/said.rs`).
    pub(super) said: Option<super::turns::Said>,
    /// What the target of the last hit took of it, by type (`land_attack`; for the parts of a spell that hits).
    pub(super) taken: super::turns::Taken,
    /// What the dice of the last hit's damage showed (`SpellPart::Leaps`), and whether the last attack roll missed (Acid Arrow's
    /// splash; not one that a Sanctuary or an image took).
    pub(super) faces: Vec<u32>,
    pub(super) missed: bool,
    /// The damage the spell resolving dealt in all (a lasting area that ends when it has dealt enough: Guardian of Faith).
    pub(super) dealt: i32,
    /// Whose doing what happens now is ([`Game::blamed`]): who a death counts for (`factions.rs`).
    pub(super) killer: Option<Who>,
}

/// The SRD's component pouch and spellcasting foci (arcane, holy symbols, druidic): one in the
/// bag lets a caster cast spells with material components.
use crate::srd::equipment::FOCUS;

/// Where a monster's used Divine Aid is counted, among its innate spells' uses.
const AID: &str = "divine aid";

impl Game {
    // ------------------------------------------------------------------- the caster

    /// A combatant's class level (the hero's level; a party member's).
    pub(super) fn who_class_level(&self, who: Who) -> u32 {
        match who.npc() {
            None => self.world.player_level(),
            Some(uid) => self.member_class(uid).or_else(|| self.own_class(uid)).map_or(1, |m| m.1),
        }
    }

    /// A monster's own spellcasting (its stat block's), when it has no class to cast with.
    pub(super) fn monster_casting(&self, who: Who) -> Option<crate::srd::StatSpellcasting> {
        if who == Who::HERO || self.spellcasting(who).is_some() {
            return None;
        }
        self.who_block(who)?.spellcasting
    }

    fn monster_key(&self, who: Who) -> Option<(String, u32)> {
        who.npc().map(|uid| (self.loaded.map.name.clone(), uid))
    }

    /// A monster's spells it can cast now: (spell, slot level; an innate one at its level).
    fn monster_cast_options(&self, who: Who, sc: &crate::srd::StatSpellcasting) -> Vec<(String, u32)> {
        let spent = self.monster_key(who).and_then(|k| self.skills.monster_spent.get(&k)).cloned().unwrap_or_default();
        let mut out = Vec::new();
        for s in &sc.spells {
            if self.project.db.spell(&s.spell).is_none_or(|d| d.story_only) {
                continue;
            }
            if s.innate {
                if s.per_day == 0 || spent.1.get(if s.aid { AID } else { &s.spell }).copied().unwrap_or(0) < s.per_day {
                    out.push((s.spell.clone(), s.level));
                }
            } else if s.level == 0 {
                out.push((s.spell.clone(), 0));
            } else {
                for l in s.level..=sc.slots.len() as u32 {
                    if sc.slots[l as usize - 1] > spent.0[l as usize - 1] {
                        out.push((s.spell.clone(), l));
                    }
                }
            }
        }
        out.dedup();
        out
    }

    /// How long `who` takes to cast spell `d`: the spell's own time, a Bonus Action for one of its Divine Aid (`StatSpell::aid`).
    pub(super) fn cast_time(&self, who: Who, d: &SpellDef) -> crate::skills::SpellCast {
        if self.monster_casting(who).is_some_and(|sc| sc.spells.iter().any(|s| s.aid && s.spell == d.id)) {
            return crate::skills::SpellCast::Bonus;
        }
        d.casting
    }

    /// A casting monster's slots left as `1:2,2:1` (None = no slots).
    pub(super) fn monster_slots_left(&self, who: Who) -> Option<String> {
        let sc = self.monster_casting(who)?;
        if sc.slots.is_empty() {
            return None;
        }
        let spent = self.monster_key(who).and_then(|k| self.skills.monster_spent.get(&k)).map(|s| s.0).unwrap_or_default();
        Some(sc.slots.iter().enumerate().map(|(k, n)| format!("{}:{}", k + 1, n.saturating_sub(spent[k]))).collect::<Vec<_>>().join(","))
    }

    /// A monster pays for a cast: an innate spell's use, else a slot of `slot`'s level.
    /// Whether `spell` is one of a stat block's innate spells (at will or by the day: no slot).
    pub(super) fn monster_innate(&self, who: Who, spell: &str) -> bool {
        self.monster_casting(who).is_some_and(|sc| sc.spells.iter().any(|s| s.spell == spell && s.innate) && !sc.spells.iter().any(|s| s.spell == spell && !s.innate))
    }

    /// Whether a spell slot was spent (an innate spell, at will or by the day, spends none).
    pub(super) fn monster_pay(&mut self, who: Who, spell: &str, slot: u32) -> bool {
        let Some(sc) = self.monster_casting(who) else { return false };
        let Some(key) = self.monster_key(who) else { return false };
        let innate = sc.spells.iter().any(|s| s.spell == spell && s.innate) && !sc.spells.iter().any(|s| s.spell == spell && !s.innate);
        let e = self.skills.monster_spent.entry(key).or_default();
        if innate {
            let aid = sc.spells.iter().any(|s| s.spell == spell && s.aid);
            *e.1.entry(if aid { AID } else { spell }.to_string()).or_insert(0) += 1;
            false
        } else if (1..=9).contains(&slot) {
            e.0[slot as usize - 1] += 1;
            true
        } else {
            false
        }
    }

    /// The classes a combatant casts with: each with its spellcasting and its class level, the
    /// first class first (several: multiclassing). The hero's and a party member's: anyone else casts by its stat block,
    /// a class's spells among them ([`Game::monster_casting`], [`Game::add_own_class`]).
    pub(super) fn casting_classes(&self, who: Who) -> Vec<(&ClassDef, &Spellcasting, u32)> {
        who.npc()
            .map_or_else(|| self.who_classes(who), |uid| self.member_classes(uid))
            .iter()
            .filter_map(|(hc, l)| {
                let c = self.project.db.class(&hc.class)?;
                Some((c, c.spellcasting.as_ref()?, *l))
            })
            .collect()
    }

    /// The (first) class a combatant casts with, its spellcasting and its class level.
    pub(super) fn spellcasting(&self, who: Who) -> Option<(&ClassDef, &Spellcasting, u32)> {
        self.casting_classes(who).into_iter().next()
    }

    /// The spellcasting ability spell `id` is cast with when `who` casts with several classes:
    /// that of the class it is prepared for (cantrips and known spells: the first class with it on
    /// its list); None with one class (its own).
    pub(super) fn spell_class_ability(&self, who: Who, id: &str) -> Option<crate::srd::Ability> {
        let casters = self.casting_classes(who);
        if casters.len() < 2 {
            return None;
        }
        let d = self.project.db.spell(id)?;
        if d.level >= 1 {
            if let Some((class, _)) = self.prepared_by_class(who).into_iter().find(|(_, v)| v.iter().any(|x| x == id)) {
                return casters.iter().find(|x| x.0.id == class).map(|x| x.1.ability);
            }
        }
        casters.iter().find(|x| d.classes.contains(&x.0.id)).map(|x| x.1.ability)
    }

    /// `who`'s own ability scores (the hero's; a party member's as its levels raised them), also in a beast's shape.
    pub(super) fn caster_abilities(&self, who: Who) -> crate::srd::Abilities {
        match who.npc() {
            None => self.world.person.abilities,
            Some(uid) => self.member_block(uid).or_else(|| self.who_block(who)).map(|b| b.abilities).unwrap_or_default(),
        }
    }

    /// The spellcasting ability's modifier (0 without spellcasting).
    pub(super) fn spell_mod(&self, who: Who) -> i32 {
        // (A spell of a race's trait or a feat, cast with its own ability.)
        if let Some(a) = self.resolving.ability.get() {
            return self.caster_abilities(who).modifier(a);
        }
        if let Some(sc) = self.monster_casting(who) {
            return self.who_block(who).map_or(0, |b| b.abilities.modifier(sc.ability));
        }
        self.spellcasting(who).map_or(0, |(_, sc, _)| self.caster_abilities(who).modifier(sc.ability))
    }

    fn spell_prof(&self, who: Who) -> i32 {
        crate::srd::abilities::proficiency_bonus(self.who_class_level(who))
    }

    /// The spell save DC: 8 + proficiency + the spellcasting modifier.
    /// (A spell cast from an item with its own DC: that one.)
    pub(super) fn spell_dc(&self, who: Who) -> i32 {
        // (A monster's save action: its own DC.)
        if let Some(dc) = self.resolving.action_dc {
            return dc;
        }
        if let Some(dc) = self.item_dc() {
            return dc as i32;
        }
        if let Some(sc) = self.monster_casting(who) {
            return sc.dc;
        }
        8 + self.spell_prof(who) + self.spell_mod(who) + self.bonus_of(who, crate::classes::BonusTo::SpellDc)
    }

    /// The spell save DC and attack bonus `who` has with spellcasting ability `a` (the Spells tab
    /// of a hero of several casting classes: each class's).
    pub(super) fn class_spell_numbers(&self, who: Who, a: crate::srd::Ability) -> (i32, i32) {
        let base = self.spell_prof(who) + self.caster_abilities(who).modifier(a);
        (8 + base + self.bonus_of(who, crate::classes::BonusTo::SpellDc), base + self.bonus_of(who, crate::classes::BonusTo::SpellAttack))
    }

    /// The spell attack bonus: proficiency + the spellcasting modifier (an item's DC - 8).
    pub(super) fn spell_attack_bonus(&self, who: Who) -> i32 {
        if let Some(dc) = self.item_dc() {
            return dc as i32 - 8;
        }
        if let Some(sc) = self.monster_casting(who) {
            return sc.attack;
        }
        self.spell_prof(who) + self.spell_mod(who) + self.bonus_of(who, crate::classes::BonusTo::SpellAttack)
    }

    // ------------------------------------------------------------------------ slots

    /// The spell slots of each level (index 0 = level 1): one class's by its table at its level;
    /// several classes with the Spellcasting feature by the Multiclass Spellcaster table at their
    /// caster levels added up (SRD 5.2.1); Pact Magic's slots on top.
    pub(super) fn slot_max(&self, who: Who) -> [u32; 9] {
        let own = |c: &ClassDef, level: u32| -> [u32; 9] { std::array::from_fn(|k| c.number(level, &format!("spellcasting.spell_slots_level_{}", k + 1)).max(0) as u32) };
        let casters = self.casting_classes(who);
        let shared: Vec<&(&ClassDef, &Spellcasting, u32)> = casters.iter().filter(|x| x.1.kind != CasterKind::Pact).collect();
        let mut out = match shared.as_slice() {
            [] => [0; 9],
            [(c, _, level)] => own(c, *level),
            more => crate::classes::multiclass_slots(more.iter().map(|(c, _, l)| c.caster_levels(*l)).sum()),
        };
        for (c, _, level) in casters.iter().filter(|x| x.1.kind == CasterKind::Pact) {
            for (k, n) in own(c, *level).iter().enumerate() {
                out[k] += n;
            }
        }
        out
    }

    /// Pact Magic's slots kept apart, when `who` also has another class's Spellcasting feature:
    /// (their level, how many); they come back after a short rest, the others after a long one.
    pub(super) fn pact_apart(&self, who: Who) -> Option<(u32, u32)> {
        let casters = self.casting_classes(who);
        if !casters.iter().any(|x| x.1.kind != CasterKind::Pact) {
            return None;
        }
        let (c, _, level) = casters.into_iter().find(|x| x.1.kind == CasterKind::Pact)?;
        let at = c.own_spell_level(level);
        (at > 0).then(|| (at, c.number(level, &format!("spellcasting.spell_slots_level_{at}")).max(0) as u32))
    }

    fn pact_spent_of(&self, who: Who) -> u32 {
        self.sheet(who).map_or(0, |s| s.pact_spent)
    }

    pub(super) fn slots_spent_of(&self, who: Who) -> [u32; 9] {
        let mut spent = self.sheet(who).map_or([0; 9], |s| s.slots_spent);
        if let Some((level, _)) = self.pact_apart(who) {
            spent[level as usize - 1] += self.pact_spent_of(who);
        }
        spent
    }

    /// Slots left of each level.
    pub(super) fn slots_left(&self, who: Who) -> [u32; 9] {
        let (max, spent) = (self.slot_max(who), self.slots_spent_of(who));
        std::array::from_fn(|k| max[k].saturating_sub(spent[k]))
    }

    pub(super) fn spend_slot(&mut self, who: Who, level: u32) {
        if !(1..=9).contains(&level) {
            return;
        }
        // (The Boon of Spell Recall: a die showing the slot's level keeps the slot.)
        if let Some((max_level, die)) = self.who_traits(who).and_then(|t| t.rider(|e| if let crate::classes::FeatureEffect::SlotChance { max_level, die } = e { Some((*max_level, *die)) } else { None })) {
            if level <= max_level && die > 0 && crate::srd::dice::die(die) == level {
                self.fight_log(format!("{}: {}", self.who_name(who), crate::lang::tr_ui("the spell slot is kept")));
                return;
            }
        }
        let k = level as usize - 1;
        // (A Pact Magic slot of that level first: it comes back after a short rest.)
        let pact = self.pact_apart(who).is_some_and(|(at, n)| at == level && self.pact_spent_of(who) < n);
        match self.sheet_mut(who) {
            Some(s) if pact => s.pact_spent += 1,
            Some(s) => s.slots_spent[k] += 1,
            None => {}
        }
    }

    /// The highest spell level the caster has slots of (0 = cantrips only, or none).
    pub(super) fn max_spell_level(&self, who: Who) -> u32 {
        self.slot_max(who).iter().rposition(|n| *n > 0).map_or(0, |k| k as u32 + 1)
    }

    /// The lowest slot level at or above `level` with a slot left.
    pub(super) fn lowest_slot(&self, who: Who, level: u32) -> Option<u32> {
        let left = self.slots_left(who);
        (level.max(1)..=9).find(|l| left[*l as usize - 1] > 0)
    }

    /// A rest gives slots back: a short rest the pact magic's, a long rest all (the hero's and
    /// the party's: `whom`, who rest).
    pub(super) fn rest_slots(&mut self, whom: &[Who], long: bool) {
        // (Only Pact Magic: all its slots after a short rest; with another class's Spellcasting
        // too, those apart.)
        let pact = |g: &Game, who: Who| {
            let c = g.casting_classes(who);
            !c.is_empty() && c.iter().all(|x| x.1.kind == CasterKind::Pact)
        };
        for who in whom.iter().copied() {
            let all = long || pact(self, who);
            let Some(s) = self.sheet_mut(who) else { continue };
            if all {
                s.slots_spent = [0; 9];
            }
            s.pact_spent = 0;
        }
        if long {
            for who in whom.iter().copied() {
                self.renew_prepare_swaps(who, true);
            }
        }
    }

    /// The saved entry of party member `uid`.
    pub(super) fn member_save_index(&self, uid: u32) -> Option<usize> {
        let l = self.loaded.entities.iter().find(|e| e.uid == uid)?.companion.as_ref()?;
        self.world.party.members.iter().position(|c| c.uid == l.uid && c.map == l.map)
    }

    // ----------------------------------------------------------------------- spells

    /// The spells a caster knows: its cantrips, known spells, a wizard's spellbook (the hero's
    /// learned ones; a party member's).
    pub(super) fn known_of(&self, who: Who) -> Vec<String> {
        let mut v: Vec<String> = self.sheet(who).map_or(Vec::new(), |s| s.spells.iter().cloned().collect());
        // (The cantrips its features' choices gave: Thaumaturge, Blessed Warrior.)
        for id in self.feature_spells(who) {
            if !v.contains(&id) && self.project.db.spell(&id).is_some_and(|d| d.level == 0) {
                v.push(id);
            }
        }
        v
    }

    /// The spells `who`'s features' choices gave (`FeatureChoice::Spells`).
    fn feature_spells(&self, who: Who) -> Vec<String> {
        self.who_classes(who).iter().filter_map(|(hc, level)| Some(crate::classes::ClassTraits::of(self.project.db.class(&hc.class)?, *level, hc).spell_picks)).flatten().collect()
    }

    fn prepared_list(&self, who: Who) -> Vec<String> {
        self.sheet(who).map_or(Vec::new(), |s| s.prepared.clone())
    }

    /// Whether `spell` is on one of the caster's class lists.
    pub(super) fn on_list(&self, who: Who, spell: &SpellDef) -> bool {
        self.casting_classes(who).iter().any(|(c, _, _)| spell.classes.contains(&c.id))
    }

    /// How many spells a preparing caster prepares: each preparing class's own number (several
    /// classes: added up, each by its own level, SRD 5.2.1).
    pub(super) fn prepare_max(&self, who: Who) -> usize {
        self.casting_classes(who).iter().map(|(c, sc, level)| self.class_prepare_max(who, c, sc, *level)).sum()
    }

    /// How many spells class `c` prepares at `level`: its table's number (SRD 5.2.1:
    /// `spellcasting.prepared_spells`), else the modifier + its level (half its level for a half
    /// caster), at least 1; 0 for casters that know their spells.
    pub(super) fn class_prepare_max(&self, who: Who, c: &ClassDef, sc: &Spellcasting, level: u32) -> usize {
        if !c.prepares() {
            return 0;
        }
        if let Some(n) = c.prepared_at(level) {
            return n as usize;
        }
        let lv = if sc.half { level / 2 } else { level } as i32;
        (self.caster_abilities(who).modifier(sc.ability) + lv).max(1) as usize
    }

    /// The spells class `c` (of a caster's classes, at `level`) may prepare: its list (a wizard:
    /// its spellbook) of levels it has slots of, as if it were the only class (SRD 5.2.1).
    fn class_preparable(&self, who: Who, c: &ClassDef, sc: &Spellcasting, level: u32, known: &[String]) -> Vec<String> {
        if !c.prepares() {
            return Vec::new();
        }
        // (One class: the slots it has, a multiclass table's included; several: its own table's.)
        let max = if self.casting_classes(who).len() > 1 { c.own_spell_level(level) } else { self.max_spell_level(who) };
        self.project
            .db
            .spells
            .iter()
            .filter(|d| d.level >= 1 && d.level <= max && !d.story_only && d.classes.contains(&c.id))
            .filter(|d| sc.kind != CasterKind::Spellbook || known.contains(&d.id))
            .map(|d| d.id.clone())
            .collect()
    }

    /// The spells a preparing caster may prepare: each preparing class's list (a wizard: its
    /// spellbook) of the levels that class has slots of.
    pub(super) fn preparable(&self, who: Who) -> Vec<String> {
        let known = self.known_of(who);
        let mut out: Vec<String> = Vec::new();
        for (c, sc, level) in self.casting_classes(who) {
            for id in self.class_preparable(who, c, sc, level, &known) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// The prepared spells (not those always prepared) by the class each is prepared for: each to
    /// the first of its classes whose list has it and that has room left (several preparing
    /// classes, SRD 5.2.1: each prepares its own; one: all its).
    pub(super) fn prepared_by_class(&self, who: Who) -> Vec<(String, Vec<String>)> {
        self.assign_prepared(who, &self.prepared_of(who))
    }

    fn assign_prepared(&self, who: Who, list: &[String]) -> Vec<(String, Vec<String>)> {
        let always = self.always_prepared(who);
        let known = self.known_of(who);
        let classes: Vec<(String, usize, Vec<String>)> = self.casting_classes(who).iter().filter(|x| x.0.prepares()).map(|(c, sc, l)| (c.id.clone(), self.class_prepare_max(who, c, sc, *l), self.class_preparable(who, c, sc, *l, &known))).collect();
        let mut out: Vec<(String, Vec<String>)> = classes.iter().map(|c| (c.0.clone(), Vec::new())).collect();
        for id in list.iter().filter(|x| !always.contains(x)) {
            let (mut first, mut room) = (None, None);
            for (k, (_, max, ok)) in classes.iter().enumerate() {
                if ok.contains(id) {
                    first.get_or_insert(k);
                    if room.is_none() && out[k].1.len() < *max {
                        room = Some(k);
                    }
                }
            }
            if let Some(k) = room.or(first) {
                out[k].1.push(id.clone());
            }
        }
        out
    }

    /// The prepared spells: the chosen ones, or (none chosen yet) the first of what it may
    /// prepare, so a new caster can cast at once.
    pub(super) fn prepared_of(&self, who: Who) -> Vec<String> {
        let max = self.prepare_max(who);
        if max == 0 {
            return Vec::new();
        }
        let chosen = self.prepared_list(who);
        // (Domain and Oath Spells: always prepared, on top.)
        let always = self.always_prepared(who);
        if !chosen.is_empty() {
            let mut v = chosen;
            for s in always {
                if !v.contains(&s) {
                    v.push(s);
                }
            }
            return v;
        }
        // (The always prepared ones don't take a place of the chosen; each class its own number.)
        let known = self.known_of(who);
        let mut options: Vec<String> = Vec::new();
        for (c, sc, level) in self.casting_classes(who) {
            let mut mine: Vec<String> = self.class_preparable(who, c, sc, level, &known).into_iter().filter(|s| !always.contains(s) && !options.contains(s)).collect();
            // (Healing and damage first: what a new caster wants at hand.)
            mine.sort_by_key(|id| self.project.db.spell(id).map_or((9, 1), |d| (d.level, (!d.heals() && !d.offensive()) as u32)));
            mine.truncate(self.class_prepare_max(who, c, sc, level));
            options.extend(mine);
        }
        options.truncate(max);
        for s in always {
            if !options.contains(&s) {
                options.push(s);
            }
        }
        options
    }

    /// The spells `who`'s features keep prepared (Domain and Oath Spells, the spells its features'
    /// choices gave): those of a level it has slots for.
    pub(super) fn always_prepared(&self, who: Who) -> Vec<String> {
        let max = self.max_spell_level(who);
        let mut v: Vec<String> = self.who_traits(who).map_or(Vec::new(), |t| t.riders.iter().filter_map(|e| if let crate::classes::FeatureEffect::AlwaysPrepared { spells } = e { Some(spells.clone()) } else { None }).flatten().collect());
        v.extend(self.feature_spells(who));
        let mut out: Vec<String> = Vec::new();
        for id in v {
            if !out.contains(&id) && self.project.db.spell(&id).is_some_and(|d| d.level >= 1 && d.level <= max) {
                out.push(id);
            }
        }
        out
    }

    /// `who`'s long rest (`long`) or a level it gained: the changes of prepared spells (spells taken off the list) its
    /// class allows until the next (SRD 5.2.1, *Changing Your Prepared Spells*).
    pub(super) fn renew_prepare_swaps(&mut self, who: Who, long: bool) {
        // (Several casting classes: the most any of them allows.)
        let swaps: Vec<crate::classes::PrepareSwap> = self.casting_classes(who).iter().map(|x| x.1.swap).collect();
        if swaps.is_empty() {
            return;
        }
        let Some(s) = self.sheet_mut(who) else { return };
        s.prepare_swaps = if long {
            // (Those that change one at a level-up keep it, a new character's free choice ends.)
            swaps.iter().filter_map(|x| x.after_long_rest()).max().unwrap_or(s.prepare_swaps.min(1))
        } else {
            s.prepare_swaps.max(swaps.iter().map(|x| x.at_level_up()).max().unwrap_or(0))
        };
    }

    /// One spent slot of `level` back.
    pub(super) fn recover_slot(&mut self, who: Who, level: u32) {
        if !(1..=9).contains(&level) {
            return;
        }
        let k = level as usize - 1;
        if let Some(s) = self.sheet_mut(who) {
            s.slots_spent[k] = s.slots_spent[k].saturating_sub(1);
        }
    }

    /// Arcane / Natural Recovery of `who` at a short rest: spent slots back worth half the class level
    /// (rounded up), highest first, none of 6th level or higher; once per its resource's rest.
    pub(super) fn slot_recovery(&mut self, who: Who) {
        // (Half the level of the class it comes from: a wizard's, a druid's.)
        let Some((res, level)) = self.who_traits(who).and_then(|t| t.rider_at(|e| if let crate::classes::FeatureEffect::SlotRecovery { resource } = e { Some(resource.clone()) } else { None })) else { return };
        if self.uses(who, &res).is_none_or(|u| u.0 < 1) {
            return;
        }
        let mut budget = level.max(1).div_ceil(2);
        let mut back = 0;
        for level in (1..=5u32).rev() {
            while level <= budget && self.sheet(who).is_some_and(|s| s.slots_spent[level as usize - 1] > 0) {
                self.recover_slot(who, level);
                budget -= level;
                back += 1;
            }
        }
        if back > 0 {
            self.pay_class_resource(who, &res);
            self.ui.toast(self.named(who, format!("{} +{back}", crate::lang::tr_ui("Spell slots back"))));
        }
    }

    /// Autoplay `prepare SPELL` / `unprepare SPELL`: whoever acts prepares or takes off a spell as the
    /// Spells tab's P does; `ok` or why not.
    pub fn prepare_command(&mut self, cmd: &str, id: &str) -> String {
        let _in = self.put_in_place();
        match self.set_prepared(self.actor(), id.trim(), cmd == "prepare") {
            Ok(()) => "ok".into(),
            Err(e) => e.to_string(),
        }
    }

    /// Prepares or unprepares a spell (`Err` = why not).
    pub(super) fn set_prepared(&mut self, who: Who, id: &str, on: bool) -> Result<(), &'static str> {
        let mut list = self.prepared_of(who);
        let always = self.always_prepared(who);
        // (The always prepared ones don't count against the number.)
        let counted = |l: &[String]| l.iter().filter(|x| !always.contains(x)).count();
        if on {
            if list.iter().any(|x| x == id) {
                return Ok(());
            }
            if !self.preparable(who).iter().any(|x| x == id) {
                return Err("You can't prepare that spell");
            }
            if counted(&list) >= self.prepare_max(who) {
                return Err("No more spells can be prepared");
            }
            // (Several preparing classes: one of those with it on its list has room.)
            let mut with = list.clone();
            with.push(id.to_string());
            if self.casting_classes(who).iter().filter(|x| x.0.prepares()).count() > 1 {
                let caps: Vec<(String, usize)> = self.casting_classes(who).iter().map(|(c, sc, l)| (c.id.clone(), self.class_prepare_max(who, c, sc, *l))).collect();
                let over = self.assign_prepared(who, &with).iter().any(|(c, v)| v.len() > caps.iter().find(|x| x.0 == *c).map_or(0, |x| x.1));
                if over {
                    return Err("No more spells can be prepared");
                }
            }
            list.push(id.to_string());
        } else {
            if always.iter().any(|x| x == id) {
                return Err("This spell is always prepared");
            }
            if !list.iter().any(|x| x == id) {
                return Ok(());
            }
            // (Taking one off the list is a change of prepared spells: its class allows them after a long rest or at a
            // level-up.)
            let one_at_level = self.casting_classes(who).first().is_some_and(|x| x.1.swap == crate::classes::PrepareSwap::OneAtLevelUp);
            match self.sheet_mut(who) {
                Some(s) if s.prepare_swaps > 0 => s.prepare_swaps -= 1,
                _ => return Err(if one_at_level { "You can change a prepared spell when you gain a level" } else { "You can change your prepared spells after a long rest" }),
            }
            list.retain(|x| x != id);
        }
        if let Some(s) = self.sheet_mut(who) {
            s.prepared = list;
        }
        Ok(())
    }

    /// Adds spells to what a caster knows (level-up picks, a wizard copying a scroll).
    pub(super) fn add_known(&mut self, who: Who, ids: &[String]) {
        if let Some(s) = self.sheet_mut(who) {
            s.spells.extend(ids.iter().cloned());
        }
    }

    /// A party member who joins gets the spells its definition names (0.44): its class's choices `cantrips` and
    /// `spells` (`CharacterDef::class`; a member the player made: what it picked in the creator). Cantrips, and the
    /// spells of a class that learns them (a spellbook, known spells), are known; a class that prepares its spells
    /// has the others prepared, as many as it prepares. A spell no class of its has on its list, one of a level it
    /// has no slots for, or one past what it prepares is skipped (logged). Quietly: they are part of the character,
    /// nothing it learned.
    pub(super) fn give_defined_spells(&mut self, uid: u32, picks: &std::collections::BTreeMap<String, Vec<String>>) {
        let who = Who::of(uid);
        let ids: Vec<String> = picks.get("cantrips").into_iter().chain(picks.get("spells")).flatten().cloned().collect();
        let Some(k) = self.member_save_index(uid) else { return };
        if ids.is_empty() {
            return;
        }
        let name = self.world.party.members[k].name.clone();
        let max = self.max_spell_level(who);
        let cap = self.prepare_max(who);
        let mut known: Vec<String> = Vec::new();
        let mut prepared = self.prepared_list(who);
        for id in ids {
            let Some(d) = self.project.db.spell(&id) else {
                crate::say!(Game, "{name}: there is no spell '{id}'; it is skipped");
                continue;
            };
            let classes: Vec<(&ClassDef, &Spellcasting)> = self.casting_classes(who).into_iter().filter(|(c, _, _)| d.classes.contains(&c.id)).map(|(c, sc, _)| (c, sc)).collect();
            if classes.is_empty() {
                crate::say!(Game, "{name}: '{id}' is on no list of its classes; it is skipped");
                continue;
            }
            if d.level > max {
                crate::say!(Game, "{name}: '{id}' is of level {}, its class has slots up to level {max}; it is skipped", d.level);
                continue;
            }
            let learns = classes.iter().any(|(c, sc)| matches!(sc.kind, CasterKind::Known | CasterKind::Spellbook) || (sc.kind == CasterKind::Pact && !c.prepares()));
            if d.level == 0 || learns {
                if !known.contains(&id) {
                    known.push(id);
                }
            } else if !prepared.contains(&id) {
                if prepared.len() >= cap {
                    crate::say!(Game, "{name}: '{id}' is one more than the {cap} spells it prepares; it is skipped");
                    continue;
                }
                prepared.push(id);
            }
        }
        self.add_known(who, &known);
        self.world.party.members[k].sheet.prepared = prepared;
    }

    /// What a caster can cast now, with the slot levels it can use: cantrips (slot 0), its
    /// known (a known caster's) or prepared spells at each level with a slot left.
    /// Why `who` can't cast spell `id` now: armor it isn't trained in, a material component
    /// without a pouch or focus, no slot left; else `other` (not known or prepared).
    pub(super) fn cast_refusal(&self, who: Who, id: &str, other: &'static str) -> &'static str {
        if self.raging(who) {
            "No spells while raging"
        } else if self.who_armor_untrained(who) {
            "Untrained armor"
        } else if !self.has_focus(who) && self.project.db.spell(id).is_some_and(|d| d.components.contains('M')) {
            "Needs a component pouch or a focus"
        } else if self.unprepared(who, id) {
            // (A wizard's spellbook spell it hasn't prepared: it has the slot, not the spell.)
            "Not prepared"
        } else if self.known_or_prepared(who, id) {
            "No spell slot left"
        } else {
            other
        }
    }

    /// What a caster can cast now ([`Self::cast_options_now`]), and the spells it may use again
    /// without a slot (`SpellPart::Again`: slot 0 of a spell of level 1 or higher).
    pub(super) fn cast_options(&self, who: Who) -> Vec<(String, u32)> {
        let mut out = self.cast_options_now(who);
        for b in crate::srd::conditions::buffs(self.who_conditions(who)) {
            if let crate::srd::conditions::Buff::Again { spell, .. } = b {
                if !out.iter().any(|(s, l)| s == spell && *l == 0) && self.project.db.spell(spell).is_some_and(|d| d.level > 0) && self.again_slot(who, spell).is_some() {
                    out.push((spell.clone(), 0));
                }
            }
        }
        out
    }

    fn cast_options_now(&self, who: Who) -> Vec<(String, u32)> {
        // (No spells in a beast's shape, or while raging.)
        if self.in_own_shape(who) || self.in_spell_shape(who) || self.raging(who) {
            return Vec::new();
        }
        // (A monster's stat block spells: its slots and innate spells, no focus needed.)
        if let Some(sc) = self.monster_casting(who) {
            return self.monster_cast_options(who, &sc);
        }
        let casters = self.casting_classes(who);
        if casters.is_empty() {
            return Vec::new();
        }
        // (Armor without proficiency: no spells at all.)
        if self.who_armor_untrained(who) {
            return Vec::new();
        }
        let focus = self.has_focus(who);
        let known = self.known_of(who);
        // (Every class's: what the preparing ones prepared, what the knowing ones know; the slots
        // serve them all, Pact Magic's too.)
        let mut leveled: Vec<String> = if casters.iter().any(|x| x.0.prepares()) { self.prepared_of(who) } else { Vec::new() };
        for (c, _, _) in casters.iter().filter(|x| !x.0.prepares()) {
            leveled.extend(known.iter().filter(|id| casters.len() == 1 || self.project.db.spell(id).is_some_and(|d| d.classes.contains(&c.id))).cloned());
        }
        let left = self.slots_left(who);
        let mut out = Vec::new();
        for d in &self.project.db.spells {
            if d.story_only || (!focus && d.components.contains('M')) {
                continue;
            }
            if d.level == 0 {
                if known.contains(&d.id) {
                    out.push((d.id.clone(), 0));
                }
            } else if leveled.contains(&d.id) {
                for l in d.level..=9 {
                    if left[l as usize - 1] > 0 {
                        out.push((d.id.clone(), l));
                    }
                }
            }
        }
        out
    }

    /// Whether a caster has a component pouch or a spellcasting focus (arcane, holy, druidic) for
    /// spells with material components; a project without such items needs none.
    pub(super) fn has_focus(&self, who: Who) -> bool {
        let is_focus = |id: &str| self.project.db.item(id).is_some_and(|d| FOCUS.contains(&d.srd.as_str()));
        if !self.project.db.items.iter().any(|d| FOCUS.contains(&d.srd.as_str())) {
            return true;
        }
        self.carried_all(who).iter().any(|id| is_focus(id))
    }

    /// Whether a caster can cast `id` at all now (a slot left; a cantrip it knows).
    pub(super) fn can_cast(&self, who: Who, id: &str) -> bool {
        self.cast_options(who).iter().any(|(s, _)| s == id)
    }

    /// The level a spell's dice scale with: a cantrip's the caster's level, else the slot's.
    pub(super) fn scale_level(&self, who: Who, d: &SpellDef, slot: u32) -> u32 {
        if d.level == 0 {
            // (A monster's cantrips grow with its spellcaster level.)
            self.monster_casting(who).map_or_else(|| self.who_class_level(who), |sc| sc.level.max(1))
        } else {
            slot.max(d.level)
        }
    }

    /// Dice with `MOD` replaced by the caster's spellcasting modifier ("1d8 + MOD" -> "1d8+3").
    pub(super) fn spell_dice(&self, who: Who, dice: &str) -> String {
        let m = self.spell_mod(who);
        let d = dice.replace(' ', "");
        d.replace("+MOD", &format!("{m:+}")).replace("MOD", &m.to_string())
    }

    // ---------------------------------------------------------------- concentration

    /// The spell `who` concentrates on (its effects' source `spell@caster`).
    pub(super) fn concentration_of(&self, who: Who) -> Option<String> {
        match self.sheet(who) {
            Some(s) => s.concentration.as_ref(),
            None => self.skills.npc_concentration.get(&who.uid()),
        }
        .map(|c| c.0.clone())
    }

    /// `who`'s concentration (its effects' source, the seconds left): the world's for the hero, its record's for a
    /// party member (both saved), the running game's for anyone else.
    pub(super) fn concentration_mut(&mut self, who: Who) -> Option<&mut (String, f32)> {
        if self.sheet(who).is_some() {
            return self.sheet_mut(who)?.concentration.as_mut();
        }
        self.skills.npc_concentration.get_mut(&who.uid())
    }

    /// Everyone who concentrates on a spell, the hero first.
    pub(super) fn concentrating(&self) -> Vec<Who> {
        let hero = self.world.hero.concentration.as_ref().map(|_| Who::HERO);
        let members = self.world.party.members.iter().filter(|c| c.sheet.concentration.is_some()).map(super::companions::member_uid);
        hero.into_iter().chain(members.chain(self.skills.npc_concentration.keys().copied()).map(Who::of)).collect()
    }

    /// Starts concentrating on a spell (the old one ends) for `seconds`.
    pub(super) fn begin_concentration(&mut self, who: Who, source: &str, seconds: f32) {
        self.end_concentration(who);
        let on = (source.to_string(), seconds);
        if let Some(s) = self.sheet_mut(who) {
            s.concentration = Some(on);
        } else {
            self.skills.npc_concentration.insert(who.uid(), on);
        }
    }

    /// Ends `who`'s concentration: what the spell gave anyone ends with it.
    pub(super) fn end_concentration(&mut self, who: Who) {
        let held = match self.sheet_mut(who) {
            Some(s) => s.concentration.take(),
            None => self.skills.npc_concentration.remove(&who.uid()),
        };
        if let Some((source, _)) = held {
            self.end_spell_of(&source);
        }
    }

    /// The spell with the effects' source `source` (`bless@UID`) is held no longer: what it gave anyone ends.
    pub(super) fn end_spell_of(&mut self, source: &str) {
        // (A Polymorph ends, conjured creatures go, a lasting area is gone.)
        self.end_shapes_of(source);
        self.end_areas_of(source);
        // (Reverse Gravity: those hanging in the air by it fall, `Buff::Levitated`'s `fall`.)
        let fall_of = |l: &[crate::srd::conditions::ActiveCondition]| {
            l.iter().filter(|a| a.source == source).find_map(|a| match &a.buff {
                Some(crate::srd::conditions::Buff::Levitated { fall }) if !fall.is_empty() => Some(fall.clone()),
                _ => None,
            })
        };
        let mut falls: Vec<(Who, String)> = fall_of(&self.world.hero.effects).map(|f| (Who::HERO, f)).into_iter().collect();
        falls.extend(self.loaded.entities.iter().filter(|e| e.active).filter_map(|e| fall_of(self.effects_of(e)).map(|f| (e.who(), f))));
        crate::srd::conditions::remove_source(&mut self.world.hero.effects, source);
        for effects in self.all_effects_mut() {
            crate::srd::conditions::remove_source(effects, source);
        }
        for (w, dice) in falls {
            self.fall_down(w, &dice);
        }
        if source.starts_with("light@") || self.project.db.spell(source.split('@').next().unwrap_or("")).is_some_and(|d| d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Light { .. }))) {
            self.skills.light = None;
            self.skills.light_on = None;
        }
    }

    /// Concentration's time runs (outside fights by the clock, in fights by rounds).
    pub(super) fn tick_concentration(&mut self, dt: f32) {
        let mut over = Vec::new();
        for who in self.concentrating() {
            let Some((_, t)) = self.concentration_mut(who) else { continue };
            *t -= dt;
            let left = *t;
            if left <= 0.0 {
                over.push(who);
            }
            // (A moment before: what the spell gave its targets may end first.)
            if left <= 0.5 {
                if let Some(source) = self.concentration_of(who) {
                    self.never_come_back(&source);
                }
            }
        }
        for who in over {
            self.concentration_lasted(who);
        }
    }

    /// `who` concentrated on its spell for the whole of its duration: it ends, but for what stays then (Flesh to Stone: petrified
    /// until magic ends it, `SpellPart::Repeat`'s `kept`).
    pub(super) fn concentration_lasted(&mut self, who: Who) {
        if let Some(source) = self.concentration_of(who) {
            let stays = |l: &mut Vec<crate::srd::conditions::ActiveCondition>| {
                for a in l.iter_mut().filter(|a| a.source == source && a.condition.is_some() && a.repeat.as_ref().is_some_and(|r| r.kept && r.then.is_none())) {
                    (a.source, a.repeat, a.remaining) = (String::new(), None, None);
                }
            };
            stays(&mut self.world.hero.effects);
            self.all_effects_mut().for_each(stays);
        }
        self.end_concentration(who);
    }

    /// The spell of `source` lasted for its whole duration: those it holds out of the world who are of the types it doesn't give back
    /// (`SpellPart::NoReturn`: Banishment's fiends) are gone, defeated without a body.
    pub(super) fn never_come_back(&mut self, source: &str) {
        use crate::srd::conditions::Buff;
        let parts = self.project.db.spell(source.split('@').next().unwrap_or("")).map(|d| d.parts.clone()).unwrap_or_default();
        let Some(types) = parts.into_iter().find_map(|p| if let crate::skills::SpellPart::NoReturn { types, at_once: false } = p { Some(types) } else { None }) else { return };
        let held = |e: &&super::RtEntity| e.active && e.companion.is_none() && e.person.own_effects.iter().any(|a| a.source == source && a.buff == Some(Buff::Apart));
        let gone: Vec<Who> = self.loaded.entities.iter().filter(held).map(|e| e.who()).filter(|w| crate::skills::type_matches(&self.who_kind(*w), &types)).collect();
        for who in gone {
            self.gone_for_good(who, "doesn't come back");
        }
    }

    /// `who`, no party member, is gone from the world for good, `said` of it: defeated without a body (out of the fight, which may be over
    /// then). One who can't die stays, on 1 hit point. Whether it is gone.
    pub(super) fn gone_for_good(&mut self, who: Who, said: &str) -> bool {
        let Some(i) = self.who_index(who) else { return false };
        if self.loaded.entities[i].companion.is_some() || self.spared(i) {
            return false;
        }
        let line = format!("{} {}", self.who_name(who), crate::lang::tr_ui(said));
        if self.fight.is_some() { self.fight_log(line) } else { self.ui.toast(line) }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            (f.out, f.down) = (true, false);
        }
        if self.loaded.entities[i].summon.is_some() {
            self.unsummon(i);
        } else {
            self.defeat_gone(i, true);
        }
        self.check_over();
        true
    }

    /// A caster that can't act (incapacitated, stunned, unconscious at 0 HP…) loses its concentration. The one place for
    /// it, however the condition came: once a frame (`update_skills`), as a turn begins, and at once when an event, a poison
    /// or a disease gives it (`give_condition`). Who passes out without having the condition: `expose_to_poison`. A rage ends in
    /// the same moments (`drop_rages`).
    pub(super) fn drop_concentration_when_incapacitated(&mut self) {
        self.drop_rages();
        let mut out = self.concentrating();
        out.retain(|who| !crate::srd::conditions::can_act(self.who_conditions(*who)));
        for who in out {
            self.end_concentration(who);
        }
    }

    /// In a fight: who concentrates on a spell that has nothing left to hold (the only target of a Hold Person made its save, the
    /// last of several is free or dead) concentrates no longer; the spell is over (SRD 5.2.1, *Concentration*: it keeps an
    /// effect active). One that also holds an area, a light, a summoned creature or its caster's own use of it goes on, and one
    /// whose parts leave nothing on anybody (Wind Wall) keeps its time.
    pub(super) fn drop_idle_concentration(&mut self) {
        // (While something is asked nothing is settled yet: Polymorph's beast is still to be chosen.)
        if self.fight.as_ref().is_none_or(|c| c.pending_react.is_some() || c.pending_blow.is_some()) || self.windows.shape_pick.is_some() {
            return;
        }
        for who in self.concentrating() {
            let Some(source) = self.concentration_of(who).filter(|s| !s.starts_with("ready:") && !self.holds_something(s)) else { continue };
            self.end_concentration(who);
            self.fight_log(format!("{}: {} {}", self.who_name(who), self.source_name(&source), crate::lang::tr_ui("ends")));
        }
    }

    /// Whether the spell with the effects' source `source` still holds anything, or is of a kind that never shows what it holds.
    fn holds_something(&self, source: &str) -> bool {
        use crate::skills::SpellPart as P;
        if let Some(d) = self.project.db.spell(source.split('@').next().unwrap_or("")) {
            let holds = d.parts.iter().any(|p| matches!(p, P::Condition { .. } | P::Buff { .. } | P::Mark { .. } | P::Shape { .. } | P::Repeat { .. }));
            if !holds || d.parts.iter().any(|p| matches!(p, P::Light { .. } | P::Script { .. })) {
                return true;
            }
        }
        let wake = super::poisons::WAKE_ON_HIT;
        let on = |l: &[crate::srd::conditions::ActiveCondition]| l.iter().any(|a| a.source.trim_start_matches(wake) == source);
        let dead = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).is_some_and(|f| f.out);
        on(&self.world.hero.effects)
            || self.world.hero.shape.as_ref().is_some_and(|s| s.source == source)
            || self.world.party.members.iter().any(|c| (on(&c.sheet.effects) && !dead(Who::of(super::companions::member_uid(c)))) || c.sheet.shape.as_ref().is_some_and(|s| s.source == source))
            || self.areas.iter().any(|a| a.source == source)
            || self.loaded.entities.iter().any(|e| (on(&e.person.own_effects) && !dead(e.who())) || e.shape.as_ref().is_some_and(|s| s.source == source) || e.summon.as_ref().is_some_and(|s| s.source == source))
    }

    // --------------------------------------------------------------- outside fights

    /// Casts a spell outside a fight (the Spells tab, the action bar's Cast, `cast_spell`): healing and
    /// buffs on the hero (or whom a heal picks), light, Knock on the lock ahead, a ritual
    /// without a slot (10 minutes pass); attacks and saves wait for a fight. `slot`: the slot
    /// level (None = the lowest left); `free`: no slot spent (a scroll, an event).
    pub fn cast_out_of_fight(&mut self, id: &str, slot: Option<u32>, free: bool) -> Result<(), &'static str> {
        let _in = self.put_in_place();
        self.cast_out_of_fight_by(self.actor(), id, slot, free)
    }

    /// [`Self::cast_out_of_fight`] by `who`: the hero or a party member (0.44: its own slots, prepared spells, components,
    /// concentration; a spell on the caster is on it).
    pub(super) fn cast_out_of_fight_by(&mut self, who: Who, id: &str, slot: Option<u32>, free: bool) -> Result<(), &'static str> {
        // (Not among its class's spells now, or without a slot: a feat's or a species' own casting of it.)
        let act = if free || self.can_cast(who, id) { None } else { self.trait_spell(who, id) };
        self.cast_outside(who, id, slot, free, act.as_ref(), who)
    }

    /// The spell of class action `a` (a feat's, a species') cast outside a fight: whom a healing spell heals is asked
    /// with companions around, one with modes asks which.
    pub(super) fn cast_trait_spell(&mut self, who: Who, a: &crate::classes::ClassAct, spell: &str) -> Result<(), &'static str> {
        if self.project.db.spell(spell).is_some_and(|d| !d.modes().is_empty()) {
            self.cast_spell(spell);
            return Ok(());
        }
        if self.project.db.spell(spell).is_some_and(|d| d.heals()) && self.start_heal_pick(who, super::healing::HealSource::ClassAct(a.id.clone())) {
            return Ok(());
        }
        self.cast_outside(who, spell, None, false, Some(a), who)
    }

    /// [`Self::cast_out_of_fight_by`] on `target`; `act`: the class action that casts it without a slot, its use spent
    /// instead and its spellcasting ability used.
    pub(super) fn cast_outside(&mut self, who: Who, id: &str, slot: Option<u32>, free: bool, act: Option<&crate::classes::ClassAct>, target: Who) -> Result<(), &'static str> {
        // (In the mode chosen for it, `SpellPart::Mode`.)
        let d = self.project.db.spell(id).map(|d| d.in_mode(self.resolving.mode)).ok_or("No such spell")?;
        if self.fight.is_some() {
            return Err("In a fight: use the action bar");
        }
        if d.casting == crate::skills::SpellCast::AfterHit {
            return Err("Cast it right after a melee hit");
        }
        // (Out of the world, or a cloud: its caster ends it by casting it again, which costs nothing.)
        if act.is_none() && self.steps_back(who, &d) {
            return Ok(());
        }
        if let Some(a) = act {
            if let Some(why) = self.trait_spell_refusal(who, a) {
                return Err(why);
            }
        }
        // A combat spell at an enemy in sight starts a fight: the spell waits, aimed at the
        // nearest enemy, for the hero's first turn (its slot is spent when it is cast).
        if d.starts_fight() {
            if free {
                return Err("Only in a fight");
            }
            if act.is_none() && !self.can_cast(who, id) && d.level > 0 {
                return Err(self.cast_refusal(who, id, "You can't cast that spell"));
            }
            let reach = match d.range {
                crate::skills::SpellRange::Feet(f) => (f as f32 / 5.0).max(1.0),
                _ => 1.5,
            }
            .min(super::combat::ATTACK_SIGHT);
            if !self.hostile_in_sight(super::combat::ATTACK_SIGHT) {
                return Err("No enemy in sight");
            }
            let target = self.opening_target(None, reach).or_else(|| self.opening_target(None, super::combat::ATTACK_SIGHT));
            let aim = act.map_or_else(|| super::turns::Aim::Cast(id.to_string(), slot.unwrap_or(d.level)), |a| super::turns::Aim::Feature(a.id.clone()));
            self.turns.opening = Some((aim, target, who));
            if self.start_combat(true, true) {
                return Ok(());
            }
            self.turns.opening = None;
            return Err("Only in a fight");
        }
        if d.story_only && !free {
            return Err("Nothing happens");
        }
        if d.verbal() && self.silenced(who) {
            return Err("Silence: no words of magic here");
        }
        if self.in_antimagic(who) {
            return Err("Antimagic: no magic works here");
        }
        if self.hops_unseen(who, &d) || self.no_place_seen(who, &d) {
            return Err("You can't see them");
        }
        if self.harmless(who) {
            return Err("Not in this shape");
        }
        if !free && !self.has_costly(who, &d) {
            return Err("Its costly component is missing");
        }
        // A ritual (SRD 5.2.1): a ritual spell it has prepared (a wizard's Ritual Adept: any of its
        // spellbook), no slot, ten minutes.
        let ritual = !free && act.is_none() && d.ritual && self.ritual_ready(who, id);
        let slot = if act.is_some() {
            d.level
        } else if free || d.level == 0 || ritual {
            slot.unwrap_or(d.level)
        } else {
            if !self.can_cast(who, id) {
                return Err(self.cast_refusal(who, id, "You can't cast that spell"));
            }
            let s = match slot {
                Some(s) if s >= d.level && self.slots_left(who)[s.clamp(1, 9) as usize - 1] > 0 => s,
                Some(_) => return Err("No spell slot left"),
                None => self.lowest_slot(who, d.level).ok_or("No spell slot left")?,
            };
            self.spend_slot(who, s);
            s
        };
        // (SRD 5.2.1, *Longer Casting Times*: casting for a minute or more, as a ritual is, takes concentration all the while,
        // so what the caster concentrated on is over, whatever the spell.)
        if ritual || matches!(d.casting, crate::skills::SpellCast::Minutes(_)) {
            self.end_concentration(who);
        }
        if ritual {
            self.pass_hours(10.0 / 60.0);
        }
        if !free {
            self.use_costly(who, &d);
        }
        if let Some(a) = act {
            if let crate::classes::ActEffect::Spell { ability, .. } = &a.effect {
                self.resolving.ability.set(*ability);
            }
        }
        self.acted_openly(who);
        // (Its area as large as the slot makes it: Fog Cloud.)
        let d = d.at_slot(slot);
        let mut targets = vec![target];
        targets.extend(self.fellow_targets(who, &d, slot, target));
        // (Everybody may be in its area, friend or not, and it starts no fight: Zone of Truth takes who stands around the caster.)
        if d.area.is_some() && d.parts.contains(&crate::skills::SpellPart::Willing) && d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Save { .. })) {
            targets.extend(self.bystanders(who, &d));
            targets.retain(|w| self.may_be_taken(who, &d, *w));
        }
        self.resolve_spell(who, &d, slot, &targets, None);
        if let Some(a) = act {
            self.resolving.ability.set(None);
            if !a.resource.is_empty() {
                self.pay_class_resource(who, &a.resource);
            }
        }
        let mode = self.project.db.spell(id).and_then(|s| s.modes().get(self.resolving.mode).map(|m| format!(" ({})", crate::lang::tr(m)))).unwrap_or_default();
        self.resolving.mode = 0;
        self.ui.toast(format!("{}{mode}", crate::lang::tr(&d.name)));
        Ok(())
    }

    /// Whether `who` is out of the world, or can do nothing but float, by its own spell `d` (Etherealness, Gaseous Form): the spell
    /// ends then, on everyone it was cast on.
    pub(super) fn steps_back(&mut self, who: Who, d: &SpellDef) -> bool {
        use crate::srd::conditions::Buff;
        let source = self.spell_source(who, d);
        if !self.who_conditions(who).iter().any(|a| a.source == source && matches!(a.buff, Some(Buff::Apart | Buff::Harmless))) {
            return false;
        }
        if self.concentration_of(who).as_deref() == Some(source.as_str()) {
            self.end_concentration(who);
        } else {
            self.end_spell_of(&source);
        }
        self.ui.toast(format!("{} {}", crate::lang::tr(&d.name), crate::lang::tr_ui("ends")));
        true
    }

    /// The characters of the map outside the party in the area of spell `d` cast outside a fight, around the caster.
    fn bystanders(&self, who: Who, d: &SpellDef) -> Vec<Who> {
        let reach = d.area.as_ref().map_or(0, |a| (a.feet / 5).max(1) as i32);
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && e.kind == crate::entity::EntityKind::Character && e.companion.is_none() && e.max_hp > 0 && self.hp_of(e) > 0)
            .map(|e| e.who())
            .filter(|w| self.who_dist(who, *w) <= reach && d.allows_type(&self.who_kind(*w)) && self.may_be_taken(who, d, *w))
            .collect()
    }

    /// Whom a spell cast outside a fight takes besides `target`: others of the party, the nearest to the caster first, as many as it
    /// has targets at slot level `slot` (Bless's three, Fly's one more a slot level). They come close for a touch: a member
    /// within 30 feet counts.
    fn fellow_targets(&self, who: Who, d: &SpellDef, slot: u32, target: Who) -> Vec<Who> {
        let n = d.target_count(slot).unwrap_or(1).saturating_sub(1) as usize;
        if n == 0 || d.offensive() {
            return Vec::new();
        }
        let near = d.range.tiles().max(6);
        let party = std::iter::once(Who::HERO).chain(self.world.party.members.iter().map(|c| Who::of(super::companions::member_uid(c))));
        let mut more: Vec<Who> = party.filter(|w| *w != target && self.body(*w).is_some() && self.who_hp(*w).0 > 0 && self.who_dist(who, *w) <= near && d.allows_type(&self.who_kind(*w)) && self.may_be_taken(who, d, *w) && self.gains_from(d, slot, *w)).collect();
        more.sort_by_key(|w| (self.need_of(d, *w), self.who_dist(who, *w)));
        more.truncate(n);
        more
    }

    /// *Cast spell* / `cast_spell`: `caster` (whoever set the event off: a party member, else the hero) casts `spell` on
    /// `target` ("" = itself, "player" = the hero, or a character on this map), with its slot unless `free`.
    pub(super) fn cast_spell_action(&mut self, spell: &str, target: &str, free: bool, owner: Option<u32>, caster: Who) {
        let Some(d) = self.project.db.spell(spell).cloned() else {
            crate::say!(Game, "Cast spell: no spell '{spell}'");
            return;
        };
        // (The caster is whoever set the event off, 0.44: "" aims at the caster itself, "player" at the hero.)
        let who = if target.is_empty() {
            caster
        } else if target.eq_ignore_ascii_case("player") {
            Who::HERO
        } else {
            match self.entity_index(target, owner) {
                Some(i) => self.loaded.entities[i].who(),
                None => {
                    crate::say!(Game, "Cast spell: no character '{target}' on this map");
                    return;
                }
            }
        };
        let slot = if free || d.level == 0 {
            d.level
        } else {
            match self.lowest_slot(caster, d.level) {
                Some(s) if self.known_or_prepared(caster, spell) => {
                    self.spend_slot(caster, s);
                    s
                }
                _ => {
                    self.ui.toast(format!("{}: {}", crate::lang::tr(&d.name), crate::lang::tr_ui("No spell slot left")));
                    return;
                }
            }
        };
        let d = d.at_slot(slot);
        let at = self.who_tile(who);
        self.spell_impact(&d, crate::grid::feet_spot(at, self.ts()));
        self.resolve_spell(caster, &d, slot, &[who], Some(at));
    }

    /// Whether `who` can cast ritual spell `id` as a ritual: prepared (or known by a caster that
    /// knows its spells), or in a spellbook with Ritual Adept.
    pub(super) fn ritual_ready(&self, who: Who, id: &str) -> bool {
        let casters = self.casting_classes(who);
        if casters.is_empty() {
            return false;
        }
        if self.prepared_of(who).iter().any(|x| x == id) {
            return true;
        }
        let known = self.known_of(who).iter().any(|x| x == id);
        known && casters.iter().any(|(c, sc, _)| !c.prepares() || (sc.ritual && sc.kind == CasterKind::Spellbook))
    }

    /// Whether `who` knows spell `id` (of level 1 or higher) without having it prepared, and must prepare it to cast it
    /// (each of its casting classes prepares its spells: a wizard's spellbook).
    pub(super) fn unprepared(&self, who: Who, id: &str) -> bool {
        let casters = self.casting_classes(who);
        self.project.db.spell(id).is_some_and(|d| d.level >= 1)
            && !casters.is_empty()
            && casters.iter().all(|(c, _, _)| c.prepares())
            && self.known_of(who).iter().any(|x| x == id)
            && !self.prepared_of(who).iter().any(|x| x == id)
    }

    /// Whether the caster knows (or has prepared) a spell: what it may cast with a slot or as a ritual.
    pub(super) fn known_or_prepared(&self, who: Who, id: &str) -> bool {
        self.known_of(who).iter().any(|x| x == id) || self.prepared_of(who).iter().any(|x| x == id)
    }

    /// A spell scroll or book (an item that `teaches`): a wizard with the spell on its list copies
    /// it into the spellbook; another caster with it on its list casts it once from a scroll (a
    /// `consumable` item; a book only teaches wizards); anyone else can't use it. Returns true
    /// when the item is used up.
    pub(super) fn read_scroll(&mut self, who: Who, spell: &str, consumable: bool) -> Result<bool, &'static str> {
        let Some(d) = self.project.db.spell(spell).cloned() else {
            crate::say!(Game, "unknown spell '{spell}'");
            return Err("Nothing happens");
        };
        let name = crate::lang::tr(&d.name);
        if !self.on_list(who, &d) {
            return Err("You can't make sense of this scroll");
        }
        let wizard = self.casting_classes(who).iter().any(|(c, sc, _)| sc.kind == CasterKind::Spellbook && d.classes.contains(&c.id));
        if wizard && d.level > self.max_spell_level(who) {
            return Err("This spell is beyond you yet");
        }
        if wizard && d.level >= 1 && !self.known_of(who).iter().any(|s| s == spell) {
            self.add_known(who, &[spell.to_string()]);
            self.audio.play(&self.project.config.sfx.pickup);
            self.ui.toast(crate::lang::tr_ui("Copied into your spellbook: {}").replace("{}", &name));
            return Ok(true);
        }
        if !consumable {
            if !wizard {
                return Err("Only a wizard can learn from this book");
            }
            self.ui.toast(crate::lang::tr_ui("You already know {}").replace("{}", &name));
            return Ok(false);
        }
        if self.fight.is_some() {
            // (It is used up when the spell is cast.)
            return self.scroll_in_fight(who, spell).map(|_| false);
        }
        // (Which of its ways first, `SpellPart::Mode`; it is used up when it is cast.)
        if !d.modes().is_empty() && !d.starts_fight() {
            self.open_mode_list(who, &d, d.level, |k| super::actionbar::BarPick::ScrollMode(spell.to_string(), k));
            return Ok(false);
        }
        self.cast_out_of_fight_by(who, spell, Some(d.level), true).map(|_| true)
    }

    /// The level-up's spell picks of class `c` at `level` (see [`ClassDef::spell_gains`]).
    pub(super) fn spell_gains(c: &ClassDef, level: u32) -> (u32, u32) {
        c.spell_gains(level)
    }

    /// The spells of class `c`'s list a level-up offers: cantrips, or spells of levels with a slot at `level`.
    pub(super) fn spell_options(&self, c: &ClassDef, level: u32, cantrips: bool, known: &[String]) -> Vec<(String, String)> {
        let max = (1..=9u32).rev().find(|l| c.number(level, &format!("spellcasting.spell_slots_level_{l}")) > 0).unwrap_or(0);
        self.project
            .db
            .spells
            .iter()
            .filter(|d| !d.story_only && d.classes.contains(&c.id) && !known.contains(&d.id))
            .filter(|d| if cantrips { d.level == 0 } else { d.level >= 1 && d.level <= max })
            .map(|d| (d.id.clone(), format!("{} ({})", d.name, if d.level == 0 { crate::lang::tr_ui("cantrip").into_owned() } else { format!("{}", d.level) })))
            .collect()
    }

    /// `slots=1:2/3,2:0/2 pact=… prepared=[…] concentration=…` (status): the hero's.
    pub(super) fn spells_status(&self) -> String {
        let (max, left) = (self.slot_max(Who::HERO), self.slots_left(Who::HERO));
        let slots: Vec<String> = (0..9).filter(|k| max[*k] > 0).map(|k| format!("{}:{}/{}", k + 1, left[k], max[k])).collect();
        // (Pact Magic apart: its level, left / all.)
        let pact = self.pact_apart(Who::HERO).map_or("-".to_string(), |(l, n)| format!("{l}:{}/{n}", n.saturating_sub(self.world.hero.pact_spent)));
        format!(
            "slots={} pact={pact} prepared={:?} prepare_max={} swaps={} concentration={} dc={} spell_attack={:+}",
            if slots.is_empty() { "-".to_string() } else { slots.join(",") },
            self.prepared_of(Who::HERO),
            self.prepare_max(Who::HERO),
            self.world.hero.prepare_swaps,
            self.world.hero.concentration.as_ref().map_or("-".to_string(), |c| format!("{}:{:.0}", c.0.split('@').next().unwrap_or(""), c.1)),
            self.spell_dc(Who::HERO),
            self.spell_attack_bonus(Who::HERO)
        )
    }

    /// A boon or bane in a few words ("+1d4 to attack rolls", "AC 16").
    pub(super) fn buff_summary(buff: &crate::srd::conditions::Buff) -> String {
        use crate::srd::conditions::Buff as B;
        // (Dice in the player's letters: "+1W4" in German.)
        let text = match buff {
                B::AttackDie { dice, minus } => format!("{}{dice} {}", if *minus { "-" } else { "+" }, crate::lang::tr_ui("to attack rolls")),
                B::SaveDie { dice, minus } => format!("{}{dice} {}", if *minus { "-" } else { "+" }, crate::lang::tr_ui("to saving throws")),
                B::Ac { bonus } => format!("{} {bonus:+}", crate::lang::tr_ui("AC")),
                B::AcBase { base } => format!("{} {base} + {}", crate::lang::tr_ui("AC"), crate::srd::abilities::Ability::Dex.shown()),
                B::Speed { feet } => format!("{} {}{}", crate::lang::tr_ui("Speed"), if *feet >= 0 { "+" } else { "" }, crate::lang::feet(*feet as f32)),
                B::Haste => crate::lang::tr_ui("Haste").into_owned(),
                B::Resistance { types } => format!("{} {}", crate::lang::tr_ui("Resistance"), types.join(", ")),
                B::AbilityScore { ability, score } => format!("{} {score}", ability.shown()),
                B::PoisonSaves => crate::lang::tr_ui("Advantage on saves against poison").into_owned(),
                B::Sense { sense, feet } => if *feet == 0 { crate::lang::tr_ui(sense.label()).into_owned() } else { format!("{} {}", crate::lang::tr_ui(sense.label()), crate::lang::feet(*feet as f32)) },
            B::HitDamage { dice, damage_type, .. } => format!("+{dice}{} {}", damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id()))), crate::lang::tr_ui("on hits")),
            B::CheckDie { dice } => format!("+{dice} {}", crate::lang::tr_ui("to a check")),
            B::CheckAdvantage { ability } => format!("{} {}", crate::lang::tr_ui("Advantage on checks"), ability.map_or(String::new(), |a| a.shown())),
            B::NextAttack { .. } => crate::lang::tr_ui("Advantage on the next attack").into_owned(),
            B::Hope => crate::lang::tr_ui("Advantage on WIS and death saves, the most healing").into_owned(),
            B::AcMin { ac } => format!("{} {ac}", crate::lang::tr_ui("AC")),
            B::WeaponDie { dice } => format!("{} {dice}", crate::lang::tr_ui("Weapon")),
            B::Blur => crate::lang::tr_ui("Attackers have disadvantage").into_owned(),
            B::Images { count } => format!("{count} {}", crate::lang::tr_ui("images")),
            B::Sanctuary { .. } => crate::lang::tr_ui("Attackers must save first").into_owned(),
            B::Warded { types } => format!("{}: {}", crate::lang::tr_ui("Protection from"), types.join(", ")),
            B::DeathWard => crate::lang::tr_ui("Death Ward").into_owned(),
            B::Bond { .. } => crate::lang::tr_ui("AC and saves +1, resistance; the caster shares the damage").into_owned(),
            B::FeatherFall => crate::lang::tr_ui("No falling damage").into_owned(),
            B::Jump { times } => format!("{} x{times}", crate::lang::tr_ui("Jumps")),
            B::SpiderClimb => crate::lang::tr_ui("Climbs walls").into_owned(),
            B::Fly { feet } => format!("{} {}", crate::lang::tr_ui("Flies"), crate::lang::feet(*feet as f32)),
            B::Tongues => crate::lang::tr_ui("Understands every language").into_owned(),
            B::SkillBonus { skill, bonus } => format!("{bonus:+} {skill}"),
            B::Detect { what } => format!("{} {}", crate::lang::tr_ui("Senses"), what.join(", ")),
            B::ConditionImmunity { conditions } => format!("{} {}", crate::lang::tr_ui("Immune to"), conditions.iter().map(|c| crate::lang::tr_ui(c.name()).into_owned()).collect::<Vec<_>>().join(", ")),
            B::NoHealing => crate::lang::tr_ui("No healing").into_owned(),
            B::Exposed { once } => crate::lang::tr_ui(if *once { "Advantage on the next attack against it" } else { "Attacks against it have advantage" }).into_owned(),
            B::DamageDie { dice, minus } => format!("{}{dice} {}", if *minus { "-" } else { "+" }, crate::lang::tr_ui("to damage rolls")),
            B::Again { .. } => crate::lang::tr_ui("Can be used again").into_owned(),
            B::Curse { name, .. } => format!("{}: {}", crate::lang::tr_ui("Curse"), crate::lang::tr(name)),
            B::Compelled { toward, in_place, .. } => crate::lang::tr_ui(if *in_place { "Dances in place" } else if *toward { "Walks toward the caster" } else { "Walks away from the caster" }).into_owned(),
            B::Retaliate { dice, damage_type } => format!("{dice}{} {}", damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id()))), crate::lang::tr_ui("to melee attackers")),
            B::Lingers => crate::lang::tr_ui("The spell lingers").into_owned(),
            B::Advantage { saves, attacks, checks, only } => {
                if *saves && *attacks && *checks {
                    crate::lang::tr_ui("Advantage on every D20 test").into_owned()
                } else {
                    let what = [(*saves, if only.is_empty() { "Advantage on every save" } else { "Advantage on saves" }), (*attacks, "Advantage on attacks"), (*checks, "Advantage on checks")];
                    let what = what.iter().filter(|x| x.0).map(|x| crate::lang::tr_ui(x.1).into_owned()).collect::<Vec<_>>().join(", ");
                    let only: Vec<String> = only.iter().map(|a| a.shown().to_string()).collect();
                    if only.is_empty() { what } else { format!("{what} ({})", only.join(", ")) }
                }
            }
            B::Guarded => crate::lang::tr_ui("Attackers have disadvantage").into_owned(),
            B::SpeedTimes { times } => format!("{} {}", crate::lang::tr_ui("Speed"), if *times <= 0.0 { "0".to_string() } else { format!("x{times}") }),
            B::Disadvantage { saves, attacks, checks, once, ability } => {
                let what: Vec<String> = [(*saves, "Disadvantage on saves"), (*attacks, "Disadvantage on attacks"), (*checks, "Disadvantage on checks"), (*once && !*attacks, "Disadvantage on the next attack")].iter().filter(|x| x.0).map(|x| crate::lang::tr_ui(x.1).into_owned()).collect();
                format!("{}{}", what.join(", "), ability.map_or(String::new(), |a| format!(" ({})", a.shown())))
            }
            B::NoOpportunity => crate::lang::tr_ui("No opportunity attacks").into_owned(),
            B::OneThing => crate::lang::tr_ui("Only one a turn: move, action or bonus action").into_owned(),
            B::NoReactions => crate::lang::tr_ui("No reactions").into_owned(),
            B::OneAction => crate::lang::tr_ui("Only one a turn: action or bonus action").into_owned(),
            B::SaveBonus { bonus, ability } => format!("{bonus:+} {}{}", crate::lang::tr_ui("to saving throws"), ability.map_or(String::new(), |a| format!(" ({})", a.shown()))),
            B::OneAttack => crate::lang::tr_ui("Only one attack a turn").into_owned(),
            B::MoreMaxHp { hp } => crate::lang::tr_ui("Hit point maximum +{}").replacen("{}", &hp.to_string(), 1),
            B::Commanded { word, .. } => crate::lang::tr_ui(word.does()).into_owned(),
            B::Interposed { .. } => crate::lang::tr_ui("Half cover against that foe").into_owned(),
            B::AttacksOn { .. } => crate::lang::tr_ui("Disadvantage on attacks against the caster").into_owned(),
            B::Falters { ability, .. } => format!("{}: {}", ability.shown(), crate::lang::tr_ui("a save each turn or it only dodges")),
            B::Indifferent => crate::lang::tr_ui("Indifferent about its foes").into_owned(),
            B::CheckLoss { dice } => format!("-{dice} {}", crate::lang::tr_ui("to ability checks")),
            B::Apart => crate::lang::tr_ui("Out of the world: nothing reaches it, nor it anything").into_owned(),
            B::Swallowed { .. } => crate::lang::tr_ui("Swallowed: only the creature it is inside reaches it, and it only that one").into_owned(),
            B::Blinks => crate::lang::tr_ui("Out of the world between its turns on 4 or more of a d6").into_owned(),
            B::Harmless => crate::lang::tr_ui("No attacks, no spells").into_owned(),
            B::SkillAdvantage { skill } => format!("{} {}", crate::lang::tr_ui("Advantage on checks"), crate::lang::tr_ui(crate::srd::abilities::skill(skill).map_or(skill, |s| s.1))),
            B::CheckFloor { ability, at_least } => format!("{}: d20 {at_least}+", ability.shown()),
            B::Carries { pounds } => format!("{} +{}", crate::lang::tr_ui("Carries"), crate::lang::pounds(*pounds as f32)),
            B::Disguised { .. } => crate::lang::tr_ui("Taken for somebody else").into_owned(),
            B::Quarry { .. } => crate::lang::tr_ui("Advantage on checks to find it").into_owned(),
            B::Burning => crate::lang::tr_ui("Burning").into_owned(),
            B::NaturalWeapon { dice, damage_type } => format!("{} {dice} {}", crate::lang::tr_ui("Unarmed strike"), crate::lang::tr_ui(damage_type.id())),
            B::Truthful => crate::lang::tr_ui("Can't lie").into_owned(),
            B::Maddened => crate::lang::tr_ui("Out of its mind: a d8 says what it does").into_owned(),
            B::Confused => crate::lang::tr_ui("Confused: a d10 says what it does").into_owned(),
            B::SomaticFails { percent } => crate::lang::tr_ui("Spells may fail ({}%)").replacen("{}", &percent.to_string(), 1),
            B::LessMaxHp { hp } => crate::lang::tr_ui("Hit point maximum -{}").replacen("{}", &hp.to_string(), 1),
            B::MaxHpKept => crate::lang::tr_ui("Hit point maximum can't be lowered").into_owned(),
            B::Outlined => crate::lang::tr_ui("Glows: can't be invisible").into_owned(),
            B::Levitated { fall } if fall.is_empty() => crate::lang::tr_ui("Hangs in the air, out of melee reach").into_owned(),
            B::Levitated { fall } => format!("{}, {fall} {}", crate::lang::tr_ui("Hangs in the air, out of melee reach"), crate::lang::tr_ui("when it falls")),
        };
        crate::lang::dice(&text)
    }

    /// What a spell does, in a line: "Ranged spell attack, 1d10 fire", "DEX save for half, 8d6
    /// fire", "Heals 1d8+3", the conditions and buffs (the dice at `slot`, a cantrip's at the
    /// caster's level).
    pub(super) fn spell_summary(&self, who: Who, d: &SpellDef, slot: u32) -> String {
        use crate::skills::SpellPart as P;
        // (Magic Weapon's bonus from a higher slot.)
        let d = &d.clone().at_slot(slot);
        let lvl = self.scale_level(who, d, slot);
        let mut out: Vec<String> = Vec::new();
        for p in &d.parts {
            match p {
                P::Attack { ranged, .. } => out.push(crate::lang::tr_ui(if *ranged { "Ranged spell attack" } else { "Melee spell attack" }).into_owned()),
                P::Save { ability, half, .. } => out.push(format!("{} {}{}", ability.shown(), crate::lang::tr_ui("save"), if *half { format!(" ({})", crate::lang::tr_ui("half")) } else { String::new() })),
                P::Damage { by_level, damage_type } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{}{}", crate::lang::dice(&self.spell_dice(who, x)), damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id())))));
                    }
                }
                P::Heal { by_level, .. } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{} {}", crate::lang::tr_ui("Heals"), crate::lang::dice(&self.spell_dice(who, x))));
                    }
                }
                P::TempHp { by_level } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{} {}", crate::lang::dice(&self.spell_dice(who, x)), crate::lang::tr_ui("temporary HP")));
                    }
                }
                P::Condition { condition, .. } => out.push(crate::lang::tr_ui(condition.name()).into_owned()),
                P::Targets { .. } => out.extend(d.target_count(slot).filter(|n| *n > 1 && *n != crate::skills::ANY_NUMBER).map(|n| format!("x{n}"))),
                P::Buff { buff, .. } => out.push(Self::buff_summary(buff)),
                P::Mark { buff } => out.push(Self::buff_summary(buff)),
                P::Teleport => out.push(crate::lang::tr_ui("Teleport").into_owned()),
                P::Dispel => out.push(crate::lang::tr_ui("Ends spells").into_owned()),
                P::RevealTraps => out.push(crate::lang::tr_ui("Finds traps").into_owned()),
                P::Revive { full, .. } => out.push(crate::lang::tr_ui(if *full { "Brings back the dead, healed" } else { "Brings back the dead" }).into_owned()),
                P::Counter => out.push(crate::lang::tr_ui("Stops a spell being cast").into_owned()),
                P::Lasting { effect } => {
                    let what = [(effect.obscures, "Fog"), (effect.dark, "Darkness"), (effect.difficult, "Difficult terrain"), (effect.silence, "Silence"), (effect.wall, "Wall"), (effect.repeat, "Lasting"), (effect.ward > 0, "Wards off spells"), (effect.no_magic, "Antimagic"), (effect.keep_out, "Keeps creatures out")];
                    out.extend(what.iter().filter(|w| w.0).map(|w| crate::lang::tr_ui(w.1).into_owned()));
                }
                P::HpPool { by_level, condition } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{} {}: {}", crate::lang::dice(&self.spell_dice(who, x)), crate::lang::tr_ui("HP"), crate::lang::tr_ui(condition.name())));
                    }
                }
                P::Light { .. } => out.push(crate::lang::tr_ui("Light").into_owned()),
                P::Unlock => out.push(crate::lang::tr_ui("Opens locks").into_owned()),
                P::Stabilize => out.push(crate::lang::tr_ui("Stabilizes").into_owned()),
                P::Cure { conditions, contagion, exhaustion, curse, max_hp } => {
                    let mut what: Vec<String> = conditions.iter().map(|c| crate::lang::tr_ui(c.name()).into_owned()).collect();
                    if *contagion {
                        what.push(crate::lang::tr_ui("a magical contagion").into_owned());
                    }
                    if *exhaustion {
                        what.push(crate::lang::tr_ui("a level of exhaustion").into_owned());
                    }
                    if *curse {
                        what.push(crate::lang::tr_ui("curses").into_owned());
                    }
                    if *max_hp {
                        what.push(crate::lang::tr_ui("a lowered hit point maximum").into_owned());
                    }
                    out.push(format!("{} {}", crate::lang::tr_ui("Ends"), what.join(" / ")));
                }
                P::Script { .. } => {}
                P::Shape { types, .. } => out.push(crate::lang::tr_ui(if types.is_empty() { "A beast's shape" } else { "Another creature's shape" }).into_owned()),
                P::Mend => out.push(crate::lang::tr_ui("Mends one thing").into_owned()),
                P::NoReturn { at_once: true, .. } => out.push(crate::lang::tr_ui("Gone for good on a failed save").into_owned()),
                P::NoReturn { .. } => out.push(crate::lang::tr_ui("Creatures of other planes don't come back after the whole duration").into_owned()),
                P::Ignites { .. } => out.push(crate::lang::tr_ui("Sets what can burn alight").into_owned()),
                P::Reassert { count, per_slot } => out.push(crate::lang::tr_ui("Keeps hold of up to {} it made before").replacen("{}", &(count + per_slot * slot.saturating_sub(d.level)).to_string(), 1)),
                P::Summon { creature, count, scale, hours } => {
                    let name = self.project.db.character(creature).map_or(creature.clone(), |c| crate::lang::tr(&c.name));
                    let count = scale.as_ref().map_or(*count, |s| s.count(*count, d.level, slot.max(d.level), self.spell_mod(who)));
                    out.push(format!("{} {name}{}", crate::lang::tr_ui("Summons"), if count > 1 { format!(" x{count}") } else { String::new() }));
                    // (A spirit growing with the slot: its numbers at this one.)
                    if let (Some(sc), Some(mut b)) = (scale, self.project.db.character(creature).and_then(|c| c.stats.clone())) {
                        sc.apply(&mut b, d.level, slot.max(d.level), self.spell_attack_bonus(who), self.spell_dc(who));
                        out.push(format!("{} {}, {} {}", crate::lang::tr_ui("AC"), b.ac, b.hp, crate::lang::tr_ui("HP")));
                    }
                    if *hours > 0 {
                        out.push(crate::lang::tr_ui("for {} hours").replacen("{}", &hours.to_string(), 1));
                    }
                }
                P::Travel { mark, marked, .. } => out.push(crate::lang::tr_ui(if *mark { "Marks this place" } else if *marked { "Back to the marked place" } else { "Takes the party to a place" }).into_owned()),
                P::WeaponAttack => out.push(crate::lang::tr_ui("Weapon attack").into_owned()),
                P::Burst { ability, feet, by_level, damage_type, .. } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{} {}: {} {}, {}{}", crate::lang::tr_ui("Bursts"), crate::lang::feet(*feet as f32), ability.shown(), crate::lang::tr_ui("save"), crate::lang::dice(&self.spell_dice(who, x)), damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id())))));
                    }
                }
                P::ExtraTurns { dice } => out.push(format!("{} {}", crate::lang::dice(dice), crate::lang::tr_ui("turns in a row"))),
                P::Repeat { no_save: true, by_level, damage_type, .. } => out.push(match crate::skills::dice_at(by_level, lvl) {
                    Some(x) => format!("{}: {}{}", crate::lang::tr_ui("Damage each turn"), crate::lang::dice(&self.spell_dice(who, x)), damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id())))),
                    None => crate::lang::tr_ui("Damage each turn").into_owned(),
                }),
                P::Repeat { skill, damage, by_level, damage_type, .. } if !skill.is_empty() => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl).filter(|_| *damage) {
                        out.push(format!("{}: {}{}", crate::lang::tr_ui("Damage each turn"), crate::lang::dice(&self.spell_dice(who, x)), damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id())))));
                    }
                    out.push(format!("{}: {}", crate::lang::tr_ui("A check each turn ends it"), crate::lang::tr_ui(crate::srd::abilities::skill(skill).map_or(skill, |s| s.1))));
                }
                P::Repeat { hurt: true, no_turns: true, .. } => out.push(crate::lang::tr_ui("Saves again when hurt").into_owned()),
                P::Repeat { then, .. } => out.push(match then {
                    Some(c) => format!("{}: {}", crate::lang::tr_ui("Saves again each turn"), crate::lang::tr_ui(c.name())),
                    None => crate::lang::tr_ui("Saves again each turn").into_owned(),
                }),
                P::Again { when_down: false, .. } => out.push(crate::lang::tr_ui("Again on later turns").into_owned()),
                P::Again { .. } => {}
                P::Drain => out.push(crate::lang::tr_ui("Heals the caster by half the damage").into_owned()),
                P::Push { feet, toward, per_mod } => out.push(format!("{} {}", crate::lang::tr_ui(if *toward { "Pulls" } else { "Pushes" }), crate::lang::feet((*feet + per_mod * self.spell_mod(who).max(0) as u32) as f32))),
                P::Kill { hp, falls } => out.push(format!("{} {hp} {}", crate::lang::tr_ui(if *falls { "Drops to 0 HP at" } else { "Kills at" }), crate::lang::tr_ui("HP"))),
                P::Ends { hurt, shaken, acts, .. } => out.extend([(*hurt, "Ends when hurt"), (*shaken, "Another's action ends it"), (*acts, "Ends when it attacks, casts or deals damage")].iter().filter(|x| x.0).map(|x| crate::lang::tr_ui(x.1).into_owned())),
                P::Spares { types } => out.push(format!("{}: {}", crate::lang::tr_ui("Always save"), types.join(", "))),
                P::ThenSave { ability, .. } => out.push(format!("{}: {}", crate::lang::tr_ui("Then a save"), ability.shown())),
                P::LowerMaxHp { .. } => out.push(crate::lang::tr_ui("Lowers the hit point maximum").into_owned()),
                P::OnSave => out.push(crate::lang::tr_ui("On a successful save").into_owned()),
                P::RaiseMaxHp { by_level } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{}: {}", crate::lang::tr_ui("Raises the hit point maximum"), crate::lang::dice(&self.spell_dice(who, x))));
                    }
                }
                P::ShortRest => out.push(crate::lang::tr_ui("The benefits of a short rest").into_owned()),
                P::Escape => out.push(crate::lang::tr_ui("A Strength (Athletics) check breaks free").into_owned()),
                P::SaveOf { types, from_size, how } => {
                    let mut whom: Vec<String> = types.clone();
                    whom.extend(from_size.map(|z| format!("{}+", crate::lang::tr_ui(z.name()))));
                    let how = match how {
                        crate::skills::SaveHow::Fails => "Always fail the save",
                        crate::skills::SaveHow::Disadvantage => "Disadvantage on the save",
                        crate::skills::SaveHow::Advantage => "Advantage on the save",
                    };
                    out.push(format!("{}: {}", crate::lang::tr_ui(how), whom.join(", ")));
                }
                // (How it is aimed and whom it takes: its description says it.)
                P::AreaGrows { .. } | P::Willing | P::Seen | P::NearFirst { .. } | P::InSight | P::PlaceInSight { .. } | P::NotCaster | P::Lasts { .. } => {}
                P::Reach { .. } | P::Breached => {}
                P::Later { by_level, damage_type } => {
                    if let Some(x) = crate::skills::dice_at(by_level, lvl) {
                        out.push(format!("{}{} {}", crate::lang::dice(&self.spell_dice(who, x)), damage_type.map_or(String::new(), |t| format!(" {}", crate::lang::tr_ui(t.id()))), crate::lang::tr_ui("at the end of its next turn")));
                    }
                }
                P::Leaps { feet } => out.push(format!("{} {}", crate::lang::tr_ui("Leaps on when two dice match"), crate::lang::feet(*feet as f32))),
                P::Only { types, not, hp_at_most, hp_over, up_to_size, held } => {
                    let mut what: Vec<String> = Vec::new();
                    if let Some(z) = up_to_size {
                        what.push(crate::lang::tr_ui("{} or smaller").replacen("{}", &crate::lang::tr_ui(z.name()), 1));
                    }
                    if *held {
                        what.push(crate::lang::tr_ui("the one it holds").into_owned());
                    }
                    if !types.is_empty() {
                        what.push(format!("{}{}", if *not { format!("{} ", crate::lang::tr_ui("not")) } else { String::new() }, types.join(", ")));
                    }
                    if *hp_at_most > 0 {
                        what.push(format!("{} {hp_at_most} {}", crate::lang::tr_ui("at most"), crate::lang::tr_ui("HP")));
                    }
                    if *hp_over > 0 {
                        what.push(format!("{} {hp_over} {}", crate::lang::tr_ui("more than"), crate::lang::tr_ui("HP")));
                    }
                    out.push(format!("{}: {}", crate::lang::tr_ui("Only"), what.join(", ")));
                }
                P::Mode { name, .. } => out.push(format!("[{}]", crate::lang::tr(name))),
            }
        }
        if d.story_only {
            out.push(crate::lang::tr_ui("Story only").into_owned());
        }
        out.join(", ")
    }


    /// What mode `k` of spell `d` does (`SpellPart::Mode`) in a line: its own parts at `slot`, else its damage
    /// type.
    pub(super) fn mode_summary(&self, who: Who, d: &SpellDef, k: usize, slot: u32) -> String {
        use crate::skills::SpellPart as P;
        let mut at: Option<usize> = None;
        let mut own = d.clone();
        own.parts.clear();
        let mut kind = None;
        for p in &d.parts {
            if let P::Mode { damage_type, .. } = p {
                at = Some(at.map_or(0, |a| a + 1));
                if at == Some(k) {
                    kind = *damage_type;
                }
                continue;
            }
            if at == Some(k) {
                own.parts.push(p.clone());
            }
        }
        own.story_only = false;
        let mut text = self.spell_summary(who, &own, slot);
        if let Some(t) = kind {
            let t = crate::lang::tr_ui(t.id()).into_owned();
            text = if text.is_empty() { t } else { format!("{t}, {text}") };
        }
        text
    }

    /// Whether `who` carries spell `d`'s costly component, in its bag or in hand (a flask of holy water; monsters' spells need none).
    pub(super) fn has_costly(&self, who: Who, d: &SpellDef) -> bool {
        let Some(c) = d.costly.as_ref().filter(|c| !c.item.is_empty() && c.count > 0) else { return true };
        if self.monster_casting(who).is_some() {
            return true;
        }
        // (Not what it wears: a spell must not eat the rings on its caster's fingers.)
        self.bag_count(who, &c.item) + self.held_count(who, &c.item) >= c.count
    }

    /// Casting spell `d` uses up its costly component: from the bag first, then from the hands, never what is worn.
    pub(super) fn use_costly(&mut self, who: Who, d: &SpellDef) {
        let Some(c) = d.costly.as_ref().filter(|c| !c.item.is_empty() && c.count > 0) else { return };
        if self.monster_casting(who).is_some() {
            return;
        }
        let bag = self.bag_count(who, &c.item).min(c.count);
        self.bag_remove(who, &c.item, bag);
        self.hands_take(who, &c.item, c.count - bag);
    }
}
