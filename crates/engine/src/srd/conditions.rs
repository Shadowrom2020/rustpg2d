//! The SRD's conditions (blinded, poisoned, prone… and exhaustion with its six levels) on the
//! hero and on characters, with their rules, and ongoing damage or healing per round (6 seconds).
//! They replaced the status effects of 0.27 (poison per second, haste, strength…). Weapons and
//! touches apply them, so do the *Apply condition* / *Remove condition* actions and scripts. The
//! hero's are in the save game (`CharacterState::effects`); the runtime part is `runtime/effects.rs`.

use serde::{Deserialize, Serialize};

use super::damage::DamageType;

/// Seconds of a round: ongoing damage and healing come once per round.
pub const ROUND: f32 = 6.0;

/// When something that lasts one round ends (the SRD's "until the start of your next turn", "until the end of its next
/// turn"): whose turn ends it, and whether as that turn begins or once it is over. Of several rounds (a minute: 10) it only
/// says whose turns are counted: they end as the turn after the last one begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LastsUntil {
    /// Until the end of the next turn of the one who did it (Color Spray, Guiding Bolt, a mummy's glare).
    #[default]
    SourceEnd,
    /// Until the start of the next turn of the one who did it (Shield, Ray of Frost, Stunning Strike).
    SourceStart,
    /// Until the end of the next turn of the one it was done to (a ghoul's claw).
    TargetEnd,
    /// Until the start of the next turn of the one it was done to.
    TargetStart,
}

/// What lasts until the end of somebody's next turn: a round, and the half that is left over in that turn, whose end drops it.
pub const THROUGH_NEXT_TURN: f32 = ROUND * 1.5;

impl LastsUntil {
    pub fn is_default(&self) -> bool {
        *self == LastsUntil::default()
    }

    /// The seconds `rounds` last (0 counts as 1: an instantaneous spell's effect), counted when the turns of
    /// [`LastsUntil::on_target`] begin (`Game::rounds_run`).
    pub fn secs(self, rounds: u32) -> f32 {
        if rounds <= 1 && matches!(self, LastsUntil::SourceEnd | LastsUntil::TargetEnd) { THROUGH_NEXT_TURN } else { rounds.max(1) as f32 * ROUND }
    }

    /// Whether the turns of whoever has it are counted, not those of the one who did it.
    pub fn on_target(self) -> bool {
        matches!(self, LastsUntil::TargetStart | LastsUntil::TargetEnd)
    }
}

/// Whether what somebody laid on a creature also ends with that one: a cleric's Turn Undead when the cleric can't act any
/// more, an aboleth's domination when it dies. A spell held by concentration ends with the concentration anyway.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LastsWhile {
    /// It goes on without the one who did it (a poison, a web).
    #[default]
    Always,
    /// Until the one who did it is defeated.
    Alive,
    /// Until the one who did it is defeated or incapacitated.
    Able,
    /// Until its bearer ends a turn with the one who did it out of its line of sight (a nalfeshnee's Horror Nimbus), or that one is defeated.
    Seen,
}

impl LastsWhile {
    pub fn is_default(&self) -> bool {
        *self == LastsWhile::default()
    }
}

/// The SRD's conditions. `Any` stands for "every condition" in *Has condition* / *Remove
/// condition*, and for a name that is none of them (read as such and said: its `Deserialize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Condition {
    Blinded,
    Charmed,
    Deafened,
    Frightened,
    Grappled,
    Incapacitated,
    Invisible,
    Paralyzed,
    Petrified,
    Poisoned,
    Prone,
    Restrained,
    Stunned,
    Unconscious,
    /// Levels 1 to 6 ([`ActiveCondition::level`]).
    Exhaustion,
    Any,
}

/// Reads the variant's name. One that is none of the SRD's reads as `Any` (what holds it still loads), and is said once: an
/// effect that names it does nothing, a condition or a cure that names it means every one.
impl<'de> Deserialize<'de> for Condition {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Condition, D::Error> {
        struct Name;
        impl<'de> serde::de::DeserializeSeed<'de> for Name {
            type Value = Condition;
            fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Condition, D::Error> {
                d.deserialize_identifier(self)
            }
        }
        impl serde::de::Visitor<'_> for Name {
            type Value = Condition;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a condition's name (Poisoned, Prone…)")
            }
            fn visit_str<E: serde::de::Error>(self, name: &str) -> Result<Condition, E> {
                Ok(Condition::named(name).unwrap_or_else(|| {
                    say_unknown(name);
                    Condition::Any
                }))
            }
        }
        struct Variant;
        impl<'de> serde::de::Visitor<'de> for Variant {
            type Value = Condition;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a condition")
            }
            fn visit_enum<A: serde::de::EnumAccess<'de>>(self, a: A) -> Result<Condition, A::Error> {
                let (condition, rest) = a.variant_seed(Name)?;
                serde::de::VariantAccess::unit_variant(rest)?;
                Ok(condition)
            }
        }
        d.deserialize_enum("Condition", &[], Variant)
    }
}

/// Says a condition's name that is none of the SRD's, once a run.
fn say_unknown(name: &str) {
    static SAID: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    if SAID.lock().is_ok_and(|mut s| s.insert(name.to_string())) {
        crate::say!(Events, "condition {name:?} is none of the SRD's (Poisoned, Prone, …): read as Any");
    }
}

impl Condition {
    /// By its name in files (`Poisoned`, `Any`).
    fn named(name: &str) -> Option<Condition> {
        Condition::ALL.into_iter().chain([Condition::Any]).find(|c| format!("{c:?}") == name)
    }

    /// The conditions (without `Any`).
    pub const ALL: [Condition; 15] = [
        Condition::Blinded,
        Condition::Charmed,
        Condition::Deafened,
        Condition::Frightened,
        Condition::Grappled,
        Condition::Incapacitated,
        Condition::Invisible,
        Condition::Paralyzed,
        Condition::Petrified,
        Condition::Poisoned,
        Condition::Prone,
        Condition::Restrained,
        Condition::Stunned,
        Condition::Unconscious,
        Condition::Exhaustion,
    ];

    /// The SRD's index id (`poisoned`), as scripts and status lines name it.
    pub fn id(self) -> &'static str {
        match self {
            Condition::Blinded => "blinded",
            Condition::Charmed => "charmed",
            Condition::Deafened => "deafened",
            Condition::Frightened => "frightened",
            Condition::Grappled => "grappled",
            Condition::Incapacitated => "incapacitated",
            Condition::Invisible => "invisible",
            Condition::Paralyzed => "paralyzed",
            Condition::Petrified => "petrified",
            Condition::Poisoned => "poisoned",
            Condition::Prone => "prone",
            Condition::Restrained => "restrained",
            Condition::Stunned => "stunned",
            Condition::Unconscious => "unconscious",
            Condition::Exhaustion => "exhaustion",
            Condition::Any => "any",
        }
    }

    /// "Poisoned".
    pub fn name(self) -> &'static str {
        match self {
            Condition::Blinded => "Blinded",
            Condition::Charmed => "Charmed",
            Condition::Deafened => "Deafened",
            Condition::Frightened => "Frightened",
            Condition::Grappled => "Grappled",
            Condition::Incapacitated => "Incapacitated",
            Condition::Invisible => "Invisible",
            Condition::Paralyzed => "Paralyzed",
            Condition::Petrified => "Petrified",
            Condition::Poisoned => "Poisoned",
            Condition::Prone => "Prone",
            Condition::Restrained => "Restrained",
            Condition::Stunned => "Stunned",
            Condition::Unconscious => "Unconscious",
            Condition::Exhaustion => "Exhaustion",
            Condition::Any => "Any",
        }
    }

    /// A condition by id or name; `any`, `all` and "" are `Any` (`None` = nothing known by that
    /// name).
    pub fn parse(s: &str) -> Option<Condition> {
        let s = s.trim().to_ascii_lowercase();
        if let Some(c) = Condition::ALL.into_iter().find(|c| c.id() == s) {
            return Some(c);
        }
        matches!(s.as_str(), "any" | "all" | "").then_some(Condition::Any)
    }

    /// The badge over heads and on the HUD, in English (`ActiveCondition::badge_in` says it in the
    /// player's language: the ui key `badge:` and this).
    pub fn badge(self) -> &'static str {
        match self {
            Condition::Blinded => "BLD",
            Condition::Charmed => "CHM",
            Condition::Deafened => "DEF",
            Condition::Frightened => "FRT",
            Condition::Grappled => "GRP",
            Condition::Incapacitated => "INC",
            Condition::Invisible => "INV",
            Condition::Paralyzed => "PAR",
            Condition::Petrified => "PET",
            Condition::Poisoned => "PSN",
            Condition::Prone => "PRN",
            Condition::Restrained => "RST",
            Condition::Stunned => "STN",
            Condition::Unconscious => "UNC",
            Condition::Exhaustion => "EXH",
            Condition::Any => "",
        }
    }

    /// The badge colour.
    pub fn color(self) -> [u8; 3] {
        match self {
            Condition::Poisoned => [90, 190, 60],
            Condition::Stunned | Condition::Paralyzed | Condition::Incapacitated => [150, 150, 160],
            Condition::Petrified => [170, 160, 140],
            Condition::Prone | Condition::Grappled | Condition::Restrained => [90, 130, 200],
            Condition::Frightened => [200, 120, 220],
            Condition::Charmed => [230, 110, 170],
            Condition::Invisible => [180, 220, 240],
            Condition::Blinded | Condition::Deafened => [120, 110, 130],
            Condition::Unconscious => [110, 110, 150],
            Condition::Exhaustion => [210, 150, 70],
            Condition::Any => [200, 200, 200],
        }
    }

    /// What the SRD says it does (the editor's hover text, the manual).
    pub fn rules_text(self) -> &'static str {
        match self {
            Condition::Blinded => "Can't see: fails checks that need sight; attacks against it have advantage, its own disadvantage.",
            Condition::Charmed => "Can't attack the charmer; the charmer has advantage on social checks against it.",
            Condition::Deafened => "Can't hear: fails checks that need hearing.",
            Condition::Frightened => "Disadvantage on ability checks and attacks while the source is in sight; won't move closer to it.",
            Condition::Grappled => "Speed 0; disadvantage on attacks against anyone but the grappler; the grappler can drag it.",
            Condition::Incapacitated => "No actions, bonus actions or reactions; concentration broken; can't speak; disadvantage on initiative.",
            Condition::Invisible => "Can't be seen: attacks against it have disadvantage, its own advantage; advantage on initiative.",
            Condition::Paralyzed => "Incapacitated, speed 0; fails STR and DEX saves; attacks against it have advantage, hits from within 5 ft are critical.",
            Condition::Petrified => "Turned to stone: incapacitated, speed 0; fails STR and DEX saves; attacks against it have advantage; resistant to all damage, immune to poison.",
            Condition::Poisoned => "Disadvantage on attack rolls and ability checks.",
            Condition::Prone => "Lying down: crawls, or stands up for half its speed; its attacks have disadvantage; attacks against it have advantage from within 5 ft, disadvantage from farther.",
            Condition::Restrained => "Speed 0; disadvantage on attacks and DEX saves; attacks against it have advantage.",
            Condition::Stunned => "Incapacitated (it can still move); fails STR and DEX saves; attacks against it have advantage.",
            Condition::Unconscious => "Incapacitated and prone, speed 0, unaware; fails STR and DEX saves; attacks against it have advantage, hits from within 5 ft are critical.",
            Condition::Exhaustion => "Each level: every d20 roll of a test 2 less, speed 5 ft less; a long rest takes one away; level 6 is death.",
            Condition::Any => "",
        }
    }
}

