//! Every floor tile of an interior can be walked to (0.41, *Interiors*): the starter library's floor
//! plans (`plan_*`, with their cellars) and the example's maps lit *Indoors*, read with the game's own
//! walking model (the collision layer, the painted ground, solid decorations and placed props, and the
//! edges thin walls cut: `rustpg_engine::path::reachable`). A floor tile (painted ground that isn't
//! solid) that is free but no walker gets to from a way in (a door, a stair, a spawn, a portal) is a
//! closed-off room or nook: this test names the tiles. `RUSTPG_WALK_REPORT=1` prints every interior's
//! picture (`.` reached, `o` closed off, `#` blocked, space no floor).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rustpg_engine::defs::Database;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::gfx::prelude::Rect;
use rustpg_engine::map::{LightMode, Map, ZoneKind};
use rustpg_engine::project::Project;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The tiles walked on (`walk[i]`) and the edges thin walls cut, as the game plans routes when nothing
/// moves (the same as `schedulecheck::walk_of`).
fn walk_of(map: &Map, db: &Database) -> (Vec<bool>, Vec<u8>, Vec<bool>) {
    let ts = rustpg_engine::project::TILE_SIZE as f32;
    let mut solid = rustpg_engine::ground::TileGrids::of(map, &db.materials).solid;
    let floor_solid = solid.clone();
    let edges = rustpg_engine::decor::walk_grids(map, db, &mut solid);
    for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop && e.active) {
        let Some(d) = db.prop(&e.def).filter(|d| d.solid && !d.door && !d.flat) else { continue };
        let [w, h] = d.hitbox_facing(e.facing);
        let r = Rect::new(e.x - w / 2.0, e.y - h, w, h);
        for (tx, ty) in rustpg_engine::grid::tiles_of_rect(r, ts) {
            if map.in_bounds(tx, ty) && r.overlaps(&Rect::new(tx as f32 * ts + 2.0, ty as f32 * ts + 2.0, ts - 4.0, ts - 4.0)) {
                solid[(ty as u32 * map.width + tx as u32) as usize] = true;
            }
        }
    }
    (solid.iter().map(|s| !s).collect(), edges, floor_solid)
}

/// A tile of floor: painted ground (a material that is not solid) at its middle.
fn is_floor(map: &Map, x: u32, y: u32, db: &Database) -> bool {
    let cells = rustpg_engine::ground::CELLS as i32;
    let v = map.ground.get(x as i32 * cells + cells / 2, y as i32 * cells + cells / 2);
    if v == 0 {
        return false;
    }
    let Some(id) = map.materials.get(v as usize - 1) else { return false };
    db.materials.iter().find(|m| &m.id == id).is_some_and(|m| !m.walk.blocks_walking())
}

/// One interior's closed-off floor: the report picture and the tiles.
fn closed_off(map: &Map, db: &Database, seeds: &[(i32, i32)]) -> (Vec<(u32, u32)>, String) {
    let (walk, edges, _) = walk_of(map, db);
    let (w, h) = (map.width, map.height);
    let free = |x: i32, y: i32| map.in_bounds(x, y) && walk[(y as u32 * w + x as u32) as usize];
    let cut = |a: (i32, i32), b: (i32, i32)| rustpg_engine::decor::step_cut(&edges, w, a, b);
    let mut starts = Vec::new();
    for &(x, y) in seeds {
        if free(x, y) {
            starts.push((x, y));
        } else {
            starts.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(|(dx, dy)| (x + dx, y + dy)).filter(|&t| !cut((x, y), t)));
        }
    }
    let seen = rustpg_engine::path::reachable(w, h, &starts, |x, y| !free(x, y), cut);
    let mut shut = Vec::new();
    let mut pic = String::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let c = if !is_floor(map, x, y, db) && !seen[i] {
                ' '
            } else if seen[i] {
                '.'
            } else if walk[i] {
                shut.push((x, y));
                'o'
            } else {
                '#'
            };
            pic.push(c);
        }
        pic.push('\n');
    }
    (shut, pic)
}

