//! Asset bundles and the shared asset library.
//!
//! A [`Bundle`] is a set of definitions (materials, textures, sounds, items, props,
//! characters) together with the image / sound files they need. Bundles are
//! - collected from a project with all their dependencies ([`Bundle::collect`]),
//! - stored as `.rpgpack` packages (a zip with `manifest.ron` and `files/…`),
//! - merged into a project or the library: identical assets are reused, clashing ids and
//!   file names get a numeric suffix and every reference inside the bundle follows.
//!
//! The library itself is an ordinary project folder (without maps) under
//! `~/.local/share/rustpg/library`, so it is loaded and saved like any project.
//!
//! Script functions travel with the assets that need them (a spell or skill with a *Script*
//! effect, triggers that run scripts): bundles carry whole functions by name, and merging
//! appends them to `scripts/library.rhai` of the target (functions it already has are kept).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use rustpg_engine::defs::*;
use rustpg_engine::imageio::Rgba;
use rustpg_engine::project::{Project, ProjectConfig, TILE_SIZE};
use rustpg_engine::refactor::{self, RefKind};
use rustpg_engine::script_refs::ScriptFn;

pub const PACK_EXT: &str = "rpgpack";
const PACK_VERSION: u32 = 1;

/// Kind and id of one asset.
pub type AssetRef = (RefKind, String);

/// Asset kinds in dependency order (things later in the list may refer to earlier ones).
pub const KINDS: [RefKind; 23] = [RefKind::Font, RefKind::Sound, RefKind::Disease, RefKind::Material, RefKind::Texture, RefKind::Animation, RefKind::Feat, RefKind::Model, RefKind::Item, RefKind::BuildingStyle, RefKind::Prop, RefKind::Scatter, RefKind::Character, RefKind::Structure, RefKind::Vehicle, RefKind::Spell, RefKind::Recipe, RefKind::Race, RefKind::Skin, RefKind::CommonEvent, RefKind::Background, RefKind::Class, RefKind::VisualScript];

pub fn kind_label(k: RefKind) -> &'static str {
    k.label()
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    name: String,
    tile_size: u32,
    #[serde(default)]
    textures: Vec<TextureDef>,
    #[serde(default)]
    sounds: Vec<SoundDef>,
    #[serde(default)]
    items: Vec<ItemDef>,
    #[serde(default)]
    props: Vec<PropDef>,
    #[serde(default)]
    characters: Vec<CharacterDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    structures: Vec<StructureDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spells: Vec<rustpg_engine::skills::SpellDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    recipes: Vec<rustpg_engine::crafting::RecipeDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    races: Vec<rustpg_engine::races::RaceDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    models: Vec<rustpg_engine::defs::ModelDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    materials: Vec<rustpg_engine::ground::MaterialDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scatter: Vec<rustpg_engine::decor::ScatterDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    building_styles: Vec<rustpg_engine::defs::BuildingStyleDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fonts: Vec<rustpg_engine::fonts::FontDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skins: Vec<rustpg_engine::skin::SkinDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    common_events: Vec<rustpg_engine::common_events::CommonEventDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    backgrounds: Vec<rustpg_engine::backgrounds::BackgroundDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    classes: Vec<rustpg_engine::classes::ClassDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    diseases: Vec<rustpg_engine::diseases::DiseaseDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    animations: Vec<rustpg_engine::animations::AnimationDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    visual_scripts: Vec<rustpg_engine::visual::VisualScript>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    vehicles: Vec<rustpg_engine::vehicles::VehicleDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    feats: Vec<rustpg_engine::feats::FeatDef>,
    /// Script functions by name (their whole source text).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    scripts: BTreeMap<String, String>,
    /// (0.39) The translations of the assets' texts ([`Bundle::lang`]); an older editor reads the
    /// package without them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    lang: Translations,
}

/// Translations of texts: language code → original text → its translation.
pub type Translations = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, Default)]
pub struct Bundle {
    pub name: String,
    /// Tile size the art was made for.
    pub tile_size: u32,
    pub db: Database,
    /// Files by project-relative path.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Script functions the assets need, by name (whole source text).
    pub scripts: BTreeMap<String, String>,
    /// (0.39) The translations of the assets' texts ([`rustpg_engine::lang::asset_texts`]) the store they
    /// came from has, by language (only texts translated there): merged into the target's
    /// `lang/<code>.ron` with the assets ([`Bundle::merge_lang`]).
    pub lang: Translations,
    /// Merged into a library: every language the bundle has is kept (a library has no languages
    /// of its own); into a project only the languages it has (`project.ron`'s `languages`, or a
    /// `lang/<code>.ron` file).
    pub every_language: bool,
}

/// What a merge did.
#[derive(Clone, Debug, Default)]
pub struct MergeReport {
    pub added: Vec<AssetRef>,
    /// Already present with identical content.
    pub existing: Vec<AssetRef>,
    /// (kind, id in the bundle, id it got).
    pub renamed: Vec<(RefKind, String, String)>,
    /// Files written.
    pub files: Vec<String>,
    /// Script functions appended to `scripts/library.rhai`.
    pub scripts_added: Vec<String>,
    /// Script functions the target already had with different code (its version was kept).
    pub scripts_kept: Vec<String>,
    /// Existing images replaced by a larger version that only adds frames / tiles (starter
    /// updates): (kind, id).
    pub upgraded: Vec<AssetRef>,
    /// Assets whose existing version was replaced ([`Bundle::replace_into`]).
    pub replaced: Vec<AssetRef>,
    /// Script functions whose existing code was replaced ([`Bundle::replace_into`]).
    pub scripts_replaced: Vec<String>,
    /// Already present with other content: the target's own version was kept ([`Bundle::add_missing`]).
    pub kept_own: Vec<AssetRef>,
    /// What the assets sent need and the target had already: its own versions were kept
    /// ([`Bundle::leave_theirs`]).
    pub kept_theirs: Vec<AssetRef>,
    /// The languages whose `lang/<code>.ron` got translations of the assets' texts.
    pub lang: Vec<String>,
}

impl MergeReport {
    pub fn summary(&self) -> String {
        let mut s = format!("{} added", self.added.len());
        if !self.added.is_empty() && self.added.len() <= 8 {
            // (Few: name them, so a report of one send says what arrived.)
            let list: Vec<&str> = self.added.iter().map(|a| a.1.as_str()).collect();
            s += &format!(" ({})", list.join(", "));
        }
        s += &format!(", {} already present", self.existing.len());
        if !self.renamed.is_empty() {
            let list: Vec<String> = self.renamed.iter().map(|(_, a, b)| format!("{a} → {b}")).collect();
            s += &format!(", renamed (id taken): {}", list.join(", "));
        }
        if !self.scripts_added.is_empty() {
            s += &format!(", script functions added to scripts/{LIBRARY_SCRIPT}: {}", self.scripts_added.join(", "));
        }
        if !self.upgraded.is_empty() {
            let list: Vec<&str> = self.upgraded.iter().map(|a| a.1.as_str()).collect();
            s += &format!(", images extended: {}", list.join(", "));
        }
        if !self.replaced.is_empty() {
            let list: Vec<&str> = self.replaced.iter().map(|a| a.1.as_str()).collect();
            s += &format!(", replaced: {}", list.join(", "));
        }
        if !self.scripts_replaced.is_empty() {
            s += &format!(", script functions replaced: {}", self.scripts_replaced.join(", "));
        }
        if !self.scripts_kept.is_empty() {
            s += &format!(", kept the existing (different) script functions {}", self.scripts_kept.join(", "));
        }
        // (Named when few, as the added are.)
        let few = |all: &[AssetRef]| {
            let list: Vec<&str> = all.iter().take(8).map(|a| a.1.as_str()).collect();
            format!("{}{}", list.join(", "), if all.len() > 8 { format!(" and {} more", all.len() - 8) } else { String::new() })
        };
        if !self.kept_own.is_empty() {
            s += &format!(", there with other content and kept as it was: {}", few(&self.kept_own));
        }
        if !self.kept_theirs.is_empty() {
            s += &format!(", what they need kept as it was there: {}", few(&self.kept_theirs));
        }
        if !self.lang.is_empty() {
            s += &format!(", their translations into {}", self.lang.join(", "));
        }
        s
    }
}

/// The languages of the files `lang/<code>.ron` in the store at `root`.
pub fn lang_files(root: &Path) -> Vec<String> {
    let mut codes: Vec<String> = std::fs::read_dir(root.join("lang")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".ron").map(str::to_string)).collect();
    codes.sort();
    codes
}

/// The languages a project at `root` has: those its `project.ron` offers and those it has a file
/// for.
fn project_languages(root: &Path) -> BTreeSet<String> {
    let mut codes: BTreeSet<String> = lang_files(root).into_iter().collect();
    if let Some(config) = std::fs::read_to_string(root.join("project.ron")).ok().and_then(|t| ron::from_str::<ProjectConfig>(&t).ok()) {
        codes.extend(config.languages.into_iter().filter(|c| *c != config.language));
    }
    codes
}

/// Do `a` and `b` have the same definition of `asset` (both missing counts as the same)?
pub fn same_def(a: &Database, b: &Database, asset: &AssetRef) -> bool {
    a.same(b, asset.0, &asset.1)
}

/// Puts `from`'s definition of `asset` into `to`: replaces the one with the same id in place,
/// or appends it.
fn put_def(to: &mut Database, from: &Database, asset: &AssetRef) {
    to.copy_from(from, asset.0, &asset.1);
}

pub fn exists(db: &Database, a: &AssetRef) -> bool {
    db.has(a.0, &a.1)
}

/// Assets `a` refers to directly (only kinds that live in a bundle).
pub fn deps(db: &Database, a: &AssetRef) -> Vec<AssetRef> {
    db.refs_of(a.0, &a.1).into_iter().filter(|r| r.0.is_def()).collect()
}

/// All assets in a database, in dependency order.
pub fn all_assets(db: &Database) -> Vec<AssetRef> {
    // (`KINDS` is the dependency order.)
    KINDS.iter().flat_map(|k| db.ids_of(*k).into_iter().map(move |id| (*k, id))).collect()
}

/// File (in `scripts/`) that receives script functions merged from bundles.
pub const LIBRARY_SCRIPT: &str = "library.rhai";

