//! SRD stat blocks: what a character is by the rules (abilities, armor class, hit points, speed,
//! senses, proficiencies, challenge). A character definition may have one
//! (`CharacterDef::stats`), a placed character its own (`EntityInstance::stats`). The SRD's NPC
//! stat blocks (commoner, guard, bandit, tough…) are the templates: `npcs.ron`, written from the
//! SRD 5.2.1 document and built into the engine.

use serde::{Deserialize, Serialize};

use super::Abilities;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatBlock {
    /// The template it came from (`guard`; "" = filled in by hand).
    pub template: String,
    /// The template's name as the SRD writes it ("Bandit Captain").
    pub name: String,
    pub abilities: Abilities,
    pub ac: i32,
    /// Its hit points (the average of `hit_dice`).
    pub hp: i32,
    /// "2d8+2".
    pub hit_dice: String,
    pub speed_ft: u32,
    pub darkvision_ft: u32,
    /// Skills and saving throws it is proficient in (`perception`, `save:dex`).
    pub proficiencies: Vec<String>,
    /// As the SRD writes them ("any one language (usually Common)").
    pub languages: String,
    /// Its alignment on the two axes (0.42; "unaligned" for beasts and objects). Until 0.42 the SRD's
    /// words ("lawful evil"), which still read.
    #[serde(skip_serializing_if = "crate::alignment::Alignment::is_unaligned")]
    pub alignment: crate::alignment::Alignment,
    /// Challenge rating: "0", "1/8", "2".
    pub cr: String,
    /// The experience it is worth.
    pub xp: u32,
    /// Damage types it takes half / no / double damage from (`fire`, or the SRD's words
    /// "bludgeoning, piercing, and slashing from nonmagical attacks").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub immunities: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vulnerabilities: Vec<String>,
    /// Conditions it can't get (`poisoned`, `exhaustion`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub condition_immunities: Vec<String>,
    /// Its attacks (the SRD's actions with an attack roll).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<StatAttack>,
    /// How many attacks its Attack action makes (Multiattack; 0 = one).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub multiattack: u32,
    /// What its Multiattack is made of, when it isn't simply so many of any of its attacks: which attacks, which save actions
    /// and which spells, and how many times each ("two Claw attacks and uses Bite"). Whatever isn't named here takes the whole
    /// action instead. *Attacks per action* is then how many attacks these parts hold.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub multiattack_of: Vec<MultiPart>,
    /// Its size (scales the look; fights: one tile for everyone until 0.32).
    #[serde(skip_serializing_if = "Size::is_medium")]
    pub size: Size,
    /// The SRD's creature type with the subtype ("beast", "humanoid (goblinoid)").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub creature_type: String,
    /// Other speeds than walking, in feet.
    #[serde(skip_serializing_if = "Speeds::is_none")]
    pub speeds: Speeds,
    /// Its senses as the SRD writes them ("blindsight 30 ft., passive Perception 10").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub senses: String,
    /// The SRD's texts of its traits and of the actions, reactions and legendary actions that
    /// aren't plain attacks (they act with 0.32; the editor and the bestiary show them).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<StatFeature>,
    /// Its spells (the SRD's *Spellcasting* and *Innate Spellcasting*): cast in fights by the AI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spellcasting: Option<StatSpellcasting>,
    /// Its actions with a saving throw instead of an attack roll (a dragon's breath, a wing
    /// beat): an area or a creature, the save, damage, a condition, recharge.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<StatAction>,
    /// Its legendary actions: taken at the end of other creatures' turns, `legendary_points` a
    /// round.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legendary: Vec<StatLegendary>,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub legendary_points: u32,
    /// Legendary Resistance: failed saves it turns into successes, a day.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub legendary_resistance: u32,
    /// Regeneration: hit points at the start of its turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regeneration: Option<Regeneration>,
    /// Pack Tactics: advantage on attacks when an ally stands next to the target.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pack_tactics: bool,
    /// Its initiative modifier as the SRD 5.2.1 gives it ("Initiative +7 (17)": +7): its initiative rolls add this
    /// instead of its Dexterity modifier (a monster's proficiency or expertise in initiative is in it). Empty = the
    /// Dexterity modifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiative: Option<i32>,
    /// The SRD's Gear line: the equipment it carries that can be taken from it ("Leather Armor", "Shortbow"). Shown on
    /// its sheet; what it drops is its loot.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gear: Vec<String>,
    /// What happens around it by itself: a burst when it dies (a magmin), an aura that burns, sickens or frightens whoever is
    /// near (a salamander's heat, a ghast's stench), ground that is hard to cross, allies it gives heart.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub auras: Vec<StatAura>,
}

/// Something that happens around a creature by itself, without an action of its: a burst when it dies, an aura or a stench.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatAura {
    /// When it acts, and on whom. In a fight; the burst of one that dies outside a fight too. None: it only lies there
    /// (*Difficult ground*, *Gives allies heart*).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<AuraWhen>,
    /// What it does, like an action with a saving throw: its name, its area (a sphere around the creature), the save, damage, a
    /// condition, whom it takes. What an action costs (recharge, uses, its Bonus Action) counts for nothing here.
    pub does: StatAction,
    /// Not while the creature is incapacitated (an azer sentinel's fire, a pit fiend's Fear Aura).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub while_able: bool,
    /// It takes the creature's Reaction, and it must see whom it acts on (a chain devil's Unnerving Gaze).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reaction: bool,
    /// The ground in the area is Difficult Terrain for everyone else who walks (a gibbering mouther's Aberrant Ground).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub difficult: bool,
    /// The creature and its allies in the area have Advantage on attack rolls and saving throws (a hobgoblin captain's Aura of
    /// Authority).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rallies: bool,
}

