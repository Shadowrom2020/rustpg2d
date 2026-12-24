//! Lighting: darkens the world by the map's ambient light (time of day outdoors, constant in
//! dungeons) and adds soft circles of light around light sources. A light map (ambient color
//! plus the lights) is drawn into a render target with the world camera, then multiplied over
//! the screen.
//!
//! Lit windows ([`LitPane`]) are no light of the light map: the world pass only marks where a pane
//! is ([`crate::render::Assets::draw_lit_windows`]) in the screen's alpha (0 where it shows at
//! full strength; whatever is drawn later in front of it writes its own alpha back), writing no
//! colour, and after the light map is multiplied in, the light pass draws the panes where that
//! mark says they show, so they keep their own colours at night and nothing in front of them
//! lights up. Drawn once: a colour painted in the world too would be darkened by the light map but
//! not to nothing where the night isn't black, and count twice. A pane's strength is how brightly
//! the windows glow times how see-through its building is drawn (faded over the hero): the mark
//! carries it into the light pass, so a faded house's panes fade with it (its pool of light on the
//! ground stays: the light is still on inside). Panes are only marked when the windows glow
//! ([`window_light`] above 0), which needs a dark map ([`ambient`] not `None`): the light pass
//! then always follows.

use gfx::material::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use gfx::prelude::*;

use crate::defs::LightSpec;
use crate::map::{LightMode, MapLighting};

/// 0..1 daylight at `hour`: 1 from 7 to 18, 0 from 21 to 5, ramping at dawn and dusk.
pub fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    let ramp = |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
    if h < 12.0 {
        ramp(5.0, 7.0, h)
    } else {
        1.0 - ramp(18.0, 21.0, h)
    }
}

/// Night by the clock (used by scripts and the HUD).
pub fn is_night(hour: f32) -> bool {
    daylight(hour) < 0.5
}

/// How light a room is where no lamp, fire or window reaches (a map lit *Indoors*): dim corners,
/// never pitch black (the user's choice of 2026-12-09: 0.16).
pub const INDOOR_FILL: Vec3 = Vec3::new(0.16, 0.16, 0.17);

/// The color the unlit world is multiplied with; `None` = no darkness at all. Everything that
/// asks how dark a map is asks here (the light pass, the map view's preview, stealth's light at
/// the hero), so they agree.
pub fn ambient(l: MapLighting, hour: f32) -> Option<Color> {
    let darkness = l.darkness.clamp(0.0, 1.0);
    let (k, night, warm) = match l.mode {
        LightMode::Bright => return None,
        LightMode::Outdoor => {
            let d = daylight(hour);
            // A warm tint while the light changes at dawn and dusk.
            (darkness * (1.0 - d), Vec3::from(l.night_rgb()), d * (1.0 - d) * 4.0 * darkness)
        }
        LightMode::Dark => (darkness, vec3(0.0, 0.0, 0.0), 0.0),
        // (Inside: the fill alone; the daylight through the windows comes as light of its own,
        // `render::interior`.)
        LightMode::Indoors => return Some(Color::new(INDOOR_FILL.x, INDOOR_FILL.y, INDOOR_FILL.z, 1.0)),
    };
    if k <= 0.002 && warm <= 0.002 {
        return None;
    }
    let c = vec3(1.0, 1.0, 1.0).lerp(night, k) * vec3(1.0, 1.0 - warm * 0.12, 1.0 - warm * 0.3);
    Some(Color::new(c.x, c.y, c.z, 1.0))
}

