//! Renders a 3D model the way the game draws it into a contact sheet: walk, idle, attack and hurt
//! (rows) facing down, left, right and up, four moments each (columns), on grass. For checking
//! models and rig templates without a project.
//!
//! `cargo run -p rustpg2d-engine --example model_sheet -- OUT.png MODEL.glb [--clips FILE.glb]…
//! [--template TEMPLATE.glb [--turn DEGREES]] [--height PIXELS] [--anims walk,idle,…] [--facing left]
//! [--moments N] [--clip ANIM=CLIP]… [--shared CLIPS.glb]… [--stand UNITS] [--part PIECE.glb]…` (`--clip` maps an animation name to a clip by its name in the
//! files, for clips the standard names don't find, e.g. `--clip attack_2h=Armature|Heavy_Hammer_Swing|baselayer`)

use rustpg2d_engine::gfx;
use rustpg2d_engine::gfx::prelude::*;
use rustpg2d_engine::defs::{Appearance, Database, ModelDef, RigFit};
use rustpg2d_engine::entity::Facing;
use rustpg2d_engine::model::guess_clips;
use rustpg2d_engine::render::model::{Gear, Models, PoseReq};

fn clip_names(path: &str) -> Vec<String> {
    std::fs::read(path).ok().and_then(|b| rustpg2d_engine::model::clip_names(&b).ok()).unwrap_or_default()
}

/// Renders off screen: no window is opened.
fn main() {
    match gfx::window::run_headless(1600, 900, run()) {
        Ok(()) => {}
        // (The engine's own words are for players, who can't do anything about it.)
        Err(gfx::Error::Gpu(why)) => {
            eprintln!("model_sheet: no graphics device to render with: {why}");
            if gfx::gpu::software_allowed() {
                eprintln!("model_sheet: not even a software renderer was found: install a Vulkan driver, or Mesa's lavapipe / llvmpipe.");
            } else {
                eprintln!("model_sheet: without a graphics driver (a container, Xvfb, CI), RUSTPG2D_ALLOW_SOFTWARE=1 lets it render on a software renderer (llvmpipe, lavapipe).");
            }
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("model_sheet: {e}");
            std::process::exit(1);
        }
    }
}

