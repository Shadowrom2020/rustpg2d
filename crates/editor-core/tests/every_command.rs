//! Every command of the registry on a scratch copy of the example project, without a window:
//! each one that changes the project is applied and saved (its files change), undone and saved
//! again, and the files are then byte for byte as they were. Commands that change nothing are
//! run and leave the files alone; those that can't be undone by design say why.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gfx::math::vec2;
use rustpg_editor_core::build;
use rustpg_editor_core::commands::COMMANDS;
use rustpg_editor_core::workspace::Selection;
use rustpg_editor_core::{Gpu, Workspace};
use rustpg_engine::entity::EntityKind;
use rustpg_engine::map::ZoneKind;

/// The commands that change the project: setup lines (`;` between them, saved as the start),
/// then the command, its words with places filled in from the project (`{name}`, `{fx+3}`).
const UNDONE: &[(&str, &str)] = &[
    ("edit.rename", "edit.rename item {item} renamed_item"),
    ("defs.new", "defs.new item brand_new"),
    ("defs.make", "defs.make item from:{item} Better thing"),
    ("defs.duplicate", "defs.duplicate item {item} item_copy"),
    ("defs.delete", "defs.delete item {item} force"),
    ("meta.tag", "meta.tag item {item} shiny"),
    ("meta.untag", "meta.tag item {item} shiny; meta.untag item {item} shiny"),
    ("meta.folder", "meta.folder item {item} Village/People"),
    ("meta.favorite", "meta.favorite item {item} on"),
    ("meta.notes", "meta.notes item {item} A note"),
    ("map.resize", "map.resize {w2} {h2}"),
    ("map.place", "map.place character {chardef} {fx} {fy}"),
    ("map.scenery", "map.scenery {scenery_prop} {fx} {fy}"),
    ("map.row", "map.row {row_prop} {fx} {fy} {fx+4} {fy}"),
    ("map.along", "map.along prop {scenery_prop} {fx} {fy} {fx+4} {fy+2} {fx+4} {fy+4} turn 15"),
    ("map.scatter", "map.scatter {scatter} {fx+2} {fy+2} 2"),
    ("map.paint", "map.paint {other_mat} {fx} {fy} 2"),
    ("map.paint_line", "map.paint_line {other_mat} {fx} {fy} {fx+4} {fy+2} 1"),
    ("map.paint_rect", "map.paint_rect {other_mat} {fx} {fy} 3 2"),
    ("map.circle", "map.circle {other_mat} {fx+2} {fy+2} 2"),
    ("map.ellipse", "map.ellipse {other_mat} {fx+3} {fy+2} 3 1.5 ring 0.5"),
    ("map.smooth", "map.paint_rect {other_mat} {fx} {fy} 3 2; map.smooth {fx} {fy} 1"),
    ("map.fill", "map.paint_rect {other_mat} {fx} {fy} 3 2; map.fill {third_mat} {fx} {fy}"),
    ("map.water_way", "map.paint_rect {water_mat} {fx} {fy} 3 2; map.water_way {fx} {fy} south"),
    ("map.collision", "map.collision solid {fx} {fy} 2 2"),
    ("map.zone", "map.zone Trigger {fx} {fy} 2 2"),
    ("map.delete", "map.delete {char}"),
    ("map.duplicate", "map.duplicate {char} {zone}"),
    ("map.move", "map.move 1 0 {char} {zone}"),
    ("map.turn", "map.turn {char}"),
    ("map.angle", "map.angle 90 {char}"),
    ("map.put", "map.put {fx}.25 {fy} {char}"),
    ("map.align", "map.align row {char} {char2}"),
    ("map.replace", "map.replace character {chardef2} {char}"),
    ("map.interactive", "map.interactive {scenery}"),
    ("map.make_scenery", "map.interactive {scenery}; map.make_scenery"),
    ("map.cut", "map.cut {char}"),
    ("map.paste", "map.copy {char}; map.paste {fx} {fy}"),
    ("map.waypoint", "map.waypoint {char} {fx} {fy}"),
    ("map.waypoint_remove", "map.waypoint {char} {fx} {fy}; map.waypoint_remove {char}"),
    ("map.stop", "map.stop {char} {fx} {fy}"),
    ("map.stop_remove", "map.stop {char} {fx} {fy}; map.stop_remove {char}"),
    ("map.spot", "map.waypoint {char} {fx} {fy}; map.spot {char} waypoint 1 {fx+1} {fy+1}"),
    ("map.set", "map.set {char} /name someone_else"),
    ("map.settings", "map.settings /background [1,2,3]"),
    ("map.link", "map.zone Transition 1 1 1 2; map.open forest; map.zone Transition 1 1 1 2; map.open village; map.link {link}"),
    ("map.save_structure", "map.save_structure {fx} {fy} 3 3 A test structure"),
    ("map.walls", "map.walls {wall_thin} {fx} {fy} {fx+3} {fy} {fx+3} {fy+2}"),
    ("map.room", "map.room {fx} {fy} 5 5 {wall_thick} {other_mat} round"),
    ("map.house", "map.house {fx} {fy} 4 4 {house} 2 round dome"),
    ("map.roof", "map.roof {fx} {fy} 3 3 {house} hip"),
    ("map.opening", "map.room {fx} {fy} 4 3 {wall_thick} - all; map.opening {seen_last} window {window}"),
    ("map.take_opening", "map.room {fx} {fy} 4 3 {wall_thick} - all; map.opening {seen_last} door {door}; map.take_opening {seen_door} {wall_thick}"),
    ("map.take_wall", "map.walls {wall_thin} {fx} {fy} {fx+3} {fy}; map.take_wall {seen_last}"),
    ("map.resize_structure", "map.resize_structure {structure} 9 9"),
    ("map.delete_map", "map.delete_map forest force"),
    ("world.place_add", "world.place_add emberbrook_region 500 500 Fen Hold"),
    ("world.place_move", "world.place_move emberbrook_region harbour 250 640"),
    ("world.place_remove", "world.place_remove emberbrook_region wilds"),
    ("world.place_rename", "world.place_add emberbrook_region 500 500 Fen Hold; world.place_rename emberbrook_region fen_hold fenhold"),
    ("world.route_add", "world.route_add emberbrook_region whisperwood harbour 500,500"),
    ("world.route_remove", "world.route_remove emberbrook_region brook"),
    ("world.route_rename", "world.route_rename emberbrook_region brook the_brook"),
    ("world.point_add", "world.point_add emberbrook_region coast_road 320 540"),
    ("world.point_move", "world.point_move emberbrook_region coast_road 1 360 424"),
    ("world.point_remove", "world.point_remove emberbrook_region brook 2"),
    ("world.set", "world.set emberbrook_region route:forest_track /time 2"),
];

