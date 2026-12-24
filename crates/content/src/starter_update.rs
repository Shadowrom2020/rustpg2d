//! Updating the asset library from a newer version of a pack, asset by asset (the starter
//! library's and every other pack's: `editor_core::packs`).
//!
//! Nothing comes into a library by itself: new and changed assets come with this update, which
//! the creator sees first. To replace only what the creator didn't change, the editor ships a
//! [`StarterHistory`]: for every asset the starter set ever had (every release), the
//! fingerprints of its definitions, of the files it owns and of the script functions. A library
//! asset whose definition and files are in that history is *untouched* and can be replaced; one
//! that isn't was changed by the creator, who decides. Ids the history knows but the current
//! starter set doesn't are *retired*: the creator decides whether to delete them. (0.39) The
//! translations of an asset's texts count as part of it: the history keeps their fingerprints
//! too, and translations the library lacks come with the update.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::library::{all_assets, dependents, exists, kind_label, remove_assets, script_roots, AssetRef, Bundle, LibraryFiles, Translations, KINDS};
use rustpg_engine::defs::Database;
use rustpg_engine::project::Project;
use rustpg_engine::refactor::RefKind;
use rustpg_engine::script_refs::ScriptFn;

/// 64-bit FNV-1a.
pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

/// Fingerprint of a definition: its RON text as today's structures write it (older files read
/// into the same structures compare fairly).
pub fn def_fingerprint(db: &Database, a: &AssetRef) -> Option<u64> {
    let text = rustpg_engine::with_def_kind!(a.0, |T| db.get::<T>(&a.1).and_then(|d| ron::to_string(d).ok()), else => None)?;
    Some(fnv(text.as_bytes()))
}

/// The files an asset owns (a sheet's image, a material's texture, a sound's file, a model's
/// files, an item's own 3D model, a definition's icons, a prop's picture): together, what [`crate::library::asset_files`] lists.
pub fn own_files(db: &Database, a: &AssetRef) -> Vec<String> {
    // (Its icon, a character's portraits, a weapon's shot: [`rustpg_engine::icons::files_of`].)
    let icons = rustpg_engine::icons::files_of(db, a.0, &a.1);
    let f = match a.0 {
        RefKind::Texture => db.texture(&a.1).map(|d| d.image.clone()),
        // (An item's 3D model is a file of the item's own, not a model definition.)
        RefKind::Item => {
            return db.item(&a.1).and_then(|d| d.model.as_ref()).map(|m| m.file.clone()).into_iter().filter(|f| !f.is_empty()).chain(icons).collect();
        }
        RefKind::Spell | RefKind::Achievement | RefKind::Vehicle | RefKind::Character | RefKind::Prop | RefKind::Feat | RefKind::God => return icons,
        RefKind::Sound => db.sound(&a.1).map(|d| d.file.clone()),
        RefKind::Material => {
            return db.material(&a.1).map(|d| d.files().into_iter().cloned().collect()).unwrap_or_default();
        }
        RefKind::Font => {
            return db.font(&a.1).map(|d| [d.file.clone(), d.license.clone()].into_iter().filter(|f| !f.is_empty()).collect()).unwrap_or_default();
        }
        RefKind::Model => {
            return db.model(&a.1).map(|d| d.files().filter(|f| !f.is_empty()).cloned().collect()).unwrap_or_default();
        }
        _ => None,
    };
    f.into_iter().filter(|f| !f.is_empty()).collect()
}

/// Fingerprints of the translations of an asset's own texts ([`rustpg_engine::lang::asset_texts`]) in
/// `lang`, by language: of the texts translated there (a language with none of them has none).
pub fn lang_fingerprints(db: &Database, a: &AssetRef, lang: &Translations) -> BTreeMap<String, u64> {
    if lang.is_empty() {
        return BTreeMap::new();
    }
    let mut one = Database::default();
    one.copy_from(db, a.0, &a.1);
    let texts = rustpg_engine::lang::asset_texts(&one, std::iter::empty());
    let mut out = BTreeMap::new();
    for (code, t) in lang {
        let mut text = String::new();
        for k in &texts {
            if let Some(v) = t.get(k).filter(|v| !v.is_empty()) {
                text += &format!("{k}\u{0}{v}\u{0}");
            }
        }
        if !text.is_empty() {
            out.insert(code.clone(), fnv(text.as_bytes()));
        }
    }
    out
}

/// The translations in the `lang/<code>.ron` files of a library (or project) at `root`.
pub fn lang_of(root: &Path) -> Translations {
    let mut out = Translations::new();
    for code in crate::library::lang_files(root) {
        if let Some(f) = rustpg_engine::lang::load_file(root, &code) {
            out.insert(code, f.texts);
        }
    }
    out
}

fn key(a: &AssetRef) -> String {
    format!("{}:{}", a.0.name(), a.1)
}

