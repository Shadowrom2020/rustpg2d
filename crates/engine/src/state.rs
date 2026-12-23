//! Persistent game state: flags, variables, inventory and per-map entity changes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::entity::Facing;
use crate::defs::EquipSlot;
use crate::inventory::{Inventory, ItemStack};

/// Items worn / held by a character (the player's are not part of the inventory grid).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Equipment {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clothing: Option<ItemStack>,
    pub head: Option<ItemStack>,
    pub body: Option<ItemStack>,
    pub weapon: Option<ItemStack>,
    /// Left hand: shield or light.
    pub offhand: Option<ItemStack>,
    /// A tool (fishing rod, …), held while it is used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<ItemStack>,
    /// A backpack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<ItemStack>,
    /// Worn magic items: an amulet, a cloak, a belt, boots, gloves or bracers, two rings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neck: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloak: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub belt: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feet: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hands: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring: Option<ItemStack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ring2: Option<ItemStack>,
    /// A stack of ammunition: what ranged weapons shoot first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ammo: Option<ItemStack>,
}

impl Equipment {
    pub fn get(&self, slot: EquipSlot) -> Option<&ItemStack> {
        match slot {
            EquipSlot::Clothing => self.clothing.as_ref(),
            EquipSlot::Head => self.head.as_ref(),
            EquipSlot::Body => self.body.as_ref(),
            EquipSlot::Weapon => self.weapon.as_ref(),
            EquipSlot::Offhand => self.offhand.as_ref(),
            EquipSlot::Tool => self.tool.as_ref(),
            EquipSlot::Back => self.back.as_ref(),
            EquipSlot::Neck => self.neck.as_ref(),
            EquipSlot::Cloak => self.cloak.as_ref(),
            EquipSlot::Belt => self.belt.as_ref(),
            EquipSlot::Feet => self.feet.as_ref(),
            EquipSlot::Hands => self.hands.as_ref(),
            EquipSlot::Ring => self.ring.as_ref(),
            EquipSlot::Ring2 => self.ring2.as_ref(),
            EquipSlot::Ammo => self.ammo.as_ref(),
        }
    }
    pub fn slot_mut(&mut self, slot: EquipSlot) -> &mut Option<ItemStack> {
        match slot {
            EquipSlot::Clothing => &mut self.clothing,
            EquipSlot::Head => &mut self.head,
            EquipSlot::Body => &mut self.body,
            EquipSlot::Weapon => &mut self.weapon,
            EquipSlot::Offhand => &mut self.offhand,
            EquipSlot::Tool => &mut self.tool,
            EquipSlot::Back => &mut self.back,
            EquipSlot::Neck => &mut self.neck,
            EquipSlot::Cloak => &mut self.cloak,
            EquipSlot::Belt => &mut self.belt,
            EquipSlot::Feet => &mut self.feet,
            EquipSlot::Hands => &mut self.hands,
            EquipSlot::Ring => &mut self.ring,
            EquipSlot::Ring2 => &mut self.ring2,
            EquipSlot::Ammo => &mut self.ammo,
        }
    }
    pub fn item(&self, slot: EquipSlot) -> Option<&str> {
        self.get(slot).map(|s| s.item.as_str())
    }
    pub fn is_empty(&self) -> bool {
        EquipSlot::ALL.iter().all(|s| self.get(*s).is_none())
    }
    /// Every equipped stack.
    pub fn stacks_mut(&mut self) -> impl Iterator<Item = &mut ItemStack> {
        [
            &mut self.clothing,
            &mut self.head,
            &mut self.body,
            &mut self.weapon,
            &mut self.offhand,
            &mut self.tool,
            &mut self.back,
            &mut self.neck,
            &mut self.cloak,
            &mut self.belt,
            &mut self.feet,
            &mut self.hands,
            &mut self.ring,
            &mut self.ring2,
            &mut self.ammo,
        ]
        .into_iter()
        .filter_map(|s| s.as_mut())
    }
    pub fn stacks(&self) -> impl Iterator<Item = &ItemStack> {
        EquipSlot::ALL.into_iter().filter_map(|s| self.get(s))
    }
    pub fn count(&self, item: &str) -> u32 {
        EquipSlot::ALL.iter().filter_map(|s| self.get(*s)).filter(|s| s.item == item).map(|s| s.count).sum()
    }
}

/// Runtime changes to a placed entity, persisted across map changes and saves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EntityState {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub facing: Facing,
    /// Remaining stack size of a partly picked-up item.
    #[serde(default)]
    pub count: Option<u32>,
    /// Its lock has been opened.
    #[serde(default)]
    pub unlocked: bool,
    /// Current state of a prop (None: the one it was placed in).
    #[serde(default)]
    pub state: Option<String>,
    /// Where a patrolling character is on its route.
    #[serde(default)]
    pub patrol: Option<PatrolState>,
    /// A character with a schedule stopped following it (Schedule action / script).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub schedule_off: bool,
    /// When its prop state last changed (`WorldState::total_hours`; regrowing states).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<f64>,
    /// What grows on a farm plot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planted: Option<Planted>,
    /// The faction a *Set faction* action gave the character (None = its own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<String>,
    /// A prop with object statistics: its hit points when damaged (None = whole).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<i32>,
    /// The prop a character carries in both hands (`Action::Carry`; "" = none; None = as placed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<String>,
    /// A character at the bottom of a chasm it fell into (since 0.43): the tile of the rim it fell
    /// from, where it climbs out to. None = on its feet as anyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_chasm: Option<(i32, i32)>,
}

/// A seed planted on a farm plot (`EntityState::planted`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Planted {
    /// The seed item (its `crop`).
    pub seed: String,
    /// When it was planted (`WorldState::total_hours`).
    pub at: f64,
    /// Extra growing hours from rain.
    #[serde(default)]
    pub bonus: f64,
}

/// Progress of a patrolling character (saved, so a loaded game continues the route).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PatrolState {
    /// Waypoint it is heading for.
    pub index: u32,
    /// Walking the route backwards (back-and-forth routes).
    #[serde(default)]
    pub back: bool,
    /// Stopped by an action / script.
    #[serde(default)]
    pub stopped: bool,
    /// A route given by an action / script instead of the placed character's own.
    #[serde(default)]
    pub route: Option<crate::entity::PatrolRoute>,
}

/// The save game layout this version writes (`WorldState::version`): 3 since 0.41.0. A save of
/// an older layout (or none) is refused with `project::MADE_BEFORE_041`; every field a save of
/// this layout lacks has a default.
pub const SAVE_VERSION: u32 = 3;

/// What a roll rolled again by Heroic Inspiration says beside its label in the roll log ("Athletics (heroic inspiration)").
pub const HEROIC_REROLL: &str = "heroic inspiration";

fn save_version<S: serde::Serializer>(_: &u32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u32(SAVE_VERSION)
}

/// What a save keeps of a spawner or encounter zone of the map it was made on (`runtime/spawner.rs`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SpawnerLeft {
    /// The definitions of those still standing.
    pub alive: Vec<String>,
    /// The minutes of the game's clock until each of the others comes back (`Respawn::After`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub timers: Vec<f32>,
}