/// When what is around a creature acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum AuraWhen {
    /// The creature dies: on everyone in the area (a magmin's Death Burst). Not when it flees, is knocked out, vanishes as a
    /// summoned creature does or is defeated by an event or a script.
    Dies,
    /// The creature's own turn ends: on everyone in the area (a fire elemental's Fire Aura).
    OwnTurnEnd,
    /// Another's turn starts in the area: on that one (a ghast's Stench).
    TurnStart,
    /// Another's turn ends in the area: on that one.
    TurnEnd,
    /// Another comes into the area, or the creature comes so near: on that one. With one of the other moments it acts on
    /// each only once a turn.
    Enters,
}

/// One part of a Multiattack: so many times one of the attacks, save actions or spells named. "It can replace one attack with a use
/// of Sleep Breath" is a part of its own: once, the attack or Sleep Breath.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MultiPart {
    /// How many times: each time one of those named, in any combination.
    pub times: u32,
    /// The attacks it may be, by their names in the stat block.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<String>,
    /// The actions with a saving throw it may be, by their names in the stat block.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// The spells it may cast instead, of those the stat block has.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// Another way to use the Multiattack ("one Claws attack and one Tail attack, or two Hurl Flame attacks"): the parts of one
    /// number belong together, and each turn is one way or the other. 0 for all when there is only one way.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub way: u32,
}

impl Default for MultiPart {
    fn default() -> Self {
        MultiPart { times: 1, attacks: Vec::new(), actions: Vec::new(), spells: Vec::new(), way: 0 }
    }
}

