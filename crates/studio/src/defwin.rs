//! *Delete* and *Rename* of a definition, as two small windows instead of command lines.
//!
//! **Delete**: a definition nothing uses goes at once (the toast's *Undo* brings it back); one
//! that is used asks first, with every place that uses it as a link (maps, quests, other
//! definitions, scripts: `Workspace::find_usages`), *Delete anyway* (one step: what pointed at it
//! shows up in the check) or *Cancel*. **Rename**: the new name, and under *More* the new id with
//! how many places follow it. The commands `defs.delete` and `edit.rename` stay for scripts.
//! A map is asked about the same way (the Project browser's menu of a map): *Delete…* lists
//! what leads to it or names it (`Workspace::map_usages`) and runs `map.delete_map`.

use eframe::egui;
use editor_core::search::{Entry, Target};
use editor_core::Workspace;
use rustpg_engine::refactor::RefKind;

/// What a definition is called for the creator: its name (or title), else its id.
fn shown_name(ws: &Workspace, kind: RefKind, id: &str) -> String {
    name_field(ws, kind, id).map(|(_, n)| n).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| id.to_string())
}

/// The field a definition's name is in (`name`, or a quest's `title`), with its text.
fn name_field(ws: &Workspace, kind: RefKind, id: &str) -> Option<(&'static str, String)> {
    let value = ws.def_value(kind, id)?;
    ["name", "title"].into_iter().find_map(|f| value.get(f).and_then(|v| v.as_str()).map(|s| (f, s.to_string())))
}

/// The command that deletes a definition, or a whole map (`map.delete_map`).
pub fn delete_line(kind: RefKind, id: &str, force: bool) -> String {
    let force = if force { " force" } else { "" };
    if kind == RefKind::Map {
        format!("map.delete_map {id}{force}")
    } else {
        format!("defs.delete {} {id}{force}", kind.name())
    }
}

/// A question about a definition, while its window is open.
pub enum DefAsk {
    Delete(DeleteAsk),
    Rename(RenameAsk),
}

pub struct DeleteAsk {
    pub kind: RefKind,
    pub id: String,
    pub name: String,
    /// Every place that uses it.
    pub uses: Vec<Entry>,
}

pub struct RenameAsk {
    pub kind: RefKind,
    pub id: String,
    /// The field its name is in (`None`: it has none, only the id changes).
    pub field: Option<&'static str>,
    pub name: String,
    pub new_name: String,
    pub new_id: String,
    /// *More* is open.
    pub more: bool,
    /// How many places name its id.
    pub places: usize,
    /// Why the last *Rename* didn't go through.
    pub error: Option<String>,
}

/// What the window's answer asks of the shell.
pub enum Outcome {
    /// Still asking.
    Open,
    /// Answered: a command to run (its answer is the toast), or nothing (*Cancel*).
    Run(Option<String>),
    /// A place that uses it was clicked: go there (the window closes).
    Go(Target),
    /// Renamed: the said words; the definition's tab follows a new id.
    Renamed(Result<String, String>),
}

impl DefAsk {
    /// *Delete*: `None` when nothing uses it (then it is deleted at once).
    pub fn delete(ws: &Workspace, kind: RefKind, id: &str) -> Option<DefAsk> {
        // (A map's own zones and triggers that name it don't count: they go with it.)
        let uses = if kind == RefKind::Map { ws.map_usages(id) } else { ws.find_usages(kind, id) };
        (!uses.is_empty()).then(|| DefAsk::Delete(DeleteAsk { kind, id: id.to_string(), name: shown_name(ws, kind, id), uses }))
    }

    /// *Rename*.
    pub fn rename(ws: &Workspace, kind: RefKind, id: &str) -> DefAsk {
        let field = if kind == RefKind::Map { None } else { name_field(ws, kind, id) };
        let name = field.as_ref().map_or_else(String::new, |(_, n)| n.clone());
        let places = ws.find_usages(kind, id).len();
        DefAsk::Rename(RenameAsk { kind, id: id.to_string(), field: field.map(|(f, _)| f), new_name: name.clone(), name, new_id: id.to_string(), more: kind == RefKind::Map, places, error: None })
    }

