//! The editor's own settings as a page (*Edit › Preferences…*, script `tab prefs`): the theme,
//! the size of everything, the shortcuts of every command (`keys.rs`); links to the pages that
//! hold the editor's other settings (the agent server, the Meshy account, pack sources). Kept in
//! the editor's settings (`editor.ron`), applied when the editor starts.

use eframe::egui;

/// The light, dark or the system's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
    System,
}

impl Theme {
    pub fn word(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::System => "system",
        }
    }

    pub fn named(word: &str) -> Option<Theme> {
        [Theme::Dark, Theme::Light, Theme::System].into_iter().find(|t| t.word() == word)
    }

    fn preference(self) -> egui::ThemePreference {
        match self {
            Theme::Dark => egui::ThemePreference::Dark,
            Theme::Light => egui::ThemePreference::Light,
            Theme::System => egui::ThemePreference::System,
        }
    }
}

thread_local! {
    /// The theme in use is dark (as the last frame had it).
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Whether the editor is dark now: for colours chosen where no `Ui` is at hand (a script's
/// highlighting).
pub fn dark() -> bool {
    DARK.get()
}

/// The colour of good news ("Listening", "Exported"), readable on the theme's background.
pub fn ok_color(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        egui::Color32::from_rgb(140, 220, 140)
    } else {
        egui::Color32::from_rgb(20, 120, 40)
    }
}

/// The editor's changes to egui's own looks, in both themes (once, when the editor starts).
/// - Scroll bars are drawn in the widgets' colours, not the text's: in the light theme egui's
///   floating bar turns solid black under the pointer (the walkthrough's "thick black bar").
/// - In the light theme, what can be clicked or typed into has an edge: a checkbox's box, a
///   text field and a button are a light grey on a white panel otherwise, nearly invisible.
pub fn looks(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| s.spacing.scroll.foreground_color = false);
    ctx.style_mut_of(egui::Theme::Light, |s| {
        let w = &mut s.visuals.widgets;
        w.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(160));
        w.inactive.bg_fill = egui::Color32::from_gray(222);
    });
}

/// The sizes Ctrl+Plus and Ctrl+Minus step through.
const SCALES: &[f32] = &[0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// What the page asks of the window.
pub enum Want {
    /// The dock as it is when the editor starts (the documents stay open).
    ResetLayout,
    /// Another page: the AI agents, Generate art, the Library.
    Open(crate::shell::Tab),
}

pub struct Prefs {
    pub theme: Theme,
    /// How large everything is drawn (1 = as egui draws it).
    pub scale: f32,
    /// The settings are the editor's file's: changes are written there (the window's; a test's
    /// page writes nothing).
    pub kept: bool,
    /// What was given to egui last.
    applied: Option<(Theme, f32)>,
    /// Every command's shortcut, on the page.
    pub sheet: crate::keys::KeySheet,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { theme: Theme::System, scale: 1.0, kept: false, applied: None, sheet: Default::default() }
    }
}

impl Prefs {
    /// As the editor's settings have them (the window's: changes are written back).
    pub fn restored() -> Prefs {
        let s = editor_core::files::load_settings();
        Prefs { theme: Theme::named(&s.theme).unwrap_or(Theme::System), scale: clamp(s.ui_scale), kept: true, sheet: crate::keys::KeySheet::of(crate::keys::Keymap::of(&s.shortcuts)), ..Default::default() }
    }

    /// Writes them into the editor's settings (only the window's).
    fn save(&self) {
        if !self.kept {
            return;
        }
        let mut s = editor_core::files::load_settings();
        s.theme = self.theme.word().to_string();
        s.ui_scale = self.scale;
        s.shortcuts = self.sheet.keys.changed().clone();
        editor_core::files::save_settings(&s);
    }

    /// Gives egui the theme and the size, when they changed (each frame). egui's own Ctrl+Plus
    /// / Ctrl+Minus are off: the editor's shortcuts do it and keep it.
    pub fn apply(&mut self, ctx: &egui::Context) {
        // (As the system has it may change while the editor runs.)
        DARK.set(ctx.global_style().visuals.dark_mode);
        if self.applied == Some((self.theme, self.scale)) {
            return;
        }
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        if self.applied.is_none() {
            looks(ctx);
        }
        ctx.set_theme(self.theme.preference());
        ctx.set_zoom_factor(self.scale);
        self.applied = Some((self.theme, self.scale));
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.save();
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = clamp(scale);
        self.save();
    }

