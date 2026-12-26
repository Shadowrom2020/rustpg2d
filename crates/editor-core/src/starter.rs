//! The starter asset library: not built into the editor, but a pack of its own
//! (`rustpg.starter`, the release's `rustpg-starter-library-X.Y.Z.rpgpack`).
//!
//! Where it comes from, in this order:
//! 1. `RUSTPG_STARTER_PACK=<file>` (tests; `installed` = only the installed pack, to test
//!    installing);
//! 2. repository mode: the folder `assets/starter_library` of the checkout;
//! 3. the pack installed in `<data>/rustpg/starter/` (the folder beside the asset library);
//! 4. a development build: the folder in the source tree it was built from, when it is there.
//!
//! A new asset library is filled with it once, as an install of the pack ([`open_library`]);
//! a library an editor before 0.41.0 filled is offered it whole, as a pack not installed; one of 0.41.0 to
//! 0.44.0 keeps its record, under the pack's present id. From then on
//! its new and changed assets come only as the pack's update, which the creator sees first:
//! the Library tab's packs (`crates/studio/src/packspage.rs`) offer it, and the editor says
//! once when it has a newer one ([`news`]). Without one installed the Library tab offers *Take
//! the one this editor has* ([`current`]) or *Download it* ([`fetch`]: the pack of the editor's
//! own version from its release, checked against its `SHA256SUMS`); a starter library file
//! picked with *From a file…* is read as a pack too.

use std::collections::BTreeSet;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use rustpg_content::library;
use rustpg_content::packs::{self, Pack, PackManifest};
use rustpg_engine::project::Project;

/// The folder the starter library is made from, in the source tree.
const SOURCE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/starter_library");
/// Its history beside it.
const SOURCE_HISTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/starter_history.ron");
/// The installed pack's file name (one pack: installing replaces it).
const INSTALLED: &str = "starter-library.rpgpack";
/// Where releases are downloaded from (`RUSTPG_STARTER_URL` replaces it, without the trailing
/// `/v<version>`… : the folder that holds `SHA256SUMS` and the pack).
const RELEASES: &str = "https://github.com/Shadowrom2020/rustpg2d/releases/download";

/// Where a starter library came from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// `RUSTPG_STARTER_PACK`.
    Env(PathBuf),
    /// The checkout's folder (repository mode, or a development build).
    Folder(PathBuf),
    /// The installed pack.
    Installed(PathBuf),
}

/// A loaded starter library.
pub struct Starter {
    pub pack: Arc<Pack>,
    pub source: Source,
}

impl Starter {
    /// Its version ("0.36.0").
    pub fn version(&self) -> &str {
        &self.pack.manifest.version
    }

    /// "0.24.0 (installed)", for messages and `status`.
    pub fn describe(&self) -> String {
        format!("{} ({})", self.version(), source_word(&self.source))
    }
}

impl Source {
    /// "file", "source folder", "installed".
    pub fn word(&self) -> &'static str {
        source_word(self)
    }
}

fn source_word(s: &Source) -> &'static str {
    match s {
        Source::Env(_) => "file",
        Source::Folder(_) => "source folder",
        Source::Installed(_) => "installed",
    }
}

/// The loaded starter library (`None` inside: looked for, none there).
static CURRENT: Mutex<Option<Option<Arc<Starter>>>> = Mutex::new(None);
/// Where it is and its version, without reading it all (`None` inside: looked for, none there).
static FOUND: Mutex<Option<Option<(Source, String)>>> = Mutex::new(None);

/// The folder the installed pack lives in: `starter/` beside the asset library.
pub fn install_dir() -> PathBuf {
    let lib = library::library_dir();
    lib.parent().map_or_else(|| PathBuf::from("starter"), |p| p.join("starter"))
}

/// The installed starter file.
fn installed_path() -> Option<PathBuf> {
    Some(install_dir().join(INSTALLED)).filter(|p| p.is_file())
}

