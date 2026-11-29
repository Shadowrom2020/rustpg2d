//! Exporting the game (the Publishing page): a standalone copy for Linux, Windows and / or
//! macOS (an application bundle), on request a zip of each, an AppImage and a Flatpak bundle
//! (`package.rs`, on Linux), and the web version. Before that the pre-flight: what stands in
//! the way of an export, and what a creator should know of before giving the game away.

use std::path::PathBuf;

use rustpg2d_engine::release::{self, Platform};

use crate::package;
use crate::workspace::Workspace;

/// What an export produces besides the game folder.
#[derive(Clone, Debug)]
pub struct ExportOpts {
    /// Bundles for these platforms.
    pub linux: bool,
    pub windows: bool,
    pub macos: bool,
    /// The web version (WebAssembly + `data.pack` + `index.html`).
    pub web: bool,
    pub zip: bool,
    pub appimage: bool,
    pub flatpak: bool,
    /// Flatpak application id.
    pub app_id: String,
    /// Flatpak runtime branch (`package::FLATPAK_RUNTIMES`).
    pub runtime: String,
    /// Icon PNG of the packages and the macOS app ("" = the player character).
    pub icon: String,
    /// The game's files in one `data.pack` (else a `data` folder of loose files).
    pub pack: bool,
}

impl ExportOpts {
    /// The platforms ticked.
    pub fn platforms(&self) -> Vec<Platform> {
        Platform::ALL
            .into_iter()
            .filter(|p| match p {
                Platform::Linux => self.linux,
                Platform::Windows => self.windows,
                Platform::MacOS => self.macos,
            })
            .collect()
    }
}

impl Default for ExportOpts {
    fn default() -> Self {
        let host = Platform::host();
        ExportOpts {
            linux: host == Platform::Linux,
            windows: host == Platform::Windows,
            macos: host == Platform::MacOS,
            web: false,
            zip: false,
            appimage: false,
            flatpak: false,
            app_id: String::new(),
            runtime: package::FLATPAK_RUNTIMES[0].into(),
            icon: String::new(),
            pack: true,
        }
    }
}

/// Where the game's icon comes from ([`Workspace::game_icon`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconFrom {
    /// The project's `icon.png`.
    File,
    Portrait,
    Model,
    Emblem,
}

impl IconFrom {
    pub fn name(self) -> &'static str {
        match self {
            IconFrom::File => "file",
            IconFrom::Portrait => "portrait",
            IconFrom::Model => "model",
            IconFrom::Emblem => "emblem",
        }
    }

    /// Where it comes from, in words.
    pub fn said(self) -> &'static str {
        match self {
            IconFrom::File => "The project's icon.png",
            IconFrom::Portrait => "The player's portrait (the project has no icon.png)",
            IconFrom::Model => "The player model's head and shoulders (no icon.png, no portrait)",
            IconFrom::Emblem => "R(ust)PG2D's emblem (no icon.png, portrait or player model)",
        }
    }
}

/// The sizes the icon is written in, in words.
pub const ICON_SIZES: &str = "The game's window shows it at 16, 32 and 64 px, the macOS app at 128, 256 and 512 px; the AppImage and the Flatpak take the picture as it is (as a 256 px icon). A square picture of 256 px or more suits all.";

/// The oldest glibc the game binary runs on, as a note for the dialog (None = unknown).
pub fn glibc_note(bin: &std::path::Path) -> Option<(String, bool)> {
    let (maj, min) = package::glibc_needed(&std::fs::read(bin).ok()?)?;
    // 2.34: Debian 12, Ubuntu 22.04, Fedora 35, RHEL 9 and newer.
    let wide = (maj, min) <= (2, 34);
    let text = if wide {
        format!("Runs on Linux with glibc {maj}.{min} or newer (Debian 12, Ubuntu 22.04, Fedora 35, RHEL 9 and later), and in Flatpak.")
    } else {
        format!("This game executable needs glibc {maj}.{min}: older distributions (and Flatpak runtimes with an older glibc) can't start it. Rebuild rustpg2d-game from this R(ust)PG2D version.")
    };
    Some((text, wide))
}

