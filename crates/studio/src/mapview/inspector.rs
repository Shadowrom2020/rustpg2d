//! The map tab's Inspector: the form of the selected thing, a structure's facts, *Replace with…* and where a thing
//! stands.

use editor_core::Workspace;
use editor_core::doc::MapDoc;
use editor_core::mapedit::kind_ref;
use editor_core::schema;
use editor_core::workspace::Selection;
use eframe::egui;
use gfx::prelude::vec2;
use rustpg_engine::decor::DecorLayer;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::refactor::RefKind;

use super::panels::layer_label;
use super::{doc_of, Ask, MapView, Parts, Tool};

/// "1 character, object or item", "3 characters, objects and items": what is placed on a map.
fn things(n: usize) -> String {
    editor_core::words::counted(n, "character, object or item", "characters, objects and items")
}

/// What a placed thing's *+ Add* under *Its own, instead of the definition's* just made from
/// nothing starts as its definition's, where that has one: a chest's own container keeps the
/// definition's slots and the state it opens to, a merchant's own shop its stock.
fn own_from_definition(ws: &Workspace, kind: RefKind, id: &str, sections: schema::Sections, before: &serde_json::Value, value: &mut serde_json::Value) {
    let Some(def) = ws.def_value(kind, id) else { return };
    // (Not its behaviour: one of its own is there to differ, the wanderer standing still here.)
    let own = sections.iter().filter(|(title, _)| title.contains("own, instead")).flat_map(|(_, fields)| fields.split_whitespace().map(|f| f.trim_start_matches('~'))).filter(|f| *f != "behavior");
    for key in own {
        let added = before.get(key).is_none_or(serde_json::Value::is_null) && value.get(key).is_some_and(|v| !v.is_null());
        if let Some(theirs) = def.get(key).filter(|d| added && !d.is_null()) {
            value[key] = theirs.clone();
        }
    }
}

/// How a character's behaviour reads after "it" (the Inspector's note under a placed one's own).
fn behaviour_words(b: &rustpg_engine::defs::Behavior) -> String {
    use rustpg_engine::defs::Behavior;
    match b {
        Behavior::Static => "stands still".into(),
        Behavior::Wander { radius } => format!("wanders up to {radius} tiles from its place"),
        Behavior::Chase { sight, .. } => format!("chases the player it sees within {sight} tiles"),
    }
}

