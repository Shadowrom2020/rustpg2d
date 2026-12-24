//! Pause menu (Esc): resume, save to a named slot, load / delete saves, save and quit,
//! quit to the title screen; options (graphics, sound, text); and the title screen (main menu).


use gfx::prelude::*;

use super::input::{self, Act};
use super::{skin, ui::panel, Arrival, Fade, Game, FADE_TIME};
use crate::settings::{Settings, TextureDetail, ViewSize, INTERFACE_SIZES, TEXT_SIZES, TEXT_SPEEDS};
use super::text::{draw_text, measure_text};

const W: f32 = 520.0;
const ROW_H: f32 = 44.0;
const MAX_ROWS: usize = 12;
const MAX_NAME: usize = 32;
/// The Credits page's line height.
const CREDITS_LINE: f32 = 24.0;

#[derive(Clone, Debug, PartialEq)]
enum Page {
    /// Title screen (main menu at game start).
    Title,
    Main,
    Save,
    Load,
    /// Typing the name of a new save.
    Name,
    ConfirmOverwrite(String),
    ConfirmDelete(String),
    /// Quit to the title screen without saving?
    ConfirmQuit,
    /// The window's close button was clicked: save before exiting? Holds the page to go back
    /// to on Cancel (None = back to the game).
    ConfirmClose(Option<Box<Page>>),
    /// Player options, in tabs ([`TABS`]: graphics, sound, gameplay, accessibility).
    Options,
    /// The keys of every action (Options › Gameplay › Controls).
    Controls,
    /// The player was defeated: continue from the last save, start over or quit.
    Defeated,
    /// The game's achievements, unlocked ones with their date (title and pause menus).
    Achievements,
    /// Forget every unlocked achievement?
    ConfirmResetAchievements,
    /// The project's credits text (`ProjectConfig::credits`).
    Credits,
}

/// An entry of the Options page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opt {
    Fullscreen,
    ViewSize,
    /// The windows' and the HUD's size (Auto = by the window's size).
    InterfaceSize,
    /// The sun's shadows (the world in three dimensions).
    Shadows,
    /// Smooth edges (the world in three dimensions).
    Smoothing,
    /// What stands at the water mirrored in it.
    Reflections,
    /// How much of the textures' detail goes to the graphics card (`render::detail`).
    TextureDetail,
    ShowFps,
    Master,
    Music,
    Effects,
    /// Environmental sounds (rain).
    Ambience,
    TextSpeed,
    /// Screen shake and the hurt flash.
    ScreenEffects,
    /// Damage numbers over hits.
    DamageNumbers,
    /// Quest markers over targets, at the screen's edge and on the map.
    QuestMarkers,
    /// The game's language (its own and its translations).
    Language,
    /// Opens the Controls page.
    Controls,
    /// The open tab's options back to their defaults.
    Reset,
    Back,
    TextSize,
    Captions,
    HighContrast,
    HoldRepeat,
    Reactions,
    HeroicInspiration,
}

/// The tabs of the Options page: name and rows (every tab ends with Reset and Back).
const TABS: [(&str, &[Opt]); 4] = [
    ("Graphics", &[Opt::Fullscreen, Opt::ViewSize, Opt::InterfaceSize, Opt::Shadows, Opt::Smoothing, Opt::Reflections, Opt::TextureDetail, Opt::ScreenEffects, Opt::ShowFps, Opt::Reset, Opt::Back]),
    ("Sound", &[Opt::Master, Opt::Music, Opt::Effects, Opt::Ambience, Opt::Reset, Opt::Back]),
    ("Gameplay", &[Opt::TextSpeed, Opt::DamageNumbers, Opt::QuestMarkers, Opt::Reactions, Opt::HeroicInspiration, Opt::Language, Opt::Controls, Opt::Reset, Opt::Back]),
    ("Accessibility", &[Opt::TextSize, Opt::Captions, Opt::HighContrast, Opt::HoldRepeat, Opt::Reset, Opt::Back]),
];

/// The rows of tab `k` ([`TABS`]).
fn tab_rows(k: usize) -> &'static [Opt] {
    TABS[k.min(TABS.len() - 1)].1
}
/// The tab strip's height on the Options page.
const TAB_H: f32 = 34.0;
/// The tab labels' font size.
const TAB_FONT: f32 = 20.0;

impl Opt {
    /// It opens a page or goes back (no value, no arrows).
    fn is_link(self) -> bool {
        matches!(self, Opt::Reset | Opt::Back | Opt::Controls)
    }

    /// Sets this option back to its value in `d` (the language stays: it has its own way back).
    fn reset(self, s: &mut Settings, d: &Settings) {
        match self {
            Opt::Fullscreen => s.fullscreen = d.fullscreen,
            Opt::ViewSize => s.view_size = d.view_size,
            Opt::InterfaceSize => s.interface_size = d.interface_size,
            Opt::Shadows => s.shadows = d.shadows,
            Opt::Smoothing => s.smoothing = d.smoothing,
            Opt::Reflections => s.reflections = d.reflections,
            Opt::TextureDetail => s.texture_detail = d.texture_detail,
            Opt::ShowFps => s.show_fps = d.show_fps,
            Opt::Master => s.master_volume = d.master_volume,
            Opt::Music => s.music_volume = d.music_volume,
            Opt::Effects => s.effects_volume = d.effects_volume,
            Opt::Ambience => s.ambience_volume = d.ambience_volume,
            Opt::TextSpeed => s.text_speed = d.text_speed,
            Opt::ScreenEffects => s.screen_effects = d.screen_effects,
            Opt::DamageNumbers => s.damage_numbers = d.damage_numbers,
            Opt::QuestMarkers => s.quest_markers = d.quest_markers,
            Opt::TextSize => s.text_size = d.text_size,
            Opt::Captions => s.captions = d.captions,
            Opt::HighContrast => s.high_contrast = d.high_contrast,
            Opt::HoldRepeat => s.hold_repeat = d.hold_repeat,
            Opt::Reactions => s.auto_reactions = d.auto_reactions,
            Opt::HeroicInspiration => s.keep_inspiration = d.keep_inspiration,
            Opt::Language | Opt::Controls | Opt::Reset | Opt::Back => {}
        }
    }
}

struct SaveInfo {
    slot: String,
    map: String,
    /// Seconds since the epoch when saved (file time for old saves).
    saved: u64,
    play_time: f64,
    /// The picture saved with it (`<slot>.png`; none for older saves).
    thumb: Option<Texture2D>,
}

/// Rows of the Save and Load pages: taller, with the thumbnail at the left.
const SAVE_ROW_H: f32 = 60.0;
const SAVE_ROWS: usize = 7;

pub(super) struct Menu {
    open: bool,
    page: Page,
    sel: usize,
    scroll: usize,
    saves: Vec<SaveInfo>,
    name: String,
    /// The name offered is still marked, as selected text: the first letter typed takes its place.
    name_marked: bool,
    message: Option<String>,
    pub quit: bool,
    /// Showing the title screen (instead of the pause menu).
    title: bool,
    /// Controls page: waiting for a key for this action.
    capture: Option<Act>,
    /// Controls page: waiting for a key for this plugin key (its id).
    capture_plugin: Option<String>,
    /// The open tab of the Options page (index into [`TABS`]).
    tab: usize,
    /// The Credits page: the first line shown.
    credits_scroll: usize,
}

impl Default for Menu {
    fn default() -> Self {
        Menu { open: false, page: Page::Main, sel: 0, scroll: 0, saves: Vec::new(), name: String::new(), message: None, quit: false, title: false, capture: None, capture_plugin: None, tab: 0, credits_scroll: 0, name_marked: false }
    }
}

/// What a row of the current page does.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    NewGame,
    /// Load the newest save.
    Continue,
    Exit,
    Resume,
    /// Photo mode (`photo.rs`).
    Photo,
    SaveMenu,
    LoadMenu,
    SaveQuit,
    Quit,
    NewSave,
    Slot(String),
    Yes,
    No,
    /// Save, then exit the program.
    SaveExit,
    /// Exit the program without saving.
    ExitNoSave,
    OptionsMenu,
    Opt(Opt),
    /// Defeat menu: load the newest save.
    LastSave,
    /// Defeat menu: a new game as the same hero.
    StartOver,
    /// Defeat menu: back to the title screen.
    ToTitle,
    /// Controls page: an action's keys (Enter adds one, Del clears them).
    Bind(Act),
    /// Controls page: a plugin's name over its keys (nothing to do on Enter).
    PluginName(String),
    /// Controls page: a plugin's key (its id: `plugin/name`; Enter sets it, Del clears it).
    PluginBind(String),
    /// Controls page: every action back to its default keys.
    ResetKeys,
    /// Controls page: back to the Options page.
    BackToOptions,
    /// Opens the Achievements page.
    AchievementsMenu,
    /// An achievement on the Achievements page (nothing to do on Enter).
    Achievement(String),
    ResetAchievements,
    /// Back to the previous page.
    Back,
    /// Opens the Credits page.
    CreditsMenu,
    /// A custom entry: runs this script function.
    Custom(String),
}

pub(super) fn now_secs() -> u64 {
    crate::sys::unix_now()
}

/// Slot names become file names: letters, digits, space, '-' and '_'.
fn sanitize(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(MAX_NAME).collect();
    s.trim().to_string()
}

pub(super) fn display_name(slot: &str) -> String {
    match slot {
        "quick" => "Quicksave".to_string(),
        super::AUTOSAVE => "Autosave".to_string(),
        _ => slot.to_string(),
    }
}

/// A runtime text in the current language (for values put into other texts: their templates
/// translate the rest, not the values).
fn ui(text: &str) -> String {
    crate::lang::tr_ui(text).into_owned()
}

fn ago(secs: u64) -> String {
    let d = now_secs().saturating_sub(secs);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86_399 => format!("{} h ago", d / 3600),
        _ => format!("{} days ago", d / 86_400),
    }
}

