//! R(ust)PG game runner.
// No console window on Windows (output goes to the terminal it was started from, if any).
#![cfg_attr(windows, windows_subsystem = "windows")]
//!
//! Usage: rustpg-game [PROJECT_DIR] [--map NAME] [--spawn NAME] [--pos X,Y] [--no-title] [--dev] [--lang CODE]
//!
//! Without PROJECT_DIR a released game runs the project in `data/` next to the executable
//! (saves in `~/.local/share/<game>/saves`); otherwise `example_project` is used.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use gfx::prelude::*;
use rustpg_engine::paths;
use rustpg_engine::project::{Project, ProjectConfig};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::say::{log_note, log_panics, log_path, open_log, List};

/// Output of automated runs and errors: the terminal.
macro_rules! say {
    ($($t:tt)*) => {{
        println!($($t)*);
    }};
}

mod words;

/// Project folder and whether it is the bundle next to the executable.
fn default_root() -> (PathBuf, bool) {
    match paths::bundled_root() {
        Some(r) => (r, true),
        None => (PathBuf::from("example_project"), false),
    }
}

/// The game's usage (`--help`).
const USAGE: &str = "usage: rustpg-game [PROJECT_DIR] [--map NAME] [--spawn NAME] [--pos X,Y] [--no-title] [--cutscene ID|FUNCTION [--cutscene-at SECS]] [--load SAVE_FILE] [--saves DIR] [--dev] [--lang CODE]\n       rustpg-game --help | --version | --engine-build";

/// What `--help` / `-h` (the usage) and `--version` / `-V` print; None for any other start.
fn help_or_version(args: impl Iterator<Item = String>) -> Option<String> {
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            // (A value that happens to look like one is a value.)
            "--map" | "--spawn" | "--pos" | "--cutscene" | "--cutscene-at" | "--lang" | "--load" | "--saves" => {
                args.next();
            }
            "-h" | "--help" => return Some(USAGE.to_string()),
            "-V" | "--version" => return Some(format!("rustpg-game {}", env!("CARGO_PKG_VERSION"))),
            _ => {}
        }
    }
    None
}

/// Where the game named `name` in `root` keeps its save games: in the folder `--saves` names (the editor's, for a project
/// file), a released one in the user's data folder (it may lie in a read-only folder), any other in the project.
fn saves_dir(root: &std::path::Path, name: &str) -> PathBuf {
    if let Some(dir) = saves_arg(std::env::args().skip(1)) {
        return dir;
    }
    let released = root_arg().is_none() && default_root().1;
    released.then(|| paths::user_saves_dir(name)).flatten().unwrap_or_else(|| root.join("saves"))
}

/// Begins the game's log (`log.txt` beside its saves, `RUSTPG_LOG`: `say.rs`): what it says is lost where no terminal
/// shows it. None for a folder that holds no project.
fn begin_log(root: &std::path::Path, name: &str) {
    if !rustpg_engine::sys::exists(&root.join("project.ron")) {
        return;
    }
    let Some(path) = log_path(&saves_dir(root, name)) else { return };
    let head = format!("{name}: R(ust)PG {}, engine build {}, {} {}", env!("CARGO_PKG_VERSION"), rustpg_engine::ENGINE_BUILD, std::env::consts::OS, std::env::consts::ARCH);
    match open_log(&path, &head) {
        Ok(()) => log_panics(),
        Err(e) => rustpg_engine::say!(Game, "no log in {}: {e}", path.display()),
    }
}

/// The folder `--saves DIR` names, if any.
fn saves_arg(args: impl Iterator<Item = String>) -> Option<PathBuf> {
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--saves" => return args.next().filter(|d| !d.is_empty()).map(PathBuf::from),
            "--map" | "--spawn" | "--pos" | "--cutscene" | "--cutscene-at" | "--lang" | "--load" => {
                args.next();
            }
            _ => {}
        }
    }
    None
}

/// The project folder given on the command line, if any.
fn root_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--map" | "--spawn" | "--pos" | "--cutscene" | "--cutscene-at" | "--lang" | "--load" | "--saves" => {
                args.next();
            }
            s if s.starts_with('-') => {}
            s => return Some(PathBuf::from(s)),
        }
    }
    None
}

