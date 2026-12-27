//! The Publishing page: the game exported to play without the editor. What it is called and
//! where it goes, for which platforms and as which packages; under that the pre-flight (what
//! stands in the way, what is worth knowing, what will be written) and the *Export* button,
//! which is there once nothing stands in the way.

use eframe::egui;
use editor_core::export::{ExportOpts, IconFrom, Preflight};
use editor_core::package;
use editor_core::filestamp::FileStamp;
use editor_core::Workspace;
use rustpg_content::release::Platform;

#[derive(Default)]
pub struct PublishPage {
    /// The project the page was filled in for (another project: filled in again).
    project: std::path::PathBuf,
    filled: bool,
    pub name: String,
    pub out: String,
    pub opts: ExportOpts,
    /// The app id was typed by hand (else it follows the game's name).
    app_id_edited: bool,
    /// What the last export said.
    pub result: Option<Result<String, String>>,
    /// The result came with this frame: the page is scrolled to it once (it is under the buttons,
    /// below the edge of a small window).
    show_result: bool,
    flatpak_ok: bool,
    /// The pre-flight as it was looked at last, and what it was looked at for.
    preflight: Preflight,
    /// Where a note's link asked to go (the window takes it after the page is drawn).
    pub lead: Option<editor_core::export::Lead>,
    key: String,
    /// The game's icon as it was looked at last.
    icon: Option<Icon>,
    /// The export running on its thread.
    running: Option<editor_core::exportjob::Running>,
}

/// An export's result that says it was cancelled.
fn is_cancelled(e: &str) -> bool {
    e.lines().any(|l| l.starts_with("Cancelled: "))
}

/// The game's icon: what it was made from, where it comes from, its size, its picture.
struct Icon {
    key: String,
    /// The project's icon.png as it was read (there or not).
    file: FileStamp,
    from: IconFrom,
    size: (u32, u32),
    texture: egui::TextureHandle,
}

impl PublishPage {
    fn fill(&mut self, ws: &Workspace) {
        // (Once for a project: a name cleared to type another stays cleared.)
        if self.filled && self.project == ws.project.root {
            return;
        }
        self.filled = true;
        self.project = ws.project.root.clone();
        self.name = ws.project.config.name.clone();
        self.out = crate::shell::said_path(&ws.default_export_dir());
        self.opts = ws.default_export_opts();
        self.app_id_edited = false;
        self.result = None;
        self.flatpak_ok = package::flatpak_available();
        self.key.clear();
    }

    /// The folder the game goes into, as a path (the field writes the home folder as `~`).
    fn out_path(&self) -> String {
        editor_core::files::typed_path(&self.out).display().to_string()
    }

    /// The pre-flight for what is ticked now (looked at again when something changed).
    pub fn preflight(&mut self, ws: &Workspace) -> &Preflight {
        self.fill(ws);
        let key = format!("{}|{}|{:?}|{}|{}|{}", self.name, self.out, self.opts, ws.timeline.status(), ws.is_dirty(), ws.problems.status());
        if key != self.key {
            self.key = key;
            self.preflight = ws.export_preflight(&self.name, &self.out_path(), &self.opts);
        }
        &self.preflight
    }

    /// Starts the export with what is set, on a thread of its own (the script's `publish go`
    /// and the button): everything is saved first; saving then waits until it is done.
    pub fn export(&mut self, ws: &mut Workspace) {
        self.fill(ws);
        if self.running.is_some() {
            return;
        }
        match ws.export_job(&self.name, &self.out_path(), &self.opts) {
            Ok(job) => {
                self.result = None;
                ws.exporting = true;
                ws.set_status(format!("Exporting {}…", self.name.trim()));
                self.running = Some(job.spawn());
            }
            Err(e) => {
                ws.set_status(format!("Export failed: {e}"));
                self.result = Some(Err(e));
                self.show_result = true;
            }
        }
        self.key.clear();
    }

    /// Takes the running export's result once it is done (every frame, from the window).
    pub fn poll(&mut self, ws: &mut Workspace) {
        let Some(r) = self.running.as_mut().and_then(|r| r.take()) else { return };
        self.running = None;
        ws.exporting = false;
        ws.set_status(match &r {
            Ok(m) => m.lines().next().unwrap_or_default().to_string(),
            Err(e) if is_cancelled(e) => "The export was cancelled".to_string(),
            // ("AppImage failed: …" says it itself; the rest was written.)
            Err(e) => match e.lines().next().unwrap_or_default() {
                line if line.contains(" failed: ") => line.to_string(),
                line => format!("Export failed: {line}"),
            },
        });
        self.result = Some(r);
        self.show_result = true;
        self.key.clear();
    }

