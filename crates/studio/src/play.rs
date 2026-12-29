//! The Play panel: the game running in this process, drawn by the engine into a picture of its
//! own (`gfx::Screen`) that egui shows, with the panel's keys and pointer as its input.

use std::path::Path;

use anyhow::{Context, Result};
use eframe::egui;
use gfx::input::{Input, KeyCode, MouseButton};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, Pointed, StartOptions};

/// What the Play panel asks of the window.
pub enum PlayAsk {
    /// Start again: as it was started, from the title screen, or on the start map.
    Again,
    FromTitle,
    FromStart,
    /// The same start in the game's own window (the real runner).
    OwnWindow,
    /// Open the definition of what was clicked in the game.
    Open(Pointed),
    /// Show what was clicked in the game where it stands on its map (its map's tab, selected).
    Place(Pointed),
    /// Go to where a script error of the game is (the error as the game has it).
    ScriptError(String),
    /// Go to where a message of the game was said: its script's function, the thing on its map, the map.
    Said(rustpg_engine::say::Line),
    /// Go to where an event the game recorded is written (the Debug panel's).
    Event(Box<rustpg_engine::runtime::Event>),
    /// Keep the running game's state as the project's test setup; forget the setup.
    KeepSetup(Box<editor_core::testsetup::TestSetup>),
    ForgetSetup,
    /// *Test setup…*: the setup as a form.
    EditSetup,
}

/// An event to try (*Try it*): what it waits for, whose it is, which of its events (`None`: every
/// one waiting for it, as the game raises it) and what to say of it.
#[derive(Clone, Debug)]
pub struct Tried {
    pub on: rustpg_engine::events::TriggerOn,
    pub owner: rustpg_engine::runtime::EventOwner,
    pub at: Option<rustpg_engine::runtime::EventAt>,
    pub what: String,
    /// A definition placed nowhere: a stand-in of it is put beside the hero in the running game
    /// first (`Game::add_stand_in`), and `owner` becomes it.
    pub stand_in: Option<(rustpg_engine::entity::EntityKind, String)>,
}

/// The smallest screen, in the game's points, its own windows are laid out for: the game's
/// window opens 720 high, and the tallest of them needs that (the character window with an
/// item's details under it, above the action bar: 712); the widest (the character creator) is
/// 860 wide. A Play tab smaller than this shows the game drawn larger and scaled down to fit,
/// as a small window of the game would look scaled: nothing is cut off.
pub const MIN_SCREEN: (f32, f32) = (1024.0, 720.0);

/// How much smaller than the editor's points the game is drawn in a panel of `size` points:
/// 1 when it has room for [`MIN_SCREEN`], else as much as fits it on both sides (the panel's
/// shape kept: the game sees a screen of the panel's shape, at least the minimum each way).
pub fn fit_scale(size: egui::Vec2) -> f32 {
    (size.x / MIN_SCREEN.0).min(size.y / MIN_SCREEN.1).clamp(0.05, 1.0)
}

pub struct PlayView {
    game: Game,
    screen: gfx::Screen,
    input: Input,
    /// The screen's picture as egui knows it, and the size it was registered at; the renderer
    /// it is registered with (let go of when the game goes: restarting doesn't pile them up).
    texture: Option<(egui::TextureId, (u32, u32))>,
    renderer: Option<std::sync::Arc<egui::mutex::RwLock<eframe::egui_wgpu::Renderer>>>,
    /// The bar's switches: paused, the speed, which panels are shown.
    pub bar: Bar,
    /// The game's messages under it: which are shown.
    pub messages: crate::playmessages::Messages,
    /// The Debug panel: what is drawn over the game, what its events did.
    pub debug: crate::playdebug::Debug,
    /// An event to raise once the game has run for a moment (*Try it*): seconds left, the
    /// event. Then what came of it.
    raise: Option<(f32, Tried)>,
    pub raised: Option<String>,
    /// The State panel's search and what is typed into it.
    state: StatePanel,
    /// Keys the script tapped: down for this frame, up in the next.
    tapped: Vec<KeyCode>,
    /// Keys the script holds down, with the seconds each is still held.
    held: Vec<(KeyCode, f32)>,
    /// Frames drawn so far (`RUSTPG_PERF` times the first ones).
    frames: u32,
    /// The line being typed into the developer console.
    console_input: String,
    /// A line for the console once the game has run for a moment (*Run in the game* of a
    /// script's function).
    call: Option<(f32, String)>,
    /// What an *Inspect* click hit, and where: a small menu offers its place and its definition.
    inspected: Option<(Pointed, egui::Pos2, u64)>,
}

/// The Console's heading and what it takes. (Wrapped: beside other panels the hint is wider than its column.)
fn console_head(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Console");
        ui.weak("help lists what it takes; anything else runs as Rhai with the project's functions");
    });
}

/// The line to type for the game's console, as wide as *Run* beside it leaves it; what was typed once it is to run.
fn console_line(ui: &mut egui::Ui, typed: &mut String) -> Option<String> {
    ui.horizontal(|ui| {
        let run = egui::WidgetText::from("Run").into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button).size().x + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
        let r = ui.add(egui::TextEdit::singleline(typed).hint_text("a line for the console, e.g. give potion 2").desired_width((ui.available_width() - run).max(40.0)).font(egui::TextStyle::Monospace));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "A line for the console"));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let go = (ui.button("Run").clicked() || enter) && !typed.trim().is_empty();
        go.then(|| {
            r.request_focus();
            std::mem::take(typed)
        })
    })
    .inner
}

/// The scripts' errors, each a link to its place in the script.
fn errors_panel(ui: &mut egui::Ui, errors: &[String], asks: &mut Vec<PlayAsk>) {
    ui.strong(format!("Script errors ({})", errors.len()));
    if errors.is_empty() {
        ui.weak("None. What goes wrong while the game runs its scripts is listed here, each a link to its line.");
    }
    egui::ScrollArea::vertical().id_salt("script errors").auto_shrink([false, false]).show(ui, |ui| {
        for e in errors {
            let first = e.lines().next().unwrap_or("");
            let r = ui.add(egui::Label::new(egui::RichText::new(first).color(ui.visuals().error_fg_color)).truncate().sense(egui::Sense::click())).on_hover_text(format!("{e}\n\nClick: the script at its line"));
            if r.clicked() {
                asks.push(PlayAsk::ScriptError(e.clone()));
            }
        }
    });
}