/// The hero in a beast's shape (Wild Shape, Polymorph): the beast's stat block (AC, speeds,
/// attacks, size, senses; STR, DEX and CON, all six scores with Polymorph; Polymorph's hit points
/// too) stands in for the hero's until it ends. In Wild Shape the hero keeps their own hit points
/// (`own_hp`) and gains temporary ones (SRD 5.2.1).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct HeroShape {
    /// The beast's character definition.
    pub form: String,
    /// What gave it: a spell's source (`polymorph@player`), a class action (`wild-shape`).
    pub source: String,
    /// The beast's maximum hit points.
    pub max_hp: i32,
    /// The hero's own hit points and ability scores, back when the shape ends.
    pub hero_hp: i32,
    pub abilities: crate::srd::Abilities,
    /// Seconds left (0 = until it ends otherwise: concentration, 0 hit points).
    pub seconds: f32,
    /// The hero keeps their own hit points in the shape (Wild Shape by SRD 5.2.1: temporary hit
    /// points instead of the beast's); `max_hp` / `hero_hp` are then unused.
    pub own_hp: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorldState {
    /// [`SAVE_VERSION`] of the program that wrote the save (0: none written, a save of before
    /// 0.12); written as the current one.
    #[serde(default, serialize_with = "save_version")]
    pub version: u32,
    pub flags: BTreeSet<String>,
    pub vars: BTreeMap<String, i64>,
    pub inventory: Inventory,
    /// map name -> entity uid -> state
    pub entities: BTreeMap<String, BTreeMap<u32, EntityState>>,
    /// Keys of `once` triggers that already fired.
    pub fired: BTreeSet<String>,
    pub current_map: String,
    pub player_pos: (f32, f32),
    pub player_facing: Facing,
    /// `None` until the game starts (then set to the player's max HP).
    #[serde(default)]
    pub player_hp: Option<i32>,
    /// The hero's temporary hit points (SRD 5.2.1): lost before hit points, not added together
    /// (the higher counts), gone after a long rest.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub temp_hp: i32,
    #[serde(default)]
    pub equipment: Equipment,
    /// Seconds since the Unix epoch when this was saved.
    #[serde(default)]
    pub saved_at: u64,
    /// Total play time in seconds.
    #[serde(default)]
    pub play_time: f64,
    /// Time of day in hours (0..24), advanced while playing.
    #[serde(default = "crate::project::default_start_hour")]
    pub hour: f32,
    /// Days passed since the game began (the clock wrapping past midnight, sleeping).
    #[serde(default)]
    pub day: u32,
    /// map -> spawner zone uid -> characters defeated for good (`Respawn::Never`).
    #[serde(default)]
    pub spawner_kills: BTreeMap<String, BTreeMap<u32, u32>>,
    /// spawner or encounter zone uid of the map the game was saved on -> who of its group was left: loading resumes
    /// there, it isn't an entering that brings the group back.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spawners_here: BTreeMap<u32, SpawnerLeft>,
    /// map -> spawner zones switched off by name ("" = all of the map's spawners).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spawners_off: BTreeMap<String, std::collections::BTreeSet<String>>,
    /// map -> entity uid -> contents of containers that have been opened.
    #[serde(default)]
    pub containers: BTreeMap<String, BTreeMap<u32, Inventory>>,
    /// map -> entity uid -> current stock of merchants the player traded with.
    #[serde(default)]
    pub shops: BTreeMap<String, BTreeMap<u32, Vec<crate::defs::ShopEntry>>>,
    /// quest id -> progress (started quests only).
    #[serde(default)]
    pub quests: BTreeMap<String, crate::quest::QuestProgress>,
    /// The player character's name and sex, chosen in the character creator.
    #[serde(default)]
    pub player_name: String,
    #[serde(default)]
    pub player_sex: Sex,
    /// The player's race (`races::RaceDef`; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_race: String,
    /// The race of the player's subrace (`dwarf` for a hill dwarf; "" = none): *Player race*
    /// conditions match it too.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_race_parent: String,
    /// The hero's background (`backgrounds::BackgroundDef`; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_background: String,
    /// The hero's alignment (0.42: the creator's step, the action *Set alignment*,
    /// `set_alignment()`); unaligned = none chosen.
    #[serde(default, skip_serializing_if = "crate::alignment::Alignment::is_unaligned")]
    pub alignment: crate::alignment::Alignment,
    /// The god the hero worships (`gods::GodDef`, 0.42; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub god: String,
    /// Languages the hero speaks (`common`, `dwarvish`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub languages: BTreeSet<String>,
    /// Damage types the hero resists (`poison`, `fire`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub resistances: BTreeSet<String>,
    /// The creator's racial choices: choice id -> the picked options (`draconic-ancestry` ->
    /// `["draconic-ancestry-red"]`, the high elf's cantrip, the background's languages).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, Vec<String>>,
    /// The prop the player carries in both hands ("" = none; `Action::Carry`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_carrying: String,
    /// The player's standing with factions that changed (others start from the attitude table).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub standing: BTreeMap<String, i32>,
    /// The faction the player joined (*Set faction* on "player"); "" = their race's, else the
    /// player character's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_faction: String,
    /// map -> items the player dropped there (they stay until picked up again).
    #[serde(default)]
    pub dropped: BTreeMap<String, Vec<DroppedItem>>,
    /// Counter for the uids of dropped items (see [`DROPPED_UID_BASE`]).
    #[serde(default)]
    pub next_drop: u32,
    /// map -> the corpses lying there (what each holds is in `containers` under its uid). A
    /// corpse goes when the hero leaves its map or its time is up, and what it still holds then
    /// lies on the ground (`dropped`, as left-behind loot).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub corpses: BTreeMap<String, Vec<Corpse>>,
    /// The party members who died (0.44), in the order they died: no members any more (the party's size, the
    /// experience, the lead), but who they were is kept, for the magic that brings them back, with or without their body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dead: Vec<DeadMember>,
    /// Characters waiting for the party away from where they are placed (0.44): sent by a script (`wait_at`), or a
    /// member of the player's own who left the party where it stood. Each stands there (its schedule off) until it
    /// joins again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
    /// The party members the player made on the step *Your party* (0.44): each a character definition of the
    /// game's own, placed nowhere (its key is `@own:N`, [`OWN_MAP`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_members: Vec<OwnMember>,
    /// `wait_at(target, map, spawn)` of scripts: the game sends the character there once the script is done; not saved.
    #[serde(skip)]
    pub wait_asks: Vec<WaitAsk>,
    /// Seconds of play as the short limits of revival magic count them (Revivify's minute, 0.44): the real seconds
    /// played outside fights, six a round in one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub play_clock: f64,
    /// `revive(name, hp)` of scripts: the dead members' names and hit points (0 = all) the game brings back once the
    /// script is done; not saved.
    #[serde(skip)]
    pub revive_asks: Vec<(String, i32)>,
    /// The places of world maps discovered in play, by world map (places known from the start
    /// aren't listed).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub known_places: BTreeMap<String, BTreeSet<String>>,
    /// Where the party is on a world map: the place it last travelled to, or left a map by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_place: Option<crate::worldmaps::WorldPlace>,
    /// The places spells marked (`SpellPart::Travel` with `mark`: Word of Recall's sanctuary), by spell id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marked_places: BTreeMap<String, MarkedPlace>,
    /// The journey under way on a world map (a game saved in the middle of one goes on with it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journey: Option<crate::worldmaps::Journey>,
    /// The vehicles the party owns and where each lies (0.38).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vehicles: Vec<crate::vehicles::OwnedVehicle>,
    /// The last day whose upkeep of waiting vehicles was settled (the rules' *Upkeep of vehicles*).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upkeep_day: Option<u32>,
    /// What the party paid for its vehicles' upkeep so far, in copper pieces.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub upkeep_paid: u32,
    /// Maps the player owns (`set_home`): furniture can be placed there.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub homes: BTreeSet<String>,
    /// map -> furniture the player placed there (a prop each, see [`FURNITURE_UID_BASE`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub furniture: BTreeMap<String, Vec<PlacedFurniture>>,
    /// Counter for the uids of placed furniture.
    #[serde(default)]
    pub next_furniture: u32,
    /// The hero's ability scores (SRD 5.2.1), STR to CHA.
    #[serde(default)]
    pub abilities: crate::srd::Abilities,
    /// What the hero is proficient in: skills (`stealth`), tools (`thieves-tools`), saving throws
    /// (`save:dex`); see [`crate::srd::abilities::proficiency_id`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub proficiencies: BTreeSet<String>,
    /// The roll log: the last [`crate::srd::check::LOG_LEN`] rolls, newest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<crate::srd::RollRecord>,
    /// The last check or saving throw (*Check passed*); not saved.
    #[serde(skip)]
    pub last_check: Option<crate::srd::RollRecord>,
    /// Rolls made so far in this session (the game shows the new ones); not saved.
    #[serde(skip)]
    pub roll_count: u64,
    /// Learned spells.
    #[serde(default)]
    pub spells: BTreeSet<String>,
    /// Fog of war: explored tiles per map (only maps with fog of war).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub explored: BTreeMap<String, crate::fog::Explored>,
    /// The look chosen in the character creator (figure and colours).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_appearance: Option<crate::defs::Appearance>,
    /// NPCs whose equipment or carried items changed (scripts, actions): map -> uid -> items.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub npc_items: BTreeMap<String, BTreeMap<u32, NpcItems>>,
    /// The player definition's clothing was put on (saves from before clothing get it once).
    #[serde(default)]
    pub dressed: bool,
    /// Experience points gained in total (experience and levels).
    #[serde(default)]
    pub xp: u64,
    /// The player's level; 0 in old saves and fresh worlds means 1 (see [`WorldState::player_level`]).
    #[serde(default)]
    pub level: u32,
    /// The hit points each level up gave (the hit die's roll; level 2 first; a missing entry =
    /// the die's average): `progression::max_hp` adds CON to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hp_rolls: Vec<i32>,
    /// What the game's creator set for the hero in the player character's stat block (a new
    /// game without the character creator) that the hero's rules don't derive (empty = nothing).
    #[serde(default, skip_serializing_if = "HeroOwn::is_empty")]
    pub hero_own: HeroOwn,
    /// Hit dice left to spend on short rests (None = all of them: the level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_dice: Option<u32>,
    /// The hit dice spent since the last long rest by their sides (a hero of classes with
    /// different hit dice spends them apart: d10 -> 2); empty for a hero of one class.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_spent: BTreeMap<u32, u32>,
    /// The hero holds Heroic Inspiration (SRD 5.2.1: one at a time; spent to reroll a failed d20 test).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heroic_inspiration: bool,
    /// Heroic Inspiration is to be spent on the hero's next failed d20 test (always so with the option *Auto*; with
    /// *Keep it* only once the player armed it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inspiration_armed: bool,
    /// Heroic Inspiration was just spent (the game says so and clears it); not saved.
    #[serde(skip)]
    pub inspiration_spent: bool,
    /// Heroic Inspiration was just given (the game says so and clears it); not saved.
    #[serde(skip)]
    pub inspiration_given: bool,
    /// The hero's class (its subclass and choices; `None` = none: a d10 hit die, no features):
    /// the first one, which has every level the classes taken later (`more_classes`) don't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The classes the hero took later (multiclassing, SRD 5.2.1), in the order taken, each with
    /// its level (`HeroClass::level`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_classes: Vec<crate::classes::HeroClass>,
    /// The class the hero's last level went to ("" = the first): the level-up window offers it
    /// first.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub levelled_class: String,
    /// Feats given to the hero outside its class's choices (`give_feat`), with what was chosen
    /// with them; the feats of its level-ups are in `class` (`feat:<id>` picks).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feats: Vec<crate::feats::TakenFeat>,
    /// Level-ups waiting for their choices (the level-up window): "player" or a companion's uid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levelups: Vec<PendingLevel>,
    /// Uses of the hero's class resources spent since their rest (resource id -> uses: rages,
    /// ki, Lay on Hands' hit points; `relentless-rage` counts Relentless Rage's saves).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spent: BTreeMap<String, i32>,
    /// Spells prepared for the day (prepared casters and wizards; `spells` are the known ones,
    /// cantrips and a wizard's spellbook).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
    /// The changes of prepared spells the hero may still make (a spell taken off the list):
    /// renewed by a long rest or a level gained as the class allows (SRD 5.2.1).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub prepare_swaps: u32,
    /// The kinds of weapons the hero chose for Weapon Mastery (SRD 5.2.1; a kind is an item's SRD
    /// name, `longsword`, else its id); places not chosen follow the weapons in hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masteries: Vec<String>,
    /// The changes of those choices the hero may still make (a kind given up): renewed by a long rest.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub mastery_changes: u32,
    /// Tactical Master: the property the hero's attacks use instead of their weapon's mastery
    /// (Push, Sap or Slow; `None` = the weapon's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tactical_mastery: Option<crate::defs::Mastery>,
    /// Spell slots spent since their rest, by slot level (index 0 = level 1).
    #[serde(default, skip_serializing_if = "slots_unspent")]
    pub slots_spent: [u32; 9],
    /// Pact Magic slots spent since a rest, when the hero also has the Spellcasting feature of
    /// another class (its slots are then apart from `slots_spent` and come back after a short rest).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub pact_spent: u32,
    /// The spell the hero concentrates on: (its effects' source `spell@player`, seconds left).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration: Option<(String, f32)>,
    /// The beast shape the hero is in (Wild Shape, Polymorph), `None` in their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<HeroShape>,
    /// The magic items the hero is attuned to (item ids, at most three).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attuned: Vec<String>,
    /// The characters knocked out in fights instead of killed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knocked_out: Vec<KnockedOut>,
    /// The hero lies at the bottom of a chasm on this map (since 0.43): the tile of the rim they
    /// fell from, where they climb out to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_chasm: Option<(i32, i32)>,
    /// The hero's own ability scores while items or buffs raise `abilities` (a Belt of Giant
    /// Strength); None = `abilities` are their own. Change scores through
    /// [`WorldState::base_abilities_mut`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability_base: Option<crate::srd::Abilities>,
    /// The last dawn the charged items regained charges at (days since the start, from 6:00).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_dawn: Option<i64>,
    /// The total of the hero's last search (the action bar's Search; not saved).
    #[serde(skip)]
    pub last_search: Option<i64>,
    /// When the hero's last long rest ended (game hours since the start): one long rest in 24
    /// hours gives its benefits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_long_rest: Option<f64>,
    /// What the class adds to checks (computed from the class; not saved).
    #[serde(skip)]
    pub training: crate::srd::check::Training,
    /// The traps' states (found, disarmed, sprung) by `map/uid` of their zone or prop.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub traps: BTreeMap<String, crate::srd::traps::TrapState>,
    /// The poison on the hero's weapon or ammunition (one dose; Basic Poison on ammunition: three).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coating: Option<crate::srd::poisons::Coating>,
    /// The magical contagions the hero caught (incubating or sick; the field keeps the older word).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diseases: Vec<crate::diseases::ActiveDisease>,
    /// Contagions the hero can't catch again until then (id: game hours; Cackle Fever's year).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub immune_until: BTreeMap<String, f64>,
    /// Food, water and the march of the day (the survival rules; untouched while they are off).
    #[serde(default, skip_serializing_if = "is_default_survival")]
    pub survival: crate::srd::survival::Survival,
    /// The project's coins: (item id, worth in cp), the most valuable first (set by the game from
    /// the definitions; not saved). Money is what these add up to.
    #[serde(skip)]
    pub coins: Vec<(String, u32)>,
    /// The hero's purse in copper pieces (shown on the character sheet). Coins reaching the bag
    /// are added to it ([`WorldState::bank_coins`]); until 0.32 the coins were bag items.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub money: u32,
    /// The hero's conditions (poisoned, prone, exhaustion…) and ongoing damage or healing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::srd::ActiveCondition>,
    /// Bestiary: character definition id -> how many the player has defeated.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bestiary: BTreeMap<String, u32>,
    /// The last dialog lines (oldest first, at most [`DIALOG_LOG_MAX`]) for the journal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dialog_log: Vec<LogLine>,
    /// Weather set by actions / scripts, by map name (overrides the map's own weather).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weather: BTreeMap<String, crate::map::Weather>,
    /// The wind set by actions / scripts, by map name (overrides the map's own wind; 0.42).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wind: BTreeMap<String, crate::map::Wind>,
    /// The insides of buildings (maps lit *Indoors*) as the hero last saw them, by map name:
    /// whether a light burned in them (a lamp, a candle, a hearth: a prop with a light in its
    /// state). A building whose door leads to one that was left dark keeps its windows dark at
    /// night; one not in here glows by the hour.
    /// (Since the windows follow the clock too: a lamp whose state follows the clock counts in
    /// [`WorldState::lit_hours`], not here.)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lit_inside: BTreeMap<String, bool>,
    /// The insides of [`WorldState::lit_inside`] with lamps whose state follows the clock, by map
    /// name: the hours ([from, to), as a prop state's) when one of them burns, so a house's windows
    /// outside follow them through the night without the hero going in again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lit_hours: BTreeMap<String, Vec<[f32; 2]>>,
    /// The maps the ways out of each inside of [`WorldState::lit_inside`] lead to (its portals and
    /// transitions), by map name, as the hero last saw them: a building's floors (its upper floors,
    /// its cellar) are the insides its door's map leads to, and its windows glow while a light burns
    /// on any of them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inside_ways: BTreeMap<String, BTreeSet<String>>,
    /// Characters following the player, in the order they joined.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<Companion>,
    /// The number the next member who joins is given ([`Companion::number`], 0.45).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub next_member: u32,
    /// The party member who leads outside fights (0.44): its key `map:uid` (where it is placed, as
    /// [`WorldState::member_key`] writes it); "" = the hero. A member who leaves the party, dies or goes down hands
    /// the lead back to the hero.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub leader: String,
    /// The party's formation (0.44): the one it walks in and the player's two own ones (`formation.rs`).
    #[serde(default, skip_serializing_if = "crate::formation::PartyFormation::is_default")]
    pub formation: crate::formation::PartyFormation,
    /// The leader's name, stat block and conditions for the checks made for the party ([`WorldState::lead_check`]):
    /// set by the game every frame outside fights while a member who leads is on the map, else `None` (the hero's
    /// own); not saved.
    #[serde(skip)]
    pub leading: Option<Leading>,
    /// A script asked to walk one of the party alone (`walk_alone(name)`: "player" = the hero) or the whole party
    /// again (`walk_together()`: ""): the game takes it in its next frame (`runtime/walking.rs`); not saved.
    #[serde(skip)]
    pub walk_request: Option<String>,
    /// The name of the party member who set the running event off, as players read it (`{speaker}`, 0.44): the game
    /// sets it for each action it runs; "" = the hero (or nobody in particular). Not saved.
    #[serde(skip)]
    pub speaker: String,
    /// That member's sex (`{speaker:sir|madam}`); None = the hero's. Not saved.
    #[serde(skip)]
    pub speaker_sex: Option<Sex>,
    /// Text variables (*Input text*, `set_text`): shown by `{name}` placeholders like number
    /// variables (a text variable wins over a number variable of the same name).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, String>,
    /// Running timers (*Start timer*), by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timers: BTreeMap<String, crate::timers::Timer>,
    /// *Tint screen* and *Fade out*: colours over the whole screen.
    #[serde(default, skip_serializing_if = "crate::screen_fx::ScreenFx::is_empty")]
    pub screen: crate::screen_fx::ScreenFx,
    /// Pictures of *Show picture* by layer (1 to 100), moves in progress included.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<u32, crate::pictures::Picture>,
    /// HUD elements scripts set (`hud_text`, `hud_image`, `hud_bar`), by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hud: BTreeMap<String, crate::script_ui::HudElement>,
    /// A window a script asked to open or close (`window_open`); the game takes it after the
    /// call. Not saved.
    #[serde(skip)]
    pub window_request: Option<crate::script_ui::WindowRequest>,
    /// Spells characters learned, by where they are placed ("map/uid"): companions cast them.
    /// Kept when a companion is dismissed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub npc_spells: BTreeMap<String, Vec<String>>,
}

/// The party member who leads, as the checks made for the party need it (`WorldState::leading`).
#[derive(Clone, Debug, Default)]
pub struct Leading {
    /// The name the roll log says ("Dagny: Persuasion").
    pub name: String,
    /// Its scores, proficiencies and level.
    pub block: crate::srd::StatBlock,
    /// Its conditions (poisoned, frightened…: disadvantage, as on the hero's checks).
    pub effects: Vec<crate::srd::ActiveCondition>,
}

