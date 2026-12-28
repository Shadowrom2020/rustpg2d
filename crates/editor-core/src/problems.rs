//! *Problems*: one list of everything that is broken in the project, collected from the checks
//! that exist elsewhere (the definitions' references, map objects and zones, the script check
//! and compiler, translation templates, the export's project check, objects a map file had to
//! leave out). Each entry is an error (something is missing or can't work) or a warning
//! (probably unintended) and leads to its place like a search hit. The list is rebuilt when
//! something is saved (and on *Refresh*); maps that didn't change aren't read again.

use rustpg_engine::dialog_codes as dc;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use rustpg_engine::defs::{CharacterDef, PropDef};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::Trigger;
use rustpg_engine::map::{Map, ZoneKind};
use rustpg_engine::refactor::RefKind;

use crate::filestamp::FileStamp;
use crate::workspace::Workspace;
use crate::search::Target;

/// How bad a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }

    pub fn parse(s: &str) -> Option<Severity> {
        match s.trim().to_lowercase().as_str() {
            "error" | "errors" | "e" => Some(Severity::Error),
            "warning" | "warnings" | "w" => Some(Severity::Warning),
            _ => None,
        }
    }
}

/// Where a problem is (the panel's filter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Project,
    Definitions,
    Maps,
    Scripts,
    Translations,
}

impl Area {
    pub const ALL: [Area; 5] = [Area::Project, Area::Definitions, Area::Maps, Area::Scripts, Area::Translations];

    pub fn name(self) -> &'static str {
        match self {
            Area::Project => "project",
            Area::Definitions => "definitions",
            Area::Maps => "maps",
            Area::Scripts => "scripts",
            Area::Translations => "translations",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Area::Project => "Project",
            Area::Definitions => "Definitions",
            Area::Maps => "Maps",
            Area::Scripts => "Scripts",
            Area::Translations => "Translations",
        }
    }

    pub fn parse(s: &str) -> Option<Area> {
        let s = s.trim().to_lowercase();
        Area::ALL.into_iter().find(|a| a.name() == s || a.name().trim_end_matches('s') == s)
    }
}

/// One entry of the list.
#[derive(Clone, Debug)]
pub struct Problem {
    pub severity: Severity,
    pub area: Area,
    /// Whose problem it is ("item potion", "map village: entity 12 (guard)").
    pub place: String,
    pub text: String,
    pub target: Target,
}

/// A setting of the game a problem asks to be chosen (*Choose one…* in the Problems tab).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// *No player character is set*: the character the player plays.
    Player,
    /// *The start map '…' does not exist*: the map the game starts on.
    StartMap,
}

impl Choice {
    /// What is chosen from.
    pub fn kind(self) -> RefKind {
        match self {
            Choice::Player => RefKind::Character,
            Choice::StartMap => RefKind::Map,
        }
    }

    /// "the player character", "the start map".
    pub fn label(self) -> &'static str {
        match self {
            Choice::Player => "the player character",
            Choice::StartMap => "the start map",
        }
    }
}

/// A fix of one step for a problem of the project (*Add a spawn point*, *Switch it off*).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickFix {
    /// *The start map has no spawn point '…'*: one added on its free tile nearest the middle.
    SpawnPoint,
    /// *The plugin '…' needs script API …*: the plugin switched off (the game leaves it out
    /// anyway; its files and values stay).
    PluginOff(String),
    /// The same: the asset library's version of the plugin, which this engine runs.
    PluginFromLibrary(String),
    /// *The window is on a wall between two rooms*: it is taken away (map, tile).
    TakeWindow(String, (i32, i32)),
    /// *The stair leads to the level …, but nothing there leads back*: a portal back beside the
    /// spawn it arrives at, to a spawn beside this one (map, the portal's uid).
    WayBack(String, u32),
    /// *Takes part in fights but has no stat block*: the SRD's commoner as its stat block (the
    /// character's id), to fill in.
    CommonerBlock(String),
}

/// The problem of a character that fights without a stat block ([`QuickFix::CommonerBlock`]).
pub const NO_STAT_BLOCK: &str = "takes part in fights but has no stat block: it fights as the SRD's commoner";
/// The same said of a character that keeps out of fights.
pub const NO_BYSTANDERS_BLOCK: &str = "has no stat block: every character has one, the SRD's commoner's unless it is somebody else (it takes no part in fights now, so nothing can harm it)";

impl QuickFix {
    /// The button's words.
    pub fn label(&self) -> String {
        match self {
            QuickFix::SpawnPoint => "Add a spawn point".into(),
            QuickFix::PluginOff(_) => "Switch it off".into(),
            QuickFix::PluginFromLibrary(_) => "Take the library's version".into(),
            QuickFix::TakeWindow(..) => "Take it away".into(),
            QuickFix::WayBack(..) => "Add the way back".into(),
            QuickFix::CommonerBlock(_) => "Give it the commoner's stat block".into(),
        }
    }

    /// What it does, on hover.
    pub fn help(&self) -> String {
        match self {
            QuickFix::SpawnPoint => "Puts the spawn point the game starts at on the start map's free tile nearest its middle (one step: move it later with the Zones tool)".into(),
            QuickFix::PluginOff(id) => format!("The game leaves {id} out anyway; switched off it says nothing more. Its files and values stay: switch it on again once this editor runs it"),
            QuickFix::PluginFromLibrary(id) => format!("The asset library has a version of {id} this engine runs: it replaces the project's (the old folder is kept under editor/backup)"),
            QuickFix::TakeWindow(map, (x, y)) => format!("Takes the window at tile {x}, {y} of {map} away (one step; Undo brings it back)"),
            QuickFix::WayBack(map, _) => format!("On the level it leads to, a portal back to {map} beside the spawn it arrives at, and a spawn for it beside this one (one step each map)"),
            QuickFix::CommonerBlock(id) => format!("Writes the SRD's commoner into {id}'s stat block (what it fights as now), to change on its Rules (one step)"),
        }
    }
}

impl Problem {
    /// The setting this problem asks to be chosen (the texts of the export's pre-flight,
    /// `release::check`), if it is one of those.
    pub fn choice(&self) -> Option<Choice> {
        if self.text.starts_with("No player character is set") {
            Some(Choice::Player)
        } else if self.text.starts_with("The start map '") {
            Some(Choice::StartMap)
        } else {
            None
        }
    }

    /// The fixes of one step this problem offers (the texts of the export's pre-flight,
    /// `release::check`); `library` = the asset library's plugins with their script API.
    pub fn quick_fixes(&self, library: &[(String, String)]) -> Vec<QuickFix> {
        if self.text.starts_with(crate::interiorcheck::INNER_WINDOW) {
            // (Its place: "map NAME: LABEL at X,Y".)
            let at = self.place.rsplit(" at ").next().and_then(|xy| xy.split_once(',')).and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
            if let (Target::Map(map), Some(at)) = (&self.target, at) {
                return vec![QuickFix::TakeWindow(map.clone(), at)];
            }
        }
        if self.text.starts_with(crate::interiorcheck::NO_WAY_BACK) {
            if let Target::Zone(map, uid) = &self.target {
                return vec![QuickFix::WayBack(map.clone(), *uid)];
            }
        }
        if self.text == NO_STAT_BLOCK || self.text == NO_BYSTANDERS_BLOCK {
            if let Target::Def(RefKind::Character, id) = &self.target {
                return vec![QuickFix::CommonerBlock(id.clone())];
            }
        }
        if self.text.starts_with("The start map has no spawn point") {
            return vec![QuickFix::SpawnPoint];
        }
        if let Some(rest) = self.text.strip_prefix("The plugin '").filter(|_| self.text.contains("' needs script API")) {
            let id = rest.split('\'').next().unwrap_or_default().to_string();
            let mut out = vec![QuickFix::PluginOff(id.clone())];
            if library.iter().any(|(l, api)| *l == id && rustpg_engine::plugins::api_fits(api)) {
                out.push(QuickFix::PluginFromLibrary(id));
            }
            return out;
        }
        Vec::new()
    }

    /// What kind of problem it is, whatever it is about: the sentence without what it names
    /// (quoted ids, the words in between). "fits elf, …, none of which is a figure" and "fits
    /// dwarf, …" are one kind. The Problems list folds many of a kind.
    pub fn kind(&self) -> String {
        let mut plain = String::new();
        let mut quoted = false;
        for c in self.text.chars() {
            if c == '"' {
                quoted = !quoted;
            } else if !quoted {
                plain.push(c);
            }
        }
        let words: Vec<&str> = plain.split_whitespace().collect();
        let last = words.len().saturating_sub(3).max(1).min(words.len());
        format!("{}|{}|{} {}", self.severity.name(), self.area.name(), words.first().copied().unwrap_or_default(), words[last..].join(" "))
    }

    /// One line for scripts and the agent server.
    pub fn line(&self) -> String {
        format!("{} [{}] {}: {}", self.severity.name(), self.area.name(), self.place, self.text)
    }

    /// The definition it says doesn't exist (a broken reference: [`refers_text`], [`own_text`]),
    /// for the fixes the Problems panel offers.
    pub fn missing(&self) -> Option<(RefKind, String)> {
        let rest = self.text.strip_prefix("refers to ").or_else(|| self.text.strip_prefix("its "))?;
        let (kind, rest) = rest.split_once(" \"")?;
        let id = rest.strip_suffix("\", which doesn't exist").or_else(|| rest.strip_suffix("\" doesn't exist"))?;
        Some((RefKind::parse(kind)?, id.to_string()))
    }
}

/// "refers to item "potion", which doesn't exist": the text of a broken reference.
fn refers_text(kind: RefKind, id: &str) -> String {
    format!("refers to {} \"{id}\", which doesn't exist", kind.name())
}

/// "its prop "chest" doesn't exist": the text for something placed whose definition is gone.
fn own_text(kind: RefKind, id: &str) -> String {
    format!("its {} \"{id}\" doesn't exist", kind.name())
}

/// A map as read from its file (cached until the file changes).
struct MapFile {
    stamp: FileStamp,
    map: Option<Map>,
    /// What loading left out, or why it failed.
    warnings: Vec<String>,
    /// Fields the game doesn't know (`unknownfields.rs`).
    unknown: Vec<crate::unknownfields::InFile>,
}

/// The *Problems* panel.
#[derive(Default)]
pub struct Problems {
    pub open: bool,
    pub list: Vec<Problem>,
    /// The project changed since the list was made (a step of the history, an undo, files
    /// written by agents or read again): the list may be out of date.
    pub stale: bool,
    /// Has the list been built since the project opened?
    pub built: bool,
    pub show_errors: bool,
    pub show_warnings: bool,
    /// Only this area (None = all).
    pub area: Option<Area>,
    /// What loading the definitions left out (kept until they are saved again).
    pub defs_warnings: Vec<String>,
    maps: HashMap<String, MapFile>,
    /// When the maps were last read for the factions' members (`ui::now()`).
    factions_read: f64,
    /// The kinds ([`Problem::kind`]) shown in full though there are many of them.
    pub unfolded: BTreeSet<String>,
    /// The export's project check, asked again only when what it reads changed (`projectcheck.rs`).
    pub check_memo: crate::projectcheck::CheckMemo,
    /// The fields the game doesn't know in `project.ron` and the definitions' files, as they were read (`unknownfields.rs`).
    pub(crate) unknown_fields: crate::unknownfields::FilesRead,
    /// The clips in each model's files, for the models not loaded (`Workspace::problem_clips`).
    clips: HashMap<String, ClipsRead>,
}

/// A model's files as they were read for their clips (their modified times and lengths), and the
/// clips' names (None: a file couldn't be read).
type ClipsRead = (Vec<(String, FileStamp)>, Option<Vec<String>>);

/// A group of the Problems panel: (severity, area, the entries shown, the kinds folded with how
/// many of each are hidden).
pub type Group<'a> = (Severity, Area, Vec<&'a Problem>, Vec<(String, usize)>);

/// How many entries of one kind the list shows before it folds the rest.
pub const FOLD_AFTER: usize = 20;

impl Problems {
    pub fn new() -> Self {
        Problems { show_errors: true, show_warnings: true, ..Default::default() }
    }

    /// The fields the game doesn't know in the maps' files, by map.
    pub(crate) fn unknown_map_fields(&self) -> impl Iterator<Item = &crate::unknownfields::InFile> {
        let mut maps: Vec<_> = self.maps.iter().collect();
        maps.sort_by_key(|(name, _)| *name);
        maps.into_iter().flat_map(|(_, f)| &f.unknown)
    }

    pub fn counts(&self) -> (usize, usize) {
        let e = self.list.iter().filter(|p| p.severity == Severity::Error).count();
        (e, self.list.len() - e)
    }

    /// `problems=errors/warnings` for `status` (`-` before the first check).
    pub fn status(&self) -> String {
        if !self.built {
            return "-".into();
        }
        let (e, w) = self.counts();
        format!("{e}/{w}")
    }

    /// The list as the panel shows it: errors first, then warnings, each by area; in a group
    /// the entries of a kind past [`FOLD_AFTER`] are folded (unless unfolded): (severity, area,
    /// entries, folded kinds with how many are hidden).
    pub fn groups(&self) -> Vec<Group<'_>> {
        let mut out = Vec::new();
        for sev in [Severity::Error, Severity::Warning] {
            for area in Area::ALL {
                let all: Vec<&Problem> = self.list.iter().filter(|p| p.severity == sev && p.area == area).collect();
                if all.is_empty() {
                    continue;
                }
                let mut seen: BTreeMap<String, usize> = BTreeMap::new();
                let mut shown = Vec::new();
                for p in all {
                    let kind = p.kind();
                    let n = seen.entry(kind.clone()).or_default();
                    *n += 1;
                    if *n <= FOLD_AFTER || self.unfolded.contains(&kind) {
                        shown.push(p);
                    }
                }
                let folded = seen.into_iter().filter(|(k, n)| *n > FOLD_AFTER && !self.unfolded.contains(k)).map(|(k, n)| (k, n - FOLD_AFTER)).collect();
                out.push((sev, area, shown, folded));
            }
        }
        out
    }

    /// A map as the last check read it from its file.
    pub(crate) fn checked_map(&self, name: &str) -> Option<&Map> {
        self.maps.get(name).and_then(|f| f.map.as_ref())
    }

    /// The entries the filters let through.
    pub fn shown(&self) -> Vec<&Problem> {
        self.list.iter().filter(|p| (p.severity == Severity::Error && self.show_errors || p.severity == Severity::Warning && self.show_warnings) && self.area.is_none_or(|a| a == p.area)).collect()
    }
}

/// `text` cut to `n` characters.
fn shorten(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(n).collect::<String>())
    }
}