/// Script functions an asset calls itself: a skill's or spell's *Script* effect, those of what a class, a species, a feat or a
/// magic item lets its owner do, and the functions its triggers run (*Run script* actions, *Script* conditions, *Aim* / *Fly*).
pub fn script_roots(db: &Database, a: &AssetRef) -> Vec<String> {
    use rustpg_engine::events::{Action, Cond, Trigger};
    fn actions(acts: &[Action], out: &mut Vec<String>) {
        rustpg_engine::events::walk_actions(acts, &mut |a| match a {
            Action::RunScript { function } | Action::Aim { function } | Action::Fly { function, .. } | Action::Cutscene { function } => out.push(function.clone()),
            Action::If { conditions, .. } => out.extend(conditions.iter().filter_map(|c| match &c.cond {
                Cond::Script { function } => Some(function.clone()),
                _ => None,
            })),
            Action::Choice { shown_if, .. } => out.extend(shown_if.iter().flatten().filter_map(|c| match &c.cond {
                Cond::Script { function } => Some(function.clone()),
                _ => None,
            })),
            _ => {}
        });
    }
    let triggers = |ts: &[Trigger], out: &mut Vec<String>| {
        for t in ts {
            out.extend(t.conditions.iter().filter_map(|c| match &c.cond {
                Cond::Script { function } => Some(function.clone()),
                _ => None,
            }));
            actions(&t.actions, out);
        }
    };
    // (What a class, a species, a feat or a magic item lets its owner do.)
    let effects = |l: &[rustpg_engine::classes::FeatureEffect], out: &mut Vec<String>| {
        use rustpg_engine::classes::{ActEffect, FeatureEffect};
        out.extend(l.iter().filter_map(|e| if let FeatureEffect::Act { effect: ActEffect::Script { function }, .. } = e { Some(function.clone()) } else { None }));
    };
    let parts = |l: &[rustpg_engine::skills::SpellPart], out: &mut Vec<String>| {
        out.extend(l.iter().filter_map(|p| if let rustpg_engine::skills::SpellPart::Script { function } = p { Some(function.clone()) } else { None }));
    };
    let mut out = Vec::new();
    let id = a.1.as_str();
    match a.0 {
        RefKind::Class => db.class(id).iter().flat_map(|d| &d.features).for_each(|f| effects(&f.effects, &mut out)),
        RefKind::Race => db.race(id).iter().flat_map(|d| &d.traits).for_each(|t| effects(&t.effects, &mut out)),
        RefKind::Feat => db.feat(id).iter().for_each(|d| effects(&d.effects, &mut out)),
        RefKind::Spell => {
            if let Some(d) = db.spell(id) {
                out.extend(d.scripts().into_iter().map(str::to_string));
            }
        }
        RefKind::Item => {
            triggers(db.item(id).map_or(&[][..], |d| &d.on_use), &mut out);
            if let Some(m) = db.item(id).and_then(|d| d.magic.as_ref()) {
                effects(&m.effects, &mut out);
                parts(&m.use_parts, &mut out);
                m.mishaps.iter().for_each(|x| parts(&x.parts, &mut out));
            }
        }
        RefKind::Prop => triggers(db.prop(id).map_or(&[][..], |d| &d.triggers), &mut out),
        RefKind::Character => triggers(db.character(id).map_or(&[][..], |d| &d.triggers), &mut out),
        RefKind::CommonEvent => actions(db.common_event(id).map_or(&[][..], |d| &d.actions), &mut out),
        // (The text script functions its call nodes call; visual scripts are assets of their own.)
        RefKind::VisualScript => {
            if let Some(v) = db.visual_scripts.iter().find(|v| v.id == id) {
                for n in &v.nodes {
                    if let rustpg_engine::visual::NodeKind::Call { function, .. } = &n.kind {
                        if !rustpg_engine::script_api::API.iter().any(|f| f.name == function.as_str()) && !db.visual_scripts.iter().any(|w| &w.id == function) {
                            out.push(function.clone());
                        }
                    }
                }
            }
        }
        _ => {}
    }
    out.retain(|f| !f.is_empty());
    out.sort();
    out.dedup();
    out
}

/// The functions of every `*.rhai` file in `<root>/scripts` (files in name order).
pub fn read_scripts(root: &Path) -> Vec<ScriptFn> {
    // (Not the visual scripts' Rhai: they travel as visual scripts and are written where they land.)
    let generated = root.join(rustpg_engine::visual::FILE);
    rustpg_engine::project::script_files_in(&root.join("scripts")).iter().filter(|f| **f != generated).filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|src| rustpg_engine::script_refs::functions(&src)).collect()
}

