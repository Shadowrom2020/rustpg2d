//! The prop workshop's 3D view: the prop's model in the state picked above, drawn by the game's own pass and seen from any side (a drag turns it, the
//! wheel with Ctrl zooms), on the tiles it stands on, with what is typed as numbers elsewhere dragged on it: the hitbox by its sides and corners, the spot it is
//! used from and the one it is worked at from, where its light shines from and how far it reaches, how tall the model is. Beside the picture the same as
//! numbers. What the engine derives (the anchor of a model, where someone stands who uses a chest) is shown and said, not dragged.
//!
//! What a mark is and what a drag of it comes to is `editor_core::propmarks`; the camera and the pose are the engine's (`Orbit`, `Models::clip_pose`), as in the
//! model workshop's view. `PropStage` (`propshop.rs`) shows it for props drawn as models; its other picture is the game's own view.

use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Sense, Stroke};
use eframe::egui_wgpu::RenderState;
use editor_core::propmarks::{self, Mark, Shown};
use editor_core::Workspace;
use gfx::prelude::Vec3;
use rustpg_engine::defs::{Appearance, PropDef};
use rustpg_engine::entity::Facing;
use rustpg_engine::render::model::{ClipOf, ClipPose, Orbit};

/// The picture's height, and how wide it is at least and at most.
const HIGH: f32 = 400.0;
const WIDE: (f32, f32) = (300.0, 820.0);
/// The numbers beside the picture take so much.
const BESIDE: f32 = 320.0;
/// Degrees a drag turns the view by for a point of the window.
const TURN: f32 = 0.5;
const ZOOM: (f32, f32) = (0.25, 12.0);
/// So near to a mark's point the pointer takes hold of it.
const NEAR: f32 = 9.0;
/// The view shows at least this much round the model (world pixels): the tile it stands on with those beside it.
const ROOM: f32 = 44.0;
const FACINGS: [Facing; 4] = [Facing::Down, Facing::Left, Facing::Right, Facing::Up];
const HELP: &str = "view any|game | view turn YAW TILT | view zoom N | view hitbox W D | view usespot X Y [down|left|right|up] | view workspot X Y [down|left|right|up] | view light X Y [REACH] | view light usual | view anchor X Y | view height N | view state NAME | view drag MARK A B (marks: n e s w ne se sw nw usespot workspot light reach height)";

/// A mark being dragged: where the pointer took hold, and the prop (or its model's height) as it was then.
struct Held {
    mark: Mark,
    from: Pos2,
    def: PropDef,
    height: f32,
}

#[derive(Default)]
pub struct PropView {
    pub orbit: Orbit,
    /// The sphere the view looks at, in the prop's space; it stays while a mark is dragged, or what is dragged would move away under the pointer.
    sphere: (Vec3, f32),
    held: Option<Held>,
    /// How many drags there were: each is a step of the history of its own.
    drags: u32,
    /// The mark under the pointer.
    under: Option<Mark>,
    /// Where the marks are in the window, as last drawn: the point itself and what stands for it, which is dragged too.
    places: Vec<(Mark, Pos2, Rect)>,
    screen: Option<gfx::Screen>,
    input: gfx::input::Input,
    texture: Option<(crate::thumbs::Registered, (u32, u32))>,
}

fn flat(p: egui::Vec2) -> gfx::prelude::Vec2 {
    gfx::prelude::vec2(p.x, p.y)
}

/// The marks' colours: each has its letter or word too.
fn color_of(m: Mark, solid: bool) -> Color32 {
    match m {
        Mark::Hitbox(..) => hitbox_color(solid),
        Mark::UseSpot => Color32::from_rgb(120, 190, 255),
        Mark::WorkSpot => Color32::from_rgb(110, 230, 200),
        Mark::Light | Mark::Reach => Color32::from_rgb(255, 220, 150),
        Mark::Height => Color32::from_rgb(255, 235, 110),
        Mark::Anchor => Color32::from_rgb(210, 160, 255),
    }
}

fn hitbox_color(solid: bool) -> Color32 {
    if solid { Color32::from_rgb(255, 120, 90) } else { Color32::from_rgb(120, 220, 140) }
}

fn facing_named(word: &str) -> Option<Facing> {
    FACINGS.into_iter().find(|f| format!("{f:?}").eq_ignore_ascii_case(word))
}

fn tiles(v: f32, ts: f32) -> String {
    format!("{:.2}", v / ts)
}

