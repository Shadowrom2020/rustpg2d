//! The title screen as the game draws it, at the top of the *Title & menus* page: a small game
//! of its own on its title screen, drawn into a picture of its own, made again from the
//! project's settings (unsaved ones too) half a second after the last change. It plays no
//! sound and takes no keys; the pointer's hover reaches it, so the menu's highlight shows.
//!
//! Its look (skin, fonts, language), keys and dice are its own (the engine's `runtime::look`): the
//! game in the Play tab may run beside it.

use std::time::Instant;

use eframe::egui;
use gfx::input::Input;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

/// How long the settings must stay as they are before the preview is made again.
pub const SETTLE: f64 = 0.5;

/// The size the title screen is drawn at (a common window): shown smaller, as a picture of it.
const SIZE: (u32, u32) = (1280, 720);

/// What a change of the settings needs the preview made again for, as a text to compare: all of
/// them but what the title screen reads while it is drawn (its logo, rows, alignment, panel,
/// darkening, the game's name and credits, the pause menu). Those are handed to the running
/// preview at once; the background (a map is entered), the skin, the fonts and the rest are
/// read when a game is made.
pub fn heavy_key(config: &rustpg_engine::project::ProjectConfig) -> String {
    let mut c = config.clone();
    c.title = rustpg_engine::menus::TitleScreen { background: c.title.background.clone(), music: c.title.music.clone(), ..Default::default() };
    c.menu = Default::default();
    c.name.clear();
    c.credits.clear();
    serde_json::to_string(&c).unwrap_or_default()
}

/// When the preview is made again: what it was made from, what the page holds now, and since
/// when it holds that.
#[derive(Default)]
pub struct Debounce {
    /// What the settings were the last time they were looked at.
    seen: String,
    /// What the preview was made from (empty: none made yet).
    built: String,
    /// When `seen` last changed (seconds of the window's clock).
    since: f64,
}

impl Debounce {
    /// The settings are `key` at `now`: true when the preview is to be made now. The first one
    /// is made at once; after a change, once nothing changed for [`SETTLE`] seconds.
    pub fn due(&mut self, key: &str, now: f64) -> bool {
        if key != self.seen {
            self.seen = key.to_string();
            self.since = now;
        }
        let due = self.built.is_empty() || (self.seen != self.built && now - self.since >= SETTLE);
        if due {
            self.built = self.seen.clone();
        }
        due
    }

    /// A change waits to be shown.
    pub fn waiting(&self) -> bool {
        self.seen != self.built
    }
}

#[derive(Default)]
pub struct TitlePreview {
    game: Option<Game>,
    screen: Option<gfx::Screen>,
    input: Option<Input>,
    texture: Option<crate::thumbs::Registered>,
    debounce: Debounce,
    /// The settings the running preview was made from or last handed.
    handed: Option<rustpg_engine::project::ProjectConfig>,
    /// The project it was made for.
    root: std::path::PathBuf,
    /// How often it was made, and how long the last one took (milliseconds); how often a change
    /// was handed to the running one.
    pub rebuilt: u32,
    pub live: u32,
    pub last_ms: f64,
    error: Option<String>,
    /// The window and its frame it was last drawn in (the page in view), and the size it was drawn at (points).
    drawn: Option<(egui::ViewportId, u64)>,
    shown: (f32, f32),
}

impl TitlePreview {
    /// `shown|hidden|waiting WxH rebuilt=N live=L ms=M` for the script.
    pub fn status(&self, ctx: &egui::Context) -> String {
        // (Counted in frames: a slow window's may be seconds apart. Passed on by one or two: this frame's, before or after
        // the page is drawn, or a second pass of it.)
        let in_view = self.drawn.is_some_and(|(window, at)| ctx.cumulative_pass_nr_for(window).checked_sub(at).is_some_and(|n| n <= 2));
        let state = if !in_view {
            "hidden"
        } else if self.debounce.waiting() || self.game.is_none() {
            "waiting"
        } else {
            "shown"
        };
        let error = self.error.as_ref().map_or(String::new(), |e| format!(" error={e}"));
        format!("{state} {:.0}x{:.0} rebuilt={} live={} ms={:.0}{error}", self.shown.0, self.shown.1, self.rebuilt, self.live, self.last_ms)
    }

