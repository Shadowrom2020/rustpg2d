//! The menu bar, made from the command list (what doesn't fit goes under *More*), the breadcrumbs above a document, and the
//! small menu a name is taken from.

use eframe::egui;
use editor_core::commands::COMMANDS;
use editor_core::Workspace;
use rustpg_engine::refactor::RefKind;

use crate::browser::GROUPS;
use crate::shell::{plural, Ask, PlayFrom, Shell, Tab};

/// An entry of a menu: its title, its shortcut (if it has one) at the right in weak letters.
/// Its name is the title alone (screen readers and the script's `clickon` find "Save all", not
/// "Save all Ctrl+S").
fn menu_entry(ui: &mut egui::Ui, title: &str, keys: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(title).shortcut_text(keys));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    r
}

/// The Map menu's commands by what they work on, each group a submenu (the menu itself keeps
/// the map's own: open, new, resize, settings…); the palette has them all.
const MAP_SUBMENUS: &[(&str, &[&str])] = &[
    ("Place", &["map.place", "map.scenery", "map.row", "map.along", "map.scatter", "map.zone"]),
    ("Ground", &["map.paint", "map.paint_line", "map.paint_rect", "map.circle", "map.ellipse", "map.smooth", "map.fill", "map.water_way", "map.collision"]),
    ("Selection", &["map.set", "map.move", "map.turn", "map.angle", "map.put", "map.align", "map.duplicate", "map.replace", "map.interactive", "map.make_scenery", "map.copy", "map.cut", "map.paste", "map.delete"]),
    ("Routes", &["map.waypoint", "map.waypoint_remove", "map.stop", "map.stop_remove", "map.spot"]),
    ("Build", &["map.walls", "map.room", "map.level", "map.house", "map.roof", "map.opening", "map.take_opening", "map.take_wall"]),
    ("Structure", &["map.save_structure", "map.open_structure", "map.resize_structure"]),
    ("Outliner", &["map.hide", "map.show", "map.lock", "map.unlock"]),
];

/// A menu's submenus (title, the commands in it): only the Map menu has them.
fn submenus(group: &str) -> &'static [(&'static str, &'static [&'static str])] {
    if group == "map" {
        MAP_SUBMENUS
    } else {
        &[]
    }
}

/// A button that opens a small list to take a name from, or type a new one into (a tag, a
/// folder). `none`: an entry that takes the name away (gives ""). Returns what was chosen.
pub(crate) fn name_menu(ui: &mut egui::Ui, button: &str, hint: &str, known: &[String], none: Option<&str>) -> Option<String> {
    ui.menu_button(button, |ui| {
        let id = ui.scope_id().with("name");
        let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
        let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).desired_width(190.0));
        // (Enter gives the field's focus up: looked at before the field takes it again.)
        let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !entered && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let mut pick = None;
        if entered && !text.trim().is_empty() {
            pick = Some(text.trim().to_string());
        }
        if let Some(none) = none {
            if ui.button(none).clicked() {
                pick = Some(String::new());
            }
        }
        let typed = text.trim().to_lowercase();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for name in known.iter().filter(|k| typed.is_empty() || k.to_lowercase().contains(&typed)) {
                if ui.button(name.as_str()).clicked() {
                    pick = Some(name.clone());
                }
            }
        });
        if pick.is_some() {
            text.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(id, text));
        pick
    })
    .inner
    .flatten()
}

/// A menu of the menu bar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    /// A group of the command list (`file`, `edit`…).
    Group(&'static str),
    Play,
    Window,
}

impl Menu {
    fn title(&self) -> String {
        match self {
            Menu::Group(g) => format!("{}{}", g[..1].to_uppercase(), &g[1..]),
            Menu::Play => "Play".into(),
            Menu::Window => "Window".into(),
        }
    }
}

