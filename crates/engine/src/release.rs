//! Standalone release bundles of a project.
//!
//! Layout of a bundle folder (Linux; a Windows bundle is `<slug>-windows/` with `<slug>.exe`):
//! ```text
//! <slug>/
//!   <slug>        the game executable (a copy of rustpg-game)
//!   data/         project.ron, defs/, maps/, scripts/ and the images / sounds in use
//!   README.txt
//!   SRD-5.1-ATTRIBUTION.txt the SRD 5.1's attribution (CC BY 4.0): the runner's rules include it
//!   rustpg-LICENSE.txt   the engine's license (MIT): the game executable is R(ust)PG's game
//!                        runner; the game itself is licensed as its creator decides
//! ```
//! Started without arguments, the game binary looks for `data/` next to itself (see
//! [`bundled_root`]) and keeps save games in the user's data folder (see [`user_saves_dir`]).

use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use anyhow::bail;
use anyhow::{Context, Result};

use crate::project::Project;

/// Folder next to the executable that holds the project in a bundle.
pub const DATA_DIR: &str = "data";

/// R(ust)PG's license (the repository's LICENSE file), shipped with every exported game for the
/// engine inside it, followed by the licences of the fonts built into it (`fonts::BUILTIN`).
pub const ENGINE_LICENSE: &str = concat!(
    include_str!("../../../LICENSE"),
    "\n\n---\n\nThe game runner has fonts built in, each under the SIL Open Font License 1.1: Alegreya Sans and Alegreya (by Juan Pablo del Peral, Huerta Tipográfica), Cinzel (by Natanael Gama), EB Garamond (by Georg Duffner and Octavio Pardo), IM FELL English Italic (by Igino Marini) and Noto Serif CJK (© 2017-2024 Adobe), the CJK fonts cut to the characters the runner's texts use. Their licences follow.\n\n",
    "--- Alegreya Sans ---\n\n",
    include_str!("../fonts/AlegreyaSans-OFL.txt"),
    "\n\n--- Alegreya ---\n\n",
    include_str!("../fonts/Alegreya-OFL.txt"),
    "\n\n--- Cinzel ---\n\n",
    include_str!("../fonts/Cinzel-OFL.txt"),
    "\n\n--- EB Garamond ---\n\n",
    include_str!("../fonts/EBGaramond-OFL.txt"),
    "\n\n--- IM FELL English Italic ---\n\n",
    include_str!("../fonts/OFL.txt"),
    "\n\n--- Noto Serif CJK ---\n\n",
    include_str!("../fonts/NotoSerifCJK-OFL.txt")
);
/// Its file name in exports and game packages.
pub const ENGINE_LICENSE_FILE: &str = "rustpg-LICENSE.txt";

/// A game's `data.pack` (the format of [`crate::pack`]): every file of the game in one file. The
/// files are mostly compressed already (PNG, Ogg, maps); web servers compress the rest on the way.
pub fn web_pack(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    crate::pack::write(files)
}

/// The files of a `data.pack`, all in memory (the web game).
pub fn read_web_pack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    crate::pack::read_all(bytes)
}

/// The platform an exported game runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// x86_64 Linux (the `rustpg-game` executable).
    Linux,
    /// x86_64 Windows (`rustpg-game.exe`).
    Windows,
    /// macOS 11 or newer, Apple Silicon and Intel (`rustpg-game-macos`, a universal binary):
    /// the game is an application bundle `<Name>.app`.
    MacOS,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Linux, Platform::Windows, Platform::MacOS];

    /// The platform this program runs on (Linux for anything that isn't Windows or macOS).
    pub fn host() -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOS
        } else {
            Platform::Linux
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Platform::Linux => "Linux",
            Platform::Windows => "Windows",
            Platform::MacOS => "macOS",
        }
    }

    /// File name of R(ust)PG's game runner for this platform next to the editor: the host's own
    /// is `rustpg-game` (`.exe` on Windows; the editor's play-tests run it), the others are
    /// shipped as `rustpg-game-linux`, `rustpg-game.exe`, `rustpg-game-macos` (universal).
    pub fn game_runner(self) -> &'static str {
        match (self, self == Platform::host()) {
            (Platform::Windows, _) => "rustpg-game.exe",
            (_, true) => "rustpg-game",
            (Platform::Linux, false) => "rustpg-game-linux",
            (Platform::MacOS, false) => "rustpg-game-macos",
        }
    }

    /// The bundle folder of a game (`<slug>`, `<slug>-windows`, `<slug>-macos`).
    pub fn folder(self, slug: &str) -> String {
        match self {
            Platform::Linux => slug.to_string(),
            Platform::Windows => format!("{slug}-windows"),
            Platform::MacOS => format!("{slug}-macos"),
        }
    }

    /// The game executable in the bundle folder (`/`-separated).
    pub fn exe(self, name: &str, slug: &str) -> String {
        match self {
            Platform::Linux => slug.to_string(),
            Platform::Windows => format!("{slug}.exe"),
            Platform::MacOS => format!("{}/Contents/MacOS/{slug}", app_bundle(name, slug)),
        }
    }

    /// The game data in the bundle folder (`/`-separated); `bundled_root` finds it from the executable.
    pub fn data(self, name: &str, slug: &str) -> String {
        match self {
            Platform::Linux | Platform::Windows => DATA_DIR.to_string(),
            Platform::MacOS => format!("{}/Contents/Resources/{DATA_DIR}", app_bundle(name, slug)),
        }
    }

    /// The zip of a bundle.
    pub fn archive(self, slug: &str) -> String {
        format!("{slug}-{}.zip", self.label().to_lowercase())
    }

    /// Where the exported game keeps its save games, as shown to players (README, export dialog).
    pub fn saves_hint(self, slug: &str) -> String {
        match self {
            Platform::Linux => format!("~/.local/share/{slug}/saves"),
            Platform::Windows => format!("%APPDATA%\\{slug}\\saves"),
            Platform::MacOS => format!("~/Library/Application Support/{slug}/saves"),
        }
    }

    /// The README of a bundle.
    #[cfg(not(target_arch = "wasm32"))]
    fn readme(self, name: &str, slug: &str, packed: bool) -> String {
        let saves = self.saves_hint(slug);
        let data = if packed { "data.pack" } else { "the data folder" };
        let how = match self {
            Platform::Linux => format!("Run ./{slug} to play (Linux, x86_64).\nThe game data is in {data}; save games are kept in {saves}."),
            Platform::Windows => format!(
                "Double-click {slug}.exe to play (Windows 10 or newer, 64-bit).\nThe game data is in {data}; save games are kept in {saves}.\nWindows may warn that the publisher is unknown (the game isn't signed): choose \"More info\", then \"Run anyway\"."
            ),
            Platform::MacOS => {
                let app = app_bundle(name, slug);
                format!(
                    "Drag {app} into your Applications folder and double-click it to play (macOS 11 or newer, Apple Silicon and Intel).\nSave games are kept in {saves}.\n\nThe game isn't signed by Apple, so the first start is refused (\"Apple could not verify ...\"). Open System Settings > Privacy & Security, scroll down and choose \"Open Anyway\" next to {app}, then confirm with \"Open Anyway\". (On macOS 14 and older: right-click the app, choose Open, then Open.) Alternatively, in Terminal: xattr -dr com.apple.quarantine \"/Applications/{app}\""
                )
            }
        };
        let line_end = if self == Platform::Windows { "\r\n" } else { "\n" };
        format!("{name}\n\n{how}\n\nMade with R(ust)PG. The game executable is R(ust)PG's game runner, licensed under the MIT License: see {ENGINE_LICENSE_FILE}. Its rules include material of the System Reference Document 5.1 (CC BY 4.0): see SRD-5.1-ATTRIBUTION.txt.\n").replace('\n', line_end)
    }
}