/// The commands that change nothing of the project: run, the files stay as they were.
const UNCHANGED: &[(&str, &str)] = &[
    ("file.save_all", "file.save_all"),
    ("edit.undo", "edit.undo"),
    // (Redo brings back what the last line undid: undone again.)
    ("edit.redo", "edit.redo; edit.undo"),
    ("edit.preferences", "edit.preferences"),
    ("view.back", "view.back"),
    ("view.forward", "view.forward"),
    ("view.reset_layout", "view.reset_layout"),
    ("view.log", "view.log"),
    ("view.commands", "view.commands"),
    ("view.zoom_in", "view.zoom_in"),
    ("view.zoom_out", "view.zoom_out"),
    ("view.zoom_reset", "view.zoom_reset"),
    ("packs.look", "packs.look nowhere.rpgpack"),
    ("packs.source", "packs.source"),
    ("packs.list", "packs.list"),
    ("map.open", "map.open house"),
    ("map.graph", "map.graph"),
    ("map.close", "map.open house; map.close house"),
    ("map.copy", "map.copy {char}"),
    ("map.open_structure", "map.open_structure {structure}"),
    ("find.search", "find.search {item}"),
    ("settings.find", "settings.find music"),
    ("find.usages", "find.usages item {item}"),
    ("check.problems", "check.problems"),
    ("check.models", "check.models"),
    ("assets.library", "assets.library"),
    ("assets.reload", "assets.reload"),
    ("assets.cleanup", "assets.cleanup"),
    ("agent.stop", "agent.stop"),
    ("play.title", "play.title"),
    ("play.here", "play.here"),
    ("help.topic", "help.topic"),
];