fn play_time(secs: f64) -> String {
    let s = secs as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

impl Game {
    /// Lists the save files (newest first).
    fn scan_saves(&mut self) {
        // (A save still being written is listed as it will be.)
        self.finish_writes();
        let dir = self.project.saves_dir();
        let mut out = Vec::new();
        for p in crate::sys::files_in(&dir).into_iter().flatten() {
            if p.extension().is_none_or(|x| x != "ron") {
                continue;
            }
            let Some(slot) = p.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            let file_time = crate::sys::modified_secs(&p);
            let world = match crate::sys::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| crate::state::WorldState::from_ron(&s).map_err(|e| format!("{e:#}"))) {
                Ok(w) => Some(w),
                Err(e) => {
                    crate::say!(Game, "save {} is unreadable: {e}", p.display());
                    None
                }
            };
            let (map, saved, play) = match &world {
                Some(w) => (w.place.map.clone(), if w.saved_at > 0 { w.saved_at } else { file_time }, w.clock.play_time),
                None => ("(unreadable)".into(), file_time, 0.0),
            };
            // A damaged picture just isn't shown (Texture2D::from_file_with_format would panic).
            let thumb = crate::sys::read(&p.with_extension("png"))
                .ok()
                .and_then(|b| Image::from_file_with_format(&b, Some(ImageFormat::Png)).ok())
                .map(|img| Texture2D::from_image(&img));
            if let Some(t) = &thumb {
                t.set_filter(FilterMode::Linear);
            }
            out.push(SaveInfo { slot, map, saved, play_time: play, thumb });
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.saved));
        self.menu.saves = out;
    }

    fn rows(&self) -> Vec<(Row, String, String)> {
        let save_rows = |m: &Menu| -> Vec<(Row, String, String)> {
            m.saves
                .iter()
                .map(|s| {
                    let detail = format!("{} · {} played · {}", self.map_title(&s.map), play_time(s.play_time), ui(&ago(s.saved)));
                    (Row::Slot(s.slot.clone()), ui(&display_name(&s.slot)), detail)
                })
                .collect()
        };
        // The Achievements row of the title and pause menus (games that have achievements).
        let (got, all) = (self.ach.progress.unlocked.keys().filter(|id| self.project.db.achievement(id).is_some()).count(), self.project.db.achievements.len());
        let achievements_row: Option<(Row, String, String)> = (all > 0).then(|| (Row::AchievementsMenu, "Achievements".into(), format!("{got} of {all} unlocked")));
        let latest_save = |m: &Menu| m.saves.first().map(|s| format!("{} · {} · {}", ui(&display_name(&s.slot)), self.map_title(&s.map), ui(&ago(s.saved))));
        match &self.menu.page {
            Page::Defeated => vec![
                (Row::LastSave, "Continue from last save".into(), latest_save(&self.menu).unwrap_or("no saved game yet".into())),
                (Row::StartOver, "Start over".into(), "A new game from the beginning, as the same hero".into()),
                (Row::ToTitle, "Quit to main menu".into(), String::new()),
            ],
            Page::Title | Page::Main => {
                let title = self.menu.page == Page::Title;
                let entries = if title { self.project.config.title.entries() } else { self.project.config.menu.entries() };
                let mut v = Vec::new();
                for e in entries {
                    if !e.fits(title) {
                        continue;
                    }
                    use crate::menus::MenuEntry as E;
                    let row = match e {
                        E::NewGame => (Row::NewGame, "New game".into(), String::new()),
                        E::Continue => (Row::Continue, "Continue".into(), latest_save(&self.menu).unwrap_or("no saved game yet".into())),
                        E::Load => (Row::LoadMenu, "Load game".into(), String::new()),
                        E::Options if title => (Row::OptionsMenu, "Options".into(), String::new()),
                        E::Options => (Row::OptionsMenu, "Options".into(), "Graphics, sound, gameplay, accessibility".into()),
                        E::Achievements => match achievements_row.clone() {
                            Some(r) => r,
                            None => continue,
                        },
                        E::Credits => (Row::CreditsMenu, "Credits".into(), String::new()),
                        E::Exit => (Row::Exit, "Exit".into(), String::new()),
                        E::Resume => (Row::Resume, "Resume".into(), String::new()),
                        E::Photo => (Row::Photo, "Photo mode".into(), "Move the camera freely and take pictures".into()),
                        E::Save => (Row::SaveMenu, "Save game".into(), String::new()),
                        E::SaveAndQuit => (Row::SaveQuit, "Save and quit".into(), format!("Saves to \"{}\" and returns to the main menu", display_name(&self.save_quit_slot()))),
                        E::QuitToTitle => (Row::Quit, "Quit".into(), "Back to the main menu without saving".into()),
                        // (Content, translated here: the runtime's lookup only knows its own texts.)
                        E::Custom { label, function, detail } => (Row::Custom(function), crate::lang::tr(&label).to_string(), crate::lang::tr(&detail).to_string()),
                    };
                    v.push(row);
                }
                v
            }
            Page::Credits => vec![(Row::Back, "Back".into(), String::new())],
            Page::Achievements => {
                let mut v: Vec<(Row, String, String)> = self
                    .project
                    .db
                    .achievements
                    .iter()
                    .map(|d| {
                        let when = self.ach.progress.unlocked.get(&d.id);
                        let (name, text) = match when {
                            None if d.hidden => ("???".to_string(), "A hidden achievement".to_string()),
                            _ => (d.name.clone(), d.description.clone()),
                        };
                        let detail = match when {
                            Some(t) => format!("{text} · unlocked {}", ui(&ago(*t))),
                            None => text,
                        };
                        (Row::Achievement(d.id.clone()), name, detail)
                    })
                    .collect();
                v.push((Row::ResetAchievements, "Reset achievements".into(), "Forget every unlocked achievement".into()));
                v.push((Row::Back, "Back".into(), String::new()));
                v
            }
            Page::ConfirmResetAchievements => vec![
                (Row::Yes, "Reset".into(), "Every achievement is locked again".into()),
                (Row::No, "Cancel".into(), String::new()),
            ],
            Page::Save => {
                let mut v = vec![(Row::NewSave, "+ New save...".into(), String::new())];
                // The quick save (F5) and the autosave have their own keys / moments.
                v.extend(save_rows(&self.menu).into_iter().filter(|r| r.0 != Row::Slot("quick".into()) && r.0 != Row::Slot(super::AUTOSAVE.into())));
                v
            }
            Page::Load => save_rows(&self.menu),
            Page::Name => vec![],
            Page::ConfirmQuit => vec![
                (Row::Yes, "Quit".into(), "Progress since the last save is lost".into()),
                (Row::No, "Cancel".into(), String::new()),
            ],
            Page::ConfirmClose(_) => vec![
                (
                    Row::SaveExit,
                    "Save and exit".into(),
                    if self.events.runner.busy() {
                        "Not possible during an event: Cancel, finish it, then close again".into()
                    } else {
                        format!("Saves to \"{}\", then closes the game", display_name(&self.save_quit_slot()))
                    },
                ),
                (Row::ExitNoSave, "Exit without saving".into(), "Progress since the last save is lost".into()),
                (Row::No, "Cancel".into(), "Back to the game".into()),
            ],
            Page::Options => tab_rows(self.menu.tab).iter().map(|o| (Row::Opt(*o), Self::opt_label(*o).into(), self.opt_value(*o))).collect(),
            Page::Controls => {
                let mut v: Vec<(Row, String, String)> = Act::ALL
                    .into_iter()
                    .filter(|a| a.rebindable())
                    .map(|a| {
                        let mut keys: Vec<String> = input::keys_of(a).into_iter().map(input::key_label).collect();
                        // *Previous tab* without a key of its own is Shift+Tab (where Tab is *Next tab*).
                        if keys.is_empty() && a == Act::PrevTab && input::shift_tab_is_previous() {
                            keys.push(format!("{}+{}", ui("Shift"), ui("Tab")));
                        }
                        (Row::Bind(a), a.label().into(), if keys.is_empty() { "-".into() } else { keys.join(", ") })
                    })
                    .collect();
                // The plugins' keys under each plugin's name.
                let mut plugin = None;
                for k in input::plugin_keys() {
                    if plugin.as_ref() != Some(&k.plugin) {
                        plugin = Some(k.plugin.clone());
                        v.push((Row::PluginName(k.plugin.clone()), plugin_text(&k.plugin_name), String::new()));
                    }
                    let id = k.id();
                    let key = input::plugin_chord(&id).map_or("-".to_string(), |c| c.label());
                    v.push((Row::PluginBind(id), plugin_text(k.def.shown_label()), key));
                }
                v.push((Row::ResetKeys, "Reset to defaults".into(), String::new()));
                v.push((Row::BackToOptions, "Back".into(), String::new()));
                v
            }
            Page::ConfirmOverwrite(_) | Page::ConfirmDelete(_) => {
                vec![(Row::Yes, "Yes".into(), String::new()), (Row::No, "No".into(), String::new())]
            }
        }
    }

    fn title(&self) -> String {
        match &self.menu.page {
            Page::Title => String::new(),
            Page::Main => "Paused".into(),
            Page::Save => "Save game".into(),
            Page::Load => "Load game".into(),
            Page::Name => "Name your save".into(),
            Page::ConfirmOverwrite(s) => format!("Overwrite \"{}\"?", display_name(s)),
            Page::ConfirmDelete(s) => format!("Delete \"{}\"?", display_name(s)),
            Page::ConfirmQuit => "Quit without saving?".into(),
            Page::ConfirmClose(_) => "Exit the game?".into(),
            Page::Options => "Options".into(),
            Page::Controls => "Controls".into(),
            Page::Defeated => "You were defeated".into(),
            Page::Achievements => {
                let got = self.ach.progress.unlocked.keys().filter(|id| self.project.db.achievement(id).is_some()).count();
                format!("Achievements {got}/{}", self.project.db.achievements.len())
            }
            Page::ConfirmResetAchievements => "Reset achievements?".into(),
            Page::Credits => "Credits".into(),
        }
    }

    /// The Save and Load pages list saves with their thumbnails.
    fn save_page(&self) -> bool {
        matches!(self.menu.page, Page::Save | Page::Load | Page::Achievements)
    }

    /// Selects `row` on the current page (back from a sub-page onto the row that opened it).
    fn select(&mut self, row: &Row) {
        let rows = self.rows();
        if let Some(k) = rows.iter().position(|r| &r.0 == row) {
            self.menu.sel = k;
            let max = self.max_rows();
            super::ui::clamp_list(&mut self.menu.sel, &mut self.menu.scroll, rows.len(), max);
        }
    }

    fn row_h(&self) -> f32 {
        if self.save_page() {
            SAVE_ROW_H
        } else {
            ROW_H
        }
    }

    /// How many rows the page shows at once (more scroll).
    fn max_rows(&self) -> usize {
        // (Fewer in a low window: the panel, its heading and hint stay on screen.)
        let fit = ((screen_height() - 190.0) / self.row_h()).floor().max(3.0) as usize;
        if self.save_page() {
            SAVE_ROWS.min(fit)
        } else {
            MAX_ROWS.min(fit)
        }
    }

    /// How far the open page's list of `rows` rows is scrolled, "4-9 of 17"; None when all of it shows.
    pub(super) fn menu_counter(&self, rows: usize) -> Option<String> {
        let said = |first: usize, last: usize, n: usize| Some(crate::lang::tr_ui("{}-{} of {}").replacen("{}", &first.to_string(), 1).replacen("{}", &last.to_string(), 1).replacen("{}", &n.to_string(), 1));
        if self.menu.page == Page::Credits && self.credits_lines().len() > self.credits_shown() {
            let n = self.credits_lines().len();
            return said(self.menu.credits_scroll + 1, (self.menu.credits_scroll + self.credits_shown()).min(n), n);
        }
        if rows <= self.max_rows() {
            return None;
        }
        // (The achievements and the saves alone are counted, not the buttons of their page: under the ones, the new save
        // above the others.)
        let above = (self.menu.page == Page::Save) as usize;
        let n = if self.menu.page == Page::Achievements { self.project.db.achievements.len() } else { rows - above };
        said((self.menu.scroll + 1).saturating_sub(above).max(1), (self.menu.scroll + self.max_rows() - above).min(n), n)
    }

    /// The scrolled list's counter as the open page shows it, "" without one (tests).
    pub fn menu_counted(&self) -> String {
        let _in = self.put_in_place();
        self.menu_counter(self.rows().len()).unwrap_or_default()
    }

    /// Panel rect and the screen rects of the visible rows.
    fn menu_layout(&self, n: usize) -> (Rect, Vec<Rect>) {
        let (sw, sh) = (screen_width(), screen_height());
        let (row_h, max_rows) = (self.row_h(), self.max_rows());
        // Options: as tall as the longest tab, so the panel keeps its size when the tab changes.
        let n_shown = if self.menu.page == Page::Options { (0..TABS.len()).map(|k| tab_rows(k).len()).max().unwrap_or(n) } else { n };
        let rows = n_shown.clamp(1, max_rows) as f32;
        // The title page has no heading (the game name is drawn above the panel); the Options
        // page has its tabs under it.
        let head = match self.menu.page {
            Page::Title => 20.0,
            Page::Options => 64.0 + TAB_H + 10.0,
            Page::Credits => 64.0 + self.credits_shown() as f32 * CREDITS_LINE + 16.0,
            _ => 64.0,
        };
        let h = head + 6.0 + rows * row_h + 50.0 + if self.menu.page == Page::Name { 60.0 } else { 0.0 };
        let align = if self.menu.title { self.project.config.title.align } else { self.project.config.menu.align };
        let edge = (sw * 0.06).max(16.0);
        let x = match align {
            crate::menus::MenuAlign::Left => edge,
            crate::menus::MenuAlign::Center => (sw - W) / 2.0,
            crate::menus::MenuAlign::Right => sw - W - edge,
        };
        let p = Rect::new(x.round(), ((sh - h) / 2.0).round() + if self.menu.title { 40.0 } else { 0.0 }, W, h);
        let top = p.y + head + if self.menu.page == Page::Name { 60.0 } else { 0.0 };
        let rects = (0..n.min(max_rows)).map(|k| Rect::new(p.x + 16.0, top + k as f32 * row_h, W - 32.0, row_h - 4.0)).collect();
        (p, rects)
    }

    /// The credits text in lines that fit the panel.
    fn credits_lines(&self) -> Vec<String> {
        let mut text = crate::lang::tr(&self.project.config.credits).to_string();
        // A game with SRD content credits it (the licence's wording, in English).
        if self.project.config.srd {
            text = format!("{}\n\nSRD 5.2.1\n{}", text.trim_end(), crate::srd::ATTRIBUTION);
        }
        let mut out = Vec::new();
        for para in text.lines() {
            if para.trim().is_empty() {
                out.push(String::new());
            } else {
                out.extend(super::text::wrap(para, 20.0, W - 48.0));
            }
        }
        out
    }

    /// How many credits lines the page shows at once.
    fn credits_shown(&self) -> usize {
        (((screen_height() * 0.6).min(480.0) / CREDITS_LINE) as usize).max(4)
    }

    fn go(&mut self, page: Page) {
        if matches!(page, Page::Main | Page::Save | Page::Load | Page::Title | Page::Defeated) {
            self.scan_saves();
        }
        // A question that loses something starts on its harmless answer (the second row), so a key pressed twice loses nothing.
        let loses = matches!(page, Page::ConfirmOverwrite(_) | Page::ConfirmDelete(_) | Page::ConfirmQuit | Page::ConfirmResetAchievements);
        self.menu.page = page;
        self.menu.sel = loses as usize;
        self.menu.scroll = 0;
    }

    fn back(&mut self) {
        match self.menu.page.clone() {
            // Esc / a click outside don't leave these.
            Page::Title | Page::Defeated => {}
            Page::Main => self.menu.open = false,
            Page::Load if self.menu.title => {
                self.go(Page::Title);
                self.select(&Row::LoadMenu);
            }
            Page::Save | Page::Load => {
                let row = if self.menu.page == Page::Save { Row::SaveMenu } else { Row::LoadMenu };
                self.go(Page::Main);
                self.select(&row); // back on the row we came from
            }
            Page::Achievements => {
                self.go(if self.menu.title { Page::Title } else { Page::Main });
                self.select(&Row::AchievementsMenu);
            }
            Page::Credits => {
                self.go(if self.menu.title { Page::Title } else { Page::Main });
                self.select(&Row::CreditsMenu);
            }
            Page::ConfirmResetAchievements => {
                self.go(Page::Achievements);
                self.select(&Row::ResetAchievements);
            }
            Page::Name | Page::ConfirmOverwrite(_) => self.go(Page::Save),
            Page::ConfirmDelete(_) => self.go(Page::Load),
            Page::ConfirmQuit => {
                self.go(Page::Main);
                self.select(&Row::Quit);
            }
            Page::Options => {
                self.go(if self.menu.title { Page::Title } else { Page::Main });
                self.select(&Row::OptionsMenu);
            }
            Page::Controls => {
                self.go(Page::Options);
                self.select(&Row::Opt(Opt::Controls));
            }
            Page::ConfirmClose(back) => match back {
                Some(p) => self.go(*p),
                None => self.menu.open = false,
            },
        }
    }

    /// Slot "Save and quit" writes to: the one this game was last saved to / loaded from,
    /// otherwise a new "Save N".
    fn save_quit_slot(&self) -> String {
        if let Some(s) = &self.saving.slot {
            return s.clone();
        }
        (1..).map(|n| format!("Save {n}")).find(|name| !self.menu.saves.iter().any(|s| &s.slot == name)).unwrap()
    }

    /// Leaves the running game for the title screen, with a fresh game behind it.
    pub(super) fn quit_to_title(&mut self) {
        self.reset_world();
        let (map, arrival) = match super::title_map(&self.project.config) {
            Some(m) => (m, Arrival::Spawn(String::new())),
            None => (self.project.config.start_map.clone(), Arrival::Spawn(self.project.config.start_spawn.clone())),
        };
        self.finish_transition(map, arrival);
        // The fresh game behind the title screen isn't worth an autosave.
        self.saving.autosave_pending = false;
        self.map_change.fade = Fade::In { t: FADE_TIME };
        self.open_title();
        self.title_scene();
    }

    fn do_save(&mut self, slot: &str) {
        match self.save_beside(slot) {
            Ok(()) => {
                self.menu.open = false;
                self.ui.toast(format!("Saved \"{}\"", display_name(slot)));
            }
            Err(e) => self.menu.message = Some(format!("Save failed: {e}")),
        }
    }

    fn activate_row(&mut self, row: Row) {
        self.menu.message = None;
        match (self.menu.page.clone(), row) {
            (_, Row::NewGame) => {
                if self.project.config.creation.enabled {
                    self.open_creator();
                } else if self.party_step() {
                    // (Without the creator the step *Your party* is the new game's first: `party_builder.rs`.)
                    self.open_party_builder(None);
                } else {
                    self.new_game();
                    self.close_title();
                }
            }
            (_, Row::Continue) => match self.menu.saves.first().map(|s| s.slot.clone()) {
                Some(slot) => match self.load_game(&slot) {
                    Ok(()) => self.close_title(),
                    Err(e) => self.menu.message = Some(format!("Load failed: {}", crate::lang::tr_ui(&e.to_string()))),
                },
                None => self.menu.message = Some("There is no saved game yet.".into()),
            },
            (_, Row::Exit) => self.menu.quit = true,
            (_, Row::Resume) => self.menu.open = false,
            (_, Row::Photo) => {
                self.menu.open = false;
                self.start_photo();
            }
            (_, Row::SaveMenu) => {
                if self.events.runner.busy() {
                    self.menu.message = Some("You can't save in the middle of an event.".into());
                } else {
                    self.go(Page::Save);
                }
            }
            (_, Row::LoadMenu) => self.go(Page::Load),
            (_, Row::OptionsMenu) => {
                self.menu.tab = 0;
                self.go(Page::Options);
            }
            (_, Row::AchievementsMenu) => self.go(Page::Achievements),
            (_, Row::CreditsMenu) => {
                self.menu.credits_scroll = 0;
                self.go(Page::Credits);
            }
            (_, Row::Custom(function)) => {
                let run = [crate::events::Action::RunScript { function }];
                if self.menu.title {
                    // The title screen stays: instant actions (variables, sounds, toasts) run now, and what
                    // opens over it (a dialog, rolling text); after a wait it goes on (`update_title_event`).
                    self.events.runner.push(&run, &Default::default());
                    self.run_event_now();
                } else {
                    self.menu.open = false;
                    self.events.runner.push(&run, &Default::default());
                }
            }
            (_, Row::Achievement(_)) => {}
            (_, Row::ResetAchievements) => self.go(Page::ConfirmResetAchievements),
            (Page::ConfirmResetAchievements, Row::Yes) => {
                self.reset_achievements();
                self.back();
            }
            (_, Row::Back) => self.back(),
            (_, Row::Opt(Opt::Back)) => self.back(),
            (_, Row::Opt(Opt::Controls)) => self.go(Page::Controls),
            (_, Row::Bind(a)) => self.menu.capture = Some(a),
            (_, Row::PluginName(_)) => {}
            (_, Row::PluginBind(id)) => self.menu.capture_plugin = Some(id),
            (_, Row::ResetKeys) => {
                self.set_keys(None, None);
                self.set_plugin_key(None, None);
            }
            (_, Row::BackToOptions) => self.back(),
            (_, Row::Opt(o)) => self.change_opt(o, 1, true),
            (_, Row::SaveQuit) => {
                let slot = self.save_quit_slot();
                match self.save_beside(&slot) {
                    // The title screen comes once the thumbnail shows this game's world.
                    Ok(()) => self.saving.after_thumb = Some(super::thumbs::AfterThumb::ToTitle(slot)),
                    Err(_) if self.events.runner.busy() => self.menu.message = Some("You can't save in the middle of an event.".into()),
                    Err(e) => self.menu.message = Some(format!("Save failed: {e}")),
                }
            }
            (_, Row::Quit) => self.go(Page::ConfirmQuit),
            (_, Row::SaveExit) => {
                let slot = self.save_quit_slot();
                match self.save_beside(&slot) {
                    Ok(()) => self.menu.quit = true,
                    Err(_) if self.events.runner.busy() => {
                        self.menu.message = Some("You can't save in the middle of an event. Cancel, finish it, then exit.".into())
                    }
                    Err(e) => self.menu.message = Some(format!("Save failed: {e}")),
                }
            }
            (_, Row::ExitNoSave) => self.menu.quit = true,
            (_, Row::LastSave) => match self.menu.saves.first().map(|s| s.slot.clone()) {
                Some(slot) => match self.load_game(&slot) {
                    Ok(()) => self.menu = Menu::default(),
                    Err(e) => self.menu.message = Some(format!("Load failed: {}", crate::lang::tr_ui(&e.to_string()))),
                },
                None => self.menu.message = Some("There is no saved game yet.".into()),
            },
            (_, Row::StartOver) => {
                self.menu = Menu::default();
                self.start_over();
            }
            (_, Row::ToTitle) => self.quit_to_title(),
            (Page::ConfirmQuit, Row::Yes) => self.quit_to_title(),
            (_, Row::NewSave) => {
                let n = (1..).find(|n| !self.menu.saves.iter().any(|s| s.slot == format!("Save {n}"))).unwrap();
                self.menu.name = format!("Save {n}");
                self.menu.name_marked = true;
                self.menu.page = Page::Name;
                while get_char_pressed().is_some() {} // drop keys typed before
            }
            (Page::Save, Row::Slot(s)) => self.go(Page::ConfirmOverwrite(s)),
            (Page::Load, Row::Slot(s)) => match self.load_game(&s) {
                Ok(()) => self.close_title(),
                Err(e) => self.menu.message = Some(format!("Load failed: {}", crate::lang::tr_ui(&e.to_string()))),
            },
            (Page::ConfirmOverwrite(s), Row::Yes) => self.do_save(&s),
            (Page::ConfirmDelete(s), Row::Yes) => {
                self.finish_writes();
                let _ = crate::sys::remove_file(&self.project.saves_dir().join(format!("{s}.ron")));
                let _ = crate::sys::remove_file(&self.project.saves_dir().join(format!("{s}.png")));
                self.go(Page::Load);
            }
            (_, Row::No) => self.back(),
            _ => {}
        }
    }

    fn opt_label(o: Opt) -> &'static str {
        match o {
            Opt::Fullscreen => "Fullscreen",
            Opt::ViewSize => "View size",
            Opt::InterfaceSize => "Interface size",
            Opt::Shadows => "Shadows",
            Opt::Smoothing => "Smoothing",
            Opt::Reflections => "Water reflections",
            Opt::TextureDetail => "Texture detail",
            Opt::ShowFps => "Show FPS",
            Opt::Master => "Master volume",
            Opt::Music => "Music volume",
            Opt::Effects => "Effects volume",
            Opt::Ambience => "Ambience volume",
            Opt::TextSpeed => "Text speed",
            Opt::ScreenEffects => "Shake & flash",
            Opt::DamageNumbers => "Damage numbers",
            Opt::QuestMarkers => "Quest markers",
            Opt::Language => "Language",
            Opt::Controls => "Controls...",
            Opt::Reset => "Reset tab to defaults",
            Opt::Back => "Back",
            Opt::TextSize => "Text size",
            Opt::Captions => "Captions",
            Opt::HighContrast => "High contrast",
            Opt::HoldRepeat => "Hold to repeat",
            Opt::Reactions => "Reactions",
            Opt::HeroicInspiration => "Heroic Inspiration",
        }
    }

    fn opt_value(&self, o: Opt) -> String {
        let s = &self.settings;
        let on = |b: bool| if b { "On" } else { "Off" }.to_string();
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        match o {
            Opt::Fullscreen => on(s.fullscreen),
            Opt::ViewSize => s.view_size.name().to_string(),
            // (Auto says the size it chose: the value is drawn as it is, "Auto" translated here.)
            // (Larger than fits the window: drawn at the largest that does, said beside it.)
            Opt::InterfaceSize if s.interface_size > 0.0 && (self.interface_scale() - s.interface_size).abs() > 0.001 => format!("{} ({})", pct(s.interface_size), pct(self.interface_scale())),
            Opt::InterfaceSize if s.interface_size > 0.0 => pct(s.interface_size),
            Opt::InterfaceSize => format!("{} ({})", crate::lang::tr_ui("Auto"), pct(self.interface_scale())),
            Opt::ShowFps => on(s.show_fps),
            // (What is drawn: the player's choice, else the device's.)
            Opt::Shadows => on(crate::render::scene3d::options().shadows),
            Opt::Smoothing => on(crate::render::scene3d::options().smoothing != gfx::scene::Smoothing::None),
            Opt::Reflections => on(crate::render::scene3d::options().reflections),
            // ("Full" names a beard too: its own key.)
            Opt::TextureDetail if s.texture_detail == TextureDetail::Full => crate::lang::tr_ui_in("Full (detail)", "Full"),
            Opt::TextureDetail => s.texture_detail.name().to_string(),
            Opt::ScreenEffects => on(s.screen_effects),
            Opt::DamageNumbers => on(s.damage_numbers),
            Opt::QuestMarkers => on(s.quest_markers),
            Opt::Master => pct(s.master_volume),
            Opt::Music => pct(s.music_volume),
            Opt::Effects => pct(s.effects_volume),
            Opt::Ambience => pct(s.ambience_volume),
            Opt::TextSpeed => TEXT_SPEEDS.iter().find(|t| t.0 == s.text_speed).map_or("Normal", |t| t.1).to_string(),
            Opt::Language => self.lang.offered.iter().find(|(c, _)| *c == self.lang.code).map_or_else(|| self.lang.code.clone(), |(_, n)| n.clone()),
            Opt::TextSize => TEXT_SIZES.get(s.text_size as usize).map_or("Normal", |t| t.1).to_string(),
            Opt::Captions => on(s.captions),
            Opt::HighContrast => on(s.high_contrast),
            Opt::HoldRepeat => on(s.hold_repeat),
            Opt::Reactions => if s.auto_reactions { "Auto" } else { "Ask" }.to_string(),
            Opt::HeroicInspiration => if s.keep_inspiration { "Keep it" } else { "Auto" }.to_string(),
            Opt::Controls | Opt::Reset | Opt::Back => String::new(),
        }
    }

    /// The rows of the open Options tab (`None` on other pages).
    fn page_opts(&self) -> Option<&'static [Opt]> {
        (self.menu.page == Page::Options).then(|| tab_rows(self.menu.tab))
    }

    /// Changes an option by one step (`wrap`: past the end starts over), applies and saves it.
    fn change_opt(&mut self, o: Opt, dir: i32, wrap: bool) {
        let step = |list: &[f32], cur: f32| -> f32 {
            let i = list.iter().position(|v| (*v - cur).abs() < 1e-3).unwrap_or(0) as i32;
            let n = list.len() as i32;
            let j = if wrap { (i + dir).rem_euclid(n) } else { (i + dir).clamp(0, n - 1) };
            list[j as usize]
        };
        const VOLUMES: [f32; 11] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
        let tab = tab_rows(self.menu.tab);
        let s = &mut self.settings;
        match o {
            Opt::Fullscreen => s.fullscreen = !s.fullscreen,
            Opt::ShowFps => s.show_fps = !s.show_fps,
            Opt::Shadows => s.shadows = Some(!crate::render::scene3d::options().shadows),
            Opt::Smoothing => s.smoothing = Some(crate::render::scene3d::options().smoothing == gfx::scene::Smoothing::None),
            Opt::Reflections => s.reflections = Some(!crate::render::scene3d::options().reflections),
            Opt::ScreenEffects => s.screen_effects = !s.screen_effects,
            Opt::DamageNumbers => s.damage_numbers = !s.damage_numbers,
            Opt::QuestMarkers => s.quest_markers = !s.quest_markers,
            Opt::ViewSize => {
                let all = ViewSize::ALL;
                let i = all.iter().position(|v| *v == s.view_size).unwrap_or(1) as i32;
                let j = if wrap { (i + dir).rem_euclid(all.len() as i32) } else { (i + dir).clamp(0, all.len() as i32 - 1) };
                s.view_size = all[j as usize];
            }
            Opt::InterfaceSize => s.interface_size = step(&INTERFACE_SIZES, s.interface_size),
            Opt::TextureDetail => {
                let all = TextureDetail::ALL;
                let i = all.iter().position(|v| *v == s.texture_detail).unwrap_or(0) as i32;
                let j = if wrap { (i + dir).rem_euclid(all.len() as i32) } else { (i + dir).clamp(0, all.len() as i32 - 1) };
                s.texture_detail = all[j as usize];
            }
            Opt::Master => s.master_volume = step(&VOLUMES, s.master_volume),
            Opt::Music => s.music_volume = step(&VOLUMES, s.music_volume),
            Opt::Effects => s.effects_volume = step(&VOLUMES, s.effects_volume),
            Opt::Ambience => s.ambience_volume = step(&VOLUMES, s.ambience_volume),
            Opt::TextSpeed => {
                let speeds: Vec<f32> = TEXT_SPEEDS.iter().map(|t| t.0).collect();
                s.text_speed = step(&speeds, s.text_speed);
            }
            Opt::Language => {
                let n = self.lang.offered.len().max(1) as i32;
                let i = self.lang.offered.iter().position(|(c, _)| *c == self.lang.code).unwrap_or(0) as i32;
                let j = if wrap { (i + dir).rem_euclid(n) } else { (i + dir).clamp(0, n - 1) };
                s.language = self.lang.offered.get(j as usize).map(|(c, _)| c.clone());
            }
            // Only the open tab's options; the keys and the language have their own ways back.
            Opt::Reset => {
                let d = Settings::default();
                for o in tab {
                    o.reset(s, &d);
                }
            }
            Opt::TextSize => {
                let n = TEXT_SIZES.len() as i32;
                let i = s.text_size as i32;
                s.text_size = if wrap { (i + dir).rem_euclid(n) } else { (i + dir).clamp(0, n - 1) } as u8;
            }
            Opt::Captions => s.captions = !s.captions,
            Opt::HighContrast => s.high_contrast = !s.high_contrast,
            Opt::HoldRepeat => s.hold_repeat = !s.hold_repeat,
            Opt::Reactions => s.auto_reactions = !s.auto_reactions,
            Opt::HeroicInspiration => s.keep_inspiration = !s.keep_inspiration,
            Opt::Controls | Opt::Back => return,
        }
        self.apply_settings();
        if o == Opt::Effects || o == Opt::Master {
            self.audio.play(&self.project.config.sfx.pickup); // hear the new volume
        }
        if let Err(e) = self.settings.save(&self.project.config.name) {
            self.menu.message = Some(format!("Could not save the options: {e}"));
        }
    }

    /// Changes the keys of `act`: `Some(key)` adds a key (an action keeps at most three, the
    /// oldest drops out), `None` clears them; `act` None resets every action. Applies and saves.
    fn set_keys(&mut self, act: Option<Act>, key: Option<KeyCode>) {
        let mut table: std::collections::HashMap<Act, Vec<KeyCode>> = Act::ALL.into_iter().map(|a| (a, input::keys_of(a))).collect();
        match (act, key) {
            (None, _) => table.clear(),
            (Some(a), None) => {
                table.insert(a, Vec::new());
            }
            (Some(a), Some(k)) => {
                let keys = table.entry(a).or_default();
                if !keys.contains(&k) {
                    keys.push(k);
                    if keys.len() > 3 {
                        keys.remove(0);
                    }
                }
            }
        }
        self.settings.keys = input::binding_names(&table);
        input::set_bindings(&self.settings.keys);
        if let Err(e) = self.settings.save(&self.project.config.name) {
            self.menu.message = Some(format!("Could not save the options: {e}"));
        }
    }

    /// Sets the key of plugin key `id` (`None` clears it); `id` None resets every plugin key to
    /// the game's defaults. Applies and saves.
    fn set_plugin_key(&mut self, id: Option<&str>, chord: Option<input::Chord>) {
        let mut table: std::collections::BTreeMap<String, Option<input::Chord>> = input::plugin_keys().into_iter().map(|k| (k.id(), input::plugin_chord(&k.id()))).collect();
        match id {
            None => table.clear(),
            Some(id) => {
                table.insert(id.to_string(), chord);
            }
        }
        self.settings.plugin_keys = input::plugin_binding_names(&table);
        input::set_plugin_bindings(&self.settings.plugin_keys);
        if let Err(e) = self.settings.save(&self.project.config.name) {
            self.menu.message = Some(format!("Could not save the options: {e}"));
        }
    }

    /// Controls page: what the selected row's keys clash with (other actions and
    /// plugins' keys).
    fn conflict_text(&self, a: Act) -> Option<String> {
        let clashes: Vec<String> = input::keys_of(a)
            .into_iter()
            .flat_map(|k| {
                let acts = input::conflicts(a, k).into_iter().map(move |b| ui_also(&input::key_label(k), b.label()));
                acts.chain(input::act_plugin_conflicts(a, k).into_iter().map(move |p| ui_also(&input::key_label(k), &plugin_key_text(&p))))
            })
            .collect();
        (!clashes.is_empty()).then(|| clashes.join(" · "))
    }

    /// Controls page: what a plugin key's key clashes with.
    fn plugin_conflict_text(&self, id: &str) -> Option<String> {
        let chord = input::plugin_chord(id)?;
        let keys = input::plugin_keys();
        let clashes: Vec<String> = input::plugin_conflicts(id)
            .into_iter()
            .map(|c| match c {
                input::Clash::Act(b) => ui_also(&chord.label(), b.label()),
                input::Clash::Plugin(other) => ui_also(&chord.label(), &keys.iter().find(|k| k.id() == other).map_or(other.clone(), plugin_key_text)),
            })
            .collect();
        (!clashes.is_empty()).then(|| clashes.join(" · "))
    }

    /// Applies the options: volumes, fullscreen, keys (zoom, FPS and text speed are read where used).
    pub(super) fn apply_settings(&mut self) {
        input::set_bindings(&self.settings.keys);
        input::set_plugin_bindings(&self.settings.plugin_keys);
        if let Some(code) = self.settings.language.clone() {
            if code != self.lang.code {
                self.set_language(&code);
                if !self.on_title() && self.hooked("language") {
                    self.hook("language", crate::hooks::map([("code", code.into())]));
                }
            }
        }
        let s = self.settings.clone();
        crate::render::scene3d::set_choices(s.shadows, s.smoothing, s.reflections);
        self.audio.set_volumes(s.effects(), s.music());
        self.audio.set_ambience_volume(s.ambience());
        if self.fullscreen != Some(s.fullscreen) {
            // At startup only switch if the player wants fullscreen (the window starts windowed).
            if self.fullscreen.is_some() || s.fullscreen {
                set_fullscreen(s.fullscreen);
            }
            self.fullscreen = Some(s.fullscreen);
        }
    }

    /// The view's scale (screen pixels per projected world pixel): as the window's size asks
    /// (`render::iso::normal_scale`, in the screen's own pixels), times the player's view size.
    pub(super) fn view_scale(&self) -> f32 {
        let dpi = dpi_scale().max(0.1);
        crate::render::iso::normal_scale(screen_width() * dpi, screen_height() * dpi) / dpi * self.settings.view_size.factor()
    }

    /// The scale the textures' detail is chosen for (`render::detail`): physical screen pixels per
    /// world pixel of the ground where the view shows the world largest now (photo mode's zoom, a
    /// cut-scene camera's; never less than the view's own: a camera zoomed out keeps the detail).
    pub(super) fn detail_scale(&self) -> f32 {
        let dpi = dpi_scale().max(0.1);
        match self.photo_view() {
            Some((_, s)) => s.max(self.view_scale()) * dpi,
            None => self.view_scale() * self.camera_zoom_most().max(1.0) * dpi,
        }
    }

    /// The plan of the textures' detail as the window, the view and the option ask for now, each
    /// frame: a finer one at once, a coarser one once asked for a couple of seconds
    /// (`render::detail::follow`; a map change takes it at once, [`Game::settle_detail`]).
    pub(super) fn follow_detail(&mut self) {
        let wanted = crate::render::detail::wanted(&self.settings, self.detail_scale());
        crate::render::detail::follow(wanted, get_time());
        self.assets.follow_sheet_plan(crate::render::detail::plan());
    }

    /// Takes the plan the view asks for now, coarser too (a map change: what the map ahead shows
    /// is made anew anyway).
    pub(super) fn settle_detail(&mut self) {
        crate::render::detail::settle(crate::render::detail::wanted(&self.settings, self.detail_scale()));
        self.assets.follow_sheet_plan(crate::render::detail::plan());
    }

    /// `texture_detail=` for `status`: the option, the plan textures are made with now (its scale)
    /// and the top levels left out of the ground's 4-texel pictures, the sheets drawn on the map
    /// that follow the plan by the levels their textures leave out now (none / one / two / three)
    /// and how many sheets' textures wait to be made when first drawn (`later=`), the levels left
    /// out of a model of 18 texels per world pixel, the models with a texture on the card by the
    /// levels left out of it now, their textures made for another detail (`other=`), and
    /// `:making` while textures are made again for the plan:
    /// `auto:s1.54:ground=1:sheets=31/20/0/0:later=280:model18=3:models=40/22/9/3:other=0`, `full:…`.
    pub(super) fn texture_detail_status(&self) -> String {
        let p = crate::render::detail::plan();
        let making = if self.assets.models.remaking() || self.assets.sheets_remaking() { ":making" } else { "" };
        format!("{}:ground={}:sheets={}:model18={}:models={}{making}", p.said(), p.ground(4.0), self.assets.sheets_detail_said(), p.standing(18.0), self.assets.models.detail_said())
    }

    /// The interface's scale (Options › Graphics › Interface size): the player's choice, else by
    /// the window's size in the screen's own points (`settings::auto_interface_scale`).
    pub(super) fn interface_scale(&self) -> f32 {
        let k = ui_scale();
        self.settings.interface_scale(screen_width() * k, screen_height() * k)
    }

    /// `interface=` for `status`: `auto|chosen:SCALE:WxH`, the interface's scale (Options ›
    /// Graphics › Interface size) and the screen in its points (what the windows are laid out in).
    pub(super) fn interface_status(&self) -> String {
        let s = self.interface_scale();
        let k = ui_scale();
        let (w, h) = (screen_width() * k / s, screen_height() * k / s);
        format!("{}:{s:.2}:{:.0}x{:.0}", if self.settings.interface_size > 0.0 { "chosen" } else { "auto" }, w, h)
    }

    /// Draws and handles what follows at the interface's scale ([`Game::interface_scale`]).
    pub(super) fn interface_on(&self) {
        set_ui_scale(self.interface_scale());
    }

    /// FPS counter (top right, under the clock and what a plugin puts below it, the calendar's date) if the player
    /// turned it on.
    pub(super) fn draw_fps(&self) {
        if self.settings.show_fps {
            let t = format!("{} fps", get_fps());
            let w = measure_text(&t, None, 16, 1.0).width;
            let x = screen_width() - w - 14.0;
            let mut y = 58.0;
            // (The parts of the HUD drawn before it this frame.)
            let mut parts = self.hud.parts.borrow().clone();
            parts.sort_by(|a, b| a.y.total_cmp(&b.y));
            for r in parts {
                if r.overlaps(&Rect::new(x, y - 14.0, w, 18.0)) {
                    y = r.bottom() + 18.0;
                }
            }
            let d = draw_text(&t, x, y, 16.0, Color::new(1.0, 1.0, 1.0, 0.7));
            self.hud_text(x, y, d);
        }
    }

    /// The window's close button was clicked: asks whether to save first while a game is
    /// running; on the title / game over screen the game just exits.
    pub fn request_close(&mut self) {
        let _in = self.put_in_place();
        if (self.menu.open && self.menu.title) || self.game_over.is_some() {
            self.menu.quit = true;
            return;
        }
        if self.menu.open && matches!(self.menu.page, Page::ConfirmClose(_)) {
            return; // already asking
        }
        let back = self.menu.open.then(|| Box::new(self.menu.page.clone()));
        self.menu.open = true;
        self.menu.message = None;
        self.scan_saves();
        self.go(Page::ConfirmClose(back));
    }

    /// Shows the title screen (main menu). The selection starts on Continue if there are saves.
    pub(super) fn open_title(&mut self) {
        self.menu = Menu { open: true, title: true, ..Default::default() };
        self.go(Page::Title);
        if !self.menu.saves.is_empty() {
            self.select(&Row::Continue);
        }
    }

    /// The title screen's scene once its map is entered: the camera's tile, the held hour, the
    /// music (`ProjectConfig::title`).
    pub(super) fn title_scene(&mut self) {
        let t = self.project.config.title.clone();
        if let crate::menus::TitleBackground::Map { at, hour, .. } = &t.background {
            if let Some((x, y)) = at {
                let ts = self.assets.tile_size;
                self.player_mut().pos = vec2((x + 0.5) * ts, (y + 0.5) * ts);
            }
            if let Some(h) = hour {
                self.world.clock.hour = *h;
            }
        }
        if !t.music.is_empty() {
            self.set_peace_music(&t.music);
        }
    }

    /// Whether the title screen's camera drifts over its map.
    pub(super) fn title_drifts(&self) -> bool {
        !matches!(self.project.config.title.background, crate::menus::TitleBackground::Map { drift: false, .. })
    }

    /// For `Game::status()`: the open page's rows, and the title's background.
    pub(super) fn menu_rows_status(&self) -> (Vec<String>, String) {
        // (The selected row starts with ">".)
        let rows = if self.menu.open { self.rows().into_iter().enumerate().map(|(k, r)| if k == self.menu.sel { format!(">{}", r.1) } else { r.1 }).collect() } else { Vec::new() };
        let bg = match &self.project.config.title.background {
            crate::menus::TitleBackground::Picture { texture: sheet } => format!("picture:{sheet}"),
            crate::menus::TitleBackground::Map { map, at, hour, .. } => {
                let map = if map.is_empty() { self.project.config.start_map.as_str() } else { map.as_str() };
                let at = at.map_or("spawn".to_string(), |(x, y)| format!("{x},{y}"));
                format!("map:{map}@{at}:{}", hour.map_or("-".to_string(), |h| format!("{h}")))
            }
        };
        (rows, bg)
    }

    pub(super) fn close_title(&mut self) {
        self.menu.open = false;
        self.menu.title = false;
        // The start map's "map enter" from startup must not fire after loading another game;
        // a new game queues its own when the map is (re)entered.
        self.events.pending.clear();
    }

    pub(super) fn on_title(&self) -> bool {
        self.menu.title
    }

    /// Opens the defeat menu (after the game-over fade). The selection starts on *Continue
    /// from last save* if there is one.
    pub(super) fn open_defeat_menu(&mut self) {
        if self.defeat_menu_open() {
            return;
        }
        self.menu = Menu { open: true, ..Default::default() };
        self.go(Page::Defeated);
        if self.menu.saves.is_empty() {
            self.menu.sel = 1;
        }
    }

    /// The title screen without its menu, or no title screen (a test).
    #[cfg(test)]
    pub(super) fn set_on_title(&mut self, on: bool) {
        self.menu.title = on;
    }

    /// The pause menu, the title screen or the defeat menu is open.
    pub fn menu_open(&self) -> bool {
        self.menu.open
    }

    pub(super) fn defeat_menu_open(&self) -> bool {
        self.menu.open && self.menu.page == Page::Defeated
    }

    /// For `Game::status()`: the open menu page ("-" = closed).
    pub(super) fn menu_status(&self) -> String {
        match &self.menu.page {
            _ if !self.menu.open => "-".into(),
            Page::Options => format!("options:{}", TABS[self.menu.tab].0.to_lowercase()),
            p => format!("{p:?}").to_lowercase(),
        }
    }

    /// Runs the queued event's actions at once, up to one that waits (the title screen's entries, a script window's buttons).
    pub(super) fn run_event_now(&mut self) {
        self.run_event(0.0);
    }

    fn run_event(&mut self, dt: f32) {
        let mut runner = std::mem::take(&mut self.events.runner);
        runner.update(self, dt);
        let queued = std::mem::replace(&mut self.events.runner, runner);
        self.events.runner.append(queued);
    }

    /// A dialog over the title screen, said by an entry of its own: it is read and answered there, and its event goes on
    /// with the next line; nothing else does.
    pub(super) fn update_title_dialog(&mut self, dt: f32) -> bool {
        self.ui.text_speed = self.settings.text_speed;
        self.ui.update(dt, &mut self.world);
        self.run_event_now();
        true
    }

    /// An entry's event that waits (a *Wait*, a picture or rolling text over the title that has gone) goes on with its next
    /// action while the title screen stands.
    pub(super) fn update_title_event(&mut self, dt: f32) {
        if !self.on_title() {
            return;
        }
        if self.events.runner.busy() {
            self.run_event(dt);
        }
        // (What an entry started with *Run alongside*.)
        self.update_side_runs(dt);
    }

    /// Handles Esc and the open menu. Returns true while the game is paused by it.
    pub(super) fn update_menu(&mut self, can_open: bool) -> bool {
        if !self.menu.open {
            if can_open && input::act_pressed(Act::Pause) && self.menu_allowed("pause") {
                self.menu = Menu { open: true, ..Default::default() };
                self.go(Page::Main);
                return true;
            }
            return false;
        }
        let rows = self.rows();
        let (panel_rect, rects) = self.menu_layout(rows.len());
        let m = input::mouse_pos();

        if self.menu.page == Page::Name {
            while let Some(c) = input::next_char() {
                if c.is_control() {
                    continue;
                }
                // (The name offered is marked: what is typed takes its place.)
                if std::mem::take(&mut self.menu.name_marked) {
                    self.menu.name.clear();
                }
                if self.menu.name.chars().count() < MAX_NAME {
                    self.menu.name.push(c);
                }
            }
            if input::any_pressed(&[KeyCode::Backspace, KeyCode::Delete]) {
                if std::mem::take(&mut self.menu.name_marked) {
                    self.menu.name.clear();
                } else if input::pressed(KeyCode::Backspace) {
                    self.menu.name.pop();
                }
            }
            // (Left, Right, Home and End take the mark away: the name stays and is typed on.)
            if input::any_pressed(&[KeyCode::Left, KeyCode::Right, KeyCode::Home, KeyCode::End]) {
                self.menu.name_marked = false;
            }
            // A text field: Enter / Escape, not E or Space, which type.
            if input::act_pressed(Act::Cancel) {
                self.back();
            } else if input::pressed(KeyCode::Enter) || (input::mouse_pressed(MouseButton::Left) && self.name_ok_rect().contains(m)) {
                let slot = sanitize(&self.menu.name);
                if slot.is_empty() {
                    self.menu.message = Some("Please enter a name.".into());
                } else if self.menu.saves.iter().any(|s| s.slot == slot) {
                    self.go(Page::ConfirmOverwrite(slot));
                } else {
                    self.do_save(&slot);
                }
            }
            return true;
        }

        // Controls page waiting for a plugin's key: the next key pressed, with the modifiers held
        // (Esc keeps the key).
        if let Some(id) = self.menu.capture_plugin.clone() {
            if let Some(c) = input::chord_pressed() {
                self.menu.capture_plugin = None;
                if c.key == KeyCode::Escape {
                    return true;
                }
                if input::key_name(c.key).is_none() {
                    self.menu.message = Some("That key can't be used.".into());
                    return true;
                }
                self.set_plugin_key(Some(&id), Some(c));
            }
            return true;
        }
        // Controls page waiting for a key: the next key pressed is added (Esc keeps the keys).
        if let Some(a) = self.menu.capture {
            if let Some(k) = input::last_key_pressed() {
                self.menu.capture = None;
                if k == KeyCode::Escape {
                    return true;
                }
                if input::key_name(k).is_none() {
                    self.menu.message = Some("That key can't be used.".into());
                    return true;
                }
                self.set_keys(Some(a), Some(k));
            }
            return true;
        }
        let n = rows.len();
        if input::act_pressed(Act::Cancel) {
            self.back();
            return true;
        }
        // Options: Tab (or a key given to *Previous tab*) or a click switch the tab.
        if self.menu.page == Page::Options {
            let clicked = if input::mouse_pressed(MouseButton::Left) { self.options_tab_rects(panel_rect).iter().position(|r| r.contains(m)) } else { None };
            let step = if input::act_pressed(Act::NextTab) {
                Some(self.menu.tab + 1)
            } else if input::act_pressed(Act::PrevTab) {
                Some(self.menu.tab + TABS.len() - 1)
            } else {
                clicked
            };
            if let Some(t) = step.map(|t| t % TABS.len()) {
                self.open_options_tab(t);
                return true;
            }
        }
        // Controls page: Del / Backspace clears the selected action's keys.
        if self.menu.page == Page::Controls {
            if let Some((Row::Bind(a), _, _)) = rows.get(self.menu.sel) {
                if input::any_pressed(&[KeyCode::Delete, KeyCode::Backspace]) {
                    self.set_keys(Some(*a), None);
                    return true;
                }
            }
            if let Some((Row::PluginBind(id), _, _)) = rows.get(self.menu.sel) {
                if input::any_pressed(&[KeyCode::Delete, KeyCode::Backspace]) {
                    let id = id.clone();
                    self.set_plugin_key(Some(&id), None);
                    return true;
                }
            }
        }
        // Credits: Up / Down and the wheel scroll the text (its only row is Back).
        if self.menu.page == Page::Credits {
            let max = self.credits_lines().len().saturating_sub(self.credits_shown());
            let wheel = input::wheel();
            if input::act_pressed(Act::Up) || wheel > 0.0 {
                self.menu.credits_scroll = self.menu.credits_scroll.saturating_sub(1);
            }
            if input::act_pressed(Act::Down) || wheel < 0.0 {
                self.menu.credits_scroll = (self.menu.credits_scroll + 1).min(max);
            }
        }
        if n > 0 {
            if input::act_pressed(Act::Up) {
                self.menu.sel = (self.menu.sel + n - 1) % n;
            }
            if input::act_pressed(Act::Down) {
                self.menu.sel = (self.menu.sel + 1) % n;
            }
            // Keep the selection visible.
            let max = self.max_rows();
            super::ui::clamp_list(&mut self.menu.sel, &mut self.menu.scroll, n, max);
            if panel_rect.contains(m) {
                super::ui::wheel_list(&mut self.menu.sel, &mut self.menu.scroll, n, max, input::wheel());
            }
            let hovered = rects.iter().position(|r| r.contains(m)).map(|k| k + self.menu.scroll).filter(|k| *k < n);
            if let Some(k) = hovered {
                if mouse_delta_position() != Vec2::ZERO {
                    self.menu.sel = k;
                }
            }
            if let Some(opts) = self.page_opts() {
                let opt = opts[self.menu.sel.min(n - 1)];
                if input::act_pressed(Act::Left) {
                    self.change_opt(opt, -1, false);
                } else if input::act_pressed(Act::Right) {
                    self.change_opt(opt, 1, false);
                }
            }
            if input::act_pressed(Act::Confirm) {
                self.activate_row(rows[self.menu.sel.min(n - 1)].0.clone());
            } else if input::mouse_pressed(MouseButton::Left) {
                match hovered {
                    // Options: "<" goes to the previous value, ">" to the next one, a click
                    // elsewhere on the row cycles forward.
                    Some(k) if self.page_opts().is_some_and(|o| !o[k].is_link()) => {
                        let opt = self.page_opts().unwrap()[k];
                        self.menu.sel = k;
                        let (prev, next) = opt_arrows(rects[k - self.menu.scroll]);
                        if prev.contains(m) {
                            self.change_opt(opt, -1, false);
                        } else if next.contains(m) {
                            self.change_opt(opt, 1, false);
                        } else {
                            self.change_opt(opt, 1, true);
                        }
                    }
                    Some(k) => {
                        self.menu.sel = k;
                        self.activate_row(rows[k].0.clone());
                    }
                    None if !panel_rect.contains(m) => self.back(),
                    None => {}
                }
            }
            // Delete a save from the load list.
            if self.menu.page == Page::Load && input::pressed(KeyCode::Delete) {
                if let Row::Slot(s) = &rows[self.menu.sel.min(n - 1)].0 {
                    self.go(Page::ConfirmDelete(s.clone()));
                }
            }
        } else if input::mouse_pressed(MouseButton::Left) && !panel_rect.contains(m) {
            self.back();
        }
        true
    }

    /// Screen position of an Options row's "<" (`prev`), ">" (`next`) or the row itself
    /// (automated play-throughs); `None` unless the Options page is open.
    pub fn option_click_pos(&self, row: usize, part: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let opts = self.page_opts().filter(|o| self.menu.open && row < o.len())?;
        let (_, rects) = self.menu_layout(opts.len());
        let r = *rects.get(row.checked_sub(self.menu.scroll)?)?;
        let (prev, next) = opt_arrows(r);
        Some(match part {
            "prev" => prev.center(),
            "next" => next.center(),
            _ => vec2(r.x + 40.0, r.y + r.h / 2.0),
        })
    }

    /// Shows tab `t` of the Options page, its first row selected.
    fn open_options_tab(&mut self, t: usize) {
        self.menu.tab = t;
        self.menu.sel = 0;
        self.menu.scroll = 0;
        self.menu.message = None;
    }

    /// The Options page's tabs, in a row under the heading of panel `p`: each as wide as its
    /// (translated) label, the room left shared out.
    fn options_tab_rects(&self, p: Rect) -> Vec<Rect> {
        let gap = 6.0;
        let room = p.w - 32.0 - gap * (TABS.len() as f32 - 1.0);
        let labels: Vec<f32> = TABS.iter().map(|t| measure_text(t.0, None, TAB_FONT as u16, 1.0).width + 16.0).collect();
        let total: f32 = labels.iter().sum();
        let extra = (room - total) / TABS.len() as f32;
        let mut x = p.x + 16.0;
        labels
            .iter()
            .map(|w| {
                // Too long all together (a long translation): shrink them alike.
                let w = if extra >= 0.0 { w + extra } else { w * room / total };
                let r = Rect::new(x, p.y + 62.0, w, TAB_H);
                x += w + gap;
                r
            })
            .collect()
    }

    /// Screen position of an Options tab ("graphics", "sound", "gameplay", "accessibility") for
    /// automated play; `None` unless the Options page is open.
    pub(super) fn options_tab_pos(&self, name: &str) -> Option<Vec2> {
        if !self.menu.open || self.menu.page != Page::Options {
            return None;
        }
        let k = TABS.iter().position(|t| t.0.eq_ignore_ascii_case(name))?;
        let (p, _) = self.menu_layout(self.rows().len());
        Some(self.options_tab_rects(p)[k].center())
    }

    fn name_ok_rect(&self) -> Rect {
        let (p, _) = self.menu_layout(0);
        Rect::new(p.x + W - 116.0, p.y + 70.0, 100.0, 36.0)
    }

    pub(super) fn draw_menu(&self) {
        if !self.menu.open {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        let t = &self.project.config.title;
        // A picture behind the title screen covers the map (and is dimmed less).
        let picture = match &t.background {
            crate::menus::TitleBackground::Picture { texture: sheet } if self.menu.title => self.assets.sheets.get(sheet),
            _ => None,
        };
        if let Some(pic) = picture {
            let size = vec2(pic.texture().width(), pic.texture().height());
            let k = (sw / size.x).max(sh / size.y);
            let (w, h) = (size.x * k, size.y * k);
            draw_texture_ex(pic.texture(), ((sw - w) / 2.0).round(), ((sh - h) / 2.0).round(), WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        }
        // (The title's own darkening; the pause menu always darkens the game the same.)
        let dim = t.dim.filter(|_| self.menu.title).unwrap_or(if picture.is_some() { 0.2 } else { 0.55 });
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, dim.clamp(0.0, 1.0)));
        let rows = self.rows();
        let (p, rects) = self.menu_layout(rows.len());
        let logo = t.logo.as_ref().filter(|_| self.menu.title).and_then(|l| self.assets.sheets.get(&l.texture).map(|s| (l, s)));
        if let Some((l, pic)) = logo {
            let (w, h) = (pic.texture().width() * l.scale, pic.texture().height() * l.scale);
            let (x, y) = ((sw * l.x - w / 2.0).round(), (sh * l.y - h / 2.0).round());
            // (Not behind a taller page's panel: Credits, Options.)
            if !Rect::new(x, y, w, h).overlaps(&p) {
                draw_texture_ex(pic.texture(), x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
            }
        } else if self.menu.title {
            // Big game title above the menu.
            // (In the title font; the name is content, translated already.)
            let _font = super::text::role(super::text::Role::Title);
            let name = &crate::lang::tr(&self.project.config.name);
            let size = 64.0;
            let tw = super::text::measure_plain(name, size).width;
            let y = (p.y - 60.0).max(80.0);
            super::text::draw_plain(name, (sw - tw) / 2.0 + 3.0, y + 3.0, size, Color::new(0.0, 0.0, 0.0, 0.7));
            super::text::draw_plain(name, (sw - tw) / 2.0, y, size, skin::title());
        }
        // Rows floating over the title's background (no panel): a soft shadow behind each.
        let floating = self.menu.page == Page::Title && !t.panel;
        if floating {
            for r in &rects {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.35));
            }
        } else {
            panel(p.x, p.y, p.w, p.h);
        }
        let title = self.title();
        let tw = measure_text(&title, None, 34, 1.0).width;
        draw_text(&title, p.x + (p.w - tw) / 2.0, p.y + 42.0, 34.0, skin::title());
        let m = input::mouse_pos();
        if self.menu.page == Page::Credits {
            // (Content, translated already.)
            let lines = self.credits_lines();
            let top = p.y + 64.0;
            for (k, l) in lines.iter().skip(self.menu.credits_scroll).take(self.credits_shown()).enumerate() {
                super::text::draw_plain(l, p.x + 24.0, top + 20.0 + k as f32 * CREDITS_LINE, 20.0, skin::normal());
            }
        }

        if self.menu.page == Page::Options {
            let rects = self.options_tab_rects(p);
            for (k, tr) in rects.iter().enumerate() {
                let on = k == self.menu.tab;
                if !skin::button_picture(*tr, on || tr.contains(m)) {
                    let fill = if on {
                        skin::button_fill(true, Color::new(0.85, 0.7, 0.3, 0.3))
                    } else if tr.contains(m) {
                        skin::button_fill(true, Color::new(1.0, 1.0, 1.0, 0.08))
                    } else {
                        skin::button_fill(false, Color::new(0.0, 0.0, 0.0, 0.25))
                    };
                    draw_rectangle(tr.x, tr.y, tr.w, tr.h, fill);
                    draw_rectangle_lines(tr.x, tr.y, tr.w, tr.h, if on { 2.0 } else { 1.0 }, if on { skin::highlight() } else { skin::line(0.5) });
                }
                let label = TABS[k].0;
                // Shrunk only when even the tab sized for it is too narrow.
                let size = (TAB_FONT * (tr.w - 8.0) / measure_text(label, None, TAB_FONT as u16, 1.0).width.max(1.0)).min(TAB_FONT);
                let tw = measure_text(label, None, size as u16, 1.0).width;
                draw_text(label, tr.x + (tr.w - tw) / 2.0, tr.y + tr.h / 2.0 + size * 0.35, size, if on { skin::normal() } else { skin::dim() });
            }
        }

        if self.menu.page == Page::Name {
            let field = Rect::new(p.x + 16.0, p.y + 70.0, W - 146.0, 36.0);
            draw_rectangle(field.x, field.y, field.w, field.h, Color::new(0.0, 0.0, 0.0, 0.5));
            draw_rectangle_lines(field.x, field.y, field.w, field.h, 2.0, skin::highlight());
            let caret = if (get_time() * 2.0) as i64 % 2 == 0 { "_" } else { "" };
            if self.menu.name_marked {
                let marked = Color { a: 0.35, ..skin::highlight() };
                draw_rectangle(field.x + 8.0, field.y + 5.0, measure_text(&self.menu.name, None, 26, 1.0).width + 4.0, field.h - 10.0, marked);
            }
            draw_text(format!("{}{caret}", self.menu.name), field.x + 10.0, field.y + 26.0, 26.0, skin::normal());
            let ok = self.name_ok_rect();
            if !skin::button_picture(ok, ok.contains(m)) {
                draw_rectangle(ok.x, ok.y, ok.w, ok.h, skin::button_fill(ok.contains(m), Color::new(0.3, 0.25, 0.1, if ok.contains(m) { 1.0 } else { 0.8 })));
                draw_rectangle_lines(ok.x, ok.y, ok.w, ok.h, 1.5, skin::highlight());
            }
            draw_text("Save", ok.x + 28.0, ok.y + 25.0, 24.0, skin::normal());
        }

        if rows.is_empty() && self.menu.page != Page::Name {
            draw_text("No saved games yet.", p.x + 24.0, p.y + 92.0, 22.0, skin::disabled());
        }
        for (k, r) in rects.iter().enumerate() {
            let idx = k + self.menu.scroll;
            let Some((_, label, detail)) = rows.get(idx) else { break };
            let selected = idx == self.menu.sel;
            if selected && !skin::cursor(*r, Color::new(1.0, 1.0, 1.0, 0.12)) {
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, skin::highlight());
            }
            // (Continuing needs a save.)
            let disabled = self.menu.saves.is_empty() && matches!(rows[idx].0, Row::Continue | Row::LastSave);
            let c = if disabled { skin::disabled() } else if selected { skin::highlight() } else { skin::normal() };
            if self.page_opts().is_some() {
                let (prev, next) = opt_arrows(*r);
                let label_room = if detail.is_empty() { r.w - 28.0 } else { prev.x - r.x - 20.0 };
                let label = crate::lang::tr_ui(label);
                let size = super::text::fit_size(&label, 24.0, label_room, 18.0);
                super::text::draw_plain(&super::text::fit_plain(&label, size, label_room), r.x + 14.0, r.y + 26.0, size, c);
                if !detail.is_empty() {
                    let base = if selected { skin::normal() } else { skin::dim() };
                    for (a, txt) in [(prev, "<"), (next, ">")] {
                        let hot = a.contains(m);
                        if hot {
                            draw_rectangle(a.x + 2.0, a.y + 4.0, a.w - 4.0, a.h - 8.0, skin::button_fill(true, Color::new(1.0, 0.85, 0.3, 0.25)));
                        }
                        let aw = measure_text(txt, None, 24, 1.0).width;
                        draw_text(txt, a.x + (a.w - aw) / 2.0, r.y + 26.0, 24.0, if hot { skin::highlight() } else { base });
                    }
                    // The value centered between the arrows.
                    // (Smaller, then cut, when wider than its room.)
                    let room = next.x - prev.right() - 4.0;
                    let value = crate::lang::tr_ui(detail);
                    let size = super::text::fit_size(&value, 22.0, room, 15.0);
                    let value = super::text::fit_plain(&value, size, room);
                    let vw = super::text::measure_plain(&value, size).width;
                    super::text::draw_plain(&value, (prev.right() + next.x - vw) / 2.0, r.y + 25.0, size, base);
                }
            } else if let Row::PluginName(_) = &rows[idx].0 {
                // A plugin's name over its keys.
                super::text::draw_plain(label, r.x + 14.0, r.y + 28.0, 22.0, skin::title());
            } else if let Row::PluginBind(id) = &rows[idx].0 {
                // A plugin's key: its name (the plugin's text, translated) left, the key right; while
                // a key is awaited the row is the longer question alone.
                let capturing = self.menu.capture_plugin.as_ref() == Some(id);
                if !capturing {
                    super::text::draw_plain(label, r.x + 30.0, r.y + 26.0, 22.0, c);
                }
                let (text, col) = if capturing {
                    (crate::lang::tr_ui("Press a key (Ctrl, Shift or Alt may be held)...").into_owned(), skin::highlight())
                } else if self.plugin_conflict_text(id).is_some() {
                    (detail.clone(), skin::text(skin::Text::Negative, Color::new(1.0, 0.65, 0.25, 1.0)))
                } else {
                    (detail.clone(), if selected { skin::normal() } else { skin::dim() })
                };
                let tw = super::text::measure_plain(&text, 20.0).width;
                super::text::draw_plain(&text, r.x + r.w - 14.0 - tw, r.y + 25.0, 20.0, col);
            } else if self.menu.page == Page::Controls && !detail.is_empty() {
                // Action left, keys right (orange where they clash with another action).
                draw_text(label, r.x + 14.0, r.y + 26.0, 22.0, c);
                let Row::Bind(a) = rows[idx].0 else { continue };
                let (text, col) = if self.menu.capture == Some(a) {
                    ("Press a key...".to_string(), skin::highlight())
                } else if self.conflict_text(a).is_some() {
                    (detail.clone(), skin::text(skin::Text::Negative, Color::new(1.0, 0.65, 0.25, 1.0)))
                } else {
                    (detail.clone(), if selected { skin::normal() } else { skin::dim() })
                };
                let tw = measure_text(&text, None, 20, 1.0).width;
                draw_text(&text, r.x + r.w - 14.0 - tw, r.y + 25.0, 20.0, col);
            } else if let Row::Achievement(id) = &rows[idx].0 {
                // An achievement: its icon (dim while locked), name and description / date.
                let unlocked = self.ach.progress.has(id);
                let d = self.project.db.achievement(id);
                let t = Rect::new(r.x + 6.0, r.y + 5.0, r.h - 10.0, r.h - 10.0);
                draw_rectangle(t.x, t.y, t.w, t.h, Color::new(0.0, 0.0, 0.0, 0.45));
                match d.filter(|d| unlocked || !d.hidden) {
                    Some(d) => {
                        self.assets.draw_icon_in(&d.icon, t, if unlocked { WHITE } else { Color::new(0.35, 0.35, 0.4, 0.8) });
                    }
                    None => {
                        let q = measure_text("?", None, 26, 1.0);
                        draw_text("?", t.x + (t.w - q.width) / 2.0, t.y + (t.h + q.height) / 2.0, 26.0, DARKGRAY);
                    }
                }
                draw_rectangle_lines(t.x, t.y, t.w, t.h, 1.0, skin::border(Color::new(0.85, 0.72, 0.38, if unlocked { 1.0 } else { 0.35 })));
                let tx = t.right() + 12.0;
                let room = r.right() - tx - 8.0;
                super::text::draw_plain(&super::text::fit_ui(label, 22.0, room), tx, r.y + 24.0, 22.0, if unlocked { c } else { skin::disabled() });
                super::text::draw_plain(&super::text::fit_ui(detail, 16.0, room), tx, r.y + 44.0, 16.0, if unlocked { skin::dim() } else { skin::disabled() });
            } else if let (true, Row::Slot(slot)) = (self.save_page(), &rows[idx].0) {
                // A save: its thumbnail (or a placeholder), then name and details.
                let th = r.h - 10.0;
                let t = Rect::new(r.x + 6.0, r.y + 5.0, th * 16.0 / 9.0, th);
                match self.menu.saves.iter().find(|s| &s.slot == slot).and_then(|s| s.thumb.as_ref()) {
                    Some(tex) => draw_texture_ex(tex, t.x, t.y, WHITE, DrawTextureParams { dest_size: Some(vec2(t.w, t.h)), ..Default::default() }),
                    None => {
                        draw_rectangle(t.x, t.y, t.w, t.h, Color::new(0.0, 0.0, 0.0, 0.45));
                        let q = measure_text("?", None, 26, 1.0);
                        draw_text("?", t.x + (t.w - q.width) / 2.0, t.y + (t.h + q.height) / 2.0, 26.0, DARKGRAY);
                    }
                }
                draw_rectangle_lines(t.x, t.y, t.w, t.h, 1.0, skin::border(Color::new(0.85, 0.72, 0.38, if selected { 1.0 } else { 0.5 })));
                let tx = t.right() + 12.0;
                let room = r.right() - tx - 8.0;
                super::text::draw_plain(&super::text::fit_ui(label, 22.0, room), tx, r.y + 24.0, 22.0, c);
                super::text::draw_plain(&super::text::fit_ui(detail, 16.0, room), tx, r.y + 44.0, 16.0, skin::dim());
            } else if detail.is_empty() {
                // Centered in the row (the Save page's rows are taller).
                draw_text(label, r.x + 14.0, r.y + r.h / 2.0 + 8.0, 26.0, c);
            } else {
                draw_text(label, r.x + 14.0, r.y + 19.0, 22.0, c);
                draw_text(detail, r.x + 14.0, r.y + 36.0, 15.0, skin::dim());
            }
        }
        // How far the list is scrolled: at the bottom right, beside the hint (the title can be wide).
        let counter = self.menu_counter(rows.len());
        let counter_w = counter.as_ref().map_or(0.0, |c| super::text::measure_plain(c, 16.0).width + 12.0);
        if let Some(c) = &counter {
            super::text::draw_plain(c, p.right() - 16.0 - counter_w + 12.0, skin::hint_baseline(p.bottom()), 16.0, skin::disabled());
        }
        let hint = match self.menu.page {
            Page::Title => "{key:up}/{key:down} + {key:confirm} or click",
            Page::Main => "{key:up}/{key:down} + {key:confirm} or click · {key:cancel}: resume",
            Page::Save => "Pick a save to overwrite, or make a new one · {key:cancel}: back",
            Page::Load => "{key:confirm} / click: load · Del: delete · {key:cancel}: back",
            Page::Name => "Type a name · Enter: save · Esc: back",
            Page::Options => "{key:next_tab}: next tab · {key:left}/{key:right} or click < >: change · {key:cancel}: back",
            Page::Controls if self.menu.capture.is_some() => "Press a new key · Esc: keep them",
            Page::Controls if self.menu.capture_plugin.is_some() => "Press a new key · Esc: keep it",
            Page::Controls => "Enter: add a key · Del: clear the keys · saved right away · Esc: back",
            Page::Defeated => "{key:up}/{key:down}: choose · {key:confirm} / click: confirm",
            Page::Achievements => "{key:up}/{key:down} or wheel: browse · {key:cancel}: back",
            Page::Credits => "{key:up}/{key:down} or wheel: scroll · {key:cancel}: back",
            _ => "{key:confirm} / click · {key:cancel}: back",
        };
        // Controls page: what the selected action's keys clash with.
        let clash = match (&self.menu.page, rows.get(self.menu.sel)) {
            (Page::Controls, Some((Row::Bind(a), _, _))) if self.menu.message.is_none() => self.conflict_text(*a),
            (Page::Controls, Some((Row::PluginBind(id), _, _))) if self.menu.message.is_none() => self.plugin_conflict_text(id),
            _ => None,
        };
        if let Some(msg) = self.menu.message.as_ref().or(clash.as_ref()) {
            draw_text(msg, p.x + 16.0, skin::hint_baseline(p.bottom()) - 18.0, 18.0, skin::text(skin::Text::Negative, Color::new(1.0, 0.5, 0.5, 1.0)));
        }
        super::hints::draw_hint_in(hint, p.x + 16.0, skin::hint_baseline(p.bottom()), 16.0, p.w - 32.0 - counter_w, skin::disabled());
    }
}

