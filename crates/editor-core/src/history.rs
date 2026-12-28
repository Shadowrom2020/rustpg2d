//! Undo / redo for definitions and project settings (forms, the character builder, the agent
//! server's writes): whoever changed them calls [`Workspace::history_frame`] (the UI once per
//! frame), which compares them with the last look and turns a change into a step. A step keeps what differs on its other side, not a copy of
//! everything (a project's definitions are megabytes): the lists that changed, and of a list in
//! which one definition changed only that one. Typing into the same text field is one step. Renames rewrite maps and scripts on disk as well, so their steps
//! undo by renaming back instead of restoring a snapshot. Map edits keep their own history
//! (`doc.rs`); `timeline.rs` makes both one history that Ctrl+Z / Ctrl+Y take back in order.

use std::path::PathBuf;

use rustpg_engine::defs::Database;
use rustpg_engine::project::ProjectConfig;
use rustpg_engine::refactor::RefKind;

use crate::workspace::Workspace;

/// Steps kept (each holds what it changed).
const MAX_STEPS: usize = 100;
/// More typing into the same field within this many seconds belongs to the same step.
const MERGE_SECS: f64 = 1.5;

pub type State = Box<(Database, ProjectConfig)>;

/// The lists of a [`Database`], each with the bit a [`Part`] marks it with.
macro_rules! each_list {
    ($m:ident) => {
        $m!(textures, 0);
        $m!(items, 1);
        $m!(props, 2);
        $m!(characters, 3);
        $m!(sounds, 4);
        $m!(quests, 5);
        $m!(structures, 6);
        $m!(spells, 7);
        $m!(recipes, 8);
        $m!(achievements, 9);
        $m!(races, 10);
        $m!(models, 11);
        $m!(materials, 12);
        $m!(scatter, 13);
        $m!(fonts, 14);
        $m!(skins, 15);
        $m!(common_events, 16);
        $m!(backgrounds, 17);
        $m!(classes, 18);
        $m!(diseases, 19);
        $m!(cutscenes, 20);
        $m!(animations, 21);
        $m!(visual_scripts, 22);
        $m!(world_maps, 23);
        $m!(vehicles, 24);
        $m!(feats, 25);
        $m!(gods, 26);
        $m!(building_styles, 27);
    };
}
const LISTS: usize = 28;

/// Fails to compile when [`Database`] gains a list: add it to [`each_list`] then.
#[allow(dead_code)]
fn every_list_is_known(db: Database) {
    let Database { textures: _, items: _, props: _, characters: _, sounds: _, quests: _, structures: _, spells: _, recipes: _, achievements: _, races: _, models: _, materials: _, scatter: _, fonts: _, skins: _, common_events: _, backgrounds: _, classes: _, diseases: _, cutscenes: _, animations: _, visual_scripts: _, world_maps: _, vehicles: _, feats: _, gods: _, building_styles: _, index: _ } = db;
}

/// One side of a step: the lists that differ across it, as they are on this side, and the
/// project settings when they differ. A list in which a single definition differs holds only
/// that one. [`Part::swap`] exchanges it with the definitions, so the same part serves undo
/// and then redo.
#[derive(Default)]
struct Part {
    lists: Database,
    /// Bit k: list k is held.
    held: u32,
    /// List k holds one definition, the one at this position of the list.
    one: [Option<usize>; LISTS],
    config: Option<Box<ProjectConfig>>,
}

impl Part {
    /// What differs between `old` and the definitions now, as it is in `old`.
    fn diff(old: State, db: &Database, config: &ProjectConfig) -> Part {
        let mut part = Part::default();
        part.absorb(old, db, config);
        part
    }

