//! The Overview: what the project is and holds, how to go on with it, the documents worked on last, the notes; without a
//! project the home screen (`homepage.rs`).

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use crate::shell::{count_of, lower, said_path, tab_named, Ask, Tab, Viewer};

impl Viewer<'_> {
    pub(crate) fn overview(&mut self, ui: &mut egui::Ui) {
        if !self.ws.project_open {
            ui.heading("R(ust)PG Studio");
            if !self.ws.status.0.is_empty() {
                ui.weak(&self.ws.status.0);
            }
            ui.add_space(8.0);
            self.news_banner(ui);
            self.home(ui);
            self.learn(ui);
            return;
        }
        self.news_banner(ui);
        let cfg = &self.ws.project.config;
        ui.heading(&cfg.name);
        ui.weak(said_path(&self.ws.project_location()));
        if let Some(saves) = self.ws.play_saves() {
            ui.weak(format!("Play-tests save in {}", said_path(&saves))).on_hover_text("The games saved while you play it here (F5, Own window), and the log of its own window. They are no part of the project file");
        }
        ui.add_space(8.0);
        ui.strong("Learn by doing");
        ui.weak("Three short tours through the editor: each shows its steps and points at what to click.");
        if let Some(k) = self.pages.tour.offer(ui, self.ws) {
            self.pages.tour.start(self.ws, k);
        }
        ui.add_space(8.0);
        ui.strong("To a playable game");
        let db = &self.ws.project.db;
        let (errors, _) = self.ws.problems.counts();
        let steps: [(&str, bool); 5] = [
            ("A map to start on", self.ws.maps.contains(&cfg.start_map)),
            ("A hero", !cfg.player.is_empty() && db.character(&cfg.player).is_some()),
            ("Somebody to talk to", db.characters.len() > 1),
            ("A quest", !db.quests.is_empty()),
            ("No errors in the project check", self.ws.problems.status() != "-" && errors == 0),
        ];
        // (What is still to do leads to where it is done.)
        let hero_page = editor_core::schema::PAGES.iter().map(|(title, ..)| *title).find(|t| *t == "Hero & party");
        for (k, (text, done)) in steps.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(if done { "[x]" } else { "[ ]" });
                if done {
                    ui.label(text);
                    return;
                }
                let (how, tip) = match k {
                    0 => ("Game", "The Game page names the map the game starts on"),
                    1 => ("Hero & party", "The Hero & party page names the player's character: one of the project's characters (the asset library has heroes to start from)"),
                    2 => ("Asset library", "Ready-made characters to add, or New… makes one"),
                    3 => ("New quest", "A quest with its steps and rewards"),
                    _ => ("Check the project", "Looks for what players would run into"),
                };
                // (Named as what is still to do: a tour of the same name is offered above.)
                let r = ui.link(text).on_hover_text(tip);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Still to do: {text}")));
                if r.clicked() {
                    match k {
                        0 => self.asks.push(Ask::Open(Tab::Settings("Game"))),
                        1 => self.asks.extend(hero_page.map(|p| Ask::Open(Tab::Settings(p)))),
                        2 => self.asks.push(Ask::Library(Some(RefKind::Character))),
                        3 => self.asks.push(Ask::New(Some(RefKind::Quest))),
                        _ => {
                            self.asks.push(Ask::Run("check.problems".into()));
                            self.asks.push(Ask::Open(Tab::Problems));
                        }
                    }
                }
                ui.weak(how);
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // (Named apart from the Play menu and the Problems tab's own button.)
            let play = ui.button("Play");
            play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Play the game"));
            if play.clicked() {
                self.asks.push(Ask::Open(Tab::Play));
            }
            let check = ui.button("Check the project");
            check.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Check the project and list the problems"));
            if check.clicked() {
                self.asks.push(Ask::Run("check.problems".into()));
                self.asks.push(Ask::Open(Tab::Problems));
            }
        });
        // What was worked on last (kept with the project), and the notes on its assets.
        let recent: Vec<Tab> = self.recent.iter().filter_map(|n| tab_named(self.ws, n)).collect();
        if !recent.is_empty() {
            ui.add_space(8.0);
            ui.strong("Last worked on");
            ui.horizontal_wrapped(|ui| {
                for tab in recent {
                    let title = tab.title(self.ws);
                    let r = ui.link(&title);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Worked on last: {title}")));
                    if r.clicked() {
                        self.asks.push(Ask::Open(tab));
                    }
                }
            });
        }
        let notes: Vec<(RefKind, String, String)> = self
            .ws
            .meta
            .assets
            .iter()
            .filter(|(_, m)| !m.notes.trim().is_empty())
            .filter_map(|(key, m)| {
                let (kind, id) = key.split_once(':')?;
                let kind = RefKind::parse(kind)?;
                (kind == RefKind::Map && self.ws.maps.iter().any(|x| x == id) || self.ws.project.db.has(kind, id)).then(|| (kind, id.to_string(), m.notes.trim().to_string()))
            })
            .collect();
        if !notes.is_empty() {
            ui.add_space(8.0);
            ui.strong("Notes");
            for (kind, id, text) in notes {
                ui.horizontal(|ui| {
                    let r = ui.link(format!("{}: {id}", kind.label()));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Notes of {} {id}", lower(kind.label()))));
                    if r.clicked() {
                        self.asks.push(Ask::Open(if kind == RefKind::Map { Tab::Map(id.clone()) } else { Tab::Def(kind, id.clone()) }));
                    }
                    let first = text.lines().next().unwrap_or_default().to_string();
                    let more = text.lines().count() > 1;
                    ui.add(egui::Label::new(if more { format!("{first} …") } else { first }).truncate()).on_hover_text(&text);
                });
            }
        }
        // Where ready-made assets are: the asset library, with the ways to it.
        ui.add_space(8.0);
        ui.strong("Ready-made assets");
        ui.horizontal_wrapped(|ui| {
            ui.label("The asset library holds characters and monsters, props, items, spells, sounds and more, to take into this game many at once (all the spells of level 3, say).");
            let r = ui.link("Open the asset library");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Open the asset library"));
            if r.clicked() {
                self.asks.push(Ask::Library(None));
            }
        });
        let key = self.prefs.key("assets.library");
        ui.weak(format!("Also Assets › Asset library{}, From the library… at the top of the Project browser, and Add from the library… on each kind's page.", if key.is_empty() { String::new() } else { format!(" ({key})") }));
        ui.add_space(8.0);
        ui.strong("In this project");
        ui.label(count_of(self.ws.maps.len(), RefKind::Map.label()));
        for (kind, list) in self.lists {
            if !list.is_empty() {
                ui.label(count_of(list.len(), kind.label()));
            }
        }
        // Other projects: another one in this window, or none.
        ui.add_space(8.0);
        egui::CollapsingHeader::new("Another project").id_salt("home").default_open(false).show(ui, |ui| {
            if ui.button("Close this project").on_hover_text("Back to the start, with no project open").clicked() {
                self.asks.push(Ask::CloseProject);
            }
            ui.add_space(6.0);
            self.home(ui);
        });
    }

    /// After an update: this editor is newer than the one that ran here last.
    fn news_banner(&mut self, ui: &mut egui::Ui) {
        if !*self.news {
            return;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("The editor was updated to {}.", editor_core::manual::VERSION));
                if ui.button("What's new").on_hover_text("What changed, in the Help tab (it stays there to read later)").clicked() {
                    self.asks.push(Ask::News);
                }
                if ui.small_button("Not now").on_hover_text("Puts this away. What's new stays at the end of the Help tab's chapters.").clicked() {
                    self.asks.push(Ask::NewsSeen);
                }
            });
        });
        ui.add_space(8.0);
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::{changed, front, keep_layout, kept, window, Shell};
    use editor_core::{Gpu, Workspace};
    use egui_kittest::kittest::{NodeT, Queryable};

    #[test]
    fn no_two_controls_of_the_overview_share_a_name_and_menus_are_named_by_their_titles() {
        let base = std::env::temp_dir().join(format!("rustpg-overview-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let mut h = window(Shell::around(Workspace::new(dir, Gpu::No).unwrap(), Default::default()));
        h.run_steps(2);
        // (A new game: its checklist still wants a quest, and a tour of that name is offered.)
        h.get_by_label("Still to do: A quest");
        // Every usable control's name once. Left aside: egui_dock's own buttons (one per tab and
        // panel) and the Project browser's groups, named as the page in them (Game, Rules, World).
        let aside = ["Close tab", "Collapse leaf", "Close all tabs", "Game", "Rules", "World", "Overview"];
        let mut seen = std::collections::HashMap::<String, usize>::new();
        for n in h.query_all(egui_kittest::kittest::By::new().predicate(|n| {
            use egui::accesskit::Role as R;
            !n.is_disabled() && matches!(n.role(), R::Button | R::Link | R::CheckBox | R::TextInput | R::ComboBox | R::Tab | R::RadioButton | R::Slider | R::SpinButton)
        })) {
            if let Some(name) = n.accesskit_node().label().filter(|l| !aside.contains(&l.as_str())) {
                *seen.entry(name).or_default() += 1;
            }
        }
        let doubles: Vec<&String> = seen.iter().filter(|(_, n)| **n > 1).map(|(name, _)| name).collect();
        assert!(doubles.is_empty(), "named twice: {doubles:?}");
        assert!(seen.contains_key("Play the game") && seen.contains_key("Check the project and list the problems"), "{seen:?}");
        // A menu's entries are named by their titles; the shortcut beside is not part of it.
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Save all");
        assert!(h.query_all_by_label_contains("Ctrl+S").next().is_none(), "the shortcut shows, but isn't in the name");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_overview_lists_the_documents_worked_on_last_and_the_notes() {
        let base = std::env::temp_dir().join(format!("rustpg-overview-recent-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.layout = crate::layout::Keeper::restored();
        shell.run("defs.new item lantern").unwrap();
        shell.ws.meta_edit(RefKind::Item, "lantern", |m| m.notes = "Brighter at night\nfor the mine".into());
        shell.save_scripts();
        shell.ws.save_all().unwrap();
        let mut h = window(shell);
        h.run();
        for t in [Tab::World, Tab::Map("start".into())] {
            h.state_mut().show_tab(t);
            h.run_steps(3);
        }
        h.state_mut().show_tab(Tab::Overview);
        h.run_steps(2);
        // Newest first; the item made opened its tab, so it was worked on too.
        assert_eq!(h.state().layout.recent()[..3], ["map:start".to_string(), "world".into(), "def:item:lantern".into()]);
        h.get_by_label("Worked on last: World");
        h.get_by_label("Notes of item lantern").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Def(RefKind::Item, "lantern".into())));
        // Kept with the project: listed again when it is opened again.
        keep_layout(&mut h);
        let again = kept(&dir);
        assert!(again.layout.recent().contains(&"map:start".to_string()), "{:?}", again.layout.recent());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