fn parse_args() -> Result<(PathBuf, StartOptions)> {
    let mut root = default_root().0;
    let mut start = StartOptions::default();
    let mut no_title = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "--map" => start.map = Some(value()?),
            "--no-title" => no_title = true,
            "--dev" => start.dev = true,
            "--lang" => start.lang = Some(value()?),
            "--engine-build" => {}
            "--spawn" => start.spawn = Some(value()?),
            "--cutscene" => start.cutscene = Some(value()?),
            "--load" => start.load = Some(PathBuf::from(value()?)),
            // (Read by `saves_dir`, before the window opens.)
            "--saves" => {
                value()?;
            }
            "--cutscene-at" => start.cutscene_at = value()?.trim().parse().context("--cutscene-at expects seconds")?,
            "--pos" => {
                let v = value()?;
                let (x, y) = v.split_once(',').context("--pos expects X,Y")?;
                start.pos = Some(vec2(x.trim().parse()?, y.trim().parse()?));
            }
            s if s.starts_with('-') => bail!("unknown option {s}"),
            s => root = PathBuf::from(s),
        }
    }
    // The title screen is skipped when starting somewhere specific (editor play-tests).
    start.title = !no_title && start.map.is_none() && start.spawn.is_none() && start.pos.is_none() && start.load.is_none();
    Ok((root, start))
}

/// The project `window_conf` loaded for the window icon, taken over by `main` when it is the
/// same folder.
static PRELOADED: std::sync::Mutex<Option<(PathBuf, Project)>> = std::sync::Mutex::new(None);

fn preloaded(root: &std::path::Path) -> Option<Project> {
    PRELOADED.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|(r, _)| r == root).map(|(_, p)| p)
}

/// What the window of the game in `root` is titled: the project's name. (Read through `sys`: an exported game's
/// `project.ron` is in its `data.pack`.)
fn window_title(root: &std::path::Path) -> String {
    rustpg_engine::sys::read_to_string(&root.join("project.ron"))
        .ok()
        .and_then(|s| ron::from_str::<ProjectConfig>(&s).ok())
        .map(|c| c.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "R(ust)PG".to_owned())
}

fn window_conf() -> gfx::conf::Conf {
    // (`RUSTPG_PERF`: the loading report counts from here.)
    rustpg_engine::perf::start();
    // The engine build stays readable in the binary: the editor's exports check it.
    std::hint::black_box(rustpg_engine::ENGINE_BUILD_TAG);
    rustpg_engine::desktop::startup("The game");
    if std::env::args().any(|a| a == "--engine-build") {
        println!("{}", rustpg_engine::ENGINE_BUILD);
        std::process::exit(0);
    }
    // `--help` / `--version`: said before anything is read or a window opens.
    if let Some(text) = help_or_version(std::env::args().skip(1)) {
        println!("{text}");
        std::process::exit(0);
    }
    // The window is titled with the game's name.
    let root = root_arg().unwrap_or_else(|| default_root().0);
    // (A checkout's example_project has most of its files in the starter library; every other project is left alone.)
    rustpg_checkout::fill_opened(&root, "game");
    let title = window_title(&root);
    // The window icon: the player character, else R(ust)PG's emblem. The project read here
    // is handed to `main` (it used to be loaded twice).
    // (A project of a version before 0.45.0 is refused in `game_main`, not read here.)
    let mut watch = rustpg_engine::perf::Watch::start();
    let project = if rustpg_engine::project::made_before_045(&root) { None } else { Project::load(&root).ok() };
    if let Some(p) = &project {
        watch.step("load", "project_read", &format!("maps={} models={} items={} props={} characters={} sheets={}", p.list_maps().len(), p.db.models.len(), p.db.items.len(), p.db.props.len(), p.db.characters.len(), p.db.textures.len()));
    }
    begin_log(&root, project.as_ref().map_or(&title, |p| &p.config.name));
    let icon = project.as_ref().and_then(rustpg_engine::icon::hero_icon).unwrap_or_else(rustpg_engine::icon::emblem);
    watch.step("load", "window_icon", &format!("title={title:?}"));
    if let Some(p) = project {
        *PRELOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some((root.clone(), p));
    }
    gfx::conf::Conf {
        window_title: title,
        icon: Some(rustpg_engine::icon::window_icon(&icon)),
        window_width: 1280,
        window_height: 720,
        default_filter_mode: FilterMode::Linear,
        // `RUSTPG_VSYNC=0`: frames as fast as they come (measuring).
        vsync: std::env::var("RUSTPG_VSYNC").map_or(true, |v| v != "0"),
        ..Default::default()
    }
}

