//! What the editor's commands make, read back: those of the registry that only the sweep of `every_command.rs` ran until 0.46
//! (applied, saved, undone), each on an empty map of its own beside the example's maps and looked at in the map, the
//! definitions or what it answers. Their undo is the sweep's.

use std::path::{Path, PathBuf};

use gfx::math::vec2;
use rustpg_editor_core::build;
use rustpg_editor_core::mapedit::Spot;
use rustpg_editor_core::workspace::Selection;
use rustpg_editor_core::{Gpu, Workspace};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::{CollisionOverride, Map};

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

/// A scratch copy of the example with the map *field* (40 x 30 tiles of grass) open, its settings folder beside it.
struct Bench {
    ws: Workspace,
    dir: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        rustpg_editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Bench {
    fn new(name: &str) -> Bench {
        let dir = std::env::temp_dir().join(format!("rustpg-results-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        rustpg_editor_core::files::config_dir_here(Some(dir.join("cfg")));
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir.join("game"));
        let mut b = Bench { ws: Workspace::new(dir.join("game"), Gpu::No).unwrap(), dir };
        b.run("map.new field 40 30 grass");
        b.run("map.open field");
        b
    }

    /// A command that has to do its work: what it says.
    fn run(&mut self, line: &str) -> String {
        let said = self.ws.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        self.ws.history_frame(None);
        said
    }

    fn map(&self) -> &Map {
        &self.ws.doc.as_ref().unwrap().map
    }

    /// Places something named `name`: its number.
    fn put(&mut self, what: &str, x: i32, y: i32, name: &str) -> u32 {
        self.run(&format!("map.place {what} {x} {y}"));
        let Selection::Entity(uid) = self.ws.sel else { panic!("{what}: {:?}", self.ws.sel) };
        self.run(&format!("map.set e{uid} /name {name}"));
        uid
    }

    fn thing(&self, name: &str) -> &EntityInstance {
        self.map().entities.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("no {name}"))
    }

    /// The tile a point of the map lies on.
    fn tile(&self, x: f32, y: f32) -> (i32, i32) {
        rustpg_engine::grid::feet_tile(vec2(x, y), self.ws.ts())
    }

    fn tile_of(&self, name: &str) -> (i32, i32) {
        let e = self.thing(name);
        self.tile(e.x, e.y)
    }

    fn ground(&self, x: i32, y: i32) -> String {
        let ts = self.ws.ts();
        self.ws.ground_at(vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts)).unwrap_or_default()
    }

    /// The scenery of the map: prop and tile.
    fn scenery(&self) -> Vec<(String, (i32, i32))> {
        let m = self.map();
        m.decor.iter().map(|d| (m.decor_defs[d.def as usize].clone(), self.tile(d.x as f32, d.y as f32))).collect()
    }

    fn prop(&self, keep: impl Fn(&rustpg_engine::defs::PropDef) -> bool) -> String {
        self.ws.project.db.props.iter().find(|p| keep(p)).map(|p| p.id.clone()).expect("the example has such a prop")
    }
}

#[test]
fn the_ground_is_painted_filled_and_blocked_where_the_words_say() {
    let mut b = Bench::new("ground");
    b.run("map.paint dirt 5 5 2 square");
    assert_eq!([(4, 4), (6, 6), (8, 5), (5, 8)].map(|(x, y)| b.ground(x, y)), ["dirt", "dirt", "grass", "grass"]);
    b.run("map.paint erase 5 5 0.5 square");
    assert_eq!((b.ground(5, 5).as_str(), b.ground(6, 6).as_str()), ("", "dirt"));
    b.run("map.paint_line dirt 12 4 20 4 2");
    assert!((12..=20).all(|x| b.ground(x, 4) == "dirt") && b.ground(16, 6) == "grass" && b.ground(23, 4) == "grass");
    // Filled: the patch the tile lies in, the other one stays.
    b.run("map.fill water 16 4");
    assert_eq!((b.ground(12, 4).as_str(), b.ground(20, 4).as_str(), b.ground(6, 6).as_str(), b.ground(16, 6).as_str()), ("water", "water", "dirt", "grass"));

    b.run("map.collision solid 10 10 3 2");
    b.run("map.collision walkable 11 10");
    let at = |b: &Bench, x, y| b.map().collision_at(x, y);
    assert_eq!([(10, 10), (11, 10), (12, 11), (13, 10), (10, 12)].map(|(x, y)| at(&b, x, y)), [CollisionOverride::Solid, CollisionOverride::Walkable, CollisionOverride::Solid, CollisionOverride::Auto, CollisionOverride::Auto]);
    b.run("map.collision auto 10 10 3 2");
    assert!((10..13).all(|x| at(&b, x, 10) == CollisionOverride::Auto && at(&b, x, 11) == CollisionOverride::Auto));
}