/// The commands not run here, and why.
const NOT_RUN: &[(&str, &str)] = &[
    ("file.close_project", "closes the project: what is left to undo goes with it"),
    ("map.new", "writes the new map's file at once, as the New map window does (map.delete_map deletes one)"),
    ("assets.compact_models", "rewrites every model file of the project at once (undo doesn't bring files back); models.rs tests compact_models_keep_the_looks"),
    ("map.level", "writes the new level's map file at once, as map.new does (build.rs tests add_level)"),
    ("map.hide", "the editor's view: kept in editor/meta.ron at once, no step of the history"),
    ("map.show", "the editor's view: kept in editor/meta.ron at once, no step of the history"),
    ("map.lock", "the editor's view: kept in editor/meta.ron at once, no step of the history"),
    ("map.unlock", "the editor's view: kept in editor/meta.ron at once, no step of the history"),
    ("packs.share", "writes a pack file and an index outside the project"),
    ("packs.install", "changes the asset library, not the project"),
    ("packs.get", "downloads from a source and changes the asset library, not the project"),
    ("agent.start", "opens a port: the agent server"),
    ("assets.render_prop", "renders 3D models: needs a graphics device, which this test hasn't (the window's *Render from model* on a prop's tab is checked by hand)"),
    ("assets.render_icons", "renders 3D models: needs a graphics device, which this test hasn't (the studio's GPU test items_icons_are_rendered_into_files_of_their_own)"),
];

/// A scratch copy of the example project (without save games).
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
    let to = std::env::temp_dir().join(format!("rustpg-every-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &to);
    to
}

/// The files of a snapshot with their bytes.
type Files = BTreeMap<PathBuf, Arc<Vec<u8>>>;

/// A file's bytes as last read, while its size and its times say it wasn't written since (the
/// change time can't be set back: any write moves it). The example's models and pictures are
/// read once, not at every one of the hundreds of snapshots. (Without change times, on Windows,
/// every file is read every time.)
#[cfg(unix)]
fn read(p: &Path) -> Arc<Vec<u8>> {
    use std::os::unix::fs::MetadataExt;
    /// Size, change and modification times (seconds, nanoseconds).
    type Stamp = (u64, i64, i64, i64, i64);
    type Kept = BTreeMap<PathBuf, (Stamp, Arc<Vec<u8>>)>;
    static READ: std::sync::Mutex<Kept> = std::sync::Mutex::new(BTreeMap::new());
    let m = std::fs::metadata(p).unwrap();
    let stamp = (m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    match read.get(p) {
        Some((s, bytes)) if *s == stamp => bytes.clone(),
        _ => {
            let bytes = Arc::new(std::fs::read(p).unwrap());
            read.insert(p.to_path_buf(), (stamp, bytes.clone()));
            bytes
        }
    }
}

#[cfg(not(unix))]
fn read(p: &Path) -> Arc<Vec<u8>> {
    Arc::new(std::fs::read(p).unwrap())
}

/// Every file below `dir` with its bytes (but the copies `editor/backup/` keeps of what was
/// deleted or replaced: they outlast an undo by design).
fn snapshot(dir: &Path) -> Files {
    fn walk(dir: &Path, root: &Path, out: &mut Files) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p == root.join("editor").join("backup") {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_path_buf(), read(&p));
            }
        }
    }
    let mut out = Default::default();
    walk(dir, dir, &mut out);
    out
}

