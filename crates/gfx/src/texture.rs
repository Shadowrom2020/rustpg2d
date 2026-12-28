//! Pictures in memory ([`Image`]), on the GPU ([`Texture2D`]), and pictures drawn into
//! ([`RenderTarget`], [`Screen`]).

use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use glam::{vec2, Vec2};

use crate::batch::{DrawMode, Vertex};
use crate::color::Color;
use crate::gpu::{Gpu, COLOR_FORMAT};
use crate::math::Rect;
use crate::{get_context, Error};

pub use image::ImageFormat;

/// How a texture is sampled between its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FilterMode {
    #[default]
    Linear = 0,
    Nearest = 1,
}

/// What a texture shows past its edges, on one axis (texture coordinates outside 0..1): its edge
/// pixels drawn on (the default), the picture again, or the picture again mirrored (glTF's
/// samplers' wrap modes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Wrap {
    #[default]
    Clamp = 0,
    Repeat = 1,
    Mirror = 2,
}

impl Wrap {
    fn of(n: u8) -> Wrap {
        match n {
            1 => Wrap::Repeat,
            2 => Wrap::Mirror,
            _ => Wrap::Clamp,
        }
    }
}

/// A picture in memory: RGBA, 8 bits each, rows from the top.
#[derive(Clone)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image").field("width", &self.width).field("height", &self.height).field("bytes.len()", &self.bytes.len()).finish()
    }
}

impl Image {
    pub const fn empty() -> Image {
        Image { width: 0, height: 0, bytes: vec![] }
    }

    /// Decodes a PNG or JPEG file's bytes (`None`: the format is guessed).
    pub fn from_file_with_format(bytes: &[u8], format: Option<ImageFormat>) -> Result<Image, Error> {
        let img = match format {
            Some(fmt) => image::load_from_memory_with_format(bytes, fmt),
            None => image::load_from_memory(bytes),
        }
        .map_err(|e| Error::Image(e.to_string()))?
        .to_rgba8();
        let (width, height) = (img.width() as u16, img.height() as u16);
        Ok(Image { width, height, bytes: img.into_raw() })
    }