/// How many menus of `widths` stand in the menu bar when `room` is there: all when they fit,
/// else as many as fit beside *More* (`more` wide), which holds the rest.
fn fold(widths: &[f32], room: f32, more: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut used = more;
    widths.iter().take_while(|w| {
        used += **w;
        used <= room
    }).count()
}

/// Where `tab` is, as links: the Project browser's group, the kind, the thing itself
/// (`Characters > Characters > Elder`); a page of the settings under *Settings*, a script under
/// *Scripts*. A tab that is a place of its own (the Overview, the World view) is its title alone.
pub(crate) fn crumbs(ui: &mut egui::Ui, ws: &Workspace, tab: &Tab, asks: &mut Vec<Ask>) {
    let parts = crumb_parts(ws, tab);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let last = parts.len().saturating_sub(1);
        for (k, (text, ask)) in parts.into_iter().enumerate() {
            if k > 0 {
                ui.weak(">");
            }
            match ask {
                Some(ask) if k < last || matches!(ask, Ask::Reveal(..)) => {
                    let r = ui.link(&text);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Breadcrumb: {text}")));
                    if r.clicked() {
                        asks.push(ask);
                    }
                }
                _ => {
                    ui.label(egui::RichText::new(text).strong());
                }
            }
        }
    });
}

/// The breadcrumbs of a tab: each part's words and where its link leads.
fn crumb_parts(ws: &Workspace, tab: &Tab) -> Vec<(String, Option<Ask>)> {
    let group_of = |kind: RefKind| GROUPS.iter().find(|(_, kinds)| kinds.contains(&kind)).map(|(g, _)| g.to_string());
    match tab {
        Tab::Def(kind, id) => {
            let name = editor_core::defs::list(&ws.project.db, *kind).into_iter().find(|(i, _)| i == id).map_or_else(|| id.clone(), |(_, n)| n);
            let mut out = Vec::new();
            // (A group named as its one kind, Items or Characters, isn't said twice.)
            if let Some(g) = group_of(*kind).filter(|g| *g != plural(kind.label())) {
                out.push((g, Some(Ask::Reveal(*kind, id.clone()))));
            }
            out.push((plural(kind.label()), Some(Ask::Open(Tab::Kind(*kind)))));
            out.push((name, Some(Ask::Reveal(*kind, id.clone()))));
            out
        }
        Tab::Kind(kind) => {
            let mut out: Vec<(String, Option<Ask>)> = group_of(*kind).filter(|g| *g != plural(kind.label())).map(|g| (g, Some(Ask::Open(Tab::Browser)))).into_iter().collect();
            out.push((plural(kind.label()), None));
            out
        }
        Tab::Map(m) => vec![("World".into(), Some(Ask::Open(Tab::World))), ("Maps".into(), Some(Ask::Open(Tab::World))), (m.clone(), Some(Ask::Reveal(RefKind::Map, m.clone())))],
        Tab::Graph(m) => vec![("World".into(), Some(Ask::Open(Tab::World))), (m.clone(), Some(Ask::Open(Tab::Map(m.clone())))), ("Events".into(), None)],
        Tab::Script(f) => vec![("Scripts".into(), Some(Ask::Open(Tab::Settings("Scripts & plugins")))), (f.clone(), None)],
        Tab::Settings(page) => vec![("Settings".into(), Some(Ask::Open(Tab::Settings(editor_core::schema::PAGES[0].0)))), (page.to_string(), None)],
        other => vec![(other.title(ws), None)],
    }
}