    /// `delete:KIND:ID:N` (N places) or `rename:KIND:ID:NAME>NEW_NAME:ID>NEW_ID` for scripts.
    pub fn status(&self) -> String {
        match self {
            DefAsk::Delete(d) => format!("delete:{}:{}:{}", d.kind.name(), d.id, d.uses.len()),
            DefAsk::Rename(r) => format!("rename:{}:{}:{}>{}:{}>{}:{}{}", r.kind.name(), r.id, r.name, r.new_name, r.id, r.new_id, r.places, r.error.as_ref().map_or(String::new(), |e| format!(":{e}"))),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, ws: &mut Workspace) -> Outcome {
        match self {
            DefAsk::Delete(d) => d.show(ctx),
            DefAsk::Rename(r) => r.show(ctx, ws),
        }
    }
}

impl DeleteAsk {
    fn show(&mut self, ctx: &egui::Context) -> Outcome {
        let mut out = Outcome::Open;
        let what = self.kind.label().to_lowercase();
        let modal = egui::Modal::new(egui::Id::unique("delete a definition")).show(ctx, |ui| {
            ui.heading(format!("Delete the {what} {}?", self.name));
            let n = self.uses.len();
            ui.label(format!("{} is used in {}:", self.name, if n == 1 { "1 place".to_string() } else { format!("{n} places") }));
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (k, e) in self.uses.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.push_id(("use", k), |ui| ui.link(&e.label)).inner.on_hover_text("Go there").clicked() {
                            out = Outcome::Go(e.target.clone());
                        }
                        ui.weak(&e.detail);
                    });
                }
            });
            if self.kind == RefKind::Map {
                ui.weak("Deleted anyway, what leads to it leads nowhere: the project check lists each place. Undo brings it back; a copy of its file is kept in the project's editor/backup.");
            } else {
                ui.weak("Deleted anyway, what uses it is left pointing at nothing: the project check lists each place. Undo brings it back.");
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Delete anyway").on_hover_text("One step of the history").clicked() {
                    out = Outcome::Run(Some(delete_line(self.kind, &self.id, true)));
                }
                if ui.button("Cancel").clicked() {
                    out = Outcome::Run(None);
                }
            });
        });
        if matches!(out, Outcome::Open) && modal.should_close() {
            out = Outcome::Run(None);
        }
        out
    }
}