/// How much a prop is minded to be moved (a candle stand, a pot, a crate: little; a bed: much).
fn weight(def: &str) -> u32 {
    if def.starts_with("candle") || def.contains("pot") || def.contains("barrel") || def.contains("crate") || def.contains("sack") || def.starts_with("chair") || def.contains("stool") || def.contains("keg") && !def.contains("rack") {
        1
    } else if def.starts_with("bed") || def.contains("bookshelf") || def.contains("rack") || def.contains("table") && !def.contains("small") {
        4
    } else {
        2
    }
}

/// What mends the closed-off floor of `map` (`RUSTPG_WALK_REPORT=2`): a greedy search, one move at a time (a
/// solid prop of the map moved one or two tiles, or one decoration taken away), the move that leaves the least
/// closed off first, the least to mind second; printed as `mend` lines.
fn suggest(map: &Map, db: &Database, seeds: &[(i32, i32)], name: &str) {
    let mut m = map.clone();
    let tile_of = |e: &rustpg_engine::entity::EntityInstance| ((e.x / 32.0) as i32, ((e.y - 1.0) / 32.0) as i32);
    for _ in 0..6 {
        let (shut, _) = closed_off(&m, db, seeds);
        if shut.is_empty() {
            return;
        }
        let near = |x: f32, y: f32| shut.iter().any(|&(sx, sy)| (x / 32.0 - sx as f32 - 0.5).abs() < 2.6 && (y / 32.0 - sy as f32 - 0.5).abs() < 2.6);
        let (walk_now, _, _) = walk_of(&m, db);
        let mut best: Option<(usize, u32, String, Map)> = None;
        let consider = |left: usize, cost: u32, what: String, made: Map, best: &mut Option<(usize, u32, String, Map)>| {
            if best.as_ref().is_none_or(|b| (left, cost) < (b.0, b.1)) {
                *best = Some((left, cost, what, made));
            }
        };
        for (i, e) in m.entities.iter().enumerate().filter(|(_, e)| e.kind == EntityKind::Prop) {
            if !near(e.x, e.y - 16.0) || db.prop(&e.def).is_none_or(|d| d.door || !d.solid) {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1), (2, 0), (-2, 0), (0, 2), (0, -2)] {
                let (tx, ty) = (tile_of(e).0 + dx, tile_of(e).1 + dy);
                let taken = m.entities.iter().enumerate().any(|(k, o)| k != i && tile_of(o) == (tx, ty))
                    || m.zones.iter().any(|z| (z.x as i32..(z.x + z.w) as i32).contains(&tx) && (z.y as i32..(z.y + z.h) as i32).contains(&ty) && matches!(z.kind, ZoneKind::Spawn | ZoneKind::Portal { .. } | ZoneKind::Transition { .. }));
                if taken || !is_floor(&m, tx as u32, ty as u32, db) || !walk_now[(ty as u32 * m.width + tx as u32) as usize] {
                    continue;
                }
                let mut made = m.clone();
                made.entities[i].x += dx as f32 * 32.0;
                made.entities[i].y += dy as f32 * 32.0;
                let (left, _) = closed_off(&made, db, seeds);
                let cost = weight(&e.def) * (dx.abs() + dy.abs()) as u32;
                consider(left.len(), cost, format!("move #{} {} {},{} by {dx},{dy}", e.uid, e.def, tile_of(e).0, tile_of(e).1), made, &mut best);
            }
        }
        for (i, d) in m.decor.iter().enumerate() {
            let dname = m.decor_defs.get(d.def as usize).cloned().unwrap_or_default();
            if dname.contains("black_void") || !near(d.x as f32, d.y as f32) {
                continue;
            }
            let mut made = m.clone();
            made.decor.remove(i);
            let (left, _) = closed_off(&made, db, seeds);
            consider(left.len(), 5, format!("take away {dname} {:.2},{:.2}", d.x as f32 / 32.0, d.y as f32 / 32.0), made, &mut best);
            if db.prop(&dname).is_some_and(|p| p.solid && !p.low && p.hitbox[1] > 8.0) {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let mut made = m.clone();
                    made.decor[i].x += dx * 32;
                    made.decor[i].y += dy * 32;
                    let (left, _) = closed_off(&made, db, seeds);
                    consider(left.len(), 3, format!("shift decoration {dname} {:.2},{:.2} by {dx},{dy}", d.x as f32 / 32.0, d.y as f32 / 32.0), made, &mut best);
                }
            }
        }
        let Some((left, _, what, made)) = best else {
            eprintln!("   mend {name}: NOTHING helps ({} closed off)", shut.len());
            return;
        };
        if left >= shut.len() {
            eprintln!("   mend {name}: nothing helps by one move ({} closed off)", shut.len());
            return;
        }
        eprintln!("   mend {name}: {what} (leaves {left})");
        m = made;
    }
}