/// The panels `which` under the game beside one another, each in a column of its own.
fn side_by_side(ui: &mut egui::Ui, which: &[usize], panel: &mut dyn FnMut(&mut egui::Ui, usize)) {
    if let [one] = which {
        return panel(ui, *one);
    }
    // (A column's own layout is justified: a line that wraps would have its words spread
    // over the whole width.)
    let left = egui::Layout::top_down(egui::Align::LEFT);
    ui.columns(which.len(), |cols| {
        for (ui, which) in cols.iter_mut().zip(which) {
            ui.with_layout(left, |ui| panel(ui, *which));
        }
    });
}

fn call_id() -> egui::Id {
    egui::Id::unique("a line for the game's console")
}

/// Asks the Play tab's game (the one running now or the next one started) to run `line` in its
/// developer console a moment after it starts: a script's function with its arguments.
pub fn call_soon(ctx: &egui::Context, line: String) {
    ctx.data_mut(|d| d.insert_temp(call_id(), Some(line)));
}

impl PlayView {
    pub fn open(project_dir: &Path, start: StartOptions) -> Result<PlayView> {
        let mut watch = rustpg_engine::perf::Watch::start();
        // (What is said while the project is read is the game's too: it takes this list for its own.)
        let said = rustpg_engine::say::List::default();
        let _said = said.enter();
        let project = Project::load(project_dir).with_context(|| format!("loading {}", project_dir.display()))?;
        watch.step("play", "project_read", "");
        let mut screen = gfx::Screen::new(1280, 720, 1.0);
        let mut input = Input::new();
        // The game is made with its screen current: it sizes things by it.
        let mut game = gfx::with_screen(&mut screen, &mut input, || Game::new(project, start))?;
        // (Kept from the start: the Debug panel, opened later, tells what happened before.)
        game.record_events(true);
        watch.step("play", "game_made", "");
        Ok(PlayView { game, screen, input, texture: None, renderer: None, bar: Bar::default(), messages: crate::playmessages::Messages::of(project_dir), debug: Default::default(), raise: None, raised: None, state: StatePanel::default(), tapped: Vec::new(), held: Vec::new(), frames: 0, console_input: String::new(), call: None, inspected: None })
    }

    /// The game's own `status` line, and `playsize=WxH` (the size in points the game lays out
    /// in: the Play tab's, or larger when the tab is smaller than [`MIN_SCREEN`]).
    pub fn status(&mut self) -> String {
        let (w, h) = self.screen.logical_size();
        let inspected = self.inspected.as_ref().map_or("-".to_string(), |(p, ..)| format!("{}#{}", p.def, p.uid));
        // (With the game's screen current: `interface=`, `view=` and the like are its sizes, not
        // the editor's window's.)
        let game = &self.game;
        let status = gfx::with_screen(&mut self.screen, &mut self.input, || game.status());
        let messages = format!("{}:{}", if self.bar.show_messages { "on" } else { "off" }, self.messages.status(&self.game.said()));
        format!("{status} consolelines={} scripterrors={} messages={messages} inspected={inspected} playsize={w:.0}x{h:.0}", self.game.console_lines().len(), self.game.script_errors().len())
    }

    /// Runs a line in the game's developer console now (as typed into the Console panel):
    /// `greet()`, `give potion 2`. The panel shows what came back.
    pub fn run_line(&mut self, line: &str) {
        let game = &mut self.game;
        gfx::with_screen(&mut self.screen, &mut self.input, || game.console_command(line));
        self.bar.show_console = true;
    }

    /// The console's last `n` lines (the script's `playconsole`).
    pub fn console_tail(&self, n: usize) -> Vec<String> {
        let lines = self.game.console_lines();
        lines[lines.len().saturating_sub(n)..].to_vec()
    }

    /// The scripts' errors in the running game.
    pub fn script_errors(&self) -> Vec<String> {
        self.game.script_errors()
    }

    /// The running game's messages, the newest last; and forgotten.
    pub fn said(&self) -> Vec<rustpg_engine::say::Line> {
        self.game.said()
    }

    /// The Debug panel's status and its lines (the script's `playdebug`).
    pub fn debug_status(&self) -> String {
        self.debug.status(&crate::playdebug::Look::of(&self.game), self.bar.show_debug)
    }

    pub fn debug_lines(&self) -> Vec<String> {
        crate::playdebug::Look::of(&self.game).lines()
    }

    /// The recorded event with this number, or the last one whose line has this text.
    pub fn recorded(&self, asked: &str) -> Option<&rustpg_engine::runtime::Event> {
        crate::playdebug::Look::of(&self.game).find(asked)
    }

    pub fn clear_said(&self) {
        self.game.clear_said();
    }

    /// What an *Inspect* click asked: `place` (its place on its map) or its definition, as the
    /// little menu's buttons do (the script's `playinspect place|definition`).
    pub fn answer_inspected(&mut self, place: bool) -> Option<PlayAsk> {
        let (p, ..) = self.inspected.take()?;
        Some(if place && p.uid != 0 { PlayAsk::Place(p) } else { PlayAsk::Open(p) })
    }

    /// A key press for the game from outside (the script).
    pub fn tap(&mut self, key: KeyCode) {
        self.input.key_down(key, false);
        self.tapped.push(key);
    }

    /// A key held down for the game for `secs` (the script: walking takes longer than a tap).
    pub fn hold(&mut self, key: KeyCode, secs: f32) {
        self.input.key_down(key, false);
        self.held.push((key, secs));
    }

    /// Raises an event for a thing of the map once the game has settled (*Try it*).
    pub fn raise_soon(&mut self, tried: Tried) {
        self.raise = Some((0.4, tried));
    }

    /// One step with the next frame, while paused.
    pub fn step(&mut self) {
        self.bar.step_once = true;
    }

    /// Sets or clears a flag of the running game (what the State panel's boxes do).
    pub fn set_flag(&mut self, flag: &str, on: bool) {
        if on {
            self.game.world.story.flags.insert(flag.to_string());
        } else {
            self.game.world.story.flags.remove(flag);
        }
    }

