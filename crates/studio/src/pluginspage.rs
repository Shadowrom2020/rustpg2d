//! Plugins, at the top of the *Scripts & plugins* page: the project's plugins, each with what
//! it is, on or off, its place in the order and its parameters by their names; one added from
//! the asset library or from a plugin file, one taken out.
//!
//! The logic is `editor_core::plugins`.

use eframe::egui::{self, RichText};
use editor_core::plugins::{PluginKeyRow, PluginRow};
use editor_core::Workspace;
use rustpg_engine::plugins::{self, KeyWhen, ParamDef, ParamKind, ParamValue};
use rustpg_engine::refactor::RefKind;

#[derive(Default)]
pub struct PluginsPage {
    pub said: Option<Result<String, String>>,
    /// A plugin key's field being typed in (`plugin/name` -> its text).
    typing: std::collections::HashMap<String, String>,
}

/// What a click asked for.
enum Do {
    Enable(String, bool),
    Move(String, bool),
    Remove(String),
    Set(String, String, Option<ParamValue>),
    /// A plugin's key: its default in this game (`off`, "" = none; `None` = the plugin's).
    Key(String, String, Option<String>),
    Add(String),
    File(std::path::PathBuf),
}

/// A value as a script writes it: `on` / `off`, a number, else a text.
fn value_of(kind: ParamKind, text: &str) -> ParamValue {
    match kind {
        ParamKind::Flag => ParamValue::Flag(matches!(text, "on" | "true" | "yes")),
        ParamKind::Number => ParamValue::Number(text.parse().unwrap_or(0.0)),
        _ => ParamValue::Text(text.to_string()),
    }
}

impl PluginsPage {
    fn act(&mut self, ws: &mut Workspace, what: Do) {
        let r = match what {
            Do::Enable(id, on) => ws.set_plugin_enabled(&id, on).map(|()| String::new()),
            Do::Move(id, up) => ws.move_plugin(&id, up).map(|()| String::new()),
            Do::Remove(id) => ws.remove_plugin(&id),
            Do::Set(id, name, value) => ws.set_plugin_param(&id, &name, value).map(|()| String::new()),
            Do::Key(id, name, value) => ws.set_plugin_key(&id, &name, value.as_deref()),
            Do::Add(id) => ws.add_plugin_from_library(&id),
            Do::File(file) => ws.add_plugin_file(&file),
        };
        match r {
            Ok(said) if said.is_empty() => {}
            other => self.said = Some(other),
        }
    }

    /// The script's line: `[calendar:on:1.0 …] keys=[minimap/toggle:n …] said=…`.
    pub fn status(&self, ws: &Workspace) -> String {
        let said = match &self.said {
            Some(Ok(m)) => m.clone(),
            Some(Err(e)) => format!("failed: {e}"),
            None => "-".into(),
        };
        format!("{} keys={} said={said}", ws.plugins_status(), ws.plugin_keys_status())
    }

    /// The script's words: `add ID` (from the library), `file PATH`, `remove ID`, `on ID`,
    /// `off ID`, `up ID`, `down ID`, `set ID NAME VALUE…|-` (`-`: back to its default), `key ID
    /// NAME KEY|none|off|-` (a plugin's key in this game: `alt+q`, no key, turned off, the
    /// plugin's own).
    pub fn word(&mut self, ws: &mut Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("").to_string();
        let what = match arg(0).as_str() {
            "" => return Ok(()),
            "add" => Do::Add(arg(1)),
            "file" => Do::File(std::path::PathBuf::from(args[1..].join(" "))),
            "remove" => Do::Remove(arg(1)),
            "on" | "off" => Do::Enable(arg(1), arg(0) == "on"),
            "up" | "down" => Do::Move(arg(1), arg(0) == "up"),
            "set" => {
                let text = args[3.min(args.len())..].join(" ");
                let kind = ws.plugins().iter().find(|p| p.id == arg(1)).and_then(|p| p.def.as_ref().ok().and_then(|d| d.parameters.iter().find(|q| q.name == arg(2)).map(|q| q.kind))).unwrap_or(ParamKind::Text);
                Do::Set(arg(1), arg(2), (text != "-").then(|| value_of(kind, &text)))
            }
            "key" => Do::Key(
                arg(1),
                arg(2),
                match arg(3).as_str() {
                    "-" => None,
                    "none" => Some(String::new()),
                    k => Some(k.to_string()),
                },
            ),
            other => return Err(format!("plugins {other}: add, file, remove, on, off, up, down, set, key")),
        };
        self.said = None;
        self.act(ws, what);
        match &self.said {
            Some(Err(e)) => Err(e.clone()),
            _ => Ok(()),
        }
    }

