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
    /// Always [`TILE_SIZE`]. Projects saved with another size are of versions before 0.35 and
    /// refused ([`made_before_035`]).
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
    /// Script hooks: script functions that change what the engine does (`hooks.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<crate::hooks::HookDef>,
    /// The project's plugins (`plugins/<id>/`) in load order: on / off and parameter values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<crate::plugins::PluginRef>,
    /// Magic (off by default; the name is from when this held the skill tree's settings too).
    #[serde(default)]
    pub skills: crate::skills::SkillSettings,
    /// The SRD 5.1 rules: what a new hero starts with, check results on screen.
    #[serde(default)]
    pub rules: crate::srd::RulesSettings,
    /// Which conversion to the SRD rules the project has had ([`crate::srd::RULES_VERSION`]); a
    /// lower one (0 = 0.27 or older) is a project of 0.30 or older, refused ([`made_before_035`]).
    #[serde(default)]
    pub rules_version: u32,
    /// Experience and levels (off by default).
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
    /// What happens to a companion at 0 HP.
    #[serde(default)]
    pub companion_down: DownRule,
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
    /// shoulders of the player's model).
    #[serde(default, skip_serializing_if = "crate::defs::SpriteRef::is_empty")]
    pub player_portrait: crate::defs::SpriteRef,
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
    /// *Uses SRD 5.1 content* (races, backgrounds, stat blocks of the SRD): the Credits page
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

/// What happens to a companion knocked down to 0 HP (`ProjectConfig::companion_down`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DownRule {
    /// It lies where it fell until healed (a potion, a spell, `heal_npc`).
    #[default]
    StaysDown,
    /// It lies there, then gets up with 1 HP after this many seconds (healing gets it up sooner).
    GetsUp { seconds: f32 },
    /// It goes back to where it is placed at once, healed (as before 0.6).
    GoesHome,
    /// Fallen in a fight it is dead: it lies there, healing doesn't help, only a spell that brings
    /// back the dead does (Revivify within a minute, Raise Dead, Resurrection).
    Dead,
}

impl DownRule {
    pub fn label(&self) -> &'static str {
        match self {
            DownRule::StaysDown => "Stays down until healed",
            DownRule::GetsUp { .. } => "Gets up after a while",
            DownRule::GoesHome => "Goes home",
            DownRule::Dead => "Dead (revival spells)",
        }
    }
}

fn yes() -> bool {
    true
}

fn default_day_minutes() -> f32 {
    24.0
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
}

fn all_ability_methods() -> Vec<crate::srd::abilities::AbilityMethod> {
    crate::srd::abilities::AbilityMethod::ALL.to_vec()
}

