//! Rendering helpers shared by the game and the editor.
//!
//! The painted ground is drawn by [`ground::GroundRenderer`], textures by [`Assets`]. When zoomed
//! far out, an [`Overview`] texture with one pixel per tile stands in for the map (minimaps,
//! the editor), so even a 1024x1024 map renders fast.

pub mod interior;
pub mod icons;
pub mod iso;
pub mod character;
pub mod chasm;
pub mod detail;
pub mod fish;
pub mod grade;
pub mod ground;
pub mod keptground;
pub mod lighting;
pub mod loading;
pub mod model;
pub mod recolor;
pub mod shared;
pub mod texturedetail;
pub mod sketch;
pub mod cloth;
pub mod moving;
pub mod sway;
pub mod parallax;
pub mod scene3d;
pub mod water;
pub mod weather;

/// Lets go of what the renderer keeps on the graphics device between frames on this thread (the
/// 3D scene, its layers and the models' shapes, the water's pictures, the lit panes' materials);
/// [`crate::runtime::release_graphics`] with the runtime's.
pub(crate) fn release() {
    scene3d::release();
    water::release();
    lighting::release();
}

use std::collections::HashMap;

use gfx::prelude::*;

use crate::defs::TextureRef;
use crate::map::Map;
use crate::project::Project;

/// A sheet's picture: on the graphics card and in memory. Shared by the sheets of the same file
/// loaded in this process ([`shared`]): the editor's and its play-test's.
pub struct SheetPicture {
    /// Its texture ([`SheetPicture::texture`]): made when the sheet is loaded, or for a sheet the
    /// game draws only in rare cases ([`texturedetail::sort`]) when first drawn.
    texture: std::sync::OnceLock<Texture2D>,
    /// The picture in memory: the editor's and its play-test's. The game's own binary lets go of it
    /// once the texture is made ([`Assets::load_for_game`]), but for the sheets of buildings' doors
    /// and windows (lit from inside at night, [`Assets::lit_sheet`]).
    pub image: Option<Image>,
    /// The picture's size in pixels (kept when the image is let go of).
    pub width: u16,
    pub height: u16,
    /// Which of its pixels are drawn, in place of the image let go of for a sheet a prop can show
    /// (the see-through cover asks it every frame: [`Assets::prop_cover`]).
    pub cover: Option<scene3d::AlphaMask>,
    /// Its file (read again for what is rarely wanted: [`Assets::smooth_copy`]).
    pub path: std::path::PathBuf,
    /// Image pixels per world pixel ([`crate::defs::TextureDef::scale`]: it has mipmaps from 2 on).
    pub scale: u32,
    /// How its texture follows the texture detail ([`texturedetail::Follows`]): a picture drawn on
    /// the map leaves out the finest levels the view never shows; any other is whole.
    pub follows: Option<texturedetail::Follows>,
}

impl SheetPicture {
    /// Its texture, made now when it wasn't yet (a sheet the game draws only in rare cases,
    /// [`texturedetail::sort`]: from its picture in memory or its file, in this frame).
    pub fn texture(&self) -> &Texture2D {
        self.texture.get_or_init(|| texturedetail::made_now(self))
    }

    /// Its texture when it is made (nothing made here).
    pub fn texture_made(&self) -> Option<&Texture2D> {
        self.texture.get()
    }
}

/// What the game's own binary keeps in memory of a sheet's picture once its texture is made
/// ([`SheetPicture::image`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keep {
    /// The image (the editor, its play-test, a sheet of doors and windows).
    Image,
    /// Which pixels are drawn (a sheet a prop can show).
    Mask,
    /// Its size only.
    Size,
}

/// What of each sheet's picture is kept in memory (`None` = everything: the editor and its
/// play-test, whose pictures are shared and read by its workshops).
fn keeps(db: &crate::defs::Database, game: bool) -> Option<std::collections::HashMap<&str, Keep>> {
    if !game || shared::enabled() {
        return None;
    }
    let mut keep = std::collections::HashMap::new();
    for p in &db.props {
        for k in 0..=p.states.len() {
            let sheet = p.state_look(k).0.texture.as_str();
            if !sheet.is_empty() {
                keep.insert(sheet, Keep::Mask);
            }
        }
    }
    // (Doors and windows go after the props: their pictures are lit from the image.)
    for o in db.props.iter().filter_map(|p| p.building.as_ref()).flat_map(|b| &b.openings) {
        keep.insert(o.picture.texture.as_str(), Keep::Image);
    }
    Some(keep)
}

/// The box a model `height` world pixels high on a hitbox of `w` x `h` takes on the screen in the
/// isometric view, round the middle of its footprint (upright coordinates: `y` down).
fn model_box(w: f32, h: f32, height: f32) -> Rect {
    let (half, below) = ((w + h) / (2.0 * iso::UPRIGHT), (w + h) / (4.0 * iso::UPRIGHT));
    let above = height * 30f32.to_radians().cos() + below;
    Rect::new(-half, -above, 2.0 * half, above + below)
}

/// A sheet: its picture (`texture`, `image` through it) cut into frames.
pub struct SheetTex {
    picture: std::sync::Arc<SheetPicture>,
    /// Frame size in image pixels (where frames are cut).
    pub frame_w: f32,
    pub frame_h: f32,
    pub columns: u32,
    pub count: u32,
    /// Image pixels per world pixel (`TextureDef::scale`): frames are drawn at their size divided by it.
    pub scale: f32,
}

impl std::ops::Deref for SheetTex {
    type Target = SheetPicture;
    fn deref(&self) -> &SheetPicture {
        &self.picture
    }
}

impl SheetTex {
    /// A frame's size in the world (pixels at the 32-px tile size).
    pub fn world_size(&self) -> Vec2 {
        vec2(self.frame_w, self.frame_h) / self.scale
    }

    /// The world size of a source rectangle of the image.
    pub fn world_of(&self, src: Rect) -> Vec2 {
        src.size() / self.scale
    }

    pub fn src_rect(&self, frame: u32) -> Rect {
        let c = frame % self.columns.max(1);
        let r = frame / self.columns.max(1);
        Rect::new(c as f32 * self.frame_w, r as f32 * self.frame_h, self.frame_w, self.frame_h)
    }

    /// Source rect of a `w × h` cell block whose top-left cell is `frame`.
    pub fn region(&self, frame: u32, w: u32, h: u32) -> Rect {
        let r = self.src_rect(frame);
        Rect::new(r.x, r.y, self.frame_w * w.max(1) as f32, self.frame_h * h.max(1) as f32)
    }
}

// (The same file as one loaded in this process, unchanged: its picture is taken.)
static PICTURES: shared::Cache<shared::Stamp, SheetPicture> = shared::Cache::new();

/// A sheet's picture loaded in this process from the same file, unchanged ([`shared`]).
fn shared_picture(project: &Project, def: &crate::defs::TextureDef) -> Option<std::sync::Arc<SheetPicture>> {
    let path = project.path(&def.image);
    shared::stamp(&path).and_then(|st| PICTURES.get(&path.to_string_lossy(), &st))
}

/// Sheet `def`'s picture with only its size read from its file, its texture made when first drawn
/// ([`loading::only_asked`]). None when its size can't be read: decoding it says why.
fn waiting_picture(project: &Project, def: &crate::defs::TextureDef, follows: Option<f32>) -> Option<std::sync::Arc<SheetPicture>> {
    let path = project.path(&def.image);
    let (width, height) = Image::size_in_file(&crate::sys::read(&path).ok()?).ok()?;
    let follows = follows.map(|t| texturedetail::Follows::of(t, def, width as u32, height as u32));
    Some(std::sync::Arc::new(SheetPicture { texture: Default::default(), image: None, width, height, cover: None, path, scale: def.scale, follows }))
}

/// A sheet's image read and cut into frames as its definition says.
fn sheet_tex(project: &Project, def: &crate::defs::TextureDef, errors: &mut Vec<String>) -> SheetTex {
    let decoded = match shared_picture(project, def) {
        Some(p) => Ok(p),
        None => Err(decode_image(project, &def.image)),
    };
    sheet_from(project, def, decoded, (Keep::Image, None), (None, false), errors)
}

/// A sheet from its picture taken from another owner, or its image decoded (on any thread) and
/// made into a texture here (the main thread), keeping in memory what `keep` says (with the mask
/// of drawn pixels made beside the decoding, for [`Keep::Mask`]).
/// `follows`: its texels per world pixel when its texture follows the texture detail (a picture
/// drawn on the map, [`texturedetail::Follows`]); `later`: its texture is made when first drawn
/// ([`texturedetail::sort`]).
fn sheet_from(project: &Project, def: &crate::defs::TextureDef, decoded: Result<std::sync::Arc<SheetPicture>, Result<Image, String>>, keep: (Keep, Option<scene3d::AlphaMask>), (follows, later): (Option<f32>, bool), errors: &mut Vec<String>) -> SheetTex {
    let picture = match decoded {
        Ok(p) => p,
        Err(image) => {
            let path = project.path(&def.image);
            let ok = image.is_ok();
            let image = image.unwrap_or_else(|e| {
                errors.push(e);
                placeholder(64, 64)
            });
            let follows = follows.filter(|_| ok).map(|t| texturedetail::Follows::of(t, def, image.width as u32, image.height as u32));
            let texture = std::sync::OnceLock::new();
            if !(later && ok) {
                let _ = texture.set(texturedetail::texture_at(&image, def.scale, follows.map_or(0, |f| f.skip(detail::plan()))));
            }
            let (width, height) = (image.width, image.height);
            let (image, cover) = match keep {
                (Keep::Image, _) => (Some(image), None),
                (Keep::Mask, mask) => (None, Some(mask.unwrap_or_else(|| scene3d::AlphaMask::of(&image)))),
                (Keep::Size, _) => (None, None),
            };
            let p = std::sync::Arc::new(SheetPicture { texture, image, width, height, cover, path: path.clone(), scale: def.scale, follows });
            // (A file that didn't load is read again: its error is said each time.)
            if let (Some(st), true) = (shared::stamp(&path), ok) {
                PICTURES.put(&path.to_string_lossy(), st, &p);
            }
            p
        }
    };
    let (fw, fh) = (def.frame_w.max(1), def.frame_h.max(1));
    let columns = (picture.width as u32 / fw).max(1);
    let rows = (picture.height as u32 / fh).max(1);
    SheetTex { picture, frame_w: fw as f32, frame_h: fh as f32, columns, count: columns * rows, scale: def.scale.clamp(1, crate::defs::SHEET_SCALE_MAX) as f32 }
}