/// The macOS application bundle of a game: its name (without characters Finder or the zip can't
/// take) + `.app`; the slug if nothing is left.
pub fn app_bundle(name: &str, slug: &str) -> String {
    let clean: String = name.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '"' | '*' | '?' | '<' | '>' | '|') && !c.is_control()).collect();
    let clean = clean.trim().trim_start_matches('.').trim();
    format!("{}.app", if clean.is_empty() { slug } else { clean })
}

/// The macOS bundle identifier of a game (`org.rustpg.<slug>`).
#[cfg(not(target_arch = "wasm32"))]
fn bundle_id(slug: &str) -> String {
    let id: String = slug.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("org.rustpg.{id}")
}

/// `Contents/Info.plist` of a game's macOS bundle.
#[cfg(not(target_arch = "wasm32"))]
fn info_plist(name: &str, slug: &str, icon: bool) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let id = bundle_id(slug);
    let icon = if icon { format!("    <key>CFBundleIconFile</key>\n    <string>{slug}.icns</string>\n") } else { String::new() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>{name}</string>
    <key>CFBundleExecutable</key>
    <string>{slug}</string>
{icon}    <key>CFBundleIdentifier</key>
    <string>{id}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.role-playing-games</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
"#,
        name = esc(name)
    )
}

/// An `.icns` icon from a PNG of any size: the picture centred on a square, scaled (nearest
/// neighbour, pixel art) to 128, 256 and 512 px PNG entries, which macOS 10.7+ reads.
pub fn icns(png: &[u8]) -> Result<Vec<u8>> {
    let img = crate::imageio::Rgba::decode(png).context("the icon isn't a PNG image")?;
    let side = img.w.max(img.h).max(1);
    let mut square = crate::imageio::Rgba::new(side, side);
    let (ox, oy) = (((side - img.w) / 2) as i32, ((side - img.h) / 2) as i32);
    for y in 0..img.h as i32 {
        for x in 0..img.w as i32 {
            square.set(x + ox, y + oy, img.get(x, y));
        }
    }
    let mut body = Vec::new();
    for (kind, size) in [(b"ic07", 128u32), (b"ic08", 256), (b"ic09", 512)] {
        let data = square.resized(size, size).encode()?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// A file-name friendly version of a game name ("My Game!" → "my-game").
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() { "game".into() } else { s }
}

/// The project bundled with the running executable, if any: `data/` next to it, or in a macOS
/// application bundle `Contents/Resources/data` (the executable is in `Contents/MacOS`); else
/// `data.pack` in one of those places, mounted in `sys` as that `data` folder.
pub fn bundled_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let places = [dir.to_path_buf(), dir.join("..").join("Resources")];
    if let Some(d) = places.iter().map(|p| p.join(DATA_DIR)).find(|d| d.join("project.ron").exists()) {
        return Some(d);
    }
    // A packed game: its files are served from data.pack as if they were in the data folder.
    // (The web game reads its pack in main.rs.)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let place = places.iter().find(|p| p.join(crate::pack::PACK_FILE).is_file())?;
        match crate::pack::Pack::open(&place.join(crate::pack::PACK_FILE)) {
            Ok(pack) => {
                let root = place.join(DATA_DIR);
                crate::sys::mount_pack(root.clone(), pack);
                Some(root)
            }
            Err(e) => {
                eprintln!("[game] {e:#}");
                None
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    None
}

/// Where a released game keeps its save games: `$XDG_DATA_HOME/<slug>/saves` (default
/// `~/.local/share/<slug>/saves`), on Windows `%APPDATA%\<slug>\saves`.
pub fn user_saves_dir(game_name: &str) -> Option<PathBuf> {
    Some(crate::paths::saves_base()?.join(slug(game_name)).join("saves"))
}

/// Problems found before exporting.
#[derive(Debug, Default)]
pub struct Check {
    /// Prevent the export.
    pub errors: Vec<String>,
    /// Worth knowing, but the game runs.
    pub warnings: Vec<String>,
}

/// Files of the project the game needs (relative paths), plus problems found on the way.
pub fn check(project: &Project) -> (Vec<String>, Check) {
    let mut c = Check::default();
    let root = &project.root;
    let cfg = &project.config;
    let maps = project.list_maps();
    if maps.is_empty() {
        c.errors.push("The project has no maps.".into());
    } else if !maps.contains(&cfg.start_map) {
        c.errors.push(format!("The start map '{}' does not exist: pick the map the game starts on (the game's settings, Game).", cfg.start_map));
    } else if let Ok(m) = project.load_map(&cfg.start_map) {
        if !m.zones.iter().any(|z| z.name == cfg.start_spawn) {
            c.warnings.push(format!("The start map has no spawn point '{}'; the player starts in the map's center.", cfg.start_spawn));
        }
    }
    if cfg.tile_size != crate::project::TILE_SIZE {
        c.errors.push(format!("The project uses {}px tiles; open it in the editor to convert it to 32px.", cfg.tile_size));
    }
    if cfg.player.is_empty() || project.db.character(&cfg.player).is_none() {
        c.warnings.push("No player character is set (the game's settings, Hero & party); a placeholder will be used.".into());
    }
    let mut files: BTreeSet<String> = BTreeSet::new();
    files.insert("project.ron".into());
    // (Structures are the editor's; the visual scripts run as their Rhai, in scripts/.)
    for d in crate::project::DEFS.iter().filter(|d| **d != "structures" && **d != "visual_scripts") {
        let rel = format!("defs/{d}.ron");
        if root.join(&rel).exists() {
            files.insert(rel);
        }
    }
    for m in &maps {
        files.insert(format!("maps/{m}.map"));
    }
    // The translations the game offers.
    for code in &cfg.languages {
        let rel = format!("lang/{code}.ron");
        if root.join(&rel).exists() {
            files.insert(rel);
        } else {
            c.warnings.push(format!("The project offers the language '{code}' but has no {rel}; only R(ust)PG's own texts will be translated."));
        }
    }
    for f in project.script_files() {
        files.insert(format!("scripts/{}", f.file_name().unwrap_or_default().to_string_lossy()));
    }
    // The enabled plugins: their whole folders (the game adds them when it starts).
    for r in cfg.plugins.iter().filter(|r| r.enabled) {
        match crate::plugins::read_def(root, &r.id) {
            Ok(d) if !crate::plugins::api_fits(&d.api) => c.errors.push(format!("The plugin '{}' needs script API {} (this engine has {}); update R(ust)PG or switch the plugin off.", r.id, d.api, crate::script_api::API_VERSION)),
            Ok(_) => match crate::plugins::folder_files(root, &r.id) {
                Ok(list) => files.extend(list.into_iter().map(|f| format!("{}/{}/{f}", crate::plugins::PLUGINS_DIR, r.id))),
                Err(e) => c.warnings.push(format!("The plugin '{}' can't be read: {e:#}", r.id)),
            },
            Err(_) => c.warnings.push(format!("The plugin '{}' is on but its folder ({}/{}) is missing; it will be left out.", r.id, crate::plugins::PLUGINS_DIR, r.id)),
        }
    }
    // The enabled plugins' keys: their defaults in this game against the engine's keys and each
    // other's (a player changes them in Options › Controls, where clashes show too).
    let keys = crate::plugins::game_keys(project);
    let (clashes, bad) = crate::runtime::input::default_clashes(&keys);
    for (id, key) in bad {
        c.warnings.push(format!("The plugin key '{id}' has the key '{key}', which is no key: write a key's name with Ctrl, Shift or Alt before it (n, alt+q, ctrl+shift+m); change it on the Scripts & plugins page."));
    }
    for (id, found) in clashes {
        // (Two plugins' keys are said once.)
        let names: Vec<String> = found
            .iter()
            .filter_map(|cl| match cl {
                crate::runtime::input::Clash::Act(a) => Some(format!("the game's '{}'", a.label())),
                crate::runtime::input::Clash::Plugin(other) if *other > id => Some(format!("the plugin key '{other}'")),
                crate::runtime::input::Clash::Plugin(_) => None,
            })
            .collect();
        if names.is_empty() {
            continue;
        }
        let key = keys.iter().find(|k| k.id() == id).map_or(String::new(), |k| k.key.clone());
        c.warnings.push(format!("The plugin key '{id}' ({key}) clashes with {}: give it another key on the Scripts & plugins page, or turn it off.", names.join(" and ")));
    }
    let db = &project.db;
    let models = db.models.iter().flat_map(|d| std::iter::once(&d.file).chain(d.clip_paths()).map(move |f| (f, "3D model", &d.id)));
    let item_models = db.items.iter().filter_map(|d| d.model.as_ref().map(|m| (&m.file, "item's 3D model", &d.id)));
    // (A world map without a picture is plain parchment.)
    let world_pictures = db.world_maps.iter().filter(|d| !d.picture.is_empty()).map(|d| (&d.picture, "world map's picture", &d.id));
    let assets = db.sheets.iter().map(|d| (&d.image, "sprite sheet", &d.id)).chain(db.materials.iter().flat_map(|d| std::iter::once(&d.texture).chain([&d.second_texture, &d.detail].into_iter().filter(|f| !f.is_empty())).map(move |f| (f, "material", &d.id)))).chain(db.sounds.iter().map(|d| (&d.file, "sound", &d.id))).chain(models).chain(item_models).chain(world_pictures);
    // The fonts the game uses (others stay out: a CJK font is megabytes), with their licences.
    let mut fonts = Vec::new();
    for id in cfg.fonts.ids() {
        match db.font(id) {
            Some(d) => fonts.extend([(&d.file, "font", &d.id)].into_iter().chain((!d.license.is_empty()).then_some((&d.license, "font's licence", &d.id)))),
            None => c.warnings.push(format!("The project uses the font '{id}', which isn't defined (Fonts, under Art & sound in the Project browser); the built-in font is used instead.")),
        }
    }
    for (rel, kind, id) in assets.chain(fonts) {
        if rel.is_empty() || !root.join(rel).exists() {
            c.warnings.push(format!("The {kind} '{id}' has no file ({rel}); it will be missing in the game."));
        } else if !crate::project::safe_rel(rel) {
            c.errors.push(format!("The {kind} '{id}' uses a file outside the project ({rel}); import it into the project first."));
        } else {
            files.insert(rel.clone());
        }
    }
    (files.into_iter().collect(), c)
}

/// The game's files ([`check`]) without what the game never uses ([`crate::unused`]): the
/// unused definitions' files are left out, and the third list gives their `defs/` files' text
/// without them. When the project can't be scanned, everything goes (with a warning).
#[cfg(not(target_arch = "wasm32"))]
pub fn game_files(project: &Project) -> (Vec<String>, Check, Vec<(String, String)>) {
    let (mut files, mut c) = check(project);
    let slim = crate::unused::find_in(project).and_then(|u| crate::unused::slim_defs(&project.db, &u).map(|defs| (u, defs)));
    match slim {
        Ok((u, defs)) => {
            let gone: BTreeSet<&str> = u.defs.iter().flat_map(|d| d.files.iter().map(String::as_str)).collect();
            files.retain(|f| !gone.contains(f.as_str()));
            (files, c, defs)
        }
        Err(e) => {
            c.warnings.push(format!("Unused assets couldn't be left out ({e:#}); the game takes all of them."));
            (files, c, Vec::new())
        }
    }
}

/// A file of the exported game: its text from `defs` (see [`game_files`]), else the project's file.
#[cfg(not(target_arch = "wasm32"))]
fn game_file(project: &Project, defs: &[(String, String)], rel: &str) -> Result<Vec<u8>> {
    match defs.iter().find(|(f, _)| f == rel) {
        Some((_, text)) => Ok(text.clone().into_bytes()),
        None => std::fs::read(project.root.join(rel)).with_context(|| format!("reading {rel}")),
    }
}

/// What an export produced.
#[derive(Debug)]
pub struct Exported {
    pub folder: PathBuf,
    pub archive: Option<PathBuf>,
    pub files: usize,
    pub bytes: u64,
    pub warnings: Vec<String>,
}

/// The engine build a game runner binary was made from ([`crate::ENGINE_BUILD_TAG`] in its
/// bytes); None for runners older than the tag.
pub fn runner_build(bytes: &[u8]) -> Option<&str> {
    const MARK: &[u8] = b"rustpg-engine-build:";
    let mut from = 0;
    while let Some(k) = bytes[from..].windows(MARK.len()).position(|w| w == MARK) {
        let start = from + k + MARK.len();
        let hex = bytes.get(start..start + 16)?;
        if hex.iter().all(u8::is_ascii_hexdigit) && bytes.get(start + 16) == Some(&b';') {
            return std::str::from_utf8(hex).ok();
        }
        from = start;
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
/// Refuses a game runner built from another engine than this one: an exported game could not
/// read the maps this editor writes (it would stop at "loading map ...").
fn check_runner(bytes: &[u8], runner: &Path, rebuild: &str) -> Result<()> {
    match runner_build(bytes) {
        Some(b) if b == crate::ENGINE_BUILD => Ok(()),
        found => bail!(
            "{} was built from {} than this editor (runner {}, editor {}), so the exported game might not read this project. Rebuild it from the editor's sources: {rebuild}",
            runner.display(),
            if found.is_some() { "another engine" } else { "an older engine" },
            found.unwrap_or("unknown"),
            crate::ENGINE_BUILD
        ),
    }
}

/// Writes a bundle of `project` named `name` for `platform` into `out_dir/<slug>/` (Windows:
/// `<slug>-windows/`), using `game_binary` (R(ust)PG's game runner for that platform) as the
/// executable; with `zip`, also `out_dir/<slug>-linux.zip` / `<slug>-windows.zip`. An earlier
/// export in the same place is replaced; any other existing folder of that name is left alone
/// (error). `icon` (a PNG) goes into the data as `icon.png` (the game window's icon) and, for
/// macOS, into the app as its icon. With `pack`, the game's files go into one `data.pack`
/// instead of a `data` folder.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn export(project: &Project, name: &str, platform: Platform, game_binary: &Path, out_dir: &Path, zip: bool, icon: Option<&[u8]>, pack: bool) -> Result<Exported> {
    let (files, check, defs) = game_files(project);
    if !check.errors.is_empty() {
        bail!("{}", check.errors.join("\n"));
    }
    if !game_binary.is_file() {
        bail!("game executable not found: {}", game_binary.display());
    }
    let slug = slug(name);
    let head = std::fs::File::open(game_binary).and_then(|f| {
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(f, 4), &mut b).map(|_| b)
    })?;
    match platform {
        Platform::Windows if !head.starts_with(b"MZ") => bail!("{} is not a Windows program", game_binary.display()),
        // Mach-O 64-bit (arm64 or x86_64) or a universal binary.
        Platform::MacOS if !matches!(head.as_slice(), [0xcf, 0xfa, 0xed, 0xfe] | [0xca, 0xfe, 0xba, 0xbe]) => bail!("{} is not a macOS program", game_binary.display()),
        _ => {}
    }
    let rebuild = match platform {
        Platform::Windows => "`cargo build --release --target x86_64-pc-windows-gnu -p rustpg-game`",
        Platform::MacOS => "build rustpg-game on a Mac (README, Exporting for macOS)",
        Platform::Linux => "`cargo build --release -p rustpg-game`",
    };
    check_runner(&std::fs::read(game_binary).context("reading the game executable")?, game_binary, rebuild)?;
    let folder = out_dir.join(platform.folder(&slug));
    let project_root = project.root.canonicalize().unwrap_or_else(|_| project.root.clone());
    let folder_abs = std::fs::create_dir_all(out_dir).ok().and_then(|_| out_dir.canonicalize().ok()).map(|d| d.join(platform.folder(&slug)));
    if folder_abs.as_ref().is_some_and(|f| project_root.starts_with(f) || f.starts_with(&project_root)) {
        bail!("choose an output folder outside the project");
    }
    if folder.exists() {
        // Only an earlier export is replaced (any app name: the game may have been renamed).
        if !is_earlier_export(&folder) {
            bail!("{} already exists and is not an earlier export; choose another folder or name", folder.display());
        }
        std::fs::remove_dir_all(&folder).with_context(|| format!("removing the earlier export {}", folder.display()))?;
    }
    let data = folder.join(platform.data(name, &slug));
    let mut bytes = 0u64;
    // The bundled project carries the chosen name (window title, save folder).
    let mut cfg = project.config.clone();
    cfg.name = name.trim().to_string();
    let mut extra = 3;
    if pack {
        // One data.pack beside where the data folder would be (macOS: in the app's Resources).
        let mut packed = Vec::with_capacity(files.len() + 2);
        for rel in files.iter().filter(|r| *r != "project.ron") {
            packed.push((rel.clone(), game_file(project, &defs, rel)?));
        }
        packed.push(("project.ron".to_string(), crate::project::ron_text(&cfg)?.into_bytes()));
        // The icon the packages got, for the game's window (`icon::hero_icon` reads it first).
        if let Some(i) = icon {
            packed.push((crate::icon::ICON_FILE.to_string(), i.to_vec()));
        }
        let dest = data.parent().expect("the data folder has a parent").join(crate::pack::PACK_FILE);
        std::fs::create_dir_all(dest.parent().unwrap())?;
        let bytes_out = crate::pack::write(&packed)?;
        std::fs::write(&dest, &bytes_out).with_context(|| format!("writing {}", dest.display()))?;
        bytes += bytes_out.len() as u64;
    } else {
        for rel in &files {
            let (src, dst) = (project.root.join(rel), data.join(rel));
            std::fs::create_dir_all(dst.parent().unwrap())?;
            match defs.iter().find(|(f, _)| f == rel) {
                Some((_, text)) => std::fs::write(&dst, text).with_context(|| format!("writing {rel}"))?,
                None => {
                    std::fs::copy(&src, &dst).with_context(|| format!("copying {rel}"))?;
                }
            }
            // (Sizes from the files: `copy`'s return value is 0 under Wine.)
            bytes += std::fs::metadata(&dst).map_or(0, |m| m.len());
        }
        crate::project::write_ron(&data.join("project.ron"), &cfg)?;
        // The icon the packages got, for the game's window (`icon::hero_icon` reads it first).
        if let Some(i) = icon {
            std::fs::write(data.join(crate::icon::ICON_FILE), i)?;
            extra += 1;
        }
    }
    let exe_rel = platform.exe(name, &slug);
    let exe = folder.join(&exe_rel);
    std::fs::create_dir_all(exe.parent().unwrap())?;
    std::fs::copy(game_binary, &exe).context("copying the game executable")?;
    // From the file: `std::fs::copy` returns 0 under Wine.
    bytes += std::fs::metadata(&exe).map_or(0, |m| m.len());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
    }
    if platform == Platform::MacOS {
        let contents = folder.join(app_bundle(name, &slug)).join("Contents");
        let icns = icon.map(icns).transpose()?;
        if let Some(i) = &icns {
            std::fs::write(contents.join("Resources").join(format!("{slug}.icns")), i)?;
            extra += 1;
        }
        std::fs::write(contents.join("Info.plist"), info_plist(name.trim(), &slug, icns.is_some()))?;
        std::fs::write(contents.join("PkgInfo"), "APPL????")?;
        // Seal the bundle (ad-hoc): the linker's signature of the bare runner doesn't cover it.
        crate::macsign::sign_app(&folder.join(app_bundle(name, &slug)), &bundle_id(&slug), &slug).context("signing the macOS app")?;
        extra += 3;
    }
    std::fs::write(folder.join("README.txt"), platform.readme(name.trim(), &slug, pack))?;
    std::fs::write(folder.join(ENGINE_LICENSE_FILE), ENGINE_LICENSE)?;
    // The runner carries SRD 5.1 text (rules and stat blocks): its attribution goes with it.
    std::fs::write(folder.join(crate::srd::ATTRIBUTION_FILE), crate::srd::ATTRIBUTION)?;
    let archive = if zip { Some(write_zip(&folder, &slug, &exe_rel, &out_dir.join(platform.archive(&slug)))?) } else { None };
    Ok(Exported { folder, archive, files: files.len() + extra, bytes, warnings: check.warnings })
}

/// Whether `folder` holds an earlier export of a game (of any platform and app name, the web's
/// too): what a new export of that name may replace. Any other folder is left alone.
#[cfg(not(target_arch = "wasm32"))]
pub fn is_earlier_export(folder: &std::path::Path) -> bool {
    let game_in = |p: &std::path::Path| p.join(DATA_DIR).join("project.ron").exists() || p.join(crate::pack::PACK_FILE).is_file();
    game_in(folder) || std::fs::read_dir(folder).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x == "app") && game_in(&e.path().join("Contents/Resources")))
}

