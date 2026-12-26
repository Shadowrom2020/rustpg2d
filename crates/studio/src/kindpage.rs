//! Everything of a kind in a tab: cards with pictures, a list, or a table with a column per field.

use eframe::egui;
use rustpg_engine::refactor::RefKind;

use crate::browser::categories_of;
use crate::menus::name_menu;
use crate::shell::{count_of, lower, plural, Ask, Tab, Viewer};

impl Viewer<'_> {
    /// Everything of a kind: cards with pictures (or a plain list), filtered by what is typed.
    pub(crate) fn kind(&mut self, ui: &mut egui::Ui, kind: RefKind) {
        let all: &[(String, String)] = self.lists.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, l)| l.as_slice());
        let (fid, lid) = (ui.scope_id().with("filter"), egui::Id::unique(("kind as list", kind.name())));
        let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
        let pictures = crate::thumbs::has_pictures(kind) && self.rs.is_some();
        // 0 = cards with pictures, 1 = a list, 2 = a table with a column per field.
        let mut view: u8 = ui.data_mut(|d| d.get_persisted(lid).unwrap_or(if pictures { 0 } else { 1 }));
        if view == 0 && !pictures {
            view = 1;
        }
        ui.horizontal(|ui| {
            ui.heading(plural(kind.label()));
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Filter").desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Filter the {}", lower(&plural(kind.label())))));
            if pictures {
                ui.selectable_value(&mut view, 0, "Pictures");
            }
            ui.selectable_value(&mut view, 1, "List");
            ui.selectable_value(&mut view, 2, "Table").on_hover_text("A column per field: compare, sort and change many at once");
            if ui.button(format!("+ New {}", lower(kind.label()))).clicked() {
                self.asks.push(Ask::New(Some(kind)));
            }
            if rustpg_content::library::KINDS.contains(&kind) && ui.button("Add from the library…").on_hover_text(format!("The asset library's {}: filtered by what they are about, many ticked at once, added with what they need", lower(&plural(kind.label())))).clicked() {
                self.asks.push(Ask::Library(Some(kind)));
            }
        });
        // Only the ones something is wrong with, or the ones nothing uses.
        let with_problems = all.iter().filter(|(id, _)| !self.marks.problems_of(kind, id).is_empty()).count();
        let wid = ui.scope_id().with("which");
        let mut which: u8 = ui.data_mut(|d| d.get_temp(wid).unwrap_or(0));
        ui.horizontal_wrapped(|ui| {
            ui.weak("Show");
            ui.selectable_value(&mut which, 0, "all");
            let checked = self.ws.problems.built;
            let label = if checked { format!("with problems ({with_problems})") } else { "with problems…".to_string() };
            if ui.selectable_value(&mut which, 1, label).on_hover_text("What the project check found wrong").clicked() && !checked {
                self.asks.push(Ask::Run("check.problems".into()));
            }
            // (The kinds with files of their own, what the clean-up of unused files looks at, and
            // what is placed on maps.)
            if matches!(kind, RefKind::Texture | RefKind::Model | RefKind::Sound | RefKind::Material | RefKind::Font | RefKind::Item | RefKind::Prop | RefKind::Character) {
                let label = match &self.marks.unused {
                    Some(_) => format!("unused ({})", all.iter().filter(|(id, _)| self.marks.is_unused(kind, id)).count()),
                    None => "unused…".to_string(),
                };
                if ui.selectable_value(&mut which, 2, label).on_hover_text("What no other definition, map, setting or script names").clicked() && self.marks.unused.is_none() {
                    self.asks.push(Ask::FindUnused);
                }
            } else if which == 2 {
                which = 0;
            }
        });
        let marks = self.marks;
        let shown = |id: &str| match which {
            1 => !marks.problems_of(kind, id).is_empty(),
            2 => marks.is_unused(kind, id),
            _ => true,
        };
        // What they are: one category at a time, or all.
        let cats = self.cats.get(&kind);
        let groups = categories_of(cats, all);
        let cid = ui.scope_id().with("category");
        let mut category: String = ui.data_mut(|d| d.get_temp(cid).unwrap_or_default());
        if groups.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(category.is_empty(), format!("All ({})", all.len())).clicked() {
                    category.clear();
                }
                for (_, label, n) in &groups {
                    if ui.selectable_label(category == *label, format!("{label} ({n})")).clicked() {
                        category = label.clone();
                    }
                }
            });
        }
        // The creator's tags among them: one at a time, or none.
        let meta = self.ws.meta.clone();
        let mut tags: Vec<(String, usize)> = Vec::new();
        for tag in meta.tags() {
            let n = all.iter().filter(|(id, _)| meta.has_tag(kind, id, &tag)).count();
            if n > 0 {
                tags.push((tag, n));
            }
        }
        let tid = ui.scope_id().with("tag");
        let mut tag: String = ui.data_mut(|d| d.get_temp(tid).unwrap_or_default());
        if !tags.iter().any(|(t, _)| *t == tag) {
            tag.clear();
        }
        if !tags.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Tags");
                for (t, n) in &tags {
                    if ui.selectable_label(tag == *t, format!("{t} ({n})")).clicked() {
                        tag = if tag == *t { String::new() } else { t.clone() };
                    }
                }
            });
        }
        // The packs they came from (`editor/meta.ron`): one at a time, or all.
        let pack_of = |id: &str| meta.of(kind, id).and_then(|m| m.origin.as_ref()).map(|o| o.pack.clone());
        let mut packs: Vec<(String, String, usize)> = Vec::new();
        for (id, _) in all {
            if let Some(p) = pack_of(id) {
                match packs.iter_mut().find(|(x, ..)| *x == p) {
                    Some(e) => e.2 += 1,
                    None => {
                        let title = meta.packs.get(&p).map(|c| c.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| p.clone());
                        packs.push((p, title, 1));
                    }
                }
            }
        }
        packs.sort_by_key(|(_, t, _)| t.to_lowercase());
        let pid = ui.scope_id().with("pack");
        let mut pack: String = ui.data_mut(|d| d.get_temp(pid).unwrap_or_default());
        if !packs.iter().any(|(p, ..)| *p == pack) {
            pack.clear();
        }
        if !packs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("From pack");
                for (p, title, n) in &packs {
                    let r = ui.selectable_label(pack == *p, format!("{title} ({n})")).on_hover_text("Only what came from this pack (the Library tab installs packs)");
                    if r.clicked() {
                        pack = if pack == *p { String::new() } else { p.clone() };
                    }
                }
            });
        }
        let f = filter.trim().to_lowercase();
        let in_category = |id: &str| category.is_empty() || cats.and_then(|c| c.get(id)).is_some_and(|(_, l)| *l == category);
        let tagged = |id: &str| tag.is_empty() || meta.has_tag(kind, id, &tag);
        let from_pack = |id: &str| pack.is_empty() || pack_of(id).as_deref() == Some(pack.as_str());
        let rows: Vec<&(String, String)> = all.iter().filter(|(id, name)| shown(id) && in_category(id) && tagged(id) && from_pack(id) && (f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f))).collect();
        // Several chosen at once (Ctrl+click a card, a row's box): tagged, moved, deleted together.
        let sid = ui.scope_id().with("chosen");
        let mut chosen: std::collections::BTreeSet<String> = ui.data_mut(|d| d.get_temp(sid).unwrap_or_default());
        chosen.retain(|id| all.iter().any(|(i, _)| i == id));
        if chosen.is_empty() {
            // (The row is always there: choosing the first doesn't push everything down.)
            ui.horizontal(|ui| {
                ui.set_min_height(ui.spacing().interact_size.y);
                ui.weak("Choose several (Ctrl+click a card, a row's box; Shift+click for all from the one before) to tag, move, change or delete them together.");
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{} chosen", chosen.len()));
                let what = count_of(chosen.len(), kind.label());
                if let Some(t) = name_menu(ui, "Tag…", "A tag of your own", &meta.tags(), None) {
                    self.ws.begin(&format!("Tag {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.tags.push(t.clone()));
                    }
                }
                if let Some(t) = name_menu(ui, "Untag…", "", &tags.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>(), None) {
                    self.ws.begin(&format!("Untag {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.tags.retain(|x| !x.eq_ignore_ascii_case(&t)));
                    }
                }
                if let Some(folder) = name_menu(ui, "Move to folder…", "A folder: Village/People", &meta.folders(), Some("No folder")) {
                    self.ws.begin(&format!("Move {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.folder = folder.clone());
                    }
                }
                if ui.button("Favourite").clicked() {
                    self.ws.begin(&format!("Favourite {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.favorite = true);
                    }
                }
                if rustpg_content::library::KINDS.contains(&kind) && ui.button("Share…").on_hover_text("Writes those chosen as one pack file, each with what it needs").clicked() {
                    self.asks.push(Ask::Share(chosen.iter().map(|id| (kind, id.clone())).collect()));
                }
                if ui.button("Delete").on_hover_text("Each is refused while something still uses it").clicked() {
                    for id in &chosen {
                        self.asks.push(Ask::Run(format!("defs.delete {} {id}", kind.name())));
                    }
                    chosen.clear();
                }
                if ui.button("Choose all shown").clicked() {
                    chosen.extend(rows.iter().map(|(id, _)| id.clone()));
                }
                if ui.button("Choose none").clicked() {
                    chosen.clear();
                }
            });
        }
        ui.weak(if rows.len() == all.len() { format!("{}", all.len()) } else { format!("{} of {}", rows.len(), all.len()) });
        ui.separator();
        // Nothing of this kind yet: what belongs here, and the ways to the first one.
        if all.is_empty() {
            let (one, many) = (lower(kind.label()), lower(&plural(kind.label())));
            ui.add_space(6.0);
            ui.label(format!("This game has no {many} yet."));
            ui.weak(editor_core::defs::about(kind));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(format!("New {one}…")).on_hover_text("Blank, or from a file where the kind takes one").clicked() {
                    self.asks.push(Ask::New(Some(kind)));
                }
                if rustpg_content::library::KINDS.contains(&kind) && ui.button("Take some from the asset library").on_hover_text("Ready-made ones: tick what you want, they come with what they need").clicked() {
                    self.asks.push(Ask::Library(Some(kind)));
                }
            });
        } else if rows.is_empty() {
            ui.add_space(6.0);
            ui.weak(format!("None of the {} fits what is typed and picked above.", all.len()));
        }
        let mut open = None;
        if view == 2 {
            let ids: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            open = self.kind_table(ui, kind, &ids, &mut chosen);
        } else if view == 1 {
            let order: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            for (id, name) in &rows {
                ui.horizontal(|ui| {
                    let mut on = chosen.contains(id);
                    let r = ui.checkbox(&mut on, "").on_hover_text("Choose it, to tag, move or delete several at once (Shift+click: all from the one before)");
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Choose {id}")));
                    if r.changed() {
                        crate::bulkbar::choose(ui, kind, &order, id, on, &mut chosen);
                    }
                    if let (true, Some(rs)) = (pictures, self.rs) {
                        crate::thumbs::boxed(ui, 22.0, || self.thumbs.of(self.ws, rs, kind, id));
                    }
                    if ui.selectable_label(false, name.as_str()).clicked() {
                        open = Some(id.clone());
                    }
                    if name != id {
                        ui.weak(id.as_str());
                    }
                    if let Some((error, text)) = marks.problems_of(kind, id).first() {
                        ui.colored_label(if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, text);
                    } else if marks.is_unused(kind, id) {
                        ui.weak("unused");
                    }
                    if let Some(m) = meta.of(kind, id) {
                        if !m.folder.is_empty() {
                            ui.weak(format!("in {}", m.folder));
                        }
                        for t in &m.tags {
                            ui.weak(format!("#{t}"));
                        }
                    }
                });
            }
        } else if let Some(rs) = self.rs {
            let order: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            // (A name several have doesn't say which one it is: those cards show their ids too.)
            let mut named: std::collections::HashMap<&str, usize> = Default::default();
            all.iter().for_each(|(_, name)| *named.entry(name.as_str()).or_default() += 1);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (id, name) in &rows {
                    let mark = marks.color(ui, kind, id);
                    let r = crate::thumbs::card_with_id(ui, name, id, named.get(name.as_str()).is_some_and(|n| *n > 1), chosen.contains(id), mark, || self.thumbs.of(self.ws, rs, kind, id));
                    // Ctrl+click chooses (several at once), Shift+click all from the one before; a plain click opens.
                    if r.clicked() && ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                        let on = !chosen.contains(id);
                        crate::bulkbar::choose(ui, kind, &order, id, on, &mut chosen);
                    } else if r.clicked() {
                        open = Some(id.clone());
                    }
                }
            });
        }
        if let Some(id) = open {
            self.asks.push(Ask::Open(Tab::Def(kind, id)));
        }
        ui.data_mut(|d| {
            d.insert_temp(fid, filter);
            d.insert_temp(cid, category);
            d.insert_temp(wid, which);
            d.insert_temp(tid, tag);
            d.insert_temp(pid, pack);
            d.insert_temp(sid, chosen);
            d.insert_persisted(lid, view);
        });
    }

    /// A kind as a table: a row per definition, a column per field that fits into a cell (the
    /// *Columns* menu picks which), cells changed in place. A click on a column's head sorts by
    /// it. A change in a chosen row is made in every chosen row. Returns the id to open.
    fn kind_table(&mut self, ui: &mut egui::Ui, kind: RefKind, ids: &[String], chosen: &mut std::collections::BTreeSet<String>) -> Option<String> {
        use editor_core::schema::{self, Shape};
        let node = schema::of_kind(kind)?;
        let Shape::Struct(fields) = node.shape() else { return None };
        let cells: Vec<&schema::Field> = fields.iter().filter(|f| f.key != "id" && crate::form::fits_cell(f)).collect();
        // The columns: as chosen before, else the first section's fields.
        let col_id = egui::Id::unique(("columns", kind.name()));
        let first: Vec<String> = schema::sections(node.ty).first().map(|(_, list)| list.split_whitespace().filter(|k| !k.starts_with('~')).map(str::to_string).collect()).unwrap_or_default();
        let mut columns: Vec<String> = ui.data_mut(|d| d.get_persisted(col_id)).unwrap_or_else(|| cells.iter().filter(|f| first.is_empty() || first.iter().any(|k| k == f.key)).take(7).map(|f| f.key.to_string()).collect());
        let sort_id = ui.scope_id().with("sort");
        let mut sort: (String, bool) = ui.data_mut(|d| d.get_temp(sort_id).unwrap_or_default());
        ui.horizontal(|ui| {
            ui.menu_button("Columns", |ui| {
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for f in &cells {
                        let mut on = columns.iter().any(|c| c == f.key);
                        if ui.checkbox(&mut on, f.label()).changed() {
                            if on {
                                columns.push(f.key.to_string());
                            } else {
                                columns.retain(|c| c != f.key);
                            }
                        }
                    }
                });
            });
            if !chosen.is_empty() {
                ui.weak(format!("A change in a chosen row is made in all {} chosen.", chosen.len()));
            }
        });
        // A field of all the chosen rows at once: set, added to, by a percentage or a formula.
        crate::bulkbar::show(ui, self.ws, kind, chosen, &columns, &sort.0);
        // (In the definition's order, whatever order they were ticked in.)
        let shown: Vec<&schema::Field> = cells.iter().copied().filter(|f| columns.iter().any(|c| c == f.key)).collect();
        // Sorted by a column: the order is worked out again when something changed.
        let mut order: Vec<String> = ids.to_vec();
        if !sort.0.is_empty() {
            let stamp = format!("{}|{}|{}|{}|{}", sort.0, sort.1, self.ws.timeline.status(), ids.len(), ids.first().map_or("", String::as_str));
            let cache_id = ui.scope_id().with("order");
            let cached: Option<(String, Vec<String>)> = ui.data_mut(|d| d.get_temp(cache_id));
            order = match cached {
                Some((s, o)) if s == stamp => o,
                _ => {
                    let blank = shown.iter().find(|f| f.key == sort.0).map(|f| f.node.blank()).unwrap_or(serde_json::Value::Null);
                    let mut keyed: Vec<(serde_json::Value, String)> = ids.iter().map(|id| (self.ws.def_value(kind, id).and_then(|v| v.get(&sort.0).cloned()).unwrap_or_else(|| blank.clone()), id.clone())).collect();
                    keyed.sort_by(|(a, _), (b, _)| {
                        let by_number = a.as_f64().zip(b.as_f64()).map(|(x, y)| x.total_cmp(&y));
                        let o = by_number.unwrap_or_else(|| a.as_str().map(str::to_lowercase).unwrap_or_else(|| a.to_string()).cmp(&b.as_str().map(str::to_lowercase).unwrap_or_else(|| b.to_string())));
                        if sort.1 {
                            o.reverse()
                        } else {
                            o
                        }
                    });
                    let o: Vec<String> = keyed.into_iter().map(|(_, id)| id).collect();
                    ui.data_mut(|d| d.insert_temp(cache_id, (stamp, o.clone())));
                    o
                }
            };
        }
        let row_height = ui.spacing().interact_size.y + 2.0;
        let name_width = 250.0;
        let mut open = None;
        let mut edits: Vec<(String, String, serde_json::Value)> = Vec::new();
        let mut asks = Vec::new();
        let pictures = crate::thumbs::has_pictures(kind);
        let names: std::collections::HashMap<&str, &str> = self.lists.iter().find(|(k, _)| *k == kind).map(|(_, l)| l.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect()).unwrap_or_default();
        egui::ScrollArea::horizontal().id_salt("table").show(ui, |ui| {
            // The heads: a click sorts by the column, another turns the order round.
            let mut heads: Vec<egui::Id> = Vec::new();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(name_width + 26.0, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(name_width + 26.0);
                    if ui.selectable_label(sort.0.is_empty(), kind.label()).on_hover_text("In the order of the project's file").clicked() {
                        sort = Default::default();
                    }
                });
                for f in &shown {
                    ui.allocate_ui_with_layout(egui::vec2(crate::form::cell_width(f), row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(crate::form::cell_width(f));
                        let mark = if sort.0 == f.key { if sort.1 { "  v" } else { "  ^" } } else { "" };
                        let r = ui.selectable_label(sort.0 == f.key, format!("{}{mark}", f.label()));
                        heads.push(r.id);
                        let help = f.node.help();
                        if r.clicked() {
                            sort = if sort.0 == f.key { (sort.0.clone(), !sort.1) } else { (f.key.to_string(), false) };
                        }
                        if !help.is_empty() {
                            r.on_hover_text(help);
                        }
                    });
                }
            });
            ui.separator();
            let height = (ui.available_height() - 4.0).max(row_height * 6.0);
            egui::ScrollArea::vertical().id_salt("rows").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, order.len(), |ui, range| {
                let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib: None });
                let pictures_for = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: true, compact: true, pictures: pictures_for, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
                for id in &order[range] {
                    let Some(mut value) = self.ws.def_value(kind, id) else { continue };
                    ui.push_id(id.as_str(), |ui| {
                        ui.horizontal(|ui| {
                            let mut on = chosen.contains(id);
                            let r = ui.checkbox(&mut on, "");
                            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Choose {id}")));
                            if r.changed() {
                                // (Shift+click: every row from the one before, as the table is sorted.)
                                crate::bulkbar::choose(ui, kind, &order, id, on, chosen);
                            }
                            ui.allocate_ui_with_layout(egui::vec2(name_width, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(name_width);
                                if pictures {
                                    crate::thumbs::boxed(ui, row_height - 2.0, || cx.pictures.as_mut().and_then(|p| p.of(kind, id)));
                                }
                                let name = names.get(id.as_str()).copied().unwrap_or(id.as_str());
                                if ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click())).on_hover_text(format!("Open {name}  ({id})")).clicked() {
                                    open = Some(id.clone());
                                }
                            });
                            let Some(map) = value.as_object_mut() else { return };
                            for (f, head) in shown.iter().zip(&heads) {
                                ui.allocate_ui_with_layout(egui::vec2(crate::form::cell_width(f), row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(crate::form::cell_width(f));
                                    ui.push_id(f.key, |ui| {
                                        if crate::form::cell(ui, &mut cx, f, map, *head) {
                                            edits.push((id.clone(), f.key.to_string(), map.get(f.key).cloned().unwrap_or(serde_json::Value::Null)));
                                        }
                                    });
                                });
                            }
                        });
                    });
                }
                asks.append(&mut cx.asks);
            });
        });
        // A change: in its row, and in every chosen row when the row is one of them.
        for (id, key, new) in edits {
            let targets: Vec<String> = if chosen.contains(&id) { chosen.iter().cloned().collect() } else { vec![id] };
            if targets.len() > 1 {
                let step = format!("Change {} of {}", key.replace('_', " "), count_of(targets.len(), kind.label()));
                crate::toasts::say(&step);
                self.ws.begin(&step);
            }
            for target in targets {
                let Some(mut value) = self.ws.def_value(kind, &target) else { continue };
                value[key.as_str()] = new.clone();
                if let Err(e) = self.ws.set_def_value(kind, &target, value) {
                    self.ws.set_status(format!("{target}: {e}"));
                }
            }
        }
        for ask in asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        ui.data_mut(|d| {
            d.insert_persisted(col_id, columns);
            d.insert_temp(sort_id, sort);
        });
        open
    }
}