/// Cargo's target triple of a platform's game runner (cross builds: `target/<triple>/release`).
fn triple(platform: Platform) -> &'static str {
    match platform {
        Platform::Linux => "x86_64-unknown-linux-gnu",
        Platform::Windows => "x86_64-pc-windows-gnu",
        // lipo of the aarch64 and x86_64 builds (made on a Mac; CI's macOS job).
        Platform::MacOS => "universal-apple-darwin",
    }
}

/// The folders a packaged R(ust)PG2D keeps game runners in: next to the editor, and in a macOS
/// app also `Contents/Resources` (only Mach-O code may sit next to the editor in `Contents/MacOS`).
fn runner_dirs(dir: &std::path::Path) -> [PathBuf; 2] {
    [dir.to_path_buf(), dir.join("..").join("Resources")]
}

/// R(ust)PG2D's game runner for `platform` to ship (`Platform::game_runner`): the one a packaged
/// R(ust)PG2D ships next to the editor (all of them); inside a cargo target folder a release
/// build if there is one (also a cross build in `target/<triple>/release`), else the debug
/// build. Returns (path, is a debug build).
pub fn game_binary(platform: Platform) -> Option<(PathBuf, bool)> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let name = platform.game_runner();
    let in_target = dir.file_name().is_some_and(|n| n == "debug" || n == "release");
    if !in_target {
        return runner_dirs(dir).into_iter().map(|d| d.join(name)).find(|p| p.is_file()).map(|p| (p, false));
    }
    let target = dir.parent()?;
    // A cross build keeps cargo's name (`rustpg2d-game`, `.exe`).
    let cargo_name = if platform == Platform::Windows { "rustpg2d-game.exe" } else { "rustpg2d-game" };
    for rel in [target.join("release").join(name), target.join(triple(platform)).join("release").join(cargo_name)] {
        if rel.is_file() {
            return Some((rel, false));
        }
    }
    let debug = dir.file_name().is_some_and(|n| n == "debug");
    let next_to = dir.join(name);
    next_to.is_file().then_some((next_to, debug))
}

/// The game runner compiled for the web (`rustpg2d-game.wasm`): next to the editor (packaged
/// R(ust)PG2D ships it), else in the cargo target folder
/// (`cargo build --release --target wasm32-unknown-unknown -p rustpg2d-game`).
pub fn web_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if let Some(p) = runner_dirs(dir).into_iter().map(|d| d.join(release::WEB_WASM)).find(|p| p.is_file()) {
        return Some(p);
    }
    let in_target = dir.file_name().is_some_and(|n| n == "debug" || n == "release");
    // (What `cargo xtask-web` writes: the module with its loader beside it; the bare build of
    // `cargo build --target wasm32-unknown-unknown` has no loader, and the export needs one.)
    let target = dir.parent()?;
    [target.join("web").join(release::WEB_WASM), target.join("wasm32-unknown-unknown/release").join(release::WEB_WASM)].into_iter().find(|p| in_target && p.is_file() && p.with_extension("js").is_file())
}

/// The folder the editor's program is in: where a game runner it doesn't find goes.
fn editor_dir() -> String {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.display().to_string())).unwrap_or_else(|| "the editor's folder".into())
}

pub const NO_WEB_RUNNER: &str = "rustpg2d-game.wasm (the web game runner) and its loader rustpg2d-game.js were not found beside the editor. Packaged R(ust)PG2D includes them; from source: `rustup target add wasm32-unknown-unknown`, `cargo build --release --target wasm32-unknown-unknown -p rustpg2d-game`, then `cargo xtask-web` (writes both into target/web, where the editor finds them).";

