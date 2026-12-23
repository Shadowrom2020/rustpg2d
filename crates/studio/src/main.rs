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
mod agentspage;
mod animshop;
mod artpage;
mod artshop;
mod buildtool;
mod bulkbar;
mod charshop;
mod classfeatures;
mod classlevels;
mod cleanupwin;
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
mod iconblock;
mod itemshop;
mod keys;
mod labels;
mod langpage;
mod layout;
mod librarypage;
mod logpage;
mod mapview;
mod modelshop;
mod namespage;
mod nav;
mod nodesview;
mod packspage;
mod pick;
mod pictures;
mod pixeledit;
mod play;
mod pluginspage;
mod prefs;
mod propshop;
mod publish;
mod questshop;
mod scene;
mod scriptedit;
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
    /// What the editor put on the clipboard last (a script's Ctrl+V pastes it, as the system's
    /// clipboard would; empty: nothing is pasted, as egui-winit sends no paste then).
    clipboard: String,
    /// Whether a script drives the window (`RUSTPG_STUDIO_SCRIPT` was given).
    drives: bool,
}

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
        Script { cmds: text.split(';').map(|c| c.split_whitespace().map(str::to_string).collect::<Vec<_>>()).filter(|c| !c.is_empty()).collect(), wait: 0.0, input: VecDeque::new(), pointer: egui::Pos2::ZERO, settled: 0, clipboard: String::new(), drives: !text.trim().is_empty() }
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
    fn new(cc: &eframe::CreationContext<'_>, project_dir: Option<PathBuf>, start: rustpg_engine::runtime::StartOptions) -> Studio {
        // The engine draws with eframe's device: what it draws is a texture egui can show.
        let rs = cc.wgpu_render_state.as_ref().expect("eframe was started with the wgpu renderer");
        thumbs::set_window(&cc.egui_ctx);
        gfx::init(rs.device.clone(), rs.queue.clone(), 16, 16, &gfx::conf::Conf::default());
        // The 3D scene's pipelines (the map view's, its water's reflections) made on threads while
        // the project loads, not in the first frames that show a map.
        rustpg_engine::render::scene3d::prepare_pipelines();
        if std::env::var_os("RUSTPG_GFX_INFO").is_some() {
            let i = rs.adapter.get_info();
            eprintln!("[gfx] {} ({:?}, {:?}, driver {} {}); the editor's window", i.name, i.backend, i.device_type, i.driver, i.driver_info);
            eprintln!("[gfx] {}", gfx::gpu::limits_said(&rs.device));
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
            labels::start(&cc.egui_ctx);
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
        let arg = |i: usize| cmd.get(i).map(String::as_str).unwrap_or("");
        // The pages' and workshops' words: a table of their own (`words.rs`).
        if let Some(run) = words::find(arg(0)) {
            println!("[{}] {}", arg(0), run(&mut self.shell, ctx, &cmd[1..]));
            return;
        }
        match arg(0) {
            "wait" => self.script.wait = arg(1).parse().unwrap_or(1.0),
            "status" => {
                let game = self.shell.play.as_mut().map(|p| p.status()).unwrap_or_else(|| "play=none".into());
                // (`sounding=N`: the playings of sounds heard now, the game's and the editor's.)
                println!("[status] fps={:.0} {} sounding={} | {}", self.fps, self.shell.status(), gfx::audio::playing(), game.chars().take(300).collect::<String>());
                // (The running game's own line in full: its clock, flags, variables…)
                if self.shell.play.is_some() {
                    println!("[game] {game}");
                }
                let map = self.shell.map_status();
                if !map.is_empty() {
                    println!("[mapview] {map}");
                }
                println!("[names] {}", self.shell.pages.names.status());
                println!("[dialog] {}", dialogpreview::status());
                println!("[publish] {}", self.shell.pages.publish.status());
                let script = self.shell.script_status();
                if !script.is_empty() {
                    println!("[script] {script}");
                }
                let sound = self.shell.sound_word(&[], ctx.input(|i| i.time));
                if !sound.is_empty() {
                    println!("[sound] {sound}");
                }
                let texture = self.shell.texture_word(&[]);
                if !texture.is_empty() {
                    println!("[texture] {texture}");
                }
                let spell = self.shell.spell_word(&[]);
                if !spell.is_empty() {
                    println!("[spell] {spell}");
                }
                let figure = self.shell.char_word(&[]);
                if !figure.is_empty() {
                    println!("[char] {figure}");
                }
                let prop = self.shell.prop_word(&[]);
                if !prop.is_empty() {
                    println!("[prop] {prop}");
                }
                let nodes = self.shell.nodes_word(&[]);
                if !nodes.is_empty() {
                    println!("[nodes] {nodes}");
                }
                if let Some(doc) = self.shell.world_doc_word(&[]) {
                    println!("[worldmap] {doc}");
                }
                // (What the editor last told the person.)
                println!("[said] {}", self.shell.ws.status.0);
                println!("[world] {} link={}", self.shell.world_status(), self.shell.link.as_ref().map_or("-".to_string(), |(m, z)| format!("{m}:{z}")));
            }
            // Projects: `project new PATH [sex:…] [creator:…] [map:WxH]`, `project open PATH`, `project example`, `project close`.
            "project" => {
                let path = PathBuf::from(cmd[2.min(cmd.len())..].join(" "));
                // (`project new PATH [sex:male|female|ask] [creator:on|off] [map:WxH]`: with the
                // basics from the library, as the home screen makes one; `project empty PATH …`:
                // nothing in it but what the words ask.)
                let new = |basics: bool| {
                    let mut game = editor_core::library::NewGame { basics, ..Default::default() };
                    let words: Vec<&str> = cmd[2.min(cmd.len())..].iter().map(String::as_str).collect();
                    game.take_words(&words).map(|rest| (PathBuf::from(rest.join(" ")), game))
                };
                let r = match arg(1) {
                    "new" | "empty" => new(arg(1) == "new").and_then(|(path, game)| self.shell.new_project(&path, &game)),
                    "open" => self.shell.switch_project(&path),
                    "close" => self.shell.close_project(),
                    // (`project example`: the home screen's *The example game*, the user's own copy of it.)
                    "example" => editor_core::files::example_copy().map_err(|e| format!("{e:#}")).and_then(|copy| self.shell.switch_project(&copy)),
                    other => Err(format!("project {other}: new PATH [sex:male|female|ask] [creator:on|off] [map:WxH], empty PATH [...], open PATH, example, close")),
                };
                println!("[project] {}", r.map_or_else(|e| format!("failed: {e}"), |()| if self.shell.ws.project_open { format!("{} at {}", self.shell.ws.project.config.name, self.shell.ws.project_location().display()) } else { "none".to_string() }));
            }
            // The Library tab: `library tick KIND ID`, `library tick all` (what is shown, the project
            // hasn't), `library untick all`, `library add` (what is ticked, into the project, one step);
            // `library look KIND ID|-`, `library kind KIND|-`, `library filter pack|licence|tag VALUE|-`,
            // `library filter KEY VALUE|-` (the kind's own: `filter level 3`), `library filter -`,
            // `library search TEXT|-`, `library only on|off`, `library tag KIND ID TAG [off]` (librarypage.rs `word`).
            "library" => match arg(1) {
                "tick" if arg(2) == "all" => {
                    let n = self.shell.pages.library.tick_all(&mut self.shell.ws);
                    println!("[library] ticked {n} more | {}", self.shell.pages.library.status(&self.shell.ws));
                }
                "tick" => match rustpg_engine::refactor::RefKind::parse(arg(2)) {
                    Some(kind) if self.shell.pages.library.tick(&mut self.shell.ws, kind, arg(3)) => {}
                    _ => println!("[script] the library has no {} {}", arg(2), arg(3)),
                },
                "add" => {
                    self.shell.pages.library.add(&mut self.shell.ws);
                    println!("[library] {}", self.shell.pages.library.status(&self.shell.ws));
                }
                // *Send to library* of a definition (`library send KIND ID`), and the answer of
                // the window it may open (`library send replace|copy|cancel`).
                "send" => {
                    let shell = &mut self.shell;
                    match (arg(2), rustpg_engine::refactor::RefKind::parse(arg(2))) {
                        ("replace" | "copy" | "cancel", _) => shell.pages.library.answer_send(&mut shell.ws, match arg(2) {
                            "replace" => Some(true),
                            "copy" => Some(false),
                            _ => None,
                        }),
                        (_, Some(kind)) if shell.ws.project.db.has(kind, arg(3)) => shell.pages.library.send(&mut shell.ws, vec![(kind, arg(3).to_string())]),
                        _ => println!("[script] library send KIND ID, or replace|copy|cancel: the project has no {} {}", arg(2), arg(3)),
                    }
                    println!("[library] {} | {}", shell.pages.library.status(&shell.ws), shell.ws.status.0);
                }
                "" | "status" => println!("[library] {}", self.shell.pages.library.status(&self.shell.ws)),
                _ => {
                    let shell = &mut self.shell;
                    if let Err(e) = shell.pages.library.word(&mut shell.ws, &cmd[1..]) {
                        println!("[script] {e}");
                    }
                    println!("[library] {}", shell.pages.library.status(&shell.ws));
                }
            },
            // A file dropped on the window: `dropfile PATH` opens *New…* with it, as a real drop does.
            "dropfile" => {
                let path = PathBuf::from(cmd[1.min(cmd.len())..].join(" "));
                self.shell.dropped(&path);
            }
            // What the next file dialog answers (a script never opens a real one): `pickanswer PATH`.
            "pickanswer" => pick::answer_next(PathBuf::from(cmd[1.min(cmd.len())..].join(" "))),
            // A change of many, as a kind's table makes it: `bulk KIND ID,ID… FIELD set|add|percent|formula VALUE…`.
            "bulk" => {
                let ids: Vec<String> = arg(2).split(',').filter(|i| !i.is_empty()).map(str::to_string).collect();
                let r = match (rustpg_engine::refactor::RefKind::parse(arg(1)), editor_core::bulk::BulkOp::parse(arg(4))) {
                    (Some(kind), Some(op)) => self.shell.ws.bulk_change(kind, &ids, arg(3), op, &cmd[5.min(cmd.len())..].join(" ")),
                    _ => Err("bulk KIND ID,ID… FIELD set|add|percent|formula VALUE".into()),
                };
                println!("[bulk] {}", r.unwrap_or_else(|e| format!("failed: {e}")));
            }
            // *Find a setting*: `findsetting TEXT…` prints the hits (`K page pointer label`), `findsetting pick K`
            // goes to one; alone: `-` or `SITE:waiting|marked` (the setting gone to).
            "findsetting" if cmd.len() == 1 => println!("[findsetting] {}", findsetting::status()),
            "findsetting" => match self.shell.pages.find_setting.word(&cmd[1..]) {
                Ok((said, hit)) => {
                    println!("[findsetting] {said}");
                    if let Some(h) = hit {
                        self.shell.go_to(&editor_core::search::Target::Setting(h.pointer));
                    }
                }
                Err(e) => println!("[findsetting] failed: {e}"),
            },
            // The Publishing page: `publish name|out VALUE`, `publish linux|windows|macos|zip|pack|appimage|flatpak on|off`,
            // `publish check` prints the pre-flight, `publish go` exports.
            "publish" => match arg(1) {
                // `publish go` starts the export on its thread (`status` says `result=running:STEP K/N`),
                // `publish wait` waits for it and prints what it wrote, `publish cancel` stops it before its next step.
                "go" => {
                    self.shell.save_scripts();
                    self.shell.pages.publish.export(&mut self.shell.ws);
                    match &self.shell.pages.publish.result {
                        Some(Err(e)) => println!("[publish] failed: {e}"),
                        _ => println!("[publish] started"),
                    }
                }
                "wait" => {
                    self.shell.pages.publish.wait(&mut self.shell.ws);
                    match &self.shell.pages.publish.result {
                        Some(Ok(m)) => m.lines().for_each(|l| println!("[publish] {l}")),
                        Some(Err(e)) => e.lines().for_each(|l| println!("[publish] failed: {l}")),
                        None => println!("[publish] nothing runs"),
                    }
                }
                "cancel" => println!("[publish] {}", if self.shell.pages.publish.cancel() { "cancelling" } else { "nothing runs" }),
                // `publish icon PATH|-`: the game's icon from a PNG (copied in as icon.png), or the hero's again.
                "icon" => println!("[publish] {}", self.shell.pages.publish.set_icon(&mut self.shell.ws, &cmd[2..].join(" ")).unwrap_or_else(|e| format!("failed: {e}"))),
                "check" => {
                    let pre = self.shell.pages.publish.preflight(&self.shell.ws).clone();
                    pre.stops.iter().for_each(|s| println!("[publish] stop: {s}"));
                    pre.notes.iter().for_each(|s| println!("[publish] note: {s}"));
                    pre.writes.iter().for_each(|s| println!("[publish] writes: {s}"));
                }
                // (Alone: what it takes.)
                "" => println!("[publish] say what: name VALUE, out FOLDER, linux|windows|macos|zip|pack|appimage|flatpak on|off, icon PATH|-, check, go, wait, cancel"),
                what => {
                    if let Err(e) = self.shell.pages.publish.set(&self.shell.ws, what, &cmd.get(2..).unwrap_or_default().join(" ")) {
                        println!("[script] {e}");
                    }
                }
            },
            // The Flags and variables page: `names open KIND NAME` opens a name's row,
            // `names rename KIND OLD NEW` renames it everywhere (KIND: flag, variable, text).
            "names" => {
                let Some(kind) = editor_core::names::NameKind::parse(arg(2)) else {
                    println!("[script] names open|rename flag|variable|text NAME [NEW]");
                    return;
                };
                match arg(1) {
                    "rename" => println!("[names] {}", self.shell.ws.rename_name(kind, arg(3), arg(4)).unwrap_or_else(|e| format!("not renamed: {e}"))),
                    _ => match self.shell.pages.names.pick(&self.shell.ws, kind, arg(3)) {
                        Ok(()) => println!("[names] {}", self.shell.pages.names.status()),
                        Err(e) => println!("[names] not opened: {e}"),
                    },
                }
            }
            // A picture of tiles of the map being worked on, as agents get it:
            // `mapshot X Y W H PATH [ZOOM]`.
            "mapshot" => {
                let n = |i: usize| arg(i).parse::<u32>().unwrap_or(1);
                let spec = editor_core::mcp::exec::ShotSpec { rect: Some((n(1), n(2), n(3), n(4))), zoom: arg(6).parse().ok(), grid: None, collision: None, zones: None, text: String::new() };
                let r = mapview::MapView::shot(&mut self.shell.ws, &spec).and_then(|img| img.encode().map_err(|e| e.to_string())).and_then(|png| std::fs::write(arg(5), png).map_err(|e| e.to_string())); // (Plain: a script's picture.)
                println!("[mapshot] {}", r.map_or_else(|e| format!("failed: {e}"), |()| arg(5).to_string()));
            }
            // The view of the map being worked on. Places are tiles (fractions allowed; a whole
            // number is the tile's middle): `mapclick X Y [ctrl|shift|right|double]`,
            // `mapdrag X1 Y1 X2 Y2`, `maphover X Y` use the window's pointer for real;
            // `mapview CX CY ZOOM`, `maptool NAME`, `mapopt grid|zones|collision|light|weather|ground|scenery|things on|off`,
            // `mapplace KIND ID|-`, `mapzone KIND`, `mapbuild MODE …` (`BuildTool::script`),
            // `mapselect NAME…|-`, `mapact delete|duplicate|turn`.
            "mapclick" | "maphover" | "mapdrag" | "maprelease" | "mapview" | "maptool" | "mapopt" | "mapplace" | "mapalong" | "mapzone" | "mapground" | "mapbuild" | "mapselect" | "mapact" => {
                let ts = self.shell.ws.ts();
                let num = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
                if arg(0) == "mapact" {
                    self.shell.map_act(&cmd[1..].join(" "));
                    return;
                }
                // The button held by `mapdrag … hold` goes up where the pointer is.
                if arg(0) == "maprelease" {
                    let pos = self.script.pointer;
                    self.script.input.push_back(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
                    return;
                }
                if arg(0) == "mapselect" {
                    let what = cmd[1..].join(" ");
                    let found = self.shell.ws.find_object(&what);
                    if let Some((view, _)) = self.shell.map_view() {
                        match found {
                            Some(s) => view.select(s),
                            None => view.sel.clear(),
                        }
                    }
                    if found.is_none() && what != "-" {
                        println!("[script] nothing on the map is called '{what}'");
                    }
                    return;
                }
                let Some((view, on)) = self.shell.map_view() else {
                    println!("[script] no map is open");
                    return;
                };
                match arg(0) {
                    "mapview" => view.look_at(gfx::math::vec2((num(1) + 0.5) * ts, (num(2) + 0.5) * ts), if arg(3).is_empty() { 1.0 } else { num(3) }),
                    "maptool" => match mapview::Tool::named(arg(1)) {
                        Some(t) if !mapview::Tool::offered(&on).any(|o| o == t) => println!("[script] a structure's map has no {} tool", t.label()),
                        Some(t) => view.tool = t,
                        None => println!("[script] no tool '{}'", arg(1)),
                    },
                    "mapopt" => {
                        let on = arg(2) != "off";
                        match arg(1) {
                            "grid" => view.opts.grid = on,
                            "zones" => view.opts.zones = on,
                            "collision" => view.opts.collision = on,
                            "light" => {
                                view.opts.lighting = on;
                                if let Ok(h) = arg(3).parse() {
                                    view.opts.hour = h;
                                }
                            }
                            "weather" => view.opts.weather = on,
                            "parallax" => view.opts.parallax = on,
                            "walls" => view.opts.whole_walls = on,
                            "ground" => view.layers[0] = on,
                            "scenery" => view.layers[1] = on,
                            "things" => view.layers[2] = on,
                            other => println!("[script] no view option '{other}'"),
                        }
                    }
                    "mapplace" => {
                        let kind = rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1));
                        view.place = kind.map(|k| (k, arg(2).to_string()));
                        view.tool = mapview::Tool::Place;
                    }
                    "mapalong" => {
                        if let Err(e) = view.along_word(&cmd[1..]) {
                            println!("[script] {e}");
                        }
                    }
                    // The Terrain tool: `mapground MATERIAL|erase [brush|line|rect|circle|ellipse|smooth|fill] [WIDTH_TILES] [square] [snap] [ring]`.
                    "mapground" => {
                        view.tool = mapview::Tool::Terrain;
                        view.material = Some(if arg(1) == "erase" { String::new() } else { arg(1).to_string() });
                        if let Some(m) = mapview::GroundMode::named(arg(2)) {
                            view.ground_mode = m;
                        }
                        if let Ok(w) = arg(3).parse::<f32>() {
                            view.brush.size = w * ts / 2.0;
                        }
                        view.brush.square = cmd.iter().any(|a| a == "square");
                        view.brush.snap = cmd.iter().any(|a| a == "snap");
                        view.ground_ring = cmd.iter().any(|a| a == "ring");
                    }
                    "mapzone" => {
                        // (A kind of two words needs no quotes: `mapzone Fishing spot round`.)
                        let mut words = &cmd[1..];
                        view.zone_round = words.len() > 1 && words.last().is_some_and(|w| w == "round");
                        if view.zone_round {
                            words = &words[..words.len() - 1];
                        }
                        view.zone_kind = mapview::zone_kind_named(&words.join(" "));
                        view.tool = mapview::Tool::Zones;
                    }
                    "mapbuild" => {
                        view.tool = mapview::Tool::Build;
                        if let Err(e) = view.build.script(&cmd[1..]) {
                            println!("[script] {e}");
                        }
                    }
                    _ => {
                        let a = view.window_pos(ts, num(1), num(2));
                        // (A map whose tab isn't drawn has no place in the window: a pointer there
                        // would be no number at all, which egui refuses.)
                        let b = view.window_pos(ts, num(3), num(4));
                        if !(view.shown() && a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
                            println!("[script] the map {on} isn't shown: show its tab first (tab map:{on}), then wait a moment");
                            return;
                        }
                        // (`mapclick X Y ctrl|shift|ctrlshift|right|double`, `mapdrag X1 Y1 X2 Y2 alt` = a region of tiles; `ctrl`, `shift`, `ctrlshift` snap a dragged thing.)
                        let how = match arg(0) {
                            "mapclick" => arg(3),
                            "mapdrag" if arg(5) != "hold" => arg(5),
                            _ => "",
                        };
                        // (`mapdrag … hold`: the button stays down at the end, for a picture of what is dragged; `maprelease` lets go.)
                        let hold = arg(0) == "mapdrag" && cmd.iter().skip(5).any(|w| w == "hold");
                        let modifiers = match how {
                            "ctrl" => egui::Modifiers::COMMAND | egui::Modifiers::CTRL,
                            "shift" => egui::Modifiers::SHIFT,
                            "ctrlshift" => egui::Modifiers::COMMAND | egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                            "alt" => egui::Modifiers::ALT,
                            _ => egui::Modifiers::NONE,
                        };
                        let button = if how == "right" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                        let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers };
                        self.script.pointer = a;
                        self.script.input.push_back(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::PointerMoved(a)]);
                        match arg(0) {
                            "mapclick" => {
                                for _ in 0..if how == "double" { 2 } else { 1 } {
                                    self.script.input.push_back(vec![press(a, true)]);
                                    self.script.input.push_back(vec![press(a, false)]);
                                }
                                self.script.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
                            }
                            "mapdrag" => {
                                let b = view.window_pos(ts, num(3), num(4));
                                self.script.input.push_back(vec![press(a, true)]);
                                for k in 1..=4 {
                                    self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))]);
                                }
                                if !hold {
                                    self.script.input.push_back(vec![press(b, false)]);
                                    self.script.input.push_back(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
                                }
                                self.script.pointer = b;
                            }
                            _ => {}
                        }
                    }
                }
            }
            // The picture of the world map's tab in front, by picture coordinates (as its places
            // have them), with the window's pointer for real: `worldclick X Y [double|right]`,
            // `worlddrag X1 Y1 X2 Y2`.
            // A world map's place on the World view, clicked for real: `worldplace WORLD PLACE [double]`
            // (a click picks it, a double click opens the map it leads to).
            "worldplace" => {
                let Some(at) = self.shell.world.place_pos(arg(1), arg(2)).filter(|p| p.x.is_finite() && p.y.is_finite()) else {
                    println!("[script] the World view shows no place {} of {} (tab world, then wait a moment)", arg(2), arg(1));
                    return;
                };
                let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                self.script.pointer = at;
                self.script.input.push_back(vec![egui::Event::PointerMoved(at)]);
                for _ in 0..if arg(3) == "double" { 2 } else { 1 } {
                    self.script.input.push_back(vec![press(true)]);
                    self.script.input.push_back(vec![press(false)]);
                }
            }
            "worldclick" | "worlddrag" => {
                let num = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
                let Some((doc, id)) = self.shell.world_doc() else {
                    println!("[script] no world map's tab is in front (tab def:world_map:ID)");
                    return;
                };
                let (a, b) = (doc.window_pos(num(1), num(2)), doc.window_pos(num(3), num(4)));
                let drag = arg(0) == "worlddrag";
                if !(doc.shown() && a.x.is_finite() && a.y.is_finite() && (!drag || (b.x.is_finite() && b.y.is_finite()))) {
                    println!("[script] the world map {id} isn't shown: show its tab first, then wait a moment");
                    return;
                }
                let how = if drag { "" } else { arg(3) };
                let button = if how == "right" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                let press = |pos, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
                self.script.pointer = a;
                self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
                if drag {
                    self.script.input.push_back(vec![press(a, true)]);
                    for k in 1..=4 {
                        self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))]);
                    }
                    self.script.input.push_back(vec![press(b, false)]);
                    self.script.pointer = b;
                } else {
                    for _ in 0..if how == "double" { 2 } else { 1 } {
                        self.script.input.push_back(vec![press(a, true)]);
                        self.script.input.push_back(vec![press(a, false)]);
                    }
                }
            }
            "shot" => {
                let path = arg(1).to_string();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: std::sync::Arc<egui::ColorImage>| {
                    let png = rgba_of(&img).encode();
                    match png.map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) { // (Plain: a script's picture.)
                        Ok(()) => println!("[shot] {path}"),
                        Err(e) => println!("[shot] {path} failed: {e}"),
                    }
                })));
                // (The picture is taken with the next frame.)
                self.script.wait = 0.2;
            }
            // A tab by its name (`overview`, `play`, `problems`, `history`, `def:item:potion`, `map:village`).
            "tab" => match self.shell.tab_named(arg(1)) {
                Some(t) => self.shell.show_tab(t),
                None => println!("[script] no tab '{}'", arg(1)),
            },
            // `panel NAME SHARE`: the group holding tab NAME (as `tab` names them: `project`,
            // `problems`, `overview`…) gets SHARE of the split it stands in (the divider beside it
            // moved by name, not by pixels).
            "panel" => {
                let said = match (self.shell.tab_named(arg(1)), arg(2).parse::<f32>()) {
                    (Some(t), Ok(share)) => crate::layout::set_share(&mut self.shell.dock, &t, share),
                    (None, _) => Err(format!("no tab '{}'", arg(1))),
                    (_, Err(_)) => Err(format!("'{}' is no share (0.05 to 0.95)", arg(2))),
                };
                println!("[panel] {} {}", arg(1), said.unwrap_or_else(|e| format!("failed: {e}")));
            }
            // The palettes: `palette TEXT…` (commands) and `goto TEXT…`; `pick N` = Enter on entry N.
            "palette" | "goto" => {
                let kind = if arg(0) == "palette" { shell::PaletteKind::Commands } else { shell::PaletteKind::Search };
                self.shell.open_palette(kind, &cmd[1..].join(" "));
                for (k, (label, detail, _)) in self.shell.palette_entries().iter().enumerate().take(8) {
                    println!("[palette] {k} {label} | {detail}");
                }
            }
            "pick" => {
                if self.shell.palette_pick(arg(1).parse().unwrap_or(0)) {
                    self.shell.palette.open = None;
                }
                if let Some(a) = &self.shell.palette.answer {
                    println!("[palette] answer: {a:?}");
                }
            }
            // A form's field: `field KIND ID /POINTER VALUE…` (the value as data: 12, "text", true).
            "field" => {
                let kind = rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1));
                let r = match kind {
                    Some(k) => self.shell.set_field(k, arg(2), arg(3), &cmd[4.min(cmd.len())..].join(" ")),
                    None => Err(format!("'{}' is not a kind", arg(1))),
                };
                println!("[field] {}", r.unwrap_or_else(|e| format!("failed: {e}")));
            }
            // One of the game's settings: `setting /POINTER VALUE…`.
            "setting" => println!("[setting] {}", self.shell.set_setting(arg(1), &cmd[2.min(cmd.len())..].join(" ")).unwrap_or_else(|e| format!("failed: {e}"))),
            // (The Play tab's game only: a text field of the window takes `press`.)
            "key" => match (self.shell.play.as_mut(), play::key_named(arg(1))) {
                (Some(p), Some(k)) => p.tap(k),
                (None, _) => println!("[script] no game is running (a key for the window is `press {}`)", arg(1)),
                (_, None) => println!("[script] no key '{}' for the game", arg(1)),
            },
            // `keyhold NAME SECS`: a key held down for the game (walking: a tap is one frame).
            "keyhold" => {
                if let (Some(p), Some(k)) = (self.shell.play.as_mut(), play::key_named(arg(1))) {
                    p.hold(k, arg(2).parse().unwrap_or(0.3));
                }
            }
            "pause" | "resume" => {
                if let Some(p) = self.shell.play.as_mut() {
                    p.bar.paused = arg(0) == "pause";
                }
            }
            // The Play tab: `play title|start|here|again|window|MAP X Y [setup]`, `playstep` (one step
            // while paused), `playspeed N`, `playflag NAME on|off`, `playvar NAME VALUE`,
            // `playstate on|off` (the State panel), `playinspect on|off`.
            // (A word with a tile after it is a map, also when the map is called `start`.)
            "play" => match arg(1) {
                "title" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Title),
                "start" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Start),
                "again" if arg(2).is_empty() => self.shell.play_from(shell::PlayFrom::Again),
                "here" | "" => self.shell.play_here(),
                "window" if arg(2).is_empty() => self.shell.play_window(),
                map => self.shell.play_from(shell::PlayFrom::Tile(map.to_string(), (arg(2).parse().unwrap_or(0), arg(3).parse().unwrap_or(0)), arg(4) == "setup")),
            },
            // The running game's state becomes the test setup (`playkeep`; `playkeep -` forgets it).
            "playkeep" => {
                let setup = if arg(1) == "-" { Some(Default::default()) } else { self.shell.play.as_ref().map(|p| p.as_setup()) };
                match setup {
                    Some(s) => {
                        println!("[testsetup] {}", s.summary());
                        self.shell.ws.set_test_setup(s);
                    }
                    None => println!("[script] no game is running"),
                }
            }
            "playstep" | "playspeed" | "playflag" | "playvar" | "playstate" | "playinspect" => match self.shell.play.as_mut() {
                Some(p) => match arg(0) {
                    "playstep" => p.step(),
                    "playspeed" => p.bar.speed = arg(1).parse().unwrap_or(1.0),
                    "playflag" => p.set_flag(arg(1), arg(2) != "off"),
                    "playvar" => p.set_var(arg(1), arg(2).parse().unwrap_or(0)),
                    "playstate" => p.bar.show_state = arg(1) != "off",
                    // (`playinspect place|definition`: the menu an Inspect click opened, answered.)
                    _ if matches!(arg(1), "place" | "definition") => match p.answer_inspected(arg(1) == "place") {
                        Some(a) => self.shell.play_asked(a),
                        None => println!("[script] nothing was clicked with Inspect"),
                    },
                    _ => p.bar.inspect = arg(1) != "off",
                },
                None => println!("[script] no game is running"),
            },
            // The Play tab's Console: `playconsole` prints its last lines, `playconsole LINE…`
            // runs a line in it (`playconsole give potion 2`), `playconsole on|off` shows it.
            // `playerrors` prints the scripts' errors, `playerrors K` goes to the K-th (from 1).
            "playconsole" | "playerrors" => match self.shell.play.as_mut() {
                Some(p) if arg(0) == "playconsole" => match arg(1) {
                    "" => p.console_tail(12).iter().for_each(|l| println!("[console] {l}")),
                    "on" | "off" if cmd.len() == 2 => p.bar.show_console = arg(1) == "on",
                    _ => p.run_line(&cmd[1..].join(" ")),
                },
                Some(p) => {
                    let errors = p.script_errors();
                    match arg(1).parse::<usize>() {
                        Ok(k) if k >= 1 && k <= errors.len() => self.shell.play_asked(crate::play::PlayAsk::ScriptError(errors[k - 1].clone())),
                        _ => errors.iter().enumerate().for_each(|(k, e)| println!("[scripterror] {}: {}", k + 1, e.replace('\n', " | "))),
                    }
                }
                None => println!("[script] no game is running"),
            },
            // The window's own input, as a mouse and a keyboard would make it.
            // (`click X Y ctrl|shift`: with Ctrl or Shift held; `click X Y right`: the other button, for menus.)
            "click" | "hover" => {
                let pos = egui::pos2(arg(1).parse().unwrap_or(0.0), arg(2).parse().unwrap_or(0.0));
                self.script.pointer_at(pos, arg(0) == "click", arg(3));
            }
            // A control by its name (its accessible name or text, as the UI tests find it):
            // `clickon LABEL… [#K] [ctrl|right]`, `hoveron LABEL… [#K]` (the K-th of several,
            // in reading order).
            "clickon" | "hoveron" => {
                let controls = labels::on_screen(ctx);
                let (words, how) = labels::how(&controls, &cmd[1..]);
                match labels::pick(&controls, words) {
                    Ok(c) => {
                        println!("[{}] {}", arg(0), c.describe());
                        self.script.pointer_at(c.rect.center(), arg(0) == "clickon", how);
                    }
                    Err(e) => println!("[{}] {e}", arg(0)),
                }
            }
            // `where LABEL…`: every control of that name with its place; `labels [TEXT]`: the
            // named controls on screen (those whose name or value has TEXT).
            "where" => {
                let controls = labels::on_screen(ctx);
                let found = labels::matching(&controls, &cmd[1..].join(" "));
                if found.is_empty() {
                    println!("[where] no control on screen is called \"{}\"", cmd[1..].join(" "));
                }
                for c in found {
                    println!("[where] {}", c.describe());
                }
            }
            "labels" => {
                let text = cmd[1..].join(" ").to_lowercase();
                let controls = labels::on_screen(ctx);
                let shown: Vec<&labels::Control> = controls.iter().filter(|c| text.is_empty() || c.name.to_lowercase().contains(&text) || c.value.to_lowercase().contains(&text)).collect();
                println!("[labels] {} of {} named controls on screen", shown.len(), controls.len());
                for c in shown {
                    println!("[labels] {}", c.describe());
                }
            }
            // A drag across the window: `drag X1 Y1 X2 Y2` (pressed at the first place, let go at the second).
            "drag" => {
                let n = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
                let (a, b) = (egui::pos2(n(1), n(2)), egui::pos2(n(3), n(4)));
                let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
                self.script.input.push_back(vec![button(a, true)]);
                for k in 1..=6 {
                    self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
                }
                self.script.input.push_back(vec![button(b, false)]);
                self.script.pointer = b;
            }
            // A drag that stays held: `draghold X1 Y1 X2 Y2` (pressed at the first place, moved to
            // the second, the button kept down: `wait`, `windowshot`, `status` meanwhile), then
            // `dragrelease` lets go where the pointer is. A place outside the main window (in its
            // points: `windows places` says where the others are) is over another window.
            "draghold" => {
                let n = |i: usize| arg(i).parse::<f32>().unwrap_or(0.0);
                let (a, b) = (egui::pos2(n(1), n(2)), egui::pos2(n(3), n(4)));
                self.script.input.push_back(vec![egui::Event::PointerMoved(a)]);
                self.script.input.push_back(vec![egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
                for k in 1..=6 {
                    self.script.input.push_back(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
                }
                self.script.pointer = b;
            }
            "dragrelease" => {
                let at = self.script.pointer;
                self.script.input.push_back(vec![egui::Event::PointerMoved(at)]);
                self.script.input.push_back(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
            }
            "wheel" => {
                let delta = egui::vec2(0.0, arg(1).parse().unwrap_or(0.0));
                self.script.input.push_back(vec![egui::Event::PointerMoved(self.script.pointer)]);
                self.script.input.push_back(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE }]);
            }
            "type" => self.script.input.push_back(vec![egui::Event::Text(cmd[1..].join(" "))]),
            // `press KEY` or a chord, `press ctrl+f`, `press ctrl+shift+p` (Ctrl+C / X / V as the
            // window's copy, cut and paste).
            "press" => {
                if !self.script.chord(arg(1)) {
                    println!("[script] no key '{}'", arg(1));
                }
            }
            "size" => ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(arg(1).parse().unwrap_or(1500.0), arg(2).parse().unwrap_or(800.0)))),
            "allfields" => self.shell.show_all = arg(1) != "off",
            // The *New…* gallery (Ctrl+N), with a kind picked: `new [KIND]`.
            "new" => self.shell.new_asset = Some(gallery::NewAsset::of(rustpg_engine::refactor::RefKind::ALL.iter().copied().find(|k| k.name() == arg(1)))),
            // (A script's `quit` never asks about unsaved changes: the run would wait for an
            // answer until its timeout.)
            "quit" => {
                self.shell.quit_now = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // The events graph in front: `graph [dump|focus entity UID|zone UID|-|functions all|map|find TEXT|-|click NODE]`.
            "graph" => {
                for l in self.shell.graph_word(&cmd[1..]) {
                    println!("[graph] {l}");
                }
            }
            // The window's close button: asks first when something isn't saved.
            "closewindow" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            // The toasts that show (`toasts`), the newest's Undo pressed (`toasts undo`).
            "toasts" => self.shell.toasts_word(&cmd[1..]).iter().for_each(|l| println!("[toasts] {l}")),
            // Windows torn off: `tearoff TAB [X Y W H]` (as *Move to a new window*), `tearback
            // TAB|WINDOW|all`, `windows` = the windows and the pinned tabs; `pin TAB`, `unpin TAB`,
            // `closeothers TAB` (a tab's menu), `closetab TAB` (its cross).
            "tearoff" | "tearback" | "windows" | "pin" | "unpin" | "closeothers" | "closetab" | "above" => println!("[windows] {}", self.shell.windows_word(arg(0), &cmd[1..])),
            // A picture of window K torn off: `windowshot K PATH` (through the system's X server:
            // ImageMagick's `import`, as eframe takes no pictures of windows drawn at once).
            "windowshot" => println!("[windowshot] {}", self.window_shot(arg(1), arg(2))),
            // Back and forward among the documents looked at (as Alt+Left / Alt+Right).
            "back" | "forward" => println!("[nav] {}", self.shell.nav_word(&cmd[..1])),
            // Anything else is a command of the editor (`map.open village`, `edit.undo`…).
            _ => {
                let line = cmd.join(" ");
                match self.shell.run(&line) {
                    Ok(m) => println!("[cmd] {line}: {}", m.replace('\n', " | ")),
                    Err(e) => println!("[cmd] {line}: failed: {e}"),
                }
            }
        }
    }
}

