//! Leaving the open project (to quit, close it, open or make another): what isn't saved is asked about, the clean-up of
//! unused files offered, then it is done.

use std::path::PathBuf;

use eframe::egui;
use editor_core::{Gpu, Workspace};

use crate::shell::{said_path, Shell};

/// What leaves the open project: the editor quits, the project is closed, another one is opened
/// or made (where, and as *A new game* asked).
#[derive(Clone, Debug, PartialEq)]
pub enum Leaving {
    Quit,
    Close,
    Open(PathBuf),
    New(PathBuf, editor_core::library::NewGame),
}

impl Leaving {
    /// For scripts: `quit`, `close`, `open`, `new`.
    pub fn word(&self) -> &'static str {
        match self {
            Leaving::Quit => "quit",
            Leaving::Close => "close",
            Leaving::Open(_) => "open",
            Leaving::New(..) => "new",
        }
    }

    /// What is done once answered, in words: "quit", "open game.rpgproject".
    fn doing(&self) -> String {
        let name = |p: &std::path::Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
        match self {
            Leaving::Quit => "quit".into(),
            Leaving::Close => "close this project".into(),
            Leaving::Open(p) => format!("open {}", name(p)),
            Leaving::New(p, ..) => format!("make the project {}", name(p)),
        }
    }
}

impl Shell {
    /// The scripts open in tabs with changes not saved (shown or not).
    pub fn unsaved_scripts(&self) -> Vec<std::path::PathBuf> {
        self.scripts.values().filter(|t| t.dirty()).map(|t| t.path.clone()).collect()
    }

    /// Whether anything waits to be saved: definitions, maps, scripts, painted pictures, a clip being made.
    pub fn unsaved(&self) -> bool {
        self.ws.is_dirty() || self.scripts.values().any(|t| t.dirty()) || self.pages.pixels.values().any(|p| p.dirty()) || self.pages.langs.dirty() || self.ws.clips_unsaved()
    }

