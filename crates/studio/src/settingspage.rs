//! A page of the game's settings: the form of its fields, with what belongs above them (translations, the title screen's
//! preview, plugins, the factions).

use eframe::egui;
use editor_core::search::Target;
use rustpg_engine::refactor::RefKind;

use crate::shell::{Ask, Tab, Viewer};

impl Viewer<'_> {
    /// A page of the game's settings: the form of its fields of the project's settings.
    pub(crate) fn settings(&mut self, ui: &mut egui::Ui, page: &str) {
        let Some((title, about, fields)) = editor_core::schema::PAGES.iter().find(|(t, ..)| *t == page) else { return };
        ui.horizontal(|ui| {
            ui.heading(*title);
            ui.weak(*about);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(self.show_all, "Show all fields");
            });
        });
        // *Find a setting*, on any page.
        if let Some(hit) = self.pages.find_setting.show(ui) {
            self.asks.push(Ask::GoTo(Target::Setting(hit.pointer)));
        }
        ui.separator();
        // The Languages page: the translations before the settings.
        if page == "Languages" {
            if let Some(crate::langpage::Want::PlayIn(code, now)) = self.pages.langs.show(ui, self.ws, self.play_lang) {
                self.asks.push(Ask::PlayIn(code, now));
            }
        }
        // Title & menus: the title screen as the game draws it, before its fields.
        if page == "Title & menus" {
            let mut stop = false;
            self.pages.title_preview.show(ui, self.ws, self.rs, self.play.is_some(), &mut stop);
            if stop {
                *self.play = None;
            }
        }
        // Scripts & plugins: the plugins, then the hooks with their functions.
        if page == "Scripts & plugins" {
            self.pages.plugins.show(ui, self.ws, self.lists);
            // (A new hook function goes into hooks.rhai: not while a tab of it has changes of its own.)
            let unsaved: Vec<std::path::PathBuf> = self.scripts.values().filter(|t| t.dirty()).map(|t| t.path.clone()).collect();
            crate::gamepages::hooks(ui, self.ws, &unsaved);
        }
        // Game: where it starts, picked among the start map's spawn points.
        if page == "Game" {
            let mut show = None;
            crate::gamepages::start(ui, self.ws, &mut show);
            if let Some(map) = show {
                self.asks.push(Ask::Open(Tab::Map(map)));
            }
            ui.separator();
        }
        // World: the factions as a table of how they stand to each other.
        if page == "World" {
            crate::gamepages::factions(ui, self.ws);
        }
        // Hero & party: where the hero's class, level and scores come from, and the way there.
        if page == "Hero & party" {
            let player = self.ws.project.config.player.clone();
            ui.horizontal_wrapped(|ui| {
                ui.weak(if self.ws.project.config.creation.enabled {
                    "The character creator gives the hero's race, class and scores. Turned off, a new game takes them (race, class, level, stat block, equipment) from the player's character."
                } else {
                    "The character creator is off: a new game takes the hero's race, class, level, stat block and equipment from the player's character."
                });
                if self.ws.project.db.character(&player).is_some() && ui.button("Open the player's character").clicked() {
                    self.asks.push(Ask::Open(Tab::Def(RefKind::Character, player.clone())));
                }
            });
            ui.separator();
        }
        let mut value = self.ws.config_value();
        let pass = ui.ctx().cumulative_pass_nr();
        let lib = self.rs.and_then(|rs| self.pages.library.form_pictures(self.ws, rs, pass));
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        let changed = crate::form::page_ui(ui, &mut cx, editor_core::schema::project(), &mut value, fields);
        let step = cx.said.words().map_or_else(|| "Game settings changed".to_string(), |w| format!("Game settings: {w}"));
        for ask in cx.asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        if changed {
            self.ws.begin(&step);
            if let Err(e) = self.ws.set_config_value(value) {
                self.ws.set_status(e);
            }
        }
    }
}
