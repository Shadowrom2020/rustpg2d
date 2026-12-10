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
use rustpg_engine::project::{Project, ProjectConfig};
use rustpg_engine::release;
use rustpg_engine::runtime::{Game, StartOptions};

/// Output of automated runs and errors: the terminal, or the browser console in the web game.
macro_rules! say {
    ($($t:tt)*) => {{
        #[cfg(not(target_arch = "wasm32"))]
        println!($($t)*);
        #[cfg(target_arch = "wasm32")]
        gfx::logging::info!($($t)*);
    }};
}

/// Project folder and whether it is the bundle next to the executable (the web game: the
/// files of `data.pack`, mounted as `data/`).
fn default_root() -> (PathBuf, bool) {
    if cfg!(target_arch = "wasm32") {
        return (PathBuf::from("data"), true);
    }
    match release::bundled_root() {
        Some(r) => (r, true),
        None => (PathBuf::from("example_project"), false),
    }
}

/// The game's usage (`--help`).
const USAGE: &str = "usage: rustpg-game [PROJECT_DIR] [--map NAME] [--spawn NAME] [--pos X,Y] [--no-title] [--cutscene ID|FUNCTION [--cutscene-at SECS]] [--load SAVE_FILE] [--dev] [--lang CODE]\n       rustpg-game --help | --version | --engine-build";

/// What `--help` / `-h` (the usage) and `--version` / `-V` print; None for any other start.
fn help_or_version(args: impl Iterator<Item = String>) -> Option<String> {
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            // (A value that happens to look like one is a value.)
            "--map" | "--spawn" | "--pos" | "--cutscene" | "--cutscene-at" | "--lang" | "--load" => {
                args.next();
            }
            "-h" | "--help" => return Some(USAGE.to_string()),
            "-V" | "--version" => return Some(format!("rustpg-game {}", env!("CARGO_PKG_VERSION"))),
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
            "--map" | "--spawn" | "--pos" | "--cutscene" | "--cutscene-at" | "--lang" | "--load" => {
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
/// same folder. (The web game's files are mounted only in `main`: there it stays empty.)
static PRELOADED: std::sync::Mutex<Option<(PathBuf, Project)>> = std::sync::Mutex::new(None);

fn preloaded(root: &std::path::Path) -> Option<Project> {
    PRELOADED.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|(r, _)| r == root).map(|(_, p)| p)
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
    let title = std::fs::read_to_string(root.join("project.ron"))
        .ok()
        .and_then(|s| ron::from_str::<ProjectConfig>(&s).ok())
        .map(|c| c.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "R(ust)PG".to_owned());
    // The window icon: the player character, else R(ust)PG's emblem. The project read here
    // is handed to `main` (it used to be loaded twice).
    // (A project of a version before 0.35 is refused in `game_main`, not read here.)
    let mut watch = rustpg_engine::perf::Watch::start();
    let project = if rustpg_engine::project::made_before_035(&root) { None } else { Project::load(&root).ok() };
    if let Some(p) = &project {
        watch.step("load", "project_read", &format!("maps={} models={} items={} props={} characters={} sheets={}", p.list_maps().len(), p.db.models.len(), p.db.items.len(), p.db.props.len(), p.db.characters.len(), p.db.sheets.len()));
    }
    let icon = project.as_ref().and_then(rustpg_engine::icon::hero_icon).unwrap_or_else(rustpg_engine::icon::emblem);
    watch.step("load", "window_icon", "");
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

/// The web game: fetches `data.pack` (every file of the game, written by the web export) and
/// mounts it as `data/`, showing a loading screen meanwhile.
#[cfg(target_arch = "wasm32")]
async fn web_mount() -> Result<()> {
    loading_screen("Loading...", None);
    next_frame().await;
    let pack = load_file("data.pack").await.map_err(|e| anyhow::anyhow!("data.pack: {e}"))?;
    let files: Vec<(String, Vec<u8>)> = rustpg_engine::release::read_web_pack(&pack)?;
    rustpg_engine::sys::web::mount(files.into_iter().map(|(k, v)| (format!("data/{k}"), v)).collect());
    Ok(())
}

/// A plain loading screen (the web game, before the game itself runs).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn loading_screen(text: &str, progress: Option<f32>) {
    clear_background(Color::from_rgba(12, 12, 18, 255));
    let w = measure_text(text, None, 28, 1.0).width;
    draw_text(text, (screen_width() - w) / 2.0, screen_height() / 2.0 - 10.0, 28.0, LIGHTGRAY);
    if let Some(p) = progress {
        let (bw, x, y) = (300.0, (screen_width() - 300.0) / 2.0, screen_height() / 2.0 + 10.0);
        draw_rectangle_lines(x, y, bw, 10.0, 2.0, GRAY);
        draw_rectangle(x + 2.0, y + 2.0, (bw - 4.0) * p.clamp(0.0, 1.0), 6.0, LIGHTGRAY);
    }
}

/// The web game can't start: the reason on the canvas (and in the browser console).
#[cfg(target_arch = "wasm32")]
async fn web_failed(e: anyhow::Error) {
    // (macroquad's log macros print a lone literal as it is: no inline `{e}`.)
    gfx::logging::error!("{:#}", e);
    let causes: Vec<String> = e.chain().map(|c| c.to_string()).collect();
    loop {
        // The error and each cause on its own line, so a long chain stays on the canvas.
        loading_screen("The game could not start:", None);
        for (k, c) in causes.iter().enumerate() {
            let w = measure_text(c, None, 22, 1.0).width;
            draw_text(c, ((screen_width() - w) / 2.0).max(8.0), screen_height() / 2.0 + 24.0 + 26.0 * k as f32, 22.0, GRAY);
        }
        next_frame().await;
    }
}

fn main() {
    let conf = window_conf();
    // `RUSTPG_OFFSCREEN=WxH`: no window, the game drawn off screen at exactly that size (scripted
    // runs that need a screen of a given size whatever the desktop is: `shot` at 3840 x 2160).
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((w, h)) = std::env::var("RUSTPG_OFFSCREEN").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?)))) {
        if let Err(e) = gfx::window::run_headless(w.max(1), h.max(1), game_main()) {
            rustpg_engine::desktop::fatal("The game", &format!("{e}"));
        }
        return;
    }
    // No graphics adapter (or only a software renderer): a message instead of a window.
    if let Err(e) = gfx::window::run(conf, game_main()) {
        rustpg_engine::desktop::fatal("The game", &format!("{e}"));
    }
}