/// How to get a missing game runner (the dialog and the error): where it goes (beside the
/// editor) and how it is built.
pub fn missing_runner(platform: Platform) -> String {
    let dir = editor_dir();
    let name = platform.game_runner();
    match platform {
        Platform::Windows if Platform::host() != Platform::Windows => format!(
            "{name} (the Windows game runner) was not found. Put it beside the editor, into {dir} (packaged R(ust)PG2D has it there); from source: `cargo build --release --target x86_64-pc-windows-gnu -p rustpg2d-game` (needs the MinGW-w64 cross compiler), which the editor finds in target/x86_64-pc-windows-gnu/release."
        ),
        Platform::MacOS if Platform::host() != Platform::MacOS => format!(
            "{name} (the macOS game runner, a universal binary) was not found. Put it beside the editor, into {dir}, under that name (packaged R(ust)PG2D has it there); from source it has to be built on a Mac (see README, Exporting for macOS)."
        ),
        Platform::Linux if Platform::host() != Platform::Linux => format!(
            "{name} (the Linux game runner) was not found. Put it beside the editor, into {dir}, under that name (the R(ust)PG2D downloads for Windows and macOS have it there); from source: build rustpg2d-game on Linux."
        ),
        _ => format!("{name} was not found beside the editor ({dir}). Build it with `cargo build --release -p rustpg2d-game`."),
    }
}

/// What stands in the way of the runners an export with `opts` needs, as the export itself would
/// refuse them: a runner that isn't there (where it goes, how it is made), and one made from
/// another engine build than this editor's (it might not read what the editor writes). The web
/// runner the same way, and its loader. Both the pre-flight and the export ask this first.
pub fn runner_stops(opts: &ExportOpts) -> Vec<String> {
    let mut stops = Vec::new();
    let other = |runner: &std::path::Path, tag: Option<String>, rebuild: &str| {
        (tag.as_deref() != Some(rustpg2d_engine::ENGINE_BUILD)).then(|| {
            format!(
                "{} was built from {} than this editor, so the exported game might not read this project. Rebuild it from the editor's sources ({rebuild}), or use the runner that came with this R(ust)PG2D.",
                runner.display(),
                if tag.is_some() { "another engine" } else { "an older engine" }
            )
        })
    };
    for platform in opts.platforms() {
        match game_binary(platform) {
            Some((b, _)) => stops.extend(other(&b, runner_tag(&b), "`cargo build --release -p rustpg2d-game`")),
            None => stops.push(missing_runner(platform)),
        }
    }
    if opts.web {
        match web_binary() {
            Some(w) if !w.with_extension("js").is_file() => stops.push(format!("{} has no loader beside it ({}): `cargo xtask-web` writes both.", w.display(), w.with_extension("js").display())),
            Some(w) => stops.extend(other(&w, runner_tag(&w), "`cargo build --release --target wasm32-unknown-unknown -p rustpg2d-game`, then `cargo xtask-web`")),
            None => stops.push(NO_WEB_RUNNER.into()),
        }
    }
    stops
}


/// The engine build a game runner was made from (`release::runner_build`), read once per file
/// as it is now (a runner is big; the pre-flight asks often).
fn runner_tag(path: &std::path::Path) -> Option<String> {
    type Seen = std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, u64, Option<String>)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let meta = std::fs::metadata(path).ok()?;
    let now = (meta.modified().ok(), meta.len());
    let mut seen = SEEN.lock().ok()?;
    let seen = seen.get_or_insert_with(Default::default);
    if let Some((time, len, tag)) = seen.get(path) {
        if (*time, *len) == now {
            return tag.clone();
        }
    }
    let tag = std::fs::read(path).ok().and_then(|bytes| release::runner_build(&bytes).map(str::to_string));
    seen.insert(path.to_path_buf(), (now.0, now.1, tag.clone()));
    tag
}