/// Something a Multiattack may be made of, by its name (a spell by its id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultiUse<'a> {
    Attack(&'a str),
    Action(&'a str),
    Spell(&'a str),
}

impl MultiPart {
    /// Whether it can be `what` (and has a time left).
    pub fn takes(&self, what: MultiUse) -> bool {
        let named = |list: &[String], n: &str| list.iter().any(|x| x.eq_ignore_ascii_case(n));
        self.times > 0
            && match what {
                MultiUse::Attack(n) => named(&self.attacks, n),
                MultiUse::Action(n) => named(&self.actions, n),
                MultiUse::Spell(n) => named(&self.spells, n),
            }
    }

    fn choices(&self) -> usize {
        self.attacks.len() + self.actions.len() + self.spells.len()
    }
}

/// How many attacks are left in the parts of a Multiattack (of the way with the most).
pub fn multi_attacks_left(parts: &[MultiPart]) -> u32 {
    let of = |way: u32| parts.iter().filter(|p| p.way == way && !p.attacks.is_empty()).map(|p| p.times).sum();
    parts.iter().map(|p| of(p.way)).max().unwrap_or(0)
}

/// `what` is used as part of a Multiattack whose parts left are `parts`: the ways it isn't in are gone, in the others the part with
/// the fewest choices is spent (Bite before "Claw or Bite"). False, and nothing changed, when no part takes it.
pub fn spend_multi(parts: &mut Vec<MultiPart>, what: MultiUse) -> bool {
    let ways: std::collections::BTreeSet<u32> = parts.iter().filter(|p| p.takes(what)).map(|p| p.way).collect();
    if ways.is_empty() {
        return false;
    }
    parts.retain(|p| ways.contains(&p.way));
    for way in ways {
        if let Some(p) = parts.iter_mut().filter(|p| p.way == way && p.takes(what)).min_by_key(|p| p.choices()) {
            p.times -= 1;
        }
    }
    parts.retain(|p| p.times > 0);
    true
}

/// An action with a saving throw (the SRD's breath weapons, a wing beat, a gaze): its area (or one
/// creature in `range_ft`), the save, the damage and a condition on a failure, how it recharges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatAction {
    pub name: String,
    /// Its area (`None` = one creature within `range_ft`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<crate::skills::Area>,
    /// A sphere around the creature itself ("each creature within 10 feet of the dragon")
    /// rather than at a point in range.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub around: bool,
    /// The range to its target or its point (cones and lines start at the creature).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub range_ft: u32,
    pub save: super::Ability,
    pub dc: i32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<super::DamageType>,
    /// More damage of other types with it (a salamander's coils: "plus 7 (2d6) Fire damage").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<DamagePart>,
    /// Half the damage on a successful save.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
    /// A condition on a failed save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<super::Condition>,
    /// How many rounds the condition lasts (a minute: 10). 0 = until it ends: it stands up, escapes (`escape_dc`), makes a
    /// save it repeats (`after`), magic or the fight's end takes it away (being turned to stone outlasts the fight).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub rounds: u32,
    /// One round: whether it ends as the creature's own next turn begins ("until the start of the ghost's next turn"), when
    /// that turn is over, or on the target's next turn ("until the end of its next turn").
    #[serde(skip_serializing_if = "super::conditions::LastsUntil::is_default")]
    pub until: super::conditions::LastsUntil,
    /// A grapple's or restraint's escape DC (0 = none): the target can use its action to get free.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub escape_dc: i32,
    /// What more the failed save does: other conditions, a save repeated each turn, a second failure, what ends it.
    #[serde(skip_serializing_if = "Aftermath::is_none")]
    pub after: Aftermath,
    /// The creature concentrates on it, as on a spell: what it gave ends when the concentration does (a harpy's song).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub concentration: bool,
    /// *Recharge 5-6*: 5 (a d6 at the start of its turns brings it back); 0 = none.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub recharge: u32,
    /// Uses a day (0 = unlimited unless it recharges).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub per_day: u32,
    /// It takes its Bonus Action, not its action (a basilisk's gaze).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bonus: bool,
    /// Only creatures of this size or smaller ("one Large or smaller creature"); none = of any size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<Size>,
    /// Only a target that is one of these: grappled by it (a chuul's paralyzing tentacles), charmed by it (a succubus's
    /// Draining Kiss), willing, grappled, incapacitated or restrained (a vampire's Bite). None listed = anyone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub only_on: Vec<TargetState>,
    /// Only a legendary action (a dragon's wing attack), not one of its turn's actions.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub legendary_only: bool,
    /// What comes off the target's hit point maximum on a failed save: as much as the damage it took, or dice (a wight's Life
    /// Drain).
    #[serde(skip_serializing_if = "MaxHpLoss::is_none")]
    pub max_hp: MaxHpLoss,
    /// The creature regains as many hit points as the target took damage of these types (a vampire's Bite: necrotic); none
    /// listed = it regains nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drains: Vec<super::DamageType>,
    /// It casts this spell instead, without components, against this save's DC (a vampire's Charm: Charm Person); the spell's
    /// own saving throw, targets and effects count, and with *Rounds* it lasts that long instead ("" = no spell).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spell: String,
    /// Its damage doesn't end what the creature itself has charmed the target with (a vampire's Bite).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub spares_charm: bool,
    /// Its targets make no saving throw: it simply happens (a roper's Reel).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_save: bool,
    /// It pulls whom it takes so far straight toward the creature (a roper's Reel: 30 ft; 0 = not).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub pull_ft: u32,
    /// One without damage and without a recharge is used once a fight, as whoever saved is safe from it then; with this, as
    /// often as its turns allow (a copper dragon's Slowing Breath).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub at_will: bool,
    /// Not a saving throw but the creature's own haste: it takes the Dash and Disengage actions with it (a clay golem's Hasten).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dashes: bool,
    /// With it the creature's Multiattack has so many attacks more this turn (a clay golem's Hasten: 1).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub more_attacks: u32,
    /// Only its enemies ("each enemy in a 30-foot Emanation": a rakshasa's Baleful Command); its own side stands in the area unharmed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub foes_only: bool,
    /// Only creatures of these types ("each Humanoid and Giant": a harpy's Luring Song); none listed = any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub only_types: Vec<String>,
    /// No creature of these types ("each creature that isn't an Undead": a lich's Disrupt Life; demons for a vrock's screech).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_types: Vec<String>,
    /// A failed save pushes the target up to so far straight away from the creature (a bronze dragon's Repulsion Breath: 60 ft; 0 = not).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub push_ft: u32,
    /// What a failed save does besides its damage (the condition, the push) only befalls a creature of this size or smaller
    /// ("If the target is a Large or smaller creature, it has the Prone condition": a giant ape's boulder); none = any size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect_size: Option<Size>,
    /// Whoever made the save is immune to it from then on, for the rest of the fight ("immune to this ghost's Horrific Visage for 24 hours").
    /// One without damage may be used turn after turn then, on those who aren't.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub immune_saved: bool,
    /// The target, held in the creature's grapple, is let go and thrown up to so far (a kraken's Fling: 60 ft): beside another foe
    /// it sees there, who makes the save too, else as far off as it can. 0 = not thrown.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub fling_ft: u32,
    /// Its pull or push only moves a creature of this size or smaller; the condition befalls any (a chain devil's Conjure Infernal
    /// Chain: Large). None = any size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push_size: Option<Size>,
    /// It pushes only whoever made the save, not those who failed it (a bulette's Deadly Leap: 5 ft).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub push_on_save: bool,
    /// A target that fails the save with this many hit points or fewer dies; only the others take the damage (a solar's Slaying Bow:
    /// 100). 0 = nobody.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub kill_hp: u32,
    /// With `kill_hp`: such a target drops to 0 hit points instead of dying (a sea hag's Death Glare: 20).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub kill_falls: bool,
    /// With `spell`: the slot level it is cast at (an ancient brass dragon's Scorching Ray: 3); 0 = the spell's own.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub spell_level: u32,
    /// With `spell`: the creature casts it on itself, when it isn't under it already (a blue dragon's Invisibility).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_itself: bool,
    /// A failed save rusts one nonmagical metal object of the target, its armor before the weapon in its hand: 1 off the armor class or
    /// the attack rolls it gives, each time more. Armor is gone when it gives no more than 10, a weapon at 5 (a rust monster's Antennae).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rusts: bool,
    /// Also its Reaction, on whoever hits it with an attack roll from within the action's range (Reflexive Antennae).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub when_hit: bool,
    /// Only while the creature is in water (a kraken's Toxic Ink).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_water: bool,
    /// The creature jumps to its target with it and comes down beside it, for 5 feet of its movement (a bulette's Deadly Leap).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leaps: bool,
    /// With `concentration` and an area: the area stays while the creature concentrates, acts on whoever enters it, and moves up to so
    /// many feet at the start of each of the creature's turns, taking those it restrains along (a djinni's whirlwind: 20). 0 = it doesn't stay.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub whirl_ft: u32,
    /// With `concentration` and an area around the creature: magical darkness that goes with it while it concentrates; darkvision
    /// doesn't see through it (a darkmantle's Darkness Aura).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub darkness: bool,
    /// Whom it takes loses concentration, of any size (a tarrasque's World-Shaking Movement).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub breaks_concentration: bool,
    /// Whom it takes is swallowed whole: the grapple ends, the condition and those that come with it last while it is inside, and the
    /// creature carries it along (a giant toad's, a purple worm's Swallow). None = it swallows nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swallow: Option<Swallow>,
    /// While its condition holds somebody the creature itself is gone: nothing reaches it, nor it anything, and it is back when the
    /// condition ends or its victim drops to 0 hit points (a ghost's Possession).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub vanishes: bool,
}

/// What being inside a creature that swallows is like, and how one gets out of it before the creature dies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Swallow {
    /// How many creatures it can have inside at a time (a purple worm: 3).
    pub holds: u32,
    /// The damage everyone inside takes, all of it together one hit (a remorhaz: 3d6 acid and 3d6 fire).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub damage: Vec<super::conditions::Ongoing>,
    /// When that damage comes.
    #[serde(skip_serializing_if = "SwallowHurts::is_default")]
    pub hurts: SwallowHurts,
    /// Whoever is inside comes out after that damage has come once, on the creature's next turn (a giant frog).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
    /// So much damage or more in a single turn from one creature inside makes the creature save at the end of that turn, or throw up
    /// everyone it has inside (a purple worm: 30). 0 = it keeps them, however much it hurts.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub throws_up_at: u32,
    /// The DC of that Constitution saving throw (a purple worm: 21).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub save_dc: i32,
    /// The attacks it can't make while it has somebody inside (a giant toad: Bite).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_attacks: Vec<String>,
}