/// A saving throw that keeps a condition off: the ability (`con`) against a DC.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SaveDc {
    pub ability: String,
    pub dc: i32,
}

/// Damage (a type) or healing (no type) every round while it lasts: dice like `1d4` or `2`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Ongoing {
    pub dice: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<DamageType>,
}

impl Ongoing {
    /// `1d4fire`, `2heal` (status lines).
    pub fn text(&self) -> String {
        format!("{}{}", self.dice.replace(' ', ""), self.damage_type.map_or("heal", |t| t.id()))
    }
}

/// What a weapon, a touch, an action or a script applies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ConditionSpec {
    /// `None` = only the ongoing damage or healing.
    pub condition: Option<Condition>,
    /// How long it lasts (0 = until it is removed or a rest ends it).
    pub seconds: f32,
    /// Exhaustion: the levels it adds (0 = 1).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u8,
    /// The saving throw that keeps it off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save: Option<SaveDc>,
    /// Damage or healing per round while it lasts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<Ongoing>,
    /// A boon or bane while it lasts (Antitoxin's advantage against poison, a shrine's blessing).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buff: Option<Buff>,
}

impl ConditionSpec {
    pub fn new(condition: Condition, seconds: f32) -> ConditionSpec {
        ConditionSpec { condition: Some(condition), seconds, level: 0, save: None, ongoing: None, buff: None }
    }

    /// A boon or bane for `seconds` (0 = until removed).
    pub fn boon(buff: Buff, seconds: f32) -> ConditionSpec {
        ConditionSpec { condition: None, seconds, level: 0, save: None, ongoing: None, buff: Some(buff) }
    }

    /// A new one for the editor.
    pub fn template(condition: Condition) -> ConditionSpec {
        ConditionSpec::new(condition, if condition == Condition::Exhaustion { 0.0 } else { 6.0 })
    }

    /// Nothing happens when it is applied (no condition, no damage, no buff).
    pub fn is_nothing(&self) -> bool {
        self.condition.is_none_or(|c| c == Condition::Any) && self.ongoing.is_none() && self.buff.is_none()
    }

    /// "Poisoned 12 s (CON DC 10) + 1 poison per round" (editor lists, hints).
    pub fn summary(&self) -> String {
        let mut s = match self.condition {
            Some(Condition::Exhaustion) => format!("Exhaustion +{}", self.level.max(1)),
            Some(c) if c != Condition::Any => c.name().to_string(),
            _ => String::new(),
        };
        if let Some(o) = &self.ongoing {
            let what = o.damage_type.map_or("healing".to_string(), |t| t.id().to_string());
            s = if s.is_empty() { format!("{} {what} per round", o.dice) } else { format!("{s} + {} {what} per round", o.dice) };
        }
        if let Some(b) = &self.buff {
            s = if s.is_empty() { format!("boon {}", b.badge()) } else { format!("{s} + boon {}", b.badge()) };
        }
        if s.is_empty() {
            return "nothing".into();
        }
        if self.seconds > 0.0 {
            s = format!("{s}, {} s", self.seconds);
        }
        if let Some(sv) = &self.save {
            s = format!("{s} ({} DC {})", sv.ability.to_ascii_uppercase(), sv.dc);
        }
        s
    }
}

/// A condition that is running.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ActiveCondition {
    pub condition: Option<Condition>,
    /// Exhaustion's level (1-6).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u8,
    /// Seconds left (`None` = until removed).
    pub remaining: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<Ongoing>,
    /// Seconds to the next round's ongoing damage or healing.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub next_round: f32,
    /// What gave it: a spell's id (concentration ending removes it); "" = anything else.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// A spell's boon or bane instead of a condition (Bless, Shield of Faith, Mage Armor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buff: Option<Buff>,
    /// Who gave it in a fight: `player`, or a character's uid (the source of a fear, the charmer,
    /// the grappler); "" = unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// On whose turns its rounds are counted in a fight: `player`, or a character's uid (a monk's Stunning Strike: the monk's);
    /// "" = on the caster's of the spell `source` names, else on those of whoever has it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub turns_of: String,
    /// A grapple's or restraint's escape DC (a monster's bite: "escape DC 13"); 0 = none.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub escape: i32,
    /// A spell's saving throw its bearer repeats at the end of each of its turns in a fight
    /// (`SpellPart::Repeat`: Hold Person).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<RepeatSave>,
    /// Damage ends it, with everything else its `source` gave (Turn Undead, a Sleep Breath).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hurt_ends: bool,
    /// With `hurt_ends`: only damage done by the one who gave it or somebody of that one's side (Charm Person).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hurt_by_giver: bool,
    /// It ends when its bearer sees somebody of its own side take damage (Calm Emotions' indifference).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ally_hurt_ends: bool,
    /// It ends when whoever has it makes an attack roll, casts a spell or deals damage (Invisibility).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub act_ends: bool,
    /// Whether it ends with the one its `source` names.
    #[serde(default, skip_serializing_if = "LastsWhile::is_default")]
    pub lasts_while: LastsWhile,
    /// Another creature next to its bearer can end it with an action (Sleep, Hypnotic Pattern; with an `escape` DC by a check:
    /// a cloaker torn off).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shaken: bool,
    /// Its ongoing damage falls at the start of the turns of the one who gave it (`by`), not of its bearer's (a gelatinous
    /// cube's acid): `Game::damage_on_own_turn`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_source_turn: bool,
    /// The one its `source` names takes half of any damage while it lasts, and its bearer as much (a cloaker's Attach).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shares: bool,
    /// A curse that takes hit points off the maximum every 24 hours: when it last did, or was laid (game hours).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<f64>,
}

/// A spell's saving throw repeated at the end of each of the bearer's turns (an
/// [`ActiveCondition`]'s `repeat`): a success ends the spell (its `source`) on it; a failure turns
/// its conditions into `then` (Sleep) or deals `dice` of damage again (Phantasmal Killer).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct RepeatSave {
    /// The ability's id (`wis`).
    pub ability: String,
    pub dc: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<Condition>,
    /// The damage dealt again on a failed save ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<DamageType>,
    /// At the start of the bearer's turns instead of the end: the damage first, then the save (Searing Smite).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub start: bool,
    /// Whenever the bearer takes damage too (a harpy's song).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hurt: bool,
    /// Not on the bearer's turns (an aboleth's Dominate Mind: only when it is hurt).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_turns: bool,
    /// The saves go on after `then` (a Paralyzing Breath: incapacitated, then paralyzed until a save).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub then_repeats: bool,
    /// Made again when a long rest is finished (an otyugh's bite).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
    /// So many successes end it, so many failures turn it into `then` (Flesh to Stone: 3; 0 or 1 = the first of either).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub of: u32,
    /// The saves made and failed so far (with `of`).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub made: u32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub failed: u32,
    /// How many seconds `then` lasts from that failed save on (0 = what is left of the first condition).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub then_secs: f32,
    /// What it turned into stays when the spell was concentrated on for its whole duration (Flesh to Stone).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// With `rest`: the dice a failed save takes off the bearer's hit point maximum, and what they took so far; it is back when
    /// the condition ends (an otyugh's bite: 1d10).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub max_hp_dice: String,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub max_hp_lost: i32,
    /// No save at all, only the damage each time (Ensnaring Strike's vines, until they are broken).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_save: bool,
    /// Its damage falls once, at the end of the bearer's next turn, and nothing is left of it then (Acid Arrow).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
    /// An ability check of this skill instead of a saving throw (Maze: Investigation).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub skill: String,
}