impl MapView {
    /// A structure's map with nothing selected: what the structure is called, where it is
    /// filed, how large it is.
    fn structure_facts(&mut self, ui: &mut egui::Ui, p: &mut Parts, id: &str) {
        let Some(def) = p.ws.project.db.structure(id) else { return };
        let (mut name, mut category, mut w, mut h) = (def.name.clone(), def.category.clone(), def.w, def.h);
        let was = (name.clone(), category.clone());
        ui.label(egui::RichText::new(if name.is_empty() { id } else { name.as_str() }).strong());
        ui.weak(format!("A structure · {w} x {h} tiles · {} · {}", things(def.entities.len()), editor_core::words::count_of(def.decor.len(), "piece of scenery")));
        ui.add_space(6.0);
        ui.weak("This is the structure itself: everything here is placed again as one piece by the Place tool. Paint its ground, put things on it, build on it with the tools above; select something to change it here. The darker tiles around it are room for what hangs over its edge: things can stand there, ground and blocked tiles are its own tiles' only.");
        ui.separator();
        egui::Grid::new("structure facts").num_columns(2).show(ui, |ui| {
            let l = ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.0)).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Category").on_hover_text("Where the Place tool files it: Buildings, Rooms, Nature…");
            ui.add(egui::TextEdit::singleline(&mut category).desired_width(200.0)).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Width").on_hover_text("In tiles. Smaller cuts off what stands on the tiles that go; larger adds empty ones to the east.");
            ui.add(egui::DragValue::new(&mut w).range(1..=64).suffix(" tiles")).labelled_by(l.id);
            ui.end_row();
            let l = ui.label("Depth").on_hover_text("In tiles, north to south. Larger adds empty ones to the south.");
            ui.add(egui::DragValue::new(&mut h).range(1..=64).suffix(" tiles")).labelled_by(l.id);
            ui.end_row();
        });
        let (dw, dh) = (def.w, def.h);
        if (name.clone(), category.clone()) != was {
            if let Some(mut value) = p.ws.def_value(RefKind::Structure, id) {
                value["name"] = serde_json::Value::String(name);
                value["category"] = serde_json::Value::String(category);
                if let Err(e) = p.ws.set_def_value(RefKind::Structure, id, value) {
                    p.ws.set_status(e);
                }
            }
        }
        if (w, h) != (dw, dh) {
            // (Dragged over many frames, it is one step.)
            crate::shell::hold_step(ui.ctx(), ("resize structure", id));
            if let Err(e) = p.ws.resize_structure(id, w, h) {
                p.ws.set_status(e);
            }
        }
    }

    pub(super) fn inspector(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str) {
        let Some(doc) = doc_of(p.ws, name) else { return };
        let ts = p.ws.ts();
        match self.sel.as_slice() {
            [] if editor_core::structdoc::structure_of(name).is_some() => {
                let id = editor_core::structdoc::structure_of(name).unwrap_or_default().to_string();
                self.structure_facts(ui, p, &id);
            }
            [Selection::Region((x, y, w, h))] => {
                let (rect, many) = ((*x, *y, *w, *h), doc.map.entities.iter().filter(|e| e.x >= *x as f32 * ts && e.x < (*x + *w) as f32 * ts && e.y >= *y as f32 * ts && e.y < (*y + *h) as f32 * ts).count());
                ui.label(egui::RichText::new(format!("{w} x {h} tiles")).strong());
                ui.weak(format!("From tile {x}, {y}: the painted ground, the scenery, the blocked tiles and {many} character(s), object(s) and item(s) standing there (zones aren't part of it)."));
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy").on_hover_text("With its ground (Ctrl+C); Ctrl+V puts it down under the pointer, on this map or another, as one step").clicked() {
                        act = Some("copy");
                    }
                    if ui.button("Cut").on_hover_text("Copied, then emptied (Ctrl+X)").clicked() {
                        act = Some("cut");
                    }
                    if ui.button("Empty it").on_hover_text("Its ground, scenery, blocked tiles and things go (Delete); zones stay").clicked() {
                        act = Some("delete");
                    }
                });
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Save as structure").strong());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.structure_name).hint_text("its name").desired_width(150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The structure's name"));
                    ui.checkbox(&mut self.structure_ground, "With the ground").on_hover_text("Off for things that sit on any ground (a market stall, a camp)");
                });
                if ui.add_enabled(!self.structure_name.trim().is_empty(), egui::Button::new("Save as structure")).clicked() {
                    match p.ws.save_as_structure(rect, &self.structure_name, self.structure_ground) {
                        Ok(id) => {
                            p.ws.set_status(format!("Saved as the structure {id}"));
                            self.structure_name.clear();
                            p.asks.push(Ask::OpenDef(RefKind::Structure, id));
                        }
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
            [] => {
                let m = &doc.map;
                ui.label(egui::RichText::new(name).strong());
                ui.weak(format!("{} x {} tiles · {} · {} · {}", m.width, m.height, things(m.entities.len()), editor_core::words::count_of(m.decor.len(), "piece of scenery"), editor_core::words::count_of(m.zones.len(), "zone")));
                ui.add_space(6.0);
                ui.weak("Select something on the map or in the list above to see and change it here. Below: the map itself.");
                ui.separator();
                // Its size (of the map being worked on).
                if p.ws.doc.as_ref().is_some_and(|d| d.map.name == name) {
                    let (now, id) = ((m.width, m.height), ui.scope_id().with(("map size", name)));
                    let mut size: (u32, u32) = ui.data_mut(|d| d.get_temp(id)).unwrap_or(now);
                    let mut apply = false;
                    ui.horizontal(|ui| {
                        let by = ui.label("Size").on_hover_text("In tiles. The map's top left stays where it is: a smaller map loses the ground and scenery beyond its new right and lower edges.").id;
                        ui.add(egui::DragValue::new(&mut size.0).range(1..=rustpg_engine::map::MAX_MAP_SIZE)).labelled_by(by).on_hover_text("Width in tiles");
                        ui.label("x");
                        ui.add(egui::DragValue::new(&mut size.1).range(1..=rustpg_engine::map::MAX_MAP_SIZE)).on_hover_text("Height in tiles").widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Height"));
                        apply = ui.add_enabled(size != now, egui::Button::new("Resize")).on_hover_text("One step: Ctrl+Z brings the map back as it was").clicked();
                    });
                    if apply {
                        match p.ws.resize_map(size.0, size.1) {
                            Ok(said) => p.ws.set_status(said),
                            Err(e) => p.ws.set_status(format!("Not resized: {e}")),
                        }
                        ui.data_mut(|d| d.remove_temp::<(u32, u32)>(id));
                    } else if size != now {
                        ui.data_mut(|d| d.insert_temp(id, size));
                    } else {
                        ui.data_mut(|d| d.remove_temp::<(u32, u32)>(id));
                    }
                    ui.separator();
                }
                // The map's own settings (the map being worked on: a map beside it shows its facts).
                let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
                let Some(saved) = current.then(|| p.ws.map_settings_value()).flatten() else { return };
                let mut value = self.pending.as_ref().filter(|(s, ..)| *s == Selection::None).map_or_else(|| saved.clone(), |(_, v, _)| v.clone());
                crate::form::library_of(p.ws.lib.lib.as_ref());
                let pass = ui.ctx().cumulative_pass_nr();
                let lib = match (p.rs, p.library.as_deref_mut()) {
                    (Some(rs), Some(library)) => library.form_pictures(&mut *p.ws, rs, pass),
                    _ => None,
                };
                let mut pics = p.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *p.thumbs, ws: &*p.ws, rs, lib });
                let pictures = pics.as_mut().map(|x| x as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: p.lists, maps: &p.ws.maps, show_all: p.show_all, compact: true, pictures, refs: Some(&p.ws.refs), asks: Vec::new(), said: Default::default() };
                crate::sheet::set_tryable(ui.ctx(), true);
                let changed = crate::form::sections_ui(ui, &mut cx, schema::map_settings(), &mut value, schema::MAP_SECTIONS);
                crate::sheet::set_tryable(ui.ctx(), false);
                let tried = crate::sheet::take_tried(ui.ctx());
                let said = cx.said.words().map(str::to_string);
                for ask in cx.asks {
                    match ask {
                        crate::form::Ask::Open(RefKind::Map, map) => p.asks.push(Ask::OpenMap(map)),
                        crate::form::Ask::Open(k, i) => p.asks.push(Ask::OpenDef(k, i)),
                        crate::form::Ask::New(k) => p.asks.push(Ask::New(k)),
                    }
                }
                if let Some((on, k)) = tried.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, Selection::None, on, Some(rustpg_engine::runtime::EventAt::Own(k)));
                }
                if changed {
                    // (Named as the definitions' forms name theirs: *village: Darkness*.)
                    let step = p.ws.object_step_name(Selection::None, said.as_deref());
                    p.ws.begin(&step);
                    self.pending = p.ws.set_map_settings_value(value.clone()).err().map(|e| (Selection::None, value, e));
                }
                if let Some((_, _, why)) = self.pending.as_ref().filter(|(s, ..)| *s == Selection::None) {
                    ui.separator();
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Not taken yet: {why}"));
                    if ui.button("Back to how it was").clicked() {
                        self.pending = None;
                    }
                }
            }
            [Selection::Scenery(d)] => {
                let d = *d;
                let Some(prop) = doc.map.decor_defs.get(d.def as usize).cloned() else { return };
                let def = p.ws.project.db.prop(&prop);
                // (Its states, the first one first: index 0 is the first state; with states by the clock it
                // means "as the clock says".)
                let hours = def.is_some_and(|q| q.has_hours());
                let (turns, states): (bool, Vec<String>) = def.map_or((false, Vec::new()), |q| (q.turns(), q.state_names()));
                ui.horizontal(|ui| {
                    if let Some(rs) = p.rs {
                        crate::thumbs::boxed(ui, 44.0, || p.thumbs.of(p.ws, rs, RefKind::Prop, &prop));
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(p.ws.def_label(EntityKind::Prop, &prop)).heading());
                        ui.weak(format!("Scenery at tile {}, {}", (d.x as f32 / ts).floor(), ((d.y as f32 - 0.5) / ts).floor()));
                    });
                });
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Edit definition").on_hover_text(format!("Opens {prop}: what every one of them is")).clicked() {
                        p.asks.push(Ask::OpenDef(RefKind::Prop, prop.clone()));
                    }
                    if turns && ui.button("Turn").on_hover_text("A quarter further, or 15 degrees for what turns freely (R; Shift+R back)").clicked() {
                        act = Some("turn");
                    }
                    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").on_hover_text("Del").clicked() {
                        act = Some("delete");
                    }
                });
                if let Some(id) = self.replace_menu(ui, p, RefKind::Prop) {
                    p.ws.open_map(name);
                    match p.ws.replace_objects(&[Selection::Scenery(d)], RefKind::Prop, &id) {
                        Ok(now) => self.sel = now,
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                ui.add_space(4.0);
                ui.weak("Scenery only stands there: no name, no events.");
                if ui.button("Make interactive").on_hover_text("Turns it into an object of the map: with a name to give, events, states, things in it. The same prop on the same spot.").clicked() {
                    act = Some("interactive");
                }
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                ui.separator();
                let mut new = d;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Layer").on_hover_text("On the ground under everyone, standing among everyone by its feet, or above everyone (treetops, roofs)");
                    for l in DecorLayer::ALL {
                        ui.selectable_value(&mut new.layer, l, layer_label(l));
                    }
                });
                ui.checkbox(&mut new.flip, "Mirrored").on_hover_text("Left to right");
                if self.place_rows(ui, p, name, Selection::Scenery(d)) {
                    return;
                }
                if states.len() > 1 {
                    let mut k = d.state_index().min(states.len() - 1);
                    let shown = |i: usize| if i == 0 && hours { format!("{} (by the clock)", states[0]) } else { states[i].clone() };
                    egui::ComboBox::from_label("Shown in state").selected_text(shown(k)).show_index(ui, &mut k, states.len(), shown).on_hover_text(if hours {
                        "Its first state lets the clock decide (the states' hours); another state is shown at every hour"
                    } else {
                        "The state this piece of scenery shows"
                    });
                    let turn = d.turn();
                    new.state = k as u8;
                    new.set_turn(turn);
                }
                if new != d {
                    p.ws.open_map(name);
                    if p.ws.set_scenery(d, new) {
                        self.sel = vec![Selection::Scenery(new)];
                    }
                }
            }
            [one] => {
                let one = *one;
                let (title, sub, def, value) = match one {
                    Selection::Entity(uid) => {
                        let Some(e) = doc.map.entity(uid) else { return };
                        let rk = kind_ref(e.kind);
                        let title = if e.name.is_empty() { p.ws.def_label(e.kind, &e.def) } else { e.name.clone() };
                        let tile = ((e.x / ts).floor() as i32, ((e.y - 0.5) / ts).floor() as i32);
                        (title, format!("{} at tile {}, {}", rk.label(), tile.0, tile.1), Some((rk, e.def.clone())), p.ws.entity_value(uid))
                    }
                    Selection::Zone(uid) => {
                        let Some(z) = doc.map.zones.iter().find(|z| z.uid == uid) else { return };
                        (z.name.clone(), "Zone".to_string(), None, p.ws.zone_value(uid))
                    }
                    _ => return,
                };
                let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
                // (Data of a map shown beside the one being worked on is read from it directly.)
                let value = if current { value } else { self.value_of(doc, one) };
                let Some(saved) = value else { return };
                ui.horizontal(|ui| {
                    if let (Some((rk, id)), Some(rs)) = (&def, p.rs) {
                        crate::thumbs::boxed(ui, 44.0, || p.thumbs.of(p.ws, rs, *rk, id));
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&title).heading());
                        ui.weak(sub);
                    });
                });
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if let Some((rk, id)) = &def {
                        if ui.button("Edit definition").on_hover_text(format!("Opens {id}: what every one of them is. What is set here is only this one's.")).clicked() {
                            p.asks.push(Ask::OpenDef(*rk, id.clone()));
                        }
                        if ui.button("Turn").on_hover_text("A quarter further, or 15 degrees for what turns freely (R; Shift+R back)").clicked() {
                            act = Some("turn");
                        }
                        if let (RefKind::Character, Selection::Entity(uid)) = (*rk, one) {
                            let on = self.route_edit == Some(uid);
                            if ui.add(egui::Button::selectable(on, "Add waypoints")).on_hover_text("Click the map: each click adds a waypoint to its patrol route; the right button takes the last one away. Waypoints and the stops of its day are dragged at any time. Esc ends.").clicked() {
                                self.route_edit = (!on).then_some(uid);
                                self.stops_edit = None;
                                self.tool = Tool::Select;
                            }
                        }
                        if let (RefKind::Prop, Selection::Entity(uid)) = (*rk, one) {
                            let why = p.ws.keeps_from_scenery(uid);
                            let r = ui.add_enabled(why.is_none(), egui::Button::new("Make scenery"));
                            let r = r.on_hover_text("Turns it into scenery: it only stands there, without a name or events").on_disabled_hover_text(format!("It can't be scenery: {}", why.unwrap_or_default()));
                            if r.clicked() {
                                act = Some("scenery");
                            }
                        }
                    }
                    if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").on_hover_text("Del").clicked() {
                        act = Some("delete");
                    }
                    let transition = saved.pointer("/kind/Transition/target_map").is_some();
                    if transition && ui.button("Link…").on_hover_text("Draw a Transition zone on another map after this: the two become each other's other side").clicked() {
                        *p.link = Some((name.to_string(), title.clone()));
                        self.tool = Tool::Zones;
                        self.zone_kind = "Transition".into();
                    }
                });
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                if let Some((rk, _)) = &def {
                    if let Some(id) = self.replace_menu(ui, p, *rk) {
                        p.ws.open_map(name);
                        if let Err(e) = p.ws.replace_objects(&[one], *rk, &id) {
                            p.ws.set_status(e);
                        }
                        return;
                    }
                }
                ui.separator();
                if let (Selection::Zone(uid), Some(block)) = (one, p.encounter.as_deref_mut()) {
                    if saved.pointer("/kind/Encounter").is_some() {
                        if block.show(ui, p.ws, name, uid) {
                            return;
                        }
                        ui.separator();
                    }
                }
                if matches!(one, Selection::Entity(_)) && self.place_rows(ui, p, name, one) {
                    return;
                }
                // The form shows what was typed last, also while that can't be taken yet.
                let mut value = self.pending.as_ref().filter(|(s, ..)| *s == one).map_or_else(|| saved.clone(), |(_, v, _)| v.clone());
                // A placed prop's state among those its definition has.
                let states: Vec<String> = match &def {
                    Some((RefKind::Prop, id)) => p.ws.project.db.prop(id).map_or(Vec::new(), |q| q.states.iter().map(|s| s.name.clone()).collect()),
                    _ => Vec::new(),
                };
                let mut state_changed = false;
                if !states.is_empty() {
                    let now = value.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let mut pick = now.clone();
                    ui.horizontal(|ui| {
                        let label = ui.label("State").on_hover_text("The state it is in when the map is entered for the first time: one of its definition's states (a chest open, a fire lit)");
                        let combo = egui::ComboBox::from_id_salt("placed state").selected_text(if now.is_empty() { "Its first state" } else { now.as_str() }).show_ui(ui, |ui| {
                            ui.selectable_value(&mut pick, String::new(), "Its first state");
                            for st in &states {
                                ui.selectable_value(&mut pick, st.clone(), st.as_str());
                            }
                        });
                        combo.response.labelled_by(label.id);
                    });
                    if pick != now {
                        value["state"] = pick.into();
                        state_changed = true;
                    }
                }
                let (node, sections) = match one {
                    Selection::Entity(_) => {
                        // (A prop whose definition reads what each one says: a sign. Its text first.)
                        let kind = saved.get("kind").and_then(|k| k.as_str()).unwrap_or("");
                        let says = kind == "Prop" && saved.get("def").and_then(|d| d.as_str()).is_some_and(|d| p.ws.says_own_text(d));
                        (schema::entity(), schema::entity_sections(if says { "Prop that says something" } else { kind }))
                    }
                    _ => (schema::zone(), schema::ZONE_SECTIONS),
                };
                let pass = ui.ctx().cumulative_pass_nr();
                let lib = match (p.rs, p.library.as_deref_mut()) {
                    (Some(rs), Some(library)) => library.form_pictures(&mut *p.ws, rs, pass),
                    _ => None,
                };
                let mut pics = p.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *p.thumbs, ws: &*p.ws, rs, lib });
                let pictures = pics.as_mut().map(|x| x as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: p.lists, maps: &p.ws.maps, show_all: p.show_all, compact: true, pictures, refs: Some(&p.ws.refs), asks: Vec::new(), said: Default::default() };
                // (A structure is no place to play in: its events are tried where it was placed.)
                crate::sheet::set_tryable(ui.ctx(), current && !editor_core::structdoc::is_scratch(name));
                crate::tourpanel::set_scope(ui.ctx(), if matches!(one, Selection::Entity(_)) { "thing:" } else { "" });
                // A character's schedule: its stops added by clicking the map.
                let character = matches!(&def, Some((RefKind::Character, _)));
                // (Its own behaviour, or what its definition does while it has none.)
                let moves = def.as_ref().filter(|_| character).and_then(|(_, id)| p.ws.project.db.character(id)).map(|d| behaviour_words(&d.behavior));
                crate::form::set_field_note(ui.ctx(), moves.map(|w| crate::form::FieldNote { key: "behavior", text: format!("None: as its definition, it {w}") }));
                if let (true, Selection::Entity(uid)) = (character, one) {
                    let help = "Click the map: each click adds a stop to its day, an hour after the last one (08:00 for the first); a click on a bed, a chair or a bench makes it go there. The right button takes the last one away. Esc or this button again ends.";
                    crate::form::set_field_button(ui.ctx(), Some(crate::form::FieldButton { key: "schedule", text: "Add stops on the map", on: self.stops_edit == Some(uid), help }));
                }
                if let (Selection::Entity(_), Some((rk, id))) = (one, &def) {
                    // (What reaches a placed prop: its lock, a bed, a trap… of its definition.)
                    let prop = (*rk == RefKind::Prop).then(|| p.ws.project.db.prop(id).and_then(|d| serde_json::to_value(d).ok())).flatten();
                    crate::sheet::set_place(ui.ctx(), editor_core::events::TriggerPlace::of_value("EntityInstance", &value, prop.as_ref()));
                }
                // Under its own events: its definition's, which play for it too (read here, tried here).
                let inherited = match one {
                    Selection::Entity(uid) => doc_of(p.ws, name).and_then(|d| d.map.entity(uid)).and_then(|e| {
                        let triggers: Vec<serde_json::Value> = p.ws.project.db.def_triggers(e.kind, &e.def).iter().filter_map(|t| serde_json::to_value(t).ok()).collect();
                        (!triggers.is_empty()).then(|| crate::sheet::Inherited { kind: kind_ref(e.kind), id: e.def.clone(), name: p.ws.def_label(e.kind, &e.def), triggers })
                    }),
                    _ => None,
                };
                crate::sheet::set_inherited(ui.ctx(), inherited);
                // (Its pickers offer the asset library's too, as a definition's form does: a Set
                // class action's class, a Learn spell's spell come along when picked.)
                crate::form::library_of(p.ws.lib.lib.as_ref());
                let before = value.clone();
                let changed = crate::form::sections_ui(ui, &mut cx, node, &mut value, sections) || state_changed;
                if let (true, Selection::Entity(_), Some((rk, id))) = (changed, one, &def) {
                    own_from_definition(p.ws, *rk, id, sections, &before, &mut value);
                }
                crate::sheet::set_inherited(ui.ctx(), None);
                let tried_inherited = crate::sheet::take_tried_inherited(ui.ctx());
                crate::form::set_field_button(ui.ctx(), None);
                crate::form::set_field_note(ui.ctx(), None);
                let stops_clicked = crate::form::field_button_clicked(ui.ctx());
                crate::tourpanel::set_scope(ui.ctx(), "");
                crate::sheet::set_tryable(ui.ctx(), false);
                let tried = crate::sheet::take_tried(ui.ctx());
                let said = cx.said.words().map(str::to_string);
                for ask in cx.asks {
                    match ask {
                        crate::form::Ask::Open(RefKind::Map, map) => p.asks.push(Ask::OpenMap(map)),
                        crate::form::Ask::Open(k, i) => p.asks.push(Ask::OpenDef(k, i)),
                        crate::form::Ask::New(k) => p.asks.push(Ask::New(k)),
                    }
                }
                if let Some((on, k)) = tried.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, one, on, Some(rustpg_engine::runtime::EventAt::Own(k)));
                }
                if let Some((on, k)) = tried_inherited.and_then(|(v, k)| serde_json::from_value(v).ok().map(|on| (on, k))) {
                    self.try_event(p, one, on, Some(rustpg_engine::runtime::EventAt::Definition(k)));
                }
                if changed {
                    p.ws.open_map(name);
                    // (Named as the definitions' forms name theirs: *elder: Facing*.)
                    let step = p.ws.object_step_name(one, said.as_deref().or(state_changed.then_some("State")));
                    p.ws.begin(&step);
                    let r = match one {
                        Selection::Entity(uid) => p.ws.set_entity_value(uid, value.clone()),
                        Selection::Zone(uid) => p.ws.set_zone_value(uid, value.clone()),
                        _ => Ok(()),
                    };
                    self.pending = r.err().map(|e| (one, value, e));
                }
                if stops_clicked {
                    self.act(p, name, "stops");
                }
                if let Some((_, _, why)) = self.pending.as_ref().filter(|(s, ..)| *s == one) {
                    ui.separator();
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Not taken yet: {why}"));
                    if ui.button("Back to how it was").clicked() {
                        self.pending = None;
                    }
                }
            }
            many => {
                ui.label(egui::RichText::new(format!("{} things selected", many.len())).strong());
                ui.weak("Drag one of them to move them all.");
                let mut act = None;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Duplicate").clicked() {
                        act = Some("duplicate");
                    }
                    if ui.button("Delete").clicked() {
                        act = Some("delete");
                    }
                    if ui.button("In a row").on_hover_text("All as far from the map's north edge as the first one selected").clicked() {
                        act = Some("row");
                    }
                    if ui.button("In a column").on_hover_text("All as far from the map's west edge as the first one selected").clicked() {
                        act = Some("column");
                    }
                });
                // (Replaced: those of the first one's kind.)
                let kind = many.iter().find_map(|s| match s {
                    Selection::Entity(u) => doc.map.entity(*u).map(|e| kind_ref(e.kind)),
                    Selection::Scenery(_) => Some(RefKind::Prop),
                    _ => None,
                });
                let many = many.to_vec();
                let replaced = kind.and_then(|k| self.replace_menu(ui, p, k).map(|id| (k, id)));
                if let Some(act) = act {
                    self.act(p, name, act);
                    return;
                }
                if let Some((kind, id)) = replaced {
                    p.ws.open_map(name);
                    match p.ws.replace_objects(&many, kind, &id) {
                        Ok(now) => self.sel = now,
                        Err(e) => p.ws.set_status(e),
                    }
                    return;
                }
                let many = many.as_slice();
                // What is selected, with the ground under it, as a structure to place again.
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Save as structure").strong());
                let rect = p.ws.doc.as_ref().filter(|d| d.map.name == name).and_then(|_| p.ws.tiles_of(many));
                let Some(rect) = rect else { return };
                ui.weak(format!("{} x {} tiles with everything standing on them: placed again as one piece (Place, Structures).", rect.2, rect.3));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.structure_name).hint_text("its name").desired_width(150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The structure's name"));
                    ui.checkbox(&mut self.structure_ground, "With the ground").on_hover_text("Off for things that sit on any ground (a market stall, a camp)");
                });
                if ui.add_enabled(!self.structure_name.trim().is_empty(), egui::Button::new("Save as structure")).clicked() {
                    match p.ws.save_as_structure(rect, &self.structure_name, self.structure_ground) {
                        Ok(id) => {
                            p.ws.set_status(format!("Saved as the structure {id}"));
                            self.structure_name.clear();
                            p.asks.push(Ask::OpenDef(RefKind::Structure, id));
                        }
                        Err(e) => p.ws.set_status(e),
                    }
                }
            }
        }
    }

    /// *Replace with…*: a searched list of the definitions of `kind`; the one clicked.
    fn replace_menu(&mut self, ui: &mut egui::Ui, p: &mut Parts, kind: RefKind) -> Option<String> {
        let mut pick = None;
        ui.menu_button("Replace with…", |ui| {
            ui.set_min_width(240.0);
            ui.add(egui::TextEdit::singleline(&mut self.replace_filter).hint_text("Search").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search what to replace with"));
            let f = self.replace_filter.trim().to_lowercase();
            let Some((_, list)) = p.lists.iter().find(|(k, _)| *k == kind) else { return };
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (id, label) in list.iter().filter(|(id, label)| f.is_empty() || id.to_lowercase().contains(&f) || label.to_lowercase().contains(&f)) {
                    let r = ui
                        .horizontal(|ui| {
                            if let (Some(rs), true) = (p.rs, crate::thumbs::has_pictures(kind)) {
                                crate::thumbs::boxed(ui, 26.0, || p.thumbs.of(p.ws, rs, kind, id));
                            }
                            ui.add(egui::Button::selectable(false, if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(id)
                        })
                        .inner;
                    if r.clicked() {
                        pick = Some(id.clone());
                        ui.close();
                    }
                }
            });
        })
        .response
        .on_hover_text("Another of its kind in its place: where it stands, with its name and events");
        pick
    }

    fn value_of(&self, doc: &MapDoc, sel: Selection) -> Option<serde_json::Value> {
        match sel {
            Selection::Entity(uid) => doc.map.entity(uid).and_then(|e| serde_json::to_value(e).ok()),
            Selection::Zone(uid) => doc.map.zones.iter().find(|z| z.uid == uid).and_then(|z| serde_json::to_value(z).ok()),
            _ => None,
        }
    }

    /// The Inspector's rows of where a placed thing or a piece of scenery stands and how it is
    /// turned (0.42): its feet in pixels and, for a prop that turns freely, its angle in degrees
    /// (0 = facing south, 90 west). What is typed or dragged is taken when the field lets go, as
    /// one step of the history. True when it changed the map (the caller draws no more this frame).
    fn place_rows(&mut self, ui: &mut egui::Ui, p: &mut Parts, name: &str, s: Selection) -> bool {
        let current = p.ws.doc.as_ref().is_some_and(|d| d.map.name == name);
        let (Some(feet), true) = (p.ws.feet_of(s).filter(|_| current), current) else { return false };
        let free = p.ws.turns_freely(s);
        let deg = p.ws.degrees_of(s).unwrap_or(0);
        let now = [feet.x, feet.y, deg as f32];
        let mut v = match &self.inspect_edit {
            Some((sel, v)) if *sel == s => *v,
            _ => now,
        };
        let mut take = false;
        let mut held = false;
        let ts = p.ws.ts();
        ui.horizontal(|ui| {
            for (k, word) in [(0, "Feet x"), (1, "Feet y")] {
                let l = ui.label(word).on_hover_text("Where its feet (the middle of its hitbox's front edge) are, in world pixels: a tile is 32. Drag it on the map with Ctrl for whole tiles, Ctrl+Shift for half tiles");
                let r = ui.add(egui::DragValue::new(&mut v[k]).speed(1.0).max_decimals(0).range(0.0..=1.0e6)).labelled_by(l.id);
                take |= r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus());
                held |= r.dragged() || r.has_focus();
            }
            ui.weak(format!("tile {}, {}", (v[0] / ts).floor(), ((v[1] - 0.5) / ts).floor()));
        });
        if free {
            ui.horizontal(|ui| {
                let l = ui.label("Angle").on_hover_text("How far it is turned, in degrees: 0 faces south, 90 west, 180 north, 270 east. R turns it 15 degrees further, Alt+R one degree, Shift+R back");
                let r = ui.add(egui::DragValue::new(&mut v[2]).speed(1.0).max_decimals(0).suffix(" degrees")).labelled_by(l.id);
                take |= r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged() && !r.has_focus());
                held |= r.dragged() || r.has_focus();
            });
        }
        if !take {
            self.inspect_edit = held.then_some((s, v));
            return false;
        }
        self.inspect_edit = None;
        let mut sel = s;
        let mut changed = false;
        if v[0].round() != now[0] || v[1].round() != now[1] {
            match p.ws.move_to(sel, vec2(v[0], v[1])) {
                Ok(n) => (sel, changed) = (n, true),
                Err(e) => p.ws.set_status(e),
            }
        }
        if free && v[2].round() as i32 != deg {
            match p.ws.set_degrees(sel, v[2].round() as i32) {
                Ok(n) => (sel, changed) = (n, true),
                Err(e) => p.ws.set_status(e),
            }
        }
        if changed {
            self.sel = vec![sel];
        }
        changed
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::mapview::ui_tests::{State, copy, village};
    use crate::thumbs::Thumbs;

    /// A placed chest given a container of its own: it starts as its definition's (the slots,
    /// the state it opens to), not as an empty one that would no longer open its lid.
    #[test]
    fn a_placed_things_own_starts_as_its_definitions() {
        let mut h = village("own");
        h.run();
        h.state_mut().ws.run_line("map.place prop chest 30 40").unwrap();
        h.state_mut().ws.history_frame(None);
        let (uid, theirs) = {
            let s = h.state();
            let map = &s.ws.doc.as_ref().unwrap().map;
            let uid = map.entities.iter().filter(|e| e.def == "chest").map(|e| e.uid).max().expect("the chest placed");
            (uid, s.ws.project.db.prop("chest").and_then(|d| d.container.clone()).filter(|c| !c.open_state.is_empty()).expect("the example's chest opens to a state"))
        };
        h.state_mut().view.sel = vec![Selection::Entity(uid)];
        h.run();
        h.get_by_label("Add Container").click();
        h.run();
        h.run();
        let own = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().container.clone().expect("its own container");
        assert_eq!((own.size, own.open_state.as_str()), (theirs.size, theirs.open_state.as_str()));
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    #[test]
    fn a_structure_is_worked_on_as_a_map_with_its_facts_in_the_inspector() {
        let dir = std::env::temp_dir().join(format!("rustpg-mapview-{}-structure", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.refresh_refs();
        ws.history_frame(None);
        let def = ws.project.db.structure("garden").expect("the example has a garden").clone();
        let name = ws.open_structure("garden").unwrap();
        ws.open_map(&name);
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let state = State { ws, view: MapView::default(), thumbs: Thumbs::default(), lists, asks: Vec::new(), link: None, dir };
        let mut h = Harness::builder().with_size(egui::vec2(1300.0, 1000.0)).build_ui_state(
            move |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
                s.view.show(ui, &mut parts, &name);
            },
            state,
        );
        h.run();
        // Nothing selected: the structure's own facts, not a map's light and weather.
        assert!(h.query_all_by_label_contains("A structure · 6 x 5 tiles").next().is_some());
        assert!(h.query_all_by_label("Light and weather").next().is_none());
        let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        field.focus();
        field.type_text(" (old)");
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.project.db.structure("garden").unwrap().name, format!("{} (old)", def.name));
        assert_eq!(s.ws.timeline.done.len(), 1, "typed, it is one step");
        // What it holds is listed as on any map; a piece of it taken away is gone from the
        // definition too, as a step of its own.
        let pieces = def.decor.len();
        let on_map = s.ws.doc.as_ref().unwrap().map.decor.len();
        assert_eq!(on_map, pieces, "the fence that hangs a pixel over its edge is on its map too");
        // A structure holds no zones: the tool for them isn't offered there.
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Zones").next().is_none());
        assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Collision").next().is_some());
        let first = s.ws.doc.as_ref().unwrap().map.decor[0];
        h.state_mut().view.sel = vec![Selection::Scenery(first)];
        h.run();
        h.get_by_label("Delete").click();
        h.run();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.decor.len(), on_map - 1);
        assert_eq!(s.ws.project.db.structure("garden").unwrap().decor.len(), pieces - 1);
        assert_eq!(s.ws.timeline.done.len(), 2);
        // Undone, it stands on the map again.
        h.state_mut().ws.undo().unwrap();
        h.run();
        let s = h.state();
        assert_eq!(s.ws.doc.as_ref().unwrap().map.decor.len(), on_map);
        assert_eq!(s.ws.project.db.structure("garden").unwrap().decor.len(), pieces);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_outliner_selects_and_the_inspector_changes_and_deletes() {
        let mut h = village("inspector");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "elder").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "elder").click();
        h.run();
        assert_eq!(h.state().view.sel, [Selection::Entity(uid)]);
        // Its form: what means something for a character, not a prop's fields.
        for label in ["Section Placed here", "Section Daily life", "Name", "Facing", "Schedule"] {
            assert!(h.query_all_by_label(label).next().is_some(), "no \"{label}\"");
        }
        assert!(h.query_all_by_label("Container").next().is_none() && h.query_all_by_label("Lock").next().is_none());
        // Typing a name changes the placed character, as one step with its name.
        let name = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name");
        name.focus();
        name.type_text("_1");
        h.run();
        let now = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().name.clone();
        assert!(now.contains("_1") && now != "elder", "{now}");
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "elder: Name", "named as a definition's form names its steps");
        // The definition is one click away.
        h.get_by_label("Edit definition").click();
        h.run();
        assert_eq!(h.state().asks, ["open character elder"]);
        // Delete, and undo brings the character back as it was.
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Delete").click();
        h.run();
        assert!(h.state().ws.doc.as_ref().unwrap().map.entity(uid).is_none() && h.state().view.sel.is_empty());
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().name, "elder");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_placed_character_moves_its_own_way_or_its_definitions() {
        let mut h = village("behaviour");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "rufus").unwrap().uid;
        h.get_by_role_and_label(egui::accesskit::Role::Button, "rufus").click();
        h.run();
        // None of its own: the line under it says what its definition does.
        let note = "None: as its definition, it wanders up to 4 tiles from its place";
        assert!(h.query_all_by_label(note).next().is_some(), "no note under Behavior");
        h.get_by_label("Add Behavior").click();
        h.run();
        let e = h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().clone();
        assert_eq!(e.behavior, Some(rustpg_engine::defs::Behavior::Static), "its own: it stands still");
        assert!(h.query_all_by_label(note).next().is_none(), "the note is for none");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_inspectors_steps_are_named_by_what_changed() {
        let mut h = village("step-names");
        h.run();
        let last = |h: &Harness<'static, State>| h.state().ws.timeline.done.last().map(|c| c.label.clone()).unwrap_or_default();
        // The map's settings (nothing selected): the map's name and the field.
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Fog").click();
        h.run();
        h.run();
        assert_eq!(last(&h), "village: Fog");
        // A zone: "Zone", its name, the field.
        let zone = h.state().ws.doc.as_ref().unwrap().map.zones[0].clone();
        h.state_mut().view.sel = vec![Selection::Zone(zone.uid)];
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Width").set_value_accesskit((zone.w + 1) as f64);
        h.run();
        h.run();
        assert_eq!(h.state().ws.doc.as_ref().unwrap().map.zones[0].w, zone.w + 1);
        assert_eq!(last(&h), format!("Zone {}: Width", zone.name));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_event_added_in_the_inspector_is_a_step_of_the_map() {
        let mut h = village("events");
        h.run();
        let uid = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().uid;
        let triggers = |h: &Harness<'static, State>| h.state().ws.doc.as_ref().unwrap().map.entity(uid).unwrap().triggers.clone();
        let before = triggers(&h);
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        // The event sheet in the Inspector (scrolled to: it is below the character's day): a
        // new event from the list of what a placed thing gets.
        h.get_by_label("+ Add an event…").scroll_to_me();
        h.run();
        h.get_by_label("+ Add an event…").click();
        h.run();
        h.get_by_label("When it is defeated").click();
        h.run();
        let now = triggers(&h);
        assert_eq!(now.len(), before.len() + 1);
        assert_eq!(now.last().unwrap().on, rustpg_engine::events::TriggerOn::Defeat);
        // (Named in the sheet's own words, not by the field the list is in.)
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "guard: an event added (When it is defeated)");
        // An action from the palette; undone twice, the guard is as it was.
        // (Its own event is open too: the new one's list is the last.)
        h.query_all_by_label("+ Add an action…").last().unwrap().scroll_to_me();
        h.run();
        h.query_all_by_label("+ Add an action…").last().unwrap().click();
        h.run();
        let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search the actions");
        search.focus();
        search.type_text("experience");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Give experience").click();
        h.run();
        assert!(matches!(triggers(&h).last().unwrap().actions.as_slice(), [rustpg_engine::events::Action::GiveXp { .. }]));
        // (Within a second of the event, the action is part of the same step: the Inspector's
        // changes of one thing come together as typing does.)
        while h.state_mut().ws.undo().is_some() {}
        assert_eq!(triggers(&h), before);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_event_of_a_placed_thing_is_tried_from_beside_it() {
        let mut h = village("try");
        h.run();
        let guard = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().clone();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        h.get_by_label("Try it").scroll_to_me();
        h.run();
        h.get_by_label("Try it").click();
        h.run();
        // Asked for: the game with the hero on a tile beside the guard, his event raised.
        let ts = h.state().ws.ts();
        let at = ((guard.x / ts).floor() as i32, ((guard.y - 0.5) / ts).floor() as i32);
        let [ask] = h.state().asks.as_slice() else { panic!("{:?}", h.state().asks) };
        // (The event the button is on alone: the guard's first own event.)
        let near = [(0, 1), (-1, 0), (1, 0), (0, -1), (0, 2)].iter().any(|d| *ask == format!("try {},{} Interact Some(Own(0))", at.0 + d.0, at.1 + d.1));
        assert!(near, "{ask} (the guard stands on {at:?})");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_placed_things_definition_events_are_shown_under_its_own_and_tried_alone() {
        let mut h = village("definition-events");
        h.run();
        let guard = h.state().ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "guard").unwrap().clone();
        // Its definition gets an event of its own (what every guard does when talked to).
        let event: rustpg_engine::events::Trigger = serde_json::from_value(serde_json::json!({"on": "Interact", "actions": [{"SetFlag": {"name": "def_try", "value": true}}]})).unwrap();
        let (def_name, k) = {
            let db = &mut h.state_mut().ws.project.db;
            let def = db.characters.iter_mut().find(|c| c.id == guard.def).unwrap();
            def.triggers.push(event);
            (def.name.clone(), def.triggers.len() - 1)
        };
        let own = guard.triggers.len();
        h.get_by_role_and_label(egui::accesskit::Role::Button, "guard").click();
        h.run();
        // Under its own events: the definition's, named, read only, with a way to change them.
        let heading = format!("From its definition ({def_name})");
        h.get_by_label(&heading).scroll_to_me();
        h.run();
        h.get_by_label(&format!("Change them in {def_name}")).click();
        h.run();
        assert_eq!(h.state().asks, [format!("open character {}", guard.def)]);
        h.state_mut().asks.clear();
        // *Try it* in reading order: the placed ones, then the definition's.
        let tries = h.query_all_by_label("Try it").count();
        assert_eq!(tries, own + k + 1, "{own} own, {} of its definition", k + 1);
        h.query_all_by_label("Try it").last().unwrap().scroll_to_me();
        h.run();
        h.query_all_by_label("Try it").last().unwrap().click();
        h.run();
        let [ask] = h.state().asks.as_slice() else { panic!("{:?}", h.state().asks) };
        assert!(ask.ends_with(&format!("Interact Some(Definition({k}))")), "{ask}");
        // Folded, it opens to its sentences (the definition's own words, not fields).
        assert_eq!(h.query_all_by_label_contains("def_try").count(), 0, "folded at first");
        h.get_by_label_contains(&format!("Open its definition's event {}: When", k + 1)).click();
        h.run();
        assert!(h.query_all_by_label_contains("def_try").count() > 0);
        // A definition without events shows nothing of it.
        h.state_mut().ws.project.db.characters.iter_mut().find(|c| c.id == guard.def).unwrap().triggers.clear();
        h.run();
        assert!(h.query_by_label(&heading).is_none());
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
}