impl Default for Swallow {
    fn default() -> Self {
        Swallow { holds: 1, damage: Vec::new(), hurts: SwallowHurts::default(), once: false, throws_up_at: 0, save_dc: 0, no_attacks: Vec::new() }
    }
}

/// When a creature's inside hurts whom it swallowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SwallowHurts {
    /// At the start of each of the creature's turns (a purple worm).
    #[default]
    OwnStart,
    /// At the end of each of the creature's turns (a giant toad).
    OwnEnd,
    /// At the start of each turn of whoever is inside (a kraken).
    TargetStart,
}

impl SwallowHurts {
    pub fn is_default(&self) -> bool {
        *self == SwallowHurts::default()
    }
}

/// What a save action asks of its target before it can be used on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TargetState {
    /// It lets it happen: a creature of the same side.
    Willing,
    /// Grappled, by whomever.
    Grappled,
    /// Restrained (a net, a web, a constrictor's coils).
    Restrained,
    /// Incapacitated: also one that is paralyzed, petrified, stunned or unconscious.
    Incapacitated,
    /// Grappled by the creature itself.
    GrappledByIt,
    /// Charmed by the creature itself.
    CharmedByIt,
    /// Not under this very action's effect already ("each creature that isn't currently affected by this breath": a gold
    /// dragon's Weakening Breath).
    Unaffected,
    /// It can see the creature (a ghost's Horrific Visage: "that can see the ghost").
    SeesIt,
    /// Frightened, by whomever (a sea hag's Death Glare).
    Frightened,
}

impl Default for StatAction {
    fn default() -> Self {
        StatAction { name: String::new(), area: None, around: false, range_ft: 0, save: super::Ability::Dex, dc: 10, dice: String::new(), damage_type: None, extra: Vec::new(), half: false, condition: None, rounds: 0, until: Default::default(), escape_dc: 0, after: Default::default(), concentration: false, recharge: 0, per_day: 0, bonus: false, max_size: None, only_on: Vec::new(), legendary_only: false, max_hp: MaxHpLoss::default(), drains: Vec::new(), spell: String::new(), spares_charm: false, no_save: false, pull_ft: 0, at_will: false, dashes: false, more_attacks: 0, foes_only: false, only_types: Vec::new(), not_types: Vec::new(), push_ft: 0, effect_size: None, immune_saved: false, fling_ft: 0, push_size: None, push_on_save: false, kill_hp: 0, kill_falls: false, spell_level: 0, on_itself: false, rusts: false, when_hit: false, in_water: false, leaps: false, whirl_ft: 0, darkness: false, breaks_concentration: false, swallow: None, vanishes: false }
    }
}

/// What a failed saving throw (or a hit without one) does besides its condition, and how that goes on: a dragon's Sleep
/// Breath (the save again, then unconscious until hurt), a couatl's coils (restrained while it is grappled), a cleric's Turn
/// Undead.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Aftermath {
    /// More conditions that come with the condition and last as long (while poisoned also paralyzed; restrained until the
    /// grapple ends).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<super::Condition>,
    /// A bane that comes with the condition and lasts as long (Turn Undead: it walks away); an attack's effect can give one alone
    /// (a mummy's curse).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buff: Option<super::conditions::Buff>,
    /// More banes that last as long (a copper dragon's Slowing Breath: no reactions, half the speed, an action or a bonus action).
    /// A save action may give them, or the one above, without any condition.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buffs: Vec<super::conditions::Buff>,
    /// Damage at the start of each of the target's turns while it lasts (a vrock's spores: 1d10 poison).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<super::conditions::Ongoing>,
    /// That damage comes at the start of each of its own turns instead of the target's (a gelatinous cube's acid).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_own_turn: bool,
    /// The target makes the save again at the end of each of its turns; a success ends it all.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    /// The target makes the save again whenever it takes damage; a success ends it all (an aboleth's Dominate Mind).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeat_hurt: bool,
    /// The target makes a Constitution saving throw against this DC whenever it finishes a long rest; a success ends it all
    /// (an otyugh's bite: 15). It outlasts the fight. 0 = no such save.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub rest_dc: u32,
    /// With *Save after a long rest*: the dice a failed one takes off the target's hit point maximum (an otyugh's bite, a death
    /// dog's: `1d10`), until the condition ends ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rest_max_hp: String,
    /// With *repeat*: the second failed save gives this condition instead of the others, for the same number of rounds from
    /// then on, and there are no more saves (Sleep Breath: unconscious; a gorgon's breath: petrified).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<super::Condition>,
    /// With *then*: the saves go on after the second failure (Paralyzing Breath).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub then_repeats: bool,
    /// A save failed by 5 or more gives these conditions too (a homunculus's bite: unconscious).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub worse: Vec<super::Condition>,
    /// How many rounds it all lasts when the save failed by 5 or more (0 = as long as otherwise).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub worse_rounds: u32,
    /// Damage ends it (Turn Undead, Sleep Breath). An unconscious target always wakes when hurt.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hurt_ends: bool,
    /// Another creature next to the target can end it with its action (*Help* on it): it shakes a sleeper awake (Sleep Breath),
    /// or tears off what holds it with a Strength (Athletics) check against the escape DC (a cloaker). An unconscious target
    /// is only woken.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shaken: bool,
    /// Whether it ends with the one who did it: when it is defeated, or can't act any more.
    #[serde(skip_serializing_if = "super::conditions::LastsWhile::is_default")]
    pub lasts_while: super::conditions::LastsWhile,
    /// While it lasts the creature takes only half of any damage, and the target takes as much (an attached cloaker).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shares_damage: bool,
}