fn main() {
    // What is said from the start on (the project being read) is the game's (`Game::said`).
    let said = List::default();
    let _said = said.enter();
    let conf = window_conf();
    // `RUSTPG_OFFSCREEN=WxH`: no window, the game drawn off screen at exactly that size (scripted
    // runs that need a screen of a given size whatever the desktop is: `shot` at 3840 x 2160).
    if let Some((w, h)) = std::env::var("RUSTPG_OFFSCREEN").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?)))) {
        if let Err(e) = gfx::window::run_headless(w.max(1), h.max(1), game_main()) {
            rustpg_engine::desktop::fatal("The game", &format!("{e}"));
        }
        failed_start();
        return;
    }
    // No graphics adapter (or only a software renderer): a message instead of a window.
    if let Err(e) = gfx::window::run(conf, game_main()) {
        rustpg_engine::desktop::fatal("The game", &format!("{e}"));
    }
    failed_start();
}

/// Why the game could not start (a project or a save that can't be read), kept until the window and the graphics
/// device are closed: leaving the process from inside the running window crashed while the device was torn down.
static FAILED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Says why the game could not start and leaves with an error, once the window is closed.
fn failed_start() {
    if let Some(msg) = FAILED.lock().ok().and_then(|mut f| f.take()) {
        rustpg_engine::desktop::fatal("The game", &msg);
    }
}

