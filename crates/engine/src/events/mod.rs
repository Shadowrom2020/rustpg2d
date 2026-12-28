//! Event-driven interactions.
//!
//! Gameplay emits [`GameEvent`]s. Entities, zones, maps and items own [`Trigger`]s
//! that react to matching events: if all [`Condition`]s hold, the trigger's
//! [`Action`]s are queued on the [`runner::ActionRunner`], which executes them in
//! order (some, like dialogs, block the sequence until finished).

pub mod runner;
pub mod speaker;

use serde::{Deserialize, Serialize};

use crate::entity::Facing;
use crate::state::WorldState;

/// Something that happened in the game.
#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    /// Player pressed the interact key facing an entity or standing in a zone.
    Interact,
    /// Player entered / left a zone.
    Enter,
    Leave,
    /// Player used an item (on the entity in front of them, or on nothing).
    UseItem { item: String },
    /// The map finished loading and the player was placed.
    MapEnter,
    /// User-defined event raised by an `Emit` action or `emit()` in scripts.
    Custom { name: String },
    /// An entity's hit points dropped to zero.
    Defeat,
    /// A prop's lock was opened.
    Unlock,
    /// An opened prop was locked again.
    Lock,
    /// A character's HP dropped from `from` to `to` (fractions of its max HP, still alive).
    HpBelow { from: f32, to: f32 },
    /// The player woke up after sleeping (in a bed, or the Sleep action).
    Sleep,
    /// The clock moved forward from `from` to `to` (hours of the day; `to` < `from` when it
    /// passed midnight).
    Hour { from: f32, to: f32 },
    /// A turn-based fight started / ended (map triggers, and each fighting character's own).
    CombatStart,
    CombatEnd,
    /// The hero searched (the action bar's Search): zones they stand in, things within 2 tiles.
    Search,
    /// A trap sprang on the hero / was disarmed (its zone's or prop's triggers).
    TrapSprung,
    TrapDisarmed,
    /// The hero closed a corpse's loot window having taken something from it (its character's
    /// triggers: the definition's and the placed one's).
    Looted,
    /// A character became a party member / stopped being one (its triggers: the definition's
    /// and the placed one's).
    JoinedParty,
    LeftParty,
    /// Someone fell into a chasm (map triggers: anyone, the hero too; a character's own when it
    /// fell).
    Fell,
    /// Someone of the party picked a character's pocket unnoticed / was caught trying (its triggers).
    PocketPicked,
    PocketNoticed,
    /// A character turned hostile to the party: attacked, its faction's standing fallen, or by an event (its triggers).
    TurnsHostile,
    /// A character who can't die was spared (`undying.rs`).
    WouldHaveDied,
}

/// Which events a trigger reacts to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TriggerOn {
    Interact,
    Enter,
    Leave,
    /// `item` empty = any item.
    UseItem { item: String },
    MapEnter,
    Custom { name: String },
    /// The owning character was defeated in combat.
    Defeat,
    /// The owning prop's lock was opened with its key (or by a Set locked action).
    Unlock,
    /// The owning prop was locked again (by the player with its key, or by a Set locked action).
    Lock,
    /// The owning character's HP fell below `percent` of its max HP (and it is still alive).
    HpBelow { percent: u32 },
    /// The player woke up after sleeping (map triggers; a bed's own triggers when slept in).
    Sleep,
    /// The clock reached `hour` (0-24, e.g. 12.0 = noon, 5.5 = half past five) while the player
    /// is on the map: also when time jumps forward past it (sleeping, Set time). Map triggers and
    /// the characters' own (since 0.35).
    Hour { hour: f32 },
    /// A fight started on the map (map triggers; a character's own when it fights in it).
    CombatStart,
    /// The fight is over (no enemy fights on; map triggers and the fighters' own).
    CombatEnd,
    /// The hero searched here (the action bar's Search): a zone they stand in, a prop or a
    /// character within 2 tiles. *Search found* compares the roll.
    Search,
    /// The zone's or prop's trap sprang on the hero.
    TrapSprung,
    /// The zone's or prop's trap was disarmed.
    TrapDisarmed,
    /// The owning character's corpse was looted: the hero closed its loot window having taken
    /// something from it (each time; *Once* for the first time only). Since 0.38.
    Looted,
    /// The owning character joined the hero's party, whichever way: the *Companion* action,
    /// `follow()` in a script. Not when a saved game is loaded or a map is entered with the party
    /// already together. Good for a line on joining, or to bring a new member up to the hero's
    /// level (`give_xp`). Since 0.42.
    JoinedParty,
    /// The owning character left the hero's party, whichever way: the *Companion* action set to
    /// leave, `stop_following()`, or knocked out when the project sends fallen companions home.
    /// It is back on its own map by then (or on its way there): a line on parting, or its day
    /// taken up again. Since 0.42.
    LeftParty,
    /// Someone fell into a chasm (a ground material with a depth): pushed over its edge without
    /// catching it, or left over it when their flying ended. Map triggers fire for anyone, the
    /// hero too; a character's own when it is the one who fell. A deadly chasm's fall fires it
    /// before *Defeated*. `in_chasm("player")` in a script says whether the hero lies down there.
    /// Since 0.43.
    Fell,
    /// Someone of the party picked the owning character's pocket and it noticed nothing (even when nothing was in it): the
    /// Sleight of Hand check reached its passive Perception. Good for a purse missed later. Since 0.45.
    PocketPicked,
    /// The owning character caught a hand in its pocket: what it says, whom it calls, what its faction thinks of the hero
    /// now. By itself it only stays on guard against a second try. Since 0.45.
    PocketNoticed,
    /// It turns hostile to the party: attacked, its faction's standing with them fallen too low, or by an event (*Turn hostile*). Since 0.46.
    TurnsHostile,
    /// The owning character, one who *Cannot die*, was dropped to 0 hit points or would have been killed outright: it is
    /// still there, on 1 hit point. What happens now is yours: *Send home*, a line, a flag. Once for blows that land
    /// together. Since 0.46.
    WouldHaveDied,
}

/// Where a trigger lives. The game only sends some events to each kind of owner (see
/// `runtime::Game::collect`), so only those make sense in its trigger list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerOwner {
    /// Triggers of a map (not of an object on it).
    Map,
    Zone,
    /// A placed character or a character definition.
    Character,
    /// A placed prop or a prop definition.
    Prop,
    /// An item pickup placed on a map.
    Pickup,
    /// An item definition's "on use" triggers.
    ItemUse,
}

impl TriggerOwner {
    /// Whether events of this kind ever reach a trigger of this owner.
    pub fn allows(self, on: &TriggerOn) -> bool {
        use TriggerOn as T;
        use TriggerOwner as O;
        match (self, on) {
            // emit() / "Emit event" reach the map, its zones and its entities.
            (O::Map | O::Zone | O::Character | O::Prop | O::Pickup, T::Custom { .. }) => true,
            (O::Map, T::MapEnter | T::Sleep | T::Hour { .. } | T::CombatStart | T::CombatEnd | T::Fell) => true,
            (O::Zone, T::Enter | T::Leave | T::Interact | T::Search | T::TrapSprung | T::TrapDisarmed) => true,
            (O::Character, T::Interact | T::UseItem { .. } | T::Defeat | T::HpBelow { .. } | T::CombatStart | T::CombatEnd | T::Search | T::MapEnter | T::Hour { .. } | T::Looted | T::JoinedParty | T::LeftParty | T::Fell | T::PocketPicked | T::PocketNoticed | T::TurnsHostile | T::WouldHaveDied) => true,
            (O::Prop, T::Interact | T::UseItem { .. } | T::Unlock | T::Lock | T::Sleep | T::Search | T::Defeat | T::TrapSprung | T::TrapDisarmed) => true,
            (O::Pickup, T::Interact | T::UseItem { .. }) => true,
            (O::ItemUse, T::UseItem { .. }) => true,
            _ => false,
        }
    }

    /// The events offered for this owner (first = default for new triggers).
    pub fn templates(self) -> Vec<TriggerOn> {
        let mut v: Vec<TriggerOn> = TriggerOn::templates().into_iter().filter(|t| self.allows(t)).collect();
        // The most likely event first.
        let first = match self {
            TriggerOwner::Map => TriggerOn::MapEnter,
            TriggerOwner::Zone => TriggerOn::Enter,
            TriggerOwner::ItemUse => TriggerOn::UseItem { item: String::new() },
            _ => TriggerOn::Interact,
        };
        if let Some(k) = v.iter().position(|t| *t == first) {
            let t = v.remove(k);
            v.insert(0, t);
        }
        v
    }

    /// What to use instead of an event that never reaches this owner.
    pub fn replacement(self, on: &TriggerOn) -> TriggerOn {
        match (self, on) {
            (TriggerOwner::Map, _) => TriggerOn::MapEnter,
            (TriggerOwner::Zone, TriggerOn::MapEnter) => TriggerOn::Enter,
            _ => self.templates().remove(0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TriggerOwner::Map => "map triggers",
            TriggerOwner::Zone => "zone triggers",
            TriggerOwner::Character => "character triggers",
            TriggerOwner::Prop => "prop triggers",
            TriggerOwner::Pickup => "item pickup triggers",
            TriggerOwner::ItemUse => "item use triggers",
        }
    }
}

impl TriggerOn {
    pub fn matches(&self, ev: &GameEvent) -> bool {
        match (self, ev) {
            (TriggerOn::Interact, GameEvent::Interact)
            | (TriggerOn::Enter, GameEvent::Enter)
            | (TriggerOn::Leave, GameEvent::Leave)
            | (TriggerOn::MapEnter, GameEvent::MapEnter)
            | (TriggerOn::Defeat, GameEvent::Defeat)
            | (TriggerOn::Unlock, GameEvent::Unlock)
            | (TriggerOn::Lock, GameEvent::Lock)
            | (TriggerOn::Sleep, GameEvent::Sleep)
            | (TriggerOn::CombatStart, GameEvent::CombatStart)
            | (TriggerOn::CombatEnd, GameEvent::CombatEnd)
            | (TriggerOn::Search, GameEvent::Search)
            | (TriggerOn::TrapSprung, GameEvent::TrapSprung)
            | (TriggerOn::TrapDisarmed, GameEvent::TrapDisarmed)
            | (TriggerOn::Looted, GameEvent::Looted)
            | (TriggerOn::JoinedParty, GameEvent::JoinedParty)
            | (TriggerOn::LeftParty, GameEvent::LeftParty)
            | (TriggerOn::Fell, GameEvent::Fell)
            | (TriggerOn::PocketPicked, GameEvent::PocketPicked)
            | (TriggerOn::PocketNoticed, GameEvent::PocketNoticed)
            | (TriggerOn::TurnsHostile, GameEvent::TurnsHostile)
            | (TriggerOn::WouldHaveDied, GameEvent::WouldHaveDied) => true,
            (TriggerOn::UseItem { item: want }, GameEvent::UseItem { item }) => {
                want.is_empty() || want == item
            }
            (TriggerOn::Custom { name: want }, GameEvent::Custom { name }) => want == name,
            // Fires when the HP crosses the threshold on its way down.
            (TriggerOn::HpBelow { percent }, GameEvent::HpBelow { from, to }) => {
                let p = *percent as f32 / 100.0;
                *from >= p && *to < p
            }
            // The hour lies in the stretch the clock just moved through (`from` excluded).
            (TriggerOn::Hour { hour }, GameEvent::Hour { from, to }) => {
                let h = hour.rem_euclid(24.0);
                if from <= to {
                    *from < h && h <= *to
                } else {
                    h > *from || h <= *to
                }
            }
            _ => false,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TriggerOn::Interact => "Interact",
            TriggerOn::Enter => "Enter",
            TriggerOn::Leave => "Leave",
            TriggerOn::UseItem { .. } => "Use item",
            TriggerOn::MapEnter => "Map enter",
            TriggerOn::Custom { .. } => "Custom event",
            TriggerOn::Defeat => "Defeated",
            TriggerOn::Unlock => "Unlocked",
            TriggerOn::Lock => "Locked again",
            TriggerOn::HpBelow { .. } => "HP below %",
            TriggerOn::Sleep => "Woke up",
            TriggerOn::Hour { .. } => "Time reached",
            TriggerOn::CombatStart => "Fight starts",
            TriggerOn::CombatEnd => "Fight ends",
            TriggerOn::Search => "Searched",
            TriggerOn::TrapSprung => "Trap sprung",
            TriggerOn::TrapDisarmed => "Trap disarmed",
            TriggerOn::Looted => "Looted",
            TriggerOn::JoinedParty => "Joined the party",
            TriggerOn::LeftParty => "Left the party",
            TriggerOn::Fell => "Fell into a chasm",
            TriggerOn::PocketPicked => "Pocket picked",
            TriggerOn::PocketNoticed => "Pocket: caught",
            TriggerOn::TurnsHostile => "Turns hostile",
            TriggerOn::WouldHaveDied => "Would have died",
        }
    }

