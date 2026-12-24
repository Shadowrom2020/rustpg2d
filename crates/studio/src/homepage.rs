//! The home screen: a new game, a project opened by where it is, the ones worked on lately, the way to the manual and the
//! asset library. With a project open its first part is the Overview's last section.

use std::path::PathBuf;

use eframe::egui;

use crate::shell::{said_path, Ask, Tab, Viewer};

/// What is typed on the home screen.
#[derive(Default)]
pub struct Home {
    /// *A new game*: its name and what is asked about it.
    new: editor_core::library::NewGame,
    /// Where the new project goes (filled in from its name until it is typed).
    new_at: String,
    new_at_typed: bool,
    open_path: String,
    /// The projects' pictures, as shown.
    pictures: crate::pictures::Shown,
}

impl Viewer<'_> {
    /// The home screen: a new project, one opened by where it is, the ones worked on lately.
    /// With a project open it is the Overview's last section.
    pub(crate) fn home(&mut self, ui: &mut egui::Ui) {
        let h = &mut *self.home;
        ui.strong("A new game");
        ui.horizontal(|ui| {
            let l = ui.label("Its name");
            ui.add(egui::TextEdit::singleline(&mut h.new.name).hint_text("My game").desired_width(220.0)).labelled_by(l.id);
        });
        // Where it goes: beside the others, named after it, until another place is typed.
        if !h.new_at_typed {
            let base = rustpg_engine::paths::home().map(|d| d.join("rustpg")).unwrap_or_default();
            let slug = rustpg_engine::release::slug(if h.new.name.trim().is_empty() { "my-game" } else { h.new.name.trim() });
            let file = if editor_core::project_file::folders_allowed() { slug } else { format!("{slug}.{}", editor_core::project_file::EXT) };
            h.new_at = said_path(&base.join(file));
        }
        ui.horizontal(|ui| {
            let l = ui.label("Kept in");
            if ui.add(egui::TextEdit::singleline(&mut h.new_at).desired_width(520.0)).labelled_by(l.id).changed() {
                h.new_at_typed = true;
            }
            // A project file is asked for by its name; a project folder by the folder it goes into.
            let folders = editor_core::project_file::folders_allowed();
            let at = editor_core::files::typed_path(&h.new_at);
            let offered = at.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let want = || if folders { crate::pick::Want::Folder } else { crate::pick::Want::Save("R(ust)PG project", editor_core::project_file::EXT, offered.clone()) };
            if let Some(picked) = crate::pick::browse(ui, crate::pick::Key::NewProject, "Browse…", if folders { "The folder the new game's folder goes into" } else { "Where the new game is kept" }, want, at.parent().map(PathBuf::from)) {
                let picked = if folders {
                    picked.join(&offered)
                } else if picked.extension().is_none() {
                    picked.with_extension(editor_core::project_file::EXT)
                } else {
                    picked
                };
                h.new_at = picked.display().to_string();
                h.new_at_typed = true;
            }
        });
        // What the 0.35 wizard also asked; each is a setting later (Hero & party, a map's size).
        ui.checkbox(&mut h.new.basics, "Start with the basics from the asset library").on_hover_text("Ground to paint with (grass, dirt, water, cobblestone…), forest and rock scatter sets, a wall and a fence, a hero who is the player's character (a level 1 fighter), a few items and props, grass on the first map: Play works at once. Off: an empty project, everything of your own.");
        ui.checkbox(&mut h.new.creator, "Players make their own character").on_hover_text("A new game starts in the character creator: name, look, race, class, abilities. Off: the game starts with the hero as made here. (Hero & party, later)");
        ui.horizontal(|ui| {
            use rustpg_engine::project::SexChoice;
            ui.label("The hero").on_hover_text("Whether the hero is a man or a woman (Hero & party, later)");
            for (sex, label, hover) in [
                (SexChoice::Both, "Chosen by the player", "In the character creator; without it the hero is male"),
                (SexChoice::Male, "Always male", "Every player's hero is a man"),
                (SexChoice::Female, "Always female", "Every player's hero is a woman: with the basics, the hero has the heroine's figure"),
            ] {
                if ui.radio(h.new.sex == sex, label).on_hover_text(hover).clicked() {
                    h.new.sex = sex;
                }
            }
            if h.new.sex == SexChoice::Both && !h.new.creator {
                ui.weak("(male, without the creator)");
            }
        });
        ui.horizontal(|ui| {
            let max = rustpg_engine::map::MAX_MAP_SIZE;
            let min = editor_core::library::NewGame::MAP_MIN;
            ui.label("The first map").on_hover_text("Its size in tiles, across and down (a map's Inspector changes it later)");
            ui.add(egui::DragValue::new(&mut h.new.map.0).range(min..=max)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "The first map's width"));
            ui.label("x");
            ui.add(egui::DragValue::new(&mut h.new.map.1).range(min..=max)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "The first map's height"));
            ui.label("tiles");
        });
        let ok = !h.new.name.trim().is_empty() && !h.new_at.trim().is_empty();
        if ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Make it").strong())).on_hover_text("A project with one map to start on and a script file. Everything else comes from the asset library or is made here.").on_disabled_hover_text("Give it a name first").clicked() {
            let game = editor_core::library::NewGame { name: h.new.name.trim().to_string(), ..h.new.clone() };
            self.asks.push(Ask::NewProject(editor_core::files::typed_path(&h.new_at), game));
        }
        ui.add_space(10.0);
        ui.strong("Open a project");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut h.open_path).hint_text("a .rpgproject file, or a project's folder").desired_width(520.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Where the project is"));
            if ui.add_enabled(!h.open_path.trim().is_empty(), egui::Button::new("Open")).clicked() {
                self.asks.push(Ask::OpenProject(PathBuf::from(h.open_path.trim())));
            }
            // Picked in a dialog, it opens at once.
            let start = Some(PathBuf::from(h.open_path.trim())).filter(|p| !p.as_os_str().is_empty()).or_else(|| rustpg_engine::paths::home().map(|d| d.join("rustpg")));
            let file = crate::pick::browse(ui, crate::pick::Key::OpenProject, "Browse…", "Open a project file", || crate::pick::Want::File("R(ust)PG project", &[editor_core::project_file::EXT]), start.clone());
            let folder = crate::pick::browse(ui, crate::pick::Key::OpenFolder, "A folder…", "Open a project's folder (the one with project.ron in it)", || crate::pick::Want::Folder, start);
            if let Some(picked) = file.or(folder) {
                h.open_path = picked.display().to_string();
                self.asks.push(Ask::OpenProject(picked));
            }
        });
        let here = editor_core::project_file::canonical(&self.ws.project_location());
        let recent: Vec<PathBuf> = editor_core::files::recent_projects().into_iter().filter(|p| !self.ws.project_open || *p != here).collect();
        if !recent.is_empty() {
            ui.add_space(6.0);
            ui.weak("Worked on lately");
            for p in recent {
                let name = p.file_stem().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
                ui.horizontal(|ui| {
                    // (Its start map, as it was when it was left last; a blank card before.)
                    let size = egui::vec2(120.0, 68.0);
                    let (rect, card) = ui.allocate_exact_size(size, egui::Sense::click());
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
                    let card = match h.pictures.of(ui.ctx(), &p) {
                        Some(t) => {
                            let s = t.resolution_vec2();
                            let fit = (size.x / s.x).min(size.y / s.y);
                            egui::Image::new(&t).paint_at(ui, egui::Rect::from_center_size(rect.center(), s * fit));
                            card.on_hover_text(format!("Open {name}"))
                        }
                        None => {
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "no picture yet", egui::FontId::proportional(11.0), ui.visuals().weak_text_color());
                            card.on_hover_text("A picture of its start map is made when the project is left or saved")
                        }
                    };
                    card.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Picture of {name}")));
                    if card.clicked() {
                        self.asks.push(Ask::OpenProject(p.clone()));
                    }
                    ui.vertical(|ui| {
                        if ui.link(&name).clicked() {
                            self.asks.push(Ask::OpenProject(p.clone()));
                        }
                        ui.weak(said_path(&p));
                    });
                });
            }
        }
        if let Some(example) = editor_core::files::bundled_example() {
            ui.add_space(6.0);
            if ui.link("The example game").on_hover_text(format!("{}: a small finished game to look into and change (your own copy of it)", said_path(&example))).clicked() {
                match editor_core::files::example_copy() {
                    Ok(copy) => self.asks.push(Ask::OpenProject(copy)),
                    Err(e) => self.ws.set_status(format!("{e:#}")),
                }
            }
        }
    }

    /// The home screen's last part: the manual, what is new in this version, the asset library
    /// with the starter library this editor has. (The tours want a project: the Overview
    /// offers them.)
    pub(crate) fn learn(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong("Learn");
        ui.horizontal_wrapped(|ui| {
            if ui.link("The Creator's Manual").on_hover_text("Every part of the editor and of the game, in the Help tab (F1 opens the part for the tab in front)").clicked() {
                self.asks.push(Ask::Open(Tab::Help));
            }
            ui.add_space(12.0);
            let news = format!("What's new in {}", editor_core::manual::VERSION);
            if ui.link(&news).on_hover_text("What changed in this version of the editor, in the Help tab").clicked() {
                self.asks.push(Ask::News);
            }
            ui.add_space(12.0);
            if ui.link("The asset library").on_hover_text("Ready-made assets to take into a game, the packs installed and where more come from").clicked() {
                self.asks.push(Ask::Open(Tab::Library));
            }
        });
        // (Where its starter library comes from: it fills a new asset library and is updated as a pack.)
        ui.weak(match editor_core::starter::found() {
            Some((_, version)) => format!("This editor has the starter library {version}: the Library tab installs and updates it."),
            None => "This editor has no starter library: the Library tab downloads it.".to_string(),
        });
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::Shell;
    use crate::shell::ui_tests::window;
    use editor_core::Workspace;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    /// The home screen writes the home folder as `~`: *Worked on lately* under a project's name,
    /// the place a new game is *Kept in*, and the status line's messages; the field reads back
    /// as the home folder.
    #[test]
    fn the_home_screen_writes_the_home_folder_as_a_tilde() {
        if cfg!(windows) {
            return;
        }
        let base = std::env::temp_dir().join(format!("rustpg-tilde-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        // (Under test the home folder is a scratch one: `paths::home`.)
        let home = rustpg_engine::paths::home().unwrap();
        let game = home.join("rustpg").join("tilde_game");
        editor_core::files::create_project(&game).unwrap();
        editor_core::files::remember_recent(&game);
        let mut h = window(Shell::around(Workspace::empty(), Default::default()));
        h.run();
        h.get_by_label("~/rustpg/tilde_game");
        let kept = h.get_by_label("Kept in").accesskit_node().value().unwrap_or_default();
        assert!(kept.starts_with("~/rustpg/my-game"), "{kept}");
        assert_eq!(editor_core::files::typed_path(&kept), home.join("rustpg").join(kept.trim_start_matches("~/rustpg/")));
        h.state_mut().ws.set_status(format!("Opened {}", game.display()));
        h.run();
        h.get_by_label("Opened ~/rustpg/tilde_game");
        drop(h);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&game);
        let _ = std::fs::remove_dir_all(base);
    }

    /// *A new game* asks what the 0.35 wizard asked, with the defaults that make what a new game
    /// was before: the basics, no character creator, the player choosing the sex, 40 x 30
    /// tiles. What is chosen goes with *Make it* and the project is made so (here without the
    /// basics: no asset library in a test). The home screen also leads to the manual, what is
    /// new and the asset library.
    #[test]
    fn a_new_game_on_the_home_screen_asks_what_the_wizard_asked() {
        use editor_core::library::NewGame;
        use egui::accesskit::Role;
        use rustpg_engine::project::SexChoice;
        let base = std::env::temp_dir().join(format!("rustpg-home-new-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = Shell::around(Workspace::empty(), Default::default());
        // (Kept in the test's folder, not beside the person's games.)
        let at = base.join("her-game");
        shell.home.new_at = at.display().to_string();
        shell.home.new_at_typed = true;
        // (The home screen is drawn by the dock's viewer; what it asks is kept here.)
        struct S {
            shell: Shell,
            asks: Vec<Ask>,
        }
        let draw = |ui: &mut egui::Ui, s: &mut S| {
            let mut v = s.shell.viewer(None, &mut s.asks, None);
            v.home(ui);
            v.learn(ui);
        };
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(draw, S { shell, asks: Vec::new() });
        h.run();
        assert_eq!(h.state().shell.home.new, NewGame::default());
        assert_eq!((NewGame::default().basics, NewGame::default().creator, NewGame::default().sex, NewGame::default().map), (true, false, SexChoice::Both, (40, 30)));
        h.get_by_label("(male, without the creator)");
        let name = h.get_by_role_and_label(Role::TextInput, "Its name");
        name.focus();
        name.type_text("Her game");
        h.run();
        h.get_by_label("Always female").click();
        h.get_by_label("Players make their own character").click();
        h.get_by_label("Start with the basics from the asset library").click();
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "The first map's width").set_value_accesskit(24.0);
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "The first map's height").set_value_accesskit(16.0);
        h.run();
        assert!(h.query_by_label("(male, without the creator)").is_none());
        h.get_by_label("Make it").click();
        h.run();
        let want = NewGame { name: "Her game".into(), basics: false, sex: SexChoice::Female, creator: true, map: (24, 16) };
        let asked: Vec<(PathBuf, NewGame)> = h.state_mut().asks.drain(..).filter_map(|a| if let Ask::NewProject(p, g) = a { Some((p, g)) } else { None }).collect();
        assert_eq!(asked, [(at.clone(), want.clone())]);
        // Made as asked, and opened.
        h.state_mut().shell.new_project(&at, &want).unwrap();
        let ws = &h.state().shell.ws;
        assert!(ws.project_open && ws.project.config.name == "Her game");
        assert!(ws.project.config.creation.enabled && ws.project.config.creation.sex == SexChoice::Female);
        let map = rustpg_engine::map::io::load(&ws.project.map_path(&ws.project.config.start_map)).unwrap();
        assert_eq!((map.width, map.height), (24, 16));
        // The way on from the home screen.
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(draw, S { shell: Shell::around(Workspace::empty(), Default::default()), asks: Vec::new() });
        h.run();
        h.get_by_label("The Creator's Manual").click();
        h.run();
        h.get_by_label(&format!("What's new in {}", editor_core::manual::VERSION)).click();
        h.run();
        h.get_by_label("The asset library").click();
        h.run();
        let asks: Vec<String> = h.state_mut().asks.drain(..).map(|a| match a {
            Ask::Open(t) => t.name(),
            Ask::News => "news".into(),
            _ => "other".into(),
        }).collect();
        assert_eq!(asks, ["help", "news", "library"]);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
