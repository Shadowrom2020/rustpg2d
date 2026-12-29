//! The prop workshop, at the top of a prop's tab: the prop large, standing on a few tiles as
//! the game draws it, with what is otherwise typed as numbers dragged on the picture: the
//! hitbox by its corners, the spot it is used from, how far its light reaches. Its states as a
//! strip above (the one picked is the one shown), a quarter turn for props that turn, and
//! *In the dark* to see the light it gives.
//!
//! A prop drawn as a 3D model is seen from any side instead (`propview.rs`), with a click back to this picture.

use eframe::egui::{self, pos2, Color32, Pos2, Sense, Stroke};
use eframe::egui_wgpu::RenderState;
use editor_core::Workspace;
use gfx::input::Input;
use gfx::prelude::{vec2, Vec2};
use rustpg_engine::defs::{LightSpec, PropDef, PropState, Ridge, RoofKind, WallSide};
use rustpg_engine::entity::{EntityInstance, EntityKind, Facing};
use rustpg_engine::map::{LightMode, Map, MapLighting};
use rustpg_engine::render::{self, lighting::LightPass};

use crate::scene::{Look, Scene};

/// The stage: this many tiles a side, the prop on the middle one.
const TILES: u32 = 21;

/// What is dragged on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Handle {
    /// A corner of the hitbox: east (else west), north (else south).
    Corner(bool, bool),
    Spot,
    Reach,
    /// The middle of the light (where it sits on the ground).
    LightAt,
    /// The foot of the picture (where it stands, in the picture's own pixels).
    Picture,
    /// A building's ridge: up and down = how steep the roof is; a click turns it.
    Ridge,
    /// The corner of a building's eaves: how far the roof reaches past the walls.
    Overhang,
    /// A building's door or window (its number): along its wall.
    Opening(usize),
    /// The top of a 3D model over the middle of the hitbox: up and down = how tall the model
    /// is shown (its definition's height).
    Size,
}

impl Handle {
    fn label(self) -> String {
        match self {
            Handle::Opening(k) => format!("Door or window {}", k + 1),
            h => h.name().to_string(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Handle::Corner(false, true) => "The hitbox's north-west corner",
            Handle::Corner(true, true) => "The hitbox's north-east corner",
            Handle::Corner(true, false) => "The hitbox's south-east corner",
            Handle::Corner(false, false) => "The hitbox's south-west corner",
            Handle::Spot => "The spot it is used from",
            Handle::Reach => "How far the light reaches",
            Handle::LightAt => "Where the light sits",
            Handle::Picture => "Where the picture stands",
            Handle::Ridge => "The roof's ridge",
            Handle::Overhang => "The roof's eaves",
            Handle::Opening(_) => "A door or window",
            Handle::Size => "How tall the model is",
        }
    }
}

pub struct PropStage {
    screen: Option<gfx::Screen>,
    input: Input,
    texture: Option<(crate::thumbs::Registered, (u32, u32))>,
    light_pass: Option<LightPass>,
    /// The state shown (0 = the first) and the way the prop is turned.
    pub state: usize,
    pub facing: Facing,
    /// Shown at night, lit by its own light only.
    pub dark: bool,
    /// A building's door (true) or window to be put where the picture is clicked next.
    pub placing: Option<bool>,
    /// *Start from measurements*: a building (else a box), its width, depth and height.
    pub measuring: bool,
    pub measure_building: bool,
    pub measures: [f32; 3],
    /// *Drawn by Meshy* was clicked: the shell opens Generate art for the prop.
    pub wants_art: bool,
    /// Someone shown using it (furniture): the mannequin at the use spot in the pose the game
    /// draws for it (sitting, lying, standing at it).
    pub user: bool,
    /// The model seen from any side, and whether it is shown; None: for every prop drawn as a model but a building, whose roof and
    /// openings are dragged on the game's picture.
    pub view: crate::propview::PropView,
    pub any_side: Option<bool>,
    /// Where the picture is in the window, and its camera (for the handles and the script).
    rect: egui::Rect,
    look: Option<Look>,
    ppp: f32,
    /// A handle is being dragged: the camera stays as it is (else what is dragged would move
    /// the picture under the pointer).
    dragging: bool,
    /// How many drags there were: each is a step of the history of its own.
    drags: u32,
    /// The light's reach and the handle's distance from the light when its drag began: the
    /// reach changes by how far the handle moves (it may sit at the stage's edge, nearer than
    /// the reach is).
    reach_grab: Option<(f32, f32)>,
}

impl Default for PropStage {
    fn default() -> PropStage {
        PropStage { screen: None, input: Input::default(), texture: None, light_pass: None, state: 0, facing: Facing::Down, dark: false, user: true, placing: None, measuring: false, measure_building: true, measures: [96.0, 96.0, 64.0], wants_art: false, view: Default::default(), any_side: None, rect: egui::Rect::NOTHING, look: None, ppp: 1.0, dragging: false, drags: 0, reach_grab: None }
    }
}

fn feet(ts: f32) -> Vec2 {
    // (The middle of a tile's southern edge: a hitbox one tile wide then lies on that tile.)
    vec2((TILES / 2) as f32 * ts + ts / 2.0, (TILES / 2 + 1) as f32 * ts)
}

fn quarter(f: Facing) -> Facing {
    match f {
        Facing::Down => Facing::Left,
        Facing::Left => Facing::Up,
        Facing::Up => Facing::Right,
        Facing::Right => Facing::Down,
    }
}

fn snapped(v: f32, step: f32) -> f32 {
    (v / step).round() * step
}

impl PropStage {
    fn light_of(def: &PropDef, state: usize) -> Option<&LightSpec> {
        def.state_light(state)
    }

    fn light_mut(def: &mut PropDef, state: usize) -> Option<&mut LightSpec> {
        editor_core::propmarks::light_mut(def, state)
    }

    /// Whether the state shown is seen from any side (`propview.rs`): it needs a model.
    fn seen_from_any_side(&self, def: &PropDef) -> bool {
        self.any_side.unwrap_or(def.building.is_none()) && !def.model_at(self.state).is_empty()
    }

    /// Where the light of the state shown sits (on the ground, as the game's light pass has it).
    fn light_at(&self, ws: &Workspace, def: &PropDef) -> Vec2 {
        let ts = ws.ts();
        let lift = ws.assets.prop_lift(&ws.project.db, def, self.state, ts);
        feet(ts) + Vec2::from(PropStage::light_of(def, self.state).map_or([0.0, -lift], |l| l.offset_or(lift)))
    }

    /// Whether the state shown is drawn as a picture (a 3D model, a building and a block
    /// stand on the hitbox by themselves).
    fn pictured(&self, def: &PropDef) -> bool {
        def.model_at(self.state).is_empty() && def.building.is_none() && def.block == 0.0
    }

    /// The camera: the prop in the middle, as large as the picture allows (in the dark: far
    /// enough away to see how far the light reaches).
    fn camera(&self, ws: &Workspace, def: &PropDef, size: (u32, u32)) -> Look {
        let ts = ws.ts();
        let at = feet(ts);
        let screen = vec2(size.0 as f32, size.1 as f32);
        let frame = ws.assets.prop_rect(def, self.state, self.facing, 0.0, at, ts);
        let [w, h] = def.hitbox_facing(self.facing);
        // What has to be seen: the prop's picture and its hitbox on the ground, with room around.
        // (A building is as high as its ridge, also before its model is built.)
        let tall = def.building.as_ref().map_or(0.0, |b| {
            let across = if rustpg_engine::building::ridge_along_x(b, def.hitbox[0], def.hitbox[1]) { def.hitbox[1] } else { def.hitbox[0] } / 2.0;
            (b.height + b.pitch.max(0.0) * across) * render::iso::HEIGHT + (w + h) / 4.0
        });
        let frame_h = frame.h.max(tall);
        let (mut wide, mut high) = (frame.w.max((w + h) / render::iso::UPRIGHT) + 2.0 * ts, frame_h.max(ts) + 1.5 * ts);
        if let (true, Some(l)) = (self.dark, PropStage::light_of(def, self.state)) {
            wide = wide.max(2.0 * l.radius * ts * 1.5 + ts);
            high = high.max(l.radius * ts * 1.5 + ts);
        }
        let zoom = (screen.x / wide).min(screen.y / high).clamp(0.4, 4.0);
        let look = Look { center: at, zoom, screen };
        // (The feet a little under the middle: what stands rises above them.)
        let lift = look.pan(vec2(0.0, (frame_h * zoom * 0.5).min(screen.y * 0.3)));
        Look { center: at - lift, ..look }
    }

    /// The 3D model the state shown is drawn as (a model of the project's) and how tall it is
    /// shown, in world pixels.
    fn model_size(&self, ws: &Workspace, def: &PropDef) -> Option<(String, f32)> {
        let model = def.model_at(self.state);
        let m = ws.project.db.model(&model).filter(|_| !model.is_empty())?;
        Some((m.id.clone(), m.height))
    }

    /// Where the model's top is: the middle of the hitbox on the ground, and how high above it.
    fn size_point(&self, ws: &Workspace, def: &PropDef) -> Option<(Vec2, f32)> {
        let (_, height) = self.model_size(ws, def)?;
        let d = def.hitbox_facing(self.facing)[1];
        Some((feet(ws.ts()) - vec2(0.0, d / 2.0), height))
    }

    /// Whether a building's handles are shown: a building with walls or a roof, seen unturned
    /// (its walls and openings are measured on the unturned footprint).
    fn building_handles(&self, def: &PropDef) -> bool {
        def.building.is_some() && self.facing == Facing::Down
    }

    /// A building's footprint on the stage: west, north, east, south (world pixels).
    fn footprint(&self, ws: &Workspace, def: &PropDef) -> [f32; 4] {
        let at = feet(ws.ts());
        let [w, d] = def.hitbox;
        [at.x - w / 2.0, at.y - d, at.x + w / 2.0, at.y]
    }

    /// The ground ends of a wall (from where its openings are measured to its other end) and its length.
    fn wall_line(&self, ws: &Workspace, def: &PropDef, side: WallSide) -> (Vec2, Vec2, f32) {
        let [x0, y0, x1, y1] = self.footprint(ws, def);
        match side {
            WallSide::South => (vec2(x0, y1), vec2(x1, y1), x1 - x0),
            WallSide::North => (vec2(x0, y0), vec2(x1, y0), x1 - x0),
            WallSide::East => (vec2(x1, y0), vec2(x1, y1), y1 - y0),
            WallSide::West => (vec2(x0, y0), vec2(x0, y1), y1 - y0),
        }
    }