/// A placed character that follows the player from map to map. Its look, items and triggers
/// come from where it is placed (`map`, `uid`); dismissed, it goes back there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Companion {
    pub map: String,
    pub uid: u32,
    /// Its name (scripts address it by name on every map).
    #[serde(default)]
    pub name: String,
    /// Its HP (None = full).
    #[serde(default)]
    pub hp: Option<i32>,
    /// Knocked down: where it lies on the current map (world pixels); None = on its feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down: Option<[f32; 2]>,
    /// How it fights (the player's order).
    #[serde(default, skip_serializing_if = "Order::is_attack")]
    pub order: Order,
    /// Told to stay: where it waits on the current map (world pixels); None = follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<[f32; 2]>,
    /// A party member with a class: its class (choices), experience, level and HP rolls (as the
    /// hero's; `None` = its definition's class at its level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The classes it took later (multiclassing), each with its level, as the hero's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_classes: Vec<crate::classes::HeroClass>,
    /// The class its last level went to ("" = the first), as the hero's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub levelled_class: String,
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub xp: u64,
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hp_rolls: Vec<i32>,
    /// Uses of its class resources spent since their rest (as the hero's `spent`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spent: BTreeMap<String, i32>,
    /// Its spells as the hero's: known (cantrips, spellbook), prepared, slots spent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
    #[serde(default, skip_serializing_if = "slots_unspent")]
    pub slots_spent: [u32; 9],
    /// Pact Magic slots spent (with the Spellcasting feature of another class too), as the hero's.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub pact_spent: u32,
    /// The magic items it is attuned to (item ids, at most three).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attuned: Vec<String>,
    /// Stable at 0 HP after a fight: it gets up on 1 HP at this game hour (SRD 5.2.1: after 1d4 hours).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_at: Option<f64>,
    /// In a beast's shape by its Wild Shape (0.44), as the hero's `WorldState::shape`: the same party member (its
    /// place, bag, gear and turns) played with the beast's stat block; `abilities` are its own INT, WIS and CHA kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<HeroShape>,
    /// It holds Heroic Inspiration (SRD 5.2.1, as the hero's `WorldState::heroic_inspiration`; a human's at a long
    /// rest), and the player armed it (the option *Keep it*; with *Auto* it is spent by itself).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inspiration: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inspiration_armed: bool,
    /// Tactical Master: the property its attacks use instead of their weapon's mastery (Push, Sap or Slow), as the
    /// hero's `WorldState::tactical_mastery`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tactical_mastery: Option<crate::defs::Mastery>,
    /// The hit dice it spent since its last long rest, by their sides (d10 -> 2), as the hero's `hit_dice_spent`
    /// (0.44): short rests spend them, a long rest gives them all back.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_spent: BTreeMap<u32, u32>,
    /// Its temporary hit points (SRD 5.2.1, as the hero's `WorldState::temp_hp`): lost before hit points, gone after a
    /// long rest.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub temp_hp: i32,
    /// Its conditions (poisoned, exhaustion…) and ongoing damage or healing, as the hero's `WorldState::effects`,
    /// carried from map to map and saved (0.44; before, a map change or a loaded game ended them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::srd::ActiveCondition>,
    /// The poison on its weapon or ammunition, as the hero's `WorldState::coating`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coating: Option<crate::srd::poisons::Coating>,
    /// Its own food and water of the day and its march (the survival rules, as the hero's `WorldState::survival`).
    #[serde(default, skip_serializing_if = "is_default_survival")]
    pub survival: crate::srd::survival::Survival,
    /// The magical contagions it caught (incubating or sick), as the hero's `WorldState::diseases` (0.44).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diseases: Vec<crate::diseases::ActiveDisease>,
    /// Contagions it can't catch again until then (id: game hours), as the hero's `WorldState::immune_until`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub immune_until: BTreeMap<String, f64>,
    /// Its own number (0.45), given as it joins and to nobody else after it: the game knows it by it on every map, in the
    /// party and brought back from the dead. None: not given yet (a save from before; [`WorldState::number_members`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// The spell it concentrates on (its effects' source `spell@uid`) and the seconds left, as the hero's
    /// `WorldState::concentration` (0.45; before, loading ended it while the spell went on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration: Option<(String, f32)>,
}

/// The hero's own numbers from the player character's stat block, kept with the game (a new game
/// without the character creator: `Game::begin_as_player_definition`). The rest of the hero
/// follows the SRD as for any hero: these are added to what the race, class, level and gear give.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct HeroOwn {
    /// Added to the maximum hit points the hit die, level and CON give: the stat block's hit
    /// points at the start minus what the rules gave then, so later levels add to the set value.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub max_hp: i32,
    /// The walking speed in feet instead of the race's (0 = the race's).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub walk_ft: u32,
    /// Darkvision in feet (the best of this, the race's and items').
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub darkvision_ft: u32,
    /// Special senses as a stat block writes them ("blindsight 10 ft., tremorsense 30 ft.").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub senses: String,
    /// Damage resistances, immunities and vulnerabilities as a stat block writes them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub immunities: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vulnerabilities: Vec<String>,
    /// Conditions the hero can't get (`poisoned`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub condition_immunities: Vec<String>,
}

impl HeroOwn {
    pub fn is_empty(&self) -> bool {
        *self == HeroOwn::default()
    }
}

fn slots_unspent(s: &[u32; 9]) -> bool {
    s.iter().all(|n| *n == 0)
}

fn is_default_survival(s: &crate::srd::survival::Survival) -> bool {
    *s == crate::srd::survival::Survival::default()
}

/// A level-up whose choices wait for the level-up window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PendingLevel {
    /// "player", or a companion's uid (its `Companion::uid`).
    pub who: String,
    /// The character level reached.
    pub level: u32,
    /// The class the level went to (multiclassing: the window can give it to another); "" = the
    /// first class.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// The choices the character's definition already made (feature ids; `cantrips` and `spells`
    /// for its spells): the window leaves their rows out and asks only for the rest.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<String>,
}

/// How a companion fights (`Companion::order`); staying put is separate (`Companion::post`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Order {
    /// Fights hostile characters near the player.
    #[default]
    Attack,
    /// Only fights what hunts the player or itself.
    Defend,
    /// Never fights; backs away from enemies close to it.
    Passive,
}

impl Order {
    pub const ALL: [Order; 3] = [Order::Attack, Order::Defend, Order::Passive];

    fn is_attack(&self) -> bool {
        *self == Order::Attack
    }

    /// The name scripts use (`order("guard", "defend")`).
    pub fn id(self) -> &'static str {
        match self {
            Order::Attack => "attack",
            Order::Defend => "defend",
            Order::Passive => "passive",
        }
    }

    pub fn from_id(s: &str) -> Option<Order> {
        Order::ALL.into_iter().find(|o| o.id().eq_ignore_ascii_case(s.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            Order::Attack => "Attack",
            Order::Defend => "Defend",
            Order::Passive => "Passive",
        }
    }
}

/// How many dialog lines the journal keeps.
pub const DIALOG_LOG_MAX: usize = 1000;

/// One line of the dialog log: who said what, or what the player answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LogLine {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speaker: String,
    pub text: String,
    /// The option the player picked in a choice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answer: bool,
}

/// Worn and carried items of an NPC (saved once they differ from the map / definition).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct NpcItems {
    pub equipment: Equipment,
    pub inventory: Vec<ItemStack>,
}

/// Uids of dropped items start here, far above the uids of map entities and of spawned
/// characters (`0x4000_0000..`).
pub const DROPPED_UID_BASE: u32 = 0x6000_0000;

/// Uids of furniture the player placed start here: above visitors (`0x5800_0000..`), below
/// dropped items.
pub const FURNITURE_UID_BASE: u32 = 0x5C00_0000;
const _: () = assert!(FURNITURE_UID_BASE < DROPPED_UID_BASE);

/// A piece of furniture the player placed in a home: the prop and the item it was made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PlacedFurniture {
    pub uid: u32,
    pub prop: String,
    /// The item picking it up gives back.
    pub item: String,
    /// Feet position in pixels.
    pub x: f32,
    pub y: f32,
}

/// Uids of corpses start here: above placed furniture, below dropped items (a corpse's uid is
/// its own, not the character's: a spawned character's uid comes back after loading).
pub const CORPSE_UID_BASE: u32 = 0x5E00_0000;
const _: () = assert!(FURNITURE_UID_BASE < CORPSE_UID_BASE && CORPSE_UID_BASE < DROPPED_UID_BASE);

/// An item stack lying on a map: one the player dropped, or loot a defeated character left
/// behind (`loot_at`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DroppedItem {
    pub uid: u32,
    pub item: String,
    pub count: u32,
    /// A magic item's used charges (such a pile is never joined with another one).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub spent: u32,
    /// Feet position in pixels.
    pub x: f32,
    pub y: f32,
    /// Loot left behind (a corpse's contents when it went, a knocked-out character's): when it
    /// came to lie here (game hours, [`WorldState::total_hours`]). It goes the project's
    /// `ground_loot_hours` later, unless it is a quest item. None = dropped by the player or
    /// placed by an action: it stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loot_at: Option<f64>,
}

/// A defeated character's body lying where it fell, holding its loot (`WorldState::corpses`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Corpse {
    /// Its own uid ([`CORPSE_UID_BASE`] and up): its contents in `containers`.
    pub uid: u32,
    /// The character's uid on the map (a placed one's: its look and events).
    pub of: u32,
    /// The character's definition and name ("" = unnamed).
    pub def: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Feet position in pixels, and the way it faced when it fell.
    pub x: f32,
    pub y: f32,
    pub facing: Facing,
    /// When it fell (game hours, [`WorldState::total_hours`]): it goes the project's
    /// `corpse_minutes` later.
    pub at: f64,
    /// What it wore when it fell (drawn on it while the corpse still holds it).
    #[serde(skip_serializing_if = "Equipment::is_empty")]
    pub worn: Equipment,
    /// A dead party member's body (0.44): its key in [`WorldState::dead`] ("" = anyone else's corpse). The corpse
    /// holds the body itself as an item ([`body_item`]): taken, the body is carried.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub member: String,
}

/// The map name of the members the player made (`WorldState::own_members`): they are placed nowhere, and their key
/// is `@own:N` as a placed member's is `map:uid`.
pub const OWN_MAP: &str = "@own";

/// The id of the character definition of the player's own member `uid` (the game's own, in no project's files).
pub fn own_def_id(uid: u32) -> String {
    format!("_own_member_{uid}")
}

/// A character waiting for the party away from its place (`WorldState::waiting`, 0.44).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Waiting {
    /// Where it is placed and its uid there ([`OWN_MAP`] for a member the player made).
    pub map: String,
    pub uid: u32,
    /// Its name (scripts address it by name).
    pub name: String,
    /// The map it waits on, and the spawn point there ("" = at `pos`).
    pub at_map: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spawn: String,
    /// Where it stands (world pixels), when it waits where it left rather than at a spawn point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<[f32; 2]>,
}

/// A party member the player made (`WorldState::own_members`, 0.44): its definition, made from the creator's choices
/// (its alignment is its stat block's, its feats are among its class's choices), and what else the creator chose that
/// a definition doesn't hold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct OwnMember {
    pub uid: u32,
    pub def: crate::defs::CharacterDef,
    /// Its background (`backgrounds::BackgroundDef`; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub background: String,
    /// The god it worships (`gods::GodDef`; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub god: String,
}

/// A script's `wait_at` (`WorldState::wait_asks`): who (a name, "self" with the script's owner) and where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaitAsk {
    pub target: String,
    pub owner: Option<u32>,
    pub map: String,
    pub spawn: String,
}

/// A party member who died (`WorldState::dead`, 0.44): its record as a member (class, level, experience, choices,
/// spells), when it died, what its body weighs, and what the body holds while someone carries it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DeadMember {
    /// Who it was: its record as it was a member (its key is `map:uid`, [`WorldState::member_key`]).
    pub member: Companion,
    /// Its definition (its look and size).
    pub def: String,
    /// The name players read (its shown name as it died; the record's `name` is the one scripts use).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shown: String,
    /// When it died: game hours ([`WorldState::total_hours`]) and seconds of play ([`WorldState::play_clock`]).
    pub at: f64,
    pub play_at: f64,
    /// Pounds the body weighs (its definition's own weight, else by its size).
    pub weight: f32,
    /// Game hours its body has lain on the ground so far (a corpse's time runs only while it lies).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub lain: f64,
    /// While the body is carried: what it still held (it lies with it again when laid down) and which of it it wore.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<ItemStack>,
    #[serde(skip_serializing_if = "Equipment::is_empty")]
    pub worn: Equipment,
    /// The map it died on and its runtime uid there, while its corpse is the one it left there (brought back on that
    /// map it is that entity again, in a fight it fell in too); not saved.
    #[serde(skip)]
    pub rt: Option<(String, u32)>,
}

impl DeadMember {
    /// Its key: where it is placed (`map:uid`).
    pub fn key(&self) -> String {
        WorldState::member_key(&self.member.map, self.member.uid)
    }
}

/// The id of the item a dead member's body is while it is carried (an item the game makes, in no project's
/// definitions): `body:` and the member's key.
pub fn body_item(key: &str) -> String {
    format!("{BODY_PREFIX}{key}")
}

/// The member's key of a body item's id (None: no body).
pub fn body_of(item: &str) -> Option<&str> {
    item.strip_prefix(BODY_PREFIX)
}

const BODY_PREFIX: &str = "body:";

/// The player character's sex (for dialogs, conditions and scripts).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Sex {
    #[default]
    Male,
    Female,
}

impl Sex {
    pub const ALL: [Sex; 2] = [Sex::Male, Sex::Female];
    pub fn label(self) -> &'static str {
        match self {
            Sex::Male => "Male",
            Sex::Female => "Female",
        }
    }
    /// "male" / "female" (scripts).
    pub fn key(self) -> &'static str {
        match self {
            Sex::Male => "male",
            Sex::Female => "female",
        }
    }
}

/// A character a fight knocked out instead of killing it (the player's choice).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct KnockedOut {
    pub map: String,
    pub uid: u32,
    /// Its name (empty = unnamed) and definition id.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub def: String,
}

