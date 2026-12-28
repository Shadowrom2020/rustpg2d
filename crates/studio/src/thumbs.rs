//! Pictures of assets in the editor's UI: an item's icon, a prop's picture, a character as the
//! game draws it. Nothing is copied or drawn again for the UI: egui shows the engine's own
//! textures (a texture of the project, the page of the model atlas a pose was rendered into) with the part
//! that is the asset's.

use std::collections::HashMap;

use editor_core::filestamp::FileStamp;
use editor_core::Workspace;
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use gfx::texture::Texture2D;
use rustpg_engine::defs::{Appearance, TextureRef};
use rustpg_engine::entity::Facing;
use rustpg_engine::refactor::RefKind;
use rustpg_engine::render::model::{Gear, PoseReq};

/// The editor's window ([`set_window`]): pictures waiting for their models ask it to draw again.
static WINDOW: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

/// The window pictures of assets are shown in (once, when it opens).
pub fn set_window(ctx: &egui::Context) {
    let _ = WINDOW.set(ctx.clone());
}

/// The density large previews of poses are rendered at ([`Thumbs::pose`]: the character's and
/// item's workshops), screen pixels per world pixel.
const PREVIEW_DETAIL: f32 = 5.0;

/// A picture: part of a texture egui can draw.
#[derive(Clone, Copy)]
pub struct Thumb {
    pub texture: egui::TextureId,
    pub uv: egui::Rect,
    /// Its size in the texture's pixels.
    pub size: egui::Vec2,
}

impl Thumb {
    /// Paints it into `rect`, as big as fits, standing on the bottom's middle.
    pub fn paint(&self, ui: &egui::Ui, rect: egui::Rect) {
        let k = (rect.width() / self.size.x.max(1.0)).min(rect.height() / self.size.y.max(1.0));
        let size = self.size * k;
        let dest = egui::Rect::from_min_size(egui::pos2(rect.center().x - size.x / 2.0, rect.max.y - size.y), size);
        ui.painter().image(self.texture, dest, self.uv, egui::Color32::WHITE);
    }
}

/// A rendered pose for a large preview.
#[derive(Clone, Copy)]
pub struct Pose {
    pub thumb: Thumb,
    /// Where the figure stands, in the pose's pixels.
    pub feet: egui::Pos2,
    /// From its feet to the top of what is drawn.
    pub height: f32,
    /// How far what is drawn reaches to the side of its feet (the further side).
    pub reach: f32,
}

/// A sheet's frames for a frame picker: how many, and in how many columns.
#[derive(Clone, Copy)]
pub struct SheetFrames {
    pub count: u32,
    pub columns: u32,
}

/// egui's renderer (the window's), which textures are registered with and given back to.
type Renderer = std::sync::Arc<egui::mutex::RwLock<eframe::egui_wgpu::Renderer>>;

/// A texture registered with egui's renderer, given back when it is dropped: what a map tab, a
/// workshop or a preview showed goes with it (a project closed drops them all). Never dropped
/// while the renderer is locked on this thread.
pub struct Registered {
    pub id: egui::TextureId,
    renderer: Renderer,
}

impl Registered {
    pub fn new(rs: &RenderState, view: &eframe::wgpu::TextureView, filter: eframe::wgpu::FilterMode) -> Registered {
        let id = rs.renderer.write().register_native_texture(&rs.device, view, filter);
        Registered { id, renderer: rs.renderer.clone() }
    }
}

impl Drop for Registered {
    fn drop(&mut self) {
        self.renderer.write().free_texture(&self.id);
    }
}

/// The engine's textures as egui knows them. Textures that weren't shown for a while are given
/// back (a page of the model atlas that was thrown away, a reloaded sheet), and all of them when
/// it is dropped (the project closed).
#[derive(Default)]
pub struct Thumbs {
    shown: HashMap<usize, (Texture2D, egui::TextureId, u64)>,
    /// The renderer they were registered with (the first time one was shown).
    renderer: Option<Renderer>,
    /// Ground materials are pictures in memory: their textures, made when first shown.
    materials: HashMap<String, Texture2D>,
    /// Sheets as egui blends them (colours multiplied by their alpha), by the sheet's texture:
    /// made when a sheet is first shown. The engine's own textures keep colour and alpha apart,
    /// which egui would draw with bright fringes around soft edges.
    sheets: HashMap<usize, Texture2D>,
    /// Picture files (icons, portraits) as egui blends them, by their path: read when first shown
    /// and again when the file changed (looked at each time it is shown).
    pictures: HashMap<std::path::PathBuf, (FileStamp, Option<Texture2D>)>,
    /// Structures are drawn when first shown (and again when they changed): placed on a map
    /// of their own and drawn as a map is. By id: what was drawn, and its picture.
    structures: HashMap<String, (rustpg_engine::defs::StructureDef, gfx::Screen)>,
    /// How many structures may still be drawn this frame (a long list fills in over some).
    structures_left: u32,
    frame: u64,
    generation: u64,
}