fn tidy(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// The prop `def` in state `state` as its marks need it.
fn shown(ws: &Workspace, def: &PropDef, state: usize) -> Shown {
    let ts = ws.ts();
    let model = def.model_at(state);
    Shown { state, lift: ws.assets.prop_lift(&ws.project.db, def, state, ts), tall: ws.project.db.model(&model).filter(|_| !model.is_empty()).map(|m| m.height), ts }
}

/// Mark `m` with its numbers, in a sentence.
fn said(ws: &Workspace, def: &PropDef, state: usize, m: Mark) -> String {
    let s = shown(ws, def, state);
    let at = |o: [f32; 2]| format!("{} px east, {} px south of the anchor", tidy(o[0]), tidy(o[1]));
    let of = match m {
        Mark::Hitbox(..) => format!("{} x {} px ({} x {} tiles)", def.hitbox[0], def.hitbox[1], tiles(def.hitbox[0], s.ts), tiles(def.hitbox[1], s.ts)),
        Mark::Height => format!("{} px ({} tiles); the height is the model's: whatever shows it changes with it", s.tall.unwrap_or_default(), tiles(s.tall.unwrap_or_default(), s.ts)),
        Mark::UseSpot => def.use_spot.as_ref().map_or_else(String::new, |u| at(u.offset)),
        Mark::WorkSpot => def.work_spot.as_ref().map_or_else(String::new, |u| at(u.offset)),
        Mark::Light => def.state_light(state).map_or_else(String::new, |l| match l.offset_or(s.lift) {
            [x, y] if y < 0.0 => format!("{} px up over the front edge, {} px east", tidy(-y), tidy(x)),
            [x, y] => format!("low on the ground, {}", at([x, y])),
        }),
        Mark::Reach => format!("{} tiles", def.state_light(state).map_or(0.0, |l| tidy(l.radius))),
        Mark::Anchor => propmarks::anchor_said(def),
    };
    format!("{}: {of}", m.name())
}

impl PropView {
    /// The model of the state shown, posed as the game draws a prop: the first moment of its *idle* clip, or at rest.
    fn pose(ws: &Workspace, def: &PropDef, state: usize) -> Option<ClipPose> {
        let id = def.model_at(state).to_string();
        let models = &ws.assets.models;
        // (One that isn't there would be shown as the mannequin.)
        if id.is_empty() || !models.has(&id) {
            return None;
        }
        let idle = models.def(&id).and_then(|m| m.clips.iter().find(|c| c.anim == "idle")).map(|c| c.clip.clone());
        let look = Appearance { model: id, ..Default::default() };
        idle.and_then(|c| models.clip_pose(&ws.project.db, &look, ClipOf::Named(&c), 0.0)).or_else(|| models.clip_pose(&ws.project.db, &look, ClipOf::Rest, 0.0))
    }

    /// The sphere that takes in the model, its hitbox and its spots.
    fn round(def: &PropDef, s: &Shown, pose: Option<&ClipPose>) -> (Vec3, f32) {
        let (middle, own) = match pose {
            Some(p) => (p.middle * p.pixels(), p.radius * p.pixels()),
            None => (Vec3::Y * s.tall.unwrap_or(s.ts) / 2.0, s.tall.unwrap_or(s.ts) / 2.0),
        };
        let marks = Mark::ALL.into_iter().filter(|m| *m != Mark::Reach).filter_map(|m| propmarks::place(def, s, m));
        (middle, marks.map(|p| (p - middle).length()).fold(own.max(ROOM), f32::max))
    }

    /// The view, with the numbers beside it. True when the prop (or its model) was changed.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, state: usize, dark: bool) -> bool {
        ui.horizontal(|ui| {
            for (name, help, yaw, elevation) in [
                ("As the game sees it", "Back to the side, the height and the distance the game shows it from", Orbit::default().yaw, Orbit::default().elevation),
                ("From above", "Straight down: its ground, for the hitbox and the spots", 0.0, 90.0),
                ("From the front", "Level from the south: how high its light is", 0.0, 0.0),
                ("From the side", "Level from the east", -90.0, 0.0),
            ] {
                if ui.button(name).on_hover_text(help).clicked() {
                    self.orbit = Orbit { yaw, elevation, ..Default::default() };
                }
            }
            ui.weak("Drag to turn, right button to move, Ctrl and wheel to zoom");
        });
        let avail = ui.available_width();
        let mut changed = false;
        if avail >= WIDE.0 + BESIDE {
            ui.horizontal_top(|ui| {
                changed = self.canvas(ui, ws, rs, id, (state, dark), (avail - BESIDE).min(WIDE.1));
                ui.vertical(|ui| changed |= self.rows(ui, ws, id, state));
            });
        } else {
            changed = self.canvas(ui, ws, rs, id, (state, dark), avail.max(WIDE.0));
            changed |= self.rows(ui, ws, id, state);
        }
        changed
    }

    /// The prop's space -> the window, for a picture at `rect`.
    fn to_window(&self, rect: Rect) -> impl Fn(Vec3) -> Pos2 + use<> {
        let m = self.orbit.matrix(self.sphere.0, self.sphere.1, flat(rect.size()));
        move |p| {
            let q = m.project_point3(p);
            rect.min + vec2((q.x + 1.0) / 2.0 * rect.width(), (1.0 - q.y) / 2.0 * rect.height())
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, rs: Option<&RenderState>, id: &str, (state, dark): (usize, bool), wide: f32) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(wide, HIGH), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The prop from any side"));
        let left = egui::PointerButton::Primary;
        // What stands for each mark, where it was drawn last: taken hold of there, or at the point itself.
        let places = std::mem::take(&mut self.places);
        let (mut taken, mut under) = (None, None);
        for (m, _, tag) in &places {
            let still = *m == Mark::Anchor;
            let r = ui.interact(tag.intersect(rect), ui.scope_id().with(("prop mark", id, m.word())), if still { Sense::hover() } else { Sense::drag() });
            r.widget_info(|| egui::WidgetInfo::labeled(if still { egui::Role::Label } else { egui::Role::Button }, true, m.name()));
            taken = taken.or(r.drag_started_by(left).then_some(*m));
            under = under.or((r.hovered() && !still).then_some(*m));
            if let Some(def) = ws.project.db.prop(id) {
                r.on_hover_text(said(ws, def, state, *m));
            }
        }
        let near = |p: Pos2| places.iter().filter(|(m, at, _)| *m != Mark::Anchor && at.distance(p) <= NEAR).min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).map(|p| p.0);
        let (origin, pointer, down, fine) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos(), i.pointer.primary_down(), i.modifiers.shift));
        if resp.drag_started_by(left) {
            taken = origin.and_then(near);
        }
        if let (Some(mark), Some(from), Some(def)) = (taken, origin, ws.project.db.prop(id)) {
            let height = shown(ws, def, state).tall.unwrap_or_default();
            (self.held, self.drags) = (Some(Held { mark, from, def: def.clone(), height }), self.drags + 1);
        }
        self.held = self.held.take().filter(|_| down);
        self.under = under.or_else(|| resp.hover_pos().and_then(near)).filter(|_| !down);
        let mut changed = false;
        if let (Some(h), Some(p)) = (&self.held, pointer) {
            let to = self.to_window(rect);
            let seen = |w: Vec3| flat(to(w) - to(Vec3::ZERO));
            let d = flat(p - h.from);
            if h.mark == Mark::Height {
                match ws.model_height(&h.def.model_at(state), propmarks::height_dragged(h.height, d, seen, fine)) {
                    Ok(c) => changed = c,
                    Err(e) => ws.set_status(e),
                }
            } else if let Some(new) = propmarks::dragged(&h.def, &shown(ws, &h.def, state), h.mark, d, seen, fine) {
                changed = ws.put_prop(id, new);
            }
            if changed {
                crate::shell::hold_step(ui.ctx(), ("prop mark dragged", id, self.drags));
            }
        } else if resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) {
            self.orbit.pan_by(flat(resp.drag_delta()), flat(rect.size()));
        } else if resp.dragged_by(left) {
            let d = resp.drag_delta();
            self.orbit.yaw = (self.orbit.yaw + d.x * TURN + 180.0).rem_euclid(360.0) - 180.0;
            self.orbit.elevation = (self.orbit.elevation + d.y * TURN).clamp(-90.0, 90.0);
        }
        if self.held.is_some() || self.under.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if resp.contains_pointer() {
            // (With Ctrl, or a pinch: the wheel alone scrolls the page, whose form lies below the picture.)
            self.orbit.zoom = (self.orbit.zoom * ui.input(|i| i.zoom_delta())).clamp(ZOOM.0, ZOOM.1);
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
        let Some(def) = ws.project.db.prop(id) else { return changed };
        let s = shown(ws, def, state);
        let mut pose = PropView::pose(ws, def, state);
        if self.held.is_none() {
            self.sphere = PropView::round(def, &s, pose.as_ref());
        }
        if !ui.is_rect_visible(rect) {
            return changed;
        }
        if let Some(p) = &mut pose {
            // (The picture looks at the view's sphere, not at the model's own.)
            (p.middle, p.radius) = (self.sphere.0 / p.pixels(), self.sphere.1 / p.pixels());
        }
        self.draw(ui, ws, rs, (def, &s, dark), pose.as_ref(), rect);
        if let Some((texture, _)) = &self.texture {
            painter.image(texture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        if let Some(why) = pose.is_none().then(|| ws.assets.models.error_of(&def.model_at(state))).flatten() {
            painter.text(rect.center_top() + vec2(0.0, 20.0), egui::Align2::CENTER_CENTER, format!("Its model didn't load: {why}"), egui::FontId::proportional(13.0), Color32::from_rgb(255, 170, 120));
        }
        self.marks(&painter, def, &s, rect);
        if let Some(h) = &self.held {
            let text = painter.layout_no_wrap(said(ws, def, state, h.mark), egui::FontId::proportional(14.0), Color32::WHITE);
            let at = rect.min + vec2(10.0, 10.0);
            painter.rect_filled(Rect::from_min_size(at, text.size()).expand(4.0), 3.0, Color32::from_black_alpha(215));
            painter.galley(at, text, Color32::WHITE);
        }
        painter.text(rect.left_bottom() + vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, "A square is a tile, 32 px. N, E, S, W: the hitbox's sides", egui::FontId::proportional(12.0), Color32::from_gray(170));
        changed
    }

    /// The marks over the picture, and where each can be taken hold of.
    fn marks(&mut self, painter: &egui::Painter, def: &PropDef, s: &Shown, rect: Rect) {
        let to = self.to_window(rect);
        let solid = def.state_look(s.state).1;
        let edge = Color32::from_black_alpha(170);
        let held = self.held.as_ref().map(|h| h.mark);
        let under = self.under;
        let color = |m: Mark| if held.or(under) == Some(m) { Color32::WHITE } else { color_of(m, solid) };
        let line = |a: Pos2, b: Pos2, wide: f32, c: Color32| {
            painter.line_segment([a, b], Stroke::new(wide + 2.0, edge));
            painter.line_segment([a, b], Stroke::new(wide, c));
        };
        let ring = |middle: Vec3, r: f32| -> Vec<Pos2> { (0..64).map(|k| k as f32 / 64.0 * std::f32::consts::TAU).map(|a| to(middle + Vec3::new(a.cos() * r, 0.0, a.sin() * r))).collect() };
        // The hitbox on the ground.
        let [w, d] = def.hitbox.map(|v| v / 2.0);
        let corners = [(-w, -d), (w, -d), (w, d), (-w, d)].map(|(x, z)| to(Vec3::new(x, 0.0, z)));
        painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(4.0_f32, edge)));
        painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(2.0_f32, hitbox_color(solid))));
        // Someone at a spot: their feet, and an arrow the way they look.
        let person = |at: Vec3, looks: Facing, c: Color32| {
            painter.add(egui::Shape::closed_line(ring(at, 7.0), Stroke::new(1.5_f32, c)));
            let (x, z) = looks.dir();
            let (way, across) = (Vec3::new(x, 0.0, z), Vec3::new(-z, 0.0, x));
            line(to(at), to(at + way * 13.0), 1.5, c);
            painter.add(egui::Shape::convex_polygon(vec![to(at + way * 19.0), to(at + way * 12.0 + across * 4.0), to(at + way * 12.0 - across * 4.0)], c, Stroke::new(1.0_f32, edge)));
        };
        if let (Some(u), Some(at)) = (&def.use_spot, propmarks::place(def, s, Mark::UseSpot)) {
            person(at, u.facing, color(Mark::UseSpot));
        }
        if let (Some(u), Some(at)) = (&def.work_spot, propmarks::place(def, s, Mark::WorkSpot)) {
            person(at, u.facing, color(Mark::WorkSpot));
        }
        if propmarks::used_from_beside(def) {
            // (Derived: a free tile beside it, any of the four.)
            let c = color_of(Mark::UseSpot, solid).gamma_multiply(0.6);
            let out = s.ts / 2.0;
            for (at, looks) in [(Vec3::Z * (d + out), Facing::Up), (Vec3::Z * -(d + out), Facing::Down), (Vec3::X * (w + out), Facing::Left), (Vec3::X * -(w + out), Facing::Right)] {
                person(at, looks, c);
            }
        }
        // The light: its reach on the ground, and the line down to the prop's front edge.
        if let (Some(l), Some(middle), Some(at)) = (def.state_light(s.state), propmarks::light_circle(def, s), propmarks::place(def, s, Mark::Light)) {
            painter.add(egui::Shape::closed_line(ring(middle, l.radius * s.ts), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(l.color[0], l.color[1], l.color[2], 200))));
            line(to(Vec3::new(at.x, 0.0, at.z)), to(at), 1.0, color(Mark::Light));
        }
        if let Some(top) = propmarks::place(def, s, Mark::Height) {
            painter.line_segment([to(Vec3::ZERO), to(top)], Stroke::new(1.0_f32, color_of(Mark::Height, solid).gamma_multiply(0.6)));
        }
        // What stands for each mark: a letter or a word, beside its point where there is room.
        let inner = rect.shrink(14.0);
        let points: Vec<(Mark, Pos2)> = Mark::ALL
            .into_iter()
            .filter_map(|m| Some((m, to(propmarks::place(def, s, m)?))))
            // (A reach that goes past the picture is held at its edge: a drag changes it by how far the pointer goes.)
            .map(|(m, p)| (m, if m == Mark::Reach { inner.clamp(p) } else { p }))
            .filter(|(m, p)| inner.contains(*p) || held == Some(*m))
            .collect();
        let mut taken: Vec<Rect> = points.iter().map(|(m, p)| Rect::from_center_size(*p, egui::Vec2::splat(if matches!(m, Mark::Hitbox(..)) { 16.0 } else { 10.0 }))).collect();
        // (The anchor of a model is the middle of the hitbox's front edge, where the south side's letter is: a cross behind it.)
        if let Some((m, p)) = points.iter().find(|(m, _)| *m == Mark::Anchor) {
            line(*p - vec2(15.0, 0.0), *p + vec2(15.0, 0.0), 2.0, color(*m));
            line(*p - vec2(0.0, 15.0), *p + vec2(0.0, 15.0), 2.0, color(*m));
        }
        for (k, (m, p)) in points.iter().enumerate() {
            let c = color(*m);
            if m.tag().is_empty() {
                painter.rect(Rect::from_center_size(*p, vec2(9.0, 9.0)), 1.5, c, Stroke::new(1.5_f32, edge), egui::StrokeKind::Outside);
                self.places.push((*m, *p, Rect::from_center_size(*p, vec2(14.0, 14.0))));
                continue;
            }
            let text = painter.layout_no_wrap(m.tag().to_string(), egui::FontId::proportional(12.0), c);
            let size = (text.size() + vec2(8.0, 3.0)).max(vec2(17.0, 17.0));
            let tag = if matches!(m, Mark::Hitbox(..)) {
                Rect::from_center_size(*p, size)
            } else {
                let (x, y) = (size.x / 2.0 + 14.0, 24.0);
                let free = |r: &Rect| rect.shrink(2.0).contains_rect(*r) && taken.iter().enumerate().all(|(o, t)| o == k || !t.intersects(*r));
                let ways = [(0.0, -y), (x, 0.0), (-x, 0.0), (0.0, y), (x, -y), (-x, -y), (x, y), (-x, y), (0.0, -2.0 * y), (0.0, 2.0 * y), (2.0 * x, 0.0), (-2.0 * x, 0.0)];
                let r = ways.map(|(x, y)| Rect::from_center_size(*p + vec2(x, y), size)).into_iter().find(free).unwrap_or(Rect::from_center_size(*p + vec2(0.0, -y), size));
                // (The anchor's line begins beside the south side's letter, which stands on the same point.)
                let from = if *m == Mark::Anchor { *p + (r.center() - *p).normalized() * 9.0 } else { *p };
                painter.line_segment([from, r.center()], Stroke::new(1.0_f32, c));
                match m {
                    Mark::Anchor => {}
                    Mark::Light => {
                        painter.circle(*p, 4.0, c, Stroke::new(1.5_f32, edge));
                        painter.circle_stroke(*p, 8.0, Stroke::new(1.5_f32, c));
                    }
                    _ => {
                        painter.circle(*p, 4.5, c, Stroke::new(1.5_f32, edge));
                    }
                }
                r
            };
            taken.push(tag);
            painter.rect(tag, 3.0, Color32::from_rgb(24, 26, 32), Stroke::new(1.5_f32, c), egui::StrokeKind::Inside);
            painter.galley(tag.center() - text.size() / 2.0, text, c);
            self.places.push((*m, *p, tag));
        }
    }

    /// The same as numbers.
    fn rows(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, state: usize) -> bool {
        let Some(def) = ws.project.db.prop(id).cloned() else { return false };
        let s = shown(ws, &def, state);
        let mut done: Option<Result<String, String>> = None;
        // (Typing on in one field, or dragging over it, is one step.)
        let number = |ui: &mut egui::Ui, name: &str, prefix: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, speed: f32, unit: &str| {
            let r = ui.add(egui::DragValue::new(v).range(range).clamp_existing_to_range(false).speed(speed).max_decimals(2).prefix(prefix).suffix(unit));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
            if r.changed() {
                crate::shell::hold_step(ui.ctx(), ("prop number", id, name));
            }
            r.changed()
        };
        ui.set_max_width(BESIDE - 20.0);
        ui.strong("Hitbox").on_hover_text("What is in the way of someone walking, and what E and a click reach. The model stands on its middle, so it grows on both sides at once. Shift while dragging: pixel by pixel");
        let [mut w, mut d] = def.hitbox;
        ui.horizontal_wrapped(|ui| {
            if number(ui, "Hitbox width", "wide ", &mut w, 2.0..=1024.0, 1.0, " px") | number(ui, "Hitbox depth", "deep ", &mut d, 2.0..=1024.0, 1.0, " px") {
                done = Some(ws.prop_hitbox(id, w, d));
            }
            ui.weak(format!("{} x {} tiles", tiles(def.hitbox[0], s.ts), tiles(def.hitbox[1], s.ts)));
        });
        ui.weak(if def.state_look(state).1 { "In the way in this state (red)" } else { "Walked through in this state (green)" });
        ui.add_space(4.0);
        for (work, title, spot, help) in [
            (false, "Use spot", def.use_spot.as_ref().map(|u| (u.offset, u.facing)), "Where the feet of someone sitting, lying or standing at it are, from its anchor to the east and to the south, and the way they look"),
            (true, "Work spot", def.work_spot.as_ref().map(|u| (u.offset, u.facing)), "Where a character stands who works at it (an activity's At), from its anchor to the east and to the south, and the way they face"),
        ] {
            let Some(([mut x, mut y], looks)) = spot else {
                if !work && propmarks::used_from_beside(&def) {
                    ui.strong(title);
                    ui.weak("Not a field of this prop: the hero uses it from any free tile beside it, facing it (the four faint rings).");
                    ui.add_space(4.0);
                }
                continue;
            };
            ui.strong(title).on_hover_text(help);
            ui.horizontal_wrapped(|ui| {
                let c = number(ui, &format!("{title} east"), "east ", &mut x, -512.0..=512.0, 0.5, " px") | number(ui, &format!("{title} south"), "south ", &mut y, -512.0..=512.0, 0.5, " px");
                let mut now = looks;
                let r = egui::ComboBox::from_id_salt(("spot looks", id, work)).width(64.0).selected_text(format!("{looks:?}")).show_ui(ui, |ui| {
                    for f in FACINGS {
                        ui.selectable_value(&mut now, f, format!("{f:?}"));
                    }
                });
                r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{title} looks")));
                r.response.on_hover_text("The way they look");
                if c || now != looks {
                    done = Some(ws.prop_spot(id, work, [x, y], Some(now)));
                }
            });
            ui.add_space(4.0);
        }
        if let Some(l) = def.state_light(state) {
            ui.strong("Light").on_hover_text("Where it shines from in this state, from the anchor: to the east, and to the south; below 0 it is as many pixels up over the front edge. How far it reaches, in tiles");
            let [mut x, mut y] = l.offset_or(s.lift);
            let place = if y < 0.0 { format!("{} px up over the front edge", tidy(-y)) } else { "Low on the ground before it".to_string() };
            let mut reach = l.radius;
            ui.horizontal_wrapped(|ui| {
                if number(ui, "Light east", "east ", &mut x, -512.0..=512.0, 0.5, " px") | number(ui, "Light south", "south ", &mut y, -512.0..=512.0, 0.5, " px") {
                    done = Some(ws.prop_light(id, state, Some([x, y]), None));
                }
                if number(ui, "Light reach in tiles", "reach ", &mut reach, 0.25..=30.0, 0.05, " tiles") {
                    done = Some(ws.prop_light(id, state, l.offset, Some(reach)));
                }
            });
            ui.weak(if l.offset.is_some() { place } else { format!("{place}: where the engine puts it until you move it") });
            ui.add_space(4.0);
        }
        if let Some(mut tall) = s.tall {
            ui.strong("Model").on_hover_text("How tall its 3D model is shown. The height is the model's: every prop and character showing it changes with it");
            ui.horizontal_wrapped(|ui| {
                if number(ui, "Model height in pixels", "tall ", &mut tall, 4.0..=1024.0, 0.5, " px") {
                    done = Some(ws.model_height(&def.model_at(state), tall).map(|_| String::new()));
                }
                ui.weak(def.model_at(state).to_string());
            });
            ui.add_space(4.0);
        }
        ui.strong("Anchor").on_hover_text("The prop's place: what is put on a spot of the map. The numbers above count from it");
        ui.weak(format!("{}. It follows from the hitbox; where a copy stands and how it is turned is set on the map.", propmarks::anchor_said(&def)));
        match done {
            Some(Err(e)) => {
                ws.set_status(e);
                false
            }
            done => done.is_some(),
        }
    }

    /// `view …` of the script ([`HELP`]), `args` from the word after it; what was done said.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, state: usize, args: &[String]) -> Result<String, String> {
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        let n = |k: usize| arg(k).parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| HELP.to_string());
        let looks = |k: usize| if arg(k).is_empty() { Ok(None) } else { facing_named(arg(k)).map(Some).ok_or_else(|| HELP.to_string()) };
        match arg(0) {
            "turn" => {
                (self.orbit.yaw, self.orbit.elevation) = (n(1)?, n(2)?.clamp(-90.0, 90.0));
                Ok(format!("Seen from {} degrees round, {} up", self.orbit.yaw, self.orbit.elevation))
            }
            "zoom" => {
                self.orbit.zoom = n(1)?.clamp(ZOOM.0, ZOOM.1);
                Ok(format!("{} times as large", self.orbit.zoom))
            }
            "hitbox" => ws.prop_hitbox(id, n(1)?, n(2)?),
            w @ ("usespot" | "workspot") => ws.prop_spot(id, w == "workspot", [n(1)?, n(2)?], looks(3)?),
            "light" if arg(1) == "usual" => ws.prop_light(id, state, None, None),
            "light" => {
                let reach = if arg(3).is_empty() { None } else { Some(n(3)?) };
                ws.prop_light(id, state, Some([n(1)?, n(2)?]), reach)
            }
            "anchor" => ws.prop_anchor(id, [n(1)?, n(2)?]),
            "height" => {
                let model = ws.project.db.prop(id).map(|d| d.model_at(state).to_string()).unwrap_or_default();
                let tall = n(1)?;
                ws.model_height(&model, tall).map(|_| format!("The model {model} is shown {tall} pixels tall"))
            }
            "drag" => {
                let m = Mark::named(arg(1)).ok_or(HELP)?;
                let by = [n(2)?, if arg(3).is_empty() { 0.0 } else { n(3)? }];
                let def = ws.project.db.prop(id).ok_or("no such prop")?;
                let s = shown(ws, def, state);
                if m == Mark::Height {
                    let (model, tall) = (def.model_at(state).to_string(), s.tall.ok_or("it has no model in this state")? + by[0]);
                    return ws.model_height(&model, tall).map(|_| format!("The model {model} is shown {tall} pixels tall"));
                }
                if m == Mark::Anchor {
                    return Err(propmarks::anchor_said(def));
                }
                let new = propmarks::moved(def, &s, m, by, true).ok_or_else(|| format!("{}: it has none in this state", m.name()))?;
                ws.put_prop(id, new);
                Ok(ws.project.db.prop(id).map(|d| said(ws, d, state, m)).unwrap_or_default())
            }
            _ => Err(HELP.to_string()),
        }
    }

    /// ` yaw=N tilt=N zoom=N anchor=0,N [uselooks=…] [workspot=X,Y worklooks=…] MARK@X,Y… [dragged=MARK]`: the view, and where its marks are in the window.
    pub fn status(&self, def: &PropDef) -> String {
        let mut out = format!(" yaw={:.0} tilt={:.0} zoom={:.2} anchor=0,{}", self.orbit.yaw, self.orbit.elevation, self.orbit.zoom, def.hitbox[1] / 2.0);
        if let Some(u) = &def.use_spot {
            out += &format!(" uselooks={}", format!("{:?}", u.facing).to_lowercase());
        }
        if let Some(u) = &def.work_spot {
            out += &format!(" workspot={},{} worklooks={}", u.offset[0], u.offset[1], format!("{:?}", u.facing).to_lowercase());
        }
        for (m, _, tag) in &self.places {
            let p = tag.center();
            out += &format!(" {}@{:.0},{:.0}", m.word(), p.x, p.y);
        }
        if let Some(h) = &self.held {
            out += &format!(" dragged={}", h.mark.word());
        }
        out
    }

    /// Draws the ground, the model on it and its light into the view's own picture.
    fn draw(&mut self, ui: &egui::Ui, ws: &Workspace, rs: Option<&RenderState>, (def, s, dark): (&PropDef, &Shown, bool), pose: Option<&ClipPose>, rect: Rect) {
        let Some(rs) = rs.filter(|_| ws.gpu != editor_core::Gpu::No) else { return };
        use gfx::prelude::*;
        let ppp = ui.ctx().pixels_per_point();
        let size = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        let (wide, high) = (size.0 as f32, size.1 as f32);
        let mut screen = self.screen.take().unwrap_or_else(|| gfx::Screen::new(size.0, size.1, 1.0));
        screen.resize(size.0, size.1, 1.0);
        let m = self.orbit.matrix(self.sphere.0, self.sphere.1, vec2(wide, high));
        let at = |p: Vec3| {
            let q = m.project_point3(p);
            vec2((q.x + 1.0) / 2.0 * wide, (1.0 - q.y) / 2.0 * high)
        };
        let corner = |p: Vec2, c: Color| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c);
        let quad = |ps: [Vec3; 4], c: Color| gfx::models::draw_geometry(&ps.map(|p| corner(at(p), c)), &[0, 1, 2, 0, 2, 3], None);
        // (A disc bright in its middle and nothing at its rim.)
        let disc = |middle: Vec2, rim: &[Vec2], c: Color| {
            let mut v = vec![corner(middle, c)];
            v.extend(rim.iter().map(|p| corner(*p, Color { a: 0.0, ..c })));
            let n = rim.len() as u16;
            let faces: Vec<u16> = (0..n).flat_map(|k| [0, k + 1, (k + 1) % n + 1]).collect();
            gfx::models::draw_geometry(&v, &faces, None);
        };
        let round = |r: f32| (0..64).map(move |k| k as f32 / 64.0 * std::f32::consts::TAU).map(move |a| vec2(a.cos(), a.sin()) * r);
        let light = def.state_light(s.state).zip(propmarks::light_circle(def, s)).zip(propmarks::place(def, s, Mark::Light));
        let glow = |l: &rustpg_engine::defs::LightSpec, a: f32| Color::new(l.color[0] as f32 / 255.0, l.color[1] as f32 / 255.0, l.color[2] as f32 / 255.0, a * l.intensity.clamp(0.2, 1.0));
        let below = self.orbit.elevation < 0.0;
        let feet = def.hitbox[1] / 2.0;
        let shade = if dark { 0.4 } else { 1.0 };
        let ground = || {
            // (Seen from underneath it lies before the model: see-through.)
            let a = if below { 0.35 } else { 1.0 };
            let n = ((self.sphere.1 * 2.5 / s.ts).ceil() as i32).clamp(3, 16);
            for y in -n..=n {
                for x in -n..=n {
                    let grey = if (x, y) == (0, 0) { 82.0 } else if (x + y) % 2 == 0 { 60.0 } else { 50.0 } * shade / 255.0;
                    let (x0, z1) = ((x as f32 - 0.5) * s.ts, feet + y as f32 * s.ts);
                    quad([vec3(x0, 0.0, z1 - s.ts), vec3(x0 + s.ts, 0.0, z1 - s.ts), vec3(x0 + s.ts, 0.0, z1), vec3(x0, 0.0, z1)], Color::new(grey, grey * 1.1, grey, a));
                }
            }
            if let Some(((l, middle), _)) = light {
                let rim: Vec<Vec2> = round(l.radius * s.ts).map(|p| at(middle + vec3(p.x, 0.0, p.y))).collect();
                disc(at(middle), &rim, glow(l, if dark { 0.7 } else { 0.4 }));
            }
            let [w, d] = def.hitbox.map(|v| v / 2.0);
            let c = hitbox_color(def.state_look(s.state).1);
            quad([vec3(-w, 0.0, -d), vec3(w, 0.0, -d), vec3(w, 0.0, d), vec3(-w, 0.0, d)], Color::from_rgba(c.r(), c.g(), c.b(), 70));
        };
        // (One pixel of the world to the picture's right, for the glow round the light itself.)
        let (sin, cos) = self.orbit.yaw.to_radians().sin_cos();
        let pixel = (at(vec3(cos, 0.0, sin)) - at(Vec3::ZERO)).length();
        let models = &ws.assets.models;
        gfx::with_screen(&mut screen, &mut self.input, || {
            clear_background(Color::from_rgba(32, 34, 40, 255));
            if !below {
                ground();
            }
            if let Some(picture) = pose.and_then(|p| models.clip_picture(p, &self.orbit, size.0, size.1)) {
                gl_use_material(&models.premultiplied_material());
                draw_texture_ex(&picture, 0.0, 0.0, Color::new(shade, shade, shade, 1.0), DrawTextureParams { dest_size: Some(vec2(wide, high)), ..Default::default() });
                gl_use_default_material();
            }
            if below {
                ground();
            }
            if let Some(((l, _), from)) = light {
                let (middle, far) = (at(from), (l.radius * s.ts * 0.3).clamp(10.0, 60.0) * pixel);
                let rim: Vec<Vec2> = round(far).map(|p| middle + p).collect();
                disc(middle, &rim, glow(l, if dark { 0.75 } else { 0.5 }));
            }
        });
        let view = screen.texture().view();
        match &mut self.texture {
            Some((_, was)) if *was == size => {}
            Some((texture, was)) => {
                rs.renderer.write().update_egui_texture_from_wgpu_texture(&rs.device, view, eframe::wgpu::FilterMode::Linear, texture.id);
                *was = size;
            }
            None => self.texture = Some((crate::thumbs::Registered::new(rs, view, eframe::wgpu::FilterMode::Linear), size)),
        }
        self.screen = Some(screen);
    }
}