    /// `lists`: id and name of every definition by kind, `maps`: the maps (what a parameter
    /// that names one is picked from).
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, lists: &[(RefKind, Vec<(String, String)>)]) {
        ui.strong("Plugins");
        ui.weak("A plugin adds something to the game as a whole (a calendar under the clock, damage numbers, a harder mode): scripts of its own that the game calls at its moments, with parameters to set here.");
        let rows = ws.plugins();
        let mut what: Option<Do> = None;
        if rows.is_empty() {
            ui.weak("This game has no plugins. The asset library has some, below.");
        }
        let n = rows.len();
        for (k, p) in rows.iter().enumerate() {
            let keys = ws.plugin_keys(&p.id);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                plugin_ui(ui, p, k, n, lists, &ws.maps, &mut what);
                keys_ui(ui, p, &keys, &mut self.typing, &mut what);
            });
        }
        // What the asset library has.
        let offered = ws.library_plugins();
        let fresh: Vec<_> = offered.iter().filter(|p| p.in_project.is_none() || p.newer()).collect();
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Add a plugin");
            if let Some(file) = crate::pick::browse(ui, crate::pick::Key::PluginFile, "From a file…", "A pack with a plugin (.rpgpack, or .r2dpack of before), or a plugin file of 0.35 (.r2dplugin)", || crate::pick::Want::File("Plugins", &["rpgpack", "r2dpack", "r2dplugin"]), None) {
                what = Some(Do::File(file));
            }
            ui.weak(if offered.is_empty() { "The asset library has none (a pack brings them: the Library tab)." } else if fresh.is_empty() { "The asset library has no others." } else { "or from the asset library:" });
        });
        for p in fresh {
            ui.horizontal_wrapped(|ui| {
                let label = if p.newer() { format!("Update to {}", p.def.version) } else { "Add".to_string() };
                if ui.button(label).widget_info_named(format!("Add {}", p.id)).clicked() {
                    what = Some(Do::Add(p.id.clone()));
                }
                ui.label(RichText::new(&p.def.name).strong());
                ui.weak(format!("{}{}", p.def.version, if p.def.author.is_empty() { String::new() } else { format!(" · {}", p.def.author) }));
                ui.label(&p.def.description);
            });
        }
        match &self.said {
            Some(Ok(m)) => {
                ui.weak(m);
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            None => {}
        }
        if let Some(what) = what {
            self.said = None;
            self.act(ws, what);
        }
        ui.add_space(6.0);
        ui.separator();
    }
}