/// A spell's boon or bane while it lasts (an [`ActiveCondition`] without a condition).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Buff {
    /// A die added to attack rolls (Bless 1d4), or taken off them (`minus`: Bane).
    AttackDie { dice: String, #[serde(default)] minus: bool },
    /// A die added to saving throws, or taken off them.
    SaveDie { dice: String, #[serde(default)] minus: bool },
    /// Armor class + `bonus` (Shield of Faith 2, Shield 5).
    Ac { bonus: i32 },
    /// Armor class at least `base` + DEX without body armor (Mage Armor 13).
    AcBase { base: i32 },
    /// Speed + `feet` (Longstrider 10; negative slows).
    Speed { feet: i32 },
    /// Haste: +2 AC, speed doubled, advantage on DEX saves.
    Haste,
    /// Resistance to damage types (`fire`; "all" = every type).
    Resistance { types: Vec<String> },
    /// An ability score becomes at least `score` (a Potion of Giant Strength).
    AbilityScore { ability: crate::srd::Ability, score: i32 },
    /// Advantage on saving throws against poison (Antitoxin, Protection from Poison).
    PoisonSaves,
    /// A special sense this far (feet; 0 = as far as it sees): *See Invisibility*, *True
    /// Seeing*'s truesight, *Darkvision*.
    Sense { sense: Sense, feet: u32 },
    /// More damage on its weapon hits (Divine Favor 1d4 radiant): only against the creature
    /// `mark` names when set (Hunter's Mark), only the next hit with `once` (a smite that ends with its hit).
    HitDamage {
        dice: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<DamageType>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once: bool,
    },
    /// A die added to its next ability check (Guidance), then it ends.
    CheckDie { dice: String },
    /// Advantage on its ability checks with `ability` (Enhance Ability; `None` = its best score,
    /// chosen when the spell lands).
    CheckAdvantage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<crate::srd::Ability>,
    },
    /// Advantage on its next attack roll (against the creature `mark` names when set: True
    /// Strike), then it ends.
    NextAttack {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// Beacon of Hope: advantage on WIS saves and death saves; healing heals the most it can.
    Hope,
    /// Armor class at least `ac`, whatever it wears (Barkskin 16).
    AcMin { ac: i32 },
    /// Its melee weapon's damage die becomes `dice`, attacks and damage use its spellcasting
    /// ability, and the hits are magical (Shillelagh 1d8).
    WeaponDie { dice: String },
    /// Blur: attackers that rely on sight have disadvantage.
    Blur,
    /// Mirror Image: `count` illusory duplicates draw attacks (each hit on one ends it).
    Images { count: u32 },
    /// Sanctuary: an attacker makes a WIS save against `dc` or loses the attack; it ends when the
    /// warded one attacks (`dc` = the caster's spell DC, set when it lands).
    Sanctuary {
        #[serde(default)]
        dc: i32,
    },
    /// Attackers of these creature types have disadvantage (Protection from Evil and Good).
    Warded { types: Vec<String> },
    /// Death Ward: the first drop to 0 hit points leaves it at 1 instead, then it ends.
    DeathWard,
    /// Warding Bond: +1 AC and saves, resistance to all damage; the creature `mark` names (the
    /// caster, set when it lands) takes the same damage.
    Bond {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// It can't get these conditions (Freedom of Movement: paralyzed, restrained; Mind Blank:
    /// charmed).
    ConditionImmunity { conditions: Vec<Condition> },
    /// Feather Fall: no damage from falling.
    FeatherFall,
    /// Jump: a long jump `times` as far.
    Jump { times: f32 },
    /// Spider Climb: climbs walls without a check.
    SpiderClimb,
    /// Fly: a flying speed of `feet` (over drops and water in fights, no falls).
    Fly { feet: u32 },
    /// Comprehend Languages, Tongues: it understands every language (`knows_language`).
    Tongues,
    /// `bonus` on checks of skill `skill` (Pass without Trace: +10 Stealth).
    SkillBonus { skill: String, bonus: i32 },
    /// Detect Magic and the like: what it senses within 30 ft glows (`magic`, `poison`, creature
    /// types such as `undead`, `fiend`).
    Detect { what: Vec<String> },
    /// It can't regain hit points (Chill Touch, until the end of the caster's next turn).
    NoHealing,
    /// Attack rolls against it have advantage (Shining Smite); with `once` only the next one, then
    /// it ends (Guiding Bolt).
    Exposed {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once: bool,
    },
    /// A die added to the damage of its weapon attacks, or taken off it (`minus`: Ray of
    /// Enfeeblement's 1d8).
    DamageDie {
        dice: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        minus: bool,
    },
    /// The caster may use spell `spell` again without a slot (`SpellPart::Again`), its dice as of
    /// slot level `slot`: set by the spell itself.
    Again {
        spell: String,
        slot: u32,
        /// The way it was cast in (`SpellPart::Mode`, from 0), for one that keeps it when it goes over to another creature (Hex).
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        mode: usize,
        /// Not yet: the creature it was cast on hasn't dropped to 0 hit points (`when_down`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        waits: bool,
    },
    /// A curse (SRD 5.2.1, *Curses*): it lasts its time or until magic that ends curses ends it
    /// (Remove Curse, Greater Restoration: a *Cure* part with *Curse*). `name` says which (a cursed
    /// magic item's id, a story's curse); what it does is the creator's (events and scripts test
    /// it with `has_curse`), besides what `does` says.
    Curse {
        name: String,
        /// What it does by itself (a mummy's Rotting Fist).
        #[serde(default, skip_serializing_if = "CurseDoes::is_none")]
        does: CurseDoes,
    },
    /// On each of its turns in a fight it first uses all its movement: walking straight away from the creature
    /// `mark` names (the caster, set when the spell lands: Compulsion, Eyebite's panic), toward it with `toward`,
    /// or dancing where it stands with `in_place` (Irresistible Dance).
    Compelled {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        toward: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        in_place: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// A creature within 5 ft that hits it with a melee attack takes `dice` damage (Fire Shield: 2d8 fire).
    Retaliate {
        dice: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<DamageType>,
    },
    /// The spell stays on it with nothing else to show (a `Repeat` with no condition or boon of the spell to hold
    /// it: Searing Smite's burning): set by the spell.
    Lingers,
    /// Advantage on its D20 tests of these kinds: every saving throw (`saves`: Holy Aura), its attack rolls
    /// (`attacks`) and its ability checks (`checks`; Foresight all three).
    Advantage {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        saves: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        attacks: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        checks: bool,
        /// Only on saving throws and checks made with one of these (Gaseous Form: `Str`, `Dex`, `Con`); empty = every one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        only: Vec<crate::srd::Ability>,
    },
    /// Attack rolls against it have disadvantage, whoever makes them (Holy Aura, Foresight).
    Guarded,
    /// It hangs in the air (Levitate's 20 ft): it can't walk, and melee attacks between it and a creature on the
    /// ground don't reach (one that flies or hangs too reaches it; ranged attacks and spells do). With `fall`, it
    /// falls when the spell ends and takes those dice of bludgeoning damage (Reverse Gravity's 100 ft: 10d6).
    Levitated {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        fall: String,
    },
    /// Its speed is `times` as much: 0 = it can't move (Power Word Stun above 150 hit points, Flesh to Stone's successful
    /// save), 0.5 = half (Stunning Strike's successful save).
    SpeedTimes { times: f32 },
    /// Disadvantage on its D20 tests of these kinds: its saving throws (`saves`), its attack rolls (`attacks`) and its
    /// ability checks (`checks`; Heat Metal the last two); with `ability` only on those made with that ability (Ray of
    /// Enfeeblement: Strength). With `once` only on its next attack roll, then it ends (Vicious Mockery).
    Disadvantage {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        saves: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        attacks: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        checks: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<crate::srd::Ability>,
    },
    /// It can't make opportunity attacks (Shocking Grasp).
    NoOpportunity,
    /// It glows: it can't benefit from being invisible, and darkness doesn't hide it (Starry Wisp, Faerie Fire).
    Outlined,
    /// On each of its turns it can do only one of these: move, take an action, or take a bonus action (Abjure Foes).
    OneThing,
    /// Its hit point maximum is `hp` lower (a wight's Life Drain, Harm): until it finishes a long rest or magic gives it back
    /// (a *Cure* part with *Hit point maximum*); one a spell gives as its boon or bane, no longer than the spell.
    LessMaxHp { hp: i32 },
    /// Its hit point maximum can't be lowered (Aura of Life).
    MaxHpKept,
    /// It can't take reactions (a copper dragon's Slowing Breath).
    NoReactions,
    /// On each of its turns it takes either an action or a bonus action, not both (a copper dragon's Slowing Breath).
    OneAction,
    /// `bonus` on its saving throws, below 0 a penalty; with `ability` only on those made with that ability (Slow: -2 on
    /// Dexterity).
    SaveBonus {
        bonus: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<crate::srd::Ability>,
    },
    /// The Attack action gives it one attack only, whatever Extra Attack it has (Slow). A monster's Multiattack is an action of
    /// its own and stays.
    OneAttack,
    /// So many of a hundred of its spells with a Somatic component come to nothing: the action and the slot are gone (Slow: 25).
    SomaticFails { percent: u32 },
    /// Its hit point maximum is `hp` higher (Aid, Heroes' Feast): set by the spell. The same spell from two casters counts once,
    /// the higher one.
    MoreMaxHp { hp: i32 },
    /// Confused (Confusion): no bonus actions and no reactions, and a d10 at the start of each of its turns says what it does:
    /// 1 it walks off in a random direction, 2 to 6 nothing, 7 or 8 one melee attack against a random creature in reach, 9 or
    /// 10 what it likes.
    Confused,
    /// On its next turn it does what it was told and nothing else, then the turn is over (Command). `mark`: who told it (the
    /// caster, set when the spell lands).
    Commanded {
        word: CommandWord,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// Something stands between it and the creature `mark` names: at least half cover against that one (Arcane Hand's
    /// Interposing Hand).
    Interposed {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// Disadvantage on its attack rolls against the creature `mark` names (the caster, set when the spell lands: Bestow Curse).
    AttacksOn {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// At the start of each of its turns in a fight a saving throw of `ability` against `dc` (the caster's spell save DC, set when the
    /// spell lands); on a failure it takes the Dodge action that turn (Bestow Curse).
    Falters {
        ability: crate::srd::Ability,
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        dc: i32,
    },
    /// It doesn't care about its foes: in a fight the computer's creature takes no part in it (Calm Emotions).
    Indifferent,
    /// These dice come off its ability checks (a copper dragon's Giggling Magic, with a die off its attack rolls).
    CheckLoss { dice: String },
    /// Out of its mind for one turn (a gibbering mouther's Gibbering): a d8 at the start of its turn says what it does: 1 to 4
    /// nothing, 5 or 6 it walks off in a random direction, 7 or 8 one melee attack against a random creature in reach.
    Maddened,
    /// It is out of the world for the others (Etherealness, Maze, Resilient Sphere): no attack, spell or damage passes between it
    /// and anybody else, either way; what it casts on itself works.
    Apart,
    /// At the end of each of its turns in a fight a d6: on 4 or more it is *Apart* until its next turn starts (Blink).
    Blinks,
    /// It makes no attacks and casts no spells (Gaseous Form, Wind Walk).
    Harmless,
    /// Advantage on its checks of skill `skill` (Thaumaturgy's booming voice: Intimidation).
    SkillAdvantage { skill: String },
    /// The d20 of its checks made with `ability` counts at least `at_least` (Glibness: Charisma, 15).
    CheckFloor { ability: crate::srd::Ability, at_least: i32 },
    /// It carries so many pounds more before it is slowed (Floating Disk: 500).
    Carries { pounds: u32 },
    /// It looks like somebody else (Disguise Self, Seeming): on the hero, those who are hostile only for their people's standing
    /// or a grudge leave the party alone, unless their passive Investigation is `dc` or more (the caster's spell save DC, set
    /// when the spell lands). Who attacks everybody (*Hostile* in its definition) still does.
    Disguised {
        #[serde(default, skip_serializing_if = "crate::is_zero")]
        dc: i32,
    },
    /// It can't speak a lie (Zone of Truth): in a contest its Deception fails.
    Truthful,
    /// Claws, fangs, horns or hooves: its Unarmed Strikes deal `dice` of `damage_type` and may use its spellcasting ability instead of
    /// Strength (Alter Self 1d6).
    NaturalWeapon {
        dice: String,
        damage_type: crate::srd::DamageType,
    },
    /// Advantage on its Wisdom (Perception) checks to find the creature `mark` names, 5 more on its passive Perception against it
    /// (Hunter's Mark); set when the spell lands, in a *Mark* part.
    Quarry {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
    /// On fire (SRD 5.2.1, *Burning*): 1d4 fire damage at the start of each of its turns until it puts the fire out, an action that
    /// leaves it prone, or stands in water. One fire at a time, however often it is set alight; what is immune to fire doesn't burn.
    Burning,
    /// Swallowed whole by the creature `mark` names (a giant toad's Swallow): it is carried along inside, nothing passes between it
    /// and anybody else but the one that swallowed it, which it can attack. Given by a stat block's action with *Swallows*.
    Swallowed {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mark: String,
    },
}

/// The source of the fire on a burning creature (`Buff::Burning`).
pub const BURNING: &str = "burning";

/// Whether somebody with `list` is on fire (`Buff::Burning`).
pub fn burning(list: &[ActiveCondition]) -> bool {
    buffs(list).any(|b| *b == Buff::Burning)
}

/// Sets somebody with `list` alight (`Buff::Burning`): nothing more for one who burns already.
fn set_alight(list: &mut Vec<ActiveCondition>) {
    if burning(list) {
        return;
    }
    apply_buff(list, Buff::Burning, 0.0, BURNING);
    if let Some(a) = list.last_mut() {
        a.ongoing = Some(Ongoing { dice: "1d4".into(), damage_type: Some(DamageType::Fire) });
    }
}

/// The words of the spell Command (`Buff::Commanded`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CommandWord {
    /// It moves toward the caster by the shortest way and stops within 5 feet.
    Approach,
    /// It drops what it holds.
    Drop,
    /// It moves away from the caster as fast as it can.
    Flee,
    /// It falls prone.
    Grovel,
    /// It doesn't move and does nothing.
    Halt,
}

impl CommandWord {
    pub fn name(self) -> &'static str {
        match self {
            CommandWord::Approach => "Approach",
            CommandWord::Drop => "Drop",
            CommandWord::Flee => "Flee",
            CommandWord::Grovel => "Grovel",
            CommandWord::Halt => "Halt",
        }
    }

    /// What one told it does on its next turn, in a line.
    pub fn does(self) -> &'static str {
        match self {
            CommandWord::Approach => "On its next turn it walks up to the caster and stops",
            CommandWord::Drop => "On its next turn it lets go of what it holds",
            CommandWord::Flee => "On its next turn it runs from the caster as far as it can",
            CommandWord::Grovel => "On its next turn it falls prone",
            CommandWord::Halt => "On its next turn it stands still and does nothing",
        }
    }
}

/// What a curse does to whoever bears it, besides what events and scripts make of it (a mummy's Rotting Fist).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct CurseDoes {
    /// The cursed can't regain hit points.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_healing: bool,
    /// With *No hit points back*: only out of the water; in it the cursed heals as ever (an aboleth's Mucus Cloud).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heals_in_water: bool,
    /// A long rest doesn't bring back its hit point maximum.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_max_hp: bool,
    /// It gains nothing at all from a long rest (a mummy lord's).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_rest: bool,
    /// It gains nothing from a short rest: no hit dice, nothing that comes back on one (an incubus's Restless Touch).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_short_rest: bool,
    /// The curse is what the same spell or action does to the cursed besides this (Hex, Bestow Curse, a lamia's Corrupting
    /// Touch): its conditions, banes and extra damage end with the curse, and the curse with the spell. Off: a curse of its
    /// own, kept by its name whoever laid it (a mummy's).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub with_it: bool,
    /// These dice come off its hit point maximum every 24 hours (`3d6`; "" = nothing); at 0 it dies.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub max_hp_dice: String,
}

impl CurseDoes {
    pub fn is_none(&self) -> bool {
        *self == CurseDoes::default()
    }

    /// Both: the same curse laid again by another (a mummy's after its lord's).
    fn with(&mut self, o: &CurseDoes) {
        // (One of them that holds everywhere: in the water too.)
        self.heals_in_water = (self.heals_in_water || !self.no_healing) && (o.heals_in_water || !o.no_healing);
        self.no_healing |= o.no_healing;
        self.keeps_max_hp |= o.keeps_max_hp;
        self.no_rest |= o.no_rest;
        self.no_short_rest |= o.no_short_rest;
        if self.max_hp_dice.is_empty() {
            self.max_hp_dice = o.max_hp_dice.clone();
        }
    }
}

/// The SRD's special senses (a stat block's `senses` text names them; spells and items give the
/// hero one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Sense {
    /// Sees in darkness as in dim light, dim light as bright.
    Darkvision,
    /// Perceives without sight: in darkness, the invisible and the hidden.
    Blindsight,
    /// Feels what touches the ground: in darkness, the invisible and the hidden.
    Tremorsense,
    /// Sees in darkness and the invisible.
    Truesight,
    /// Sees the invisible (*See Invisibility*).
    SeeInvisible,
}

impl Sense {
    pub const ALL: [Sense; 5] = [Sense::Darkvision, Sense::Blindsight, Sense::Tremorsense, Sense::Truesight, Sense::SeeInvisible];

    /// Its word in a stat block's senses text and in `status` (`blindsight`).
    pub fn id(self) -> &'static str {
        match self {
            Sense::Darkvision => "darkvision",
            Sense::Blindsight => "blindsight",
            Sense::Tremorsense => "tremorsense",
            Sense::Truesight => "truesight",
            Sense::SeeInvisible => "see invisibility",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Sense::Darkvision => "Darkvision",
            Sense::Blindsight => "Blindsight",
            Sense::Tremorsense => "Tremorsense",
            Sense::Truesight => "Truesight",
            Sense::SeeInvisible => "See invisibility",
        }
    }
}

/// A word a badge is cut from (its first three letters), named by its id: what the runtime
/// translates before cutting it (`Buff::badge_in`, `ActiveCondition::badge_in`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeWord {
    /// A damage type's id (`fire`: `FIR`).
    DamageType,
    /// A skill's name (`stealth`: `STE`).
    Skill,
    /// What gave the effect: a spell's id (`bless`: `BLE`).
    Source,
}