impl WorldState {
    /// The vehicles of definition `vehicle` the party owns that lie at `place` of world map `world`.
    pub fn vehicles_at<'a>(&'a self, world: &'a str, place: &'a str) -> impl Iterator<Item = &'a crate::vehicles::OwnedVehicle> {
        self.vehicles.iter().filter(move |v| v.world == world && v.place == place)
    }

    /// The party gets vehicle `vehicle`, lying at `place` of world map `world`.
    pub fn give_vehicle(&mut self, vehicle: &str, world: &str, place: &str) {
        self.vehicles.push(crate::vehicles::OwnedVehicle { vehicle: vehicle.into(), world: world.into(), place: place.into(), owed: 0 });
    }

    /// The party loses one vehicle of definition `vehicle`: the one at `world`/`place` if it has
    /// one there, else the first. False when it owns none.
    pub fn take_vehicle(&mut self, vehicle: &str, world: &str, place: &str) -> bool {
        let at = self.vehicles.iter().position(|v| v.vehicle == vehicle && v.world == world && v.place == place).or_else(|| self.vehicles.iter().position(|v| v.vehicle == vehicle));
        at.map(|k| self.vehicles.remove(k)).is_some()
    }

    /// Whether the party knows the place `place` of world map `w`: known from the start, or
    /// discovered since.
    pub fn knows_place(&self, w: &crate::worldmaps::WorldMapDef, place: &str) -> bool {
        w.place(place).is_some_and(|p| p.known || self.known_places.get(&w.id).is_some_and(|s| s.contains(place)))
    }

    /// Makes the place `place` of world map `world` known; false when it was known already.
    pub fn know_place(&mut self, world: &str, place: &str) -> bool {
        !world.is_empty() && !place.is_empty() && self.known_places.entry(world.to_string()).or_default().insert(place.to_string())
    }

    /// Whether a fight knocked out a character of this name or definition id.
    pub fn was_knocked_out(&self, name: &str) -> bool {
        let n = name.trim();
        !n.is_empty() && self.knocked_out.iter().any(|k| k.name.eq_ignore_ascii_case(n) || k.def == n)
    }

    /// In-game hours since the game began (days and the hour of the day).
    pub fn total_hours(&self) -> f64 {
        self.day as f64 * 24.0 + self.hour as f64
    }

    /// Moves the clock forward by `hours`, counting the days that pass.
    /// The hero's own ability scores to change (items' raised scores are put back first; the
    /// runtime raises them again).
    pub fn base_abilities_mut(&mut self) -> &mut crate::srd::Abilities {
        if let Some(b) = self.ability_base.take() {
            self.abilities = b;
        }
        &mut self.abilities
    }

    pub fn advance_hours(&mut self, hours: f32) {
        let t = self.total_hours() + hours.max(0.0) as f64;
        self.day = (t / 24.0).floor() as u32;
        self.hour = (t - self.day as f64 * 24.0) as f32;
    }

    /// The placed character `uid` of `map` follows the player.
    pub fn is_companion(&self, map: &str, uid: u32) -> bool {
        self.companions.iter().any(|c| c.uid == uid && c.map == map)
    }

    /// The placed character `uid` of `map` is no longer where it is placed: it follows the player, or it died as a
    /// party member (0.44: it stays away until it is brought back).
    pub fn with_party(&self, map: &str, uid: u32) -> bool {
        self.is_companion(map, uid) || self.dead.iter().any(|d| d.member.uid == uid && d.member.map == map)
    }

    /// The placed character `uid` of `map` waits for the party somewhere else than where it is placed (0.44, `wait_at`).
    pub fn waits_away(&self, map: &str, uid: u32) -> bool {
        self.waiting.iter().any(|w| w.map == map && w.uid == uid)
    }

    /// The waiting character of that name (scripts' names, any case).
    pub fn waiting_named(&self, name: &str) -> Option<&Waiting> {
        let name = name.trim();
        self.waiting.iter().find(|w| !name.is_empty() && w.name.eq_ignore_ascii_case(name))
    }

    /// The member the player made of that name (any case).
    pub fn own_named(&self, name: &str) -> Option<&OwnMember> {
        let name = name.trim();
        self.own_members.iter().find(|m| !name.is_empty() && m.def.name.eq_ignore_ascii_case(name))
    }

    /// The dead party member of that name (scripts' names, any case).
    pub fn dead_named(&self, name: &str) -> Option<&DeadMember> {
        let name = name.trim();
        self.dead.iter().find(|d| !name.is_empty() && d.member.name.eq_ignore_ascii_case(name))
    }

    /// The spells the character placed as `uid` on `map` has learned.
    pub fn npc_spells(&self, map: &str, uid: u32) -> &[String] {
        self.npc_spells.get(&format!("{map}/{uid}")).map_or(&[], Vec::as_slice)
    }

    /// Teaches it `spell`; false when it knew it already.
    pub fn teach_npc(&mut self, map: &str, uid: u32, spell: &str) -> bool {
        let known = self.npc_spells.entry(format!("{map}/{uid}")).or_default();
        if known.iter().any(|s| s == spell) {
            return false;
        }
        known.push(spell.to_string());
        true
    }

    /// Adds a line to the dialog log (dropping the oldest beyond [`DIALOG_LOG_MAX`]).
    pub fn log_dialog(&mut self, speaker: &str, text: &str, answer: bool) {
        if text.trim().is_empty() {
            return;
        }
        self.dialog_log.push(LogLine { speaker: speaker.to_string(), text: text.to_string(), answer });
        if self.dialog_log.len() > DIALOG_LOG_MAX {
            let extra = self.dialog_log.len() - DIALOG_LOG_MAX;
            self.dialog_log.drain(..extra);
        }
    }

    /// How many characters of a definition have been defeated.
    pub fn defeated(&self, character: &str) -> u32 {
        self.bestiary.get(character).copied().unwrap_or(0)
    }

    /// Whether the hero understands a language: their own, or every one under Tongues /
    /// Comprehend Languages.
    pub fn knows_language(&self, id: &str) -> bool {
        self.languages.contains(id.trim()) || crate::srd::conditions::buffs(&self.effects).any(|b| matches!(b, crate::srd::conditions::Buff::Tongues))
    }

    /// Game hours since the start (days and the hour).
    pub fn game_hours(&self) -> f64 {
        self.day as f64 * 24.0 + self.hour as f64
    }

    /// The player's level (at least 1): the character level, all classes together.
    pub fn player_level(&self) -> u32 {
        self.level.max(1)
    }

    /// The hero's classes with their levels, the first class first (its levels: those the classes
    /// taken later don't have, at least 1); empty without a class.
    pub fn class_levels(&self) -> Vec<(&crate::classes::HeroClass, u32)> {
        let Some(first) = &self.class else { return Vec::new() };
        let later: u32 = self.more_classes.iter().map(|c| c.level).sum();
        let mut v = vec![(first, self.player_level().saturating_sub(later).max(1))];
        v.extend(self.more_classes.iter().map(|c| (c, c.level.max(1))));
        v
    }

    /// The hero's level in class `id` (0 = not one of its classes).
    pub fn class_level(&self, id: &str) -> u32 {
        self.class_levels().iter().find(|(c, _)| c.class == id).map_or(0, |x| x.1)
    }

    /// Every feat the hero has taken: its class choices' and those given, in that order.
    pub fn taken_feats(&self) -> Vec<crate::feats::TakenFeat> {
        let mut v = self.class.as_ref().map(|hc| crate::feats::in_picks(&hc.picks)).unwrap_or_default();
        for c in &self.more_classes {
            v.extend(crate::feats::in_picks(&c.picks));
        }
        v.extend(self.feats.iter().cloned());
        v
    }

    /// Whether the hero has taken feat `id`.
    pub fn has_feat(&self, id: &str) -> bool {
        self.taken_feats().iter().any(|f| f.id == id)
    }

    /// Whether the hero is proficient in a skill, tool or saving throw (`"stealth"`,
    /// `"Thieves' Tools"`, `"save:dex"`).
    pub fn is_proficient(&self, what: &str) -> bool {
        self.proficiencies.contains(&crate::srd::abilities::proficiency_id(what))
    }

    pub fn set_proficient(&mut self, what: &str, on: bool) {
        let id = crate::srd::abilities::proficiency_id(what);
        if id.is_empty() {
            return;
        }
        if on {
            self.proficiencies.insert(id);
        } else {
            self.proficiencies.remove(&id);
        }
    }

    /// The hero's money in copper pieces: the purse (and coins in the bag not banked yet).
    pub fn money_cp(&self) -> u32 {
        self.money + self.coins.iter().map(|(id, w)| self.inventory.count(id) * w).sum::<u32>()
    }

    /// Adds `cp` to the purse; returns what was lost (nothing: the purse has no limit).
    pub fn give_cp(&mut self, cp: u32) -> u32 {
        self.money = self.money.saturating_add(cp);
        0
    }

    /// Pays `cp` from the purse; false (nothing taken) when it holds less.
    pub fn pay_cp(&mut self, cp: u32) -> bool {
        self.bank_coins();
        if self.money < cp {
            return false;
        }
        self.money -= cp;
        true
    }

    /// What a coin is worth in cp (`None` = not a coin of the project).
    pub fn coin_worth(&self, item: &str) -> Option<u32> {
        self.coins.iter().find(|k| k.0 == item).map(|k| k.1).filter(|w| *w > 0)
    }

    /// Moves every coin in the bag into the purse (coins picked up, given, a chest's dragged
    /// over, an old save's); returns the cp added.
    pub fn bank_coins(&mut self) -> u32 {
        let mut added = 0;
        for slot in self.inventory.slots.iter_mut() {
            let Some(s) = slot.as_ref() else { continue };
            let Some(w) = self.coins.iter().find(|k| k.0 == s.item && k.1 > 0).map(|k| k.1) else { continue };
            added += s.count * w;
            *slot = None;
        }
        self.money = self.money.saturating_add(added);
        added
    }

    /// The hero's scores, proficiencies and level for a roll.
    pub fn roller(&self) -> crate::srd::check::Roller<'_> {
        crate::srd::check::Roller { abilities: &self.abilities, proficiencies: &self.proficiencies, level: self.player_level(), training: Some(&self.training) }
    }

    /// The hero's bonus to a check (`"stealth"`, `"dex"`, `"dex:thieves-tools"`) or, with `save`,
    /// a saving throw; `None` = nothing known by that name.
    pub fn check_bonus(&self, what: &str, save: bool) -> Option<i64> {
        crate::srd::Spec::parse(what, save).map(|s| s.modifier(&self.roller()))
    }

    /// Rolls an ability check (or with `save` a saving throw) against `dc`, writes it into the
    /// roll log and remembers it for *Check passed*. `None` (and an error line) = unknown name.
    pub fn check(&mut self, what: &str, dc: i32, mode: crate::srd::Mode, save: bool) -> Option<crate::srd::RollRecord> {
        let Some(spec) = crate::srd::Spec::parse(what, save) else {
            eprintln!("[rules] '{what}' is no {} (an ability like dex, a skill like stealth, or ability:tool like dex:thieves-tools)", if save { "saving throw" } else { "ability check" });
            return None;
        };
        let (mode, fails, helper) = self.check_terms(&spec, mode);
        let (mode, die) = self.boons(&spec, mode);
        // (Exhaustion: every d20 test 2 less a level, SRD 5.2.1: rolled against a higher DC, shown
        // as a lower total; a die adds the other way.)
        let pen = -die + crate::srd::conditions::d20_penalty(&self.effects);
        let roll = |w: &WorldState| {
            let mut rec = spec.roll(&w.roller(), dc + pen, mode);
            if pen != 0 {
                (rec.modifier, rec.total, rec.dc) = (rec.modifier - pen as i64, rec.total - pen as i64, dc);
            }
            // (An item's bonus to the check, said in the roll line: "Sleight of Hand (+5 Gloves of Thievery)".)
            for (_, b, item) in w.training.check_bonus.iter().filter(|(s, _, _)| !spec.proficiency.is_empty() && *s == spec.proficiency) {
                rec.label = format!("{} (+{b} {item})", rec.label);
            }
            if let Some(h) = &helper {
                rec.label = format!("{} ({h} helps)", rec.label);
            }
            rec
        };
        let mut rec = roll(self);
        if fails {
            rec.success = Some(false);
            rec.dice = "fails (condition)".into();
            rec.natural = 0;
        } else if rec.success == Some(false) && self.spend_inspiration() {
            // (Heroic Inspiration: the failed roll stays in the log, the new one counts.)
            self.log_roll(rec);
            rec = roll(self);
            rec.label = format!("{} ({})", rec.label, HEROIC_REROLL);
        }
        self.last_check = Some(rec.clone());
        self.log_roll(rec.clone());
        Some(rec)
    }

    /// Spends the hero's Heroic Inspiration when it is held and armed (a failed d20 test is rolled again: SRD 5.2.1);
    /// whether it was spent.
    pub fn spend_inspiration(&mut self) -> bool {
        if !(self.heroic_inspiration && self.inspiration_armed) {
            return false;
        }
        (self.heroic_inspiration, self.inspiration_armed, self.inspiration_spent) = (false, false, true);
        true
    }

    /// Gives the hero Heroic Inspiration (one at a time: false when it is held already).
    pub fn give_inspiration(&mut self) -> bool {
        if self.heroic_inspiration {
            return false;
        }
        (self.heroic_inspiration, self.inspiration_given) = (true, true);
        true
    }

    /// What changes the hero's roll of `spec`: the mode with the conditions' disadvantage (poisoned,
    /// frightened, exhaustion…), armor, the travel pace, dim light for sight and a helper's advantage;
    /// whether it fails on its own (blinded or in darkness and looking, stunned and dodging); who
    /// helps.
    fn check_terms(&self, spec: &crate::srd::Spec, mode: crate::srd::Mode) -> (crate::srd::Mode, bool, Option<String>) {
        self.terms_of(spec, mode, &self.effects, None)
    }

    /// [`WorldState::check_terms`] for the hero (`lead` None) or the member who leads (its `effects` and name; the
    /// hero's armor training doesn't count for it, and it doesn't help itself).
    pub fn terms_of(&self, spec: &crate::srd::Spec, mode: crate::srd::Mode, effects: &[crate::srd::ActiveCondition], lead: Option<&str>) -> (crate::srd::Mode, bool, Option<String>) {
        let hero = lead.is_none();
        use crate::srd::check::Sight;
        let save = spec.save;
        let rules = crate::srd::conditions::rules(effects);
        let dex = spec.ability == crate::srd::Ability::Dex;
        let mut disadvantage = if save { rules.save_disadvantage || (dex && rules.dex_save_disadvantage) } else { rules.check_disadvantage };
        // Armor: untrained gives disadvantage on STR and DEX; some armor on Stealth.
        let str_dex = dex || spec.ability == crate::srd::Ability::Str;
        disadvantage |= hero && ((self.training.armor_untrained && str_dex) || (!save && self.training.stealth_disadvantage && spec.proficiency == "stealth"));
        // Looking in dim light (lightly obscured): disadvantage; in darkness the check fails.
        let sight = !save && crate::srd::conditions::needs_sight(&spec.proficiency);
        disadvantage |= sight && self.training.sight == Sight::Dim;
        let mut mode = if disadvantage { mode.combine(crate::srd::Mode::Disadvantage) } else { mode };
        // The travel pace (SRD 5.2.1): fast and normal hinder some checks, slow helps Perception and Survival.
        if let Some(m) = (!save).then(|| self.training.pace.mode(&spec.proficiency)).flatten() {
            mode = mode.combine(m);
        }
        // A companion who knows the skill helps (working together): advantage.
        let helper = if save || spec.proficiency.is_empty() { None } else { self.training.help.get(&spec.proficiency).cloned() };
        // (Nobody helps themselves: the helpers of the frame before the lead changed may still name the one rolling.)
        let me = lead.unwrap_or(self.player_name.as_str());
        let helper = helper.filter(|h| h != me);
        if helper.is_some() {
            mode = mode.combine(crate::srd::Mode::Advantage);
        }
        let fails = if save { rules.str_dex_saves_fail && str_dex } else { sight && (rules.sight_checks_fail || self.training.sight == Sight::Dark) };
        (mode, fails, helper)
    }

    /// A group check: the hero and `others` (companions' names and stat blocks) roll `what`
    /// against `dc` into the roll log (nobody helps: everyone rolls for themselves); true when at
    /// least half succeed, which *Check passed* then reads.
    pub fn group_check(&mut self, what: &str, dc: i32, others: &[(String, crate::srd::StatBlock)]) -> bool {
        let help = std::mem::take(&mut self.training.help);
        let hero = self.check(what, dc, crate::srd::Mode::Normal, false);
        self.training.help = help;
        let Some(hero) = hero else { return false };
        let mut passed = usize::from(hero.success == Some(true));
        let mut members = 1;
        for (name, block) in others {
            let Some(rec) = crate::srd::check::roll_block(block, name, what, dc, crate::srd::Mode::Normal) else { continue };
            members += 1;
            passed += usize::from(rec.success == Some(true));
            self.log_roll(rec);
        }
        let ok = crate::srd::check::group_passes(passed, members);
        if let Some(last) = &mut self.last_check {
            last.success = Some(ok);
        }
        ok
    }

    /// A contest: the hero's `what` against `name`'s (`block`) `against` (empty = the same); the
    /// higher total wins, a tie isn't a win. Both rolls go into the roll log, the hero's as a
    /// check against the other total + 1 (*Check passed*). False when either name is unknown.
    pub fn contest(&mut self, what: &str, name: &str, block: &crate::srd::StatBlock, against: &str) -> bool {
        let theirs = if against.trim().is_empty() { what } else { against };
        let Some(mut them) = crate::srd::check::roll_block(block, name, theirs, 0, crate::srd::Mode::Normal) else {
            eprintln!("[rules] contest: '{theirs}' is no check");
            return false;
        };
        let Some(ours) = self.lead_check(what, them.total as i32 + 1, crate::srd::Mode::Normal) else { return false };
        them.dc = 0;
        them.success = None;
        self.log_roll(them);
        // (`success` is false too when the check fails on its own: looking in darkness.)
        ours.success == Some(true)
    }

    /// The key a party member is known by (`leader`, the level-up window's `who`): where it is placed.
    pub fn member_key(map: &str, uid: u32) -> String {
        format!("{map}:{uid}")
    }

    /// Gives the members (the dead ones too) who have none yet a number of their own, one no member had before
    /// ([`Companion::number`]).
    pub fn number_members(&mut self) {
        let all = self.companions.iter_mut().chain(self.dead.iter_mut().map(|d| &mut d.member));
        let mut without = Vec::new();
        for c in all {
            match c.number {
                Some(n) => self.next_member = self.next_member.max(n + 1),
                None => without.push(c),
            }
        }
        for c in without {
            c.number = Some(self.next_member);
            self.next_member += 1;
        }
    }

    /// The name of the one who leads, as scripts address it: "player" for the hero, else the member's.
    pub fn leader_name(&self) -> String {
        self.companions.iter().find(|c| !self.leader.is_empty() && Self::member_key(&c.map, c.uid) == self.leader).map_or_else(|| "player".to_string(), |c| c.name.clone())
    }

    /// The leader's name as players read it (`{leader}`): the hero's, else the leading member's.
    pub fn leader_shown(&self) -> String {
        if self.leader.is_empty() {
            return self.player_name.clone();
        }
        match &self.leading {
            Some(l) => l.name.clone(),
            None => self.leader_name(),
        }
    }

    /// The hero leads (again).
    pub fn hero_leads(&mut self) {
        self.leader.clear();
        self.leading = None;
    }

    /// The scores, proficiencies and level of the member who leads, for a roll.
    fn lead_roller<'a>(lead: &'a Leading, profs: &'a BTreeSet<String>) -> crate::srd::check::Roller<'a> {
        crate::srd::check::Roller { abilities: &lead.block.abilities, proficiencies: profs, level: lead.block.proficiency_level(), training: None }
    }

    fn lead_profs(lead: &Leading) -> BTreeSet<String> {
        lead.block.proficiencies.iter().map(|p| crate::srd::abilities::proficiency_id(p)).collect()
    }

    /// The leader's roll of `spec` against `dc` (0: none): its conditions, the light, the travel pace and a helper
    /// (the hero or another member) as on the hero's checks; the line names it. Not logged.
    fn lead_roll(&self, lead: &Leading, spec: &crate::srd::Spec, dc: i32, mode: crate::srd::Mode) -> crate::srd::RollRecord {
        let (mode, fails, helper) = self.terms_of(spec, mode, &lead.effects, Some(&lead.name));
        let pen = crate::srd::conditions::d20_penalty(&lead.effects);
        let profs = Self::lead_profs(lead);
        let mut rec = spec.roll(&Self::lead_roller(lead, &profs), dc + pen, mode);
        if pen != 0 {
            (rec.modifier, rec.total, rec.dc) = (rec.modifier - pen as i64, rec.total - pen as i64, dc);
        }
        rec.label = format!("{}: {}", lead.name, rec.label);
        if let Some(h) = &helper {
            rec.label = format!("{} ({h} helps)", rec.label);
        }
        if fails {
            rec.success = Some(false);
            rec.dice = "fails (condition)".into();
            rec.natural = 0;
            rec.total = 0;
        }
        rec
    }

    /// An ability check made for the party outside fights (a dialog's, a script's, a lock's, a trap's, a search's):
    /// the leader's (its stat block; the roll log names it) when a member leads, else the hero's
    /// ([`WorldState::check`]). Saving throws stay everyone's own.
    pub fn lead_check(&mut self, what: &str, dc: i32, mode: crate::srd::Mode) -> Option<crate::srd::RollRecord> {
        let Some(lead) = self.leading.clone() else { return self.check(what, dc, mode, false) };
        self.check_as(&lead, what, dc, mode, false)
    }

    /// A check (`save`: a saving throw) of `what` made by party member `lead` (its stat block, its conditions; the roll
    /// log names it), as [`WorldState::lead_check`] makes the leader's: an event a member set off (0.44).
    pub fn check_as(&mut self, lead: &Leading, what: &str, dc: i32, mode: crate::srd::Mode, save: bool) -> Option<crate::srd::RollRecord> {
        let Some(spec) = crate::srd::Spec::parse(what, save) else {
            eprintln!("[rules] '{what}' is no ability check (an ability like dex, a skill like stealth, or ability:tool like dex:thieves-tools)");
            return None;
        };
        let rec = self.lead_roll(lead, &spec, dc, mode);
        self.last_check = Some(rec.clone());
        self.log_roll(rec.clone());
        Some(rec)
    }

    /// [`WorldState::roll_check`] by the one who leads (a search).
    pub fn lead_roll_check(&mut self, what: &str) -> Option<crate::srd::RollRecord> {
        let Some(lead) = self.leading.clone() else { return self.roll_check(what) };
        let spec = crate::srd::Spec::parse(what, false)?;
        let mut rec = self.lead_roll(&lead, &spec, 0, crate::srd::Mode::Normal);
        rec.success = None;
        self.log_roll(rec.clone());
        Some(rec)
    }

    /// [`WorldState::passive`] of the one who leads.
    pub fn lead_passive(&self, what: &str) -> Option<i64> {
        let Some(lead) = &self.leading else { return self.passive(what) };
        self.passive_as(lead, what)
    }

    /// [`WorldState::passive`] of party member `lead`.
    pub fn passive_as(&self, lead: &Leading, what: &str) -> Option<i64> {
        let spec = crate::srd::Spec::parse(what, false)?;
        let (mode, fails, _) = self.terms_of(&spec, crate::srd::Mode::Normal, &lead.effects, Some(&lead.name));
        if fails {
            return Some(0);
        }
        let profs = Self::lead_profs(lead);
        Some(crate::srd::check::passive_value(spec.modifier(&Self::lead_roller(lead, &profs)), mode))
    }

    /// [`WorldState::check_bonus`] of the one who leads (an ability check's; saving throws are the hero's).
    pub fn lead_bonus(&self, what: &str, save: bool) -> Option<i64> {
        match &self.leading {
            Some(lead) if !save => Self::bonus_as(lead, what, false),
            _ => self.check_bonus(what, save),
        }
    }

    /// [`WorldState::check_bonus`] of party member `lead` (`save`: its saving throw's).
    pub fn bonus_as(lead: &Leading, what: &str, save: bool) -> Option<i64> {
        let spec = crate::srd::Spec::parse(what, save)?;
        let profs = Self::lead_profs(lead);
        Some(spec.modifier(&Self::lead_roller(lead, &profs)))
    }

    /// [`WorldState::is_proficient`] of the one who leads (skills and tools; saving throws are the hero's).
    pub fn lead_proficient(&self, what: &str) -> bool {
        let id = crate::srd::abilities::proficiency_id(what);
        match &self.leading {
            Some(lead) if !id.starts_with("save:") => Self::lead_profs(lead).contains(&id),
            _ => self.is_proficient(what),
        }
    }

    /// [`WorldState::is_proficient`] of party member `lead` (skills, tools and saving throws its stat block lists).
    pub fn proficient_as(lead: &Leading, what: &str) -> bool {
        Self::lead_profs(lead).contains(&crate::srd::abilities::proficiency_id(what))
    }

    /// Rolls the hero's check of `what` without a DC (a search): the conditions, light and help
    /// as in [`WorldState::check`], into the roll log; a check that fails on its own totals 0.
    /// The spells' boons on a roll of `spec`: Enhance Ability's and Beacon of Hope's advantage,
    /// Guidance's die (spent by it). Returns the mode and what the dice add.
    fn boons(&mut self, spec: &crate::srd::Spec, mode: crate::srd::Mode) -> (crate::srd::Mode, i32) {
        let (adv, dice, spent) = crate::srd::conditions::check_boons(&self.effects, spec.ability, &spec.proficiency, spec.save);
        let mode = if adv { mode.combine(crate::srd::Mode::Advantage) } else { mode };
        let die: i32 = dice.iter().map(|d| crate::srd::Expr::parse(d).map(|e| e.roll(&crate::srd::dice::NoMods).total).unwrap_or(0) as i32).sum();
        if spent {
            crate::srd::conditions::spend_check_dice(&mut self.effects);
        }
        (mode, die)
    }

    pub fn roll_check(&mut self, what: &str) -> Option<crate::srd::RollRecord> {
        let spec = crate::srd::Spec::parse(what, false)?;
        let (mode, fails, helper) = self.check_terms(&spec, crate::srd::Mode::Normal);
        let (mode, die) = self.boons(&spec, mode);
        let mut rec = spec.roll(&self.roller(), 0, mode);
        (rec.modifier, rec.total) = (rec.modifier + die as i64, rec.total + die as i64);
        if let Some(h) = helper {
            rec.label = format!("{} ({h} helps)", rec.label);
        }
        if fails {
            rec.total = 0;
            rec.dice = "fails (condition)".into();
        }
        rec.success = None;
        self.log_roll(rec.clone());
        Some(rec)
    }

    /// The hero's passive check of `what` (a skill, an ability, ability:tool): 10 + the bonus, +5
    /// with advantage, −5 with disadvantage (dim light for Perception, poison…); 0 when it would
    /// fail anyway (looking in darkness). `None` = nothing known by that name.
    pub fn passive(&self, what: &str) -> Option<i64> {
        let spec = crate::srd::Spec::parse(what, false)?;
        let (mode, fails, _) = self.check_terms(&spec, crate::srd::Mode::Normal);
        if fails {
            return Some(0);
        }
        Some(crate::srd::check::passive_value(spec.modifier(&self.roller()), mode))
    }

    /// Rolls a dice expression (`2d6+STR`) with the hero's modifiers into the roll log; `None`
    /// (and an error line) when it doesn't parse.
    pub fn roll_dice(&mut self, expr: &str) -> Option<crate::srd::RollRecord> {
        let e = match crate::srd::Expr::parse(expr) {
            Ok(e) => e,
            Err(err) => {
                eprintln!("[rules] {err}");
                return None;
            }
        };
        let rolled = e.roll(&self.roller());
        let rec = crate::srd::RollRecord::plain(expr.trim(), &rolled);
        self.log_roll(rec.clone());
        Some(rec)
    }

    /// Adds a roll to the log (keeping the last [`crate::srd::check::LOG_LEN`]).
    pub fn log_roll(&mut self, rec: crate::srd::RollRecord) {
        self.rolls.push(rec);
        let extra = self.rolls.len().saturating_sub(crate::srd::check::LOG_LEN);
        self.rolls.drain(..extra);
        self.roll_count += 1;
    }

    /// Fills in text placeholders (dialogs, choices, quest texts):
    /// `{player}` = the player's name, `{leader}` = the name of the one who leads the party (the hero's unless a
    /// member leads), `{speaker}` = the name of whoever set the event off (a party member who talks, else the hero's),
    /// `{speaker:sir|madam}` = the first word when that one is male, the second when female (0.44),
    /// `{his|her}` = the first word for a male player, the
    /// second for a female one, `{name}` = the value of variable `name`, `{key:confirm}` = the key
    /// of an action (any action id; `interact` = confirm), `{item:coin}` = how
    /// many of an item the player has. Anything else in
    /// braces is kept as it is.
    /// The text in the current language (`lang::tr`, looked up before the placeholders are
    /// filled in) with `{player}`, `{sir|madam}` and `{var}` filled in.
    pub fn expand_text(&self, text: &str) -> String {
        let translated = crate::lang::tr(text);
        let text = translated.as_str();
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            let Some(j) = after.find('}') else {
                out.push_str(&rest[i..]);
                return out;
            };
            let inner = &after[..j];
            let ident = !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || c == '_');
            if inner == "player" {
                out.push_str(&self.player_name);
            } else if inner == "speaker" {
                // (Who set the event off: a party member, else the hero.)
                out.push_str(if self.speaker.is_empty() { &self.player_name } else { &self.speaker });
            } else if inner == "leader" {
                out.push_str(&self.leader_shown());
            } else if let Some(item) = inner.strip_prefix("item:") {
                // {item:coin}: how many the player has.
                out.push_str(&self.inventory.count(item.trim()).to_string());
            } else if let Some(key) = inner.strip_prefix("key:").and_then(crate::runtime::hints::key_text) {
                // {key:confirm}: the key ("E") for it.
                out.push_str(&key);
            } else if let Some(pair) = inner.strip_prefix("speaker:").filter(|p| p.contains('|') && !p.contains('{')) {
                // {speaker:sir|madam}: by the sex of whoever set the event off (a party member, else the hero).
                let (m, f) = pair.split_once('|').unwrap_or((pair, ""));
                out.push_str(if self.speaker_sex.unwrap_or(self.player_sex) == Sex::Female { f } else { m });
            } else if inner.contains('|') && !inner.contains('{') {
                let mut parts = inner.splitn(2, '|');
                let (m, f) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                out.push_str(if self.player_sex == Sex::Female { f } else { m });
            } else if let Some(t) = self.texts.get(inner).filter(|_| ident) {
                out.push_str(t);
            } else if ident {
                out.push_str(&self.var(inner).to_string());
            } else {
                out.push('{');
                rest = after;
                continue;
            }
            rest = &after[j + 1..];
        }
        out.push_str(rest);
        out
    }

    /// Puts dropped items on a map: onto a pile of the same item within `merge` pixels, else
    /// as a new pile. Returns the pile's uid and whether it is new.
    pub fn add_dropped(&mut self, map: &str, item: &str, count: u32, x: f32, y: f32, merge: f32) -> (u32, bool) {
        self.add_dropped_spent(map, item, count, 0, x, y, merge)
    }

    /// [`WorldState::add_dropped`] for a stack with `spent` used charges (never joined).
    #[allow(clippy::too_many_arguments)]
    pub fn add_dropped_spent(&mut self, map: &str, item: &str, count: u32, spent: u32, x: f32, y: f32, merge: f32) -> (u32, bool) {
        self.add_dropped_at(map, ItemStack { spent, ..ItemStack::new(item, count) }, (x, y), merge, None)
    }

    /// [`WorldState::add_dropped_spent`] for a stack at `pos`; `loot_at`: loot left behind then
    /// (game hours), which joins only other left-behind loot (the later time kept), as the
    /// player's piles join only the player's.
    pub fn add_dropped_at(&mut self, map: &str, stack: ItemStack, pos: (f32, f32), merge: f32, loot_at: Option<f64>) -> (u32, bool) {
        let ((x, y), spent) = (pos, stack.spent);
        let piles = self.dropped.entry(map.to_string()).or_default();
        if let Some(p) = piles.iter_mut().find(|p| spent == 0 && p.spent == 0 && p.item == stack.item && p.loot_at.is_some() == loot_at.is_some() && (p.x - x).hypot(p.y - y) <= merge) {
            p.count += stack.count;
            p.loot_at = match (p.loot_at, loot_at) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            return (p.uid, false);
        }
        let uid = DROPPED_UID_BASE + self.next_drop;
        self.next_drop += 1;
        piles.push(DroppedItem { uid, item: stack.item, count: stack.count, spent, x, y, loot_at });
        (uid, true)
    }

    /// The uid a new corpse on `map` gets: the first after the corpses lying there.
    pub fn next_corpse_uid(&self, map: &str) -> u32 {
        self.corpses.get(map).into_iter().flatten().map(|c| c.uid + 1).max().unwrap_or(CORPSE_UID_BASE).max(CORPSE_UID_BASE)
    }

    /// Takes corpse `uid` of `map` away with its contents (what it still held, in slot order).
    pub fn remove_corpse(&mut self, map: &str, uid: u32) -> Option<(Corpse, Vec<ItemStack>)> {
        let list = self.corpses.get_mut(map)?;
        let k = list.iter().position(|c| c.uid == uid)?;
        let c = list.remove(k);
        if list.is_empty() {
            self.corpses.remove(map);
        }
        let held = self.containers.get_mut(map).and_then(|m| m.remove(&uid)).map(|inv| inv.slots.into_iter().flatten().collect()).unwrap_or_default();
        if self.containers.get(map).is_some_and(|m| m.is_empty()) {
            self.containers.remove(map);
        }
        Some((c, held))
    }

    /// How many items corpse `uid` of `map` still holds (None: no such corpse).
    pub fn corpse_items(&self, map: &str, uid: u32) -> Option<u32> {
        self.corpses.get(map)?.iter().find(|c| c.uid == uid)?;
        Some(self.containers.get(map).and_then(|m| m.get(&uid)).map_or(0, |inv| inv.slots.iter().flatten().map(|s| s.count).sum()))
    }

    /// Left-behind loot whose time is up goes (`hours` after it came to lie there; 0 = never),
    /// on every map, except what `stays` (quest items). Returns the uids of the piles gone from
    /// `map` (the map being played: their entities go too).
    pub fn decay_ground_loot(&mut self, now: f64, hours: f64, stays: impl Fn(&str) -> bool, map: &str) -> Vec<u32> {
        let mut gone = Vec::new();
        if hours <= 0.0 {
            return gone;
        }
        for (m, piles) in self.dropped.iter_mut() {
            piles.retain(|p| {
                let keep = p.loot_at.is_none_or(|t| t + hours > now) || stays(&p.item);
                if !keep && m == map {
                    gone.push(p.uid);
                }
                keep
            });
        }
        self.dropped.retain(|_, piles| !piles.is_empty());
        gone
    }

    /// The used charges of dropped pile `uid` on `map` (0 = none, or no such pile).
    pub fn dropped_spent(&self, map: &str, uid: u32) -> u32 {
        self.dropped.get(map).and_then(|v| v.iter().find(|p| p.uid == uid)).map_or(0, |p| p.spent)
    }

    /// Saves a piece of furniture placed on `map`; returns its uid.
    pub fn add_furniture(&mut self, map: &str, prop: &str, item: &str, x: f32, y: f32) -> u32 {
        let uid = FURNITURE_UID_BASE + self.next_furniture;
        self.next_furniture += 1;
        self.furniture.entry(map.to_string()).or_default().push(PlacedFurniture { uid, prop: prop.to_string(), item: item.to_string(), x, y });
        uid
    }

    /// Removes placed furniture `uid` of `map` and what was saved about it (state, contents);
    /// returns it.
    pub fn remove_furniture(&mut self, map: &str, uid: u32) -> Option<PlacedFurniture> {
        let list = self.furniture.get_mut(map)?;
        let k = list.iter().position(|f| f.uid == uid)?;
        let f = list.remove(k);
        if list.is_empty() {
            self.furniture.remove(map);
        }
        if let Some(m) = self.entities.get_mut(map) {
            m.remove(&uid);
        }
        if let Some(m) = self.containers.get_mut(map) {
            m.remove(&uid);
        }
        Some(f)
    }

    /// Updates the size of a dropped pile (0 removes it).
    pub fn set_dropped_count(&mut self, map: &str, uid: u32, count: u32) {
        if let Some(piles) = self.dropped.get_mut(map) {
            if count == 0 {
                piles.retain(|p| p.uid != uid);
            } else if let Some(p) = piles.iter_mut().find(|p| p.uid == uid) {
                p.count = count;
            }
            if piles.is_empty() {
                self.dropped.remove(map);
            }
        }
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
    pub fn set_flag(&mut self, name: &str, value: bool) {
        if value {
            self.flags.insert(name.to_string());
        } else {
            self.flags.remove(name);
        }
    }
    /// A text variable ("" when unset).
    pub fn text(&self, name: &str) -> &str {
        self.texts.get(name).map_or("", String::as_str)
    }

    pub fn var(&self, name: &str) -> i64 {
        self.vars.get(name).copied().unwrap_or(0)
    }
    pub fn set_var(&mut self, name: &str, v: i64) {
        self.vars.insert(name.to_string(), v);
    }
    /// Items in the inventory plus equipped ones; a coin: how many of it the purse could pay.
    pub fn item_count(&self, item: &str) -> u32 {
        if let Some(w) = self.coin_worth(item) {
            return self.money_cp() / w;
        }
        self.inventory.count(item) + self.equipment.count(item)
    }
    /// The hero's first stack of `item`: worn first, then the bag.
    pub fn stack_of(&self, item: &str) -> Option<&ItemStack> {
        self.equipment.stacks().find(|s| s.item == item).or_else(|| self.inventory.slots.iter().flatten().find(|s| s.item == item))
    }

    /// [`WorldState::stack_of`], to change it.
    pub fn stack_of_mut(&mut self, item: &str) -> Option<&mut ItemStack> {
        if self.equipment.stacks().any(|s| s.item == item) {
            return self.equipment.stacks_mut().find(|s| s.item == item);
        }
        self.inventory.slots.iter_mut().flatten().find(|s| s.item == item)
    }

    /// Adds items to the player's inventory (coins: to the purse); returns how many did not fit.
    pub fn give_item(&mut self, item: &str, count: u32) -> u32 {
        if let Some(w) = self.coin_worth(item) {
            self.give_cp(count * w);
            return 0;
        }
        self.inventory.add(item, count)
    }
    /// Removes up to `count` items; returns how many were removed (coins: paid from the purse,
    /// as many as it holds).
    /// Takes from the inventory first, then from equipped items.
    pub fn take_item(&mut self, item: &str, count: u32) -> u32 {
        if let Some(w) = self.coin_worth(item) {
            self.bank_coins();
            let n = count.min(self.money / w);
            self.money -= n * w;
            return n;
        }
        let mut taken = self.inventory.remove(item, count);
        for slot in EquipSlot::ALL {
            if taken == count {
                break;
            }
            let s = self.equipment.slot_mut(slot);
            if let Some(st) = s.as_mut().filter(|st| st.item == item) {
                let n = (count - taken).min(st.count);
                st.count -= n;
                taken += n;
                if st.count == 0 {
                    *s = None;
                }
            }
        }
        taken
    }

    pub fn entity_state(&self, map: &str, uid: u32) -> Option<&EntityState> {
        self.entities.get(map)?.get(&uid)
    }
    pub fn set_entity_state(&mut self, map: &str, uid: u32, st: EntityState) {
        self.entities.entry(map.to_string()).or_default().insert(uid, st);
    }

    pub fn to_ron(&self) -> anyhow::Result<String> {
        crate::project::ron_text(self)
    }
    /// Reads a save. One of a layout before [`SAVE_VERSION`] (a version before 0.41.0) is
    /// refused with `project::MADE_BEFORE_041`.
    pub fn from_ron(s: &str) -> anyhow::Result<Self> {
        /// The one field that says which layout it is (the rest is not read: an old save may not fit).
        #[derive(Deserialize)]
        struct Stamp {
            #[serde(default)]
            version: u32,
        }
        if ron::from_str::<Stamp>(s).is_ok_and(|st| st.version < SAVE_VERSION) {
            anyhow::bail!(crate::project::MADE_BEFORE_041);
        }
        let mut w: WorldState = ron::from_str(s)?;
        let extra = w.dialog_log.len().saturating_sub(DIALOG_LOG_MAX);
        w.dialog_log.drain(..extra);
        Ok(w)
    }
}