impl Aftermath {
    /// Nothing more happens.
    pub fn is_none(&self) -> bool {
        *self == Aftermath::default()
    }
}

/// A legendary action: one of its attacks or of its save actions, and its cost.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatLegendary {
    pub name: String,
    /// The attack it makes (one of `attacks`' names; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub attack: String,
    /// The save action it takes (one of `actions`' names; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action: String,
    /// Legendary points it costs (1 unless "Costs 2 Actions").
    pub cost: u32,
    /// "The dragon can't take this action again until the start of its next turn."
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
}

/// Regeneration: hit points at the start of its turn, unless it took one of `stopped_by` since
/// (a troll's acid and fire).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Regeneration {
    pub hp: i32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stopped_by: Vec<super::DamageType>,
    /// It dies only when it starts its turn at 0 hit points without regenerating (the troll).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub revives: bool,
}

/// A stat block's spellcasting: its save DC and spell attack bonus, its spell slots and spells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatSpellcasting {
    /// Its spellcaster level (a cantrip's damage grows with it).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    pub ability: super::Ability,
    pub dc: i32,
    pub attack: i32,
    /// Spell slots by level (index 0 = 1st level).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<u32>,
    pub spells: Vec<StatSpell>,
}

impl Default for StatSpellcasting {
    fn default() -> Self {
        StatSpellcasting { level: 0, ability: super::Ability::Int, dc: 10, attack: 2, slots: Vec::new(), spells: Vec::new() }
    }
}

/// One of a stat block's spells: from its slots (a cantrip at will), or innate (at will, or a
/// number of times a day).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatSpell {
    pub spell: String,
    /// Its level (0 = a cantrip).
    pub level: u32,
    /// Innate: cast without slots.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub innate: bool,
    /// Innate uses a day (0 = at will).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub per_day: u32,
    /// Innate, one of its Divine Aid: cast as a Bonus Action, its uses a day shared by all of its spells so marked (a priest's
    /// Bless, Dispel Magic, Healing Word or Lesser Restoration, 3 a day together).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aid: bool,
}

/// A creature's size (the SRD's six).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Size {
    Tiny,
    Small,
    #[default]
    Medium,
    Large,
    Huge,
    Gargantuan,
}

impl Size {
    pub const ALL: [Size; 6] = [Size::Tiny, Size::Small, Size::Medium, Size::Large, Size::Huge, Size::Gargantuan];

    fn is_medium(&self) -> bool {
        *self == Size::Medium
    }

    pub fn name(self) -> &'static str {
        match self {
            Size::Tiny => "Tiny",
            Size::Small => "Small",
            Size::Medium => "Medium",
            Size::Large => "Large",
            Size::Huge => "Huge",
            Size::Gargantuan => "Gargantuan",
        }
    }

    pub fn parse(s: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|z| z.name().eq_ignore_ascii_case(s.trim()))
    }

    /// How big its look is drawn, times a Medium creature's.
    pub fn scale(self) -> f32 {
        match self {
            Size::Tiny => 0.5,
            Size::Small => 0.75,
            Size::Medium => 1.0,
            Size::Large => 1.5,
            Size::Huge => 2.0,
            Size::Gargantuan => 3.0,
        }
    }

    /// What a body of this size weighs in pounds (a dead party member carried, 0.44; `CharacterDef::weight` overrides it).
    pub fn body_weight(self) -> f32 {
        match self {
            Size::Tiny => 8.0,
            Size::Small => 60.0,
            Size::Medium => 150.0,
            Size::Large => 500.0,
            Size::Huge => 4000.0,
            Size::Gargantuan => 20000.0,
        }
    }
}

/// Speeds besides walking (feet; 0 = none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Speeds {
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub fly: u32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub swim: u32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub climb: u32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub burrow: u32,
}

impl Speeds {
    fn is_none(&self) -> bool {
        *self == Speeds::default()
    }
}

/// What a stat block feature is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FeatureKind {
    #[default]
    Trait,
    Action,
    Reaction,
    Legendary,
    /// An action it takes as a Bonus Action (SRD 5.2.1's own heading: a goblin's Nimble Escape).
    BonusAction,
}

impl FeatureKind {
    pub fn name(self) -> &'static str {
        match self {
            FeatureKind::Trait => "Trait",
            FeatureKind::Action => "Action",
            FeatureKind::Reaction => "Reaction",
            FeatureKind::Legendary => "Legendary action",
            FeatureKind::BonusAction => "Bonus action",
        }
    }
}