/// The starter pack in the file at `path`.
fn read_pack(path: &Path) -> Result<Pack> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let pack = Pack::from_bytes(&bytes).with_context(|| format!("reading {}", path.display()))?;
    is_starter(&pack.manifest).with_context(|| path.display().to_string())?;
    Ok(pack)
}

/// Only the manifest of the starter pack in the file at `path` (cheap for a pack).
fn read_manifest(path: &Path) -> Result<PackManifest> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let m = Pack::manifest_of(&bytes).with_context(|| format!("reading {}", path.display()))?;
    is_starter(&m)?;
    Ok(m)
}

fn is_starter(m: &PackManifest) -> Result<()> {
    // (An older one first: it says so, whatever its id was.)
    m.fits()?;
    if m.id != packs::STARTER_ID {
        bail!("{} is no starter library (it is the pack {})", m.title, m.id);
    }
    Ok(())
}

/// A development build's version of its source folder.
fn dev_version() -> String {
    format!("{}-dev", env!("CARGO_PKG_VERSION"))
}

fn read_folder(dir: &Path, history: &Path) -> Result<Pack> {
    packs::starter_from_dir(dir, history, &dev_version())
}

/// Where the starter library is, in the order above (nothing is read but a file's manifest).
fn locate() -> Option<(Source, String)> {
    let env = std::env::var_os("RUSTPG_STARTER_PACK").map(PathBuf::from);
    let only_installed = env.as_deref() == Some(Path::new("installed"));
    if let Some(p) = env.filter(|_| !only_installed) {
        return match read_manifest(&p) {
            Ok(m) => Some((Source::Env(p), m.version)),
            Err(e) => {
                rustpg_engine::say!(Starter, "RUSTPG_STARTER_PACK: {e:#}");
                None
            }
        };
    }
    if !only_installed {
        if let Some(root) = crate::repo_mode::root() {
            let dir = root.join(crate::repo_mode::STARTER);
            if dir.join("project.ron").is_file() {
                return Some((Source::Folder(dir), dev_version()));
            }
        }
    }
    if let Some(installed) = installed_path() {
        match read_manifest(&installed) {
            Ok(m) => return Some((Source::Installed(installed), m.version)),
            Err(e) => rustpg_engine::say!(Starter, "the installed starter library can't be used: {e:#}"),
        }
    }
    let dir = Path::new(SOURCE_DIR);
    if !only_installed && dir.join("project.ron").is_file() {
        return Some((Source::Folder(dir.to_path_buf()), dev_version()));
    }
    None
}

/// Where the starter library is and its version, without reading all of it (`None`: none).
pub fn found() -> Option<(Source, String)> {
    let mut f = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if f.is_none() {
        *f = Some(locate());
    }
    f.clone().flatten()
}

fn load() -> Option<Starter> {
    let (source, _) = found()?;
    let pack = match &source {
        Source::Env(p) | Source::Installed(p) => read_pack(p),
        // (The history lies beside the folder: `assets/starter_history.ron`.)
        Source::Folder(dir) => read_folder(dir, &dir.parent().map_or_else(|| PathBuf::from(SOURCE_HISTORY), |p| p.join("starter_history.ron"))),
    };
    match pack {
        Ok(pack) => Some(Starter { pack: Arc::new(pack), source }),
        Err(e) => {
            rustpg_engine::say!(Starter, "{e:#}");
            None
        }
    }
}

/// The starter library, read once (`None`: none was found). Reading it takes a while (the
/// Library tab does it on a thread).
pub fn current() -> Option<Arc<Starter>> {
    let mut c = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if c.is_none() {
        *c = Some(load().map(Arc::new));
    }
    c.clone().flatten()
}

/// For `status`: `none`, or the version and where it came from.
pub fn status() -> String {
    found().map_or_else(|| "none".to_string(), |(s, v)| format!("{v}({})", source_word(&s).replace(' ', "")))
}