/// Assets that script functions refer to by id (textures, sounds, items, skills, spells).
pub fn script_asset_refs<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<AssetRef> {
    let mut out: Vec<AssetRef> = texts
        .into_iter()
        .flat_map(rustpg_engine::script_refs::id_refs)
        .filter_map(|(a, k)| k.ref_kind().filter(|k| KINDS.contains(k)).map(|k| (k, a.value)))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Assets in `db` that refer to `a`.
pub fn dependents(db: &Database, a: &AssetRef) -> Vec<AssetRef> {
    all_assets(db).into_iter().filter(|b| deps(db, b).contains(a)).collect()
}

fn with_suffix(path: &str, n: u32) -> String {
    match path.rfind('.') {
        Some(dot) if !path[dot..].contains('/') => format!("{}_{n}{}", &path[..dot], &path[dot..]),
        _ => format!("{path}_{n}"),
    }
}

/// Paths inside a package must stay inside the project (the rule lives in `project.rs`).
pub use rustpg_engine::project::safe_rel;

impl Bundle {
    /// Collects `wanted` plus everything they depend on from a project-like store.
    pub fn collect(db: &Database, root: &Path, tile_size: u32, name: &str, wanted: &[AssetRef]) -> Result<Bundle> {
        let mut seen: BTreeSet<AssetRef> = BTreeSet::new();
        let mut stack: Vec<AssetRef> = wanted.to_vec();
        while let Some(a) = stack.pop() {
            if a.0 == RefKind::Map || seen.contains(&a) || !exists(db, &a) {
                continue;
            }
            stack.extend(deps(db, &a));
            seen.insert(a);
        }
        let has = |k: RefKind, id: &str| seen.contains(&(k, id.to_string()));
        let out = Database {
            textures: db.textures.iter().filter(|d| has(RefKind::Texture, &d.id)).cloned().collect(),
            sounds: db.sounds.iter().filter(|d| has(RefKind::Sound, &d.id)).cloned().collect(),
            items: db.items.iter().filter(|d| has(RefKind::Item, &d.id)).cloned().collect(),
            props: db.props.iter().filter(|d| has(RefKind::Prop, &d.id)).cloned().collect(),
            characters: db.characters.iter().filter(|d| has(RefKind::Character, &d.id)).cloned().collect(),
            structures: db.structures.iter().filter(|d| has(RefKind::Structure, &d.id)).cloned().collect(),
            spells: db.spells.iter().filter(|d| has(RefKind::Spell, &d.id)).cloned().collect(),
            recipes: db.recipes.iter().filter(|d| has(RefKind::Recipe, &d.id)).cloned().collect(),
            races: db.races.iter().filter(|d| has(RefKind::Race, &d.id)).cloned().collect(),
            models: db.models.iter().filter(|d| has(RefKind::Model, &d.id)).cloned().collect(),
            materials: db.materials.iter().filter(|d| has(RefKind::Material, &d.id)).cloned().collect(),
            scatter: db.scatter.iter().filter(|d| has(RefKind::Scatter, &d.id)).cloned().collect(),
            building_styles: db.building_styles.iter().filter(|d| has(RefKind::BuildingStyle, &d.id)).cloned().collect(),
            fonts: db.fonts.iter().filter(|d| has(RefKind::Font, &d.id)).cloned().collect(),
            skins: db.skins.iter().filter(|d| has(RefKind::Skin, &d.id)).cloned().collect(),
            common_events: db.common_events.iter().filter(|d| has(RefKind::CommonEvent, &d.id)).cloned().collect(),
            backgrounds: db.backgrounds.iter().filter(|d| has(RefKind::Background, &d.id)).cloned().collect(),
            classes: db.classes.iter().filter(|d| has(RefKind::Class, &d.id)).cloned().collect(),
            diseases: db.diseases.iter().filter(|d| has(RefKind::Disease, &d.id)).cloned().collect(),
            animations: db.animations.iter().filter(|d| has(RefKind::Animation, &d.id)).cloned().collect(),
            visual_scripts: db.visual_scripts.iter().filter(|d| has(RefKind::VisualScript, &d.id)).cloned().collect(),
            vehicles: db.vehicles.iter().filter(|d| has(RefKind::Vehicle, &d.id)).cloned().collect(),
            feats: db.feats.iter().filter(|d| has(RefKind::Feat, &d.id)).cloned().collect(),
            quests: Vec::new(),
            achievements: Vec::new(),
            ..Default::default()
        };
        let mut files = BTreeMap::new();
        for rel in asset_files(&out) {
            if rel.is_empty() || files.contains_key(&rel) {
                continue;
            }
            let bytes = std::fs::read(root.join(&rel)).with_context(|| format!("reading {rel}"))?;
            files.insert(rel, bytes);
        }
        let mut b = Bundle { name: name.to_string(), tile_size, db: out, files, ..Default::default() };
        b.take_lang(root);
        Ok(b)
    }

    /// The texts of the bundle's assets and script functions that translations hold
    /// ([`rustpg_engine::lang::asset_texts`]).
    pub fn texts(&self) -> BTreeSet<String> {
        rustpg_engine::lang::asset_texts(&self.db, self.scripts.values().map(String::as_str))
    }

    /// Takes the translations of its texts from the `lang/*.ron` files of the store at `root`.
    fn take_lang(&mut self, root: &Path) {
        self.lang.clear();
        let texts = self.texts();
        for code in lang_files(root) {
            let Some(file) = rustpg_engine::lang::load_file(root, &code) else { continue };
            let have: BTreeMap<String, String> = file.texts.into_iter().filter(|(k, v)| !v.is_empty() && texts.contains(k)).collect();
            if !have.is_empty() {
                self.lang.insert(code, have);
            }
        }
    }

    /// Leaves out the translations of texts the bundle no longer has.
    pub(crate) fn prune_lang(&mut self) {
        let texts = self.texts();
        for t in self.lang.values_mut() {
            t.retain(|k, v| !v.is_empty() && texts.contains(k));
        }
        self.lang.retain(|_, t| !t.is_empty());
    }

    /// Writes the bundle's translations into the `lang/<code>.ron` files of the store at `root`:
    /// every language it has ([`Bundle::every_language`]: a library), else only those the project
    /// there has. A translation the file holds already stays, unless `overwrite` (the store's
    /// version of the assets is replaced: the library a project sends them back to, an update).
    /// Returns the languages whose files changed.
    pub fn merge_lang(&self, root: &Path, overwrite: bool) -> Result<Vec<String>> {
        let wanted = (!self.every_language).then(|| project_languages(root));
        let mut written = Vec::new();
        for (code, texts) in &self.lang {
            if wanted.as_ref().is_some_and(|w| !w.contains(code)) || code.is_empty() || !safe_rel(code) || code.contains('/') {
                continue;
            }
            let path = root.join("lang").join(format!("{code}.ron"));
            let mut file = match rustpg_engine::lang::load_file(root, code) {
                Some(f) => f,
                // (A file that can't be read is left alone: nothing typed in it is lost.)
                None if path.exists() => {
                    rustpg_engine::say!(Library, "{} can't be read: the translations into {code} are left out", path.display());
                    continue;
                }
                None => rustpg_engine::lang::LangFile::default(),
            };
            if file.name.is_empty() {
                file.name = rustpg_engine::lang::language_name(code);
            }
            let mut changed = false;
            for (k, v) in texts {
                let have = file.texts.entry(k.clone()).or_default();
                if (have.is_empty() || overwrite) && have != v {
                    *have = v.clone();
                    changed = true;
                }
            }
            if changed {
                rustpg_engine::project::write_ron(&path, &file)?;
                written.push(code.clone());
            }
        }
        Ok(written)
    }

    /// Like [`collect`](Self::collect), plus the script functions `fns` and the assets they
    /// refer to by id (e.g. the sprite sheets a spell's script flies and explodes).
    pub fn collect_with_scripts(db: &Database, root: &Path, tile_size: u32, name: &str, wanted: &[AssetRef], fns: &[ScriptFn]) -> Result<Bundle> {
        let mut all = wanted.to_vec();
        all.extend(script_asset_refs(fns.iter().map(|f| f.text.as_str())));
        let mut b = Self::collect(db, root, tile_size, name, &all)?;
        b.scripts = fns.iter().map(|f| (f.name.clone(), f.text.clone())).collect();
        // (The script functions' texts too.)
        b.take_lang(root);
        Ok(b)
    }

    /// Collects `wanted` from a store whose scripts are already curated (the library), with
    /// every script function the collected assets need.
    pub fn collect_with_needed_scripts(db: &Database, root: &Path, tile_size: u32, name: &str, wanted: &[AssetRef]) -> Result<Bundle> {
        Self::collect_for_library(db, root, tile_size, name, wanted, false)
    }

    /// Like [`collect_with_needed_scripts`](Self::collect_with_needed_scripts); with
    /// `drop_script_triggers`, the triggers of items, props and characters that run script
    /// functions are left out first (a game's story scripts stay with the game, as in the
    /// editor's starter library), so only the functions of skills, spells and the remaining
    /// triggers travel.
    pub fn collect_for_library(db: &Database, root: &Path, tile_size: u32, name: &str, wanted: &[AssetRef], drop_script_triggers: bool) -> Result<Bundle> {
        let fns = read_scripts(root);
        let collect_wanted = |wanted: &[AssetRef], fns: &[ScriptFn]| -> Result<Bundle> {
            let mut b = Self::collect_with_scripts(db, root, tile_size, name, wanted, fns)?;
            if drop_script_triggers {
                b.drop_script_triggers();
            }
            Ok(b)
        };
        let collect = |fns: &[ScriptFn]| collect_wanted(wanted, fns);
        let mut b = collect(&[])?;
        let mut wanted = wanted.to_vec();
        // Functions bring assets, whose own scripts may need more functions: repeat until stable.
        loop {
            let roots: Vec<String> = all_assets(&b.db).iter().flat_map(|a| script_roots(&b.db, a)).collect();
            // A visual script a trigger runs comes along as an asset.
            for r in &roots {
                if db.visual_scripts.iter().any(|v| &v.id == r) && !wanted.iter().any(|w| w.0 == RefKind::VisualScript && &w.1 == r) {
                    wanted.push((RefKind::VisualScript, r.clone()));
                }
            }
            let needed = rustpg_engine::script_refs::needed_functions(&fns, &roots);
            let chosen: Vec<ScriptFn> = fns.iter().filter(|f| needed.contains(&f.name)).cloned().collect();
            let next = collect_wanted(&wanted, &chosen)?;
            let done = all_assets(&next.db).len() == all_assets(&b.db).len() && next.scripts.len() == b.scripts.len();
            b = next;
            if done {
                return Ok(b);
            }
        }
    }

    /// Removes the triggers of items (on use), props and characters that run a script function.
    pub fn drop_script_triggers(&mut self) {
        let scripted = |t: &rustpg_engine::events::Trigger| t.actions.iter().any(|a| matches!(a, rustpg_engine::events::Action::RunScript { .. }));
        for d in &mut self.db.items {
            d.on_use.retain(|t| !scripted(t));
        }
        for d in &mut self.db.props {
            d.triggers.retain(|t| !scripted(t));
        }
        for d in &mut self.db.characters {
            d.triggers.retain(|t| !scripted(t));
        }
        self.prune_lang();
    }

    /// Leaves out the assets `target` has already, except those `named` (what was asked for):
    /// the target keeps its own versions of what they need, and the files and script functions
    /// only those needed go too (new dependencies stay in). Returns what was left out.
    pub fn leave_theirs(&mut self, target: &Database, named: &[AssetRef]) -> Vec<AssetRef> {
        let theirs: Vec<AssetRef> = all_assets(&self.db).into_iter().filter(|a| !named.contains(a) && exists(target, a)).collect();
        if theirs.is_empty() {
            return theirs;
        }
        let files_before = files_of(&self.db);
        for a in &theirs {
            self.db.remove_def(a.0, &a.1);
        }
        let files_after = files_of(&self.db);
        self.files.retain(|rel, _| files_after.contains(rel) || !files_before.contains(rel));
        let fns: Vec<ScriptFn> = self.scripts.values().flat_map(|t| rustpg_engine::script_refs::functions(t)).collect();
        let roots: Vec<String> = all_assets(&self.db).iter().flat_map(|a| script_roots(&self.db, a)).collect();
        let needed = rustpg_engine::script_refs::needed_functions(&fns, &roots);
        self.scripts.retain(|name, _| needed.contains(name));
        self.prune_lang();
        theirs
    }

    pub fn is_empty(&self) -> bool {
        all_assets(&self.db).is_empty() && self.scripts.is_empty()
    }

    /// The definitions and script functions as the text of a package's `manifest.ron` (the
    /// files go beside it).
    pub fn manifest_text(&self) -> Result<String> {
        let m = Manifest {
            version: PACK_VERSION,
            name: self.name.clone(),
            tile_size: self.tile_size,
            textures: self.db.textures.clone(),
            sounds: self.db.sounds.clone(),
            items: self.db.items.clone(),
            props: self.db.props.clone(),
            characters: self.db.characters.clone(),
            structures: self.db.structures.clone(),
            spells: self.db.spells.clone(),
            recipes: self.db.recipes.clone(),
            races: self.db.races.clone(),
            models: self.db.models.clone(),
            materials: self.db.materials.clone(),
            scatter: self.db.scatter.clone(),
            building_styles: self.db.building_styles.clone(),
            fonts: self.db.fonts.clone(),
            skins: self.db.skins.clone(),
            common_events: self.db.common_events.clone(),
            backgrounds: self.db.backgrounds.clone(),
            classes: self.db.classes.clone(),
            diseases: self.db.diseases.clone(),
            animations: self.db.animations.clone(),
            visual_scripts: self.db.visual_scripts.clone(),
            vehicles: self.db.vehicles.clone(),
            feats: self.db.feats.clone(),
            scripts: self.scripts.clone(),
            lang: self.lang.clone(),
        };
        rustpg_engine::project::ron_text(&m)
    }

    /// The bundle of a package's `manifest.ron` text and its files (by project-relative path).
    pub fn from_manifest(manifest: &str, files: BTreeMap<String, Vec<u8>>) -> Result<Bundle> {
        let m: Manifest = ron::from_str(manifest).context("parsing manifest.ron")?;
        if m.version > PACK_VERSION {
            bail!("package version {} is newer than this editor supports ({PACK_VERSION})", m.version);
        }
        let db = Database { textures: m.textures, sounds: m.sounds, items: m.items, props: m.props, quests: Vec::new(), characters: m.characters, structures: m.structures, spells: m.spells, recipes: m.recipes, achievements: Vec::new(), races: m.races, models: m.models, materials: m.materials, scatter: m.scatter, building_styles: m.building_styles, fonts: m.fonts, skins: m.skins, common_events: m.common_events, backgrounds: m.backgrounds, classes: m.classes, diseases: m.diseases, animations: m.animations, visual_scripts: m.visual_scripts, vehicles: m.vehicles, feats: m.feats, ..Default::default() };
        let mut b = Bundle { name: m.name, tile_size: TILE_SIZE, db, files, scripts: m.scripts, lang: m.lang, every_language: false };
        b.prune_lang();
        for rel in asset_files(&b.db) {
            if !rel.is_empty() && !b.files.contains_key(&rel) {
                bail!("package is missing {rel}");
            }
        }
        Ok(b)
    }

    /// Reads the files of a library folder (`project.ron`, `defs/*.ron`, `scripts/*.rhai` and
    /// the art / sounds the definitions name), e.g. the starter library embedded in the editor.
    /// Paths are relative to the folder with `/`; quests and achievements are left out, as in
    /// packages.
    pub fn from_files(files: &[(&str, &[u8])]) -> Result<Bundle> {
        let text = |rel: &str| -> Result<Option<String>> {
            files.iter().find(|(p, _)| *p == rel).map(|(_, b)| String::from_utf8(b.to_vec()).with_context(|| format!("{rel} is not UTF-8"))).transpose()
        };
        let config: ProjectConfig = ron::from_str(&text("project.ron")?.context("the library has no project.ron")?).context("parsing project.ron")?;
        let mut db = rustpg_engine::project::parse_defs(|n| text(&format!("defs/{n}.ron")))?;
        db.quests.clear();
        db.achievements.clear();
        let wanted: BTreeSet<String> = files_of(&db).into_iter().collect();
        let mut out = BTreeMap::new();
        for (rel, bytes) in files {
            if wanted.contains(*rel) {
                if !safe_rel(rel) {
                    bail!("unsafe path in the library: {rel}");
                }
                out.insert(rel.to_string(), bytes.to_vec());
            }
        }
        if let Some(rel) = wanted.iter().find(|r| !r.is_empty() && !out.contains_key(*r)) {
            bail!("the library is missing {rel}");
        }
        let mut scripts = BTreeMap::new();
        let mut rhai: Vec<&(&str, &[u8])> = files.iter().filter(|(p, _)| p.starts_with("scripts/") && p.ends_with(".rhai")).collect();
        rhai.sort_by_key(|(p, _)| *p);
        for (rel, _) in rhai {
            for f in rustpg_engine::script_refs::functions(&text(rel)?.unwrap_or_default()) {
                scripts.entry(f.name).or_insert(f.text);
            }
        }
        let mut b = Bundle { name: config.name, tile_size: TILE_SIZE, db, files: out, scripts, ..Default::default() };
        // The translations of its texts (`lang/<code>.ron`).
        for (rel, bytes) in files {
            let Some(code) = rel.strip_prefix("lang/").and_then(|r| r.strip_suffix(".ron")).filter(|c| !c.contains('/')) else { continue };
            let file: rustpg_engine::lang::LangFile = ron::from_str(std::str::from_utf8(bytes).with_context(|| format!("{rel} is not UTF-8"))?).with_context(|| format!("parsing {rel}"))?;
            b.lang.insert(code.to_string(), file.texts);
        }
        b.prune_lang();
        Ok(b)
    }

    /// The bundle as the files of a library folder (the reverse of [`from_files`](Self::from_files)).
    pub fn to_files(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let mut config = ProjectConfig::new(&self.name);
        config.tile_size = self.tile_size;
        let mut out = vec![("project.ron".to_string(), rustpg_engine::project::ron_text(&config)?.into_bytes())];
        let db = &self.db;
        let defs: [(&str, String); 23] = [
            ("textures", rustpg_engine::project::ron_text(&db.textures)?),
            ("items", rustpg_engine::project::ron_text(&db.items)?),
            ("props", rustpg_engine::project::ron_text(&db.props)?),
            ("characters", rustpg_engine::project::ron_text(&db.characters)?),
            ("sounds", rustpg_engine::project::ron_text(&db.sounds)?),
            ("structures", rustpg_engine::project::ron_text(&db.structures)?),
            ("spells", rustpg_engine::project::ron_text(&db.spells)?),
            ("recipes", rustpg_engine::project::ron_text(&db.recipes)?),
            ("races", rustpg_engine::project::ron_text(&db.races)?),
            ("models", rustpg_engine::project::ron_text(&db.models)?),
            ("materials", rustpg_engine::project::ron_text(&db.materials)?),
            ("scatter", rustpg_engine::project::ron_text(&db.scatter)?),
            ("building_styles", rustpg_engine::project::ron_text(&db.building_styles)?),
            ("fonts", rustpg_engine::project::ron_text(&db.fonts)?),
            ("skins", rustpg_engine::project::ron_text(&db.skins)?),
            ("common_events", rustpg_engine::project::ron_text(&db.common_events)?),
            ("backgrounds", rustpg_engine::project::ron_text(&db.backgrounds)?),
            ("classes", rustpg_engine::project::ron_text(&db.classes)?),
            ("diseases", rustpg_engine::project::ron_text(&db.diseases)?),
            ("animations", rustpg_engine::project::ron_text(&db.animations)?),
            ("visual_scripts", rustpg_engine::project::ron_text(&db.visual_scripts)?),
            ("vehicles", rustpg_engine::project::ron_text(&db.vehicles)?),
            ("feats", rustpg_engine::project::ron_text(&db.feats)?),
        ];
        out.extend(defs.into_iter().map(|(n, t)| (format!("defs/{n}.ron"), t.into_bytes())));
        if !self.scripts.is_empty() {
            let mut src = LIBRARY_SCRIPT_HEADER.to_string();
            for text in self.scripts.values() {
                src += &format!("\n{}\n", text.trim_end());
            }
            out.push((format!("scripts/{LIBRARY_SCRIPT}"), src.into_bytes()));
        }
        for (code, texts) in &self.lang {
            let file = rustpg_engine::lang::LangFile { name: rustpg_engine::lang::language_name(code), texts: texts.clone(), ..Default::default() };
            out.push((format!("lang/{code}.ron"), rustpg_engine::project::ron_text(&file)?.into_bytes()));
        }
        out.extend(self.files.iter().map(|(p, b)| (p.clone(), b.clone())));
        out.sort();
        Ok(out)
    }

    /// Renames an asset inside the bundle (its definition and every reference to it).
    fn rename(&mut self, kind: RefKind, old: &str, new: &str) {
        self.db.rename(kind, old, new);
        let mut cfg = ProjectConfig::new("");
        refactor::rename_in_db(&mut self.db, &mut cfg, kind, old, new);
        // Ids passed to API calls in the bundle's script functions follow too.
        for text in self.scripts.values_mut() {
            *text = rustpg_engine::script_refs::rename_in_script(text, kind, old, new).0;
        }
    }

    /// Is the bundle's version of `a` identical to the one in `db`?
    fn same_as(&self, db: &Database, a: &AssetRef) -> bool {
        same_def(db, &self.db, a)
    }

    /// Adds only the assets whose ids `db` doesn't have yet (existing assets, possibly edited
    /// by the user, are left alone; new assets referring to them use the existing ones).
    pub fn add_missing(mut self, db: &mut Database, root: &Path) -> Result<MergeReport> {
        // Images the newer set only extends (more frames or tiles, the existing part unchanged)
        // are upgraded: its new assets may use the added frames (e.g. spell icons on "items").
        // Images the user changed differ in the existing part and stay as they are.
        let mut upgraded = Vec::new();
        let pairs = self.db.textures.iter().filter_map(|n| {
            let o = db.texture(&n.id)?;
            ((o.frame_w, o.frame_h) == (n.frame_w, n.frame_h)).then(|| ((RefKind::Texture, n.id.clone()), o.image.clone(), n.image.clone()))
        });
        let pairs: Vec<_> = pairs.collect();
        for (a, old_rel, new_rel) in pairs {
            let (Some(new_bytes), true) = (self.files.get(&new_rel), safe_rel(&old_rel)) else { continue };
            let path = root.join(&old_rel);
            let Ok(old_bytes) = std::fs::read(&path) else { continue };
            if extends(&old_bytes, new_bytes) {
                rustpg_engine::sys::write(&path, new_bytes).with_context(|| format!("writing {old_rel}"))?;
                rustpg_engine::sys::file_changed(&path);
                upgraded.push(a);
            }
        }
        // Low props (added in 0.14.0): a prop gets the flag when it is otherwise the same as
        // the newer set's.
        for n in self.db.props.iter().filter(|n| n.low) {
            if let Some(o) = db.props.iter_mut().find(|o| o.id == n.id && !o.low) {
                if (PropDef { low: true, ..o.clone() }) == *n {
                    o.low = true;
                    upgraded.push((RefKind::Prop, n.id.clone()));
                }
            }
        }
        // Files the target's own assets use but lacks (0.18.0 left items' 3D models out of
        // libraries): written from the set when it has them; nothing on disk is replaced.
        let mut restored = Vec::new();
        for rel in asset_files(db) {
            let p = root.join(&rel);
            let Some(bytes) = self.files.get(&rel).filter(|_| safe_rel(&rel) && !p.exists()) else { continue };
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir)?;
            }
            rustpg_engine::sys::write(&p, bytes).with_context(|| format!("writing {rel}"))?;
            rustpg_engine::sys::file_changed(&p);
            restored.push(rel);
        }
        // What is there already stays as it is, and is told: the same as here, or not.
        let same_files = |a: &AssetRef| crate::starter_update::own_files(&self.db, a).iter().all(|f| self.files.get(f).is_none_or(|b| std::fs::read(root.join(f)).is_ok_and(|old| old == *b)));
        let (mut existing, mut kept_own) = (Vec::new(), Vec::new());
        for a in all_assets(&self.db).into_iter().filter(|a| exists(db, a) && !upgraded.contains(a)) {
            if self.same_as(db, &a) && same_files(&a) { existing.push(a) } else { kept_own.push(a) }
        }
        // (Every kind, by `all_assets`: none is named here, so none can be forgotten.)
        for a in all_assets(&self.db).into_iter().filter(|a| exists(db, a)) {
            self.db.remove_def(a.0, &a.1);
        }
        let used = files_of(&self.db);
        self.files.retain(|rel, _| used.contains(rel));
        self.prune_lang();
        let mut report = self.merge_into(db, root)?;
        report.existing = existing;
        report.kept_own = kept_own;
        report.upgraded = upgraded;
        report.files.extend(restored);
        Ok(report)
    }

    /// Adds the bundle to a store at `root`, replacing the store's version of every asset it
    /// has (definition in place, files at the bundle's paths, script functions of the same name
    /// in `scripts/library.rhai`): how updated assets go back to the library they belong to,
    /// e.g. the example project's into the editor's starter library. Files are written right
    /// away; the caller saves the definitions.
    pub fn replace_into(self, db: &mut Database, root: &Path) -> Result<MergeReport> {
        let mut report = MergeReport::default();
        for (rel, bytes) in &self.files {
            if !safe_rel(rel) {
                bail!("unsafe path: {rel}");
            }
            let p = root.join(rel);
            if std::fs::read(&p).ok().as_deref() != Some(bytes.as_slice()) {
                if let Some(dir) = p.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                rustpg_engine::sys::write(&p, bytes).with_context(|| format!("writing {rel}"))?;
                rustpg_engine::sys::file_changed(&p);
                report.files.push(rel.clone());
            }
        }
        // (An asset with a file of its own written here counts as replaced. Only the main file
        // of a model, as before: its clips are its own business.)
        let file_changed = |a: &AssetRef, written: &[String]| match a.0 {
            RefKind::Model => self.db.model(&a.1).is_some_and(|d| written.contains(&d.file)),
            _ => crate::starter_update::own_files(&self.db, a).iter().any(|f| written.contains(f)),
        };
        for a in all_assets(&self.db) {
            if !exists(db, &a) {
                report.added.push(a.clone());
            } else if same_def(db, &self.db, &a) && !file_changed(&a, &report.files) {
                report.existing.push(a);
                continue;
            } else {
                report.replaced.push(a.clone());
            }
            put_def(db, &self.db, &a);
        }
        if !self.scripts.is_empty() {
            let path = root.join("scripts").join(LIBRARY_SCRIPT);
            let old = std::fs::read_to_string(&path).ok();
            let mut src = old.clone().unwrap_or_else(|| LIBRARY_SCRIPT_HEADER.to_string());
            let here = rustpg_engine::script_refs::functions(&src);
            let elsewhere: BTreeSet<String> = read_scripts(root).into_iter().map(|f| f.name).filter(|n| !here.iter().any(|h| h.name == *n)).collect();
            for (name, text) in &self.scripts {
                match here.iter().find(|f| f.name == *name) {
                    Some(f) if f.text.trim() == text.trim() => {}
                    Some(f) => {
                        src = src.replacen(f.text.trim_end(), text.trim_end(), 1);
                        report.scripts_replaced.push(name.clone());
                    }
                    // Defined in another script file of the store: that one stays.
                    None if elsewhere.contains(name) => report.scripts_kept.push(name.clone()),
                    None => {
                        src += &format!("\n{}\n", text.trim_end());
                        report.scripts_added.push(name.clone());
                    }
                }
            }
            if old.as_deref() != Some(src.as_str()) {
                std::fs::create_dir_all(path.parent().unwrap())?;
                rustpg_engine::sys::write(&path, src.as_bytes()).with_context(|| format!("writing {}", path.display()))?;
            }
        }
        report.lang = self.merge_lang(root, true)?;
        Ok(report)
    }

    /// Adds the bundle to a project (or the library) at `root`. Files are written right away;
    /// the caller saves the definitions.
    pub fn merge_into(mut self, db: &mut Database, root: &Path) -> Result<MergeReport> {
        let mut report = MergeReport::default();
        // 1. Files: reuse identical files, never overwrite different ones.
        let mut moved: BTreeMap<String, String> = BTreeMap::new();
        for (rel, bytes) in &self.files {
            if !safe_rel(rel) {
                bail!("unsafe path: {rel}");
            }
            let mut target = rel.clone();
            let mut n = 2;
            loop {
                let p = root.join(&target);
                if !p.exists() {
                    if let Some(dir) = p.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    rustpg_engine::sys::write(&p, bytes).with_context(|| format!("writing {target}"))?;
                    rustpg_engine::sys::file_changed(&p);
                    report.files.push(target.clone());
                    break;
                }
                if std::fs::read(&p)? == *bytes {
                    break;
                }
                target = with_suffix(rel, n);
                n += 1;
            }
            if target != *rel {
                moved.insert(rel.clone(), target);
            }
        }
        let fix = |p: &mut String| {
            if let Some(n) = moved.get(p) {
                *p = n.clone();
            }
        };
        self.db.textures.iter_mut().for_each(|d| fix(&mut d.image));
        self.db.sounds.iter_mut().for_each(|d| fix(&mut d.file));
        self.db.fonts.iter_mut().for_each(|d| [&mut d.file, &mut d.license].into_iter().for_each(&fix));
        self.db.materials.iter_mut().for_each(|d| d.files_mut().into_iter().for_each(&fix));
        self.db.models.iter_mut().for_each(|d| d.files_mut().for_each(&fix));
        rustpg_engine::icons::for_each_mut(&mut self.db, &mut |f| fix(f));

        // 2. Ids: an id that exists with different content is renamed (and the rename is
        // followed by the bundle's references). Repeat until stable, since a rename can make
        // dependents differ too.
        let mut renamed_to: BTreeSet<AssetRef> = BTreeSet::new();
        loop {
            let mut changed = false;
            for a in all_assets(&self.db) {
                if renamed_to.contains(&a) || !exists(db, &a) || self.same_as(db, &a) {
                    continue;
                }
                let mut n = 2;
                let new = loop {
                    let cand = format!("{}_{n}", a.1);
                    let r = (a.0, cand.clone());
                    if !exists(db, &r) && !exists(&self.db, &r) {
                        break cand;
                    }
                    n += 1;
                };
                self.rename(a.0, &a.1, &new);
                report.renamed.push((a.0, a.1.clone(), new.clone()));
                renamed_to.insert((a.0, new));
                changed = true;
            }
            if !changed {
                break;
            }
        }

        // 3. Add what is new.
        for a in all_assets(&self.db) {
            if exists(db, &a) {
                report.existing.push(a);
                continue;
            }
            db.copy_from(&self.db, a.0, &a.1);
            report.added.push(a);
        }

        // 4. Script functions: append new ones to scripts/library.rhai; a function the target
        // already has stays as it is (the user may have changed it).
        if !self.scripts.is_empty() {
            let have: BTreeMap<String, String> = read_scripts(root).into_iter().map(|f| (f.name, f.text)).collect();
            let mut add = String::new();
            for (name, text) in &self.scripts {
                match have.get(name) {
                    Some(t) if t.trim() == text.trim() => {}
                    Some(_) => report.scripts_kept.push(name.clone()),
                    None => {
                        add += &format!("\n{}\n", text.trim_end());
                        report.scripts_added.push(name.clone());
                    }
                }
            }
            if !add.is_empty() {
                let path = root.join("scripts").join(LIBRARY_SCRIPT);
                let mut src = std::fs::read_to_string(&path).unwrap_or_else(|_| LIBRARY_SCRIPT_HEADER.to_string());
                src += &add;
                std::fs::create_dir_all(path.parent().unwrap())?;
                rustpg_engine::sys::write(&path, src.as_bytes()).with_context(|| format!("writing {}", path.display()))?;
            }
        }
        // 5. Translations of the texts: only where the target has none yet.
        report.lang = self.merge_lang(root, false)?;
        Ok(report)
    }
}

