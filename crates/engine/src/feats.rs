//! Feats (`defs/feats.ron`, 0.42; the SRD 5.2.1's *Feats*): a talent a character takes. A feat
//! has a category (Origin, General, Fighting Style, Epic Boon), a prerequisite (a level, an
//! ability score, a feature such as Fighting Style or Spellcasting), may be taken more than once
//! when it says so, raises ability scores when it gives an increase, gives proficiencies of the
//! character's choice (Skilled) and acts through the same effects class features use
//! ([`FeatureEffect`]).
//!
//! Where feats are taken: a class feature whose choice is [`crate::classes::FeatureChoice::Feat`]
//! (Ability Score Improvement, Fighting Style, Epic Boon) offers the feats of its category the
//! character qualifies for; the pick is kept with the feature's choices (`HeroClass::picks`,
//! `feat:<id>` followed by what was chosen with it: `ability:str`, skill or tool ids). A feat may
//! also be given outright (`give_feat`, later a background's origin feat): the hero's
//! `WorldState.person.feats`. The runtime adds a taken feat's effects to the character's traits
//! (`runtime/classes.rs`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::classes::FeatureEffect;
use crate::srd::{Abilities, Ability};

/// The start of a feat's pick in a feature's choices: `feat:alert`.
pub const PICK: &str = "feat:";

/// The start of an ability score increase's pick: `ability:str` (one point).
pub const ABILITY_PICK: &str = "ability:";

/// The start of a feat's spell list pick (Magic Initiate): `list:cleric`.
pub const LIST_PICK: &str = "list:";

/// The start of the pick of the ability a feat's spells are cast with: `casting:wis`.
pub const CASTING_PICK: &str = "casting:";

/// The start of a spell's pick (a cantrip or a level 1 spell a feat teaches): `spell:fire-bolt`.
pub const SPELL_PICK: &str = "spell:";

/// A feat's category (SRD 5.2.1, *Parts of a Feat*).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FeatCategory {
    /// Taken at the start: a background gives one.
    Origin,
    /// Taken where a class gives Ability Score Improvement (from level 4).
    #[default]
    General,
    /// Taken with a class's Fighting Style feature.
    FightingStyle,
    /// Taken at level 19 (a class's Epic Boon feature).
    EpicBoon,
}

impl FeatCategory {
    pub const ALL: [FeatCategory; 4] = [FeatCategory::Origin, FeatCategory::General, FeatCategory::FightingStyle, FeatCategory::EpicBoon];

    pub fn label(self) -> &'static str {
        match self {
            FeatCategory::Origin => "Origin Feat",
            FeatCategory::General => "General Feat",
            FeatCategory::FightingStyle => "Fighting Style Feat",
            FeatCategory::EpicBoon => "Epic Boon Feat",
        }
    }

    /// `origin`, `general`, `fighting-style`, `epic-boon` (status lines, scripts).
    pub fn id(self) -> &'static str {
        match self {
            FeatCategory::Origin => "origin",
            FeatCategory::General => "general",
            FeatCategory::FightingStyle => "fighting-style",
            FeatCategory::EpicBoon => "epic-boon",
        }
    }
}

/// A feature a feat's prerequisite asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum NeededFeature {
    /// None.
    #[default]
    None,
    /// A class feature that offers fighting style feats (a fighter's, a paladin's, a ranger's
    /// Fighting Style).
    FightingStyle,
    /// The Spellcasting feature: a class that casts spells.
    Spellcasting,
}

impl NeededFeature {
    pub fn label(self) -> &'static str {
        match self {
            NeededFeature::None => "",
            NeededFeature::FightingStyle => "Fighting Style Feature",
            NeededFeature::Spellcasting => "Spellcasting Feature",
        }
    }
}

/// What a character needs to take a feat. Everything left empty asks nothing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Prerequisite {
    /// The character level it needs at least (0 = any).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    /// Ability scores of which one must reach `score` (Grappler: Strength or Dexterity 13+).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
    /// The score one of `abilities` must reach.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub score: i32,
    /// A feature it needs (Fighting Style, Spellcasting).
    pub feature: NeededFeature,
}

