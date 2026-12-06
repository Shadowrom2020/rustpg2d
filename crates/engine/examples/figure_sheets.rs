//! Contact sheets of a project's characters as the game draws them today (rendered poses) and
//! as the 3D scene draws them (skinned figures, `RUSTPG2D_3D`), side by side with their
//! difference: idle, walk and attack (rows) facing down, left, right and up, two moments each
//! (columns), in each character's look with what it wears and holds.
//!
//! `cargo run -p rustpg2d-engine --example figure_sheets -- PROJECT OUT_DIR [CHARACTER_ID]…`
//! writes `OUT_DIR/MODEL.png` for each model the characters are drawn as (the first character of
//! a model), and prints a line per model: the share of pixels that differ by more than 32 of 255.

use rustpg2d_engine::defs::Appearance;
use rustpg2d_engine::entity::Facing;
use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::render::model::{Gear, Models, PoseReq};

const CW: f32 = 112.0;
const CH: f32 = 128.0;
const FACINGS: [Facing; 4] = [Facing::Down, Facing::Left, Facing::Right, Facing::Up];
const MOMENTS: usize = 2;
const ROWS: [&str; 3] = ["idle", "walk", "attack"];

fn main() {
    // (The live figures are drawn only in three dimensions.)
    std::env::set_var("RUSTPG2D_3D", "1");
    if let Err(e) = gfx::window::run_headless(1000, 600, run()) {
        eprintln!("figure_sheets: {e}");
        std::process::exit(1);
    }
}

async fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(project), Some(out)) = (args.first(), args.get(1)) else {
        eprintln!("usage: figure_sheets PROJECT OUT_DIR [CHARACTER_ID]…");
        std::process::exit(2);
    };
    let project = match rustpg2d_engine::project::Project::load(std::path::Path::new(project)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("figure_sheets: {e:#}");
            std::process::exit(1);
        }
    };
    let _ = std::fs::create_dir_all(out);
    let db = &project.db;
    let models = Models::load(db, &|rel: &str| std::fs::read(project.path(rel)));
    let only = &args[2..];
    let mut seen = std::collections::HashSet::new();
    let (w, h) = ((FACINGS.len() * MOMENTS) as u32 * CW as u32, ROWS.len() as u32 * CH as u32);
    for c in &db.characters {
        if !only.is_empty() && !only.contains(&c.id) {
            continue;
        }
        let look: Appearance = models.look_of(&c.appearance);
        if !seen.insert(look.model.clone()) || !models.has(&look.model) {
            continue;
        }
        let gear = Gear::of(&c.equipment, "", None);
        let (fw, fh) = models.frame_size(&look.model).unwrap_or((32.0, 48.0));
        let size = (CW / fw).min(CH / fh).min(2.0) * 0.95;
        let mut panels = Vec::new();
        for live in [false, true] {
            models.set_live(live);
            models.clear_poses();
            let mut frames = 0;
            loop {
                models.begin_frame();
                let mut placed = Vec::new();
                for (r, base) in ROWS.iter().enumerate() {
                    let anim = models.anim_for(db, &look.model, &gear, base);
                    for (fi, f) in FACINGS.iter().enumerate() {
                        for m in 0..MOMENTS {
                            let req = PoseReq { look: &look, gear: &gear, anim: &anim, time: (m as f32 + 0.5) / MOMENTS as f32, once: true, facing: *f, turn: 0, bust: false };
                            if let Some(cell) = models.pose(db, &req) {
                                placed.push((cell, vec2(((fi * MOMENTS + m) as f32 + 0.5) * CW, r as f32 * CH + CH * 0.86)));
                            }
                        }
                    }
                }
                set_default_camera();
                clear_background(Color::from_rgba(70, 110, 60, 255));
                for (cell, feet) in &placed {
                    models.draw(cell, *feet, size, WHITE);
                }
                frames += 1;
                // (Today's poses are rendered a few dozen a frame: every one is its own after enough frames.)
                if placed.len() == ROWS.len() * FACINGS.len() * MOMENTS && frames > 4 || frames > 60 {
                    let shot = get_screen_data();
                    let top = shot.height() as u32 - h;
                    let mut im = Image::gen_image_color(w as u16, h as u16, BLANK);
                    for y in 0..h {
                        for x in 0..w {
                            im.set_pixel(x, y, Color { a: 1.0, ..shot.get_pixel(x, top + y) });
                        }
                    }
                    panels.push(im);
                    next_frame().await;
                    break;
                }
                next_frame().await;
            }
        }
        // Today | skinned | the difference (red, four times).
        let mut sheet = Image::gen_image_color((w * 3 + 16) as u16, h as u16, Color::from_rgba(20, 20, 20, 255));
        let (mut differ, mut all) = (0usize, 0usize);
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (panels[0].get_pixel(x, y), panels[1].get_pixel(x, y));
                sheet.set_pixel(x, y, a);
                sheet.set_pixel(w + 8 + x, y, b);
                let d = (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs());
                all += 1;
                if d > 32.0 / 255.0 {
                    differ += 1;
                }
                let grey = (a.r + a.g + a.b) / 3.0 * 0.4;
                sheet.set_pixel(2 * (w + 8) + x, y, Color::new((grey + d * 4.0).min(1.0), grey, grey, 1.0));
            }
        }
        // (The screen's rows come bottom first, and `export_png` flips them.)
        sheet.export_png(&format!("{out}/{}.png", look.model));
        println!("{} {:.2}% ({})", look.model, differ as f32 * 100.0 / all as f32, c.id);
    }
}
