//! A project directory: config, definitions, maps and scripts.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::defs::Database;
use crate::map::{io as map_io, Map};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProjectConfig {
    pub name: String,
    /// The version of R(ust)PG that wrote the file (written by the editor whenever it saves the
    /// settings).
    #[serde(default, serialize_with = "write_engine_version")]
    pub engine_version: String,
    /// The number of the project's format (written by the editor whenever it saves the settings). A project with a lower
    /// one, or without it, was made before 0.45.0 and is refused.
    #[serde(default, serialize_with = "write_format")]
    pub format: u32,
    /// What tells this project from every other, whatever its file is called and wherever it lies (made by the editor):
    /// the folder its play-tests' save games are kept in is named after it. Empty in a project kept as a folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Always [`TILE_SIZE`].
    #[serde(default = "default_tile_size")]
    pub tile_size: u32,
    pub start_map: String,
    pub start_spawn: String,
    /// Player character definition id.
    pub player: String,
    /// Music while the player fights (a sound id; "" = none): enemies hunting the player or a
    /// companion, the player striking. A map may name its own (`Map::battle_music`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub battle_music: String,
    /// Sounds played by built-in game events.
    #[serde(default)]
    pub sfx: GameSfx,
    /// Number of player inventory slots.
    #[serde(default = "default_inventory_size")]
    pub inventory_size: u32,
    /// Character creator shown when a new game starts.
    #[serde(default)]
    pub creation: CharacterCreation,
    /// Real minutes one in-game day lasts (day / night on outdoor maps).
    #[serde(default = "default_day_minutes")]
    pub day_minutes: f32,
    /// Time of day a new game starts at (hours, 0..24).
    #[serde(default = "default_start_hour")]
    pub start_hour: f32,
    /// Factions and their attitudes (who fights whom); empty = only `hostile` decides.
    #[serde(default, skip_serializing_if = "crate::factions::Factions::is_empty")]
    pub factions: crate::factions::Factions,
    /// How much the player's standing with a faction falls when the player or the party kills one of its characters and
    /// nobody of that faction sees it. Knocking one out costs nothing. 0 = a kill nobody saw changes nothing.
    #[serde(default = "default_kill_standing")]
    pub kill_standing: u32,
    /// How much it falls instead when another character of that faction is near (within 12 tiles) and sees who did it.
    /// 0 = a kill that was seen changes nothing.
    #[serde(default = "default_kill_standing_seen")]
    pub kill_standing_seen: u32,
    /// Script hooks: script functions that change what the engine does (`hooks.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<crate::hooks::HookDef>,
    /// The project's plugins (`plugins/<id>/`) in load order: on / off and parameter values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<crate::plugins::PluginRef>,
    /// Magic (off by default; the name is from when this held the skill tree's settings too).
    #[serde(default)]
    pub skills: crate::skills::SkillSettings,
    /// The SRD 5.2.1 rules: what a new hero starts with, check results on screen.
    #[serde(default)]
    pub rules: crate::srd::RulesSettings,
    /// Experience and levels (a new project made in the editor has them on; off in a project file without them).
    #[serde(default)]
    pub progression: crate::progression::Progression,
    /// Dialog boxes show the speaker's portrait (on by default).
    #[serde(default = "yes")]
    pub dialog_portraits: bool,
    /// Characters show emotions by themselves (on by default): enemies noticing the player
    /// (surprise), losing them (confused), fleeing (fear); sleepers (sleepy); companions learning
    /// a spell (joy). Needs those emotions in an *Emotions* sprite sheet.
    #[serde(default = "yes")]
    pub auto_emotions: bool,
    /// How many characters the party holds at most, the hero included (4: the hero and three
    /// companions; 1: the hero alone, nobody can join). A character asked to join a full party
    /// doesn't: the game says so, and `party_full()` tells a script beforehand.
    #[serde(default = "default_party_size", skip_serializing_if = "is_default_party_size")]
    pub party_size: u32,
    /// Building the party (0.44): the step *Your party* after the character creator, where the player picks
    /// ready-made characters and makes members of their own (off by default).
    #[serde(default, skip_serializing_if = "PartyBuilding::is_default")]
    pub party_building: PartyBuilding,
    /// How long a defeated character's corpse lies where it fell, holding its loot, in minutes of
    /// game time (it also goes when the hero leaves the map). What it still holds
    /// then lies on the ground. 0 = no corpses: the loot falls to the ground at once.
    #[serde(default = "default_corpse_minutes")]
    pub corpse_minutes: u32,
    /// How long loot left behind on the ground (by a corpse that went, a knocked-out character)
    /// lies there before it goes, in hours of game time. Quest items stay
    /// until taken; what the player dropped or a creator placed stays too. 0 = it never goes.
    #[serde(default = "default_ground_loot_hours")]
    pub ground_loot_hours: u32,
    /// The player's portrait in dialogs (empty = the player character's, else the head and
    /// shoulders of the player's model): a picture file of the project (64 x 64 pixels at most,
    /// e.g. `icons/portraits/player.png`); also the exported game's window and app icon.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_portrait: String,
    /// The language the game is written in (code, e.g. "en"): the texts in the project.
    #[serde(default = "default_language")]
    pub language: String,
    /// Translations players can choose (codes; each has `lang/<code>.ron`, see `lang`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// Maps' names as players read them (map name -> title, e.g. "home_mira" -> "Mira's Home"):
    /// the map screen, its exits and the save list (translated like other content). A map
    /// without one shows its name with spaces.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub map_titles: std::collections::BTreeMap<String, String>,
    /// Characters walking diagonally are drawn turned diagonally (on by default; off: the four
    /// facings only).
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub eight_facings: bool,
    /// How soft the edges of the shadows are in the world drawn in three dimensions: 1 as the
    /// engine draws them, 0 sharp, up to 3 soft (a hazy day).
    #[serde(default = "default_softness", skip_serializing_if = "is_default_softness")]
    pub shadow_softness: f32,
    /// The sign shown on the black of a map change that takes long: the name of the map being
    /// entered and a quietly moving mark, fading in once the screen has stayed black a while.
    #[serde(default, skip_serializing_if = "LoadingSign::is_default")]
    pub loading_sign: LoadingSign,
    /// The fonts the game draws its texts with (font ids per role, fallbacks); empty = the fonts
    /// built into the game (Latin with every accent, Greek, Cyrillic and the game's own texts in
    /// Japanese and Chinese).
    #[serde(default, skip_serializing_if = "crate::fonts::FontRoles::is_empty")]
    pub fonts: crate::fonts::FontRoles,
    /// The UI skin the game uses (`defs/skins.ron`); empty = the built-in look.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub skin: String,
    /// The title screen: background, logo, music, entries; empty = the built-in one.
    #[serde(default, skip_serializing_if = "crate::menus::TitleScreen::is_default")]
    pub title: crate::menus::TitleScreen,
    /// The pause menu's entries; empty = the built-in ones.
    #[serde(default, skip_serializing_if = "crate::menus::PauseMenu::is_default")]
    pub menu: crate::menus::PauseMenu,
    /// The action bar's entries outside fights, in order; empty = the built-in ones
    /// ([`crate::menus::BarEntry::DEFAULT`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_bar: Vec<crate::menus::BarEntry>,
    /// The text of the Credits page (menus with a Credits entry); translated like dialogs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credits: String,
    /// The game uses SRD 5.2.1 content (races, backgrounds, stat blocks of the SRD): the Credits page
    /// shows the SRD's attribution (`srd::ATTRIBUTION`), `srd_attribution()` returns it, and
    /// Problems stops asking for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub srd: bool,
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// The sign on the black of a long map change ([`ProjectConfig::loading_sign`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LoadingSign {
    /// Shown at all. Off: the screen stays plain black however long the next map takes.
    #[serde(default = "yes")]
    pub shown: bool,
    /// How long the screen stays black after the fade-out before the sign fades in (seconds).
    /// A map that is ready sooner shows none.
    #[serde(default = "default_sign_after")]
    pub after: f32,
}