impl Prerequisite {
    pub fn is_empty(&self) -> bool {
        self.level == 0 && (self.abilities.is_empty() || self.score == 0) && self.feature == NeededFeature::None
    }
}

/// The ability score increase a feat gives: points of +1 the player places, each on one of
/// `abilities` (any ability when empty), never above `max`. The Ability Score Improvement feat:
/// 2 points (+2 to one score or +1 to two), at most 20; an epic boon: 1 point, at most 30.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct AbilityIncrease {
    /// How many +1s the player places (0 = no increase).
    pub points: u32,
    /// The abilities they may go to (empty: any).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
    /// The highest score they can raise one to (0 = 20).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub max: i32,
}

impl AbilityIncrease {
    /// The highest score it raises to (20 unless the feat says otherwise).
    pub fn max(&self) -> i32 {
        if self.max > 0 {
            self.max
        } else {
            20
        }
    }

    /// The abilities a point may go to.
    pub fn allowed(&self) -> Vec<Ability> {
        if self.abilities.is_empty() {
            Ability::ALL.to_vec()
        } else {
            self.abilities.clone()
        }
    }
}

/// The spells a feat teaches (Magic Initiate): cantrips and level 1 spells of the spell list of
/// one of `lists` (class ids; the player picks one, a background may have picked it already), cast
/// with one of `abilities` (the player picks). A cantrip is cast at will; a level 1 spell once
/// without a spell slot until a long rest, and it is always prepared for a class that casts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct FeatSpells {
    /// The classes whose spell lists it offers (`cleric`, `druid`, `wizard`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lists: Vec<String>,
    /// How many cantrips of the list.
    pub cantrips: u32,
    /// How many level 1 spells of the list.
    pub spells: u32,
    /// The abilities its spells may be cast with (empty: Intelligence, Wisdom or Charisma).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
}

impl FeatSpells {
    pub fn is_empty(&self) -> bool {
        self.cantrips == 0 && self.spells == 0
    }

    /// The abilities its spells may be cast with.
    pub fn allowed(&self) -> Vec<Ability> {
        if self.abilities.is_empty() {
            vec![Ability::Int, Ability::Wis, Ability::Cha]
        } else {
            self.abilities.clone()
        }
    }
}

/// A feat (SRD 5.2.1, *Feats*).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct FeatDef {
    pub id: String,
    pub name: String,
    /// Origin, General, Fighting Style or Epic Boon: where it can be taken.
    pub category: FeatCategory,
    /// What it does, as the player reads it when choosing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Only told: the game doesn't play it out. The player's windows say so before its description (the level-up window,
    /// the creator, the character sheet).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_only: bool,
    /// What a character needs to take it.
    #[serde(skip_serializing_if = "Prerequisite::is_empty")]
    pub prerequisite: Prerequisite,
    /// It can be taken more than once (Ability Score Improvement, Skilled).
    pub repeatable: bool,
    /// The ability score increase it gives.
    #[serde(skip_serializing_if = "is_no_increase")]
    pub ability_increase: AbilityIncrease,
    /// Skills or tools of the player's choice it makes them proficient in (Skilled: 3).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub proficiencies: u32,
    /// The spells it teaches (Magic Initiate).
    #[serde(skip_serializing_if = "FeatSpells::is_empty")]
    pub spells: FeatSpells,
    /// What it does in play: the effects class features use (a fighting style, a sense, a
    /// bonus).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<FeatureEffect>,
    /// Its icon: a picture file of the project (`icons/feats/<id>.png`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

fn is_no_increase(a: &AbilityIncrease) -> bool {
    a.points == 0
}

/// What a character brings to a feat's prerequisite.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    /// Its character level.
    pub level: u32,
    pub abilities: &'a Abilities,
    /// It has a feature that offers fighting style feats.
    pub fighting_style: bool,
    /// Its class casts spells.
    pub spellcasting: bool,
    /// The feats it has taken (ids; a feat taken twice is there twice).
    pub held: &'a [String],
}