    /// The running game's state: its flags, quests, dialog log.
    pub fn world(&self) -> &rustpg_engine::state::WorldState {
        &self.game.world
    }

    /// The running game's state as a test setup (its level, bag, flags, quests, clock, party).
    pub fn as_setup(&self) -> editor_core::testsetup::TestSetup {
        editor_core::testsetup::TestSetup::of(&self.game.world)
    }

    /// Sets a variable of the running game.
    pub fn set_var(&mut self, name: &str, value: i64) {
        self.game.world.story.vars.insert(name.to_string(), value);
    }

    /// The panel: its bar, the State panel when it is on, the game in the rest.
    /// `setup`: the project's test setup as the State panel says it (empty: there is none).
    pub fn show(&mut self, ui: &mut egui::Ui, rs: &eframe::egui_wgpu::RenderState, setup: &str) -> Vec<PlayAsk> {
        let mut asks = Vec::new();
        egui::Panel::top("play bar").show(ui, |ui| {
            self.bar.show(ui, &mut asks);
            if let Some(said) = &self.raised {
                ui.weak(said.as_str());
            }
        });
        if self.bar.show_state {
            egui::Panel::right("play state").default_size(300.0).resizable(true).show(ui, |ui| self.state.show(ui, &mut self.game.world, setup, &mut asks));
        }
        if self.bar.show_debug {
            egui::Panel::right("play debug").default_size(400.0).size_range(300.0..=800.0).resizable(true).show(ui, |ui| self.debug.show(ui, &crate::playdebug::Look::of(&self.game), &mut asks));
        }
        self.game.set_overlays(self.debug.overlays);
        // New script errors show their panel.
        let errors = self.game.script_errors();
        if errors.len() > self.bar.errors_seen {
            self.bar.show_errors = true;
        }
        self.bar.errors_seen = errors.len();
        let messages = self.game.said();
        self.bar.messages_seen = messages.len();
        if self.bar.show_console || self.bar.show_errors || self.bar.show_messages {
            egui::Panel::bottom("play console").default_size(170.0).resizable(true).show(ui, |ui| self.console_panels(ui, &errors, &messages, &mut asks));
        }
        // A script's function to run (*Run in the game*): once the game has settled.
        if let Some(line) = ui.ctx().data_mut(|d| d.remove_temp::<Option<String>>(call_id())).flatten() {
            // (Long enough for the game to have read a script saved just before.)
            self.call = Some((0.8, line));
        }
        self.game_view(ui, rs);
        self.inspected_menu(ui.ctx(), &mut asks);
        asks
    }

    /// Under the game: the developer console (its lines and a line to type), the scripts'
    /// errors, each a link to its place in the script, and the game's messages: those that are on, side by side.
    fn console_panels(&mut self, ui: &mut egui::Ui, errors: &[String], messages: &[rustpg_engine::say::Line], asks: &mut Vec<PlayAsk>) {
        let console = |ui: &mut egui::Ui, this: &mut PlayView| {
            console_head(ui);
            let lines = this.game.console_lines();
            egui::ScrollArea::vertical().id_salt("console lines").stick_to_bottom(true).auto_shrink([false, false]).max_height((ui.available_height() - 30.0).max(40.0)).show(ui, |ui| {
                for l in lines {
                    let text = egui::RichText::new(l.as_str()).monospace();
                    let text = if l.starts_with("error") || l.starts_with("script error") { text.color(ui.visuals().error_fg_color) } else if l.starts_with("> ") { text.weak() } else { text };
                    ui.label(text);
                }
            });
            if let Some(line) = console_line(ui, &mut this.console_input) {
                this.run_line(&line);
            }
        };
        let shown: Vec<usize> = [self.bar.show_console, self.bar.show_errors, self.bar.show_messages].iter().enumerate().filter(|(_, on)| **on).map(|(k, _)| k).collect();
        let mut panel = |ui: &mut egui::Ui, which: usize| match which {
            0 => console(ui, self),
            1 => errors_panel(ui, errors, asks),
            _ => {
                if self.messages.show(ui, messages, asks) {
                    self.game.clear_said();
                }
            }
        };
        side_by_side(ui, &shown, &mut panel);
    }

