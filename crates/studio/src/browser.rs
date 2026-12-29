//! The Project browser: everything in the project by group and kind, with the creator's folders, the filter, and what is
//! dragged out of it and onto it. It is drawn with what the window lends its tabs (`shell::Viewer`).

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use crate::shell::{lower, plural, Ask, Tab, Viewer};

/// The groups of the Project browser: the same place for the same kind of thing, always.
pub const GROUPS: &[(&str, &[RefKind])] = &[
    ("World", &[RefKind::Map, RefKind::Structure, RefKind::Material, RefKind::Scatter, RefKind::BuildingStyle, RefKind::WorldMap, RefKind::Vehicle]),
    ("Objects", &[RefKind::Prop]),
    ("Characters", &[RefKind::Character, RefKind::Race, RefKind::Class, RefKind::Background, RefKind::God]),
    ("Items", &[RefKind::Item, RefKind::Recipe]),
    ("Rules", &[RefKind::Spell, RefKind::Feat, RefKind::Disease]),
    ("Story", &[RefKind::Quest, RefKind::Cutscene, RefKind::CommonEvent, RefKind::Achievement, RefKind::VisualScript]),
    ("Art & sound", &[RefKind::Model, RefKind::Texture, RefKind::Animation, RefKind::Sound, RefKind::Font, RefKind::Skin]),
];

/// A creator's folder dragged in the Project browser (its path: `Village/People`).
#[derive(Clone, Debug)]
struct FolderDrag(String);

/// Rows of a kind in the Project browser that are seen at a glance: more are grouped by what
/// they are (items by category, characters by creature type).
const SCREENFUL: usize = 24;

/// The categories among `rows` in their order, with how many rows each has.
pub(crate) fn categories_of(cats: Option<&std::collections::HashMap<String, (u32, String)>>, rows: &[(String, String)]) -> Vec<(u32, String, usize)> {
    let mut found: Vec<(u32, String, usize)> = Vec::new();
    for (id, _) in rows {
        if let Some((rank, label)) = cats.and_then(|c| c.get(id)) {
            match found.iter_mut().find(|(_, l, _)| l == label) {
                Some(entry) => entry.2 += 1,
                None => found.push((*rank, label.clone(), 1)),
            }
        }
    }
    found.sort();
    found
}

