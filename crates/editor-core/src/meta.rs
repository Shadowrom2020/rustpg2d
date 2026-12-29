//! What the editor keeps about a project's assets beside their definitions: the creator's own
//! order. A folder, tags, notes and a favourite mark per definition or map, in
//! `editor/meta.ron` of the project. The game never reads the file, and exports leave it out.
//!
//! It is written at once when it changes (no "unsaved" state of its own), and its changes are
//! steps of the one history. Entries follow renames; an entry of something deleted stays until
//! the next writing (so undoing the deletion finds it again) and is left out then.

use std::collections::BTreeMap;
use std::path::Path;

use rustpg_engine::refactor::RefKind;
use serde::{Deserialize, Serialize};

use crate::history::Extra;
use crate::workspace::{Selection, Workspace};

/// The file, in the project's folder.
pub const FILE: &str = "editor/meta.ron";

fn is_false(b: &bool) -> bool {
    !*b
}

/// What the creator noted about one asset.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AssetMeta {
    /// Where the creator keeps it, parts separated by `/` (`Village/People`); "" = nowhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub favorite: bool,
    /// A map: where its card lies in the World view (`None`: where the view puts it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<[f32; 2]>,
    /// The pack it came from (its id; [`Meta::packs`] says what that pack is) and the version
    /// it came as: whose work it is, and what an update of the pack compares with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// A map: what the creator hid in its view (the Outliner's eyes), and what is locked there
    /// (drawn, but clicks go through it), as [`mark_of`] names them. The creator's view only:
    /// not a step of the history, never in the map's file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locked: Vec<String>,
    /// It came with the new game (the basics from the asset library it was started with): the
    /// clean-up never offers it when the project is left.
    #[serde(default, skip_serializing_if = "is_false")]
    pub basics: bool,
    /// A 3D model: which bone of another model (by its id; `library:ID` one of the asset library, `file:NAME:BONES` a file) each of its bones goes by when clips are carried over from there
    /// (`carry.rs`). Not a step of the history.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bone_maps: BTreeMap<String, crate::bonemap::BoneMap>,
}

/// How a thing of a map is named among its view marks: `e12` a placed thing, `z3` a zone,
/// `s:oak` every piece of scenery of prop `oak` (scenery has no number of its own). `None` for
/// anything else (a region of tiles).
pub fn mark_of(map: &rustpg_engine::map::Map, sel: &Selection) -> Option<String> {
    match sel {
        Selection::Entity(uid) => Some(format!("e{uid}")),
        Selection::Zone(uid) => Some(format!("z{uid}")),
        Selection::Scenery(d) => map.decor_defs.get(d.def as usize).map(|id| format!("s:{id}")),
        _ => None,
    }
}

/// The marks of everything on `map` now.
fn live_marks(map: &rustpg_engine::map::Map) -> std::collections::HashSet<String> {
    let mut out: std::collections::HashSet<String> = map.entities.iter().map(|e| format!("e{}", e.uid)).chain(map.zones.iter().map(|z| format!("z{}", z.uid))).collect();
    for d in &map.decor {
        if let Some(id) = map.decor_defs.get(d.def as usize) {
            out.insert(format!("s:{id}"));
        }
    }
    out
}

/// What of a map is hidden (or locked) in the editor's view, ready to be asked thing by thing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
    pub entities: std::collections::HashSet<u32>,
    pub zones: std::collections::HashSet<u32>,
    /// Props whose scenery is marked, by id.
    pub scenery: std::collections::HashSet<String>,
}

impl Marked {
    pub fn of(keys: &[String]) -> Marked {
        let mut m = Marked::default();
        for k in keys {
            if let Some(id) = k.strip_prefix("s:") {
                m.scenery.insert(id.to_string());
            } else if let Some(uid) = k.strip_prefix('e').and_then(|u| u.parse().ok()) {
                m.entities.insert(uid);
            } else if let Some(uid) = k.strip_prefix('z').and_then(|u| u.parse().ok()) {
                m.zones.insert(uid);
            }
        }
        m
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty() && self.zones.is_empty() && self.scenery.is_empty()
    }

