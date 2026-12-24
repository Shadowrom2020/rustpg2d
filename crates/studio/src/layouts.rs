//! The window's layouts: found again with the project, the editor's presets and the creator's own (`layout.rs` reads and
//! writes them).

use eframe::egui;

use crate::shell::{tab_named, Shell, Tab};

impl Shell {
    /// The panels where the creator left them in this project (its own layout, else the
    /// editor's: the start for a project that has none), its pinned tabs and its windows torn
    /// off (with a project: without one there are fewer panels).
    pub fn restore_layout(&mut self) {
        let key = self.ws.project_open.then(|| self.ws.project_location().display().to_string());
        let Some((text, own)) = self.layout.open_project(key) else { return };
        // (Another project's documents don't come into this one: only the panels of the editor's.)
        let ws = &self.ws;
        let resolve = |name: &str| if own { tab_named(ws, name) } else { None };
        if let Some(a) = crate::layout::from_text(&text, &resolve) {
            self.arrange(a);
        }
    }

    /// The window arranged as `a` says: its dock, its pinned tabs, its windows (those torn off
    /// now are closed first: their documents go back into the main window).
    fn arrange(&mut self, a: crate::layout::Arrangement) {
        let open: Vec<Tab> = self.windows.tabs().cloned().collect();
        for tab in open {
            crate::windows::put_back(&mut self.dock, tab);
        }
        self.windows.list.clear();
        let docs = self.dock.filter_tabs(|t| a.dock.find_tab(t).is_none() && !a.windows.iter().any(|(d, _)| d.find_tab(t).is_some()));
        self.dock = crate::layout::with_documents(a.dock, &docs);
        for (dock, rect) in a.windows {
            self.windows.open(dock, rect.map(|r| r.min), rect.map_or(egui::vec2(900.0, 650.0), |r| r.size()));
        }
        self.pinned = a.pinned;
        for tab in self.pinned.clone() {
            if !self.has_tab(&tab) {
                self.show_tab(tab);
            }
        }
        if let Some(at) = self.dock.find_tab(&Tab::Overview).or_else(|| self.dock.iter_all_tabs().next().map(|(p, _)| p)) {
            self.dock.set_focused_node_and_surface(at.node_path());
        }
        self.windows.front = None;
    }

    /// The layout as the settings keep it: the main window, the windows torn off, the pins.
    pub fn layout_text(&self) -> String {
        let windows: Vec<crate::layout::Window> = self.windows.list.iter().map(|w| crate::layout::Window { dock: &w.dock, rect: w.at }).collect();
        crate::layout::to_text(&self.dock, &windows, &self.pinned)
    }

    /// A preset of the editor's (the main window arranged, the windows torn off left as they
    /// are) or one of the creator's layouts (with its windows), by name, with the documents open
    /// now in its documents' place. Err when there is none of that name.
    pub fn use_layout(&mut self, name: &str) -> Result<String, String> {
        // (A preset arranges the main window: the windows torn off stay as they are; a panel
        // in one of them isn't put into the main window a second time.)
        if let Some(fresh) = crate::layout::preset(name, self.ws.project_open) {
            let torn: Vec<Tab> = self.windows.tabs().cloned().collect();
            let mut fresh = fresh;
            for tab in &torn {
                crate::windows::take(&mut fresh, tab);
            }
            self.windows.front = None;
            self.dock = crate::layout::with_documents(fresh, &self.dock);
            return Ok(format!("The layout {name}"));
        }
        let own = self.layout.own_preset(name).ok_or_else(|| format!("there is no layout called {name}: {}", self.layout_names().join(", ")))?;
        let ws = &self.ws;
        let a = crate::layout::from_text(&own, &|n| tab_named(ws, n)).ok_or_else(|| format!("the layout {name} can't be read"))?;
        self.arrange(a);
        Ok(format!("Your layout {name}"))
    }

    /// The layouts to choose from: the editor's presets, then the creator's own.
    pub fn layout_names(&self) -> Vec<String> {
        crate::layout::PRESETS.iter().map(|(n, _)| n.to_string()).chain(self.layout.own_presets()).collect()
    }

    /// `layout`: the layouts (`list`, alone), `layout use NAME`, `layout save NAME`, `layout
    /// delete NAME`; prints the layouts and the one asked about.
    pub fn layout_word(&mut self, args: &[String]) -> String {
        let name = args.get(1..).unwrap_or_default().join(" ");
        let r = match args.first().map(String::as_str) {
            None | Some("list") => Ok(String::new()),
            Some("use") => self.use_layout(&name),
            Some("save") if !name.trim().is_empty() => self.save_layout(&name),
            Some("delete") => {
                if self.layout.delete_preset(&name) {
                    Ok(format!("Forgot the layout {name}"))
                } else {
                    Err(format!("there is no layout of yours called {name}"))
                }
            }
            Some(_) => Err("layout [list|use NAME|save NAME|delete NAME]".into()),
        };
        let said = match r {
            Ok(s) if s.is_empty() => String::new(),
            Ok(s) => format!(" said={s}"),
            Err(e) => format!(" failed: {e}"),
        };
        format!("[{}] own=[{}]{said}", crate::layout::PRESETS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(","), self.layout.own_presets().join(","))
    }