#[cfg(test)]
mod tests {

    /// `{speaker}` is the party member who set the event off, else the hero's name; `{player}` stays the hero's.
    #[test]
    fn speaker_is_who_set_the_event_off() {
        let mut w = WorldState { player_name: "Alex".into(), ..Default::default() };
        assert_eq!(w.expand_text("{speaker} and {player}"), "Alex and Alex");
        w.speaker = "Fenwick".into();
        assert_eq!(w.expand_text("{speaker} and {player}"), "Fenwick and Alex");
    }

    /// `{speaker:sir|madam}` follows the speaker's sex, `{sir|madam}` stays the hero's.
    #[test]
    fn speaker_words_follow_the_speakers_sex() {
        let mut w = WorldState { player_name: "Alex".into(), player_sex: Sex::Male, ..Default::default() };
        assert_eq!(w.expand_text("{speaker:sir|madam}, {sir|madam}"), "sir, sir");
        w.speaker = "Edda".into();
        w.speaker_sex = Some(Sex::Female);
        assert_eq!(w.expand_text("Halt, {speaker}! {speaker:sir|ma'am}, {sir|madam}"), "Halt, Edda! ma'am, sir");
    }

    /// The smallest save this version reads (`tests/fixtures/saves/minimal.ron`: its layout and
    /// only the fields without a default) loads with everything else from the defaults; written
    /// again and read back it is the same save.
    #[test]
    fn minimal_save_loads_with_defaults() {
        let s = include_str!("../tests/fixtures/saves/minimal.ron");
        let w = WorldState::from_ron(s).unwrap();
        assert_eq!((w.version, w.current_map.as_str(), w.player_pos), (SAVE_VERSION, "village", (100.0, 200.0)));
        assert_eq!(w.hour, crate::project::default_start_hour());
        assert!(w.player_hp.is_none() && w.quests.is_empty() && w.companions.is_empty());
        // (0.42: no alignment and no god in it: unaligned, none.)
        assert!(w.alignment.is_unaligned() && w.god.is_empty());
        let text = w.to_ron().unwrap();
        assert!(text.contains(&format!("version: {SAVE_VERSION}")));
        assert_eq!(WorldState::from_ron(&text).unwrap().to_ron().unwrap(), text);
        // Without the layout's number, or with an older one: a save of before 0.41.0, refused.
        for old in [s.replace(&format!("version: {SAVE_VERSION},"), ""), s.replace(&format!("version: {SAVE_VERSION},"), "version: 2,")] {
            assert_eq!(WorldState::from_ron(&old).unwrap_err().to_string(), crate::project::MADE_BEFORE_041);
        }
    }