/// A badge's fixed abbreviation as said: `(key, English)` (the key `badge:KEY` of the language
/// file; most keys are the English badge).
pub type BadgeFixed<'a> = &'a dyn Fn(&'static str, &'static str) -> String;
/// A badge cut from a word: what the word is, its id.
pub type BadgeCut<'a> = &'a dyn Fn(BadgeWord, &str) -> String;

/// The English badges: the abbreviation as it is.
fn english_fixed(_key: &'static str, english: &'static str) -> String {
    english.to_string()
}

/// A word's first three letters in capitals (`fire`: `FIR`).
pub fn badge_cut(word: &str) -> String {
    word.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>().to_uppercase()
}

fn english_cut(_what: BadgeWord, word: &str) -> String {
    badge_cut(word)
}

/// `word` of kind `what` cut to a badge, unless that reads like an ability's short name (Confusion: `CON`, Intimidation: `INT`).
fn cut_apart(fixed: BadgeFixed, cut: BadgeCut, what: BadgeWord, word: &str) -> Option<String> {
    Some(cut(what, word)).filter(|b| !super::Ability::ALL.iter().any(|a| fixed(a.short(), a.short()) == *b))
}

impl Buff {
    /// A short badge of what it does (an item's boon: `STR`, `FIR`, `HST`), in English.
    pub fn badge(&self) -> String {
        self.badge_in(&english_fixed, &english_cut)
    }

    /// The badge with its abbreviations said by `fixed` and its words cut by `cut`.
    pub fn badge_in(&self, fixed: BadgeFixed, cut: BadgeCut) -> String {
        let f = |s: &'static str| fixed(s, s);
        match self {
            Buff::AttackDie { minus, .. } => f(if *minus { "-ATK" } else { "ATK" }),
            Buff::SaveDie { minus, .. } => f(if *minus { "-SAV" } else { "SAV" }),
            Buff::Ac { .. } | Buff::AcBase { .. } => f("AC"),
            Buff::Speed { .. } => f("SPD"),
            Buff::Haste => f("HST"),
            Buff::Resistance { types } => types.first().and_then(|t| cut_apart(fixed, cut, BadgeWord::DamageType, t)).unwrap_or_else(|| f("RES")),
            Buff::AbilityScore { ability, .. } => f(ability.short()),
            Buff::PoisonSaves => f("PSN"),
            Buff::HitDamage { .. } => f("DMG"),
            Buff::CheckDie { .. } | Buff::CheckAdvantage { .. } => f("CHK"),
            Buff::NextAttack { .. } => f("ATK"),
            Buff::Hope => f("HOP"),
            Buff::AcMin { .. } => f("AC"),
            Buff::WeaponDie { .. } | Buff::NaturalWeapon { .. } => f("WPN"),
            Buff::Blur => f("BLR"),
            Buff::Images { count } => format!("{}{count}", f("IMG")),
            Buff::Sanctuary { .. } => f("SNC"),
            Buff::Warded { .. } => f("WRD"),
            Buff::DeathWard => f("DWD"),
            Buff::Bond { .. } => f("BND"),
            Buff::ConditionImmunity { .. } => f("IMM"),
            Buff::FeatherFall => f("FTH"),
            Buff::Jump { .. } => f("JMP"),
            Buff::SpiderClimb => f("CLM"),
            Buff::Fly { .. } => f("FLY"),
            Buff::Tongues => f("LNG"),
            Buff::SkillBonus { skill, .. } => cut_apart(fixed, cut, BadgeWord::Skill, skill).unwrap_or_else(|| f("CHK")),
            Buff::Detect { .. } => f("DET"),
            Buff::NoHealing => f("-HP"),
            Buff::Exposed { .. } => f("EXP"),
            Buff::DamageDie { minus, .. } => f(if *minus { "-DMG" } else { "DMG" }),
            Buff::Again { .. } => f("AGN"),
            Buff::Curse { .. } => f("CUR"),
            Buff::Compelled { in_place, .. } => f(if *in_place { "DNC" } else { "CMP" }),
            Buff::Retaliate { .. } => f("RET"),
            Buff::Lingers => f("SPL"),
            Buff::Advantage { .. } => f("ADV"),
            Buff::Guarded => f("GRD"),
            Buff::Levitated { .. } => f("LEV"),
            Buff::SpeedTimes { .. } => f("SPD"),
            Buff::Disadvantage { .. } => f("DIS"),
            Buff::NoOpportunity => f("-OA"),
            Buff::Outlined => f("GLO"),
            Buff::OneThing => f("ONE"),
            Buff::LessMaxHp { hp } => format!("{}-{hp}", f("MAX")),
            Buff::MaxHpKept => f("MAX"),
            Buff::NoReactions => f("-RE"),
            Buff::OneAction => f("ONE"),
            Buff::SaveBonus { bonus, .. } => f(if *bonus < 0 { "-SAV" } else { "SAV" }),
            Buff::OneAttack => f("ONE"),
            Buff::SomaticFails { .. } => f("-SP"),
            Buff::MoreMaxHp { hp } => format!("{}+{hp}", f("MAX")),
            Buff::Confused | Buff::Maddened => f("CNF"),
            Buff::Apart | Buff::Blinks => f("AWY"),
            Buff::Swallowed { .. } => f("SWL"),
            Buff::Harmless => f("-ATK"),
            Buff::SkillAdvantage { skill } => cut_apart(fixed, cut, BadgeWord::Skill, skill).unwrap_or_else(|| f("CHK")),
            Buff::CheckFloor { .. } => f("CHK"),
            Buff::Carries { .. } => f("LBS"),
            Buff::Disguised { .. } => f("DSG"),
            Buff::Truthful => f("HON"),
            Buff::Quarry { .. } => f("QRY"),
            Buff::Burning => f("BRN"),
            Buff::Commanded { .. } => f("CMP"),
            Buff::Interposed { .. } => f("AC"),
            Buff::AttacksOn { .. } | Buff::Falters { .. } => f("DIS"),
            Buff::Indifferent => f("SNC"),
            Buff::CheckLoss { .. } => f("-CHK"),
            Buff::Sense { sense, .. } => match sense {
                Sense::Darkvision => f("DKV"),
                Sense::Blindsight => f("BLS"),
                Sense::Tremorsense => f("TRM"),
                Sense::Truesight => f("TRU"),
                // (A key of its own: the invisible condition's badge is INV too.)
                Sense::SeeInvisible => fixed("see-invisible", "INV"),
            },
        }
    }
}

/// What the source of a stat block's action or hit begins with (`action:Sleep Breath@130`).
pub const ACTION: &str = "action:";

/// Whether `source` is a spell's (`id@caster`), no action's of a stat block and no attack's.
pub fn is_spell(source: &str) -> bool {
    source.contains('@') && !source.starts_with(ACTION) && !source.starts_with("act:")
}

/// The source of a boon an effect gave (*Apply effect*: Antitoxin); its badge tells what it does.
pub const BOON: &str = "boon";

/// The source of what hits and spells took off a hit point maximum until a long rest ([`lower_max_hp`]).
pub const MAX_HP: &str = "max-hp";

/// The buffs running in `list`.
pub fn buffs(list: &[ActiveCondition]) -> impl Iterator<Item = &Buff> {
    list.iter().filter_map(|a| a.buff.as_ref())
}

