//! Backgrounds (`defs/backgrounds.ron`): what the hero did before the adventure, in the SRD 5.2.1's
//! shape (*Character Origins*): three ability scores to raise (+2 and +1, or +1 to each; at most
//! 20), an Origin feat, two skills and a tool, and starting equipment or gold instead. The SRD's
//! Acolyte, Criminal, Sage and Soldier, or a project's own (the library's Farmhand and Wanderer).
//! The character creator offers them; a background may also give languages to choose (the game's
//! own: the SRD's characters choose theirs at creation, `CharacterCreation::language_choices`).

use serde::{Deserialize, Serialize};

use crate::inventory::ItemStack;
use crate::srd::Ability;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BackgroundDef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The three ability scores it raises: the player gives one +2 and another +1, or +1 to each
    /// of the three (never above 20). Empty: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ability_scores: Vec<Ability>,
    /// The Origin feat it gives (a feat's id; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feat: String,
    /// What is chosen with the feat already: Magic Initiate's spell list (`list:cleric`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feat_picks: Vec<String>,
    /// Proficiency ids the hero gets: its two skills (`insight`) and its tool (`thieves-tools`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proficiencies: Vec<String>,
    /// How many languages of their choice it adds to those every hero chooses (the SRD's
    /// backgrounds: none).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub language_choices: u32,
    /// Items the hero starts with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<ItemStack>,
    /// Gold pieces the hero may take instead of the equipment (the SRD's backgrounds: 50; 0 = no
    /// such choice).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub gold: u32,
}

impl BackgroundDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> BackgroundDef {
        BackgroundDef { id: id.into(), name: "New background".into(), description: String::new(), ability_scores: Vec::new(), feat: String::new(), feat_picks: Vec::new(), proficiencies: Vec::new(), language_choices: 0, equipment: Vec::new(), gold: 0 }
    }

    /// The ways its increase can be placed, each as its points (one entry a +1): +2 to one and +1
    /// to another of its abilities (in their order), then +1 to each. Its abilities beyond the
    /// first three are ignored; with fewer, what they allow.
    pub fn increases(&self) -> Vec<Vec<Ability>> {
        let a: Vec<Ability> = self.ability_scores.iter().copied().take(3).collect();
        let mut out = Vec::new();
        for (i, x) in a.iter().enumerate() {
            for (j, y) in a.iter().enumerate() {
                if i != j {
                    out.push(vec![*x, *x, *y]);
                }
            }
        }
        if a.len() == 3 {
            out.push(a.clone());
        } else if a.len() == 1 {
            out.push(vec![a[0], a[0]]);
        }
        out
    }
}

/// The key of the background's ability score points in the choices (`WorldState.person.choices`):
/// one ability id a point (`["str", "str", "con"]`).
pub const ABILITY_POINTS: &str = "background-abilities";

/// The SRD 5.2.1's languages: id, name (*Choose Languages*: the standard languages, then the rare
/// ones).
pub const LANGUAGES: [(&str, &str); 19] = [
    ("common", "Common"),
    ("common-sign-language", "Common Sign Language"),
    ("draconic", "Draconic"),
    ("dwarvish", "Dwarvish"),
    ("elvish", "Elvish"),
    ("giant", "Giant"),
    ("gnomish", "Gnomish"),
    ("goblin", "Goblin"),
    ("halfling", "Halfling"),
    ("orc", "Orc"),
    ("abyssal", "Abyssal"),
    ("celestial", "Celestial"),
    ("deep-speech", "Deep Speech"),
    ("druidic", "Druidic"),
    ("infernal", "Infernal"),
    ("primordial", "Primordial"),
    ("sylvan", "Sylvan"),
    ("thieves-cant", "Thieves' Cant"),
    ("undercommon", "Undercommon"),
];

/// How many of [`LANGUAGES`] are the standard ones (Common to Orc): a new hero chooses from them.
pub const STANDARD_LANGUAGES: usize = 10;

/// A language's name ("Deep Speech"), else the id itself.
pub fn language_name(id: &str) -> String {
    LANGUAGES.iter().find(|(i, _)| *i == id).map_or_else(|| id.to_string(), |(_, n)| n.to_string())
}

/// A language's name in the game's language: the runtime text `language:<id>` (its own key:
/// "Common", "Orc" or "Giant" are other words too), else the English name.
pub fn language_label(id: &str) -> String {
    let key = format!("language:{id}");
    let t = crate::lang::tr_ui(&key);
    if t == key {
        language_name(id)
    } else {
        t.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backgrounds_round_trip() {
        let b: BackgroundDef = ron::from_str(r#"(id: "acolyte", name: "Acolyte", ability_scores: [Int, Wis, Cha], feat: "magic-initiate", feat_picks: ["list:cleric"], proficiencies: ["insight", "religion", "calligraphers-supplies"], gold: 50)"#).unwrap();
        assert_eq!((b.proficiencies.len(), b.language_choices, b.equipment.len(), b.feat.as_str(), b.gold), (3, 0, 0, "magic-initiate", 50));
        let again: BackgroundDef = ron::from_str(&ron::to_string(&b).unwrap()).unwrap();
        assert_eq!(again, b);
        let min: BackgroundDef = ron::from_str(r#"(id: "x", name: "X")"#).unwrap();
        assert_eq!(min, BackgroundDef { name: "X".into(), ..BackgroundDef::fresh("x") });
        assert_eq!(language_name("deep-speech"), "Deep Speech");
        assert_eq!(language_name("thieves-cant"), "Thieves' Cant");
        assert_eq!(language_name("lost-tongue"), "lost-tongue");
        assert_eq!(LANGUAGES[STANDARD_LANGUAGES - 1].0, "orc");
    }

    #[test]
    fn an_increase_is_two_and_one_or_one_each() {
        use Ability::*;
        let b = BackgroundDef { ability_scores: vec![Str, Dex, Con], ..BackgroundDef::fresh("soldier") };
        let all = b.increases();
        assert_eq!(all.len(), 7, "six ways of +2 and +1, one of +1 each");
        assert_eq!(all[0], vec![Str, Str, Dex]);
        assert_eq!(all[6], vec![Str, Dex, Con]);
        assert!(all.iter().all(|p| p.len() == 3 && p.iter().all(|a| b.ability_scores.contains(a))));
        assert!(BackgroundDef::fresh("none").increases().is_empty());
    }
}