async fn game_main() {
    // (The window and the graphics device were made since `window_conf`.)
    rustpg_engine::perf::say(&format!("load window_ready ms={:.1}", rustpg_engine::perf::since_start_ms()));
    // `RUSTPG_FIXED_STEP=0.0166…`: every frame takes that long whatever the real clock says, so a
    // scripted run draws the same frames every time (picture comparisons).
    if let Some(step) = std::env::var("RUSTPG_FIXED_STEP").ok().and_then(|s| s.parse::<f32>().ok()).filter(|s| *s > 0.0) {
        gfx::time::set_fixed_step(Some(step));
    }
    #[cfg(target_arch = "wasm32")]
    {
        std::panic::set_hook(Box::new(|info| {
            gfx::logging::error!("{info}");
        }));
        let mut watch = rustpg_engine::perf::Watch::start();
        if let Err(e) = web_mount().await {
            return web_failed(e).await;
        }
        watch.step("load", "web_pack", "");
    }
    let project = parse_args().and_then(|(root, start)| {
        rustpg_engine::project::refuse_before_035(&root)?;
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
    // The web game: sounds decode asynchronously in the browser; load them before the game.
    #[cfg(target_arch = "wasm32")]
    if let Ok((p, _)) = &project {
        let mut watch = rustpg_engine::perf::Watch::start();
        let mut shown = 0.0;
        rustpg_engine::audio::preload(p, |done, total| {
            shown = done as f32 / total.max(1) as f32;
            loading_screen("Loading sounds...", Some(shown));
        })
        .await;
        watch.step("load", "web_sounds", "");
        // The 3D scene's pipelines, one a frame behind the loading screen (natively threads make
        // them beside the loading; the web has none): the game's first frame then makes none.
        Game::prepare_drawing(p);
        loop {
            let (done, left) = gfx::scene::prepared();
            if left == 0 {
                break;
            }
            loading_screen("Preparing...", Some(done as f32 / (done + left) as f32));
            next_frame().await;
            if !gfx::scene::prepare_step() {
                break;
            }
        }
        watch.step("load", "web_pipelines", "");
    }
    let result = (|| -> Result<Game> {
        let (project, mut start) = project?;
        // A released game (the bundle next to the executable) never gets the developer console.
        if start.dev && root_arg().is_none() && default_root().1 {
            eprintln!("[game] --dev is only for play-tests from the editor");
            start.dev = false;
        }
        // A released game may live in a read-only folder: keep saves in the user's data folder.
        if root_arg().is_none() && default_root().1 {
            if let Some(dir) = release::user_saves_dir(&project.config.name) {
                rustpg_engine::project::set_saves_dir(dir);
            }
        }
        Game::new(project, start)
    })();
    let mut game = match result {
        Ok(g) => g,
        Err(e) => {
            #[cfg(target_arch = "wasm32")]
            return web_failed(e).await;
            #[cfg(not(target_arch = "wasm32"))]
            rustpg_engine::desktop::fatal("The game", &format!("{e:#}"))
        }
    };
    // Debug aids:
    //   RUSTPG_SHOT=out.png        screenshot after ~1s, then exit
    //   RUSTPG_AUTOPLAY="hold right 2; press e; wait 1; shot a.png; status; quit"
    //   the web game: index.html?autoplay=wait 2; status (output in the browser console)
    #[cfg(target_arch = "wasm32")]
    // (`?perf=1&autoplay=…`: the loading report too, `rustpg_engine::perf`.)
    let web_script = {
        let q = rustpg_engine::sys::web::query();
        q.strip_prefix("perf=1&").unwrap_or(&q).strip_prefix("autoplay=").map(str::to_string).ok_or(std::env::VarError::NotPresent)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let web_script: Result<String, std::env::VarError> = Err(std::env::VarError::NotPresent);
    let mut auto = match (std::env::var("RUSTPG_AUTOPLAY").or(web_script), std::env::var("RUSTPG_SHOT")) {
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
            if !a.step(&game) {
                // The web game: the script's end said in the console for whoever waits on it (a browser doesn't
                // end with the page), the loop stopped and the window closed where the browser lets it. (Not
                // printed by the native game, whose end is the process's: scripts read its last status line.)
                #[cfg(target_arch = "wasm32")]
                {
                    game.finish_writes();
                    say!("[autoplay] quit");
                    gfx::web::close();
                }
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
                    "seed" => rustpg_engine::srd::dice::seed(id.trim().parse().unwrap_or(1)),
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
                    // The action bar: an entry, a row of its list.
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
    skill_cmds: Vec<(String, String)>,
    /// `console LINE`: applied by the main loop.
    console: Vec<String>,
    /// `turn …` lines, run with the game at hand.
    turns: Vec<String>,
    /// `levelup …` lines for the pending level-up (Game::levelup_command).
    levelups: Vec<String>,
    /// `minigame bite`: waiting for that moment (probe name, seconds left), then E.
    until: Option<(&'static str, f32)>,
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
    !now && matches!(cmd.first().map(String::as_str), Some("press" | "click" | "rclick" | "rclickpx" | "clickenemy" | "talkto"))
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
        Autoplay { cmds, timer: 0.0, held: Vec::new(), sticky: Vec::new(), shot: None, mouse: None, mouse_frames: Default::default(), mouse_held: Vec::new(), close: false, hour: None, advance: None, skill_cmds: Vec::new(), console: Vec::new(), turns: Vec::new(), levelups: Vec::new(), until: None, fade_wait: 0.0 }
    }

    /// Advances the script; returns false to quit.
    fn step(&mut self, game: &Game) -> bool {
        use rustpg_engine::runtime::input::{inject, inject_mouse, key_from_name, MouseInject};
        // Queued mouse frames (clicks, drags) play one per frame; afterwards the cursor rests.
        if let Some(f) = self.mouse_frames.pop_front() {
            self.mouse = Some(f.pos);
            inject_mouse(Some(f));
            return true;
        }
        if let Some(p) = self.mouse {
            inject_mouse(Some(MouseInject { pos: p, down: self.mouse_held.clone(), ..Default::default() }));
        }
        let click = |frames: &mut std::collections::VecDeque<MouseInject>, p: Vec2, b: MouseButton| {
            frames.push_back(MouseInject { pos: p, pressed: vec![b], down: vec![b], ..Default::default() });
            frames.push_back(MouseInject { pos: p, released: vec![b], ..Default::default() });
            frames.push_back(MouseInject { pos: p, ..Default::default() });
        };
        if let Some((probe, left)) = &mut self.until {
            // `waitturn`: until the hero's turn in a fight comes (nothing pressed).
            if *probe == "myturn" && game.heros_turn() {
                self.until = None;
                return true;
            }
            if *probe != "myturn" && game.minigame_probe(probe) {
                self.until = None;
                inject(&[KeyCode::E], &[KeyCode::E]);
                self.timer = 0.1;
                return true;
            }
            *left -= get_frame_time();
            if *left <= 0.0 {
                say!("[autoplay] {}: '{probe}' never came", if *probe == "myturn" { "waitturn" } else { "minigame" });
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
            let arg = |i: usize| cmd.get(i).map(String::as_str).unwrap_or("");
            let secs = |i: usize| arg(i).parse::<f32>().unwrap_or(0.5);
            match arg(0) {
                "hold" => {
                    self.held = arg(1).split('+').filter_map(key_from_name).collect();
                    self.timer = secs(2);
                    inject(&self.held, &[]);
                    return true;
                }
                // crit always|never|chance: the player's critical hits forced on / off, or by chance
                // keydown KEY[+KEY]: hold keys while the next commands run · keyup [KEY]: let go
                // (all without a key)
                "keydown" => {
                    self.sticky.extend(arg(1).split('+').filter_map(key_from_name));
                    inject(&self.sticky, &[]);
                    self.timer = 0.05;
                    return true;
                }
                "keyup" => {
                    let up: Vec<_> = arg(1).split('+').filter_map(key_from_name).collect();
                    self.sticky.retain(|k| !up.is_empty() && !up.contains(k));
                    inject(&self.sticky, &[]);
                    self.timer = 0.05;
                    return true;
                }
                "press" => {
                    let keys: Vec<_> = arg(1).split('+').filter_map(key_from_name).collect();
                    let down = [keys.as_slice(), self.sticky.as_slice()].concat();
                    inject(&down, &keys); // held too, so "shift+g" works
                    // Let one frame consume the press, then idle a little.
                    self.timer = 0.1;
                    return true;
                }
                // click X Y [right]: mouse click on a tile (tile coordinates)
                // talkto NAME: right-click the character named NAME where it stands now (walks
                // there and talks)
                "click" | "rclick" | "clickenemy" | "talkto" => {
                    let p = if arg(0) == "clickenemy" {
                        let Some((x, y)) = game.nearest_enemy_tile() else { continue };
                        game.tile_to_screen(x, y)
                    } else if arg(0) == "talkto" {
                        // (The rest of the line: names have spaces, "Warden Elm".)
                        let name = cmd[1.min(cmd.len())..].join(" ");
                        let Some((x, y)) = game.named_entity_tile(&name) else {
                            say!("[autoplay] talkto: nobody named '{name}' here");
                            continue;
                        };
                        game.tile_to_screen(x, y)
                    } else {
                        game.tile_to_screen(secs(1), secs(2))
                    };
                    let b = if matches!(arg(0), "rclick" | "talkto") { MouseButton::Right } else { MouseButton::Left };
                    click(&mut self.mouse_frames, p, b);
                    return true;
                }
                // hover X Y: the pointer moved over tile (X, Y) without a click (it rests there
                // after; `status` then says what it marks: `marked=`)
                "hover" => {
                    let p = game.tile_to_screen(secs(1), secs(2));
                    self.mouse_frames.push_back(MouseInject { pos: p, ..Default::default() });
                    return true;
                }
                // hoverpx X Y / rclickpx X Y: the pointer at screen point (X, Y) (the pixels of a
                // `shot`), without a click or with a right-click: for what is drawn upright there
                // (a door on a wall) rather than the ground's tile
                "hoverpx" => {
                    self.mouse_frames.push_back(MouseInject { pos: px(secs(1), secs(2)), ..Default::default() });
                    return true;
                }
                "rclickpx" => {
                    click(&mut self.mouse_frames, px(secs(1), secs(2)), MouseButton::Right);
                    return true;
                }
                // rhold X Y SECS: press the right mouse button on a tile and keep it down for SECS
                "rhold" => {
                    let p = game.tile_to_screen(secs(1), secs(2));
                    let r = MouseButton::Right;
                    self.mouse_frames.push_back(MouseInject { pos: p, pressed: vec![r], down: vec![r], ..Default::default() });
                    self.mouse_held = vec![r];
                    self.timer = secs(3);
                    return true;
                }
                // slot player|chest|equip IDX [right|double]: click a slot of the open inventory / loot window
                // hud bag|character|skills|map: click a button in the bottom-right corner
                "hud" => {
                    let Some(p) = game.hud_button_pos(arg(1)) else { continue };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // wintab character|sheet|spells (skills = sheet): click a tab of the open character window
                "wintab" => {
                    let Some(p) = game.window_tab_pos(arg(1)) else {
                        say!("[autoplay] wintab: no such tab (or the window is closed)");
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // opt ROW prev|next|row: click the "<" / ">" arrows (or the label) of an Options row
                "opt" => {
                    let Some(p) = game.option_click_pos(secs(1) as usize, arg(2)) else {
                        say!("[autoplay] opt: Options page not open");
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                "slot" => {
                    let Some(p) = game.slot_screen_pos(arg(1), secs(2) as usize) else { continue };
                    let b = if arg(3) == "right" { MouseButton::Right } else { MouseButton::Left };
                    click(&mut self.mouse_frames, p, b);
                    if arg(3) == "double" {
                        click(&mut self.mouse_frames, p, b);
                    }
                    return true;
                }
                // shop buy|sell ROW [shift]: click the trade button of a row in the open shop
                "shop" => {
                    let Some(p) = game.shop_button_pos(arg(1), secs(2) as usize) else {
                        say!("[autoplay] shop: no {} row {}", arg(1), arg(2));
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // filter ID [sell]: click a filter tab (all, weapons, armor, tools, gear, magic) of the
                // open shop's merchant list (the player's with `sell`) or of the creator's store
                "filter" => {
                    let Some(p) = game.shop_tab_pos(arg(1), arg(2) == "sell").or_else(|| game.creator_tab_pos(arg(1))) else {
                        say!("[autoplay] filter: no tab {}", arg(1));
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // minigame bite: press E when a fish bites; waits up to 8 s (the lockpicking game
                // of 0.27 and older became a DEX check)
                "minigame" => {
                    self.until = Some(("bite", 8.0));
                    return true;
                }
                // waitturn [SECS]: waits (at most SECS, default 30) until the hero's turn in a fight,
                // ready to act (no walk on screen)
                "waitturn" => {
                    self.until = Some(("myturn", if arg(1).is_empty() { 30.0 } else { secs(1) }));
                    return true;
                }
                // craft K: click the Make button of recipe row K in the crafting window
                "craft" => {
                    let Some(p) = game.crafting_button_pos(secs(1) as usize) else {
                        say!("[autoplay] craft: no recipe row {}", arg(1));
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // mapbtn close|zoomin|zoomout|center: click a button of the open map screen
                "mapbtn" => {
                    let Some(p) = game.world_map_button_pos(arg(1)) else {
                        say!("[autoplay] mapbtn: map screen not open");
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // travelclick PLACE|travel|close|way:ID: click a place of the open travel screen (a
                // world map), its Travel button, its close button or a way to travel (way:foot,
                // way:own:boat, way:passage:ship)
                "travelclick" => {
                    let p = match arg(1) {
                        b @ ("travel" | "close") => game.travel_button_pos(b),
                        w if w.starts_with("way:") => game.travel_button_pos(w),
                        place => game.travel_place_pos(place),
                    };
                    let Some(p) = p else {
                        say!("[autoplay] travelclick: no travel screen, or no known place {}", arg(1));
                        continue;
                    };
                    click(&mut self.mouse_frames, p, MouseButton::Left);
                    return true;
                }
                // drag X1 Y1 X2 Y2: left-button drag in screen pixels
                "drag" => {
                    let (a, b) = (px(secs(1), secs(2)), px(secs(3), secs(4)));
                    let l = MouseButton::Left;
                    self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
                    for k in 1..=8 {
                        self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
                    }
                    self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
                    self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
                    return true;
                }
                // wheel DY: one mouse wheel step (positive = up) at the current mouse position
                "wheel" => {
                    let pos = self.mouse.unwrap_or(vec2(screen_width() / 2.0, screen_height() / 2.0));
                    self.mouse_frames.push_back(MouseInject { pos, wheel: secs(1), ..Default::default() });
                    self.mouse_frames.push_back(MouseInject { pos, ..Default::default() });
                    return true;
                }
                // slotdrag player|chest IDX player|chest IDX
                "slotdrag" => {
                    // "slotdrag player 3 out" drags the stack out of the window (drops it).
                    let to = if arg(3) == "out" { Some(vec2(8.0, screen_height() / 2.0)) } else { game.slot_screen_pos(arg(3), secs(4) as usize) };
                    let (Some(a), Some(b)) = (game.slot_screen_pos(arg(1), secs(2) as usize), to) else { continue };
                    let l = MouseButton::Left;
                    self.mouse_frames.push_back(MouseInject { pos: a, pressed: vec![l], down: vec![l], ..Default::default() });
                    for k in 1..=8 {
                        self.mouse_frames.push_back(MouseInject { pos: a.lerp(b, k as f32 / 8.0), down: vec![l], ..Default::default() });
                    }
                    self.mouse_frames.push_back(MouseInject { pos: b, released: vec![l], ..Default::default() });
                    self.mouse_frames.push_back(MouseInject { pos: b, ..Default::default() });
                    return true;
                }
                // type TEXT: typed characters (rest of the command, spaces kept)
                "type" => {
                    rustpg_engine::runtime::input::inject_text(&cmd[1..].join(" "));
                }
                "wait" => {
                    self.timer = secs(1);
                    return true;
                }
                "shot" => {
                    self.shot = Some(arg(1).to_string());
                    return true;
                }
                "status" => say!("[autoplay] {} order={}", game.status(), game.order_debug()),
                // console LINE: runs a developer console line (needs --dev), like typing it after F4
                // turn …: plays the current turn of a fight (`turn move X Y`, `turn attack NAME`,
                // `turn action dash`, `turn end`, `turn fast`, …; see Game::turn_command)
                "turn" => {
                    self.turns.push(cmd[1..].join(" "));
                    return true;
                }
                // levelup [FEATURE VALUE[,VALUE] …]: the pending level-up's picks (`levelup subclass
                // champion`); alone = the first options. Prints what was applied.
                "levelup" => {
                    self.levelups.push(cmd[1..].join(" "));
                    return true;
                }
                "console" => {
                    self.console.push(cmd[1..].join(" "));
                    // Runs before the next command (e.g. a status right after it).
                    return true;
                }
                "spawners" => say!("[autoplay] spawners: {}", game.spawner_status()),
                // window W H: asks for a window of W x H pixels (the view follows its size)
                "window" => request_new_screen_size(arg(1).parse().unwrap_or(1280.0), arg(2).parse().unwrap_or(720.0)),
                // reflections on|off|auto: the water's reflections switched (auto: the device's default)
                "reflections" => rustpg_engine::render::scene3d::set_reflections(match arg(1) {
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => None,
                }),
                // settime H: jump to a time of day (hours)
                // settime H: the hour · settime +H: H hours later (days pass, props regrow)
                "settime" => match arg(1).strip_prefix('+') {
                    Some(h) => self.advance = h.parse().ok(),
                    None => self.hour = arg(1).parse().ok(),
                },
                // seed N: the SRD dice roll the same from here on · cast ID: cast a spell · learn ID: learn a spell
                // call FN: runs a script function (its queued actions too)
                // crit always|never|chance: the player's critical hits forced on / off, or by chance
                // attune ITEM / unattune ITEM: the hero attunes to a magic item / ends it
                // use ITEM: uses an item from the bag (a potion, a wand: its spell; equips gear)
                // equip ITEM: puts an item from the bag on (a ring into a free ring slot)
                "seed" | "cast" | "learn" | "call" | "crit" | "encounters" | "attune" | "unattune" | "use" | "equip" | "bar" | "barpick" => self.skill_cmds.push((arg(0).to_string(), arg(1).to_string())),
                "quit" => return false,
                // close: as if the window's close button was clicked
                "close" => {
                    self.close = true;
                    return true;
                }
                other => say!("[autoplay] unknown command '{other}'"),
            }
        }
        true
    }
}

/// `shot PATH`: the screen as a PNG file; in the web game logged to the browser console as
/// `[shot] PATH data:image/png;base64,…` (automated runs read it from there).
fn save_shot(path: &str) {
    // The screen is opaque as players see it, whatever alpha the frame's blending left in its
    // picture (a dimmed window over the map left it see-through).
    let mut shot = get_screen_data();
    for px in shot.bytes.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    #[cfg(not(target_arch = "wasm32"))]
    shot.export_png(path);
    #[cfg(target_arch = "wasm32")]
    {
        let (w, h) = (shot.width as u32, shot.height as u32);
        let mut img = rustpg_engine::imageio::Rgba::new(w, h);
        // (Screen data comes bottom row first.)
        for y in 0..h {
            let src = ((h - 1 - y) * w * 4) as usize;
            img.px[(y * w * 4) as usize..((y + 1) * w * 4) as usize].copy_from_slice(&shot.bytes[src..src + (w * 4) as usize]);
        }
        match img.encode() {
            Ok(png) => say!("[shot] {path} data:image/png;base64,{}", rustpg_engine::sys::base64(&png)),
            Err(e) => say!("[shot] {path} failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