fn parse_key(k: &str) -> Option<AssetRef> {
    let (kind, id) = k.split_once(':')?;
    Some((RefKind::parse(kind)?, id.to_string()))
}

/// What the starter set ever shipped of one asset.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AssetHistory {
    /// Fingerprints of its definitions ([`def_fingerprint`]).
    pub defs: BTreeSet<u64>,
    /// Hashes of the contents of its files, by path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, BTreeSet<u64>>,
    /// (0.39) Fingerprints of the translations of its texts ([`lang_fingerprints`]), by language.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lang: BTreeMap<String, BTreeSet<u64>>,
}

/// Everything the starter set ever shipped (`assets/starter_history.ron`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StarterHistory {
    /// By "kind:id" (e.g. `sheet:hero`).
    pub assets: BTreeMap<String, AssetHistory>,
    /// Hashes of the trimmed texts of the script functions, by name.
    #[serde(default)]
    pub functions: BTreeMap<String, BTreeSet<u64>>,
}

impl StarterHistory {
    pub fn parse(text: &str) -> Result<StarterHistory> {
        ron::from_str(text).context("parsing the starter history")
    }

    pub fn to_ron(&self) -> Result<String> {
        rustpg_engine::project::ron_text(self)
    }

    /// Adds every asset and script function of a starter set.
    pub fn record(&mut self, b: &Bundle) {
        for a in all_assets(&b.db) {
            let h = self.assets.entry(key(&a)).or_default();
            if let Some(fp) = def_fingerprint(&b.db, &a) {
                h.defs.insert(fp);
            }
            for f in own_files(&b.db, &a) {
                if let Some(bytes) = b.files.get(&f) {
                    h.files.entry(f).or_default().insert(fnv(bytes));
                }
            }
            for (code, fp) in lang_fingerprints(&b.db, &a, &b.lang) {
                h.lang.entry(code).or_default().insert(fp);
            }
        }
        for (name, text) in &b.scripts {
            self.functions.entry(name.clone()).or_default().insert(fnv(text.trim().as_bytes()));
        }
    }

    /// Takes in everything another history knows (a pack's own, with the versions it shipped
    /// before the one at hand).
    pub fn merge(&mut self, other: &StarterHistory) {
        for (k, h) in &other.assets {
            let mine = self.assets.entry(k.clone()).or_default();
            mine.defs.extend(h.defs.iter().copied());
            for (f, hs) in &h.files {
                mine.files.entry(f.clone()).or_default().extend(hs.iter().copied());
            }
            for (code, hs) in &h.lang {
                mine.lang.entry(code.clone()).or_default().extend(hs.iter().copied());
            }
        }
        for (name, hs) in &other.functions {
            self.functions.entry(name.clone()).or_default().extend(hs.iter().copied());
        }
    }

    /// What of a starter set the history lacks ("kind:id" or "fn name"); empty = it covers it.
    pub fn missing(&self, b: &Bundle) -> Vec<String> {
        let mut probe = StarterHistory::default();
        probe.record(b);
        let mut out = Vec::new();
        for (k, h) in &probe.assets {
            let known = self.assets.get(k);
            let subsets = |mine: &BTreeMap<String, BTreeSet<u64>>, known: &BTreeMap<String, BTreeSet<u64>>| mine.iter().all(|(f, hs)| known.get(f).is_some_and(|ks| hs.is_subset(ks)));
            let ok = known.is_some_and(|k| h.defs.is_subset(&k.defs) && subsets(&h.files, &k.files) && subsets(&h.lang, &k.lang));
            if !ok {
                out.push(k.clone());
            }
        }
        for (name, hs) in &probe.functions {
            if !self.functions.get(name).is_some_and(|k| hs.is_subset(k)) {
                out.push(format!("fn {name}"));
            }
        }
        out
    }

    /// Every asset the starter set ever had.
    pub fn ids(&self) -> impl Iterator<Item = AssetRef> + '_ {
        self.assets.keys().filter_map(|k| parse_key(k))
    }

    /// Is the library's `a` (in `db`, files under `root`) a version the starter set shipped?
    pub fn untouched(&self, db: &Database, root: &Path, a: &AssetRef) -> bool {
        self.untouched_with(db, root, &lang_of(root), a)
    }

    /// [`untouched`](Self::untouched) with the library's translations `lang` ([`lang_of`]) read
    /// already: the translations of its texts the library has must be ones the starter set
    /// shipped too (none at all is untouched: the update brings them).
    pub fn untouched_with(&self, db: &Database, root: &Path, lang: &Translations, a: &AssetRef) -> bool {
        let Some(h) = self.assets.get(&key(a)) else { return false };
        if !def_fingerprint(db, a).is_some_and(|fp| h.defs.contains(&fp)) {
            return false;
        }
        let files = own_files(db, a).iter().all(|f| {
            // (A file that isn't there wasn't changed by anyone: the update brings it.)
            let Ok(bytes) = std::fs::read(root.join(f)) else { return true };
            h.files.get(f).is_some_and(|hs| hs.contains(&fnv(&bytes)))
        });
        files && lang_fingerprints(db, a, lang).iter().all(|(code, fp)| h.lang.get(code).is_some_and(|hs| hs.contains(fp)))
    }

    /// Is this text of `name` one the starter set shipped?
    fn known_function(&self, name: &str, text: &str) -> bool {
        self.functions.get(name).is_some_and(|hs| hs.contains(&fnv(text.trim().as_bytes())))
    }
}

