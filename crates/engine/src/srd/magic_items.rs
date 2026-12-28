//! The SRD's magic items (`ItemDef::magic`): rarity, attunement, a +N bonus, passive effects
//! while worn or held (the class feature vocabulary), charges that come back at dawn, spells cast
//! from the item, and what using it does (spell parts: a potion's healing, a buff). Pure data and
//! rules; the runtime is `runtime/magic_items.rs`.

use serde::{Deserialize, Serialize};

use crate::classes::FeatureEffect;
use crate::skills::SpellPart;

/// At most this many items are attuned at once.
pub const MAX_ATTUNED: usize = 3;

/// Who attunes, as an item's `attune_by` asks: the ids of its classes, its race's, whether it casts spells.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attuner {
    pub classes: Vec<String>,
    pub race: String,
    pub caster: bool,
}

impl Attuner {
    /// Whether it is one an item with this `attune_by` is for (classes, races, `spellcaster`; empty: anyone).
    pub fn fits(&self, attune_by: &[String]) -> bool {
        attune_by.is_empty() || attune_by.iter().any(|w| (w == "spellcaster" && self.caster) || self.classes.contains(w) || (!self.race.is_empty() && self.race.contains(w.as_str())))
    }

    /// Attunes the one with this `sheet` to `item` (SRD 5.2.1, *Attunement*), whose `attune_by` is given (`None`: an item
    /// that needs none); why it can't. The one rule, in the window and for the scripts' `attune()`.
    pub fn attune(&self, sheet: &mut crate::character::CharacterState, item: &str, attune_by: Option<&[String]>) -> Result<(), &'static str> {
        let attune_by = attune_by.ok_or("It needs no attunement")?;
        if sheet.attuned.iter().any(|a| a == item) {
            return Err("Already attuned");
        }
        if sheet.inventory.count(item) + sheet.equipment.count(item) == 0 {
            return Err("You don't have it");
        }
        if sheet.attuned.len() >= MAX_ATTUNED {
            return Err("You can attune to at most three items");
        }
        if !self.fits(attune_by) {
            return Err("You can't attune to this item");
        }
        sheet.attuned.push(item.to_string());
        Ok(())
    }
}

/// How rare a magic item is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    VeryRare,
    Legendary,
    Artifact,
}

impl Rarity {
    pub const ALL: [Rarity; 6] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::VeryRare, Rarity::Legendary, Rarity::Artifact];

    pub fn label(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Uncommon => "Uncommon",
            Rarity::Rare => "Rare",
            Rarity::VeryRare => "Very rare",
            Rarity::Legendary => "Legendary",
            Rarity::Artifact => "Artifact",
        }
    }

    /// By the SRD's name ("Very Rare", "very rare").
    pub fn parse(s: &str) -> Option<Rarity> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "common" => Rarity::Common,
            "uncommon" => Rarity::Uncommon,
            "rare" => Rarity::Rare,
            "very rare" | "veryrare" | "very-rare" => Rarity::VeryRare,
            "legendary" => Rarity::Legendary,
            "artifact" => Rarity::Artifact,
            _ => return None,
        })
    }

    /// A price in copper pieces for the rarity (the SRD's *Magic Item Rarity* table gives ranges:
    /// common 50-100 gp, uncommon 101-500, rare 501-5,000, very rare 5,001-50,000, legendary
    /// 50,001+; an artifact is priceless).
    pub fn price_cp(self) -> u32 {
        100 * match self {
            Rarity::Common => 100,
            Rarity::Uncommon => 400,
            Rarity::Rare => 4_000,
            Rarity::VeryRare => 40_000,
            Rarity::Legendary => 200_000,
            Rarity::Artifact => 0,
        }
    }
}

/// A spell cast from an item (a wand's, a staff's): it spends `charges` (more for a higher slot
/// when the item allows it: one more charge per level).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ItemSpell {
    /// The spell's id.
    pub spell: String,
    /// Charges a cast spends (0 = free: at will).
    pub charges: u32,
    /// The slot level it is cast at (0 = the spell's own level).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub slot: u32,
    /// One more charge raises the slot level by one (Wand of Magic Missiles), up to this slot
    /// (0 = not).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub upcast_to: u32,
    /// Its save DC and attack bonus come from the item (DC; the attack bonus is DC - 8); 0 = the
    /// user's own spellcasting.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub dc: u32,
    /// Instead of `spell`: every spell of this class's spell list (`wizard`) of level 1 or higher that the user
    /// doesn't know and has a spell slot for (Hat of Many Spells' unknown spell).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub list: String,
    /// A check the user makes before the spell is cast (`arcana`), DC 10 + the spell's level: on a failure the
    /// spell isn't cast, its slot and the action are spent all the same, and one of the item's `mishaps` happens;
    /// the charges are spent only on a success.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub check: String,
    /// The casting spends one of the user's spell slots of the spell's level (besides the charges, if any).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub slot_cost: bool,
}