/// What differs between two snapshots (file names).
fn differs(a: &Files, b: &Files) -> Vec<String> {
    // (A text file says its first line that differs.)
    let first_line = |x: &[u8], y: &[u8]| {
        let (x, y) = (String::from_utf8_lossy(x), String::from_utf8_lossy(y));
        x.lines().zip(y.lines()).enumerate().find(|(_, (l, m))| l != m).map_or_else(String::new, |(k, (l, m))| format!(" (line {}: {:?} became {:?})", k + 1, l.chars().take(90).collect::<String>(), m.chars().take(90).collect::<String>()))
    };
    // (A map says which of its parts differ.)
    let map_parts = |x: &[u8], y: &[u8]| {
        use rustpg_engine::map::io::decode;
        let (Ok(x), Ok(y)) = (decode(x), decode(y)) else { return String::new() };
        let parts = [
            ("decor", format!("{:?}", x.decor) != format!("{:?}", y.decor)),
            ("decor_defs", x.decor_defs != y.decor_defs),
            ("entities", format!("{:?}", x.entities) != format!("{:?}", y.entities)),
            ("zones", format!("{:?}", x.zones) != format!("{:?}", y.zones)),
            ("next_uid", x.next_uid != y.next_uid),
            ("collision", x.collision != y.collision),
            ("materials", x.materials != y.materials),
        ];
        let first = x.decor.iter().zip(&y.decor).position(|(a, b)| a != b).map_or_else(String::new, |k| format!(" decor {k} of {}/{}: {:?} became {:?}", x.decor.len(), y.decor.len(), x.decor[k], y.decor[k]));
        format!(" ({}{first})", parts.iter().filter(|p| p.1).map(|p| p.0).collect::<Vec<_>>().join(", "))
    };
    let mut out: Vec<String> = a
        .iter()
        .filter(|(p, v)| b.get(*p) != Some(v))
        .map(|(p, v)| {
            let why = match (p.extension().and_then(|e| e.to_str()), b.get(p)) {
                (Some("ron"), Some(w)) => first_line(v, w),
                (Some("map"), Some(w)) => map_parts(v, w),
                _ => String::new(),
            };
            format!("{}{why}", p.display())
        })
        .collect();
    out.extend(b.keys().filter(|p| !a.contains_key(*p)).map(|p| format!("{} (new)", p.display())));
    out
}