/// A trait or a special action in the SRD's words ("Pack Tactics: The wolf has advantage…").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatFeature {
    pub kind: FeatureKind,
    pub name: String,
    pub text: String,
}

/// An attack of a stat block: "Scimitar: +5 to hit, reach 5 ft., 1d6+3 slashing".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct StatAttack {
    pub name: String,
    /// The attack roll's bonus.
    pub bonus: i32,
    /// The damage dice with the modifier ("1d6+3").
    pub dice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<super::DamageType>,
    /// Melee reach in feet (0 = no melee).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub reach_ft: u32,
    /// Ranged: the normal and the long range in feet (0 = no ranged attack).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub range_ft: u32,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub long_ft: u32,
    /// The damage with both hands on the weapon (a versatile spear's "or 1d8 + 1 if used with
    /// two hands"); "" = none. Used while the character's left hand is free.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub versatile: String,
    /// More damage of other types on a hit (a dragon's bite: "plus 7 (2d6) fire damage").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<DamagePart>,
    /// What a hit does besides its damage (a wolf's bite: a DC 11 STR save or prone).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on_hit: Vec<HitRider>,
    /// An animation played on whoever a hit lands on ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub anim: String,
}

/// Damage dice of a type: one part of an attack's damage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DamagePart {
    pub dice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<super::DamageType>,
    /// Only after the creature moved at least this far straight toward the target right before the attack (a boar's Gore:
    /// 20 ft; 0 = without a charge).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub moved_ft: u32,
    /// Only on a creature of this size or smaller; none = of any size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<Size>,
}

/// What a monster's hit does besides its damage: a saving throw (or none) against a condition
/// and / or more damage ("must succeed on a DC 11 Strength saving throw or be knocked prone";
/// "taking 9 (2d8) poison damage on a failed save, or half as much on a successful one"; "the
/// target is grappled (escape DC 13)").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct HitRider {
    /// The save that keeps it off (`None` = it happens on every hit).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save: Option<super::Ability>,
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub dc: i32,
    /// Only when the attack's damage drops the target to 0 hit points, which leaves it stable (a phase spider's bite).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub when_dropped: bool,
    /// Only on a creature of this size or smaller ("If the target is a Large or smaller creature"); none = of any size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<Size>,
    /// Only when the attack roll had advantage (a darkmantle covers the head of one it surprised).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub with_advantage: bool,
    /// Only after the creature moved at least this far straight toward the target right before the attack (a gorgon's or a
    /// boar's Gore: 20 ft; 0 = without a charge). The computer's creatures charge when the way is free.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub moved_ft: u32,
    /// The condition a failed save (or the hit) gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<super::Condition>,
    /// How long it lasts in rounds (0 = until it ends: escaped, a save, removed).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub rounds: u32,
    /// One round: whether it ends as the creature's own next turn begins ("until the start of the ghost's next turn"), when
    /// that turn is over, or on the target's next turn ("until the end of its next turn").
    #[serde(skip_serializing_if = "super::conditions::LastsUntil::is_default")]
    pub until: super::conditions::LastsUntil,
    /// Damage on a failed save ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<super::DamageType>,
    /// Half the damage on a successful save (else none).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub half: bool,
    /// A grapple's or restraint's escape DC (0 = none).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub escape_dc: i32,
    /// A grapple: how many creatures it can hold at once ("from one of six tentacles": 6; 0 = one).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub holds: u32,
    /// What more the failed save (or the hit) does: other conditions, a save repeated each turn, a second failure, what ends it.
    #[serde(skip_serializing_if = "Aftermath::is_none")]
    pub after: Aftermath,
    /// A disease a failed save (or the hit, without a save) gives the hero (`defs/diseases.ron`;
    /// "" = none): a diseased rat's bite.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub disease: String,
    /// The name of another attack of the creature it makes against the target at once, after a failed save or a hit without
    /// one ("" = none): an allosaurus's Bite after its charge.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub then_attack: String,
    /// What comes off the target's hit point maximum on a failed save (or the hit, also one that drops it to 0 hit points): as
    /// much as the damage it took from the attack and this effect, or dice (a wraith's Life Drain).
    #[serde(skip_serializing_if = "MaxHpLoss::is_none")]
    pub max_hp: MaxHpLoss,
}

/// What a hit, a save action or a spell takes off its target's hit point maximum. It comes back when the target finishes a long
/// rest, or by magic (Greater Restoration); a target whose maximum reaches 0 dies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MaxHpLoss {
    /// As much as the damage the target took (after its resistances; what temporary hit points took of it counts).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_damage: bool,
    /// Only the damage of this type counts (a clay golem's Slam: acid; a vampire's Bite: necrotic); none = all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<super::DamageType>,
    /// These dice, or a number (`1d10`, `5`), with or without the damage ("" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// On a successful save too (a succubus's Draining Kiss).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_save: bool,
    /// It takes the maximum no lower than this (Harm: 1); 0 = down to nothing, and the target dies.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub least: u32,
}

impl MaxHpLoss {
    /// It takes nothing.
    pub fn is_none(&self) -> bool {
        !self.by_damage && self.dice.is_empty()
    }
}