fn report() -> bool {
    std::env::var("RUSTPG_WALK_REPORT").is_ok()
}

#[test]
fn every_floor_tile_of_the_floor_plans_can_be_walked_to() {
    let repo = repo();
    let pack = rustpg_content::packs::starter_from_dir(&repo.join(rustpg_editor_core::repo_mode::STARTER), &repo.join("assets/starter_history.ron"), "test").expect("the starter library");
    let db = pack.assets.db;
    let mut bad = Vec::new();
    let mut n = 0;
    for def in db.structures.iter().filter(|s| s.id.starts_with("plan_")) {
        n += 1;
        let map = rustpg_editor_core::structdoc::as_map(def);
        // The ways in: beside every door and stair of the plan.
        let mut seeds: Vec<(i32, i32)> = Vec::new();
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if db.prop(&e.def).is_some_and(|d| d.door || d.id.contains("stair") || d.id.contains("trapdoor") || d.id.contains("ladder")) {
                seeds.push(((e.x / 32.0) as i32, ((e.y - 1.0) / 32.0) as i32));
            }
        }
        assert!(!seeds.is_empty(), "{} has a way in", def.id);
        let (shut, pic) = closed_off(&map, &db, &seeds);
        if report() {
            eprintln!("== {} ({} ways in, {} closed off)\n{pic}", def.id, seeds.len(), shut.len());
            if !shut.is_empty() && std::env::var("RUSTPG_WALK_REPORT").as_deref() == Ok("2") {
                suggest(&map, &db, &seeds, &def.id);
            }
        }
        if !shut.is_empty() {
            bad.push(format!("{}: {} floor tiles closed off, e.g. {:?}", def.id, shut.len(), &shut[..shut.len().min(8)]));
        }
    }
    assert!(n >= 28, "the floor plans are found ({n})");
    assert!(bad.is_empty(), "closed off:\n{}", bad.join("\n"));
}

#[test]
fn every_floor_tile_of_the_examples_interiors_can_be_walked_to() {
    let p = Project::load(&repo().join("example_project")).expect("the example loads");
    let maps: BTreeMap<String, Map> = p.list_maps().into_iter().filter_map(|n| Some((n.clone(), p.load_map(&n).ok()?))).collect();
    let mut bad = Vec::new();
    let mut n = 0;
    for (name, map) in maps.iter().filter(|(_, m)| m.lighting.mode == LightMode::Indoors) {
        n += 1;
        let mut seeds: Vec<(i32, i32)> = Vec::new();
        for z in &map.zones {
            if matches!(z.kind, ZoneKind::Spawn | ZoneKind::Portal { .. } | ZoneKind::Transition { .. }) {
                seeds.push((z.x as i32, z.y as i32));
            }
        }
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Prop) {
            if p.db.prop(&e.def).is_some_and(|d| d.door) {
                seeds.push(((e.x / 32.0) as i32, ((e.y - 1.0) / 32.0) as i32));
            }
        }
        let (shut, pic) = closed_off(map, &p.db, &seeds);
        if report() {
            eprintln!("== {name} ({} ways in, {} closed off)\n{pic}", seeds.len(), shut.len());
            if !shut.is_empty() && std::env::var("RUSTPG_WALK_REPORT").as_deref() == Ok("2") {
                suggest(map, &p.db, &seeds, name);
            }
        }
        if !shut.is_empty() {
            bad.push(format!("{name}: {} floor tiles closed off, e.g. {:?}", shut.len(), &shut[..shut.len().min(8)]));
        }
    }
    assert!(n >= 15, "the interiors are found ({n})");
    assert!(bad.is_empty(), "closed off:\n{}", bad.join("\n"));
}