impl Shell {
    /// The menu bar: back and forward, a menu per group of the command list, Play and Window.
    /// Menus that don't fit the window's width (a narrow window, a large size of everything) go
    /// into *More* at the end, as submenus: nothing is lost at any size.
    pub(crate) fn menus(&mut self, ui: &mut egui::Ui) {
        // Back and forward first, as a browser has them.
        let to = |p: Option<&crate::nav::Place>, ws: &Workspace| p.map_or_else(String::new, |p| format!(": {}", p.tab.title(ws)));
        let (back_to, forward_to) = (to(self.nav.peek(-1), &self.ws), to(self.nav.peek(1), &self.ws));
        let (back_key, forward_key) = (self.prefs.key("view.back"), self.prefs.key("view.forward"));
        if crate::nav::arrow(ui, false, self.nav.can_back(), &format!("Back{back_to} ({})", if back_key.is_empty() { "the mouse's back button" } else { &back_key })).clicked() {
            self.go_back(false);
        }
        if crate::nav::arrow(ui, true, self.nav.can_forward(), &format!("Forward{forward_to} ({})", if forward_key.is_empty() { "the mouse's forward button" } else { &forward_key })).clicked() {
            self.go_back(true);
        }
        ui.separator();
        let mut menus: Vec<Menu> = Vec::new();
        for c in COMMANDS {
            let g = c.id.split('.').next().unwrap_or_default();
            // (The Play menu is the window's own, below: its commands are in it. The world map
            // document's are its clicks and drags: the palette has them.)
            if g != "play" && g != "world" && !menus.iter().any(|m| matches!(m, Menu::Group(x) if *x == g)) {
                menus.push(Menu::Group(g));
            }
        }
        menus.push(Menu::Play);
        menus.push(Menu::Window);
        // What fits: a button's width is its title's, its padding and the space after it.
        let width = |ui: &egui::Ui, title: &str| egui::WidgetText::from(title).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x + 2.0;
        let widths: Vec<f32> = menus.iter().map(|m| width(ui, &m.title())).collect();
        // (The separator before Play takes a little room too.)
        let shown = fold(&widths, ui.available_width() - 2.0 * ui.spacing().item_spacing.x - 4.0, width(ui, "More"));
        self.menu_fold = menus.iter().enumerate().map(|(k, m)| (m.title(), k >= shown)).collect();
        let mut run = None;
        for (k, m) in menus.iter().enumerate().take(shown) {
            if *m == Menu::Play {
                ui.separator();
            }
            let r = ui.menu_button(m.title(), |ui| self.menu_body(ui, *m, &mut run));
            if *m == Menu::Play {
                crate::tourpanel::mark(ui, "menu:Play", r.response.rect);
            }
            let _ = k;
        }
        if shown < menus.len() {
            let r = ui.menu_button("More", |ui| {
                for m in &menus[shown..] {
                    ui.menu_button(m.title(), |ui| self.menu_body(ui, *m, &mut run));
                }
            });
            r.response.on_hover_text(format!("The menus there is no room for at this width: {}", menus[shown..].iter().map(|m| m.title()).collect::<Vec<_>>().join(", ")));
        }
        if let Some(id) = run {
            self.invoke(None, id);
        }
    }

