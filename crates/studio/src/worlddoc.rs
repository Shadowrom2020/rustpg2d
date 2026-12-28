//! A world map's document: its picture on a canvas (the wheel zooms, a drag on the picture
//! moves it), the places and the routes drawn on it, an Outliner of both and the selected one's
//! form beside it. Places are added by clicking the picture and dragged about; routes are drawn
//! from a place through points to another place, their points dragged, added (a double click on
//! the selected route) and taken away (the right button). Every change is a command of
//! `editor_core::worldedit` (`world.*`), one step of the history: a drag is one when it is let go.
//! Routes lying over one another are told apart by clicking the same spot again (the next one is
//! picked) or in the Outliner.

use eframe::egui;
use editor_core::schema;
use editor_core::filestamp::FileStamp;
use editor_core::Workspace;
use egui::{pos2, Pos2};
use rustpg_engine::refactor::RefKind;
use rustpg_engine::worldmaps::{Point, WorldMapDef};

use crate::thumbs::Thumbs;
use crate::worldview::{distance_to, Canvas};

/// What a click on the picture does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Pick, drag places and points; a double click on the selected route adds a point.
    #[default]
    Select,
    /// A click adds a place there.
    Place,
    /// A click on a place starts a route, clicks beside places add its points, a click on
    /// another place ends it.
    Route,
}

impl Tool {
    pub fn word(self) -> &'static str {
        match self {
            Tool::Select => "select",
            Tool::Place => "place",
            Tool::Route => "route",
        }
    }

    pub fn named(word: &str) -> Option<Tool> {
        [Tool::Select, Tool::Place, Tool::Route].into_iter().find(|t| t.word() == word)
    }
}

/// What is selected: a place, a route, or a point of a route (counted from 0).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Sel {
    #[default]
    None,
    Place(String),
    Route(String),
    Point(String, usize),
}

impl Sel {
    /// `place:ID`, `route:ID`, `point:ROUTE:K` (K counted from 1), `-`.
    pub fn word(&self) -> String {
        match self {
            Sel::None => "-".into(),
            Sel::Place(p) => format!("place:{p}"),
            Sel::Route(r) => format!("route:{r}"),
            Sel::Point(r, k) => format!("point:{r}:{}", k + 1),
        }
    }

    fn parse(word: &str) -> Option<Sel> {
        let mut parts = word.split(':');
        match (parts.next()?, parts.next(), parts.next()) {
            ("-", None, None) => Some(Sel::None),
            ("place", Some(p), None) => Some(Sel::Place(p.into())),
            ("route", Some(r), None) => Some(Sel::Route(r.into())),
            ("point", Some(r), Some(k)) => Some(Sel::Point(r.into(), k.parse::<usize>().ok()?.checked_sub(1)?)),
            _ => None,
        }
    }

    /// The route whose points are shown (the selected route, or the selected point's).
    fn route(&self) -> Option<&str> {
        match self {
            Sel::Route(r) | Sel::Point(r, _) => Some(r),
            _ => None,
        }
    }
}

/// What a drag holds.
#[derive(Clone, Debug, PartialEq)]
enum Grab {
    Place(String),
    Point(String, usize),
    Pan,
}

/// What the document asks of the window.
pub enum Ask {
    OpenDef(RefKind, String),
    OpenMap(String),
    New(RefKind),
    /// The World view.
    World,
}

/// What the document borrows from the window.
pub struct Parts<'a> {
    pub ws: &'a mut Workspace,
    pub rs: Option<&'a eframe::egui_wgpu::RenderState>,
    pub lists: &'a [(RefKind, Vec<(String, String)>)],
    pub thumbs: &'a mut Thumbs,
    pub show_all: bool,
    pub asks: Vec<Ask>,
}

/// Screen points within which a click finds a place, a point, a route's line.
const PLACE_HIT: f32 = 10.0;
const POINT_HIT: f32 = 7.0;
const LINE_HIT: f32 = 7.0;

/// The longest side of the picture shown (egui's textures stop at 2048).
const PICTURE_SIDE: u32 = 2048;

#[derive(Default)]
pub struct WorldDoc {
    canvas: Canvas,
    fitted: bool,
    pub tool: Tool,
    pub sel: Sel,
    grab: Option<Grab>,
    /// Where the dragged place or point is now (picture coordinates).
    drag_at: Option<Pos2>,
    /// A route being drawn: the place it starts at and its points so far.
    drawing: Option<(String, Vec<Point>)>,
    /// The picture, and what it was made of (its file and when that was written).
    picture: Option<(String, FileStamp, egui::TextureHandle)>,
    /// The last click on the picture's lines: where (picture coordinates), to pick the next
    /// of the routes there when the same spot is clicked again.
    last_click: Option<Pos2>,
    /// A form's value that couldn't be taken yet: the thing (`place:ID`), the value, why.
    pending: Option<(String, serde_json::Value, String)>,
    /// Where the canvas was drawn last.
    rect: Option<egui::Rect>,
    /// The pointer over the picture (picture coordinates): the route being drawn follows it.
    hover: Option<Pos2>,
}

/// The colour of a route of `terrain` (its line on the picture).
fn terrain_color(terrain: &str) -> egui::Color32 {
    match terrain {
        "road" | "" => egui::Color32::from_rgb(150, 95, 40),
        "river" => egui::Color32::from_rgb(40, 110, 200),
        "sea" => egui::Color32::from_rgb(25, 60, 150),
        "forest" => egui::Color32::from_rgb(40, 120, 50),
        _ => egui::Color32::from_rgb(110, 80, 120),
    }
}

