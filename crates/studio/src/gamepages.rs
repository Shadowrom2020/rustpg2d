//! What the settings pages show beyond their forms: on *Game* where the game starts (the start
//! map and one of its spawn points, the place shown on the map's picture), on *World* the
//! factions as a table of how they stand to each other, on *Scripts & plugins* the hooks, each
//! with what it is and the script functions it runs.
//!
//! The logic is `editor_core::gamesettings`. Nothing is kept here between frames but what is
//! typed (in egui's memory): a page is drawn from the project each time.

use eframe::egui::{self, RichText};
use editor_core::Workspace;
use rustpg_engine::factions::Attitude;
use rustpg_engine::hooks::HOOKS;

use crate::labels::Named;

/// What a page's control did: said in a line under it (and kept until the next).
fn said(ui: &mut egui::Ui, key: &str, r: Option<Result<String, String>>) {
    let id = egui::Id::unique(("game page said", key));
    if let Some(r) = r {
        ui.data_mut(|d| d.insert_temp(id, r));
    }
    match ui.data(|d| d.get_temp::<Result<String, String>>(id)) {
        Some(Ok(m)) if !m.is_empty() => {
            ui.weak(m);
        }
        Some(Err(e)) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        _ => {}
    }
}

/// Text typed into a field of a page, kept in egui's memory.
fn typed(ui: &egui::Ui, key: &str) -> (egui::Id, String) {
    let id = egui::Id::unique(("game page typed", key));
    (id, ui.data(|d| d.get_temp(id).unwrap_or_default()))
}

// ------------------------------------------------------------------ Game: where it starts

/// *Where the game starts*: the start map, its spawn point, the place on the map's picture.
pub fn start(ui: &mut egui::Ui, ws: &mut Workspace, show_map: &mut Option<String>) {
    ui.strong("Where the game starts");
    let (map, spawn) = (ws.project.config.start_map.clone(), ws.project.config.start_spawn.clone());
    let spawns = ws.spawns_of(&map);
    let mut r = None;
    ui.horizontal_wrapped(|ui| {
        let l = ui.label("Map");
        let mut pick = map.clone();
        egui::ComboBox::from_id_salt("start map").selected_text(if map.is_empty() { "(none)" } else { map.as_str() }).show_ui(ui, |ui| {
            for m in &ws.maps {
                ui.selectable_value(&mut pick, m.clone(), m.as_str());
            }
        }).response.labelled_by(l.id);
        if pick != map {
            r = Some(ws.set_start(&pick, None));
        }
        let l = ui.label("Spawn point");
        if spawns.is_empty() {
            ui.weak(format!("{map} has none: the player starts in its middle"));
        } else {
            let mut pick = spawn.clone();
            let shown = if spawns.iter().any(|s| s.name == spawn) { spawn.clone() } else { format!("{spawn} (not on the map)") };
            egui::ComboBox::from_id_salt("start spawn").selected_text(shown).show_ui(ui, |ui| {
                for s in &spawns {
                    ui.selectable_value(&mut pick, s.name.clone(), format!("{} (tile {}, {})", s.name, s.x, s.y));
                }
            }).response.labelled_by(l.id);
            if pick != spawn {
                r = Some(ws.set_start(&map, Some(&pick)));
            }
        }
        if !spawns.iter().any(|s| s.name == spawn) && ws.maps.contains(&map) && ui.button("Add a spawn point").on_hover_text("Puts one on the map's free tile nearest its middle: the game starts there").clicked() {
            r = Some(ws.add_start_spawn());
        }
        if ws.maps.contains(&map) && ui.button("Show the map").clicked() {
            *show_map = Some(map.clone());
        }
    });
    said(ui, "start", r);
    // The map's picture (a pixel a tile), the spawn points framed, the start's filled.
    let Some(tex) = picture(ui, ws, &map) else { return };
    let size = tex.resolution_vec2();
    let scale = (360.0 / size.x.max(size.y)).clamp(1.0, 8.0);
    let (rect, resp) = ui.allocate_exact_size(size * scale, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Outside);
    let at = |x: u32, y: u32, w: u32, h: u32| egui::Rect::from_min_size(rect.min + egui::vec2(x as f32, y as f32) * scale, egui::vec2(w.max(1) as f32, h.max(1) as f32) * scale);
    let gold = egui::Color32::from_rgb(255, 200, 40);
    for s in &spawns {
        let r = at(s.x, s.y, s.w, s.h).expand(2.0);
        if s.name == spawn {
            painter.rect_filled(r, 2.0, gold);
            painter.rect_stroke(r, 2.0, egui::Stroke::new(2.0, egui::Color32::BLACK), egui::StrokeKind::Outside);
        } else {
            painter.rect_stroke(r, 2.0, egui::Stroke::new(1.5, egui::Color32::WHITE), egui::StrokeKind::Outside);
        }
    }
    let here = spawns.iter().find(|s| s.name == spawn).map_or_else(|| format!("{map}: no spawn point {spawn}, the middle of the map"), |s| format!("{map}: {} at tile {}, {}", s.name, s.x, s.y));
    resp.on_hover_text(format!("{here}. Framed: the map's other spawn points")).widget_info_named_as(egui::Role::Image, format!("Where the game starts: {here}"));
}