/// Whether the game runner `exe` was built from this editor's engine (it prints its build when
/// asked with `--engine-build`): a runner of another engine may not read the maps and definitions
/// this editor writes. The Play tab's *Own window* refuses such a runner; the agents' `play_test`
/// runs it with this sentence as a warning.
pub fn runner_check(exe: &std::path::Path) -> Result<(), String> {
    runner_check_within(exe, std::time::Duration::from_secs(5))
}

fn runner_check_within(exe: &std::path::Path, wait: std::time::Duration) -> Result<(), String> {
    use std::io::Read;
    if !exe.is_file() {
        return Err(format!("The game runner {} was not found: build it (cargo build -p rustpg2d-game).", exe.display()));
    }
    // (Its name, not its whole path: the sentence goes into the editor's message line.)
    let name = exe.file_name().map_or_else(|| exe.display().to_string(), |n| n.to_string_lossy().into_owned());
    let differs = || format!("The game runner {name} was built from another engine version than this editor and may not read this project: rebuild it (cargo build -p rustpg2d-game).");
    let mut child = std::process::Command::new(exe)
        .arg("--engine-build")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("The game runner {} could not be started: {e}", exe.display()))?;
    // (A runner too old to know `--engine-build` would open its window and stay: it is stopped.)
    let until = std::time::Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(differs());
            }
        }
    }
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
    if out.trim() == rustpg2d_engine::ENGINE_BUILD {
        Ok(())
    } else {
        Err(differs())
    }
}

/// What the Publishing page says before an export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preflight {
    /// What stands in the way: nothing is exported while one of these is there.
    pub stops: Vec<String>,
    /// Worth knowing; the export goes through.
    pub notes: Vec<String>,
    /// What will be written where, for what was ticked.
    pub writes: Vec<String>,
    /// Notes that lead somewhere to be mended: (the note's index in `notes`, where).
    pub leads: Vec<(usize, Lead)>,
}

/// Where a note of the pre-flight leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// The Languages page: translations missing.
    Languages,
    /// *Clean up unused files*.
    Cleanup,
}

impl Lead {
    /// The link's words.
    pub fn label(self) -> &'static str {
        match self {
            Lead::Languages => "Translate them",
            Lead::Cleanup => "Clean up unused files",
        }
    }
}

impl Workspace {
    /// The head and shoulders of the project's player character, rendered for the game's icon
    /// (`None` without a player character, a model to draw, or a graphics adapter).
    pub fn model_icon(&self) -> Option<rustpg2d_engine::imageio::Rgba> {
        if self.gpu == crate::Gpu::No {
            return None;
        }
        let def = self.project.db.character(&self.project.config.player)?;
        let img = self.assets.models.bust_image(&self.project.db, &def.appearance)?;
        let rgba = rustpg2d_engine::imageio::Rgba { w: img.width as u32, h: img.height as u32, px: img.bytes };
        rustpg2d_engine::icon::fit_icon(&rgba)
    }

    /// The game's icon as an export makes it, and where it comes from: the project's `icon.png`,
    /// else the player's portrait, else the player model's head and shoulders, else R(ust)PG2D's
    /// emblem (`package::icon` without a typed file).
    pub fn game_icon(&self) -> (IconFrom, rustpg2d_engine::imageio::Rgba) {
        use rustpg2d_engine::icon;
        let own = std::fs::read(self.project.path(icon::ICON_FILE)).ok().and_then(|b| rustpg2d_engine::imageio::Rgba::decode(&b).ok()).filter(|i| i.w > 0 && i.h > 0);
        if let Some(i) = own {
            return (IconFrom::File, i);
        }
        if let Some(i) = icon::hero_icon(&self.project) {
            return (IconFrom::Portrait, i);
        }
        if let Some(i) = self.model_icon() {
            return (IconFrom::Model, i);
        }
        (IconFrom::Emblem, icon::emblem())
    }