const LIBRARY_SCRIPT_HEADER: &str = "// Script functions that came with assets from the asset library or asset packages\n// (spells, triggers). Edit them like any other script.\n";

/// Removes assets from a project-like store and deletes files nothing refers to anymore.
/// Refuses (with the list of users) if other remaining assets depend on them.
pub fn remove_assets(project: &mut Project, assets: &[AssetRef]) -> Result<()> {
    let gone: BTreeSet<&AssetRef> = assets.iter().collect();
    for a in assets {
        let users: Vec<String> = dependents(&project.db, a).into_iter().filter(|u| !gone.contains(u)).map(|u| u.1).collect();
        if !users.is_empty() {
            bail!("{} '{}' is used by: {}", kind_label(a.0), a.1, users.join(", "));
        }
    }
    let files_before: BTreeSet<String> = files_of(&project.db);
    let db = &mut project.db;
    let keep = |k: RefKind, id: &str| !gone.contains(&(k, id.to_string()));
    db.textures.retain(|d| keep(RefKind::Texture, &d.id));
    db.sounds.retain(|d| keep(RefKind::Sound, &d.id));
    db.items.retain(|d| keep(RefKind::Item, &d.id));
    db.props.retain(|d| keep(RefKind::Prop, &d.id));
    db.characters.retain(|d| keep(RefKind::Character, &d.id));
    db.structures.retain(|d| keep(RefKind::Structure, &d.id));
    db.spells.retain(|d| keep(RefKind::Spell, &d.id));
    db.recipes.retain(|d| keep(RefKind::Recipe, &d.id));
    db.races.retain(|d| keep(RefKind::Race, &d.id));
    db.materials.retain(|d| keep(RefKind::Material, &d.id));
    db.scatter.retain(|d| keep(RefKind::Scatter, &d.id));
    db.building_styles.retain(|d| keep(RefKind::BuildingStyle, &d.id));
    db.fonts.retain(|d| keep(RefKind::Font, &d.id));
    db.skins.retain(|d| keep(RefKind::Skin, &d.id));
    db.common_events.retain(|d| keep(RefKind::CommonEvent, &d.id));
    db.backgrounds.retain(|d| keep(RefKind::Background, &d.id));
    db.classes.retain(|d| keep(RefKind::Class, &d.id));
    db.diseases.retain(|d| keep(RefKind::Disease, &d.id));
    db.animations.retain(|d| keep(RefKind::Animation, &d.id));
    db.models.retain(|d| keep(RefKind::Model, &d.id));
    db.visual_scripts.retain(|d| keep(RefKind::VisualScript, &d.id));
    db.vehicles.retain(|d| keep(RefKind::Vehicle, &d.id));
    db.feats.retain(|d| keep(RefKind::Feat, &d.id));
    let files_after = files_of(&project.db);
    for f in files_before.difference(&files_after) {
        if safe_rel(f) {
            let _ = std::fs::remove_file(project.root.join(f));
            rustpg_engine::sys::file_changed(&project.root.join(f));
        }
    }
    prune_library_script(project)?;
    project.save_defs()
}