/// What the buffs in `list` do to an ability check (`save` = false) or a saving throw of
/// `ability`: advantage (Enhance Ability, Beacon of Hope on WIS saves) and the dice added
/// (Guidance, spent by the check: `spent` is true then).
pub fn check_boons(list: &[ActiveCondition], ability: crate::srd::Ability, skill: &str, save: bool) -> (bool, Vec<String>, bool) {
    let mut adv = false;
    let mut dice = Vec::new();
    for b in buffs(list) {
        match b {
            Buff::CheckAdvantage { ability: a } if !save && a.is_none_or(|a| a == ability) => adv = true,
            Buff::Hope if save && ability == crate::srd::Ability::Wis => adv = true,
            Buff::Advantage { saves, checks, only, .. } if ((save && *saves) || (!save && *checks)) && (only.is_empty() || only.contains(&ability)) => adv = true,
            Buff::SkillAdvantage { skill: s } if !save && !skill.is_empty() && s.eq_ignore_ascii_case(skill) => adv = true,
            Buff::CheckDie { dice: d } if !save => dice.push(d.clone()),
            Buff::CheckLoss { dice: d } if !save => dice.push(format!("-{d}")),
            // (Pass without Trace: a fixed bonus, not spent.)
            Buff::SkillBonus { skill: s, bonus } if !save && !skill.is_empty() && s.eq_ignore_ascii_case(skill) => dice.push(bonus.to_string()),
            _ => {}
        }
    }
    let spent = buffs(list).any(|b| matches!(b, Buff::CheckDie { .. })) && !save;
    (adv, dice, spent)
}

/// The least the d20 of a check made with `ability` counts by the boons in `list` (Glibness: 15); 0 = what it shows.
pub fn check_floor(list: &[ActiveCondition], ability: crate::srd::Ability) -> i32 {
    buffs(list).map(|b| if let Buff::CheckFloor { ability: a, at_least } = b { if *a == ability { *at_least } else { 0 } } else { 0 }).max().unwrap_or(0)
}

/// Whether somebody with `list` is out of the world for the others: `Buff::Apart`, or inside a creature (`Buff::Swallowed`), but for
/// that one ([`swallowed_by`]).
pub fn apart(list: &[ActiveCondition]) -> bool {
    buffs(list).any(|b| matches!(b, Buff::Apart | Buff::Swallowed { .. }))
}

/// Whose inside somebody with `list` is in (`player` or a uid; `Buff::Swallowed`).
pub fn swallowed_by(list: &[ActiveCondition]) -> Option<&str> {
    buffs(list).find_map(|b| if let Buff::Swallowed { mark } = b { Some(mark.as_str()) } else { None })
}

/// The pounds its boons let somebody carry more (`Buff::Carries`).
pub fn carries_more(list: &[ActiveCondition]) -> f32 {
    buffs(list).map(|b| if let Buff::Carries { pounds } = b { *pounds as f32 } else { 0.0 }).sum()
}

/// The fixed bonus the boons and banes in `list` give a saving throw `what` (`dex`, `save:dex`): Slow's -2.
pub fn save_bonus(list: &[ActiveCondition], what: &str) -> i32 {
    let what = what.trim_start_matches("save:");
    buffs(list).map(|b| if let Buff::SaveBonus { bonus, ability } = b { if ability.is_none_or(|a| a.id().eq_ignore_ascii_case(what)) { *bonus } else { 0 } } else { 0 }).sum()
}

/// Whether the banes in `list` give disadvantage on an ability check (`save` = false) or a saving throw made with `ability`
/// (Heat Metal, Ray of Enfeeblement).
pub fn check_banes(list: &[ActiveCondition], ability: crate::srd::Ability, save: bool) -> bool {
    buffs(list).any(|b| matches!(b, Buff::Disadvantage { saves, checks, ability: a, .. } if (if save { *saves } else { *checks }) && a.is_none_or(|a| a == ability)))
}

/// Whether bane `b` gives disadvantage on an attack roll made with `ability` (None: a monster's, Strength's when `strength`).
pub fn attack_bane(b: &Buff, ability: Option<crate::srd::Ability>, strength: bool) -> bool {
    use crate::srd::Ability;
    matches!(b, Buff::Disadvantage { attacks, once, ability: a, .. } if (*attacks || *once) && a.is_none_or(|a| ability.map_or(strength && a == Ability::Str, |x| x == a)))
}

/// Ends the one-use check dice (Guidance) once a check used them.
pub fn spend_check_dice(list: &mut Vec<ActiveCondition>) {
    list.retain(|a| !matches!(a.buff, Some(Buff::CheckDie { .. })));
}

/// Starts a buff for `seconds` (0 = until removed) from `source`; the same source's buff of the
/// same kind is renewed.
pub fn apply_buff(list: &mut Vec<ActiveCondition>, buff: Buff, seconds: f32, source: &str) {
    // (A curse is kept by its name: several stand side by side, the same one is renewed; one that is a spell's stays with it.)
    let named;
    let mut buff = buff;
    let source = match &buff {
        Buff::Curse { name, does } if !does.with_it => {
            named = format!("curse:{name}");
            named.as_str()
        }
        _ => source,
    };
    let same = |a: &ActiveCondition| a.source == source && a.buff.as_ref().is_some_and(|b| std::mem::discriminant(b) == std::mem::discriminant(&buff));
    // (A curse laid again: all it does, and its days go on.)
    let before = list.iter().find(|a| same(a)).cloned();
    list.retain(|a| !same(a));
    let since = before.as_ref().and_then(|a| a.since);
    if let (Buff::Curse { does, .. }, Some(Buff::Curse { does: old, .. })) = (&mut buff, before.and_then(|a| a.buff)) {
        does.with(&old);
    }
    list.push(ActiveCondition { condition: None, level: 0, remaining: (seconds > 0.0).then_some(seconds), ongoing: None, next_round: 0.0, source: source.to_string(), buff: Some(buff), by: String::new(), turns_of: String::new(), escape: 0, repeat: None, hurt_ends: false, hurt_by_giver: false, ally_hurt_ends: false, act_ends: false, lasts_while: LastsWhile::Always, shaken: false, on_source_turn: false, shares: false, since });
}

/// Whose spell an effect's source names (`bless@130`: `130`, a `Game::who_tag`); None = no spell's.
pub fn caster_tag(source: &str) -> Option<&str> {
    source.rsplit_once('@').map(|(_, tag)| tag)
}

impl ActiveCondition {
    /// The one whose turns count its rounds (`player` or a uid); None: whoever has it.
    pub fn counter(&self) -> Option<&str> {
        if self.turns_of.is_empty() { caster_tag(&self.source) } else { Some(&self.turns_of) }
    }

    /// `poisoned:11.2`, `exhaustion2`, `ongoing:1d4fire:5.0` (status lines).
    pub fn status(&self) -> String {
        if self.buff.is_some() {
            let name = format!("buff:{}", self.source.split('@').next().unwrap_or(""));
            return match self.remaining {
                Some(r) => format!("{name}:{r:.1}"),
                None => name,
            };
        }
        let name = match self.condition {
            Some(Condition::Exhaustion) => format!("exhaustion{}", self.level),
            Some(c) if c != Condition::Any => c.id().to_string(),
            _ => "ongoing".to_string(),
        };
        let name = match (&self.ongoing, self.condition.is_some_and(|c| c != Condition::Any)) {
            (Some(o), true) => format!("{name}+{}", o.text()),
            (Some(o), false) => format!("{name}:{}", o.text()),
            _ => name,
        };
        match self.remaining {
            Some(r) => format!("{name}:{r:.1}"),
            None => name,
        }
    }

    /// The badge in English: `PSN 5`, `EXH2`, `FIR 3`, `REG 3` (tests, the fight log; the HUD
    /// and the badges over heads say it in the player's language, [`Self::badge_in`]).
    pub fn badge(&self) -> String {
        self.badge_in(&english_fixed, &english_cut)
    }

    /// The badge with its abbreviations said by `fixed` and its words cut by `cut`.
    pub fn badge_in(&self, fixed: BadgeFixed, cut: BadgeCut) -> String {
        let label = match (self.condition, &self.ongoing) {
            // (A magic item's boon: what it does, STR for a potion of giant strength.)
            // (… and a boon of an effect, Antitoxin's PSN.)
            _ if (self.source.starts_with("item:") || self.source == BOON || self.source == MAX_HP || self.source == BURNING) && self.buff.is_some() => self.buff.as_ref().map_or(String::new(), |b| b.badge_in(fixed, cut)),
            // (… and what a feature or a stat block's action or hit gave: they are no spells, whose names a badge is cut from.)
            _ if (self.source.starts_with("act:") || self.source.starts_with(ACTION)) && self.buff.is_some() => self.buff.as_ref().map_or(String::new(), |b| b.badge_in(fixed, cut)),
            // (A spell's: its name cut, or what it does when that reads like an ability, Confusion's CON.)
            _ if self.buff.is_some() => cut_apart(fixed, cut, BadgeWord::Source, self.source.split('@').next().unwrap_or("")).unwrap_or_else(|| self.buff.as_ref().map_or(String::new(), |b| b.badge_in(fixed, cut))),
            (Some(Condition::Exhaustion), _) => format!("{}{}", fixed("EXH", "EXH"), self.level),
            (Some(c), _) if c != Condition::Any => fixed(c.badge(), c.badge()),
            (_, Some(o)) => o.damage_type.map_or_else(|| fixed("REG", "REG"), |t| cut_apart(fixed, cut, BadgeWord::DamageType, t.id()).unwrap_or_else(|| fixed("DMG", "DMG"))),
            _ => "?".into(),
        };
        // (Over a minute in minutes, from an hour on in hours: Aid's eight.)
        match self.remaining {
            Some(r) if r >= 3600.0 => format!("{label} {}{}", (r / 3600.0).ceil() as i32, fixed("h", "h")),
            Some(r) if r > 60.0 => format!("{label} {}{}", (r / 60.0).ceil() as i32, fixed("min", "min")),
            Some(r) => format!("{label} {}", r.ceil() as i32),
            None => label,
        }
    }

    /// The badge colour.
    pub fn color(&self) -> [u8; 3] {
        if self.buff == Some(Buff::Burning) {
            return [240, 120, 30];
        }
        if self.buff.is_some() {
            return [120, 170, 240];
        }
        match (self.condition, &self.ongoing) {
            (Some(c), _) if c != Condition::Any => c.color(),
            (_, Some(o)) if o.damage_type.is_none() => [230, 80, 120],
            (_, Some(o)) if o.damage_type == Some(DamageType::Fire) => [240, 120, 30],
            _ => [200, 160, 90],
        }
    }
}

/// Starts what `spec` gives (its saving throw already failed or there is none). A condition that
/// is running lasts the longer of the two; exhaustion adds levels (up to 6); ongoing damage of
/// the same dice and type restarts.
pub fn apply(list: &mut Vec<ActiveCondition>, spec: &ConditionSpec) {
    apply_from(list, spec, "");
}

