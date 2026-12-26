//! Classes (`defs/classes.ron`, SRD 5.2.1): what the hero and party members are trained as. A class
//! gives the hit die, saving throws, armor / weapon / tool proficiencies, skill choices, starting
//! equipment and features by level (20 levels), and has subclasses with features of their own.
//! A feature is the SRD's text plus, where it acts, effects from [`FeatureEffect`] (the passive
//! ones change the numbers; `runtime/` reads them through [`ClassTraits`]). The hero's class is
//! `CharacterState::class` ([`HeroClass`]); a party member's is `CharacterDef::class`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::inventory::ItemStack;
use crate::srd::conditions::Condition;
use crate::srd::Ability;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The hit die's sides (6, 8, 10, 12).
    pub hit_die: u32,
    /// Saving throws it is proficient in (`str`, `con`).
    pub saves: Vec<String>,
    /// Armor, weapon and tool proficiencies (`light-armor`, `simple-weapons`, `thieves-tools`).
    pub proficiencies: Vec<String>,
    /// How many skills of `skill_options` the character picks.
    pub skill_choices: u32,
    pub skill_options: Vec<String>,
    /// Starting equipment (the library's items for the SRD's).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<ItemStack>,
    /// The gold a new hero of the class starts with instead of its equipment (the SRD 5.2.1's
    /// option B: `75` gold pieces; dice and a multiplier such as `5d4x10` give their average): the
    /// creator's starter store spends it, its cart filled with `equipment` (option A) to begin with;
    /// "" = the equipment, no store.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub starting_gold: String,
    /// Gold pieces that come with the equipment (the SRD 5.2.1's option A: a wizard's 5 GP). Only needed where the equipment is
    /// worth more than the starting gold: else what the starter store leaves of the starting gold is the same.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub equipment_gold: u32,
    /// The abilities in the order the creator places the standard array (15, 14, 13, 12, 10, 8)
    /// for the class (0.32: `str`, `con`, `dex`…); missing ones follow in the usual order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ability_order: Vec<String>,
    /// The build the character creator starts a hero of this class on (`strong`: a fighter's
    /// broad shoulders): the body of the chosen race and sex whose id ends in `_strong`
    /// (`hero_strong`, `dwarf_f_strong`). Only a suggestion: the player may choose another body,
    /// and a race without a body of that build keeps its first. "" = none (the race's first body).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub build: String,
    /// Multiclassing's prerequisites (SRD 5.2.1: 13 in the class's primary ability): an ability
    /// and the score it needs. A character takes a level in another class only when it meets the
    /// prerequisites of its classes and of the new one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub multiclass: Vec<(String, i32)>,
    /// One of the prerequisites is enough (the fighter's Strength or Dexterity 13) instead of all.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub multiclass_any: bool,
    /// The proficiencies a character gains with its first level of this class when it is not its
    /// first class (SRD 5.2.1, *As a Multiclass Character*: `martial-weapons`, `light-armor`,
    /// `shields`); no saving throws.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub multiclass_proficiencies: Vec<String>,
    /// How many skills of `skill_options` a character taking this class later picks (the bard's,
    /// ranger's and rogue's one).
    #[serde(skip_serializing_if = "is_zero")]
    pub multiclass_skills: u32,
    /// The level the subclass is chosen at, and what the class calls it ("Primal Path").
    pub subclass_level: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subclass_title: String,
    /// Levels 1 to 20 (index 0 = level 1).
    pub levels: Vec<ClassLevel>,
    pub subclasses: Vec<SubclassDef>,
    /// Every feature of the class and its subclasses (and their options, such as the fighting
    /// styles), by id.
    pub features: Vec<ClassFeature>,
    /// How it casts spells (`None` = it doesn't); its slots, cantrips and prepared spells are the
    /// level's numbers (`spellcasting.spell_slots_level_1`, `spellcasting.cantrips_known`,
    /// `spellcasting.prepared_spells`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spellcasting: Option<Spellcasting>,
}

/// A class's spellcasting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Spellcasting {
    /// The spellcasting ability (`int` for a wizard, `wis` for a cleric, `cha` for a bard).
    pub ability: Ability,
    pub kind: CasterKind,
    /// Without a `spellcasting.prepared_spells` number: prepares the modifier + half its level
    /// instead of the modifier + its level.
    #[serde(default)]
    pub half: bool,
    /// Ritual Adept: casts a ritual spell of its spellbook as a ritual without having it prepared
    /// (every caster casts the ritual spells it has prepared as rituals: without a slot, 10
    /// minutes longer).
    #[serde(default)]
    pub ritual: bool,
    /// When it may change its prepared spells (a spell taken off the list makes room for
    /// another): any after a long rest (cleric, druid, wizard), one after a long rest (paladin,
    /// ranger) or one at each level gained (bard, sorcerer, warlock). Filling a free place is
    /// always allowed.
    #[serde(default)]
    pub swap: PrepareSwap,
}

/// When a caster may change its prepared spells (SRD 5.2.1, each class's *Changing Your
/// Prepared Spells*).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PrepareSwap {
    /// Any of them after a long rest.
    #[default]
    LongRest,
    /// One of them after a long rest.
    OneAfterLongRest,
    /// One of them whenever it gains a level of the class.
    OneAtLevelUp,
}

impl PrepareSwap {
    /// The changes it may make after a long rest (`None` = keeps what it has) and after gaining
    /// a level.
    pub fn after_long_rest(self) -> Option<u32> {
        match self {
            PrepareSwap::LongRest => Some(ANY_SWAPS),
            PrepareSwap::OneAfterLongRest => Some(1),
            PrepareSwap::OneAtLevelUp => None,
        }
    }

    pub fn at_level_up(self) -> u32 {
        if self == PrepareSwap::OneAtLevelUp {
            1
        } else {
            0
        }
    }
}

/// The changes of prepared spells that stand for "any" (a long rest's, a new hero's).
pub const ANY_SWAPS: u32 = 99;

/// How a class has its spells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CasterKind {
    /// Learns `spellcasting.spells_known` spells at its level-ups and casts them without preparing
    /// (no class of the SRD 5.2.1 does: kept for a project's own classes).
    Known,
    /// Prepares spells from its whole class list, as many as the level's `spellcasting.prepared_spells`
    /// (bard, cleric, druid, paladin, ranger, sorcerer).
    Prepared,
    /// Learns spells into a spellbook (6 at level 1, 2 a level, scrolls copied) and prepares from it (wizard).
    Spellbook,
    /// Prepares like `Prepared` (a project's class without `spellcasting.prepared_spells`: knows its
    /// `spells_known` instead); its few slots, all of the highest level it has, come back after a
    /// short rest (warlock).
    Pact,
}

/// What a level of a class brings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ClassLevel {
    /// Feature ids gained at this level.
    pub features: Vec<String>,
    /// The class's numbers at this level (`rage_count`, `sneak_attack.dice_count`, `focus_points`,
    /// `martial_arts.dice_value`, `spellcasting.prepared_spells`…).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub numbers: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct SubclassDef {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// (level, feature ids) of the subclass.
    pub levels: Vec<(u32, Vec<String>)>,
}

/// A class feature: the SRD's words, and what of it acts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ClassFeature {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub text: String,
    /// Only told: the game doesn't play it out. The player's windows say so before its text (the character sheet, the
    /// level-up window, the creator).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_only: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<FeatureEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<FeatureChoice>,
    /// Features the character must have for this one to be offered as an option (an
    /// invocation's prerequisite: Thirsting Blade needs Pact of the Blade); an option is also
    /// offered only from its `level` on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

/// A choice a feature asks for when it is gained.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FeatureChoice {
    /// Double the proficiency bonus of `count` skills (or thieves' tools) the character is
    /// proficient in.
    Expertise { count: u32 },
    /// `choose` of the listed features (a subclass's options).
    Options { choose: u32, options: Vec<String> },
    /// `count` skills of the character's choice (the College of Lore's Bonus Proficiencies).
    Skills { count: u32 },
    /// A feat of `category` the character qualifies for (Ability Score Improvement: General;
    /// Fighting Style; Epic Boon); with `any`, also a feat of another category it qualifies for
    /// ("or another feat of your choice for which you qualify").
    Feat {
        category: crate::feats::FeatCategory,
        #[serde(default)]
        any: bool,
    },
    /// `count` spells of the class lists `lists` (empty: the character's own class's), cantrips
    /// with `cantrips`, else of a level it has slots for: cantrips it knows, other spells it
    /// always has prepared (Divine Order's Thaumaturge, Blessed Warrior, Magical Discoveries).
    Spells {
        count: u32,
        #[serde(default)]
        cantrips: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lists: Vec<String>,
    },
}