    /// The width and height a PNG or JPEG file's bytes say, its pixels not decoded.
    pub fn size_in_file(bytes: &[u8]) -> Result<(u16, u16), Error> {
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| Error::Image(e.to_string()))?;
        let (w, h) = reader.into_dimensions().map_err(|e| Error::Image(e.to_string()))?;
        Ok((w as u16, h as u16))
    }

    pub fn gen_image_color(width: u16, height: u16, color: Color) -> Image {
        let px: [u8; 4] = [(color.r * 255.) as u8, (color.g * 255.) as u8, (color.b * 255.) as u8, (color.a * 255.) as u8];
        let mut bytes = vec![0; width as usize * height as usize * 4];
        for p in bytes.as_chunks_mut::<4>().0 {
            *p = px;
        }
        Image { width, height, bytes }
    }

    pub fn update(&mut self, colors: &[Color]) {
        assert!(self.width as usize * self.height as usize == colors.len());
        for (p, c) in self.bytes.as_chunks_mut::<4>().0.iter_mut().zip(colors) {
            *p = [(c.r * 255.) as u8, (c.g * 255.) as u8, (c.b * 255.) as u8, (c.a * 255.) as u8];
        }
    }

    pub const fn width(&self) -> usize {
        self.width as usize
    }

    pub const fn height(&self) -> usize {
        self.height as usize
    }

    pub fn get_image_data(&self) -> &[[u8; 4]] {
        assert!(self.width as usize * self.height as usize * 4 == self.bytes.len());
        bytemuck::cast_slice(&self.bytes)
    }

    pub fn get_image_data_mut(&mut self) -> &mut [[u8; 4]] {
        assert!(self.width as usize * self.height as usize * 4 == self.bytes.len());
        bytemuck::cast_slice_mut(&mut self.bytes)
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Color) {
        assert!(x < self.width as u32);
        assert!(y < self.height as u32);
        let width = self.width;
        self.get_image_data_mut()[(y * width as u32 + x) as usize] = color.into();
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Color {
        self.get_image_data()[(y * self.width as u32 + x) as usize].into()
    }

    pub fn sub_image(&self, rect: Rect) -> Image {
        let (width, height) = (rect.w as usize, rect.h as usize);
        let (x, y) = (rect.x as usize, rect.y as usize);
        let mut bytes = Vec::with_capacity(width * height * 4);
        for row in y..y + height {
            let at = row * self.width as usize * 4 + x * 4;
            bytes.extend_from_slice(&self.bytes[at..at + width * 4]);
        }
        Image { width: width as u16, height: height as u16, bytes }
    }

    /// Gives clear pixels next to coloured ones the colour around them (their alpha stays 0), `passes`
    /// pixels deep: filtered drawing mixes a clear pixel's colour into the edge, which would otherwise
    /// draw a dark (or any other colour's) fringe around a picture's shapes.
    pub fn bleed(&mut self, passes: u32) {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 {
            return;
        }
        // (Clear pixels with colour already given count as coloured in the next pass.)
        let mut solid: Vec<bool> = self.bytes.as_chunks::<4>().0.iter().map(|p| p[3] > 0).collect();
        const AROUND: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // The clear pixels a pass looks at: at first all of them, then only those beside the ones
        // the last pass coloured (no other can have gained a coloured neighbour), so a big picture
        // with wide clear parts (a building's atlas) is walked once, not once a pass.
        let mut ask: Option<Vec<usize>> = None;
        let mut asked = vec![false; if passes > 1 { w * h } else { 0 }];
        for pass in 0..passes {
            let mut add: Vec<(usize, [u8; 3])> = Vec::new();
            let mut look = |i: usize| {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for (dx, dy) in AROUND {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 || !solid[ny as usize * w + nx as usize] {
                        continue;
                    }
                    let k = (ny as usize * w + nx as usize) * 4;
                    for (s, b) in sum.iter_mut().zip(&self.bytes[k..k + 3]) {
                        *s += *b as u32;
                    }
                    n += 1;
                }
                if let (Some(r), Some(g), Some(b)) = (sum[0].checked_div(n), sum[1].checked_div(n), sum[2].checked_div(n)) {
                    add.push((i, [r as u8, g as u8, b as u8]));
                }
            };
            match &ask {
                None => (0..w * h).filter(|i| !solid[*i]).for_each(&mut look),
                Some(list) => list.iter().copied().for_each(&mut look),
            }
            if add.is_empty() {
                break;
            }
            for (i, c) in &add {
                self.bytes[i * 4..i * 4 + 3].copy_from_slice(c);
                solid[*i] = true;
            }
            if pass + 1 < passes {
                let mut next = Vec::new();
                for (i, _) in &add {
                    let (x, y) = ((i % w) as i32, (i / w) as i32);
                    for (dx, dy) in AROUND {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let j = ny as usize * w + nx as usize;
                        if !solid[j] && !asked[j] {
                            asked[j] = true;
                            next.push(j);
                        }
                    }
                }
                for j in &next {
                    asked[*j] = false;
                }
                ask = Some(next);
            }
        }
    }

    /// How many levels [`Image::mip_chain`] makes of this picture when asked for `levels`.
    pub fn mip_chain_len(&self, levels: u32) -> u32 {
        let most = 32 - (self.width as u32).max(self.height as u32).max(1).leading_zeros();
        levels.clamp(1, most)
    }

    /// The levels of a mipmapped texture of this picture, at most `levels` ([`Image::half`] each
    /// after the first; no further than 1 x 1): what [`Texture2D::from_mips`] uploads. CPU work only,
    /// for any thread.
    pub fn mip_chain(&self, levels: u32) -> Vec<Image> {
        let mut chain = vec![self.clone()];
        chain.extend(self.mips(levels));
        chain
    }

    /// [`Image::mip_chain`] without its first level (the picture itself, not copied): the further
    /// levels [`Texture2D::from_mips`] takes beside it.
    pub fn mips(&self, levels: u32) -> Vec<Image> {
        let n = self.mip_chain_len(levels) as usize;
        let mut out: Vec<Image> = Vec::with_capacity(n.saturating_sub(1));
        for _ in 1..n {
            let next = out.last().unwrap_or(self).half();
            out.push(next);
        }
        out
    }

    /// The picture at half its size (rounded down, as a texture's next mipmap level), each pixel
    /// the mean of the two by two it covers, colours weighed by their alpha (a clear pixel's
    /// colour doesn't darken its neighbours). A large picture is halved in bands of rows on
    /// threads side by side (each band reads only its own rows: the same bytes).
    pub fn half(&self) -> Image {
        let (w, h) = (self.width as usize, self.height as usize);
        let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
        let mut bytes = vec![0u8; hw * hh * 4];
        let threads = if hw * hh >= HALF_ON_THREADS_FROM { std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).clamp(1, 8) } else { 1 };
        if threads <= 1 {
            self.half_rows(&mut bytes, 0, hw);
        } else {
            let rows = hh.div_ceil(threads);
            std::thread::scope(|s| {
                for (k, band) in bytes.chunks_mut(rows * hw * 4).enumerate() {
                    s.spawn(move || self.half_rows(band, k * rows, hw));
                }
            });
        }
        Image { bytes, width: hw as u16, height: hh as u16 }
    }

    /// The rows of [`Image::half`] from row `y0` on into `out` (whole rows of `hw` pixels).
    fn half_rows(&self, out: &mut [u8], y0: usize, hw: usize) {
        let (w, h) = (self.width as usize, self.height as usize);
        for (r, row) in out.chunks_mut(hw * 4).enumerate() {
            let y = y0 + r;
            for x in 0..hw {
                let (mut rgb, mut a, mut plain, mut n) = ([0u32; 3], 0u32, [0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                    let p = &self.bytes[(sy * w + sx) * 4..(sy * w + sx) * 4 + 4];
                    for c in 0..3 {
                        rgb[c] += p[c] as u32 * p[3] as u32;
                        plain[c] += p[c] as u32;
                    }
                    a += p[3] as u32;
                    n += 1;
                }
                let o = x * 4;
                for c in 0..3 {
                    row[o + c] = rgb[c].checked_div(a).unwrap_or(plain[c] / n) as u8;
                }
                row[o + 3] = (a / n) as u8;
            }
        }
    }

    /// Writes the picture as a PNG file, **bottom row first**: right for [`get_screen_data`], whose
    /// rows come bottom-up (as macroquad's did); a picture with its top row first is flipped.
    pub fn export_png(&self, path: &str) {
        let row = self.width as usize * 4;
        let mut bytes = Vec::with_capacity(self.bytes.len());
        for y in (0..self.height as usize).rev() {
            bytes.extend_from_slice(&self.bytes[y * row..(y + 1) * row]);
        }
        if let Err(e) = image::save_buffer(path, &bytes, self.width as _, self.height as _, image::ColorType::Rgba8) {
            crate::logging::warn!("[gfx] {path}: {e}");
        }
    }
}