/// How brightly the windows of lived-in buildings glow from inside at `hour` on a map lit `l`
/// ([`crate::defs::BuildingShape::lit_windows`]): 0 (by day, or on a map that never gets dark)
/// to 1. They light up as the world darkens, by the same clock: on an *Outdoor* map with the
/// dusk's ramp of [`daylight`] (fully lit from 21 on) until the house goes to bed: they fade
/// from 23:30 and are dark from 0:30 until the next dusk. On a *Dark* map always.
pub fn window_light(l: MapLighting, hour: f32) -> f32 {
    if ambient(l, hour).is_none() {
        return 0.0;
    }
    match l.mode {
        LightMode::Bright => 0.0,
        LightMode::Outdoor => {
            let h = hour.rem_euclid(24.0);
            // Awake: all evening, fading around midnight; the small hours and the dawn stay dark.
            let awake = if h >= 12.0 { 1.0 - ((h - 23.5) / 1.0).clamp(0.0, 1.0) } else { 1.0 - ((h + 0.5) / 1.0).clamp(0.0, 1.0) };
            (1.0 - daylight(hour)) * awake
        }
        LightMode::Dark => 1.0,
        // (Buildings seen from inside a building: as by the clock outdoors.)
        LightMode::Indoors => window_light(MapLighting { mode: LightMode::Outdoor, darkness: 1.0, ..l }, hour),
    }
}

/// A window pane lit from inside ([`crate::building::SeenWindow::pane`]): its corners where the
/// ground camera shows them (bottom left, bottom right, top right, top left as seen from outside),
/// its lit picture ([`crate::building::lit_picture`]) and where in it the window is (texture
/// coordinates: the top left corner and the size).
#[derive(Clone, Debug)]
pub struct LitPane {
    pub corners: [Vec2; 4],
    pub texture: Texture2D,
    pub uv: Rect,
}

impl LitPane {
    /// A pane's four corners `corners` (as [`LitPane::corners`], in the coordinates it is drawn
    /// in) with their picture's corners in `uv`, in `color`.
    pub fn vertices(corners: [Vec2; 4], uv: Rect, color: Color) -> [gfx::models::Vertex; 4] {
        // (A hair inside the picture: nearest sampling on its edge could take the next one.)
        let (u0, u1, v0, v1) = (uv.x + uv.w * 0.002, uv.x + uv.w * 0.998, uv.y + uv.h * 0.002, uv.y + uv.h * 0.998);
        let uvs = [(u0, v1), (u1, v1), (u1, v0), (u0, v0)];
        let mut out = [gfx::models::Vertex::new(0.0, 0.0, 0.0, 0.0, 0.0, color); 4];
        for (v, (p, (u, w))) in out.iter_mut().zip(corners.into_iter().zip(uvs)) {
            *v = gfx::models::Vertex::new(p.x, p.y, 0.0, u, w, color);
        }
        out
    }

    /// Marks the pane over its window in the world (with the camera its corners are in) at
    /// `strength` (0..1: how brightly the windows glow times how see-through its building is
    /// drawn) in the screen's alpha for [`LightPass::draw_with_panes`] ([`pane_mark`]), which then
    /// draws it at that strength. Nothing of its colour is drawn here.
    pub fn draw_marked(&self, strength: f32) {
        let (Some(base), Some(mark)) = (pane_base(), pane_mark()) else { return };
        // The screen's alpha under it full first: a see-through building drawn there left less,
        // and the mark would start from that (the pane lit brighter than its building).
        gl_use_material(&base);
        gfx::models::draw_geometry(&LitPane::vertices(self.corners, self.uv, WHITE), &PANE_TRIANGLES, Some(&self.texture));
        let col = Color::new(1.0, 1.0, 1.0, strength.clamp(0.0, 1.0));
        gl_use_material(&mark);
        gfx::models::draw_geometry(&LitPane::vertices(self.corners, self.uv, col), &PANE_TRIANGLES, Some(&self.texture));
        gl_use_default_material();
    }
}

/// The two triangles of a pane's four corners.
pub const PANE_TRIANGLES: [u16; 6] = [0, 1, 2, 0, 2, 3];

/// The material that readies the screen's alpha under a lit pane for its mark ([`pane_mark`]):
/// sets it to 1 where the pane's picture is, writing no colour. What was drawn there before lies
/// behind the pane; a see-through building (faded over the hero) leaves less than 1 there (the
/// usual blending: alpha² + the alpha before × (1 - alpha)).
pub fn pane_base() -> Option<Material> {
    kept(&PANE_BASE, || {
        load_material(
            ShaderSource::Wgsl { source: DEFAULT_SHADER },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
                    alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)),
                    color_write: (false, false, false, true),
                },
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("[render] lit window shader: {e}"))
        .ok()
    })
}