    /// Where a building's handle is: a point of the ground and how high above it.
    fn building_point(&self, ws: &Workspace, def: &PropDef, h: Handle) -> Option<(Vec2, f32)> {
        let b = def.building.as_ref()?;
        let [x0, y0, x1, y1] = self.footprint(ws, def);
        let along_x = rustpg_engine::building::ridge_along_x(b, def.hitbox[0], def.hitbox[1]);
        let across = if along_x { def.hitbox[1] } else { def.hitbox[0] } / 2.0;
        let middle = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        match h {
            // (A round building's cone or dome: its apex over the middle.)
            Handle::Ridge if b.round => peaked(b).then(|| (middle, b.height + b.pitch.max(0.0) * def.hitbox[0].min(def.hitbox[1]) / 2.0)),
            Handle::Ridge => matches!(b.roof, RoofKind::Gable | RoofKind::Hip).then(|| (middle, b.height + b.pitch.max(0.0) * across)),
            Handle::Opening(k) if b.round => {
                let o = b.openings.get(k)?;
                Some((on_round(def, middle, o.angle), o.sill.max(0.0) + o.size[1] / 2.0))
            }
            Handle::Overhang => {
                let o = b.overhang.max(0.0);
                let eave = if matches!(b.roof, RoofKind::Gable | RoofKind::Hip) { b.height - b.pitch.max(0.0) * o } else { b.height };
                Some((vec2(x1 + o, y1 + o), eave))
            }
            Handle::Opening(k) => {
                let o = b.openings.get(k)?;
                let (from, to, len) = self.wall_line(ws, def, o.side);
                Some((from + (to - from) * (o.at / len.max(1.0)), o.sill.max(0.0) + o.size[1] / 2.0))
            }
            _ => None,
        }
    }

    /// A point `lift` world pixels above ground point `g`, in the window.
    fn lifted(&self, g: Vec2, lift: f32) -> Option<Pos2> {
        let p = self.window_pos(g)?;
        Some(p - egui::vec2(0.0, lift * render::iso::HEIGHT * self.look?.zoom / self.ppp))
    }

    /// The wall (of those seen: front and east first) and how far along it a click in the window is.
    fn wall_at(&self, ws: &Workspace, def: &PropDef, click: Pos2) -> Option<(WallSide, f32)> {
        let b = def.building.as_ref()?;
        let high = if b.walls { b.height } else { 0.0 };
        for side in [WallSide::South, WallSide::East, WallSide::North, WallSide::West] {
            let (from, to, len) = self.wall_line(ws, def, side);
            let quad = [self.lifted(from, 0.0)?, self.lifted(to, 0.0)?, self.lifted(to, high)?, self.lifted(from, high)?];
            if inside(&quad, click) {
                let (a, z) = (quad[0], quad[1]);
                let t = ((click - a).dot(z - a) / (z - a).length_sq().max(1e-3)).clamp(0.0, 1.0);
                return Some((side, (t * len).round()));
            }
        }
        None
    }

    /// Where round a round building a click in the window is on its wall: the angle (whole
    /// degrees) of the nearest point of the wall's face the view shows under it.
    fn ring_at(&self, ws: &Workspace, def: &PropDef, click: Pos2) -> Option<f32> {
        let b = def.building.as_ref().filter(|b| b.round)?;
        let [x0, y0, x1, y1] = self.footprint(ws, def);
        let middle = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mut best: Option<(f32, f32)> = None;
        for a in 0..360 {
            let g = on_round(def, middle, a as f32);
            let (Some(foot), Some(top)) = (self.lifted(g, 0.0), self.lifted(g, b.height)) else { continue };
            // (Under the click, and of those the nearest the viewer: lowest on the screen.)
            if (foot.x - click.x).abs() <= 4.0 && click.y <= foot.y + 2.0 && click.y >= top.y - 2.0 && best.is_none_or(|(_, y)| foot.y > y) {
                best = Some((a as f32, foot.y));
            }
        }
        best.map(|(a, _)| a)
    }

    /// Where a handle is (world, on the ground).
    fn handle_at(&self, ws: &Workspace, def: &PropDef, h: Handle) -> Option<Vec2> {
        let at = feet(ws.ts());
        let [w, d] = def.hitbox_facing(self.facing);
        match h {
            Handle::Corner(east, north) => Some(vec2(at.x + if east { w / 2.0 } else { -w / 2.0 }, at.y - if north { d } else { 0.0 })),
            Handle::Spot => def.use_spot.as_ref().map(|s| at + Vec2::from(s.offset)),
            Handle::Reach => PropStage::light_of(def, self.state).map(|l| self.reach_at(ws, def, l.radius)),
            Handle::LightAt => PropStage::light_of(def, self.state).map(|_| self.light_at(ws, def)),
            // (Not a point of the ground: see `handle_window`.)
            Handle::Picture => Some(at),
            Handle::Ridge | Handle::Overhang | Handle::Opening(_) => self.building_point(ws, def, h).map(|p| p.0),
            Handle::Size => self.size_point(ws, def).map(|p| p.0),
        }
    }

    /// Where the reach's handle sits (on the ground): on the light's ring where the stage shows
    /// it (east first, then the nearest way round), else on the stage's edge toward the ring's
    /// east (the reach stays what it is: a drag changes it by how far the handle moves).
    fn reach_at(&self, ws: &Workspace, def: &PropDef, radius: f32) -> Vec2 {
        let from = self.light_at(ws, def);
        let r = radius * ws.ts();
        let east = from + vec2(r, 0.0);
        let inner = self.rect.shrink(12.0);
        let Some(look) = self.look.filter(|_| inner.is_positive()) else { return east };
        let seen = |w: Vec2| self.window_pos(w).is_some_and(|p| inner.contains(p));
        for k in 0..=16 {
            for sign in [1.0, -1.0] {
                let a = k as f32 * std::f32::consts::PI / 16.0 * sign;
                let p = from + vec2(a.cos(), a.sin()) * r;
                if seen(p) {
                    return p;
                }
            }
        }
        let Some(p) = self.window_pos(east) else { return east };
        let s = (pos2(p.x.clamp(inner.min.x, inner.max.x), p.y.clamp(inner.min.y, inner.max.y)) - self.rect.min) * self.ppp;
        look.to_world(vec2(s.x, s.y))
    }

    /// Where a handle is in the window. The picture's foot is moved in the picture's own
    /// pixels (right and down, as it is drawn standing), the others lie on the ground.
    fn handle_window(&self, ws: &Workspace, def: &PropDef, h: Handle) -> Option<Pos2> {
        let p = self.window_pos(self.handle_at(ws, def, h)?)?;
        match h {
            Handle::Picture => Some(p + egui::vec2(def.picture_offset[0], def.picture_offset[1]) * self.look?.zoom / self.ppp),
            Handle::Ridge | Handle::Overhang | Handle::Opening(_) => {
                let (g, lift) = self.building_point(ws, def, h)?;
                self.lifted(g, lift)
            }
            Handle::Size => {
                let (g, lift) = self.size_point(ws, def)?;
                self.lifted(g, lift)
            }
            _ => Some(p),
        }
    }

    fn handles(&self, ws: &Workspace, def: &PropDef) -> Vec<Handle> {
        let mut v = vec![Handle::Corner(false, true), Handle::Corner(true, true), Handle::Corner(true, false), Handle::Corner(false, false)];
        if self.model_size(ws, def).is_some() {
            v.push(Handle::Size);
        }
        if def.use_spot.is_some() {
            v.push(Handle::Spot);
        }
        if PropStage::light_of(def, self.state).is_some() {
            v.extend([Handle::Reach, Handle::LightAt]);
        }
        if self.pictured(def) {
            v.push(Handle::Picture);
        }
        if let Some(b) = def.building.as_ref().filter(|_| self.building_handles(def)) {
            if if b.round { peaked(b) } else { matches!(b.roof, RoofKind::Gable | RoofKind::Hip) } {
                v.push(Handle::Ridge);
            }
            // (A round building's eaves go round it: its overhang is set in the form.)
            if !b.round {
                v.push(Handle::Overhang);
            }
            if b.walls {
                v.extend((0..b.openings.len()).map(Handle::Opening));
            }
        }
        v
    }

    /// A handle dragged to the ground point `p` (the picture's foot: by `moved` pixels of the
    /// picture from the prop's place). `fine`: whole pixels instead of steps of four.
    fn drag_to(&self, ws: &Workspace, def: &mut PropDef, h: Handle, (p, pointer): (Vec2, Pos2), moved: Vec2, fine: bool) {
        let ts = ws.ts();
        // A building's handles: what the pointer is at the handle's height.
        if let (Some((g, lift)), Some(look)) = (self.building_point(ws, def, h), self.look) {
            let k = render::iso::HEIGHT * look.zoom / self.ppp;
            let along_x = def.building.as_ref().is_some_and(|b| rustpg_engine::building::ridge_along_x(b, def.hitbox[0], def.hitbox[1]));
            let round = def.building.as_ref().is_some_and(|b| b.round);
            let across = if round { def.hitbox[0].min(def.hitbox[1]) } else if along_x { def.hitbox[1] } else { def.hitbox[0] } / 2.0;
            let [x0, y0, x1, y1] = self.footprint(ws, def);
            let middle = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            // (A round building's opening: the angle whose point at its height is nearest the pointer.)
            let angle = round.then(|| {
                let step = if fine { 1 } else { 5 };
                (0..360).step_by(step).map(|a| a as f32).filter_map(|a| Some((a, self.lifted(on_round(def, middle, a), lift)?.distance(pointer)))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(a, _)| a)
            });
            let wall = def.building.as_ref().and_then(|b| match h {
                Handle::Opening(i) => b.openings.get(i).map(|o| self.wall_line(ws, def, o.side)),
                _ => None,
            });
            let Some(b) = def.building.as_mut() else { return };
            match h {
                Handle::Ridge => {
                    let Some(base) = self.window_pos(g) else { return };
                    let high = (base.y - pointer.y) / k;
                    b.pitch = snapped((high - b.height) / across.max(1.0), if fine { 0.01 } else { 0.05 }).clamp(0.0, 3.0);
                }
                Handle::Overhang => {
                    // (The eaves' corner moves along a line on the screen as the overhang grows:
                    // out and down a slope. The pointer is read along that line.)
                    let slope = if matches!(b.roof, RoofKind::Gable | RoofKind::Hip) { b.pitch.max(0.0) } else { 0.0 };
                    let (Some(h0), Some(h1)) = (self.lifted(vec2(x1, y1), b.height), self.lifted(vec2(x1 + 16.0, y1 + 16.0), b.height - slope * 16.0)) else { return };
                    let dir = (h1 - h0) / 16.0;
                    let o = (pointer - h0).dot(dir) / dir.length_sq().max(1e-4);
                    b.overhang = snapped(o, if fine { 1.0 } else { 2.0 }).clamp(0.0, 64.0);
                }
                Handle::Opening(i) if b.round => {
                    if let (Some(Some(a)), Some(o)) = (angle, b.openings.get_mut(i)) {
                        o.angle = a;
                    }
                }
                Handle::Opening(i) => {
                    let (Some((from, to, len)), Some(o)) = (wall, b.openings.get_mut(i)) else { return };
                    let (Some(a), Some(z)) = (self.lifted(from, lift), self.lifted(to, lift)) else { return };
                    let t = ((pointer - a).dot(z - a) / (z - a).length_sq().max(1e-3)).clamp(0.0, 1.0);
                    let half = (o.size[0] / 2.0).min(len / 2.0);
                    o.at = snapped(t * len, if fine { 1.0 } else { 4.0 }).clamp(half, len - half);
                }
                _ => {}
            }
            return;
        }
        let at = feet(ts);
        let step = if fine { 1.0 } else { 4.0 };
        match h {
            Handle::Corner(_, north) => {
                let [_, d0] = def.hitbox_facing(self.facing);
                let w = snapped(2.0 * (p.x - at.x).abs(), step).clamp(2.0, 16.0 * ts);
                let d = if north { snapped(at.y - p.y, step).clamp(2.0, 16.0 * ts) } else { d0 };
                // (A prop turned a quarter stands across: its own width is what lies north to south.)
                let turned = matches!(self.facing, Facing::Left | Facing::Right) && def.turns();
                def.hitbox = if turned { [d, w] } else { [w, d] };
            }
            Handle::Spot => {
                if let Some(s) = &mut def.use_spot {
                    let o = p - at;
                    s.offset = [snapped(o.x, step / 2.0), snapped(o.y, step / 2.0)];
                }
            }
            Handle::Reach => {
                let from = self.light_at(ws, def);
                let (radius, grabbed) = self.reach_grab.unwrap_or((0.0, 0.0));
                if let Some(l) = PropStage::light_mut(def, self.state) {
                    l.radius = snapped(radius + (p.distance(from) - grabbed) / ts, if fine { 0.05 } else { 0.25 }).clamp(0.25, 30.0);
                }
            }
            Handle::LightAt => {
                if let Some(l) = PropStage::light_mut(def, self.state) {
                    let o = p - at;
                    l.offset = Some([snapped(o.x, step), snapped(o.y, step)]);
                }
            }
            // (A picture is moved by its own pixels: one at a time is the coarse step too.)
            Handle::Picture => def.picture_offset = [snapped(moved.x, if fine { 0.5 } else { 1.0 }).clamp(-8.0 * ts, 8.0 * ts), snapped(moved.y, if fine { 0.5 } else { 1.0 }).clamp(-8.0 * ts, 8.0 * ts)],
            Handle::Ridge | Handle::Overhang | Handle::Opening(_) | Handle::Size => {}
        }
    }

