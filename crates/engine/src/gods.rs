//! Gods (`defs/gods.ron`, 0.42): the deities a project's heroes may worship. The SRD 5.2.1 has
//! none (it dropped the older document's pantheons): gods are the engine's own, for the creator's
//! content. A god has a name, a title, a description, an alignment, the domains it stands for (a
//! text: a cleric's domain is a class choice, not the god's) and its holy symbol (the definition's
//! icon); its pantheon names the group it belongs to, so a project may have several.
//!
//! The character creator offers them on its *Alignment and god* step: the classes the project
//! names (`CharacterCreation::god_classes`, the cleric by default) must choose one, every other
//! class may choose one or none; a class that must, taken later (multiclassing), asks in the
//! level-up window. The hero's god is `WorldState.person.god`. A god has no rule effect of its own:
//! what a faith does (a shrine's blessing, a priest's words) is content, through the condition
//! *Worships…*, the action *Set god* and `god()` / `worships()` in scripts.

use serde::{Deserialize, Serialize};

use crate::alignment::Alignment;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct GodDef {
    pub id: String,
    pub name: String,
    /// What the god is called besides its name, as worshippers say it ("the Hearthmother", "Lord
    /// of the Long Road").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Who the god is, what its faith asks: what players read when choosing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The god's alignment. It restricts nobody: a temple's priest may still remark on a hero whose
    /// own differs (the condition *Alignment is…*, `god_alignment()` in scripts).
    #[serde(skip_serializing_if = "Alignment::is_unaligned")]
    pub alignment: Alignment,
    /// The domains the god stands for, as words ("Light, Hearth, Healing"): they describe the god
    /// only (no rule follows from them).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub domains: String,
    /// The pantheon it belongs to (a name: gods with the same one are a pantheon; "" = none). The
    /// creator lists a project's gods pantheon by pantheon.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pantheon: String,
    /// Its holy symbol: a picture file of the project (up to 64 x 64 pixels; the default place is
    /// `icons/gods/<id>.png`). Empty: a plain stand-in is shown.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
}

impl GodDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> GodDef {
        GodDef { id: id.into(), name: "New god".into(), alignment: Alignment::Neutral, icon: crate::icons::place(crate::refactor::RefKind::God, id).unwrap_or_default(), ..Default::default() }
    }
}

/// The gods in the creator's order: pantheon by pantheon (those of none last), each in the
/// order of the file.
pub fn in_order(gods: &[GodDef]) -> Vec<&GodDef> {
    let mut pantheons: Vec<&str> = Vec::new();
    for g in gods {
        if !g.pantheon.is_empty() && !pantheons.contains(&g.pantheon.as_str()) {
            pantheons.push(&g.pantheon);
        }
    }
    let mut out: Vec<&GodDef> = pantheons.iter().flat_map(|p| gods.iter().filter(move |g| g.pantheon == *p)).collect();
    out.extend(gods.iter().filter(|g| g.pantheon.is_empty()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_god_reads_with_only_its_name() {
        let g: GodDef = ron::from_str(r#"(id: "sun", name: "The Sun")"#).unwrap();
        assert_eq!((g.alignment, g.pantheon.as_str(), g.icon.as_str()), (Alignment::Unaligned, "", ""));
        let full: GodDef = ron::from_str(r#"(id: "hearth", name: "Hestra", title: "the Hearthmother", alignment: LawfulGood, domains: "Hearth, Light", pantheon: "The Kindled", icon: "icons/gods/hearth.png")"#).unwrap();
        assert_eq!(full.alignment, Alignment::LawfulGood);
        let back: GodDef = ron::from_str(&crate::project::ron_text(&full).unwrap()).unwrap();
        assert_eq!(back, full);
        assert_eq!(GodDef::fresh("x").icon, "icons/gods/x.png");
    }

    #[test]
    fn the_creator_lists_them_pantheon_by_pantheon() {
        let g = |id: &str, p: &str| GodDef { id: id.into(), pantheon: p.into(), ..Default::default() };
        let gods = vec![g("a", "One"), g("lone", ""), g("b", "Two"), g("c", "One")];
        let ids: Vec<&str> = in_order(&gods).iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "b", "lone"]);
    }
}