/// The places the lines name, from the project as it is now (the village being worked on).
fn places(ws: &Workspace) -> BTreeMap<&'static str, String> {
    let db = &ws.project.db;
    let ts = ws.ts();
    let map = &ws.doc.as_ref().unwrap().map;
    let mut p = BTreeMap::new();
    let item = if db.item("potion").is_some() { "potion".to_string() } else { db.items[0].id.clone() };
    p.insert("item", item);
    // A free site: nothing stands on 8 x 7 tiles around it (as the Build tool's test finds one).
    let free = |x: i32, y: i32| {
        let site = gfx::math::Rect::new((x - 2) as f32 * ts, (y - 2) as f32 * ts, 8.0 * ts, 7.0 * ts);
        !map.decor.iter().any(|d| site.contains(vec2(d.x as f32, d.y as f32))) && !map.entities.iter().any(|e| site.contains(vec2(e.x, e.y)))
    };
    let (fx, fy) = (4..map.width as i32 - 8).flat_map(|x| (4..map.height as i32 - 8).map(move |y| (x, y))).find(|&(x, y)| free(x, y)).expect("a free site in the village");
    p.insert("fx", fx.to_string());
    p.insert("fy", fy.to_string());
    p.insert("w2", (map.width + 2).to_string());
    p.insert("h2", (map.height + 2).to_string());
    let chars: Vec<_> = map.entities.iter().filter(|e| e.kind == EntityKind::Character).collect();
    p.insert("char", format!("e{}", chars[0].uid));
    p.insert("char2", format!("e{}", chars[1].uid));
    p.insert("chardef", db.characters[0].id.clone());
    p.insert("chardef2", db.characters.iter().find(|c| c.id != chars[0].def).unwrap().id.clone());
    p.insert("zone", format!("z{}", map.zones[0].uid));
    let d = map.decor.iter().find(|d| map.decor_defs.get(d.def as usize).is_some_and(|id| db.prop(id).is_some())).unwrap();
    let prop = map.decor_defs[d.def as usize].clone();
    let t = rustpg_engine::grid::feet_tile(vec2(d.x as f32, d.y as f32), ts);
    p.insert("scenery", format!("{prop}@{},{}", t.0, t.1));
    p.insert("scenery_prop", prop.clone());
    p.insert("row_prop", db.props.iter().find(|p| p.snap > 0 && !build::is_wall(p)).map_or(prop, |p| p.id.clone()));
    p.insert("scatter", db.scatter[0].id.clone());
    p.insert("structure", db.structures[0].id.clone());
    let here = ws.ground_at(vec2((fx as f32 + 0.5) * ts, (fy as f32 + 0.5) * ts)).unwrap_or_default();
    let mats: Vec<&str> = db.materials.iter().map(|m| m.id.as_str()).filter(|m| *m != here).collect();
    p.insert("other_mat", mats[0].to_string());
    p.insert("third_mat", mats[1].to_string());
    p.insert("water_mat", db.materials.iter().find(|m| m.water.is_some()).map(|m| m.id.clone()).unwrap());
    let pick = |keep: &dyn Fn(&rustpg_engine::defs::PropDef) -> bool| db.props.iter().find(|p| keep(p)).map(|p| p.id.clone()).unwrap();
    p.insert("wall_thin", pick(&|p| build::is_wall(p) && build::thin(p)));
    p.insert("wall_thick", pick(&|p| build::is_wall(p) && !build::thin(p)));
    p.insert("house", pick(&build::is_house));
    p.insert("door", pick(&|p| p.door));
    p.insert("window", pick(&build::hangs_on_wall));
    // Where a Build tool click shows the last piece of scenery and the last door (tiles).
    let in_tiles = |g: gfx::math::Vec2| format!("{} {}", g.x / ts - 0.5, g.y / ts - 0.5);
    if let Some((bp, r)) = map.decor.last().and_then(|d| ws.build_footprint(d)) {
        p.insert("seen_last", in_tiles(r.center() - gfx::math::Vec2::splat(build::pick_height(&bp)) * build::LIFT));
    }
    if let Some((e, dp)) = map.entities.iter().rev().find_map(|e| Some((e, db.prop(&e.def).filter(|d| d.door)?))) {
        let h = dp.block.max(ts);
        p.insert("seen_door", in_tiles(vec2(e.x, e.y - ts / 2.0) - gfx::math::Vec2::splat(h / 2.0) * build::LIFT));
    }
    // The newest transition zones of the village and the forest (the line makes them).
    let newest = |m: &rustpg_engine::map::Map| m.zones.iter().rev().find(|z| matches!(z.kind, ZoneKind::Transition { .. })).map(|z| z.name.clone());
    let forest = ws.parked.get("forest").map(|d| d.map.clone()).or_else(|| ws.project.load_map("forest").ok());
    if let (Some(a), Some(b)) = (newest(map), forest.as_ref().and_then(newest)) {
        p.insert("link", format!("{} {a} forest {b}", map.name));
    }
    p
}

/// A line with its places filled in.
fn expand(line: &str, places: &BTreeMap<&'static str, String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(k) = rest.find('{') {
        out += &rest[..k];
        let end = rest[k..].find('}').expect("a closed place") + k;
        let name = &rest[k + 1..end];
        let (key, add) = match name.find(['+', '-']) {
            Some(i) => (&name[..i], name[i..].parse::<i32>().unwrap()),
            None => (name, 0),
        };
        let v = places.get(key).unwrap_or_else(|| panic!("no place {{{key}}} in {line}"));
        out += &if add == 0 { v.clone() } else { (v.parse::<i32>().unwrap() + add).to_string() };
        rest = &rest[end + 1..];
    }
    out + rest
}

