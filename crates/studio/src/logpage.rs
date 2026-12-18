//! The Log tab: what the window's commands did and said this session (`Shell::log`), newest
//! first, with a filter and *Copy*. Paths are said with the home folder as `~`, as the status line
//! and the toasts say them; the editor's terminal lines (`[editor] …`) keep the full paths, for bug
//! reports.

use eframe::egui;
use editor_core::Workspace;

#[derive(Default)]
pub struct LogPage {
    /// Only the lines with this in them (any case; "" = every line).
    pub filter: String,
    /// The lines last copied (*Copy*), for the script's status.
    copied: usize,
}

impl LogPage {
    /// The lines shown: newest first, those with the filter in them, paths said as `~/…`.
    pub fn lines(&self, log: &[String]) -> Vec<String> {
        let want = self.filter.trim().to_lowercase();
        log.iter().rev().map(|l| editor_core::files::said_text(l)).filter(|l| want.is_empty() || l.to_lowercase().contains(&want)).collect()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, _ws: &Workspace, log: &[String]) {
        let shown = self.lines(log);
        ui.horizontal(|ui| {
            let label = ui.label("Filter");
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("words in a line").desired_width(220.0)).labelled_by(label.id);
            if ui.add_enabled(!self.filter.is_empty(), egui::Button::new("Clear filter")).clicked() {
                self.filter.clear();
            }
            if ui.add_enabled(!shown.is_empty(), egui::Button::new("Copy")).on_hover_text("Copies the lines shown, newest first").clicked() {
                ui.ctx().copy_text(shown.join("\n"));
                self.copied = shown.len();
            }
            ui.weak(format!("{} of {} lines", shown.len(), log.len()));
        });
        ui.separator();
        if log.is_empty() {
            ui.weak("Nothing yet. What the commands of this window do and say shows here, newest first.");
            return;
        }
        if shown.is_empty() {
            ui.weak("No line has these words.");
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ui.text_style_height(&egui::TextStyle::Body), shown.len(), |ui, rows| {
            for l in &shown[rows] {
                if l.contains(": failed: ") {
                    ui.colored_label(ui.visuals().error_fg_color, l);
                } else {
                    ui.label(l);
                }
            }
        });
    }

    /// The script's line: `lines=N shown=N filter=TEXT|- copied=N newest=LINE|-`.
    pub fn status(&self, log: &[String]) -> String {
        let shown = self.lines(log);
        let filter = if self.filter.is_empty() { "-" } else { self.filter.as_str() };
        format!("lines={} shown={} filter={filter} copied={} newest={}", log.len(), shown.len(), self.copied, shown.first().map_or("-", String::as_str))
    }

    /// The script's words: `filter TEXT…|-` (`-`: every line), `copy` (as *Copy*: the lines
    /// shown go to the clipboard).
    pub fn word(&mut self, ctx: &egui::Context, log: &[String], args: &[String]) -> Result<(), String> {
        match args.first().map(String::as_str) {
            None | Some("open") => Ok(()),
            Some("filter") => {
                self.filter = if args.get(1).is_some_and(|a| a == "-") { String::new() } else { args[1..].join(" ") };
                Ok(())
            }
            Some("copy") => {
                let shown = self.lines(log);
                ctx.copy_text(shown.join("\n"));
                self.copied = shown.len();
                Ok(())
            }
            Some(other) => Err(format!("no log word {other}: open, filter TEXT|-, copy")),
        }
    }
}

/// `log [open|filter TEXT|-|copy]`: the Log tab opened in front, then the words; prints its status.
pub fn script_word(shell: &mut crate::shell::Shell, ctx: &egui::Context, args: &[String]) -> String {
    shell.show_tab(crate::shell::Tab::Log);
    match shell.pages.log.word(ctx, &shell.log, args) {
        Ok(()) => shell.pages.log.status(&shell.log),
        Err(e) => format!("failed: {e}"),
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    struct State {
        page: LogPage,
        ws: Workspace,
        log: Vec<String>,
    }

    #[test]
    fn the_log_shows_the_newest_first_filters_and_says_the_home_as_a_tilde() {
        let dir = std::env::temp_dir().join(format!("rustpg-logpage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        // (A test binary's home is a folder of its own: `paths::under_test`.)
        let home = rustpg_engine::paths::home().expect("a home folder");
        let log = vec!["map.open village: Opened village".to_string(), format!("file.export {}/games/out: failed: no runner", home.display()), "edit.undo: Undid Placed a chest".to_string()];
        let state = State { page: LogPage::default(), ws, log };
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 400.0)).build_ui_state(|ui, s: &mut State| s.page.show(ui, &s.ws, &s.log), state);
        h.run();
        // Newest first; the home folder said as `~` (not on Windows, where `~` means nothing to people: `files::said_home`).
        let export = if cfg!(windows) { h.state().log[1].clone() } else { "file.export ~/games/out: failed: no runner".to_string() };
        assert_eq!(h.state().page.lines(&h.state().log), vec!["edit.undo: Undid Placed a chest".to_string(), export.clone(), "map.open village: Opened village".into()]);
        h.get_by_label(export.as_str());
        // Typed into the filter: only the lines with those words.
        h.get_by_label("Filter").click();
        h.run();
        h.get_by_label("Filter").type_text("OPENED");
        h.run_steps(3);
        assert_eq!(h.state().page.status(&h.state().log), "lines=3 shown=1 filter=OPENED copied=0 newest=map.open village: Opened village");
        assert!(h.query_by_label("edit.undo: Undid Placed a chest").is_none());
        h.get_by_label("Clear filter").click();
        h.run_steps(3);
        assert_eq!(h.state().page.lines(&h.state().log).len(), 3);
        h.get_by_label("Copy").click();
        h.run_steps(2);
        assert!(h.state().page.status(&h.state().log).contains("copied=3"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