pub struct Assets {
    pub tile_size: f32,
    pub sheets: HashMap<String, SheetTex>,
    /// Ground materials' textures (CPU images: the ground renderer packs them into an atlas)
    /// and their average colours (overviews).
    pub materials: HashMap<String, std::sync::Arc<Image>>,
    pub material_colors: HashMap<String, Color>,
    /// Animation frames of each material's texture (side by side; 1 = still): pictures of a
    /// material show the first.
    pub material_frames: HashMap<String, u32>,
    /// The materials' second textures and detail pictures ([`crate::ground::MaterialDef::second_texture`],
    /// `detail`), by their files (the ground renderer packs them into its atlas too), and the chasms'
    /// wall pictures (`wall_texture`: [`chasm`]).
    pub ground_pictures: HashMap<String, std::sync::Arc<Image>>,
    /// The files of the ground's pictures the game let go of (read again for an atlas:
    /// [`Assets::let_go_of_ground_pictures`]); none in the editor.
    pub ground_files: std::sync::Arc<ground::GroundFiles>,
    /// Changes with every load (renderers rebuild what they made from the images).
    pub generation: u64,
    pub errors: Vec<String>,
    /// 3D character models and their rendered poses.
    pub models: model::Models,
    /// Sheets with windows in them as lit from inside ([`Assets::draw_lit_windows`]), made when
    /// first drawn.
    pub lit_sheets: std::cell::RefCell<HashMap<String, Option<Texture2D>>>,
    /// The sheets' textures made again for another texture detail ([`texturedetail`]).
    pub sheet_detail: texturedetail::SheetDetail,
    /// The definitions' icons, packed ([`icons`]).
    pub icons: icons::Icons,
    /// The models of props that didn't load, a plain box drawn for them: said once each
    /// ([`Assets::draw_prop`]).
    pub stand_ins: std::cell::RefCell<std::collections::HashSet<String>>,
    /// How far out what hangs on houses' walls is drawn, by where it hangs ([`Assets::hung_feet`]).
    pub hung: std::cell::RefCell<HashMap<HungKey, f32>>,
}

/// The house (its seed), the place on its wall, whether that is an east wall, and what hangs there: half its width, its lowest
/// and its highest point (bits).
pub type HungKey = (u32, [i32; 2], bool, [u32; 3]);

/// The colours chosen for a sheet's colour features, in feature order (`None` = as drawn).
pub type Colors = [Option<[u8; 3]>];

/// A sheet with its features' colours (cache key).
pub type ColorKey = (String, Vec<Option<[u8; 3]>>);

/// Magenta/black checkerboard used when an image is missing.
fn placeholder(w: u16, h: u16) -> Image {
    let mut img = Image::gen_image_color(w, h, MAGENTA);
    for y in 0..h as u32 {
        for x in 0..w as u32 {
            if ((x / 4) + (y / 4)) % 2 == 0 {
                img.set_pixel(x, y, BLACK);
            }
        }
    }
    img
}

fn load_image(project: &Project, rel: &str, errors: &mut Vec<String>) -> Image {
    decode_image(project, rel).unwrap_or_else(|e| {
        errors.push(e);
        placeholder(64, 64)
    })
}

/// A project picture read and decoded (any thread); the error names the file. Its clear pixels
/// take the colour beside them ([`Image::bleed`]): pictures are drawn filtered.
fn decode_image(project: &Project, rel: &str) -> Result<Image, String> {
    decode_file(&project.path(rel))
}