/// What a feature does. New variants are appended (the files store their names).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FeatureEffect {
    /// Armor class without armor: `base` + the modifiers of `abilities` (+ a shield when
    /// `shield`). The best formula counts.
    ArmorClass { base: i32, abilities: Vec<Ability>, shield: bool },
    /// More speed (feet), with `unarmored` only without armor or shield.
    Speed { feet: u32, unarmored: bool },
    /// A proficiency (skill, save `save:dex`, tool, armor, weapon).
    Proficient { what: String },
    /// Half the proficiency bonus on checks without proficiency (Jack of All Trades), only with
    /// `abilities` when listed (Remarkable Athlete: STR, DEX, CON).
    HalfProficiency { abilities: Vec<Ability> },
    /// A d20 below 10 counts as 10 on proficient checks.
    ReliableTalent,
    /// Critical hits from this natural roll (19, 18).
    CritRange { from: u32 },
    /// The Attack action makes this many attacks.
    ExtraAttacks { attacks: u32 },
    /// More damage dice on a melee critical hit.
    BrutalCritical { dice: u32 },
    /// A fighting style.
    FightingStyle { style: FightingStyle },
    /// A DEX save for half takes none on a success, half on a failure.
    Evasion,
    /// Advantage on saving throws of an ability (Danger Sense: DEX).
    SaveAdvantage { ability: Ability },
    /// Advantage on initiative.
    InitiativeAdvantage,
    Resistance { types: Vec<String> },
    /// Conditions the character can't get.
    ConditionImmunity {
        conditions: Vec<String>,
        /// Only while it rages; beginning to rage ends those it has (Mindless Rage).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        raging: bool,
    },
    /// Allies (and the character) within `feet` add the CHA modifier to saves; `immunity`: a
    /// condition they can't get (frightened).
    Aura { feet: u32, save_bonus: bool, immunity: String },
    /// An ability score up by `amount`, to at most `max`.
    AbilityBonus { ability: Ability, amount: i32, max: i32 },
    /// More HP per level.
    HpPerLevel { hp: i32 },
    /// Unarmed strikes and monk weapons use DEX if better and the martial arts die
    /// (`martial_arts.dice_value` of the level).
    MartialArts,
    /// Damage types that don't hurt it.
    Immunity { types: Vec<String> },
    /// A pool of uses (rages, ki, Lay on Hands' hit points): `count` + the class number `number`
    /// at the level + `ability`'s modifier (at least 1) + `per_level` × the level (+ the
    /// proficiency bonus with `proficiency`: a dragonborn's Breath Weapon); back after a short or
    /// long rest. A later feature with the same id replaces it (Font of Inspiration).
    Resource {
        id: String,
        #[serde(default)]
        count: i32,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        number: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<Ability>,
        #[serde(default)]
        per_level: i32,
        #[serde(default)]
        recharge: Recharge,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        proficiency: bool,
    },
    /// Something the character does in a fight (the action bar's *Class* entry): what it costs of
    /// the turn, the resource it spends uses of (empty = free to use), what it does.
    Act {
        id: String,
        name: String,
        #[serde(default)]
        cost: ActCost,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        resource: String,
        effect: ActEffect,
        /// An animation (`defs/animations.ron`) played on the one who uses it ("" = none).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        anim: String,
        /// The uses of `resource` it spends (0 = one: Quivering Palm's 4 Focus Points).
        #[serde(default, skip_serializing_if = "is_zero")]
        spend: u32,
        /// With no use of `resource` left, a use of this one is spent instead (Intimidating Presence: of `rage`); "" = none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        instead: String,
    },
    /// Sneak Attack: once per turn the class's `sneak_attack.dice_count` d6 more on a hit with a
    /// finesse or ranged weapon, with advantage or an ally next to the target.
    SneakAttack,
    /// Once per turn more damage on a weapon hit: the dice of the highest level reached (Divine
    /// Strike's 1d8, 2d8 at 14); `hurt_target`: only against a creature below its hit point maximum
    /// (Colossus Slayer); `reckless`: only with a Strength attack while raging and attacking
    /// recklessly (Frenzy).
    ExtraDamage {
        dice: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
        #[serde(default)]
        hurt_target: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        reckless: bool,
    },
    /// A hit makes the target save (`save` against 8 + proficiency + `ability`'s modifier) or get
    /// `condition` for `rounds`: with `resource` (one use, once per turn: Stunning Strike), with a
    /// melee attack only (`melee`), or only with Flurry of Blows' strikes (`flurry`: Open Hand Technique).
    OnHitSave {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        resource: String,
        save: Ability,
        ability: Ability,
        condition: Condition,
        rounds: u32,
        /// One round: whether it ends as the next turn of the one who did it begins ("until the start of your next turn"),
        /// when that turn is over, or on the target's own next turn.
        #[serde(default, skip_serializing_if = "crate::srd::conditions::LastsUntil::is_default")]
        until: crate::srd::conditions::LastsUntil,
        #[serde(default)]
        melee: bool,
        #[serde(default)]
        flurry: bool,
        /// What a target that made the save gets instead, for one round (Stunning Strike: half its speed, and the next attack
        /// against it has advantage).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        saved: Vec<crate::srd::conditions::Buff>,
    },
    /// Bringing a foe to 0 HP gives temporary hit points: `ability`'s modifier + `per_level` × the
    /// level (Dark One's Blessing).
    OnKillTempHp { ability: Ability, per_level: i32 },
    /// While raging, dropping to 0 HP: a CON save against `dc` (+5 for each time since the last
    /// rest) to stay at 1 HP (Relentless Rage).
    DropTo1 { dc: i32 },
    /// At the start of its turn, at half its hit points or fewer (but above 0): `base` + `ability`'s
    /// modifier back (Survivor).
    StartOfTurnHeal { base: i32, ability: Ability },
    /// Its reaction halves all the damage of an attack that hit it, whatever its types (Uncanny Dodge); what a save after the hit deals
    /// is not the hit's.
    ReactionHalveDamage,
    /// Its reaction lowers a ranged weapon attack's damage by `dice` + `ability`'s modifier +
    /// `per_level` × the level (Deflect Missiles).
    ReactionReduceRanged { dice: String, ability: Ability, per_level: i32 },
    /// A failed saving throw is rolled again, spending a use of `resource` (Indomitable).
    RerollSave { resource: String },
    /// Its reaction: a melee attack on whoever next to it damaged it (Retaliation).
    ReactionAttack,
    /// Turn Undead destroys undead of this challenge rating or lower (Destroy Undead).
    DestroyUndead { cr: f32 },
    /// A flat bonus (magic items: a Ring of Protection's +1 to AC and saving throws).
    Bonus { to: BonusTo, amount: i32 },
    /// An ability score becomes at least `score` (a Belt of Giant Strength's 21).
    AbilityScore { ability: Ability, score: i32 },
    /// Advantage on checks of a skill (`stealth`; Boots of Elvenkind).
    CheckAdvantage { skill: String },
    /// Darkvision this far (feet; Goggles of Night 60).
    Darkvision { feet: u32 },
    /// A special sense this far (feet; 0 = as far as it sees): a Gem of Seeing's truesight.
    Sense { sense: crate::srd::conditions::Sense, feet: u32 },
    /// Lucky: a natural 1 on an attack roll, an ability check or a saving throw is rolled again.
    Lucky,
    /// Advantage on saving throws against these conditions (Brave: frightened; Fey Ancestry:
    /// charmed).
    SaveAdvantageAgainst { conditions: Vec<crate::srd::conditions::Condition> },
    /// Advantage on saving throws of these abilities against magic (Gnome Cunning: INT, WIS,
    /// CHA).
    MagicSaves { abilities: Vec<Ability> },
    /// Magic can't put it to sleep (Fey Ancestry).
    NoMagicSleep,
    /// It moves through the space of a creature larger than it (Halfling Nimbleness).
    Nimble,
    /// Dropped to 0 hit points but not killed outright: 1 hit point instead, once per its
    /// resource's rest (Relentless Endurance).
    Endurance { resource: String },
    /// Divine Smite: after a melee weapon hit, a spell slot for 2d8 more (1d8 a slot level above
    /// 1st, at most 5d8; 1d8 more against the creature types `extra_against`): the hero is asked,
    /// party members smite a critical hit.
    Smite {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        extra_against: Vec<String>,
    },
    /// `dice` more on every melee weapon hit (Improved Divine Smite's 1d8 radiant).
    MeleeDamage {
        dice: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// Song of Rest: a short rest's hit dice heal 1d`die` more (the bard's or a bard in the party).
    SongOfRest { die: u32 },
    /// Escape the Horde: opportunity attacks against it have disadvantage.
    EscapeTheHorde,
    /// These spells are always prepared and don't count against the prepared ones (Domain and
    /// Oath Spells).
    AlwaysPrepared { spells: Vec<String> },
    /// Arcane / Natural Recovery: once per its resource's rest, a short rest gives back spent slots
    /// worth half the class level (rounded up), none of 6th level or higher.
    SlotRecovery { resource: String },
    /// Its spells' damage adds `ability`'s modifier: spell `spell` (Agonizing Blast: eldritch
    /// blast, CHA) or every spell of school `school` (Empowered Evocation: evocation, INT).
    SpellDamageBonus {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        spell: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        school: String,
        ability: Ability,
    },
    /// Sculpt Spells: its allies in its spells of school `school` with a save take nothing.
    Sculpt { school: String },
    /// Potent Cantrip: a cantrip's saved damage is halved instead of none.
    PotentCantrip,
    /// Its proficiency bonus is added to its initiative (Alert).
    InitiativeProficiency,
    /// Once per turn, a weapon hit's damage dice are rolled twice and the better roll counts
    /// (Savage Attacker).
    SavageAttacker,
    /// Advantage on attack rolls against a creature it grapples (Grappler).
    GrappleAdvantage,
    /// Its damage of these types ignores resistance (Boon of Irresistible Offense: bludgeoning,
    /// piercing, slashing).
    IgnoreResistance { types: Vec<String> },
    /// Casting with a spell slot of level 1 to `max_level`, a d`die` showing the slot's level
    /// keeps the slot (Boon of Spell Recall: up to 4, a d4).
    SlotChance { max_level: u32, die: u32 },
    /// A missed attack roll hits instead, once until the start of its next turn (Boon of Combat
    /// Prowess).
    HitOnMiss,
    /// Heroic Inspiration whenever it finishes a long rest (a human's Resourceful).
    InspirationOnLongRest,
    /// Its rage lasts its full time without being kept going, and once between two long rests a fight's initiative
    /// gives back all its uses of Rage, when half of them or more are spent (Persistent Rage).
    PersistentRage,
    /// Weapon Mastery (SRD 5.2.1): the mastery properties of `kinds` kinds of weapons it chooses
    /// (0 = the class's `weapon_mastery` number at the level), only melee weapons with `melee`
    /// (the barbarian's); after a long rest `changes` of the choices may change (0 = all of them).
    WeaponMastery {
        #[serde(default, skip_serializing_if = "is_zero")]
        kinds: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        melee: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        changes: u32,
    },
    /// Tactical Master: an attack with a weapon whose mastery it can use may use Push, Sap or Slow
    /// instead (the hero chooses which on the character sheet; party members don't).
    TacticalMaster,
    /// A bonus to checks of a skill or tool (`sleight-of-hand`, `thieves-tools` for picking locks and disarming
    /// traps): Gloves of Thievery's +5. It is part of the check's modifier in the roll's line.
    CheckBonus { skill: String, bonus: i32 },
    /// While it is held or worn, its bearer and the bearer's allies within `feet` have advantage on Initiative
    /// rolls (Weapon of Warning's 30 ft).
    Warning { feet: u32 },
    /// In a fight, using an item that takes the action (Utilize), or casting from a magic item (a wand, a staff), takes the
    /// bonus action while it is free (Fast Hands).
    BonusUtilize,
    /// A climbing speed equal to its speed: no check to climb a wall or out of a chasm (Second-Story Work).
    ClimbSpeed,
    /// Jumps as far as its Dexterity score carries it when that is higher than its Strength (Second-Story Work).
    JumpByDexterity,
    /// Its reaction when it takes damage: resistance to that damage's type until the end of the current turn, the damage that
    /// brought it on halved too (Superior Hunter's Defense).
    ReactionResistDamage,
}