impl Default for StatBlock {
    fn default() -> Self {
        StatBlock { template: String::new(), name: String::new(), abilities: Abilities::default(), ac: 10, hp: 4, hit_dice: "1d8".into(), speed_ft: 30, darkvision_ft: 0, proficiencies: Vec::new(), languages: String::new(), alignment: crate::alignment::Alignment::Unaligned, cr: "0".into(), xp: 10, resistances: Vec::new(), immunities: Vec::new(), vulnerabilities: Vec::new(), condition_immunities: Vec::new(), attacks: Vec::new(), multiattack: 0, multiattack_of: Vec::new(), size: Size::Medium, creature_type: String::new(), speeds: Speeds::default(), senses: String::new(), features: Vec::new(), spellcasting: None, actions: Vec::new(), legendary: Vec::new(), legendary_points: 0, legendary_resistance: 0, regeneration: None, pack_tactics: false, initiative: None, gear: Vec::new(), auras: Vec::new() }
    }
}

impl StatBlock {
    /// Its Parry reaction's AC bonus against a melee hit ("adds 2 to its AC against one melee
    /// attack that would hit it"; 0 = none).
    pub fn parry(&self) -> i32 {
        self.features.iter().filter(|f| f.kind == FeatureKind::Reaction && f.name.starts_with("Parry")).find_map(|f| {
            let rest = f.text.split_once(" adds ")?.1;
            let (n, tail) = rest.split_once(' ')?;
            tail.starts_with("to its AC").then(|| n.parse().ok()).flatten()
        }).unwrap_or(0)
    }

    /// What its initiative roll adds: the SRD 5.2.1's Initiative entry, else the Dexterity modifier.
    pub fn initiative_bonus(&self) -> i32 {
        self.initiative.unwrap_or_else(|| self.abilities.modifier(super::Ability::Dex))
    }

    /// What it does with damage of a type.
    pub fn defenses(&self) -> super::Defenses {
        super::Defenses { resistances: self.resistances.clone(), immunities: self.immunities.clone(), vulnerabilities: self.vulnerabilities.clone() }
    }

    /// Whether it can't get condition `c`.
    pub fn immune_to(&self, c: super::Condition) -> bool {
        self.condition_immunities.iter().any(|i| i.trim().eq_ignore_ascii_case(c.id()))
    }

    /// The level whose proficiency bonus matches its challenge rating (SRD 5.2.1, *Proficiency Bonus by Challenge
    /// Rating*: CR 0-4 +2, 5-8 +3 … 21-24 +7, 25-28 +8, 29-30 +9).
    pub fn proficiency_level(&self) -> u32 {
        let cr = self.cr.split('/').next().and_then(|n| n.trim().parse::<u32>().ok()).filter(|_| !self.cr.contains('/')).unwrap_or(0);
        cr.max(1)
    }

    /// Rolls a saving throw (`con`) against `dc`: its ability modifier, plus its proficiency
    /// bonus when it is proficient in that save.
    pub fn save(&self, ability: &str, dc: i32) -> Option<super::RollRecord> {
        let spec = super::Spec::parse(ability, true)?;
        let profs: std::collections::BTreeSet<String> = self.proficiencies.iter().cloned().collect();
        let roller = super::check::Roller { abilities: &self.abilities, proficiencies: &profs, level: self.proficiency_level(), training: None };
        Some(spec.roll(&roller, dc, super::Mode::Normal))
    }

    /// A field by name for scripts and status: str…cha, ac, hp, speed, darkvision, xp (`None` =
    /// no such field).
    pub fn field(&self, name: &str) -> Option<i64> {
        if let Some(a) = super::Ability::parse(name) {
            return Some(self.abilities.score(a) as i64);
        }
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "ac" | "armor_class" => self.ac as i64,
            "hp" | "hit_points" => self.hp as i64,
            "speed" => self.speed_ft as i64,
            "darkvision" => self.darkvision_ft as i64,
            "xp" => self.xp as i64,
            _ => return None,
        })
    }
}

const NPCS: &str = include_str!("npcs.ron");

/// The SRD's NPC stat blocks (the templates), by name order of the SRD.
pub fn npc_templates() -> &'static [StatBlock] {
    use std::sync::OnceLock;
    static T: OnceLock<Vec<StatBlock>> = OnceLock::new();
    T.get_or_init(|| ron::from_str(NPCS).unwrap_or_else(|e| {
        crate::say!(Rules, "npcs.ron: {e}");
        Vec::new()
    }))
}

/// A template by id (`bandit-captain`).
pub fn npc_template(id: &str) -> Option<&'static StatBlock> {
    npc_templates().iter().find(|t| t.template == id)
}

