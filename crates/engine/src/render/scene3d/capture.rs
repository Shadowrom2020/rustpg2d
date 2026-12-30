//! What is asked of the coming scene while the map is walked ([`begin`] to [`finish`]): props, blocks, figures, cards, lit panes, what is
//! outlined and raised, the ground and the flats on it, the lamps and the light inside a building.

use super::*;

/// A 3D prop where it stands.
pub(super) struct Solid {
    pub(super) model: String,
    pub(super) origin: Vec2,
    pub(super) yaw: f32,
    pub(super) flip: bool,
    pub(super) tint: Color,
    pub(super) seq: u32,
    /// Only this part of the model ([`model::StillMesh::parts`]: a round room's sector).
    pub(super) part: Option<usize>,
    /// Lying flat on the ground under everything standing ([`lying`]).
    pub(super) lie: bool,
    /// How far its top sways in the wind (world pixels; 0 still: [`prop_in_wind`]).
    pub(super) wind: f32,
}

/// A block (a wall piece, a counter) as a box.
pub(super) struct Block {
    pub(super) texture: Option<Texture2D>,
    pub(super) src: Rect,
    pub(super) footprint: Rect,
    pub(super) height: f32,
    pub(super) tint: Color,
    pub(super) seq: u32,
}

/// An upright picture: `uv` of `texture` (u0, v0, u1, v1; u swapped when mirrored) over the
/// screen rectangle `screen` (pixels), standing at the ground point `anchor`.
pub(super) struct CardReq {
    pub(super) texture: Texture2D,
    pub(super) uv: [f32; 4],
    pub(super) screen: Rect,
    pub(super) anchor: Vec2,
    pub(super) tint: Color,
    pub(super) straight: bool,
    /// Where it came among what was drawn flat ([`Capture::slots`]).
    pub(super) slot: u32,
}

/// A lit window's pane: its corners (bottom left, bottom right, top left; world, y up) and the
/// lit picture's `uv` of `texture`, at `strength`.
pub(super) struct PaneReq {
    pub(super) corners: [Vec3; 3],
    pub(super) texture: Texture2D,
    pub(super) uv: Rect,
    pub(super) strength: f32,
}

pub(super) struct Capture {
    pub(super) view: iso::View,
    anchor: Vec2,
    /// What [`set_anchor`] said so far, in order: the depth order's (the anchor of number `n` is
    /// `anchors[n - 1]`; 0: before the first, the view's middle).
    anchors: Vec<Vec2>,
    /// How high each of them stands on what is walked on ([`raise`]; world pixels), by number as
    /// `anchors`: empty while nothing is raised.
    lifts: Vec<f32>,
    /// What was drawn flat, in the order it was drawn, by slot: a card takes one, and what is
    /// drawn flat between two cards one (the triangles `gfx::scene` keeps carry it as their tag);
    /// each slot's number in the depth order.
    pub(super) slots: Vec<u32>,
    pub(super) solids: Vec<Solid>,
    pub(super) blocks: Vec<Block>,
    pub(super) cards: Vec<CardReq>,
    pub(super) panes: Vec<PaneReq>,
    pub(super) figures: Vec<FigureReq>,
    /// The things in the depth order that cast no shadow ([`casts_no_shadow`]), by number.
    pub(super) quiet: std::collections::HashSet<u32>,
    /// The things outlined ([`outline`]), by number: the channel of the mask (its colour in
    /// `colours`).
    pub(super) outlined: HashMap<u32, usize>,
    /// The outlines' colours, a channel of the mask each ([`OUTLINE_COLOURS`] at most).
    pub(super) colours: Vec<Color>,
}

/// How a live figure stands or lies ([`figure`]; places in the coordinates drawn in).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lay {
    Stand,
    /// Standing, nothing of it below the line at `y` (sitting without a clip of its own).
    Cut(f32),
    /// Lying on its back, its middle at `center`, its head where the picture's top points when
    /// turned by `angle` (radians, as `DrawTextureParams::rotation`).
    Lie { center: Vec2, angle: f32 },
}

