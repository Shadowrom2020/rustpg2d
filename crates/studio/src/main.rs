//! The R(ust)PG editor: an eframe window over `editor-core`'s
//! workspace; eframe makes the wgpu device and hands it to `gfx::init`, so the engine draws with it. `shell.rs` is the window, `play.rs` the game in a tab.
//!
//! `rustpg-editor [PROJECT_DIR] [--map NAME --spawn NAME]`; without a project the repository's
//! example in repository mode, else the home screen. `rustpg-editor --headless [PROJECT] [--mcp PORT] [--seconds N]` opens no window: the
//! agent server works on the project (`editor-core`'s workspace). `RUSTPG_STUDIO_SCRIPT="wait 3; status; shot /path/a.png; quit"` drives it for tests
//! (`wait SECS`, `status`, `shot PATH` = the whole window, `tab NAME`, `palette TEXT` / `goto
//! TEXT` / `pick N`, `field KIND ID /POINTER VALUE` = a form's field, `setting /POINTER VALUE` = one
//! of the game's settings, `key NAME` = a key for the
//! game, `pause` / `resume`, `quit`; the window's own input: `click X Y [ctrl]`, `hover X Y`, `drag X1 Y1 X2 Y2`, `wheel DY`,
//! `clickon LABEL… [#K] [ctrl|shift|right]` / `hoveron LABEL… [#K]` = a control by its name, `where LABEL…`, `labels [TEXT]` (`labels.rs`),
//! `type TEXT`, `press KEY` (egui's key names: Enter, Escape, Tab, ArrowDown…), `size W H`,
//! `allfields on|off`, `new [KIND]` = the New… gallery; the map view by tiles: `mapclick`, `mapdrag`,
//! `maphover`, `mapview`, `maptool`, `mapopt`, `mapplace`, `mapzone`, `mapselect`, `mapact`, `mapshot`; any other line
//! is a command of the editor, e.g. `map.open village` or `edit.undo`).

// No console window of its own on Windows (`desktop::startup` attaches to the one it was started from).
#![cfg_attr(windows, windows_subsystem = "windows")]

// (In alphabetical order: two branches that each add a module meet only when their names are neighbours.)
// (Fills example_project before the tests, which read it, are built.)
#[cfg(test)]
use rustpg_checkout_filled as _;

mod agentspage;
mod animshop;
mod artpage;
mod artshop;
mod balancepage;
mod browser;
mod buildtool;
mod bulkbar;
mod carrywin;
mod charshop;
mod classfeatures;
mod classlevels;
mod cleanupwin;
mod definitionpage;
mod defwin;
mod dialogpreview;
mod dragref;
mod encounterblock;
mod findsetting;
mod form;
mod gallery;
mod gamepages;
mod graphview;
mod helpview;
mod historypage;
mod homepage;
mod iconblock;
mod itemshop;
mod keys;
mod kindpage;
mod kitblock;
mod labels;
mod langpage;
mod layout;
mod layouts;
mod leaving;
mod librarypage;
mod logpage;
mod mapview;
mod menus;
mod modellacks;
mod modelshop;
mod modelview;
mod namespage;
mod nav;
mod nodesview;
mod offscreen;
mod overview;
mod packspage;
mod pagewords;
mod palette;
mod pick;
mod pictures;
mod pixeledit;
mod play;
mod playdebug;
mod playmessages;
mod pluginspage;
mod prefs;
mod problemspage;
mod propshop;
mod propview;
mod proportions;
mod publish;
mod questshop;
mod scene;
mod scriptedit;
mod settingspage;
mod setupwin;
mod sheet;
mod shell;
mod spellshop;
mod statblock;
mod subclasses;
mod thumbs;
mod timeline;
mod titlepreview;
mod toasts;
mod tourpanel;
mod windows;
mod windowwords;
mod words;
mod worlddoc;
mod worldview;
// The tests' kept pictures: compared (`golden`), the main screens (`snapshots`).
#[cfg(test)]
mod golden;
#[cfg(test)]
mod snapshots;

use std::collections::VecDeque;
use std::path::PathBuf;