    /// Keeps the layout as it is now as the creator's, under `name` (the editor's presets'
    /// names are taken).
    pub fn save_layout(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if crate::layout::PRESETS.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(format!("{name} is one of the editor's layouts: give yours another name"));
        }
        self.layout.save_preset(name, self.layout_text());
        Ok(format!("Kept this layout as {name}"))
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::ui_tests::{changed, keep_layout, kept, window};
    use editor_core::{Gpu, Workspace};
    use egui_kittest::kittest::Queryable;

    #[test]
    fn the_layout_is_found_again_after_a_restart_and_reset() {
        let base = std::env::temp_dir().join(format!("rustpg-layout-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        // A window as the editor makes it (its layout kept), with the browser made wider.
        let started = |dir: &std::path::Path| {
            let mut shell = Shell::around(Workspace::new(dir.to_path_buf(), Gpu::No).unwrap(), Default::default());
            shell.layout = crate::layout::Keeper::restored();
            shell.restore_layout();
            shell
        };
        let browser_share = |shell: &Shell| match &shell.dock.main_surface()[egui_dock::NodeIndex::root()] {
            egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) => split.fraction,
            _ => 0.0,
        };
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        shell.show_tab(Tab::World);
        let mut h = window(shell);
        h.run();
        if let egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) = &mut h.state_mut().dock.main_surface_mut()[egui_dock::NodeIndex::root()] {
            split.fraction = 0.35;
        }
        // (The dock is looked at once a second.)
        for _ in 0..80 {
            h.step();
        }
        assert!(!editor_core::files::load_settings().layout.is_empty(), "kept");
        // Started again: the browser as wide, the documents' place holds the Overview, not the World view.
        let again = started(&dir);
        assert!((browser_share(&again) - 0.35).abs() < 0.001, "{}", browser_share(&again));
        assert!(again.dock.find_tab(&Tab::World).is_none() && again.dock.find_tab(&Tab::Overview).is_some() && again.dock.find_tab(&Tab::Problems).is_some());
        // Reset layout: as at first, and forgotten.
        let mut again = again;
        again.show_tab(Tab::World);
        again.run("view.reset_layout").unwrap();
        assert!((browser_share(&again) - 0.2).abs() < 0.001 && again.dock.find_tab(&Tab::World).is_some(), "the documents stay");
        assert!(editor_core::files::load_settings().layout.is_empty());
        // A layout that can't be read is the first one, without a word.
        editor_core::files::save_settings(&editor_core::files::EditorSettings { layout: "{\"surfaces\": 3}".into(), ..editor_core::files::load_settings() });
        let third = started(&dir);
        assert!((browser_share(&third) - 0.2).abs() < 0.001 && third.dock.find_tab(&Tab::Problems).is_some());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn layouts_are_chosen_from_the_window_menu_and_kept_under_a_name_per_project() {
        let base = std::env::temp_dir().join(format!("rustpg-layouts-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let (one, two) = (base.join("one"), base.join("two"));
        let mut shell = changed(&one);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        shell.show_tab(Tab::World);
        let mut h = window(shell);
        h.run();
        h.get_by_label("Window").click();
        h.run();
        h.get_by_label("Writing").click();
        h.run_steps(2);
        // The manual at the right of the documents, the World view still open.
        assert!(h.state().dock.find_tab(&Tab::Help).is_some() && h.state().dock.find_tab(&Tab::World).is_some());
        // Kept under a name.
        h.get_by_label("Window").click();
        h.run();
        h.get_by_label("Save this layout…").click();
        h.run();
        // (Its field has the keys at once: typed, then Enter.)
        h.event(egui::Event::Text("Mine".into()));
        h.run();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(h.state_mut().layout_word(&[]).contains("own=[Mine]"), "{}", h.state_mut().layout_word(&[]));
        assert!(h.state_mut().layout_word(&["save".into(), "Wide".into()]).contains("failed"), "the editor's names are taken");
        h.state_mut().use_layout("Standard").unwrap();
        h.run();
        h.state_mut().use_layout("Wide").unwrap();
        keep_layout(&mut h);
        // Each project its own: another project starts from the editor's last, and keeps its own.
        let mut other = changed(&two);
        other.ws.defs_dirty = false;
        other.layout = crate::layout::Keeper::restored();
        other.restore_layout();
        let wide = |s: &Shell| s.dock.iter_leaves().any(|(_, l)| l.tabs().contains(&Tab::Browser) && l.tabs().contains(&Tab::Problems));
        assert!(wide(&other), "the editor's last layout is the start of a project without one");
        other.use_layout("Maps").unwrap();
        let mut h = window(other);
        keep_layout(&mut h);
        assert!(wide(&kept(&one)), "the first project kept its own");
        assert!(!wide(&kept(&two)));
        // Yours: the windows and pins come with it.
        let mut again = kept(&one);
        assert_eq!(again.use_layout("Mine").unwrap(), "Your layout Mine");
        assert!(again.dock.find_tab(&Tab::Help).is_some());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
