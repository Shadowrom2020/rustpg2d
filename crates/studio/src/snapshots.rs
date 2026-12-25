//! The main screens of the editor as kept pictures (`tests/golden/screen_*.png`): drawn by the
//! window's own `Shell::ui` in an `egui_kittest` harness and turned into pictures by egui's own
//! renderer (`egui_kittest`'s `wgpu` feature), on the graphics device the engine draws with, as in
//! the window (`main.rs`: eframe's device given to `gfx`). So a map's canvas, the pictures of
//! assets and the workshops' figures are in them, drawn by the engine.
//!
//! What would differ from run to run is kept still: the window is 1280 x 800 points at a scale
//! of 1, its fps are said as 60, the harness's clock moves by its own steps (the same number for
//! each screen), and the scratch folders are said by fixed names (`shell::name_place`). The
//! comparison and its tolerances are `golden.rs`'; `RUSTPG_BLESS=1` writes the pictures anew.
//! Without a graphics adapter the tests are skipped (`RUSTPG_GPU_TESTS=1`: they fail instead).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu, RenderState};
use editor_core::search::Target;
use editor_core::{Gpu, Workspace};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use rustpg_engine::refactor::RefKind;

use crate::golden::Tolerance;
use crate::prefs::Theme;
use crate::shell::{Shell, Tab};

/// The window's size in points (and pixels: the scale is 1).
const SIZE: (f32, f32) = (1280.0, 800.0);

/// The editor's own screens: egui draws the same shapes on every device; only edges and blending
/// may round differently (a pixel's channel by a few steps).
const UI: Tolerance = Tolerance { channel: 16, percent: 0.05 };

/// Screens with pictures the engine draws (a map's canvas, a figure, assets' pictures): these may
/// differ more between graphics cards and the software renderer, as `map_house.png` does. Measured
/// on 2026-12-03: the NVIDIA card that wrote them byte for byte, lavapipe (an Arch container) at
/// most 0.005 % (`item`); an item's tab kept from before the new interface differed by 0.21 % and
/// passed the 1.5 % allowed until then.
const DRAWN: Tolerance = Tolerance { channel: 24, percent: 0.1 };

/// The items' cards: a page of small icons, filtered down, whose edges the software renderer rounds
/// otherwise (lavapipe 0.58 %, measured with [`DRAWN`]'s; 1.008 % on CI's Ubuntu 22.04 on 2026-12-18, with the icons kept on the definitions).
const ICONS: Tolerance = Tolerance { channel: 24, percent: 1.5 };

/// A world map's document: its painted picture made smaller by the sampler's linear filter, whose
/// blends the software renderer may round otherwise (as the canvas alone of a map: 0.5 %).
const PICTURE: Tolerance = Tolerance { channel: 24, percent: 0.5 };

/// The graphics device of a test: made as the engine makes one (`gfx::gpu::headless_parts`), given
/// to `gfx` on this thread and to each harness's egui renderer.
pub(crate) struct Graphics {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Graphics {
    /// `None` (the test is skipped) without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    pub(crate) fn start() -> Option<Graphics> {
        match gfx::gpu::headless_parts() {
            Ok((instance, adapter, device, queue)) => {
                eprintln!("[snapshots] drawn on {:?} ({:?})", adapter.get_info().name, adapter.get_info().backend);
                gfx::init(device.clone(), queue.clone(), 16, 16, &gfx::conf::Conf::default());
                gfx::time::set_fixed_step(Some(0.25));
                Some(Graphics { instance, adapter, device, queue })
            }
            Err(e) => {
                assert!(!crate::golden::gpu_required(), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                None
            }
        }
    }

    /// egui's renderer on this device, as eframe makes it for a window (a new one for each
    /// harness: the harness wants one nothing was drawn with yet).
    fn render_state(&self) -> RenderState {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let renderer = egui_wgpu::Renderer::new(&self.device, format, egui_wgpu::RendererOptions::PREDICTABLE);
        RenderState {
            adapter: self.adapter.clone(),
            available_adapters: vec![self.adapter.clone()],
            instance: self.instance.clone(),
            device: self.device.clone(),
            queue: self.queue.clone(),
            target_format: format,
            renderer: Arc::new(egui::mutex::RwLock::new(renderer)),
        }
    }
}

/// What the harness draws: the window's shell with its renderer.
pub(crate) struct Window {
    pub(crate) shell: Shell,
    rs: RenderState,
}

pub(crate) fn window(g: &Graphics, shell: Shell) -> Harness<'static, Window> {
    let rs = g.render_state();
    Harness::builder()
        .with_size(egui::vec2(SIZE.0, SIZE.1))
        .with_pixels_per_point(1.0)
        .with_accessibility_check(false)
        .with_render_cursor(false)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::from_render_state(rs.clone()))
        .build_ui_state(
            |ui, w: &mut Window| {
                // (As `Studio::ui` does: the engine's frame around the window's, its clock a
                // quarter second a frame like the harness's, not the real one.)
                gfx::begin_frame();
                w.shell.ui(ui, Some(&w.rs), 60.0);
                gfx::end_frame();
            },
            Window { shell, rs },
        )
}