    /// Whether `sel` of `map` is marked.
    pub fn has(&self, map: &rustpg_engine::map::Map, sel: &Selection) -> bool {
        match sel {
            Selection::Entity(uid) => self.entities.contains(uid),
            Selection::Zone(uid) => self.zones.contains(uid),
            Selection::Scenery(d) => map.decor_defs.get(d.def as usize).is_some_and(|id| self.scenery.contains(id)),
            _ => false,
        }
    }

    /// How many marked things are on `map` (a prop's scenery counts once).
    pub fn count(&self, map: &rustpg_engine::map::Map) -> usize {
        let live = live_marks(map);
        self.entities.iter().filter(|u| live.contains(&format!("e{u}"))).count() + self.zones.iter().filter(|u| live.contains(&format!("z{u}"))).count() + self.scenery.iter().filter(|id| live.contains(&format!("s:{id}"))).count()
    }

    /// The scenery slots of `map` (`Decor::def`) that are marked.
    pub fn slots(&self, map: &rustpg_engine::map::Map) -> std::collections::HashSet<u16> {
        map.decor_defs.iter().enumerate().filter(|(_, id)| self.scenery.contains(*id)).map(|(k, _)| k as u16).collect()
    }
}

/// Where an asset of the project came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub pack: String,
    pub version: String,
}

/// A pack some of the project's assets came from, as the project remembers it (the library
/// it was installed in may be another by the time the game is published).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PackCredit {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    /// The line a game that uses it shows in its credits.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attribution: String,
}

impl PackCredit {
    /// The line for the game's credits: the pack's own, else made from what is known of it.
    pub fn line(&self) -> String {
        if !self.attribution.trim().is_empty() {
            return self.attribution.trim().to_string();
        }
        let mut line = self.title.clone();
        if !self.author.is_empty() {
            line += &format!(" by {}", self.author);
        }
        if !self.licence.is_empty() {
            line += &format!(" ({})", self.licence);
        }
        line
    }
}

impl AssetMeta {
    pub fn is_empty(&self) -> bool {
        *self == AssetMeta::default()
    }
}

/// Every asset's [`AssetMeta`], by `kind:id` (`item:potion`, `map:village`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub assets: BTreeMap<String, AssetMeta>,
    /// The packs assets came from, by pack id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub packs: BTreeMap<String, PackCredit>,
}

/// A tag or folder as it is kept: without spaces around it, a folder without empty parts.
pub fn tidy_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('#').trim().to_string()
}

pub fn tidy_folder(folder: &str) -> String {
    folder.split('/').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/")
}

impl Meta {
    pub fn key(kind: RefKind, id: &str) -> String {
        format!("{}:{id}", kind.name())
    }