/// Runs a line of `;`-separated commands, each with its places from the project as it is then.
fn run(ws: &mut Workspace, lines: &str) -> Vec<Result<String, String>> {
    lines
        .split(';')
        .map(|l| {
            let l = if l.contains('{') { expand(l.trim(), &places(ws)) } else { l.trim().to_string() };
            let r = ws.run_line(&l);
            ws.history_frame(None);
            r.map_err(|e| format!("{l}: {e}"))
        })
        .collect()
}

#[test]
fn every_command_applied_and_undone_leaves_the_files_byte_for_byte() {
    // (Settings, library and game settings of the test's own.)
    let base = std::env::temp_dir().join(format!("rustpg-every-{}", std::process::id()));
    rustpg_editor_core::files::config_dir_here(Some(base.join("cfg")));
    std::env::set_var("RUSTPG_LIBRARY", base.join("lib"));
    std::env::set_var("RUSTPG_SETTINGS_DIR", base.join("settings"));

    // Every command is in one of the three lists, once.
    let mut listed: Vec<&str> = UNDONE.iter().chain(UNCHANGED).map(|(id, _)| *id).chain(NOT_RUN.iter().map(|(id, _)| *id)).collect();
    for c in COMMANDS {
        assert!(listed.contains(&c.id), "{} is in none of the lists of tests/every_command.rs: UNDONE with a line, UNCHANGED, or NOT_RUN with the reason", c.id);
        assert!(!(c.changes && UNCHANGED.iter().any(|(id, _)| *id == c.id)), "{} changes the project: UNDONE, not UNCHANGED", c.id);
    }
    listed.sort();
    let n = listed.len();
    listed.dedup();
    assert_eq!(n, listed.len(), "a command is listed twice");
    for id in &listed {
        assert!(rustpg_editor_core::commands::find(id).is_some(), "{id} is listed but is no command");
    }

    let dir = example_copy("all");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    // The example as the editor writes it: its files carry fields of older versions that a
    // save leaves out, so the definitions and every map are written once first.
    let maps = ws.maps.clone();
    for m in &maps {
        ws.open_map(m);
        ws.doc.as_mut().unwrap().mark_changed();
    }
    ws.defs_dirty = true;
    ws.save_all().unwrap();
    ws.run_line("map.open village").unwrap();
    ws.history_frame(None);
    assert!(!ws.is_dirty());
    let original = snapshot(&dir);
    let mut failures = Vec::new();
    for (id, lines) in UNDONE {
        let (setup, cmd) = lines.rsplit_once(';').map_or(("", *lines), |(s, c)| (s, c));
        let start = ws.timeline.done.len();
        if !setup.is_empty() {
            if let Some(Err(e)) = run(&mut ws, setup).into_iter().find(|r| r.is_err()) {
                failures.push(format!("{id}: setup {e}"));
                continue;
            }
        }
        ws.save_all().unwrap();
        let before = snapshot(&dir);
        let steps = ws.timeline.done.len();
        if let Err(e) = run(&mut ws, cmd).remove(0) {
            failures.push(format!("{id}: {e}"));
            continue;
        }
        ws.save_all().unwrap();
        let applied = snapshot(&dir);
        if differs(&before, &applied).is_empty() {
            failures.push(format!("{id}: `{}` changed no file", cmd.trim()));
        }
        while ws.timeline.done.len() > steps && ws.undo().is_some() {}
        ws.history_frame(None);
        ws.save_all().unwrap();
        let undone = snapshot(&dir);
        let wrong = differs(&before, &undone);
        if !wrong.is_empty() {
            failures.push(format!("{id}: undone and saved, these files differ: {}", wrong.join(", ")));
        }
        // The setup undone too: the example as it was, for the next.
        while ws.timeline.done.len() > start && ws.undo().is_some() {}
        ws.history_frame(None);
        ws.save_all().unwrap();
        ws.sel = Selection::None;
        if ws.doc.as_ref().is_none_or(|d| d.map.name != "village") {
            ws.run_line("map.open village").unwrap();
        }
        let wrong = differs(&original, &snapshot(&dir));
        if !wrong.is_empty() {
            failures.push(format!("{id}: with its setup undone, these files differ: {}", wrong.join(", ")));
        }
    }
    for (id, lines) in UNCHANGED {
        let _ = run(&mut ws, lines);
        ws.save_all().unwrap();
        let wrong = differs(&original, &snapshot(&dir));
        if !wrong.is_empty() {
            failures.push(format!("{id} changed files: {}", wrong.join(", ")));
        }
        ws.run_line("map.open village").unwrap();
    }
    for (_, why) in NOT_RUN {
        assert!(!why.is_empty());
    }
    rustpg_editor_core::files::config_dir_here(None);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
    assert!(failures.is_empty(), "{} of {} commands:\n{}", failures.len(), UNDONE.len(), failures.join("\n"));
}