#[cfg(test)]
mod ui_tests {
    use std::path::{Path, PathBuf};

    use eframe::egui;
    use editor_core::{Gpu, Workspace};
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;
    use rustpg_engine::crafting::RecipeDef;
    use rustpg_engine::defs::ItemDef;
    use rustpg_engine::inventory::ItemStack;
    use rustpg_engine::refactor::RefKind;

    use crate::shell::{Shell, Tab};

    /// A game with five items, the tab of its items in front: two are called *Old rope*; the torch is what a recipe makes.
    fn items(name: &str, gpu: Gpu) -> (Shell, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-kindpage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::config_dir_here(Some(dir.join("config")));
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        editor_core::files::create_project(&game).unwrap();
        let mut ws = Workspace::new(game, gpu).unwrap();
        for (id, name, cost) in [("dagger", "Dagger", 200), ("rope", "Old rope", 100), ("hemp", "Old rope", 30), ("lantern", "Lantern", 500), ("torch", "Torch", 50)] {
            let mut d = ItemDef::fresh(id);
            (d.name, d.cost_cp) = (name.into(), cost);
            ws.project.db.items.push(d);
        }
        let recipe: RecipeDef = serde_json::from_value(serde_json::json!({ "id": "torches", "result": "torch" })).unwrap();
        ws.project.db.recipes.push(RecipeDef { ingredients: vec![ItemStack::new("hemp", 1)], ..recipe });
        ws.project.db.reindex();
        ws.history_frame(None);
        let mut shell = Shell::around(ws, Default::default());
        shell.show_tab(Tab::Kind(RefKind::Item));
        (shell, dir)
    }