    /// Reads the project's file; nothing noted when there is none (or it can't be read: said
    /// on the console, the file stays as it is until something is noted).
    pub fn load(root: &Path) -> Meta {
        let path = root.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => ron::from_str(&text).unwrap_or_else(|e| {
                rustpg_engine::say!(Editor, "{}: {e}", path.display());
                Meta::default()
            }),
            Err(_) => Meta::default(),
        }
    }

    /// Writes the file: the entries that say something about something `exists`.
    pub fn save(&self, root: &Path, exists: impl Fn(&str) -> bool) -> anyhow::Result<()> {
        let assets: BTreeMap<String, AssetMeta> = self.assets.iter().filter(|(key, m)| !m.is_empty() && exists(key)).map(|(k, m)| (k.clone(), m.clone())).collect();
        // (Only the packs something still comes from.)
        let packs = self.packs.iter().filter(|(id, _)| assets.values().any(|m| m.origin.as_ref().is_some_and(|o| o.pack == **id))).map(|(k, v)| (k.clone(), v.clone())).collect();
        let kept = Meta { assets, packs };
        let path = root.join(FILE);
        if kept.assets.is_empty() {
            // Nothing to say: no file (a note undone leaves the project as it was, byte for
            // byte), and no folder when nothing else of the editor's is in it.
            if path.exists() {
                std::fs::remove_file(&path)?;
                if let Some(dir) = path.parent() {
                    let _ = std::fs::remove_dir(dir);
                }
            }
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        rustpg_engine::project::write_ron(&path, &kept)
    }

    pub fn of(&self, kind: RefKind, id: &str) -> Option<&AssetMeta> {
        self.assets.get(&Meta::key(kind, id))
    }

    /// Takes the view's own state (maps' cards in the World view, what is hidden and locked; models' bone maps)
    /// from `now`: an undone note doesn't bring back how the view was then, which was never a
    /// step of the history.
    pub fn keep_view_of(&mut self, now: &Meta) {
        let maps: std::collections::BTreeSet<String> = self.assets.keys().chain(now.assets.keys()).filter(|k| k.starts_with("map:") || k.starts_with("model:")).cloned().collect();
        for key in maps {
            let n = now.assets.get(&key).cloned().unwrap_or_default();
            let entry = self.assets.entry(key.clone()).or_default();
            (entry.card, entry.hidden, entry.locked, entry.bone_maps) = (n.card, n.hidden, n.locked, n.bone_maps);
            if entry.is_empty() {
                self.assets.remove(&key);
            }
        }
    }

    /// The ids of `kind` with something noted, with it.
    pub fn of_kind(&self, kind: RefKind) -> impl Iterator<Item = (&str, &AssetMeta)> {
        let prefix = format!("{}:", kind.name());
        self.assets.iter().filter_map(move |(key, m)| key.strip_prefix(prefix.as_str()).map(|id| (id, m)))
    }

    /// Every tag in use, in the alphabet's order (one spelling of each: `Act 1` and `act 1`
    /// are the same tag).
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.assets.values().flat_map(|m| m.tags.iter().cloned()).collect();
        tags.sort_by_key(|t| (t.to_lowercase(), t.clone()));
        tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        tags
    }

    /// Whether an asset has `tag` (in any spelling).
    pub fn has_tag(&self, kind: RefKind, id: &str, tag: &str) -> bool {
        self.of(kind, id).is_some_and(|m| m.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
    }

    /// Every folder in use, in the alphabet's order.
    pub fn folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = self.assets.values().map(|m| m.folder.clone()).filter(|f| !f.is_empty()).collect();
        folders.sort_by_key(|f| f.to_lowercase());
        folders.dedup();
        folders
    }
}

/// Where a folder goes when `from` is moved into `into` ("" = the top): `Village/People` into
/// `Old` is `Old/People`. `None` when it can't go there (into itself or a folder inside it).
pub fn folder_moved(from: &str, into: &str) -> Option<String> {
    let (from, into) = (tidy_folder(from), tidy_folder(into));
    if from.is_empty() || into == from || into.starts_with(&format!("{from}/")) {
        return None;
    }
    let last = from.rsplit('/').next().unwrap_or(&from);
    Some(if into.is_empty() { last.to_string() } else { format!("{into}/{last}") })
}

/// `folder` with `from` (it or a folder above it) put at `to`: `Village/People/Kids` with
/// `Village/People` at `Old/People` is `Old/People/Kids`. `None`: not in `from`.
pub fn folder_renamed(folder: &str, from: &str, to: &str) -> Option<String> {
    if folder == from {
        Some(to.to_string())
    } else {
        folder.strip_prefix(&format!("{from}/")).map(|rest| format!("{to}/{rest}"))
    }
}

impl Workspace {
    fn meta_exists(&self, key: &str) -> bool {
        let Some((kind, id)) = key.split_once(':') else { return false };
        // (A note on a flag or a variable: kept while the creator keeps it.)
        if crate::names::NameKind::ALL.iter().any(|k| k.key() == kind) {
            return true;
        }
        match RefKind::parse(kind) {
            Some(RefKind::Map) => self.maps.iter().any(|m| m == id),
            Some(k) => self.project.db.has(k, id),
            None => false,
        }
    }

    /// Writes `editor/meta.ron` (a failure is said in the status line).
    pub fn save_meta(&mut self) {
        if !self.project_open {
            return;
        }
        if let Err(e) = self.meta.save(&self.project.root, |key| self.meta_exists(key)) {
            self.set_status(format!("Writing {FILE} failed: {e:#}"));
        }
    }

    /// Notes where map `map`'s card lies in the World view (`None`: where the view puts it).
    /// Written at once; no step of the history (arranging the view changes nothing of the game).
    pub fn set_card_place(&mut self, map: &str, place: Option<[f32; 2]>) {
        self.set_card_of(RefKind::Map, map, place);
    }