/// A live figure ([`figure`]): its pose, its feet on the screen (pixels) and the anchor it was
/// drawn at, its size, how it stands or lies (on the screen), mirrored, tinted, as the hit flash.
pub(super) struct FigureReq {
    pub(super) live: Rc<model::Live>,
    pub(super) feet: Vec2,
    pub(super) anchor: Vec2,
    pub(super) size: f32,
    pub(super) flip: bool,
    pub(super) tint: Color,
    pub(super) flash: bool,
    pub(super) lay: Lay,
    pub(super) seq: u32,
    /// Who it is ([`super::sway::owner`]): its cloth swings on from frame to frame.
    pub(super) owner: Option<u64>,
    /// The clip's pose after `live` and how far on the way there it is, and whether the clip is played once ([`model::Cell::next`]).
    pub(super) next: Option<(Rc<model::Live>, f32)>,
    pub(super) once: bool,
}

impl Capture {
    fn seq(&self) -> u32 {
        self.anchors.len() as u32
    }

    /// Number `seq`'s anchor.
    pub(super) fn anchor_of(&self, seq: u32) -> Vec2 {
        seq.checked_sub(1).and_then(|k| self.anchors.get(k as usize)).copied().unwrap_or(self.view.target)
    }

    /// How high number `seq` is raised ([`raise`]).
    pub(super) fn lift_of(&self, seq: u32) -> f32 {
        seq.checked_sub(1).and_then(|k| self.lifts.get(k as usize)).copied().unwrap_or(0.0)
    }

    /// What is drawn flat from now on goes into a slot of its own.
    fn open_slot(&mut self) {
        self.slots.push(self.seq());
        gfx::scene::capture_tag(self.slots.len() as u32 - 1);
    }
}

/// Whether what stands is being collected for the scene now (between [`begin`] and [`finish`]).
pub fn capturing() -> bool {
    CAPTURING.with(|c| c.get())
}

/// Starts collecting the scene of view `view`. What is drawn flat from now on is kept for it too:
/// plain drawing, and drawing with one of `materials` (how each was meant to look: the pose
/// pages' premultiplied material, the hit flash's silhouette).
pub fn begin(view: iso::View, materials: &[(&Material, gfx::scene::Look)]) {
    gfx::scene::begin_capture(materials);
    let mut c = Capture { view, anchor: view.target, anchors: Vec::new(), lifts: Vec::new(), slots: Vec::new(), solids: Vec::new(), blocks: Vec::new(), cards: Vec::new(), panes: Vec::new(), figures: Vec::new(), quiet: Default::default(), outlined: HashMap::new(), colours: Vec::new() };
    c.open_slot();
    // (What was laid on the ground from a model while the flats were drawn: under everything.)
    let lying = LAYERS.with(|l| std::mem::take(&mut l.borrow_mut().lying));
    c.solids.extend(lying.into_iter().map(|(model, origin, yaw, flip, tint)| Solid { model, origin, yaw, flip, tint, seq: 0, part: None, lie: true, wind: 0.0 }));
    CAPTURE.with(|k| *k.borrow_mut() = Some(c));
    CAPTURING.with(|c| c.set(true));
}

/// What is drawn next stands at ground point `feet` (the upright camera's anchor): the next
/// thing in the depth order.
pub fn set_anchor(feet: Vec2) {
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            c.anchor = feet;
            c.anchors.push(feet);
            c.open_slot();
        }
    });
}

/// What is drawn for the thing of the last [`set_anchor`] casts no shadow from the sun (a prop
/// whose [`crate::defs::PropDef::shadow`] is off: a door in its wall, a window's glow): its mesh,
/// box or card is left out of the shadow map.
pub fn casts_no_shadow() {
    with_capture(|c| {
        let seq = c.seq();
        c.quiet.insert(seq);
    });
}

/// What is drawn for the thing of the last [`set_anchor`] is outlined in `colour` (its meshes, its
/// figure, its card's opaque shape: [`draw_outline`] draws the line after the frame). A frame has
/// [`OUTLINE_COLOURS`] colours at most; a thing outlined in a further one takes the last.
pub fn outline(colour: Color) {
    with_capture(|c| {
        let seq = c.seq();
        let channel = match c.colours.iter().position(|k| *k == colour) {
            Some(k) => k,
            None if c.colours.len() < OUTLINE_COLOURS => {
                c.colours.push(colour);
                c.colours.len() - 1
            }
            None => OUTLINE_COLOURS - 1,
        };
        c.outlined.insert(seq, channel);
    });
}