    /// The preview with a line under it.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &editor_core::Workspace, rs: Option<&eframe::egui_wgpu::RenderState>) {
        self.drawn = Some((ui.ctx().viewport_id(), ui.ctx().cumulative_pass_nr()));
        let width = ui.available_width().clamp(200.0, 640.0);
        let size = egui::vec2(width, width * SIZE.1 as f32 / SIZE.0 as f32);
        self.shown = (size.x, size.y);
        ui.label(egui::RichText::new("The title screen").strong());
        if self.root != ws.project.root {
            *self = TitlePreview { root: ws.project.root.clone(), ..Default::default() };
            self.drawn = Some((ui.ctx().viewport_id(), ui.ctx().cumulative_pass_nr()));
            self.shown = (size.x, size.y);
        }
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The title screen's preview"));
        let Some(rs) = rs else {
            // (No graphics device: a test.)
            ui.painter().rect_filled(rect, 4.0, egui::Color32::from_gray(27));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No preview without a graphics device", egui::FontId::proportional(14.0), egui::Color32::GRAY);
            return;
        };
        let now = ui.input(|i| i.time);
        if self.debounce.due(&heavy_key(&ws.project.config), now) {
            self.rebuild(ws);
        } else if let Some(game) = self.game.as_mut().filter(|_| self.handed.as_ref() != Some(&ws.project.config) && !self.debounce.waiting()) {
            // (What the title reads as it draws: at once, without a new game; with what the
            // plugins add to the menus, as the game does when it is made.)
            let mut p = Project { root: ws.project.root.clone(), config: ws.project.config.clone(), db: Default::default() };
            rustpg_engine::plugins::apply(&mut p);
            game.project.config = p.config;
            self.handed = Some(ws.project.config.clone());
            self.live += 1;
        }
        if self.debounce.waiting() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(SETTLE / 2.0));
        }
        let (Some(game), Some(screen), Some(input)) = (self.game.as_mut(), self.screen.as_mut(), self.input.as_mut()) else {
            ui.painter().rect_filled(rect, 4.0, egui::Color32::from_gray(27));
            if let Some(e) = &self.error {
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "The title screen can't be shown", egui::FontId::proportional(14.0), egui::Color32::GRAY);
                ui.colored_label(ui.visuals().error_fg_color, e.as_str());
            }
            return;
        };
        // Only the pointer's place reaches the game (its menu lights up the row under it).
        let at = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p)).map(|p| (p - rect.min) / rect.size() * egui::vec2(SIZE.0 as f32, SIZE.1 as f32));
        let (x, y) = at.map_or((-1000.0, -1000.0), |p| (p.x, p.y));
        input.mouse_move(x, y);
        gfx::with_screen(screen, input, || game.frame());
        input.end_frame();
        let view = screen.texture().view();
        let id = self.texture.get_or_insert_with(|| crate::thumbs::Registered::new(rs, view, eframe::wgpu::FilterMode::Linear)).id;
        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_gray(27));
        ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        ui.ctx().request_repaint();
        ui.weak(format!(
            "As the game draws it at {}x{}. The logo, the rows and their place follow at once; another background, skin or font makes it again half a second later (the last time in {:.0} ms). No sound; the pointer lights up the rows.",
            SIZE.0, SIZE.1, self.last_ms
        ));
        ui.add_space(6.0);
    }

    /// A new game on the title screen from the workspace's settings and definitions as they are
    /// now (saved or not; maps are read from their files).
    fn rebuild(&mut self, ws: &editor_core::Workspace) {
        let project = Project { root: ws.project.root.clone(), config: ws.project.config.clone(), db: ws.project.db.clone() };
        self.handed = Some(ws.project.config.clone());
        let screen = self.screen.get_or_insert_with(|| gfx::Screen::new(SIZE.0, SIZE.1, 1.0));
        let input = self.input.get_or_insert_with(Input::new);
        let t = Instant::now();
        // (The old one goes first: its textures aren't held twice.)
        self.game = None;
        let made = gfx::with_screen(screen, input, || Game::new(project, StartOptions { title: true, silent: true, ..Default::default() }));
        self.last_ms = t.elapsed().as_secs_f64() * 1000.0;
        self.rebuilt += 1;
        match made {
            Ok(g) => {
                self.game = Some(g);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
        println!("[titlepreview] made in {:.0} ms", self.last_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In view while its page is drawn, however long a frame takes; hidden once other frames went by without it.
    #[test]
    fn it_is_in_view_by_frames_not_by_the_clock() {
        let dir = std::env::temp_dir().join(format!("rustpg_titlepreview_{}", std::process::id()));
        editor_core::files::create_project(&dir).unwrap();
        let ws = editor_core::Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 600.0)).build_ui_state(
            |ui, (page, preview): &mut (bool, TitlePreview)| {
                if *page {
                    preview.show(ui, &ws, None);
                }
            },
            (true, TitlePreview::default()),
        );
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(700));
        let said = h.state().1.status(&h.ctx);
        assert!(said.starts_with("waiting 640x360"), "in view, without a device to draw it: {said}");
        h.state_mut().0 = false;
        h.run_steps(4);
        assert!(h.state().1.status(&h.ctx).starts_with("hidden"));
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_preview_is_made_at_once_then_half_a_second_after_the_last_change() {
        let mut d = Debounce::default();
        // The first look: made at once, nothing waits.
        assert!(d.due("a", 0.0));
        assert!(!d.waiting());
        assert!(!d.due("a", 0.1));
        // A change: it waits while the settings keep changing, then is made once.
        assert!(!d.due("b", 1.0));
        assert!(d.waiting());
        assert!(!d.due("b", 1.3));
        assert!(!d.due("c", 1.4), "a change starts the wait again");
        assert!(!d.due("c", 1.8));
        assert!(d.due("c", 1.95));
        assert!(!d.waiting());
        assert!(!d.due("c", 3.0));
        // Changed and back before it settled: nothing to make again.
        assert!(!d.due("d", 4.0));
        assert!(!d.due("c", 4.1));
        assert!(!d.waiting());
        assert!(!d.due("c", 5.0));
    }

    #[test]
    fn what_the_title_reads_as_it_draws_needs_no_new_game() {
        use rustpg_engine::menus::{MenuAlign, TitleBackground, TitleLogo};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let config = rustpg_engine::project::Project::load(&dir).unwrap().config;
        let key = heavy_key(&config);
        // The logo, the rows' place, the darkening, the name: handed over as they are.
        let mut c = config.clone();
        c.title.align = MenuAlign::Left;
        c.title.logo = Some(TitleLogo { x: 0.2, ..TitleLogo::new("logo") });
        c.title.dim = Some(0.1);
        c.title.panel = false;
        c.name = "Another".into();
        c.credits = "Me".into();
        assert_eq!(heavy_key(&c), key);
        // Another background, another skin, another start hour: a new game.
        let mut c = config.clone();
        c.title.background = TitleBackground::Picture { texture: "art".into() };
        assert_ne!(heavy_key(&c), key);
        let mut c = config.clone();
        c.skin = "other".into();
        assert_ne!(heavy_key(&c), key);
        let mut c = config;
        c.start_hour += 1.0;
        assert_ne!(heavy_key(&c), key);
    }
}