/// Drops the functions of `scripts/library.rhai` that no remaining asset needs anymore.
fn prune_library_script(project: &Project) -> Result<()> {
    let path = project.root.join("scripts").join(LIBRARY_SCRIPT);
    let Ok(src) = std::fs::read_to_string(&path) else { return Ok(()) };
    let roots: Vec<String> = all_assets(&project.db).iter().flat_map(|a| script_roots(&project.db, a)).collect();
    let needed = rustpg_engine::script_refs::needed_functions(&read_scripts(&project.root), &roots);
    let fns = rustpg_engine::script_refs::functions(&src);
    if fns.iter().all(|f| needed.contains(&f.name)) {
        return Ok(());
    }
    let mut out = LIBRARY_SCRIPT_HEADER.to_string();
    for f in fns.iter().filter(|f| needed.contains(&f.name)) {
        out += &format!("\n{}\n", f.text.trim_end());
    }
    rustpg_engine::sys::write(&path, out.as_bytes()).with_context(|| format!("writing {}", path.display()))
}

/// Is `new` a larger version of image `old` that keeps all of `old`'s pixels in place?
fn extends(old: &[u8], new: &[u8]) -> bool {
    let (Ok(o), Ok(n)) = (Rgba::decode(old), Rgba::decode(new)) else { return false };
    if n.w < o.w || n.h < o.h || old == new {
        return false;
    }
    // Every pixel the old image has is still there; new art only where it was empty
    // (more frames or tiles, or art in cells that were blank).
    let mut changed = (n.w, n.h) != (o.w, o.h);
    for y in 0..o.h as usize {
        for x in 0..o.w as usize {
            let (a, b) = ((y * o.w as usize + x) * 4, (y * n.w as usize + x) * 4);
            let (op, np) = (&o.px[a..a + 4], &n.px[b..b + 4]);
            if op[3] == 0 {
                changed |= np[3] != 0;
            } else if op != np {
                return false;
            }
        }
    }
    changed
}

fn files_of(db: &Database) -> BTreeSet<String> {
    asset_files(db).into_iter().collect()
}

/// Every file the assets of `db` use: sheet images, material textures, sound files,
/// model files with their clip files and colour masks, items' 3D models, font files and their
/// licences, the definitions' icons (portraits, vehicles' pictures, weapons' shots: [`rustpg_engine::icons`]).
pub fn asset_files(db: &Database) -> Vec<String> {
    let images = db.textures.iter().map(|d| d.image.clone()).chain(db.materials.iter().flat_map(|d| d.files().into_iter().cloned()));
    let models = db.models.iter().flat_map(|d| d.files().cloned());
    let items = db.items.iter().filter_map(|d| d.model.as_ref().map(|m| m.file.clone()));
    let fonts = db.fonts.iter().flat_map(|d| [d.file.clone(), d.license.clone()]).filter(|f| !f.is_empty());
    let icons = rustpg_engine::icons::named(db).into_iter().map(|(f, ..)| f);
    images.chain(db.sounds.iter().map(|d| d.file.clone())).chain(models).chain(items).chain(fonts).chain(icons).collect()
}

/// Folder of the shared asset library: `$RUSTPG_LIBRARY`, else
/// `$XDG_DATA_HOME/rustpg/library`, else `~/.local/share/rustpg/library` (Windows:
/// `%LOCALAPPDATA%\rustpg\library`).
pub fn library_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("RUSTPG_LIBRARY") {
        return PathBuf::from(p);
    }
    let data = rustpg_engine::paths::data_base().unwrap_or_else(|| PathBuf::from("."));
    rustpg_engine::paths::own_folder(&data).join("library")
}

/// The files of a library folder: paths relative to the folder (`/` separators) and contents
/// (a starter library's folder read as a pack, `starter_update::starter_bundle`).
pub type LibraryFiles<'a> = [(&'a str, &'a [u8])];