/// Frames a texture stays known to egui without being shown.
const KEEP_FRAMES: u64 = 600;

impl Thumbs {
    /// Once a frame: forgets what wasn't shown for a while, and everything when the project's
    /// art was loaded again.
    pub fn begin_frame(&mut self, ws: &Workspace, rs: &RenderState) {
        self.frame += 1;
        // (The model atlas renders a few new poses a frame: a long list fills in over some.)
        ws.assets.models.begin_frame();
        let reloaded = ws.assets.generation != self.generation;
        self.generation = ws.assets.generation;
        if reloaded {
            self.materials.clear();
            self.sheets.clear();
            self.pictures.clear();
            self.structures.clear();
        }
        self.structures_left = 2;
        // (Structures that are gone, or renamed.)
        self.structures.retain(|id, _| ws.project.db.structure(id).is_some());
        let frame = self.frame;
        let old: Vec<usize> = self.shown.iter().filter(|(_, (_, _, last))| reloaded || frame - last > KEEP_FRAMES).map(|(k, _)| *k).collect();
        if !old.is_empty() {
            let mut renderer = rs.renderer.write();
            for key in old {
                if let Some((_, id, _)) = self.shown.remove(&key) {
                    renderer.free_texture(&id);
                }
            }
        }
    }

    /// Gives everything back (these pictures aren't shown again).
    pub fn free(&mut self, rs: &RenderState) {
        let mut renderer = rs.renderer.write();
        for (_, (_, id, _)) in self.shown.drain() {
            renderer.free_texture(&id);
        }
    }

    fn id(&mut self, rs: &RenderState, texture: &Texture2D, smooth: bool) -> egui::TextureId {
        let frame = self.frame;
        self.renderer.get_or_insert_with(|| rs.renderer.clone());
        let entry = self.shown.entry(texture.key()).or_insert_with(|| {
            let filter = if smooth { eframe::wgpu::FilterMode::Linear } else { eframe::wgpu::FilterMode::Nearest };
            (texture.clone(), rs.renderer.write().register_native_texture(&rs.device, texture.view(), filter), frame)
        });
        entry.2 = frame;
        entry.1
    }

    /// A texture's frame: its cells of the texture.
    pub fn texture(&mut self, ws: &Workspace, rs: &RenderState, tex: &TextureRef) -> Option<Thumb> {
        let sheet = ws.assets.sheets.get(&tex.texture)?;
        let image = sheet.image.as_ref()?;
        let (w, h) = tex.cells();
        let src = sheet.region(tex.frame, w, h);
        let (tw, th) = (sheet.texture().width(), sheet.texture().height());
        if src.w <= 0.0 || src.h <= 0.0 || src.x + src.w > tw + 0.5 || src.y + src.h > th + 0.5 {
            return None;
        }
        let uv = egui::Rect::from_min_max(egui::pos2(src.x / tw, src.y / th), egui::pos2((src.x + src.w) / tw, (src.y + src.h) / th));
        let texture = self
            .sheets
            .entry(sheet.texture().key())
            .or_insert_with(|| {
                let mut bytes = image.bytes.clone();
                for px in bytes.as_chunks_mut::<4>().0 {
                    let a = px[3] as u32;
                    *px = [(px[0] as u32 * a / 255) as u8, (px[1] as u32 * a / 255) as u8, (px[2] as u32 * a / 255) as u8, px[3]];
                }
                Texture2D::from_rgba8(image.width, image.height, &bytes)
            })
            .clone();
        // Pixel art stays crisp; big painted pictures are shown smaller than they are: smoothed.
        let smooth = src.w.max(src.h) > 80.0;
        Some(Thumb { texture: self.id(rs, &texture, smooth), uv, size: egui::vec2(src.w, src.h) })
    }