    /// Waits for the running export (the script's `publish wait`).
    pub fn wait(&mut self, ws: &mut Workspace) {
        while self.running.is_some() {
            self.poll(ws);
            if self.running.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }

    /// Stops the running export before its next step (the script's `publish cancel`).
    pub fn cancel(&self) -> bool {
        self.running.as_ref().inspect(|r| r.cancel()).is_some()
    }

    /// The export running beside the window, for the status bar: "Exporting: STEP K/N".
    pub fn job_line(&self) -> Option<String> {
        let p = self.running.as_ref()?.progress();
        Some(format!("Exporting: {} {}/{}", p.step.unwrap_or(if p.done == 0 { "starting" } else { "finishing" }), p.done, p.total))
    }

    /// `running:STEP K/N`, `done`, `cancelled`, `failed` or `-`.
    fn run_status(&self) -> String {
        if let Some(r) = &self.running {
            let p = r.progress();
            return format!("running:{} {}/{}", p.step.unwrap_or(if p.done == 0 { "starting" } else { "finishing" }), p.done, p.total);
        }
        match &self.result {
            None => "-".into(),
            Some(Ok(_)) => "done".into(),
            Some(Err(e)) if is_cancelled(e) => "cancelled".into(),
            Some(Err(_)) => "failed".into(),
        }
    }

    /// The script's `publish WHAT VALUE`: `name`, `out`, or a switch `linux|windows|macos|zip|pack|appimage|flatpak on|off`.
    pub fn set(&mut self, ws: &Workspace, what: &str, value: &str) -> Result<(), String> {
        self.fill(ws);
        let on = value == "on";
        match what {
            "name" => self.name = value.to_string(),
            "out" => self.out = value.to_string(),
            "linux" => self.opts.linux = on,
            "windows" => self.opts.windows = on,
            "macos" => self.opts.macos = on,
            "zip" => self.opts.zip = on,
            "pack" => self.opts.pack = on,
            "appimage" => self.opts.appimage = on,
            "flatpak" => self.opts.flatpak = on,
            other => return Err(format!("publish {other}: name, out, linux, windows, macos, zip, pack, appimage, flatpak")),
        }
        Ok(())
    }

    /// `stops=N notes=N writes=N result=… icon=…` for the script's `status`.
    pub fn status(&self) -> String {
        format!(
            "stops={} notes={} writes={} result={} icon={}",
            self.preflight.stops.len(),
            self.preflight.notes.len(),
            self.preflight.writes.len(),
            self.run_status(),
            self.icon_status()
        )
    }

    /// What the icon is made from now besides the project's icon.png: the player, the portrait, the player's definition (its look
    /// makes the model's picture).
    fn icon_key(ws: &Workspace) -> String {
        let c = &ws.project.config;
        format!("{}|{:?}|{:?}", c.player, c.player_portrait, ws.project.db.character(&c.player))
    }

    /// The game's icon as the export makes it, where it comes from and the sizes it is written in,
    /// with *Browse…* (a PNG, copied into the project as icon.png) and *Use the hero's portrait*.
    fn icon_row(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) {
        let key = Self::icon_key(ws);
        let path = ws.project.path(rustpg_engine::icon::ICON_FILE);
        if !self.icon.as_mut().is_some_and(|i| i.key == key && i.file.still_kept(&path)) {
            let file = FileStamp::of(&path);
            let (from, img) = ws.game_icon();
            let picture = egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.px);
            let texture = ui.ctx().load_texture("the game's icon", picture, egui::TextureOptions::NEAREST);
            self.icon = Some(Icon { key, file, from, size: (img.w, img.h), texture });
        }
        let Some(icon) = &self.icon else { return };
        let mut picked = None;
        let mut aside = false;
        ui.horizontal(|ui| {
            let by = ui.allocate_ui_with_layout(egui::vec2(150.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label("Icon").id).inner;
            // (At most 96 points, its own proportions; pixel art stays sharp.)
            let k = 96.0 / icon.size.0.max(icon.size.1).max(1) as f32;
            let size = egui::vec2(icon.size.0 as f32 * k, icon.size.1 as f32 * k);
            ui.add(egui::Image::new((icon.texture.id(), size))).labelled_by(by).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The game's icon"));
            ui.vertical(|ui| {
                ui.label(format!("{} ({}x{})", icon.from.said(), icon.size.0, icon.size.1));
                if icon.size.0 != icon.size.1 {
                    ui.colored_label(ui.visuals().warn_fg_color, "Not square: it is centred on a square, with see-through sides.");
                }
                ui.horizontal(|ui| {
                    let start = Some(ws.project.root.clone());
                    picked = crate::pick::browse(ui, crate::pick::Key::PublishIcon, "Pick a picture…", "A PNG picture for the game's icon: it is copied into the project as icon.png", || crate::pick::Want::File("PNG pictures", &["png"]), start);
                    if icon.from == IconFrom::File && ui.button("Use the hero's portrait").on_hover_text("Puts the project's icon.png aside (into editor/backup): the player's portrait, else the player model's head and shoulders, is the icon").clicked() {
                        aside = true;
                    }
                });
                ui.weak(editor_core::export::ICON_SIZES);
            });
        });
        let r = match (picked, aside) {
            (Some(file), _) => Some(ws.set_game_icon(Some(&file))),
            (None, true) => Some(ws.set_game_icon(None)),
            _ => None,
        };
        if let Some(Err(e)) = r {
            ws.set_status(e);
        }
    }

    /// The script's `publish icon PATH|-`: the picture of the game's icon, or the hero's.
    pub fn set_icon(&mut self, ws: &mut Workspace, path: &str) -> Result<String, String> {
        self.icon = None;
        if path == "-" {
            ws.set_game_icon(None)
        } else {
            ws.set_game_icon(Some(std::path::Path::new(path)))
        }
    }

    /// `icon=file|portrait|model|emblem:WxH` once the page showed it.
    fn icon_status(&self) -> String {
        self.icon.as_ref().map_or("-".into(), |i| format!("{}:{}x{}", i.from.name(), i.size.0, i.size.1))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace) {
        self.fill(ws);
        ui.label(egui::RichText::new("Publishing").heading());
        ui.label("A copy of the game that runs without the editor: the game's program and the project's data (maps, definitions, scripts, and the pictures, sounds and models in use; never save games).");
        ui.weak("rustpg-LICENSE.txt (the MIT license of the R(ust)PG engine in the game's program) is in every export and package. Your game's own license is yours to choose.");
        ui.add_space(6.0);
        let row = |ui: &mut egui::Ui, label: &str, add: &mut dyn FnMut(&mut egui::Ui, egui::Id)| {
            ui.horizontal(|ui| {
                let id = ui.allocate_ui_with_layout(egui::vec2(150.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(label).id).inner;
                add(ui, id);
            });
        };
        row(ui, "Game name", &mut |ui, by| {
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(300.0)).labelled_by(by);
        });
        row(ui, "Goes into the folder", &mut |ui, by| {
            ui.add(egui::TextEdit::singleline(&mut self.out).desired_width(520.0)).labelled_by(by);
            let start = Some(editor_core::files::typed_path(&self.out)).filter(|p| !p.as_os_str().is_empty());
            if let Some(picked) = crate::pick::browse(ui, crate::pick::Key::PublishOut, "Browse…", "The folder the game is exported into", || crate::pick::Want::Folder, start) {
                self.out = crate::shell::said_path(&picked);
            }
        });
        row(ui, "For", &mut |ui, _| {
            ui.checkbox(&mut self.opts.linux, "Linux").on_hover_text("A folder with the game for Linux (x86_64): players run the program in it");
            ui.checkbox(&mut self.opts.windows, "Windows").on_hover_text("A folder with NAME.exe for Windows 10 / 11 (64-bit): players double-click it. Not signed, so Windows asks once (More info, Run anyway)");
            ui.checkbox(&mut self.opts.macos, "macOS").on_hover_text("An application NAME.app for macOS 11 or newer (Apple Silicon and Intel): players drag it to Applications and open it. Not signed by Apple, so macOS refuses the first start until the player allows it (System Settings, Privacy & Security, Open Anyway)");
        });
        row(ui, "", &mut |ui, _| {
            ui.checkbox(&mut self.opts.zip, "Also a .zip of each, to share");
            ui.checkbox(&mut self.opts.pack, "The game's files in one file (data.pack)").on_hover_text("The maps, definitions, scripts, pictures, sounds and models in one data.pack beside the program instead of a data folder with every file: a tidy download, nothing to delete or change by accident. (It keeps casual eyes out; it is no protection.)");
        });
        let linux_here = self.opts.linux && Platform::host() == Platform::Linux;
        if !linux_here {
            self.opts.appimage = false;
            self.opts.flatpak = false;
        }
        if linux_here {
            let flatpak_ok = self.flatpak_ok;
            row(ui, "Linux packages", &mut |ui, _| {
                ui.checkbox(&mut self.opts.appimage, "AppImage").on_hover_text("One file that runs on most Linux distributions: players download it, make it executable and start it. The AppImage runtime is downloaded once (from github.com/AppImage) and kept");
                ui.add_enabled(flatpak_ok, egui::Checkbox::new(&mut self.opts.flatpak, "Flatpak bundle")).on_hover_text("A sandboxed .flatpak file: players install it with `flatpak install --user GAME.flatpak` and start it from the app menu").on_disabled_hover_text("Flatpak bundles need the flatpak command (install Flatpak with your package manager)");
            });
        }
        if self.opts.flatpak {
            row(ui, "Flatpak app id", &mut |ui, by| {
                if ui.add(egui::TextEdit::singleline(&mut self.opts.app_id).desired_width(260.0)).labelled_by(by).changed() {
                    self.app_id_edited = true;
                }
                egui::ComboBox::from_id_salt("flatpak runtime").selected_text(format!("runtime {}", self.opts.runtime)).show_ui(ui, |ui| {
                    for r in package::FLATPAK_RUNTIMES {
                        ui.selectable_value(&mut self.opts.runtime, r.to_string(), format!("freedesktop {r}"));
                    }
                });
            });
        }
        if !self.app_id_edited {
            self.opts.app_id = package::default_app_id(&rustpg_engine::paths::slug(&self.name));
        }
        self.icon_row(ui, ws);

        // Whose work is in the game: the packs its assets came from, with their licences.
        let used = ws.packs_used();
        if !used.is_empty() {
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("Packs in this game").strong());
            ui.weak("What came from packs of the asset library, and what their makers ask for. The credit lines belong on the game's Credits page.");
            for (_, pack, n) in &used {
                ui.horizontal_wrapped(|ui| {
                    ui.label(pack.title.as_str());
                    ui.weak(format!("{}{} · {n} asset{}", if pack.author.is_empty() { String::new() } else { format!("by {} · ", pack.author) }, if pack.licence.is_empty() { "no licence named".to_string() } else { pack.licence.clone() }, if *n == 1 { "" } else { "s" }));
                });
                ui.weak(format!("    Credit line: {}", pack.line()));
            }
            let missing = ws.credits_missing();
            ui.horizontal(|ui| {
                if ui.add_enabled(!missing.is_empty(), egui::Button::new(match missing.len() {
                    0 => "The credits hold them all".to_string(),
                    1 => "Add its credit line to the credits".to_string(),
                    n => format!("Add {n} credit lines to the credits"),
                })).on_hover_text("Puts the lines at the end of the game's credits (Title & menus): players read them on the Credits page").clicked() {
                    let n = ws.add_pack_credits();
                    ws.set_status(format!("Added {n} credit line{} to the game's credits", if n == 1 { "" } else { "s" }));
                }
            });
        }

        // The pre-flight.
        ui.add_space(8.0);
        ui.separator();
        ui.label(egui::RichText::new("Before it goes out").strong());
        let pre = self.preflight(ws).clone();
        for s in &pre.stops {
            ui.colored_label(ui.visuals().error_fg_color, s.as_str());
        }
        for (k, n) in pre.notes.iter().enumerate() {
            match pre.leads.iter().find(|(i, _)| *i == k) {
                Some((_, lead)) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(ui.visuals().warn_fg_color, n.as_str());
                        if ui.link(lead.label()).clicked() {
                            self.lead = Some(*lead);
                        }
                    });
                }
                None => {
                    ui.colored_label(ui.visuals().warn_fg_color, n.as_str());
                }
            }
        }
        if pre.stops.is_empty() && pre.notes.is_empty() {
            ui.weak("Nothing stands in the way.");
        }
        if !pre.writes.is_empty() {
            ui.add_space(4.0);
            ui.weak("What is written:");
            for w in &pre.writes {
                ui.weak(w.as_str());
            }
        }
        ui.add_space(8.0);
        self.poll(ws);
        ui.horizontal(|ui| {
            let r = ui
                .add_enabled(pre.stops.is_empty() && self.running.is_none(), egui::Button::new(egui::RichText::new("Export").strong()))
                .on_hover_text("Saves everything, then writes the game while you go on working (saving waits until it is done)")
                .on_disabled_hover_text(if self.running.is_some() { "The game is being written" } else { "Something stands in the way: see above" });
            if r.clicked() {
                self.export(ws);
            }
            if ui.button("Check the project").on_hover_text("Looks for what players would run into: missing things, dead ends, scripts that don't compile").clicked() {
                let _ = ws.run_line("check.problems");
            }
        });
        // The export on its way: the step, how far, *Cancel*.
        if let Some(r) = &self.running {
            let p = r.progress();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let said = match p.step {
                    Some(step) => format!("Writing {step} ({} of {})", p.done + 1, p.total),
                    None if p.done == 0 => "Collecting the game's files".to_string(),
                    None => "Finishing".to_string(),
                };
                ui.label(said);
                ui.add(egui::ProgressBar::new(if p.total == 0 { 0.0 } else { p.done as f32 / p.total as f32 }).desired_width(240.0).animate(true));
                if r.cancelled() {
                    ui.weak("Cancelled: it stops once this part is written");
                } else if ui.button("Cancel").on_hover_text("Stops once the part being written is done: what is written is whole, the rest isn't started").clicked() {
                    r.cancel();
                }
            });
            ui.weak("Saving waits until the game is written (the export reads the project's files).");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(r) = &self.result {
            ui.add_space(6.0);
            let top = ui.cursor().min;
            for (said, line) in result_lines(r) {
                let color = match said {
                    Said::Done => crate::prefs::ok_color(ui),
                    Said::Worth => ui.visuals().warn_fg_color,
                    Said::Failed => ui.visuals().error_fg_color,
                    Said::Plain => ui.visuals().weak_text_color(),
                };
                ui.colored_label(color, line);
            }
            // (Its first line, the failure if there is one, matters most: a result longer than the page shows its top.)
            if std::mem::take(&mut self.show_result) {
                let height = (ui.cursor().min.y - top.y).min(ui.clip_rect().height() * 0.8);
                ui.scroll_to_rect(egui::Rect::from_min_size(top, egui::vec2(1.0, height)), None);
            }
        }
    }
}