/// Pixels of a half picture from which [`Image::half`] works on threads side by side (below, starting
/// them costs more than they save).
const HALF_ON_THREADS_FROM: usize = 256 * 256;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The textures alive now and their bytes on the card ([`textures_held`]).
static LIVE: AtomicUsize = AtomicUsize::new(0);
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

/// How many textures are alive in this process and about how much of the card they take (every
/// level of their mipmaps, four bytes a pixel): `RUSTPG_PERF`'s memory lines, whoever made them
/// (sheets, models, the ground, fonts, the minimap, render targets).
pub fn textures_held() -> (usize, usize) {
    (LIVE.load(Ordering::Relaxed), LIVE_BYTES.load(Ordering::Relaxed))
}

/// The bytes of a `width` x `height` texture with `levels` mipmap levels (each half the last).
fn texture_bytes(width: u32, height: u32, levels: u32) -> usize {
    (0..levels.max(1)).map(|k| ((width >> k).max(1) as usize) * ((height >> k).max(1) as usize) * 4).sum()
}

impl Drop for TexInner {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, Ordering::Relaxed);
        LIVE_BYTES.fetch_sub(texture_bytes(self.width, self.height, self.texture.mip_level_count()), Ordering::Relaxed);
    }
}

pub(crate) struct TexInner {
    pub id: u64,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
    /// The size draw code counts in ([`Texture2D::width`], source rectangles, texture
    /// coordinates): its own unless it was made smaller than the picture it stands for
    /// ([`Texture2D::from_mips_as`]).
    logical: (u32, u32),
    filter: AtomicU8,
    /// How it wraps across and down ([`Texture2D::set_wrap`]): [`Wrap`]'s numbers, across in the
    /// low four bits.
    wrap: AtomicU8,
    /// The bind groups of the texture with the linear and the nearest sampler, made when first drawn.
    bind: [OnceLock<wgpu::BindGroup>; 2],
    /// What of it glows ([`Texture2D::set_emissive`]): the 3D scene adds it after lighting.
    emissive: OnceLock<Texture2D>,
    /// The bind groups of the texture and its emissive texture for the 3D scene (`scene.rs`), with
    /// the linear and the nearest sampler.
    scene_bind: [OnceLock<wgpu::BindGroup>; 2],
}

/// A picture on the GPU. Cloning shares it; it is freed with its last clone (and the draw calls
/// that still show it).
#[derive(Clone)]
pub struct Texture2D(pub(crate) Arc<TexInner>);

impl PartialEq for Texture2D {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Texture2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture2D({}x{} #{})", self.0.width, self.0.height, self.0.id)
    }
}

impl Texture2D {
    pub(crate) fn create(gpu: &Gpu, width: u32, height: u32, target: bool, filter: FilterMode) -> Texture2D {
        Texture2D::create_with(gpu, width, height, target, filter, 1)
    }

    fn create_with(gpu: &Gpu, width: u32, height: u32, target: bool, filter: FilterMode, mips: u32) -> Texture2D {
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
        if target {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        }
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gfx texture"),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: mips.max(1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // (Two counters: what the card holds is asked for only by the perf report, which can't
        // walk every owner of a texture.)
        LIVE.fetch_add(1, Ordering::Relaxed);
        LIVE_BYTES.fetch_add(texture_bytes(width.max(1), height.max(1), mips.max(1)), Ordering::Relaxed);
        Texture2D(Arc::new(TexInner {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            texture,
            view,
            width: width.max(1),
            height: height.max(1),
            logical: (width.max(1), height.max(1)),
            filter: AtomicU8::new(filter as u8),
            wrap: AtomicU8::new(0),
            bind: [OnceLock::new(), OnceLock::new()],
            emissive: OnceLock::new(),
            scene_bind: [OnceLock::new(), OnceLock::new()],
        }))
    }

    pub(crate) fn write(&self, gpu: &Gpu, x: u32, y: u32, width: u32, height: u32, bytes: &[u8]) {
        self.write_level(gpu, 0, x, y, width, height, bytes);
    }