/// The SRD's commoner: what a combatant without a stat block of its own fights as (the project
/// check says so).
pub fn commoner() -> StatBlock {
    npc_template("commoner").cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stat block's special abilities save and load; one without them (0.31) reads as before.
    #[test]
    fn special_abilities_round_trip() {
        let b = StatBlock {
            actions: vec![StatAction { name: "Fire Breath".into(), area: Some(crate::skills::Area { shape: crate::skills::Shape::Cone, feet: 30, width: 0 }), dice: "16d6".into(), half: true, recharge: 5, ..Default::default() }],
            legendary: vec![StatLegendary { name: "Tail Attack".into(), attack: "Tail".into(), action: String::new(), cost: 1, once: false }],
            legendary_points: 3,
            legendary_resistance: 3,
            regeneration: Some(Regeneration { hp: 10, stopped_by: vec![super::super::DamageType::Fire], revives: true }),
            pack_tactics: true,
            ..Default::default()
        };
        let text = ron::to_string(&b).unwrap();
        assert_eq!(ron::from_str::<StatBlock>(&text).unwrap(), b);
        let plain = ron::to_string(&StatBlock::default()).unwrap();
        assert!(!plain.contains("actions") && !plain.contains("pack_tactics"), "{plain}");
        assert_eq!(ron::from_str::<StatBlock>("(ac: 12)").unwrap().actions, vec![]);
    }

    /// A Multiattack's parts as they are used: each once named, the part with the fewest choices first, one way or the other.
    #[test]
    fn a_multiattack_is_spent_part_by_part() {
        let part = |times: u32, attacks: &[&str], actions: &[&str], way: u32| MultiPart { times, attacks: attacks.iter().map(|s| s.to_string()).collect(), actions: actions.iter().map(|s| s.to_string()).collect(), way, ..Default::default() };
        use MultiUse::{Action, Attack};
        // (A tarrasque: one Bite and three of Claw or Tail; a werebear: two Rends, or a Rend and a Bite.)
        let mut t = vec![part(1, &["Bite"], &[], 0), part(3, &["Claw", "Tail"], &[], 0)];
        assert_eq!(multi_attacks_left(&t), 4);
        assert!(spend_multi(&mut t, Attack("bite")) && !spend_multi(&mut t, Attack("Bite")) && spend_multi(&mut t, Attack("Tail")));
        assert_eq!(multi_attacks_left(&t), 2);
        let mut w = vec![part(1, &["Rend", "Bite"], &[], 0), part(1, &["Rend"], &[], 0)];
        assert!(spend_multi(&mut w, Attack("Rend")) && w[0].attacks.len() == 2 && spend_multi(&mut w, Attack("Bite")) && w.is_empty());
        // (A vampire: two strikes and the Bite, in any order; nothing else belongs to it.)
        let mut v = vec![part(2, &["Grave Strike"], &[], 0), part(1, &[], &["Bite"], 0)];
        assert!(spend_multi(&mut v, Attack("Grave Strike")) && !spend_multi(&mut v, Action("Charm")) && spend_multi(&mut v, Action("Bite")) && !spend_multi(&mut v, Action("Bite")));
        assert_eq!(multi_attacks_left(&v), 1);
        // (A planetar: three swords, or Holy Burst twice.)
        let p = [part(3, &["Radiant Sword"], &[], 0), part(2, &[], &["Holy Burst"], 1)];
        let (mut sword, mut burst) = (p.to_vec(), p.to_vec());
        assert!(spend_multi(&mut sword, Attack("Radiant Sword")) && !spend_multi(&mut sword, Action("Holy Burst")));
        assert!(spend_multi(&mut burst, Action("Holy Burst")) && multi_attacks_left(&burst) == 0 && spend_multi(&mut burst, Action("Holy Burst")) && burst.is_empty());
    }

    /// SRD 5.2.1: the proficiency bonus by challenge rating goes on past +6 (CR 21-24 +7, 25-28 +8, 29-30 +9); the
    /// Initiative entry replaces the Dexterity modifier; a Bonus Action is a feature kind of its own.
    #[test]
    fn challenge_initiative_and_bonus_actions_by_the_srd_521() {
        let pb = |cr: &str| super::super::abilities::proficiency_bonus(StatBlock { cr: cr.into(), ..Default::default() }.proficiency_level());
        assert_eq!([pb("0"), pb("1/8"), pb("4"), pb("5"), pb("16"), pb("17"), pb("20"), pb("21"), pb("24"), pb("25"), pb("29"), pb("30")], [2, 2, 2, 3, 5, 6, 6, 7, 7, 8, 9, 9]);
        let mut b = StatBlock { abilities: Abilities([10, 16, 10, 10, 10, 10]), ..Default::default() };
        assert_eq!(b.initiative_bonus(), 3, "the Dexterity modifier");
        b.initiative = Some(7);
        assert_eq!(b.initiative_bonus(), 7);
        b.gear = vec!["Shortbow".into()];
        b.features.push(StatFeature { kind: FeatureKind::BonusAction, name: "Nimble Escape".into(), text: String::new() });
        let text = ron::to_string(&b).unwrap();
        assert_eq!(ron::from_str::<StatBlock>(&text).unwrap(), b);
        assert_eq!(FeatureKind::BonusAction.name(), "Bonus action");
        let plain = ron::to_string(&StatBlock::default()).unwrap();
        assert!(!plain.contains("initiative") && !plain.contains("gear"), "{plain}");
    }

    #[test]
    fn the_srd_npcs_are_built_in() {
        let t = npc_templates();
        // SRD 5.2.1's humanoids (goblins, kobolds and gnolls are fey and fiends now, lizardfolk and drow gone).
        assert_eq!(t.len(), 26, "{:?}", t.iter().map(|s| &s.template).collect::<Vec<_>>());
        let guard = npc_template("guard").unwrap();
        assert_eq!((guard.ac, guard.hp, guard.hit_dice.as_str(), guard.cr.as_str(), guard.xp), (16, 11, "2d8+2", "1/8", 25));
        assert!(guard.proficiencies.contains(&"perception".to_string()));
        assert_eq!(guard.field("ac"), Some(16));
        assert_eq!(guard.field("str"), Some(13));
        assert_eq!(guard.field("luck"), None);
        let commoner = npc_template("commoner").unwrap();
        assert_eq!((commoner.hp, commoner.xp), (4, 10));
        assert!(npc_template("werewolf").is_none() && npc_template("veteran").is_none(), "no lycanthropes, the 5.2.1 names");
        let veteran = npc_template("warrior-veteran").unwrap();
        assert_eq!((guard.proficiency_level(), veteran.proficiency_level(), veteran.initiative_bonus()), (1, 3, 3));
        assert_eq!(guard.gear, ["Chain Shirt", "Shield", "Spear"]);
        let s: StatBlock = ron::from_str("(template: \"x\")").unwrap();
        assert_eq!(s, StatBlock { template: "x".into(), ..Default::default() });
    }
}
