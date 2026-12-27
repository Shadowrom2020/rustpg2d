//! Characters ([`CharacterDef`]) and how they behave ([`Behavior`]).

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Behavior {
    Static,
    /// Walks randomly within `radius` tiles of its start position.
    Wander { radius: f32 },
    /// Runs at the player when it sees them within `sight` tiles, otherwise wanders near home.
    Chase {
        sight: f32,
        /// Gives up and walks back home when this many tiles from home (0 = never).
        #[serde(default)]
        leash: f32,
        /// Runs away from the player below this fraction of its max HP (0 = never).
        #[serde(default)]
        flee_below: f32,
        /// Shooters back off to stay this many tiles from the player (0 = they just stop
        /// coming closer once the player is well within range).
        #[serde(default)]
        keep_distance: f32,
        /// Fights as a group with others that chase: at most two close in on one target at a
        /// time (the rest circle and wait for a gap), they spread out instead of stacking, and the
        /// badly hurt run to their allies and come back.
        #[serde(default = "yes")]
        group: bool,
        /// On noticing the player, alerts others of the same kind within this many tiles (0 = never).
        #[serde(default = "default_alert")]
        alert: f32,
    },
}

fn default_alert() -> f32 {
    6.0
}

impl Behavior {
    /// Chasing with only a sight range (no leash, never flees, no kept distance; fights as a
    /// group and alerts its kind within 6 tiles).
    pub fn chase(sight: f32) -> Self {
        Behavior::Chase { sight, leash: 0.0, flee_below: 0.0, keep_distance: 0.0, group: true, alert: default_alert() }
    }
}

/// What a character does when it is hostile to the party (its faction's standing fallen, attacked, an event): 0.46.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Nerve {
    /// It fights with what its stat block gives it, and joins the fights of its faction (guards, monsters).
    #[default]
    Fights,
    /// It runs for the nearest way off the map and is back some hours later. While it isn't hostile it keeps out of others'
    /// fights, and nothing in them harms it (villagers).
    Flees,
    /// It fights until it has lost half its hit points, then it runs. While it isn't hostile it keeps out of others' fights,
    /// and nothing in them harms it.
    FleesWhenHurt,
}

/// A character: a figure (`appearance`), what it carries (`equipment`, counted in play; held items
/// show in figures with hand marks, `hands.rs`),
/// behavior, and its SRD stat block for fights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CharacterDef {
    pub id: String,
    pub name: String,
    /// Its race (`races::RaceDef`; "" = none): for conditions, scripts and factions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub race: String,
    /// Its sex (0.44), for the texts that address it when it speaks for the party (`{speaker:sir|madam}`) and the
    /// *Player sex* condition read for it. Empty = by its look: female when its model is a female body (a race's
    /// female bodies, a model marked female), else male.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<crate::state::Sex>,
    /// Its faction (`ProjectConfig::factions`; "" = its race's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub faction: String,
    /// How fast it walks about outside fights, in world pixels per second (a tile is 32; fights
    /// move it by its stat block's speed in feet).
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_box")]
    pub hitbox: [f32; 2],
    #[serde(default = "default_behavior")]
    pub behavior: Behavior,
    /// It takes part in fights: it has hit points (its stat block's), can be hurt and attacks.
    /// Off: a bystander nothing harms (animals, children). The player's character: off = the
    /// game has no fights (no hit points, no attacks).
    #[serde(default)]
    pub combatant: bool,
    /// What it does when it turns hostile to the party: it fights, it runs off the map, or it fights until it is hurt and
    /// then runs. (It needs hit points for that: *Takes part in fights*.)
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub nerve: Nerve,
    /// Nothing kills it and nobody knocks it out (someone the story needs): whatever would drop it to 0 hit points or kill it
    /// outright (a hit, *Power Word Kill*, a deadly chasm, six levels of exhaustion, *Defeat all enemies*) leaves it on 1 hit
    /// point, and its *Would have died* events run: they say what happens then (*Send home*, a line, a flag). Since 0.46.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cannot_die: bool,
    /// Hostile to the player (with factions: also by its faction's attitude): it attacks the hero
    /// on sight.
    #[serde(default)]
    pub hostile: bool,
    /// What the bestiary says about it (shown once the player has defeated one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// Makes the character a merchant (placed instances can override it).
    #[serde(default)]
    pub shop: Option<ShopSpec>,
    /// What the character can drop when defeated (placed instances and spawners can
    /// override it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loot: Vec<LootEntry>,
    /// A light the character carries (placed instances can override it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// The model: body, skin, hair (dressed by `equipment`).
    #[serde(default)]
    pub appearance: Appearance,
    /// What the character wears and holds (players: what a new game starts with).
    #[serde(default, skip_serializing_if = "crate::state::Equipment::is_empty")]
    pub equipment: crate::state::Equipment,
    /// What the character carries (dropped when it is defeated; players: start inventory).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inventory: Vec<crate::inventory::ItemStack>,
    /// As a companion it can't be given gear (a wolf, a slime); it still carries items.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gear_locked: bool,
    /// A drawn portrait for dialogs and the HUD: a picture file of the project (64 x 64 pixels
    /// at most; the default place is `icons/portraits/<id>.png`). Empty = the head and shoulders
    /// of its model.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub portrait: String,
    /// Portraits for moods ("worried", "angry", ...), shown while a dialog sets that mood: picture
    /// files (`icons/portraits/<id>_<mood>.png`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub moods: std::collections::BTreeMap<String, String>,
    /// Its SRD stat block (abilities, armor class, hit points, attacks, challenge, experience;
    /// `None` = none): fights use it; scripts read it. A combatant needs one (without it, it
    /// fights as the SRD's commoner, and the project check says so). The player's character with
    /// the character creator off:
    /// at a new game its ability scores (final), hit points (the starting maximum), speed,
    /// darkvision and senses, proficiencies, languages and defenses are the hero's; its armor
    /// class, attacks, challenge, actions and spellcasting are not used (gear and class decide).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<crate::srd::StatBlock>,
    /// A party member's class (with its subclass and choices): as a companion it levels with the
    /// hero and fights with its class features (`None` = none, its stat block alone). The choices
    /// `cantrips` and `spells` name the spells it starts with: a party member gets them when it
    /// joins (cantrips and a wizard's spellbook known, the spells of a class that prepares them
    /// prepared; one its class can't have at its level is left out). The player's character with
    /// the character creator off: the hero's class at a new game (`cantrips` and `spells` are
    /// spells it knows). Anyone else (a bandit rogue, a hostile cleric) fights with the class's features beside its
    /// stat block, whose armor class, hit points, attacks and saving throws stay as they are: its class actions with
    /// their uses anew in each fight, Extra Attack, Sneak Attack, and a caster's `cantrips` and `spells` with the slots
    /// of its level when the stat block has no spellcasting. An encounter's difficulty counts the class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The level it joins at (with a class; 0 = 1), and the level of its class while it is in no party; the player's character's with the character
    /// creator off: the hero's level at a new game.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    /// What its body weighs in pounds when someone carries it (a party member who died); 0 = by its stat block's
    /// size: Tiny 8, Small 60, Medium 150, Large 500, Huge 4,000, Gargantuan 20,000.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub weight: f32,
}