    /// The little menu an *Inspect* click opens at the pointer: the thing's place on its map, or
    /// its definition.
    fn inspected_menu(&mut self, ctx: &egui::Context, asks: &mut Vec<PlayAsk>) {
        let Some((p, at, opened)) = self.inspected.clone() else { return };
        let what = if p.name.is_empty() { p.def.clone() } else { format!("{} ({})", p.name, p.def) };
        let mut done = None;
        let r = egui::Area::new(egui::Id::unique("inspected in the game")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.strong(what.as_str());
                let place = ui.add_enabled(p.uid != 0, egui::Button::new(format!("Its place on {}", p.map))).on_hover_text("Its map's tab, with it selected").on_disabled_hover_text("It came in play (a spawned one): it has no place on the map");
                if place.clicked() {
                    done = Some(true);
                }
                if ui.button("Its definition").on_hover_text("The definition it is made from, in its tab").clicked() {
                    done = Some(false);
                }
            });
        });
        if let Some(place) = done {
            if let Some(a) = self.answer_inspected(place) {
                asks.push(a);
            }
        } else if r.response.clicked_elsewhere() && ctx.cumulative_pass_nr() > opened {
            self.inspected = None;
        }
    }

    /// Runs a frame of the game at the panel's size and shows it.
    fn game_view(&mut self, ui: &mut egui::Ui, rs: &eframe::egui_wgpu::RenderState) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, egui::Sense::click());
        let ppp = ui.ctx().pixels_per_point();
        let size = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        // A tab too small for the game's windows: the game gets a screen of at least its
        // minimum, drawn at the tab's pixels (each of the game's points is less than one of the
        // editor's). The pointer is told in pixels: the game turns them into its points.
        self.screen.resize(size.0, size.1, ppp * fit_scale(rect.size()));

        // The panel's input becomes the game's. While inspecting (or with Alt held) the
        // pointer's buttons stay here: a click asks what is under it.
        let over = response.hovered();
        let inspecting = self.bar.inspect || ui.input(|i| i.modifiers.alt);
        let mut clicked = false;
        ui.input(|i| {
            if let Some(pos) = i.pointer.latest_pos() {
                let p = (pos - rect.min) * ppp;
                self.input.mouse_move(p.x, p.y);
            }
            for e in &i.events {
                match e {
                    egui::Event::Key { key, pressed, repeat, .. } if over || !*pressed => {
                        if let Some(k) = key_of(*key) {
                            if *pressed {
                                self.input.key_down(k, *repeat);
                            } else {
                                self.input.key_up(k);
                            }
                        }
                    }
                    egui::Event::Text(t) if over => t.chars().for_each(|c| self.input.char(c)),
                    // (On the release: the menu it opens closes at a click elsewhere, which
                    // the release of the press that opened it would be.)
                    egui::Event::PointerButton { button, pressed, .. } if inspecting && over => clicked |= !*pressed && *button == egui::PointerButton::Primary,
                    egui::Event::PointerButton { button, pressed, .. } if over || !*pressed => {
                        let b = match button {
                            egui::PointerButton::Primary => MouseButton::Left,
                            egui::PointerButton::Secondary => MouseButton::Right,
                            egui::PointerButton::Middle => MouseButton::Middle,
                            _ => MouseButton::Unknown,
                        };
                        self.input.mouse_button(b, *pressed);
                    }
                    egui::Event::MouseWheel { delta, unit, .. } if over => {
                        let notch = if *unit == egui::MouseWheelUnit::Point { 40.0 } else { 1.0 };
                        self.input.wheel(delta.x / notch, delta.y / notch);
                    }
                    _ => {}
                }
            }
        });

        // The game's clock: stopped, a step at a time, slower or faster than the real one. (A
        // fast clock takes several steps a frame; keys pressed count in the first.)
        let real = gfx::time::get_frame_time();
        let (steps, dt) = match (self.bar.paused, std::mem::take(&mut self.bar.step_once)) {
            (true, true) => (1, 1.0 / 60.0),
            (true, false) => (0, 0.0),
            (false, _) if self.bar.speed > 1.0 => (self.bar.speed.round() as u32, real),
            (false, _) => (1, real * self.bar.speed),
        };
        // An event to try: raised once the game has run for a moment.
        if let Some((left, t)) = self.raise.take() {
            let left = left - if self.bar.paused { 0.0 } else { real.min(0.1) };
            if left > 0.0 {
                self.raise = Some((left, t));
            } else {
                // (A definition placed nowhere: a stand-in of it beside the hero, in this game alone.)
                let mut t = t;
                let mut missing = None;
                if let Some((kind, def)) = t.stand_in.take() {
                    match self.game.add_stand_in(kind, &def) {
                        Some(uid) => t.owner = rustpg_engine::runtime::EventOwner::Entity(uid),
                        None => missing = Some(format!("no free tile beside the hero for a stand-in of {def}")),
                    }
                }
                // (One event alone, as the button was on; by its name, all that wait for it.)
                let ran = missing.is_none() && match t.at {
                    Some(at) => self.game.raise_one(&t.on, t.owner, at),
                    None => self.game.raise(&t.on, t.owner),
                };
                let why = if let Some(m) = &missing {
                    m.as_str()
                } else if t.at.is_some() {
                    "its conditions don't hold in this game, or it plays once and has played"
                } else {
                    "the conditions of its events don't hold in this game"
                };
                self.raised = Some(if ran { format!("Tried: {}", t.what) } else { format!("Tried: {}. Nothing ran: {why}", t.what) });
                println!("[try] {}", self.raised.as_deref().unwrap_or_default());
            }
        }
        // A script's function to run (*Run in the game*), the same way: in the console.
        if let Some((left, line)) = self.call.take() {
            let left = left - if self.bar.paused { 0.0 } else { real.min(0.1) };
            if left > 0.0 {
                self.call = Some((left, line));
            } else {
                self.run_line(&line);
                self.raised = Some(format!("Ran in the game: {line} (what came back is in the Console)"));
                println!("[call] {line}");
            }
        }
        let game = &mut self.game;
        let plain = !self.bar.paused && self.bar.speed == 1.0;
        for _ in 0..if plain { 0 } else { steps } {
            gfx::with_screen(&mut self.screen, &mut self.input, || game.step(dt));
            self.input.end_frame();
        }
        let took = std::time::Instant::now();
        let pointed = gfx::with_screen(&mut self.screen, &mut self.input, || {
            // (At the real clock's speed the game runs its own frame, measuring itself.)
            if plain {
                game.frame();
            } else {
                game.draw();
            }
            (inspecting && over).then(|| game.thing_under_pointer()).flatten()
        });
        if self.frames < 6 {
            rustpg_engine::perf::step("play", &format!("frame{}", self.frames), took.elapsed().as_secs_f64() * 1000.0, "");
        }
        self.frames += 1;
        self.input.end_frame();
        for k in self.tapped.drain(..) {
            self.input.key_up(k);
        }
        let passed = ui.input(|i| i.stable_dt).min(0.1);
        for h in &mut self.held {
            h.1 -= passed;
            if h.1 <= 0.0 {
                self.input.key_up(h.0);
            }
        }
        self.held.retain(|h| h.1 > 0.0);

        // egui shows the screen's texture; a new size is a new texture.
        let view = self.screen.texture().view();
        let id = match self.texture {
            Some((id, at)) if at == size => id,
            Some((id, _)) => {
                rs.renderer.write().update_egui_texture_from_wgpu_texture(&rs.device, view, eframe::wgpu::FilterMode::Nearest, id);
                self.texture = Some((id, size));
                id
            }
            None => {
                let id = rs.renderer.write().register_native_texture(&rs.device, view, eframe::wgpu::FilterMode::Nearest);
                self.texture = Some((id, size));
                self.renderer = Some(rs.renderer.clone());
                id
            }
        };
        // (The picture isn't fully opaque everywhere: it is laid on the dark it was made for, not
        // on the theme's background, which would wash it out in the light theme.)
        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_gray(27));
        ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        if self.bar.paused {
            ui.painter().text(rect.left_top() + egui::vec2(10.0, 8.0), egui::Align2::LEFT_TOP, "Paused", egui::FontId::proportional(14.0), egui::Color32::from_rgb(255, 220, 120));
        }
        // What a click would show, said at the pointer; clicked, a little menu offers its place
        // on its map and its definition.
        if let Some(p) = pointed {
            let what = if p.name.is_empty() { p.def.clone() } else { format!("{} ({})", p.name, p.def) };
            if self.inspected.is_none() {
                response.clone().on_hover_text_at_pointer(format!("{what}: click for its place on the map or its definition"));
            }
            if clicked {
                let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center()) + egui::vec2(8.0, 8.0);
                self.inspected = Some((p, at, ui.ctx().cumulative_pass_nr()));
            }
        }
    }
}