fn default_sign_after() -> f32 {
    0.5
}

impl Default for LoadingSign {
    fn default() -> Self {
        LoadingSign { shown: true, after: default_sign_after() }
    }
}

impl LoadingSign {
    pub fn is_default(&self) -> bool {
        *self == LoadingSign::default()
    }
}

fn default_softness() -> f32 {
    1.0
}

fn is_default_softness(s: &f32) -> bool {
    *s == default_softness()
}

fn default_language() -> String {
    "en".into()
}

fn yes() -> bool {
    true
}

fn default_day_minutes() -> f32 {
    24.0
}

/// The party's size when a project doesn't say ([`ProjectConfig::party_size`]): the hero and three others.
pub const DEFAULT_PARTY_SIZE: u32 = 4;

fn default_party_size() -> u32 {
    DEFAULT_PARTY_SIZE
}

fn is_default_party_size(n: &u32) -> bool {
    *n == DEFAULT_PARTY_SIZE
}

fn default_corpse_minutes() -> u32 {
    90
}

fn default_ground_loot_hours() -> u32 {
    24
}
pub fn default_start_hour() -> f32 {
    8.0
}

/// Building the party at a new game's start (0.44, [`ProjectConfig::party_building`]): a step *Your party* after
/// the character creator (at the start of a new game when the creator is off), where the player chooses the
/// party's members up to its size (`ProjectConfig::party_size`, the hero included), or goes on alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct PartyBuilding {
    /// The step *Your party* is shown at a new game's start. It shows only when it has something to offer: the
    /// ready-made characters below, or members of the player's own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub enabled: bool,
    /// The ready-made characters the step offers: character definitions, each placed once somewhere in the game
    /// (on any map). One the player picks joins the party at the start, from wherever it stands; one not picked
    /// stays where it is placed and can be asked to join later like anyone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ready_made: Vec<String>,
    /// The player may make members of their own on the step: the character creator runs again for each one (its
    /// class's equipment instead of the store). A member of the player's own who leaves the party waits where it
    /// left, unless a script sends it elsewhere (`wait_at`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_members: bool,
}