/// The line of a compiler message ("… (line 12, position 4)").
pub(crate) fn message_line(msg: &str) -> Option<usize> {
    let i = msg.rfind("line ")?;
    msg[i + 5..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// The character offset of the start of `line` (1-based) in `src`.
fn line_offset(src: &str, line: usize) -> usize {
    src.split_inclusive('\n').take(line.saturating_sub(1)).map(|l| l.chars().count()).sum()
}

/// What an entity names beyond its definition: its own triggers, loot, shop, look, gear,
/// portrait, container and lock, as the definitions that hold the same fields see them.
fn entity_refs(e: &rustpg_engine::entity::EntityInstance) -> Vec<(RefKind, String)> {
    let mut c = CharacterDef { triggers: e.triggers.clone(), shop: e.shop.clone(), portrait: e.portrait.clone().unwrap_or_default(), ..Default::default() };
    if let Some(l) = &e.loot {
        c.loot = l.clone();
    }
    if let Some(a) = &e.appearance {
        c.appearance = a.clone();
    }
    if let Some(eq) = &e.equipment {
        c.equipment = eq.clone();
    }
    if let Some(inv) = &e.inventory {
        c.inventory = inv.clone();
    }
    let mut out = rustpg_engine::refactor::refs_of_character(&c);
    let p = PropDef { container: e.container.clone(), lock: e.lock.clone(), ..Default::default() };
    out.extend(rustpg_engine::refactor::refs_of_prop(&p));
    for s in &e.schedule {
        out.push((RefKind::Map, s.map.clone()));
    }
    out.retain(|(_, id)| !id.is_empty());
    out.sort();
    out.dedup();
    out
}

impl Workspace {
    /// Sets what a problem asked to be chosen (`Problem::choice`): the player character, the
    /// start map. One step; the project is checked again.
    pub fn choose_setting(&mut self, choice: Choice, id: &str) -> Result<String, String> {
        let exists = match choice {
            Choice::Player => self.project.db.character(id).is_some(),
            Choice::StartMap => self.maps.iter().any(|m| m == id),
        };
        if !exists {
            return Err(format!("there is no {} \"{id}\"", choice.kind().label().to_lowercase()));
        }
        let mut c = self.project.config.clone();
        match choice {
            Choice::Player => c.player = id.to_string(),
            Choice::StartMap => c.start_map = id.to_string(),
        }
        let value = serde_json::to_value(&c).map_err(|e| e.to_string())?;
        self.set_config_value(value)?;
        // (Checked again at once, as the other fixes do: the entry goes.)
        self.refresh_problems();
        let label = choice.label();
        Ok(format!("{}{} is {id} now", label[..1].to_uppercase(), &label[1..]))
    }

    /// Does a fix of one step ([`Problem::quick_fixes`]) and checks the list again.
    pub fn quick_fix(&mut self, fix: &QuickFix) -> Result<String, String> {
        let said = match fix {
            QuickFix::SpawnPoint => self.add_start_spawn()?,
            QuickFix::PluginOff(id) => {
                self.set_plugin_enabled(id, false)?;
                format!("{id} is switched off")
            }
            QuickFix::PluginFromLibrary(id) => self.add_plugin_from_library(id)?,
            QuickFix::TakeWindow(map, at) => self.take_inner_window(map, *at)?,
            QuickFix::WayBack(map, uid) => self.add_way_back(map, *uid)?,
            QuickFix::CommonerBlock(id) => self.give_commoner_block(id)?,
        };
        self.refresh_problems();
        Ok(said)
    }

    /// *Give it the commoner's stat block*: the SRD's commoner as character `id`'s stat block (one
    /// step), for a character that fights without one.
    pub fn give_commoner_block(&mut self, id: &str) -> Result<String, String> {
        let Some(k) = self.project.db.characters.iter().position(|c| c.id == id) else { return Err(format!("there is no character \"{id}\"")) };
        if self.project.db.characters[k].stats.is_some() {
            return Err(format!("{id} has a stat block already"));
        }
        self.begin(&format!("Give {id} the commoner's stat block"));
        self.project.db.characters[k].stats = Some(rustpg_engine::srd::commoner());
        self.project.db.reindex();
        self.defs_dirty = true;
        Ok(format!("{id} has the SRD's commoner as its stat block now: change it on its Rules"))
    }

    /// The asset library's plugins with the script API each needs (for [`Problem::quick_fixes`]).
    pub fn library_plugin_apis(&mut self) -> Vec<(String, String)> {
        self.library_plugins().into_iter().map(|p| (p.id, p.def.api)).collect()
    }

    /// Does `id` of `kind` exist (maps included; an empty id counts as "none chosen")?
    /// *Create it*: a fresh definition under exactly the id something refers to, so the
    /// reference leads somewhere again (one step; the list is checked again).
    pub fn create_missing(&mut self, kind: RefKind, id: &str) -> Result<String, String> {
        if !kind.is_def() {
            return Err(format!("a {} can't be made from here", kind.label().to_lowercase()));
        }
        if self.project.db.has(kind, id) {
            return Err(format!("{} \"{id}\" is there already", kind.label()));
        }
        self.new_def(kind, id)?;
        self.begin(&format!("Create the missing {} {id}", kind.label().to_lowercase()));
        self.defs_dirty = true;
        self.refresh_refs();
        self.refresh_problems();
        Ok(format!("Made {} \"{id}\": it is empty, fill it in", kind.label().to_lowercase()))
    }

    /// *From the library*: the library's asset of that id, with what it needs (one step).
    pub fn add_missing_from_library(&mut self, kind: RefKind, id: &str) -> Result<String, String> {
        self.lib.ensure_loaded();
        if !self.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, id)) {
            return Err(format!("the asset library has no {} \"{id}\"", kind.label().to_lowercase()));
        }
        self.begin(&format!("Add the missing {} {id} from the library", kind.label().to_lowercase()));
        let said = self.library_to_project(&[(kind, id.to_string())]).map_err(|e| format!("{e:#}"))?;
        self.refresh_refs();
        self.refresh_problems();
        Ok(said)
    }

    /// The field of its definition a problem is about, as a JSON pointer into the definition
    /// (`/teaches`, `/icon/sheet`, `/appearance/model`): where a form marks it. `None` when it
    /// isn't a definition's or no field can be told (the form's header says it then).
    pub fn problem_field(&self, p: &Problem) -> Option<String> {
        let Target::Def(kind, id) = &p.target else { return None };
        let value = self.def_value(*kind, id)?;
        let node = crate::schema::of_kind(*kind)?;
        // A text of the definition that is `text`, at a field that may hold it (`kinds`: one
        // that names a definition of one of them; empty: any text).
        let find = |text: &str, kinds: &[RefKind]| -> Option<String> {
            let mut found = None;
            crate::schema::texts(node, &value, &mut |site, pointer, t| {
                let fits = kinds.is_empty() || crate::schema::reference(site).iter().any(|k| kinds.contains(k)) || kinds.contains(&RefKind::Skill) && site.ends_with(".skill");
                if found.is_none() && t == text && fits && !pointer.ends_with("#key") {
                    found = Some(pointer.to_string());
                }
            });
            found
        };
        if let Some((rk, rid)) = p.missing() {
            return find(&rid, &[rk]).or_else(|| find(&rid, &[]));
        }
        let t = p.text.as_str();
        let file_field = || crate::schema::FILES.iter().find(|(site, ..)| site.split_once('.').is_some_and(|(ty, _)| ty == node.ty)).map(|(site, ..)| format!("/{}", site.split_once('.').map_or("", |x| x.1)));
        if t == "has no file" {
            return file_field();
        }
        if let Some(f) = t.strip_prefix("its file ").and_then(|r| r.strip_suffix(" is missing")) {
            return find(f, &[]).or_else(file_field);
        }
        // (An icon: the field naming the file, or the kind's icon field.)
        if let Some(rest) = t.strip_prefix("its icon ") {
            return find(rest.split(' ').next().unwrap_or(""), &[]).or_else(file_field);
        }
        if t.starts_with("it has no icon") {
            return file_field();
        }
        if t.starts_with("its licence file ") {
            return Some("/license".into());
        }
        if t.starts_with("its 3D model ") || t.starts_with("has no 3D model") {
            return Some("/appearance/model".into());
        }
        if t.starts_with("is shown as ") {
            return Some("/wear".into());
        }
        if t.starts_with("is a piece without a slot") {
            return Some("/part/slot".into());
        }
        if t.starts_with("fits ") {
            return Some("/part/fits".into());
        }
        if let Some(rest) = t.strip_prefix("wears ").and_then(|r| r.split_once(',')) {
            return find(rest.0, &[]);
        }
        if let Some(name) = t.strip_prefix("names the animation ").and_then(|r| r.split_once(',')) {
            return find(name.0, &[]);
        }
        if let Some(rest) = t.strip_prefix("its animation ") {
            let anim = rest.split(' ').next().unwrap_or("");
            let clips = value.get("clips").and_then(serde_json::Value::as_array)?;
            return clips.iter().position(|c| c.get("anim").and_then(serde_json::Value::as_str) == Some(anim)).map(|k| format!("/clips/{k}/clip"));
        }
        if t.contains("faction") {
            return value.get("faction").map(|_| "/faction".to_string());
        }
        if let Some(f) = t.strip_prefix("runs the script function ").and_then(|r| r.split_once("()")) {
            return find(f.0, &[]);
        }
        // Else a quoted name of it, wherever the definition holds that text.
        let quoted: Vec<&str> = t.split('"').skip(1).step_by(2).collect();
        quoted.into_iter().find_map(|q| find(q, &[]))
    }

    fn problem_id_exists(&self, kind: RefKind, id: &str) -> bool {
        id.is_empty()
            || match kind {
                RefKind::Map => self.maps.iter().any(|m| m == id),
                // A proficiency: an SRD skill, tool, ability or saving throw (or ability:tool).
                RefKind::Skill => rustpg_engine::srd::abilities::is_known_proficiency(id) || rustpg_engine::srd::Spec::parse(id, false).is_some(),
                // (The *Has class* condition also takes a subclass.)
                RefKind::Class => self.project.db.class(id).is_some() || self.project.db.classes.iter().any(|c| c.subclass(id).is_some()),
                // (A call node calls a visual script or a text script's function.)
                RefKind::VisualScript => self.project.db.has(kind, id) || self.refs.functions.iter().any(|f| f == id),
                _ => self.project.db.has(kind, id),
            }
    }

    /// Placed characters with a faction of their own, on every map (the open one as edited):
    /// (map, uid, label, faction). Reads changed map files at most every two seconds.
    pub fn placed_factions(&mut self) -> Vec<(String, u32, String, String)> {
        let now = crate::now();
        if now - self.problems.factions_read > 2.0 || self.problems.maps.is_empty() {
            self.problems.factions_read = now;
            self.problem_maps();
        }
        let open = self.doc.as_ref().map(|d| &d.map).filter(|m| !crate::structdoc::is_scratch(&m.name));
        let mut maps: Vec<&Map> = self.problems.maps.values().filter_map(|f| f.map.as_ref()).filter(|m| open.is_none_or(|o| o.name != m.name)).collect();
        maps.extend(open);
        let mut out: Vec<(String, u32, String, String)> = maps
            .into_iter()
            .flat_map(|m| m.entities.iter().filter(|e| e.kind == EntityKind::Character && !e.faction.is_empty()).map(|e| (m.name.clone(), e.uid, e.label(), e.faction.clone())))
            .collect();
        out.sort();
        out
    }

    /// The items, props and characters nothing places or names: no map has one placed (as a
    /// thing, a decoration, a spawner's or an encounter's), no definition, setting or event
    /// names it, and no script mentions its id. (The other kinds' unused ones are what the
    /// clean-up of unused files finds.) The open map counts as it is edited.
    pub fn unused_placeables(&mut self) -> BTreeSet<(RefKind, String)> {
        use crate::schema;
        let kinds = [RefKind::Item, RefKind::Prop, RefKind::Character];
        let mut used: BTreeSet<(RefKind, String)> = BTreeSet::new();
        // A text at a field that names one of the kinds.
        let mut note = |node: schema::Node, value: &serde_json::Value| {
            schema::texts(node, value, &mut |site, _, text| {
                for k in schema::reference(site) {
                    if kinds.contains(k) {
                        used.insert((*k, text.to_string()));
                    }
                }
            });
        };
        let db = &self.project.db;
        for k in RefKind::DEFS {
            let Some(node) = schema::of_kind(k) else { continue };
            for id in db.ids_of(k) {
                if let Some(v) = self.def_value(k, &id) {
                    note(node, &v);
                }
            }
        }
        if let Ok(v) = serde_json::to_value(&self.project.config) {
            note(schema::project(), &v);
        }
        self.problem_maps();
        let open = self.doc.as_ref().map(|d| &d.map).filter(|m| !crate::structdoc::is_scratch(&m.name));
        let mut maps: Vec<&Map> = self.problems.maps.values().filter_map(|f| f.map.as_ref()).filter(|m| open.is_none_or(|o| o.name != m.name)).collect();
        maps.extend(open);
        let mut decor: Vec<String> = Vec::new();
        for map in maps {
            for e in &map.entities {
                if let Ok(v) = serde_json::to_value(e) {
                    note(schema::entity(), &v);
                }
            }
            for z in &map.zones {
                if let Ok(v) = serde_json::to_value(z) {
                    note(schema::zone(), &v);
                }
            }
            for t in &map.triggers {
                if let Ok(v) = serde_json::to_value(t) {
                    note(schema::trigger(), &v);
                }
            }
            decor.extend(map.decor_defs.iter().cloned());
        }
        used.extend(decor.into_iter().map(|d| (RefKind::Prop, d)));
        // A script that mentions the id (in quotes) uses it.
        let scripts: String = self.project.script_files().iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect::<Vec<_>>().join("\n");
        let mut out = BTreeSet::new();
        for k in kinds {
            for id in self.project.db.ids_of(k) {
                let named = used.contains(&(k, id.clone())) || scripts.contains(&format!("\"{id}\""));
                // (The player's character and money are used by the game itself: the purse pays
                // in coins by their worth.)
                let by_rule = (k == RefKind::Character && self.project.config.player == id) || (k == RefKind::Item && self.project.db.item(&id).is_some_and(|i| i.coin_cp > 0));
                if !named && !by_rule {
                    out.insert((k, id));
                }
            }
        }
        out
    }

    /// The clips of the models not loaded, for the check of their animations: read from their
    /// files' JSON alone (`model::clip_names_in_file`: no mesh or picture), again only when a file
    /// changed. A loaded model is checked against its own clips (what plays) instead; loading
    /// every model to check it is what the editor doesn't do.
    fn problem_clips(&mut self) {
        let mut kept = std::mem::take(&mut self.problems.clips);
        let root = &self.project.root;
        for m in self.project.db.models.iter().filter(|m| m.rig.is_none() && !m.clips.is_empty() && !self.assets.models.is_loaded(&m.id)) {
            let files: Vec<&String> = std::iter::once(&m.file).chain(&m.clip_files).chain(&m.shared_clips).collect();
            // (Kept by the files it was read from: another file in the model's list is another key.)
            let still = |r: &mut ClipsRead| r.0.len() == files.len() && r.0.iter_mut().zip(&files).all(|((name, s), f)| name == *f && s.still_kept(&root.join(f)));
            let read = match kept.remove(&m.id).and_then(|mut r| still(&mut r).then_some(r)) {
                Some(r) => r,
                None => {
                    let stamps = files.iter().map(|f| ((*f).clone(), FileStamp::of(&root.join(f)))).collect();
                    let names: Option<Vec<String>> = files.iter().map(|f| rustpg_engine::model::clip_names_in_file(&root.join(f)).ok()).collect::<Option<Vec<_>>>().map(|n| n.concat());
                    (stamps, names)
                }
            };
            self.problems.clips.insert(m.id.clone(), read);
        }
    }

    /// The clips model `id`'s files have: a loaded model's own, else what [`Workspace::problem_clips`]
    /// read (None: not known, a file couldn't be read).
    fn clips_of(&self, id: &str) -> Option<Vec<String>> {
        if self.assets.models.is_loaded(id) {
            return self.assets.models.info(id).map(|i| i.clips.into_iter().map(|c| c.0).collect());
        }
        self.problems.clips.get(id).and_then(|r| r.1.clone())
    }

    /// Reads the maps whose files changed since the last check.
    fn problem_maps(&mut self) {
        let names: BTreeSet<String> = self.maps.iter().cloned().collect();
        self.problems.maps.retain(|n, _| names.contains(n));
        for name in names {
            let path = self.project.map_path(&name);
            if self.problems.maps.get_mut(&name).is_some_and(|f| f.stamp.there() && f.stamp.still_kept(&path)) {
                continue;
            }
            let stamp = FileStamp::of(&path);
            let mut warnings = Vec::new();
            let mut unknown = Vec::new();
            let map = match rustpg_engine::map::io::load_with_meta(&path, &mut |w| warnings.push(w)) {
                Ok((m, meta)) => {
                    unknown = crate::unknownfields::in_map(&name, &meta);
                    Some(m)
                }
                Err(e) => {
                    warnings.push(crate::project_file::creator_words(&format!("{e:#}")));
                    None
                }
            };
            self.problems.maps.insert(name, MapFile { stamp, map, warnings, unknown });
        }
    }

    /// Checks the whole project and replaces the list.
    pub fn refresh_problems(&mut self) {
        // What was changed before the check (a fix that checks again at once) is a step
        // noticed now, not a change since the check.
        self.history_frame(None);
        self.problem_maps();
        self.problem_clips();
        let mut out = Vec::new();
        self.definition_problems(&mut out);
        self.map_problems(&mut out);
        self.party_problems(&mut out);
        self.schedule_problems(&mut out);
        self.interior_problems(&mut out);
        self.world_map_problems(&mut out);
        self.vehicle_problems(&mut out);
        self.unknown_field_problems(&mut out);
        // Icons: none, a file missing, not a picture or too large (the game shows a stand-in).
        for (kind, id, text) in self.icon_problems() {
            out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: format!("{} {id}", kind.name()), text, target: Target::Def(kind, id) });
        }
        // Props drawn as a 3D model that didn't load (known once something asked for it: the
        // editor loads a model when it is first shown): the game draws a plain box for it.
        for p in &self.project.db.props {
            let models: BTreeSet<String> = (0..=p.states.len()).filter(|&k| p.state_look(k).0.is_empty()).map(|k| p.model_at(k).into_owned()).filter(|m| !m.is_empty()).collect();
            for m in models {
                if let Some(why) = self.assets.models.error_of(&m) {
                    out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: format!("prop {}", p.id), text: format!("its 3D model {m} doesn't load ({}): the game draws a plain box in its place", why.trim_start_matches(&format!("model {m}: "))), target: Target::Def(RefKind::Prop, p.id.clone()) });
                }
            }
        }
        self.script_problems(&mut out);
        self.visual_script_problems(&mut out);
        self.translation_problems(&mut out);
        let check = self.project_check();
        self.project_problems(&mut out, check);
        out.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.area.cmp(&b.area)).then(a.place.cmp(&b.place)));
        self.problems.list = out;
        self.problems.stale = false;
        self.problems.built = true;
    }

    /// Unknown ids a trigger list names, and the script functions it runs that don't exist.
    fn trigger_problems(&self, ts: &[Trigger], area: Area, place: &str, target: &Target, out: &mut Vec<Problem>) {
        for f in crate::mcp::exec_maps::functions_in(ts) {
            // (Play cutscene may name a cut-scene asset instead.)
            if !self.refs.functions.contains(&f) && self.project.db.cutscene(&f).is_none() {
                out.push(Problem { severity: Severity::Error, area, place: place.to_string(), text: format!("runs the script function {f}(), which isn't defined in scripts/"), target: target.clone() });
            }
        }
    }

    fn definition_problems(&self, out: &mut Vec<Problem>) {
        let db = &self.project.db;
        // (Where things stand, for the quests: from the maps just read.)
        let places = if db.quests.is_empty() { Default::default() } else { self.places_checked() };
        let quest_cx = (!db.quests.is_empty()).then(|| self.quest_cx(&places));
        for k in RefKind::DEFS {
            for id in db.ids_of(k) {
                let place = format!("{} {id}", k.name());
                let target = Target::Def(k, id.clone());
                let mut missing: Vec<(RefKind, String)> = db.refs_of(k, &id).into_iter().filter(|(rk, rid)| !self.problem_id_exists(*rk, rid)).collect();
                missing.sort();
                missing.dedup();
                for (rk, rid) in missing {
                    out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: refers_text(rk, &rid), target: target.clone() });
                }
                let triggers = match k {
                    RefKind::Item => db.item(&id).map(|d| d.on_use.clone()),
                    RefKind::Prop => db.prop(&id).map(|d| d.triggers.clone()),
                    RefKind::Character => db.character(&id).map(|d| d.triggers.clone()),
                    // A quest's action lists (steps, rewards), checked like triggers.
                    RefKind::Quest => db.quest(&id).map(|q| {
                        let lists = q.steps.iter().flat_map(|s| [&s.on_start, &s.on_done]).chain([&q.rewards.actions]);
                        lists.map(|a| Trigger { actions: a.clone(), ..Trigger::new(rustpg_engine::events::TriggerOn::Interact) }).collect()
                    }),
                    _ => None,
                };
                self.trigger_problems(&triggers.unwrap_or_default(), Area::Definitions, &place, &target, out);
                let file = match k {
                    RefKind::Material => db.material(&id).map(|d| d.texture.clone()),
                    RefKind::Texture => db.texture(&id).map(|d| d.image.clone()),
                    RefKind::Sound => db.sound(&id).map(|d| d.file.clone()),
                    RefKind::Font => db.font(&id).map(|d| d.file.clone()),
                    _ => None,
                };
                if let Some(l) = db.font(&id).filter(|_| k == RefKind::Font).map(|d| &d.license).filter(|l| !l.is_empty() && !self.project.root.join(l).is_file()) {
                    out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("its licence file {l} is missing (exports carry it with the font)"), target: target.clone() });
                }
                if let Some(skin) = db.skin(&id).filter(|_| k == RefKind::Skin) {
                    for (part, p) in skin.pictures() {
                        let text = match db.texture(&p.texture) {
                            _ if p.texture.is_empty() => Some(format!("its {part} picture has no texture")),
                            // (A missing sheet is reported with the other missing references.)
                            None => None,
                            Some(sh) if p.corner * 2 > sh.frame_w.min(sh.frame_h) => Some(format!("its {part} picture's corner ({} px) is more than half its frame ({}x{} px)", p.corner, sh.frame_w, sh.frame_h)),
                            Some(_) => None,
                        };
                        if let Some(text) = text {
                            out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text, target: target.clone() });
                        }
                    }
                }
                if let Some(f) = file {
                    if f.is_empty() || !self.project.root.join(&f).is_file() {
                        out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: if f.is_empty() { "has no file".into() } else { format!("its file {f} is missing") }, target: target.clone() });
                    }
                }
                // A material's second texture, detail picture and chasm wall picture.
                if let Some(m) = db.material(&id).filter(|_| k == RefKind::Material) {
                    for (what, f) in [("second texture", &m.second_texture), ("detail picture", &m.detail), ("wall picture", &m.wall_texture)] {
                        if !f.is_empty() && !self.project.root.join(f).is_file() {
                            out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: format!("its {what} {f} is missing"), target: target.clone() });
                        }
                    }
                }
                if let Some(a) = db.character(&id).filter(|_| k == RefKind::Character).map(|c| &c.appearance) {
                    // Characters are 3D models; without one the mannequin stands in.
                    if !a.model.is_empty() && db.model(&a.model).is_none() {
                        out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: format!("its 3D model {} doesn't exist", a.model), target: target.clone() });
                    } else if a.model.is_empty() {
                        out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: "has no 3D model (it shows as the mannequin)".into(), target: target.clone() });
                    }
                }
                if let Some(m) = db.model(&id).filter(|_| k == RefKind::Model) {
                    for f in m.files() {
                        if f.is_empty() || !self.project.root.join(f).is_file() {
                            out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: if f.is_empty() { "has no file".into() } else { format!("its file {f} is missing") }, target: target.clone() });
                        }
                    }
                    // Mapped clips its files don't have (a clip file removed, a clip renamed).
                    if let Some(clips) = self.clips_of(&id).filter(|_| m.rig.is_none()) {
                        for c in m.clips.iter().filter(|c| !clips.contains(&c.clip)) {
                            out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("its animation {} plays the clip {}, which none of its files has", c.anim, c.clip), target: target.clone() });
                        }
                    }
                }
                if let Some(m) = db.model(&id).filter(|_| k == RefKind::Model) {
                    // Pieces: what they fit and what a figure wears must exist and be the right kind.
                    // (A piece made for many bodies fits those the project has: only one that fits
                    // none of them can't be worn. The basics' hair and beards fit every people.)
                    // (Nor is one of the pieces an item is shown as: an item brings its style for
                    // every body, and the project's bodies take theirs.)
                    let figure = |b: &String| db.model(b).is_some_and(|x| x.part.is_none());
                    let item_style = |p: &rustpg_engine::defs::ModelPart| !p.style.is_empty() && db.items.iter().any(|i| i.wear == p.style);
                    if let Some(p) = m.part.as_ref().filter(|p| !p.fits.is_empty() && !p.fits.iter().any(figure) && !item_style(p)) {
                        let shown: Vec<&str> = p.fits.iter().take(4).map(String::as_str).collect();
                        let more = if p.fits.len() > 4 { format!(" and {} more", p.fits.len() - 4) } else { String::new() };
                        out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("fits {}{more}, none of which is a figure of this project (nobody can wear it)", shown.join(", ")), target: target.clone() });
                    }
                    if m.part.as_ref().is_some_and(|p| p.slot.is_empty()) {
                        out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: "is a piece without a slot (it never shows)".into(), target: target.clone() });
                    }
                    for p in m.parts.iter().filter(|p| db.model(p).is_none_or(|x| x.part.is_none())) {
                        out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: format!("wears {p}, which is no piece of this project"), target: target.clone() });
                    }
                }
                if let Some(item) = db.item(&id).filter(|_| k == RefKind::Item) {
                    // A style no piece has: nothing would show.
                    if !item.wear.is_empty() && !db.models.iter().any(|m| m.part.as_ref().is_some_and(|p| p.style == item.wear)) {
                        out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("is shown as {}, a style no piece of this project has", item.wear), target: target.clone() });
                    }
                    // Animation names no model maps: characters play their plain animation.
                    let a = &item.anims;
                    for name in [&a.attack, &a.idle, &a.walk, &a.block].into_iter().filter(|n| !n.is_empty()) {
                        if !db.models.iter().any(|m| m.clip_of(name).is_some()) {
                            out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("names the animation {name}, which no 3D model has (characters play their plain one)"), target: target.clone() });
                        }
                    }
                }
                let faction = match k {
                    RefKind::Character => db.character(&id).map(|d| d.faction.clone()),
                    RefKind::Race => db.race(&id).map(|d| d.faction.clone()),
                    _ => None,
                };
                // (A project without factions leaves the fields dormant: library characters name theirs.)
                let factions = &self.project.config.factions;
                if let Some(f) = faction.filter(|f| !f.is_empty() && !factions.is_empty() && factions.get(f).is_none()) {
                    out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: format!("belongs to the faction \"{f}\", which isn't among the factions of the World page (it has no faction until it is added there)"), target: target.clone() });
                }
                // Every character has a stat block (the game fights one without it as the SRD's commoner);
                // the player's character is the hero, whose numbers come from the creator or its class.
                if let Some(c) = db.character(&id).filter(|c| k == RefKind::Character && c.stats.is_none() && self.project.config.player != id) {
                    let text = if c.combatant { NO_STAT_BLOCK } else { NO_BYSTANDERS_BLOCK };
                    out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: text.into(), target: target.clone() });
                }
                // Without the character creator the player character makes the hero: one without a
                // class or a stat block is a plain hero (said, not an error: it may be meant).
                if let Some(c) = db.character(&id).filter(|_| k == RefKind::Character && self.project.config.player == id && !self.project.config.creation.enabled) {
                    let class = c.class.as_ref().is_some_and(|hc| !hc.class.is_empty());
                    let text = match (class, c.stats.is_some()) {
                        (false, false) => Some("the character creator is off and the player's character has no Class and no Stat block: the hero starts as a plain level 1 character without a class, with the Rules page's ability scores"),
                        (false, true) => Some("the character creator is off and the player's character has no Class: the hero starts as a plain level 1 character without a class"),
                        (true, false) => Some("the character creator is off and the player's character has no Stat block: the hero starts with the Rules page's ability scores (and the race's increases)"),
                        (true, true) => None,
                    };
                    if let Some(text) = text {
                        out.push(Problem { severity: Severity::Warning, area: Area::Definitions, place: place.clone(), text: text.into(), target: target.clone() });
                    }
                }
                if let Some(q) = db.quest(&id).filter(|_| k == RefKind::Quest) {
                    // What the quest's tab worries about (its giver, its steps, its markers, its
                    // rewards) is the check's too: one truth, errors as errors.
                    for (error, text) in quest_cx.as_ref().and_then(|cx| self.quest_told_with(&id, &places, cx)).map(|s| s.worries).unwrap_or_default() {
                        out.push(Problem { severity: if error { Severity::Error } else { Severity::Warning }, area: Area::Definitions, place: place.clone(), text, target: target.clone() });
                    }
                    // Quest objects (placed things) and where Talk steps lead first (also zones): on
                    // their map under that name.
                    let objects = q.objects.iter().map(|o| (o, false));
                    let first = q.steps.iter().map(|s| &s.first_to).filter(|t| !t.is_empty()).map(|o| (o, true));
                    for (o, zones) in objects.chain(first) {
                        let placed = self.problems.maps.get(o.map.trim()).and_then(|f| f.map.as_ref()).map(|m| m.entities.iter().any(|e| e.name == o.name.trim()) || (zones && m.zones.iter().any(|z| z.name == o.name.trim())));
                        match placed {
                            None => out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: format!("names \"{}\" on map \"{}\", which doesn't exist", o.name, o.map), target: target.clone() }),
                            Some(false) => out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: place.clone(), text: format!("names \"{}\", which isn't placed on map {} (name it in its inspector)", o.name, o.map), target: target.clone() }),
                            Some(true) => {}
                        }
                    }
                }
            }
        }
        for w in &self.problems.defs_warnings {
            out.push(Problem { severity: Severity::Error, area: Area::Definitions, place: w.split_whitespace().next().unwrap_or("defs").to_string(), text: format!("{w} (it was left out and is lost when the definitions are saved)"), target: Target::Project });
        }
    }

    /// Props walked on ([`PropDef::walk_on`]: a pier, a bridge) standing over tiles nobody can walk
    /// on: drawn, but never stepped onto, since walking stays on the map's tiles. Said when more than
    /// half of the tiles under one are such (a ship keeps a few free on purpose); a chasm's tiles
    /// under a deck don't count, the deck carries walkers over them (`decks::bridged`). And tiles of a
    /// chasm painted *Walkable* in the collision layer that no deck covers: walked over thin air.
    fn deck_problems(&self, name: &str, m: &Map, out: &mut Vec<Problem>) {
        use rustpg_engine::decks::Deck;
        let db = &self.project.db;
        let walked = |id: &str| db.prop(id).filter(|p| p.walk_on.is_some());
        let mut decks: Vec<(Deck, String, Target)> = Vec::new();
        for d in &m.decor {
            if let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| walked(id)) {
                let at = format!("scenery {} at {},{}", p.id, d.x.div_euclid(32), (d.y - 1).div_euclid(32));
                decks.extend(Deck::of(p, gfx::prelude::vec2(d.x as f32, d.y as f32), d.facing(), d.flip).map(|k| (k, at, Target::Map(name.to_string()))));
            }
        }
        for e in m.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if let Some(p) = walked(&e.def) {
                let at = format!("object {} at {},{}", p.id, (e.x / 32.0).floor(), ((e.y - 1.0) / 32.0).floor());
                decks.extend(Deck::of(p, gfx::prelude::vec2(e.x, e.y), e.facing, false).map(|k| (k, at, Target::Entity(name.to_string(), e.uid))));
            }
        }
        let grids = rustpg_engine::ground::TileGrids::of(m, &db.materials);
        let bridged: Vec<Vec<(i32, i32)>> = decks.iter().map(|(d, _, _)| rustpg_engine::decks::bridged(d, m, &grids.table, &grids.walls)).collect();
        self.walkable_chasm_problems(name, m, &grids.table, &decks, out);
        if decks.is_empty() {
            return;
        }
        let ts = 32.0;
        for ((deck, at, target), bridged) in decks.into_iter().zip(bridged) {
            let r = deck.rect;
            // (The tiles whose middles it covers: a bridge whose railings stand on the water beside
            // its path covers half of those rows.)
            let inside = |a: f32, lo: f32, len: f32| a > lo + 0.5 && a < lo + len - 0.5;
            let (x0, y0, x1, y1) = ((r.x / ts).floor() as i32, (r.y / ts).floor() as i32, ((r.x + r.w) / ts).ceil() as i32, ((r.y + r.h) / ts).ceil() as i32);
            let tiles = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y)));
            let under: Vec<(i32, i32)> = tiles.filter(|&(x, y)| inside((x as f32 + 0.5) * ts, r.x, r.w) && inside((y as f32 + 0.5) * ts, r.y, r.h)).collect();
            let blocked = under.iter().filter(|&&(x, y)| m.in_bounds(x, y) && grids.solid[(y as u32 * m.width + x as u32) as usize] && !bridged.contains(&(x, y))).count();
            // (More than half: a pier or a bridge nobody painted. A few tiles kept free are meant: a ship's bow, the
            // tiles under what stands on a deck.)
            if blocked * 2 > under.len() {
                out.push(Problem {
                    severity: Severity::Warning,
                    area: Area::Maps,
                    place: format!("map {name}: {at}"),
                    text: format!("is walked on, but {blocked} of the tiles under it can't be (water, rock, something solid): nobody steps onto it there. Paint them Walkable with the Collision tool (the pier and bridge structures do)"),
                    target,
                });
            }
        }
    }

    /// Tiles of a chasm (half their cells or more a chasm's, `MaterialTable::chasm_tiles`) painted
    /// *Walkable* in the collision layer where no deck lies over their middle: walked as ground, over
    /// the hole as it is drawn. A bridge over a chasm needs no paint (a prop walked on carries
    /// walkers over it), so the paint is most likely left from before. One line a map.
    fn walkable_chasm_problems(&self, name: &str, m: &Map, table: &rustpg_engine::ground::MaterialTable, decks: &[(rustpg_engine::decks::Deck, String, Target)], out: &mut Vec<Problem>) {
        if m.ground.is_empty() || table.chasm.iter().all(Option::is_none) {
            return;
        }
        let half = rustpg_engine::ground::CELLS * rustpg_engine::ground::CELLS;
        let ts = 32.0;
        let mut tiles: Vec<(u32, u32)> = Vec::new();
        for (i, c) in m.collision.iter().enumerate() {
            if rustpg_engine::map::CollisionOverride::Walkable as u8 != *c {
                continue;
            }
            let (x, y) = (i as u32 % m.width, i as u32 / m.width);
            let middle = gfx::prelude::vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts);
            if m.ground.count_in_tile(x, y, |v| table.chasm_of(v).is_some()) * 2 >= half && !decks.iter().any(|(d, _, _)| d.rect.contains(middle)) {
                tiles.push((x, y));
            }
        }
        let Some(&(x, y)) = tiles.first() else { return };
        let more = if tiles.len() > 1 { format!(" and {} more", tiles.len() - 1) } else { String::new() };
        out.push(Problem {
            severity: Severity::Warning,
            area: Area::Maps,
            place: format!("map {name}"),
            text: format!("the chasm's tile {x},{y}{more} is painted Walkable, but no bridge lies over it: walkers cross the hole on thin air. Set it back to Auto with the Collision tool (a bridge or another prop walked on needs no paint)"),
            target: Target::Map(name.to_string()),
        });
    }

    fn map_problems(&self, out: &mut Vec<Problem>) {
        let db = &self.project.db;
        let ts = self.project.config.tile_size as f32;
        // Spawn and transition zone names per map (portals and transitions name them).
        let mut spawns: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut transitions: HashMap<&str, Vec<&str>> = HashMap::new();
        for (name, f) in &self.problems.maps {
            let Some(m) = &f.map else { continue };
            spawns.insert(name, m.zones.iter().filter(|z| z.kind == ZoneKind::Spawn).map(|z| z.name.as_str()).collect());
            transitions.insert(name, m.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Transition { .. })).map(|z| z.name.as_str()).collect());
        }
        // Which maps lead where (for the maps nothing leads to). A world map leads to the maps of
        // its places and to its battle maps (an encounter on the way).
        let place_maps = |world: &str| db.world_map(world).map(|w| w.places.iter().map(|p| p.map.clone()).filter(|m| !m.is_empty()).chain(w.battle_maps().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
        let battle_maps: BTreeSet<&str> = db.world_maps.iter().flat_map(|w| w.battle_maps()).collect();
        let mut links: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        let mut from_anywhere: BTreeSet<String> = BTreeSet::new();
        for (name, f) in &self.problems.maps {
            let map_target = Target::Map(name.clone());
            for w in &f.warnings {
                out.push(Problem { severity: Severity::Error, area: Area::Maps, place: format!("map {name}"), text: format!("{w} (left out: saving the map again loses it)"), target: map_target.clone() });
            }
            let Some(m) = &f.map else { continue };
            let to = links.entry(name).or_default();
            let unknown = |what: &str, target: &Target, refs: Vec<(RefKind, String)>, out: &mut Vec<Problem>, to: &mut BTreeSet<String>| {
                let mut seen = BTreeSet::new();
                for (rk, rid) in refs {
                    if rk == RefKind::Map {
                        to.insert(rid.clone());
                    }
                    if rk == RefKind::WorldMap {
                        to.extend(place_maps(&rid));
                    }
                    if !self.problem_id_exists(rk, &rid) && seen.insert((rk, rid.clone())) {
                        out.push(Problem { severity: Severity::Error, area: Area::Maps, place: format!("map {name}: {what}"), text: refers_text(rk, &rid), target: target.clone() });
                    }
                }
            };
            // The map's own settings and triggers.
            let mut refs: Vec<(RefKind, String)> = m.materials.iter().map(|t| (RefKind::Material, t.clone())).chain(m.decor_defs.iter().map(|p| (RefKind::Prop, p.clone()))).collect();
            refs.push((RefKind::Sound, m.music.clone()));
            refs.extend(m.parallax.iter().map(|l| (RefKind::Texture, l.texture.clone())));
            refs.extend([&m.edges.north, &m.edges.south, &m.edges.east, &m.edges.west].into_iter().flatten().map(|l| (RefKind::Map, l.target_map.clone())));
            unknown("settings", &map_target, refs.into_iter().filter(|(_, id)| !id.is_empty()).collect(), out, to);
            unknown("map triggers", &Target::MapTriggers(name.clone()), rustpg_engine::refactor::refs_of_triggers(&m.triggers), out, to);
            self.trigger_problems(&m.triggers, Area::Maps, &format!("map {name}: map triggers"), &Target::MapTriggers(name.clone()), out);
            for e in &m.entities {
                let who = if e.name.is_empty() { format!("{} {} at {},{}", e.kind.label().to_lowercase(), e.def, (e.x / ts).floor(), ((e.y - 1.0) / ts).floor()) } else { format!("{} ({})", e.name, e.def) };
                let target = Target::Entity(name.clone(), e.uid);
                let def_kind = match e.kind {
                    EntityKind::Item => RefKind::Item,
                    EntityKind::Prop => RefKind::Prop,
                    EntityKind::Character => RefKind::Character,
                };
                if !db.has(def_kind, &e.def) {
                    out.push(Problem { severity: Severity::Error, area: Area::Maps, place: format!("map {name}: {who}"), text: own_text(def_kind, &e.def), target: target.clone() });
                }
                unknown(&who, &target, entity_refs(e), out, to);
                if !e.faction.is_empty() && self.project.config.factions.get(&e.faction).is_none() {
                    out.push(Problem { severity: Severity::Warning, area: Area::Maps, place: format!("map {name}: {who}"), text: format!("belongs to the faction \"{}\", which isn't among the factions of the World page (it has its definition's until it is added there)", e.faction), target: target.clone() });
                }
                self.trigger_problems(&e.triggers, Area::Maps, &format!("map {name}: {who}"), &target, out);
            }
            for z in &m.zones {
                let who = format!("zone {}", z.name);
                let target = Target::Zone(name.clone(), z.uid);
                let place = format!("map {name}: {who}");
                match &z.kind {
                    ZoneKind::Portal { target_map, target_spawn, .. } => {
                        to.insert(target_map.clone());
                        if target_map.is_empty() {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: "the portal leads nowhere (no target map)".into(), target: target.clone() });
                        } else if !self.problem_id_exists(RefKind::Map, target_map) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the portal leads to map \"{target_map}\", which doesn't exist"), target: target.clone() });
                        } else if !target_spawn.is_empty() && spawns.get(target_map.as_str()).is_some_and(|s| !s.contains(&target_spawn.as_str())) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the portal leads to spawn \"{target_spawn}\", which map {target_map} doesn't have"), target: target.clone() });
                        }
                    }
                    ZoneKind::Transition { target_map, target_zone } => {
                        to.insert(target_map.clone());
                        if !self.problem_id_exists(RefKind::Map, target_map) || target_map.is_empty() {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the transition leads to map \"{target_map}\", which doesn't exist"), target: target.clone() });
                        } else if transitions.get(target_map.as_str()).is_some_and(|t| !t.contains(&target_zone.as_str())) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the transition leads to zone \"{target_zone}\", which map {target_map} doesn't have"), target: target.clone() });
                        }
                    }
                    ZoneKind::Spawner { character, .. } => {
                        if !db.has(RefKind::Character, character) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("spawns character \"{character}\", which doesn't exist"), target: target.clone() });
                        }
                    }
                    ZoneKind::Encounter { monsters, .. } => {
                        if monsters.is_empty() {
                            out.push(Problem { severity: Severity::Warning, area: Area::Maps, place: place.clone(), text: "the encounter lists no monsters".into(), target: target.clone() });
                        }
                        for m in monsters.iter().filter(|m| !db.has(RefKind::Character, &m.character)) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the encounter names character \"{}\", which doesn't exist", m.character), target: target.clone() });
                        }
                    }
                    ZoneKind::FishingSpot { rod } => {
                        if !self.problem_id_exists(RefKind::Item, rod) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("needs the rod \"{rod}\", which isn't an item"), target: target.clone() });
                        }
                    }
                    ZoneKind::Ambience { sound, .. } => {
                        if !db.has(RefKind::Sound, sound) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("plays the ambience sound \"{sound}\", which doesn't exist"), target: target.clone() });
                        }
                    }
                    ZoneKind::Drop { target_map, target_spawn, .. } => {
                        let on = if target_map.is_empty() { name.as_str() } else { target_map.as_str() };
                        if !target_map.is_empty() {
                            to.insert(target_map.clone());
                        }
                        if !target_map.is_empty() && !self.problem_id_exists(RefKind::Map, target_map) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the drop lands on map \"{target_map}\", which doesn't exist"), target: target.clone() });
                        } else if !target_spawn.is_empty() && spawns.get(on).is_some_and(|s| !s.contains(&target_spawn.as_str())) {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the drop lands on spawn \"{target_spawn}\", which map {on} doesn't have"), target: target.clone() });
                        }
                    }
                    ZoneKind::Trap { trap } => {
                        if trap.detect_dc <= 0 {
                            out.push(Problem { severity: Severity::Warning, area: Area::Maps, place: place.clone(), text: "the trap can't be found (find DC 0): players never see it coming".into(), target: target.clone() });
                        }
                        if !trap.damage.is_empty() && rustpg_engine::srd::Expr::parse(&trap.damage).is_err() {
                            out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the trap's damage \"{}\" isn't dice", trap.damage), target: target.clone() });
                        }
                    }
                    // (On a battle map the way back to the road names no world map.)
                    ZoneKind::WorldExit { world, .. } if world.is_empty() && battle_maps.contains(name.as_str()) => {}
                    ZoneKind::WorldExit { world, place: at } => match db.world_map(world).inspect(|_| to.extend(place_maps(world))) {
                        None => out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the world exit opens world map \"{world}\", which doesn't exist"), target: target.clone() }),
                        Some(w) if w.place(at).is_none() => out.push(Problem { severity: Severity::Error, area: Area::Maps, place: place.clone(), text: format!("the world exit puts the party at place \"{at}\", which world map {world} doesn't have"), target: target.clone() }),
                        Some(_) => {}
                    },
                    ZoneKind::Spawn | ZoneKind::Trigger => {}
                }
                let mut refs = rustpg_engine::refactor::refs_of_triggers(&z.triggers);
                if let Some(l) = &z.loot {
                    refs.extend(l.iter().map(|e| (RefKind::Item, e.item.clone())));
                }
                unknown(&who, &target, refs, out, to);
                self.trigger_problems(&z.triggers, Area::Maps, &place, &target, out);
            }
            self.deck_problems(name, m, out);
        }
        // Maps the definitions' triggers and the scripts name can be reached from anywhere.
        // (A world map's own places are reached only when something opens it.)
        for k in RefKind::DEFS.into_iter().filter(|k| *k != RefKind::WorldMap) {
            for id in self.project.db.ids_of(k) {
                for (rk, rid) in self.project.db.refs_of(k, &id) {
                    match rk {
                        RefKind::Map => drop(from_anywhere.insert(rid)),
                        RefKind::WorldMap => from_anywhere.extend(place_maps(&rid)),
                        _ => {}
                    }
                }
            }
        }
        for f in self.project.script_files() {
            let Ok(src) = std::fs::read_to_string(&f) else { continue };
            for (a, k) in rustpg_engine::script_refs::id_refs(&src) {
                match k {
                    rustpg_engine::script_refs::IdKind::Map => drop(from_anywhere.insert(a.value)),
                    rustpg_engine::script_refs::IdKind::WorldMap => from_anywhere.extend(place_maps(&a.value)),
                    _ => {}
                }
            }
        }
        let start = &self.project.config.start_map;
        let mut reached: BTreeSet<String> = from_anywhere.clone();
        reached.insert(start.clone());
        let mut queue: VecDeque<String> = reached.iter().cloned().collect();
        while let Some(m) = queue.pop_front() {
            for next in links.get(m.as_str()).into_iter().flatten() {
                if reached.insert(next.clone()) {
                    queue.push_back(next.clone());
                }
            }
        }
        if self.maps.contains(start) {
            for m in self.maps.iter().filter(|m| !reached.contains(*m)) {
                out.push(Problem { severity: Severity::Warning, area: Area::Maps, place: format!("map {m}"), text: format!("can't be reached: no portal, transition, map edge, world map, trigger or script leads here from the start map {start}"), target: Target::Map(m.clone()) });
            }
        }
    }

    /// The indoor maps' rooms, doors, light, windows and stairs (`interiorcheck`).
    fn interior_problems(&self, out: &mut Vec<Problem>) {
        use crate::interiorcheck::IssueKind;
        let maps: BTreeMap<String, Map> = self.problems.maps.iter().filter_map(|(n, f)| Some((n.clone(), f.map.clone()?))).collect();
        for i in crate::interiorcheck::check(&self.project.db, &maps) {
            let target = match i.kind {
                IssueKind::DoorToNowhere(uid) => Target::Entity(i.map.clone(), uid),
                IssueKind::NoWayBack(uid) => Target::Zone(i.map.clone(), uid),
                _ => Target::Map(i.map.clone()),
            };
            out.push(Problem { severity: Severity::Warning, area: Area::Maps, place: format!("map {}: {}", i.map, i.who), text: i.text, target });
        }
    }

    /// The ready-made characters of *Building the party* (`PartyBuilding::ready_made`): each must be a character
    /// definition placed exactly once in the game (on any map), so that picking it has one character to join.
    fn party_problems(&self, out: &mut Vec<Problem>) {
        let c = &self.project.config.party_building;
        let label = crate::schema::label("PartyBuilding.ready_made", "ready_made");
        let place = format!("Project › Hero & party › {label}");
        for id in &c.ready_made {
            if self.project.db.character(id).is_none() {
                // (An unknown id is said with the other broken references.)
                continue;
            }
            let at: Vec<String> = self.problems.maps.iter().filter_map(|(name, f)| f.map.as_ref().map(|m| (name, m))).flat_map(|(name, m)| m.entities.iter().filter(|e| e.kind == rustpg_engine::entity::EntityKind::Character && e.def == *id).map(move |_| name.clone())).collect();
            let text = match at.len() {
                0 => format!("the ready-made character {id} is placed on no map: picked at a new game's start, nobody would join (place it once, e.g. in a tavern)"),
                1 => continue,
                n => format!("the ready-made character {id} is placed {n} times ({}): picked, only the first would join (place it once)", at.join(", ")),
            };
            out.push(Problem { severity: Severity::Warning, area: Area::Project, place: place.clone(), text, target: Target::Project });
        }
    }

    /// The characters' days walked (`schedulecheck`): stops nothing leads to, furniture or a thing
    /// to work at that isn't there, work at nothing.
    fn schedule_problems(&self, out: &mut Vec<Problem>) {
        let maps: BTreeMap<String, Map> = self.problems.maps.iter().filter_map(|(n, f)| Some((n.clone(), f.map.clone()?))).collect();
        for i in crate::schedulecheck::check(&self.project.db, &maps) {
            let severity = if i.error { Severity::Error } else { Severity::Warning };
            out.push(Problem { severity, area: Area::Maps, place: format!("map {}: {}", i.map, i.who), text: i.text, target: Target::Entity(i.map.clone(), i.uid) });
        }
    }

    /// What a world map gets wrong: places on maps or at spawn points that don't exist, routes
    /// between places it doesn't have, and a world map nothing opens (no world exit, action or
    /// script).
    fn world_map_problems(&self, out: &mut Vec<Problem>) {
        for w in &self.project.db.world_maps {
            let place = format!("world map {}", w.id);
            let target = Target::Def(RefKind::WorldMap, w.id.clone());
            let mut say = |severity: Severity, text: String| out.push(Problem { severity, area: Area::Definitions, place: place.clone(), text, target: target.clone() });
            for p in &w.places {
                if p.map.is_empty() {
                    say(Severity::Error, format!("the place \"{}\" has no map: travelling there leads nowhere", p.id));
                    continue;
                }
                // (A missing map is said by the definition's own references.)
                let Some(m) = self.problems.maps.get(&p.map).and_then(|f| f.map.as_ref()) else { continue };
                if !p.spawn.is_empty() && !m.zones.iter().any(|z| z.kind == ZoneKind::Spawn && z.name == p.spawn) {
                    say(Severity::Error, format!("the place \"{}\" puts the party at spawn \"{}\", which map {} doesn't have", p.id, p.spawn, p.map));
                }
            }
            // A route's own arrival points: a spawn point its map has.
            for r in &w.routes {
                for (end, l) in [(&r.from, &r.from_arrival), (&r.to, &r.to_arrival)] {
                    if l.is_empty() {
                        continue;
                    }
                    let map = if l.map.is_empty() { w.place(end).map(|p| p.map.clone()).unwrap_or_default() } else { l.map.clone() };
                    let Some(m) = self.problems.maps.get(&map).and_then(|f| f.map.as_ref()) else { continue };
                    if !l.spawn.is_empty() && !m.zones.iter().any(|z| z.kind == ZoneKind::Spawn && z.name == l.spawn) {
                        say(Severity::Error, format!("the route \"{}\" arrives at \"{}\" at spawn \"{}\", which map {} doesn't have", r.id, end, l.spawn, map));
                    }
                }
            }
            // Passage and hire: on routes that leave the place. (A missing vehicle is said by the
            // definition's own references.)
            for p in &w.places {
                for s in &p.passage {
                    let what = if s.hire { "hires out" } else { "sells passage on" };
                    for rid in &s.routes {
                        match w.route(rid) {
                            None => say(Severity::Error, format!("the place \"{}\" {what} {} on the route \"{rid}\", which the world map doesn't have", p.id, s.vehicle)),
                            Some(r) if r.from != p.id && r.to != p.id => say(Severity::Error, format!("the place \"{}\" {what} {} on the route \"{rid}\", which doesn't leave it (it joins {} and {})", p.id, s.vehicle, r.from, r.to)),
                            Some(_) => {}
                        }
                    }
                    let Some(v) = self.project.db.vehicle(&s.vehicle) else { continue };
                    if s.routes.is_empty() && !w.routes.iter().any(|r| (r.from == p.id || r.to == p.id) && r.allows(&v.kind)) {
                        say(Severity::Warning, format!("the place \"{}\" {what} {}, but no route from there takes the kind \"{}\": it is never offered", p.id, s.vehicle, v.kind));
                    }
                }
            }
            for r in &w.routes {
                for end in [&r.from, &r.to] {
                    if end.is_empty() {
                        say(Severity::Error, format!("the route \"{}\" has only one end: it needs a place at both (draw it from one place to another)", r.id));
                    } else if w.place(end).is_none() {
                        say(Severity::Error, format!("the route \"{}\" leads from or to the place \"{end}\", which the world map doesn't have", r.id));
                    }
                }
                if r.from == r.to && !r.from.is_empty() {
                    say(Severity::Warning, format!("the route \"{}\" leads from {} back to itself", r.id, r.from));
                }
            }
            self.document_problems(w, &mut say);
            self.road_problems(w, &mut say);
            if self.find_usages(RefKind::WorldMap, &w.id).is_empty() {
                say(Severity::Warning, "nothing opens it: no world exit zone, Open world map action or script names it".into());
            }
        }
    }

    /// What drawing a world map can get wrong: two places or routes with one id, a place or a
    /// route's point off the picture, two places on one spot (one hides the other on the travel
    /// screen), a place no route reaches that nothing names either (the party never gets there).
    fn document_problems(&self, w: &rustpg_engine::worldmaps::WorldMapDef, say: &mut impl FnMut(Severity, String)) {
        let (mut places, mut routes) = (BTreeSet::new(), BTreeSet::new());
        for p in &w.places {
            if !places.insert(p.id.as_str()) {
                say(Severity::Error, format!("two places are called \"{}\": routes and scripts reach only the first", p.id));
            }
            if !crate::worldedit::on_picture(w, p.x, p.y) {
                say(Severity::Warning, format!("the place \"{}\" lies off the picture ({}, {} outside its {} x {}): the travel screen shows it outside the map", p.id, p.x, p.y, w.width, w.height));
            }
        }
        for r in &w.routes {
            if !routes.insert(r.id.as_str()) {
                say(Severity::Error, format!("two routes are called \"{}\": journeys and passages take only the first", r.id));
            }
            if let Some(k) = r.points.iter().position(|p| !crate::worldedit::on_picture(w, p.x, p.y)) {
                say(Severity::Warning, format!("point {} of the route \"{}\" lies off the picture ({}, {} outside its {} x {})", k + 1, r.id, r.points[k].x, r.points[k].y, w.width, w.height));
            }
        }
        // (Closer than this, in the world's points, one place's ring covers the other's.)
        const SAME_SPOT: f32 = 12.0;
        for (k, a) in w.places.iter().enumerate() {
            for b in w.places.iter().skip(k + 1).filter(|b| b.id != a.id) {
                if (a.x - b.x).hypot(a.y - b.y) < SAME_SPOT {
                    say(Severity::Warning, format!("the places \"{}\" and \"{}\" lie on the same spot ({}, {}): on the travel screen one hides the other", a.id, b.id, a.x, a.y));
                }
            }
        }
        let alone: Vec<&str> = w.places.iter().map(|p| p.id.as_str()).filter(|id| !w.routes.iter().any(|r| r.from == *id || r.to == *id)).collect();
        if alone.is_empty() {
            return;
        }
        // What names a place: a World exit zone, an action (Open world map, Give vehicle) of a map
        // or a definition, a script.
        let mut named = BTreeSet::new();
        for f in self.problems.maps.values() {
            if let Some(m) = &f.map {
                crate::worldedit::named_places(&serde_json::json!([m.zones, m.triggers, m.entities]), &w.id, &mut named);
            }
        }
        for kind in RefKind::DEFS.into_iter().filter(|k| *k != RefKind::WorldMap) {
            for id in self.project.db.ids_of(kind) {
                if let Some(v) = self.def_value(kind, &id) {
                    crate::worldedit::named_places(&v, &w.id, &mut named);
                }
            }
        }
        let scripts: Vec<String> = self.project.script_files().iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect();
        for id in alone {
            let quoted = format!("\"{id}\"");
            if !named.contains(id) && !scripts.iter().any(|s| s.contains(&quoted)) {
                say(Severity::Warning, format!("no route reaches the place \"{id}\", and no world exit, action or script names it: the party never gets there (draw a route to it)"));
            }
        }
    }

    /// What a vehicle gets wrong: no picture (the party's mark on the travel screen is then a plain
    /// ring), no speed, no kind. (Missing sheets, monsters and items are said by its references.)
    fn vehicle_problems(&self, out: &mut Vec<Problem>) {
        for v in &self.project.db.vehicles {
            let mut say = |severity: Severity, text: String| out.push(Problem { severity, area: Area::Definitions, place: format!("vehicle {}", v.id), text, target: Target::Def(RefKind::Vehicle, v.id.clone()) });
            if v.picture.is_empty() {
                say(Severity::Warning, "has no picture: the travel screen shows a plain ring where it is".into());
            }
            if v.speed.is_nan() || v.speed <= 0.0 {
                say(Severity::Error, format!("has a speed of {}: journeys with it crawl at a twentieth of the pace on foot (1 = on foot, 2 = twice as fast)", v.speed));
            }
            if v.kind.trim().is_empty() {
                say(Severity::Warning, "has no kind: no route takes it (land, river, sea or a kind of your own)".into());
            }
        }
    }

    /// What a world map's encounters and events on the way get wrong: terrains without a battle
    /// map, a battle map without the party's spawn point, the monsters' zone or a way out, routes
    /// that meet monsters with nowhere to fight them, events that run nothing or a script function
    /// the project lacks. (Missing maps, characters and common events are said by the definition's
    /// own references.)
    fn road_problems(&self, w: &rustpg_engine::worldmaps::WorldMapDef, say: &mut impl FnMut(Severity, String)) {
        let mut seen = BTreeSet::new();
        for t in &w.terrains {
            let name = if t.terrain.is_empty() { "the fallback terrain".to_string() } else { format!("the terrain \"{}\"", t.terrain) };
            if !seen.insert(t.terrain.as_str()) {
                say(Severity::Warning, format!("{name} is listed twice: the first counts"));
            }
            if t.battle_map.is_empty() {
                say(Severity::Error, format!("{name} has no battle map: its encounters can't be fought"));
                continue;
            }
            let Some(m) = self.problems.maps.get(&t.battle_map).and_then(|f| f.map.as_ref()) else { continue };
            let spawn = m.zones.iter().find(|z| z.kind == ZoneKind::Spawn && (t.spawn.is_empty() || z.name == t.spawn));
            if spawn.is_none() {
                let which = if t.spawn.is_empty() { "spawn point".to_string() } else { format!("spawn point \"{}\"", t.spawn) };
                say(Severity::Error, format!("{name}: battle map {} has no {which} for the party", t.battle_map));
            }
            // (A fight takes in who stands within 12 tiles of the hero when it starts.)
            let near = |z: &rustpg_engine::map::Zone, s: &rustpg_engine::map::Zone| {
                let (sx, sy) = (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0);
                (z.y..z.y + z.h).any(|y| (z.x..z.x + z.w).any(|x| (x as f32 + 0.5 - sx).hypot(y as f32 + 0.5 - sy) < 11.0))
            };
            match m.zones.iter().find(|z| z.name == t.foes_zone()) {
                None => say(Severity::Error, format!("{name}: battle map {} has no zone \"{}\" for the monsters to stand on", t.battle_map, t.foes_zone())),
                Some(z) if z.w * z.h < 4 => say(Severity::Warning, format!("{name}: the monsters' zone \"{}\" on battle map {} has room for {} of them at most", z.name, t.battle_map, z.w * z.h)),
                Some(z) if spawn.is_some_and(|s| !near(z, s)) => say(Severity::Warning, format!("{name}: the monsters' zone \"{}\" on battle map {} is more than 11 tiles from the party's spawn point: the fight doesn't start until they come near", z.name, t.battle_map)),
                Some(_) => {}
            }
            if !m.zones.iter().any(|z| matches!(z.kind, ZoneKind::WorldExit { .. })) {
                say(Severity::Warning, format!("{name}: battle map {} has no World exit zone: the party can't flee, and once the fight is won the journey goes on at once", t.battle_map));
            }
        }
        for r in &w.routes {
            // (Monsters met: the route's, or a vehicle's that can travel it.)
            let meets = !w.encounters_of(r, None).is_empty() || self.project.db.vehicles.iter().any(|v| r.allows(&v.kind) && !v.encounters.is_empty());
            if meets && w.terrain(&r.terrain).is_none_or(|t| t.battle_map.is_empty()) {
                say(Severity::Error, format!("the route \"{}\" meets monsters, but no battle map is named for its terrain \"{}\" (or for every terrain): none are met", r.id, r.terrain));
            }
            let mut ids = BTreeSet::new();
            for e in &r.events {
                if !ids.insert(e.id.as_str()) {
                    say(Severity::Warning, format!("the route \"{}\" has two events called \"{}\": only one of them happens on a journey", r.id, e.id));
                }
                if e.common.is_empty() && e.function.is_empty() {
                    say(Severity::Warning, format!("the event \"{}\" of route \"{}\" runs nothing (no common event, no script function)", e.id, r.id));
                }
                if !e.function.is_empty() && !self.refs.functions.contains(&e.function) {
                    say(Severity::Error, format!("the event \"{}\" of route \"{}\" runs the script function {}(), which the project doesn't have", e.id, r.id, e.function));
                }
            }
        }
    }

    /// What the visual scripts' nodes get wrong (their Rhai is a stub until it's fixed).
    fn visual_script_problems(&self, out: &mut Vec<Problem>) {
        let db = &self.project.db;
        let cat = rustpg_engine::visual::Catalog { visual: &db.visual_scripts, text_fns: self.project.text_script_functions() };
        for vs in &db.visual_scripts {
            for p in rustpg_engine::visual::function_code(vs, &cat).1 {
                let node = p.node.and_then(|n| vs.node(n)).map_or(String::new(), |n| format!(", node {}", cat.title(n)));
                out.push(Problem { severity: Severity::Error, area: Area::Scripts, place: format!("visual script {}{node}", vs.id), text: format!("{} (the function does nothing until it's fixed)", p.text), target: Target::Def(RefKind::VisualScript, vs.id.clone()) });
            }
        }
    }

    fn script_problems(&self, out: &mut Vec<Problem>) {
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        let known = self.known_functions();
        for f in self.project.script_files() {
            let Ok(src) = std::fs::read_to_string(&f) else { continue };
            let file = f.file_name().unwrap_or_default().to_string_lossy().to_string();
            for func in rustpg_engine::script_refs::functions(&src) {
                if let Some(other) = seen.insert(func.name.clone(), file.clone()) {
                    let at = src.find(&format!("fn {}", func.name)).map_or(0, |b| src[..b].chars().count());
                    out.push(Problem { severity: Severity::Warning, area: Area::Scripts, place: file.clone(), text: format!("function {}() is also defined in {other} (one of them is ignored)", func.name), target: Target::Script(f.clone(), at) });
                }
            }
            // Function names passed as strings (then_call("f"), a window button's run: "f").
            for a in rustpg_engine::script_refs::function_refs(&src) {
                if !self.refs.functions.contains(&a.value) {
                    let at = src[..a.span.0.min(src.len())].chars().count();
                    out.push(Problem { severity: Severity::Error, area: Area::Scripts, place: format!("{file}:{}", a.line), text: format!("{}(): there is no script function {}()", a.func, a.value), target: Target::Script(f.clone(), at) });
                }
            }
            for issue in rustpg_engine::script_refs::check_script(&src, &self.project.db, &self.refs.maps, &self.refs.spawns).into_iter().chain(rustpg_engine::script_refs::unknown_calls(&src, &known)) {
                let at = src[..issue.span.0.min(src.len())].chars().count();
                let severity = if issue.warning { Severity::Warning } else { Severity::Error };
                out.push(Problem { severity, area: Area::Scripts, place: format!("{file}:{}", issue.line), text: issue.message, target: Target::Script(f.clone(), at) });
            }
        }
        let mut host = rustpg_engine::script::ScriptHost::new();
        host.load_dir(&self.project.scripts_dir());
        for e in &host.errors {
            let (file, msg) = e.split_once(": ").unwrap_or(("scripts", e.as_str()));
            let path = self.project.scripts_dir().join(file);
            let line = message_line(msg).unwrap_or(1);
            let at = std::fs::read_to_string(&path).map_or(0, |src| line_offset(&src, line));
            out.push(Problem { severity: Severity::Error, area: Area::Scripts, place: format!("{file}:{line}"), text: msg.to_string(), target: Target::Script(path, at) });
        }
    }

    /// The characters of `texts` that neither the project's fonts (every role's, the fallbacks)
    /// nor the built-in font have.
    fn uncovered<'t>(fonts: &[rustpg_engine::fonts::Coverage], texts: impl Iterator<Item = &'t String>) -> std::collections::BTreeSet<char> {
        use rustpg_engine::fonts::{builtin_covers, invisible};
        texts.flat_map(|t| t.chars()).filter(|&c| !builtin_covers(c) && !invisible(c) && !fonts.iter().any(|f| f.has(c))).collect()
    }

    /// A problem for characters of language `code` no font can draw (players see empty boxes).
    fn glyph_problem(code: &str, place: String, missing: std::collections::BTreeSet<char>, out: &mut Vec<Problem>) {
        if missing.is_empty() {
            return;
        }
        // (With their code points: the editor's own font lacks most of them too.)
        let sample = missing.iter().take(6).map(|c| format!("{c} U+{:04X}", *c as u32)).collect::<Vec<_>>().join(", ");
        let more = if missing.len() > 6 { format!(" and {} more", missing.len() - 6) } else { String::new() };
        out.push(Problem {
            severity: Severity::Warning,
            area: Area::Translations,
            place,
            text: format!("{} character(s) of the {code} texts have no glyph in the project's fonts: {sample}{more} (players see empty boxes; the Look & feel page's fonts: add a font or fallback that has them)", missing.len()),
            target: Target::Project,
        });
    }

    /// Message codes in the project's texts that aren't valid, and icons of items that don't exist.
    fn code_problems(&self, own: &std::collections::BTreeSet<String>, out: &mut Vec<Problem>) {
        self.menu_problems(out);
        // The game's skin may add colour names ({c:ember}).
        let skin = self.project.db.skin(&self.project.config.skin);
        dc::set_skin_colors(skin.map(|s| s.colors.iter().map(|(n, c)| (n.clone(), c.rgb3())).collect()).unwrap_or_default());
        if !self.project.config.skin.is_empty() && skin.is_none() {
            out.push(Problem { severity: Severity::Error, area: Area::Project, place: "Project › Look".into(), text: format!("the UI skin \"{}\" doesn't exist (the game uses the built-in look)", self.project.config.skin), target: Target::Project });
        }
        let bad: std::collections::BTreeSet<&str> = own.iter().flat_map(|t| dc::unknown_codes(t)).collect();
        if !bad.is_empty() {
            let sample: Vec<&str> = bad.iter().take(6).copied().collect();
            out.push(Problem { severity: Severity::Warning, area: Area::Project, place: "dialog texts".into(), text: format!("{} unknown message code(s), shown as written: {} (codes: {{c:colour}} … {{/c}}, {{i:item}}, {{w:seconds}}, {{s:speed}}, {{name:…}}, {{at:top|middle|bottom}})", bad.len(), sample.join(" ")), target: Target::Project });
        }
        let icons: std::collections::BTreeSet<String> = own.iter().flat_map(|t| dc::icons(t)).filter(|i| self.project.db.item(i).is_none()).collect();
        if !icons.is_empty() {
            out.push(Problem { severity: Severity::Warning, area: Area::Project, place: "dialog texts".into(), text: format!("{{i:…}} names item(s) that don't exist: {}", icons.into_iter().collect::<Vec<_>>().join(", ")), target: Target::Project });
        }
    }

    /// The title screen's map, pictures and music, and both menus' entries.
    fn menu_problems(&self, out: &mut Vec<Problem>) {
        use rustpg_engine::menus::{MenuEntry, TitleBackground};
        let c = &self.project.config;
        let mut bad = |text: String, severity: Severity| out.push(Problem { severity, area: Area::Project, place: "Project › Title screen".into(), text, target: Target::Project });
        match &c.title.background {
            TitleBackground::Map { map, .. } if !map.is_empty() && !self.refs.maps.contains(map) => bad(format!("the title screen's map \"{map}\" doesn't exist"), Severity::Error),
            TitleBackground::Picture { texture: sheet } if self.project.db.texture(sheet).is_none() => bad(format!("the title screen's picture \"{sheet}\" isn't a texture"), Severity::Error),
            _ => {}
        }
        if let Some(l) = c.title.logo.as_ref().filter(|l| self.project.db.texture(&l.texture).is_none()) {
            bad(format!("the logo \"{}\" isn't a texture", l.texture), Severity::Error);
        }
        if !c.title.music.is_empty() && self.project.db.sound(&c.title.music).is_none() {
            bad(format!("the title music \"{}\" isn't a sound", c.title.music), Severity::Error);
        }
        for (title, entries) in [(true, &c.title.entries), (false, &c.menu.entries)] {
            let menu = if title { "the title screen" } else { "the pause menu" };
            for e in entries {
                match e {
                    MenuEntry::Custom { function, label, .. } if !self.refs.functions.contains(function) => {
                        bad(format!("{menu}'s entry \"{label}\" runs the script function \"{function}\", which doesn't exist"), Severity::Error)
                    }
                    e if !e.fits(title) => bad(format!("{menu} can't show \"{}\" (left out)", e.label()), Severity::Warning),
                    MenuEntry::Credits if c.credits.trim().is_empty() => bad(format!("{menu} has a Credits entry, but the credits text is empty"), Severity::Warning),
                    _ => {}
                }
            }
        }
        if !c.title.entries.is_empty() && !c.title.entries.iter().any(|e| matches!(e, MenuEntry::NewGame)) {
            bad("the title screen has no New game entry".into(), Severity::Warning);
        }
        // Script hooks: a hook the engine calls, a function that exists.
        for h in &c.hooks {
            let place = "Project › Script hooks".to_string();
            if !rustpg_engine::hooks::known(&h.hook) {
                out.push(Problem { severity: Severity::Warning, area: Area::Project, place: place.clone(), text: format!("\"{}\" isn't a hook the engine calls (its function never runs)", h.hook), target: Target::Project });
            }
            if h.function.is_empty() {
                out.push(Problem { severity: Severity::Warning, area: Area::Project, place, text: format!("the {} hook has no function", h.hook), target: Target::Project });
            } else if !self.refs.functions.contains(&h.function) {
                out.push(Problem { severity: Severity::Error, area: Area::Project, place, text: format!("the {} hook runs the script function \"{}\", which doesn't exist", h.hook, h.function), target: Target::Project });
            }
        }
    }

    fn translation_problems(&self, out: &mut Vec<Problem>) {
        let fonts: Vec<rustpg_engine::fonts::Coverage> = self
            .project
            .config
            .fonts
            .ids()
            .filter_map(|id| self.project.db.font(id))
            .filter_map(|d| std::fs::read(self.project.root.join(&d.file)).ok().and_then(|b| rustpg_engine::fonts::Coverage::of(&b)))
            .collect();
        let own = rustpg_engine::lang::content_texts(&self.project);
        Self::glyph_problem(&self.project.config.language, "project texts".into(), Self::uncovered(&fonts, own.iter()), out);
        self.code_problems(&own, out);
        let dir = self.project.root.join("lang");
        let Ok(entries) = std::fs::read_dir(&dir) else { return };
        let mut codes: Vec<String> = entries.flatten().filter_map(|e| e.path().file_name()?.to_str()?.strip_suffix(".ron").map(str::to_string)).collect();
        codes.sort();
        for code in codes {
            let existing = rustpg_engine::lang::load_file(&self.project.root, &code);
            if existing.is_none() {
                out.push(Problem { severity: Severity::Error, area: Area::Translations, place: format!("lang/{code}.ron"), text: "can't be read".into(), target: Target::Project });
                continue;
            }
            let (file, unused) = rustpg_engine::lang::template(&self.project, &code, existing);
            // (With the engine's built-in runtime texts of the language: menus, HUD, windows.)
            let builtin = rustpg_engine::lang::builtin_ui(&code);
            Self::glyph_problem(&code, format!("lang/{code}.ron"), Self::uncovered(&fonts, file.texts.values().chain(file.ui.values()).chain(builtin.values()).chain(std::iter::once(&file.name))), out);
            let dropped: Vec<&String> = file.texts.iter().filter(|(k, v)| !v.is_empty() && dc::written_codes(k) != dc::written_codes(v)).map(|(k, _)| k).collect();
            if !dropped.is_empty() {
                let sample: Vec<String> = dropped.iter().take(3).map(|t| format!("\"{}\"", shorten(t, 40))).collect();
                let more = if dropped.len() > 3 { format!(" and {} more", dropped.len() - 3) } else { String::new() };
                out.push(Problem { severity: Severity::Warning, area: Area::Translations, place: format!("lang/{code}.ron"), text: format!("{} translation(s) don't keep the message codes of their text ({{c:…}}, {{i:…}}, {{w:…}} …): {}{more}", dropped.len(), sample.join(", ")), target: Target::Project });
            }
            let missing: Vec<&String> = file.texts.iter().filter(|(k, v)| v.is_empty() && !unused.contains(k)).map(|(k, _)| k).collect();
            if !missing.is_empty() {
                let sample: Vec<String> = missing.iter().take(3).map(|t| format!("\"{}\"", shorten(t, 40))).collect();
                let more = if missing.len() > 3 { format!(" and {} more", missing.len() - 3) } else { String::new() };
                out.push(Problem { severity: Severity::Warning, area: Area::Translations, place: format!("lang/{code}.ron"), text: format!("{} text(s) not translated yet: {}{more} (the Languages page: translate them in its table)", missing.len(), sample.join(", ")), target: Target::Project });
            }
            if !unused.is_empty() {
                out.push(Problem { severity: Severity::Warning, area: Area::Translations, place: format!("lang/{code}.ron"), text: format!("{} translation(s) of texts the project no longer has (delete them from the file)", unused.len()), target: Target::Project });
            }
        }
    }

    fn project_problems(&self, out: &mut Vec<Problem>, check: rustpg_content::release::Check) {
        // SRD content wants its attribution in the credits (the licence, CC BY 4.0).
        if !self.project.config.srd {
            let srd = rustpg_engine::srd::rules::srd_content(&self.project.db);
            if !srd.is_empty() {
                let more = if srd.len() > 3 { format!(" and {} more", srd.len() - 3) } else { String::new() };
                // (The checkbox by the label the Rules page shows.)
                let label = crate::schema::label("ProjectConfig.srd", "srd");
                out.push(Problem {
                    severity: Severity::Warning,
                    area: Area::Project,
                    place: format!("Project › Rules › {label}"),
                    text: format!("the project uses SRD 5.2.1 content ({}{more}): tick *{label}* on the Rules page so the credits carry its attribution (CC BY 4.0)", srd.iter().take(3).cloned().collect::<Vec<_>>().join(", ")),
                    target: Target::Project,
                });
            }
        }
        // (Missing art and sound files are listed per definition.)
        let skip = |m: &String| m.contains("' has no file (");
        for e in check.errors.iter().filter(|m| !skip(m)) {
            out.push(Problem { severity: Severity::Error, area: Area::Project, place: "project".into(), text: e.clone(), target: Target::Project });
        }
        // (The start map's spawn point: looked for on the map as it is open, changes not saved yet
        // included, so a fix made here shows at once.)
        let spawn = |m: &String| m.starts_with("The start map has no spawn point");
        for w in check.warnings.iter().filter(|m| !skip(m) && !spawn(m)) {
            out.push(Problem { severity: Severity::Warning, area: Area::Project, place: "project".into(), text: w.clone(), target: Target::Project });
        }
        if let Some(w) = check.warnings.iter().find(|m| spawn(m)) {
            let c = &self.project.config;
            if self.map_now(&c.start_map).is_none_or(|m| !m.zones.iter().any(|z| z.name == c.start_spawn)) {
                out.push(Problem { severity: Severity::Warning, area: Area::Project, place: "project".into(), text: w.clone(), target: Target::Project });
            }
        }
        // The enabled plugins' hooks, menu entries and keys run functions that must exist.
        for (id, d) in rustpg_engine::plugins::enabled(&self.project).0 {
            let place = format!("plugin {id}");
            let functions = d.hooks.iter().map(|h| h.function.as_str()).chain(d.title_entries.iter().chain(&d.pause_entries).filter_map(|e| match e {
                rustpg_engine::menus::MenuEntry::Custom { function, .. } => Some(function.as_str()),
                _ => None,
            }));
            let functions = functions.chain(d.keys.iter().map(|k| k.function.as_str()));
            for f in functions.filter(|f| !f.is_empty() && !self.refs.functions.iter().any(|x| x == f)) {
                out.push(Problem { severity: Severity::Error, area: Area::Project, place: place.clone(), text: format!("runs the script function \"{f}\", which neither the project nor its plugins have"), target: Target::Project });
            }
            for h in d.hooks.iter().filter(|h| !rustpg_engine::hooks::known(&h.hook)) {
                out.push(Problem { severity: Severity::Warning, area: Area::Project, place: place.clone(), text: format!("\"{}\" isn't a hook the engine calls", h.hook), target: Target::Project });
            }
        }
    }

    /// Rebuilds the list when something was saved (called every frame).
    pub fn problems_tick(&mut self) {
        if self.project_open && (self.problems.stale || !self.problems.built) {
            self.refresh_problems();
        }
    }


}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiler_lines_are_found() {
        assert_eq!(message_line("Unknown operator: '+' (line 12, position 4)"), Some(12));
        assert_eq!(message_line("no line here"), None);
        let src = "a\nbc\nd";
        assert_eq!(line_offset(src, 1), 0);
        assert_eq!(line_offset(src, 3), 5);
    }

    #[test]
    fn areas_and_severities_parse() {
        assert_eq!(Area::parse("Maps"), Some(Area::Maps));
        assert_eq!(Area::parse("map"), Some(Area::Maps));
        assert_eq!(Area::parse("script"), Some(Area::Scripts));
        assert_eq!(Severity::parse("warnings"), Some(Severity::Warning));
        assert_eq!(Severity::parse("x"), None);
    }

    #[test]
    fn an_entitys_own_fields_are_checked() {
        let mut e: rustpg_engine::entity::EntityInstance = serde_json::from_value(serde_json::json!({ "uid": 1, "kind": "Character", "def": "guard", "x": 16.0, "y": 32.0, "facing": "Down" })).unwrap();
        e.loot = Some(vec![rustpg_engine::defs::LootEntry { item: "ghost_coin".into(), chance: 100.0, min: 1, max: 1 }]);
        e.schedule.push(ron::from_str("(hour: 9.0, x: 1, y: 1, map: \"nowhere\")").unwrap());
        let refs = entity_refs(&e);
        assert!(refs.contains(&(RefKind::Item, "ghost_coin".into())), "{refs:?}");
        assert!(refs.contains(&(RefKind::Map, "nowhere".into())), "{refs:?}");
        // A character without its own look names no body of its own.
        assert!(!refs.iter().any(|(k, _)| *k == RefKind::Texture), "{refs:?}");
    }
    /// The panel's groups: errors before warnings whatever their area, and many of a kind folded.
    #[test]
    fn errors_come_first_and_many_of_a_kind_fold() {
        let p = |severity, area, text: String| Problem { severity, area, place: "x".into(), text, target: Target::Project };
        let mut problems = Problems::new();
        problems.list = (0..25).map(|k| p(Severity::Warning, Area::Definitions, format!("fits body{k}, none of which is a figure of this project (nobody can wear it)"))).collect();
        problems.list.push(p(Severity::Warning, Area::Definitions, "has no file".into()));
        problems.list.push(p(Severity::Error, Area::Maps, "the portal leads nowhere (no target map)".into()));
        let g = problems.groups();
        assert_eq!(g.iter().map(|(s, a, of, _)| (*s, *a, of.len())).collect::<Vec<_>>(), [(Severity::Error, Area::Maps, 1), (Severity::Warning, Area::Definitions, FOLD_AFTER + 1)]);
        let folded = &g[1].3;
        assert_eq!(folded.len(), 1);
        assert_eq!(folded[0].1, 25 - FOLD_AFTER);
        let kind = folded[0].0.clone();
        problems.unfolded.insert(kind);
        assert_eq!(problems.groups()[1].2.len(), 26);
        assert!(problems.groups()[1].3.is_empty());
    }

    /// A new game made with the basics from the starter library checks clean: its hair, beards
    /// and outfits are made for many bodies (the project has two of them), which is no problem
    /// of the creator's game. A piece that fits none of the project's figures is still said.
    #[test]
    fn a_new_game_with_the_basics_checks_with_nothing_to_say() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-problem-basics-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        ws.start_with_basics("First").unwrap();
        ws.refresh_refs();
        ws.refresh_problems();
        // (Made without the character creator, as the home screen offers it: its hero has a class
        // and a stat block of his own.)
        assert!(!ws.project.config.creation.enabled);
        assert_eq!(ws.problems.counts(), (0, 0), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        // With the creator on neither.
        ws.project.config.creation.enabled = true;
        ws.refresh_problems();
        assert_eq!(ws.problems.counts(), (0, 0), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        // A piece of its own for a body it doesn't have: that one can't be worn.
        let mut value = ws.def_value(RefKind::Model, "kit_hair_short_10").or_else(|| ws.project.db.models.iter().find(|m| m.part.as_ref().is_some_and(|p| p.slot == "hair")).and_then(|m| ws.def_value(RefKind::Model, &m.id))).expect("a hair piece");
        let id = value["id"].as_str().unwrap().to_string();
        value["part"]["fits"] = serde_json::json!(["elf", "tiefling"]);
        ws.set_def_value(RefKind::Model, &id, value).unwrap();
        ws.refresh_problems();
        let lines: Vec<String> = ws.problems.list.iter().map(|p| p.line()).collect();
        assert_eq!(lines, [format!("warning [definitions] model {id}: fits elf, tiefling, none of which is a figure of this project (nobody can wear it)")]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Without the character creator a hero without a class or a stat block is said; with the
    /// creator, or with both, nothing is.
    #[test]
    fn a_plain_hero_without_the_creator_is_said() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // (Changed in memory only: nothing is saved.)
        let mut ws = Workspace::new(root.join("example_project"), crate::Gpu::No).unwrap();
        let player = ws.project.config.player.clone();
        let said = |ws: &mut Workspace| {
            ws.refresh_problems();
            ws.problems.list.iter().filter(|p| p.place == format!("character {player}")).map(|p| p.text.clone()).collect::<Vec<_>>()
        };
        // The example's creator is on: nothing.
        assert!(said(&mut ws).is_empty());
        ws.project.config.creation.enabled = false;
        let none = said(&mut ws);
        assert!(none.len() == 1 && none[0].contains("no Class and no Stat block"), "{none:?}");
        let hero = ws.project.db.characters.iter_mut().find(|c| c.id == player).unwrap();
        hero.class = Some(rustpg_engine::classes::HeroClass { class: "wizard".into(), ..Default::default() });
        let no_block = said(&mut ws);
        assert!(no_block.len() == 1 && no_block[0].contains("no Stat block"), "{no_block:?}");
        ws.project.db.characters.iter_mut().find(|c| c.id == player).unwrap().stats = Some(Default::default());
        assert!(said(&mut ws).is_empty());
    }

    /// A ready-made character of *Building the party* placed nowhere, or twice, is said; placed once it isn't.
    #[test]
    fn a_ready_made_character_must_be_placed_once() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // (Changed in memory only: nothing is saved.)
        let mut ws = Workspace::new(root.join("example_project"), crate::Gpu::No).unwrap();
        let said = |ws: &mut Workspace| {
            ws.refresh_problems();
            ws.problems.list.iter().filter(|p| p.text.contains("ready-made character")).map(|p| p.text.clone()).collect::<Vec<_>>()
        };
        assert!(said(&mut ws).is_empty(), "the example offers none");
        // A definition nobody placed, and one placed more than once (the example's guards: placed on several maps or
        // several times).
        ws.project.db.characters.push(rustpg_engine::defs::CharacterDef::fresh("nobody_placed"));
        ws.project.config.party_building.ready_made = vec!["nobody_placed".into()];
        let none = said(&mut ws);
        assert!(none.len() == 1 && none[0].contains("nobody_placed is placed on no map"), "{none:?}");
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for f in ws.problems.maps.values() {
            for e in f.map.iter().flat_map(|m| m.entities.iter()).filter(|e| e.kind == rustpg_engine::entity::EntityKind::Character) {
                *count.entry(e.def.clone()).or_default() += 1;
            }
        }
        let once = count.iter().find(|(_, n)| **n == 1).map(|(d, _)| d.clone()).expect("a character placed once");
        let twice = count.iter().find(|(_, n)| **n > 1).map(|(d, _)| d.clone()).expect("a character placed more than once");
        ws.project.config.party_building.ready_made = vec![once.clone(), twice.clone()];
        let more = said(&mut ws);
        assert!(more.len() == 1 && more[0].contains(&format!("{twice} is placed")) && more[0].contains("times"), "{more:?}");
    }

    #[test]
    fn a_problem_is_found_at_its_field() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-field-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // A sword that teaches a spell that isn't there, with an icon file that isn't either; a recipe whose second ingredient is missing; a sheet without its picture.
        ws.make_def(RefKind::Item, "Sword", None).unwrap();
        let mut sword = ws.def_value(RefKind::Item, "sword").unwrap();
        sword["teaches"] = "no_such_spell".into();
        sword["icon"] = "icons/items/no_sword.png".into();
        ws.set_def_value(RefKind::Item, "sword", sword).unwrap();
        ws.make_def(RefKind::Item, "Pebble", None).unwrap();
        ws.make_def(RefKind::Recipe, "Stew", None).unwrap();
        let mut stew = ws.def_value(RefKind::Recipe, "stew").unwrap();
        stew["result"] = "sword".into();
        stew["ingredients"] = serde_json::json!([{ "item": "sword", "count": 1 }, { "item": "moon_apple", "count": 2 }]);
        ws.set_def_value(RefKind::Recipe, "stew", stew).unwrap();
        ws.make_def(RefKind::Texture, "Lost", None).unwrap();
        let mut lost = ws.def_value(RefKind::Texture, "lost").unwrap();
        lost["image"] = "textures/lost.png".into();
        ws.set_def_value(RefKind::Texture, "lost", lost).unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let field = |kind: RefKind, id: &str, has: &str| {
            let p = ws.problems.list.iter().find(|p| p.target == Target::Def(kind, id.to_string()) && p.text.contains(has)).unwrap_or_else(|| panic!("no problem of {id} says {has}: {:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>()));
            ws.problem_field(p)
        };
        assert_eq!(field(RefKind::Item, "sword", "no_such_spell").as_deref(), Some("/teaches"));
        assert_eq!(field(RefKind::Item, "sword", "no_sword.png isn't there").as_deref(), Some("/icon"));
        // An item without one: its icon field.
        assert_eq!(field(RefKind::Item, "pebble", "has no icon").as_deref(), Some("/icon"));
        assert_eq!(field(RefKind::Recipe, "stew", "moon_apple").as_deref(), Some("/ingredients/1/item"));
        assert_eq!(field(RefKind::Texture, "lost", "is missing").as_deref(), Some("/image"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn items_props_and_characters_nothing_places_or_names_are_unused() {
        let dir = std::env::temp_dir().join(format!("rustpg-unused-things-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        for name in ["Lonely", "Cooked", "Scripted", "Placed"] {
            ws.make_def(RefKind::Item, name, None).unwrap();
        }
        ws.make_def(RefKind::Prop, "Old crate", None).unwrap();
        ws.make_def(RefKind::Character, "Hermit", None).unwrap();
        // Named by a recipe, mentioned in a script, placed on the start map.
        ws.make_def(RefKind::Recipe, "Stew", None).unwrap();
        let mut stew = ws.def_value(RefKind::Recipe, "stew").unwrap();
        stew["result"] = "cooked".into();
        ws.set_def_value(RefKind::Recipe, "stew", stew).unwrap();
        std::fs::create_dir_all(ws.project.scripts_dir()).unwrap();
        std::fs::write(ws.project.scripts_dir().join("main.rhai"), "fn gift() {\n    give_item(\"scripted\", 1);\n}\n").unwrap();
        ws.open_map("start");
        let ts = ws.ts();
        ws.place_entity(rustpg_engine::entity::EntityKind::Item, "placed", gfx::prelude::vec2(3.5 * ts, 3.5 * ts)).unwrap();
        let unused = ws.unused_placeables();
        let has = |k: RefKind, id: &str| unused.contains(&(k, id.to_string()));
        assert!(has(RefKind::Item, "lonely") && has(RefKind::Prop, "old_crate") && has(RefKind::Character, "hermit"), "{unused:?}");
        assert!(!has(RefKind::Item, "cooked") && !has(RefKind::Item, "scripted") && !has(RefKind::Item, "placed"), "{unused:?}");
        assert!(!has(RefKind::Character, &ws.project.config.player.clone()), "the player's character is the game's");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_reference_is_fixed_by_making_what_is_missing_or_taking_it_from_the_library() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-problem-fix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        // A recipe that makes a thing that isn't there, from another that isn't there.
        ws.make_def(RefKind::Recipe, "Stew", None).unwrap();
        let mut value = ws.def_value(RefKind::Recipe, "stew").unwrap();
        value["result"] = "moon_stew".into();
        value["ingredients"] = serde_json::json!([{ "item": "apple", "count": 2 }]);
        ws.set_def_value(RefKind::Recipe, "stew", value).unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let missing: Vec<(RefKind, String)> = ws.problems.list.iter().filter_map(|p| p.missing()).collect();
        assert!(missing.contains(&(RefKind::Item, "moon_stew".to_string())) && missing.contains(&(RefKind::Item, "apple".to_string())), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        // The apple is in the library: taken from there, with its icon's file. The stew is
        // nowhere: made, empty, under the id the recipe names.
        ws.add_missing_from_library(RefKind::Item, "apple").unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.item("apple").is_some_and(|a| !a.icon.is_empty() && ws.project.path(&a.icon).is_file()));
        assert!(ws.add_missing_from_library(RefKind::Item, "moon_stew").is_err(), "the library has no such thing");
        ws.create_missing(RefKind::Item, "moon_stew").unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.item("moon_stew").is_some());
        assert!(!ws.problems.list.iter().any(|p| p.missing().is_some()), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert!(ws.create_missing(RefKind::Item, "moon_stew").is_err() && ws.create_missing(RefKind::Map, "nowhere").is_err());
        // Each was a step: undone, the stew is missing again.
        ws.undo().unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.item("moon_stew").is_none() && ws.project.db.item("apple").is_some());
        // *Use another*: the stew is missing again; what names it names the apple instead, in
        // the definitions, on the map and in a script.
        ws.open_map("start");
        let ts = ws.ts();
        ws.place_entity(rustpg_engine::entity::EntityKind::Item, "moon_stew", gfx::prelude::vec2(3.5 * ts, 3.5 * ts)).unwrap_or_default();
        if let Some(doc) = ws.doc.as_mut() {
            // (Placed by hand where the editor refuses what doesn't exist.)
            if !doc.map.entities.iter().any(|e| e.def == "moon_stew") {
                let mut e: rustpg_engine::entity::EntityInstance = serde_json::from_value(serde_json::json!({ "uid": 900, "kind": "Item", "def": "moon_stew", "x": 112.0, "y": 112.0, "facing": "Down" })).unwrap();
                e.uid = 900;
                doc.map.entities.push(e);
                doc.mark_changed();
            }
        }
        ws.save_all().unwrap();
        std::fs::create_dir_all(ws.project.scripts_dir()).unwrap();
        std::fs::write(ws.project.scripts_dir().join("main.rhai"), "fn feast() {\n    give_item(\"moon_stew\", 1);\n}\n").unwrap();
        ws.refresh_refs();
        ws.refresh_problems();
        assert!(ws.problems.list.iter().filter(|p| p.missing() == Some((RefKind::Item, "moon_stew".to_string()))).count() >= 2, "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert!(ws.use_another(RefKind::Item, "apple", "moon_stew").unwrap_err().contains("exists"), "the apple is there");
        assert!(ws.use_another(RefKind::Item, "moon_stew", "sun_stew").unwrap_err().contains("there is no item"));
        let said = ws.use_another(RefKind::Item, "moon_stew", "apple").unwrap();
        assert!(said.starts_with("What named 'moon_stew' names 'apple' now") && said.contains("main.rhai"), "{said}");
        assert_eq!(ws.def_value(RefKind::Recipe, "stew").unwrap()["result"], "apple");
        assert!(ws.project.load_map("start").unwrap().entities.iter().any(|e| e.def == "apple"));
        assert!(std::fs::read_to_string(ws.project.scripts_dir().join("main.rhai")).unwrap().contains("give_item(\"apple\", 1)"));
        assert!(!ws.problems.list.iter().any(|p| p.missing().is_some()), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert!(ws.use_another(RefKind::Item, "moon_stew", "apple").is_err(), "nothing names it any more");
        assert!(said.contains("(written to the project)"), "{said}");
        // It was written at once, and undo writes it all back: the definitions, the map, the script.
        let on_disk = |ws: &Workspace| {
            let recipe = rustpg_engine::project::Project::load(&ws.project.root).unwrap().db.recipe("stew").unwrap().result.clone();
            let map = ws.project.load_map("start").unwrap().entities.iter().any(|e| e.def == "moon_stew");
            let script = std::fs::read_to_string(ws.project.scripts_dir().join("main.rhai")).unwrap().contains("moon_stew");
            (recipe, map, script)
        };
        assert_eq!(on_disk(&ws), ("apple".to_string(), false, false));
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!(on_disk(&ws), ("moon_stew".to_string(), true, true), "undone: the files are as they were");
        assert_eq!(ws.def_value(RefKind::Recipe, "stew").unwrap()["result"], "moon_stew");
        assert!(!ws.is_dirty(), "and nothing waits to be saved");
        ws.redo().unwrap();
        ws.history_frame(None);
        assert_eq!(on_disk(&ws), ("apple".to_string(), false, false), "redone");
        // The two texts a missing thing is told by.
        let p = |text: String| Problem { severity: Severity::Error, area: Area::Maps, place: String::new(), text, target: Target::Project };
        assert_eq!(p(own_text(RefKind::Prop, "old chest")).missing(), Some((RefKind::Prop, "old chest".to_string())));
        assert_eq!(p("its file a.png is missing".into()).missing(), None);
        let _ = std::fs::remove_dir_all(dir);
    }


    #[test]
    fn a_missing_spawn_point_and_a_plugin_too_new_are_fixed_in_one_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.config.start_spawn = "harbour".into();
        rustpg_engine::plugins::write_def(&dir, "future", &rustpg_engine::plugins::PluginDef { name: "Future".into(), version: "2.0".into(), api: "99.0".into(), ..Default::default() }).unwrap();
        ws.project.config.plugins.push(rustpg_engine::plugins::PluginRef { id: "future".into(), enabled: true, parameters: Default::default(), keys: Default::default() });
        ws.refresh_problems();
        let fixes = |ws: &Workspace, lib: &[(String, String)]| ws.problems.list.iter().flat_map(|p| p.quick_fixes(lib)).collect::<Vec<_>>();
        assert_eq!(fixes(&ws, &[]), vec![QuickFix::PluginOff("future".into()), QuickFix::SpawnPoint], "errors first");
        assert_eq!(fixes(&ws, &[("future".into(), "0.27".into())]).len(), 3, "the library's version runs here: offered too");
        assert!(fixes(&ws, &[("future".into(), "99.1".into())]).len() == 2, "not one that is as new");
        let said = ws.quick_fix(&QuickFix::SpawnPoint).unwrap();
        assert!(said.contains("harbour"), "{said}");
        let said = ws.quick_fix(&QuickFix::PluginOff("future".into())).unwrap();
        assert!(said.contains("switched off"), "{said}");
        assert!(fixes(&ws, &[]).is_empty(), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_character_without_a_stat_block_is_said_and_given_the_commoners() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-commoner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let fighter = rustpg_engine::defs::CharacterDef { id: "brawler".into(), name: "Brawler".into(), combatant: true, ..Default::default() };
        let bystander = rustpg_engine::defs::CharacterDef { id: "onlooker".into(), name: "Onlooker".into(), ..Default::default() };
        ws.project.db.characters.extend([fighter, bystander]);
        ws.project.db.reindex();
        ws.refresh_problems();
        let said: Vec<String> = ws.problems.list.iter().filter(|p| p.text == NO_STAT_BLOCK).map(|p| p.line()).collect();
        assert_eq!(said.len(), 1, "the one that fights: {said:?}");
        let said_too: Vec<String> = ws.problems.list.iter().filter(|p| p.text == NO_BYSTANDERS_BLOCK).map(|p| p.line()).collect();
        assert!(said_too.len() == 1 && said_too[0].contains("onlooker"), "and the one that keeps out of fights: {said_too:?}");
        assert!(said[0].contains("brawler"), "{said:?}");
        let fixes: Vec<QuickFix> = ws.problems.list.iter().flat_map(|p| p.quick_fixes(&[])).collect();
        assert_eq!(fixes, vec![QuickFix::CommonerBlock("brawler".into()), QuickFix::CommonerBlock("onlooker".into())]);
        for f in &fixes {
            ws.quick_fix(f).unwrap();
        }
        let block = ws.project.db.characters.iter().find(|c| c.id == "brawler").and_then(|c| c.stats.clone()).expect("a stat block");
        assert_eq!(block.hp, rustpg_engine::srd::commoner().hp);
        assert!(ws.problems.list.iter().all(|p| p.text != NO_STAT_BLOCK && p.text != NO_BYSTANDERS_BLOCK));
        assert!(ws.give_commoner_block("brawler").is_err(), "not twice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_player_character_and_the_start_map_are_chosen_from_the_list() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-choose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::Character, "Hero", None).unwrap();
        ws.project.config.player = String::new();
        ws.project.config.start_map = "nowhere".into();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = || ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let choices: Vec<Choice> = ws.problems.list.iter().filter_map(|p| p.choice()).collect();
        assert!(choices.contains(&Choice::Player) && choices.contains(&Choice::StartMap), "{:?}", lines());
        // Only something that exists; each a step.
        assert!(ws.choose_setting(Choice::StartMap, "nowhere_else").is_err());
        let steps = ws.timeline.done.len();
        assert_eq!(ws.choose_setting(Choice::StartMap, "start").unwrap(), "The start map is start now");
        assert_eq!(ws.choose_setting(Choice::Player, "hero").unwrap(), "The player character is hero now");
        ws.history_frame(None);
        assert!(ws.timeline.done.len() > steps);
        assert_eq!((ws.project.config.start_map.as_str(), ws.project.config.player.as_str()), ("start", "hero"));
        // Checked again by itself: neither is said any more.
        assert!(!ws.problems.list.iter().any(|p| p.choice().is_some()), "{:?}", ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn world_maps_and_their_exits_are_checked() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-world-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.create_map("harbour", 20, 20, None).unwrap();
        ws.make_def(RefKind::WorldMap, "Region", None).unwrap();
        let mut value = ws.def_value(RefKind::WorldMap, "region").unwrap();
        value["places"] = serde_json::json!([
            { "id": "home", "map": "start", "spawn": "start" },
            { "id": "harbour", "map": "harbour", "spawn": "pier" },
            { "id": "moon", "map": "moon" },
        ]);
        value["routes"] = serde_json::json!([{ "id": "road", "from": "home", "to": "harbour" }, { "id": "sea", "from": "harbour", "to": "island" }]);
        ws.set_def_value(RefKind::WorldMap, "region", value).unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = |ws: &Workspace| ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let says = |ws: &Workspace, part: &str| lines(ws).iter().any(|l| l.contains(part));
        assert!(says(&ws, "\"moon\", which doesn't exist"), "{:?}", lines(&ws));
        assert!(says(&ws, "spawn \"pier\", which map harbour doesn't have"), "{:?}", lines(&ws));
        assert!(says(&ws, "the place \"island\", which the world map doesn't have"), "{:?}", lines(&ws));
        assert!(says(&ws, "nothing opens it"), "{:?}", lines(&ws));
        assert!(says(&ws, "map harbour: can't be reached"), "{:?}", lines(&ws));
        // A world exit on the start map: the world map is opened, and its places reached.
        ws.open_map("start");
        let map = &mut ws.doc.as_mut().unwrap().map;
        let exit = map.alloc_uid();
        map.zones.push(rustpg_engine::map::Zone { uid: exit, name: "road_out".into(), x: 1, y: 1, w: 1, h: 1, kind: ZoneKind::WorldExit { world: "atlas".into(), place: "home".into() }, triggers: vec![], loot: None, shape: Default::default() });
        ws.save_map().unwrap();
        ws.refresh_problems();
        assert!(says(&ws, "opens world map \"atlas\", which doesn't exist"), "{:?}", lines(&ws));
        for z in &mut ws.doc.as_mut().unwrap().map.zones {
            if z.uid == exit {
                z.kind = ZoneKind::WorldExit { world: "region".into(), place: "nowhere".into() };
            }
        }
        ws.save_map().unwrap();
        ws.refresh_problems();
        assert!(says(&ws, "puts the party at place \"nowhere\", which world map region doesn't have"), "{:?}", lines(&ws));
        assert!(!says(&ws, "nothing opens it") && !says(&ws, "map harbour: can't be reached"), "{:?}", lines(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A bridge (a prop walked on) over a chasm needs no paint: the deck carries walkers over the
    /// chasm's tiles, so it isn't said to stand where nobody steps. A chasm tile painted *Walkable*
    /// with no deck over it is said (walked over thin air); one under the bridge is not.
    #[test]
    fn walkable_paint_on_a_chasm_needs_a_bridge() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-chasm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.project.db.materials.push(rustpg_engine::ground::MaterialDef { depth: 64.0, ..rustpg_engine::ground::MaterialDef::fresh("pit") });
        let mut bridge = rustpg_engine::defs::PropDef::fresh("plank_bridge");
        bridge.hitbox = [96.0, 160.0];
        bridge.walk_on = Some(rustpg_engine::defs::WalkOn { height: 14.0, shape: rustpg_engine::defs::WalkShape::Arch, dip: 0.0, step: String::new() });
        ws.project.db.props.push(bridge);
        ws.project.db.reindex();
        ws.create_map("gorge", 20, 12, None).unwrap();
        ws.open_map("gorge");
        let map = &mut ws.doc.as_mut().unwrap().map;
        let v = map.material_value("pit").unwrap();
        map.ground.paint_rect((0.0, 5.0 * 32.0), (20.0 * 32.0, 8.0 * 32.0), v);
        // The bridge over columns 10 to 12, rows 4 to 8; one tile under it painted as before (left
        // alone), one far from it.
        let uid = map.alloc_uid();
        map.entities.push(rustpg_engine::entity::EntityInstance::new(uid, EntityKind::Prop, "plank_bridge", 11.5 * 32.0, 9.0 * 32.0));
        map.set_collision(11, 6, rustpg_engine::map::CollisionOverride::Walkable);
        map.set_collision(3, 6, rustpg_engine::map::CollisionOverride::Walkable);
        ws.save_map().unwrap();
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = |ws: &Workspace| ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let says = |ws: &Workspace, part: &str| lines(ws).iter().any(|l| l.contains(part));
        assert!(says(&ws, "the chasm's tile 3,6 is painted Walkable, but no bridge lies over it"), "{:?}", lines(&ws));
        assert!(!says(&ws, "3,6 and 1 more"), "the tile under the bridge is not said: {:?}", lines(&ws));
        assert!(!says(&ws, "is walked on, but"), "the bridge carries walkers over the chasm: {:?}", lines(&ws));
        let map = &mut ws.doc.as_mut().unwrap().map;
        map.set_collision(3, 6, rustpg_engine::map::CollisionOverride::Auto);
        ws.save_map().unwrap();
        ws.refresh_problems();
        assert!(!says(&ws, "painted Walkable, but no bridge"), "{:?}", lines(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What drawing a world map can get wrong: a route with one end, places off the picture or on
    /// one spot, ids taken twice, a place nothing reaches (unless a world exit, an action or a
    /// script names it).
    #[test]
    fn what_a_drawn_world_map_gets_wrong_is_checked() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-drawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::WorldMap, "Region", None).unwrap();
        let mut value = ws.def_value(RefKind::WorldMap, "region").unwrap();
        value["places"] = serde_json::json!([
            { "id": "home", "map": "start", "x": 100.0, "y": 100.0 },
            { "id": "mill", "map": "start", "x": 105.0, "y": 104.0 },
            { "id": "far", "map": "start", "x": 1100.0, "y": 300.0 },
            { "id": "cave", "map": "start", "x": 400.0, "y": 400.0 },
            { "id": "home", "map": "start", "x": 600.0, "y": 100.0 },
        ]);
        value["routes"] = serde_json::json!([
            { "id": "road", "from": "home", "to": "far", "points": [{ "x": 300.0, "y": -20.0 }] },
            { "id": "road", "from": "home", "to": "mill" },
            { "id": "stub", "from": "home", "to": "" },
        ]);
        ws.set_def_value(RefKind::WorldMap, "region", value).unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = |ws: &Workspace| ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let says = |ws: &Workspace, part: &str| lines(ws).iter().any(|l| l.contains(part));
        assert!(says(&ws, "the route \"stub\" has only one end"), "{:?}", lines(&ws));
        assert!(!says(&ws, "the place \"\", which"), "an empty end is said as one end: {:?}", lines(&ws));
        assert!(says(&ws, "the place \"far\" lies off the picture (1100, 300 outside its 1024 x 768)"), "{:?}", lines(&ws));
        assert!(says(&ws, "point 1 of the route \"road\" lies off the picture"), "{:?}", lines(&ws));
        assert!(says(&ws, "the places \"home\" and \"mill\" lie on the same spot"), "{:?}", lines(&ws));
        assert!(says(&ws, "two places are called \"home\"") && says(&ws, "two routes are called \"road\""), "{:?}", lines(&ws));
        assert!(says(&ws, "no route reaches the place \"cave\""), "{:?}", lines(&ws));
        assert!(!says(&ws, "no route reaches the place \"far\"") && !says(&ws, "no route reaches the place \"mill\""), "{:?}", lines(&ws));
        // A script naming the cave: the party gets there that way.
        std::fs::write(dir.join("scripts").join("trips.rhai"), "fn trip() { travel_to(\"region\", \"cave\"); }\n").unwrap();
        ws.refresh_problems();
        assert!(!says(&ws, "no route reaches the place \"cave\""), "{:?}", lines(&ws));
        // A route drawn to it: fine without the script too.
        std::fs::remove_file(dir.join("scripts").join("trips.rhai")).unwrap();
        ws.world_route_add("region", "mill", "cave", &[]).unwrap();
        ws.history_frame(None);
        ws.refresh_problems();
        assert!(!says(&ws, "no route reaches the place \"cave\""), "{:?}", lines(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Encounters and events on the way: a terrain's battle map without the party's spawn point,
    /// the monsters' zone or a way out; monsters, common events and script functions that don't
    /// exist; a route meeting monsters with no battle map. The battle map is reached through the
    /// world map, and its way out may name no world map.
    #[test]
    fn encounters_and_events_on_the_way_are_checked() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-road-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.create_map("ambush", 12, 12, None).unwrap();
        ws.make_def(RefKind::WorldMap, "Region", None).unwrap();
        let mut value = ws.def_value(RefKind::WorldMap, "region").unwrap();
        value["places"] = serde_json::json!([{ "id": "home", "map": "start" }, { "id": "far", "map": "start" }]);
        value["routes"] = serde_json::json!([
            { "id": "road", "from": "home", "to": "far", "terrain": "road",
              "events": [{ "id": "storm", "common": "no_such_event", "function": "no_such_fn" }, { "id": "empty" }] },
            { "id": "marsh", "from": "home", "to": "far", "terrain": "marsh", "encounters": { "monsters": [{ "character": "bog_thing" }] } },
        ]);
        value["terrains"] = serde_json::json!([{ "terrain": "road", "battle_map": "ambush", "encounters": { "monsters": [{ "character": "wolfling", "count": 2 }] } }]);
        ws.set_def_value(RefKind::WorldMap, "region", value).unwrap();
        ws.open_map("start");
        let map = &mut ws.doc.as_mut().unwrap().map;
        let exit = map.alloc_uid();
        map.zones.push(rustpg_engine::map::Zone { uid: exit, name: "road_out".into(), x: 1, y: 1, w: 1, h: 1, kind: ZoneKind::WorldExit { world: "region".into(), place: "home".into() }, triggers: vec![], loot: None, shape: Default::default() });
        ws.save_map().unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = |ws: &Workspace| ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let says = |ws: &Workspace, part: &str| lines(ws).iter().any(|l| l.contains(part));
        for part in [
            "battle map ambush has no spawn point for the party",
            "has no zone \"foes\" for the monsters",
            "battle map ambush has no World exit zone",
            "\"wolfling\"",
            "\"bog_thing\"",
            "\"no_such_event\"",
            "no_such_fn(), which the project doesn't have",
            "the event \"empty\" of route \"road\" runs nothing",
            "the route \"marsh\" meets monsters, but no battle map",
        ] {
            assert!(says(&ws, part), "{part}: {:?}", lines(&ws));
        }
        assert!(!says(&ws, "map ambush: can't be reached"), "the world map reaches its battle map: {:?}", lines(&ws));
        // The battle map with its spawn point, the monsters' zone and its way out (no world named).
        ws.open_map("ambush");
        let map = &mut ws.doc.as_mut().unwrap().map;
        for (name, x, w, kind) in [("party", 2, 1, ZoneKind::Spawn), ("foes", 7, 3, ZoneKind::Spawn), ("road_on", 11, 1, ZoneKind::WorldExit { world: String::new(), place: String::new() })] {
            let uid = map.alloc_uid();
            map.zones.push(rustpg_engine::map::Zone { uid, name: name.into(), x, y: 5, w, h: w, kind, triggers: vec![], loot: None, shape: Default::default() });
        }
        ws.save_map().unwrap();
        ws.refresh_problems();
        assert!(!says(&ws, "battle map ambush has no") && !says(&ws, "\"foes\" for the monsters") && !says(&ws, "zone road_on"), "{:?}", lines(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Vehicles and passage: a place selling passage on a route that doesn't leave it or isn't
    /// there, a vehicle no route from its place takes, a vehicle without a picture, a shop's ware
    /// and a passage naming vehicles that don't exist. A sea route no vehicle travels is no
    /// problem (a ship may come with the story).
    #[test]
    fn vehicles_and_passage_are_checked() {
        let dir = std::env::temp_dir().join(format!("rustpg-problem-vehicles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::Vehicle, "Ship", None).unwrap();
        let mut ship = ws.def_value(RefKind::Vehicle, "ship").unwrap();
        ship["kind"] = "sea".into();
        ws.set_def_value(RefKind::Vehicle, "ship", ship).unwrap();
        ws.make_def(RefKind::Character, "Stablehand", None).unwrap();
        let mut hand = ws.def_value(RefKind::Character, "stablehand").unwrap();
        hand["shop"] = serde_json::json!({ "items": [{ "vehicle": "pony" }] });
        ws.set_def_value(RefKind::Character, "stablehand", hand).unwrap();
        ws.make_def(RefKind::WorldMap, "Region", None).unwrap();
        let mut value = ws.def_value(RefKind::WorldMap, "region").unwrap();
        value["places"] = serde_json::json!([
            { "id": "home", "map": "start", "passage": [{ "vehicle": "ship", "routes": ["far_road", "nowhere"] }, { "vehicle": "ship" }, { "vehicle": "griffin", "hire": true }] },
            { "id": "far", "map": "start" },
            { "id": "isle", "map": "start" },
        ]);
        value["routes"] = serde_json::json!([
            { "id": "road", "from": "home", "to": "far" },
            { "id": "far_road", "from": "far", "to": "isle" },
            { "id": "sea", "from": "far", "to": "isle", "vehicles": ["sea"] },
        ]);
        ws.set_def_value(RefKind::WorldMap, "region", value).unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        ws.refresh_problems();
        let lines = |ws: &Workspace| ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>();
        let says = |ws: &Workspace, part: &str| lines(ws).iter().any(|l| l.contains(part));
        for part in [
            "sells passage on ship on the route \"far_road\", which doesn't leave it",
            "on the route \"nowhere\", which the world map doesn't have",
            "sells passage on ship, but no route from there takes the kind \"sea\"",
            "vehicle ship: has no picture",
            "\"griffin\"",
            "\"pony\"",
        ] {
            assert!(says(&ws, part), "{part}: {:?}", lines(&ws));
        }
        assert!(!says(&ws, "route \"sea\""), "a sea route is no problem: {:?}", lines(&ws));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A map and a model's file, each written twice within a step of the clock and as long the second time: the list goes
    /// by what they hold now.
    #[test]
    fn files_written_again_at_once_are_checked_again() {
        use crate::filestamp::tests::{coarse_clock, rename_zone_at_once, rewrite_at_once};
        coarse_clock();
        let dir = std::env::temp_dir().join(format!("rustpg_problems_again_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.problem_maps();
        let first = |ws: &Workspace| ws.problems.maps["start"].map.as_ref().unwrap().zones[0].name.clone();
        let old = first(&ws);
        let new = rename_zone_at_once(&ws, "start");
        assert_ne!(old, new);
        ws.problem_maps();
        assert_eq!(first(&ws), new);
        // The clips of a model that isn't loaded.
        let glb = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures/model_two_bones.glb")).unwrap();
        let file = dir.join("models/bones.glb");
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(&file, &glb).unwrap();
        let clip = |clip: &str| rustpg_engine::defs::ClipMap { anim: "idle".into(), clip: clip.into(), fps: 12.0, hit: None, as_made: false };
        ws.project.db.models.push(rustpg_engine::defs::ModelDef { clips: vec![clip("bend")], ..rustpg_engine::defs::ModelDef::new("bones", "models/bones.glb") });
        ws.problem_clips();
        assert_eq!(ws.clips_of("bones"), Some(vec!["bend".to_string()]));
        let at = glb.windows(6).position(|w| w == b"\"bend\"").unwrap();
        let mut other = glb.clone();
        other[at..at + 6].copy_from_slice(b"\"sway\"");
        rewrite_at_once(&file, &other);
        ws.problem_clips();
        assert_eq!(ws.clips_of("bones"), Some(vec!["sway".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
