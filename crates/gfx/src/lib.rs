//! R(ust)PG's platform layer: the window, drawing (wgpu), text, input and time.
//!
//! The drawing API keeps the names and the behaviour of macroquad 0.4 (`draw_rectangle`,
//! `draw_texture_ex`, `set_camera`, `render_target`, `Material`…), which the engine was written
//! against; parts of it (shapes, text, cameras, colours, rectangles) are macroquad's own code,
//! MIT OR Apache-2.0, Copyright (c) 2020-2021 Fedor Logachev (see LICENSE-macroquad-MIT).
//!
//! What is different from macroquad:
//! - Everything is drawn into a picture (the *screen*, [`Screen`]) instead of the window. The
//!   window shows that picture; an application that embeds the engine shows it wherever it likes
//!   ([`with_screen`]). Several screens can exist in one process.
//! - Draw calls are kept until the frame ends (or something reads a texture back); changing the
//!   camera doesn't send them to the GPU.
//! - Shaders are WGSL (see [`material`]).

// (Fills example_project before the tests are built: audio.rs reads a sound of it.)
#[cfg(test)]
use rustpg_checkout_filled as _;

pub mod audio;
pub mod batch;
pub mod camera;
pub mod color;
pub mod conf;
pub mod gpu;
pub mod input;
pub mod logging;
pub mod material;
pub mod math;
pub mod models;
pub mod prelude;
pub mod scene;
pub mod shapes;
pub mod text;
pub mod texture;
pub mod time;
pub mod window;

mod rect;

pub use quad_rand as rand;

use std::cell::Cell;
use std::sync::Arc;

pub use texture::Screen;

/// A failure of the platform layer.
#[derive(Debug)]
pub enum Error {
    /// No usable graphics adapter, or the device could not be made.
    Gpu(String),
    /// A font file fontdue can't read.
    Font(&'static str),
    /// A picture that can't be decoded.
    Image(String),
    /// A shader that doesn't compile.
    Shader(String),
    /// A file that can't be read.
    File(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Gpu(s) => write!(f, "graphics: {s}"),
            Error::Font(s) => write!(f, "font: {s}"),
            Error::Image(s) => write!(f, "picture: {s}"),
            Error::Shader(s) => write!(f, "shader: {s}"),
            Error::File(s) => write!(f, "file: {s}"),
        }
    }
}

impl std::error::Error for Error {}

/// Everything the drawing, input and time functions work on. One per thread that draws.
pub(crate) struct Context {
    /// The 3D scene's shaders and their pipelines ([`scene::prepare`]); dropped first (fields drop
    /// in this order), so the threads making pipelines stop before the rest goes.
    pub shaders: scene::Shaders,
    pub gpu: gpu::Gpu,
    pub gl: batch::Batch,
    /// What "the screen" is right now.
    pub screen: Screen,
    pub input: input::Input,
    pub camera_stack: Vec<camera::CameraState>,
    pub fonts: text::FontsStorage,
    pub default_filter_mode: texture::FilterMode,
    pub clock: time::Clock,
    /// Set by the window; functions of [`window`] leave their wishes here.
    pub wishes: window::Wishes,
    /// [`screen_copy`]'s texture.
    pub screen_copy: Option<texture::Texture2D>,
    /// Drawing without a window ([`init_headless`]): the number of the frame before's last
    /// submission, which [`end_frame`] waits for. Nothing shows these frames, so nothing holds a
    /// new one back as a window's surface does: beside another program on the card they were
    /// sent faster than the card finished them, and what they waited with (some gigabytes of the
    /// process's memory) was never given back. None with a window or an application's own device.
    pub off_screen: Option<Option<wgpu::SubmissionIndex>>,
    /// Nobody sees the frames drawn now ([`set_unseen`]).
    pub unseen: bool,
}

thread_local! {
    static CONTEXT: Kept = const { Kept(Cell::new(std::ptr::null_mut())) };
}

/// The thread's context, given back when its thread ends: a test's thread that drew gives up its
/// graphics device and everything made on it (a test binary's threads each kept theirs until the
/// binary ended, some gigabytes in all, and a graphics card's memory with them). The device can't
/// be freed on the thread that ends (wgpu asks thread-local state of its own, which may be gone by
/// then), so the context is handed to [`ENDED`] and freed at once on a thread of its own
/// ([`free_ended`]): the device is gone before the process ends. (Left for the next thread that
/// sets up drawing, the last test's device lived until the process exited, and the NVIDIA driver,
/// still compiling a pipeline on a thread of its own, crashed while the process closed it.) The
/// main thread's is given up by [`close`] when the window's program has ended; one still here when
/// the main thread's locals go is left to the process's end.
struct Kept(Cell<*mut Context>);

impl std::ops::Deref for Kept {
    type Target = Cell<*mut Context>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let p = self.0.replace(std::ptr::null_mut());
        if !p.is_null() && std::thread::current().name() != Some("main") {
            if let Ok(mut ended) = ENDED.lock() {
                ended.push(Ended(p));
            }
            let _ = std::thread::Builder::new().name("gfx-ended".into()).spawn(free_ended).map(|t| t.join());
        }
    }
}

