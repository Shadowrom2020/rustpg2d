//! Races (`defs/races.ron`; the SRD 5.2.1 calls them species): humans, goblins, elves, dwarves…
//! Each race has its figures (per sex; the creator offers them with their colour features), its
//! proficiencies for a player of that race, and a size (trolls are bigger: their bodies are drawn
//! larger and get a larger hitbox). A playable race carries its SRD 5.2.1 data: speed, size
//! category, darkvision, resistances, traits (each with what it does: [`RaceTrait::effects`],
//! from a character level, or only with an option of a choice: an elf's lineage) and the choices
//! it offers (a lineage, a skill, the size, an Origin feat, the spellcasting ability of its
//! spells). Since 0.42 a race gives no ability score increases and no languages by the SRD (the
//! background raises the scores, every hero chooses languages); the fields stay for a project's
//! own races. A subrace names its `parent` and [`RaceDef::merged`] combines the two. The player
//! picks a playable race in the creator (`WorldState.person.race`); characters name theirs in
//! `CharacterDef::race` (for conditions, scripts and factions). A project without races works as
//! before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::state::Sex;

/// A proficiency of a race (`skill`: a proficiency id; `level` from the skill tree of 0.27, 1 now).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RaceSkill {
    pub skill: String,
    pub level: u32,
}

/// A trait of a race (Darkvision, Dwarven Resilience…): shown in the creator and on the sheet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RaceTrait {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Only told: the game doesn't play it out. The player's windows say so before its description (the character
    /// creator, the character sheet).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_only: bool,
    /// What it does (the class features' vocabulary: Lucky, Brave's advantage, Breath Weapon as
    /// an action with its resource…); empty = its text only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::classes::FeatureEffect>,
    /// Only with this option of one of the race's choices, `choice:option` (an elf's lineage:
    /// `elven-lineage:drow`); "" = always.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choice: String,
    /// The character level from which it acts (a lineage's spell at 3 and 5; 0 = from the start).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub level: u32,
}

impl RaceTrait {
    /// Whether it acts for a hero of `level` with the race's `choices` (choice id -> picked ids).
    pub fn active(&self, choices: &BTreeMap<String, Vec<String>>, level: u32) -> bool {
        if level < self.level {
            return false;
        }
        match self.choice.split_once(':') {
            Some((c, o)) => choices.get(c).is_some_and(|v| v.iter().any(|x| x == o)),
            None => self.choice.is_empty(),
        }
    }
}

/// What a racial choice picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ChoiceKind {
    /// +1 to an ability (each pick a different one).
    #[default]
    Ability,
    Skill,
    Tool,
    Language,
    /// A draconic ancestry: `grants` names the damage type each option resists.
    Ancestry,
    /// A cantrip (kept as a choice until the SRD's spells arrive).
    Cantrip,
    /// An Origin feat (a human's Versatile): `options` are feat ids, none = every Origin feat. The
    /// feat's own choices follow in the creator.
    Feat,
    /// The size (a human's or a tiefling's: `Medium` or `Small`).
    Size,
    /// The ability its spells are cast with (`int`, `wis`, `cha`): the spells its traits cast.
    Spellcasting,
}

impl ChoiceKind {
    pub const ALL: [ChoiceKind; 9] = [ChoiceKind::Ability, ChoiceKind::Skill, ChoiceKind::Tool, ChoiceKind::Language, ChoiceKind::Ancestry, ChoiceKind::Cantrip, ChoiceKind::Feat, ChoiceKind::Size, ChoiceKind::Spellcasting];
    pub fn label(self) -> &'static str {
        match self {
            ChoiceKind::Ability => "+1",
            ChoiceKind::Skill => "Skill",
            ChoiceKind::Tool => "Tool",
            ChoiceKind::Language => "Language",
            ChoiceKind::Ancestry => "Ancestry",
            ChoiceKind::Cantrip => "Cantrip",
            ChoiceKind::Feat => "Feat",
            ChoiceKind::Size => "Size",
            ChoiceKind::Spellcasting => "Spellcasting ability",
        }
    }
}