    #[allow(clippy::too_many_arguments)]
    fn write_level(&self, gpu: &Gpu, level: u32, x: u32, y: u32, width: u32, height: u32, bytes: &[u8]) {
        if width == 0 || height == 0 || bytes.len() < (width * height * 4) as usize {
            return;
        }
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.0.texture, mip_level: level, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
            &bytes[..(width * height * 4) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    /// A one-pixel white texture.
    pub fn empty() -> Texture2D {
        get_context().gl.white_texture.clone()
    }

    /// A texture of a PNG / JPEG file's bytes. Panics when they can't be decoded (as macroquad did);
    /// decode with [`Image::from_file_with_format`] to handle the error.
    pub fn from_file_with_format(bytes: &[u8], format: Option<ImageFormat>) -> Texture2D {
        let img = Image::from_file_with_format(bytes, format).unwrap_or_else(|e| panic!("{e}"));
        Texture2D::from_image(&img)
    }

    pub fn from_image(image: &Image) -> Texture2D {
        Texture2D::from_rgba8(image.width, image.height, &image.bytes)
    }

    pub fn from_rgba8(width: u16, height: u16, bytes: &[u8]) -> Texture2D {
        let ctx = get_context();
        let t = Texture2D::create(&ctx.gpu, width as u32, height as u32, false, ctx.default_filter_mode);
        t.write(&ctx.gpu, 0, 0, width as u32, height as u32, bytes);
        t
    }

    /// A texture of `image` with its mipmaps (each level half the one before, [`Image::half`]), at
    /// most `levels` of them (the picture itself included): drawn smaller than it is, a linearly
    /// filtered texture then blends the levels nearest the size it is drawn at instead of skipping
    /// pixels (no shimmer). A third more memory; [`Texture2D::update`] only changes the first level.
    pub fn from_image_mipmapped(image: &Image, levels: u32) -> Texture2D {
        Texture2D::from_mips(image, &image.mips(levels))
    }

    /// A texture filtered linearly whose first level is `first` and whose further levels are
    /// `rest` (each half the last: the tail of [`Image::mip_chain`], which any thread may make);
    /// only the upload is done here.
    pub fn from_mips(first: &Image, rest: &[Image]) -> Texture2D {
        let ctx = get_context();
        let (w, h) = (first.width as u32, first.height as u32);
        let t = Texture2D::create_with(&ctx.gpu, w, h, false, FilterMode::Linear, 1 + rest.len() as u32);
        for (k, level) in std::iter::once(first).chain(rest).enumerate() {
            t.write_level(&ctx.gpu, k as u32, 0, 0, level.width as u32, level.height as u32, &level.bytes);
        }
        t
    }

    /// [`Texture2D::from_mips`] standing for a picture of `logical` pixels (`first` is it made
    /// smaller: a texture detail that leaves out its finest levels): [`Texture2D::width`],
    /// [`Texture2D::height`] and so every source rectangle and texture coordinate count in the
    /// picture's own pixels, as if the texture were whole.
    pub fn from_mips_as(first: &Image, rest: &[Image], logical: (u32, u32)) -> Texture2D {
        let mut t = Texture2D::from_mips(first, rest);
        if let Some(inner) = Arc::get_mut(&mut t.0) {
            inner.logical = (logical.0.max(1), logical.1.max(1));
        }
        t
    }

    /// Picture pixels a texel of the texture stands for across (1 unless it was made smaller than
    /// its picture: [`Texture2D::from_mips_as`]).
    pub fn reduction(&self) -> f32 {
        self.0.logical.0 as f32 / self.0.width as f32
    }

    /// Its size on the card, in texels (its [`Texture2D::width`] and [`Texture2D::height`] are
    /// the picture's it stands for).
    pub fn texels(&self) -> (u32, u32) {
        (self.0.width, self.0.height)
    }

    /// A `width` x `height` texture of `levels` mipmap levels filtered as `filter`, its pixels
    /// written later ([`Texture2D::write_rows`]): a large picture sent to the card a part a frame.
    pub fn with_levels(width: u32, height: u32, levels: u32, filter: FilterMode) -> Texture2D {
        let ctx = get_context();
        Texture2D::create_with(&ctx.gpu, width, height, false, filter, levels)
    }

    /// Writes `rows` rows of mipmap level `level` from row `y` on (`bytes`: whole rows of the
    /// level's width, four bytes a pixel; [`Texture2D::with_levels`]).
    pub fn write_rows(&self, level: u32, y: u32, rows: u32, bytes: &[u8]) {
        let ctx = get_context();
        let w = (self.0.width >> level).max(1);
        self.write_level(&ctx.gpu, level, 0, y, w, rows, bytes);
    }

    /// About how much of the card it takes: four bytes a pixel, every level of its mipmaps.
    pub fn bytes(&self) -> usize {
        texture_bytes(self.0.width, self.0.height, self.levels())
    }

    /// How many levels the texture has (1 without mipmaps).
    pub fn levels(&self) -> u32 {
        self.0.texture.mip_level_count()
    }

    /// Replaces the whole picture (same size).
    pub fn update(&self, image: &Image) {
        self.update_from_bytes(image.width as u32, image.height as u32, &image.bytes);
    }

    pub fn update_from_bytes(&self, width: u32, height: u32, bytes: &[u8]) {
        self.update_part_bytes(0, 0, width, height, bytes);
    }

    /// Replaces a part of the picture with `image`.
    pub fn update_part(&self, image: &Image, x_offset: i32, y_offset: i32, width: i32, height: i32) {
        self.update_part_bytes(x_offset.max(0) as u32, y_offset.max(0) as u32, width.max(0) as u32, height.max(0) as u32, &image.bytes);
    }

    fn update_part_bytes(&self, x: u32, y: u32, width: u32, height: u32, bytes: &[u8]) {
        let ctx = get_context();
        // Draw calls waiting for the GPU show the picture as it is now.
        if ctx.gl.uses(self) {
            crate::flush();
        }
        if x + width > self.0.width || y + height > self.0.height {
            crate::logging::warn!("[gfx] texture update outside the texture ({x},{y} {width}x{height} in {}x{})", self.0.width, self.0.height);
            return;
        }
        self.write(&ctx.gpu, x, y, width, height, bytes);
    }

    /// Its width in the pixels draw code counts in: the picture's it stands for
    /// ([`Texture2D::from_mips_as`]), else its own.
    pub fn width(&self) -> f32 {
        self.0.logical.0 as f32
    }

    pub fn height(&self) -> f32 {
        self.0.logical.1 as f32
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.width(), self.height())
    }

    pub fn set_filter(&self, filter_mode: FilterMode) {
        self.0.filter.store(filter_mode as u8, Ordering::Relaxed);
    }

    pub fn filter(&self) -> FilterMode {
        if self.0.filter.load(Ordering::Relaxed) == FilterMode::Nearest as u8 {
            FilterMode::Nearest
        } else {
            FilterMode::Linear
        }
    }

    /// How the texture shows past its edges, across (`u`) and down (`v`): clamped to its edge
    /// unless set (a model's texture repeats where its file's sampler says so). Set before the
    /// texture is first drawn: its bind groups keep the sampler they were made with.
    pub fn set_wrap(&self, u: Wrap, v: Wrap) {
        self.0.wrap.store(u as u8 | (v as u8) << 4, Ordering::Relaxed);
    }

    /// How it wraps across and down ([`Texture2D::set_wrap`]).
    pub fn wrap(&self) -> (Wrap, Wrap) {
        let w = self.0.wrap.load(Ordering::Relaxed);
        (Wrap::of(w & 15), Wrap::of(w >> 4))
    }

    /// The same texture (macroquad told apart owning and weak clones; here every clone shares).
    pub fn weak_clone(&self) -> Texture2D {
        self.clone()
    }

    pub(crate) fn bind_group(&self, gpu: &Gpu) -> &wgpu::BindGroup {
        let filter = self.filter();
        self.0.bind[filter as usize].get_or_init(|| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gfx texture"),
                layout: &gpu.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&self.0.view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(gpu.sampler(filter, self.wrap())) },
                ],
            })
        })
    }

    /// Gives the texture its emissive texture (a glTF material's `emissiveTexture` times its
    /// factor, read with the same texture coordinates): the 3D scene adds its colour after the
    /// light, so that part keeps its colour in the dark and in shadow. Set once, before the
    /// texture is first drawn in a scene; later calls change nothing.
    pub fn set_emissive(&self, emissive: Texture2D) {
        let _ = self.0.emissive.set(emissive);
    }

    /// Its emissive texture, if it has one ([`Texture2D::set_emissive`]).
    pub fn emissive(&self) -> Option<&Texture2D> {
        self.0.emissive.get()
    }

    /// The 3D scene's bind group of this texture and its emissive texture (`none`: the clear one
    /// bound when it has none, adding nothing).
    pub(crate) fn scene_bind_group(&self, gpu: &Gpu, none: &Texture2D) -> &wgpu::BindGroup {
        let filter = self.filter();
        self.0.scene_bind[filter as usize].get_or_init(|| {
            let glow = self.emissive().unwrap_or(none);
            // (The emissive texture is read with the same coordinates: it wraps as the colour does.)
            let wrap = self.wrap();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gfx scene texture"),
                layout: &gpu.scene_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&self.0.view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(gpu.sampler(filter, wrap)) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&glow.0.view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(gpu.sampler(glow.filter(), wrap)) },
                ],
            })
        })
    }

    /// A number that is this texture's alone while it lives (its clones share it): a key for
    /// what is kept per texture elsewhere (an editor UI's own handle for it).
    pub fn key(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    /// The texture's view, to show it with other wgpu code (an editor's UI).
    pub fn view(&self) -> &wgpu::TextureView {
        &self.0.view
    }

    /// The wgpu texture itself.
    pub fn raw(&self) -> &wgpu::Texture {
        &self.0.texture
    }

    /// Reads the picture back from the GPU (slow: waits for it), rows in memory order.
    pub fn get_texture_data(&self) -> Image {
        crate::flush();
        let gpu = &get_context().gpu;
        let (w, h) = (self.0.width, self.0.height);
        self.read_buffer(gpu, w, h)
    }

    /// A copy into a buffer, mapped when the GPU is done.
    fn read_buffer(&self, gpu: &Gpu, w: u32, h: u32) -> Image {
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("gfx readback"), size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gfx readback") });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &self.0.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        gpu.queue.submit([enc.finish()]);
        let slice = buffer.slice(..);
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = done.clone();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            if r.is_ok() {
                flag.store(true, Ordering::SeqCst);
            }
        });
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let mut bytes = vec![0u8; (w * h * 4) as usize];
        let data = if done.load(Ordering::SeqCst) { slice.get_mapped_range().ok() } else { None };
        if let Some(data) = data {
            for y in 0..h as usize {
                let at = y * row as usize;
                bytes[y * w as usize * 4..(y + 1) * w as usize * 4].copy_from_slice(&data[at..at + w as usize * 4]);
            }
        } else {
            crate::logging::warn!("[gfx] reading a texture back failed");
        }
        buffer.unmap();
        Image { width: w as u16, height: h as u16, bytes }
    }
}

