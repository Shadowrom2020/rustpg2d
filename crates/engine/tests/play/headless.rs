//! The game without a window: the example project's house is loaded, played for a second and a
//! half and drawn off screen, and the picture is compared with a kept one (the painted ground, the
//! 3D figures, text and the UI's skin in one picture).

use std::path::Path;

use rustpg2d_engine::gfx;
use rustpg2d_engine::project::Project;
use rustpg2d_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, Scratch};

/// A channel off by up to this much is the same.
const CHANNEL: u8 = 24;

/// The parts of the 1280 x 720 picture that are compared, each with the share of its pixels (in
/// percent) that may differ by more than [`CHANNEL`]. Measured on 2026-12-03 against the kept
/// picture: this machine's NVIDIA card (which wrote it) draws it byte for byte; Vulkan's software
/// renderer (lavapipe, Mesa in an Arch container) differs in the minimap's ink alone, 2.26 % of the
/// minimap, 0.077 % of the whole. A picture of a day before (the old HUD and figure) differed by
/// 2.94 % of the whole, 22 to 45 % of the HUD's parts and 6.8 % of the hero, and passed the 3 %
/// that the whole was once allowed: the HUD and the hero are held strictly now, by parts.
const PARTS: &[(&str, [usize; 4], f32)] = &[
    ("the whole picture", [0, 0, 1280, 720], 0.5),
    ("the hero's panel (top left)", [0, 0, 280, 110], 0.5),
    ("the clock and the date (top right)", [1090, 0, 1280, 75], 0.5),
    ("the action buttons (bottom)", [490, 670, 770, 715], 0.5),
    ("the map and character buttons (bottom right)", [1150, 650, 1280, 720], 0.5),
    ("the minimap", [1100, 480, 1280, 655], 5.0),
    ("the hero", [595, 280, 650, 370], 1.0),
];

/// Share of pixels (in percent) in the rectangle `[x0, y0, x1, y1]` of two pictures `w` pixels wide
/// of which a channel differs by more than `tolerance`.
fn differing(a: &[u8], b: &[u8], w: usize, [x0, y0, x1, y1]: [usize; 4], tolerance: u8) -> f32 {
    let mut off = 0;
    for y in y0..y1 {
        let row = |p: &[u8]| p[(y * w + x0) * 4..(y * w + x1) * 4].as_chunks::<4>().0.to_vec();
        off += row(a).iter().zip(row(b)).filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tolerance)).count();
    }
    off as f32 * 100.0 / ((x1 - x0) * (y1 - y0)).max(1) as f32
}