    /// Adds what differs between `old` (the previous frame) and the definitions now and the
    /// part doesn't hold yet: more typing into a step's field can reach another definition.
    fn absorb(&mut self, old: State, db: &Database, config: &ProjectConfig) {
        let (mut old, old_config) = *old;
        macro_rules! take {
            ($f:ident, $k:expr) => {
                if old.$f != db.$f {
                    let bit = 1u32 << $k;
                    // Where they differ: one position of lists of the same length, else all of it.
                    let at = if old.$f.len() == db.$f.len() {
                        let mut differing = (0..old.$f.len()).filter(|&i| old.$f[i] != db.$f[i]);
                        match (differing.next(), differing.next()) {
                            (Some(i), None) => Some(i),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if self.held & bit == 0 {
                        self.held |= bit;
                        match at {
                            Some(i) => {
                                self.lists.$f = vec![old.$f.swap_remove(i)];
                                self.one[$k] = Some(i);
                            }
                            None => self.lists.$f = std::mem::take(&mut old.$f),
                        }
                    } else if let Some(i) = self.one[$k].filter(|i| at != Some(*i)) {
                        // Held as one definition, and now another one changed too: the whole
                        // list as it was before the step (the previous frame's, with the held
                        // definition back in its place).
                        let mut all = std::mem::take(&mut old.$f);
                        if let (Some(slot), Some(d)) = (all.get_mut(i), self.lists.$f.pop()) {
                            *slot = d;
                        }
                        self.lists.$f = all;
                        self.one[$k] = None;
                    }
                }
            };
        }
        each_list!(take);
        if self.config.is_none() && old_config != *config {
            self.config = Some(Box::new(old_config));
        }
    }

    /// Exchanges what the part holds with the definitions: they are on the step's other side
    /// now, and the part holds the side they were on.
    fn swap(&mut self, db: &mut Database, config: &mut ProjectConfig) {
        macro_rules! swap {
            ($f:ident, $k:expr) => {
                if self.held & (1u32 << $k) != 0 {
                    match self.one[$k] {
                        Some(i) => {
                            if let (Some(theirs), Some(mine)) = (db.$f.get_mut(i), self.lists.$f.first_mut()) {
                                std::mem::swap(theirs, mine);
                            }
                        }
                        None => std::mem::swap(&mut db.$f, &mut self.lists.$f),
                    }
                }
            };
        }
        each_list!(swap);
        if let Some(c) = &mut self.config {
            std::mem::swap(config, &mut **c);
        }
    }
}

/// What a step did besides changing definitions.
#[derive(Clone, Debug, PartialEq)]
pub enum Extra {
    /// An id (or map) renamed everywhere: undone by renaming back.
    Rename { kind: RefKind, old: String, new: String },
    /// A prop state renamed, placed props on the maps following: the definitions are restored
    /// and the maps renamed back.
    StateRename { prop: String, old: String, new: String },
    /// A flag, a variable or a text variable renamed everywhere (`names.rs`): undone by
    /// renaming back.
    Name { kind: crate::names::NameKind, old: String, new: String },
    /// Tags, folders, notes or favourites changed (`meta.rs`): what was noted on the step's
    /// other side (definitions that changed with it, a copy's, are restored too).
    Meta(Box<crate::meta::Meta>),
    /// A fix across the project (*Use another…*) wrote files at once: they are written back as
    /// they were on the step's other side, and the definitions saved as they are restored.
    Written(Box<Written>),
    /// Files a step copied into the project beside definitions it didn't save (a library asset's
    /// pictures and models, its script functions in `scripts/library.rhai`): taken away on undo
    /// (written back as they were), put back on redo; the definitions are restored as any step's.
    Copied(Box<Written>),
}

/// Files a step wrote at once, as they were on its other side (`None`: there was no file), and
/// the open maps it changed, as they were (and whether they waited to be saved).
#[derive(Clone, Debug, Default)]
pub struct Written {
    pub files: Vec<(PathBuf, Option<Vec<u8>>)>,
    pub docs: Vec<(String, Box<rustpg_engine::map::Map>, bool)>,
}

impl PartialEq for Written {
    fn eq(&self, other: &Written) -> bool {
        // (Maps have no equality of their own: which maps, then.)
        self.files == other.files && self.docs.iter().map(|d| &d.0).eq(other.docs.iter().map(|d| &d.0))
    }
}

struct Step {
    /// What the step changed, as it is on its other side (before it on the undo stack, after it
    /// on the redo stack). Nothing for a rename: that is undone by renaming back.
    part: Part,
    extra: Option<Extra>,
}

/// What a look at the definitions found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Nothing,
    Step,
    Merged,
}

#[derive(Default)]
pub struct DbHistory {
    /// The project these steps belong to.
    root: Option<PathBuf>,
    /// The definitions as the previous frame left them.
    last: Option<State>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The text field the latest step was typed into, and when.
    typing: Option<(u64, f64)>,
    /// A rename made since the last frame (recorded with the step it caused).
    pending: Option<Extra>,
    /// Undo / redo in progress: the renames they replay aren't new steps.
    replaying: bool,
}

impl DbHistory {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// `dbundo=undo/redo` for the editor script's `status`.
    pub fn status(&self) -> String {
        format!("{}/{}", self.undo.len(), self.redo.len())
    }