/// What a flat bonus (`FeatureEffect::Bonus`) adds to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BonusTo {
    #[default]
    Ac,
    /// Every saving throw.
    Saves,
    /// Weapon attack rolls.
    Attack,
    /// Weapon damage rolls.
    Damage,
    SpellAttack,
    SpellDc,
}

impl BonusTo {
    pub const ALL: [BonusTo; 6] = [BonusTo::Ac, BonusTo::Saves, BonusTo::Attack, BonusTo::Damage, BonusTo::SpellAttack, BonusTo::SpellDc];

    pub fn label(self) -> &'static str {
        match self {
            BonusTo::Ac => "Armor class",
            BonusTo::Saves => "Saving throws",
            BonusTo::Attack => "Attack rolls",
            BonusTo::Damage => "Damage rolls",
            BonusTo::SpellAttack => "Spell attacks",
            BonusTo::SpellDc => "Spell save DC",
        }
    }
}

/// When a class resource's uses come back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Recharge {
    #[default]
    LongRest,
    /// All of them back after a short rest too.
    ShortRest,
    /// One use back after a short rest, all after a long one (SRD 5.2.1: Channel Divinity, Wild
    /// Shape, Second Wind).
    OneOnShortRest,
}

/// What a class action costs of the turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ActCost {
    #[default]
    Action,
    Bonus,
    Reaction,
    /// Nothing (Action Surge, Reckless Attack).
    Free,
}

impl ActCost {
    pub fn label(self) -> &'static str {
        match self {
            ActCost::Action => "Action",
            ActCost::Bonus => "Bonus",
            ActCost::Reaction => "Reaction",
            ActCost::Free => "Free",
        }
    }
}

/// What a class action does. New variants are appended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ActEffect {
    /// Heals the user: `dice` + `per_level` × the class level (Second Wind, Wholeness of Body).
    Heal {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        dice: String,
        #[serde(default)]
        per_level: i32,
    },
    /// Heals a creature it touches (itself too) from the resource's pool, as much as it lacks
    /// (Lay on Hands).
    HealPool,
    /// `per_level` × the level shared among the allies within `feet` (itself too), each up to half
    /// its hit points at most (Preserve Life).
    HealAllies { feet: u32, per_level: i32 },
    /// Another action this turn (Action Surge).
    ExtraAction,
    /// Rage: resistance to bludgeoning, piercing and slashing damage, the class's
    /// `rage_damage_bonus` on STR melee hits, advantage on STR checks and saves; up to ten
    /// minutes, over early after a turn without attacking (SRD 5.2.1; Persistent Rage: not early).
    Rage,
    /// `count` unarmed strikes on a foe within reach, after taking the Attack action (Flurry of
    /// Blows: 2, Martial Arts: 1).
    UnarmedStrikes { count: u32 },
    /// One melee weapon attack, only while raging; exhaustion when the rage ends (Frenzy).
    FrenzyAttack,
    /// Dash, Disengage, Dodge or Hide at the act's cost (Cunning Action, Step of the Wind,
    /// Patient Defense): `dash`, `disengage`, `dodge`, `hide`; several joined by commas are taken
    /// together (`disengage,dodge`).
    Basic { act: String },
    /// An ally within `feet` gets a die (the class number `number`: its sides) to add to its next
    /// attack roll or saving throw that would fail (Bardic Inspiration).
    GiveDie { feet: u32, number: String },
    /// The foes within `feet` (of the `types` when listed; `single`: one of them, chosen) save `save`
    /// against 8 + proficiency + `ability`'s modifier or get `condition` for `rounds` (0 = until it
    /// ends); `destroy`: undead up to Destroy Undead's challenge rating are destroyed instead (Turn
    /// Undead, Turn the Unholy, Intimidating Presence).
    AreaSave {
        feet: u32,
        save: Ability,
        ability: Ability,
        condition: Condition,
        rounds: u32,
        /// One round: whether it ends as the next turn of the one who did it begins ("until the start of your next turn"),
        /// when that turn is over, or on the target's own next turn.
        #[serde(default, skip_serializing_if = "crate::srd::conditions::LastsUntil::is_default")]
        until: crate::srd::conditions::LastsUntil,
        /// What more the failed save does: the save repeated each turn (Intimidating Presence), what ends it (Turn Undead:
        /// damage, or the cleric can't act any more), other conditions.
        #[serde(default, skip_serializing_if = "crate::srd::Aftermath::is_none")]
        after: Box<crate::srd::Aftermath>,
        /// At most as many foes as this ability's modifier, at least one: the nearest (Abjure Foes: Charisma). None: all.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        up_to: Option<Ability>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        types: Vec<String>,
        #[serde(default)]
        single: bool,
        #[serde(default)]
        destroy: bool,
    },
    /// Its weapon attacks add `ability`'s modifier (at least 1) for `rounds` (Sacred Weapon).
    WeaponBuff { ability: Ability, rounds: u32 },
    /// Advantage on its STR melee attacks this turn; attacks against it have advantage until its
    /// next turn (Reckless Attack).
    Reckless,
    /// Temporary hit points: `dice` + `per_level` × the level.
    TempHp {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        dice: String,
        #[serde(default)]
        per_level: i32,
    },
    /// A script function (arguments: the user's name and the target's tile x, y).
    Script { function: String },
    /// Wild Shape: the user takes the shape of a beast it knows (defeated, or seen on this map)
    /// of a challenge rating up to `max_cr`'s step for its class level (`(2, "1/4"), (4, "1/2"),
    /// (8, "1")`), without a flying speed below level `fly_from` and a swimming speed below
    /// `swim_from`, for `hours_per_level` × the level hours (at least 1). The user keeps its own
    /// hit points and gains temporary hit points equal to its class level (SRD 5.2.1). Used again
    /// in the shape (a bonus action), it leaves it.
    Shape {
        max_cr: Vec<(u32, String)>,
        #[serde(default)]
        fly_from: u32,
        #[serde(default)]
        swim_from: u32,
        #[serde(default)]
        hours_per_level: f32,
    },
    /// A dragonborn's Breath Weapon (SRD 5.2.1): `by_level` damage dice (by the user's level) of
    /// its draconic ancestry's damage type in a 15 ft cone, or with `line` a 30 ft line 5 ft wide;
    /// a DEX save against 8 + CON + proficiency halves it.
    Breath {
        by_level: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        line: bool,
    },
    /// Casts spell `spell` at slot level `level` without a slot (a lineage's spells, Magic
    /// Initiate's), with `ability` as its spellcasting ability (None: the class's; on a race's
    /// trait: the race's spellcasting choice).
    Spell {
        spell: String,
        #[serde(default)]
        level: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<Ability>,
    },
    /// A boon on the user for `rounds` rounds (Divine Sense: sensing celestials, fiends and undead).
    Boon { buff: crate::srd::conditions::Buff, rounds: u32 },
    /// Flexible Casting with points of resource `points` (sorcery points): `create` a spell slot
    /// (the lowest spent one it can pay: 2, 3, 5, 6, 7 points for levels 1-5), or turn its lowest
    /// slot into points (its level).
    FlexibleCasting { points: String, create: bool },
    /// Quickened Spell: for `cost` points of `points` the next spell of an action this turn is
    /// cast with the bonus action.
    Quicken { points: String, cost: i32 },
    /// Divine power aimed at a creature within `feet`: `dice` of the highest level reached + the
    /// modifier of `ability`, healing an ally (or itself) with `heal`, else damage of
    /// `damage_type` to a foe, halved by a successful `save` against 8 + proficiency + the
    /// modifier (Divine Spark; Quivering Palm's 10d12).
    Power {
        dice: Vec<(u32, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<Ability>,
        feet: u32,
        #[serde(default)]
        heal: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        save: Option<Ability>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// Advantage on the user's next attack roll of the turn; only when it hasn't moved this turn, and its speed is 0 until
    /// the turn ends (Steady Aim).
    SteadyAim,
    /// Picks a lock, or disarms a trap that was found, within 5 feet with thieves' tools: the check of one outside a fight
    /// (Fast Hands).
    Tools,
    /// Picks the pocket of a foe within 5 feet: a Dexterity (Sleight of Hand) check against its passive Perception, for its
    /// coins or one thing it carries (Fast Hands; 0.45).
    PickPocket,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Who a class action is used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActTarget {
    Myself,
    /// An ally (itself too when `myself`) within `tiles`.
    Ally { tiles: i32, myself: bool },
    /// A foe within `tiles`.
    Foe { tiles: i32 },
    /// A tile within `tiles` the user picks (Misty Step: where it steps to).
    Tile { tiles: i32 },
}

impl ActEffect {
    pub fn target(&self) -> ActTarget {
        match self {
            ActEffect::HealPool => ActTarget::Ally { tiles: 1, myself: true },
            ActEffect::GiveDie { feet, .. } => ActTarget::Ally { tiles: (*feet / 5).max(1) as i32, myself: false },
            ActEffect::UnarmedStrikes { .. } | ActEffect::FrenzyAttack | ActEffect::PickPocket => ActTarget::Foe { tiles: 1 },
            ActEffect::AreaSave { feet, single: true, .. } => ActTarget::Foe { tiles: (*feet / 5).max(1) as i32 },
            ActEffect::Breath { .. } => ActTarget::Foe { tiles: 6 },
            ActEffect::Spell { .. } => ActTarget::Foe { tiles: 24 },
            ActEffect::Power { feet, heal: true, .. } => ActTarget::Ally { tiles: (*feet / 5).max(1) as i32, myself: true },
            ActEffect::Power { feet, .. } => ActTarget::Foe { tiles: (*feet / 5).max(1) as i32 },
            ActEffect::Tools => ActTarget::Tile { tiles: 1 },
            _ => ActTarget::Myself,
        }
    }
}

/// A class action a character has (from [`FeatureEffect::Act`]) and the feature it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassAct {
    pub id: String,
    pub name: String,
    pub cost: ActCost,
    pub resource: String,
    pub effect: ActEffect,
    pub feature: String,
    /// Played on the one who uses it.
    pub anim: String,
    /// The uses of its resource it spends (at least 1).
    pub spend: u32,
    /// The resource a use of is spent when its own has none left ("" = none).
    pub instead: String,
    /// The level of the class it comes from (its `per_level` counts it; a race's or feat's: the
    /// character level).
    pub level: u32,
}

/// The SRD 5.2.1's fighting styles (the Fighting Style feats' effects).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FightingStyle {
    /// +2 to attack rolls with ranged weapons.
    Archery,
    /// +1 AC while wearing light, medium or heavy armor.
    Defense,
    /// A 1 or 2 on a damage die of a melee weapon held in two hands (two-handed or versatile)
    /// counts as a 3.
    GreatWeaponFighting,
    /// The off-hand's extra attack with a light weapon adds the ability modifier to its damage.
    TwoWeaponFighting,
}