/// What is drawn for the thing of the last [`set_anchor`] stands `h` world pixels above the ground,
/// on something walked on ([`crate::defs::PropDef::walk_on`]: a pier's deck, a bridge): its mesh,
/// box, figure, card and what is drawn flat for it go up that far, its shadow with it.
pub fn raise(h: f32) {
    if h == 0.0 {
        return;
    }
    with_capture(|c| {
        let n = c.anchors.len();
        if n > 0 {
            c.lifts.resize(n, 0.0);
            c.lifts[n - 1] = h;
        }
    });
}

fn with_capture(f: impl FnOnce(&mut Capture)) {
    CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            f(c);
        }
    });
}

/// 3D model `model` standing with its origin at ground point `origin` (world pixels), turned
/// `yaw` radians (its facing), mirrored as a decoration placed mirrored, tinted (its alpha: how
/// see-through it is drawn).
pub fn prop(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    prop_in_wind(model, origin, yaw, flip, tint, 0.0);
}

/// [`prop`] swaying in the wind ([`crate::defs::PropDef::wind`]): its top `wind` world pixels to
/// and fro, less the lower a point is, its foot still (`vs_main`'s `swayed`); still on a map lit
/// *Indoors* ([`set_indoors`]).
pub fn prop_in_wind(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color, wind: f32) {
    with_capture(|c| {
        let seq = c.seq();
        c.solids.push(Solid { model: model.to_string(), origin, yaw, flip, tint, seq, part: None, lie: false, wind });
    });
}

/// [`prop`], only part `part` of the model ([`model::StillMesh::parts`]: a round room's sector,
/// whole or as a kerb), standing in the depth order as a thing of its own.
pub fn prop_part(model: &str, part: usize, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    with_capture(|c| {
        let seq = c.seq();
        c.solids.push(Solid { model: model.to_string(), origin, yaw, flip, tint, seq, part: Some(part), lie: false, wind: 0.0 });
    });
}

/// A block on `footprint` (world pixels) `height` high, `src` of `texture` (pixels) on its faces.
pub fn block(texture: Option<&Texture2D>, src: Rect, footprint: Rect, height: f32, tint: Color) {
    with_capture(|c| {
        let seq = c.seq();
        c.blocks.push(Block { texture: texture.cloned(), src, footprint, height, tint, seq });
    });
}

/// A lit window's pane, lit at `strength` (0..1): its corners (bottom left, bottom right, top
/// left; world pixels, `y` up) and its lit picture, `uv` of `texture`. Drawn where nothing stands
/// in front of it into the screen's alpha, as [`lighting::LitPane::draw_marked`](super::lighting::LitPane::draw_marked)
/// marks it, for the light pass.
pub fn pane(corners: [Vec3; 3], texture: &Texture2D, uv: Rect, strength: f32) {
    with_capture(|c| c.panes.push(PaneReq { corners, texture: texture.clone(), uv, strength }));
}