    /// A picture file of the project (an icon, a portrait: `rel` from its folder), read when first
    /// shown and again when it changed; `None` when it is missing or no PNG.
    pub fn picture(&mut self, ws: &Workspace, rs: &RenderState, rel: &str) -> Option<Thumb> {
        if rel.is_empty() {
            return None;
        }
        let path = ws.project.path(rel);
        let fresh = self.pictures.get_mut(&path).is_some_and(|(s, _)| s.still_kept(&path));
        if !fresh {
            let stamp = FileStamp::of(&path);
            let texture = std::fs::read(&path).ok().and_then(|b| rustpg_engine::imageio::Rgba::decode(&b).ok()).filter(|im| im.w > 0 && im.h > 0 && im.w.max(im.h) <= 2048).map(|im| {
                let mut bytes = im.px.clone();
                for px in bytes.as_chunks_mut::<4>().0 {
                    let a = px[3] as u32;
                    *px = [(px[0] as u32 * a / 255) as u8, (px[1] as u32 * a / 255) as u8, (px[2] as u32 * a / 255) as u8, px[3]];
                }
                Texture2D::from_rgba8(im.w as u16, im.h as u16, &bytes)
            });
            self.pictures.insert(path.clone(), (stamp, texture));
        }
        let texture = self.pictures.get(&path)?.1.clone()?;
        let size = egui::vec2(texture.width(), texture.height());
        // Pixel art stays crisp; big painted pictures are shown smaller than they are: smoothed.
        let smooth = size.x.max(size.y) > 80.0;
        Some(Thumb { texture: self.id(rs, &texture, smooth), uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), size })
    }

    /// Prop `p` in state `k`: its texture, or the state's 3D model.
    pub fn prop_state(&mut self, ws: &Workspace, rs: &RenderState, p: &rustpg_engine::defs::PropDef, k: usize) -> Option<Thumb> {
        let tex = p.state_look(k).0;
        if !tex.is_empty() {
            return self.texture(ws, rs, tex);
        }
        let model = p.model_at(k);
        if model.is_empty() {
            return None;
        }
        self.figure(ws, rs, &Appearance { model: model.into_owned(), ..Default::default() })
    }

    /// How many frames a sheet has, for a picker of one.
    pub fn frames(&self, ws: &Workspace, sheet: &str) -> Option<SheetFrames> {
        ws.assets.sheets.get(sheet).map(|s| SheetFrames { count: s.count, columns: s.columns.max(1) })
    }

    /// A figure standing still, facing the viewer, as the game draws it.
    /// The models it shows are asked for beside the window first (a list of cards doesn't wait for
    /// all of them): `None` until they have arrived.
    pub fn figure(&mut self, ws: &Workspace, rs: &RenderState, look: &Appearance) -> Option<Thumb> {
        let models = &ws.assets.models;
        let needs = rustpg_engine::runtime::needs::look_needs(&ws.project.db, look, &Gear::default());
        if !models.all_loaded(&needs) {
            models.need_beside(&needs, rustpg_engine::threads::THREADS_BESIDE);
            // (Drawn again soon: what arrived is taken in the next frame's `begin_frame`.)
            if let Some(ctx) = WINDOW.get() {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
            return None;
        }
        let look = models.look_of(look);
        let req = PoseReq { look: &look, gear: &Gear::default(), anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
        let cell = models.pose(&ws.project.db, &req)?;
        // The part of the pose the figure covers: a person and a cow both fill their box.
        let (texture, uv, _) = models.cell_texture(&cell)?;
        let (pw, ph) = (texture.width(), texture.height());
        let d = cell.drawn;
        let min = egui::pos2(uv.x + d.x / pw, uv.y + d.y / ph);
        Some(Thumb { texture: self.id(rs, &texture, true), uv: egui::Rect::from_min_size(min, egui::vec2(d.w / pw, d.h / ph)), size: egui::vec2(d.w, d.h) })
    }

    /// A pose of a look with what it wears and holds, for a large preview: all of the rendered
    /// pose, where its feet are in it and how tall the figure is drawn (pixels of the pose):
    /// held items and swung limbs reach beyond the figure, the feet keep their place.
    pub fn pose(&mut self, ws: &Workspace, rs: &RenderState, req: &PoseReq) -> Option<Pose> {
        let models = &ws.assets.models;
        // (Shown a few times larger than in the game at 1080p: drawn finer.)
        let cell = models.picture(&ws.project.db, req, PREVIEW_DETAIL)?;
        let (texture, uv, _) = models.cell_texture(&cell)?;
        let (pw, ph) = (texture.width(), texture.height());
        let thumb = Thumb { texture: self.id(rs, &texture, true), uv: egui::Rect::from_min_size(egui::pos2(uv.x, uv.y), egui::vec2(uv.w, uv.h)), size: egui::vec2(uv.w * pw, uv.h * ph) };
        Some(Pose { thumb, feet: egui::pos2(cell.feet.x, cell.feet.y), height: (cell.feet.y - cell.drawn.y).max(1.0), reach: (cell.feet.x - cell.drawn.x).max(cell.drawn.x + cell.drawn.w - cell.feet.x).max(1.0) })
    }

    /// A ground material: the first frame of its texture.
    fn material(&mut self, ws: &Workspace, rs: &RenderState, id: &str) -> Option<Thumb> {
        let image = ws.assets.materials.get(id)?;
        let frames = ws.assets.material_frames.get(id).copied().unwrap_or(1).max(1) as f32;
        let texture = self.materials.entry(id.to_string()).or_insert_with(|| Texture2D::from_image(image)).clone();
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0 / frames, 1.0));
        Some(Thumb { texture: self.id(rs, &texture, false), uv, size: egui::vec2(image.width as f32 / frames, image.height as f32) })
    }

    /// A structure as it stands on a map: its ground, what lies and stands on it.
    fn structure(&mut self, ws: &Workspace, rs: &RenderState, id: &str) -> Option<Thumb> {
        use gfx::prelude::*;
        let def = ws.project.db.structure(id)?;
        if !self.structures.get(id).is_some_and(|(drawn, _)| drawn == def) {
            if self.structures_left == 0 || ws.gpu == editor_core::Gpu::No {
                // (Its old picture until its turn comes.)
                return self.structures.get(id).map(|(_, screen)| screen.texture().clone()).map(|t| Thumb { texture: self.id(rs, &t, true), uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), size: egui::vec2(t.width(), t.height()) });
            }
            self.structures_left -= 1;
            let ts = ws.ts();
            // A map a tile larger on every side, the structure in its middle.
            let mut map = rustpg_engine::map::Map::new("@structure", def.w + 2, def.h + 2);
            def.place(&mut map, 1, 1);
            let (w, h) = (def.w as f32 * ts, def.h as f32 * ts);
            let screen_size = vec2(240.0, 200.0);
            let center = vec2(ts + w / 2.0, ts + h / 2.0);
            let zoom = crate::scene::Look::fit(w, h + 2.0 * ts, screen_size).min(2.0);
            let look = crate::scene::Look { center, zoom, screen: screen_size };
            // (What stands on it rises above its ground: the ground a little lower in the picture.)
            let look = crate::scene::Look { center: center - look.pan(vec2(0.0, ts * zoom * 0.6)), ..look };
            // (Its models side by side first, as a map's.)
            let needs = rustpg_engine::runtime::needs::map_needs(&ws.project.db, &map, true);
            if !ws.assets.models.all_loaded(&needs) {
                ws.assets.models.need(&needs);
            }
            let scene = crate::scene::Scene { db: &ws.project.db, assets: &ws.assets, look, hour: None, softness: ws.project.config.shadow_softness, whole_walls: false, outlined: Default::default() };
            let mut screen = self.structures.remove(id).map_or_else(|| gfx::Screen::new(screen_size.x as u32, screen_size.y as u32, 1.0), |(_, s)| s);
            let mut input = gfx::input::Input::default();
            gfx::with_screen(&mut screen, &mut input, || {
                clear_background(Color::from_rgba(38, 40, 46, 255));
                set_camera(&look.ground());
                let view = look.visible();
                rustpg_engine::render::ground::GroundRenderer::new().draw(&map, scene.db, scene.assets, view, WHITE);
                scene.draw_objects(&map, view, false, WHITE, false, &crate::scene::Hide::default(), &[]);
            });
            self.structures.insert(id.to_string(), (def.clone(), screen));
        }
        let t = self.structures.get(id)?.1.texture().clone();
        Some(Thumb { texture: self.id(rs, &t, true), uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), size: egui::vec2(t.width(), t.height()) })
    }

    /// The picture of a definition; `None` for what has none (a sound, a quest).
    pub fn of(&mut self, ws: &Workspace, rs: &RenderState, kind: RefKind, id: &str) -> Option<Thumb> {
        let db = &ws.project.db;
        match kind {
            RefKind::Item => self.picture(ws, rs, &db.item(id)?.icon),
            RefKind::Spell => self.picture(ws, rs, &db.spell(id)?.icon),
            RefKind::Vehicle => self.picture(ws, rs, &db.vehicle(id)?.picture),
            RefKind::Feat => self.picture(ws, rs, &db.feat(id)?.icon),
            RefKind::God => self.picture(ws, rs, &db.god(id)?.icon),
            // (A style as a building of it looks.)
            RefKind::BuildingStyle => {
                let p = db.props.iter().find(|p| p.model.is_empty() && p.building.as_ref().is_some_and(|b| b.style == id))?;
                self.figure(ws, rs, &Appearance { model: rustpg_engine::building::model_id(&p.id), ..Default::default() })
            }
            RefKind::Achievement => self.picture(ws, rs, &db.achievements.iter().find(|a| a.id == id)?.icon),
            // (Its picture file; else its texture on the map; else, drawn as a 3D model, the model.)
            RefKind::Prop => {
                let p = db.prop(id)?;
                if !p.picture.is_empty() {
                    return self.picture(ws, rs, &p.picture);
                }
                if !p.texture.is_empty() {
                    return self.texture(ws, rs, &p.texture);
                }
                (0..=p.states.len()).find_map(|k| Some(p.model_at(k)).filter(|m| !m.is_empty())).and_then(|m| self.figure(ws, rs, &Appearance { model: m.into_owned(), ..Default::default() })).or_else(|| p.states.first().and_then(|s| self.texture(ws, rs, &s.texture)))
            }
            RefKind::Texture => self.texture(ws, rs, &TextureRef::new(id, 0)),
            RefKind::Character => {
                let c = db.character(id)?;
                self.figure(ws, rs, &c.appearance).or_else(|| self.picture(ws, rs, &c.portrait))
            }
            RefKind::Model => self.figure(ws, rs, &Appearance { model: id.to_string(), ..Default::default() }),
            RefKind::Race => {
                let r = db.race(id)?;
                let body = r.bodies_male.first().or(r.bodies_female.first())?;
                self.figure(ws, rs, &Appearance { model: body.clone(), ..Default::default() })
            }
            RefKind::Material => self.material(ws, rs, id),
            RefKind::Structure => self.structure(ws, rs, id),
            _ => None,
        }
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        if let (Some(r), false) = (&self.renderer, self.shown.is_empty()) {
            let mut renderer = r.write();
            for (_, (_, id, _)) in self.shown.drain() {
                renderer.free_texture(&id);
            }
        }
    }
}