    pub fn templates() -> Vec<TriggerOn> {
        vec![
            TriggerOn::Interact,
            TriggerOn::Enter,
            TriggerOn::Leave,
            TriggerOn::UseItem { item: String::new() },
            TriggerOn::MapEnter,
            TriggerOn::Custom { name: String::new() },
            TriggerOn::Defeat,
            TriggerOn::Unlock,
            TriggerOn::Lock,
            TriggerOn::HpBelow { percent: 50 },
            TriggerOn::Sleep,
            TriggerOn::Hour { hour: 12.0 },
            TriggerOn::CombatStart,
            TriggerOn::CombatEnd,
            TriggerOn::Search,
            TriggerOn::TrapSprung,
            TriggerOn::TrapDisarmed,
            TriggerOn::Looted,
            TriggerOn::JoinedParty,
            TriggerOn::LeftParty,
            TriggerOn::Fell,
            TriggerOn::PocketPicked,
            TriggerOn::PocketNoticed,
            TriggerOn::TurnsHostile,
            TriggerOn::WouldHaveDied,
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Trigger {
    pub on: TriggerOn,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub actions: Vec<Action>,
    /// Fire at most once per save game.
    #[serde(default)]
    pub once: bool,
}

impl Trigger {
    pub fn new(on: TriggerOn) -> Self {
        Trigger { on, conditions: Vec::new(), actions: Vec::new(), once: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    pub const ALL: [CmpOp; 6] = [CmpOp::Eq, CmpOp::Ne, CmpOp::Lt, CmpOp::Le, CmpOp::Gt, CmpOp::Ge];
    pub fn apply(self, a: i64, b: i64) -> bool {
        match self {
            CmpOp::Eq => a == b,
            CmpOp::Ne => a != b,
            CmpOp::Lt => a < b,
            CmpOp::Le => a <= b,
            CmpOp::Gt => a > b,
            CmpOp::Ge => a >= b,
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            CmpOp::Eq => "==",
            CmpOp::Ne => "!=",
            CmpOp::Lt => "<",
            CmpOp::Le => "<=",
            CmpOp::Gt => ">",
            CmpOp::Ge => ">=",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Cond {
    Flag { name: String },
    Var { name: String, op: CmpOp, value: i64 },
    /// Whoever set the event off (a party member who talks, uses or opens something; else the hero) carries at least
    /// `count` of the item, in its bag or worn (coins: the party's purse).
    HasItem { item: String, count: u32 },
    /// Calls a Rhai function returning `bool`.
    Script { function: String },
    /// The hit points of whoever set the event off (a party member who talks; else the hero) compared with a value.
    PlayerHp { op: CmpOp, value: i64 },
    /// A prop is in the given state.
    PropState { target: TargetName, state: String },
    /// A quest's status / stage (`stage` is used by the stage checks).
    Quest { quest: String, check: crate::quest::QuestCheck, stage: u32 },
    /// The player character is male / female.
    PlayerSex { sex: crate::state::Sex },
    /// The time of day is between `from` and `to` hours (wraps around midnight, e.g. 20 to 6).
    TimeBetween { from: f32, to: f32 },
    /// Whether whoever set the event off (a party member who talks; else the hero; nobody: the leader) is proficient
    /// in a skill, tool or saving throw (`stealth`, `thieves-tools`, `save:dex`): 1 when proficient, 0 when not,
    /// compared with `level` ("≥ 1" = proficient). Until 0.27 a skill tree's level.
    Skill { skill: String, op: CmpOp, level: i64 },
    /// Whoever set the event off (a party member who talks; else the hero) knows the spell or has it prepared.
    KnowsSpell { spell: String },
    /// The character level of whoever set the event off (a party member who talks; else the hero) compared with a
    /// value.
    Level { op: CmpOp, value: i64 },
    /// Whoever set the event off (a party member who talks; else the hero) has a condition (`Any` = any condition;
    /// until 0.27 a status effect).
    HasEffect { kind: crate::srd::Condition },
    /// How many characters of a definition the player has defeated, compared with a number.
    Defeated { character: String, op: CmpOp, count: i64 },
    /// How a character (or "player") rests on furniture: "sit", "lie", "stand"; "" = on its feet.
    Pose { target: TargetName, pose: String },
    /// The race of whoever set the event off (a party member who talks; else the hero; `races::RaceDef`; "" = none).
    PlayerRace { race: String },
    /// The player's standing with a faction (-100..100) compared with a value.
    FactionStanding { faction: String, op: CmpOp, value: i64 },
    /// A timer's seconds left compared with a value (a timer that isn't running has 0: "> 0" =
    /// running).
    Timer { name: String, op: CmpOp, seconds: i64 },
    /// A text variable equals a text (`ignore_case`: "Rosehill" = "rosehill"; leading and
    /// trailing spaces never count; an empty `value` = the variable is empty).
    TextVar { name: String, value: String, #[serde(default)] ignore_case: bool },
    /// The last ability check or saving throw (*Ability check*, `check()`, a lock, crafting)
    /// succeeded, by at least `by` (0 = just succeeded).
    CheckPassed {
        #[serde(default)]
        by: i64,
    },
    /// The class (`classes::ClassDef`) or subclass of whoever set the event off (a party member who talks; else the
    /// hero), at a level compared with `level`: one of its classes (multiclassing) and its level in it (`class` "" =
    /// any class, the character level; no class = false).
    Class {
        class: String,
        #[serde(default = "cmp_ge")]
        op: CmpOp,
        #[serde(default = "one_i64")]
        level: i64,
    },
    /// The hero's money (every coin carried) in copper pieces, compared with `cp`.
    Money {
        #[serde(default = "cmp_ge")]
        op: CmpOp,
        cp: i64,
    },
    /// Whoever set the event off (a party member who talks; else the hero) is attuned to the magic item.
    Attuned { item: String },
    /// A character (by name or definition id) was knocked out in a fight instead of killed.
    KnockedOut { name: String },
    /// The passive check of `what` (10 + the bonus, ±5 for advantage / disadvantage: dim light for Perception) of
    /// whoever set the event off (a party member; else the hero; nobody: the leader) is at least `dc`: noticed
    /// without rolling.
    Passive { what: String, dc: i32 },
    /// The hero's last search (the action bar's Search: Perception) reached `dc`.
    SearchRoll { dc: i32 },
    /// The hero has this magical contagion, caught and not ended ("" = any).
    HasDisease { disease: String },
    /// Whoever set the event off (a party member who talks; else the hero) has taken this feat (at a level-up, in the
    /// creator, or given).
    HasFeat { feat: String },
    /// The alignment (0.42) of whoever set the event off (a party member who talks: its stat block's; else the hero's)
    /// is one of these: its law one of `law` and its morality one of `morality` (an empty list: any). "Lawful good":
    /// Lawful and Good; "any good": Good alone; "not evil": Evil, negated; both empty: it has an alignment at all. An
    /// unaligned one passes no such test.
    Alignment {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        law: Vec<crate::alignment::Law>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        morality: Vec<crate::alignment::Morality>,
    },
    /// Whoever set the event off worships the god (0.42; "" = any god): the hero's god; a party member worships none.
    Worships { god: String },
    /// Whoever set the event off (a party member who talks; else the hero) has this class feature or racial trait at its
    /// level (0.45), by its id: *thieves-cant*, *second-wind*. Chosen options count (a subclass's).
    HasFeature { feature: String },
}

fn cmp_ge() -> CmpOp {
    CmpOp::Ge
}

fn one_i64() -> i64 {
    1
}

/// Whether `hour` lies in `from..to` (hours 0..24; `from > to` wraps around midnight).
pub fn hour_between(hour: f32, from: f32, to: f32) -> bool {
    let h = hour.rem_euclid(24.0);
    if from <= to {
        h >= from && h < to
    } else {
        h >= from || h < to
    }
}

impl Cond {
    pub fn label(&self) -> &'static str {
        match self {
            Cond::Flag { .. } => "Flag set",
            Cond::Var { .. } => "Variable",
            Cond::HasItem { .. } => "Has item",
            Cond::Script { .. } => "Script",
            Cond::PlayerHp { .. } => "Player HP",
            Cond::PropState { .. } => "Prop state",
            Cond::Quest { .. } => "Quest",
            Cond::PlayerSex { .. } => "Player sex",
            Cond::TimeBetween { .. } => "Time of day",
            Cond::Skill { .. } => "Proficient in",
            Cond::KnowsSpell { .. } => "Knows spell",
            Cond::Level { .. } => "Player level",
            Cond::HasEffect { .. } => "Player has condition",
            Cond::Defeated { .. } => "Defeated count",
            Cond::Pose { .. } => "Pose (sitting, asleep)",
            Cond::PlayerRace { .. } => "Player race",
            Cond::FactionStanding { .. } => "Faction standing",
            Cond::Timer { .. } => "Timer",
            Cond::TextVar { .. } => "Text variable",
            Cond::CheckPassed { .. } => "Check passed",
            Cond::Class { .. } => "Has class",
            Cond::Money { .. } => "Has money",
            Cond::Attuned { .. } => "Is attuned",
            Cond::KnockedOut { .. } => "Was knocked out",
            Cond::Passive { .. } => "Passive check",
            Cond::SearchRoll { .. } => "Search found",
            Cond::HasDisease { .. } => "Has contagion",
            Cond::HasFeat { .. } => "Has feat",
            Cond::Alignment { .. } => "Alignment is",
            Cond::Worships { .. } => "Worships",
            Cond::HasFeature { .. } => "Has feature",
        }
    }
    pub fn templates() -> Vec<Cond> {
        vec![
            Cond::Flag { name: String::new() },
            Cond::Var { name: String::new(), op: CmpOp::Eq, value: 0 },
            Cond::HasItem { item: String::new(), count: 1 },
            Cond::Script { function: String::new() },
            Cond::PlayerHp { op: CmpOp::Lt, value: 3 },
            Cond::PropState { target: "self".into(), state: String::new() },
            Cond::Quest { quest: String::new(), check: crate::quest::QuestCheck::Active, stage: 0 },
            Cond::PlayerSex { sex: crate::state::Sex::Female },
            Cond::TimeBetween { from: 20.0, to: 6.0 },
            Cond::Skill { skill: String::new(), op: CmpOp::Ge, level: 1 },
            Cond::KnowsSpell { spell: String::new() },
            Cond::Level { op: CmpOp::Ge, value: 2 },
            Cond::HasEffect { kind: crate::srd::Condition::Poisoned },
            Cond::Defeated { character: String::new(), op: CmpOp::Ge, count: 10 },
            Cond::Pose { target: "self".into(), pose: "lie".into() },
            Cond::PlayerRace { race: String::new() },
            Cond::FactionStanding { faction: String::new(), op: CmpOp::Le, value: -20 },
            Cond::Timer { name: "timer".into(), op: CmpOp::Gt, seconds: 0 },
            Cond::TextVar { name: String::new(), value: String::new(), ignore_case: true },
            Cond::CheckPassed { by: 0 },
            Cond::Class { class: String::new(), op: CmpOp::Ge, level: 1 },
            Cond::Money { op: CmpOp::Ge, cp: 100 },
            Cond::Attuned { item: String::new() },
            Cond::KnockedOut { name: String::new() },
            Cond::Passive { what: "perception".into(), dc: 13 },
            Cond::SearchRoll { dc: 15 },
            Cond::HasDisease { disease: String::new() },
            Cond::HasFeat { feat: String::new() },
            Cond::Alignment { law: Vec::new(), morality: vec![crate::alignment::Morality::Good] },
            Cond::Worships { god: String::new() },
            Cond::HasFeature { feature: String::new() },
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Condition {
    pub cond: Cond,
    #[serde(default)]
    pub negate: bool,
}

impl Condition {
    pub fn new(cond: Cond) -> Self {
        Condition { cond, negate: false }
    }

    pub fn eval(&self, world: &WorldState, script: &mut dyn FnMut(&str) -> bool) -> bool {
        let v = match &self.cond {
            Cond::Flag { name } => world.flag(name),
            Cond::Var { name, op, value } => op.apply(world.var(name), *value),
            Cond::HasItem { item, count } => world.item_count(item) >= *count,
            Cond::Script { function } => script(function),
            Cond::PlayerHp { op, value } => op.apply(world.hero.hp.unwrap_or(0) as i64, *value),
            // Needs the running game (see `conditions_met`).
            Cond::PropState { .. } => false,
            Cond::Quest { quest, check, stage } => world.check_quest(quest, *check, *stage),
            Cond::PlayerSex { sex } => world.person.sex == *sex,
            Cond::TimeBetween { from, to } => hour_between(world.clock.hour, *from, *to),
            Cond::Skill { skill, op, level } => op.apply(world.lead_proficient(skill) as i64, *level),
            Cond::KnowsSpell { spell } => world.hero.spells.contains(spell) || world.hero.prepared.iter().any(|s| s == spell),
            Cond::Level { op, value } => op.apply(world.player_level() as i64, *value),
            Cond::HasEffect { kind } => crate::srd::conditions::has(&world.hero.effects, *kind),
            Cond::Defeated { character, op, count } => op.apply(world.defeated(character) as i64, *count),
            // Needs the running game (see `conditions_met`).
            Cond::Pose { .. } => false,
            Cond::PlayerRace { race } => world.person.race == *race || (!race.is_empty() && world.person.race_parent == *race),
            // The saved standing; the running game adds the starting one (see `conditions_met`).
            Cond::FactionStanding { faction, op, value } => op.apply(world.story.standing.get(faction).copied().unwrap_or(0) as i64, *value),
            Cond::Timer { name, op, seconds } => op.apply(world.story.timers.get(name).map_or(0, |t| t.left.ceil() as i64), *seconds),
            Cond::TextVar { name, value, ignore_case } => {
                let (a, b) = (world.text(name).trim(), value.trim());
                if *ignore_case {
                    a.to_lowercase() == b.to_lowercase()
                } else {
                    a == b
                }
            }
            Cond::CheckPassed { by } => world.dice.last_check.as_ref().is_some_and(|r| r.success == Some(true) && r.margin() >= *by),
            Cond::Class { class, op, level } => {
                // (Any of the hero's classes; its level in that class, the character level when
                // none is named.)
                let classes = world.class_levels();
                let found = classes.iter().find(|(c, _)| class.is_empty() || c.class == *class || (!c.subclass.is_empty() && c.subclass == *class));
                found.is_some_and(|(_, l)| op.apply(if class.is_empty() { world.player_level() } else { *l } as i64, *level))
            }
            Cond::Money { op, cp } => op.apply(world.money_cp() as i64, *cp),
            Cond::Attuned { item } => world.hero.attuned.iter().any(|a| a == item),
            Cond::KnockedOut { name } => world.was_knocked_out(name),
            Cond::Passive { what, dc } => world.lead_passive(what).is_some_and(|v| v >= *dc as i64),
            Cond::SearchRoll { dc } => world.person.last_search.is_some_and(|v| v >= *dc as i64),
            Cond::HasDisease { disease } => world.hero.diseases.iter().any(|d| disease.is_empty() || d.id == *disease),
            Cond::HasFeat { feat } => world.has_feat(feat),
            Cond::Alignment { law, morality } => crate::alignment::matches(world.person.alignment, law, morality),
            Cond::Worships { god } => !world.person.god.is_empty() && (god.is_empty() || world.person.god == *god),
            // Needs the running game (see `conditions_met`).
            Cond::HasFeature { .. } => false,
        };
        v != self.negate
    }
}

pub fn all_met(
    conds: &[Condition],
    world: &WorldState,
    script: &mut dyn FnMut(&str) -> bool,
) -> bool {
    conds.iter().all(|c| c.eval(world, script))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum VarOp {
    Set,
    #[default]
    Add,
}

/// Entity addressed by an action: `"self"` (trigger owner), `"player"`, or an entity name.
pub type TargetName = String;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Action {
    /// Show a text box and wait for the player to confirm.
    Dialog { speaker: String, text: String },
    /// Ask a question; the chosen option index (0-based) is stored in variable `var`.
    Choice {
        speaker: String,
        text: String,
        options: Vec<String>,
        var: String,
        /// When each answer is offered, in the answers' order (0.42): an answer is shown only
        /// while all of its conditions hold (an empty list, or none given: always). The variable
        /// still gets the answer's own number, the hidden ones counted; when no answer is left,
        /// the question isn't asked and the variable is set to -1.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        shown_if: Vec<Vec<Condition>>,
    },
    /// Gives items to whoever set the event off (a party member who talks or uses an item: into its own bag; else the
    /// hero's inventory; coins: the party's purse).
    GiveItem { item: String, count: u32 },
    /// Takes items from whoever set the event off (a party member who talks or uses an item: its own bag; else the
    /// hero's inventory and gear).
    TakeItem { item: String, count: u32 },
    SetFlag { name: String, value: bool },
    SetVar { name: String, op: VarOp, value: i64 },
    /// Move the player to a spawn point (on another map or the current one).
    Teleport { map: String, spawn: String },
    /// Show/hide an entity (hidden entities don't collide or interact). Persisted.
    SetActive { target: TargetName, active: bool },
    /// Walk an entity by a tile offset; blocks until it arrives.
    Move { target: TargetName, dx: i32, dy: i32 },
    Face { target: TargetName, facing: Facing },
    Wait { seconds: f32 },
    /// Raise a custom event; matching triggers run before the rest of this sequence.
    Emit { name: String },
    /// Call a Rhai function from the project's scripts.
    RunScript { function: String },
    If { conditions: Vec<Condition>, then: Vec<Action>, otherwise: Vec<Action> },
    PlaySound {
        sound: String,
        /// Times its own volume (1 = as set in the Sounds form).
        #[serde(default = "one_f32")]
        volume: f32,
        /// 1 = as it is, 2 = an octave higher (and faster), 0.5 = an octave lower.
        #[serde(default = "one_f32")]
        pitch: f32,
        /// -1 = left, 0 = both sides, 1 = right.
        #[serde(default)]
        pan: f32,
    },
    /// Switch the looping music (empty = stop); `fade` > 0 crossfades over that many seconds.
    PlayMusic {
        sound: String,
        #[serde(default)]
        fade: f32,
    },
    /// Restore (or with a negative amount, remove) hit points of whoever set the event off (a party member who talks
    /// to a healer; else the hero).
    Heal { amount: i32 },
    /// Locks or unlocks a prop without a key (unlocking applies its "on unlock" effect).
    SetLocked { target: TargetName, locked: bool },
    /// Switches a prop to one of its states (look and whether it blocks movement).
    SetState { target: TargetName, state: String },
    /// Opens the trade window of a merchant character.
    OpenShop { target: TargetName },
    /// Starts / advances / completes / fails a quest (`stage` is used by `SetStage`).
    Quest { quest: String, op: crate::quest::QuestOp, stage: u32 },
    /// Starts (the character's own route, or `points` in tile coordinates) or stops a
    /// character's patrol.
    Patrol {
        target: TargetName,
        active: bool,
        #[serde(default)]
        points: Vec<(i32, i32)>,
    },
    /// Sets the time of day (hours, 0..24).
    SetTime { hour: f32 },
    /// Makes the hero proficient in a skill, tool or saving throw (`level` > 0) or takes the
    /// proficiency away (0). Until 0.27 a skill tree's level.
    SetSkill { skill: String, level: u32 },
    /// Teaches a spell to whoever set the event off (a party member who talks: when its class lists the spell; else
    /// the hero).
    LearnSpell { spell: String },
    /// Damages every hostile character within `radius` tiles of the player (spell effects); the player, the party and
    /// peaceful characters are never hurt.
    DamageAround {
        damage: i32,
        radius: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// A light around the player for a while (radius in tiles).
    PlayerLight {
        radius: f32,
        seconds: f32,
        #[serde(default = "spell_light_color")]
        color: [u8; 3],
        #[serde(default)]
        flicker: bool,
    },
    /// Starts magic targeting: the player's next click (an enemy or a spot) calls the Rhai
    /// function `function(x, y)` with the target in tile coordinates (X: straight ahead,
    /// right-click / Esc cancel).
    Aim { function: String },
    /// An animated sprite flies from the player to tile point (`x`, `y`) at `speed` tiles per
    /// second, then calls `function(x, y)` (if set).
    Fly { sprite: FxSprite, x: f32, y: f32, speed: f32, function: String },
    /// Plays an animated sprite once, centered on tile point (`x`, `y`) (explosions, sparkles).
    Effect { sprite: FxSprite, x: f32, y: f32 },
    /// Damages every hostile character within `radius` tiles of tile point (`x`, `y`); the player, the party and peaceful
    /// characters are never hurt.
    DamageArea {
        x: f32,
        y: f32,
        radius: f32,
        damage: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// A light at tile point (`x`, `y`) for `seconds` (radius in tiles; fades out at the end).
    LightAt { x: f32, y: f32, radius: f32, seconds: f32, color: [u8; 3], flicker: bool },
    /// Heals the player and friendly characters within `radius` tiles of tile point (`x`, `y`).
    HealArea { x: f32, y: f32, radius: f32, amount: i32 },
    /// Puts an item into its slot (clothing, armor, weapon, left hand) on a character; what it
    /// wore there goes to its carried items. The player takes it from the inventory (or gets it).
    Equip {
        target: TargetName,
        item: String,
        /// Where it goes; empty = the item's own slot. The left hand (*Offhand*) also takes a
        /// light melee weapon (fighting with two weapons), the second ring slot a ring. An item
        /// the slot doesn't take is not put on (the log says why).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<crate::defs::EquipSlot>,
    },
    /// Takes off what a character wears / holds in a slot (into its carried items).
    Unequip { target: TargetName, slot: crate::defs::EquipSlot },
    /// Adds items to what a character carries (the player: the inventory).
    GiveItemTo { target: TargetName, item: String, count: u32 },
    /// Takes items from what a character carries.
    TakeItemFrom { target: TargetName, item: String, count: u32 },
    /// Hides or shows the game's HUD (status frame, clock, action bar, buttons), e.g. for a
    /// cut-scene; dialogs and windows the player opens still show. The player toggles it with H.
    SetUiVisible { visible: bool },
    /// Plays the Rhai function `function` as a cut-scene: the HUD is hidden, black bars slide
    /// in, the player and the other characters wait while its actions run (walking, dialogs,
    /// waits, ...); afterwards everything is as before.
    Cutscene { function: String },
    /// Ends a cut-scene (queued after its actions by `Cutscene`).
    EndCutscene,
    /// Walks a character (or the player) to the middle of tile (`x`, `y`) in a straight line, through walls and whatever else
    /// stands in the way (one *Walk to tile* for each corner goes round); blocks until it arrives.
    WalkTo { target: TargetName, x: i32, y: i32 },
    /// Walks a character (or the player) up to another one (`to`) in a straight line, through walls and whatever else
    /// stands in the way, stopping a tile before it; then both face each other. Blocks until it arrives.
    Approach { target: TargetName, to: TargetName },
    /// Puts a character (or the player) on tile (`x`, `y`) at once (no walking).
    Place { target: TargetName, x: i32, y: i32 },
    /// Darkens the scene to `amount` (0 = normal, 1 = deep night) over `seconds`, e.g. so that
    /// lights show in a cut-scene by day. Not saved (loading resets it); a cut-scene's end fades
    /// back to normal.
    Dim { amount: f32, seconds: f32 },
    /// Switches the enemy spawners of a map off (or on again): `zone` = one spawner zone by
    /// name, "" = all of them; `map` "" = the current map. Their characters on the current map
    /// vanish. Saved.
    SetSpawners { map: String, zone: String, active: bool },
    /// Defeats every hostile character on the current map at once (with their loot, dropped
    /// items and *Defeated* triggers, like a defeat in combat).
    DefeatEnemies,
    /// Saves the game to the autosave slot as soon as the running event (dialogs, cut-scene)
    /// has finished.
    Autosave,
    /// Gives experience to the hero, or to a party member (negative takes it away; the level never
    /// drops).
    GiveXp {
        amount: i64,
        /// Who gains it: empty = the hero; else a party member by name (or "self" on the
        /// member's own triggers), who levels up from it as the hero does. Since 0.42.
        #[serde(default)]
        target: TargetName,
    },
    /// *Apply condition*: a condition (and / or ongoing damage) on the player or a character,
    /// unless its saving throw succeeds (until 0.27 a status effect).
    ApplyEffect { target: TargetName, effect: crate::srd::ConditionSpec },
    /// *Remove condition* (`None` or `Any` = all of them, ongoing damage too) from the player or a
    /// character.
    CureEffect { target: TargetName, kind: Option<crate::srd::Condition> },
    /// Shakes the screen (`strength` 1 = like a hit) - earthquakes, explosions, a boss landing.
    Shake { seconds: f32, strength: f32 },
    /// Weather of a map ("" = the current one); `None` = back to the map's own weather. Kept
    /// in the save game.
    SetWeather { map: String, weather: Option<crate::map::Weather> },
    /// Makes a character follow its daily schedule again (`active`) or stop following it.
    Schedule { target: TargetName, active: bool },
    /// A placed character joins the player as a companion (`join`) or leaves (goes back to
    /// where it is placed).
    Companion { target: TargetName, join: bool },
    /// Opens the crafting window with the recipes of `station` (`title` "" = "Crafting").
    OpenCrafting { station: String, title: String },
    /// Unlocks an achievement (the player's, kept across save games).
    UnlockAchievement { id: String },
    /// A custom lock puzzle: a DEX (Thieves' Tools) check against the DC `difficulty`; 1 (picked)
    /// or 0 goes into variable `var`. (Until 0.27 the lockpicking game with a skill level as
    /// difficulty; the editor converts old levels to DCs.)
    Lockpick { difficulty: u32, var: String },
    /// The player sleeps `hours` (camping, an inn's "Rest"): the screen fades, the clock jumps,
    /// HP and spell slots are restored (a long rest); blocks until the player is awake again.
    Sleep { hours: f32 },
    /// Heals a character (negative = hurts it): `"player"`, `"self"` or a character's name. On
    /// an item's *on use* the player's choice of target replaces a plain *Heal player*.
    HealCharacter { target: TargetName, amount: i32 },
    /// Tells a companion (or "all" of them) what to do: "attack", "defend", "passive" (how it
    /// fights), "stay" (wait here) or "follow".
    CompanionOrder { target: TargetName, order: String },
    /// Opens a companion's window (its gear and bag next to the player's inventory) once the
    /// running event is over.
    OpenCompanion { target: TargetName },
    /// Sets the mood a character's portrait shows (one of its definition's mood portraits; ""
    /// = its usual one) until changed or the running event is over. `target`: a character on
    /// the map, or a character definition's id or name.
    Mood { target: TargetName, mood: String },
    /// Shows a picture over the game: a texture drawn whole, at `scale` (1 = its own
    /// pixels) or scaled down to fit the window, aspect ratio kept. `scroll`: a picture taller
    /// than the window is fitted to its width and pans down and back up at `speed` (screen
    /// pixels per second); the player can scroll it too. `wait`: the event waits until the player
    /// closes it; otherwise it stays under the following dialogs until *Hide image* or the end of
    /// the event.
    ShowImage {
        texture: String,
        #[serde(default = "yes")]
        wait: bool,
        #[serde(default)]
        scroll: bool,
        #[serde(default = "image_speed")]
        speed: f32,
        #[serde(default = "one_f32")]
        scale: f32,
    },
    /// Takes a picture of *Show image* away.
    HideImage,
    /// Changes a merchant's stock (`target`: a merchant on the map): *Add* `count` of `item` (a
    /// new line at `price`, 0 = the item's value), or *Set* it to `count` (0 removes the line).
    /// What villagers produce reaches their stall this way. Kept in save games.
    ShopStock {
        target: TargetName,
        item: String,
        #[serde(default)]
        op: VarOp,
        count: u32,
        #[serde(default)]
        price: u32,
    },
    /// Teaches a character a spell (`target`: a companion, or any character on the map, which
    /// casts it once it follows the player): under the SRD's rule only a character whose class
    /// lists the spell learns it.
    TeachSpell { target: TargetName, spell: String },
    /// Shows an emotion over a character's head (`player` too): a tag of an *Emotions* sprite
    /// sheet. `seconds` 0 = 2.5 s, below 0 = until cleared; `wait`: the event goes on when it is over.
    Emote { target: TargetName, emotion: String, #[serde(default)] seconds: f32, #[serde(default)] wait: bool },
    /// Takes a character's emotion away.
    ClearEmote { target: TargetName },
    /// Changes the player's standing with a faction (`factions.rs`; -100..100, at -20 or below
    /// its characters attack the player).
    ChangeStanding { faction: String, amount: i32 },
    /// A character (or "player") carries a prop in both hands ("" = puts it down); while carrying
    /// it holds nothing else and the player can't attack.
    Carry { target: TargetName, prop: String },
    /// A short line in a speech bubble over a character's head (`player` too) that doesn't stop
    /// play: one of `lines` at random, not the one it said last. `seconds` 0 = by the length.
    Bark { target: TargetName, lines: Vec<String>, #[serde(default)] seconds: f32 },
    /// A fighting character (*Chase* behaviour) runs to where another character (or "player")
    /// is, following it for a while, and fights whoever it sees on the way: a chief calling
    /// his men.
    RushTo { target: TargetName, to: TargetName },
    /// Shows a picture on a layer (1 to 100, drawn in number order above the map and below the
    /// HUD; a picture already there is replaced): a texture (a frame of it), placed `x`, `y`
    /// screen pixels from its `anchor` (like HUD elements), or with `on_map` its middle on map
    /// tile `x`, `y`. `opacity` 0 to 1, `rotation` in degrees, `tint` multiplies its colours.
    /// Saved with the game.
    ShowPicture {
        layer: u32,
        texture: String,
        #[serde(default)]
        frame: u32,
        #[serde(default)]
        anchor: crate::script_ui::Anchor,
        #[serde(default)]
        on_map: bool,
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default = "one_f32")]
        scale: f32,
        #[serde(default = "one_f32")]
        opacity: f32,
        #[serde(default)]
        rotation: f32,
        #[serde(default = "white")]
        tint: [u8; 3],
        #[serde(default)]
        blend: crate::pictures::Blend,
    },
    /// Moves a picture to new values (each one left out keeps its value) over `seconds` with
    /// `easing`; `wait`: the event goes on when it is there.
    MovePicture {
        layer: u32,
        #[serde(default)]
        to: crate::pictures::PictureTargets,
        #[serde(default = "one_f32")]
        seconds: f32,
        #[serde(default)]
        easing: crate::pictures::Easing,
        #[serde(default)]
        wait: bool,
    },
    /// Takes the picture of a layer away (0 = every picture).
    ErasePicture { layer: u32 },
    /// Colours the whole screen (over the lit world and the pictures, under the HUD) with
    /// `color` (its alpha = how strongly; 0 = no tint) over `seconds`; stays until changed and is
    /// saved. `wait`: the event goes on when it is there.
    TintScreen {
        color: [u8; 4],
        #[serde(default = "one_f32")]
        seconds: f32,
        #[serde(default)]
        wait: bool,
    },
    /// A flash of `color` (alpha = its strength) fading out over `seconds` (lightning, a spell).
    /// Left out when the player turned off screen effects.
    FlashScreen {
        color: [u8; 4],
        #[serde(default = "half_second")]
        seconds: f32,
    },
    /// Covers the screen with `color` over `seconds` (dialogs and the HUD stay over it); it lasts
    /// across map changes until *Fade in*. `wait`: the event goes on when it is covered.
    FadeOut {
        #[serde(default = "one_f32")]
        seconds: f32,
        #[serde(default)]
        color: [u8; 3],
        #[serde(default = "yes")]
        wait: bool,
    },
    /// Uncovers the screen of *Fade out* over `seconds`.
    FadeIn {
        #[serde(default = "one_f32")]
        seconds: f32,
        #[serde(default = "yes")]
        wait: bool,
    },
    /// Starts (or restarts) a named timer of `seconds`; `shown`: at the top of the screen. When it
    /// runs out it runs `function` and / or fires the custom event `event`. Timers pause while
    /// any window, menu or dialog is open, and are saved.
    StartTimer {
        name: String,
        seconds: f32,
        #[serde(default)]
        shown: bool,
        #[serde(default)]
        function: String,
        #[serde(default)]
        event: String,
    },
    /// Stops a timer (nothing runs).
    StopTimer { name: String },
    /// Asks the player for a whole number between `min` and `max` (a window with `text` over
    /// it; `digits` > 0 limits how many) and puts it into variable `var`; the event waits.
    InputNumber {
        text: String,
        var: String,
        #[serde(default)]
        digits: u32,
        #[serde(default)]
        min: i64,
        #[serde(default = "nine_nine_nine")]
        max: i64,
    },
    /// Asks the player for a text of at most `max_len` characters (prefilled with the text
    /// variable's value) and puts it into text variable `var`; the event waits.
    InputText {
        text: String,
        var: String,
        #[serde(default = "sixteen")]
        max_len: u32,
    },
    /// A character (`target`; "player" too) walks a list of steps (`routes::RouteStep`).
    /// `repeat`: from the start again when done (the event never waits for it); `skip_blocked`:
    /// a step whose tile is taken is left out (else it waits until it is free); `wait`: the
    /// event goes on when the route is done.
    MoveRoute {
        target: TargetName,
        steps: Vec<crate::routes::RouteStep>,
        #[serde(default)]
        repeat: bool,
        #[serde(default = "yes")]
        skip_blocked: bool,
        #[serde(default)]
        wait: bool,
    },
    /// Runs a common event's actions here, as if they stood in this list.
    CallCommon { id: String },
    /// Pans (and zooms) the camera to a tile, a character it then follows, or back to the
    /// player, over `seconds`; it returns to the player when the event or cut-scene is over.
    Camera {
        #[serde(default)]
        aim: crate::camera::CameraAim,
        #[serde(default = "one_f32")]
        seconds: f32,
        #[serde(default)]
        easing: crate::pictures::Easing,
        /// 1 = the usual size, 2 = twice as close.
        #[serde(default = "one_f32")]
        zoom: f32,
        #[serde(default)]
        wait: bool,
    },
    /// Text rolling up the screen over a background colour (credits, a story intro); the event
    /// waits until it has gone or the player skips it. Lines starting with `# ` are headings.
    ScrollText {
        text: String,
        /// Screen pixels per second.
        #[serde(default = "image_speed")]
        speed: f32,
        #[serde(default = "opaque_black")]
        background: [u8; 4],
    },
    /// A music effect (a fanfare): played once while the music ducks, then the music comes back.
    PlayMusicEffect {
        sound: String,
        /// The event waits until it is over.
        #[serde(default)]
        wait: bool,
    },
    /// Changes which faction a character on this map (or "player") belongs to; "" = back to its
    /// own (the placed character's, its definition's, its race's). Saved; who is hostile to whom
    /// is worked out again at once.
    SetFaction { target: TargetName, faction: String },
    /// Rolls an ability check (`what`: a skill like `persuasion`, an ability like `dex`, or
    /// ability:tool like `dex:thieves-tools`) or with `save` a saving throw (`what` = the ability)
    /// against `dc`, writes it into the roll log, remembers it (*Check passed*) and runs `then` on
    /// a success, `otherwise` on a failure. Rolled by whoever set the event off (a party member who talks, with its
    /// own scores; else the hero); an event nobody set off rolls the leader's check (a saving throw: the hero's).
    Check {
        what: String,
        #[serde(default)]
        save: bool,
        dc: i32,
        #[serde(default)]
        mode: crate::srd::Mode,
        #[serde(default)]
        then: Vec<Action>,
        #[serde(default)]
        otherwise: Vec<Action>,
    },
    /// Rolls dice (`2d6+STR`, `1d20`, `8d6`) into variable `var`, and into the roll log.
    Roll { dice: String, var: String },
    /// A short rest: the rest window, where the hero spends hit dice; an hour passes.
    ShortRest,
    /// A long rest of `hours` (8): full HP, all the hit dice back, one level of exhaustion less
    /// (SRD 5.2.1); conditions with a duration shorter than the rest are over.
    LongRest {
        #[serde(default = "eight")]
        hours: f32,
    },
    /// Starts a turn-based fight with the hostile characters near the player (nothing without
    /// any, or during one).
    StartCombat,
    /// Gives the hero (`target` "player") or a party member a class: its saving throws and
    /// proficiencies; the level's choices open the level-up window. `level` 0 keeps the level,
    /// another gives that one with its experience and hit points.
    SetClass {
        target: TargetName,
        class: String,
        #[serde(default)]
        level: u32,
    },
    /// Whoever set the event off (a party member who talks; else the hero) casts a spell outside a fight on `target`
    /// ("" = itself, "player" = the hero, or a character on this map): with its slot unless `free` (a scroll, a
    /// story's casting: the effect without the cost).
    CastSpell {
        spell: String,
        #[serde(default = "player_target")]
        target: TargetName,
        #[serde(default)]
        free: bool,
    },
    /// Gives the hero money (`cp` copper pieces) in the fewest gold, silver and copper pieces.
    GiveMoney { cp: u32 },
    /// Takes money (`cp` copper pieces) from the hero's coins, the change given back; nothing
    /// when they have less (check *Has money* first).
    TakeMoney { cp: u32 },
    /// The hero falls `feet` (a trapdoor, a collapsing floor): 1d6 bludgeoning per 10 ft (at most
    /// 20d6), prone for a moment; they stay where they are.
    Fall { feet: u32 },
    /// The hero eats `food` and drinks `water` days' worth (a ration = 1 day of food, a waterskin =
    /// half a day of water): what *Food and water* counts (the Rules page).
    Nourish { food: f32, water: f32 },
    /// A group check: the hero and every companion on the map roll `what` against `dc`; when at
    /// least half succeed, `then` runs, else `otherwise` (*Check passed* reads the outcome).
    GroupCheck {
        what: String,
        dc: i32,
        #[serde(default)]
        then: Vec<Action>,
        #[serde(default)]
        otherwise: Vec<Action>,
    },
    /// A contest: the hero's `what` against the character `target`'s `against` (empty = the
    /// same); the higher total wins (a tie isn't a win): `then`, else `otherwise`.
    Contest {
        what: String,
        target: TargetName,
        #[serde(default)]
        against: String,
        #[serde(default)]
        then: Vec<Action>,
        #[serde(default)]
        otherwise: Vec<Action>,
    },
    /// Damages a prop with object statistics (`target`: its name, "self"): `amount` of
    /// `damage_type` (None = untyped), past its threshold; at 0 hit points it breaks.
    DamageProp {
        target: TargetName,
        amount: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<crate::srd::DamageType>,
    },
    /// Disarms the trap of the zone or prop named `target` on this map (a lever, a hidden
    /// switch): it no longer springs.
    DisarmTrap { target: TargetName },
    /// The SRD's poisons: gives poison `item` (an item with a poison) to the hero or a character: its
    /// Constitution save, damage and conditions (a drugged ale, a gas trap).
    Poison { target: TargetName, item: String },
    /// The SRD 5.2.1's magical contagions: the hero is exposed to contagion `disease`
    /// (`defs/diseases.ron`): its saving throw (`save`; else it is caught), then it waits for its
    /// onset.
    ExposeDisease { disease: String, #[serde(default = "yes")] save: bool },
    /// Ends the hero's magical contagion `disease` ("" = every one): its exhaustion stays, its other
    /// effects end.
    CureDisease { disease: String },
    /// Runs `actions` alongside: they start now in a queue of their own and the event goes on at
    /// once (a walk while the camera pans; a cut-scene's cues that don't wait).
    Parallel { actions: Vec<Action> },
    /// The character `who` ("self" = the trigger's owner, else its name) takes the shape of the
    /// character definition `form` (a lycanthrope's animal), or its own again (`form` empty).
    /// `keep_hp`: its hit points go with it (the SRD's shapechangers), else the shape has hit points of its own
    /// (its definition's, in full) and the old ones come back with its own shape: at 0 in the shape it is itself again,
    /// the rest of the damage taken from the old ones.
    ChangeShape {
        who: TargetName,
        form: String,
        #[serde(default = "yes")]
        keep_hp: bool,
    },
    /// An action switched off: kept where it stands, but the game skips it (while testing what
    /// happens without it). Switched on again, it is `action` as it was.
    Off { action: Box<Action> },
    /// Opens the travel screen of the world map `world` (*World* in the Project browser) with the
    /// party at the place `place` ("" = the place whose map this is, else where the party was
    /// last), which becomes known. With `travel_to` (a place's id) the journey there starts at once
    /// along the route between them, whatever the route needs, or the party arrives there at once
    /// when no route joins them.
    OpenWorldMap {
        world: String,
        #[serde(default)]
        place: String,
        #[serde(default)]
        travel_to: String,
        /// With *Travel to*: the vehicle the journey is made with (its id, since 0.41), the passage
        /// sold where the party is or a vehicle of the party's lying there: its fare or upkeep is
        /// paid, its own encounters and rules apply, and the map fades out as it casts off. When
        /// there is no such way or the party can't pay, nothing happens but a message. Empty: on
        /// foot (a road, else any route).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        by: String,
    },
    /// The party gets the vehicle `vehicle` (*World* › *Vehicles*: bought, a reward): it lies at
    /// the place `place` of the world map `world`, or (both empty) where the party is on a world
    /// map. A journey with it starts where it lies.
    GiveVehicle {
        vehicle: String,
        #[serde(default)]
        world: String,
        #[serde(default)]
        place: String,
    },
    /// The party loses its vehicle `vehicle` (sold, sunk, stolen): the one it owns of that kind
    /// (the one lying where the party is, if there are more).
    TakeVehicle { vehicle: String },
    /// Whoever set the event off (a party member who talks; else the hero) gains Heroic Inspiration (SRD 5.2.1; one
    /// at a time, nothing when it has it): it rerolls its first failed d20 test, or with the player's option *Keep it*
    /// the one it is spent on. A reward for something heroic.
    HeroicInspiration,
    /// The hero takes feat `feat` (SRD 5.2.1), whatever its prerequisite asks; a feat it has already is given again only
    /// when the feat is repeatable. What the feat asks to choose (an ability score, skills) takes the first options the
    /// hero can use.
    GiveFeat { feat: String },
    /// Ends every curse on `target` ("player", "self" or a character's name), as Remove Curse does
    /// (SRD 5.2.1, *Curses*): the hero's attunement to cursed magic items ends with it.
    LiftCurse { #[serde(default = "player_target")] target: TargetName },
    /// Changes the hero's alignment (0.42): its law axis to `law` and its morality to `morality`
    /// (one left empty stays as it is; a hero without an alignment becomes neutral on that one).
    /// Both empty: the hero has none.
    SetAlignment {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        law: Option<crate::alignment::Law>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        morality: Option<crate::alignment::Morality>,
    },
    /// The hero worships the god from now on (0.42; "" = none: the hero gives up their faith).
    SetGod { god: String },
    /// The wind of a map ("" = the current one; 0.42): which way it blows and how strong, for still
    /// water, the trees and the rain. Not set = back to the map's own wind. Kept in the save game.
    SetWind {
        #[serde(default)]
        map: String,
        #[serde(default)]
        wind: Option<crate::map::Wind>,
    },
    /// `target` ("player", "self" or a character's name) tries to climb out of the chasm it lies at
    /// the bottom of (0.43): a Strength (Athletics) check, DC 10 up to 20 ft deep and 15 deeper (a
    /// climber or a flier needs none); in a fight only on its turn, and it takes its movement.
    /// Nothing when it lies in none.
    ClimbOut { #[serde(default = "player_target")] target: TargetName },
    /// Lets this many hours of the world's time go by at once (0.45; `0.5` = half an hour), as a rest or a journey does: the
    /// clock moves on, past midnight too, crops grow, and everything that lasts (conditions, spells, contagions) runs down.
    /// Nobody rests. (*Set time of day* only turns the clock: nothing runs down.)
    PassTime { hours: f32 },
    /// The one who acts (the hero, or the party member walked or on its turn) tries to pick the pocket of character `target`
    /// (0.45): a Dexterity (Sleight of Hand) check against its passive Perception, 5 less asleep. Unnoticed they get all the
    /// coins it carries, else one of the first thing (never what it wears or holds). Then the character's *Pocket picked* or
    /// *Pocket: caught* triggers run. Only characters outside the party (a beast only when it carries something); one who caught a hand is on guard until the map is left.
    PickPocket { target: TargetName },
    /// Character `target` turns hostile to the party for a day (0.46): it fights or runs, as its definition says, and its
    /// *Turns hostile* triggers run. With `hostile` off it calms down: its faction's standing decides again.
    TurnHostile {
        target: TargetName,
        #[serde(default = "yes")]
        hostile: bool,
    },
    /// Sends character `target` home (0.46), to a spot on this map or another: out of the fight if it is in one, still the same
    /// character (its name, its quests, what it carries, its friendship). It stays there, its daily routine off, until the
    /// clock next shows `until` (not set: until it is sent elsewhere or joins the party); then it goes on with its day.
    /// Not for party members.
    SendHome {
        target: TargetName,
        /// The map it goes to ("" = this one).
        #[serde(default)]
        map: String,
        /// Where there: a spawn point's name, the name of a piece of furniture (a bed it lies in, a chair it sits on) or a tile
        /// `x,y` ("" = the first spawn point).
        #[serde(default)]
        spot: String,
        /// The hour it takes up its day again (7.0 = seven in the morning, the next time the clock shows it). Not set: it stays.
        #[serde(default)]
        until: Option<f32>,
        /// All its hit points back and its conditions gone (off: it stays as hurt as it is).
        #[serde(default = "yes")]
        heal: bool,
        /// It is hostile no longer if it had turned on the party (its faction's standing decides again).
        #[serde(default = "yes")]
        calm: bool,
    },
    /// Uses the thing or character `target` from wherever the party is, as E beside it does (0.46): a door opens or closes, a
    /// lever is pulled, a chest's window opens, a lock asks for its key (Mage Hand).
    UseThing { target: TargetName },
    /// Water falls within `radius` tiles of tile point (`x`, `y`): the fires on creatures and things there go out (rain, a bucket).
    Douse { x: f32, y: f32, radius: f32 },
}

fn player_target() -> TargetName {
    "player".into()
}

fn eight() -> f32 {
    8.0
}

fn opaque_black() -> [u8; 4] {
    [0, 0, 0, 255]
}

fn nine_nine_nine() -> i64 {
    999
}

fn sixteen() -> u32 {
    16
}

fn half_second() -> f32 {
    0.5
}

fn white() -> [u8; 3] {
    [255, 255, 255]
}

fn yes() -> bool {
    true
}

/// Default speed of a scrolling picture (screen pixels per second).
pub fn image_speed() -> f32 {
    40.0
}

fn one_f32() -> f32 {
    1.0
}

/// Default color of spell lights (a cool white-blue).
pub fn spell_light_color() -> [u8; 3] {
    [190, 210, 255]
}

/// An animated sprite for the `Fly` / `Effect` actions: frames `first..=last` of a sprite sheet
/// (both 0 = every frame of the sheet).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct FxSprite {
    pub texture: String,
    pub first: u32,
    pub last: u32,
    /// Frames per second.
    pub fps: f32,
    /// Size factor (1 = the sheet's frame size).
    pub scale: f32,
    /// A light around it (radius in tiles, 0 = none); explosions' lights fade out.
    pub light: f32,
    /// The color of that light (default: a warm fire glow).
    pub glow: [u8; 3],
    /// *Effect*: shakes the screen this many seconds when it starts (0 = no shake).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub shake: f32,
    /// A named animation of the sheet (`TextureDef::tags`): replaces `first` / `last` / `fps`
    /// when the game plays it ("" = use them as they are).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
}

impl Default for FxSprite {
    fn default() -> Self {
        FxSprite { texture: String::new(), first: 0, last: 0, fps: 12.0, scale: 1.0, light: 0.0, glow: [255, 160, 70], shake: 0.0, tag: String::new() }
    }
}

impl Action {
    /// Visits this action and, through `If`, every nested action (depth first, this one first),
    /// so nobody has to spell the recursion out.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Action)) {
        f(self);
        if let Action::If { then, otherwise, .. } | Action::Check { then, otherwise, .. } | Action::GroupCheck { then, otherwise, .. } | Action::Contest { then, otherwise, .. } = self {
            for a in then.iter().chain(otherwise) {
                a.walk(f);
            }
        }
        if let Action::Parallel { actions } = self {
            for a in actions {
                a.walk(f);
            }
        }
        // (A switched-off action still names what it names: renames follow it.)
        if let Action::Off { action } = self {
            action.walk(f);
        }
    }

    /// A *Choice* with only the answers `shown` (their own numbers, in order) offered, followed by
    /// what turns the number picked on the screen back into the answer's own number in `var`
    /// (`shown_if`, the script's `choice_shown`). Nothing shown: `var` is -1 and nothing is asked.
    pub fn choice_of_shown(speaker: &str, text: &str, options: &[String], var: &str, shown: &[usize]) -> Vec<Action> {
        let var = var.trim();
        if shown.is_empty() {
            return if var.is_empty() { Vec::new() } else { vec![Action::SetVar { name: var.into(), op: VarOp::Set, value: -1 }] };
        }
        let ask = Action::Choice { speaker: speaker.into(), text: text.into(), options: shown.iter().filter_map(|k| options.get(*k).cloned()).collect(), var: var.into(), shown_if: Vec::new() };
        // (An *If* chain, last place first: each place is looked at once, so a number put back
        // is not taken for another place's.)
        let mut back: Vec<Action> = Vec::new();
        for (place, own) in shown.iter().enumerate().rev().filter(|(place, own)| *place != **own) {
            let is = Condition::new(Cond::Var { name: var.into(), op: CmpOp::Eq, value: place as i64 });
            back = vec![Action::If { conditions: vec![is], then: vec![Action::SetVar { name: var.into(), op: VarOp::Set, value: *own as i64 }], otherwise: back }];
        }
        if var.is_empty() {
            back.clear();
        }
        std::iter::once(ask).chain(back).collect()
    }

    /// The conditions of a *Choice*'s answers (`shown_if`), every list of them.
    pub fn answer_conditions(&self) -> &[Vec<Condition>] {
        match self {
            Action::Choice { shown_if, .. } => shown_if,
            _ => &[],
        }
    }

    /// [`Action::walk`] with mutable access.
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Action)) {
        f(self);
        if let Action::If { then, otherwise, .. } | Action::Check { then, otherwise, .. } | Action::GroupCheck { then, otherwise, .. } | Action::Contest { then, otherwise, .. } = self {
            for a in then.iter_mut().chain(otherwise.iter_mut()) {
                a.walk_mut(f);
            }
        }
        if let Action::Parallel { actions } = self {
            for a in actions {
                a.walk_mut(f);
            }
        }
        if let Action::Off { action } = self {
            action.walk_mut(f);
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Action::Dialog { .. } => "Dialog",
            Action::Choice { .. } => "Choice",
            Action::GiveItem { .. } => "Give item",
            Action::TakeItem { .. } => "Take item",
            Action::SetFlag { .. } => "Set flag",
            Action::SetVar { .. } => "Set variable",
            Action::Teleport { .. } => "Teleport",
            Action::SetActive { .. } => "Set active",
            Action::Move { .. } => "Move",
            Action::Face { .. } => "Face",
            Action::Wait { .. } => "Wait",
            Action::Emit { .. } => "Emit event",
            Action::RunScript { .. } => "Run script",
            Action::If { .. } => "If",
            Action::PlaySound { .. } => "Play sound",
            Action::PlayMusic { .. } => "Play music",
            Action::Heal { .. } => "Heal player",
            Action::SetLocked { .. } => "Set locked",
            Action::SetState { .. } => "Set prop state",
            Action::OpenShop { .. } => "Open shop",
            Action::Quest { .. } => "Quest",
            Action::Patrol { .. } => "Patrol",
            Action::SetTime { .. } => "Set time of day",
            Action::SetSkill { .. } => "Set proficiency",
            Action::LearnSpell { .. } => "Learn spell",
            Action::DamageAround { .. } => "Damage around player",
            Action::PlayerLight { .. } => "Light around player",
            Action::Aim { .. } => "Aim (then run script)",
            Action::Fly { .. } => "Fly effect to point",
            Action::Effect { .. } => "Play effect",
            Action::DamageArea { .. } => "Damage area",
            Action::LightAt { .. } => "Light at point",
            Action::HealArea { .. } => "Heal area",
            Action::Equip { .. } => "Equip item",
            Action::Unequip { .. } => "Unequip slot",
            Action::GiveItemTo { .. } => "Give item to character",
            Action::TakeItemFrom { .. } => "Take item from character",
            Action::SetUiVisible { .. } => "Show / hide UI",
            Action::Cutscene { .. } => "Play cutscene",
            Action::EndCutscene => "End cutscene",
            Action::WalkTo { .. } => "Walk to tile",
            Action::Approach { .. } => "Walk up to character",
            Action::Place { .. } => "Place at tile",
            Action::Dim { .. } => "Dim the scene",
            Action::SetSpawners { .. } => "Spawners on / off",
            Action::DefeatEnemies => "Defeat all enemies",
            Action::Autosave => "Autosave",
            Action::GiveXp { .. } => "Give experience",
            Action::ApplyEffect { .. } => "Apply condition",
            Action::CureEffect { .. } => "Remove condition",
            Action::Shake { .. } => "Shake the screen",
            Action::SetWeather { .. } => "Set weather",
            Action::Schedule { .. } => "Schedule",
            Action::Companion { .. } => "Companion",
            Action::OpenCrafting { .. } => "Open crafting",
            Action::UnlockAchievement { .. } => "Unlock achievement",
            Action::Lockpick { .. } => "Pick a lock (DEX check)",
            Action::Sleep { .. } => "Sleep",
            Action::HealCharacter { .. } => "Heal character",
            Action::CompanionOrder { .. } => "Companion order",
            Action::OpenCompanion { .. } => "Open companion window",
            Action::Mood { .. } => "Set mood",
            Action::ShowImage { .. } => "Show image",
            Action::HideImage => "Hide image",
            Action::ShopStock { .. } => "Shop stock",
            Action::TeachSpell { .. } => "Teach spell",
            Action::Emote { .. } => "Show emotion",
            Action::ClearEmote { .. } => "Clear emotion",
            Action::ChangeStanding { .. } => "Change standing",
            Action::Carry { .. } => "Carry prop",
            Action::Bark { .. } => "Bark (speech bubble)",
            Action::RushTo { .. } => "Rush to (fighters)",
            Action::ShowPicture { .. } => "Show picture",
            Action::MovePicture { .. } => "Move picture",
            Action::ErasePicture { .. } => "Erase picture",
            Action::TintScreen { .. } => "Tint screen",
            Action::FlashScreen { .. } => "Flash screen",
            Action::FadeOut { .. } => "Fade out",
            Action::FadeIn { .. } => "Fade in",
            Action::StartTimer { .. } => "Start timer",
            Action::StopTimer { .. } => "Stop timer",
            Action::InputNumber { .. } => "Input number",
            Action::InputText { .. } => "Input text",
            Action::MoveRoute { .. } => "Move route",
            Action::CallCommon { .. } => "Call common event",
            Action::Camera { .. } => "Camera",
            Action::ScrollText { .. } => "Scroll text",
            Action::PlayMusicEffect { .. } => "Play music effect",
            Action::SetFaction { .. } => "Set faction",
            Action::Check { save: false, .. } => "Ability check",
            Action::Check { save: true, .. } => "Saving throw",
            Action::Roll { .. } => "Roll dice",
            Action::ShortRest => "Short rest",
            Action::LongRest { .. } => "Long rest",
            Action::StartCombat => "Start fight",
            Action::SetClass { .. } => "Set class",
            Action::CastSpell { .. } => "Cast spell",
            Action::GiveMoney { .. } => "Give money",
            Action::TakeMoney { .. } => "Take money",
            Action::Fall { .. } => "Fall",
            Action::Nourish { .. } => "Eat / drink",
            Action::GroupCheck { .. } => "Group check",
            Action::Contest { .. } => "Contest",
            Action::DamageProp { .. } => "Damage prop",
            Action::DisarmTrap { .. } => "Disarm trap",
            Action::Poison { .. } => "Expose to poison",
            Action::ExposeDisease { .. } => "Expose to contagion",
            Action::CureDisease { .. } => "End contagion",
            Action::Parallel { .. } => "Run alongside",
            Action::ChangeShape { .. } => "Change shape",
            Action::Off { .. } => "Switched off",
            Action::OpenWorldMap { .. } => "Open world map",
            Action::GiveVehicle { .. } => "Give vehicle",
            Action::TakeVehicle { .. } => "Take vehicle",
            Action::HeroicInspiration => "Heroic inspiration",
            Action::GiveFeat { .. } => "Give feat",
            Action::LiftCurse { .. } => "Lift curse",
            Action::SetAlignment { .. } => "Set alignment",
            Action::SetGod { .. } => "Set god",
            Action::SetWind { .. } => "Set wind",
            Action::ClimbOut { .. } => "Climb out",
            Action::PassTime { .. } => "Let time pass",
            Action::PickPocket { .. } => "Pick a pocket (DEX check)",
            Action::TurnHostile { .. } => "Turn hostile / calm down",
            Action::SendHome { .. } => "Send home",
            Action::UseThing { .. } => "Use a thing from afar",
            Action::Douse { .. } => "Put out fires",
        }
    }

    /// Whether the title screen can play it (an entry of its own runs a script there): not what needs somebody to walk, a
    /// clock that runs, a fight, another map or a window of play. Such an action is skipped there with a message, and its
    /// event goes on. (Every action is named: a new one is decided on. The manual's `05-database.md` lists those skipped.)
    #[rustfmt::skip]
    pub fn plays_on_title(&self) -> bool {
        match self {
            Action::Teleport { .. } | Action::Move { .. } | Action::MoveRoute { .. } | Action::WalkTo { .. } | Action::Approach { .. }
            | Action::RushTo { .. } | Action::Patrol { .. } | Action::Fall { .. } | Action::ClimbOut { .. } | Action::Sleep { .. } | Action::PassTime { .. } | Action::PickPocket { .. } | Action::ShortRest
            | Action::LongRest { .. } | Action::StartCombat | Action::CastSpell { .. } | Action::Aim { .. } | Action::Fly { .. }
            | Action::DamageAround { .. } | Action::DamageArea { .. } | Action::Douse { .. } | Action::Poison { .. } | Action::OpenShop { .. } | Action::OpenCrafting { .. }
            | Action::TurnHostile { .. } | Action::SendHome { .. } | Action::UseThing { .. } | Action::OpenCompanion { .. } | Action::OpenWorldMap { .. } | Action::StartTimer { .. } | Action::Autosave => false,
            Action::Dialog { .. } | Action::Choice { .. } | Action::GiveItem { .. } | Action::TakeItem { .. } | Action::SetFlag { .. }
            | Action::SetVar { .. } | Action::SetActive { .. } | Action::Face { .. } | Action::Wait { .. } | Action::Emit { .. }
            | Action::RunScript { .. } | Action::If { .. } | Action::PlaySound { .. } | Action::PlayMusic { .. } | Action::Heal { .. }
            | Action::SetLocked { .. } | Action::SetState { .. } | Action::Quest { .. } | Action::SetTime { .. } | Action::SetSkill { .. }
            | Action::LearnSpell { .. } | Action::PlayerLight { .. } | Action::Effect { .. } | Action::LightAt { .. } | Action::HealArea { .. }
            | Action::Equip { .. } | Action::Unequip { .. } | Action::GiveItemTo { .. } | Action::TakeItemFrom { .. } | Action::SetUiVisible { .. }
            | Action::Cutscene { .. } | Action::EndCutscene | Action::Place { .. } | Action::Dim { .. } | Action::SetSpawners { .. }
            | Action::DefeatEnemies | Action::GiveXp { .. } | Action::ApplyEffect { .. } | Action::CureEffect { .. } | Action::Shake { .. }
            | Action::SetWeather { .. } | Action::Schedule { .. } | Action::Companion { .. } | Action::UnlockAchievement { .. }
            | Action::Lockpick { .. } | Action::HealCharacter { .. } | Action::CompanionOrder { .. } | Action::Mood { .. } | Action::ShowImage { .. }
            | Action::HideImage | Action::ShopStock { .. } | Action::TeachSpell { .. } | Action::Emote { .. } | Action::ClearEmote { .. }
            | Action::ChangeStanding { .. } | Action::Carry { .. } | Action::Bark { .. } | Action::ShowPicture { .. } | Action::MovePicture { .. }
            | Action::ErasePicture { .. } | Action::TintScreen { .. } | Action::FlashScreen { .. } | Action::FadeOut { .. } | Action::FadeIn { .. }
            | Action::StopTimer { .. } | Action::InputNumber { .. } | Action::InputText { .. } | Action::CallCommon { .. } | Action::Camera { .. }
            | Action::ScrollText { .. } | Action::PlayMusicEffect { .. } | Action::SetFaction { .. } | Action::Check { .. } | Action::Roll { .. }
            | Action::SetClass { .. } | Action::GiveMoney { .. } | Action::TakeMoney { .. } | Action::Nourish { .. } | Action::GroupCheck { .. }
            | Action::Contest { .. } | Action::DamageProp { .. } | Action::DisarmTrap { .. } | Action::ExposeDisease { .. }
            | Action::CureDisease { .. } | Action::Parallel { .. } | Action::ChangeShape { .. } | Action::Off { .. } | Action::GiveVehicle { .. }
            | Action::TakeVehicle { .. } | Action::HeroicInspiration | Action::GiveFeat { .. } | Action::LiftCurse { .. }
            | Action::SetAlignment { .. } | Action::SetGod { .. } | Action::SetWind { .. } => true,
        }
    }

    pub fn templates() -> Vec<Action> {
        let s = String::new;
        vec![
            Action::Dialog { speaker: s(), text: s() },
            Action::Choice { speaker: s(), text: s(), options: vec!["Yes".into(), "No".into()], var: "choice".into(), shown_if: Vec::new() },
            Action::GiveItem { item: s(), count: 1 },
            Action::TakeItem { item: s(), count: 1 },
            Action::SetFlag { name: s(), value: true },
            Action::SetVar { name: s(), op: VarOp::Set, value: 0 },
            Action::Teleport { map: s(), spawn: s() },
            Action::SetActive { target: "self".into(), active: false },
            Action::Move { target: "self".into(), dx: 0, dy: 1 },
            Action::Face { target: "self".into(), facing: Facing::Down },
            Action::Wait { seconds: 0.5 },
            Action::Emit { name: s() },
            Action::RunScript { function: s() },
            Action::If { conditions: Vec::new(), then: Vec::new(), otherwise: Vec::new() },
            Action::PlaySound { sound: s(), volume: 1.0, pitch: 1.0, pan: 0.0 },
            Action::PlayMusic { sound: s(), fade: 0.0 },
            Action::Heal { amount: 1 },
            Action::SetLocked { target: "self".into(), locked: false },
            Action::SetState { target: "self".into(), state: String::new() },
            Action::OpenShop { target: "self".into() },
            Action::Quest { quest: s(), op: crate::quest::QuestOp::Start, stage: 0 },
            Action::Patrol { target: "self".into(), active: true, points: Vec::new() },
            Action::SetTime { hour: 8.0 },
            Action::SetSkill { skill: String::new(), level: 1 },
            Action::LearnSpell { spell: String::new() },
            Action::DamageAround { damage: 2, radius: 2.0, damage_type: None },
            Action::PlayerLight { radius: 5.0, seconds: 30.0, color: spell_light_color(), flicker: false },
            Action::Aim { function: s() },
            Action::Fly { sprite: FxSprite::default(), x: 0.0, y: 0.0, speed: 8.0, function: s() },
            Action::Effect { sprite: FxSprite::default(), x: 0.0, y: 0.0 },
            Action::DamageArea { x: 0.0, y: 0.0, radius: 2.0, damage: 2, damage_type: None },
            Action::LightAt { x: 0.0, y: 0.0, radius: 3.0, seconds: 10.0, color: [255, 190, 120], flicker: true },
            Action::HealArea { x: 0.0, y: 0.0, radius: 2.0, amount: 2 },
            Action::Equip { target: "self".into(), item: s(), slot: None },
            Action::Unequip { target: "self".into(), slot: crate::defs::EquipSlot::Weapon },
            Action::GiveItemTo { target: "self".into(), item: s(), count: 1 },
            Action::TakeItemFrom { target: "self".into(), item: s(), count: 1 },
            Action::SetUiVisible { visible: false },
            Action::Cutscene { function: s() },
            Action::WalkTo { target: "self".into(), x: 0, y: 0 },
            Action::Approach { target: "self".into(), to: "player".into() },
            Action::Place { target: "player".into(), x: 0, y: 0 },
            Action::Dim { amount: 0.7, seconds: 1.0 },
            Action::SetSpawners { map: s(), zone: s(), active: false },
            Action::DefeatEnemies,
            Action::Autosave,
            Action::GiveXp { amount: 10, target: String::new() },
            Action::ApplyEffect { target: "player".into(), effect: crate::srd::ConditionSpec::template(crate::srd::Condition::Poisoned) },
            Action::CureEffect { target: "player".into(), kind: Some(crate::srd::Condition::Poisoned) },
            Action::Shake { seconds: 0.5, strength: 1.5 },
            Action::SetWeather { map: s(), weather: Some(crate::map::Weather::new(crate::map::WeatherKind::Rain, 0.6)) },
            Action::Schedule { target: "self".into(), active: false },
            Action::Companion { target: "self".into(), join: true },
            Action::OpenCrafting { station: s(), title: s() },
            Action::UnlockAchievement { id: s() },
            Action::Lockpick { difficulty: 12, var: "picked".into() },
            Action::Sleep { hours: 8.0 },
            Action::HealCharacter { target: "self".into(), amount: 2 },
            Action::CompanionOrder { target: "self".into(), order: "stay".into() },
            Action::OpenCompanion { target: "self".into() },
            Action::Mood { target: "self".into(), mood: "worried".into() },
            Action::ShowImage { texture: String::new(), wait: true, scroll: false, speed: image_speed(), scale: 1.0 },
            Action::HideImage,
            Action::ShopStock { target: "self".into(), item: String::new(), op: VarOp::Add, count: 3, price: 0 },
            Action::TeachSpell { target: "self".into(), spell: String::new() },
            Action::Emote { target: "self".into(), emotion: "joy".into(), seconds: 0.0, wait: false },
            Action::ClearEmote { target: "self".into() },
            Action::ChangeStanding { faction: String::new(), amount: 10 },
            Action::Carry { target: "player".into(), prop: String::new() },
            Action::Bark { target: "self".into(), lines: vec!["Fine weather today!".into()], seconds: 0.0 },
            Action::RushTo { target: s(), to: "self".into() },
            Action::ShowPicture {
                layer: 1,
                texture: s(),
                frame: 0,
                anchor: crate::script_ui::Anchor::Center,
                on_map: false,
                x: 0.0,
                y: 0.0,
                scale: 1.0,
                opacity: 1.0,
                rotation: 0.0,
                tint: white(),
                blend: crate::pictures::Blend::Normal,
            },
            Action::MovePicture { layer: 1, to: crate::pictures::PictureTargets { opacity: Some(0.0), ..Default::default() }, seconds: 1.0, easing: crate::pictures::Easing::InOut, wait: false },
            Action::ErasePicture { layer: 1 },
            Action::TintScreen { color: [255, 140, 60, 70], seconds: 2.0, wait: false },
            Action::FlashScreen { color: [255, 255, 255, 200], seconds: 0.5 },
            Action::FadeOut { seconds: 1.0, color: [0, 0, 0], wait: true },
            Action::FadeIn { seconds: 1.0, wait: true },
            Action::StartTimer { name: "timer".into(), seconds: 60.0, shown: true, function: s(), event: s() },
            Action::StopTimer { name: "timer".into() },
            Action::InputNumber { text: "How many?".into(), var: "answer".into(), digits: 0, min: 0, max: 999 },
            Action::InputText { text: "What is your name?".into(), var: "name".into(), max_len: 16 },
            Action::MoveRoute { target: "self".into(), steps: vec![crate::routes::RouteStep::Move { dir: crate::entity::Facing::Down, tiles: 1 }], repeat: false, skip_blocked: true, wait: true },
            Action::CallCommon { id: s() },
            Action::Camera { aim: crate::camera::CameraAim::Tile { x: 0, y: 0 }, seconds: 1.0, easing: crate::pictures::Easing::InOut, zoom: 1.0, wait: true },
            Action::ScrollText { text: "# The End\n\nThank you for playing!".into(), speed: 40.0, background: [0, 0, 0, 255] },
            Action::PlayMusicEffect { sound: s(), wait: false },
            Action::SetFaction { target: "self".into(), faction: String::new() },
            Action::Check { what: "persuasion".into(), save: false, dc: 12, mode: crate::srd::Mode::Normal, then: Vec::new(), otherwise: Vec::new() },
            Action::Check { what: "dex".into(), save: true, dc: 12, mode: crate::srd::Mode::Normal, then: Vec::new(), otherwise: Vec::new() },
            Action::Roll { dice: "1d20".into(), var: "roll".into() },
            Action::ShortRest,
            Action::LongRest { hours: 8.0 },
            Action::StartCombat,
            Action::SetClass { target: "player".into(), class: "fighter".into(), level: 0 },
            Action::CastSpell { spell: String::new(), target: "player".into(), free: true },
            Action::GiveMoney { cp: 100 },
            Action::TakeMoney { cp: 100 },
            Action::Fall { feet: 20 },
            Action::Nourish { food: 1.0, water: 0.0 },
            Action::GroupCheck { what: "stealth".into(), dc: 12, then: Vec::new(), otherwise: Vec::new() },
            Action::Contest { what: "athletics".into(), target: String::new(), against: String::new(), then: Vec::new(), otherwise: Vec::new() },
            Action::DamageProp { target: "self".into(), amount: 5, damage_type: Some(crate::srd::DamageType::Bludgeoning) },
            Action::DisarmTrap { target: String::new() },
            Action::Poison { target: "player".into(), item: "poison-basic-vial".into() },
            Action::ExposeDisease { disease: String::new(), save: true },
            Action::CureDisease { disease: String::new() },
            Action::Parallel { actions: vec![] },
            Action::ChangeShape { who: "self".into(), form: String::new(), keep_hp: true },
            Action::OpenWorldMap { world: String::new(), place: String::new(), travel_to: String::new(), by: String::new() },
            Action::GiveVehicle { vehicle: String::new(), world: String::new(), place: String::new() },
            Action::TakeVehicle { vehicle: String::new() },
            Action::HeroicInspiration,
            Action::GiveFeat { feat: String::new() },
            Action::LiftCurse { target: "player".into() },
            Action::SetAlignment { law: None, morality: Some(crate::alignment::Morality::Good) },
            Action::SetGod { god: String::new() },
            Action::SetWind { map: s(), wind: Some(crate::map::Wind { toward: 90.0, strength: 0.8 }) },
            Action::ClimbOut { target: "player".into() },
            Action::PassTime { hours: 1.0 },
            Action::PickPocket { target: String::new() },
            Action::TurnHostile { target: String::new(), hostile: true },
            Action::SendHome { target: "self".into(), map: s(), spot: s(), until: Some(7.0), heal: true, calm: true },
            Action::UseThing { target: String::new() },
            Action::Douse { x: 0.0, y: 0.0, radius: 2.0 },
        ]
    }
}

/// Where a list of triggers lives: the walks over a whole project ([`walk_db_triggers`],
/// [`walk_map_triggers`], `Project::for_each_trigger`) hand it along with the triggers.
#[derive(Clone, Copy)]
pub enum TriggerSite<'a> {
    /// An item definition's *on use* triggers.
    Item(&'a crate::defs::ItemDef),
    Prop(&'a crate::defs::PropDef),
    Character(&'a crate::defs::CharacterDef),
    /// A map's own triggers.
    Map(&'a str),
    Zone { map: &'a str, zone: &'a crate::map::Zone },
    /// A placed entity's own triggers (its definition's are separate).
    Entity { map: &'a str, entity: &'a crate::entity::EntityInstance },
}

impl TriggerSite<'_> {
    /// The owner kind that decides which events reach these triggers.
    pub fn owner(&self) -> TriggerOwner {
        match self {
            TriggerSite::Item(_) => TriggerOwner::ItemUse,
            TriggerSite::Prop(_) => TriggerOwner::Prop,
            TriggerSite::Character(_) => TriggerOwner::Character,
            TriggerSite::Map(_) => TriggerOwner::Map,
            TriggerSite::Zone { .. } => TriggerOwner::Zone,
            TriggerSite::Entity { entity, .. } => match entity.kind {
                crate::entity::EntityKind::Character => TriggerOwner::Character,
                crate::entity::EntityKind::Prop => TriggerOwner::Prop,
                crate::entity::EntityKind::Item => TriggerOwner::Pickup,
            },
        }
    }

    /// Where it is, for messages: "item sword", "map village, zone gate".
    pub fn label(&self) -> String {
        match self {
            TriggerSite::Item(d) => format!("item {}", d.id),
            TriggerSite::Prop(d) => format!("prop {}", d.id),
            TriggerSite::Character(d) => format!("character {}", d.id),
            TriggerSite::Map(m) => format!("map {m}"),
            TriggerSite::Zone { map, zone } => format!("map {map}, zone {}", zone.name),
            TriggerSite::Entity { map, entity } => format!("map {map}, {}", entity.label()),
        }
    }
}

/// Every trigger list of the definitions: items' *on use*, props', characters'.
pub fn walk_db_triggers<'a>(db: &'a crate::defs::Database, f: &mut dyn FnMut(TriggerSite<'a>, &'a [Trigger])) {
    for d in &db.items {
        f(TriggerSite::Item(d), &d.on_use);
    }
    for d in &db.props {
        f(TriggerSite::Prop(d), &d.triggers);
    }
    for d in &db.characters {
        f(TriggerSite::Character(d), &d.triggers);
    }
}

/// Every trigger list on a map: the map's own, its zones', its placed entities'.
pub fn walk_map_triggers<'a>(name: &'a str, map: &'a crate::map::Map, f: &mut dyn FnMut(TriggerSite<'a>, &'a [Trigger])) {
    f(TriggerSite::Map(name), &map.triggers);
    for zone in &map.zones {
        f(TriggerSite::Zone { map: name, zone }, &zone.triggers);
    }
    for entity in &map.entities {
        f(TriggerSite::Entity { map: name, entity }, &entity.triggers);
    }
}

/// Triggers in a project whose event never reaches them: "where: On <event>".
pub fn useless_triggers(project: &crate::project::Project) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |owner: TriggerOwner, ts: &[Trigger], place: String| {
        for t in ts.iter().filter(|t| !owner.allows(&t.on)) {
            out.push(format!("{place}: On {}", t.on.label()));
        }
    };
    project.for_each_trigger(&mut |site, ts| check(site.owner(), ts, site.label()));
    out
}

/// Every action of `actions`, nested ones (inside `If`) included.
pub fn walk_actions<'a>(actions: &'a [Action], f: &mut dyn FnMut(&'a Action)) {
    for a in actions {
        a.walk(f);
    }
}

/// [`walk_actions`] with mutable access.
pub fn walk_actions_mut(actions: &mut [Action], f: &mut dyn FnMut(&mut Action)) {
    for a in actions {
        a.walk_mut(f);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn text_variables_show_and_compare() {
        let mut w = WorldState::default();
        w.set_var("house_name", 3);
        w.story.texts.insert("house_name".into(), "Rosehill".into());
        assert_eq!(w.expand_text("Welcome home to {house_name}!"), "Welcome home to Rosehill!", "a text variable wins");
        let c = |value: &str, ignore_case: bool| Condition::new(Cond::TextVar { name: "house_name".into(), value: value.into(), ignore_case }).eval(&w, &mut |_| false);
        assert!(c("Rosehill", false) && c(" rosehill ", true) && !c("rosehill", false) && !c("", false));
        assert!(Condition::new(Cond::TextVar { name: "unset".into(), value: String::new(), ignore_case: false }).eval(&w, &mut |_| false));
    }

    /// `{speaker}` (0.44): the member who set the event off, else the hero; `{player}` stays the hero's.
    #[test]
    fn the_speaker_is_whoever_set_the_event_off() {
        let mut w = WorldState { person: crate::state::HeroPerson { name: "Ada".into(), ..Default::default() }, ..Default::default() };
        assert_eq!(w.expand_text("{speaker} and {player}"), "Ada and Ada");
        w.speaking.name = "Fenwick".into();
        assert_eq!(w.expand_text("{speaker}, friend of {player}."), "Fenwick, friend of Ada.");
    }

    #[test]
    fn time_of_day_condition_wraps_midnight() {
        use crate::state::WorldState;
        assert!(hour_between(22.0, 20.0, 6.0) && hour_between(3.0, 20.0, 6.0) && !hour_between(12.0, 20.0, 6.0));
        assert!(hour_between(9.0, 8.0, 18.0) && !hour_between(18.0, 8.0, 18.0));
        let mut w = WorldState { clock: crate::state::Clock { hour: 23.5, ..Default::default() }, ..Default::default() };
        let night = Condition::new(Cond::TimeBetween { from: 20.0, to: 6.0 });
        assert!(night.eval(&w, &mut |_| false));
        w.clock.hour = 10.0;
        assert!(!night.eval(&w, &mut |_| false));
    }

    use super::*;

    #[test]
    fn trigger_walk_visits_every_site() {
        use crate::entity::{EntityInstance, EntityKind};
        use crate::map::{Map, Zone, ZoneKind};
        let mut map = Map::new("m", 4, 4);
        map.triggers.push(Trigger::new(TriggerOn::MapEnter));
        map.zones.push(Zone { uid: 1, name: "gate".into(), x: 0, y: 0, w: 1, h: 1, kind: ZoneKind::Trigger, triggers: vec![Trigger::new(TriggerOn::Enter)], loot: None, shape: Default::default() });
        let mut npc = EntityInstance::new(2, EntityKind::Character, "guard", 63.0, 63.0);
        npc.triggers.push(Trigger::new(TriggerOn::Interact));
        map.entities.push(npc);
        let mut coin = EntityInstance::new(3, EntityKind::Item, "coin", 95.0, 95.0);
        coin.triggers.push(Trigger::new(TriggerOn::Interact));
        map.entities.push(coin);
        let mut seen = Vec::new();
        walk_map_triggers("m", &map, &mut |site, ts| seen.push((site.label(), site.owner(), ts.len())));
        assert_eq!(seen.len(), 4, "the map, its zone and both entities");
        assert_eq!(seen[0], ("map m".to_string(), TriggerOwner::Map, 1));
        assert_eq!(seen[1], ("map m, zone gate".to_string(), TriggerOwner::Zone, 1));
        assert_eq!(seen[2].1, TriggerOwner::Character);
        assert_eq!(seen[3].1, TriggerOwner::Pickup);
        assert!(seen[2].0.starts_with("map m, "), "{}", seen[2].0);
        // The definitions: one site per item, prop and character.
        let mut db = crate::defs::Database::default();
        db.items.push(crate::defs::ItemDef::fresh("potion"));
        db.props.push(crate::defs::PropDef::fresh("chest"));
        db.characters.push(crate::defs::CharacterDef::fresh("guard"));
        let mut owners = Vec::new();
        walk_db_triggers(&db, &mut |site, _| owners.push(site.owner()));
        assert_eq!(owners, [TriggerOwner::ItemUse, TriggerOwner::Prop, TriggerOwner::Character]);
    }

    #[test]
    fn trigger_owners() {
        assert!(TriggerOwner::Map.allows(&TriggerOn::MapEnter) && !TriggerOwner::Map.allows(&TriggerOn::Enter));
        assert!(TriggerOwner::Zone.allows(&TriggerOn::Enter) && !TriggerOwner::Zone.allows(&TriggerOn::MapEnter));
        assert!(!TriggerOwner::Zone.allows(&TriggerOn::UseItem { item: String::new() }));
        assert!(TriggerOwner::Prop.allows(&TriggerOn::Unlock) && !TriggerOwner::Character.allows(&TriggerOn::Unlock));
        // (A prop is defeated when it breaks: object statistics.)
        assert!(TriggerOwner::Character.allows(&TriggerOn::Defeat) && TriggerOwner::Prop.allows(&TriggerOn::Defeat) && !TriggerOwner::Pickup.allows(&TriggerOn::Defeat));
        assert!(!TriggerOwner::ItemUse.allows(&TriggerOn::Custom { name: "x".into() }));
        assert_eq!(TriggerOwner::Map.templates().iter().map(|t| t.label()).collect::<Vec<_>>(), vec!["Map enter", "Custom event", "Woke up", "Time reached", "Fight starts", "Fight ends", "Fell into a chasm"]);
        assert!(TriggerOwner::Character.allows(&TriggerOn::CombatStart) && !TriggerOwner::Prop.allows(&TriggerOn::CombatEnd));
        // Searched: zones, props and characters; Search found compares the last search.
        assert!([TriggerOwner::Zone, TriggerOwner::Prop, TriggerOwner::Character].iter().all(|o| o.allows(&TriggerOn::Search)) && !TriggerOwner::Map.allows(&TriggerOn::Search));
        assert!(TriggerOn::Search.matches(&GameEvent::Search) && !TriggerOn::Enter.matches(&GameEvent::Search));
        let mut w = WorldState::default();
        let found = |w: &WorldState| Condition::new(Cond::SearchRoll { dc: 15 }).eval(w, &mut |_| false);
        assert!(!found(&w), "no search yet");
        w.person.last_search = Some(15);
        assert!(found(&w));
        w.person.last_search = Some(14);
        assert!(!found(&w));
        w.person.training.sight = crate::srd::check::Sight::Dark;
        let r = w.roll_check("perception").unwrap();
        assert_eq!((r.total, r.success), (0, None), "searching in the dark finds nothing");
        assert_eq!(TriggerOwner::Map.replacement(&TriggerOn::Enter), TriggerOn::MapEnter);
        assert_eq!(TriggerOwner::Zone.replacement(&TriggerOn::MapEnter), TriggerOn::Enter);
    }

    #[test]
    fn example_project_has_no_useless_triggers() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).unwrap();
        assert_eq!(useless_triggers(&project), Vec::<String>::new());
    }

    #[test]
    fn trigger_matching() {
        let any = TriggerOn::UseItem { item: String::new() };
        let key = TriggerOn::UseItem { item: "key".into() };
        let ev = GameEvent::UseItem { item: "key".into() };
        assert!(any.matches(&ev) && key.matches(&ev));
        assert!(!key.matches(&GameEvent::UseItem { item: "potion".into() }));
        assert!(!TriggerOn::Interact.matches(&GameEvent::Enter));
        let c = TriggerOn::Custom { name: "boom".into() };
        assert!(c.matches(&GameEvent::Custom { name: "boom".into() }));
    }

    #[test]
    fn hp_below_fires_on_crossing() {
        let t = TriggerOn::HpBelow { percent: 50 };
        assert!(t.matches(&GameEvent::HpBelow { from: 0.6, to: 0.4 }));
        assert!(t.matches(&GameEvent::HpBelow { from: 0.5, to: 0.3 }));
        assert!(!t.matches(&GameEvent::HpBelow { from: 0.4, to: 0.2 }), "already below");
        assert!(!t.matches(&GameEvent::HpBelow { from: 0.9, to: 0.6 }), "not there yet");
        assert!(TriggerOwner::Character.allows(&t));
        assert!(!TriggerOwner::Prop.allows(&t));
    }

    #[test]
    fn hour_fires_when_the_clock_passes_it() {
        let noon = TriggerOn::Hour { hour: 12.0 };
        assert!(noon.matches(&GameEvent::Hour { from: 11.95, to: 12.01 }));
        assert!(noon.matches(&GameEvent::Hour { from: 11.5, to: 12.0 }), "reaching it exactly");
        assert!(!noon.matches(&GameEvent::Hour { from: 12.0, to: 12.2 }), "already past");
        assert!(!noon.matches(&GameEvent::Hour { from: 9.0, to: 11.9 }));
        // Over midnight (sleeping from 22:00 to 7:00).
        let dawn = TriggerOn::Hour { hour: 5.5 };
        assert!(dawn.matches(&GameEvent::Hour { from: 22.0, to: 7.0 }));
        assert!(!noon.matches(&GameEvent::Hour { from: 22.0, to: 7.0 }));
        assert!(TriggerOn::Hour { hour: 23.5 }.matches(&GameEvent::Hour { from: 22.0, to: 7.0 }));
        assert!(TriggerOwner::Map.allows(&noon));
        // (A character's own too since 0.35: a lycanthrope at dusk.)
        assert!(!TriggerOwner::Zone.allows(&noon) && TriggerOwner::Character.allows(&noon) && TriggerOwner::Character.allows(&TriggerOn::MapEnter));
    }

    #[test]
    fn conditions() {
        let mut w = WorldState::default();
        w.set_flag("door_open", true);
        w.set_var("gold", 5);
        w.give_item("key", 2);
        let mut no_script = |_: &str| panic!("not called");
        let met = |c: &[Condition], w: &WorldState, s: &mut dyn FnMut(&str) -> bool| all_met(c, w, s);
        assert!(met(&[Condition::new(Cond::Flag { name: "door_open".into() })], &w, &mut no_script));
        assert!(met(
            &[Condition { cond: Cond::Flag { name: "nope".into() }, negate: true }],
            &w,
            &mut no_script
        ));
        assert!(met(
            &[Condition::new(Cond::Var { name: "gold".into(), op: CmpOp::Ge, value: 5 })],
            &w,
            &mut no_script
        ));
        assert!(!met(
            &[Condition::new(Cond::HasItem { item: "key".into(), count: 3 })],
            &w,
            &mut no_script
        ));
        let mut yes = |f: &str| f == "ok";
        assert!(met(&[Condition::new(Cond::Script { function: "ok".into() })], &w, &mut yes));
        // A fresh world (and an old save) is level 1.
        let level = |op, value| Condition::new(Cond::Level { op, value });
        assert!(met(&[level(CmpOp::Eq, 1)], &w, &mut no_script));
        w.hero.level = 3;
        assert!(met(&[level(CmpOp::Ge, 3)], &w, &mut no_script));
        assert!(!met(&[level(CmpOp::Lt, 3)], &w, &mut no_script));
        let poisoned = [Condition::new(Cond::HasEffect { kind: crate::srd::Condition::Poisoned })];
        let any = [Condition::new(Cond::HasEffect { kind: crate::srd::Condition::Any })];
        assert!(!met(&poisoned, &w, &mut no_script) && !met(&any, &w, &mut no_script));
        crate::srd::conditions::apply(&mut w.hero.effects, &crate::srd::ConditionSpec::new(crate::srd::Condition::Poisoned, 3.0));
        assert!(met(&poisoned, &w, &mut no_script) && met(&any, &w, &mut no_script));
        let slimes = |count| [Condition::new(Cond::Defeated { character: "slime".into(), op: CmpOp::Ge, count })];
        assert!(met(&slimes(0), &w, &mut no_script) && !met(&slimes(1), &w, &mut no_script));
        w.story.bestiary.insert("slime".into(), 3);
        assert!(met(&slimes(3), &w, &mut no_script) && !met(&slimes(4), &w, &mut no_script));
    }

    #[test]
    fn triggers_serialize_to_ron() {
        let t = Trigger {
            on: TriggerOn::Interact,
            conditions: vec![Condition::new(Cond::HasItem { item: "key".into(), count: 1 })],
            actions: vec![Action::Dialog { speaker: "Bob".into(), text: "Hi".into() }],
            once: true,
        };
        let s = ron::to_string(&t).unwrap();
        let back: Trigger = ron::from_str(&s).unwrap();
        assert_eq!(back, t);
    }
}