impl PartyBuilding {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The character creator: the player chooses a name, sex and look before a new game, then (with
/// the SRD rules) ability scores, the race's choices and a background.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CharacterCreation {
    pub enabled: bool,
    /// The player character's sex: chosen by the player, or fixed by the game.
    #[serde(default)]
    pub sex: SexChoice,
    /// Name suggested in the creator (and used when it is skipped); "" = the player
    /// character definition's name.
    #[serde(default)]
    pub default_name: String,
    /// The figure of a male / female player ("" = the player character's own figure). The
    /// creator offers a colour row for each of the figure's colour features.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body_male: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body_female: String,
    /// How the player sets the ability scores on the creator's second page (none = the
    /// project's *Rules* scores).
    #[serde(default = "all_ability_methods")]
    pub ability_methods: Vec<crate::srd::abilities::AbilityMethod>,
    /// The creator's starter store (0.32): the character whose shop's stock a new hero buys
    /// from with the class's starting gold (`ClassDef::starting_gold`) instead of getting the
    /// class's equipment; "" = no store.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub store: String,
    /// The languages every new hero knows (the SRD 5.2.1: Common).
    #[serde(default = "common_language")]
    pub languages: Vec<String>,
    /// How many more languages a new hero chooses in the creator, from the standard languages (the
    /// SRD 5.2.1: two). A background may add its own number.
    #[serde(default = "two")]
    pub language_choices: u32,
    /// The creator asks the hero's alignment (0.42: lawful, neutral or chaotic, and good, neutral or
    /// evil; on the step *Alignment and god*). Off: the hero has none, unless events or scripts
    /// give one.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub alignment: bool,
    /// The classes whose heroes must choose a god (0.42; the cleric by default): the creator
    /// doesn't go on without one, and a hero who takes one of them later chooses in the level-up
    /// window. Every other class may choose a god or none. The step shows when the project has gods.
    #[serde(default = "god_classes")]
    pub god_classes: Vec<String>,
}

fn is_true(b: &bool) -> bool {
    *b
}

fn god_classes() -> Vec<String> {
    vec!["cleric".into()]
}

fn common_language() -> Vec<String> {
    vec!["common".into()]
}

fn two() -> u32 {
    2
}

fn all_ability_methods() -> Vec<crate::srd::abilities::AbilityMethod> {
    crate::srd::abilities::AbilityMethod::ALL.to_vec()
}

impl Default for CharacterCreation {
    fn default() -> Self {
        CharacterCreation { enabled: false, sex: SexChoice::default(), default_name: String::new(), body_male: String::new(), body_female: String::new(), ability_methods: all_ability_methods(), store: String::new(), languages: common_language(), language_choices: 2, alignment: true, god_classes: god_classes() }
    }
}

impl CharacterCreation {
    /// The model of a player of `sex` ("" = the player character's own).
    pub fn body(&self, sex: crate::state::Sex) -> &str {
        match sex {
            crate::state::Sex::Male => &self.body_male,
            crate::state::Sex::Female => &self.body_female,
        }
    }
}

/// Whether the player may choose the player character's sex.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SexChoice {
    /// The player chooses in the character creator (male if the creator is off).
    #[default]
    Both,
    Male,
    Female,
}

impl SexChoice {
    pub const ALL: [SexChoice; 3] = [SexChoice::Both, SexChoice::Male, SexChoice::Female];
    pub fn label(self) -> &'static str {
        match self {
            SexChoice::Both => "Player chooses",
            SexChoice::Male => "Always male",
            SexChoice::Female => "Always female",
        }
    }
    /// The sex every player character has, if it is fixed.
    pub fn fixed(self) -> Option<crate::state::Sex> {
        match self {
            SexChoice::Both => None,
            SexChoice::Male => Some(crate::state::Sex::Male),
            SexChoice::Female => Some(crate::state::Sex::Female),
        }
    }
}

/// Edge length of every tile in pixels. Pictures, hitboxes and speeds are designed for it.
pub const TILE_SIZE: u32 = 32;

fn default_tile_size() -> u32 {
    TILE_SIZE
}

/// This engine's version: what [`ProjectConfig::engine_version`] is written as.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

fn write_engine_version<S: serde::Serializer>(_: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(ENGINE_VERSION)
}

/// The number of the format of a project's (and a library's) files, [`ProjectConfig::format`]: 2 since 0.45.0 (1: 0.41.0
/// to 0.44.0, which wrote none). Raised when files of before can't be read any more, so they are refused plainly.
pub const PROJECT_FORMAT: u32 = 2;

fn write_format<S: serde::Serializer>(_: &u32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u32(PROJECT_FORMAT)
}