/// The coordinates drawn in now -> the screen's pixels.
pub(super) fn to_screen_now() -> impl Fn(Vec2) -> Vec2 {
    let m = gfx::scene::current_matrix();
    let (w, h) = (screen_width(), screen_height());
    move |p: Vec2| {
        let c = m * vec4(p.x, p.y, 0.0, 1.0);
        vec2((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h)
    }
}

/// A live figure ([`model::Live`], `cell`'s): its feet at `feet` (the coordinates drawn in now, as a pose's
/// picture would stand there), `size` times its size, standing or lying as `lay` says, mirrored
/// when `flip`, tinted `tint` (its alpha: how see-through); `flash`: the hit flash over it, in
/// `tint`'s colour.
#[allow(clippy::too_many_arguments)]
pub fn figure(cell: &model::Cell, live: &Rc<model::Live>, feet: Vec2, size: f32, flip: bool, tint: Color, flash: bool, lay: Lay) {
    let to_screen = to_screen_now();
    let lay = match lay {
        Lay::Stand => Lay::Stand,
        Lay::Cut(y) => Lay::Cut(to_screen(vec2(feet.x, y)).y),
        Lay::Lie { center, angle } => Lay::Lie { center: to_screen(center), angle },
    };
    let feet = to_screen(feet);
    with_capture(|c| {
        let seq = c.seq();
        c.figures.push(FigureReq { live: live.clone(), feet, anchor: c.anchor, size, flip, tint, flash, lay, seq, owner: super::sway::current_owner(), next: cell.next.clone(), once: cell.once });
    });
}

/// An upright picture: `src` of `texture` (pixels) drawn into `dest` in the coordinates drawn in
/// now (the upright camera at the anchor), mirrored when `flip`, tinted `tint` (premultiplied);
/// `straight`: the texture's colours are not premultiplied by their alpha (sheets).
pub fn card(texture: &Texture2D, src: Rect, dest: Rect, flip: bool, tint: Color, straight: bool) {
    let to_screen = to_screen_now();
    let (a, b) = (to_screen(vec2(dest.x, dest.y)), to_screen(vec2(dest.x + dest.w, dest.y + dest.h)));
    let screen = Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
    let (tw, th) = (texture.width().max(1.0), texture.height().max(1.0));
    let (u0, u1) = (src.x / tw, (src.x + src.w) / tw);
    let uv = [if flip { u1 } else { u0 }, src.y / th, if flip { u0 } else { u1 }, (src.y + src.h) / th];
    with_capture(|c| {
        let (anchor, slot) = (c.anchor, c.slots.len() as u32 - 1);
        c.cards.push(CardReq { texture: texture.clone(), uv, screen, anchor, tint, straight, slot });
        c.open_slot();
    });
}

/// The ground of a frame and what lies on it (the flats: flat decorations, the figures' and props'
/// ground shadows, the fish), drawn into a layer of the screen.
#[derive(Default)]
pub(super) struct Layers {
    /// What is drawn for the screen goes into the flats now ([`flats_begin`]).
    in_flats: bool,
    pub(super) ground: Option<super::ground::SceneGround>,
    pub(super) flats: Option<RenderTarget>,
    /// Drawn this frame.
    pub(super) flats_drawn: bool,
    /// Models laid on the ground while the flats were drawn ([`lying`]), for the coming scene.
    lying: Vec<(String, Vec2, f32, bool, Color)>,
}

thread_local! {
    pub(super) static LAYERS: RefCell<Layers> = RefCell::new(Layers::default());
}

/// A layer the screen's size (made again when that changed), cleared, and drawn into from now on.
fn into_layer(slot: &mut Option<RenderTarget>) {
    let (w, h) = ((screen_width() * dpi_scale()).round().max(1.0) as u32, (screen_height() * dpi_scale()).round().max(1.0) as u32);
    if slot.as_ref().is_none_or(|t| (t.texture.width() as u32, t.texture.height() as u32) != (w, h)) {
        let t = layer_target(w, h);
        t.texture.set_filter(FilterMode::Nearest);
        *slot = Some(t);
    }
    set_screen_target(slot.clone());
    push_camera_state();
    set_default_camera();
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    pop_camera_state();
}

/// The ground of the coming scene ([`super::ground::GroundRenderer::scene_ground`]): its chunks
/// are drawn in it with their materials instead of on the screen before ([`finish`]).
pub fn ground(g: Option<super::ground::SceneGround>) {
    LAYERS.with(|l| l.borrow_mut().ground = g);
}

/// From now on what is drawn for the screen lies on the ground of the coming scene (until
/// [`flats_end`]): flat decorations, the ground shadows, the fish. In the scene the ground's
/// chunks show it under everything standing, shaded by the sun's shadows.
pub fn flats_begin() {
    LAYERS.with(|l| {
        let mut l = l.borrow_mut();
        into_layer(&mut l.flats);
        l.in_flats = true;
        l.flats_drawn = true;
        l.lying.clear();
    });
}

/// Whether what is drawn now lies on the ground ([`flats_begin`] .. [`flats_end`]).
pub fn in_flats() -> bool {
    LAYERS.with(|l| l.borrow().in_flats)
}

/// How high (world pixels) a model laid on the ground ([`lying`]) is pressed: a hair over the
/// ground, so it is under the feet of whoever stands on it.
pub const LYING_HEIGHT: f32 = 0.6;

/// 3D model `model` lying flat on the ground of the coming scene, under everything standing, as a
/// picture drawn in the flats would (a prop in a map's *Flat* layer, a flat prop: a door marking an
/// exit, bones, lily pads): laid on its thinnest side (an upright board on its back; what is already
/// low as it stands), pressed to [`LYING_HEIGHT`] and lit as the ground faces the sky; its middle at
/// ground point `origin`, turned `yaw`, mirrored when `flip`, tinted. It casts no shadow. Called while
/// the flats are drawn ([`flats_begin`]); [`begin`] takes it into the scene.
pub fn lying(model: &str, origin: Vec2, yaw: f32, flip: bool, tint: Color) {
    LAYERS.with(|l| l.borrow_mut().lying.push((model.to_string(), origin, yaw, flip, tint)));
}

/// How a model lies ([`lying`]) in its own coordinates, before [`solid_matrix`]: turned about its
/// box's middle so its thinnest measure is upright, its bottom `lift` over the ground, pressed to
/// `height` (both in the model's units) at most, its middle where the box's was.
pub(super) fn lying_matrix(b: &Bounds, lift: f32, height: f32) -> Mat4 {
    let (size, c) = (b.hi - b.lo, (b.lo + b.hi) / 2.0);
    let turn = if size.y <= size.x && size.y <= size.z {
        Mat4::IDENTITY
    } else if size.z <= size.x {
        // (On its back: its front, +z, faces the sky.)
        Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else {
        Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)
    };
    let centred = turn * Mat4::from_translation(-c);
    let corners = Bounds { lo: b.lo, hi: b.hi, scale: 1.0, yaw: 0.0 }.corners(centred);
    let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let press = (height / (hi - lo).max(1e-6)).min(1.0);
    Mat4::from_translation(vec3(c.x, lift, c.z)) * Mat4::from_scale(vec3(1.0, press, 1.0)) * Mat4::from_translation(vec3(0.0, -lo, 0.0)) * centred
}

/// Back to the screen after [`flats_begin`].
pub fn flats_end() {
    LAYERS.with(|l| {
        let mut l = l.borrow_mut();
        if l.in_flats {
            set_screen_target(None);
            l.in_flats = false;
        }
    });
}

/// How many lamps light the scene's surfaces from their side at most ([`lamps`]): those nearest
/// the view's middle; the others light as the light map's circles alone, as they light the ground.
pub const LAMPS: usize = 8;

/// A lamp of the frame as the scene's shader takes it: the ground point under it, its height,
/// its circle's middle and radius, its colour and strength.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lamp {
    pub(super) under: Vec2,
    pub(super) height: f32,
    pub(super) circle: Vec2,
    pub(super) radius: f32,
    pub(super) color: Vec3,
    pub(super) strength: f32,
    /// How much it lights surfaces from its side (1 wholly; less near the list's end: `finish`).
    pub(super) side: f32,
}

