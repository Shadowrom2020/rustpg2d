//! A definition's tab: its form with its workshop, its buttons, the creator's own order (favourite, folder, tags) and notes,
//! *Try it* on its events; and the tabs that put a canvas beside the form (a cut-scene, a structure, a visual script, a world map).

use eframe::egui;
use editor_core::search::Target;
use rustpg_engine::refactor::RefKind;

use crate::menus::name_menu;
use crate::shell::{count_of, material_key, Ask, PlayFrom, Tab, Viewer};

/// Under the player's character's empty *Class*: where the player's class comes from, with the
/// character creator on (`creator`) or off.
fn player_class_note(creator: bool) -> String {
    if creator {
        "The character creator is on (Hero & party): it gives the player's race, class and scores, so this Race, Class, Level and Stat block aren't used for the player. Turned off, a new game takes them from here.".into()
    } else {
        format!("The character creator is off (Hero & party): a new game makes the hero from here; without a Class it has none (a plain level 1 hero) until a Set class action. {} {}", editor_core::chardoc::PLAYER_TAKEN, editor_core::chardoc::PLAYER_LEFT_OUT)
    }
}

impl Viewer<'_> {
    pub(crate) fn definition(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let key = (kind, id.to_string());
        let Some(saved) = self.ws.def_value(kind, id) else {
            self.forms.remove(&key);
            ui.weak(format!("{} \"{id}\" is gone (renamed or deleted).", kind.label()));
            return;
        };
        ui.horizontal(|ui| {
            if let (true, Some(rs)) = (crate::thumbs::has_pictures(kind), self.rs) {
                crate::thumbs::boxed(ui, 56.0, || self.thumbs.of(self.ws, rs, kind, id));
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.heading(saved.get("name").or(saved.get("title")).and_then(|n| n.as_str()).filter(|n| !n.is_empty()).unwrap_or(id));
                    ui.weak(format!("{} · {id}", kind.label()));
                });
                self.definition_buttons(ui, kind, id);
                self.meta_row(ui, kind, id);
            });
        });
        self.notes(ui, kind, id);
        // (A quest's designer below says what the check found of it, with its own worries: once.)
        let listed = if kind == RefKind::Quest { &[][..] } else { self.marks.problems_of(kind, id) };
        for (error, text) in listed.iter().take(6) {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, if *error { "Error" } else { "Warning" });
                ui.label(text);
            });
        }
        if self.marks.is_unused(kind, id) {
            ui.weak("Nothing uses it (no other definition, map, setting or script names it).");
        }
        if self.ws.usages.of.as_ref().is_some_and(|(k, i)| *k == kind && i == id) {
            egui::CollapsingHeader::new("Used by").default_open(true).show(ui, |ui| {
                for u in &self.ws.usages.list {
                    if ui.link(format!("{}: {}", u.target.describe(), u.label)).clicked() {
                        match &u.target {
                            Target::Def(k, i) => self.asks.push(Ask::Open(Tab::Def(*k, i.clone()))),
                            Target::Map(m) | Target::MapTriggers(m) | Target::Entity(m, _) | Target::Zone(m, _) => self.asks.push(Ask::Open(Tab::Map(m.clone()))),
                            _ => {}
                        }
                    }
                }
            });
        }
        ui.separator();
        if crate::iconblock::has_icon(kind) {
            let pages = &mut *self.pages;
            pages.icons.show(ui, self.ws, self.rs.map(|rs| (&mut *self.thumbs, rs)), &mut pages.pixels, kind, id);
            ui.separator();
        }
        if kind == RefKind::Cutscene {
            self.timeline(ui, id);
            ui.separator();
        }
        if kind == RefKind::Prop {
            let stage = self.pages.stages.entry(id.to_string()).or_default();
            stage.show(ui, self.ws, self.rs, self.thumbs, id);
            if std::mem::take(&mut stage.wants_art) {
                self.asks.push(Ask::Art(RefKind::Prop, id.to_string()));
            }
            ui.separator();
        }
        if kind == RefKind::Item {
            self.pages.item_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Quest {
            if let Some(t) = crate::questshop::show(ui, self.ws, id) {
                self.asks.push(Ask::GoTo(t));
            }
            ui.separator();
        }
        if kind == RefKind::Animation {
            self.pages.anim_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Character {
            let figure = self.pages.figures.entry(id.to_string()).or_default();
            figure.show(ui, self.ws, self.rs, self.thumbs, id);
            if let Some((map, uid)) = figure.go_to.take() {
                self.asks.push(Ask::GoTo(Target::Entity(map, uid)));
            }
            ui.separator();
        }
        if kind == RefKind::Model {
            self.pages.model_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Material {
            self.pages.pixels.entry(material_key(id)).or_insert_with(crate::pixeledit::PixelEdit::of_material).show(ui, self.ws, id, None);
            ui.separator();
        }
        if kind == RefKind::Sound {
            self.pages.sounds.entry(id.to_string()).or_default().show(ui, self.ws, id);
            ui.separator();
        }
        if kind == RefKind::Spell {
            self.pages.spells.entry(id.to_string()).or_default().show(ui, self.ws, id);
            ui.separator();
        }
        if kind == RefKind::Texture {
            let stage = self.pages.textures.entry(id.to_string()).or_default();
            stage.show(ui, self.ws, self.rs, self.thumbs, id);
            let frame = stage.frame;
            self.pages.pixels.entry(id.to_string()).or_default().show(ui, self.ws, id, frame);
            ui.separator();
        }
        // What the project check found wrong, marked at its fields.
        crate::form::set_problems(self.field_problems(kind, id));
        // (Pickers offer what the asset library has, too: *From library…*.)
        self.ws.lib.ensure_loaded();
        crate::form::library_of(self.ws.lib.lib.as_ref());
        // The form shows what was typed last, also while that isn't a valid definition yet.
        let mut value = self.forms.get(&key).map_or_else(|| saved.clone(), |(v, _)| v.clone());
        let pass = ui.ctx().cumulative_pass_nr();
        let lib = self.rs.and_then(|rs| self.pages.library.form_pictures(self.ws, rs, pass));
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        // (A tab narrower than a form's labels and fields: its rows shrink to it, as the
        // Inspector's do, rather than run off its right edge.)
        let was_narrow = crate::form::is_narrow(ui.ctx());
        crate::form::set_narrow(ui.ctx(), was_narrow || ui.available_width() < crate::form::NARROW_BELOW);
        // (A prop's or a character's events are tried for a placed one of it: *Try it*.)
        let tryable = matches!(kind, RefKind::Prop | RefKind::Character);
        crate::sheet::set_tryable(ui.ctx(), tryable);
        // (Whether the player's class is taken from the hero's form: said where one would add it.)
        let player = kind == RefKind::Character && self.ws.project.config.player == id;
        let creator = self.ws.project.config.creation.enabled;
        crate::form::set_field_note(ui.ctx(), player.then(|| crate::form::FieldNote { key: "class", text: player_class_note(creator) }));
        let changed = match editor_core::schema::of_kind(kind) {
            // (A world map's places and routes are drawn on its picture, each with its own form.)
            Some(node) if kind == RefKind::WorldMap => crate::form::sections_ui(ui, &mut cx, node, &mut value, editor_core::schema::WORLD_MAP_OWN_SECTIONS),
            Some(node) => crate::form::definition_ui(ui, &mut cx, node, &mut value),
            None => crate::form::value_ui(ui, kind.label(), &mut value),
        };
        crate::form::set_field_note(ui.ctx(), None);
        crate::sheet::set_tryable(ui.ctx(), false);
        let tried = crate::sheet::take_tried(ui.ctx()).filter(|_| tryable);
        crate::form::set_narrow(ui.ctx(), was_narrow);
        crate::form::set_problems(Vec::new());
        let said = std::mem::take(&mut cx.said);
        for ask in cx.asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        if changed {
            match crate::form::take(self.ws, kind, id, value.clone(), &said) {
                Ok(()) => {
                    self.forms.remove(&key);
                }
                Err(e) => {
                    self.forms.insert(key.clone(), (value, e));
                }
            }
        }
        if let Some((_, why)) = self.forms.get(&key) {
            ui.separator();
            ui.colored_label(ui.visuals().error_fg_color, format!("Not taken yet: {why}"));
            if ui.button("Back to how it was").clicked() {
                self.forms.remove(&key);
            }
        }
        if let Some((on, k)) = tried {
            self.try_definition(kind, id, on, k);
        }
    }

    /// *Try it* on event `k` of definition `id` (a prop or a character), in its own tab: played
    /// for a placed one of it (on the start map first), the hero beside it, that event alone
    /// raised. Without a placed one, for a stand-in of it put beside the hero on the start map,
    /// in the running game alone.
    fn try_definition(&mut self, kind: RefKind, id: &str, on: serde_json::Value, k: usize) {
        let Some(ek) = editor_core::mapedit::entity_kind(kind) else { return };
        let Ok(trigger) = serde_json::from_value::<rustpg_engine::events::TriggerOn>(on.clone()) else { return };
        let name = self.ws.def_label(ek, id);
        // (The form shows what was typed last: the event tried is the definition's as saved.)
        if self.ws.project.db.def_triggers(ek, id).get(k).is_none_or(|t| t.on != trigger) {
            crate::toasts::refuse("Try it plays the definition as it is: let the change be taken first");
            return;
        }
        let none = |_: RefKind, _: &str| None;
        let when = editor_core::events::trigger_summary(&on, &none);
        let at = Some(rustpg_engine::runtime::EventAt::Definition(k));
        let Some((map, uid, tile)) = self.ws.placed_one(ek, id) else {
            // Placed nowhere: on the start map, a stand-in of it beside the hero (in that game
            // alone: the project doesn't change).
            let Some((map, tile)) = self.ws.start_tile() else {
                let said = format!("{name} isn't placed on any map, and the start map can't be played: Try it needs a map to put a stand-in on");
                crate::toasts::refuse(said.clone());
                self.ws.set_status(said);
                return;
            };
            let what = format!("when {when} ({name}); its definition's event {}, for a stand-in beside the hero on {map} (it is placed nowhere)", k + 1);
            let tried = crate::play::Tried { on: trigger, owner: rustpg_engine::runtime::EventOwner::Map, at, what, stand_in: Some((ek, id.to_string())) };
            self.asks.push(Ask::Try(map, tile, Box::new(tried)));
            return;
        };
        let what = format!("when {when} ({name}); its definition's event {}, for the one on {map}", k + 1);
        let tried = crate::play::Tried { on: trigger, owner: rustpg_engine::runtime::EventOwner::Entity(uid), at, what, stand_in: None };
        self.asks.push(Ask::Try(map, tile, Box::new(tried)));
    }

    /// The problems the project check found in a definition, each at the field it is about
    /// (those no field can be told of stay in the header alone).
    fn field_problems(&self, kind: RefKind, id: &str) -> Vec<crate::form::FieldProblem> {
        let here = Target::Def(kind, id.to_string());
        self.ws
            .problems
            .list
            .iter()
            .filter(|p| p.target == here)
            .filter_map(|p| {
                let pointer = self.ws.problem_field(p)?;
                let missing = p.missing().filter(|(k, _)| k.is_def());
                let library = missing.as_ref().is_some_and(|(k, i)| self.ws.lib.lib.as_ref().is_some_and(|l| l.db.has(*k, i)));
                Some(crate::form::FieldProblem { pointer, error: p.severity == editor_core::problems::Severity::Error, text: editor_core::files::said_text(&p.text), missing, library })
            })
            .collect()
    }

    /// The creator's own order for an asset: favourite, folder, tags.
    fn meta_row(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let m = self.ws.meta.of(kind, id).cloned().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let mut favourite = m.favorite;
            if ui.toggle_value(&mut favourite, "Favourite").on_hover_text("Favourites are listed first in the Project browser").changed() {
                self.ws.meta_edit(kind, id, |m| m.favorite = favourite);
            }
            ui.separator();
            ui.weak("Folder");
            let folder = if m.folder.is_empty() { "none".to_string() } else { m.folder.clone() };
            if let Some(new) = name_menu(ui, &folder, "A folder: Village/People", &self.ws.meta.folders(), Some("No folder")).filter(|f| *f != m.folder) {
                self.ws.meta_edit(kind, id, |m| m.folder = new);
            }
            ui.separator();
            ui.weak("Tags");
            for tag in &m.tags {
                if ui.small_button(format!("{tag}  x")).on_hover_text("Take this tag away").clicked() {
                    self.ws.meta_edit(kind, id, |m| m.tags.retain(|t| t != tag));
                }
            }
            let others: Vec<String> = self.ws.meta.tags().into_iter().filter(|t| !m.tags.iter().any(|x| x.eq_ignore_ascii_case(t))).collect();
            if let Some(tag) = name_menu(ui, "+ Tag", "A tag of your own", &others, None) {
                self.ws.meta_edit(kind, id, |m| m.tags.push(tag));
            }
        });
    }

    /// The creator's notes on an asset (kept when the field is left).
    fn notes(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let noted = self.ws.meta.of(kind, id).map(|m| m.notes.clone()).unwrap_or_default();
        egui::CollapsingHeader::new(if noted.is_empty() { "Notes".to_string() } else { format!("Notes: {}", noted.lines().next().unwrap_or("").chars().take(60).collect::<String>()) }).id_salt("notes").show(ui, |ui| {
            let bid = ui.scope_id().with("text");
            let mut text: String = ui.data_mut(|d| d.get_temp(bid)).unwrap_or_else(|| noted.clone());
            let r = ui.add(egui::TextEdit::multiline(&mut text).hint_text("Notes for yourself: what it is for, what is still to do. The game doesn't see them.").desired_rows(3).desired_width(520.0));
            if r.lost_focus() {
                self.ws.meta_edit(kind, id, |m| m.notes = text.trim_end().to_string());
                ui.data_mut(|d| d.remove::<String>(bid));
            } else if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(bid, text));
            }
        });
    }

    /// What can be done with a definition as a whole.
    fn definition_buttons(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        // (Beside a canvas the form is narrow: the buttons wrap.)
        let wide = ui.available_width() > 620.0;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Rename…").on_hover_text("Its name, and under More its id (every place that names it follows)").clicked() {
                self.asks.push(Ask::Rename(kind, id.to_string()));
            }
            if ui.button("Duplicate…").clicked() {
                self.asks.push(Ask::Palette(format!("defs.duplicate {} {id} ", kind.name())));
            }
            if ui.button("Delete…").on_hover_text("Asks first when something uses it, and says where").clicked() {
                self.asks.push(Ask::Delete(kind, id.to_string()));
            }
            if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Share…").on_hover_text("Writes it as a pack file with what it needs (pictures, sounds, models, the script functions its events call), under your name and a licence: to give to others, or to offer from a web address").clicked() {
                self.asks.push(Ask::Share(vec![(kind, id.to_string())]));
            }
            if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Send to library").on_hover_text("Puts it into the asset library with what it needs (pictures, sounds, models, the script functions its events call), for your other projects. When the library has it, or something it needs, in another version, you are asked whether to replace that or add copies.").clicked() {
                self.pages.library.send(self.ws, vec![(kind, id.to_string())]);
            }
            if ui.button("Find usages").clicked() {
                self.asks.push(Ask::Run(format!("find.usages {} {id}", kind.name())));
            }
            let art = match kind {
                RefKind::Prop => Some("A 3D model of this prop, made by Meshy from its picture and a description"),
                RefKind::Item => Some("A 3D model of this item for characters' hands, made by Meshy from its icon"),
                RefKind::Character => Some("A dialog portrait of this character, drawn by Meshy"),
                RefKind::Model if self.ws.project.db.model(id).is_some_and(|m| m.part.is_none() && m.rig.is_none()) => Some("More animations for this model from Meshy's library"),
                _ => None,
            };
            if let Some(tip) = art {
                if ui.button("Generate art…").on_hover_text(format!("{tip}. Opens Generate art with it filled in: nothing is spent before you say so there.")).clicked() {
                    self.asks.push(Ask::Art(kind, id.to_string()));
                }
            }
            if self.ws.usages.of.as_ref().is_some_and(|(k, i)| *k == kind && i == id) {
                ui.label(count_of(self.ws.usages.list.len(), "usage"));
            }
            let hint = "Also the fields that are rarely needed: values from before the SRD rules, data other tools edit";
            if wide {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(self.show_all, "Show all fields").on_hover_text(hint);
                });
            } else {
                ui.checkbox(self.show_all, "Show all fields").on_hover_text(hint);
            }
        });
    }

    /// A cut-scene's timeline, above its form.
    fn timeline(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(pos) = self.ws.project.db.cutscenes.iter().position(|d| d.id == id) else { return };
        // (Changed on a copy: the form's helpers read the project while the timeline is shown.)
        let mut def = self.ws.project.db.cutscenes[pos].clone();
        let tl = self.pages.timelines.entry(id.to_string()).or_default();
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib: None });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        let (changed, ask) = tl.show(ui, &mut cx, &mut def, &self.ws.refs.targets);
        let time = tl.time;
        if changed {
            self.ws.begin(&format!("Change the cut-scene {}", if def.name.is_empty() { id } else { &def.name }));
            self.ws.project.db.cutscenes[pos] = def;
            self.ws.stale = true;
        }
        // Where everyone is at the playhead, for the map's tab.
        if let (Some(map), Some(preview)) = (self.ws.cutscene_map(id), self.ws.cutscene_preview(id, time)) {
            *self.scrub = Some((map, preview, ui.ctx().cumulative_frame_nr()));
        }
        match ask {
            Some(crate::timeline::Ask::Play(at)) => self.asks.push(Ask::Play(PlayFrom::Cutscene(id.to_string(), at))),
            Some(crate::timeline::Ask::ShowMap) => {
                if let Some(map) = self.ws.cutscene_map(id) {
                    self.asks.push(Ask::Above(Tab::Map(map), Tab::Def(RefKind::Cutscene, id.to_string())));
                }
            }
            None => {}
        }
    }

    /// A structure's tab: the structure as a small map of its own, worked on with the map's
    /// tools; what is done there goes into the definition (`editor_core::structdoc`).
    pub(crate) fn structure(&mut self, ui: &mut egui::Ui, id: &str) {
        let name = match self.ws.open_structure(id) {
            Ok(name) => name,
            Err(_) => {
                ui.weak(format!("Structure \"{id}\" is gone (renamed or deleted)."));
                return;
            }
        };
        egui::Panel::top(egui::Id::unique(("structure head", id))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(rs) = self.rs {
                    crate::thumbs::boxed(ui, 44.0, || self.thumbs.of(self.ws, rs, RefKind::Structure, id));
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let d = self.ws.project.db.structure(id);
                        ui.heading(d.map(|d| d.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(id));
                        ui.weak(format!("Structure · {id}"));
                    });
                    self.definition_buttons(ui, RefKind::Structure, id);
                });
            });
            ui.add_space(2.0);
        });
        self.map(ui, &name);
    }

    /// A visual script's tab: what it is called and takes on the left, its nodes on the canvas.
    pub(crate) fn visual_script(&mut self, ui: &mut egui::Ui, id: &str) {
        egui::Panel::left(egui::Id::unique(("visual script form", id))).default_size((ui.available_width() * 0.3).clamp(220.0, 330.0)).resizable(true).show(ui, |ui| {
            // (A narrow panel: short labels, and fields as wide as it is.)
            crate::form::set_narrow(ui.ctx(), true);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.definition(ui, RefKind::VisualScript, id));
            crate::form::set_narrow(ui.ctx(), false);
        });
        if !self.ws.project.db.has(RefKind::VisualScript, id) {
            self.pages.nodes.remove(id);
            return;
        }
        match self.pages.nodes.entry(id.to_string()).or_default().show(ui, self.ws, id) {
            Some(crate::nodesview::Ask::Open(other)) => self.asks.push(Ask::Open(Tab::Def(RefKind::VisualScript, other))),
            None => {}
        }
    }

    /// A world map's tab: its picture with the places and routes (`worlddoc.rs`), the Outliner
    /// and the selected one's form beside it; the world map's own form there while nothing is
    /// selected.
    pub(crate) fn world_map(&mut self, ui: &mut egui::Ui, id: &str) {
        if !self.ws.project.db.has(RefKind::WorldMap, id) {
            self.pages.world_docs.remove(id);
            self.definition(ui, RefKind::WorldMap, id);
            return;
        }
        let mut doc = self.pages.world_docs.remove(id).unwrap_or_default();
        let mut asks = Vec::new();
        egui::Panel::right(egui::Id::unique(("world map side", id))).default_size((ui.available_width() * 0.34).clamp(260.0, 420.0)).resizable(true).show(ui, |ui| {
            crate::form::set_narrow(ui.ctx(), true);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut parts = crate::worlddoc::Parts { ws: &mut *self.ws, rs: self.rs, lists: self.lists, thumbs: &mut *self.thumbs, show_all: *self.show_all, asks: Vec::new() };
                let own = doc.side(ui, &mut parts, id);
                asks.append(&mut parts.asks);
                if own {
                    self.definition(ui, RefKind::WorldMap, id);
                }
            });
            crate::form::set_narrow(ui.ctx(), false);
        });
        let mut parts = crate::worlddoc::Parts { ws: &mut *self.ws, rs: self.rs, lists: self.lists, thumbs: &mut *self.thumbs, show_all: *self.show_all, asks: Vec::new() };
        doc.show(ui, &mut parts, id);
        asks.append(&mut parts.asks);
        self.pages.world_docs.insert(id.to_string(), doc);
        for ask in asks {
            self.asks.push(match ask {
                crate::worlddoc::Ask::OpenDef(k, i) => Ask::Open(Tab::Def(k, i)),
                crate::worlddoc::Ask::OpenMap(m) => Ask::Open(Tab::Map(m)),
                crate::worlddoc::Ask::New(k) => Ask::New(Some(k)),
                crate::worlddoc::Ask::World => Ask::Open(Tab::World),
            });
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::shell::Shell;
    use crate::shell::ui_tests::{changed, window};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn an_asset_dropped_on_a_field_of_its_kind_names_it_and_another_kind_is_refused() {
        let base = std::env::temp_dir().join(format!("rustpg-dropref-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        for line in ["defs.new character elder", "defs.new item lantern", "defs.new quest errand"] {
            shell.run(line).unwrap();
        }
        let mut h = window(shell);
        h.run_steps(2);
        let steps = h.state().ws.timeline.status();
        let drop = |h: &mut Harness<Shell>, kind: RefKind, id: &str| {
            let at = h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Giver").rect().center();
            egui::DragAndDrop::set_payload(&h.ctx, (kind, id.to_string()));
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
            h.run_steps(2);
        };
        let giver = |h: &Harness<Shell>| h.state().ws.def_value(RefKind::Quest, "errand").unwrap()["giver"].as_str().unwrap_or_default().to_string();
        drop(&mut h, RefKind::Item, "lantern");
        assert_eq!(giver(&h), "", "an item is no giver");
        assert!(h.state_mut().toasts_word(&[]).iter().any(|t| t == "This field names a character, not an item (refused)"), "{:?}", h.state_mut().toasts_word(&[]));
        drop(&mut h, RefKind::Character, "elder");
        assert_eq!(giver(&h), "elder");
        assert_ne!(h.state().ws.timeline.status(), steps, "a step of the history");
        h.state_mut().run("edit.undo").unwrap();
        assert_eq!(giver(&h), "", "one step: one undo");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