impl FeatDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> FeatDef {
        FeatDef { id: id.into(), name: "New feat".into(), icon: crate::icons::place(crate::refactor::RefKind::Feat, id).unwrap_or_default(), ..Default::default() }
    }

    /// Why a character can't take it (a runtime text to show), None when it can.
    pub fn refusal(&self, c: &Candidate) -> Option<&'static str> {
        if !self.repeatable && c.held.contains(&self.id) {
            return Some("Already taken");
        }
        let p = &self.prerequisite;
        if p.level > 0 && c.level < p.level {
            return Some("Level too low");
        }
        if !p.abilities.is_empty() && p.score > 0 && !p.abilities.iter().any(|a| c.abilities.score(*a) >= p.score) {
            return Some("Ability score too low");
        }
        match p.feature {
            NeededFeature::FightingStyle if !c.fighting_style => Some("Needs the Fighting Style feature"),
            NeededFeature::Spellcasting if !c.spellcasting => Some("Needs the Spellcasting feature"),
            _ => None,
        }
    }

    /// Its prerequisite in English words, as the document writes it: "Level 4+, Strength or
    /// Dexterity 13+" ("" = none).
    pub fn prerequisite_text(&self) -> String {
        let p = &self.prerequisite;
        let mut parts = Vec::new();
        if p.level > 0 {
            parts.push(format!("Level {}+", p.level));
        }
        if !p.abilities.is_empty() && p.score > 0 {
            parts.push(format!("{} {}+", p.abilities.iter().map(|a| a.name()).collect::<Vec<_>>().join(" or "), p.score));
        }
        if p.feature != NeededFeature::None {
            parts.push(p.feature.label().to_string());
        }
        parts.join(", ")
    }
}

/// A feat taken: its id and what was chosen with it (`ability:str`, skill or tool ids).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct TakenFeat {
    pub id: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<String>,
}

impl TakenFeat {
    /// The abilities its increase raised (one entry a point).
    pub fn ability_points(&self) -> Vec<Ability> {
        self.picks.iter().filter_map(|p| p.strip_prefix(ABILITY_PICK)).filter_map(Ability::parse).collect()
    }

    /// The skills and tools chosen with it.
    pub fn proficiencies(&self) -> Vec<String> {
        self.picks.iter().filter(|p| ![ABILITY_PICK, PICK, LIST_PICK, CASTING_PICK, SPELL_PICK].iter().any(|k| p.starts_with(k))).cloned().collect()
    }

    /// The spells chosen with it (ids).
    pub fn spells(&self) -> Vec<String> {
        self.picks.iter().filter_map(|p| p.strip_prefix(SPELL_PICK)).map(str::to_string).collect()
    }

    /// The ability its spells are cast with (None: not chosen).
    pub fn casting(&self) -> Option<Ability> {
        self.picks.iter().find_map(|p| p.strip_prefix(CASTING_PICK)).and_then(Ability::parse)
    }

    /// As a feature's choices: `feat:<id>` and its picks.
    pub fn as_picks(&self) -> Vec<String> {
        std::iter::once(format!("{PICK}{}", self.id)).chain(self.picks.iter().cloned()).collect()
    }
}

/// The feats in one feature's choices: each `feat:<id>` with the picks after it (up to the next
/// feat).
pub fn split(picks: &[String]) -> Vec<TakenFeat> {
    let mut out: Vec<TakenFeat> = Vec::new();
    for p in picks {
        match p.strip_prefix(PICK) {
            Some(id) => out.push(TakenFeat { id: id.to_string(), picks: Vec::new() }),
            None => {
                if let Some(last) = out.last_mut() {
                    last.picks.push(p.clone());
                }
            }
        }
    }
    out
}

/// Every feat in a character's class choices, by feature (in the features' order).
pub fn in_picks(picks: &BTreeMap<String, Vec<String>>) -> Vec<TakenFeat> {
    picks.values().flat_map(|v| split(v)).collect()
}

/// The highest score `picks`' ability points may reach: the feat's (the first feat in them),
/// else 20 (a plain ability score improvement of before 0.42).
pub fn ability_max(db: &crate::defs::Database, picks: &[String]) -> i32 {
    split(picks).first().and_then(|t| db.feat(&t.id)).map_or(20, |f| f.ability_increase.max())
}