/// The starter set as a bundle at the library's tile size.
pub fn starter_bundle(files: &LibraryFiles) -> Result<Bundle> {
    Bundle::from_files(files).context("reading the starter assets")
}

/// An asset the starter set no longer has.
#[derive(Clone, Debug, PartialEq)]
pub struct Retired {
    pub asset: AssetRef,
    /// As the starter set once shipped it (not changed by the creator).
    pub untouched: bool,
    /// Library assets that still need it (it can't be deleted while they do): assets that stay,
    /// and retired ones that can't go themselves.
    pub used_by: Vec<String>,
    /// Retired assets that use it and can go too: it is deleted only together with them.
    pub with: Vec<AssetRef>,
}

/// What an update would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StarterUpdate {
    /// In the starter set, not in the library.
    pub added: Vec<AssetRef>,
    /// Changed in the starter set; the library has an earlier starter version: replaced.
    pub updated: Vec<AssetRef>,
    /// Changed in the starter set and changed by the creator: replaced only when chosen.
    pub edited: Vec<AssetRef>,
    /// No longer in the starter set: deleted only when chosen.
    pub retired: Vec<Retired>,
}

impl StarterUpdate {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.updated.is_empty() && self.edited.is_empty() && self.retired.is_empty()
    }

    /// "added/updated/edited/retired" counts.
    pub fn counts(&self) -> String {
        format!("{}/{}/{}/{}", self.added.len(), self.updated.len(), self.edited.len(), self.retired.len())
    }
}

/// Does the library have `a` exactly as the starter set (definition, own files and the
/// translations of its texts the starter set has; `lang`: the library's)?
fn same_as_starter(lib: &Project, lang: &Translations, starter: &Bundle, a: &AssetRef) -> bool {
    lib.db.same(&starter.db, a.0, &a.1)
        && own_files(&starter.db, a).iter().all(|f| starter.files.get(f).is_some_and(|b| std::fs::read(lib.root.join(f)).ok().as_ref() == Some(b)))
        && {
            let (theirs, mine) = (lang_fingerprints(&starter.db, a, &starter.lang), lang_fingerprints(&lib.db, a, lang));
            theirs.iter().all(|(code, fp)| mine.get(code) == Some(fp))
        }
}

/// Compares the library with the starter set.
pub fn plan(lib: &Project, starter: &Bundle, history: &StarterHistory) -> StarterUpdate {
    let mut out = StarterUpdate::default();
    let lang = lang_of(&lib.root);
    for a in all_assets(&starter.db) {
        if !exists(&lib.db, &a) {
            out.added.push(a);
        } else if same_as_starter(lib, &lang, starter, &a) {
            continue;
        } else if history.untouched_with(&lib.db, &lib.root, &lang, &a) {
            out.updated.push(a);
        } else {
            out.edited.push(a);
        }
    }
    let retired: BTreeSet<AssetRef> = history.ids().filter(|a| KINDS.contains(&a.0) && exists(&lib.db, a) && !exists(&starter.db, a)).collect();
    // What still uses each: assets this update replaces by a starter version that no longer uses
    // it don't (the update runs before the deletions).
    let users: BTreeMap<AssetRef, Vec<AssetRef>> = retired
        .iter()
        .map(|a| {
            let replaced = |d: &AssetRef| out.updated.contains(d) && !starter.db.refs_of(d.0, &d.1).iter().any(|r| r == a);
            (a.clone(), dependents(&lib.db, a).into_iter().filter(|d| !replaced(d)).collect())
        })
        .collect();
    // A retired asset that something staying uses can't go; nor can one that such an asset uses
    // in turn (a sheet of an animation that a kept item still plays).
    let mut blocked: BTreeSet<AssetRef> = retired.iter().filter(|a| users[*a].iter().any(|d| !retired.contains(d))).cloned().collect();
    loop {
        let more: Vec<AssetRef> = retired.iter().filter(|a| !blocked.contains(*a) && users[*a].iter().any(|d| blocked.contains(d))).cloned().collect();
        if more.is_empty() {
            break;
        }
        blocked.extend(more);
    }
    for a in &retired {
        let used_by = users[a].iter().filter(|d| !retired.contains(*d) || blocked.contains(*d)).map(|(k, id)| format!("{} {id}", k.name())).collect();
        // Retired assets that use it and can go too: it goes only together with them.
        let mut with: Vec<AssetRef> = Vec::new();
        if !blocked.contains(a) {
            let mut todo: Vec<&AssetRef> = users[a].iter().filter(|d| retired.contains(*d)).collect();
            while let Some(d) = todo.pop() {
                if d != a && !with.contains(d) {
                    with.push(d.clone());
                    todo.extend(users[d].iter().filter(|e| retired.contains(*e)));
                }
            }
            with.sort();
        }
        out.retired.push(Retired { untouched: history.untouched_with(&lib.db, &lib.root, &lang, a), used_by, with, asset: a.clone() });
    }
    out
}