/// One plugin of the project: its row and its parameters.
fn plugin_ui(ui: &mut egui::Ui, p: &PluginRow, k: usize, n: usize, lists: &[(RefKind, Vec<(String, String)>)], maps: &[String], what: &mut Option<Do>) {
    ui.horizontal_wrapped(|ui| {
        let mut on = p.enabled;
        let r = ui.checkbox(&mut on, "").on_hover_text("On: the game uses it. Off: it stays in the project with its values, unused.");
        // (Named with its state: a checkbox's name alone would tell a screen reader nothing of it.)
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("{} is on", p.id)));
        if r.changed() {
            *what = Some(Do::Enable(p.id.clone(), on));
        }
        match &p.def {
            Ok(d) => {
                ui.label(RichText::new(if d.name.is_empty() { &p.id } else { &d.name }).strong());
                ui.weak(format!("{}{}", d.version, if d.author.is_empty() { String::new() } else { format!(" · {}", d.author) }));
            }
            Err(_) => {
                ui.label(RichText::new(&p.id).strong());
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Remove").on_hover_text("Takes it out of the project. Its files are kept under editor/backup.").widget_info_named(format!("Remove {}", p.id)).clicked() {
                *what = Some(Do::Remove(p.id.clone()));
            }
            if ui.add_enabled(k + 1 < n, egui::Button::new("v").small()).on_hover_text("Later in the order: its hooks run after the others' of the same priority").widget_info_named(format!("Move {} down", p.id)).clicked() {
                *what = Some(Do::Move(p.id.clone(), false));
            }
            if ui.add_enabled(k > 0, egui::Button::new("^").small()).on_hover_text("Earlier in the order").widget_info_named(format!("Move {} up", p.id)).clicked() {
                *what = Some(Do::Move(p.id.clone(), true));
            }
        });
    });
    let def = match &p.def {
        Ok(d) => d,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("Its folder plugins/{} can't be read: {e}. Add it again, or remove it.", p.id));
            return;
        }
    };
    if !def.description.is_empty() {
        ui.label(&def.description);
    }
    if p.too_new {
        ui.colored_label(ui.visuals().warn_fg_color, format!("It needs the script functions of {}: this version of the game leaves it out.", def.api));
    }
    if def.parameters.is_empty() {
        return;
    }
    ui.add_enabled_ui(p.enabled, |ui| {
        for param in &def.parameters {
            let set = p.values.get(&param.name);
            ui.horizontal(|ui| {
                // (A column of labels, as a form has it: the values line up.)
                let by = ui
                    .allocate_ui_with_layout(egui::vec2(190.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(190.0);
                        let r = ui.add(egui::Label::new(param.shown_label()).truncate());
                        if param.help.is_empty() { r } else { r.on_hover_text(&param.help) }.id
                    })
                    .inner;
                let now = param.value(set);
                if let Some(new) = param_ui(ui, param, &now, by, lists, maps) {
                    *what = Some(Do::Set(p.id.clone(), param.name.clone(), Some(new)));
                }
                if set.is_some() {
                    if ui.small_button("Default").on_hover_text(format!("Back to the plugin's own: {}", param.default_value().show())).widget_info_named(format!("{} back to its default", param.shown_label())).clicked() {
                        *what = Some(Do::Set(p.id.clone(), param.name.clone(), None));
                    }
                } else {
                    ui.weak("its default");
                }
            });
        }
    });
}

/// A plugin's keys: each with its key in this game (typed: `n`, `alt+q`; empty = none), on or
/// off, back to the plugin's key, and what it clashes with.
fn keys_ui(ui: &mut egui::Ui, p: &PluginRow, keys: &[PluginKeyRow], typing: &mut std::collections::HashMap<String, String>, what: &mut Option<Do>) {
    if keys.is_empty() {
        return;
    }
    ui.add_space(2.0);
    ui.weak("Keys (players change them in Options > Controls, under the plugin's name):");
    ui.add_enabled_ui(p.enabled, |ui| {
        for k in keys {
            let label = k.def.shown_label();
            let tid = format!("{}/{}", p.id, k.def.name);
            ui.horizontal(|ui| {
                let by = ui
                    .allocate_ui_with_layout(egui::vec2(190.0, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(190.0);
                        let mut help = format!("Calls {}", if k.def.function.is_empty() { "nothing (scripts ask plugin_key_down)".to_string() } else { format!("{}()", k.def.function) });
                        help.push_str(if k.def.held { " every frame while held" } else { " when pressed" });
                        help.push_str(match k.def.when {
                            KeyWhen::Exploring => ", while walking around.",
                            KeyWhen::Fights => ", while walking around and in fights.",
                            KeyWhen::Always => ", also while a window is open.",
                        });
                        ui.add(egui::Label::new(label).truncate()).on_hover_text(help).id
                    })
                    .inner;
                let mut on = !k.off();
                let r = ui.checkbox(&mut on, "").on_hover_text("Off: the binding is turned off in this game; players don't see it.");
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("{label} is on")));
                if r.changed() {
                    *what = Some(Do::Key(p.id.clone(), k.def.name.clone(), if on { None } else { Some(plugins::KEY_OFF.into()) }));
                }
                if k.off() {
                    ui.weak("turned off");
                    return;
                }
                let text = typing.entry(tid.clone()).or_insert_with(|| k.now());
                let r = ui.add(egui::TextEdit::singleline(text).hint_text("none").desired_width(120.0)).labelled_by(by).on_hover_text("A key's name with ctrl, shift or alt before it: n, f6, alt+q, ctrl+shift+m. Empty: no key (players may bind one).");
                if r.lost_focus() {
                    let typed = typing.remove(&tid).unwrap_or_default();
                    if typed.trim() != k.now() {
                        *what = Some(Do::Key(p.id.clone(), k.def.name.clone(), Some(typed)));
                    }
                } else if !r.has_focus() {
                    // (Not being typed in: it follows the project.)
                    typing.insert(tid.clone(), k.now());
                }
                if k.set.is_some() {
                    if ui.small_button("Default").on_hover_text(format!("Back to the plugin's own: {}", if k.def.key.is_empty() { "none" } else { k.def.key.as_str() })).widget_info_named(format!("{label} back to the plugin's key")).clicked() {
                        *what = Some(Do::Key(p.id.clone(), k.def.name.clone(), None));
                    }
                } else {
                    ui.weak("the plugin's key");
                }
                if !k.clashes.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("clashes with {}", k.clashes.join(", ")));
                }
            });
        }
    });
}