/// What a line of an export's result says: written, worth knowing, failed, or a heading.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Said {
    Done,
    Worth,
    Failed,
    Plain,
}

/// An export's result a line each with what it says, so what was written shows as done even
/// when a later step failed: the failure first (before *What was written:*), then what was
/// written; notes, warnings and a cancel as worth knowing. (A package that couldn't be made is
/// a failure too: the other steps' files are written.)
fn result_lines(r: &Result<String, String>) -> Vec<(Said, &str)> {
    let of = |line: &str| {
        if ["Cancelled: ", "Warning: ", "Note: ", "Exported without an icon"].iter().any(|p| line.starts_with(p)) {
            Said::Worth
        } else {
            Said::Done
        }
    };
    match r {
        Ok(m) => m.lines().map(|l| (of(l), l)).collect(),
        // Cancelled: what was written, then what wasn't.
        Err(e) if is_cancelled(e) => e.lines().map(|l| (of(l), l)).collect(),
        Err(e) => {
            let mut before = true;
            e.lines()
                .map(|l| {
                    if l == editor_core::exportjob::WRITTEN_BEFORE {
                        before = false;
                        (Said::Plain, l)
                    } else if before {
                        (Said::Failed, l)
                    } else {
                        (of(l), l)
                    }
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        page: PublishPage,
    }

    #[test]
    fn an_icon_written_again_at_once_is_read_again() {
        editor_core::filestamp::coarse_clock_here(true);
        let dir = std::env::temp_dir().join(format!("rustpg-publish-icon-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let file = dir.join(rustpg_engine::icon::ICON_FILE);
        let (one, other) = crate::thumbs::tests::two_pictures();
        std::fs::write(&file, one).unwrap();
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &mut s.ws), State { ws, page: PublishPage::default() });
        h.run();
        let id = |h: &Harness<State>| h.state().page.icon.as_ref().map(|i| i.texture.id()).unwrap();
        let first = id(&h);
        h.run();
        assert_eq!(id(&h), first, "made once");
        crate::thumbs::tests::rewrite_at_once(&file, &other);
        h.run();
        assert_ne!(id(&h), first, "the new one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_page_says_what_is_written_and_what_stands_in_the_way() {
        // (The example itself: nothing is written while a runner is missing, and a test's own
        // program has none beside it.)
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let ws = Workspace::new(dir, editor_core::Gpu::No).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &mut s.ws), State { ws, page: PublishPage::default() });
        h.run();
        // Filled in from the project: its name, a folder beside it, this computer's platform.
        assert_eq!(h.state().page.name, h.state().ws.project.config.name);
        assert!(h.state().page.out.ends_with("releases"));
        assert!(h.query_all_by_label("Before it goes out").next().is_some());
        let writes = |h: &Harness<'static, State>| h.state().page.preflight.writes.len();
        assert_eq!(writes(&h), 1);
        // Another platform ticked: one more thing written, and its runner asked for.
        let other = if Platform::host() == Platform::Linux { Platform::Windows } else { Platform::Linux };
        h.query_all_by_label(other.label()).next().unwrap().click();
        h.run();
        assert!(h.state().page.opts.platforms().contains(&other));
        assert_eq!(writes(&h), 2);
        assert!(h.state().page.preflight.writes.iter().any(|w| w.starts_with(&format!("{}: ", other.label()))), "{:?}", h.state().page.preflight.writes);
        // The app id follows the game's name until it is typed by hand.
        h.state_mut().page.name = "Knight Tales".into();
        h.run();
        assert_eq!(h.state().page.opts.app_id, "org.rustpg.knight_tales");
        // Without a name nothing goes out.
        h.state_mut().page.name.clear();
        h.run();
        assert!(h.state().page.preflight.stops.iter().any(|s| s.contains("needs a name")));
        assert!(h.query_all_by_label_contains("The game needs a name").next().is_some());
    }
    /// What was written shows as done even when a later step failed; only the failure is one.
    #[test]
    fn an_exports_result_says_line_by_line_what_was_done_and_what_failed() {
        let failed: Result<String, String> = Err(format!("Windows: the Windows runner was built from another engine\n{}\nLinux export: /out/game (706 files, 680.7 MB)\nArchive: /out/game-linux.zip", editor_core::exportjob::WRITTEN_BEFORE));
        let said: Vec<Said> = result_lines(&failed).into_iter().map(|(s, _)| s).collect();
        assert_eq!(said, [Said::Failed, Said::Plain, Said::Done, Said::Done]);
        let cancelled: Result<String, String> = Err("Linux export: /out/game (1 file, 0.1 MB)\nCancelled: Windows not written.".into());
        assert_eq!(result_lines(&cancelled).into_iter().map(|(s, _)| s).collect::<Vec<_>>(), [Said::Done, Said::Worth]);
        let done: Result<String, String> = Ok("Linux export: /out/game (1 file, 0.1 MB)\nWarning: a map is empty".into());
        assert_eq!(result_lines(&done).into_iter().map(|(s, _)| s).collect::<Vec<_>>(), [Said::Done, Said::Worth]);
        let package: Result<String, String> = Err(format!("AppImage failed: no runtime\n{}\nLinux export: /out/game (1 file, 0.1 MB)", editor_core::exportjob::WRITTEN_BEFORE));
        assert_eq!(result_lines(&package).into_iter().map(|(s, _)| s).collect::<Vec<_>>(), [Said::Failed, Said::Plain, Said::Done]);
    }

    /// In a small window the page is longer than what shows: a result that comes is scrolled to.
    #[test]
    fn a_failed_exports_line_is_scrolled_into_view() {
        let base = std::env::temp_dir().join(format!("rustpg-publish-result-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("game")).unwrap();
        editor_core::files::create_project(&base.join("game")).unwrap();
        let ws = Workspace::new(base.join("game"), editor_core::Gpu::No).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 360.0)).build_ui_state(
            |ui, s: &mut State| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| s.page.show(ui, &mut s.ws));
            },
            State { ws, page: PublishPage::default() },
        );
        h.run();
        let said = "AppImage failed: could not download the AppImage runtime";
        h.state_mut().page.result = Some(Err(format!("{said}\n{}\nLinux export: /out/game (1 file, 0.1 MB)", editor_core::exportjob::WRITTEN_BEFORE)));
        h.state_mut().page.show_result = true;
        h.run();
        h.run();
        let r = h.get_by_label(said).rect();
        assert!(r.top() >= 0.0 && r.bottom() <= 360.0, "in view: {r:?}");
        assert!(h.state().page.status().contains("result=failed"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_packs_in_the_game_are_listed_and_their_credit_lines_added() {
        // A new project in which the hero came from a pack (as adding him from the library notes it).
        let dir = std::env::temp_dir().join(format!("rustpg-publish-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.make_def(rustpg_engine::refactor::RefKind::Character, "Hero", None).unwrap();
        ws.meta.assets.entry("character:hero".into()).or_default().origin = Some(editor_core::meta::Origin { pack: "anna.heroes".into(), version: "1.2".into() });
        ws.meta.packs.insert("anna.heroes".into(), editor_core::meta::PackCredit { title: "Heroes".into(), author: "Anna".into(), licence: "CC BY 4.0".into(), attribution: "Hero figures by Anna (CC BY 4.0)".into() });
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 1000.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                s.page.show(ui, &mut s.ws)
            },
            State { ws, page: PublishPage::default() },
        );
        h.run();
        // The pack is listed with what its maker asks for, and the pre-flight says the credits lack it.
        h.get_by_label("Packs in this game");
        h.get_by_label("Heroes");
        assert!(h.query_all_by_label_contains("by Anna · CC BY 4.0 · 1 asset").next().is_some());
        assert!(h.query_all_by_label_contains("Credit line: Hero figures by Anna (CC BY 4.0)").next().is_some());
        assert!(h.state().page.preflight.notes.iter().any(|n| n.contains("credits don't hold: Hero figures by Anna")), "{:?}", h.state().page.preflight.notes);
        // One click puts the line into the game's credits, as a step; nothing is left to add.
        h.get_by_label("Add its credit line to the credits").click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.project.config.credits, "Hero figures by Anna (CC BY 4.0)");
        assert!(s.ws.timeline.done.last().is_some_and(|c| c.label.contains("credit lines")));
        assert!(!s.page.preflight.notes.iter().any(|n| n.contains("credits don't hold")));
        h.get_by_label("The credits hold them all");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_icon_is_shown_and_picked_from_a_picture() {
        let base = std::env::temp_dir().join(format!("rustpg-publish-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("game")).unwrap();
        editor_core::files::create_project(&base.join("game")).unwrap();
        let ws = Workspace::new(base.join("game"), editor_core::Gpu::No).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 1000.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &mut s.ws), State { ws, page: PublishPage::default() });
        h.run();
        // Without an icon.png: the hero's, or the emblem here (no graphics to draw the hero).
        h.get_by_label("The game's icon");
        assert!(h.state().page.icon_status().starts_with("emblem:") || h.state().page.icon_status().starts_with("portrait:"), "{}", h.state().page.icon_status());
        assert!(h.query_by_label("Use the hero's portrait").is_none());
        // A picture picked: copied in as icon.png, shown with its size and what it isn't.
        let png = base.join("wide.png");
        std::fs::write(&png, rustpg_engine::imageio::Rgba::new(64, 32).encode().unwrap()).unwrap();
        crate::pick::answer_next(&png);
        h.get_by_label("Pick a picture…").click();
        h.run_steps(3);
        assert!(base.join("game/icon.png").is_file());
        assert_eq!(h.state().page.icon_status(), "file:64x32");
        assert!(h.query_all_by_label_contains("The project's icon.png (64x32)").next().is_some());
        h.get_by_label("Not square: it is centred on a square, with see-through sides.");
        // The hero's again: the file is put aside.
        h.get_by_label("Use the hero's portrait").click();
        h.run_steps(2);
        assert!(!base.join("game/icon.png").exists() && base.join("game/editor/backup/icon.png").is_file());
        assert_ne!(&h.state().page.icon_status()[..5], "file:");
        let _ = std::fs::remove_dir_all(base);
    }
}