use eframe::egui;

struct Script {
    cmds: VecDeque<Vec<String>>,
    wait: f32,
    /// Input the script makes, a batch a frame (a click is a press, then a release).
    input: VecDeque<Vec<egui::Event>>,
    pointer: egui::Pos2,
    /// Frames since the last of that input was taken in.
    settled: u32,
    /// Frames a `clickon` has waited for its control, greyed out in what was drawn last, to be usable.
    greyed: u32,
    /// What the editor put on the clipboard last (a script's Ctrl+V pastes it, as the system's
    /// clipboard would; empty: nothing is pasted, as egui-winit sends no paste then).
    clipboard: String,
    /// Whether a script drives the window (`RUSTPG_STUDIO_SCRIPT` was given).
    drives: bool,
}

/// How many frames a script's `clickon` waits for a greyed-out control before it says that it is disabled.
const GREYED_FRAMES: u32 = 5;

impl Script {
    /// The pointer moved to `pos`, and a click there when `click` (`how`: `ctrl` = with Ctrl
    /// held, `right` = the other button).
    fn pointer_at(&mut self, pos: egui::Pos2, click: bool, how: &str) {
        self.pointer = pos;
        let modifiers = match how {
            "ctrl" if click => egui::Modifiers::COMMAND | egui::Modifiers::CTRL,
            "shift" if click => egui::Modifiers::SHIFT,
            _ => egui::Modifiers::NONE,
        };
        self.input.push_back(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::PointerMoved(pos)]);
        if click {
            let which = if how == "right" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
            let button = |pressed| egui::Event::PointerButton { pos, button: which, pressed, modifiers };
            self.input.push_back(vec![button(true)]);
            self.input.push_back(vec![button(false)]);
            self.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        }
    }

    fn from_env() -> Script {
        let text = std::env::var("RUSTPG_STUDIO_SCRIPT").unwrap_or_default();
        Script { cmds: text.split(';').map(|c| c.split_whitespace().map(str::to_string).collect::<Vec<_>>()).filter(|c| !c.is_empty()).collect(), wait: 0.0, input: VecDeque::new(), pointer: egui::Pos2::ZERO, settled: 0, greyed: 0, clipboard: String::new(), drives: !text.trim().is_empty() }
    }

    /// A key, or a chord (`ctrl+f`, `ctrl+shift+p`, `Enter`), as the window gets it from a
    /// keyboard: the modifiers held, the key pressed and let go, the modifiers let go. Ctrl+C,
    /// Ctrl+X and Ctrl+V come as egui-winit makes them, as a copy, a cut and a paste (of what the
    /// editor copied last). False: no such key.
    fn chord(&mut self, text: &str) -> bool {
        let Some(sc) = keys::parse(text) else { return false };
        let mut modifiers = sc.modifiers;
        if modifiers.command {
            // (On Linux and Windows Ctrl is the command key: both are held.)
            modifiers.ctrl = !cfg!(target_os = "macos");
            modifiers.mac_cmd = cfg!(target_os = "macos");
        }
        let held = modifiers != egui::Modifiers::NONE;
        if held {
            self.input.push_back(vec![egui::Event::ModifiersChanged(modifiers)]);
        }
        let clip = if modifiers.command_only() {
            match sc.logical_key {
                egui::Key::C => Some(Some(egui::Event::Copy)),
                egui::Key::X => Some(Some(egui::Event::Cut)),
                egui::Key::V => Some((!self.clipboard.is_empty()).then(|| egui::Event::Paste(self.clipboard.clone()))),
                _ => None,
            }
        } else {
            None
        };
        match clip {
            Some(event) => self.input.push_back(event.into_iter().collect()),
            None => {
                let event = |pressed| egui::Event::Key { key: sc.logical_key, physical_key: None, pressed, repeat: false, modifiers };
                self.input.push_back(vec![event(true)]);
                self.input.push_back(vec![event(false)]);
            }
        }
        if held {
            self.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        }
        true
    }
}