/// The pictures a form shows, of the project it edits.
pub struct Pics<'a> {
    pub thumbs: &'a mut Thumbs,
    pub ws: &'a Workspace,
    pub rs: &'a RenderState,
    /// The asset library's pictures, for the pickers' *From library…* (`None`: names only).
    pub lib: Option<&'a mut crate::librarypage::LibPictures>,
}

impl crate::form::Pictures for Pics<'_> {
    fn texture(&mut self, tex: &TextureRef) -> Option<Thumb> {
        self.thumbs.texture(self.ws, self.rs, tex)
    }

    fn of(&mut self, kind: RefKind, id: &str) -> Option<Thumb> {
        self.thumbs.of(self.ws, self.rs, kind, id)
    }

    fn frames(&self, sheet: &str) -> Option<SheetFrames> {
        self.thumbs.frames(self.ws, sheet)
    }

    fn library(&mut self, kind: RefKind, id: &str) -> Option<Thumb> {
        self.lib.as_mut()?.of(self.ws, self.rs, kind, id)
    }
}

/// A box of `side` points with the picture `thumb` gives in it; the picture is only asked for
/// while the box can be seen (a long list asks for what is on screen).
pub fn boxed(ui: &mut egui::Ui, side: f32, thumb: impl FnOnce() -> Option<Thumb>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        if let Some(t) = thumb() {
            t.paint(ui, rect);
        }
    }
    response
}