/// The material a lit pane is marked with over its window in the world: the screen's alpha as
/// `1 - its opacity` (the strength, in the vertex colour's alpha), which whatever is drawn in
/// front of it later writes back ([`LightPass::draw_with_panes`]); no colour (the light pass alone
/// draws the pane). The alpha under it is full first ([`pane_base`]), so the mark is the pane's
/// own strength.
pub fn pane_mark() -> Option<Material> {
    kept(&PANE_MARK, || {
        load_material(
            ShaderSource::Wgsl { source: DEFAULT_SHADER },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
                    alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                    color_write: (false, false, false, true),
                },
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("[render] lit window shader: {e}"))
        .ok()
    })
}

thread_local! {
    /// [`pane_base`]'s and [`pane_mark`]'s materials, made the first time they are asked for.
    static PANE_BASE: std::cell::RefCell<Option<Option<Material>>> = const { std::cell::RefCell::new(None) };
    static PANE_MARK: std::cell::RefCell<Option<Option<Material>>> = const { std::cell::RefCell::new(None) };
}

/// The material kept in `cell`, made by `make` the first time.
fn kept(cell: &'static std::thread::LocalKey<std::cell::RefCell<Option<Option<Material>>>>, make: impl FnOnce() -> Option<Material>) -> Option<Material> {
    cell.with(|m| m.borrow_mut().get_or_insert_with(make).clone())
}

/// Lets go of the lit panes' materials ([`super::release`]).
pub(crate) fn release() {
    PANE_BASE.with(|m| m.borrow_mut().take());
    PANE_MARK.with(|m| m.borrow_mut().take());
}

/// The ambient light a hero with darkvision sees: dark places lifted towards a dim, cool grey
/// (the SRD: darkness as dim light, in shades of grey), bright light unchanged.
pub fn darkvision(ambient: Option<Color>) -> Option<Color> {
    let c = ambient?;
    let v = vec3(c.r, c.g, c.b);
    let lum = 0.299 * v.x + 0.587 * v.y + 0.114 * v.z;
    let grey = vec3(lum, lum, lum).lerp(vec3(0.6, 0.62, 0.66), 0.7);
    let out = v.max(v.lerp(grey, 0.75));
    Some(Color::new(out.x, out.y, out.z, 1.0))
}

/// A light source in world pixels.
#[derive(Clone, Debug)]
pub struct Light {
    /// Where its circle lies on the ground (the light map's).
    pub pos: Vec2,
    pub spec: LightSpec,
    /// Varies the flicker between sources.
    pub seed: f32,
    /// Where it shines from in three dimensions (`render::scene3d::lamps`): the ground point under
    /// it and its height (world pixels). The circle lies north of a lamp's foot by about its
    /// height, so that it is drawn round the flame; the 3D light stands over the foot.
    pub under: Vec2,
    pub height: f32,
}

/// How high a light without a height of its own shines from (world pixels).
const LOW_LIGHT: f32 = 16.0;

impl Light {
    pub fn new(pos: Vec2, spec: &LightSpec) -> Self {
        Light { pos, spec: spec.clone(), seed: (pos.x * 0.37 + pos.y * 0.71).fract() * 100.0, under: pos, height: LOW_LIGHT }
    }

    /// The light of something standing at `feet`: where its spec puts it, else `lift` pixels
    /// to the north (the rule for that kind of thing).
    pub fn of(feet: Vec2, lift: f32, spec: &LightSpec) -> Self {
        let off = Vec2::from(spec.offset_or(lift));
        let l = Light::new(feet + off, spec);
        // (Lifted north: as high over the feet; else low where its circle is.)
        if off.y < 0.0 {
            return Light { under: vec2(l.pos.x, feet.y), height: -off.y, ..l };
        }
        l
    }