#[test]
fn map_commands_name_things_by_words_and_work_on_what_is_selected() {
    let base = std::env::temp_dir().join(format!("rustpg-words-{}", std::process::id()));
    rustpg_editor_core::files::config_dir_here(Some(base.join("cfg")));
    let dir = example_copy("words");
    let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
    ws.run_line("map.open village").unwrap();
    ws.history_frame(None);
    let p = places(&ws);
    let last = |ws: &Workspace| ws.timeline.done.last().map(|c| c.label.clone()).unwrap_or_default();
    // Placed by tiles: selected, the step named by what was placed (not the command's title).
    let said = ws.run_line(&format!("map.place character {} {} {}", p["chardef"], p["fx"], p["fy"])).unwrap();
    ws.history_frame(None);
    let Selection::Entity(uid) = ws.sel else { panic!("the placed one is selected: {:?}", ws.sel) };
    assert!(said.ends_with(&format!("(e{uid})")) && last(&ws).starts_with("Place "), "{said} / {}", last(&ws));
    // Without words a command works on what is selected; by its tile, by its number.
    ws.run_line("map.move 1 0").unwrap();
    ws.history_frame(None);
    assert_eq!(last(&ws), "Move");
    let (fx, fy): (i32, i32) = (p["fx"].parse().unwrap(), p["fy"].parse().unwrap());
    let who = ws.describe_object(Selection::Entity(uid));
    assert_eq!(ws.run_line(&format!("map.set {},{} /name newcomer", fx + 1, fy)).unwrap(), format!("{who}: name"));
    ws.history_frame(None);
    assert!(ws.find_object("newcomer").is_some());
    ws.run_line("map.turn newcomer").unwrap();
    ws.run_line(&format!("map.delete e{uid}")).unwrap();
    ws.history_frame(None);
    assert!(ws.doc.as_ref().unwrap().map.entity(uid).is_none() && ws.sel == Selection::None);
    // What isn't there, words that aren't words: said, nothing changes.
    let steps = ws.timeline.done.len();
    assert!(ws.run_line("map.delete").unwrap_err().contains("nothing is selected"));
    assert!(ws.run_line("map.delete nobody_at_all").unwrap_err().contains("nothing called"));
    assert!(ws.run_line("map.collision sticky 1 1").unwrap_err().contains("solid, walkable or auto"));
    assert!(ws.run_line("map.zone Volcano 1 1 2 2").unwrap_err().contains("not a kind of zone"));
    assert!(ws.run_line("map.paint lava 1 1").is_err());
    ws.history_frame(None);
    assert_eq!(ws.timeline.done.len(), steps);
    // Hidden in the Outliner: no step, kept in the editor's data.
    let n = ws.run_line(&format!("map.hide {}", p["char"])).unwrap();
    ws.history_frame(None);
    assert!(n.starts_with("1 thing hidden"), "{n}");
    assert_eq!(ws.timeline.done.len(), steps);
    assert!(ws.view_marks("village", false).entities.contains(&p["char"][1..].parse().unwrap()));
    rustpg_editor_core::files::config_dir_here(None);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&base);
}
