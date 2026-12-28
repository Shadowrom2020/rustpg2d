//! Native file dialogs (non-blocking) and project/asset file helpers.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use rustpg_engine::defs::Database;
use rustpg_engine::map::{Map, Zone, ZoneKind};
use rustpg_engine::project::{Project, ProjectConfig};

fn to_slash(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Returns `file`'s path relative to the project root. Files outside the project are
/// copied into `<root>/<subdir>/` first (never overwriting a different file).
pub fn import_asset(root: &Path, file: &Path, subdir: &str) -> Result<String> {
    let root_c = root.canonicalize().context("project folder")?;
    let file_c = file.canonicalize().with_context(|| format!("reading {}", file.display()))?;
    if let Ok(rel) = file_c.strip_prefix(&root_c) {
        return Ok(to_slash(rel));
    }
    let dir = root_c.join(subdir);
    std::fs::create_dir_all(&dir)?;
    let name = file_c.file_name().context("file has no name")?;
    let stem = Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let data = std::fs::read(&file_c)?;
    let mut dest = dir.join(name);
    let mut n = 2;
    while dest.exists() && std::fs::read(&dest)? != data {
        dest = dir.join(format!("{stem}_{n}{ext}"));
        n += 1;
    }
    let rel = to_slash(dest.strip_prefix(&root_c)?);
    if !dest.exists() {
        crate::files::write_file(&dest, &data)?;
        // (By the path the project reads it at.)
        rustpg_engine::sys::file_changed(&root.join(&rel));
    }
    Ok(rel)
}

/// Writes a file of the project (or of the library) whole or not at all: beside it first, then over it, so a full disk or
/// a crash leaves the old file as it was (its folder is made). Everything the editor writes into a project goes through
/// this or through the engine's own writers of definitions and maps ([`rustpg_engine::sys::write`]); a plain
/// `std::fs::write` says why in a comment beginning `(Plain:` (test `project_files_are_written_whole`). A file the game
/// loads needs [`rustpg_engine::sys::file_changed`] after it.
pub fn write_file(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    rustpg_engine::sys::write_synced(path.as_ref(), data.as_ref())
}

/// Creates an empty project (config, empty definitions, one map outdoors (day and night) with a
/// spawn point, a script file). Experience and levels are on in it (a project file without the
/// setting keeps them off: older projects stay as they were).
pub fn create_project(dir: &Path) -> Result<()> {
    if dir.join("project.ron").exists() {
        bail!("{} already contains a project", dir.display());
    }
    let has_files = std::fs::read_dir(dir).map(|mut it| it.any(|e| e.is_ok_and(|e| !e.file_name().to_string_lossy().starts_with('.')))).unwrap_or(false);
    if has_files {
        bail!("{} is not empty; choose (or create) an empty folder for the new project", dir.display());
    }
    std::fs::create_dir_all(dir)?;
    let name = dir.file_name().map_or("New project".into(), |n| n.to_string_lossy().into_owned());
    let project = Project {
        root: dir.to_path_buf(),
        config: ProjectConfig {
            inventory_size: 24,
            progression: rustpg_engine::progression::Progression { enabled: true, ..Default::default() },
            ..ProjectConfig::new(&name)
        },
        db: Database::default(),
    };
    project.save_config()?;
    project.save_defs()?;
    let mut map = Map::new("start", 40, 30);
    // (Outdoors, with day and night as the clock goes: a map's own default is always bright.)
    map.lighting.mode = rustpg_engine::map::LightMode::Outdoor;
    let uid = map.alloc_uid();
    map.zones.push(Zone { uid, name: "start".into(), x: 20, y: 15, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: Default::default() });
    project.save_map(&map)?;
    std::fs::create_dir_all(project.scripts_dir())?;
    crate::files::write_file(
        project.scripts_dir().join("main.rhai"),
        "// Functions here can be called with the 'Run script' action.\n\nfn hello() {\n    say(\"Hello!\");\n}\n",
    )?;
    for d in ["materials", "textures", "sounds"] {
        std::fs::create_dir_all(dir.join(d))?;
    }
    Ok(())
}

/// Creates a project file at `path` (`.rpgproject` is added when missing) with an empty project
/// (see [`create_project`]) named after the file. Returns the file's path.
pub fn create_project_file(path: &Path) -> Result<PathBuf> {
    let ext = crate::project_file::EXT;
    let path = if crate::project_file::has_project_ext(path) { path.to_path_buf() } else { path.with_file_name(format!("{}.{ext}", path.file_name().context("no file name")?.to_string_lossy())) };
    let mut pf = crate::project_file::ProjectFile::create(&path)?;
    create_project(&pf.work)?;
    // The working copy's folder name isn't the game's.
    let mut p = Project::load(&pf.work)?;
    p.config.name = path.file_stem().map_or("New project".into(), |n| n.to_string_lossy().into_owned());
    p.config.id = crate::playsaves::new_id(&p.config.name);
    p.save_config()?;
    pf.sync_now()?;
    Ok(pf.path.clone())
}

// ---------------------------------------------------------------- recent projects

const RECENT_MAX: usize = 8;

thread_local! {
    /// The editor's settings folder for what runs on this thread (tests: each has its own).
    static CONFIG_HERE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// From here on, what runs on this thread keeps the editor's settings in `dir` (`None`: where
/// they usually are). For tests that write settings: each test runs on a thread of its own.
pub fn config_dir_here(dir: Option<PathBuf>) {
    CONFIG_HERE.with_borrow_mut(|c| *c = dir);
}

/// `$RUSTPG_EDITOR_CONFIG`, else `$XDG_CONFIG_HOME/rustpg`, else `~/.config/rustpg`
/// (Windows: `%APPDATA%\rustpg`).
pub(crate) fn config_dir() -> Option<PathBuf> {
    if let Some(p) = CONFIG_HERE.with_borrow(|c| c.clone()) {
        return Some(p);
    }
    if let Some(p) = std::env::var_os("RUSTPG_EDITOR_CONFIG") {
        return Some(PathBuf::from(p));
    }
    // (This crate's own tests never read or write the settings of whoever runs them.)
    if cfg!(test) {
        return None;
    }
    let base = rustpg_engine::paths::config_base()?;
    Some(rustpg_engine::paths::own_folder(&base))
}

/// Where the home screen's pictures of the projects are kept: `<config dir>/pictures` (`None`:
/// nowhere, as in this crate's tests).
pub fn pictures_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join("pictures"))
}