/// [`decode_image`] of the file at `path`.
fn decode_file(path: &std::path::Path) -> Result<Image, String> {
    crate::sys::read(path)
        .map_err(|e| e.to_string())
        .and_then(|b| Image::from_file_with_format(&b, None).map_err(|e| e.to_string()))
        .map(|mut img| {
            img.bleed(2);
            img
        })
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// A picture on the graphics card, filtered linearly (drawn at any size without a pixel grid).
fn texture(img: &Image) -> Texture2D {
    let t = Texture2D::from_image(img);
    t.set_filter(FilterMode::Linear);
    t
}

/// A sheet's picture on the graphics card: [`texture`], with a few mipmaps when it is drawn smaller
/// than it is (`scale`: image pixels per world pixel, the high-resolution pictures; few, so frames
/// side by side don't run into each other).
fn sheet_texture(img: &Image, scale: u32) -> Texture2D {
    if scale >= 2 {
        Texture2D::from_image_mipmapped(img, texturedetail::SHEET_LEVELS)
    } else {
        texture(img)
    }
}

fn average_color(img: &Image, r: Rect) -> Color {
    let (mut acc, mut n) = ([0f32; 3], 0f32);
    for y in r.y as u32..(r.y + r.h) as u32 {
        for x in r.x as u32..(r.x + r.w) as u32 {
            if x >= img.width as u32 || y >= img.height as u32 {
                continue;
            }
            let c = img.get_pixel(x, y);
            if c.a > 0.1 {
                acc[0] += c.r;
                acc[1] += c.g;
                acc[2] += c.b;
                n += 1.0;
            }
        }
    }
    if n == 0.0 {
        Color::new(0.0, 0.0, 0.0, 0.0)
    } else {
        Color::new(acc[0] / n, acc[1] / n, acc[2] / n, 1.0)
    }
}

/// How dark the contact shadow under a 3D prop is.
const CONTACT_SHADOW: f32 = 0.45;
/// An item lying on the ground is pointed at in a box at least this many tiles wide (three
/// quarters of that high) around its middle, however small it is.
pub const ITEM_HIT: f32 = 0.75;
/// How far north of its feet (the bottom middle of its place, as a hitbox's) an item on the
/// ground lies, in tiles: the middle of its place, three quarters of a tile square.
pub const ITEM_LIFT: f32 = 0.375;
/// How far out from its wall a lit pane is marked in the 3D scene (world pixels): in front of the
/// model's own pane (a hair out from the wall), not so far that a figure against the wall is
/// behind it.
const PANE_OUT: f32 = 1.5;

/// The corners of a pane (its bottom left, bottom right and top left one in the world) where the view shows them: the ground
/// points the camera shows there, bottom left, bottom right, top right, top left.
fn pane_seen([a, b, d]: [Vec3; 3]) -> [Vec2; 4] {
    [a, b, b + d - a, d].map(|c| vec2(c.x, c.z) - Vec2::splat(c.y * crate::building::LIFT))
}

impl Assets {
    /// What the loaded pictures and models hold, for `RUSTPG_PERF`'s memory lines: `sheets=N
    /// sheets_cpu_mb=N sheets_gpu_mb=N materials_mb=N` and [`model::Models::held`] (estimates: a
    /// sheet's picture is kept as an image and as a texture, a picture several sheets share once;
    /// the sheets' windows lit from inside are textures too; the ground materials' pictures and
    /// their second textures and details are images, packed into the ground's atlas).
    pub fn held(&self) -> String {
        let mb = crate::perf::mb;
        let mut seen = std::collections::HashSet::new();
        let (mut cpu, mut gpu) = (0usize, 0usize);
        let (mut unmade, mut map) = (0usize, 0usize);
        for s in self.sheets.values().filter(|s| seen.insert(std::sync::Arc::as_ptr(&s.picture))) {
            cpu += s.image.as_ref().map_or(0, |i| i.bytes.len()) + s.cover.as_ref().map_or(0, |m| m.bytes());
            match s.texture_made() {
                Some(t) => {
                    gpu += t.bytes();
                    map += if s.follows.is_some() { t.bytes() } else { 0 };
                }
                None => unmade += 1,
            }
        }
        gpu += self.lit_sheets.borrow().values().flatten().map(|t| t.bytes()).sum::<usize>();
        let (icons_gpu, icons_cpu) = self.icons.bytes();
        (gpu, cpu) = (gpu + icons_gpu, cpu + icons_cpu);
        let materials: usize = self.materials.values().chain(self.ground_pictures.values()).map(|i| i.bytes.len()).sum();
        format!("sheets={} sheets_cpu_mb={:.0} sheets_gpu_mb={:.0} sheets_map_gpu_mb={:.0} sheets_unmade={unmade} materials_mb={:.0} {}", self.sheets.len(), mb(cpu), mb(gpu), mb(map), mb(materials), self.models.held())
    }

    /// No images (tests).
    pub fn empty(tile_size: f32) -> Assets {
        Assets { tile_size, sheets: HashMap::new(), materials: HashMap::new(), material_colors: HashMap::new(), material_frames: HashMap::new(), ground_pictures: HashMap::new(), ground_files: Default::default(), generation: 0, errors: Vec::new(), models: model::Models::default(), lit_sheets: Default::default(), sheet_detail: Default::default(), icons: Default::default(), stand_ins: Default::default(), hung: Default::default() }
    }

    /// Loads all textures, material images and 3D models (the editor: every model, side by
    /// side on the cores). Needs a graphics context on this thread (textures are made here).
    pub fn load(project: &Project) -> Assets {
        Assets::load_with(project, false, || model::Models::load_shared(&project.db, &|rel| crate::sys::read(&project.path(rel)), &|rel| shared::stamp(&project.path(rel))), &mut |_| {})
    }

    /// [`Assets::load`] with the 3D models loaded when they are first asked for (the editor:
    /// [`model::Models::on_demand`]), what `first` names side by side at once (a set loaded again
    /// asks for what the one before had loaded). The pictures are loaded and kept as by
    /// [`Assets::load`].
    pub fn load_on_demand(project: &Project, first: &[model::Need]) -> Assets {
        let root = project.root.clone();
        let read: model::Reader = std::sync::Arc::new(move |rel: &str| crate::sys::read(&root.join(rel)));
        let root = project.root.clone();
        let stamp: model::Stamper = std::sync::Arc::new(move |rel: &str| shared::stamp(&root.join(rel)));
        Assets::load_with(
            project,
            false,
            || {
                let m = model::Models::on_demand(&project.db, read, stamp);
                if !first.is_empty() {
                    m.need(first);
                }
                m
            },
            &mut |_| {},
        )
    }

    /// [`Assets::load`] for the game: 3D models on demand ([`model::Models::lazy`]), what `first`
    /// names (the first map's needs) before the game starts, the rest beside the frame.
    pub fn load_for_game(project: &Project, first: &[model::Need]) -> Assets {
        Self::load_for_game_with(project, first, &mut |_| {})
    }

    /// [`Assets::load_for_game`], `materials_loaded` called as soon as the ground's pictures are
    /// (before the textures and the models: the first map's ground atlas is made beside them).
    pub fn load_for_game_with(project: &Project, first: &[model::Need], materials_loaded: &mut dyn FnMut(&Assets)) -> Assets {
        let root = project.root.clone();
        let read: model::Reader = std::sync::Arc::new(move |rel: &str| crate::sys::read(&root.join(rel)));
        let root = project.root.clone();
        let stamp: model::Stamper = std::sync::Arc::new(move |rel: &str| shared::stamp(&root.join(rel)));
        Assets::load_with(project, true, || model::Models::lazy(&project.db, read, stamp, first), materials_loaded)
    }

    /// Loads the pictures and models (`game`: for the game, which keeps in memory only what it
    /// reads of them again, [`keeps`]).
    fn load_with(project: &Project, game: bool, models: impl FnOnce() -> model::Models, materials_loaded: &mut dyn FnMut(&Assets)) -> Assets {
        let ts = crate::project::TILE_SIZE as f32;
        let mut errors = Vec::new();
        let mut watch = crate::perf::Watch::start();
        let threads = crate::threads::threads_now();
        let mut materials = HashMap::new();
        let mut material_colors = HashMap::new();
        let mut material_frames = HashMap::new();
        // The game's own binary keeps the materials' average colours between its starts: it decodes here only the pictures
        // that are new or changed ([`keptground`]); where the others are is all their atlases need.
        let mut kept = keeps(&project.db, game).map(|_| keptground::KeptGround::open(&project.root));
        let mut ground_files = ground::GroundFiles::default();
        let mut textured: Vec<&crate::ground::MaterialDef> = project.db.materials.iter().filter(|d| !d.texture.is_empty()).collect();
        textured.retain(|d| match kept.as_ref().and_then(|k| k.color(&d.texture, d.frames.max(1) as u32)) {
            Some([r, g, b, a]) => {
                material_colors.insert(d.id.clone(), Color::new(r, g, b, a));
                material_frames.insert(d.id.clone(), d.frames.max(1) as u32);
                ground_files.materials.insert(d.id.clone(), project.path(&d.texture));
                false
            }
            None => true,
        });
        // (Each file as it was before it is read: one changed in between is read again at the next start.)
        let stamps: Vec<_> = textured.iter().map(|d| kept.as_ref().and_then(|k| k.stamp(&d.texture))).collect();
        let decoded = crate::threads::run_side_by_side(&textured, threads, &|def| {
            let mut errors = Vec::new();
            let image = load_image(project, &def.texture, &mut errors);
            let (fw, fh) = def.frame_size(image.width as u32, image.height as u32);
            let color = average_color(&image, Rect::new(0.0, 0.0, fw.max(1) as f32, fh.max(1) as f32));
            (image, color, errors)
        });
        // (Those that didn't load: their stand-ins stay held, so their errors are said once.)
        let mut failed = std::collections::HashSet::new();
        for ((def, (image, color, errs)), stamp) in textured.into_iter().zip(decoded).zip(stamps) {
            if !errs.is_empty() {
                failed.insert(def.id.clone());
            } else if let Some(k) = &mut kept {
                k.keep(&def.texture, stamp, Some((def.frames.max(1) as u32, [color.r, color.g, color.b, color.a])));
            }
            errors.extend(errs);
            material_colors.insert(def.id.clone(), color);
            material_frames.insert(def.id.clone(), def.frames.max(1) as u32);
            materials.insert(def.id.clone(), std::sync::Arc::new(image));
        }
        // Their second textures and detail pictures, each file once.
        let mut extra_files: Vec<String> = project.db.materials.iter().flat_map(|d| [&d.second_texture, &d.detail, &d.wall_texture]).filter(|f| !f.is_empty()).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        extra_files.retain(|file| {
            let known = kept.as_ref().is_some_and(|k| k.read_before(file));
            if known {
                ground_files.extras.insert(file.clone(), project.path(file));
            }
            !known
        });
        let stamps: Vec<_> = extra_files.iter().map(|f| kept.as_ref().and_then(|k| k.stamp(f))).collect();
        let decoded = crate::threads::run_side_by_side(&extra_files, threads, &|file| {
            let mut errors = Vec::new();
            (load_image(project, file, &mut errors), errors)
        });
        let mut ground_pictures = HashMap::new();
        for ((file, (image, errs)), stamp) in extra_files.into_iter().zip(decoded).zip(stamps) {
            if !errs.is_empty() {
                failed.insert(file.clone());
            } else if let Some(k) = &mut kept {
                k.keep(&file, stamp, None);
            }
            errors.extend(errs);
            ground_pictures.insert(file, std::sync::Arc::new(image));
        }
        if let Some(k) = &mut kept {
            k.write(&|rel| project.db.materials.iter().any(|d| [&d.texture, &d.second_texture, &d.detail, &d.wall_texture].into_iter().any(|f| f == rel)));
        }
        watch.step("load", "materials", &format!("n={} known={}", materials.len() + ground_files.materials.len(), ground_files.materials.len()));
        let mut assets = Assets { tile_size: ts, sheets: HashMap::new(), materials, material_colors, material_frames, ground_pictures, ground_files: std::sync::Arc::new(ground_files), generation: next_generation(), errors: Vec::new(), models: model::Models::default(), lit_sheets: Default::default(), sheet_detail: Default::default(), icons: Default::default(), stand_ins: Default::default(), hung: Default::default() };
        materials_loaded(&assets);
        // (The first map's atlas begun, the game holds no ground picture but while one is made.)
        if keeps(&project.db, game).is_some() {
            assets.let_go_of_ground_pictures(project, &failed);
        }
        // The pictures decoded side by side (those another owner in this process has taken), the
        // textures made here; the masks of drawn pixels the game keeps of some made beside them.
        let keeps = keeps(&project.db, game);
        let keep_of = |id: &str| keeps.as_ref().map_or(Keep::Image, |k| k.get(id).copied().unwrap_or(Keep::Size));
        // Which follow the texture detail (pictures drawn on the map) and which the game makes
        // only when first drawn (`texturedetail`; the editor and its play-test make all, whole).
        let (follows, later) = match &keeps {
            Some(_) => texturedetail::sort(&project.db, &project.config),
            None => (HashMap::new(), std::collections::HashSet::new()),
        };
        let asked = keeps.is_some() && loading::only_asked();
        watch.step("load", "sheets_sorted", &format!("map={} later={}", follows.len(), later.len()));
        let decoded = crate::threads::run_side_by_side(&project.db.textures, threads, &|def| match shared_picture(project, def).or_else(|| (asked && keep_of(&def.id) == Keep::Size).then(|| waiting_picture(project, def, follows.get(&def.id).copied())).flatten()) {
            Some(p) => (Ok(p), None),
            None => {
                let image = decode_image(project, &def.image);
                let mask = (keep_of(&def.id) == Keep::Mask).then(|| image.as_ref().ok().map(scene3d::AlphaMask::of)).flatten();
                (Err(image), mask)
            }
        });
        for (def, (d, mask)) in project.db.textures.iter().zip(decoded) {
            assets.sheets.insert(def.id.clone(), sheet_from(project, def, d, (keep_of(&def.id), mask), (follows.get(&def.id).copied(), asked || later.contains(&def.id)), &mut errors));
        }
        assets.sheet_detail = texturedetail::SheetDetail::made_with(detail::plan());
        watch.step("load", "sheets", &format!("n={}", project.db.textures.len()));
        // The icons, packed (the game's own binary keeps no picture of them in memory).
        assets.icons = icons::Icons::load(project, threads, keeps.is_none(), &mut errors);
        watch.step("load", "icons", &assets.icons.said());
        for e in &errors {
            crate::say!(Assets, "{e}");
        }
        assets.models = models();
        errors.extend(assets.models.errors.iter().cloned());
        assets.errors = errors;
        assets
    }

    /// Lets go of the ground materials' pictures that loaded (their average colours and frames
    /// stay), keeping where they are: an atlas made later reads those its map needs again
    /// ([`ground::build_atlas`], on its thread), the way back to the map before takes its atlas
    /// kept on the card. The game's own binary does this once the first map's atlas is begun.
    /// (`failed`: the materials' ids and the files that didn't load: their stand-ins stay, so their
    /// errors are said once.)
    fn let_go_of_ground_pictures(&mut self, project: &Project, failed: &std::collections::HashSet<String>) {
        // (Those known from an earlier start are there already.)
        let mut files = ground::GroundFiles { materials: self.ground_files.materials.clone(), extras: self.ground_files.extras.clone() };
        let loaded = |held: &mut HashMap<String, std::sync::Arc<Image>>, names: Vec<(String, String)>, to: &mut HashMap<String, std::path::PathBuf>| {
            for (key, file) in names {
                if held.contains_key(&key) && !failed.contains(&key) {
                    held.remove(&key);
                    to.insert(key, project.path(&file));
                }
            }
        };
        let materials = project.db.materials.iter().filter(|d| !d.texture.is_empty()).map(|d| (d.id.clone(), d.texture.clone())).collect();
        loaded(&mut self.materials, materials, &mut files.materials);
        let extras = self.ground_pictures.keys().map(|f| (f.clone(), f.clone())).collect();
        loaded(&mut self.ground_pictures, extras, &mut files.extras);
        self.ground_files = std::sync::Arc::new(files);
    }

    /// Reads the icons again (one the editor just drew or copied in), leaving everything else as
    /// it is.
    pub fn load_icons(&mut self, project: &Project) {
        let mut errors = Vec::new();
        self.icons = icons::Icons::load(project, crate::threads::threads_now(), true, &mut errors);
        for e in &errors {
            crate::say!(Assets, "{e}");
        }
        self.errors.extend(errors);
    }

    /// Reads one sheet's image again (or for the first time: a picture the editor just wrote),
    /// leaving everything else as it is.
    pub fn load_sheet(&mut self, project: &Project, def: &crate::defs::TextureDef) {
        let mut errors = Vec::new();
        self.sheets.insert(def.id.clone(), sheet_tex(project, def, &mut errors));
        self.lit_sheets.borrow_mut().remove(&def.id);
        for e in &errors {
            crate::say!(Assets, "{e}");
        }
        self.errors.extend(errors);
    }

    /// Reads one ground material's texture again (a picture the editor just wrote), leaving
    /// everything else as it is; whoever draws the ground builds its atlas anew.
    pub fn load_material(&mut self, project: &Project, def: &crate::ground::MaterialDef) {
        let mut errors = Vec::new();
        if def.texture.is_empty() {
            self.materials.remove(&def.id);
        } else {
            let image = load_image(project, &def.texture, &mut errors);
            let (fw, fh) = def.frame_size(image.width as u32, image.height as u32);
            self.material_colors.insert(def.id.clone(), average_color(&image, Rect::new(0.0, 0.0, fw.max(1) as f32, fh.max(1) as f32)));
            self.material_frames.insert(def.id.clone(), def.frames.max(1) as u32);
            self.materials.insert(def.id.clone(), std::sync::Arc::new(image));
        }
        for file in [&def.second_texture, &def.detail, &def.wall_texture].into_iter().filter(|f| !f.is_empty()) {
            let image = load_image(project, file, &mut errors);
            self.ground_pictures.insert(file.clone(), std::sync::Arc::new(image));
        }
        self.generation = next_generation();
        for e in &errors {
            crate::say!(Assets, "{e}");
        }
        self.errors.extend(errors);
    }

    /// The picture texture reference `sp` shows and its size in world pixels (buildings' textures).
    pub fn texture_picture(&self, sp: &TextureRef) -> Option<crate::building::Picture> {
        let s = self.sheets.get(&sp.texture)?;
        let (cw, ch) = sp.cells();
        let r = s.region(sp.frame, cw, ch);
        let (x0, y0, w, h) = (r.x as u32, r.y as u32, r.w as u32, r.h as u32);
        let image = s.image.as_ref()?;
        if w == 0 || h == 0 || x0 + w > image.width as u32 || y0 + h > image.height as u32 {
            return None;
        }
        let mut out = Image::gen_image_color(w as u16, h as u16, Color::new(0.0, 0.0, 0.0, 0.0));
        for y in 0..h {
            for x in 0..w {
                out.set_pixel(x, y, image.get_pixel(x0 + x, y0 + y));
            }
        }
        Some((out, vec2(w as f32, h as f32) / s.scale.max(1.0)))
    }

    /// Builds the building props' models again from `db` (a shape changed in the editor).
    pub fn rebuild_buildings(&mut self, db: &crate::defs::Database) {
        let mut models = std::mem::take(&mut self.models);
        models.rebuild_buildings(db, &|sp| self.texture_picture(sp));
        self.models = models;
        self.hung.borrow_mut().clear();
        self.generation = next_generation();
    }

    /// Builds building prop `p`'s model again (its shape is being edited), and those joined to it.
    pub fn rebuild_building(&mut self, p: &crate::defs::PropDef, db: &crate::defs::Database) {
        self.rebuild_some(std::slice::from_ref(p), db);
    }

    /// [`Assets::rebuild_building`] for several at once (all of a style that is being edited).
    pub fn rebuild_some(&mut self, changed: &[crate::defs::PropDef], db: &crate::defs::Database) {
        let mut models = std::mem::take(&mut self.models);
        let changed = models.rebuild_some(changed, db, &|sp| self.texture_picture(sp));
        self.models = models;
        self.hung.borrow_mut().clear();
        // (The scene keeps each model's mesh and shape by its id: a map drawn before shows the new ones too.)
        scene3d::forget_models(&changed);
    }

    /// The model prop `p` in state `state` is drawn as standing at `feet`: a building's of its place when there is one
    /// ([`model::Models::place`]), else [`crate::defs::PropDef::model_at`].
    pub fn model_here<'a>(&self, p: &'a crate::defs::PropDef, state: usize, feet: Vec2) -> std::borrow::Cow<'a, str> {
        let model = p.model_at(state);
        if p.building.is_some() && model.starts_with(crate::building::PREFIX) {
            let here = crate::building::place_id(&p.id, feet);
            if self.models.loaded_or_awaited(&here) {
                return std::borrow::Cow::Owned(here);
            }
        }
        model
    }

    /// Where prop `p` (state `state`, facing `facing`) standing at `feet` on `map` is drawn: there, but for one that hangs on a
    /// house's wall (a shop sign, a wall lamp), which goes out with the wall where it hangs: an upper storey standing out,
    /// a wall that leans or bulges ([`crate::building::HungOn::stands_out`]).
    pub fn hung_feet(&self, map: &Map, db: &crate::defs::Database, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, feet: Vec2) -> Vec2 {
        let Some(on) = crate::building::hung_on(map, db, p, facing, feet) else { return feet };
        let Some((half, low, high)) = self.models.extent(&p.model_at(state)) else { return feet };
        let key = (on.seed(), [on.at.x.round() as i32, on.at.y.round() as i32], on.out.x > 0.0, [half, low, high].map(f32::to_bits));
        let known = self.hung.borrow().get(&key).copied();
        let far = known.unwrap_or_else(|| {
            let style = on.prop.building.as_ref().and_then(|b| crate::building::style_of(db, b));
            let far = on.stands_out(style, half, (low, high));
            self.hung.borrow_mut().insert(key, far);
            far
        });
        feet + on.out * far
    }

    /// Overview colours of a map's ground by cell value (0 = none: transparent).
    pub fn map_material_colors(&self, map: &Map) -> Vec<Color> {
        std::iter::once(Color::new(0., 0., 0., 0.)).chain(map.materials.iter().map(|id| self.material_colors.get(id).copied().unwrap_or(MAGENTA))).collect()
    }

    /// The average colour of a texture's picture (transparent when the texture isn't loaded, or its
    /// picture not kept: the game's).
    pub fn texture_color(&self, tex: &TextureRef) -> Color {
        let Some((s, image)) = self.sheets.get(&tex.texture).and_then(|s| Some((s, s.image.as_ref()?))) else { return Color::new(0., 0., 0., 0.) };
        let (w, h) = tex.cells();
        average_color(image, s.region(tex.frame, w, h))
    }

    /// Draws a sheet frame with its bottom-center at `feet`.
    pub fn draw_frame(&self, sheet: &str, frame: u32, feet: Vec2, tint: Color) -> bool {
        let Some(s) = self.sheets.get(sheet) else { return false };
        draw_at_feet(s.texture(), s, s.src_rect(frame), feet, tint);
        true
    }

    /// Draws a texture's frame (or block of frames) with its bottom-center at `feet`.
    /// `extra_frame` shifts the top-left cell (prop states such as an open gate).
    pub fn draw_texture_at(&self, tex: &TextureRef, extra_frame: u32, feet: Vec2, tint: Color) -> bool {
        let Some(s) = self.sheets.get(&tex.texture) else { return false };
        let (w, h) = tex.cells();
        draw_at_feet(s.texture(), s, s.region(tex.frame + extra_frame, w, h), feet, tint);
        true
    }

    /// Draws a character using furniture as the game does: `pose` with the feet at `pos` facing
    /// `facing` (a model with a *sit* / *sleep* clip plays it; else the standing pose cut off at
    /// the knees, or laid down with the head towards `facing`), then what the furniture draws
    /// over its user (`cover` at the prop's feet). `now` = the clock (seconds) for clips. `gear`
    /// is what the character has on and in hand as it stands: it shows what of it a figure on
    /// furniture shows ([`model::Gear::on_furniture`]): seated the same pieces as standing, in bed
    /// only its clothes.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_on_furniture(&self, db: &crate::defs::Database, a: &crate::defs::Appearance, gear: &model::Gear, (pose, pos, facing): (crate::defs::Pose, Vec2, crate::entity::Facing), (cover, prop_feet): (&TextureRef, Vec2), now: f32, tint: Color) -> bool {
        use crate::defs::Pose;
        use crate::entity::Facing;
        use character::Anim;
        let a = self.models.look_of(a);
        let (fw, fh) = self.models.frame_size(&a.model).unwrap_or((32.0, 48.0));
        let size = db.body_size(&a.model) * a.scale();
        let k = self.tile_size / 32.0;
        let gear = gear.on_furniture(db, pose);
        let cell = |f: Facing, anim: Anim| {
            let (name, time, once) = self.models.clip_req(db, &a, &gear, anim, now);
            self.models.pose(db, &model::PoseReq { look: &a, gear: &gear, anim: &name, time, once, facing: f, turn: 0, bust: false })
        };
        let mut drawn = false;
        match pose {
            // Models with a sitting or sleeping clip play it where they are; others crop or lay
            // down their standing pose.
            Pose::Sit if self.models.has_anim(&a.model, "sit") => {
                if let Some(c) = cell(facing, Anim::Extra("sit", 0)) {
                    self.models.draw(&c, pos, size, tint);
                    drawn = true;
                }
            }
            Pose::Lie if self.models.has_anim(&a.model, "sleep") => {
                // A sleep clip lies with the head behind the figure (lying down backwards): facing
                // away from the side the bed's head is on puts the head on the pillow.
                if let Some(c) = cell(sleeper_facing(facing), Anim::Extra("sleep", 0)) {
                    let tall = db.model(&a.model).map_or(40.0, |m| m.height) * size;
                    self.models.draw(&c, sleeper_place(pos, facing, tall, k), size, tint);
                    drawn = true;
                }
            }
            Pose::Sit => {
                let part = Rect::new(0.0, 0.0, 1.0, 0.8);
                let drop = 6.0 * k;
                let dest = Rect::new(pos.x - fw / 2.0, pos.y - fh + drop, fw, fh * part.h);
                if let Some(c) = cell(facing, Anim::Idle(0)) {
                    self.models.draw_part(&c, part, dest, tint);
                    drawn = true;
                }
            }
            Pose::Lie => {
                // `pos` is where the feet are; the head lies towards `facing`, a direction in the
                // world: drawn (with the unturned upright camera) the way the screen shows it, along
                // the bed. (Up taken as the screen's up drew the user upright: standing.)
                let (head, angle) = lie_direction(facing);
                if let Some(c) = cell(Facing::Down, Anim::Idle(0)) {
                    // (On the mattress, not on the floor under it: a little above the feet's spot.)
                    let lift = vec2(0.0, MATTRESS * k);
                    self.models.draw_rotated(&c, pos + head * fh / 2.0 - lift, angle, size, tint);
                    drawn = true;
                }
            }
            Pose::Stand => {
                if let Some(c) = cell(facing, Anim::Walk(0)) {
                    self.models.draw(&c, pos, size, tint);
                    drawn = true;
                }
            }
        }
        if !cover.texture.is_empty() {
            self.draw_texture_at(cover, 0, prop_feet, WHITE);
        }
        drawn
    }

    /// [`Assets::draw_texture_at`] mirrored left to right when `flip` (decorations).
    pub fn draw_texture_flipped(&self, tex: &TextureRef, feet: Vec2, tint: Color, flip: bool) -> bool {
        let Some(s) = self.sheets.get(&tex.texture) else { return false };
        let (w, h) = tex.cells();
        let src = s.region(tex.frame, w, h);
        let size = s.world_of(src);
        let pos = vec2((feet.x - size.x / 2.0).round(), (feet.y - size.y).round());
        if scene3d::capturing() && gl_current_material().is_none() {
            scene3d::card(s.texture(), inset_for_sheet(s.texture(), src), Rect::new(pos.x, pos.y, size.x, size.y), flip, model::premul(tint), true);
            return true;
        }
        draw_texture_ex(s.texture(), pos.x, pos.y, tint, DrawTextureParams { source: Some(inset_for_sheet(s.texture(), src)), dest_size: Some(size), flip_x: flip, ..Default::default() });
        true
    }

    /// Draws prop `p` in state `state` facing `facing` (props that turn: a 3D model) standing at
    /// `feet` (the hitbox's bottom middle), mirrored when `flip`. A model stands on the middle of its hitbox: drawn through an upright
    /// camera at `feet`, that ground offset goes where the isometric view shows it; drawn while the
    /// flats are ([`scene3d::flats_begin`]: the map's *Flat* layer, flat props) it lies there
    /// ([`scene3d::lying`]). False when
    /// nothing could be drawn (a model not rendered yet, a missing sheet). `angle`: degrees turned
    /// beyond `facing` (a prop turned freely, [`crate::defs::PropDef::turns_freely`]; 0 for others).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_prop(&self, db: &crate::defs::Database, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, flip: bool, tint: Color) -> bool {
        let model = self.model_here(p, state, feet);
        if !model.is_empty() && self.models.has(&model) {
            let look = crate::defs::Appearance { model: model.to_string(), ..Default::default() };
            let gear = model::Gear::default();
            let req = model::PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing, turn: 0, bust: false };
            let off = vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
            // In the scene: the model itself, standing where its picture would.
            if scene3d::capturing() && gl_current_material().is_none() {
                // (In the wind: its own model, not a state's (a felled tree's stump stands still).)
                let wind = if *model == p.model { p.wind } else { 0.0 };
                scene3d::prop_in_wind(&model, feet + off, turned_yaw(facing, angle), flip, tint, wind);
                return true;
            }
            // On the ground (the map's Flat layer, a flat prop): the model lying there, under
            // everything standing.
            if scene3d::in_flats() && gl_current_material().is_none() {
                scene3d::lying(&model, feet + off, turned_yaw(facing, angle), flip, tint);
                return true;
            }
            let Some(cell) = self.models.pose(db, &req) else { return false };
            self.models.draw_flipped(&cell, feet + iso::lay(off), 1.0, tint, flip);
            return true;
        }
        let sp = p.state_look(state).0;
        if sp.is_empty() && !model.is_empty() {
            return self.draw_stand_in(db, p, &model, facing, feet, tint);
        }
        let feet = Vec2::from(p.picture_feet(feet.into(), flip));
        self.draw_texture_flipped(sp, feet, tint, flip)
    }

    /// A prop drawn as model `model` that didn't load: a plain magenta box on its hitbox as high as
    /// the model stands, said once (`[render]`). Nothing while the model is still on its way
    /// (false).
    #[allow(clippy::too_many_arguments)]
    fn draw_stand_in(&self, db: &crate::defs::Database, p: &crate::defs::PropDef, model: &str, facing: crate::entity::Facing, feet: Vec2, tint: Color) -> bool {
        let Some(why) = self.models.error_of(model) else { return false };
        if self.stand_ins.borrow_mut().insert(model.to_string()) {
            crate::say!(Render, "prop {}: its model didn't load ({why}): a plain box stands in", p.id);
        }
        if !scene3d::capturing() || gl_current_material().is_some() {
            return false;
        }
        let [w, h] = p.hitbox_facing(facing);
        let r = Rect::new(feet.x - w / 2.0, feet.y - h, w.max(1.0), h.max(1.0));
        // (A warning, never faded over the hero: opaque and in a colour nothing of a world has.)
        let warn = Color::new(1.0 * tint.r, 0.0, 0.85 * tint.b, 1.0);
        scene3d::block(None, Rect::new(0.0, 0.0, 1.0, 1.0), r, self.model_height(db, model), warn);
        true
    }

    /// How high model `model` stands (world pixels, [`crate::defs::ModelDef::height`]): loaded or
    /// not (a tile when it is no model of the project).
    pub fn model_height(&self, db: &crate::defs::Database, model: &str) -> f32 {
        self.models.def(model).or_else(|| db.model(model)).map_or(self.tile_size, |d| d.height)
    }

    /// How tall prop `p` stands in state `state` (world pixels, upright on the screen): its
    /// picture's height, or for a prop drawn as a 3D model the box its hitbox and its model's
    /// height take on the screen (as [`Self::prop_rect`]; the model needn't be loaded). A gathering
    /// bar stands over it; a light sits at [`Self::prop_lift`].
    pub fn prop_height(&self, db: &crate::defs::Database, p: &crate::defs::PropDef, state: usize, ts: f32) -> f32 {
        let sp = p.state_look(state).0;
        let model = p.model_at(state);
        if sp.is_empty() && !model.is_empty() {
            let [w, h] = p.hitbox;
            return model_box(w, h, self.model_height(db, &model)).h;
        }
        self.texture_size(sp, ts).y
    }

    /// Where a prop's light sits when its spec doesn't say ([`crate::defs::LightSpec::offset`]):
    /// this far north of its feet, 0.65 of [`Self::prop_height`] (the flame of a tall lamp
    /// is near its top).
    pub fn prop_lift(&self, db: &crate::defs::Database, p: &crate::defs::PropDef, state: usize, ts: f32) -> f32 {
        self.prop_height(db, p, state, ts) * 0.65
    }

    /// Draws sector `k` of round room `p` (a decoration standing at `feet`, turned `facing`,
    /// mirrored when `flip`: [`crate::building::Placed::sectors`]) into the scene, whole or as a
    /// kerb (`cut`, in front of the hero), tinted `tint`. False when nothing could be drawn (its
    /// model isn't there, or the scene isn't being collected: a sector alone has no picture).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_room_sector(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, feet: Vec2, flip: bool, k: usize, cut: bool, tint: Color) -> bool {
        let model = self.model_here(p, state, feet);
        if model.is_empty() || !self.models.has(&model) || !scene3d::capturing() || gl_current_material().is_some() {
            return false;
        }
        let off = vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
        scene3d::prop_part(&model, 2 * k + cut as usize, feet + off, model::facing_yaw(facing), flip, tint);
        true
    }

    /// Marks the windows of building prop `p` standing at `feet` (as [`Assets::draw_prop`] drew
    /// it, through the same upright camera) as lit from inside at `strength` (0..1,
    /// [`lighting::window_light`]; nothing at 0): each pane on a wall the view shows, `alpha` as
    /// see-through as the building, in the screen's alpha only, for the light pass to draw it in
    /// its picture's lit colours ([`crate::building::lit_picture`]) where nothing stands in front
    /// of it ([`lighting::pane_mark`], [`Assets::lit_pane`]).
    pub fn draw_lit_windows(&self, p: &crate::defs::PropDef, facing: crate::entity::Facing, feet: Vec2, flip: bool, strength: f32, alpha: f32) {
        if strength <= 0.0 || alpha <= 0.0 {
            return;
        }
        let scene = scene3d::capturing();
        for (corners, picture) in self.panes_shown(p, facing, feet, flip) {
            // In three dimensions: the pane in the wall (a little out from it), marked after the
            // scene where nothing stands in front of it.
            if scene {
                if let Some((texture, uv)) = self.lit_picture(&picture) {
                    scene3d::pane(corners, &texture, uv, strength.min(1.0) * alpha);
                }
                continue;
            }
            // (Ground points as the upright drawing at the feet shows them.)
            if let Some(pane) = self.lit_pane(pane_seen(corners).map(|g| feet + iso::lay(g - feet)), &picture) {
                pane.draw_marked(strength.min(1.0) * alpha);
            }
        }
    }

    /// The lit panes of building prop `p` standing at `feet` for the light pass, where the view shows them (as
    /// [`Assets::draw_lit_windows`] marks them).
    pub fn lit_panes(&self, p: &crate::defs::PropDef, facing: crate::entity::Facing, feet: Vec2, flip: bool) -> Vec<lighting::LitPane> {
        self.panes_shown(p, facing, feet, flip).into_iter().filter_map(|(corners, picture)| self.lit_pane(pane_seen(corners), &picture)).collect()
    }

    /// The windows of building prop `p` standing at `feet` that glow at night, on the walls the view shows: their bottom left,
    /// bottom right and top left corners in the world (x east, y up, z south, world pixels), a little out from the wall,
    /// and their pictures. As the model standing there has them (its dormers' and its turret's too); before it is
    /// loaded, as the straight building has them.
    fn panes_shown(&self, p: &crate::defs::PropDef, facing: crate::entity::Facing, feet: Vec2, flip: bool) -> Vec<([Vec3; 3], TextureRef)> {
        let Some(shape) = p.building.as_ref().filter(|b| b.walls && b.lit_windows && !b.is_room()) else { return Vec::new() };
        let placed = crate::building::Placed { shape, hitbox: p.hitbox, feet, facing };
        let model = self.model_here(p, 0, feet);
        if let Some(panes) = self.models.panes(&model) {
            let k = self.tile_size;
            let origin = placed.to_map_flipped(Vec2::ZERO, flip);
            return panes
                .iter()
                .filter_map(|w| {
                    let out = placed.to_map_flipped(vec2(w.out.x, w.out.z), flip) - origin;
                    let at = |c: Vec3| {
                        let g = placed.to_map_flipped(vec2(c.x, c.z) * k, flip) + out * PANE_OUT;
                        vec3(g.x, (c.y * k) + w.out.y * PANE_OUT, g.y)
                    };
                    crate::building::faces_view(out).then(|| (w.corners.map(at), w.picture.clone()))
                })
                .collect();
        }
        let middle = feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0);
        placed
            .windows()
            .map(|w| if flip { w.mirrored(middle) } else { w })
            .filter(|w| w.faces_view())
            .map(|w| {
                let at = |across: f32, up: f32| {
                    let g = w.foot + w.along * ((across - 0.5) * w.width) + w.out * PANE_OUT;
                    vec3(g.x, w.sill + up * w.height, g.y)
                };
                ([at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0)], w.picture.clone())
            })
            .collect()
    }

    /// A lit window's pane for the light pass: its corners where the ground camera shows them
    /// ([`crate::building::glows`]) and its picture lit from inside.
    pub fn lit_pane(&self, corners: [Vec2; 4], picture: &TextureRef) -> Option<lighting::LitPane> {
        let (texture, uv) = self.lit_picture(picture)?;
        Some(lighting::LitPane { corners, texture, uv })
    }

    /// Picture `sp` lit from inside: its sheet's lit texture and where in it the picture is
    /// (texture coordinates).
    fn lit_picture(&self, sp: &TextureRef) -> Option<(Texture2D, Rect)> {
        let s = self.sheets.get(&sp.texture)?;
        let texture = self.lit_sheet(&sp.texture)?;
        let (cw, ch) = sp.cells();
        let r = s.region(sp.frame, cw, ch);
        let (tw, th) = (texture.width().max(1.0), texture.height().max(1.0));
        Some((texture, Rect::new(r.x / tw, r.y / th, r.w / tw, r.h / th)))
    }

    /// Sheet `id`'s picture filtered linearly without mipmaps, for *Show image* drawing it scaled
    /// down: None when the sheet's own texture is that (a sheet without mipmaps), else made from
    /// its image, read again from its file when the game let go of it (rarely wanted: a picture
    /// shown).
    pub fn smooth_copy(&self, id: &str) -> Option<Texture2D> {
        let s = self.sheets.get(id)?;
        // (A texture that left out its finest levels, [`texturedetail`], is no whole picture.)
        if s.texture().levels() <= 1 && s.texture().filter() == FilterMode::Linear && s.texture().reduction() <= 1.0 {
            return None;
        }
        match &s.image {
            Some(image) => Some(texture(image)),
            None => decode_file(&s.path).map_err(|e| crate::say!(Assets, "{e}")).ok().filter(|i| (i.width, i.height) == (s.width, s.height)).map(|i| texture(&i)),
        }
    }

    /// Sheet `id`'s picture with its windows lit from inside ([`crate::building::lit_picture`]; the
    /// game keeps the pictures of doors and windows in memory for it, [`keeps`]).
    fn lit_sheet(&self, id: &str) -> Option<Texture2D> {
        if let Some(t) = self.lit_sheets.borrow().get(id) {
            return t.clone();
        }
        let t = self.sheets.get(id).and_then(|s| s.image.as_ref()).map(|image| texture(&crate::building::lit_picture(image)));
        self.lit_sheets.borrow_mut().insert(id.to_string(), t.clone());
        t
    }

    /// Draws item `d` lying on the ground at `feet` (the bottom middle of its place, as a prop's
    /// hitbox: it lies [`ITEM_LIFT`] of a tile north of that, in the middle) through the upright
    /// camera at `feet`: its 3D model lying as [`model::Models::lying_size`] turns it, else its
    /// icon standing at the feet, raised by `bob` pixels. False when nothing could be drawn.
    pub fn draw_item(&self, db: &crate::defs::Database, d: &crate::defs::ItemDef, facing: crate::entity::Facing, feet: Vec2, bob: f32, tint: Color) -> bool {
        let lift = self.tile_size * ITEM_LIFT;
        if self.models.lies_in_3d(db, &d.id) {
            let look = crate::defs::Appearance { model: model::lying_id(&d.id), ..Default::default() };
            let gear = model::Gear::default();
            let req = model::PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing, turn: 0, bust: false };
            // (Not rendered yet, the frame's budget spent: its icon meanwhile.)
            if let Some(cell) = self.models.pose(db, &req) {
                self.models.draw(&cell, feet + iso::lay(vec2(0.0, -lift)), 1.0, tint);
                return true;
            }
        }
        self.draw_picture_at_feet(&d.icon, feet - vec2(0.0, bob), tint)
    }

    /// Draws the contact shadow of item `d` lying at `feet` (as [`Assets::draw_item`]) when it is
    /// drawn from its 3D model, through the ground camera (the caller sets it).
    pub fn draw_item_contact(&self, db: &crate::defs::Database, d: &crate::defs::ItemDef, facing: crate::entity::Facing, feet: Vec2, alpha: f32) {
        let Some((g, _)) = self.models.lying_size(db, &d.id, facing) else { return };
        let origin = feet - vec2(0.0, self.tile_size * ITEM_LIFT);
        // (Faint beside the sun's shadows in three dimensions.)
        iso::contact_shadow(Rect::new(origin.x + g.x, origin.y + g.y, g.w, g.h), alpha * CONTACT_SHADOW * scene3d::contact_share());
    }

    /// Where item `d` lying at `feet` (as [`Assets::draw_item`]) is drawn, in the coordinates of
    /// its upright drawing, for pointing at it: a model's box on the screen, at least
    /// [`ITEM_HIT`] of a tile wide around its middle (a coin, a ring are still hit); an icon's
    /// frame above the feet.
    pub fn item_rect(&self, db: &crate::defs::Database, d: &crate::defs::ItemDef, facing: crate::entity::Facing, feet: Vec2, ts: f32) -> Rect {
        if let Some((g, height)) = self.models.lying_size(db, &d.id, facing) {
            let lift = ts * ITEM_LIFT;
            // Its footprint's corners and their tops, laid as the isometric view shows them.
            let mid = feet + iso::lay(vec2(0.0, -lift));
            let corners = [vec2(g.x, g.y), vec2(g.x + g.w, g.y), vec2(g.x, g.y + g.h), vec2(g.x + g.w, g.y + g.h)].map(|c| mid + iso::lay(c));
            let up = height * 30f32.to_radians().cos();
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for c in corners {
                (lo, hi) = (lo.min(c - vec2(0.0, up)), hi.max(c));
            }
            let (w, h) = ((hi.x - lo.x).max(ts * ITEM_HIT), (hi.y - lo.y).max(ts * ITEM_HIT * 0.75));
            let c = (lo + hi) / 2.0;
            return Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h);
        }
        let size = self.icons.size(&d.icon).unwrap_or(vec2(ts, ts));
        Rect::new(feet.x - size.x / 2.0, feet.y - size.y, size.x, size.y)
    }

    /// Draws the contact shadow of prop `p` (state `state`, facing `facing`) standing at `feet`
    /// when it is a 3D model on the ground: a soft dark patch where it stands
    /// ([`iso::contact_shadow`]), through the ground camera (the caller sets it); a block's on its
    /// hitbox; faint beside the sun's shadows ([`scene3d::contact_share`]). None for a prop that
    /// casts no shadow ([`crate::defs::PropDef::shadow`]: a door in its wall, a window's glow).
    pub fn draw_prop_contact(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, alpha: f32) {
        // (A round room's thin wall gets none: a patch would darken its floor.)
        if !p.shadow || p.building.as_ref().is_some_and(|b| b.is_room()) {
            return;
        }
        let alpha = alpha * scene3d::contact_share();
        if p.block > 0.0 && !p.flat {
            let [w, h] = p.hitbox_facing(facing);
            iso::contact_shadow(Rect::new(feet.x - w / 2.0, feet.y - h, w, h), alpha * CONTACT_SHADOW);
            return;
        }
        let model = self.model_here(p, state, feet);
        if model.is_empty() || p.flat || !self.models.has(&model) {
            return;
        }
        // A round building's on the ellipse of its walls.
        if p.building.as_ref().is_some_and(|b| b.round && b.walls) && crate::building::prop_of(&model) == Some(&p.id) {
            let [w, h] = p.hitbox_facing(facing);
            iso::contact_round(Rect::new(feet.x - w / 2.0, feet.y - h, w, h), alpha * CONTACT_SHADOW);
            return;
        }
        let Some(g) = self.models.ground_rect(&model, if p.turns() { facing } else { crate::entity::Facing::Down }) else { return };
        // (The model's origin is the middle of the hitbox, as `draw_prop` places it.)
        let origin = feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0);
        // (Turned by an angle: the patch round its turned ground.)
        let patch = crate::grid::turned_bounds(Rect::new(origin.x + g.x, origin.y + g.y, g.w, g.h), origin, angle);
        iso::contact_shadow(patch, alpha * CONTACT_SHADOW);
    }

    /// Draws prop `p` (state `state`, facing `facing`) standing at `feet` as a block `height`
    /// world pixels high on its hitbox ([`crate::defs::PropDef::block`]), its picture on the
    /// faces, through view `v` in window pixels (the caller sets the default camera).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_prop_block(&self, v: &iso::View, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, feet: Vec2, height: f32, tint: Color) {
        let [w, h] = p.hitbox_facing(facing);
        let r = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
        let sp = p.state_look(state).0;
        let tex = self.sheets.get(&sp.texture).map(|s| {
            let (cw, ch) = sp.cells();
            (s.texture(), inset_for_sheet(s.texture(), s.region(sp.frame, cw, ch)))
        });
        if scene3d::capturing() {
            scene3d::block(tex.map(|t| t.0), tex.map_or(Rect::new(0.0, 0.0, 1.0, 1.0), |t| t.1), r, height, tint);
            return;
        }
        iso::draw_block(v, r, height, tex, tint);
    }

    /// Where prop `p` (state `state`, facing `facing`) standing at `feet` is drawn, in the
    /// coordinates of its upright drawing (a picture: its frame above the feet; a model: the box
    /// its footprint and height take on the screen in the isometric view): for clicking on it.
    pub fn prop_rect(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, ts: f32) -> Rect {
        let model = self.model_here(p, state, feet);
        if !model.is_empty() && (self.models.has(&model) || p.state_look(state).0.is_empty()) {
            let [w, h] = p.hitbox_facing(facing);
            // (Turned by an angle: the box round its turned footprint, about the same middle.)
            let t = crate::grid::turned_bounds(Rect::new(0.0, 0.0, w, h), vec2(w / 2.0, h / 2.0), angle);
            let height = self.models.def(&model).map_or(ts, |d| d.height);
            let c = feet + iso::lay(vec2(0.0, -h / 2.0));
            let b = model_box(t.w, t.h, height);
            return Rect::new(c.x + b.x, c.y + b.y, b.w, b.h);
        }
        let size = self.texture_size(p.state_look(state).0, ts);
        let feet = Vec2::from(p.picture_feet(feet.into(), false));
        Rect::new(feet.x - size.x / 2.0, feet.y - size.y, size.x, size.y)
    }

    /// Where prop `p` is drawn standing at `feet`, as [`Self::draw_prop`] draws it (the
    /// coordinates of its upright drawing): for a 3D prop the box round its mesh on the screen. A
    /// model often reaches beyond its hitbox (a stall's awning and back over the tiles behind its
    /// counter, a house's roof), which [`Self::prop_rect`]'s guess from the hitbox misses; what
    /// stands there is hidden by it (the see-through cover asks this). Pictures, and models not
    /// loaded: [`Self::prop_rect`].
    #[allow(clippy::too_many_arguments)]
    pub fn prop_drawn_rect(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, flip: bool, ts: f32) -> Rect {
        let model = self.model_here(p, state, feet);
        if !model.is_empty() && self.models.has(&model) {
            let off = vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
            if let Some(r) = scene3d::drawn_rect(&self.models, self.generation, &model, feet + off, turned_yaw(facing, angle), flip, feet) {
                return r;
            }
        }
        self.prop_rect(p, state, facing, angle, feet, ts)
    }

    /// How high over its feet what is drawn of prop `p` (state `state`, facing `facing`, standing at
    /// `feet`) reaches on the screen, in world pixels: the top of its model's mesh as drawn, else of
    /// [`Self::prop_drawn_rect`] (a picture, or a model not loaded).
    pub fn prop_drawn_height(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, ts: f32) -> f32 {
        let model = self.model_here(p, state, feet);
        if !model.is_empty() && self.models.has(&model) {
            let origin = feet + vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
            if let Some(top) = scene3d::drawn_top(&self.models, self.generation, &model, origin, turned_yaw(facing, angle), false, feet) {
                return feet.y - top;
            }
        }
        feet.y - self.prop_drawn_rect(p, state, facing, angle, feet, false, ts).y
    }

    /// Whether the pointer finds prop `p` (state `state`, facing `facing`, standing at `feet`) at
    /// `s`, given in the coordinates of [`Self::prop_drawn_rect`]: a door on its mesh's triangles as
    /// drawn ([`scene3d::mesh_hit`]: the floor seen through its open doorway, or round its leaf, is
    /// floor), anything else in the hull of its model's box ([`scene3d::pick_box`]). None for a prop
    /// drawn as a picture, or a model not loaded.
    pub fn prop_pick_holds(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, s: Vec2) -> Option<bool> {
        let model = self.model_here(p, state, feet);
        if model.is_empty() || !self.models.has(&model) {
            return None;
        }
        let origin = feet + vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
        let yaw = turned_yaw(facing, angle);
        if p.door {
            return scene3d::mesh_hit(&self.models, self.generation, &model, origin, yaw, false, feet, |t| in_triangle(t, s));
        }
        scene3d::pick_box(&self.models, self.generation, &model, origin, yaw, false, feet).map(|c| in_hull(&c, s))
    }

    /// How much of `body` (0 to 1) prop `p` (state `state`, facing `facing`) standing at `feet`, mirrored when `flip`, covers in the three-dimensional drawing:
    /// what of its model's triangles or of its picture's drawn pixels is nearer the camera than the
    /// figure's front ([`scene3d::model_cover`], [`scene3d::card_cover`]).
    #[allow(clippy::too_many_arguments)]
    pub fn prop_cover(&self, p: &crate::defs::PropDef, state: usize, facing: crate::entity::Facing, angle: f32, feet: Vec2, flip: bool, body: &scene3d::Body) -> f32 {
        let model = self.model_here(p, state, feet);
        if !model.is_empty() && self.models.has(&model) {
            let off = vec2(0.0, -p.hitbox_facing(facing)[1] / 2.0);
            return scene3d::model_cover(&self.models, self.generation, &model, feet + off, turned_yaw(facing, angle), flip, body).unwrap_or(0.0);
        }
        let sp = p.state_look(state).0;
        let Some(s) = self.sheets.get(&sp.texture) else { return 0.0 };
        let (w, h) = sp.cells();
        let src = s.region(sp.frame, w, h);
        let size = s.world_of(src);
        // (As [`Self::draw_texture_flipped`] places it.)
        let at = Vec2::from(p.picture_feet(feet.into(), flip));
        let dest = Rect::new((at.x - size.x / 2.0).round(), (at.y - size.y).round(), size.x, size.y);
        match (&s.cover, &s.image) {
            (Some(mask), _) => scene3d::card_cover(mask, src, dest, feet, flip, body),
            (None, Some(image)) => scene3d::card_cover(image, src, dest, feet, flip, body),
            (None, None) => 0.0,
        }
    }

    /// World size of a texture's frame block (one frame if the texture is unknown: `fallback`).
    pub fn texture_size(&self, tex: &TextureRef, fallback: f32) -> Vec2 {
        let (w, h) = tex.cells();
        self.sheets.get(&tex.texture).map_or(vec2(fallback, fallback), |s| s.world_size() * vec2(w as f32, h as f32))
    }

    /// Draws a frame centered at `center`, rotated by `angle` radians.
    pub fn draw_frame_rotated(&self, sheet: &str, frame: u32, center: Vec2, angle: f32, tint: Color) -> bool {
        self.draw_frame_scaled(sheet, frame, center, angle, 1.0, tint)
    }

    /// Draws a frame centered at `center`, rotated by `angle` radians and scaled by `scale`.
    pub fn draw_frame_scaled(&self, sheet: &str, frame: u32, center: Vec2, angle: f32, scale: f32, tint: Color) -> bool {
        let Some(s) = self.sheets.get(sheet) else { return false };
        let size = s.world_size() * scale;
        draw_texture_ex(
            s.texture(),
            center.x - size.x / 2.0,
            center.y - size.y / 2.0,
            tint,
            DrawTextureParams { source: Some(inset(s.src_rect(frame))), dest_size: Some(size), rotation: angle, ..Default::default() },
        );
        true
    }

    /// Draws a texture's frame (its whole cell block) scaled into `r` keeping its shape: centered,
    /// standing on the bottom edge. Returns false if the sheet is unknown.
    pub fn draw_texture_fit(&self, tex: &crate::defs::TextureRef, r: Rect) -> bool {
        let Some(s) = self.sheets.get(&tex.texture) else { return false };
        let (w, h) = tex.cells();
        let src = s.region(tex.frame, w, h);
        let scale = (r.w / src.w).min(r.h / src.h);
        let (dw, dh) = (src.w * scale, src.h * scale);
        draw_texture_ex(s.texture(), (r.x + (r.w - dw) / 2.0).round(), (r.bottom() - dh).round(), WHITE, DrawTextureParams { source: Some(inset(src)), dest_size: Some(vec2(dw, dh)), ..Default::default() });
        true
    }

    /// Draws icon `file` (a definition's: [`crate::icons`]) scaled into `dest`, the built-in
    /// stand-in when it has none or its file didn't load. False when the stand-in was drawn.
    pub fn draw_icon_in(&self, file: &str, dest: Rect, tint: Color) -> bool {
        let found = self.icons.get(file).is_some();
        if let Some((t, src)) = self.icons.get_or_stand_in(file) {
            draw_texture_ex(t, dest.x, dest.y, tint, DrawTextureParams { source: Some(inset(src)), dest_size: Some(vec2(dest.w, dest.h)), ..Default::default() });
        }
        found
    }

    /// Draws picture `file` (a portrait, a vehicle's picture: [`crate::icons`]) scaled into `dest`;
    /// nothing (false) when there is no such picture.
    pub fn draw_picture_in(&self, file: &str, dest: Rect, tint: Color) -> bool {
        let Some((t, src)) = self.icons.get(file) else { return false };
        draw_texture_ex(t, dest.x, dest.y, tint, DrawTextureParams { source: Some(inset(src)), dest_size: Some(vec2(dest.w, dest.h)), ..Default::default() });
        true
    }

    /// Draws picture `file` scaled into `r` keeping its shape: centered, standing on the bottom
    /// edge. False when there is no such picture.
    pub fn draw_picture_fit(&self, file: &str, r: Rect) -> bool {
        let Some((t, src)) = self.icons.get(file) else { return false };
        let scale = (r.w / src.w).min(r.h / src.h);
        let (dw, dh) = (src.w * scale, src.h * scale);
        draw_texture_ex(t, (r.x + (r.w - dw) / 2.0).round(), (r.bottom() - dh).round(), WHITE, DrawTextureParams { source: Some(inset(src)), dest_size: Some(vec2(dw, dh)), ..Default::default() });
        true
    }

    /// Draws picture `file` centered at `center` at its size in world pixels times `scale`, turned
    /// by `angle` radians (a weapon swung, a shot in flight). False when there is no such picture.
    pub fn draw_picture_rotated(&self, file: &str, center: Vec2, angle: f32, scale: f32, tint: Color) -> bool {
        let Some((t, src)) = self.icons.get(file) else { return false };
        let size = src.size() * scale;
        draw_texture_ex(t, center.x - size.x / 2.0, center.y - size.y / 2.0, tint, DrawTextureParams { source: Some(inset(src)), dest_size: Some(size), rotation: angle, ..Default::default() });
        true
    }

    /// The size of picture `file` in world pixels, when it is loaded.
    pub fn picture_size(&self, file: &str) -> Option<Vec2> {
        self.icons.get(file).map(|(_, src)| src.size())
    }

    /// Draws picture `file` at its size in world pixels with its bottom middle at `feet` (an item
    /// lying on the ground without a model: standing in the 3D scene). False when there is none.
    pub fn draw_picture_at_feet(&self, file: &str, feet: Vec2, tint: Color) -> bool {
        let Some((t, src)) = self.icons.get(file) else { return false };
        let size = src.size();
        let pos = vec2((feet.x - size.x / 2.0).round(), (feet.y - size.y).round());
        if scene3d::capturing() && gl_current_material().is_none() {
            scene3d::card(t, inset_for_sheet(t, src), Rect::new(pos.x, pos.y, size.x, size.y), false, model::premul(tint), true);
            return true;
        }
        draw_texture_ex(t, pos.x, pos.y, tint, DrawTextureParams { source: Some(inset_for_sheet(t, src)), dest_size: Some(size), ..Default::default() });
        true
    }

    /// Draws a frame scaled into `dest` (screen UI).
    pub fn draw_frame_in(&self, sheet: &str, frame: u32, dest: Rect, tint: Color) -> bool {
        let Some(s) = self.sheets.get(sheet) else { return false };
        draw_texture_ex(
            s.texture(),
            dest.x,
            dest.y,
            tint,
            DrawTextureParams {
                source: Some(inset(s.src_rect(frame))),
                dest_size: Some(vec2(dest.w, dest.h)),
                ..Default::default()
            },
        );
        true
    }
}