/// [`apply`] with what gave it (a spell's id: [`remove_source`] ends it).
pub fn apply_from(list: &mut Vec<ActiveCondition>, spec: &ConditionSpec, source: &str) {
    if spec.is_nothing() {
        return;
    }
    // (Freedom of Movement, Mind Blank: a condition it can't get.)
    if let Some(c) = spec.condition {
        if buffs(list).any(|b| matches!(b, Buff::ConditionImmunity { conditions } if conditions.contains(&c))) {
            return;
        }
    }
    // A boon or bane runs on its own (the same one from the same source is renewed).
    if spec.buff == Some(Buff::Burning) {
        set_alight(list);
    } else if let Some(b) = &spec.buff {
        apply_buff(list, b.clone(), spec.seconds, if source.is_empty() { BOON } else { source });
    }
    if spec.buff.is_some() && spec.condition.is_none_or(|c| c == Condition::Any) && spec.ongoing.is_none() {
        return;
    }
    let remaining = (spec.seconds > 0.0).then_some(spec.seconds);
    let condition = spec.condition.filter(|c| *c != Condition::Any);
    let same = |a: &ActiveCondition| match condition {
        Some(c) => a.condition == Some(c),
        None => a.condition.is_none() && a.ongoing == spec.ongoing,
    };
    match list.iter_mut().find(|a| same(a)) {
        Some(a) => {
            // (The longer one's turns count it.)
            if remaining.is_none_or(|y| a.remaining.is_some_and(|x| y >= x)) {
                a.turns_of.clear();
            }
            a.remaining = match (a.remaining, remaining) {
                (None, _) | (_, None) => None,
                (Some(x), Some(y)) => Some(x.max(y)),
            };
            if condition == Some(Condition::Exhaustion) {
                a.level = (a.level + spec.level.max(1)).min(6);
            }
            if spec.ongoing.is_some() {
                a.ongoing = spec.ongoing.clone();
            }
            if !source.is_empty() {
                a.source = source.to_string();
            }
        }
        None => list.push(ActiveCondition {
            condition,
            level: if condition == Some(Condition::Exhaustion) { spec.level.clamp(1, 6) } else { 0 },
            remaining,
            ongoing: spec.ongoing.clone(),
            next_round: 0.0,
            source: source.to_string(),
            buff: None,
            by: String::new(),
            turns_of: String::new(),
            escape: 0,
            repeat: None,
            hurt_ends: false,
            hurt_by_giver: false, ally_hurt_ends: false, act_ends: false,
            lasts_while: LastsWhile::Always,
            shaken: false,
            on_source_turn: false,
            shares: false,
            since: None,
        }),
    }
}

/// [`apply_from`] with its rounds counted on the turns of `turns_of` (`player` or a uid; `ActiveCondition::turns_of`); one
/// that is there already and lasts longer keeps its own.
pub fn apply_counted(list: &mut Vec<ActiveCondition>, spec: &ConditionSpec, source: &str, turns_of: &str) {
    let same = |a: &ActiveCondition| if spec.buff.is_some() { a.buff == spec.buff } else { a.buff.is_none() && a.condition == spec.condition };
    let longer = spec.buff.is_none() && list.iter().any(|a| same(a) && a.remaining.is_none_or(|r| spec.seconds > 0.0 && r > spec.seconds));
    apply_from(list, spec, source);
    if longer {
        return;
    }
    if let Some(a) = list.iter_mut().rev().find(|a| same(a)) {
        a.turns_of = turns_of.to_string();
    }
}

/// Marks who gave condition `c` (`player` or a uid) and its escape DC (0 = none) on the active
/// one (after [`apply`]).
pub fn set_origin(list: &mut [ActiveCondition], c: Condition, by: &str, escape: i32) {
    if let Some(a) = list.iter_mut().find(|a| a.condition == Some(c)) {
        a.by = by.to_string();
        if escape > 0 {
            a.escape = escape;
        }
    }
}

/// Who gave condition `c` ("" = unknown or not there).
pub fn origin_of(list: &[ActiveCondition], c: Condition) -> &str {
    list.iter().find(|a| a.condition == Some(c)).map_or("", |a| a.by.as_str())
}

/// What was taken off the hit point maximum of who has `list`: by the conditions on it (an otyugh's bite), by hits and spells
/// ([`lower_max_hp`]); less what a spell adds to it ([`max_hp_more`]: below 0 when that is more).
pub fn max_hp_lost(list: &[ActiveCondition]) -> i32 {
    let bites: i32 = list.iter().filter_map(|a| a.repeat.as_ref()).map(|r| r.max_hp_lost).sum();
    bites + buffs(list).map(|b| if let Buff::LessMaxHp { hp } = b { *hp } else { 0 }).sum::<i32>() - max_hp_more(list)
}

/// What spells add to the hit point maximum of who has `list` (`Buff::MoreMaxHp`: Aid, Heroes' Feast): the same spell from several
/// casters once, the highest.
pub fn max_hp_more(list: &[ActiveCondition]) -> i32 {
    let mut best: std::collections::BTreeMap<&str, i32> = Default::default();
    for a in list {
        if let Some(Buff::MoreMaxHp { hp }) = &a.buff {
            let n = best.entry(a.source.split('@').next().unwrap_or("")).or_insert(0);
            *n = (*n).max(*hp);
        }
    }
    best.values().sum()
}

/// `n` more off the hit point maximum, until a long rest (SRD 5.2.1: a wight's Life Drain, Harm).
pub fn lower_max_hp(list: &mut Vec<ActiveCondition>, n: i32) {
    if let Some(Buff::LessMaxHp { hp }) = list.iter_mut().find(|a| a.source == MAX_HP).and_then(|a| a.buff.as_mut()) {
        *hp += n;
        return;
    }
    apply_buff(list, Buff::LessMaxHp { hp: n }, 0.0, MAX_HP);
}

/// A long rest is finished: what was taken off the hit point maximum is back, unless a curse (a mummy's) or a poison that takes
/// it (an otyugh's, a death dog's) keeps it away.
pub fn max_hp_rested(list: &mut Vec<ActiveCondition>) {
    let kept = curses(list).any(|d| d.keeps_max_hp || d.no_rest) || list.iter().filter_map(|a| a.repeat.as_ref()).any(|r| r.rest && !r.max_hp_dice.is_empty());
    if !kept {
        list.retain(|a| a.source != MAX_HP);
    }
}

/// Magic gives back all that was taken off the hit point maximum (Greater Restoration); what goes on taking it goes on.
pub fn restore_max_hp(list: &mut Vec<ActiveCondition>) {
    list.retain(|a| !matches!(a.buff, Some(Buff::LessMaxHp { .. })));
    list.iter_mut().filter_map(|a| a.repeat.as_mut()).for_each(|r| r.max_hp_lost = 0);
}

/// What the curses in `list` do.
pub fn curses(list: &[ActiveCondition]) -> impl Iterator<Item = &CurseDoes> {
    buffs(list).filter_map(|b| if let Buff::Curse { does, .. } = b { Some(does) } else { None })
}

/// Whether who has `list` can't regain hit points (Chill Touch, a mummy's curse); `in_water`: it stands in water.
pub fn no_healing(list: &[ActiveCondition], in_water: bool) -> bool {
    buffs(list).any(|b| matches!(b, Buff::NoHealing)) || curses(list).any(|d| d.no_healing && !(in_water && d.heals_in_water))
}

/// Ends the conditions `source` gave (a spell whose concentration ended). Returns how many.
pub fn remove_source(list: &mut Vec<ActiveCondition>, source: &str) -> usize {
    let before = list.len();
    list.retain(|a| source.is_empty() || a.source != source);
    before - list.len()
}

/// Ends a grapple with what was only for as long as it (a constricting snake's Restrained): what the same action gave, and
/// the restraint without an end of its own that the grappler laid on with its hit.
pub fn end_grapple(list: &mut Vec<ActiveCondition>) {
    let Some(g) = list.iter().find(|a| a.condition == Some(Condition::Grappled)).cloned() else { return };
    remove(list, Condition::Grappled);
    if g.source.starts_with(ACTION) {
        remove_source(list, &g.source);
    }
    list.retain(|a| g.by.is_empty() || a.by != g.by || a.condition != Some(Condition::Restrained) || a.remaining.is_some() || a.escape > 0);
}

/// Ends a condition (`Any` = everything, ongoing damage too). Returns how many ended.
pub fn remove(list: &mut Vec<ActiveCondition>, condition: Condition) -> usize {
    let before = list.len();
    list.retain(|a| condition != Condition::Any && a.condition != Some(condition));
    before - list.len()
}

/// Lowers exhaustion by `levels` (it ends at 0).
pub fn lower_exhaustion(list: &mut Vec<ActiveCondition>, levels: u8) {
    for a in list.iter_mut().filter(|a| a.condition == Some(Condition::Exhaustion)) {
        a.level = a.level.saturating_sub(levels);
    }
    list.retain(|a| a.condition != Some(Condition::Exhaustion) || a.level > 0);
}

