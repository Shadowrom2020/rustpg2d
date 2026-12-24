//! The Problems panel: what the project check found, by where it is, each with the way there and what mends it.

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use crate::menus::name_menu;
use crate::shell::{count_of, lower, plural, Ask, PlayFrom, Tab, Viewer};

/// How the Problems tab mends something that is named but doesn't exist.
enum Fix {
    /// An empty one under that id.
    Create,
    /// The asset library's one of that id.
    Library,
    /// Another one that exists, named instead everywhere.
    Another(String),
}

impl Viewer<'_> {
    pub(crate) fn problems(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Check the project").clicked() {
                self.asks.push(Ask::Run("check.problems".into()));
            }
            let (e, w) = self.ws.problems.counts();
            ui.label(if self.ws.problems.status() == "-" { "Not checked yet".to_string() } else { format!("{}, {}", count_of(e, "error"), count_of(w, "warning")) });
        });
        // (Checking everything takes a moment: it is done when asked, and what changed since
        // the last check is said, its list dimmed.)
        let outdated = self.ws.problems.built && self.ws.problems.stale;
        if outdated {
            ui.horizontal(|ui| {
                ui.label("The project changed since this check.");
                if ui.button("Check again").clicked() {
                    self.asks.push(Ask::Run("check.problems".into()));
                }
            });
        }
        ui.separator();
        if outdated {
            ui.multiply_opacity(0.5);
        }
        // Nothing listed: why, and what to do.
        if self.ws.problems.list.is_empty() {
            if self.ws.problems.status() == "-" {
                ui.weak("The check looks through everything for what players would run into: a door that leads nowhere, a quest nobody gives, a script that doesn't compile. What it finds is listed here, each with the way to its place.");
            } else {
                ui.label("Nothing was found: the check has nothing to say against this game.");
                ui.weak("It looks for what is broken, not for what is missing in the story: play it too.");
                if ui.button("Play").clicked() {
                    self.asks.push(Ask::Play(PlayFrom::Title));
                }
            }
            return;
        }
        // (What the library has is only known once it is read: when something is missing.)
        if self.ws.problems.list.iter().any(|p| p.missing().is_some()) {
            self.ws.lib.ensure_loaded();
        }
        // (A plugin too new for this engine: the library may have one it runs.)
        let library_apis = if self.ws.problems.list.iter().any(|p| p.text.contains("needs script API")) { self.ws.library_plugin_apis() } else { Vec::new() };
        let mut quick: Option<editor_core::problems::QuickFix> = None;
        let (mut go, mut fix, mut choose, mut unfold) = (None, None, None, None);
        let groups = self.ws.problems.groups();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Errors first, then warnings, each by where they are, with how many; many of a kind
            // are folded after the first ones.
            for (sev, area, of, folded) in groups {
                let total = of.len() + folded.iter().map(|(_, n)| n).sum::<usize>();
                let what = match (sev, total) {
                    (editor_core::problems::Severity::Error, 1) => "1 error".to_string(),
                    (editor_core::problems::Severity::Error, n) => format!("{n} errors"),
                    (_, 1) => "1 warning".to_string(),
                    (_, n) => format!("{n} warnings"),
                };
                egui::CollapsingHeader::new(format!("{}: {what}", area.label())).id_salt(("problems of", area.name(), sev.name())).default_open(true).show(ui, |ui| {
                    for p in of {
                        ui.horizontal_wrapped(|ui| {
                            let color = if p.severity == editor_core::problems::Severity::Error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                            ui.colored_label(color, p.severity.name());
                            if ui.link(&p.place).on_hover_text("Go there").clicked() {
                                go = Some(p.target.clone());
                            }
                            // (Paths in it with the home folder as `~`, as the status line says them.)
                            ui.label(editor_core::files::said_text(&p.text));
                            // A broken reference: what is missing can be made, or taken from the library.
                            if let Some((kind, id)) = p.missing().filter(|(k, _)| k.is_def()) {
                                let what = lower(kind.label());
                                if self.ws.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, &id)) && ui.small_button("Take it from the library").on_hover_text(format!("The library has a {what} \"{id}\": it comes with what it needs")).clicked() {
                                    fix = Some((kind, id.clone(), Fix::Library));
                                }
                                if ui.small_button("Create it").on_hover_text(format!("Makes an empty {what} \"{id}\" and opens it to fill in")).clicked() {
                                    fix = Some((kind, id.clone(), Fix::Create));
                                }
                                // One that exists instead, everywhere the missing one is named.
                                let known: Vec<String> = self.lists.iter().find(|(k, _)| *k == kind).map_or(Vec::new(), |(_, l)| l.iter().map(|(i, _)| i.clone()).collect());
                                if !known.is_empty() {
                                    let picked = ui.push_id(("use another", &p.place, &id), |ui| name_menu(ui, "Use another…", &format!("Search the {}", lower(&plural(kind.label()))), &known, None)).inner;
                                    if let Some(to) = picked {
                                        fix = Some((kind, id, Fix::Another(to)));
                                    }
                                }
                            }
                            // A fix of one step (a spawn point added, a plugin switched off).
                            for q in p.quick_fixes(&library_apis) {
                                if ui.small_button(q.label()).on_hover_text(q.help()).clicked() {
                                    quick = Some(q);
                                }
                            }
                            // A setting to choose (the player character, the start map): from the
                            // project's own.
                            if let Some(c) = p.choice() {
                                let known: Vec<String> = match c.kind() {
                                    RefKind::Map => self.ws.maps.clone(),
                                    k => self.lists.iter().find(|(l, _)| *l == k).map_or(Vec::new(), |(_, l)| l.iter().map(|(i, _)| i.clone()).collect()),
                                };
                                if known.is_empty() {
                                    ui.weak(format!("(the project has no {} to choose yet)", lower(&plural(c.kind().label()))));
                                } else if let Some(to) = ui.push_id(("choose one", &p.text), |ui| name_menu(ui, "Choose one…", &format!("Search the {}", lower(&plural(c.kind().label()))), &known, None)).inner {
                                    choose = Some((c, to));
                                }
                            }
                        });
                    }
                    for (kind, n) in &folded {
                        if ui.push_id(("unfold", kind), |ui| ui.small_button(format!("and {n} more of this kind"))).inner.on_hover_text("Shows them all").clicked() {
                            unfold = Some(kind.clone());
                        }
                    }
                });
            }
        });
        if let Some(kind) = unfold {
            self.ws.problems.unfolded.insert(kind);
        }
        if let Some(target) = go {
            self.go(&target);
        }
        if let Some(q) = quick {
            match self.ws.quick_fix(&q) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => crate::toasts::refuse(format!("Not fixed: {e}")),
            }
        }
        if let Some((c, to)) = choose {
            match self.ws.choose_setting(c, &to) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => {
                    crate::toasts::refuse(format!("Not fixed: {e}"));
                    self.ws.set_status(format!("Not fixed: {e}"));
                }
            }
        }
        if let Some((kind, id, how)) = fix {
            let (r, open) = match &how {
                Fix::Library => (self.ws.add_missing_from_library(kind, &id), Some(id.clone())),
                Fix::Create => (self.ws.create_missing(kind, &id), Some(id.clone())),
                // (Everything that named the missing one names this one: nothing new to open.)
                Fix::Another(to) => (self.ws.use_another(kind, &id, to), None),
            };
            match r {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                    self.asks.extend(open.map(|id| Ask::Open(Tab::Def(kind, id))));
                }
                Err(e) => {
                    crate::toasts::refuse(format!("Not fixed: {e}"));
                    self.ws.set_status(format!("Not fixed: {e}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::Shell;
    use crate::shell::ui_tests::{changed, window};
    use editor_core::search::Target;
    use editor_core::{Gpu, Workspace};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn the_problems_list_says_when_the_project_changed_since_its_check() {
        let base = std::env::temp_dir().join(format!("rustpg-problems-outdated-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.ws.project.config.start_map = "nowhere".into();
        shell.ws.history_frame(None);
        // (The whole window: egui_dock's splitters have no names of their own. The Problems tab
        // is shown below the documents.)
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        h.state_mut().run("check.problems").unwrap();
        h.run_steps(2);
        let start_map = |h: &Harness<Shell>| h.state().ws.problems.list.iter().any(|p| p.choice() == Some(editor_core::problems::Choice::StartMap));
        assert!(start_map(&h), "{:?}", h.state().ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert!(h.query_by_label("The project changed since this check.").is_none());
        // Mended by hand (not with the list's buttons): the list says it may be out of date.
        h.state_mut().set_setting("/start_map", "\"start\"").unwrap();
        h.run();
        h.get_by_label("The project changed since this check.");
        assert!(start_map(&h), "listed until checked again");
        h.get_by_label("Check again").click();
        h.run_steps(2);
        assert!(!start_map(&h) && h.query_by_label("The project changed since this check.").is_none());
        // A fix from the list checks again by itself: nothing said.
        h.state_mut().set_setting("/start_map", "\"nowhere\"").unwrap();
        h.state_mut().run("check.problems").unwrap();
        h.run();
        h.state_mut().ws.choose_setting(editor_core::problems::Choice::StartMap, "start").unwrap();
        h.run_steps(2);
        assert!(!start_map(&h) && h.query_by_label("The project changed since this check.").is_none());
        // An undo is a change too.
        h.state_mut().run("edit.undo").unwrap();
        h.run();
        h.get_by_label("The project changed since this check.");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// The Problems list writes the home folder as `~` in what it found, as the status line does
    /// (the problem itself keeps the path: agents read it).
    #[test]
    fn the_problems_list_writes_the_home_folder_as_a_tilde() {
        if cfg!(windows) {
            return;
        }
        let base = std::env::temp_dir().join(format!("rustpg-tilde-problems-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let game = rustpg_engine::paths::home().unwrap().join("rustpg").join("tilde_problems");
        let _ = std::fs::remove_dir_all(&game);
        editor_core::files::create_project(&game).unwrap();
        let mut h = window(Shell::around(Workspace::new(game.clone(), Gpu::No).unwrap(), Default::default()));
        h.run();
        h.state_mut().run("check.problems").unwrap();
        let text = format!("can't read {}", game.join("models/broken.glb").display());
        let problem = editor_core::problems::Problem { severity: editor_core::problems::Severity::Error, area: editor_core::problems::Area::Project, place: "model broken".into(), text: text.clone(), target: Target::Def(RefKind::Model, "broken".into()) };
        h.state_mut().ws.problems.list.push(problem);
        h.run_steps(2);
        h.get_by_label("can't read ~/rustpg/tilde_problems/models/broken.glb");
        assert!(h.query_by_label(&text).is_none());
        assert_eq!(h.state().ws.problems.list.last().unwrap().text, text);
        drop(h);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&game);
        let _ = std::fs::remove_dir_all(base);
    }
}