#[test]
fn placed_things_are_moved_turned_copied_and_changed() {
    let mut b = Bench::new("things");
    b.put("character guard", 5, 5, "ann");
    b.put("character guard", 9, 8, "bob");
    b.put("prop chest", 14, 5, "box");

    // In a line with the first; at a place to the tile, to the pixel.
    b.run("map.align row ann bob");
    assert_eq!((b.tile_of("ann"), b.tile_of("bob")), ((5, 5), (9, 5)));
    b.run("map.align column ann bob");
    assert_eq!(b.tile_of("bob"), (5, 5));
    b.run("map.put 9 8 bob");
    assert_eq!(b.tile_of("bob"), (9, 8));
    b.run("map.put 200px 260px box");
    assert_eq!((b.thing("box").x, b.thing("box").y), (200.0, 260.0));
    b.run("map.put 14 5 box");

    // Turned further, to an angle; a character to its next side.
    let degrees = |b: &Bench, name: &str| b.ws.degrees_of(b.ws.find_object(name).unwrap()).unwrap();
    assert_eq!(degrees(&b, "box"), 0);
    b.run("map.turn box");
    assert_eq!(degrees(&b, "box"), 90);
    b.run("map.turn -30 box");
    assert_eq!(degrees(&b, "box"), 60);
    b.run("map.angle 245 box");
    assert_eq!(degrees(&b, "box"), 245);
    let faced = b.thing("ann").facing;
    b.run("map.turn ann");
    assert_ne!(b.thing("ann").facing, faced);

    // Changed as the Inspector does.
    b.run("map.set box /name coffer");
    b.run(r#"map.set coffer /text "Mind the lid""#);
    assert_eq!(b.thing("coffer").text, "Mind the lid");
    b.run("map.settings /background [1,2,3]");
    assert_eq!(serde_json::to_value(rustpg_engine::map::MapSettings::of(b.map())).unwrap()["background"], serde_json::json!([1, 2, 3]));
    let other = b.ws.project.db.characters.iter().find(|c| c.id != "guard").unwrap().id.clone();
    let (uid, at) = (b.thing("bob").uid, b.tile_of("bob"));
    b.run(&format!("map.replace character {other} bob"));
    assert_eq!((b.thing("bob").def.clone(), b.thing("bob").uid, b.tile_of("bob")), (other.clone(), uid, at));

    // A copy a tile to the east; copied, it stays; cut, it goes; pasted where told, with a number of its own.
    let n = b.map().entities.len();
    b.run("map.duplicate ann");
    let twin = b.map().entities.last().unwrap().clone();
    assert_eq!((b.map().entities.len(), twin.def.as_str(), b.tile(twin.x, twin.y)), (n + 1, "guard", (6, 5)));
    assert_ne!(twin.uid, b.thing("ann").uid);
    b.run("map.copy coffer");
    assert_eq!(b.map().entities.len(), n + 1);
    b.run("map.paste 20 12");
    let pasted = b.map().entities.last().unwrap().clone();
    assert_eq!((pasted.def.as_str(), pasted.text.as_str(), pasted.degrees(), b.tile(pasted.x, pasted.y)), ("chest", "Mind the lid", 245, (20, 12)));
    b.run("map.cut bob");
    assert!(b.ws.find_object("bob").is_none());
    b.run("map.paste 25 20");
    let back = b.map().entities.last().unwrap().clone();
    assert_eq!((back.def, b.tile(back.x, back.y)), (other, (25, 20)));
}

#[test]
fn a_day_is_laid_out_in_waypoints_and_stops() {
    let mut b = Bench::new("days");
    let uid = b.put("character guard", 5, 5, "ann");
    b.run("map.waypoint ann 8 5");
    b.run("map.waypoint ann 8 9");
    b.run("map.stop ann 12 5");
    b.run("map.stop ann 14 9");
    assert_eq!(b.ws.spots_of(uid), [(Spot::Waypoint(0), (8, 5)), (Spot::Waypoint(1), (8, 9)), (Spot::Stop(0), (12, 5)), (Spot::Stop(1), (14, 9))]);
    let hours: Vec<f32> = b.thing("ann").schedule.iter().map(|s| s.hour).collect();
    assert_eq!(hours[1] - hours[0], 1.0, "an hour later: {hours:?}");
    b.run("map.spot ann waypoint 1 7 6");
    b.run("map.spot ann stop 2 15 10");
    assert_eq!(b.ws.spots_of(uid), [(Spot::Waypoint(0), (7, 6)), (Spot::Waypoint(1), (8, 9)), (Spot::Stop(0), (12, 5)), (Spot::Stop(1), (15, 10))]);
    b.run("map.waypoint_remove ann");
    b.run("map.stop_remove ann");
    assert_eq!(b.ws.spots_of(uid), [(Spot::Waypoint(0), (7, 6)), (Spot::Stop(0), (12, 5))]);
}

#[test]
fn scenery_and_buildings_stand_where_they_were_put() {
    let mut b = Bench::new("scenery");
    // A row along its grid.
    let fence = b.prop(|p| p.snap > 0 && !build::is_wall(p) && !build::hangs_on_wall(p));
    b.run(&format!("map.row {fence} 4 4 12 4"));
    let row = b.scenery();
    assert!(row.len() >= 4 && row.iter().all(|(id, (_, y))| *id == fence && *y == 4), "{row:?}");
    let xs: Vec<i32> = row.iter().map(|r| r.1 .0).collect();
    assert!(*xs.iter().min().unwrap() <= 5 && *xs.iter().max().unwrap() >= 11, "{xs:?}");
    // One of them becomes a thing of the map, where it stood, and scenery again.
    let (id, at) = row[1].clone();
    b.run(&format!("map.interactive {id}@{},{}", at.0, at.1));
    let e = b.map().entities.last().unwrap().clone();
    assert_eq!((b.map().decor.len(), e.kind, e.def.as_str(), b.tile(e.x, e.y)), (row.len() - 1, EntityKind::Prop, id.as_str(), at));
    b.run(&format!("map.make_scenery e{}", e.uid));
    assert!(b.map().entities.is_empty() && b.scenery().contains(&(id, at)) && b.map().decor.len() == row.len());

    // Scattered: within its radius, the same seed the same pattern.
    let set = b.ws.project.db.scatter[0].id.clone();
    let scattered = |b: &mut Bench, seed: u32| {
        b.run(&format!("map.scatter {set} 30 8 4 {seed}"));
        let new = b.scenery()[row.len()..].to_vec();
        b.run("edit.undo");
        assert_eq!(b.map().decor.len(), row.len());
        new
    };
    let first = scattered(&mut b, 7);
    assert!(first.len() >= 3 && first.iter().all(|(_, (x, y))| (x - 30).pow(2) + (y - 8).pow(2) <= 30), "{first:?}");
    assert_eq!(scattered(&mut b, 7), first);
    assert_ne!(scattered(&mut b, 8), first);

    // A roof alone over its tiles.
    let house = b.prop(build::is_house);
    let n = b.map().decor.len();
    b.run(&format!("map.roof 5 18 4 3 {house} hip"));
    let roof = b.map().decor.last().copied().unwrap();
    assert_eq!(b.map().decor.len(), n + 1);
    let (def, r) = b.ws.build_footprint(&roof).expect("a roof is a building");
    let ts = b.ws.ts();
    assert_eq!(((r.w / ts).round(), (r.h / ts).round(), (r.x / ts).round(), (r.y / ts).round()), (4.0, 3.0, 5.0, 18.0), "{} {r:?}", def.id);

    // A door into a wall, and the wall back in its place; a window beside it.
    let wall = b.prop(|p| build::is_wall(p) && !build::thin(p));
    b.run(&format!("map.room 16 16 6 4 {wall} - all"));
    let walls = b.map().decor.len();
    let door = b.prop(|p| p.door);
    let seen = |b: &Bench, d: &rustpg_engine::decor::Decor| {
        let (bp, r) = b.ws.build_footprint(d).unwrap();
        let g = r.center() - gfx::math::Vec2::splat(build::pick_height(&bp)) * build::LIFT;
        format!("{} {}", g.x / ts - 0.5, g.y / ts - 0.5)
    };
    let last = b.map().decor.last().copied().unwrap();
    let at = seen(&b, &last);
    b.run(&format!("map.opening {at} door {door}"));
    let made = b.map().entities.iter().find(|e| e.def == door).cloned().expect("a door stands there");
    assert_eq!(b.map().decor.len(), walls - 1, "in place of the piece");
    let h = b.ws.project.db.prop(&door).unwrap().block.max(ts);
    let g = vec2(made.x, made.y - ts / 2.0) - gfx::math::Vec2::splat(h / 2.0) * build::LIFT;
    b.run(&format!("map.take_opening {} {} {wall}", g.x / ts - 0.5, g.y / ts - 0.5));
    assert!(b.map().entities.is_empty());
    assert_eq!(b.map().decor.len(), walls, "the wall is whole again");
}

#[test]
fn structures_places_and_the_projects_own_commands() {
    let mut b = Bench::new("rest");
    // A piece of the map kept as a structure: its size, what stood there, its ground; made larger, opened, closed.
    b.run("map.paint_rect dirt 5 5 2 2");
    b.put("prop chest", 6, 5, "box");
    b.run("map.save_structure 5 5 4 3 Stone corner");
    let of = |b: &Bench| b.ws.project.db.structures.iter().find(|s| s.id == "stone_corner").cloned().expect("it is a structure now");
    let s = of(&b);
    assert_eq!((s.name.as_str(), s.w, s.h, s.entities.len()), ("Stone corner", 4, 3, 1));
    assert_eq!(s.entities[0].def, "chest");
    b.run("map.resize_structure stone_corner 6 5");
    assert_eq!((of(&b).w, of(&b).h, of(&b).entities.len()), (6, 5, 1));
    b.run("map.open_structure stone_corner");
    assert_eq!((b.map().name.as_str(), b.map().entities.len()), ("@structure:stone_corner", 1));
    assert!(b.ws.open_maps().iter().any(|d| d.map.name == "field"), "the map waits behind it");
    b.run("map.close @structure:stone_corner");
    assert!(!b.ws.open_maps().iter().any(|d| d.map.name.starts_with('@')));
    b.run("map.open field");
    let unsaved = b.ws.run_line("map.close field").unwrap_err();
    assert!(unsaved.contains("unsaved changes"), "{unsaved}");
    b.run("file.save_all");
    b.run("map.close field");
    assert!(!b.ws.open_maps().iter().any(|d| d.map.name == "field"));

    // A place of the world map.
    b.run("world.place_move emberbrook_region harbour 250 640");
    let world = b.ws.project.db.world_maps.iter().find(|w| w.id == "emberbrook_region").unwrap();
    let harbour = world.places.iter().find(|p| p.id == "harbour").unwrap();
    assert_eq!((harbour.x as i32, harbour.y as i32), (250, 640));

    // What the project doesn't use, a broken model found, files read again.
    std::fs::write(b.dir.join("game/models/t_nobody.glb"), b"no model").unwrap();
    let unused = b.run("assets.cleanup");
    assert!(unused.contains("t_nobody.glb"), "{unused}");
    let whole = b.run("check.models");
    let lid = b.ws.project.db.models.iter().find(|m| m.id == "chest_3d").unwrap().file.clone();
    let _ = std::fs::remove_file(b.dir.join("game").join(&lid));
    std::fs::write(b.dir.join("game").join(&lid), b"no model").unwrap();
    let broken = b.run("check.models");
    assert!(broken != whole && broken.contains("chest_3d"), "{whole}\n{broken}");
    std::fs::write(b.dir.join("game/scripts/t_new.rhai"), "fn t_brand_new() { }\n").unwrap();
    assert!(!b.ws.refs.functions.iter().any(|f| f == "t_brand_new"));
    assert_eq!(b.run("assets.reload"), "Reloaded");
    assert!(b.ws.refs.functions.iter().any(|f| f == "t_brand_new"));
    assert!(b.ws.run_line("help.topic").unwrap_err().contains("window"));
}