    /// Its radius (world pixels) and strength at time `t` (seconds), flickering as its spec says,
    /// for tiles `ts` pixels wide.
    pub fn now(&self, ts: f32, t: f64) -> (f32, f32) {
        let mut r = self.spec.radius.max(0.1) * ts;
        let mut i = self.spec.intensity.clamp(0.0, 1.0);
        if self.spec.flicker {
            let t = t as f32 + self.seed;
            r *= 1.0 + 0.05 * (t * 9.1).sin() + 0.03 * (t * 23.7).sin();
            i *= 0.92 + 0.08 * (t * 15.3).sin();
        }
        (r, i)
    }
}

/// Draws darkness and lights; keeps its render target and textures between frames.
pub struct LightPass {
    rt: Option<(RenderTarget, u32, u32)>,
    glow: Texture2D,
    multiply: Option<Material>,
    /// Draws lit panes where the screen's alpha says they show ([`pane_mark`]), and sets it back.
    panes: Option<Material>,
    /// The pictures of daylight's patches indoors: the sun's (with mullions), the sky's
    /// ([`super::interior::patch_picture`]).
    patch_pictures: Option<(Texture2D, Texture2D)>,
}

impl Default for LightPass {
    fn default() -> Self {
        Self::new()
    }
}

impl LightPass {
    pub fn new() -> Self {
        // Soft round glow: opaque white in the middle fading out to the edge.
        const N: u16 = 128;
        let mut img = Image::gen_image_color(N, N, Color::new(1.0, 1.0, 1.0, 0.0));
        let c = N as f32 / 2.0;
        for y in 0..N {
            for x in 0..N {
                let d = (vec2(x as f32 + 0.5, y as f32 + 0.5) - vec2(c, c)).length() / c;
                // Full light over the inner part, then a smooth fade to the edge.
                let a = ((1.0 - d) * 1.8).clamp(0.0, 1.0);
                let a = a * a * (3.0 - 2.0 * a);
                img.set_pixel(x as u32, y as u32, Color::new(1.0, 1.0, 1.0, a));
            }
        }
        let glow = Texture2D::from_image(&img);
        glow.set_filter(FilterMode::Linear);
        // Multiplies the screen with the light map: result = screen color × light color.
        let multiply = load_material(
            ShaderSource::Wgsl { source: DEFAULT_SHADER },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::DestinationColor), BlendFactor::Zero)),
                    // (The screen's alpha stays: it marks the lit panes.)
                    alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("[render] lighting shader: {e}"))
        .ok();
        // A lit pane over the darkened screen: its own colour where the screen's alpha is 0 (it
        // showed there), the screen's where it is 1 (something stood in front); the alpha back
        // to 1 where the pane's picture is.
        let panes = load_material(
            ShaderSource::Wgsl { source: DEFAULT_SHADER },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::OneMinusValue(BlendValue::DestinationAlpha), BlendFactor::Value(BlendValue::DestinationAlpha))),
                    alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("[render] lit window shader: {e}"))
        .ok();
        LightPass { rt: None, glow, multiply, panes, patch_pictures: None }
    }

    /// Darkens what was drawn with `cam` by `ambient` and lights `lights` (call after the world,
    /// before the UI). `ts` = tile size in pixels (light radii are in tiles), `t` = time.
    pub fn draw(&mut self, cam: &Camera2D, ambient: Color, lights: &[Light], ts: f32, t: f64) {
        self.draw_with_panes(cam, ambient, lights, &[], ts, t);
    }

    /// [`LightPass::draw`], then the window panes lit from inside where they show (drawn with the
    /// world camera `cam` over the screen: see the module's notes).
    pub fn draw_with_panes(&mut self, cam: &Camera2D, ambient: Color, lights: &[Light], panes: &[LitPane], ts: f32, t: f64) {
        self.draw_indoors(cam, ambient, &[], &[], lights, panes, ts, t);
    }

    /// [`LightPass::draw_with_panes`] inside a building (`render::interior`): over the ambient
    /// first the rooms' fills of daylight (`fills`: rectangles of the ground and their colours,
    /// the strength in the alpha), then the windows' patches, then the lights.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_indoors(&mut self, cam: &Camera2D, ambient: Color, fills: &[(Rect, Color)], patches: &[super::interior::Patch], lights: &[Light], panes: &[LitPane], ts: f32, t: f64) {
        // (Its picture is the frame's alone.)
        if gfx::unseen() {
            return;
        }
        // Half resolution: lights are soft anyway.
        let (w, h) = ((screen_width() / 2.0).max(1.0) as u32, (screen_height() / 2.0).max(1.0) as u32);
        if self.rt.as_ref().is_none_or(|r| (r.1, r.2) != (w, h)) {
            let rt = render_target(w, h);
            rt.texture.set_filter(FilterMode::Linear);
            self.rt = Some((rt, w, h));
        }
        let rt = self.rt.as_ref().unwrap().0.clone();
        let lc = Camera2D { target: cam.target, zoom: cam.zoom, rotation: cam.rotation, offset: cam.offset, render_target: Some(rt.clone()), viewport: None };
        set_camera(&lc);
        clear_background(ambient);
        let view = super::camera_view(cam);
        for (r, c) in fills {
            if r.overlaps(&view) {
                draw_rectangle(r.x, r.y, r.w, r.h, *c);
            }
        }
        if !patches.is_empty() {
            let (sun, sky) = self.patch_pictures.get_or_insert_with(|| {
                let make = |soft, bars| {
                    let t = Texture2D::from_image(&super::interior::patch_picture(soft, bars));
                    t.set_filter(FilterMode::Linear);
                    t
                };
                (make(0.12, true), make(0.35, false))
            });
            for p in patches {
                let b = p.bounds();
                if !b.overlaps(&view) {
                    continue;
                }
                let col = Color::new(p.color.x, p.color.y, p.color.z, p.strength.clamp(0.0, 1.0));
                let c = p.corners();
                let mut v = LitPane::vertices([c[0], c[1], c[2], c[3]], Rect::new(0.0, 0.0, 1.0, 1.0), col);
                // (The patch's u along its first edge, v up its second: the picture's rows from its sill.)
                for (vert, (u, w)) in v.iter_mut().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
                    vert.uv = Vec2::new(u, w);
                }
                gfx::models::draw_geometry(&v, &PANE_TRIANGLES, Some(if p.direct { &*sun } else { &*sky }));
            }
        }
        for l in lights {
            let (r, i) = l.now(ts, t);
            if l.pos.x + r < view.x || l.pos.x - r > view.right() || l.pos.y + r < view.y || l.pos.y - r > view.bottom() {
                continue;
            }
            let [cr, cg, cb] = l.spec.color;
            let col = Color::new(cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, i);
            let params = DrawTextureParams { dest_size: Some(vec2(r * 2.0, r * 2.0)), ..Default::default() };
            draw_texture_ex(&self.glow, l.pos.x - r, l.pos.y - r, col, params);
        }
        set_default_camera();
        let full = DrawTextureParams { dest_size: Some(vec2(screen_width(), screen_height())), ..Default::default() };
        static DEBUG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *DEBUG.get_or_init(|| std::env::var("RUSTPG_LIGHTMAP_DEBUG").is_ok()) {
            draw_texture_ex(&rt.texture, 0.0, 0.0, WHITE, full);
            return;
        }
        match &self.multiply {
            Some(m) => {
                gl_use_material(m);
                draw_texture_ex(&rt.texture, 0.0, 0.0, WHITE, full);
                gl_use_default_material();
            }
            // Without the shader: a plain dark overlay (no light circles).
            None => draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 1.0 - (ambient.r + ambient.g + ambient.b) / 3.0)),
        }
        // The lit panes, where nothing stood in front of them.
        if let (Some(m), false) = (&self.panes, panes.is_empty()) {
            set_camera(cam);
            gl_use_material(m);
            for p in panes {
                let c = p.corners;
                let (lo, hi) = c.iter().fold((c[0], c[0]), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
                if hi.x < view.x || lo.x > view.right() || hi.y < view.y || lo.y > view.bottom() {
                    continue;
                }
                gfx::models::draw_geometry(&LitPane::vertices(c, p.uv, WHITE), &PANE_TRIANGLES, Some(&p.texture));
            }
            gl_use_default_material();
            set_default_camera();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_night_curve() {
        assert_eq!(daylight(12.0), 1.0);
        assert_eq!(daylight(0.0), 0.0);
        assert!(daylight(6.0) > 0.4 && daylight(6.0) < 0.6);
        assert!(daylight(19.5) > 0.4 && daylight(19.5) < 0.6);
        assert!(is_night(23.0) && !is_night(9.0));
        let out = MapLighting { mode: LightMode::Outdoor, darkness: 0.7, ..Default::default() };
        assert!(ambient(out, 12.0).is_none());
        // Darkvision lifts the night but never darkens.
        let lit = darkvision(ambient(out, 0.0)).unwrap();
        let n = ambient(out, 0.0).unwrap();
        assert!(lit.r > n.r + 0.1 && lit.g >= n.g && lit.b >= n.b, "{lit:?} vs {n:?}");
        assert_eq!(darkvision(None), None);
        let cave = darkvision(ambient(MapLighting { mode: LightMode::Dark, darkness: 1.0, ..Default::default() }, 12.0)).unwrap();
        assert!(cave.r > 0.25 && cave.r < 0.5, "a cave stays dim: {cave:?}");
        let night = ambient(out, 0.0).unwrap();
        assert!(night.r < 0.5 && night.b > night.r);
        let dark = MapLighting { mode: LightMode::Dark, darkness: 1.0, ..Default::default() };
        assert_eq!(ambient(dark, 12.0).map(|c| (c.r, c.g, c.b)), Some((0.0, 0.0, 0.0)));
        assert!(ambient(MapLighting::default(), 0.0).is_none());
    }

    #[test]
    fn windows_light_up_as_the_world_darkens() {
        let out = MapLighting { mode: LightMode::Outdoor, darkness: 0.7, ..Default::default() };
        assert_eq!(window_light(out, 12.0), 0.0);
        assert_eq!(window_light(out, 22.0), 1.0);
        assert!((window_light(out, 19.5) - 0.5).abs() < 1e-4);
        // The house goes to bed: fading around midnight, dark from half past until the next dusk.
        assert_eq!(window_light(out, 23.5), 1.0);
        assert!((window_light(out, 0.0) - 0.5).abs() < 1e-4);
        for h in [0.5, 3.0, 6.0, 9.0] {
            assert_eq!(window_light(out, h), 0.0, "{h}");
        }
        // A map that never gets dark: never; a dark one: always.
        assert_eq!(window_light(MapLighting::default(), 23.0), 0.0);
        assert_eq!(window_light(MapLighting { darkness: 0.0, ..out }, 23.0), 0.0);
        assert_eq!(window_light(MapLighting { mode: LightMode::Dark, darkness: 0.8, ..Default::default() }, 12.0), 1.0);
    }

    /// The world pass only marks a lit pane and the light pass draws it, so a pane must never glow
    /// where no light pass follows: the game and the map view run it whenever [`ambient`] is some
    /// darkness (weather, darkvision and a cut-scene's dimming only change its colour).
    #[test]
    fn windows_glow_only_where_the_light_pass_runs() {
        for mode in [LightMode::Bright, LightMode::Outdoor, LightMode::Dark, LightMode::Indoors] {
            for darkness in [0.0, 0.001, 0.002, 0.003, 0.01, 0.3, 0.7, 1.0] {
                let l = MapLighting { mode, darkness, ..Default::default() };
                for step in 0..24 * 60 {
                    let hour = step as f32 / 60.0;
                    if window_light(l, hour) > 0.0 {
                        assert!(ambient(l, hour).is_some(), "{mode:?} at darkness {darkness}, {hour}: windows glow, but no light pass would draw them");
                    }
                }
            }
        }
    }

    /// The ambient light as maps had it before the night colour could be chosen.
    fn before(darkness: f32, hour: f32) -> Option<(f32, f32, f32)> {
        let d = daylight(hour);
        let (k, warm) = (darkness * (1.0 - d), d * (1.0 - d) * 4.0 * darkness);
        if k <= 0.002 && warm <= 0.002 {
            return None;
        }
        let c = vec3(1.0, 1.0, 1.0).lerp(vec3(0.10, 0.13, 0.28), k) * vec3(1.0, 1.0 - warm * 0.12, 1.0 - warm * 0.3);
        Some((c.x, c.y, c.z))
    }

    #[test]
    fn the_night_colour_is_moonlight_unless_a_map_says_otherwise() {
        let rgb = |c: Option<Color>| c.map(|c| (c.r, c.g, c.b));
        // Not set: exactly the numbers of before, at every hour and darkness.
        for darkness in [0.4, 0.7, 0.9, 1.0] {
            let l = MapLighting { mode: LightMode::Outdoor, darkness, ..Default::default() };
            assert_eq!(l.night_color, MapLighting::MOONLIGHT);
            for hour in [0.0, 3.5, 5.5, 6.0, 9.0, 12.0, 18.5, 19.5, 20.5, 22.0, 23.0] {
                assert_eq!(rgb(ambient(l, hour)), before(darkness, hour), "darkness {darkness} at {hour}");
            }
        }
        // A colour of its own: reached at midnight with darkness 1, the day unchanged.
        let room = MapLighting { mode: LightMode::Outdoor, darkness: 1.0, night_color: crate::skin::SkinColor::rgb(5, 5, 10), ..Default::default() };
        let (r, g, b) = rgb(ambient(room, 0.0)).unwrap();
        assert!((r - 5.0 / 255.0).abs() < 1e-6 && (g - 5.0 / 255.0).abs() < 1e-6 && (b - 10.0 / 255.0).abs() < 1e-6, "{r} {g} {b}");
        assert_eq!(ambient(room, 12.0), None);
        // Less darkness stays between the day and it.
        let dim = MapLighting { darkness: 0.5, ..room };
        let (r, ..) = rgb(ambient(dim, 0.0)).unwrap();
        assert!((r - (0.5 + 0.5 * 5.0 / 255.0)).abs() < 1e-5, "{r}");
        // Black nights are darker than moonlit ones; always dark maps don't use the colour.
        let moon = MapLighting { night_color: MapLighting::MOONLIGHT, ..room };
        assert!(ambient(room, 23.0).unwrap().b < ambient(moon, 23.0).unwrap().b);
        let cave = MapLighting { mode: LightMode::Dark, ..room };
        assert_eq!(rgb(ambient(cave, 0.0)), Some((0.0, 0.0, 0.0)));
    }

    #[test]
    fn a_map_without_a_night_colour_reads_moonlight_and_writes_nothing() {
        let old: MapLighting = ron::from_str("(mode: Outdoor, darkness: 0.9)").unwrap();
        assert_eq!(old.night_color, MapLighting::MOONLIGHT);
        assert!(!ron::to_string(&old).unwrap().contains("night"), "a map of before is written as it was");
        let room = MapLighting { night_color: crate::skin::SkinColor::rgb(5, 5, 10), ..old };
        let text = ron::to_string(&room).unwrap();
        assert!(text.contains("night_color:\"#05050a\""), "{text}");
        assert_eq!(ron::from_str::<MapLighting>(&text).unwrap(), room);
    }
    #[test]
    fn a_light_sits_where_its_spec_says_else_by_the_rule() {
        let feet = vec2(100.0, 200.0);
        // Without a place of its own: north of what carries it by the lift given.
        let plain = LightSpec::torch(3.0);
        assert_eq!(Light::of(feet, 40.0, &plain).pos, vec2(100.0, 160.0));
        // In three dimensions it shines from over the feet, as high as it was lifted.
        assert_eq!((Light::of(feet, 40.0, &plain).under, Light::of(feet, 40.0, &plain).height), (feet, 40.0));
        // With one: pixels east and south of it.
        let moved = LightSpec { offset: Some([-12.0, 8.0]), ..plain.clone() };
        assert_eq!(Light::of(feet, 40.0, &moved).pos, vec2(88.0, 208.0));
        // The file format: nothing is written for a light without one, and files of before read.
        assert!(!ron::to_string(&plain).unwrap().contains("offset"));
        assert_eq!(ron::from_str::<LightSpec>("(radius: 3.0)").unwrap().offset, None);
        assert_eq!(ron::from_str::<LightSpec>(&ron::to_string(&moved).unwrap()).unwrap(), moved);
    }

}