/// A sound's stand-in for a picture: a waveform's bars drawn into `rect`, their heights made
/// from its id (each sound its own, the same every time; no picture is read).
pub fn sound_bars(painter: &egui::Painter, rect: egui::Rect, id: &str, color: egui::Color32) {
    // (FNV-1a over the id, then a step of a small generator per bar.)
    let mut h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let bars = 9;
    let step = rect.width() / bars as f32;
    let width = (step * 0.55).max(1.0);
    for k in 0..bars {
        h ^= h << 13;
        h ^= h >> 7;
        h ^= h << 17;
        // (Louder in the middle, as a short sound mostly is.)
        let middle = 1.0 - ((k as f32 + 0.5) / bars as f32 - 0.5).abs() * 1.2;
        let loud = (0.25 + 0.75 * (h % 1000) as f32 / 1000.0) * middle.max(0.2);
        let x = rect.left() + step * (k as f32 + 0.5);
        let half = (rect.height() * 0.5 * loud).max(1.0);
        painter.rect_filled(egui::Rect::from_center_size(egui::pos2(x, rect.center().y), egui::vec2(width, 2.0 * half)), width * 0.5, color);
    }
}

/// Whether definitions of `kind` have pictures ([`Thumbs::of`]).
pub fn has_pictures(kind: RefKind) -> bool {
    matches!(kind, RefKind::Item | RefKind::Spell | RefKind::Achievement | RefKind::Feat | RefKind::God | RefKind::BuildingStyle | RefKind::Prop | RefKind::Texture | RefKind::Character | RefKind::Model | RefKind::Race | RefKind::Material | RefKind::Structure)
}