async fn run() {
    set_default_filter_mode(FilterMode::Nearest);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(out), Some(file)) = (args.first(), args.get(1)) else {
        eprintln!("usage: model_sheet OUT.png MODEL.glb [--clips FILE.glb]… [--template TEMPLATE.glb [--turn DEGREES]] [--height PIXELS] [--anims walk,idle,…]");
        std::process::exit(2);
    };
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let clip_files: Vec<String> = args.windows(2).filter(|w| w[0] == "--clips").map(|w| w[1].clone()).collect();
    let mut def = ModelDef { clip_files: clip_files.clone(), ..ModelDef::new("m", file) };
    def.height = opt("--height").and_then(|h| h.parse().ok()).unwrap_or(40.0);
    // `--shared FILE`: clips of another model of the same bone names, fitted to this one's bones;
    // `--stand UNITS`: the standing height when the file is only a piece of the figure;
    // `--part FILE`: a piece it wears (hair, an outfit), drawn in its pose.
    def.shared_clips = args.windows(2).filter(|w| w[0] == "--shared").map(|w| w[1].clone()).collect();
    def.stand = opt("--stand").and_then(|h| h.parse().ok()).unwrap_or(0.0);
    let pieces: Vec<String> = args.windows(2).filter(|w| w[0] == "--part").map(|w| w[1].clone()).collect();
    let mut db = Database::default();
    if let Some(t) = opt("--template") {
        db.models.push(ModelDef { clips: guess_clips(&clip_names(&t)), ..ModelDef::new("t", &t) });
        def.rig = Some(RigFit { template: "t".into(), turn: opt("--turn").and_then(|v| v.parse().ok()).unwrap_or(0.0), joints: Vec::new() });
    } else {
        let mut names = clip_names(file);
        for f in clip_files.iter().chain(&def.shared_clips) {
            names.extend(clip_names(f));
        }
        def.clips = guess_clips(&names);
    }
    for w in args.windows(2).filter(|w| w[0] == "--clip") {
        if let Some((anim, clip)) = w[1].split_once('=') {
            def.clips.retain(|c| c.anim != anim);
            def.clips.push(rustpg2d_engine::defs::ClipMap { anim: anim.into(), clip: clip.into(), fps: 12.0, hit: None });
        }
    }
    for (k, f) in pieces.iter().enumerate() {
        let id = format!("piece{k}");
        db.models.push(ModelDef { part: Some(rustpg2d_engine::defs::ModelPart { slot: id.clone(), ..Default::default() }), ..ModelDef::new(&id, f) });
        def.parts.push(id);
    }
    db.models.push(def);
    db.reindex();
    let models = Models::load(&db, &|p: &str| std::fs::read(p));
    for e in &models.errors {
        eprintln!("{e}");
    }
    let anims: Vec<String> = opt("--anims").unwrap_or_else(|| "walk,idle,attack,hurt".into()).split(',').map(String::from).collect();
    // `--facing left` and `--moments N`: one facing, N moments (looking through a long clip).
    let facings: Vec<Facing> = match opt("--facing").as_deref() {
        Some("down") => vec![Facing::Down],
        Some("left") => vec![Facing::Left],
        Some("right") => vec![Facing::Right],
        Some("up") => vec![Facing::Up],
        _ => vec![Facing::Down, Facing::Left, Facing::Right, Facing::Up],
    };
    let moments: usize = opt("--moments").and_then(|m| m.parse().ok()).unwrap_or(4);
    let look = Appearance { model: "m".into(), ..Default::default() };
    let gear = Gear::default();
    let (cw, ch) = (96.0, 112.0);
    let mut done = 0;
    for frame in 0..60 {
        models.begin_frame();
        // Render first (that sets render-target cameras), then draw with the screen's camera.
        let mut placed = Vec::new();
        for (r, anim) in anims.iter().enumerate() {
            for (fi, f) in facings.iter().enumerate() {
                for m in 0..moments {
                    let req = PoseReq { look: &look, gear: &gear, anim, time: (m as f32 + 0.5) / moments as f32, once: true, facing: *f, turn: 0, bust: false };
                    if let Some(cell) = models.pose(&db, &req) {
                        placed.push((cell, vec2(((fi * moments + m) as f32 + 0.5) * cw, r as f32 * ch + 16.0 + ch - 12.0)));
                    }
                }
            }
        }
        set_default_camera();
        clear_background(Color::from_rgba(70, 110, 60, 255));
        for (cell, feet) in &placed {
            models.draw(cell, *feet, 2.0, WHITE);
        }
        for (r, anim) in anims.iter().enumerate() {
            draw_text(anim, 4.0, r as f32 * ch + 14.0, 18.0, WHITE);
        }
        let cells = placed.len();
        // The renderer makes a few dozen poses a frame and stands in cached ones for the rest:
        // after enough frames every pose is its own. Read the screen before it is presented.
        let needed = anims.len() * facings.len() * moments;
        if cells == needed {
            done += 1;
            if done >= needed / rustpg2d_engine::render::model::RENDERS_PER_FRAME as usize + 3 {
                let w = (facings.len() * moments) as u32 * cw as u32;
                let h = anims.len() as u32 * ch as u32 + 16;
                let shot = get_screen_data();
                let mut im = Image::gen_image_color(w as u16, h as u16, BLANK);
                // Screen data is bottom-up and `export_png` flips it: keep the screen's top rows
                // in that order.
                let top = shot.height() as u32 - h;
                for y in 0..h {
                    for x in 0..w {
                        let c = shot.get_pixel(x, top + y);
                        im.set_pixel(x, y, Color { a: 1.0, ..c });
                    }
                }
                im.export_png(out);
                println!("wrote {out} ({frame} frames)");
                return;
            }
        }
        next_frame().await;
    }
    eprintln!("the poses didn't all render");
}