    /// How tall the model is when its top is dragged to `pointer` (in the window): what the
    /// pointer is above the middle of the hitbox, in steps of two pixels (`fine`: half pixels).
    fn size_to(&self, ws: &Workspace, def: &PropDef, pointer: Pos2, fine: bool) -> Option<f32> {
        let (g, _) = self.size_point(ws, def)?;
        let base = self.window_pos(g)?;
        let k = render::iso::HEIGHT * self.look?.zoom / self.ppp;
        Some(snapped((base.y - pointer.y) / k, if fine { 0.5 } else { 2.0 }).clamp(4.0, 1024.0))
    }

    /// A point of the ground as a place in the window.
    fn window_pos(&self, world: Vec2) -> Option<Pos2> {
        let s = self.look?.to_screen(world);
        Some(self.rect.min + egui::vec2(s.x, s.y) / self.ppp)
    }

    /// The script's line: `state=NAME facing=… dark=… hitbox=WxH [spot=X,Y] [light=R]
    /// [building=Roof:WxD:doors/windows/chimneys] view=any|game HANDLE@X,Y…` (where each handle is in the
    /// window, for `drag`; from any side what `PropView::status` says).
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        let Some(def) = ws.project.db.prop(id) else { return "-".into() };
        let mut out = format!("{id} state={} facing={:?} dark={} hitbox={}x{}", def.state_names().get(self.state).cloned().unwrap_or_default(), self.facing, self.dark, def.hitbox[0], def.hitbox[1]);
        if let Some(s) = &def.use_spot {
            out += &format!(" spot={},{}", s.offset[0], s.offset[1]);
            out += &format!(" user={}", if self.user { format!("{:?}", s.pose).to_lowercase() } else { "off".into() });
        }
        if let Some(l) = PropStage::light_of(def, self.state) {
            out += &format!(" light={}", l.radius);
            if let Some([x, y]) = l.offset {
                out += &format!(" lightat={x},{y}");
            }
        }
        if def.picture_offset != [0.0, 0.0] {
            out += &format!(" picture={},{}", def.picture_offset[0], def.picture_offset[1]);
        }
        if let Some((model, height)) = self.model_size(ws, def) {
            out += &format!(" model={model} size={height}");
        }
        if let Some(line) = editor_core::build::building_line(def) {
            out += &format!(" building={line}");
            if let Some(b) = &def.building {
                out += &format!(" roof={:?}:pitch={}:overhang={}", b.ridge, b.pitch, b.overhang);
            }
            if let Some(door) = self.placing {
                out += if door { " placing=door" } else { " placing=window" };
            }
        }
        if self.seen_from_any_side(def) {
            return format!("{out} view=any{}", self.view.status(def));
        }
        out += " view=game";
        for h in self.handles(ws, def) {
            let name = match h {
                Handle::Corner(e, n) => format!("{}{}", if n { "n" } else { "s" }, if e { "e" } else { "w" }),
                Handle::Spot => "spot".into(),
                Handle::Reach => "reach".into(),
                Handle::LightAt => "lightat".into(),
                Handle::Picture => "picture".into(),
                Handle::Ridge => "ridge".into(),
                Handle::Overhang => "overhang".into(),
                Handle::Opening(k) => format!("open{k}"),
                Handle::Size => "size".into(),
            };
            if let Some(p) = self.handle_window(ws, def, h) {
                out += &format!(" {name}@{:.0},{:.0}", p.x, p.y);
            }
        }
        out
    }