impl Drop for PlayView {
    fn drop(&mut self) {
        if let (Some((id, _)), Some(r)) = (self.texture, &self.renderer) {
            r.write().free_texture(&id);
        }
    }
}

/// The Play tab's bar: how the game runs (paused, a step, its speed), what a click does, which
/// panels are shown beside and under it, the test setup and the game's own window.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub paused: bool,
    /// How fast the game's clock runs against the real one (0.25 to 4).
    pub speed: f32,
    /// One step while paused, with the next frame.
    pub step_once: bool,
    /// Clicks tell what is under them instead of playing (Alt+click does it at any time).
    pub inspect: bool,
    /// The State panel is shown.
    pub show_state: bool,
    /// The Debug panel is shown (`playdebug.rs`).
    pub show_debug: bool,
    /// The developer console's lines and the scripts' errors, as panels under the game.
    pub show_console: bool,
    pub show_errors: bool,
    /// The game's messages (`playmessages.rs`), beside them, and how many there are (the button says them).
    pub show_messages: bool,
    pub messages_seen: usize,
    /// How many script errors there were when last looked (the button says them).
    pub errors_seen: usize,
}

impl Default for Bar {
    fn default() -> Self {
        Bar { paused: false, speed: 1.0, step_once: false, inspect: false, show_state: false, show_debug: false, show_console: false, show_errors: false, show_messages: false, messages_seen: 0, errors_seen: 0 }
    }
}

impl Bar {
    pub fn show(&mut self, ui: &mut egui::Ui, asks: &mut Vec<PlayAsk>) {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Restart", |ui| {
                if ui.button("As it was started").clicked() {
                    asks.push(PlayAsk::Again);
                    ui.close();
                }
                if ui.button("From the title screen").on_hover_text("As players get it (F5)").clicked() {
                    asks.push(PlayAsk::FromTitle);
                    ui.close();
                }
                if ui.button("On the start map").on_hover_text("Without the title screen").clicked() {
                    asks.push(PlayAsk::FromStart);
                    ui.close();
                }
            });
            if ui.selectable_label(self.paused, "Pause").on_hover_text("Stops the game's clock; the panel stays as it is").clicked() {
                self.paused = !self.paused;
            }
            if ui.add_enabled(self.paused, egui::Button::new("Step")).on_hover_text("One sixtieth of a second further").clicked() {
                self.step_once = true;
            }
            ui.separator();
            ui.weak("Speed");
            for (speed, label) in [(0.25, "1/4"), (0.5, "1/2"), (1.0, "1x"), (2.0, "2x"), (4.0, "4x")] {
                if ui.selectable_label(self.speed == speed, label).clicked() {
                    self.speed = speed;
                }
            }
            ui.separator();
            ui.toggle_value(&mut self.inspect, "Inspect").on_hover_text("A click on a character, a prop or an item shows its place on its map or its definition, instead of playing (Alt+click does it at any time)");
            ui.toggle_value(&mut self.show_state, "State").on_hover_text("Flags, variables, quests, the party and the bag of the running game: seen and changed");
            ui.toggle_value(&mut self.show_debug, "Debug").on_hover_text("What events did, action by action, and what changed just now; zones, hitboxes, use spots, ways and senses drawn over the game");
            ui.toggle_value(&mut self.show_console, "Console").on_hover_text("The game's developer console under it: what scripts print, and lines to run (give potion 2, greet())");
            let errors = self.errors_seen;
            let label = if errors == 0 { "Script errors".to_string() } else { format!("Script errors ({errors})") };
            // (Red while off; switched on, the selected button's own text colour: red on its
            // blue was hard to read in either theme.)
            let label = if errors == 0 || self.show_errors { egui::RichText::new(label) } else { egui::RichText::new(label).color(ui.visuals().error_fg_color) };
            ui.toggle_value(&mut self.show_errors, label).on_hover_text("What went wrong in the scripts while the game ran: a click on one goes to its line");
            let messages = if self.messages_seen == 0 { "Messages".to_string() } else { format!("Messages ({})", self.messages_seen) };
            ui.toggle_value(&mut self.show_messages, messages).on_hover_text("What the game found wrong while it ran, and why an event did nothing: each with a link to its place");
            ui.separator();
            if ui.button("Test setup…").on_hover_text("What a test-play starts with: the hero's level, class and bag, flags, variables, quests, the hour, the party").clicked() {
                asks.push(PlayAsk::EditSetup);
            }
            if ui.button("Own window").on_hover_text("The same start in the game's own window, as players run it: for the last check").clicked() {
                asks.push(PlayAsk::OwnWindow);
            }
        });
    }

}

/// The State panel: what the running game holds (its place and clock, flags, variables,
/// quests, the party, the bag), searched, and changed while it runs.
#[derive(Default)]
pub struct StatePanel {
    /// What its lists are searched for.
    filter: String,
    /// What is typed into its "add" rows: a flag, a variable, an item.
    add: [String; 3],
}