/// A choice a hero of the race makes in the creator (the dragonborn's ancestry, an elf's lineage,
/// a human's skill and Origin feat…).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RaceChoice {
    /// Where the pick is kept (`WorldState.person.choices`), e.g. `draconic-ancestry`.
    pub id: String,
    /// What the creator calls it: "Draconic Ancestry".
    pub label: String,
    #[serde(default)]
    pub kind: ChoiceKind,
    /// How many to pick.
    #[serde(default = "one_u")]
    pub choose: u32,
    /// The ids to pick from: abilities (`str`), proficiencies, languages, trait ids, spell ids.
    #[serde(default)]
    pub options: Vec<String>,
    /// Option -> the damage type it gives resistance to (an ancestry).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub grants: std::collections::BTreeMap<String, String>,
    /// Option -> its display name ("Draconic Ancestry (Red)", "Fire Bolt"); else the id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub names: std::collections::BTreeMap<String, String>,
    /// Option -> the colours it gives the model's colour features (a dragonborn's ancestry: red
    /// scales). A choice with colours is picked on the creator's first page,
    /// with the preview, and the features it colours get no row of their own.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub colors: std::collections::BTreeMap<String, std::collections::BTreeMap<String, [u8; 3]>>,
}

impl RaceChoice {
    /// An option's display name.
    pub fn option_name(&self, id: &str) -> String {
        if let Some(n) = self.names.get(id) {
            return n.clone();
        }
        match self.kind {
            ChoiceKind::Ability | ChoiceKind::Spellcasting => crate::srd::Ability::parse(id).map_or(id.to_string(), |a| a.name().to_string()),
            ChoiceKind::Skill | ChoiceKind::Tool => crate::srd::abilities::proficiency_name(id),
            _ => id.to_string(),
        }
    }
}

fn one_u() -> u32 {
    1
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RaceDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Offered in the character creator.
    #[serde(default)]
    pub playable: bool,
    /// Figure sheets of men / women of this race: the creator offers them (with their colour
    /// features), and a figure listed here gets the race's size.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bodies_male: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bodies_female: Vec<String>,
    /// Skill levels a player of this race starts with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<RaceSkill>,
    /// The faction its characters (and a player of the race) belong to ("" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub faction: String,
    /// Size of its characters (1 = as drawn; trolls 1.5): figure and hitbox.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub size: f32,
    /// A subrace's race (`hill-dwarf` -> `dwarf`; "" = none): it adds to that race ([`Self::merged`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent: String,
    /// SRD ability score increases: `{"con": 2}`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ability_bonuses: BTreeMap<String, i32>,
    /// Walking speed in feet (0 = 30, the SRD's usual): the player's speed is `walk_ft / 30`.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub walk_ft: u32,
    /// The SRD size category: "Medium", "Small" ("" = Medium).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub size_category: String,
    /// Darkvision in feet (0 = none): the hero sees dim and dark places brighter.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub darkvision_ft: u32,
    /// Extra hit points per level (a hill dwarf's Dwarven Toughness: 1).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub hp_per_level: i32,
    /// Languages a hero of the race speaks (`common`, `dwarvish`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// Damage types the race resists (`poison`, `fire`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<String>,
    /// Its traits (names and rules text).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<RaceTrait>,
    /// Choices a hero of the race makes in the creator.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<RaceChoice>,
    /// The race's default colours in the creator: colour feature -> RGB (a tiefling's red skin).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, [u8; 3]>,
}