    /// What changes next is a step of its own, whatever has the keyboard (a finished change on
    /// a structure's map: it is no typing on in the field the step before was made in).
    pub(crate) fn no_merge(&mut self) {
        self.typing = None;
    }

    /// Forgets every step (another project, definitions reloaded from disk).
    pub fn clear(&mut self) {
        *self = DbHistory::default();
    }

    /// A rename just happened (called by the rename code; ignored while undo / redo replay one).
    pub fn record(&mut self, extra: Extra) {
        // (Several notes before the next look are one step: it keeps how things were first.)
        let more_notes = matches!((&self.pending, &extra), (Some(Extra::Meta(_)), Extra::Meta(_)));
        if !self.replaying && !more_notes {
            self.pending = Some(extra);
        }
    }

    /// Compares the definitions with the previous frame's and records a step when they changed.
    /// `focus`: the text field that has the keyboard now.
    /// What the look found: nothing, a new step, or more typing into the latest step.
    fn observe(&mut self, root: &PathBuf, db: &Database, config: &ProjectConfig, focus: Option<u64>, now: f64) -> Seen {
        if self.root.as_ref() != Some(root) {
            self.clear();
            self.root = Some(root.clone());
        }
        let Some(last) = &self.last else {
            self.last = Some(Box::new((db.clone(), config.clone())));
            return Seen::Nothing;
        };
        let changed = last.0 != *db || last.1 != *config;
        if !changed && self.pending.is_none() {
            return Seen::Nothing;
        }
        let extra = self.pending.take();
        // Typing on in the same field: the step that field's first change made covers it.
        let typing_on = focus.is_some() && self.typing.is_some_and(|(id, t)| Some(id) == focus && now - t < MERGE_SECS);
        let same_field = typing_on
            && match (&extra, self.undo.last().map(|s| &s.extra)) {
                (None, Some(None)) => true,
                // More typing into an asset's notes: the step keeps them as they were before.
                (Some(Extra::Meta(_)), Some(Some(Extra::Meta(_)))) => !changed,
                _ => false,
            };
        let before = self.last.take().expect("checked above");
        if same_field {
            if let Some(step) = self.undo.last_mut() {
                step.part.absorb(before, db, config);
            }
        } else {
            let part = if matches!(extra, Some(Extra::Rename { .. } | Extra::Name { .. })) { Part::default() } else { Part::diff(before, db, config) };
            self.undo.push(Step { part, extra });
            if self.undo.len() > MAX_STEPS {
                self.undo.remove(0);
            }
        }
        self.typing = focus.map(|f| (f, now));
        self.redo.clear();
        self.last = Some(Box::new((db.clone(), config.clone())));
        if same_field {
            Seen::Merged
        } else {
            Seen::Step
        }
    }

    /// After undo / redo: the current state is the new baseline.
    fn rebase(&mut self, db: &Database, config: &ProjectConfig) {
        self.last = Some(Box::new((db.clone(), config.clone())));
        self.typing = None;
        self.pending = None;
    }