impl StatePanel {
    /// What the running game holds: seen, searched and changed while it runs.
    pub fn show(&mut self, ui: &mut egui::Ui, world: &mut rustpg_engine::state::WorldState, setup: &str, asks: &mut Vec<PlayAsk>) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Keep as the test setup").on_hover_text("What the game holds now (the hero's level, the bag, flags, variables, quests, the hour, the party) is what Play from here with the test setup starts with").clicked() {
                asks.push(PlayAsk::KeepSetup(Box::new(editor_core::testsetup::TestSetup::of(world))));
            }
            if !setup.is_empty() && ui.button("Forget it").on_hover_text(format!("The test setup now: {setup}")).clicked() {
                asks.push(PlayAsk::ForgetSetup);
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search the state"));
        let f = self.filter.trim().to_lowercase();
        let fits = |name: &str| f.is_empty() || name.to_lowercase().contains(&f);
        let add = &mut self.add;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("On {}", world.place.map));
                ui.separator();
                ui.label("Day");
                ui.add(egui::DragValue::new(&mut world.clock.day)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Day"));
                ui.label("Hour");
                ui.add(egui::DragValue::new(&mut world.clock.hour).range(0.0..=23.99).speed(0.05).fixed_decimals(1)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Hour"));
            });
            egui::CollapsingHeader::new(format!("Flags ({})", world.story.flags.len())).default_open(true).show(ui, |ui| {
                let mut off = None;
                for flag in world.story.flags.iter().filter(|n| fits(n)) {
                    let mut on = true;
                    if ui.checkbox(&mut on, flag.as_str()).on_hover_text("Untick to clear it").changed() {
                        off = Some(flag.clone());
                    }
                }
                if let Some(flag) = off {
                    world.story.flags.remove(&flag);
                }
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut add[0]).hint_text("a flag to set").desired_width(150.0));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "A flag to set"));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Set").clicked() || enter) && !add[0].trim().is_empty() {
                        world.story.flags.insert(add[0].trim().to_string());
                        add[0].clear();
                    }
                });
            });
            egui::CollapsingHeader::new(format!("Variables ({})", world.story.vars.len())).default_open(true).show(ui, |ui| {
                for (name, value) in world.story.vars.iter_mut().filter(|(n, _)| fits(n)) {
                    ui.horizontal(|ui| {
                        let by = ui.label(name.as_str()).id;
                        ui.add(egui::DragValue::new(value)).labelled_by(by);
                    });
                }
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut add[1]).hint_text("a variable").desired_width(150.0));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "A variable to add"));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Add").clicked() || enter) && !add[1].trim().is_empty() {
                        world.story.vars.entry(add[1].trim().to_string()).or_insert(0);
                        add[1].clear();
                    }
                });
            });
            egui::CollapsingHeader::new(format!("Quests ({})", world.story.quests.len())).default_open(true).show(ui, |ui| {
                use rustpg_engine::quest::QuestStatus;
                for (id, q) in world.story.quests.iter_mut().filter(|(n, _)| fits(n)) {
                    ui.horizontal(|ui| {
                        let by = ui.label(id.as_str()).id;
                        ui.add(egui::DragValue::new(&mut q.stage).prefix("stage ")).labelled_by(by);
                        for (status, label) in [(QuestStatus::Active, "active"), (QuestStatus::Completed, "done"), (QuestStatus::Failed, "failed"), (QuestStatus::Cancelled, "cancelled")] {
                            if ui.selectable_label(q.status == status, label).clicked() {
                                q.status = status;
                            }
                        }
                    });
                }
                if world.story.quests.is_empty() {
                    ui.weak("None started.");
                }
            });
            egui::CollapsingHeader::new(format!("Party ({})", world.party.members.len())).default_open(true).show(ui, |ui| {
                for c in &world.party.members {
                    ui.label(format!("{}{}{}", if c.name.is_empty() { format!("#{}", c.uid) } else { c.name.clone() }, c.sheet.hp.map_or(String::new(), |hp| format!(" · {hp} hit points")), if c.down.is_some() { " · down" } else { "" }));
                }
                if world.party.members.is_empty() {
                    ui.weak("The hero is alone.");
                }
            });
            let held = world.hero.inventory.slots.iter().flatten().count();
            egui::CollapsingHeader::new(format!("Bag ({held})")).default_open(true).show(ui, |ui| {
                for stack in world.hero.inventory.slots.iter_mut() {
                    let Some(st) = stack.as_mut().filter(|st| fits(&st.item)) else { continue };
                    let mut gone = false;
                    ui.horizontal(|ui| {
                        let by = ui.label(st.item.as_str()).id;
                        ui.add(egui::DragValue::new(&mut st.count).range(0..=9999)).labelled_by(by);
                        gone = st.count == 0;
                    });
                    if gone {
                        *stack = None;
                    }
                }
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut add[2]).hint_text("an item's id").desired_width(150.0));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "An item to give"));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Give").clicked() || enter) && !add[2].trim().is_empty() {
                        world.hero.inventory.add(add[2].trim(), 1);
                        add[2].clear();
                    }
                });
            });
        });
    }

}

/// egui's key as the game's.
fn key_of(key: egui::Key) -> Option<KeyCode> {
    use egui::Key as E;
    use KeyCode as K;
    Some(match key {
        E::ArrowDown => K::Down,
        E::ArrowLeft => K::Left,
        E::ArrowRight => K::Right,
        E::ArrowUp => K::Up,
        E::Escape => K::Escape,
        E::Tab => K::Tab,
        E::Backspace => K::Backspace,
        E::Enter => K::Enter,
        E::Space => K::Space,
        E::Insert => K::Insert,
        E::Delete => K::Delete,
        E::Home => K::Home,
        E::End => K::End,
        E::PageUp => K::PageUp,
        E::PageDown => K::PageDown,
        E::Minus => K::Minus,
        E::Equals => K::Equal,
        // (egui's own key for + : the numeric pad's and the layouts' on which + needs no Shift.)
        E::Plus => K::Equal,
        E::Comma => K::Comma,
        E::Period => K::Period,
        E::Slash => K::Slash,
        E::Semicolon => K::Semicolon,
        E::OpenBracket => K::LeftBracket,
        E::CloseBracket => K::RightBracket,
        E::Backslash => K::Backslash,
        E::Backtick => K::GraveAccent,
        E::Num0 => K::Key0,
        E::Num1 => K::Key1,
        E::Num2 => K::Key2,
        E::Num3 => K::Key3,
        E::Num4 => K::Key4,
        E::Num5 => K::Key5,
        E::Num6 => K::Key6,
        E::Num7 => K::Key7,
        E::Num8 => K::Key8,
        E::Num9 => K::Key9,
        E::A => K::A,
        E::B => K::B,
        E::C => K::C,
        E::D => K::D,
        E::E => K::E,
        E::F => K::F,
        E::G => K::G,
        E::H => K::H,
        E::I => K::I,
        E::J => K::J,
        E::K => K::K,
        E::L => K::L,
        E::M => K::M,
        E::N => K::N,
        E::O => K::O,
        E::P => K::P,
        E::Q => K::Q,
        E::R => K::R,
        E::S => K::S,
        E::T => K::T,
        E::U => K::U,
        E::V => K::V,
        E::W => K::W,
        E::X => K::X,
        E::Y => K::Y,
        E::Z => K::Z,
        E::F1 => K::F1,
        E::F2 => K::F2,
        E::F3 => K::F3,
        E::F4 => K::F4,
        E::F5 => K::F5,
        E::F6 => K::F6,
        E::F7 => K::F7,
        E::F8 => K::F8,
        E::F9 => K::F9,
        E::F10 => K::F10,
        E::F11 => K::F11,
        E::F12 => K::F12,
        _ => return None,
    })
}