pub(super) fn is_origin(v: &[f32; 2]) -> bool {
    *v == [0.0, 0.0]
}

/// The serde defaults (what an entry with only `id` and `name` loads as). The editor's "+ New"
/// value is [`CharacterDef::fresh`]; the character builder fills in a body and clothes.
impl Default for CharacterDef {
    fn default() -> Self {
        CharacterDef {
            id: String::new(),
            name: String::new(),
            race: String::new(),
            sex: None,
            faction: String::new(),
            speed: default_speed(),
            hitbox: default_box(),
            behavior: default_behavior(),
            combatant: false,
            nerve: Nerve::Fights,
            cannot_die: false,
            hostile: false,
            description: String::new(),
            triggers: vec![],
            shop: None,
            loot: vec![],
            light: None,
            appearance: Appearance::default(),
            equipment: crate::state::Equipment::default(),
            inventory: vec![],
            gear_locked: false,
            portrait: String::new(),
            moods: Default::default(),
            stats: None,
            class: None,
            level: 0,
            weight: 0.0,
        }
    }
}

impl CharacterDef {
    /// A new character as the editor creates it (before the builder picks its look): with the
    /// SRD's commoner as its stat block, to change: somebody who can be hurt, and runs.
    pub fn fresh(id: &str) -> Self {
        CharacterDef { id: id.into(), name: "New character".into(), combatant: true, nerve: Nerve::Flees, stats: Some(crate::srd::commoner()), ..Default::default() }
    }
}

pub(super) fn default_box() -> [f32; 2] {
    [24.0, 16.0]
}
fn default_speed() -> f32 {
    120.0
}
fn default_behavior() -> Behavior {
    Behavior::Static
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_chase_behavior_loads() {
        let b: Behavior = ron::from_str("Chase(sight: 4.0)").unwrap();
        assert_eq!(b, Behavior::chase(4.0));
    }

    /// Chasers that say nothing of it fight as a group and alert their kind within 6 tiles, like
    /// `Behavior::chase`; both can be switched off.
    #[test]
    fn chase_group_defaults() {
        let b: Behavior = ron::from_str("Chase(sight: 4.0)").unwrap();
        assert_eq!(b, Behavior::chase(4.0));
        let Behavior::Chase { group, alert, .. } = b else { panic!() };
        assert!(group && alert == 6.0);
        let b: Behavior = ron::from_str("Chase(sight: 4.0, group: false, alert: 0.0)").unwrap();
        assert!(matches!(b, Behavior::Chase { group: false, alert: 0.0, .. }));
    }
}