    /// One menu's entries (`run`: the command one of them asks for).
    fn menu_body(&mut self, ui: &mut egui::Ui, menu: Menu, run: &mut Option<&'static str>) {
        match menu {
            Menu::Group(g) => {
                let subs = submenus(g);
                let mut entry = |ui: &mut egui::Ui, c: &'static editor_core::commands::Command| {
                    let title = if c.params.is_empty() { c.title.to_string() } else { format!("{}…", c.title) };
                    if menu_entry(ui, &title, &self.prefs.key(c.id)).on_hover_text(c.help).clicked() {
                        *run = Some(c.id);
                        ui.close();
                    }
                };
                let of_group = || COMMANDS.iter().filter(|c| c.id.starts_with(g) && c.id[g.len()..].starts_with('.'));
                for c in of_group().filter(|c| !subs.iter().any(|(_, ids)| ids.contains(&c.id))) {
                    entry(ui, c);
                }
                if !subs.is_empty() {
                    ui.separator();
                }
                for (title, ids) in subs {
                    ui.menu_button(*title, |ui| {
                        for c in of_group().filter(|c| ids.contains(&c.id)) {
                            entry(ui, c);
                        }
                    });
                }
            }
            Menu::Play => {
                if menu_entry(ui, "From the title screen", &self.prefs.key("play.title")).on_hover_text("The game as players get it, here in a tab").clicked() {
                    self.play_from(PlayFrom::Title);
                    ui.close();
                }
                if menu_entry(ui, "On this map", &self.prefs.key("play.here")).on_hover_text("On the map in front, where its view looks (right-click the map for an exact spot); without a map in front, on the start map").clicked() {
                    self.play_here();
                    ui.close();
                }
                if ui.button("On the start map").clicked() {
                    self.play_from(PlayFrom::Start);
                    ui.close();
                }
                ui.separator();
                if ui.button("In its own window").on_hover_text("The real game beside the editor, started as the Play tab's was").clicked() {
                    self.play_window();
                    ui.close();
                }
                if ui.button("Show the Play tab").clicked() {
                    self.show_tab(Tab::Play);
                    ui.close();
                }
            }
            Menu::Window => self.window_menu(ui),
        }
    }

    /// *Window*: the layouts (the editor's and the creator's own), keeping this one under a
    /// name, the windows torn off.
    fn window_menu(&mut self, ui: &mut egui::Ui) {
        ui.weak("Layouts");
        let mut picked = None;
        for (name, about) in crate::layout::PRESETS {
            if ui.button(*name).on_hover_text(*about).clicked() {
                picked = Some(name.to_string());
            }
        }
        let own = self.layout.own_presets();
        if !own.is_empty() {
            ui.separator();
            ui.weak("Yours");
            for name in &own {
                ui.horizontal(|ui| {
                    if ui.button(name).on_hover_text("Your layout, with its windows and pinned tabs").clicked() {
                        picked = Some(name.clone());
                    }
                    let forget = ui.small_button("Forget");
                    forget.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Forget the layout {name}")));
                    if forget.clicked() {
                        self.layout.delete_preset(name);
                    }
                });
            }
        }
        ui.separator();
        // (A name typed, Enter keeps it; one of yours picked is kept anew under its name.)
        if let Some(name) = name_menu(ui, "Save this layout…", "a name, then Enter", &own, None) {
            match self.save_layout(&name) {
                Ok(said) => crate::toasts::say(&said),
                Err(e) => crate::toasts::refuse(&e),
            }
            ui.close();
        }
        if let Some(name) = picked {
            match self.use_layout(&name) {
                Ok(said) => self.ws.set_status(said),
                Err(e) => self.ws.set_status(e),
            }
            ui.close();
        }
        ui.separator();
        if let Some(front) = self.in_front().filter(|_| self.windows.front.is_none()) {
            if ui.button("Move the tab in front to a new window").on_hover_text(format!("{} in a window of its own (drag a tab out of the window, or Move to a new window in its menu, does the same)", front.title(&self.ws))).clicked() {
                if let Err(e) = self.tear_off(&front, None) {
                    self.ws.set_status(e);
                }
                ui.close();
            }
        }
        if !self.windows.list.is_empty() {
            ui.weak("Windows");
            let mut raise = None;
            for w in self.windows.list.iter_mut() {
                let title = w.front().map_or_else(String::new, |t| t.title(&self.ws));
                if ui.button(format!("Window {}: {title}", w.id)).on_hover_text("Brings it forward").clicked() {
                    raise = Some(w.id);
                }
            }
            if let Some(id) = raise {
                self.windows.raise = Some(id);
                ui.close();
            }
            if ui.button("Bring all windows back").on_hover_text("Their tabs go back into this window").clicked() {
                self.bring_back(None, None);
                ui.close();
            }
        }
    }

    /// `menubar`: the menus shown, and those folded under *More* after `|`.
    pub fn menubar_status(&self) -> String {
        let shown: Vec<&str> = self.menu_fold.iter().filter(|(_, f)| !f).map(|(t, _)| t.as_str()).collect();
        let folded: Vec<&str> = self.menu_fold.iter().filter(|(_, f)| *f).map(|(t, _)| t.as_str()).collect();
        format!("{} | more=[{}]", shown.join(","), folded.join(","))
    }

    /// `crumbs`: the breadcrumbs of the tab in front, as `Items > Items > Potion`.
    pub fn crumbs_status(&mut self) -> String {
        match self.in_front() {
            Some(t) => crumb_parts(&self.ws, &t).into_iter().map(|(text, _)| text).collect::<Vec<_>>().join(" > "),
            None => "-".into(),
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::ui_tests::{changed, front, window};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    /// The Map menu stays short: the commands that work on what is on a map are in its
    /// submenus, each of them a command.
    #[test]
    fn the_map_menu_keeps_its_commands_in_submenus() {
        let map: Vec<&str> = COMMANDS.iter().map(|c| c.id).filter(|id| id.starts_with("map.")).collect();
        let in_subs: Vec<&str> = MAP_SUBMENUS.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        for id in &in_subs {
            assert!(map.contains(id), "MAP_SUBMENUS names {id}, which is no command");
        }
        let top: Vec<&&str> = map.iter().filter(|id| !in_subs.contains(id)).collect();
        assert!(top.len() <= 8, "the Map menu has {} entries of its own ({top:?}): put the new ones into a submenu of MAP_SUBMENUS", top.len());
    }

    #[test]
    fn the_breadcrumbs_say_where_the_document_is_and_lead_there() {
        let base = std::env::temp_dir().join(format!("rustpg-crumbs-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        shell.run("defs.new structure hut").unwrap();
        shell.show_tab(Tab::Def(RefKind::Item, "lantern".into()));
        let mut h = window(shell);
        h.run();
        let name = editor_core::defs::list(&h.state().ws.project.db, RefKind::Item).into_iter().find(|(i, _)| i == "lantern").unwrap().1;
        assert_eq!(h.state_mut().crumbs_status(), format!("Items > {name}"), "the group Items is the kind's own: not said twice");
        // The kind leads to all of them.
        h.get_by_label("Breadcrumb: Items").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Kind(RefKind::Item)));
        // A structure: its group, its kind, its name.
        h.state_mut().show_tab(Tab::Def(RefKind::Structure, "hut".into()));
        h.run_steps(2);
        assert!(h.state_mut().crumbs_status().starts_with("World > Structures > "), "{}", h.state_mut().crumbs_status());
        h.get_by_label("Breadcrumb: World").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Browser), "the group: the Project browser, the structure shown in it");
        h.state_mut().show_tab(Tab::Map("start".into()));
        h.run_steps(3);
        assert_eq!(h.state_mut().crumbs_status(), "World > Maps > start");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_menu_bar_folds_the_menus_without_room_into_more() {
        assert_eq!(fold(&[50.0, 50.0, 50.0], 200.0, 40.0), 3, "all fit");
        assert_eq!(fold(&[50.0, 50.0, 50.0, 50.0], 160.0, 40.0), 2, "two beside More");
        let base = std::env::temp_dir().join(format!("rustpg-menubar-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.prefs.set_scale(1.5);
        // (900 px at 150 %: what the walkthrough found losing Help and Play.)
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run_steps(3);
        let status = h.state().menubar_status();
        assert!(status.contains("more=[") && status.contains("Help") && status.contains("Window") && !status.ends_with("more=[]"), "{status}");
        h.get_by_label("More").click();
        h.run();
        h.get_by_label("Help").hover();
        h.run();
        h.get_by_label("Help for what is in front");
        // Wide enough: nothing is folded.
        h.state_mut().prefs.set_scale(1.0);
        h.set_size(egui::vec2(1600.0, 600.0));
        h.run_steps(3);
        assert!(h.state().menubar_status().ends_with("more=[]"), "{}", h.state().menubar_status());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