/// The control for a parameter's value. Returns the new value when it was changed.
fn param_ui(ui: &mut egui::Ui, param: &ParamDef, now: &ParamValue, by: egui::Id, lists: &[(RefKind, Vec<(String, String)>)], maps: &[String]) -> Option<ParamValue> {
    let ids = |kind: RefKind| -> Vec<String> { lists.iter().find(|(k, _)| *k == kind).map_or(Vec::new(), |(_, l)| l.iter().map(|(id, _)| id.clone()).collect()) };
    match (param.kind, now) {
        (ParamKind::Flag, ParamValue::Flag(b)) => {
            let mut b = *b;
            ui.checkbox(&mut b, "").labelled_by(by).changed().then_some(ParamValue::Flag(b))
        }
        (ParamKind::Number, ParamValue::Number(n)) => {
            let mut n = *n;
            let mut drag = egui::DragValue::new(&mut n).speed(0.1).max_decimals(3);
            if param.min != 0.0 || param.max != 0.0 {
                drag = drag.range(param.min..=param.max);
            }
            ui.add(drag).labelled_by(by).changed().then_some(ParamValue::Number(n))
        }
        (kind, ParamValue::Text(s)) => {
            let known: Option<Vec<String>> = match kind {
                ParamKind::Sprite => Some(ids(RefKind::Sheet)),
                ParamKind::Sound => Some(ids(RefKind::Sound)),
                ParamKind::Item => Some(ids(RefKind::Item)),
                ParamKind::Map => Some(maps.to_vec()),
                _ => None,
            };
            match known {
                // One of the project's things: picked from them.
                Some(known) => {
                    let mut pick = None;
                    egui::ComboBox::from_id_salt(("plugin parameter", &param.name)).selected_text(if s.is_empty() { "none" } else { s.as_str() }).width(220.0).show_ui(ui, |ui| {
                        if ui.selectable_label(s.is_empty(), "none").clicked() {
                            pick = Some(String::new());
                        }
                        for id in &known {
                            if ui.selectable_label(s == id, id.as_str()).clicked() {
                                pick = Some(id.clone());
                            }
                        }
                    })
                    .response
                    .labelled_by(by);
                    pick.map(ParamValue::Text)
                }
                None => {
                    let mut text = s.clone();
                    let hint = if kind == ParamKind::Color { "a colour's name or #rrggbb" } else { "" };
                    ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).desired_width(360.0)).labelled_by(by).changed().then_some(ParamValue::Text(text))
                }
            }
        }
        _ => None,
    }
}

/// A control named for screen readers and tests when several share their text.
trait Named: Sized {
    fn widget_info_named_as(self, role: egui::Role, name: impl Into<String>) -> Self;
    fn widget_info_named(self, name: impl Into<String>) -> Self {
        self.widget_info_named_as(egui::Role::Button, name)
    }
}

impl Named for egui::Response {
    fn widget_info_named_as(self, role: egui::Role, name: impl Into<String>) -> Self {
        let name = name.into();
        self.widget_info(|| egui::WidgetInfo::labeled(role, true, name.as_str()));
        self
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        page: PluginsPage,
    }