impl Default for RaceDef {
    fn default() -> Self {
        RaceDef {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            playable: false,
            bodies_male: Vec::new(),
            bodies_female: Vec::new(),
            skills: Vec::new(),
            faction: String::new(),
            size: 1.0,
            parent: String::new(),
            ability_bonuses: BTreeMap::new(),
            walk_ft: 0,
            size_category: String::new(),
            darkvision_ft: 0,
            hp_per_level: 0,
            languages: Vec::new(),
            resistances: Vec::new(),
            traits: Vec::new(),
            choices: Vec::new(),
            colors: BTreeMap::new(),
        }
    }
}

impl RaceDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> RaceDef {
        RaceDef { id: id.to_string(), name: "New race".into(), playable: true, ..Default::default() }
    }

    /// The bodies of a character of `sex`.
    pub fn bodies(&self, sex: Sex) -> &[String] {
        if sex == Sex::Female {
            &self.bodies_female
        } else {
            &self.bodies_male
        }
    }

    /// The body of a character of `sex` in `build` (`strong`: the one whose id ends in
    /// `_strong`), if the race has one.
    pub fn body_of_build(&self, sex: Sex, build: &str) -> Option<&str> {
        let end = format!("_{build}");
        (!build.is_empty()).then(|| self.bodies(sex).iter().find(|b| b.ends_with(&end)).map(String::as_str)).flatten()
    }

    /// The builds its bodies come in besides the first of each sex (`hero_strong` beside `hero`:
    /// `strong`), each once.
    pub fn builds(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for bodies in [&self.bodies_male, &self.bodies_female] {
            let Some(first) = bodies.first() else { continue };
            for b in &bodies[1..] {
                if let Some(build) = b.strip_prefix(first.as_str()).and_then(|r| r.strip_prefix('_')).filter(|r| !r.is_empty() && !out.iter().any(|o| o == r)) {
                    out.push(build.to_string());
                }
            }
        }
        out
    }

    /// Movement speed factor of a player of this race: its walking speed (30 ft = 1).
    pub fn speed_factor(&self) -> f32 {
        (self.walk_feet() as f32 / 30.0).max(0.1)
    }

    /// Walking speed in feet (30 when not set).
    pub fn walk_feet(&self) -> u32 {
        if self.walk_ft == 0 {
            30
        } else {
            self.walk_ft
        }
    }

    /// A subrace with its race (`parent`) folded in: bonuses add up, lists join (the subrace's
    /// entries after the race's, without repeats), looks, size, faction, speed, darkvision and
    /// size category come from the race where the subrace has none. A race without a parent (or
    /// a parent that doesn't exist) is returned as it is.
    pub fn merged(&self, parent: Option<&RaceDef>) -> RaceDef {
        let Some(p) = parent.filter(|p| !self.parent.is_empty() && p.id == self.parent) else { return self.clone() };
        let mut r = self.clone();
        for (a, b) in &p.ability_bonuses {
            *r.ability_bonuses.entry(a.clone()).or_insert(0) += b;
        }
        let join = |base: &[String], own: &[String]| -> Vec<String> {
            let mut v = base.to_vec();
            for x in own {
                if !v.contains(x) {
                    v.push(x.clone());
                }
            }
            v
        };
        r.languages = join(&p.languages, &self.languages);
        r.resistances = join(&p.resistances, &self.resistances);
        r.skills = p.skills.iter().chain(&self.skills).fold(Vec::new(), |mut v: Vec<RaceSkill>, s| {
            if !v.iter().any(|x| x.skill == s.skill) {
                v.push(s.clone());
            }
            v
        });
        r.traits = p.traits.iter().chain(&self.traits).cloned().collect();
        r.choices = p.choices.iter().chain(&self.choices).cloned().collect();
        if r.bodies_male.is_empty() && r.bodies_female.is_empty() {
            r.bodies_male = p.bodies_male.clone();
            r.bodies_female = p.bodies_female.clone();
        }
        if r.size == 1.0 {
            r.size = p.size;
        }
        if r.faction.is_empty() {
            r.faction = p.faction.clone();
        }
        if r.walk_ft == 0 {
            r.walk_ft = p.walk_ft;
        }
        if r.darkvision_ft == 0 {
            r.darkvision_ft = p.darkvision_ft;
        }
        if r.size_category.is_empty() {
            r.size_category = p.size_category.clone();
        }
        if r.description.is_empty() {
            r.description = p.description.clone();
        }
        for (k, v) in &p.colors {
            r.colors.entry(k.clone()).or_insert(*v);
        }
        r.hp_per_level += p.hp_per_level;
        r
    }

    /// "+2 CON, +1 WIS" (empty without bonuses).
    pub fn bonus_text(&self) -> String {
        crate::srd::Ability::ALL
            .iter()
            .filter_map(|a| self.ability_bonuses.get(a.id()).filter(|b| **b != 0).map(|b| format!("{} {}", crate::srd::abilities::signed(*b as i64), a.shown())))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Its traits that act for a hero of `level` with `choices` (choice id -> picked ids).
    pub fn active_traits<'a>(&'a self, choices: &'a BTreeMap<String, Vec<String>>, level: u32) -> impl Iterator<Item = &'a RaceTrait> + 'a {
        self.traits.iter().filter(move |t| t.active(choices, level))
    }

    /// The size category of a hero with `choices`: a size choice's pick, else the race's
    /// (`Medium` when it names none).
    pub fn size_of(&self, choices: &BTreeMap<String, Vec<String>>) -> String {
        let picked = self.choices.iter().filter(|c| c.kind == ChoiceKind::Size).find_map(|c| choices.get(&c.id).and_then(|v| v.first()).filter(|o| c.options.contains(o)).cloned());
        picked.unwrap_or_else(|| if self.size_category.is_empty() { "Medium".into() } else { self.size_category.clone() })
    }

    /// The ability its spells are cast with: a spellcasting choice's pick (None without).
    pub fn casting_ability(&self, choices: &BTreeMap<String, Vec<String>>) -> Option<crate::srd::Ability> {
        self.choices.iter().filter(|c| c.kind == ChoiceKind::Spellcasting).find_map(|c| choices.get(&c.id).and_then(|v| v.first()).and_then(|a| crate::srd::Ability::parse(a)))
    }

    /// The race's level of `skill` (0 = none).
    pub fn skill_level(&self, skill: &str) -> u32 {
        self.skills.iter().filter(|s| s.skill == skill).map(|s| s.level).max().unwrap_or(0)
    }
}