    /// Lends out the copy of the definitions as the last look left them (right after
    /// [`Workspace::history_frame`]: as they are now), so the Database view needn't make its
    /// own every frame. [`DbHistory::give_back`] returns it.
    pub fn lend(&mut self) -> Option<State> {
        self.last.take()
    }

    /// Takes a lent copy back (unless the history made a new one meanwhile).
    pub fn give_back(&mut self, state: State) {
        if self.last.is_none() {
            self.last = Some(state);
        }
    }
}

impl Workspace {
    /// Records what changed in the definitions and project settings since the last call as an
    /// undo step, and notes new steps (theirs and the open maps') on the workspace's timeline. `focus`: the text field that has the keyboard (any number that stays the same
    /// for the same field): more typing into it within a moment stays one step.
    pub fn history_frame(&mut self, focus: Option<u64>) {
        if !self.project_open {
            return;
        }
        self.sync_structures();
        let root = self.project.root.clone();
        let seen = self.db_hist.observe(&root, &self.project.db, &self.project.config, focus, crate::now());
        if seen != Seen::Nothing || self.buildings.is_none() {
            self.sync_buildings();
        }
        if seen != Seen::Nothing {
            self.defs_dirty = self.defs_saved.0 != self.project.db || self.defs_saved.1 != self.project.config;
            self.stale = true;
            self.search_stale = true;
        }
        self.timeline_frame(seen == Seen::Step);
    }

    /// Undoes the latest definition change.
    pub fn db_undo(&mut self) {
        let Some(mut step) = self.db_hist.undo.pop() else { return };
        let label = self.db_replay(&mut step, true);
        self.db_hist.redo.push(step);
        self.db_restored(&format!("Undid {label}"));
    }

    /// Redoes the latest undone definition change.
    pub fn db_redo(&mut self) {
        let Some(mut step) = self.db_hist.redo.pop() else { return };
        let label = self.db_replay(&mut step, false);
        self.db_hist.undo.push(step);
        self.db_restored(&format!("Redid {label}"));
    }