pub(crate) struct TargetInner {
    /// Render targets are drawn upside down, as OpenGL's were: the engine's cameras and texture
    /// coordinates count on it. The screen is not.
    pub flip: bool,
    /// A layer of the screen ([`layer_target`]): plain drawing keeps its alpha as coverage (each
    /// shape adds its share over what is there), so the picture can be laid over another later.
    pub layer: bool,
}

/// A picture that is drawn into (`Camera2D::render_target`) and then used as a texture.
#[derive(Clone)]
pub struct RenderTarget {
    pub texture: Texture2D,
    pub(crate) inner: Arc<TargetInner>,
}

impl std::fmt::Debug for RenderTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RenderTarget({:?})", self.texture)
    }
}

impl PartialEq for RenderTarget {
    fn eq(&self, other: &Self) -> bool {
        self.texture == other.texture
    }
}

#[derive(Debug, Clone)]
pub struct RenderTargetParams {
    /// Only 1 is supported.
    pub sample_count: i32,
}

impl Default for RenderTargetParams {
    fn default() -> RenderTargetParams {
        RenderTargetParams { sample_count: 1 }
    }
}

pub fn render_target(width: u32, height: u32) -> RenderTarget {
    render_target_ex(width, height, RenderTargetParams::default())
}

pub fn render_target_ex(width: u32, height: u32, _params: RenderTargetParams) -> RenderTarget {
    make_target(&get_context().gpu, width, height, true)
}