/// The hero's (or a party member's) class.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct HeroClass {
    pub class: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subclass: String,
    /// Choices made: feature id -> what (expertise skills, an option's feature id, a feat with
    /// what was chosen with it: `feat:ability-score-improvement`, `ability:str`, `ability:con`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub picks: BTreeMap<String, Vec<String>>,
    /// The levels in this class of a class taken later (multiclassing: `CharacterState::more_classes`); 0 for the first class, whose levels are the
    /// character's others.
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u32,
}

/// The feature id under which a class taken later keeps its skill picks (`multiclass_skills`).
pub const MULTICLASS_SKILLS: &str = "multiclass-skills";

/// The SRD 5.2.1's Multiclass Spellcaster table: spell slots of levels 1 to 9 by the caster level
/// of several spellcasting classes added up (`ClassDef::caster_levels`; index 0 = level 1).
pub const MULTICLASS_SLOTS: [[u32; 9]; 20] = [
    [2, 0, 0, 0, 0, 0, 0, 0, 0],
    [3, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 2, 0, 0, 0, 0, 0, 0, 0],
    [4, 3, 0, 0, 0, 0, 0, 0, 0],
    [4, 3, 2, 0, 0, 0, 0, 0, 0],
    [4, 3, 3, 0, 0, 0, 0, 0, 0],
    [4, 3, 3, 1, 0, 0, 0, 0, 0],
    [4, 3, 3, 2, 0, 0, 0, 0, 0],
    [4, 3, 3, 3, 1, 0, 0, 0, 0],
    [4, 3, 3, 3, 2, 0, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 1],
    [4, 3, 3, 3, 3, 1, 1, 1, 1],
    [4, 3, 3, 3, 3, 2, 1, 1, 1],
    [4, 3, 3, 3, 3, 2, 2, 1, 1],
];

/// The spell slots of a caster level of the Multiclass Spellcaster table (0: none).
pub fn multiclass_slots(caster_level: u32) -> [u32; 9] {
    if caster_level == 0 {
        return [0; 9];
    }
    MULTICLASS_SLOTS[caster_level.min(20) as usize - 1]
}

impl ClassDef {
    /// The starting gold's average in copper pieces (`5d4x10` = 125 gp = 12500 cp; 0 = none or
    /// unreadable).
    pub fn starting_gold_cp(&self) -> u32 {
        let t = self.starting_gold.trim().to_ascii_lowercase();
        if t.is_empty() {
            return 0;
        }
        let (dice, times) = match t.split_once(['x', '*']) {
            Some((d, m)) => (d.trim(), m.trim().parse::<f32>().unwrap_or(1.0)),
            None => (t.as_str(), 1.0),
        };
        let avg = match dice.split_once('d') {
            Some((n, sides)) => {
                let n = if n.is_empty() { 1.0 } else { n.parse::<f32>().unwrap_or(0.0) };
                n * (sides.parse::<f32>().unwrap_or(0.0) + 1.0) / 2.0
            }
            None => dice.parse::<f32>().unwrap_or(0.0),
        };
        (avg * times * 100.0).round().max(0.0) as u32
    }

    /// The standard array placed by the class's ability order (`ability_order`; the rest in the
    /// usual order).
    pub fn standard_array(&self) -> crate::srd::Abilities {
        let mut order: Vec<Ability> = self.ability_order.iter().filter_map(|a| Ability::parse(a)).collect();
        for a in Ability::ALL {
            if !order.contains(&a) {
                order.push(a);
            }
        }
        let mut scores = [8; 6];
        for (k, a) in order.iter().take(6).enumerate() {
            let at = Ability::ALL.iter().position(|x| x == a).unwrap_or(0);
            scores[at] = [15, 14, 13, 12, 10, 8][k];
        }
        crate::srd::Abilities(scores)
    }

    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> ClassDef {
        ClassDef { id: id.into(), name: "New class".into(), hit_die: 8, subclass_level: 3, levels: (0..20).map(|_| ClassLevel::default()).collect(), ..Default::default() }
    }

    pub fn feature(&self, id: &str) -> Option<&ClassFeature> {
        self.features.iter().find(|f| f.id == id)
    }

    pub fn subclass(&self, id: &str) -> Option<&SubclassDef> {
        self.subclasses.iter().find(|s| s.id == id)
    }

    /// Whether `abilities` meet the class's multiclassing prerequisites (all of them, or one with
    /// `multiclass_any`; a class without any has none).
    pub fn multiclass_ok(&self, abilities: &crate::srd::Abilities) -> bool {
        let met = |(a, score): &(String, i32)| Ability::parse(a).is_none_or(|a| abilities.score(a) >= *score);
        if self.multiclass.is_empty() {
            true
        } else if self.multiclass_any {
            self.multiclass.iter().any(met)
        } else {
            self.multiclass.iter().all(met)
        }
    }

    /// The highest spell level the class alone gives slots of at `level` (0 = none).
    pub fn own_spell_level(&self, level: u32) -> u32 {
        (1..=9u32).rev().find(|l| self.number(level, &format!("spellcasting.spell_slots_level_{l}")) > 0).unwrap_or(0)
    }

    /// What `level` of the class counts toward the Multiclass Spellcaster table (SRD 5.2.1): all
    /// of a full caster's, half (rounded up) of a half caster's (paladin, ranger), none of Pact
    /// Magic's or a class without spellcasting.
    pub fn caster_levels(&self, level: u32) -> u32 {
        match &self.spellcasting {
            Some(sc) if sc.kind == CasterKind::Pact => 0,
            Some(sc) if sc.half => level.div_ceil(2),
            Some(_) => level,
            None => 0,
        }
    }

    /// A number of the class at `level` (`rage_count`), else 0.
    pub fn number(&self, level: u32, name: &str) -> i64 {
        self.levels.get(level.clamp(1, 20) as usize - 1).and_then(|l| l.numbers.get(name)).copied().unwrap_or(0)
    }