/// A number of frames, the same for every screen (the harness's clock moves a quarter second a
/// frame: what moves on a screen is where it is after that many). After each, what the window
/// asked for beside its frames (the models of figures' pictures, `Thumbs::figure`) is waited for,
/// in time and not in frames: the next frame takes it, however fast the machine.
pub(crate) fn settle(h: &mut Harness<'static, Window>) {
    for _ in 0..8 {
        h.run_steps(1);
        let start = std::time::Instant::now();
        while rustpg_engine::render::loading::working() > 0 && start.elapsed().as_secs() < 120 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

/// The window as it is now, compared with the kept picture `screen_NAME`; a failure is noted in
/// `failed` (every screen is compared before the test fails).
fn compare(h: &mut Harness<'static, Window>, name: &str, tolerance: Tolerance, failed: &mut Vec<String>) {
    let shot = h.render().expect("the window is drawn");
    let (w, hgt) = (shot.width(), shot.height());
    let shot = rustpg_engine::imageio::Rgba { w, h: hgt, px: shot.into_raw() };
    if let Err(e) = crate::golden::compare(&format!("screen_{name}"), &shot, tolerance) {
        failed.push(e);
    }
}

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

fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("rustpg-snapshots-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    // (The editor's settings of this test: none yet, nothing remembered.)
    editor_core::files::config_dir_here(Some(base.join("config")));
    base
}

/// The home screen: no project open.
#[test]
fn the_home_screen_looks_as_kept() {
    let Some(g) = Graphics::start() else { return };
    let base = scratch("home");
    // (The new game's place is said under the test's home folder: said as the creator's.)
    if let Some(home) = rustpg_engine::paths::home() {
        crate::shell::name_place(home, "/home/creator");
    }
    let mut h = window(&g, Shell::around(Workspace::empty(), Default::default()));
    h.state_mut().shell.prefs.theme = Theme::Dark;
    settle(&mut h);
    // (Its *Learn* lines name the editor's version: covered, so a new version's number doesn't
    // change the picture. A strip as wide as the page, whatever the number's length.)
    for words in ["What's new in", "This editor has the starter library"] {
        let r = h.query_all_by_label_contains(words).next().unwrap_or_else(|| panic!("the home screen says {words}…")).rect();
        h.mask(egui::Rect::from_min_max(egui::pos2(r.left() - 2.0, r.top() - 1.0), egui::pos2(SIZE.0 - 20.0, r.bottom() + 1.0)));
    }
    let mut failed = Vec::new();
    compare(&mut h, "home", UI, &mut failed);
    drop(h);
    editor_core::files::config_dir_here(None);
    let _ = std::fs::remove_dir_all(base);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A copy of the example open in the window, its main screens one after another: the Overview
/// (dark and light), an item's tab (its workshop and form), the items as a kind's cards, a
/// settings page, the Library tab over a small library made here, the Problems and History panels
/// below the documents as the standard layout has them, a script's tab, a map's tab (tools, the
/// engine's canvas, Outliner and Inspector).
#[test]
fn the_main_screens_look_as_kept() {
    let Some(g) = Graphics::start() else { return };
    let base = scratch("project");
    let game = base.join("game");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &game);
    crate::shell::name_place(game.clone(), "/home/creator/rustpg/example_project");
    let mut shell = Shell::around(Workspace::new(game.clone(), Gpu::Yes).unwrap(), Default::default());
    shell.prefs.theme = Theme::Dark;
    // A small library of its own: four of the example's assets, sent into an empty one.
    let lib = base.join("library");
    editor_core::files::create_project(&lib).unwrap();
    shell.ws.lib.lib = Some(rustpg_engine::project::Project::load(&lib).unwrap());
    let assets = [(RefKind::Prop, "chest"), (RefKind::Item, "potion"), (RefKind::Item, "iron_sword"), (RefKind::Character, "elder")].map(|(k, id)| (k, id.to_string()));
    shell.ws.project_to_library(&assets, false, false, false).unwrap();
    crate::shell::name_place(lib, "~/.local/share/rustpg/library");
    shell.ws.set_status("");
    let mut h = window(&g, shell);
    let mut failed = Vec::new();
    settle(&mut h);
    compare(&mut h, "overview", UI, &mut failed);
    h.state_mut().shell.prefs.theme = Theme::Light;
    settle(&mut h);
    compare(&mut h, "overview_light", UI, &mut failed);
    h.state_mut().shell.prefs.theme = Theme::Dark;

    h.state_mut().shell.show_tab(Tab::Def(RefKind::Item, "iron_sword".into()));
    settle(&mut h);
    compare(&mut h, "item", DRAWN, &mut failed);

    h.state_mut().shell.show_tab(Tab::Kind(RefKind::Item));
    settle(&mut h);
    compare(&mut h, "items", ICONS, &mut failed);

    h.state_mut().shell.show_tab(Tab::Settings("Rules"));
    settle(&mut h);
    compare(&mut h, "settings_rules", UI, &mut failed);

    // (Its items: the filters of a kind show.)
    h.state_mut().shell.open_library(Some(RefKind::Item));
    settle(&mut h);
    compare(&mut h, "library", DRAWN, &mut failed);

    // The project checked, two steps done: the Problems below, then the History.
    {
        let shell = &mut h.state_mut().shell;
        shell.run("check.problems").unwrap();
        shell.set_field(RefKind::Item, "potion", "/name", "\"Healing draught\"").unwrap();
        shell.set_field(RefKind::Item, "potion", "/name", "\"Potion of healing\"").unwrap();
        shell.show_tab(Tab::Overview);
        shell.show_tab(Tab::Problems);
    }
    settle(&mut h);
    compare(&mut h, "problems", UI, &mut failed);
    h.state_mut().shell.show_tab(Tab::History);
    settle(&mut h);
    compare(&mut h, "history", UI, &mut failed);

    h.state_mut().shell.go_to(&Target::Script(game.join("scripts/main.rhai"), 0));
    settle(&mut h);
    compare(&mut h, "script", UI, &mut failed);

    {
        let shell = &mut h.state_mut().shell;
        shell.show_tab(Tab::Map("house".into()));
        let first = shell.ws.doc.as_ref().and_then(|d| d.map.entities.first()).map(|e| e.uid).expect("the house has things in it");
        shell.go_to(&Target::Entity("house".into(), first));
    }
    settle(&mut h);
    compare(&mut h, "map", DRAWN, &mut failed);

    // A world map's document: its picture with the places and routes, the coast road selected
    // (its points shown, its form beside it).
    {
        let shell = &mut h.state_mut().shell;
        shell.show_tab(Tab::Def(RefKind::WorldMap, "emberbrook_region".into()));
        shell.pages.world_docs.entry("emberbrook_region".into()).or_default().sel = crate::worlddoc::Sel::Route("coast_road".into());
    }
    settle(&mut h);
    compare(&mut h, "world_map", PICTURE, &mut failed);

    drop(h);
    editor_core::files::config_dir_here(None);
    let _ = std::fs::remove_dir_all(base);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The game of the Play tab ends with its last view (`Shell::stop_play`): hidden behind another
/// tab or torn off into a window of its own it plays on; its tab closed by its cross, in the main
/// window or in the torn-off one, it is gone (and with it its sounds and music, which are its own).
#[test]
fn the_game_stops_with_its_last_play_tab() {
    let Some(g) = Graphics::start() else { return };
    std::env::set_var("RUSTPG_MUTE", "1");
    let base = scratch("play");
    let game = base.join("game");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &game);
    let shell = Shell::around(Workspace::new(game.clone(), Gpu::Yes).unwrap(), Default::default());
    let mut h = window(&g, shell);
    settle(&mut h);
    let started = |h: &mut Harness<'static, Window>| {
        h.state_mut().shell.play_from(crate::shell::PlayFrom::Start);
        for _ in 0..20 {
            h.step();
            if h.state().shell.play.is_some() {
                break;
            }
        }
        assert!(h.state().shell.play.is_some(), "the game runs in the Play tab");
    };
    started(&mut h);
    // Behind another tab of its group: it plays on.
    h.state_mut().shell.show_tab(Tab::Overview);
    h.run_steps(2);
    assert!(h.state().shell.play.is_some() && h.state().shell.has_tab(&Tab::Play));
    // Closed by its cross: the game is gone.
    h.state_mut().shell.close_tab(&Tab::Play).unwrap();
    h.run_steps(2);
    assert!(h.state().shell.play.is_none(), "closing the Play tab stops its game");
    assert_eq!(h.state().shell.ws.status.0, "The game was stopped: its Play tab was closed");
    // Torn off into a window: it plays on there; that window's tab closed: it is gone too.
    started(&mut h);
    h.state_mut().shell.tear_off(&Tab::Play, None).unwrap();
    h.run_steps(2);
    assert!(h.state().shell.play.is_some() && h.state().shell.windows.find(&Tab::Play).is_some());
    h.state_mut().shell.close_tab(&Tab::Play).unwrap();
    h.run_steps(2);
    assert!(h.state().shell.play.is_none() && h.state().shell.windows.list.is_empty());
    // The window closed by its cross instead: its tabs come back, the game with them.
    started(&mut h);
    h.state_mut().shell.tear_off(&Tab::Play, None).unwrap();
    h.run_steps(2);
    h.state_mut().shell.windows.list[0].closing = true;
    h.run_steps(2);
    assert!(h.state().shell.play.is_some() && h.state().shell.dock.find_tab(&Tab::Play).is_some());
    drop(h);
    editor_core::files::config_dir_here(None);
    let _ = std::fs::remove_dir_all(base);
}
