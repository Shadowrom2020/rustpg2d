//! *Find a setting*: a search field at the top of every page of the game's settings (and the
//! command `settings.find`) that lists the settings of all pages by their label, help and group,
//! each with its page. A setting picked opens its page, scrolls to it, opens the groups it is
//! in and marks it for a moment. What is found is `editor_core::settingsfind`.
//!
//! The form learns of the setting asked for from here: [`way`] / [`group_open`] (the groups on
//! the way open themselves) and [`mark`] (the field's row scrolls into view and is framed). The
//! wish is kept on this thread (the window's), so the form needs no field of its own for it.

use std::cell::RefCell;
use std::time::Instant;

use eframe::egui;
use editor_core::settingsfind::{self, SettingHit};

/// How long a setting gone to stays marked.
const MARKED: f32 = 2.5;

#[derive(Default)]
pub struct FindSetting {
    pub query: String,
    hits: Vec<SettingHit>,
    searched: String,
}

impl FindSetting {
    /// The hits for what is typed now.
    pub fn hits(&mut self) -> &[SettingHit] {
        if self.searched != self.query {
            self.searched = self.query.clone();
            self.hits = settingsfind::find(&self.query);
        }
        &self.hits
    }

    /// The search field and, while something is typed, what it finds. Returns the setting picked.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<SettingHit> {
        let mut picked = None;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Find a setting on any page, or a field of any form").desired_width(320.0));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, "Find a setting"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !self.query.is_empty() && ui.small_button("x").on_hover_text("Clear the search").clicked() {
                self.query.clear();
            }
            if enter {
                picked = self.hits().first().cloned();
            }
        });
        if self.query.trim().is_empty() {
            return picked;
        }
        let hits = self.hits().to_vec();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            if hits.is_empty() {
                ui.weak("No setting or field has these words in its name, its help or its group.");
                return;
            }
            ui.weak(format!("{} setting{} (Enter: the first)", hits.len(), if hits.len() == 1 { "" } else { "s" }));
            // (A field of a definition's form opens the one of its kind in front, else its first.)
            egui::ScrollArea::vertical().id_salt("find a setting").max_height(260.0).show(ui, |ui| {
                for (k, h) in hits.iter().enumerate().take(40) {
                    ui.horizontal_wrapped(|ui| {
                        let r = ui.link(egui::RichText::new(&h.label).strong());
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Setting {k}: {}", h.label)));
                        if r.clicked() {
                            picked = Some(h.clone());
                        }
                        ui.weak(h.place());
                        if h.advanced {
                            ui.weak("(advanced)");
                        }
                    });
                    if !h.help.is_empty() {
                        let help: String = h.help.chars().take(160).collect();
                        ui.weak(if help.len() < h.help.len() { format!("{help}…") } else { help });
                    }
                    ui.add_space(2.0);
                }
            });
        });
        if picked.is_some() {
            self.query.clear();
        }
        picked
    }

    /// The script's `findsetting TEXT…`: the hits, a line each (`K page pointer label`);
    /// `findsetting pick K` returns the K-th of the last search to go to.
    pub fn word(&mut self, args: &[String]) -> Result<(String, Option<SettingHit>), String> {
        if args.first().map(String::as_str) == Some("pick") {
            let k: usize = args.get(1).and_then(|a| a.parse().ok()).ok_or("findsetting pick K")?;
            let hit = self.hits().get(k).cloned().ok_or_else(|| format!("the search found {}", editor_core::words::count_of(self.hits.len(), "setting")))?;
            self.query.clear();
            return Ok((format!("{} {}", hit.page, hit.pointer), Some(hit)));
        }
        self.query = args.join(" ");
        let lines: Vec<String> = self.hits().iter().enumerate().map(|(k, h)| format!("{k} {} {} {}", h.kind.map_or_else(|| crate_slug(h.page), |k| k.name().to_string()), h.pointer, h.label)).collect();
        Ok((format!("{}{}{}", editor_core::words::count_of(lines.len(), "hit"), if lines.is_empty() { "" } else { "\n" }, lines.join("\n")), None))
    }
}

fn crate_slug(page: &str) -> String {
    editor_core::schema::page_slug(page)
}

/// The setting asked for: the form's sites on the way to it, since when, whether its row was
/// brought into view, and the deepest of them drawn (in this frame and the one before: a group
/// that holds nothing, an optional value that isn't set, marks itself instead).
struct Wanted {
    sites: Vec<String>,
    since: Instant,
    scrolled: bool,
    frame: u64,
    deepest: Option<usize>,
    deepest_before: Option<usize>,
}