    /// Opens another project in this window (a project file, or a folder). Refused while
    /// something isn't saved; the project that was open has its file written first.
    pub fn switch_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.open_now(path)
    }

    /// Opens another project, whatever wasn't saved in this one (it is dropped).
    fn open_now(&mut self, path: &std::path::Path) -> Result<(), String> {
        let ws = Workspace::open_path(path.to_path_buf(), Gpu::Yes).map_err(|e| editor_core::project_file::creator_words(&format!("{}: {e:#}", path.display())))?;
        // (The project left gets its picture for the home screen.)
        self.take_picture();
        self.ws.finish_project_file();
        self.around_another(ws);
        self.ws.perf_memory("project_open");
        let opened = format!("Opened {}", said_path(path));
        let more = self.ws.project_file.as_ref().and_then(|pf| pf.on_open.clone());
        self.ws.set_status(more.map_or(opened.clone(), |m| format!("{opened}. {m}")));
        Ok(())
    }

    /// Makes a new project at `path` (a project file; a folder where folders are allowed) and
    /// opens it, as `game` asks: what the game is called ("": like its file), whether it starts
    /// with what a game needs first from the asset library (ground, a hero, a few props and
    /// items) or empty, the first map's size, the character creator, the hero's sex.
    pub fn new_project(&mut self, path: &std::path::Path, game: &editor_core::library::NewGame) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.new_now(path, game)
    }

    /// `new_project`, whatever wasn't saved in the project open now (it is dropped).
    fn new_now(&mut self, path: &std::path::Path, game: &editor_core::library::NewGame) -> Result<(), String> {
        let made = if editor_core::project_file::folders_allowed() {
            editor_core::files::create_project(path).map(|()| path.to_path_buf())
        } else {
            editor_core::files::create_project_file(path)
        };
        let made = made.map_err(|e| format!("{e:#}"))?;
        // (Filled before it is opened: what comes from the library is no step to undo.)
        let mut said = String::new();
        if *game != (editor_core::library::NewGame { basics: false, ..Default::default() }) {
            let mut new = Workspace::open_path(made.clone(), Gpu::No).map_err(|e| format!("{}: {e:#}", made.display()))?;
            said = new.set_up_new_game(game)?;
            new.close_project();
        }
        self.open_now(&made)?;
        self.made_here = Some(self.ws.project_location());
        if !said.is_empty() {
            self.ws.set_status(format!("Made {}: {said}", self.ws.project.config.name));
        }
        Ok(())
    }

    /// Back to no project (the home screen).
    pub fn close_project(&mut self) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.close_now();
        Ok(())
    }

    /// Back to no project, whatever wasn't saved (it is dropped: nothing is written but the
    /// project file of what was saved before).
    fn close_now(&mut self) {
        self.take_picture();
        self.ws.close_project();
        self.around_another(Workspace::empty());
        self.ws.perf_memory("project_closed");
    }

    /// The creator asked to leave the project (to quit, close it, open or make another): done at
    /// once when everything is saved, else *There are changes that aren't saved* asks first.
    pub fn leave(&mut self, what: Leaving) {
        if self.unsaved() {
            self.leaving = Some(what);
        } else {
            self.leave_now(what);
        }
    }

    /// The answer to *There are changes that aren't saved*: `Some(true)` = save, then go on;
    /// `Some(false)` = go on, what isn't saved is dropped; `None` = stay.
    pub fn leave_answer(&mut self, save: Option<bool>) -> Result<(), String> {
        let Some(what) = self.leaving.take() else { return Err("nothing is asked".into()) };
        match save {
            None => {
                self.ws.set_status("Stayed: nothing was saved, nothing was dropped");
                return Ok(());
            }
            Some(true) => {
                let _ = self.run("file.save_all");
                // (Something that couldn't be written: the creator stays and reads why.)
                if self.unsaved() {
                    return Err(format!("not everything could be saved, so this didn't {}: {}", what.doing(), self.ws.status.0));
                }
            }
            Some(false) => {}
        }
        self.leave_now(what);
        Ok(())
    }

    /// Does what leaves the project: the clean-up of unused files is offered first (once a
    /// leaving) when the project has some it didn't keep, unless it was made in this window
    /// (a new game has nothing to clean up yet).
    fn leave_now(&mut self, what: Leaving) {
        let made_here = self.ws.project_open && self.made_here.as_ref() == Some(&self.ws.project_location());
        if !std::mem::take(&mut self.cleanup_passed) && !made_here {
            if let Some(c) = self.ws.cleanup_offer() {
                self.cleanup = Some(crate::cleanupwin::CleanupWindow::leaving(c, what));
                return;
            }
        }
        let failed = match what {
            Leaving::Quit => {
                // (The project's picture for the home screen, as it is left.)
                self.take_picture();
                self.quit_now = true;
                Ok(())
            }
            Leaving::Close => {
                self.close_now();
                Ok(())
            }
            Leaving::Open(path) => self.open_now(&path).map_err(|e| format!("Not opened: {e}")),
            Leaving::New(path, game) => self.new_now(&path, &game).map_err(|e| format!("No new project: {e}")),
        };
        if let Err(e) = failed {
            self.ws.set_status(e);
        }
    }

    /// Draws the open project's picture for the home screen (its start map where the hero
    /// starts); said on the console when it can't be (no start map; no graphics device in tests).
    pub fn take_picture(&mut self) -> Option<PathBuf> {
        if !self.ws.project_open || self.ws.gpu == Gpu::No {
            return None;
        }
        match crate::pictures::take(&mut self.ws) {
            Ok(file) => Some(file),
            Err(e) => {
                rustpg_engine::say!(Editor, "no picture of the project for the home screen: {e}");
                None
            }
        }
    }

    /// The clean-up window was answered or closed: what was deleted is gone from the lists,
    /// and leaving goes on (unless deleting failed).
    pub(crate) fn cleanup_closed(&mut self, w: crate::cleanupwin::CleanupWindow) {
        self.lists.clear();
        self.marks.unused = None;
        if let Some(then) = w.then.filter(|_| !w.failed) {
            self.cleanup_passed = true;
            self.leave_now(then);
        }
    }

    /// *Clean up unused files…*, from the menu or offered on leaving.
    pub(crate) fn cleanup_ui(&mut self, ctx: &egui::Context) {
        if let Some(mut w) = self.cleanup.take() {
            if w.show(ctx, &mut self.ws) {
                self.cleanup = Some(w);
            } else {
                // (What was deleted is gone from the lists and the pictures; leaving goes on.)
                self.cleanup_closed(w);
            }
        }
    }

    /// Whether something is being asked before the project is left (unsaved changes, the clean-up).
    pub fn leaving_asks(&self) -> bool {
        self.leaving.is_some() || self.cleanup.as_ref().is_some_and(|w| w.then.is_some())
    }

    /// `leave`: what is asked (`-|quit|close|open|new`); `leave save|discard|stay` answers.
    pub fn leave_word(&mut self, args: &[String]) -> String {
        let answer = match args.first().map(String::as_str) {
            None => return self.leaving.as_ref().map_or("-", Leaving::word).to_string(),
            Some("save") => Some(true),
            Some("discard") => Some(false),
            Some("stay") => None,
            Some(other) => return format!("leave {other}: save, discard, stay"),
        };
        match self.leave_answer(answer) {
            Ok(()) => format!("{} said={}", self.leaving.as_ref().map_or("-", Leaving::word), self.ws.status.0),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *There are changes that aren't saved*, while leaving waits for its answer.
    pub(crate) fn leaving_ui(&mut self, ctx: &egui::Context) {
        let Some(what) = &self.leaving else { return };
        let doing = what.doing();
        let mut answer = None;
        // (Nothing else is clicked meanwhile; Escape or a click beside it is *Stay*.)
        let modal = egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Unsaved changes");
            ui.label("There are changes that aren't saved.");
            ui.label(format!("Save them before you {doing}?"));
            ui.weak("Renames and fixes across the project (a new id, Use another…) were written at once: they stay either way; Undo takes them back.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Save and go on").on_hover_text(format!("Saves everything, then does what you asked: {doing}")).clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Don't save").on_hover_text(format!("What isn't saved is lost (renames and fixes across the project were written at once): {doing}")).clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Stay").on_hover_text("Back to work: nothing is saved, nothing is lost").clicked() {
                    answer = Some(None);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(None);
        }
        if let Some(save) = answer {
            if let Err(e) = self.leave_answer(save) {
                self.ws.set_status(e);
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::changed;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::refactor::RefKind;

    fn name_on_disk(dir: &std::path::Path) -> String {
        rustpg_engine::project::Project::load(dir).unwrap().config.name
    }

    fn harness(shell: Shell) -> Harness<'static, Shell> {
        Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut Shell| {
                s.leaving_ui(ui.ctx());
                s.cleanup_ui(ui.ctx());
            },
            shell,
        )
    }

    #[test]
    fn leaving_with_unsaved_changes_asks_and_each_answer_does_what_it_says() {
        let base = std::env::temp_dir().join(format!("rustpg-leaving-{}", std::process::id()));
        // (The editor's settings are the test's own.)
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        let before = name_on_disk(&dir);
        // Stay: nothing saved, nothing dropped.
        shell.leave(Leaving::Close);
        assert_eq!(shell.leave_word(&[]), "close");
        let mut h = harness(shell);
        h.run();
        h.get_by_label("There are changes that aren't saved.");
        h.get_by_label("Stay").click();
        h.run();
        assert!(h.state().leaving.is_none() && h.state().ws.project_open && h.state().unsaved());
        // Don't save: the project is closed and its files are as they were.
        h.state_mut().leave(Leaving::Close);
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert!(!h.state().ws.project_open && !h.state().unsaved());
        assert_eq!(name_on_disk(&dir), before);
        // Save and go on: written, then closed.
        let mut h = harness(changed(&dir));
        h.state_mut().leave(Leaving::Close);
        h.run();
        h.get_by_label("Save and go on").click();
        h.run();
        assert!(!h.state().ws.project_open);
        assert_eq!(name_on_disk(&dir), "Changed");
        // Quitting: answered, the window may close; nothing is asked when all is saved.
        let mut h = harness(changed(&dir));
        h.state_mut().leave(Leaving::Quit);
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert!(h.state().quit_now && h.state().ws.project_open);
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.leave(Leaving::Close);
        assert!(shell.leaving.is_none() && !shell.ws.project_open, "saved: closed at once");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_clean_up_is_offered_once_on_leaving_and_keep_all_is_not_asked_again() {
        let base = std::env::temp_dir().join(format!("rustpg-leaving-cleanup-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        // Sounds nothing plays (enough to be worth asking about), saved with the rest.
        let sounds = |shell: &mut Shell, name: &str| {
            for k in 0..editor_core::cleanup::OFFER_FROM {
                let file = base.join(format!("{name}_{k}.ogg"));
                std::fs::write(&file, b"OggS").unwrap();
                shell.ws.make_from_file(RefKind::Sound, &file, &format!("{name} {k}")).unwrap();
            }
            shell.ws.history_frame(None);
            shell.ws.save_all().unwrap();
        };
        sounds(&mut shell, "old_bell");
        // A project made in this window isn't offered the clean-up when it is left.
        shell.made_here = Some(shell.ws.project_location());
        shell.leave(Leaving::Close);
        assert_eq!(shell.cleanup_word(&[]), "closed", "made here: not offered");
        assert!(!shell.ws.project_open, "closed at once");
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        // Closing: the clean-up first, then the project is closed.
        shell.leave(Leaving::Close);
        let n = editor_core::cleanup::OFFER_FROM;
        assert!(shell.cleanup_word(&[]).starts_with(&format!("{n}/{n}:leaving\n[cleanup] x sound:old_bell_0 1 KB sounds/old_bell_0.ogg")), "{}", shell.cleanup_word(&[]));
        let mut h = harness(shell);
        h.run();
        h.get_by_label("Before you go: this project has files nothing uses.");
        h.get_by_label("Keep all").click();
        h.run();
        assert!(h.state().cleanup.is_none() && !h.state().ws.project_open, "kept, then closed");
        // Opened again and closed: not asked again.
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        shell.leave(Leaving::Close);
        assert!(shell.cleanup.is_none() && !shell.ws.project_open);
        // Unsaved changes are asked about first, the clean-up after: a second sound, unsaved name.
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        sounds(&mut shell, "old_horn");
        shell.ws.project.config.name = "Dropped".into();
        shell.ws.defs_dirty = true;
        shell.leave(Leaving::Quit);
        assert_eq!(shell.leave_word(&[]), "quit");
        assert!(shell.leave_word(&["discard".into()]).starts_with("- "));
        assert!(shell.cleanup_word(&[]).starts_with(&format!("{n}/{n}:leaving")), "offered after the answer");
        assert!(!shell.quit_now, "not yet");
        // Deleted: then the editor may quit.
        assert_eq!(shell.cleanup_word(&["delete".into()]), "closed");
        assert!(shell.quit_now && !dir.join("sounds/old_horn_0.ogg").exists());
        assert_eq!(rustpg_engine::project::Project::load(&dir).unwrap().config.name, "Changed", "the dropped name wasn't written");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