    /// Notes where world map `world`'s card lies in the World view (as [`Workspace::set_card_place`]).
    pub fn set_world_card_place(&mut self, world: &str, place: Option<[f32; 2]>) {
        self.set_card_of(RefKind::WorldMap, world, place);
    }

    fn set_card_of(&mut self, kind: RefKind, id: &str, place: Option<[f32; 2]>) {
        let key = Meta::key(kind, id);
        let entry = self.meta.assets.entry(key.clone()).or_default();
        if entry.card == place {
            return;
        }
        entry.card = place;
        if entry.is_empty() {
            self.meta.assets.remove(&key);
        }
        self.save_meta();
    }

    /// What of map `map` is hidden (`lock` false) or locked in the editor's view.
    pub fn view_marks(&self, map: &str, lock: bool) -> Marked {
        self.meta.of(RefKind::Map, map).map_or_else(Marked::default, |m| Marked::of(if lock { &m.locked } else { &m.hidden }))
    }

    /// Hides or shows (`lock`: locks or unlocks) things of open map `map` in the editor's view.
    /// Written at once; no step of the history (it changes nothing of the game). Returns how
    /// many changed.
    pub fn set_view_marks(&mut self, map: &str, what: &[Selection], lock: bool, on: bool) -> usize {
        let Some(doc) = self.doc.as_ref().filter(|d| d.map.name == map).or_else(|| self.parked.get(map)) else { return 0 };
        let keys: Vec<String> = what.iter().filter_map(|s| mark_of(&doc.map, s)).collect();
        let live: std::collections::HashSet<String> = live_marks(&doc.map);
        self.edit_view_marks(map, lock, |list| {
            // (What is no longer on the map goes on the way.)
            list.retain(|k| live.contains(k));
            let before = list.len();
            if on {
                for k in keys {
                    if !list.contains(&k) {
                        list.push(k);
                    }
                }
                list.len() - before
            } else {
                list.retain(|k| !keys.contains(k));
                before - list.len()
            }
        })
    }

    /// *Show all* / *Unlock all* of map `map`. Returns how many there were.
    pub fn clear_view_marks(&mut self, map: &str, lock: bool) -> usize {
        self.edit_view_marks(map, lock, |list| std::mem::take(list).len())
    }

    /// Things of map `map` that are no longer on it leave its view marks (a deleted thing's
    /// number isn't hidden for whatever gets it next).
    pub fn forget_gone_marks(&mut self, map: &str) {
        let Some(doc) = self.doc.as_ref().filter(|d| d.map.name == map).or_else(|| self.parked.get(map)) else { return };
        let live = live_marks(&doc.map);
        for lock in [false, true] {
            self.edit_view_marks(map, lock, |list| {
                let before = list.len();
                list.retain(|k| live.contains(k));
                before - list.len()
            });
        }
    }

    fn edit_view_marks(&mut self, map: &str, lock: bool, edit: impl FnOnce(&mut Vec<String>) -> usize) -> usize {
        let key = Meta::key(RefKind::Map, map);
        let entry = self.meta.assets.entry(key.clone()).or_default();
        let list = if lock { &mut entry.locked } else { &mut entry.hidden };
        let was = list.clone();
        let n = edit(list);
        let changed = *list != was;
        if entry.is_empty() {
            self.meta.assets.remove(&key);
        }
        if changed {
            self.save_meta();
        }
        n
    }

    /// Changes what is noted about an asset: a step of the history, written at once. False
    /// when `edit` changed nothing.
    pub fn meta_edit(&mut self, kind: RefKind, id: &str, edit: impl FnOnce(&mut AssetMeta)) -> bool {
        let before = self.meta.clone();
        let key = Meta::key(kind, id);
        let entry = self.meta.assets.entry(key.clone()).or_default();
        edit(entry);
        entry.folder = tidy_folder(&entry.folder);
        entry.tags = entry.tags.iter().map(|t| tidy_tag(t)).filter(|t| !t.is_empty()).collect();
        let mut seen = std::collections::HashSet::new();
        entry.tags.retain(|t| seen.insert(t.to_lowercase()));
        if entry.is_empty() {
            self.meta.assets.remove(&key);
        }
        if self.meta == before {
            return false;
        }
        let what = noted(before.of(kind, id), self.meta.of(kind, id));
        self.db_hist.record(Extra::Meta(Box::new(before)));
        let step = self.def_step_name(kind, id, Some(&what));
        self.begin_unnamed(&step);
        self.save_meta();
        self.stale = true;
        true
    }