    /// The feature ids a character of `level` with subclass `subclass` has, in level order:
    /// the class's, the subclass's, and the options it picked (`picks`).
    pub fn feature_ids(&self, level: u32, subclass: &str, picks: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let mut out: Vec<(u32, String)> = Vec::new();
        for (k, l) in self.levels.iter().enumerate().take(level as usize) {
            out.extend(l.features.iter().map(|f| (k as u32 + 1, f.clone())));
        }
        if let Some(s) = self.subclass(subclass) {
            out.extend(s.levels.iter().filter(|(l, _)| *l <= level).flat_map(|(l, fs)| fs.iter().map(move |f| (*l, f.clone()))));
        }
        out.sort_by_key(|(l, _)| *l);
        let mut ids: Vec<String> = out.into_iter().map(|(_, f)| f).collect();
        // Chosen options (a fighting style) count as features of their own.
        let chosen: Vec<String> = ids.iter().filter_map(|f| picks.get(f)).flatten().filter(|p| self.feature(p).is_some()).cloned().collect();
        ids.extend(chosen);
        ids
    }

    /// How many spells it prepares at `level` by its table (`spellcasting.prepared_spells`; None =
    /// the class has no such number).
    pub fn prepared_at(&self, level: u32) -> Option<u32> {
        let n = self.number(level, "spellcasting.prepared_spells");
        (n > 0).then_some(n as u32)
    }

    /// Whether it prepares its spells (by its table or the old formula) rather than knowing them.
    pub fn prepares(&self) -> bool {
        match self.spellcasting.as_ref().map(|s| s.kind) {
            Some(CasterKind::Prepared | CasterKind::Spellbook) => true,
            Some(CasterKind::Pact) => self.levels.iter().any(|l| l.numbers.get("spellcasting.prepared_spells").is_some_and(|n| *n > 0)),
            _ => false,
        }
    }

    /// The cantrips and spells reaching `level` adds to what a caster knows: new cantrips when
    /// `cantrips_known` grows; spells when a known caster's `spells_known` grows, a wizard's 6 at
    /// level 1 and 2 a level (its spellbook); none for a preparing caster.
    pub fn spell_gains(&self, level: u32) -> (u32, u32) {
        let Some(sc) = &self.spellcasting else { return (0, 0) };
        let n = |l: u32, k: &str| if l == 0 { 0 } else { self.number(l, k).max(0) as u32 };
        let cantrips = n(level, "spellcasting.cantrips_known").saturating_sub(n(level - 1, "spellcasting.cantrips_known"));
        let spells = match sc.kind {
            CasterKind::Pact if self.prepares() => 0,
            CasterKind::Known | CasterKind::Pact => n(level, "spellcasting.spells_known").saturating_sub(n(level - 1, "spellcasting.spells_known")),
            CasterKind::Spellbook => {
                if level == 1 {
                    6
                } else {
                    2
                }
            }
            CasterKind::Prepared => 0,
        };
        (cantrips, spells)
    }

    /// Whether `level` brings a feat of `category` (Ability Score Improvement: General).
    pub fn feat_at(&self, level: u32, category: crate::feats::FeatCategory) -> bool {
        self.levels.get(level.clamp(1, 20) as usize - 1).is_some_and(|l| l.features.iter().any(|f| self.feature(f).is_some_and(|d| matches!(d.choice, Some(FeatureChoice::Feat { category: c, .. }) if c == category))))
    }

    /// Whether a character of `level` with subclass `subclass` has a feature that offers
    /// fighting style feats (a feat's prerequisite *Fighting Style Feature*).
    pub fn has_style_feature(&self, level: u32, subclass: &str) -> bool {
        self.feature_ids(level, subclass, &BTreeMap::new()).iter().any(|f| self.feature(f).is_some_and(|d| matches!(d.choice, Some(FeatureChoice::Feat { category: crate::feats::FeatCategory::FightingStyle, .. }))))
    }
}

/// What a character's class features add up to (the passive ones).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassTraits {
    /// Unarmored armor class formulas: (base, abilities, shield allowed).
    pub armor: Vec<(i32, Vec<Ability>, bool)>,
    pub speed_ft: u32,
    pub speed_unarmored_ft: u32,
    pub proficiencies: Vec<String>,
    /// Abilities with half proficiency on unproficient checks; `all_half` = every ability.
    pub half_prof: Vec<Ability>,
    pub all_half: bool,
    pub reliable: bool,
    /// Critical hits from (20 = only a 20).
    pub crit_from: u32,
    pub attacks: u32,
    pub brutal_dice: u32,
    pub styles: Vec<FightingStyle>,
    /// The feats it has taken (ids).
    pub feats: Vec<String>,
    /// Its proficiency bonus counts on initiative (Alert).
    pub initiative_prof: bool,
    /// Damage types its damage ignores resistance to.
    pub ignore_resistance: Vec<String>,
    pub evasion: bool,
    pub save_advantage: Vec<Ability>,
    pub initiative_advantage: bool,
    pub resistances: Vec<String>,
    pub immunities: Vec<String>,
    pub condition_immunities: Vec<String>,
    /// The conditions it can't get while it rages.
    pub rage_immunities: Vec<String>,
    /// Aura: (feet, saves get CHA, immunity).
    pub aura: Option<(u32, bool, String)>,
    pub ability_bonus: Vec<(Ability, i32, i32)>,
    pub hp_per_level: i32,
    pub martial_arts: bool,
    /// Skills (and tools) with expertise.
    pub expertise: Vec<String>,
    /// The feature ids it has.
    pub features: Vec<String>,
    /// Spells its features' choices gave (`FeatureChoice::Spells`): cantrips it knows, spells it
    /// always has prepared.
    pub spell_picks: Vec<String>,
    /// Its class level (several classes: the character level).
    pub level: u32,
    /// Its classes with their levels (class id, level), the first class first; empty without a class.
    pub classes: Vec<(String, u32)>,
    /// Resources (by id, the last definition of an id counts) and class actions.
    pub resources: Vec<FeatureEffect>,
    /// Where each of `resources` comes from: (class id, class level). A resource two classes give
    /// (Channel Divinity) is in both; it has the uses of the one that gives more.
    pub resource_from: Vec<(String, u32)>,
    pub acts: Vec<ClassAct>,
    /// The acting effects that aren't resources or actions (riders, reactions), in level order.
    pub riders: Vec<FeatureEffect>,
    /// The class level each of `riders` counts with (Divine Strike's dice by the cleric's level).
    pub rider_levels: Vec<u32>,
    /// Hit points of features by the levels of their class (Draconic Resilience: one a sorcerer
    /// level) when the character has several classes; `hp_per_level` is then the per-character-level
    /// part (feats, items).
    pub hp_extra: i32,
    /// Flat bonuses by what they add to (magic items).
    pub bonuses: Vec<(BonusTo, i32)>,
    /// Ability scores of at least (ability, score).
    pub ability_scores: Vec<(Ability, i32)>,
    /// Skills checked with advantage.
    pub check_advantage: Vec<String>,
    /// Darkvision in feet (0 = none).
    pub darkvision_ft: u32,
    /// Special senses in feet (blindsight, truesight…; 0 feet = as far as it sees).
    pub senses: Vec<(crate::srd::conditions::Sense, u32)>,
}