    /// One size larger (`+1`), smaller (`-1`), or as egui draws it (`0`).
    pub fn zoom(&mut self, step: i32) {
        let k = SCALES.iter().position(|s| *s >= self.scale - 0.001).unwrap_or(SCALES.len() - 1);
        let to = match step {
            0 => 1.0,
            s if s > 0 => SCALES[(k + 1).min(SCALES.len() - 1)],
            _ => SCALES[k.saturating_sub(1)],
        };
        self.set_scale(to);
    }

    /// `theme=dark scale=125% keys=N` (N: shortcuts that aren't their default) for scripts.
    pub fn status(&self) -> String {
        format!("theme={} scale={:.0}% keys={}", self.theme.word(), self.scale * 100.0, self.sheet.keys.changed().len())
    }

    /// The shortcut of a command now, as text ("" = none).
    pub fn key(&self, id: &str) -> String {
        self.sheet.keys.text(id)
    }

    /// `keys …` (`KeySheet::word`), kept.
    pub fn keys_word(&mut self, args: &[String]) -> String {
        let said = self.sheet.word(args);
        if std::mem::take(&mut self.sheet.changed) {
            self.save();
        }
        said
    }

    /// `prefs theme dark|light|system`, `prefs scale N` (a percentage, or a factor up to 3).
    pub fn word(&mut self, args: &[String]) -> String {
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        match arg(0) {
            "" => {}
            "theme" => match Theme::named(arg(1)) {
                Some(t) => self.set_theme(t),
                None => return format!("prefs theme {}: dark, light or system", arg(1)),
            },
            "scale" => match arg(1).trim_end_matches('%').parse::<f32>() {
                Ok(n) => self.set_scale(if n > 3.0 { n / 100.0 } else { n }),
                Err(_) => return format!("prefs scale {}: a percentage (75 to 200)", arg(1)),
            },
            other => return format!("prefs {other}: theme dark|light|system, scale N"),
        }
        self.status()
    }

    /// The page.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Want> {
        let mut want = None;
        ui.heading("Preferences");
        ui.weak("The editor's own settings, the same for every project. They are kept on this computer.");
        ui.add_space(8.0);

        ui.strong("Look");
        egui::Grid::new("prefs look").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            ui.label("Theme");
            ui.horizontal(|ui| {
                for (t, label, hover) in [(Theme::Light, "Light", "Dark text on a light background"), (Theme::Dark, "Dark", "Light text on a dark background"), (Theme::System, "As the system", "Light or dark as the computer is set")] {
                    if ui.radio(self.theme == t, label).on_hover_text(hover).clicked() && self.theme != t {
                        self.set_theme(t);
                    }
                }
            });
            ui.end_row();
            ui.label("Size of everything");
            ui.horizontal(|ui| {
                let mut percent = (self.scale * 100.0).round();
                let r = ui.add(egui::Slider::new(&mut percent, 75.0..=200.0).step_by(5.0).suffix(" %"));
                // (Taken when the slider is let go: everything changes size under the pointer otherwise.)
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    self.set_scale(percent / 100.0);
                }
                if ui.button("Back to 100 %").on_hover_text(format!("100 %, as it was made ({})", self.key("view.zoom_reset"))).clicked() {
                    self.set_scale(1.0);
                }
            });
            ui.end_row();
        });
        let (bigger, smaller) = (self.key("view.zoom_in"), self.key("view.zoom_out"));
        if !bigger.is_empty() && !smaller.is_empty() {
            ui.weak(format!("{bigger} and {smaller} make everything larger or smaller anywhere in the editor."));
        }
        ui.add_space(10.0);

        ui.strong("Layout");
        ui.horizontal(|ui| {
            ui.label("Where the panels are and how large they are is kept when you move them.");
            if ui.button("Reset layout").on_hover_text("The Project browser, the documents and the Problems and History panel as they were at first (the open documents stay)").clicked() {
                want = Some(Want::ResetLayout);
            }
        });
        ui.add_space(10.0);

        ui.strong("Elsewhere");
        egui::Grid::new("prefs elsewhere").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
            for (what, page, tab) in [
                ("The agent server's port, and whether it starts with the editor", "AI agents", crate::shell::Tab::Agents),
                ("The Meshy account and what generated art may cost", "Generate art", crate::shell::Tab::Art),
                ("Where packs come from", "Library", crate::shell::Tab::Library),
            ] {
                ui.label(what);
                if ui.link(page).clicked() {
                    want = Some(Want::Open(tab));
                }
                ui.end_row();
            }
        });
        ui.add_space(10.0);
        self.sheet.show(ui);
        if std::mem::take(&mut self.sheet.changed) {
            self.save();
        }
        want
    }
}

fn clamp(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        ((scale * 20.0).round() / 20.0).clamp(0.75, 2.0)
    } else {
        1.0
    }
}