/// The one answer to a file of a version before 0.45.0 (a project, save, map or pack of an older format
/// number, or without one): those versions are not read any more. (The game shows it in the player's
/// language: a runtime text.)
pub const MADE_BEFORE_045: &str = "This was made with a version of R(ust)PG before 0.45.0, which this version can no longer read.";

/// What `project.ron` says of who wrote it (the rest is not read: an old file may not fit).
#[derive(Default, Deserialize)]
#[serde(default)]
struct Stamp {
    engine_version: String,
    format: u32,
}

/// The [`Stamp`] of the project at `root`; None without a `project.ron`, or for one that can't be read
/// (loading it says what is wrong).
fn stamp(root: &Path) -> Option<Stamp> {
    ron::from_str(&crate::sys::read_to_string(&root.join("project.ron")).ok()?).ok()
}

/// Whether the project (or library) at `root` was written by a version before 0.45.0: its
/// `project.ron` has a lower [`ProjectConfig::format`] than [`PROJECT_FORMAT`], or none. A folder
/// without a `project.ron`, or one that can't be read, is not said to be older.
pub fn made_before_045(root: &Path) -> bool {
    stamp(root).is_some_and(|s| s.format < PROJECT_FORMAT)
}

/// Whether the library at `root` was written by a version before 0.41.0 (its `project.ron` has no
/// [`ProjectConfig::engine_version`]): a library is no project, it is opened all the same
/// (`editor_core::starter::open_library`).
pub fn library_before_041(root: &Path) -> bool {
    stamp(root).is_some_and(|s| s.engine_version.trim().is_empty())
}

/// [`made_before_045`] as an error: [`MADE_BEFORE_045`].
pub fn refuse_older(root: &Path) -> Result<()> {
    if made_before_045(root) {
        anyhow::bail!(MADE_BEFORE_045);
    }
    Ok(())
}

impl ProjectConfig {
    /// A fresh configuration with the given name.
    pub fn new(name: &str) -> Self {
        ProjectConfig {
            name: name.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            format: PROJECT_FORMAT,
            id: String::new(),
            tile_size: TILE_SIZE,
            start_map: "start".into(),
            start_spawn: "start".into(),
            player: String::new(),
            battle_music: String::new(),
            sfx: GameSfx::default(),
            inventory_size: default_inventory_size(),
            creation: CharacterCreation::default(),
            day_minutes: default_day_minutes(),
            start_hour: default_start_hour(),
            factions: Default::default(),
            kill_standing: default_kill_standing(),
            kill_standing_seen: default_kill_standing_seen(),
            hooks: Vec::new(),
            plugins: Vec::new(),
            skills: Default::default(),
            rules: Default::default(),
            progression: Default::default(),
            dialog_portraits: true,
            auto_emotions: true,
                party_size: DEFAULT_PARTY_SIZE,
            party_building: Default::default(),
            corpse_minutes: default_corpse_minutes(),
            ground_loot_hours: default_ground_loot_hours(),
            player_portrait: Default::default(),
            language: default_language(),
            languages: Vec::new(),
            map_titles: Default::default(),
            eight_facings: true,
            shadow_softness: default_softness(),
            loading_sign: Default::default(),
            fonts: Default::default(),
            skin: String::new(),
            title: Default::default(),
            menu: Default::default(),
            action_bar: Vec::new(),
            credits: String::new(),
            srd: false,
        }
    }
}