/// The web game's page (`crates/engine/web/`).
pub const WEB_INDEX: &str = include_str!("../web/index.html");
/// The game compiled to WebAssembly, as the page loads it, and its loader (wasm-bindgen's
/// JavaScript, written beside the module by `cargo xtask-web`).
pub const WEB_WASM: &str = "rustpg-game.wasm";
pub const WEB_JS: &str = "rustpg-game.js";

/// Writes the web version of `project` named `name` into `out_dir/<slug>-web/`: `index.html`,
/// `game_wasm` (R(ust)PG's game runner for browsers, as `cargo xtask-web` writes it) with its
/// loader (the `.js` file beside it) and `data.pack` with the game's files; with `zip`, also
/// `out_dir/<slug>-web.zip` with those files at its root (as itch.io wants HTML games). An
/// earlier web export in the same place is replaced; any other folder of that name is left alone.
#[cfg(not(target_arch = "wasm32"))]
pub fn export_web(project: &Project, name: &str, game_wasm: &Path, out_dir: &Path, zip: bool) -> Result<Exported> {
    let (files, check, defs) = game_files(project);
    if !check.errors.is_empty() {
        bail!("{}", check.errors.join("\n"));
    }
    let wasm = std::fs::read(game_wasm).with_context(|| format!("the web game runner {}", game_wasm.display()))?;
    if !wasm.starts_with(b"\0asm") {
        bail!("{} is not a WebAssembly file", game_wasm.display());
    }
    const HOW: &str = "`cargo build --release --target wasm32-unknown-unknown -p rustpg-game && cargo xtask-web`";
    check_runner(&wasm, game_wasm, HOW)?;
    let loader_path = game_wasm.with_extension("js");
    let loader = std::fs::read(&loader_path).with_context(|| format!("the web game runner's loader {} (written by {HOW})", loader_path.display()))?;
    let slug = slug(name);
    let folder = out_dir.join(format!("{slug}-web"));
    let project_root = project.root.canonicalize().unwrap_or_else(|_| project.root.clone());
    let folder_abs = std::fs::create_dir_all(out_dir).ok().and_then(|_| out_dir.canonicalize().ok()).map(|d| d.join(format!("{slug}-web")));
    if folder_abs.as_ref().is_some_and(|f| project_root.starts_with(f) || f.starts_with(&project_root)) {
        bail!("choose an output folder outside the project");
    }
    if folder.exists() {
        if !folder.join("data.pack").exists() {
            bail!("{} already exists and is not an earlier web export; choose another folder or name", folder.display());
        }
        std::fs::remove_dir_all(&folder).with_context(|| format!("removing the earlier export {}", folder.display()))?;
    }
    std::fs::create_dir_all(&folder)?;
    let mut packed = Vec::new();
    for rel in &files {
        if rel == "project.ron" {
            continue;
        }
        packed.push((rel.clone(), game_file(project, &defs, rel)?));
    }
    // The bundled project carries the chosen name (title, storage of settings).
    let mut cfg = project.config.clone();
    cfg.name = name.trim().to_string();
    packed.push(("project.ron".into(), crate::project::ron_text(&cfg)?.into_bytes()));
    let title = name.trim().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let readme = format!(
        "{name}\n\nThe web version: open index.html through a web server (browsers don't run WebAssembly from file:// pages), e.g. `python3 -m http.server` in this folder and http://localhost:8000, or upload {slug}-web.zip to itch.io as an HTML game.\nSave games and settings stay in the player's browser (local storage of the page's site).\n\nMade with R(ust)PG. The game ({WEB_WASM}) is R(ust)PG's game runner, licensed under the MIT License: see {ENGINE_LICENSE_FILE}. Its rules include material of the System Reference Document 5.1 (CC BY 4.0): see SRD-5.1-ATTRIBUTION.txt.\n",
        name = name.trim()
    );
    let out: Vec<(&str, Vec<u8>)> = vec![
        ("index.html", WEB_INDEX.replace("{title}", &title).into_bytes()),
        (WEB_JS, loader),
        (WEB_WASM, wasm),
        ("data.pack", web_pack(&packed)?),
        ("README.txt", readme.into_bytes()),
        (ENGINE_LICENSE_FILE, ENGINE_LICENSE.as_bytes().to_vec()),
        (crate::srd::ATTRIBUTION_FILE, crate::srd::ATTRIBUTION.as_bytes().to_vec()),
    ];
    let mut bytes = 0u64;
    for (n, b) in &out {
        std::fs::write(folder.join(n), b).with_context(|| format!("writing {n}"))?;
        bytes += b.len() as u64;
    }
    let archive = if zip {
        let path = out_dir.join(format!("{slug}-web.zip"));
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&path).with_context(|| format!("creating {}", path.display()))?);
        for (n, b) in &out {
            zw.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).unix_permissions(0o644).last_modified_time(zip_time()))?;
            zw.write_all(b)?;
        }
        zw.finish()?;
        Some(path)
    } else {
        None
    };
    Ok(Exported { folder, archive, files: out.len(), bytes, warnings: check.warnings })
}