struct Studio {
    shell: shell::Shell,
    script: Script,
    frames: u32,
    fps_time: f64,
    fps: f32,
    /// `RUSTPG_PERF`: frames and seconds since the last `editor systems` line.
    perf_frames: u32,
    perf_time: f64,
    /// The window was told to close (once).
    closing: bool,
    /// Agents' asks for a picture of the window, back with the picture (it arrives a frame later).
    window_shots: (std::sync::mpsc::Sender<WindowShot>, std::sync::mpsc::Receiver<WindowShot>),
}

/// An agent's `screenshot_editor` with the window's picture.
type WindowShot = (editor_core::mcp::ShotRequest, std::sync::Arc<egui::ColorImage>);

/// The window's picture as the engine's image.
fn rgba_of(img: &egui::ColorImage) -> rustpg_engine::imageio::Rgba {
    let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    rustpg_engine::imageio::Rgba { w: img.width() as u32, h: img.height() as u32, px }
}

impl Studio {
    /// The editor in a window (`ctx` and `rs`: eframe's) or off screen (`offscreen`'s).
    fn new(ctx: &egui::Context, rs: &eframe::egui_wgpu::RenderState, project_dir: Option<PathBuf>, start: rustpg_engine::runtime::StartOptions) -> Studio {
        // The engine draws with egui's device: what it draws is a texture egui can show.
        thumbs::set_window(ctx);
        gfx::init(rs.device.clone(), rs.queue.clone(), 16, 16, &gfx::conf::Conf::default());
        // The 3D scene's pipelines (the map view's, its water's reflections) made on threads while
        // the project loads, not in the first frames that show a map.
        rustpg_engine::render::scene3d::prepare_pipelines();
        if std::env::var_os("RUSTPG_GFX_INFO").is_some() {
            let i = rs.adapter.get_info();
            rustpg_engine::say!(Gfx, "{} ({:?}, {:?}, driver {} {}); the editor's window", i.name, i.backend, i.device_type, i.driver, i.driver_info);
            rustpg_engine::say!(Gfx, "{}", gfx::gpu::limits_said(&rs.device));
        }
        rustpg_engine::perf::say(&format!("editor window_ready ms={:.1}", rustpg_engine::perf::since_start_ms()));
        let mut watch = rustpg_engine::perf::Watch::start();
        let mut shell = shell::Shell::open(project_dir, start);
        watch.step("editor", "project_open", &format!("maps={} models={} items={}", shell.ws.maps.len(), shell.ws.project.db.models.len(), shell.ws.project.db.items.len()));
        shell.ws.perf_memory("project_open");
        shell.ws.looking_at = "the overview".into();
        shell.started();
        let script = Script::from_env();
        // (A scripted run finds controls by their names: `clickon`, `where`, `labels`.)
        if !script.cmds.is_empty() {
            labels::start(ctx);
        }
        Studio { shell, script, frames: 0, fps_time: 0.0, fps: 0.0, perf_frames: 0, perf_time: 0.0, closing: false, window_shots: std::sync::mpsc::channel() }
    }

    fn run_script(&mut self, ctx: &egui::Context, dt: f32) {
        self.script.wait -= dt;
        self.script.settled = if self.script.input.is_empty() { self.script.settled.saturating_add(1) } else { 0 };
        // (Input the script made is taken in first: a batch a frame.)
        while self.script.wait <= 0.0 && self.script.input.is_empty() {
            let Some(cmd) = self.script.cmds.pop_front() else { return };
            // (Controls are found by name in what the last frame drew: after the script's own
            // input, a frame more, so a click's effect has been drawn.)
            if matches!(cmd[0].as_str(), "clickon" | "hoveron" | "where" | "labels") && self.script.settled < 2 {
                self.script.cmds.push_front(cmd);
                return;
            }
            // (Greyed out in the last frame: what was typed, or the word before this one, may be about to change that.)
            if cmd[0] == "clickon" && self.script.greyed < GREYED_FRAMES && labels::greyed_out(ctx, &cmd[1..]) {
                self.script.greyed += 1;
                self.script.cmds.push_front(cmd);
                return;
            }
            self.script.greyed = 0;
            // (`RUSTPG_PERF`: what each line took, `[perf] editor word=WORD ms=N`.)
            let (word, began) = (rustpg_engine::perf::on().then(|| cmd.iter().take(3).cloned().collect::<Vec<_>>().join("_")), std::time::Instant::now());
            self.word(ctx, cmd);
            if let Some(word) = word {
                rustpg_engine::perf::say(&format!("editor word={word} ms={:.1}", began.elapsed().as_secs_f64() * 1000.0));
            }
        }
    }