async fn game_main() {
    log_note(&format!("[gfx] {}", gfx::gpu::adapter_said()));
    // (The window and the graphics device were made since `window_conf`.)
    rustpg_engine::perf::say(&format!("load window_ready ms={:.1}", rustpg_engine::perf::since_start_ms()));
    // `RUSTPG_FIXED_STEP=0.0166…`: every frame takes that long whatever the real clock says, so a
    // scripted run draws the same frames every time (picture comparisons).
    if let Some(step) = std::env::var("RUSTPG_FIXED_STEP").ok().and_then(|s| s.parse::<f32>().ok()).filter(|s| *s > 0.0) {
        gfx::time::set_fixed_step(Some(step));
    }
    let project = parse_args().and_then(|(root, start)| {
        rustpg_engine::project::refuse_older(&root)?;
        let p = match preloaded(&root) {
            Some(p) => p,
            None => {
                let mut watch = rustpg_engine::perf::Watch::start();
                let p = Project::load(&root).with_context(|| format!("loading project {}", root.display()))?;
                watch.step("load", "project_read", &format!("maps={} models={} items={}", p.list_maps().len(), p.db.models.len(), p.db.items.len()));
                p
            }
        };
        Ok((p, start))
    });
    let result = (|| -> Result<Game> {
        let (project, mut start) = project?;
        // A released game (the bundle next to the executable) never gets the developer console.
        if start.dev && root_arg().is_none() && default_root().1 {
            rustpg_engine::say!(Game, "--dev is only for play-tests from the editor");
            start.dev = false;
        }
        rustpg_engine::project::set_saves_dir(&project.root, saves_dir(&project.root, &project.config.name));
        Game::new(project, start)
    })();
    let mut game = match result {
        Ok(g) => g,
        Err(e) => {
            // (Said by `main` after the window closed: `failed_start`.)
            if let Ok(mut f) = FAILED.lock() {
                *f = Some(format!("{e:#}"));
            }
            return;
        }
    };
    // Debug aids:
    //   RUSTPG_SHOT=out.png        screenshot after ~1s, then exit
    //   RUSTPG_AUTOPLAY="hold right 2; press e; wait 1; shot a.png; status; quit"
    let mut auto = match (std::env::var("RUSTPG_AUTOPLAY"), std::env::var("RUSTPG_SHOT")) {
        (Ok(script), _) => Some(Autoplay::parse(&script)),
        (_, Ok(path)) => Some(Autoplay::parse(&format!("wait 1; shot {path}; quit"))),
        _ => None,
    };
    // The window's close button asks whether to save first (see Game::request_close).
    prevent_quit();
    // (`RUSTPG_PERF`: the first frames, each its own work and the wait for the next one.)
    let mut frames = 0u32;
    rustpg_engine::perf::say(&format!("load loop_start ms={:.1}", rustpg_engine::perf::since_start_ms()));
    loop {
        if let Some(a) = &mut auto {
            // (What the words ask the engine for beside the game's own functions is this game's.)
            let _in = game.put_in_place();
            if !a.step(&game) {
                break;
            }
            if std::mem::take(&mut a.close) {
                game.request_close();
            }
            if let Some(h) = a.hour.take() {
                game.set_hour(h);
            }
            if let Some(h) = a.advance.take() {
                game.advance_time(h);
            }
            if let Some(card) = a.builder_show.take() {
                game.party_builder_show(&card);
            }
            if let Some(o) = a.detail.take() {
                game.settings.texture_detail = o;
            }
            for line in std::mem::take(&mut a.console) {
                game.console_command(&line);
            }
            for line in std::mem::take(&mut a.turns) {
                let out = game.turn_command(&line);
                say!("[turn] {line}: {out}");
            }
            for line in std::mem::take(&mut a.levelups) {
                let out = game.levelup_command(&line);
                say!("[levelup] {line}: {out}");
            }
            for (cmd, id) in std::mem::take(&mut a.skill_cmds) {
                match cmd.as_str() {
                    // (Both of the game's random numbers: the dice, and those of loot, where monsters stand, who wanders where.)
                    "seed" => game.seed(id.trim().parse().unwrap_or(1)),
                    "call" => game.run_script(&id),
                    // encounters always|never|rolled: encounters on the way of a world map's journeys
                    "encounters" => game.set_road_encounters(match id.as_str() {
                        "always" => rustpg_engine::runtime::RoadEncounters::Always,
                        "never" => rustpg_engine::runtime::RoadEncounters::Never,
                        _ => rustpg_engine::runtime::RoadEncounters::Rolled,
                    }),
                    "crit" => game.set_crit_mode(match id.as_str() {
                        "always" => Some(true),
                        "never" => Some(false),
                        _ => None,
                    }),
                    "cast" => {
                        game.cast_spell(&id);
                    }
                    "attune" | "unattune" | "use" | "equip" => say!("[autoplay] {cmd} {id}: {}", game.item_command(&cmd, &id)),
                    "prepare" | "unprepare" => say!("[autoplay] {cmd} {id}: {}", game.prepare_command(&cmd, &id)),
                    // mastery [choose KIND | drop KIND | open | tactical push|sap|slow|off]: the hero's Weapon Mastery
                    "mastery" => say!("[autoplay] mastery {id}: {}", game.mastery_command(&id)),
                    "chasm" => say!("[autoplay] chasm {id}: {}", game.chasm_command(&id)),
                    "alignment" | "god" => say!("[autoplay] {cmd} {id}: {}", game.faith_command(&cmd, &id)),
                    // lootbody [ITEM]: walks to the nearest body that still holds something (ITEM) and opens it
                    "lootbody" => say!("[autoplay] lootbody: {}", game.loot_nearest_body(&id).unwrap_or_else(|why| why)),
                    // The action bar: an entry, a row of its list.
                    "bar" | "barpick" if game.menu_open() => say!("[autoplay] {cmd} {id}: refused, the pause menu is open"),
                    "bar" => say!("[autoplay] bar {id}: {}", game.bar_pick_entry(&id)),
                    "barpick" => say!("[autoplay] barpick {id}: {}", game.bar_pick_row(id.trim().parse().unwrap_or(0))),
                    _ => {
                        game.learn_spell(&id);
                    }
                }
            }
        }
        if is_quit_requested() {
            game.request_close();
        }
        let mut watch = rustpg_engine::perf::Watch::start();
        game.frame();
        let work = watch.lap();
        if game.wants_quit() {
            break;
        }
        if let Some(path) = auto.as_mut().and_then(|a| a.shot.take()) {
            save_shot(&path);
        }
        next_frame().await;
        if frames < 5 && rustpg_engine::perf::on() {
            rustpg_engine::perf::say(&format!("load frame={frames} work_ms={work:.1} present_ms={:.1}", watch.lap()));
        }
        frames += 1;
    }
    // (A save handed to the writer is on disk before the game ends.)
    game.finish_writes();
    // The game and what the renderer keeps go before the graphics device (`gfx::close`, when the
    // window's run ends).
    drop(game);
    rustpg_engine::runtime::release_graphics();
}