impl Default for CharacterCreation {
    fn default() -> Self {
        CharacterCreation { enabled: false, sex: SexChoice::default(), default_name: String::new(), body_male: String::new(), body_female: String::new(), ability_methods: all_ability_methods(), store: String::new() }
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

/// Edge length of every tile in pixels. Sprites, hitboxes and speeds are designed for it.
pub const TILE_SIZE: u32 = 32;

fn default_tile_size() -> u32 {
    TILE_SIZE
}

/// What the game and the editor answer a project of a version before 0.35: the conversions of
/// those versions are gone, 0.35 still has them.
pub const MADE_BEFORE_035: &str = "This project was made with a version before 0.35. Open and save it with R(ust)PG 0.35 first.";

/// Whether the project (or library) at `root` was made before 0.35 and never opened there. 0.35
/// converted such projects when it opened them: tiles (`defs/tilesets.ron`, 0.20 and older), a
/// tile size other than 32 px (the 16 px projects) and rules older than the SRD's equipment
/// (`rules_version` below [`crate::srd::RULES_VERSION`], 0.30 and older). A project of 0.31 to
/// 0.34 needed none of these and can't be told from one of 0.35: it loads like one.
pub fn made_before_035(root: &Path) -> bool {
    /// The two fields of `project.ron` that say it (the rest is not read: an old file may not fit).
    #[derive(Deserialize)]
    struct Stamp {
        #[serde(default = "default_tile_size")]
        tile_size: u32,
        #[serde(default)]
        rules_version: u32,
    }
    if crate::sys::exists(&root.join("defs").join("tilesets.ron")) {
        return true;
    }
    let Ok(text) = crate::sys::read_to_string(&root.join("project.ron")) else { return false };
    ron::from_str::<Stamp>(&text).is_ok_and(|s| (s.tile_size != TILE_SIZE && s.tile_size != 0) || s.rules_version < crate::srd::RULES_VERSION)
}

/// [`made_before_035`] as an error: [`MADE_BEFORE_035`].
pub fn refuse_before_035(root: &Path) -> Result<()> {
    if made_before_035(root) {
        anyhow::bail!(MADE_BEFORE_035);
    }
    Ok(())
}

impl ProjectConfig {
    /// A fresh configuration with the given name.
    pub fn new(name: &str) -> Self {
        ProjectConfig {
            name: name.to_string(),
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
            hooks: Vec::new(),
            plugins: Vec::new(),
            skills: Default::default(),
            rules: Default::default(),
            rules_version: crate::srd::RULES_VERSION,
            progression: Default::default(),
            dialog_portraits: true,
            auto_emotions: true,
            companion_down: Default::default(),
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

static SAVES_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Keeps save games in `dir` instead of the project folder (set once, at startup).
pub fn set_saves_dir(dir: PathBuf) {
    let _ = SAVES_DIR.set(dir);
}

pub struct Project {
    pub root: PathBuf,
    pub config: ProjectConfig,
    pub db: Database,
}

pub const DEFS: [&str; 25] = ["sheets", "items", "props", "characters", "sounds", "quests", "structures", "spells", "recipes", "achievements", "races", "models", "materials", "scatter", "fonts", "skins", "common_events", "backgrounds", "classes", "diseases", "cutscenes", "animations", "visual_scripts", "world_maps", "vehicles"];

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
    parse_defs_with(read, &mut |w| eprintln!("[defs] {w}"))
}

/// [`parse_defs`], reporting every entry that was left out through `warn`.
pub fn parse_defs_with(read: impl Fn(&str) -> Result<Option<String>>, warn: &mut dyn FnMut(String)) -> Result<Database> {
    let r = |i: usize| read(DEFS[i]);
    let mut db = Database {
        sheets: parse_list(r(0)?, DEFS[0], warn)?,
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
        ..Default::default()
    };
    // (0.35's races: a speed in percent becomes a walking speed; logged, not warned: nothing is lost.)
    if let Some(t) = read(DEFS[10])? {
        for line in crate::races::adopt_old_speeds(&mut db.races, &t) {
            eprintln!("[defs] {line}");
        }
    }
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

pub fn write_ron<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    // LF on every platform: projects look the same written on Windows (git, diffs).
    let s = ron_text(value)?;
    crate::sys::write(path, s.as_bytes()).with_context(|| format!("writing {}", path.display()))
}

impl Project {
    /// Reads a project folder. Definition entries that can't be read are left out and logged
    /// (`[defs]`); [`Project::load_with_warnings`] hands them to the caller instead.
    pub fn load(root: &Path) -> Result<Project> {
        let (p, warnings) = Project::load_with_warnings(root)?;
        for w in warnings {
            eprintln!("[defs] {w}");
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

    pub fn save_defs(&self) -> Result<()> {
        let d = |n: &str| self.root.join("defs").join(format!("{n}.ron"));
        write_ron(&d(DEFS[0]), &self.db.sheets)?;
        write_ron(&d(DEFS[1]), &self.db.items)?;
        write_ron(&d(DEFS[2]), &self.db.props)?;
        write_ron(&d(DEFS[3]), &self.db.characters)?;
        write_ron(&d(DEFS[4]), &self.db.sounds)?;
        write_ron(&d(DEFS[5]), &self.db.quests)?;
        // Only projects that have structures get the file (older editors ignore it anyway).
        if !self.db.structures.is_empty() || d(DEFS[6]).exists() {
            write_ron(&d(DEFS[6]), &self.db.structures)?;
        }
        if !self.db.spells.is_empty() || d(DEFS[7]).exists() {
            write_ron(&d(DEFS[7]), &self.db.spells)?;
        }
        if !self.db.recipes.is_empty() || d(DEFS[8]).exists() {
            write_ron(&d(DEFS[8]), &self.db.recipes)?;
        }
        if !self.db.achievements.is_empty() || d(DEFS[9]).exists() {
            write_ron(&d(DEFS[9]), &self.db.achievements)?;
        }
        if !self.db.races.is_empty() || d(DEFS[10]).exists() {
            write_ron(&d(DEFS[10]), &self.db.races)?;
        }
        if !self.db.models.is_empty() || d(DEFS[11]).exists() {
            write_ron(&d(DEFS[11]), &self.db.models)?;
        }
        if !self.db.materials.is_empty() || d(DEFS[12]).exists() {
            write_ron(&d(DEFS[12]), &self.db.materials)?;
        }
        if !self.db.scatter.is_empty() || d(DEFS[13]).exists() {
            write_ron(&d(DEFS[13]), &self.db.scatter)?;
        }
        if !self.db.fonts.is_empty() || d(DEFS[14]).exists() {
            write_ron(&d(DEFS[14]), &self.db.fonts)?;
        }
        if !self.db.skins.is_empty() || d(DEFS[15]).exists() {
            write_ron(&d(DEFS[15]), &self.db.skins)?;
        }
        if !self.db.common_events.is_empty() || d(DEFS[16]).exists() {
            write_ron(&d(DEFS[16]), &self.db.common_events)?;
        }
        if !self.db.backgrounds.is_empty() || d(DEFS[17]).exists() {
            write_ron(&d(DEFS[17]), &self.db.backgrounds)?;
        }
        if !self.db.classes.is_empty() || d(DEFS[18]).exists() {
            write_ron(&d(DEFS[18]), &self.db.classes)?;
        }
        if !self.db.diseases.is_empty() || d(DEFS[19]).exists() {
            write_ron(&d(DEFS[19]), &self.db.diseases)?;
        }
        if !self.db.cutscenes.is_empty() || d(DEFS[20]).exists() {
            write_ron(&d(DEFS[20]), &self.db.cutscenes)?;
        }
        if !self.db.animations.is_empty() || d(DEFS[21]).exists() {
            write_ron(&d(DEFS[21]), &self.db.animations)?;
        }
        if !self.db.visual_scripts.is_empty() || d(DEFS[22]).exists() {
            write_ron(&d(DEFS[22]), &self.db.visual_scripts)?;
            self.write_visual_scripts()?;
        }
        if !self.db.world_maps.is_empty() || d(DEFS[23]).exists() {
            write_ron(&d(DEFS[23]), &self.db.world_maps)?;
        }
        if !self.db.vehicles.is_empty() || d(DEFS[24]).exists() {
            write_ron(&d(DEFS[24]), &self.db.vehicles)?;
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
    /// `<root>/saves`, unless [`set_saves_dir`] chose another folder (released games).
    pub fn saves_dir(&self) -> PathBuf {
        SAVES_DIR.get().cloned().unwrap_or_else(|| self.root.join("saves"))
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

    /// Projects 0.35 would have converted are refused with the one message; a new one, and one
    /// whose `project.ron` lacks the tile size, are not.
    #[test]
    fn projects_before_0_35_are_refused() {
        let root = std::env::temp_dir().join(format!("rustpg_before_035_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("defs")).unwrap();
        let write = |cfg: &ProjectConfig| write_ron(&root.join("project.ron"), cfg).unwrap();
        let mut cfg = ProjectConfig::new("x");
        write(&cfg);
        assert!(!made_before_035(&root));
        refuse_before_035(&root).unwrap();
        cfg.rules_version = crate::srd::RULES_VERSION - 1;
        write(&cfg);
        assert_eq!(refuse_before_035(&root).unwrap_err().to_string(), MADE_BEFORE_035);
        cfg.rules_version = crate::srd::RULES_VERSION;
        cfg.tile_size = 16;
        write(&cfg);
        assert!(made_before_035(&root));
        std::fs::write(root.join("project.ron"), format!("(name: \"x\", start_map: \"a\", start_spawn: \"b\", rules_version: {})", crate::srd::RULES_VERSION)).unwrap();
        assert!(!made_before_035(&root), "no tile size written: 32 px");
        std::fs::write(root.join("defs/tilesets.ron"), "[]").unwrap();
        assert!(made_before_035(&root), "tiles");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One entry that can't be read (an unknown enum variant, a typo) is left out with a
    /// warning; the rest of the file loads. A broken list is still an error.
    #[test]
    fn unreadable_entries_are_left_out() {
        let text = r#"[
            (id: "a", name: "A", icon: (sheet: "s", frame: 0)),
            (id: "b", name: "B", icon: (sheet: "s", frame: 1), use_on: NoSuchVariant),
            (id: "c", name: "C", icon: (sheet: "s", frame: 2)),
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
        let ok: Vec<crate::defs::ItemDef> = parse_list(Some(r#"[(id: "a", name: "A", icon: (sheet: "s", frame: 0))]"#.into()), "items", &mut |_| panic!("healthy")).unwrap();
        assert_eq!(ok.len(), 1);
    }

    /// Projects of earlier versions have no eight facings setting: the default, and saving the
    /// default leaves project.ron as it was. One that still names the pose atlas's size (0.36 to
    /// 0.38's `model_atlas_mb`, gone in 0.39: the figures are drawn live) loads, the field
    /// passed over (serde leaves fields it doesn't know alone), and is saved without it.
    #[test]
    fn eight_facings_default_and_the_atlas_size_is_passed_over() {
        let c: ProjectConfig = ron::from_str(include_str!("../tests/fixtures/project-0.35.0/project.ron")).unwrap();
        assert!(c.eight_facings);
        assert!(!ron::to_string(&c).unwrap().contains("eight_facings"));
        let tmp = std::env::temp_dir().join(format!("rustpg-atlas-mb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut text = ron::to_string(&c).unwrap();
        text.insert_str(text.rfind(')').unwrap(), ", model_atlas_mb: 256");
        assert!(text.contains("model_atlas_mb: 256"));
        std::fs::write(tmp.join("project.ron"), &text).unwrap();
        let p = Project::load(&tmp).expect("a project naming the old atlas size loads");
        assert_eq!(p.config.name, c.name);
        p.save_config().unwrap();
        assert!(!std::fs::read_to_string(tmp.join("project.ron")).unwrap().contains("model_atlas_mb"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