/// Whether point `s` lies in the convex hull of `points` (a box's corners seen from the camera:
/// what of the picture the box covers).
pub fn in_hull(points: &[Vec2], s: Vec2) -> bool {
    // (The hull by Andrew's monotone chain, then `s` on the inner side of each of its edges.)
    let mut p: Vec<Vec2> = points.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
    if p.len() < 3 {
        return false;
    }
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in iter {
            while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0 {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    if hull.len() < 3 {
        return false;
    }
    (0..hull.len()).all(|i| cross(hull[i], hull[(i + 1) % hull.len()], s) >= -1e-3)
}

/// Whether point `s` lies in triangle `t` (its corners either way round; on an edge counts).
pub fn in_triangle(t: [Vec2; 3], s: Vec2) -> bool {
    let d = [(t[1] - t[0]).perp_dot(s - t[0]), (t[2] - t[1]).perp_dot(s - t[1]), (t[0] - t[2]).perp_dot(s - t[2])];
    (d.iter().all(|&x| x >= 0.0) || d.iter().all(|&x| x <= 0.0)) && (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() > 1e-6
}

/// A number no loaded set of art had yet ([`Assets::generation`]).
fn next_generation() -> u64 {
    static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Draws `src` of a sheet's texture at its world size, bottom-center at `feet` (pixel-snapped).
fn draw_at_feet(tex: &Texture2D, s: &SheetTex, src: Rect, feet: Vec2, tint: Color) {
    let size = s.world_of(src);
    let pos = vec2((feet.x - size.x / 2.0).round(), (feet.y - size.y).round());
    if scene3d::capturing() && gl_current_material().is_none() {
        scene3d::card(tex, inset_for_sheet(tex, src), Rect::new(pos.x, pos.y, size.x, size.y), false, model::premul(tint), true);
        return;
    }
    draw_texture_ex(tex, pos.x, pos.y, tint, DrawTextureParams { source: Some(inset_for_sheet(tex, src)), dest_size: Some(size), ..Default::default() });
}

/// A source rectangle shrunk by half a texel on every side, for drawing. Filtered linearly, a
/// screen pixel at a frame's or tile's border in its sheet would mix in the neighbour's texel:
/// thin lines of other tiles along edges (seams between wall blocks). Half a texel keeps every
/// sample inside the frame. (Callers keep the drawn size: `dest_size` is the original
/// rectangle's.)
pub fn inset(r: Rect) -> Rect {
    inset_by(r, 0.5)
}

/// [`inset`] for texture `t`: by half a texel when it is filtered linearly, by a sliver (1/64) when
/// it is sampled nearest (the UI skin's pixel-art parts: half a texel would narrow their edges).
pub fn inset_for(t: &Texture2D, r: Rect) -> Rect {
    inset_by(r, if t.filter() == FilterMode::Nearest { 1.0 / 64.0 } else { 0.5 })
}

/// [`inset`] for a sheet's texture `t`: by half of one of its texels (a texture that left out its
/// finest levels has larger ones, [`texturedetail`]; whole, half a pixel as [`inset`]).
pub fn inset_for_sheet(t: &Texture2D, r: Rect) -> Rect {
    inset_by(r, 0.5 * t.reduction())
}

fn inset_by(r: Rect, e: f32) -> Rect {
    Rect::new(r.x + e, r.y + e, (r.w - 2.0 * e).max(0.0), (r.h - 2.0 * e).max(0.0))
}

/// Draws the frame `src` of `tex` stretched over `dest` as a nine-slice: corners of `corner`
/// picture pixels at `scale` screen pixels each, edges and middle stretched (or repeated with
/// `tile`). Positions snap to whole pixels (UI skins, `runtime/skin.rs`).
pub fn draw_nine_slice(tex: &Texture2D, src: Rect, dest: Rect, corner: f32, scale: f32, tile: bool, tint: Color) {
    let dest = Rect::new(dest.x.round(), dest.y.round(), dest.w.round(), dest.h.round());
    let scale = scale.max(0.01);
    let piece = |s: [f32; 4], d: [f32; 4]| {
        draw_texture_ex(tex, d[0], d[1], tint, DrawTextureParams { source: Some(inset_for(tex, Rect::new(s[0], s[1], s[2], s[3]))), dest_size: Some(vec2(d[2], d[3])), ..Default::default() });
    };
    for (s, d) in crate::skin::nine_parts([src.x, src.y, src.w, src.h], [dest.x, dest.y, dest.w, dest.h], corner, scale) {
        // Repeat along a side that is longer on screen than the piece at its scale.
        let rep_x = tile && d[2] > s[2] * scale + 0.5;
        let rep_y = tile && d[3] > s[3] * scale + 0.5;
        let xs = if rep_x { crate::skin::repeats(s[2], d[2], scale) } else { vec![(s[2], 0.0, d[2])] };
        let ys = if rep_y { crate::skin::repeats(s[3], d[3], scale) } else { vec![(s[3], 0.0, d[3])] };
        for (sh, oy, dh) in &ys {
            for (sw, ox, dw) in &xs {
                piece([s[0], s[1], *sw, *sh], [d[0] + ox, d[1] + oy, *dw, *dh]);
            }
        }
    }
}

/// Number of tiles visible in a view (used to choose between per-tile and overview drawing).
pub fn visible_tiles(view: Rect, ts: f32) -> f32 {
    (view.w / ts) * (view.h / ts)
}

pub const OVERVIEW_THRESHOLD: f32 = 60_000.0;

/// One pixel per tile: the ground's colour, with the average colour of the decorations
/// standing on the tile (their feet) over it.
pub struct Overview {
    pub image: Image,
    /// Created on first draw, so overviews can be built without a GL context.
    texture: Option<Texture2D>,
    dirty: bool,
    /// Tiles with decorations: their colour (tile index -> colour).
    decor: HashMap<u32, Color>,
    /// The decorations changed since their colours were taken: [`Overview::refresh_decor`].
    pub decor_stale: bool,
}

impl Overview {
    /// The overview of the ground; the decorations come with [`Overview::refresh_decor`].
    pub fn build(map: &Map, assets: &Assets) -> Overview {
        let mut image = Image::gen_image_color(map.width as u16, map.height as u16, Color::new(0., 0., 0., 0.));
        let mats = assets.map_material_colors(map);
        let decor = HashMap::new();
        for y in 0..map.height {
            for x in 0..map.width {
                image.set_pixel(x, y, Self::color_at(map, &mats, &decor, x, y));
            }
        }
        Overview { image, texture: None, dirty: false, decor, decor_stale: !map.decor.is_empty() }
    }

    /// The overview with its decorations.
    pub fn with_decor(map: &Map, assets: &Assets, db: &crate::defs::Database) -> Overview {
        let mut o = Self::build(map, assets);
        o.refresh_decor(map, assets, db);
        o
    }

    /// The colour of the decorations on each tile (by their feet; the last one drawn wins).
    fn decor_colors(map: &Map, assets: &Assets, db: &crate::defs::Database) -> HashMap<u32, Color> {
        let looks: Vec<Color> = map.decor_defs.iter().map(|id| db.prop(id).map_or(Color::new(0., 0., 0., 0.), |p| assets.texture_color(p.state_look(0).0))).collect();
        let ts = crate::project::TILE_SIZE as i32;
        let mut out = HashMap::new();
        let mut order: Vec<&crate::decor::Decor> = map.decor.iter().collect();
        order.sort_by_key(|d| (d.layer as u8, d.y));
        for d in order {
            let (tx, ty) = (d.x.div_euclid(ts), (d.y - 1).div_euclid(ts));
            if let Some(c) = looks.get(d.def as usize).filter(|c| c.a > 0.0) {
                if map.in_bounds(tx, ty) {
                    out.insert(ty as u32 * map.width + tx as u32, *c);
                }
            }
        }
        out
    }

    fn color_at(map: &Map, mats: &[Color], decor: &HashMap<u32, Color>, x: u32, y: u32) -> Color {
        if let Some(c) = decor.get(&(y * map.width + x)) {
            return *c;
        }
        // The painted ground: the material in the middle of the tile.
        let mid = (crate::ground::CELLS / 2) as i32;
        let v = map.ground.get((x * crate::ground::CELLS) as i32 + mid, (y * crate::ground::CELLS) as i32 + mid);
        mats.get(v as usize).copied().unwrap_or(Color::new(0., 0., 0., 0.))
    }

    /// The ground of tile (x, y) changed.
    pub fn update_tile(&mut self, map: &Map, assets: &Assets, x: u32, y: u32) {
        let mats = assets.map_material_colors(map);
        self.image.set_pixel(x, y, Self::color_at(map, &mats, &self.decor, x, y));
        self.dirty = true;
    }

    /// Takes the decorations' colours again (when [`Overview::decor_stale`]): the tiles they
    /// stood or stand on change.
    pub fn refresh_decor(&mut self, map: &Map, assets: &Assets, db: &crate::defs::Database) {
        let decor = Self::decor_colors(map, assets, db);
        let mats = assets.map_material_colors(map);
        let old = std::mem::take(&mut self.decor);
        self.decor = decor;
        for &i in old.keys().chain(self.decor.keys()) {
            let (x, y) = (i % map.width.max(1), i / map.width.max(1));
            if y < map.height && x < self.image.width as u32 && y < self.image.height as u32 {
                self.image.set_pixel(x, y, Self::color_at(map, &mats, &self.decor, x, y));
            }
        }
        self.decor_stale = false;
        self.dirty = true;
    }

    fn texture(&mut self) -> &Texture2D {
        if self.texture.is_none() {
            self.texture = Some(texture(&self.image));
            self.dirty = false;
        }
        let t = self.texture.as_ref().unwrap();
        if self.dirty {
            t.update(&self.image);
            self.dirty = false;
        }
        t
    }

    pub fn draw(&mut self, map: &Map, ts: f32) {
        let t = self.texture();
        draw_texture_ex(
            t,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(map.width as f32 * ts, map.height as f32 * ts)),
                ..Default::default()
            },
        );
    }

    /// Draws the overview into a screen rect (minimap).
    pub fn draw_in(&mut self, dest: Rect) {
        let t = self.texture();
        draw_texture_ex(
            t,
            dest.x,
            dest.y,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(dest.w, dest.h)), ..Default::default() },
        );
    }
}