impl RenameAsk {
    fn show(&mut self, ctx: &egui::Context, ws: &mut Workspace) -> Outcome {
        let mut out = Outcome::Open;
        let what = self.kind.label().to_lowercase();
        let shown = if self.name.trim().is_empty() { self.id.clone() } else { self.name.clone() };
        let modal = egui::Modal::new(egui::Id::unique("rename a definition")).show(ctx, |ui| {
            ui.heading(format!("Rename the {what} {shown}"));
            if self.field.is_some() {
                ui.horizontal(|ui| {
                    let label = ui.label("New name");
                    ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(260.0)).labelled_by(label.id);
                });
                ui.weak("What players and the editor's lists show. Everything that names it by its id stays as it is.");
            }
            let more = egui::CollapsingHeader::new("More").id_salt("rename more").open(self.more.then_some(true)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label("New id");
                    ui.add(egui::TextEdit::singleline(&mut self.new_id).desired_width(220.0)).labelled_by(label.id);
                });
                if self.new_id.trim() != self.id {
                    let n = self.places;
                    ui.label(match n {
                        0 => "Nothing else names it: only its own id changes.".to_string(),
                        1 => "1 place will be updated: what names it names the new id.".to_string(),
                        n => format!("{n} places will be updated: what names it names the new id."),
                    });
                    ui.weak("Definitions, maps and scripts are written at once (Undo takes it back).");
                } else {
                    ui.weak(format!("The id is how maps, events and scripts name it. {} name it now.", if self.places == 1 { "1 place".to_string() } else { format!("{} places", self.places) }));
                }
            });
            if more.header_response.clicked() {
                self.more = !self.more;
            }
            if let Some(e) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let changed = self.new_name.trim() != self.name.trim() || self.new_id.trim() != self.id;
                if ui.add_enabled(changed, egui::Button::new("Rename")).clicked() {
                    out = Outcome::Renamed(self.apply(ws));
                }
                if ui.button("Cancel").clicked() {
                    out = Outcome::Run(None);
                }
            });
        });
        if matches!(out, Outcome::Open) && modal.should_close() {
            out = Outcome::Run(None);
        }
        // (Refused: the window stays, saying why.)
        if let Outcome::Renamed(Err(e)) = &out {
            self.error = Some(e.clone());
            return Outcome::Open;
        }
        out
    }

    /// The new name (one step), then the new id (a rename everywhere: a step of its own).
    fn apply(&self, ws: &mut Workspace) -> Result<String, String> {
        let new_id = self.new_id.trim();
        if new_id != self.id && !editor_core::rename::valid_name(new_id) {
            return Err("An id is letters, digits, '_' and '-'".into());
        }
        let mut said = Vec::new();
        if let Some(field) = self.field.filter(|_| self.new_name.trim() != self.name.trim()) {
            let mut value = ws.def_value(self.kind, &self.id).ok_or("it is gone")?;
            value[field] = serde_json::Value::String(self.new_name.trim().to_string());
            ws.begin(&format!("Rename {} {} to {}", self.kind.label().to_lowercase(), self.id, self.new_name.trim()));
            ws.set_def_value(self.kind, &self.id, value)?;
            ws.history_frame(None);
            said.push(format!("Its name is {} now", self.new_name.trim()));
        }
        if new_id != self.id {
            ws.history_frame(None);
            ws.begin(&format!("Rename {} {} to {new_id}", self.kind.label().to_lowercase(), self.id));
            said.push(ws.try_rename_id(self.kind, &self.id, new_id)?);
            ws.history_frame(None);
        }
        Ok(said.join("; "))
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        ask: Option<DefAsk>,
        out: Vec<String>,
    }

    fn harness(state: State) -> Harness<'static, State> {
        Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                if let Some(mut a) = s.ask.take() {
                    match a.show(ui.ctx(), &mut s.ws) {
                        Outcome::Open => s.ask = Some(a),
                        Outcome::Run(Some(line)) => {
                            let said = s.ws.run_line(&line);
                            s.out.push(format!("{said:?}"));
                        }
                        Outcome::Run(None) => s.out.push("cancel".into()),
                        Outcome::Go(t) => s.out.push(format!("go {}", t.describe())),
                        Outcome::Renamed(r) => s.out.push(format!("renamed {r:?}")),
                    }
                }
            },
            state,
        )
    }

    /// A project with a character Mara who stands on the start map and gives a quest.
    fn project(name: &str) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-defwin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.make_def(RefKind::Character, "Mara", None).unwrap();
        ws.make_def(RefKind::Quest, "Lost ring", None).unwrap();
        let mut q = ws.def_value(RefKind::Quest, "lost_ring").unwrap();
        q["giver"] = "mara".into();
        ws.set_def_value(RefKind::Quest, "lost_ring", q).unwrap();
        ws.open_map("start");
        let ts = ws.ts();
        ws.place_entity(rustpg_engine::entity::EntityKind::Character, "mara", gfx::prelude::vec2(4.5 * ts, 4.5 * ts)).unwrap();
        ws.save_all().unwrap();
        ws.history_frame(None);
        ws.refresh_refs();
        (dir, ws)
    }

    /// *Delete* on a used character lists where (the map and the quest), and *Delete anyway*
    /// deletes it as one step; *Cancel* leaves it; an unused one isn't asked about.
    #[test]
    fn deleting_a_used_definition_says_where_it_is_used() {
        let (dir, ws) = project("delete");
        let ask = DefAsk::delete(&ws, RefKind::Character, "mara").expect("it is used");
        assert!(DefAsk::delete(&ws, RefKind::Quest, "lost_ring").is_none(), "nothing uses the quest: deleted at once");
        let mut h = harness(State { ws, ask: Some(ask), out: Vec::new() });
        h.run();
        h.get_by_label("Mara is used in 2 places:");
        h.get_by_label("lost_ring");
        h.get_by_label("mara");
        h.get_by_label("Cancel").click();
        h.run();
        assert_eq!(h.state().out, ["cancel"]);
        assert!(h.state().ws.project.db.character("mara").is_some());
        let ask = DefAsk::delete(&h.state().ws, RefKind::Character, "mara");
        h.state_mut().ask = ask;
        h.run();
        h.get_by_label("Delete anyway").click();
        h.run();
        assert!(h.state().ws.project.db.character("mara").is_none(), "{:?}", h.state().out);
        // One step: undone, Mara is back.
        h.state_mut().ws.undo().unwrap();
        h.state_mut().ws.history_frame(None);
        assert!(h.state().ws.project.db.character("mara").is_some());
        // A place is a link: it goes there.
        let ask = DefAsk::delete(&h.state().ws, RefKind::Character, "mara");
        h.state_mut().ask = ask;
        h.run();
        h.get_by_label("lost_ring").click();
        h.run();
        assert!(h.state().out.last().unwrap().starts_with("go "), "{:?}", h.state().out);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Delete…* of a map (the Project browser's menu): what leads to it is listed (not its own
    /// zones), *Delete anyway* deletes it as one step; one nothing leads to isn't asked about.
    #[test]
    fn deleting_a_map_says_what_leads_to_it() {
        let (dir, mut ws) = project("map");
        ws.create_map("cave", 8, 6, None).unwrap();
        ws.add_zone(rustpg_engine::map::ZoneKind::Transition { target_map: "cave".into(), target_zone: "x".into() }, (1, 1, 1, 1)).unwrap();
        ws.open_map("start");
        let door = ws.add_zone(rustpg_engine::map::ZoneKind::Transition { target_map: "cave".into(), target_zone: "in".into() }, (2, 2, 1, 2)).unwrap();
        ws.create_map("loft", 6, 6, None).unwrap();
        ws.save_all().unwrap();
        ws.history_frame(None);
        assert!(DefAsk::delete(&ws, RefKind::Map, "loft").is_none(), "nothing leads to the loft: deleted at once");
        assert_eq!(delete_line(RefKind::Map, "loft", false), "map.delete_map loft");
        let zone = ws.project.load_map("start").unwrap().zones.iter().find(|z| z.uid == door).unwrap().name.clone();
        let ask = DefAsk::delete(&ws, RefKind::Map, "cave").expect("the start map leads to the cave");
        assert_eq!(ask.status(), "delete:map:cave:1");
        let mut h = harness(State { ws, ask: Some(ask), out: Vec::new() });
        h.run();
        h.get_by_label("Delete the map cave?");
        h.get_by_label("cave is used in 1 place:");
        h.get_by_label(&zone);
        h.get_by_label("Delete anyway").click();
        h.run();
        assert!(!h.state().ws.maps.iter().any(|m| m == "cave"), "{:?}", h.state().out);
        assert!(h.state().out[0].contains("Deleted the map cave"), "{:?}", h.state().out);
        h.state_mut().ws.history_frame(None);
        h.state_mut().ws.undo().unwrap();
        assert!(h.state().ws.maps.iter().any(|m| m == "cave"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// *Rename*: a new name changes the name only; under *More* a new id, with how many places
    /// follow it; a bad id is refused in the window.
    #[test]
    fn renaming_takes_a_name_and_under_more_an_id() {
        let (dir, ws) = project("rename");
        let ask = DefAsk::rename(&ws, RefKind::Character, "mara");
        let mut h = harness(State { ws, ask: Some(ask), out: Vec::new() });
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "New name").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "New name").type_text(" the Smith");
        h.run();
        h.get_by_label("More").click();
        h.run();
        h.get_by_label("The id is how maps, events and scripts name it. 2 places name it now.");
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "New id").click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "New id").type_text(" x");
        h.run();
        h.get_by_label("Rename").click();
        h.run();
        assert!(h.state().ask.is_some(), "a bad id: the window stays");
        h.get_by_label("An id is letters, digits, '_' and '-'");
        // A good id: name and id change, and the quest and the map follow.
        h.state_mut().ask = Some(DefAsk::rename(&h.state().ws, RefKind::Character, "mara"));
        if let Some(DefAsk::Rename(r)) = h.state_mut().ask.as_mut() {
            r.new_name = "Mara the Smith".into();
            r.new_id = "smith".into();
            r.more = true;
        }
        h.run();
        h.get_by_label("2 places will be updated: what names it names the new id.");
        h.get_by_label("Rename").click();
        h.run();
        let s = h.state();
        assert!(s.ask.is_none() && s.out.last().unwrap().starts_with("renamed Ok"), "{:?}", s.out);
        assert_eq!(s.ws.project.db.character("smith").map(|c| c.name.as_str()), Some("Mara the Smith"));
        assert_eq!(s.ws.def_value(RefKind::Quest, "lost_ring").unwrap()["giver"], "smith");
        let _ = std::fs::remove_dir_all(dir);
    }
}