    /// The script's words: `state NAME`, `turn`, `dark on|off`, `usual light|picture` (the
    /// light, the picture back where the engine puts it), `add door|window|chimney` (a building's),
    /// `size N` (how tall its 3D model is shown, in pixels), `view …` (from any side: `PropView::word`).
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) {
        let Some(def) = ws.project.db.prop(id) else { return };
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        match arg(0) {
            "state" => self.state = def.state_index(arg(1)).unwrap_or(0),
            "turn" => self.facing = quarter(self.facing),
            "view" => match arg(1) {
                w @ ("any" | "game") => self.any_side = Some(w == "any"),
                "state" => match def.state_index(arg(2)) {
                    Some(k) => self.state = k,
                    None => println!("[prop] it has no state \"{}\": {}", arg(2), def.state_names().join(", ")),
                },
                _ => println!("[prop] {}", self.view.word(ws, id, self.state, &args[1..]).unwrap_or_else(|e| e)),
            },
            "dark" => self.dark = arg(1) != "off",
            "user" => self.user = arg(1) != "off",
            "add" => {
                // (A round building's: at an angle when one is given.)
                let angle = arg(2).parse::<f32>().ok();
                let said = match (arg(1), angle) {
                    ("door", Some(a)) => ws.building_opening_angle(id, true, Some(a)),
                    ("window", Some(a)) => ws.building_opening_angle(id, false, Some(a)),
                    ("door", None) => ws.building_opening(id, true),
                    ("window", None) => ws.building_opening(id, false),
                    ("chimney", _) => ws.building_chimney(id),
                    _ => Err("add door|window|chimney [ANGLE]".to_string()),
                };
                println!("[prop] {}", said.unwrap_or_else(|e| e));
            }
            "put" => self.placing = match arg(1) {
                "door" => Some(true),
                "window" => Some(false),
                _ => None,
            },
            "ridge" => {
                let mut def = def.clone();
                if let Some(b) = &mut def.building {
                    b.ridge = turned_ridge(b, def.hitbox);
                }
                PropStage::put(ws, id, def);
            }
            "look" => println!("[prop] {}", ws.building_look(id, arg(1)).unwrap_or_else(|e| e)),
            "measures" => {
                let n: Vec<f32> = args[2..].iter().filter_map(|a| a.parse().ok()).collect();
                let said = match (arg(1), n.as_slice()) {
                    ("building" | "box", [w, d, h]) => ws.prop_from_measures(id, arg(1) == "building", [*w, *d, *h]),
                    _ => Err("measures building|box W D H".to_string()),
                };
                println!("[prop] {}", said.unwrap_or_else(|e| e));
            }
            "meshy" => self.wants_art = true,
            "size" => {
                let said = match (self.model_size(ws, def), arg(1).parse::<f32>()) {
                    (Some((model, _)), Ok(h)) => ws.model_height(&model, h).map(|_| format!("The model {model} is shown {h} pixels tall")),
                    (None, _) => Err("It isn't drawn as a 3D model in this state".to_string()),
                    (_, Err(_)) => Err("size N: how tall the model is, in pixels".to_string()),
                };
                println!("[prop] {}", said.unwrap_or_else(|e| e));
            }
            "footprint" => {
                let mut def = def.clone();
                match (arg(1).parse::<f32>(), arg(2).parse::<f32>()) {
                    (Ok(w), Ok(d)) if w >= 8.0 && d >= 8.0 => {
                        def.hitbox = [w, d];
                        PropStage::put(ws, id, def);
                    }
                    _ => println!("[prop] footprint W D: whole pixels, at least 8"),
                }
            }
            "usual" => {
                let mut def = def.clone();
                match arg(1) {
                    "light" => {
                        if let Some(l) = PropStage::light_mut(&mut def, self.state) {
                            l.offset = None;
                        }
                    }
                    _ => def.picture_offset = [0.0, 0.0],
                }
                PropStage::put(ws, id, def);
            }
            _ => {}
        }
    }

    /// The prop changed in the workshop: a step of the history.
    fn put(ws: &mut Workspace, id: &str, def: PropDef) -> bool {
        ws.put_prop(id, def)
    }

    /// The workshop. True when it changed the prop.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, thumbs: &mut crate::thumbs::Thumbs, id: &str) -> bool {
        let Some(pos) = ws.project.db.props.iter().position(|p| p.id == id) else { return false };
        let mut def = ws.project.db.props[pos].clone();
        let before = def.clone();
        let names = def.state_names();
        self.state = self.state.min(names.len() - 1);
        if !def.turns() {
            self.facing = Facing::Down;
        }
        // The states as a strip; the one picked is the one shown.
        ui.horizontal_wrapped(|ui| {
            ui.strong("Workshop");
            for (i, name) in names.iter().enumerate() {
                ui.vertical(|ui| {
                    if let Some(rs) = rs {
                        crate::thumbs::boxed(ui, 40.0, || if i == 0 { thumbs.of(ws, rs, rustpg_engine::refactor::RefKind::Prop, id) } else { thumbs.prop_state(ws, rs, &def, i) });
                    }
                    let r = ui.selectable_label(self.state == i, name.as_str()).on_hover_text("Shows the prop in this state");
                    if r.clicked() {
                        self.state = i;
                    }
                });
            }
            if ui.button("+ State").on_hover_text("Another state of the prop (open, lit, broken…): it starts as a copy of the first, with its own picture, light and whether it is in the way set below").clicked() {
                let mut n = def.states.len() + 2;
                while names.iter().any(|s| *s == format!("state{n}")) {
                    n += 1;
                }
                def.states.push(PropState { name: format!("state{n}"), texture: def.texture.clone(), solid: def.solid, light: None, model: String::new(), hours: None });
                self.state = def.states.len();
            }
            ui.separator();
            let any = self.seen_from_any_side(&def);
            if !def.model_at(self.state).is_empty() {
                let mut to = any;
                ui.selectable_value(&mut to, true, "From any side").on_hover_text("The model in the 3D view: turned and zoomed freely, its hitbox, spots and light dragged on it");
                ui.selectable_value(&mut to, false, "In the game").on_hover_text("On a few tiles as the game draws it: turned a quarter, with someone using it, at night by its own light; a building's roof, doors and windows are dragged there");
                if to != any {
                    self.any_side = Some(to);
                }
            }
            if !any && def.turns() && ui.button("Turn").on_hover_text("Shows it turned a quarter further, as R does for a placed one").clicked() {
                self.facing = quarter(self.facing);
            }
            if let Some(s) = def.use_spot.as_ref().filter(|_| !any) {
                let doing = match s.pose {
                    rustpg_engine::defs::Pose::Sit => "sitting on it",
                    rustpg_engine::defs::Pose::Lie => "lying in it",
                    rustpg_engine::defs::Pose::Stand => "standing at it",
                };
                ui.toggle_value(&mut self.user, "Someone using it").on_hover_text(format!("Shows a figure {doing} at the spot it is used from, as the game draws someone using it: drag the ring under it to move the spot"));
            }
            if PropStage::light_of(&def, self.state).is_some() {
                ui.toggle_value(&mut self.dark, "In the dark").on_hover_text("Shows it at night, lit by its own light, from far enough away to see how far the light reaches");
            } else {
                self.dark = false;
            }
        });
        // A building: what it is, and a door or a window added like the ones it has. (Its
        // measurements and each opening's numbers are the form's, under Building.)
        // (A door, a window or a chimney added.)
        let mut add: Option<&str> = None;
        // (Another building whose look is taken.)
        let mut look_of: Option<String> = None;
        let mut size_dragged = false;
        if let Some(b) = def.building.clone() {
            ui.horizontal_wrapped(|ui| {
                let doors = b.openings.iter().filter(|o| o.sill <= 0.0).count();
                let count = |n: usize, one: &str, many: &str| match n {
                    0 => format!("no {one}"),
                    1 => format!("1 {one}"),
                    n => format!("{n} {many}"),
                };
                ui.strong("Building");
                ui.label(format!(
                    "{} roof, {} x {} pixels, {}, {}, {}",
                    editor_core::schema::variant_label(&format!("{:?}", b.roof)),
                    def.hitbox[0],
                    def.hitbox[1],
                    count(doors, "door", "doors"),
                    count(b.openings.len() - doors, "window", "windows"),
                    count(b.chimneys.len(), "chimney", "chimneys")
                ));
                if ui.button("Add a door").on_hover_text("On the front (south) wall where it has the most room (the east wall when the front has none left), like the last door it has: its picture and size. Drag it along its wall on the picture, or put one where you click with Click a wall for a door.").clicked() {
                    add = Some("door");
                }
                if ui.button("Add a window").on_hover_text("Where the front (south) and east walls have the most room between their doors, windows and corners (the front on a tie), like the last window it has: its picture, size and how high it sits. Drag it along its wall on the picture.").clicked() {
                    add = Some("window");
                }
                if ui.button("Add a chimney").on_hover_text("On the roof, along the ridge where it has the most room, like the last chimney it has: its picture, size and how far it rises. Where it sits is under Building, Chimneys, in the form below.").clicked() {
                    add = Some("chimney");
                }
            });
            ui.horizontal_wrapped(|ui| {
                // The footprint as two numbers (it is the hitbox: the corners drag it too).
                ui.label("Footprint");
                let wl = ui.label("width");
                let r = ui.add(egui::DragValue::new(&mut def.hitbox[0]).range(8.0..=1024.0).speed(1.0).suffix(" px")).labelled_by(wl.id).on_hover_text("The walls' length east to west (the hitbox's width)");
                size_dragged |= r.dragged();
                if r.drag_started() {
                    self.drags += 1;
                }
                let dl = ui.label("depth");
                let r = ui.add(egui::DragValue::new(&mut def.hitbox[1]).range(8.0..=1024.0).speed(1.0).suffix(" px")).labelled_by(dl.id).on_hover_text("The walls' length north to south (the hitbox's depth)");
                size_dragged |= r.dragged();
                if r.drag_started() {
                    self.drags += 1;
                }
                ui.separator();
                for (door, text, tip) in [(true, "Click a wall for a door", "Then click where on a wall of the picture the door goes (like the last door it has); click the button again to stop"), (false, "Click a wall for a window", "Then click where on a wall of the picture the window goes (like the last window it has: as high up); click the button again to stop")] {
                    let on = self.placing == Some(door);
                    if ui.add_enabled(b.walls && self.facing == Facing::Down, egui::Button::selectable(on, text)).on_hover_text(tip).on_disabled_hover_text("Shown unturned, on a building with walls").clicked() {
                        self.placing = if on { None } else { Some(door) };
                    }
                }
                ui.separator();
                // The style it is built in, chosen where its picture is seen (the form has the field too).
                if !ws.project.db.building_styles.is_empty() {
                    let name = |id: &str| match ws.project.db.building_styles.iter().find(|s| s.id == id) {
                        _ if id.is_empty() => "none".to_string(),
                        Some(s) if !s.name.is_empty() => s.name.clone(),
                        _ => id.to_string(),
                    };
                    let mut style = b.style.clone();
                    let l = ui.label("Built as");
                    egui::ComboBox::from_id_salt(("building style", id))
                        .selected_text(name(&style))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut style, String::new(), "none").on_hover_text("Its own pictures on uneven walls, nothing built onto it");
                            for s in &ws.project.db.building_styles {
                                ui.selectable_value(&mut style, s.id.clone(), name(&s.id)).on_hover_text(s.description.as_str());
                            }
                        })
                        .response
                        .labelled_by(l.id)
                        .on_hover_text("The style of building it is built in: its walls, roof and what is built onto it. The picture below shows it; how uneven it is and what it leaves out are under Building in the form.");
                    if style != b.style {
                        if let Some(b) = &mut def.building {
                            b.style = style;
                        }
                    }
                    ui.separator();
                }
                // Another building's look.
                let others: Vec<(String, String)> = ws.project.db.props.iter().filter(|p| p.id != id && p.building.is_some()).map(|p| (p.id.clone(), if p.name.is_empty() { p.id.clone() } else { p.name.clone() })).collect();
                ui.add_enabled_ui(!others.is_empty(), |ui| {
                    ui.menu_button("Copy the look of...", |ui| {
                        ui.set_max_width(320.0);
                        ui.weak("Its height, roof and pictures (also of doors, windows and chimneys); the footprint, the ridge's way and where the openings are stay this one's.");
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            for (other, name) in &others {
                                ui.horizontal(|ui| {
                                    if let Some(rs) = rs {
                                        crate::thumbs::boxed(ui, 36.0, || thumbs.of(ws, rs, rustpg_engine::refactor::RefKind::Prop, other));
                                    }
                                    if ui.button(name.as_str()).on_hover_text(format!("{name} ({other})")).clicked() {
                                        look_of = Some(other.clone());
                                        ui.close();
                                    }
                                });
                            }
                        });
                    })
                    .response
                    .on_hover_text("Gives it the walls, roof and pictures of another building of the project");
                });
            });
            ui.weak(if self.facing == Facing::Down {
                "On the picture: the ridge dragged up or down makes the roof steeper or flatter (a click turns it), the eaves' corner how far the roof reaches, a door or window moves along its wall. The rest is under Building in the form below."
            } else {
                "Turned, the building is only looked at: its ridge, eaves and openings are dragged with it unturned."
            });
        } else {
            self.placing = None;
        }
        // Where it starts from: measurements (a building or a box), or Meshy.
        let mut measured: Option<(bool, [f32; 3])> = None;
        ui.horizontal_wrapped(|ui| {
            let empty = def.texture.is_empty() && def.model.is_empty() && def.building.is_none() && def.block == 0.0;
            if empty {
                ui.label("It shows nothing yet. Start it from");
            } else {
                ui.weak("Start again from");
            }
            ui.toggle_value(&mut self.measuring, "Measurements...").on_hover_text("A building or a box of the width, depth and height you type, drawn from them (no picture or model needed)");
            if ui.button("Drawn by Meshy...").on_hover_text("Opens Generate art for this prop: a 3D model drawn from its picture and a description. Nothing is spent before you start the job there.").clicked() {
                self.wants_art = true;
            }
        });
        if self.measuring {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut self.measure_building, true, "A building").on_hover_text("Walls and a roof in the look of the project's first building, with a door like its doors in the front's middle");
                    ui.radio_value(&mut self.measure_building, false, "A box").on_hover_text("A block with its picture on the faces (a wall, a counter, a crate), in the way");
                    for (k, (name, tip)) in [("Width", "East to west, pixels (a tile is 32)"), ("Depth", "North to south, pixels"), ("Height", "Up to the eaves for a building, the top for a box, pixels")].into_iter().enumerate() {
                        let l = ui.label(name);
                        ui.add(egui::DragValue::new(&mut self.measures[k]).range(if k == 2 { 4.0..=512.0 } else { 8.0..=1024.0 }).speed(1.0).suffix(" px")).labelled_by(l.id).on_hover_text(tip);
                    }
                    if ui.button("Make it").on_hover_text("Its footprint, what it is drawn as and how high: one step, undone with the rest").clicked() {
                        measured = Some((self.measure_building, self.measures));
                        self.measuring = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.measuring = false;
                    }
                });
            });
        }
        let any = self.seen_from_any_side(&def);
        ui.weak(match (def.use_spot.is_some(), PropStage::light_of(&def, self.state).is_some()) {
            _ if any => "Drag the marks on the model, or type the numbers beside it: the form below has the same. (Shift: pixel by pixel.)",
            (false, false) => "Drag the corners of the hitbox: what is in the way of someone walking, and what E and a click reach. (Shift: pixel by pixel.)",
            (true, false) => "Drag the corners of the hitbox, and the ring to where someone using it sits, lies or stands. (Shift: pixel by pixel.)",
            (false, true) => "Drag the corners of the hitbox, and the point on the circle to how far the light reaches. (Shift: pixel by pixel.)",
            (true, true) => "Drag the corners of the hitbox, the ring to where someone using it is, and the point on the circle to how far the light reaches. (Shift: pixel by pixel.)",
        });
        // What was moved from where the engine puts it goes back with a click. (The row is
        // there before anything is moved: appearing during a drag, it would push the picture
        // down under the pointer.)
        let has_light = PropStage::light_of(&def, self.state).is_some();
        let light_moved = PropStage::light_of(&def, self.state).is_some_and(|l| l.offset.is_some());
        if has_light || self.pictured(&def) {
            ui.horizontal(|ui| {
                if self.pictured(&def) && ui.add_enabled(def.picture_offset != [0.0, 0.0], egui::Button::new("Picture back to its usual place").small()).on_hover_text(format!("It is moved {} pixels right and {} down from standing with the middle of its lower edge on the prop's place", def.picture_offset[0], def.picture_offset[1])).on_disabled_hover_text("Drag the cross at the picture's foot to move the picture on its hitbox").clicked() {
                    def.picture_offset = [0.0, 0.0];
                }
                if has_light && ui.add_enabled(light_moved, egui::Button::new("Light back to its usual place").small()).on_hover_text("North of the prop by two thirds of its picture's height").on_disabled_hover_text("Drag the dot in the ring to where the light sits").clicked() {
                    if let Some(l) = PropStage::light_mut(&mut def, self.state) {
                        l.offset = None;
                    }
                }
            });
        }
        if any {
            (self.look, self.dragging, self.placing) = (None, false, None);
            let changed = PropStage::put(ws, id, def) | self.view.show(ui, ws, rs, id, self.state, self.dark);
            return PropStage::made(ws, id, measured, look_of, add) || changed;
        }
        // The picture.
        let (rect, picture) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(900.0), 300.0), if self.placing.is_some() { Sense::click() } else { Sense::hover() });
        let ppp = ui.ctx().pixels_per_point();
        let size = ((rect.width() * ppp).round().max(16.0) as u32, (rect.height() * ppp).round().max(16.0) as u32);
        let look = match self.look {
            Some(l) if self.dragging && l.screen == vec2(size.0 as f32, size.1 as f32) => l,
            _ => self.camera(ws, &def, size),
        };
        (self.rect, self.look, self.ppp) = (rect, Some(look), ppp);
        ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
        self.draw(ui.ctx(), ws, rs, &def, id, look, size);
        if let Some((tex, _)) = &self.texture {
            ui.painter().image(tex.id, rect, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let painter = ui.painter_at(rect);
        let on_window = |w: Vec2| {
            let s = look.to_screen(w);
            rect.min + egui::vec2(s.x, s.y) / ppp
        };
        let ts = ws.ts();
        let at = feet(ts);
        // The hitbox on the ground.
        let [w, d] = def.hitbox_facing(self.facing);
        let corners = [vec2(at.x - w / 2.0, at.y - d), vec2(at.x + w / 2.0, at.y - d), vec2(at.x + w / 2.0, at.y), vec2(at.x - w / 2.0, at.y)].map(on_window);
        let hitbox = if def.state_look(self.state).1 { Color32::from_rgb(255, 120, 90) } else { Color32::from_rgb(120, 220, 140) };
        if def.building.as_ref().is_some_and(|b| b.round) {
            // A round building: what stops is the ellipse inside the hitbox (its corners dimmer).
            let mid = at - vec2(0.0, d / 2.0);
            let ring: Vec<Pos2> = (0..72).map(|k| k as f32 / 72.0 * std::f32::consts::TAU).map(|a| on_window(mid + vec2(a.sin() * w / 2.0, a.cos() * d / 2.0))).collect();
            painter.add(egui::Shape::closed_line(ring, Stroke::new(1.5_f32, hitbox)));
            painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.0_f32, hitbox.gamma_multiply(0.35))));
        } else {
            painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5_f32, hitbox)));
        }
        // The light's reach.
        if let Some(l) = PropStage::light_of(&def, self.state) {
            let from = self.light_at(ws, &def);
            let ring: Vec<Pos2> = (0..64).map(|k| k as f32 / 64.0 * std::f32::consts::TAU).map(|a| on_window(from + vec2(a.cos(), a.sin()) * l.radius * ts)).collect();
            painter.add(egui::Shape::closed_line(ring, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(l.color[0], l.color[1], l.color[2], 200))));
        }
        // The spot it is used from, with the way its user looks.
        if let Some(s) = &def.use_spot {
            let spot = at + Vec2::from(s.offset);
            let c = on_window(spot);
            let ahead = match s.facing {
                Facing::Down => vec2(0.0, 1.0),
                Facing::Up => vec2(0.0, -1.0),
                Facing::Left => vec2(-1.0, 0.0),
                Facing::Right => vec2(1.0, 0.0),
            };
            painter.circle_stroke(c, 9.0, Stroke::new(1.5_f32, Color32::from_rgb(120, 190, 255)));
            painter.line_segment([c, on_window(spot + ahead * ts * 0.6)], Stroke::new(1.5_f32, Color32::from_rgb(120, 190, 255)));
        }
        // The handles.
        let fine = ui.input(|i| i.modifiers.shift);
        let mut dragging = false;
        // (The model's size dragged: its definition's, not the prop's.)
        let mut sized: Option<f32> = None;
        let model = self.model_size(ws, &def);
        if let (Some(top), Some((g, _))) = (self.handle_window(ws, &def, Handle::Size), self.size_point(ws, &def)) {
            // (A line from the middle of the hitbox up to the model's top: what the handle measures.)
            painter.line_segment([on_window(g), top], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 235, 110, 140)));
        }
        for h in self.handles(ws, &def) {
            let Some(c) = self.handle_window(ws, &def, h) else { continue };
            let sense = if h == Handle::Ridge { Sense::click_and_drag() } else { Sense::drag() };
            let r = ui.interact(egui::Rect::from_center_size(c, egui::vec2(14.0, 14.0)), egui::Id::unique(("prop workshop", id, h.label())), sense);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, h.label()));
            let color = match h {
                Handle::Corner(..) => hitbox,
                Handle::Spot => Color32::from_rgb(120, 190, 255),
                Handle::Reach | Handle::LightAt => Color32::from_rgb(255, 220, 150),
                Handle::Picture => Color32::from_rgb(210, 160, 255),
                Handle::Ridge | Handle::Overhang => Color32::from_rgb(255, 170, 90),
                Handle::Opening(_) => Color32::from_rgb(110, 230, 230),
                Handle::Size => Color32::from_rgb(255, 235, 110),
            };
            let color = if r.hovered() || r.dragged() { Color32::WHITE } else { color };
            match h {
                // (A dot in a ring for the light's middle, a cross for the picture's foot: they
                // may lie on a corner of the hitbox and must be told from it.)
                Handle::LightAt => {
                    painter.circle_filled(c, 3.0, color);
                    painter.circle_stroke(c, 6.0, Stroke::new(1.5_f32, color));
                }
                Handle::Picture => {
                    painter.line_segment([c - egui::vec2(6.0, 0.0), c + egui::vec2(6.0, 0.0)], Stroke::new(2.0_f32, color));
                    painter.line_segment([c - egui::vec2(0.0, 6.0), c + egui::vec2(0.0, 6.0)], Stroke::new(2.0_f32, color));
                }
                _ => {
                    painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(8.0, 8.0)), 2.0, color);
                }
            }
            if r.drag_started() {
                self.drags += 1;
                if h == Handle::Reach {
                    let from = self.light_at(ws, &def);
                    self.reach_grab = PropStage::light_of(&def, self.state).and_then(|l| Some((l.radius, self.handle_at(ws, &def, h)?.distance(from))));
                }
            }
            if r.dragged() {
                dragging = true;
                if let Some(p) = r.interact_pointer_pos() {
                    if h == Handle::Size {
                        sized = self.size_to(ws, &def, p, fine);
                    } else {
                        let s = (p - rect.min) * ppp;
                        let moved = (p - on_window(at)) * ppp / look.zoom;
                        self.drag_to(ws, &mut def, h, (look.to_world(vec2(s.x, s.y)), p), vec2(moved.x, moved.y), fine);
                    }
                }
            }
            // (The ridge clicked, not dragged: turned.)
            if h == Handle::Ridge && r.clicked() {
                if let Some(b) = &mut def.building {
                    b.ridge = turned_ridge(b, def.hitbox);
                }
            }
            let r = r.on_hover_cursor(egui::CursorIcon::Grab);
            r.on_hover_text(match h {
                Handle::Corner(..) => format!("{}: the hitbox is {} x {} pixels ({:.2} x {:.2} tiles)", h.label(), def.hitbox[0], def.hitbox[1], def.hitbox[0] / ts, def.hitbox[1] / ts),
                Handle::Spot => h.label().to_string(),
                Handle::Reach => format!("{}: {} tiles", h.label(), PropStage::light_of(&def, self.state).map_or(0.0, |l| l.radius)),
                Handle::LightAt => format!("{}: drag it to where the lamp's flame, the fire or the window is, on the ground", h.label()),
                Handle::Picture => format!("{}: drag the picture until it stands right on its hitbox ({} right, {} down)", h.label(), def.picture_offset[0], def.picture_offset[1]),
                Handle::Ridge => def.building.as_ref().map_or_else(String::new, |b| format!("{}: drag it up or down for a steeper or flatter roof (pitch {:.2}); a click turns it ({})", h.label(), b.pitch, editor_core::schema::variant_label(&format!("{:?}", b.ridge)))),
                Handle::Overhang => def.building.as_ref().map_or_else(String::new, |b| format!("{}: drag it out or in for how far the roof reaches past the walls ({} pixels)", h.label(), b.overhang)),
                Handle::Opening(k) => def.building.as_ref().and_then(|b| b.openings.get(k)).map_or_else(String::new, |o| format!("{}: a {} on the {:?} wall, {} pixels along it; drag it along the wall", h.label(), if o.sill <= 0.0 { "door" } else { "window" }, o.side, o.at).to_lowercase().replacen("door or window", "Door or window", 1)),
                Handle::Size => model.as_ref().map_or_else(String::new, |(m, height)| format!("{}: {height} pixels ({:.2} tiles); drag it up or down. It is the size of the model {m}: every prop and character showing it changes with it", h.label(), height / ts)),
            });
        }
        let sizes = match &model {
            Some((_, height)) => format!("Hitbox {} x {} px, model {height} px tall", def.hitbox[0], def.hitbox[1]),
            None => format!("Hitbox {} x {} px", def.hitbox[0], def.hitbox[1]),
        };
        painter.text(rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, sizes, egui::FontId::proportional(12.0), Color32::from_gray(170));
        // A door or window put where a wall is clicked.
        let mut put_at = None;
        if let (Some(door), true) = (self.placing, picture.clicked()) {
            let round = def.building.as_ref().is_some_and(|b| b.round);
            let place = picture.interact_pointer_pos().and_then(|p| if round { self.ring_at(ws, &def, p).map(Place::Angle) } else { self.wall_at(ws, &def, p).map(|(s, at)| Place::Along(s, at)) });
            match place {
                Some(place) => put_at = Some((door, place)),
                None => ws.set_status("Click on one of its walls".to_string()),
            }
        }
        if self.placing.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.placing = None;
        }
        let dragging = dragging || size_dragged;
        self.dragging = dragging;
        let mut changed = false;
        if def != before {
            if dragging {
                // (A drag is one step of the history.)
                crate::shell::hold_step(ui.ctx(), ("prop workshop", id, self.drags));
            }
            ws.begin(&format!("Change the prop {}", if def.name.is_empty() { id } else { &def.name }));
            ws.project.db.props[pos] = def;
            ws.stale = true;
            changed = true;
        }
        // The model's size: a step of the definitions of its own, one a drag.
        if let (Some(height), Some((m, was))) = (sized, &model) {
            if height != *was {
                crate::shell::hold_step(ui.ctx(), ("prop workshop", id, self.drags));
                if let Err(e) = ws.model_height(m, height) {
                    ws.set_status(e);
                }
                changed = true;
            }
        }
        if let Some((door, place)) = put_at {
            let said = match place {
                Place::Along(side, at) => ws.building_opening_at(id, door, Some((side, at))),
                Place::Angle(a) => ws.building_opening_angle(id, door, Some(a)),
            }
            .unwrap_or_else(|e| e);
            ws.set_status(said);
            changed = true;
        }
        PropStage::made(ws, id, measured, look_of, add) || changed
    }

    /// What was asked for above the picture: started from measurements, another building's look, a door, window or chimney added. True when something was.
    fn made(ws: &mut Workspace, id: &str, measured: Option<(bool, [f32; 3])>, look_of: Option<String>, add: Option<&str>) -> bool {
        let mut changed = false;
        if let Some((building, size)) = measured {
            let said = ws.prop_from_measures(id, building, size).unwrap_or_else(|e| e);
            ws.set_status(said);
            changed = true;
        }
        if let Some(from) = look_of {
            let said = ws.building_look(id, &from).unwrap_or_else(|e| e);
            ws.set_status(said);
            changed = true;
        }
        if let Some(what) = add {
            let said = if what == "chimney" { ws.building_chimney(id) } else { ws.building_opening(id, what == "door") }.unwrap_or_else(|e| e);
            ws.set_status(said);
            changed = true;
        }
        changed
    }

    /// Draws the stage with the game's renderer: a few tiles, the prop on them, at night its light.
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, ctx: &egui::Context, ws: &Workspace, rs: Option<&RenderState>, def: &PropDef, id: &str, look: Look, size: (u32, u32)) {
        let Some(rs) = rs else { return };
        if ws.gpu == editor_core::Gpu::No {
            return;
        }
        use gfx::prelude::*;
        let ts = ws.ts();
        let at = feet(ts);
        let mut map = Map::new("@prop", TILES, TILES);
        let mut e = EntityInstance::new(1, EntityKind::Prop, id, at.x, at.y);
        e.state = if self.state == 0 { String::new() } else { def.state_names()[self.state].clone() };
        e.facing = self.facing;
        map.entities.push(e);
        let scene = Scene { db: &ws.project.db, assets: &ws.assets, look, hour: None, softness: ws.project.config.shadow_softness, whole_walls: false, outlined: Default::default() };
        let mut screen = self.screen.take().unwrap_or_else(|| gfx::Screen::new(size.0, size.1, 1.0));
        screen.resize(size.0, size.1, 1.0);
        let mut input = std::mem::take(&mut self.input);
        let (dark, mut light_pass) = (self.dark, self.light_pass.take());
        // Someone using it: the mannequin at the spot, in the pose the game draws (a model
        // without a sit / sleep clip: its standing pose cut off or laid down).
        let user = def.use_spot.as_ref().filter(|_| self.user).map(|s| (s.pose, at + Vec2::from(s.offset), s.facing, s.cover.clone()));
        let mut waiting = false;
        gfx::with_screen(&mut screen, &mut input, || {
            let cam = look.ground();
            clear_background(Color::from_rgba(32, 34, 40, 255));
            set_camera(&cam);
            // The ground: tiles to measure by, the prop's own one a little lighter.
            for y in 0..TILES {
                for x in 0..TILES {
                    let own = x == TILES / 2 && y == TILES / 2;
                    let shade = if own { 74 } else if (x + y) % 2 == 0 { 58 } else { 52 };
                    draw_rectangle(x as f32 * ts, y as f32 * ts, ts, ts, Color::from_rgba(shade, shade + 6, shade, 255));
                }
            }
            scene.draw_objects(&map, look.visible(), false, WHITE, false, &crate::scene::Hide::default(), &[]);
            if let Some((pose, pos, facing, cover)) = &user {
                let a = rustpg_engine::defs::Appearance::default();
                waiting = !scene.standing(*pos, || ws.assets.draw_on_furniture(&ws.project.db, &a, &Default::default(), (*pose, *pos, *facing), (cover, at), get_time() as f32, WHITE));
            }
            if dark {
                if let Some(ambient) = render::lighting::ambient(MapLighting { mode: LightMode::Dark, darkness: 0.85, ..Default::default() }, 0.0) {
                    light_pass.get_or_insert_with(LightPass::new).draw(&cam, ambient, &scene.lights(&map, &Default::default()), ts, get_time());
                    set_camera(&cam);
                }
            }
        });
        (self.screen, self.input, self.light_pass) = (Some(screen), input, light_pass);
        // (The figure's pose is rendered for the next frame.)
        if waiting {
            ctx.request_repaint();
        }
        // egui shows the picture; a new size is a new texture.
        if let Some(screen) = &self.screen {
            let view = screen.texture().view();
            match &mut self.texture {
                Some((_, was)) if *was == size => {}
                Some((tex, was)) => {
                    rs.renderer.write().update_egui_texture_from_wgpu_texture(&rs.device, view, eframe::wgpu::FilterMode::Linear, tex.id);
                    *was = size;
                }
                None => self.texture = Some((crate::thumbs::Registered::new(rs, view, eframe::wgpu::FilterMode::Linear), size)),
            }
        }
    }
}