    /// A save without world places loads with nothing known and no journey; one written in the
    /// middle of a journey loads with it.
    #[test]
    fn world_places_and_journeys_are_saved() {
        let old = WorldState::from_ron(&WorldState::default().to_ron().unwrap()).unwrap();
        assert!(old.known_places.is_empty() && old.world_place.is_none() && old.journey.is_none());
        let mut w = WorldState::default();
        assert!(w.know_place("region", "harbour") && !w.know_place("region", "harbour"));
        w.world_place = Some(crate::worldmaps::WorldPlace { world: "region".into(), place: "village".into() });
        w.journey = Some(crate::worldmaps::Journey { world: "region".into(), route: "coast_road".into(), from: "village".into(), to: "harbour".into(), hours: 6.0, done: 2.5, ..Default::default() });
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!((back.known_places, back.world_place, back.journey), (w.known_places.clone(), w.world_place.clone(), w.journey.clone()));
        let def = crate::worldmaps::WorldMapDef { id: "region".into(), places: vec![crate::worldmaps::Place { id: "harbour".into(), known: false, ..Default::default() }, crate::worldmaps::Place { id: "mine".into(), known: false, ..Default::default() }], ..Default::default() };
        assert!(w.knows_place(&def, "harbour") && !w.knows_place(&def, "mine") && !w.knows_place(&def, "nowhere"));
    }