thread_local! {
    static WANTED: RefCell<Option<Wanted>> = const { RefCell::new(None) };
    /// A group on the way is drawn next: it opens.
    static OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Go to this setting: the form marks it when it is drawn.
pub fn want(hit: &SettingHit) {
    WANTED.with(|w| *w.borrow_mut() = Some(Wanted { sites: hit.sites.clone(), since: Instant::now(), scrolled: false, frame: 0, deepest: None, deepest_before: None }));
}

/// `-` or `SITE:marked|waiting` for the script's status.
pub fn status() -> String {
    WANTED.with(|w| match &*w.borrow() {
        None => "-".into(),
        Some(w) => format!("{}:{}", w.sites.last().map_or("", String::as_str), if w.scrolled { "marked" } else { "waiting" }),
    })
}

/// The form's field at `site` is about to be drawn: true when it is on the way to the setting
/// asked for (not the setting itself), and its group is opened (see [`group_open`]) until
/// [`way_done`].
pub fn way(site: &str) -> bool {
    let on = WANTED.with(|w| w.borrow().as_ref().is_some_and(|w| w.sites.iter().rev().skip(1).any(|s| s == site)));
    if on {
        OPEN.with(|o| o.set(true));
    }
    on
}

/// The field [`way`] was about has been drawn.
pub fn way_done() {
    OPEN.with(|o| o.set(false));
}

/// A group of a form is drawn: true when it is on the way to the setting asked for and opens.
pub fn group_open() -> bool {
    OPEN.with(|o| o.replace(false))
}

/// The form's field at `site` was drawn in `rect`: the setting asked for (or the deepest of the
/// groups on the way that was drawn) is brought into view once and framed for a moment.
pub fn mark(ui: &egui::Ui, site: &str, rect: egui::Rect) {
    let frame = ui.ctx().cumulative_frame_nr();
    let draw = WANTED.with(|w| {
        let mut slot = w.borrow_mut();
        let want = slot.as_mut()?;
        let age = want.since.elapsed().as_secs_f32();
        // (A test's frames on a slow machine take longer than the mark lasts: there it stays.)
        if age > MARKED + 1.0 && !cfg!(test) {
            *slot = None;
            return None;
        }
        let i = want.sites.iter().position(|s| s == site)?;
        if want.frame != frame {
            want.frame = frame;
            want.deepest_before = want.deepest.take();
        }
        want.deepest = Some(want.deepest.map_or(i, |d| d.max(i)));
        let target = i + 1 == want.sites.len() || (want.deepest_before == Some(i) && age > 0.3);
        if !target {
            return None;
        }
        let first = !want.scrolled;
        want.scrolled = true;
        Some((first, age))
    });
    let Some((first, age)) = draw else { return };
    if first {
        // (A whole group: its top.)
        ui.scroll_to_rect(rect, Some(if rect.height() < 120.0 { egui::Align::Center } else { egui::Align::TOP }));
    }
    let fade = (1.0 - (age / MARKED).clamp(0.0, 1.0)).max(0.0);
    if fade > 0.0 {
        let c = ui.visuals().selection.stroke.color.gamma_multiply(fade);
        ui.painter().rect_stroke(rect.expand(3.0), 4.0, egui::Stroke::new(2.0, c), egui::StrokeKind::Outside);
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod ui_tests {
    use crate::shell::{Shell, Tab};
    use eframe::egui;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    #[test]
    fn a_setting_is_found_from_any_page_and_its_field_marked() {
        let base = std::env::temp_dir().join(format!("rustpg2d-findsetting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = editor_core::Workspace::new(dir, editor_core::Gpu::No).unwrap();
        ws.make_def(rustpg2d_engine::refactor::RefKind::Item, "Rope", None).unwrap();
        ws.make_def(rustpg2d_engine::refactor::RefKind::Item, "Lamp", None).unwrap();
        ws.history_frame(None);
        let mut shell = Shell::around(ws, Default::default());
        shell.show_tab(Tab::Settings("Game"));
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        // Typed on the Game page: what is on the Rules page, inside the SRD's options.
        let field = h.get_by_role_and_label(egui::accesskit::Role::SearchInput, "Find a setting");
        field.focus();
        field.type_text("camp item");
        h.run();
        h.get_by_label("Setting 0: Camp item").click();
        h.run_steps(4);
        // Its page is in front, the search is cleared, the field was brought into view and marked.
        let front = h.state_mut().dock.find_active_focused().map(|(_, t)| t.clone());
        assert_eq!(front, Some(Tab::Settings("Rules")));
        assert!(h.state().pages.find_setting.query.is_empty());
        assert_eq!(super::status(), "RulesSettings.camp_item:marked");
        // The command fills the search in on the page of the first hit.
        let said = h.state_mut().run("settings.find title hour").unwrap();
        h.run();
        assert!(said.contains("/title/background/Map/hour"), "{said}");
        assert_eq!(h.state().pages.find_setting.query, "title hour");
        assert_eq!(h.state_mut().dock.find_active_focused().map(|(_, t)| t.clone()), Some(Tab::Settings("Title & menus")));
        // A setting inside a group that is folded: the groups on the way open.
        h.state_mut().go_to(&editor_core::search::Target::Setting("/title/logo".into()));
        h.run_steps(4);
        assert_eq!(super::status(), "TitleScreen.logo:marked");
        // A field of a definition's form: the items' stack size, in the item in front (the lamp
        // opened last), marked there.
        h.state_mut().show_tab(Tab::Def(rustpg2d_engine::refactor::RefKind::Item, "lamp".into()));
        h.state_mut().show_tab(Tab::Settings("Game"));
        h.state_mut().pages.find_setting.query.clear();
        h.run();
        let field = h.get_by_role_and_label(egui::accesskit::Role::SearchInput, "Find a setting");
        field.focus();
        field.type_text("stack size");
        h.run();
        h.get_all_by_label_contains("Stack size").find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Setting "))).unwrap().click();
        h.run_steps(4);
        assert_eq!(h.state_mut().dock.find_active_focused().map(|(_, t)| t.clone()), Some(Tab::Def(rustpg2d_engine::refactor::RefKind::Item, "lamp".into())));
        assert_eq!(super::status(), "ItemDef.max_stack:marked");
        let (said, _) = h.state_mut().pages.find_setting.word(&["weapon".into(), "damage".into(), "type".into()]).unwrap();
        assert!(said.contains("item item:/weapon/damage_type"), "{said}");
        // Go to anything finds settings too.
        assert!(h.state_mut().ws.search("camp item").iter().any(|e| e.target == editor_core::search::Target::Setting("/rules/camp_item".into())));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