/// The picture of map `name`, made again when it may have changed (every few seconds).
fn picture(ui: &egui::Ui, ws: &Workspace, name: &str) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("start map picture", name));
    let now = ui.input(|i| i.time);
    if let Some((t, at)) = ui.data(|d| d.get_temp::<(egui::TextureHandle, f64)>(id)) {
        if now - at < 3.0 {
            return Some(t);
        }
    }
    let (w, h, px) = ws.map_picture(name)?;
    if px.len() != (w * h * 4) as usize || w == 0 || h == 0 {
        return None;
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
    let t = ui.ctx().load_texture(format!("start {name}"), image, egui::TextureOptions::NEAREST);
    ui.data_mut(|d| d.insert_temp(id, (t.clone(), now)));
    Some(t)
}

// ------------------------------------------------------------------ World: the factions

/// The words of an attitude with the standing it gives the player when one is theirs.
fn attitude_words(a: Attitude) -> String {
    format!("{} {:+}", a.label(), a.standing())
}

/// What the column *Kills don't matter* of the factions' table says.
const KILLS_DONT_MATTER: &str = "Killing one of its characters never costs the player standing with it, seen or not (wild beasts, mindless monsters)";

/// *Factions*: a row and a column a faction, each cell how the two stand to each other; the
/// player's faction marked, with the standing the player starts at with each.
pub fn factions(ui: &mut egui::Ui, ws: &mut Workspace) {
    ui.strong("Factions");
    ui.weak("Who is hostile to whom. Characters of two hostile factions fight each other; the player starts at a standing with every faction from how it stands to the player's own (theirs: 100). At -20 or below a faction's characters attack the player.");
    let list = ws.project.config.factions.list.clone();
    let player = ws.player_faction();
    let mut r = None;
    if list.is_empty() {
        ui.weak("This game has no factions yet: everyone is neutral, and only characters marked Hostile attack.");
    } else {
        egui::ScrollArea::horizontal().id_salt("factions table").show(ui, |ui| {
            egui::Grid::new("factions grid").striped(true).spacing(egui::vec2(10.0, 4.0)).show(ui, |ui| {
                ui.label("");
                for f in &list {
                    let mark = if f.id == player { " (the player's)" } else { "" };
                    ui.label(RichText::new(format!("{}{mark}", f.name)).strong()).on_hover_text(format!("id {}", f.id));
                }
                ui.label(RichText::new("The player starts at").strong()).on_hover_text("The player's standing with each faction when a game begins (from the player's faction and this table)");
                ui.label(RichText::new("Kills don't matter").strong()).on_hover_text(KILLS_DONT_MATTER);
                ui.end_row();
                for a in &list {
                    // The row's faction: its name, and a menu for its name, id and removal.
                    let mark = if a.id == player { " (the player's)" } else { "" };
                    ui.menu_button(RichText::new(format!("{}{mark}", a.name)).strong(), |ui| {
                        ui.label(format!("id {}", a.id));
                        let (nid, mut name) = typed(ui, &format!("name {}", a.id));
                        if name.is_empty() {
                            name = a.name.clone();
                        }
                        ui.horizontal(|ui| {
                            let l = ui.label("Name");
                            let t = ui.add(egui::TextEdit::singleline(&mut name).desired_width(150.0)).labelled_by(l.id);
                            if t.changed() {
                                ui.data_mut(|d| d.insert_temp(nid, name.clone()));
                            }
                            if ui.button("Rename").widget_info_named_as(egui::Role::Button, format!("Rename {}", a.id)).clicked() || (t.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                r = Some(ws.faction_set_name(&a.id, &name).map(|()| format!("{} is called {name} now", a.id)));
                                ui.data_mut(|d| d.remove::<String>(nid));
                                ui.close();
                            }
                        });
                        let (iid, mut new_id) = typed(ui, &format!("id {}", a.id));
                        ui.horizontal(|ui| {
                            let l = ui.label("Id");
                            if ui.add(egui::TextEdit::singleline(&mut new_id).hint_text(a.id.as_str()).desired_width(150.0)).labelled_by(l.id).changed() {
                                ui.data_mut(|d| d.insert_temp(iid, new_id.clone()));
                            }
                            if ui.button("Change the id").on_hover_text("Every character, race, placed character, event and script that names it follows").widget_info_named_as(egui::Role::Button, format!("Change the id of {}", a.id)).clicked() {
                                r = Some(ws.faction_set_id(&a.id, &new_id));
                                ui.data_mut(|d| d.remove::<String>(iid));
                                ui.close();
                            }
                        });
                        if ui.button("Remove").on_hover_text("Takes it out with its attitudes; what still names it is said").widget_info_named_as(egui::Role::Button, format!("Remove {}", a.id)).clicked() {
                            r = Some(ws.faction_remove(&a.id));
                            ui.close();
                        }
                    });
                    for b in &list {
                        if a.id == b.id {
                            ui.weak("itself");
                            continue;
                        }
                        let now = ws.project.config.factions.attitude(&a.id, &b.id);
                        let mut pick = now;
                        egui::ComboBox::from_id_salt(("attitude", &a.id, &b.id)).selected_text(now.label()).show_ui(ui, |ui| {
                            for at in Attitude::ALL {
                                ui.selectable_value(&mut pick, at, at.label());
                            }
                        }).response.widget_info_named_as(egui::Role::ComboBox, format!("{} and {}", a.id, b.id));
                        if pick != now {
                            r = Some(ws.faction_set_attitude(&a.id, &b.id, pick).map(|()| String::new()));
                        }
                    }
                    let start = ws.project.config.factions.base_standing(&player, &a.id);
                    ui.label(if a.id == player { format!("{start:+} (their own)") } else { format!("{start:+}") });
                    let mut free = a.kills_dont_matter;
                    let c = ui.checkbox(&mut free, "").on_hover_text(KILLS_DONT_MATTER);
                    c.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, free, format!("Kills of {} don't matter", a.id)));
                    if c.changed() {
                        r = Some(ws.faction_set_kills_dont_matter(&a.id, free).map(|()| String::new()));
                    }
                    ui.end_row();
                }
            });
        });
        if player.is_empty() {
            ui.weak("The player's character belongs to no faction (its definition's Faction, else its race's): the player starts neutral to every faction.");
        }
        ui.weak(format!("The standing the player starts at with a faction from how it stands to theirs: {}, {}, {}.", attitude_words(Attitude::Hostile), attitude_words(Attitude::Neutral), attitude_words(Attitude::Friendly)));
    }
    ui.horizontal(|ui| {
        let (id, mut name) = typed(ui, "new faction");
        let t = ui.add(egui::TextEdit::singleline(&mut name).hint_text("A new faction's name").desired_width(200.0)).widget_info_named_as(egui::Role::TextInput, "A new faction's name");
        if t.changed() {
            ui.data_mut(|d| d.insert_temp(id, name.clone()));
        }
        let enter = t.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button("+ Add a faction").clicked() || (enter && !name.trim().is_empty()) {
            r = Some(ws.faction_add(&name));
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
    said(ui, "factions", r);
    ui.add_space(6.0);
    ui.separator();
}

// ------------------------------------------------------------------ Scripts & plugins: hooks

/// *Hooks*: every moment the engine calls script functions at, with what it is and the map it
/// hands over; the functions it runs (picked from the project's), their priority, on / off and
/// order; *+ New function* writes one (refused in a toast while hooks.rhai is in `unsaved`, the
/// scripts open in tabs with changes not saved).
pub fn hooks(ui: &mut egui::Ui, ws: &mut Workspace, unsaved: &[std::path::PathBuf]) {
    ui.strong("Hooks");
    ui.weak("Moments the game calls script functions at, to change what happens: a function gets a map (m) of what is about to happen and hands it back changed. Several on one hook run by priority (lower first), then in their order here.");
    let functions = ws.refs.functions.clone();
    let mut r = None;
    let entries = ws.project.config.hooks.clone();
    for (hook, fields, doc) in HOOKS {
        let mine: Vec<usize> = (0..entries.len()).filter(|&k| entries[k].hook == *hook).collect();
        let title = if mine.is_empty() { hook.to_string() } else { format!("{hook} ({})", mine.len()) };
        egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("hook", hook)).default_open(!mine.is_empty()).show(ui, |ui| {
            ui.label(doc.replace('`', ""));
            if !fields.is_empty() {
                ui.weak(format!("m holds: {fields}"));
            }
            for (n, &k) in mine.iter().enumerate() {
                let d = &entries[k];
                ui.horizontal_wrapped(|ui| {
                    let mut on = d.enabled;
                    let c = ui.checkbox(&mut on, "").on_hover_text("Off: the game doesn't call it (the entry stays)");
                    c.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("{hook} {} is on", d.function)));
                    if c.changed() {
                        r = Some(ws.hook_set(k, None, None, Some(on)).map(|()| String::new()));
                    }
                    let mut pick = d.function.clone();
                    let known = functions.contains(&d.function);
                    let shown = if known { d.function.clone() } else { format!("{} (no such function)", d.function) };
                    egui::ComboBox::from_id_salt(("hook function", k)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                        for f in &functions {
                            ui.selectable_value(&mut pick, f.clone(), f.as_str());
                        }
                    }).response.widget_info_named_as(egui::Role::ComboBox, format!("{hook} function {}", n + 1));
                    if pick != d.function {
                        r = Some(ws.hook_set(k, Some(&pick), None, None).map(|()| String::new()));
                    }
                    let l = ui.label("priority");
                    let mut p = d.priority;
                    if ui.add(egui::DragValue::new(&mut p).range(-1000..=1000)).labelled_by(l.id).on_hover_text("Lower runs first").changed() {
                        r = Some(ws.hook_set(k, None, Some(p), None).map(|()| String::new()));
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("^").small()).on_hover_text("Earlier (of equal priorities)").widget_info_named_as(egui::Role::Button, format!("{hook} {} earlier", d.function)).clicked() {
                        r = Some(ws.hook_move(k, true).map(|()| String::new()));
                    }
                    if ui.add_enabled(n + 1 < mine.len(), egui::Button::new("v").small()).on_hover_text("Later (of equal priorities)").widget_info_named_as(egui::Role::Button, format!("{hook} {} later", d.function)).clicked() {
                        r = Some(ws.hook_move(k, false).map(|()| String::new()));
                    }
                    if ui.small_button("Take out").on_hover_text("The hook no longer runs it; the function stays in the scripts").widget_info_named_as(egui::Role::Button, format!("Take {} out of {hook}", d.function)).clicked() {
                        r = Some(ws.hook_remove(k));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if !functions.is_empty() {
                    let mut pick = String::new();
                    egui::ComboBox::from_id_salt(("hook add", hook)).selected_text("+ Run a function").width(200.0).show_ui(ui, |ui| {
                        for f in &functions {
                            ui.selectable_value(&mut pick, f.clone(), f.as_str());
                        }
                    }).response.widget_info_named_as(egui::Role::ComboBox, format!("Run a function at {hook}"));
                    if !pick.is_empty() {
                        r = Some(ws.hook_add(hook, &pick));
                    }
                }
                if ui.button("+ New function").on_hover_text(format!("Writes a function for {hook} into scripts/hooks.rhai, with what its map holds, and runs it here")).widget_info_named_as(egui::Role::Button, format!("New function for {hook}")).clicked() {
                    let made = ws.hook_new_function(hook, unsaved);
                    // (Said where the button is: a line under the page could be scrolled away.)
                    if let Err(e) = &made {
                        crate::toasts::refuse(format!("No new function for {hook}: {e}"));
                    }
                    r = Some(made);
                }
            });
        });
    }
    // Entries of hooks this engine doesn't call (from an older or newer project).
    for (k, d) in entries.iter().enumerate().filter(|(_, d)| !rustpg_engine::hooks::known(&d.hook)) {
        ui.horizontal(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, format!("\"{}\" isn't a hook this engine calls ({} is never run)", d.hook, d.function));
            if ui.small_button("Take out").widget_info_named_as(egui::Role::Button, format!("Take {} out of {}", d.function, d.hook)).clicked() {
                r = Some(ws.hook_remove(k));
            }
        });
    }
    said(ui, "hooks", r);
    ui.add_space(6.0);
    ui.separator();
}