/// Sets exhaustion to `level` (0 = none).
pub fn set_exhaustion(list: &mut Vec<ActiveCondition>, level: u8) {
    remove(list, Condition::Exhaustion);
    if level > 0 {
        apply(list, &ConditionSpec { level: level.min(6), ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
    }
}

/// What exhaustion takes off every D20 Test (an ability check, a saving throw, an attack roll, initiative, a death
/// saving throw): 2 a level (SRD 5.2.1, *Exhaustion*).
pub fn d20_penalty(list: &[ActiveCondition]) -> i32 {
    2 * exhaustion(list) as i32
}

/// Exhaustion's level (0 = none).
pub fn exhaustion(list: &[ActiveCondition]) -> u8 {
    list.iter().filter(|a| a.condition == Some(Condition::Exhaustion)).map(|a| a.level).max().unwrap_or(0)
}

pub fn has(list: &[ActiveCondition], c: Condition) -> bool {
    if c == Condition::Any {
        return list.iter().any(|a| a.condition.is_some_and(|x| x != Condition::Any));
    }
    list.iter().any(|a| a.condition == Some(c))
}

/// One round's ongoing damage or healing: the amount rolled and its type (`None` = healing).
pub type Tick = (i32, Option<DamageType>);

/// Advances the conditions by `dt` seconds, drops those that ran out and returns the ongoing
/// damage and healing that came due (once when it starts, then every round while it lasts).
pub fn tick(list: &mut Vec<ActiveCondition>, dt: f32) -> Vec<Tick> {
    tick_where(list, dt, |_| true)
}

/// [`tick`] where only what `runs` says loses time (a spell's effect counts its rounds on its caster's turns, not on those of
/// whoever has it); ongoing damage and healing come for all of them.
pub fn tick_where(list: &mut Vec<ActiveCondition>, dt: f32, runs: impl Fn(&ActiveCondition) -> bool) -> Vec<Tick> {
    // (A little slack: a 12 second condition gives two rounds, not a third at its very end.)
    const EPS: f32 = 1e-3;
    let mut out = Vec::new();
    for a in list.iter_mut() {
        let runs = runs(a);
        if let Some(r) = a.remaining.as_mut().filter(|_| runs) {
            *r -= dt;
        }
        if a.remaining.is_some_and(|r| r <= EPS) {
            continue;
        }
        // (One that falls on its giver's turns: `Game::damage_on_own_turn`.)
        if let Some(o) = a.ongoing.as_ref().filter(|_| !a.on_source_turn) {
            a.next_round -= dt;
            if a.next_round <= EPS {
                a.next_round += ROUND;
                let amount = super::Expr::parse(&o.dice).map(|e| e.roll(&super::dice::NoMods).total).unwrap_or(0).max(0) as i32;
                out.push((amount, o.damage_type));
            }
        }
    }
    list.retain(|a| a.remaining.is_none_or(|r| r > EPS) && (a.condition.is_some_and(|c| c != Condition::Any) || a.ongoing.is_some() || a.buff.is_some()));
    out
}

/// Lets `hours` pass for the conditions with a duration (a long rest): those that last less end, the others
/// go on with what is left (no ongoing damage is dealt: it is no fight's rounds).
pub fn pass_hours(list: &mut Vec<ActiveCondition>, hours: f32) {
    let secs = hours.max(0.0) * 3600.0;
    for a in list.iter_mut() {
        if let Some(r) = &mut a.remaining {
            *r -= secs;
        }
    }
    list.retain(|a| a.remaining.is_none_or(|r| r > 1e-3));
}

/// Whether whoever has `list` can act (attack, interact, use things).
pub fn can_act(list: &[ActiveCondition]) -> bool {
    list.is_empty() || rules(list).can_act
}

/// What a creature's conditions do, all together.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    /// Disadvantage on ability checks (poisoned, frightened).
    pub check_disadvantage: bool,
    /// Disadvantage on every saving throw (none of the SRD 5.2.1's conditions: kept for effects that give it).
    pub save_disadvantage: bool,
    /// Disadvantage on DEX saving throws (restrained).
    pub dex_save_disadvantage: bool,
    /// STR and DEX saving throws fail (paralyzed, petrified, stunned, unconscious).
    pub str_dex_saves_fail: bool,
    /// Checks that need sight fail (blinded).
    pub sight_checks_fail: bool,
    /// Checks that need hearing fail (deafened).
    pub hearing_checks_fail: bool,
    /// Disadvantage on attack rolls (for 0.29's attacks).
    pub attack_disadvantage: bool,
    /// Movement: 1 = as usual, 0.5 = half, 0 = none.
    pub speed: f32,
    /// What every D20 Test's roll is reduced by: 2 a level of exhaustion (SRD 5.2.1).
    pub d20_penalty: i32,
    /// Feet of speed less: 5 a level of exhaustion (SRD 5.2.1).
    pub speed_less_ft: u32,
    /// Can attack, interact, use items and cast (not incapacitated).
    pub can_act: bool,
    /// Lies on the ground (prone, unconscious).
    pub lying: bool,
    pub invisible: bool,
    pub blinded: bool,
    pub charmed: bool,
    pub frightened: bool,
    /// Hits against it are critical (paralyzed, unconscious).
    pub hits_crit: bool,
    /// Resistant to all damage (petrified).
    pub resist_all: bool,
    /// Exhaustion 6: death (SRD 5.2.1).
    pub dead: bool,
}

/// What `list` does to whoever has it.
pub fn rules(list: &[ActiveCondition]) -> Rules {
    use Condition::*;
    let on = |c: Condition| has(list, c);
    let exh = exhaustion(list);
    let incapacitated = on(Incapacitated) || on(Paralyzed) || on(Petrified) || on(Stunned) || on(Unconscious);
    // (SRD 5.2.1: Speed 0 for the grappled, restrained, paralyzed, petrified, unconscious; a stunned one can move.)
    let still = on(Grappled) || on(Restrained) || on(Paralyzed) || on(Petrified) || on(Unconscious);
    let half = on(Prone);
    Rules {
        check_disadvantage: on(Poisoned) || on(Frightened),
        save_disadvantage: false,
        dex_save_disadvantage: on(Restrained),
        str_dex_saves_fail: on(Paralyzed) || on(Petrified) || on(Stunned) || on(Unconscious),
        sight_checks_fail: on(Blinded),
        hearing_checks_fail: on(Deafened),
        attack_disadvantage: on(Poisoned) || on(Frightened) || on(Prone) || on(Restrained) || on(Blinded),
        speed: if still {
            0.0
        } else if half {
            0.5
        } else {
            1.0
        },
        d20_penalty: d20_penalty(list),
        speed_less_ft: 5 * exh as u32,
        can_act: !incapacitated && exh < 6,
        lying: on(Prone) || on(Unconscious),
        invisible: on(Invisible),
        blinded: on(Blinded),
        charmed: on(Charmed),
        frightened: on(Frightened),
        hits_crit: on(Paralyzed) || on(Unconscious),
        resist_all: on(Petrified),
        dead: exh >= 6,
    }
}

/// Status lines: every condition's [`ActiveCondition::status`].
pub fn describe(list: &[ActiveCondition]) -> Vec<String> {
    list.iter().map(ActiveCondition::status).collect()
}

/// Whether a check of `what` (a skill id or `ability:tool`) needs sight / hearing (blinded,
/// deafened characters fail it).
pub fn needs_sight(what: &str) -> bool {
    matches!(what, "perception" | "investigation")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A condition a spell's target saves against again (Hold Person) keeps that in a save game,
    /// and the SRD 5.2.1's new boons and banes have their badges.
    #[test]
    fn a_repeated_save_is_kept_and_new_buffs_are_badged() {
        let mut list = Vec::new();
        apply_from(&mut list, &ConditionSpec::new(Condition::Paralyzed, 60.0), "hold-person@player");
        list[0].repeat = Some(RepeatSave { ability: "wis".into(), dc: 15, ..Default::default() });
        let text = ron::to_string(&list).unwrap();
        let back: Vec<ActiveCondition> = ron::from_str(&text).unwrap();
        assert_eq!(back, list);
        // (One without: nothing written for it.)
        list[0].repeat = None;
        assert!(!ron::to_string(&list).unwrap().contains("repeat"));
        let badges: Vec<String> = [Buff::NoHealing, Buff::Exposed { once: true }, Buff::DamageDie { dice: "1d8".into(), minus: true }, Buff::Again { spell: "spiritual-weapon".into(), slot: 2, mode: 0, waits: false }].iter().map(|b| b.badge()).collect();
        assert_eq!(badges, ["-HP", "EXP", "-DMG", "AGN"]);
    }

    /// What a failed save leaves (SRD 5.2.1): its bane reaches what it names, a grapple takes the restraint of the same action
    /// along, and what ends it is kept in a save game.
    #[test]
    fn a_failed_saves_banes_reach_what_they_name_and_a_grapple_ends_whole() {
        use crate::srd::Ability;
        let bane = |ability: Option<Ability>, once: bool| Buff::Disadvantage { saves: false, attacks: !once, checks: !once, once, ability };
        let mut list = Vec::new();
        apply_buff(&mut list, bane(Some(Ability::Str), false), 6.0, "ray-of-enfeeblement@player");
        assert!(check_banes(&list, Ability::Str, false) && !check_banes(&list, Ability::Dex, false) && !check_banes(&list, Ability::Str, true));
        assert!(attack_bane(&bane(Some(Ability::Str), false), Some(Ability::Str), false) && !attack_bane(&bane(Some(Ability::Str), false), Some(Ability::Dex), true));
        assert!(attack_bane(&bane(None, true), None, false) && !check_banes(&[], Ability::Str, false));
        list.clear();
        apply_from(&mut list, &ConditionSpec::new(Condition::Grappled, 0.0), "action:Constrict@5");
        apply_from(&mut list, &ConditionSpec::new(Condition::Restrained, 0.0), "action:Constrict@5");
        apply_from(&mut list, &ConditionSpec::new(Condition::Poisoned, 60.0), "sting@7");
        (list[2].hurt_ends, list[2].lasts_while) = (true, LastsWhile::Able);
        end_grapple(&mut list);
        assert_eq!(list.iter().map(|a| a.condition).collect::<Vec<_>>(), [Some(Condition::Poisoned)]);
        let back: Vec<ActiveCondition> = ron::from_str(&ron::to_string(&list).unwrap()).unwrap();
        assert_eq!(back, list);
    }

    #[test]
    fn item_boons_are_badged_by_what_they_do() {
        let mut list = Vec::new();
        apply_buff(&mut list, Buff::AbilityScore { ability: crate::srd::Ability::Str, score: 21 }, 3600.0, "item:elixir_strength@player");
        apply_buff(&mut list, Buff::Resistance { types: vec!["fire".into()] }, 60.0, "item:potion-of-resistance-fire@player");
        apply_buff(&mut list, Buff::AttackDie { dice: "1d4".into(), minus: false }, 60.0, "bless@player");
        let badges: Vec<String> = list.iter().map(|a| a.badge()).collect();
        assert_eq!(badges, vec!["STR 1h", "FIR 60", "BLE 60"]);
        let long = |secs| {
            let mut list = Vec::new();
            apply_buff(&mut list, Buff::AttackDie { dice: "1d4".into(), minus: false }, secs, "bless@player");
            list[0].badge()
        };
        assert_eq!((long(8.0 * 3600.0), long(600.0)), ("BLE 8h".to_string(), "BLE 10min".to_string()), "a long one is said in hours or minutes, not in thousands of seconds");
    }

    fn with(c: Condition) -> Vec<ActiveCondition> {
        let mut l = Vec::new();
        apply(&mut l, &ConditionSpec::new(c, 10.0));
        l
    }

    #[test]
    fn every_condition_has_its_rules() {
        let none = rules(&[]);
        assert_eq!((none.speed, none.can_act, none.check_disadvantage, none.lying), (1.0, true, false, false));
        use Condition::*;
        for c in Condition::ALL {
            let r = rules(&with(c));
            let expect_speed = match c {
                // (SRD 5.2.1: a stunned creature can move.)
                Grappled | Restrained | Paralyzed | Petrified | Unconscious => 0.0,
                Prone => 0.5,
                _ => 1.0,
            };
            assert_eq!(r.speed, expect_speed, "{c:?} speed");
            assert_eq!(r.can_act, !matches!(c, Incapacitated | Paralyzed | Petrified | Stunned | Unconscious), "{c:?} acts");
            assert_eq!(r.check_disadvantage, matches!(c, Poisoned | Frightened), "{c:?} checks");
            assert_eq!(r.d20_penalty, if c == Exhaustion { 2 } else { 0 }, "{c:?} d20 tests");
            assert_eq!(r.str_dex_saves_fail, matches!(c, Paralyzed | Petrified | Stunned | Unconscious), "{c:?} saves");
            assert_eq!(r.lying, matches!(c, Prone | Unconscious), "{c:?} lying");
            assert_eq!(r.hits_crit, matches!(c, Paralyzed | Unconscious), "{c:?} crits");
            assert_eq!(r.resist_all, c == Petrified);
            assert_eq!(r.sight_checks_fail, c == Blinded);
            assert_eq!(r.hearing_checks_fail, c == Deafened);
            assert_eq!(r.dex_save_disadvantage, c == Restrained);
            assert_eq!((r.invisible, r.blinded, r.charmed, r.frightened), (c == Invisible, c == Blinded, c == Charmed, c == Frightened));
            assert!(!c.badge().is_empty() && c.badge().is_ascii());
            assert_eq!(Condition::parse(c.id()), Some(c));
        }
    }

    #[test]
    fn exhaustion_has_six_levels() {
        // SRD 5.2.1: each level takes 2 off every d20 test and 5 ft off the speed; level 6 is death.
        let mut l = Vec::new();
        apply(&mut l, &ConditionSpec::new(Condition::Exhaustion, 0.0));
        let r = rules(&l);
        assert_eq!((exhaustion(&l), r.d20_penalty, r.speed_less_ft, r.speed, r.check_disadvantage), (1, 2, 5, 1.0, false));
        apply(&mut l, &ConditionSpec::new(Condition::Exhaustion, 0.0));
        let r = rules(&l);
        assert_eq!((exhaustion(&l), r.d20_penalty, r.speed_less_ft, r.speed), (2, 4, 10, 1.0), "no half speed any more");
        apply(&mut l, &ConditionSpec { level: 2, ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
        let r = rules(&l);
        assert_eq!((exhaustion(&l), r.d20_penalty, r.save_disadvantage, r.attack_disadvantage, r.can_act), (4, 8, false, false, true));
        apply(&mut l, &ConditionSpec::new(Condition::Exhaustion, 0.0));
        assert_eq!((rules(&l).speed, rules(&l).speed_less_ft, rules(&l).dead), (1.0, 25, false), "level 5 still walks");
        apply(&mut l, &ConditionSpec { level: 3, ..ConditionSpec::new(Condition::Exhaustion, 0.0) });
        assert_eq!(exhaustion(&l), 6);
        assert!(rules(&l).dead && !rules(&l).can_act);
        assert_eq!(d20_penalty(&l), 12);
        lower_exhaustion(&mut l, 1);
        assert_eq!(exhaustion(&l), 5);
        tick(&mut l, 1000.0);
        assert_eq!(exhaustion(&l), 5, "until a rest");
        set_exhaustion(&mut l, 0);
        assert!(l.is_empty());
        assert_eq!(d20_penalty(&l), 0);
    }

    /// The built-in rules text (the editor's hover texts) says what the engine does: the condition texts are the same.
    #[test]
    fn the_rules_text_of_the_conditions_is_the_engines() {
        for c in Condition::ALL {
            assert_eq!(crate::srd::rules::condition_text(c.id()), Some(c.rules_text()), "{c:?}");
        }
    }

    #[test]
    fn a_long_rest_lets_hours_pass_for_timed_conditions() {
        let mut l = Vec::new();
        apply(&mut l, &ConditionSpec::new(Condition::Poisoned, 3600.0));
        apply(&mut l, &ConditionSpec::new(Condition::Charmed, 24.0 * 3600.0));
        apply(&mut l, &ConditionSpec::new(Condition::Exhaustion, 0.0));
        pass_hours(&mut l, 8.0);
        assert!(!has(&l, Condition::Poisoned), "an hour's poison is over after 8 hours");
        assert!(has(&l, Condition::Charmed), "a day's charm goes on (SRD 5.2.1: a long rest ends no condition by itself)");
        assert_eq!(exhaustion(&l), 1, "exhaustion has no duration");
    }

    #[test]
    fn ongoing_damage_comes_every_round() {
        let mut l = Vec::new();
        let spec = ConditionSpec { ongoing: Some(Ongoing { dice: "2".into(), damage_type: Some(DamageType::Poison) }), ..ConditionSpec::new(Condition::Poisoned, 12.0) };
        apply(&mut l, &spec);
        let mut hits = Vec::new();
        for _ in 0..130 {
            hits.extend(tick(&mut l, 0.1));
        }
        // At once, after 6 s; then it is over (12 s).
        assert_eq!(hits, vec![(2, Some(DamageType::Poison)), (2, Some(DamageType::Poison))]);
        assert!(l.is_empty());
        apply(&mut l, &ConditionSpec { condition: None, seconds: 0.0, level: 0, save: None, ongoing: Some(Ongoing { dice: "1".into(), damage_type: None }), buff: None });
        assert_eq!(tick(&mut l, 0.1), vec![(1, None)], "healing");
        assert_eq!(remove(&mut l, Condition::Any), 1);
    }

    #[test]
    fn applying_again_lasts_longer() {
        let mut l = with(Condition::Prone);
        tick(&mut l, 8.0);
        apply(&mut l, &ConditionSpec::new(Condition::Prone, 1.0));
        assert_eq!((l.len(), l[0].remaining), (1, Some(2.0)));
        apply(&mut l, &ConditionSpec::new(Condition::Prone, 0.0));
        assert_eq!(l[0].remaining, None, "until removed");
        assert!(has(&l, Condition::Any));
        assert_eq!(remove(&mut l, Condition::Poisoned), 0);
        assert_eq!(remove(&mut l, Condition::Prone), 1);
        assert!(!has(&l, Condition::Any));
    }

    #[test]
    fn a_sense_is_a_boon() {
        let spec = ConditionSpec::boon(Buff::Sense { sense: Sense::Truesight, feet: 120 }, 3600.0);
        assert_eq!(ron::from_str::<ConditionSpec>(&ron::to_string(&spec).unwrap()).unwrap(), spec);
        let mut l = Vec::new();
        apply(&mut l, &spec);
        assert_eq!(l[0].badge(), "TRU 1h");
        assert_eq!(Sense::ALL.map(Sense::id), ["darkvision", "blindsight", "tremorsense", "truesight", "see invisibility"]);
    }

    #[test]
    fn a_boon_rides_on_an_effect() {
        let spec = ConditionSpec::boon(Buff::PoisonSaves, 3600.0);
        let text = ron::to_string(&spec).unwrap();
        assert_eq!(ron::from_str::<ConditionSpec>(&text).unwrap(), spec);
        assert!(!spec.is_nothing() && spec.summary().contains("PSN"));
        let mut l = Vec::new();
        apply(&mut l, &spec);
        assert_eq!((l.len(), l[0].buff.clone(), l[0].badge()), (1, Some(Buff::PoisonSaves), "PSN 1h".to_string()));
        assert_eq!(ron::from_str::<ConditionSpec>("(condition: Some(Poisoned), seconds: 6.0)").unwrap().buff, None);
    }

    /// Every name reads back; one that is none of them is `Any` (and said).
    #[test]
    fn a_condition_that_is_none_reads_as_any() {
        for c in Condition::ALL.into_iter().chain([Condition::Any]) {
            assert_eq!(ron::from_str::<Condition>(&ron::to_string(&c).unwrap()).unwrap(), c);
        }
        let spec: ConditionSpec = ron::from_str("(condition: Some(Posioned), seconds: 6.0)").unwrap();
        assert!(spec.condition == Some(Condition::Any) && spec.is_nothing());
        assert!(ron::from_str::<Condition>("Poisoned(3)").is_err());
    }

    #[test]
    fn conditions_round_trip() {
        let s = ConditionSpec { level: 2, save: Some(SaveDc { ability: "con".into(), dc: 10 }), ongoing: Some(Ongoing { dice: "1d4".into(), damage_type: Some(DamageType::Acid) }), ..ConditionSpec::new(Condition::Exhaustion, 0.0) };
        let back: ConditionSpec = ron::from_str(&ron::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(s.summary(), "Exhaustion +2 + 1d4 acid per round (CON DC 10)");
        let a = ActiveCondition { condition: Some(Condition::Poisoned), level: 0, turns_of: String::new(), remaining: Some(3.0), ongoing: None, next_round: 0.0, source: String::new(), buff: None, by: String::new(), escape: 0, repeat: None, hurt_ends: false, hurt_by_giver: false, ally_hurt_ends: false, act_ends: false, lasts_while: LastsWhile::Always, shaken: false, shares: false, since: None, on_source_turn: false };
        let back: ActiveCondition = ron::from_str(&ron::to_string(&a).unwrap()).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn guidance_is_spent_and_enhance_ability_gives_advantage() {
        let mut l = Vec::new();
        apply_buff(&mut l, Buff::CheckDie { dice: "1d4".into() }, 60.0, "guidance@player");
        apply_buff(&mut l, Buff::CheckAdvantage { ability: Some(crate::srd::Ability::Str) }, 60.0, "enhance-ability@player");
        let (adv, dice, spent) = check_boons(&l, crate::srd::Ability::Str, "", false);
        assert!(adv && dice == ["1d4"] && spent);
        assert!(!check_boons(&l, crate::srd::Ability::Dex, "", false).0);
        assert!(check_boons(&l, crate::srd::Ability::Str, "", true).1.is_empty(), "no die on saves");
        spend_check_dice(&mut l);
        assert_eq!(l.len(), 1);
        apply_buff(&mut l, Buff::Hope, 60.0, "beacon-of-hope@player");
        assert!(check_boons(&l, crate::srd::Ability::Wis, "", true).0);
    }

    #[test]
    fn freedom_of_movement_keeps_paralysis_off() {
        let mut l = Vec::new();
        apply_buff(&mut l, Buff::ConditionImmunity { conditions: vec![Condition::Paralyzed] }, 60.0, "freedom-of-movement@player");
        apply(&mut l, &ConditionSpec::new(Condition::Paralyzed, 12.0));
        apply(&mut l, &ConditionSpec::new(Condition::Prone, 12.0));
        assert!(!has(&l, Condition::Paralyzed) && has(&l, Condition::Prone));
    }

    /// Holy Aura and Foresight: advantage on saves (and on checks only when the buff says so).
    #[test]
    fn an_advantage_buff_covers_what_it_names() {
        let mut l = Vec::new();
        apply_buff(&mut l, Buff::Advantage { saves: true, attacks: false, checks: false, only: Vec::new() }, 60.0, "holy-aura@player");
        assert!(check_boons(&l, crate::srd::Ability::Dex, "", true).0);
        assert!(!check_boons(&l, crate::srd::Ability::Dex, "", false).0);
        apply_buff(&mut l, Buff::Advantage { saves: true, attacks: true, checks: true, only: Vec::new() }, 60.0, "foresight@player");
        assert!(check_boons(&l, crate::srd::Ability::Str, "athletics", false).0);
        assert_eq!(Buff::Advantage { saves: true, attacks: false, checks: false, only: Vec::new() }.badge(), "ADV");
        assert_eq!(Buff::Guarded.badge(), "GRD");
    }
    /// What lasts until the end of a turn has a half round more than what ends at its start; a condition given again keeps
    /// the longer time, and the turns that count it.
    #[test]
    fn the_longer_of_two_keeps_whose_turns_count_it() {
        assert_eq!([LastsUntil::SourceStart, LastsUntil::SourceEnd, LastsUntil::TargetStart, LastsUntil::TargetEnd].map(|u| (u.secs(0), u.secs(1), u.secs(10), u.on_target())), [(6.0, 6.0, 60.0, false), (9.0, 9.0, 60.0, false), (6.0, 6.0, 60.0, true), (9.0, 9.0, 60.0, true)]);
        let mut list = Vec::new();
        let stunned = |secs: f32| ConditionSpec::new(Condition::Stunned, secs);
        apply_counted(&mut list, &stunned(60.0), "", "7");
        apply_counted(&mut list, &stunned(6.0), "", "player");
        assert_eq!((list.len(), list[0].remaining, list[0].counter()), (1, Some(60.0), Some("7")));
        // (A spell's for longer: counted on its caster's.)
        apply_from(&mut list, &stunned(600.0), "hold@9");
        assert_eq!((list[0].remaining, list[0].counter()), (Some(600.0), Some("9")));
        // (Until removed: nobody counts it.)
        apply(&mut list, &stunned(0.0));
        apply_counted(&mut list, &stunned(6.0), "", "player");
        assert_eq!((list[0].remaining, list[0].turns_of.as_str()), (None, ""));
    }
}
