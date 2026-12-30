//! The parts of a save ([`WorldState`]): each what one side of the adventure keeps, so it is read, tested and handed on by
//! itself. A field a save doesn't have is its default, whole parts too; what isn't saved says so.

use super::*;

/// Where the hero is.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Place {
    /// The map it is on, and its feet there in world pixels.
    pub map: String,
    pub pos: (f32, f32),
    pub facing: Facing,
    /// The hero lies at the bottom of a chasm on this map (since 0.43): the tile of the rim they
    /// fell from, where they climb out to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_chasm: Option<(i32, i32)>,
    /// The music that plays outside fights when it isn't the map's own (since 0.45): a *Play music*'s, or the last map's on a
    /// map without music; `""` = silence. Unset: the map's own. It plays again when the game is loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<String>,
}

/// The world's time, and what was settled at which.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Clock {
    /// Time of day in hours (0..24), advanced while playing.
    #[serde(default = "crate::project::default_start_hour")]
    pub hour: f32,
    /// Days passed since the game began (the clock wrapping past midnight, sleeping).
    pub day: u32,
    /// The last dawn the charged items regained charges at (days since the start, from 6:00).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_dawn: Option<i64>,
    /// Total play time in seconds.
    pub play_time: f64,
    /// Seconds of play as the short limits of revival magic count them (Revivify's minute, 0.44): the real seconds
    /// played outside fights (none under an open window), six a round in one.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub play_clock: f64,
}

/// Who the hero is and what only the hero has ([`WorldState::hero`] is what every member of the party has too).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct HeroPerson {
    /// The player character's name and sex, chosen in the character creator.
    pub name: String,
    pub sex: Sex,
    /// The player's race (`races::RaceDef`; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub race: String,
    /// The race of the player's subrace (`dwarf` for a hill dwarf; "" = none): *Player race*
    /// conditions match it too.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub race_parent: String,
    /// The hero's background (`backgrounds::BackgroundDef`; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub background: String,
    /// The hero's alignment (0.42: the creator's step, the action *Set alignment*,
    /// `set_alignment()`); unaligned = none chosen.
    #[serde(skip_serializing_if = "crate::alignment::Alignment::is_unaligned")]
    pub alignment: crate::alignment::Alignment,
    /// The god the hero worships (`gods::GodDef`, 0.42; "" = none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub god: String,
    /// The look chosen in the character creator (figure and colours).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::defs::Appearance>,
    /// The faction the player joined (*Set faction* on "player"); "" = their race's, else the
    /// player character's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub faction: String,
    /// The prop the player carries in both hands ("" = none; `Action::Carry`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub carrying: String,
    /// Languages the hero speaks (`common`, `dwarvish`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub languages: BTreeSet<String>,
    /// Damage types the hero resists (`poison`, `fire`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub resistances: BTreeSet<String>,
    /// The creator's racial choices: choice id -> the picked options (`draconic-ancestry` ->
    /// `["draconic-ancestry-red"]`, the high elf's cantrip, the background's languages).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, Vec<String>>,
    /// The hero's ability scores (SRD 5.2.1), STR to CHA.
    pub abilities: crate::srd::Abilities,
    /// The hero's own ability scores while items or buffs raise `abilities` (a Belt of Giant
    /// Strength); None = `abilities` are their own. Change scores through
    /// [`WorldState::base_abilities_mut`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability_base: Option<crate::srd::Abilities>,
    /// What the hero is proficient in: skills (`stealth`), tools (`thieves-tools`), saving throws
    /// (`save:dex`); see [`crate::srd::abilities::proficiency_id`].
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub proficiencies: BTreeSet<String>,
    /// What the class adds to checks (computed from the class; not saved).
    #[serde(skip)]
    pub training: crate::srd::check::Training,
    /// Feats given to the hero outside its class's choices (`give_feat`), with what was chosen
    /// with them; the feats of its level-ups are in `class` (`feat:<id>` picks).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub feats: Vec<crate::feats::TakenFeat>,
    /// What the game's creator set for the hero in the player character's stat block (a new
    /// game without the character creator) that the hero's rules don't derive (empty = nothing).
    #[serde(skip_serializing_if = "HeroOwn::is_empty")]
    pub own: HeroOwn,
    /// The player definition's clothing was put on (saves from before clothing get it once).
    pub dressed: bool,
    /// When the hero's last long rest ended (game hours since the start): one long rest in 24
    /// hours gives its benefits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_long_rest: Option<f64>,
    /// The total of the hero's last search (the action bar's Search; not saved).
    #[serde(skip)]
    pub last_search: Option<i64>,
}