/// What may happen instead when an item's spell check fails (`ItemSpell::check`; Hat of Many Spells' table): one of
/// the item's mishaps is picked at random, each as likely as its `weight` (the d100's share), and does what it
/// lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Mishap {
    /// How likely it is against the others (the table's range: 01-50 is 50).
    pub weight: u32,
    /// What the player reads (translated; may be empty).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A spell cast instead, at its own level, at the aimed target (or the user, with `on_self`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spell: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_self: bool,
    /// Spell parts acting on the user (a `Condition` with its rounds: Stunned 1, Poisoned 600).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SpellPart>,
    /// An item the user finds in the bag.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
}

impl Default for Mishap {
    fn default() -> Self {
        Mishap { weight: 1, text: String::new(), spell: String::new(), on_self: false, parts: Vec::new(), item: String::new() }
    }
}

/// Which of `weights` a roll of 1..=their sum (`roll`) picks.
pub fn pick_weighted(weights: &[u32], roll: u32) -> Option<usize> {
    let mut left = roll;
    for (k, w) in weights.iter().enumerate() {
        if left <= *w {
            return Some(k);
        }
        left -= w;
    }
    None
}

/// What makes an item magic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MagicItem {
    pub rarity: Rarity,
    /// It works only while attuned (at most [`MAX_ATTUNED`] items).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub attunement: bool,
    /// Who can attune to it: class ids, race ids or `spellcaster`; empty = anyone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attune_by: Vec<String>,
    /// +N: a weapon's or ammunition's attack and damage rolls, armor's or a shield's AC.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub bonus: i32,
    /// What it does while worn or held (and attuned when it needs it): the class features'
    /// vocabulary (AC and save bonuses, resistances, ability scores, speed…).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<FeatureEffect>,
    /// Its charges (0 = none).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub charges: u32,
    /// The charges it regains at dawn: dice (`1d6+1`), `all`, or "" = none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub recharge: String,
    /// Spending its last charge rolls a d20: on a 1 it is destroyed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub destroy_on_last: bool,
    /// Spells cast from it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<ItemSpell>,
    /// What using it does to its user (or whom it is used on): spell parts (a potion's `Heal`
    /// 2d4+2, a `Buff`, a `Condition`), for `use_seconds` (0 = instant parts only).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub use_parts: Vec<SpellPart>,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub use_seconds: f32,
    /// How long that lasts in minutes instead, rolled anew at each use, the same for everyone it acts on: dice (Dust of
    /// Disappearance: `2d4`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub use_minutes: String,
    /// It acts on its user and everyone else within so many feet, friend or foe (Dust of Disappearance: 10); 0 = on one.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub use_feet: u32,
    /// The charges using it spends (Cloak of Invisibility: 1).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub use_charges: u32,
    /// It is used while it is worn, a Magic action in a fight (the Magic list has it): what it does then ends when it comes off or is
    /// used again, or after its seconds (0 = not by itself). Without this, *use* puts gear on and does nothing more (Ring of
    /// Invisibility).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub use_worn: bool,
    /// Used again to end it costs nothing in a fight (a cloak's hood pulled down); otherwise a Bonus Action (Ring of Invisibility).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub use_ends_free: bool,
    /// It bears a curse (SRD 5.2.1, *Cursed Items*): attuning to it curses the hero (a curse named
    /// by the item's id), and the attunement can't be ended until magic ends the curse (Remove
    /// Curse, Greater Restoration). What the curse does beyond that is the item's text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cursed: bool,
    /// What may happen instead when one of its spells' checks fails (`ItemSpell::check`): one picked at random.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mishaps: Vec<Mishap>,
}

impl MagicItem {
    /// Whether it does nothing the rules know (a story item: its effect is up to scripts).
    pub fn story_only(&self) -> bool {
        self.bonus == 0 && self.effects.is_empty() && self.spells.is_empty() && self.use_parts.is_empty()
    }

    /// How many charges come back at dawn from `spent` used ones (`roll` rolls dice).
    pub fn recharged(&self, spent: u32, roll: impl FnOnce(&str) -> u32) -> u32 {
        let r = self.recharge.trim();
        if spent == 0 || r.is_empty() {
            return spent;
        }
        if r.eq_ignore_ascii_case("all") {
            return 0;
        }
        spent.saturating_sub(roll(r))
    }
}

