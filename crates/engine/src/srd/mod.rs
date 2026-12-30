//! The SRD 5.2.1 rules (System Reference Document 5.2.1, CC BY 4.0; its attribution is [`ATTRIBUTION`]):
//! dice, ability scores, skills, proficiency, ability checks and saving throws. Pure logic; the
//! player's scores and proficiencies are in [`crate::state::WorldState`], which rolls with them.

pub mod abilities;
pub mod check;
pub mod combat;
pub mod encounter;
pub mod equipment;
pub mod magic_items;
pub mod conditions;
pub mod damage;
pub mod dice;
pub mod rules;
pub mod statblock;
pub mod survival;
pub mod objects;
pub mod traps;
pub mod poisons;

pub use abilities::{Abilities, Ability};
pub use check::{RollRecord, Spec};
pub use conditions::{ActiveCondition, Condition, ConditionSpec};
pub use damage::{DamageType, Defenses, HitKind};
pub use dice::{Expr, Mode};
pub use rules::{ATTRIBUTION, ATTRIBUTION_FILE};
pub use statblock::{commoner, Aftermath, npc_template, npc_templates, DamagePart, FeatureKind, HitRider, MaxHpLoss, MultiPart, MultiUse, Regeneration, Size, Speeds, StatAction, StatAura, AuraWhen, StatAttack, StatBlock, StatFeature, StatLegendary, StatSpell, StatSpellcasting, Swallow, SwallowHurts, TargetState};

/// Settings of the rules (`project.ron` `rules`): what a new game's hero starts with until the
/// character creator sets it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RulesSettings {
    /// Ability scores of a new hero, STR to CHA.
    pub abilities: Abilities,
    /// Proficiencies of a new hero: skills (`perception`), tools (`thieves-tools`), saving throws
    /// (`save:str`).
    pub proficiencies: Vec<String>,
    /// A short line on screen for every check and saving throw ("Perception 14 vs DC 12: success").
    pub show_checks: bool,
    /// Food and water count: days without food beyond 3 + CON, or less than a day's water, give
    /// exhaustion (the SRD's *Food and Water*).
    pub food_water: bool,
    /// Walking more than eight hours between long rests calls for CON saves (the SRD's *Forced
    /// March*).
    pub forced_march: bool,
    /// What the hero needs in the bag to make camp (a long rest anywhere): an item id or SRD id;
    /// "" = nothing.
    #[serde(default = "default_camp_item")]
    pub camp_item: String,
    /// Vehicles cost their upkeep (each vehicle's definition says what a day costs: paid before a
    /// journey with it, and each day it waits when it says so). Off: vehicles cost nothing to keep.
    pub upkeep: bool,
    /// Multiclassing (SRD 5.2.1): at a level-up the hero (or a party member with a class) may take
    /// the level in another class whose prerequisites it meets (13 in the primary abilities of its
    /// classes and the new one). Off: every level goes to the first class.
    pub multiclassing: bool,
}

fn default_camp_item() -> String {
    "bedroll".into()
}

impl Default for RulesSettings {
    fn default() -> Self {
        RulesSettings { abilities: Abilities::STANDARD, proficiencies: Vec::new(), show_checks: true, food_water: false, forced_march: false, camp_item: default_camp_item(), upkeep: false, multiclassing: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_naming_the_variant_encumbrance_still_loads() {
        // (0.42: the SRD 5.2.1 has no variant encumbrance; a project.ron that names the old setting loads, the
        // setting is simply no longer read.)
        let r: RulesSettings = ron::from_str("(food_water: true, encumbrance: Variant, forced_march: true)").expect("loads");
        assert!(r.food_water && r.forced_march);
        let r: RulesSettings = ron::from_str("(encumbrance: Plain)").expect("loads");
        assert_eq!(r, RulesSettings::default());
    }

    #[test]
    fn locks_read_their_dc() {
        let l: crate::defs::LockSpec = ron::from_str("(key: \"k\", pick_dc: 14, relock: true)").unwrap();
        assert_eq!((l.pick_dc, l.relock, l.consume_key), (14, true, true));
        let text = ron::to_string(&l).unwrap();
        assert!(text.contains("pick_dc:14") && !text.contains("pick_difficulty"), "{text}");
        let l: crate::defs::LockSpec = ron::from_str("(key: \"k\")").unwrap();
        assert_eq!(l, crate::defs::LockSpec { key: "k".into(), ..Default::default() });
    }

    #[test]
    fn rules_settings_default_in_old_projects() {
        let r: RulesSettings = ron::from_str("()").unwrap();
        assert_eq!(r, RulesSettings::default());
        let r: RulesSettings = ron::from_str("(abilities: (8, 14, 13, 12, 10, 15), proficiencies: [\"stealth\"])").unwrap();
        assert_eq!(r.abilities.score(Ability::Cha), 15);
        assert!(r.show_checks && !r.upkeep, "upkeep is off in older projects");
        assert!(r.multiclassing, "multiclassing is on unless a project turns it off");
    }
}