/// The party beside the hero: its members, who leads, who died or waits, and its purse.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyState {
    /// Characters following the player, in the order they joined.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Companion>,
    /// The number the next member who joins is given ([`Companion::number`], 0.45).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub next_member: u32,
    /// The party member who leads outside fights (0.44): its key `map:uid` (where it is placed, as
    /// [`WorldState::member_key`] writes it); "" = the hero. A member who leaves the party, dies or goes down hands
    /// the lead back to the hero.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub leader: String,
    /// The party's formation (0.44): the one it walks in and the player's two own ones (`formation.rs`).
    #[serde(skip_serializing_if = "crate::formation::PartyFormation::is_default")]
    pub formation: crate::formation::PartyFormation,
    /// The leader's name, stat block and conditions for the checks made for the party ([`WorldState::lead_check`]):
    /// set by the game every frame outside fights while a member who leads is on the map, else `None` (the hero's
    /// own); not saved.
    #[serde(skip)]
    pub leading: Option<Leading>,
    /// The party members who died (0.44), in the order they died: no members any more (the party's size, the
    /// experience, the lead), but who they were is kept, for the magic that brings them back, with or without their body.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dead: Vec<DeadMember>,
    /// Characters waiting for the party away from where they are placed (0.44): sent by a script (`wait_at`), or a
    /// member of the player's own who left the party where it stood. Each stands there (its schedule off) until it
    /// joins again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
    /// The party members the player made on the step *Your party* (0.44): each a character definition of the
    /// game's own, placed nowhere (its key is `@own:N`, [`OWN_MAP`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_members: Vec<OwnMember>,
    /// The party's stores by name (0.48, `open_store`: *Secret Chest*, *Demiplane*): bags that lie on no map, opened from anywhere.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub stores: BTreeMap<String, Inventory>,
    /// Level-ups waiting for their choices (the level-up window): "player" or a companion's uid.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub levelups: Vec<PendingLevel>,
    /// The hero's purse in copper pieces (shown on the character sheet). Coins reaching the bag
    /// are added to it ([`WorldState::bank_coins`]); until 0.32 the coins were bag items.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub money: u32,
    /// The project's coins: (item id, worth in cp), the most valuable first (set by the game from
    /// the definitions; not saved). Money is what these add up to.
    #[serde(skip)]
    pub coins: Vec<(String, u32)>,
}

/// How far the story is: flags and variables, what ran, quests, what is remembered.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Story {
    pub flags: BTreeSet<String>,
    pub vars: BTreeMap<String, i64>,
    /// Text variables (*Input text*, `set_text`): shown by `{name}` placeholders like number
    /// variables (a text variable wins over a number variable of the same name).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, String>,
    /// Running timers (*Start timer*), by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub timers: BTreeMap<String, crate::timers::Timer>,
    /// Keys of `once` triggers that already fired.
    pub fired: BTreeSet<String>,
    /// quest id -> progress (started quests only).
    pub quests: BTreeMap<String, crate::quest::QuestProgress>,
    /// Quests cancelled before they were started (0.46: their giver died): nothing starts them any more.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub quests_closed: BTreeSet<String>,
    /// The player's standing with factions that changed (others start from the attitude table).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub standing: BTreeMap<String, i32>,
    /// Bestiary: character definition id -> how many the player has defeated.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bestiary: BTreeMap<String, u32>,
    /// The last dialog lines (oldest first, at most [`DIALOG_LOG_MAX`]) for the journal.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dialog_log: Vec<LogLine>,
}

