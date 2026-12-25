//! The editor without a window for scripted runs (`RUSTPG_OFFSCREEN=WxH`, as the game's): what eframe
//! does for the window is done here for a picture of W x H pixels. The same [`Studio`] is run frame by
//! frame, drawn by egui's own renderer on a graphics device made without a window
//! (`gfx::gpu::headless_parts`), and takes the script's clicks and keys (`RUSTPG_STUDIO_SCRIPT`) and
//! answers `shot` as the window does. No window is ever made, so nothing shows on the desktop and none
//! is needed. (eframe can't do it: it draws a hidden window only for a screenshot, about once in 100 ms,
//! and shows its window by itself once a first frame is drawn.)
//!
//! Different from the window: a scale of 1 whatever the desktop's; a tab torn off is a window drawn
//! inside the picture (`Context::embed_viewports`), not one of the system's; what is copied stays with
//! the script and links are not opened.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu, RenderState};

use crate::Studio;

/// egui's renderer on a device made without a window, as eframe makes it for one (the tests' kept
/// pictures are drawn with it too).
pub fn render_state((instance, adapter, device, queue): (wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue)) -> RenderState {
    let format = gfx::gpu::COLOR_FORMAT;
    let renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::PREDICTABLE);
    RenderState { available_adapters: vec![adapter.clone()], adapter, instance, device, queue, target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(renderer)) }
}

/// The time between two frames, as on a screen of 60 Hz: a script's `wait` lets as many frames pass
/// as in the window. `RUSTPG_VSYNC=0`: as fast as they come.
const FRAME: Duration = Duration::from_micros(16_667);

/// Runs the editor off screen until it is closed (a script's `quit`). Err: no graphics device.
pub fn run(size: (u32, u32), project_dir: Option<PathBuf>, start: rustpg_engine::runtime::StartOptions) -> Result<(), String> {
    let rs = render_state(gfx::gpu::headless_parts().map_err(|e| e.to_string())?);
    rustpg_engine::say!(Studio, "off screen, {} x {}: no window is opened (RUSTPG_OFFSCREEN)", size.0, size.1);
    let ctx = egui::Context::default();
    // (As eframe sets its contexts up: a frame may be laid out twice.)
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::new(2).expect("two"));
    let mut studio = Studio::new(&ctx, &rs, project_dir, start);
    let frame = if std::env::var("RUSTPG_VSYNC").is_ok_and(|v| v == "0") { Duration::ZERO } else { FRAME };
    let began = Instant::now();
    let mut size = size;
    let mut screen = gfx::Screen::new(size.0, size.1, 1.0);
    // Asked with the last frame: to close, pictures of the next one.
    let mut closing = false;
    let mut shots: Vec<egui::ScreenshotCallback> = Vec::new();
    loop {
        let frame_began = Instant::now();
        let asked = std::mem::take(&mut closing);
        let mut raw = input(&ctx, size, rs.device.limits().max_texture_dimension_2d, began.elapsed().as_secs_f64(), asked);
        studio.take_script_input(&mut raw);
        let mut out = ctx.run_ui(raw, |ui| studio.draw(ui, Some(&rs)));
        draw(&ctx, &rs, &screen, &mut out);
        if !shots.is_empty() {
            let img = screen.texture().get_texture_data();
            let img = Arc::new(egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.bytes));
            shots.drain(..).for_each(|s| s.complete(img.clone()));
        }
        let mut stay = false;
        for command in out.viewport_output.remove(&egui::ViewportId::ROOT).map(|v| v.commands).unwrap_or_default() {
            match command {
                egui::ViewportCommand::Close => closing = true,
                egui::ViewportCommand::CancelClose => stay = true,
                egui::ViewportCommand::Screenshot(callback) => shots.push(callback),
                egui::ViewportCommand::InnerSize(points) => {
                    let side = |v: f32| ((v * ctx.pixels_per_point()).round() as u32).clamp(1, rs.device.limits().max_texture_dimension_2d);
                    size = (side(points.x), side(points.y));
                    screen = gfx::Screen::new(size.0, size.1, 1.0);
                }
                // (Its place, title, focus…: there is no window.)
                _ => {}
            }
        }
        if asked && !stay {
            break;
        }
        std::thread::sleep(frame.saturating_sub(frame_began.elapsed()));
    }
    studio.finish();
    Ok(())
}

/// What a window of this size, with the keyboard, tells egui; `close`: its close button was pressed.
fn input(ctx: &egui::Context, size: (u32, u32), max_side: u32, time: f64, close: bool) -> egui::RawInput {
    let ppp = ctx.zoom_factor();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0 as f32, size.1 as f32) / ppp);
    let info = egui::ViewportInfo {
        events: if close { vec![egui::ViewportEvent::Close] } else { Vec::new() },
        native_pixels_per_point: Some(1.0),
        monitor_size: Some(rect.size()),
        inner_rect: Some(rect),
        outer_rect: Some(rect),
        focused: Some(true),
        ..Default::default()
    };
    egui::RawInput {
        viewports: std::iter::once((egui::ViewportId::ROOT, info)).collect(),
        screen_rect: Some(rect),
        max_texture_side: Some(max_side as usize),
        time: Some(time),
        focused: true,
        ..Default::default()
    }
}

/// The frame's shapes drawn into the picture, by egui's renderer as in the window; waits until the
/// card has finished it.
fn draw(ctx: &egui::Context, rs: &RenderState, screen: &gfx::Screen, out: &mut egui::FullOutput) {
    let mut renderer = rs.renderer.write();
    for (id, images) in out.textures_delta.set.drain() {
        for image in images {
            renderer.update_texture(&rs.device, &rs.queue, id, &image);
        }
    }
    let shapes = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
    let texture = screen.texture();
    let size = texture.raw().size();
    let desc = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.width, size.height], pixels_per_point: out.pixels_per_point };
    let mut enc = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("editor off screen") });
    let buffers = renderer.update_buffers(&rs.device, &rs.queue, &mut enc, &shapes, &desc);
    {
        let attachment = wgpu::RenderPassColorAttachment { view: texture.view(), resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store }, depth_slice: None };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("editor off screen"), color_attachments: &[Some(attachment)], ..Default::default() }).forget_lifetime();
        renderer.render(&mut pass, &shapes, &desc);
    }
    rs.queue.submit(buffers.into_iter().chain(std::iter::once(enc.finish())));
    for id in out.textures_delta.free.drain() {
        renderer.free_texture(&id);
    }
    drop(renderer);
    let _ = rs.device.poll(wgpu::PollType::wait_indefinitely());
}