    /// One line of the script (its words; the first is never missing). Words that want
    /// something not given say so and do nothing: no word panics on what is left out
    /// (`every_script_word_survives_missing_words`).
    fn word(&mut self, ctx: &egui::Context, cmd: Vec<String>) {
        let Some(name) = cmd.first() else { return };
        match words::find(name) {
            Some(words::Run::Page(run)) => println!("[{name}] {}", run(&mut self.shell, ctx, &cmd[1..])),
            Some(words::Run::Window(run)) => run(self, ctx, &cmd),
            // Anything else is a command of the editor (`map.open village`, `edit.undo`…).
            None => {
                let line = cmd.join(" ");
                match self.shell.run(&line) {
                    Ok(m) => println!("[cmd] {line}: {}", m.replace('\n', " | ")),
                    Err(e) => println!("[cmd] {line}: failed: {e}"),
                }
            }
        }
    }
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.draw(ui, frame.wgpu_render_state());
    }

    fn on_exit(&mut self) {
        self.finish();
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.take_script_input(raw);
    }
}

/// What the window (`eframe::App`) and the run without one (`offscreen`) both do.
impl Studio {
    /// A frame: the script and the agents at work, then the shell.
    fn draw(&mut self, ui: &mut egui::Ui, rs: Option<&eframe::egui_wgpu::RenderState>) {
        let ctx = ui.ctx().clone();
        gfx::begin_frame();
        let dt = gfx::time::get_frame_time();
        // (A frame that stood still for long, a game being made for the Play tab, is a hitch
        // of its own: it isn't averaged into the frames a second shown after it.)
        if dt > 0.5 {
            (self.frames, self.fps_time) = (0, 0.0);
        } else {
            self.frames += 1;
            self.fps_time += dt as f64;
        }
        if self.fps_time >= 0.5 {
            self.fps = self.frames as f32 / self.fps_time as f32;
            self.frames = 0;
            self.fps_time = 0.0;
        }
        let systems = if rustpg_engine::perf::on() { rustpg_engine::perf::systems_now() } else { Vec::new() };
        let began = std::time::Instant::now();
        self.run_script(&ctx, dt);
        let script_ms = began.elapsed().as_secs_f64() * 1000.0;
        // Agents work between frames, like script commands.
        self.shell.ws.mcp_drain();
        let agents_ms = began.elapsed().as_secs_f64() * 1000.0 - script_ms;
        // (A project an agent made and opened: the window shows it as if opened here.)
        if self.shell.ws.mcp.made.take().is_some() {
            self.shell.adopt_workspace();
        }
        self.shell.ui(ui, rs, self.fps);
        // (`RUSTPG_PERF`: a frame over its budget says where its time went.)
        let ms = began.elapsed().as_secs_f64() * 1000.0;
        if ms > 1000.0 / 60.0 && rustpg_engine::perf::on() {
            rustpg_engine::perf::say(&format!("editor frame slow ms={ms:.1} script_ms={script_ms:.1} agents_ms={agents_ms:.1} ui_ms={:.1} looking={} {}", ms - script_ms - agents_ms, self.shell.ws.looking_at.replace(' ', "_"), rustpg_engine::perf::systems_since(&systems, 1.0)));
        }
        // (`RUSTPG_PERF`: once a second, where the frames' time went, system by system.)
        if rustpg_engine::perf::on() {
            self.perf_frames += 1;
            self.perf_time += dt as f64;
            if self.perf_time >= 1.0 {
                let systems = rustpg_engine::perf::systems_report(self.perf_frames);
                if !systems.is_empty() {
                    rustpg_engine::perf::say(&format!("editor systems {systems}"));
                }
                (self.perf_frames, self.perf_time) = (0, 0.0);
            }
        }
        // (What the editor copies is what a script's Ctrl+V pastes.)
        if let Some(text) = ctx.output(|o| o.commands.iter().rev().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })) {
            self.script.clipboard = text;
        }
        // A picture of the whole window comes with the next frame: its answer waits for it.
        for ask in self.shell.ws.mcp_window_shots() {
            let back = self.window_shots.0.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: std::sync::Arc<egui::ColorImage>| {
                let _ = back.send((ask, img));
            })));
        }
        while let Ok((ask, img)) = self.window_shots.1.try_recv() {
            self.shell.ws.mcp_answer_shot(ask, Ok(rgba_of(&img)));
        }
        self.shell.ws.mcp_answer_shots(Some(&mut |ws, spec| mapview::MapView::shot(ws, spec)));
        // The window's close button: unsaved changes and the clean-up of unused files are asked
        // about first (the window stays until they are answered).
        if ctx.input(|i| i.viewport().close_requested()) && !self.shell.quit_now {
            if !self.shell.leaving_asks() {
                self.shell.leave(leaving::Leaving::Quit);
            }
            if !self.shell.quit_now {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        // (Answered: now it may close.)
        if self.shell.quit_now && !self.closing {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        gfx::end_frame();
        // The game and the agents move on by themselves: a frame after every frame.
        ctx.request_repaint();
    }

    /// The project file gets what was saved last (it is otherwise written a little later, on a
    /// thread).
    fn finish(&mut self) {
        self.shell.ws.finish_project_file();
    }

    /// The script's clicks and keys join what the window got.
    fn take_script_input(&mut self, raw: &mut egui::RawInput) {
        // A window a script drives has the keyboard, as a person's would: the system may give it
        // to another window, and egui keeps no widget's focus (the map view's Ctrl+C, a field
        // being written) in a window without it.
        if self.script.drives {
            raw.focused = true;
            raw.events.retain(|e| !matches!(e, egui::Event::WindowFocused(false)));
        }
        if let Some(batch) = self.script.input.pop_front() {
            raw.events.extend(batch);
        }
    }
}

/// `--headless [PROJECT] [--mcp PORT]`: the editor without a window. The project is opened (none:
/// an agent makes one with `create_project`) and the agent server answers until the process is
/// stopped (or for `--seconds N`): agents and scripts work on a project where there is no display. With a graphics device (one without a window;
/// a software renderer only with `RUSTPG_ALLOW_SOFTWARE=1`) textures and models are loaded
/// and map pictures, model sheets and checks are drawn off screen as in the window; without one
/// they say so. Play-tests start the game as usual.
///
/// A project named that can't be opened (none there, one made before the formats of now) is a failure: said, no server,
/// exit code 1; so is a port that is taken.
fn headless(project: Option<PathBuf>, port: u16, seconds: Option<f64>) -> std::process::ExitCode {
    let done = serve(project, port, seconds);
    // However it ended, the graphics device goes before the process does (`gfx::close`): its pipelines are still being
    // made on threads of their own then, and the driver unloaded under them ended a refused project in a segmentation fault.
    rustpg_engine::runtime::release_graphics();
    gfx::close();
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            rustpg_engine::say!(Studio, "{why}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// [`headless`]'s work: the project opened and the agent server answering. Err: why there is none.
fn serve(project: Option<PathBuf>, port: u16, seconds: Option<f64>) -> Result<(), String> {
    use editor_core::{Gpu, Workspace};
    // (The size of the screen is no matter: map pictures are drawn into pictures of their own.)
    let gpu = match gfx::init_headless(64, 64) {
        Ok(()) => {
            rustpg_engine::say!(Studio, "pictures: drawn without a window, on a graphics device of their own");
            rustpg_engine::render::scene3d::prepare_pipelines();
            Gpu::Yes
        }
        Err(e) => {
            rustpg_engine::say!(Studio, "pictures: none ({e}); map pictures, model sheets and checks need a graphics device");
            Gpu::No
        }
    };
    // (Without a project: an agent makes one with create_project, or there is nothing to do.)
    let mut ws = match project {
        None => {
            let mut ws = Workspace::empty();
            ws.gpu = gpu;
            rustpg_engine::say!(Studio, "no project open: an agent makes one with create_project");
            ws
        }
        Some(project) => {
            let ws = Workspace::open_path(project.clone(), gpu).map_err(|e| editor_core::project_file::creator_words(&format!("{}: {e:#}", project.display())))?;
            rustpg_engine::perf::step("editor", "project_open", rustpg_engine::perf::since_start_ms(), "headless");
            ws.perf_memory("project_open");
            ws
        }
    };
    ws.looking_at = "nothing (no window)".into();
    ws.refresh_refs();
    ws.mcp.start(port).map_err(|e| format!("the agent server: {e}"))?;
    let started = std::time::Instant::now();
    let mut last_tick = 0.0;
    while seconds.is_none_or(|s| started.elapsed().as_secs_f64() < s) {
        ws.mcp_drain();
        if ws.gpu == Gpu::Yes && !ws.mcp.shots.is_empty() {
            // Pictures of maps drawn off screen as the window's map view draws them.
            gfx::begin_frame();
            ws.mcp_answer_shots(Some(&mut |ws, spec| match spec.rect {
                None => Err("this editor runs without a window (--headless), so there is no window to take a picture of".into()),
                Some(_) => mapview::MapView::shot(ws, spec),
            }));
            gfx::end_frame();
        } else {
            ws.mcp_answer_shots(None);
        }
        // (No tabs to follow what was renamed or deleted.)
        ws.gone.clear();
        let now = started.elapsed().as_secs_f64();
        if now - last_tick > 1.0 {
            last_tick = now;
            ws.watch_project();
            ws.project_file_tick();
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    ws.mcp.stop();
    ws.finish_project_file();
    // (The workspace's pictures go with it, before the graphics device.)
    Ok(())
}

fn main() -> std::process::ExitCode {
    // (`RUSTPG_PERF`: the report counts from here.)
    rustpg_engine::perf::start();
    // (Windows: output to the console it was started from, a message box when it panics.)
    rustpg_engine::desktop::startup("The R(ust)PG editor");
    // `--help` / `--version`: said, and nothing opened or read (no settings, no library).
    if let Some(text) = help_or_version(std::env::args().skip(1)) {
        println!("{text}");
        return std::process::ExitCode::SUCCESS;
    }
    // Started in a checkout of R(ust)PG: the asset library is the starter library's folder.
    editor_core::repo_mode::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--headless") {
        // (`--headless` alone, or followed by another option: no project open.)
        let project = opt("--headless").filter(|p| !p.starts_with("--")).map(PathBuf::from);
        let port = opt("--mcp").and_then(|p| p.parse().ok()).unwrap_or(editor_core::DEFAULT_PORT);
        return headless(project, port, opt("--seconds").and_then(|s| s.parse().ok()));
    }
    let shown = window(&args);
    // The window and the app (the game in its Play tab with them) have gone: the engine's hold on
    // the graphics device goes too, before the process ends (`gfx::close`).
    rustpg_engine::runtime::release_graphics();
    gfx::close();
    match shown {
        Ok(()) => std::process::ExitCode::SUCCESS,
        // (No graphics adapter, no display: said in a message box on Windows too.)
        Err(e) => rustpg_engine::desktop::fatal("The R(ust)PG editor", &e),
    }
}

/// What `rustpg-editor --help` / `-h` (the usage) and `--version` / `-V` print; None for any other
/// start.
fn help_or_version(args: impl Iterator<Item = String>) -> Option<String> {
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                return Some(format!(
                    "R(ust)PG Studio {}\n\nusage: rustpg-editor [PROJECT_DIR] [--map NAME [--spawn NAME]]\n       rustpg-editor --headless [PROJECT_DIR] [--mcp PORT] [--seconds N]\n       rustpg-editor --help | --version\n\nWithout a project: the example of the checkout it is started in (repository mode), else the home screen.\n--headless: no window; the agent server (MCP) on PORT works on the project. RUSTPG_STUDIO_SCRIPT drives the window for tests, RUSTPG_OFFSCREEN=WxH runs it without opening one.",
                    env!("CARGO_PKG_VERSION")
                ))
            }
            "-V" | "--version" => return Some(format!("rustpg-editor {}", env!("CARGO_PKG_VERSION"))),
            _ => {}
        }
    }
    None
}

/// R(ust)PG's emblem (a sword on a shield), the 0.35 editor's window icon too.
fn window_icon() -> egui::IconData {
    let img = rustpg_engine::icon::emblem();
    egui::IconData { rgba: img.px, width: img.w, height: img.h }
}

/// The editor's window, or with `RUSTPG_OFFSCREEN=WxH` the same without one. Err: why it couldn't be shown.
fn window(args: &[String]) -> Result<(), String> {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    // The project named; without one the example of a checkout started in, else the home screen.
    let project_dir = editor_core::repo_mode::project_to_open(args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from));
    let start = rustpg_engine::runtime::StartOptions { map: opt("--map"), spawn: opt("--spawn"), title: opt("--map").is_none(), dev: true, ..Default::default() };
    if let Some(size) = gfx::window::off_screen_size() {
        return offscreen::run(size, project_dir, start);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("R(ust)PG Studio").with_inner_size([1500.0, 800.0]).with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        // The device the engine draws with (`gfx::init`): asked for as the game asks for its own
        // (`gfx::gpu::device_descriptor`), refused with the game's words when the adapter lacks it (`gfx::gpu::choose`).
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(eframe::egui_wgpu::WgpuSetupCreateNew {
                // The game's backend (`gfx::gpu::backends`: Vulkan, Metal on macOS), not egui-wgpu's
                // default, which adds OpenGL.
                instance_descriptor: gfx::gpu::instance_descriptor(),
                // The game's choice of adapter too (`gfx::gpu::choose`): a software renderer only with
                // `RUSTPG_ALLOW_SOFTWARE=1`, and none that lacks what the engine needs; egui-wgpu's own
                // choice takes whatever the driver lists first.
                native_adapter_selector: Some(std::sync::Arc::new(gfx::gpu::choose)),
                device_descriptor: std::sync::Arc::new(gfx::gpu::device_descriptor),
                ..eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle()
            }),
            ..Default::default()
        },
        // An X11 window where there is an X server, as the game's (`gfx::window`): a Wayland
        // compositor hands no frames to a covered window, and scripted runs would stand still.
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                use winit::platform::x11::EventLoopBuilderExtX11;
                let x11 = std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty());
                if x11 && !std::env::var_os("RUSTPG_WAYLAND").is_some_and(|v| v == "1") {
                    builder.with_x11();
                }
            }
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let _ = builder;
        })),
        ..Default::default()
    };
    // The name is the window's app id (Wayland) / class (X11): the command's name, as the AppImage's
    // desktop entry is named (`rustpg-editor.desktop`), so the desktop groups the window with it.
    // (The Flatpak's entry is named by its id: its `StartupWMClass=rustpg-editor` ties the window
    // to it, as the AppImage's does; crates/packaging's desktop_entry.)
    eframe::run_native("rustpg-editor", options, Box::new(move |cc| {
        let rs = cc.wgpu_render_state.as_ref().expect("eframe was started with the wgpu renderer");
        Ok(Box::new(Studio::new(&cc.egui_ctx, rs, project_dir, start)))
    }))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word of the script (`words::WORDS`) has its entry in the reference that sessions and people read,
    /// `Documentation/dev/editor-script.md`: a line of a list that starts with it.
    #[test]
    fn every_script_word_is_in_the_reference() {
        let doc = include_str!("../../../Documentation/dev/editor-script.md");
        let mut missing = Vec::new();
        for w in words::WORDS.iter().map(|(w, _)| *w) {
            let entry = |sep: &str| doc.contains(&format!("\n- `{w}{sep}"));
            if !entry(" ") && !entry("`") && !missing.contains(&w) {
                missing.push(w);
            }
        }
        assert!(missing.is_empty(), "Documentation/dev/editor-script.md has no entry (a line `- `WORD …` …`) for the script words {missing:?}");
    }

    /// The words (`words::WORDS`) stay in alphabetical order, each once.
    #[test]
    fn the_word_table_is_in_order() {
        let table: Vec<&str> = words::WORDS.iter().map(|(w, _)| *w).collect();
        for pair in table.windows(2) {
            assert!(pair[0] < pair[1], "words.rs: {:?} before {:?}: the table is in alphabetical order, each word once", pair[0], pair[1]);
        }
    }

    /// Every script word alone, and with one word of junk after it, on a project without a
    /// window: none panics (a bare `publish` did, slicing words that weren't there).
    #[test]
    fn every_script_word_survives_missing_words() {
        let base = rustpg_engine::paths::test_scratch("script-words");
        let _ = std::fs::remove_dir_all(&base);
        // (Settings, library and the game's settings of the test's own: nothing of the person running it.)
        editor_core::files::config_dir_here(Some(base.join("config")));
        std::env::set_var("RUSTPG_LIBRARY", base.join("lib"));
        std::env::set_var("RUSTPG_SETTINGS_DIR", base.join("settings"));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let ws = editor_core::Workspace::new(dir, editor_core::Gpu::No).unwrap();
        let shell = shell::Shell::around(ws, Default::default());
        let script = Script { cmds: VecDeque::new(), wait: 0.0, input: VecDeque::new(), pointer: egui::Pos2::ZERO, settled: 0, greyed: 0, clipboard: String::new(), drives: false };
        let mut studio = Studio { shell, script, frames: 0, fps_time: 0.0, fps: 0.0, perf_frames: 0, perf_time: 0.0, closing: false, window_shots: std::sync::mpsc::channel() };
        let ctx = egui::Context::default();
        let words: Vec<String> = words::WORDS.iter().map(|(w, _)| w.to_string()).collect();
        for w in ["status", "publish", "project", "mapclick", "pixels", "graph", "leave", "testsetup"] {
            assert!(words.iter().any(|x| x == w), "{w} is read from the table: {words:?}");
        }
        // (A word of junk that is a path in the test's folder: words that take a file look there.)
        let junk = base.join("zzq").display().to_string();
        // (The input a word makes goes through egui as a frame takes it: a pointer at no place
        // at all, as `mapclick` made with no map shown, panics there.)
        let frame = |studio: &mut Studio| {
            let events: Vec<egui::Event> = studio.script.input.drain(..).flatten().collect();
            let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |_| {});
            out.textures_delta.clear();
        };
        for w in &words {
            studio.word(&ctx, vec![w.clone()]);
            frame(&mut studio);
            studio.word(&ctx, vec![w.clone(), junk.clone()]);
            frame(&mut studio);
        }
        // A map word with the map's tab not shown (the project's map is open, its view never drawn).
        studio.shell.ws.open_map("start");
        for line in ["mapclick 3 3", "mapdrag 1 1 4 4", "maphover 2 2"] {
            studio.word(&ctx, line.split(' ').map(str::to_string).collect());
            assert!(studio.script.input.is_empty(), "{line}: no input made");
            frame(&mut studio);
        }
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}

#[cfg(test)]
mod help_tests {
    #[test]
    fn help_and_version_are_said_without_opening_anything() {
        let said = |args: &[&str]| super::help_or_version(args.iter().map(|a| a.to_string()));
        assert!(said(&["--help"]).is_some_and(|t| t.contains("usage: rustpg-editor") && t.contains("--headless")));
        assert_eq!(said(&["some/project", "-h"]), said(&["--help"]));
        assert_eq!(said(&["--version"]), Some(format!("rustpg-editor {}", env!("CARGO_PKG_VERSION"))));
        assert_eq!(said(&["-V"]), said(&["--version"]));
        assert_eq!(said(&["example_project", "--map", "village"]), None);
    }
}