/// The world maps: the places known, the journey, the vehicles.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct TravelState {
    /// The places of world maps discovered in play, by world map (places known from the start
    /// aren't listed).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub known_places: BTreeMap<String, BTreeSet<String>>,
    /// Where the party is on a world map: the place it last travelled to, or left a map by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<crate::worldmaps::WorldPlace>,
    /// The places spells marked (`SpellPart::Travel` with `mark`: Word of Recall's sanctuary), by spell id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub marked_places: BTreeMap<String, MarkedPlace>,
    /// The journey under way on a world map (a game saved in the middle of one goes on with it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journey: Option<crate::worldmaps::Journey>,
    /// The vehicles the party owns and where each lies (0.38).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub vehicles: Vec<crate::vehicles::OwnedVehicle>,
    /// The last day whose upkeep of waiting vehicles was settled (the rules' *Upkeep of vehicles*).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upkeep_day: Option<u32>,
    /// What the party paid for its vehicles' upkeep so far, in copper pieces.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub upkeep_paid: u32,
}

/// A character that turned hostile to the party (attacked, or by an event): how long, and whether it fled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Turned {
    /// The world's hours ([`WorldState::game_hours`]) until it is calm again.
    pub until: f64,
    /// It left its map in flight: the world's hours when it is back (0 = it didn't).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub back: f64,
}

/// What changed on the maps, by map name.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MapsState {
    /// map name -> entity uid -> state
    pub entities: BTreeMap<String, BTreeMap<u32, EntityState>>,
    /// NPCs whose equipment or carried items changed (scripts, actions): map -> uid -> items.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub npc_items: BTreeMap<String, BTreeMap<u32, NpcItems>>,
    /// Spells characters learned, by where they are placed ("map/uid"): companions cast them.
    /// Kept when a companion is dismissed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub npc_spells: BTreeMap<String, Vec<String>>,
    /// The characters knocked out in fights instead of killed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub knocked_out: Vec<KnockedOut>,
    /// The characters turned hostile (0.46), by where they are placed ("map/uid"), with the hours it lasts
    /// (`runtime/nerve.rs`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub turned: BTreeMap<String, Turned>,
    /// map -> entity uid -> contents of containers that have been opened.
    pub containers: BTreeMap<String, BTreeMap<u32, Inventory>>,
    /// map -> entity uid -> current stock of merchants the player traded with.
    pub shops: BTreeMap<String, BTreeMap<u32, Vec<crate::defs::ShopEntry>>>,
    /// map -> items the player dropped there (they stay until picked up again).
    pub dropped: BTreeMap<String, Vec<DroppedItem>>,
    /// Counter for the uids of dropped items (see [`DROPPED_UID_BASE`]).
    pub next_drop: u32,
    /// map -> the corpses lying there (what each holds is in `containers` under its uid). A
    /// corpse goes when the hero leaves its map or its time is up, and what it still holds then
    /// lies on the ground (`dropped`, as left-behind loot).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub corpses: BTreeMap<String, Vec<Corpse>>,
    /// map -> spawner zone uid -> characters defeated for good (`Respawn::Never`).
    pub spawner_kills: BTreeMap<String, BTreeMap<u32, u32>>,
    /// spawner or encounter zone uid of the map the game was saved on -> who of its group was left: loading resumes
    /// there, it isn't an entering that brings the group back.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spawners_here: BTreeMap<u32, SpawnerLeft>,
    /// map -> spawner zones switched off by name ("" = all of the map's spawners).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spawners_off: BTreeMap<String, std::collections::BTreeSet<String>>,
    /// The traps' states (found, disarmed, sprung) by `map/uid` of their zone or prop.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub traps: BTreeMap<String, crate::srd::traps::TrapState>,
    /// Maps the player owns (`set_home`): furniture can be placed there.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub homes: BTreeSet<String>,
    /// map -> furniture the player placed there (a prop each, see [`FURNITURE_UID_BASE`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub furniture: BTreeMap<String, Vec<PlacedFurniture>>,
    /// Counter for the uids of placed furniture.
    pub next_furniture: u32,
    /// Fog of war: explored tiles per map (only maps with fog of war).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub explored: BTreeMap<String, crate::fog::Explored>,
    /// Weather set by actions / scripts, by map name (overrides the map's own weather).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub weather: BTreeMap<String, crate::map::Weather>,
    /// The wind set by actions / scripts, by map name (overrides the map's own wind; 0.42).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub wind: BTreeMap<String, crate::map::Wind>,
    /// The insides of buildings (maps lit *Indoors*) as the hero last saw them, by map name:
    /// whether a light burned in them (a lamp, a candle, a hearth: a prop with a light in its
    /// state). A building whose door leads to one that was left dark keeps its windows dark at
    /// night; one not in here glows by the hour.
    /// (Since the windows follow the clock too: a lamp whose state follows the clock counts in
    /// [`WorldState::lit_hours`], not here.)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lit_inside: BTreeMap<String, bool>,
    /// The insides of [`WorldState::lit_inside`] with lamps whose state follows the clock, by map
    /// name: the hours ([from, to), as a prop state's) when one of them burns, so a house's windows
    /// outside follow them through the night without the hero going in again.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lit_hours: BTreeMap<String, Vec<[f32; 2]>>,
    /// The maps the ways out of each inside of [`WorldState::lit_inside`] lead to (its portals and
    /// transitions), by map name, as the hero last saw them: a building's floors (its upper floors,
    /// its cellar) are the insides its door's map leads to, and its windows glow while a light burns
    /// on any of them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub inside_ways: BTreeMap<String, BTreeSet<String>>,
}