/// What an update did.
#[derive(Clone, Debug, Default)]
pub struct UpdateReport {
    /// Where the library was copied first.
    pub backup: PathBuf,
    pub added: Vec<AssetRef>,
    pub replaced: Vec<AssetRef>,
    /// Changed by the creator and kept.
    pub kept: Vec<AssetRef>,
    pub deleted: Vec<AssetRef>,
    /// Chosen for deletion but still needed: (asset, why).
    pub refused: Vec<(AssetRef, String)>,
    pub scripts_added: Vec<String>,
    pub scripts_replaced: Vec<String>,
    /// Script functions the creator changed: their version stayed.
    pub scripts_kept: Vec<String>,
    /// The languages whose `lang/<code>.ron` got the translations of the assets' texts.
    pub lang: Vec<String>,
}

impl UpdateReport {
    pub fn summary(&self) -> String {
        let names = |v: &[AssetRef]| v.iter().map(|a| a.1.clone()).collect::<Vec<_>>().join(", ");
        let mut s = format!("{} added, {} replaced", self.added.len(), self.replaced.len());
        if !self.kept.is_empty() {
            s += &format!(", kept your version of {}", names(&self.kept));
        }
        if !self.deleted.is_empty() {
            s += &format!(", deleted {}", names(&self.deleted));
        }
        for (a, why) in &self.refused {
            s += &format!(", not deleted {} ({why})", a.1);
        }
        if !self.scripts_replaced.is_empty() {
            s += &format!(", script functions updated: {}", self.scripts_replaced.join(", "));
        }
        if !self.scripts_kept.is_empty() {
            s += &format!(", kept your script functions {}", self.scripts_kept.join(", "));
        }
        if !self.lang.is_empty() {
            s += &format!(", their translations into {}", self.lang.join(", "));
        }
        if !self.backup.as_os_str().is_empty() {
            s += &format!(". Backup: {}", self.backup.display());
        }
        s
    }
}

/// `(year, month, day, hour, minute, second)` now (UTC).
pub fn utc_now() -> (i64, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month as u32, day as u32, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
}

/// Where a backup of the library folder `root` goes now (`<folder>.bak-YYYYMMDD-HHMMSS`).
pub fn backup_path(root: &Path) -> PathBuf {
    let (y, mo, d, h, mi, s) = utc_now();
    let name = root.file_name().map_or_else(|| "library".to_string(), |n| n.to_string_lossy().into_owned());
    let mut p = root.with_file_name(format!("{name}.bak-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}"));
    let mut n = 2;
    while p.exists() {
        p = root.with_file_name(format!("{name}.bak-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}-{n}"));
        n += 1;
    }
    p
}

/// Copies the library folder `root` beside itself ([`backup_path`]) before something in it is
/// replaced. Returns where.
pub fn backup(root: &Path) -> Result<PathBuf> {
    let to = backup_path(root);
    copy_dir(root, &to).context("backing up the library")?;
    Ok(to)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).with_context(|| format!("copying {}", src.display()))?;
        }
    }
    Ok(())
}

/// The starter's definitions of `wanted` (exactly those), their files, the script functions
/// they need and the translations of their texts.
fn subset(starter: &Bundle, wanted: &BTreeSet<AssetRef>) -> Bundle {
    let mut db = Database::default();
    for k in KINDS {
        for a in wanted.iter().filter(|a| a.0 == k) {
            db.copy_from(&starter.db, a.0, &a.1);
        }
    }
    let files = all_assets(&db).iter().flat_map(|a| own_files(&db, a)).filter_map(|f| starter.files.get(&f).map(|b| (f, b.clone()))).collect();
    let fns: Vec<ScriptFn> = starter.scripts.iter().map(|(name, text)| ScriptFn { name: name.clone(), params: Vec::new(), text: text.clone(), at: 0 }).collect();
    let roots: Vec<String> = all_assets(&db).iter().flat_map(|a| script_roots(&db, a)).collect();
    let needed = rustpg_engine::script_refs::needed_functions(&fns, &roots);
    let scripts = starter.scripts.iter().filter(|(n, _)| needed.contains(*n)).map(|(n, t)| (n.clone(), t.clone())).collect();
    let mut b = Bundle { name: starter.name.clone(), tile_size: starter.tile_size, db, files, scripts, lang: starter.lang.clone(), every_language: false };
    b.prune_lang();
    b
}