/// Adds the ability points of `picks` to `abilities` (each +1, at most the feat's maximum).
pub fn raise(db: &crate::defs::Database, abilities: &mut Abilities, picks: &[String]) {
    let max = ability_max(db, picks);
    for p in picks {
        if let Some(a) = p.strip_prefix(ABILITY_PICK).and_then(Ability::parse) {
            let v = abilities.score(a);
            if v < max {
                abilities.set(a, v + 1);
            }
        }
    }
}

/// The traits feats add: each taken feat's effects, the skills and tools chosen with it, the
/// spells it teaches ([`spell_effects`]), its id in [`crate::classes::ClassTraits::feats`]. `c` =
/// the character's class (numbers by level).
pub fn add_traits(t: &mut crate::classes::ClassTraits, db: &crate::defs::Database, taken: &[TakenFeat], c: Option<&crate::classes::ClassDef>) {
    for f in taken {
        let Some(d) = db.feat(&f.id) else { continue };
        let feature = format!("{PICK}{}", d.id);
        t.add_effects(&d.effects, c, &feature);
        t.add_effects(&spell_effects(db, d, f), c, &feature);
        t.proficiencies.extend(f.proficiencies());
        t.feats.push(d.id.clone());
    }
}

/// The Origin feats a race's feat choice offers (a human's Versatile: `options`, all Origin feats
/// when it names none), never the background's feat (`background`) again unless it is repeatable:
/// the background's feat is given once.
pub fn origin_options(db: &crate::defs::Database, options: &[String], background: &str) -> Vec<String> {
    let ok = |f: &FeatDef| f.category == FeatCategory::Origin && (f.repeatable || f.id != background);
    if options.is_empty() {
        db.feats.iter().filter(|f| ok(f)).map(|f| f.id.clone()).collect()
    } else {
        options.iter().filter(|o| db.feat(o).is_some_and(ok)).cloned().collect()
    }
}