/// Zips the bundle folder as `<slug>/…` (keeping the executable's permissions).
/// Now (UTC) as a zip timestamp; without one every entry would be dated 1980.
#[cfg(not(target_arch = "wasm32"))]
pub fn zip_time() -> zip::DateTime {
    let (year, month, day, h, m, s) = crate::starter_update::utc_now();
    zip::DateTime::from_date_and_time(year as u16, month as u8, day as u8, h as u8, m as u8, s as u8).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_zip(folder: &Path, slug: &str, exe_name: &str, path: &Path) -> Result<PathBuf> {
    let path = path.to_path_buf();
    let file = std::fs::File::create(&path).with_context(|| format!("creating {}", path.display()))?;
    let mut zw = zip::ZipWriter::new(file);
    let mut stack = vec![folder.to_path_buf()];
    let mut entries = Vec::new();
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                entries.push(p);
            }
        }
    }
    entries.sort();
    for p in entries {
        let rel = p.strip_prefix(folder)?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        let exe = rel == exe_name;
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            // Unix attributes whatever the host: Linux players need the executable bit.
            .system(zip::System::Unix)
            .unix_permissions(if exe { 0o755 } else { 0o644 })
            .last_modified_time(zip_time())
            .large_file(std::fs::metadata(&p)?.len() >= u32::MAX as u64);
        zw.start_file(format!("{slug}/{rel}"), opts)?;
        zw.write_all(&std::fs::read(&p)?)?;
    }
    zw.finish()?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{Database, SheetDef};
    use crate::map::{Map, Zone, ZoneKind};
    use crate::project::ProjectConfig;

    /// A fake game runner: `head` plus this engine's build tag (as every real runner carries).
    fn tagged(head: &[u8]) -> Vec<u8> {
        [head, crate::ENGINE_BUILD_TAG.as_bytes()].concat()
    }

    #[test]
    fn exports_refuse_runners_of_another_engine() {
        assert_eq!(runner_build(&tagged(b"\0asm")), Some(crate::ENGINE_BUILD));
        assert_eq!(runner_build(b"\0asm no tag here"), None);
        // A bare marker (the scanner's own constant in a debug binary) is skipped.
        assert_eq!(runner_build(b"rustpg-engine-build:xyz rustpg-engine-build:0123456789abcdef;"), Some("0123456789abcdef"));
        let old = check_runner(b"\0asm", Path::new("old.wasm"), "rebuild").unwrap_err().to_string();
        assert!(old.contains("an older engine") && old.contains("rebuild"), "{old}");
        let other = check_runner(b"rustpg-engine-build:0000000000000000;", Path::new("x"), "r").unwrap_err().to_string();
        assert!(crate::ENGINE_BUILD == "0000000000000000" || other.contains("another engine"), "{other}");
        assert!(check_runner(&tagged(b"MZ"), Path::new("x"), "r").is_ok());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("My Game!"), "my-game");
        assert_eq!(slug("  Ünïcode -- Quest 2 "), "n-code-quest-2");
        assert_eq!(slug("!!!"), "game");
    }

    #[test]
    fn runner_names_depend_on_the_host() {
        // The host's runner is the play-test runner `rustpg-game`; the others carry their platform.
        let host = Platform::host();
        for p in Platform::ALL {
            let name = p.game_runner();
            match p {
                Platform::Windows => assert_eq!(name, "rustpg-game.exe"),
                _ if p == host => assert_eq!(name, "rustpg-game"),
                Platform::Linux => assert_eq!(name, "rustpg-game-linux"),
                Platform::MacOS => assert_eq!(name, "rustpg-game-macos"),
            }
        }
    }

    #[test]
    fn export_bundle() {
        let tmp = std::env::temp_dir().join(format!("rustpg_release_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("proj");
        std::fs::create_dir_all(root.join("sprites")).unwrap();
        std::fs::write(root.join("sprites/a.png"), b"png").unwrap();
        std::fs::create_dir_all(root.join("saves")).unwrap();
        std::fs::write(root.join("saves/quick.ron"), b"()").unwrap();
        std::fs::write(root.join("sprites/unused.png"), b"x").unwrap();
        // A 3D model and a file with more of its clips.
        std::fs::create_dir_all(root.join("models")).unwrap();
        std::fs::write(root.join("models/m.glb"), b"glb").unwrap();
        std::fs::write(root.join("models/m_clips.glb"), b"glb").unwrap();
        std::fs::write(root.join("models/sword.glb"), b"glb").unwrap();
        std::fs::write(root.join("models/spare.glb"), b"glb").unwrap();
        let model = crate::defs::ModelDef { clip_files: vec!["models/m_clips.glb".into()], ..crate::defs::ModelDef::new("m", "models/m.glb") };
        // A model no character uses stays out of the game.
        let spare = crate::defs::ModelDef::new("spare", "models/spare.glb");
        let guard = crate::defs::CharacterDef { appearance: crate::defs::Appearance { model: "m".into(), ..Default::default() }, ..crate::defs::CharacterDef::fresh("guard") };
        let sword = crate::defs::ItemDef { model: Some(crate::defs::ItemModel::new("models/sword.glb")), icon: crate::defs::SpriteRef { sheet: "a".into(), ..Default::default() }, ..crate::defs::ItemDef::fresh("sword") };
        let db = Database { sheets: vec![SheetDef { id: "a".into(), image: "sprites/a.png".into(), frame_w: 32, frame_h: 32, ..Default::default() }], models: vec![model, spare], items: vec![sword], characters: vec![guard], ..Default::default() };
        let mut p = Project { root: root.clone(), config: ProjectConfig::new("Test"), db };
        p.save_config().unwrap();
        p.save_defs().unwrap();
        let (_, c) = check(&p);
        assert!(!c.errors.is_empty(), "no maps yet");
        let mut map = Map::new("start", 8, 8);
        map.zones.push(Zone { uid: 1, name: "start".into(), x: 1, y: 1, w: 1, h: 1, kind: ZoneKind::Spawn, triggers: vec![], loot: None, shape: Default::default() });
        p.save_map(&map).unwrap();
        p.config.player = "nobody".into();
        // A translation travels with the game.
        p.config.languages = vec!["de".into(), "fr".into()];
        std::fs::create_dir_all(root.join("lang")).unwrap();
        std::fs::write(root.join("lang/de.ron"), "(name: \"Deutsch\")").unwrap();
        let bin = tmp.join("rustpg-game");
        std::fs::write(&bin, tagged(b"#!/bin/sh\n")).unwrap();
        let out = tmp.join("out");
        let r = export(&p, "Test Quest", Platform::Linux, &bin, &out, true, None, false).unwrap();
        let f = out.join("test-quest");
        assert!(f.join("test-quest").is_file());
        assert!(f.join("data/project.ron").is_file());
        assert!(f.join("data/maps/start.map").is_file());
        assert!(f.join("data/models/m.glb").is_file() && f.join("data/models/m_clips.glb").is_file() && f.join("data/defs/models.ron").is_file());
        assert!(f.join("data/models/sword.glb").is_file(), "items' 3D models are exported");
        assert!(f.join("data/sprites/a.png").is_file());
        assert!(f.join("data/lang/de.ron").is_file(), "translations are exported");
        assert!(r.warnings.iter().any(|w| w.contains("'fr'")), "a language without its file is reported");
        let lic = std::fs::read_to_string(f.join(ENGINE_LICENSE_FILE)).unwrap();
        assert!(lic.starts_with("MIT License") && lic.contains("Jürgen Herrmann"), "the engine's license ships with the game");
        assert_eq!(std::fs::read_to_string(f.join(crate::srd::ATTRIBUTION_FILE)).unwrap(), crate::srd::ATTRIBUTION, "and the SRD's attribution (the runner's rules)");
        assert!(!f.join("data/sprites/unused.png").exists(), "only used files");
        assert!(!f.join("data/models/spare.glb").exists(), "nor unused models");
        let models = std::fs::read_to_string(f.join("data/defs/models.ron")).unwrap();
        assert!(models.contains("\"m\"") && !models.contains("spare"), "and their definitions: {models}");
        assert!(!f.join("data/saves").exists(), "never ship saves");
        assert_eq!(Project::load(&f.join("data")).unwrap().config.name, "Test Quest");
        assert!(r.warnings.iter().any(|w| w.contains("player")));
        let zip_path = r.archive.unwrap();
        let mut za = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        assert!(za.by_name("test-quest/rustpg-LICENSE.txt").is_ok());
        assert!(za.by_name("test-quest/SRD-5.1-ATTRIBUTION.txt").is_ok());
        let exe = za.by_name("test-quest/test-quest").unwrap();
        assert_eq!(exe.unix_mode().map(|m| m & 0o777), Some(0o755));
        drop(exe);
        // Packed: one data.pack instead of the data folder, with every file (the chosen name and the
        // icon too); exporting packed over a loose export replaces it.
        let icon_png = crate::imageio::Rgba::new(4, 4).encode().unwrap();
        export(&p, "Test Quest", Platform::Linux, &bin, &out, false, Some(&icon_png), true).unwrap();
        assert!(!f.join("data").exists() && f.join(crate::pack::PACK_FILE).is_file() && f.join("test-quest").is_file());
        let packed = crate::pack::Pack::open(&f.join(crate::pack::PACK_FILE)).unwrap();
        for rel in ["maps/start.map", "models/sword.glb", "sprites/a.png", "lang/de.ron", crate::icon::ICON_FILE] {
            assert!(packed.read(rel).is_some(), "{rel} is in the pack");
        }
        let cfg: ProjectConfig = ron::from_str(&String::from_utf8(packed.read("project.ron").unwrap().unwrap()).unwrap()).unwrap();
        assert_eq!(cfg.name, "Test Quest");
        assert!(packed.read("sprites/unused.png").is_none(), "only used files");
        // Exporting again replaces the earlier export; a foreign folder is refused.
        export(&p, "Test Quest", Platform::Linux, &bin, &out, false, None, false).unwrap();
        std::fs::create_dir_all(out.join("other")).unwrap();
        assert!(export(&p, "Other", Platform::Linux, &bin, &out, false, None, false).is_err());
        // The web version: one pack with the game's files, the page and the loader.
        let wasm = tmp.join("rustpg-game.wasm");
        std::fs::write(&wasm, tagged(b"\0asm\x01\0\0\0")).unwrap();
        assert!(export_web(&p, "Test Quest", &bin, &out, false).is_err(), "not WebAssembly");
        assert!(export_web(&p, "Test Quest", &wasm, &out, false).is_err(), "no loader beside the module");
        std::fs::write(tmp.join("rustpg-game.js"), "export default function init() {}").unwrap();
        let r = export_web(&p, "Test Quest", &wasm, &out, true).unwrap();
        let w = out.join("test-quest-web");
        assert_eq!(r.folder, w);
        let html = std::fs::read_to_string(w.join("index.html")).unwrap();
        assert!(html.contains("<title>Test Quest</title>") && html.contains("\"rustpg-game.wasm\"") && html.contains("./rustpg-game.js"));
        assert!(html.contains("oncontextmenu=\"return false\"") && html.contains("\"contextmenu\""), "right-click is game input, not the browser's menu");
        assert!(w.join(WEB_JS).is_file() && w.join(WEB_WASM).is_file());
        let packed = read_web_pack(&std::fs::read(w.join("data.pack")).unwrap()).unwrap();
        let names: Vec<&str> = packed.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"maps/start.map") && names.contains(&"sprites/a.png") && names.contains(&"project.ron") && names.contains(&"lang/de.ron"));
        assert!(!names.iter().any(|n| n.starts_with("saves/") || n.contains("unused")), "{names:?}");
        let cfg: ProjectConfig = ron::from_str(std::str::from_utf8(&packed.iter().find(|(n, _)| n == "project.ron").unwrap().1).unwrap()).unwrap();
        assert_eq!(cfg.name, "Test Quest");
        let mut za = zip::ZipArchive::new(std::fs::File::open(out.join("test-quest-web.zip")).unwrap()).unwrap();
        assert!(za.by_name("index.html").is_ok(), "itch.io wants index.html at the zip's root");
        assert!(read_web_pack(b"junk").is_err());
        // Never into the project itself.
        assert!(export(&p, "Test Quest", Platform::Linux, &bin, &root, false, None, false).is_err());
        // Windows: needs a Windows program; its own folder, exe, zip and README next to Linux's.
        assert!(export(&p, "Test Quest", Platform::Windows, &bin, &out, false, None, false).is_err(), "not an exe");
        let win = tmp.join("rustpg-game.exe");
        std::fs::write(&win, tagged(b"MZ\x90\0fake")).unwrap();
        let r = export(&p, "Test Quest", Platform::Windows, &win, &out, true, None, false).unwrap();
        let w = out.join("test-quest-windows");
        assert_eq!(r.folder, w);
        assert!(w.join("test-quest.exe").is_file() && w.join("data/maps/start.map").is_file());
        let readme = std::fs::read_to_string(w.join("README.txt")).unwrap();
        assert!(readme.contains("test-quest.exe") && readme.contains("%APPDATA%\\test-quest\\saves") && readme.contains("\r\n"), "{readme}");
        assert!(f.join("test-quest").is_file(), "the Linux export stays");
        let mut za = zip::ZipArchive::new(std::fs::File::open(out.join("test-quest-windows.zip")).unwrap()).unwrap();
        assert!(za.by_name("test-quest/test-quest.exe").is_ok() && za.by_name("test-quest/data/project.ron").is_ok());
        // macOS: an application bundle named after the game, data in Contents/Resources, an icon.
        assert!(export(&p, "Test Quest", Platform::MacOS, &win, &out, false, None, false).is_err(), "not a Mach-O program");
        let mac = tmp.join("rustpg-game-macos");
        std::fs::write(&mac, tagged(&crate::macsign::tests::tiny_macho(true))).unwrap();
        let icon = crate::imageio::Rgba::new(20, 32).encode().unwrap();
        let r = export(&p, "Test: Quest", Platform::MacOS, &mac, &out, true, Some(&icon), false).unwrap();
        let m = out.join("test-quest-macos");
        assert_eq!(r.folder, m);
        let app = m.join("Test Quest.app/Contents");
        assert!(app.join("MacOS/test-quest").is_file() && app.join("Resources/data/maps/start.map").is_file());
        assert_eq!(Project::load(&app.join("Resources/data")).unwrap().config.name, "Test: Quest");
        // The icon is in the data too: the game window shows it (hero_icon reads it first).
        assert_eq!(std::fs::read(app.join("Resources/data/icon.png")).unwrap(), icon);
        assert_eq!(crate::icon::hero_icon(&Project::load(&app.join("Resources/data")).unwrap()).map(|i| (i.w, i.h)), Some((20, 32)));
        let plist = std::fs::read_to_string(app.join("Info.plist")).unwrap();
        assert!(plist.contains("<string>test-quest</string>") && plist.contains("<string>Test: Quest</string>") && plist.contains("test-quest.icns"), "{plist}");
        let icns = std::fs::read(app.join("Resources/test-quest.icns")).unwrap();
        assert!(icns.starts_with(b"icns") && u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize == icns.len() && icns[8..12] == *b"ic07");
        assert!(std::fs::read_to_string(m.join("README.txt")).unwrap().contains("~/Library/Application Support/test-quest/saves"));
        let res = std::fs::read_to_string(app.join("_CodeSignature/CodeResources")).unwrap();
        assert!(res.contains("<key>Resources/data/maps/start.map</key>") && res.contains("<key>Resources/test-quest.icns</key>"), "the bundle is sealed");
        let mut za = zip::ZipArchive::new(std::fs::File::open(out.join("test-quest-macos.zip")).unwrap()).unwrap();
        let exe = za.by_name("test-quest/Test Quest.app/Contents/MacOS/test-quest").unwrap();
        assert_eq!(exe.unix_mode().map(|m| m & 0o777), Some(0o755));
        assert!(exe.last_modified().is_some_and(|t| t.year() >= 2025), "dated, not 1980");
        drop(exe);
        // Renamed game: the earlier bundle (other app name) is still recognised and replaced.
        export(&p, "Test Quest!", Platform::MacOS, &mac, &out, false, None, false).unwrap();
        // Packed, the app keeps data.pack in its Resources, sealed with the rest.
        export(&p, "Test Quest!", Platform::MacOS, &mac, &out, false, None, true).unwrap();
        let res = m.join("Test Quest!.app/Contents/Resources");
        assert!(res.join(crate::pack::PACK_FILE).is_file() && !res.join(DATA_DIR).exists());
        assert!(std::fs::read_to_string(m.join("Test Quest!.app/Contents/_CodeSignature/CodeResources")).unwrap().contains("<key>Resources/data.pack</key>"));
        export(&p, "Test Quest!", Platform::MacOS, &mac, &out, false, None, false).unwrap();
        assert!(!m.join("Test Quest.app").exists() && m.join("Test Quest!.app/Contents/MacOS/test-quest").is_file());
        assert!(!m.join("Test Quest!.app/Contents/Resources/test-quest.icns").exists() && !std::fs::read_to_string(m.join("Test Quest!.app/Contents/Info.plist")).unwrap().contains("icns"));
        assert_eq!(app_bundle("../a/b", "x"), "ab.app");
        assert_eq!(app_bundle(" /: ", "my-game"), "my-game.app");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