// ------------------------------------------------------------------ the script's words

/// `factions [add NAME…|name ID NAME…|id OLD NEW|remove ID|set A B hostile|neutral|friendly]`.
pub fn factions_word(ws: &mut Workspace, args: &[String]) -> String {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let rest = |i: usize| args[i.min(args.len())..].join(" ");
    let r = match arg(0) {
        "" => Ok(String::new()),
        "add" => ws.faction_add(&rest(1)),
        "name" => ws.faction_set_name(arg(1), &rest(2)).map(|()| String::new()),
        "id" => ws.faction_set_id(arg(1), arg(2)),
        "remove" => ws.faction_remove(arg(1)),
        "set" => match Attitude::ALL.into_iter().find(|a| a.label() == arg(3)) {
            Some(a) => ws.faction_set_attitude(arg(1), arg(2), a).map(|()| String::new()),
            None => Err("set A B hostile|neutral|friendly".into()),
        },
        "kills_dont_matter" if ["on", "off"].contains(&arg(2)) => ws.faction_set_kills_dont_matter(arg(1), arg(2) == "on").map(|()| String::new()),
        "kills_dont_matter" => Err("kills_dont_matter ID on|off".into()),
        other => Err(format!("factions {other}: add, name, id, remove, set, kills_dont_matter")),
    };
    word_line(ws.factions_status(), r)
}