/// Opens the library at `dir`, creating it (empty) if needed. Nothing comes into it by itself:
/// the editor installs the starter library into a new one as a pack (`editor_core::starter`),
/// and every pack's new and changed assets come as an update the creator sees. A library an
/// editor before 0.45.0 wrote (`project::made_before_045`) is opened too: the editor offers it
/// the starter library whole (`editor_core::starter::open_library`).
pub fn open_library(dir: &Path) -> Result<Project> {
    if !dir.join("project.ron").exists() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let lib = Project { root: dir.to_path_buf(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        lib.save_config()?;
        lib.save_defs()?;
    }
    Project::load(dir)
}

/// Adds a bundle to the library and saves it.
pub fn add_to_library(lib: &mut Project, mut bundle: Bundle) -> Result<MergeReport> {
    let root = lib.root.clone();
    bundle.every_language = true;
    let report = bundle.merge_into(&mut lib.db, &root)?;
    lib.save_defs()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bundle written as a pack's `assets/manifest.ron` with its files, and read back.
    fn through_pack(b: &Bundle) -> Bundle {
        Bundle::from_manifest(&b.manifest_text().unwrap(), b.files.clone()).unwrap()
    }

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustpg_lib_test_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn borrowed(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
        files.iter().map(|(p, b)| (p.as_str(), b.as_slice())).collect()
    }

    fn png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
        let mut img = Rgba::new(w, h);
        img.px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = c);
        img.encode().unwrap()
    }

    /// A character whose trigger runs a visual script brings the visual script along (not its
    /// generated Rhai), and the visual script brings the text function its call node calls.
    #[test]
    fn visual_scripts_travel_as_assets() {
        use rustpg_engine::visual::{Link, Node, NodeKind, VisualScript};
        let root = tmp("visual");
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("scripts/main.rhai"), "fn helper() {\n    say(\"hi\");\n}\n").unwrap();
        let mut vs = VisualScript::fresh("greet");
        vs.nodes.push(Node { id: 2, kind: NodeKind::Call { function: "helper".into(), arity: 0 }, pos: [0.0, 0.0], values: Default::default() });
        vs.links.push(Link { from: 1, out: "out".into(), to: 2, input: "in".into() });
        let trigger = rustpg_engine::events::Trigger { on: rustpg_engine::events::TriggerOn::Interact, conditions: vec![], actions: vec![rustpg_engine::events::Action::RunScript { function: "greet".into() }], once: false };
        let c = rustpg_engine::defs::CharacterDef { triggers: vec![trigger], ..rustpg_engine::defs::CharacterDef::fresh("greeter") };
        let db = Database { characters: vec![c], visual_scripts: vec![vs], ..Default::default() };
        let p = rustpg_engine::project::Project { root: root.clone(), config: rustpg_engine::project::ProjectConfig::new("T"), db: db.clone() };
        p.save_config().unwrap();
        p.save_defs().unwrap();
        assert!(root.join(rustpg_engine::visual::FILE).exists());
        let b = Bundle::collect_for_library(&db, &root, 32, "", &[(RefKind::Character, "greeter".into())], false).unwrap();
        assert!(b.db.visual_scripts.iter().any(|v| v.id == "greet"), "the visual script comes along");
        assert!(b.scripts.contains_key("helper") && !b.scripts.contains_key("greet"), "its text function, not its Rhai: {:?}", b.scripts.keys().collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(root);
    }

    /// A source project: an "arrows" item, a "bow" using them, each with its icon file (the bow's
    /// shot a picture too), and a sheet "items".
    fn source(test: &str) -> (PathBuf, Database) {
        let root = tmp(&format!("src_{test}"));
        std::fs::create_dir_all(root.join("textures")).unwrap();
        std::fs::write(root.join("textures/items.png"), png(32, 16, [255, 0, 0, 255])).unwrap();
        std::fs::create_dir_all(root.join("icons/items")).unwrap();
        std::fs::create_dir_all(root.join("icons/shots")).unwrap();
        std::fs::write(root.join("icons/items/arrows.png"), png(16, 16, [200, 0, 0, 255])).unwrap();
        std::fs::write(root.join("icons/items/bow.png"), png(16, 16, [0, 0, 200, 255])).unwrap();
        std::fs::write(root.join("icons/shots/arrow.png"), png(16, 4, [90, 60, 30, 255])).unwrap();
        let item = |id: &str| ItemDef { id: id.into(), name: id.into(), icon: format!("icons/items/{id}.png"), ..Default::default() };
        let mut bow = item("bow");
        bow.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: "arrows".into(), long_range: 0.0 }));
        let db = Database {
            textures: vec![TextureDef { id: "items".into(), image: "textures/items.png".into(), frame_w: 16, frame_h: 16, ..Default::default() }],
            items: vec![item("arrows"), bow],
            ..Default::default()
        };
        (root, db)
    }

    #[test]
    fn replace_updates_existing_assets_in_place() {
        let (root, db) = source("replace");
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("scripts/main.rhai"), "fn arrows_used() { say(\"new\"); }\nfn story() { say(\"tale\"); }\n").unwrap();
        let dst = tmp("replace_dst");
        let _ = std::fs::remove_dir_all(&dst);
        let mut lib = Database::default();
        Bundle::collect(&db, &root, 32, "", &all_assets(&db)).unwrap().merge_into(&mut lib, &dst).unwrap();
        std::fs::create_dir_all(dst.join("scripts")).unwrap();
        std::fs::write(dst.join("scripts/library.rhai"), format!("{LIBRARY_SCRIPT_HEADER}\nfn arrows_used() {{ say(\"old\"); }}\n")).unwrap();
        // The project changed the arrows, their picture and script; the bow is new to the store.
        let mut db2 = db.clone();
        db2.items[0].name = "Better arrows".into();
        db2.items[0].on_use = vec![rustpg_engine::events::Trigger { actions: vec![rustpg_engine::events::Action::RunScript { function: "arrows_used".into() }], ..rustpg_engine::events::Trigger::new(rustpg_engine::events::TriggerOn::Interact) }];
        db2.items[1].on_use = vec![rustpg_engine::events::Trigger { actions: vec![rustpg_engine::events::Action::RunScript { function: "story".into() }], ..rustpg_engine::events::Trigger::new(rustpg_engine::events::TriggerOn::Interact) }];
        lib.items.retain(|d| d.id != "bow");
        std::fs::write(root.join("textures/items.png"), png(32, 16, [0, 0, 255, 255])).unwrap();
        let b = Bundle::collect_for_library(&db2, &root, 32, "", &all_assets(&db2), false).unwrap();
        assert_eq!(b.scripts.keys().collect::<Vec<_>>(), ["arrows_used", "story"]);
        let report = b.replace_into(&mut lib, &dst).unwrap();
        assert_eq!(lib.items.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Better arrows", "bow"], "replaced in place, new one appended");
        assert_eq!(report.added, vec![(RefKind::Item, "bow".to_string())]);
        assert!(report.replaced.contains(&(RefKind::Texture, "items".to_string())), "its picture changed");
        assert_eq!(std::fs::read(dst.join("textures/items.png")).unwrap(), std::fs::read(root.join("textures/items.png")).unwrap());
        let src = std::fs::read_to_string(dst.join("scripts/library.rhai")).unwrap();
        assert!(src.contains("say(\"new\")") && !src.contains("say(\"old\")") && src.contains("fn story()"), "{src}");
        assert_eq!(report.scripts_replaced, ["arrows_used"]);
        // Story triggers can stay behind.
        let b = Bundle::collect_for_library(&db2, &root, 32, "", &all_assets(&db2), true).unwrap();
        assert!(b.db.items.iter().all(|d| d.on_use.is_empty()) && b.scripts.is_empty());
        let _ = (std::fs::remove_dir_all(root), std::fs::remove_dir_all(dst));
    }

    /// The translations of the assets' texts travel with them: collected from the store's
    /// `lang/*.ron` (only their own texts), through a package and a library folder, into a
    /// project's languages only, never over a translation it has; sent back, they replace the
    /// library's, which keeps every language.
    #[test]
    fn translations_travel_with_the_assets() {
        let (root, mut db) = source("lang");
        db.items[0].description = "Pointy sticks.".into();
        let de = |pairs: &[(&str, &str)]| rustpg_engine::lang::LangFile { name: "Deutsch".into(), texts: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
        let write = |dir: &Path, code: &str, f: &rustpg_engine::lang::LangFile| rustpg_engine::project::write_ron(&dir.join("lang").join(format!("{code}.ron")), f).unwrap();
        let read = |dir: &Path, code: &str| rustpg_engine::lang::load_file(dir, code).map(|f| f.texts);
        write(&root, "de", &de(&[("arrows", "Pfeile"), ("Pointy sticks.", "Spitze Stöcke."), ("bow", "Bogen"), ("Not ours", "Nicht unseres")]));
        write(&root, "fr", &de(&[("arrows", "Flèches")]));
        let b = Bundle::collect(&db, &root, 32, "", &[(RefKind::Item, "arrows".into())]).unwrap();
        assert_eq!(b.lang["de"].iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(), ["Pointy sticks.=Spitze Stöcke.", "arrows=Pfeile"], "only its own texts");
        assert_eq!(b.lang["fr"].len(), 1);
        // Through a package and a library folder.
        let b = through_pack(&b);
        let files = b.to_files().unwrap();
        assert!(files.iter().any(|(p, _)| p == "lang/de.ron"));
        let b = Bundle::from_files(&borrowed(&files)).unwrap();
        assert_eq!((b.lang["de"].len(), b.lang["fr"].len()), (2, 1));

        // Into a project with German only, which translated the arrows' name itself.
        let proj = tmp("lang_proj");
        write(&proj, "de", &de(&[("arrows", "Meine Pfeile"), ("Pointy sticks.", "")]));
        let mut pdb = Database::default();
        let r = b.clone().merge_into(&mut pdb, &proj).unwrap();
        assert_eq!(r.lang, ["de"]);
        let got = read(&proj, "de").unwrap();
        assert_eq!((got["arrows"].as_str(), got["Pointy sticks."].as_str()), ("Meine Pfeile", "Spitze Stöcke."), "its own stays, the empty one is filled");
        assert!(!proj.join("lang/fr.ron").exists(), "no language the project lacks");
        // A project without languages gets no files at all.
        let plain = tmp("lang_plain");
        b.clone().merge_into(&mut Database::default(), &plain).unwrap();
        assert!(!plain.join("lang").exists());

        // Into a library: every language.
        let lib_dir = tmp("lang_lib");
        let mut lib = Project { root: lib_dir.clone(), config: ProjectConfig::new("Library"), db: Database::default() };
        lib.save_config().unwrap();
        add_to_library(&mut lib, b.clone()).unwrap();
        assert_eq!((read(&lib_dir, "de").unwrap().len(), read(&lib_dir, "fr").unwrap().len()), (2, 1));
        // Sent back from the project: its translations replace the library's.
        let mut back = Bundle::collect(&pdb, &proj, 32, "", &[(RefKind::Item, "arrows".into())]).unwrap();
        back.every_language = true;
        let r = back.replace_into(&mut lib.db, &lib_dir).unwrap();
        assert_eq!(r.lang, ["de"]);
        assert_eq!(read(&lib_dir, "de").unwrap()["arrows"], "Meine Pfeile");
        assert_eq!(read(&lib_dir, "fr").unwrap()["arrows"], "Flèches", "the other languages stay");
        for p in [root, proj, plain, lib_dir] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn collect_pack_and_merge() {
        let (root, db) = source("merge");
        // Collecting the bow brings its ammo and their icons along (the sheet nothing names stays).
        let b = Bundle::collect(&db, &root, 32, "bow", &[(RefKind::Item, "bow".into())]).unwrap();
        assert_eq!(b.db.items.len(), 2);
        assert_eq!(b.db.textures.len(), 0);
        assert!(["icons/items/arrows.png", "icons/items/bow.png", "icons/shots/arrow.png"].iter().all(|f| b.files.contains_key(*f)), "{:?}", b.files.keys());
        let b = through_pack(&b);
        assert_eq!(b.db.items.len(), 2);

        // Into an empty project: everything is added.
        let dest = tmp("dest");
        let mut d = Database::default();
        let r = b.clone().merge_into(&mut d, &dest).unwrap();
        assert_eq!(r.added.len(), 2);
        assert!(dest.join("icons/items/bow.png").exists() && dest.join("icons/shots/arrow.png").exists());
        // Again: all identical, nothing new.
        let r = b.clone().merge_into(&mut d, &dest).unwrap();
        assert_eq!((r.added.len(), r.existing.len()), (0, 2));

        // A project with a different icon of the arrows: the file comes under a new name, and the
        // items (which now differ) are renamed with their references.
        let other = tmp("other");
        std::fs::create_dir_all(other.join("icons/items")).unwrap();
        std::fs::write(other.join("icons/items/arrows.png"), png(16, 16, [0, 255, 0, 255])).unwrap();
        let mut d2 = Database { items: db.items.clone(), ..Default::default() };
        let r = b.merge_into(&mut d2, &other).unwrap();
        assert!(other.join("icons/items/arrows_2.png").exists());
        assert_eq!(d2.item("arrows_2").unwrap().icon, "icons/items/arrows_2.png");
        let bow2 = d2.item("bow_2").unwrap();
        assert_eq!(bow2.icon, "icons/items/bow.png");
        assert_eq!(bow2.weapon.as_ref().unwrap().ranged.as_ref().unwrap().ammo, "arrows_2");
        assert_eq!(r.renamed.len(), 2);
        for p in [root, dest, other] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn items_bring_their_models_and_libraries_get_missing_ones() {
        let (root, mut db) = source("item_models");
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::write(root.join("models/sword.glb"), b"glb").unwrap();
        db.items.push(rustpg_engine::defs::ItemDef { model: Some(rustpg_engine::defs::ItemModel::new("models/sword.glb")), ..rustpg_engine::defs::ItemDef::fresh("sword") });
        let b = Bundle::collect(&db, &root, 32, "x", &[(RefKind::Item, "sword".into())]).unwrap();
        assert!(b.files.contains_key("models/sword.glb"), "an item carries its 3D model");
        // A library that has the item but not its file (made by 0.18.0) gets the file.
        let dest = tmp("item_models_dest");
        let mut d = Database { items: b.db.items.clone(), ..Default::default() };
        let r = b.clone().add_missing(&mut d, &dest).unwrap();
        assert!(dest.join("models/sword.glb").exists() && r.files.contains(&"models/sword.glb".to_string()));
        // What was there already is counted, and what is there with other content is named.
        let sword: AssetRef = (RefKind::Item, "sword".into());
        assert!(r.added.is_empty() && r.existing == [sword.clone()] && r.kept_own.is_empty(), "{r:?}");
        assert_eq!(r.summary(), "0 added, 1 already present");
        std::fs::write(dest.join("models/sword.glb"), b"mine").unwrap();
        let r = b.clone().add_missing(&mut d, &dest).unwrap();
        assert!(r.existing.is_empty() && r.kept_own == [sword.clone()], "{r:?}");
        std::fs::write(dest.join("models/sword.glb"), b"glb").unwrap();
        d.items[0].name = "My sword".into();
        let r = b.add_missing(&mut d, &dest).unwrap();
        assert_eq!((r.kept_own.as_slice(), d.items[0].name.as_str()), ([sword].as_slice(), "My sword"));
        assert_eq!(r.summary(), "0 added, 0 already present, there with other content and kept as it was: sword");
        for p in [root, dest] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    /// *Keep* leaves out what is there already, of every kind a bundle can hold ([`KINDS`]): the project's own stays, no
    /// second one comes beside it, and what is new comes in.
    #[test]
    fn keep_leaves_what_the_project_has_of_every_kind() {
        // (Any kind reads what it knows of it; `said` in fields every kind has one of.)
        let def = |id: &str, said: &str, n: u32| {
            format!("(id: \"{id}\", name: \"{said}\", caption: \"{said}\", station: \"{said}\", result: \"r\", file: \"\", image: \"\", frame_w: {n}, frame_h: 1, w: 1, h: 1)")
        };
        let fill = |db: &mut Database, k: RefKind, id: &str, said: &str, n: u32| {
            rustpg_engine::with_def_kind!(k, |T| {
                db.upsert(ron::from_str::<T>(&def(id, said, n)).unwrap_or_else(|e| panic!("{k:?}: {e}")));
            }, else => unreachable!("{k:?} is a kind a bundle holds"));
        };
        let (mut mine, mut theirs) = (Database::default(), Database::default());
        for k in KINDS {
            fill(&mut mine, k, "both", "mine", 1);
            fill(&mut theirs, k, "both", "theirs", 2);
            fill(&mut theirs, k, "new", "theirs", 2);
            assert!(!same_def(&mine, &theirs, &(k, "both".into())), "{k:?}: the two differ");
        }
        let before = mine.clone();
        let dir = tmp("keep_every_kind");
        let r = Bundle { db: theirs.clone(), ..Default::default() }.add_missing(&mut mine, &dir).unwrap();
        for k in KINDS {
            assert_eq!(mine.ids_of(k), ["both", "new"], "{k:?}");
            assert!(same_def(&mine, &before, &(k, "both".into())), "{k:?}: the project's own stays");
            assert!(same_def(&mine, &theirs, &(k, "new".into())), "{k:?}: the new one comes in");
        }
        let all = |id: &str| KINDS.iter().map(|k| (*k, id.to_string())).collect::<Vec<AssetRef>>();
        assert_eq!((r.kept_own, r.added), (all("both"), all("new")));
        assert!(r.renamed.is_empty() && r.existing.is_empty(), "{:?} {:?}", r.renamed, r.existing);
        // Once more: all of it is there, the new ones as the bundle has them.
        let r = Bundle { db: theirs, ..Default::default() }.add_missing(&mut mine, &dir).unwrap();
        assert_eq!((r.kept_own, r.existing), (all("both"), all("new")));
        assert!(r.added.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A font whose file's name the project has for another file gets it under a free name, and names it so.
    #[test]
    fn a_font_follows_its_file() {
        let dir = tmp("font_file");
        std::fs::create_dir_all(dir.join("fonts")).unwrap();
        std::fs::write(dir.join("fonts/a.ttf"), b"mine").unwrap();
        let font = ron::from_str("(id: \"rune\", file: \"fonts/a.ttf\", license: \"fonts/a.txt\")").unwrap();
        let files = [("fonts/a.ttf", "theirs"), ("fonts/a.txt", "free")].map(|(p, b)| (p.to_string(), b.as_bytes().to_vec()));
        let mut db = Database::default();
        Bundle { db: Database { fonts: vec![font], ..Default::default() }, files: files.into(), ..Default::default() }.add_missing(&mut db, &dir).unwrap();
        let f = db.font("rune").unwrap();
        assert_eq!((f.file.as_str(), f.license.as_str()), ("fonts/a_2.ttf", "fonts/a.txt"));
        assert_eq!(std::fs::read(dir.join(&f.file)).unwrap(), b"theirs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn characters_bring_their_models_with_their_files() {
        let (root, mut db) = source("models");
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::write(root.join("models/hero.glb"), b"glb").unwrap();
        std::fs::write(root.join("models/hero_clips.glb"), b"clips").unwrap();
        db.models.push(rustpg_engine::defs::ModelDef { clip_files: vec!["models/hero_clips.glb".into()], ..rustpg_engine::defs::ModelDef::new("hero_3d", "models/hero.glb") });
        let mut c = CharacterDef::fresh("knight");
        c.appearance.model = "hero_3d".into();
        db.characters.push(c);
        let b = Bundle::collect(&db, &root, 32, "x", &[(RefKind::Character, "knight".into())]).unwrap();
        assert!(b.db.model("hero_3d").is_some());
        assert!(b.files.contains_key("models/hero.glb") && b.files.contains_key("models/hero_clips.glb"));
        // Through a package and a library folder, into a project.
        let b = through_pack(&b);
        let owned = b.to_files().unwrap();
        let files: Vec<(&str, &[u8])> = owned.iter().map(|(p, d)| (p.as_str(), d.as_slice())).collect();
        let b = Bundle::from_files(&files).unwrap();
        assert!(b.db.model("hero_3d").is_some());
        let dest = tmp("models_dest");
        let mut d = Database::default();
        b.merge_into(&mut d, &dest).unwrap();
        assert!(dest.join("models/hero_clips.glb").exists() && d.model("hero_3d").is_some());
        for p in [root, dest] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    /// A model's colour mask (`ColorFeature::mask`) travels as its other files do: into a bundle
    /// and through a package, as a file it owns, renamed with it when the target has another file
    /// of that name, and its file is checked for.
    #[test]
    fn models_bring_their_colour_masks() {
        let (root, mut db) = source("masks");
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::write(root.join("models/hair.glb"), b"glb").unwrap();
        std::fs::write(root.join("models/hair_mask.png"), b"mask").unwrap();
        let hair = rustpg_engine::defs::ColorFeature { name: "hair".into(), shades: vec![], colors: vec![], default: None, mask: "models/hair_mask.png".into() };
        let plain = rustpg_engine::defs::ColorFeature { name: "skin".into(), shades: vec![[1, 2, 3]], colors: vec![], default: None, mask: String::new() };
        db.models.push(rustpg_engine::defs::ModelDef { features: vec![plain, hair], ..rustpg_engine::defs::ModelDef::new("hair", "models/hair.glb") });
        let m = (RefKind::Model, "hair".to_string());
        assert_eq!(crate::starter_update::own_files(&db, &m), ["models/hair.glb", "models/hair_mask.png"], "an empty mask is no file");
        assert!(asset_files(&db).contains(&"models/hair_mask.png".to_string()));
        let b = Bundle::collect(&db, &root, 32, "x", std::slice::from_ref(&m)).unwrap();
        assert_eq!(b.files.get("models/hair_mask.png").map(Vec::as_slice), Some(&b"mask"[..]));
        let b = through_pack(&b);
        // Into a project that has another picture by that name: the mask comes in renamed, and the model names it.
        let dest = tmp("masks_dest");
        std::fs::create_dir_all(dest.join("models")).unwrap();
        std::fs::write(dest.join("models/hair_mask.png"), b"other").unwrap();
        let mut d = Database::default();
        b.merge_into(&mut d, &dest).unwrap();
        let mask = &d.model("hair").unwrap().features[1].mask;
        assert_ne!(mask, "models/hair_mask.png");
        assert_eq!(std::fs::read(dest.join(mask)).unwrap(), b"mask");
        assert_eq!(d.model("hair").unwrap().features[0].mask, "", "an empty mask stays empty");
        for p in [root, dest] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn recipes_bring_their_items() {
        let (root, mut db) = source("recipes");
        db.recipes.push(rustpg_engine::crafting::RecipeDef::new("fletch", "arrows", 10, vec![rustpg_engine::inventory::ItemStack::new("bow", 1)], "bench"));
        let r = (RefKind::Recipe, "fletch".to_string());
        let b = Bundle::collect(&db, &root, 32, "x", std::slice::from_ref(&r)).unwrap();
        assert!(b.db.item("arrows").is_some() && b.db.item("bow").is_some() && b.files.contains_key("icons/items/bow.png") && b.files.contains_key("icons/items/arrows.png"));
        let b = through_pack(&b);
        assert_eq!(b.db.recipe("fletch"), db.recipe("fletch"));
        // Renaming an item in a project follows into its recipes.
        let mut cfg = ProjectConfig::new("p");
        assert_eq!(refactor::rename_in_db(&mut db, &mut cfg, RefKind::Item, "bow", "longbow"), 1, "only the recipe ingredient refers to the bow");
        assert_eq!(db.recipe("fletch").unwrap().ingredients[0].item, "longbow");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_feat_travels_with_its_icon() {
        let (root, mut db) = source("feat");
        std::fs::create_dir_all(root.join("icons/feats")).unwrap();
        std::fs::write(root.join("icons/feats/alert.png"), png(16, 16, [90, 170, 255, 255])).unwrap();
        let alert = rustpg_engine::feats::FeatDef { effects: vec![rustpg_engine::classes::FeatureEffect::InitiativeProficiency], ..rustpg_engine::feats::FeatDef::fresh("alert") };
        assert_eq!(alert.icon, "icons/feats/alert.png");
        db.feats.push(alert.clone());
        let b = Bundle::collect(&db, &root, 32, "x", &[(RefKind::Feat, "alert".to_string())]).unwrap();
        assert!(b.files.contains_key("icons/feats/alert.png"), "{:?}", b.files.keys().collect::<Vec<_>>());
        let b = through_pack(&b);
        assert_eq!(b.db.feat("alert"), Some(&alert));
        // Into a project: the definition and its picture.
        let proj = tmp("feat_proj");
        let mut pdb = Database::default();
        b.merge_into(&mut pdb, &proj).unwrap();
        assert_eq!(pdb.feat("alert"), Some(&alert));
        assert!(proj.join("icons/feats/alert.png").is_file());
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(proj);
    }

    #[test]
    fn script_functions_travel_with_spells() {
        use rustpg_engine::skills::{SpellDef, SpellPart};
        let (root, mut db) = source("scripts");
        std::fs::write(root.join("textures/boom.png"), png(16, 16, [9, 9, 9, 255])).unwrap();
        std::fs::create_dir_all(root.join("icons/spells")).unwrap();
        std::fs::write(root.join("icons/spells/fireball.png"), png(16, 16, [200, 90, 0, 255])).unwrap();
        db.textures.push(TextureDef { id: "boom".into(), image: "textures/boom.png".into(), frame_w: 16, frame_h: 16, ..Default::default() });
        db.spells.push(SpellDef { parts: vec![SpellPart::Script { function: "cast_fireball".into() }], ..SpellDef::new("fireball", "Fireball", "", "icons/spells/fireball.png") });
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        let src = "// Fireball: aim first.\n// (two comment lines)\nfn cast_fireball() {\n    aim(\"fireball_at\");\n}\n\nfn fireball_at(x, y) { if x > 0 { helper(); } effect(\"boom\", x, y); }\n\n// unrelated\nfn helper() { say(\"hi\"); }\n\nfn shop_talk() { say(\"{ not a brace }\"); }\n";
        std::fs::write(root.join("scripts/main.rhai"), src).unwrap();
        let fns = read_scripts(&root);
        assert_eq!(fns.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["cast_fireball", "fireball_at", "helper", "shop_talk"]);
        assert!(fns[0].text.starts_with("// Fireball: aim first.\n// (two comment lines)\nfn cast_fireball()"));
        assert_eq!(fns[1].params, ["x", "y"]);
        assert!(fns[2].text.starts_with("// unrelated"));
        let spell = (RefKind::Spell, "fireball".to_string());
        assert_eq!(script_roots(&db, &spell), ["cast_fireball"]);
        // So do those of a class's own action and of a potion's effect.
        {
            use rustpg_engine::classes::{ActCost, ActEffect, ClassDef, ClassFeature, FeatureEffect};
            use rustpg_engine::defs::ItemDef;
            use rustpg_engine::srd::magic_items::MagicItem;
            let act = FeatureEffect::Act { id: "ask".into(), name: "Ask".into(), cost: ActCost::Action, resource: String::new(), effect: ActEffect::Script { function: "helper".into() }, anim: String::new(), spend: 0, instead: String::new() };
            let mut other = Database::default();
            other.classes.push(ClassDef { id: "sage".into(), features: vec![ClassFeature { id: "ask".into(), effects: vec![act], ..Default::default() }], ..Default::default() });
            other.items.push(ItemDef { id: "potion".into(), magic: Some(MagicItem { use_parts: vec![SpellPart::Script { function: "cast_fireball".into() }], ..Default::default() }), ..Default::default() });
            assert_eq!(script_roots(&other, &(RefKind::Class, "sage".to_string())), ["helper"]);
            assert_eq!(script_roots(&other, &(RefKind::Item, "potion".to_string())), ["cast_fireball"]);
        }
        // The call graph follows calls and function names passed as strings, nothing else.
        let needed = rustpg_engine::script_refs::needed_functions(&fns, &script_roots(&db, &spell));
        assert_eq!(needed.into_iter().collect::<Vec<_>>(), ["cast_fireball", "fireball_at", "helper"]);

        // Chosen functions travel with the bundle, and bring the sheet they use by id.
        let chosen: Vec<ScriptFn> = fns.iter().filter(|f| f.name != "shop_talk").cloned().collect();
        let b = Bundle::collect_with_scripts(&db, &root, 32, "x", std::slice::from_ref(&spell), &chosen).unwrap();
        assert!(b.db.texture("boom").is_some());
        let b = through_pack(&b);
        assert_eq!(b.scripts.keys().collect::<Vec<_>>(), ["cast_fireball", "fireball_at", "helper"]);

        // Into a library: appended to scripts/library.rhai, and found again from there.
        let lib_dir = tmp("scripts_lib");
        let mut lib = Project { root: lib_dir.clone(), config: ProjectConfig::new("lib"), db: Database::default() };
        lib.save_config().unwrap();
        let r = add_to_library(&mut lib, b.clone()).unwrap();
        assert_eq!(r.scripts_added.len(), 3);
        let again = Bundle::collect_with_needed_scripts(&lib.db, &lib_dir, 32, "lib", std::slice::from_ref(&spell)).unwrap();
        assert_eq!(again.scripts.len(), 3);
        // A second time: nothing new; a project with its own different helper() keeps it.
        assert!(add_to_library(&mut lib, b.clone()).unwrap().scripts_added.is_empty());
        let proj = tmp("scripts_proj");
        std::fs::create_dir_all(proj.join("scripts")).unwrap();
        std::fs::write(proj.join("scripts/main.rhai"), "fn helper() { say(\"mine\"); }\n").unwrap();
        let mut pdb = Database::default();
        let r = again.clone().merge_into(&mut pdb, &proj).unwrap();
        assert_eq!((r.scripts_added.len(), r.scripts_kept.clone()), (2, vec!["helper".to_string()]));
        // A clashing sheet id is renamed, and the script follows.
        let other = tmp("scripts_other");
        std::fs::create_dir_all(other.join("textures")).unwrap();
        std::fs::write(other.join("textures/boom.png"), png(8, 8, [1, 1, 1, 255])).unwrap();
        let mut odb = Database { textures: vec![TextureDef { id: "boom".into(), image: "textures/boom.png".into(), frame_w: 8, frame_h: 8, ..Default::default() }], ..Default::default() };
        again.merge_into(&mut odb, &other).unwrap();
        let merged = std::fs::read_to_string(other.join("scripts").join(LIBRARY_SCRIPT)).unwrap();
        assert!(merged.contains("effect(\"boom_2\", x, y)"), "{merged}");
        // Removing the spell drops the functions nothing needs anymore.
        remove_assets(&mut lib, &[spell]).unwrap();
        assert!(read_scripts(&lib_dir).is_empty());
        for p in [root, lib_dir, proj, other] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn low_flags_reach_existing_libraries() {
        let src = tmp("low_src");
        let dst = tmp("low_dst");
        for d in [&src, &dst] {
            let _ = std::fs::remove_dir_all(d);
            std::fs::create_dir_all(d).unwrap();
        }
        let prop = |id: &str, low: bool| PropDef { id: id.into(), name: id.into(), solid: true, low, ..Default::default() };
        let newer = Database { props: vec![prop("barrel", true), prop("crate", true)], ..Default::default() };
        // The library has the barrel as it was and a crate the user edited.
        let mut db = Database { props: vec![prop("barrel", false), PropDef { name: "My crate".into(), ..prop("crate", false) }], ..Default::default() };
        let report = Bundle::collect(&newer, &src, 32, "starter", &all_assets(&newer)).unwrap().add_missing(&mut db, &dst).unwrap();
        assert!(db.props[0].low, "the unchanged barrel gets the flag");
        assert!(!db.props[1].low, "an edited prop stays as it is");
        assert!(report.upgraded.contains(&(RefKind::Prop, "barrel".to_string())));
        let _ = (std::fs::remove_dir_all(src), std::fs::remove_dir_all(dst));
    }


    #[test]
    fn library_and_removal() {
        let (root, db) = source("lib");
        let pack = Bundle::collect(&db, &root, 32, "starter", &all_assets(&db)).unwrap().to_files().unwrap();
        let dir = tmp("lib");
        let _ = std::fs::remove_dir_all(&dir);
        // A new library is empty: nothing comes into it by itself (the editor installs the
        // starter library into it as a pack, whose assets come in as add_missing brings them).
        assert!(open_library(&dir).unwrap().db.items.is_empty());
        let fill = |files: &[(String, Vec<u8>)]| -> Project {
            let mut lib = open_library(&dir).unwrap();
            Bundle::from_files(&borrowed(files)).unwrap().add_missing(&mut lib.db, &dir).unwrap();
            lib.save_defs().unwrap();
            Project::load(&dir).unwrap()
        };
        let lib = fill(&pack);
        assert_eq!(lib.config.tile_size, 32);
        assert_eq!(lib.db.items.len(), 2);
        // The items' icons and the bow's shot came with them, files of their own.
        assert!(["icons/items/arrows.png", "icons/items/bow.png", "icons/shots/arrow.png"].iter().all(|f| dir.join(f).is_file()));
        // A newer starter set: only assets with new ids are added, existing ones stay as they are.
        let mut db2 = db.clone();
        db2.items[0].name = "Changed arrows".into();
        db2.textures.push(TextureDef { id: "extra".into(), image: "textures/extra.png".into(), frame_w: 16, frame_h: 16, ..Default::default() });
        std::fs::write(root.join("textures/extra.png"), png(16, 16, [1, 2, 3, 255])).unwrap();
        let pack2 = Bundle::collect(&db2, &root, 32, "starter", &all_assets(&db2)).unwrap().to_files().unwrap();
        let lib = fill(&pack2);
        assert!(lib.db.texture("extra").is_some(), "new sheet added");
        // A newer set whose "items" image only grew (frames added on the right) upgrades it;
        // one that changed existing pixels doesn't.
        let old = Rgba::decode(&std::fs::read(dir.join("textures/items.png")).unwrap()).unwrap();
        let row = old.w as usize * 4;
        let mut wider = old.resized(old.w * 2, old.h);
        for y in 0..old.h as usize {
            wider.px[y * row * 2..y * row * 2 + row].copy_from_slice(&old.px[y * row..y * row + row]);
        }
        let src3 = tmp("src3");
        std::fs::create_dir_all(src3.join("textures")).unwrap();
        std::fs::write(src3.join("textures/items.png"), wider.encode().unwrap()).unwrap();
        // (Without their icons: this source has only the sheet.)
        let bare = |mut d: ItemDef| {
            d.icon.clear();
            if let Some(r) = d.weapon.as_mut().and_then(|w| w.ranged.as_mut()) {
                r.projectile.clear();
            }
            d
        };
        let mut db3 = Database { textures: lib.db.textures.iter().filter(|s| s.id == "items").cloned().collect(), items: lib.db.items.iter().cloned().map(bare).collect(), ..Default::default() };
        db3.items.push(ItemDef { id: "gem".into(), ..db3.items[0].clone() });
        let pack3 = Bundle::collect(&db3, &src3, 32, "starter", &all_assets(&db3)).unwrap().to_files().unwrap();
        let lib3 = fill(&pack3);
        assert_eq!(Rgba::decode(&std::fs::read(dir.join("textures/items.png")).unwrap()).unwrap().w, old.w * 2, "extended image upgraded");
        assert!(lib3.db.item("gem").is_some());
        assert!(extends(&old.encode().unwrap(), &wider.encode().unwrap()));
        let mut changed = wider.clone();
        changed.px[0] ^= 0xff;
        assert!(!extends(&old.encode().unwrap(), &changed.encode().unwrap()), "edited pixels are not an extension");
        let _ = std::fs::remove_dir_all(src3);
        let mut lib = Project::load(&dir).unwrap();
        assert_eq!(lib.db.item("arrows").unwrap().name, "arrows", "existing item untouched");
        assert_eq!(lib.db.items.len(), 3, "arrows, bow and the new gem");
        let everything = all_assets(&lib.db);
        remove_assets(&mut lib, &everything).unwrap();
        assert!(!dir.join("textures/items.png").exists() && !dir.join("icons/items/bow.png").exists());
        assert!(Project::load(&dir).unwrap().db.items.is_empty());
        assert!(!safe_rel("../x") && !safe_rel("/etc/x") && safe_rel("textures/a.png"));
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_characters_portraits_travel_as_files() {
        let mut c: rustpg_engine::defs::CharacterDef = ron::from_str(r#"(id: "elder", name: "Elder")"#).unwrap();
        c.portrait = "icons/portraits/elder.png".into();
        c.moods.insert("worried".into(), "icons/portraits/elder_worried.png".into());
        let db = Database { characters: vec![c], ..Default::default() };
        assert_eq!(asset_files(&db).iter().filter(|f| f.starts_with("icons/")).count(), 2);
    }
}