/// Opens the asset library at `dir`. A new one is filled with the starter library: the pack is
/// installed into it, as any pack is (listed, *came with the editor*, updated like the others).
/// A library an editor before 0.41.0 filled (no engine version in its `project.ron`) is offered
/// the starter library whole: its record of the starter is taken out (its assets stay), so the
/// Library tab offers the pack as not installed, and that is said once ([`news`]). One of 0.41.0
/// to 0.44.0 recorded the starter under its old id: it is taken over under the present one
/// (`packs::take_over_starter`), so its update is offered. Nothing else
/// comes into a library by itself. (The starter's own source folder, opened as the library in
/// repository mode, is left alone.)
pub fn open_library(dir: &Path) -> Result<Project> {
    let starter = !crate::repo_mode::is_starter_source(dir);
    open_library_with(dir, &|| if starter { current() } else { None })
}

/// [`open_library`] with the starter library `starter` gives (asked only when it is needed).
pub(crate) fn open_library_with(dir: &Path, starter: &dyn Fn() -> Option<Arc<Starter>>) -> Result<Project> {
    let new = !dir.join("project.ron").exists();
    let older = !new && rustpg_engine::project::made_before_045(dir);
    let whole = older && rustpg_engine::project::library_before_041(dir);
    let mut lib = library::open_library(dir)?;
    if new {
        if let Some(s) = starter() {
            match crate::packs::install_into(&mut lib, &s.pack, crate::packs::SameId::Keep, crate::packs::CAME_WITH_EDITOR, &|_| Ok(())) {
                Ok(said) => rustpg_engine::say!(Starter, "a new asset library at {}: {said}", dir.display()),
                Err(e) => rustpg_engine::say!(Starter, "filling the new asset library with the starter library: {e}"),
            }
        }
    } else if whole {
        match crate::packs::forget_starter(dir) {
            Ok(had) => rustpg_engine::say!(Starter, "the asset library {} was filled by a version before 0.41.0{}: the starter library is offered whole", dir.display(), if had { " (its starter record taken out)" } else { "" }),
            Err(e) => rustpg_engine::say!(Starter, "{e}"),
        }
        lib.save_config()?;
        OLDER.lock().unwrap_or_else(|e| e.into_inner()).insert(dir.to_path_buf());
    } else if older {
        match crate::packs::take_over_starter(dir) {
            Ok(had) => rustpg_engine::say!(Starter, "the asset library {} was written by a version before 0.45.0{}", dir.display(), if had { ": its starter library is known under its present id" } else { "" }),
            Err(e) => rustpg_engine::say!(Starter, "{e}"),
        }
        lib.save_config()?;
    }
    Ok(lib)
}

/// What is said once when the editor has a newer starter library than the asset library at
/// `dir` has installed (`crate::packs::starter_news`); `None` otherwise.
pub fn news(dir: &Path) -> Option<String> {
    if crate::repo_mode::is_starter_source(dir) {
        return None;
    }
    let (_, version) = found()?;
    older_news(dir, &version).or_else(|| crate::packs::starter_news(dir, &version))
}

/// The libraries [`open_library`] found filled by a version before 0.41.0 and not told of yet.
static OLDER: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// What is said once about a library of a version before 0.41.0 that was just opened (the
/// starter library `version` is offered to it whole); `None` otherwise.
pub(crate) fn older_news(dir: &Path, version: &str) -> Option<String> {
    if !OLDER.lock().unwrap_or_else(|e| e.into_inner()).remove(dir) {
        return None;
    }
    Some(format!("Your asset library was filled by a version of R(ust)PG before 0.41.0. The Library tab (Packs and sources) offers this editor's starter library {version} whole: your own assets stay, and starter assets you changed are replaced only if you choose so."))
}

/// The official source of packs: the index the release of this editor's version publishes
/// beside its starter library (`xtask dist` writes it). `RUSTPG_STARTER_URL` moves it with the
/// starter download (a folder works too).
pub fn official_index() -> String {
    let base = release_url(env!("CARGO_PKG_VERSION"));
    if base.contains("://") {
        format!("{base}/{}", packs::INDEX_FILE)
    } else {
        base
    }
}