impl Studio {
    /// `windowshot K PATH`: a picture of window K torn off, taken through the X server by its
    /// title (ImageMagick's `import`): eframe takes no pictures of windows drawn at once.
    fn window_shot(&mut self, k: &str, path: &str) -> String {
        let Some(w) = k.parse::<u64>().ok().and_then(|k| self.shell.windows.by_id(k)) else { return format!("failed: there is no window {k}: {}", self.shell.windows.status()) };
        let title = format!("{} - R(ust)PG Studio", w.front().map_or_else(|| "Window".to_string(), |t| t.title(&self.shell.ws)));
        match std::process::Command::new("import").args(["-window", &title, path]).output() {
            Ok(out) if out.status.success() => path.to_string(),
            Ok(out) => format!("failed: import: {}", String::from_utf8_lossy(&out.stderr).trim()),
            Err(e) => format!("failed: import (ImageMagick) can't be run: {e}"),
        }
    }
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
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
        self.shell.ui(ui, frame.wgpu_render_state(), self.fps);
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
                self.shell.leave(shell::Leaving::Quit);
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
    fn on_exit(&mut self) {
        self.shell.ws.finish_project_file();
    }

    /// The script's clicks and keys join what the window got.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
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
fn headless(project: Option<PathBuf>, port: u16, seconds: Option<f64>) -> std::process::ExitCode {
    use editor_core::{Gpu, Workspace};
    // (The size of the screen is no matter: map pictures are drawn into pictures of their own.)
    let gpu = match gfx::init_headless(64, 64) {
        Ok(()) => {
            eprintln!("[studio] pictures: drawn without a window, on a graphics device of their own");
            rustpg_engine::render::scene3d::prepare_pipelines();
            Gpu::Yes
        }
        Err(e) => {
            eprintln!("[studio] pictures: none ({e}); map pictures, model sheets and checks need a graphics device");
            Gpu::No
        }
    };
    // (Without a project: an agent makes one with create_project, or there is nothing to do.)
    let mut ws = match project {
        None => {
            let mut ws = Workspace::empty();
            ws.gpu = gpu;
            eprintln!("[studio] no project open: an agent makes one with create_project");
            ws
        }
        Some(project) => match Workspace::open_path(project.clone(), gpu) {
            Ok(ws) => {
                rustpg_engine::perf::step("editor", "project_open", rustpg_engine::perf::since_start_ms(), "headless");
                ws.perf_memory("project_open");
                ws
            }
            Err(e) => {
                eprintln!("[studio] {}", editor_core::project_file::creator_words(&format!("{}: {e:#}", project.display())));
                return std::process::ExitCode::FAILURE;
            }
        },
    };
    ws.looking_at = "nothing (no window)".into();
    ws.refresh_refs();
    if let Err(e) = ws.mcp.start(port) {
        eprintln!("[studio] the agent server: {e}");
        return std::process::ExitCode::FAILURE;
    }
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
    // The workspace's pictures, then the graphics device, before the process ends (`gfx::close`).
    drop(ws);
    rustpg_engine::runtime::release_graphics();
    gfx::close();
    std::process::ExitCode::SUCCESS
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
        Err(e) => rustpg_engine::desktop::fatal("The R(ust)PG editor", &e.to_string()),
    }
}