/// A frame's light map: its ambient colour and lamps.
pub(super) type LampsNow = Option<(Color, Vec<Lamp>)>;

thread_local! {
    /// The coming frame's light map ([`lamps`]).
    pub(super) static LAMPS_NOW: RefCell<LampsNow> = const { RefCell::new(None) };
}

/// The light map the coming scene is darkened by ([`super::lighting::LightPass`]): its ambient
/// colour and `lights` (tiles `ts` wide, flickering at time `t`), in the light pass's order. In
/// the scene a surface near a lamp is lit from the lamp's side: what faces it as the circle
/// lights it or brighter, what faces away less, toward the ambient (a ratio to the light map's
/// circles, which still light the ground and everything else). Not called: no lamps.
pub fn lamps(ambient: Color, lights: &[crate::light::Light], ts: f32, t: f64) {
    let list = lights
        .iter()
        .map(|l| {
            let (radius, i) = l.now(ts, t);
            let [r, g, b] = l.spec.color;
            Lamp { under: l.under, height: l.height, circle: l.pos, radius, color: vec3(r as f32, g as f32, b as f32) / 255.0, strength: i, side: 1.0 }
        })
        .collect();
    LAMPS_NOW.with(|n| *n.borrow_mut() = Some((ambient, list)));
}

/// How many of the windows' patches of daylight the scene's shader knows at most ([`indoor`]):
/// those nearest the view's middle; the others light as the light map's alone.
pub const PATCHES: usize = 4;