#[test]
fn the_example_draws_without_a_window() {
    if !crate::common::start("headless::the_example_draws_without_a_window", 1280, 720, 1.0 / 60.0) {
        return;
    }
    let tmp = Scratch::new("headless");
    example_copy(&tmp.join("proj"));

    let project = Project::load(&tmp.join("proj")).expect("the example project loads");
    rustpg2d_engine::srd::dice::seed(1);
    let start = StartOptions { map: Some("house".into()), spawn: Some("start".into()), title: false, ..Default::default() };
    let mut game = Game::new(project, start).expect("the game starts");
    for _ in 0..90 {
        gfx::begin_frame();
        game.frame();
        gfx::end_frame();
    }
    let status = game.status();
    assert!(status.contains("map=house") && status.contains("menu=-"), "{}", &status[..status.len().min(400)]);
    let stats = gfx::window::frame_stats();
    assert!(stats.draw_calls > 10 && stats.passes >= 1, "{stats:?}");

    // The screen comes bottom row first.
    let shot = gfx::texture::get_screen_data();
    let (w, h) = (shot.width as usize, shot.height as usize);
    let mut rgba = Vec::with_capacity(shot.bytes.len());
    for y in (0..h).rev() {
        rgba.extend_from_slice(&shot.bytes[y * w * 4..(y + 1) * w * 4]);
    }
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/house.png");
    if std::env::var("RUSTPG2D_BLESS").is_ok_and(|v| v == "1") {
        std::fs::write(&golden, rustpg2d_engine::imageio::Rgba { w: w as u32, h: h as u32, px: rgba.clone() }.encode().unwrap()).expect("writing the kept picture");
        eprintln!("wrote {}", golden.display());
    }
    let kept = rustpg2d_engine::imageio::Rgba::decode(&std::fs::read(&golden).expect("tests/golden/house.png (RUSTPG2D_BLESS=1 writes it)")).expect("a PNG");
    assert_eq!((kept.w as usize, kept.h as usize), (w, h));
    // Graphics cards round edges differently, and the software renderer filters a little
    // differently (the minimap's ink most): a little may be off, a changed HUD or figure, a broken
    // shader or a flipped target not.
    let mut failed = Vec::new();
    for (part, rect, allowed) in PARTS {
        let off = differing(&kept.px, &rgba, w, *rect, CHANNEL);
        eprintln!("[golden] house: {part}: {off:.3} % of the pixels differ by more than {CHANNEL} ({allowed:.2} % allowed)");
        if off > *allowed {
            failed.push(format!("{part}: {off:.2} % (allowed {allowed:.2} %)"));
        }
    }
    if !failed.is_empty() {
        let actual = tmp.join("house.png");
        if let Ok(png) = (rustpg2d_engine::imageio::Rgba { w: w as u32, h: h as u32, px: rgba }).encode() {
            let _ = std::fs::write(&actual, png);
        }
        panic!("the picture differs from tests/golden/house.png: {} (this run's picture: {})", failed.join("; "), actual.display());
    }

    // The same game in a view of its own, with its own input: how an editor's panel shows it.
    let mut view = gfx::Screen::new(640, 360, 1.0);
    let mut input = gfx::input::Input::new();
    gfx::with_screen(&mut view, &mut input, || {
        assert_eq!((gfx::window::screen_width(), gfx::window::screen_height()), (640.0, 360.0));
        game.frame();
    });
    assert_eq!(gfx::window::screen_width(), 1280.0, "the screen is the window's again");
    let small = view.texture().get_texture_data();
    assert_eq!((small.width, small.height), (640, 360));
    let lit = small.bytes.as_chunks::<4>().0.iter().filter(|p| p[0] > 90 && p[1] > 60).count();
    assert!(lit > 2000, "the view shows the room ({lit} bright pixels)");

    // A pose knows the part of its cell the figure covers (an editor's thumbnails show that
    // part): a standing person, taller than wide; the cell is cut to what is drawn (the frame's
    // clear room around a person isn't kept in its picture), so the figure fills most of it.
    {
        use rustpg2d_engine::render::model::{Gear, PoseReq};
        let hero = game.project.db.character(&game.project.config.player).expect("the player's character").appearance.clone();
        let models = &game.assets.models;
        let look = models.look_of(&hero);
        let req = PoseReq { look: &look, gear: &Gear::default(), anim: "idle", time: 0.0, once: false, facing: rustpg2d_engine::entity::Facing::Down, turn: 0, bust: false };
        gfx::begin_frame();
        models.begin_frame();
        // (The game's figures are live: the pose's picture as the editor asks for one, drawn by
        // the scene's pass into a picture of its own.)
        let cell = models.picture(&game.project.db, &req, rustpg2d_engine::render::model::PX).expect("the hero's pose");
        let (page, uv, _) = models.cell_texture(&cell).expect("the pose's picture");
        gfx::end_frame();
        let (cw, ch) = (uv.w * page.width(), uv.h * page.height());
        let d = cell.drawn;
        assert!(d.x >= 0.0 && d.y >= 0.0 && d.x + d.w <= cw + 0.5 && d.y + d.h <= ch + 0.5, "{d:?} lies in the {cw}x{ch} cell");
        assert!(d.w > 12.0 && d.h > d.w && d.h > ch * 0.8 && d.w > cw * 0.8, "{d:?} of {cw}x{ch}: a standing person filling the cell cut to it");
    }
}