/// A card to click: a picture with a name under it.
pub fn card(ui: &mut egui::Ui, name: &str, id: &str, selected: bool, mark: Option<egui::Color32>, thumb: impl FnOnce() -> Option<Thumb>) -> egui::Response {
    card_with_id(ui, name, id, false, selected, mark, thumb)
}

/// [`card`], with the id under the name when `with_id` (several have that name): the bodies of
/// the figures are all called *Slim*, *Strong* or *Heavy*.
pub fn card_with_id(ui: &mut egui::Ui, name: &str, id: &str, with_id: bool, selected: bool, mark: Option<egui::Color32>, thumb: impl FnOnce() -> Option<Thumb>) -> egui::Response {
    let size = egui::vec2(104.0, 112.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if with_id { format!("{name}  ({id})") } else { name.to_string() }));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.style().interact(&response);
    let fill = if selected {
        ui.visuals().selection.bg_fill.gamma_multiply(0.45)
    } else if response.hovered() {
        visuals.bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    if selected {
        ui.painter().rect_stroke(rect, 4.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    let picture = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 6.0), egui::vec2(80.0, 80.0));
    if let Some(t) = thumb() {
        t.paint(ui, picture);
    }
    // (Something is wrong with it, or nothing uses it: a dot in its corner.)
    if let Some(color) = mark {
        ui.painter().circle_filled(rect.right_top() + egui::vec2(-10.0, 10.0), 4.0, color);
    }
    // (One line: a long name is cut at the card's edge.)
    let line = |text: &str, up: f32, color: egui::Color32| {
        let galley = ui.painter().layout(text.to_string(), egui::TextStyle::Small.resolve(ui.style()), color, rect.width() - 8.0);
        let pos = egui::pos2(rect.center().x - galley.size().x.min(rect.width() - 8.0) / 2.0, rect.max.y - up);
        ui.painter().with_clip_rect(egui::Rect::from_min_max(egui::pos2(rect.min.x + 4.0, pos.y - 2.0), egui::pos2(rect.max.x - 4.0, pos.y + 14.0))).galley(pos, galley, color);
    };
    if with_id {
        line(name, 26.0, ui.visuals().text_color());
        line(id, 14.0, ui.visuals().weak_text_color());
    } else {
        line(name, 22.0, ui.visuals().text_color());
    }
    response.on_hover_text(if name == id { name.to_string() } else { format!("{name}  ({id})") })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::egui_wgpu::{self, wgpu};
    use std::sync::Arc;

    /// egui's renderer on a graphics device of the test's own, as the window's (`None`: no adapter,
    /// skipped unless `RUSTPG_GPU_TESTS=1`).
    fn render_state() -> Option<RenderState> {
        let (instance, adapter, device, queue) = match gfx::gpu::headless_parts() {
            Ok(parts) => parts,
            Err(e) => {
                assert!(!crate::golden::gpu_required(), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return None;
            }
        };
        gfx::init(device.clone(), queue.clone(), 16, 16, &gfx::conf::Conf::default());
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::PREDICTABLE);
        Some(RenderState { adapter: adapter.clone(), available_adapters: vec![adapter], instance, device, queue, target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(renderer)) })
    }

    /// Two pictures (PNG files) of as many bytes.
    pub(crate) fn two_pictures() -> (Vec<u8>, Vec<u8>) {
        let of = |px: [u8; 4]| rustpg_engine::imageio::Rgba { w: 4, h: 4, px: px.repeat(16) }.encode().unwrap();
        let (one, other) = (of([200, 10, 20, 255]), of([20, 10, 200, 255]));
        assert!(one != other && one.len() == other.len());
        (one, other)
    }

    /// `path` written with `bytes` in place of as many others, within the same step of the file system's clock (with
    /// `editor_core::filestamp::coarse_clock_here`).
    pub(crate) fn rewrite_at_once(path: &std::path::Path, bytes: &[u8]) {
        let m = std::fs::metadata(path).unwrap();
        assert_eq!(m.len(), bytes.len() as u64);
        std::fs::write(path, bytes).unwrap();
        std::fs::File::options().write(true).open(path).unwrap().set_modified(m.modified().unwrap()).unwrap();
    }

    #[test]
    fn a_picture_file_written_again_at_once_is_read_again() {
        let Some(rs) = render_state() else { return };
        editor_core::filestamp::coarse_clock_here(true);
        let dir = std::env::temp_dir().join(format!("rustpg-thumbs-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let (one, other) = two_pictures();
        let file = dir.join("again.png");
        let mut t = Thumbs::default();
        assert!(t.picture(&ws, &rs, "again.png").is_none(), "none yet");
        std::fs::write(&file, one).unwrap();
        let first = t.picture(&ws, &rs, "again.png").unwrap().texture;
        assert_eq!(t.picture(&ws, &rs, "again.png").unwrap().texture, first, "read once");
        rewrite_at_once(&file, &other);
        assert_ne!(t.picture(&ws, &rs, "again.png").unwrap().texture, first, "the new one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_window_had_egui_show_is_given_back_with_it() {
        let Some(rs) = render_state() else { return };
        let known = |id: &egui::TextureId| rs.renderer.read().texture(id).is_some();
        let (a, b) = (Texture2D::from_rgba8(4, 4, &[255; 64]), Texture2D::from_rgba8(8, 8, &[128; 256]));
        // Pictures of assets: given back when the window's parts are dropped (a project closed).
        let mut thumbs = Thumbs::default();
        let ids = [thumbs.id(&rs, &a, true), thumbs.id(&rs, &b, false)];
        assert!(ids.iter().all(known));
        drop(thumbs);
        assert!(!ids.iter().any(known), "the pictures of assets were given back");
        // A map tab's, a workshop's, a preview's picture.
        let r = Registered::new(&rs, a.view(), wgpu::FilterMode::Linear);
        let id = r.id;
        assert!(known(&id));
        drop(r);
        assert!(!known(&id), "a map tab's picture was given back");
    }

    /// Cards of things with one name say their ids too (E13 of the editor's complete test).
    #[test]
    fn a_card_of_a_shared_name_says_its_id() {
        use egui_kittest::kittest::Queryable;
        let mut h = egui_kittest::Harness::new_ui(|ui| {
            ui.horizontal(|ui| {
                card_with_id(ui, "Slim", "hero", true, false, None, || None);
                card_with_id(ui, "Slim", "elf_f", true, false, None, || None);
                card(ui, "Sword", "sword", false, None, || None);
            });
        });
        h.run();
        h.get_by_label("Slim  (hero)");
        h.get_by_label("Slim  (elf_f)");
        h.get_by_label("Sword");
    }
}