    /// Moves the creator's folder `from`, with what is in it and the folders inside it, into
    /// `into` ("" = the top), for every kind: one step of the history.
    pub fn meta_move_folder(&mut self, from: &str, into: &str) -> Result<String, String> {
        let from = tidy_folder(from);
        let to = folder_moved(&from, into).ok_or_else(|| format!("the folder {from} can't go into {} (itself, or a folder inside it)", if into.is_empty() { "the top" } else { into }))?;
        if to == from {
            return Err(format!("{from} is there already"));
        }
        let before = self.meta.clone();
        let mut n = 0;
        for m in self.meta.assets.values_mut() {
            if let Some(f) = folder_renamed(&m.folder, &from, &to) {
                m.folder = f;
                n += 1;
            }
        }
        if n == 0 {
            return Err(format!("nothing is in the folder {from}"));
        }
        let said = format!("Move the folder {from} to {to}");
        self.db_hist.record(Extra::Meta(Box::new(before)));
        self.begin(&said);
        self.save_meta();
        self.stale = true;
        Ok(format!("{said} ({})", crate::words::count_of(n, "thing")))
    }

    /// An asset was renamed: what is noted about it follows (the rename's step undoes both).
    pub(crate) fn meta_renamed(&mut self, kind: RefKind, old: &str, new: &str) {
        let mut changed = false;
        if let Some(m) = self.meta.assets.remove(&Meta::key(kind, old)) {
            self.meta.assets.insert(Meta::key(kind, new), m);
            changed = true;
        }
        if kind == RefKind::Model {
            for m in self.meta.assets.values_mut() {
                if let Some(map) = m.bone_maps.remove(old) {
                    m.bone_maps.insert(new.to_string(), map);
                    changed = true;
                }
            }
        }
        if changed {
            self.save_meta();
        }
    }

    /// The packs the project's assets came from, with how many of each pack's there are now,
    /// by title.
    pub fn packs_used(&self) -> Vec<(String, PackCredit, usize)> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for (key, m) in &self.meta.assets {
            if let Some(o) = m.origin.as_ref().filter(|_| self.meta_exists(key)) {
                *count.entry(o.pack.as_str()).or_default() += 1;
            }
        }
        let mut out: Vec<(String, PackCredit, usize)> = count.into_iter().map(|(id, n)| (id.to_string(), self.meta.packs.get(id).cloned().unwrap_or_else(|| PackCredit { title: id.to_string(), ..Default::default() }), n)).collect();
        out.sort_by_key(|p| p.1.title.to_lowercase());
        out
    }

    /// The credit lines of the packs in use that the game's credits don't hold yet.
    pub fn credits_missing(&self) -> Vec<String> {
        let credits = self.project.config.credits.to_lowercase();
        self.packs_used().into_iter().map(|(_, p, _)| p.line()).filter(|l| !credits.contains(&l.to_lowercase())).collect()
    }

    /// Puts the credit lines that are missing at the end of the game's credits (one step).
    /// Returns how many.
    pub fn add_pack_credits(&mut self) -> usize {
        let missing = self.credits_missing();
        if missing.is_empty() {
            return 0;
        }
        self.begin("Add the packs' credit lines to the credits");
        let credits = &mut self.project.config.credits;
        if !credits.trim().is_empty() && !credits.ends_with('\n') {
            credits.push('\n');
        }
        *credits += &missing.join("\n");
        self.defs_dirty = true;
        self.stale = true;
        missing.len()
    }

    /// A copy of an asset starts in the same folder with the same tags (not a favourite, no notes).
    pub(crate) fn meta_copied(&mut self, kind: RefKind, from: &str, to: &str) {
        let Some(m) = self.meta.of(kind, from).cloned() else { return };
        // (And it is still that pack's work: the origin goes with it.)
        self.meta_edit(kind, to, |new| {
            new.folder = m.folder;
            new.tags = m.tags;
            new.origin = m.origin;
        });
    }
}