/// A context whose thread is gone.
struct Ended(*mut Context);

// Safety: the thread that owned the context has ended and nothing else knows the pointer; what a
// context holds (the device's objects, pictures, numbers) may be freed on any thread.
unsafe impl Send for Ended {}

static ENDED: std::sync::Mutex<Vec<Ended>> = std::sync::Mutex::new(Vec::new());

/// Frees the contexts of threads that have ended.
pub(crate) fn free_ended() {
    let ended = ENDED.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default();
    for Ended(p) in ended {
        // Safety: made by Box::into_raw in `install`; its thread handed it over when it ended.
        drop(unsafe { Box::from_raw(p) });
    }
}

/// The thread's context. Panics when nothing was set up ([`init`], [`init_headless`], the window).
///
/// The context lives on the thread that opened the window (the main thread), and only that thread
/// makes textures and draws: work on other threads (loading, decoding) hands finished [`texture::Image`]s
/// to it, which makes the textures ([`texture::Texture2D::from_image`]). Asked on another thread this
/// panics, by design: a texture made beside the window would race the frame for the device.
pub(crate) fn get_context() -> &'static mut Context {
    let p = CONTEXT.with(|c| c.get());
    assert!(!p.is_null(), "gfx: no graphics context on this thread (the window isn't open yet, or this is a worker thread: only the main thread makes textures, from finished images)");
    // Safety: the pointer is a leaked Box owned by this thread; the functions of this crate take the
    // reference for the length of one call and never keep it.
    unsafe { &mut *p }
}

/// Gives up this thread's context now: what it holds (the pipelines' threads, joined first, the
/// pictures, the batch) and its hold on the graphics device go, and the device is waited on until
/// the GPU is idle. The window ([`window::run`], [`window::run_headless`]) calls it when the
/// program's future has ended, an application that embeds the engine (the editor) when its window
/// has closed: the device is then destroyed while the process is still whole. (Left to the
/// process's end, the NVIDIA driver was sometimes still compiling a pipeline on a thread of its own
/// while `exit` unloaded it, and the game crashed as it ended: `double free or corruption`, a
/// segmentation fault.) Drawing on this thread afterwards needs [`init`] again.
pub fn close() {
    let p = CONTEXT.with(|c| c.replace(std::ptr::null_mut()));
    if !p.is_null() {
        // Safety: made by Box::into_raw in `install`; taken out of the thread's cell above.
        let ctx = unsafe { Box::from_raw(p) };
        let device = ctx.gpu.device.clone();
        drop(ctx);
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
    }
    free_ended();
}

/// Is there a context on this thread?
pub fn ready() -> bool {
    CONTEXT.with(|c| !c.get().is_null())
}

/// Sets up drawing on this thread with a device made elsewhere (an application that embeds the
/// engine, e.g. the editor with eframe's device). The screen starts as `width` × `height` pixels.
pub fn init(device: wgpu::Device, queue: wgpu::Queue, width: u32, height: u32, conf: &conf::Conf) {
    let gpu = gpu::Gpu::new(Arc::new(device), Arc::new(queue));
    install(gpu, width, height, conf);
}

/// Sets up drawing on this thread without a window: pictures are drawn off screen (tests, tools).
pub fn init_headless(width: u32, height: u32) -> Result<(), Error> {
    if ready() {
        return Ok(());
    }
    let (device, queue) = gpu::headless_device()?;
    init(device, queue, width, height, &conf::Conf::default());
    get_context().off_screen = Some(None);
    Ok(())
}

pub(crate) fn install(gpu: gpu::Gpu, width: u32, height: u32, conf: &conf::Conf) {
    free_ended();
    let screen = Screen::new_with(&gpu, width.max(1), height.max(1), 1.0);
    let mut gl = batch::Batch::new(&gpu);
    gl.screen_size = screen.logical_size();
    let fonts = text::FontsStorage::new(&gpu);
    let ctx = Context {
        shaders: Default::default(),
        gpu,
        gl,
        screen,
        input: input::Input::new(),
        camera_stack: Vec::new(),
        fonts,
        default_filter_mode: conf.default_filter_mode,
        clock: time::Clock::new(),
        wishes: window::Wishes::default(),
        screen_copy: None,
        off_screen: None,
        unseen: false,
    };
    let old = CONTEXT.with(|c| c.replace(Box::into_raw(Box::new(ctx))));
    if !old.is_null() {
        // Safety: made by Box::into_raw above.
        drop(unsafe { Box::from_raw(old) });
    }
}

/// Starts a frame: the clock moves on, the screen is cleared to black, the camera is the screen's.
pub fn begin_frame() {
    let ctx = get_context();
    ctx.clock.tick();
    ctx.camera_stack.clear();
    ctx.gl.reset();
    ctx.gl.screen_size = ctx.screen.logical_size();
    ctx.gl.clear(color::BLACK);
}