/// Applies an update to the library `lib` (a backup of its folder first): adds the new
/// assets, replaces the updated ones and those of `take_edited`, deletes `delete` (refusing
/// those other assets still need), and saves the definitions.
pub fn apply(lib: &mut Project, starter: &Bundle, plan: &StarterUpdate, history: &StarterHistory, take_edited: &[AssetRef], delete: &[AssetRef]) -> Result<UpdateReport> {
    let backup = backup_path(&lib.root);
    copy_dir(&lib.root, &backup).context("backing up the library")?;
    let mut report = apply_in_place(lib, starter, plan, history, take_edited, delete, true)?;
    lib.save_defs()?;
    report.backup = backup;
    Ok(report)
}

/// [`apply`] without the copy of the folder and without saving the definitions (the caller
/// keeps what is overwritten some other way and saves when it does: [`UpdateReport::backup`]
/// stays empty). Files are written right away. The translations of the assets' texts go into
/// every language they come in when `library` (a library has no languages of its own), else
/// into those the project `lib` has.
pub fn apply_in_place(lib: &mut Project, starter: &Bundle, plan: &StarterUpdate, history: &StarterHistory, take_edited: &[AssetRef], delete: &[AssetRef], library: bool) -> Result<UpdateReport> {
    let mut report = UpdateReport::default();
    let take: BTreeSet<AssetRef> = take_edited.iter().filter(|a| plan.edited.contains(a)).cloned().collect();
    report.kept = plan.edited.iter().filter(|a| !take.contains(*a)).cloned().collect();
    let wanted: BTreeSet<AssetRef> = plan.added.iter().chain(&plan.updated).chain(&take).cloned().collect();
    let mut sub = subset(starter, &wanted);
    sub.every_language = library;
    // Script functions the creator changed stay as they are.
    let mine: BTreeMap<String, String> = crate::library::read_scripts(&lib.root).into_iter().map(|f| (f.name, f.text)).collect();
    sub.scripts.retain(|name, text| match mine.get(name) {
        Some(t) if t.trim() != text.trim() && !history.known_function(name, t) => {
            report.scripts_kept.push(name.clone());
            false
        }
        _ => true,
    });
    let merged = sub.replace_into(&mut lib.db, &lib.root)?;
    report.added = merged.added;
    report.replaced = merged.replaced;
    report.scripts_added = merged.scripts_added;
    report.scripts_replaced = merged.scripts_replaced;
    report.lang = merged.lang;
    // Deletions: all together (they may need each other), else one by one.
    let chosen: Vec<AssetRef> = delete.iter().filter(|a| plan.retired.iter().any(|r| &r.asset == *a) && exists(&lib.db, a)).cloned().collect();
    if !chosen.is_empty() {
        if remove_assets(lib, &chosen).is_ok() {
            report.deleted = chosen;
        } else {
            for a in chosen {
                match remove_assets(lib, std::slice::from_ref(&a)) {
                    Ok(()) => report.deleted.push(a),
                    Err(e) => report.refused.push((a, format!("{e:#}"))),
                }
            }
        }
    }
    Ok(report)
}