/// `hooks [add HOOK FUNCTION|new HOOK|on|off K|priority K N|function K F|up|down K|remove K]`
/// (K = the entry's number in the settings' list, from 0).
pub fn hooks_word(ws: &mut Workspace, args: &[String], unsaved: &[std::path::PathBuf]) -> String {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let k = arg(1).parse::<usize>().unwrap_or(usize::MAX);
    let r = match arg(0) {
        "" => Ok(String::new()),
        "add" => ws.hook_add(arg(1), arg(2)),
        "new" => ws.hook_new_function(arg(1), unsaved),
        "on" | "off" => ws.hook_set(k, None, None, Some(arg(0) == "on")).map(|()| String::new()),
        "priority" => ws.hook_set(k, None, Some(arg(2).parse().unwrap_or(0)), None).map(|()| String::new()),
        "function" => ws.hook_set(k, Some(arg(2)), None, None).map(|()| String::new()),
        "up" | "down" => ws.hook_move(k, arg(0) == "up").map(|()| String::new()),
        "remove" => ws.hook_remove(k),
        other => Err(format!("hooks {other}: add, new, on, off, priority, function, up, down, remove")),
    };
    word_line(ws.hooks_status(), r)
}

/// `start [MAP [SPAWN]|spawn]` (`spawn` = *Add a spawn point*).
pub fn start_word(ws: &mut Workspace, args: &[String]) -> String {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let r = match arg(0) {
        "" => Ok(String::new()),
        "spawn" => ws.add_start_spawn(),
        map => ws.set_start(map, (!arg(1).is_empty()).then(|| arg(1))),
    };
    word_line(ws.start_status(), r)
}