/// The SRD's text of an item's first line ("Wand, uncommon (requires attunement by a
/// spellcaster)"): whether it needs attunement and by whom (`spellcaster`, class or race ids:
/// "by a cleric, druid, or paladin" = `cleric`, `druid`, `paladin`).
pub fn parse_attunement(line: &str) -> (bool, Vec<String>) {
    let l = line.to_ascii_lowercase();
    let Some(at) = l.find("requires attunement") else { return (false, Vec::new()) };
    let rest = &l[at + "requires attunement".len()..];
    let rest = rest.split(')').next().unwrap_or("");
    let Some(by) = rest.trim().strip_prefix("by ") else { return (true, Vec::new()) };
    let who: Vec<String> = by
        .replace(", or ", ",")
        .replace(" or ", ",")
        .split(',')
        .map(|w| w.trim().trim_start_matches("a ").trim_start_matches("an ").trim().replace(' ', "-"))
        .filter(|w| !w.is_empty())
        .collect();
    (true, who)
}

/// The SRD's text on charges: "has 7 charges" and "regains 1d6 + 1 expended charges daily at
/// dawn" (or "all expended charges"). (0, "") when it says nothing.
pub fn parse_charges(text: &str) -> (u32, String) {
    let l = text.to_ascii_lowercase();
    let words: Vec<&str> = l.split_whitespace().collect();
    let mut charges = 0;
    for w in words.windows(3) {
        if w[0] == "has" && (w[2].starts_with("charges") || w[2].starts_with("charge")) {
            if let Ok(n) = w[1].parse::<u32>() {
                charges = n;
                break;
            }
        }
    }
    if charges == 0 {
        return (0, String::new());
    }
    let recharge = match l.find("regains ") {
        Some(at) => {
            let rest = &l[at + "regains ".len()..];
            if rest.starts_with("all") {
                "all".to_string()
            } else {
                let dice: String = rest.split("expended").next().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
                if crate::srd::Expr::parse(&dice).is_ok() { dice } else { String::new() }
            }
        }
        None => String::new(),
    };
    (charges, recharge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attunement_lines() {
        assert_eq!(parse_attunement("Ring, rare (requires attunement)"), (true, vec![]));
        assert_eq!(parse_attunement("Wand, uncommon (requires attunement by a spellcaster)"), (true, vec!["spellcaster".to_string()]));
        assert_eq!(parse_attunement("Staff, rare (requires attunement by a druid, sorcerer, warlock, or wizard)").1, vec!["druid", "sorcerer", "warlock", "wizard"]);
        assert_eq!(parse_attunement("Weapon (any sword), legendary (requires attunement by a paladin)").1, vec!["paladin"]);
        assert_eq!(parse_attunement("Potion, common"), (false, vec![]));
    }

    #[test]
    fn charge_texts() {
        assert_eq!(parse_charges("This wand has 7 charges. … The wand regains 1d6 + 1 expended charges daily at dawn."), (7, "1d6+1".into()));
        assert_eq!(parse_charges("The staff has 10 charges and regains 1d6 + 4 expended charges daily at dawn."), (10, "1d6+4".into()));
        assert_eq!(parse_charges("It has 3 charges, and it regains all expended charges daily at dawn."), (3, "all".into()));
        assert_eq!(parse_charges("You gain a +1 bonus to AC."), (0, String::new()));
    }

    #[test]
    fn a_mishap_is_picked_by_its_weight() {
        let w = [50, 5, 45];
        assert_eq!((pick_weighted(&w, 1), pick_weighted(&w, 50), pick_weighted(&w, 51), pick_weighted(&w, 56), pick_weighted(&w, 100)), (Some(0), Some(0), Some(1), Some(2), Some(2)));
        assert_eq!(pick_weighted(&w, 101), None);
        let m: Mishap = ron::from_str("(text: \"Butterflies.\")").unwrap();
        assert_eq!((m.weight, m.text.as_str()), (1, "Butterflies."));
        let s: ItemSpell = ron::from_str("(list: \"wizard\", check: \"arcana\", slot_cost: true)").unwrap();
        assert!(s.slot_cost && s.spell.is_empty() && s.list == "wizard");
    }

    #[test]
    fn dawn_recharge() {
        let m = MagicItem { charges: 7, recharge: "1d6+1".into(), ..Default::default() };
        assert_eq!(m.recharged(5, |_| 3), 2);
        assert_eq!(m.recharged(2, |_| 7), 0);
        assert_eq!(MagicItem { recharge: "all".into(), ..m.clone() }.recharged(6, |_| 0), 0);
        assert_eq!(MagicItem { recharge: String::new(), ..m }.recharged(4, |_| 9), 4);
    }

    #[test]
    fn prices_rise_with_rarity() {
        assert!(Rarity::ALL.windows(2).take(4).all(|w| w[0].price_cp() < w[1].price_cp()));
        assert_eq!(Rarity::parse("Very Rare"), Some(Rarity::VeryRare));
    }
}