/// What the creator (or a new game without it) makes of a race, base scores, choices and a
/// background.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hero {
    pub abilities: crate::srd::Abilities,
    pub proficiencies: std::collections::BTreeSet<String>,
    pub languages: std::collections::BTreeSet<String>,
    pub resistances: std::collections::BTreeSet<String>,
}

/// The key of the languages a hero chose in the creator (`WorldState.person.choices`): those every hero
/// chooses (`CharacterCreation::language_choices`) and the background's.
pub const CHOSEN_LANGUAGES: &str = "languages";

/// Builds the hero: `base` scores (else the project's) plus a race's own bonuses (a project's own
/// race: the SRD's give none) and its chosen +1s, then the background's points (an increase it
/// allows: `choices[ABILITY_POINTS]`, see [`crate::backgrounds::BackgroundDef::increases`]); every
/// increase stops at 20. Proficiencies: the project's, the race's, the chosen skills and tools, the
/// background's. Languages: those every hero knows (`creation.languages`), the race's own, the
/// chosen ones (`choices[CHOSEN_LANGUAGES]`: the creation's and the background's number). The
/// race's resistances with those of a chosen ancestry. `race` is the merged race
/// ([`RaceDef::merged`]); `choices` = choice id -> the picked options.
pub fn build_hero(race: Option<&RaceDef>, rules: &crate::srd::RulesSettings, base: Option<crate::srd::Abilities>, choices: &BTreeMap<String, Vec<String>>, background: Option<&crate::backgrounds::BackgroundDef>, creation: Option<&crate::project::CharacterCreation>) -> Hero {
    use crate::srd::abilities::proficiency_id;
    let mut h = Hero { abilities: base.unwrap_or(rules.abilities), ..Default::default() };
    let raise = |a: &str, n: i32, abilities: &mut crate::srd::Abilities| {
        if let Some(a) = crate::srd::Ability::parse(a) {
            let s = abilities.score(a);
            abilities.set(a, (s + n).min(20.max(s)));
        }
    };
    h.proficiencies.extend(rules.proficiencies.iter().map(|p| proficiency_id(p)).filter(|p| !p.is_empty()));
    if let Some(c) = creation {
        h.languages.extend(c.languages.iter().cloned());
    }
    if let Some(r) = race {
        for (a, n) in &r.ability_bonuses {
            raise(a, *n, &mut h.abilities);
        }
        h.proficiencies.extend(r.skills.iter().filter(|s| s.level > 0).map(|s| proficiency_id(&s.skill)).filter(|p| !p.is_empty()));
        h.languages.extend(r.languages.iter().cloned());
        h.resistances.extend(r.resistances.iter().cloned());
        for c in &r.choices {
            let picked = choices.get(&c.id).map(|v| &v[..]).unwrap_or(&[]);
            for o in picked.iter().filter(|o| c.options.contains(o)).take(c.choose as usize) {
                match c.kind {
                    ChoiceKind::Ability => raise(o, 1, &mut h.abilities),
                    ChoiceKind::Skill | ChoiceKind::Tool => {
                        h.proficiencies.insert(proficiency_id(o));
                    }
                    ChoiceKind::Language => {
                        h.languages.insert(o.clone());
                    }
                    ChoiceKind::Ancestry => {
                        if let Some(t) = c.grants.get(o) {
                            h.resistances.insert(t.clone());
                        }
                    }
                    ChoiceKind::Cantrip | ChoiceKind::Feat | ChoiceKind::Size | ChoiceKind::Spellcasting => {}
                }
            }
        }
    }
    let mut chosen = creation.map_or(0, |c| c.language_choices as usize);
    if let Some(b) = background {
        h.proficiencies.extend(b.proficiencies.iter().map(|p| proficiency_id(p)).filter(|p| !p.is_empty()));
        // Its increase, only as it allows (+2 and +1, or +1 each).
        let points: Vec<crate::srd::Ability> = choices.get(crate::backgrounds::ABILITY_POINTS).map(|v| v.iter().filter_map(|a| crate::srd::Ability::parse(a)).collect()).unwrap_or_default();
        let mut sorted = points.clone();
        sorted.sort();
        if b.increases().into_iter().any(|mut p| {
            p.sort();
            p == sorted
        }) {
            for a in points {
                raise(a.id(), 1, &mut h.abilities);
            }
        }
        chosen += b.language_choices as usize;
    }
    if let Some(langs) = choices.get(CHOSEN_LANGUAGES) {
        h.languages.extend(langs.iter().take(chosen).cloned());
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_races_builds_are_its_bodies_ends() {
        let r = RaceDef { bodies_male: vec!["dwarf".into(), "dwarf_strong".into(), "dwarf_heavy".into()], bodies_female: vec!["dwarf_f".into(), "dwarf_f_strong".into()], ..Default::default() };
        assert_eq!(r.builds(), vec!["strong", "heavy"]);
        assert_eq!((r.body_of_build(Sex::Male, "strong"), r.body_of_build(Sex::Female, "strong")), (Some("dwarf_strong"), Some("dwarf_f_strong")));
        assert_eq!((r.body_of_build(Sex::Female, "heavy"), r.body_of_build(Sex::Male, ""), r.body_of_build(Sex::Male, "slim")), (None, None, None));
        let goliath = RaceDef { bodies_male: vec!["goliath".into(), "goliath_heavy".into()], ..Default::default() };
        assert_eq!((goliath.builds(), goliath.body_of_build(Sex::Male, "strong")), (vec!["heavy".to_string()], None));
    }

    #[test]
    fn a_race_needs_only_an_id_and_a_name() {
        let r: RaceDef = ron::from_str("(id: \"dwarf\", name: \"Dwarf\")").unwrap();
        assert_eq!(r, RaceDef { id: "dwarf".into(), name: "Dwarf".into(), ..Default::default() });
        assert_eq!(r.size, 1.0);
        assert_eq!(ron::to_string(&r).unwrap(), "(id:\"dwarf\",name:\"Dwarf\",playable:false)");
        let r: RaceDef = ron::from_str("(id: \"dwarf\", name: \"Dwarf\", walk_ft: 25, skills: [(skill: \"mining\", level: 1)], size: 0.9)").unwrap();
        assert!((r.speed_factor() - 25.0 / 30.0).abs() < 1e-6);
        assert_eq!(r.skill_level("mining"), 1);
        assert_eq!(r.skill_level("cooking"), 0);
    }

    #[test]
    fn a_choice_can_colour_the_model() {
        let r: RaceDef = ron::from_str(r#"(id: "dragonborn", name: "Dragonborn", choices: [(id: "draconic-ancestry", label: "Draconic Ancestry", kind: Ancestry, options: ["red", "blue"],
            colors: {"red": {"skin": (186, 50, 42), "clothing": (93, 25, 21)}})])"#).unwrap();
        let ch = &r.choices[0];
        assert_eq!(ch.colors["red"]["skin"], [186, 50, 42]);
        assert!(!ch.colors.contains_key("blue"), "an option without colours leaves the model as it is");
        let back: RaceDef = ron::from_str(&ron::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        // Choices without colours write none.
        assert!(!ron::to_string(&RaceChoice::default()).unwrap().contains("colors"));
    }

    #[test]
    fn a_subrace_merges_with_its_race() {
        let dwarf: RaceDef = ron::from_str(r#"(id: "dwarf", name: "Dwarf", bodies_male: ["dwarf"], faction: "dwarves", ability_bonuses: {"con": 2}, walk_ft: 25, darkvision_ft: 60, languages: ["common", "dwarvish"], resistances: ["poison"], skills: [(skill: "battleaxes", level: 1)], traits: [(id: "darkvision", name: "Darkvision")])"#).unwrap();
        let hill: RaceDef = ron::from_str(r#"(id: "hill-dwarf", name: "Hill Dwarf", parent: "dwarf", playable: true, ability_bonuses: {"wis": 1}, traits: [(id: "dwarven-toughness", name: "Dwarven Toughness")])"#).unwrap();
        let m = hill.merged(Some(&dwarf));
        assert_eq!(m.ability_bonuses.get("con"), Some(&2));
        assert_eq!(m.ability_bonuses.get("wis"), Some(&1));
        assert_eq!((m.walk_ft, m.darkvision_ft, m.faction.as_str()), (25, 60, "dwarves"));
        assert_eq!(m.languages, vec!["common", "dwarvish"]);
        assert_eq!(m.resistances, vec!["poison"]);
        assert_eq!(m.bodies_male, vec!["dwarf"]);
        assert_eq!(m.traits.len(), 2);
        assert_eq!(m.bonus_text(), "+2 CON, +1 WIS");
        assert!((m.speed_factor() - 25.0 / 30.0).abs() < 1e-6);
        assert_eq!(dwarf.merged(None), dwarf, "a race without a parent stays as it is");
        assert_eq!(hill.merged(Some(&hill)).ability_bonuses.len(), 1, "only its own parent merges");
    }

    #[test]
    fn a_hero_gets_bonuses_choices_and_background() {
        // A project's own race with ability bonuses, two +1s, skills and a language to choose.
        let folk: RaceDef = ron::from_str(r#"(id: "folk", name: "Folk", ability_bonuses: {"cha": 2}, languages: ["elvish"], choices: [
            (id: "folk-abilities", label: "Ability Score Increase", kind: Ability, choose: 2, options: ["str", "dex", "con", "int", "wis"]),
            (id: "folk-skills", label: "Skills", kind: Skill, choose: 2, options: ["stealth", "insight", "perception"]),
            (id: "folk-language", label: "Language", kind: Language, choose: 1, options: ["dwarvish", "orc"]),
        ])"#).unwrap();
        let rules = crate::srd::RulesSettings { proficiencies: vec!["athletics".into()], ..Default::default() };
        let creation = crate::project::CharacterCreation { languages: vec!["common".into()], language_choices: 2, ..Default::default() };
        let mut choices = BTreeMap::new();
        choices.insert("folk-abilities".to_string(), vec!["dex".to_string(), "con".to_string(), "int".to_string()]);
        choices.insert("folk-skills".to_string(), vec!["stealth".to_string(), "religion".to_string()]);
        choices.insert("folk-language".to_string(), vec!["orc".to_string()]);
        choices.insert(CHOSEN_LANGUAGES.to_string(), vec!["giant".to_string(), "sylvan".to_string(), "abyssal".to_string()]);
        choices.insert(crate::backgrounds::ABILITY_POINTS.to_string(), vec!["cha".to_string(), "cha".to_string(), "wis".to_string()]);
        let acolyte: crate::backgrounds::BackgroundDef = ron::from_str(r#"(id: "acolyte", name: "Acolyte", ability_scores: [Int, Wis, Cha], proficiencies: ["insight", "religion"])"#).unwrap();
        let base = crate::srd::Abilities([8, 14, 13, 12, 10, 17]);
        let h = build_hero(Some(&folk), &rules, Some(base), &choices, Some(&acolyte), Some(&creation));
        // +2 CHA (race) and +2 CHA (background) stop at 20; +1 DEX and +1 CON, the third pick is one too many; +1 WIS.
        assert_eq!(h.abilities, crate::srd::Abilities([8, 15, 14, 12, 11, 20]));
        let profs: Vec<&str> = h.proficiencies.iter().map(String::as_str).collect();
        assert_eq!(profs, ["athletics", "insight", "religion", "stealth"], "religion isn't one of the race's options, the background gives it");
        // Common for everyone, the race's own, its pick, and the two chosen (the third is one too many).
        let langs: Vec<&str> = h.languages.iter().map(String::as_str).collect();
        assert_eq!(langs, ["common", "elvish", "giant", "orc", "sylvan"]);
        // A dragonborn's ancestry gives its resistance.
        let dragonborn: RaceDef = ron::from_str(r#"(id: "dragonborn", name: "Dragonborn", choices: [(id: "draconic-ancestry", label: "Draconic Ancestry", kind: Ancestry, options: ["red", "white"], grants: {"red": "fire", "white": "cold"})])"#).unwrap();
        let mut c = BTreeMap::new();
        c.insert("draconic-ancestry".to_string(), vec!["red".to_string()]);
        let h = build_hero(Some(&dragonborn), &rules, None, &c, None, None);
        assert_eq!(h.resistances.iter().collect::<Vec<_>>(), [&"fire".to_string()]);
        assert_eq!(h.abilities, rules.abilities, "the project's scores without a base");
    }

    #[test]
    fn a_background_places_its_points_as_it_allows_and_never_above_20() {
        let soldier: crate::backgrounds::BackgroundDef = ron::from_str(r#"(id: "soldier", name: "Soldier", ability_scores: [Str, Dex, Con])"#).unwrap();
        let rules = crate::srd::RulesSettings::default();
        let base = crate::srd::Abilities([19, 14, 13, 10, 10, 10]);
        let with = |points: &[&str]| {
            let mut c = BTreeMap::new();
            c.insert(crate::backgrounds::ABILITY_POINTS.to_string(), points.iter().map(|p| p.to_string()).collect());
            build_hero(None, &rules, Some(base), &c, Some(&soldier), None).abilities.0
        };
        assert_eq!(with(&["str", "str", "dex"]), [20, 15, 13, 10, 10, 10], "+2 STR stops at 20, +1 DEX");
        assert_eq!(with(&["str", "dex", "con"]), [20, 15, 14, 10, 10, 10], "+1 to each");
        assert_eq!(with(&["con", "dex", "con"]), [19, 15, 15, 10, 10, 10], "+2 and +1 in any order");
        // What the background doesn't allow gives nothing: three on one, an ability it doesn't list, too few.
        assert_eq!(with(&["str", "str", "str"]), base.0);
        assert_eq!(with(&["int", "int", "str"]), base.0);
        assert_eq!(with(&["str"]), base.0);
    }

    #[test]
    fn traits_act_by_level_and_by_the_option_chosen() {
        let elf: RaceDef = ron::from_str(r#"(id: "elf", name: "Elf", traits: [
            (id: "darkvision", name: "Darkvision"),
            (id: "drow", name: "Drow", choice: "elven-lineage:drow"),
            (id: "drow-3", name: "Faerie Fire", choice: "elven-lineage:drow", level: 3),
            (id: "wood", name: "Wood Elf", choice: "elven-lineage:wood-elf"),
        ], choices: [
            (id: "elven-lineage", label: "Elven Lineage", kind: Ancestry, options: ["drow", "high-elf", "wood-elf"]),
            (id: "elf-casting", label: "Spellcasting Ability", kind: Spellcasting, options: ["int", "wis", "cha"]),
        ])"#).unwrap();
        let mut c = BTreeMap::new();
        c.insert("elven-lineage".to_string(), vec!["drow".to_string()]);
        let at = |level| elf.active_traits(&c, level).map(|t| t.id.as_str()).collect::<Vec<_>>();
        assert_eq!(at(1), ["darkvision", "drow"]);
        assert_eq!(at(3), ["darkvision", "drow", "drow-3"]);
        assert_eq!(elf.casting_ability(&c), None);
        c.insert("elf-casting".to_string(), vec!["wis".to_string()]);
        assert_eq!(elf.casting_ability(&c), Some(crate::srd::Ability::Wis));
        // The size: a size choice's pick, else the race's.
        let human: RaceDef = ron::from_str(r#"(id: "human", name: "Human", size_category: "Medium", choices: [(id: "human-size", label: "Size", kind: Size, options: ["Medium", "Small"])])"#).unwrap();
        assert_eq!(human.size_of(&BTreeMap::new()), "Medium");
        let mut c = BTreeMap::new();
        c.insert("human-size".to_string(), vec!["Small".to_string()]);
        assert_eq!(human.size_of(&c), "Small");
        assert_eq!(RaceDef::default().size_of(&c), "Medium");
    }

    #[test]
    fn the_player_race_condition_compares_the_saved_race() {
        use crate::events::{Cond, Condition};
        let mut w = crate::state::WorldState::default();
        let goblin = Condition::new(Cond::PlayerRace { race: "goblin".into() });
        assert!(!goblin.eval(&w, &mut |_| false));
        w.person.race = "goblin".into();
        assert!(goblin.eval(&w, &mut |_| false));
        assert!(!Condition { negate: true, ..goblin }.eval(&w, &mut |_| false));
        // A hill dwarf is a dwarf too.
        w.person.race = "hill-dwarf".into();
        w.person.race_parent = "dwarf".into();
        assert!(Condition::new(Cond::PlayerRace { race: "dwarf".into() }).eval(&w, &mut |_| false));
        assert!(Condition::new(Cond::PlayerRace { race: "hill-dwarf".into() }).eval(&w, &mut |_| false));
    }
}