/// What a feat's spells do (Magic Initiate): a class action casting each cantrip at will, and each
/// level 1 spell with a use that comes back after a long rest (always prepared too), cast with the
/// chosen ability (the first it allows when none was chosen).
pub fn spell_effects(db: &crate::defs::Database, d: &FeatDef, taken: &TakenFeat) -> Vec<FeatureEffect> {
    use crate::classes::{ActCost, ActEffect, Recharge};
    if d.spells.is_empty() {
        return Vec::new();
    }
    let ability = taken.casting().or_else(|| d.spells.allowed().first().copied());
    let mut out = Vec::new();
    let mut prepared = Vec::new();
    for id in taken.spells() {
        let Some(s) = db.spell(&id) else { continue };
        let cost = match s.casting {
            crate::skills::SpellCast::Bonus => ActCost::Bonus,
            crate::skills::SpellCast::Reaction => ActCost::Reaction,
            _ => ActCost::Action,
        };
        let act = format!("{}:{}", d.id, s.id);
        let resource = if s.level == 0 {
            String::new()
        } else {
            out.push(FeatureEffect::Resource { id: act.clone(), count: 1, number: String::new(), ability: None, per_level: 0, recharge: Recharge::LongRest, proficiency: false });
            prepared.push(s.id.clone());
            act.clone()
        };
        out.push(FeatureEffect::Act { id: act, name: s.name.clone(), cost, resource, effect: ActEffect::Spell { spell: s.id.clone(), level: s.level, ability }, anim: String::new(), spend: 0, instead: String::new() });
    }
    if !prepared.is_empty() {
        out.push(FeatureEffect::AlwaysPrepared { spells: prepared });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::{ClassTraits, FightingStyle};

    fn grappler() -> FeatDef {
        FeatDef {
            id: "grappler".into(),
            name: "Grappler".into(),
            category: FeatCategory::General,
            prerequisite: Prerequisite { level: 4, abilities: vec![Ability::Str, Ability::Dex], score: 13, feature: NeededFeature::None },
            ability_increase: AbilityIncrease { points: 1, abilities: vec![Ability::Str, Ability::Dex], max: 20 },
            ..FeatDef::fresh("grappler")
        }
    }

    #[test]
    fn prerequisites_refuse_what_the_character_lacks() {
        let mut a = Abilities::default();
        a.set(Ability::Str, 12);
        a.set(Ability::Dex, 12);
        let held: Vec<String> = Vec::new();
        let who = |level, a| Candidate { level, abilities: a, fighting_style: false, spellcasting: false, held: &held };
        let g = grappler();
        assert_eq!(g.refusal(&who(3, &a)), Some("Level too low"));
        assert_eq!(g.refusal(&who(4, &a)), Some("Ability score too low"));
        let mut b = a;
        b.set(Ability::Dex, 13);
        assert_eq!(g.refusal(&who(4, &b)), None, "Strength or Dexterity");
        assert_eq!(g.prerequisite_text(), "Level 4+, Strength or Dexterity 13+");
        // Once only, unless repeatable.
        let twice = vec!["grappler".to_string()];
        let c = Candidate { held: &twice, ..who(4, &b) };
        assert_eq!(g.refusal(&c), Some("Already taken"));
        assert_eq!(FeatDef { repeatable: true, ..grappler() }.refusal(&c), None);
        // A fighting style feat needs the feature; a boon of spells, spellcasting.
        let style = FeatDef { prerequisite: Prerequisite { feature: NeededFeature::FightingStyle, ..Default::default() }, ..FeatDef::fresh("archery") };
        assert_eq!(style.refusal(&who(1, &b)), Some("Needs the Fighting Style feature"));
        assert_eq!(style.refusal(&Candidate { fighting_style: true, ..who(1, &b) }), None);
        let recall = FeatDef { prerequisite: Prerequisite { level: 19, feature: NeededFeature::Spellcasting, ..Default::default() }, ..FeatDef::fresh("recall") };
        assert_eq!(recall.refusal(&Candidate { fighting_style: true, ..who(19, &b) }), Some("Needs the Spellcasting feature"));
        assert_eq!(recall.prerequisite_text(), "Level 19+, Spellcasting Feature");
    }

    #[test]
    fn picks_split_into_feats_and_raise_scores_to_the_feats_maximum() {
        let picks = vec!["feat:ability-score-improvement".to_string(), "ability:str".into(), "ability:str".into()];
        let t = split(&picks);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].id.as_str(), t[0].ability_points()), ("ability-score-improvement", vec![Ability::Str, Ability::Str]));
        assert_eq!(t[0].as_picks(), picks);
        let skilled = split(&["feat:skilled".into(), "athletics".into(), "thieves-tools".into()]);
        assert_eq!(skilled[0].proficiencies(), vec!["athletics".to_string(), "thieves-tools".into()]);
        let mut db = crate::defs::Database::default();
        db.feats.push(FeatDef { ability_increase: AbilityIncrease { points: 2, abilities: Vec::new(), max: 20 }, ..FeatDef::fresh("ability-score-improvement") });
        db.feats.push(FeatDef { ability_increase: AbilityIncrease { points: 1, abilities: Vec::new(), max: 30 }, ..FeatDef::fresh("boon") });
        let mut a = Abilities::default();
        a.set(Ability::Str, 19);
        raise(&db, &mut a, &picks);
        assert_eq!(a.score(Ability::Str), 20, "at most 20");
        a.set(Ability::Str, 20);
        raise(&db, &mut a, &["feat:boon".into(), "ability:str".into()]);
        assert_eq!(a.score(Ability::Str), 21, "an epic boon reaches 30");
    }

    #[test]
    fn a_taken_feats_effects_and_proficiencies_join_the_traits() {
        let mut db = crate::defs::Database::default();
        db.feats.push(FeatDef { effects: vec![FeatureEffect::FightingStyle { style: FightingStyle::Archery }], ..FeatDef::fresh("archery") });
        db.feats.push(FeatDef { proficiencies: 3, ..FeatDef::fresh("skilled") });
        let mut t = ClassTraits::plain();
        add_traits(&mut t, &db, &[TakenFeat { id: "archery".into(), picks: Vec::new() }, TakenFeat { id: "skilled".into(), picks: vec!["athletics".into(), "stealth".into(), "thieves-tools".into()] }, TakenFeat { id: "gone".into(), picks: Vec::new() }], None);
        assert_eq!(t.styles, vec![FightingStyle::Archery]);
        assert_eq!(t.proficiencies, vec!["athletics".to_string(), "stealth".into(), "thieves-tools".into()]);
        assert_eq!(t.feats, vec!["archery".to_string(), "skilled".into()], "a feat that doesn't exist does nothing");
        // The files keep what was set.
        let f = grappler();
        let back: FeatDef = ron::from_str(&ron::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
        let plain: FeatDef = ron::from_str("(id: \"x\", name: \"X\")").unwrap();
        assert!(plain.spells.is_empty() && !ron::to_string(&plain).unwrap().contains("spells"));
        assert_eq!((plain.category, plain.repeatable, plain.ability_increase.max()), (FeatCategory::General, false, 20));
    }

    #[test]
    fn magic_initiate_teaches_its_spells_as_actions() {
        use crate::classes::{ActEffect, FeatureEffect as F};
        let mut db = crate::defs::Database::default();
        db.feats.push(FeatDef { category: FeatCategory::Origin, repeatable: true, spells: FeatSpells { lists: vec!["cleric".into(), "wizard".into()], cantrips: 2, spells: 1, abilities: Vec::new() }, ..FeatDef::fresh("magic-initiate") });
        for (id, level) in [("sacred-flame", 0), ("guidance", 0), ("healing-word", 1)] {
            db.spells.push(crate::skills::SpellDef { level, casting: if id == "healing-word" { crate::skills::SpellCast::Bonus } else { Default::default() }, ..crate::skills::SpellDef::fresh(id) });
        }
        let taken = TakenFeat { id: "magic-initiate".into(), picks: vec!["list:cleric".into(), "casting:wis".into(), "spell:sacred-flame".into(), "spell:guidance".into(), "spell:healing-word".into()] };
        assert!(taken.proficiencies().is_empty(), "list, ability and spells aren't proficiencies");
        assert_eq!((taken.casting(), taken.spells().len()), (Some(Ability::Wis), 3));
        let mut t = ClassTraits::plain();
        add_traits(&mut t, &db, &[taken], None);
        assert_eq!(t.acts.len(), 3);
        // Cantrips at will; the level 1 spell once a long rest, as a bonus action, with Wisdom.
        assert!(t.acts.iter().filter(|a| a.id != "magic-initiate:healing-word").all(|a| a.resource.is_empty()));
        let hw = t.acts.iter().find(|a| a.id == "magic-initiate:healing-word").unwrap();
        assert_eq!((hw.resource.as_str(), hw.cost), ("magic-initiate:healing-word", crate::classes::ActCost::Bonus));
        assert!(matches!(&hw.effect, ActEffect::Spell { spell, level: 1, ability: Some(Ability::Wis) } if spell == "healing-word"));
        assert_eq!(t.resource_max(|_| None, "magic-initiate:healing-word", &Abilities::default()), Some(1));
        assert_eq!(t.recharge("magic-initiate:healing-word"), crate::classes::Recharge::LongRest);
        assert!(t.riders.iter().any(|e| matches!(e, F::AlwaysPrepared { spells } if spells == &vec!["healing-word".to_string()])));
    }

    #[test]
    fn the_background_feat_is_given_once() {
        let mut db = crate::defs::Database::default();
        db.feats.push(FeatDef { category: FeatCategory::Origin, ..FeatDef::fresh("alert") });
        db.feats.push(FeatDef { category: FeatCategory::Origin, repeatable: true, ..FeatDef::fresh("skilled") });
        db.feats.push(FeatDef { category: FeatCategory::General, ..FeatDef::fresh("grappler") });
        // Versatile names none: every Origin feat but the background's own (Alert, not repeatable).
        assert_eq!(origin_options(&db, &[], "alert"), ["skilled"]);
        assert_eq!(origin_options(&db, &[], ""), ["alert", "skilled"]);
        // A repeatable one may come twice; a general feat or an unknown one never.
        assert_eq!(origin_options(&db, &[], "skilled"), ["alert", "skilled"]);
        assert_eq!(origin_options(&db, &["grappler".into(), "alert".into(), "nothing".into()], "skilled"), ["alert"]);
    }
}