/// The other way for a building's ridge than the one it runs now.
fn turned_ridge(b: &rustpg_engine::defs::BuildingShape, hitbox: [f32; 2]) -> Ridge {
    if rustpg_engine::building::ridge_along_x(b, hitbox[0], hitbox[1]) {
        Ridge::NorthSouth
    } else {
        Ridge::EastWest
    }
}

/// Where a door or window is put by a click on the picture: along a wall, or round a round one.
#[derive(Clone, Copy)]
enum Place {
    Along(WallSide, f32),
    Angle(f32),
}

/// Whether round building `b`'s roof rises to a point or a dome (not flat).
fn peaked(b: &rustpg_engine::defs::BuildingShape) -> bool {
    matches!(rustpg_engine::building::roof_of(b), RoofKind::Cone | RoofKind::Dome) && !b.is_room()
}

/// The point of round building `def`'s wall (the ellipse in its hitbox about `middle`) at
/// `angle` degrees from the south toward the east, on the ground.
fn on_round(def: &PropDef, middle: Vec2, angle: f32) -> Vec2 {
    let a = angle.to_radians();
    middle + vec2(a.sin() * def.hitbox[0] / 2.0, a.cos() * def.hitbox[1] / 2.0)
}

/// Whether `p` is inside the four-sided `quad` (its corners in order, either way round).
fn inside(quad: &[Pos2; 4], p: Pos2) -> bool {
    let side = |a: Pos2, b: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s: Vec<f32> = (0..4).map(|k| side(quad[k], quad[(k + 1) % 4])).collect();
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        stage: PropStage,
        thumbs: crate::thumbs::Thumbs,
        dir: std::path::PathBuf,
    }

    fn copy(from: &std::path::Path, to: &std::path::Path) {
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

    fn drag(h: &mut Harness<State>, label: &str, by: egui::Vec2) {
        let from = h.get_by_label(label).rect().center();
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + by * (k as f32 / 4.0));
            h.run();
        }
        h.drop_at(from + by);
        h.run();
        h.run();
    }

    #[test]
    fn a_props_hitbox_use_spot_and_light_are_dragged_on_its_picture() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let chair = ws.project.db.prop("chair").expect("the example has a chair").clone();
        assert!(chair.use_spot.is_some() && chair.light.is_none());
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 600.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "chair");
            },
            State { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        // The north-east corner dragged east along the ground (two to the right, one down on the
        // screen): the hitbox gets wider on both sides and keeps its depth; one step.
        assert!(h.query_all_by_label("How far the light reaches").next().is_none());
        drag(&mut h, "The hitbox's north-east corner", egui::vec2(40.0, 20.0));
        let s = h.state();
        let now = s.ws.project.db.prop("chair").unwrap().hitbox;
        assert!(now[0] > chair.hitbox[0] + 8.0 && now[1] == chair.hitbox[1], "{:?} -> {now:?}", chair.hitbox);
        assert_eq!(now[0] % 4.0, 0.0, "in steps of four pixels");
        assert_eq!(s.ws.timeline.done.len(), 1, "{:?}", s.ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        assert_eq!(s.ws.timeline.done[0].label, "Change the prop Chair");
        // The spot it is used from, dragged to the south (to the left and down on the screen).
        let was = chair.use_spot.as_ref().unwrap().offset;
        drag(&mut h, "The spot it is used from", egui::vec2(-30.0, 15.0));
        let spot = h.state().ws.project.db.prop("chair").unwrap().use_spot.as_ref().unwrap().offset;
        assert!(spot[1] > was[1] + 8.0 && (spot[0] - was[0]).abs() < 6.0, "{was:?} -> {spot:?}");
        assert_eq!(h.state().ws.timeline.done.len(), 2);
        // Another state: it starts as the first and is the one shown.
        h.get_by_label("+ State").click();
        h.run();
        h.run();
        let s = h.state();
        let def = s.ws.project.db.prop("chair").unwrap();
        assert_eq!(def.states.len(), chair.states.len() + 1);
        assert_eq!(s.stage.state, def.states.len());
        assert_eq!(def.states.last().unwrap().texture, def.texture);
        h.get_by_label(chair.default_state.as_str()).click();
        h.run();
        assert_eq!(h.state().stage.state, 0);
        // All of it undone.
        for _ in 0..3 {
            h.state_mut().ws.undo().unwrap();
        }
        assert_eq!(h.state().ws.project.db.prop("chair").unwrap(), &chair);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// From any side: the marks dragged by their names, the numbers beside them typed, a state stepped to.
    #[test]
    fn a_props_marks_are_dragged_on_its_model_seen_from_any_side() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-view");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let (lamp, chair, chest) = ("street_lamp", "chair", "chest");
        let [lamp, chair, chest] = [lamp, chair, chest].map(|id| ws.project.db.prop(id).unwrap().clone());
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 800.0)).build_ui_state(
            |ui, s: &mut (State, &str)| {
                let (s, id) = (&mut s.0, s.1);
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, id);
            },
            (State { ws, stage: PropStage::default(), thumbs: Default::default(), dir }, "street_lamp"),
        );
        let drag = |h: &mut Harness<(State, &str)>, label: &str, by: egui::Vec2| {
            let from = h.get_by_role_and_label(egui::accesskit::Role::Button, label).rect().center();
            h.hover_at(from);
            h.run();
            h.drag_at(from);
            h.run();
            for k in 1..=4 {
                h.hover_at(from + by * (k as f32 / 4.0));
                h.run();
            }
            h.drop_at(from + by);
            h.run();
            h.run();
        };
        let now = |h: &Harness<(State, &str)>, id: &str| h.state().0.ws.project.db.prop(id).unwrap().clone();
        let steps = |h: &Harness<(State, &str)>| h.state().0.ws.timeline.done.len();
        h.run();
        // The lamp's light from the front: up is up, one drag one step.
        h.get_by_label("From the front").click();
        h.run();
        drag(&mut h, "Light", egui::vec2(30.0, -40.0));
        let was = lamp.light.as_ref().unwrap().offset.unwrap();
        let light = now(&h, "street_lamp").light.unwrap();
        let at = light.offset.unwrap();
        assert!(at[0] >= was[0] + 4.0 && at[1] <= was[1] - 4.0 && at[0] % 4.0 == 0.0 && at[1] % 4.0 == 0.0, "{was:?} -> {at:?}");
        assert_eq!((steps(&h), light.radius), (1, lamp.light.as_ref().unwrap().radius));
        // (The anchor: the words beside the picture and the mark on it, which only says where it is.)
        assert_eq!(h.query_all_by_label("Anchor").count(), 2);
        // The hitbox by its east side, seen from above: wider on both sides, no deeper.
        h.get_by_label("From above").click();
        h.run();
        drag(&mut h, "Hitbox: east side", egui::vec2(40.0, 25.0));
        let b = now(&h, "street_lamp").hitbox;
        assert!(b[0] >= lamp.hitbox[0] + 8.0 && b[0] % 4.0 == 0.0 && b[1] == lamp.hitbox[1], "{:?} -> {b:?}", lamp.hitbox);
        drag(&mut h, "Hitbox: south-west corner", egui::vec2(-20.0, 20.0));
        let c = now(&h, "street_lamp").hitbox;
        assert!(c[0] > b[0] && c[1] > b[1], "{b:?} -> {c:?}");
        assert_eq!(steps(&h), 3);
        // A drag beside the marks turns the view and changes nothing.
        let middle = h.get_by_label("The prop from any side").rect();
        let from = middle.left_top() + egui::vec2(60.0, 60.0);
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        h.hover_at(from + egui::vec2(30.0, -20.0));
        h.run();
        h.drop_at(from + egui::vec2(30.0, -20.0));
        h.run();
        assert!(h.state().0.stage.view.orbit.yaw != 0.0 && h.state().0.stage.view.orbit.elevation < 90.0);
        assert_eq!(steps(&h), 3);
        // The wheel is the page's; with Ctrl it zooms.
        let wheel = |h: &mut Harness<(State, &str)>, modifiers: egui::Modifiers| {
            h.hover_at(from);
            h.event_modifiers(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, 80.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers }, modifiers);
            h.run_steps(20);
            h.state().0.stage.view.orbit.zoom
        };
        assert_eq!(wheel(&mut h, egui::Modifiers::NONE), 1.0);
        assert!(wheel(&mut h, egui::Modifiers::CTRL) > 1.05);
        // Typed beside the picture.
        h.get_by_label("Hitbox width").focus();
        h.run();
        h.get_by_label("Hitbox width").type_text("26");
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        assert_eq!((now(&h, "street_lamp").hitbox, steps(&h)), ([26.0, c[1]], 4));
        for _ in 0..4 {
            h.state_mut().0.ws.undo().unwrap();
        }
        assert_eq!(now(&h, "street_lamp"), lamp);
        // The chair's use spot, and the way someone on it looks.
        h.state_mut().1 = "chair";
        h.run();
        h.run();
        h.get_by_label("From above").click();
        h.run();
        drag(&mut h, "Use spot", egui::vec2(24.0, 24.0));
        let (was, spot) = (chair.use_spot.as_ref().unwrap(), now(&h, "chair").use_spot.unwrap());
        assert!(spot.offset[0] > was.offset[0] && spot.offset[1] > was.offset[1] && spot.facing == was.facing, "{:?} -> {:?}", was.offset, spot.offset);
        h.get_by_label("Use spot looks").click();
        h.run();
        h.get_by_label("Up").click();
        h.run();
        h.run();
        assert_eq!(now(&h, "chair").use_spot.unwrap().facing, Facing::Up);
        // The chest: used from beside it, said and not a field; its states stepped through, each with its model.
        h.state_mut().1 = "chest";
        h.run();
        h.run();
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Use spot").is_none(), "no mark of it on the picture");
        h.get_by_label("Not a field of this prop: the hero uses it from any free tile beside it, facing it (the four faint rings).");
        h.get_by_label("open").click();
        h.run();
        let s = &h.state().0;
        assert!(s.stage.status(&s.ws, "chest").contains(" model=chest_open_3d ") && s.stage.status(&s.ws, "chest").contains(" view=any "));
        // And back to the game's picture, where its corners are.
        h.get_by_label("In the game").click();
        h.run();
        h.run();
        h.get_by_label("The hitbox's north-east corner");
        assert_eq!(now(&h, "chest"), chest);
        let dir = h.state().0.dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_models_size_is_dragged_on_the_picture_as_one_step_and_undone() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-size");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let chest = ws.project.db.prop("chest").expect("the example has a chest").clone();
        assert_eq!(chest.model, "chest_3d");
        let was = ws.project.db.model("chest_3d").unwrap().height;
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 600.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "chest");
            },
            State { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        let status = h.state().stage.status(&h.state().ws, "chest");
        assert!(status.contains(&format!(" model=chest_3d size={was}")) && status.contains(" size@"), "{status}");
        // The model's top dragged up: taller, in steps of two pixels, one step; the prop the same.
        let zoom = h.state().stage.look.unwrap().zoom;
        drag(&mut h, "How tall the model is", egui::vec2(0.0, -40.0));
        let s = h.state();
        let now = s.ws.project.db.model("chest_3d").unwrap().height;
        let up = 40.0 / (zoom * render::iso::HEIGHT);
        assert!(now > was + up * 0.5 && now < was + up * 1.5 + 2.0, "{was} -> {now} (a drag of {up:.1} pixels up)");
        assert_eq!(now % 2.0, 0.0, "in steps of two pixels");
        assert_eq!(s.ws.project.db.prop("chest").unwrap(), &chest);
        assert_eq!(s.ws.timeline.done.len(), 1, "{:?}", s.ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        assert_eq!(s.ws.timeline.done[0].label, "Chest (3D): its size");
        // The script's word sets it; an undo takes each back.
        let s = h.state_mut();
        s.stage.word(&mut s.ws, "chest", &["size".into(), "30".into()]);
        h.run();
        assert_eq!(h.state().ws.project.db.model("chest_3d").unwrap().height, 30.0);
        h.state_mut().ws.undo().unwrap();
        h.state_mut().ws.undo().unwrap();
        assert_eq!(h.state().ws.project.db.model("chest_3d").unwrap().height, was);
        // Open, it shows the open chest's own model.
        let s = h.state_mut();
        s.stage.word(&mut s.ws, "chest", &["state".into(), "open".into()]);
        h.run();
        assert!(h.state().stage.status(&h.state().ws, "chest").contains(" model=chest_open_3d "));
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_lights_reach_is_dragged_and_the_camera_holds_still_meanwhile() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-light");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let fire = ws.project.db.prop("campfire").expect("the example has a campfire").clone();
        let lit = fire.state_index("lit").expect("with a state lit");
        let was = fire.state_light(lit).expect("that gives light").radius;
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 600.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "campfire");
            },
            State { ws, stage: PropStage { state: lit, dark: true, any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        // Dragged outwards by a known stretch of the screen: the reach grows by what that is on
        // the ground at the zoom the drag began with (the picture doesn't zoom out under it).
        let zoom = h.state().stage.look.unwrap().zoom;
        drag(&mut h, "How far the light reaches", egui::vec2(60.0, 30.0));
        let s = h.state();
        let now = s.ws.project.db.prop("campfire").unwrap().state_light(lit).unwrap().radius;
        let east = 60.0 / (zoom / render::iso::UPRIGHT) / s.ws.ts();
        assert!(now > was && (now - was) < east * 1.5 + 0.5, "{was} -> {now} (a drag of {east:.2} tiles east)");
        assert_eq!(now % 0.25, 0.0, "in quarters of a tile");
        assert_eq!(s.ws.timeline.done.len(), 1);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn a_lights_place_and_a_pictures_foot_are_dragged_and_put_back() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-place");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        // (The example's lamp is a 3D model with no picture: here it is drawn from a picture (the
        // birch's, which has a foot), its light where the engine puts it.)
        let lamp = ws.project.db.props.iter_mut().find(|p| p.id == "street_lamp").expect("the example has a street lamp");
        lamp.model.clear();
        lamp.states.iter_mut().for_each(|s| s.model.clear());
        lamp.texture = rustpg_engine::defs::TextureRef::new("birch_painted", 0);
        lamp.light.iter_mut().for_each(|l| l.offset = None);
        let lamp = lamp.clone();
        ws.history_frame(None);
        assert!(lamp.light.as_ref().is_some_and(|l| l.offset.is_none()) && lamp.picture_offset == [0.0, 0.0] && lamp.model.is_empty());
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 600.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "street_lamp");
            },
            State { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        // The picture's foot dragged right and up by a stretch of the screen: the picture is
        // moved by that many of its own pixels, whole ones, as one step.
        let zoom = h.state().stage.look.unwrap().zoom;
        drag(&mut h, "Where the picture stands", egui::vec2(10.0 * zoom, -6.0 * zoom));
        let now = h.state().ws.project.db.prop("street_lamp").unwrap().picture_offset;
        assert!((now[0] - 10.0).abs() <= 1.0 && (now[1] + 6.0).abs() <= 1.0 && now[0].fract() == 0.0, "{now:?}");
        assert_eq!(h.state().ws.timeline.done.len(), 1);
        // The light's middle dragged on the ground: it has a place of its own now, in steps of
        // four pixels, and the point its reach is dragged by went with it.
        let reach = h.state().stage.handle_window(&h.state().ws, h.state().ws.project.db.prop("street_lamp").unwrap(), Handle::Reach).unwrap();
        // (The lamp's reach is wider than the stage shows by day: its handle is on the ring
        // where the stage shows it, or at the stage's edge, never outside.)
        assert!(h.state().stage.rect.shrink(11.0).contains(reach), "{reach:?} outside {:?}", h.state().stage.rect);
        drag(&mut h, "Where the light sits", egui::vec2(-40.0, -20.0));
        let s = h.state();
        let def = s.ws.project.db.prop("street_lamp").unwrap();
        let at = def.light.as_ref().unwrap().offset.expect("the light has its own place");
        assert!(at[0] % 4.0 == 0.0 && at[1] % 4.0 == 0.0, "{at:?}");
        assert_ne!(s.stage.handle_window(&s.ws, def, Handle::Reach).unwrap(), reach);
        assert_eq!(s.ws.timeline.done.len(), 2);
        // Each goes back to where the engine puts it with a click.
        h.get_by_label("Light back to its usual place").click();
        h.run();
        h.get_by_label("Picture back to its usual place").click();
        h.run();
        let def = h.state().ws.project.db.prop("street_lamp").unwrap();
        assert_eq!(def, &lamp, "as it was");
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    fn click(h: &mut Harness<State>, at: egui::Pos2) {
        h.hover_at(at);
        h.run();
        h.drag_at(at);
        h.run();
        h.drop_at(at);
        h.run();
        h.run();
    }

    #[test]
    fn a_buildings_ridge_eaves_and_openings_are_dragged_and_a_door_put_where_clicked() {
        use rustpg_engine::defs::Ridge;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-handles");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let id = "cottage_red_small";
        let cottage = ws.project.db.prop(id).unwrap().clone();
        let shape = cottage.building.clone().unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "cottage_red_small");
            },
            State { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        let now = |h: &Harness<State>| h.state().ws.project.db.prop(id).unwrap().building.clone().unwrap();
        // The ridge dragged up: a steeper roof, in steps of 0.05; one step.
        drag(&mut h, "The roof's ridge", egui::vec2(0.0, -30.0));
        let b = now(&h);
        assert!(b.pitch > shape.pitch + 0.1 && ((b.pitch * 20.0).round() - b.pitch * 20.0).abs() < 1e-3, "{} -> {}", shape.pitch, b.pitch);
        assert_eq!(h.state().ws.timeline.done.len(), 1);
        // A click on it turns it.
        h.get_by_label("The roof's ridge").click();
        h.run();
        h.run();
        assert_eq!(now(&h).ridge, Ridge::NorthSouth, "the cottage is square: Auto ran east to west");
        // The eaves' corner dragged outwards: the roof reaches further.
        drag(&mut h, "The roof's eaves", egui::vec2(24.0, 24.0));
        assert!(now(&h).overhang > shape.overhang + 4.0, "{} -> {}", shape.overhang, now(&h).overhang);
        // The first door or window moved along its wall to the east (right and down on the screen).
        let first = shape.openings[0].clone();
        drag(&mut h, "Door or window 1", egui::vec2(-40.0, -20.0 * if first.side == rustpg_engine::defs::WallSide::East { -1.0 } else { 1.0 }));
        let moved = now(&h).openings[0].clone();
        assert!((moved.at - first.at).abs() >= 8.0 && moved.at % 4.0 == 0.0 && moved.side == first.side, "{} -> {}", first.at, moved.at);
        assert_eq!(h.state().ws.timeline.done.len(), 4);
        // A door where the front wall is clicked, a quarter of the way along it, low down.
        h.get_by_label("Click a wall for a door").click();
        h.run();
        assert!(h.state().stage.status(&h.state().ws, id).contains(" placing=door"));
        let (ws, stage) = (&h.state().ws, &h.state().stage);
        let def = ws.project.db.prop(id).unwrap();
        let (from, to, _) = stage.wall_line(ws, def, rustpg_engine::defs::WallSide::South);
        let at = stage.lifted(from + (to - from) * 0.25, 12.0).unwrap();
        click(&mut h, at);
        let b = now(&h);
        let door = b.openings.last().unwrap();
        assert_eq!((b.openings.len(), door.side, door.sill), (shape.openings.len() + 1, rustpg_engine::defs::WallSide::South, 0.0));
        assert!((door.at - 40.0).abs() <= 6.0, "a quarter of 160: {}", door.at);
        // The look of the stone house: its pictures and roof, the cottage's footprint kept.
        h.get_by_label("Copy the look of...").click();
        h.run();
        h.get_by_label("Stone house").click();
        h.run();
        h.run();
        let stone = h.state().ws.project.db.prop("house_stone").unwrap().building.clone().unwrap();
        let b = now(&h);
        assert_eq!((b.wall.clone(), b.roof_picture.clone(), b.height), (stone.wall, stone.roof_picture, stone.height));
        assert_eq!(h.state().ws.project.db.prop(id).unwrap().hitbox, cottage.hitbox);
        assert_eq!(h.state().ws.timeline.done.last().map(|c| c.label.as_str()), Some("Give Small red-roofed cottage the look of Stone house"));
        // Another style, chosen beside the picture.
        let steps = h.state().ws.timeline.done.len();
        h.get_by_label("Built as").click();
        h.run();
        h.get_by_label("Heavy stone and timber").click();
        h.run();
        h.run();
        assert_eq!((now(&h).style.as_str(), h.state().ws.timeline.done.len()), ("heavy_stone", steps + 1));
        // Everything undone: as it was.
        while !h.state().ws.timeline.done.is_empty() {
            h.state_mut().ws.undo().unwrap();
        }
        assert_eq!(h.state().ws.project.db.prop(id).unwrap(), &cottage);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_seat_shows_someone_using_it_and_a_prop_starts_from_measurements() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-start");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "chair");
            },
            State { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), dir },
        );
        h.run();
        // The chair has someone sitting on it, until that is switched off.
        assert!(h.state().stage.status(&h.state().ws, "chair").contains(" user=sit"));
        h.get_by_label("Someone using it").click();
        h.run();
        assert!(h.state().stage.status(&h.state().ws, "chair").contains(" user=off"));
        // Started again from measurements: a box 40 high on a footprint of 64 x 32.
        h.get_by_label("Measurements...").click();
        h.run();
        h.get_by_label("A box").click();
        h.run();
        h.state_mut().stage.measures = [64.0, 32.0, 40.0];
        h.run();
        h.get_by_label("Make it").click();
        h.run();
        h.run();
        let p = h.state().ws.project.db.prop("chair").unwrap();
        assert!(p.block == 40.0 && p.hitbox == [64.0, 32.0] && p.building.is_none(), "{} {:?}", p.block, p.hitbox);
        assert_eq!(h.state().ws.timeline.done.last().map(|c| c.label.as_str()), Some("Chair from measurements"));
        // Meshy: only asked for (the shell opens Generate art); nothing is started here.
        h.get_by_label("Drawn by Meshy...").click();
        h.run();
        assert!(h.state().stage.wants_art);
        let dir = h.state().dir.clone();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A building's workshop with its form below, as the prop's tab has them.
    struct Both {
        ws: Workspace,
        stage: PropStage,
        thumbs: crate::thumbs::Thumbs,
        lists: Vec<(rustpg_engine::refactor::RefKind, Vec<(String, String)>)>,
    }

    #[test]
    fn a_buildings_window_and_chimney_are_added_and_its_ridge_turned_by_number() {
        use egui_kittest::kittest::NodeT;
        use rustpg_engine::defs::{Ridge, WallSide};
        use rustpg_engine::refactor::RefKind;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = rustpg_engine::paths::test_scratch("propshop-building");
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let id = "cottage_red_small";
        let cottage = ws.project.db.prop(id).expect("the example has the small cottage").clone();
        let shape = cottage.building.clone().unwrap();
        assert_eq!(shape.ridge, Ridge::Auto);
        let lists = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 3000.0)).build_ui_state(
            |ui, s: &mut Both| {
                let held = ui.ctx().data_mut(|d| d.remove_temp::<u64>(crate::shell::held_step_id()));
                s.ws.history_frame(held.or(ui.ctx().memory(|m| m.focused()).map(|id| id.value())));
                s.stage.show(ui, &mut s.ws, None, &mut s.thumbs, "cottage_red_small");
                // (The form below, as the shell shows it: a change is the definition's.)
                let mut value = s.ws.def_value(RefKind::Prop, "cottage_red_small").unwrap();
                let mut cx = crate::form::Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                if crate::form::definition_ui(ui, &mut cx, editor_core::schema::of_kind(RefKind::Prop).unwrap(), &mut value) {
                    let said = std::mem::take(&mut cx.said);
                    crate::form::take(&mut s.ws, RefKind::Prop, "cottage_red_small", value, &said).unwrap();
                }
            },
            Both { ws, stage: PropStage { any_side: Some(false), ..Default::default() }, thumbs: Default::default(), lists },
        );
        h.run();
        // What it is, said above the picture.
        h.get_by_label("Gable roof, 160 x 160 pixels, 1 door, 3 windows, no chimney");
        assert!(h.state().stage.status(&h.state().ws, id).contains(" building=Gable:160x160:1/3/0 "));
        // A window: like the others, where the walls shown have the most room; one step.
        h.get_by_label("Add a window").click();
        h.run();
        h.run();
        let now = h.state().ws.project.db.prop(id).unwrap().building.clone().unwrap();
        let (last, like) = (now.openings.last().unwrap(), &shape.openings[2]);
        assert_eq!((now.openings.len(), last.size, last.sill, &last.picture), (5, like.size, like.sill, &like.picture));
        assert!(matches!(last.side, WallSide::South | WallSide::East));
        assert!(shape.openings.iter().filter(|o| o.side == last.side).all(|o| (o.at - last.at).abs() >= (o.size[0] + last.size[0]) / 2.0 + 8.0), "{} is close to {:?}", last.at, shape.openings);
        h.get_by_label("Gable roof, 160 x 160 pixels, 1 door, 4 windows, no chimney");
        // A chimney: on the roof, along the ridge (the cottage has none to be like).
        h.get_by_label("Add a chimney").click();
        h.run();
        h.run();
        h.get_by_label("Gable roof, 160 x 160 pixels, 1 door, 4 windows, 1 chimney");
        let c = h.state().ws.project.db.prop(id).unwrap().building.clone().unwrap().chimneys[0].clone();
        assert_eq!((c.at, c.size, c.rise), ([80.0, 76.0], [14.0, 14.0], 14.0));
        // The ridge turned in the form below: its own step.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Ridge").click();
        h.run();
        h.get_by_label("North south").click();
        h.run();
        h.run();
        assert_eq!(h.state().ws.project.db.prop(id).unwrap().building.as_ref().unwrap().ridge, Ridge::NorthSouth);
        // The walls are ticked: the building has them (left out of the file, read as on).
        assert_eq!(h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Walls").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        let labels: Vec<String> = h.state().ws.timeline.done.iter().map(|c| c.label.clone()).collect();
        assert_eq!(labels, ["Add a window to Small red-roofed cottage", "Add a chimney to Small red-roofed cottage", "Small red-roofed cottage: Ridge"]);
        // All undone: as it was.
        h.state_mut().ws.undo();
        h.state_mut().ws.undo();
        h.state_mut().ws.undo();
        h.run();
        assert_eq!(h.state().ws.project.db.prop(id).unwrap(), &cottage);
        let _ = std::fs::remove_dir_all(dir);
    }
}
