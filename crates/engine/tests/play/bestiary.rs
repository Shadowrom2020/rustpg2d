//! The bestiary's sketches: every creature of the starter library is drawn whole inside the
//! journal's picture frame (wings, tails and held weapons too), by what its pose draws.

use std::collections::BTreeMap;
use std::path::Path;

use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::project::Project;
use rustpg_engine::render::model::{Gear, Models};
use rustpg_engine::render::sketch;

#[test]
fn every_creature_of_the_starter_library_fits_its_frame() {
    if !crate::common::start("bestiary::every_creature_of_the_starter_library_fits_its_frame", 640, 360, 1.0 / 60.0) {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library");
    let project = Project::load(&root).expect("the starter library loads as a project");
    let db = &project.db;
    // (A model is read when its creature is sketched: the library's other models are none of this test's.)
    let models = Models::on_demand(db, std::sync::Arc::new(move |rel: &str| std::fs::read(root.join(rel))), std::sync::Arc::new(|_: &str| None));
    let out = std::env::var("RUSTPG_SKETCHES").ok();
    let only: Option<Vec<String>> = std::env::var("RUSTPG_SKETCH_ONLY").ok().map(|s| s.split(',').map(str::to_string).collect());
    // One sketch per model and what it holds (the colours don't change the pose's bounds).
    let mut todo: BTreeMap<String, &rustpg_engine::defs::CharacterDef> = BTreeMap::new();
    for d in &db.characters {
        if !d.appearance.has_look() || only.as_ref().is_some_and(|o| !o.contains(&d.id)) {
            continue;
        }
        let gear = Gear::of(&d.equipment, "", None);
        todo.entry(format!("{}|{:?}|{}", d.appearance.model, gear, d.appearance.size)).or_insert(d);
    }
    assert!(only.is_some() || todo.len() > 40, "{} looks", todo.len());
    let room = sketch::ROOM;
    let mut failed = Vec::new();
    for d in todo.values() {
        let gear = Gear::of(&d.equipment, "", None);
        let size = db.body_size(&models.look_of(&d.appearance).model) * d.appearance.scale();
        gfx::begin_frame();
        models.begin_frame();
        let s = sketch::make(&models, db, &d.appearance, &gear, size, room);
        gfx::end_frame();
        let Some(s) = s else {
            failed.push(format!("{}: no sketch", d.id));
            continue;
        };
        // Its drawn bounds are the picture (with its clear room), which fits the frame's room.
        let frame = Rect::new(0.0, 0.0, room.x, room.y);
        let (placed, k) = sketch::fit(vec2(s.ink.w as f32, s.ink.h as f32), frame, 0.0);
        let inked = s.ink.inked();
        let whole = inked.is_some_and(|[x, y, w, h]| x > 0 && y > 0 && x + w < s.ink.w && y + h < s.ink.h);
        let inside = placed.x >= -0.01 && placed.y >= -0.01 && placed.right() <= room.x + 0.01 && placed.bottom() <= room.y + 0.01;
        // Not a speck either: the larger side fills the room, or it is drawn as large as allowed.
        let fills = s.ink.w as f32 >= room.x - 2.0 * sketch::PAD as f32 - 2.0 || s.ink.h as f32 >= room.y - 2.0 * sketch::PAD as f32 - 2.0;
        // A small one (a bat, an imp) at least `LEAST` of that (less a pixel of rounding per side).
        let least = |have: u32, room: f32| have as f32 >= sketch::LEAST * (room - 2.0 * sketch::PAD as f32) - 2.0;
        let large_enough = least(s.ink.w, room.x) || least(s.ink.h, room.y);
        if !(whole && inside && k == 1.0 && large_enough) {
            failed.push(format!("{} ({}): ink {:?} in {}x{}, placed {placed:?} k {k}", d.id, d.appearance.model, inked, s.ink.w, s.ink.h));
        }
        if let Some(dir) = &out {
            eprintln!("{} {}: {}x{} fills={fills}", d.id, d.appearance.model, s.ink.w, s.ink.h);
            let (w, h) = (room.x as u32, room.y as u32);
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let (ix, iy) = (x as i32 - placed.x as i32, y as i32 - placed.y as i32);
                    let a = if ix >= 0 && iy >= 0 && (ix as u32) < s.ink.w && (iy as u32) < s.ink.h { s.ink.alpha[(iy as u32 * s.ink.w + ix as u32) as usize] as f32 / 255.0 } else { 0.0 };
                    let mix = |p: f32, i: f32| (p * (1.0 - a) + i * a) as u8;
                    px.extend_from_slice(&[mix(238.0, 52.0), mix(228.0, 36.0), mix(202.0, 24.0), 255]);
                }
            }
            let png = rustpg_engine::imageio::Rgba { w, h, px }.encode().unwrap();
            std::fs::write(format!("{dir}/{}.png", d.id), png).unwrap();
        }
    }
    assert!(failed.is_empty(), "{} of {} sketches don't fit:\n{}", failed.len(), todo.len(), failed.join("\n"));
}