impl Viewer<'_> {
    pub(crate) fn browser(&mut self, ui: &mut egui::Ui) {
        if !self.ws.project_open {
            ui.weak("No project is open.");
            return;
        }
        ui.add(egui::TextEdit::singleline(self.filter).hint_text("Filter").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Filter the project"));
        // Where ready-made assets come from, above the project's own: the Library tab.
        let lib = ui.add_sized([ui.available_width(), ui.spacing().interact_size.y], egui::Button::new("From the library…"));
        lib.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "From the library…"));
        if lib.on_hover_text("The asset library (Assets › Asset library): ready-made characters, props, items, spells, sounds and more, filtered by what each kind is about; tick many and add them with what they need").clicked() {
            self.asks.push(Ask::Library(None));
        }
        let f = self.filter.trim().to_lowercase();
        // (What is typed is looked for in ids and names, and in the creator's tags and folders.)
        let meta = self.ws.meta.clone();
        let fits = |kind: RefKind, id: &str, name: &str| {
            f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f) || meta.of(kind, id).is_some_and(|m| m.folder.to_lowercase().contains(&f) || m.tags.iter().any(|t| t.to_lowercase().contains(&f)))
        };
        // While something is typed, what fits is shown open and the rest is out of the way.
        let filtering = !f.is_empty();
        let word = |words: &str| f.is_empty() || words.contains(&f);
        // The settings' pages (what is typed also finds a page by a setting's name).
        let pages: Vec<(&'static str, &'static str)> = editor_core::schema::PAGES
            .iter()
            .filter(|(page, about, fields)| f.is_empty() || page.to_lowercase().contains(&f) || about.to_lowercase().contains(&f) || fields.split_whitespace().any(|k| editor_core::schema::label(&format!("ProjectConfig.{}", k.trim_start_matches('~')), k.trim_start_matches('~')).to_lowercase().contains(&f)))
            .map(|(page, about, _)| (*page, *about))
            .collect();
        let tabs: Vec<(&str, &str, Tab)> = [
            ("generate art meshy", "Generate art", "Icons, portraits, pictures and 3D models drawn by Meshy with your own account", Tab::Art),
            ("ai agents mcp", "AI agents", "An AI assistant works in the project with you: the agent server and the set-up for its program", Tab::Agents),
            ("publishing export", "Publishing", "The game exported to play without the editor: for Linux, Windows and macOS", Tab::Publish),
        ]
        .into_iter()
        .filter(|(words, ..)| word(words))
        .map(|(_, label, about, tab)| (label, about, tab))
        .collect();
        // (Whether anything at all fits what is typed: said below when nothing does.)
        let mut found_any = word("overview") || !pages.is_empty() || !tabs.is_empty();
        if found_any {
            egui::CollapsingHeader::new("Game").default_open(true).show(ui, |ui| {
                if word("overview") && ui.selectable_label(false, "Overview").clicked() {
                    self.asks.push(Ask::Open(Tab::Overview));
                }
                for (page, about) in pages {
                    if ui.selectable_label(false, page).on_hover_text(about).clicked() {
                        self.asks.push(Ask::Open(Tab::Settings(page)));
                    }
                }
                for (label, about, tab) in tabs {
                    if ui.selectable_label(false, label).on_hover_text(about).clicked() {
                        self.asks.push(Ask::Open(tab));
                    }
                }
            });
        }
        let name_of = |kind: RefKind, id: &str| -> Option<String> {
            if kind == RefKind::Map {
                self.ws.maps.iter().find(|m| *m == id).cloned()
            } else {
                self.lists.iter().find(|(k, _)| *k == kind).and_then(|(_, l)| l.iter().find(|(i, _)| i == id)).map(|(_, name)| name.clone())
            }
        };
        let favourites: Vec<(RefKind, String, String)> = meta
            .assets
            .iter()
            .filter(|(_, m)| m.favorite)
            .filter_map(|(key, _)| {
                let (kind, id) = key.split_once(':')?;
                let kind = RefKind::parse(kind)?;
                Some((kind, id.to_string(), name_of(kind, id)?))
            })
            .filter(|(kind, id, name)| fits(*kind, id, name))
            .collect();
        if !favourites.is_empty() {
            found_any = true;
            egui::CollapsingHeader::new(format!("Favourites ({})", favourites.len())).default_open(true).show(ui, |ui| {
                for (kind, id, name) in &favourites {
                    self.browser_row(ui, *kind, id, name);
                }
            });
        }
        for (group, kinds) in GROUPS {
            let found: Vec<(RefKind, Vec<(String, String)>)> = kinds
                .iter()
                .map(|kind| {
                    let rows = if *kind == RefKind::Map {
                        self.ws.maps.iter().filter(|m| fits(*kind, m, m)).map(|m| (m.clone(), m.clone())).collect()
                    } else {
                        self.lists.iter().find(|(k, _)| k == kind).map(|(_, l)| l.iter().filter(|(id, name)| fits(*kind, id, name)).cloned().collect()).unwrap_or_default()
                    };
                    (*kind, rows)
                })
                .filter(|(_, rows): &(RefKind, Vec<(String, String)>)| !filtering || !rows.is_empty())
                .collect();
            // (What else a group holds: the World view, the flags' page and the scripts.)
            let (world_view, balance, names, scripts) = (*group == "World" && word("world view"), *group == "World" && word("balance"), *group == "Story" && word("flags and variables"), *group == "Story" && self.ws.script_names().iter().any(|(n, _)| word(&n.to_lowercase())));
            if filtering && found.is_empty() && !world_view && !balance && !names && !scripts {
                continue;
            }
            found_any = true;
            // (A definition just made is shown: its group and kind open.)
            let reveal: Option<(RefKind, String)> = ui.ctx().data(|d| d.get_temp(egui::Id::unique("browser reveal"))).flatten();
            let revealed = reveal.as_ref().filter(|(k, _)| kinds.contains(k)).map(|(k, _)| *k);
            let group_header = egui::CollapsingHeader::new(*group).default_open(*group == "World").open((filtering || revealed.is_some()).then_some(true)).show(ui, |ui| {
                if world_view && ui.selectable_label(false, "World view").on_hover_text("Every map and the ways between them").clicked() {
                    self.asks.push(Ask::Open(Tab::World));
                }
                if balance && ui.selectable_label(false, "Balance").on_hover_text("Every fight against the party it is meant for; the creatures and the items compared").clicked() {
                    self.asks.push(Ask::Open(Tab::Balance));
                }
                if *group == "Story" {
                    if names && ui.selectable_label(false, "Flags and variables").on_hover_text("What the game remembers: where each is set and read, a note, rename").clicked() {
                        self.asks.push(Ask::Open(Tab::Names));
                    }
                    self.browser_scripts(ui, &f);
                }
                for (kind, rows) in &found {
                    let open = if filtering { Some(rows.len() <= 40) } else { (revealed == Some(*kind)).then_some(true) };
                    let header = egui::CollapsingHeader::new(format!("{} ({})", plural(kind.label()), rows.len())).id_salt(("kind", kind.name())).open(open).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(format!("+ New {}", lower(kind.label()))).clicked() {
                                self.asks.push(Ask::New(Some(*kind)));
                            }
                            if *kind != RefKind::Map && ui.small_button("Show all").on_hover_text("All of them in a tab, as pictures or a list").clicked() {
                                self.asks.push(Ask::Open(Tab::Kind(*kind)));
                            }
                        });
                        // Nothing typed: the creator's folders first, then the rest by what they
                        // are, where the kind has categories.
                        let folder_of = |id: &str| meta.of(*kind, id).map(|m| m.folder.as_str()).filter(|f| !f.is_empty());
                        let mut folders: Vec<&str> = if filtering { Vec::new() } else { rows.iter().filter_map(|(id, _)| folder_of(id)).collect() };
                        folders.sort_by_key(|f| f.to_lowercase());
                        folders.dedup();
                        // As a tree (`Village/People` inside `Village`); definitions and folders are
                        // dragged onto a folder, or onto the kind's head for none.
                        if !folders.is_empty() {
                            let filed: Vec<(String, String, String)> = rows.iter().filter_map(|(id, name)| Some((id.clone(), name.clone(), folder_of(id)?.to_string()))).collect();
                            self.folder_tree(ui, *kind, "", &filed);
                        }
                        let rest: Vec<(String, String)>;
                        let rows = if folders.is_empty() {
                            rows
                        } else {
                            rest = rows.iter().filter(|(id, _)| folder_of(id).is_none()).cloned().collect();
                            &rest
                        };
                        let cats = self.cats.get(kind);
                        // (Grouped by what they are only when they fill more than a screen: a
                        // few are found at a glance, and one just made isn't hidden in a group.)
                        let groups = if filtering || rows.len() <= SCREENFUL { Vec::new() } else { categories_of(cats, rows) };
                        if groups.len() > 1 {
                            for (_, label, n) in &groups {
                                egui::CollapsingHeader::new(format!("{label} ({n})")).id_salt(("cat", kind.name(), label)).show(ui, |ui| {
                                    for (id, name) in rows.iter().filter(|(id, _)| cats.and_then(|c| c.get(id)).is_some_and(|(_, l)| l == label)) {
                                        self.browser_row(ui, *kind, id, name);
                                    }
                                });
                            }
                        } else {
                            for (id, name) in rows {
                                self.browser_row(ui, *kind, id, name);
                            }
                        }
                    });
                    crate::tourpanel::mark(ui, &format!("browser:{}", kind.name()), header.header_response.rect);
                    // (Dropped on the kind's head: in no folder.)
                    if *kind != RefKind::Map {
                        self.folder_drop(ui, &header.header_response, *kind, "");
                    }
                }
            });
            // (A group that is folded away stands in for its kinds: a tour points at it.)
            for kind in kinds.iter() {
                let name = format!("browser:{}", kind.name());
                if !crate::tourpanel::marked_now(ui.ctx(), &name) {
                    crate::tourpanel::mark(ui, &name, group_header.header_response.rect);
                }
            }
        }
        if !found_any {
            ui.weak(format!("Nothing in the project matches \"{}\".", self.filter.trim()));
        }
        self.library_drop(ui);
    }

    /// An asset dragged from the Library tab onto the Project browser comes into the project
    /// with what it needs (one step); the browser is framed while one is carried over it.
    fn library_drop(&mut self, ui: &mut egui::Ui) {
        let zone = ui.interact(ui.max_rect(), egui::Id::unique("library drop"), egui::Sense::hover());
        if zone.dnd_hover_payload::<crate::librarypage::FromLibrary>().is_some() {
            ui.painter().rect_stroke(zone.rect.shrink(2.0), 4.0, egui::Stroke::new(2.0, crate::prefs::ok_color(ui)), egui::StrokeKind::Inside);
        }
        let Some(d) = crate::dragref::released::<crate::librarypage::FromLibrary>(&zone, |_| true) else { return };
        match self.ws.bring_from_library(d.0, &d.1, &format!("Add {} from the library", d.1)) {
            Ok(true) => {
                let said = format!("Added the {} {} from the library, with what it needs", lower(d.0.label()), d.1);
                crate::toasts::say(said.clone());
                self.ws.set_status(said);
            }
            Ok(false) => self.ws.set_status(format!("The project has the {} {} already", lower(d.0.label()), d.1)),
            Err(e) => crate::toasts::refuse(format!("Not added: {e}")),
        }
    }

    /// The creator's folders below `parent` ("" = the top) as a tree, each with the folders and
    /// then the definitions in it (`filed`: id, name, folder). A folder is dragged by its head
    /// onto another; a definition onto a folder.
    fn folder_tree(&mut self, ui: &mut egui::Ui, kind: RefKind, parent: &str, filed: &[(String, String, String)]) {
        let inside = |folder: &str| -> Option<String> {
            let rest = if parent.is_empty() { Some(folder) } else { folder.strip_prefix(&format!("{parent}/")) }?;
            Some(rest.split('/').next().unwrap_or(rest).to_string())
        };
        let mut here: Vec<String> = filed.iter().filter_map(|(_, _, f)| inside(f)).collect();
        here.sort_by_key(|f| f.to_lowercase());
        here.dedup();
        for name in here {
            let path = if parent.is_empty() { name.clone() } else { format!("{parent}/{name}") };
            let count = filed.iter().filter(|(_, _, f)| *f == path || f.starts_with(&format!("{path}/"))).count();
            let header = egui::CollapsingHeader::new(format!("{name} ({count})")).id_salt(("folder", kind.name(), path.as_str())).default_open(true).show(ui, |ui| {
                self.folder_tree(ui, kind, &path, filed);
                for (id, n, _) in filed.iter().filter(|(_, _, f)| *f == path) {
                    self.browser_row(ui, kind, id, n);
                }
            });
            let head = header.header_response.interact(egui::Sense::click_and_drag());
            head.dnd_set_drag_payload(FolderDrag(path.clone()));
            let head = head.on_hover_text(format!("The folder {path}: drag a definition onto it to put it in, or the folder onto another to move it there"));
            self.folder_drop(ui, &head, kind, &path);
        }
    }

    /// A definition or a folder dragged onto `r` (a folder's head, or the kind's for none) is
    /// put into `folder` there: a step of the history.
    fn folder_drop(&mut self, ui: &egui::Ui, r: &egui::Response, kind: RefKind, folder: &str) {
        let def_here = r.dnd_hover_payload::<(RefKind, String)>().is_some_and(|p| p.0 == kind);
        let folder_here = r.dnd_hover_payload::<FolderDrag>().is_some_and(|f| editor_core::meta::folder_moved(&f.0, folder).is_some());
        if def_here || folder_here {
            ui.painter().rect_stroke(r.rect.expand(1.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Outside);
        }
        // (Taking a payload takes it whatever its type: asked for by type first.)
        let carries_def = egui::DragAndDrop::has_payload_of_type::<(RefKind, String)>(ui.ctx());
        let carries_folder = egui::DragAndDrop::has_payload_of_type::<FolderDrag>(ui.ctx());
        if let Some(p) = carries_def.then(|| r.dnd_release_payload::<(RefKind, String)>()).flatten().filter(|p| p.0 == kind) {
            let what = if folder.is_empty() { "out of its folder".to_string() } else { format!("to {folder}") };
            self.ws.begin(&format!("Move {} {what}", p.1));
            let to = folder.to_string();
            self.ws.meta_edit(kind, &p.1, |m| m.folder = to);
        }
        if let Some(f) = carries_folder.then(|| r.dnd_release_payload::<FolderDrag>()).flatten() {
            match self.ws.meta_move_folder(&f.0, folder) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => self.ws.set_status(format!("Not moved: {e}")),
            }
        }
    }

    /// The project's script files, in the Story group.
    fn browser_scripts(&mut self, ui: &mut egui::Ui, filter: &str) {
        let files: Vec<String> = self.ws.script_names().into_iter().map(|(n, _)| n).filter(|n| filter.is_empty() || n.to_lowercase().contains(filter)).collect();
        if files.is_empty() && !filter.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(format!("Scripts ({})", files.len())).id_salt("scripts").open((!filter.is_empty()).then_some(true)).show(ui, |ui| {
            for f in &files {
                let dirty = self.scripts.get(f).is_some_and(|t| t.dirty());
                if ui.selectable_label(false, if dirty { format!("{f} *") } else { f.clone() }).on_hover_text("A file of script functions (Rhai): what events run by name").clicked() {
                    self.asks.push(Ask::Open(Tab::Script(f.clone())));
                }
            }
            // A new file: named, with a first function to write in.
            let id = ui.scope_id().with("new script");
            let mut name: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("new file").desired_width(110.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the new script"));
                let file = format!("{}.rhai", name.trim().trim_end_matches(".rhai"));
                let ok = !name.trim().is_empty() && rustpg_engine::project::safe_rel(&file) && !file.contains('/') && !files.contains(&file);
                if ui.add_enabled(ok, egui::Button::new("+ New script")).clicked() {
                    let path = self.ws.project.scripts_dir().join(&file);
                    let written = std::fs::create_dir_all(self.ws.project.scripts_dir()).and_then(|_| editor_core::files::write_file(&path, format!("// {file}\n\nfn {}() {{\n}}\n", name.trim().trim_end_matches(".rhai").replace(|c: char| !c.is_alphanumeric(), "_"))));
                    match written {
                        Ok(()) => {
                            self.ws.refresh_refs();
                            self.asks.push(Ask::Open(Tab::Script(file)));
                            name.clear();
                        }
                        Err(e) => self.ws.set_status(format!("{file}: {e}")),
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(id, name));
        });
    }

    /// A definition (or map) in the browser: its picture and name, opened by a click.
    fn browser_row(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str, name: &str) {
        let label = if name == id { id.to_string() } else { format!("{name}  ({id})") };
        let is = |key: &str| ui.ctx().data(|d| d.get_temp::<Option<(RefKind, String)>>(egui::Id::unique(key))).flatten().is_some_and(|(k, i)| k == kind && i == id);
        let (front, reveal) = (is("browser front"), is("browser reveal"));
        let clicked = ui
            .horizontal(|ui| {
                if let (true, Some(rs)) = (crate::thumbs::has_pictures(kind), self.rs) {
                    crate::thumbs::boxed(ui, 18.0, || self.thumbs.of(self.ws, rs, kind, id));
                }
                let r = ui.selectable_label(front, label);
                if reveal {
                    r.scroll_to_me(Some(egui::Align::Center));
                    ui.ctx().data_mut(|d| d.remove::<Option<(RefKind, String)>>(egui::Id::unique("browser reveal")));
                }
                // Dragged out of the list: onto a form's field that names one of its kind, onto a
                // folder of the creator's, and what can stand on a map onto one.
                let r = r.interact(egui::Sense::click_and_drag());
                r.dnd_set_drag_payload::<crate::dragref::Payload>((kind, id.to_string()));
                let r = if matches!(kind, RefKind::Character | RefKind::Prop | RefKind::Item | RefKind::Structure) {
                    r.on_hover_text("Click to open it; drag it onto a map to put it down there, onto a folder, or onto a field that names one")
                } else if kind != RefKind::Map {
                    r.on_hover_text(format!("Click to open it; drag it onto a folder, or onto a field that names {}", lower(kind.label())))
                } else {
                    r.on_hover_text(format!("Click to open it; drag it onto a field that names {}", lower(kind.label())))
                };
                let clicked = r.clicked();
                r.context_menu(|ui| {
                    if ui.button("Rename…").clicked() {
                        self.asks.push(Ask::Rename(kind, id.to_string()));
                        ui.close();
                    }
                    let delete = ui.button("Delete…");
                    let delete = if kind == RefKind::Map { delete.on_hover_text("Asks first when another map leads to it or something names it, and says where; never the start map") } else { delete };
                    if delete.clicked() {
                        self.asks.push(Ask::Delete(kind, id.to_string()));
                        ui.close();
                    }
                });
                if let Some((error, text)) = self.marks.problems_of(kind, id).first() {
                    let color = if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                    ui.colored_label(color, "!").on_hover_text(text);
                }
                clicked
            })
            .inner;
        if clicked {
            self.asks.push(Ask::Open(if kind == RefKind::Map { Tab::Map(id.to_string()) } else { Tab::Def(kind, id.to_string()) }));
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::{changed, window};
    use egui_kittest::kittest::Queryable;

    /// What fits nothing is said instead of an empty heading, and the filter has a name (E9 and E3
    /// of the editor's complete test).
    #[test]
    fn the_browsers_filter_says_when_nothing_fits() {
        let base = rustpg_engine::paths::test_scratch("filter");
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        std::fs::create_dir_all(shell.ws.project.scripts_dir()).unwrap();
        std::fs::write(shell.ws.project.scripts_dir().join("harbour.rhai"), "fn a() {}\n").unwrap();
        shell.ws.refresh_refs();
        let mut h = window(shell);
        h.run();
        let mut filter = |text: &str| {
            h.state_mut().browser_filter = text.to_string();
            h.run_steps(3);
            let there = |label: &str| h.query_all_by_label(label).next().is_some();
            (there("Game"), there("Story"), there("harbour.rhai"), h.query_all_by_label_contains("Nothing in the project matches").count())
        };
        assert_eq!(filter(""), (true, true, false, 0));
        assert_eq!(filter("zzzz"), (false, false, false, 1));
        assert_eq!(filter("harbour"), (false, true, true, 0), "a script alone keeps its group");
        assert_eq!(filter("lanter").3, 0);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Filter the project");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