/// A change done: what it did said in the status line (true), or why not in a toast.
fn say(ws: &mut Workspace, change: impl FnOnce(&mut Workspace) -> Result<String, String>) -> bool {
    match change(ws) {
        Ok(said) => {
            ws.set_status(said);
            true
        }
        Err(e) => {
            crate::toasts::refuse(e);
            false
        }
    }
}

/// Text on the picture: dark ink on a pale band, readable on any picture.
fn label(painter: &egui::Painter, at: Pos2, anchor: egui::Align2, text: &str, size: f32, strong: bool) {
    let ink = egui::Color32::from_rgb(35, 26, 18);
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), ink);
    let rect = anchor.anchor_size(at, galley.size());
    painter.rect_filled(rect.expand(2.0), 3.0, egui::Color32::from_rgba_unmultiplied(255, 250, 235, if strong { 225 } else { 170 }));
    painter.galley(rect.min, galley, ink);
}

impl WorldDoc {
    /// `worldmap=ID tool=select sel=place:harbour places=6 routes=7 drawing=- zoom=0.83 shown=yes`.
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        let Ok(w) = ws.world_def(id) else { return format!("worldmap={id} gone") };
        let drawing = self.drawing.as_ref().map_or("-".to_string(), |(from, points)| format!("from:{from}+{}", points.len()));
        let pending = self.pending.as_ref().map_or(String::new(), |(thing, _, why)| format!(" pending={thing}:{why}"));
        format!(
            "worldmap={id} tool={} sel={} places={} routes={} drawing={drawing} zoom={:.2} shown={}{pending}",
            self.tool.word(),
            self.sel.word(),
            w.places.len(),
            w.routes.len(),
            self.canvas.zoom,
            if self.shown() { "yes" } else { "no" }
        )
    }

    /// Whether the picture has been drawn in the window (only then has a point a place there).
    pub fn shown(&self) -> bool {
        self.rect.is_some_and(|r| r.width() > 0.0 && r.height() > 0.0)
    }

    /// Where picture point `x`, `y` is drawn in the window: where the script's `worldclick` clicks.
    pub fn window_pos(&self, x: f32, y: f32) -> Pos2 {
        match self.rect {
            Some(rect) => self.canvas.to_screen(rect, pos2(x, y)),
            None => pos2(f32::NAN, f32::NAN),
        }
    }

    /// The script's words (`worldmap …`): `tool select|place|route`, `select place:ID|route:ID|point:ROUTE:K|-`,
    /// `fit`, `zoom Z`, `delete`, `cancel`; returns the status line, or `failed: …`.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) -> String {
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        let done: Result<(), String> = match arg(0) {
            "" | "status" => Ok(()),
            "tool" => Tool::named(arg(1)).map(|t| self.set_tool(t)).ok_or_else(|| format!("no tool \"{}\" (select, place, route)", arg(1))),
            "select" => match Sel::parse(arg(1)) {
                Some(s) if self.exists(ws, id, &s) => {
                    self.sel = s;
                    Ok(())
                }
                _ => Err(format!("{}: place:ID, route:ID, point:ROUTE:K (from 1) or -, of what the world map has", arg(1))),
            },
            "fit" => {
                self.fitted = false;
                Ok(())
            }
            "zoom" => arg(1).parse::<f32>().map(|z| self.canvas.zoom = z.clamp(0.1, 8.0)).map_err(|_| "zoom Z (a number)".to_string()),
            "delete" => self.delete(ws, id).map(|said| ws.set_status(said)),
            "cancel" => {
                self.escape();
                Ok(())
            }
            other => Err(format!("worldmap {other}: tool select|place|route, select place:ID|route:ID|point:ROUTE:K|-, fit, zoom Z, delete, cancel")),
        };
        match done {
            Ok(()) => self.status(ws, id),
            Err(e) => format!("failed: {e}"),
        }
    }

    fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        if tool != Tool::Route {
            self.drawing = None;
        }
    }

    /// Esc: a route being drawn is given up, else the selection.
    fn escape(&mut self) {
        if self.drawing.take().is_none() {
            self.sel = Sel::None;
        }
    }

    fn exists(&self, ws: &Workspace, id: &str, s: &Sel) -> bool {
        let Ok(w) = ws.world_def(id) else { return false };
        match s {
            Sel::None => true,
            Sel::Place(p) => w.place(p).is_some(),
            Sel::Route(r) => w.route(r).is_some(),
            Sel::Point(r, k) => w.route(r).is_some_and(|r| *k < r.points.len()),
        }
    }

    /// The selected thing taken away (a place with its routes).
    fn delete(&mut self, ws: &mut Workspace, id: &str) -> Result<String, String> {
        let said = match &self.sel {
            Sel::None => return Err("nothing is selected".into()),
            Sel::Place(p) => ws.world_place_remove(id, p)?,
            Sel::Route(r) => ws.world_route_remove(id, r)?,
            Sel::Point(r, k) => {
                let said = ws.world_point_remove(id, r, *k)?;
                self.sel = Sel::Route(r.clone());
                return Ok(said);
            }
        };
        self.sel = Sel::None;
        Ok(said)
    }

    /// The picture as a texture, loaded again when its file changes.
    fn picture(&mut self, ctx: &egui::Context, ws: &Workspace, w: &WorldMapDef) -> Option<egui::TextureHandle> {
        if w.picture.is_empty() {
            self.picture = None;
            return None;
        }
        let path = ws.project.root.join(&w.picture);
        if let Some((_, _, t)) = self.picture.as_mut().and_then(|x| (x.0 == w.picture && x.1.still_kept(&path)).then_some(x)) {
            return Some(t.clone());
        }
        let stamp = FileStamp::of(&path);
        let img = std::fs::read(&path).ok().and_then(|bytes| rustpg_engine::imageio::Rgba::decode(&bytes).ok());
        self.picture = img.map(|img| {
            let k = (PICTURE_SIDE as f32 / img.w.max(img.h).max(1) as f32).min(1.0);
            let img = if k < 1.0 { img.resized(((img.w as f32 * k).round() as u32).max(1), ((img.h as f32 * k).round() as u32).max(1)) } else { img };
            let image = egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.px);
            (w.picture.clone(), stamp, ctx.load_texture(format!("world map picture {}", w.id), image, egui::TextureOptions::LINEAR))
        });
        self.picture.as_ref().map(|(_, _, t)| t.clone())
    }

    /// The canvas with its toolbar, filling the space left.
    pub fn show(&mut self, ui: &mut egui::Ui, p: &mut Parts, id: &str) {
        let Ok(w) = p.ws.world_def(id).cloned() else {
            ui.weak(format!("The world map \"{id}\" is gone (renamed or deleted)."));
            return;
        };
        // Selections of what is gone are let go.
        if !self.exists(p.ws, id, &self.sel) {
            self.sel = Sel::None;
        }
        if self.drawing.as_ref().is_some_and(|(from, _)| w.place(from).is_none()) {
            self.drawing = None;
        }
        ui.horizontal(|ui| {
            for (tool, text, help) in [
                (Tool::Select, "Select", "Click a place or a route to see its form; drag places and the selected route's points; a double click on the selected route adds a point there, the right button takes a point away. Clicking the same spot again picks the next route lying there."),
                (Tool::Place, "Add place", "Click the picture: a new place there."),
                (Tool::Route, "Draw route", "Click the place it starts at, then the picture for each point it passes, then the place it ends at. The right button takes the last point back; Esc gives it up."),
            ] {
                if ui.selectable_label(self.tool == tool, text).on_hover_text(help).clicked() {
                    self.set_tool(tool);
                }
            }
            ui.separator();
            if ui.button("Fit").on_hover_text("The whole picture in view").clicked() {
                self.fitted = false;
            }
            if ui.add_enabled(self.sel != Sel::None, egui::Button::new("Delete")).on_hover_text("Takes the selected place (with its routes), route or point away (Del)").clicked() {
                match self.delete(p.ws, id) {
                    Ok(said) => p.ws.set_status(said),
                    Err(e) => crate::toasts::refuse(e),
                }
            }
            if ui.button("In the World view").on_hover_text("Every map and the ways between them, with this world map's places and the maps they lead to").clicked() {
                p.asks.push(Ask::World);
            }
            ui.separator();
            let hint = match (&self.tool, &self.drawing) {
                (Tool::Select, _) => "Click to select, drag to move; the wheel zooms, a drag on the picture moves it.".to_string(),
                (Tool::Place, _) => "Click the picture where the place lies.".to_string(),
                (Tool::Route, None) => "Click the place the route starts at.".to_string(),
                (Tool::Route, Some((from, points))) => format!("From {from} through {}: click for a point, click a place to end it (right button: back, Esc: give up).", editor_core::words::count_of(points.len(), "point")),
            };
            ui.add(egui::Label::new(egui::RichText::new(hint).weak()).truncate());
        });
        let (rect, back) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        back.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "World map picture"));
        self.rect = Some(rect);
        let size = egui::vec2(w.width.max(1.0), w.height.max(1.0));
        if !self.fitted && rect.width() > 10.0 {
            self.canvas.fit(rect, size, 24.0);
            self.fitted = true;
        }
        self.canvas.input(ui, rect, &back, false, (0.1, 8.0));
        self.input(ui, p, &w, rect, &back);
        let Ok(w) = p.ws.world_def(id).cloned() else { return };
        self.picture(ui.ctx(), p.ws, &w);
        self.draw(ui, p.ws, &w, rect);
    }

    /// What is under screen point `s`: a place, a point of the shown route, else the routes whose
    /// lines pass near, the nearest first.
    fn hit(&self, w: &WorldMapDef, rect: egui::Rect, s: Pos2) -> (Option<String>, Option<(String, usize)>, Vec<String>) {
        let at = |x: f32, y: f32| self.canvas.to_screen(rect, pos2(x, y));
        let place = w.places.iter().map(|p| (at(p.x, p.y).distance(s), p)).filter(|(d, _)| *d <= PLACE_HIT).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p)| p.id.clone());
        let point = self.sel.route().and_then(|r| w.route(r)).and_then(|r| {
            r.points.iter().enumerate().map(|(k, q)| (at(q.x, q.y).distance(s), k)).filter(|(d, _)| *d <= POINT_HIT).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, k)| (r.id.clone(), k))
        });
        let mut lines: Vec<(f32, String)> = w
            .routes
            .iter()
            .filter_map(|r| {
                let line: Vec<Pos2> = editor_core::worldedit::line_of(w, r).iter().map(|q| at(q.x, q.y)).collect();
                let d = line.windows(2).map(|ab| distance_to(s, ab[0], ab[1])).fold(f32::INFINITY, f32::min);
                (d <= LINE_HIT).then(|| (d, r.id.clone()))
            })
            .collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        (place, point, lines.into_iter().map(|(_, r)| r).collect())
    }

    /// The pointer and the keys on the picture.
    fn input(&mut self, ui: &egui::Ui, p: &mut Parts, w: &WorldMapDef, rect: egui::Rect, back: &egui::Response) {
        let world = w.id.as_str();
        let canvas = self.canvas;
        let to_picture = move |s: Pos2| canvas.to_canvas(rect, s);
        let clamp = |q: Pos2| pos2(q.x.clamp(0.0, w.width).round(), q.y.clamp(0.0, w.height).round());
        self.hover = back.hover_pos().map(to_picture);
        // A drag: a place or a point of the selected route (Select), else the picture.
        if back.drag_started_by(egui::PointerButton::Primary) || back.drag_started_by(egui::PointerButton::Middle) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let (place, point, _) = self.hit(w, rect, origin);
            self.grab = match (self.tool, back.drag_started_by(egui::PointerButton::Middle), point, place) {
                (Tool::Select, false, Some((r, k)), _) => {
                    self.sel = Sel::Point(r.clone(), k);
                    Some(Grab::Point(r, k))
                }
                (Tool::Select, false, None, Some(place)) => {
                    self.sel = Sel::Place(place.clone());
                    Some(Grab::Place(place))
                }
                _ => Some(Grab::Pan),
            };
            self.drag_at = None;
        }
        if back.dragged() {
            match &self.grab {
                Some(Grab::Pan) => self.canvas.pan += back.drag_delta(),
                Some(_) => self.drag_at = back.interact_pointer_pos().map(|s| clamp(to_picture(s))),
                None => {}
            }
        }
        if back.drag_stopped() {
            let to = self.drag_at.take();
            match (self.grab.take(), to) {
                (Some(Grab::Place(place)), Some(to)) => {
                    let _ = say(p.ws, |ws| ws.world_place_move(world, &place, to.x, to.y));
                }
                (Some(Grab::Point(r, k)), Some(to)) => {
                    let _ = say(p.ws, |ws| ws.world_point_move(world, &r, k, to.x, to.y));
                }
                _ => {}
            }
        }
        // A click.
        let at = back.interact_pointer_pos();
        if let (true, Some(s)) = (back.clicked(), at) {
            let q = clamp(to_picture(s));
            let (place, point, lines) = self.hit(w, rect, s);
            match self.tool {
                Tool::Place => {
                    let id = editor_core::worldedit::new_place_id(w, "New place");
                    if say(p.ws, |ws| ws.world_place_add(world, q.x, q.y, "")) {
                        self.sel = Sel::Place(id);
                    }
                }
                Tool::Route => match (self.drawing.take(), place) {
                    (None, Some(from)) => self.drawing = Some((from, Vec::new())),
                    (None, None) => crate::toasts::refuse("A route starts at a place: click one"),
                    (Some((from, points)), Some(to)) if to != from => {
                        let id = editor_core::worldedit::new_route_id(w, &from, &to);
                        if say(p.ws, |ws| ws.world_route_add(world, &from, &to, &points)) {
                            self.sel = Sel::Route(id);
                        } else {
                            self.drawing = Some((from, points));
                        }
                    }
                    (Some((from, mut points)), _) => {
                        points.push(Point { x: q.x, y: q.y });
                        self.drawing = Some((from, points));
                    }
                },
                Tool::Select => {
                    // (The same spot clicked again: the next of the routes lying there.)
                    let again = self.last_click.is_some_and(|l| canvas.to_screen(rect, l).distance(s) <= 4.0);
                    self.sel = match (point, place) {
                        (Some((r, k)), _) => Sel::Point(r, k),
                        (None, Some(place)) => Sel::Place(place),
                        _ if lines.is_empty() => Sel::None,
                        _ => {
                            let now = lines.iter().position(|r| self.sel.route() == Some(r.as_str()));
                            let k = match now {
                                Some(k) if again => (k + 1) % lines.len(),
                                _ => 0,
                            };
                            if lines.len() > 1 {
                                p.ws.set_status(format!("The route {} ({} of {} lying here: click again for the next)", lines[k], k + 1, lines.len()));
                            }
                            Sel::Route(lines[k].clone())
                        }
                    };
                    self.last_click = Some(to_picture(s));
                }
            }
        }
        // A double click: on a place, its map; on the selected route's line, a point there.
        if let (true, Some(s), Tool::Select) = (back.double_clicked(), at, self.tool) {
            let (place, point, lines) = self.hit(w, rect, s);
            match (place, point) {
                (Some(place), _) => {
                    if let Some(map) = w.place(&place).map(|pl| pl.map.clone()).filter(|m| !m.is_empty()) {
                        p.asks.push(Ask::OpenMap(map));
                    }
                }
                (None, None) => {
                    if let Some(route) = self.sel.route().map(str::to_string).filter(|r| lines.contains(r)) {
                        let q = clamp(to_picture(s));
                        let slot = w.route(&route).map(|r| editor_core::worldedit::point_slot(w, r, Point { x: q.x, y: q.y })).unwrap_or(0);
                        if say(p.ws, |ws| ws.world_point_add(world, &route, q.x, q.y, Some(slot))) {
                            self.sel = Sel::Point(route, slot);
                        }
                    }
                }
                _ => {}
            }
        }
        // The right button: a point back while drawing; the selected route's point under it away.
        if let (true, Some(s)) = (back.secondary_clicked(), at) {
            if let Some((from, mut points)) = self.drawing.take() {
                if points.pop().is_some() {
                    self.drawing = Some((from, points));
                }
            } else if let (_, Some((r, k)), _) = self.hit(w, rect, s) {
                if say(p.ws, |ws| ws.world_point_remove(world, &r, k)) {
                    self.sel = Sel::Route(r);
                }
            }
        }
        // Keys, while the pointer is over the picture and nothing is typed into.
        if back.contains_pointer() && !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.escape();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Delete)) && self.sel != Sel::None {
                match self.delete(p.ws, world) {
                    Ok(said) => p.ws.set_status(said),
                    Err(e) => crate::toasts::refuse(e),
                }
            }
        }
    }

    /// The picture, the routes, the places, and what is being drawn or dragged.
    fn draw(&self, ui: &egui::Ui, ws: &Workspace, w: &WorldMapDef, rect: egui::Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
        let at = |x: f32, y: f32| self.canvas.to_screen(rect, pos2(x, y));
        let picture = egui::Rect::from_min_max(at(0.0, 0.0), at(w.width, w.height));
        match &self.picture {
            Some((_, _, tex)) => {
                painter.image(tex.id(), picture, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            None => {
                painter.rect_filled(picture, 2.0, egui::Color32::from_rgb(232, 218, 184));
                let why = if w.picture.is_empty() { "No picture yet: choose one in the world map's form (click beside the picture)".to_string() } else { format!("The picture {} can't be read", w.picture) };
                label(&painter, picture.center(), egui::Align2::CENTER_CENTER, &why, 14.0, false);
            }
        }
        painter.rect_stroke(picture, 2.0, egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), egui::StrokeKind::Outside);
        // Where the dragged thing is now.
        let place_at = |id: &str| -> Option<Pos2> {
            if let (Some(Grab::Place(g)), Some(d)) = (&self.grab, self.drag_at) {
                if g == id {
                    return Some(d);
                }
            }
            w.place(id).map(|p| pos2(p.x, p.y))
        };
        let shown_route = self.sel.route();
        // The routes: the selected one over the others, with its points.
        let mut order: Vec<&rustpg_engine::worldmaps::Route> = w.routes.iter().collect();
        order.sort_by_key(|r| Some(r.id.as_str()) == shown_route);
        for r in order {
            let selected = Some(r.id.as_str()) == shown_route;
            let mut line: Vec<Pos2> = Vec::new();
            line.extend(place_at(&r.from));
            for (k, q) in r.points.iter().enumerate() {
                let q = match (&self.grab, self.drag_at) {
                    (Some(Grab::Point(g, gk)), Some(d)) if *g == r.id && *gk == k => d,
                    _ => pos2(q.x, q.y),
                };
                line.push(q);
            }
            line.extend(place_at(&r.to));
            let line: Vec<Pos2> = line.into_iter().map(|q| at(q.x, q.y)).collect();
            let color = terrain_color(&r.terrain);
            if selected {
                painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(8.0, ui.visuals().selection.bg_fill.gamma_multiply(0.8))));
            }
            painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(4.5, egui::Color32::from_rgba_unmultiplied(255, 250, 235, 150))));
            if r.vehicles.iter().any(|v| v == "sea" || v == "river") {
                painter.add(egui::Shape::dashed_line(&line, egui::Stroke::new(2.5, color), 8.0, 5.0));
            } else {
                painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(2.5, color)));
            }
            // Its id at its middle stretch: routes beside one another are told apart.
            if line.len() >= 2 {
                let k = (line.len() - 1) / 2;
                let mid = line[k] + (line[k + 1] - line[k]) / 2.0;
                label(&painter, mid + egui::vec2(0.0, -6.0), egui::Align2::CENTER_BOTTOM, &r.id, 10.5, selected);
            }
            if selected {
                for (k, q) in line.iter().skip(usize::from(w.place(&r.from).is_some())).take(r.points.len()).enumerate() {
                    let picked = self.sel == Sel::Point(r.id.clone(), k);
                    let s = egui::Rect::from_center_size(*q, egui::vec2(9.0, 9.0));
                    painter.rect_filled(s, 1.0, if picked { ui.visuals().selection.bg_fill } else { egui::Color32::WHITE });
                    painter.rect_stroke(s, 1.0, egui::Stroke::new(1.5, color), egui::StrokeKind::Middle);
                    painter.text(*q + egui::vec2(7.0, -7.0), egui::Align2::LEFT_BOTTOM, format!("{}", k + 1), egui::FontId::proportional(10.0), egui::Color32::from_rgb(35, 26, 18));
                }
            }
        }
        // A route being drawn: from its place through its points to the pointer.
        if let Some((from, points)) = &self.drawing {
            let mut line: Vec<Pos2> = place_at(from).into_iter().chain(points.iter().map(|q| pos2(q.x, q.y))).collect();
            line.extend(self.hover);
            let line: Vec<Pos2> = line.into_iter().map(|q| at(q.x, q.y)).collect();
            painter.add(egui::Shape::dashed_line(&line, egui::Stroke::new(2.5, ui.visuals().selection.bg_fill), 6.0, 4.0));
            for q in line.iter().skip(1).take(points.len()) {
                painter.circle_filled(*q, 3.5, ui.visuals().selection.bg_fill);
            }
        }
        // The places: a dot (a ring while not known from the start), the name below.
        let problems = ws.problems.list.iter().filter(|p| matches!(&p.target, editor_core::search::Target::Def(RefKind::WorldMap, i) if i == &w.id)).map(|p| p.text.clone()).collect::<Vec<_>>();
        for pl in &w.places {
            let Some(q) = place_at(&pl.id) else { continue };
            let s = at(q.x, q.y);
            let selected = self.sel == Sel::Place(pl.id.clone());
            let worry = problems.iter().any(|m| m.contains(&format!("\"{}\"", pl.id)));
            if selected {
                painter.circle_filled(s, 11.0, ui.visuals().selection.bg_fill);
            }
            let ink = if worry { egui::Color32::from_rgb(200, 120, 0) } else { egui::Color32::from_rgb(150, 30, 30) };
            painter.circle_filled(s, 6.5, egui::Color32::from_rgb(255, 250, 235));
            if pl.known {
                painter.circle_filled(s, 5.0, ink);
            } else {
                painter.circle_stroke(s, 4.0, egui::Stroke::new(2.0, ink));
            }
            let name = if pl.name.is_empty() { pl.id.as_str() } else { pl.name.as_str() };
            label(&painter, s + egui::vec2(0.0, 9.0), egui::Align2::CENTER_TOP, name, 12.5, selected);
        }
    }

    /// Beside the canvas: the Outliner (places, routes) and the selected one's form. Returns
    /// true when nothing is selected: the world map's own form is shown below then.
    pub fn side(&mut self, ui: &mut egui::Ui, p: &mut Parts, id: &str) -> bool {
        let Ok(w) = p.ws.world_def(id).cloned() else { return true };
        egui::CollapsingHeader::new(format!("Places ({})", w.places.len())).id_salt(("world places", id)).default_open(true).show(ui, |ui| {
            for pl in &w.places {
                let name = if pl.name.is_empty() || pl.name == pl.id { pl.id.clone() } else { format!("{} ({})", pl.name, pl.id) };
                if ui.selectable_label(self.sel == Sel::Place(pl.id.clone()), name).clicked() {
                    self.sel = Sel::Place(pl.id.clone());
                }
            }
        });
        egui::CollapsingHeader::new(format!("Routes ({})", w.routes.len())).id_salt(("world routes", id)).default_open(true).show(ui, |ui| {
            for r in &w.routes {
                let text = format!("{}: {} to {}", r.id, r.from, r.to);
                if ui.selectable_label(self.sel.route() == Some(r.id.as_str()), text).clicked() {
                    self.sel = Sel::Route(r.id.clone());
                }
            }
        });
        ui.separator();
        let thing = match &self.sel {
            Sel::None => return true,
            Sel::Place(pl) => format!("place:{pl}"),
            Sel::Route(r) | Sel::Point(r, _) => format!("route:{r}"),
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button("The world map's own settings").on_hover_text("Its name, picture, terrains and their battle maps (Esc on the picture does the same)").clicked() {
                self.sel = Sel::None;
            }
        });
        // The selected point: where it is, and away with it.
        if let Sel::Point(r, k) = self.sel.clone() {
            if let Some(q) = w.route(&r).and_then(|route| route.points.get(k)) {
                ui.label(egui::RichText::new(format!("Point {} of the route {r}", k + 1)).heading());
                ui.label(format!("At {}, {} on the picture (drag it there, or the right button takes it away).", q.x, q.y));
                if ui.button("Remove the point").clicked() {
                    match p.ws.world_point_remove(id, &r, k) {
                        Ok(said) => {
                            p.ws.set_status(said);
                            self.sel = Sel::Route(r.clone());
                        }
                        Err(e) => crate::toasts::refuse(e),
                    }
                }
                ui.separator();
            }
        }
        let Some(saved) = p.ws.world_thing_value(id, &thing) else { return true };
        let place = thing.starts_with("place:");
        let own = thing.split_once(':').map(|(_, i)| i.to_string()).unwrap_or_default();
        let title = if place { saved.get("name").and_then(|n| n.as_str()).filter(|n| !n.is_empty()).unwrap_or(&own).to_string() } else { own.clone() };
        ui.horizontal(|ui| {
            ui.heading(title);
            ui.weak(format!("{} · {own}", if place { "Place" } else { "Route" }));
        });
        ui.horizontal_wrapped(|ui| {
            if place {
                if let Some(map) = saved.get("map").and_then(|m| m.as_str()).filter(|m| !m.is_empty()) {
                    if ui.button("Open its map").on_hover_text(format!("The map {map}, where the party arrives")).clicked() {
                        p.asks.push(Ask::OpenMap(map.to_string()));
                    }
                }
                if ui.button("Draw a route from here").on_hover_text("Then click the picture for its points and the place it ends at").clicked() {
                    self.tool = Tool::Route;
                    self.drawing = Some((own.clone(), Vec::new()));
                }
            }
            if ui.button(if place { "Delete the place" } else { "Delete the route" }).clicked() {
                if !place {
                    self.sel = Sel::Route(own.clone());
                }
                match self.delete(p.ws, id) {
                    Ok(said) => p.ws.set_status(said),
                    Err(e) => crate::toasts::refuse(e),
                }
            }
        });
        // Its id, which a rename changes everywhere it is named (a place's only while nothing
        // outside the world map names it).
        let users = if place { p.ws.world_place_users(id, &own) } else { Vec::new() };
        ui.horizontal(|ui| {
            let label = ui.label("Id");
            let key = egui::Id::unique(("world thing id", id, &thing));
            let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| own.clone());
            let r = ui.add_enabled(users.is_empty(), egui::TextEdit::singleline(&mut typed).desired_width(160.0)).labelled_by(label.id);
            if !users.is_empty() {
                r.on_disabled_hover_text(format!("Named by {}: change those first", users.join(", ")));
            } else if r.lost_focus() && typed != own && !typed.trim().is_empty() {
                let done = if place { p.ws.world_place_rename(id, &own, typed.trim()) } else { p.ws.world_route_rename(id, &own, typed.trim()) };
                match done {
                    Ok(said) => {
                        p.ws.set_status(said);
                        self.sel = if place { Sel::Place(typed.trim().to_string()) } else { Sel::Route(typed.trim().to_string()) };
                    }
                    Err(e) => crate::toasts::refuse(e),
                }
                ui.data_mut(|d| d.remove::<String>(key));
                return;
            }
            ui.data_mut(|d| d.insert_temp(key, typed));
        });
        // The form, from the field schema.
        let pointer = if place { "/places/0" } else { "/routes/0" };
        let Some(node) = schema::of_kind(RefKind::WorldMap).and_then(|n| n.at(pointer)) else { return false };
        let mut value = self.pending.as_ref().filter(|(t, _, _)| *t == thing).map_or_else(|| saved.clone(), |(_, v, _)| v.clone());
        let mut pics = p.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *p.thumbs, ws: &*p.ws, rs, lib: None });
        let pictures = pics.as_mut().map(|x| x as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: p.lists, maps: &p.ws.maps, show_all: p.show_all, compact: true, pictures, refs: Some(&p.ws.refs), asks: Vec::new(), said: Default::default() };
        let changed = crate::form::sections_ui(ui, &mut cx, node, &mut value, if place { schema::PLACE_SECTIONS } else { schema::ROUTE_SECTIONS });
        let said = cx.said.words().map(str::to_string);
        for ask in cx.asks {
            p.asks.push(match ask {
                crate::form::Ask::Open(RefKind::Map, map) => Ask::OpenMap(map),
                crate::form::Ask::Open(k, i) => Ask::OpenDef(k, i),
                crate::form::Ask::New(k) => Ask::New(k),
            });
        }
        if changed {
            match p.ws.world_thing_set(id, &thing, value.clone(), said.as_deref()) {
                Ok(_) => self.pending = None,
                Err(e) if e == "nothing changed" => self.pending = None,
                Err(e) => self.pending = Some((thing.clone(), value, e)),
            }
        }
        if let Some((_, _, why)) = self.pending.as_ref().filter(|(t, _, _)| *t == thing) {
            ui.colored_label(ui.visuals().error_fg_color, format!("Not taken yet: {why}"));
            if ui.button("Back to how it was").clicked() {
                self.pending = None;
            }
        }
        false
    }
}