/// "texture hero" for messages.
pub fn label(a: &AssetRef) -> String {
    format!("{} {}", kind_label(a.0).to_lowercase(), a.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::defs::{ItemDef, Ranged, TextureDef, Weapon};
    use rustpg_engine::events::{Action, Trigger, TriggerOn};
    use rustpg_engine::imageio::Rgba;
    use rustpg_engine::project::ProjectConfig;

    fn png(c: [u8; 4]) -> Vec<u8> {
        let mut img = Rgba::new(32, 16);
        img.px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = c);
        img.encode().unwrap()
    }

    fn item(id: &str, name: &str) -> ItemDef {
        ItemDef { id: id.into(), name: name.into(), ..Default::default() }
    }

    fn starter(colour: [u8; 4], items: Vec<ItemDef>, script: &str) -> Bundle {
        let db = Database { textures: vec![TextureDef { id: "items".into(), image: "textures/items.png".into(), frame_w: 16, frame_h: 16, ..Default::default() }], items, ..Default::default() };
        Bundle { name: "starter".into(), tile_size: rustpg_engine::project::TILE_SIZE, db, files: [("textures/items.png".to_string(), png(colour))].into(), scripts: [("arrows_used".to_string(), format!("fn arrows_used() {{ say(\"{script}\"); }}"))].into(), ..Default::default() }
    }

    fn arrows(name: &str) -> ItemDef {
        ItemDef { on_use: vec![Trigger { actions: vec![Action::RunScript { function: "arrows_used".into() }], ..Trigger::new(TriggerOn::Interact) }], ..item("arrows", name) }
    }

    #[test]
    fn updates_replace_untouched_assets_and_ask_for_the_rest() {
        let a = |k: RefKind, id: &str| (k, id.to_string());
        // The starter set the library was made from, and the next one: the arrows, their picture
        // and script changed, the gem changed, the relic and the charm were dropped, a shield is new.
        let v1 = starter([255, 0, 0, 255], vec![arrows("Arrows"), item("bow", "Bow"), item("gem", "Gem"), item("relic", "Relic"), item("charm", "Charm")], "v1");
        let v2 = starter([0, 0, 255, 255], vec![arrows("Sharp arrows"), item("bow", "Bow"), item("gem", "Shiny gem"), item("shield", "Shield")], "v2");
        let mut history = StarterHistory::default();
        history.record(&v1);
        history.record(&v2);
        assert!(history.missing(&v2).is_empty());
        assert!(!history.missing(&starter([1, 2, 3, 255], vec![], "v3")).is_empty(), "a new picture and script aren't covered");

        let root = std::env::temp_dir().join(format!("rustpg_starter_update_{}", std::process::id())).join("library");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        v1.clone().merge_into(&mut lib.db, &root).unwrap();
        // The creator renamed the gem and the charm, made a bow that shoots relics, and changed
        // the arrows' script.
        lib.db.items.iter_mut().find(|d| d.id == "gem").unwrap().name = "My gem".into();
        lib.db.items.iter_mut().find(|d| d.id == "charm").unwrap().name = "My charm".into();
        let mut relic_bow = item("relic_bow", "Relic bow");
        relic_bow.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: "relic".into(), long_range: 0.0 }));
        lib.db.items.push(relic_bow);
        lib.save_config().unwrap();
        lib.save_defs().unwrap();
        let script = root.join("scripts").join(crate::library::LIBRARY_SCRIPT);
        let src = std::fs::read_to_string(&script).unwrap();
        std::fs::write(&script, src.replace("say(\"v1\")", "say(\"mine\")")).unwrap();

        let p = plan(&lib, &v2, &history);
        assert_eq!(p.added, [a(RefKind::Item, "shield")]);
        assert_eq!(p.updated, [a(RefKind::Texture, "items"), a(RefKind::Item, "arrows")]);
        assert_eq!(p.edited, [a(RefKind::Item, "gem")]);
        let retired: Vec<(&str, bool, usize)> = p.retired.iter().map(|r| (r.asset.1.as_str(), r.untouched, r.used_by.len())).collect();
        assert_eq!(retired, [("charm", false, 0), ("relic", true, 1)]);

        let report = apply(&mut lib, &v2, &p, &history, &[], &[a(RefKind::Item, "charm"), a(RefKind::Item, "relic")]).unwrap();
        assert!(report.backup.join("defs/items.ron").exists(), "backed up first");
        let name = |id: &str| lib.db.item(id).map(|d| d.name.clone());
        assert_eq!(name("arrows").as_deref(), Some("Sharp arrows"));
        assert_eq!(name("shield").as_deref(), Some("Shield"));
        assert_eq!(name("gem").as_deref(), Some("My gem"), "kept: not chosen");
        assert_eq!(name("charm"), None, "deleted");
        assert_eq!(name("relic").as_deref(), Some("Relic"), "still used by the relic bow");
        assert_eq!(report.refused.len(), 1);
        assert_eq!(std::fs::read(root.join("textures/items.png")).unwrap(), png([0, 0, 255, 255]));
        assert_eq!(report.scripts_kept, ["arrows_used"]);
        assert!(std::fs::read_to_string(&script).unwrap().contains("say(\"mine\")"), "the creator's function stays");
        // Saved: a fresh load sees the same; only the open questions remain.
        let lib = Project::load(&root).unwrap();
        let p = plan(&lib, &v2, &history);
        assert!(p.added.is_empty() && p.updated.is_empty());
        assert_eq!(p.edited, [a(RefKind::Item, "gem")]);
        assert_eq!(p.retired.len(), 1);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn an_items_own_model_file_comes_and_goes_with_the_item() {
        use rustpg_engine::defs::ItemModel;
        let a = |k: RefKind, id: &str| (k, id.to_string());
        let sword = |name: &str| ItemDef { model: Some(ItemModel::new("models/sword.glb")), ..item("sword", name) };
        let with = |name: &str, model: &[u8]| {
            let mut b = starter([255, 0, 0, 255], vec![sword(name)], "v1");
            b.files.insert("models/sword.glb".into(), model.to_vec());
            b
        };
        let (v1, v2) = (with("Sword", b"blade"), with("Sword", b"a better blade"));
        assert_eq!(own_files(&v1.db, &a(RefKind::Item, "sword")), ["models/sword.glb"]);
        let mut history = StarterHistory::default();
        history.record(&v1);
        history.record(&v2);
        let root = std::env::temp_dir().join(format!("rustpg_starter_item_model_{}", std::process::id())).join("library");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        lib.save_config().unwrap();
        // An empty library takes the starter as an update: the sword comes with its model file.
        let p = plan(&lib, &v1, &history);
        assert!(p.added.contains(&a(RefKind::Item, "sword")));
        apply(&mut lib, &v1, &p, &history, &[], &[]).unwrap();
        assert_eq!(std::fs::read(root.join("models/sword.glb")).unwrap(), b"blade");
        assert!(plan(&lib, &v1, &history).is_empty());
        // The model alone changed in the starter: the item is updated, its file replaced.
        let p = plan(&lib, &v2, &history);
        assert_eq!(p.updated, [a(RefKind::Item, "sword")]);
        apply(&mut lib, &v2, &p, &history, &[], &[]).unwrap();
        assert_eq!(std::fs::read(root.join("models/sword.glb")).unwrap(), b"a better blade");
        // A model the creator replaced is theirs: asked about, not overwritten.
        std::fs::write(root.join("models/sword.glb"), b"my own blade").unwrap();
        let p = plan(&lib, &v1, &history);
        assert_eq!((p.updated.len(), p.edited.as_slice()), (0, [a(RefKind::Item, "sword")].as_slice()));
        // A model file that is missing (libraries written before this was looked after) is brought back.
        std::fs::remove_file(root.join("models/sword.glb")).unwrap();
        let p = plan(&lib, &v2, &history);
        assert_eq!(p.updated, [a(RefKind::Item, "sword")]);
        apply(&mut lib, &v2, &p, &history, &[], &[]).unwrap();
        assert_eq!(std::fs::read(root.join("models/sword.glb")).unwrap(), b"a better blade");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn chosen_edited_assets_take_the_starter_version() {
        let v1 = starter([255, 0, 0, 255], vec![item("gem", "Gem")], "v1");
        let v2 = starter([255, 0, 0, 255], vec![item("gem", "Shiny gem")], "v1");
        let mut history = StarterHistory::default();
        history.record(&v1);
        history.record(&v2);
        let root = std::env::temp_dir().join(format!("rustpg_starter_take_{}", std::process::id())).join("lib");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        v1.clone().merge_into(&mut lib.db, &root).unwrap();
        lib.db.items[0].name = "My gem".into();
        let p = plan(&lib, &v2, &history);
        assert_eq!(p.edited.len(), 1);
        let r = apply(&mut lib, &v2, &p, &history, &p.edited.clone(), &[]).unwrap();
        assert_eq!(lib.db.item("gem").unwrap().name, "Shiny gem");
        assert_eq!(r.replaced.len(), 1);
        assert!(plan(&lib, &v2, &history).is_empty());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn retired_assets_used_only_by_replaced_versions_can_go() {
        let a = |k: RefKind, id: &str| (k, id.to_string());
        // v1's bow shoots relics; v2's bow shoots nothing and the relic is gone.
        let mut bow = item("bow", "Bow");
        bow.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: "relic".into(), long_range: 0.0 }));
        let v1 = starter([255, 0, 0, 255], vec![bow.clone(), item("relic", "Relic")], "v1");
        bow.weapon.as_mut().unwrap().ranged.as_mut().unwrap().ammo.clear();
        let v2 = starter([255, 0, 0, 255], vec![bow], "v1");
        let mut history = StarterHistory::default();
        history.record(&v1);
        history.record(&v2);
        let root = std::env::temp_dir().join(format!("rustpg_starter_replaced_{}", std::process::id())).join("lib");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        v1.clone().merge_into(&mut lib.db, &root).unwrap();
        let p = plan(&lib, &v2, &history);
        assert_eq!(p.updated, [a(RefKind::Item, "bow")]);
        assert!(p.retired.iter().all(|r| r.used_by.is_empty()), "the bow that used the relic is replaced: {:?}", p.retired);
        let r = apply(&mut lib, &v2, &p, &history, &[], &[a(RefKind::Item, "relic")]).unwrap();
        assert!(r.refused.is_empty() && lib.db.item("relic").is_none());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    /// A retired asset that only other retired ones use goes only with them; one that a retired
    /// asset uses which itself has to stay (something kept uses it) stays too, and says why.
    #[test]
    fn retired_assets_go_together_or_stay_with_what_still_needs_them() {
        let a = |k: RefKind, id: &str| (k, id.to_string());
        let shooting = |id: &str, ammo: &str| {
            let mut d = item(id, id);
            d.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: ammo.into(), long_range: 0.0 }));
            d
        };
        // v1: a bow that shoots relics; v2 has neither.
        let v1 = starter([255, 0, 0, 255], vec![shooting("bow", "relic"), item("relic", "Relic")], "v1");
        let v2 = starter([255, 0, 0, 255], vec![], "v1");
        let mut history = StarterHistory::default();
        history.record(&v1);
        history.record(&v2);
        let root = std::env::temp_dir().join(format!("rustpg_starter_together_{}", std::process::id())).join("lib");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        v1.clone().merge_into(&mut lib.db, &root).unwrap();
        lib.save_config().unwrap();
        lib.save_defs().unwrap();
        let p = plan(&lib, &v2, &history);
        let of = |id: &str| p.retired.iter().find(|r| r.asset.1 == id).unwrap().clone();
        // Both can go; the relic only with the bow that shoots it.
        assert!(of("bow").used_by.is_empty() && of("bow").with.is_empty());
        assert_eq!((of("relic").used_by.len(), of("relic").with.clone()), (0, vec![a(RefKind::Item, "bow")]));
        // A sling of the creator's that shoots bows: the bow stays, and so does the relic it shoots.
        lib.db.items.push(shooting("sling", "bow"));
        let p = plan(&lib, &v2, &history);
        let of = |id: &str| p.retired.iter().find(|r| r.asset.1 == id).unwrap().clone();
        assert_eq!(of("bow").used_by, ["item sling"]);
        assert_eq!((of("relic").used_by.clone(), of("relic").with.len()), (vec!["item bow".to_string()], 0));
        // Deleted together (without the sling), nothing is refused.
        lib.db.items.retain(|d| d.id != "sling");
        let p = plan(&lib, &v2, &history);
        let r = apply(&mut lib, &v2, &p, &history, &[], &[a(RefKind::Item, "relic"), a(RefKind::Item, "bow")]).unwrap();
        assert!(r.refused.is_empty() && lib.db.item("relic").is_none() && lib.db.item("bow").is_none(), "{:?}", r.refused);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    /// Translations are part of an asset: new ones come with the update (into every language of
    /// the library), and an asset whose translation the creator changed is theirs to decide.
    #[test]
    fn translations_come_with_the_update() {
        let a = |id: &str| (RefKind::Item, id.to_string());
        let de = |pairs: &[(&str, &str)]| -> Translations { [("de".to_string(), pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())].into() };
        let v1 = starter([255, 0, 0, 255], vec![item("bow", "Bow"), item("gem", "Gem")], "v1");
        let v2 = Bundle { lang: de(&[("Bow", "Bogen"), ("Gem", "Edelstein")]), ..v1.clone() };
        let mut history = StarterHistory::default();
        history.record(&v1);
        assert_eq!(history.missing(&v2), ["item:bow", "item:gem"], "the translations are new to the history");
        history.record(&v2);
        assert!(history.missing(&v2).is_empty());

        let root = std::env::temp_dir().join(format!("rustpg_starter_lang_{}", std::process::id())).join("library");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&root).unwrap();
        let mut lib = Project { root: root.clone(), config: ProjectConfig::new("Asset library"), db: Database::default() };
        v1.clone().merge_into(&mut lib.db, &root).unwrap();
        // The creator translated the gem differently.
        let mine = rustpg_engine::lang::LangFile { name: "Deutsch".into(), texts: de(&[("Gem", "Juwel")]).remove("de").unwrap(), ..Default::default() };
        rustpg_engine::project::write_ron(&root.join("lang/de.ron"), &mine).unwrap();
        let plan = plan(&lib, &v2, &history);
        assert_eq!((plan.updated.clone(), plan.edited.clone()), (vec![a("bow")], vec![a("gem")]));
        let report = apply_in_place(&mut lib, &v2, &plan, &history, &[], &[], true).unwrap();
        assert_eq!(report.lang, ["de"]);
        let got = rustpg_engine::lang::load_file(&root, "de").unwrap().texts;
        assert_eq!((got["Bow"].as_str(), got["Gem"].as_str()), ("Bogen", "Juwel"), "the creator's translation stays");
        assert!(plan_is_settled(&lib, &v2, &history, &[a("gem")]));
        // Taken after all: the starter's translation replaces theirs.
        let plan = super::plan(&lib, &v2, &history);
        apply_in_place(&mut lib, &v2, &plan, &history, &[a("gem")], &[], true).unwrap();
        assert_eq!(rustpg_engine::lang::load_file(&root, "de").unwrap().texts["Gem"], "Edelstein");
        assert!(super::plan(&lib, &v2, &history).is_empty());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    /// Nothing left to update but `edited`.
    fn plan_is_settled(lib: &Project, starter: &Bundle, history: &StarterHistory, edited: &[AssetRef]) -> bool {
        let p = plan(lib, starter, history);
        p.added.is_empty() && p.updated.is_empty() && p.edited == edited
    }

    #[test]
    fn backups_get_a_dated_name() {
        let p = backup_path(Path::new("/tmp/x/library"));
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("library.bak-20") && name.len() == "library.bak-YYYYMMDD-HHMMSS".len(), "{name}");
    }
}