/// What was noted about an asset, from what differs between `was` and `is`: the words of its
/// step in the history (`tag "walk"`, `in the folder Village`).
fn noted(was: Option<&AssetMeta>, is: Option<&AssetMeta>) -> String {
    let none = AssetMeta::default();
    let (was, is) = (was.unwrap_or(&none), is.unwrap_or(&none));
    let mut what = Vec::new();
    let lacks = |tags: &[String], t: &String| !tags.iter().any(|x| x.eq_ignore_ascii_case(t));
    what.extend(is.tags.iter().filter(|t| lacks(&was.tags, t)).map(|t| format!("tag \"{t}\"")));
    what.extend(was.tags.iter().filter(|t| lacks(&is.tags, t)).map(|t| format!("tag \"{t}\" removed")));
    if was.folder != is.folder {
        what.push(if is.folder.is_empty() { "out of its folder".into() } else { format!("in the folder {}", is.folder) });
    }
    if was.favorite != is.favorite {
        what.push(if is.favorite { "a favourite" } else { "no favourite any more" }.into());
    }
    if was.notes != is.notes {
        what.push("notes".into());
    }
    if what.is_empty() { "tags, folder and notes".into() } else { what.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_folders_are_kept_tidy() {
        assert_eq!(tidy_tag("  #boss "), "boss");
        assert_eq!(tidy_folder(" Village / People //"), "Village/People");
        let mut meta = Meta::default();
        meta.assets.insert(Meta::key(RefKind::Item, "potion"), AssetMeta { tags: vec!["healing".into(), "Act 1".into()], folder: "Shop".into(), ..Default::default() });
        meta.assets.insert(Meta::key(RefKind::Map, "village"), AssetMeta { tags: vec!["act 1".into(), "Act 1".into()], ..Default::default() });
        assert_eq!(meta.tags(), ["Act 1", "healing"]);
        assert!(meta.has_tag(RefKind::Map, "village", "ACT 1") && !meta.has_tag(RefKind::Map, "village", "healing"));
        assert_eq!(meta.folders(), ["Shop"]);
        assert_eq!(meta.of_kind(RefKind::Item).map(|(id, _)| id).collect::<Vec<_>>(), ["potion"]);
    }

    #[test]
    fn a_folder_moves_into_another_with_what_is_in_it_as_one_step() {
        assert_eq!(folder_moved("Village/People", "Old").as_deref(), Some("Old/People"));
        assert_eq!(folder_moved("Village/People", "").as_deref(), Some("People"));
        assert_eq!(folder_moved("Village", "Village/People"), None, "not into a folder inside it");
        assert_eq!(folder_renamed("Village/People/Kids", "Village/People", "Old/People").as_deref(), Some("Old/People/Kids"));
        assert_eq!(folder_renamed("Village/Peoples", "Village/People", "Old/People"), None);
        let dir = std::env::temp_dir().join(format!("rustpg-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        for (name, folder) in [("Bread", "Village/Food"), ("Cake", "Village/Food/Sweet"), ("Rock", "Wild")] {
            ws.make_def(RefKind::Item, name, None).unwrap();
            let id = crate::defs::id_from_name(name);
            ws.meta_edit(RefKind::Item, &id, |m| m.folder = folder.into());
        }
        ws.history_frame(None);
        let steps = ws.timeline.done.len();
        let said = ws.meta_move_folder("Village/Food", "Wild").unwrap();
        ws.history_frame(None);
        assert!(said.starts_with("Move the folder Village/Food to Wild/Food (2 things)"), "{said}");
        let folder = |ws: &Workspace, id: &str| ws.meta.of(RefKind::Item, id).map(|m| m.folder.clone()).unwrap_or_default();
        assert_eq!((folder(&ws, "bread"), folder(&ws, "cake"), folder(&ws, "rock")), ("Wild/Food".into(), "Wild/Food/Sweet".into(), "Wild".into()));
        assert_eq!(ws.timeline.done.len(), steps + 1, "one step");
        assert!(std::fs::read_to_string(dir.join("editor/meta.ron")).unwrap().contains("Wild/Food/Sweet"), "written at once");
        assert!(ws.meta_move_folder("Wild", "Wild/Food").is_err());
        ws.undo().unwrap();
        ws.history_frame(None);
        assert_eq!(folder(&ws, "cake"), "Village/Food/Sweet");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hidden_and_locked_things_are_kept_in_meta_and_leave_with_the_thing() {
        use rustpg_engine::entity::{EntityInstance, EntityKind};
        let dir = std::env::temp_dir().join(format!("rustpg-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.open_map("start");
        ws.history_frame(None);
        let doc = ws.doc.as_mut().unwrap();
        let (a, b) = (doc.map.alloc_uid(), doc.map.alloc_uid());
        doc.map.entities.push(EntityInstance::new(a, EntityKind::Prop, "barrel", 48.0, 48.0));
        doc.map.entities.push(EntityInstance::new(b, EntityKind::Prop, "barrel", 80.0, 48.0));
        doc.map.decor_defs.push("oak".into());
        doc.map.decor.push(rustpg_engine::decor::Decor { def: 0, x: 100, y: 100, flip: false, state: 0, layer: rustpg_engine::decor::DecorLayer::Sorted, angle: 0 });
        let oak = Selection::Scenery(doc.map.decor[0]);
        ws.history_frame(None);
        let steps = ws.timeline.done.len();
        // Hidden and locked: written at once into editor/meta.ron, no step of the history.
        assert_eq!(ws.set_view_marks("start", &[Selection::Entity(a), oak], false, true), 2);
        assert_eq!(ws.set_view_marks("start", &[Selection::Entity(b)], true, true), 1);
        ws.history_frame(None);
        assert_eq!(ws.timeline.done.len(), steps, "the creator's view is no step");
        let read = Meta::load(&dir);
        let m = read.of(RefKind::Map, "start").unwrap();
        assert_eq!((m.hidden.clone(), m.locked.clone()), (vec![format!("e{a}"), "s:oak".to_string()], vec![format!("e{b}")]));
        let map = &ws.doc.as_ref().unwrap().map;
        let hidden = ws.view_marks("start", false);
        assert!(hidden.has(map, &Selection::Entity(a)) && hidden.has(map, &oak) && !hidden.has(map, &Selection::Entity(b)));
        assert_eq!(hidden.slots(map).into_iter().collect::<Vec<_>>(), [0]);
        assert_eq!((hidden.count(map), ws.view_marks("start", true).count(map)), (2, 1));
        // An undone note doesn't bring back how the view was then.
        ws.meta_edit(RefKind::Item, "potion", |m| m.notes = "a note".into());
        ws.set_view_marks("start", &[oak], false, false);
        ws.history_frame(None);
        ws.undo();
        assert_eq!(ws.view_marks("start", false).entities.len(), 1);
        assert!(ws.view_marks("start", false).scenery.is_empty(), "shown again stays shown");
        // Deleted, a thing's marks go with it; *Show all* / *Unlock all* clear the rest.
        ws.delete_objects(&[Selection::Entity(a)]);
        assert!(ws.view_marks("start", false).is_empty());
        assert_eq!(ws.clear_view_marks("start", true), 1);
        assert!(Meta::load(&dir).of(RefKind::Map, "start").is_none(), "nothing left noted for the map");
        // The map's file knows nothing of it.
        ws.save_all().unwrap();
        let bytes = std::fs::read(ws.project.map_path("start")).unwrap();
        assert!(!bytes.windows(6).any(|w| w == b"hidden") && !bytes.windows(6).any(|w| w == b"locked"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_keeps_what_says_something_about_something_there() {
        let dir = std::env::temp_dir().join(format!("rustpg-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut meta = Meta::default();
        meta.save(&dir, |_| true).unwrap();
        assert!(!dir.join(FILE).exists(), "nothing noted: no file");
        meta.assets.insert("item:potion".into(), AssetMeta { favorite: true, ..Default::default() });
        meta.assets.insert("item:gone".into(), AssetMeta { notes: "was here".into(), ..Default::default() });
        meta.assets.insert("item:plain".into(), AssetMeta::default());
        meta.save(&dir, |key| key != "item:gone").unwrap();
        let read = Meta::load(&dir);
        assert_eq!(read.assets.keys().collect::<Vec<_>>(), ["item:potion"]);
        assert!(read.assets["item:potion"].favorite);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