/// The editor's own settings (`<config dir>/editor.ron`): the AI agent server's choices and the
/// Meshy art settings (the API key is kept apart, in `meshy.key`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    /// Start the agent server when the editor starts.
    pub mcp_autostart: bool,
    pub mcp_port: u16,
    /// Meshy model for Generate art.
    pub meshy_model: String,
    /// Credits a session may spend on art.
    pub meshy_budget: u32,
    /// The Art window asks before each spend.
    pub meshy_ask: bool,
    /// Test-play from here: each project's test setup (by its project file, else its folder).
    pub test_setups: std::collections::BTreeMap<String, crate::testsetup::TestSetup>,
    /// Clean up unused files: per project (its file, else its folder) the entries the creator
    /// kept (`model:ID`, `file:PATH`), not offered again when the project closes.
    pub cleanup_kept: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    /// The sources of packs the creator added: web addresses of an `index.ron`, or folders.
    pub pack_sources: Vec<String>,
    /// The official source (the releases' index, `packs::official_source`) was taken off the
    /// list: it is listed first unless this is set.
    pub official_source_removed: bool,
    /// *Share…*: who shares, under which licence, with which credit line and into which
    /// folder, as entered last.
    pub share_author: String,
    pub share_licence: String,
    pub share_attribution: String,
    pub share_folder: String,
    /// The version of the editor whose news were looked at (or put away) last: "" = never.
    pub seen_version: String,
    /// Where the Help tab was left: the chapter's file and the heading's anchor ("" = never).
    pub help_at: (String, String),
    /// The editor's theme: `light`, `dark` or `system` (as the computer is set).
    pub theme: String,
    /// How large everything is drawn: 0.75 to 2 (1 = as made).
    pub ui_scale: f32,
    /// The shortcuts the creator changed: command id -> shortcut ("Ctrl+Shift+K"; "" = none).
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// Where the window's panels are (the dock's arrangement as text, without its documents;
    /// "" = as at first).
    pub layout: String,
    /// Each project's own layout (by its file, else its folder), as `layout`.
    pub layouts: std::collections::BTreeMap<String, String>,
    /// The creator's own layouts, by the name they were saved under (*Window › Save this layout…*).
    pub layout_presets: std::collections::BTreeMap<String, String>,
    /// Each project's documents worked on last (by its file, else its folder), newest first, by
    /// the names scripts give tabs (`map:village`).
    pub recent_docs: std::collections::BTreeMap<String, Vec<String>>,
    /// Each project's ids picked last in the forms' pickers (by its file, else its folder), by
    /// kind, newest first: a picker's *Last used*.
    pub recent_picks: std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>>,
    /// The guided tours per project (its file, else its folder): the one followed, those done.
    pub tours: std::collections::BTreeMap<String, crate::tours::Kept>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        EditorSettings { mcp_autostart: false, mcp_port: crate::DEFAULT_PORT, meshy_model: "nano-banana-2-lite".into(), meshy_budget: 60, meshy_ask: true, test_setups: Default::default(), cleanup_kept: Default::default(), pack_sources: Vec::new(), official_source_removed: false, share_author: String::new(), share_licence: String::new(), share_attribution: String::new(), share_folder: String::new(), seen_version: String::new(), help_at: Default::default(), theme: "system".into(), ui_scale: 1.0, shortcuts: Default::default(), layout: String::new(), layouts: Default::default(), layout_presets: Default::default(), recent_docs: Default::default(), recent_picks: Default::default(), tours: Default::default() }
    }
}