impl ClassTraits {
    /// The most uses of resource `id` (None = no such resource): `abilities` give the modifier,
    /// `class` the class definitions (the numbers by level of the class the resource comes from).
    pub fn resource_max<'a>(&self, class: impl Fn(&str) -> Option<&'a ClassDef>, id: &str, abilities: &crate::srd::Abilities) -> Option<i32> {
        self.resources
            .iter()
            .enumerate()
            .filter_map(|(k, r)| match r {
                FeatureEffect::Resource { id: rid, count, number, ability, per_level, proficiency, .. } if rid == id => {
                    let (from, level) = self.resource_from.get(k).map_or(("", self.level), |(c, l)| (c.as_str(), *l));
                    let n = if number.is_empty() { 0 } else { class(from).map_or(0, |c| c.number(level, number) as i32) };
                    let prof = if *proficiency { crate::srd::abilities::proficiency_bonus(self.level) } else { 0 };
                    Some(count + n + ability.map_or(0, |a| abilities.modifier(a).max(1)) + per_level * level as i32 + prof)
                }
                _ => None,
            })
            .max()
    }

    /// The first rider matching `f`, with the class level it counts with.
    pub fn rider_at<T>(&self, f: impl Fn(&FeatureEffect) -> Option<T>) -> Option<(T, u32)> {
        self.riders.iter().enumerate().find_map(|(k, r)| f(r).map(|x| (x, self.rider_levels.get(k).copied().unwrap_or(self.level))))
    }

    /// When resource `id` comes back.
    pub fn recharge(&self, id: &str) -> Recharge {
        self.resources.iter().find_map(|r| if let FeatureEffect::Resource { id: rid, recharge, .. } = r { (rid == id).then_some(*recharge) } else { None }).unwrap_or_default()
    }

    /// The resource ids it has.
    pub fn resource_ids(&self) -> Vec<String> {
        self.resources.iter().filter_map(|r| if let FeatureEffect::Resource { id, .. } = r { Some(id.clone()) } else { None }).collect()
    }

    /// The first rider matching `f`.
    pub fn rider<T>(&self, f: impl Fn(&FeatureEffect) -> Option<T>) -> Option<T> {
        self.riders.iter().find_map(f)
    }

    /// Its Weapon Mastery: (kinds of weapons, melee only, changes after a long rest: 0 = all), the
    /// feature giving the most kinds; None without one.
    pub fn mastery(&self) -> Option<(u32, bool, u32)> {
        self.riders.iter().filter_map(|r| if let FeatureEffect::WeaponMastery { kinds, melee, changes } = r { Some((*kinds, *melee, *changes)) } else { None }).max_by_key(|m| m.0)
    }

    /// Traits of a character without class features (only crits on a 20, one attack).
    pub fn plain() -> ClassTraits {
        ClassTraits { crit_from: 20, attacks: 1, ..Default::default() }
    }

    /// The sum of bonuses to `to`.
    pub fn bonus(&self, to: BonusTo) -> i32 {
        self.bonuses.iter().filter(|b| b.0 == to).map(|b| b.1).sum()
    }

    /// Adds effects (a feature's, a magic item's): `c` = the class (numbers by level), `feature`
    /// = where class actions come from.
    pub fn add_effects(&mut self, effects: &[FeatureEffect], c: Option<&ClassDef>, feature: &str) {
        let t = self;
        let level = t.level;
        for e in effects {
            match e {
                FeatureEffect::ArmorClass { base, abilities, shield } => t.armor.push((*base, abilities.clone(), *shield)),
                FeatureEffect::Speed { feet, unarmored: false } => t.speed_ft += feet,
                FeatureEffect::Speed { feet, unarmored: true } => {
                    // (0 = the class's `unarmored_movement` number at the level: the monk's.)
                    let ft = if *feet == 0 { c.map_or(0, |c| c.number(level, "unarmored_movement") as u32) } else { *feet };
                    t.speed_unarmored_ft = t.speed_unarmored_ft.max(ft);
                }
                FeatureEffect::Proficient { what } => t.proficiencies.push(what.clone()),
                FeatureEffect::HalfProficiency { abilities } if abilities.is_empty() => t.all_half = true,
                FeatureEffect::HalfProficiency { abilities } => t.half_prof.extend(abilities.iter().copied()),
                FeatureEffect::ReliableTalent => t.reliable = true,
                FeatureEffect::CritRange { from } => t.crit_from = t.crit_from.min(*from),
                FeatureEffect::ExtraAttacks { attacks } => t.attacks = t.attacks.max(*attacks),
                FeatureEffect::BrutalCritical { dice } => t.brutal_dice = t.brutal_dice.max(*dice),
                FeatureEffect::FightingStyle { style } => t.styles.push(*style),
                FeatureEffect::Evasion => t.evasion = true,
                FeatureEffect::SaveAdvantage { ability } => t.save_advantage.push(*ability),
                FeatureEffect::InitiativeAdvantage => t.initiative_advantage = true,
                FeatureEffect::Resistance { types } => t.resistances.extend(types.iter().cloned()),
                FeatureEffect::ConditionImmunity { conditions, raging } => if *raging { &mut t.rage_immunities } else { &mut t.condition_immunities }.extend(conditions.iter().cloned()),
                FeatureEffect::Aura { feet, save_bonus, immunity } => {
                    let (f0, s0, i0) = t.aura.clone().unwrap_or((0, false, String::new()));
                    t.aura = Some((f0.max(*feet), s0 || *save_bonus, if immunity.is_empty() { i0 } else { immunity.clone() }));
                }
                FeatureEffect::AbilityBonus { ability, amount, max } => t.ability_bonus.push((*ability, *amount, *max)),
                FeatureEffect::HpPerLevel { hp } => t.hp_per_level += hp,
                FeatureEffect::MartialArts => t.martial_arts = true,
                FeatureEffect::Immunity { types } => t.immunities.extend(types.iter().cloned()),
                FeatureEffect::Resource { id: rid, .. } => {
                    while let Some(k) = t.resources.iter().position(|r| matches!(r, FeatureEffect::Resource { id: x, .. } if x == rid)) {
                        t.resources.remove(k);
                        if k < t.resource_from.len() {
                            t.resource_from.remove(k);
                        }
                    }
                    t.resources.push(e.clone());
                    t.resource_from.push((c.map_or(String::new(), |c| c.id.clone()), level));
                }
                FeatureEffect::Act { id: aid, name, cost, resource, effect, anim, spend, instead } => {
                    t.acts.retain(|a| a.id != *aid);
                    t.acts.push(ClassAct { id: aid.clone(), name: name.clone(), cost: *cost, resource: resource.clone(), effect: effect.clone(), feature: feature.to_string(), anim: anim.clone(), spend: (*spend).max(1), instead: instead.clone(), level });
                }
                FeatureEffect::Bonus { to, amount } => t.bonuses.push((*to, *amount)),
                FeatureEffect::AbilityScore { ability, score } => t.ability_scores.push((*ability, *score)),
                FeatureEffect::CheckAdvantage { skill } => t.check_advantage.push(skill.clone()),
                FeatureEffect::Darkvision { feet } => t.darkvision_ft = t.darkvision_ft.max(*feet),
                FeatureEffect::Sense { sense, feet } => t.senses.push((*sense, *feet)),
                FeatureEffect::InitiativeProficiency => t.initiative_prof = true,
                FeatureEffect::IgnoreResistance { types } => t.ignore_resistance.extend(types.iter().cloned()),
                // (The count of the class's table at the level.)
                FeatureEffect::WeaponMastery { kinds: 0, melee, changes } => {
                    let count = c.map_or(0, |c| c.number(level, "weapon_mastery").max(0) as u32);
                    t.riders.push(FeatureEffect::WeaponMastery { kinds: count, melee: *melee, changes: *changes });
                    t.rider_levels.push(level);
                }
                other => {
                    t.riders.push(other.clone());
                    t.rider_levels.push(level);
                }
            }
        }
    }

    /// The passive effects of a character of `level` in class `c`.
    pub fn of(c: &ClassDef, level: u32, hc: &HeroClass) -> ClassTraits {
        let mut t = ClassTraits { level, classes: vec![(c.id.clone(), level)], ..ClassTraits::plain() };
        t.features = c.feature_ids(level, &hc.subclass, &hc.picks);
        for id in &t.features.clone() {
            let Some(f) = c.feature(id) else { continue };
            match f.choice {
                Some(FeatureChoice::Expertise { .. }) => t.expertise.extend(hc.picks.get(id).cloned().unwrap_or_default()),
                Some(FeatureChoice::Skills { .. }) => t.proficiencies.extend(hc.picks.get(id).cloned().unwrap_or_default()),
                Some(FeatureChoice::Spells { .. }) => t.spell_picks.extend(hc.picks.get(id).cloned().unwrap_or_default()),
                _ => {}
            }
            t.add_effects(&f.effects, Some(c), id);
        }
        // (A class taken later: the skills it gave.)
        t.proficiencies.extend(hc.picks.get(MULTICLASS_SKILLS).cloned().unwrap_or_default());
        t
    }

    /// The passive effects of a character of several classes (the first class first, each with
    /// its level), by the SRD 5.2.1's multiclassing: each class's features by its own level, the
    /// level the character level; what doesn't add up doesn't: Extra Attack (the most attacks),
    /// a resource two classes give (Channel Divinity: the uses of the one that gives more), the
    /// armor class formulas (the best one counts, one at a time).
    pub fn of_classes(list: &[(&ClassDef, u32, &HeroClass)]) -> ClassTraits {
        let Some(((c, level, hc), rest)) = list.split_first() else { return ClassTraits::plain() };
        let mut t = ClassTraits::of(c, *level, hc);
        if rest.is_empty() {
            return t;
        }
        t.hp_extra = t.hp_per_level * *level as i32;
        t.hp_per_level = 0;
        for (c, level, hc) in rest {
            t.merge(ClassTraits::of(c, *level, hc));
        }
        t.level = list.iter().map(|x| x.1).sum();
        t
    }

    /// Adds another class's traits (`of_classes`).
    fn merge(&mut self, o: ClassTraits) {
        let t = self;
        t.armor.extend(o.armor);
        t.speed_ft += o.speed_ft;
        t.speed_unarmored_ft = t.speed_unarmored_ft.max(o.speed_unarmored_ft);
        t.proficiencies.extend(o.proficiencies);
        t.half_prof.extend(o.half_prof);
        t.all_half |= o.all_half;
        t.reliable |= o.reliable;
        t.crit_from = t.crit_from.min(o.crit_from);
        // (Extra Attack from two classes doesn't stack.)
        t.attacks = t.attacks.max(o.attacks);
        t.brutal_dice = t.brutal_dice.max(o.brutal_dice);
        t.styles.extend(o.styles);
        t.feats.extend(o.feats);
        t.initiative_prof |= o.initiative_prof;
        t.ignore_resistance.extend(o.ignore_resistance);
        t.evasion |= o.evasion;
        t.save_advantage.extend(o.save_advantage);
        t.initiative_advantage |= o.initiative_advantage;
        t.resistances.extend(o.resistances);
        t.immunities.extend(o.immunities);
        t.condition_immunities.extend(o.condition_immunities);
        t.rage_immunities.extend(o.rage_immunities);
        if let Some((f, s, i)) = o.aura {
            let (f0, s0, i0) = t.aura.clone().unwrap_or((0, false, String::new()));
            t.aura = Some((f0.max(f), s0 || s, if i.is_empty() { i0 } else { i }));
        }
        t.ability_bonus.extend(o.ability_bonus);
        t.hp_extra += o.hp_per_level * o.level as i32;
        t.martial_arts |= o.martial_arts;
        t.expertise.extend(o.expertise);
        t.features.extend(o.features);
        t.spell_picks.extend(o.spell_picks);
        t.classes.extend(o.classes);
        t.resources.extend(o.resources);
        t.resource_from.extend(o.resource_from);
        // (An action both classes have: the first class's.)
        for a in o.acts {
            if !t.acts.iter().any(|x| x.id == a.id) {
                t.acts.push(a);
            }
        }
        t.riders.extend(o.riders);
        t.rider_levels.extend(o.rider_levels);
        t.bonuses.extend(o.bonuses);
        t.ability_scores.extend(o.ability_scores);
        t.check_advantage.extend(o.check_advantage);
        t.darkvision_ft = t.darkvision_ft.max(o.darkvision_ft);
        t.senses.extend(o.senses);
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn starting_gold_and_the_standard_array_follow_the_class() {
        let mut c = ClassDef { starting_gold: "5d4x10".into(), ability_order: vec!["int".into(), "con".into(), "dex".into()], ..Default::default() };
        assert_eq!(c.starting_gold_cp(), 12500);
        c.starting_gold = "5d4".into();
        assert_eq!(c.starting_gold_cp(), 1250);
        c.starting_gold = "2d4 x 10".into();
        assert_eq!(c.starting_gold_cp(), 5000);
        c.starting_gold = String::new();
        assert_eq!(c.starting_gold_cp(), 0);
        // INT 15, CON 14, DEX 13, then STR, WIS, CHA in the usual order.
        assert_eq!(c.standard_array().0, [12, 13, 14, 15, 10, 8]);
        // Old classes (no order) keep the array as it is.
        assert_eq!(ClassDef::default().standard_array().0, crate::srd::Abilities::STANDARD.0);
    }
    use super::*;

    #[test]
    fn item_effects_add_to_the_traits() {
        let mut t = ClassTraits::plain();
        t.add_effects(
            &[
                FeatureEffect::Bonus { to: BonusTo::Ac, amount: 1 },
                FeatureEffect::Bonus { to: BonusTo::Saves, amount: 1 },
                FeatureEffect::Bonus { to: BonusTo::Ac, amount: 2 },
                FeatureEffect::AbilityScore { ability: Ability::Str, score: 21 },
                FeatureEffect::CheckAdvantage { skill: "stealth".into() },
                FeatureEffect::Darkvision { feet: 60 },
                FeatureEffect::Resistance { types: vec!["fire".into()] },
            ],
            None,
            "",
        );
        assert_eq!((t.bonus(BonusTo::Ac), t.bonus(BonusTo::Saves), t.bonus(BonusTo::Attack)), (3, 1, 0));
        assert_eq!((t.ability_scores.clone(), t.check_advantage.clone(), t.darkvision_ft), (vec![(Ability::Str, 21)], vec!["stealth".to_string()], 60));
        assert_eq!((t.resistances.clone(), t.crit_from, t.attacks), (vec!["fire".to_string()], 20, 1));
    }

    fn fighter() -> ClassDef {
        let mut c = ClassDef::fresh("fighter");
        c.hit_die = 10;
        c.levels[0].features = vec!["fighting-style".into(), "second-wind".into()];
        c.levels[2].features = vec!["martial-archetype".into()];
        c.levels[3].features = vec!["asi-1".into()];
        c.levels[4].features = vec!["extra-attack".into()];
        c.features = vec![
            ClassFeature { id: "fighting-style".into(), name: "Fighting Style".into(), level: 1, choice: Some(FeatureChoice::Options { choose: 1, options: vec!["style-defense".into(), "style-archery".into()] }), ..Default::default() },
            ClassFeature { id: "style-defense".into(), name: "Defense".into(), effects: vec![FeatureEffect::FightingStyle { style: FightingStyle::Defense }], ..Default::default() },
            ClassFeature { id: "style-archery".into(), name: "Archery".into(), effects: vec![FeatureEffect::FightingStyle { style: FightingStyle::Archery }], ..Default::default() },
            ClassFeature { id: "asi-1".into(), level: 4, choice: Some(FeatureChoice::Feat { category: crate::feats::FeatCategory::General, any: true }), ..Default::default() },
            ClassFeature { id: "extra-attack".into(), level: 5, effects: vec![FeatureEffect::ExtraAttacks { attacks: 2 }], ..Default::default() },
            ClassFeature { id: "improved-critical".into(), level: 3, effects: vec![FeatureEffect::CritRange { from: 19 }], ..Default::default() },
        ];
        c.subclasses = vec![SubclassDef { id: "champion".into(), name: "Champion".into(), levels: vec![(3, vec!["improved-critical".into()])], ..Default::default() }];
        c
    }

    #[test]
    fn features_and_their_effects_add_up_by_level() {
        let c = fighter();
        let picks: BTreeMap<String, Vec<String>> = [("fighting-style".to_string(), vec!["style-archery".to_string()])].into();
        let hc = HeroClass { class: "fighter".into(), subclass: "champion".into(), picks, ..Default::default() };
        let t1 = ClassTraits::of(&c, 1, &hc);
        assert_eq!((t1.attacks, t1.crit_from, t1.styles.clone()), (1, 20, vec![FightingStyle::Archery]));
        let t5 = ClassTraits::of(&c, 5, &hc);
        assert_eq!((t5.attacks, t5.crit_from), (2, 19));
        assert!(t5.features.contains(&"improved-critical".to_string()) && !t5.features.contains(&"style-defense".to_string()));
        assert!(c.feat_at(4, crate::feats::FeatCategory::General) && !c.feat_at(5, crate::feats::FeatCategory::General));
        // The files keep what was set.
        let back: ClassDef = ron::from_str(&ron::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn acting_features_collect_resources_actions_and_riders() {
        let mut c = ClassDef::fresh("bard");
        c.levels[0].features = vec!["inspiration".into()];
        c.levels[4].features = vec!["font".into(), "strike".into()];
        c.levels[2].numbers.insert("die".into(), 6);
        let pool = |recharge| FeatureEffect::Resource { id: "insp".into(), count: 0, number: String::new(), ability: Some(Ability::Cha), per_level: 0, recharge, proficiency: false };
        c.features = vec![
            ClassFeature { id: "inspiration".into(), level: 1, effects: vec![pool(Recharge::LongRest), FeatureEffect::Act { id: "insp".into(), name: "Inspire".into(), cost: ActCost::Bonus, resource: "insp".into(), effect: ActEffect::GiveDie { feet: 60, number: "die".into() }, anim: String::new(), spend: 0, instead: String::new() }], ..Default::default() },
            // (Font of Inspiration: the same resource back after a short rest.)
            ClassFeature { id: "font".into(), level: 5, effects: vec![pool(Recharge::ShortRest)], ..Default::default() },
            ClassFeature { id: "strike".into(), level: 5, effects: vec![FeatureEffect::ExtraDamage { dice: vec![(5, "1d8".into()), (14, "2d8".into())], damage_type: None, hurt_target: true, reckless: false }], ..Default::default() },
        ];
        let hc = HeroClass { class: "bard".into(), ..Default::default() };
        let mut a = crate::srd::Abilities::default();
        let t1 = ClassTraits::of(&c, 1, &hc);
        assert_eq!((t1.acts.len(), t1.recharge("insp"), t1.resource_max(|_| Some(&c), "insp", &a)), (1, Recharge::LongRest, Some(1)), "at least 1 from a low CHA");
        assert_eq!(t1.acts[0].effect.target(), ActTarget::Ally { tiles: 12, myself: false });
        a.set(Ability::Cha, 16);
        let t5 = ClassTraits::of(&c, 5, &hc);
        assert_eq!((t5.resources.len(), t5.recharge("insp"), t5.resource_max(|_| Some(&c), "insp", &a)), (1, Recharge::ShortRest, Some(3)));
        assert_eq!(t5.riders.len(), 1);
        assert_eq!(t5.resource_max(|_| Some(&c), "ki", &a), None);
        // A pool by level (Lay on Hands: 5 per level).
        let loh = ClassTraits { level: 4, resources: vec![FeatureEffect::Resource { id: "loh".into(), count: 0, number: String::new(), ability: None, per_level: 5, recharge: Recharge::LongRest, proficiency: false }], ..Default::default() };
        assert_eq!(loh.resource_max(|_| Some(&c), "loh", &a), Some(20));
        let back: ClassDef = ron::from_str(&ron::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn casters_gain_cantrips_and_spells_by_level() {
        let mut c = ClassDef::fresh("wizard");
        c.spellcasting = Some(Spellcasting { ability: Ability::Int, kind: CasterKind::Spellbook, half: false, ritual: true, swap: PrepareSwap::LongRest });
        for (l, n) in [(1, 3), (4, 4), (10, 5)] {
            for k in l..=20 {
                c.levels[k - 1].numbers.insert("spellcasting.cantrips_known".into(), n);
            }
        }
        assert_eq!((c.spell_gains(1), c.spell_gains(2), c.spell_gains(4)), ((3, 6), (0, 2), (1, 2)));
        // A known caster: the growth of spells_known; a preparing one learns no spells.
        c.spellcasting.as_mut().unwrap().kind = CasterKind::Known;
        c.levels[0].numbers.insert("spellcasting.spells_known".into(), 4);
        c.levels[1].numbers.insert("spellcasting.spells_known".into(), 5);
        assert_eq!((c.spell_gains(1), c.spell_gains(2)), ((3, 4), (0, 1)));
        c.spellcasting.as_mut().unwrap().kind = CasterKind::Prepared;
        assert_eq!(c.spell_gains(2), (0, 0));
        assert_eq!(ClassDef::fresh("fighter").spell_gains(1), (0, 0));
    }

    #[test]
    fn prepared_spells_come_from_the_table_and_change_by_the_class() {
        let mut c = ClassDef::fresh("warlock");
        c.spellcasting = Some(Spellcasting { ability: Ability::Cha, kind: CasterKind::Pact, half: false, ritual: false, swap: PrepareSwap::OneAtLevelUp });
        // A Pact caster without a number knows its spells; with the table's number it prepares them.
        assert!(!c.prepares() && c.prepared_at(1).is_none());
        for (l, n) in [(1u32, 2), (2, 3), (3, 4)] {
            c.levels[l as usize - 1].numbers.insert("spellcasting.prepared_spells".into(), n);
        }
        assert!(c.prepares());
        assert_eq!((c.prepared_at(1), c.prepared_at(3)), (Some(2), Some(4)));
        assert_eq!(c.spell_gains(2), (0, 0), "a preparing caster learns no spells");
        // The changes of prepared spells: any after a long rest, one after it, one at a level-up.
        assert_eq!((PrepareSwap::LongRest.after_long_rest(), PrepareSwap::LongRest.at_level_up()), (Some(ANY_SWAPS), 0));
        assert_eq!((PrepareSwap::OneAfterLongRest.after_long_rest(), PrepareSwap::OneAfterLongRest.at_level_up()), (Some(1), 0));
        assert_eq!((PrepareSwap::OneAtLevelUp.after_long_rest(), PrepareSwap::OneAtLevelUp.at_level_up()), (None, 1));
        // Old files without `swap` change any after a long rest.
        let sc: Spellcasting = ron::from_str("(ability: Wis, kind: Prepared)").unwrap();
        assert_eq!(sc.swap, PrepareSwap::LongRest);
    }

    #[test]
    fn new_feature_fields_keep_in_files() {
        let mut c = ClassDef::fresh("warlock");
        c.features = vec![
            ClassFeature { id: "pact-of-the-blade".into(), level: 1, ..Default::default() },
            ClassFeature { id: "thirsting-blade".into(), level: 5, requires: vec!["pact-of-the-blade".into()], ..Default::default() },
        ];
        let blade = c.feature("thirsting-blade").unwrap();
        assert_eq!((blade.level, blade.requires.clone()), (5, vec!["pact-of-the-blade".to_string()]));
        let back: ClassDef = ron::from_str(&ron::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        // A rage comes back one use a short rest; the Frenzy die only with Reckless Attack.
        let r: Recharge = ron::from_str("OneOnShortRest").unwrap();
        assert_eq!(r, Recharge::OneOnShortRest);
        let e: FeatureEffect = ron::from_str("ExtraDamage(dice: [(3, \"2d6\")], reckless: true)").unwrap();
        assert!(matches!(e, FeatureEffect::ExtraDamage { reckless: true, .. }));
    }

    #[test]
    fn multiclassing_counts_each_class_by_its_level() {
        // Prerequisites: all of them, or one with `multiclass_any` (the fighter's STR or DEX).
        let mut f = fighter();
        f.multiclass = vec![("str".into(), 13), ("dex".into(), 13)];
        let a = crate::srd::Abilities([8, 14, 12, 13, 10, 10]);
        assert!(!f.multiclass_ok(&a));
        f.multiclass_any = true;
        assert!(f.multiclass_ok(&a));
        let mut w = ClassDef::fresh("wizard");
        w.multiclass = vec![("int".into(), 13)];
        assert!(w.multiclass_ok(&a) && !w.multiclass_ok(&crate::srd::Abilities([8, 14, 12, 12, 10, 10])));
        // Extra Attack from two classes doesn't stack; each class's features by its own level.
        let mut r = fighter();
        r.id = "ranger".into();
        let (hf, hr) = (HeroClass { class: "fighter".into(), ..Default::default() }, HeroClass { class: "ranger".into(), level: 5, ..Default::default() });
        let t = ClassTraits::of_classes(&[(&f, 5, &hf), (&r, 5, &hr)]);
        assert_eq!((t.attacks, t.level, t.classes.clone()), (2, 10, vec![("fighter".to_string(), 5), ("ranger".to_string(), 5)]));
        let t = ClassTraits::of_classes(&[(&f, 4, &hf), (&r, 2, &hr)]);
        assert_eq!(t.attacks, 1, "neither class reached level 5");
        // A resource two classes give: the uses of the one that gives more, by its own level.
        let mut cleric = ClassDef::fresh("cleric");
        let mut paladin = ClassDef::fresh("paladin");
        for (c, from, n) in [(&mut cleric, 2usize, 2i64), (&mut paladin, 3, 2)] {
            c.levels[from - 1].features = vec!["cd".into()];
            for l in from..=20 {
                c.levels[l - 1].numbers.insert("channel_divinity".into(), n + (l as i64 >= 6) as i64);
            }
            c.features = vec![ClassFeature { id: "cd".into(), level: from as u32, effects: vec![FeatureEffect::Resource { id: "channel-divinity".into(), count: 0, number: "channel_divinity".into(), ability: None, per_level: 0, recharge: Recharge::OneOnShortRest, proficiency: false }], ..Default::default() }];
        }
        let (hc, hp) = (HeroClass { class: "cleric".into(), ..Default::default() }, HeroClass { class: "paladin".into(), level: 3, ..Default::default() });
        let t = ClassTraits::of_classes(&[(&cleric, 6, &hc), (&paladin, 3, &hp)]);
        let db = |id: &str| [&cleric, &paladin].into_iter().find(|c| c.id == id);
        assert_eq!(t.resource_max(db, "channel-divinity", &Default::default()), Some(3), "not 3 + 2");
        // The Multiclass Spellcaster table: full casters whole, paladins and rangers half (rounded up).
        let caster = |half: bool, kind: CasterKind| Some(Spellcasting { ability: Ability::Wis, kind, half, ritual: false, swap: PrepareSwap::LongRest });
        cleric.spellcasting = caster(false, CasterKind::Prepared);
        paladin.spellcasting = caster(true, CasterKind::Prepared);
        let mut warlock = ClassDef::fresh("warlock");
        warlock.spellcasting = caster(false, CasterKind::Pact);
        assert_eq!((cleric.caster_levels(3), paladin.caster_levels(3), warlock.caster_levels(5), fighter().caster_levels(5)), (3, 2, 0, 0));
        // Cleric 3 / wizard 2: level 5; paladin 3 / sorcerer 2: level 4.
        assert_eq!(multiclass_slots(3 + 2), [4, 3, 2, 0, 0, 0, 0, 0, 0]);
        assert_eq!(multiclass_slots(paladin.caster_levels(3) + 2), [4, 3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!((multiclass_slots(0), multiclass_slots(20)[8], multiclass_slots(25)), ([0; 9], 1, MULTICLASS_SLOTS[19]));
        // Classes keep their new fields in files.
        let back: ClassDef = ron::from_str(&ron::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
    }

    #[test]
    fn passive_features_of_other_classes() {
        // A barbarian: unarmored defense 10 + DEX + CON (shield allowed), resistance while raging
        // comes with PR 2; a monk's martial arts and unarmored movement by level.
        let mut c = ClassDef::fresh("barbarian");
        c.levels[0].features = vec!["unarmored-defense".into()];
        c.levels[1].features = vec!["danger-sense".into()];
        c.levels[4].features = vec!["fast-movement".into()];
        c.levels[19].features = vec!["primal-champion".into()];
        c.features = vec![
            ClassFeature { id: "unarmored-defense".into(), level: 1, effects: vec![FeatureEffect::ArmorClass { base: 10, abilities: vec![Ability::Dex, Ability::Con], shield: true }], ..Default::default() },
            ClassFeature { id: "danger-sense".into(), level: 2, effects: vec![FeatureEffect::SaveAdvantage { ability: Ability::Dex }], ..Default::default() },
            ClassFeature { id: "fast-movement".into(), level: 5, effects: vec![FeatureEffect::Speed { feet: 10, unarmored: false }], ..Default::default() },
            ClassFeature { id: "primal-champion".into(), level: 20, effects: vec![FeatureEffect::AbilityBonus { ability: Ability::Str, amount: 4, max: 24 }], ..Default::default() },
        ];
        let hc = HeroClass { class: "barbarian".into(), ..Default::default() };
        let t1 = ClassTraits::of(&c, 1, &hc);
        assert_eq!(t1.armor, vec![(10, vec![Ability::Dex, Ability::Con], true)]);
        assert!(t1.save_advantage.is_empty() && t1.speed_ft == 0);
        let t5 = ClassTraits::of(&c, 5, &hc);
        assert_eq!((t5.save_advantage.clone(), t5.speed_ft), (vec![Ability::Dex], 10));
        assert!(t5.ability_bonus.is_empty());
        assert_eq!(ClassTraits::of(&c, 20, &hc).ability_bonus, vec![(Ability::Str, 4, 24)]);
        // Old defs files without the new fields load with their defaults.
        let old: ClassDef = ron::from_str("(id: \"x\", name: \"X\")").unwrap();
        assert_eq!((old.hit_die, old.levels.len()), (ClassDef::default().hit_die, ClassDef::default().levels.len()));
    }
}