/// What `rustpg-editor --help` / `-h` (the usage) and `--version` / `-V` print; None for any other
/// start.
fn help_or_version(args: impl Iterator<Item = String>) -> Option<String> {
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                return Some(format!(
                    "R(ust)PG Studio {}\n\nusage: rustpg-editor [PROJECT_DIR] [--map NAME [--spawn NAME]]\n       rustpg-editor --headless [PROJECT_DIR] [--mcp PORT] [--seconds N]\n       rustpg-editor --help | --version\n\nWithout a project: the example of the checkout it is started in (repository mode), else the home screen.\n--headless: no window; the agent server (MCP) on PORT works on the project. RUSTPG_STUDIO_SCRIPT drives the window for tests.",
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

fn window(args: &[String]) -> eframe::Result {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    // The project named; without one the example of a checkout started in, else the home screen.
    let project_dir = editor_core::repo_mode::project_to_open(args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from));
    let start = rustpg_engine::runtime::StartOptions { map: opt("--map"), spawn: opt("--spawn"), title: opt("--map").is_none(), dev: true, ..Default::default() };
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
    eframe::run_native("rustpg-editor", options, Box::new(move |cc| Ok(Box::new(Studio::new(cc, project_dir, start)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of `word`'s first `match`, read from this file (the arms that start a line at
    /// its depth, not the words inside them).
    fn match_words() -> Vec<&'static str> {
        let src = include_str!("main.rs");
        let body = &src[src.find("    fn word(&mut self").expect("the word table")..src.find("impl eframe::App for Studio").expect("its end")];
        let mut out = Vec::new();
        for line in body.lines().filter(|l| l.starts_with("            \"") && l.contains("=>")) {
            let arms = line.split("=>").next().unwrap_or_default().split(" if ").next().unwrap_or_default();
            for w in arms.split('|').map(|w| w.trim().trim_matches('"')).filter(|w| !w.is_empty()) {
                if !out.contains(&w) {
                    out.push(w);
                }
            }
        }
        out
    }

    /// The words `Studio::word` takes: the pages' table (`words::WORDS`), then the words it
    /// matches, read from this file: every arm that starts a line (the nested ones too: alone
    /// they are commands the editor doesn't have, which is fine).
    fn script_words() -> Vec<String> {
        let src = include_str!("main.rs");
        let body = &src[src.find("    fn word(&mut self").expect("the word table")..src.find("impl eframe::App for Studio").expect("its end")];
        let mut out: Vec<String> = words::WORDS.iter().map(|(w, _)| w.to_string()).collect();
        for line in body.lines().map(str::trim).filter(|l| l.starts_with('"') && l.contains("=>")) {
            let arms = line.split("=>").next().unwrap_or_default().split(" if ").next().unwrap_or_default();
            for w in arms.split('|').map(|w| w.trim().trim_matches('"')) {
                if !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase()) && !out.iter().any(|o| o == w) {
                    out.push(w.to_string());
                }
            }
        }
        out
    }

    /// Every word of the script (the pages' table and the arms of `word`'s first `match`, not
    /// the words inside them) has its entry in the reference that sessions and people read,
    /// `Documentation/dev/editor-script.md`: a line of a list that starts with it.
    #[test]
    fn every_script_word_is_in_the_reference() {
        let doc = include_str!("../../../Documentation/dev/editor-script.md");
        let mut missing = Vec::new();
        for w in words::WORDS.iter().map(|(w, _)| *w).chain(match_words()) {
            let entry = |sep: &str| doc.contains(&format!("\n- `{w}{sep}"));
            if !entry(" ") && !entry("`") && !missing.contains(&w) {
                missing.push(w);
            }
        }
        assert!(missing.is_empty(), "Documentation/dev/editor-script.md has no entry (a line `- `WORD …` …`) for the script words {missing:?}");
    }

    /// The pages' words (`words::WORDS`) stay in alphabetical order, each once, and none is also
    /// an arm of `word`'s `match` (the table is asked first: the arm would never run).
    #[test]
    fn the_word_table_is_in_order_and_alone() {
        let table: Vec<&str> = words::WORDS.iter().map(|(w, _)| *w).collect();
        for pair in table.windows(2) {
            assert!(pair[0] < pair[1], "words.rs: {:?} before {:?}: the table is in alphabetical order, each word once", pair[0], pair[1]);
        }
        let both: Vec<&str> = match_words().into_iter().filter(|w| table.contains(w)).collect();
        assert!(both.is_empty(), "words in the table and in word's match too (the arm never runs): {both:?}");
    }

    /// Every script word alone, and with one word of junk after it, on a project without a
    /// window: none panics (a bare `publish` did, slicing words that weren't there).
    #[test]
    fn every_script_word_survives_missing_words() {
        let base = std::env::temp_dir().join(format!("rustpg-script-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // (Settings, library and the game's settings of the test's own: nothing of the person running it.)
        editor_core::files::config_dir_here(Some(base.join("config")));
        std::env::set_var("RUSTPG_LIBRARY", base.join("lib"));
        std::env::set_var("RUSTPG_SETTINGS_DIR", base.join("settings"));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let ws = editor_core::Workspace::new(dir, editor_core::Gpu::No).unwrap();
        let shell = shell::Shell::around(ws, Default::default());
        let script = Script { cmds: VecDeque::new(), wait: 0.0, input: VecDeque::new(), pointer: egui::Pos2::ZERO, settled: 0, clipboard: String::new(), drives: false };
        let mut studio = Studio { shell, script, frames: 0, fps_time: 0.0, fps: 0.0, perf_frames: 0, perf_time: 0.0, closing: false, window_shots: std::sync::mpsc::channel() };
        let ctx = egui::Context::default();
        let words = script_words();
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