pub(crate) fn make_target(gpu: &Gpu, width: u32, height: u32, flip: bool) -> RenderTarget {
    let texture = Texture2D::create(gpu, width, height, true, FilterMode::Linear);
    RenderTarget { texture, inner: Arc::new(TargetInner { flip, layer: false }) }
}

/// A layer of the screen: a picture of `width` x `height` pixels drawn into as the screen is (not
/// upside down), its plain drawing premultiplied with its alpha as coverage,
/// to be laid over another picture later. Draw into it with [`set_screen_target`].
pub fn layer_target(width: u32, height: u32) -> RenderTarget {
    let t = make_target(&get_context().gpu, width, height, false);
    RenderTarget { texture: t.texture, inner: Arc::new(TargetInner { flip: false, layer: true }) }
}

/// From now on what is drawn for the screen (a camera without a render target, the default camera)
/// goes into `target` instead (`None`: the screen again), without sending anything to the GPU.
pub fn set_screen_target(target: Option<RenderTarget>) {
    get_context().gl.set_screen_target(target);
}

/// What "the screen" is: a picture of its own, with the scale between its pixels and the points the
/// engine lays things out in. The window copies it to its surface; an editor shows it in a panel.
pub struct Screen {
    pub(crate) target: RenderTarget,
    dpi: f32,
    /// The interface's scale on top of `dpi` ([`crate::window::set_ui_scale`]).
    pub(crate) ui: f32,
}

impl Screen {
    /// A screen of `width` × `height` pixels; `dpi_scale` pixels make one point of `screen_width()`.
    pub fn new(width: u32, height: u32, dpi_scale: f32) -> Screen {
        Screen::new_with(&get_context().gpu, width, height, dpi_scale)
    }

    pub(crate) fn new_with(gpu: &Gpu, width: u32, height: u32, dpi_scale: f32) -> Screen {
        Screen { target: make_target(gpu, width, height, false), dpi: if dpi_scale > 0.0 { dpi_scale } else { 1.0 }, ui: 1.0 }
    }

    /// Changes the size (a new, empty picture) when it differs.
    pub fn resize(&mut self, width: u32, height: u32, dpi_scale: f32) {
        let (width, height) = (width.max(1), height.max(1));
        if self.target.texture.0.width != width || self.target.texture.0.height != height {
            self.target = make_target(&get_context().gpu, width, height, false);
        }
        if dpi_scale > 0.0 {
            self.dpi = dpi_scale;
        }
    }

    /// The picture, top row first.
    pub fn texture(&self) -> &Texture2D {
        &self.target.texture
    }

    /// Size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.target.texture.0.width, self.target.texture.0.height)
    }

    /// Pixels per point: the screen's own scale times the interface's ([`Screen::ui_scale`]).
    pub fn dpi_scale(&self) -> f32 {
        self.dpi * self.ui
    }

    /// The interface's scale (1 = none): what [`crate::window::set_ui_scale`] set.
    pub fn ui_scale(&self) -> f32 {
        self.ui
    }

    /// Size in points: what `screen_width()` / `screen_height()` answer.
    pub fn logical_size(&self) -> (f32, f32) {
        let k = self.dpi_scale();
        (self.target.texture.0.width as f32 / k, self.target.texture.0.height as f32 / k)
    }
}

/// The screen as a picture, **bottom row first** (as macroquad's was; [`Image::export_png`] turns
/// it upright).
pub fn get_screen_data() -> Image {
    let mut img = get_context().screen.target.texture.clone().get_texture_data();
    let row = img.width as usize * 4;
    let mut flipped = Vec::with_capacity(img.bytes.len());
    for y in (0..img.height as usize).rev() {
        flipped.extend_from_slice(&img.bytes[y * row..(y + 1) * row]);
    }
    img.bytes = flipped;
    img
}

#[derive(Debug, Clone)]
pub struct DrawTextureParams {
    pub dest_size: Option<Vec2>,
    /// Part of the texture to draw, in pixels. `None`: all of it.
    pub source: Option<Rect>,
    /// Rotation in radians.
    pub rotation: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// The point the rotation turns around, in screen space. `None`: the middle.
    pub pivot: Option<Vec2>,
}

impl Default for DrawTextureParams {
    fn default() -> DrawTextureParams {
        DrawTextureParams { dest_size: None, source: None, rotation: 0., pivot: None, flip_x: false, flip_y: false }
    }
}

pub fn draw_texture(texture: &Texture2D, x: f32, y: f32, color: Color) {
    draw_texture_ex(texture, x, y, color, Default::default());
}

