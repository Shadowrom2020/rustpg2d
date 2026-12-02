//! The bestiary's sketches: every creature of the starter library is drawn whole inside the
//! journal's picture frame (wings, tails and held weapons too), by what its pose draws.
//!
//! Needs a graphics adapter. Without one the test is skipped, unless `RUSTPG2D_GPU_TESTS=1` asks
//! for it (CI does, with Vulkan's software renderer: `RUSTPG2D_ALLOW_SOFTWARE=1`).
//! `RUSTPG2D_SKETCHES=DIR` writes each sketch as `DIR/<model>.png` on parchment (to look at).

use std::collections::BTreeMap;
use std::path::Path;

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::render::model::{Gear, Models};
use rustpg2d_engine::render::sketch;

#[test]
fn every_creature_of_the_starter_library_fits_its_frame() {
    let required = std::env::var("RUSTPG2D_GPU_TESTS").is_ok_and(|v| v == "1");
    if let Err(e) = gfx::init_headless(640, 360) {
        assert!(!required, "RUSTPG2D_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library");
    let project = Project::load(&root).expect("the starter library loads as a project");
    let db = &project.db;
    let read = |rel: &str| std::fs::read(root.join(rel));
    let models = Models::load(db, &read);
    let out = std::env::var("RUSTPG2D_SKETCHES").ok();
    let only: Option<Vec<String>> = std::env::var("RUSTPG2D_SKETCH_ONLY").ok().map(|s| s.split(',').map(str::to_string).collect());
    // One sketch per model and what it holds (the colours don't change the pose's bounds).
    let mut todo: BTreeMap<String, &rustpg2d_engine::defs::CharacterDef> = BTreeMap::new();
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
        if !(whole && inside && k == 1.0) {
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
            let png = rustpg2d_engine::imageio::Rgba { w, h, px }.encode().unwrap();
            std::fs::write(format!("{dir}/{}.png", d.id), png).unwrap();
        }
    }
    assert!(failed.is_empty(), "{} of {} sketches don't fit:\n{}", failed.len(), todo.len(), failed.join("\n"));
}