    /// A save without vehicles (in the middle of a journey on foot) loads without them;
    /// one with vehicles owned and a journey by boat keeps them.
    #[test]
    fn vehicles_owned_and_the_journeys_vehicle_are_saved() {
        let mut was = WorldState { world_place: Some(crate::worldmaps::WorldPlace { world: "region".into(), place: "village".into() }), ..Default::default() };
        was.journey = Some(crate::worldmaps::Journey { world: "region".into(), route: "coast_road".into(), from: "village".into(), to: "harbour".into(), hours: 6.0, done: 2.5, rolls: vec![crate::worldmaps::Roll { next: 24.0, ..Default::default() }], ..Default::default() });
        let part2 = was.to_ron().unwrap();
        assert!(!part2.contains("vehicle") && !part2.contains("upkeep"), "{part2}");
        let old = WorldState::from_ron(&part2).unwrap();
        let j = old.journey.as_ref().unwrap();
        assert!(j.vehicle.is_none() && j.done == 2.5 && old.vehicles.is_empty() && old.upkeep_day.is_none() && old.upkeep_paid == 0);
        let mut w = old.clone();
        w.give_vehicle("boat", "region", "village");
        w.give_vehicle("horse", "region", "harbour");
        w.vehicles[0].owed = 2;
        w.upkeep_day = Some(2);
        w.upkeep_paid = 30;
        w.journey.as_mut().unwrap().vehicle = Some(crate::vehicles::JourneyVehicle { vehicle: "boat".into(), owned: true, paid: 12 });
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!((&back.vehicles, back.upkeep_day, back.upkeep_paid, &back.journey), (&w.vehicles, Some(2), 30, &w.journey));
        assert_eq!(back.vehicles_at("region", "village").count(), 1);
        let mut w = back;
        assert!(w.take_vehicle("horse", "region", "village") && w.vehicles.len() == 1 && !w.take_vehicle("horse", "", ""));
    }