fn word_line(status: String, r: Result<String, String>) -> String {
    match r {
        Ok(m) if m.is_empty() => status,
        Ok(m) => format!("{status} said={m}"),
        Err(e) => format!("failed: {e}"),
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn project(name: &str) -> (Workspace, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg_gamepages_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        (Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap(), dir)
    }

    #[test]
    fn factions_are_added_and_set_against_each_other_in_the_table() {
        let (ws, dir) = project("factions");
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(|ui, ws: &mut Workspace| factions(ui, ws), ws);
        h.run();
        h.get_by_label("A new faction's name").click();
        h.run();
        h.get_by_label("A new faction's name").type_text("Forest folk");
        h.run();
        h.get_by_label("+ Add a faction").click();
        h.run_steps(2);
        h.get_by_label("A new faction's name").click();
        h.run();
        h.get_by_label("A new faction's name").type_text("Bandits");
        h.run();
        h.get_by_label("+ Add a faction").click();
        h.run_steps(2);
        assert_eq!(h.state().project.config.factions.list.len(), 2);
        h.get_by_label("forest_folk and bandits").click();
        h.run_steps(2);
        h.get_by_label("hostile").click();
        h.run_steps(2);
        assert_eq!(h.state().project.config.factions.attitude("bandits", "forest_folk"), Attitude::Hostile, "one cell sets both");
        assert!(h.state().factions_status().contains("forest_folk/bandits:hostile"), "{}", h.state().factions_status());
        h.get_by_label("Kills of bandits don't matter").click();
        h.run_steps(2);
        assert!(h.state().factions_status().ends_with("kills_dont_matter=[bandits]"), "{}", h.state().factions_status());
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hook_gets_a_new_function_and_is_switched_off() {
        let (ws, dir) = project("hooks");
        // (hooks.rhai open in a script tab with changes not saved, until it is "saved".)
        let unsaved = std::rc::Rc::new(std::cell::RefCell::new(vec![dir.join("scripts").join("hooks.rhai")]));
        let open = unsaved.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 900.0)).build_ui_state(move |ui, ws: &mut Workspace| hooks(ui, ws, &open.borrow()), ws);
        h.run();
        h.get_by_label("heal").click();
        h.run_steps(2);
        let mut toasts = crate::toasts::Toasts::around(h.state());
        h.get_by_label("New function for heal").click();
        h.run_steps(2);
        assert_eq!(h.state().hooks_status(), "hooks=[]", "refused");
        toasts.frame(h.state());
        let said = toasts.status(h.state()).join(" | ");
        assert!(said.contains("No new function for heal: hooks.rhai is open with changes that aren't saved") && said.contains("(refused)"), "a toast says it: {said}");
        unsaved.borrow_mut().clear();
        h.get_by_label("New function for heal").click();
        h.run_steps(2);
        assert_eq!(h.state().hooks_status(), "hooks=[heal:on_heal:0:on]");
        assert!(std::fs::read_to_string(dir.join("scripts").join("hooks.rhai")).unwrap().contains("fn on_heal(m)"));
        h.get_by_label("heal on_heal is on").click();
        h.run_steps(2);
        assert_eq!(h.state().hooks_status(), "hooks=[heal:on_heal:0:off]");
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_start_is_picked_among_the_start_maps_spawns() {
        let (mut ws, dir) = project("start");
        let map = ws.project.config.start_map.clone();
        ws.project.config.start_spawn = "gate".into();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(
            |ui, ws: &mut Workspace| {
                let mut show = None;
                start(ui, ws, &mut show);
            },
            ws,
        );
        h.run();
        h.get_by_label("Add a spawn point").click();
        h.run_steps(2);
        assert!(h.state().start_status().starts_with(&format!("start={map}@gate spawns=[")), "{}", h.state().start_status());
        assert!(h.state().map_now(&map).unwrap().spawn_point("gate").is_some());
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