    fn done(dir: &Path) {
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The items the tab shows, in its order (each row's box), and those chosen.
    fn rows(h: &Harness<Shell>) -> (Vec<String>, Vec<String>) {
        let mut shown = Vec::new();
        let mut chosen = Vec::new();
        for n in h.query_all_by_role(egui::accesskit::Role::CheckBox) {
            let node = n.accesskit_node();
            if let Some(id) = node.label().and_then(|l| l.strip_prefix("Choose ").map(str::to_string)) {
                if node.toggled() == Some(egui::accesskit::Toggled::True) || node.is_selected() == Some(true) {
                    chosen.push(id.clone());
                }
                shown.push(id);
            }
        }
        (shown, chosen)
    }

    fn click(h: &mut Harness<Shell>, label: &str) {
        h.get_by(|n| n.label().as_deref() == Some(label) && n.role() != egui::accesskit::Role::Label).click();
        h.run_steps(3);
    }

    /// A name typed into one of the bar's menus (*Tag…*, *Move to folder…*), Enter.
    fn name_in(h: &mut Harness<Shell>, menu: &str, name: &str) {
        click(h, menu);
        h.run_steps(2);
        let field = h.query_all_by_role(egui::accesskit::Role::TextInput).find(|n| n.is_focused()).expect("the menu's field has the keys");
        field.type_text(name);
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
    }

    fn step(h: &Harness<Shell>) -> (usize, String) {
        let t = &h.state().ws.timeline;
        (t.done.len(), t.done.last().map(|c| c.label.clone()).unwrap_or_default())
    }

    #[test]
    fn a_kinds_list_is_filtered_and_those_chosen_are_tagged_moved_and_deleted_together() {
        let (shell, dir) = items("list", Gpu::No);
        let mut h = Harness::builder().with_size(egui::vec2(1800.0, 900.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        // Without a graphics device a list, in the order of the file.
        let all = ["dagger", "rope", "hemp", "lantern", "torch"];
        assert_eq!(rows(&h), (all.map(String::from).to_vec(), vec![]));
        // Filtered by a part of the name (or the id), whatever the case.
        let filter = |h: &mut Harness<Shell>, text: &str| {
            h.get_by_label("Filter the items").click();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.key_press(egui::Key::Backspace);
            h.run_steps(2);
            h.get_by_label("Filter the items").type_text(text);
            h.run_steps(3);
        };
        filter(&mut h, "zzz");
        assert_eq!(rows(&h).0.len(), 0);
        h.get_by_label("None of the 5 fits what is typed and picked above.");
        filter(&mut h, "ROPE");
        assert_eq!(rows(&h).0, ["rope", "hemp"]);
        h.get_by_label("2 of 5");
        // All shown, not all there are; still chosen when the filter is gone.
        click(&mut h, "Choose rope");
        h.get_by_label("1 chosen");
        click(&mut h, "Choose all shown");
        filter(&mut h, "");
        assert_eq!(rows(&h), (all.map(String::from).to_vec(), vec!["rope".into(), "hemp".into()]));
        // Tagged, put in a folder, made favourites: a step each, for both.
        let (before, _) = step(&h);
        name_in(&mut h, "Tag…", "cord");
        assert_eq!(step(&h), (before + 1, "Tag 2 items".into()));
        name_in(&mut h, "Move to folder…", "Gear/Ropes");
        assert_eq!(step(&h), (before + 2, "Move 2 items".into()));
        click(&mut h, "Favourite");
        assert_eq!(step(&h), (before + 3, "Favourite 2 items".into()));
        let marks = |h: &Harness<Shell>, id: &str| h.state().ws.meta.of(RefKind::Item, id).map(|m| (m.tags.clone(), m.folder.clone(), m.favorite)).unwrap_or_default();
        for id in ["rope", "hemp"] {
            assert_eq!(marks(&h, id), (vec!["cord".to_string()], "Gear/Ropes".to_string(), true), "{id}");
        }
        assert_eq!(marks(&h, "torch"), Default::default());
        // The tag is a filter now, taken away again by a second click.
        click(&mut h, "cord (2)");
        assert_eq!(rows(&h).0, ["rope", "hemp"]);
        click(&mut h, "cord (2)");
        assert_eq!(rows(&h).0.len(), 5);
        // One undo takes one step back from both.
        h.state_mut().run("edit.undo").unwrap();
        h.run_steps(3);
        assert!(!marks(&h, "rope").2 && !marks(&h, "hemp").2 && marks(&h, "hemp").1 == "Gear/Ropes");
        // Deleted together: the hemp a recipe uses stays, and the window says why.
        click(&mut h, "Delete");
        let db = &h.state().ws.project.db;
        assert_eq!(db.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["dagger", "hemp", "lantern", "torch"]);
        assert!(rows(&h).1.is_empty());
        let said = h.state_mut().toasts_word(&[]);
        assert!(said.iter().any(|t| t.contains("hemp") && t.contains("used")), "{said:?}");
        // Chosen and let go; a click on a name opens it.
        click(&mut h, "Choose torch");
        click(&mut h, "Choose none");
        assert!(rows(&h).1.is_empty());
        click(&mut h, "Lantern");
        assert!(h.state().has_tab(&Tab::Def(RefKind::Item, "lantern".into())));
        done(&dir);
    }

    #[test]
    fn a_kinds_table_is_sorted_both_ways_and_a_cell_changes_every_chosen_row() {
        let (shell, dir) = items("table", Gpu::No);
        let mut h = Harness::builder().with_size(egui::vec2(2200.0, 900.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        click(&mut h, "Table");
        assert_eq!(rows(&h).0, ["dagger", "rope", "hemp", "lantern", "torch"]);
        // By name, the other way round, and back to the file's order (the head over the names).
        let head = |h: &mut Harness<Shell>, label: &str| {
            h.get_by(|n| n.label().as_deref() == Some(label) && n.role() == egui::accesskit::Role::Button).click();
            h.run_steps(3);
        };
        head(&mut h, "Name");
        assert_eq!(rows(&h).0, ["dagger", "lantern", "rope", "hemp", "torch"]);
        head(&mut h, "Name  ^");
        assert_eq!(rows(&h).0, ["torch", "rope", "hemp", "lantern", "dagger"]);
        head(&mut h, "Item");
        assert_eq!(rows(&h).0, ["dagger", "rope", "hemp", "lantern", "torch"]);
        // The dagger and the lantern chosen: a new name in the dagger's cell is the lantern's too, in one step.
        click(&mut h, "Choose dagger");
        click(&mut h, "Choose lantern");
        h.get_by_label("A change in a chosen row is made in all 2 chosen.");
        let (before, _) = step(&h);
        let cell = |h: &Harness<Shell>| h.query_all_by_role(egui::accesskit::Role::TextInput).filter(|n| n.accesskit_node().value().as_deref() == Some("Dagger")).map(|n| n.rect().center()).next().expect("the name's cell");
        let at = cell(&h);
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("Relic".into()));
        h.run_steps(3);
        let names = |h: &Harness<Shell>| h.state().ws.project.db.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&h), ["Relic", "Old rope", "Old rope", "Relic", "Torch"]);
        assert_eq!(step(&h), (before + 1, "Change name of 2 items".into()));
        h.state_mut().run("edit.undo").unwrap();
        h.run_steps(3);
        assert_eq!(names(&h), ["Dagger", "Old rope", "Old rope", "Lantern", "Torch"]);
        done(&dir);
    }

    /// The cards need the pictures' graphics device: skipped without one, as the kept pictures are.
    #[test]
    fn a_kinds_cards_are_chosen_with_ctrl_and_shift_and_a_plain_click_opens_one() {
        use crate::snapshots::{settle, window, Graphics};
        let Some(g) = Graphics::start() else { return };
        let (shell, dir) = items("cards", Gpu::Yes);
        let mut h = window(&g, shell);
        settle(&mut h);
        // Pictures first where there are some: no boxes; two of one name show their ids.
        let cards = ["Dagger", "Old rope  (rope)", "Old rope  (hemp)", "Lantern", "Torch"];
        assert!(h.query_by_label("Choose dagger").is_none());
        let place = |h: &Harness<'static, crate::snapshots::Window>, card: &str| h.get_by(|n| n.label().as_deref() == Some(card) && n.role() == egui::accesskit::Role::Button).rect();
        let places = cards.map(|c| place(&h, c));
        assert!(places.windows(2).all(|p| (p[0].top(), p[0].left()) < (p[1].top(), p[1].left())), "in the file's order: {places:?}");
        let press = |h: &mut Harness<'static, crate::snapshots::Window>, card: &str, with: egui::Modifiers| {
            h.get_by(|n| n.label().as_deref() == Some(card) && n.role() == egui::accesskit::Role::Button).click_modifiers(with);
            h.run_steps(3);
        };
        press(&mut h, "Old rope  (rope)", egui::Modifiers::COMMAND);
        h.get_by_label("1 chosen");
        press(&mut h, "Lantern", egui::Modifiers::SHIFT);
        h.get_by_label("3 chosen");
        press(&mut h, "Old rope  (hemp)", egui::Modifiers::COMMAND);
        h.get_by_label("2 chosen");
        assert!(!h.state().shell.has_tab(&Tab::Def(RefKind::Item, "lantern".into())), "choosing opens nothing");
        press(&mut h, "Favourite", egui::Modifiers::NONE);
        let favorites: Vec<&str> = ["dagger", "rope", "hemp", "lantern", "torch"].into_iter().filter(|id| h.state().shell.ws.meta.of(RefKind::Item, id).is_some_and(|m| m.favorite)).collect();
        assert_eq!(favorites, ["rope", "lantern"]);
        // The same two are chosen in the list, and the cards come back.
        press(&mut h, "List", egui::Modifiers::NONE);
        assert!(h.query_by_label("Choose dagger").is_some() && h.query_by_label("2 chosen").is_some());
        press(&mut h, "Pictures", egui::Modifiers::NONE);
        press(&mut h, "Torch", egui::Modifiers::NONE);
        assert!(h.state().shell.has_tab(&Tab::Def(RefKind::Item, "torch".into())));
        drop(h);
        done(&dir);
    }
}