/// The base address of the release downloads of `version`.
fn release_url(version: &str) -> String {
    match std::env::var("RUSTPG_STARTER_URL") {
        Ok(u) if !u.is_empty() => u.trim_end_matches('/').to_string(),
        _ => format!("{RELEASES}/v{version}"),
    }
}

/// The starter library file of this editor's version, fetched from its release and checked
/// against the release's `SHA256SUMS` (nothing is installed: the bytes are a pack to look at).
/// `progress` is told the bytes so far and the whole (0: not known).
pub fn fetch(progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>> {
    download(env!("CARGO_PKG_VERSION"), progress)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(std::time::Duration::from_secs(20))).http_status_as_error(false).build().into()
}

/// Fetches the starter library of `version` and checks it against the release's `SHA256SUMS`.
fn download(version: &str, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>> {
    let base = release_url(version);
    let name = packs::starter_file_name(version);
    let get = |url: &str| -> Result<ureq::http::Response<ureq::Body>> {
        let resp = agent().get(url).call().map_err(|e| anyhow::anyhow!("can't reach {url}: {e}"))?;
        match resp.status().as_u16() {
            200 => Ok(resp),
            404 => bail!("R(ust)PG {version} has no starter library download ({url} doesn't exist): load the file instead"),
            s => bail!("{url} answered {s}"),
        }
    };
    let sums = get(&format!("{base}/SHA256SUMS"))?.body_mut().with_config().limit(1 << 20).read_to_string().context("reading SHA256SUMS")?;
    let Some(want) = rustpg_content::starter_pack::sum_for(&sums, &name) else { bail!("SHA256SUMS of R(ust)PG {version} lists no {name}") };
    let mut resp = get(&format!("{base}/{name}"))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0u64);
    let mut reader = resp.body_mut().with_config().limit(1 << 30).reader();
    let mut bytes = Vec::with_capacity(total as usize);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = std::io::Read::read(&mut reader, &mut buf).context("downloading the starter library")?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        progress(bytes.len() as u64, total);
    }
    let got = rustpg_engine::hash::hex(&rustpg_engine::hash::sha256(&bytes));
    if got != want {
        bail!("the downloaded starter library is damaged (its SHA-256 doesn't match the release's): try again");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_development_build_finds_the_source_folder() {
        // (Tests run in the checkout: the folder is there, and it is a library.)
        let s = current().expect("the starter library");
        assert_eq!(s.pack.manifest.id, packs::STARTER_ID);
        assert!(s.pack.assets.db.character("hero").is_some());
        assert!(s.pack.history.as_deref().is_some_and(|h| !h.is_empty()));
        assert_eq!(found().map(|f| f.1), Some(s.version().to_string()));
    }

    #[test]
    fn starter_history_covers_the_starter() {
        use rustpg_content::starter_update::StarterHistory;
        let s = current().expect("the starter library (the source folder)");
        let h = StarterHistory::parse(s.pack.history.as_deref().unwrap_or_default()).unwrap();
        let missing = h.missing(&s.pack.assets);
        assert!(missing.is_empty(), "assets/starter_history.ron lacks {missing:?}: run `cargo run -p rustpg-editor-core --example starter_history`");
    }

    #[test]
    fn every_file_of_the_starter_belongs_to_an_asset() {
        // An update writes an asset's own files: a file an asset uses without owning it
        // would never reach a library that takes the starter as a pack.
        use rustpg_content::library::{all_assets, asset_files};
        use rustpg_content::starter_update::own_files;
        let s = current().expect("the starter library (the source folder)");
        let b = &s.pack.assets;
        let owned: std::collections::BTreeSet<String> = all_assets(&b.db).iter().flat_map(|a| own_files(&b.db, a)).collect();
        let lost: Vec<String> = asset_files(&b.db).into_iter().filter(|f| !owned.contains(f)).collect();
        assert!(lost.is_empty(), "files no asset owns (starter_update::own_files): {lost:?}");
        let absent: Vec<&String> = owned.iter().filter(|f| !b.files.contains_key(*f)).collect();
        assert!(absent.is_empty(), "the starter library lacks files its assets name: {absent:?}");
    }
}