/// A frame's light inside a building: the windows' patches, the lights that cast shadows.
pub(super) type IndoorNow = Option<(Vec<super::interior::Patch>, Vec<super::interior::Caster>)>;

thread_local! {
    /// The coming frame's light inside a building ([`indoor`]).
    pub(super) static INDOOR_NOW: RefCell<IndoorNow> = const { RefCell::new(None) };
}

/// The light inside a building the coming scene is darkened by (`render::interior`): the windows'
/// patches of daylight in the light map, as the shader is to know them, and the lights whose
/// shadows are drawn (`casters`: the nearest one or two lamps or windows; a lamp among those given
/// to [`lamps`]). With *Shadows* on, each caster draws the shadow map in a part of its own (the
/// sun casts nothing inside, so the map is free): a lamp looking down from where it shines (a
/// perspective over its reach), a window along the sun's rays over its patch; where something
/// stands in a caster's light, that light's share of the light map is taken away. Not called: none.
pub fn indoor(patches: Vec<super::interior::Patch>, casters: Vec<super::interior::Caster>) {
    INDOOR_NOW.with(|n| *n.borrow_mut() = Some((patches, casters)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model laid on the ground lies on its thinnest side, pressed to the height asked, its
    /// bottom at the lift, its middle where the box's was: an upright board on its back, a low heap
    /// as it stands.
    #[test]
    fn a_model_lies_on_its_thinnest_side_pressed_flat() {
        let measure = |b: Bounds| {
            let m = lying_matrix(&b, 0.1, 0.6);
            let c = b.corners(m);
            let (lo, hi) = c.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            (lo, hi)
        };
        // A door: 30 wide, 40 high, 3 deep, standing on the ground in the middle of its footprint.
        let (lo, hi) = measure(Bounds { lo: vec3(-15.0, 0.0, -1.5), hi: vec3(15.0, 40.0, 1.5), scale: 1.0, yaw: 0.0 });
        assert!((lo.y - 0.1).abs() < 1e-4 && (hi.y - 0.7).abs() < 1e-4, "{lo} {hi}");
        assert!((hi.x - lo.x - 30.0).abs() < 1e-3 && (hi.z - lo.z - 40.0).abs() < 1e-3, "on its back: as wide, as long as it was high ({lo} {hi})");
        assert!(((lo.x + hi.x) / 2.0).abs() < 1e-4 && ((lo.z + hi.z) / 2.0).abs() < 1e-4);
        // A low heap of bones keeps its footprint; one lower than asked isn't raised.
        let (lo, hi) = measure(Bounds { lo: vec3(-10.0, 0.0, -4.0), hi: vec3(10.0, 0.3, 4.0), scale: 1.0, yaw: 0.0 });
        assert!((hi.x - lo.x - 20.0).abs() < 1e-3 && (hi.z - lo.z - 8.0).abs() < 1e-3 && (hi.y - lo.y - 0.3).abs() < 1e-4, "{lo} {hi}");
        // Thinnest across: on its side.
        let (lo, hi) = measure(Bounds { lo: vec3(-1.0, 0.0, -10.0), hi: vec3(1.0, 30.0, 10.0), scale: 1.0, yaw: 0.0 });
        assert!((hi.x - lo.x - 30.0).abs() < 1e-3 && (hi.z - lo.z - 20.0).abs() < 1e-3 && (hi.y - 0.7).abs() < 1e-4, "{lo} {hi}");
    }
}