impl ProjectConfig {
    /// A map's title as players read it (untranslated): its title, else its name with spaces
    /// and a capital letter ("home_mira" -> "Home mira").
    pub fn map_title(&self, name: &str) -> String {
        if let Some(t) = self.map_titles.get(name).filter(|t| !t.trim().is_empty()) {
            return t.clone();
        }
        let s = name.replace(['_', '-'], " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

fn default_kill_standing() -> u32 {
    1
}

fn default_kill_standing_seen() -> u32 {
    5
}

fn default_inventory_size() -> u32 {
    crate::inventory::DEFAULT_CAPACITY as u32
}

/// Sound ids for built-in game events (empty = silent).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct GameSfx {
    pub pickup: String,
    pub attack: String,
    pub hit: String,
    pub hurt: String,
    pub defeat: String,
    pub dialog: String,
    pub portal: String,
    pub open_container: String,
    pub unlock: String,
    /// Music effects (fanfares; the music ducks under them): reaching a new level, and the end
    /// of a fight in which the player defeated enemies.
    pub level_up: String,
    pub victory: String,
}

impl GameSfx {
    pub fn fields_mut(&mut self) -> [(&'static str, &mut String); 11] {
        [
            ("pickup", &mut self.pickup),
            ("attack", &mut self.attack),
            ("hit", &mut self.hit),
            ("hurt", &mut self.hurt),
            ("defeat", &mut self.defeat),
            ("dialog", &mut self.dialog),
            ("portal", &mut self.portal),
            ("open container", &mut self.open_container),
            ("unlock", &mut self.unlock),
            ("level up (fanfare)", &mut self.level_up),
            ("victory (fanfare)", &mut self.victory),
        ]
    }
}

/// The projects whose save games lie elsewhere than in their folder: root -> folder.
static SAVES_DIRS: std::sync::Mutex<std::collections::BTreeMap<PathBuf, PathBuf>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Keeps the save games of the project in `root` in `dir` instead of the project's folder: a released game's (its folder
/// may be read-only), and those of a project file, whose folder is the editor's working copy.
pub fn set_saves_dir(root: &Path, dir: PathBuf) {
    SAVES_DIRS.lock().unwrap_or_else(|e| e.into_inner()).insert(root.to_path_buf(), dir);
}

/// Where the project in `root` keeps its save games: `<root>/saves`, unless [`set_saves_dir`] chose another folder.
pub fn saves_dir_of(root: &Path) -> PathBuf {
    SAVES_DIRS.lock().unwrap_or_else(|e| e.into_inner()).get(root).cloned().unwrap_or_else(|| root.join(crate::pack::SAVES))
}

pub struct Project {
    pub root: PathBuf,
    pub config: ProjectConfig,
    pub db: Database,
}

pub const DEFS: [&str; 28] = ["textures", "items", "props", "characters", "sounds", "quests", "structures", "spells", "recipes", "achievements", "races", "models", "materials", "scatter", "fonts", "skins", "common_events", "backgrounds", "classes", "diseases", "cutscenes", "animations", "visual_scripts", "world_maps", "vehicles", "feats", "gods", "building_styles"];

/// A `defs/<name>.ron` list. The whole file is tried first; when that fails, the list is read
/// entry by entry (`RawValue` keeps each entry's text, so struct and enum syntax survive) and
/// only the entries that don't parse are left out, each reported through `warn` (a hand-edit
/// typo, an enum variant of a newer version). The list syntax itself must be intact.
fn parse_list<T: DeserializeOwned>(text: Option<String>, name: &str, warn: &mut dyn FnMut(String)) -> Result<Vec<T>> {
    let Some(s) = text else { return Ok(Vec::new()) };
    let whole = match ron::from_str::<Vec<T>>(&s) {
        Ok(v) => return Ok(v),
        Err(e) => e,
    };
    let raws: Vec<Box<ron::value::RawValue>> = ron::from_str(&s).with_context(|| format!("parsing defs/{name}.ron: {whole}"))?;
    let mut out = Vec::with_capacity(raws.len());
    for (i, raw) in raws.iter().enumerate() {
        match raw.into_rust::<T>() {
            Ok(d) => out.push(d),
            Err(e) => warn(format!("defs/{name}.ron entry {} ({}) can't be read and is left out: {e}", i + 1, field_hint(raw.get_ron(), "id"))),
        }
    }
    Ok(out)
}

/// `field: value` of an entry's RON text (`id "sword"`, `uid 7`), for messages about entries
/// that can't be read.
pub fn field_hint(raw: &str, field: &str) -> String {
    let Some(i) = raw.find(&format!("{field}:")) else { return format!("no {field}") };
    let value = raw[i + field.len() + 1..].trim_start();
    let end = value.find([',', ')', '\n']).unwrap_or(value.len());
    format!("{field} {}", value[..end].trim())
}

/// The definitions from the texts of `defs/*.ron`: `read("items")` returns the text of
/// `defs/items.ron`, `None` when the file is missing (an empty list). Used for project folders
/// and for folders embedded in a program (the editor's starter library). Entries that can't be
/// read are left out and logged (`[defs]`); [`parse_defs_with`] hands them to the caller.
pub fn parse_defs(read: impl Fn(&str) -> Result<Option<String>>) -> Result<Database> {
    parse_defs_with(read, &mut |w| crate::say!(Defs, "{w}"))
}

/// [`parse_defs`], reporting every entry that was left out through `warn`.
pub fn parse_defs_with(read: impl Fn(&str) -> Result<Option<String>>, warn: &mut dyn FnMut(String)) -> Result<Database> {
    let r = |i: usize| read(DEFS[i]);
    let mut db = Database {
        textures: parse_list(r(0)?, DEFS[0], warn)?,
        items: parse_list(r(1)?, DEFS[1], warn)?,
        props: parse_list(r(2)?, DEFS[2], warn)?,
        characters: parse_list(r(3)?, DEFS[3], warn)?,
        sounds: parse_list(r(4)?, DEFS[4], warn)?,
        quests: parse_list(r(5)?, DEFS[5], warn)?,
        structures: parse_list(r(6)?, DEFS[6], warn)?,
        spells: parse_list(r(7)?, DEFS[7], warn)?,
        recipes: parse_list(r(8)?, DEFS[8], warn)?,
        achievements: parse_list(r(9)?, DEFS[9], warn)?,
        races: parse_list(r(10)?, DEFS[10], warn)?,
        models: parse_list(r(11)?, DEFS[11], warn)?,
        materials: parse_list(r(12)?, DEFS[12], warn)?,
        scatter: parse_list(r(13)?, DEFS[13], warn)?,
        fonts: parse_list(r(14)?, DEFS[14], warn)?,
        skins: parse_list(r(15)?, DEFS[15], warn)?,
        common_events: parse_list(r(16)?, DEFS[16], warn)?,
        backgrounds: parse_list(r(17)?, DEFS[17], warn)?,
        classes: parse_list(r(18)?, DEFS[18], warn)?,
        diseases: parse_list(r(19)?, DEFS[19], warn)?,
        cutscenes: parse_list(r(20)?, DEFS[20], warn)?,
        animations: parse_list(r(21)?, DEFS[21], warn)?,
        visual_scripts: parse_list(r(22)?, DEFS[22], warn)?,
        world_maps: parse_list(r(23)?, DEFS[23], warn)?,
        vehicles: parse_list(r(24)?, DEFS[24], warn)?,
        feats: parse_list(r(25)?, DEFS[25], warn)?,
        gods: parse_list(r(26)?, DEFS[26], warn)?,
        building_styles: parse_list(r(27)?, DEFS[27], warn)?,
        ..Default::default()
    };
    db.reindex();
    Ok(db)
}

/// The `*.rhai` files of a folder, in name order (the order scripts are loaded in).
pub fn script_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = crate::sys::files_in(dir).unwrap_or_default().into_iter().filter(|p| p.extension().is_some_and(|e| e == "rhai")).collect();
    files.sort();
    files
}

/// A project-relative file path that stays inside the project: no leading `/`, no `\\`, no `.` or `..` parts.
pub fn safe_rel(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// `value` as the RON text project files are written with (pretty, LF line endings).
pub fn ron_text<T: Serialize>(value: &T) -> Result<String> {
    let cfg = ron::ser::PrettyConfig::default().struct_names(false).new_line("\n");
    Ok(ron::ser::to_string_pretty(value, cfg)?)
}

/// Writes `value` as a RON file, whole or not at all; a file that holds just that already isn't touched (it keeps its time).
pub fn write_ron<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    // LF on every platform: projects look the same written on Windows (git, diffs).
    let s = ron_text(value)?;
    if crate::sys::read(path).is_ok_and(|old| old == s.as_bytes()) {
        return Ok(());
    }
    crate::sys::write(path, s.as_bytes()).with_context(|| format!("writing {}", path.display()))
}

impl Project {
    /// Reads a project folder. Definition entries that can't be read are left out and logged
    /// (`[defs]`); [`Project::load_with_warnings`] hands them to the caller instead.
    pub fn load(root: &Path) -> Result<Project> {
        let (p, warnings) = Project::load_with_warnings(root)?;
        for w in warnings {
            crate::say!(Defs, "{w}");
        }
        Ok(p)
    }

    /// [`Project::load`] with the entries that were left out: `defs/<file>.ron entry N (id "x")
    /// can't be read and is left out: <why>` (the editor shows them and backs the file up before
    /// it saves without them).
    pub fn load_with_warnings(root: &Path) -> Result<(Project, Vec<String>)> {
        let root = root.to_path_buf();
        let cfg_path = root.join("project.ron");
        let config: ProjectConfig = ron::from_str(
            &crate::sys::read_to_string(&cfg_path).with_context(|| format!("reading {}", cfg_path.display()))?,
        )
        .with_context(|| format!("parsing {}", cfg_path.display()))?;
        let defs = root.join("defs");
        let mut warnings = Vec::new();
        let db = parse_defs_with(
            |n| {
                let path = defs.join(format!("{n}.ron"));
                if !crate::sys::exists(&path) {
                    return Ok(None);
                }
                crate::sys::read_to_string(&path).map(Some).with_context(|| format!("reading {}", path.display()))
            },
            &mut |w| warnings.push(w),
        )
        .with_context(|| format!("in {}", root.display()))?;
        Ok((Project { root, config, db }, warnings))
    }

    /// Re-reads `project.ron` and the definitions from disk (another program changed them).
    pub fn reload(&mut self) -> Result<()> {
        *self = Project::load(&self.root)?;
        Ok(())
    }

    /// Every trigger list of the project: the definitions' ([`crate::events::walk_db_triggers`]),
    /// then every map's read from disk ([`crate::events::walk_map_triggers`]; a map that doesn't
    /// load is skipped). Translations, the project check and the editor's name collectors use it.
    pub fn for_each_trigger(&self, f: &mut dyn for<'a> FnMut(crate::events::TriggerSite<'a>, &'a [crate::events::Trigger])) {
        crate::events::walk_db_triggers(&self.db, f);
        for name in self.list_maps() {
            let Ok(map) = self.load_map(&name) else { continue };
            crate::events::walk_map_triggers(&name, &map, f);
        }
    }

    /// The project's `scripts/*.rhai`, in name order.
    pub fn script_files(&self) -> Vec<PathBuf> {
        script_files_in(&self.scripts_dir())
    }

    /// Writes [`crate::visual::FILE`] from the visual scripts (removes it when there are none);
    /// an unchanged file isn't touched.
    pub fn write_visual_scripts(&self) -> Result<()> {
        let path = self.root.join(crate::visual::FILE);
        if self.db.visual_scripts.is_empty() {
            if path.exists() {
                std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
            }
            return Ok(());
        }
        let code = crate::visual::rhai_file(&self.db.visual_scripts, self.text_script_functions());
        if crate::sys::read_to_string(&path).ok().as_deref() != Some(code.as_str()) {
            crate::sys::write(&path, code.as_bytes()).with_context(|| format!("writing {}", path.display()))?;
        }
        Ok(())
    }

    /// The text scripts' functions (name, parameter count): what visual scripts may call besides
    /// the API and each other.
    pub fn text_script_functions(&self) -> Vec<(String, usize)> {
        let generated = self.root.join(crate::visual::FILE);
        self.script_files().into_iter().filter(|f| *f != generated).filter_map(|f| crate::sys::read_to_string(&f).ok()).flat_map(|src| crate::visual::text_functions(&src)).collect()
    }

    pub fn save_config(&self) -> Result<()> {
        write_ron(&self.root.join("project.ron"), &self.config)
    }

    /// Writes the definition lists that changed (a file that holds its list already isn't touched) and the visual scripts'
    /// code. One that can't be written keeps none of the others from it: the error names each file and why.
    pub fn save_defs(&self) -> Result<()> {
        let mut failed: Vec<String> = Vec::new();
        // (The first six are in every project; another list gets its file once there is something in it.)
        macro_rules! lists {
            ($($list:ident)*) => {
                [$((stringify!($list), &|path: &Path, always: bool| {
                    if always || !self.db.$list.is_empty() || path.exists() { write_ron(path, &self.db.$list) } else { Ok(()) }
                }),)*]
            };
        }
        /// Writes one list to its file (`true`: also an empty one that has none yet).
        type Write<'a> = &'a dyn Fn(&Path, bool) -> Result<()>;
        let lists: [(&str, Write); DEFS.len()] = lists![
            textures items props characters sounds quests structures spells recipes achievements races models materials scatter fonts skins
            common_events backgrounds classes diseases cutscenes animations visual_scripts world_maps vehicles feats gods building_styles
        ];
        for (k, (name, write)) in lists.iter().enumerate() {
            if let Err(e) = write(&self.root.join("defs").join(format!("{name}.ron")), k < 6) {
                failed.push(format!("{e:#}"));
            }
        }
        if !self.db.visual_scripts.is_empty() || self.root.join("defs/visual_scripts.ron").exists() {
            if let Err(e) = self.write_visual_scripts() {
                failed.push(format!("{e:#}"));
            }
        }
        if !failed.is_empty() {
            anyhow::bail!("{}", failed.join("; "));
        }
        Ok(())
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    pub fn maps_dir(&self) -> PathBuf {
        self.root.join("maps")
    }
    pub fn scripts_dir(&self) -> PathBuf {
        self.root.join("scripts")
    }
    /// [`saves_dir_of`] this project.
    pub fn saves_dir(&self) -> PathBuf {
        saves_dir_of(&self.root)
    }
    pub fn map_path(&self, name: &str) -> PathBuf {
        self.maps_dir().join(format!("{name}.map"))
    }

    pub fn list_maps(&self) -> Vec<String> {
        let mut out: Vec<String> = crate::sys::files_in(&self.maps_dir())
            .into_iter()
            .flatten()
            .filter_map(|p| {
                if p.extension()? != "map" {
                    return None;
                }
                Some(p.file_stem()?.to_string_lossy().into_owned())
            })
            .collect();
        out.sort();
        out
    }

    pub fn load_map(&self, name: &str) -> Result<Map> {
        let mut m = map_io::load(&self.map_path(name))?;
        m.name = name.to_string();
        Ok(m)
    }

    pub fn save_map(&self, map: &Map) -> Result<()> {
        map_io::save(map, &self.map_path(&map.name))
    }

    /// Renames a map file (references are updated with `refactor`).
    pub fn rename_map_file(&self, old: &str, new: &str) -> Result<()> {
        let (from, to) = (self.map_path(old), self.map_path(new));
        if to.exists() {
            anyhow::bail!("a map named '{new}' already exists");
        }
        std::fs::rename(from, to)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project without this version's format number (written before 0.45.0) is refused with the one
    /// message; one written now carries it, and one without a `project.ron` is not called older.
    #[test]
    fn projects_before_0_45_are_refused() {
        let root = std::env::temp_dir().join(format!("rustpg_before_045_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("defs")).unwrap();
        assert!(!made_before_045(&root) && !library_before_041(&root), "no project.ron");
        let mut cfg = ProjectConfig::new("x");
        (cfg.engine_version, cfg.format) = ("typed over".into(), 1);
        write_ron(&root.join("project.ron"), &cfg).unwrap();
        let text = std::fs::read_to_string(root.join("project.ron")).unwrap();
        assert!(text.contains(&format!("engine_version: \"{ENGINE_VERSION}\"")) && text.contains(&format!("format: {PROJECT_FORMAT},")), "always written as this engine's: {text}");
        assert!(!made_before_045(&root));
        refuse_older(&root).unwrap();
        // (0.41.0 to 0.44.0 wrote their version alone, those before nothing.)
        for (stamp, library_too) in [("engine_version: \"0.44.0\", ", false), ("engine_version: \"0.44.0\", format: 1, ", false), ("", true)] {
            std::fs::write(root.join("project.ron"), format!("(name: \"x\", {stamp}start_map: \"a\", start_spawn: \"b\", player: \"\")")).unwrap();
            assert_eq!((made_before_045(&root), library_before_041(&root)), (true, library_too), "{stamp}");
            assert_eq!(refuse_older(&root).unwrap_err().to_string(), MADE_BEFORE_045);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One entry that can't be read (an unknown enum variant, a typo) is left out with a
    /// warning; the rest of the file loads. A broken list is still an error.
    #[test]
    fn unreadable_entries_are_left_out() {
        let text = r#"[
            (id: "a", name: "A", icon: "icons/items/s_0.png"),
            (id: "b", name: "B", icon: "icons/items/s_1.png", use_on: NoSuchVariant),
            (id: "c", name: "C", icon: "icons/items/s_2.png"),
        ]"#;
        let mut warnings = Vec::new();
        let items: Vec<crate::defs::ItemDef> = parse_list(Some(text.into()), "items", &mut |w| warnings.push(w)).unwrap();
        assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("defs/items.ron entry 2 (id \"b\") can't be read"), "{}", warnings[0]);
        let whole = parse_list::<crate::defs::ItemDef>(Some("[(id: \"a\"".into()), "items", &mut |_| panic!("no entry warning for a broken list"));
        assert!(whole.is_err());
        assert_eq!(field_hint("(uid: 7, def: \"x\")", "uid"), "uid 7");
        assert_eq!(field_hint("(uid: 7)", "def"), "no def");
        // A whole healthy file parses in one go (nothing reported).
        let ok: Vec<crate::defs::ItemDef> = parse_list(Some(r#"[(id: "a", name: "A", icon: "icons/items/s_0.png")]"#.into()), "items", &mut |_| panic!("healthy")).unwrap();
        assert_eq!(ok.len(), 1);
    }

    /// Saving the definitions writes the lists that changed and leaves the other files alone; a list that can't be written is
    /// said, its file as it was, and the others are written.
    #[test]
    fn only_changed_lists_are_written_and_a_failure_is_said() {
        let root = std::env::temp_dir().join(format!("rustpg_save_defs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut p = Project { root: root.clone(), config: ProjectConfig::new("x"), db: Database::default() };
        p.db.items.push(crate::defs::ItemDef::fresh("sword"));
        p.db.achievements.push(Default::default());
        p.save_defs().unwrap();
        p.save_config().unwrap();
        let file = |n: &str| root.join("defs").join(format!("{n}.ron"));
        // (Which lists have a file: every list of `DEFS` by its own name, once it isn't empty.)
        let written: Vec<&str> = DEFS.into_iter().filter(|n| file(n).exists()).collect();
        assert_eq!(written, ["textures", "items", "props", "characters", "sounds", "quests", "achievements"]);
        // Every file made old: only what is written again gets a time of now.
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let age = |path: &Path| std::fs::File::options().write(true).open(path).unwrap().set_modified(old).unwrap();
        let is_old = |path: &Path| std::fs::metadata(path).unwrap().modified().unwrap() == old;
        for n in &written {
            age(&file(n));
        }
        age(&root.join("project.ron"));
        p.db.items.push(crate::defs::ItemDef::fresh("shield"));
        p.save_defs().unwrap();
        p.save_config().unwrap();
        let fresh: Vec<&str> = written.iter().copied().filter(|n| !is_old(&file(n))).collect();
        assert_eq!(fresh, ["items"], "only the list that changed");
        assert!(is_old(&root.join("project.ron")), "the settings didn't change");
        assert_eq!(Project::load(&root).unwrap().db.items.len(), 2);
        // A folder stands where the file beside items.ron goes: said, the file whole as it was, the quests written.
        std::fs::create_dir(root.join("defs/.items.ron.writing")).unwrap();
        p.db.items.clear();
        p.db.quests.push(Default::default());
        let said = format!("{:#}", p.save_defs().unwrap_err());
        assert!(said.contains("items.ron") && !said.contains("quests.ron"), "{said}");
        let back = Project::load(&root).unwrap().db;
        assert_eq!((back.items.len(), back.quests.len()), (2, 1));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Eight facings are on by default, and the default isn't written.
    #[test]
    fn eight_facings_default() {
        let c: ProjectConfig = ron::from_str("(name: \"x\", start_map: \"a\", start_spawn: \"b\", player: \"\")").unwrap();
        assert!(c.eight_facings);
        assert!(!ron::to_string(&c).unwrap().contains("eight_facings"));
    }
}