/// The rolls made.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct DiceLog {
    /// The roll log: the last [`crate::srd::check::LOG_LEN`] rolls, newest last.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<crate::srd::RollRecord>,
    /// The last check or saving throw (*Check passed*); not saved.
    #[serde(skip)]
    pub last_check: Option<crate::srd::RollRecord>,
    /// Rolls made so far in this session (the game shows the new ones); not saved.
    #[serde(skip)]
    pub roll_count: u64,
}

/// What events and scripts put on the screen until they take it away.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct OnScreen {
    /// *Tint screen* and *Fade out*: colours over the whole screen.
    #[serde(skip_serializing_if = "crate::screen_fx::ScreenFx::is_empty")]
    pub screen: crate::screen_fx::ScreenFx,
    /// Pictures of *Show picture* by layer (1 to 100), moves in progress included.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pictures: BTreeMap<u32, crate::pictures::Picture>,
    /// HUD elements scripts set (`hud_text`, `hud_image`, `hud_bar`), by id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hud: BTreeMap<String, crate::script_ui::HudElement>,
}

/// What scripts and rules asked of the game, taken once they are done. Not saved.
#[derive(Clone, Debug, Default)]
pub struct Asks {
    /// `wait_at(target, map, spawn)` of scripts: the game sends the character there once the script is done; not saved.
    pub waits: Vec<WaitAsk>,
    /// `revive(name, hp)` of scripts: the dead members' names and hit points (0 = all) the game brings back once the
    /// script is done; not saved.
    pub revivals: Vec<(String, i32)>,
    /// A script asked to walk one of the party alone (`walk_alone(name)`: "player" = the hero) or the whole party
    /// again (`walk_together()`: ""): the game takes it in its next frame (`runtime/walking.rs`); not saved.
    pub walk: Option<String>,
    /// A window a script asked to open or close (`window_open`); the game takes it after the
    /// call. Not saved.
    pub window: Option<crate::script_ui::WindowRequest>,
    /// The store a script asked to open (`open_store`): the game shows it once the running event is over; not saved.
    pub store: Option<StoreAsk>,
    /// A script took something from the ground (`fetch_item`): the piles lying on this map are looked at again; not saved.
    pub piles: bool,
    /// Heroic Inspiration was just spent (the game says so and clears it); not saved.
    pub inspiration_spent: bool,
    /// Whom a script just gave Heroic Inspiration, as scripts name them ("player", a member's name): the game says so and
    /// clears it; not saved.
    pub inspiration_given: Vec<String>,
}

/// Who set the running event off, as `{speaker}` says it. Not saved.
#[derive(Clone, Debug, Default)]
pub struct SpeakerName {
    /// The name of the party member who set the running event off, as players read it (`{speaker}`, 0.44): the game
    /// sets it for each action it runs; "" = the hero (or nobody in particular). Not saved.
    pub name: String,
    /// That member's sex (`{speaker:sir|madam}`); None = the hero's. Not saved.
    pub sex: Option<Sex>,
}

impl Clock {
    /// A save that says no time is at the hour a new game starts at.
    pub(super) fn at_start() -> Clock {
        Clock { hour: crate::project::default_start_hour(), ..Default::default() }
    }
}