/// "N is also Journal", in the player's language (`what` an action's label or a plugin key's
/// text, translated here).
fn ui_also(key: &str, what: &str) -> String {
    crate::lang::tr_ui("{} is also {}").replacen("{}", key, 1).replacen("{}", &crate::lang::tr_ui(what), 1)
}

/// A plugin's text the player reads (its name, a key's label): the game's translation, else the
/// runtime's own (the starter plugins' labels), else as written.
fn plugin_text(text: &str) -> String {
    let t = crate::lang::tr(text);
    if t != text {
        return t;
    }
    crate::lang::tr_ui(text).into_owned()
}

/// "Minimap: Show / hide the minimap": a plugin key as a clash names it.
fn plugin_key_text(k: &crate::plugins::PluginKey) -> String {
    format!("{}: {}", plugin_text(&k.plugin_name), plugin_text(k.def.shown_label()))
}

/// Click areas of the "<" (previous value) and ">" (next value) arrows of an Options row.
fn opt_arrows(r: Rect) -> (Rect, Rect) {
    const AW: f32 = 30.0; // arrow width
    const VALUE_W: f32 = 150.0; // room for the value between the arrows ("Automatisch", "Спрашивать")
    let next = Rect::new(r.x + r.w - AW - 6.0, r.y, AW, r.h);
    let prev = Rect::new(next.x - VALUE_W - AW, r.y, AW, r.h);
    (prev, next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_names_and_labels() {
        assert_eq!(sanitize("  My/../save: 1 "), "Mysave 1");
        assert_eq!(sanitize(&"x".repeat(50)).len(), MAX_NAME);
        assert_eq!(display_name("quick"), "Quicksave");
        assert_eq!(play_time(3725.0), "1:02:05");
        assert_eq!(play_time(65.0), "1:05");
        assert_eq!(ago(now_secs()), "just now");
        assert_eq!(ago(now_secs() - 7200), "2 h ago");
    }

    #[test]
    fn options_tabs_hold_every_option_once() {
        let mut seen = Vec::new();
        for (name, rows) in TABS {
            assert_eq!(rows[rows.len() - 2..], [Opt::Reset, Opt::Back], "{name} ends with Reset and Back");
            for o in &rows[..rows.len() - 2] {
                assert!(!seen.contains(o), "{o:?} is on two tabs");
                seen.push(*o);
            }
        }
        assert_eq!(seen.len(), 24, "every option has a tab");
        // Resetting a tab touches its own options only.
        let mut s = Settings { music_volume: 0.2, text_size: 2, ..Settings::default() };
        for o in TABS[1].1 {
            o.reset(&mut s, &Settings::default());
        }
        assert_eq!((s.music_volume, s.text_size), (Settings::default().music_volume, 2));
    }
}