/// A key by the name scripts use (`e`, `escape`, `down`…).
pub fn key_named(name: &str) -> Option<KeyCode> {
    egui::Key::from_name(name).or_else(|| egui::Key::from_name(&name.to_uppercase())).and_then(key_of).or(match name {
        "up" => Some(KeyCode::Up),
        "down" => Some(KeyCode::Down),
        "left" => Some(KeyCode::Left),
        "right" => Some(KeyCode::Right),
        "escape" => Some(KeyCode::Escape),
        "enter" => Some(KeyCode::Enter),
        "space" => Some(KeyCode::Space),
        "tab" => Some(KeyCode::Tab),
        _ => None,
    })
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;
    use rustpg_engine::state::WorldState;

    /// What the bar or the State panel asked, in words.
    fn said(asks: &[PlayAsk]) -> Vec<String> {
        asks.iter()
            .map(|a| match a {
                PlayAsk::Again => "again".to_string(),
                PlayAsk::FromTitle => "from the title".to_string(),
                PlayAsk::FromStart => "from the start".to_string(),
                PlayAsk::OwnWindow => "own window".to_string(),
                PlayAsk::EditSetup => "edit the setup".to_string(),
                PlayAsk::ForgetSetup => "forget the setup".to_string(),
                PlayAsk::KeepSetup(s) => format!("keep flags={} items={:?} vars={:?}", s.flags.join(","), s.items, s.vars),
                PlayAsk::Open(_) | PlayAsk::Place(_) | PlayAsk::ScriptError(_) | PlayAsk::Said(_) | PlayAsk::Event(_) => "other".to_string(),
            })
            .collect()
    }

    fn toggled(h: &Harness<'_, (Bar, Vec<PlayAsk>)>, label: &str) -> bool {
        h.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
    }

    /// The bar's buttons by their names: pausing, a step while paused, the speed, the switches
    /// of the panels, the errors counted on their button, and what it asks of the window.
    #[test]
    fn the_bar_switches_how_the_game_runs_and_asks_the_window_the_rest() {
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 200.0)).build_ui_state(|ui, s: &mut (Bar, Vec<PlayAsk>)| s.0.show(ui, &mut s.1), (Bar::default(), Vec::new()));
        h.run();
        for name in ["Restart", "Pause", "Step", "1/4", "1/2", "1x", "2x", "4x", "Inspect", "State", "Debug", "Console", "Script errors", "Messages", "Test setup…", "Own window"] {
            assert!(h.query_by_label(name).is_some(), "the bar has {name}");
        }
        // Running: the clock at its own speed; Step only while paused.
        assert!(toggled(&h, "1x") && !toggled(&h, "2x") && !toggled(&h, "Pause"));
        assert!(h.get_by_label("Step").accesskit_node().is_disabled());
        h.get_by_label("Pause").click();
        h.run();
        assert!(h.state().0.paused && toggled(&h, "Pause"));
        assert!(!h.get_by_label("Step").accesskit_node().is_disabled());
        h.get_by_label("Step").click();
        h.run();
        assert!(h.state().0.step_once, "a step with the next frame");
        h.get_by_label("2x").click();
        h.run();
        assert_eq!(h.state().0.speed, 2.0);
        assert!(toggled(&h, "2x") && !toggled(&h, "1x"));
        // The switches of what a click does and of the panels.
        for name in ["Inspect", "State", "Debug", "Console", "Script errors", "Messages"] {
            h.get_by_label(name).click();
            h.run();
            assert!(toggled(&h, name), "{name} is on");
        }
        let b = &h.state().0;
        assert!(b.inspect && b.show_state && b.show_debug && b.show_console && b.show_errors && b.show_messages);
        // Errors the game had are counted on their button.
        h.state_mut().0.errors_seen = 2;
        h.run();
        assert!(h.query_by_label("Script errors (2)").is_some() && h.query_by_label("Script errors").is_none());
        h.state_mut().0.messages_seen = 3;
        h.run();
        assert!(h.query_by_label("Messages (3)").is_some());
        // What the window does: a restart from its menu, the setup's form, the game's own window.
        h.get_by_label("Restart").click();
        h.run();
        h.get_by_label("From the title screen").click();
        h.run();
        h.get_by_label("Test setup…").click();
        h.run();
        h.get_by_label("Own window").click();
        h.run();
        assert_eq!(said(&h.state().1), ["from the title", "edit the setup", "own window"]);
    }

    /// The State panel over a game's state: its place and clock, flags, variables, quests, the
    /// party and the bag counted in their headings, searched, changed, and kept as the setup.
    #[test]
    fn the_state_panel_shows_and_changes_what_the_game_holds() {
        struct S {
            panel: StatePanel,
            world: WorldState,
            setup: String,
            asks: Vec<PlayAsk>,
        }
        let mut world = WorldState { place: rustpg_engine::state::Place { map: "village".into(), ..Default::default() }, ..Default::default() };
        world.story.flags.insert("met_elder".into());
        world.story.vars.insert("gold_found".into(), 3);
        world.story.quests.insert("lost_ring".into(), rustpg_engine::quest::QuestProgress { stage: 1, ..Default::default() });
        world.hero.inventory.add("potion", 2);
        let state = S { panel: StatePanel::default(), world, setup: String::new(), asks: Vec::new() };
        let mut h = Harness::builder().with_size(egui::vec2(360.0, 700.0)).build_ui_state(|ui, s: &mut S| s.panel.show(ui, &mut s.world, &s.setup, &mut s.asks), state);
        h.run();
        for name in ["On village", "Flags (1)", "Variables (1)", "Quests (1)", "Party (0)", "Bag (1)", "met_elder", "lost_ring", "The hero is alone.", "Keep as the test setup"] {
            assert!(h.query_all_by_label(name).next().is_some(), "the panel shows {name}");
        }
        // Without a test setup there is nothing to forget.
        assert!(h.query_by_label("Forget it").is_none());
        // A flag set by name, an item given.
        let typed = |h: &mut Harness<'_, S>, field: &str, text: &str| {
            let f = h.get_by_label(field);
            f.focus();
            f.type_text(text);
            h.run();
        };
        typed(&mut h, "A flag to set", "gate_open");
        h.get_by_label("Set").click();
        h.run();
        typed(&mut h, "An item to give", "apple");
        h.get_by_label("Give").click();
        h.run();
        assert!(h.state().world.story.flags.contains("gate_open"));
        assert_eq!(h.state().world.hero.inventory.count("apple"), 1);
        assert!(h.query_by_label("Flags (2)").is_some() && h.query_by_label("Bag (2)").is_some());
        // A flag unticked is cleared.
        h.get_by_label("met_elder").click();
        h.run();
        assert!(!h.state().world.story.flags.contains("met_elder"));
        // The search keeps to what has the words.
        typed(&mut h, "Search the state", "gate");
        assert!(h.query_by_label("gate_open").is_some() && h.query_by_label("lost_ring").is_none());
        // Kept as the test setup: what the game holds now.
        h.get_by_label("Keep as the test setup").click();
        h.run();
        assert_eq!(said(&h.state().asks), ["keep flags=gate_open items=[(\"apple\", 1), (\"potion\", 2)] vars=[(\"gold_found\", 3)]"]);
        // With a setup, it can be forgotten.
        h.state_mut().setup = "level 3".into();
        h.run();
        h.get_by_label("Forget it").click();
        h.run();
        assert_eq!(said(&h.state().asks).last().map(String::as_str), Some("forget the setup"));
    }

    /// With Console, Script errors and Messages all open nothing of one stands on another, however narrow their columns: the
    /// console's hint wraps in its own, its line and *Run* end with it.
    #[test]
    fn the_panels_under_the_game_keep_to_their_columns() {
        for width in [1500.0, 1200.0, 900.0] {
            let mut h = Harness::builder().with_size(egui::vec2(width, 170.0)).build_ui_state(
                |ui, s: &mut (crate::playmessages::Messages, Vec<PlayAsk>)| {
                    side_by_side(ui, &[0, 1, 2], &mut |ui, which| match which {
                        0 => {
                            console_head(ui);
                            console_line(ui, &mut String::new());
                        }
                        1 => errors_panel(ui, &[], &mut s.1),
                        _ => {
                            s.0.show(ui, &[], &mut s.1);
                        }
                    })
                },
                (Default::default(), Vec::new()),
            );
            h.run();
            let rects = |text: &str| h.query_all_by_label_contains(text).map(|n| n.rect()).collect::<Vec<_>>();
            let all: Vec<(&str, egui::Rect)> = ["Console", "help lists what it takes", "A line for the console", "Run", "Script errors (0)", "None. What goes wrong", "Messages (0)", "Kind", "Clear", "From the own window", "None. What the game finds"]
                .into_iter()
                .map(|t| (t, rects(t).into_iter().reduce(|a, b| a.union(b)).unwrap_or_else(|| panic!("{t} at {width}"))))
                .collect();
            // Each thing in its third of the width.
            for (k, columns) in [&all[..4], &all[4..6], &all[6..]].into_iter().enumerate() {
                let third = width / 3.0;
                for (text, r) in columns {
                    assert!(r.min.x >= third * k as f32 - 1.0 && r.max.x <= third * (k + 1) as f32 + 1.0, "{text} at {width}: {r:?}, column {k}");
                }
            }
        }
    }

    /// The Play tab's `status` and its console tell the game's sizes, not the editor window's:
    /// `interface=` is the game's screen in the interface's points, and the console's `status`
    /// says the same. (Read with the window's screen current, it said `auto:0.50:32x32`.) Needs a
    /// graphics adapter: skipped without one, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn the_status_tells_the_games_own_screen() {
        // (The editor's own screen: another size than the game's 1280 x 720.)
        if let Err(e) = gfx::init_headless(320, 200) {
            assert!(!crate::golden::gpu_required(), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap().flatten() {
                let (p, name) = (e.path(), e.file_name());
                if name == "saves" {
                    continue;
                } else if p.is_dir() {
                    copy(&p, &to.join(&name));
                } else {
                    std::fs::copy(&p, to.join(&name)).unwrap();
                }
            }
        }
        let dir = rustpg_engine::paths::test_scratch("play-status");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut play = PlayView::open(&dir, StartOptions { title: false, map: Some("house".into()), dev: true, ..Default::default() }).expect("the example plays");
        // `interface=auto|chosen:SCALE:WxH`: W x H points of SCALE are the game's screen.
        let interface = |s: &str| -> (f32, f32, f32) {
            let v = s.split(' ').find_map(|f| f.strip_prefix("interface=")).expect("interface=");
            let mut parts = v.split(':').skip(1);
            let scale: f32 = parts.next().unwrap().parse().unwrap();
            let (w, h) = parts.next().unwrap().split_once('x').unwrap();
            (scale, w.parse().unwrap(), h.parse().unwrap())
        };
        let status = play.status();
        let (scale, w, h) = interface(&status);
        assert!((w * scale - 1280.0).abs() <= 1.0 && (h * scale - 720.0).abs() <= 1.0, "the game's 1280 x 720: {status}");
        play.run_line("status");
        let said = play.console_tail(1).join(" ");
        assert_eq!(interface(&said), (scale, w, h), "the console's status: {said}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