    /// Applies a step in one direction (its part then holds the side the definitions were on:
    /// the step goes onto the other stack as it is); returns what it was, for the status line.
    fn db_replay(&mut self, step: &mut Step, undo: bool) -> String {
        self.db_hist.replaying = true;
        let assets_before = asset_defs(&self.project.db);
        if let Some(Extra::Meta(other)) = &mut step.extra {
            std::mem::swap(&mut self.meta, other);
            self.meta.keep_view_of(other);
        }
        let mut failed = Vec::new();
        if let Some(Extra::Written(was) | Extra::Copied(was)) = &mut step.extra {
            failed = self.swap_written(was);
        }
        let mut label = match &step.extra {
            Some(Extra::Meta(_)) => {
                self.restore_defs(&mut step.part);
                self.save_meta();
                "a change to tags, folders or notes".to_string()
            }
            // (The step wrote the definitions too: they are written as they are now again.)
            Some(Extra::Written(_)) => {
                self.restore_defs(&mut step.part);
                failed.extend(self.save_defs().err());
                "a change written across the project".to_string()
            }
            Some(Extra::Rename { kind, old, new }) => {
                let (from, to) = if undo { (new, old) } else { (old, new) };
                if let Err(e) = self.try_rename_id(*kind, from, to) {
                    self.set_status(format!("Couldn't rename back: {e}"));
                }
                format!("the rename '{old}' to '{new}'")
            }
            Some(Extra::Name { kind, old, new }) => {
                let (from, to) = if undo { (new, old) } else { (old, new) };
                if let Err(e) = self.rename_name_everywhere(*kind, from, to) {
                    self.set_status(format!("Couldn't rename back: {e}"));
                }
                format!("the rename of the {} '{old}' to '{new}'", kind.label())
            }
            Some(Extra::StateRename { prop, old, new }) => {
                self.restore_defs(&mut step.part);
                let (from, to) = if undo { (new, old) } else { (old, new) };
                self.rename_prop_state(prop, from, to);
                format!("the state rename '{old}' to '{new}' of '{prop}'")
            }
            None | Some(Extra::Copied(_)) => {
                self.restore_defs(&mut step.part);
                "a change to the definitions".to_string()
            }
        };
        // (A model's file of made clips written back, once the definitions say again whose it is.)
        if let Some(Extra::Written(was)) = &step.extra {
            self.read_models_again(&was.files.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
        }
        let assets_now = asset_defs(&self.project.db);
        if assets_now != assets_before {
            if assets_now.0 == assets_before.0 && assets_now.2 == assets_before.2 {
                // Only pictures: those that are new or different are read, the rest stays (a
                // built house comes and goes with its picture; reading everything takes seconds).
                if self.gpu != crate::Gpu::No {
                    for def in assets_now.1.iter().filter(|d| !assets_before.1.contains(d)) {
                        self.assets.load_sheet(&self.project, def);
                    }
                    self.assets.sheets.retain(|id, _| assets_now.1.iter().any(|d| d.id == *id));
                }
                self.stale = true;
            } else {
                self.reload_assets();
            }
        }
        self.db_hist.replaying = false;
        // (What did not work goes into the same message: the one that is seen.)
        if !failed.is_empty() {
            label = format!("{label}, but not all of it: {}", failed.join("; "));
        }
        label
    }

    fn restore_defs(&mut self, part: &mut Part) {
        part.swap(&mut self.project.db, &mut self.project.config);
        self.project.db.reindex();
    }

    /// After undo / redo: dirty flag, selection, references, status.
    fn db_restored(&mut self, msg: &str) {
        self.db_hist.rebase(&self.project.db, &self.project.config);
        self.defs_dirty = self.defs_saved.0 != self.project.db || self.defs_saved.1 != self.project.config;
        self.sync_buildings();
        self.sync_models();
        self.refresh_refs();
        self.set_status(msg);
    }
}

/// The definitions whose files the editor loads as images and sounds (materials: only their
/// textures; edges and the rest are read while drawing).
type AssetDefs = (Vec<(String, String)>, Vec<rustpg_engine::defs::TextureDef>, Vec<rustpg_engine::defs::SoundDef>);
fn asset_defs(db: &Database) -> AssetDefs {
    (db.materials.iter().map(|m| (m.id.clone(), [&m.texture, &m.second_texture, &m.detail, &m.wall_texture].map(|f| f.as_str()).join("\n"))).collect(), db.textures.clone(), db.sounds.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::ItemDef;

    fn db_with(name: &str) -> Database {
        Database { items: vec![ItemDef { id: "potion".into(), name: name.into(), ..Default::default() }], ..Default::default() }
    }

    #[test]
    fn changes_become_steps_and_typing_merges() {
        let (root, cfg) = (PathBuf::from("/p"), ProjectConfig::new("t"));
        let id = 1u64;
        let mut h = DbHistory::default();
        h.observe(&root, &db_with("Potion"), &cfg, None, 0.0);
        assert!(!h.can_undo(), "the first frame is the baseline");
        // Typing "Potion!" letter by letter into one field: one step.
        h.observe(&root, &db_with("Potion!"), &cfg, Some(id), 1.0);
        h.observe(&root, &db_with("Potion!!"), &cfg, Some(id), 1.5);
        assert_eq!(h.undo.len(), 1);
        assert_eq!(h.undo[0].part.lists.items[0].name, "Potion");
        // A pause, or another field (or none), starts a new step.
        h.observe(&root, &db_with("Potion!!!"), &cfg, Some(id), 5.0);
        h.observe(&root, &db_with("Elixir"), &cfg, None, 5.1);
        assert_eq!(h.undo.len(), 3);
        // Another project: the history is gone.
        h.observe(&PathBuf::from("/q"), &db_with("X"), &cfg, None, 6.0);
        assert!(!h.can_undo());
    }

    #[test]
    fn renames_are_their_own_steps() {
        let (root, cfg) = (PathBuf::from("/p"), ProjectConfig::new("t"));
        let id = 2u64;
        let mut h = DbHistory::default();
        h.observe(&root, &db_with("A"), &cfg, Some(id), 0.0);
        h.observe(&root, &db_with("AB"), &cfg, Some(id), 0.1);
        h.record(Extra::Rename { kind: RefKind::Item, old: "potion".into(), new: "elixir".into() });
        h.observe(&root, &db_with("AB"), &cfg, Some(id), 0.2);
        assert_eq!(h.undo.len(), 2, "never merged into the typing step, even without a visible change");
        assert!(matches!(h.undo[1].extra, Some(Extra::Rename { .. })));
        h.replaying = true;
        h.record(Extra::Rename { kind: RefKind::Item, old: "elixir".into(), new: "potion".into() });
        assert!(h.pending.is_none(), "renames replayed by undo aren't recorded");
    }

    fn item(id: &str, name: &str) -> ItemDef {
        ItemDef { id: id.into(), name: name.into(), ..Default::default() }
    }

    fn state(db: &Database, cfg: &ProjectConfig) -> State {
        Box::new((db.clone(), cfg.clone()))
    }

    #[test]
    fn a_step_holds_only_what_changed_and_swaps_both_ways() {
        let cfg = ProjectConfig::new("t");
        let before = Database { items: vec![item("a", "A"), item("b", "B"), item("c", "C")], quests: vec![Default::default()], ..Default::default() };
        // One definition changed: the step holds just it.
        let mut db = before.clone();
        db.items[1].name = "Bee".into();
        let after = db.clone();
        let mut part = Part::diff(state(&before, &cfg), &db, &cfg);
        assert_eq!((part.held, part.one[1], part.lists.items.len()), (1 << 1, Some(1), 1));
        assert!(part.lists.quests.is_empty() && part.config.is_none(), "untouched lists and settings aren't kept");
        let mut c = cfg.clone();
        part.swap(&mut db, &mut c);
        assert!(db == before, "undone");
        part.swap(&mut db, &mut c);
        assert!(db == after, "redone");
        // A definition added and the settings changed: the whole list and the settings.
        let mut db = before.clone();
        db.items.insert(0, item("new", "New"));
        let mut c = cfg.clone();
        c.name = "other".into();
        let (after, after_cfg) = (db.clone(), c.clone());
        let mut part = Part::diff(state(&before, &cfg), &db, &c);
        assert_eq!((part.one[1], part.lists.items.len()), (None, 3));
        part.swap(&mut db, &mut c);
        assert!(db == before && c == cfg);
        part.swap(&mut db, &mut c);
        assert!(db == after && c == after_cfg);
    }

    #[test]
    fn typing_on_that_reaches_another_definition_is_undone_too() {
        let cfg = ProjectConfig::new("t");
        let before = Database { items: vec![item("a", "A"), item("b", "B")], props: vec![Default::default()], ..Default::default() };
        let mut db = before.clone();
        db.items[0].name = "A!".into();
        let mut part = Part::diff(state(&before, &cfg), &db, &cfg);
        // The same step goes on: the same definition again, then another one and another list.
        let frame = db.clone();
        db.items[0].name = "A!!".into();
        part.absorb(state(&frame, &cfg), &db, &cfg);
        assert_eq!(part.one[1], Some(0));
        let frame = db.clone();
        db.items[1].name = "B!".into();
        db.props[0].name = "Crate".into();
        part.absorb(state(&frame, &cfg), &db, &cfg);
        assert_eq!((part.one[1], part.lists.items.len(), part.one[2]), (None, 2, Some(0)));
        let mut c = cfg.clone();
        part.swap(&mut db, &mut c);
        assert!(db == before, "everything the step changed is back");
    }
}