/// The script's `worldmap …` on the world map's tab in front (`[worldmap] …`).
pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    shell.world_doc_word(args).unwrap_or_else(|| "failed: no world map's tab is in front (tab def:world_map:ID)".to_string())
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        doc: WorldDoc,
        thumbs: Thumbs,
        lists: Vec<(RefKind, Vec<(String, String)>)>,
        asks: Vec<String>,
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

    const WORLD: &str = "emberbrook_region";

    /// The document of the example's *Emberbrook Region*, on a scratch copy of the example
    /// (without a graphics adapter: the picture is a texture all the same).
    fn region(test: &str) -> Harness<'static, State> {
        let dir = std::env::temp_dir().join(format!("rustpg-worlddoc-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.refresh_refs();
        ws.history_frame(None);
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&ws.project.db, *k))).collect();
        let state = State { ws, doc: WorldDoc::default(), thumbs: Thumbs::default(), lists, asks: Vec::new(), dir };
        Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                s.ws.history_frame(None);
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &s.lists, thumbs: &mut s.thumbs, show_all: false, asks: Vec::new() };
                egui::Panel::right("side").default_size(380.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        s.doc.side(ui, &mut parts, WORLD);
                    });
                });
                s.doc.show(ui, &mut parts, WORLD);
                for ask in parts.asks {
                    s.asks.push(match ask {
                        Ask::OpenDef(k, id) => format!("open {} {id}", k.name()),
                        Ask::OpenMap(m) => format!("map {m}"),
                        Ask::New(k) => format!("new {}", k.name()),
                        Ask::World => "world".into(),
                    });
                }
            },
            state,
        )
    }

    fn world(h: &Harness<State>) -> WorldMapDef {
        h.state().ws.world_def(WORLD).unwrap().clone()
    }

    fn click(h: &mut Harness<State>, x: f32, y: f32, button: egui::PointerButton) {
        let at = h.state().doc.window_pos(x, y);
        h.hover_at(at);
        h.run();
        h.event(egui::Event::PointerButton { pos: at, button, pressed: true, modifiers: egui::Modifiers::NONE });
        h.event(egui::Event::PointerButton { pos: at, button, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
    }

    fn drag(h: &mut Harness<State>, from: (f32, f32), to: (f32, f32)) {
        let (a, b) = (h.state().doc.window_pos(from.0, from.1), h.state().doc.window_pos(to.0, to.1));
        h.hover_at(a);
        h.run();
        h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        for k in 1..=4 {
            h.hover_at(a + (b - a) * (k as f32 / 4.0));
            h.run();
        }
        h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
    }

    #[test]
    fn a_world_picture_written_again_at_once_is_read_again() {
        editor_core::filestamp::coarse_clock_here(true);
        let mut h = region("again");
        let file = h.state().ws.project.root.join(&world(&h).picture);
        let (one, other) = crate::thumbs::tests::two_pictures();
        // (Beside it and renamed: the copy's file may be a link.)
        let write = |bytes: &[u8]| {
            std::fs::write(file.with_extension("new"), bytes).unwrap();
            std::fs::rename(file.with_extension("new"), &file).unwrap();
        };
        write(&one);
        h.run();
        let id = |h: &Harness<State>| h.state().doc.picture.as_ref().map(|p| p.2.id()).unwrap();
        let first = id(&h);
        h.run();
        assert_eq!(id(&h), first, "read once");
        crate::thumbs::tests::rewrite_at_once(&file, &other);
        h.run();
        assert_ne!(id(&h), first, "the new one");
    }

    /// *Add place* and a click on the picture: a new place there, selected, its form beside.
    #[test]
    fn a_place_is_added_by_clicking_the_picture() {
        let mut h = region("add");
        h.run();
        let before = world(&h).places.len();
        h.get_by_label("Add place").click();
        h.run();
        click(&mut h, 800.0, 520.0, egui::PointerButton::Primary);
        let w = world(&h);
        assert_eq!(w.places.len(), before + 1);
        let new = w.place("new_place").expect("the new place");
        assert_eq!((new.x, new.y, new.name.as_str()), (800.0, 520.0, "New place"));
        assert_eq!(h.state().doc.sel, Sel::Place("new_place".into()));
        // Its form: the fields of a place, from the field schema.
        h.get_by_label("Delete the place");
        assert!(h.query_all_by_label("Description").next().is_some(), "the place's form is shown");
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    /// A place dragged is one step of the history: undone, it is back where it was.
    #[test]
    fn a_place_is_dragged_and_the_drag_undone() {
        let mut h = region("drag");
        h.run();
        let harbour = world(&h).place("harbour").map(|p| (p.x, p.y)).unwrap();
        let steps = h.state().ws.timeline.status();
        drag(&mut h, harbour, (300.0, 600.0));
        assert_eq!(world(&h).place("harbour").map(|p| (p.x, p.y)), Some((300.0, 600.0)));
        assert_eq!(h.state().doc.sel, Sel::Place("harbour".into()));
        assert_ne!(h.state().ws.timeline.status(), steps, "the drag is a step");
        h.state_mut().ws.undo().unwrap();
        h.run();
        assert_eq!(world(&h).place("harbour").map(|p| (p.x, p.y)), Some(harbour), "one undo takes the whole drag back");
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    /// *Draw route*: a place, a point, another place; then a double click on its line adds a
    /// point and a point is dragged.
    #[test]
    fn a_route_is_drawn_with_a_point() {
        let mut h = region("route");
        h.run();
        let w = world(&h);
        let (wood, mine) = (w.place("whisperwood").unwrap().clone(), w.place("old_mine").unwrap().clone());
        h.get_by_label("Draw route").click();
        h.run();
        click(&mut h, wood.x, wood.y, egui::PointerButton::Primary);
        click(&mut h, 640.0, 360.0, egui::PointerButton::Primary);
        // (A point too many: the right button takes it back.)
        click(&mut h, 660.0, 420.0, egui::PointerButton::Primary);
        click(&mut h, 660.0, 420.0, egui::PointerButton::Secondary);
        assert_eq!(h.state().doc.drawing.as_ref().map(|(f, p)| (f.as_str(), p.len())), Some(("whisperwood", 1)));
        click(&mut h, mine.x, mine.y, egui::PointerButton::Primary);
        let w = world(&h);
        let r = w.route("whisperwood_to_old_mine").expect("the route drawn");
        assert_eq!((r.from.as_str(), r.to.as_str(), r.points.clone()), ("whisperwood", "old_mine", vec![Point { x: 640.0, y: 360.0 }]));
        assert_eq!(h.state().doc.sel, Sel::Route("whisperwood_to_old_mine".into()));
        // Its point dragged.
        h.get_by_label("Select").click();
        h.run();
        drag(&mut h, (640.0, 360.0), (630.0, 340.0));
        assert_eq!(world(&h).route("whisperwood_to_old_mine").unwrap().points, vec![Point { x: 630.0, y: 340.0 }]);
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    /// The brook and the coast road both join the village and the harbour: where they lie
    /// together, a click picks one and the same click again the other; the Outliner picks either.
    #[test]
    fn two_routes_of_the_same_places_are_picked_apart() {
        let mut h = region("pick");
        h.run();
        let w = world(&h);
        assert_eq!(w.routes_between("village", "harbour").count(), 2, "the example has the coast road and the brook");
        // Near the village both lines leave the same place: the spot where both pass close.
        let rect = h.state().doc.rect.unwrap();
        let canvas = h.state().doc.canvas;
        let spot = (0..=400)
            .flat_map(|i| (0..=400).map(move |j| pos2(300.0 + i as f32 * 0.5, 350.0 + j as f32 * 0.75)))
            .find(|q| {
                let (place, _, lines) = h.state().doc.hit(&w, rect, canvas.to_screen(rect, *q));
                place.is_none() && lines.len() >= 2 && lines.iter().any(|l| l == "brook") && lines.iter().any(|l| l == "coast_road")
            })
            .expect("a spot where both routes pass");
        click(&mut h, spot.x, spot.y, egui::PointerButton::Primary);
        let first = h.state().doc.sel.clone();
        // (Not a double click: a moment between.)
        h.run_steps(30);
        click(&mut h, spot.x, spot.y, egui::PointerButton::Primary);
        let second = h.state().doc.sel.clone();
        let mut both = [first.word(), second.word()];
        both.sort();
        assert_eq!(both, ["route:brook".to_string(), "route:coast_road".to_string()]);
        // The Outliner names each.
        h.get_by_label("brook: village to harbour").click();
        h.run();
        assert_eq!(h.state().doc.sel, Sel::Route("brook".into()));
        h.get_by_label("coast_road: village to harbour").click();
        h.run();
        assert_eq!(h.state().doc.sel, Sel::Route("coast_road".into()));
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }

    /// Delete: a route alone, a place with its routes; nothing selected, the toolbar's Delete is off.
    #[test]
    fn a_route_and_a_place_are_deleted() {
        let mut h = region("delete");
        h.run();
        h.get_by_label("hill_path: village to old_mine").click();
        h.run();
        h.get_by_label("Delete").click();
        h.run();
        assert!(world(&h).route("hill_path").is_none());
        assert_eq!(h.state().doc.sel, Sel::None);
        h.state_mut().doc.sel = Sel::Place("isle".into());
        h.run();
        h.get_by_label("Delete the place").click();
        h.run();
        let w = world(&h);
        assert!(w.place("isle").is_none() && w.route("sea_lane").is_none(), "the isle went with its sea lane");
        // Undone, the isle and its lane are back.
        h.state_mut().ws.undo().unwrap();
        h.run();
        assert!(world(&h).place("isle").is_some() && world(&h).route("sea_lane").is_some());
        let _ = std::fs::remove_dir_all(&h.state().dir);
    }
}