/// Whether an editor kept settings on this computer before (else this is its first start).
pub fn settings_exist() -> bool {
    config_dir().is_some_and(|d| d.join("editor.ron").is_file())
}

pub fn load_settings() -> EditorSettings {
    config_dir().and_then(|d| std::fs::read_to_string(d.join("editor.ron")).ok()).and_then(|s| ron::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_settings(s: &EditorSettings) {
    let Some(dir) = config_dir() else { return };
    match rustpg_engine::project::ron_text(s) {
        Ok(text) => {
            if let Err(e) = rustpg_engine::sys::write(&dir.join("editor.ron"), text.as_bytes()) {
                rustpg_engine::say!(Editor, "cannot save the editor settings: {e}");
            }
        }
        Err(e) => rustpg_engine::say!(Editor, "cannot serialize the editor settings: {e}"),
    }
}

/// Copies `path` to `<name>.bak` beside it, once (an existing backup is kept): before the editor
/// saves a file it could only read in part. The backup's path, or `None` when copying failed.
pub fn back_up_once(path: &Path) -> Option<PathBuf> {
    let mut name = path.file_name()?.to_os_string();
    name.push(".bak");
    let bak = path.with_file_name(name);
    if bak.exists() {
        return Some(bak);
    }
    // (Whole: half a backup would be taken for one the next time.)
    match std::fs::read(path).and_then(|b| write_file(&bak, b)) {
        Ok(_) => Some(bak),
        Err(e) => {
            rustpg_engine::say!(Editor, "cannot back up {}: {e}", path.display());
            None
        }
    }
}

/// Recently opened projects that still exist, newest first.
pub fn recent_projects() -> Vec<PathBuf> {
    let Some(file) = config_dir().map(|d| d.join("recent.ron")) else { return Vec::new() };
    let list: Vec<PathBuf> = std::fs::read_to_string(file).ok().and_then(|s| ron::from_str(&s).ok()).unwrap_or_default();
    list.into_iter().filter(|p| p.join("project.ron").exists() || crate::project_file::is_project_file(p)).collect()
}

/// Takes a project off the recent list (a folder that was converted into a project file).
pub fn forget_recent(path: &Path) {
    let Some(dir) = config_dir() else { return };
    let path = crate::project_file::canonical(path);
    let mut list = recent_projects();
    let before = list.len();
    list.retain(|p| *p != path);
    if list.len() != before {
        if let Ok(s) = rustpg_engine::project::ron_text(&list) {
            let _ = rustpg_engine::sys::write(&dir.join("recent.ron"), s.as_bytes());
        }
    }
}

/// Puts a project at the top of the recent list.
pub fn remember_recent(root: &Path) {
    let Some(dir) = config_dir() else { return };
    let root = crate::project_file::canonical(root);
    let mut list = recent_projects();
    list.retain(|p| *p != root);
    list.insert(0, root);
    list.truncate(RECENT_MAX);
    if let Ok(s) = rustpg_engine::project::ron_text(&list) {
        if let Err(e) = rustpg_engine::sys::write(&dir.join("recent.ron"), s.as_bytes()) {
            rustpg_engine::say!(Editor, "cannot save the recent projects list: {e}");
        }
    }
}

/// The example project shipped with a packaged R(ust)PG: AppImage / Flatpak
/// `<prefix>/share/rustpg/example_project` (the editor being
/// `<prefix>/lib/rustpg/rustpg-editor`), the Windows zip `example_project` next to the editor,
/// the macOS app `Contents/Resources/example_project`.
pub fn bundled_example() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let packaged = dir.parent().and_then(|p| p.parent()).map(|p| p.join("share").join("rustpg").join("example_project"));
    let mac_app = dir.join("..").join("Resources").join("example_project");
    [Some(dir.join("example_project")), packaged, Some(mac_app)].into_iter().flatten().find(|p| p.join("project.ron").is_file())
}

/// The user's own copy of the bundled example: the project file
/// `~/rustpg/example_project.rpgproject` (Windows: `%USERPROFILE%\rustpg\…`), packed from
/// the bundled folder on first use. A folder copy made by an older R(ust)PG (maybe edited) is
/// returned instead: opening it converts it into that same project file.
pub fn example_copy() -> Result<PathBuf> {
    let src = bundled_example().context("This R(ust)PG has no bundled example game: only the downloaded editor carries one (built from source, open example_project in the checkout instead).")?;
    let home = rustpg_engine::paths::home().context("no home folder (HOME / USERPROFILE is not set)")?;
    copy_example(&src, &home)
}

/// [`example_copy`] of the example in `src` for the home folder `home`.
fn copy_example(src: &Path, home: &Path) -> Result<PathBuf> {
    let folder = home.join("rustpg").join("example_project");
    let file = crate::project_file::converted_name(&folder);
    if crate::project_file::is_project_file(&file) {
        return Ok(file);
    }
    if folder.join("project.ron").exists() {
        return Ok(folder);
    }
    std::fs::create_dir_all(home.join("rustpg"))?;
    rustpg_engine::pack::pack_dir(src, &file).with_context(|| format!("copying the example project to {}", file.display()))?;
    Ok(file)
}

/// The home folder as the editor writes it (`None` on Windows, where `~` means nothing to
/// people, and without one).
fn said_home() -> Option<PathBuf> {
    rustpg_engine::paths::home().filter(|h| !cfg!(windows) && h.parent().is_some())
}

/// How the editor writes a path: the home folder as `~` (`~/rustpg/my-game.rpgproject`),
/// everything else as it is.
pub fn said_path(path: &Path) -> String {
    match said_home().and_then(|h| path.strip_prefix(&h).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// A message with paths in it, the home folder written as `~` in each (what the status line,
/// the toasts and the log show).
pub fn said_text(text: &str) -> String {
    let Some(home) = said_home() else { return text.to_string() };
    let home = home.display().to_string();
    let home = home.trim_end_matches('/');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        // (Only the whole folder: `/home/al` isn't `/home/alice`'s start.)
        let whole = after.is_empty() || after.starts_with('/') || !after.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '.');
        out.push_str(&rest[..at]);
        out.push_str(if whole { "~" } else { home });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A path typed or shown in a field: `~` at its start is the home folder again.
pub fn typed_path(text: &str) -> PathBuf {
    let text = text.trim();
    let home = || rustpg_engine::paths::home().unwrap_or_default();
    match text.strip_prefix('~') {
        Some("") => home(),
        Some(rest) if rest.starts_with('/') || rest.starts_with('\\') => home().join(&rest[1..]),
        _ => PathBuf::from(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of a source file before its tests, which stand at its end: a module under a `cfg` with `test` in it, private
    /// or not (`mod tests {`, `pub(crate) mod tests {`), other attributes between them allowed.
    fn code_of(text: &str) -> Vec<&str> {
        let lines: Vec<&str> = text.lines().collect();
        let is_mod = |l: &str| {
            let l = l.strip_prefix("pub").map_or(l, |r| r.strip_prefix('(').and_then(|r| r.split_once(')')).map_or(r, |(_, r)| r)).trim_start();
            l.starts_with("mod ") && l.ends_with('{')
        };
        let tests = (0..lines.len()).find(|&i| lines[i].starts_with("#[cfg(") && lines[i].contains("test") && lines[i + 1..].iter().find(|l| !l.starts_with("#[")).is_some_and(|l| is_mod(l)));
        lines[..tests.unwrap_or(lines.len())].to_vec()
    }

    #[test]
    fn a_files_tests_are_known_however_their_module_is_written() {
        for head in ["#[cfg(test)]\nmod tests {", "#[cfg(test)]\npub(crate) mod tests {", "#[cfg(test)]\npub mod tests {", "#[cfg(all(test, unix))]\npub(in crate::art) mod tests {", "#[cfg(test)]\n#[allow(dead_code)]\nmod ui_tests {"] {
            assert_eq!(code_of(&format!("fn a() {{}}\n{head}\n    std::fs::write(p, b)\n}}")), ["fn a() {}"], "{head}");
        }
        for whole in ["#[cfg(test)]\nmod golden;\nfn a() {}", "#[cfg(test)]\nuse x as _;\npub mod doc;\nfn a() {}", "pub mod a {\n}\n#[cfg(test)]"] {
            assert_eq!(code_of(whole).len(), whole.lines().count(), "{whole}");
        }
    }

    /// The editor writes nothing in place: outside tests every `std::fs::write` of the two editor crates and of the content
    /// crate is [`write_file`] (`sys::write` there), or says in a comment beginning `(Plain:` on its line why it needn't be.
    #[test]
    fn project_files_are_written_whole() {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else if e.path().extension().is_some_and(|x| x == "rs") {
                    out.push(e.path());
                }
            }
        }
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        walk(&here.join("src"), &mut files);
        walk(&here.join("../studio/src"), &mut files);
        walk(&here.join("../content/src"), &mut files);
        // (Modules that are only built for tests; the export and its signing, which fill a new folder.)
        files.retain(|f| !["golden.rs", "snapshots.rs", "content/src/release.rs", "content/src/macsign.rs"].iter().any(|n| f.ends_with(n)));
        assert!(files.len() > 100, "the sources are found: {}", files.len());
        let mut plain = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
            let code = code_of(&text);
            let hits = code.iter().enumerate().filter(|(_, l)| l.contains("fs::write(") && !l.contains("(Plain:"));
            plain.extend(hits.map(|(i, l)| format!("{}:{}: {}", f.display(), i + 1, l.trim())));
        }
        assert!(plain.is_empty(), "write these with files::write_file:\n{}", plain.join("\n"));
    }

    /// The home folder is written as `~` wherever the editor shows a path, and read back from a
    /// field that shows one.
    #[test]
    fn paths_say_the_home_folder_as_a_tilde() {
        let home = rustpg_engine::paths::home().unwrap();
        if cfg!(windows) {
            return;
        }
        let game = home.join("rustpg").join("my-game.rpgproject");
        assert_eq!(said_path(&game), "~/rustpg/my-game.rpgproject");
        assert_eq!(said_path(&home), "~");
        assert_eq!(said_path(Path::new("/opt/games/x")), "/opt/games/x");
        let h = home.display().to_string();
        assert_eq!(said_text(&format!("Opened {h}/rustpg/a.rpgproject; backup in {h}/b")), "Opened ~/rustpg/a.rpgproject; backup in ~/b");
        assert_eq!(said_text(&format!("{h}x/other")), format!("{h}x/other"), "another folder that starts the same isn't home");
        assert_eq!(typed_path("~/rustpg/my-game.rpgproject"), game);
        assert_eq!(typed_path(" ~ "), home);
        assert_eq!(typed_path("/opt/x"), PathBuf::from("/opt/x"));
        assert_eq!(typed_path(&said_path(&game)), game, "what a field shows reads back as the same place");
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustpg-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn import_copies_outside_files_without_clobbering() {
        let root = temp_dir("import-root");
        let outside = temp_dir("import-src");
        std::fs::write(outside.join("grass.png"), b"one").unwrap();
        assert_eq!(import_asset(&root, &outside.join("grass.png"), "tilesets").unwrap(), "tilesets/grass.png");
        // Same content again: reused.
        assert_eq!(import_asset(&root, &outside.join("grass.png"), "tilesets").unwrap(), "tilesets/grass.png");
        // Different file, same name: copied under a new name.
        std::fs::write(outside.join("grass.png"), b"two").unwrap();
        assert_eq!(import_asset(&root, &outside.join("grass.png"), "tilesets").unwrap(), "tilesets/grass_2.png");
        // Files already inside the project are referenced in place.
        std::fs::create_dir_all(root.join("art/x")).unwrap();
        std::fs::write(root.join("art/x/hero.png"), b"h").unwrap();
        assert_eq!(import_asset(&root, &root.join("art/x/hero.png"), "textures").unwrap(), "art/x/hero.png");
        assert_eq!(std::fs::read(root.join("tilesets/grass.png")).unwrap(), b"one");
        let _ = (std::fs::remove_dir_all(root), std::fs::remove_dir_all(outside));
    }

    #[test]
    fn new_project_loads() {
        let dir = temp_dir("newproj");
        create_project(&dir).unwrap();
        let p = Project::load(&dir).unwrap();
        assert_eq!(p.list_maps(), vec!["start".to_string()]);
        let start = p.load_map("start").unwrap();
        assert!(start.spawn_point("start").is_some());
        // (Day and night, as the example's village has them.)
        assert_eq!(start.lighting.mode, rustpg_engine::map::LightMode::Outdoor);
        assert!(create_project(&dir).is_err(), "must not overwrite an existing project");
        // Experience and levels are on in a new project; a project file without the setting keeps them off.
        assert!(p.config.progression.enabled, "a new project counts experience");
        let ron = std::fs::read_to_string(dir.join("project.ron")).unwrap();
        let at = ron.find("    progression: (").expect("project.ron says progression");
        let end = at + ron[at..].find("\n    ),\n").expect("its end") + "\n    ),\n".len();
        std::fs::write(dir.join("project.ron"), format!("{}{}", &ron[..at], &ron[end..])).unwrap();
        assert!(!Project::load(&dir).unwrap().config.progression.enabled, "an older project without the setting stays without levels");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The home screen's *The example game* (script `project example`): the bundled example
    /// packed once into `~/rustpg`, the same file again after that; a build without a bundled
    /// example says so.
    #[test]
    fn the_example_is_copied_into_the_home_folder_once() {
        let src = temp_dir("example-src");
        create_project(&src).unwrap();
        let home = temp_dir("example-home");
        let copy = copy_example(&src, &home).unwrap();
        assert_eq!(copy, home.join("rustpg").join("example_project.rpgproject"));
        assert!(crate::project_file::is_project_file(&copy));
        let written = std::fs::metadata(&copy).unwrap().modified().unwrap();
        assert_eq!(copy_example(&src, &home).unwrap(), copy);
        assert_eq!(std::fs::metadata(&copy).unwrap().modified().unwrap(), written, "the copy is not written again");
        // (The tests' program has no example beside it.)
        assert!(bundled_example().is_none());
        assert!(example_copy().unwrap_err().to_string().contains("no bundled example game"));
        let _ = (std::fs::remove_dir_all(src), std::fs::remove_dir_all(home));
    }
}