/// Pixel-perfect camera centered on `target` with an integer-ish `scale`.
pub fn pixel_camera(target: Vec2, scale: f32) -> Camera2D {
    let (w, h) = (screen_width(), screen_height());
    let snap = |v: f32| (v * scale).round() / scale;
    Camera2D {
        target: vec2(snap(target.x), snap(target.y)),
        zoom: vec2(2.0 * scale / w, 2.0 * scale / h),
        ..Default::default()
    }
}

/// World-space rect visible through a camera made by [`pixel_camera`].
pub fn camera_view(cam: &Camera2D) -> Rect {
    // (All four corners: the isometric camera is turned.)
    let (w, h) = (screen_width(), screen_height());
    let ps = [vec2(0.0, 0.0), vec2(w, 0.0), vec2(0.0, h), vec2(w, h)].map(|p| cam.screen_to_world(p));
    let (mut lo, mut hi) = (ps[0], ps[0]);
    for p in ps {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
}

/// How high (world pixels at 32 px tiles) someone lying in a bed is drawn above the floor.
const MATTRESS: f32 = 10.0;

/// How far from a bed's spot (the sleeper's feet) its pillow is, along the bed toward its head
/// (world pixels at a 32-pixel tile): the beds are two tiles long.
const PILLOW: f32 = 35.0;
/// How far a lying figure's head is from its hips, in parts of its standing height.
const HIPS_TO_HEAD: f32 = 0.4;

/// Where a sleeper with a *sleep* clip is drawn: a clip keeps the hips over the spot it is drawn
/// at, so they move from the bed's `spot` toward its head (`head`, a way in the world) until the
/// head of a figure `tall` world pixels high lies on the pillow ([`PILLOW`]; `k`: the tile's size
/// over 32). `spot` and the place are where the ground is drawn ([`iso::project`]ed).
pub fn sleeper_place(spot: Vec2, head: crate::entity::Facing, tall: f32, k: f32) -> Vec2 {
    let (dx, dy) = head.dir();
    spot + iso::project(vec2(dx, dy) * ((PILLOW - HIPS_TO_HEAD * tall) * k).max(0.0))
}

/// The way a sleeper with a *sleep* clip faces for the head to lie towards `head` (a bed's
/// [`crate::defs::UseSpot::facing`]): the clip lies with the head behind the figure, so away from it.
pub fn sleeper_facing(head: crate::entity::Facing) -> crate::entity::Facing {
    let (dx, dy) = head.dir();
    crate::entity::Facing::from_vec(-dx, -dy).unwrap_or(head)
}

/// Someone lying with the head towards `facing` (the world's direction), as the unturned upright
/// camera draws them: the head's direction on the screen (normalized) and the turn of a standing
/// pose that puts its head there (radians, clockwise).
pub fn lie_direction(facing: crate::entity::Facing) -> (Vec2, f32) {
    let (dx, dy) = facing.dir();
    let head = iso::world_dir_to_screen(vec2(dx, dy));
    // (Turning by a, the pose's up (0, −1) goes to (sin a, −cos a).)
    (head, head.x.atan2(-head.y))
}

/// The yaw a model is drawn at for a prop facing `facing` and turned `angle` degrees beyond it
/// (the way the quarter turns go: from facing south towards west).
pub fn turned_yaw(facing: crate::entity::Facing, angle: f32) -> f32 {
    model::facing_yaw(facing) - angle.to_radians()
}

#[cfg(test)]
mod shader_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lying_follows_the_bed_in_every_facing() {
        use crate::entity::Facing;
        for f in [Facing::Up, Facing::Down, Facing::Left, Facing::Right] {
            let (head, angle) = lie_direction(f);
            // Never upright (a bed facing up drew its user standing): at least 45° from it.
            assert!(angle.abs() > std::f32::consts::FRAC_PI_4 && angle.abs() < 3.0 * std::f32::consts::FRAC_PI_4, "{f:?}: {angle}");
            let (dx, dy) = f.dir();
            assert!((head - iso::project(vec2(dx, dy)).normalize()).length() < 1e-5, "{f:?}");
            assert!((vec2(angle.sin(), -angle.cos()) - head).length() < 1e-5, "{f:?}");
        }
    }

    #[test]
    fn a_sleeper_faces_away_from_the_beds_head() {
        use crate::entity::Facing;
        // The sleep clip lies with the head behind the figure: facing the other way puts it where the bed says.
        for (head, faces) in [(Facing::Up, Facing::Down), (Facing::Down, Facing::Up), (Facing::Left, Facing::Right), (Facing::Right, Facing::Left)] {
            assert_eq!(sleeper_facing(head), faces, "{head:?}");
            let ((hx, hy), (fx, fy)) = (head.dir(), sleeper_facing(head).dir());
            assert_eq!((hx + fx, hy + fy), (0.0, 0.0), "{head:?}: the head lies behind the figure");
            // The hips move toward the bed's head, the more the smaller the sleeper, so every head reaches the pillow.
            let spot = vec2(100.0, 100.0);
            let (human, halfling) = (sleeper_place(spot, head, 41.0, 1.0), sleeper_place(spot, head, 27.0, 1.0));
            let along = |p: Vec2| iso::unproject(p - spot).dot(vec2(hx, hy));
            assert!(along(human) > 0.0 && along(halfling) > along(human), "{head:?}");
            assert!((along(human) + HIPS_TO_HEAD * 41.0 - PILLOW).abs() < 1e-3 && (along(halfling) + HIPS_TO_HEAD * 27.0 - PILLOW).abs() < 1e-3);
        }
    }

    /// The game keeps of a sheet's picture what it reads again: the image of doors and windows
    /// (lit at night), the drawn pixels of what a prop shows (the see-through cover), else the
    /// size; the editor (and a game sharing its pictures) everything.
    #[test]
    fn the_game_keeps_of_a_picture_what_it_reads_again() {
        use crate::defs::{BuildingShape, Opening, PropDef, PropState};
        let sp = |sheet: &str| TextureRef { texture: sheet.into(), frame: 0, w: 1, h: 1 };
        let mut db = crate::defs::Database::default();
        let state = PropState { name: "open".into(), texture: sp("chest_open"), solid: false, light: None, model: String::new(), hours: None };
        db.props.push(PropDef { states: vec![state], texture: sp("chest"), ..PropDef::fresh("chest") });
        let house = BuildingShape { openings: vec![Opening { picture: sp("windows"), ..Default::default() }], wall: sp("walls"), ..Default::default() };
        db.props.push(PropDef { building: Some(house), texture: sp("windows"), ..PropDef::fresh("house") });
        assert!(keeps(&db, false).is_none(), "the editor keeps everything");
        let k = keeps(&db, true).expect("the game keeps some");
        assert_eq!((k["chest"], k["chest_open"], k["windows"]), (Keep::Mask, Keep::Mask, Keep::Image));
        assert!(!k.contains_key("walls"), "a wall's picture: its size alone");
    }

    #[test]
    fn inset_keeps_samples_inside_the_frame() {
        let r = inset(Rect::new(32.0, 64.0, 32.0, 48.0));
        assert!(r.x > 32.0 && r.right() < 64.0 && r.y > 64.0 && r.bottom() < 112.0);
        // Half a texel each side: the filter's reach stays in the frame.
        assert_eq!((r.w, r.h), (31.0, 47.0));
        assert_eq!(inset(Rect::new(0.0, 0.0, 0.0, 0.0)).w, 0.0);
    }
}