    #[test]
    fn a_plugin_is_added_from_the_library_and_its_parameters_are_set_by_name() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-pluginspage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1100.0)).build_ui_state(
            |ui, s: &mut State| {
                egui::ScrollArea::vertical().show(ui, |ui| s.page.show(ui, &mut s.ws, &[]));
                s.ws.history_frame(None);
            },
            State { ws, page: PluginsPage::default() },
        );
        h.run();
        // None yet: the library's are offered with what they are.
        h.get_by_label("This game has no plugins. The asset library has some, below.");
        h.get_by_label("Calendar");
        h.get_by_label("Add calendar").click();
        h.run_steps(3);
        assert_eq!(h.state().ws.plugins_status().split(':').next(), Some("[calendar"));
        assert!(h.query_all_by_label("Add calendar").next().is_none(), "what the project has isn't offered again");
        // Its parameters by their labels: a switch flipped, and back to its default.
        h.get_by_label("Days per season");
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Show the year").click();
        h.run_steps(3);
        assert_eq!(h.state().ws.plugins()[0].values.get("show_year"), Some(&ParamValue::Flag(true)));
        h.get_by_label("Show the year back to its default").click();
        h.run_steps(3);
        assert!(h.state().ws.plugins()[0].values.is_empty());
        // Off, then taken out: its files are kept aside, and the library offers it again. (A
        // checkbox says its state to screen readers, also one given a name of its own.)
        let on = |h: &Harness<State>| h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "calendar is on").accesskit_node().toggled();
        assert_eq!(on(&h), Some(egui::accesskit::Toggled::True));
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "calendar is on").click();
        h.run_steps(3);
        assert!(!h.state().ws.plugins()[0].enabled);
        assert_eq!(on(&h), Some(egui::accesskit::Toggled::False));
        h.get_by_label("Remove calendar").click();
        h.run_steps(3);
        assert!(h.state().ws.plugins().is_empty());
        assert!(h.query_all_by_label_contains("its files are kept in editor/backup/").next().is_some());
        h.get_by_label("Add calendar");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_plugins_key_is_typed_turned_off_and_back_and_its_clash_shows() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-pluginkeys-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        ws.add_plugin_from_library("minimap").unwrap();
        ws.add_plugin_from_library("quest_glance").unwrap();
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1100.0)).build_ui_state(
            |ui, s: &mut State| {
                egui::ScrollArea::vertical().show(ui, |ui| s.page.show(ui, &mut s.ws, &[]));
                s.ws.history_frame(None);
            },
            State { ws, page: PluginsPage::default() },
        );
        h.run();
        // Each plugin's keys by their labels, with the plugin's key.
        let field = |h: &Harness<State>, label: &str| h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).accesskit_node().value();
        assert_eq!(field(&h, "Minimap (show / hide)").as_deref(), Some("n"));
        assert_eq!(field(&h, "Glance at the quests (hold)").as_deref(), Some("o"));
        assert_eq!(h.query_all_by_label("the plugin's key").count(), 2);
        // J typed for the glance: the journal's key, said beside it.
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Glance at the quests (hold)").click();
        h.run();
        h.key_press(egui::Key::Backspace);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Glance at the quests (hold)").type_text("j");
        h.run();
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().ws.plugin_keys_status(), "[minimap/toggle:n quest_glance/glance:j!Journal]");
        h.get_by_label("clashes with Journal");
        h.get_by_label("Glance at the quests (hold) is j in this game");
        // Back to the plugin's key; the minimap's turned off and on again.
        h.get_by_label("Glance at the quests (hold) back to the plugin's key").click();
        h.run_steps(3);
        assert_eq!(field(&h, "Glance at the quests (hold)").as_deref(), Some("o"));
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Minimap (show / hide) is on").click();
        h.run_steps(3);
        assert_eq!(h.state().ws.plugin_keys_status(), "[minimap/toggle:off quest_glance/glance:o]");
        h.get_by_label("turned off");
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Minimap (show / hide) is on").click();
        h.run_steps(3);
        assert!(h.state().ws.project.config.plugins.iter().all(|r| r.keys.is_empty()));
        // The script's words do the same.
        let mut s = PluginsPage::default();
        let ws = &mut h.state_mut().ws;
        s.word(ws, &["key".into(), "minimap".into(), "toggle".into(), "alt+y".into()]).unwrap();
        assert!(s.status(ws).contains("keys=[minimap/toggle:alt+y quest_glance/glance:o] said=Minimap (show / hide) is alt+y in this game"), "{}", s.status(ws));
        s.word(ws, &["key".into(), "minimap".into(), "toggle".into(), "none".into()]).unwrap();
        assert!(s.status(ws).contains("minimap/toggle:-"), "{}", s.status(ws));
        assert!(s.word(ws, &["key".into(), "minimap".into(), "toggle".into(), "meta+m".into()]).unwrap_err().contains("is no key"));
        s.word(ws, &["key".into(), "minimap".into(), "toggle".into(), "-".into()]).unwrap();
        assert!(s.status(ws).contains("minimap/toggle:n "), "{}", s.status(ws));
        let _ = std::fs::remove_dir_all(dir);
    }
}