pub fn draw_texture_ex(texture: &Texture2D, x: f32, y: f32, color: Color, params: DrawTextureParams) {
    let context = get_context();
    let [width, height] = texture.size().to_array();
    let Rect { x: sx, y: sy, w: sw, h: sh } = params.source.unwrap_or(Rect { x: 0., y: 0., w: width, h: height });
    let (mut w, mut h) = match params.dest_size {
        Some(dst) => (dst.x, dst.y),
        _ => (sw, sh),
    };
    let (mut x, mut y) = (x, y);
    if params.flip_x {
        x += w;
        w = -w;
    }
    if params.flip_y {
        y += h;
        h = -h;
    }
    let pivot = params.pivot.unwrap_or(vec2(x + w / 2., y + h / 2.));
    let m = pivot;
    let p = [vec2(x, y) - pivot, vec2(x + w, y) - pivot, vec2(x + w, y + h) - pivot, vec2(x, y + h) - pivot];
    let r = params.rotation;
    let (sin, cos) = (r.sin(), r.cos());
    let p = p.map(|p| vec2(p.x * cos - p.y * sin, p.x * sin + p.y * cos) + m);
    #[rustfmt::skip]
    let vertices = [
        Vertex::new(p[0].x, p[0].y, 0.,  sx      /width,  sy      /height, color),
        Vertex::new(p[1].x, p[1].y, 0., (sx + sw)/width,  sy      /height, color),
        Vertex::new(p[2].x, p[2].y, 0., (sx + sw)/width, (sy + sh)/height, color),
        Vertex::new(p[3].x, p[3].y, 0.,  sx      /width, (sy + sh)/height, color),
    ];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    context.gl.texture(Some(texture));
    context.gl.draw_mode(DrawMode::Triangles);
    context.gl.geometry(&vertices, &indices);
}