/// Ends a frame: everything drawn is sent to the GPU, and what was "pressed this frame" is over.
/// Off screen it then waits until the card has finished the frame before ([`Context::off_screen`]): two frames at most are on their way.
pub fn end_frame() {
    let ctx = get_context();
    flush();
    ctx.input.end_frame();
    if let Some(before) = &mut ctx.off_screen {
        // (An empty submission: its number comes after everything this frame sent.)
        let this = ctx.gpu.queue.submit([]);
        if let Some(before) = before.replace(this) {
            let _ = ctx.gpu.device.poll(wgpu::PollType::Wait { submission_index: Some(before), timeout: Some(IN_FLIGHT_WAIT) });
        }
    }
}

/// Whether the frames from now on are seen by nobody (tests that only let time pass): the program draws them as ever, with
/// everything it keeps count of while it does, but the card gets no work for the screen's picture; what is drawn into
/// pictures of their own (render targets, kept beyond the frame) is drawn as ever. The screen's picture is not to be
/// read then: it is an older frame's, or none. Said before [`begin_frame`], or by who is about to draw the screen anew.
pub fn set_unseen(unseen: bool) {
    get_context().unseen = unseen;
}

/// Whether nobody sees the frame drawn now ([`set_unseen`]): work for the card that only the screen's picture needs may be
/// left out.
pub fn unseen() -> bool {
    get_context().unseen
}

/// How long a frame off screen waits for the card to finish the frame before it (a card that
/// takes longer is not waited for: the frame goes on).
const IN_FLIGHT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Sends every pending draw call to the GPU now. Frames do it when they end; reading a texture
/// back does it first.
pub fn flush() {
    let ctx = get_context();
    ctx.gl.flush(&ctx.gpu, &ctx.screen, ctx.clock.shader_time(), ctx.unseen);
}

/// Runs `f` with `screen` as the screen and `input` as the input: what `f` draws on "the screen"
/// lands in the picture, `screen_width()` is its width, and the key / mouse functions answer from
/// `input`. Draw calls are sent when `f` returns. (How an editor shows a game or a map view.)
pub fn with_screen<R>(screen: &mut Screen, input: &mut input::Input, f: impl FnOnce() -> R) -> R {
    flush();
    {
        let ctx = get_context();
        std::mem::swap(&mut ctx.screen, screen);
        std::mem::swap(&mut ctx.input, input);
        ctx.gl.reset();
        ctx.gl.screen_size = ctx.screen.logical_size();
    }
    let r = f();
    flush();
    let ctx = get_context();
    std::mem::swap(&mut ctx.screen, screen);
    std::mem::swap(&mut ctx.input, input);
    ctx.gl.reset();
    ctx.gl.screen_size = ctx.screen.logical_size();
    r
}

/// What is on the screen now, as a texture of its own (the screen's size, top row first): for a
/// pass that draws the picture again through a shader of its own (a colour grade). Everything
/// drawn so far is sent to the GPU first; the texture is the same one each time (its size follows
/// the screen), so it holds only the last copy.
pub fn screen_copy() -> texture::Texture2D {
    flush();
    let ctx = get_context();
    let src = ctx.screen.texture().clone();
    let (w, h) = (src.0.width, src.0.height);
    let fits = ctx.screen_copy.as_ref().is_some_and(|t| t.0.width == w && t.0.height == h);
    if !fits {
        ctx.screen_copy = Some(texture::Texture2D::create(&ctx.gpu, w, h, false, texture::FilterMode::Linear));
    }
    let dst = ctx.screen_copy.clone().expect("made above");
    let mut enc = ctx.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gfx screen copy") });
    enc.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo { texture: &src.0.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyTextureInfo { texture: &dst.0.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    ctx.gpu.queue.submit([enc.finish()]);
    dst
}

/// The device and queue drawing goes to (for code that shows a [`Screen`] itself).
pub fn device() -> (Arc<wgpu::Device>, Arc<wgpu::Queue>) {
    let ctx = get_context();
    (ctx.gpu.device.clone(), ctx.gpu.queue.clone())
}

#[cfg(test)]
mod tests {
    /// A thread that drew gives its graphics device back as it ends (a test's thread: the tests of a
    /// binary each kept theirs until the binary ended, and the last one's was still there when the
    /// process exited, where a driver compiling on a thread of its own crashed). Skipped without a
    /// graphics adapter, unless `RUSTPG_GPU_TESTS=1` asks for it.
    #[test]
    fn a_threads_context_goes_with_its_thread() {
        let made = std::thread::Builder::new()
            .name("drawing".into())
            .spawn(|| {
                crate::init_headless(64, 64).map(|()| {
                    // (A texture and a frame, so the context holds what a test's would.)
                    crate::begin_frame();
                    crate::end_frame();
                    std::sync::Arc::downgrade(&crate::get_context().gpu.device)
                })
            })
            .unwrap()
            .join()
            .unwrap();
        match made {
            Ok(device) => assert!(device.upgrade().is_none(), "the thread ended, its device is still held"),
            Err(e) => {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
            }
        }
    }
}