    #[test]
    fn conditions_change_checks_and_saves() {
        use crate::srd::{conditions, Condition, ConditionSpec, Mode};
        crate::srd::dice::seed(5);
        let mut w = WorldState::default();
        let plain = w.check("athletics", 10, Mode::Normal, false).unwrap();
        assert!(!plain.dice.contains('/'), "one d20: {}", plain.dice);
        conditions::apply(&mut w.effects, &ConditionSpec::new(Condition::Poisoned, 30.0));
        let poisoned = w.check("athletics", 10, Mode::Normal, false).unwrap();
        assert_eq!(poisoned.mode, Mode::Disadvantage, "two d20s, the lower: {}", poisoned.dice);
        assert_eq!(w.check("athletics", 10, Mode::Advantage, false).unwrap().mode, Mode::Normal, "they cancel out");
        assert_eq!(w.check("con", 10, Mode::Normal, true).unwrap().mode, Mode::Normal, "saves aren't poisoned");
        conditions::apply(&mut w.effects, &ConditionSpec::new(Condition::Stunned, 30.0));
        let dex = w.check("dex", 1, Mode::Normal, true).unwrap();
        assert_eq!(dex.success, Some(false), "stunned: DEX saves fail");
        assert_eq!(w.check("wis", 1, Mode::Normal, true).unwrap().success, Some(true));
        conditions::apply(&mut w.effects, &ConditionSpec::new(Condition::Blinded, 30.0));
        assert_eq!(w.check("perception", 1, Mode::Normal, false).unwrap().success, Some(false), "blinded: sight fails");
        // Saved and loaded again.
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.effects, w.effects);
    }

    /// Checks outside fights: light for sight, a helper, passive values, group checks, contests.
    #[test]
    fn checks_outside_fights() {
        use crate::srd::check::Sight;
        use crate::srd::{Abilities, Mode, StatBlock};
        crate::srd::dice::seed(3);
        let mut w = WorldState::default();
        // WIS 10, no proficiency: passive Perception 10; dim light -5 and disadvantage; darkness fails.
        assert_eq!(w.passive("perception"), Some(10));
        w.training.sight = Sight::Dim;
        assert_eq!(w.passive("perception"), Some(5));
        assert_eq!(w.check("perception", 1, Mode::Normal, false).unwrap().mode, Mode::Disadvantage);
        assert_eq!(w.check("athletics", 1, Mode::Normal, false).unwrap().mode, Mode::Normal, "only sight");
        w.training.sight = Sight::Dark;
        assert_eq!(w.passive("perception"), Some(0));
        assert_eq!(w.check("perception", 1, Mode::Normal, false).unwrap().success, Some(false));
        assert_eq!(w.check("wis", 1, Mode::Normal, true).unwrap().success, Some(true), "saves look at nothing");
        w.training.sight = Sight::Bright;
        assert_eq!(w.passive("nonsense"), None);
        // A companion who knows Athletics helps: advantage, named in the label.
        w.training.help.insert("athletics".into(), "Finn".into());
        let helped = w.check("athletics", 10, Mode::Normal, false).unwrap();
        assert_eq!((helped.mode, helped.label.as_str()), (Mode::Advantage, "Athletics (Finn helps)"));
        assert_eq!(w.passive("athletics"), Some(15), "advantage +5");
        w.training.help.clear();
        // An item's bonus to one skill (Gloves of Thievery): in the modifier and named in the label, not on others.
        let plain = w.check("sleight-of-hand", 10, Mode::Normal, false).unwrap().modifier;
        w.training.check_bonus.push(("sleight-of-hand".into(), 5, "Gloves of Thievery".into()));
        let gloved = w.check("sleight-of-hand", 10, Mode::Normal, false).unwrap();
        assert_eq!((gloved.modifier, gloved.label.as_str()), (plain + 5, "Sleight of Hand (+5 Gloves of Thievery)"));
        assert_eq!(w.check("stealth", 10, Mode::Normal, false).unwrap().label, "Stealth");
        w.training.check_bonus.clear();
        // Group checks: the hero (STR 30) and two who never make it (STR 1) at DC 15: 1 of 3 fails,
        // the hero with one of them (1 of 2) succeeds.
        w.abilities = Abilities([30, 10, 10, 10, 10, 10]);
        let weak = StatBlock { abilities: Abilities([1, 10, 10, 10, 10, 10]), ..Default::default() };
        let two = [("A".to_string(), weak.clone()), ("B".to_string(), weak.clone())];
        assert!(!w.group_check("athletics", 15, &two));
        assert_eq!(w.last_check.as_ref().unwrap().success, Some(false));
        assert!(w.group_check("athletics", 15, &two[..1]));
        assert!(w.rolls.iter().any(|r| r.label == "A: Athletics"), "companions' rolls in the log");
        // Contests: STR 30 against STR 1 always wins; the other way round never.
        assert!(w.contest("athletics", "Brom", &weak, ""));
        w.abilities = Abilities([1, 10, 10, 10, 10, 10]);
        let strong = StatBlock { abilities: Abilities([30, 10, 10, 10, 10, 10]), ..Default::default() };
        assert!(!w.contest("athletics", "Brom", &strong, ""));
        assert!(w.rolls.last().is_some_and(|r| r.label == "Brom: Athletics" && r.success.is_none()));
        assert!(!w.contest("athletics", "Brom", &strong, "nonsense"));
    }

    #[test]
    fn dropped_piles() {
        let mut w = WorldState::default();
        let (a, new_a) = w.add_dropped("village", "apple", 2, 100.0, 100.0, 16.0);
        // Same item close by joins the pile; another item or far away makes a new one.
        assert_eq!(w.add_dropped("village", "apple", 3, 105.0, 100.0, 16.0), (a, false));
        let (b, new_b) = w.add_dropped("village", "sword", 1, 100.0, 100.0, 16.0);
        assert!(new_a && new_b && a != b && a >= DROPPED_UID_BASE);
        assert_eq!(w.dropped["village"][0].count, 5);
        w.set_dropped_count("village", a, 1);
        assert_eq!(w.dropped["village"][0].count, 1);
        w.set_dropped_count("village", a, 0);
        w.set_dropped_count("village", b, 0);
        assert!(!w.dropped.contains_key("village"));
        // Piles survive a save / load round trip.
        w.add_dropped("forest", "coin", 7, 1.0, 2.0, 16.0);
        let back: WorldState = ron::from_str(&ron::to_string(&w).unwrap()).unwrap();
        assert_eq!(back.dropped["forest"][0].count, 7);
        assert_eq!(back.next_drop, w.next_drop);
    }

    #[test]
    fn left_behind_loot_goes_a_day_later_and_quest_items_stay() {
        let mut w = WorldState::default();
        let mine = w.add_dropped("forest", "coin", 2, 100.0, 100.0, 16.0).0;
        // Loot joins loot (the later time kept), never the player's pile beside it.
        let loot = w.add_dropped_at("forest", ItemStack::new("coin", 3), (104.0, 100.0), 16.0, Some(10.0)).0;
        assert_ne!(mine, loot);
        assert_eq!(w.add_dropped_at("forest", ItemStack::new("coin", 1), (100.0, 104.0), 16.0, Some(11.0)), (loot, false));
        let note = w.add_dropped_at("forest", ItemStack::new("note", 1), (90.0, 100.0), 16.0, Some(10.0)).0;
        let far = w.add_dropped_at("village", ItemStack::new("bone", 1), (0.0, 0.0), 16.0, Some(10.0)).0;
        // A day after the later time: the loot goes on every map, the quest item and the
        // player's coins stay; only the map being played says which of its piles went.
        assert!(w.decay_ground_loot(34.9, 24.0, |i| i == "note", "forest").is_empty());
        assert_eq!(w.decay_ground_loot(35.0, 24.0, |i| i == "note", "forest"), vec![loot]);
        let left: Vec<u32> = w.dropped["forest"].iter().map(|p| p.uid).collect();
        assert_eq!(left, vec![mine, note]);
        assert!(!w.dropped.contains_key("village"), "{far} went too");
        // 0 hours: left-behind loot never goes.
        w.add_dropped_at("forest", ItemStack::new("bone", 1), (0.0, 0.0), 16.0, Some(0.0));
        assert!(w.decay_ground_loot(1000.0, 0.0, |_| false, "forest").is_empty());
        // Saved and loaded with its time; a pile of an older save has none (it stays).
        let back: WorldState = ron::from_str(&ron::to_string(&w).unwrap()).unwrap();
        assert_eq!(back.dropped["forest"].last().unwrap().loot_at, Some(0.0));
        let old: WorldState = ron::from_str("(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"forest\", player_pos: (0.0, 0.0), player_facing: Down, dropped: {\"forest\": [(uid: 1610612736, item: \"coin\", count: 1, x: 0.0, y: 0.0)]})").unwrap();
        assert_eq!(old.dropped["forest"][0].loot_at, None);
        assert!(old.corpses.is_empty());
    }

    #[test]
    fn corpses_keep_their_contents_until_taken_away() {
        let mut w = WorldState::default();
        assert_eq!(w.next_corpse_uid("forest"), CORPSE_UID_BASE);
        let c = Corpse { uid: w.next_corpse_uid("forest"), of: 12, def: "giant-rat".into(), x: 48.0, y: 80.0, at: 7.5, ..Default::default() };
        w.corpses.entry("forest".into()).or_default().push(c.clone());
        w.containers.entry("forest".into()).or_default().insert(c.uid, Inventory::with_stacks(4, &[ItemStack::new("coin", 3), ItemStack::new("rat_tail", 1)], Default::default()));
        assert_eq!(w.next_corpse_uid("forest"), CORPSE_UID_BASE + 1);
        assert_eq!(w.corpse_items("forest", c.uid), Some(4));
        assert_eq!(w.corpse_items("forest", c.uid + 1), None);
        // Saved and loaded: the corpse, its time and what it holds.
        let back: WorldState = ron::from_str(&ron::to_string(&w).unwrap()).unwrap();
        assert_eq!(back.corpses["forest"], vec![c.clone()]);
        assert_eq!(back.corpse_items("forest", c.uid), Some(4));
        // Taken away with what it held; nothing of it is left.
        let (gone, held) = w.remove_corpse("forest", c.uid).unwrap();
        assert_eq!((gone, held), (c, vec![ItemStack::new("coin", 3), ItemStack::new("rat_tail", 1)]));
        assert!(w.corpses.is_empty() && w.containers.is_empty());
    }

    #[test]
    fn placed_furniture() {
        let mut w = WorldState::default();
        let a = w.add_furniture("home", "chest", "chest_item", 48.0, 80.0);
        let b = w.add_furniture("home", "chair", "chair_item", 80.0, 80.0);
        assert!(a >= FURNITURE_UID_BASE && b == a + 1 && b < DROPPED_UID_BASE);
        // Its saved state and contents go with it when it is picked up.
        w.entities.entry("home".into()).or_default().insert(a, EntityState { active: true, x: 48.0, y: 80.0, facing: Facing::Down, count: None, unlocked: false, state: Some("open".into()), patrol: None, schedule_off: false, changed_at: None, planted: None, faction: None, hp: None, carrying: None, in_chasm: None });
        w.containers.entry("home".into()).or_default().insert(a, Inventory::new(4));
        assert_eq!(w.remove_furniture("home", a).map(|f| f.prop), Some("chest".to_string()));
        assert!(!w.entities["home"].contains_key(&a) && !w.containers["home"].contains_key(&a));
        assert!(w.remove_furniture("home", a).is_none());
        w.remove_furniture("home", b);
        assert!(!w.furniture.contains_key("home"));
        // A new piece never reuses a uid.
        assert_eq!(w.add_furniture("home", "rug", "rug_item", 0.0, 0.0), b + 1);
    }

    use super::*;

    #[test]
    fn equipment_counts_and_takes() {
        let mut w = WorldState::default();
        w.give_item("sword", 1);
        w.equipment.weapon = Some(ItemStack::new("sword", 1));
        assert_eq!(w.item_count("sword"), 2);
        assert_eq!(w.take_item("sword", 2), 2);
        assert!(w.equipment.weapon.is_none() && w.inventory.is_empty());
        // A save without `equipment` loads with nothing equipped.
        let old: WorldState = ron::from_str(r#"(flags: [], vars: {}, inventory: (slots: [Some((item: "bow", count: 1))]), entities: {}, fired: [], current_map: "m", player_pos: (0.0, 0.0), player_facing: Down)"#).unwrap();
        assert!(old.equipment.weapon.is_none() && old.inventory.count("bow") == 1);
        // Saves without experience and levels start at level 1 without XP.
        assert_eq!((old.xp, old.player_level()), (0, 1));
        assert!(old.effects.is_empty() && old.bestiary.is_empty() && old.dialog_log.is_empty());
        let mut w = WorldState { xp: 250, level: 3, ..Default::default() };
        crate::srd::conditions::apply(&mut w.effects, &crate::srd::ConditionSpec::new(crate::srd::Condition::Poisoned, 12.5));
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!((back.xp, back.player_level()), (250, 3));
        assert_eq!(back.effects, w.effects);
        let w = WorldState { bestiary: [("slime".to_string(), 4)].into(), ..Default::default() };
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!((back.defeated("slime"), back.defeated("goblin")), (4, 0));
    }

    #[test]
    fn classes_have_their_levels() {
        // A save with one class: every level is the class's.
        let old: WorldState = ron::from_str(r#"(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: "m", player_pos: (0.0, 0.0), player_facing: Down, level: 4, class: Some((class: "fighter")), levelups: [(who: "player", level: 4)])"#).unwrap();
        assert_eq!(old.class_levels().iter().map(|(c, l)| (c.class.as_str(), *l)).collect::<Vec<_>>(), vec![("fighter", 4)]);
        assert!(old.more_classes.is_empty() && old.levelups[0].class.is_empty());
        // Classes taken later have their own levels; the first has the rest.
        let mut w = old.clone();
        w.level = 6;
        w.more_classes.push(crate::classes::HeroClass { class: "wizard".into(), level: 2, ..Default::default() });
        assert_eq!((w.class_level("fighter"), w.class_level("wizard"), w.class_level("cleric"), w.player_level()), (4, 2, 0, 6));
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.more_classes, w.more_classes);
    }

    #[test]
    fn weather_overrides_are_saved() {
        use crate::map::{Weather, WeatherKind};
        let old: WorldState = ron::from_str(r#"(flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: "m", player_pos: (0.0, 0.0), player_facing: Down)"#).unwrap();
        assert!(old.weather.is_empty(), "saves from before weather load");
        let mut w = WorldState::default();
        w.weather.insert("forest".into(), Weather::new(WeatherKind::Rain, 0.8));
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.weather.get("forest"), Some(&Weather::new(WeatherKind::Rain, 0.8)));
    }

    #[test]
    fn dialog_log_keeps_the_newest_lines() {
        let mut w = WorldState::default();
        w.log_dialog("Bob", "  ", false);
        assert!(w.dialog_log.is_empty(), "empty text is not logged");
        for i in 0..DIALOG_LOG_MAX + 5 {
            w.log_dialog("Bob", &format!("line {i}"), false);
        }
        w.log_dialog("Alex", "Yes", true);
        assert_eq!(w.dialog_log.len(), DIALOG_LOG_MAX);
        assert_eq!(w.dialog_log[0].text, "line 6");
        assert_eq!(w.dialog_log.last().unwrap(), &LogLine { speaker: "Alex".into(), text: "Yes".into(), answer: true });
        // Saved and loaded; an over-long log (older versions, edited saves) is trimmed on load.
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.dialog_log, w.dialog_log);
        let mut long = w.clone();
        long.dialog_log.extend(w.dialog_log.iter().take(50).cloned());
        assert_eq!(WorldState::from_ron(&long.to_ron().unwrap()).unwrap().dialog_log.len(), DIALOG_LOG_MAX);
    }

    #[test]
    fn money_is_a_purse_coins_go_into() {
        let mut w = WorldState { coins: vec![("pp".into(), 1000), ("coin".into(), 100), ("ep".into(), 50), ("sp".into(), 10), ("cp".into(), 1)], ..Default::default() };
        // Coins given go into the purse, not the bag.
        w.give_item("coin", 1);
        w.give_item("sp", 12);
        w.give_item("cp", 5);
        assert_eq!((w.money_cp(), w.money, w.inventory.used_slots()), (225, 225, 0));
        assert!(!w.pay_cp(300), "short: nothing taken");
        assert_eq!(w.money_cp(), 225);
        assert!(w.pay_cp(200));
        assert_eq!(w.money_cp(), 25);
        // A coin asked for by its id: what the purse could pay, taken from it.
        w.give_cp(1000);
        assert_eq!((w.item_count("coin"), w.item_count("sp")), (10, 102));
        assert_eq!(w.take_item("coin", 3), 3);
        assert_eq!(w.money_cp(), 725);
        assert_eq!(w.take_item("pp", 1), 0, "the purse can't pay a platinum piece");
        // Coins that reached the bag another way (a pile picked up, an old save) are banked.
        w.inventory.add("sp", 7);
        w.inventory.add("rope", 1);
        assert_eq!(w.bank_coins(), 70);
        assert_eq!((w.money, w.inventory.count("sp"), w.inventory.count("rope")), (795, 0, 1));
    }

    #[test]
    fn inventory_and_save_roundtrip() {
        let mut w = WorldState::default();
        w.give_item("coin", 3);
        assert_eq!(w.take_item("coin", 5), 3);
        assert_eq!(w.item_count("coin"), 0);
        assert!(w.inventory.is_empty());
        w.set_flag("a", true);
        w.set_var("x", -4);
        w.set_entity_state(
            "village",
            7,
            EntityState { active: false, x: 1.0, y: 2.0, facing: Facing::Up, count: None, unlocked: true, state: Some("open".into()), patrol: None, schedule_off: false, changed_at: Some(30.0), planted: None, faction: None, hp: Some(7), carrying: Some("crate".into()), in_chasm: Some((4, 5)) },
        );
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert!(back.flag("a"));
        assert_eq!(back.var("x"), -4);
        assert_eq!(back.entity_state("village", 7).unwrap().carrying.as_deref(), Some("crate"));
        // (A character at the bottom of a chasm stays there; the hero too.)
        assert_eq!(back.entity_state("village", 7).unwrap().in_chasm, Some((4, 5)));
        assert_eq!(back.in_chasm, None);
        w.in_chasm = Some((9, 3));
        assert_eq!(WorldState::from_ron(&w.to_ron().unwrap()).unwrap().in_chasm, Some((9, 3)));
        let old: EntityState = ron::from_str("(active: true, x: 1.0, y: 2.0, facing: Down)").unwrap();
        assert!(old.in_chasm.is_none() && !ron::to_string(&old).unwrap().contains("in_chasm"));
    }

    #[test]
    fn entity_states_of_old_saves_follow_their_schedule() {
        let old: EntityState = ron::from_str("(active: true, x: 1.0, y: 2.0, facing: Down)").unwrap();
        assert!(!old.schedule_off);
        let off = EntityState { schedule_off: true, ..old.clone() };
        let text = ron::to_string(&off).unwrap();
        assert_eq!(ron::from_str::<EntityState>(&text).unwrap(), off);
        assert!(!ron::to_string(&old).unwrap().contains("schedule_off"), "only written when stopped");
    }

    /// Members get numbers nobody had before: those of a save without them in their order, the dead ones too, one who
    /// joins after another left a new one.
    #[test]
    fn members_are_numbered_once() {
        let member = |uid: u32| Companion { map: "village".into(), uid, ..Default::default() };
        let mut w = WorldState { companions: vec![member(1), member(2)], ..Default::default() };
        w.dead.push(DeadMember { member: member(3), ..Default::default() });
        w.number_members();
        assert_eq!(w.companions.iter().map(|c| c.number).collect::<Vec<_>>(), [Some(0), Some(1)]);
        assert_eq!((w.dead[0].member.number, w.next_member), (Some(2), 3));
        w.companions.remove(1);
        w.companions.push(member(2));
        w.companions[1].concentration = Some(("bless@1342177283".into(), 30.0));
        w.number_members();
        assert_eq!((w.companions[0].number, w.companions[1].number, w.next_member), (Some(0), Some(3), 4));
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!((back.companions, back.next_member), (w.companions, 4));
    }

    #[test]
    fn companions_in_saves() {
        // A save without companions (all older ones) loads with none.
        let old = WorldState::default().to_ron().unwrap();
        assert!(!old.contains("companions"));
        assert!(WorldState::from_ron(&old).unwrap().companions.is_empty());
        let mut w = WorldState::default();
        w.companions.push(Companion { map: "village".into(), uid: 22, name: "guard".into(), hp: Some(5), down: None, order: Order::Defend, post: Some([100.0, 200.0]), ..Default::default() });
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.companions, w.companions);
        assert!(back.is_companion("village", 22) && !back.is_companion("forest", 22));
        // Companions saved before they could be knocked down are on their feet.
        let c: Companion = ron::from_str(r#"(map: "village", uid: 22, name: "guard", hp: Some(5))"#).unwrap();
        assert_eq!(c.down, None);
        let mut down = c.clone();
        down.down = Some([272.0, 590.0]);
        assert_eq!(ron::from_str::<Companion>(&ron::to_string(&down).unwrap()).unwrap(), down);
        assert!(!ron::to_string(&c).unwrap().contains("down"));
        // ... and follow with the Attack order.
        assert_eq!((c.order, c.post), (Order::Attack, None));
        assert!(!ron::to_string(&c).unwrap().contains("order"));
    }

    #[test]
    fn tool_slot_in_saves() {
        // Saves from before the Tool slot have no "tool" field.
        let old: Equipment = ron::from_str("(head: None, body: None, weapon: Some((item: \"sword\", count: 1)), offhand: None)").unwrap();
        assert_eq!(old.get(EquipSlot::Tool), None);
        let mut eq = old.clone();
        *eq.slot_mut(EquipSlot::Tool) = Some(ItemStack::new("fishing_rod", 1));
        let back: Equipment = ron::from_str(&ron::to_string(&eq).unwrap()).unwrap();
        assert_eq!(back.item(EquipSlot::Tool), Some("fishing_rod"));
        assert_eq!(back.count("fishing_rod"), 1, "tools count as owned");
        assert!(!ron::to_string(&old).unwrap().contains("tool"), "no tool, nothing written");
        assert_eq!(EquipSlot::parse("tool"), Some(EquipSlot::Tool));
    }

    #[test]
    fn back_slot_in_saves() {
        // Saves from before backpacks have no "back" field, and none is written without one.
        let old: Equipment = ron::from_str("(head: None, body: None, weapon: None, offhand: None)").unwrap();
        assert_eq!(old.get(EquipSlot::Back), None);
        assert!(!ron::to_string(&old).unwrap().contains("back"));
        let mut eq = old;
        *eq.slot_mut(EquipSlot::Back) = Some(ItemStack::new("small_backpack", 1));
        let again: Equipment = ron::from_str(&ron::to_string(&eq).unwrap()).unwrap();
        assert_eq!(again.item(EquipSlot::Back), Some("small_backpack"));
        assert_eq!(EquipSlot::parse("backpack"), Some(EquipSlot::Back));
    }
}

#[cfg(test)]
mod day_tests {
    use super::*;

    #[test]
    fn days_pass_with_the_clock() {
        // Saves from before days: day 0, entity states without a change time.
        let mut w = WorldState { hour: 22.5, ..Default::default() };
        w.day = 7;
        let ron = w.to_ron().unwrap().replace("    day: 7,\n", "");
        assert!(!ron.contains("day:"), "{ron}");
        let old = WorldState::from_ron(&ron).unwrap();
        assert_eq!((old.day, old.hour), (0, 22.5));
        let st: EntityState = ron::from_str("(active: true, x: 1.0, y: 2.0, facing: Down)").unwrap();
        assert_eq!(st.changed_at, None);
        let mut w = old;
        w.advance_hours(3.0);
        assert_eq!((w.day, w.hour), (1, 1.5));
        w.advance_hours(72.0);
        assert_eq!((w.day, w.hour), (4, 1.5));
        assert_eq!(w.total_hours(), 97.5);
        let back = WorldState::from_ron(&w.to_ron().unwrap()).unwrap();
        assert_eq!(back.day, 4);
    }
}

/// A place a spell marked (`SpellPart::Travel` with `mark`): the map and the spot in world pixels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MarkedPlace {
    pub map: String,
    pub x: f32,
    pub y: f32,
}

fn is_zero_i32(n: &i32) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}