/// Scripted input for automated play-throughs.
struct Autoplay {
    cmds: std::collections::VecDeque<Vec<String>>,
    timer: f32,
    held: Vec<KeyCode>,
    /// Keys held down across commands (`keydown` / `keyup`).
    sticky: Vec<KeyCode>,
    /// Screenshot to take after the next frame is drawn.
    shot: Option<String>,
    mouse: Option<Vec2>,
    mouse_frames: std::collections::VecDeque<rustpg_engine::runtime::input::MouseInject>,
    /// Mouse buttons held down by `rhold` until its time is up.
    mouse_held: Vec<MouseButton>,
    /// Simulates the window's close button.
    close: bool,
    /// `settime H`: applied by the main loop.
    hour: Option<f32>,
    /// `settime +H`: hours to move the clock on.
    advance: Option<f32>,
    /// `builder pick NAME` for a card scrolled out of view: the card to scroll into view before the command runs
    /// again (the game is changed between frames, as `advance` is); `builder_shown` keeps it to one try.
    builder_show: Option<String>,
    builder_shown: bool,
    /// `detail …`: the texture detail to take, applied by the main loop.
    detail: Option<rustpg_engine::settings::TextureDetail>,
    skill_cmds: Vec<(String, String)>,
    /// `console LINE`: applied by the main loop.
    console: Vec<String>,
    /// `turn …` lines, run with the game at hand.
    turns: Vec<String>,
    /// `levelup …` lines for the pending level-up (Game::levelup_command).
    levelups: Vec<String>,
    /// `minigame bite`: waiting for that moment (probe name, seconds left), then E.
    until: Option<(&'static str, f32)>,
    /// `waitmap NAME [SECS]`: waiting until the hero is on that map and the screen no longer fades (the map, seconds left).
    until_map: Option<(String, f32)>,
    /// The game's seconds a key press or click has waited for a fade ([`fade_holds`]).
    fade_wait: f32,
}

/// The longest a press waits for a fade (game seconds): a fade takes a quarter of a second, one a
/// menu holds up never ends.
const FADE_PATIENCE: f32 = 1.0;

/// Commands that press a key or click once: lost while the screen fades (the frozen world ignores
/// them), so they wait for the fade.
/// (`press KEY now` doesn't wait: what a player does during the fade, e.g. F5 right after F9.)
fn taps(cmd: &[String]) -> bool {
    let now = cmd.first().is_some_and(|c| c == "press") && cmd.get(2).is_some_and(|w| w == "now");
    !now && matches!(cmd.first().map(String::as_str), Some("press" | "click" | "rclick" | "clickpx" | "rclickpx" | "clickenemy" | "talkto" | "partyrow" | "increase"))
}

/// A point given in screen pixels (a `shot`'s) as the game's pointer has it: in the interface's
/// points (Options › Graphics › Interface size).
fn px(x: f32, y: f32) -> Vec2 {
    vec2(x, y) / ui_scale()
}

/// Whether a tap waits another frame: while the game `fading`, up to [`FADE_PATIENCE`] of its time
/// (`dt` counted as the game counts it: at most a twentieth of a second a frame). The run starts
/// with a fade-in whose first frames take long (loading), so `press e` or `wait 0.3; press e` at
/// the start came while the world was still frozen and was lost.
fn fade_holds(waited: &mut f32, fading: bool, dt: f32) -> bool {
    if fading && *waited < FADE_PATIENCE {
        *waited += dt.min(0.05);
        return true;
    }
    *waited = 0.0;
    false
}

impl Autoplay {
    fn parse(script: &str) -> Self {
        let cmds = script
            .split(';')
            .map(|c| c.split_whitespace().map(str::to_string).collect::<Vec<_>>())
            .filter(|c| !c.is_empty())
            .collect();
        Autoplay { cmds, timer: 0.0, held: Vec::new(), sticky: Vec::new(), shot: None, mouse: None, mouse_frames: Default::default(), mouse_held: Vec::new(), close: false, hour: None, advance: None, builder_show: None, builder_shown: false, detail: None, skill_cmds: Vec::new(), console: Vec::new(), turns: Vec::new(), levelups: Vec::new(), until: None, until_map: None, fade_wait: 0.0 }
    }