    /// The game's icon from a picture: `Some(file)` (a PNG) is copied into the project as
    /// `icon.png`; `None` puts the project's `icon.png` aside (into `editor/backup/`), so the
    /// player's portrait or model is the icon again.
    pub fn set_game_icon(&mut self, file: Option<&std::path::Path>) -> Result<String, String> {
        let dest = self.project.path(rustpg2d_engine::icon::ICON_FILE);
        let said = match file {
            Some(file) => {
                let bytes = std::fs::read(file).map_err(|e| format!("{} can't be read: {e}", file.display()))?;
                let img = rustpg2d_engine::imageio::Rgba::decode(&bytes).map_err(|_| format!("{} isn't a PNG picture", file.display()))?;
                std::fs::write(&dest, &bytes).map_err(|e| format!("{} can't be written: {e}", dest.display()))?;
                format!("The game's icon is {} ({}x{}), kept in the project as {}", file.display(), img.w, img.h, rustpg2d_engine::icon::ICON_FILE)
            }
            None => {
                if !dest.is_file() {
                    return Err(format!("The project has no {}: the icon is already the hero's portrait or model", rustpg2d_engine::icon::ICON_FILE));
                }
                let aside = self.project.root.join("editor").join("backup").join(rustpg2d_engine::icon::ICON_FILE);
                std::fs::create_dir_all(aside.parent().expect("a folder")).map_err(|e| e.to_string())?;
                std::fs::rename(&dest, &aside).map_err(|e| format!("{} can't be moved aside: {e}", dest.display()))?;
                format!("The game's icon is the hero's again ({} was put into editor/backup)", rustpg2d_engine::icon::ICON_FILE)
            }
        };
        self.watch_note(&dest);
        if let Some(pf) = &mut self.project_file {
            pf.check_soon();
        }
        self.set_status(said.clone());
        Ok(said)
    }

    /// Where exports go unless the creator says otherwise: `releases` beside the project file
    /// (or folder), never in its working copy.
    pub fn default_export_dir(&self) -> PathBuf {
        self.project_parent().map(|p| p.join("releases")).unwrap_or_else(|| PathBuf::from("releases"))
    }

    /// The export's options as a creator starts with them: this computer's platform, a zip, the
    /// app id made from the game's name.
    pub fn default_export_opts(&self) -> ExportOpts {
        ExportOpts { zip: true, app_id: package::default_app_id(&release::slug(&self.project.config.name)), ..Default::default() }
    }