/// The filter new textures get (`Conf::default_filter_mode` at the start).
pub fn set_default_filter_mode(filter: FilterMode) {
    get_context().default_filter_mode = filter;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A texture's bytes are four a pixel, every mipmap level counted (each half the last, at
    /// least one pixel).
    #[test]
    fn texture_bytes_count_every_level() {
        assert_eq!(texture_bytes(256, 128, 1), 256 * 128 * 4);
        assert_eq!(texture_bytes(4, 2, 3), (8 + 2 + 1) * 4);
        assert_eq!(texture_bytes(0, 0, 0), 4, "a texture is at least a pixel");
    }

    /// A mipmap chain halves down to the levels asked for, no further than 1 x 1, each level the
    /// last one's half.
    #[test]
    fn a_mip_chain_halves_each_level() {
        let img = Image { bytes: (0..8 * 4 * 4).map(|i| (i * 7 % 251) as u8).collect(), width: 8, height: 4 };
        let chain = img.mip_chain(6);
        assert_eq!(chain.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(), [(8, 4), (4, 2), (2, 1), (1, 1)]);
        assert_eq!(img.mip_chain_len(6), 4);
        assert_eq!(img.mip_chain(2).len(), 2);
        assert_eq!(chain[0].bytes, img.bytes);
        for k in 1..chain.len() {
            assert_eq!(chain[k].bytes, chain[k - 1].half().bytes);
        }
    }

    /// Halving as it is defined, one pixel after the other on one thread (as it was before bands).
    fn half_plainly(img: &Image) -> Image {
        let (w, h) = (img.width as usize, img.height as usize);
        let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
        let mut bytes = vec![0u8; hw * hh * 4];
        for y in 0..hh {
            for x in 0..hw {
                let (mut rgb, mut a, mut plain, mut n) = ([0u32; 3], 0u32, [0u32; 3], 0u32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                    let p = &img.bytes[(sy * w + sx) * 4..(sy * w + sx) * 4 + 4];
                    for c in 0..3 {
                        rgb[c] += p[c] as u32 * p[3] as u32;
                        plain[c] += p[c] as u32;
                    }
                    a += p[3] as u32;
                    n += 1;
                }
                let o = (y * hw + x) * 4;
                for c in 0..3 {
                    bytes[o + c] = rgb[c].checked_div(a).unwrap_or(plain[c] / n) as u8;
                }
                bytes[o + 3] = (a / n) as u8;
            }
        }
        Image { bytes, width: hw as u16, height: hh as u16 }
    }

    /// Halving in bands on threads gives the plain halving's bytes, and `mips` the chain's levels
    /// after the first, over sizes small and large, odd ones, one pixel wide or tall, clear parts.
    #[test]
    fn mips_by_bands_are_the_plain_chain() {
        let mut seed = 777u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 8
        };
        let mut sizes: Vec<(u16, u16)> = vec![(1, 1), (1, 7), (9, 1), (2, 2), (3, 5), (1, 1200), (1300, 1), (513, 512), (1031, 777), (2048, 600)];
        for _ in 0..6 {
            sizes.push((1 + (next() % 1400) as u16, 1 + (next() % 900) as u16));
        }
        for (w, h) in sizes {
            let bytes: Vec<u8> = (0..w as usize * h as usize).flat_map(|i| {
                let v = next();
                // (A third clear, some of those with colour left in them.)
                let a = if v % 3 == 0 { 0 } else { (v >> 4) as u8 };
                [(v >> 8) as u8, (v >> 12) as u8, (v >> 16) as u8, if i % 17 == 0 { 255 } else { a }]
            }).collect();
            let img = Image { bytes, width: w, height: h };
            let plain = half_plainly(&img);
            let half = img.half();
            assert_eq!((half.width, half.height), (plain.width, plain.height), "{w}x{h}");
            assert!(half.bytes == plain.bytes, "{w}x{h}: half differs");
            let chain = img.mip_chain(4);
            let mips = img.mips(4);
            assert_eq!(mips.len() + 1, chain.len(), "{w}x{h}");
            for (k, m) in mips.iter().enumerate() {
                let want = if k == 0 { plain.clone() } else { half_plainly(&mips[k - 1]) };
                assert!(m.bytes == chain[k + 1].bytes && m.bytes == want.bytes, "{w}x{h}: level {} differs", k + 1);
            }
        }
    }

    /// Bleeding as it is defined: every pass walks the whole picture, and a clear pixel beside
    /// coloured ones takes their mean.
    fn bleed_plainly(img: &mut Image, passes: u32) {
        let (w, h) = (img.width as usize, img.height as usize);
        let mut solid: Vec<bool> = img.bytes.as_chunks::<4>().0.iter().map(|p| p[3] > 0).collect();
        for _ in 0..passes {
            let mut add = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    if solid[y * w + x] {
                        continue;
                    }
                    let (mut sum, mut n) = ([0u32; 3], 0u32);
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 || !solid[ny as usize * w + nx as usize] {
                            continue;
                        }
                        let k = (ny as usize * w + nx as usize) * 4;
                        for c in 0..3 {
                            sum[c] += img.bytes[k + c] as u32;
                        }
                        n += 1;
                    }
                    if let (Some(r), Some(g), Some(b)) = (sum[0].checked_div(n), sum[1].checked_div(n), sum[2].checked_div(n)) {
                        add.push((y * w + x, [r as u8, g as u8, b as u8]));
                    }
                }
            }
            for (i, c) in add {
                img.bytes[i * 4..i * 4 + 3].copy_from_slice(&c);
                solid[i] = true;
            }
        }
    }

    /// The quick bleed (only the pixels beside the last pass's) gives the plain one's picture,
    /// byte for byte: scattered shapes, wide clear parts, the picture's edges.
    #[test]
    fn bleeding_walks_less_and_gives_the_same_picture() {
        let (w, h) = (61usize, 47usize);
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as u8
        };
        let mut bytes = vec![0u8; w * h * 4];
        for (i, p) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            // Blobs on a clear ground, one of them at the corner; clear pixels keep a colour too.
            let solid = (x / 9 + y / 7) % 4 == 0 && next() > 40;
            p.copy_from_slice(&[next(), next(), next(), if solid { next().max(1) } else { 0 }]);
        }
        for passes in [0, 1, 2, 4, 9] {
            let mut quick = Image { bytes: bytes.clone(), width: w as u16, height: h as u16 };
            let mut plain = quick.clone();
            quick.bleed(passes);
            bleed_plainly(&mut plain, passes);
            assert!(quick.bytes == plain.bytes, "{passes} passes differ");
        }
        let mut clear = Image { bytes: [7u8, 7, 7, 0].repeat(12), width: 4, height: 3 };
        clear.bleed(3);
        assert_eq!(clear.bytes, [7u8, 7, 7, 0].repeat(12));
    }

    /// Images are made anywhere (loading decodes them on worker threads), textures only where the
    /// graphics context is: a worker that tries is stopped, never racing the frame for the device.
    /// A texture made smaller than its picture counts in the picture's pixels (draw code's source
    /// rectangles stay right) and takes the card's memory of its own size; one written in bands of
    /// rows reads back as the picture. Skipped without a graphics adapter, unless
    /// `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_texture_stands_for_its_picture_and_takes_rows() {
        let made = std::thread::spawn(|| {
            crate::init_headless(16, 16)?;
            let small = Image::gen_image_color(4, 2, Color::new(1.0, 0.0, 0.0, 1.0));
            let t = Texture2D::from_mips_as(&small, &small.mips(2), (16, 8));
            let plain = Texture2D::from_mips(&small, &[]);
            let picture = Image { bytes: (0..6 * 5 * 4).map(|i| (i * 13 % 251) as u8).collect(), width: 6, height: 5 };
            let banded = Texture2D::with_levels(6, 5, 1, FilterMode::Nearest);
            banded.write_rows(0, 0, 2, &picture.bytes[..2 * 6 * 4]);
            banded.write_rows(0, 2, 3, &picture.bytes[2 * 6 * 4..]);
            crate::begin_frame();
            crate::end_frame();
            Ok::<_, Error>(((t.width(), t.height(), t.reduction(), t.texels(), t.bytes()), (plain.width(), plain.reduction()), banded.get_texture_data().bytes == picture.bytes))
        })
        .join()
        .unwrap();
        match made {
            Ok((reduced, plain, banded)) => {
                assert_eq!(reduced, (16.0, 8.0, 4.0, (4, 2), texture_bytes(4, 2, 2)));
                assert_eq!(plain, (4.0, 1.0));
                assert!(banded, "the rows written in two bands read back as the picture");
            }
            Err(e) => {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
            }
        }
    }

    #[test]
    fn a_pictures_size_is_read_without_its_pixels() {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(7, 3).write_to(&mut file, image::ImageFormat::Png).unwrap();
        let file = file.into_inner();
        assert_eq!(Image::size_in_file(&file).unwrap(), (7, 3));
        assert!(Image::size_in_file(b"not a picture").is_err());
    }

    #[test]
    fn a_worker_thread_makes_images_but_no_textures() {
        let made = std::thread::spawn(|| Image::gen_image_color(2, 2, Color::new(1.0, 0.0, 0.0, 1.0))).join().expect("an image on a worker");
        assert_eq!(made.bytes.len(), 16);
        let texture = std::thread::spawn(move || Texture2D::from_image(&made)).join();
        assert!(texture.is_err(), "a texture made off the thread that has the graphics context");
    }
}
