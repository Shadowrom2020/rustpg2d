//! The workspace on a scratch copy of the example project, without a window or a graphics
//! adapter: opening, changing definitions and a map, undo, renaming, saving.

use std::path::{Path, PathBuf};

use rustpg_editor_core::{Gpu, Workspace};
use rustpg_engine::refactor::RefKind;

/// A scratch copy of the example project (without save games), as a folder project.
fn example_copy(name: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }
    let to = std::env::temp_dir().join(format!("rustpg-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &to);
    to
}

/// Every file below `dir` with its bytes.
fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_path_buf(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = Default::default();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn a_change_undone_and_saved_leaves_the_files_as_they_were() {
    let dir = example_copy("undo");
    let before = snapshot(&dir);
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert!(ws.project_open && ws.maps.contains(&"village".to_string()));
    assert_eq!(ws.doc.as_ref().map(|d| d.map.name.as_str()), Some(ws.project.config.start_map.as_str()));
    ws.history_frame(None);

    // A definition's name, as a form would change it; then a second definition.
    let first = ws.project.db.items[0].name.clone();
    ws.project.db.items[0].name = "Changed".into();
    ws.history_frame(Some(7));
    ws.project.db.items[1].name = "Changed too".into();
    ws.history_frame(None);
    assert!(ws.can_undo() && ws.defs_dirty && ws.is_dirty());
    assert_eq!(ws.timeline.status(), "2/0");
    ws.undo();
    assert_eq!(ws.project.db.items[0].name, "Changed");
    ws.undo();
    assert_eq!(ws.project.db.items[0].name, first);
    assert!(!ws.defs_dirty, "back at the saved definitions");
    ws.redo();
    assert_eq!(ws.project.db.items[0].name, "Changed");
    ws.undo();

    // A map edit and its undo.
    let doc = ws.doc.as_mut().unwrap();
    let was = doc.map.collision[0];
    doc.paint_collision(0, 0, if was == 1 { 2 } else { 1 });
    doc.end_stroke();
    assert!(ws.is_dirty());
    ws.begin("Paint collision");
    ws.history_frame(None);
    assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Paint collision"));
    assert!(ws.undo().is_some_and(|m| m.contains("Paint collision") && m.contains("map ")));
    assert!(!ws.is_dirty());

    ws.save_all();
    assert_eq!(snapshot(&dir), before, "nothing was written differently");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_maps_stay_open_with_their_changes() {
    let dir = example_copy("maps");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.open_map("house");
    ws.doc.as_mut().unwrap().paint_collision(1, 1, 1);
    ws.doc.as_mut().unwrap().end_stroke();
    ws.open_map("village");
    assert_eq!(ws.doc.as_ref().unwrap().map.name, "village");
    assert!(ws.parked.get("house").is_some_and(|d| d.is_dirty()), "the house keeps its unsaved change");
    assert!(ws.open_maps().len() >= 2);
    ws.open_map("house");
    assert!(ws.doc.as_ref().unwrap().can_undo(), "and its history");
    ws.save_all();
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renaming_an_item_reaches_maps_and_scripts_and_undoes() {
    let dir = example_copy("rename");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    assert!(ws.project.db.has(RefKind::Item, "potion"));
    let msg = ws.try_rename_id(RefKind::Item, "potion", "healing_draught").unwrap();
    ws.history_frame(None);
    assert!(msg.contains("reference(s) updated"), "{msg}");
    assert!(ws.project.db.has(RefKind::Item, "healing_draught") && !ws.project.db.has(RefKind::Item, "potion"));
    assert!(ws.try_rename_id(RefKind::Item, "healing_draught", "bad id!").is_err());
    assert!(ws.try_rename_id(RefKind::Item, "healing_draught", "apple").is_err(), "taken");
    ws.undo();
    assert!(ws.project.db.has(RefKind::Item, "potion") && !ws.project.db.has(RefKind::Item, "healing_draught"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_history_over_maps_and_definitions() {
    let dir = example_copy("timeline");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("house");
    // A map edit, a definition edit, another map's edit: three entries, in that order.
    ws.doc.as_mut().unwrap().paint_collision(2, 2, 1);
    ws.doc.as_mut().unwrap().end_stroke();
    ws.history_frame(None);
    let name = ws.project.db.items[0].name.clone();
    ws.begin("Rename the first item");
    ws.project.db.items[0].name = "Other".into();
    ws.history_frame(None);
    ws.open_map("village");
    ws.doc.as_mut().unwrap().paint_collision(3, 3, 1);
    ws.doc.as_mut().unwrap().end_stroke();
    ws.history_frame(None);
    let labels: Vec<String> = ws.timeline.done.iter().map(|c| format!("{}@{}", c.label, c.at.describe())).collect();
    assert_eq!(labels, ["Edit map@map house", "Rename the first item@definitions", "Edit map@map village"]);

    // A document's own undo leaves the later changes elsewhere alone.
    use rustpg_editor_core::timeline::Where;
    assert!(ws.undo_at(&Where::Map("house".into())).is_some());
    assert!(!ws.parked["house"].is_dirty() && ws.doc.as_ref().unwrap().is_dirty());
    assert_eq!(ws.project.db.items[0].name, "Other");
    // Undo takes the latest wherever it was: the village, then the item.
    assert!(ws.undo().unwrap().contains("map village"));
    assert!(ws.undo().unwrap().contains("Rename the first item"));
    assert_eq!(ws.project.db.items[0].name, name);
    assert!(!ws.is_dirty() && !ws.can_undo() && ws.can_redo());
    // And back again.
    while ws.redo().is_some() {}
    assert_eq!(ws.project.db.items[0].name, "Other");
    assert!(ws.parked["house"].is_dirty() && ws.doc.as_ref().unwrap().is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn commands_run_by_name_and_name_their_changes() {
    let dir = example_copy("commands");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert!(ws.run_line("map.open house").unwrap().contains("house"));
    assert!(ws.run_line("map.open nowhere").is_err());
    assert!(ws.run_line("no.such").is_err());
    // A rename is one history entry under the command's title, and undo takes it back.
    ws.run_line("edit.rename item potion healing_draught").unwrap();
    assert_eq!(ws.timeline.done.last().map(|c| c.label.as_str()), Some("Rename"));
    assert!(ws.project.db.has(RefKind::Item, "healing_draught"));
    let hits = ws.run_line("find.search healing_draught").unwrap();
    assert!(hits.starts_with("2 hits") && hits.contains("healing_draught"), "{hits}");
    assert!(ws.run_line("edit.undo").unwrap().contains("Rename"));
    assert!(ws.project.db.has(RefKind::Item, "potion"));
    let usages = ws.run_line("find.usages item potion").unwrap();
    assert!(usages.contains("usages of item") || usages.contains("usage of item"), "{usages}");
    assert!(ws.run_line("edit.undo").is_err(), "nothing left");
    let problems = ws.run_line("check.problems").unwrap();
    assert!(problems.starts_with("0 errors"), "the example has no errors: {problems}");
    assert!(ws.run_line("file.save_all").is_ok() && !ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tags_and_folders_are_written_follow_renames_and_undo() {
    use rustpg_editor_core::meta::{Meta, FILE};
    let dir = example_copy("meta");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    assert!(ws.meta.assets.is_empty() && !dir.join(FILE).exists());

    // Commands, as the palette, a script or the window issue them.
    ws.run_line("meta.tag item potion Act 1").unwrap();
    ws.run_line("meta.tag item potion act 1").unwrap();
    ws.run_line("meta.folder item potion  Shop / Potions ").unwrap();
    ws.run_line("meta.favorite map village").unwrap();
    assert!(ws.run_line("meta.tag item no_such_item x").is_err());
    let potion = ws.meta.of(RefKind::Item, "potion").unwrap().clone();
    assert_eq!((potion.tags.as_slice(), potion.folder.as_str()), (["Act 1".to_string()].as_slice(), "Shop/Potions"));
    assert_eq!(Meta::load(&dir), ws.meta, "written at once");
    assert!(!ws.is_dirty(), "notes aren't unsaved changes");

    // A copy starts with the folder and tags; a rename takes them along.
    ws.run_line("defs.duplicate item potion big_potion").unwrap();
    assert_eq!(ws.meta.of(RefKind::Item, "big_potion").unwrap().tags, ["Act 1"]);
    ws.run_line("edit.rename item big_potion grand_potion").unwrap();
    assert!(ws.meta.of(RefKind::Item, "big_potion").is_none());
    assert_eq!(ws.meta.of(RefKind::Item, "grand_potion").unwrap().folder, "Shop/Potions");

    // Every step undoes: the rename, the copy (with what was noted for it), the favourite…
    ws.run_line("edit.undo").unwrap();
    assert!(ws.meta.of(RefKind::Item, "big_potion").is_some() && ws.meta.of(RefKind::Item, "grand_potion").is_none());
    ws.run_line("edit.undo").unwrap();
    assert!(!ws.project.db.has(RefKind::Item, "big_potion") && ws.meta.of(RefKind::Item, "big_potion").is_none());
    ws.run_line("edit.undo").unwrap();
    assert!(ws.meta.of(RefKind::Map, "village").is_none());
    ws.run_line("edit.undo").unwrap();
    assert_eq!(ws.meta.of(RefKind::Item, "potion").unwrap().folder, "");
    ws.run_line("edit.undo").unwrap();
    assert!(ws.meta.assets.is_empty());
    ws.run_line("edit.redo").unwrap();
    assert_eq!(ws.meta.of(RefKind::Item, "potion").unwrap().tags, ["Act 1"]);
    assert_eq!(Meta::load(&dir), ws.meta);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_definition_is_made_from_its_name() {
    let dir = example_copy("make");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    // Blank, with the name; the id is made from it, and numbered when taken.
    assert_eq!(ws.run_line("defs.make item Moon Blade").unwrap(), "Made item \"moon_blade\"");
    assert_eq!(ws.project.db.item("moon_blade").unwrap().name, "Moon Blade");
    assert_eq!(ws.make_def(RefKind::Item, "Moon Blade", None).unwrap(), "moon_blade_2");
    // A copy of another, renamed; a quest's name is its title.
    ws.run_line("defs.make item from:iron_sword Sun Blade").unwrap();
    let (sun, iron) = (ws.project.db.item("sun_blade").unwrap().clone(), ws.project.db.item("iron_sword").unwrap().clone());
    assert_eq!((sun.name.as_str(), &sun.weapon, &sun.icon), ("Sun Blade", &iron.weapon, &iron.icon));
    let quest = ws.make_def(RefKind::Quest, "Find the Cat", None).unwrap();
    assert_eq!(ws.project.db.quests.iter().find(|q| q.id == quest).unwrap().title, "Find the Cat");
    assert!(ws.make_def(RefKind::Item, "  ", None).is_err());
    // Each is one step.
    for _ in 0..4 {
        ws.run_line("edit.undo").unwrap();
    }
    assert!(ws.project.db.item("moon_blade").is_none() && ws.project.db.item("sun_blade").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_change_as_data_are_saved_and_undone() {
    let dir = example_copy("settings");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    let before = ws.project.config.clone();
    // A setting of every page of the settings (`schema::PAGES`), changed as a form does.
    let mut value = ws.config_value();
    value["name"] = "Another Game".into();
    value["inventory_size"] = 31.into();
    value["rules"]["show_checks"] = (!before.rules.show_checks).into();
    value["day_minutes"] = 30.0.into();
    value["dialog_portraits"] = (!before.dialog_portraits).into();
    value["battle_music"] = "".into();
    value["languages"] = serde_json::json!(["de", "fr"]);
    ws.set_config_value(value).unwrap();
    ws.history_frame(None);
    assert!(ws.is_dirty() && ws.timeline.status().starts_with("1/"));
    // What isn't valid settings changes nothing, and says why.
    let mut bad = ws.config_value();
    bad["inventory_size"] = "many".into();
    let e = ws.set_config_value(bad).unwrap_err();
    assert!(e.contains("inventory_size") || e.contains("invalid type"), "{e}");
    assert_eq!(ws.project.config.inventory_size, 31);
    // Saved, a second workspace reads the same.
    ws.save_all();
    let again = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert_eq!(again.project.config, ws.project.config);
    assert_eq!((again.project.config.name.as_str(), again.project.config.day_minutes, again.project.config.languages.len()), ("Another Game", 30.0, 2));
    // One step back: as it was.
    ws.run_line("edit.undo").unwrap();
    assert_eq!(ws.project.config, before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn things_are_placed_changed_and_removed_on_a_map_step_by_step() {
    use rustpg_editor_core::workspace::Selection;
    use rustpg_engine::entity::EntityKind;
    let dir = example_copy("mapedit");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let ts = ws.ts();
    let (entities, zones) = (ws.doc.as_ref().unwrap().map.entities.len(), ws.doc.as_ref().unwrap().map.zones.len());

    // Placing: on the grid, named by what was placed.
    let feet = ws.snap_feet(EntityKind::Character, "guard", gfx::math::vec2(40.3 * ts, 30.6 * ts), false);
    let uid = ws.place_entity(EntityKind::Character, "guard", feet).unwrap();
    ws.history_frame(None);
    assert_eq!(ws.timeline.done.last().unwrap().label, "Place Town Guard");
    assert!(ws.place_entity(EntityKind::Character, "nobody", feet).is_err());
    assert!(ws.place_entity(EntityKind::Prop, "barrel", gfx::math::vec2(-40.0, 10.0)).is_err(), "not outside the map");

    // The Inspector's round trip: a name; a change of what it is is refused.
    let mut value = ws.entity_value(uid).unwrap();
    value["name"] = "night_watch".into();
    ws.set_entity_value(uid, value.clone()).unwrap();
    ws.history_frame(None);
    assert_eq!(ws.find_object("night_watch"), Some(Selection::Entity(uid)));
    value["kind"] = "Prop".into();
    assert!(ws.set_entity_value(uid, value).is_err());

    // A zone, cut to the map; its name must stay its own.
    let kind = rustpg_engine::map::ZoneKind::Spawn;
    let zone = ws.add_zone(kind, (78, 58, 5, 5)).unwrap();
    ws.history_frame(None);
    let z = ws.doc.as_ref().unwrap().map.zones.iter().find(|z| z.uid == zone).unwrap().clone();
    assert_eq!((z.x, z.y, z.w, z.h), (78, 58, 2, 2));
    let mut value = ws.zone_value(zone).unwrap();
    value["name"] = ws.doc.as_ref().unwrap().map.zones[0].name.clone().into();
    assert!(ws.set_zone_value(zone, value).unwrap_err().contains("another zone"));

    // Copies stand a tile further and get names of their own; deleting takes them all.
    let copies = ws.duplicate_objects(&[Selection::Entity(uid), Selection::Zone(zone)]);
    ws.history_frame(None);
    assert_eq!(copies.len(), 2);
    assert!(ws.find_object("night_watch_copy").is_some());
    assert_eq!(ws.turn_entity(uid), Ok(()));
    ws.history_frame(None);
    assert_eq!(ws.delete_objects(&copies), 2);
    ws.history_frame(None);
    let labels: Vec<&str> = ws.timeline.done.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Place Town Guard", "Change night_watch", "Add a spawn zone", "Duplicate 2 things", "Turn night_watch", "Delete 2 things"]);

    // Everything undone: the map is as it was, and clean.
    while ws.undo().is_some() {}
    let map = &ws.doc.as_ref().unwrap().map;
    assert_eq!((map.entities.len(), map.zones.len()), (entities, zones));
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scenery_ground_scatter_and_structures_are_steps_of_a_map() {
    use rustpg_editor_core::mapedit::Brush;
    use rustpg_editor_core::workspace::Selection;
    use gfx::math::vec2;
    let dir = example_copy("scenery");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let ts = ws.ts();
    let count = |ws: &Workspace| (ws.doc.as_ref().unwrap().map.entities.len(), ws.doc.as_ref().unwrap().map.decor.len());
    let (entities, decor) = count(&ws);

    // A prop that does something is an object; one that only stands there is scenery.
    assert!(ws.prop_acts("chest") && !ws.prop_acts("small_rock"));
    let rock = ws.place_scenery("small_rock", vec2(22.5 * ts, 52.5 * ts), None, false, 0).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws), (entities, decor + 1));
    // Scenery becomes an object on the same spot and back; a named object can't.
    let uid = ws.make_interactive(rock).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws), (entities + 1, decor));
    let e = ws.doc.as_ref().unwrap().map.entity(uid).unwrap().clone();
    assert_eq!((e.def.as_str(), e.x as i32, e.y as i32), ("small_rock", rock.x, rock.y));
    let mut named = ws.entity_value(uid).unwrap();
    named["name"] = "marker".into();
    ws.set_entity_value(uid, named.clone()).unwrap();
    assert!(ws.make_scenery(uid).unwrap_err().contains("name"));
    named["name"] = "".into();
    ws.set_entity_value(uid, named).unwrap();
    ws.history_frame(None);
    let rock = ws.make_scenery(uid).unwrap();
    ws.history_frame(None);
    // Moved, scenery is told by where it is now.
    let moved = ws.move_objects(&[Selection::Scenery(rock)], 2, 0);
    ws.history_frame(None);
    let [Selection::Scenery(now)] = moved.as_slice() else { panic!("{moved:?}") };
    assert_eq!((now.x, now.y), (rock.x + 2 * ts as i32, rock.y));
    assert!(ws.doc.as_ref().unwrap().map.decor.contains(now) && !ws.doc.as_ref().unwrap().map.decor.contains(&rock));

    // The ground: a rectangle on tiles is 2 x 2 tiles of cells, one step named by its material.
    let brush = Brush { size: 16.0, square: false, snap: true };
    let value = ws.ground_value("cobblestone").unwrap();
    let cells = ws.ground_rect(brush, vec2(20.1 * ts, 50.2 * ts), vec2(21.9 * ts, 51.8 * ts), value);
    let per_tile = (rustpg_engine::ground::CELLS * rustpg_engine::ground::CELLS) as usize;
    let painted = ws.ground_commit(cells, value);
    ws.history_frame(None);
    assert!(painted > 0 && painted <= 4 * per_tile, "{painted}");
    assert_eq!(ws.ground_at(vec2(21.0 * ts, 51.0 * ts)).as_deref(), Some("cobblestone"));
    assert_eq!(ws.timeline.done.last().unwrap().label, "Paint Cobblestone");
    assert!(ws.ground_value("no_such_material").is_err());

    // A scatter stroke of several dabs is one step; a structure is one step.
    let snap = ws.snap_map().unwrap();
    let n = ws.scatter("forest", vec2(10.0 * ts, 54.0 * ts), 96.0, 7) + ws.scatter("forest", vec2(12.0 * ts, 54.0 * ts), 96.0, 8);
    assert!(n > 1);
    assert!(ws.commit_map(*snap, "Scatter Forest"));
    ws.history_frame(None);
    assert_eq!(count(&ws).1, decor + 1 + n);
    ws.place_structure("cottage_small", (30, 46)).unwrap();
    ws.history_frame(None);
    let labels: Vec<&str> = ws.timeline.done.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels.last().copied(), Some("Place Small cottage"));
    assert_eq!(labels[labels.len() - 2], "Scatter Forest");

    // Everything undone: as it was.
    while ws.undo().is_some() {}
    assert_eq!(count(&ws), (entities, decor));
    assert_eq!(ws.ground_at(vec2(21.0 * ts, 51.0 * ts)).as_deref(), Some("grass"));
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_world_is_surveyed_and_two_maps_are_linked() {
    use rustpg_editor_core::world::Way;
    use rustpg_engine::map::ZoneKind;
    let dir = example_copy("world");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    // The example: every map is reached from the village, every way leads somewhere.
    let world = ws.survey_world();
    assert_eq!(world.len(), ws.maps.len());
    let village = world.iter().find(|m| m.name == "village").unwrap();
    assert_eq!(village.distance, Some(0));
    assert!(village.links.iter().any(|l| l.way == Way::Portal && l.to_map == "house" && l.to.is_some()));
    // (The road out of the west gate: the travel screen's coast road to the harbour, which only it reaches.)
    assert!(village.links.iter().any(|l| l.way == Way::Travel && l.to_map == "harbour" && l.to_zone == "arrive" && l.to.is_some()), "{:?}", village.links.iter().filter(|l| l.way == Way::Travel).collect::<Vec<_>>());
    assert_eq!(village.picture.len(), (village.width * village.height * 4) as usize);
    let wrong: Vec<String> = world.iter().flat_map(|m| m.links.iter().filter(|l| !l.problem.is_empty()).map(move |l| format!("{}:{} {}", m.name, l.zone, l.problem))).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(world.iter().all(|m| m.reached && m.distance.is_some()), "{:?}", world.iter().filter(|m| !m.reached).map(|m| &m.name).collect::<Vec<_>>());

    // A transition drawn on each of two maps: unlinked they are a problem, linked they are a pair.
    let blank = ZoneKind::Transition { target_map: String::new(), target_zone: String::new() };
    ws.open_map("house");
    let a = ws.add_zone(blank.clone(), (3, 3, 2, 1)).unwrap();
    let a = ws.describe_object(rustpg_editor_core::workspace::Selection::Zone(a));
    ws.open_map("village");
    let b = ws.add_zone(blank, (22, 50, 2, 1)).unwrap();
    let b = ws.describe_object(rustpg_editor_core::workspace::Selection::Zone(b));
    ws.history_frame(None);
    let world = ws.survey_world();
    assert_eq!(world.iter().flat_map(|m| &m.links).filter(|l| l.problem.contains("nowhere")).count(), 2);
    assert!(ws.link_transitions(("house", &a), ("house", &a)).is_err(), "not a map with itself");
    ws.link_transitions(("house", &a), ("village", &b)).unwrap();
    ws.history_frame(None);
    assert_eq!(ws.doc.as_ref().unwrap().map.name, "village", "the map being worked on stays");
    let world = ws.survey_world();
    let pair: Vec<_> = world.iter().flat_map(|m| m.links.iter().map(move |l| (m.name.as_str(), l))).filter(|(_, l)| l.way == Way::Transition && (l.zone == a || l.zone == b)).collect();
    assert_eq!(pair.len(), 2);
    assert!(pair.iter().all(|(_, l)| l.problem.is_empty() && l.to.is_some()), "{pair:?}");
    assert_eq!(ws.timeline.done.iter().rev().take(2).map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Link house and village"; 2]);
    // A map nothing leads to is told.
    while ws.undo().is_some() {}
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn walls_rooms_houses_and_roofs_are_built_as_one_step_each() {
    use gfx::prelude::{vec2, Rect, Vec2};
    use rustpg_editor_core::build::{self, Put};
    use rustpg_engine::defs::RoofKind;
    let dir = example_copy("build");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let ts = ws.ts();
    let db = &ws.project.db;
    let pick = |keep: &dyn Fn(&rustpg_engine::defs::PropDef) -> bool| db.props.iter().find(|p| keep(p)).map(|p| p.id.clone()).unwrap();
    let thin = pick(&|p| build::is_wall(p) && build::thin(p));
    let thick = pick(&|p| build::is_wall(p) && !build::thin(p));
    let house = pick(&build::is_house);
    let door = pick(&|p| p.door);
    let window = pick(&build::hangs_on_wall);
    let props = db.props.len();
    let count = |ws: &Workspace| (ws.doc.as_ref().unwrap().map.entities.len(), ws.doc.as_ref().unwrap().map.decor.len(), ws.project.db.props.len());
    let (entities, decor, _) = count(&ws);
    let last = |ws: &Workspace| ws.timeline.done.last().unwrap().label.clone();

    // A thin wall round a corner: three pieces along the edge, two down; again adds nothing.
    assert_eq!(ws.build_walls(&thin, &[(4, 50), (7, 50), (7, 52)]).unwrap(), 5);
    ws.history_frame(None);
    assert!(last(&ws).starts_with("Build 5 pieces of "), "{}", last(&ws));
    assert_eq!(ws.build_walls(&thin, &[(4, 50), (7, 50)]).unwrap(), 0);
    ws.history_frame(None);
    assert_eq!(count(&ws), (entities, decor + 5, props));
    assert!(ws.build_walls("small_rock", &[(1, 1), (2, 1)]).is_err());
    // A piece taken away where the pointer shows it: in the game's view, the middle of its top is
    // seen over the ground point up and to the left of it (`build::LIFT` per pixel of height).
    let seen = |ws: &Workspace, d: &rustpg_engine::decor::Decor| {
        let (p, r) = ws.build_footprint(d).unwrap();
        r.center() - Vec2::splat(build::pick_height(&p)) * build::LIFT
    };
    let piece = *ws.doc.as_ref().unwrap().map.decor.last().unwrap();
    ws.take_wall(seen(&ws, &piece)).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws).1, decor + 4);

    // A room of thick walls on all four sides, with a floor: the walls stand around its 4 x 3
    // tiles (a ring of 18 tiles less the doorway in the south). On a site where nothing stands.
    let (ox, oy) = {
        let map = &ws.doc.as_ref().unwrap().map;
        let free = |x: i32, y: i32| {
            let site = Rect::new((x - 2) as f32 * ts, (y - 2) as f32 * ts, 8.0 * ts, 7.0 * ts);
            !map.decor.iter().any(|d| site.contains(vec2(d.x as f32, d.y as f32))) && !map.entities.iter().any(|e| site.contains(vec2(e.x, e.y)))
        };
        (4..map.width as i32 - 8).flat_map(|x| (4..map.height as i32 - 8).map(move |y| (x, y))).find(|&(x, y)| free(x, y)).expect("a free site in the village")
    };
    let at = |x: f32, y: f32| vec2((ox as f32 + x) * ts, (oy as f32 + y) * ts);
    let ground = ws.ground_at(at(1.5, 1.5));
    let room = build::drag_rect(at(0.2, 0.3), at(3.7, 2.5), ts);
    assert_eq!(room, Rect::new(ox as f32 * ts, oy as f32 * ts, 4.0 * ts, 3.0 * ts));
    let before = count(&ws).1;
    assert!(ws.build_room(room, &thick, "cobblestone", true, None).unwrap().contains("17 wall pieces"));
    ws.history_frame(None);
    assert_eq!(last(&ws), "Build a room of 4 x 3 tiles");
    assert_eq!(count(&ws).1, before + 17);
    assert_eq!(ws.ground_at(at(1.5, 1.5)).as_deref(), Some("cobblestone"));
    assert_eq!(ws.ground_at(at(3.5, 2.5)).as_deref(), Some("cobblestone"));
    // Through its doorway the ground isn't closed in; the doorway walled up, its inside is
    // found from a click in it, with the tiles its walls stand on.
    assert!(ws.roof_fill(at(1.5, 1.5)).is_err());
    assert_eq!(ws.build_walls(&thick, &[(ox + 2, oy + 3)]).unwrap(), 1);
    ws.history_frame(None);
    let inside = ws.roof_fill(at(1.5, 1.5));
    assert_eq!(inside.as_ref().map(|c| c.len()), Ok(12 + 14), "{inside:?}");
    assert!(ws.roof_fill(at(-3.5, -3.5)).is_err());
    // A window put on its walls: on the piece's south face, in its middle (its feet on the piece's
    // foot), the piece kept; a right-click takes it off again. Each one step. Then a door put into
    // the wall: the door is an object.
    let wall_piece = *ws.doc.as_ref().unwrap().map.decor.iter().rev().find(|d| ws.build_footprint(d).is_some_and(|(p, _)| p.id == thick)).unwrap();
    let pieces = count(&ws).1;
    ws.put_opening(seen(&ws, &wall_piece), Put::Window, &window).unwrap();
    ws.history_frame(None);
    let hung = *ws.doc.as_ref().unwrap().map.decor.last().unwrap();
    assert_eq!((ws.doc.as_ref().unwrap().map.decor_defs[hung.def as usize].as_str(), hung.x, hung.y, hung.turn()), (window.as_str(), wall_piece.x, wall_piece.y, 0));
    assert_eq!(count(&ws).1, pieces + 1);
    assert!(last(&ws).starts_with("Put ") && last(&ws).contains(" on "), "{}", last(&ws));
    assert!(ws.put_opening(seen(&ws, &wall_piece), Put::Window, &window).is_err(), "one window to a place");
    ws.take_opening(seen(&ws, &wall_piece), &thick).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws).1, pieces);
    assert!(last(&ws).starts_with("Take ") && last(&ws).ends_with(" off the wall"), "{}", last(&ws));
    ws.put_opening(seen(&ws, &wall_piece), Put::Door, &door).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws).0, entities + 1);
    // The door taken away again: the wall comes back. (A door is a box of a tile, as high as its
    // block, standing on its feet.)
    let door_at = {
        let e = ws.doc.as_ref().unwrap().map.entities.last().unwrap();
        let high = ws.project.db.prop(&e.def).unwrap().block.max(ts);
        vec2(e.x, e.y - ts / 2.0) - Vec2::splat(high) * build::LIFT
    };
    ws.take_opening(door_at, &thick).unwrap();
    ws.history_frame(None);
    assert_eq!(count(&ws).0, entities);

    // A house is a new prop of that size and a thing on the map: one action, undone as one.
    let (_, decor_now, props_now) = count(&ws);
    let done = ws.timeline.done.len();
    let msg = ws.build_house(Rect::new(20.0 * ts, 50.0 * ts, 5.0 * ts, 4.0 * ts), &house, 2).unwrap();
    ws.history_frame(None);
    assert!(msg.contains("_built_1"), "{msg}");
    assert_eq!(count(&ws), (entities, decor_now + 1, props_now + 1));
    assert_eq!(ws.timeline.done.len(), done + 2);
    let built = ws.project.db.props.last().unwrap().clone();
    assert_eq!(built.hitbox, [5.0 * ts, 4.0 * ts]);
    assert!(built.name.contains("5x4, 2 storeys"), "{}", built.name);
    assert!(built.building.as_ref().unwrap().openings.iter().any(|o| o.sill <= 0.0));
    ws.undo().unwrap();
    assert_eq!(count(&ws), (entities, decor_now, props_now));
    ws.redo().unwrap();
    assert_eq!(count(&ws), (entities, decor_now + 1, props_now + 1));
    // A second one against its east wall is its wing: each knows the other.
    ws.build_house(Rect::new(25.0 * ts, 51.0 * ts, 3.0 * ts, 3.0 * ts), &house, 1).unwrap();
    ws.history_frame(None);
    let wing = ws.project.db.props.last().unwrap().clone();
    let joins = &wing.building.as_ref().unwrap().joins;
    assert_eq!(joins.len(), 1);
    assert_eq!(ws.project.db.prop(&joins[0].prop).unwrap().building.as_ref().unwrap().joins[0].prop, wing.id);
    // A door clicked into the first house: the middle of its top is the roof; low on its south
    // wall, a door where the pointer meets the wall (in the middle: the front door's place).
    let (house_box, house_high) = (Rect::new(20.0 * ts, 50.0 * ts, 5.0 * ts, 4.0 * ts), build::pick_height(&built));
    assert!(ws.put_opening(house_box.center() - Vec2::splat(house_high) * build::LIFT, Put::Door, "").unwrap_err().contains("roof"));
    let south = vec2(house_box.center().x, house_box.bottom()) - Vec2::splat(10.0) * build::LIFT;
    assert!(ws.put_opening(south, Put::Door, "").unwrap().contains("Put a door into"));
    ws.history_frame(None);
    let front = ws.project.db.prop(&built.id).unwrap().building.clone().unwrap().openings;
    assert!(front.iter().any(|o| o.side == rustpg_engine::defs::WallSide::South && o.sill <= 0.0 && (o.at - 2.5 * ts).abs() < 1.0), "{front:?}");

    // A roof over an L of tiles: two parts, joined; over the room: as high as its walls.
    let l: std::collections::BTreeSet<(i32, i32)> = build::tiles_in(Rect::new(30.0 * ts, 50.0 * ts, 6.0 * ts, 3.0 * ts), ts).into_iter().chain(build::tiles_in(Rect::new(33.0 * ts, 53.0 * ts, 3.0 * ts, 3.0 * ts), ts)).collect();
    let msg = ws.build_roof(&l, &house, RoofKind::Hip, "").unwrap();
    ws.history_frame(None);
    assert!(msg.contains("27 tiles (2 parts)"), "{msg}");
    let roofs: Vec<_> = ws.project.db.props.iter().filter(|p| p.id.contains("_roof_")).collect();
    assert_eq!(roofs.len(), 2);
    assert!(roofs.iter().all(|p| !p.solid && p.building.as_ref().is_some_and(|b| !b.walls && b.joins.len() == 1 && b.roof == RoofKind::Hip)));
    let msg = ws.build_roof(&inside.unwrap(), &house, RoofKind::Gable, "").unwrap();
    ws.history_frame(None);
    let wall_height = ws.project.db.prop(&thick).unwrap().block;
    assert!(msg.ends_with(&format!("at {wall_height} px")), "{msg}");

    // Everything undone: the map and the definitions as they were.
    while ws.undo().is_some() {}
    assert_eq!(count(&ws), (entities, decor, props));
    assert_eq!(ws.ground_at(at(1.5, 1.5)), ground);
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn things_are_copied_to_another_map_replaced_and_put_in_a_row() {
    use rustpg_editor_core::workspace::Selection;
    let dir = example_copy("clip");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let ts = ws.ts();
    // The elder, a zone and a piece of scenery of the village, copied.
    let map = &ws.doc.as_ref().unwrap().map;
    let elder = map.entities.iter().find(|e| e.name == "elder").unwrap().clone();
    let zone = map.zones[0].clone();
    let piece = map.decor[0];
    let prop = map.decor_defs[piece.def as usize].clone();
    let what = [Selection::Entity(elder.uid), Selection::Zone(zone.uid), Selection::Scenery(piece)];
    let clip = ws.copy_objects(&what).unwrap();
    assert_eq!((clip.len(), clip.from.as_str()), (3, "village"));
    assert!(ws.copy_objects(&[Selection::Entity(999_999)]).is_none());

    // Pasted on the same map: new numbers, free names, each as far from the others as before.
    let made = ws.paste_objects(&clip, (40, 30));
    ws.history_frame(None);
    assert_eq!(made.len(), 3);
    assert_eq!(ws.timeline.done.last().unwrap().label, "Paste 3 things");
    let map = &ws.doc.as_ref().unwrap().map;
    let [Selection::Entity(e2), Selection::Zone(z2), Selection::Scenery(d2)] = made.as_slice() else { panic!("{made:?}") };
    let (e2, z2) = (map.entity(*e2).unwrap(), map.zones.iter().find(|z| z.uid == *z2).unwrap());
    assert!(e2.uid != elder.uid && e2.name != "elder" && e2.name.starts_with("elder") && e2.def == elder.def);
    assert!(z2.name != zone.name && z2.name.starts_with(&zone.name));
    assert_eq!(((e2.x - elder.x) / ts, (e2.y - elder.y) / ts), ((d2.x - piece.x) as f32 / ts, (d2.y - piece.y) as f32 / ts));
    assert_eq!(map.decor_defs[d2.def as usize], prop);

    // On another map: the scenery's prop is known there by its own number; what would stand
    // outside the map is left out.
    let one = ws.copy_objects(&[Selection::Scenery(piece), Selection::Entity(elder.uid)]).unwrap();
    let alone = ws.copy_objects(&[Selection::Scenery(piece)]).unwrap();
    ws.open_map("house");
    let decor = ws.doc.as_ref().unwrap().map.decor.len();
    let made = ws.paste_objects(&alone, (2, 2));
    ws.history_frame(None);
    let map = &ws.doc.as_ref().unwrap().map;
    let [Selection::Scenery(d)] = made.as_slice() else { panic!("{made:?}") };
    assert_eq!((map.decor.len(), map.decor_defs[d.def as usize].as_str()), (decor + 1, prop.as_str()));
    assert_eq!(ws.timeline.done.last().unwrap().at.describe(), "map house");
    assert!(ws.paste_objects(&one, (5000, 5000)).is_empty());
    // Replaced: the pasted elder becomes a guard where he stands, by his name still.
    ws.open_map("village");
    let Selection::Entity(copy) = ws.doc.as_ref().unwrap().map.entities.iter().rev().find(|e| e.name.starts_with("elder") && e.name != "elder").map(|e| Selection::Entity(e.uid)).unwrap() else { unreachable!() };
    let before = ws.doc.as_ref().unwrap().map.entity(copy).unwrap().clone();
    ws.replace_objects(&[Selection::Entity(copy)], RefKind::Character, "guard").unwrap();
    ws.history_frame(None);
    let after = ws.doc.as_ref().unwrap().map.entity(copy).unwrap();
    assert_eq!((after.def.as_str(), after.name.as_str(), after.x, after.y), ("guard", before.name.as_str(), before.x, before.y));
    assert_eq!(ws.timeline.done.last().unwrap().label, "Replace with Town Guard");
    assert!(ws.replace_objects(&[Selection::Entity(copy)], RefKind::Prop, "chest").is_err());
    assert!(ws.replace_objects(&[Selection::Entity(copy)], RefKind::Character, "no_such_one").is_err());
    // Scenery replaced by another prop is told by what it is now.
    let now = ws.replace_objects(&[Selection::Scenery(piece)], RefKind::Prop, "small_rock").unwrap();
    ws.history_frame(None);
    let [Selection::Scenery(rock)] = now.as_slice() else { panic!("{now:?}") };
    assert_eq!(ws.doc.as_ref().unwrap().map.decor_defs[rock.def as usize], "small_rock");
    assert_eq!((rock.x, rock.y), (piece.x, piece.y));

    // In a row with the first: the same distance from the north edge.
    let now = ws.align_objects(&[Selection::Entity(elder.uid), Selection::Entity(copy), Selection::Scenery(*rock)], true);
    ws.history_frame(None);
    let map = &ws.doc.as_ref().unwrap().map;
    assert_eq!(map.entity(copy).unwrap().y, elder.y);
    let [.., Selection::Scenery(rock)] = now.as_slice() else { panic!("{now:?}") };
    assert_eq!(rock.y, elder.y as i32);
    assert_eq!(ws.timeline.done.last().unwrap().label, "Put in a row");

    while ws.undo().is_some() {}
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_characters_route_and_day_are_changed_on_the_map() {
    use rustpg_editor_core::mapedit::Spot;
    let dir = example_copy("route");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let elder = ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "elder").unwrap().clone();
    assert!(elder.patrol.is_none() && !elder.schedule.is_empty());
    let stops = elder.schedule.iter().filter(|s| s.map.is_empty() || s.map == "village").count();
    assert_eq!(ws.spots_of(elder.uid).len(), stops);

    // Three clicks are three waypoints, each a step; the same tile twice in a row is refused.
    assert_eq!(ws.add_waypoint(elder.uid, (30, 30)), Ok(1));
    ws.history_frame(None);
    assert_eq!(ws.add_waypoint(elder.uid, (33, 30)), Ok(2));
    ws.history_frame(None);
    assert!(ws.add_waypoint(elder.uid, (33, 30)).is_err());
    assert!(ws.add_waypoint(elder.uid, (-1, 30)).is_err());
    assert_eq!(ws.add_waypoint(elder.uid, (33, 33)), Ok(3));
    ws.history_frame(None);
    assert_eq!(ws.timeline.done.last().unwrap().label, "Add a waypoint for elder");
    assert_eq!(ws.spots_of(elder.uid).len(), stops + 3);
    // A waypoint dragged: many moves, one step; a stop of his day likewise.
    let snap = ws.snap_map().unwrap();
    ws.set_spot(elder.uid, Spot::Waypoint(1), (34, 30));
    ws.set_spot(elder.uid, Spot::Waypoint(1), (35, 30));
    let label = ws.spot_label(elder.uid, Spot::Waypoint(1));
    assert!(ws.commit_map(*snap, &label));
    ws.history_frame(None);
    assert_eq!(label, "Move waypoint 2 of elder");
    let snap = ws.snap_map().unwrap();
    ws.set_spot(elder.uid, Spot::Stop(0), (20, 20));
    let label = ws.spot_label(elder.uid, Spot::Stop(0));
    assert!(label.starts_with("Move elder's ") && label.ends_with(" stop"), "{label}");
    assert!(ws.commit_map(*snap, &label));
    ws.history_frame(None);
    let now = ws.doc.as_ref().unwrap().map.entity(elder.uid).unwrap().clone();
    assert_eq!(now.patrol.as_ref().unwrap().points, [(30, 30), (35, 30), (33, 33)]);
    assert_eq!((now.schedule[0].x, now.schedule[0].y), (20, 20));
    // The last waypoint taken away, three times: the route goes with the last of them.
    assert!(ws.remove_waypoint(elder.uid) && ws.remove_waypoint(elder.uid) && ws.remove_waypoint(elder.uid));
    assert!(ws.doc.as_ref().unwrap().map.entity(elder.uid).unwrap().patrol.is_none());
    assert!(!ws.remove_waypoint(elder.uid));
    // A prop walks no route.
    let prop = ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.kind == rustpg_engine::entity::EntityKind::Prop).unwrap().uid;
    assert!(ws.add_waypoint(prop, (30, 30)).is_err());

    while ws.undo().is_some() {}
    assert_eq!(*ws.doc.as_ref().unwrap().map.entity(elder.uid).unwrap(), elder);
    assert!(!ws.is_dirty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn schedule_stops_are_added_on_the_map_one_step_each() {
    use rustpg_engine::entity::EntityKind;
    let dir = example_copy("stops");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.open_map("village");
    let tomas = ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.name == "tomas").unwrap().clone();
    let before = tomas.schedule.clone();
    let latest = before.iter().map(|s| s.hour).fold(f32::NAN, f32::max);
    // A click on a tile: a stop there, an hour after his latest one; one step named by it.
    let first = if before.is_empty() { 8.0 } else { (latest.floor() + 1.0) % 24.0 };
    let said = ws.add_stop(tomas.uid, (30, 30), None).unwrap();
    ws.history_frame(None);
    let time = format!("{:02}:00", first as u32);
    assert_eq!(said, format!("tomas: a stop at {time}"));
    assert_eq!(ws.timeline.done.last().unwrap().label, said);
    let now = ws.doc.as_ref().unwrap().map.entity(tomas.uid).unwrap().schedule.clone();
    assert_eq!((now.len(), now.last().map(|s| (s.x, s.y, s.hour, s.prop.is_empty()))), (before.len() + 1, Some((30, 30, first, true))));
    // A click on a chair: the stop goes to the chair, which gets a name to be found by.
    let ts = ws.ts();
    let chair = ws.place_entity(EntityKind::Prop, "chair", gfx::math::vec2(40.5 * ts, 41.0 * ts)).unwrap();
    ws.history_frame(None);
    let said = ws.add_stop(tomas.uid, (0, 0), Some(chair)).unwrap();
    ws.history_frame(None);
    let map = &ws.doc.as_ref().unwrap().map;
    let named = map.entity(chair).unwrap().name.clone();
    assert!(named.starts_with("chair"), "{named}");
    let stop = map.entity(tomas.uid).unwrap().schedule.last().unwrap().clone();
    assert_eq!((stop.prop.as_str(), stop.x, stop.y, stop.hour), (named.as_str(), 40, 40, (first + 1.0) % 24.0));
    assert!(said.ends_with(&format!("{:02}:00", ((first + 1.0) % 24.0) as u32)), "{said}");
    // Refused: outside the map, a prop without a spot, a stop for a prop.
    assert!(ws.add_stop(tomas.uid, (-1, 3), None).is_err());
    let barrel = ws.doc.as_ref().unwrap().map.entities.iter().find(|e| e.kind == EntityKind::Prop && ws.project.db.prop(&e.def).is_some_and(|d| d.use_spot.is_none())).unwrap().uid;
    assert!(ws.add_stop(tomas.uid, (3, 3), Some(barrel)).unwrap_err().contains("no spot"));
    assert!(ws.add_stop(chair, (3, 3), None).is_err());
    // The right button: the last one taken away, a step of its own.
    assert!(ws.remove_stop(tomas.uid));
    ws.history_frame(None);
    assert!(ws.timeline.done.last().unwrap().label.contains("taken away"));
    assert_eq!(ws.doc.as_ref().unwrap().map.entity(tomas.uid).unwrap().schedule.len(), before.len() + 1);
    while ws.undo().is_some() {}
    assert_eq!(ws.doc.as_ref().unwrap().map.entity(tomas.uid).unwrap().schedule, before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_maps_card_place_is_noted_with_the_creators_order() {
    let dir = example_copy("cards");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    let done = ws.timeline.done.len();
    ws.set_card_place("village", Some([120.0, 80.0]));
    ws.history_frame(None);
    // Written at once, read again, and no step of the history.
    assert_eq!(ws.timeline.done.len(), done);
    let again = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert_eq!(again.meta.of(RefKind::Map, "village").and_then(|m| m.card), Some([120.0, 80.0]));
    ws.set_card_place("village", None);
    assert!(Workspace::new(dir.clone(), Gpu::No).unwrap().meta.of(RefKind::Map, "village").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn flags_and_variables_are_surveyed_and_renamed_everywhere() {
    use rustpg_editor_core::names::{How, NameKind};
    let dir = example_copy("names");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.refresh_refs();
    ws.history_frame(None);
    let started = std::time::Instant::now();
    let all = ws.survey_names();
    println!("surveyed {} names in {:?}", all.len(), started.elapsed());
    let get = |all: &[rustpg_editor_core::names::Named], kind: NameKind, name: &str| all.iter().find(|n| n.kind == kind && n.name == name).cloned();
    // The example's shrine: its flag is set and read, in scripts and beyond them.
    let shrine = get(&all, NameKind::Flag, "shrine_lit").expect("the example has the flag shrine_lit");
    assert!(shrine.count(How::Set) > 0 && shrine.count(How::Read) > 0, "{shrine:?}");
    assert!(shrine.warning().is_none());
    assert!(shrine.uses.iter().any(|u| u.place.starts_with("main.rhai:")), "{:?}", shrine.uses);
    let talks = get(&all, NameKind::Variable, "mira_talks").expect("the example has the variable mira_talks");
    assert!(talks.count(How::Set) > 0 && talks.count(How::Read) > 0);
    // Every flag the pickers offer is in the survey.
    for f in &ws.refs.all_flags {
        assert!(get(&all, NameKind::Flag, f).is_some(), "the flag {f} of the triggers isn't surveyed");
    }
    let script = |dir: &Path| std::fs::read_to_string(dir.join("scripts/main.rhai")).unwrap();
    let before = script(&dir);
    let uses = shrine.uses.len();

    // Renamed: every place follows, the old name is nowhere, one step.
    assert!(ws.rename_name(NameKind::Flag, "shrine_lit", "mira_talks_flag two").is_err());
    assert!(ws.rename_name(NameKind::Flag, "no_such_flag", "x").is_err());
    let other = all.iter().find(|n| n.kind == NameKind::Flag && n.name != "shrine_lit").unwrap().name.clone();
    assert!(ws.rename_name(NameKind::Flag, "shrine_lit", &other).unwrap_err().contains("already"));
    let msg = ws.rename_name(NameKind::Flag, "shrine_lit", "shrine_awake").unwrap();
    ws.history_frame(None);
    assert!(msg.contains(&format!("in {uses} places")), "{msg} (surveyed {uses})");
    assert_eq!(ws.timeline.done.last().unwrap().label, "Rename the flag shrine_lit");
    let now = ws.survey_names();
    assert!(get(&now, NameKind::Flag, "shrine_lit").is_none());
    assert_eq!(get(&now, NameKind::Flag, "shrine_awake").unwrap().uses.len(), uses);
    // (The event of the same name the script raises is no flag: it keeps its name.)
    assert!(script(&dir).contains("set_flag(\"shrine_awake\", true)") && !script(&dir).contains("flag(\"shrine_lit\")") && script(&dir).contains("emit(\"shrine_lit\")"));
    // A fresh look at the project from its files agrees (the rename was written).
    let again = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert_eq!(get(&again.survey_names(), NameKind::Flag, "shrine_awake").unwrap().uses.len(), uses);

    // A note about it, kept with the project, follows a rename.
    assert!(ws.set_name_note(NameKind::Flag, "shrine_awake", "Set when the shrine is touched at night."));
    ws.history_frame(None);
    ws.rename_name(NameKind::Flag, "shrine_awake", "shrine_woken").unwrap();
    ws.history_frame(None);
    assert_eq!(ws.name_note(NameKind::Flag, "shrine_woken"), "Set when the shrine is touched at night.");

    // Undone: the old name everywhere again, the script as it was.
    while ws.undo().is_some() {}
    let back = ws.survey_names();
    assert_eq!(get(&back, NameKind::Flag, "shrine_lit").unwrap().uses.len(), uses);
    assert!(get(&back, NameKind::Flag, "shrine_woken").is_none());
    assert_eq!(script(&dir), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_preflight_says_what_stands_in_the_way_of_an_export() {
    use rustpg_editor_core::export::{game_binary, ExportOpts};
    use rustpg_engine::release::Platform;
    let dir = example_copy("export");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    let out = dir.join("out");
    let out_s = out.display().to_string();
    let host = Platform::host();
    let mut opts = ws.default_export_opts();
    assert!(opts.zip && opts.pack && opts.platforms() == [host]);
    assert!(opts.app_id.starts_with("org.rustpg."), "{}", opts.app_id);
    assert!(ws.default_export_dir().ends_with("releases"));

    // Nothing ticked, no name: said, and nothing would be written.
    let none = ExportOpts { linux: false, windows: false, macos: false, ..opts.clone() };
    let p = ws.export_preflight("", &out_s, &none);
    assert!(p.stops.iter().any(|s| s.contains("needs a name")) && p.stops.iter().any(|s| s.contains("at least one platform")), "{:?}", p.stops);
    assert!(p.writes.is_empty());
    // The project wasn't checked yet: a note, not a stop.
    assert!(p.notes.iter().any(|n| n.contains("wasn't checked yet")), "{:?}", p.notes);

    // This computer's platform: where the game and its saves go; the runner is there or it is
    // said how to get it (a test's own program has none beside it).
    let p = ws.export_preflight("Emberbrook", &out_s, &opts);
    assert_eq!(p.writes.len(), 1);
    assert!(p.writes[0].contains("emberbrook") && p.writes[0].contains("saves go to"), "{:?}", p.writes);
    match game_binary(host) {
        Some(_) => assert!(p.stops.is_empty(), "{:?}", p.stops),
        None => {
            assert!(p.stops.iter().any(|s| s.contains("was not found beside the editor")), "{:?}", p.stops);
            assert!(ws.export_game("Emberbrook", &out_s, &opts).unwrap_err().contains("was not found"));
            assert!(!out.exists(), "nothing is written when the export can't be made");
        }
    }
    // A Flatpak with a bad app id is stopped before anything is built.
    opts.flatpak = true;
    opts.app_id = "not an id".into();
    assert!(ws.export_preflight("Emberbrook", &out_s, &opts).stops.iter().any(|s| s.starts_with("The Flatpak app id")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_kind_keeps_a_changed_field_through_saving_and_nothing_else_changes() {
    use rustpg_editor_core::schema::{self, Shape};
    use serde_json::Value;
    let dir = example_copy("roundtrip");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    // One definition of every kind: the example's first, else a new one.
    let mut picked = Vec::new();
    for kind in RefKind::DEFS {
        let Some(node) = schema::of_kind(kind) else { continue };
        let id = match ws.project.db.ids_of(kind).first() {
            Some(id) => id.clone(),
            None => {
                ws.new_def(kind, "probe").unwrap_or_else(|e| panic!("{kind:?}: {e}"));
                "probe".to_string()
            }
        };
        picked.push((kind, id, node));
    }
    ws.history_frame(None);
    ws.save_all();
    let all = |ws: &Workspace| -> std::collections::BTreeMap<(String, String), Value> {
        RefKind::DEFS.iter().flat_map(|k| ws.project.db.ids_of(*k).into_iter().map(move |id| (*k, id))).map(|(k, id)| ((k.name().to_string(), id.clone()), ws.def_value(k, &id).unwrap())).collect()
    };
    let mut expected = all(&ws);
    // In each, a field the schema says is a plain number, switch or text (numbers first, in
    // the order of the form's sections), changed as a form changes it.
    for (kind, id, node) in &picked {
        let Shape::Struct(fields) = node.shape() else { panic!("{kind:?} has fields") };
        let order: Vec<&str> = schema::sections(node.ty).iter().flat_map(|(_, list)| list.split_whitespace()).map(|k| k.trim_start_matches('~')).collect();
        let plain = |f: &&schema::Field| f.key != "id" && f.reference().is_empty() && schema::names(&f.site(), f.key).is_none() && schema::file_field(&f.site()).is_none();
        let mut candidates: Vec<&schema::Field> = fields.iter().filter(plain).filter(|f| matches!(f.node.shape(), Shape::Int { .. } | Shape::Float | Shape::Bool | Shape::Text)).collect();
        candidates.sort_by_key(|f| (!matches!(f.node.shape(), Shape::Int { .. } | Shape::Float | Shape::Bool), order.iter().position(|k| *k == f.key).unwrap_or(usize::MAX)));
        let field = candidates.first().unwrap_or_else(|| panic!("{kind:?} has no plain field"));
        let mut value = ws.def_value(*kind, id).unwrap();
        let now = value.get(field.key).cloned().unwrap_or_else(|| field.blank());
        let new = match field.node.shape() {
            Shape::Int { max, .. } => {
                let n = now.as_i64().unwrap_or(0);
                Value::from(if max.is_some_and(|m| n + 1 > m) { n - 1 } else { n + 1 })
            }
            Shape::Float => Value::from(now.as_f64().unwrap_or(0.0) + 0.5),
            Shape::Bool => Value::Bool(!now.as_bool().unwrap_or(false)),
            _ => Value::String(format!("{} (changed)", now.as_str().unwrap_or(""))),
        };
        value[field.key] = new.clone();
        ws.set_def_value(*kind, id, value).unwrap_or_else(|e| panic!("{kind:?} {id} {}: {e}", field.key));
        let taken = ws.def_value(*kind, id).unwrap();
        // (A number the engine keeps as f32 comes back as near as that holds it.)
        let same = match (taken.get(field.key).and_then(Value::as_f64), new.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-4,
            _ => taken.get(field.key) == Some(&new),
        };
        assert!(same, "{kind:?} {id}: {} is taken as it was given ({:?} for {new})", field.key, taken.get(field.key));
        expected.insert((kind.name().to_string(), id.clone()), taken);
    }
    ws.history_frame(None);
    ws.save_all();
    assert!(!ws.is_dirty());
    // Read again from the files: every definition as expected, the changed field and nothing else.
    let again = Workspace::new(dir.clone(), Gpu::No).unwrap();
    let read = all(&again);
    assert_eq!(read.len(), expected.len(), "as many definitions as before");
    for (key, value) in &expected {
        assert_eq!(read.get(key), Some(value), "{key:?} read back differs");
    }
    assert!(picked.len() >= 20, "{} kinds", picked.len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 0.35's files as a project of their own: the engine's fixtures (the example's `project.ron`,
/// `defs/` and village at tag v0.35.0-alpha.1, `crates/engine/tests/fixtures/`) in a folder, opened
/// by the editor with nothing left out, the village open, the project checked (it finds only what
/// the fixtures lack and only the tag has: the other maps, the scripts, the plugins' folders, the
/// German texts, a font's licence file; pictures, models and sounds the check doesn't look for),
/// saved whole and read again as it was written.
#[test]
fn the_0_35_fixtures_open_as_a_project_are_checked_saved_and_read_again() {
    use serde_json::Value;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures");
    let dir = std::env::temp_dir().join(format!("rustpg-core-{}-fixtures-0.35", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("defs")).unwrap();
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    std::fs::copy(fixtures.join("project-0.35.0/project.ron"), dir.join("project.ron")).unwrap();
    for e in std::fs::read_dir(fixtures.join("project-0.35.0/defs")).unwrap().flatten() {
        std::fs::copy(e.path(), dir.join("defs").join(e.file_name())).unwrap();
    }
    std::fs::copy(fixtures.join("maps/village-0.35.0.map"), dir.join("maps/village.map")).unwrap();

    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert!(ws.notices.is_empty(), "nothing of 0.35's files is left out: {:?}", ws.notices);
    assert_eq!(ws.project.config.start_map, "village");
    ws.open_map("village");
    let (entities, zones, decor) = {
        let map = &ws.doc.as_ref().expect("the village is open").map;
        (map.entities.len(), map.zones.len(), map.decor.len())
    };
    assert!(entities > 20 && zones > 5 && decor > 100, "{entities} things, {zones} zones, {decor} decorations");
    assert!(ws.notices.is_empty(), "nothing of the village is left out: {:?}", ws.notices);

    // The check runs over all of it. What it finds is what the fixtures don't carry (the files
    // the definitions name, the scripts, the maps the village leads to), never a definition or
    // a thing of the map it can't make sense of.
    ws.refresh_problems();
    let list = &ws.problems.list;
    for p in list {
        eprintln!("[0.35 check] {:?} {:?} {}: {}", p.severity, p.area, p.place, p.text);
    }
    assert!(ws.problems.built);
    // (The quests' worries too: their givers, talks, items and flags are on the maps and in the
    // scripts the fixtures don't have.)
    let missing = [
        "which doesn't exist",
        "isn't defined in scripts/",
        "but its folder (plugins/",
        "but has no lang/",
        "is missing",
        "nobody offers it",
        "neither a placed character's name",
        "and nothing there has that name",
        "but nothing sets it",
        "but no map has it",
        "no event or script starts it",
    ];
    let other: Vec<String> = list.iter().filter(|p| !missing.iter().any(|m| p.text.contains(m))).map(|p| format!("{}: {}", p.place, p.text)).collect();
    assert!(other.is_empty(), "only what the fixtures lack is found: {other:#?}");
    assert!(list.iter().any(|p| p.text.contains("the portal leads to map \"house\"")), "the village's ways out are checked");

    // Saved whole (every definitions file and the map written by this version), read again.
    let all = |ws: &Workspace| -> std::collections::BTreeMap<(String, String), Value> {
        RefKind::DEFS.iter().flat_map(|k| ws.project.db.ids_of(*k).into_iter().map(move |id| (*k, id))).map(|(k, id)| ((k.name().to_string(), id.clone()), ws.def_value(k, &id).unwrap())).collect()
    };
    let before = all(&ws);
    assert!(before.len() > 300, "{} definitions", before.len());
    let map_before = ws.doc.as_ref().map(|d| (d.map.width, d.map.height, d.map.entities.iter().map(|e| (e.uid, e.def.clone(), e.x, e.y)).collect::<Vec<_>>(), d.map.zones.len(), d.map.decor.len())).unwrap();
    ws.defs_dirty = true;
    ws.doc.as_mut().unwrap().mark_changed();
    ws.save_all();
    assert!(!ws.is_dirty(), "{}", ws.status.0);
    let again = Workspace::new(dir.clone(), Gpu::No).unwrap();
    assert!(again.notices.is_empty(), "what this version wrote reads back whole: {:?}", again.notices);
    let after = all(&again);
    assert_eq!(after.len(), before.len());
    for (key, value) in &before {
        assert_eq!(after.get(key), Some(value), "{key:?} read back differs");
    }
    let map_after = again.doc.as_ref().map(|d| (d.map.width, d.map.height, d.map.entities.iter().map(|e| (e.uid, e.def.clone(), e.x, e.y)).collect::<Vec<_>>(), d.map.zones.len(), d.map.decor.len())).unwrap();
    assert_eq!(map_after, map_before, "the village reads back as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 0.41's rooms (*Interiors*): on an interior a room dragged with walls on all four sides gets its
/// door in the south wall and windows on its outer far walls; a wall dragged across it with a door
/// makes two rooms joined by that door; a level added on a room's floor is a new map with a room
/// on the outline, joined by a stair and a portal each way. The interiors check names what is
/// wrong, and its fixes mend it.
#[test]
fn rooms_with_doors_windows_and_levels_are_built_on_an_interior() {
    use gfx::prelude::{vec2, Rect};
    use rustpg_editor_core::interiorcheck::{self, IssueKind};
    use rustpg_editor_core::problems::QuickFix;
    use rustpg_engine::map::{LightMode, ZoneKind};
    use rustpg_engine::rooms::Rooms;
    let dir = example_copy("rooms");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.history_frame(None);
    ws.create_map("cottage", 12, 10, Some("darkness")).unwrap();
    ws.doc.as_mut().unwrap().map.lighting.mode = LightMode::Indoors;
    let ts = ws.ts();
    let last = |ws: &Workspace| ws.timeline.done.last().unwrap().label.clone();
    // A room of 8 x 6 tiles (1..=8, 2..=7), the Door in its south wall, Windows on its far walls.
    let r = Rect::new(ts, 2.0 * ts, 8.0 * ts, 6.0 * ts);
    let said = ws.build_room_with(r, "plaster_panel_thin", "wood_floor", true, None, "room_door", "window_plain").unwrap();
    ws.history_frame(None);
    assert!(said.starts_with("Built a room of 8 x 6 tiles"), "{said}");
    let map = ws.doc.as_ref().unwrap().map.clone();
    let rooms = Rooms::of(&map, &ws.project.db);
    assert_eq!(rooms.count, 1, "closed: the door is part of its wall");
    let doors: Vec<_> = map.entities.iter().filter(|e| e.def == "room_door").collect();
    assert_eq!(doors.len(), 1);
    assert_eq!((doors[0].x, doors[0].y), (5.0 * ts + ts / 2.0, 8.0 * ts + 8.0), "in the middle of the south wall, where the doorway was");
    let windows = map.decor.iter().filter(|d| map.decor_defs[d.def as usize] == "window_plain").count();
    assert_eq!(windows, 3 + 2, "one in every three pieces of the north (8) and west (6) walls");
    // A wall across it with a door: two rooms, joined; the walls step's name says the door.
    assert_eq!(ws.build_walls_with_door("plaster_panel_thin", &[(5, 2), (5, 8)], "room_door").unwrap(), 6);
    ws.history_frame(None);
    assert!(last(&ws).ends_with("with a door"), "{}", last(&ws));
    let map = ws.doc.as_ref().unwrap().map.clone();
    let rooms = Rooms::of(&map, &ws.project.db);
    assert_eq!(rooms.count, 2);
    assert_ne!(rooms.tile(2, 4), rooms.tile(7, 4));
    let inner = map.entities.iter().find(|e| e.def == "room_door" && e.x < 5.0 * ts).expect("the inner wall's door");
    assert_eq!(inner.facing, rustpg_engine::entity::Facing::Left, "turned with its wall");
    // The check: the map is lit (windows), no room is cut off (the inner door joins them) but
    // nothing leads out yet, so no room is named; the south door leads nowhere.
    let maps = std::collections::BTreeMap::from([("cottage".to_string(), map.clone())]);
    let found = interiorcheck::check(&ws.project.db, &maps);
    let kinds: Vec<_> = found.iter().map(|i| i.kind.clone()).collect();
    assert!(matches!(kinds.as_slice(), [IssueKind::DoorToNowhere(_)]), "{found:?}");
    // A level up from the east room: a new map with the outline's room, a stair and portals.
    let said = ws.add_level((7, 6), true, "", "window_plain").unwrap();
    ws.history_frame(None);
    assert!(said.starts_with("Made the level cottage_upper"), "{said}");
    assert_eq!(ws.doc.as_ref().unwrap().map.name, "cottage", "the map stays open");
    assert!(ws.timeline.done.iter().rev().take(3).any(|s| s.label == "Add the level cottage_upper with a stair"), "{:?}", ws.timeline.done.iter().rev().take(2).map(|s| &s.label).collect::<Vec<_>>());
    let here = ws.doc.as_ref().unwrap().map.clone();
    assert!(here.entities.iter().any(|e| e.def == "stairs_up" && e.x == 7.5 * ts && e.y == 6.0 * ts));
    let portal = here.zones.iter().find(|z| z.name == "to_cottage_upper").unwrap();
    assert_eq!((portal.x, portal.y), (7, 6));
    assert!(matches!(&portal.kind, ZoneKind::Portal { target_map, target_spawn, .. } if target_map == "cottage_upper" && target_spawn == "from_cottage"));
    assert!(here.zones.iter().any(|z| z.name == "from_cottage_upper" && z.kind == ZoneKind::Spawn && (z.x, z.y) == (7, 7)));
    ws.save_map();
    let upper = rustpg_engine::map::io::load(&ws.project.map_path("cottage_upper")).unwrap();
    assert_eq!((upper.width, upper.height, upper.lighting.mode), (12, 10, LightMode::Indoors));
    let up_rooms = Rooms::of(&upper, &ws.project.db);
    assert_eq!(up_rooms.count, 1, "one room on the outline");
    assert_eq!((up_rooms.tile(1, 2), up_rooms.tile(8, 7)), (Some(1), Some(1)));
    assert!(upper.entities.iter().any(|e| e.def == "stairs_down" && e.x == 7.5 * ts && e.y == 6.0 * ts));
    assert!(upper.zones.iter().any(|z| z.name == "to_cottage" && (z.x, z.y) == (7, 5) && matches!(&z.kind, ZoneKind::Portal { target_map, target_spawn, .. } if target_map == "cottage" && target_spawn == "from_cottage_upper")));
    assert!(upper.zones.iter().any(|z| z.name == "from_cottage" && (z.x, z.y) == (7, 6)));
    // Refused: off the floor, and going up where the stair has no room to rise.
    assert!(ws.add_level((0, 0), true, "", "").unwrap_err().contains("floor of a room"));
    assert!(ws.add_level((7, 2), true, "", "").unwrap_err().contains("rises to the north"));

    // The Problems list: a window on the inner wall, taken away by its fix; a stair whose level has
    // no way back gets one.
    let door_inner = inner.clone();
    let doc = ws.doc.as_mut().unwrap();
    let slot = doc.map.decor_slot("window_plain");
    let wp = ws.project.db.prop("window_plain").unwrap().clone();
    let wall = rustpg_engine::rooms::footprint(ws.project.db.prop("plaster_panel_thin").unwrap(), rustpg_engine::entity::Facing::Left, vec2(door_inner.x, door_inner.y - ts));
    let (feet, turn) = rustpg_editor_core::build::mount_on(&wp, wall, true);
    let mut d = rustpg_engine::decor::Decor { def: slot, x: feet.x as i32, y: feet.y as i32, flip: false, state: 0, layer: Default::default() };
    d.set_turn(turn);
    doc.map.decor.push(d);
    let uid = doc.map.alloc_uid();
    doc.map.zones.push(rustpg_engine::map::Zone { uid, name: "down".into(), x: 2, y: 6, w: 1, h: 1, kind: ZoneKind::Portal { target_map: "cottage_upper".into(), target_spawn: "from_cottage".into(), by_door: false }, triggers: vec![], loot: None, shape: Default::default() });
    ws.save_map();
    // (The level's way back taken away: its portal leads elsewhere.)
    ws.open_map("cottage_upper");
    for z in ws.doc.as_mut().unwrap().map.zones.iter_mut() {
        if let ZoneKind::Portal { target_map, .. } = &mut z.kind {
            *target_map = "village".into();
        }
    }
    ws.save_map();
    ws.open_map("cottage");
    ws.refresh_problems();
    let ours: Vec<_> = ws.problems.list.iter().filter(|p| p.place.starts_with("map cottage")).cloned().collect();
    let window = ours.iter().find(|p| p.text.starts_with(interiorcheck::INNER_WINDOW)).unwrap_or_else(|| panic!("{ours:#?}"));
    let fixes = window.quick_fixes(&[]);
    assert!(matches!(fixes.as_slice(), [QuickFix::TakeWindow(m, _)] if m == "cottage"), "{fixes:?}");
    let said = ws.quick_fix(&fixes[0]).unwrap();
    assert!(said.starts_with("Took the window"), "{said}");
    assert!(!ws.problems.list.iter().any(|p| p.text.starts_with(interiorcheck::INNER_WINDOW)), "gone");
    let back = ws.problems.list.iter().find(|p| p.place.starts_with("map cottage:") && p.text.starts_with(interiorcheck::NO_WAY_BACK)).cloned().unwrap_or_else(|| panic!("{:#?}", ws.problems.list.iter().filter(|p| p.place.starts_with("map cottage")).collect::<Vec<_>>()));
    let fixes = back.quick_fixes(&[]);
    assert!(matches!(fixes.as_slice(), [QuickFix::WayBack(..)]), "{fixes:?}");
    let said = ws.quick_fix(&fixes[0]).unwrap();
    assert!(said.starts_with("cottage_upper leads back to cottage"), "{said}");
    assert!(!ws.problems.list.iter().any(|p| p.text.starts_with(interiorcheck::NO_WAY_BACK) && p.place.starts_with("map cottage")), "{:#?}", ws.problems.list.iter().filter(|p| p.place.starts_with("map cottage")).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Level* on any room of a divided house (0.41, *Interiors*): a room split by an inner wall with a
/// door, down its middle, across it, or with an inner wall that turns, takes a level on the floor of
/// each of its parts.
#[test]
fn a_level_goes_on_any_room_of_a_divided_house() {
    use gfx::prelude::Rect;
    use rustpg_engine::map::LightMode;
    use rustpg_engine::rooms::Rooms;
    let walls: [&[(i32, i32)]; 3] = [&[(5, 2), (5, 8)], &[(1, 5), (9, 5)], &[(5, 2), (5, 5), (9, 5)]];
    for (k, points) in walls.into_iter().enumerate() {
        let dir = example_copy(&format!("divided-{k}"));
        let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
        ws.history_frame(None);
        ws.create_map("cottage", 12, 10, Some("darkness")).unwrap();
        ws.doc.as_mut().unwrap().map.lighting.mode = LightMode::Indoors;
        let ts = ws.ts();
        ws.build_room_with(Rect::new(ts, 2.0 * ts, 8.0 * ts, 6.0 * ts), "plaster_panel_thin", "wood_floor", true, None, "room_door", "window_plain").unwrap();
        ws.history_frame(None);
        ws.build_walls_with_door("plaster_panel_thin", points, "room_door").unwrap();
        ws.history_frame(None);
        let rooms = Rooms::of(&ws.doc.as_ref().unwrap().map, &ws.project.db);
        assert_eq!(rooms.count, 2, "{points:?}: two rooms");
        // A stair down in each part (the floor of either room), one after the other.
        let parts = [(2, 6), (7, 3)];
        assert_ne!(rooms.tile(parts[0].0, parts[0].1), rooms.tile(parts[1].0, parts[1].1), "{points:?}: one tile in each room");
        for (n, at) in parts.into_iter().enumerate() {
            let said = ws.add_level(at, false, &format!("cellar_{n}"), "");
            assert!(said.as_ref().is_ok_and(|s| s.starts_with("Made the level")), "{points:?} at {at:?}: {said:?}");
            ws.history_frame(None);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