    /// What stands in the way of exporting the game as `name` into `out` with `opts`, what is
    /// worth knowing, and what would be written.
    pub fn export_preflight(&self, name: &str, out: &str, opts: &ExportOpts) -> Preflight {
        let mut p = Preflight::default();
        let (_, check) = release::check(&self.project);
        p.stops.extend(check.errors);
        p.notes.extend(check.warnings);
        if name.trim().is_empty() {
            p.stops.push("The game needs a name.".into());
        }
        if out.trim().is_empty() {
            p.stops.push("Say where the export goes (a folder).".into());
        }
        let platforms = opts.platforms();
        if platforms.is_empty() && !opts.web {
            p.stops.push("Choose at least one platform (Linux, Windows, macOS, Web).".into());
        }
        let slug = release::slug(name);
        let out = out.trim().trim_end_matches(['/', '\\']);
        let sep = std::path::MAIN_SEPARATOR;
        // Every ticked platform's runner (and the web's): there, and of this editor's engine.
        p.stops.extend(runner_stops(opts));
        for platform in &platforms {
            if let Some((b, true)) = game_binary(*platform) {
                p.notes.push(format!("Only a debug build of the game was found ({}). It works but runs slower; `cargo build --release -p rustpg2d-game` gives a fast one.", b.display()));
            }
            p.writes.push(match platform {
                Platform::Linux => format!("Linux: {out}{sep}{slug}{sep}{slug} (run it to play); saves go to {}", Platform::Linux.saves_hint(&slug)),
                Platform::Windows => format!("Windows: {out}{sep}{}{sep}{slug}.exe; saves go to {}", Platform::Windows.folder(&slug), Platform::Windows.saves_hint(&slug)),
                Platform::MacOS => format!("macOS: {out}{sep}{}{sep}{}; saves go to {}", Platform::MacOS.folder(&slug), release::app_bundle(name, &slug), Platform::MacOS.saves_hint(&slug)),
            });
        }
        // Packs whose makers ask to be named, and aren't in the game's credits.
        let unnamed = self.credits_missing();
        if !unnamed.is_empty() {
            p.notes.push(format!("The game's credits don't hold: {}. The packs this game uses ask to be named (Packs in this game, above).", unnamed.join("; ")));
        }
        if opts.web {
            p.writes.push(format!("Web: {out}{sep}{slug}-web{sep}index.html (serve the folder, or upload {slug}-web.zip to itch.io); saves stay in the player's browser"));
        }
        if opts.appimage {
            p.writes.push(format!("AppImage: {out}{sep}{slug}-x86_64.AppImage"));
        }
        if opts.flatpak {
            if let Err(e) = package::check_app_id(opts.app_id.trim()) {
                p.stops.push(format!("The Flatpak app id {e}"));
            }
            if !package::flatpak_available() {
                p.stops.push("Flatpak bundles need the flatpak command (install Flatpak with your package manager).".into());
            }
            p.writes.push(format!("Flatpak: {out}{sep}{slug}.flatpak (saves in ~/.var/app/{}/data/{slug}/saves)", opts.app_id.trim()));
        }
        if opts.linux {
            if let Some((note, wide)) = game_binary(Platform::Linux).and_then(|(b, _)| glibc_note(&b)) {
                if !wide {
                    p.notes.push(note);
                }
            }
        }
        // Languages the game is offered in with texts not translated (players read the original).
        for l in self.languages().into_iter().filter(|l| l.done < l.total) {
            let missing = l.total - l.done;
            let name = if l.name.chars().all(|c| (c as u32) < 0x250) && !l.name.is_empty() { format!("{} ({})", l.name, l.code) } else { l.code.clone() };
            p.leads.push((p.notes.len(), Lead::Languages));
            p.notes.push(format!("{name}: {} of {} without a translation (players see them as written).", crate::words::count_of(missing, "text"), l.total));
        }
        // Files nothing uses: the export leaves them out; they can be cleaned up.
        if let Ok(unused) = rustpg2d_engine::unused::find_in(&self.project) {
            let files: usize = unused.defs.iter().filter(|d| !d.tool).map(|d| d.files.len()).sum::<usize>() + unused.files.len();
            let bytes: u64 = unused.defs.iter().filter(|d| !d.tool).map(|d| d.bytes).sum::<u64>() + unused.files.iter().map(|f| f.1).sum::<u64>();
            if files > 0 {
                p.leads.push((p.notes.len(), Lead::Cleanup));
                p.notes.push(format!("{}, {}, that nothing in the game uses: the export leaves them out, and they can be cleaned up.", crate::words::count_of(files, "file"), crate::cleanup::size(bytes)));
            }
        }
        // What the project check found, when it was run.
        let (errors, warnings) = self.problems.counts();
        if errors > 0 {
            p.notes.push(format!("The project check lists {errors} error{} ({warnings} warning{}): see Problems.", if errors == 1 { "" } else { "s" }, if warnings == 1 { "" } else { "s" }));
        } else if self.problems.status() == "-" {
            p.notes.push("The project wasn't checked yet: Check the project (Problems) looks for what players would run into.".into());
        }
        p
    }

}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A stand-in for `rustpg2d-game`: a shell script that answers `--engine-build` with `body`.
    fn fake_runner(dir: &std::path::Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// The check, tried again while another test thread's fork still holds the new script open
    /// (`Text file busy`).
    fn check(exe: &std::path::Path, wait: Duration) -> Result<(), String> {
        for _ in 0..20 {
            match runner_check_within(exe, wait) {
                Err(e) if e.contains("could not be started") => std::thread::sleep(Duration::from_millis(50)),
                r => return r,
            }
        }
        runner_check_within(exe, wait)
    }

    #[test]
    fn the_games_icon_is_picked_from_a_picture_and_put_aside_again() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("game")).unwrap();
        crate::files::create_project(&dir.join("game")).unwrap();
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        // Without an icon.png (and, here, without graphics to draw the hero): the emblem.
        let (from, img) = ws.game_icon();
        assert!(matches!(from, IconFrom::Emblem | IconFrom::Portrait), "{from:?}");
        assert!(img.w > 0);
        // A picture picked: copied in as icon.png, what the export takes.
        let png = rustpg2d_engine::imageio::Rgba::new(48, 32).encode().unwrap();
        std::fs::write(dir.join("mine.png"), &png).unwrap();
        ws.set_game_icon(Some(&dir.join("mine.png"))).unwrap();
        assert_eq!(std::fs::read(dir.join("game/icon.png")).unwrap(), png);
        let (from, img) = ws.game_icon();
        assert_eq!((from, img.w, img.h), (IconFrom::File, 48, 32));
        assert_eq!(package::icon(&ws.project, "", &|| None).unwrap(), png);
        // Not a picture: refused, the icon stays.
        std::fs::write(dir.join("notes.png"), "not a picture").unwrap();
        assert!(ws.set_game_icon(Some(&dir.join("notes.png"))).unwrap_err().contains("isn't a PNG"));
        assert_eq!(ws.game_icon().0, IconFrom::File);
        // The hero's again: the file is put aside, not lost; twice says so.
        ws.set_game_icon(None).unwrap();
        assert!(!dir.join("game/icon.png").exists() && dir.join("game/editor/backup/icon.png").is_file());
        assert_ne!(ws.game_icon().0, IconFrom::File);
        assert!(ws.set_game_icon(None).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_preflight_names_missing_translations_and_unused_files_with_where_to_mend_them() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-preflight-leads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let mut q = rustpg2d_engine::quest::QuestDef { id: "errand".into(), title: "An errand".into(), ..Default::default() };
        q.description = "Bring the elder her basket.".into();
        ws.project.db.quests.push(q);
        ws.save_defs();
        ws.add_language("de").unwrap();
        std::fs::create_dir_all(dir.join("sprites")).unwrap();
        std::fs::write(dir.join("sprites").join("stray.png"), vec![0u8; 2048]).unwrap();
        let p = ws.export_preflight("Game", "/tmp/out", &ExportOpts { linux: true, ..Default::default() });
        let lead = |l: Lead| p.leads.iter().find(|(_, x)| *x == l).map(|(k, _)| p.notes[*k].clone());
        let de = lead(Lead::Languages).expect("a language without its translations");
        assert!(de.contains("(de)") && de.contains("without a translation"), "{de}");
        let files = lead(Lead::Cleanup).expect("the stray file");
        assert!(files.starts_with("1 file, ") && files.contains("leaves them out"), "{files}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_runner_of_another_engine_is_refused() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-runner-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let same = fake_runner(&dir, "same", &format!("echo {}", rustpg2d_engine::ENGINE_BUILD));
        assert_eq!(check(&same, Duration::from_secs(5)), Ok(()));
        let other = fake_runner(&dir, "other", "echo 0123456789abcdef");
        let e = check(&other, Duration::from_secs(5)).unwrap_err();
        assert!(e.contains("another engine version") && e.contains("cargo build -p rustpg2d-game"), "{e}");
        // (Too old to know the word: it doesn't answer, and is stopped.)
        let old = fake_runner(&dir, "old", "exec sleep 30");
        assert!(check(&old, Duration::from_millis(300)).unwrap_err().contains("another engine version"));
        assert!(check(&dir.join("missing"), Duration::from_secs(5)).unwrap_err().contains("was not found"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