    /// Advances the script; returns false to quit.
    fn step(&mut self, game: &Game) -> bool {
        use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
        // Queued mouse frames (clicks, drags) play one per frame; afterwards the cursor rests.
        if let Some(f) = self.mouse_frames.pop_front() {
            self.mouse = Some(f.pos);
            inject_mouse(Some(f));
            return true;
        }
        if let Some(p) = self.mouse {
            inject_mouse(Some(MouseInject { pos: p, down: self.mouse_held.clone(), ..Default::default() }));
        }
        if let Some((map, left)) = &mut self.until_map {
            // `waitmap`: a load or a map change takes as long as the machine needs (a software renderer: many seconds).
            let field = format!("map={map}");
            if !game.fading() && game.status().split_whitespace().any(|f| f == field) {
                self.until_map = None;
                return true;
            }
            *left -= get_frame_time();
            if *left <= 0.0 {
                say!("[autoplay] waitmap: '{map}' never came");
                self.until_map = None;
            }
            // (keys held with `keydown` stay held: walking over a map's edge and waiting for the other side)
            inject(&self.sticky, &[]);
            return true;
        }
        if let Some((probe, left)) = &mut self.until {
            // `waitturn`: until the hero's turn in a fight comes (nothing pressed); `waitparty`: any turn the
            // player plays, the hero's or a party member's.
            if (*probe == "myturn" && game.heros_turn()) || (*probe == "partyturn" && game.party_turn()) || (*probe == "peace" && game.no_fight()) {
                self.until = None;
                return true;
            }
            if !matches!(*probe, "myturn" | "partyturn" | "peace") && game.minigame_probe(probe) {
                self.until = None;
                inject(&[KeyCode::E], &[KeyCode::E]);
                self.timer = 0.1;
                return true;
            }
            *left -= get_frame_time();
            if *left <= 0.0 {
                say!("[autoplay] {}: '{probe}' never came", match *probe { "myturn" => "waitturn", "partyturn" => "waitparty", "peace" => "waitpeace", _ => "minigame" });
                self.until = None;
            }
            inject(&[], &[]);
            return true;
        }
        if self.timer > 0.0 {
            self.timer -= get_frame_time();
            inject(&[self.held.as_slice(), self.sticky.as_slice()].concat(), &[]);
            return true;
        }
        self.held.clear();
        if !self.mouse_held.is_empty() {
            let released = std::mem::take(&mut self.mouse_held);
            self.mouse_frames.push_back(MouseInject { pos: self.mouse.unwrap_or_default(), released, ..Default::default() });
            return true;
        }
        inject(&self.sticky, &[]);
        if self.cmds.front().is_some_and(|c| taps(c)) && fade_holds(&mut self.fade_wait, game.fading(), get_frame_time()) {
            return true;
        }
        while let Some(cmd) = self.cmds.pop_front() {
            // (The commands: the table in words.rs.)
            match words::find(&cmd[0]).map(|run| run(self, game, &cmd)) {
                Some(words::Next::Command) => {}
                Some(words::Next::Frame) => return true,
                Some(words::Next::Quit) => return false,
                None => say!("[autoplay] unknown command '{}'", cmd[0]),
            }
        }
        true
    }
}

/// `shot PATH`: the screen as a PNG file.
fn save_shot(path: &str) {
    // The screen is opaque as players see it, whatever alpha the frame's blending left in its
    // picture (a dimmed window over the map left it see-through).
    let mut shot = get_screen_data();
    for px in shot.bytes.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    shot.export_png(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window is titled with the game's name, also when its files are in a `data.pack` (an exported game: no `data` folder).
    #[test]
    fn a_packed_games_window_has_its_title() {
        let dir = std::env::temp_dir().join(format!("rustpg-window-title-{}", std::process::id()));
        let folder = dir.join("folder");
        std::fs::create_dir_all(&folder).unwrap();
        let config = ron::to_string(&ProjectConfig::new("Lantern Glen")).unwrap();
        std::fs::write(folder.join("project.ron"), &config).unwrap();
        assert_eq!(window_title(&folder), "Lantern Glen");
        assert_eq!(window_title(&dir.join("nothing")), "R(ust)PG");
        std::fs::write(folder.join("project.ron"), config.replace("Lantern Glen", " ")).unwrap();
        assert_eq!(window_title(&folder), "R(ust)PG", "a game without a name");
        let file = dir.join(rustpg_engine::pack::PACK_FILE);
        std::fs::write(&file, rustpg_engine::pack::write(&[("project.ron".to_string(), config.into_bytes())]).unwrap()).unwrap();
        let root = dir.join("data");
        rustpg_engine::sys::mount_pack(root.clone(), rustpg_engine::pack::Pack::open(&file).unwrap());
        assert!(!root.exists() && window_title(&root) == "Lantern Glen");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_press_waits_for_the_fade() {
        let mut waited = 0.0;
        // The start's fade-in: the press waits while it lasts (a slow first frame counts as the
        // game counts it, a twentieth of a second)…
        assert!(fade_holds(&mut waited, true, 2.0));
        assert!(fade_holds(&mut waited, true, 0.016));
        // …and goes as soon as it is over.
        assert!(!fade_holds(&mut waited, false, 0.016));
        assert_eq!(waited, 0.0);
        // A fade that never ends (a menu holds it up) keeps it waiting a second at most.
        let frames = std::iter::repeat_with(|| fade_holds(&mut waited, true, 0.05)).take_while(|&w| w).count();
        assert!((20..=21).contains(&frames), "{frames}");
        assert!(taps(&["press".into(), "e".into()]) && taps(&["talkto".into(), "Mira".into()]));
        assert!(!taps(&["wait".into(), "1".into()]) && !taps(&["hold".into(), "right".into()]));
        // `press KEY now` goes during the fade.
        assert!(!taps(&["press".into(), "f5".into(), "now".into()]));
    }
}

#[cfg(test)]
mod help_tests {
    #[test]
    fn help_and_version_are_said_before_anything_opens() {
        let said = |args: &[&str]| super::help_or_version(args.iter().map(|a| a.to_string()));
        assert_eq!(said(&["--help"]).as_deref(), Some(super::USAGE));
        assert_eq!(said(&["game", "-h"]).as_deref(), Some(super::USAGE));
        assert_eq!(said(&["--version"]), Some(format!("rustpg-game {}", env!("CARGO_PKG_VERSION"))));
        assert_eq!(said(&["game", "--map", "village"]), None);
        assert_eq!(said(&["game", "--saves", "-h"]), None, "a value is a value");
    }

    /// `--saves DIR` (the editor's, for a project file): the folder; a value of another option is none.
    #[test]
    fn the_saves_folder_is_taken_from_the_command_line() {
        let saves = |args: &[&str]| super::saves_arg(args.iter().map(|a| a.to_string()));
        assert_eq!(saves(&["game", "--dev", "--saves", "/data/my saves", "--no-title"]), Some("/data/my saves".into()));
        assert_eq!(saves(&["game", "--map", "--saves"]), None);
        assert_eq!(saves(&["game"]), None);
    }
}
